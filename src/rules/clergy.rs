//! The clergy residence deduction: `TaxLean/Clergy.lean`.
//!
//! From Part C of form T1223. The form doesn't say how to round, so a third of the income is rounded to the cent.

use crate::arith::round_div;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Year {
    /// Line 1: income from the employment, with any housing benefit or allowance.
    pub income: i64,
    /// Line 3: months in the employment.
    pub months: i64,
    /// Line 6: rent or fair rental value, with utilities.
    pub cost: i64,
    /// Line 7: what is claimed for the same home.
    pub claimed: i64,
    /// The benefit, if the employer provides the home.
    pub provided: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Output {
    pub line2: i64,
    pub line4: i64,
    pub line5: i64,
    pub line8: i64,
    pub line10: i64,
    pub deduction: i64,
    /// The income that tax and CPP are on.
    pub taxable: i64,
}

pub(crate) fn calculate(y: &Year) -> Output {
    let line2 = round_div(y.income, 3);
    let line4 = 1_000_000.min(100_000 * y.months);
    let line5 = line2.max(line4);
    let line8 = (y.cost - y.claimed).max(0);
    let line10 = y.income.min(line5.min(line8));
    let deduction = y.income.min(y.provided + line10);
    Output { line2, line4, line5, line8, line10, deduction, taxable: y.income - deduction }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CRA's examples, as in the Lean source.
    #[test]
    fn cra_examples() {
        let year = |income, cost, provided| Year { income, months: 12, cost, claimed: 0, provided };
        assert_eq!(calculate(&year(5_450_000, 0, 1_950_000)).taxable, 3_500_000);
        assert_eq!(calculate(&year(5_300_000, 1_700_000, 0)).taxable, 3_600_000);
        assert_eq!(calculate(&year(3_500_000, 1_000_000, 0)).taxable, 2_500_000);
    }
}
