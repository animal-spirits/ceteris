# Loosened calibration tolerances (#600, RFC 0355)

Record required by the calibration rule: each gap carries a reason, a pinning test and an owner.
Owner of all rows: Antonio (decides whether a bound is kept or the cause is fixed). Dropped on Antonio's card 2026-11-27: the "nu independence 1e-10" item of #671, which matches no edit in the #600 diff. Source: the
diff of #600 (f14e7a3) and `crates/ceteris-calibrate/tests/steady_state.rs`.

| Bound | Was | Now | Reason in the commit history | Pinning test | Status |
|---|---|---|---|---|---|
| Fixture column factor, `abs(f - 1)` | 1e-9 | 1e-7 | The fixture balance was re-derived and rounded to 14 digits (exact ties flip frictionless rationed-wage branches); the settled factor sits at that rounding. | `r_g_removed_and_residual_reported` | Reason inferred from the same PR, not stated at the edit. Tighten once the balance is carried at full precision, or keep. |
| Per-good balance residual `abs(r_g - 1)` | 1e-12 | 1e-13 (re-enabled 2026-11-27, Antonio's card) | #600 had put the check under `if false` without a reason. Largest fixture residual is 1.0e-14 (good 1); the bound is ten times that. | `r_g_removed_and_residual_reported` | Closed. |
| Data-state pass budget (`Limits::max_passes`) | plain passes, 17 on the fixture | 14 | Anderson mixing needs 11 passes; the adaptive inner tolerance (RFC 0361) adds three full-tolerance passes. The budget is the observed count plus no slack. | `the_data_states_passes_settle_within_a_small_budget` | Kept: it fails if the mixing is lost. |
| Joint theta_2 recovery on made targets | exact | 1e-3 | theta_2 is refitted to `THETA_SETTLE` 1e-4 inside the scale loop (RFC 0355 D5), so the recovered value carries that settle. | the joint theta tests in `crates/ceteris-calibrate/tests/` (`on.theta2` against `truth`) | Kept at 1e-3, an order above the settle. |
| Epsilon fit, a root search's residual at a bracket end (`solve_scale` at scale 0, `theta_root` at either end of `THETA_BAND`, `held_root` and `reduced_root` at `SCALE_MAX`) | exact (`solve_scale`: absolute 1e-9) | within `MET_REL` 1e-6 of the target counts as met at that end (#917, 2026-12-01) | The flagship run-20261201T151213Z (163c3c9) stopped after 5.9 h at epsilon 0.3597 on class 3 short at scale 0 by 3.0e-9 of a 0.2583 target (1.2e-8 of it), the class already clamped at nu 0. Six significant digits are far below the data's own precision (mirror trade statistics disagree at the percent level) and above the noise of the chain that computes the model's share. A wider miss is still the hard error of RFC 0360 D5. Decided under Antonio's standing instruction of 2026-11-30. | `a_miss_at_the_solvers_noise_is_met_at_the_end` | Kept. |

P5a x10 gate (RFC 0368, ADR 0414; scored on an ensemble since RFC 0378): over the pre-registered 32-member ensemble (money-unit kicks at tick 0), the E3 package meets the RFC 0342 go number (700 ticks) in 10 of 32 members and the gate numbers (index at most 1.07 and output at least 0.9 over 1,500 ticks) in 0 of 32, against every member required (main 8f28341, 2026-11-30). Members fall in three classes: survive (10, index 1.069 to 1.086, output 0.989), a frozen dead world (15, index 16.4 to 25, output 0) and a runaway (7, index 190 to 9e5); 4 members (2 survivors, 2 others) stop on the price-bounds invariant between ticks 1,221 and 1,292 when a province's wage reaches 0. Under the ADR 0228 closure (own-past expectation) all 32 members run 1,500 ticks and none meets the gate: index 1.052 to 2.18, output minimum 0.40 to 0.89. Reason: the island idles under x10 (ADR 0341), its dead markets' prices walk on rounding residue and reach the mainland through the world index and the anchor; most of the unkicked run's 1.0712 is the island's prices, not a drift between countries 0 and 1 (`docs/research/x10-knife-edge-2026-11-30.md`). The ADR 0228 closure failed the gate in six single-run variants (`docs/research/p5-bop-gate-2026-11-28.md`, issue #694). Under one price clip of 0.3 (RFC 0371, 2026-12-03, base 68be6b4) the counts are C1 0 of 32 and C2 0 of 32: all 32 members run 1,500 ticks without a halt and freeze (index 15.1 to 16.5, output 0); with 0.1 for every good C1 is 10 of 32, as before, so the faster non-storable step moves it; the cause is not traced. With labour capped by the same-tick local chain (RFC 0423, 2026-12-04, base a1e7bee) both counts are 32 of 32: no member halts, index 1.0456 to 1.0495 and output 0.9889 to 0.9891 at tick 1,500. Pinned by `e3_x10_ensemble_record` (C1 and C2 counts each in 27 to 32, re-fixed by RFC 0423 by RFC 0378's rule; before, C1 0 to 5 from RFC 0420 and C2 at most 12, fixed before the first run). Owner: Antonio. Revisit when ADR 0341's restart lands, and in P5b when the demand system clears rates (9.9).

Sinkhorn sweep cap (#684): `MAX_SWEEPS` 100,000 to 1,000,000. An iteration cap, not a tolerance: `SINKHORN_TOL` (1e-13), `PLATEAU_TOL` and the strict residual rule are unchanged. Reason: d_0 at the smallest linked distance (RFC 0355, ADR 0412) makes the spending solve at (eps 1.4423, theta_2 20.9) need about 214,000 joint sweeps (1,992 s on the Mac) where the weighted-mean d_0 needed 385; the refit's theta_2 band top (`THETA_BAND`) is evaluated there. Joint Anderson is already in use; the per-good variant gave a false "flat: no balanced scaling" verdict at that point (100,000 sweeps, residual 9.2e-4) and is not adopted. Pinning test: none possible without the owner-built pack; the Mac refit log is the record. Owner: Antonio.

Fixture fuels H2 gate (#671, Antonio 2026-11-27: record the reason, pin, run on the Mac): class 4
(fuels alone) has six crossings on the fixture, under `MIN_CLASS_ROWS` (8), so its tariff regression is
not identified and is skipped; classes 1 and 3 sit at eight. Pinned by
`kernel_controlled_tariff_regression_recovers_theta_per_class`, which asserts the skipped set is
exactly class 4 with six rows. Owner: Antonio. The real-pack `p2_gate` for the five-class fit
(`five_class_fit_on_the_pack`, `ceteris-cli`) was run on 2026-11-28 on the 2000 pack calibrated
from the d5e2 fit: it passes (reference residual 2.7e-13), and `h2_theta_by_class` passes all five
classes (largest relative deviation 1.8e-8 against 0.01). In the same run
`v1_full_pack_from_the_data_state_stays_open` fails: the test is not loosened or skipped.

| Failing gate | Cause | Owner | Status |
|---|---|---|---|
| `v1_full_pack_from_the_data_state_stays_open` on the d5e2 pack | The known frictionless data-state divergence (#160). With the d5e2 distance cost and its border friction it panics at tick 39 on an account balance (`ledger overflow`, `ProvinceLedger::transfer`, during production). The test accepts only a single payment too large for the ledger (`does not fit the ledger`). Same pack calibrated with `--no-epsilon-fit` (theta_2 9.0531 too): that message, test passes. It fails identically on main at fab297c2, so #690 does not introduce it; the distance-cost calibration (#667) changes which guard is hit first. | #160, Antonio | Open |

Held-out per-class H2 at the d5e2 fit (#700, RFC 0369 proposed): classes 0, 1, 2 and 4 sit outside
2 s.e. of the data's class distance coefficients (z +6.1, -2.4, -9.3, +9.1), class 3 within (+1.5).
Reason: the data's class coefficients differ by up to 9 s.e., so the one epsilon of ADR 0272, set
by the pooled target, is a compromise (classes 0 to 2); class 4's ICIO share caps s_4 epsilon at
0.1667 at nu 0, fixing its coefficient at -0.707 for any epsilon. Classes 3 and 4 are exempt under
P179 (s_c below 1). Study `docs/research/h2-held-out-classes-2026-11-29.md`. Pinned by
`d5e2_held_out_class_gaps_are_the_recorded_ones`. At the per-class fit 5dcc661 (ADR 0415, #703)
classes 0 to 3 are within (z 0.0, 0.0, -0.4, +1.6) and class 4 is outside (+8.9) at its share root,
exempt; pinned by `per_class_fit_held_out_record_is_the_recorded_one`. Owner: Antonio. Not an RFC
0350 band.

Pass cap (#705): `MAX_PASSES` 300 to 3,000. An iteration cap, not a tolerance: `PASS_TOL` (1e-13) is unchanged. Reason: with d_0 at the smallest linked distance the real-pack passes contract slowly and settle late, d5e2 at pass 300 (no margin) and the #684 refit at pass 337 (change 7.1e-14); at the old cap the refit stopped at 5.4e-10 (rc 1). Pinning test: none possible without the owner-built pack; the Mac log `~/ceteris-logs/705/` is the record. Owner: Antonio.
