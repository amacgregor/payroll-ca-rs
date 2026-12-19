# Changelog

This project follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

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
