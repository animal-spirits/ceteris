# Section switches with no path from a run, 30 November 2026

Issue #629. Main at 470f0fc. Read-only inventory, nothing run. Feeds RFC 0373.

## Finding

`EconWorld` has 12 section switches (`crates/ceteris-econ/src/world.rs:1420-1564`). None is
called from `ceteris-cli`, `ceteris-run`, `ceteris-calibrate` or `app/`. The 17 November review
(#629) named five; the other seven (population, migration, disease, settlement, wage grid,
currencies, fx) are in the same state. By ADR 0353's definition (a kernel with no path from a run
is not working) the project carries 11 unwired kernels (currencies and fx are one layer) against a
cap of three. Closed wiring issues #528 to #533 put sections in the schedule; none gave them a
run path. The P4 sections and the currency layer had no wiring issue; #729 to #734 file them.

## Per section

| Switch | System | Non-test constructor | Pack data today | Needs |
|---|---|---|---|---|
| population | 220 | `pop::toy` only ("never a calibration input"), `Cohorts::new` | partial: `econ_pops` by (province, edu); no age, sex, mortality or fertility tables | |
| migration | 227 | `Migration::new` (literal); `MovingCost::from_pack` reads geo lon/lat, no caller | cost matrix only | population |
| disease | in 220 | `Disease::zero` (literal); tests never call the switch | none (MAP is #501) | population |
| settlement | 229 | `Settlement::new` (literal); tests never call the switch | none | migration |
| wage grid | 225 | `WageGrid::new` (literal) | none needed: parameters only | |
| monetary | 230 | `Policy::floating(nc, Rule)`, `.with_hazards`, `.with_hlw` (literal) | none (no regime or rule columns) | |
| energy policy | 233 | struct literal | none (EIA quantities only) | |
| state cells | in 209 | struct literal | none (AAMNE splits foreign, not state) | |
| capital | 234 | `Capital::from_gfcf` reads `EconInputs` (`inv_g`, `omega`, `va0`); no caller | yes: `econ_countries` `inv_{g}` | #534 defects first |
| fiscal | 232 | `Government::uniform` (literal) | none (`gov_{g}` are GGFC shares, not tax rates) | |
| currencies | none of its own | built inside the switch from `va0` and gateways | none (no country-to-currency table) | |
| fx | 231 | built inside the switch (P184, P185) | parameters only | currencies |

Ordering asserts: population before migration and disease, migration before settlement,
currencies before fx. The rest commute.

## What already exists

- Section 14.2 has a module-switch edit kind (`kind = "switch"`), ex ante only (tick 0, enforced
  in `crates/ceteris-econ/src/edit.rs:88`). Its one target is `frictionless`. Edits
  already enter the run hash, so a new switch target needs no new file key and no new hash domain.
- A section left at None writes no snapshot bytes (`world.rs:2578-2653`), so a run with every
  switch off hashes as today. Switching a section on adds bytes even when it changes no
  dynamics, so a state-hash difference alone is not a switch-on behaviour.
- Thread-count and replay invariance with every switch on is tested (`world.rs:4363-4414`).

## Readings

1. The surface is a switch target per section on the existing edit kind, built from
   `EconInputs` and Section 17 defaults. A scenario table or CLI-only flags would add a second
   representation of the same fact.
2. Three sections can land without new data: wage grid, monetary (one floating rule from
   Section 17 defaults, marked shortcut), fx with currencies once a country-to-currency table
   exists. Capital has its data but its stock-flow defects (#534) make "on" produce output at no
   resource cost; it stays parked until those are fixed.
3. Population, disease, settlement, fiscal, energy and state cells need pack tables that do not
   exist. Those are pack-build work, owner-side.
4. "Wired" in the ADR 0353 count has meant "in the schedule". Read as the law states it, the
   count is 11, not 3.
