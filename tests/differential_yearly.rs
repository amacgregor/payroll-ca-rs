//! Random requests for the yearly calculations, sent to the oracle of lean-payroll-ca and to this library. The
//! two must agree on every amount, and on what to refuse.
//!
//! It runs only if `PAYROLL_ORACLE` names the oracle binary (`.lake/build/bin/oracle`). `PAYROLL_DIFF_CASES` is
//! the number of requests for each command (20,000 if not set) and `PAYROLL_DIFF_SEED` the seed.

mod yearly;

use serde_json::{json, Map, Value};
use std::io::Write;
use std::process::{Command, Stdio};
use yearly::{differences, Output, Refusal};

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

    fn below(&mut self, n: u64) -> i64 {
        (self.next() % n) as i64
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }

    /// One time in `n`.
    fn rarely(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }

    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[(self.next() % xs.len() as u64) as usize]
    }

    /// An amount of money up to one of `tops`: often small, sometimes zero, sometimes large.
    fn money(&mut self, tops: &[i64]) -> i64 {
        let top = self.pick(tops);
        self.below(top as u64 + 1)
    }

    /// An amount at one of `edges`, or a few cents to either side of it.
    fn near(&mut self, edges: &[i64]) -> i64 {
        (self.pick(edges) + self.below(5) - 2).max(0)
    }
}

type Request = Map<String, Value>;

fn set(j: &mut Request, k: &str, v: impl Into<Value>) {
    j.insert(k.to_string(), v.into());
}

/// What both sides must refuse, now and then: a negative amount, a fraction, or a field that does not exist.
fn spoil(g: &mut Rng, j: &mut Request, numbers: &[&str]) {
    if g.rarely(100) {
        let k = g.pick(numbers);
        set(j, k, -1 - g.below(5));
    }
    if g.rarely(300) {
        let k = g.pick(numbers);
        set(j, k, 1.5);
    }
    if g.rarely(300) {
        set(j, "rent", 5);
    }
}

const PROVINCES: [&str; 13] = ["AB", "BC", "MB", "NB", "NL", "NS", "NT", "NU", "ON", "PE", "QC", "SK", "YT"];

/// Payrolls and exemptions where a rule changes: Ontario's tiers and limit, and every exemption and band end.
const PAYROLL_EDGES: [i64; 15] = [
    0,
    20_000_000,
    23_000_000,
    26_000_000,
    29_000_000,
    32_000_000,
    35_000_000,
    38_000_000,
    40_000_000,
    100_000_000,
    150_000_000,
    200_000_000,
    225_000_000,
    250_000_000,
    500_000_000,
];

fn payroll_tax_request(g: &mut Rng) -> Value {
    let mut j = Request::new();
    let year = if g.chance(95) { g.pick(&[2024, 2025, 2026, 2027]) } else { g.pick(&[2023, 2028, 0, 1900]) };
    let province = if g.chance(92) { g.pick(&["ON", "BC", "MB", "NL"]) } else { g.pick(&PROVINCES) };
    let payroll = if g.chance(40) { g.near(&PAYROLL_EDGES) } else { g.money(&[1_000_000, 50_000_000, 300_000_000, 1_000_000_000, 100_000_000_000]) };
    set(&mut j, "year", year);
    set(&mut j, "province", province);
    set(&mut j, "payroll", payroll);
    if g.chance(if matches!(province, "ON" | "BC") { 15 } else { 2 }) {
        set(&mut j, "charity", g.chance(90));
    }
    if g.chance(if province == "ON" { 20 } else { 2 }) {
        set(&mut j, "eligible", g.chance(30));
    }
    let days = g.chance(if province == "NL" { 3 } else { 30 }).then(|| if g.chance(96) { 1 + g.below(366) } else { g.pick(&[0, 366, 367]) });
    if let Some(d) = days {
        set(&mut j, "days", d);
    }
    let group = g.chance(if province == "MB" { 3 } else { 35 });
    if group {
        let more = if g.chance(30) { 0 } else { g.money(&[5, 50_000_000, 500_000_000]) };
        set(&mut j, "groupPayroll", if g.rarely(40) { (payroll - 1).max(0) } else { payroll + more });
        let share = if g.chance(30) {
            g.near(&[0, 27_397_260, 50_410_959, 54_794_521, 100_000_000, 150_000_000, 200_000_000])
        } else {
            g.money(&[0, 30_000_000, 100_000_000])
        };
        set(&mut j, "exemptionShare", share);
        if g.rarely(50) {
            j.remove(if g.chance(50) { "groupPayroll" } else { "exemptionShare" });
        }
    }
    if g.chance(if group && province != "NL" { 45 } else { 2 }) {
        let least = days.unwrap_or(1).clamp(1, 366);
        set(&mut j, "groupDays", if g.chance(92) { least + g.below((367 - least) as u64) } else { g.below(369) });
    }
    // For part of a year an exemption, a band end or Ontario's limit is divided by days and rounded to the cent.
    // Aim the payroll that it is compared with at the rounded amount now and then.
    let theirs = if group { j.get("groupDays").and_then(Value::as_i64) } else { days };
    if let (true, Some(d)) = (g.chance(30), theirs.filter(|d| (1..=366).contains(d))) {
        let whole = g.pick(&[100_000_000i64, 150_000_000, 225_000_000, 250_000_000, 450_000_000, 500_000_000]);
        let base = if year == 2024 && province != "BC" { 366 } else { 365 };
        let edge = ((2 * whole * d + base) / (2 * base) + g.below(5) - 2).max(0);
        if group && j.contains_key("groupPayroll") {
            set(&mut j, "groupPayroll", edge);
            set(&mut j, "payroll", payroll.min(edge));
        } else {
            set(&mut j, "payroll", edge);
        }
    }
    spoil(g, &mut j, &["year", "payroll", "groupPayroll", "exemptionShare", "days", "groupDays"]);
    if g.rarely(300) {
        set(&mut j, "charity", 1);
    }
    Value::Object(j)
}

fn territorial_request(g: &mut Rng) -> Value {
    let mut j = Request::new();
    // The share is at the $5,000.00 threshold when a fifth of $25,000.00 is worked in the territory.
    let remuneration = if g.chance(30) { g.near(&[0, 500_000, 2_500_000, 1_000_000]) } else { g.money(&[10, 500_000, 9_000_000, 40_000_000]) };
    set(&mut j, "remuneration", if g.chance(97) { remuneration } else { -1 - g.below(3) });
    if g.chance(75) {
        let employed = if g.chance(95) { 1 + g.below(366) } else { g.below(2) - 1 };
        let days = if g.chance(93) { g.below(employed.max(0) as u64 + 1) } else { employed + 1 + g.below(3) };
        if g.chance(96) {
            set(&mut j, "days", days);
        }
        if g.chance(96) {
            set(&mut j, "employed", employed);
        }
    }
    if g.chance(45) {
        j.insert("outside".into(), Value::Bool(g.chance(50)));
    }
    Value::Object(j)
}

fn clergy_request(g: &mut Rng) -> Value {
    let mut j = Request::new();
    // A third of $30,000.00 is the $10,000.00 of ten months.
    let income =
        if g.chance(25) { g.near(&[0, 3, 300_000, 1_500_000, 3_000_000, 3_600_000]) } else { g.money(&[10, 2_000_000, 6_000_000, 30_000_000]) };
    set(&mut j, "income", income);
    set(&mut j, "months", if g.chance(96) { g.below(13) } else { g.pick(&[13, 14, 100]) });
    if g.chance(85) {
        let cost = if g.chance(30) { g.near(&[income / 3, 1_000_000, income]) } else { g.money(&[1_000, 1_500_000, 4_000_000]) };
        set(&mut j, "cost", cost);
    }
    if g.chance(40) {
        set(&mut j, "claimed", g.money(&[0, 1_000, 500_000, 3_000_000]));
    }
    if g.chance(40) {
        set(&mut j, "provided", if g.chance(94) { g.below(income as u64 + 1) } else { income + 1 + g.below(3) });
    }
    if g.rarely(100) {
        j.remove(if g.chance(50) { "income" } else { "months" });
    }
    spoil(g, &mut j, &["income", "months", "cost", "claimed", "provided"]);
    Value::Object(j)
}

/// Benefits where a credit changes: the offsets of $600 and $1,000 are 9 times these, and the others are the
/// defined benefit limits of 2024 to 2027.
const BENEFIT_EDGES: [i64; 7] = [0, 6_667, 11_111, 361_000, 375_667, 393_222, 404_333];

fn pspa_request(g: &mut Rng) -> Value {
    let mut j = Request::new();
    let year = if g.chance(96) { g.pick(&[2024, 2025, 2026, 2027]) } else { g.pick(&[2023, 2028, 0]) };
    set(&mut j, "year", year);
    let mut years: Vec<Value> = Vec::new();
    let mut used: Vec<i64> = Vec::new();
    for _ in 0..if g.rarely(60) { 0 } else { 1 + g.below(6) } {
        let mut y = Request::new();
        let n = if g.chance(97) { 1995 + g.below((year.max(1995) - 1994) as u64) } else { g.pick(&[1994, year + 1, 1995, 1996, 1997]) };
        if used.contains(&n) && !g.rarely(30) {
            continue;
        }
        used.push(n);
        set(&mut y, "year", n);
        let benefit = |g: &mut Rng| if g.chance(25) { g.near(&BENEFIT_EDGES) } else { g.money(&[1_000, 60_000, 150_000, 400_000, 600_000]) };
        if g.chance(85) {
            set(&mut y, "before", benefit(g));
        }
        if g.chance(95) {
            set(&mut y, "after", benefit(g));
        }
        if g.rarely(200) {
            set(&mut y, "before", -1);
        }
        if g.rarely(300) {
            set(&mut y, "x", 1);
        }
        if g.rarely(300) {
            y.remove("year");
        }
        years.push(Value::Object(y));
    }
    if !g.rarely(100) {
        set(&mut j, "years", if g.rarely(200) { json!(5) } else { Value::Array(years) });
    }
    let method = g.pick(&["basic", "basic", "modified", "individual"]);
    if method != "basic" || g.chance(30) {
        set(&mut j, "method", if g.rarely(100) { "foreign" } else { method });
    }
    // Each method's own amounts are common. Another method's are rare, and the two sides must both refuse.
    let amount = |g: &mut Rng| g.money(&[0, 5, 100_000, 3_000_000, 40_000_000]);
    for (k, methods) in [("transfers", &["basic", "modified"][..]), ("excess", &["basic"]), ("nonVested", &["modified"]), ("paid", &["modified"])] {
        if g.chance(if methods.contains(&method) { 50 } else { 1 }) {
            set(&mut j, k, amount(g));
        }
    }
    let individual = method == "individual";
    for k in ["assets", "service", "age", "liability"] {
        if g.chance(if individual { 98 } else { 1 }) {
            let v = match k {
                "service" => g.below(45),
                "age" => {
                    if g.chance(95) {
                        19 + g.below(60)
                    } else {
                        g.pick(&[0, 18, 19, 52, 53, 54])
                    }
                }
                _ => g.money(&[0, 1_000_000, 50_000_000, 400_000_000]),
            };
            set(&mut j, k, v);
        }
    }
    // The savings of an individual plan are rounded to the cent and then to the dollar. The first rounding shows
    // only if the quotient is within half a cent under 50 cents, so aim there now and then.
    if let (true, Some(service), Some(age)) =
        (individual && g.chance(30), j.get("service").and_then(Value::as_i64), j.get("age").and_then(Value::as_i64))
    {
        if 0 < service && 18 < age {
            let dollars = g.money(&[1_000, 300_000, 4_000_000]);
            set(&mut j, "assets", ((200 * dollars + 99) * 35.min(age - 18) + 1 + g.below(3)) / (2 * service) + g.below(2));
            set(&mut j, "liability", g.money(&[400_000_000]));
        }
    }
    let room = g.chance(if individual { 97 } else { 60 });
    if room {
        set(&mut j, "room", g.money(&[0, 1_000_000, 6_000_000, 60_000_000]) - g.money(&[0, 0, 900_000, 4_000_000]));
    }
    for k in ["accumulated", "withdrawals", "reversal"] {
        if g.chance(if room { 40 } else { 1 }) {
            set(&mut j, k, g.money(&[0, 100_000, 2_000_000]));
        }
    }
    if g.rarely(300) {
        set(&mut j, "room", 1.5);
    }
    spoil(
        g,
        &mut j,
        &["year", "transfers", "excess", "nonVested", "paid", "assets", "service", "age", "liability", "accumulated", "withdrawals", "reversal"],
    );
    Value::Object(j)
}

/// Sends `cases` requests to `oracle <command>` and to the library, and compares the answers.
fn agree(command: &str, request: fn(&mut Rng) -> Value, run: fn(&Value) -> Result<Output, Refusal>) {
    let Some(oracle) = std::env::var_os("PAYROLL_ORACLE") else {
        eprintln!("skipped: PAYROLL_ORACLE is not set");
        return;
    };
    let number = |k: &str, dflt: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(dflt);
    let (cases, seed) = (number("PAYROLL_DIFF_CASES", 20_000) as usize, number("PAYROLL_DIFF_SEED", 1));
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

    let (mut accepted, mut library, mut adapter, mut bad) = (0, 0, 0, Vec::new());
    for (request, answer) in requests.iter().zip(&answers) {
        let refused = answer.get("error");
        match (run(request), refused) {
            (Err(Refusal::Library(_)), Some(_)) => library += 1,
            (Err(Refusal::Adapter(_)), Some(_)) => adapter += 1,
            (Err(why), None) => bad.push(format!("refused by {why}, but the oracle accepts\n  {request}")),
            (Ok(_), Some(why)) => bad.push(format!("accepted, but the oracle refuses: {why}\n  {request}")),
            (Ok(got), None) => {
                accepted += 1;
                let diff = differences(answer, &got);
                if !diff.is_empty() {
                    bad.push(format!("{}\n  {request}", diff.join("; ")));
                }
            }
        }
    }
    println!(
        "{command}: {cases} requests with seed {seed}: {accepted} accepted, {} refused ({library} by the library, {adapter} by the adapter), {} differ",
        library + adapter,
        bad.len()
    );
    assert!(bad.is_empty(), "{command}: {} of {cases} requests differ\n{}", bad.len(), bad[..bad.len().min(15)].join("\n"));
    assert!(accepted * 3 > cases, "{command}: too few requests were accepted to test much: {accepted} of {cases}");
}

#[test]
fn payroll_tax_agrees_with_the_oracle() {
    agree("payroll-tax", payroll_tax_request, yearly::payroll_tax);
}

#[test]
fn territorial_agrees_with_the_oracle() {
    agree("territorial", territorial_request, yearly::territorial);
}

#[test]
fn clergy_agrees_with_the_oracle() {
    agree("clergy", clergy_request, yearly::clergy);
}

#[test]
fn pspa_agrees_with_the_oracle() {
    agree("pspa", pspa_request, yearly::pspa);
}
