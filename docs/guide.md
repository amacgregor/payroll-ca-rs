# Guide

Every example on this page runs as a test, so the amounts are real. Money is in cents. The pay date is in March 2027,
which uses the January 2027 edition.

You always start the same way. Find the edition for the pay date, then build a request.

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

[quebec-page]: quebec.md
[limits-page]: limits.md
[error-type]: https://docs.rs/payroll-ca/latest/payroll_ca/enum.Error.html
