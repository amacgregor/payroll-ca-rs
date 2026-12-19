//! Yearly payroll taxes on employers: `TaxLean/PayrollTax.lean`.
//!
//! None of the Acts says how to round. A part-year exemption is rounded to the cent, and then the tax.
//! Rates are in thousandths of a percent: 1950 is 1.95%.

use crate::arith::{mul_div, round_div};
use crate::data::PAYROLL_TAXES;
use crate::params::Province;
use crate::payroll::Error;

/// A higher rate on what is above the exemption, up to `top`, and `rate` on everything from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Notch {
    pub exemption: i64,
    pub top: i64,
    pub notch_rate: i64,
    pub rate: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ontario {
    pub exemption: i64,
    /// The largest payroll that has the exemption.
    pub limit: i64,
    /// The largest payroll for each lower rate, and the rate.
    pub tiers: &'static [(i64, i64)],
    pub rate: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Flat {
    pub exemption: i64,
    pub rate: i64,
}

/// One year's amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Amounts {
    pub on: Ontario,
    pub bc: Notch,
    /// Charities and non-profit employers, for each qualifying location.
    pub bc_charity: Notch,
    pub mb: Notch,
    pub nl: Flat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Result {
    /// The exemption that was used.
    pub exemption: i64,
    /// What the rate is on.
    pub taxable: i64,
    pub rate: i64,
    pub tax: i64,
}

fn result(exemption: i64, taxable: i64, rate: i64) -> Result {
    Result { exemption, taxable, rate, tax: mul_div(rate, taxable, 100_000) }
}

impl Notch {
    /// `total` is the payroll of all the associated employers, and `share` this employer's part of the
    /// exemption. For one employer alone they are its payroll and the whole exemption.
    pub(crate) fn calc(&self, total: i64, share: i64, payroll: i64) -> Result {
        if total <= self.exemption {
            result(payroll, 0, 0)
        } else if total <= self.top {
            let ex = payroll.min(share.min(self.exemption));
            result(ex, payroll - ex, self.notch_rate)
        } else {
            result(0, payroll, self.rate)
        }
    }

    pub(crate) fn alone(&self, payroll: i64) -> Result {
        self.calc(payroll, self.exemption, payroll)
    }

    pub(crate) fn prorate(&self, days: i64, base: i64) -> Notch {
        Notch { exemption: round_div(self.exemption * days, base), top: round_div(self.top * days, base), ..*self }
    }
}

fn tier(top: i64, payroll: i64, tiers: &[(i64, i64)]) -> i64 {
    tiers.iter().find(|(up_to, _)| payroll <= *up_to).map_or(top, |(_, rate)| *rate)
}

impl Ontario {
    /// `keeps` is a registered charity, which has the exemption on any payroll.
    pub(crate) fn calc(&self, keeps: bool, total: i64, share: i64, payroll: i64) -> Result {
        let ex = if keeps || total <= self.limit { payroll.min(share.min(self.exemption)) } else { 0 };
        result(ex, payroll - ex, tier(self.rate, payroll, self.tiers))
    }

    pub(crate) fn prorate(&self, days: i64, base: i64) -> Ontario {
        Ontario { exemption: round_div(self.exemption * days, base), limit: round_div(self.limit * days, base), ..*self }
    }
}

impl Flat {
    pub(crate) fn calc(&self, share: i64, payroll: i64) -> Result {
        let ex = payroll.min(share.min(self.exemption));
        result(ex, payroll - ex, self.rate)
    }
}

/// One employer and one calendar year.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Request {
    pub year: i32,
    pub province: Province,
    /// Total remuneration in the province for the year.
    pub payroll: i64,
    /// A registered charity in Ontario; a charity or non-profit employer in British Columbia.
    pub charity: bool,
    /// False for an employer that Ontario gives no exemption, such as a public body.
    pub eligible: bool,
    /// The payroll of all the associated employers with this one, and this employer's share of the
    /// exemption: 0 if they filed no agreement.
    pub group: Option<(i64, i64)>,
    /// Days in the year with a permanent establishment in the province (in Ontario, while eligible), if not all.
    pub days: Option<i64>,
    /// With `group`: the group's days, if not all.
    pub group_days: Option<i64>,
}

pub(crate) fn days_in_year(y: i32) -> i64 {
    if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
        366
    } else {
        365
    }
}

fn refuse(bad: bool, why: Error) -> std::result::Result<(), Error> {
    if bad {
        Err(why)
    } else {
        Ok(())
    }
}

pub(crate) fn calculate(r: &Request) -> std::result::Result<Result, Error> {
    let Some((_, a)) = PAYROLL_TAXES.iter().find(|(y, _)| *y == r.year) else { return Err(Error::PayrollTaxYear) };
    let full = days_in_year(r.year);
    refuse(r.payroll < 0, Error::Negative("payroll"))?;
    if let Some(d) = r.days {
        refuse(d < 1 || full < d, Error::PayrollTaxDays)?;
    }
    if let Some((total, share)) = r.group {
        refuse(total < r.payroll, Error::GroupPayroll)?;
        refuse(share < 0, Error::Negative("group.exemption_share"))?;
        refuse(r.charity, Error::CharityInGroup)?;
    }
    if let Some(d) = r.group_days {
        refuse(r.group.is_none(), Error::GroupDays)?;
        refuse(d < 1 || full < d, Error::GroupDays)?;
        refuse(r.days.unwrap_or(full) > d, Error::GroupDays)?;
    }
    refuse(!r.eligible && r.province != Province::ON, Error::IneligibleOutsideOntario)?;
    refuse(r.charity && r.province != Province::ON && r.province != Province::BC, Error::PayrollTaxCharity)?;
    // The whole year is the same as no days. British Columbia divides by 365 in every year.
    let part = r.days.filter(|d| *d < full);
    // For a group, the limits are for the group's days, and the share is within the exemption for the
    // employer's own days.
    let together = if r.group.is_some() { r.group_days.filter(|d| *d < full) } else { part };
    let total = r.group.map_or(r.payroll, |g| g.0);
    match r.province {
        Province::ON => {
            let x = together.map_or(a.on, |d| a.on.prorate(d, full));
            let own = part.map_or(a.on, |d| a.on.prorate(d, full)).exemption;
            let share = if r.eligible { r.group.map_or(x.exemption, |g| g.1) } else { 0 };
            refuse(x.exemption < share, Error::ExemptionShare)?;
            Ok(x.calc(r.charity, total, share.min(own), r.payroll))
        }
        Province::BC => {
            let x = if r.charity { a.bc_charity } else { a.bc };
            let own = part.map_or(x, |d| x.prorate(d, 365)).exemption;
            let x = together.map_or(x, |d| x.prorate(d, 365));
            let share = r.group.map_or(x.exemption, |g| g.1);
            refuse(x.exemption < share, Error::ExemptionShare)?;
            Ok(x.calc(total, share.min(own), r.payroll))
        }
        Province::MB => {
            refuse(r.group.is_some(), Error::ManitobaGroup)?;
            let x = part.map_or(a.mb, |d| a.mb.prorate(d, full));
            Ok(x.alone(r.payroll))
        }
        Province::NL => {
            refuse(r.days.is_some() || r.group_days.is_some(), Error::NewfoundlandDays)?;
            let share = r.group.map_or(a.nl.exemption, |g| g.1);
            refuse(a.nl.exemption < share, Error::ExemptionShare)?;
            Ok(a.nl.calc(share, r.payroll))
        }
        _ => Err(Error::NoPayrollTax),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amounts(year: i32) -> Amounts {
        PAYROLL_TAXES.iter().find(|(y, _)| *y == year).unwrap().1
    }

    fn request(province: Province, payroll: i64, group: (i64, i64), days: i64, group_days: i64) -> Request {
        Request { year: 2026, province, payroll, charity: false, eligible: true, group: Some(group), days: Some(days), group_days: Some(group_days) }
    }

    /// The examples that the governments publish, as in the Lean source.
    #[test]
    fn published_examples() {
        let a = amounts(2026);
        assert_eq!(a.on.calc(false, 130_000_000, a.on.exemption, 130_000_000).tax, 585_000);
        assert_eq!(a.on.calc(false, 17_500_000, 0, 17_500_000).tax, 171_500);
        assert_eq!(a.bc.alone(155_000_000).tax, 3_022_500);
        assert_eq!(a.bc_charity.alone(250_000_000).tax, 2_925_000);
        assert_eq!(a.mb.alone(265_000_000).tax, 645_000);
        assert_eq!(a.mb.alone(550_000_000).tax, 11_825_000);
        assert_eq!(a.mb.prorate(100, 365).alone(30_000_000).tax, 0);
        assert_eq!(round_div(a.mb.prorate(100, 365).alone(70_000_000).tax, 100), 648);
        assert_eq!(a.mb.prorate(100, 365).alone(140_000_000).tax, 3_010_000);
        assert_eq!(a.mb.alone(340_000_000).tax, 3_870_000);
        assert_eq!(a.mb.alone(670_000_000).tax, 7_095_000 + 7_310_000);
        assert_eq!(a.mb.alone(290_000_000).tax, 1_720_000);
    }

    #[test]
    fn associated_employers_for_part_of_a_year() {
        let a = amounts(2026);
        assert_eq!((a.bc.prorate(306, 365).exemption, a.bc.prorate(306, 365).top), (83_835_616, 125_753_425));
        assert_eq!(a.bc.prorate(184, 365).exemption, 50_410_959);
        assert_eq!(calculate(&request(Province::BC, 60_000_000, (120_000_000, 40_000_000), 184, 306)).unwrap().tax, 1_170_000);
        assert_eq!(calculate(&request(Province::BC, 60_000_000, (120_000_000, 60_000_000), 184, 306)).unwrap().exemption, 50_410_959);
        assert_eq!(calculate(&request(Province::ON, 60_000_000, (120_000_000, 54_794_521), 100, 200)).unwrap().exemption, 27_397_260);
        assert_eq!(calculate(&request(Province::ON, 60_000_000, (280_000_000, 54_794_521), 100, 200)).unwrap().exemption, 0);
    }

    /// Ontario's tax jumps where the exemption ends: one cent more of payroll, $19,500 more of tax.
    #[test]
    fn ontario_jump() {
        let on = amounts(2026).on;
        assert_eq!(on.calc(false, 500_000_000, on.exemption, 500_000_000).tax, 7_800_000);
        assert_eq!(on.calc(false, 500_000_001, on.exemption, 500_000_001).tax, 9_750_000);
    }

    /// British Columbia's and Manitoba's do not: both rates give the same tax where the band ends.
    #[test]
    fn no_jump() {
        for (_, a) in PAYROLL_TAXES.iter() {
            for x in [a.bc, a.bc_charity, a.mb] {
                assert_eq!(x.notch_rate * (x.top - x.exemption), x.rate * x.top);
            }
        }
    }
}
