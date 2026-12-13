# RFC 0475. The output gap of the policy rule

Status: accepted
Date: 2026-12-13
Design sections: 9.2, 9.3; money SPEC (Equations); ADRs 0089, 0176, 0177, 0182
Release: 1.0, P5a (#1319, split from #543)
Research: none new; CBO (2001), Orphanides and van Norden (2002) and HLW (2017) are cited below

## Summary

System 230's rule `i = max(lb, r* + pi + a_pi (pi - pi*) + a_y y)` reads `y` as the log of a
country's employment against its first-step level, a labour-input proxy marked as a shortcut, and
the HLW filter takes the same series as its output. P35's `a_y` comes from rules estimated on
output gaps (ADR 0679), and the proxy drifts from natural employment once labour supply moves.
The model has a production function per enterprise and a base point at the natural rate
(ADR 0089), so potential output can be read off the model itself.

## Decisions

### D1. What output gap does a bank's rule read?

Options:

- A. Production-function gap: the log of the country's real value added at this tick's
  employment over its value added at every enterprise's natural-rate employment L0, both under
  this tick's productivity and capital. At L0 value added is `A VA0`, so potential needs no
  state. HLW's annual observation becomes the log of real value added against the first step.
- B. Keep the employment proxy.
- C. A one-sided statistical trend (HP filter, or HLW's own filtered gap) of the model's output.

Recommendation: A, because it is the production-function method the CBO uses for potential
output (CBO 2001), it reads output as the estimated slopes assume, and it is exactly zero at the
base point where ADR 0089 puts every country at u*. C's one-sided trend is revised heavily at
the end of the sample and can give a gap of the wrong sign in real time (Orphanides and van
Norden 2002), and HLW's gap waits on its annual update (#1314). B reads labour input, not output,
and leaves the shortcut in place. A counts only labour slack: an input shortage lowers neither
term, so the bank does not ease into a supply shortfall. When ADR 0177 makes u* move, L0 moves
with it; while labour supply is fixed (population off) L0 is natural-rate employment.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0686

## References

- Congressional Budget Office (2001). CBO's Method for Estimating Potential Output: An Update.
- Orphanides, A. and S. van Norden (2002). The unreliability of output-gap estimates in real
  time. Review of Economics and Statistics 84(4), 569-583.
- Holston, K., T. Laubach and J. C. Williams (2017). Measuring the natural rate of interest:
  international trends and determinants. Journal of International Economics 108, S59-S75.

## Spec changes

- Money SPEC, Equations (policy rule): `y` is the production-function gap; HLW reads log real
  value added (ADR 0686).
