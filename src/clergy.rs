//! The clergy residence deduction.
//!
//! A member of the clergy or of a religious order, or a regular minister, can deduct the cost of a home. This is
//! Part C of form T1223, for one employee and one year.
//!
//! ```
//! use payroll_ca::clergy::Residence;
//!
//! // Income of $53,000.00 in 12 months, and a home that costs $18,000.00 with utilities.
//! let d = Residence::new(5_300_000, 12).home_cost(1_800_000).calculate().expect("refused");
//! assert_eq!(d.deduction, 1_766_667);
//! assert_eq!(d.taxable, 3_533_333);
//! ```
//!
//! * If the employer provides the home, the deduction is the benefit, which is code 30 of the T4.
//! * If the employee owns or rents it, it is the rent or the fair rental value, with utilities. The most is a
//!   third of the income, or $1,000 for each month up to 10 if that is more.
//!
//! It is never more than the income. Take it off the income that tax and CPP are on, and not off EI insurable
//! earnings. The form doesn't say how to round, so the third of the income is rounded to the cent.
//!
//! Money is in cents.

use crate::payroll::Error;
use crate::rules::clergy as rules;

/// One employee's year, for form T1223. Start with [`Residence::new`], or fill the fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[must_use = "a residence does nothing until `calculate`"]
pub struct Residence {
    /// Income from the employment, with any housing benefit or allowance. Line 1 of form T1223. Spec: `income`.
    pub income: i64,
    /// Months in the employment, from 0 to 12. Line 3 of form T1223. Spec: `months`.
    pub months: i64,
    /// Rent or fair rental value, with utilities, of a home that the employee rents or owns. Line 6 of form
    /// T1223. Spec: `cost`.
    pub home_cost: i64,
    /// Other amounts claimed for the same home. Line 7 of form T1223. Spec: `claimed`.
    pub other_claims: i64,
    /// The benefit, if the employer provides the home. It is part of `income`. Spec: `provided`.
    pub provided_benefit: i64,
}

/// The deduction, with the lines of form T1223 that lead to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deduction {
    /// A third of the income. Line 2 of form T1223. Spec: `line2`.
    pub third_of_income: i64,
    /// $1,000 a month, up to $10,000. Line 4 of form T1223. Spec: `line4`.
    pub monthly_allowance: i64,
    /// The most for a home that the employee rents or owns: the larger of the two. Line 5 of form T1223.
    /// Spec: `line5`.
    pub deduction_limit: i64,
    /// The cost less what is claimed. Line 8 of form T1223. Spec: `line8`.
    pub net_cost: i64,
    /// The deduction for a home that the employee rents or owns. Line 10 of form T1223. Spec: `line10`.
    pub own_home_deduction: i64,
    /// The whole deduction. Spec: `deduction`.
    pub deduction: i64,
    /// The year's income that tax and CPP are on. Spec: `taxable`.
    pub taxable: i64,
}

impl Residence {
    /// A year with `income` in cents from the employment, in `months` months. Spec: `income` and `months`.
    pub fn new(income: i64, months: i64) -> Residence {
        Residence { income, months, ..Residence::default() }
    }

    /// Rent or fair rental value, with utilities, of a home that the employee rents or owns. Line 6 of form
    /// T1223. Spec: `cost`.
    pub fn home_cost(mut self, amount: i64) -> Self {
        self.home_cost = amount;
        self
    }

    /// Other amounts claimed for the same home. Line 7 of form T1223. Spec: `claimed`.
    pub fn other_claims(mut self, amount: i64) -> Self {
        self.other_claims = amount;
        self
    }

    /// The benefit, if the employer provides the home. It is part of the income. Spec: `provided`.
    pub fn provided_benefit(mut self, amount: i64) -> Self {
        self.provided_benefit = amount;
        self
    }

    /// The deduction for the year.
    pub fn calculate(&self) -> Result<Deduction, Error> {
        calculate(self)
    }
}

/// The deduction for one employee's year.
pub fn calculate(residence: &Residence) -> Result<Deduction, Error> {
    let r = residence;
    for (name, amount) in [
        ("income", r.income),
        ("months", r.months),
        ("home_cost", r.home_cost),
        ("other_claims", r.other_claims),
        ("provided_benefit", r.provided_benefit),
    ] {
        if amount < 0 {
            return Err(Error::Negative(name));
        }
    }
    if 12 < r.months {
        return Err(Error::ResidenceMonths);
    }
    if r.income < r.provided_benefit {
        return Err(Error::ProvidedBenefit);
    }
    let o = rules::calculate(&rules::Year {
        income: r.income,
        months: r.months,
        cost: r.home_cost,
        claimed: r.other_claims,
        provided: r.provided_benefit,
    });
    Ok(Deduction {
        third_of_income: o.line2,
        monthly_allowance: o.line4,
        deduction_limit: o.line5,
        net_cost: o.line8,
        own_home_deduction: o.line10,
        deduction: o.deduction,
        taxable: o.taxable,
    })
}
