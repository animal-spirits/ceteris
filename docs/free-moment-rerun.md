# Free-moment rerun and RFC 0286 screen (Mac)

The pack runs behind the 12 November retrospective's first action and specs/p5/PLAN.md tasks E1
to E3. Every command runs from the repository root in release, detached under `caffeinate -imsu`,
logs in `~/ceteris-logs/`. To be told when a run ends, call `scripts/notify.sh` on exit (`docs/dev-tooling.md`). Each column of the result table is one setting of
`CETERIS_PRICE_ANCHOR`: `off` (status quo), `e1` (anchored rule, ADRs 0338, 0340) and `e3`
(ADR 0343's package). `ceteris run --price-anchor` takes the same names.

## Flagship check (one command)

`scripts/flagship.sh` runs the pre-registered flagship check (`reports/flagship-plan-2026-11-17.md`
section 2, RFC 0350 bands) end to end on the default price rule and prints the scored table:

```
git pull && scripts/flagship.sh            # pack: data/packs/2000 (copied, never modified)
scripts/flagship.sh status                 # progress, then the result table when done
```

Each run lives in `~/ceteris-logs/flagship/run-STAMP/`: `run.log` (commit, pack hash, step times),
one log per step, `result.md` (the table and verdict) and `exit`. A test failure in the benchmark
does not stop the run: since #560 the Brexit tests assert their bands, so a miss fails there too;
the score decides. Before it detaches, `ceteris pack fetch` runs in the terminal: it downloads what is
missing and checks every cached source against its pin in `fetch.toml`, so a changed upstream
file or a missing manual download (OECD ICIO, saved by hand into `data/cache/`) stops the command
at once. A failed econ build or calibration stops the run (gate A, or a void run).

## Packs

- `P` = the built 2000 pack with its calibration (`data/packs/2000`).
- `P_NU` = a copy of `P` calibrated with `ceteris calibrate --pack P_NU --no-border-fit --out T`,
  then `T`'s tables copied into `P_NU` (border nu reverted to the default, ADR 0092).
- `P_ST` = a copy of `P` calibrated with `ceteris calibrate --pack P_ST --storage --out T`, then
  `T`'s tables copied into `P_ST` (storage on, ADR 0356). RFC 0280 timed this at about 64 min.
- The V1 reference needs `CETERIS_PACK_EXPORT`: `ceteris export --pack P --out E` for `P` and
  `P_NU`, `ceteris export --pack P_ST --storage --out E_ST` for `P_ST`.

## Small-pack validation (RFC 0353 D3)

`scripts/pack_validation.sh RUN OUT` runs the full pack and the small pack
(`tests/fixtures/pack-ci`) on the settings off, e1, e3, nu, st and eps0. The off, e1, e3 and st
calibrations read the flagship fit: the full pack with `--epsilon-from RUN/fit/epsilon.json`,
its own fit; the small pack with `--epsilon-from RUN/fit/epsilon.json --refit-border`, which
keeps the fit's epsilon, ln d_0 and scale and fits border nu to the small pack's own ICIO shares
(RFC 0490 D1, ADR 0736). The nu and eps0 calibrations read no fit on either pack.

Result (#588, closed 2026-12-16; campaign at main 9ea8e2f6, x10 rerun at main ca82e95e): the
compare script's D3 agreement test passes 4 of 22 moments. Three are passes on both packs:
F3 JPN, F3 EU27 and the G3 wrong-sign count. The fourth, x10 ticks survived, fails identically
on both packs: the run panics on the ledger's `tally overflow` in off, nu, st and eps0 and
reaches 1,500 ticks only in e1 and e3, whose index misses its band. It is agreement on a
failure, not a pass (#1446). The other 18 moments stay report-only on the small pack.

## Free moments (H2 distance, Brexit, ACR-IO, US-China #245, x10)

For each `A` in `off e1 e3`, on `P` (and `P_NU` for the border-nu column):

```
CETERIS_PACK=P CETERIS_PRICE_ANCHOR=A cargo test --release -p ceteris-calibrate --test benchmark \
  -- --include-ignored --nocapture
CETERIS_PACK=P CETERIS_PACK_EXPORT=E CETERIS_PRICE_ANCHOR=A cargo test --release -p ceteris-cli \
  --test p2_gate h2_distance_elasticity -- --nocapture
```

`benchmark_cases_are_reported` prints openness, ACR x1.1 (three forms), hard Brexit and x10;
`eu_loses_from_soft_brexit` soft Brexit; `us_china_2018_is_reported` US-China. Pass numbers are
RFC 0257's, fixed in advance.

## RFC 0286 screen (16 starts, 6,000 ticks)

For each `A` in `off e1 e3`:

```
CETERIS_PACK=P    CETERIS_PACK_EXPORT=E    CETERIS_PRICE_ANCHOR=A cargo test --release \
  -p ceteris-cli --test p2_gate rfc0286_screen_is_reported -- --ignored --nocapture
CETERIS_PACK=P_ST CETERIS_PACK_EXPORT=E_ST CETERIS_PRICE_ANCHOR=A cargo test --release \
  -p ceteris-cli --test p2_gate rfc0286_screen_is_reported -- --ignored --nocapture
```

Each prints RFC 0280's table: per start the largest price gap at 1,200, 3,600, 4,800 and 6,000
ticks, the wage and flow gaps at 6,000 and whether V1 holds; a halted run prints its stderr. The
gate RFC 0286 sets is all eight storage-on starts converging and the storage-off ones no worse
than the B8e baseline.
