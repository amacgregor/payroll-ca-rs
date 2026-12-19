//! Past service pension adjustments: `TaxLean/Pspa.lean`.
//!
//! From CRA's guide T4104. The pension credit of each past year is worked out with the benefits before the
//! event and after it. Both use the benefit limit of the year of the event.

use crate::arith::mul_div;
use crate::rules::pension::{credit, to_dollar, Plan};

/// A past year, with the benefit earned in it before the event and after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Past {
    pub year: i32,
    pub before: i64,
    pub after: i64,
}

/// $600 since 1997, and $1,000 until then.
pub(crate) fn offset(year: i32) -> i64 {
    if year < 1997 {
        100_000
    } else {
        60_000
    }
}

pub(crate) fn credits(limit: i64, f: impl Fn(&Past) -> i64, xs: &[Past]) -> i64 {
    xs.iter().map(|x| credit(limit, &Plan::DefinedBenefit { benefit: f(x), offset: offset(x.year) })).sum()
}

pub(crate) fn basic(after: i64, before: i64, transfers: i64, excess: i64) -> i64 {
    (after - before - transfers + excess).max(0)
}

/// `non_vested` is the credit that the rule for the year of termination took off, and `paid` the benefits
/// already paid or transferred elsewhere.
pub(crate) fn modified(after: i64, before: i64, non_vested: i64, paid: i64, transfers: i64) -> i64 {
    ((after - before).max(0) + non_vested + (paid - (before - after).max(0)).max(0) - transfers).max(0)
}

/// What CRA's test uses: unused RRSP room at the end of last year, which can be negative, PSPAs already
/// counted this year, qualifying withdrawals, and any pension adjustment reversal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Room {
    pub unused: i64,
    pub accumulated: i64,
    pub withdrawals: i64,
    pub reversal: i64,
}

impl Room {
    /// The most that CRA certifies.
    pub(crate) fn most(&self) -> i64 {
        800_000 + self.unused + self.withdrawals - self.accumulated + self.reversal
    }
}

/// The assets in the employee's other plans, years of past service, age, and the cost of the past service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Individual {
    pub assets: i64,
    pub years: i64,
    pub age: i64,
    pub liability: i64,
}

/// The transfer that an individual plan needs, and the PSPA after it. `increase` is by the basic method with
/// no transfer.
pub(crate) fn individual(increase: i64, x: &Individual, r: &Room) -> (i64, i64) {
    let savings = to_dollar(mul_div(x.assets, x.years, 35.min(x.age - 18))) + r.unused.max(0);
    let a = increase.max(savings.min(x.liability));
    let transfer = (a - r.most().max(0)).max(0);
    (transfer, a - transfer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn past(year: i32, before: i64, after: i64) -> Past {
        Past { year, before, after }
    }

    fn room(unused: i64, accumulated: i64) -> Room {
        Room { unused, accumulated, withdrawals: 0, reversal: 0 }
    }

    /// The examples of guide T4104, as in the Lean source.
    #[test]
    fn guide_examples() {
        // Example 7: two years bought in 2021 by an employee over the limit.
        assert_eq!(credits(324_556, |x| x.after, &[past(2004, 0, 330_000), past(2005, 0, 330_000)]), 5_722_000);
        // Example 13: from 1% to 1.5% of earnings.
        let xs = [past(2018, 35_000, 52_500), past(2019, 36_000, 54_000), past(2020, 37_000, 55_500)];
        assert_eq!((credits(309_222, |x| x.after, &xs), credits(309_222, |x| x.before, &xs)), (1_278_000, 792_000));
        assert_eq!(basic(1_278_000, 792_000, 0, 0), 486_000);
        // Example 14: past service is recognized, with $2,000 from an RRSP.
        let xs = [past(2017, 0, 48_100), past(2018, 0, 49_400), past(2019, 0, 50_700), past(2020, 0, 52_000)];
        assert_eq!(basic(credits(324_556, |x| x.after, &xs), 0, 200_000, 0), 1_361_800);
        // Example 17: a flat rate for each month, with $3.30 that isn't counted.
        let xs: Vec<Past> = (2017..=2020).map(|y| past(y, 72_000, 80_040)).collect();
        assert_eq!(basic(credits(324_556, |x| x.after, &xs), credits(324_556, |x| x.before, &xs), 0, 0), 289_600);
        // Examples 18 and 19: new memberships, the second with an excess transfer.
        assert_eq!(basic(1_000_000, 0, 600_000, 0), 400_000);
        assert_eq!(basic(6_000_000, 0, 3_600_000, 0), 2_400_000);
        assert_eq!(basic(6_490_000, 0, 5_000_000, 2_530_000), 4_020_000);
        // Examples 20 and 21: the modified method.
        assert_eq!(modified(5_620_000, 5_620_000, 0, 0, 0), 0);
        assert_eq!(modified(1_800_000, 1_980_000, 350_000, 850_000, 0), 1_020_000);
        // Example 22: an individual pension plan from 1996 to 2019.
        let xs: Vec<Past> = (0..24).map(|i| past(1996 + i, 0, 400_000)).collect();
        assert_eq!(credits(309_222, |x| x.after, &xs), 65_312_000);
        let plan = Individual { assets: 90_000_000, years: 24, age: 59, liability: 92_938_700 };
        assert_eq!(individual(65_312_000, &plan, &room(2_000_000, 0)), (62_512_000, 2_800_000));
        // Examples 24 and 25: what CRA can certify.
        assert_eq!((room(250_000, 100_000).most(), room(50_000, 0).most()), (950_000, 850_000));
    }
}
