//! Every clergy residence deduction case of lean-payroll-ca: the result must match `expected`, and
//! `clergy-errors.jsonl` must be refused.

mod common;
mod yearly;

use common::{count, read_cases};

#[test]
fn cases() {
    let file = "clergy.jsonl";
    yearly::check(file, yearly::clergy, &[], &read_cases(file), count(file));
}

#[test]
fn errors() {
    let file = "clergy-errors.jsonl";
    yearly::check_refused(file, yearly::clergy, &read_cases(file), count(file));
}
