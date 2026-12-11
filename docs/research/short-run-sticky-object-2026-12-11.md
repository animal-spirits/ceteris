# What is sticky in the short run: expenditure shares or quantities

Date: 2026-12-11. Issue: #1033 (items 2 and 3; ADRs 0027, 0095, 0586 to 0590). Main 17cfbb3.
Stage: Right. One run was made for this study (below); the pass criteria of the RFC that follows
are fixed here before any run of the change.

## Question

RFC 0435's fit (ADR 0589) fails on the CI pack and on the full pack: the model's one-year over
ten-year trade elasticity, measured by BLP-N's projection on its own flows (ADR 0587), is 0.9998
at a half-life of 1 month and 0.4270 at 240 months, and never reaches P198 = 0.3585 (#1033). At
240 months the year of the change already reads 1.13 against BLP-N's 0.26. #1033 item 2 asks
where that year-of-change response comes from; item 3 asks whether the target, the measurement,
or the model has to change.

## Attribution

**The mechanism, from the code.** A gateway crossing carries
`k = m_a m_b (tau (1 + nu) (1 + t))^-theta` (`ceteris-trade/src/kernel.rs`, `Crossing`), with
`inv_duty = 1 / (1 + t)` and `inv_loss = 1 / (tau (1 + nu))`. Under S12, `Kernel::adjust_toward`
moves k toward its target at rate rho in logs, and takes the duty, loss, lag and links of the
target at once. Sourcing splits the importer's spending, tariff included, by k (and by the
origin weight, whose prices are smoothed at the same rate), and books the exporter's value as
that gross value times `inv_duty` (`source.rs`, the `net` and `at_a` accumulators). So the
sticky object is the importer's expenditure share, tariff included.

**What that implies.** With the gross share s of an origin fixed, the ex-tariff value is
X = s E / (1 + t), and d ln X / d ln (1 + t) = -1 on impact: a tariff change moves the
ex-tariff value one for one before any sourcing moves. The month-n response is then
1 + theta (1 - (1 - rho)^n), the "rho_c theta + 1" order elasticity that ADR 0095 already
records. The year-of-change elasticity can be no lower than 1 at any rho.

**The check.** BLP-N's projection on the CI pack at a half-life of 10^12 months (rho about
7e-13, sourcing frozen), K = 2 members per arm, 32 countries, 1,984 tariff edits, main 17cfbb3,
2026-12-11 (`SHORT_RUN_K=2 SHORT_RUN_HALF_LIFE=1e12`, `tests/short_run_ci.rs`, 302 s):

| h | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| model | 1.000 | 1.000 | 1.000 | 1.000 | 0.998 | 1.000 | 0.999 | 0.999 | 1.000 | 0.999 | 0.999 |
| BLP-N | 0.26 | 0.76 | 0.85 | 1.02 | 1.02 | 1.24 | 1.30 | 2.06 | 1.90 | 1.93 | 2.12 |

The response is 1.000 at every horizon, on 4,673 pair-goods each. Price responses and general
equilibrium add nothing measurable when sourcing is frozen. At 240 months the 0.13 above 1 is
the partial adjustment within the year: theta (1 - (1 - rho)^n) averaged over the months of year
0, about 0.14 at theta 7.3 (the instant level 8.28 less the 1). Item 2's answer: the year-of-change response that rho does not govern is the
duty leaving the ex-tariff value of a fixed gross share, all of it.

## Evidence

- **What BLP-N measure.** Their dependent variable is the trade value exclusive of tariffs, and
  their regressor is Δ ln (1 + tariff), so the coefficient is the elasticity directly; under
  Armington the long-run value is sigma, and the elasticity of the tariff-inclusive value is
  1 - sigma (BLP-N 2023, Section 3 and footnote 15, read from CEPR DP14645). An ex-tariff
  elasticity of 0.26 in the year of the change is a short-run substitution elasticity of about
  0.26: the tariff-inclusive value of the taxed flow rises, and the quantity barely moves.
- **Short-run complementarity.** After the 2011 Tohoku earthquake, US affiliates of Japanese
  firms cut output roughly one for one with their imported inputs, "consistent with a
  relationship between imported and domestic inputs that is close to Leontief" (Boehm, Flaaen
  and Pandalai-Nayar 2019, REStat 101(1), 60-75, abstract).
- **Pass-through to the buyer.** The 2018 US tariffs passed completely into the domestic prices
  of imported goods: a 10% tariff raised the tariff-inclusive price index by about 9.95%, and the
  exporters' tariff-exclusive prices did not move (coefficient -0.003, s.e. 0.024; Amiti, Redding
  and Weinstein 2019, CEPR DP13564). The model already passes the tariff to the buyer at once
  (15.7 scores it, ADR 0518); what differs is what stays fixed while the buyer pays it.
- **A counterpoint, recorded.** The same paper finds import quantities falling about 1.3% per
  point of tariff within 2018, an elasticity above BLP-N's year-0 value. RFC 0435 chose BLP-N's
  MFN design as the benchmark because the trade war breaks its identification (announced months
  ahead, concurrent China-specific shocks); this study does not reopen that choice.

So the evidence says the sticky object is the quantity a buyer takes from each source, at a
price that moves at once. The model holds the expenditure share fixed instead, which is a
short-run substitution elasticity of exactly 1, and 1 is the floor the check measures.

## The buyer's price

The delivered price index `P_d` and the buyer price `Gamma_d P_d` (ADR 0200) are read through
the same lagged kernel at posted prices (`source.rs`, `prepare`). Under the status quo a tariff
therefore leaves the buyer's index unchanged until sourcing moves, which is not the complete
pass-through Amiti, Redding and Weinstein find; it goes unnoticed because 15.7 scores the border
price (ADR 0518). Under quantity weights the same read would be wrong in sign: the taxed source's
spending weight rises with its cost, so the index would fall. The index needs its own choice.

Three candidates: the lagged weights (above); the target kernel's index at posted prices, which
by the envelope theorem moves with the held basket's cost to first order (on impact the held
shares are the old target's), lies below it by a second-order substitution term in the
transition, and holds no state; or a chained index of the held basket's cost, exact for that
basket but a state per cell that drifts from the target's index after a transition, so the
steady state would depend on the path. The target's index is the one that keeps the steady
state exact and adds no state.

## Options

1. **Keep the kernel, change the target.** BLP-N's values for h = 0 to 2 are below 1 and the
   model's floor is 1 at every horizon, so their early path is out of reach at any rate; changing
   a target after seeing the result is also what the laws forbid without a reason in the
   evidence.
2. **Change the measurement** to tariff-inclusive values, or add the duty back. Not the object
   BLP-N measure (ADRs 0517, 0587).
3. **Sticky quantity weights on the crossing cost only.** The lagged state is the crossing's
   quantity weight, k times `inv_loss inv_duty`, and the expenditure weight is that state over
   the current `inv_loss inv_duty`. A tariff then reaches the buyer at once and the quantity
   adjusts at rho. The origin weight keeps its smoothed price at power -theta, so a rise in the
   origin's price and a tariff of the same size would give the buyer the same price and
   different responses.
4. **Sticky quantity weights on the whole delivered price.** As 3, and the origin weight's
   smoothed term becomes the quantity weight p~^-(theta + 1), times the current price: one rule
   for every part of the price the buyer pays. At rho = 1 every weight is its target, so S12 off
   is unchanged bit for bit, and the steady state does not depend on rho (V1 nesting holds).
   The ex-tariff response becomes (theta + 1)(1 - (1 - rho)^n), exactly the form the 2026-12-06
   study's sanity check assumed, and the order elasticity of ADR 0095 becomes rho (theta + 1),
   at most rho theta + 1, so the stability region of ADR 0090 only widens.
5. **A second elasticity or a different demand system** (a nest with a short-run sigma below
   1). Two parameters where one rate does; ADR 0027 rejected a second elasticity, and nothing
   here needs one.

## Recommendation

Option 4: the short-run sticky object is the quantity weight of each source, on the whole
delivered price, and the buyer pays the target kernel's price index at posted prices. It is what BLP-N's 0.26 and the Tohoku evidence imply, it moves no golden while
S12 is off, and it makes the fit's target reachable: under the response form above the ratio
falls from 1 at instant adjustment to about 0.14 in the slow limit, and crosses 0.3585 near a
half-life of 29 months (estimate, from the 2026-12-06 sanity check; not a measurement), inside
P53's prior of 12 to 48.

It does not fix the level. At that rate the one-year elasticity would be about a third of the
model's long-run value, near 2.8 against the free moment's band [0.5, 1.5] (estimate), so ADR
0590 would still keep S12 off and file the level against theta. That record is #1140.

## Not measured

The change itself: the RFC fixes its pass criteria before the code runs.
