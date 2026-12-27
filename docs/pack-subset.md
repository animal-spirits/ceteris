# CI pack subset (RFC 0353, ADRs 0370, 0374)

`ceteris pack subset --pack DIR --out tests/fixtures/pack-ci` cuts the small uncalibrated pack
from a full uncalibrated pack. Config: `crates/ceteris-pack/config/subset_ci.toml` (country list,
rest-of-world code, 25 MB cap, excluded sources, per-column aggregation rules).

- Kept countries keep provinces, cells, graph nodes and edges, gateways, econ rows.
- `counties.arrow` is left out (Antonio, 2026-12-24, #1764): it is built from geoBoundaries files, and
  those of ten kept countries are share-alike. No other table and no test on the CI pack reads them.
- Every other country becomes one rest-of-world economy (ROW) with one pseudo-province after the
  kept ones (RFC 0356, ADR 0377): the dropped provinces' rows combined by the `provinces`,
  `econ_provinces` and `econ_pops` rules, placed at their value-added weighted centroid, with one
  port gateway (mass 1) joined by a port-access edge and a sea edge to the sea node nearest the
  centroid. Columns
  combined by the rules (`sum`, GDP-weighted `mean`, `any`, `first`, `const:`). `owner_k` columns
  are reindexed; dropped owners sum into the rest-of-world owner.
- `econ_home_shares` and `econ_use_by_origin` (RFC 0490 D2, ADR 0737): kept countries keep their
  rows. `econ_use_by_origin` (ICIO 2000 use by origin country) is summed over every merged pair,
  so the rest of world's rows with itself as the origin are its members' use from its members.
  With `home_share = "consolidated"` the rest of world's home share is that use over its members'
  total use (its `absorption`): the rest of world as one country on the ICIO grid, trade among
  its members counted as home. The subset refuses a pack whose two tables disagree. A full pack
  built before `econ_use_by_origin` existed cannot be subset; rebuild it with `pack build`.
- `econ_mortality_standard` and `econ_mortality` (RFC 0547 D3, ADR 0897) take no rules: kept
  countries keep their rows, and the rest of world's are built by the pack builder's functions
  from its members' summed cohorts and, per band and sex, their national monthly risks weighted
  by their persons, so its 2000 deaths are its members'. A band and sex where the rest of world
  has no persons has no deaths to keep: its risk there is each member's at the education shares
  the builder gives an empty band (the nearest lower band's with persons, else education 0),
  weighted by the member's persons of that sex over all bands, equally if no member has any. Its
  `rate_gap` is the largest of its members'. A full pack whose standard is not keyed by country predates RFC 0547 and cannot be
  subset; rebuild it with `pack build`.
- `econ_currencies` (ADR 0525) keeps each kept country's currency periods as they are and gives
  the rest of world one currency of its own, `ROW`, with open dates: the dropped countries hold
  many currencies, and none of them is the aggregate's. Its rules must be `country = "key"`,
  `currency = "const:<code>"` and empty `const:` dates. A full pack built before the table
  existed has no `econ_currencies` and cannot be subset; rebuild it with `pack build`.
- A column without a rule, a calibrated pack, or output over the cap is an error.
- `manifest.json` lists the sources less `exclude_sources` (EPR, EXIOBASE, geoBoundaries), the config hash and
  the table digests. Output is byte-identical across runs.

Check the rules against the real columns (Mac, full uncalibrated pack):

```
cargo run --release --bin ceteris -- pack subset --pack data/packs/2000 --schema > /tmp/schema.txt
```

It prints `table.column type rows=N` and exits 1 listing columns with no rule. Then generate:

```
cargo run --release --bin ceteris -- pack subset --pack data/packs/2000 --out tests/fixtures/pack-ci
```

The full pack on the Mac holds calibration tables after `calibrate`; subset from a pack built
with `pack build` before calibrating, or copy the uncalibrated tables to a clean directory.
