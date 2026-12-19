# Field reference

Every field of a request and of a result, with its name in
[lean-payroll-ca](https://github.com/amacgregor/lean-payroll-ca). That name is the symbol of CRA's T4127 or Revenu
Québec's TP-1015.F where the guide has one, and it is the key in the test cases. `Q` in front of a symbol is for
Quebec's own one: `QE` is `E` in TP-1015.F.

`scripts/field_reference.py` writes this file from `schema/` in lean-payroll-ca. Do not edit it.

Money is in cents. A field that is `Option` has a default, which its description gives.

## The request

### The pay

| Field | Builder method | Spec | What it is |
|---|---|---|---|
| `place` | `salary`, `commission` | `province` | The province or territory of employment. |
| `pay_periods` | `salary`, `quebec_periods` | `P` | Pay periods in the year. A count. |
| `period_number` | `varies` | `n` | The number of this pay period, for pay that varies. A count. |
| `pay` | `salary`, `commission` | `I`, `G` | The part of the pay that income tax is on, without any bonus. Cents. A commission payment, in place of `I`. Cents. |
| `pensionable_pay` | `pensionable_pay` | `PI` | The pensionable part of the pay, without any bonus. The default is the pay. Cents. |
| `insurable_pay` | `insurable_pay` | `IE` | The insurable part of the pay, without any bonus. The default is the pay. Cents. |
| `qpip_eligible_pay` | `qpip_eligible_pay` | `IP` | The QPIP-eligible part of the pay, without any bonus. The default is `IE`. Cents. |
| `whole_pay` | set the field | `GROSS` | The whole pay. Only PDOC uses it. Cents. |
| `cash_pay` | `cash_pay` | `CASH` | What is paid in money. The default is the pay. Cents. |
| `federal_claim` | `federal_claim` | `TC` | Federal claim amount. The default is the full basic amount. Cents. |
| `provincial_claim` | `provincial_claim` | `TCP` | Provincial claim amount. The default is the full basic amount. Cents. |
| `formula_claims` | `claims_by_formula` | `formulaClaims` | Work out `TC` and `TCP` by T4127's formulas when they are not given. |
| `pension_contributions` | `pension_contributions` | `F` | RRSP, RPP and similar deductions from this pay. Cents. |
| `support_payments` | `support_payments` | `F2` | Alimony or support from this pay, or for the year with a commission. Cents. |
| `union_dues` | `union_dues` | `U1` | Union dues for this pay, or for the year with a commission. Cents. |
| `additional_tax` | `additional_tax` | `L` | Extra tax that the employee asked for. It comes off `netPay` and is not in `tax`. Cents. |
| `pensionable_months` | `pensionable_months` | `PM` | Pensionable months in the year. A count. |
| `pensionable_ytd` | `pensionable_ytd` | `PIYTD` | Pensionable earnings so far this year. Cents. |
| `cpp_ytd` | `cpp_ytd` | `D` | CPP, or QPP in Quebec, so far this year. Cents. |
| `cpp2_ytd` | `cpp2_ytd` | `D2` | CPP2 or QPP2 so far this year. Cents. |
| `ei_ytd` | `ei_ytd` | `D1` | EI so far this year. Cents. |
| `insurable_ytd` | `insurable_ytd` | `IEYTD` | Insurable earnings so far this year. Cents. |
| `qpip_ytd` | `qpip_ytd` | `QPIPYTD` | QPIP so far this year. Cents. |
| `other_plan_cpp_ytd` | `moved` | `DT` | After a move, contributions so far to the other plan. Cents. |
| `other_plan_cpp2_ytd` | `moved` | `D2T` | After a move, second contributions so far to the other plan. Cents. |
| `cpp_exempt` | `cpp_exempt` | `CPPX` | Exempt from CPP or QPP. |
| `ei_exempt` | `ei_exempt` | `EIX` | Exempt from EI. |
| `qpip_exempt` | `qpip_exempt` | `QPIPX` | Exempt from QPIP. |
| `pension_income` | `pension_income` | `PENSION` | Pension income. |
| `last_regular_pay` | `last_regular_pay` | `LASTI` | The most recent regular pay, or 0 if there was none. Required with `B` or `RETRO` when `I` is 0. Cents. |
| `earlier_lump_sums` | `earlier_lump_sums` | `B1` | Lump sums paid earlier this year. Cents. |
| `earlier_lump_deductions` | `earlier_lump_sums` | `F4` | Deductions from those lump sums. Cents. |
| `earlier_lump_additional_cpp` | `earlier_lump_sums` | `F5BYTD` | Additional CPP or QPP on those lump sums. Cents. |
| `varies` | `varies` | `option2` | Pay that varies, by T4127 Option 2 and section 2.2 of TP-1015.F. |
| `territorial_pay` | `territorial_pay` | `PTPAY` | The pay that the payroll tax of the Northwest Territories or Nunavut is on. By default, there, all the pay with any lump sum, but not pension income. Cents. |

### A bonus or a retroactive increase: `lump_sum`

| Field | Builder method | Spec | What it is |
|---|---|---|---|
| `lump_sum.amount` | `bonus`, `retroactive` | `B`, `RETRO` | A bonus paid with this pay. Cents. A retroactive increase paid with this pay. Cents. |
| `lump_sum.deductions` | `lump_deductions` | `F3` | Deductions taken from the bonus or the increase. Cents. |
| `lump_sum.retro_periods` | set the field | `RETRON` | Pay periods that a retroactive increase is for. Only PDOC uses it. A count. |

### Pay that varies: `varies`

| Field | Builder method | Spec | What it is |
|---|---|---|---|
| `varies.pay_ytd` | `varies` | `IYTD` | Pay so far this year, for pay that varies. Cents. |
| `varies.periods_total` | `varies` | `NTOTAL` | Pay periods in `S1`, if not `P`. A count. |
| `varies.pension_contributions_ytd` | `varies` | `FYTD` | `F` so far this year. Cents. |
| `varies.support_payments_ytd` | `varies` | `F2YTD` | `F2` so far this year. Cents. |
| `varies.additional_cpp_ytd` | `varies` | `F5AYTD` | Additional CPP or QPP on regular pay so far this year. Cents. |
| `varies.union_dues_ytd` | `varies` | `U1YTD` | `U1` so far this year. Cents. |
| `varies.tax_ytd` | `varies` | `M` | Tax withheld so far on regular pay. In Quebec, federal tax only. Cents. |
| `varies.lump_tax_ytd` | `varies` | `M1` | Tax withheld so far on lump sums. In Quebec, federal tax only. Cents. |
| `varies.pensionable_ytd` | `varies` | `PEYTD` | Pensionable pay so far, for pay that varies. Cents. |
| `varies.insurable_ytd` | `varies` | `IEYTD` | Insurable earnings so far this year. Cents. |
| `varies.qpip_eligible_ytd` | `varies` | `IPYTD` | QPIP-eligible pay so far, for pay that varies. Cents. |

### A commission with Form TD1X: `commission`

| Field | Builder method | Spec | What it is |
|---|---|---|---|
| `commission.annual_remuneration` | `commission` | `I1` | The year's estimated commission pay, from Form TD1X. Cents. |
| `commission.annual_expenses` | `commission` | `E` | The year's estimated commission expenses. Cents. |
| `commission.days_since_last` | `days_since_last` | `N` | Days since the last commission payment. A count. |
| `commission.annual_pension_contributions` | `commission` | `FA` | The year's deductions for a commission employee, such as RRSP. Cents. |
| `commission.annual_pensionable` | `commission` | `PI1` | The pensionable part of `I1`. Cents. |
| `commission.annual_insurable` | `commission` | `IE1` | The insurable part of `I1`. Cents. |
| `commission.annual_qpip_eligible` | `commission` | `IP1` | The QPIP-eligible part of `I1`. Cents. |
| `commission.annual_whole` | `commission` | `GROSS1` | The whole year's pay. Only PDOC uses it. Cents. |

### Less common deductions and credits: `extras`

| Field | Builder method | Spec | What it is |
|---|---|---|---|
| `extras.northern_residents_deduction` | `extras` | `HD` | The year's deduction for living in a prescribed zone. Cents. |
| `extras.other_deductions` | `extras` | `F1` | Other annual deductions that a tax services office authorized. Cents. |
| `extras.federal_credits` | `extras` | `K3` | Other federal credits for the year, as an amount of tax. Cents. |
| `extras.provincial_credits` | `extras` | `K3P` | Other provincial credits for the year, as an amount of tax. Cents. |
| `extras.federal_fund_shares` | `extras` | `FUND` | The year's cost of labour-sponsored fund shares with a federal credit. Cents. |
| `extras.provincial_fund_shares` | `extras` | `FUNDP` | The same with a provincial credit. Cents. |
| `extras.dependants` | `extras` | `DEPENDANTS` | Dependants for Ontario's tax reduction. A count. |

### Quebec only: `quebec`

| Field | Builder method | Spec | What it is |
|---|---|---|---|
| `quebec.claim` | `quebec_claim` | `QE` | Quebec's `E`, the credits from form TP-1015.3-V. The default is the basic amount. Cents. |
| `quebec.fund_shares` | `quebec` | `QQ` | Quebec's `Q` and `Q1`, fund shares bought by deduction. Cents. |
| `quebec.additional_tax` | `quebec` | `QL` | Quebec's `L`, extra tax that the employee asked for. It is in `provTax`. Cents. |
| `quebec.annual_deductions` | `quebec` | `QJ` | Quebec's `J`, annual deductions. Cents. |
| `quebec.authorized_credits` | `quebec` | `QK1` | Quebec's `K1`, annual credits that Revenu Québec authorized. Cents. |
| `quebec.pension_contributions` | `quebec` | `QF` | Quebec's `F`, deductions from this pay. The default is `F`. Cents. |
| `quebec.taxable_pay` | `quebec` | `QI` | The part of the pay that Quebec income tax is on. The default is the pay. Cents. |
| `quebec.periods_left` | `quebec` | `PR` | Pay periods left in the year, with this one, for a Quebec bonus. A count. |
| `quebec.accrued_pay` | `quebec` | `G1` | Regular pay so far this year, for a Quebec bonus. Cents. |
| `quebec.accrued_deductions` | `quebec` | `QF1` | Deductions from it. Cents. |
| `quebec.accrued_workers_deduction` | `quebec` | `H1` | The deduction for workers so far this year. Cents. |
| `quebec.accrued_additional_qpp` | `quebec` | `CSA1` | Additional QPP on regular pay so far this year. Cents. |
| `quebec.pay_ytd` | `quebec` | `QIYTD` | Pay so far for Quebec tax, if not `IYTD`. Cents. |
| `quebec.deductions_ytd` | `quebec` | `QFYTD` | Deductions so far for Quebec tax, if not `FYTD`. Cents. |
| `quebec.additional_qpp_ytd` | `quebec` | `CSAYTD` | Additional QPP on pay so far, if not `F5AYTD`. Cents. |
| `quebec.tax_ytd` | `quebec` | `QM` | Quebec tax withheld so far, for pay that varies. Cents. |
| `quebec.commission` | `quebec` | `COM` | The commission in this pay, for form TP-1015.R.13.1-V. The default is all of `G`. Cents. |
| `quebec.commission_percent` | `quebec` | `COMPCT` | The percentage from form TP-1015.R.13.1-V. Parts per 10,000. |

### The employer's share: `employer`

| Field | Builder method | Spec | What it is |
|---|---|---|---|
| `employer.ei_multiple` | `ei_multiple` | `ER` | The employer's EI multiple. Parts per 10,000. |
| `employer.qpip_ytd` | `employer` | `QPIPRYTD` | The employer's QPIP so far this year. Cents. |
| `employer.health_fund` | `health_fund` | `HSFPAYROLL`, `HSFSECTOR` | The employer's total payroll for the year. Cents. The employer's sector for Quebec's health services fund. |
| `employer.health_fund_pay` | `employer` | `HSFPAY` | The pay that the health services fund is on, if not all of it. Cents. |
| `employer.health_fund_relief` | `health_fund_relief` | `HSFEXEMPT` | The health services fund exemption for agriculture, forestry and fishing, in 2026 and 2027. |
| `employer.workers_comp_rate` | `workers_comp_rate` | `WCBRATE` | The employer's workers' compensation rate. Thousandths of a percent, so $1.30 for each $100 is 1300. |
| `employer.workers_comp_pay` | `employer` | `WCBPAY` | The assessable part of this pay. By default all of it, with any lump sum. Cents. |
| `employer.workers_comp_ytd` | `workers_comp_ytd` | `WCBYTD` | The worker's assessable earnings with this employer before this pay. Cents. |
| `employer.workers_comp_maximum` | `employer` | `WCBMAX` | The year's maximum assessable earnings, if not the one on file. Cents. |

### In another form

| Spec | Here |
|---|---|
| `edition` | `Edition::named`, then pass the edition to `calculate` |
| `date` | `Edition::for_date`, then pass the edition to `calculate` |
| `rules` | Not in this crate, which has the published rules only |

## The result

| Field | Spec | What it is |
|---|---|---|
| `tax` | `tax` | All income tax on the regular pay, without `L`. Cents. |
| `lump_tax` | `bonusTax` | All income tax on the bonus or the increase. Cents. |
| `federal_tax` | `fedTax` | The federal part of `tax`. Cents. |
| `provincial_tax` | `provTax` | The provincial part of `tax`. In Quebec, Quebec income tax. Cents. |
| `federal_lump_tax` | `fedBonus` | The federal part of `bonusTax`. Cents. |
| `provincial_lump_tax` | `provBonus` | The provincial part of `bonusTax`. Cents. |
| `cpp` | `C` | CPP, or QPP in Quebec. Cents. |
| `cpp2` | `C2` | CPP2, or QPP2 in Quebec. Cents. |
| `ei` | `EI` | EI premium. Cents. |
| `qpip` | `QPIP` | QPIP premium. Quebec only. Cents. |
| `employer_cpp` | `employerC` | The employer's CPP or QPP. Cents. |
| `employer_cpp2` | `employerC2` | The employer's CPP2 or QPP2. Cents. |
| `employer_ei` | `employerEI` | The employer's EI. Cents. |
| `employer_qpip` | `employerQPIP` | The employer's QPIP. Quebec only. Cents. |
| `health_fund` | `HSFRATE`, `HSF` | Health services fund rate. Basis points, so 165 is 1.65%. Health services fund contribution. Cents. |
| `workers_comp` | `WCBBASE`, `WCB` | What the workers' compensation premium is on. Cents. Workers' compensation premium, which the employer pays. Cents. |
| `territorial_tax` | `payrollTax` | The payroll tax of the Northwest Territories or Nunavut, which the employee pays. Cents. |
| `net_pay` | `netPay` | What is paid in money, less every amount above that the employee pays. It can be negative. Cents. |

The spec's oracle also reports the steps between, such as `A`, `T1` and `K2`. This crate does not.
