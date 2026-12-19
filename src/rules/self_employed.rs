//! Workers who are not employees, and the employment codes in box 29 of the T4: `TaxLean/SelfEmployed.lean`.

use crate::arith::{mul_div, round_div};

/// The codes under "Other information" for each code in box 29. 88 is income that is exempt under the Indian Act.
pub(crate) fn codes_for(work: u32) -> &'static [u32] {
    match work {
        11 => &[81],
        12 => &[82, 88],
        13 => &[83, 88],
        17 => &[78, 79, 80, 88],
        _ => &[],
    }
}

/// Codes for workers who are not employees.
pub(crate) const NOT_EMPLOYEES: [u32; 4] = [11, 12, 13, 17];

/// All the codes for gross income.
pub(crate) const ALL: [u32; 7] = [78, 79, 80, 81, 82, 83, 88];

/// A week's insurable earnings of a driver or a barber whose real earnings and expenses are not known:
/// 1/390 of the year's maximum for each day worked, and at most 1/78 of it.
pub(crate) fn week(top: i64, days: i64) -> i64 {
    round_div(days * top, 390).min(round_div(top, 78))
}

/// A fisher's part of a catch. `share` is in hundredths of a percent.
///
/// * Type 1 owns or leases the boat or gear, or employs others: 25% of the gross value comes off, then what
///   the other crew members get, then wages.
/// * Type 2 is any other: the share is of `gross`.
pub(crate) fn fisher(owner: bool, gross: i64, crew: i64, wages: i64, share: i64) -> i64 {
    if owner {
        mul_div((3 * gross - 4 * crew - 4 * wages).max(0), share, 40000)
    } else {
        mul_div(gross, share, 10000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CRA's examples.
    #[test]
    fn the_examples() {
        // Three days in 2024: $486.15, which is under the most for a week, $810.26.
        assert_eq!((week(6320000, 3), round_div(6320000, 78)), (48615, 81026));
        // Fishers, examples 1 and 2: one owner, and two who share 65% and 35%.
        assert_eq!(fisher(true, 120000, 0, 0, 10000), 90000);
        assert_eq!(fisher(true, 100000, 0, 0, 6500), 48750);
        assert_eq!(fisher(true, 100000, 0, 0, 3500), 26250);
        // Example 3: a fisher alone, with no boat.
        assert_eq!(fisher(false, 10000, 0, 0, 10000), 10000);
        // Example 4: the owner, after two crew members with 20% each.
        assert_eq!((fisher(false, 100000, 0, 0, 2000), fisher(true, 100000, 40000, 0, 10000)), (20000, 35000));
        // Example 5: 15% is taken off for the boat before the crew's shares, and two owners have 60% and 40%.
        assert_eq!(fisher(false, 85000, 0, 0, 1500), 12750);
        assert_eq!(fisher(true, 100000, 25500, 0, 6000), 29700);
        assert_eq!(fisher(true, 100000, 25500, 0, 4000), 19800);
    }

    /// More days never give less, and a week is never over its maximum.
    #[test]
    fn a_week_has_a_maximum() {
        let top = 6_890_000;
        for days in 0..7 {
            assert!(week(top, days) <= week(top, days + 1));
            assert!(week(top, days + 1) <= round_div(top, 78));
        }
    }
}
