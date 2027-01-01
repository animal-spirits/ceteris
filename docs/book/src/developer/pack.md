# Building the data pack

The pack is the 2000 world built from public sources: geography, population, input-output
tables, trade and prices. Sources, licences and pins are in
[`sources.toml`](https://github.com/animal-spirits/ceteris/blob/main/crates/ceteris-pack/config/sources.toml); download locations are in
[`fetch.toml`](https://github.com/animal-spirits/ceteris/blob/main/crates/ceteris-pack/config/fetch.toml).

```sh
ceteris pack fetch                                   # download and verify the sources
cargo run --release --features ceteris-cli/geos --bin ceteris -- pack build
ceteris pack check-sources --profile research        # licence check of what the pack uses
```

The full build needs GEOS 3.15 and tippecanoe installed. `pack build --econ-only` rebuilds only
the economic tables of an existing pack, and in place updates its `manifest.json` to match. With `--goods 50` they get
one good for each of the fifty industries of the input-output tables instead of the ten goods (RFC 0711); calibrate them again after that. A pack built again keeps its goods. `pack check-sources --profile release` checks the
sources a redistributable pack may hold (RFC 0333).

Calibration writes its tables beside the pack, never into it:

```sh
ceteris calibrate --pack DIR --out target/calibration/2000
```

Copying the tables into the pack installs them. Tests read the pack from `CETERIS_PACK`. For
CI, `ceteris pack subset` cuts a small pack from a full one.
