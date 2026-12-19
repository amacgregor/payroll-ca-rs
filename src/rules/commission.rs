//! A commission payment with Form TD1X (`TaxLean/Rules/Commission.lean`).

use super::annual;
use super::deduction as d;
use super::extras::Extras;
use crate::arith::{fdiv, mul_div, round_div};
use crate::params::{Edition, Province};

/// A commission payment.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Input {
    pub province: Province,
    pub i1: i64,
    pub e: i64,
    pub g: i64,
    pub n: Option<i64>,
    pub p: Option<i64>,
    pub fa: i64,
    pub tc: i64,
    pub tcp: i64,
    pub piytd: i64,
    pub d: i64,
    pub d2: i64,
    pub dt: i64,
    pub d2t: i64,
    pub d1: i64,
    pub moved: bool,
    pub ieytd: i64,
    pub pm: i64,
    pub f2: i64,
    pub u1: i64,
    pub extras: Extras,
    pub adj_pi: i64,
    pub adj_ie: i64,
    pub adj_gross: i64,
    pub adj_pi1: i64,
    pub adj_ie1: i64,
    pub adj_ip1: i64,
}

/// The CPP basic exemption for this payment.
pub(crate) fn exemption(e: &Edition, x: &Input) -> i64 {
    match (x.p, x.n) {
        (Some(p), _) => fdiv(e.cpp.exemption, p),
        (None, Some(n)) => fdiv(e.cpp.exemption * n, 365).max(fdiv(e.cpp.exemption, 52)),
        (None, None) => fdiv(e.cpp.exemption, 52),
    }
}

pub(crate) fn c(e: &Edition, x: &Input) -> i64 {
    (d::less_other(e, d::prorate(e.cpp.max_total, x.pm), x.dt) - x.d).min(d::cpp_regular(e, x.g + x.adj_pi - exemption(e, x))).max(0)
}

pub(crate) fn c2(e: &Edition, x: &Input) -> i64 {
    (d::prorate(e.cpp.max2, x.pm) - x.d2t - x.d2)
        .min(round_div(e.cpp.rate2 * (x.piytd + (x.g + x.adj_gross) - x.piytd.max(d::prorate(e.cpp.ympe, x.pm))), 10000))
        .max(0)
}

pub(crate) fn ei(e: &Edition, x: &Input) -> i64 {
    if x.moved {
        d::ei_moved(e, x.g + x.adj_ie, x.ieytd)
    } else {
        (e.ei.max_premium - x.d1).min(d::ei_regular(e, x.g + x.adj_ie)).max(0)
    }
}

/// `F5`: the CPP additional contributions for the year, estimated from `I1`.
pub(crate) fn f5(e: &Edition, x: &Input) -> i64 {
    (d::prorate(e.cpp.max_total, x.pm) - d::prorate(e.cpp.max_base, x.pm))
        .min(round_div(d::add_rate(e) * (x.i1 + x.adj_pi1 - e.cpp.exemption), 10000).max(0))
        + d::prorate(e.cpp.max2, x.pm).min(round_div(e.cpp.rate2 * (x.i1 + x.adj_pi1 - d::prorate(e.cpp.ympe, x.pm)), 10000).max(0))
}

/// `A = I1 − F − F2 − F5 − U1 − HD − F1 − E`.
pub(crate) fn a(e: &Edition, x: &Input) -> i64 {
    x.i1 - x.fa - x.f2 - f5(e, x) - x.u1 - x.extras.deductions() - x.e
}

/// Annual base CPP contribution on `I1`, for the credit.
pub(crate) fn cpp_base(e: &Edition, x: &Input) -> i64 {
    d::base_after_move(e, d::prorate(e.cpp.max_base, x.pm), x.dt).min(round_div(e.cpp.base_rate * (x.i1 + x.adj_pi1 - e.cpp.exemption), 10000).max(0))
}

/// Annual EI premium on `I1`, for the credit.
pub(crate) fn ei_base(e: &Edition, x: &Input) -> i64 {
    e.ei.max_premium.min(round_div(e.ei.rate * (x.i1 + x.adj_ie1), 10000).max(0))
}

pub(crate) fn t1(e: &Edition, x: &Input) -> i64 {
    annual::fed_tax(e, x.tc, a(e, x), cpp_base(e, x), ei_base(e, x), x.i1, &x.extras)
}

pub(crate) fn t2(e: &Edition, x: &Input) -> i64 {
    annual::prov_tax(e, x.province, x.tcp, a(e, x), cpp_base(e, x), ei_base(e, x), x.i1, &x.extras)
}

/// Federal tax on the payment: `T1 / (I1 / G)`.
pub(crate) fn fed_tax(e: &Edition, x: &Input) -> i64 {
    mul_div(t1(e, x), x.g, x.i1)
}

/// Provincial tax on the payment: `T2 / (I1 / G)`.
pub(crate) fn prov_tax(e: &Edition, x: &Input) -> i64 {
    mul_div(t2(e, x), x.g, x.i1)
}

/// `TC` and `TCP` by T4127's formulas, for an employee with no TD1.
pub(crate) fn with_formula_claims(e: &Edition, x: &Input) -> Input {
    let ni = a(e, x) + x.extras.northern_residents_deduction;
    let tc = e.fed.bpaf(ni);
    Input { tc, tcp: e.prov(x.province).claim_amount(tc, ni), ..*x }
}
