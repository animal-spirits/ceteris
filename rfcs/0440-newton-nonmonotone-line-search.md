# RFC 0440. The reference solver's Newton steps backtracked by a nonmonotone Armijo test

Status: accepted
Date: 2026-12-09
Design sections: 19
Release: 1.0, P3 gate item 6 (#1037, #171)
Research: [The reference solver's Newton step: which line search](../docs/research/newton-line-search-2026-12-09.md)

## Summary

The econ SPEC solves the reference equilibrium with Newton-Krylov "(scipy)", but the Rust solver
takes Newton's capped step without the line search scipy's `newton_krylov` applies by default. On
the full pack's baseline Newton fails and the tatonnement fallback cannot recover, because its
base map diverges there (#1037), so P3 gate item 6 has no full-pack verdict. This RFC backtracks
each capped Newton step by a nonmonotone Armijo test on the residual's 2-norm. Tolerance, step
cap, iteration cap and fallback are unchanged; only the steps Newton accepts change.

## Decisions

### D1. Which line search do the reference solver's Newton steps take?

Options:

- A. None: the step capped at 0.3 and taken whole (now). Fails the full pack's baseline (#1037).
- B. Monotone Armijo on the residual's 2-norm (scipy's default; the test `continuation::corrector`
  uses): stalls the reference test `unreachable_destination_solves` at 7e-8 after 200 steps.
- C. Nonmonotone Armijo (Grippo, Lampariello and Lucidi 1986): accept step t when the new 2-norm is
  at most (1 - 1e-4 t) times the largest 2-norm of the last 10 iterates, halving t from the cap;
  below 1e-4 of the cap take the step. Passes every reference test with equal or fewer steps and
  solves the full pack's baseline and tariff branch by Newton.

Recommendation: C, because it is the standard globalisation for Newton on a curved residual
surface, it keeps scipy's sufficient-decrease constant and halving, and it is the only option that
passes every reference test (B stalls one at 7e-8) and also solves the full pack, where A failed.
The full pack's logged residual, its max-norm, rises from 3.95 to 5.28 before it converges; the
Armijo test reads the 2-norm, so that rise alone does not show a monotone test would refuse it.

Decision: C, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-09.
Row: ADR 0599

## Spec changes

- 19 (performance rules): the GE reference model's Newton steps are backtracked by a nonmonotone
  Armijo test (ADR 0599).
- econ SPEC, reference equilibrium: the solve names the line search, memory and constants (ADR 0599).
