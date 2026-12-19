//! The edition for a pay date: every date in `editions.json`.

mod common;

use payroll_ca::Edition;

#[test]
fn every_date_in_editions_json() {
    let v = common::read_json("editions.json");
    assert_eq!(v["specVersion"], payroll_ca::SPEC_VERSION);
    let dates = v["dates"].as_array().unwrap();
    assert!(!dates.is_empty());
    for case in dates {
        let d: Vec<i64> = case["date"].as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect();
        let got = Edition::for_date(d[0] as i32, d[1] as u32, d[2] as u32).map(|e| e.id);
        assert_eq!(got, case["edition"].as_str(), "{d:?}");
    }
}

#[test]
fn every_edition_has_a_name() {
    for e in payroll_ca::data::EDITIONS.iter() {
        assert_eq!(Edition::named(e.id).map(|x| x.effective), Some(e.effective));
    }
}
