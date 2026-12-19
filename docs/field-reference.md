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

## Year-end and yearly work

These are in their own modules. What each field is comes from its doc comment.

### T4 and RL-1 slips

Module `slips`.

#### `Year`

| Field | Spec | What it is |
|---|---|---|
| `year` | `year` | The calendar year. |
| `pay_periods` | `P` | Pay periods in the year. |
| `pensionable_months` | `PM` | Months in the year for which CPP is required. It stays 12 for an employee hired or let go during the year. |
| `ei_multiple` | `ER` | The employer's EI multiple in parts per 10,000: 14000 unless the employer has a reduced rate. |
| `pays` | `pays` | Every pay, in order. |
| `plans` | `plans` | The employer's pension plans, with the employee's year in each, for box 52. |
| `died` | `died` | Whether the employee died in the year. Then there is no box 52. |
| `cpp_election_filed` | `CPT30` | Whether the employee filed form CPT30, or has work in types C to O of form CPT20. Then box 28 has no mark for CPP. |
| `dental_benefits_code` | `dental` | Box 45, dental benefits offered on December 31: 1 none, 2 the employee, 3 the employee, spouse and children, 4 the employee and spouse, 5 the employee and children. |
| `employment_code` | `work` | Box 29, the employment code. |
| `compensation` | `compensation` | The employee's earnings for the limit on the pension adjustment, if not the total of box 14. Only with `plans`. |

#### `YearPay`

| Field | Spec | What it is |
|---|---|---|
| `place` | `province` | Where the employee worked. |
| `employment_income` | `I` | Employment income for box 14, with taxable benefits and any bonus. |
| `pensionable_pay` | `PI` | Pensionable earnings, if not `employment_income`. |
| `insurable_pay` | `IE` | EI insurable earnings, if not `employment_income`. |
| `qpip_eligible_pay` | `IP` | QPIP insurable earnings, if not the EI insurable earnings. Quebec only. |
| `federal_tax` | `fedTax` | Federal income tax withheld, with the tax on any bonus. |
| `provincial_tax` | `provTax` | Provincial income tax withheld, with the tax on any bonus. Quebec's goes on the RL-1 slip and not on the T4 slip. |
| `cpp` | `C` | CPP withheld, or QPP in Quebec. |
| `cpp2` | `C2` | CPP2 withheld, or QPP2 in Quebec. |
| `ei` | `EI` | EI premium withheld. |
| `qpip` | `QPIP` | QPIP premium withheld. Quebec only. |
| `pension_contributions` | `RPP` | The employee's contributions to a registered pension plan. |
| `union_dues` | `U1` | Union dues. |
| `donations` | `DONATIONS` | Donations to registered charities, taken from the pay. |
| `lump_alone` | `alone` | Whether this is a bonus or a retroactive increase paid with no regular pay. |
| `other_information` | `codes` | Amounts for "Other information" of the T4 slip, by code. `employment_income` includes those that are in box 14 too. |
| `quebec_income` | `QI` | Income for box A of the RL-1 slip, if not `employment_income`. Quebec only. |
| `quebec_boxes` | `boxes` | Amounts for boxes J to W of the RL-1 slip, by letter. Quebec only. |
| `other_income` | `O` | Amounts for box O of the RL-1 slip, by kind, such as `"RJ"` for a retiring allowance. Quebec only. |
| `quebec_codes` | `rl1Codes` | Amounts for the blank boxes of the RL-1 slip, by code, such as `"A-1"`. Quebec only. |
| `days_worked` | `days` | Days worked in the week by a driver, barber or hairdresser, to estimate the insurable earnings. |
| `catch` | `catch` | A fisher's part of a catch. |

#### `Catch`

| Field | Spec | What it is |
|---|---|---|
| `Owner`, `Crew` | `type` | One variant for each value. |
| `gross` | `gross` | The value that the share is of. |
| `crew` | `crew` | What the other crew members get. |
| `wages` | `wages` | What employees get. |
| `share` | `share` | This fisher's share. |

#### `Plan`

| Field | Spec | What it is |
|---|---|---|
| `MoneyPurchase`, `ProfitSharing`, `DefinedBenefit` | `type` | One variant for each value. |
| `contributions` | `contributions` | Contributions by the employer. |
| `forfeitures` | `forfeitures` | Forfeited amounts allocated to the employee. |
| `surplus` | `surplus` | Surplus allocated to the employee. |
| `paid_out` | `paidOut` | Amounts paid out to the employee. |
| `benefit` | `benefit` | The benefit earned in the year. |
| `offset` | `offset` | $600, or this plan's share of it. |

#### `Slips`

| Field | Spec | What it is |
|---|---|---|
| `t4` | `slips` | One T4 slip for each province of employment, in the order that the provinces first have a pay. |
| `rl1` | `rl1` | The RL-1 slip, if there was a pay in Quebec. A worker who is not an employee has one only with fees that had Quebec income tax withheld, or commissions. |
| `review` | `check` | The CRA's yearly check of the slips together. For the pays in Quebec it is for EI only. |
| `pension_limits` | `pension` | The limits on the pension adjustment. With `plans`, unless the employee died. |

#### `T4`

| Field | Spec | What it is |
|---|---|---|
| `place` | `box10` | Box 10, the province of employment. |
| `employment_income` | `box14` | Box 14, employment income. |
| `cpp` | `box16` | Box 16, the employee's CPP contributions. |
| `cpp2` | `box16A` | Box 16A, the employee's CPP2 contributions. |
| `qpp` | `box17` | Box 17, the employee's QPP contributions. |
| `qpp2` | `box17A` | Box 17A, the employee's QPP2 contributions. |
| `ei` | `box18` | Box 18, the employee's EI premiums. |
| `pension_contributions` | `box20` | Box 20, contributions to a registered pension plan. |
| `income_tax` | `box22` | Box 22, income tax deducted, without Quebec's. |
| `insurable_earnings` | `box24` | Box 24, EI insurable earnings, up to the maximum. |
| `pensionable_earnings` | `box26` | Box 26, CPP or QPP pensionable earnings, up to the second maximum. |
| `cpp_exempt` | `box28` | Box 28, the mark for CPP or QPP: no pay was subject to it. |
| `ei_exempt` | `box28` | Box 28, the mark for EI. |
| `qpip_exempt` | `box28` | Box 28, the mark for QPIP. |
| `employment_code` | `box29` | Box 29, the employment code. |
| `union_dues` | `box44` | Box 44, union dues. |
| `dental_benefits_code` | `box45` | Box 45, dental benefits offered, from 1 to 5. |
| `donations` | `box46` | Box 46, donations. |
| `pension_adjustment` | `box52` | Box 52, the pension adjustment: this slip's share, in whole dollars. |
| `qpip` | `box55` | Box 55, the employee's QPIP premiums. |
| `qpip_insurable_earnings` | `box56` | Box 56, QPIP insurable earnings. Blank if the same as box 14 or over the maximum. |
| `other_information` | `codes` | The amounts under "Other information", by code, in rising order. |

#### `Rl1`

| Field | Spec | What it is |
|---|---|---|
| `employment_income` | `boxA` | Box A, employment income. |
| `qpp` | `boxBA` | Box B.A, the employee's QPP contributions. |
| `qpp2` | `boxBB` | Box B.B, the employee's QPP2 contributions. The guide says to leave it blank if the employee did not reach the maximum of box B.A. This has what was withheld. |
| `ei` | `boxC` | Box C, the employee's EI premiums. |
| `pension_contributions` | `boxD` | Box D, contributions to a registered pension plan. |
| `income_tax` | `boxE` | Box E, Quebec income tax withheld. |
| `union_dues` | `boxF` | Box F, union dues. |
| `pensionable_earnings` | `boxG` | Box G, pensionable earnings, up to the first QPP maximum, or the second if box B.B has an amount. |
| `qpip` | `boxH` | Box H, the employee's QPIP premiums. |
| `qpip_insurable_earnings` | `boxI` | Box I, QPIP insurable earnings, up to the maximum. |
| `donations` | `boxN` | Box N, donations. |
| `other_income` | `boxO` | Box O, other income. |
| `other_income_code` | `codeO` | The code for box O: the kind of income, or `"RZ"` for more than one kind. |
| `lettered_boxes` | `boxJ`, `boxK`, `boxL`, `boxM`, `boxP`, `boxQ`, `boxR`, `boxS`, `boxT`, `boxV`, `boxW` | Boxes J to W that have an amount, by letter: J, K, L, M, P, Q, R, S, T, V and W. |
| `blank_box_codes` | `codes` | The amounts for the blank boxes, by code. Four fit on one slip. `B-1`, `B-2` and `G-2` have the CPP, the CPP2 and the pensionable earnings on the T4 slips of the other provinces. With more than one kind of income in box O, each has a code that starts with `RZ-`. |

#### `PensionLimits`

| Field | Spec | What it is |
|---|---|---|
| `maximum` | `most` | The lesser of the money purchase limit and 18% of earnings. |
| `excess` | `over` | How far the pension adjustment is over `maximum`. |
| `profit_sharing_maximum` | `profitSharingMost` | The lesser of half the money purchase limit and 18% of earnings. |
| `profit_sharing_excess` | `profitSharingOver` | How far the credits of the deferred profit sharing plans are over `profit_sharing_maximum`. |

### The CRA's yearly review

Module `review`.

#### `Slip`

| Field | Spec | What it is |
|---|---|---|
| `year` | `year` | The calendar year. |
| `place` | `province` | Box 10, the province of employment on the slip. |
| `pensionable_months` | `PM` | Months in the year for which CPP is required. It stays 12 for an employee hired or let go during the year. If less, give `pay_periods` and `pensionable_pays`. Not in Quebec. |
| `pay_periods` | `P` | Pay periods in the year. Not in Quebec. |
| `pensionable_pays` | `n` | Pays with pensionable earnings, without a bonus paid on its own. With `None` for it and for `pay_periods`, the whole year. Not in Quebec. |
| `cpp` | `box16` | Box 16, the employee's CPP contributions. Not in Quebec. |
| `cpp2` | `box16A` | Box 16A, the employee's CPP2 contributions. Not in Quebec. |
| `ei` | `box18` | Box 18, the employee's EI premiums. |
| `insurable_earnings` | `box24` | Box 24, EI insurable earnings. |
| `pensionable_earnings` | `box26` | Box 26, CPP pensionable earnings. Not in Quebec. |
| `ei_multiple` | `ER` | The employer's EI multiple in parts per 10,000: 14000 unless the employer has a reduced rate. |

#### `Review`

| Field | Spec | What it is |
|---|---|---|
| `cpp_required` | `C` | The employee's CPP that the earnings require. |
| `cpp_short` | `shortC` | How much the CPP on the slip is below it. |
| `cpp_over` | `overC` | How much the CPP on the slip is above it. |
| `cpp2_required` | `C2` | The employee's CPP2 that the earnings require. |
| `cpp2_short` | `shortC2` | How much the CPP2 on the slip is below it. |
| `cpp2_over` | `overC2` | How much the CPP2 on the slip is above it. |
| `ei_required` | `EI` | The employee's EI that the earnings require. |
| `ei_short` | `shortEI` | How much the EI on the slip is below it. |
| `ei_over` | `overEI` | How much the EI on the slip is above it. |
| `owed` | `owed` | What the employer owes: the employee's and the employer's shares of everything short. Amounts over are not taken off. |

### The T4 Summary and the RL-1 summary

Module `summary`.

#### `T4Summary`

| Field | Spec | What it is |
|---|---|---|
| `year` | `year` | The calendar year. |
| `employment_income` | `box14` | Total of box 14, employment income. |
| `cpp` | `box16` | Total of box 16, the employees' CPP contributions. |
| `cpp2` | `box16A` | Total of box 16A, the employees' CPP2 contributions. |
| `ei` | `box18` | Total of box 18, the employees' EI premiums. |
| `pension_contributions` | `box20` | Total of box 20, contributions to registered pension plans. |
| `income_tax` | `box22` | Total of box 22, income tax deducted. |
| `pension_adjustment` | `box52` | Total of box 52, pension adjustments. It is in whole dollars. |
| `ei_multiple` | `ER` | The employer's EI multiple in parts per 10,000: 14000 unless the employer has a reduced rate. |
| `paid` | `paid` | Line 82, what was sent to the CRA for the year. |

#### `T4SummaryResult`

| Field | Spec | What it is |
|---|---|---|
| `employment_income` | `line14` | Line 14, employment income. |
| `cpp` | `line16` | Line 16, the employees' CPP contributions. |
| `cpp2` | `line16A` | Line 16A, the employees' CPP2 contributions. |
| `ei` | `line18` | Line 18, the employees' EI premiums. |
| `employer_ei` | `line19` | Line 19, the employer's EI premiums. |
| `pension_contributions` | `line20` | Line 20, contributions to registered pension plans. |
| `income_tax` | `line22` | Line 22, income tax deducted. |
| `employer_cpp` | `line27` | Line 27, the employer's CPP contributions. |
| `employer_cpp2` | `line27A` | Line 27A, the employer's CPP2 contributions. |
| `pension_adjustment` | `line52` | Line 52, pension adjustments. |
| `total_due` | `line80` | Line 80, total deductions reported: both shares of CPP, CPP2 and EI, and the income tax. |
| `paid` | `line82` | Line 82, what was sent to the CRA. |
| `overpayment` | `line84` | Line 84, the overpayment, if more was sent than line 80. |
| `balance` | `line86` | Line 86, the balance due, if less was sent than line 80. |

#### `Rl1Summary`

| Field | Spec | What it is |
|---|---|---|
| `year` | `year` | The calendar year, from 2024 to 2026. |
| `employment_income` | `A` | Total of box A of the RL-1 slips, employment income. |
| `qpp` | `BA` | Total of box B.A of the RL-1 slips, the employees' QPP contributions. |
| `qpp2` | `BB` | Total of box B.B of the RL-1 slips, the employees' QPP2 contributions. |
| `qpip` | `H` | Total of box H of the RL-1 slips, the employees' QPIP premiums. |
| `qpip_insurable_earnings` | `I` | Total of box I of the RL-1 slips, QPIP insurable earnings. |
| `income_tax` | `E` | Total of box E of the RL-1 slips, Quebec income tax. |
| `rl25_income_tax` | `tax25` | Quebec income tax on RL-25 slips (box I). |
| `other_income_tax` | `tax2` | Quebec income tax on RL-2 slips (box J) and RL-32 slips (box D). |
| `qpp_paid` | `paidQPP` | Line 44, QPP reported for the year. |
| `qpip_paid` | `paidQPIP` | Line 45, QPIP reported for the year. |
| `income_tax_paid` | `paidTax` | Line 46, Quebec income tax reported for the year. |
| `health_fund_paid` | `paidHSF` | Line 56, health services fund contributions reported for the year. |
| `labour_standards_paid` | `paidLabour` | What was already paid of the contribution related to labour standards. |
| `total_payroll` | `HSFPAYROLL` | Line 50.1, total payroll, with that of associated employers. It sets the rate of the health services fund. |
| `health_fund_pay` | `HSFPAY` | Line 51, the pay that the health services fund is on, if not `employment_income`. |
| `sector` | `HSFSECTOR` | The employer's sector for the health services fund. |
| `health_fund_relief` | `HSFEXEMPT` | The health services fund's exemption for agriculture, forestry and fishing, in 2026 and 2027. |
| `investment_project_pay` | `project` | Line 52 for a large investment project: pay that has no contribution to the health services fund. |
| `labour_standards_pay` | `labour` | The pay for the contribution related to labour standards. It is needed: `Total(0)` for an employer that owes none. |
| `labour_standards_type` | `labourType` | Line 60.1, for 2024 only: 1 a municipality, metropolitan community or public transit authority, 2 a school service centre, school board or educational institution, 3 a daycare centre, 4 a public health and social services institution. The rate is then 0.05%. |
| `skills_fund_payroll` | `trainingPay` | Line 71, total payroll for the workforce skills development fund, if not `employment_income`. |
| `training_spent` | `training` | Eligible training expenditures this year. |
| `training_carried` | `trainingCarried` | Eligible training expenditures left from earlier years. |
| `training_certificate` | `certificate` | Whether the employer has a training initiative quality certificate, and so owes nothing to the workforce skills development fund. |

#### `Rl1SummaryResult`

| Field | Spec | What it is |
|---|---|---|
| `qpp` | `line21` | Line 21, the employees' QPP contributions. |
| `employer_qpp` | `line22` | Line 22, the employer's QPP contributions. |
| `qpp2` | `line23` | Line 23, the employees' QPP2 contributions. |
| `employer_qpp2` | `line24` | Line 24, the employer's QPP2 contributions. |
| `qpp_total` | `line25` | Line 25, the total of QPP. |
| `qpip` | `line28` | Line 28, the employees' QPIP premiums. |
| `employer_qpip` | `line29` | Line 29, the employer's QPIP premiums. |
| `qpip_total` | `line30` | Line 30, the total of QPIP. |
| `income_tax` | `line35` | Line 35, Quebec income tax on RL-1 and RL-25 slips. |
| `other_income_tax` | `line36` | Line 36, Quebec income tax on RL-2 and RL-32 slips. |
| `income_tax_total` | `line37` | Line 37, the total of Quebec income tax. |
| `deductions_total` | `line38` | Line 38, the total of QPP, QPIP and Quebec income tax. |
| `deductions_paid` | `line47` | Line 47, what was reported of them for the year. |
| `deductions_balance` | `line48` | Line 48, the balance of QPP, QPIP and Quebec income tax. |
| `health_fund_pay` | `line51` | Line 51, the pay that the health services fund is on. |
| `health_fund_exempt_pay` | `line52` | Line 52, the part of it that has no contribution. |
| `health_fund_exempt_code` | `code52` | The code of line 52: `"01"` for the full exemption for agriculture, forestry and fishing, `"02"` for half, `"06"` for a large investment project. |
| `health_fund_subject_pay` | `line53` | Line 53, the pay that has a contribution. |
| `health_fund_rate` | `line54` | Line 54, the rate of the contribution, in hundredths of a percent. |
| `health_fund` | `line55` | Line 55, the contribution to the health services fund. |
| `health_fund_balance` | `line57` | Line 57, the balance of the contribution to the health services fund. |
| `labour_standards` | `line63` | Line 63, the contribution related to labour standards. |
| `labour_standards_balance` | `line65` | Line 65, the balance of the contribution related to labour standards. |
| `skills_fund_payroll` | `line71` | Line 71, total payroll for the workforce skills development fund. `None` for an employer with a certificate or a payroll of $2,000,000 or less, which owes nothing. |
| `skills_fund_required` | `line73` | Line 73, the training expenditures that the law requires: 1% of the payroll. |
| `skills_fund_training` | `line74` | Line 74, the eligible training expenditures that count this year. |
| `skills_fund` | `line75` | Line 75, the contribution to the workforce skills development fund. |
| `training_left` | `trainingLeft` | Training expenditures left for later years. An employer under the threshold can use this year's expenditures next year, but not older ones. `None` with a certificate. |
| `balance` | `line80` | Line 80, the balance of the summary: lines 48, 57, 65 and 75. |

### Yearly payroll taxes on employers

Module `payroll_tax`.

#### `Employer`

| Field | Spec | What it is |
|---|---|---|
| `year` | `year` | The calendar year. |
| `province` | `province` | The province of the tax. |
| `payroll` | `payroll` | Total remuneration in the province for the year. |
| `charity` | `charity` | A registered charity in Ontario, or a charity or non-profit employer in British Columbia. There, give each qualifying location apart. |
| `exemption_eligible` | `eligible` | `false` for an employer that Ontario gives no exemption, such as a public body. |
| `group` |  | The associated employers, if this one is counted with others. |
| `days_in_province` | `days` | Days in the year with a permanent establishment in the province, if not all. In Ontario, the days while eligible. |
| `group_days` | `groupDays` | With `group`: the group's days, if not all of the year. In Ontario the most days of any member, and in British Columbia the days on which at least one member had a permanent establishment there. |

#### `Group`

| Field | Spec | What it is |
|---|---|---|
| `payroll` | `groupPayroll` | The payroll of all the associated employers, with this one. |
| `exemption_share` | `exemptionShare` | This employer's share of the group's exemption, 0 if there is no agreement. |

#### `Tax`

| Field | Spec | What it is |
|---|---|---|
| `exemption` | `exemption` | The exemption that was used. |
| `taxable` | `taxable` | The part of the payroll that the rate is on. |
| `rate` | `rate` | The rate, in thousandths of a percent: 1950 is 1.95%. |
| `tax` | `tax` | The tax for the year. |

#### `TerritorialYear`

| Field | Spec | What it is |
|---|---|---|
| `remuneration` | `remuneration` | All the remuneration from that employer in the year. |
| `outside` | `outside` | Whether the employee normally works outside the territory: the position requires it for more than half of the days. `None` is yes when `worked` is less than half of `employed`. |

#### `TerritoryDays`

| Field | Spec | What it is |
|---|---|---|
| `worked` | `days` | Days worked in the territory, with parts of days. |
| `employed` | `employed` | Days employed by that employer in the year. |

#### `TerritorialTax`

| Field | Spec | What it is |
|---|---|---|
| `taxable` | `share` | The remuneration that the tax is on. |
| `tax` | `tax` | The tax for the year. |

### The clergy residence deduction

Module `clergy`.

#### `Residence`

| Field | Spec | What it is |
|---|---|---|
| `income` | `income` | Income from the employment, with any housing benefit or allowance. Line 1 of form T1223. |
| `months` | `months` | Months in the employment, from 0 to 12. Line 3 of form T1223. |
| `home_cost` | `cost` | Rent or fair rental value, with utilities, of a home that the employee rents or owns. Line 6 of form T1223. |
| `other_claims` | `claimed` | Other amounts claimed for the same home. Line 7 of form T1223. |
| `provided_benefit` | `provided` | The benefit, if the employer provides the home. It is part of `income`. |

#### `Deduction`

| Field | Spec | What it is |
|---|---|---|
| `third_of_income` | `line2` | A third of the income. Line 2 of form T1223. |
| `monthly_allowance` | `line4` | $1,000 a month, up to $10,000. Line 4 of form T1223. |
| `deduction_limit` | `line5` | The most for a home that the employee rents or owns: the larger of the two. Line 5 of form T1223. |
| `net_cost` | `line8` | The cost less what is claimed. Line 8 of form T1223. |
| `own_home_deduction` | `line10` | The deduction for a home that the employee rents or owns. Line 10 of form T1223. |
| `deduction` | `deduction` | The whole deduction. |
| `taxable` | `taxable` | The year's income that tax and CPP are on. |

### Past service pension adjustments

Module `pension`.

#### `PastService`

| Field | Spec | What it is |
|---|---|---|
| `year` | `year` | The year of the event. |
| `years` | `years` | The past years, each one once. |
| `method` | `method` | How the adjustment is worked out. |
| `transfers` | `transfers` | Qualifying transfers, for the basic and the modified method. |
| `excess_transfers` | `excess` | Excess money purchase transfers, for the basic method. |
| `non_vested_credit` | `nonVested` | The pension credit that the rule for the year of termination took off, for the modified method. |
| `benefits_paid` | `paid` | Benefits since 1990 already paid or transferred elsewhere, for the modified method. |
| `other_assets` | `assets` | Assets in the employee's RRSPs, RRIFs and money purchase plans, for an individual plan. |
| `service_years` | `service` | Years of past service, for an individual plan. |
| `age` | `age` | The employee's age, 19 or more, for an individual plan. |
| `liability` | `liability` | The actuarial liability of the past service, for an individual plan. |
| `unused_room` | `room` | Unused RRSP room at the end of the year before. It can be negative. With it, the result says whether CRA can certify the adjustment. |
| `accumulated_adjustments` | `accumulated` | PSPAs already counted this year. It needs `unused_room`. |
| `qualifying_withdrawals` | `withdrawals` | Qualifying withdrawals. It needs `unused_room`. |
| `adjustment_reversal` | `reversal` | Pension adjustment reversal. It needs `unused_room`. |

#### `PastYear`

| Field | Spec | What it is |
|---|---|---|
| `year` | `year` | The past year, from 1995 to the year of the event. |
| `benefit_before` | `before` | Benefit earned in the year, before the event. |
| `benefit_after` | `after` | Benefit earned in the year, after the event. |

#### `PastServiceAdjustment`

| Field | Spec | What it is |
|---|---|---|
| `credits_after` | `after` | Pension credits with the benefits after the event. |
| `credits_before` | `before` | Pension credits with the benefits before it. |
| `adjustment` | `pspa` | The past service pension adjustment. |
| `required_transfer` | `transfer` | The qualifying transfer that an individual plan needs. `None` for the other methods. |
| `certification` |  | CRA's certification, if the request has `unused_room`. |

#### `Certification`

| Field | Spec | What it is |
|---|---|---|
| `maximum` | `most` | The most that CRA can certify. It can be negative. |
| `certified` | `certified` | Whether the adjustment is within it. |
| `withdrawal_needed` | `withdrawal` | The smallest qualifying withdrawal that would get it certified. |
