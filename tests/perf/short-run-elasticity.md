# Short-run trade elasticity (RFC 0435, ADRs 0586 to 0590, #200)

## CI pack

Run 2026-12-06 on main 7810bd8 with the `short_run_ci` test of this report's PR, Linux cloud host
(4 threads). Pack: `tests/fixtures/pack-ci` (31 countries and ROW, ROW without provinces),
calibrated at format 11 as `scripts/pack-ci.sh` does. K = 8 members per arm under CRN, register
priors; 1,984 tariff edits at month 24 (every pair and group among the 32 countries with
provinces, uniform on +-0.05, floored at 0); 4,673 observations at every horizon after the top-10
drop. 130 s per half-life tried. Report-only (ADR 0590).

**Fit: fails.** The model's one-year over ten-year ratio does not cross P198 = 0.3585 in the
bracket: 0.9998 at a half-life of 1 month, 0.4270 at 240 months (ADR 0589).

| h | BLP-N | model, half-life 1 | model, half-life 240 |
|---|---|---|---|
| 0 | 0.26 | 7.652 | 1.134 |
| 1 | 0.76 | 8.277 | 1.378 |
| 2 | 0.85 | 8.277 | 1.614 |
| 3 | 1.02 | 8.274 | 1.841 |
| 4 | 1.02 | 8.277 | 2.058 |
| 5 | 1.24 | 8.276 | 2.272 |
| 6 | 1.30 | 8.280 | 2.477 |
| 7 | 2.06 | 8.277 | 2.675 |
| 8 | 1.90 | 8.279 | 2.866 |
| 9 | 1.93 | 8.279 | 3.051 |
| 10 | 2.12 | 8.278 | 3.228 |

At a half-life of 1 month the response is the long-run level from the first year, 8.28, about
four times BLP-N's ten-year 2.12 (the model's level is theta, ADRs 0092, 0095). At 240 months,
where sourcing has moved little after ten years, the year of the change already reads 1.13: a
response that rho does not govern, about four times BLP-N's 0.26, holds the ratio above P198.
Which part of the model gives it (prices, the domestic and import margin, general equilibrium) is
not measured here (#1033). A K = 1 probe at 24 months read 0.4927.

15.7's free moment is not evaluated: there is no fitted rate. S12 stays off and P53 is unchanged
(ADR 0590). The full pack decides.

## Full pack

Run 2026-12-06 on main 2b546b1 (#200), Mac (Darwin arm64, 14 cores). Pack: run-d2a-967's pack,
econ tables rebuilt and recalibrated at 2b546b1; 242 countries, 108,112 tariff edits, K = 32
members per arm, 343,058 observations at every horizon. 1,745 s. Report-only (ADR 0590).

**Fit: fails.** The ratio is 1.0000 at a half-life of 1 month and 0.4383 at 240 months, against
P198 = 0.3585.

| h | BLP-N | model, half-life 1 | model, half-life 240 |
|---|---|---|---|
| 0 | 0.26 | 7.254 | 1.126 |
| 1 | 0.76 | 7.835 | 1.355 |
| 2 | 0.85 | 7.835 | 1.576 |
| 3 | 1.02 | 7.835 | 1.789 |
| 4 | 1.02 | 7.835 | 1.995 |
| 5 | 1.24 | 7.835 | 2.194 |
| 6 | 1.30 | 7.835 | 2.386 |
| 7 | 2.06 | 7.835 | 2.572 |
| 8 | 1.90 | 7.835 | 2.751 |
| 9 | 1.93 | 7.835 | 2.924 |
| 10 | 2.12 | 7.835 | 3.092 |

S12 stays off, and the one-year level at instant adjustment, 7.835, is filed against P01 (ADR
RRRR). This run predates RFC 0458's quantity weights (#1209); the full-pack fit on that code is
still to run (#1215). To repeat it, on the Mac with the calibrated full pack:

    CETERIS_PACK=<full pack> SHORT_RUN_K=32 cargo test --release -p ceteris-calibrate --test short_run_ci -- --nocapture
