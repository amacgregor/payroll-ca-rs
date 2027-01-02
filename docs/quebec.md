# Quebec and the rest of Canada

Outside Quebec, the Canada Revenue Agency (CRA) sets the payroll rules. Inside Quebec there are two agencies.

The CRA publishes guide T4127. It covers federal income tax everywhere, the income tax of every province and
territory except Quebec, the Canada Pension Plan (CPP) and Employment Insurance (EI).

Revenu Québec publishes guide TP-1015.F. It covers Quebec income tax, the Quebec Pension Plan (QPP) and the Quebec
Parental Insurance Plan (QPIP).

So an employer in Quebec answers to both, on every pay. Federal income tax and EI still belong to the CRA there, and
T4127 has its own rules for a Quebec employee.

You don't handle that split yourself. Set the place to `Place::Quebec` and the crate applies both guides in one
calculation. You make one request and get one result.

If you have only done payroll outside Quebec, read this page before your first Quebec pay.

## What is different on a Quebec pay

Federal income tax starts from the same formulas. Then an abatement of 16.5% comes off.

The employee pays into the QPP, not the CPP. The QPP has its own rate and its own yearly maximum.

EI costs less in Quebec. QPIP pays the parental benefits that EI pays elsewhere, so the employee pays a QPIP premium
on top.

These are the employee's rates in the January 2027 edition.

| | Outside Quebec | In Quebec |
|---|---|---|
| Pension plan | CPP, 5.75% | QPP, 6.30% |
| EI | 1.64% | 1.29% |
| QPIP | None | 0.430% |

The employee fills in two claim forms. The federal TD1 is the same as everywhere. Quebec's form TP-1015.3-V takes
the place of a provincial TD1, and its total is a different number. Give that total as `quebec.claim`. Without it
the crate uses Quebec's basic amount.

Quebec also has a deduction for workers. It takes 6% of the pay off taxable income, up to a yearly maximum. T4127
has the Canada employment amount for the same purpose, which is a credit.

The employer pays into Quebec's health services fund. The rate depends on the employer's total payroll for the year,
so the crate needs that figure. Call `health_fund` on the builder.

## Reading the result

The result has the same fields everywhere. Some of them hold something else in Quebec.

| Field | Outside Quebec | In Quebec |
|---|---|---|
| `federal_tax` | Federal tax | Federal tax after the abatement |
| `provincial_tax` | The province's tax | Quebec income tax |
| `cpp` and `cpp2` | CPP and CPP2 | QPP and QPP2 |
| `ei` | EI at the full rate | EI at Quebec's rate |
| `qpip` | 0 | The QPIP premium |
| `health_fund` | `None` | The health services fund, if you gave the payroll |

Federal tax and EI go to the CRA. Quebec income tax, QPP and QPIP go to Revenu Québec.

## Income exactly at a bracket threshold

The two guides put it in different brackets. T4127 uses the higher bracket, and that includes federal tax for an
employee in Quebec. TP-1015.F uses the lower one for Quebec income tax. The crate follows each guide for its own table.

## Inputs that only Quebec has

Revenu Québec's guide has inputs that T4127 does not. They are in `quebec`, and the
[field reference][field-reference-page] lists all of them. You will meet these first.

* `quebec.claim` is the total from form TP-1015.3-V.
* `quebec.pension_contributions` is the deduction for Quebec tax, when it is not the federal one.
* `quebec.taxable_pay` is the pay that Quebec taxes, when it is not the pay that the CRA taxes. Some benefits are
  taxable in Quebec only.
* `qpip_eligible_pay` is the part of the pay that QPIP is on, when it is not the insurable part.

Outside Quebec the crate refuses `quebec.taxable_pay` and `qpip_eligible_pay`. It ignores the other two there.

## A bonus or a retroactive increase

Both guides tax a lump sum apart from the regular pay. They go about it differently.

T4127 works out the year's tax twice, with the lump sum and without it, and withholds the difference. If the year's
taxable income is $5,000 or less it uses flat rates, 10% federal and 5% provincial.

TP-1015.F has two methods and calls the first one "more precise". The crate uses the first.

That method counts the pay periods left in the year, so it needs more from you. Give `quebec.periods_left`, and the
pay and deductions from before this period in the `quebec.accrued_*` fields. If you leave them out, the crate takes
this pay as the first of the year.

Quebec's flat rate is 7%. It applies when the year's pay and lump sums together are not above the basic amount, which
is $19,549 in 2027.

The crate treats a retroactive increase in Quebec as a bonus.

For a bonus with no regular pay, TP-1015.F asks for the estimated income for the rest of the year. The crate
estimates it from `last_regular_pay`.

## Pay that varies

This is for hourly staff, and for anyone whose pay changes from one period to the next.

T4127 calls its method Option 2. It projects the year from the pay so far and takes off the tax already withheld.
Outside Quebec that gives one amount of tax, with no federal part and no provincial part.

In Quebec you get both parts. The federal part comes from Option 2. Quebec tax comes from section 2.2 of TP-1015.F,
which needs the Quebec tax withheld so far this year. Give it as `quebec.tax_ytd`.

## A commission

T4127 uses Form TD1X, where the employee estimates the year's remuneration and expenses. It needs no number of pay
periods.

Quebec income tax does need one. Call `quebec_periods` on the builder with the pay periods in the year and the number
of this one.

Without them the crate still returns federal tax, QPP, EI and QPIP. Quebec tax, total tax and take-home pay come back
as `None`.

## Rounding

T4127 says to round "as each parenthesis is resolved".

TP-1015.F states no rule for income tax. Its worked examples round each product and each quotient to the cent. The
crate follows each guide as written.

TP-1015.F does have a rule for small amounts. QPP or QPIP above zero and under one cent is one cent. T4127 has
nothing like it for CPP and EI, so the crate rounds those to the nearest cent, which can be zero.

## An employee who moves in or out of Quebec

Sometimes one employer moves an employee between Quebec and another province during the year. Call `moved` on the
builder. It takes the contributions to the other plan so far, and the insurable earnings so far.

Three things change after a move.

* CPP and QPP count toward one yearly maximum.
* The EI maximum for the year depends on where the first insurable earnings were paid.
* The tax credit for contributions counts both plans.

## If you compare with the governments' calculators

The CRA has a calculator called PDOC. Revenu Québec has one called WebRAS. Both sometimes return an amount that
their own guide does not give.

The crate follows the guides.

lean-payroll-ca, the project that the rules come from, recorded results from both calculators. PDOC differs from
T4127 in 1,029 of 3,868 results. WebRAS differs from TP-1015.F in 43 of 93.

Those numbers look worse than they are. The cases were picked to find differences. They sit at yearly maximums, or
have a bonus, or follow a move. For regular pay well below the maximums, expect a difference of a cent or none.

You are most likely to see these.

| Where | The guide | The calculator |
|---|---|---|
| A retroactive increase | T4127 taxes it like a bonus | PDOC spreads it over the pay periods that it is for |
| A bonus on very low regular pay | T4127 takes CPP on the pay and the bonus together | PDOC takes no CPP when the pay alone is under the exemption |
| A bonus near a yearly maximum | T4127 sets the tax credits from the contributions | PDOC uses other limits, which change between editions |
| EI after a move | T4127's maximum depends on where the year started | PDOC uses the present province's maximum |
| CPP or EI under one cent | T4127 rounds to the nearest cent | PDOC deducts at least one cent |
| A small lump sum in Quebec | TP-1015.F withholds 7% | WebRAS withholds nothing |
| Pay that varies in Quebec | TP-1015.F limits the deduction for workers to the year's share so far | WebRAS allows the full yearly maximum from the first pay |
| Quebec tax | TP-1015.F's examples round every step | WebRAS rounds only the tax, so it can differ by a cent |
| The health services fund rate | TP-1015.F uses the payroll as it is | WebRAS rounds the payroll first, so the rate can differ by 0.01% |

Neither agency has confirmed that any of these is a mistake.
[disagreements.md](https://github.com/amacgregor/lean-payroll-ca/blob/v6.0.0/docs/disagreements.md) in lean-payroll-ca
has every difference, with an example and its largest effect.

[field-reference-page]: field-reference.md
