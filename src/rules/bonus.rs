//! A regular pay with a bonus or a retroactive increase (`TaxLean/Rules/Bonus.lean`).
//!
//! The tax on the bonus is the annual tax with the bonus less the annual tax without it.

use super::annual;
use super::deduction::{self as d, Input as Pay};
use crate::arith::{mul_div, round_div};
use crate::params::Edition;

/// A regular pay with a bonus.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Input {
    pub pay: Pay,
    /// `B`: the bonus payable now.
    pub b: i64,
    /// `F3`: deductions taken from this bonus.
    pub f3: i64,
    /// `B1`: bonuses paid earlier in the year.
    pub b1: i64,
    /// `F4`: deductions taken from those earlier bonuses.
    pub f4: i64,
    /// `F5BYTD`: CPP additional contributions deducted from earlier bonuses.
    pub f5bytd: i64,
    /// The most recent regular pay, when there is none now.
    pub last: i64,
}

/// CPP at the full rate on an amount, with no exemption.
pub(crate) fn cpp_on(e: &Edition, amount: i64) -> i64 {
    round_div(e.cpp.rate * amount, 10000)
}

/// EI on an amount.
pub(crate) fn ei_on(e: &Edition, amount: i64) -> i64 {
    round_div(e.ei.rate * amount, 10000).max(0)
}

/// The base-rate share of a CPP contribution.
pub(crate) fn base_share(e: &Edition, c: i64) -> i64 {
    round_div(e.cpp.base_rate * c, e.cpp.rate)
}

/// `C`: CPP for the period, on regular pay and bonus, with one exemption and one rounding.
pub(crate) fn c(e: &Edition, y: &Input) -> i64 {
    (d::cpp_max_total(e, &y.pay) - y.pay.d).min(d::cpp_regular(e, y.pay.i + y.pay.adj_pi + y.b - d::exemption_for(e, &y.pay))).max(0)
}

/// `C2`: CPP2 for the period, on regular pay and bonus.
pub(crate) fn c2(e: &Edition, y: &Input) -> i64 {
    (d::cpp_max2(e, &y.pay) - y.pay.d2)
        .min(round_div(e.cpp.rate2 * (y.pay.piytd + (y.pay.i + y.pay.adj_gross) + y.b - d::w(e, &y.pay)), 10000))
        .max(0)
}

/// `EI`: the premium for the period, on regular pay and bonus.
pub(crate) fn ei(e: &Edition, y: &Input) -> i64 {
    if y.pay.moved {
        d::ei_moved(e, y.pay.i + y.pay.adj_ie + y.b, y.pay.ieytd)
    } else {
        (e.ei.max_premium - y.pay.d1).min(d::ei_regular(e, y.pay.i + y.pay.adj_ie + y.b)).max(0)
    }
}

/// `F5`: the CPP additional contributions.
pub(crate) fn f5(e: &Edition, y: &Input) -> i64 {
    round_div(d::add_rate(e) * c(e, y), e.cpp.rate) + c2(e, y)
}

/// `F5A`: the share of `F5` that belongs to the regular pay.
pub(crate) fn f5a(e: &Edition, y: &Input) -> i64 {
    mul_div(f5(e, y), y.pay.i + y.pay.adj_gross, y.pay.i + y.pay.adj_gross + y.b)
}

/// `F5B`: the share of `F5` that belongs to the bonus.
pub(crate) fn f5b(e: &Edition, y: &Input) -> i64 {
    f5(e, y) - f5a(e, y)
}

/// Annual taxable income from the regular pay alone.
pub(crate) fn a_reg(e: &Edition, y: &Input) -> i64 {
    y.pay.p * (y.pay.i - y.pay.f - y.pay.f2 - f5a(e, y) - y.pay.u1) - y.pay.extras.deductions()
}

/// CPP credit base for the tax on the regular pay.
pub(crate) fn reg_cpp_base(e: &Edition, y: &Input) -> i64 {
    d::cpp_base_text(e, &y.pay, c(e, y), base_share(e, y.pay.p * d::c(e, &y.pay)))
}

/// EI credit base for the tax on the regular pay.
pub(crate) fn reg_ei_base(e: &Edition, y: &Input) -> i64 {
    d::ei_base_text(e, &y.pay, ei(e, y), y.pay.i + y.pay.adj_ie + y.b, y.pay.p * d::ei(e, &y.pay))
}

/// Annual federal tax on the regular pay.
pub(crate) fn reg_t1(e: &Edition, y: &Input) -> i64 {
    annual::fed_tax(e, y.pay.tc, a_reg(e, y), reg_cpp_base(e, y), reg_ei_base(e, y), y.pay.p * y.pay.i, &y.pay.extras)
}

/// Annual provincial tax on the regular pay.
pub(crate) fn reg_t2(e: &Edition, y: &Input) -> i64 {
    annual::prov_tax(e, y.pay.province, y.pay.tcp, a_reg(e, y), reg_cpp_base(e, y), reg_ei_base(e, y), y.pay.p * y.pay.i, &y.pay.extras)
}

/// Base CPP contribution on a bonus, for the credit.
pub(crate) fn bonus_cpp_base(e: &Edition, amount: i64) -> i64 {
    base_share(e, cpp_on(e, amount))
}

/// The basic exemption in the bonus steps. The most recent pay had one, even if this pay has none.
fn step_exemption(e: &Edition, y: &Input) -> i64 {
    if y.last == 0 {
        d::exemption_for(e, &y.pay)
    } else {
        d::cpp_exemption(e, y.pay.p)
    }
}

/// CPP credit base in a bonus step. `extra` is the base contribution on the bonuses counted there.
pub(crate) fn step_cpp_base(e: &Edition, y: &Input, extra: i64) -> i64 {
    d::cpp_base_text(e, &y.pay, c(e, y), y.pay.p * base_share(e, cpp_on(e, y.pay.i + y.last + y.pay.adj_pi - step_exemption(e, y)).max(0)) + extra)
}

/// EI credit base in a bonus step. `extra` is the premium on the bonuses counted there.
pub(crate) fn step_ei_base(e: &Edition, y: &Input, extra: i64) -> i64 {
    d::ei_base_text(e, &y.pay, ei(e, y), y.pay.i + y.pay.adj_ie + y.b, y.pay.p * ei_on(e, y.pay.i + y.last + y.pay.adj_ie) + extra)
}

/// Step 2 income: annual taxable income without the bonus payable now.
pub(crate) fn a2(e: &Edition, y: &Input) -> i64 {
    (a_reg(e, y) + y.pay.p * y.last).max(0) + (y.b1 - y.f4 - y.f5bytd).max(0)
}

/// Step 1 income: annual taxable income with the bonus payable now.
pub(crate) fn a1(e: &Edition, y: &Input) -> i64 {
    a2(e, y) + (y.b - y.f3 - f5b(e, y)).max(0)
}

fn income2(y: &Input) -> i64 {
    y.pay.p * (y.pay.i + y.last) + y.b1
}

fn step2_t1(e: &Edition, y: &Input) -> i64 {
    annual::fed_tax(
        e,
        y.pay.tc,
        a2(e, y),
        step_cpp_base(e, y, bonus_cpp_base(e, y.b1)),
        step_ei_base(e, y, ei_on(e, y.b1)),
        income2(y),
        &y.pay.extras,
    )
}

fn step1_t1(e: &Edition, y: &Input) -> i64 {
    annual::fed_tax(
        e,
        y.pay.tc,
        a1(e, y),
        step_cpp_base(e, y, bonus_cpp_base(e, y.b1) + bonus_cpp_base(e, y.b)),
        step_ei_base(e, y, ei_on(e, y.b1) + ei_on(e, y.b)),
        income2(y) + y.b,
        &y.pay.extras,
    )
}

fn step2_t2(e: &Edition, y: &Input) -> i64 {
    annual::prov_tax(
        e,
        y.pay.province,
        y.pay.tcp,
        a2(e, y),
        step_cpp_base(e, y, bonus_cpp_base(e, y.b1)),
        step_ei_base(e, y, ei_on(e, y.b1)),
        income2(y),
        &y.pay.extras,
    )
}

fn step1_t2(e: &Edition, y: &Input) -> i64 {
    annual::prov_tax(
        e,
        y.pay.province,
        y.pay.tcp,
        a1(e, y),
        step_cpp_base(e, y, bonus_cpp_base(e, y.b1) + bonus_cpp_base(e, y.b)),
        step_ei_base(e, y, ei_on(e, y.b1) + ei_on(e, y.b)),
        income2(y) + y.b,
        &y.pay.extras,
    )
}

/// Annual taxable income at or below this gets the flat rate: `$5,000`.
pub(crate) const FLAT_LIMIT: i64 = 500000;

/// Federal tax on the bonus, never negative.
pub(crate) fn fed_bonus(e: &Edition, y: &Input) -> i64 {
    if a1(e, y) <= FLAT_LIMIT {
        round_div(10 * (y.b - y.f3), 100).max(0)
    } else {
        (step1_t1(e, y) - step2_t1(e, y)).max(0)
    }
}

/// Provincial tax on the bonus, never negative.
pub(crate) fn prov_bonus(e: &Edition, y: &Input) -> i64 {
    if a1(e, y) <= FLAT_LIMIT {
        round_div(5 * (y.b - y.f3), 100).max(0)
    } else {
        (step1_t2(e, y) - step2_t2(e, y)).max(0)
    }
}

/// The tax on the regular pay and on the bonus, and the contributions.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Output {
    pub fed: i64,
    pub prov: i64,
    pub fed_b: i64,
    pub prov_b: i64,
}

pub(crate) fn deductions(e: &Edition, y: &Input) -> Output {
    Output { fed: round_div(reg_t1(e, y), y.pay.p), prov: round_div(reg_t2(e, y), y.pay.p), fed_b: fed_bonus(e, y), prov_b: prov_bonus(e, y) }
}
