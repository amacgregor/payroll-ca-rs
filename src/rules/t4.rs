//! T4 slips and the T4 Summary: `TaxLean/T4.lean`.
//!
//! Adds up what one employer paid one employee and withheld in a calendar year:
//!
//! * One slip for each province of employment.
//! * Boxes 24 (EI) and 26 (CPP or QPP) have earnings up to the year's maximum. The slips share it, and the
//!   earliest pays use it first. For box 26 it is the second CPP maximum.
//! * Box 22 is income tax without Quebec's.
//! * Box 56 (QPIP) is blank if it is the same as box 14 or over the maximum.
//! * A box with nothing in it is blank, but 24 and 26, and 56 in Quebec, show 0.
//!
//! Then it makes CRA's yearly check (`pier.rs`). The check for Quebec is for EI only.

use super::deduction::prorate;
use super::pension::{self, Plan};
use super::pier::{self, Line};
use super::self_employed;
use crate::arith::mul_div;
use crate::params::{Edition, Province};
use crate::payroll::{Error, Place};

/// One pay. Money is in cents.
#[derive(Debug, Clone)]
pub(crate) struct Pay {
    pub place: Place,
    /// Employment income for box 14, with taxable benefits and any bonus.
    pub income: i64,
    /// Pensionable earnings, EI insurable earnings, and QPIP insurable earnings.
    pub pi: i64,
    pub ie: i64,
    pub ip: i64,
    /// Income tax that the federal government collects, and Quebec's.
    pub tax: i64,
    pub c: i64,
    pub c2: i64,
    pub ei: i64,
    pub qpip: i64,
    /// The employee's pension plan contributions, union dues and donations from the pay.
    pub rpp: i64,
    pub dues: i64,
    pub donations: i64,
    /// Whether this is a bonus or retroactive increase paid on its own.
    pub alone: bool,
    /// Whether there were pensionable, EI insurable and QPIP insurable earnings. The maximums do not change these.
    pub pensionable: bool,
    pub insurable: bool,
    pub eligible: bool,
    /// Amounts for "Other information", by code.
    pub codes: Vec<(u32, i64)>,
}

fn amount(codes: &[(u32, i64)], c: u32) -> i64 {
    codes.iter().filter(|k| k.0 == c).map(|k| k.1).sum()
}

impl Pay {
    /// The amount for one code.
    fn code(&self, c: u32) -> i64 {
        amount(&self.codes, c)
    }

    fn quebec(&self) -> bool {
        self.place == Place::Quebec
    }
}

/// Amounts that are in box 14 too.
pub(crate) const IN_BOX14: [u32; 9] = [30, 32, 34, 36, 38, 40, 42, 43, 90];

/// Every code that a slip can have under "Other information", in rising order: those in box 14, those that
/// are not in it, or are in box 20 (74, 75, 94) or 44 (95), 96, which is in box 14, in code 71 or in both,
/// and those of `self_employed.rs`.
pub(crate) const CODES: [u32; 35] =
    [30, 31, 32, 33, 34, 36, 38, 39, 40, 41, 42, 43, 66, 67, 69, 71, 74, 75, 77, 78, 79, 80, 81, 82, 83, 85, 86, 87, 88, 90, 91, 92, 94, 95, 96];

/// What is left of a maximum for an amount.
fn room(top: i64, used: i64, amount: i64) -> i64 {
    amount.min(top - used).max(0)
}

/// Cuts insurable and pensionable earnings at the year's maximums, in the order of the pays.
pub(crate) fn limit(top_e: i64, top_p: i64, pays: &[Pay]) -> Vec<Pay> {
    let (mut e, mut p) = (0, 0);
    pays.iter()
        .map(|x| {
            let (ie, pi) = (room(top_e, e, x.ie), room(top_p, p, x.pi));
            e += ie;
            p += pi;
            Pay { ie, pi, ..x.clone() }
        })
        .collect()
}

/// The pays of one province.
struct Group<'a> {
    place: Place,
    pays: Vec<&'a Pay>,
}

/// One group for each province, in the order that the provinces first have a pay.
fn groups(pays: &[Pay]) -> Vec<Group<'_>> {
    let mut gs: Vec<Group> = Vec::new();
    for x in pays {
        match gs.iter_mut().find(|g| g.place == x.place) {
            Some(g) => g.pays.push(x),
            None => gs.push(Group { place: x.place, pays: vec![x] }),
        }
    }
    gs
}

pub(crate) fn sum<'a>(f: impl Fn(&Pay) -> i64, pays: impl IntoIterator<Item = &'a Pay>) -> i64 {
    pays.into_iter().map(f).sum()
}

/// The marks in box 28.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Marks {
    pub cpp: bool,
    pub ei: bool,
    pub qpip: bool,
}

/// The boxes of a slip. `None` is blank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Slip {
    pub box10: Place,
    pub box14: Option<i64>,
    pub box16: Option<i64>,
    pub box16a: Option<i64>,
    pub box17: Option<i64>,
    pub box17a: Option<i64>,
    pub box18: Option<i64>,
    pub box20: Option<i64>,
    pub box22: Option<i64>,
    pub box24: i64,
    pub box26: i64,
    pub box44: Option<i64>,
    pub box46: Option<i64>,
    pub box55: Option<i64>,
    pub box56: Option<i64>,
    /// The marks in box 28: CPP or QPP, EI, and QPIP.
    pub exempt: Marks,
    pub box52: Option<i64>,
    pub other: Vec<(u32, i64)>,
    pub box29: Option<u32>,
    pub box45: Option<i64>,
}

pub(crate) fn filled(x: i64) -> Option<i64> {
    if x == 0 {
        None
    } else {
        Some(x)
    }
}

/// What is wrong with the codes on a slip, if anything. `box14`, `box20` are its amounts.
fn code_problem(year: i32, place: Place, box14: i64, box20: i64, c: impl Fn(u32) -> i64) -> Option<Error> {
    if let Some(k) = IN_BOX14.iter().find(|k| box14 < c(**k)) {
        // Code `k` is part of box 14.
        Some(Error::Code(*k))
    } else if box14 + c(71) < c(96) {
        // Code 96 is part of box 14 or code 71.
        Some(Error::Code(96))
    } else if c(32) < c(33) {
        Some(Error::Code(33))
    } else if c(38) < c(39) + c(41) {
        Some(Error::Code(38))
    } else if c(90) < c(91) + c(92) {
        Some(Error::Code(90))
    } else if box20 < c(74) + c(75) {
        // Codes 74 and 75 are part of box 20.
        Some(Error::Code(74))
    } else if 100000 < c(87) {
        // Code 87 is at most $1,000.
        Some(Error::Code(87))
    } else if c(90) != 0 && year != 2024 && year != 2025 {
        // Codes 90 to 92 are for 2024 and 2025 only.
        Some(Error::Code(90))
    } else if c(96) != 0 && !(2026..=2030).contains(&year) {
        // Code 96 is for 2026 to 2030 only.
        Some(Error::Code(96))
    } else if c(96) != 0 && matches!(place, Place::Other(Province::BC) | Place::Other(Province::NL) | Place::Other(Province::NT)) {
        // Code 96 is not for British Columbia, Newfoundland and Labrador or the Northwest Territories.
        Some(Error::Code(96))
    } else {
        None
    }
}

/// Box 28. `kept` is whether the employee filed form CPT30, or has work in types C to O of form CPT20: then
/// CPP is not marked. Nor is it for a slip with only retiring allowances. With a code in box 29 it is marked
/// unless there is CPP.
fn marks(kept: bool, work: Option<u32>, g: &Group) -> Marks {
    let none = |f: fn(&Pay) -> bool| g.pays.iter().all(|x| !f(x));
    let s = |f: fn(&Pay) -> i64| sum(f, g.pays.iter().copied());
    let only_retiring = g.pays.iter().all(|x| x.income == 0 && x.codes.iter().all(|k| [66, 67, 69].contains(&k.0)));
    Marks {
        cpp: none(|x| x.pensionable) && s(|x| x.c) == 0 && s(|x| x.c2) == 0 && (work.is_some() || (!kept && !only_retiring)),
        ei: none(|x| x.insurable) && s(|x| x.ei) == 0,
        qpip: g.place == Place::Quebec && none(|x| x.eligible) && s(|x| x.qpip) == 0,
    }
}

fn slip(e: &Edition, kept: bool, work: Option<u32>, dental: Option<i64>, g: &Group) -> Slip {
    let s = |f: &dyn Fn(&Pay) -> i64| sum(f, g.pays.iter().copied());
    let quebec = g.place == Place::Quebec;
    let in_quebec = |x: Option<i64>| if quebec { x } else { None };
    let outside = |x: Option<i64>| if quebec { None } else { x };
    let ip = s(&|x| x.ip);
    Slip {
        box10: g.place,
        box14: filled(s(&|x| x.income)),
        box16: outside(filled(s(&|x| x.c))),
        box16a: outside(filled(s(&|x| x.c2))),
        box17: in_quebec(filled(s(&|x| x.c))),
        box17a: in_quebec(filled(s(&|x| x.c2))),
        box18: filled(s(&|x| x.ei)),
        box20: filled(s(&|x| x.rpp)),
        box22: filled(s(&|x| x.tax)),
        box24: s(&|x| x.ie),
        box26: s(&|x| x.pi),
        box44: filled(s(&|x| x.dues)),
        box46: filled(s(&|x| x.donations)),
        box55: in_quebec(filled(s(&|x| x.qpip))),
        box56: in_quebec(if ip != 0 && (ip == s(&|x| x.income) || e.quebec.qpip_max_insurable < ip) { None } else { Some(ip) }),
        exempt: marks(kept, work, g),
        box52: None,
        other: CODES.iter().filter_map(|c| filled(s(&|x| x.code(*c))).map(|x| (*c, x))).collect(),
        box29: work,
        box45: dental,
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Year {
    pub year: i32,
    /// Pay periods in the year, and pensionable months.
    pub p: i64,
    pub pm: i64,
    /// The employer's EI multiple, in parts per 10,000.
    pub er: i64,
    pub pays: Vec<Pay>,
    pub kept: bool,
    /// Pension plans, and whether the employee died in the year: then there is no pension adjustment.
    pub plans: Vec<Plan>,
    pub died: bool,
    /// Boxes 29 and 45.
    pub work: Option<u32>,
    pub dental: Option<i64>,
}

/// What is wrong with a pay for the code in box 29, if anything.
fn work_problem(work: Option<u32>, x: &Pay) -> Option<Error> {
    match work {
        // These codes are for self-employed workers.
        None => x.codes.iter().find(|c| self_employed::ALL.contains(&c.0)).map(|c| Error::CodeNotForWork(c.0)),
        Some(w) => {
            if let Some(c) = x.codes.iter().find(|c| self_employed::ALL.contains(&c.0) && !self_employed::codes_for(w).contains(&c.0)) {
                Some(Error::CodeNotForWork(c.0))
            } else if self_employed::NOT_EMPLOYEES.contains(&w) && x.income != 0 {
                Some(Error::WorkIncome)
            } else if [12, 13, 17].contains(&w) && (x.pi != 0 || x.c != 0 || x.c2 != 0) {
                Some(Error::WorkCpp)
            } else {
                None
            }
        }
    }
}

/// The part of the pays outside Quebec that is above `top`.
fn above(top: i64, pays: &[Pay]) -> i64 {
    let (mut p, mut total) = (0, 0);
    for x in pays {
        if !x.quebec() {
            total += p + x.pi - (p + x.pi).min(p.max(top));
        }
        p += x.pi;
    }
    total
}

/// The check of CPP outside Quebec, for an employee who worked in Quebec too.
fn both_cpp(e: &Edition, y: &Year, pays: &[Pay], inside: &[&Pay], outside: &[&Pay], n: i64) -> (Line, Line) {
    let s = |f: fn(&Pay) -> i64, xs: &[&Pay]| sum(f, xs.iter().copied());
    (
        pier::line(pier::cpp_with(e, y.pm, pier::exemption(e, y.p, n), s(|x| x.pi, outside), s(|x| x.c, inside)), s(|x| x.c, outside)),
        pier::line(pier::cpp2_with(e, y.pm, above(prorate(e.cpp.ympe, y.pm), pays), s(|x| x.c2, inside)), s(|x| x.c2, outside)),
    )
}

/// The slips, and CRA's check of them.
pub(crate) fn calculate(y: &Year) -> Result<(Vec<Slip>, pier::Output), Error> {
    let Some(e) = pier::edition_of(y.year) else { return Err(Error::NoEdition) };
    if y.pays.is_empty() {
        return Err(Error::NoPays);
    }
    if let Some(m) = y.pays.iter().find_map(|x| work_problem(y.work, x)) {
        return Err(m);
    }
    let pays = limit(e.ei.max_insurable, e.cpp.yampe, &y.pays);
    let (inside, outside): (Vec<&Pay>, Vec<&Pay>) = pays.iter().partition(|x| x.quebec());
    let count = |xs: &[&Pay]| xs.iter().filter(|x| 0 < x.pi && !x.alone).count() as i64;
    let s = |f: fn(&Pay) -> i64, xs: &[&Pay]| sum(f, xs.iter().copied());
    let check = |quebec: bool, xs: &[&Pay]| {
        pier::check(&pier::Slip {
            year: y.year,
            quebec,
            pm: y.pm,
            p: y.p,
            er: y.er,
            // The check for Quebec is for EI only: it has no pensionable earnings.
            n: if quebec { 0 } else { count(xs) },
            box16: s(|x| x.c, xs),
            box16a: s(|x| x.c2, xs),
            box18: s(|x| x.ei, xs),
            box24: s(|x| x.ie, xs),
            box26: if quebec { 0 } else { s(|x| x.pi, xs) },
        })
    };
    let a = check(false, &outside)?;
    let b = check(true, &inside)?;
    let ei = Line { required: a.ei.required + b.ei.required, short: a.ei.short + b.ei.short, over: a.ei.over + b.ei.over };
    let ei_owed = |l: &Line| l.short + mul_div(y.er, l.short, 10000);
    let cpp = if inside.is_empty() {
        a.cpp
    } else if outside.is_empty() {
        None
    } else {
        Some(both_cpp(e, y, &pays, &inside, &outside, count(&outside)))
    };
    let cpp_owed = cpp.map_or(0, |(c, c2)| 2 * (c.short + c2.short));
    let out = pier::Output { cpp, ei, owed: cpp_owed + ei_owed(&a.ei) + ei_owed(&b.ei) };
    let mut slips: Vec<Slip> = groups(&pays).iter().map(|g| slip(e, y.kept, y.work, y.dental, g)).collect();
    for s in &slips {
        if let Some(m) = code_problem(y.year, s.box10, s.box14.unwrap_or(0), s.box20.unwrap_or(0), |k| amount(&s.other, k)) {
            return Err(m);
        }
    }
    let Some(limit) = pension::benefit_limit(y.year) else { return Err(Error::NoEdition) };
    let offsets: i64 = y.plans.iter().map(|p| if let Plan::DefinedBenefit { offset, .. } = p { *offset } else { 0 }).sum();
    if 60000 < offsets {
        return Err(Error::PlanOffsets);
    }
    let pa = if y.died { 0 } else { pension::adjustment(limit, &y.plans) };
    let weights: Vec<i64> = slips.iter().map(|s| s.box14.unwrap_or(0)).collect();
    let total: i64 = weights.iter().sum();
    let parts = if total == 0 {
        // With no income on any slip, the first has it all.
        let mut parts = vec![0; weights.len()];
        parts[0] = pa;
        parts
    } else {
        pension::shares(pa, total, &weights)
    };
    for (s, p) in slips.iter_mut().zip(parts) {
        s.box52 = filled(p);
    }
    Ok((slips, out))
}

/// The totals of one payroll account's slips, and what was sent to CRA for the year.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Account {
    pub box16: i64,
    pub box16a: i64,
    pub box18: i64,
    pub box22: i64,
    pub paid: i64,
    pub er: i64,
}

/// The lines that are worked out. QPP is not in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Summary {
    pub line27: i64,
    pub line27a: i64,
    pub line19: i64,
    pub line80: i64,
    /// The overpayment, or the balance due.
    pub line84: Option<i64>,
    pub line86: Option<i64>,
}

pub(crate) fn summary(x: &Account) -> Summary {
    let line19 = mul_div(x.er, x.box18, 10000);
    let line80 = 2 * x.box16 + 2 * x.box16a + x.box18 + line19 + x.box22;
    Summary {
        line27: x.box16,
        line27a: x.box16a,
        line19,
        line80,
        line84: if line80 < x.paid { Some(x.paid - line80) } else { None },
        line86: if x.paid < line80 { Some(line80 - x.paid) } else { None },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pay(place: Place, pi: i64, ie: i64) -> Pay {
        Pay {
            place,
            income: pi,
            pi,
            ie,
            ip: 0,
            tax: 0,
            c: 0,
            c2: 0,
            ei: 0,
            qpip: 0,
            rpp: 0,
            dues: 0,
            donations: 0,
            alone: false,
            pensionable: 0 < pi,
            insurable: 0 < ie,
            eligible: false,
            codes: Vec::new(),
        }
    }

    /// Boxes 24 and 26 on all the slips are the earnings or the maximum, whichever is less.
    #[test]
    fn the_slips_share_the_maximums() {
        let on = Place::Other(Province::ON);
        let pays = vec![pay(on, 4_000_000, 4_000_000), pay(Place::Quebec, 4_000_000, 4_000_000), pay(on, 4_000_000, 1_000_000)];
        let cut = limit(6_000_000, 9_000_000, &pays);
        assert_eq!(cut.iter().map(|x| x.ie).collect::<Vec<_>>(), [4_000_000, 2_000_000, 0]);
        assert_eq!(cut.iter().map(|x| x.pi).collect::<Vec<_>>(), [4_000_000, 4_000_000, 1_000_000]);
        // Above $70,000 outside Quebec: what is left of the third pay. The second, in Quebec, passed the maximum.
        assert_eq!(above(7_000_000, &cut), 1_000_000);
        let gs = groups(&cut);
        assert_eq!(gs.iter().map(|g| (g.place, g.pays.len())).collect::<Vec<_>>(), [(on, 2), (Place::Quebec, 1)]);
    }

    /// What was paid, with the balance or less the overpayment, is line 80. There is never both.
    #[test]
    fn the_summary_balances() {
        for paid in [0, 500_000, 1_000_000] {
            let x = Account { box16: 100_000, box16a: 5_000, box18: 40_000, box22: 300_000, paid, er: 14000 };
            let s = summary(&x);
            assert_eq!(s.line19, 56_000);
            assert_eq!(x.paid + s.line86.unwrap_or(0) - s.line84.unwrap_or(0), s.line80);
            assert!(s.line84.is_none() || s.line86.is_none());
        }
    }
}
