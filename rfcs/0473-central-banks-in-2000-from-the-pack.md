# RFC 0473. Central banks in 2000 from the pack: regimes, r* and P35

Status: accepted
Date: 2026-12-13
Design sections: 9.2, 9.3, 16; money SPEC (Equations, Expectations, Parameters); amends the
shortcut of ADR 0418 for `section.monetary`
Release: 1.0, P5a (#947)
Research: [Central banks on 1 January 2000: regimes, r* and policy-rule coefficients](../docs/research/monetary-initial-conditions-2000-2026-12-13.md)

## Summary

`section.monetary` floats every bank on Taylor (1993) with r* 2%, a marked shortcut (ADR 0418).
The money SPEC (ADR 0176) wants each bank's 2000 regime, its starting r* from published HLW
estimates (ADR 0182) and its P35 coefficients from estimated rules. HLW cover three economies;
estimated rules exist for about twenty banks and violate the Taylor principle for several; the
IMF's 1999 regime table names no anchors and its reuse terms are unclear, while the sources
register already chose a regime classification derived from wb-gem (CC BY 4.0). This RFC fixes
where each value comes from, what a bank no source covers takes, and the table that carries
them.

## Decisions

### D1. Where do the 2000 regimes and anchors come from?

Options:

- A. Derived at the pack build from wb-gem's monthly official rates (Shambaugh 2004): a currency
  is a hard peg when it stays within a plus or minus 2% band in both 1998 and 1999 against an
  anchor, or is unchanged in eleven of the twelve months of each. Currencies are decided in
  descending order of 1999 GDP at market rates (pack data); an anchor must be larger and already
  decided as unpegged, so the largest currency is unpegged and a pair that holds steady against
  each other pegs the smaller to the larger (#1316); among qualifying anchors the narrowest 1999
  range chooses. A non-peg whose December 1999 twelve-month CPI inflation exceeds 40% is freely
  falling (Reinhart and Rogoff 2004). Shipped as our own data under wb-gem's licence, checked against IMF Table II.18.
- B. Curated by hand from IMF Annual Report 2000, Table II.18, anchors attributed from AREAER
  country chapters: the IMF names no anchors in the table, the chapters are not free, and
  commercial reuse needs the IMF's permission.
- C. IRR coarse classes: no licence, excluded from the paid build (`irr-regimes`).

Recommendation: A, because it is the open path the sources register already chose, it is
reproducible from a CC BY source, it names anchors by a stated rule, and it gives ADR 0485 its
class 5. Basket peggers find no single anchor and float, as the model has no baskets; dual
markets (class 6) are not derivable and fall in the class their official rate gives. Where
wb-gem lacks an anchor's 1998 rate, 1999 alone decides and the row says so. The build prints the
derived pegs beside Table II.18's single-currency pegs and boards; a disagreement is reported,
not overridden.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0677

Amended 2026-12-13 (#1316, review of #1315): the order by 1999 GDP replaces "an anchor that is
not itself pegged", which was circular for two currencies that hold steady against each other.

### D2. Which r* and trend growth does a bank start from?

Options:

- A. HLW's one-sided 1999Q4 r* and g for the United States, Canada and the euro area from one
  pinned vintage of the current-estimates workbook, z0 = r*0 - g0 (HLW's loading of one); every
  other bank takes the equal-weight mean of those three r*0 and g0.
- B. As A, but other banks take r* = their own 1990 to 1999 PWT trend growth with z = 0: the
  transition economies' negative 1990s averages put intercepts below zero for reasons unrelated
  to the neutral rate.
- C. As A, with the United Kingdom from the 2017 vintage: mixes two vintages, and HLW dropped
  the UK because its estimates lost identification.
- D. Taylor's 2% for every uncovered bank: no evidence behind the level.

Recommendation: A, because it uses HLW's own one-sided numbers where they exist, one vintage
throughout, and for the rest the common level that HLW (2017) and Del Negro et al. (2019) find
dominates advanced-economy r*. Emerging banks likely sit higher (Ruch 2021 averages about 6% in
2000); they move to a published per-country value when one with a licence is found, by RFC.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0678

### D3. Where do the P35 slopes a_pi and a_y come from?

Options:

- A. A curated table of one published estimate per bank: long-run coefficients (a_pi = phi_pi -
  1, a_y = phi_y), choosing the specification closest to the model's rule (current inflation and
  gap) and then the sample ending nearest 2000, each row citing its table and page. A bank with
  no verified estimate, or whose estimate lies outside P35's range (phi_pi at or below 1, phi_y
  at or below 0, or smoothing at 0.95 or above), takes Taylor (1993), and the row says why.
- B. One calibrated rule for all, 1.5 and 0.5 (Hofmann and Bogdanova 2012): drops the evidence
  where it exists.
- C. Estimate each bank's rule at the build from pack series: the pack has no policy-rate
  series, 1990s samples are short and broken by regime changes, and Japan sits at the bound.

Recommendation: A, because it carries the published evidence bank by bank and keeps P35's range,
which an indeterminate rule without smoothing would break. Pegs keep the same row as their
fallback rule.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0679

### D4. Which inflation target pi* does a bank use?

Options:

- A. The target the bank announced in force on 1 January 2000 (the midpoint of a range), from
  the bank's own record; 2% for a bank with none.
- B. 2% for all.

Recommendation: A, because it is each bank's own published commitment; the measure a target was
set on (RPIX, core CPI) is recorded in the row, the model reading it against CPI.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0680

### D5. Which filter parameters does the annual HLW update use?

Options:

- A. Each covered bank its own published HLW parameter estimates, every other bank the United
  States' (the most precisely estimated, HLW 2023 Table 1), mapped from HLW's quarterly model to
  the annual form in `hlw.rs` by a rule that a separate study fixes; the update stays off from a
  run until that mapping lands (#1314).
- B. Switch the update on now with the illustrative parameters in the tests: no source.

Recommendation: A, because the filter's variances are fixed at published values (ADR 0176) and
the annual form needs a stated mapping, not a guess.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0681

### D6. What carries them into a run?

Options:

- A. One pack table, `econ_monetary.arrow`, one row per currency's bank: regime, anchor, IRR
  class, r*0, g0, pi*, a_pi, a_y and a source field per value. The build writes it from a
  curated `crates/ceteris-pack/config/policy_rules.toml` (D3, D4), a pinned HLW workbook in
  `fetch.toml` with its checksum (D2) and wb-gem (D1), registers HLW in `sources.toml` with the
  NY Fed's notice, and refuses a pack country whose currency has no row.
  `section.monetary` builds from the table and refuses naming it when absent (ADR 0418).
- B. Three separate tables: the same facts split across files the section must join.

Recommendation: A, because it follows the `econ_currencies` precedent (ADR 0525), keeps one row
per bank, and makes every value traceable to its source.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0682

## Spec changes

- Money SPEC, Equations (policy rule): where the 2000 regime, r*0, g0, pi* and slopes come from
  (ADRs 0677 to 0680, 0682); the annual update stays off until its parameters are mapped
  (ADR 0681).
- Money SPEC, Expectations: the class 5 shortcut ends when the derived regimes land (ADR 0677).
