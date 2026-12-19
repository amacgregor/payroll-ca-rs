//! Pension adjustments and past service pension adjustments.
//!
//! [`Plan`] is one of an employer's pension plans with an employee's year in it, which the pension adjustment of
//! a T4 slip is worked out from.
//!
//! [`PastService`] is a past service pension adjustment (PSPA), from CRA's guide T4104. A defined benefit plan has
//! one when it gives an employee better benefits for past years. The plan's administrator reports it, and it
//! lowers the employee's RRSP room.
//!
//! ```
//! use payroll_ca::pension::PastService;
//!
//! // In 2027 a plan raises the benefit earned in 2023 from $420.00 to $620.00 a year.
//! let p = PastService::new(2027).year(2023, 42_000, 62_000).calculate().expect("refused");
//! assert_eq!(p.credits_before, 318_000);
//! assert_eq!(p.credits_after, 498_000);
//! assert_eq!(p.adjustment, 180_000);
//! ```
//!
//! * The pension credit of each past year is worked out with the benefits before the event and after it. Both use
//!   the benefit limit of the year of the event.
//! * [`Method::Basic`]: the credits after, less those before, less qualifying transfers, plus excess money
//!   purchase transfers.
//! * [`Method::Modified`] is for a transfer between defined benefit plans, or a membership that ended before 1997.
//! * [`Method::Individual`] is for an individual pension plan. It compares the basic method with the employee's
//!   other savings.
//!
//! With the employee's RRSP room, the result also says whether CRA can certify the adjustment: it does if the
//! adjustment is at most $8,000 more than the room.
//!
//! Money is in cents.

pub use crate::rules::pension::Plan;

use crate::payroll::Error;
use crate::rules::pension::benefit_limit;
use crate::rules::pspa as rules;

/// How the adjustment is worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Method {
    /// The basic method. It can have `transfers` and `excess_transfers`. Spec: `basic`.
    #[default]
    Basic,
    /// For a transfer between defined benefit plans, or a membership that ended before 1997. It can have
    /// `transfers`, `non_vested_credit` and `benefits_paid`. Spec: `modified`.
    Modified,
    /// For an individual pension plan. It needs `other_assets`, `service_years`, `age`, `liability` and
    /// `unused_room`. Spec: `individual`.
    Individual,
}

/// A past year, with the benefit earned in it before the event and after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PastYear {
    /// The past year, from 1995 to the year of the event. Spec: `year`.
    pub year: i32,
    /// Benefit earned in the year, before the event. Spec: `before`.
    pub benefit_before: i64,
    /// Benefit earned in the year, after the event. Spec: `after`.
    pub benefit_after: i64,
}

/// One employee and one past service event. Start with [`PastService::new`], or fill the fields.
///
/// An amount that is `None` is not given. An amount that belongs to another method is refused, even if it is 0.
///
/// ```
/// use payroll_ca::pension::{Method, PastService};
///
/// // An individual pension plan set up in 2026, for the years 2020 to 2025.
/// let mut event = PastService::new(2026).method(Method::Individual).other_assets(30_000_000).service_years(6).age(50).liability(25_000_000);
/// for year in 2020..=2025 {
///     event = event.year(year, 0, 300_000);
/// }
/// let p = event.unused_room(2_000_000).calculate().unwrap();
/// assert_eq!(p.adjustment, 2_800_000);
/// assert_eq!(p.required_transfer, Some(13_040_000));
/// assert!(p.certification.unwrap().certified);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[must_use = "a past service event does nothing until `calculate`"]
pub struct PastService {
    /// The year of the event. Spec: `year`.
    pub year: i32,
    /// The past years, each one once. Spec: `years`.
    pub years: Vec<PastYear>,
    /// How the adjustment is worked out. Spec: `method`.
    pub method: Method,
    /// Qualifying transfers, for the basic and the modified method. Spec: `transfers`.
    pub transfers: Option<i64>,
    /// Excess money purchase transfers, for the basic method. Spec: `excess`.
    pub excess_transfers: Option<i64>,
    /// The pension credit that the rule for the year of termination took off, for the modified method.
    /// Spec: `nonVested`.
    pub non_vested_credit: Option<i64>,
    /// Benefits since 1990 already paid or transferred elsewhere, for the modified method. Spec: `paid`.
    pub benefits_paid: Option<i64>,
    /// Assets in the employee's RRSPs, RRIFs and money purchase plans, for an individual plan. Spec: `assets`.
    pub other_assets: Option<i64>,
    /// Years of past service, for an individual plan. Spec: `service`.
    pub service_years: Option<i64>,
    /// The employee's age, 19 or more, for an individual plan. Spec: `age`.
    pub age: Option<i64>,
    /// The actuarial liability of the past service, for an individual plan. Spec: `liability`.
    pub liability: Option<i64>,
    /// Unused RRSP room at the end of the year before. It can be negative. With it, the result says whether CRA
    /// can certify the adjustment. Spec: `room`.
    pub unused_room: Option<i64>,
    /// PSPAs already counted this year. It needs `unused_room`. Spec: `accumulated`.
    pub accumulated_adjustments: Option<i64>,
    /// Qualifying withdrawals. It needs `unused_room`. Spec: `withdrawals`.
    pub qualifying_withdrawals: Option<i64>,
    /// Pension adjustment reversal. It needs `unused_room`. Spec: `reversal`.
    pub adjustment_reversal: Option<i64>,
}

/// What CRA's certification of an adjustment comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Certification {
    /// The most that CRA can certify. It can be negative. Spec: `most`.
    pub maximum: i64,
    /// Whether the adjustment is within it. Spec: `certified`.
    pub certified: bool,
    /// The smallest qualifying withdrawal that would get it certified. Spec: `withdrawal`.
    pub withdrawal_needed: i64,
}

/// A past service pension adjustment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PastServiceAdjustment {
    /// Pension credits with the benefits after the event. Spec: `after`.
    pub credits_after: i64,
    /// Pension credits with the benefits before it. Spec: `before`.
    pub credits_before: i64,
    /// The past service pension adjustment. Spec: `pspa`.
    pub adjustment: i64,
    /// The qualifying transfer that an individual plan needs. `None` for the other methods. Spec: `transfer`.
    pub required_transfer: Option<i64>,
    /// CRA's certification, if the request has `unused_room`. Spec: `most`, `certified` and `withdrawal`.
    pub certification: Option<Certification>,
}

macro_rules! amounts {
    ($($(#[$doc:meta])* $name:ident;)*) => {
        $($(#[$doc])* pub fn $name(mut self, amount: i64) -> Self {
            self.$name = Some(amount);
            self
        })*
    };
}

impl PastService {
    /// An event in `year` by the basic method, with no past years yet. Spec: `year`.
    pub fn new(year: i32) -> PastService {
        PastService { year, ..PastService::default() }
    }

    /// Adds a past year, with the benefit earned in it before the event and after. Spec: `years`, with `year`,
    /// `before` and `after`.
    pub fn year(mut self, year: i32, benefit_before: i64, benefit_after: i64) -> Self {
        self.years.push(PastYear { year, benefit_before, benefit_after });
        self
    }

    /// How the adjustment is worked out, if not by the basic method. Spec: `method`.
    pub fn method(mut self, method: Method) -> Self {
        self.method = method;
        self
    }

    amounts! {
        /// Qualifying transfers, for the basic and the modified method. Spec: `transfers`.
        transfers;
        /// Excess money purchase transfers, for the basic method. Spec: `excess`.
        excess_transfers;
        /// The pension credit that the rule for the year of termination took off, for the modified method.
        /// Spec: `nonVested`.
        non_vested_credit;
        /// Benefits since 1990 already paid or transferred elsewhere, for the modified method. Spec: `paid`.
        benefits_paid;
        /// Assets in the employee's RRSPs, RRIFs and money purchase plans, for an individual plan. Spec: `assets`.
        other_assets;
        /// Years of past service, for an individual plan. Spec: `service`.
        service_years;
        /// The employee's age, for an individual plan. Spec: `age`.
        age;
        /// The actuarial liability of the past service, for an individual plan. Spec: `liability`.
        liability;
        /// Unused RRSP room at the end of the year before. It can be negative. Spec: `room`.
        unused_room;
        /// PSPAs already counted this year. Spec: `accumulated`.
        accumulated_adjustments;
        /// Qualifying withdrawals. Spec: `withdrawals`.
        qualifying_withdrawals;
        /// Pension adjustment reversal. Spec: `reversal`.
        adjustment_reversal;
    }

    /// The adjustment.
    pub fn calculate(&self) -> Result<PastServiceAdjustment, Error> {
        calculate(self)
    }
}

/// The past service pension adjustment of one event.
pub fn calculate(event: &PastService) -> Result<PastServiceAdjustment, Error> {
    let e = event;
    // Every amount but the room is zero or more.
    let amounts = [
        ("transfers", e.transfers),
        ("excess_transfers", e.excess_transfers),
        ("non_vested_credit", e.non_vested_credit),
        ("benefits_paid", e.benefits_paid),
        ("other_assets", e.other_assets),
        ("service_years", e.service_years),
        ("age", e.age),
        ("liability", e.liability),
        ("accumulated_adjustments", e.accumulated_adjustments),
        ("qualifying_withdrawals", e.qualifying_withdrawals),
        ("adjustment_reversal", e.adjustment_reversal),
    ];
    if let Some((name, _)) = amounts.iter().find(|(_, v)| v.is_some_and(|v| v < 0)) {
        return Err(Error::Negative(name));
    }
    let Some(limit) = benefit_limit(e.year) else { return Err(Error::PensionLimitYear) };
    if e.years.is_empty() {
        return Err(Error::NoPastYears);
    }
    let mut years = Vec::with_capacity(e.years.len());
    for y in &e.years {
        if y.benefit_before < 0 {
            return Err(Error::Negative("years.benefit_before"));
        }
        if y.benefit_after < 0 {
            return Err(Error::Negative("years.benefit_after"));
        }
        if y.year < 1995 || e.year < y.year {
            return Err(Error::PastYear);
        }
        if years.iter().any(|x: &rules::Past| x.year == y.year) {
            return Err(Error::PastYearTwice);
        }
        years.push(rules::Past { year: y.year, before: y.benefit_before, after: y.benefit_after });
    }
    // Each method has its own amounts, and refuses the others'.
    let (basic, modified, individual) = (e.method == Method::Basic, e.method == Method::Modified, e.method == Method::Individual);
    let own = [
        ("transfers", e.transfers, basic || modified),
        ("excess_transfers", e.excess_transfers, basic),
        ("non_vested_credit", e.non_vested_credit, modified),
        ("benefits_paid", e.benefits_paid, modified),
        ("other_assets", e.other_assets, individual),
        ("service_years", e.service_years, individual),
        ("age", e.age, individual),
        ("liability", e.liability, individual),
    ];
    if let Some((name, _, _)) = own.iter().find(|(_, v, mine)| v.is_some() && !mine) {
        return Err(Error::NotForMethod(name));
    }
    let room = match e.unused_room {
        Some(unused) => Some(rules::Room {
            unused,
            accumulated: e.accumulated_adjustments.unwrap_or(0),
            withdrawals: e.qualifying_withdrawals.unwrap_or(0),
            reversal: e.adjustment_reversal.unwrap_or(0),
        }),
        None => {
            let with_room = [
                ("accumulated_adjustments", e.accumulated_adjustments),
                ("qualifying_withdrawals", e.qualifying_withdrawals),
                ("adjustment_reversal", e.adjustment_reversal),
            ];
            if let Some((name, _)) = with_room.iter().find(|(_, v)| v.is_some()) {
                return Err(Error::NeedsUnusedRoom(name));
            }
            None
        }
    };
    let after = rules::credits(limit, |x| x.after, &years);
    let before = rules::credits(limit, |x| x.before, &years);
    let (adjustment, required_transfer) = match e.method {
        Method::Individual => {
            let need = |name, v: Option<i64>| v.ok_or(Error::IndividualPlanNeeds(name));
            let r = room.ok_or(Error::IndividualPlanNeeds("unused_room"))?;
            let age = need("age", e.age)?;
            if age < 19 {
                return Err(Error::IndividualPlanAge);
            }
            let plan = rules::Individual {
                assets: need("other_assets", e.other_assets)?,
                years: need("service_years", e.service_years)?,
                age,
                liability: need("liability", e.liability)?,
            };
            let (transfer, pspa) = rules::individual(rules::basic(after, before, 0, 0), &plan, &r);
            (pspa, Some(transfer))
        }
        Method::Modified => {
            (rules::modified(after, before, e.non_vested_credit.unwrap_or(0), e.benefits_paid.unwrap_or(0), e.transfers.unwrap_or(0)), None)
        }
        Method::Basic => (rules::basic(after, before, e.transfers.unwrap_or(0), e.excess_transfers.unwrap_or(0)), None),
    };
    let certification = room.map(|r| Certification {
        maximum: r.most(),
        certified: adjustment == 0 || adjustment <= r.most(),
        withdrawal_needed: if adjustment == 0 { 0 } else { (adjustment - r.most()).max(0) },
    });
    Ok(PastServiceAdjustment { credits_after: after, credits_before: before, adjustment, required_transfer, certification })
}
