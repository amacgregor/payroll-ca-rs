//! Builds a request from a case's `input`, as the oracle of lean-payroll-ca reads it (`Oracle.lean`),
//! and lists a result under the names of `schema/result.schema.json`.
//!
//! It is a table of names. It refuses a key that it does not know, so a field that a later
//! `specVersion` adds fails the tests.

use payroll_ca::{calculate, Commission, Edition, Extras, Lump, PayResult, Place, Province, Relief, Request, Sector, Varies};
use serde_json::{Map, Value};

const COUNTS: [&str; 11] = ["P", "n", "N", "PM", "NTOTAL", "PR", "RETRON", "DEPENDANTS", "ER", "COMPCT", "WCBRATE"];

const MONEY: [&str; 72] = [
    "I",
    "G",
    "I1",
    "E",
    "FA",
    "TC",
    "TCP",
    "F",
    "U1",
    "F2",
    "L",
    "HD",
    "F1",
    "K3",
    "K3P",
    "FUND",
    "FUNDP",
    "PIYTD",
    "IEYTD",
    "D",
    "D2",
    "D1",
    "QPIPYTD",
    "B1",
    "F4",
    "F5BYTD",
    "B",
    "RETRO",
    "F3",
    "DT",
    "D2T",
    "IYTD",
    "FYTD",
    "F2YTD",
    "F5AYTD",
    "U1YTD",
    "M",
    "M1",
    "PI",
    "IE",
    "IP",
    "QI",
    "CASH",
    "PEYTD",
    "IPYTD",
    "PI1",
    "IE1",
    "IP1",
    "GROSS",
    "GROSS1",
    "QE",
    "QF",
    "QQ",
    "QL",
    "QJ",
    "QK1",
    "G1",
    "QF1",
    "H1",
    "CSA1",
    "QM",
    "QIYTD",
    "QFYTD",
    "CSAYTD",
    "COM",
    "QPIPRYTD",
    "HSFPAYROLL",
    "HSFPAY",
    "PTPAY",
    "LASTI",
    "WCBPAY",
    "WCBYTD",
];

const FLAGS: [&str; 6] = ["option2", "formulaClaims", "CPPX", "EIX", "QPIPX", "PENSION"];

const OTHERS: [&str; 5] = ["edition", "date", "province", "HSFSECTOR", "HSFEXEMPT"];

/// The steps that the oracle also reports. The libraries do not.
pub const FACTORS: [&str; 30] = [
    "TC",
    "TCP",
    "QE",
    "F5",
    "F5A",
    "F5B",
    "A",
    "A1",
    "A2",
    "AB",
    "annualTax",
    "K1",
    "K2",
    "K4",
    "T3",
    "T1",
    "K1P",
    "K2P",
    "K4P",
    "K5P",
    "T4",
    "V1",
    "V2",
    "S",
    "T2",
    "H",
    "CSA",
    "CSB",
    "G",
    "WCBMAX",
];

/// Every name that a case's `input` can have.
pub fn keys() -> Vec<&'static str> {
    COUNTS.iter().chain(&MONEY).chain(&FLAGS).chain(&OTHERS).copied().chain(["WCBMAX", "rules"]).collect()
}

type Input = Map<String, Value>;

fn opt(j: &Input, k: &str) -> Option<i64> {
    j.get(k).and_then(Value::as_i64)
}

fn int(j: &Input, k: &str) -> i64 {
    opt(j, k).unwrap_or(0)
}

fn flag(j: &Input, k: &str) -> bool {
    j.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn check_fields(j: &Input) -> Result<(), String> {
    for (k, v) in j {
        let k = k.as_str();
        if COUNTS.contains(&k) || MONEY.contains(&k) || k == "WCBMAX" {
            match v.as_i64() {
                Some(n) if v.is_i64() || v.is_u64() => {
                    if n < 0 {
                        return Err(format!("{k} must not be negative"));
                    }
                }
                _ => return Err(format!("{k} must be a whole number")),
            }
        } else if FLAGS.contains(&k) {
            if !v.is_boolean() {
                return Err(format!("{k} must be true or false"));
            }
        } else if k == "rules" {
            return Err("this library has the published rules only".into());
        } else if !OTHERS.contains(&k) {
            return Err(format!("unknown field {k}"));
        }
    }
    Ok(())
}

/// Refuses fields that are given without what they belong to. The types of the library rule most of these out.
fn check_together(j: &Input) -> Result<(), String> {
    let has = |k: &str| j.contains_key(k);
    let only = |ok: bool, ks: &[&str], why: &str| match ks.iter().find(|k| has(k) && !ok) {
        Some(k) => Err(format!("{k} needs {why}")),
        None => Ok(()),
    };
    let varies = flag(j, "option2");
    let lump = has("B") || has("RETRO");
    if has("G") && has("I") {
        return Err("G cannot be given with I".into());
    }
    if has("B") && has("RETRO") {
        return Err("RETRO cannot be given with B".into());
    }
    only(has("I1"), &["G", "E", "N", "FA", "PI1", "IE1", "IP1", "GROSS1"], "I1")?;
    only(has("G"), &["I1"], "G")?;
    only(varies, &["IYTD", "FYTD", "F2YTD", "F5AYTD", "U1YTD", "M", "M1", "NTOTAL", "PEYTD", "IPYTD"], "option2")?;
    only(varies || has("G"), &["n", "QM", "QIYTD", "QFYTD", "CSAYTD", "COM", "COMPCT"], "option2 or G")?;
    only(lump, &["F3", "PR", "G1", "QF1", "H1", "CSA1"], "B or RETRO")?;
    only(lump || varies, &["B1", "F4", "F5BYTD"], "B, RETRO or option2")?;
    only(has("RETRO"), &["RETRON"], "RETRO")?;
    only(has("HSFPAYROLL"), &["HSFSECTOR", "HSFPAY", "HSFEXEMPT"], "HSFPAYROLL")?;
    only(has("WCBRATE"), &["WCBPAY", "WCBYTD", "WCBMAX"], "WCBRATE")?;
    only(opt(j, "COM").is_some() || has("G"), &["COMPCT"], "COM or G")
}

fn days_in(y: i64, m: i64) -> i64 {
    match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn edition(j: &Input) -> Result<&'static Edition, String> {
    if let Some(v) = j.get("edition") {
        let name = v.as_str().ok_or("edition must be a string")?;
        return Edition::named(name).ok_or(format!("unknown edition {name}"));
    }
    let parts = j.get("date").ok_or("missing field edition or date")?.as_array().ok_or("date must be [year, month, day]")?;
    let part = |i: usize| parts.get(i).and_then(Value::as_u64).map(|n| n as i64).ok_or("date must be [year, month, day]");
    if parts.len() != 3 {
        return Err("date must be [year, month, day]".into());
    }
    let (y, m, d) = (part(0)?, part(1)?, part(2)?);
    if !(1..=12).contains(&m) || d < 1 || days_in(y, m) < d {
        return Err("no such date".into());
    }
    Edition::for_date(y as i32, m as u32, d as u32).ok_or("no edition on file for that date".into())
}

fn pick<T: Copy>(j: &Input, k: &str, names: &[(&str, T)], dflt: T) -> Result<T, String> {
    match j.get(k) {
        None => Ok(dflt),
        Some(v) => names.iter().find(|n| v.as_str() == Some(n.0)).map(|n| n.1).ok_or(format!("{k} has no such value")),
    }
}

/// The edition and the request of a case's `input`.
pub fn read(input: &Value) -> Result<(&'static Edition, Request), String> {
    let j = input.as_object().ok_or("a request is an object")?;
    check_fields(j)?;
    check_together(j)?;
    let pname = j.get("province").ok_or("missing field province")?.as_str().ok_or("province must be a string")?;
    let place = match pname {
        "QC" => Place::Quebec,
        _ => Place::Other(Province::from_code(pname).ok_or(format!("unknown province {pname}"))?),
    };
    let sector = pick(j, "HSFSECTOR", &[("general", Sector::General), ("primary", Sector::Primary), ("public", Sector::Public)], Sector::General)?;
    let relief = pick(j, "HSFEXEMPT", &[("none", Relief::None), ("half", Relief::Half), ("full", Relief::Full)], Relief::None)?;
    let form = j.contains_key("G");
    let pay = opt(j, if form { "G" } else { "I" }).ok_or(if form { "missing field G" } else { "missing field I" })?;
    let mut r = Request::without_periods(place, pay);
    r.lump_sum = if let Some(b) = opt(j, "B") {
        Some(Lump { amount: b, deductions: int(j, "F3"), retro_periods: None })
    } else if let Some(b) = opt(j, "RETRO") {
        if b <= 0 {
            return Err("RETRO must be positive".into());
        }
        Some(Lump { amount: b, deductions: int(j, "F3"), retro_periods: opt(j, "RETRON") })
    } else {
        None
    };
    if flag(j, "option2") {
        r.varies = Some(Varies {
            pay_ytd: opt(j, "IYTD").ok_or("missing field IYTD")?,
            periods_total: opt(j, "NTOTAL"),
            pension_contributions_ytd: int(j, "FYTD"),
            support_payments_ytd: int(j, "F2YTD"),
            additional_cpp_ytd: int(j, "F5AYTD"),
            union_dues_ytd: int(j, "U1YTD"),
            tax_ytd: int(j, "M"),
            lump_tax_ytd: int(j, "M1"),
            pensionable_ytd: opt(j, "PEYTD"),
            insurable_ytd: opt(j, "IEYTD"),
            qpip_eligible_ytd: opt(j, "IPYTD"),
        });
    }
    if form {
        r.commission = Some(Commission {
            annual_remuneration: int(j, "I1"),
            annual_expenses: int(j, "E"),
            days_since_last: opt(j, "N"),
            annual_pension_contributions: int(j, "FA"),
            annual_pensionable: opt(j, "PI1"),
            annual_insurable: opt(j, "IE1"),
            annual_qpip_eligible: opt(j, "IP1"),
            annual_whole: opt(j, "GROSS1"),
        });
    }
    r.pay_periods = opt(j, "P");
    r.period_number = opt(j, "n");
    r.pensionable_pay = opt(j, "PI");
    r.insurable_pay = opt(j, "IE");
    r.qpip_eligible_pay = opt(j, "IP");
    r.whole_pay = opt(j, "GROSS");
    r.cash_pay = opt(j, "CASH");
    r.federal_claim = opt(j, "TC");
    r.provincial_claim = opt(j, "TCP");
    r.formula_claims = flag(j, "formulaClaims");
    r.pension_contributions = int(j, "F");
    r.support_payments = int(j, "F2");
    r.union_dues = int(j, "U1");
    r.additional_tax = int(j, "L");
    r.extras = Extras {
        northern_residents_deduction: int(j, "HD"),
        other_deductions: int(j, "F1"),
        federal_credits: int(j, "K3"),
        provincial_credits: int(j, "K3P"),
        federal_fund_shares: int(j, "FUND"),
        provincial_fund_shares: int(j, "FUNDP"),
        dependants: int(j, "DEPENDANTS"),
    };
    r.pensionable_months = opt(j, "PM").unwrap_or(12);
    r.pensionable_ytd = int(j, "PIYTD");
    r.cpp_ytd = int(j, "D");
    r.cpp2_ytd = int(j, "D2");
    r.ei_ytd = int(j, "D1");
    r.insurable_ytd = opt(j, "IEYTD");
    r.qpip_ytd = int(j, "QPIPYTD");
    r.moved = j.contains_key("DT") || j.contains_key("D2T");
    r.other_plan_cpp_ytd = int(j, "DT");
    r.other_plan_cpp2_ytd = int(j, "D2T");
    r.cpp_exempt = flag(j, "CPPX");
    r.ei_exempt = flag(j, "EIX");
    r.qpip_exempt = flag(j, "QPIPX");
    r.pension_income = flag(j, "PENSION");
    r.earlier_lump_sums = int(j, "B1");
    r.earlier_lump_deductions = int(j, "F4");
    r.earlier_lump_additional_cpp = int(j, "F5BYTD");
    r.quebec.claim = opt(j, "QE");
    r.quebec.fund_shares = int(j, "QQ");
    r.quebec.additional_tax = int(j, "QL");
    r.quebec.annual_deductions = int(j, "QJ");
    r.quebec.authorized_credits = int(j, "QK1");
    r.quebec.pension_contributions = opt(j, "QF");
    r.quebec.taxable_pay = opt(j, "QI");
    r.quebec.periods_left = opt(j, "PR");
    r.quebec.accrued_pay = int(j, "G1");
    r.quebec.accrued_deductions = int(j, "QF1");
    r.quebec.accrued_workers_deduction = int(j, "H1");
    r.quebec.accrued_additional_qpp = int(j, "CSA1");
    r.quebec.pay_ytd = opt(j, "QIYTD");
    r.quebec.deductions_ytd = opt(j, "QFYTD");
    r.quebec.additional_qpp_ytd = opt(j, "CSAYTD");
    r.quebec.tax_ytd = int(j, "QM");
    r.quebec.commission = opt(j, "COM");
    r.quebec.commission_percent = opt(j, "COMPCT").unwrap_or(10000);
    r.employer.ei_multiple = opt(j, "ER").unwrap_or(14000);
    r.employer.qpip_ytd = opt(j, "QPIPRYTD");
    r.employer.health_fund = opt(j, "HSFPAYROLL").map(|total| (total, sector));
    r.employer.health_fund_pay = opt(j, "HSFPAY");
    r.employer.health_fund_relief = relief;
    r.employer.workers_comp_rate = opt(j, "WCBRATE");
    r.employer.workers_comp_pay = opt(j, "WCBPAY");
    r.employer.workers_comp_ytd = int(j, "WCBYTD");
    r.employer.workers_comp_maximum = opt(j, "WCBMAX");
    r.territorial_pay = opt(j, "PTPAY");
    r.last_regular_pay = opt(j, "LASTI");
    Ok((edition(j)?, r))
}

/// A case's `input` to a result, or why not.
pub fn run(input: &Value) -> Result<(Request, PayResult), String> {
    let (e, r) = read(input)?;
    calculate(e, &r).map(|x| (r, x)).map_err(|e| e.to_string())
}

/// The result under the oracle's names, from `tax` to `netPay`.
pub fn named(r: &Request, x: &PayResult) -> Vec<(&'static str, i64)> {
    let mut a = Vec::new();
    let mut o = |k: &'static str, v: Option<i64>| a.extend(v.map(|v| (k, v)));
    o("tax", x.tax);
    o("fedTax", x.federal_tax);
    o("provTax", x.provincial_tax);
    o("bonusTax", x.lump_tax);
    o("fedBonus", x.federal_lump_tax);
    o("provBonus", x.provincial_lump_tax);
    o("C", Some(x.cpp));
    o("C2", Some(x.cpp2));
    o("EI", Some(x.ei));
    o("employerC", Some(x.employer_cpp));
    o("employerC2", Some(x.employer_cpp2));
    o("employerEI", Some(x.employer_ei));
    if r.place == Place::Quebec {
        o("QPIP", Some(x.qpip));
        o("employerQPIP", Some(x.employer_qpip));
    }
    o("HSFRATE", x.health_fund.map(|f| f.rate));
    o("HSF", x.health_fund.map(|f| f.contribution));
    o("WCBBASE", x.workers_comp.map(|w| w.assessable));
    o("WCB", x.workers_comp.map(|w| w.premium));
    o("payrollTax", x.territorial_tax);
    o("netPay", x.net_pay);
    a
}

/// How a result differs from `expected`, which may also have the oracle's steps.
pub fn differences(expected: &Value, r: &Request, x: &PayResult) -> Vec<String> {
    let expected = expected.as_object().unwrap();
    let got = named(r, x);
    let mut diff = Vec::new();
    for (k, v) in &got {
        if expected.get(*k).and_then(Value::as_i64) != Some(*v) {
            diff.push(format!("{k}: {v}, expected {}", expected.get(*k).map_or("nothing".into(), |e| e.to_string())));
        }
    }
    for k in expected.keys() {
        if !got.iter().any(|g| g.0 == k) && !FACTORS.contains(&k.as_str()) {
            diff.push(format!("{k}: nothing, expected {}", expected[k]));
        }
    }
    diff
}
