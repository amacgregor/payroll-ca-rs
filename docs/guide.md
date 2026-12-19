# Guide

Each example runs as a test. Money is in cents, and the amounts are those of the January 2027 edition.

Every example starts the same way: find the edition for the pay date, then build a request.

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

`Edition::for_date` returns `None` for a date with no edition on file. Don't use another year's amounts.

## Claim amounts, deductions and the year so far

Without a claim amount the employee has the basic personal amount. The year-to-date amounts stop CPP and EI at
their yearly maximums.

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

For an employee with no TD1, `claims_by_formula` works the claim amounts out by T4127's formulas.

## A bonus or a retroactive increase

The tax on the lump sum comes back apart from the tax on the regular pay. CPP and EI are on the two together.

```
# use payroll_ca::{Edition, Place, Province, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let pay = Request::salary(Place::Other(Province::AB), 26, 250_000).bonus(500_000).calculate(edition)?;

assert_eq!(pay.tax, Some(35_252));
assert_eq!(pay.lump_tax, Some(143_973));
assert_eq!(pay.net_pay, Some(516_124));
# Ok::<(), payroll_ca::Error>(())
```

A bonus with no regular pay needs the most recent regular pay, or it is refused:

```
# use payroll_ca::{Edition, Error, Place, Province, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let alone = Request::salary(Place::Other(Province::AB), 26, 0).bonus(500_000);
assert_eq!(alone.calculate(edition), Err(Error::LastRegularPay));
assert!(alone.last_regular_pay(250_000).calculate(edition).is_ok());
```

## Quebec

`cpp` is QPP, `provincial_tax` is Quebec income tax, and there is a QPIP premium.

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

The form gives the year's remuneration and expenses. There is no number of pay periods.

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

T4127's Option 2 projects the year from the pay so far, and takes off the tax already withheld.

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

The result always has the employer's CPP and EI. Workers' compensation needs the employer's rate, and Quebec's
health services fund needs the employer's total payroll.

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

A request that the rules have no meaning for returns an [`Error`](crate::Error). Match on the variant; the
message can change.

```
# use payroll_ca::{Edition, Error, Place, Province, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let request = Request::salary(Place::Other(Province::ON), 26, 250_000).pensionable_months(13);
assert_eq!(request.calculate(edition), Err(Error::PensionableMonths));
```

## Without the builder

The builder makes a plain struct with public fields. Use the struct when the values come from your own records.

```
# use payroll_ca::{calculate, Edition, Place, Province, Request};
# let edition = Edition::for_date(2027, 3, 12).unwrap();
let request = Request { union_dues: 2_500, ..Request::new(Place::Other(Province::ON), 26, 250_000) };
assert_eq!(request, Request::salary(Place::Other(Province::ON), 26, 250_000).union_dues(2_500).build());
let pay = calculate(edition, &request)?;
# Ok::<(), payroll_ca::Error>(())
```
