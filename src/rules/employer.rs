//! The employer's share (`TaxLean/Rules/Employer.lean`), workers' compensation and the
//! territorial payroll tax for one pay.

use crate::arith::round_div;
use crate::params::{Edition, Province};

/// The usual employer multiple for EI: 1.4, in parts per 10,000.
pub const EI_MULTIPLE: i64 = 14000;

/// The kinds of employer that have their own rate for the health services fund.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sector {
    /// Every other employer.
    General,
    /// More than half of the payroll is in the primary and manufacturing sectors.
    Primary,
    /// A public sector employer.
    Public,
}

/// The temporary exemption from the health services fund for agriculture, forestry and fishing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Relief {
    /// No exemption.
    #[default]
    None,
    /// Half of the contribution.
    Half,
    /// All of the contribution.
    Full,
}

/// The years that have the exemption.
pub(crate) const RELIEF_YEARS: [i32; 2] = [2026, 2027];

/// The employer's EI premium. `multiple` is in parts per 10,000.
pub(crate) fn ei(multiple: i64, ei: i64) -> i64 {
    round_div(multiple * ei, 10000)
}

/// `Ap1`: the employer's QPIP premium. `ytd` is the employer's premiums so far this year.
pub(crate) fn qpip(e: &Edition, eligible: i64, ytd: i64) -> i64 {
    (e.quebec.qpip_employer_max - ytd).min(round_div(e.quebec.qpip_employer_rate * eligible, 100000)).max(0)
}

/// The employer's premiums so far, when only the employee's are known.
pub(crate) fn qpip_ytd(e: &Edition, employee_ytd: i64) -> i64 {
    e.quebec.qpip_employer_max.min(round_div(e.quebec.qpip_employer_rate * employee_ytd, e.quebec.qpip_rate))
}

/// `W`: the contribution rate in hundredths of a percent, from the employer's total payroll.
pub(crate) fn hsf_rate(e: &Edition, s: Sector, payroll: i64) -> i64 {
    let h = e.quebec.hsf;
    let p = payroll.min(h.upper).max(100_000_000);
    match s {
        Sector::General => round_div(h.base * 100_000_000 + h.slope * p, 10_000_000_000),
        Sector::Primary => round_div(h.primary_base * 100_000_000 + h.primary_slope * p, 10_000_000_000),
        Sector::Public => h.public_rate,
    }
}

/// The contribution on the pay for a period, with the exemption.
pub(crate) fn hsf_after(x: Relief, e: &Edition, s: Sector, payroll: i64, pay: i64) -> i64 {
    match x {
        Relief::None => round_div(hsf_rate(e, s, payroll) * pay, 10000),
        Relief::Half => round_div(hsf_rate(e, s, payroll) * pay, 20000),
        Relief::Full => 0,
    }
}

/// The maximum assessable earnings for workers' compensation. `None` for the province is Quebec.
pub(crate) fn wcb_maximum(year: i32, p: Option<Province>) -> Option<i64> {
    crate::data::WORKERS_COMP.iter().find(|w| w.0 == year).map(|w| match p {
        Some(p) => w.1[p as usize],
        None => w.2,
    })
}

/// The part of this pay that a premium is on. `ytd` is the assessable earnings before it.
pub(crate) fn wcb_assessable(max: i64, pay: i64, ytd: i64) -> i64 {
    pay.min(max - ytd).max(0)
}

/// The premium. `rate` is in thousandths of a percent.
pub(crate) fn wcb_premium(rate: i64, assessable: i64) -> i64 {
    round_div(rate * assessable, 100000)
}

/// The payroll tax of the Northwest Territories and Nunavut on one pay.
pub(crate) fn territorial_tax(pay: i64) -> i64 {
    round_div(crate::data::TERRITORIAL_RATE * pay, 10000)
}

/// The prescribed amount of section 3(2.2): `Territorial.threshold`.
pub(crate) const TERRITORIAL_THRESHOLD: i64 = 500_000;

/// The remuneration that the territorial tax is on for a year, and the tax: `Territorial.year`.
pub(crate) fn territorial_year(remuneration: i64, days: i64, employed: i64, outside: bool) -> (i64, i64) {
    let share = if outside { crate::arith::mul_div(remuneration, days, employed) } else { remuneration };
    (share, if outside && share <= TERRITORIAL_THRESHOLD { 0 } else { territorial_tax(share) })
}
