# RFC 0371. One price clip for every good, for the border x10 restart

Status: accepted
Date: 2026-11-30
Design sections: 8.2; 17.1 (P03c, P151); trade SPEC price rule; amends ADR 0106
Release: 1.0 (P4 calibration, #216, #668; parameter change, lands after the kernel freeze)
Research: [Border x10: why output does not restart](../docs/research/x10-restart-2026-11-30.md); [Border x10 ledger panic, trace](../docs/research/x10-ledger-panic-2026-11-30.md)

## Summary

Under the border x10 shock with the default price rule, output collapses and a balance passes
i64 near step 56 to 60. The trace on the CI pack finds why output never restarts: ADR 0106 clips
storable commodities (goods 0, 1, 2, 5) at 0.3 log points per month (P151) and every other good
at 0.1 (P03c). A local good bought with storable imported inputs whose origins sit at Q = 0
cannot raise its price as fast as its unit input cost (good 5's index rises exp(0.3) per tick,
the local good's price exp(0.1)), so its value-added price falls without end; with no stock of
that local good, its traded users are cut to zero by the Leontief local chain; those are the
origins at Q = 0 whose prices keep rising. With one clip for every good (0.1 or 0.3) the same run
recovers to 0.97 to 0.99 of base output and runs 200 ticks without overflow. The production
side (Leontief chain, ADR 0020 and ADR 0093) amplifies but is not the cause, and the default
rule's unbounded gap at Q = 0 keeps origins at the clip but does not prevent recovery. Ledger
panics stay as they are (owner, 2026-10-31).

## Decisions

### D1. How is the border x10 restart trap removed?

Options:

- A. One clip for every good at 0.3 (P03c for prices set to P151's value; the wage clip stays
  0.1): the asymmetry goes; best recovery on the CI pack (0.994 of base at tick 190, 36 clipped
  ticks at most); ADR 0106's oil-crash case stays covered; non-storables may move 35% in a month
  where the gap is that large.
- B. One clip for every good at 0.1 (P151 set to 0.1): the asymmetry goes; recovery 0.984 of
  base, 80 clipped ticks at most and slower; reverses ADR 0106's commodity reason (oil fell
  about 30% in one month in 2008).
- C. A cost-push bound: a cell's clip is at least the step of its unit input cost: keeps both
  values, removes the race at its source; a kernel change to the price rule (freeze), needs a
  spike.
- D. Bounded gap of ADR 0340 on the default rule: does not reach the cause (with Q = 0 the
  bounded gap is still 2 kappa1, above the clip for most cells); keeps the asymmetry.

Recommendation: A, because it removes the cause with a parameter change, keeps ADR 0106's
commodity reason, and recovered best; C is the more general rule but needs a kernel change and
a spike, and can follow if A leaves misses.

Decision: A (Antonio, 2026-12-03).
Row: ADR 0543.

### D2. What gates the change before it lands?

Options:

- A. Repeat the counterfactual on the full 2000 pack at the #684 fit, rescore the RFC 0350 bands
  and the goldens under the chosen clip, and add a switch-on behaviour test (border x10 on the CI
  pack runs 120 ticks without overflow and ends within 5% of base output); land after the kernel
  freeze lifts.
- B. Land on the CI-pack evidence alone.

Recommendation: A, because the CI pack is a reduced world and a clip change moves every run
whose clip binds; the calibration rule needs a switch-on test.

Decision: A (Antonio, 2026-12-03). The kernel freeze lifted on 2026-12-03 (#945).
Row: ADR 0544.

## Spec changes

Section 17.1: P03c is the price clip of every good (0.3), the wage clip is P191 (0.1), P151 is
retired; trade SPEC price rule, one c_max_g for every good, and its parameter table; the econ
SPEC wage rule reads P191.

## Tests

- Switch-on: border x10 on the CI pack, default rule, 120 ticks, no ledger panic, world output at
  base prices within 5% of base at the end (fails at main: output 0 and panic in step 60).
- Goldens: moved only where a non-storable cell's gap passes 0.1; each move recorded.

## Landing plan

Prepared 2026-11-30 (#723) for D1 A and D2 A, the recommended options; it changes nothing until
Antonio's decision is recorded and the kernel freeze lifts. Measured on main 4b77628 with a
measurement-only patch (`price_clip` returns `c_max_storable` for every good; project files
`rfc0371/price-clip-A.patch`, not merged) and the CI pack calibrated as `scripts/pack-ci.sh` does.

The study's 0.3 / 0.3 counterfactual set `c_max`, which is also the wage clip (P03c, read by
`systems::labour`), so it ran with a wage clip of 0.3. A as written, price clip 0.3 for every
good and wage clip 0.1, was run here for the first time: border x10 on the CI pack runs 120 ticks
without a panic and ends at 0.9917 of base output at base prices (main: panic in step 60).

### Code

1. `TradeParams` (ceteris-trade `params.rs`): `c_max` becomes the price step clip of every good
   (P03c, 0.3); a new `c_max_wage` (0.1, code from `next-code P` in the landing PR) takes the wage
   clip; `c_max_storable` and P151 go; `price_clip` and its callers in `market.rs` read `c_max`;
   `systems::labour` reads `c_max_wage`.
2. Calibration static digest (`world.rs`, the `TradeParams` destructure): encode `c_max_wage`
   in the slot `c_max` holds now and leave the price clip out, as `c_max_storable` is left out now
   (it binds only off a steady state). The digest bytes stay identical, so calibrated packs,
   the CI pack fixture and the fit cache stay valid.
3. Snapshot encode and decode (`encode_trade`, `decode_trade`) and the parameter export
   (`export.rs`, the P03c and P151 rows): a format and public-name change under this RFC; old
   snapshots are refused, not read with the new meaning.
4. Spec: section 17.1 P03c split (price 0.3, wage new code), P151 retired; trade SPEC price rule
   (one c_max for every good), its parameter table, the econ SPEC P03 note; `rows.toml`,
   `render`, `check`.

### Goldens and tests that change

With the measurement patch, `cargo test --release --workspace` fails in these places; nothing
else fails. Each move is reviewed and written up in the landing PR and the CHANGELOG
(`### BEHAVIOUR:`).

| Test | What moves | Landing action |
|---|---|---|
| `ceteris-econ` `tests/golden.rs` `p2_fixture_matches_golden_hashes` | `tests/golden/p2-fixture` | rebless; record why |
| `ceteris-econ` `tests/p3_workbench.rs` `p3_workbench_fixture_matches_golden_hashes` | `tests/golden/p3-workbench.txt` | rebless; record why |
| `ceteris-trade` `market.rs` `price_rises_with_excess_demand_and_clips`, `clip_lets_expected_inflation_through`, `all_import_province_with_zero_q_stays_finite`, `floor_uses_the_mean_over_active_cells_only` | assert steps of exp(c_max) at 0.1 for non-storables | expected values follow the new c_max |
| `ceteris-trade` `market.rs` `storable_goods_clip_at_0_3` | asserts the asymmetry itself | becomes "every good clips at c_max" |
| `ceteris-econ` `tests/p5_price_anchor.rs` `e3_x10_ensemble_record` (RFC 0378; it replaced the two single-run E3 x10 pins) | ensemble counts of C1 and C2 | if a count leaves its band, record it; a band moves only by RFC (RFC 0378 D3) |
| `ceteris-econ` `world.rs` `fiscal_off_equals_status_quo_and_on_books_the_government_account` | "instrument 3 has no base" on the fiscal fixture | find why instrument 3's base goes to 0; fix the cause or re-state the fixture with a reason |
| `ceteris-econ` `tests/p2_properties.rs` `exact_fill_equals_converged_iteration`, `local_chain_terminates_on_cycles` | the services and construction cycle fixture overflowed the ledger | Traced 2026-11-30: not the clip. The fixture ran the cycle on `unbalanced_world`, where gross outputs are not rederived, so traded goods sit in permanent excess demand and price at the clip every tick (main: 1e13 by tick 119; A: ledger overflow at tick 76). Fixed in the trace PR (balanced `cycle_fixture`, stressed run kept for 60 ticks, coverage floor unchanged), green on main and under A. Nothing to do at landing |
| `ceteris-calibrate` `tests/x10_restart.rs` (new, ignored) | the switch-on test | remove the `ignore` |

Not moved: `p0-toy`, `p1-geo`, `p1-pack`, `p2-pack`, `pack-ci` (pack build hashes),
`p2-as-built-rule`, and every other unit and property test.

The cycle-fixture overflow is traced and is not caused by the clip (see the table). On the
balanced cycle fixture the top price peaks at 4 under A and passes 1e3 by tick 58 on main, so the
fixture is evidence for A. The ignored switch-on test `cycle_fixture_prices_stay_bounded`
(`p2_properties.rs`) is un-ignored in the landing PR, with `x10_restart.rs`. The fiscal fixture's
"instrument 3 has no base" is still untraced.

### Order

1. #703 refit finishes; the Mac brief (project files `rfc0371/mac-brief.md`) runs the full-pack
   rescore at main and under the patch with the #703 fit.
2. Trace the fiscal fixture's instrument 3 under the patch (the cycle fixture is done).
3. Freeze lifts and Antonio's D1 and D2 answers are recorded here: one landing PR with the spec
   rows, code items 1 to 4, the reblessed goldens, the E3 x10 ensemble counts re-recorded
   (RFC 0378) and the switch-on test un-ignored.

## As built

Landing PR, 2026-12-03, base main 68be6b4 (#723):

- Code item 3 departs from the plan: snapshots keep their bytes and are not refused. The wage
  clip (P191) is encoded in the slot `c_max` held and the price clip in `c_max_storable`'s, so a
  default world's snapshot is unchanged and the snapshot format stays at 3 (a bump would move
  every state hash, `p0-toy` included); an old snapshot reads its storable clip (0.3) as every
  good's price clip. The static digest encodes `c_max_wage` where `c_max` was and leaves the
  price clip out, as planned.
- Register (17.1): P03c stays a numerical parameter (dof 0, Markets); P191 is a free parameter
  (dof 1, Labour) in place of P151; the total stays 56.
- Switch-on: `x10_restart` on the CI pack ends at 0.9904 of base output after 120 ticks with no
  panic, and runs in `scripts/pack-ci.sh`.
- D2 rescore on the full 2000 pack (the #940 fit, each head recalibrated at its commit; main
  c192add1, this PR's 310ae68d): F1 to G3 identical on both heads, PASS 6 of 6. Border x10 does
  not carry over from the CI pack: it still panics, at tick 68 (a single payment above i64 minor
  units) against main's tick 56 (ledger overflow). The runaway moves between provinces and goods
  and grows about x1.36 a tick, a price at the 0.3 clip every tick, so on the full pack the clip
  asymmetry is not the whole cause; the restart there stays with #942.
- `check_tangents` (dual test) searches for a market cell at a smooth point: under 0.3 the first
  traded cell sits at a stockout kink (inventory 0) at tick 24, where the dual's one-sided
  derivative is right and the finite difference straddles the kink.
- Fiscal fixture, instrument 3: the corporate base is the country's profit pool, its
  enterprises' payouts plus its markets' signed cash flow. The island's market builds stock after
  the opening price step, so its pool is negative from tick 2 to tick 12 on main and turns
  positive at tick 13 (base 7.7e9 against 1e13 on the mainland); under 0.3 the step is larger
  and the pool is still negative at tick 14 while the island's firms are more profitable. The
  test passed on main by timing; it now checks that each country's personal income, VAT and
  corporate bases are positive at some tick of the run.
- Goldens: `p2-econ.txt` moves from tick 12, `p3-workbench.txt` at tick 24, the fixture export's
  `params.json` by the renamed parameter; the reference solution is unchanged.
- E3 x10 ensemble: C1 0 of 32 (band 3 to 24), C2 0 of 32; the C1 band is re-fixed at 0 to 5 by
  RFC 0420.

## Consequences

- Removes the cause of the #216 overflow without touching ledger panics.
- Residual under equal clips: 40 to 470 producers per tick at L = 0 with VA > 0 (eta-1 employment
  flips) and a few cells still clipping up slowly; tracked in the study's Open section.
