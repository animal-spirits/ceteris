# RFC 0373. Section switches reachable from a run

Status: accepted
Date: 2026-11-30
Design sections: 14.2, 21.2; ADRs 0353, 0354, 0414
Release: 1.0 (P4 and P5 gates; landing after the kernel freeze)
Research: [Section switches with no path from a run](../docs/research/switch-inventory-2026-11-30.md); issue #629

## Summary

Twelve `EconWorld` section switches can be turned on only from unit tests. By ADR 0353's own
definition that is 11 unwired kernels (currencies and fx are one layer) against a cap of three,
where the record has read "6 of 9 wired". This RFC fixes how a run turns a section on, where its
data comes from, what "wired" means in the ADR 0353 count, and the order of landing. No kernel
or wiring code lands here: the kernel freeze covers wiring, so this PR carries the decisions and
one ignored switch-on test per section, and each landing removes its `ignore` after the freeze.

## Decisions

### D1. How does a run turn a section on?

Options:

- A. A target per section on the existing module-switch edit (Section 14.2, `kind = "switch"`,
  tick 0 only): `section.population`, `section.migration`, `section.disease`,
  `section.settlement`, `section.wage_grid`, `section.monetary`, `section.energy_policy`,
  `section.state_cells`, `section.capital`, `section.fiscal`, `section.currencies`,
  `section.fx`; value 1 switches on, 0 is a no-op. `ceteris run --switch NAME` writes the same
  edit. Edits are already in the run hash; no new key, file format or hash domain.
- B. A new `[sections]` table in the scenario file, hashed when non-empty.
- C. CLI flags only.

Recommendation: A, because the scenario already has a module-switch edit with the right
semantics (ex ante, logged, hashed), so B would represent the same fact twice and C leaves
scenario files and branches unable to carry it.

Decision: A, recommended, taken under Antonio's standing no-wait rule (2026-11-28) and his
go-ahead of 2026-11-30; Antonio may override.
Row: ADR 0417

### D2. Where does a switched-on section get its data?

Options:

- A. One builder per section from `EconInputs` (pack and calibration tables) and Section 17
  defaults. A section whose required pack table is absent is refused with an error naming the
  table; a parameter taken from a Section 17 default rather than data is a marked shortcut with
  an issue. No toy constructor (`pop::toy`, test helpers) is reachable from a run.
- B. Allow toy defaults where data is missing, so every switch works on every pack.
- C. Data only; parameter-only sections wait for estimates.

Recommendation: A, because a run on toy values would read as a calibrated result (B), and C
leaves sections whose inputs are structural parameters unwired for no gain.

Decision: A, recommended, under the same rule, 2026-11-30.
Row: ADR 0418

### D3. What counts as wired in the ADR 0353 count?

Options:

- A. Wired means reachable through D1 on the CI pack, with a switch-on test that asserts a
  behaviour (not only a state-hash change, since an on section adds snapshot bytes) and fails
  with the switch off. Until then the section counts as unwired. Today's count is 11; it is
  recorded as a breach of the cap, and each unwired section has a wiring issue (#534, #629 for
  monetary, fiscal, energy and state cells, #729 to #734).
- B. Wired means in the schedule (the reading #629 offered as a stopgap).

Recommendation: A, because B redefines the law so that the current state passes it, which the
honest-records law forbids.

Decision: A, recommended, under the same rule, 2026-11-30.
Row: ADR 0419

The recorded count is superseded by ADR 0783 (RFC 0507 D7, 2026-12-17).

## Landing plan (after the freeze)

Order by data readiness, one PR per section or layer, each removing its test's `ignore`:

1. Wage grid (#733): parameters only.
2. Monetary (#629): one floating rule per country from Section 17 defaults, marked shortcut.
3. Currencies and fx (#734): country-to-currency pack table, then P184 and P185.
4. Capital (#534): only after its stock-flow defects are fixed (pipeline goods demand is the
   investment final demand; fill from delivered goods).
5. Sections that need new pack tables (owner-side rebuild): population (#729), then migration
   (#730), disease (#731, with #501), settlement (#732); fiscal, energy policy and state cells
   (#629, with #630's remainder).

Each landing: off is bit-identical to the goldens; on is bit-identical across thread counts.

## Switch-on tests

`crates/ceteris-calibrate/tests/section_switches.rs`, one ignored test per section, on the CI
pack (`CETERIS_PACK`): apply the tick-0 switch edit, run 24 ticks on and off, and require the
market prices and quantities to differ. Today each fails at the edit (`unknown target`; checked for wage grid and monetary on
the CI pack calibrated `--no-epsilon-fit` at 470f0fc). A
landing may replace the generic observable with a sharper one for its section.

## Spec changes

- 14.2: the module-switch row and the text after the edit table name the section targets and
  their data rule (ADRs 0417, 0418).
- `docs/development-laws.md` law 9a: the definition of wired (ADR 0419).
