//! Canadian payroll deductions. You give it one pay. It tells you what to withhold and what the employer owes.
//! After the year, it fills in the T4 and RL-1 slips.
//!
//! The crate follows the published formulas of the Canada Revenue Agency (guide T4127) and Revenu Québec
//! (guide TP-1015.F). It covers every province and territory, for pay dates from January 2024 to December 2027.
//!
//! # A first pay
//!
//! Find the edition for the pay date. Then build a request and call `calculate`.
//!
//! ```
//! use payroll_ca::{Edition, Place, Province, Request};
//!
//! let edition = Edition::for_date(2027, 3, 12).expect("no edition for that date");
//!
//! // $2,500.00 every two weeks in Ontario, with $25.00 of union dues.
//! let pay = Request::salary(Place::Other(Province::ON), 26, 250_000)
//!     .union_dues(2_500)
//!     .calculate(edition)
//!     .expect("refused");
//!
//! assert_eq!(pay.federal_tax, Some(23_176));
//! assert_eq!(pay.provincial_tax, Some(12_711));
//! assert_eq!(pay.cpp, 13_601);
//! assert_eq!(pay.ei, 4_100);
//! assert_eq!(pay.net_pay, Some(193_912));
//! ```
//!
//! Money is in integer cents, so `250_000` is $2,500.00. The crate has no floating point.
//!
//! # What you get back
//!
//! A [`PayResult`] has the employee's side and the employer's side of one pay.
//!
//! * Income tax, with its federal and provincial parts. In Quebec the provincial part is Quebec income tax.
//! * CPP or QPP, the second contribution, EI and QPIP.
//! * The employer's share of each of those.
//! * Take-home pay.
//! * Workers' compensation and Quebec's health services fund, when you give the employer's figures.
//!
//! The builder also handles bonuses, retroactive increases, commissions and pay that changes from one period to
//! the next. [`RequestBuilder`] lists everything that a request can have.
//!
//! # After the year
//!
//! Keep the request and the result of each pay. The year-end modules take it from there.
//!
//! | Module | What it does |
//! |---|---|
//! | [`slips`] | T4 and RL-1 slips for one employee's year |
//! | [`review`] | The CRA's yearly review of the CPP and EI on a slip |
//! | [`summary`] | The T4 Summary and the RL-1 summary |
//! | [`payroll_tax`] | Yearly payroll taxes on employers, and the territorial payroll tax for a year |
//! | [`clergy`] | The clergy residence deduction |
//! | [`pension`] | Past service pension adjustments |
//!
//! # Where to go next
//!
//! | Page | Read it for |
//! |---|---|
//! | [`limits`] | What the crate assumes, what it leaves to you and what it refuses. Read this one first |
//! | [`guide`] | An example for each kind of pay |
//! | [`quebec`] | How Quebec's rules differ from those of the rest of Canada |
//! | [`field_reference`] | Every field, with its symbol in T4127 or TP-1015.F |
//!
//! The crate does arithmetic. It does not replace a payroll professional.
//!
//! # Where the rules come from
//!
//! The rules were first written in Lean 4, in [lean-payroll-ca](https://github.com/amacgregor/lean-payroll-ca).
//! That project proves properties of the rules and checks them against the governments' calculators. This crate is
//! a port of the version in [`SPEC_VERSION`], and its tests run that version's cases.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod arith;
mod builder;
pub mod clergy;
pub mod data;
mod params;
mod payroll;
pub mod payroll_tax;
pub mod pension;
pub mod review;
mod rules;
pub mod slips;
pub mod summary;

pub use arith::round_div;
pub use builder::RequestBuilder;
pub use params::*;
pub use payroll::*;
pub use rules::employer::{Relief, Sector};
pub use rules::extras::Extras;

/// The `specVersion` of lean-payroll-ca that this crate follows.
pub const SPEC_VERSION: &str = data::SPEC_VERSION;

#[doc = "An example for each kind of pay."]
#[doc = ""]
// The same links, for these pages as rustdoc shows them. The first definition wins.
#[doc = "[quebec-page]: crate::quebec"]
#[doc = "[limits-page]: crate::limits"]
#[doc = "[error-type]: crate::Error"]
#[doc = ""]
#[doc = include_str!("../docs/guide.md")]
pub mod guide {}

#[doc = "What the crate assumes, what it leaves to you and what it refuses."]
#[doc = ""]
#[doc = include_str!("../docs/limits.md")]
pub mod limits {}

#[doc = "How Quebec's rules differ from those of the rest of Canada."]
#[doc = ""]
// The same links, for these pages as rustdoc shows them. The first definition wins.
#[doc = "[field-reference-page]: crate::field_reference"]
#[doc = ""]
#[doc = include_str!("../docs/quebec.md")]
pub mod quebec {}

#[doc = "Every field, with its symbol in T4127 or TP-1015.F."]
#[doc = ""]
#[doc = include_str!("../docs/field-reference.md")]
pub mod field_reference {}

/// Compiles the examples in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
