# RFC 0556. The tariff comparison's reference is continued from the calibration's own root

Status: accepted
Date: 2026-12-23
Design sections: 19
Release: 1.0, P3 gate item 6 (#1702, #171)
Research: [The drifted reference: why the direct solve sticks, and the calibration's own root](../docs/research/reference-drift-continuation-2026-12-23.md)

## Summary

P3 gate item 6 compares the tariff experiment with the reference equilibrium at drifted
fundamentals (RFC 0437), and on the full pack that reference has never solved. The direct solve
starts at undrifted prices, where cells whose costs are no longer covered have no output; their
equations are flat in their own prices, so Newton and the tatonnement fallback stick. The
calibration's own prices and wages are an exact root once the wage floors above its wages are
slack. This RFC reaches the drifted reference by the continuation of ADR 0565 from that root. The
tolerance, the model and every pass criterion are unchanged.

## Decisions

### D1. How does the tariff comparison solve its reference on a calibrated pack?

Options:

- A. Directly from the calibration's prices, with the tatonnement fallback (now). Fails the full
  pack, and four of sixteen drifts on the P2 fixture.
- B. Directly, with GMRES preconditioned by the province blocks. The linear solves reach their
  tolerance, but Newton still starts among idle cells.
- C. By continuation from the calibration's own root: the wage floors above its wages start slack
  and rise to their values while productivity and the fixed factors drift; each later month
  continues from the last, and the branch from the baseline by its duties and kernel weights.

Recommendation: C, because it removes both causes, starts from a point known to be exact, and names
where the branch ends when it stops, which tells a missing equilibrium from a failed search.

Decision: C, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0917

## Spec changes

- 19 (performance rules): the tariff comparison's reference is continued from the calibration's own
  root (ADR 0917).
- econ SPEC, GE reference model: what the continuation moves, its start, its step control and its
  kept preconditioner (ADR 0917).

## Tests

- `ceteris-reference` `tests/continuation.rs`: a drift that idles cells at the direct start is solved
  by continuation and not by the direct Newton
  (`continuation_follows_a_drift_that_idles_cells_at_the_start`); slack floors make a natural-rate
  root exact, and the continuation from it reaches the direct root
  (`slack_floors_start_a_continuation_at_a_natural_rate_root`).
- `ceteris-compare` `tests/p3_reference_ci.rs`: `the_reference_solves_at_every_month_read`, run by
  hand on a new full pack.
