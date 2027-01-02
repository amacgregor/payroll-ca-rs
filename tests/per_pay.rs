//! Every per-pay case of lean-payroll-ca: the result must match `expected`, and `errors.jsonl` must be refused.

mod common;

use common::per_pay::{differences, run};
use common::{count, read_cases};

/// Checks every case of a file, and that the file has the number of cases in `summary.json`.
fn check(file: &str) {
    let cases = read_cases(file);
    assert_eq!(cases.len(), count(file), "{file}: summary.json has another number of cases");
    let mut bad = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        match run(&case["input"]) {
            Err(why) => bad.push(format!("line {}: refused: {why}\n  {}", i + 1, case["input"])),
            Ok((r, x)) => {
                let diff = differences(&case["expected"], &r, &x);
                if !diff.is_empty() {
                    bad.push(format!("line {}: {}\n  {}", i + 1, diff.join("; "), case["input"]));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{file}: {} of {} cases differ\n{}", bad.len(), cases.len(), bad[..bad.len().min(12)].join("\n"));
}

macro_rules! files {
    ($($name:ident: $file:literal,)*) => { $(#[test] fn $name() { check($file); })* };
}

files! {
    edition_2024_01: "2024-01.jsonl",
    edition_2025_01: "2025-01.jsonl",
    edition_2025_07: "2025-07.jsonl",
    edition_2026_01: "2026-01.jsonl",
    edition_2026_07: "2026-07.jsonl",
    edition_2027_01: "2027-01.jsonl",
    formula_claims: "formula-claims.jsonl",
    t4127_only: "t4127-only.jsonl",
    brackets: "brackets.jsonl",
    quebec_webras: "quebec-webras.jsonl",
    quebec_rules: "quebec-rules.jsonl",
    lump_alone: "lump-alone.jsonl",
    employer: "employer.jsonl",
}

#[test]
fn errors() {
    let cases = read_cases("errors.jsonl");
    let accepted: Vec<String> = cases.iter().filter(|c| run(&c["input"]).is_ok()).map(|c| format!("{}: {}", c["error"], c["input"])).collect();
    assert!(accepted.is_empty(), "{} of {} requests were not refused\n{}", accepted.len(), cases.len(), accepted.join("\n"));
}

/// `docs/field-reference.md` has every name that the adapter reads from a case.
#[test]
fn reference_has_every_field() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/field-reference.md")).unwrap();
    let missing: Vec<&str> = common::per_pay::keys().into_iter().filter(|k| !text.contains(&format!("`{k}`"))).collect();
    assert!(missing.is_empty(), "not in docs/field-reference.md: {missing:?}. Run scripts/field_reference.py");
}
