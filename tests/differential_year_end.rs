//! Random year-end requests, sent to the oracle of lean-payroll-ca and to this library: the CRA's review of a
//! slip (`oracle pier`), the slips of a year (`oracle t4`), and the two summaries (`oracle t4-summary` and
//! `oracle rl1-summary`). The two must agree on every amount, and on what to refuse.
//!
//! It runs only if `PAYROLL_ORACLE` names the oracle binary (`.lake/build/bin/oracle`).
//! `PAYROLL_DIFF_CASES` is the number of requests for each command (20,000 if not set) and `PAYROLL_DIFF_SEED`
//! the seed.

mod common;
mod year_end;

use serde_json::{json, Map, Value};
use std::io::Write;
use std::process::{Command, Stdio};
use year_end::Refused;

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
        self.next() % n.max(1)
    }

    /// A chance in a thousand.
    fn chance(&mut self, per_mille: u64) -> bool {
        self.below(1000) < per_mille
    }

    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len() as u64) as usize]
    }

    /// An amount of money: often small, sometimes zero, sometimes large.
    fn money(&mut self) -> u64 {
        let top = self.pick(&[1u64, 2_000, 100_000, 400_000, 2_000_000, 30_000_000]);
        self.below(top + 1)
    }

    /// The year: nearly always one that has an edition.
    fn year(&mut self) -> Value {
        if self.chance(970) {
            json!(self.pick(&[2024, 2025, 2026, 2027]))
        } else {
            json!(self.pick(&[2023, 2028, 0, 1999]))
        }
    }
}

const PROVINCES: [&str; 13] = ["AB", "BC", "MB", "NB", "NL", "NS", "NT", "NU", "ON", "PE", "QC", "SK", "YT"];

/// Now and then, something that neither side accepts: a negative amount, an amount that is not whole, a field
/// that does not exist, or a field with the wrong type.
fn spoil(g: &mut Rng, j: &mut Map<String, Value>, numbers: &[&str]) {
    if g.chance(15) {
        let k = g.pick(numbers);
        let v = match g.below(4) {
            0 => json!(-(g.money() as i64) - 1),
            1 => json!(1.5),
            2 => json!("5"),
            _ => json!(g.money()),
        };
        j.insert(k.to_string(), v);
    }
    if g.chance(5) {
        j.insert(g.pick(&["box17", "tax", "G", "extra"]).to_string(), json!(5));
    }
}

fn pier(g: &mut Rng) -> Value {
    let mut j = Map::new();
    let mut set = |k: &str, v: Value| {
        j.insert(k.to_string(), v);
    };
    if !g.chance(5) {
        set("year", g.year());
    }
    let province = g.pick(&PROVINCES);
    let qc = province == "QC";
    match g.below(200) {
        0 => set("province", json!("XX")),
        1 => set("province", json!(5)),
        2 => {}
        _ => set("province", json!(province)),
    }
    // In Quebec the fields for CPP are refused, so they are rare there.
    let here = |g: &mut Rng, per_mille: u64| g.chance(if qc { per_mille / 40 } else { per_mille });
    if here(g, 350) {
        set("PM", json!(if g.chance(900) { g.below(13) } else { 12 + g.below(3) }));
    }
    let p = g.pick(&[12u64, 24, 26, 27, 52, 53, 1, 366, 0]);
    match if qc { g.below(400) } else { g.below(10) } {
        0..=5 => {
            set("P", json!(p));
            set("n", json!(if g.chance(700) { g.below(p + 1) } else { g.below(p + 4) }));
        }
        6 => set(g.pick(&["P", "n"]), json!(p)),
        _ => {}
    }
    let earnings = g.money() * g.pick(&[1, 1, 5, 26]);
    if here(g, 800) {
        set("box26", json!(earnings));
    }
    if here(g, 700) {
        // Near what the earnings require, or anything.
        set("box16", json!(if g.chance(600) { earnings * 595 / 10000 + g.below(5) } else { g.money() / 10 }));
    }
    if here(g, 250) {
        set("box16A", json!(g.money() / 50));
    }
    let insurable = if g.chance(500) { earnings } else { g.money() * g.pick(&[1, 5, 26]) };
    if g.chance(800) {
        set("box24", json!(insurable));
    }
    if g.chance(700) {
        set("box18", json!(if g.chance(600) { insurable * g.pick(&[166, 164, 163, 132, 130]) / 10000 + g.below(3) } else { g.money() / 30 }));
    }
    if g.chance(200) {
        set("ER", json!(g.pick(&[14000u64, 12340, 10000, 0, 14001, 20000])));
    }
    spoil(g, &mut j, &["year", "box18", "box24", "ER", "PM", "P", "n", "box16", "box16A", "box26"]);
    Value::Object(j)
}

/// Codes under "Other information" for an employee, and the codes for workers who are not employees.
const CODES: [u32; 28] = [30, 31, 32, 33, 34, 36, 38, 39, 40, 41, 42, 43, 66, 67, 69, 71, 74, 75, 77, 85, 86, 87, 90, 91, 92, 94, 95, 96];
const WORK_CODES: [u32; 7] = [78, 79, 80, 81, 82, 83, 88];
const BOXES: [&str; 11] = ["J", "K", "L", "M", "P", "Q", "R", "S", "T", "V", "W"];
const KINDS: [&str; 25] = [
    "CA", "CB", "CC", "CD", "RA", "RB", "RC", "RD", "RG", "RH", "RI", "RJ", "RK", "RL", "RM", "RN", "RO", "RP", "RQ", "RR", "RS", "RT", "RU", "RV",
    "RX",
];
const RL1_CODES: [&str; 32] = [
    "A-1", "A-2", "A-3", "A-4", "A-5", "A-7", "A-9", "A-10", "A-11", "A-12", "A-13", "D-1", "D-2", "D-3", "G-1", "G-3", "K-1", "L-2", "L-3", "L-4",
    "L-7", "L-8", "L-9", "L-10", "O-2", "O-3", "O-4", "R-1", "V-1", "201", "211", "235",
];
const PAY_NUMBERS: [&str; 14] = ["I", "PI", "IE", "IP", "fedTax", "provTax", "C", "C2", "EI", "QPIP", "RPP", "U1", "DONATIONS", "QI"];

/// One pay. `extras` is the chance of codes, boxes and the like, in a thousand.
fn pay(g: &mut Rng, province: &str, work: Option<u64>, income: u64, extras: u64) -> Value {
    let mut j = Map::new();
    let mut set = |k: &str, v: Value| {
        j.insert(k.to_string(), v);
    };
    let qc = province == "QC";
    let not_employee = matches!(work, Some(11 | 12 | 13 | 17));
    match g.below(400) {
        0 => {}
        1 => set("province", json!(7)),
        _ => set("province", json!(province)),
    }
    let i = if not_employee && !g.chance(15) {
        0
    } else if g.chance(700) {
        income + g.below(1000)
    } else {
        g.money()
    };
    if !g.chance(3) {
        set("I", json!(i));
    }
    // The amounts that the pay is on, for a worker who has no income in box 14.
    let base = if not_employee { income } else { i };
    if g.chance(if matches!(work, Some(12 | 13 | 17)) { 10 } else { 150 }) {
        set("PI", json!(if g.chance(500) { g.below(base + 1) } else { g.money() }));
    }
    if g.chance(if not_employee { 400 } else { 150 }) {
        set("IE", json!(if g.chance(500) { g.below(base + 1) } else { g.money() }));
    }
    if g.chance(if qc { 120 } else { 4 }) {
        set("IP", json!(g.below(base + 1)));
    }
    if g.chance(600) {
        set("fedTax", json!(base / 8 + g.below(100)));
    }
    if g.chance(600) {
        set("provTax", json!(base / 12 + g.below(100)));
    }
    if g.chance(if matches!(work, Some(12 | 13 | 17)) { 8 } else { 700 }) {
        set("C", json!(if g.chance(700) { (base * 595 / 10000).saturating_sub(g.below(900)) } else { g.money() / 20 }));
    }
    if g.chance(if matches!(work, Some(12 | 13 | 17)) { 8 } else { 100 }) {
        set("C2", json!(g.money() / 50));
    }
    if g.chance(700) {
        set("EI", json!(if g.chance(700) { base * g.pick(&[166, 164, 163, 132, 130]) / 10000 } else { g.money() / 30 }));
    }
    if g.chance(if qc { 600 } else { 4 }) {
        set("QPIP", json!(if g.chance(900) { base * 494 / 100000 } else { 0 }));
    }
    for (k, per_mille, scale) in [("RPP", 200, 20), ("U1", 150, 100), ("DONATIONS", 50, 100)] {
        if g.chance(per_mille) {
            set(k, json!(base / scale + g.below(50)));
        }
    }
    if g.chance(if qc { 100 } else { 3 }) {
        set("QI", json!(if g.chance(700) { i + g.below(5000) } else { g.below(i + 1) }));
    }
    if g.chance(40) {
        set("alone", if g.chance(970) { json!(g.chance(700)) } else { json!(1) });
    }
    if g.chance(extras) {
        let mut codes = Map::new();
        for _ in 0..1 + g.below(3) {
            let own: &[u32] = match work {
                Some(11) => &[81],
                Some(12) => &[82, 88],
                Some(13) => &[83, 88],
                Some(17) => &[78, 79, 80, 88],
                _ => &CODES,
            };
            let code = match g.below(100) {
                0 => "99".to_string(),
                1 => "040".to_string(),
                2 => "x".to_string(),
                3..=5 => g.pick(&WORK_CODES).to_string(),
                6..=25 => g.pick(&CODES).to_string(),
                _ => g.pick(own).to_string(),
            };
            let amount = match g.below(20) {
                0 => json!(g.money()),
                1 => json!(-5),
                2 => json!(0),
                3 => json!(100_000 + g.below(3)),
                _ => json!(g.below(base / 6 + 2)),
            };
            codes.insert(code, amount);
        }
        set("codes", if g.chance(990) { Value::Object(codes) } else { json!(5) });
    }
    if g.chance(if matches!(work, Some(12 | 13)) { 400 } else { 3 }) {
        set("days", json!(if g.chance(950) { g.below(8) } else { 8 + g.below(2) }));
    }
    if g.chance(if work == Some(17) { 600 } else { 3 }) {
        let mut c = Map::new();
        let kind = if g.chance(980) { 1 + g.below(2) } else { g.below(4) };
        if !g.chance(10) {
            c.insert("type".to_string(), json!(kind));
        }
        if !g.chance(10) {
            c.insert("gross".to_string(), json!(g.money()));
        }
        for k in ["crew", "wages"] {
            if g.chance(if kind == 1 { 350 } else { 15 }) {
                c.insert(k.to_string(), json!(g.money() / 4));
            }
        }
        if g.chance(500) {
            c.insert("share".to_string(), json!(if g.chance(950) { g.below(10001) } else { 10001 + g.below(5) }));
        }
        set("catch", Value::Object(c));
    }
    for (field, names, scale) in [("boxes", &BOXES[..], 12), ("O", &KINDS[..], 1), ("rl1Codes", &RL1_CODES[..], 12)] {
        if g.chance(if qc { extras } else { 3 }) {
            let mut o = Map::new();
            for _ in 0..g.below(4) {
                let name = if g.chance(990) { g.pick(names) } else { g.pick(&["A", "CE", "B-1", "RZ"]) };
                o.insert(name.to_string(), if g.chance(980) { json!(g.below(base / scale + 2)) } else { json!(-1) });
            }
            // With Quebec tax, a worker who is not an employee has fees or commissions.
            if field == "O" && not_employee && g.chance(800) {
                o.clear();
                o.insert(g.pick(&["RD", "RM"]).to_string(), json!(g.money()));
            }
            set(field, Value::Object(o));
        }
    }
    spoil(g, &mut j, &PAY_NUMBERS);
    Value::Object(j)
}

fn plan(g: &mut Rng) -> Value {
    let mut j = Map::new();
    let kind = g.pick(&["MP", "DPSP", "DB", "DB"]);
    j.insert("type".to_string(), if g.chance(990) { json!(kind) } else { json!("RRSP") });
    let fields: &[&str] = match kind {
        "MP" => &["contributions", "forfeitures", "surplus"],
        "DPSP" => &["contributions", "forfeitures", "paidOut"],
        _ => &["benefit", "offset"],
    };
    for k in fields {
        let v = match *k {
            "benefit" if g.chance(990) => g.below(600_000),
            "offset" if g.chance(700) => continue,
            "offset" => g.pick(&[60000, 30000, 20000, 0, 60001]),
            _ if g.chance(600) => g.money() / 4,
            _ => continue,
        };
        j.insert(k.to_string(), json!(v));
    }
    spoil(g, &mut j, fields);
    Value::Object(j)
}

fn t4(g: &mut Rng) -> Value {
    let mut j = Map::new();
    let mut set = |k: &str, v: Value| {
        j.insert(k.to_string(), v);
    };
    if !g.chance(3) {
        set("year", g.year());
    }
    if !g.chance(3) {
        set("P", json!(if g.chance(990) { g.pick(&[12u64, 24, 26, 52, 53, 1]) } else { 0 }));
    }
    let work = if g.chance(300) { Some(if g.chance(985) { 11 + g.below(7) } else { g.pick(&[10, 18, 0]) }) } else { None };
    if let Some(w) = work {
        set("work", if g.chance(995) { json!(w) } else { json!("12") });
    }
    // The employee works in one province, or moves between a few.
    let abroad = g.pick(&["US", "ZZ"]);
    let homes: Vec<&str> = (0..g.pick(&[1, 1, 1, 2, 2, 3])).map(|_| if g.chance(300) { "QC" } else { g.pick(&PROVINCES) }).collect();
    let income = g.money();
    let extras = g.pick(&[0, 0, 0, 30, 150, 600]);
    let count = g.pick(&[0, 1, 1, 1, 2, 3, 5, 12, 26, 30]).max(u64::from(!g.chance(10)));
    let pays: Vec<Value> = (0..count)
        .map(|_| {
            let province = match work {
                Some(16) if g.chance(985) => abroad,
                Some(16) => g.pick(&["US", "ZZ", "ON"]),
                _ if g.chance(3) => g.pick(&["US", "ZZ", "XX"]),
                _ => g.pick(&homes),
            };
            if g.chance(2) {
                json!(5)
            } else {
                pay(g, province, work, income, extras)
            }
        })
        .collect();
    match g.below(300) {
        0 => {}
        1 => set("pays", json!(5)),
        _ => set("pays", Value::Array(pays)),
    }
    if g.chance(80) {
        set("PM", json!(if g.chance(900) { g.below(13) } else { 13 }));
    }
    if g.chance(80) {
        set("ER", json!(g.pick(&[14000u64, 12340, 10000, 0, 20000])));
    }
    let plans = g.chance(200);
    if plans {
        let list: Vec<Value> = (0..g.pick(&[1, 1, 2, 3, 0])).map(|_| if g.chance(995) { plan(g) } else { json!(5) }).collect();
        set("plans", if g.chance(995) { Value::Array(list) } else { json!(5) });
    }
    if g.chance(if plans { 300 } else { 5 }) {
        set("compensation", json!(g.money() * 26));
    }
    for (k, per_mille) in [("died", 50), ("CPT30", 100)] {
        if g.chance(per_mille) {
            set(k, if g.chance(990) { json!(g.chance(700)) } else { json!("yes") });
        }
    }
    if g.chance(300) {
        set("dental", if g.chance(990) { json!(if g.chance(970) { 1 + g.below(5) } else { g.pick(&[0, 6, 7]) }) } else { json!("2") });
    }
    spoil(g, &mut j, &["year", "P", "PM", "ER", "compensation"]);
    Value::Object(j)
}

fn t4_summary(g: &mut Rng) -> Value {
    let mut j = Map::new();
    if !g.chance(5) {
        j.insert("year".to_string(), g.year());
    }
    let mut amount = |g: &mut Rng, k: &str, per_mille: u64, scale: u64| {
        let v = if g.chance(per_mille) { g.money() * scale } else { 0 };
        if v != 0 || g.chance(300) {
            j.insert(k.to_string(), json!(v));
        }
        v
    };
    amount(g, "box14", 800, 400);
    let cpp = amount(g, "box16", 800, 20);
    let cpp2 = amount(g, "box16A", 500, 4);
    let ei = amount(g, "box18", 800, 8);
    amount(g, "box20", 500, 20);
    let tax = amount(g, "box22", 800, 80);
    let er = if g.chance(300) { g.pick(&[14000u64, 12340, 10000, 0, 14001]) } else { 14000 };
    if er != 14000 || g.chance(100) {
        j.insert("ER".to_string(), json!(er));
    }
    if g.chance(500) {
        j.insert("box52".to_string(), json!(if g.chance(960) { g.money() * 100 } else { g.money() * 100 + 1 + g.below(99) }));
    }
    // What was sent is often the total, a little more or a little less.
    let due = 2 * cpp + 2 * cpp2 + ei + (2 * er * ei + 10000) / 20000 + tax;
    match g.below(5) {
        0 => {}
        1 => drop(j.insert("paid".to_string(), json!(due))),
        2 => drop(j.insert("paid".to_string(), json!(due + g.below(3)))),
        3 => drop(j.insert("paid".to_string(), json!(due.saturating_sub(g.below(3))))),
        _ => drop(j.insert("paid".to_string(), json!(g.money() * 100))),
    }
    spoil(g, &mut j, &["year", "box14", "box16", "box16A", "box18", "box20", "box22", "box52", "ER", "paid"]);
    Value::Object(j)
}

fn rl1_summary(g: &mut Rng) -> Value {
    let mut j = Map::new();
    let mut set = |k: &str, v: Value| {
        j.insert(k.to_string(), v);
    };
    let year = if g.chance(930) { g.pick(&[2024u64, 2025, 2026]) } else { g.pick(&[2023, 2027, 2028]) };
    if !g.chance(5) {
        set("year", json!(year));
    }
    // Around the thresholds: $1,000,000 and $7,500,000 or so for the rate of the fund, $2,000,000 for training.
    let payroll = |g: &mut Rng| match g.below(8) {
        0 => g.pick(&[100_000_000u64, 200_000_000, 200_000_001, 199_999_999, 720_000_000, 750_000_000, 780_000_000, 800_000_000]),
        1 => g.below(100_000_000),
        2 | 3 => 100_000_000 + g.below(700_000_000),
        4 => g.below(20_000_000_000),
        _ => g.money() * 40,
    };
    let a = payroll(g);
    if !g.chance(5) {
        set("A", json!(a));
    }
    if !g.chance(5) {
        set("HSFPAYROLL", json!(if g.chance(600) { a } else { payroll(g) }));
    }
    let fund_pay = if g.chance(200) { payroll(g) } else { a };
    if fund_pay != a || g.chance(50) {
        set("HSFPAY", json!(fund_pay));
    }
    for (k, per_mille, scale) in [
        ("BA", 600, 20),
        ("BB", 300, 200),
        ("H", 600, 200),
        ("I", 600, 1),
        ("E", 600, 8),
        ("tax25", 100, 50),
        ("tax2", 100, 50),
        ("paidQPP", 500, 10),
        ("paidQPIP", 500, 80),
        ("paidTax", 500, 8),
        ("paidHSF", 500, 30),
        ("paidLabour", 300, 1500),
        ("training", 400, 100),
        ("trainingCarried", 200, 200),
    ] {
        if g.chance(per_mille) {
            set(k, json!(a / scale + g.below(1000)));
        }
    }
    if g.chance(150) {
        set("trainingPay", json!(payroll(g)));
    }
    if g.chance(300) {
        set("HSFSECTOR", if g.chance(990) { json!(g.pick(&["general", "primary", "public"])) } else { json!("x") });
    }
    if g.chance(if year >= 2026 { 300 } else { 30 }) {
        set("HSFEXEMPT", if g.chance(990) { json!(g.pick(&["none", "half", "full"])) } else { json!(1) });
    }
    if g.chance(120) {
        set("project", json!(if g.chance(900) { g.below(fund_pay + 1) } else { fund_pay + 1 + g.below(5) }));
    }
    match g.below(100) {
        0 => {}
        1 => set("labour", json!("5")),
        2 => set("labour", json!([5, -1])),
        3 => set("labour", json!([1.5])),
        4..=40 => {
            let pays = (0..g.below(12)).map(|_| {
                let (small, large) = (g.money(), g.money() * 4);
                json!(g.pick(&[small, large, 9_400_000, 9_800_000, 10_300_000, 10_300_001]))
            });
            set("labour", Value::Array(pays.collect()));
        }
        _ => set("labour", json!(if g.chance(800) { a } else { g.money() * 40 })),
    }
    if g.chance(if year == 2024 { 300 } else { 20 }) {
        set("labourType", json!(if g.chance(960) { 1 + g.below(4) } else { g.pick(&[0, 5, 6]) }));
    }
    if g.chance(120) {
        set("certificate", if g.chance(990) { json!(g.chance(700)) } else { json!(1) });
    }
    spoil(
        g,
        &mut j,
        &[
            "year",
            "A",
            "BA",
            "BB",
            "H",
            "I",
            "E",
            "tax25",
            "tax2",
            "paidQPP",
            "paidQPIP",
            "paidTax",
            "paidHSF",
            "paidLabour",
            "HSFPAYROLL",
            "HSFPAY",
            "project",
            "trainingPay",
            "training",
            "trainingCarried",
            "labourType",
        ],
    );
    Value::Object(j)
}

/// Counts the fields of a result, by name. The slips of a list count once for each.
fn fields(path: &str, v: &Value, seen: &mut std::collections::BTreeMap<String, u64>) {
    match v {
        Value::Object(o) => o.iter().for_each(|(k, v)| fields(&format!("{path}{k}."), v, seen)),
        Value::Array(a) if a.iter().any(Value::is_object) => a.iter().for_each(|v| fields(path, v, seen)),
        _ => *seen.entry(path.trim_end_matches('.').to_string()).or_insert(0) += 1,
    }
}

/// Sends requests to `oracle <command>` and to the library, and checks that the two agree.
fn agree(command: &str, request: fn(&mut Rng) -> Value, run: fn(&Value) -> Result<Value, Refused>) {
    let Some(oracle) = std::env::var_os("PAYROLL_ORACLE") else {
        eprintln!("skipped: PAYROLL_ORACLE is not set");
        return;
    };
    let number = |k: &str, dflt: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(dflt);
    let (cases, seed) = (number("PAYROLL_DIFF_CASES", 20_000), number("PAYROLL_DIFF_SEED", 1));
    let mut g = Rng(seed);
    let requests: Vec<Value> = (0..cases).map(|_| request(&mut g)).collect();
    let text: String = requests.iter().map(|r| format!("{r}\n")).collect();

    let mut child = Command::new(&oracle).arg(command).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("cannot start the oracle");
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(text.as_bytes()).unwrap());
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    let answers: Vec<Value> = String::from_utf8(out.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(answers.len(), requests.len(), "the oracle did not answer every request");

    let (mut accepted, mut by_library, mut by_adapter, mut bad) = (0u64, 0u64, 0u64, Vec::new());
    let (mut seen, mut reasons) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    for (request, answer) in requests.iter().zip(&answers) {
        let refused = answer.get("error");
        match (run(request), refused) {
            (Err(Refused::Library(_)), Some(_)) => by_library += 1,
            (Err(Refused::Adapter(why)), Some(_)) => {
                by_adapter += 1;
                *reasons.entry(why).or_insert(0u64) += 1;
            }
            (Err(why), None) => bad.push(format!("refused by {why}, but the oracle accepts\n  {request}")),
            (Ok(_), Some(why)) => bad.push(format!("accepted, but the oracle refuses: {why}\n  {request}")),
            (Ok(got), None) => {
                accepted += 1;
                fields("", answer, &mut seen);
                let diff = year_end::differences(answer, &got);
                if !diff.is_empty() {
                    bad.push(format!("{}\n  {request}", diff.join("; ")));
                }
            }
        }
    }
    println!(
        "{command}: {cases} requests with seed {seed}: {accepted} accepted, {by_library} refused by the library, {by_adapter} refused by the adapter, {} differ",
        bad.len()
    );
    // Why the adapter refused, if `PAYROLL_DIFF_REASONS` is set: it must be only what the types rule out.
    if std::env::var_os("PAYROLL_DIFF_REASONS").is_some() {
        reasons.iter().for_each(|(why, n)| println!("{command}: the adapter refused {n}: {why}"));
    }
    // How many accepted results have each field, so that a field that the requests never reach shows.
    let mut rarest: Vec<(&String, &u64)> = seen.iter().collect();
    rarest.sort_by_key(|f| *f.1);
    let rarest: Vec<String> = rarest.iter().take(12).map(|(k, n)| format!("{k} {n}")).collect();
    println!("{command}: {} result fields seen; the rarest: {}", seen.len(), rarest.join(", "));
    assert!(bad.is_empty(), "{command}: {} of {cases} requests differ\n{}", bad.len(), bad[..bad.len().min(15)].join("\n"));
    assert!(accepted * 5 > cases, "{command}: too few requests were accepted to test much: {accepted} of {cases}");
    assert!(by_library * 50 > cases, "{command}: too few requests were refused by the library to test much: {by_library} of {cases}");
}

#[test]
fn review_agrees_with_the_oracle() {
    agree("pier", pier, year_end::review::run);
}

#[test]
fn slips_agree_with_the_oracle() {
    agree("t4", t4, year_end::slips::run);
}

#[test]
fn t4_summary_agrees_with_the_oracle() {
    agree("t4-summary", t4_summary, year_end::summary::run_t4);
}

#[test]
fn rl1_summary_agrees_with_the_oracle() {
    agree("rl1-summary", rl1_summary, year_end::summary::run_rl1);
}
