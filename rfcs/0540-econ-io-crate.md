# RFC 0540. Pack reading and run output move into ceteris-econ-io

Status: accepted
Date: 2026-12-20
Design sections: 19.3
Release: 1.0, P9 (structure)
Research: issue #1462; code read at main ddca9f75

## Summary

`ceteris-econ` holds the simulation and also reads packs, writes run output and encodes block
tables. The I/O sits in seven files (`pack`, `calibration`, `export`, `history`, `block_tables`,
`equilibrium`, `distance`, about 5,000 lines) and brings in `arrow-array`, `arrow-ipc` and
`arrow-schema` and `std::fs`. The model files use none of them. This RFC moves the I/O into a new
crate, `ceteris-econ-io`, so the simulation crate holds only model code under the determinism
lints. Rust lets only the defining crate add inherent methods to a type, so the methods the I/O
adds to `EconInputs` and `Equilibrium`, such as `EconInputs::from_pack` (35 call sites in five
crates and the app), cannot stay inherent. File formats, hash domains and run output are
unchanged; the goldens stay bit-identical. The code is #1462.

## Decisions

### D1. What moves to the new crate?

Options:

- A. The I/O named in #1462: pack reading (`pack`, `distance`'s pair reader, `Gateways::read`),
  the calibration file reads and `calibration_digest`, run output (`export`, the run record in
  `history` and `run_recorded`), block-table encoding (`block_tables`) and `Equilibrium::read`.
  Model types (`EconInputs`, `EconWorld`, `Steady`, `Equilibrium`) and the constant model code
  reads (`CURRENCY_DATE`) stay in `ceteris-econ`. `ceteris-econ` then depends on no `arrow-*` crate and names no `std::fs`.
- B. A alone for pack reading, leaving run output in `ceteris-econ`: the Arrow dependency stays,
  so the acceptance of #1462 is not met.
- C. Move `EconInputs` too: every model module would depend on the I/O crate, the reverse of the
  aim.

Recommendation: A, because it is the only option that leaves the simulation crate with no
file-system or Arrow dependency, which is what the determinism lints can then enforce by crate.

Decision: A, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-20.
Row: ADR 0865

### D2. How do callers reach the methods the I/O adds to model types?

Options:

- A. Extension traits in `ceteris-econ-io`, one per concern, with the same method names:
  `PackInputs` (`from_pack`, `from_pack_data`, `from_pack_data_on`, `network_from_graph`,
  `network_on`, `country_distw`), `CalibrationFiles` (`has_calibration`, `calibration_variant`,
  `calibrate`) and `EquilibriumFile` (`read`). A call site keeps its spelling,
  `EconInputs::from_pack(&pack, dir)`, and adds one `use`.
- B. Free functions, such as `ceteris_econ_io::inputs_from_pack(&pack, dir)`: every call site
  is rewritten and each name changes.
- C. A loader type, such as `PackReader::new(&pack, dir).inputs()`: the same churn as B, and a
  type with no state of its own.

Recommendation: A, because it keeps every public method name (law: public names change only by
RFC, and this one changes only the path the trait comes from), the call sites stay readable as
constructors, and an extension trait is the Rust idiom for adding methods to another crate's type
(`std::io::Read` impls in other crates, `itertools::Itertools`). Free paths that move (`export`,
`history`, `block_tables`) keep their module and item names under `ceteris_econ_io`.

Decision: A, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-20.
Row: ADR 0866

### D3. Where do the tests that read packs live?

Options:

- A. They stay in `ceteris-econ/tests/` and `benches/`, which take `ceteris-econ-io` as a
  dev-dependency. Cargo builds integration tests against the one `ceteris-econ` library, so the
  dev-dependency cycle shares its types. CI, `mac.yml` and the commands in `CLAUDE.md`
  (`cargo test -p ceteris-econ --release --test golden --test p2_acceptance`) keep working
  unchanged. Unit tests inside `src/` that read a pack move to `ceteris-econ-io`.
- B. Move them all to `ceteris-econ-io/tests/`: every CI line and pack script that names them
  changes, which needs a `.github/` edit and an admin merge from the Mac.

Recommendation: A, because the goldens and the gate tests keep their names and their place, and
no workflow changes.

Decision: A, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-20.
Row: ADR 0867

## Spec changes

- 19.3: the crate list gains `ceteris-econ-io/`, pack reading and run output for the economy
  (ADR 0865); `ceteris-econ/` is the model only.
