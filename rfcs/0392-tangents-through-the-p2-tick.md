# RFC 0392. Threading tangents through the P2 tick

Status: accepted
Date: 2026-11-30
Design sections: 15.2; ADR 0096; `specs/inference/SPEC.md` (State components, Branch A)
Release: 1.0 (P9 Branch A1, #227)
Research: none (design within ADR 0096; the evidence is the read sites cited below)

## Summary

The P2 kernels are generic over `Real` (#774, #809, #821): PIGL demand, the wage step, the
clearing wage, the price step and CES production, each checked against central differences and
bit for bit in release. What remains of A1 is carrying tangents from parameter to output through
a whole tick, which ADR 0096's test needs (Dual gradients of the P2 golden scenario within 1e-6
of finite differences under common random numbers). Three questions are open.

First, ADR 0096 keeps ledger balances fixed-point with no tangents. But the tick's behaviour
reads balances: pops' final demand spends `to_numeraire(ledger.money(pop))` (econ `systems.rs`,
the demand system) and enterprises' input budget reads their cash (the purchase system). A
balance with no tangent drops the income channel from every gradient, a first-order term (PIGL
spending moves one for one with money), so the 1e-6 test cannot pass for any parameter that
moves a wage, a price or a profit. Relaxing the test to the parameters that touch no money would
change a pass criterion after seeing the design, which the laws forbid.

Second, the tick reads parameters from `EconParams`, a flat `f64` struct that the edit path, the
static digest and the snapshot use. Third, the world stores its float state as `Vec<f64>`.

## Decisions

### D1. How do ledger balances carry tangents?

Options:

- A. A tangent shadow per money account in calibration builds: each posting adds the tangent of
  the flow it posts (the rounding to minor units is held, its derivative 1), and a read returns
  `to_numeraire(balance)` as the value with the shadow as the tangents. The i64 ledger, its
  invariants and the release path are unchanged.
- B. Behaviour reads a float money state kept beside the ledger instead of the ledger: changes
  what release runs read, so the goldens move.
- C. Keep ADR 0096's rule and restrict the gradient test to parameters that move no money: a pass
  criterion changed after the fact.

Recommendation: A, because it keeps the ledger as the one record of money (ADR 0096's intent)
while restoring the income channel, and release is untouched.

Decision: A, taken under Antonio's standing no-wait rule (2026-11-28) and his go-ahead of
2026-11-30 (decide on evidence and proceed); Antonio may override.
Row: ADR 0467

### D2. How do parameters carry tangents?

Options:

- A. A seed list: a calibration run names up to N parameters by their edit-target names
  (`econ.kappa_w`, the parameter names of the edit path, spec 14.2), each given tangent slot j. Kernel call sites read
  a parameter through the list, which returns `T::cst(value)` for an unseeded parameter and the
  seeded `Dual` otherwise; for `f64` it returns the value. `EconParams`, its digest, its edits
  and its snapshot stay `f64`.
- B. Make `EconParams` generic over `T`: every one of its fields, the digest, the edit path and
  the snapshot change, for about ten seeded parameters at a time.

Recommendation: A, because it touches only the read sites of the parameters being calibrated
and leaves every public format alone.

Decision: A, taken under the same rule, 2026-11-30.
Row: ADR 0468

### D3. How does the world store its float state?

Options:

- A. The float state of the econ world and the trade markets becomes generic, `Vec<T>` with
  `T = f64` by default, so release types and code are unchanged and calibration builds
  instantiate `Dual<N>` (ADR 0096: the same code as the golden runs).
- B. Keep `f64` state and add a parallel tangent array per float field, with tangent update code
  beside each kernel: a second implementation of every system, which ADR 0096 rejected for JAX.

Recommendation: A, because it is ADR 0096's design and the only option with one implementation.

Decision: A, taken under the same rule, 2026-11-30.
Row: ADR 0469

## Order of work

1. The seed list and the ledger shadow in `ceteris-core`, each with unit tests.
2. The econ and trade state generic, the release goldens checked after each system.
3. `dual_gradients_match_central_finite_differences_under_crn_to_1e_6` on the P2 golden scenario,
   pass numbers as fixed in ADR 0096.
4. The soft clip and softmax rationing of calibration builds, then the same test against
   `ceteris-reference` (ADR 0113's amendment).

## Spec changes

- `specs/inference/SPEC.md`, State components: the ledger tangent shadow (D1), the seed list
  (D2) and generic state (D3).
