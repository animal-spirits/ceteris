# RFC 0406. The inventory gain inside the price rule's stability region

Status: accepted
Date: 2026-12-01
Design sections: 8.2, 15.2, 17.1 (P03b); `specs/trade/SPEC.md` (Stability region, Per-market gain);
ADRs 0019, 0263, 0267, 0432 to 0436
Release: 1.0, P9 (#904, from queue study S2)
Research: [Identification of the free parameters on the CI fixture](../docs/research/free-parameter-identification-2026-12-01.md)

## Summary

Study S2 found that on the fixture no E2 statistic identifies its parameter: first-order Sobol
indices near zero and local slopes that grow as the step shrinks. The cause is the model, not
the estimators. Over most of the E2 search box the stock-flow price rule leaves its stability
region (trade SPEC, Stability region): kappa2 is never capped, its region ends near 0.04 for the
theta-16.91 goods at kappa1 0.05, and the register's own range when on (0.05 to 0.5) starts
outside it. There the paths grow exponentially (the kappa1 derivative of the monthly aggregates
grows 10 to 10^6 times from month 24 to month 47 at 60 of 64 box points) and every statistic of
a diverging run jumps. At kappa2 0 the local slopes are steady from a 5% to a 0.1% step. kappa1
already keeps each market inside J2 with the share m (ADR 0263); kappa2 has no such cap. This
RFC caps kappa2 per market the same way, keeps the five pre-registered statistics, and makes the
P03b range consistent with the region.

## Decisions

### D1. How is kappa2 kept inside each market's stability region?

Options:

- A. Per-market cap, as kappa1's (ADR 0263): kappa2_cell = min(kappa2, m L2_cell), m = P03d and
  L2_cell the market's kappa2 limit at its own kappa1_cell, E_cell and eps_cell (the
  calibration's) and the run's eta: the first kappa2 outside the region on the stability table's
  0.0005 grid, refined by bisection to the boundary, so the cap is continuous in kappa1, eta and
  m. Fixed for the run, in the layout beside kappa1_cell. Inputs without a calibration run kappa2
  in every market, as they run kappa1. Default behaviour is unchanged (kappa2 0).
- B. Narrow P03b's prior to the smallest limit over all markets (about 0 to 0.02): one bound,
  which forbids the stock term almost everywhere the region allows it.
- C. Fix kappa2 at 0 and drop it from E2: the inventory half-life target (ADR 0425) is then never
  fitted and P03b stops being free.

Recommendation: A, because it is the rule kappa1 already follows, keeps every value the search
tries inside the region of every market it touches, and keeps the half-life moment.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0506

### D2. Do the E2 statistics change?

Options:

- A. No: the five pre-registered statistics stay (ADRs 0432 to 0436). Their jumps on the fixture
  came from runs leaving the region; inside it the four continuous statistics have steady slopes.
  The delta_w cut share stays a count of signs, whose steps shrink with the number of province
  wage changes it pools (the pack has hundreds per member, the fixture a handful). Gradient work
  on E2 (#227) differentiates smooth outputs, not the count.
- B. Continuous estimators for all five (pooled AR(1) coefficients, a smoothed share, monthly
  slopes): allowed before the first score, but it changes the targets' definitions without a
  defect to fix.
- C. Smooth the cut share only (a logistic in the wage change): a bandwidth with no data behind
  it.

Recommendation: A, because the cause was the region, and the pre-registered definitions are the
ones the literature targets are stated in.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0507

### D3. P03b's range

Options:

- A. 0 to 0.5 per month, start 0 (off), each market's value capped at the share P03d of its
  limit (D1); its moment the inventory half-life (ADR 0425).
- B. Keep "0.05 to 0.5 when on": its lower end is already outside the region of the
  theta-16.91 goods at the default kappa1.

Recommendation: A, because a range whose lower end is unstable cannot be searched, and D1 makes
any value in it safe.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0508

## As built

`ceteris_trade::stability` holds the Jury test (moved from `ceteris_calibrate::stability`, which
re-exports it) and `kappa2_limit`; `TradeParams::inventory_gain` is the cap,
`MarketElasticity::inventory_gain` applies it per cell, `ceteris_econ::world::inventory_gains`
fills `Layout::inventory_gain`, and `Markets::reprice` reads it in the stock term. The money-
anchored rule (ADR 0338) keeps kappa2 uncapped: its region is not derived (#908). The coupled
block limit (ADR 0267) is computed at kappa2 0, so a block can still leave with kappa2 on (#908).

## Spec changes

- `specs/trade/SPEC.md`, Stability region: Per-market inventory gain paragraph and its tests (D1).
- Spec 17, P03b: range and moment (D3).
- Spec 15.2: the search tries kappa2 inside each market's cap (D1); the statistics stand (D2).
