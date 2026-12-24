# RFC 0577. Public capital in the tick

Status: accepted
Date: 2026-12-24
Design sections: 7.2, 9.6, 17.1; money SPEC (Equations)
Release: 1.0, P5a (#1775, split from #546)
Research: sources below

## Summary

ADR 0042 accepted a public capital stock that raises productivity, `A = A_cal (K_g / K_g0)^P173`, and
its kernel was written, but nothing in the tick reads it. An infrastructure `spending` edit (ADR
0971) therefore pays households and builds nothing. This RFC puts the stock in the tick. It decides
how to start it without data on its level, and gives the elasticity and the speed their values.

## Decisions

### D1. What is the stock measured against, and how does it start?

ADR 0042 takes the 2000 stock and each country's investment efficiency from IMF data, which the
project does not read (ADR 0886).

Options:

- A. Measure the stock against the path it would have had at the infrastructure share the run
  started with. The ratio `k` starts at 1 and follows `k' = k + (P217 / 12)(x - k)`, with `x` the
  country's infrastructure share over its share at the start. The level of the stock and a constant
  efficiency (P174) stand on both sides of the ratio and cancel. Productivity is `A_cal k^P173`.
- B. A level for each country from its 2000 investment over depreciation plus growth, with the
  whole stock counted against 2000's. A growing economy's stock grows, so productivity would grow
  with no policy at all, on top of the drift that ADR 0103 already takes from data.
- C. Wait for a stock and efficiency series that may be read.

Recommendation: A. The effect of a change in policy needs only the ratio, and a run without an edit
is unchanged to the bit. The path moves with the economy's own revenue, so a recession does not
read as a cut in investment. A country whose share starts at zero has no path, and an edit of it
is refused.

Limits, kept: the infrastructure category (COFOG 04 to 06 less energy) also holds upkeep and
transfers, and investment is taken to move in proportion with it. An edit changes the amount and
not its efficiency.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0977

### D2. Which elasticity?

ADR 0042 centred P173 on 0.08 and split it by type (core infrastructure, other).

Evidence: Bom and Ligthart (2014) combine 578 estimates from 68 studies. Their mean elasticity of
private output to public capital is 0.106. For capital of the central government it is 0.083 in the
short run and 0.122 in the long run, and about twice that for regional core infrastructure.

Options:

- A. 0.106 for all public capital.
- B. 0.08, the short-run figure for one level of government, applied to a stock that takes decades
  to build.
- C. Two types at different elasticities. The fiscal tables hold one infrastructure category.

Recommendation: A. It is the mean across levels of government and horizons, as the category is.
P9 may fit it inside 0.083 to 0.122.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0978

### D3. How fast does the ratio move?

The stock's own law gives it: a stock on a growing path closes `depreciation + growth` of its gap a
year.

Evidence: the IMF's capital stock manual (2021) depreciates government capital at 2.5% a year in
every country in 1960, rising to 4.55% in high-income economies and 3.52% in middle-income ones by
2016. A straight line between those years gives about 4.0% and 3.2% in 2000. Trend growth is
taken as 3%, a round figure for world output and not an estimate.

Options:

- A. One value, 7% a year: 4% depreciation, as high-income economies hold most public capital, and
  3% growth. Half of a change is built in ten years.
- B. A value per income group. The groups differ by under one point, less than the uncertainty in
  growth, and the tables carry no income group.

Recommendation: A.

Check against evidence that did not set the values: the IMF (2014) finds that public investment
raised by 1% of GDP lifts output of advanced economies by about 1.5% after four years, demand
included. A country that spends 3% of GDP on infrastructure and goes to 4% has `k = 1.08` after
four years, so productivity is 0.8% higher. That is the supply side alone, and lies below the total
as it must.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0979

## Tests, fixed before the code

1. Without an infrastructure edit, a run with P173 at its value equals one with P173 zero, bit for
   bit.
2. With the share doubled, the stock follows its closed path to 1e-12, and after four years output
   exceeds that of the same run at P173 zero by `P173 ln k`, within a quarter.
3. The state survives a snapshot, and an edit from a zero share is refused.

Result: output 0.02275 log points against 0.02321 from the stock alone.

## Sources

- Bom, P. R. D. and Ligthart, J. E. (2014), "What Have We Learned from Three Decades of Research on
  the Productivity of Public Capital?", Journal of Economic Surveys 28(5), 889 to 916, abstract read
  at ideas.repec.org.
- IMF (2021), "Investment and Capital Stock Dataset: Manual and FAQ", May 2021, Table 1. Its text is
  cited; its data are not read.
- IMF (2014), "The Time Is Right for an Infrastructure Push", IMF Survey, 30 September 2014, on
  World Economic Outlook, October 2014, chapter 3.

## Spec changes

- Money SPEC, Equations: the ratio's law in place of stock, investment and efficiency.
- 17.1: P173's value and its one type, P174 without effect while efficiency is constant, P217.
- `specs/COUPLINGS.md`: public capital moves into the register.
