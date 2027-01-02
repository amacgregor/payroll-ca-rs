# Changelog

This project follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

## 0.3.0 - 2027-01-02

For `specVersion` 6.0.0 of [lean-payroll-ca](https://github.com/amacgregor/lean-payroll-ca) (tag `v6.0.0`). **Some
results change**, but only when annual income is exactly at a bracket threshold. No amount on file changes.

### Fixed

- Annual income exactly at a threshold is now in the higher bracket of the federal table and of every provincial and
  territorial table outside Quebec, as T4127 says. It was in the lower one. Annual tax changes by up to 93 cents in
  one table. In January 2026, federal tax before credits on $181,440 is $36,932.60, and was $36,933.40.
- Quebec's own table does not change. TP-1015.F puts income at a threshold in the lower bracket.

### Added

- `Boundary`: which bracket has the income that is exactly at a threshold.
- The tests run the 1,044 new cases of `brackets.jsonl`: one cent below, at and one cent above every threshold.

### Changed

- `Table` has a second field, its `Boundary`. Code that builds a `Table` or matches on one must add it.

### Waiting on a publisher

- **An edition for July 2027.** The CRA and Revenu Québec publish one if rates change in July. Until then, pay dates
  from July to December 2027 use the January 2027 amounts.
- **The RL-1 summary for 2027.** Revenu Québec publishes its guide near the end of 2027. Until then, `Rl1Summary`
  refuses 2027. Slips and the CRA's review accept it.
- **Claim amounts by formula with a bonus.** T4127 does not say which income sets the claim amounts. The CRA has given
  no date. The request is refused.
- **Amounts for 2028.** The CRA and Revenu Québec publish them near the end of 2027. Until then,
  `Edition::for_date` returns `None` for 2028.

## 0.2.1 - 2026-12-19

For `specVersion` 5.1.2 of [lean-payroll-ca](https://github.com/amacgregor/lean-payroll-ca) (tag `v5.1.2`). No amount
changes.

### Changed

- The tests run the 96 new cases of `specVersion` 5.1.2. They check the rounding of the labour-sponsored fund credits
  and of Quebec's 7% threshold for pay that varies.
- The random comparison with the Lean oracle now sends mostly valid requests, more of them for Quebec, and some within
  a cent or so of the places where the rules change.

### Waiting on a publisher

- **An edition for July 2027.** The CRA and Revenu Québec publish one if rates change in July. Until then, pay dates
  from July to December 2027 use the January 2027 amounts.
- **The RL-1 summary for 2027.** Revenu Québec publishes its guide near the end of 2027. Until then, `Rl1Summary`
  refuses 2027. Slips and the CRA's review accept it.
- **Claim amounts by formula with a bonus.** T4127 does not say which income sets the claim amounts. The CRA has given
  no date. The request is refused.
- **Amounts for 2028.** The CRA and Revenu Québec publish them near the end of 2027. Until then,
  `Edition::for_date` returns `None` for 2028.

## 0.2.0 - 2026-12-19

For `specVersion` 5.1.1 of [lean-payroll-ca](https://github.com/amacgregor/lean-payroll-ca) (tag `v5.1.1`).

### Added

- `slips`: T4 and RL-1 slips for one employee's year. `YearPay::from_pay` takes a pay from `calculate`.
- `review`: the CRA's yearly review of the CPP and EI on a slip.
- `summary`: the T4 Summary, and the RL-1 summary for 2024 to 2026.
- `payroll_tax`: yearly payroll taxes on employers in British Columbia, Manitoba, Newfoundland and Labrador, and
  Ontario. `TerritorialYear` is the payroll tax of the Northwest Territories and Nunavut for a year.
- `clergy`: the clergy residence deduction of form T1223.
- `pension`: past service pension adjustments, and the pension adjustment for box 52.
- The field reference lists every field of these modules with its name in the spec.
- Tests that compare random requests with the Lean oracle, for each of these modules.

### Changed

- `Error` has new variants for these modules. It is `non_exhaustive`, so a `match` on it needs a `_` arm.

### Waiting on a publisher

- **An edition for July 2027.** The CRA and Revenu Québec publish one if rates change in July. Until then, pay dates
  from July to December 2027 use the January 2027 amounts.
- **The RL-1 summary for 2027.** Revenu Québec publishes its guide near the end of 2027. Until then, `Rl1Summary`
  refuses 2027. Slips and the CRA's review accept it.
- **Claim amounts by formula with a bonus.** T4127 does not say which income sets the claim amounts. The CRA has given
  no date. The request is refused.
- **Amounts for 2028.** The CRA and Revenu Québec publish them near the end of 2027. Until then,
  `Edition::for_date` returns `None` for 2028.

## 0.1.1 - 2026-12-19

### Fixed

- The links between the guide, the limits page, the Quebec page and the field reference now work on docs.rs.

## 0.1.0 - 2026-12-19

For `specVersion` 5.1.0 of [lean-payroll-ca](https://github.com/amacgregor/lean-payroll-ca) (tag `v5.1.0`).

### Added

- The amounts of the six editions from January 2024 to January 2027.
- `Edition::for_date`, and `round_div`.
- `calculate`: income tax, CPP or QPP, EI, QPIP, the employer's share and take-home pay for one pay, in every province and
  territory. It covers bonuses, retroactive increases, pay that varies, commissions, exemptions and moves between Quebec
  and another province.
- `Request::salary` and `Request::commission`, which start a builder for a request.
- `docs/field-reference.md`: every field with its symbol in T4127 or TP-1015.F.
- `docs/limits.md`: what the crate assumes, leaves to the caller, refuses, and could not check.
- `docs/quebec.md`: how Quebec's rules differ, and where the calculators differ from the guides.
- Quebec's health services fund, workers' compensation premiums and the territorial payroll tax for one pay.
