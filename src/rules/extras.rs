//! Annual deductions and credits that most employees do not have (`TaxLean/Rules/Extras.lean`).

use crate::arith::round_div;
use crate::params::Province;

/// Annual amounts that most employees do not have. Money is in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Extras {
    /// Deduction for living in a prescribed zone, from Form TD1. Spec: `HD`.
    pub northern_residents_deduction: i64,
    /// Other annual deductions that a tax services office authorized, such as child care. Spec: `F1`.
    pub other_deductions: i64,
    /// Other federal credits that a tax services office authorized, as amounts of tax. Spec: `K3`.
    pub federal_credits: i64,
    /// Other provincial credits, as amounts of tax. Spec: `K3P`.
    pub provincial_credits: i64,
    /// Cost for the year of labour-sponsored fund shares with a federal credit. Spec: `FUND`.
    pub federal_fund_shares: i64,
    /// Cost for the year of labour-sponsored fund shares with a provincial credit. Spec: `FUNDP`.
    pub provincial_fund_shares: i64,
    /// Dependants under 19 plus dependants with a disability, for Ontario. Spec: `DEPENDANTS`.
    pub dependants: i64,
}

impl Extras {
    /// `LCF` for the year: 15% of the cost, up to `$750`.
    pub(crate) fn lcf(&self) -> i64 {
        round_div(15 * self.federal_fund_shares, 100).min(75000)
    }

    /// `LCP` for the year. Four provinces have the credit.
    pub(crate) fn lcp(&self, p: Province) -> i64 {
        match p {
            Province::MB => round_div(15 * self.provincial_fund_shares, 100).min(180000),
            Province::NB | Province::NS => round_div(20 * self.provincial_fund_shares, 100).min(200000),
            Province::SK => round_div(175 * self.provincial_fund_shares, 1000).min(87500),
            _ => 0,
        }
    }

    /// Annual deductions from income.
    pub(crate) fn deductions(&self) -> i64 {
        self.northern_residents_deduction + self.other_deductions
    }
}
