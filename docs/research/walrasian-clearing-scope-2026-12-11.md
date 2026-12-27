# Walrasian clearing in 1.0, after the Branch E and L results (2026-12-11)

Question (#207): does the Walrasian price-formation mode of Section 8.2 and switch S01 belong in
1.0? Antonio decided on 2026-11-06 to decide after the results of Branch E (short-run trade
adjustment) and Branch L (lanes). Both are in. This study collects what bears on the answer.

## What the mode is and what exists

- Section 8.2: "A Walrasian mode solves clearing prices by Newton iteration each tick, for
  equilibrium-nesting tests and as a robustness switch." S01 (17.2) lists it as the alternative to
  the stock-flow rule; Section 14's table names "Walrasian vs inventory pricing" as a module
  switch; Section 22 lists a "Walrasian fallback switch" against price oscillation.
- Nothing of it is built. The trade SPEC records it as "Deferred to P3: V1 uses the stock-flow rule
  converging to the GE reference, which is the stronger test". The progress report of 2026-11-04
  lists it under deferrals.
- The Walrasian equations are built, as the GE reference model (`ceteris-reference`, ADR 0023):
  node prices and wages that clear every market, Walras's law closing the system, solved by
  Newton-Krylov with capped steps, nonmonotone Armijo backtracking (ADR 0599) and an
  Anderson-accelerated tatonnement fallback.

## The nesting role is already filled

- Section 3 requires each behavioural rule to be a relaxation of an optimizing benchmark: inventory
  pricing converges to Walrasian clearing. V1 checks exactly that: the stock-flow rule under
  frictionless settings converges to the reference equilibrium (fixture and pack, `specs/econ/SPEC.md`
  H1/V1).
- C4 (RFC 0434) compares the long-run tariff effect of the simulation with the reference
  counterfactual, on the CI pack and on the full pack. The full-pack nesting test passed on
  2026-12-09 (#1037, PR #1120).
- A per-tick Walrasian mode would test the same equations a second time, at each tick instead of at
  the steady state. It adds no benchmark the reference does not already supply.

## Branch E result

The short-run trade fit has no root on the full pack (2026-12-06, #200): S12 stays off and trade
sourcing adjusts at once (ADR 0637). With S12 off, the remaining short-run departure from a
Walrasian economy is the price rule itself: stocks, rationing and gradual price adjustment. That is
the mechanism Section 8.2 takes from Pichler et al. (2022), whose rationing rules were tested
against 2020 data. A Walrasian mode removes it; the question is whether a run without it is a model
users need inside 1.0, or a comparison the reference already gives at the steady state.

## Branch L result and cost

- Branch L found lanes at 0.6 to 0.7 of scalar throughput and about 350 MiB a lane, so ensemble
  members run as lone worlds one after another (owner, 2026-11-08). Ensemble cost is therefore the
  tick cost times members; nothing amortises a per-tick solve across members.
- The tick is at its budget without any solve. Section 19.2: 34 ms on the 10-goods pack; the
  45-goods tick on a quiet host "an estimate near 135 ms, not yet confirmed against the 160 ms
  ceiling", while a quiet run on 2026-11-08 had dispatch alone at about 163 ms (#202).
- One reference solve of the full pack's baseline took 75 Newton steps to converge (6.662e-11,
  PR #1120); before ADR 0599 it did not converge at all (#1037, 5,000 tatonnement iterations at the
  clip). Each Newton step needs Krylov iterations over every node price and wage. No per-solve time
  is recorded; the whole full-pack nesting test, solves and simulations together, took 1,388 s on 32
  vCPU. Estimate, not measured: a warm-started per-tick solve needs fewer steps than a cold one,
  but even a few Newton-Krylov steps over the full system are seconds, not milliseconds, against a
  160 ms tick.
- Robustness: a solver that needed a line-search fix to converge once at the baseline would have
  to converge at every tick of every member, including shocked and wartime states far from any
  equilibrium. A failure there stops the run or needs a fallback, which is the stock-flow rule.

## Process rules that apply

- Wire-or-park (ADR 0353): at most three kernels without a path from a run. A mode that is off in
  every default run and every gate test is such a kernel unless a gate uses it.
- Off-by-default switches are reviewed at each phase gate: default, dated issue or deleted
  (ADR 0354).
- The 1.0 scope rule (ADR 0207) keeps a feature on the 1.0 path when the release needs it.

## Options

- A. Out of 1.0, kept as a post-1.0 option of S01: Section 8.2, 14 and 22 and the trade SPEC say
  that equilibrium nesting is tested against the GE reference (V1, C4) and that the per-tick mode
  is post-1.0; a Post-1.0 issue holds it.
- B. In 1.0, built in P3: a per-tick Newton clearing of node prices behind S01, its own nesting and
  determinism tests, and a cost line in 19.2.
- C. In 1.0, built later as a P9 model-uncertainty switch, next to the other 17.2 alternatives.

Recommendation: A. The benchmark the mode was meant to provide exists and is tested at the full
pack's scale; the mode's per-tick cost is far above the tick budget on present evidence; it would
sit off by default, against ADRs 0353 and 0354; and its failure mode (no clearing price at a tick)
falls back to the rule it replaces. B and C buy a second test of equations already tested, at a
cost the budget cannot carry.
