# Limits

Read this before you rely on the crate.

The crate does arithmetic. It follows two published guides, the CRA's T4127 and Revenu Québec's TP-1015.F. It is
not a payroll professional, and nothing here is advice on tax law.

## What it covers

It works out one pay at a time, in every province and territory.

Pay dates run from January 1, 2024 to December 31, 2027. Outside that range `Edition::for_date` returns `None`.
Don't borrow another year's amounts when that happens.

No edition for July 2027 exists yet. Pay dates from July to December 2027 use the January 2027 amounts. If the CRA
publishes a July edition, a later version of this crate has to add it. Check for one before you run those pays.

The date lookup does not check that the day exists. February 30 gets the edition for February.

The crate keeps nothing between calls. It has no record of the last pay, so you tell it what the year has held so
far.

## What you decide

Some answers have to come from you, because the crate cannot know them.

You decide which benefits are taxable, pensionable or insurable. The CRA's benefits chart has the answers. Enter the
three parts as `pay`, `pensionable_pay` and `insurable_pay`.

You set the number of pays in the year. Use the real number, from the start of the year. With 27 biweekly pays and
`pay_periods` of 26, CPP for the year comes out about $7.74 short in 2027.

You supply the year so far, which is the contributions and earnings before this pay. The result is only as right as
those figures.

You supply the workers' compensation rate. Each board sets it for each employer. Each board also has its own list
of pay that is not assessable, so set `employer.workers_comp_pay` when some of the pay is on that list.

For Quebec's health services fund you give the employer's total payroll for the year and its sector. You also decide
whether the exemption for agriculture, forestry and fishing applies.

In the Northwest Territories and Nunavut the employee pays a 2% payroll tax. For an employee who works both inside
and outside, set `territorial_pay` to the part of the pay that the tax is on.

For clergy, take the residence deduction off before you call the crate.

## What it does not do

* Year-end work. That means T4 and RL-1 slips, their summaries, and the CRA's yearly review of slips.
* Yearly payroll taxes on employers, such as Ontario's Employer Health Tax.
* Pension adjustments and past service adjustments.

lean-payroll-ca, the project that the rules come from, has all three. This crate does not have them yet.

The crate also leaves these out.

* Employees outside every province and territory. `Place` has the ten provinces and the three territories.
* Employees in Quebec who work abroad and stay in the QPP.
* Corrections. Every amount must be zero or more, so the crate cannot reverse a pay.
* A second job. Each request is one employer's pay, and the crate knows nothing about what another employer withheld.
* The steps of the calculation. You get what to withhold and what to remit. You don't get T4127's factors, such as
  `A`, `K2` and `T1`. The oracle in lean-payroll-ca reports those.

## What it refuses

Some requests have no meaning under the rules. For those, `calculate` returns an `Error` and does not guess.

These are the ones that surprise people.

| Request | Why it is refused |
|---|---|
| A bonus with no regular pay, without `last_regular_pay` | T4127 says to use the most recent regular pay. Without it the bonus would be taxed as the year's only income |
| `claims_by_formula` with a bonus | T4127 does not say which income sets the claim amounts when a bonus is paid |
| `claims_by_formula` with pay that varies | The same |
| A commission with a bonus, or with pay that varies | Form TD1X already has the whole year's income |
| A commission outside Quebec with `pay_periods` | T4127 does not use it for a commission |
| A move without `insurable_ytd` | The EI maximum after a move depends on it. Give 0 if there is none |
| Deductions from a bonus that are more than what is left of it | CPP, EI and tax come off the bonus first |
| `qpip_eligible_pay`, `quebec.taxable_pay` or `qpip_exempt` outside Quebec | It would have no effect, and is probably a mistake |
| The health services fund exemption before 2026 or after 2027 | The exemption exists only in those years |
| Workers' compensation in a year with no maximum on file | Give `employer.workers_comp_maximum` |
| `pay_periods` over 366, or `pensionable_months` over 12 | No year has more |

Match on the error's variant. The message can change from one version to the next.

## Where the guides leave a choice

The guides don't settle everything. Here is what the crate does in each open spot.

T4127 does not say how to round Option 2, its method for pay that varies. The crate rounds as in Option 1.

T4127 says to round "as each parenthesis is resolved". The crate rounds each product of a rate and an amount to the
cent. The CRA's calculator fits that reading.

T4127 recommends a credit on at least the CPP paid so far. It names all the CPP there. Its own formula for pay that
varies uses only the base part, and the crate uses the base part too.

TP-1015.F has two methods for a lump sum. The crate uses the first, which the guide calls "more precise". It treats a
retroactive increase in Quebec as a bonus.

For a bonus with no regular pay in Quebec, TP-1015.F asks for the estimated income for the rest of the year. The
crate estimates it from `last_regular_pay`.

An employee who is exempt from a plan gets no tax credit for that plan. The crate ignores the amounts so far for it.

No workers' compensation board that the project read says how to round one pay's premium. The crate rounds to the
cent.

TP-1015.F does not say how to round the health services fund contribution. The crate rounds half up.

## What nobody could check

The crate matches lean-payroll-ca on every case. That project checks its rules against the CRA's calculator, PDOC,
and Revenu Québec's, WebRAS, wherever it can.

For some rules it could not. The calculator has no such field, or no longer offers the year.

* Pay that varies. PDOC does not have Option 2.
* Credits for labour-sponsored fund shares. PDOC has no field for them.
* Claim amounts that depend on income, which is `claims_by_formula`. PDOC uses the amount that you type.
* A CPP or EI exemption that starts during the year.
* Quebec income tax for 2024 and 2025. WebRAS no longer offers those years, so the guide's worked examples stand in.
* Quebec tax on a retroactive increase.
* Quebec tax on a bonus with no regular pay. WebRAS refuses a pay of zero.
* Quebec tax on income earned on a reserve.
* The payroll tax of the Northwest Territories and Nunavut. PDOC leaves it out, so its take-home pay is higher by 2%
  of the pay.

## How it is tested

The crate runs the 6,845 per-pay cases of lean-payroll-ca and has to match every amount. It also has to refuse each
of that project's 101 bad requests.

A second test makes up random requests and sends each one to the Lean oracle and to the crate. The two have to
agree. It has run on 720,000 requests with no difference.

Those random requests go up to $300,000 for one pay. Larger amounts are untested. The arithmetic is 64-bit and is not
checked for overflow, so an amount far beyond any real pay can panic or give a wrong result.

lean-payroll-ca also proves, in Lean, that take-home pay is never negative. The proof is narrow. It covers January
2027 outside Quebec, on weekly, biweekly, semi-monthly and monthly pay, with the basic claim amounts and nothing so
far in the year. Quebec, the other editions and other numbers of pay periods have no such proof.
