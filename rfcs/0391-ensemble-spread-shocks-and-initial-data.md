# RFC 0391. Ensemble spread: business-cycle generators and initial-data draws

Status: accepted (design and spike criteria); the build waits for the spike go and the kernel
freeze (#629)
Date: 2026-11-30
Design sections: 13.1, 13.6, 14.4; `specs/inference/PREREGISTRATION.md` section 4; ADRs 0241,
0242, 0322
Release: 1.0, P9 (#779, completeness audit row M5)
Research: none new; completeness gap audit `reports/completeness-gaps-2026-11-30.md` row M5

## Summary

Ensemble spread comes only from the register-prior draws of ADR 0322 (the tick draws no random
numbers) and the rare hazards of P8. Pack data enter as points, although sources disagree (PWT
and WDI price levels differ by 12.7% and 50.7% at the median, #244) and about 159 IO tables are
imputed (ADR 0014). The pre-registered scorecard needs pooled 90% coverage in [0.80, 0.97] for
GDP growth, CPI inflation and unemployment (PREREGISTRATION.md section 4), and a model whose
only spread is parameter uncertainty is expected to be over-confident: it has no business-cycle
innovations at all. #779 decided (2026-11-30, under Antonio's standing instruction of that day)
two sources of spread, exogenous processes estimated on data outside the model and drawn per
seed under common random numbers, as Poledna et al. (2023) model their economy's exogenous
variables, and initial-condition draws from the documented spread of the data, as weather
ensembles perturb their analyses (Leutbecher and Palmer 2008), both behind a one-day spike with a
go/no-go number written before it runs. This RFC fixes the processes, how they are estimated and
keyed, the initial-data rule and the spike's numbers. Both draws are fitted generators of the
default run (spec 13.1), not replay: no observed shock path enters a default run (ADR 0241), and
recessions stay endogenous outcomes of the propagation (spec 13.6, ADR 0242).

## Decisions

### D1. Which exogenous processes, and how are they estimated?

Options:

- A. Two per country, each a monthly AR(1) in logs, estimated once outside the model on
  2000-2010 annual data and never tuned to model output:
  productivity, on the log of PWT `rtfpna` (TFP at constant national prices) less a linear
  trend; government consumption, on the log of WDI real general government final consumption
  less a linear trend. The annual fit (rho_a, sigma_a) maps to the month by
  rho_m = rho_a^(1/12) and sigma_m = sigma_a sqrt((1 - rho_m^2) / (1 - rho_a^2)), which keeps
  the stationary variance and the year-on-year persistence of the end-of-year value (a stated
  approximation; annual averaging is not matched). A country without eleven years of data takes
  the median (rho, sigma) of its World Bank region (ADR 0430). Export demand, import prices and
  the rest of the world are not shocked: in a world model they are other countries' outcomes.
- B. Shocks sized by indirect inference so that simulated growth volatility matches the data:
  closer fit in the window, but the in-sample coverage check becomes true by construction, and
  the scale absorbs the model's own propagation errors.
- C. Household demand shocks (preference or saving-rate shifts): no clean observed counterpart,
  so the size would have to be fitted (option B's problem).

Recommendation: A, because both series are observed, the estimate does not see the model, and
the shocks hit only quantities the model takes as exogenous.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by evidence,
accepted now); Antonio may override.
Row: ADR 0463, amended by RFC 0687 (ADR 1237): the persistence is a region's

### D2. How do draws keep common random numbers?

Options:

- A. The innovation of process x in country c at month t is a standard normal from the stream
  keyed by (seed k, a reserved system id for each process, country entity, t), so a branch and
  its baseline with seed k share every innovation, and adding a country or a process moves no
  other draw (spec 14.4, as ADR 0322 keys parameter draws). The processes start at zero at
  tick 0.
- B. One stream per seed drawn in country order: adding a country shifts every later draw.

Recommendation: A, because it is the keying spec 14.4 already requires.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0464

### D3. Which initial data are drawn, and from what spread?

Options:

- A. Every pack quantity with two or more registered sources, or an imputation flag, carries a
  documented relative spread s, and member k scales it by exp(s z) with z standard normal from
  the stream keyed by (seed k, a reserved system id, quantity id) at tick 0, then the pack's
  consistency projection runs (spec 23.2). Two sources: s is half the absolute log difference
  between them. An imputed IO table: s is the leave-one-out median coefficient error of its
  income tercile (ADRs 0444 to 0446). A branch and its baseline share the draw.
- B. Draw only the price levels of #244: leaves the 159 imputed tables as points.
- C. No initial-data draws: spread stays parameter and shock spread only.

Recommendation: A, because the spread then follows the documented disagreement of the sources
and nothing is drawn where the data agree.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0465

### D4. The spike and its go/no-go numbers

Written before any run; a no-go is recorded as a negative result and the processes are not
rescaled to pass (laws: pass criteria fixed in advance).

Options:

- A. One day, as a calibration-side harness that applies the D1 innovations between ticks
  (no kernel, no change to the default schedule), K = 32 members, 2000 to 2010:
  1. Coverage, on the full pack: pooled 90% band coverage of annual GDP growth, CPI inflation
     and unemployment by country over 2005 to 2010 in [0.80, 0.97] for each series, the
     section 4 band, with shocks and initial-data draws on. Reported beside the same figure
     with priors only.
  2. Paired effects stay tight, on the CI pack: the width of the 90% interval across members of
     the paired effect of the kappa1 demand shift (ADR 0424, PREREGISTRATION section 3) is at
     most 1.5 times its width with priors only, the factor ADR 0431 uses for stability.
  3. Determinism: state and journal hashes of a shocked member bit-identical across runs and
     thread counts.
  Go when all three hold. Coverage in band without 2 is a no-go: the shocks would buy coverage
  by blurring counterfactuals, which is the engine's purpose.
- B. Coverage only: does not protect paired effects.

Recommendation: A.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0466

## Spec changes

- 13.1: the default run's fitted generators include the D1 business-cycle processes and the D3
  initial-data draws, keyed per D2, built after the spike go and the kernel freeze (ADRs 0463 to 0466).
- `specs/inference/PREREGISTRATION.md` section 4: the spike criteria of D4 (ADR 0466).

## Consequences

- The spike harness and its CI-pack measurement (criteria 2 and 3) run in the cloud. Criterion
  1 needs the full pack and the 2000-2010 PWT and WDI series, which the egress proxy blocks here,
  so it runs owner-side.
- The build (two generators and the initial-data draw, each a new system) lands after #629
  lifts, on a spike go.

## References

- Leutbecher, M. and Palmer, T. N. (2008). Ensemble forecasting. Journal of Computational
  Physics 227(7).
- Poledna, S., Miess, M. G., Hommes, C. and Rabitsch, K. (2023). Economic forecasting with an
  agent-based model. European Economic Review 151.
- Gneiting, T. and Raftery, A. E. (2007). Strictly proper scoring rules, prediction, and
  estimation. Journal of the American Statistical Association 102(477).
