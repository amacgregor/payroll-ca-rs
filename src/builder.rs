//! A builder for [`Request`], so that a request reads as what it is.

use crate::params::Edition;
use crate::payroll::{calculate, Commission, EmployerOnly, Error, Lump, PayResult, Place, QuebecOnly, Request, Varies};
use crate::rules::employer::{Relief, Sector};
use crate::rules::extras::Extras;

/// Builds a [`Request`]. Start with [`Request::salary`] or [`Request::commission`].
///
/// ```
/// use payroll_ca::{Edition, Place, Province, Request};
///
/// let edition = Edition::for_date(2027, 3, 12).unwrap();
/// let pay = Request::salary(Place::Other(Province::BC), 26, 400_000)
///     .federal_claim(2_000_000)
///     .provincial_claim(1_500_000)
///     .pension_contributions(10_000)
///     .union_dues(2_500)
///     .bonus(500_000)
///     .calculate(edition)
///     .unwrap();
/// assert_eq!(pay.cpp + pay.cpp2 + pay.ei, pay.employer_cpp + pay.employer_cpp2 + pay.ei);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "a builder does nothing until `build` or `calculate`"]
pub struct RequestBuilder {
    request: Request,
}

impl Request {
    /// A regular pay of `pay` cents, `pay_periods` times a year.
    pub fn salary(place: Place, pay_periods: i64, pay: i64) -> RequestBuilder {
        RequestBuilder { request: Request::new(place, pay_periods, pay) }
    }

    /// A commission payment of `pay` cents for an employee with Form TD1X, which gives the year's
    /// remuneration and expenses.
    pub fn commission(place: Place, pay: i64, annual_remuneration: i64, annual_expenses: i64) -> RequestBuilder {
        let mut request = Request::without_periods(place, pay);
        request.commission = Some(Commission { annual_remuneration, annual_expenses, ..Commission::default() });
        RequestBuilder { request }
    }
}

impl From<Request> for RequestBuilder {
    fn from(request: Request) -> Self {
        RequestBuilder { request }
    }
}

macro_rules! setters {
    ($($(#[$doc:meta])* $name:ident => $($field:ident).+ = $value:expr;)*) => {
        $($(#[$doc])* pub fn $name(mut self, amount: i64) -> Self {
            self.request.$($field).+ = $value(amount);
            self
        })*
    };
}

fn itself(x: i64) -> i64 {
    x
}

impl RequestBuilder {
    setters! {
        /// The federal claim amount from Form TD1. Without it, the basic personal amount.
        federal_claim => federal_claim = Some;
        /// The provincial claim amount from the provincial TD1. Without it, the basic amount.
        provincial_claim => provincial_claim = Some;
        /// Contributions to a registered pension plan, RRSP or similar plan, from this pay.
        pension_contributions => pension_contributions = itself;
        /// Union dues from this pay.
        union_dues => union_dues = itself;
        /// Alimony or maintenance by court order, from this pay.
        support_payments => support_payments = itself;
        /// Additional tax the employee asked for.
        additional_tax => additional_tax = itself;
        /// The pensionable part of the pay, if not all of it.
        pensionable_pay => pensionable_pay = Some;
        /// The insurable part of the pay, if not all of it.
        insurable_pay => insurable_pay = Some;
        /// The part of the pay eligible for QPIP, if not the insurable part.
        qpip_eligible_pay => qpip_eligible_pay = Some;
        /// The part of the pay that is paid in money, if not all.
        cash_pay => cash_pay = Some;
        /// Pensionable earnings so far this year.
        pensionable_ytd => pensionable_ytd = itself;
        /// CPP or QPP contributions so far this year.
        cpp_ytd => cpp_ytd = itself;
        /// Second contributions (CPP2 or QPP2) so far this year.
        cpp2_ytd => cpp2_ytd = itself;
        /// EI premiums so far this year.
        ei_ytd => ei_ytd = itself;
        /// Insurable earnings so far this year.
        insurable_ytd => insurable_ytd = Some;
        /// QPIP premiums so far this year.
        qpip_ytd => qpip_ytd = itself;
        /// Months in the year that CPP or QPP applies, if not 12.
        pensionable_months => pensionable_months = itself;
        /// The most recent regular pay, for a lump sum with no regular pay.
        last_regular_pay => last_regular_pay = Some;
        /// The pay that the payroll tax of the Northwest Territories or Nunavut is on, if not all of it.
        territorial_pay => territorial_pay = Some;
        /// Personal tax credits from Quebec's form TP-1015.3-V. Without it, the basic amount.
        quebec_claim => quebec.claim = Some;
        /// The workers' compensation rate, in thousandths of a percent.
        workers_comp_rate => employer.workers_comp_rate = Some;
        /// Assessable earnings for workers' compensation so far this year.
        workers_comp_ytd => employer.workers_comp_ytd = itself;
        /// The employer's EI multiple in parts per 10,000, for an employer with a reduced rate.
        ei_multiple => employer.ei_multiple = itself;
    }

    /// Work out the claim amounts that are not given by T4127's formulas, as for an employee with no TD1.
    pub fn claims_by_formula(mut self) -> Self {
        self.request.formula_claims = true;
        self
    }

    /// The employee moved between Quebec and another province this year. The amounts are the contributions
    /// to the other plan before the move, and the insurable earnings of the whole year so far.
    pub fn moved(mut self, other_plan_cpp_ytd: i64, other_plan_cpp2_ytd: i64, insurable_ytd: i64) -> Self {
        self.request.moved = true;
        self.request.other_plan_cpp_ytd = other_plan_cpp_ytd;
        self.request.other_plan_cpp2_ytd = other_plan_cpp2_ytd;
        self.request.insurable_ytd = Some(insurable_ytd);
        self
    }

    /// Exempt from CPP or QPP.
    pub fn cpp_exempt(mut self) -> Self {
        self.request.cpp_exempt = true;
        self
    }

    /// Exempt from EI.
    pub fn ei_exempt(mut self) -> Self {
        self.request.ei_exempt = true;
        self
    }

    /// Exempt from QPIP.
    pub fn qpip_exempt(mut self) -> Self {
        self.request.qpip_exempt = true;
        self
    }

    /// Pension income: no contributions.
    pub fn pension_income(mut self) -> Self {
        self.request.pension_income = true;
        self
    }

    /// A bonus paid with this pay.
    pub fn bonus(mut self, amount: i64) -> Self {
        let deductions = self.request.lump_sum.map_or(0, |l| l.deductions);
        self.request.lump_sum = Some(Lump { amount, deductions, retro_periods: None });
        self
    }

    /// A retroactive pay increase paid with this pay.
    pub fn retroactive(self, amount: i64) -> Self {
        self.bonus(amount)
    }

    /// Deductions taken from the bonus or the retroactive increase, such as a pension contribution.
    pub fn lump_deductions(mut self, amount: i64) -> Self {
        self.request.lump_sum.get_or_insert_with(Lump::default).deductions = amount;
        self
    }

    /// Lump sums paid earlier this year, the deductions taken from them, and the additional CPP on them.
    pub fn earlier_lump_sums(mut self, total: i64, deductions: i64, additional_cpp: i64) -> Self {
        self.request.earlier_lump_sums = total;
        self.request.earlier_lump_deductions = deductions;
        self.request.earlier_lump_additional_cpp = additional_cpp;
        self
    }

    /// Pay that varies from period to period, by T4127's Option 2. `period_number` counts from 1, and
    /// `so_far` has the year before this pay.
    pub fn varies(mut self, period_number: i64, so_far: Varies) -> Self {
        self.request.period_number = Some(period_number);
        self.request.varies = Some(so_far);
        self
    }

    /// For a commission: days since the last commission payment.
    pub fn days_since_last(mut self, days: i64) -> Self {
        self.request.commission.get_or_insert_with(Commission::default).days_since_last = Some(days);
        self
    }

    /// For a commission in Quebec: the pay periods in the year and the number of this one, which Quebec
    /// income tax needs.
    pub fn quebec_periods(mut self, pay_periods: i64, period_number: i64) -> Self {
        self.request.pay_periods = Some(pay_periods);
        self.request.period_number = Some(period_number);
        self
    }

    /// Every figure from Form TD1X, in place of those given to [`Request::commission`].
    pub fn commission(mut self, form: Commission) -> Self {
        self.request.commission = Some(form);
        self
    }

    /// The less common deductions and credits.
    pub fn extras(mut self, extras: Extras) -> Self {
        self.request.extras = extras;
        self
    }

    /// Everything that only Quebec's calculation uses.
    pub fn quebec(mut self, quebec: QuebecOnly) -> Self {
        self.request.quebec = quebec;
        self
    }

    /// Everything that the employer's share needs.
    pub fn employer(mut self, employer: EmployerOnly) -> Self {
        self.request.employer = employer;
        self
    }

    /// Quebec's health services fund: the employer's total payroll for the year, and its sector.
    pub fn health_fund(mut self, annual_payroll: i64, sector: Sector) -> Self {
        self.request.employer.health_fund = Some((annual_payroll, sector));
        self
    }

    /// The health services fund's exemption for agriculture, forestry and fishing.
    pub fn health_fund_relief(mut self, relief: Relief) -> Self {
        self.request.employer.health_fund_relief = relief;
        self
    }

    /// The request.
    pub fn build(self) -> Request {
        self.request
    }

    /// The request's result for the edition of the pay date.
    pub fn calculate(self, edition: &Edition) -> Result<PayResult, Error> {
        calculate(edition, &self.request)
    }
}
