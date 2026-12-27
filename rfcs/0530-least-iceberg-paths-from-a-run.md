# RFC 0530. Least-iceberg legs from a run

Status: accepted
Date: 2026-12-18
Design sections: 14.2; `specs/econ/SPEC.md` (calibration load), `specs/trade/SPEC.md` (least-iceberg legs), `specs/geo/SPEC.md` (per-good trees), `specs/SWITCHES.md`
Release: 1.0, P9
Research: [Least-iceberg legs from a run](../docs/research/iceberg-paths-from-a-run-2026-12-18.md)

## Summary

ADR 0279 gives each traded good its least-iceberg legs (`PathChoice::Iceberg`), built and tested
but reached by no run: `Pack::load` takes `TransportParams::default()`, whose choice is
`Freight`, and nothing else sets it (ADR 0779, #1483). The legs set the taus the steady state is
calibrated on, and the calibration's static digest encodes them (ADR 0089), so a world cannot
change them after the calibration without leaving its steady state. This RFC chooses how a run
reaches them. It is step 1 of #1483; ADR 0279's ablation and the default stay as ADR 0279 and
ADR 0779 set them.

## Decisions

### D1. How does a run choose least-iceberg legs?

Options:

- A. With its calibration, paired with a switch: `ceteris export` and `ceteris calibrate --pack`
  take `--iceberg-paths`, which builds the data state on least-iceberg legs; the static digest
  records the legs. `EconInputs::from_pack` builds the inputs on the graph's choice, and where the
  calibration's digest matches only the other choice, on that one. `section.iceberg_paths`
  (`ceteris run --switch iceberg_paths`) pairs with that calibration both ways, as
  `section.re_storage` does (ADR 0541): the edit is refused on a world without the legs, and
  `ceteris run` refuses a pack calibrated on them without the switch. No new key, file format or
  hash domain; the run's edits record the choice.
- B. A pack configuration file naming the path choice, read by `Pack::load`: a second
  representation of what the calibration's digest already fixes; a pack configured for one choice
  and calibrated on the other fails the digest check, so the file can only repeat the digest.
- C. A free tick-0 switch that rebuilds the legs on any calibration: on a calibration solved on
  freight legs the start is no longer the calibrated steady state, which ADR 0089's digest check
  exists to refuse; a run would read as calibrated without being so.

Recommendation: A, because the legs are part of the calibrated state, the static digest already
identifies them, and ADR 0356 (storage) and ADR 0541 (the storage switch) settle the same question
for other structural settings this way; B represents one fact twice and C runs an uncalibrated
start as a calibrated one.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0839

## Consequences

- A pack calibrated on least-iceberg legs costs one extra data-state build at load, the build on
  the graph's freight choice whose digest fails. Freight-calibrated packs build once, as before.
- The epsilon fit (`calibrate --fit-epsilon --iceberg-paths`) fits on least-iceberg legs: it takes
  the legs from the export it fits, and what it reads from the pack beside it (distances, tariffs,
  ICIO shares) does not depend on them (#1560).
- The CI job `scripts/pack-ci-iceberg.sh` calibrates the CI pack on the legs and runs the
  switch-on test; wiring it into the workflow is a `.github/` change for the owner.

## Spec changes

- 14.2: `section.iceberg_paths` joins the section switches, paired with its calibration (D1).
- `specs/econ/SPEC.md`, calibration load: the digest of the inputs on the other path choice is
  accepted, and the inputs are built on it (D1).
- `specs/trade/SPEC.md`, least-iceberg legs: reached from a run by `calibrate --iceberg-paths` and
  `--switch iceberg_paths` (D1).
- `specs/SWITCHES.md`: the `section.iceberg_paths` row; the `transport.path_choice` row's note.
