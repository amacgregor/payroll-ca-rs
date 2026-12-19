//! `oracle t4-summary` and `oracle rl1-summary`. The names are those of `schema/t4-summary-*.schema.json` and
//! `schema/rl1-summary-*.schema.json`.

use super::{flag, keys, need, object, opt, put, whole, year, Refused};
use payroll_ca::summary::{LabourStandardsPay, Rl1Summary, Rl1SummaryResult, T4Summary, T4SummaryResult};
use payroll_ca::{Relief, Sector};
use serde_json::{Map, Value};

const T4_NUMBERS: [&str; 10] = ["year", "box14", "box16", "box16A", "box18", "box20", "box22", "box52", "ER", "paid"];

/// The T4 Summary of a request.
pub fn t4_summary(j: &Value) -> Result<T4Summary, String> {
    let o = object(j, "a request")?;
    keys(o, &T4_NUMBERS, &[])?;
    let mut s = T4Summary::new(year(o)?);
    let set = |field: &mut i64, k: &str| *field = opt(o, k).unwrap_or(*field);
    set(&mut s.employment_income, "box14");
    set(&mut s.cpp, "box16");
    set(&mut s.cpp2, "box16A");
    set(&mut s.ei, "box18");
    set(&mut s.pension_contributions, "box20");
    set(&mut s.income_tax, "box22");
    set(&mut s.pension_adjustment, "box52");
    set(&mut s.ei_multiple, "ER");
    set(&mut s.paid, "paid");
    Ok(s)
}

/// A T4 Summary as the oracle writes it.
pub fn t4_json(s: &T4SummaryResult) -> Value {
    let mut o = Map::new();
    for (k, v) in [
        ("line14", s.employment_income),
        ("line16", s.cpp),
        ("line16A", s.cpp2),
        ("line18", s.ei),
        ("line19", s.employer_ei),
        ("line20", s.pension_contributions),
        ("line22", s.income_tax),
        ("line27", s.employer_cpp),
        ("line27A", s.employer_cpp2),
        ("line52", s.pension_adjustment),
        ("line80", s.total_due),
        ("line82", s.paid),
    ] {
        put(&mut o, k, Some(v));
    }
    put(&mut o, "line84", s.overpayment);
    put(&mut o, "line86", s.balance);
    Value::Object(o)
}

pub fn run_t4(j: &Value) -> Result<Value, Refused> {
    Ok(t4_json(&t4_summary(j)?.calculate()?))
}

const RL1_NUMBERS: [&str; 21] = [
    "year",
    "A",
    "BA",
    "BB",
    "H",
    "I",
    "E",
    "tax25",
    "tax2",
    "paidQPP",
    "paidQPIP",
    "paidTax",
    "paidHSF",
    "paidLabour",
    "HSFPAYROLL",
    "HSFPAY",
    "project",
    "trainingPay",
    "training",
    "trainingCarried",
    "labourType",
];

/// The RL-1 summary of a request.
pub fn rl1_summary(j: &Value) -> Result<Rl1Summary, String> {
    let o = object(j, "a request")?;
    keys(o, &RL1_NUMBERS, &["HSFSECTOR", "HSFEXEMPT", "certificate", "labour"])?;
    let mut s = Rl1Summary::new(year(o)?, need(o, "A")?, need(o, "HSFPAYROLL")?);
    let set = |field: &mut i64, k: &str| *field = opt(o, k).unwrap_or(*field);
    set(&mut s.qpp, "BA");
    set(&mut s.qpp2, "BB");
    set(&mut s.qpip, "H");
    set(&mut s.qpip_insurable_earnings, "I");
    set(&mut s.income_tax, "E");
    set(&mut s.rl25_income_tax, "tax25");
    set(&mut s.other_income_tax, "tax2");
    set(&mut s.qpp_paid, "paidQPP");
    set(&mut s.qpip_paid, "paidQPIP");
    set(&mut s.income_tax_paid, "paidTax");
    set(&mut s.health_fund_paid, "paidHSF");
    set(&mut s.labour_standards_paid, "paidLabour");
    set(&mut s.investment_project_pay, "project");
    set(&mut s.training_spent, "training");
    set(&mut s.training_carried, "trainingCarried");
    s.health_fund_pay = opt(o, "HSFPAY");
    s.skills_fund_payroll = opt(o, "trainingPay");
    s.labour_standards_type = opt(o, "labourType");
    s.training_certificate = flag(o, "certificate")?;
    s.sector = match o.get("HSFSECTOR").map(Value::as_str) {
        None | Some(Some("general")) => Sector::General,
        Some(Some("primary")) => Sector::Primary,
        Some(Some("public")) => Sector::Public,
        Some(_) => return Err("HSFSECTOR must be general, primary or public".to_string()),
    };
    s.health_fund_relief = match o.get("HSFEXEMPT").map(Value::as_str) {
        None | Some(Some("none")) => Relief::None,
        Some(Some("half")) => Relief::Half,
        Some(Some("full")) => Relief::Full,
        Some(_) => return Err("HSFEXEMPT must be none, half or full".to_string()),
    };
    s.labour_standards_pay = match o.get("labour") {
        None => None,
        Some(Value::Array(xs)) => Some(LabourStandardsPay::Employees(xs.iter().map(|x| whole("labour", x)).collect::<Result<_, _>>()?)),
        Some(x) => Some(LabourStandardsPay::Total(whole("labour", x)?)),
    };
    Ok(s)
}

/// An RL-1 summary as the oracle writes it.
pub fn rl1_json(s: &Rl1SummaryResult) -> Value {
    let mut o = Map::new();
    for (k, v) in [
        ("line21", s.qpp),
        ("line22", s.employer_qpp),
        ("line23", s.qpp2),
        ("line24", s.employer_qpp2),
        ("line25", s.qpp_total),
        ("line28", s.qpip),
        ("line29", s.employer_qpip),
        ("line30", s.qpip_total),
        ("line35", s.income_tax),
        ("line36", s.other_income_tax),
        ("line37", s.income_tax_total),
        ("line38", s.deductions_total),
        ("line47", s.deductions_paid),
        ("line48", s.deductions_balance),
        ("line51", s.health_fund_pay),
        ("line52", s.health_fund_exempt_pay),
        ("line53", s.health_fund_subject_pay),
        ("line54", s.health_fund_rate),
        ("line55", s.health_fund),
        ("line57", s.health_fund_balance),
        ("line63", s.labour_standards),
        ("line65", s.labour_standards_balance),
        ("line75", s.skills_fund),
        ("line80", s.balance),
    ] {
        put(&mut o, k, Some(v));
    }
    if let Some(code) = s.health_fund_exempt_code {
        o.insert("code52".to_string(), code.into());
    }
    put(&mut o, "line71", s.skills_fund_payroll);
    put(&mut o, "line73", s.skills_fund_required);
    put(&mut o, "line74", s.skills_fund_training);
    put(&mut o, "trainingLeft", s.training_left);
    Value::Object(o)
}

pub fn run_rl1(j: &Value) -> Result<Value, Refused> {
    Ok(rl1_json(&rl1_summary(j)?.calculate()?))
}
