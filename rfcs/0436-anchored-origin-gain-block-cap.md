# RFC 0436. The origin gain's block cap from the anchored rule's own block map

Status: accepted
Date: 2026-12-06
Design sections: 8.2, 17
Release: 1.0 (#1017)
Research: [The origin gain's block cap under the money-anchored rule](../docs/research/anchored-block-gain-cap-2026-12-06.md)

## Summary

ADR 0562 caps the money-anchored rule's origin gain a_o at the share P03d of its coupled block's
limit gain, and that limit (ADR 0267) is measured on the stock-flow rule's block map. ADR 0575
builds the anchored rule's own block map for the stock limit. This RFC takes a_o's block cap from
that map, scaling a_o alone, and has the anchored stock limit read a_o at the new cap. On the CI
pack the anchored map binds in no block, so the change lifts the stock-flow cap in 153 cells
(default mode) and 1,456 (frictionless) and leaves the E3 stability radius at 1 within its
resolution (1.0004 x/ 1.0009 before, 0.9996 x/ 1.0008 after). The stock-flow rule is unchanged;
the anchor is off by default, so the defaults' goldens do not move.

## Decisions

### D1. Which block map sets the origin gain's block cap under the anchored rule?

Options:

- A. The anchored rule's own (ADR 0575's step at kappa2 0): the gain scale b of ADR 0267 found
  on the map with a_i = min(a_o, 2 m / J_cell) / m on the own term, kappa_b,g at its per-good cap
  (ADR 0563) and kappa_m as run, default anchor parameters, default mode and frictionless; the
  limit is b a_i / m where b < 1, infinite otherwise; a run caps a_o at min(a_o, 2 m / J_cell,
  m L^a_cell). Written as two more columns (calibration format 12).
- B. Keep ADR 0562's cap from the stock-flow map: binds in 153 and 1,456 cells whose anchored
  block is within its margin, a cap from dynamics the run does not have.
- C. The per-market J2 cap only, no block guard: drops the protection against a block mode
  that ADR 0267 exists for.

Recommendation: A, because a gain's limit must come from the map of the rule the run uses, as
ADR 0575 already decided for the stock limit; B is measured not to be that limit, and C removes a
guard a different pack may need.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0591

### D2. Which a_o does the anchored stock limit read?

Options:

- A. a_o at the D1 cap: the stock limit is measured at the run's price gains (ADR 0574), and
  under the anchor those are D1's.
- B. a_o at ADR 0562's cap: measures the stock limit at gains no run uses.

Recommendation: A, because ADR 0574 measures K_b at the run's price gains.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0592

### D3. Does the block scale move kappa_b too?

Options:

- A. No: the scale moves a_o alone; kappa_b keeps its per-good cap (ADR 0563), which bounds the
  good-level mode from the good's own J.
- B. Scale kappa_b jointly with a_o: lowers kappa_b a second time where the per-good cap already
  holds, and lowers it where only the origin mode binds. Not measured.

Recommendation: A, because each gain is capped by the mode it drives; the block cap of ADR 0267
exists for the per-origin mode, and the good-level gain has its own derived cap.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-06.
Row: ADR 0593

## Spec changes

- Trade SPEC, Money-anchored rule: a_o capped at m L^a_cell, the anchored block limit (ADRs 0591,
  0593).
- Trade SPEC, Block gain: the anchored block limit of a_o, its columns (calibration format 12),
  and the anchored stock limit at a_o's new cap (ADR 0592).
- 17, P03d: the anchored origin gain's block share is of the anchored rule's own block map
  (ADR 0591).

## As built

#1017, on main a1bd6c5 with RFC 0436 merged. The anchor is off by default, so the defaults'
goldens do not move.

- D1, D3: `ceteris_calibrate::block::anchored_limits` builds each block with own gains a_i =
  min(a_o, 2 m / J_cell) attached through the anchored step (`AnchorTerms::step`), whose gain scale
  multiplies the own term alone; the limit is b a_i / m where b < 1. Calibration format 12 adds
  `anchored_block_limit_{default,frictionless}`, read into `MarketElasticity::anchored_limit`
  (validated positive), which `MarketElasticity::gain_cap` reads in place of the stock-flow limit.
- D2: `block::stock_limits` under the anchor reads a_o capped at the anchored block limit.
- `tests/golden/p2-fixture/calibration` re-blessed at format 12; the p0 and p2 goldens pass.
- CI pack recalibrated at format 12 (13,400 cells): the anchored block limit is infinite in every
  cell, both modes (the stock-flow limit was finite in 153 and 1,456). The anchored stock limit's
  smallest values are 0.013 (309 cells, default, as before) and 0.028 (153 cells, frictionless,
  was 0.029). E3 stability radius 1.0000 x/ 1.0007 (the mode in LVA 0.77, SVN 0.14, MLT 0.06;
  radius 1.0000 with the local origin term off).

## Tests

- `ceteris-calibrate` block: the anchored step's gain scale moves the own gain alone (a block
  with good and nominal terms gives the same step at scale 0.5 and 1 in its good-level part).
- `ceteris-econ` calibration: a non-positive anchored block limit is refused; format 12 is read.
- `p5_price_anchor`: the anchored gain caps read the anchored block limits.
