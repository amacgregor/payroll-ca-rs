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

fn request(g: &mut Rng) -> Value {
    let mut j = Map::new();
    let mut set = |k: &str, v: Value| {
        j.insert(k.to_string(), v);
    };
    let province = g.pick(&PROVINCES);
    let qc = province == "QC";
    set("edition", json!(g.pick(&EDITIONS)));
    set("province", json!(province));
    let p = g.pick(&[52u64, 26, 24, 12, 53, 27, 13, 1, 366]);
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
    Value::Object(j)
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
    let requests: Vec<Value> = (0..cases).map(|_| request(&mut g)).collect();
    let text: String = requests.iter().map(|r| format!("{r}\n")).collect();

    let mut child = Command::new(&oracle).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("cannot start the oracle");
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(text.as_bytes()).unwrap());
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    let answers: Vec<Value> = String::from_utf8(out.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(answers.len(), requests.len(), "the oracle did not answer every request");

    let (mut accepted, mut bad) = (0, Vec::new());
    for (request, answer) in requests.iter().zip(&answers) {
        let refused = answer.get("error");
        match (run(request), refused) {
            (Err(_), Some(_)) => {}
            (Err(why), None) => bad.push(format!("refused, but the oracle accepts: {why}\n  {request}")),
            (Ok(_), Some(why)) => bad.push(format!("accepted, but the oracle refuses: {why}\n  {request}")),
            (Ok((r, x)), None) => {
                accepted += 1;
                let diff = differences(answer, &r, &x);
                if !diff.is_empty() {
                    bad.push(format!("{}\n  {request}", diff.join("; ")));
                }
            }
        }
    }
    println!("{cases} requests with seed {seed}: {accepted} accepted, {} refused, {} differ", cases - accepted, bad.len());
    assert!(bad.is_empty(), "{} of {cases} requests differ\n{}", bad.len(), bad[..bad.len().min(15)].join("\n"));
    assert!(accepted * 5 > cases, "too few requests were accepted to test much: {accepted} of {cases}");
}
