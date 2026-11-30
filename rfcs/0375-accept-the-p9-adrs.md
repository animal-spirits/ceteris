# RFC 0375. Accept the P9 calibration and validation ADRs

Status: accepted
Date: 2026-11-30
Design sections: 2.1, 6.2, 8.2, 8.3, 12.3, 15.1 to 15.7, 17, 19.4
Release: 1.0, P9
Research: none new; `specs/p9/PLAN.md` Branch 0 and open points O1 to O3; issue #743

## Summary

P9 builds on six ADRs that still read proposed: 0052, 0053, 0065, 0096, 0107 and 0111
(`specs/p9/PLAN.md`, open point O1). The plan builds nothing in Branches A to H before they are
accepted. One decision per ADR, so the owner can accept some and hold others. The plan's other
two open points are decided with the ADRs they belong to: O2 (what 1.0 builds of 0065) in D3, O3
(the rational-expectations storage switch of 0111) in D6.

Later decisions already shape how three of them read, and acceptance takes them as they stand:
ADR 0207 moved the `Real` retrofit (0096) to P9 and replaced the Python tools of 0052 and 0053 with
Rust crates (ADR 0113); ADR 0241 amended 0052's rolling origins; RFC 0238, whose scope the owner
chose on 2026-10-29, keeps only 0065's calibration targets in 1.0. The pre-registration of
`specs/inference/PREREGISTRATION.md` (#223) already applies 0107.

Dependencies this RFC does not accept: ADR 0027 (short- and long-run trade elasticities, P3
Branch E, #200) and ADR 0091 (competitive storage), both amended by 0111 but proposed in their own
right; ADR 0238 itself; ADRs 0055 to 0087, whose modules 0052's non-economic targets test. They stay
as they are. No register code is new: P111, P112 and S21 (0065) are already reserved in Section 27
and stay unbuilt in 1.0, and 0107's parameter ranges are the existing range column of Section 17.

## Decisions

### D1. Accept ADR 0052 (forecast scorecard: real-time vintages, hard benchmarks and proper tests) for the 1.0 path?

Options:

- A. Accept as amended by ADR 0241 and with Rust paths (ADRs 0113, 0207): Branch C builds the
  scorer (#246, #739); vintages, benchmarks, CRPS, log score, coverage, PIT, Diebold-Mariano and
  Giacomini-White. Targets that test modules outside 1.0 (ADRs 0055 to 0087) are scored when
  their modules land. The yearly January deposit of sealed forecasts with a DOI is a public
  release under an account, so it is the owner's step each year and nothing in P9 performs it.
- B. Keep proposed; Branch C waits.

Recommendation: A, because the P9 gate (spec/21 item 10) is the published scorecard, and the
held-out register and guard it reads (RFC 0314) are already merged.

Decision: A, recommended, taken under Antonio's standing no-wait rule (2026-11-28) and his
go-ahead of 2026-11-30 ("I accept all recommended, the most correct long-term options");
Antonio may override.
Row: none new; ADR 0052 keeps its row and reads accepted (RFC 0375) in the index.

### D2. Accept ADR 0053 (robust inference and model selection) for the 1.0 path?

Options:

- A. Accept with Rust in place of Python (ADR 0207): `ceteris-calibrate` gains simulation-based
  calibration, learned summary statistics, misspecification-robust inference, Bayesian stacking,
  surrogates, the causal-validation runner and regime scans (Branch B; #224 has the toolkit).
- B. Keep proposed; Branch B waits.

Recommendation: A, because a posterior without coverage checks cannot be trusted under the
misspecification the model is known to have, and the toolkit is already in review.

Decision: A, recommended, under the same rule, 2026-11-30.
Row: none new; ADR 0053 keeps its row and reads accepted (RFC 0375) in the index.

### D3. Accept ADR 0065 (true and reported statistics), and what does 1.0 build of it (plan O2)?

Options:

- A. Accept the calibration part only, as RFC 0238 scoped it: P9 calibrates to targets adjusted
  for manipulation where independent measures exist, down-weights unverifiable components, and
  scores the scorecard against the same targets. The published-statistics layer, S21, P111 and
  P112 stay 2.0+ with RFC 0238's revision model. Branch H leaves the 1.0 plan.
- B. Accept with the plan's default for O2: Branch H builds published series with lags, revisions
  and noise scaled by statistical capacity behind S21 in 1.0; manipulation waits for P6.
- C. Keep proposed.

Recommendation: A, because the owner already chose this scope on 2026-10-29 (RFC 0238), and B
would build in 1.0 a layer that no 1.0 decision maker reads, against the lean 1.0 of ADR 0207.

Decision: A, recommended, under the same rule, 2026-11-30.
Row: none new; ADR 0065 keeps its row and reads accepted in part (RFC 0375) in the index.

### D4. Accept ADR 0096 (forward-mode derivatives in the Rust core) for the 1.0 path?

Options:

- A. Accept as amended by ADR 0113: Branch A makes the smooth kernels generic over `Real` with
  `Dual<N>` (#227); the f64 instantiation must reproduce the golden hashes bit for bit, and
  gradients are checked against central finite differences under common random numbers.
- B. Keep proposed; calibration uses simulation-based methods only.

Recommendation: A, because the bit-for-bit test keeps release builds unchanged, and about ten
smooth parameters is where forward mode is cheapest.

Decision: A, recommended, under the same rule, 2026-11-30.
Row: none new; ADR 0096 keeps its row and reads accepted (RFC 0375) in the index.

### D5. Accept ADR 0107 (holdout protocol, Monte Carlo error and parameter lanes) for the 1.0 path?

Options:

- A. Accept as written, with the Rust paths of its own note: selection on 2011-2018, the sealed
  2019-2024 score once per gate, Monte Carlo error on every reported statistic, Sobol parameter
  lanes.
- B. Keep proposed.

Recommendation: A, because the pre-registration (#223) and the held-out guard (RFC 0314) are
already built on it.

Decision: A, recommended, under the same rule, 2026-11-30.
Row: none new; ADR 0107 keeps its row and reads accepted (RFC 0375) in the index.

### D6. Accept ADR 0111 (amendments from the assumption audit), and when is its storage switch built (plan O3)?

Options:

- A. Accept as written, with O3's rule for the rational-expectations storage switch: Branch A
  costs the `Dual` retrofit first; the switch is built in P9 unless that cost pushes the 1.0
  range past RFC 0313's upper bound, in which case it is re-deferred to 1.x with the figure in
  the inference SPEC. The 0027 and 0091 amendments take effect when those ADRs are accepted;
  the 0033 time shift joins 0033's offline fit.
- B. Accept with the switch deferred to 1.x now.
- C. Keep proposed.

Recommendation: A, because adaptive storage expectations are a known distortion of commodity
price moments that P9 scores, and the switch is a pack table plus one lookup per market;
deciding its timing on a measured cost is better than deferring it blind.

Decision: A, recommended, under the same rule, 2026-11-30.
Row: none new; ADR 0111 keeps its row and reads accepted (RFC 0375) in the index.

## Spec changes

Made in this PR:

- `rfcs/README.md`: this RFC's row; ADRs 0052, 0053, 0096, 0107 and 0111 read
  `accepted (RFC 0375)`, ADR 0065 `accepted in part (RFC 0375)`. ADR files are not rewritten.
- `specs/p9/PLAN.md`: O1, O2 and O3 closed with these decisions; Branch H moves to 2.0+ per D3.
