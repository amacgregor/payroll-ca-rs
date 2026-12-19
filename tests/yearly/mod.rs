//! Builds the requests of the yearly calculations from a case's `input`, as the oracle of lean-payroll-ca reads
//! it (`runPayrollTax`, `runClergy` and `runPspa` in `Oracle.lean`), and writes each result as the oracle does.
//!
//! Every request goes through the public API. The adapter refuses only what the typed API cannot say: a field
//! that is missing, of the wrong type or unknown, and a province that `Province` does not have.
#![allow(dead_code)]

use payroll_ca::pension::{Method, PastService};
use payroll_ca::{clergy, payroll_tax, Error, Province};
use serde_json::{json, Map, Value};

/// Who refused a request.
#[derive(Debug)]
pub enum Refusal {
    /// The typed API cannot say the request.
    Adapter(String),
    /// The library refused it.
    Library(Error),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Adapter(why) => write!(f, "the adapter: {why}"),
            Refusal::Library(why) => write!(f, "the library: {why}"),
        }
    }
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Library(e)
    }
}

fn adapter<T>(why: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal::Adapter(why.into()))
}

/// A result under the spec's names, as the oracle writes it.
pub type Output = Map<String, Value>;
type Input = Map<String, Value>;

fn object<'a>(v: &'a Value, what: &str) -> Result<&'a Input, Refusal> {
    match v.as_object() {
        Some(o) => Ok(o),
        None => adapter(format!("{what} must be an object")),
    }
}

/// A whole number, of any sign. The library refuses the negative ones.
fn whole(j: &Input, k: &str) -> Result<Option<i64>, Refusal> {
    match j.get(k) {
        None => Ok(None),
        Some(v) if v.is_i64() || v.is_u64() => match v.as_i64() {
            Some(n) => Ok(Some(n)),
            None => adapter(format!("{k} is too large")),
        },
        Some(_) => adapter(format!("{k} must be a whole number")),
    }
}

fn need(j: &Input, k: &str) -> Result<i64, Refusal> {
    match whole(j, k)? {
        Some(n) => Ok(n),
        None => adapter(format!("missing field {k}")),
    }
}

fn year(n: i64, k: &str) -> Result<i32, Refusal> {
    match i32::try_from(n) {
        Ok(y) => Ok(y),
        Err(_) => adapter(format!("{k} is too large")),
    }
}

fn flag(j: &Input, k: &str) -> Result<Option<bool>, Refusal> {
    match j.get(k) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => adapter(format!("{k} must be true or false")),
    }
}

/// Refuses a key that is not in `known`, so that a field that a later `specVersion` adds fails the tests.
fn only(j: &Input, known: &[&str]) -> Result<(), Refusal> {
    match j.keys().find(|k| !known.contains(&k.as_str())) {
        Some(k) => adapter(format!("unknown field {k}")),
        None => Ok(()),
    }
}

/// The request keys of `oracle payroll-tax`.
pub const PAYROLL_TAX_KEYS: [&str; 9] = ["year", "province", "payroll", "charity", "eligible", "groupPayroll", "exemptionShare", "days", "groupDays"];

/// `oracle payroll-tax`.
pub fn payroll_tax(input: &Value) -> Result<Output, Refusal> {
    let j = object(input, "a request")?;
    only(j, &PAYROLL_TAX_KEYS)?;
    // Types first, as the oracle checks every field before it reads one.
    for k in ["year", "payroll", "groupPayroll", "exemptionShare", "days", "groupDays"] {
        whole(j, k)?;
    }
    let (charity, eligible) = (flag(j, "charity")?, flag(j, "eligible")?);
    let Some(name) = j.get("province") else { return adapter("missing field province") };
    let Some(name) = name.as_str() else { return adapter("province must be a string") };
    // `Province` has no Quebec, whose health services fund is with each pay.
    let Some(province) = Province::from_code(name) else { return adapter(format!("no province {name} in `Province`")) };
    let mut employer = payroll_tax::Employer::new(year(need(j, "year")?, "year")?, province, need(j, "payroll")?);
    if charity == Some(true) {
        employer = employer.charity();
    }
    if eligible == Some(false) {
        employer = employer.ineligible();
    }
    match (whole(j, "groupPayroll")?, whole(j, "exemptionShare")?) {
        (Some(payroll), Some(share)) => employer = employer.group(payroll, share),
        (None, None) => {}
        // `Group` has both.
        _ => return adapter("groupPayroll and exemptionShare are given together"),
    }
    if let Some(d) = whole(j, "days")? {
        employer = employer.days_in_province(d);
    }
    if let Some(d) = whole(j, "groupDays")? {
        employer = employer.group_days(d);
    }
    let t = employer.calculate()?;
    let mut o = Output::new();
    o.insert("exemption".into(), json!(t.exemption));
    o.insert("taxable".into(), json!(t.taxable));
    o.insert("rate".into(), json!(t.rate));
    o.insert("tax".into(), json!(t.tax));
    Ok(o)
}

/// The request keys of `oracle clergy`.
pub const TERRITORIAL_KEYS: [&str; 4] = ["remuneration", "days", "employed", "outside"];

/// `oracle territorial`.
pub fn territorial(input: &Value) -> Result<Output, Refusal> {
    let j = object(input, "a request")?;
    only(j, &TERRITORIAL_KEYS)?;
    for k in ["remuneration", "days", "employed"] {
        whole(j, k)?;
    }
    let mut year = payroll_ca::payroll_tax::TerritorialYear::new(need(j, "remuneration")?);
    let outside = flag(j, "outside")?;
    match (whole(j, "days")?, whole(j, "employed")?) {
        (Some(days), Some(employed)) => year = year.days(days, employed),
        (None, None) => {}
        // The typed API has the two as one pair.
        _ => return adapter("give days and employed together"),
    }
    if let Some(outside) = outside {
        year = year.outside(outside);
    }
    let t = year.calculate()?;
    let mut o = Output::new();
    o.insert("share".into(), json!(t.taxable));
    o.insert("tax".into(), json!(t.tax));
    Ok(o)
}

pub const CLERGY_KEYS: [&str; 5] = ["income", "months", "cost", "claimed", "provided"];

/// `oracle clergy`.
pub fn clergy(input: &Value) -> Result<Output, Refusal> {
    let j = object(input, "a request")?;
    only(j, &CLERGY_KEYS)?;
    for k in CLERGY_KEYS {
        whole(j, k)?;
    }
    let mut residence = clergy::Residence::new(need(j, "income")?, need(j, "months")?);
    if let Some(v) = whole(j, "cost")? {
        residence = residence.home_cost(v);
    }
    if let Some(v) = whole(j, "claimed")? {
        residence = residence.other_claims(v);
    }
    if let Some(v) = whole(j, "provided")? {
        residence = residence.provided_benefit(v);
    }
    let d = residence.calculate()?;
    let mut o = Output::new();
    o.insert("line2".into(), json!(d.third_of_income));
    o.insert("line4".into(), json!(d.monthly_allowance));
    o.insert("line5".into(), json!(d.deduction_limit));
    o.insert("line8".into(), json!(d.net_cost));
    o.insert("line10".into(), json!(d.own_home_deduction));
    o.insert("deduction".into(), json!(d.deduction));
    o.insert("taxable".into(), json!(d.taxable));
    Ok(o)
}

type Setter = fn(PastService, i64) -> PastService;

/// The amounts of `oracle pspa` that are zero or more, with the builder method of each.
const PSPA_AMOUNTS: [(&str, Setter); 11] = [
    ("transfers", PastService::transfers),
    ("excess", PastService::excess_transfers),
    ("nonVested", PastService::non_vested_credit),
    ("paid", PastService::benefits_paid),
    ("assets", PastService::other_assets),
    ("service", PastService::service_years),
    ("age", PastService::age),
    ("liability", PastService::liability),
    ("accumulated", PastService::accumulated_adjustments),
    ("withdrawals", PastService::qualifying_withdrawals),
    ("reversal", PastService::adjustment_reversal),
];

/// The request keys of `oracle pspa`, and those of a past year.
pub const PSPA_KEYS: [&str; 15] = [
    "year",
    "years",
    "method",
    "room",
    "transfers",
    "excess",
    "nonVested",
    "paid",
    "assets",
    "service",
    "age",
    "liability",
    "accumulated",
    "withdrawals",
    "reversal",
];
pub const PSPA_YEAR_KEYS: [&str; 3] = ["year", "before", "after"];

/// `oracle pspa`.
pub fn pspa(input: &Value) -> Result<Output, Refusal> {
    let j = object(input, "a request")?;
    only(j, &PSPA_KEYS)?;
    for (k, _) in PSPA_AMOUNTS {
        whole(j, k)?;
    }
    let mut event = PastService::new(year(need(j, "year")?, "year")?);
    // No `years` is a request with no past years, which the library refuses.
    if let Some(ys) = j.get("years") {
        let Some(ys) = ys.as_array() else { return adapter("years must be a list") };
        for y in ys {
            let y = object(y, "a past year")?;
            only(y, &PSPA_YEAR_KEYS)?;
            event = event.year(year(need(y, "year")?, "a past year")?, whole(y, "before")?.unwrap_or(0), whole(y, "after")?.unwrap_or(0));
        }
    }
    match j.get("method").map(Value::as_str) {
        None | Some(Some("basic")) => {}
        Some(Some("modified")) => event = event.method(Method::Modified),
        Some(Some("individual")) => event = event.method(Method::Individual),
        Some(_) => return adapter("method must be basic, modified or individual"),
    }
    for (k, set) in PSPA_AMOUNTS {
        if let Some(v) = whole(j, k)? {
            event = set(event, v);
        }
    }
    if let Some(v) = whole(j, "room")? {
        event = event.unused_room(v);
    }
    let p = event.calculate()?;
    let mut o = Output::new();
    o.insert("after".into(), json!(p.credits_after));
    o.insert("before".into(), json!(p.credits_before));
    o.insert("pspa".into(), json!(p.adjustment));
    if let Some(t) = p.required_transfer {
        o.insert("transfer".into(), json!(t));
    }
    if let Some(c) = p.certification {
        o.insert("most".into(), json!(c.maximum));
        o.insert("certified".into(), json!(c.certified));
        o.insert("withdrawal".into(), json!(c.withdrawal_needed));
    }
    Ok(o)
}

/// Where a result is not `expected`: a key with another value, a key that is missing, and a key that `expected`
/// does not have.
pub fn differences(expected: &Value, got: &Output) -> Vec<String> {
    let expected = expected.as_object().expect("expected is an object");
    let mut bad = Vec::new();
    for (k, want) in expected {
        match got.get(k) {
            Some(have) if have == want => {}
            Some(have) => bad.push(format!("{k}: {have}, expected {want}")),
            None => bad.push(format!("{k}: missing, expected {want}")),
        }
    }
    for (k, have) in got {
        if !expected.contains_key(k) {
            bad.push(format!("{k}: {have}, which expected does not have"));
        }
    }
    bad
}

/// Checks every case of a file against `expected`, and that the file has the number of cases in `summary.json`.
/// A case can have `input`, `expected` and the keys in `beside`.
pub fn check(file: &str, run: fn(&Value) -> Result<Output, Refusal>, beside: &[&str], cases: &[Value], count: usize) {
    assert_eq!(cases.len(), count, "{file}: summary.json has another number of cases");
    let mut bad = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let case_keys = case.as_object().expect("a case is an object");
        if let Some(k) = case_keys.keys().find(|k| !["input", "expected"].contains(&k.as_str()) && !beside.contains(&k.as_str())) {
            bad.push(format!("line {}: a case has the key {k}, which this test does not know", i + 1));
        }
        match run(&case["input"]) {
            Err(why) => bad.push(format!("line {}: refused by {why}\n  {}", i + 1, case["input"])),
            Ok(got) => {
                let diff = differences(&case["expected"], &got);
                if !diff.is_empty() {
                    bad.push(format!("line {}: {}\n  {}", i + 1, diff.join("; "), case["input"]));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{file}: {} of {} cases differ\n{}", bad.len(), cases.len(), bad[..bad.len().min(12)].join("\n"));
    println!("{file}: {} cases match", cases.len());
}

/// Checks that every request of a file is refused, and says who refused it.
pub fn check_refused(file: &str, run: fn(&Value) -> Result<Output, Refusal>, cases: &[Value], count: usize) -> (usize, usize) {
    assert_eq!(cases.len(), count, "{file}: summary.json has another number of cases");
    let (mut library, mut adapter, mut accepted) = (0, 0, Vec::new());
    for case in cases {
        match run(&case["input"]) {
            Ok(_) => accepted.push(format!("{}: {}", case["error"], case["input"])),
            Err(Refusal::Library(_)) => library += 1,
            Err(Refusal::Adapter(_)) => adapter += 1,
        }
    }
    assert!(accepted.is_empty(), "{file}: {} of {} requests were not refused\n{}", accepted.len(), cases.len(), accepted.join("\n"));
    println!("{file}: {} requests refused, {library} by the library and {adapter} by the adapter", cases.len());
    (library, adapter)
}
