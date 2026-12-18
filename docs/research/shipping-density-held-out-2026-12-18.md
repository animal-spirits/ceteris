# Scoring P142's shipping density out of sample in the AIS window

Date: 2026-12-18. Issue #1275. Feeds RFC 0528.

## Question

ADR 0656 fits P142's shipping-density operator cross-sectionally across sea zones against the AIS
window, because ADR 0087's 2000-2010 fit cannot reach data that start in 2015. RFC 0087 still
requires operators to be calibrated in sample and scored out of sample. Nothing names the held-out
set, the score or the benchmark, and the pre-registration (`specs/inference/PREREGISTRATION.md`)
has no shipping entry. This study fixes them before any fit is seen.

## The data

The source is the World Bank and IMF Global Shipping Traffic Density (`wb-shipping-density` in
`sources.toml`, CC BY 4.0), read on the World Bank data catalogue page on 2026-12-18 (stored copy
of 2026-10-27):

- Built from "hourly AIS positions received between Jan-2015 and Feb-2021", in the IMF's World
  Seaborne Trade Monitoring System (Cerdeiro, Komaromi, Liu and Saeed 2020, IMF WP 20/57).
- Six layers, each one download: commercial, fishing, oil and gas ("just platforms, rigs, and
  FPSOs"), passenger, leisure, and GLOBAL (all combined). The page lists one file per layer and
  describes no split by year or month; the window is therefore treated as one aggregate per layer
  (to confirm when the owner-side build opens the files).
- Grid 0.005 by 0.005 degrees; the value is "the total number of AIS positions that have been
  reported by ships in each grid cell", moving and stationary ships alike.

No pack reader uses the source today (`grep` of `crates/` at main c56ff8ee finds it only in
`sources.toml`), although its registered role names sea-lane weights. The model's sea paths are
therefore not fitted to AIS, so their rank agreement with it is a test the model cannot have been
tuned to.

## Consequences for the split

1. **No time split.** One aggregate raster per layer leaves no held-out years.
2. **Random zones leak.** Shipping lanes are long, continuous features, so neighbouring zones share
   traffic. Under spatial autocorrelation a random held-out set scores interpolation, not
   prediction, and overstates skill (Roberts et al. 2017, Ecography 40: 913-929; Ploton et al.
   2020, Nature Communications 11: 4540). The standard remedy is blocked cross-validation, with
   blocks at least as large as the range of dependence (Roberts et al. 2017; Valavi et al. 2019,
   Methods in Ecology and Evolution 10: 225-232).
3. **Blocks the pack already has.** Sea zones are H3 resolution-1 cells (ADR 0654). Each has one
   resolution-0 parent (122 base cells, about 1,100 km across), read from bits 45 to 51 of the H3
   index: exact, deterministic and free of new data. A block of seven resolution-1 cells is the
   coarsest grouping available without an ocean-basin attribute, which would need new pack data
   and an owner-side build. H3 numbers base cells from north to south, so `base cell mod 5`
   spreads each fold across latitudes and oceans rather than holding out one basin. A main lane
   is longer than one block, so some dependence still crosses fold edges; the blocks remove the
   short-range part, the coarsest the pack allows.
4. **The rank score needs no fit.** Any monotone operator leaves the Spearman correlation of the
   model's tonne-km with the AIS counts unchanged. The rank score is out of sample by construction;
   the folds matter for the operator's level error (log RMSE), which does depend on the fit.

## The sealed window

The AIS window covers 48 months of the selection period (2015-2018) and 26 of the sealed period
(January 2019 to February 2021). ADR 0107 lets only the scorer read Z, under the sealed-gate flag,
and never to choose. Averaging the model over the whole window in S would read Z model output in a
selection score. The model side of S can stop at December 2018; the data side cannot be split, so
the S score compares 2015-2018 model traffic with 2015-2021 counts, a marked shortcut. The full
window is scored once per gate in Z.

## The benchmark

A rank score needs a naive comparator. The model's sea network alone predicts traffic where it has
sea and canal edges: the zone's edge length, split between end zones as ADR 0654 splits tonne-km.
It uses the same pack geometry and no flows, so beating it shows that the flows, not the network's
drawing, carry the information. The subnational track that ADR 0656 joins already uses Spearman
at least 0.7 (pre-registration section 4); this study found no published figure for zone-level
agreement between modelled trade flows and AIS density, so the 0.7 bound is the subnational
track's, not one measured for this observable.

## Layer

Commercial carries cargo and tankers, the traffic tonne-km measure. GLOBAL adds fishing, leisure,
passenger and platforms, which no trade flow drives. Stationary ships count, so anchorages near
ports weigh more than their tonne-km: a marked shortcut.

## Recommendation

Commercial layer aggregated to sea zones; five folds by `base cell mod 5`; S on 2015-2018 model
traffic, Z on the full window; pass on Spearman at least 0.7 and above the edge-length benchmark;
log RMSE on the held-out folds reported beside the benchmark's.
