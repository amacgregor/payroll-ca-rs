//! Every case of `t4-summary.jsonl` and `rl1-summary.jsonl` must match `expected`, and the requests of
//! `t4-summary-errors.jsonl` and `rl1-summary-errors.jsonl` must be refused.

mod common;
mod year_end;

use payroll_ca::summary::{LabourStandardsPay, Rl1Summary, T4Summary};
use payroll_ca::{Error, Relief};
use year_end::summary::{run_rl1, run_t4};

#[test]
fn t4_summary() {
    assert_eq!(year_end::check_cases("t4-summary.jsonl", run_t4), 45);
}

#[test]
fn t4_summary_errors() {
    let tally = year_end::check_errors("t4-summary-errors.jsonl", run_t4);
    // The adapter refuses a missing year, a number that is not whole, and a field that the request does not have.
    assert_eq!((tally.by_library, tally.by_adapter), (3, 3));
}

#[test]
fn rl1_summary() {
    assert_eq!(year_end::check_cases("rl1-summary.jsonl", run_rl1), 248);
}

#[test]
fn rl1_summary_errors() {
    let tally = year_end::check_errors("rl1-summary-errors.jsonl", run_rl1);
    // The adapter refuses a missing argument of `Rl1Summary::new`, a value of the wrong type, a sector or an
    // exemption that is not one, and a field that the request does not have.
    assert_eq!((tally.by_library, tally.by_adapter), (12, 10));
}

/// Each refusal has its own variant.
#[test]
fn refusals() {
    assert_eq!(T4Summary::new(2023).calculate(), Err(Error::NoEdition));
    assert_eq!(T4Summary::new(2027).cpp(-5).calculate(), Err(Error::Negative("cpp")));
    assert_eq!(T4Summary::new(2027).pension_adjustment(150).calculate(), Err(Error::PensionAdjustment));

    let q = |year| Rl1Summary::new(year, 100, 100).labour_standards_pay(0);
    assert_eq!(Rl1Summary::new(2026, 100, 100).calculate(), Err(Error::LabourStandardsPay));
    assert_eq!(q(2027).calculate(), Err(Error::Rl1SummaryYear));
    assert_eq!(q(2023).calculate(), Err(Error::Rl1SummaryYear));
    assert_eq!(q(2026).income_tax(-5).calculate(), Err(Error::Negative("income_tax")));
    assert_eq!(q(2025).health_fund_relief(Relief::Full).calculate(), Err(Error::HealthFundRelief));
    assert_eq!(q(2026).health_fund_relief(Relief::Half).investment_project_pay(5).calculate(), Err(Error::InvestmentProject));
    assert_eq!(q(2026).investment_project_pay(101).calculate(), Err(Error::InvestmentProject));
    assert_eq!(q(2025).labour_standards_type(1).calculate(), Err(Error::LabourStandardsType));
    assert_eq!(q(2024).labour_standards_type(5).calculate(), Err(Error::LabourStandardsType));
    assert_eq!(q(2026).labour_standards_employees([5, -1]).calculate(), Err(Error::Negative("labour_standards_pay")));
    assert_eq!(q(2026).labour_standards_pay(-5).calculate(), Err(Error::Negative("labour_standards_pay")));
}

/// What was paid, with the balance or less the overpayment, is line 80.
#[test]
fn the_t4_summary_balances() {
    for paid in [0, 1_220_000, 2_000_000] {
        let s = T4Summary::new(2027).cpp(100_000).ei(50_000).income_tax(900_000).paid(paid).calculate().unwrap();
        assert_eq!(s.total_due, 2 * 100_000 + 50_000 + 70_000 + 900_000);
        assert_eq!(s.paid + s.balance.unwrap_or(0) - s.overpayment.unwrap_or(0), s.total_due);
        assert!(s.balance.is_none() || s.overpayment.is_none());
    }
}

/// The pay of each employee is cut at the year's maximum: $103,000 in 2026.
#[test]
fn labour_standards_by_employee() {
    let by_employee =
        Rl1Summary::new(2026, 30_000_000, 30_000_000).labour_standards_employees([5_000_000, 10_300_000, 14_700_000]).calculate().unwrap();
    let total = Rl1Summary::new(2026, 30_000_000, 30_000_000).labour_standards_pay(5_000_000 + 2 * 10_300_000).calculate().unwrap();
    assert_eq!(by_employee, total);
    assert_eq!(total.labour_standards, 15_360);
    let request = Rl1Summary::new(2026, 0, 0).labour_standards_employees(vec![1]);
    assert_eq!(request.labour_standards_pay, Some(LabourStandardsPay::Employees(vec![1])));
}

/// The balance of the RL-1 summary is the four balances together.
#[test]
fn the_rl1_summary_adds_up() {
    let q = Rl1Summary::new(2026, 250_000_000, 250_000_000)
        .qpp(6_000_000)
        .qpp2(100_000)
        .qpip(1_200_000)
        .qpip_insurable_earnings(240_000_000)
        .income_tax(30_000_000)
        .qpp_paid(12_000_000)
        .health_fund_paid(5_000_000)
        .labour_standards_pay(240_000_000)
        .labour_standards_paid(100_000)
        .training_spent(2_000_000)
        .calculate()
        .unwrap();
    assert_eq!(q.qpp_total, 2 * q.qpp + 2 * q.qpp2);
    assert_eq!(q.qpip_total, q.qpip + q.employer_qpip);
    assert_eq!(q.deductions_total, q.qpp_total + q.qpip_total + q.income_tax_total);
    assert_eq!(q.deductions_balance, q.deductions_total - q.deductions_paid);
    assert_eq!(q.health_fund_subject_pay, q.health_fund_pay - q.health_fund_exempt_pay);
    assert_eq!(q.skills_fund, q.skills_fund_required.unwrap() - q.skills_fund_training.unwrap());
    assert_eq!(q.balance, q.deductions_balance + q.health_fund_balance + q.labour_standards_balance + q.skills_fund);
}
