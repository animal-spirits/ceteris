# RFC 0398. Inflation expectations per currency area

Status: accepted; D1 and D2 built (#778): each area's rule, pegs and followers on their
anchor, every float on P45 until the D3 fit and Cagan's gain land (#852, #947)
Date: 2026-11-30
Design sections: 8.2, 9.2, 12.2, 17.1; `specs/money/SPEC.md`, `specs/trade/SPEC.md`; ADRs 0019,
0284, 0403 to 0407
Release: 1.0, P5a (#778, completeness audit row M4)
Research: [Inflation expectations per currency area](../docs/research/expectations-per-area-2026-11-30.md)

## Summary

The price and wage rules expect inflation pi^e (ADR 0019), and spec 8.2 says it is the currency
area's, but the code keeps one world-wide adaptive expectation on the world price index of
12.2. The P5a gate's policy-rate shock moves inflation and the exchange rate of one area
through expectations, so a world-wide pi^e cannot pass it. No survey source is registered, the
gain is a literature value (P45, start 0.006 per month), and `specs/trade/SPEC.md` points
heuristic switching (12.2, P19) at an expectations module that does not exist. #778 decided
(2026-11-30, under Antonio's standing instruction of that day): per-currency-area adaptive
expectations with one gain per regime class, calibrated on open survey data (Philadelphia Fed
and ECB Surveys of Professional Forecasters, not the paid Consensus survey), tested against
survey expectations as Coibion and Gorodnichenko (2015) test expectation rules, and Brock and
Hommes (1997) switching kept out of 1.0 unless an ablation shows an out-of-sample gain
(spec 15.7). This RFC fixes the rule, the classes, the estimate, the test and the sources. The
rule is wired with P5a after the freeze lifts; spec and sources land now.

## Decisions

### D1. Whose expectation, on which price index?

Options:

- A. One pi^e per currency area of the currencies layer (ADRs 0403, 0404: a country's own
  currency, or the union it shares), updated after T4 by
  `pi^e_a <- pi^e_a + g_a (ln(I_a,t / I_a,t-1) - pi^e_a)`, where I_a is the 12.2 index
  restricted to the area's countries (buyer prices weighted by base consumption, local goods at
  the country's price level p_c, ADR 0284). Every price and wage rule in a country reads its
  area's pi^e. With the currencies layer off there is one area, the world, and the rule is
  today's bit for bit.
- B. One pi^e per country: splits unions, whose members share one central bank and one
  currency, and has no counterpart in 8.2.
- C. Keep the world-wide pi^e: cannot carry an area's policy shock (P5a gate).

Recommendation: A, because it is what 8.2 states, reuses the areas the currencies layer
already defines, and nests the status quo exactly.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0484

### D2. Which gain does each area use?

Options:

- A. By the area's coarse Ilzetzki, Reinhart and Rogoff regime class at the tick (the money
  SPEC's Regime component): floating areas (managed and free floats, and dual markets, classes
  3, 4 and 6) use the floating gain g_f of D3; pegged areas (classes 1 and 2) take the
  anchor area's pi^e, no gain of their own, and an area whose anchor is a basket or outside the
  model uses g_f; freely falling areas (class 5) use a literature gain from Cagan's (1956)
  hyperinflation estimates, read from the source at the build and registered as literature
  (dof 0), and g_f until then. A regime change switches the rule and keeps the current pi^e.
- B. One gain for every area: ignores that a peg imports its anchor's inflation.
- C. A free gain per class: up to five free parameters against the cap of 60 (ADR 0447;
  1.0 counts 72, #805), with no open survey data to pin the classes other than floats.

Recommendation: A, because every class takes either data (floats), a structural rule (pegs)
or a literature value (freely falling), so the decision adds no free parameter.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0485

### D3. How is the floating gain estimated?

Options:

- A. Once, outside the model, never tuned to model output: g_f minimizes the squared distance
  between the D1 rule run on realized monthly CPI inflation (annualized), sampled at each
  survey's quarter, and the median one-year-ahead CPI expectation of the Philadelphia Fed SPF
  (US) and the ECB SPF (euro area, HICP), pooled, over 2000:Q1 to 2010:Q4, the calibration
  window of ADR 0463; the rule starts at each survey's 2000:Q1 value; the fit is bounded by
  P45's prior, 0.004 to 0.65 per month. P45 becomes data-pinned when the estimate lands.
- B. Keep the literature gain of Poledna et al. (2023): no survey evidence on the 2000 to
  2010 window.
- C. Fit the gain so that model inflation matches data: the gain would absorb the model's own
  propagation errors (the problem RFC 0391 D1 B avoids).

Recommendation: A, because both surveys are open, the estimate does not see the model, and the
window matches the other exogenous estimates.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0486

### D4. The survey check

Options:

- A. Coibion and Gorodnichenko (2015) on 2011:Q1 to 2018:Q4, after the estimation window and
  before the sealed window (ADR 0107): regress the ex-post four-quarter error of the
  expectation on its quarterly revision, once on the surveys and once on the model's pi^e of
  the US and euro areas sampled quarterly over a K = 32 ensemble. Passes when the model's
  pooled coefficient lies inside the survey coefficient's 90% interval (Newey-West, four
  lags). Report-only until P9, as RFC 0314 D3 treats every score; a miss is a row.
- B. Compare the levels of pi^e and the survey: repeats D3's fit statistic, so it tests nothing
  new.

Recommendation: A, because it tests how the expectation responds to news, which the gain fit
does not target, on data the fit never saw.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0487

### D5. Heuristic switching in 1.0

Options:

- A. Out of 1.0. Brock and Hommes (1997) switching (P19) enters the default run only if an
  ablation on the 15.7 out-of-sample scores shows a gain, decided by its own RFC. ADR 0405's
  "heuristic switching follows when 12.2 is built" is read with this condition; its anchoring
  expectation of the exchange rate stays.
- B. Build switching with P5a: a heuristic set and an intensity of choice with no
  out-of-sample evidence in this model.

Recommendation: A, because 15.7 admits a mechanism only on an out-of-sample gain, and the P5a
gate does not need it.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0488

## Spec changes

- 12.2: the expected inflation is the currency area's, on the area's index; gains by regime
  class; switching out of 1.0 unless an ablation shows a gain (ADRs 0484 to 0488).
- 17.1 P45: identification by the surveys (D3), classes (D2); P19's scope note (D5).
- `specs/money/SPEC.md`: Expectations equation, state component, invariant and tests.
- `specs/trade/SPEC.md`: the dangling module reference is replaced by the money SPEC's section.
- `crates/ceteris-pack/config/sources.toml`: Philadelphia Fed SPF, ECB SPF and BLS CPI; the
  euro-area HICP source waits for its licence check (owner-side, the Eurostat page is not
  reachable from the cloud sessions).

## Consequences

- The build is a rule change inside the existing expectation update (no new system ID), wired
  with P5a after #629 lifts. With the currencies layer off, every golden holds.
- The gain estimate and the survey check need the survey files and monthly CPI, fetched
  owner-side (the egress proxy refuses both survey hosts).
- The Philadelphia Fed SPF is marked closed-source-only: its pages state no reuse licence, so
  the Bank's permission is asked before an open release; only the estimated gain, a derived
  number, ever ships.

## References

- Brock, W. A. and Hommes, C. H. (1997). A rational route to randomness. Econometrica 65(5).
- Cagan, P. (1956). The monetary dynamics of hyperinflation. In Friedman (ed.), Studies in the
  Quantity Theory of Money.
- Coibion, O. and Gorodnichenko, Y. (2015). Information rigidity and the expectations formation
  process. American Economic Review 105(8).
- Ilzetzki, E., Reinhart, C. and Rogoff, K. (2019). Exchange arrangements entering the
  twenty-first century. QJE 134(2).
- Poledna, S., Miess, M. G., Hommes, C. and Rabitsch, K. (2023). Economic forecasting with an
  agent-based model. European Economic Review 151.
