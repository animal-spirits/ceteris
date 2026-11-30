# Structure options if the #703 rescore misses, 30 November 2026

Status: contingency memo, written before the #703 per-class s_c refit and its RFC 0350 rescore
report (expected 2026-11-30 about 14:30 CT). No code, test, band or shock file changes here; the
kernel freeze holds. It fixes in advance how each remaining miss is read and which structure
option is recommended, so the post-rescore cards are a lookup, not a fresh analysis.
Numbers marked "estimate" were not run.

Sources: `reports/trade-structure-decision-2026-11-26.md`, `reports/flagship-plan-2026-11-17.md`
section 5, `reports/e3-benchmark-2026-11-16.md`, `docs/research/rfc0350-bands-fitted.md`,
`docs/research/brexit-band-misses-2026-11-30.md`, `docs/research/x10-restart-2026-11-30.md`,
RFCs 0365, 0368, 0369, 0370 (Brexit), 0371, the US-China RFC in PR #716 (open), issues #561,
#703, #709, #713, #723.

## 1. What #703 can move

#703 refits s_c per class against each class's H2 coefficient, on the default price rule. Prior
fits bound what it can do:

| Miss | d5e2 | #684 (d_0 refit) | Expected after #703 | Why |
|---|---|---|---|---|
| H2 held-out per class (4 of 5 outside 2 s.e.) | miss | miss | the target; may pass | the refit fits exactly this moment |
| Hard / soft Brexit welfare | -0.758 / -0.283% | -0.7577 / -0.2833% | moves < 0.02 pts (prediction recorded 11-30) | welfare = IO-ACR to 0.002 pts; openness passes |
| US-China USA welfare | +0.0044% | +0.0044% | unchanged in sign | two distance refits left it bit-for-bit |
| E3 base stationarity (#561) | max \|dln p\| 4.9999 | not rerun | unchanged | the fit runs under the default rule; E3 is off |
| Border x10, default rule | panic step ~56 | panic | panic | cause is the clip asymmetry (RFC 0371), not a parameter |

So the rescore is expected to settle at most the H2 per-class miss. Brexit now also carries the
integration term (#713, RFC 0370 D1 A), first scored at this rescore. Each section below gives,
for one miss: the reading rule (fixed now), the options, the recommendation, cost, and the
switch-on test that must fail without the change and pass with it.

## 2. US-China welfare sign (#709)

Reading rule: already fixed by the US-China RFC (PR #716, D1 A). At the rescore, read the
"USA terms" line of `us_china_2018_is_reported`: third-country terms of trade
T = (d ln I_US - d ln I_row) x imports. If T >= measured welfare + 0.015% within a factor of 2,
the miss is a horizon mismatch (long-run GE steady state scored against a short-run figure).
Otherwise it is an accounting defect (tariff rebate or a payment leg in pop income): bug issue,
root-cause fix, rescore. A defect is not a structure question and is out of this memo.

Options on a horizon-mismatch reading:

- **A. Tier-2 ADR under ADR 0257, owner mechanism #200 (short-run price response), plus the
  all-partner shock (recommended).** Transcribe Fajgelbaum et al. Table I (all 2018 US tariffs, all
  partners, and retaliation) into a new shock file before any run, score once against the
  unchanged band. The China-only case on the 2000 pack is likely unreachable (estimate -0.015%
  at zero T, above the band's -0.02% end), so like-for-like needs the all-partner object; what
  remains after that is pinned to #200. Cost: about 1 day of transcription and review, 1 pack
  rescore (Mac, about 15 min); no kernel.
- B. Score at a short horizon (for example 12 ticks after the shock). Changes the band object
  after the result is known; a pass carries no evidence. Not recommended without an RFC that
  argues it from the source, not from the result.
- C. Build a short-run sticky import-price block now (#200). The correct long-term mechanism,
  but a new kernel under the freeze and a new calibration target (the short-run elasticity band
  [0.5, 1.5] is still unscored). After the flagship, not before.

Switch-on test (A): `us_china_all_partner_shock_is_transcribed` (no pack) checks the shock file
against the Table I line counts and tariff means, failing until the file exists; the band verdict
is asserted in `us_china_2018_is_reported` (pack, nightly) so any later fit that moves the case
across the band edge fails and forces the record update. Existing pin
`us_china_2018_record_is_the_wrong_sign_miss` is replaced by the new record.

Dependency: PR #716 is open and conflicts with main, and its RFC number 0370 is taken by the
Brexit RFC. It needs main merged in and a new RFC number from `ceteris-rows -- next` before the
rescore reads its line.

## 3. Brexit residual (#560)

Reading rule: with the integration term in both shock files, the case is like for like. If either
case is in band, done. If both miss by about the exposure gap (model transmits about 0.5 of the
like-for-like source, estimate from the 11-30 study), the residual is exposure: services untraded
until P8 (68.5% of GBR final demand) and the 2000 base year. If a case moves by more than 0.02
pts at #703, the prediction failed: write it down and re-read the H2 result before any card.

Options:

- **A. P8 owns the residual (RFC 0370 D2 A, recommended).** Tier-2 record with written reason,
  owner Antonio, revisited at the P8 gate; plus the report-only 2000 against 2014 exposure
  comparison (BACI, WDI, ONS) so the base-year share is a number, not an argument. Cost: about
  half a day for the comparison; no kernel.
- B. Pull a minimal traded-services class forward from P8 (one services class, ICIO 2000 shares,
  border nu and NTB only, no distance). Closes the largest share of the gap at the source, but is a
  new kernel path under the freeze, a new calibration target and a full refit (estimate 1 to 2
  weeks plus Mac hours), and it front-runs P8's design. Only if A's comparison shows services
  carry less than half the gap would B be the wrong fix anyway.
- C. Domestic-leg distance cost (option 3, #212). Ruled out by evidence: #684 moved welfare by
  under 0.001 pts; distance cannot close a first-order exposure gap.
- D. Rebase the band to the like-for-like source. Post hoc; rejected in RFC 0370 D1.

Switch-on test (A): `brexit_bands_are_not_like_for_like` and the band verdicts in
`eu_loses_from_soft_brexit` and `benchmark_cases_are_reported` and the integration-term pin
`brexit_shocks_carry_the_integration_term` (#713) already cover it; no new test. For B, if ever chosen: with the
services switch on, GBR services import share within [1/1.5, 1.5] of ICIO 2000 and hard Brexit
welfare at least 1.3x the switch-off value; switch off is bit-identical to the current goldens.

## 4. E3 base not stationary (#561)

This one blocks more than its own band. RFC 0368 D1 B (ADR 0414) made the E3 package the P5a
closure and the rescore was to run on it, but `base_scorable` refuses every E3 band while the base
drifts. So no E3 score exists, and RFC 0368's plan cannot complete until this is fixed.

Observation (from the 11-16 and 11-24 logs, not a new run): the E3 base max |dln p| over the last
50 ticks is 4.998 to 4.9999, which is 50 x 0.1, the non-storable clip c_max (P03c). The anchored
rule (`reprice_anchored`) uses the same per-good clip as the default rule. So at least one
non-storable cell moves at the clip in one direction on every one of the last 50 ticks: a runaway
at the bound, not slow convergence. That is the signature of the RFC 0371 trap (a local good
priced at 0.1 against storable inputs at 0.3), which the x10 study found under the default rule.
Hypothesis, not established.

Options:

- **A. Diagnose with the clip counterfactual first, then decide by a rule fixed now
  (recommended).** One CI-pack run each (cloud, about 10 min after pack calibrate; harness
  `x10-panic/x10_chain.rs` in the project files, copied into `crates/ceteris-calibrate/tests/`, with `X10_CMAX`, `X10_CMAXS`, no shock): E3 base under the current clips and
  under one clip 0.3/0.3, reading the clip-bound counter per cell and the last-50-tick drift.
  Then:
  - E3 base settles under one clip: RFC 0371 D1 A fixes both x10 and E3; land it after the
    freeze per its landing plan, rescore once on the E3 package as RFC 0368 says.
  - E3 base still drifts under one clip: the drift comes from the anchor's fixed point differing
    from the calibrated data state (the 11-16 report's reading: pack tables are solved under the
    default rule). Go to B.
  Cost: about 1 hour of cloud time and a short study; diagnosis only, inside the freeze.
- B. Calibrate under the price rule that runs. Solve the pack data state with the E3 anchor's
  price equation, so the anchored run starts at its own fixed point. The correct structure if the
  drift is a calibration-rule mismatch; a calibrate change (not a tick kernel), a new acceptance
  check, and a refit on the Mac (estimate 2 to 3 days plus a fit run).
- C. Supersede ADR 0414: drop E3 as the P5a closure and use the default rule plus the one clip
  (RFC 0371) for x10. Simplest if the default rule with one clip passes the x10 gate on the full
  pack (CI pack: 0.994 of base output at tick 190; the 1,500-tick index gate is unmeasured).
  Leaves the external deficit unpriced, which RFC 0341 and Antonio's note named as the root of
  family 1; acceptable only as a measured result, never as the default plan.
- D. Tune E3 anchor parameters until the base settles. Open-ended tuning; forbidden by the
  calibration rule.

Switch-on test: `e3_base_is_stationary_on_the_ci_pack` (E3 on, CI pack, 600 ticks, max |dln p|
over the last 50 ticks <= `STATIONARY_TOL` 1e-6). Fails today (4.9999 on the full pack); the
fix that passes it also flips the E3 row of `base_scorability_is_reported_per_price_rule`, which
must then be updated as a reviewed event. For C, the gate test is RFC 0371's ignored
`x10_restart.rs`, extended to 1,500 ticks with the index bound.

### 4.1 Result of A and decision (2026-11-30, after the memo merged)

Run on the committed CI pack (calibrated `--no-epsilon-fit` at main 19b81ee), no shock, logs and
harnesses in the project files `e3-clip/`:

| Run | max \|dln p\| last 50 (all active) | live cells only | active cells near zero volume |
|---|---|---|---|
| default rule | 1.9e-10 | 1.4e-10 | 0 |
| E3, clips 0.1 / 0.3 | 0.0999 | 0.0173 | 606 |
| E3, one clip 0.3 | 5.0000 | 0.0022 | 570 |

- The clip hypothesis is rejected: no cell is clipped on every tick of a window, and one clip
  leaves the base drifting. The 5.0 is a dead cell (D = Q = 0) falling unclipped.
- E3 starts at its own fixed point: at tick 1 E3 and the default rule have the same max
  |dln p| (1.4e-11) and max |l| (2.8e-10), since every E3 gap term is zero at D = Q, stock at
  target, I = I0, M = M0. The default rule stays at 1e-11 for 80 ticks. Under E3 the deviation
  grows about 4.0x per tick (1.0e-10 at tick 5, 6.6e-9 at tick 8, 5.4e-4 at tick 16) until
  |l| saturates at 2 by tick 24.

So option B is moot: the calibrated state already is the E3 fixed point, and calibrating under E3
would return the same state. The fixed point is linearly unstable under the E3 rule, with a
spectral radius near 4 on the CI pack, against the trade SPEC's single-good linearization
(kappa_b block, radius at most 0.63 to 0.95). That linearization ignores the coupling it names
(kappa_m, origin terms, the Leontief input chain), and the coupling is where the unstable mode
must sit.

Decision: the E3 rule change, designed from a measured full-system linearization
(`reports/e3-stability-design-2026-11-30.md`). Taken under the standing no-wait rule as the
most correct long-term option; Antonio may override. A rule change deviates from ADR 0338, so it
lands only through an RFC, after the freeze, with the switch-on test above.

## 5. H2 per class (#703's own target)

Reading rule: per RFC 0369 D4, with pair-clustered s.e. If at least 4 of 5 held-out classes fall
within 2 s.e., done. Otherwise, per the flagship plan's table: fit settled and G1 misses means the
epsilon form does not carry the gradient, and the structure candidate is the domestic-leg distance
cost (option 3 of the d_0/nu report): dark distance on every leg, nu as the pure border effect, a
new domestic-flow moment (US CFS or ICIO domestic shares). It does not touch sections 2 to 4.
Cost: kernel, data and target, refit (estimate 2 to 3 weeks). Recommended only after the flagship
passes the gated bands, since per-class H2 is not a gated band. Any class s_c at SCALE_MAX 4 or 0
reads as "share at a bracket end": structure, not a second fit.

Switch-on test (if built): with domestic distance on, the PPML domestic-flow coefficient on the
CI pack is within its band and per-class H2 held-out improves on at least 3 of 5 classes; off is
bit-identical to the goldens.

## 6. Order after the rescore

1. Record the full table (no second fit, no band moves).
2. Section 4 A diagnosis runs first: it needs no pack refit, takes about an hour, and decides
   whether RFC 0371 also unblocks RFC 0368.
3. Cards, each with the recommended option above: US-China (after PR #716 is renumbered and
   merged), Brexit D2, E3 (from the 4 A result), H2 only if it misses.
4. Landing of RFC 0371 (and B of section 4 if chosen) waits for the freeze to lift, per #723.
