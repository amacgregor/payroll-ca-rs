//! The CRA's yearly review of a slip, the Pensionable and Insurable Earnings Review: `TaxLean/Pier.lean`.

use super::deduction::{cpp_exemption, less_other, prorate};
use crate::arith::mul_div;
use crate::params::Edition;
use crate::payroll::Error;

/// The first edition of a year: `editions.find? (·.effective.year == year)`. Both editions of a year have
/// the same amounts for the yearly rules.
pub(crate) fn edition_of(year: i32) -> Option<&'static Edition> {
    crate::data::EDITIONS.iter().find(|e| e.effective.0 == year)
}

/// The basic exemption for `n` pays, in a year of `p`.
pub(crate) fn exemption(e: &Edition, p: i64, n: i64) -> i64 {
    if p <= n {
        e.cpp.exemption
    } else {
        n * cpp_exemption(e, p)
    }
}

/// CPP that the pensionable earnings in box 26 require. `pm` is pensionable months, and `ex` the exemption.
pub(crate) fn cpp(e: &Edition, pm: i64, ex: i64, box26: i64) -> i64 {
    prorate(e.cpp.max_total, pm).min(mul_div(e.cpp.rate, box26 - ex, 10000).max(0))
}

/// CPP2 that they require.
pub(crate) fn cpp2(e: &Edition, pm: i64, box26: i64) -> i64 {
    prorate(e.cpp.max2, pm).min(mul_div(e.cpp.rate2, box26 - prorate(e.cpp.ympe, pm), 10000).max(0))
}

/// EI that the insurable earnings in box 24 require.
pub(crate) fn ei(e: &Edition, box24: i64) -> i64 {
    e.ei.max_premium.min(mul_div(e.ei.rate, box24, 10000).max(0))
}

/// CPP required outside Quebec, with `dq` of QPP in the year.
pub(crate) fn cpp_with(e: &Edition, pm: i64, ex: i64, box26: i64, dq: i64) -> i64 {
    less_other(e, prorate(e.cpp.max_total, pm), dq).max(0).min(mul_div(e.cpp.rate, box26 - ex, 10000).max(0))
}

/// CPP2 required outside Quebec. `above` is the pay there above the maximum pensionable earnings, and
/// `d2q` the QPP2 in the year.
pub(crate) fn cpp2_with(e: &Edition, pm: i64, above: i64, d2q: i64) -> i64 {
    (prorate(e.cpp.max2, pm) - d2q).max(0).min(mul_div(e.cpp.rate2, above, 10000).max(0))
}

/// A T4 slip. Money is in cents.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Slip {
    pub year: i32,
    /// Whether the slip is for Quebec.
    pub quebec: bool,
    /// Pensionable months.
    pub pm: i64,
    /// Pay periods in the year, and the pays with pensionable earnings. 1 and 1 is the whole year.
    pub p: i64,
    pub n: i64,
    pub box16: i64,
    pub box16a: i64,
    pub box18: i64,
    pub box24: i64,
    pub box26: i64,
    /// The employer's EI multiple, in parts per 10,000.
    pub er: i64,
}

/// One contribution: what is required, and how far the slip is below or above it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Line {
    pub required: i64,
    pub short: i64,
    pub over: i64,
}

pub(crate) fn line(required: i64, reported: i64) -> Line {
    Line { required, short: (required - reported).max(0), over: (reported - required).max(0) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Output {
    /// CPP and CPP2, outside Quebec.
    pub cpp: Option<(Line, Line)>,
    pub ei: Line,
    /// What the employer owes: both shares of every shortfall.
    pub owed: i64,
}

/// The employer's share of an EI shortfall.
pub(crate) fn employer_ei(er: i64, short: i64) -> i64 {
    mul_div(er, short, 10000)
}

pub(crate) fn check(s: &Slip) -> Result<Output, Error> {
    let Some(e) = edition_of(s.year) else { return Err(Error::NoEdition) };
    if s.pm < 0 || 12 < s.pm {
        return Err(Error::PensionableMonths);
    }
    if s.pm == 0 && s.box26 != 0 {
        return Err(Error::PensionableEarnings);
    }
    if s.p <= 0 {
        return Err(Error::PayPeriods);
    }
    let e = if s.quebec { e.for_quebec() } else { *e };
    let c = line(cpp(&e, s.pm, exemption(&e, s.p, s.n), s.box26), s.box16);
    let c2 = line(cpp2(&e, s.pm, s.box26), s.box16a);
    let i = line(ei(&e, s.box24), s.box18);
    let pension = if s.quebec { 0 } else { 2 * (c.short + c2.short) };
    Ok(Output { cpp: if s.quebec { None } else { Some((c, c2)) }, ei: i, owed: pension + i.short + employer_ei(s.er, i.short) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slip(year: i32, pm: i64, p: i64, n: i64, box16: i64, box16a: i64, box26: i64) -> Slip {
        Slip { year, quebec: false, pm, p, n, box16, box16a, box18: 0, box24: 0, box26, er: 14000 }
    }

    /// T4001's examples for 2025. The guide deducts pay by pay, so the first and third are one cent short.
    #[test]
    fn the_examples_of_t4001() {
        let l = |required, short, over| Line { required, short, over };
        // Turned 18 in June: 6 months, 13 pays.
        assert_eq!(check(&slip(2025, 6, 26, 13, 66937, 0, 1300000)).unwrap().cpp, Some((l(66938, 1, 0), l(0, 0, 0))));
        // Turned 70 in February: at the maximum for 2 months, with CPP2.
        assert_eq!(check(&slip(2025, 2, 52, 9, 67235, 3005, 1263465)).unwrap().cpp, Some((l(67235, 0, 0), l(3005, 0, 0))));
        // Stopped paying CPP in July: 7 months, 15 pays.
        assert_eq!(check(&slip(2025, 7, 26, 15, 77235, 0, 1500000)).unwrap().cpp, Some((l(77236, 1, 0), l(0, 0, 0))));
    }

    /// The examples on CRA's pages for 2026.
    #[test]
    fn the_examples_for_2026() {
        let e = edition_of(2026).unwrap();
        assert_eq!(cpp(e, 12, exemption(e, 27, 15), 3500000), 196681);
        assert_eq!(cpp(e, 12, exemption(e, 12, 12), 3500000), 187425);
        assert_eq!(cpp2(e, 12, 9000000), 41600);
    }

    /// With nothing paid in Quebec, the check for both is the usual check.
    #[test]
    fn with_nothing_in_quebec() {
        let e = edition_of(2027).unwrap();
        for box26 in [0, 100_000, 5_000_000, 7_500_000, 9_000_000] {
            for pm in [1, 6, 12] {
                let ex = exemption(e, 26, 20);
                assert_eq!(cpp_with(e, pm, ex, box26, 0), cpp(e, pm, ex, box26));
                assert_eq!(cpp2_with(e, pm, box26 - prorate(e.cpp.ympe, pm), 0), cpp2(e, pm, box26));
            }
        }
    }
}
