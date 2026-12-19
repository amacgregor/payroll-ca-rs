//! The pension adjustment: `TaxLean/Pension.lean`.

use crate::arith::round_div;

/// One of the employer's pension plans, with the employee's year in it. Cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// A money purchase plan. Spec: `type` `moneyPurchase`.
    MoneyPurchase {
        /// Contributions by the employee and the employer. Spec: `contributions`.
        contributions: i64,
        /// Forfeited amounts allocated to the employee. Spec: `forfeitures`.
        forfeitures: i64,
        /// Surplus allocated to the employee. Spec: `surplus`.
        surplus: i64,
    },
    /// A deferred profit sharing plan. Spec: `type` `profitSharing`.
    ProfitSharing {
        /// Contributions by the employer. Spec: `contributions`.
        contributions: i64,
        /// Forfeited amounts allocated to the employee. Spec: `forfeitures`.
        forfeitures: i64,
        /// Amounts paid out to the employee. Spec: `paidOut`.
        paid_out: i64,
    },
    /// A defined benefit plan. Spec: `type` `definedBenefit`.
    DefinedBenefit {
        /// The benefit earned in the year. Spec: `benefit`.
        benefit: i64,
        /// $600, or this plan's share of it. Spec: `offset`.
        offset: i64,
    },
}

/// The defined benefit limit, a ninth of the money purchase limit.
pub(crate) fn benefit_limit(year: i32) -> Option<i64> {
    Some(match year {
        2024 => 361_000,
        2025 => 375_667,
        2026 => 393_222,
        2027 => 404_333,
        _ => return None,
    })
}

/// The money purchase limit, from CRA's table of limits.
pub(crate) fn money_purchase_limit(year: i32) -> Option<i64> {
    Some(match year {
        2024 => 3_249_000,
        2025 => 3_381_000,
        2026 => 3_539_000,
        2027 => 3_639_000,
        _ => return None,
    })
}

/// Rounds cents to whole dollars, half up.
pub(crate) fn to_dollar(x: i64) -> i64 {
    100 * round_div(x, 100)
}

pub(crate) fn credit(limit: i64, plan: &Plan) -> i64 {
    match *plan {
        Plan::MoneyPurchase { contributions, forfeitures, surplus } => to_dollar(contributions + forfeitures + surplus),
        Plan::ProfitSharing { contributions, forfeitures, paid_out } => to_dollar((contributions + forfeitures - paid_out).max(0)),
        Plan::DefinedBenefit { benefit, offset } => to_dollar((9 * benefit.min(limit) - offset).max(0)),
    }
}

pub(crate) fn adjustment(limit: i64, plans: &[Plan]) -> i64 {
    plans.iter().map(|p| credit(limit, p)).sum()
}

/// 18% of the year's earnings.
pub(crate) fn eighteen(earnings: i64) -> i64 {
    round_div(18 * earnings, 100)
}

/// The most that the adjustment and the profit sharing credits can be, and how far over they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
    pub most: i64,
    pub over: i64,
    pub profit_sharing_most: i64,
    pub profit_sharing_over: i64,
}

/// `mp` is the year's money purchase limit and `limit` its defined benefit limit.
pub(crate) fn limits(mp: i64, limit: i64, earnings: i64, plans: &[Plan]) -> Limits {
    let most = mp.min(eighteen(earnings));
    let sharing_most = mp.div_euclid(2).min(eighteen(earnings));
    let sharing: i64 = plans.iter().map(|p| if matches!(p, Plan::ProfitSharing { .. }) { credit(limit, p) } else { 0 }).sum();
    Limits {
        most,
        over: (adjustment(limit, plans) - most).max(0),
        profit_sharing_most: sharing_most,
        profit_sharing_over: (sharing - sharing_most).max(0),
    }
}

/// Divides the adjustment between slips in proportion to `weights`, in whole dollars. Each slip has the rounded
/// running total less the one before it, so nothing is lost.
pub(crate) fn shares(amount: i64, total: i64, weights: &[i64]) -> Vec<i64> {
    let mut used = 0;
    weights
        .iter()
        .map(|w| {
            let part = to_dollar(round_div(amount * (used + w), total)) - to_dollar(round_div(amount * used, total));
            used += w;
            part
        })
        .collect()
}
