//! Annual tax from annual amounts (`TaxLean/Rules/Annual.lean`).
//!
//! `a` is annual taxable income, `cb` and `eb` the CPP and EI credit bases, and `inc` the
//! employment income for the Canada employment amount.

use super::extras::Extras;
use crate::arith::round_div;
use crate::params::{Edition, Province};

/// `T1`: annual federal tax.
pub(crate) fn fed_tax(e: &Edition, tc: i64, a: i64, cb: i64, eb: i64, inc: i64, x: &Extras) -> i64 {
    let low = e.fed.brackets.first().rate;
    let t3 = e.fed.brackets.rate_tax(a)
        - round_div(low * tc, 10000)
        - (round_div(low * cb, 10000) + round_div(low * eb, 10000))
        - x.federal_credits
        - round_div(low * inc.min(e.fed.cea), 10000);
    (t3.max(0) - x.lcf()).max(0)
}

/// `K1P`: the credit for the provincial claim amount.
fn k1p(e: &Edition, p: Province, tcp: i64) -> i64 {
    round_div(e.prov(p).brackets.first().rate * tcp, 10000)
}

/// `K2P`: the provincial credit for CPP and EI.
fn k2p(e: &Edition, p: Province, cb: i64, eb: i64) -> i64 {
    let low = e.prov(p).brackets.first().rate;
    round_div(low * cb, 10000) + round_div(low * eb, 10000)
}

/// `T4`: basic provincial tax.
#[allow(clippy::too_many_arguments)]
pub(crate) fn t4(e: &Edition, p: Province, tcp: i64, a: i64, cb: i64, eb: i64, inc: i64, x: &Extras) -> i64 {
    let v = e.prov(p);
    (v.brackets.rate_tax(a)
        - k1p(e, p, tcp)
        - k2p(e, p, cb, eb)
        - x.provincial_credits
        - v.rule.k4p(v.brackets.first().rate, inc, e.fed.cea)
        - v.rule.k5p(k1p(e, p, tcp) + k2p(e, p, cb, eb)))
    .max(0)
}

/// `T2`: annual provincial tax.
#[allow(clippy::too_many_arguments)]
pub(crate) fn prov_tax(e: &Edition, p: Province, tcp: i64, a: i64, cb: i64, eb: i64, inc: i64, x: &Extras) -> i64 {
    let rule = e.prov(p).rule;
    let t4 = t4(e, p, tcp, a, cb, eb, inc, x);
    let v1 = rule.v1(t4);
    (t4 + v1 + rule.v2(a) - rule.with_dependants(x.dependants).s(t4 + v1, a) - x.lcp(p)).max(0)
}
