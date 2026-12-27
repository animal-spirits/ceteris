# Ceteris Paribus

Ceteris Paribus is a simulation of the world economy that starts on 1 January 2000. You fork history at any
month, change something, such as a tariff, and compare the branch with the history it left, over many seeded
runs. Every province prices every good, and firms and households trade through markets with stocks and delays,
so an effect spreads through prices, wages and trade routes instead of appearing at once.

The project exists to make "what if" questions about the world economy testable. A run is deterministic: the
same scenario file, engine build and data pack give the same state hashes on every machine and at any thread
count, so anyone can rerun a result and check it. The model starts from 2000 data. The plan is to estimate its
behaviour on 2000 to 2010 and test it against what actually happened from 2011 to 2024.

<!-- Screenshot placeholder: add a capture of the map in an economy mode with the Difference view on. No
     screenshot exists in the repository yet. -->

## What is in it

- **The world in 2000:** 4,594 provinces at 2000 borders, with geography, population, input-output tables,
  trade and prices built from public sources that each user downloads.
- **The economy:** production, labour, demand and trade between provinces every month. Accounting identities
  are checked at every tick, and a run that breaks one halts.
- **The workbench:** branches, edits at any tick, and comparisons of a branch with its parent over many runs
  that share their random draws, shown as difference maps and fan charts.
- **The app:** a native desktop map, written in Rust with Slint and wgpu. A command line, `ceteris`, runs
  the same scenario files.

## Status

Ceteris Paribus is in active development and has no release yet. Work is organised in phases, and the
[milestones page](https://github.com/animal-spirits/ceteris/milestones) shows live progress.

| Phase | What it delivers | State |
|---|---|---|
| P0 to P2 | Foundations, the world and map, the economic core, the native app shell | Done |
| Pre-P3 | Audit and recalibration before the workbench | Finishing |
| P3 | The counterfactual workbench: branches, interventions, ensembles, comparisons | In progress |
| P4 | Population: demography, education, migration | Next |
| P5a, P5b | Money and fiscal policy; banks, debt and capital flows | Later |
| P8 | Growth and energy | Later |
| P9 | Calibration and a hindcast of 2011 to 2024 | In progress |
| R | Release 1.0: a calibrated, validated economic world | Later |

Politics, diplomacy and war come after 1.0.

## Quick start

These steps are for macOS with Homebrew, where the project is developed. You need Rust (the version is
pinned in `rust-toolchain.toml`) and Python 3.11 or later as `python3` (`brew install python`): the
workspace tests run `scripts/pack_validation_compare.py`, which reads the gate bands with `tomllib`.

```sh
git clone https://github.com/animal-spirits/ceteris && cd ceteris
cargo test --workspace
```

Tests that need the data pack skip until you build it. The pack build needs tippecanoe and GEOS 3.15,
downloads about 920 MB of pinned sources into `data/cache/` once, then takes a few minutes:

```sh
brew install tippecanoe geos
cargo run --release --features ceteris-cli/geos --bin ceteris -- pack build
cd app && cargo run --release
```

The user guide uses the `ceteris` command directly. To put it on your `PATH`, run
`cargo install --path crates/ceteris-cli --features geos` from the repository root.

The [user guide](docs/book/src/SUMMARY.md) walks through your first fork, comparing branches and exporting
results. The design itself is in [spec/](spec/README.md).

## How to help

Bug reports and questions are welcome. If a run halts, the app writes a bundle that `ceteris replay`
reproduces; attaching it to an [issue](https://github.com/animal-spirits/ceteris/issues/new) is the fastest way
to get a problem fixed. Economists can help by checking the model against the literature and the data:
calibration targets, elasticities and data sources are all written down in the spec and open to challenge.

For code, issues labelled
[good first issue](https://github.com/animal-spirits/ceteris/labels/good%20first%20issue) and
[help wanted](https://github.com/animal-spirits/ceteris/labels/help%20wanted) are the place to start. The
[developer guide](docs/book/src/SUMMARY.md) covers building, testing, the data pack, the determinism rules
every change follows and how design decisions are made. Much of the code is written by coding agents working
from the spec, and the same rules apply to everyone: spec first, tests with the change, and results that stay
bit-identical across runs. Pull requests from outside contributors need the [CLA](CLA.md), agreed by writing
one sentence in the pull request; [CONTRIBUTING.md](CONTRIBUTING.md) has the details.

Maintainer detail (decision references, the repository layout, golden hashes, benchmarks) is in
[docs/maintainers.md](docs/maintainers.md).

## Licence

The code is licensed under the GNU Affero General Public License v3.0 or later ([LICENSE](LICENSE)).
Commercial licences are available from the copyright holder. The data is never bundled where its source bars
redistribution: each user's pipeline downloads it under the source's own licence, listed in
[sources.toml](crates/ceteris-pack/config/sources.toml). Please read the [Code of Conduct](CODE_OF_CONDUCT.md),
and report security problems as [SECURITY.md](SECURITY.md) describes.
