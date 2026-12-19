# RFC 0538. Gradient-based variational inference moves to after 1.0

Status: accepted
Date: 2026-12-19
Design sections: 15.2; `specs/p9/PLAN.md`
Release: 1.x (ADR 0314)
Research: issue #1610; code read at main 08659681 on 2026-12-19; Hamid et al. (2025, arXiv
2511.05231); Quera-Bofarull et al. (2025, arXiv 2509.03303); Dyer et al. (2024, JEDC 161,
104827); Blei, Kucukelbir and McAuliffe (2017, JASA 112, 859); Hermans et al. (2022, TMLR)

## Summary

Spec 15.2 lists gradient-based variational inference (VI) for behavioural parameters through the
forward-mode derivatives of ADR 0096, and ADR 0096's consequences say VI becomes available in P9
for the smooth blocks. ADR 0096 is built (#227), but no module runs inference on it, and neither
ADR 0207's P9 scope nor `specs/p9/PLAN.md` builds it (#1610). This RFC decides whether 1.0 builds
it. It does not: the derivatives do not reach the model 1.0 calibrates, the parameters they do
reach are fitted by another method, and the published evidence for VI on agent-based models does
not compare it with the NPE that 1.0 builds. No code changes.

## Evidence

- Reach of the derivatives. A whole tick runs in `Dual<N>` (`gradient_tick`,
  `crates/ceteris-econ/src/systems.rs`), but `EconWorld::lift` (`crates/ceteris-econ/src/world.rs`)
  refuses a world with any of 14 mechanisms on: demography, migration, settlement, the wage grid,
  monetary, fiscal and energy policy, state cells, capital, currencies, consumption, disease, the
  price anchor and partial adjustment. Every 1.0 calibration run has several of them on, so none
  can be differentiated. The gradient tests run on the `small_world` and frictionless fixtures
  (kappa_w, delta_w and eta over 1 and 12 ticks; sigma_fl against the reference equilibrium,
  ADR 0531).
- What stands between the derivatives and those mechanisms. Migration flows are integers by
  Hamilton apportionment, populations are integer counts, regime switches are thinned uniform
  draws, money is an i64 ledger whose rounding ADR 0096 holds at derivative 1. Each needs a
  surrogate gradient (straight-through, Gumbel-softmax or stochastic derivatives as in Arya et al.
  2022), and Quera-Bofarull et al. (2025) report surrogate gradients diverging from finite
  differences in later steps of Sugarscape.
- The parameters the derivatives do reach. About ten of the 53 free register entries (spec 17)
  sit in the E0 to E4 block. The five speeds among them are fitted by the E2 band search on the
  full pack (ADRs 0424 to 0436, PREREGISTRATION section 3): half-lives, Phillips and Okun
  statistics against pass bands, under common random numbers. A band indicator has zero gradient,
  and the statistics are not generic over `Real`.
- The evidence for VI. Hamid et al. (2025, workshop paper) calibrate a 1,000-firm supply-chain
  model and report that after 300 evaluations generalised VI has a lower loss than rejection ABC
  after 30,000; there is no NPE or ABC-SMC baseline and gradient passes are not counted.
  Quera-Bofarull et al. (2025) use three toy models with 2 to 9 parameters and compare only
  gradient estimators. Dyer et al. (2024) find neural posterior and ratio estimation the state of
  the art for economic ABMs. Gaussian VI tends to understate posterior variance (Blei et al.
  2017), and any simulation-based method can be overconfident without a coverage check
  (Hermans et al. 2022).
- What 1.0 already builds. NPE as a mixture density network on one amortised round with the
  Kennedy-O'Hagan discrepancy (ADRs 0492 to 0494), ABC-SMC, history matching with emulators,
  SBC and the MMD misspecification check, all in `ceteris-calibrate`. The budget of about 3,000
  runs a night (spec 15.2) is sized for them, so VI's saving in evaluations does not bind.

## Decisions

### D1. Does 1.0 build gradient-based variational inference?

Options:

- A. Build it in P9: extend `lift` to the full schedule with surrogate gradients through the
  discrete mechanisms, make the E2 statistics generic over `Real`, add a generalised-VI optimiser,
  and check it against NPE by SBC and by MMD between the two posteriors. Several weeks of P9, on
  evidence that does not yet show it beats NPE.
- B. Move it to after 1.0 (1.x, ADR 0314). Keep the forward-mode derivatives and their tests as
  built infrastructure. Revisit when `lift` covers the full 1.0 schedule, or when NPE fails SBC or
  the NPE and E2 budget passes about 3,000 runs at the 60-parameter ceiling. A built VI is checked
  by SBC with VI as the procedure and by MMD and marginal coverage against the NPE posterior on
  the same summaries, and its posterior mean is re-run in release mode (ADR 0096).
- C. Gradient-assisted moment fitting for the E2 speeds only. It needs the same `lift` work and
  adds nothing while the bisection converges; it stays the fallback if E2 misses a band.

Recommendation: B. The derivatives stop at fixtures with 14 mechanisms off, the parameters they
reach are already fitted, and no published comparison puts VI ahead of an SBC-checked NPE on an
economic ABM. B keeps the built derivatives and states what would bring VI back.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0858

## Spec changes

- 15.2: the VI row says after 1.0 with the trigger; the as-built paragraph names ADR 0858 in
  place of #1610 (ADR 0858).
- `specs/p9/PLAN.md`: Out of P9 lists gradient-based VI (ADR 0858).
