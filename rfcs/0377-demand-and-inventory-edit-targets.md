# RFC 0377. Edit targets for a demand shift and an inventory shock, and the E2 speed shocks

Status: accepted
Date: 2026-11-30
Design sections: 14.2, 15.2; ADRs 0155, 0381, 0382; `specs/inference/PREREGISTRATION.md` section 3
Release: 1.0 (P9 Branch E2, #242, #755)
Research: none (design choice on existing mechanisms; the statistics are pre-registered)

## Summary

Branch E2 calibrates kappa1 and kappa2 on the half-lives of two shocks in paired branches forked
at a 2005 tick (PREREGISTRATION.md section 3): a permanent 1% demand shift and a 10% inventory
shock. No scenario edit reaches goods demand or market inventories today (14.2 targets:
parameters, border icebergs, tariffs, non-tariff barriers, wages, switches). A branch shock is
an edit, because the edit list is the only causal record of a run (ADR 0155), so each shock
needs a target, and a target is a public name. This RFC names the two targets and fixes how the
harness turns the two branches into the pre-registered statistics, which the registration left
open: which markets are shocked, and what the price gap is after a permanent shift.

Kernel freeze (#629, ADRs 0417 to 0419): both targets act through the existing edit path on
state and weights that the default schedule already reads. They add no kernel and switch nothing
on, so they are outside the freeze.

## Decisions

### D1. What does a demand-shift edit move?

Options:

- A. The household within-category CES weight `alpha_g` of one good in one country
  (`PiglWeights::within`), as a parameter edit `econ.alpha.<country>.<good>`: the good's weight
  is set or multiplied, and the other goods of its category are rescaled by one common factor so
  the category's weights still sum to 1. Category spending, income and government and investment
  shares are untouched, so the shift moves demand between goods and nothing else. Indices are
  numeric, as in `tariff.<i>.<e>.<group>`. A good alone in its category, or a result outside
  (0, 1), is refused. `mul` is accepted, as for every `econ.*` parameter (ADR 0382).
- B. The country's total final demand share Omega_cg, the others rescaled, with the PIGL
  weights inverted again at the edit's tick (ADR 0094): moves government and investment shares
  too, and runs the inversion inside a run.
- C. An exogenous buyer per market adding a fixed quantity to D: nobody pays for it, so the
  money ledger no longer closes, or a funding rule is a new mechanism.

Recommendation: A, because it is a pure taste shift on weights the run already reads, keeps the
ledger and the calibrated inversion intact, and fits the existing `econ.*` parameter rules.

Decision: A, taken under Antonio's standing approval of recommended options (2026-11-30, his
queue message), 2026-11-30.
Row: ADR 0422

### D2. What does an inventory-shock edit move, and how are the units accounted for?

Options:

- A. The merchant stock S of one traded market as a god-mode state edit
  `inventory.<province>.<good>`, `set` only (state edits reject `mul`, ADR 0382), a finite value
  at least 0; a local good's market is refused (its stock is always 0). Units added or removed are
  tallied per cell as an edit term of the goods invariant, beside melt and selection, so the
  invariant still closes.
- B. Move the stock target S* (coverage) instead: changes the rule, not the stock, so it is not
  the registered inventory shock.
- C. No edit: the harness writes the stock directly. The branch's cause would be missing from
  its edit list (ADR 0155), so it would not replay.

Recommendation: A, because it is the registered shock, replays from the edit list, and keeps the
goods invariant exact. The harness sets 1.1 S from the value it reads at the fork.

Decision: A, taken under Antonio's standing approval of recommended options, 2026-11-30.
Row: ADR 0423

### D3. Which markets are shocked for kappa1, and what is the price gap after a permanent shift?

The registration takes the half-life of "the price gap" after a permanent shift and the median
over US (province, good) markets. A permanent shift moves the price to a new level, so the
shocked-minus-baseline log price difference does not decay to 0.

Options:

- A. One branch per good g with demand (`econ.alpha.<US>.<g>` times 1.01 at January 2005, tick
  60), paired with one baseline under common random numbers. For each US market (province, g) of
  the shocked good, d_t = ln p_t(shocked) - ln p_t(baseline) for t from the fork to December 2010
  (72 months), and the gap is d_t - d_inf, d_inf the mean of d over the last 12 months. The
  half-life is `speeds::half_life` of that gap; kappa1's statistic is the median over all these
  markets of every branch. Markets whose |d_inf| is below 1e-6 (no response) are left out and
  counted.
- B. One branch shifting every good of every category at once: the rescaling makes each market's
  shift small and of mixed sign, so many gaps are near the noise.
- C. The excess-demand gap (D - Q) / Q instead of the price: it decays to 0, but it is not a
  price gap, so it is not the registered statistic.

Recommendation: A, because each shocked market gets a clean 1% shift and the gap measures the
distance to the price's new level, which is the Calvo reading of section 3.

Decision: A, taken under Antonio's standing approval of recommended options, 2026-11-30.
Row: ADR 0424

### D4. Which markets are shocked for kappa2?

Options:

- A. One branch: every US traded market's stock set to 1.1 S at tick 60, one baseline. The gap
  is (S_t - S*_t) / S*_t in the shocked branch less the baseline's, which decays to 0; the
  half-life is `speeds::half_life` of the median gap over US traded markets.
- B. One branch per traded good, as D3: the stock shock is not permanent, so one branch already
  gives every market a clean shock; seven branches cost seven times as much for nothing.

Recommendation: A.

Decision: A, taken under Antonio's standing approval of recommended options, 2026-11-30.
Row: ADR 0425

## Spec changes

- 14.2: the parameter row names `econ.alpha.<country>.<good>` (ADR 0422); the state row names
  `inventory.<province>.<good>` (ADR 0423).
- 15.3: E2's two shock designs (ADRs 0425, 0426).

## Migration

1. Code PR (#755): the two targets in `crates/ceteris-econ/src/edit.rs` with range and refusal
   tests, the goods-invariant edit term, and a replay test (a branch with each edit replays to
   the same hash).
2. Harness PR (#755): paired branches at tick 60 and the two statistics on the CI pack; the
   full-pack calibration loop is owner-side.

## As built

- ADR 0422: `econ.alpha.<country>.<good>` in `crates/ceteris-econ/src/edit.rs` (`set_alpha`). The
  weights become the inputs' calibrated `Countries::pigl` (`EconWorld::set_household_weights`),
  so a later parameter edit keeps them; a snapshot taken after the edit carries every country's
  within-category weights in a tagged section after the currencies one, so snapshots without the
  edit and their hashes do not move.
- ADR 0423: `inventory.<province>.<good>` (`set_inventory`, `EconWorld::set_stock`); the units
  go through the ledger's create and destroy tallies, which the goods identity reads.
- ADRs 0424, 0425: `crates/ceteris-calibrate/src/speed_shocks.rs`. On the P2 fixture (fork at
  tick 24, 48 months, an estimate on a toy, not the E2 statistic) the price half-life is 6.4
  months at kappa1 0.05 and 2.8 at 0.1; the inventory half-life is 21 months at kappa2 0.1 and
  439 at kappa2 0. The full-pack run is owner-side.
