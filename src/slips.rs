//! T4 and RL-1 slips for one employee's year.
//!
//! Give every pay of the calendar year, in order. You get back one T4 slip for each province of employment, the
//! RL-1 slip if there was a pay in Quebec, and the review that the CRA makes of the slips ([`crate::review`]).
//!
//! ```
//! use payroll_ca::slips::{Year, YearPay};
//! use payroll_ca::{Place, Province};
//!
//! // 2027, paid every two weeks: two pays of $3,000 in Ontario.
//! let mut year = Year::new(2027, 26);
//! for _ in 0..2 {
//!     year.add(YearPay::new(Place::Other(Province::ON), 300_000).cpp(17_049).ei(4_920).federal_tax(30_000).provincial_tax(15_000));
//! }
//! let out = year.dental_benefits_code(3).slips().unwrap();
//!
//! let t4 = &out.t4[0];
//! assert_eq!(t4.employment_income, Some(600_000)); // box 14
//! assert_eq!(t4.cpp, Some(34_098)); // box 16
//! assert_eq!(t4.income_tax, Some(90_000)); // box 22
//! assert_eq!(t4.pensionable_earnings, 600_000); // box 26
//! assert_eq!(t4.dental_benefits_code, Some(3)); // box 45
//! assert_eq!(t4.code(40), None); // "Other information"
//! assert!(out.rl1.is_none());
//! assert_eq!(out.review.owed, 0);
//! ```
//!
//! A pay can come from this crate's own calculation: see [`YearPay::from_pay`].
//!
//! # The rules
//!
//! * There is one T4 slip for each province of employment, in the order that the provinces first have a pay.
//! * Boxes 24 (EI) and 26 (CPP or QPP) have earnings up to the year's maximum. The slips share it, and the
//!   earliest pays use it first. For box 26 it is the second maximum.
//! * Box 22 is income tax without Quebec's, which is in box E of the RL-1 slip.
//! * A box with nothing in it is blank: `None`. Boxes 24 and 26 always have an amount.
//! * Box 52, the pension adjustment, is divided between the slips by employment income.
//! * The codes under "Other information" have limits. Code 40, for example, is part of box 14.
//!
//! Money is in cents.

use crate::params::Province;
use crate::payroll::{Error, PayResult, Place, Request};
use crate::review::Review;
use crate::rules::employer::EI_MULTIPLE;
use crate::rules::{pension, pier, rl1, self_employed, t4};

use crate::pension::Plan;

/// Where the employee worked: box 10 of the T4 slip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlipPlace {
    /// A province or territory.
    Canada(Place),
    /// The United States, for an employee who works abroad ([`EmploymentCode::Abroad`]). Spec: `US`.
    UnitedStates,
    /// Another country, for an employee who works abroad. Spec: `ZZ`.
    OtherCountry,
}

impl SlipPlace {
    /// The code that box 10 has, such as `"ON"`, `"QC"`, `"US"` or `"ZZ"`.
    pub const fn code(self) -> &'static str {
        match self {
            SlipPlace::Canada(Place::Quebec) => "QC",
            SlipPlace::Canada(Place::Other(p)) => p.code(),
            SlipPlace::UnitedStates => "US",
            SlipPlace::OtherCountry => "ZZ",
        }
    }

    /// The place with this code.
    pub fn from_code(code: &str) -> Option<SlipPlace> {
        match code {
            "QC" => Some(SlipPlace::Canada(Place::Quebec)),
            "US" => Some(SlipPlace::UnitedStates),
            "ZZ" => Some(SlipPlace::OtherCountry),
            _ => Province::from_code(code).map(|p| SlipPlace::Canada(Place::Other(p))),
        }
    }
}

impl From<Place> for SlipPlace {
    fn from(place: Place) -> SlipPlace {
        SlipPlace::Canada(place)
    }
}

impl From<Province> for SlipPlace {
    fn from(province: Province) -> SlipPlace {
        SlipPlace::Canada(Place::Other(province))
    }
}

/// The employment code in box 29 of the T4 slip.
///
/// The first four are workers who get a T4 slip although they are not the payer's employees. Box 14 is blank
/// for them, and the gross income is under "Other information".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmploymentCode {
    /// 11: a worker that a placement or employment agency placed with a client. The income is in code 81.
    PlacementAgency,
    /// 12: a self-employed driver of a taxi or another passenger vehicle. The income is in code 82. No CPP.
    Driver,
    /// 13: a self-employed barber or hairdresser. The income is in code 83. No CPP.
    Barber,
    /// 14: an employee paid under a prescribed salary deferral plan.
    SalaryDeferral,
    /// 15: an employee in the Seasonal Agricultural Workers Program.
    SeasonalAgricultural,
    /// 16: an employee who works abroad and stays in the CPP under a social security agreement. Every pay is in
    /// [`SlipPlace::UnitedStates`], or every pay is in [`SlipPlace::OtherCountry`].
    Abroad,
    /// 17: a self-employed fisher. The income is in codes 78 to 80: see [`Catch`]. No CPP.
    Fisher,
}

impl EmploymentCode {
    /// Every code, in rising order.
    pub const ALL: [EmploymentCode; 7] = [
        EmploymentCode::PlacementAgency,
        EmploymentCode::Driver,
        EmploymentCode::Barber,
        EmploymentCode::SalaryDeferral,
        EmploymentCode::SeasonalAgricultural,
        EmploymentCode::Abroad,
        EmploymentCode::Fisher,
    ];

    /// The number that box 29 has, from 11 to 17.
    pub const fn code(self) -> u32 {
        match self {
            EmploymentCode::PlacementAgency => 11,
            EmploymentCode::Driver => 12,
            EmploymentCode::Barber => 13,
            EmploymentCode::SalaryDeferral => 14,
            EmploymentCode::SeasonalAgricultural => 15,
            EmploymentCode::Abroad => 16,
            EmploymentCode::Fisher => 17,
        }
    }

    /// The employment code with this number.
    pub fn from_code(code: u32) -> Option<EmploymentCode> {
        EmploymentCode::ALL.into_iter().find(|w| w.code() == code)
    }
}

/// A fisher's part of a catch, which gives the codes 78 to 80 of a pay. Shares are in hundredths of a percent:
/// 10000 is all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Catch {
    /// Type 1: a fisher who owns or leases the boat or gear, or employs others. A quarter of the gross value comes
    /// off, then what the other crew members get, then wages. Code 78 has `gross`, and code 79 the fisher's part.
    /// Spec: `type` 1.
    Owner {
        /// The gross value of the catch. Spec: `gross`.
        gross: i64,
        /// What the other crew members get. Spec: `crew`.
        crew: i64,
        /// What employees get. Spec: `wages`.
        wages: i64,
        /// This fisher's share. Spec: `share`.
        share: i64,
    },
    /// Type 2: any other fisher. Code 80 has the share of `gross`. Spec: `type` 2.
    Crew {
        /// The value that the share is of. Spec: `gross`.
        gross: i64,
        /// This fisher's share. Spec: `share`.
        share: i64,
    },
}

/// One pay of the year, with what was withheld from it. Money is in cents.
///
/// [`YearPay::new`] starts one, and the methods with the names of the fields fill it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "a pay does nothing until it is added to a `Year`"]
pub struct YearPay {
    /// Where the employee worked. Spec: `province`.
    pub place: SlipPlace,
    /// Employment income for box 14, with taxable benefits and any bonus. Spec: `I`.
    pub employment_income: i64,
    /// Pensionable earnings, if not `employment_income`. Spec: `PI`.
    pub pensionable_pay: Option<i64>,
    /// EI insurable earnings, if not `employment_income`. Spec: `IE`.
    pub insurable_pay: Option<i64>,
    /// QPIP insurable earnings, if not the EI insurable earnings. Quebec only. Spec: `IP`.
    pub qpip_eligible_pay: Option<i64>,
    /// Federal income tax withheld, with the tax on any bonus. Spec: `fedTax`.
    pub federal_tax: i64,
    /// Provincial income tax withheld, with the tax on any bonus. Quebec's goes on the RL-1 slip and not on
    /// the T4 slip. Spec: `provTax`.
    pub provincial_tax: i64,
    /// CPP withheld, or QPP in Quebec. Spec: `C`.
    pub cpp: i64,
    /// CPP2 withheld, or QPP2 in Quebec. Spec: `C2`.
    pub cpp2: i64,
    /// EI premium withheld. Spec: `EI`.
    pub ei: i64,
    /// QPIP premium withheld. Quebec only. Spec: `QPIP`.
    pub qpip: i64,
    /// The employee's contributions to a registered pension plan. Spec: `RPP`.
    pub pension_contributions: i64,
    /// Union dues. Spec: `U1`.
    pub union_dues: i64,
    /// Donations to registered charities, taken from the pay. Spec: `DONATIONS`.
    pub donations: i64,
    /// Whether this is a bonus or a retroactive increase paid with no regular pay. Spec: `alone`.
    pub lump_alone: bool,
    /// Amounts for "Other information" of the T4 slip, by code. `employment_income` includes those that are in
    /// box 14 too. Spec: `codes`.
    pub other_information: Vec<(u32, i64)>,
    /// Income for box A of the RL-1 slip, if not `employment_income`. Quebec only. Spec: `QI`.
    pub quebec_income: Option<i64>,
    /// Amounts for boxes J to W of the RL-1 slip, by letter. Quebec only. Spec: `boxes`.
    pub quebec_boxes: Vec<(String, i64)>,
    /// Amounts for box O of the RL-1 slip, by kind, such as `"RJ"` for a retiring allowance. Quebec only.
    /// Spec: `O`.
    pub other_income: Vec<(String, i64)>,
    /// Amounts for the blank boxes of the RL-1 slip, by code, such as `"A-1"`. Quebec only. Spec: `rl1Codes`.
    pub quebec_codes: Vec<(String, i64)>,
    /// Days worked in the week by a driver, barber or hairdresser, to estimate the insurable earnings. Spec: `days`.
    pub days_worked: Option<i64>,
    /// A fisher's part of a catch. Spec: `catch`.
    pub catch: Option<Catch>,
}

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

impl YearPay {
    /// A pay with `employment_income` cents for box 14, and nothing withheld.
    pub fn new(place: impl Into<SlipPlace>, employment_income: i64) -> YearPay {
        YearPay {
            place: place.into(),
            employment_income,
            pensionable_pay: None,
            insurable_pay: None,
            qpip_eligible_pay: None,
            federal_tax: 0,
            provincial_tax: 0,
            cpp: 0,
            cpp2: 0,
            ei: 0,
            qpip: 0,
            pension_contributions: 0,
            union_dues: 0,
            donations: 0,
            lump_alone: false,
            other_information: Vec::new(),
            quebec_income: None,
            quebec_boxes: Vec::new(),
            other_income: Vec::new(),
            quebec_codes: Vec::new(),
            days_worked: None,
            catch: None,
        }
    }

    /// The pay of a per-pay [`Request`], with what [`crate::calculate`] gave for it.
    ///
    /// It copies:
    ///
    /// * `place`.
    /// * `employment_income`: `pay` and the lump sum.
    /// * `pensionable_pay`, `insurable_pay` and, in Quebec, `qpip_eligible_pay`: the request's amounts, or `pay`,
    ///   with the lump sum. Each is 0 if the request has the exemption (`cpp_exempt`, `ei_exempt`, `qpip_exempt`
    ///   or `pension_income`).
    /// * `cpp`, `cpp2`, `ei` and `qpip`: the result's.
    /// * `federal_tax`: the result's federal tax on the pay and on the lump sum, with the request's
    ///   `additional_tax`.
    /// * `provincial_tax`: the result's provincial tax on the pay and on the lump sum. In Quebec it is Quebec
    ///   income tax, which has `quebec.additional_tax` in it.
    /// * `pension_contributions`: the request's, with the lump sum's `deductions`.
    /// * `union_dues`.
    /// * `lump_alone`: a lump sum with no regular pay.
    /// * `quebec_income`: `quebec.taxable_pay` with the lump sum, if the request has it.
    ///
    /// What it cannot know, and you must set:
    ///
    /// * Whether the contributions are to a registered pension plan. The request's `pension_contributions` can
    ///   be to an RRSP too, which is not in box 20. Then set `pension_contributions` to the part for the plan.
    /// * Donations, the "Other information" codes, and the boxes, kinds and codes of the RL-1 slip.
    /// * The deductions of a commission with Form TD1X, which the request has for the year: `pension_contributions`
    ///   and `union_dues` are 0.
    ///
    /// Outside Quebec, pay that varies has only the total of its income tax. Then `federal_tax` has all of it and
    /// `provincial_tax` is 0. The T4 slip has only their total. A commission in Quebec with no `pay_periods` has
    /// no Quebec income tax in the result: then `provincial_tax` is 0.
    ///
    /// The payroll tax of the Northwest Territories and Nunavut (`territorial_tax`) is not on these slips. Do not
    /// add a pay with `pension_income`: pension income goes on a T4A slip.
    ///
    /// ```
    /// use payroll_ca::slips::{Year, YearPay};
    /// use payroll_ca::{calculate, Edition, Place, Province, Request};
    ///
    /// let edition = Edition::for_date(2027, 1, 15).unwrap();
    /// let request = Request::salary(Place::Other(Province::ON), 26, 250_000).union_dues(2_500).build();
    /// let result = calculate(edition, &request).unwrap();
    ///
    /// let mut year = Year::new(2027, 26);
    /// year.add(YearPay::from_pay(&request, &result));
    /// let t4 = &year.slips().unwrap().t4[0];
    /// assert_eq!(t4.employment_income, Some(250_000));
    /// assert_eq!(t4.cpp, Some(result.cpp));
    /// assert_eq!(t4.income_tax, result.tax);
    /// assert_eq!(t4.union_dues, Some(2_500));
    /// ```
    pub fn from_pay(request: &Request, result: &PayResult) -> YearPay {
        let quebec = request.place == Place::Quebec;
        let lump = request.lump_sum.map_or(0, |l| l.amount);
        let insurable = request.insurable_pay.unwrap_or(request.pay);
        let with_lump = |exempt: bool, amount: i64| if exempt || request.pension_income { 0 } else { amount + lump };
        let (federal_tax, provincial_tax) = match result.federal_tax {
            Some(federal) => {
                (federal + result.federal_lump_tax.unwrap_or(0), result.provincial_tax.unwrap_or(0) + result.provincial_lump_tax.unwrap_or(0))
            }
            None => (result.tax.unwrap_or(0) + result.lump_tax.unwrap_or(0), 0),
        };
        let form = request.commission.is_some();
        YearPay {
            pensionable_pay: Some(with_lump(request.cpp_exempt, request.pensionable_pay.unwrap_or(request.pay))),
            insurable_pay: Some(with_lump(request.ei_exempt, insurable)),
            qpip_eligible_pay: if quebec { Some(with_lump(request.qpip_exempt, request.qpip_eligible_pay.unwrap_or(insurable))) } else { None },
            federal_tax: federal_tax + request.additional_tax,
            provincial_tax,
            cpp: result.cpp,
            cpp2: result.cpp2,
            ei: result.ei,
            qpip: result.qpip,
            pension_contributions: if form { 0 } else { request.pension_contributions + request.lump_sum.map_or(0, |l| l.deductions) },
            union_dues: if form { 0 } else { request.union_dues },
            lump_alone: request.lump_sum.is_some() && request.pay == 0,
            quebec_income: if quebec { request.quebec.taxable_pay.map(|q| q + lump) } else { None },
            ..YearPay::new(request.place, request.pay + lump)
        }
    }

    setters! {
        /// Pensionable earnings, if not the employment income. Spec: `PI`.
        pensionable_pay = Some;
        /// EI insurable earnings, if not the employment income. Spec: `IE`.
        insurable_pay = Some;
        /// QPIP insurable earnings, if not the EI insurable earnings. Quebec only. Spec: `IP`.
        qpip_eligible_pay = Some;
        /// Federal income tax withheld, with the tax on any bonus. Spec: `fedTax`.
        federal_tax = itself;
        /// Provincial income tax withheld, with the tax on any bonus. Spec: `provTax`.
        provincial_tax = itself;
        /// CPP withheld, or QPP in Quebec. Spec: `C`.
        cpp = itself;
        /// CPP2 withheld, or QPP2 in Quebec. Spec: `C2`.
        cpp2 = itself;
        /// EI premium withheld. Spec: `EI`.
        ei = itself;
        /// QPIP premium withheld. Quebec only. Spec: `QPIP`.
        qpip = itself;
        /// The employee's contributions to a registered pension plan. Spec: `RPP`.
        pension_contributions = itself;
        /// Union dues. Spec: `U1`.
        union_dues = itself;
        /// Donations to registered charities, taken from the pay. Spec: `DONATIONS`.
        donations = itself;
        /// Income for box A of the RL-1 slip, if not the employment income. Quebec only. Spec: `QI`.
        quebec_income = Some;
        /// Days worked in the week by a driver, barber or hairdresser, to estimate the insurable earnings. Spec: `days`.
        days_worked = Some;
    }

    /// This is a bonus or a retroactive increase paid with no regular pay. Spec: `alone`.
    pub fn lump_alone(mut self) -> Self {
        self.lump_alone = true;
        self
    }

    /// An amount for "Other information" of the T4 slip, by code. Spec: `codes`.
    pub fn code(mut self, code: u32, amount: i64) -> Self {
        self.other_information.push((code, amount));
        self
    }

    /// An amount for one of boxes J to W of the RL-1 slip, by letter. Spec: `boxes`.
    pub fn quebec_box(mut self, letter: &str, amount: i64) -> Self {
        self.quebec_boxes.push((letter.to_string(), amount));
        self
    }

    /// An amount for box O of the RL-1 slip, by kind. Spec: `O`.
    pub fn other_income(mut self, kind: &str, amount: i64) -> Self {
        self.other_income.push((kind.to_string(), amount));
        self
    }

    /// An amount for a blank box of the RL-1 slip, by code. Spec: `rl1Codes`.
    pub fn quebec_code(mut self, code: &str, amount: i64) -> Self {
        self.quebec_codes.push((code.to_string(), amount));
        self
    }

    /// A fisher's part of a catch. Spec: `catch`.
    pub fn catch(mut self, catch: Catch) -> Self {
        self.catch = Some(catch);
        self
    }

    /// The codes that a catch sets.
    fn catch_codes(&self) -> Result<Vec<(u32, i64)>, Error> {
        let Some(catch) = self.catch else { return Ok(Vec::new()) };
        let (amounts, share) = match catch {
            Catch::Owner { gross, crew, wages, share } => ([gross, crew, wages, share], share),
            Catch::Crew { gross, share } => ([gross, 0, 0, share], share),
        };
        if amounts.iter().any(|x| *x < 0) {
            return Err(Error::Negative("pays.catch"));
        }
        if 10000 < share {
            return Err(Error::Catch);
        }
        Ok(match catch {
            Catch::Owner { gross, crew, wages, share } => vec![(78, gross), (79, self_employed::fisher(true, gross, crew, wages, share))],
            Catch::Crew { gross, share } => vec![(80, self_employed::fisher(false, gross, 0, 0, share))],
        })
    }

    /// The pay as the rules read it: `readPay` of the oracle.
    fn read(&self, year: i32, work: Option<EmploymentCode>) -> Result<rl1::Pay, Error> {
        let amounts = [
            ("pays.employment_income", Some(self.employment_income)),
            ("pays.pensionable_pay", self.pensionable_pay),
            ("pays.insurable_pay", self.insurable_pay),
            ("pays.qpip_eligible_pay", self.qpip_eligible_pay),
            ("pays.federal_tax", Some(self.federal_tax)),
            ("pays.provincial_tax", Some(self.provincial_tax)),
            ("pays.cpp", Some(self.cpp)),
            ("pays.cpp2", Some(self.cpp2)),
            ("pays.ei", Some(self.ei)),
            ("pays.qpip", Some(self.qpip)),
            ("pays.pension_contributions", Some(self.pension_contributions)),
            ("pays.union_dues", Some(self.union_dues)),
            ("pays.donations", Some(self.donations)),
            ("pays.quebec_income", self.quebec_income),
        ];
        if let Some((k, _)) = amounts.iter().find(|(_, v)| v.is_some_and(|v| v < 0)) {
            return Err(Error::Negative(k));
        }
        // The rules for work abroad are those outside Quebec.
        let place = match (work == Some(EmploymentCode::Abroad), self.place) {
            (true, SlipPlace::UnitedStates | SlipPlace::OtherCountry) => Place::Other(Province::ON),
            (false, SlipPlace::Canada(place)) => place,
            _ => return Err(Error::Abroad),
        };
        let fish = self.catch_codes()?;
        if self.catch.is_some() && work != Some(EmploymentCode::Fisher) {
            return Err(Error::Catch);
        }
        let mut codes = self.other_information.clone();
        for (c, x) in &codes {
            if !t4::CODES.contains(c) {
                return Err(Error::UnknownCode(*c));
            }
            if *x < 0 {
                return Err(Error::Negative("pays.other_information"));
            }
        }
        codes.extend(fish);
        let week = match self.days_worked {
            None => None,
            Some(d) => {
                if !(0..=7).contains(&d) || !matches!(work, Some(EmploymentCode::Driver | EmploymentCode::Barber)) || self.insurable_pay.is_some() {
                    return Err(Error::DaysWorked);
                }
                let Some(e) = pier::edition_of(year) else { return Err(Error::NoEdition) };
                Some(self_employed::week(e.ei.max_insurable, d))
            }
        };
        // A fisher's insurable earnings are the amounts in codes 79 and 80.
        let net: i64 = codes.iter().filter(|c| c.0 == 79 || c.0 == 80).map(|c| c.1).sum();
        let quebec = place == Place::Quebec;
        if !quebec {
            let given = [
                ("pays.qpip_eligible_pay", self.qpip_eligible_pay.is_some()),
                ("pays.qpip", self.qpip != 0),
                ("pays.quebec_income", self.quebec_income.is_some()),
                ("pays.quebec_boxes", !self.quebec_boxes.is_empty()),
                ("pays.other_income", !self.other_income.is_empty()),
                ("pays.quebec_codes", !self.quebec_codes.is_empty()),
            ];
            if let Some((k, _)) = given.iter().find(|g| g.1) {
                return Err(Error::QuebecOnlyField(k));
            }
        }
        let income = self.employment_income;
        let ie = self.insurable_pay.unwrap_or(week.unwrap_or(if work == Some(EmploymentCode::Fisher) { net } else { income }));
        let pi = self.pensionable_pay.unwrap_or(income);
        let ip = if quebec { self.qpip_eligible_pay.unwrap_or(ie) } else { 0 };
        Ok(rl1::Pay {
            pay: t4::Pay {
                place,
                income,
                pi,
                ie,
                ip,
                tax: self.federal_tax + if quebec { 0 } else { self.provincial_tax },
                c: self.cpp,
                c2: self.cpp2,
                ei: self.ei,
                qpip: self.qpip,
                rpp: self.pension_contributions,
                dues: self.union_dues,
                donations: self.donations,
                alone: self.lump_alone,
                pensionable: 0 < pi,
                insurable: 0 < ie,
                eligible: 0 < ip,
                codes,
            },
            income_a: self.quebec_income.unwrap_or(income),
            quebec_tax: if quebec { self.provincial_tax } else { 0 },
            boxes: names(&self.quebec_boxes, &rl1::BOX_NAMES, "pays.quebec_boxes")?,
            other_income: names(&self.other_income, &rl1::KINDS, "pays.other_income")?,
            quebec_codes: names(&self.quebec_codes, &rl1::CODE_NAMES, "pays.quebec_codes")?,
        })
    }
}

/// The amounts under the names of the RL-1 slip, if every name is one of them.
fn names(given: &[(String, i64)], known: &[&'static str], field: &'static str) -> Result<Vec<(&'static str, i64)>, Error> {
    given
        .iter()
        .map(|(k, x)| match known.iter().find(|n| *n == k) {
            None => Err(Error::UnknownName(field)),
            Some(_) if *x < 0 => Err(Error::Negative(field)),
            Some(n) => Ok((*n, *x)),
        })
        .collect()
}

/// What one employer paid one employee in a calendar year. Money is in cents.
///
/// [`Year::new`] starts one, [`Year::add`] adds a pay, and the methods with the names of the fields set the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "a year does nothing until `slips`"]
pub struct Year {
    /// The calendar year. Spec: `year`.
    pub year: i32,
    /// Pay periods in the year. Spec: `P`.
    pub pay_periods: i64,
    /// Months in the year for which CPP is required. It stays 12 for an employee hired or let go during the year.
    /// Spec: `PM`.
    pub pensionable_months: i64,
    /// The employer's EI multiple in parts per 10,000: 14000 unless the employer has a reduced rate. Spec: `ER`.
    pub ei_multiple: i64,
    /// Every pay, in order. Spec: `pays`.
    pub pays: Vec<YearPay>,
    /// The employer's pension plans, with the employee's year in each, for box 52. Spec: `plans`.
    pub plans: Vec<Plan>,
    /// Whether the employee died in the year. Then there is no box 52. Spec: `died`.
    pub died: bool,
    /// Whether the employee filed form CPT30, or has work in types C to O of form CPT20. Then box 28 has no mark
    /// for CPP. Spec: `CPT30`.
    pub cpp_election_filed: bool,
    /// Box 45, dental benefits offered on December 31: 1 none, 2 the employee, 3 the employee, spouse and
    /// children, 4 the employee and spouse, 5 the employee and children. Spec: `dental`.
    pub dental_benefits_code: Option<i64>,
    /// Box 29, the employment code. Spec: `work`.
    pub employment_code: Option<EmploymentCode>,
    /// The employee's earnings for the limit on the pension adjustment, if not the total of box 14. Only with
    /// `plans`. Spec: `compensation`.
    pub compensation: Option<i64>,
}

impl Year {
    /// A calendar year with `pay_periods` pay periods, and no pays yet.
    pub fn new(year: i32, pay_periods: i64) -> Year {
        Year {
            year,
            pay_periods,
            pensionable_months: 12,
            ei_multiple: EI_MULTIPLE,
            pays: Vec::new(),
            plans: Vec::new(),
            died: false,
            cpp_election_filed: false,
            dental_benefits_code: None,
            employment_code: None,
            compensation: None,
        }
    }

    /// Adds the next pay of the year. Spec: `pays`.
    pub fn add(&mut self, pay: YearPay) -> &mut Year {
        self.pays.push(pay);
        self
    }

    setters! {
        /// Months in the year for which CPP is required, if not 12. Spec: `PM`.
        pensionable_months = itself;
        /// The employer's EI multiple in parts per 10,000, for an employer with a reduced rate. Spec: `ER`.
        ei_multiple = itself;
        /// Box 45, dental benefits offered on December 31, from 1 to 5. Spec: `dental`.
        dental_benefits_code = Some;
        /// The employee's earnings for the limit on the pension adjustment, if not the total of box 14. Spec: `compensation`.
        compensation = Some;
    }

    /// The employer's pension plans, with the employee's year in each, for box 52. Spec: `plans`.
    pub fn plans(mut self, plans: impl Into<Vec<Plan>>) -> Self {
        self.plans = plans.into();
        self
    }

    /// The employee died in the year. Spec: `died`.
    pub fn died(mut self) -> Self {
        self.died = true;
        self
    }

    /// The employee filed form CPT30, or has work in types C to O of form CPT20. Spec: `CPT30`.
    pub fn cpp_election_filed(mut self) -> Self {
        self.cpp_election_filed = true;
        self
    }

    /// Box 29, the employment code. Spec: `work`.
    pub fn employment_code(mut self, code: EmploymentCode) -> Self {
        self.employment_code = Some(code);
        self
    }

    /// The slips of the year, and the CRA's review of them.
    pub fn slips(&self) -> Result<Slips, Error> {
        let amounts = [
            ("pay_periods", Some(self.pay_periods)),
            ("pensionable_months", Some(self.pensionable_months)),
            ("ei_multiple", Some(self.ei_multiple)),
            ("compensation", self.compensation),
        ];
        if let Some((k, _)) = amounts.iter().find(|(_, v)| v.is_some_and(|v| v < 0)) {
            return Err(Error::Negative(k));
        }
        if self.dental_benefits_code.is_some_and(|d| !(1..=5).contains(&d)) {
            return Err(Error::Dental);
        }
        let pays = self.pays.iter().map(|x| x.read(self.year, self.employment_code)).collect::<Result<Vec<rl1::Pay>, Error>>()?;
        // With work abroad, there is a request for the United States and another for the other countries.
        if self.pays.iter().any(|x| x.place != self.pays[0].place) && self.employment_code == Some(EmploymentCode::Abroad) {
            return Err(Error::Abroad);
        }
        for plan in &self.plans {
            let amounts = match *plan {
                Plan::MoneyPurchase { contributions, forfeitures, surplus } => [contributions, forfeitures, surplus],
                Plan::ProfitSharing { contributions, forfeitures, paid_out } => [contributions, forfeitures, paid_out],
                Plan::DefinedBenefit { benefit, offset } => [benefit, offset, 0],
            };
            if amounts.iter().any(|x| *x < 0) {
                return Err(Error::Negative("plans"));
            }
        }
        let work = self.employment_code.map(EmploymentCode::code);
        let (slips, check) = t4::calculate(&t4::Year {
            year: self.year,
            p: self.pay_periods,
            pm: self.pensionable_months,
            er: self.ei_multiple,
            pays: pays.iter().map(|x| x.pay.clone()).collect(),
            kept: self.cpp_election_filed,
            plans: self.plans.clone(),
            died: self.died,
            work,
            dental: self.dental_benefits_code,
        })?;
        let rl1 = match work {
            Some(w) if self_employed::NOT_EMPLOYEES.contains(&w) => rl1::worker(self.year, w, &pays)?,
            _ => rl1::calculate(self.year, &pays)?,
        };
        if self.plans.is_empty() && self.compensation.is_some() {
            return Err(Error::Compensation);
        }
        let pension_limits = match (pension::money_purchase_limit(self.year), pension::benefit_limit(self.year)) {
            (Some(mp), Some(limit)) if !self.plans.is_empty() && !self.died => {
                let earnings = self.compensation.unwrap_or(slips.iter().map(|s| s.box14.unwrap_or(0)).sum());
                let l = pension::limits(mp, limit, earnings, &self.plans);
                Some(PensionLimits {
                    maximum: l.most,
                    excess: l.over,
                    profit_sharing_maximum: l.profit_sharing_most,
                    profit_sharing_excess: l.profit_sharing_over,
                })
            }
            _ => None,
        };
        // With work abroad every pay has the same place, which box 10 shows.
        let abroad = if self.employment_code == Some(EmploymentCode::Abroad) { self.pays.first().map(|x| x.place) } else { None };
        Ok(Slips {
            t4: slips.into_iter().map(|s| T4::of(s, abroad, self.employment_code)).collect(),
            rl1: rl1.map(Rl1::of),
            review: Review::of(check),
            pension_limits,
        })
    }
}

/// The slips of one employee's year.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slips {
    /// One T4 slip for each province of employment, in the order that the provinces first have a pay. Spec: `slips`.
    pub t4: Vec<T4>,
    /// The RL-1 slip, if there was a pay in Quebec. A worker who is not an employee has one only with fees that had
    /// Quebec income tax withheld, or commissions. Spec: `rl1`.
    pub rl1: Option<Rl1>,
    /// The CRA's yearly check of the slips together. For the pays in Quebec it is for EI only. Spec: `check`.
    pub review: Review,
    /// The limits on the pension adjustment. With `plans`, unless the employee died. Spec: `pension`.
    pub pension_limits: Option<PensionLimits>,
}

/// The limits on the pension adjustment. The CRA can revoke the registration of a plan that goes over them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PensionLimits {
    /// The lesser of the money purchase limit and 18% of earnings. Spec: `most`.
    pub maximum: i64,
    /// How far the pension adjustment is over `maximum`. Spec: `over`.
    pub excess: i64,
    /// The lesser of half the money purchase limit and 18% of earnings. Spec: `profitSharingMost`.
    pub profit_sharing_maximum: i64,
    /// How far the credits of the deferred profit sharing plans are over `profit_sharing_maximum`. Spec: `profitSharingOver`.
    pub profit_sharing_excess: i64,
}

/// A T4 slip. A box that is `None` is blank. Money is in cents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct T4 {
    /// Box 10, the province of employment. Spec: `box10`.
    pub place: SlipPlace,
    /// Box 14, employment income. Spec: `box14`.
    pub employment_income: Option<i64>,
    /// Box 16, the employee's CPP contributions. Spec: `box16`.
    pub cpp: Option<i64>,
    /// Box 16A, the employee's CPP2 contributions. Spec: `box16A`.
    pub cpp2: Option<i64>,
    /// Box 17, the employee's QPP contributions. Spec: `box17`.
    pub qpp: Option<i64>,
    /// Box 17A, the employee's QPP2 contributions. Spec: `box17A`.
    pub qpp2: Option<i64>,
    /// Box 18, the employee's EI premiums. Spec: `box18`.
    pub ei: Option<i64>,
    /// Box 20, contributions to a registered pension plan. Spec: `box20`.
    pub pension_contributions: Option<i64>,
    /// Box 22, income tax deducted, without Quebec's. Spec: `box22`.
    pub income_tax: Option<i64>,
    /// Box 24, EI insurable earnings, up to the maximum. Spec: `box24`.
    pub insurable_earnings: i64,
    /// Box 26, CPP or QPP pensionable earnings, up to the second maximum. Spec: `box26`.
    pub pensionable_earnings: i64,
    /// Box 28, the mark for CPP or QPP: no pay was subject to it. Spec: `box28`.
    pub cpp_exempt: bool,
    /// Box 28, the mark for EI. Spec: `box28`.
    pub ei_exempt: bool,
    /// Box 28, the mark for QPIP. Spec: `box28`.
    pub qpip_exempt: bool,
    /// Box 29, the employment code. Spec: `box29`.
    pub employment_code: Option<EmploymentCode>,
    /// Box 44, union dues. Spec: `box44`.
    pub union_dues: Option<i64>,
    /// Box 45, dental benefits offered, from 1 to 5. Spec: `box45`.
    pub dental_benefits_code: Option<i64>,
    /// Box 46, donations. Spec: `box46`.
    pub donations: Option<i64>,
    /// Box 52, the pension adjustment: this slip's share, in whole dollars. Spec: `box52`.
    pub pension_adjustment: Option<i64>,
    /// Box 55, the employee's QPIP premiums. Spec: `box55`.
    pub qpip: Option<i64>,
    /// Box 56, QPIP insurable earnings. Blank if the same as box 14 or over the maximum. Spec: `box56`.
    pub qpip_insurable_earnings: Option<i64>,
    /// The amounts under "Other information", by code, in rising order. Spec: `codes`.
    pub other_information: Vec<(u32, i64)>,
}

impl T4 {
    fn of(s: t4::Slip, abroad: Option<SlipPlace>, work: Option<EmploymentCode>) -> T4 {
        T4 {
            place: abroad.unwrap_or(SlipPlace::Canada(s.box10)),
            employment_income: s.box14,
            cpp: s.box16,
            cpp2: s.box16a,
            qpp: s.box17,
            qpp2: s.box17a,
            ei: s.box18,
            pension_contributions: s.box20,
            income_tax: s.box22,
            insurable_earnings: s.box24,
            pensionable_earnings: s.box26,
            cpp_exempt: s.exempt.cpp,
            ei_exempt: s.exempt.ei,
            qpip_exempt: s.exempt.qpip,
            employment_code: s.box29.and(work),
            union_dues: s.box44,
            dental_benefits_code: s.box45,
            donations: s.box46,
            pension_adjustment: s.box52,
            qpip: s.box55,
            qpip_insurable_earnings: s.box56,
            other_information: s.other,
        }
    }

    /// The amount under "Other information" for a code, such as 40 for other taxable benefits. `None` if the slip
    /// does not have the code. Spec: `codes`.
    pub fn code(&self, code: u32) -> Option<i64> {
        self.other_information.iter().find(|c| c.0 == code).map(|c| c.1)
    }
}

/// An RL-1 slip. A box that is `None` is blank. Money is in cents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rl1 {
    /// Box A, employment income. Spec: `boxA`.
    pub employment_income: Option<i64>,
    /// Box B.A, the employee's QPP contributions. Spec: `boxBA`.
    pub qpp: Option<i64>,
    /// Box B.B, the employee's QPP2 contributions. The guide says to leave it blank if the employee did not reach
    /// the maximum of box B.A. This has what was withheld. Spec: `boxBB`.
    pub qpp2: Option<i64>,
    /// Box C, the employee's EI premiums. Spec: `boxC`.
    pub ei: Option<i64>,
    /// Box D, contributions to a registered pension plan. Spec: `boxD`.
    pub pension_contributions: Option<i64>,
    /// Box E, Quebec income tax withheld. Spec: `boxE`.
    pub income_tax: Option<i64>,
    /// Box F, union dues. Spec: `boxF`.
    pub union_dues: Option<i64>,
    /// Box G, pensionable earnings, up to the first QPP maximum, or the second if box B.B has an amount. Spec: `boxG`.
    pub pensionable_earnings: i64,
    /// Box H, the employee's QPIP premiums. Spec: `boxH`.
    pub qpip: Option<i64>,
    /// Box I, QPIP insurable earnings, up to the maximum. Spec: `boxI`.
    pub qpip_insurable_earnings: i64,
    /// Box N, donations. Spec: `boxN`.
    pub donations: Option<i64>,
    /// Box O, other income. Spec: `boxO`.
    pub other_income: Option<i64>,
    /// The code for box O: the kind of income, or `"RZ"` for more than one kind. Spec: `codeO`.
    pub other_income_code: Option<&'static str>,
    /// Boxes J to W that have an amount, by letter: J, K, L, M, P, Q, R, S, T, V and W. Spec: `boxJ`, `boxK`, `boxL`,
    /// `boxM`, `boxP`, `boxQ`, `boxR`, `boxS`, `boxT`, `boxV` or `boxW`.
    pub lettered_boxes: Vec<(&'static str, i64)>,
    /// The amounts for the blank boxes, by code. Four fit on one slip. `B-1`, `B-2` and `G-2` have the CPP, the
    /// CPP2 and the pensionable earnings on the T4 slips of the other provinces. With more than one kind of
    /// income in box O, each has a code that starts with `RZ-`. Spec: `codes`.
    pub blank_box_codes: Vec<(&'static str, i64)>,
}

impl Rl1 {
    fn of(s: rl1::Slip) -> Rl1 {
        Rl1 {
            employment_income: s.a,
            qpp: s.ba,
            qpp2: s.bb,
            ei: s.c,
            pension_contributions: s.d,
            income_tax: s.e,
            union_dues: s.f,
            pensionable_earnings: s.g,
            qpip: s.h,
            qpip_insurable_earnings: s.i,
            donations: s.n,
            other_income: s.o,
            other_income_code: s.code_o,
            lettered_boxes: s.boxes,
            blank_box_codes: s.codes,
        }
    }

    /// The amount in one of boxes J to W, by letter, such as `"J"` for a private health services plan. `None` if
    /// the box is blank. Spec: `boxJ` to `boxW`.
    pub fn lettered_box(&self, letter: &str) -> Option<i64> {
        self.lettered_boxes.iter().find(|b| b.0 == letter).map(|b| b.1)
    }

    /// The amount of one kind of income in box O, such as `"RJ"` for a retiring allowance. `None` if the slip has
    /// none of that kind. Spec: `boxO` with `codeO`, or the code `RZ-` with the kind.
    pub fn box_o(&self, kind: &str) -> Option<i64> {
        t4::filled(rl1::kind(self.other_income_code, self.other_income, &self.blank_box_codes, kind))
    }

    /// The amount for a blank box, by code, such as `"A-1"`. `None` if the slip does not have the code.
    /// Spec: `codes`.
    pub fn code(&self, code: &str) -> Option<i64> {
        self.blank_box_codes.iter().find(|c| c.0 == code).map(|c| c.1)
    }
}
