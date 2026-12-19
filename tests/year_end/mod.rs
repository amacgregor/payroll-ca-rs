//! Builds the year-end requests from a case's `input`, as the oracle of lean-payroll-ca reads it (`Oracle.lean`),
//! and writes a result as the oracle writes it. `tests/review.rs`, `tests/slips.rs`, `tests/summary.rs` and
//! `tests/differential_year_end.rs` share these adapters.
//!
//! An adapter refuses only what the typed API cannot express: a key that it does not know, a value of the wrong
//! type, a missing argument of a constructor, and a default that is given where it has no place. Everything
//! else goes to the library, which must refuse what the oracle refuses.
#![allow(dead_code)]

pub mod review;
pub mod slips;
pub mod summary;

use payroll_ca::Error;
use serde_json::{Map, Value};

/// Who refused a request.
#[derive(Debug)]
pub enum Refused {
    /// The typed API cannot express the request.
    Adapter(String),
    /// The library refused it.
    Library(Error),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Adapter(why) => write!(f, "the adapter: {why}"),
            Refused::Library(why) => write!(f, "the library: {why}"),
        }
    }
}

impl From<Error> for Refused {
    fn from(e: Error) -> Refused {
        Refused::Library(e)
    }
}

impl From<String> for Refused {
    fn from(why: String) -> Refused {
        Refused::Adapter(why)
    }
}

/// The object of a request.
pub fn object<'a>(j: &'a Value, what: &str) -> Result<&'a Map<String, Value>, String> {
    j.as_object().ok_or(format!("{what} must be an object"))
}

/// A whole number.
pub fn whole(k: &str, v: &Value) -> Result<i64, String> {
    v.as_i64().ok_or(format!("{k} must be a whole number that fits 64 bits"))
}

/// Checks that an object has only these keys, and that those in `numbers` are whole numbers.
pub fn keys(o: &Map<String, Value>, numbers: &[&str], others: &[&str]) -> Result<(), String> {
    for (k, v) in o {
        if numbers.contains(&k.as_str()) {
            whole(k, v)?;
        } else if !others.contains(&k.as_str()) {
            return Err(format!("unknown field {k}"));
        }
    }
    Ok(())
}

/// A whole number of an object, if the key is there. Call `keys` first.
pub fn opt(o: &Map<String, Value>, k: &str) -> Option<i64> {
    o.get(k).and_then(Value::as_i64)
}

/// A whole number that a constructor needs.
pub fn need(o: &Map<String, Value>, k: &str) -> Result<i64, String> {
    opt(o, k).ok_or(format!("missing field {k}"))
}

/// The year, which the API has in 32 bits.
pub fn year(o: &Map<String, Value>) -> Result<i32, String> {
    i32::try_from(need(o, "year")?).map_err(|_| "year does not fit 32 bits".to_string())
}

/// `true` or `false`, and `false` if the key is not there.
pub fn flag(o: &Map<String, Value>, k: &str) -> Result<bool, String> {
    match o.get(k) {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("{k} must be true or false")),
    }
}

/// Puts an amount in a result, if there is one.
pub fn put(o: &mut Map<String, Value>, k: &str, v: Option<i64>) {
    if let Some(v) = v {
        o.insert(k.to_string(), v.into());
    }
}

/// Every difference between what the oracle has and what the library gave, by key. A key on one side only is
/// a difference.
pub fn differences(expected: &Value, got: &Value) -> Vec<String> {
    let mut out = Vec::new();
    compare("", expected, got, &mut out);
    out
}

fn compare(path: &str, expected: &Value, got: &Value, out: &mut Vec<String>) {
    match (expected, got) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in a {
                match b.get(k) {
                    Some(w) => compare(&format!("{path}{k}."), v, w, out),
                    None => out.push(format!("{path}{k}: expected {v}, got nothing")),
                }
            }
            for (k, w) in b {
                if !a.contains_key(k) {
                    out.push(format!("{path}{k}: expected nothing, got {w}"));
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (v, w)) in a.iter().zip(b).enumerate() {
                compare(&format!("{path}{i}."), v, w, out);
            }
        }
        _ if expected == got => {}
        _ => out.push(format!("{}: expected {expected}, got {got}", path.trim_end_matches('.'))),
    }
}

/// How a file of cases went.
#[derive(Debug, Default)]
pub struct Tally {
    pub matched: usize,
    pub by_library: usize,
    pub by_adapter: usize,
}

/// Checks every case of a file against `expected`, and that the file has the number of cases in `summary.json`.
pub fn check_cases(file: &str, run: impl Fn(&Value) -> Result<Value, Refused>) -> usize {
    let cases = crate::common::read_cases(file);
    assert_eq!(cases.len(), crate::common::count(file), "{file}: summary.json has another number of cases");
    let mut bad = Vec::new();
    for (i, case) in cases.iter().enumerate() {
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
    cases.len()
}

/// Checks that every request of a file is refused, and says who refused how many.
pub fn check_errors(file: &str, run: impl Fn(&Value) -> Result<Value, Refused>) -> Tally {
    let cases = crate::common::read_cases(file);
    assert_eq!(cases.len(), crate::common::count(file), "{file}: summary.json has another number of cases");
    let (mut tally, mut accepted) = (Tally::default(), Vec::new());
    for case in &cases {
        match run(&case["input"]) {
            Ok(_) => accepted.push(format!("{}: {}", case["error"], case["input"])),
            Err(Refused::Library(_)) => tally.by_library += 1,
            Err(Refused::Adapter(_)) => tally.by_adapter += 1,
        }
    }
    assert!(accepted.is_empty(), "{file}: {} of {} requests were not refused\n{}", accepted.len(), cases.len(), accepted.join("\n"));
    println!("{file}: {} refused by the library, {} by the adapter, of {}", tally.by_library, tally.by_adapter, cases.len());
    tally
}
