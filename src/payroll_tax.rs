//! Yearly payroll taxes on employers.
//!
//! Ontario, British Columbia, Manitoba and Newfoundland and Labrador tax an employer's payroll for the calendar
//! year. One [`Employer`] is one employer and one year in one of those provinces.
//!
//! ```
//! use payroll_ca::payroll_tax::Employer;
//! use payroll_ca::Province;
//!
//! // A payroll of $1,300,000.00 in Ontario in 2027.
//! let t = Employer::new(2027, Province::ON, 130_000_000).calculate().expect("refused");
//! assert_eq!(t.exemption, 100_000_000);
//! assert_eq!(t.taxable, 30_000_000);
//! assert_eq!(t.rate, 1_950);
//! assert_eq!(t.tax, 585_000);
//! ```
//!
//! Money is in cents. A rate is in thousandths of a percent, so 1950 is 1.95%.
//!
//! * **Ontario**, Employer Health Tax. The rate depends on the payroll before the exemption. The exemption is lost
//!   if the payroll is more than $5,000,000, except by a registered charity.
//! * **British Columbia**, Employer Health Tax, and **Manitoba**, Health and Post Secondary Education Tax Levy.
//!   Both have a band above the exemption with a higher rate, up to a payroll from which the ordinary rate is on
//!   everything. Manitoba counts associated employers as one employer, so give their payroll together.
//! * **Newfoundland and Labrador**, Health and Post Secondary Education Tax.
//!
//! Quebec's health services fund is worked out with each pay: see `health_fund` on [`crate::RequestBuilder`]. The
//! payroll tax of the Northwest Territories and Nunavut is on employees, and is part of each pay too. The other
//! provinces have no such tax, and a request for one is refused.
//!
//! None of the Acts says how to round. A part-year exemption is rounded to the cent, and then the tax.

use crate::params::Province;
use crate::payroll::Error;
use crate::rules::payroll_tax as rules;

/// The associated employers that an employer is counted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    /// The payroll of all the associated employers, with this one. Spec: `groupPayroll`.
    pub payroll: i64,
    /// This employer's share of the group's exemption, 0 if there is no agreement. Spec: `exemptionShare`.
    pub exemption_share: i64,
}

/// One employer and one calendar year. Start with [`Employer::new`], or fill the fields.
///
/// ```
/// use payroll_ca::payroll_tax::Employer;
/// use payroll_ca::Province;
///
/// // A charity in British Columbia with a payroll of $2,500,000.00.
/// let t = Employer::new(2026, Province::BC, 250_000_000).charity().calculate().unwrap();
/// assert_eq!(t.tax, 2_925_000);
///
/// // One of three associated employers, there for 184 days of the 306 that the group was.
/// let t = Employer::new(2026, Province::BC, 60_000_000).group(120_000_000, 40_000_000).days_in_province(184).group_days(306).calculate().unwrap();
/// assert_eq!(t.tax, 1_170_000);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "an employer's year does nothing until `calculate`"]
pub struct Employer {
    /// The calendar year. Spec: `year`.
    pub year: i32,
    /// The province of the tax. Spec: `province`.
    pub province: Province,
    /// Total remuneration in the province for the year. Spec: `payroll`.
    pub payroll: i64,
    /// A registered charity in Ontario, or a charity or non-profit employer in British Columbia. There, give each
    /// qualifying location apart. Spec: `charity`.
    pub charity: bool,
    /// `false` for an employer that Ontario gives no exemption, such as a public body. Spec: `eligible`.
    pub exemption_eligible: bool,
    /// The associated employers, if this one is counted with others. Spec: `groupPayroll` and `exemptionShare`.
    pub group: Option<Group>,
    /// Days in the year with a permanent establishment in the province, if not all. In Ontario, the days while
    /// eligible. Spec: `days`.
    pub days_in_province: Option<i64>,
    /// With `group`: the group's days, if not all of the year. In Ontario the most days of any member, and in
    /// British Columbia the days on which at least one member had a permanent establishment there.
    /// Spec: `groupDays`.
    pub group_days: Option<i64>,
}

/// The tax of one employer for one year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tax {
    /// The exemption that was used. Spec: `exemption`.
    pub exemption: i64,
    /// The part of the payroll that the rate is on. Spec: `taxable`.
    pub taxable: i64,
    /// The rate, in thousandths of a percent: 1950 is 1.95%. Spec: `rate`.
    pub rate: i64,
    /// The tax for the year. Spec: `tax`.
    pub tax: i64,
}

impl Employer {
    /// An eligible employer alone, there for the whole of `year`, with a `payroll` in cents.
    /// Spec: `year`, `province` and `payroll`.
    pub fn new(year: i32, province: Province, payroll: i64) -> Employer {
        Employer { year, province, payroll, charity: false, exemption_eligible: true, group: None, days_in_province: None, group_days: None }
    }

    /// A registered charity in Ontario, or a charity or non-profit employer in British Columbia. Spec: `charity`.
    pub fn charity(mut self) -> Self {
        self.charity = true;
        self
    }

    /// An employer that Ontario gives no exemption, such as a public body. Spec: `eligible`.
    pub fn ineligible(mut self) -> Self {
        self.exemption_eligible = false;
        self
    }

    /// Counted with associated employers: the payroll of all of them with this one, and this employer's share of
    /// the exemption, 0 if they filed no agreement. Spec: `groupPayroll` and `exemptionShare`.
    pub fn group(mut self, group_payroll: i64, exemption_share: i64) -> Self {
        self.group = Some(Group { payroll: group_payroll, exemption_share });
        self
    }

    /// Days in the year with a permanent establishment in the province, if not all. Spec: `days`.
    pub fn days_in_province(mut self, days: i64) -> Self {
        self.days_in_province = Some(days);
        self
    }

    /// With [`group`](Employer::group): the group's days, if not all of the year. Spec: `groupDays`.
    pub fn group_days(mut self, days: i64) -> Self {
        self.group_days = Some(days);
        self
    }

    /// The tax for the year.
    pub fn calculate(&self) -> Result<Tax, Error> {
        calculate(self)
    }
}

/// The tax of one employer for one year.
pub fn calculate(employer: &Employer) -> Result<Tax, Error> {
    if let Some(g) = employer.group {
        if g.payroll < 0 {
            return Err(Error::Negative("group.payroll"));
        }
    }
    let x = rules::calculate(&rules::Request {
        year: employer.year,
        province: employer.province,
        payroll: employer.payroll,
        charity: employer.charity,
        eligible: employer.exemption_eligible,
        group: employer.group.map(|g| (g.payroll, g.exemption_share)),
        days: employer.days_in_province,
        group_days: employer.group_days,
    })?;
    Ok(Tax { exemption: x.exemption, taxable: x.taxable, rate: x.rate, tax: x.tax })
}

/// The days that set the share of a year's remuneration for the territorial payroll tax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerritoryDays {
    /// Days worked in the territory, with parts of days. Spec: `days`.
    pub worked: i64,
    /// Days employed by that employer in the year. Spec: `employed`.
    pub employed: i64,
}

/// One employee's year with one employer, for the 2% payroll tax of the Northwest Territories and Nunavut.
///
/// An employee who normally works in the territory pays the tax on all the remuneration. One who normally works
/// outside pays it on the share for the days worked there, and pays nothing if that share is $5,000 or less.
///
/// ```
/// use payroll_ca::payroll_tax::TerritorialYear;
///
/// // $90,000.00 in the year, with 60 of 240 days worked in the territory.
/// let t = TerritorialYear::new(9_000_000).days(60, 240).calculate().expect("refused");
/// assert_eq!(t.taxable, 2_250_000);
/// assert_eq!(t.tax, 45_000);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[must_use = "a year does nothing until `calculate`"]
pub struct TerritorialYear {
    /// All the remuneration from that employer in the year. Spec: `remuneration`.
    pub remuneration: i64,
    /// The days worked in the territory and the days employed. `None` is an employee who worked there all year.
    /// Spec: `days`, `employed`.
    pub days: Option<TerritoryDays>,
    /// Whether the employee normally works outside the territory: the position requires it for more than half of
    /// the days. `None` is yes when `worked` is less than half of `employed`. Spec: `outside`.
    pub outside: Option<bool>,
}

/// The territorial payroll tax for a year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerritorialTax {
    /// The remuneration that the tax is on. Spec: `share`.
    pub taxable: i64,
    /// The tax for the year. Spec: `tax`.
    pub tax: i64,
}

impl TerritorialYear {
    /// A year with this remuneration, for an employee who worked in the territory all year.
    pub fn new(remuneration: i64) -> Self {
        TerritorialYear { remuneration, days: None, outside: None }
    }

    /// The days worked in the territory, and the days employed by that employer in the year. Spec: `days`,
    /// `employed`.
    pub fn days(mut self, worked: i64, employed: i64) -> Self {
        self.days = Some(TerritoryDays { worked, employed });
        self
    }

    /// Whether the employee normally works outside the territory. It needs `days`. Spec: `outside`.
    pub fn outside(mut self, outside: bool) -> Self {
        self.outside = Some(outside);
        self
    }

    /// The remuneration that the tax is on, and the tax.
    pub fn calculate(&self) -> Result<TerritorialTax, Error> {
        if self.remuneration < 0 {
            return Err(Error::Negative("remuneration"));
        }
        let (worked, employed, outside) = match self.days {
            Some(d) => {
                if d.employed < 1 || d.worked < 0 || d.employed < d.worked {
                    return Err(Error::TerritoryDays);
                }
                (d.worked, d.employed, self.outside.unwrap_or(2 * d.worked < d.employed))
            }
            None if self.outside == Some(true) => return Err(Error::OutsideNeedsDays),
            None => (1, 1, false),
        };
        let (taxable, tax) = crate::rules::employer::territorial_year(self.remuneration, worked, employed, outside);
        Ok(TerritorialTax { taxable, tax })
    }
}
