//! The arithmetic that every formula uses.

/// `n / d` rounded to the nearest integer, half up. `d` must be positive.
///
/// The division rounds down and not toward zero, because annual taxable income can be negative.
///
/// ```
/// use payroll_ca::round_div;
/// assert_eq!(round_div(15, 10), 2);
/// assert_eq!(round_div(-5, 10), 0);
/// assert_eq!(round_div(-6, 10), -1);
/// ```
pub fn round_div(n: i64, d: i64) -> i64 {
    if d == 0 {
        // As in the Lean source, where a division by zero is zero.
        return 0;
    }
    (2 * n + d).div_euclid(2 * d)
}

/// `a × b / d` rounded half up, for a product of two amounts of money, which can pass 64 bits.
pub(crate) fn mul_div(a: i64, b: i64, d: i64) -> i64 {
    if d == 0 {
        return 0;
    }
    let (n, d) = (i128::from(a) * i128::from(b), i128::from(d));
    (2 * n + d).div_euclid(2 * d) as i64
}

/// Rounds to the cent, half up, but never rounds a positive amount to zero.
pub(crate) fn cent_up(n: i64, d: i64) -> i64 {
    if 0 < n {
        round_div(n, d).max(1)
    } else {
        round_div(n, d)
    }
}

/// Lean's `/` on integers with a positive divisor: it rounds down.
pub(crate) fn fdiv(n: i64, d: i64) -> i64 {
    if d == 0 {
        return 0;
    }
    n.div_euclid(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_in_the_guide() {
        for (n, want) in [(5, 1), (15, 2), (-5, 0), (-6, -1), (-15, -1), (-16, -2)] {
            assert_eq!(round_div(n, 10), want, "{n}");
        }
    }

    #[test]
    fn cent_up_keeps_a_positive_amount() {
        assert_eq!(cent_up(1, 10000), 1);
        assert_eq!(cent_up(0, 10000), 0);
        assert_eq!(cent_up(-1, 10000), 0);
    }
}
