# RFC 0596. Capital has no initial drift

Status: accepted
Date: 2026-12-24
Design sections: 7.5, 15.1; `specs/econ/SPEC.md` (Initial drift); amends ADR 0103
Release: 1.0, P3 (#1715; needed by P3 gate item 6)
Research: [The initial capital drift: what the rule does to China, Latvia and Bulgaria, and a backtest fixed in advance](../docs/research/capital-drift-backtest-2026-12-24.md)

## Summary

ADR 0103 starts each country off its steady state. Its productivity keeps part of its trend of 1995 to 2000, and its capital closes the gap to a steady-state capital-output ratio over the same half-life. The second part takes capital from fast
growers: Latvia ends with 2.4% of its capital of 2000, China with 62%, and Iraq, on the full pack, with 1/32,000, which stops the reference of P3 gate item 6 at month 204. A backtest whose criterion was fixed before it ran says to drop it.

## Decisions

### D1. What does capital do at the start of a run?

Options:

- A. Nothing. No system reads `f_gap`, and the fixed factor stays at its value of 2000 unless a section moves it (`section.capital`). The TFP drift of ADR 0103 is unchanged.
- B. The rule as built, with the CES inverse that #1715 asks for. It predicts the change in ln K/Y over 10 and 20 years with about twice the error of no change, unweighted, and the inverse makes the extreme cases worse.
- C. The gap at the world's growth rate, or that gap shrunk by its measured slope. The first is no better than B, and the slope is 0.000, so the second is A.

| Root mean square error, ln K/Y | 10 years | 10 years, by GDP | 20 years | 20 years, by GDP |
| --- | --- | --- | --- | --- |
| No drift | 0.268 | 0.190 | 0.421 | 0.311 |
| Own growth (as built) | 0.567 | 0.337 | 0.826 | 0.505 |
| World growth | 0.581 | 0.327 | 0.854 | 0.487 |
| Shrunk world | 0.268 | 0.190 | 0.421 | 0.311 |

Recommendation: A. The criterion took a rule only if it beat no drift at both horizons, weighted and not. None does.

Decision: A, by Antonio ("Drop it"), 2026-12-24.
Row: ADR 1039

## Consequences

- phi is 1 everywhere, so the wage floor of ADR 0103's section grows with productivity alone, and #1717's two readings of it agree.
- Every run on a pack with S23 on moves. The committed goldens run with S23 off or on inputs without drifts, and none moves.
- `f_gap` is still built and read into the inputs' digest, and nowhere else, so the calibrations made on today's packs still load and no table changes. The column goes with the next change of the pack's tables that is blessed (#1708).
- `systems::drift_factors` keeps its pair of multipliers, the second now 1, while `ceteris-compare` reads it.

## Tests

- `drift_fades_with_half_life`, `drift_factors_are_one_at_tick_0_and_when_off`, `drift_off_keeps_the_steady_state`, `drift_is_zero_at_the_first_tick`.

## Spec changes

- `specs/econ/SPEC.md`: Initial drift (data and system), `econ_countries.arrow`; `spec/17`, P153.
