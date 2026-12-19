//! The federal side for an employee in Quebec (`TaxLean/Rules/Quebec.lean` and `Exempt.lean`).
//!
//! It is the calculation for the other provinces with QPP in place of CPP, Quebec's EI rate,
//! a credit for QPIP premiums, and an abatement of federal tax.

use super::bonus::{self as b, Input as Bonus};
use super::commission::{self as com, Input as Commission};
use super::deduction::{self as d, Input as Pay};
use super::extras::Extras;
use crate::arith::{mul_div, round_div};
use crate::params::Edition;

impl Edition {
    /// The edition with Quebec's QPP and EI amounts in place of CPP and EI. The rates in
    /// `quebec` become those of CPP, which is the other plan for an employee who moved.
    pub(crate) fn for_quebec(&self) -> Edition {
        let mut e = *self;
        e.cpp.rate = self.quebec.qpp_rate;
        e.cpp.base_rate = self.quebec.qpp_base_rate;
        e.cpp.max_total = self.quebec.qpp_max_total;
        e.cpp.max_base = self.quebec.qpp_max_base;
        // TP-1015.F: QPP above zero but under one cent is one cent.
        e.cpp.min_cent = true;
        e.ei.rate = self.quebec.ei_rate;
        e.ei.max_premium = self.quebec.ei_max_premium;
        e.quebec.qpp_rate = self.cpp.rate;
        e.quebec.qpp_base_rate = self.cpp.base_rate;
        e
    }

    /// No CPP or QPP.
    pub(crate) fn no_cpp(&self) -> Edition {
        let mut e = *self;
        e.cpp.max_total = 0;
        e.cpp.max_base = 0;
        e.cpp.max2 = 0;
        e.quebec.qpp_max_total = 0;
        e.quebec.qpp_max_base = 0;
        e
    }

    /// No EI.
    pub(crate) fn no_ei(&self) -> Edition {
        let mut e = *self;
        e.ei.max_premium = 0;
        e.ei.max_insurable = 0;
        e.quebec.ei_max_premium = 0;
        e
    }

    /// No QPIP, for the employee or the employer.
    pub(crate) fn no_qpip(&self) -> Edition {
        let mut e = *self;
        e.quebec.qpip_max_premium = 0;
        e.quebec.qpip_employer_max = 0;
        e
    }

    /// Pension income: no contributions, no Canada employment amount and no deduction for workers.
    pub(crate) fn pension(&self) -> Edition {
        let mut e = self.no_cpp().no_ei().no_qpip();
        e.fed.cea = 0;
        e.quebec.workers_max = 0;
        e
    }
}

/// The QPIP premium on an amount, before the annual maximum.
pub(crate) fn qpip_on(e: &Edition, amount: i64) -> i64 {
    round_div(e.quebec.qpip_rate * amount, 100000).max(0)
}

/// The annual QPIP premium that the credit is on.
pub(crate) fn qpip_base(e: &Edition, annual: i64) -> i64 {
    e.quebec.qpip_max_premium.min(annual)
}

/// The QPIP credit base for a pay: the maximum once premiums reach it.
fn qpip_credit(e: &Edition, ytd: i64, now: i64, annual: i64) -> i64 {
    if e.quebec.qpip_max_premium <= ytd + qpip_on(e, now) {
        e.quebec.qpip_max_premium
    } else {
        qpip_base(e, annual)
    }
}

/// `T3` for a Quebec employee, with `K2Q`. `ip` is the QPIP credit base.
#[allow(clippy::too_many_arguments)]
fn t3(e: &Edition, tc: i64, a: i64, cb: i64, eb: i64, ip: i64, inc: i64, x: &Extras) -> i64 {
    let low = e.fed.brackets.first().rate;
    (e.fed.brackets.rate_tax(a)
        - round_div(low * tc, 10000)
        - (round_div(low * cb, 10000) + round_div(low * eb, 10000) + round_div(low * ip, 10000))
        - x.federal_credits
        - round_div(low * inc.min(e.fed.cea), 10000))
    .max(0)
}

/// Federal tax after the fund credit and the abatement.
fn abate(e: &Edition, t3: i64, lcf: i64) -> i64 {
    ((t3 - lcf).max(0) - round_div(e.quebec.abatement * t3, 1000)).max(0)
}

/// `T1`: annual federal tax for a Quebec employee.
#[allow(clippy::too_many_arguments)]
pub(crate) fn t1(e: &Edition, tc: i64, a: i64, cb: i64, eb: i64, ip: i64, inc: i64, x: &Extras) -> i64 {
    abate(e, t3(e, tc, a, cb, eb, ip, inc, x), x.lcf())
}

/// `T1` for a salaried pay period.
pub(crate) fn salary_t1(e: &Edition, x: &Pay) -> i64 {
    let q = e.for_quebec();
    t1(
        e,
        x.tc,
        d::a(&q, x),
        d::cpp_credit_base(&q, x),
        d::ei_credit_base(&q, x),
        qpip_credit(e, x.qpipytd, x.i + x.adj_ip, x.p * qpip_on(e, x.i + x.adj_ip)),
        x.p * x.i,
        &x.extras,
    )
}

/// `T1` for a commission payment.
pub(crate) fn commission_t1(e: &Edition, x: &Commission) -> i64 {
    let q = e.for_quebec();
    t1(e, x.tc, com::a(&q, x), com::cpp_base(&q, x), com::ei_base(&q, x), qpip_base(e, qpip_on(e, x.i1 + x.adj_ip1)), x.i1, &x.extras)
}

/// Federal tax on a commission payment.
pub(crate) fn commission_fed(e: &Edition, x: &Commission) -> i64 {
    mul_div(commission_t1(e, x), x.g, x.i1)
}

fn bonus_reg_t1(e: &Edition, y: &Bonus) -> i64 {
    let q = e.for_quebec();
    t1(
        e,
        y.pay.tc,
        b::a_reg(&q, y),
        b::reg_cpp_base(&q, y),
        b::reg_ei_base(&q, y),
        qpip_credit(e, y.pay.qpipytd, y.pay.i + y.pay.adj_ip + y.b, y.pay.p * qpip_on(e, y.pay.i + y.pay.adj_ip)),
        y.pay.p * y.pay.i,
        &y.pay.extras,
    )
}

fn bonus_step2(e: &Edition, y: &Bonus) -> i64 {
    let q = e.for_quebec();
    t1(
        e,
        y.pay.tc,
        b::a2(&q, y),
        b::step_cpp_base(&q, y, b::bonus_cpp_base(&q, y.b1)),
        b::step_ei_base(&q, y, b::ei_on(&q, y.b1)),
        qpip_credit(e, y.pay.qpipytd, y.pay.i + y.pay.adj_ip + y.b, y.pay.p * qpip_on(e, y.pay.i + y.last + y.pay.adj_ip) + qpip_on(e, y.b1)),
        y.pay.p * (y.pay.i + y.last) + y.b1,
        &y.pay.extras,
    )
}

fn bonus_step1(e: &Edition, y: &Bonus) -> i64 {
    let q = e.for_quebec();
    t1(
        e,
        y.pay.tc,
        b::a1(&q, y),
        b::step_cpp_base(&q, y, b::bonus_cpp_base(&q, y.b1) + b::bonus_cpp_base(&q, y.b)),
        b::step_ei_base(&q, y, b::ei_on(&q, y.b1) + b::ei_on(&q, y.b)),
        qpip_credit(
            e,
            y.pay.qpipytd,
            y.pay.i + y.pay.adj_ip + y.b,
            y.pay.p * qpip_on(e, y.pay.i + y.last + y.pay.adj_ip) + qpip_on(e, y.b1) + qpip_on(e, y.b),
        ),
        y.pay.p * (y.pay.i + y.last) + y.b1 + y.b,
        &y.pay.extras,
    )
}

/// Federal tax on the regular pay and on the bonus, for a pay with a bonus.
pub(crate) fn bonus(e: &Edition, y: &Bonus) -> (i64, i64) {
    let q = e.for_quebec();
    let fed_b = if b::a1(&q, y) <= b::FLAT_LIMIT { round_div(10 * (y.b - y.f3), 100).max(0) } else { (bonus_step1(e, y) - bonus_step2(e, y)).max(0) };
    (round_div(bonus_reg_t1(e, y), y.pay.p), fed_b)
}
