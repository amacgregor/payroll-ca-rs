//! The T4 Summary and the RL-1 summary.
//!
//! An employer files a summary with its slips. The summary has the totals of the slips, the employer's own
//! contributions, and what is still to pay after the remittances of the year.
//!
//! ```
//! use payroll_ca::summary::T4Summary;
//!
//! // The totals of the T4 slips of one payroll account, and what was sent to the CRA for the year.
//! let s = T4Summary::new(2027).cpp(100_000).ei(50_000).income_tax(900_000).paid(1_200_000).calculate().unwrap();
//! assert_eq!(s.employer_cpp, 100_000); // line 27
//! assert_eq!(s.employer_ei, 70_000); // line 19
//! assert_eq!(s.total_due, 1_220_000); // line 80
//! assert_eq!(s.balance, Some(20_000)); // line 86
//! ```
//!
//! The RL-1 summary also has the employer's contributions to Quebec's health services fund, the contribution
//! related to labour standards, and the contribution to the workforce skills development fund.
//!
//! ```
//! use payroll_ca::summary::Rl1Summary;
//!
//! // $2,500,000.00 in box A of the slips, which is also the total payroll, and $60,000.00 of QPP.
//! let q = Rl1Summary::new(2026, 250_000_000, 250_000_000)
//!     .qpp(6_000_000)
//!     .qpp_paid(12_000_000)
//!     .labour_standards_pay(240_000_000)
//!     .training_spent(2_000_000)
//!     .calculate()
//!     .unwrap();
//! assert_eq!(q.employer_qpp, 6_000_000); // line 22
//! assert_eq!(q.health_fund_rate, 223); // line 54: 2.23%
//! assert_eq!(q.health_fund, 5_575_000); // line 55
//! assert_eq!(q.labour_standards, 144_000); // line 63
//! assert_eq!(q.skills_fund, 500_000); // line 75: 1% of the payroll, less the training
//! assert_eq!(q.balance, 6_219_000); // line 80
//! ```
//!
//! Money is in cents.

use crate::payroll::Error;
use crate::rules::employer::{Relief, Sector, EI_MULTIPLE};
use crate::rules::{pier, rl1, t4};

macro_rules! setters {
    ($($(#[$doc:meta])* $name:ident = $value:expr;)*) => {
        $($(#[$doc])* pub fn $name(mut self, amount: i64) -> Self {
            self.$name = $value(amount);
            self
        })*
    };
}

fn itself(x: i64) -> i64 {
    x
}

/// The first amount that is negative.
fn negative(amounts: &[(&'static str, i64)]) -> Result<(), Error> {
    match amounts.iter().find(|(_, v)| *v < 0) {
        Some((k, _)) => Err(Error::Negative(k)),
        None => Ok(()),
    }
}

/// The totals of one payroll account's T4 slips, and what was sent to the CRA for the year.
///
/// [`T4Summary::new`] starts one, and the methods with the names of the fields fill it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "a summary does nothing until `calculate`"]
pub struct T4Summary {
    /// The calendar year. Spec: `year`.
    pub year: i32,
    /// Total of box 14, employment income. Spec: `box14`.
    pub employment_income: i64,
    /// Total of box 16, the employees' CPP contributions. Spec: `box16`.
    pub cpp: i64,
    /// Total of box 16A, the employees' CPP2 contributions. Spec: `box16A`.
    pub cpp2: i64,
    /// Total of box 18, the employees' EI premiums. Spec: `box18`.
    pub ei: i64,
    /// Total of box 20, contributions to registered pension plans. Spec: `box20`.
    pub pension_contributions: i64,
    /// Total of box 22, income tax deducted. Spec: `box22`.
    pub income_tax: i64,
    /// Total of box 52, pension adjustments. It is in whole dollars. Spec: `box52`.
    pub pension_adjustment: i64,
    /// The employer's EI multiple in parts per 10,000: 14000 unless the employer has a reduced rate. Spec: `ER`.
    pub ei_multiple: i64,
    /// Line 82, what was sent to the CRA for the year. Spec: `paid`.
    pub paid: i64,
}

impl T4Summary {
    /// A summary for a year, with nothing on it.
    pub fn new(year: i32) -> T4Summary {
        T4Summary {
            year,
            employment_income: 0,
            cpp: 0,
            cpp2: 0,
            ei: 0,
            pension_contributions: 0,
            income_tax: 0,
            pension_adjustment: 0,
            ei_multiple: EI_MULTIPLE,
            paid: 0,
        }
    }

    setters! {
        /// Total of box 14, employment income. Spec: `box14`.
        employment_income = itself;
        /// Total of box 16, the employees' CPP contributions. Spec: `box16`.
        cpp = itself;
        /// Total of box 16A, the employees' CPP2 contributions. Spec: `box16A`.
        cpp2 = itself;
        /// Total of box 18, the employees' EI premiums. Spec: `box18`.
        ei = itself;
        /// Total of box 20, contributions to registered pension plans. Spec: `box20`.
        pension_contributions = itself;
        /// Total of box 22, income tax deducted. Spec: `box22`.
        income_tax = itself;
        /// Total of box 52, pension adjustments, in whole dollars. Spec: `box52`.
        pension_adjustment = itself;
        /// The employer's EI multiple in parts per 10,000, for an employer with a reduced rate. Spec: `ER`.
        ei_multiple = itself;
        /// Line 82, what was sent to the CRA for the year. Spec: `paid`.
        paid = itself;
    }

    /// The lines of the T4 Summary.
    pub fn calculate(&self) -> Result<T4SummaryResult, Error> {
        negative(&[
            ("employment_income", self.employment_income),
            ("cpp", self.cpp),
            ("cpp2", self.cpp2),
            ("ei", self.ei),
            ("pension_contributions", self.pension_contributions),
            ("income_tax", self.income_tax),
            ("pension_adjustment", self.pension_adjustment),
            ("ei_multiple", self.ei_multiple),
            ("paid", self.paid),
        ])?;
        if pier::edition_of(self.year).is_none() {
            return Err(Error::NoEdition);
        }
        if self.pension_adjustment % 100 != 0 {
            return Err(Error::PensionAdjustment);
        }
        let s = t4::summary(&t4::Account {
            box16: self.cpp,
            box16a: self.cpp2,
            box18: self.ei,
            box22: self.income_tax,
            paid: self.paid,
            er: self.ei_multiple,
        });
        Ok(T4SummaryResult {
            employment_income: self.employment_income,
            cpp: self.cpp,
            cpp2: self.cpp2,
            ei: self.ei,
            employer_ei: s.line19,
            pension_contributions: self.pension_contributions,
            income_tax: self.income_tax,
            employer_cpp: s.line27,
            employer_cpp2: s.line27a,
            pension_adjustment: self.pension_adjustment,
            total_due: s.line80,
            paid: self.paid,
            overpayment: s.line84,
            balance: s.line86,
        })
    }
}

/// The lines of the T4 Summary. QPP is not in them: it goes to Revenu Québec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct T4SummaryResult {
    /// Line 14, employment income. Spec: `line14`.
    pub employment_income: i64,
    /// Line 16, the employees' CPP contributions. Spec: `line16`.
    pub cpp: i64,
    /// Line 16A, the employees' CPP2 contributions. Spec: `line16A`.
    pub cpp2: i64,
    /// Line 18, the employees' EI premiums. Spec: `line18`.
    pub ei: i64,
    /// Line 19, the employer's EI premiums. Spec: `line19`.
    pub employer_ei: i64,
    /// Line 20, contributions to registered pension plans. Spec: `line20`.
    pub pension_contributions: i64,
    /// Line 22, income tax deducted. Spec: `line22`.
    pub income_tax: i64,
    /// Line 27, the employer's CPP contributions. Spec: `line27`.
    pub employer_cpp: i64,
    /// Line 27A, the employer's CPP2 contributions. Spec: `line27A`.
    pub employer_cpp2: i64,
    /// Line 52, pension adjustments. Spec: `line52`.
    pub pension_adjustment: i64,
    /// Line 80, total deductions reported: both shares of CPP, CPP2 and EI, and the income tax. Spec: `line80`.
    pub total_due: i64,
    /// Line 82, what was sent to the CRA. Spec: `line82`.
    pub paid: i64,
    /// Line 84, the overpayment, if more was sent than line 80. Spec: `line84`.
    pub overpayment: Option<i64>,
    /// Line 86, the balance due, if less was sent than line 80. Spec: `line86`.
    pub balance: Option<i64>,
}

/// The pay that the contribution related to labour standards is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabourStandardsPay {
    /// Line 34 of form LE-39.0.2-V: the pay subject to the contribution, which you worked out.
    Total(i64),
    /// The pay of each employee. Each is cut at the year's maximum, and they are added up.
    Employees(Vec<i64>),
}

/// One employer's year in Quebec, for the RL-1 summary.
///
/// [`Rl1Summary::new`] starts one, and the methods with the names of the fields fill it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "a summary does nothing until `calculate`"]
pub struct Rl1Summary {
    /// The calendar year, from 2024 to 2026. Spec: `year`.
    pub year: i32,
    /// Total of box A of the RL-1 slips, employment income. Spec: `A`.
    pub employment_income: i64,
    /// Total of box B.A of the RL-1 slips, the employees' QPP contributions. Spec: `BA`.
    pub qpp: i64,
    /// Total of box B.B of the RL-1 slips, the employees' QPP2 contributions. Spec: `BB`.
    pub qpp2: i64,
    /// Total of box H of the RL-1 slips, the employees' QPIP premiums. Spec: `H`.
    pub qpip: i64,
    /// Total of box I of the RL-1 slips, QPIP insurable earnings. Spec: `I`.
    pub qpip_insurable_earnings: i64,
    /// Total of box E of the RL-1 slips, Quebec income tax. Spec: `E`.
    pub income_tax: i64,
    /// Quebec income tax on RL-25 slips (box I). Spec: `tax25`.
    pub rl25_income_tax: i64,
    /// Quebec income tax on RL-2 slips (box J) and RL-32 slips (box D). Spec: `tax2`.
    pub other_income_tax: i64,
    /// Line 44, QPP reported for the year. Spec: `paidQPP`.
    pub qpp_paid: i64,
    /// Line 45, QPIP reported for the year. Spec: `paidQPIP`.
    pub qpip_paid: i64,
    /// Line 46, Quebec income tax reported for the year. Spec: `paidTax`.
    pub income_tax_paid: i64,
    /// Line 56, health services fund contributions reported for the year. Spec: `paidHSF`.
    pub health_fund_paid: i64,
    /// What was already paid of the contribution related to labour standards. Spec: `paidLabour`.
    pub labour_standards_paid: i64,
    /// Line 50.1, total payroll, with that of associated employers. It sets the rate of the health services
    /// fund. Spec: `HSFPAYROLL`.
    pub total_payroll: i64,
    /// Line 51, the pay that the health services fund is on, if not `employment_income`. Spec: `HSFPAY`.
    pub health_fund_pay: Option<i64>,
    /// The employer's sector for the health services fund. Spec: `HSFSECTOR`.
    pub sector: Sector,
    /// The health services fund's exemption for agriculture, forestry and fishing, in 2026 and 2027. Spec: `HSFEXEMPT`.
    pub health_fund_relief: Relief,
    /// Line 52 for a large investment project: pay that has no contribution to the health services fund. Spec: `project`.
    pub investment_project_pay: i64,
    /// The pay for the contribution related to labour standards. It is needed: `Total(0)` for an employer that
    /// owes none. Spec: `labour`.
    pub labour_standards_pay: Option<LabourStandardsPay>,
    /// Line 60.1, for 2024 only: 1 a municipality, metropolitan community or public transit authority, 2 a school
    /// service centre, school board or educational institution, 3 a daycare centre, 4 a public health and social
    /// services institution. The rate is then 0.05%. Spec: `labourType`.
    pub labour_standards_type: Option<i64>,
    /// Line 71, total payroll for the workforce skills development fund, if not `employment_income`. Spec: `trainingPay`.
    pub skills_fund_payroll: Option<i64>,
    /// Eligible training expenditures this year. Spec: `training`.
    pub training_spent: i64,
    /// Eligible training expenditures left from earlier years. Spec: `trainingCarried`.
    pub training_carried: i64,
    /// Whether the employer has a training initiative quality certificate, and so owes nothing to the workforce
    /// skills development fund. Spec: `certificate`.
    pub training_certificate: bool,
}

impl Rl1Summary {
    /// A summary for a year. `employment_income` is the total of box A of the RL-1 slips, and `total_payroll`
    /// line 50.1: the total payroll, with that of associated employers.
    pub fn new(year: i32, employment_income: i64, total_payroll: i64) -> Rl1Summary {
        Rl1Summary {
            year,
            employment_income,
            qpp: 0,
            qpp2: 0,
            qpip: 0,
            qpip_insurable_earnings: 0,
            income_tax: 0,
            rl25_income_tax: 0,
            other_income_tax: 0,
            qpp_paid: 0,
            qpip_paid: 0,
            income_tax_paid: 0,
            health_fund_paid: 0,
            labour_standards_paid: 0,
            total_payroll,
            health_fund_pay: None,
            sector: Sector::General,
            health_fund_relief: Relief::None,
            investment_project_pay: 0,
            labour_standards_pay: None,
            labour_standards_type: None,
            skills_fund_payroll: None,
            training_spent: 0,
            training_carried: 0,
            training_certificate: false,
        }
    }

    setters! {
        /// Total of box B.A of the RL-1 slips, the employees' QPP contributions. Spec: `BA`.
        qpp = itself;
        /// Total of box B.B of the RL-1 slips, the employees' QPP2 contributions. Spec: `BB`.
        qpp2 = itself;
        /// Total of box H of the RL-1 slips, the employees' QPIP premiums. Spec: `H`.
        qpip = itself;
        /// Total of box I of the RL-1 slips, QPIP insurable earnings. Spec: `I`.
        qpip_insurable_earnings = itself;
        /// Total of box E of the RL-1 slips, Quebec income tax. Spec: `E`.
        income_tax = itself;
        /// Quebec income tax on RL-25 slips (box I). Spec: `tax25`.
        rl25_income_tax = itself;
        /// Quebec income tax on RL-2 slips (box J) and RL-32 slips (box D). Spec: `tax2`.
        other_income_tax = itself;
        /// Line 44, QPP reported for the year. Spec: `paidQPP`.
        qpp_paid = itself;
        /// Line 45, QPIP reported for the year. Spec: `paidQPIP`.
        qpip_paid = itself;
        /// Line 46, Quebec income tax reported for the year. Spec: `paidTax`.
        income_tax_paid = itself;
        /// Line 56, health services fund contributions reported for the year. Spec: `paidHSF`.
        health_fund_paid = itself;
        /// What was already paid of the contribution related to labour standards. Spec: `paidLabour`.
        labour_standards_paid = itself;
        /// Line 51, the pay that the health services fund is on, if not the total of box A. Spec: `HSFPAY`.
        health_fund_pay = Some;
        /// Line 52 for a large investment project: pay that has no contribution to the health services fund. Spec: `project`.
        investment_project_pay = itself;
        /// Line 60.1, for 2024 only: the kind of public employer or daycare centre, from 1 to 4. Spec: `labourType`.
        labour_standards_type = Some;
        /// Line 71, total payroll for the workforce skills development fund, if not the total of box A. Spec: `trainingPay`.
        skills_fund_payroll = Some;
        /// Eligible training expenditures this year. Spec: `training`.
        training_spent = itself;
        /// Eligible training expenditures left from earlier years. Spec: `trainingCarried`.
        training_carried = itself;
    }

    /// The employer's sector for the health services fund, if not [`Sector::General`]. Spec: `HSFSECTOR`.
    pub fn sector(mut self, sector: Sector) -> Self {
        self.sector = sector;
        self
    }

    /// The health services fund's exemption for agriculture, forestry and fishing. Spec: `HSFEXEMPT`.
    pub fn health_fund_relief(mut self, relief: Relief) -> Self {
        self.health_fund_relief = relief;
        self
    }

    /// The pay subject to the contribution related to labour standards: line 34 of form LE-39.0.2-V. It is 0 for
    /// an employer that owes none. Spec: `labour`.
    pub fn labour_standards_pay(mut self, total: i64) -> Self {
        self.labour_standards_pay = Some(LabourStandardsPay::Total(total));
        self
    }

    /// The pay of each employee, for the contribution related to labour standards. Each is cut at the year's
    /// maximum. Spec: `labour`.
    pub fn labour_standards_employees(mut self, pays: impl Into<Vec<i64>>) -> Self {
        self.labour_standards_pay = Some(LabourStandardsPay::Employees(pays.into()));
        self
    }

    /// The employer has a training initiative quality certificate. Spec: `certificate`.
    pub fn training_certificate(mut self) -> Self {
        self.training_certificate = true;
        self
    }

    /// The lines of the RL-1 summary.
    pub fn calculate(&self) -> Result<Rl1SummaryResult, Error> {
        negative(&[
            ("employment_income", self.employment_income),
            ("qpp", self.qpp),
            ("qpp2", self.qpp2),
            ("qpip", self.qpip),
            ("qpip_insurable_earnings", self.qpip_insurable_earnings),
            ("income_tax", self.income_tax),
            ("rl25_income_tax", self.rl25_income_tax),
            ("other_income_tax", self.other_income_tax),
            ("qpp_paid", self.qpp_paid),
            ("qpip_paid", self.qpip_paid),
            ("income_tax_paid", self.income_tax_paid),
            ("health_fund_paid", self.health_fund_paid),
            ("labour_standards_paid", self.labour_standards_paid),
            ("total_payroll", self.total_payroll),
            ("health_fund_pay", self.health_fund_pay.unwrap_or(0)),
            ("investment_project_pay", self.investment_project_pay),
            ("skills_fund_payroll", self.skills_fund_payroll.unwrap_or(0)),
            ("training_spent", self.training_spent),
            ("training_carried", self.training_carried),
        ])?;
        let labour = match &self.labour_standards_pay {
            None => return Err(Error::LabourStandardsPay),
            Some(LabourStandardsPay::Total(x)) => {
                negative(&[("labour_standards_pay", *x)])?;
                *x
            }
            Some(LabourStandardsPay::Employees(xs)) => {
                negative(&[("labour_standards_pay", xs.iter().copied().min().unwrap_or(0))])?;
                rl1::labour_pay(rl1::labour_max(self.year).unwrap_or(0), xs)
            }
        };
        if self.labour_standards_type.is_some_and(|t| !(1..=4).contains(&t)) {
            return Err(Error::LabourStandardsType);
        }
        let s = rl1::summary(&rl1::Employer {
            year: self.year,
            ba: self.qpp,
            bb: self.qpp2,
            h: self.qpip,
            i: self.qpip_insurable_earnings,
            e: self.income_tax,
            tax25: self.rl25_income_tax,
            tax2: self.other_income_tax,
            paid_qpp: self.qpp_paid,
            paid_qpip: self.qpip_paid,
            paid_tax: self.income_tax_paid,
            paid_hsf: self.health_fund_paid,
            payroll: self.total_payroll,
            fund_pay: self.health_fund_pay.unwrap_or(self.employment_income),
            training_pay: self.skills_fund_payroll.unwrap_or(self.employment_income),
            sector: self.sector,
            relief: self.health_fund_relief,
            project: self.investment_project_pay,
            labour,
            lower: self.labour_standards_type.is_some(),
            paid_labour: self.labour_standards_paid,
            training: self.training_spent,
            carried: self.training_carried,
            certificate: self.training_certificate,
        })?;
        Ok(Rl1SummaryResult {
            qpp: s.line21,
            employer_qpp: s.line22,
            qpp2: s.line23,
            employer_qpp2: s.line24,
            qpp_total: s.line25,
            qpip: s.line28,
            employer_qpip: s.line29,
            qpip_total: s.line30,
            income_tax: s.line35,
            other_income_tax: s.line36,
            income_tax_total: s.line37,
            deductions_total: s.line38,
            deductions_paid: s.line47,
            deductions_balance: s.line48,
            health_fund_pay: s.line51,
            health_fund_exempt_pay: s.line52,
            health_fund_exempt_code: s.code52,
            health_fund_subject_pay: s.line53,
            health_fund_rate: s.line54,
            health_fund: s.line55,
            health_fund_balance: s.line57,
            labour_standards: s.line63,
            labour_standards_balance: s.line65,
            skills_fund_payroll: s.line71,
            skills_fund_required: s.line73,
            skills_fund_training: s.line74,
            skills_fund: s.line75,
            training_left: s.carry,
            balance: s.line80,
        })
    }
}

/// The lines of the RL-1 summary. A balance is negative if more was paid than was due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rl1SummaryResult {
    /// Line 21, the employees' QPP contributions. Spec: `line21`.
    pub qpp: i64,
    /// Line 22, the employer's QPP contributions. Spec: `line22`.
    pub employer_qpp: i64,
    /// Line 23, the employees' QPP2 contributions. Spec: `line23`.
    pub qpp2: i64,
    /// Line 24, the employer's QPP2 contributions. Spec: `line24`.
    pub employer_qpp2: i64,
    /// Line 25, the total of QPP. Spec: `line25`.
    pub qpp_total: i64,
    /// Line 28, the employees' QPIP premiums. Spec: `line28`.
    pub qpip: i64,
    /// Line 29, the employer's QPIP premiums. Spec: `line29`.
    pub employer_qpip: i64,
    /// Line 30, the total of QPIP. Spec: `line30`.
    pub qpip_total: i64,
    /// Line 35, Quebec income tax on RL-1 and RL-25 slips. Spec: `line35`.
    pub income_tax: i64,
    /// Line 36, Quebec income tax on RL-2 and RL-32 slips. Spec: `line36`.
    pub other_income_tax: i64,
    /// Line 37, the total of Quebec income tax. Spec: `line37`.
    pub income_tax_total: i64,
    /// Line 38, the total of QPP, QPIP and Quebec income tax. Spec: `line38`.
    pub deductions_total: i64,
    /// Line 47, what was reported of them for the year. Spec: `line47`.
    pub deductions_paid: i64,
    /// Line 48, the balance of QPP, QPIP and Quebec income tax. Spec: `line48`.
    pub deductions_balance: i64,
    /// Line 51, the pay that the health services fund is on. Spec: `line51`.
    pub health_fund_pay: i64,
    /// Line 52, the part of it that has no contribution. Spec: `line52`.
    pub health_fund_exempt_pay: i64,
    /// The code of line 52: `"01"` for the full exemption for agriculture, forestry and fishing, `"02"` for half,
    /// `"06"` for a large investment project. Spec: `code52`.
    pub health_fund_exempt_code: Option<&'static str>,
    /// Line 53, the pay that has a contribution. Spec: `line53`.
    pub health_fund_subject_pay: i64,
    /// Line 54, the rate of the contribution, in hundredths of a percent. Spec: `line54`.
    pub health_fund_rate: i64,
    /// Line 55, the contribution to the health services fund. Spec: `line55`.
    pub health_fund: i64,
    /// Line 57, the balance of the contribution to the health services fund. Spec: `line57`.
    pub health_fund_balance: i64,
    /// Line 63, the contribution related to labour standards. Spec: `line63`.
    pub labour_standards: i64,
    /// Line 65, the balance of the contribution related to labour standards. Spec: `line65`.
    pub labour_standards_balance: i64,
    /// Line 71, total payroll for the workforce skills development fund. `None` for an employer with a certificate
    /// or a payroll of $2,000,000 or less, which owes nothing. Spec: `line71`.
    pub skills_fund_payroll: Option<i64>,
    /// Line 73, the training expenditures that the law requires: 1% of the payroll. Spec: `line73`.
    pub skills_fund_required: Option<i64>,
    /// Line 74, the eligible training expenditures that count this year. Spec: `line74`.
    pub skills_fund_training: Option<i64>,
    /// Line 75, the contribution to the workforce skills development fund. Spec: `line75`.
    pub skills_fund: i64,
    /// Training expenditures left for later years. An employer under the threshold can use this year's
    /// expenditures next year, but not older ones. `None` with a certificate. Spec: `trainingLeft`.
    pub training_left: Option<i64>,
    /// Line 80, the balance of the summary: lines 48, 57, 65 and 75. Spec: `line80`.
    pub balance: i64,
}
