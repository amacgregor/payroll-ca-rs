//! One pay period: CPP, CPP2, EI, federal tax and provincial tax (`TaxLean/Rules/Deduction.lean`).
//!
//! Each function has the symbol that T4127 uses for the factor. All amounts are in cents.

use super::extras::Extras;
use crate::arith::{cent_up, fdiv, round_div};
use crate::params::{Edition, Province, ProvinceParams};

/// What the employer knows for one pay period.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Input {
    pub province: Province,
    pub p: i64,
    pub i: i64,
    pub tc: i64,
    pub tcp: i64,
    pub f: i64,
    pub u1: i64,
    pub piytd: i64,
    pub d: i64,
    pub d2: i64,
    pub dt: i64,
    pub d2t: i64,
    pub d1: i64,
    pub ieytd: i64,
    pub moved: bool,
    pub qpipytd: i64,
    pub no_exemption: bool,
    pub pm: i64,
    pub f2: i64,
    pub l: i64,
    pub extras: Extras,
    pub adj_pi: i64,
    pub adj_ie: i64,
    pub adj_ip: i64,
    pub adj_gross: i64,
}

impl Input {
    pub(crate) fn new(province: Province, p: i64, i: i64, tc: i64, tcp: i64) -> Input {
        Input {
            province,
            p,
            i,
            tc,
            tcp,
            f: 0,
            u1: 0,
            piytd: 0,
            d: 0,
            d2: 0,
            dt: 0,
            d2t: 0,
            d1: 0,
            ieytd: 0,
            moved: false,
            qpipytd: 0,
            no_exemption: false,
            pm: 12,
            f2: 0,
            l: 0,
            extras: Extras::default(),
            adj_pi: 0,
            adj_ie: 0,
            adj_ip: 0,
            adj_gross: 0,
        }
    }
}

/// CPP basic exemption for the period: the annual exemption over `P`, third decimal dropped.
pub(crate) fn cpp_exemption(e: &Edition, p: i64) -> i64 {
    fdiv(e.cpp.exemption, p)
}

/// The exemption for this pay.
pub(crate) fn exemption_for(e: &Edition, x: &Input) -> i64 {
    if x.no_exemption {
        0
    } else {
        cpp_exemption(e, x.p)
    }
}

/// An annual CPP amount for `pm` pensionable months.
pub(crate) fn prorate(amount: i64, pm: i64) -> i64 {
    round_div(amount * pm, 12)
}

/// The annual maximum `m` of this plan less `dt` contributed to the other plan, at this plan's rate.
pub(crate) fn less_other(e: &Edition, m: i64, dt: i64) -> i64 {
    if dt == 0 {
        m
    } else {
        round_div(m * e.quebec.qpp_rate - dt * e.cpp.rate, e.quebec.qpp_rate)
    }
}

/// The maximum of the credit base in `K2R`, `K2RP` and `K2RQ`.
pub(crate) fn base_after_move(e: &Edition, m: i64, dt: i64) -> i64 {
    if dt == 0 {
        m
    } else {
        round_div(m * e.quebec.qpp_rate + dt * (e.quebec.qpp_base_rate - e.cpp.base_rate), e.quebec.qpp_rate)
    }
}

pub(crate) fn cpp_max_total(e: &Edition, x: &Input) -> i64 {
    less_other(e, prorate(e.cpp.max_total, x.pm), x.dt)
}

pub(crate) fn cpp_max_base(e: &Edition, x: &Input) -> i64 {
    base_after_move(e, prorate(e.cpp.max_base, x.pm), x.dt)
}

pub(crate) fn cpp_max2(e: &Edition, x: &Input) -> i64 {
    prorate(e.cpp.max2, x.pm) - x.d2t
}

pub(crate) fn cpp_ympe(e: &Edition, x: &Input) -> i64 {
    prorate(e.cpp.ympe, x.pm)
}

/// CPP at the full rate on regular pay less the exemption.
pub(crate) fn cpp_regular(e: &Edition, amount: i64) -> i64 {
    if e.cpp.min_cent {
        cent_up(e.cpp.rate * amount, 10000)
    } else {
        round_div(e.cpp.rate * amount, 10000)
    }
}

/// The first additional rate: the total rate less the base rate.
pub(crate) fn add_rate(e: &Edition) -> i64 {
    e.cpp.rate - e.cpp.base_rate
}

/// `C`.
pub(crate) fn c(e: &Edition, x: &Input) -> i64 {
    (cpp_max_total(e, x) - x.d).min(cpp_regular(e, x.i + x.adj_pi - exemption_for(e, x))).max(0)
}

/// `W`: the greater of `PIYTD` and the YMPE.
pub(crate) fn w(e: &Edition, x: &Input) -> i64 {
    x.piytd.max(cpp_ympe(e, x))
}

/// `C2`.
pub(crate) fn c2(e: &Edition, x: &Input) -> i64 {
    (cpp_max2(e, x) - x.d2).min(round_div(e.cpp.rate2 * (x.piytd + (x.i + x.adj_gross) - w(e, x)), 10000)).max(0)
}

/// The EI rate times an amount.
pub(crate) fn ei_regular(e: &Edition, amount: i64) -> i64 {
    if e.ei.min_cent {
        cent_up(e.ei.rate * amount, 10000)
    } else {
        round_div(e.ei.rate * amount, 10000)
    }
}

/// `EI` after a move between Quebec and another province, on insurable pay `ie` after `iytd`.
pub(crate) fn ei_moved(e: &Edition, ie: i64, iytd: i64) -> i64 {
    ei_regular(e, ie.min((e.ei.max_insurable - iytd).max(0))).max(0)
}

/// `EI`.
pub(crate) fn ei(e: &Edition, x: &Input) -> i64 {
    if x.moved {
        ei_moved(e, x.i + x.adj_ie, x.ieytd)
    } else {
        (e.ei.max_premium - x.d1).min(ei_regular(e, x.i + x.adj_ie)).max(0)
    }
}

/// `F5 = C × (additional rate / total rate) + C2`.
pub(crate) fn f5(e: &Edition, x: &Input) -> i64 {
    round_div(add_rate(e) * c(e, x), e.cpp.rate) + c2(e, x)
}

/// `A = P × (I − F − F2 − F5 − U1) − HD − F1`.
pub(crate) fn a(e: &Edition, x: &Input) -> i64 {
    x.p * (x.i - x.f - x.f2 - f5(e, x) - x.u1) - x.extras.deductions()
}

/// The CPP credit base by T4127. `c` is all the CPP for this pay, and `annual` the annualised base contribution.
pub(crate) fn cpp_base_text(e: &Edition, x: &Input, c: i64, annual: i64) -> i64 {
    if cpp_max_total(e, x) <= x.d + c {
        cpp_max_base(e, x)
    } else {
        let floor = if e.credit_floor { round_div(e.cpp.base_rate * (x.d + x.dt), e.cpp.rate) } else { 0 };
        cpp_max_base(e, x).min(annual.max(floor))
    }
}

/// Whether EI for the year has reached its maximum with this pay.
fn ei_reached(e: &Edition, x: &Input, ei: i64, ie: i64) -> bool {
    if x.moved {
        e.ei.max_insurable <= x.ieytd + ie
    } else {
        e.ei.max_premium <= x.d1 + ei
    }
}

/// The EI credit base by T4127.
pub(crate) fn ei_base_text(e: &Edition, x: &Input, ei: i64, ie: i64, annual: i64) -> i64 {
    if ei_reached(e, x, ei, ie) {
        e.ei.max_premium.min(x.d1 + ei)
    } else {
        e.ei.max_premium.min(annual.max(if e.credit_floor { x.d1 } else { 0 }))
    }
}

pub(crate) fn cpp_credit_base(e: &Edition, x: &Input) -> i64 {
    cpp_base_text(e, x, c(e, x), round_div(e.cpp.base_rate * (x.p * c(e, x)), e.cpp.rate))
}

pub(crate) fn ei_credit_base(e: &Edition, x: &Input) -> i64 {
    ei_base_text(e, x, ei(e, x), x.i + x.adj_ie, x.p * ei(e, x))
}

/// The lowest federal rate. Credits are at this rate.
pub(crate) fn fed_low(e: &Edition) -> i64 {
    e.fed.brackets.first().rate
}

pub(crate) fn k1(e: &Edition, x: &Input) -> i64 {
    round_div(fed_low(e) * x.tc, 10000)
}

pub(crate) fn k2(e: &Edition, x: &Input) -> i64 {
    round_div(fed_low(e) * cpp_credit_base(e, x), 10000) + round_div(fed_low(e) * ei_credit_base(e, x), 10000)
}

pub(crate) fn k4(e: &Edition, x: &Input) -> i64 {
    round_div(fed_low(e) * (x.p * x.i).min(e.fed.cea), 10000)
}

/// `T3 = (R × A) − K − K1 − K2 − K3 − K4`, never negative.
pub(crate) fn t3(e: &Edition, x: &Input) -> i64 {
    (e.fed.brackets.rate_tax(a(e, x)) - k1(e, x) - k2(e, x) - x.extras.federal_credits - k4(e, x)).max(0)
}

/// `T1 = T3 − LCF`, never negative.
pub(crate) fn t1(e: &Edition, x: &Input) -> i64 {
    (t3(e, x) - x.extras.lcf()).max(0)
}

pub(crate) fn prov<'a>(e: &'a Edition, x: &Input) -> &'a ProvinceParams {
    e.prov(x.province)
}

pub(crate) fn prov_low(e: &Edition, x: &Input) -> i64 {
    prov(e, x).brackets.first().rate
}

pub(crate) fn k1p(e: &Edition, x: &Input) -> i64 {
    round_div(prov_low(e, x) * x.tcp, 10000)
}

pub(crate) fn k2p(e: &Edition, x: &Input) -> i64 {
    round_div(prov_low(e, x) * cpp_credit_base(e, x), 10000) + round_div(prov_low(e, x) * ei_credit_base(e, x), 10000)
}

pub(crate) fn k4p(e: &Edition, x: &Input) -> i64 {
    prov(e, x).rule.k4p(prov_low(e, x), x.p * x.i, e.fed.cea)
}

pub(crate) fn k5p(e: &Edition, x: &Input) -> i64 {
    prov(e, x).rule.k5p(k1p(e, x) + k2p(e, x))
}

/// `T4 = (V × A) − KP − K1P − K2P − K3P − K4P − K5P`, never negative.
pub(crate) fn t4(e: &Edition, x: &Input) -> i64 {
    (prov(e, x).brackets.rate_tax(a(e, x)) - k1p(e, x) - k2p(e, x) - x.extras.provincial_credits - k4p(e, x) - k5p(e, x)).max(0)
}

pub(crate) fn v1(e: &Edition, x: &Input) -> i64 {
    prov(e, x).rule.v1(t4(e, x))
}

pub(crate) fn v2(e: &Edition, x: &Input) -> i64 {
    prov(e, x).rule.v2(a(e, x))
}

pub(crate) fn s(e: &Edition, x: &Input) -> i64 {
    prov(e, x).rule.with_dependants(x.extras.dependants).s(t4(e, x) + v1(e, x), a(e, x))
}

/// `T2 = T4 + V1 + V2 − S − LCP`, never negative.
pub(crate) fn t2(e: &Edition, x: &Input) -> i64 {
    (t4(e, x) + v1(e, x) + v2(e, x) - s(e, x) - x.extras.lcp(x.province)).max(0)
}

/// Federal tax for the pay period: `T1 / P`.
pub(crate) fn fed_tax(e: &Edition, x: &Input) -> i64 {
    round_div(t1(e, x), x.p)
}

/// Provincial tax for the pay period: `T2 / P`.
pub(crate) fn prov_tax(e: &Edition, x: &Input) -> i64 {
    round_div(t2(e, x), x.p)
}

/// `NI`: net income for the year.
fn ni(e: &Edition, x: &Input) -> i64 {
    a(e, x) + x.extras.northern_residents_deduction
}

/// The same employee with `TC` and `TCP` by T4127's formulas, as for one who has filed no TD1.
pub(crate) fn with_formula_claims(e: &Edition, x: &Input) -> Input {
    let tc = e.fed.bpaf(ni(e, x));
    let tcp = prov(e, x).claim_amount(tc, ni(e, x));
    Input { tc, tcp, ..*x }
}
