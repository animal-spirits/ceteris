# RFC 0687. How long booms last is estimated for a region

Status: accepted
Date: 2026-12-29
Design sections: 13.1; amends RFC 0391 D1 (ADR 0463)
Release: 1.0, P9 (#779, #848)
Research: none of its own; the measurement is below

## Summary

The runs of the forecasts get two shocks per country, one to productivity and one to what governments buy, each an AR(1) whose persistence and size come from the yearly data of 2000 to 2010 (ADR 0463). Eleven years with a fitted trend say very little about persistence. This RFC changes how it is estimated, before anyone has run the estimate on the data.

In made-up series of eleven years, least squares finds in the middle:

| Persistence a year | 0 | 0.2 | 0.4 | 0.6 | 0.8 |
|---|---|---|---|---|---|
| Least squares, median | -0.21 | -0.08 | 0.04 | 0.14 | 0.22 |

At 0.6, a tenth of the series give less than -0.28 and a tenth more than 0.50. As ADR 0463 stands, a country at 0.6 would get shocks that fade by half in about four months, where its own take sixteen. One whose estimate is below 0 has no monthly process at all.

## Decisions

### D1. How is the persistence estimated?

- A. As ADR 0463 says: least squares for each country.
- B. Least squares for each country, corrected to the persistence at which half of the made-up estimates are lower (the median-unbiased estimator of Andrews 1993).
- C. One persistence for a region: the median of its countries' least-squares estimates, drawn toward the world's as if the world counted for 30 countries, then corrected as in B.
- D. One persistence for the world, corrected as in B.

Measured on 300 made-up worlds of seven regions with 2 to 45 countries. Root mean square error of the persistence, and of the log of the long-run spread that follows from it:

| Countries' persistence: mean, spread between and within regions | Region alone | World (D) | C |
|---|---|---|---|
| 0.60, 0.10, 0.10 | 0.18, 0.41 | 0.15, 0.37 | 0.14, 0.37 |
| 0.60, 0.20, 0.10 | 0.18, 0.44 | 0.21, 0.47 | 0.16, 0.43 |
| 0.75, 0.10, 0.10 | 0.18, 0.51 | 0.15, 0.48 | 0.15, 0.48 |
| 0.60, none, 0.15 | 0.22, 0.44 | 0.16, 0.39 | 0.17, 0.39 |

For thirty countries around 0.6 (spread 0.15) A misses the persistence by 0.47, B by 0.37 and the region's median by 0.21.

Recommendation: C. It is best or within 0.01 of the best in all four.

### D2. How is the size of the shocks estimated?

- A. Each country's own, from what is left after its region's persistence, divided by the share of the true variance that the same estimator finds in made-up series at that persistence.
- B. The region's too.

Recommendation: A. A country's own size is found within about 30%, whatever is done about the persistence. The region's would hide how countries differ.

### D3. Is there an upper limit?

- A. 0.92 a year, which is 0.979 a quarter, the persistence of productivity in King and Rebelo (1999).
- B. None. The estimates of eleven years then reach 1 for many regions by chance, and a shock would never fade.

Recommendation: A.

Decision: C of D1, A of D2 and D3, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-29.
Row: ADR 1237

## Tests

- `cycle_estimates.rs` in `ceteris-pack` holds the estimate. On made-up worlds it finds the persistence and the sizes that made them, where least squares is more than 0.3 too low.
- The month's process keeps the long-run spread of the year's and the tie between two years' ends.
- The same file, run on the owner's machine with PWT 11 and the WDI, prints each country's two processes. #848 then takes them to the spike of RFC 0391 D4, whose criteria don't change.

## Consequences

- No result moves: no run has these shocks yet.
- `scripts/fetch_table_sources.py` also fetches the WDI series of real government consumption (NE.CON.GOVT.KD). Its licence is checked on its metadata page before a pack uses it.

## References

- Andrews, D. W. K. (1993). Exactly median-unbiased estimation of first order autoregressive/unit root models. Econometrica 61(1).
- King, R. G. and Rebelo, S. T. (1999). Resuscitating real business cycles. Handbook of Macroeconomics 1B, chapter 14.
