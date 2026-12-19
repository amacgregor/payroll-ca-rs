//! RL-1 slips and the RL-1 summary: `TaxLean/RL1.lean`.
//!
//! The slip has the pays in Quebec of one employee:
//!
//! * Box A is employment income for Quebec, and boxes J, K, L, P, V and W the taxable benefits in it.
//!   Commissions (M) and tips (S and T) are in it too.
//! * Box G is pensionable earnings, up to the first QPP maximum, or the second if box B.B has an amount.
//!   What was paid outside Quebec before a pay uses the maximum first.
//! * Box I is QPIP insurable earnings, up to the maximum.
//! * Box O is other income. With more than one kind its code is RZ, and each has a code RZ-.
//! * For an employee who worked outside Quebec too, codes B-1, B-2 and G-2 have the CPP, the CPP2 and the
//!   pensionable earnings on those T4 slips.

use super::employer::{self, Relief, Sector, RELIEF_YEARS};
use super::pier::edition_of;
use super::t4::{self, filled};
use crate::arith::{mul_div, round_div};
use crate::params::Edition;
use crate::payroll::{Error, Place};

/// One pay, with what Quebec needs. The lists have amounts by box, kind or code.
#[derive(Debug, Clone)]
pub(crate) struct Pay {
    pub pay: t4::Pay,
    /// Income for box A: `income'`.
    pub income_a: i64,
    /// Quebec income tax.
    pub quebec_tax: i64,
    pub boxes: Vec<(&'static str, i64)>,
    pub other_income: Vec<(&'static str, i64)>,
    pub quebec_codes: Vec<(&'static str, i64)>,
}

impl Pay {
    fn quebec(&self) -> bool {
        self.pay.place == Place::Quebec
    }
}

/// Boxes that have their own amount in a pay.
pub(crate) const BOX_NAMES: [&str; 11] = ["J", "K", "L", "M", "P", "Q", "R", "S", "T", "V", "W"];

/// Taxable benefits, which are part of box A.
const BENEFITS: [&str; 6] = ["J", "K", "L", "P", "V", "W"];

/// Kinds of income in box O. CE is for payments to a corporation.
pub(crate) const KINDS: [&str; 25] = [
    "CA", "CB", "CC", "CD", "RA", "RB", "RC", "RD", "RG", "RH", "RI", "RJ", "RK", "RL", "RM", "RN", "RO", "RP", "RQ", "RR", "RS", "RT", "RU", "RV",
    "RX",
];

/// The code of each kind on a slip with more than one: `"RZ-" ++ k`, in the order of `KINDS`.
pub(crate) const RZ: [&str; 25] = [
    "RZ-CA", "RZ-CB", "RZ-CC", "RZ-CD", "RZ-RA", "RZ-RB", "RZ-RC", "RZ-RD", "RZ-RG", "RZ-RH", "RZ-RI", "RZ-RJ", "RZ-RK", "RZ-RL", "RZ-RM", "RZ-RN",
    "RZ-RO", "RZ-RP", "RZ-RQ", "RZ-RR", "RZ-RS", "RZ-RT", "RZ-RU", "RZ-RV", "RZ-RX",
];

/// Codes with an amount. B-1, B-2, G-2 and the RZ- codes are worked out here.
pub(crate) const CODE_NAMES: [&str; 32] = [
    "A-1", "A-2", "A-3", "A-4", "A-5", "A-7", "A-9", "A-10", "A-11", "A-12", "A-13", "D-1", "D-2", "D-3", "G-1", "G-3", "K-1", "L-2", "L-3", "L-4",
    "L-7", "L-8", "L-9", "L-10", "O-2", "O-3", "O-4", "R-1", "V-1", "201", "211", "235",
];

pub(crate) fn amount(xs: &[(&'static str, i64)], k: &str) -> i64 {
    xs.iter().filter(|x| x.0 == k).map(|x| x.1).sum()
}

/// The total of each name over the pays, without those that are 0.
fn totals(names: &[&'static str], f: impl Fn(&Pay) -> &[(&'static str, i64)], pays: &[&Pay]) -> Vec<(&'static str, i64)> {
    names.iter().filter_map(|k| filled(pays.iter().map(|x| amount(f(x), k)).sum()).map(|x| (*k, x))).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Slip {
    pub a: Option<i64>,
    pub ba: Option<i64>,
    pub bb: Option<i64>,
    pub c: Option<i64>,
    pub d: Option<i64>,
    pub e: Option<i64>,
    pub f: Option<i64>,
    pub g: i64,
    pub h: Option<i64>,
    pub i: i64,
    pub n: Option<i64>,
    pub o: Option<i64>,
    pub code_o: Option<&'static str>,
    /// Boxes J to W.
    pub boxes: Vec<(&'static str, i64)>,
    pub codes: Vec<(&'static str, i64)>,
}

fn t4_pays(pays: &[Pay]) -> Vec<t4::Pay> {
    pays.iter().map(|x| x.pay.clone()).collect()
}

/// Box G: the part of pensionable earnings that is under `top`, for the pays in Quebec.
fn box_g(e: &Edition, top: i64, pays: &[Pay]) -> i64 {
    t4::limit(e.ei.max_insurable, top, &t4_pays(pays)).iter().filter(|x| x.place == Place::Quebec).map(|x| x.pi).sum()
}

fn slip(e: &Edition, pays: &[Pay]) -> Slip {
    let here: Vec<&Pay> = pays.iter().filter(|x| x.quebec()).collect();
    let s = |f: &dyn Fn(&Pay) -> i64| here.iter().map(|x| f(x)).sum::<i64>();
    let cut = t4::limit(e.ei.max_insurable, e.cpp.yampe, &t4_pays(pays));
    let away = || cut.iter().filter(|x| x.place != Place::Quebec);
    let kinds = totals(&KINDS, |x| &x.other_income, &here);
    let one = |k: &'static str, x: i64| if x == 0 { None } else { Some((k, x)) };
    let mut codes = totals(&CODE_NAMES, |x| &x.quebec_codes, &here);
    codes.extend(one("B-1", t4::sum(|x| x.c, away())));
    codes.extend(one("B-2", t4::sum(|x| x.c2, away())));
    codes.extend(one("G-2", t4::sum(|x| x.pi, away())));
    if 1 < kinds.len() {
        codes.extend(kinds.iter().map(|(k, x)| (RZ[KINDS.iter().position(|n| n == k).unwrap_or(0)], *x)));
    }
    Slip {
        a: filled(s(&|x| x.income_a)),
        ba: filled(s(&|x| x.pay.c)),
        bb: filled(s(&|x| x.pay.c2)),
        c: filled(s(&|x| x.pay.ei)),
        d: filled(s(&|x| x.pay.rpp)),
        e: filled(s(&|x| x.quebec_tax)),
        f: filled(s(&|x| x.pay.dues)),
        g: box_g(e, if s(&|x| x.pay.c2) == 0 { e.cpp.ympe } else { e.cpp.yampe }, pays),
        h: filled(s(&|x| x.pay.qpip)),
        i: e.quebec.qpip_max_insurable.min(s(&|x| x.pay.ip)),
        n: filled(s(&|x| x.pay.donations)),
        o: filled(kinds.iter().map(|k| k.1).sum()),
        code_o: match kinds.as_slice() {
            [] => None,
            [(k, _)] => Some(k),
            _ => Some("RZ"),
        },
        boxes: totals(&BOX_NAMES, |x| &x.boxes, &here),
        codes,
    }
}

/// What a slip has of one kind of income in box O.
pub(crate) fn kind(code_o: Option<&str>, o: Option<i64>, codes: &[(&'static str, i64)], k: &str) -> i64 {
    if code_o == Some(k) {
        o.unwrap_or(0)
    } else {
        codes.iter().filter(|x| x.0.strip_prefix("RZ-") == Some(k)).map(|x| x.1).sum()
    }
}

/// What is wrong with the amounts given for a slip, if anything.
fn problem(s: &Slip) -> Option<Error> {
    let bx = |k: &str| amount(&s.boxes, k);
    let code = |k: &str| amount(&s.codes, k);
    let kind = |k: &str| kind(s.code_o, s.o, &s.codes, k);
    let a = s.a.unwrap_or(0);
    let in_a: i64 = BENEFITS.iter().map(|k| bx(k)).sum();
    if bx("R") < code("R-1") || code("R-1") + kind("RJ") + kind("RN") < bx("R") {
        // Box R is code R-1 with any retiring allowance (RJ) and wage loss benefits (RN) on a reserve.
        Some(Error::Rl1Amount("R"))
    } else if a + code("R-1") < in_a + bx("M") + bx("S") + bx("T") {
        // Boxes J, K, L, M, P, S, T, V and W are part of box A.
        Some(Error::Rl1Amount("A"))
    } else if a < code("A-1") + code("A-2") {
        Some(Error::Rl1Amount("A-1"))
    } else if s.d.unwrap_or(0) < code("D-1") + code("D-2") + code("D-3") {
        Some(Error::Rl1Amount("D"))
    } else if code("211") != 0 && (code("211") != a || a != in_a) {
        // Code 211 is for a slip with only benefits in box A, and is the same amount.
        Some(Error::Rl1Amount("211"))
    } else {
        None
    }
}

/// The slip for a year of pays, or nothing if none was in Quebec.
pub(crate) fn calculate(year: i32, pays: &[Pay]) -> Result<Option<Slip>, Error> {
    let Some(e) = edition_of(year) else { return Err(Error::NoEdition) };
    if pays.iter().all(|x| !x.quebec()) {
        return Ok(None);
    }
    let s = slip(e, pays);
    match problem(&s) {
        Some(m) => Err(m),
        None => Ok(Some(s)),
    }
}

/// What is wrong with a pay in Quebec to a worker who is not an employee, if anything.
fn work_problem(work: u32, x: &Pay) -> Option<Error> {
    if x.quebec_tax == 0 && x.other_income.is_empty() {
        None
    } else if work == 11 || x.other_income.iter().any(|o| o.0 != "RD" && o.0 != "RM") || x.other_income.iter().map(|o| o.1).sum::<i64>() == 0 {
        // The RL-1 guide doesn't say how to report work 11. With work 12, 13 or 17, box O has only RD and
        // RM, and with Quebec tax it has the income.
        Some(Error::Rl1Work)
    } else {
        None
    }
}

/// The slip for a worker who is not an employee. There is one if fees had Quebec tax withheld (RD) or there
/// were commissions (RM). QPIP earnings are on it only if there was a premium.
pub(crate) fn worker(year: i32, work: u32, pays: &[Pay]) -> Result<Option<Slip>, Error> {
    let mut here = pays.iter().filter(|x| x.quebec());
    if let Some(m) = here.clone().find_map(|x| work_problem(work, x)) {
        return Err(m);
    }
    if here.all(|x| x.other_income.is_empty()) {
        return Ok(None);
    }
    let pays: Vec<Pay> = pays
        .iter()
        .map(|x| {
            let mut x = x.clone();
            if x.pay.qpip == 0 {
                x.pay.ip = 0;
            }
            x
        })
        .collect();
    calculate(year, &pays)
}

/// One employer's year. Amounts are in cents.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Employer {
    pub year: i32,
    /// Totals of boxes A, B.A, B.B, H, I and E of the RL-1 slips. `A` is the default of `fund_pay` and `training_pay`.
    pub ba: i64,
    pub bb: i64,
    pub h: i64,
    pub i: i64,
    pub e: i64,
    /// Quebec tax on RL-25 slips, and on RL-2 and RL-32 slips.
    pub tax25: i64,
    pub tax2: i64,
    /// Amounts reported during the year: lines 44, 45, 46 and 56.
    pub paid_qpp: i64,
    pub paid_qpip: i64,
    pub paid_tax: i64,
    pub paid_hsf: i64,
    /// Line 50.1, and lines 51 and 71.
    pub payroll: i64,
    pub fund_pay: i64,
    pub training_pay: i64,
    pub sector: Sector,
    pub relief: Relief,
    /// Line 52 with code 06: pay for a large investment project.
    pub project: i64,
    /// Line 61, and what was already paid on it.
    pub labour: i64,
    /// Whether line 60.1 has a code.
    pub lower: bool,
    pub paid_labour: i64,
    /// Eligible training expenditures this year, and carried from earlier years.
    pub training: i64,
    pub carried: i64,
    /// Whether the employer has a training initiative quality certificate.
    pub certificate: bool,
}

/// The lines of the summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Summary {
    pub line21: i64,
    pub line22: i64,
    pub line23: i64,
    pub line24: i64,
    pub line25: i64,
    pub line28: i64,
    pub line29: i64,
    pub line30: i64,
    pub line35: i64,
    pub line36: i64,
    pub line37: i64,
    pub line38: i64,
    pub line47: i64,
    pub line48: i64,
    pub line51: i64,
    pub line52: i64,
    pub code52: Option<&'static str>,
    pub line53: i64,
    /// In hundredths of a percent.
    pub line54: i64,
    /// The contribution to the health services fund.
    pub line55: i64,
    pub line57: i64,
    pub line63: i64,
    pub line65: i64,
    pub line71: Option<i64>,
    pub line73: Option<i64>,
    pub line74: Option<i64>,
    pub line75: i64,
    /// Training expenditures for later years: line 79.5 of the work chart.
    pub carry: Option<i64>,
    pub line80: i64,
}

/// The years whose guides we have.
const SUMMARY_YEARS: [i32; 3] = [2024, 2025, 2026];

/// The most that counts for one employee for labour standards (line 29 of form LE-39.0.2-V). It is the
/// maximum for workers' compensation in every year.
pub(crate) fn labour_max(year: i32) -> Option<i64> {
    Some(match year {
        2024 => 9_400_000,
        2025 => 9_800_000,
        2026 => 10_300_000,
        2027 => 10_600_000,
        _ => return None,
    })
}

/// Line 33 of the form: each employee's pay, up to the maximum.
pub(crate) fn labour_pay(top: i64, pays: &[i64]) -> i64 {
    pays.iter().map(|x| (*x).min(top)).sum()
}

/// The contribution related to labour standards: 0.06%, or 0.05% in 2024 for public employers and daycare
/// centres (line 60.1).
fn labour_standards(lower: bool, x: i64) -> i64 {
    round_div((if lower { 5 } else { 6 }) * x, 10000)
}

/// The payroll above which an employer must spend on training or pay.
const TRAINING_THRESHOLD: i64 = 200_000_000;

/// Lines 71, 73 and 74, and what is left for later years.
#[derive(Debug, Clone, Copy)]
struct Training {
    payroll: i64,
    required: i64,
    used: i64,
    left: i64,
}

fn training(payroll: i64, spent: i64, carried: i64) -> Training {
    let required = round_div(payroll, 100);
    let used = required.min(spent + carried);
    Training { payroll, required, used, left: spent + carried - used }
}

/// Line 52: pay that has no contribution.
fn exempt_pay(x: Relief, project: i64, pay: i64) -> i64 {
    match x {
        Relief::None => project,
        Relief::Half => round_div(pay, 2),
        Relief::Full => pay,
    }
}

pub(crate) fn summary(x: &Employer) -> Result<Summary, Error> {
    if !SUMMARY_YEARS.contains(&x.year) {
        return Err(Error::Rl1SummaryYear);
    }
    if x.lower && x.year != 2024 {
        return Err(Error::LabourStandardsType);
    }
    let Some(e) = edition_of(x.year) else { return Err(Error::NoEdition) };
    if x.relief != Relief::None && !RELIEF_YEARS.contains(&x.year) {
        return Err(Error::HealthFundRelief);
    }
    if x.relief != Relief::None && x.project != 0 {
        // For both, the guide says to contact Revenu Québec.
        return Err(Error::InvestmentProject);
    }
    if x.fund_pay < x.project {
        return Err(Error::InvestmentProject);
    }
    let line29 = mul_div(e.quebec.qpip_employer_rate, x.i, 100000);
    let line25 = 2 * x.ba + 2 * x.bb;
    let line30 = x.h + line29;
    let line35 = x.e + x.tax25;
    let line37 = line35 + x.tax2;
    let line38 = line25 + line30 + line37;
    let line47 = x.paid_qpp + x.paid_qpip + x.paid_tax;
    let line52 = exempt_pay(x.relief, x.project, x.fund_pay);
    let rate = employer::hsf_rate(e, x.sector, x.payroll);
    let line55 = mul_div(rate, x.fund_pay - line52, 10000);
    let line63 = labour_standards(x.lower, x.labour);
    let t = if x.certificate || x.training_pay <= TRAINING_THRESHOLD { None } else { Some(training(x.training_pay, x.training, x.carried)) };
    let line75 = t.map_or(0, |t| t.required - t.used);
    // An employer under the threshold can use this year's expenditures next year, but not older ones.
    let carry = if x.certificate { None } else { Some(t.map_or(x.training, |t| t.left)) };
    Ok(Summary {
        line21: x.ba,
        line22: x.ba,
        line23: x.bb,
        line24: x.bb,
        line25,
        line28: x.h,
        line29,
        line30,
        line35,
        line36: x.tax2,
        line37,
        line38,
        line47,
        line48: line38 - line47,
        line51: x.fund_pay,
        line52,
        code52: match x.relief {
            Relief::Full => Some("01"),
            Relief::Half => Some("02"),
            Relief::None => {
                if x.project == 0 {
                    None
                } else {
                    Some("06")
                }
            }
        },
        line53: x.fund_pay - line52,
        line54: rate,
        line55,
        line57: line55 - x.paid_hsf,
        line63,
        line65: line63 - x.paid_labour,
        line71: t.map(|t| t.payroll),
        line73: t.map(|t| t.required),
        line74: t.map(|t| t.used),
        line75,
        carry,
        line80: line38 - line47 + (line55 - x.paid_hsf) + (line63 - x.paid_labour) + line75,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The guides' example of the training contribution: $2,000.
    #[test]
    fn the_training_example() {
        let t = training(250_000_000, 2_000_000, 300_000);
        assert_eq!((t.required - t.used, t.left), (200_000, 0));
    }

    /// Line 33 is the same by the form's own steps: the total, less what the employees over the maximum have above it.
    #[test]
    fn labour_pay_is_the_forms() {
        let (top, pays) = (labour_max(2026).unwrap(), [5_000_000, 10_300_000, 10_300_001, 25_000_000, 0]);
        let over: Vec<i64> = pays.iter().copied().filter(|x| top < *x).collect();
        let form = pays.iter().sum::<i64>() - (over.iter().sum::<i64>() - top * over.len() as i64);
        assert_eq!(labour_pay(top, &pays), form);
    }

    /// The labour standards maximum is the one for workers' compensation.
    #[test]
    fn the_labour_maximum_is_workers_compensations() {
        for year in [2024, 2025, 2026, 2027] {
            assert_eq!(labour_max(year), employer::wcb_maximum(year, None));
        }
    }

    /// Every kind has its RZ- code.
    #[test]
    fn rz_codes() {
        for (k, rz) in KINDS.iter().zip(RZ) {
            assert_eq!(format!("RZ-{k}"), rz);
        }
    }
}
