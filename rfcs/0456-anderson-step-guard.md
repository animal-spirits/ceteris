# RFC 0456. The tatonnement fallback keeps an Anderson step only where the step shrinks

Status: accepted
Date: 2026-12-11
Design sections: 19.4; econ SPEC reference equilibrium
Release: 1.0 (#1102)
Research: [The reference solver's tatonnement fallback: a residual safeguard on the Anderson step](../docs/research/anderson-safeguard-2026-12-11.md)

## Summary

The reference solver's fallback mixes the tatonnement map by Anderson acceleration (memory 5)
with no safeguard beyond a restart when the step grows tenfold. Anderson mixing is not globally
convergent. This RFC keeps an accelerated iterate only where the step it leads to is no larger,
in the max-norm, than the plain step it replaced; otherwise that plain step is taken. On the
fixture the fallback then needs 84 iterations on average where it needed 102. It does not make
the fallback converge on the CI pack, where the plain map does not contract; the radar's
hypothesis that the accelerator caused #1037 is not borne out.

## Decisions

### D1. Does the tatonnement fallback guard its Anderson step?

Options:

- A. No guard: the tenfold restart only (now).
- B. Lazy residual guard (Peng et al. 2018): after an accelerated iterate, compare its step's
  max-norm with the plain step's; if larger or not finite, take the plain step from the previous
  iterate, keeping the Anderson history. No extra evaluation.
- C. Safeguarded type-I Anderson (Zhang, O'Donoghue and Boyd 2020): accept the accelerated
  iterate when the residual is below a decaying multiple of the first, with Powell-type
  regularisation of the least squares. Globally convergent for nonexpansive maps, which the
  clipped tatonnement map is not shown to be; more parameters.

Recommendation: B, because it is the standard cheap safeguard, costs no evaluation, and on the
fixture converges from all 41 starts in fewer iterations on 40 (mean 84.0 against 102.4, most 99
against 128). C's guarantee needs a nonexpansive map, which the CI pack's plain map is not (it
diverges there), so its extra machinery buys nothing measurable. A leaves the known failure mode
of undamped Anderson mixing in place.

Decision: B, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0631

## Pass criteria

- Fixture: from the data state and from ten starts perturbed by sd 0.05, the guarded fallback
  converges within 95 iterations (the unguarded one needs more than 95 on four of the ten).
- Every reference test passes unchanged; hashes and goldens are unchanged (the fallback runs
  only where Newton fails, and its root is refined by Newton to 1e-10).

## Spec changes

- 19.4: the GE reference model's Anderson step is kept only where the step does not grow
  (ADR 0631).
- econ SPEC, reference equilibrium: the fallback names the guard (ADR 0631).
