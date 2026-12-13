# RFC 0490. The small pack's own border fit and rest of world's consolidated home share

Status: accepted
Date: 2026-12-13
Design sections: 21.1; RFC 0353 D1 and D3 (ADRs 0371, 0372); ADR 0092; `scripts/pack_validation.sh`
Release: 1.0, pre-P3 (#588, #1383)
Research: #1383 (diagnosis in the issue thread)

## Summary

The D3 campaign of RFC 0353 (#588) found the small pack's G2 openness below the 0.667 floor in five
of six settings while the full pack passes (#1383). The diagnosis found two departures from RFC 0353
D1, which keeps the friction groups "because the per-class openness and nu structure are what the
benchmark tests" and aggregates the other countries "to rest of world on the ICIO grid".

1. The campaign calibrates the small pack in the off, e1, e3 and st settings with
   `--epsilon-from` the full pack's fit. That path applies the file's epsilon, ln d_0 and border
   friction nu and never fits nu, so the small pack runs the full pack's nu. nu is fitted per pack
   to that pack's own ICIO shares (ADR 0092). With its own fit (the eps0 setting, and CI's
   `scripts/pack-ci.sh`) the small pack meets three of its five group targets exactly.
2. The subset rule for `econ_home_shares` sets rest of world's `home_share` to the mean of its
   members' own home shares. That counts trade among rest of world's members as foreign, while in
   the model rest of world is one country and that trade is home. Rest of world's target is then
   0.378 and 0.277 in groups [2] and [1], against a model share of 0.042 and 0.023, and the border
   fit clamps at nu 0. A mean of shares is not an aggregation on the ICIO grid.

Neither change moves a band, a setting or a criterion of D3. Both make the small pack the pack D1
describes. The small-pack half of the campaign is rerun after they land. The full-pack half is
unchanged.

## Decisions

### D1. Which border friction does the small pack run in the campaign's settings that read the flagship fit?

Options:

- A. The full pack's nu, as now. Openness on the small pack then tests another pack's friction, and
  stays report-only whatever the model does.
- B. The flagship's epsilon, ln d_0 and scale, with nu fitted on the small pack to its own ICIO
  targets (`calibrate --epsilon-from FILE --refit-border`). The small pack runs the setting's
  distance cost and its own friction, as the full pack runs its own.
- C. The small pack's own joint epsilon and nu fit. The epsilon fit needs the BACI and CEPII cache
  and minutes the CI pack is meant to save. It also makes epsilon differ between the packs, so
  the off, e1 and e3 settings would no longer share one distance cost.

Recommendation: B. nu is a per-pack fit to per-pack targets (ADR 0092), and D1 keeps the nu
structure so that the benchmark tests it. Epsilon is the setting's parameter and stays shared.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0736

### D2. What is rest of world's home share target?

Options:

- A. The consolidated share on the ICIO grid: rest of world's use of each traded good from origins
  among its members, over its total use. The full pack build writes each country's and good's ICIO
  2000 use by origin country, and the subset sums over member pairs. A new pack table, built
  owner-side.
- B. Rest of world drops out of the target and the moment (its `icio` flag false). This needs no
  new table, but the moment then measures only the kept countries, and rest of world's friction
  is unfitted.
- C. Keep the mean. Groups [2] and [1] stay report-only on the small pack.

Recommendation: A, because it is the aggregation D1 names. It keeps rest of world in the fit and the
moment, the way the model treats it, as one country.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0737

## Spec changes

- RFC 0353 D1's subset rules: rest of world's home share is the consolidated ICIO share (D2).
- `docs/free-moment-rerun.md` and `scripts/pack_validation.sh`: the small pack refits nu in the
  settings that read the flagship fit (D1).
- `scripts/pack-ci.sh`: the note "the rest of the world cannot export" (#1009) is corrected. Rest of
  world ships 56 and 69 percent of cross-border value in groups [2] and [1]. Whether CI gates
  openness on the small pack stays with RFC 0353 D3's rule (B, ADR 0372).

## Work items

1. `calibrate --refit-border` with `--epsilon-from`: fit nu at the file's epsilon, ln d_0 and
   scale, with a test that the fitted nu differs from the file's on the CI fixture.
2. The pack table of ICIO 2000 use by origin country, and the subset's consolidated rest of world
   share, with a test on a three-country fixture whose consolidated share is known.
3. Owner-side: rebuild the full pack and cut the small pack again (with #949's rebuild), then rerun
   the small-pack half of the D3 campaign.

## Not changed

D3's settings, bands, the Spearman and sign tests, and the full-pack numbers. A moment that still
fails D3 after the rerun stays report-only on the small pack, as D3 says.
