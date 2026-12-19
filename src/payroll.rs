//! One pay: everything to withhold and to remit (`TaxLean/Payroll.lean`).
//!
//! Each field's comment has its symbol in CRA's T4127 or Revenu Québec's TP-1015.F, if the guides
//! have one. `docs/field-reference.md` has them all in one table. Money is in cents.

use crate::arith::round_div;
use crate::params::{Edition, Province};
use crate::rules::bonus::{self, Input as BonusInput};
use crate::rules::commission::{self, Input as CommissionInput};
use crate::rules::cumulative::{self, Input as CumulativeInput};
use crate::rules::deduction::{self, Input as Pay};
use crate::rules::employer::{self, Relief, Sector, EI_MULTIPLE, RELIEF_YEARS};
use crate::rules::extras::Extras;
use crate::rules::quebec;
use crate::rules::quebec_tax::{self, Accrued, Claims, Cumulative as QuebecTotals};
use std::fmt;

/// Where the employee reports for work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Quebec, which has its own income tax, pension plan and parental insurance.
    Quebec,
    /// Any other province or territory.
    Other(Province),
}

/// A bonus or a retroactive increase paid now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lump {
    /// The bonus or the retroactive increase. Spec: `B` or `RETRO`.
    pub amount: i64,
    /// Deductions taken from it, such as a pension contribution. Spec: `F3`.
    pub deductions: i64,
    /// For a retroactive increase, the pay periods that it is for. The published rules do not use the number. Spec: `RETRON`.
    pub retro_periods: Option<i64>,
}

/// Pay that varies: what T4127's Option 2 needs. The amounts are for the year so far, without this pay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Varies {
    /// Pay so far this year. Spec: `IYTD`.
    pub pay_ytd: i64,
    /// Pay periods in the year for the projection, if not `pay_periods`. Spec: `NTOTAL`.
    pub periods_total: Option<i64>,
    /// Pension contributions so far. Spec: `FYTD`.
    pub pension_contributions_ytd: i64,
    /// Support payments so far. Spec: `F2YTD`.
    pub support_payments_ytd: i64,
    /// Additional CPP on regular pay so far. Spec: `F5AYTD`.
    pub additional_cpp_ytd: i64,
    /// Union dues so far. Spec: `U1YTD`.
    pub union_dues_ytd: i64,
    /// Tax withheld so far. Spec: `M`.
    pub tax_ytd: i64,
    /// Tax withheld on lump sums so far. Spec: `M1`.
    pub lump_tax_ytd: i64,
    /// Pensionable earnings so far, if not `pay_ytd`. Spec: `PEYTD`.
    pub pensionable_ytd: Option<i64>,
    /// Insurable earnings so far, if not `pay_ytd`. Spec: `IEYTD`.
    pub insurable_ytd: Option<i64>,
    /// Earnings eligible for QPIP so far, if not the insurable earnings. Spec: `IPYTD`.
    pub qpip_eligible_ytd: Option<i64>,
}

/// Form TD1X: the year's estimates for an employee paid by commission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Commission {
    /// Total remuneration for the year. Spec: `I1`.
    pub annual_remuneration: i64,
    /// Expenses for the year. Spec: `E`.
    pub annual_expenses: i64,
    /// Days since the last commission payment. Spec: `N`.
    pub days_since_last: Option<i64>,
    /// Pension contributions for the year. Spec: `FA`.
    pub annual_pension_contributions: i64,
    /// The pensionable part of the year's remuneration, if not all of it. Spec: `PI1`.
    pub annual_pensionable: Option<i64>,
    /// The insurable part of the year's remuneration, if not all of it. Spec: `IE1`.
    pub annual_insurable: Option<i64>,
    /// The part of the year's remuneration eligible for QPIP, if not the insurable part. Spec: `IP1`.
    pub annual_qpip_eligible: Option<i64>,
    /// The whole of the year's pay. The published rules do not use it. Spec: `GROSS1`.
    pub annual_whole: Option<i64>,
}

/// What only Quebec's calculation uses. The symbols are those of TP-1015.F.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuebecOnly {
    /// Personal tax credits from form TP-1015.3-V, if not the basic amount. Spec: `QE`.
    pub claim: Option<i64>,
    /// Amounts withheld this period for labour-sponsored fund shares. Spec: `QQ`.
    pub fund_shares: i64,
    /// Additional Quebec tax the employee asked for. Spec: `QL`.
    pub additional_tax: i64,
    /// Annual deductions. Spec: `QJ`.
    pub annual_deductions: i64,
    /// Annual credits that Revenu Québec authorized. Spec: `QK1`.
    pub authorized_credits: i64,
    /// Deductions from this pay for Quebec tax, if not the request's `pension_contributions`. Spec: `QF`.
    pub pension_contributions: Option<i64>,
    /// The part of the pay that Quebec income tax is on, if not all of it. Spec: `QI`.
    pub taxable_pay: Option<i64>,
    /// Pay periods left in the year, with this one, for a lump sum. Spec: `PR`.
    pub periods_left: Option<i64>,
    /// Pay accrued before this period, for a lump sum. Spec: `G1`.
    pub accrued_pay: i64,
    /// Deductions accrued. Spec: `QF1`.
    pub accrued_deductions: i64,
    /// Deduction for workers accrued. Spec: `H1`.
    pub accrued_workers_deduction: i64,
    /// Additional QPP on regular pay accrued. Spec: `CSA1`.
    pub accrued_additional_qpp: i64,
    /// Pay so far for Quebec tax, for pay that varies, if not the federal figure. Spec: `QIYTD`.
    pub pay_ytd: Option<i64>,
    /// Deductions so far for Quebec tax, if not the federal figure. Spec: `QFYTD`.
    pub deductions_ytd: Option<i64>,
    /// Additional QPP on regular pay so far, if not the federal figure. Spec: `CSAYTD`.
    pub additional_qpp_ytd: Option<i64>,
    /// Quebec tax withheld so far, for pay that varies. Spec: `QM`.
    pub tax_ytd: i64,
    /// The commission in this pay. Spec: `COM`.
    pub commission: Option<i64>,
    /// The percentage of the commission that counts, in hundredths of a percent, from form TP-1015.R.13.1-V. Spec: `COMPCT`.
    pub commission_percent: i64,
}

impl Default for QuebecOnly {
    fn default() -> Self {
        QuebecOnly {
            claim: None,
            fund_shares: 0,
            additional_tax: 0,
            annual_deductions: 0,
            authorized_credits: 0,
            pension_contributions: None,
            taxable_pay: None,
            periods_left: None,
            accrued_pay: 0,
            accrued_deductions: 0,
            accrued_workers_deduction: 0,
            accrued_additional_qpp: 0,
            pay_ytd: None,
            deductions_ytd: None,
            additional_qpp_ytd: None,
            tax_ytd: 0,
            commission: None,
            commission_percent: 10000,
        }
    }
}

/// What the employer's share needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmployerOnly {
    /// The employer's EI multiple in parts per 10,000: 14000 unless the employer has a reduced rate. Spec: `ER`.
    pub ei_multiple: i64,
    /// The employer's QPIP premiums so far, if known. Spec: `QPIPRYTD`.
    pub qpip_ytd: Option<i64>,
    /// Total payroll for the year and the sector, for Quebec's health services fund. Spec: `HSFPAYROLL` or `HSFSECTOR`.
    pub health_fund: Option<(i64, Sector)>,
    /// The pay that the fund is on, if not all of it. Spec: `HSFPAY`.
    pub health_fund_pay: Option<i64>,
    /// The fund's exemption for agriculture, forestry and fishing. Spec: `HSFEXEMPT`.
    pub health_fund_relief: Relief,
    /// The workers' compensation rate, in thousandths of a percent. Spec: `WCBRATE`.
    pub workers_comp_rate: Option<i64>,
    /// The assessable part of this pay, if not all of it. Spec: `WCBPAY`.
    pub workers_comp_pay: Option<i64>,
    /// Assessable earnings so far this year. Spec: `WCBYTD`.
    pub workers_comp_ytd: i64,
    /// The maximum assessable earnings, if not the one on file. Spec: `WCBMAX`.
    pub workers_comp_maximum: Option<i64>,
}

impl Default for EmployerOnly {
    fn default() -> Self {
        EmployerOnly {
            ei_multiple: EI_MULTIPLE,
            qpip_ytd: None,
            health_fund: None,
            health_fund_pay: None,
            health_fund_relief: Relief::None,
            workers_comp_rate: None,
            workers_comp_pay: None,
            workers_comp_ytd: 0,
            workers_comp_maximum: None,
        }
    }
}

/// One pay. [`Request::salary`] and [`Request::commission`] start a [`crate::RequestBuilder`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    /// Where the employee reports for work. Spec: `province`.
    pub place: Place,
    /// Pay periods in the year. A commission needs it only for Quebec income tax. Spec: `P`.
    pub pay_periods: Option<i64>,
    /// The number of this pay period, from 1, for pay that varies. Spec: `n`.
    pub period_number: Option<i64>,
    /// The pay that income tax is on. Spec: `I` or `G`.
    pub pay: i64,
    /// The pensionable part, without any lump sum, if not `pay`. Spec: `PI`.
    pub pensionable_pay: Option<i64>,
    /// The insurable part, if not `pay`. Spec: `IE`.
    pub insurable_pay: Option<i64>,
    /// The part eligible for QPIP, if not the insurable part. Spec: `IP`.
    pub qpip_eligible_pay: Option<i64>,
    /// The whole pay, if more than the pensionable part. The published rules do not use it. Spec: `GROSS`.
    pub whole_pay: Option<i64>,
    /// The part that is paid in money, if not all. Spec: `CASH`.
    pub cash_pay: Option<i64>,
    /// The federal claim amount from Form TD1, if not the basic personal amount. Spec: `TC`.
    pub federal_claim: Option<i64>,
    /// The provincial claim amount from the provincial TD1, if not the basic amount. Spec: `TCP`.
    pub provincial_claim: Option<i64>,
    /// Work out the claim amounts that are not given by T4127's formulas, as for an employee with no TD1. Spec: `formulaClaims`.
    pub formula_claims: bool,
    /// Contributions to a registered pension plan, RRSP or similar plan, from this pay. Spec: `F`.
    pub pension_contributions: i64,
    /// Alimony or maintenance by court order. Spec: `F2`.
    pub support_payments: i64,
    /// Union dues. Spec: `U1`.
    pub union_dues: i64,
    /// Additional tax the employee asked for. Spec: `L`.
    pub additional_tax: i64,
    /// The less common deductions and credits.
    pub extras: Extras,
    /// Months in the year that CPP or QPP applies. Spec: `PM`.
    pub pensionable_months: i64,
    /// Pensionable earnings so far this year. Spec: `PIYTD`.
    pub pensionable_ytd: i64,
    /// CPP or QPP contributions so far. Spec: `D`.
    pub cpp_ytd: i64,
    /// Second contributions (CPP2 or QPP2) so far. Spec: `D2`.
    pub cpp2_ytd: i64,
    /// EI premiums so far. Spec: `D1`.
    pub ei_ytd: i64,
    /// Insurable earnings so far. Needed after a move. Spec: `IEYTD`.
    pub insurable_ytd: Option<i64>,
    /// QPIP premiums so far. Spec: `QPIPYTD`.
    pub qpip_ytd: i64,
    /// A move between Quebec and another province this year.
    pub moved: bool,
    /// Contributions this year to the other plan, QPP or CPP, before the move. Spec: `DT`.
    pub other_plan_cpp_ytd: i64,
    /// Second contributions this year to the other plan. Spec: `D2T`.
    pub other_plan_cpp2_ytd: i64,
    /// Exempt from CPP or QPP. Spec: `CPPX`.
    pub cpp_exempt: bool,
    /// Exempt from EI. Spec: `EIX`.
    pub ei_exempt: bool,
    /// Exempt from QPIP. Spec: `QPIPX`.
    pub qpip_exempt: bool,
    /// Pension income: no contributions. Spec: `PENSION`.
    pub pension_income: bool,
    /// A bonus or a retroactive increase.
    pub lump_sum: Option<Lump>,
    /// The most recent regular pay, for a lump sum with no regular pay. Spec: `LASTI`.
    pub last_regular_pay: Option<i64>,
    /// Earlier lump sums this year. Spec: `B1`.
    pub earlier_lump_sums: i64,
    /// Deductions from the earlier lump sums. Spec: `F4`.
    pub earlier_lump_deductions: i64,
    /// Additional CPP on the earlier lump sums. Spec: `F5BYTD`.
    pub earlier_lump_additional_cpp: i64,
    /// Pay that varies. Spec: `option2`.
    pub varies: Option<Varies>,
    /// A commission with Form TD1X.
    pub commission: Option<Commission>,
    /// What only Quebec's calculation uses.
    pub quebec: QuebecOnly,
    /// What the employer's share needs.
    pub employer: EmployerOnly,
    /// The pay that the payroll tax of the Northwest Territories or Nunavut is on, if not all of it.
    /// Elsewhere, what an employee earned in either one. Spec: `PTPAY`.
    pub territorial_pay: Option<i64>,
}

impl Request {
    /// A regular pay of `pay` cents, `pay_periods` times a year, with every default.
    pub fn new(place: Place, pay_periods: i64, pay: i64) -> Request {
        Request { pay_periods: Some(pay_periods), ..Request::without_periods(place, pay) }
    }

    /// A pay with no number of pay periods, as for a commission.
    pub fn without_periods(place: Place, pay: i64) -> Request {
        Request {
            place,
            pay_periods: None,
            period_number: None,
            pay,
            pensionable_pay: None,
            insurable_pay: None,
            qpip_eligible_pay: None,
            whole_pay: None,
            cash_pay: None,
            federal_claim: None,
            provincial_claim: None,
            formula_claims: false,
            pension_contributions: 0,
            support_payments: 0,
            union_dues: 0,
            additional_tax: 0,
            extras: Extras::default(),
            pensionable_months: 12,
            pensionable_ytd: 0,
            cpp_ytd: 0,
            cpp2_ytd: 0,
            ei_ytd: 0,
            insurable_ytd: None,
            qpip_ytd: 0,
            moved: false,
            other_plan_cpp_ytd: 0,
            other_plan_cpp2_ytd: 0,
            cpp_exempt: false,
            ei_exempt: false,
            qpip_exempt: false,
            pension_income: false,
            lump_sum: None,
            last_regular_pay: None,
            earlier_lump_sums: 0,
            earlier_lump_deductions: 0,
            earlier_lump_additional_cpp: 0,
            varies: None,
            commission: None,
            quebec: QuebecOnly::default(),
            employer: EmployerOnly::default(),
            territorial_pay: None,
        }
    }
}

/// Quebec's health services fund for one pay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fund {
    /// The rate in hundredths of a percent.
    pub rate: i64,
    /// The contribution.
    pub contribution: i64,
}

/// Workers' compensation for one pay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkersComp {
    /// The assessable earnings in this pay.
    pub assessable: i64,
    /// The premium.
    pub premium: i64,
}

/// Everything for one pay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PayResult {
    /// All income tax on the pay, without the additional tax that the employee asked for. `None` if Quebec
    /// income tax could not be worked out: a commission in Quebec with no `pay_periods` and `period_number`. Spec: `tax`.
    pub tax: Option<i64>,
    /// All income tax on the lump sum. Spec: `bonusTax`.
    pub lump_tax: Option<i64>,
    /// The federal part. Pay that varies has only the total outside Quebec. Spec: `fedTax`.
    pub federal_tax: Option<i64>,
    /// The provincial part. In Quebec it is Quebec income tax. Spec: `provTax`.
    pub provincial_tax: Option<i64>,
    /// The federal part of the tax on the lump sum. Spec: `fedBonus`.
    pub federal_lump_tax: Option<i64>,
    /// The provincial part of the tax on the lump sum. Spec: `provBonus`.
    pub provincial_lump_tax: Option<i64>,
    /// CPP, or QPP in Quebec. Spec: `C`.
    pub cpp: i64,
    /// The second contribution, CPP2 or QPP2. Spec: `C2`.
    pub cpp2: i64,
    /// EI. Spec: `EI`.
    pub ei: i64,
    /// QPIP. Zero outside Quebec. Spec: `QPIP`.
    pub qpip: i64,
    /// The employer's CPP or QPP. Spec: `employerC`.
    pub employer_cpp: i64,
    /// The employer's second contribution. Spec: `employerC2`.
    pub employer_cpp2: i64,
    /// The employer's EI. Spec: `employerEI`.
    pub employer_ei: i64,
    /// The employer's QPIP. Spec: `employerQPIP`.
    pub employer_qpip: i64,
    /// Quebec's health services fund, which the employer pays. Spec: `HSFRATE` or `HSF`.
    pub health_fund: Option<Fund>,
    /// Workers' compensation, which the employer pays. Spec: `WCBBASE` or `WCB`.
    pub workers_comp: Option<WorkersComp>,
    /// The payroll tax of the Northwest Territories or Nunavut, which the employee pays. Spec: `payrollTax`.
    pub territorial_tax: Option<i64>,
    /// What the employee takes home. Spec: `netPay`.
    pub net_pay: Option<i64>,
}

/// Why a request was refused. The variants are stable; the messages are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// An amount is negative. The name is the field, such as `union_dues` or `quebec.claim`.
    Negative(&'static str),
    /// `pensionable_months` is over 12.
    PensionableMonths,
    /// `employer.ei_multiple` is over 14000.
    EiMultiple,
    /// `quebec.commission_percent` is over 10000.
    CommissionPercent,
    /// `whole_pay` is less than the pensionable pay, or `annual_whole` less than `annual_pensionable`.
    WholePay,
    /// `earlier_lump_deductions` is more than `earlier_lump_sums`.
    EarlierLumpDeductions,
    /// `quebec.commission` is more than the pay, or is given where it has no use.
    QuebecCommission,
    /// `pay_periods` is missing, not from 1 to 366, or is given for a commission outside Quebec.
    PayPeriods,
    /// `period_number` is missing, not from 1 to `pay_periods`, or more than `periods_total`.
    PeriodNumber,
    /// `last_regular_pay` is given with regular pay or without a lump sum, or is missing for a lump sum alone.
    LastRegularPay,
    /// `employer.health_fund_relief` in a year that has no exemption.
    HealthFundRelief,
    /// No maximum on file for workers' compensation: give `employer.workers_comp_maximum`.
    WorkersCompMaximum,
    /// `qpip_eligible_pay`, `quebec.taxable_pay` or `qpip_exempt` outside Quebec.
    QuebecOnly,
    /// After a move `insurable_ytd` is needed, 0 if there is none.
    InsurableYtd,
    /// A commission cannot have a lump sum or pay that varies. Its `annual_remuneration` must be positive and
    /// `days_since_last` at most 366.
    Commission,
    /// `formula_claims` with a lump sum or pay that varies.
    FormulaClaims,
    /// A lump sum of zero with no pay, a retroactive increase that is not positive, or one with pay that varies.
    LumpSum,
    /// The lump sum's `deductions` are more than the lump sum, or more than what is left of it after CPP, EI and tax.
    LumpDeductions,
    /// `quebec.periods_left` is not from 1 to `pay_periods`.
    PeriodsLeft,
    // -- review: variants --
    /// No edition on file for the calendar year of a slip or a summary.
    NoEdition,
    /// Pensionable earnings with `pensionable_months` of 0, or with `pensionable_pays` of 0.
    PensionableEarnings,
    /// `pay_periods` and `pensionable_pays` of a review are given together, and are needed for pensionable earnings
    /// with fewer than 12 `pensionable_months`.
    PensionablePays,
    /// The field is for CPP, which the review of a slip for Quebec does not have. The name is the field.
    NotInQuebec(&'static str),
    // -- review: end --
    // -- slips: variants --
    /// A year with no pays.
    NoPays,
    /// The number is not a code under "Other information" of the T4 slip.
    UnknownCode(u32),
    /// The amount of this "Other information" code is more than what it is part of or over its maximum, or the
    /// code is not for this year or province.
    Code(u32),
    /// This "Other information" code is for a worker who is not an employee, and not for the year's `employment_code`.
    CodeNotForWork(u32),
    /// A worker who is not an employee has `employment_income`: box 14 is blank, and the income is in `other_information`.
    WorkIncome,
    /// CPP or pensionable pay for a self-employed driver, barber, hairdresser or fisher.
    WorkCpp,
    /// `days_worked` is not from 0 to 7, has `insurable_pay` with it, or is not for a driver, barber or hairdresser.
    DaysWorked,
    /// A `catch` for a worker who is not a fisher, or its `share` is over 10000.
    Catch,
    /// A pay outside Canada without the `employment_code` for work abroad, a pay in Canada with it, or pays in more than one country.
    Abroad,
    /// The field is for a pay in Quebec only. The name is the field.
    QuebecOnlyField(&'static str),
    /// The name is not one of the RL-1 slip's boxes, kinds of box O or codes. The name is the field of the pay.
    UnknownName(&'static str),
    /// `dental_benefits_code` is not from 1 to 5.
    Dental,
    /// The offsets of the defined benefit plans add up to more than $600.
    PlanOffsets,
    /// `compensation` without `plans`.
    Compensation,
    /// An amount of the RL-1 slip is more than what it is part of. The name is the box or code: `R`, `A`, `A-1`,
    /// `D` or `211`.
    Rl1Amount(&'static str),
    /// For a worker who is not an employee, the RL-1 slip has only fees (RD) and commissions (RM) in box O. It
    /// needs them if Quebec income tax was withheld, and a placement agency's worker has no rule.
    Rl1Work,
    // -- slips: end --
    // -- summary: variants --
    /// `pension_adjustment` is not in whole dollars.
    PensionAdjustment,
    /// The RL-1 summary is for 2024 to 2026 only.
    Rl1SummaryYear,
    /// `labour_standards_type` is not from 1 to 4, or the year is not 2024.
    LabourStandardsType,
    /// `labour_standards_pay` is missing. It is zero for an employer that owes no contribution.
    LabourStandardsPay,
    /// `investment_project_pay` is more than the pay that the health services fund is on, or is with `health_fund_relief`.
    InvestmentProject,
    // -- summary: end --
    // -- payroll_tax: variants --
    /// No payroll tax amounts on file for the `year`.
    PayrollTaxYear,
    /// The province has no yearly payroll tax on employers.
    NoPayrollTax,
    /// `days_in_province` is not from 1 to the days in the year.
    PayrollTaxDays,
    /// `group.payroll` is less than `payroll`.
    GroupPayroll,
    /// `group.exemption_share` is more than the exemption.
    ExemptionShare,
    /// A charity with a `group`: a charity is not counted with associated employers.
    CharityInGroup,
    /// `group_days` without a `group`, not from 1 to the days in the year, or less than `days_in_province`.
    GroupDays,
    /// `exemption_eligible` is false outside Ontario.
    IneligibleOutsideOntario,
    /// `charity` for a payroll tax outside Ontario and British Columbia.
    PayrollTaxCharity,
    /// A `group` in Manitoba, which counts associated employers as one: give their payroll together.
    ManitobaGroup,
    /// `days_in_province` or `group_days` in Newfoundland and Labrador, where the Act does not divide the exemption by days.
    NewfoundlandDays,
    /// `days` of a territorial year: `employed` is under 1, or `worked` is not from 0 to `employed`.
    TerritoryDays,
    /// `outside` of a territorial year is true, and `days` is not given.
    OutsideNeedsDays,
    // -- payroll_tax: end --
    // -- clergy: variants --
    /// `months` of a clergy residence is over 12.
    ResidenceMonths,
    /// `provided_benefit` is more than `income`, which it is part of.
    ProvidedBenefit,
    // -- clergy: end --
    // -- pension: variants --
    /// No pension limit on file for the `year` of a past service event.
    PensionLimitYear,
    /// A past service event with no past years.
    NoPastYears,
    /// A past year before 1995, or after the year of the event.
    PastYear,
    /// A past year is given twice.
    PastYearTwice,
    /// An amount that belongs to another method. The name is the field, such as `benefits_paid`.
    NotForMethod(&'static str),
    /// An amount that is only for CRA's certification, without `unused_room`. The name is the field.
    NeedsUnusedRoom(&'static str),
    /// An individual pension plan without an amount that it needs. The name is the field, such as `age`.
    IndividualPlanNeeds(&'static str),
    /// `age` for an individual pension plan is under 19.
    IndividualPlanAge,
    // -- pension: end --
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Negative(k) => write!(f, "{k} must not be negative"),
            Error::PensionableMonths => f.write_str("pensionable_months must be from 0 to 12"),
            Error::EiMultiple => f.write_str("employer.ei_multiple must be at most 14000"),
            Error::CommissionPercent => f.write_str("quebec.commission_percent must be at most 10000"),
            Error::WholePay => f.write_str("the whole pay must not be less than the pensionable pay"),
            Error::EarlierLumpDeductions => f.write_str("earlier_lump_deductions must not be more than earlier_lump_sums"),
            Error::QuebecCommission => {
                f.write_str("quebec.commission must not be more than the pay, and needs pay that varies or a commission in Quebec")
            }
            Error::PayPeriods => f.write_str("pay_periods must be from 1 to 366; with a commission it is for Quebec only, with period_number"),
            Error::PeriodNumber => f.write_str("period_number must be from 1 to pay_periods"),
            Error::LastRegularPay => f.write_str("last_regular_pay is needed for a lump sum with no pay, and only then"),
            Error::HealthFundRelief => f.write_str("the health services fund exemption is for 2026 and 2027 only"),
            Error::WorkersCompMaximum => f.write_str("no maximum on file for workers' compensation there in that year"),
            Error::QuebecOnly => f.write_str("qpip_eligible_pay, quebec.taxable_pay and qpip_exempt are for Quebec only"),
            Error::InsurableYtd => f.write_str("after a move between Quebec and another province insurable_ytd is needed, 0 if there is none"),
            Error::Commission => {
                f.write_str("a commission needs annual_remuneration above zero, days_since_last of at most 366, and no lump sum or pay that varies")
            }
            Error::FormulaClaims => f.write_str("formula_claims does not cover a lump sum or pay that varies"),
            Error::LumpSum => f.write_str("the lump sum must be positive"),
            Error::LumpDeductions => f.write_str("the lump sum's deductions must not be more than the lump sum less the CPP, EI and tax on it"),
            Error::PeriodsLeft => f.write_str("quebec.periods_left must be from 1 to pay_periods"),
            // -- review: messages --
            Error::NoEdition => f.write_str("no edition on file for that year"),
            Error::PensionableEarnings => f.write_str("with no pensionable months or no pensionable pays, pensionable earnings must be 0"),
            Error::PensionablePays => {
                f.write_str("pay_periods and pensionable_pays are given together; with fewer than 12 pensionable months, give them")
            }
            Error::NotInQuebec(k) => write!(f, "{k} is for CPP, which Quebec does not have"),
            // -- review: end --
            // -- slips: messages --
            Error::NoPays => f.write_str("pays must not be empty"),
            Error::UnknownCode(c) => write!(f, "{c} is not a code under \"Other information\""),
            Error::Code(c) => match c {
                33 => f.write_str("code 33 is part of code 32"),
                38 => f.write_str("codes 39 and 41 are part of code 38"),
                74 => f.write_str("codes 74 and 75 are part of box 20, so pension_contributions must include them"),
                87 => f.write_str("code 87 is at most $1,000"),
                90 => f.write_str("codes 91 and 92 are part of code 90, which is part of box 14; they are for 2024 and 2025 only"),
                96 => f.write_str(
                    "code 96 is part of box 14 or code 71; it is for 2026 to 2030 only, and not for British Columbia, Newfoundland and \
                     Labrador or the Northwest Territories",
                ),
                _ => write!(f, "code {c} is part of box 14, so employment_income must include it"),
            },
            Error::CodeNotForWork(c) => write!(f, "code {c} is for self-employed workers, and not for this work"),
            Error::WorkIncome => {
                f.write_str("for a worker who is not an employee, box 14 is blank: give the income in other_information, and employment_income as 0")
            }
            Error::WorkCpp => f.write_str("CPP is not withheld for a self-employed driver, barber, hairdresser or fisher"),
            Error::DaysWorked => f.write_str("days_worked must be from 0 to 7, without insurable_pay, and is for a driver, barber or hairdresser"),
            Error::Catch => f.write_str("a catch is for a fisher, and its share is at most 10000"),
            Error::Abroad => {
                f.write_str("with work abroad, every pay is in the United States or every pay is in another country; without it, none is")
            }
            Error::QuebecOnlyField(k) => write!(f, "{k} is for Quebec only"),
            Error::UnknownName(k) => write!(f, "unknown name in {k}"),
            Error::Dental => f.write_str("dental_benefits_code must be from 1 to 5"),
            Error::PlanOffsets => f.write_str("the offsets of the plans add up to more than $600"),
            Error::Compensation => f.write_str("compensation is for plans"),
            Error::Rl1Amount(k) => f.write_str(match *k {
                "R" => "box R is code R-1 with any retiring allowance (RJ) and wage loss benefits (RN) on a reserve",
                "A" => "boxes J, K, L, M, P, S, T, V and W are part of box A, so quebec_income must include them",
                "A-1" => "codes A-1 and A-2 are part of box A",
                "D" => "codes D-1 to D-3 are part of box D, so pension_contributions must include them",
                _ => "code 211 is for a slip with only benefits in box A, and is the same amount",
            }),
            Error::Rl1Work => f.write_str(
                "for a worker who is not an employee, box O has only RD and RM, and has the income if Quebec tax was withheld; the RL-1 guide \
                 doesn't say how to report a placement agency's worker",
            ),
            // -- slips: end --
            // -- summary: messages --
            Error::PensionAdjustment => f.write_str("pension_adjustment is in whole dollars"),
            Error::Rl1SummaryYear => f.write_str("the RL-1 summary is for 2024 to 2026 only"),
            Error::LabourStandardsType => f.write_str("labour_standards_type must be from 1 to 4, and is for 2024 only"),
            Error::LabourStandardsPay => f.write_str("labour_standards_pay is needed, 0 for an employer that owes none"),
            Error::InvestmentProject => f.write_str(
                "investment_project_pay is part of the pay for the health services fund; with health_fund_relief too, the guide says to \
                 contact Revenu Québec",
            ),
            // -- summary: end --
            // -- payroll_tax: messages --
            Error::PayrollTaxYear => f.write_str("no payroll tax amounts on file for that year"),
            Error::NoPayrollTax => f.write_str("no payroll tax on employers in that province"),
            Error::PayrollTaxDays => f.write_str("days_in_province must be from 1 to the days in the year"),
            Error::GroupPayroll => f.write_str("group.payroll must not be less than payroll"),
            Error::ExemptionShare => f.write_str("group.exemption_share must not be more than the exemption"),
            Error::CharityInGroup => f.write_str("a charity is not counted with associated employers"),
            Error::GroupDays => f.write_str("group_days is for associated employers, from days_in_province to the days in the year"),
            Error::IneligibleOutsideOntario => f.write_str("exemption_eligible is for Ontario only"),
            Error::PayrollTaxCharity => f.write_str("charity is for Ontario and British Columbia only"),
            Error::ManitobaGroup => f.write_str("Manitoba counts associated employers as one: give their payroll together"),
            Error::NewfoundlandDays => f.write_str("the Act does not divide Newfoundland and Labrador's exemption by days"),
            Error::TerritoryDays => f.write_str("employed must be at least 1, and worked from 0 to employed"),
            Error::OutsideNeedsDays => f.write_str("outside needs days"),
            // -- payroll_tax: end --
            // -- clergy: messages --
            Error::ResidenceMonths => f.write_str("months must be from 0 to 12"),
            Error::ProvidedBenefit => f.write_str("provided_benefit is part of income, and must not be more"),
            // -- clergy: end --
            // -- pension: messages --
            Error::PensionLimitYear => f.write_str("no pension limit on file for that year"),
            Error::NoPastYears => f.write_str("years must not be empty"),
            Error::PastYear => f.write_str("a past year must be from 1995 to the year of the event"),
            Error::PastYearTwice => f.write_str("a past year is given twice"),
            Error::NotForMethod(k) => write!(f, "{k} is not for that method"),
            Error::NeedsUnusedRoom(k) => write!(f, "{k} needs unused_room"),
            Error::IndividualPlanNeeds(k) => write!(f, "an individual pension plan needs {k}"),
            Error::IndividualPlanAge => f.write_str("age must be 19 or more"),
            // -- pension: end --
        }
    }
}

impl std::error::Error for Error {}

/// Tax on the pay and on the lump sum.
#[derive(Debug, Clone, Copy, Default)]
struct Tax {
    pay: i64,
    lump: i64,
}

impl Request {
    fn qc(&self) -> bool {
        self.place == Place::Quebec
    }

    /// The province for the rules. Those for Quebec ignore it.
    fn province(&self) -> Province {
        match self.place {
            Place::Quebec => Province::ON,
            Place::Other(p) => p,
        }
    }

    /// The edition without the plans that the employee is exempt from.
    fn edition(&self, e: &Edition) -> Edition {
        let mut e = *e;
        if self.cpp_exempt {
            e = e.no_cpp();
        }
        if self.ei_exempt {
            e = e.no_ei();
        }
        if self.qpip_exempt {
            e = e.no_qpip();
        }
        if self.pension_income {
            e = e.pension();
        }
        e
    }

    /// The edition with the employee's own pension plan and EI rate.
    fn plan(&self, e: &Edition) -> Edition {
        if self.qc() {
            self.edition(e).for_quebec()
        } else {
            self.edition(e)
        }
    }

    /// Year-to-date amounts of a plan that the employee is exempt from do not count.
    fn drop_exempt(&self) -> Request {
        let mut r = *self;
        if r.cpp_exempt || r.pension_income {
            r.cpp_ytd = 0;
            r.cpp2_ytd = 0;
            r.other_plan_cpp_ytd = 0;
            r.other_plan_cpp2_ytd = 0;
            r.pensionable_ytd = 0;
        }
        if r.ei_exempt || r.pension_income {
            r.ei_ytd = 0;
            r.insurable_ytd = Some(0);
        }
        if r.qpip_exempt || r.pension_income {
            r.qpip_ytd = 0;
            r.employer.qpip_ytd = None;
        }
        r
    }

    fn pensionable(&self) -> i64 {
        self.pensionable_pay.unwrap_or(self.pay)
    }

    fn insurable(&self) -> i64 {
        self.insurable_pay.unwrap_or(self.pay)
    }

    fn eligible(&self) -> i64 {
        self.qpip_eligible_pay.unwrap_or(self.insurable())
    }

    fn quebec_pay(&self) -> i64 {
        self.quebec.taxable_pay.unwrap_or(self.pay)
    }

    fn b(&self) -> i64 {
        self.lump_sum.map_or(0, |l| l.amount)
    }

    fn f3(&self) -> i64 {
        self.lump_sum.map_or(0, |l| l.deductions)
    }

    fn has_payroll_tax(&self) -> bool {
        matches!(self.place, Place::Other(Province::NT) | Place::Other(Province::NU))
    }

    /// As a salaried pay.
    fn as_salary(&self, e: &Edition) -> Pay {
        let mut x = Pay::new(
            self.province(),
            self.pay_periods.unwrap_or(1),
            self.pay,
            self.federal_claim.unwrap_or(e.fed.bpa_max),
            self.provincial_claim.unwrap_or(e.prov(self.province()).basic_amount),
        );
        x.f = self.pension_contributions;
        x.u1 = self.union_dues;
        x.f2 = self.support_payments;
        x.l = self.additional_tax;
        x.extras = self.extras;
        x.piytd = self.pensionable_ytd;
        x.d = self.cpp_ytd;
        x.d2 = self.cpp2_ytd;
        x.dt = self.other_plan_cpp_ytd;
        x.d2t = self.other_plan_cpp2_ytd;
        x.d1 = self.ei_ytd;
        x.ieytd = self.insurable_ytd.unwrap_or(0);
        x.pm = self.pensionable_months;
        x.moved = self.moved;
        x.qpipytd = self.qpip_ytd;
        x.no_exemption = self.pensionable() == 0 && 0 < self.b();
        x.adj_pi = self.pensionable() - self.pay;
        x.adj_ie = self.insurable() - self.pay;
        x.adj_ip = self.eligible() - self.pay;
        x.adj_gross = self.pensionable() - self.pay;
        if self.formula_claims {
            let f = deduction::with_formula_claims(&self.plan(e), &x);
            x.tc = self.federal_claim.unwrap_or(f.tc);
            x.tcp = self.provincial_claim.unwrap_or(f.tcp);
        }
        x
    }

    /// As a pay with a lump sum, which is zero if there is none.
    fn bonus(&self, e: &Edition) -> BonusInput {
        BonusInput {
            pay: self.as_salary(e),
            b: self.b(),
            f3: self.f3(),
            b1: self.earlier_lump_sums,
            f4: self.earlier_lump_deductions,
            f5bytd: self.earlier_lump_additional_cpp,
            last: self.last_regular_pay.unwrap_or(0),
        }
    }

    /// Whether there is a lump sum and no regular pay, of any kind, with it.
    fn lump_alone(&self) -> bool {
        self.lump_sum.is_some() && self.varies.is_none() && self.pay == 0 && self.pensionable() == 0 && self.insurable() == 0
    }

    /// The year's maximum for workers' compensation.
    fn wcb_maximum(&self, e: &Edition) -> Option<i64> {
        self.employer.workers_comp_maximum.or_else(|| {
            employer::wcb_maximum(
                e.effective.0,
                match self.place {
                    Place::Quebec => None,
                    Place::Other(p) => Some(p),
                },
            )
        })
    }

    /// As pay that varies.
    fn cumulative(&self, e: &Edition, v: &Varies) -> CumulativeInput {
        CumulativeInput {
            now: self.bonus(e),
            n: self.period_number.unwrap_or(1),
            total: v.periods_total.unwrap_or(self.pay_periods.unwrap_or(1)),
            iytd: v.pay_ytd,
            fytd: v.pension_contributions_ytd,
            f2ytd: v.support_payments_ytd,
            f5aytd: v.additional_cpp_ytd,
            u1ytd: v.union_dues_ytd,
            m: v.tax_ytd,
            m1: v.lump_tax_ytd,
            adj_piytd: v.pensionable_ytd.unwrap_or(v.pay_ytd) - v.pay_ytd,
            adj_ieytd: v.insurable_ytd.unwrap_or(v.pay_ytd) - v.pay_ytd,
            adj_ipytd: v.qpip_eligible_ytd.unwrap_or(v.insurable_ytd.unwrap_or(v.pay_ytd)) - v.pay_ytd,
        }
    }

    /// As a commission. TP-1015.F has the exemption over `P`; T4127 has the days since the last payment.
    fn as_commission(&self, e: &Edition, c: &Commission) -> CommissionInput {
        let ie1 = c.annual_insurable.unwrap_or(c.annual_remuneration);
        let x = CommissionInput {
            province: self.province(),
            i1: c.annual_remuneration,
            e: c.annual_expenses,
            g: self.pay,
            n: c.days_since_last,
            p: if self.qc() { self.pay_periods } else { None },
            fa: c.annual_pension_contributions,
            tc: self.federal_claim.unwrap_or(e.fed.bpa_max),
            tcp: self.provincial_claim.unwrap_or(e.prov(self.province()).basic_amount),
            piytd: self.pensionable_ytd,
            d: self.cpp_ytd,
            d2: self.cpp2_ytd,
            dt: self.other_plan_cpp_ytd,
            d2t: self.other_plan_cpp2_ytd,
            d1: self.ei_ytd,
            moved: self.moved,
            ieytd: self.insurable_ytd.unwrap_or(0),
            pm: self.pensionable_months,
            f2: self.support_payments,
            u1: self.union_dues,
            extras: self.extras,
            adj_pi: self.pensionable() - self.pay,
            adj_ie: self.insurable() - self.pay,
            adj_gross: self.pensionable() - self.pay,
            adj_pi1: c.annual_pensionable.unwrap_or(c.annual_remuneration) - c.annual_remuneration,
            adj_ie1: ie1 - c.annual_remuneration,
            adj_ip1: c.annual_qpip_eligible.unwrap_or(ie1) - c.annual_remuneration,
        };
        if self.formula_claims {
            let f = commission::with_formula_claims(&self.plan(e), &x);
            CommissionInput { tc: self.federal_claim.unwrap_or(f.tc), tcp: self.provincial_claim.unwrap_or(f.tcp), ..x }
        } else {
            x
        }
    }

    fn c(&self, e: &Edition) -> i64 {
        match &self.commission {
            Some(c) => commission::c(&self.plan(e), &self.as_commission(e, c)),
            None => bonus::c(&self.plan(e), &self.bonus(e)),
        }
    }

    fn c2(&self, e: &Edition) -> i64 {
        match &self.commission {
            Some(c) => commission::c2(&self.plan(e), &self.as_commission(e, c)),
            None => bonus::c2(&self.plan(e), &self.bonus(e)),
        }
    }

    fn ei(&self, e: &Edition) -> i64 {
        match &self.commission {
            Some(c) => commission::ei(&self.plan(e), &self.as_commission(e, c)),
            None => bonus::ei(&self.plan(e), &self.bonus(e)),
        }
    }

    fn qpip(&self, e: &Edition) -> i64 {
        if self.qc() {
            quebec_tax::qpip(&self.edition(e), self.eligible() + self.b(), self.qpip_ytd)
        } else {
            0
        }
    }

    fn claims(&self, e: &Edition) -> Claims {
        Claims {
            e: self.quebec.claim.unwrap_or(e.quebec.basic_amount),
            q: self.quebec.fund_shares,
            l: self.quebec.additional_tax,
            j: self.quebec.annual_deductions,
            k1: self.quebec.authorized_credits,
        }
    }

    /// The pay as Quebec's calculation sees it: `I` is what Quebec tax is on.
    fn for_quebec_tax(&self, e: &Edition) -> BonusInput {
        let mut y = self.bonus(e);
        y.pay.f = self.quebec.pension_contributions.unwrap_or(self.pension_contributions);
        y.pay.i = self.quebec_pay();
        y.pay.adj_pi = self.pensionable() - self.quebec_pay();
        y.pay.adj_gross = self.pensionable() - self.quebec_pay();
        y
    }

    /// The commission in this pay: all of it for Form TD1X, unless it is given.
    fn commission_part(&self) -> i64 {
        self.quebec.commission.unwrap_or(if self.commission.is_some() { self.pay } else { 0 })
    }

    /// What this pay adds to `G` in section 2.2.
    fn variable_pay(&self) -> i64 {
        self.quebec_pay() - self.commission_part() + quebec_tax::commission_pay(self.commission_part(), self.quebec.commission_percent)
    }

    /// The year's totals for section 2.2, with this pay.
    fn totals(&self, e: &Edition, p: i64, n: i64) -> QuebecTotals {
        let q = self.edition(e);
        let y = self.for_quebec_tax(e);
        QuebecTotals {
            p,
            n,
            g: self.quebec.pay_ytd.unwrap_or(self.varies.map_or(0, |v| v.pay_ytd)) + self.variable_pay(),
            f: self.quebec.deductions_ytd.unwrap_or(self.varies.map_or(0, |v| v.pension_contributions_ytd))
                + self.quebec.pension_contributions.unwrap_or(self.pension_contributions)
                + self.earlier_lump_deductions
                + self.f3(),
            csa: self.quebec.additional_qpp_ytd.unwrap_or(self.varies.map_or(0, |v| v.additional_cpp_ytd)) + quebec_tax::csa(&q, &y),
            b: self.earlier_lump_sums + self.b(),
            csb: self.earlier_lump_additional_cpp + quebec_tax::csb(&q, &y),
            m: self.quebec.tax_ytd,
        }
    }
}

/// Quebec tax by section 2.2. With a lump sum, method 1 gives one amount for the two together,
/// unless the year's total is under the basic amount: then the lump sum has 7%.
fn quebec_varies(e: &Edition, r: &Request, p: i64, n: i64) -> Tax {
    let q = r.edition(e);
    let u = r.totals(e, p, n);
    let y = r.for_quebec_tax(e);
    if 0 < r.b() && round_div(p * u.g, n) + u.b <= q.quebec.basic_amount {
        let mut w = u.without(r.b(), quebec_tax::csb(&q, &y));
        w.f = u.f - r.f3();
        Tax { pay: quebec_tax::tax_varies(&q, &r.claims(e), &w), lump: quebec_tax::flat(&y) }
    } else {
        Tax { pay: quebec_tax::tax_varies(&q, &r.claims(e), &u), lump: 0 }
    }
}

/// Quebec tax by section 2.1.
fn quebec_fixed(e: &Edition, r: &Request) -> Tax {
    let q = r.edition(e);
    let y = r.for_quebec_tax(e);
    let g = Accrued {
        pr: r.quebec.periods_left.unwrap_or(y.pay.p),
        g1: r.quebec.accrued_pay,
        f1: r.quebec.accrued_deductions,
        h1: r.quebec.accrued_workers_deduction,
        csa1: r.quebec.accrued_additional_qpp,
    };
    Tax {
        pay: quebec_tax::tax_on_pay(&q, &r.claims(e), &y),
        lump: if r.lump_sum.is_some() { quebec_tax::tax_on_lump(&q, &r.claims(e), &y, &g) } else { 0 },
    }
}

/// Quebec income tax. `None` for a commission with no `P` and `n`.
fn quebec_income_tax(e: &Edition, r: &Request) -> Option<Tax> {
    if r.commission.is_some() || r.varies.is_some() {
        match (r.pay_periods, r.period_number) {
            (Some(p), Some(n)) => Some(quebec_varies(e, r, p, n)),
            _ => None,
        }
    } else {
        Some(quebec_fixed(e, r))
    }
}

/// Federal tax, the tax of a province other than Quebec, and whether there are two parts.
fn taxes(e: &Edition, r: &Request) -> (Tax, Tax, bool) {
    let q = r.edition(e);
    let none = Tax::default();
    if let Some(c) = &r.commission {
        let x = r.as_commission(e, c);
        return if r.qc() {
            (Tax { pay: quebec::commission_fed(&q, &x), lump: 0 }, none, true)
        } else {
            (Tax { pay: commission::fed_tax(&q, &x), lump: 0 }, Tax { pay: commission::prov_tax(&q, &x), lump: 0 }, true)
        };
    }
    if let Some(v) = &r.varies {
        let z = r.cumulative(e, v);
        let fed = if r.qc() {
            Tax { pay: cumulative::quebec_tax(&q, &z), lump: cumulative::quebec_bonus_tax(&q, &z) }
        } else {
            Tax { pay: cumulative::tax(&q, &z), lump: cumulative::bonus_tax(&q, &z) }
        };
        return (fed, none, r.qc());
    }
    match r.lump_sum {
        None => {
            let x = r.as_salary(e);
            if r.qc() {
                (Tax { pay: round_div(quebec::salary_t1(&q, &x), x.p), lump: 0 }, none, true)
            } else {
                (Tax { pay: deduction::fed_tax(&q, &x), lump: 0 }, Tax { pay: deduction::prov_tax(&q, &x), lump: 0 }, true)
            }
        }
        Some(_) => {
            let y = r.bonus(e);
            if r.qc() {
                let (fed, fed_b) = quebec::bonus(&q, &y);
                (Tax { pay: fed, lump: fed_b }, none, true)
            } else {
                let d = bonus::deductions(&q, &y);
                (Tax { pay: d.fed, lump: d.fed_b }, Tax { pay: d.prov, lump: d.prov_b }, true)
            }
        }
    }
}

/// The whole calculation, for a request that `check` accepts.
fn compute(e: &Edition, r: &Request) -> PayResult {
    let q = r.edition(e);
    let (fed, other, split) = taxes(e, r);
    let prov = if r.qc() { quebec_income_tax(e, r) } else { Some(other) };
    let lump = r.lump_sum.is_some();
    let ein = &r.employer;
    let (c, c2, ei, qpip) = (r.c(e), r.c2(e), r.ei(e), r.qpip(e));
    let due = r.eligible() + r.b();
    let all = r.pay.max(r.pensionable()).max(r.insurable()).max(r.quebec_pay()) + r.b();
    let subject = if r.pension_income { 0 } else { all };
    let fund = if r.qc() {
        ein.health_fund.map(|(total, sector)| Fund {
            rate: employer::hsf_rate(&q, sector, total),
            contribution: employer::hsf_after(ein.health_fund_relief, &q, sector, total, ein.health_fund_pay.unwrap_or(subject)),
        })
    } else {
        None
    };
    let wcb = ein.workers_comp_rate.and_then(|rate| {
        r.wcb_maximum(e).map(|top| {
            let a = employer::wcb_assessable(top, ein.workers_comp_pay.unwrap_or(subject), ein.workers_comp_ytd);
            WorkersComp { assessable: a, premium: employer::wcb_premium(rate, a) }
        })
    });
    let payroll_tax = match r.territorial_pay {
        Some(pay) => Some(employer::territorial_tax(pay)),
        None if r.has_payroll_tax() => Some(employer::territorial_tax(subject)),
        None => None,
    };
    // On Form TD1X these deductions are for the year, not from this payment.
    let taken = if r.commission.is_some() { 0 } else { r.pension_contributions + r.support_payments + r.union_dues + r.f3() };
    PayResult {
        tax: prov.map(|p| fed.pay + p.pay),
        lump_tax: if lump { prov.map(|p| fed.lump + p.lump) } else { None },
        federal_tax: if split { Some(fed.pay) } else { None },
        provincial_tax: if split { prov.map(|p| p.pay) } else { None },
        federal_lump_tax: if split && lump { Some(fed.lump) } else { None },
        provincial_lump_tax: if split && lump { prov.map(|p| p.lump) } else { None },
        cpp: c,
        cpp2: c2,
        ei,
        qpip,
        employer_cpp: c,
        employer_cpp2: c2,
        employer_ei: employer::ei(ein.ei_multiple, ei),
        employer_qpip: if r.qc() { employer::qpip(&q, due, ein.qpip_ytd.unwrap_or(employer::qpip_ytd(&q, r.qpip_ytd))) } else { 0 },
        health_fund: fund,
        workers_comp: wcb,
        territorial_tax: payroll_tax,
        net_pay: prov.map(|p| {
            r.cash_pay.unwrap_or(r.pay) + r.b()
                - taken
                - r.additional_tax
                - (fed.pay + p.pay)
                - (fed.lump + p.lump)
                - c
                - c2
                - ei
                - qpip
                - payroll_tax.unwrap_or(0)
        }),
    }
}

/// Every amount in the request, by field.
fn amounts(r: &Request) -> Vec<(&'static str, i64)> {
    let (x, q, m) = (&r.extras, &r.quebec, &r.employer);
    let mut a = vec![
        ("pay", r.pay),
        ("pension_contributions", r.pension_contributions),
        ("support_payments", r.support_payments),
        ("union_dues", r.union_dues),
        ("additional_tax", r.additional_tax),
        ("pensionable_months", r.pensionable_months),
        ("pensionable_ytd", r.pensionable_ytd),
        ("cpp_ytd", r.cpp_ytd),
        ("cpp2_ytd", r.cpp2_ytd),
        ("ei_ytd", r.ei_ytd),
        ("other_plan_cpp_ytd", r.other_plan_cpp_ytd),
        ("other_plan_cpp2_ytd", r.other_plan_cpp2_ytd),
        ("qpip_ytd", r.qpip_ytd),
        ("earlier_lump_sums", r.earlier_lump_sums),
        ("earlier_lump_deductions", r.earlier_lump_deductions),
        ("earlier_lump_additional_cpp", r.earlier_lump_additional_cpp),
        ("extras.northern_residents_deduction", x.northern_residents_deduction),
        ("extras.other_deductions", x.other_deductions),
        ("extras.federal_credits", x.federal_credits),
        ("extras.provincial_credits", x.provincial_credits),
        ("extras.federal_fund_shares", x.federal_fund_shares),
        ("extras.provincial_fund_shares", x.provincial_fund_shares),
        ("extras.dependants", x.dependants),
        ("quebec.fund_shares", q.fund_shares),
        ("quebec.additional_tax", q.additional_tax),
        ("quebec.annual_deductions", q.annual_deductions),
        ("quebec.authorized_credits", q.authorized_credits),
        ("quebec.accrued_pay", q.accrued_pay),
        ("quebec.accrued_deductions", q.accrued_deductions),
        ("quebec.accrued_workers_deduction", q.accrued_workers_deduction),
        ("quebec.accrued_additional_qpp", q.accrued_additional_qpp),
        ("quebec.tax_ytd", q.tax_ytd),
        ("quebec.commission_percent", q.commission_percent),
        ("employer.ei_multiple", m.ei_multiple),
        ("employer.workers_comp_ytd", m.workers_comp_ytd),
    ];
    let mut o = |k: &'static str, v: Option<i64>| a.extend(v.map(|v| (k, v)));
    o("pay_periods", r.pay_periods);
    o("period_number", r.period_number);
    o("pensionable_pay", r.pensionable_pay);
    o("insurable_pay", r.insurable_pay);
    o("qpip_eligible_pay", r.qpip_eligible_pay);
    o("whole_pay", r.whole_pay);
    o("cash_pay", r.cash_pay);
    o("federal_claim", r.federal_claim);
    o("provincial_claim", r.provincial_claim);
    o("insurable_ytd", r.insurable_ytd);
    o("quebec.claim", q.claim);
    o("quebec.pension_contributions", q.pension_contributions);
    o("quebec.taxable_pay", q.taxable_pay);
    o("quebec.periods_left", q.periods_left);
    o("quebec.pay_ytd", q.pay_ytd);
    o("quebec.deductions_ytd", q.deductions_ytd);
    o("quebec.additional_qpp_ytd", q.additional_qpp_ytd);
    o("quebec.commission", q.commission);
    o("employer.qpip_ytd", m.qpip_ytd);
    o("employer.health_fund", m.health_fund.map(|f| f.0));
    o("employer.health_fund_pay", m.health_fund_pay);
    o("territorial_pay", r.territorial_pay);
    o("last_regular_pay", r.last_regular_pay);
    o("employer.workers_comp_rate", m.workers_comp_rate);
    o("employer.workers_comp_pay", m.workers_comp_pay);
    o("employer.workers_comp_maximum", m.workers_comp_maximum);
    if let Some(l) = &r.lump_sum {
        o("lump_sum.amount", Some(l.amount));
        o("lump_sum.deductions", Some(l.deductions));
        o("lump_sum.retro_periods", l.retro_periods);
    }
    if let Some(v) = &r.varies {
        o("varies.pay_ytd", Some(v.pay_ytd));
        o("varies.pension_contributions_ytd", Some(v.pension_contributions_ytd));
        o("varies.support_payments_ytd", Some(v.support_payments_ytd));
        o("varies.additional_cpp_ytd", Some(v.additional_cpp_ytd));
        o("varies.union_dues_ytd", Some(v.union_dues_ytd));
        o("varies.tax_ytd", Some(v.tax_ytd));
        o("varies.lump_tax_ytd", Some(v.lump_tax_ytd));
        o("varies.periods_total", v.periods_total);
        o("varies.pensionable_ytd", v.pensionable_ytd);
        o("varies.insurable_ytd", v.insurable_ytd);
        o("varies.qpip_eligible_ytd", v.qpip_eligible_ytd);
    }
    if let Some(c) = &r.commission {
        o("commission.annual_remuneration", Some(c.annual_remuneration));
        o("commission.annual_expenses", Some(c.annual_expenses));
        o("commission.annual_pension_contributions", Some(c.annual_pension_contributions));
        o("commission.days_since_last", c.days_since_last);
        o("commission.annual_pensionable", c.annual_pensionable);
        o("commission.annual_insurable", c.annual_insurable);
        o("commission.annual_qpip_eligible", c.annual_qpip_eligible);
        o("commission.annual_whole", c.annual_whole);
    }
    a
}

fn refuse(bad: bool, why: Error) -> Result<(), Error> {
    if bad {
        Err(why)
    } else {
        Ok(())
    }
}

/// Refuses a request that the rules have no meaning for.
fn check(e: &Edition, r: &Request) -> Result<(), Error> {
    for (k, v) in amounts(r) {
        refuse(v < 0, Error::Negative(k))?;
    }
    refuse(12 < r.pensionable_months, Error::PensionableMonths)?;
    refuse(EI_MULTIPLE < r.employer.ei_multiple, Error::EiMultiple)?;
    refuse(10000 < r.quebec.commission_percent, Error::CommissionPercent)?;
    refuse(r.whole_pay.unwrap_or(r.pensionable()) < r.pensionable(), Error::WholePay)?;
    refuse(r.earlier_lump_sums < r.earlier_lump_deductions, Error::EarlierLumpDeductions)?;
    refuse(r.quebec_pay() < r.quebec.commission.unwrap_or(0), Error::QuebecCommission)?;
    if let Some(p) = r.pay_periods {
        refuse(p <= 0 || 366 < p, Error::PayPeriods)?;
        if let Some(n) = r.period_number {
            refuse(n <= 0 || p < n, Error::PeriodNumber)?;
        }
    }
    refuse(r.last_regular_pay.is_some() != r.lump_alone(), Error::LastRegularPay)?;
    refuse(r.employer.health_fund_relief != Relief::None && !RELIEF_YEARS.contains(&e.effective.0), Error::HealthFundRelief)?;
    refuse(r.employer.workers_comp_rate.is_some() && r.wcb_maximum(e).is_none(), Error::WorkersCompMaximum)?;
    if !r.qc() {
        refuse(r.qpip_eligible_pay.is_some() || r.quebec.taxable_pay.is_some() || r.qpip_exempt, Error::QuebecOnly)?;
        refuse(r.quebec.commission.is_some(), Error::QuebecCommission)?;
    }
    refuse(r.moved && r.insurable_ytd.is_none(), Error::InsurableYtd)?;
    if let Some(c) = &r.commission {
        refuse(r.lump_sum.is_some() || r.varies.is_some(), Error::Commission)?;
        refuse(c.annual_remuneration <= 0, Error::Commission)?;
        refuse(366 < c.days_since_last.unwrap_or(0), Error::Commission)?;
        refuse(
            c.annual_whole.unwrap_or(c.annual_pensionable.unwrap_or(c.annual_remuneration)) < c.annual_pensionable.unwrap_or(c.annual_remuneration),
            Error::WholePay,
        )?;
        refuse(r.period_number.is_some() != r.pay_periods.is_some(), Error::PayPeriods)?;
        refuse(r.pay_periods.is_some() && !r.qc(), Error::PayPeriods)?;
    } else {
        refuse(r.pay_periods.is_none(), Error::PayPeriods)?;
        if let Some(v) = &r.varies {
            refuse(r.period_number.is_none(), Error::PeriodNumber)?;
            refuse(v.periods_total.unwrap_or(r.period_number.unwrap_or(1)) < r.period_number.unwrap_or(1), Error::PeriodNumber)?;
            refuse(r.formula_claims, Error::FormulaClaims)?;
            refuse(r.lump_sum.is_some_and(|l| l.retro_periods.is_some()), Error::LumpSum)?;
            refuse(r.b() < r.f3(), Error::LumpDeductions)?;
        } else {
            refuse(r.quebec.commission.is_some(), Error::QuebecCommission)?;
        }
        if let Some(l) = &r.lump_sum {
            refuse(r.formula_claims, Error::FormulaClaims)?;
            if let Some(n) = l.retro_periods {
                refuse(n <= 0 || l.amount <= 0, Error::LumpSum)?;
            }
            refuse(r.pay + l.amount <= 0, Error::LumpSum)?;
            let pr = r.quebec.periods_left.unwrap_or(1);
            refuse(pr <= 0 || r.pay_periods.unwrap_or(1) < pr, Error::PeriodsLeft)?;
            if r.varies.is_none() {
                let (fed, other, _) = taxes(e, r);
                let alone = Request { lump_sum: None, ..*r };
                let rest = l.amount - (r.c(e) - alone.c(e)) - (r.ei(e) - alone.ei(e)) - fed.lump - other.lump;
                refuse(0 < l.deductions && rest < l.deductions, Error::LumpDeductions)?;
            }
        }
    }
    Ok(())
}

/// One pay: everything to withhold and to remit, or why not. `e` is the edition for the pay date.
///
/// ```
/// use payroll_ca::{calculate, Edition, Place, Province, Request};
///
/// let edition = Edition::for_date(2027, 3, 12).unwrap();
/// let pay = calculate(edition, &Request::new(Place::Other(Province::ON), 26, 250_000)).unwrap();
/// assert!(pay.net_pay.unwrap() < 250_000);
/// ```
pub fn calculate(e: &Edition, r: &Request) -> Result<PayResult, Error> {
    let r = r.drop_exempt();
    check(e, &r)?;
    Ok(compute(e, &r))
}
