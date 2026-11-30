# RFC 0378. Score the border x10 criteria on a pre-registered ensemble

Status: accepted
Date: 2026-11-30
Design sections: 8.8, 9.2, 15.6; ADRs 0107, 0228, 0407, 0414; RFCs 0342, 0365, 0368, 0371
Release: 1.0 (P5a gate records; test code only, inside the kernel freeze)
Research: [x10 knife-edge](../docs/research/x10-knife-edge-2026-11-30.md); issues #748, #673, #694

## Summary

The x10 knife-edge study found that every single border x10 run on the fixture is a draw: over
18 neighbouring states, 7 pass the RFC 0342 go number (700 ticks), 5 the RFC 0368 pinned band
and 1 the ADR 0228 gate numbers, and one money unit moved at tick 0 changes the outcome class
(survive, frozen, runaway). The two E3 x10 tests in `p5_price_anchor.rs` and the ADR 0228 gate
test in `p5_bop.rs` score one run, so a pass or a miss there says nothing about the rule, and
RFC 0371's landing plan would re-pin one more draw. This RFC restates the three criteria over a
fixed ensemble and fixes the pass rule, the ensemble and the CI record before the ensemble is
run. No gate number, parameter, rule or golden changes.

## Criteria (unchanged numbers)

Every criterion is scored on `small_world`, frictionless, the E3 package, ntb 10 on every pair,
index and output relative to the settled base, output from tick 21.

| Id | Source | Ticks | Pass |
|---|---|---|---|
| C1 | RFC 0342 go number | 700 | index max < 1.10 and output min > 0.9 |
| C2 | ADR 0228 gate numbers (RFC 0365 D2), E3 alone | 1,500 | index max <= 1.07 and output min >= 0.9 |
| C3 | ADR 0228 gate (RFC 0366 D5, ADR 0407): C2 with every country its own currency, P184 = 1, P185 = 12 | 1,500 | as C2 |

A member that halts (an invariant violation or a ledger panic) fails every criterion it had not
yet completed.

## Decisions

### D1. Which ensemble?

Options:

- A. K = 32 money-unit kicks at tick 0, built in the test: member 0 is the unkicked run; member
  j (1 to K-1) moves k_j = (-1)^(j+1) ceil(j / 2) ledger units from the mint to the first pop
  after settling and before the wedges are set (+1, -1, +2, -2, ..., +16). K = 32 is the
  default of PREREGISTRATION.md section 2. The same formula extends to any K.
- B. The study's 18 BALANCE states: perturbs the real side too, but each needs a fixture export
  and a reference solve, so it cannot run inside `cargo test`.
- C. Seeds: the x10 fixture run draws no random numbers that the outcome depends on, so seeds do
  not sample the branch.

Recommendation: A, because it needs no fixture regeneration, runs in CI, and the study found the
same three outcome classes from kicks and from BALANCE states. Limit: kicks move only the money
and rounding channel; a fix scored on them is checked once on B before it is recorded as met.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option); Antonio may override.
Row: ADR 0426

### D2. When is a criterion met?

Options:

- A. Every member meets it. With K = 32, a rule whose members pass with probability below 0.91
  is accepted with probability under 5%. A criterion first met at K = 32 is confirmed at
  K = 256 (lab profile, every member) and on the 18 BALANCE states before it is recorded as met,
  as PREREGISTRATION.md section 2 does for statistics at a band edge.
- B. A pass fraction of at least 0.9.
- C. The median member.

Recommendation: A, because C1 to C3 are survival criteria and the outcomes are classes, not
noise around a value: a rule under which one run in ten freezes the world has not passed. B
would accept that; C would accept a rule that fails in 49% of runs.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0426

### D3. What does CI keep?

Options:

- A. A record test, `e3_x10_ensemble_record`, runs the K = 32 E3-alone ensemble for 1,500
  ticks once, prints every member, and asserts that the counts of members meeting C1 and C2 lie
  in bands fixed here before the ensemble is first run: the 99% central interval of the
  beta-binomial prediction from the study's counts with a Jeffreys prior (C1: 7 of 18, band 3
  to 24 of 32; C2: 1 of 18, band 0 to 12 of 32). A count outside its band fails the test, so a
  fix or a regression is seen and recorded, while a change that only reorders dust events does
  not. The claims of D2 for C1 and C2 and the C3 gate are ignored tests, run on demand, with the
  recorded miss as the reason. Cost: 32 runs of 1,500 ticks, in parallel threads in one test.
- B. No CI test; the ensemble runs only on demand. A regression in the x10 path would go
  unseen.
- C. Pin each member's outcome. Any code change anywhere reorders the dust events (study,
  finding 3), so this pins draws again.

Recommendation: A, because it keeps a pin that fails when the gap grows or closes, as RFC 0368
asked, without pinning a draw.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0426

## Consequences

- RFC 0342's go number was one draw: under D2 it is not met. Recorded as a negative result; the
  E3 package stays the P5a closure (ADR 0414), and the miss is recorded with the C2 miss.
- RFC 0368's pinned band [1.0705, 1.0720] and its reading of the 1.0712 as a drift between
  countries 0 and 1 go: most of the excess is the island's dead-market prices (study, finding 4).
  `docs/calibration-tolerances.md` records the ensemble counts instead.
- RFC 0371's landing re-records the ensemble counts (and moves a band only by RFC) instead of
  re-pinning the two E3 tests.
- Any later x10 fix (ADR 0341 restart, the continuous gap, a live-market index, a rate rule) is
  scored on this ensemble under D2.

## Spec changes

- money SPEC P5a rule: the gate is scored on the ensemble of this RFC.
- `docs/calibration-tolerances.md`: the x10 row states the ensemble counts, the test and the
  corrected reason.

## Tests

- `crates/ceteris-econ/tests/common/x10_ensemble.rs`: the ensemble of D1 and the criteria.
- `p5_price_anchor.rs`: `e3_x10_ensemble_record` (CI, D3); `e3_x10_go_number_holds_on_the_ensemble`
  and `e3_x10_gate_numbers_hold_on_the_ensemble` (ignored, D2). They replace
  `e3_x10_border_shock_survives_700_ticks` and `e3_x10_border_shock_1500_ticks_pins_the_index_gap`.
- `p5_bop.rs`: `bop_x10_border_shock_holds_1500_ticks` scores C3 on the ensemble (ignored, D2).
- `CETERIS_X10_K` sets K for the ignored tests (K = 256 for the D2 confirmation).

## Result

First run, 2026-11-30, main 8f28341, test profile, after this RFC's pass rule and bands were
committed (3c78cbc).

| Criterion | Members meeting it | Band (D3) | D2 verdict |
|---|---|---|---|
| C1, RFC 0342 go number | 10 of 32 | 3 to 24 | not met |
| C2, gate numbers, E3 alone | 0 of 32 | 0 to 12 | not met |
| C3, gate under the ADR 0228 closure | 0 of 32 | none (ignored test) | not met |

- E3 alone: 10 members survive (index max 1.069 to 1.086 over 1,500 ticks, output 0.989), 15
  freeze (index 16.4 to 25, output 0), 7 run away (index 190 to 9e5). The unkicked member
  reproduces the old pin (1.0712, 0.9892); no survivor stays at or below 1.07 for 1,500 ticks
  (lowest 1.0686, a member that stopped at tick 1,292). Four members (two survivors) stop on
  the price-bounds invariant between ticks 1,221 and 1,292 when a province's wage reaches 0,
  the outcome the study saw only under its rejected variant B.
- Under the closure (own-past expectation, P184 = 1, P185 = 12) every member runs 1,500 ticks
  without a halt and every member fails on output: minimum 0.40 to 0.89, index max 1.052 to
  2.18. The single-run record (1.0522, 0.8867) is member 0.
- Both record counts lie inside their bands. RFC 0342's go and the gate stay recorded misses;
  `docs/calibration-tolerances.md` carries the counts.
