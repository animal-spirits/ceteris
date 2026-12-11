# RFC 0458. Sourcing inertia holds quantities, not expenditure shares

Status: accepted
Date: 2026-12-11
Design sections: 8.3, 17 (P53); amends ADRs 0027 and 0095
Release: 1.0, before the P4 gate, where the short-run band first binds (ADR 0365); #1033, code #1209
Research: [What is sticky in the short run: expenditure shares or quantities](../docs/research/short-run-sticky-object-2026-12-11.md)

## Summary

ADR 0027's partial adjustment (S12, P53) keeps each crossing's gravity weight sticky, and that
weight sets the importer's spending share with the tariff included. The exporter's ex-tariff
value is that share less the duty, so a tariff moves it one for one before sourcing moves at
all: on the CI pack, with sourcing frozen, BLP-N's projection reads 1.000 at every horizon
(main 17cfbb3, 2026-12-11). Their year-of-change value is 0.26, so RFC 0435's fit can never
reach its target. The evidence says the buyer pays the tariff at once and the quantity it takes
from each source is what adjusts slowly. This RFC makes that quantity the sticky object, for
the whole delivered price, and has the buyer pay the long-run kernel's price index at once,
with no change while S12 is off.

## Decisions

### D1. What is sticky in the short run?

Options:

- A. The expenditure share, tariff included (status quo): a short-run substitution elasticity
  of exactly 1, and a floor of 1 on the ex-tariff response at every horizon.
- B. Keep A and change the target or the measurement: BLP-N's values for h = 0 to 2 are below
  1, and tariff-inclusive values are not their object (ADRs 0517, 0587).
- C. The quantity weight on the crossing cost only: the lagged state is
  `k inv_loss inv_duty`, and the expenditure weight is that state over the current
  `inv_loss inv_duty`. The origin weight keeps its smoothed price at power -theta, so a tariff
  and an origin price rise of the same size give the buyer the same price and different
  responses.
- D. The quantity weight on the whole delivered price: C, and the origin weight's smoothed term
  becomes p~^-(theta + 1) blended at rho, times the current price. At rho = 1 every weight is its
  target exactly; the steady state does not depend on rho. The ex-tariff response at month n is
  (theta + 1)(1 - (1 - rho)^n), and the short-run order elasticity of ADR 0095 becomes
  rho (theta + 1), which is at most rho theta + 1, so ADR 0090's stability region only widens.
- E. A nest with a short-run substitution elasticity below 1: a second elasticity, which ADR
  0027 rejected, where one rate suffices.

Recommendation: D, because the short-run evidence (BLP-N's 0.26 on tariff-exclusive values;
near-Leontief imported inputs after Tohoku, Boehm, Flaaen and Pandalai-Nayar 2019; complete
pass-through to the buyer, Amiti, Redding and Weinstein 2019) holds quantities and passes the
price, and one rule for every part of the delivered price keeps a tariff and an equal price rise
equivalent to the buyer.

Decision: D, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0633

### D2. What price index does the buyer pay under S12?

Today the delivered price index `P_d` and the buyer price `Gamma_d P_d` (ADR 0200) are read
through the lagged kernel at posted prices, so a tariff reaches the buyer only as sourcing moves.

Options:

- A. The lagged weights (status quo). Under D1 the taxed source's spending weight rises with its
  cost, so a tariff would lower the index; under the status quo the index does not move on
  impact, against complete pass-through to the buyer (Amiti, Redding and Weinstein 2019).
- B. The target kernel's index at posted prices: the Eaton-Kortum index of the current delivered
  prices. On impact the held shares are the old target's, so by the envelope theorem its change,
  the sum of share times the change in log delivered cost, is the change in the cost of the held
  basket to first order; during the transition it lies below that cost by a second-order
  substitution term. It holds no state, so the steady state is exact. One more origin-access
  pass per traded good under S12.
- C. A chained index of the held basket's cost: exact for the held basket, but a state per cell
  that drifts from the target's index after a transition, so the steady state would depend on
  the path.

Recommendation: B, because it passes every cost change to the buyer at once, is exact at first
order and in the steady state, and adds no state.

Decision: B, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0634

## Pass criteria

Fixed before the code runs; the code PR reports each one.

- With S12 off (rho = 1), every golden and state hash is unchanged.
- On a toy world after a permanent tariff change, at rho = 0 the ex-tariff value of the crossing
  does not move and the buyer's tariff-inclusive spending on it rises with 1 + t; at rho in
  (0, 1) the units ordered follow (theta + 1)(1 - (1 - rho)^n) to the closed form.
- On the CI pack at a half-life of 10^12 months, K = 2, BLP-N's h = 0 coefficient is in
  [-0.05, 0.15] (frozen quantities; the residual is the importer's own price index).
- On the CI pack, ADR 0589's fit finds a half-life in [1, 240] months. The fitted value and the
  path h = 0 to 10 are reported beside BLP-N's. If there is no root, D's claim fails and is
  recorded as a negative result.
- On the same toy world, from the first tick after the change the price index and buyer price
  equal the target kernel's at the posted prices.
- V1 nesting holds at half-lives of 12 and 48 months (P53's prior).

S12's default still follows ADR 0590 on the full pack. The one-year level is expected to stay
above the free moment's band (about 2.8 at the fitted rate, an estimate), so S12 is expected to
stay off and the level to be filed against theta (#1140).

## Spec changes

- 8.3: under S12, cross-border sourcing holds the quantity weight of each source and adjusts it
  at rho_c toward the long-run kernel; the buyer pays the current delivered price, origin price,
  transport and duty, at once (ADRs 0027, 0633); the price index and buyer price are the target
  kernel's at posted prices (ADR 0634).
- 17, P53: the rate is that of the quantity weights (ADR 0633).
- RFC 0027 is amended per ADR 0633: the smoothed origin price and the lagged crossing weight are
  quantity weights, and ADR 0095's order elasticity rho_c theta + 1 becomes rho_c (theta + 1).
