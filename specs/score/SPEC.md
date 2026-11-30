# Score SPEC

Status: draft
Phase: P9 (Branch C1, first part; #246)
Design sections: [15.3, 15.4, 15.6, 15.7](../../spec/15-calibration-estimation-and-validation.md); RFC 0314 (held-out register and guard); plan `specs/p9/PLAN.md` Branch C

## Purpose

`ceteris-score` is the one library reader of the files of sources registered `use = "validation"`
and the home of the scoring metrics. It owns no simulation state, is never called by a run and
adds no kernel (ADR 0353 does not apply). No crate but `ceteris-cli` depends on it, so the pack
build and calibration cannot link a held-out reader (RFC 0314 D2, option C as the end state).
Scores are report-only until P9 (RFC 0314 D3): a miss is a row in the report, never an error.

Not here yet: real-time vintages per rolling origin (ADR 0052), the sealed 2019-2024 gate flag
and Monte Carlo standard errors (ADR 0107), benchmarks and the log score. Both ADRs are
proposed; their status RFC is P9 Branch 0 (#223).

## State components

None. A `Register` is read from `crates/ceteris-pack/config` (`sources.toml`,
`validation.toml`, `prereg.toml`).

## Equations

- **Open** (`heldout`). A file opens when its source has `use = "validation"`, the file is in
  `validation.toml` with a sha256, an H source has a `prereg.toml` entry with that sha256, and
  the cached copy's sha256 equals it. Only H scores are independent passes; R scores are
  cross-checks (research protocol, rule 5).
- **CRPS** (`metrics::crps`), fair ensemble form (Ferro 2014), `m >= 2` members `x`, value `y`:
  `mean_i |x_i - y| - sum_ij |x_i - x_j| / (2 m (m - 1))`, the pair sum taken over sorted
  members as `2 sum_i (2i - m + 1) x_(i)`.
- **Quantile**: linear between order statistics (Hyndman and Fan 1996, type 7). The central
  `level` band is the `(1 - level) / 2` and `(1 + level) / 2` quantiles.
- **Interval score** (Gneiting and Raftery 2007): `(u - l) + (2 / alpha) (l - y)^+ +
  (2 / alpha) (y - u)^+`, `alpha = 1 - level`. **Coverage**: share of values inside their band,
  bounds included.
- **PIT**: mid-rank, `(#{x < y} + #{x = y} / 2) / m`.
- **T0 checks** (RFC 0314 D3): per-country ratio model/data in `[1/1.5, 1.5]` for at least 70%
  of countries, with median, p10 and p90; Spearman on mid-ranks at least 0.7; log RMSE reported.

## System order

n/a: no systems.

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| One reader | No crate but `ceteris-cli` depends on `ceteris-score` | exact | `tests/heldout.rs` |
| Register | Every held-out file in `validation.toml` resolves; a pack source is refused | exact | `tests/heldout.rs` |
| Order-free | Metrics sort members before summing, so member order does not change a score | exact | construction |

## Parameters

None in the register. Tolerances are RFC 0314 D3's, also written in `prereg.toml`.

## Equilibrium nesting

n/a: no model equations.

## Test plan

Pass numbers fixed before the first run.

- `crps_of_a_uniform_ensemble_matches_the_closed_form`: 2000 grid members, within 1e-4.
- Quantile, interval score, coverage (90% band covers 0.9 within 0.01), PIT, ratio check at 70%,
  Spearman with ties, log RMSE: exact or within 1e-12 of hand values.
- Register: refusals for a non-validation source, an H file without pre-registration, a file
  outside `validation.toml`, a moved digest and a missing file; R is never independent; a miss
  renders as a row.

## Open questions

- Which benchmarks (random walk, AR(1), small VAR, IMF WEO, ViEWS) land in this crate and which
  run outside it (BeforeIT.jl is AGPL and never embedded).
