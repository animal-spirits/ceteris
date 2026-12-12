# Exporting results

## Comparison tables

`ceteris ensemble`, `effects` and `explain` write Arrow IPC stream files into `--out`, with
the columns of the `workbench/v1` schema
([`outputs.rs`](https://github.com/animal-spirits/ceteris/blob/main/crates/ceteris-run/src/outputs.rs)):

| File | Columns |
| --- | --- |
| `outcomes.arrow` | branch, member, tick, outcome, value |
| `effects.arrow` | branch, baseline, outcome, tick, mean, lo, hi, sign_share |
| `quantiles.arrow` | branch, outcome, tick, members, p05, p50, p95 |
| `masks.arrow` | branch, baseline, outcome, province, tick, mean, sign_share |
| `channel_shares.arrow` | branch, outcome, channel, share, lo, hi |
| `reference_comparison.arrow` | branch, baseline, outcome, horizon, month, mean, lo, hi, reference, verdict |

`lo` and `hi` bound the 90 percent bootstrap interval over members; `sign_share` is the share
of members whose difference has the sign of the mean. `quantiles` gives each branch's spread
across members; `masks` gives the per-province difference of the wage with its sign share, so a
reader masks provinces below the share it chooses (`ensemble` writes `quantiles`, `effects` both).
`explain --reference` writes `reference_comparison`: the tariff branch's effect against the
reference equilibrium's, one row per outcome, horizon and month (`last_tick`, `two_year`,
`predecessor`, `checkpoint`, `ten_year`, then `graded` or `cap_unsettled`), with the verdict
`agrees`, `flagged` or, on the ten-year row, `still_adjusting`; the ratio is `mean / reference`.
`explain` without `--reference` removes a `reference_comparison.arrow` an earlier run left in
the directory, so the file is always the current run's.
The schema also declares the synthetic observables of ADR 0087 (`night_lights`, `no2`,
`built_up`, `flaring`, `greenness`: branch, member, tick, province, value); no verb writes them
until their operators are fitted. `shipping_density` is keyed by sea zone instead (branch,
member, tick, zone, value; the zone indexes the pack's `sea_zones.arrow`): `ensemble` writes the
tonne-km on each zone's sea and canal edges over the 12 ticks ending at the horizon, the
operator's input (ADR 0654), when the network comes from a pack. There is no Parquet writer in 1.0.

The files are Arrow streams, so use the stream readers. In Polars:

```python
import polars as pl

effects = pl.read_ipc_stream("out/effects.arrow")
print(effects.filter(pl.col("sign_share") > 0.95).select("outcome", "mean", "lo", "hi"))
```

In DuckDB:

```sql
INSTALL arrow FROM community;
LOAD arrow;
SELECT outcome, mean, lo, hi FROM read_arrow('out/effects.arrow') WHERE sign_share > 0.95;
```

More examples are in [`docs/workbench-arrow.md`](https://github.com/animal-spirits/ceteris/blob/main/docs/workbench-arrow.md).

## A run's series

`ceteris run --pack DIR --ticks N --out OUT --history` also writes the per-tick series of the
run, as Arrow with zstd compression, or as CSV with `--history-format csv`;
`--history-every N` keeps every Nth tick. `ceteris export --pack DIR --out OUT` writes the
uncalibrated data state of the 2000 world that calibration starts from.
