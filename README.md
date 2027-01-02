# Canadian payroll deductions in Rust

[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/amacgregor/payroll-ca-rs/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/amacgregor/payroll-ca-rs/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/payroll-ca.svg)](https://crates.io/crates/payroll-ca)
[![docs.rs](https://img.shields.io/docsrs/payroll-ca)](https://docs.rs/payroll-ca)

You give `payroll-ca` one pay. It tells you what to withhold and what the employer owes.
After the year, it fills in the T4 and RL-1 slips.

It follows the published formulas of the Canada Revenue Agency (guide T4127) and Revenu Québec (guide TP-1015.F).
Money is in integer cents. The crate has no dependencies, no floating point and no `unsafe`.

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

## What it does

It handles one pay, in any province or territory, for pay dates from January 2024 to December 2027.

* federal and provincial income tax, and Quebec income tax
* CPP or QPP, the second contribution, EI and QPIP, for the employee and the employer
* bonuses and retroactive increases, pay that varies, and commissions with Form TD1X
* Quebec's health services fund, workers' compensation premiums, and the payroll tax of the Northwest Territories and
  Nunavut
* take-home pay

After the year, each kind of work has a module.

| Module | What it does |
|---|---|
| `slips` | T4 and RL-1 slips for one employee's year, from the pays you stored |
| `review` | The CRA's yearly review of the CPP and EI on a slip |
| `summary` | The T4 Summary, and the RL-1 summary for 2024 to 2026 |
| `payroll_tax` | Yearly payroll taxes on employers in four provinces, and the territorial payroll tax for a year |
| `clergy` | The clergy residence deduction of form T1223 |
| `pension` | Past service pension adjustments |

The crate gives you the amounts. It does not write the files that the CRA or Revenu Québec takes, and it files nothing.

## Read these first

| Page | What it has |
|---|---|
| [Guide](docs/guide.md) | An example for each kind of pay. Every example runs as a test |
| [Limits](docs/limits.md) | What the crate assumes, what it leaves to you, what it refuses and what nobody could check |
| [Quebec and the rest of Canada](docs/quebec.md) | How the two agencies' rules differ, and where their calculators differ from their guides |
| [Field reference](docs/field-reference.md) | Every field, with its symbol in T4127 or TP-1015.F |

Start with Limits. The crate does arithmetic and does not replace a payroll professional. Some answers still have to
come from you, such as which benefits are taxable and how many pays the year has.

## How to build a request

`Request::salary` and `Request::commission` start a builder. Add what the pay has, then call `calculate`.

The builder makes a plain `Request` with public fields, so you can also fill the struct in yourself.

```rust
use payroll_ca::{calculate, Edition, Place, Province, Request};

let edition = Edition::for_date(2027, 3, 12).expect("no edition for that date");
let request = Request { union_dues: 2_500, ..Request::new(Place::Other(Province::ON), 26, 250_000) };
let pay = calculate(edition, &request).expect("refused");
```

The fields have plain names, such as `pension_contributions` and `cpp_ytd`. The guides use symbols for the same things.
Each field's doc comment ends with its symbol, such as `Spec: F` or `Spec: D`, so you can look it up in the guide.

[`examples/deductions.rs`](examples/deductions.rs) is a program with eight cases.

Some requests have no meaning under the rules. Those return an `Error`. Match on the variant, because the message can
change.

## Where the rules come from

The rules were first written in Lean 4, in [lean-payroll-ca](https://github.com/amacgregor/lean-payroll-ca). That project
proves properties of the rules and checks them against the governments' calculators. This crate is a port of its
`specVersion` 6.0.0, which is tag `v6.0.0`.

The published formulas decide every amount. Each agency also has a calculator, and the calculators sometimes return
something else. The crate does not follow them.

## Tests

The test cases live in lean-payroll-ca, not in this crate. Point the tests at them.

```sh
PAYROLL_SPEC_VECTORS_DIR=../lean-payroll-ca/vectors cargo test
```

That folder is the default, so a checkout beside this one needs no setting. The tests run 10,663 cases and have to match
every amount. They also check that each of 289 bad requests is refused.

A second test compares random requests with the Lean oracle. Build the oracle in lean-payroll-ca with
`lake build oracle`, then run this.

```sh
PAYROLL_ORACLE=$PWD/../lean-payroll-ca/.lake/build/bin/oracle cargo test --release \
  --test differential --test differential_year_end --test differential_yearly -- --nocapture
```

`PAYROLL_DIFF_CASES` sets the number of requests and `PAYROLL_DIFF_SEED` the seed.

## A new `specVersion`

```sh
python3 scripts/sync_spec.py ../lean-payroll-ca
python3 scripts/field_reference.py ../lean-payroll-ca
```

The first script writes `src/data/amounts.rs` from `vectors/amounts.json` and updates `spec-lock.json`.

The second writes `docs/field-reference.md` and the `Spec:` name in each field's doc comment. It stops if the spec has
a field that this crate lacks.

After that, port the changed rules from the Lean source and run the tests. Each file of `TaxLean/Rules/` has one module
in `src/rules/`.

## Writing the documents

Check the pages with [Vale](https://vale.sh) before you commit.

```sh
vale README.md docs/guide.md docs/limits.md docs/quebec.md
```

Keep sentences under 25 words. Say one thing per sentence, and say it plainly.
