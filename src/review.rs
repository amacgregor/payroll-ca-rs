//! The CRA's yearly review of the CPP and EI on a T4 slip.
//!
//! After the T4 slips are filed, the CRA compares the CPP and EI on each one with what the earnings on it
//! require. It calls this the Pensionable and Insurable Earnings Review (PIER). The employer owes both shares
//! of a shortfall. This module makes the same comparison, so that you can find a shortfall before you file.
//!
//! ```
//! use payroll_ca::review::Slip;
//! use payroll_ca::{Place, Province};
//!
//! // An employee who turned 18 in June 2025: 6 pensionable months, and 13 of the year's 26 pays.
//! let r = Slip::new(2025, Place::Other(Province::ON))
//!     .pensionable_months(6)
//!     .pays(26, 13)
//!     .cpp(66_937)
//!     .pensionable_earnings(1_300_000)
//!     .review()
//!     .unwrap();
//! assert_eq!(r.cpp_required, Some(66_938));
//! assert_eq!(r.cpp_short, Some(1));
//! // The employer owes the employee's cent and its own.
//! assert_eq!(r.owed, 2);
//! ```
//!
//! # What the review requires
//!
//! * CPP: the pensionable earnings, less the basic exemption for one pay times the number of pays with
//!   pensionable earnings, times the rate. With a pay in every period of the year, the exemption is the year's.
//! * CPP2: the part of the pensionable earnings above the year's maximum, times its rate.
//! * EI: the insurable earnings times the rate.
//!
//! Each is at most the year's maximum. With fewer than 12 pensionable months, the CPP maximums are multiplied
//! by months / 12. Being hired during the year does not change the months.
//!
//! Correct deductions can be a little short or over. Each pay is rounded to the cent, and the exemption for
//! one pay drops a fraction of a cent. A shortfall is at most half a cent for each pay, and half a cent.
//!
//! A slip for Quebec is checked for EI only. QPP goes to Revenu Québec.

use crate::payroll::{Error, Place};
use crate::rules::employer::EI_MULTIPLE;
use crate::rules::pier;

/// One T4 slip to review. Money is in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "a slip does nothing until `review`"]
pub struct Slip {
    /// The calendar year. Spec: `year`.
    pub year: i32,
    /// Box 10, the province of employment on the slip. Spec: `province`.
    pub place: Place,
    /// Months in the year for which CPP is required. It stays 12 for an employee hired or let go during the year.
    /// If less, give `pay_periods` and `pensionable_pays`. Not in Quebec. Spec: `PM`.
    pub pensionable_months: i64,
    /// Pay periods in the year. Not in Quebec. Spec: `P`.
    pub pay_periods: Option<i64>,
    /// Pays with pensionable earnings, without a bonus paid on its own. With `None` for it and for `pay_periods`,
    /// the whole year. Not in Quebec. Spec: `n`.
    pub pensionable_pays: Option<i64>,
    /// Box 16, the employee's CPP contributions. Not in Quebec. Spec: `box16`.
    pub cpp: i64,
    /// Box 16A, the employee's CPP2 contributions. Not in Quebec. Spec: `box16A`.
    pub cpp2: i64,
    /// Box 18, the employee's EI premiums. Spec: `box18`.
    pub ei: i64,
    /// Box 24, EI insurable earnings. Spec: `box24`.
    pub insurable_earnings: i64,
    /// Box 26, CPP pensionable earnings. Not in Quebec. Spec: `box26`.
    pub pensionable_earnings: i64,
    /// The employer's EI multiple in parts per 10,000: 14000 unless the employer has a reduced rate. Spec: `ER`.
    pub ei_multiple: i64,
}

macro_rules! setters {
    ($($(#[$doc:meta])* $name:ident;)*) => {
        $($(#[$doc])* pub fn $name(mut self, amount: i64) -> Self {
            self.$name = amount;
            self
        })*
    };
}

impl Slip {
    /// A slip with nothing on it, for a year and a province of employment.
    pub fn new(year: i32, place: Place) -> Slip {
        Slip {
            year,
            place,
            pensionable_months: 12,
            pay_periods: None,
            pensionable_pays: None,
            cpp: 0,
            cpp2: 0,
            ei: 0,
            insurable_earnings: 0,
            pensionable_earnings: 0,
            ei_multiple: EI_MULTIPLE,
        }
    }

    setters! {
        /// Months in the year for which CPP is required, if not 12. Spec: `PM`.
        pensionable_months;
        /// Box 16, the employee's CPP contributions. Spec: `box16`.
        cpp;
        /// Box 16A, the employee's CPP2 contributions. Spec: `box16A`.
        cpp2;
        /// Box 18, the employee's EI premiums. Spec: `box18`.
        ei;
        /// Box 24, EI insurable earnings. Spec: `box24`.
        insurable_earnings;
        /// Box 26, CPP pensionable earnings. Spec: `box26`.
        pensionable_earnings;
        /// The employer's EI multiple in parts per 10,000, for an employer with a reduced rate. Spec: `ER`.
        ei_multiple;
    }

    /// The pay periods in the year, and the pays with pensionable earnings, without a bonus paid on its own.
    /// Spec: `P` and `n`.
    pub fn pays(mut self, pay_periods: i64, pensionable_pays: i64) -> Self {
        self.pay_periods = Some(pay_periods);
        self.pensionable_pays = Some(pensionable_pays);
        self
    }

    /// What the earnings on the slip require, and how far the slip is from it.
    pub fn review(&self) -> Result<Review, Error> {
        let quebec = self.place == Place::Quebec;
        let amounts = [
            ("pensionable_months", self.pensionable_months),
            ("pay_periods", self.pay_periods.unwrap_or(0)),
            ("pensionable_pays", self.pensionable_pays.unwrap_or(0)),
            ("cpp", self.cpp),
            ("cpp2", self.cpp2),
            ("pensionable_earnings", self.pensionable_earnings),
            ("ei", self.ei),
            ("insurable_earnings", self.insurable_earnings),
            ("ei_multiple", self.ei_multiple),
        ];
        if let Some((k, _)) = amounts.iter().find(|(_, v)| *v < 0) {
            return Err(Error::Negative(k));
        }
        if quebec {
            // The first six are for CPP. An amount of 0 is the same as none.
            let given = [
                self.pensionable_months != 12,
                self.pay_periods.is_some(),
                self.pensionable_pays.is_some(),
                self.cpp != 0,
                self.cpp2 != 0,
                self.pensionable_earnings != 0,
            ];
            if let Some(i) = given.iter().position(|g| *g) {
                return Err(Error::NotInQuebec(amounts[i].0));
            }
        }
        if self.pay_periods.is_some() != self.pensionable_pays.is_some() {
            return Err(Error::PensionablePays);
        }
        if self.pensionable_months < 12 && self.pensionable_earnings != 0 && self.pensionable_pays.is_none() {
            return Err(Error::PensionablePays);
        }
        if self.pensionable_pays == Some(0) && self.pay_periods != Some(0) && self.pensionable_earnings != 0 {
            return Err(Error::PensionableEarnings);
        }
        pier::check(&pier::Slip {
            year: self.year,
            quebec,
            pm: self.pensionable_months,
            p: self.pay_periods.unwrap_or(1),
            n: self.pensionable_pays.unwrap_or(1),
            box16: self.cpp,
            box16a: self.cpp2,
            box18: self.ei,
            box24: self.insurable_earnings,
            box26: self.pensionable_earnings,
            er: self.ei_multiple,
        })
        .map(Review::of)
    }
}

/// What the earnings require, and how far the slip is below or above it. Money is in cents.
///
/// The CPP amounts are `None` for a slip for Quebec, and for the slips of a year with pay in Quebec only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Review {
    /// The employee's CPP that the earnings require. Spec: `C`.
    pub cpp_required: Option<i64>,
    /// How much the CPP on the slip is below it. Spec: `shortC`.
    pub cpp_short: Option<i64>,
    /// How much the CPP on the slip is above it. Spec: `overC`.
    pub cpp_over: Option<i64>,
    /// The employee's CPP2 that the earnings require. Spec: `C2`.
    pub cpp2_required: Option<i64>,
    /// How much the CPP2 on the slip is below it. Spec: `shortC2`.
    pub cpp2_short: Option<i64>,
    /// How much the CPP2 on the slip is above it. Spec: `overC2`.
    pub cpp2_over: Option<i64>,
    /// The employee's EI that the earnings require. Spec: `EI`.
    pub ei_required: i64,
    /// How much the EI on the slip is below it. Spec: `shortEI`.
    pub ei_short: i64,
    /// How much the EI on the slip is above it. Spec: `overEI`.
    pub ei_over: i64,
    /// What the employer owes: the employee's and the employer's shares of everything short. Amounts over are not
    /// taken off. Spec: `owed`.
    pub owed: i64,
}

impl Review {
    pub(crate) fn of(x: pier::Output) -> Review {
        Review {
            cpp_required: x.cpp.map(|c| c.0.required),
            cpp_short: x.cpp.map(|c| c.0.short),
            cpp_over: x.cpp.map(|c| c.0.over),
            cpp2_required: x.cpp.map(|c| c.1.required),
            cpp2_short: x.cpp.map(|c| c.1.short),
            cpp2_over: x.cpp.map(|c| c.1.over),
            ei_required: x.ei.required,
            ei_short: x.ei.short,
            ei_over: x.ei.over,
            owed: x.owed,
        }
    }
}
