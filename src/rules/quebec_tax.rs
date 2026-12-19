//! Quebec income tax, QPP and QPIP, from Revenu Québec's guide TP-1015.F
//! (`TaxLean/Rules/QuebecTax.lean`). Names follow the guide.

use super::bonus::Input as Bonus;
use super::deduction::{self as d, Input as Pay};
use crate::arith::{cent_up, mul_div, round_div};
use crate::params::Edition;

/// What Quebec's calculation needs besides the pay itself.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Claims {
    /// `E`: personal tax credits from form TP-1015.3-V.
    pub e: i64,
    /// `Q + Q1`: amounts withheld this period for labour-sponsored fund shares.
    pub q: i64,
    /// `L`: additional tax the employee asked for.
    pub l: i64,
    /// `J + J1`: annual deductions.
    pub j: i64,
    /// `K1`: annual non-refundable credits that Revenu Québec authorized.
    pub k1: i64,
}

/// `Y`: annual Quebec tax on taxable income `i`. `fund` is the year's purchase of fund shares.
fn annual_tax(e: &Edition, c: &Claims, i: i64, fund: i64) -> i64 {
    (e.quebec.brackets.rate_tax(i) - c.k1 - round_div(14 * c.e, 100) - round_div(15 * fund, 100)).max(0)
}

/// `CS`: the QPP additional contributions for the period. `s3` is pensionable pay with any lump sum.
fn cs(e: &Edition, x: &Pay, s3: i64) -> i64 {
    d::f5(&e.for_quebec(), &Pay { i: s3, ..*x })
}

/// `H`: the deduction for workers for the period.
pub(crate) fn h(e: &Edition, p: i64, pay: i64) -> i64 {
    round_div(6 * pay, 100).min(round_div(e.quebec.workers_max, p))
}

/// `I`: annual taxable income. `csa` is the part of `CS` on regular pay.
fn taxable(e: &Edition, c: &Claims, x: &Pay, csa: i64) -> i64 {
    (x.p * (x.i - x.f - h(e, x.p, x.i) - csa) - c.j).max(0)
}

/// `S3 − B2`: pensionable pay without the lump sum.
fn pensionable(y: &Bonus) -> i64 {
    y.pay.i + y.pay.adj_pi
}

/// `CSA`: the part of `CS` on the regular pay when a lump sum is paid.
pub(crate) fn csa(e: &Edition, y: &Bonus) -> i64 {
    mul_div(cs(e, &y.pay, y.pay.i + y.b), pensionable(y), pensionable(y) + y.b)
}

/// `CSB`: the part of `CS` on the lump sum.
pub(crate) fn csb(e: &Edition, y: &Bonus) -> i64 {
    mul_div(cs(e, &y.pay, y.pay.i + y.b), y.b, pensionable(y) + y.b)
}

/// Tax on a small lump sum: 7%.
pub(crate) fn flat(y: &Bonus) -> i64 {
    round_div(7 * y.b, 100)
}

/// Year-to-date figures that method 1 needs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Accrued {
    /// `PR`: pay periods left in the year, with this one.
    pub pr: i64,
    pub g1: i64,
    pub f1: i64,
    pub h1: i64,
    pub csa1: i64,
}

/// Method 1: `H2`, the deduction for workers for the period.
fn h2(e: &Edition, y: &Bonus, g: &Accrued) -> i64 {
    round_div(6 * (y.b1 + y.b + g.g1 + y.pay.i + y.last), 100).min(round_div(e.quebec.workers_max - g.h1, g.pr))
}

/// Method 1: `I1`, annual taxable income without lump sums.
fn lump1_income(e: &Edition, c: &Claims, y: &Bonus, g: &Accrued) -> i64 {
    ((g.g1 - g.f1 - g.h1 - g.csa1) + g.pr * (y.pay.i + y.last - y.pay.f - h2(e, y, g) - csa(e, y)) - c.j).max(0)
}

/// Quebec tax on the lump sum, by method 1: the annual tax with it less the tax without it.
pub(crate) fn tax_on_lump(e: &Edition, c: &Claims, y: &Bonus, g: &Accrued) -> i64 {
    if g.g1 + g.pr * (y.pay.i + y.last) + y.b1 + y.b <= e.quebec.basic_amount {
        flat(y)
    } else {
        let before = lump1_income(e, c, y, g) + (y.b1 - y.f4) - y.f5bytd;
        (annual_tax(e, c, before + (y.b - y.f3) - csb(e, y), y.pay.p * c.q) - annual_tax(e, c, before, y.pay.p * c.q)).max(0)
    }
}

/// Quebec tax on the pay, without any lump sum paid with it.
pub(crate) fn tax_on_pay(e: &Edition, c: &Claims, y: &Bonus) -> i64 {
    (round_div(annual_tax(e, c, taxable(e, c, &y.pay, csa(e, y)), y.pay.p * c.q), y.pay.p) + c.l).max(0)
}

/// Section 2.2. Totals run from the start of the year and include this period.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cumulative {
    pub p: i64,
    pub n: i64,
    /// `G`: total pay, without lump sums.
    pub g: i64,
    pub f: i64,
    pub csa: i64,
    /// `B`: total lump sums.
    pub b: i64,
    pub csb: i64,
    /// `M`: Quebec tax already withheld, without `L`.
    pub m: i64,
}

impl Cumulative {
    /// The same totals without this period's lump sum `b` and its share `csb` of the additional QPP.
    pub(crate) fn without(&self, b: i64, csb: i64) -> Cumulative {
        Cumulative { b: self.b - b, csb: self.csb - csb, ..*self }
    }
}

/// What a commission adds to `G`: the commission times the percentage on form TP-1015.R.13.1-V.
pub(crate) fn commission_pay(commission: i64, percentage: i64) -> i64 {
    round_div(commission * percentage, 10000)
}

fn cumulative_h(e: &Edition, u: &Cumulative, pay: i64) -> i64 {
    round_div(6 * pay, 100).min(if e.quebec.workers_by_period { round_div(e.quebec.workers_max * u.n, u.p) } else { e.quebec.workers_max })
}

fn cumulative_income(e: &Edition, c: &Claims, u: &Cumulative) -> i64 {
    (round_div(u.p * (u.g - u.f - cumulative_h(e, u, u.g + u.b) - u.csa), u.n) + u.b - u.csb - c.j).max(0)
}

fn cumulative_year(e: &Edition, c: &Claims, u: &Cumulative) -> i64 {
    annual_tax(e, c, cumulative_income(e, c, u), round_div(u.p * c.q, u.n))
}

/// Quebec tax on pay that varies, with any lump sum in it.
pub(crate) fn tax_varies(e: &Edition, c: &Claims, u: &Cumulative) -> i64 {
    (round_div(cumulative_year(e, c, u) * u.n, u.p) - u.m + c.l).max(0)
}

/// `Ap`: the employee's QPIP premium. A positive premium under one cent is one cent.
pub(crate) fn qpip(e: &Edition, eligible: i64, ytd: i64) -> i64 {
    (e.quebec.qpip_max_premium - ytd).min(cent_up(e.quebec.qpip_rate * eligible, 100000)).max(0)
}
