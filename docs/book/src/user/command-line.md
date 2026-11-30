# The command line

`ceteris` with no arguments prints its usage. The verbs fall into groups:

| Group | Verbs | What they do |
| --- | --- | --- |
| Scenario | `new`, `fork`, `edit`, `rebase`, `cherry-pick`, `resimulate` | Read and write a scenario file in place (see [Your first fork](first-fork.md)) |
| Comparison | `ensemble`, `effects`, `explain`, `blame` | Run a branch and its baseline over the scenario's seeds (see [Comparing branches](compare.md)) |
| Runs | `run`, `replay`, `export` | Run the world from a pack or the test fixture; replay a halt bundle; export the data state |
| Data | `setup`, `pack ...` | Fetch the sources and build or check the data pack |
| Calibration | `calibrate`, `reference solve`, `gravity`, `air-share` | Owner and developer tools behind the calibrated pack |

The scenario verbs and the app's branch manager write the same scenario file, so a scenario made
in one opens in the other.

Exit codes: 0 on success, non-zero with the reason on standard error otherwise. `replay` exits 0
when the halt in the bundle recurs.
