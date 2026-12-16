# RFC 0474. Inputs of the 2000 regimes and targets

Status: accepted
Date: 2026-12-13
Design sections: 9.2, 16; money SPEC (Equations); fills gaps in ADRs 0677 and 0680
Release: 1.0, P5a (#947)
Research: [Central banks on 1 January 2000: regimes, r* and policy-rule coefficients](../docs/research/monetary-initial-conditions-2000-2026-12-13.md)

## Summary

ADR 0677 derives each currency's 2000 regime from wb-gem's official rates and orders currencies
by 1999 GDP, and ADR 0680 takes the target in force on 2000-01-01 at the midpoint of a range.
Neither says which wb-gem series is read, what a currency shared by several countries counts as
its GDP and its rates, what a currency wb-gem does not cover takes, or what a target stated only
as a ceiling gives. Building the table needs all four answers.

## Decisions

### D1. Which wb-gem series feed the regime test, and whose for a shared currency?

Options:

- A. The monthly "Exchange rate, new LCU per USD extended backward, period average" and "CPI
  Price, nominal, not seas. adj."; for a currency several countries use, the rates of the first
  member in pack order with twelve 1999 rates and the inflation of the first with both
  Decembers.
- B. The unextended official rate in old local units, per country, with a shared currency's
  members required to agree.

Recommendation: A, because a redenomination is a constant factor that the band and
unchanged-month tests do not see, so the extended series is the only one with one unit across
1998 and 1999 for every country; members of a union quote one rate, and requiring agreement
would refuse a build on rounding in the source.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0683

### D2. What GDP orders a shared currency, and what does a currency wb-gem lacks take?

Options:

- A. A currency's 1999 GDP is the sum of its members' WDI NY.GDP.MKTP.CD 1999 values, a member
  without one adding nothing; a currency without twelve 1999 wb-gem rates floats, anchors
  nothing, and its row and the build report say why.
- B. GDP of the largest member; a currency wb-gem lacks stops the build.

Recommendation: A, because the anchor order is about the size of the currency area, not of one
member, and wb-gem omits some small territories' currencies, which would stop every build under
B; a float is the model's default regime and the reason is recorded per row.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0684

### D3. What pi* does a ceiling give, and when is a target in force?

Options:

- A. A target stated only as a ceiling (the ECB's and the SNB's below 2%, Banco de Mexico's not
  above 10% for 2000) gives the ceiling; a target published after 2000-01-01 is not in force,
  whatever year it covers.
- B. A ceiling gives the midpoint of zero and the ceiling.

Recommendation: A, because both banks ran inflation close to the ceiling, not half of it (euro
area HICP averaged about 2% from 1999 to 2007), so B would set targets no bank pursued; the date
rule keeps the table to what was known on 2000-01-01, as ADR 0680 says.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0685

## Spec changes

- Money SPEC, Equations (policy rule): the wb-gem series, shared currencies, uncovered currencies
  (ADRs 0683, 0684) and ceilings (ADR 0685).
