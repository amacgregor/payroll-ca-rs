//! Canadian payroll deductions by the published formulas of T4127 and TP-1015.F.
//!
//! Money is in integer cents. There is no floating point.
//!
//! The rules are those of [lean-payroll-ca](https://github.com/amacgregor/lean-payroll-ca) at
//! [`SPEC_VERSION`].
//!
//! ```
//! use payroll_ca::{Edition, Place, Province, Request};
//!
//! let edition = Edition::for_date(2027, 3, 12).expect("no edition for that date");
//! let pay = Request::salary(Place::Other(Province::ON), 26, 250_000)
//!     .union_dues(2_500)
//!     .calculate(edition)
//!     .expect("refused");
//! assert!(pay.net_pay.unwrap() < 250_000);
//! ```
//!
//! * [`guide`] has an example for each kind of pay.
//! * [`field_reference`] has every field with its symbol in T4127 or TP-1015.F.
//! * [`RequestBuilder`] lists what a request can have, and [`PayResult`] what comes back.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod arith;
mod builder;
pub mod data;
mod params;
mod payroll;
mod rules;

pub use arith::round_div;
pub use builder::RequestBuilder;
pub use params::*;
pub use payroll::*;
pub use rules::employer::{Relief, Sector};
pub use rules::extras::Extras;

/// The `specVersion` of lean-payroll-ca that this crate follows.
pub const SPEC_VERSION: &str = data::SPEC_VERSION;

#[doc = include_str!("../docs/guide.md")]
pub mod guide {}

#[doc = include_str!("../docs/field-reference.md")]
pub mod field_reference {}

/// Compiles the examples in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
