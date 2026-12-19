# payroll-ca

Canadian payroll deductions in Rust, by the published formulas of CRA's T4127 and Revenu Québec's TP-1015.F.

The rules come from [lean-payroll-ca](https://github.com/amacgregor/lean-payroll-ca), which states them in Lean 4 and
checks them against the governments' calculators. This crate is for `specVersion` 5.1.0 (tag `v5.1.0`), and its tests
run that version's cases.

Money is in integer cents. The crate has no dependencies, no floating point and no `unsafe`.

## What it does

For one pay, in any province or territory, for pay dates from January 2024 to the end of 2027:

* federal and provincial income tax, and Quebec income tax
* CPP or QPP, the second contribution, EI and QPIP, for the employee and the employer
* bonuses and retroactive increases, pay that varies (T4127's Option 2) and commissions with Form TD1X
* Quebec's health services fund, workers' compensation premiums, and the payroll tax of the Northwest Territories and Nunavut
* take-home pay

```rust
use payroll_ca::{Edition, Place, Province, Request};

let edition = Edition::for_date(2027, 3, 12).expect("no edition for that date");
let pay = Request::salary(Place::Other(Province::BC), 26, 400_000) // $4,000 every two weeks
    .federal_claim(2_000_000)
    .provincial_claim(1_500_000)
    .pension_contributions(10_000)
    .union_dues(2_500)
    .cpp_ytd(350_000)
    .ei_ytd(95_000)
    .bonus(500_000)
    .calculate(edition)
    .expect("refused");
println!("tax {:?}, on the bonus {:?}, CPP {}, EI {}, net {:?}", pay.tax, pay.lump_tax, pay.cpp, pay.ei, pay.net_pay);
```

`Request::salary` and `Request::commission` start a builder. It makes a plain `Request` with public fields, so you can
also write `Request { union_dues: 2_500, ..Request::new(place, 26, 250_000) }` and call `calculate(edition, &request)`.
[docs/guide.md](docs/guide.md) has an example for each kind of pay, and they run as tests.
[`examples/deductions.rs`](examples/deductions.rs) has the same as a program: Quebec, commissions, pay that varies, the employer's share
and a refusal.

The fields have plain names, such as `pension_contributions` and `cpp_ytd`. Each one's doc comment ends with its name in
the spec, which is the symbol of T4127 or TP-1015.F where the guide has one: `Spec: F`, `Spec: D`.
[docs/field-reference.md](docs/field-reference.md) has them all in one table, with the builder method for each.

Not in this version: year-end slips (T4, RL-1), CRA's yearly review (PIER), yearly payroll taxes on employers, clergy
residence deductions and past service pension adjustments. lean-payroll-ca has them.

## Before you use it

This crate does arithmetic. It does not replace a payroll professional, and these decisions stay with you:

* **Which benefits are taxable, pensionable or insurable.** Use CRA's benefits chart, and enter the parts as `pay`,
  `pensionable_pay` and `insurable_pay`.
* **The number of pays.** Set `pay_periods` to the real number of pays in the year, at the start of the year. With 27
  biweekly pays and `pay_periods` of 26, CPP for the year is short.
* **A bonus with no regular pay needs `last_regular_pay`**, the most recent regular pay. T4127 says to use it. Without it the bonus
  would be taxed as the only income of the year, so the request is refused.
* **The workers' compensation rate.** Each board sets it for each employer. Set `employer.workers_comp_pay` if some pay isn't
  assessable.
* **The health services fund exemption**, `employer.health_fund_relief`. It is for agriculture, forestry and fishing in 2026 and 2027.
* **`territorial_pay`**, for an employee who works both inside and outside the Northwest Territories or Nunavut.
* **After a move between Quebec and another province**, call `moved` with the contributions to the other plan and the insurable earnings so far.

The published formulas decide every amount. Where CRA's calculator (PDOC) or Revenu Québec's (WebRAS) returns something
else, this crate does not follow it.
[disagreements.md](https://github.com/amacgregor/lean-payroll-ca/blob/v5.1.0/docs/disagreements.md) lists the reasons, and
[known-differences.md](https://github.com/amacgregor/lean-payroll-ca/blob/v5.1.0/docs/known-differences.md) the limits.

A request that the rules have no meaning for returns an `Error`. Match on the variant; the message can change.

## Tests

The cases are not in the crate. Point the tests at them:

```sh
PAYROLL_SPEC_VECTORS_DIR=../lean-payroll-ca/vectors cargo test
```

That folder is the default. The tests run every per-pay case, 6,845 of them, and check that each of the 101 requests in
`errors.jsonl` is refused.

To compare random requests with the Lean oracle, build it in lean-payroll-ca (`lake build oracle`) and run:

```sh
PAYROLL_ORACLE=../lean-payroll-ca/.lake/build/bin/oracle cargo test --release --test differential -- --nocapture
```

`PAYROLL_DIFF_CASES` sets the number of requests and `PAYROLL_DIFF_SEED` the seed.

## A new `specVersion`

```sh
python3 scripts/sync_spec.py ../lean-payroll-ca
python3 scripts/field_reference.py ../lean-payroll-ca
```

The first writes `src/data/amounts.rs` from `vectors/amounts.json` and updates `spec-lock.json`. The second writes
`docs/field-reference.md` and the `Spec:` name in each field's doc comment, and stops if the spec has a field that this
crate does not. Then port the changed rules from
the Lean source, one file of `TaxLean/Rules/` to one module of `src/rules/`, and run the tests.
