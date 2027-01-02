//! What each province adds to the shared formula (`TaxLean/Rules/Provinces.lean`,
//! `Brackets.lean` and `Claims.lean`).

use crate::arith::round_div;
use crate::params::{ClaimRule, FederalParams, ProvRule, ProvinceParams, Table};

impl Table {
    /// `R × A − K` with `R × A` rounded to the cent. The table's `Boundary` says which bracket has the income
    /// that is exactly at a threshold.
    pub(crate) fn rate_tax(&self, a: i64) -> i64 {
        let mut b = self.0[0];
        for next in &self.0[1..] {
            if self.1.below(next.threshold, a) {
                break;
            }
            b = *next;
        }
        round_div(b.rate * a, 10000) - b.k
    }
}

/// The Ontario Health Premium on annual taxable income `A`.
fn health_premium(a: i64) -> i64 {
    if a <= 2000000 {
        0
    } else if a <= 3600000 {
        round_div(6 * (a - 2000000), 100).min(30000)
    } else if a <= 4800000 {
        (30000 + round_div(6 * (a - 3600000), 100)).min(45000)
    } else if a <= 7200000 {
        (45000 + round_div(25 * (a - 4800000), 100)).min(60000)
    } else if a <= 20000000 {
        (60000 + round_div(25 * (a - 7200000), 100)).min(75000)
    } else {
        (75000 + round_div(25 * (a - 20000000), 100)).min(90000)
    }
}

impl ProvRule {
    /// `V1`, the surtax on `T4`. The two parts are each rounded before they are added.
    pub(crate) fn v1(&self, t4: i64) -> i64 {
        match *self {
            ProvRule::Ontario { surtax1, surtax2, .. } => {
                if t4 <= surtax1 {
                    0
                } else if t4 <= surtax2 {
                    round_div(20 * (t4 - surtax1), 100)
                } else {
                    round_div(20 * (t4 - surtax1), 100) + round_div(36 * (t4 - surtax2), 100)
                }
            }
            _ => 0,
        }
    }

    /// `V2`, a premium on annual taxable income `A`.
    pub(crate) fn v2(&self, a: i64) -> i64 {
        match self {
            ProvRule::Ontario { .. } => health_premium(a),
            _ => 0,
        }
    }

    /// `S`, the provincial tax reduction. `t` is `T4 + V1`.
    pub(crate) fn s(&self, t: i64, a: i64) -> i64 {
        match *self {
            ProvRule::Ontario { reduction_base, .. } => t.min(2 * reduction_base - t).max(0),
            ProvRule::Bc { reduction_base, reduction_start, reduction_end, reduction_rate } => {
                if a <= reduction_start {
                    t.min(reduction_base)
                } else if a <= reduction_end {
                    t.min(reduction_base - round_div(reduction_rate * (a - reduction_start), 10000)).max(0)
                } else {
                    0
                }
            }
            _ => 0,
        }
    }

    /// The rule for an employee with `n` dependants: Ontario's reduction base becomes `S2 + Y`.
    pub(crate) fn with_dependants(&self, n: i64) -> ProvRule {
        match *self {
            ProvRule::Ontario { surtax1, surtax2, reduction_base, dependant } => {
                ProvRule::Ontario { surtax1, surtax2, reduction_base: reduction_base + n * dependant, dependant }
            }
            r => r,
        }
    }

    /// `K4P`: Yukon's Canada employment credit.
    pub(crate) fn k4p(&self, low: i64, income: i64, cea: i64) -> i64 {
        match self {
            ProvRule::Yukon => round_div(low * income.min(cea), 10000),
            _ => 0,
        }
    }

    /// `K5P`: Alberta's supplemental credit. `credits` is `K1P + K2P`.
    pub(crate) fn k5p(&self, credits: i64) -> i64 {
        match *self {
            ProvRule::Alberta { credit_floor, rate_num, rate_den } => round_div(rate_num * (credits - credit_floor), rate_den).max(0),
            _ => 0,
        }
    }
}

/// An amount that is `top` up to `start`, `floor` from `stop`, and falls in a straight line between.
fn slide_amount(top: i64, floor: i64, start: i64, stop: i64, ni: i64) -> i64 {
    if ni <= start {
        top
    } else if ni < stop {
        round_div(top * (stop - start) - (top - floor) * (ni - start), stop - start)
    } else {
        floor
    }
}

impl FederalParams {
    /// `BPAF` at net income `ni`.
    pub(crate) fn bpaf(&self, ni: i64) -> i64 {
        slide_amount(self.bpa_max, self.bpa_min, self.bpa_start, self.bpa_end, ni)
    }
}

impl ProvinceParams {
    /// The province's basic personal amount at net income `ni`, given the federal `BPAF` there.
    pub(crate) fn claim_amount(&self, bpaf: i64, ni: i64) -> i64 {
        match self.claim {
            ClaimRule::Fixed => self.basic_amount,
            ClaimRule::Federal => bpaf,
            ClaimRule::Slide { floor, start, stop } => slide_amount(self.basic_amount, floor, start, stop, ni),
        }
    }
}
