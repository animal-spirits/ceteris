# RFC 0419. The rational-expectations storage switch

Status: accepted
Date: 2026-12-03
Design sections: 8.2, 12.2, 15.7, 17; trade SPEC Storage loop and Tests; inference SPEC Branch A; p9 PLAN A2
Release: 1.0, P9 (Branch A, A2; RFC 0375 D6)
Research: [re-storage-switch-2026-12-03.md](../docs/research/re-storage-switch-2026-12-03.md)

## Summary

ADR 0111 adds a rational-expectations storage policy (Deaton and Laroque 1992) as an alternative
to ADR 0091's adaptive expectations, "solved offline on a grid of availability and stored as a
lookup table in the pack", and P9 makes it the default only if it beats the adaptive rule on
commodity price and stock moments. RFC 0375 D6 builds it in P9 (A2). This RFC fixes the model, the
shock size, how the policy maps onto ADR 0280's storage order, the normal supply it reads, where the
policy is solved, the solver's accuracy, the stability maps and the tests. It amends ADR 0111 on
one point: the policy is solved at world build per good over a grid of elasticities, not stored in
the pack (D5), because the engine's demand elasticity is per origin cell. The switch is off by
default; with it off nothing changes and nothing new is encoded.

## Decisions

### D1. Which rational-expectations model

Options:

- A. Deaton and Laroque with iso-elastic demand `q^(-1/E)` at the cell's calibrated elasticity
  `E_cell` (`MarketElasticity::demand`), i.i.d. lognormal supply shocks per tick, discount
  `beta = (1 - delta) / (1 + k)` from P56, period one tick.
- B. As A with linear demand, as Deaton and Laroque and the estimation papers use.
- C. An annual period with a seasonal state.

Recommendation: A. Iso-elastic demand is the engine's own demand form at the cell, so the switch
reads the elasticity the price rule already uses; linear demand would add a second demand curve per
cell. The tick is a month and the order is monthly; an annual model needs a harvest calendar the
engine does not have (study, caveat 2).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0535

### D2. The size of the supply shock

Options:

- A. Per good, `sigma_g = sqrt(12)` times the standard deviation of log world production about a
  linear trend, annual 1980 to 1999 (before the start, no look-ahead), from the pack's sources:
  FAOSTAT (good 0), EIA International Energy Statistics (goods 1 and 2), USGS DS140 (good 5),
  computed at pack build. Agriculture's literature value checks it: 0.021 annual (Gouel and
  Legrand, Table 2), 0.0727 a tick. The switch refuses to start without a sigma for every stored
  good; tests pass explicit values.
- B. Literature values only: agriculture's 0.021; nothing found for goods 1, 2 and 5.
- C. Fit sigma in P9 as a free parameter.

Recommendation: A. It is measured data from sources the pack already carries under open licences,
dated before the start, and it covers all four goods; B leaves three goods without a value, and C
adds a free degree of freedom for something that can be measured. The factor `sqrt(12)` gives
i.i.d. monthly shocks the annual variance of production.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0536 (register P189)

### D3. How the policy sets the storage order

Options:

- A. Keep ADR 0280's partial adjustment `b = delta S + lambda (T - S)` and replace only the target.
  `T = w + N I(x_hat)`, with the working stock `w = (s D - Q_bar I_n) / (1 - delta I_n)` at the
  market's demand `D` and cover `s` (P02), normal net supply `N = Q_bar - delta w`, availability
  `x_hat = ((1 - delta) S + Q - w) / N`, `I` the policy of D1 at `E_cell`, and `(x_n, I_n)` its
  deterministic steady state, the fixed point of `x = 1 + (1 - delta) I(x)`. At `S = s D` and
  `Q = Q_bar` the target is `s D`, so the calibrated state is unchanged. The switch refuses a
  market with `s rho < I_n` (`w < 0`), `rho = 1 / (1 + delta s)`. The market's expectation `pi`
  (P146) is not used and not updated under the switch; `lambda` keeps its value from P144.
- B. Carry out the policy's stock at once (`lambda = 1`).
- C. Treat the whole stock as speculative, with no working stock.

Recommendation: A. The measured cover (1 to 3 months) is mostly working stock, and the speculative
stock at the D2 shock is 0.02 to 0.09 months (study, section 5); A keeps the measured cover and
ADR 0280's measured persistence and changes only the expectation, which is what ADR 0111 asks. B
drops the persistence and C contradicts P02.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0537

### D4. The normal supply Q_bar

Options:

- A. An exponentially weighted mean of the market's supply, `Q_bar' = (1 - g_n) Q_bar + g_n Q`
  after the order is set, `g_n = 2/13`: mean age 5.5 ticks, that of a 12-month window, the horizon
  of Gorton, Hayashi and Rouwenhorst (2013). State of the market, started at its steady supply and
  encoded only when the switch is on.
- B. The calibrated steady supply, fixed.
- C. This tick's supply.

Recommendation: A. B ignores growth and C hides a supply cut from the policy (a cut would not
lower availability). A's lag under 0.25% monthly growth is about 1.4%.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0538 (register P190)

### D5. Where the policy is solved (amends ADR 0111)

Options:

- A. At world build, per stored good, on a log grid of elasticities with neighbours 10% apart
  covering the run's stored cells, solves in parallel (the result does not depend on the thread
  count), interpolated linearly in `ln E`.
- B. A table per good in the pack, at one elasticity per good (ADR 0111 as written).
- C. A solve per cell at world build.

Recommendation: A. The engine's elasticity is per cell, which B cannot represent without a table
per cell; C costs about 0.1 s a cell. A covers E 0.3 to 11 in 39 solves (0.87 s on 4 threads) and is
rebuilt from the run's own P56 and sigma, so it cannot go stale.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0539

### D6. Solver accuracy

Options:

- A. Endogenous grid method, 200 storage points `I_max (j / 199)^2`, 32 Gauss-Hermite nodes, stop
  when every grid price moves by at most 1e-12 of itself, `I_max` doubled from 1 until consumption
  at the largest stock exceeds the shock 6 sd above its log mean less the loss. Bounds: maximum
  relative Euler residual between the grid points (lower half of the grid) at most 2e-3, by a
  150-node rule; interpolation in `ln E` within 1e-3 of normal supply of the exact policy.
- B. The literature's coarser settings (9 to 11 nodes, 20 to 50 points).

Recommendation: A. Its worst residual is 8.1e-4 at the study's cases, inside the 1.2e-3 of
Gouel's 20-node reference (study, section 5), and its interpolation gap is 8.0e-4. The bounds were
set after the prototype ran; they are numerical tolerances, not model pass criteria.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0540

### D7. Stability maps under the switch

Options:

- A. The Storage loop's map is replaced, for markets under the switch, by its linearisation on the
  state `(x_t, q_{t-1}, sigma_t, n_t)`, `n` the deviation of `Q_bar`:

  ```
         [ 1 - kappa A'          -kappa a B        kappa rho C'     -kappa lambda I' m ]
  M_RE = [ eta eps                B                0                0                  ]
         [ (E + eta eps/rho)/s    B / (rho s)      1 - delta        0                  ]
         [ g_n eta eps            g_n B            0                1 - g_n            ]
  ```

  with `I' = I'(x_n)`, `Lambda = psi c = lambda s`, `kappa_w = (1 - delta x_n) / (1 - delta I_n)`,
  `R = 1 + Lambda (1 - I' kappa_w)`, `a = 1 - lambda I'`, `A' = rho E R + a eta eps`,
  `C' = delta s - Lambda (1 - (1 - delta) I')`, `m = x_n - kappa_w I_n`, `B = 1 - eta`. At `I' = 0`
  it is the release map without the `pi` row. J's storage factor becomes `rho R` on demand and `a`
  on supply. The calibration's block limits are computed under the switch and recorded in its
  structural digest; a start calibrated without the switch refuses a run with it, and the reverse.
- B. Keep the release map and limits for both.

Recommendation: A. The limits must describe the loop that runs; B would let a run under the switch
start outside the region the calibration certified.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0541

### D8. Tests and default

Options:

- A. Off by default. `re_storage_off_equals_status_quo` (goldens unchanged, nothing encoded when
  off); the solver's Euler bound, monotone price, slope of the carry-out in `[0, 1)`, the `ln E`
  interpolation bound and the table equal on one thread; on the toy market, the steady state kept,
  the Deaton-Laroque asymmetry (a 30% cut for 12 months raises the price more than a 30% surplus
  lowers it), the tangent map equal to `M_RE`, and conservation with spoilage tallied. P9 decides the
  default by the moments of ADR 0111.
- B. On by default once built.

Recommendation: A, as ADR 0111 requires.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-03.
Row: ADR 0542

## Staging

Three PRs on #227: (A) this RFC, the study, the spec and register rows, and the solver
`ceteris_trade::re_storage` with its tests; (B) the switch in `TradeParams`, `Q_bar` in `Markets`,
the target in `Markets::store`, the tables built in `EconWorld::new`, the encoding and refusals,
and `re_storage_off_equals_status_quo`; (C) `M_RE` in `ceteris-calibrate` (`storage_matrix`, the
block map, J) with the tangent test. The per-good sigma from the pack's sources is a follow-up
issue (D2).

## Spec changes

- trade SPEC, Storage loop: the switch, its target, `Q_bar`, `M_RE` and J under it (ADRs 0535, 0537, 0538, 0541).
- trade SPEC, Tests: the solver's and the switch's tests (ADRs 0540, 0542).
- spec 17: P189 (sigma_g, data) and P190 (g_n, literature), neither counted (ADRs 0536, 0538).
- inference SPEC, Branch A, and p9 PLAN A2: the switch is specified here (ADR 0539 amends ADR 0111).
