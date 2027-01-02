//! The amounts of one edition of T4127 and TP-1015.F.
//!
//! Money is in cents. Rates are in basis points unless a field says otherwise.

/// A province or territory outside Quebec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Province {
    AB,
    BC,
    MB,
    NB,
    NL,
    NS,
    NT,
    NU,
    ON,
    PE,
    SK,
    YT,
}

impl Province {
    /// Every province and territory outside Quebec, in the order of the tables.
    pub const ALL: [Province; 12] = [
        Province::AB,
        Province::BC,
        Province::MB,
        Province::NB,
        Province::NL,
        Province::NS,
        Province::NT,
        Province::NU,
        Province::ON,
        Province::PE,
        Province::SK,
        Province::YT,
    ];

    /// The two-letter code, such as `"ON"`.
    pub const fn code(self) -> &'static str {
        match self {
            Province::AB => "AB",
            Province::BC => "BC",
            Province::MB => "MB",
            Province::NB => "NB",
            Province::NL => "NL",
            Province::NS => "NS",
            Province::NT => "NT",
            Province::NU => "NU",
            Province::ON => "ON",
            Province::PE => "PE",
            Province::SK => "SK",
            Province::YT => "YT",
        }
    }

    /// The province with this two-letter code. Quebec is not one: see [`crate::Place`].
    pub fn from_code(code: &str) -> Option<Province> {
        Province::ALL.into_iter().find(|p| p.code() == code)
    }
}

/// One row of T4127 Table 8.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bracket {
    /// Where the bracket starts. The table's [`Boundary`] says whether income of exactly this amount is in this
    /// bracket or in the one below.
    pub threshold: i64,
    /// `R` or `V`.
    pub rate: i64,
    /// `K` or `KP`, as published.
    pub k: i64,
}

/// Which bracket has the income that is exactly at a threshold. T4127 and TP-1015.F differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boundary {
    /// The higher bracket, in T4127's federal and provincial tables: "for income under $58,523, the tax rate is
    /// 14%" and "for income of $258,482 and over, the tax rate is 33%" (122nd edition).
    StartsBracket,
    /// The lower bracket, in Quebec's table. TP-1015.F: "More than $54,345, but not more than $108,680".
    EndsBracket,
}

impl Boundary {
    /// Whether income `a` is in a bracket below the threshold `t`.
    pub(crate) fn below(self, t: i64, a: i64) -> bool {
        match self {
            Boundary::StartsBracket => a < t,
            Boundary::EndsBracket => a <= t,
        }
    }
}

/// A rate table in rising order, and which bracket has the income at a threshold. The first bracket's threshold is
/// not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table(pub &'static [Bracket], pub Boundary);

impl Table {
    /// The first bracket, which has the lowest rate.
    pub fn first(&self) -> Bracket {
        self.0[0]
    }
}

/// Federal amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FederalParams {
    /// Table 8.1.
    pub brackets: Table,
    /// Basic personal amount `BPAF`: the full amount.
    pub bpa_max: i64,
    /// `BPAF` after the full reduction.
    pub bpa_min: i64,
    /// Net income where the `BPAF` reduction starts.
    pub bpa_start: i64,
    /// Net income where the `BPAF` reduction ends.
    pub bpa_end: i64,
    /// Canada employment amount `CEA`.
    pub cea: i64,
}

/// Canada Pension Plan amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CppParams {
    /// Year's maximum pensionable earnings `YMPE`.
    pub ympe: i64,
    /// Annual basic exemption.
    pub exemption: i64,
    /// Total employee rate: base plus first additional.
    pub rate: i64,
    /// Base rate.
    pub base_rate: i64,
    /// Maximum total contribution.
    pub max_total: i64,
    /// Maximum base contribution.
    pub max_base: i64,
    /// Year's additional maximum pensionable earnings `YAMPE`.
    pub yampe: i64,
    /// CPP2 rate.
    pub rate2: i64,
    /// Maximum CPP2 contribution.
    pub max2: i64,
    /// Whether a positive contribution is at least one cent. TP-1015.F says so for QPP.
    pub min_cent: bool,
}

/// Employment Insurance amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EiParams {
    /// Maximum insurable earnings.
    pub max_insurable: i64,
    /// Employee rate.
    pub rate: i64,
    /// Maximum employee premium.
    pub max_premium: i64,
    /// Whether a positive premium is at least one cent.
    pub min_cent: bool,
}

/// Quebec's health services fund, from TP-1015.F section 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HsfParams {
    /// Total payroll from which the rate no longer rises.
    pub upper: i64,
    /// The constant in `W`, in ten-thousandths of a percent.
    pub base: i64,
    /// The factor of `S` in `W`, in ten-thousandths of a percent.
    pub slope: i64,
    /// The constant for the primary and manufacturing sectors.
    pub primary_base: i64,
    /// The factor for the primary and manufacturing sectors.
    pub primary_slope: i64,
    /// Rate for public sector employers, in hundredths of a percent.
    pub public_rate: i64,
}

/// What differs for an employee in Quebec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuebecParams {
    /// QPP total employee rate: base plus first additional.
    pub qpp_rate: i64,
    /// QPP base rate.
    pub qpp_base_rate: i64,
    /// Maximum total QPP contribution.
    pub qpp_max_total: i64,
    /// Maximum base QPP contribution.
    pub qpp_max_base: i64,
    /// EI employee rate in Quebec.
    pub ei_rate: i64,
    /// Maximum EI premium in Quebec.
    pub ei_max_premium: i64,
    /// QPIP maximum insurable earnings.
    pub qpip_max_insurable: i64,
    /// QPIP employee rate, in parts per 100,000.
    pub qpip_rate: i64,
    /// Maximum QPIP employee premium.
    pub qpip_max_premium: i64,
    /// QPIP employer rate, in parts per 100,000.
    pub qpip_employer_rate: i64,
    /// Maximum QPIP employer premium.
    pub qpip_employer_max: i64,
    /// The employer's contribution to the health services fund.
    pub hsf: HsfParams,
    /// Federal tax abatement for Quebec, in parts per 1,000.
    pub abatement: i64,
    /// Quebec income tax: thresholds, rates `T` and constants `K`.
    pub brackets: Table,
    /// Basic personal amount, for an employee with no TP-1015.3-V.
    pub basic_amount: i64,
    /// Maximum deduction for workers for the year.
    pub workers_max: i64,
    /// Whether pay that varies limits the deduction for workers to the year's share so far.
    pub workers_by_period: bool,
}

/// What a province adds on top of the shared `T4` formula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvRule {
    /// No surtax, premium, reduction or extra credit.
    Plain,
    /// Alberta: the supplemental tax credit `K5P`.
    Alberta {
        /// What `K1P + K2P` must pass before the credit starts.
        credit_floor: i64,
        /// The top of the rate, which T4127 prints as a fraction.
        rate_num: i64,
        /// The bottom of the rate.
        rate_den: i64,
    },
    /// Yukon: the Canada employment credit `K4P`.
    Yukon,
    /// Ontario: the surtax, the tax reduction and the health premium.
    Ontario {
        /// The first surtax threshold on `T4`.
        surtax1: i64,
        /// The second surtax threshold on `T4`.
        surtax2: i64,
        /// The tax reduction base `S2`.
        reduction_base: i64,
        /// What each dependant adds to the reduction.
        dependant: i64,
    },
    /// British Columbia: the tax reduction.
    Bc {
        /// The tax reduction `S2`.
        reduction_base: i64,
        /// The income where it starts to shrink.
        reduction_start: i64,
        /// The income where it reaches zero.
        reduction_end: i64,
        /// The rate at which it shrinks.
        reduction_rate: i64,
    },
}

/// How a province's basic personal amount depends on net income.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimRule {
    /// The same amount at every income.
    Fixed,
    /// Yukon: the federal `BPAF`.
    Federal,
    /// The amount falls in a straight line from the basic amount to `floor`.
    Slide {
        /// The amount at `stop` and above.
        floor: i64,
        /// Net income where the amount starts to fall.
        start: i64,
        /// Net income where it reaches `floor`.
        stop: i64,
    },
}

/// One province's amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvinceParams {
    /// The province's rate table.
    pub brackets: Table,
    /// Basic personal amount, before any reduction for income.
    pub basic_amount: i64,
    /// The province's own surtax, premium, reduction or credit.
    pub rule: ProvRule,
    /// How the basic personal amount depends on income.
    pub claim: ClaimRule,
}

/// Everything in one edition of T4127, with Quebec's amounts from TP-1015.F.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edition {
    /// The edition's name, such as `"2027-01"`.
    pub id: &'static str,
    /// The date the edition takes effect: year, month, day.
    pub effective: (i32, u32, u32),
    /// Whether the CPP and EI credits are on at least the year-to-date contributions.
    pub credit_floor: bool,
    /// Federal amounts.
    pub fed: FederalParams,
    /// Canada Pension Plan amounts.
    pub cpp: CppParams,
    /// Employment Insurance amounts.
    pub ei: EiParams,
    /// Quebec's amounts.
    pub quebec: QuebecParams,
    /// Each province's amounts, in the order of [`Province::ALL`].
    pub provinces: [ProvinceParams; 12],
}

impl Edition {
    /// A province's amounts.
    pub fn prov(&self, p: Province) -> &ProvinceParams {
        &self.provinces[p as usize]
    }

    /// The edition in force on a date, if one is on file.
    ///
    /// A date is only served by an edition of the same year, so a year with no edition gives
    /// `None` and not the amounts of an earlier year.
    pub fn for_date(year: i32, month: u32, day: u32) -> Option<&'static Edition> {
        crate::data::EDITIONS.iter().rev().find(|e| e.effective <= (year, month, day) && e.effective.0 == year)
    }

    /// The edition with this name, such as `"2027-01"`.
    pub fn named(id: &str) -> Option<&'static Edition> {
        crate::data::EDITIONS.iter().find(|e| e.id == id)
    }
}
