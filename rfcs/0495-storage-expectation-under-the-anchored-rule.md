# RFC 0495. The storage expectation under the money-anchored rule

Status: accepted
Date: 2026-12-14
Design sections: 8.2, 12.2, 17 (P146); specs/trade/SPEC.md Competitive storage, Block gain; ADRs 0091, 0338, 0575
Release: 1.0, pre-P3 (#1375, for #1373 and #588)
Research: [The storage expectation under the money-anchored rule](../docs/research/storage-expectation-under-the-anchored-rule-2026-12-14.md)

## Summary

A stored good's origin market keeps an expected log-price change pi^e_og that moves by g_s
(P146) toward the cell's step (ADR 0091). Under the money-anchored rule (ADR 0338) the run and
the block map (ADR 0575) take the cell's whole step: the relative term a_o (l_o - lbar_g), the
good-level term kappa_b (lbar_g - lbar) and the nominal term. #1375 found the p2 fixture's
calibration stops at good 0's psi 120 and asked whether the expectation should follow the own
term only, on the reading that the good-level term reaching the expectation is the cause and
that the stock-flow rule's expectation follows its own term. The probe does not bear that out.
The stock-flow rule's expectation follows its whole step too. Dropping the good-level term
moves the fixture's first failing psi from 90 to 100 and leaves psi 120 failing; at the
approved psi 10.42 (ADR 0732) every rule tried reads the same radius, 0.9940. At psi 120 the
storage loop's own momentum at the origin gain holds the block out (1.0096 at kappa_m 0, 1.0113
with kappa_b 0 as well, 1.0018 with g_s 0), a term every rule keeps, and the stock-flow map is
outside as well (1.022). The sources read have storers forecasting their own price, whole.
This RFC keeps the whole step and records that the psi limit is not an expectation question.

## Decisions

### D1. Which step does a stored market's expectation follow under the money-anchored rule?

Options:

- A. The own term only, a_o (l_o - lbar_g). The fixture's default mode runs unlimited to psi
  80 instead of 70 and stops at 100 instead of 90; psi 120 still stops. The expectation is zero
  for every origin when a shock is common to the good, so storage no longer speculates on a
  world harvest failure, the case DESIGN 15.7 brings storage in for. No source read has a
  storer forecasting its price relative to the same good elsewhere. Goldens: none move
  (storage and the anchor are both off by default); every anchored storage-on run changes.
- B. The whole step, as now. The rule ADR 0091 wrote ("toward the cell's own step") and the
  one the stock-flow rule applies (its step, world pi^e included). It is the arbitrage of
  Frankel and Hardouvelis (1983), expected price change less storage costs against a nominal
  rate, which P56's k carries; Deaton and Laroque's storers forecast the commodity's price
  itself. Fixture: unlimited to psi 70, limits bind at 80, stops at 90, eight times the
  approved value. Nothing moves.
- C. The whole step less the nominal term, or less the index's change (a real step). Same
  radii as B to three digits at every psi tried (psi 80 at gains / m: 1.0028 and 1.0031
  against B's 1.0029). P56's k holds a fixed nominal rate, so a real step against it mixes the
  two. Every anchored storage-on run changes for no measured gain.
- D. a_o l_o, the stock-flow map's form: not the cell's price change under this rule. Stops
  at 90 as B does.

Recommendation: B, because the storer's return is its own price change and the literature and
the stock-flow rule both take it whole; A buys 10 psi on the fixture at the cost of storage's
response to a good-wide shock, and no option reaches psi 120.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0747

## Not decided here

- What sets the full pack's limit at psi 16 to 18 (#1373). The fixture fails in the default
  mode from psi 90; the pack failed frictionless at 18 to 20 in cell 55's block. The fixture
  does not reproduce that mode. The storage-on recalibration of the full pack at psi 10.42
  (RFC 0485) is still the check. A calibration that stops in `block::nominal_limits` now
  prints the block's radius at kappa_m 0, with g_s 0 and with kappa_b 0, which is the probe
  cell 55's block needs at psi 20.
- What the anchored scale moves. ADR 0593 scales a_o alone and left the joint scale
  unmeasured. On the fixture the anchored map is outside its region below about a quarter of
  a_o's cap at every psi, storage or not (1.017 at 0.1 and 1.026 at 2^-12, psi 10.42; 1.04
  with no stored state), because kappa_b stays at its cap; the rows of #1375's table are that
  mode. Scaling kappa_b and kappa_m with a_o brings the small-gain end to 0.998 to 1.001. At
  the approved psi no block of the fixture or the CI pack has a finite limit (at psi 20 the CI
  pack's default mode has 150 a_o-limited cells, smallest limit 0.026, and calibrates), so
  this is its own item.

## Spec changes

- specs/trade/SPEC.md Competitive storage: the expectation follows the cell's whole step under
  the money-anchored rule as under the stock-flow rule, with the reason and the fixture's psi
  figures (D1). Block gain: the map's expectation row is the whole step (D1); the kappa_m
  limit's error names the mode. Test plan: the three new tests.
- DESIGN 17 P146: the step the expectation follows (D1).

## Implementation

No rule changes. Two tests hold the decision: `anchored_storage_expectation_follows_the_whole_step`
(`ceteris-trade`, a run's step) and `anchored_block_expectation_follows_the_whole_step`
(`ceteris-calibrate`, the block map on the fixture with storage on). Both fail under option A.
`block::nominal_limits` adds to its error, for a block with no stable kappa_m, the block's
radius at kappa_m 0, with g_s 0 and with kappa_b 0, so a pack that stops there names its mode
(`psi_120_stops_the_fixture_and_names_the_mode`).
