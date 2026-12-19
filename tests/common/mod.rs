//! Reads the cases of lean-payroll-ca. They are not in the crate: `PAYROLL_SPEC_VECTORS_DIR`
//! names their folder, and `../lean-payroll-ca/vectors` is the default.
#![allow(dead_code)]

pub mod per_pay;

use serde_json::Value;
use std::path::PathBuf;

pub fn dir() -> PathBuf {
    match std::env::var_os("PAYROLL_SPEC_VECTORS_DIR") {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../lean-payroll-ca/vectors"),
    }
}

fn read(name: &str) -> String {
    let path = dir().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}. Set PAYROLL_SPEC_VECTORS_DIR", path.display()))
}

pub fn read_json(name: &str) -> Value {
    serde_json::from_str(&read(name)).unwrap()
}

/// The cases of a `.jsonl` file, one for each line.
pub fn read_cases(name: &str) -> Vec<Value> {
    read(name).lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect()
}

/// The number of cases that `summary.json` gives for a file.
pub fn count(name: &str) -> usize {
    read_json("summary.json")["files"][name]["cases"].as_u64().unwrap() as usize
}
