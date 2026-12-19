//! Random requests, sent to the oracle of lean-payroll-ca and to this library. The two must agree on
//! every amount, and on what to refuse.
//!
//! It runs only if `PAYROLL_ORACLE` names the oracle binary (`.lake/build/bin/oracle`).
//! `PAYROLL_DIFF_CASES` is the number of requests (20,000 if not set) and `PAYROLL_DIFF_SEED` the seed.

mod common;

use common::per_pay::{differences, run};
use serde_json::{json, Map, Value};
use std::io::Write;
use std::process::{Command, Stdio};

/// SplitMix64: small, and the same on every machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len() as u64) as usize]
    }

    /// An amount of money: often small, sometimes zero, sometimes large.
    fn money(&mut self) -> u64 {
        let top = self.pick(&[1u64, 2_000, 100_000, 400_000, 2_000_000, 30_000_000]);
        self.below(top + 1)
    }
}

const PROVINCES: [&str; 13] = ["AB", "BC", "MB", "NB", "NL", "NS", "NT", "NU", "ON", "PE", "QC", "SK", "YT"];
const EDITIONS: [&str; 6] = ["2024-01", "2025-01", "2025-07", "2026-01", "2026-07", "2027-01"];
const PERIODS: [u64; 9] = [52, 26, 24, 12, 53, 27, 13, 1, 366];

/// Fields that any request can have.
const ANY: [&str; 28] = [
    "TC", "TCP", "F", "U1", "F2", "L", "HD", "F1", "K3", "K3P", "FUND", "FUNDP", "PIYTD", "D", "D2", "D1", "IEYTD", "PI", "IE", "CASH", "GROSS",
    "PTPAY", "DT", "D2T", "WCBPAY", "WCBYTD", "WCBMAX", "HSFPAY",
];
/// Fields for Quebec.
const QUEBEC: [&str; 9] = ["QE", "QF", "QQ", "QL", "QJ", "QK1", "QPIPYTD", "IP", "QI"];
const LUMP: [&str; 8] = ["F3", "B1", "F4", "F5BYTD", "G1", "QF1", "H1", "CSA1"];
const VARIES: [&str; 12] = ["FYTD", "F2YTD", "F5AYTD", "U1YTD", "M", "M1", "PEYTD", "IPYTD", "QM", "QIYTD", "QFYTD", "CSAYTD"];
const FORM: [&str; 6] = ["E", "FA", "PI1", "IE1", "IP1", "GROSS1"];

type Object = Map<String, Value>;

fn amount(j: &Object, k: &str) -> Option<u64> {
    j.get(k).and_then(Value::as_u64)
}

/// A request. Most are put in order, so that the oracle accepts them and there are amounts to compare. One in ten
/// stays as it came, which is mostly a request that both sides must refuse.
fn request(g: &mut Rng, amounts: &Value) -> Value {
    let mut j = draft(g);
    if !g.chance(10) {
        if g.chance(8) {
            j = aim(g, j, amounts);
        }
        put_in_order(g, &mut j);
    }
    Value::Object(j)
}

/// `top`, or a little less.
fn near(g: &mut Rng, top: u64) -> u64 {
    let less = if g.chance(50) { g.below(3) } else { g.below(30_000) };
    top.saturating_sub(less)
}

/// A request within a cent or so of a place where the rules change. Random amounts almost never get there.
fn aim(g: &mut Rng, mut j: Object, amounts: &Value) -> Object {
    let edition = j["edition"].clone();
    let a = amounts["editions"].as_array().unwrap().iter().find(|e| e["edition"] == edition).expect("no such edition");
    let number = |group: &str, k: &str| a[group][k].as_u64().unwrap();
    let province = j["province"].as_str().unwrap().to_string();
    let qc = province == "QC";
    let p = g.pick(&PERIODS);
    match g.below(6) {
        // Quebec's flat 7% on a lump sum: the year's pay and the lump sum together, at the basic amount.
        kind @ (0 | 1) => {
            let basic = number("quebec", "basicAmount");
            let year = g.below(basic * 9 / 10);
            let off = g.pick(&[0u64, 1, 2, 2]);
            let mut new = Object::new();
            let mut set = |k: &str, v: Value| new.insert(k.to_string(), v);
            set("edition", edition);
            set("province", json!("QC"));
            set("P", json!(p));
            if kind == 0 {
                // The projected year is P × G / n, rounded half up.
                let n = 1 + g.below(p);
                let so_far = year * n / p;
                let projected = (2 * p * so_far + n) / (2 * n);
                let now = g.below(so_far + 1);
                set("option2", json!(true));
                set("n", json!(n));
                set("I", json!(now));
                set("IYTD", json!(so_far - now));
                set("PIYTD", json!(so_far - now));
                set("B", json!(basic - 1 + off - projected));
            } else {
                set("I", json!(year / p));
                set("B", json!(basic - 1 + off - year / p * p));
            }
            new
        }
        // The yearly maximum of CPP or QPP.
        2 => {
            let top = if qc { number("quebec", "qppMaxTotal") } else { number("cpp", "maxTotal") };
            j.insert("D".into(), json!(near(g, top)));
            j
        }
        // The second contribution: its maximum, and the earnings where it starts.
        3 => {
            let d2 = near(g, number("cpp", "max2"));
            let start = number("cpp", "ympe") + g.below(3);
            let pay = amount(&j, "I").or(amount(&j, "G")).unwrap_or(0);
            j.remove("PI");
            if g.chance(50) {
                j.insert("D2".into(), json!(d2));
            }
            j.insert("PIYTD".into(), json!(start.saturating_sub(pay + 1)));
            j
        }
        // The yearly maximums of EI and QPIP.
        4 => {
            let top = if qc { number("quebec", "eiMaxPremium") } else { number("ei", "maxPremium") };
            j.insert("D1".into(), json!(near(g, top)));
            if qc {
                j.insert("QPIPYTD".into(), json!(near(g, number("quebec", "qpipMaxPremium"))));
            }
            j
        }
        // The edge of a tax bracket. With no CPP, the annual income is P × I, less the annual deductions.
        _ => {
            let own = if qc { &a["quebec"]["brackets"] } else { &a["provinces"][&province]["brackets"] };
            let brackets = if g.chance(50) { &a["fed"]["brackets"] } else { own }.as_array().unwrap();
            let edge = brackets[1 + g.below(brackets.len() as u64 - 1) as usize]["threshold"].as_u64().unwrap();
            let pay = edge / p + 2 + g.below(1_000);
            let less = p * pay - edge + 1 - g.below(3);
            let mut new = Object::new();
            let mut set = |k: &str, v: Value| new.insert(k.to_string(), v);
            set("edition", edition);
            set("province", json!(province));
            set("P", json!(p));
            set("I", json!(pay));
            set("CPPX", json!(true));
            set("HD", json!(less));
            if qc {
                set("QJ", json!(less));
            }
            new
        }
    }
}

/// Adds what a field needs and takes out what has no place, by the rules that the oracle refuses a request by.
fn put_in_order(g: &mut Rng, j: &mut Object) {
    fn cap(j: &mut Object, k: &str, top: u64) {
        if let Some(x) = amount(j, k) {
            j.insert(k.into(), json!(x.min(top)));
        }
    }
    fn at_least(j: &mut Object, k: &str, low: u64) {
        if let Some(x) = amount(j, k) {
            j.insert(k.into(), json!(x.max(low)));
        }
    }
    fn out(j: &mut Object, ks: &[&str]) {
        for k in ks {
            j.remove(*k);
        }
    }
    let qc = j["province"] == "QC";
    let (form, varies) = (j.contains_key("G"), j.contains_key("option2"));
    let lump = if j.contains_key("B") { Some("B") } else { j.contains_key("RETRO").then_some("RETRO") };
    let pay = amount(j, "I").or(amount(j, "G")).unwrap_or(0);

    if form {
        at_least(j, "I1", 1);
        cap(j, "N", 366);
        let whole = amount(j, "PI1").or(amount(j, "I1")).unwrap_or(0);
        at_least(j, "GROSS1", whole);
    } else {
        out(j, &FORM);
    }
    if !varies {
        out(j, &VARIES[..8]);
        if !form {
            out(j, &VARIES[8..]);
            out(j, &["COM", "COMPCT"]);
        }
    }
    if let Some(p) = amount(j, "P") {
        at_least(j, "n", 1);
        cap(j, "n", p);
        at_least(j, "PR", 1);
        cap(j, "PR", p);
    }
    if let Some(n) = amount(j, "n") {
        at_least(j, "NTOTAL", n);
    }
    if let Some(k) = lump {
        at_least(j, k, 100);
        at_least(j, "RETRON", 1);
        let top = amount(j, k).unwrap() / 4;
        cap(j, "F3", top);
    } else {
        out(j, &["F3", "PR", "G1", "QF1", "H1", "CSA1"]);
        if !varies {
            out(j, &["B1", "F4", "F5BYTD"]);
        }
    }
    let earlier = amount(j, "B1").unwrap_or(0);
    cap(j, "F4", earlier);
    let paid = pay + amount(j, "PI").unwrap_or(0) + amount(j, "IE").unwrap_or(0);
    if lump.is_some() && paid == 0 && !varies {
        if !j.contains_key("LASTI") {
            j.insert("LASTI".into(), json!(g.money()));
        }
    } else {
        out(j, &["LASTI"]);
    }
    if lump.is_some() || varies {
        out(j, &["formulaClaims"]);
    }
    if !qc {
        out(j, &["IP", "QI", "QPIPX", "COM", "COMPCT"]);
    }
    let commission_top = amount(j, "QI").unwrap_or(pay);
    cap(j, "COM", commission_top);
    cap(j, "COMPCT", 10_000);
    cap(j, "PM", 12);
    cap(j, "ER", 14_000);
    let pensionable = amount(j, "PI").unwrap_or(pay);
    at_least(j, "GROSS", pensionable);
    if (j.contains_key("DT") || j.contains_key("D2T")) && !j.contains_key("IEYTD") {
        j.insert("IEYTD".into(), json!(g.money()));
    }
    if ["WCBPAY", "WCBYTD", "WCBMAX"].iter().any(|k| j.contains_key(*k)) && !j.contains_key("WCBRATE") {
        j.insert("WCBRATE".into(), json!(g.below(9_000)));
    }
    if j.contains_key("HSFPAY") && !j.contains_key("HSFPAYROLL") {
        j.insert("HSFPAYROLL".into(), json!(g.below(900_000_000_000)));
    }
    let year = &j["edition"].as_str().unwrap()[..4];
    if year != "2026" && year != "2027" {
        out(j, &["HSFEXEMPT"]);
    }
}

fn draft(g: &mut Rng) -> Object {
    let mut j = Map::new();
    let mut set = |k: &str, v: Value| {
        j.insert(k.to_string(), v);
    };
    // One request in four is for Quebec, which has the most rules of its own.
    let province = if g.chance(20) { "QC" } else { g.pick(&PROVINCES) };
    let qc = province == "QC";
    set("edition", json!(g.pick(&EDITIONS)));
    set("province", json!(province));
    let p = g.pick(&PERIODS);
    let kind = g.below(10);
    let (lump, varies, form) = (matches!(kind, 1 | 2 | 5 | 7), matches!(kind, 3 | 7), kind == 4);
    if form {
        set("G", json!(g.money()));
        set("I1", json!(g.money() * 12 + g.below(2)));
        if g.chance(50) {
            set("N", json!(g.below(370)));
        }
        if qc && g.chance(50) {
            set("P", json!(p));
            set("n", json!(g.below(p + 1) + g.below(2)));
        }
    } else {
        set("P", json!(p));
        set("I", json!(if kind == 5 { 0 } else { g.money() }));
    }
    if kind == 5 && g.chance(90) {
        set("LASTI", json!(g.money()));
    }
    if lump {
        if kind == 2 {
            set("RETRO", json!(g.money()));
            if g.chance(50) {
                set("RETRON", json!(g.below(30)));
            }
        } else {
            set("B", json!(g.money()));
        }
        if g.chance(20) {
            set("PR", json!(g.below(p + 2)));
        }
    }
    if varies {
        set("option2", json!(true));
        set("n", json!(g.below(p + 1) + g.below(2)));
        set("IYTD", json!(g.money() * g.below(12)));
        if g.chance(15) {
            set("NTOTAL", json!(g.below(p + 3)));
        }
    }
    // Fields in their own place are common. Out of place they are rare, and the two sides must both refuse.
    let mut some = |g: &mut Rng, names: &[&str], here: bool, scale: u64| {
        for k in names {
            if g.chance(if here { 12 } else { 1 }) {
                set(k, json!(g.money() / scale));
            }
        }
    };
    some(g, &ANY, true, 1);
    some(g, &QUEBEC, qc, 1);
    some(g, &LUMP, lump, 4);
    some(g, &VARIES, varies, 1);
    some(g, &FORM, form, 1);
    for (k, percent) in [("formulaClaims", 12), ("CPPX", 5), ("EIX", 5), ("PENSION", 3), ("QPIPX", if qc { 5 } else { 1 })] {
        if g.chance(percent) {
            set(k, json!(true));
        }
    }
    if g.chance(10) {
        set("PM", json!(g.below(14)));
    }
    if g.chance(8) {
        set("DEPENDANTS", json!(g.below(6)));
    }
    if g.chance(8) {
        set("ER", json!(g.pick(&[14000u64, 12000, 10000, 0, 14001])));
    }
    if g.chance(15) {
        set("WCBRATE", json!(g.below(9000)));
    }
    if g.chance(if qc { 20 } else { 1 }) {
        set("HSFPAYROLL", json!(g.below(900_000_000_000)));
        if g.chance(50) {
            set("HSFSECTOR", json!(g.pick(&["general", "primary", "public"])));
        }
        if g.chance(30) {
            set("HSFEXEMPT", json!(g.pick(&["none", "half", "full"])));
        }
    }
    if g.chance(if qc { 8 } else { 1 }) {
        set("QPIPRYTD", json!(g.money() / 10));
    }
    if g.chance(if qc && (varies || form) { 20 } else { 1 }) {
        set("COM", json!(g.money()));
        if g.chance(50) {
            set("COMPCT", json!(g.below(10002)));
        }
    }
    j
}

#[test]
fn agrees_with_the_oracle() {
    let Some(oracle) = std::env::var_os("PAYROLL_ORACLE") else {
        eprintln!("skipped: PAYROLL_ORACLE is not set");
        return;
    };
    let number = |k: &str, dflt: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(dflt);
    let (cases, seed) = (number("PAYROLL_DIFF_CASES", 20_000), number("PAYROLL_DIFF_SEED", 1));
    let mut g = Rng(seed);
    let amounts = common::read_json("amounts.json");
    let requests: Vec<Value> = (0..cases).map(|_| request(&mut g, &amounts)).collect();
    let text: String = requests.iter().map(|r| format!("{r}\n")).collect();

    let mut child = Command::new(&oracle).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("cannot start the oracle");
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(text.as_bytes()).unwrap());
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    let answers: Vec<Value> = String::from_utf8(out.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(answers.len(), requests.len(), "the oracle did not answer every request");

    let (mut accepted, mut quebec, mut bad) = (0, 0, Vec::new());
    for (request, answer) in requests.iter().zip(&answers) {
        let refused = answer.get("error");
        match (run(request), refused) {
            (Err(_), Some(_)) => {}
            (Err(why), None) => bad.push(format!("refused, but the oracle accepts: {why}\n  {request}")),
            (Ok(_), Some(why)) => bad.push(format!("accepted, but the oracle refuses: {why}\n  {request}")),
            (Ok((r, x)), None) => {
                accepted += 1;
                quebec += u64::from(request["province"] == "QC" && request.get("option2").is_some());
                let diff = differences(answer, &r, &x);
                if !diff.is_empty() {
                    bad.push(format!("{}\n  {request}", diff.join("; ")));
                }
            }
        }
    }
    println!(
        "{cases} requests with seed {seed}: {accepted} accepted ({quebec} in Quebec for pay that varies), {} refused, {} differ",
        cases - accepted,
        bad.len()
    );
    assert!(bad.is_empty(), "{} of {cases} requests differ\n{}", bad.len(), bad[..bad.len().min(15)].join("\n"));
    assert!(accepted * 10 > cases * 7, "too few requests were accepted to test much: {accepted} of {cases}");
}
