# P4 demography tick cost (spec 19.2, Branch A)

Bench: `cargo bench -p ceteris-econ --bench pop` (`crates/ceteris-econ/benches/pop.rs`). Cohorts are
`pop::toy` (all three mechanisms on, 176 cells per province), a cost fixture and never a
calibration input. Estimate, not a Mac measurement: x86 cloud host (4 cores), no calibrated pack,
so the fixture (25 provinces) was timed, release, criterion median of 10 samples.

| Case | Median |
|---|---|
| `demography` system, monthly tick | 180 us |
| `demography` system, ageing tick (ageing + education progression) | 186 us |
| whole tick, population off | 1.72 ms |
| whole tick, population on | 2.12 ms |

Cost per cell is about 41 ns (180 us / 4,400 cells), the same on monthly and ageing ticks, so
mortality and fertility dominate; ageing and progression add under 4%.

Linear extrapolation to the 4,368-province pack (768k cells): about 31 ms per tick, single thread,
against a 160 ms ceiling and no demography line in the 19.2 table (migration, politics and
diplomacy share 8 ms). Per-province work is independent, so rayon over provinces is available.

Status: the system is off by default (#434). Per spec 21.2 the number to act on is the Mac pack
measurement with `scripts/bench_quiet.sh`; until then 31 ms is an upper-bound planning figure.
Per Development laws, no optimisation before the Right gates: the per-cell cost (likely a
transcendental per cell in `monthly_q`) is recorded here, not changed.

## Every core (#1944), 2026-12-28

`flatness` with `section.population` alone, the CI pack (32 countries, 1,373 provinces), second year, on the same
kind of shared 4-core host, back to back. The hashes of states and payments over 30 months are the same.

| ms a month | before, 4 threads | after, 4 threads | after, 1 thread |
|---|---|---|---|
| `demography` | 38.2 | 9.5 | 24.2 |
| whole tick | 108.5 | 78.6 | 211.1 |

The kernel runs one country per task, so the largest country bounds it. The Mac figure on the full pack is still to come.
