//! Every case of `pier.jsonl`: the CRA's yearly review of a T4 slip must match `expected`, and `pier-errors.jsonl`
//! must be refused.

mod common;
mod year_end;

use payroll_ca::review::Slip;
use payroll_ca::{Error, Place, Province};
use year_end::review::run;

#[test]
fn pier() {
    assert_eq!(year_end::check_cases("pier.jsonl", run), 546);
}

#[test]
fn pier_errors() {
    let tally = year_end::check_errors("pier-errors.jsonl", run);
    // The adapter refuses only what the types rule out: a missing year or province, a province that is not one,
    // a number that is not whole, and a field that the request does not have.
    assert_eq!((tally.by_library, tally.by_adapter), (10, 6));
}

/// Each refusal has its own variant.
#[test]
fn refusals() {
    let on = Slip::new(2027, Place::Other(Province::ON));
    assert_eq!(Slip::new(2023, Place::Other(Province::ON)).review(), Err(Error::NoEdition));
    assert_eq!(on.pensionable_months(13).review(), Err(Error::PensionableMonths));
    assert_eq!(on.pensionable_months(0).pays(26, 1).pensionable_earnings(100).review(), Err(Error::PensionableEarnings));
    assert_eq!(on.pays(26, 0).pensionable_earnings(100).review(), Err(Error::PensionableEarnings));
    assert_eq!(on.pensionable_months(6).pensionable_earnings(100).review(), Err(Error::PensionablePays));
    assert_eq!(Slip { pay_periods: Some(26), ..on }.review(), Err(Error::PensionablePays));
    assert_eq!(on.pays(0, 0).review(), Err(Error::PayPeriods));
    assert_eq!(on.insurable_earnings(-1).review(), Err(Error::Negative("insurable_earnings")));
    let quebec = Slip::new(2027, Place::Quebec);
    assert_eq!(quebec.pensionable_earnings(100).review(), Err(Error::NotInQuebec("pensionable_earnings")));
    assert_eq!(quebec.pensionable_months(6).review(), Err(Error::NotInQuebec("pensionable_months")));
    assert_eq!(quebec.pays(26, 26).review(), Err(Error::NotInQuebec("pay_periods")));
}

/// A slip for Quebec is checked for EI only, at Quebec's rate.
#[test]
fn quebec_has_ei_only() {
    let r = Slip::new(2026, Place::Quebec).ei(32_637).insurable_earnings(2_510_490).review().unwrap();
    assert_eq!((r.cpp_required, r.cpp_short, r.cpp_over, r.cpp2_required, r.cpp2_short, r.cpp2_over), (None, None, None, None, None, None));
    assert_eq!((r.ei_required, r.ei_short, r.ei_over, r.owed), (32_636, 0, 1, 0));
}

/// The employer owes both shares of a shortfall: twice the CPP, and the EI with its multiple.
#[test]
fn the_employer_owes_both_shares() {
    let r = Slip::new(2027, Place::Other(Province::ON))
        .pensionable_earnings(1_000_000)
        .insurable_earnings(1_000_000)
        .ei_multiple(12_000)
        .review()
        .unwrap();
    let (cpp, ei) = (r.cpp_short.unwrap(), r.ei_short);
    assert!(0 < cpp && 0 < ei);
    assert_eq!(r.owed, 2 * cpp + ei + payroll_ca::round_div(12_000 * ei, 10_000));
}
