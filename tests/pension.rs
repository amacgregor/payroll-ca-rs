//! Every past service pension adjustment case of lean-payroll-ca: the result must match `expected`, and
//! `pspa-errors.jsonl` must be refused.

mod common;
mod yearly;

use common::{count, read_cases};

#[test]
fn cases() {
    let file = "pspa.jsonl";
    yearly::check(file, yearly::pspa, &[], &read_cases(file), count(file));
}

#[test]
fn errors() {
    let file = "pspa-errors.jsonl";
    yearly::check_refused(file, yearly::pspa, &read_cases(file), count(file));
}
