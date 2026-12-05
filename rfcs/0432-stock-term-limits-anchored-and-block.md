# RFC 0432. The stock term's limits under the anchored rule and in coupled blocks

Status: accepted
Date: 2026-12-05
Design sections: 8.2, 17
Release: 1.0 (#908, #1003)
Research: [The stock term's stability region under the anchored rule and in coupled blocks](../docs/research/anchored-stock-term-region-2026-12-05.md)

## Summary

The stock-flow rule caps each market's inventory gain at the share P03d of its per-market limit
(ADR 0506); the money-anchored rule reads one uniform kappa2, and the coupled-block cap of
ADR 0267 is computed at kappa2 0. On the CI pack the anchored rule's uniform gain alternates in
Slovenian fuel at kappa2 0.005, and with the per-market cap both rules grow in Chinese fuel, a
mode of the country's block, from a level between 0.05 and 0.1 (stock-flow) and between 0.02 and
0.05 (E3). This RFC gives the anchored rule the per-market cap at its own gain, adds the stock
state to the block map with a block limit on the stock gain, and builds the block map under the
anchored rule from that rule's own terms. kappa2 stays 0 by default (ADR 0508), so no run at the
defaults changes.

## Decisions

### D1. Which inventory gain does the anchored rule's stock term read?

Options:

- A. kappa2_cell = min(kappa2, m L2_cell) as ADR 0506, with L2_cell the per-market limit at the
  cell's capped origin gain a_o (ADR 0562). The anchored single-market map is the stock-flow one
  with kappa1 replaced by the cell's own gain, so the region is the same Jury conditions there.
  Removes the SVN fuel mode (1.031 at a uniform 0.005; 0.9993 capped at K 0.02).
- B. One uniform kappa2, as built: outside the region for any K the study tried.
- C. L2_cell at the full own gain a_o (1 - w_o) + kappa_b w_o (1 - W_g), w_o the cell's weight in
  lbar_g: measured the same as A (1.0151 against 1.0146 at K 0.05), with weights that move.

Recommendation: A, because it is the derived region of the rule's own single-market map, the
same treatment the stock-flow rule already has, and C gains nothing measurable; the good-level
coupling it reaches for belongs to the block (D3).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-05.
Row: ADR 0573

### D2. How is the stock gain bounded in a coupled block?

Options:

- A. The block map of ADR 0267 carries the stock deviation sigma_i = dS / S\* of each stocked
  cell (coverage s > 0, good not competitively stored), sigma_i,t+1 = sigma_i,t + (made_i -
  o_i) / s, and the stock term in its price step, x_i,t+1 = x_i,t + kappa_i e_i - k2_i
  (sigma_i,t+1 - o_i), as the single-market map of the trade SPEC does. The block's stock limit
  K_b is found at the run's price gains kappa1_cell with stock gains k2_i = min(K, L2_cell): K_b
  is infinite where the map is stable at K = U, U the largest L2_cell of the block (each L2_cell
  read up to 1, a step that closes the whole relative gap), else the lower end of a bisection of
  [0, U] to 2^-12 U, stable by P157 as the price-gain scale is. A run caps kappa2_cell =
  min(kappa2, m L2_cell, m K_b). The calibration computes K_b at the default kappa1, m, eta and
  wage parameters, default mode and frictionless, and writes it per cell beside the block limit
  (calibration format 11).
- B. One scale for the price and stock gains together: lowers a stable price gain to make room
  for a stock gain the default does not use.
- C. Measure the whole world's radius and bisect K at run start: sees modes across countries but
  costs minutes per evaluation on the CI pack and far more on the full pack, through a nonlinear
  run.

Recommendation: A, because the failing mode is one country's (CHN fuel), which is what the block
map is built to see, it reuses ADR 0267's measurement and criterion, and it leaves the price-gain
caps as they are.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-05.
Row: ADR 0574

### D3. Under the money-anchored rule, which block map sets the stock limit?

Options:

- A. The anchored rule's own: each cell's step is a_o (e_i - l_g) + kappa_b,g (l_g - lbar) -
  kappa_m nu - k2_i (sigma_i,t+1 - o_i), with e_i the linearized l_o, l_g the mean of e over the
  good's origins in the block at their world weights p (Q + D) / 2 (foreign origins held), lbar
  the same over all the block's markets at their world weights, and nu the block's places' share
  of the change in its currency's index at the index weights (money held). a_o and kappa_b,g at
  their caps (ADRs 0562, 0563) and the default anchor parameters (P03a, P177, P178, E3), default
  mode and frictionless, written as two more columns; a run under the anchored rule reads them in
  place of D2's.
- B. D2's limits, from the stock-flow map: measured too high under E3 (CHN fuel grows at K 0.05,
  inside the stock-flow limit).
- C. Keep the stock term off under the anchored rule: leaves #1003's runaway cells without the
  standard bound.

Recommendation: A, because the limit must come from the rule the run uses; the anchored rule's
good-level and nominal terms couple the block's markets in ways the stock-flow map does not have.
Moving ADR 0562's a_o block cap to the same map is a separate question, filed as its own issue.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-05.
Row: ADR 0575

## Spec changes

- Trade SPEC, Per-market inventory gain: the anchored rule reads kappa2_cell at a_o (ADR 0573),
  capped also at the block stock limit (ADR 0574, 0575).
- Trade SPEC, Block gain: the stock state, the stock limit and its storage; under the anchored
  rule, the anchored block map (ADRs 0574, 0575).
- Trade SPEC, Money-anchored rule: kappa2_cell in the stock term (ADR 0573).
- 17, P03b: capped at the share P03d of the per-market and the block stock limit (ADRs 0574, 0575).

## As built

#908, at main 518f34a. kappa2 is 0 by default, so the defaults' goldens do not move.

- D1: `ceteris_trade::market::reprice_anchored` takes each market's stock gain, and
  `econ::world::inventory_gains` computes it at the cell's capped origin gain a_o under the
  anchor (`MarketElasticity::inventory_gain`).
- D2: `ceteris_calibrate::block` carries a stock state per stocked cell (`Stocked`) and the stock
  term in its step; `Block::stock_limit` measures K_b and `block::stock_limits` writes it for the
  default mode and frictionless. Calibration format 11 adds four columns,
  `stock_limit_{default,frictionless}` and `anchored_stock_limit_{default,frictionless}`, read into
  `MarketElasticity::stock` and validated not negative.
- D3: under the anchor the block step is the anchored rule's own (`Anchored`): own gain on e - l_g,
  the good gain on l_g - lbar at world weights with foreign origins held at 0, and the nominal
  term on the block's share of its currency's index.
- Measurement. ADR 0574 sets K_b at the edge of stability. The single-market stable set in K is
  not an interval (at E 0.6, eta 0.3, eps 2.61, cover 1, kappa1 0.05: stable to 0.037, unstable
  from 0.04 to 0.5, stable from 0.8), so a bisection of [0, U] can land on a later edge. K_b is
  the first exit: a scan of [0, U] in 16 steps and a bisection inside the first unstable step to
  2^-12 U. Decision: first exit, recommended, taken under Antonio's standing rule (ADR 0528),
  2026-12-05.
- CI pack (format 11, 13,400 cells): K_b finite in 12,358 cells (default) and 11,041
  (frictionless); smallest 0.026 and 0.027 (stock-flow), 0.013 (309 cells) and 0.029 (anchored).
  Radius at kappa2 0.05 and 0.1: stock-flow 1.0005 and 0.9994 (was 1.160 in Chinese fuel at 0.1),
  E3 1.0001 and 0.9990 (was 1.0146 at 0.05), each within its resolution of 1; the mode left is a
  slow local mode in Latvia and Slovenia that is there with the stock term off (1.0009, 1.0022).

## Tests

- `ceteris-calibrate` block: a single stocked market's block limit is its stability region
  (stable at 0.9 L2, unstable at 1.1 L2, K_b within [0.9, 1.1] L2, infinite when the cell's limit
  is L2); a block stable at its cells' limits has no stock limit; the anchored step with no
  within or across weight is the stock-flow step, bit for bit, and with weights adds l_g - lbar.
- `ceteris-trade` market: the anchored rule's stock term reads each market's own gain.
- `ceteris-econ` calibration: a negative block stock limit is refused.
