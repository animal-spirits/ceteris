# RFC 0587. Governments buy their own goods

Status: accepted
Date: 2026-12-24
Design sections: 9.6, 8.2, 14.2; money SPEC (Fiscal state), econ SPEC (Three demanders)
Release: 1.0, P5a (#1792, #546, #1348)
Research: sources below

## Summary

With the fiscal system on, a government pays all it spends to its pops, and the pops buy the
government's share of final demand out of what they spend (ADR 0361). Spending on defence and spending on
pensions are then the same act. RFC 0349 D3 took this as a first step (option C) and left the
government as buyer to a later RFC, once a government could buy. It can since ADR 0910.

This RFC moves government consumption to the government's account when `section.fiscal` goes on. The first
month's demand does not change.

## Decisions

### D1. Who buys government consumption while `section.fiscal` is on?

Options:

- A. The government, from its account, under `FINAL_DEMAND`. Its pops stop buying for it: their other
  shares keep their proportions over the money left to them.
- B. The pops, as now. Every category of spending is a cash transfer, against the national accounts, where
  a school or an army is final consumption of the government and only a benefit in cash is a transfer.

Recommendation: A, the option B of RFC 0349 D3.

The goods are the country's government shares g_cg, as before. Among the provinces the budget follows what
the pops of each bought for the government at the start, per person, times the people there now. It buys at
the market price: an energy tax on its own purchases is money it owes itself, so the receipts count it, no
money moves for it and its choice does not see it.

A world built with `with_fiscal`, or whose final demand has no government share, keeps ADR 0361.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1014

### D2. How much does it buy?

Options:

- A. A held part phi_c of what it spends on health, education, defence and general services. The part is
  measured at the start: the government share of the first month's final demand over that spending. The
  rest of those categories, and pensions, social transfers and infrastructure, are paid to pops.
- B. All it spends on those four categories. The budget data and the input-output data do not agree by
  country, so the first month's demand would jump by the gap.
- C. A fixed share of GDP. A `spending` edit would then buy nothing.

Recommendation: A. The four categories are the functions the national accounts class as government
consumption; pensions and social transfers are benefits in cash. A `spending.<country>.<category>` edit buys goods
in the four and pays pops in the others.

Where a country spends less on the four than the government share of final demand, the government takes over
what it can pay for (phi_c = 1) and pops go on buying the rest. The section notes each such country.

Shortcut: infrastructure is investment, not consumption, and its goods are in the investment share. It stays a
payment to pops until public investment is split from private in 7.4 (#1793; done by RFC 0588).

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1015

### D3. When does the money move?

E3 buys before system 232 collects, so a month's purchases need money set aside the month before.

Options:

- A. System 232 sets the month's purchases aside in the account and pays pops the rest; the next E3 spends
  them. What short markets leave unspent stays set aside. At the start the first month's amount moves
  from the pops to the account, in proportion to what each would spend, so the first E3 buys what it would
  have. Debt is minus the balance less the amount set aside, so the money held for purchases earns the
  government no interest.
- B. The government borrows for each E3 and repays at 232. The money the pops no longer spend stays with them, and
  the first month buys the government's goods twice.
- C. As A, but unspent money repays debt. On the CI pack the money the pops can spend drains away, and prices
  fall 2.2% in five years.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1016

## Results

CI pack, one made-up budget for all 32 countries (revenue 36% of GDP, 24% on the four categories),
calibrated prices, 60 months, commit of this PR, 2026-12-24:

| | pops buy (ADR 0361) | governments buy |
|---|---|---|
| World price index, month 60 over month 1 | +0.21% | +0.06% |
| Sales of country 6, month 60 over month 1 | -0.1% | -0.1% |
| Its sales in month 60 with 3% of revenue more on defence from month 25, over the run without | +2.1% | +2.3% |
| The same on pensions | +2.1% | +2.1% |

In 17 of the 32 countries the made-up budget spends less on the four categories than the government share of
final demand, which the pack takes from the input-output tables. The pack's own spending table comes with the next build (#949).

Public services no longer come out of anyone's cash, so transfers are smaller. They are paid per head, and the
purchases were in proportion to spending, so a poor pop's cash falls by more than its bill for public services did. Its services in kind are not
counted as its income.

## Tests

1. Demand on every market in the first month is equal with and without the section, to 1e-9.
2. Each month's budget buys next month's goods, pays pops the rest, and what was not spent stays set aside.
3. A defence edit raises purchases by phi_c of its amount; a pension edit raises none.
4. The amount set aside survives a snapshot, a change of unit and a `money_scale` edit.
5. A government that buys taxed fuel halts nothing and moves no money to itself. (Before, a `final_demand` edit on
   fuel with the energy policy on stopped the run.)

## Sources

- System of National Accounts 2008, chapter 9, paragraphs 9.100 and 9.101: general public services, defence and most
  other functions are collective consumption of the government; most of health and education is individual
  consumption it pays for. Read in the draft for the 39th session of the Statistical Commission:
  https://unstats.un.org/unsd/statcom/39th-session/documents/sna-chapter9-E.pdf
- RFC 0349 D3, RFC 0301 (the three demanders), RFC 0553 D3.

## Earlier decisions this touches

- ADR 0361: holds where the section is off or was opened by `with_fiscal`.
- ADR 0363 and 0871: interest is on minus the balance less the amount set aside.
- ADR 0708: with the government's share gone, the consumption rule covers households and investment (#1348).
- ADR 0873: the budget's transfers are the spending less what is set aside.

## Spec changes

- 9.6, 14.2; money SPEC, Fiscal state; econ SPEC, Three demanders; `specs/SWITCHES.md`, `section.fiscal`.
