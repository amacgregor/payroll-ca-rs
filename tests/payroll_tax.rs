//! Every yearly payroll tax case of lean-payroll-ca: the result must match `expected`, and
//! `payroll-tax-errors.jsonl` must be refused.

mod common;
mod yearly;

use common::{count, read_cases, read_json};

/// `calculator` beside a case is what British Columbia's calculator returned for the tax. The spec says to match
/// `expected` always, so the test only checks that `summary.json` counts those cases, and says how many agree.
#[test]
fn cases() {
    let file = "payroll-tax.jsonl";
    let cases = read_cases(file);
    yearly::check(file, yearly::payroll_tax, &["calculator"], &cases, count(file));
    let checked: Vec<_> = cases.iter().filter(|c| c.get("calculator").is_some()).collect();
    assert_eq!(checked.len() as u64, read_json("summary.json")["files"][file]["checked"], "{file}: summary.json has another number of checked cases");
    assert!(checked.iter().all(|c| c["calculator"].is_i64()), "{file}: calculator is not a whole number");
    let agree = checked.iter().filter(|c| c["calculator"] == c["expected"]["tax"]).count();
    println!("{file}: British Columbia's calculator gave the expected tax in {agree} of {} cases", checked.len());
}

#[test]
fn errors() {
    let file = "payroll-tax-errors.jsonl";
    yearly::check_refused(file, yearly::payroll_tax, &read_cases(file), count(file));
}

#[test]
fn territorial_cases() {
    let file = "territorial.jsonl";
    yearly::check(file, yearly::territorial, &[], &read_cases(file), count(file));
}

#[test]
fn territorial_errors() {
    let file = "territorial-errors.jsonl";
    yearly::check_refused(file, yearly::territorial, &read_cases(file), count(file));
}
