# Guide

Every example on this page runs as a test, so the amounts are real. Money is in cents. The pay date is in March 2027,
which uses the January 2027 edition.

For one pay, you always start the same way. Find the edition for the pay date, then build a request.

```
use payroll_ca::{Edition, Place, Province, Request};

let edition = Edition::for_date(2027, 3, 12).expect("no edition for that date");
let pay = Request::salary(Place::Other(Province::ON), 26, 250_000).calculate(edition)?;

assert_eq!(pay.federal_tax, Some(23_689));
assert_eq!(pay.provincial_tax, Some(12_939));
assert_eq!(pay.tax, Some(36_628));
assert_eq!(pay.cpp, 13_601);
assert_eq!(pay.ei, 4_100);
assert_eq!(pay.net_pay, Some(195_671));
# Ok::<(), payroll_ca::Error>(())
```

`Edition::for_date` returns `None` when no edition is on file for the date. Don't use another year's amounts then.

## Claim amounts, deductions and the year so far

The claim amounts come from the employee's TD1 forms. Leave them out and the employee gets the basic personal amount.

The amounts for the year so far matter too. CPP and EI stop at a yearly maximum, and the crate only knows how close
the employee is if you tell it.

```
# use payroll_ca::{Edition, Place, Province, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let pay = Request::salary(Place::Other(Province::BC), 26, 400_000)
    .federal_claim(2_000_000)
    .provincial_claim(1_500_000)
    .pension_contributions(10_000)
    .union_dues(2_500)
    .pensionable_ytd(6_000_000)
    .cpp_ytd(350_000)
    .ei_ytd(95_000)
    .calculate(edition)?;

assert_eq!(pay.tax, Some(70_779));
assert_eq!((pay.cpp, pay.cpp2, pay.ei), (22_226, 0, 6_560));
assert_eq!(pay.net_pay, Some(287_935));
# Ok::<(), payroll_ca::Error>(())
```

Some employees never hand in a TD1. Call `claims_by_formula` for them, and the crate works the claim amounts out by
T4127's formulas.

## A bonus or a retroactive increase

Add the lump sum with `bonus` or `retroactive`. Its tax comes back in `lump_tax`, apart from the tax on the regular
pay. CPP and EI are worked out on the two together.

```
# use payroll_ca::{Edition, Place, Province, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let pay = Request::salary(Place::Other(Province::AB), 26, 250_000).bonus(500_000).calculate(edition)?;

assert_eq!(pay.tax, Some(35_252));
assert_eq!(pay.lump_tax, Some(143_973));
assert_eq!(pay.net_pay, Some(516_124));
# Ok::<(), payroll_ca::Error>(())
```

A bonus paid on its own needs one more thing, the most recent regular pay. Without it the request is refused.

```
# use payroll_ca::{Edition, Error, Place, Province, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let alone = Request::salary(Place::Other(Province::AB), 26, 0).bonus(500_000);
assert_eq!(alone.calculate(edition), Err(Error::LastRegularPay));
assert!(alone.last_regular_pay(250_000).calculate(edition).is_ok());
```

## Quebec

Use `Place::Quebec`. The result has the same fields, and some hold something else. `cpp` is QPP and `provincial_tax`
is Quebec income tax. `qpip` is the parental insurance premium, which only Quebec has.
[Quebec and the rest of Canada][quebec-page] explains the rest.

```
# use payroll_ca::{Edition, Place, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let pay = Request::salary(Place::Quebec, 52, 120_000).quebec_claim(1_954_900).calculate(edition)?;

assert_eq!(pay.federal_tax, Some(8_996));
assert_eq!(pay.provincial_tax, Some(11_387));
assert_eq!((pay.cpp, pay.ei, pay.qpip), (7_136, 1_548, 516));
# Ok::<(), payroll_ca::Error>(())
```

## A commission with Form TD1X

An employee on commission fills in Form TD1X, with the year's estimated remuneration and expenses. Pass both to
`Request::commission`. There is no number of pay periods.

```
# use payroll_ca::{Edition, Place, Province, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let pay = Request::commission(Place::Other(Province::MB), 800_000, 9_000_000, 1_200_000)
    .days_since_last(30)
    .calculate(edition)?;

assert_eq!(pay.tax, Some(135_966));
assert_eq!(pay.net_pay, Some(606_568));
# Ok::<(), payroll_ca::Error>(())
```

## Pay that varies

This is for hourly staff, and for anyone whose pay changes from one period to the next. T4127 calls the method
Option 2. It projects the year from the pay so far and takes off the tax already withheld.

Give the number of this pay period and the year before it.

```
# use payroll_ca::{Edition, Place, Province, Request, Varies};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let so_far = Varies { pay_ytd: 900_000, tax_ytd: 157_000, ..Varies::default() };
let pay = Request::salary(Place::Other(Province::NS), 52, 130_000)
    .varies(10, so_far)
    .pensionable_ytd(900_000)
    .cpp_ytd(49_500)
    .ei_ytd(14_760)
    .calculate(edition)?;

// Outside Quebec there is one amount of tax, with no federal and provincial parts.
assert_eq!(pay.tax, Some(18_091));
assert_eq!(pay.federal_tax, None);
# Ok::<(), payroll_ca::Error>(())
```

## The employer's share

Every result has the employer's CPP and EI.

Two more amounts need a figure from you. Workers' compensation needs the employer's rate. Quebec's health services
fund needs the employer's total payroll for the year.

```
# use payroll_ca::{Edition, Place, Province, Request, Sector};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let pay = Request::salary(Place::Other(Province::SK), 24, 300_000).workers_comp_rate(1_250).calculate(edition)?;
assert_eq!((pay.employer_cpp, pay.employer_ei), (16_411, 6_888));
assert_eq!(pay.workers_comp.map(|w| w.premium), Some(3_750));

let pay = Request::salary(Place::Quebec, 26, 300_000).health_fund(250_000_000, Sector::General).calculate(edition)?;
assert!(pay.health_fund.is_some());
# Ok::<(), payroll_ca::Error>(())
```

## Refusals

Some requests have no meaning under the rules. `calculate` returns an [`Error`][error-type] for those and does not
guess. Match on the variant, because the message can change. [Limits][limits-page] lists the refusals that surprise people.

```
# use payroll_ca::{Edition, Error, Place, Province, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let request = Request::salary(Place::Other(Province::ON), 26, 250_000).pensionable_months(13);
assert_eq!(request.calculate(edition), Err(Error::PensionableMonths));
```

## Without the builder

The builder makes a plain struct with public fields. You can fill that struct in yourself, which is handy when the
values come straight from your own records.

```
# use payroll_ca::{calculate, Edition, Place, Province, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let request = Request { union_dues: 2_500, ..Request::new(Place::Other(Province::ON), 26, 250_000) };
assert_eq!(request, Request::salary(Place::Other(Province::ON), 26, 250_000).union_dues(2_500).build());
let pay = calculate(edition, &request)?;
# Ok::<(), payroll_ca::Error>(())
```

## After the year

The sections above are for one pay. The rest of this page is for the work that comes after the last pay of the
year. Each kind of work has its own module.

### T4 and RL-1 slips

Keep the request and the result of every pay. At the end of the year, hand them to `slips::Year`.

```
use payroll_ca::slips::{Year, YearPay};
use payroll_ca::{calculate, Edition, Place, Province, Request};

let edition = Edition::for_date(2027, 3, 12).unwrap();
let mut year = Year::new(2027, 26);
let (mut earned, mut cpp, mut ei) = (0, 0, 0);

// 26 pays of $2,500.00 in Ontario.
for _ in 0..26 {
    let request = Request::salary(Place::Other(Province::ON), 26, 250_000)
        .pensionable_ytd(earned)
        .cpp_ytd(cpp)
        .ei_ytd(ei)
        .build();
    let pay = calculate(edition, &request).expect("refused");
    earned += 250_000;
    cpp += pay.cpp;
    ei += pay.ei;
    year.add(YearPay::from_pay(&request, &pay));
}

let out = year.slips().expect("refused");
let t4 = &out.t4[0];
assert_eq!(t4.employment_income, Some(6_500_000)); // box 14
assert_eq!(t4.cpp, Some(353_626)); // box 16
assert_eq!(t4.ei, Some(106_600)); // box 18
assert_eq!(t4.income_tax, Some(952_328)); // box 22
assert!(out.rl1.is_none()); // no pay in Quebec
```

You get one T4 for each province that the employee worked in. `out.rl1` has the RL-1 slip when there was a pay in
Quebec.

`YearPay::from_pay` copies what a pay holds. It cannot know everything that a slip needs.

* It has no "Other information" codes. Add each one with `code`, such as `code(40, amount)` for a taxable benefit.
* Its `pension_contributions` is the deduction from the pay, which can include RRSP contributions. Box 20 is for a
  registered pension plan only, so set the field yourself if the two differ.
* For pay that varies outside Quebec, the tax is one amount, and all of it goes to `federal_tax`.

You can also build a `YearPay` yourself with `YearPay::new`, when the year's pays come from another system.

### The CRA's yearly review

Each year the CRA checks the CPP and EI on every T4 slip. `out.review` has the same check for the slips above.

```
use payroll_ca::review::Slip;
use payroll_ca::{Place, Province};

// A slip with $65,000.00 of earnings, $3,000.00 of CPP and $1,000.00 of EI.
let r = Slip::new(2027, Place::Other(Province::ON))
    .pensionable_earnings(6_500_000)
    .cpp(300_000)
    .insurable_earnings(6_500_000)
    .ei(100_000)
    .review()
    .expect("refused");

assert_eq!(r.cpp_required, Some(353_625));
assert_eq!(r.cpp_short, Some(53_625));
assert_eq!(r.ei_short, 6_600);
assert_eq!(r.owed, 123_090); // the employee's part and the employer's
```

A correct year can still come out a few cents short or over. Each pay rounds to the cent, and the review works on
the whole year at once. In the slips example above, the review finds 1 cent of CPP over. Expect differences of that
size, and don't treat them as mistakes.

### The T4 Summary and the RL-1 summary

Give the totals of the slips. The result has the employer's share and what is still owed.

```
use payroll_ca::summary::T4Summary;

let s = T4Summary::new(2027)
    .employment_income(65_000_000)
    .cpp(3_500_000)
    .ei(1_066_000)
    .income_tax(9_000_000)
    .paid(18_000_000)
    .calculate()
    .expect("refused");

assert_eq!(s.employer_cpp, 3_500_000);
assert_eq!(s.employer_ei, 1_492_400);
assert_eq!(s.total_due, 18_558_400); // line 80
assert_eq!(s.balance, Some(558_400)); // line 86
```

The RL-1 summary also works out the health services fund, the contribution for labour standards and the workforce
skills fund. It covers 2024 to 2026. Revenu Québec has not published the guide for 2027, so that year is refused.

```
use payroll_ca::summary::Rl1Summary;

// $650,000.00 on the RL-1 slips, which is also the employer's total payroll.
let q = Rl1Summary::new(2026, 65_000_000, 65_000_000).labour_standards_pay(65_000_000).calculate().expect("refused");

assert_eq!(q.health_fund_rate, 165); // 1.65%
assert_eq!(q.health_fund, 1_072_500);
assert_eq!(q.labour_standards, 39_000);
assert_eq!(q.balance, 1_111_500);
```

### Yearly payroll taxes on employers

British Columbia, Manitoba, Newfoundland and Labrador, and Ontario tax an employer's payroll for the year. Quebec's
health services fund is with each pay, and in the RL-1 summary.

```
use payroll_ca::payroll_tax::Employer;
use payroll_ca::Province;

// A payroll of $1,500,000.00 in Ontario.
let t = Employer::new(2027, Province::ON, 150_000_000).calculate().expect("refused");

assert_eq!(t.exemption, 100_000_000);
assert_eq!(t.taxable, 50_000_000);
assert_eq!(t.rate, 1_950); // 1.95%
assert_eq!(t.tax, 975_000);
```

The builder also has `charity`, `group` for associated employers, and `days_in_province` for an employer that was in
the province for part of the year.

The Northwest Territories and Nunavut tax the employee. `calculate` takes that tax from each pay. For an employee who
works outside the territory too, `TerritorialYear` works out the year.

```
use payroll_ca::payroll_tax::TerritorialYear;

// $90,000.00 in the year, with 60 of 240 days worked in the territory.
let t = TerritorialYear::new(9_000_000).days(60, 240).calculate().expect("refused");

assert_eq!(t.taxable, 2_250_000);
assert_eq!(t.tax, 45_000);
```

### The clergy residence deduction

This is Part C of form T1223. Take the deduction off the pay before you call `calculate`.

```
use payroll_ca::clergy::Residence;

// Income of $53,000.00 in 12 months, and a home that costs $18,000.00 with utilities.
let d = Residence::new(5_300_000, 12).home_cost(1_800_000).calculate().expect("refused");

assert_eq!(d.deduction, 1_766_667);
assert_eq!(d.taxable, 3_533_333);
```

### A past service pension adjustment

A pension plan sometimes improves the benefits for years that are already over. Give the benefit earned in each of
those years, before and after the change.

```
use payroll_ca::pension::PastService;

// The benefit for 2023 goes from $1,000.00 to $1,500.00.
let p = PastService::new(2027).year(2023, 100_000, 150_000).calculate().expect("refused");

assert_eq!(p.adjustment, 450_000);
```


[quebec-page]: quebec.md
[limits-page]: limits.md
[error-type]: https://docs.rs/payroll-ca/latest/payroll_ca/enum.Error.html
