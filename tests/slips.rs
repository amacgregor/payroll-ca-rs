//! Every case of `t4.jsonl`: the T4 and RL-1 slips of a year of pays must match `expected`, and `t4-errors.jsonl`
//! must be refused. Then years of pays from this crate's own calculation, through `YearPay::from_pay`.

mod common;
mod year_end;

use payroll_ca::pension::Plan;
use payroll_ca::review::Review;
use payroll_ca::slips::{Catch, EmploymentCode, SlipPlace, Slips, Year, YearPay};
use payroll_ca::{calculate, Edition, Error, PayResult, Place, Province, Request, RequestBuilder};
use year_end::slips::run;

#[test]
fn t4() {
    assert_eq!(year_end::check_cases("t4.jsonl", run), 511);
}

#[test]
fn t4_errors() {
    let tally = year_end::check_errors("t4-errors.jsonl", run);
    // The adapter refuses only what the types rule out: a missing argument of a constructor, a value of the wrong
    // type, a field, plan or kind of catch that does not exist, a code that is not a number, an employment code
    // that has no name, and `"boxes": {}` outside Quebec, which is the same as no boxes.
    assert_eq!((tally.by_library, tally.by_adapter), (53, 34));
}

const ON: Place = Place::Other(Province::ON);

/// Each refusal has its own variant.
#[test]
fn refusals() {
    let year = |pay: YearPay| {
        let mut y = Year::new(2027, 26);
        y.add(pay);
        y
    };
    let slips = |pay: YearPay| year(pay).slips().map(|_| ());
    assert_eq!(Year::new(2027, 26).slips(), Err(Error::NoPays));
    assert_eq!(Year { year: 2023, ..year(YearPay::new(ON, 1)) }.slips(), Err(Error::NoEdition));
    assert_eq!(Year { pay_periods: 0, ..year(YearPay::new(ON, 1)) }.slips(), Err(Error::PayPeriods));
    assert_eq!(year(YearPay::new(ON, 1)).pensionable_months(13).slips(), Err(Error::PensionableMonths));
    assert_eq!(year(YearPay::new(ON, 1)).pensionable_months(0).slips(), Err(Error::PensionableEarnings));
    assert_eq!(year(YearPay::new(ON, 1)).dental_benefits_code(6).slips(), Err(Error::Dental));
    assert_eq!(year(YearPay::new(ON, 1)).compensation(5_000_000).slips(), Err(Error::Compensation));
    assert_eq!(slips(YearPay::new(ON, -1)), Err(Error::Negative("pays.employment_income")));
    assert_eq!(slips(YearPay::new(ON, 1).qpip(1)), Err(Error::QuebecOnlyField("pays.qpip")));
    assert_eq!(slips(YearPay::new(ON, 5).quebec_income(5)), Err(Error::QuebecOnlyField("pays.quebec_income")));
    assert_eq!(slips(YearPay::new(ON, 100_000).code(99, 5)), Err(Error::UnknownCode(99)));
    assert_eq!(slips(YearPay::new(ON, 100_000).code(40, -5)), Err(Error::Negative("pays.other_information")));
    assert_eq!(slips(YearPay::new(ON, 100_000).code(40, 100_001)), Err(Error::Code(40)));
    assert_eq!(slips(YearPay::new(ON, 100_000).code(32, 5).code(33, 6)), Err(Error::Code(33)));
    assert_eq!(slips(YearPay::new(ON, 100_000).code(74, 5)), Err(Error::Code(74)));
    assert_eq!(slips(YearPay::new(ON, 100_000).code(87, 100_001)), Err(Error::Code(87)));
    assert_eq!(slips(YearPay::new(ON, 100_000).code(90, 10)), Err(Error::Code(90)));
    assert_eq!(slips(YearPay::new(Place::Other(Province::BC), 100_000).code(96, 10)), Err(Error::Code(96)));
    assert_eq!(slips(YearPay::new(ON, 100_000).code(81, 5)), Err(Error::CodeNotForWork(81)));
    assert_eq!(year(YearPay::new(ON, 0).code(82, 5)).employment_code(EmploymentCode::Barber).slips(), Err(Error::CodeNotForWork(82)));
    assert_eq!(year(YearPay::new(ON, 5)).employment_code(EmploymentCode::Driver).slips(), Err(Error::WorkIncome));
    assert_eq!(year(YearPay::new(ON, 0).cpp(5)).employment_code(EmploymentCode::Driver).slips(), Err(Error::WorkCpp));
    assert_eq!(slips(YearPay::new(ON, 0).days_worked(3)), Err(Error::DaysWorked));
    assert_eq!(year(YearPay::new(ON, 0).days_worked(8)).employment_code(EmploymentCode::Driver).slips(), Err(Error::DaysWorked));
    assert_eq!(year(YearPay::new(ON, 0).days_worked(3).insurable_pay(5)).employment_code(EmploymentCode::Driver).slips(), Err(Error::DaysWorked));
    assert_eq!(slips(YearPay::new(ON, 0).catch(Catch::Owner { gross: 5, crew: 0, wages: 0, share: 10000 })), Err(Error::Catch));
    assert_eq!(
        year(YearPay::new(ON, 0).catch(Catch::Crew { gross: 5, share: 10001 })).employment_code(EmploymentCode::Fisher).slips(),
        Err(Error::Catch)
    );
    assert_eq!(slips(YearPay::new(SlipPlace::UnitedStates, 0)), Err(Error::Abroad));
    assert_eq!(year(YearPay::new(Place::Quebec, 0)).employment_code(EmploymentCode::Abroad).slips(), Err(Error::Abroad));
    let mut two = year(YearPay::new(SlipPlace::UnitedStates, 0)).employment_code(EmploymentCode::Abroad);
    two.add(YearPay::new(SlipPlace::OtherCountry, 0));
    assert_eq!(two.slips(), Err(Error::Abroad));
    let db = Plan::DefinedBenefit { benefit: 5, offset: 60000 };
    assert_eq!(year(YearPay::new(ON, 100_000)).plans([db, db]).slips(), Err(Error::PlanOffsets));
    let mp = Plan::MoneyPurchase { contributions: -5, forfeitures: 0, surplus: 0 };
    assert_eq!(year(YearPay::new(ON, 100_000)).plans([mp]).slips(), Err(Error::Negative("plans")));
    let quebec = |income| YearPay::new(Place::Quebec, income);
    assert_eq!(slips(quebec(100_000).quebec_box("A", 5)), Err(Error::UnknownName("pays.quebec_boxes")));
    assert_eq!(slips(quebec(100_000).other_income("CE", 5)), Err(Error::UnknownName("pays.other_income")));
    assert_eq!(slips(quebec(100_000).quebec_code("B-1", 5)), Err(Error::UnknownName("pays.quebec_codes")));
    assert_eq!(slips(quebec(100_000).other_income("RJ", -5)), Err(Error::Negative("pays.other_income")));
    assert_eq!(slips(quebec(100_000).quebec_box("R", 5)), Err(Error::Rl1Amount("R")));
    assert_eq!(slips(quebec(100_000).quebec_box("J", 60_000).quebec_box("M", 40_001)), Err(Error::Rl1Amount("A")));
    assert_eq!(slips(quebec(100_000).quebec_code("A-1", 60_000).quebec_code("A-2", 40_001)), Err(Error::Rl1Amount("A-1")));
    assert_eq!(slips(quebec(100_000).pension_contributions(5).quebec_code("D-1", 6)), Err(Error::Rl1Amount("D")));
    assert_eq!(slips(quebec(100_000).quebec_box("J", 5).quebec_code("211", 5)), Err(Error::Rl1Amount("211")));
    assert_eq!(year(quebec(0).provincial_tax(5)).employment_code(EmploymentCode::Driver).slips(), Err(Error::Rl1Work));
}

/// A slip for each province, in the order of the first pay in each, and the RL-1 slip for Quebec.
#[test]
fn a_slip_for_each_province() {
    let mut year = Year::new(2027, 26);
    year.add(YearPay::new(ON, 300_000).cpp(17_049).ei(4_920).federal_tax(30_000).provincial_tax(15_000).code(40, 10_000));
    year.add(
        YearPay::new(Place::Quebec, 300_000).cpp(18_000).ei(3_900).qpip(1_290).federal_tax(25_000).provincial_tax(35_000).other_income("RJ", 50_000),
    );
    year.add(YearPay::new(ON, 200_000).union_dues(2_500).donations(1_000).pension_contributions(8_000));
    let out = year.dental_benefits_code(3).slips().unwrap();
    assert_eq!(out.t4.iter().map(|s| s.place.code()).collect::<Vec<_>>(), ["ON", "QC"]);
    let (on, qc) = (&out.t4[0], &out.t4[1]);
    assert_eq!((on.employment_income, on.cpp, on.qpp, on.ei, on.income_tax), (Some(500_000), Some(17_049), None, Some(4_920), Some(45_000)));
    assert_eq!((on.union_dues, on.donations, on.pension_contributions, on.dental_benefits_code), (Some(2_500), Some(1_000), Some(8_000), Some(3)));
    assert_eq!((on.code(40), on.code(42), on.qpip, on.qpip_insurable_earnings), (Some(10_000), None, None, None));
    assert_eq!((qc.employment_income, qc.cpp, qc.qpp, qc.income_tax, qc.qpip), (Some(300_000), None, Some(18_000), Some(25_000), Some(1_290)));
    assert!(!on.cpp_exempt && !on.ei_exempt && !on.qpip_exempt && !qc.qpip_exempt);
    let rl1 = out.rl1.unwrap();
    assert_eq!((rl1.employment_income, rl1.qpp, rl1.income_tax, rl1.qpip), (Some(300_000), Some(18_000), Some(35_000), Some(1_290)));
    assert_eq!((rl1.other_income, rl1.other_income_code, rl1.box_o("RJ"), rl1.box_o("RA")), (Some(50_000), Some("RJ"), Some(50_000), None));
    // The CPP and the pensionable earnings on the T4 slip of Ontario.
    assert_eq!((rl1.code("B-1"), rl1.code("G-2"), rl1.code("A-1"), rl1.lettered_box("J")), (Some(17_049), Some(500_000), None, None));
}

/// An employee abroad has the country in box 10, and the rules of the provinces other than Quebec.
#[test]
fn work_abroad() {
    let mut year = Year::new(2026, 52);
    year.add(YearPay::new(SlipPlace::OtherCountry, 100_000).cpp(5_550));
    let out = year.employment_code(EmploymentCode::Abroad).slips().unwrap();
    assert_eq!((out.t4[0].place, out.t4[0].place.code()), (SlipPlace::OtherCountry, "ZZ"));
    assert_eq!(out.t4[0].employment_code.map(EmploymentCode::code), Some(16));
    assert!(out.rl1.is_none());
    for code in 11..=17 {
        assert_eq!(EmploymentCode::from_code(code).map(EmploymentCode::code), Some(code));
    }
    assert_eq!((EmploymentCode::from_code(10), EmploymentCode::from_code(18)), (None, None));
    for code in ["ON", "QC", "NU", "US", "ZZ"] {
        assert_eq!(SlipPlace::from_code(code).map(SlipPlace::code), Some(code));
    }
    assert_eq!(SlipPlace::from(Province::AB), SlipPlace::Canada(Place::Other(Province::AB)));
}

/// What the pays of a year withheld, by this crate's own calculation.
#[derive(Debug, Default, PartialEq, Eq)]
struct Totals {
    income: i64,
    pensionable: i64,
    insurable: i64,
    cpp: i64,
    cpp2: i64,
    ei: i64,
    qpip: i64,
    federal_tax: i64,
    provincial_tax: i64,
    pension_contributions: i64,
    union_dues: i64,
}

/// A year of pays for one employee. Each pay is worked out by `calculate` for the edition of its date, with the
/// year so far, and goes into the `Year` through `YearPay::from_pay`.
struct Employee {
    year: Year,
    calendar_year: i32,
    totals: Totals,
    /// The year so far in the plan of the current province, and the contributions to the other plan before a move.
    cpp_ytd: i64,
    cpp2_ytd: i64,
    other: Option<(i64, i64)>,
    pays: i64,
}

impl Employee {
    fn new(calendar_year: i32, pay_periods: i64) -> Employee {
        Employee {
            year: Year::new(calendar_year, pay_periods),
            calendar_year,
            totals: Totals::default(),
            cpp_ytd: 0,
            cpp2_ytd: 0,
            other: None,
            pays: 0,
        }
    }

    /// The employee moves between Quebec and another province: the contributions so far are to the other plan.
    fn moves(&mut self) {
        self.other = Some((self.cpp_ytd, self.cpp2_ytd));
        self.cpp_ytd = 0;
        self.cpp2_ytd = 0;
    }

    /// Works out one pay, and adds it to the year.
    fn pay(&mut self, pay: RequestBuilder) -> PayResult {
        let periods = self.year.pay_periods;
        // The pays are spread over the year, so a year with an edition in July uses both.
        let month = (self.pays.min(periods - 1) * 12 / periods + 1) as u32;
        let edition = Edition::for_date(self.calendar_year, month, 15).unwrap();
        let t = &self.totals;
        let mut pay =
            pay.pensionable_ytd(t.pensionable).cpp_ytd(self.cpp_ytd).cpp2_ytd(self.cpp2_ytd).ei_ytd(t.ei).insurable_ytd(t.insurable).qpip_ytd(t.qpip);
        if let Some((cpp, cpp2)) = self.other {
            pay = pay.moved(cpp, cpp2, t.insurable);
        }
        let request = pay.build();
        let result = calculate(edition, &request).unwrap();
        let lump = request.lump_sum.map_or(0, |l| l.amount);
        let quebec = request.place == Place::Quebec;
        let t = &mut self.totals;
        t.income += request.pay + lump;
        t.pensionable += request.pensionable_pay.unwrap_or(request.pay) + lump;
        t.insurable += request.insurable_pay.unwrap_or(request.pay) + lump;
        t.cpp += result.cpp;
        t.cpp2 += result.cpp2;
        t.ei += result.ei;
        t.qpip += result.qpip;
        t.federal_tax += result.federal_tax.unwrap() + result.federal_lump_tax.unwrap_or(0) + request.additional_tax;
        t.provincial_tax += result.provincial_tax.unwrap() + result.provincial_lump_tax.unwrap_or(0);
        t.pension_contributions += request.pension_contributions + request.lump_sum.map_or(0, |l| l.deductions);
        t.union_dues += request.union_dues;
        self.cpp_ytd += result.cpp;
        self.cpp2_ytd += result.cpp2;
        self.pays += 1;
        // What the pay did not take home is on the slips, but for the payroll tax of the territories.
        let from = YearPay::from_pay(&request, &result);
        let on_the_slips =
            from.federal_tax + from.provincial_tax + from.cpp + from.cpp2 + from.ei + from.qpip + from.pension_contributions + from.union_dues;
        assert_eq!(on_the_slips + result.territorial_tax.unwrap_or(0), request.pay + lump - result.net_pay.unwrap());
        assert_eq!(from.qpip_eligible_pay.is_some(), quebec);
        self.year.add(from);
        result
    }
}

fn opt(x: i64) -> Option<i64> {
    if x == 0 {
        None
    } else {
        Some(x)
    }
}

/// The slips of a year in one province have the totals of the pays.
fn one_province(e: &Employee, place: Place) -> Slips {
    let out = e.year.slips().unwrap();
    let (t, edition) = (&e.totals, Edition::for_date(e.calendar_year, 1, 1).unwrap());
    assert_eq!(out.t4.len(), 1);
    let s = &out.t4[0];
    let quebec = place == Place::Quebec;
    assert_eq!(s.place, SlipPlace::Canada(place));
    assert_eq!(s.employment_income, opt(t.income));
    assert_eq!((s.cpp, s.cpp2), if quebec { (None, None) } else { (opt(t.cpp), opt(t.cpp2)) });
    assert_eq!((s.qpp, s.qpp2), if quebec { (opt(t.cpp), opt(t.cpp2)) } else { (None, None) });
    assert_eq!(s.ei, opt(t.ei));
    assert_eq!(s.qpip, opt(t.qpip));
    assert_eq!(s.income_tax, opt(if quebec { t.federal_tax } else { t.federal_tax + t.provincial_tax }));
    assert_eq!(s.pension_contributions, opt(t.pension_contributions));
    assert_eq!(s.union_dues, opt(t.union_dues));
    assert_eq!(s.insurable_earnings, t.insurable.min(edition.ei.max_insurable));
    assert_eq!(s.pensionable_earnings, t.pensionable.min(edition.cpp.yampe));
    assert!(!s.cpp_exempt && !s.ei_exempt && !s.qpip_exempt);
    assert_eq!(out.rl1.is_some(), quebec);
    if let Some(r) = &out.rl1 {
        assert_eq!((r.employment_income, r.qpp, r.qpp2, r.ei, r.qpip), (opt(t.income), opt(t.cpp), opt(t.cpp2), opt(t.ei), opt(t.qpip)));
        assert_eq!((r.income_tax, r.pension_contributions, r.union_dues), (opt(t.provincial_tax), opt(t.pension_contributions), opt(t.union_dues)));
        assert_eq!(r.pensionable_earnings, t.pensionable.min(if t.cpp2 == 0 { edition.cpp.ympe } else { edition.cpp.yampe }));
        assert_eq!(r.qpip_insurable_earnings, t.insurable.min(edition.quebec.qpip_max_insurable));
        assert!(r.blank_box_codes.is_empty() && r.lettered_boxes.is_empty() && r.other_income.is_none());
    }
    out
}

/// Nothing is short and nothing is over.
fn exact(r: &Review, quebec: bool) {
    let zero = if quebec { None } else { Some(0) };
    assert_eq!((r.cpp_short, r.cpp_over, r.cpp2_short, r.cpp2_over), (zero, zero, zero, zero), "{r:?}");
    assert_eq!((r.ei_short, r.ei_over, r.owed), (0, 0, 0), "{r:?}");
}

/// Correct deductions pay by pay are within the rounding of the yearly amounts. Each pay rounds to the cent, so a
/// shortfall is at most half a cent a pay, and half a cent (`Pier.cpp_short` and `Pier.ei_short` of the spec). The
/// exemption for one pay drops a fraction of a cent, so the CPP of a whole year can also be over by the rate on
/// less than a cent a pay.
fn within_rounding(r: &Review, pays: i64) {
    let short = (pays + 1) / 2;
    let over = short + 1;
    for (name, x, most) in [
        ("cpp_short", r.cpp_short.unwrap_or(0), short),
        ("cpp_over", r.cpp_over.unwrap_or(0), over),
        ("cpp2_short", r.cpp2_short.unwrap_or(0), short),
        ("cpp2_over", r.cpp2_over.unwrap_or(0), short),
        ("ei_short", r.ei_short, short),
        ("ei_over", r.ei_over, short),
    ] {
        assert!(x <= most, "{name} is {x}, more than {most} cents for {pays} pays: {r:?}");
    }
}

/// An employee over every maximum: the year's contributions are the maximums, to the cent, and the review has
/// nothing short or over.
#[test]
fn from_pay_at_the_maximums() {
    for (year, place, periods) in [
        (2027, ON, 26),
        (2027, Place::Quebec, 26),
        (2026, Place::Other(Province::AB), 24),
        (2026, Place::Quebec, 52),
        (2025, Place::Other(Province::BC), 12),
        (2024, Place::Other(Province::NS), 52),
    ] {
        let mut e = Employee::new(year, periods);
        for _ in 0..periods {
            e.pay(Request::salary(place, periods, 24_000_000 / periods).pension_contributions(20_000).union_dues(2_500));
        }
        let edition = Edition::for_date(year, 1, 1).unwrap();
        let quebec = place == Place::Quebec;
        assert_eq!(e.totals.cpp, if quebec { edition.quebec.qpp_max_total } else { edition.cpp.max_total });
        assert_eq!(e.totals.cpp2, edition.cpp.max2);
        assert_eq!(e.totals.ei, if quebec { edition.quebec.ei_max_premium } else { edition.ei.max_premium });
        let out = one_province(&e, place);
        exact(&out.review, quebec);
        println!("{year} {place:?} {periods} pays at the maximums: {:?}", out.review);
    }
}

/// An employee under the maximums, in several provinces: the slips have the totals, and the review is within the
/// rounding of the pays.
#[test]
fn from_pay_under_the_maximums() {
    for (year, place, periods, pay) in [
        (2027, ON, 26, 250_000),
        (2027, Place::Quebec, 52, 120_000),
        (2026, Place::Other(Province::MB), 24, 312_533),
        (2026, Place::Quebec, 26, 281_777),
        (2025, Place::Other(Province::NT), 12, 612_345),
        (2024, Place::Other(Province::SK), 52, 98_765),
        (2027, Place::Other(Province::NL), 26, 310_000),
    ] {
        let mut e = Employee::new(year, periods);
        for _ in 0..periods {
            e.pay(Request::salary(place, periods, pay).pension_contributions(pay / 25).union_dues(1_234).additional_tax(1_000));
        }
        let out = one_province(&e, place);
        within_rounding(&out.review, periods);
        println!("{year} {place:?} {periods} pays of {pay}: {:?}", out.review);
    }
}

/// With pays whose contributions are whole cents, and an exemption that divides by the pay periods, the review
/// has nothing short or over: 20 pays of $4,000.00 in 2027.
#[test]
fn from_pay_with_whole_cents() {
    let mut e = Employee::new(2027, 20);
    for _ in 0..20 {
        e.pay(Request::salary(ON, 20, 400_000));
    }
    let out = one_province(&e, ON);
    exact(&out.review, false);
}

/// A bonus with a pay, and a bonus paid alone after the last pay of the year: the bonus is in every amount, and
/// the pay alone does not count as a pay with pensionable earnings.
#[test]
fn from_pay_with_bonuses() {
    for place in [Place::Other(Province::AB), Place::Quebec] {
        let mut e = Employee::new(2026, 26);
        for k in 0..26 {
            let pay = Request::salary(place, 26, 230_000);
            e.pay(if k == 9 { pay.bonus(500_000).lump_deductions(50_000) } else { pay });
        }
        e.pay(Request::salary(place, 26, 0).bonus(300_000).last_regular_pay(230_000));
        assert_eq!(e.totals.income, 26 * 230_000 + 800_000);
        assert_eq!(e.totals.pension_contributions, 50_000);
        assert_eq!(e.year.pays.iter().map(|x| x.lump_alone).filter(|a| *a).count(), 1);
        let out = one_province(&e, place);
        within_rounding(&out.review, 27);
        println!("2026 {place:?} with bonuses: {:?}", out.review);
    }
}

/// An employee who moves from Ontario to Quebec in July: two T4 slips and the RL-1 slip, which share the maximums.
#[test]
fn from_pay_after_a_move() {
    let mut e = Employee::new(2027, 24);
    for _ in 0..12 {
        e.pay(Request::salary(ON, 24, 500_000));
    }
    let before = Totals { ..std::mem::take(&mut e.totals) };
    e.totals = Totals { pensionable: before.pensionable, insurable: before.insurable, ei: before.ei, ..Totals::default() };
    e.moves();
    for _ in 0..12 {
        e.pay(Request::salary(Place::Quebec, 24, 500_000));
    }
    let after = &e.totals;
    let out = e.year.slips().unwrap();
    let edition = Edition::for_date(2027, 1, 1).unwrap();
    assert_eq!(out.t4.iter().map(|s| s.place.code()).collect::<Vec<_>>(), ["ON", "QC"]);
    let (on, qc) = (&out.t4[0], &out.t4[1]);
    assert_eq!((on.employment_income, on.cpp, on.cpp2, on.ei), (Some(6_000_000), opt(before.cpp), opt(before.cpp2), opt(before.ei)));
    assert_eq!((qc.employment_income, qc.qpp, qc.qpp2, qc.ei), (Some(6_000_000), opt(after.cpp), opt(after.cpp2), opt(after.ei - before.ei)));
    assert_eq!(on.income_tax, opt(before.federal_tax + before.provincial_tax));
    assert_eq!(qc.income_tax, opt(after.federal_tax));
    // The earliest pays use the maximums first.
    assert_eq!(on.pensionable_earnings + qc.pensionable_earnings, edition.cpp.yampe);
    assert_eq!(on.insurable_earnings + qc.insurable_earnings, edition.ei.max_insurable);
    assert_eq!((on.pensionable_earnings, on.insurable_earnings), (6_000_000, 6_000_000));
    let rl1 = out.rl1.unwrap();
    assert_eq!((rl1.qpp, rl1.qpp2, rl1.income_tax, rl1.qpip), (opt(after.cpp), opt(after.cpp2), opt(after.provincial_tax), opt(after.qpip)));
    assert_eq!((rl1.code("B-1"), rl1.code("B-2"), rl1.code("G-2")), (opt(before.cpp), opt(before.cpp2), Some(6_000_000)));
    assert_eq!(rl1.pensionable_earnings, qc.pensionable_earnings);
    println!("2027 Ontario then Quebec: {:?}", out.review);
    within_rounding(&out.review, 24);
}

/// What `from_pay` does with the exemptions, the tax that the employee asked for, a commission, and pay that varies.
#[test]
fn from_pay_field_by_field() {
    let edition = Edition::for_date(2027, 3, 12).unwrap();
    let from = |request: Request| YearPay::from_pay(&request, &calculate(edition, &request).unwrap());

    let plain = from(Request::salary(ON, 26, 250_000).additional_tax(5_000).union_dues(2_500).pension_contributions(10_000).build());
    assert_eq!((plain.place, plain.employment_income), (SlipPlace::Canada(ON), 250_000));
    assert_eq!((plain.pensionable_pay, plain.insurable_pay, plain.qpip_eligible_pay), (Some(250_000), Some(250_000), None));
    assert_eq!((plain.union_dues, plain.pension_contributions, plain.donations, plain.lump_alone), (2_500, 10_000, 0, false));
    assert!(plain.other_information.is_empty() && plain.quebec_income.is_none() && plain.days_worked.is_none() && plain.catch.is_none());
    let without = from(Request::salary(ON, 26, 250_000).union_dues(2_500).pension_contributions(10_000).build());
    assert_eq!(plain.federal_tax, without.federal_tax + 5_000);
    assert_eq!(plain.provincial_tax, without.provincial_tax);

    // The parts of the pay, and the exemptions.
    let parts = from(Request::salary(ON, 26, 250_000).pensionable_pay(200_000).insurable_pay(210_000).bonus(40_000).build());
    assert_eq!((parts.employment_income, parts.pensionable_pay, parts.insurable_pay), (290_000, Some(240_000), Some(250_000)));
    let exempt = from(Request::salary(ON, 26, 250_000).cpp_exempt().ei_exempt().build());
    assert_eq!((exempt.pensionable_pay, exempt.insurable_pay, exempt.cpp, exempt.ei), (Some(0), Some(0), 0, 0));
    let mut year = Year::new(2027, 26);
    year.add(exempt);
    let slip = &year.slips().unwrap().t4[0];
    assert!(slip.cpp_exempt && slip.ei_exempt && !slip.qpip_exempt);
    assert_eq!((slip.pensionable_earnings, slip.insurable_earnings), (0, 0));

    // Quebec: QPIP, and the pay that Quebec income tax is on.
    let mut request = Request::salary(Place::Quebec, 52, 120_000).qpip_eligible_pay(110_000).build();
    request.quebec.taxable_pay = Some(115_000);
    let quebec = from(request);
    assert_eq!((quebec.qpip_eligible_pay, quebec.quebec_income), (Some(110_000), Some(115_000)));
    assert!(0 < quebec.qpip && 0 < quebec.provincial_tax);
    let exempt = from(Request::salary(Place::Quebec, 52, 120_000).qpip_exempt().build());
    assert_eq!((exempt.qpip_eligible_pay, exempt.qpip), (Some(0), 0));

    // A commission with Form TD1X has the year's deductions, which are not from this pay.
    let request = Request::commission(Place::Other(Province::MB), 800_000, 9_000_000, 1_200_000).days_since_last(30).union_dues(50_000).build();
    let result = calculate(edition, &request).unwrap();
    let commission = YearPay::from_pay(&request, &result);
    assert_eq!((commission.union_dues, commission.pension_contributions), (0, 0));
    assert_eq!(commission.federal_tax + commission.provincial_tax, result.tax.unwrap());

    // Outside Quebec, pay that varies has only the total of the tax.
    let request =
        Request::salary(Place::Other(Province::NS), 52, 130_000).varies(10, payroll_ca::Varies { pay_ytd: 900_000, ..Default::default() }).build();
    let result = calculate(edition, &request).unwrap();
    let varies = YearPay::from_pay(&request, &result);
    assert_eq!((result.federal_tax, varies.federal_tax, varies.provincial_tax), (None, result.tax.unwrap(), 0));
}
