//! Pay that varies: T4127 Option 2 (`TaxLean/Rules/Cumulative.lean`).

use super::annual;
use super::bonus::{self as b, Input as Bonus};
use super::deduction as d;
use super::quebec;
use crate::arith::round_div;
use crate::params::Edition;

/// `S1 × amount`, where `S1` is total periods over periods so far.
fn project(total: i64, n: i64, amount: i64) -> i64 {
    round_div(total * amount, n)
}

/// A pay, and what came before it this year. The year-to-date amounts do not include this pay.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Input {
    pub now: Bonus,
    pub n: i64,
    pub total: i64,
    pub iytd: i64,
    pub fytd: i64,
    pub f2ytd: i64,
    pub f5aytd: i64,
    pub u1ytd: i64,
    pub m: i64,
    pub m1: i64,
    pub adj_piytd: i64,
    pub adj_ieytd: i64,
    pub adj_ipytd: i64,
}

fn pay(z: &Input) -> i64 {
    z.now.pay.i + z.iytd
}

fn taxable(e: &Edition, z: &Input) -> i64 {
    pay(z) - (z.now.pay.f + z.fytd) - (z.now.pay.f2 + z.f2ytd) - (b::f5a(e, &z.now) + z.f5aytd) - (z.now.pay.u1 + z.u1ytd)
}

/// `A`, projected annual taxable income, without the bonus payable now.
pub(crate) fn a(e: &Edition, z: &Input) -> i64 {
    (project(z.total, z.n, taxable(e, z)) + (z.now.b1 - z.now.f4 - z.now.f5bytd) - z.now.pay.extras.deductions()).max(0)
}

/// `A` with the bonus payable now.
pub(crate) fn ab(e: &Edition, z: &Input) -> i64 {
    (project(z.total, z.n, taxable(e, z)) + (z.now.b1 - z.now.f4 - z.now.f5bytd) - z.now.pay.extras.deductions()
        + (z.now.b - z.now.f3 - b::f5b(e, &z.now)))
    .max(0)
}

/// Projected annual pay, with `bonus` on top. `adj` is what the earnings wanted have more than the pay.
fn annual_pay(z: &Input, bonus: i64, adj: i64) -> i64 {
    project(z.total, z.n, pay(z) + adj) + bonus
}

fn cpp_base(e: &Edition, z: &Input, bonus: i64) -> i64 {
    d::cpp_max_base(e, &z.now.pay)
        .min(round_div(e.cpp.base_rate * (annual_pay(z, bonus, z.now.pay.adj_pi + z.adj_piytd) - e.cpp.exemption), 10000).max(0))
}

fn ei_base(e: &Edition, z: &Input, bonus: i64) -> i64 {
    e.ei.max_premium.min(round_div(e.ei.rate * annual_pay(z, bonus, z.now.pay.adj_ie + z.adj_ieytd), 10000))
}

/// `T1 + T2` on annual taxable income `a`, with `bonus` in the year's pay.
fn annual_tax(e: &Edition, z: &Input, a: i64, bonus: i64) -> i64 {
    let x = &z.now.pay;
    let (cb, eb, inc) = (cpp_base(e, z, bonus), ei_base(e, z, bonus), annual_pay(z, bonus, 0));
    annual::fed_tax(e, x.tc, a, cb, eb, inc, &x.extras) + annual::prov_tax(e, x.province, x.tcp, a, cb, eb, inc, &x.extras)
}

/// `T1` for an employee in Quebec, federal tax only.
fn quebec_annual_tax(e: &Edition, z: &Input, a: i64, bonus: i64) -> i64 {
    let q = e.for_quebec();
    let x = &z.now.pay;
    quebec::t1(
        e,
        x.tc,
        a,
        cpp_base(&q, z, bonus),
        ei_base(&q, z, bonus),
        quebec::qpip_base(e, quebec::qpip_on(e, annual_pay(z, bonus, x.adj_ip + z.adj_ipytd))),
        annual_pay(z, bonus, 0),
        &x.extras,
    )
}

/// `T` without `L`: `(annual tax − M1) / S1 − M`, never negative.
fn period_tax(total: i64, n: i64, annual: i64, m: i64, m1: i64) -> i64 {
    (round_div((annual - m1) * n, total) - m).max(0)
}

/// Tax on this pay, without the extra tax `L`.
pub(crate) fn tax(e: &Edition, z: &Input) -> i64 {
    period_tax(z.total, z.n, annual_tax(e, z, a(e, z), z.now.b1), z.m, z.m1)
}

/// `TB`: tax on the bonus payable now, never negative.
pub(crate) fn bonus_tax(e: &Edition, z: &Input) -> i64 {
    (annual_tax(e, z, ab(e, z), z.now.b1 + z.now.b) - annual_tax(e, z, a(e, z), z.now.b1)).max(0)
}

/// Federal tax on this pay in Quebec, without `L`.
pub(crate) fn quebec_tax(e: &Edition, z: &Input) -> i64 {
    let q = e.for_quebec();
    period_tax(z.total, z.n, quebec_annual_tax(e, z, a(&q, z), z.now.b1), z.m, z.m1)
}

/// Federal tax on the bonus payable now, in Quebec.
pub(crate) fn quebec_bonus_tax(e: &Edition, z: &Input) -> i64 {
    let q = e.for_quebec();
    (quebec_annual_tax(e, z, ab(&q, z), z.now.b1 + z.now.b) - quebec_annual_tax(e, z, a(&q, z), z.now.b1)).max(0)
}
