# RFC 0399. Free parameters of 1.0 to the cap: coverage and sovereign spreads from data

Status: accepted (identification and sources); the estimates land owner-side, the coverage
values with a reviewed golden move after the kernel freeze (#629)
Date: 2026-11-30
Design sections: 9.4, 15.2, 17.1; `specs/trade/SPEC.md`; ADRs 0022, 0043, 0447
Release: 1.0, before the P9 gate (#805, completeness audit)
Research: [Cutting 1.0 free parameters to the cap](../docs/research/free-dof-cut-2026-11-30.md)

## Summary

The register counts 72 free degrees of freedom in 1.0 against the cap of 60 (ADR 0447). #805
named the two largest rows: P02, merchant inventory coverage (10), and P21, the sovereign spread
function (7). Both have open estimating equations outside the simulation, so both become data
rows, as P05 is (direct structural estimation, 15.2, ADR 0022). The count falls to 55 and the
ceiling to the cap. #805 decided (2026-11-30, under Antonio's standing instruction of that day).

## Decisions

### D1. How is coverage P02 identified?

Options:

- A. Measured: s_g of each traded good is the mean 2000 to 2010 ratio of end-of-month
  inventories to monthly sales of US merchant wholesalers (Census Monthly Wholesale Trade
  Survey, seasonally adjusted, NAICS basis), inventories and sales summed over the kinds of
  business of the good before dividing: agriculture 4245; food 4244; light manufacturing 4232,
  4233, 4239, 4241, 4243; chemicals and metals 4235, 4246; machinery, electronics and vehicles
  4231, 4234, 4236, 4238. Goods the survey misses take EIA stocks over use for the same months:
  crude oil, gas and refined fuels, total petroleum stocks excluding the Strategic Petroleum
  Reserve over product supplied; coal and other mining, total coal stocks over consumption.
  Local goods 7 to 9 are 0 by construction (no merchants). One value per good for every
  country, as now.
- B. A perishability rule with one or two free parameters (#805's first idea): still free and
  needs a perishability scale of its own.
- C. Keep the judgement starts: 10 free dof, above every reading the survey gives.

Recommendation: A, because the parameter is a published ratio, both sources are public domain,
and it removes all ten elements.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by
evidence, accepted now); Antonio may override.
Row: ADR 0489

### D2. How is the sovereign spread function P21 identified?

Options:

- A. Estimated outside the simulation in two parts, both on open data. The default hazard on
  the function's arguments (debt to revenue, deficit, foreign-currency share, reserves,
  institutions, default history) is a logit of default onsets in the Bank of Canada and Bank of
  England Sovereign Default Database, 1990 to 2010 (onset: a year whose stock in default turns
  positive after a zero year; 2000 to 2010 alone holds too few onsets), covariates lagged one
  year from the series the pack already uses for those state variables. The term for a monetary
  union without a lender of last resort is the De Grauwe and Ji (2013) fixed-effects regression
  of 10-year spreads over the Bund, eurozone against stand-alone countries, re-run on OECD
  long-term rates 2000Q1 to 2010Q4. The spread is the expected loss, the hazard times one minus
  the recovery of P175's haircut source, which is 9.4's consistency rule.
- B. Lift coefficients from published EMBI regressions (Ferrucci 2003; Bellas, Papaioannou
  and Petrova 2010): none carries the spec's arguments together, so it mixes specifications;
  EMBI itself is not open.
- C. Keep calibrating in the simulation to spread distributions: 7 free dof.

Recommendation: A, because the hazard is the function 9.4 says the spread must equal, the events
and spreads are open, and the 2000 to 2010 spread distribution stays an untouched test (15).

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0490

### D3. The count and the ceiling

Options:

- A. The register moves P02 and P21 to data now, the count to 55 and the ceiling to the cap
  of 60 (the check requires the ceiling to equal the cap once the count is within it). The
  ablation route of #805 is not taken; it stays available.
- B. Reclassify each row when its estimate lands: the ceiling stays at 72 until then, though
  the identification is already fixed.

Recommendation: A, because a row's kind is its identification, which this RFC settles.

Decision: A, recommended, under the standing instruction; Antonio may override.
Row: ADR 0491

## Spec changes

- 17.1 P02, P21: kind data, dof 0, identification as D1 and D2; Count: 55 (cap 60, ceiling 60).
- 15.2 Direct structural estimation: adds P02 and P21.
- 9.4: the function's coefficients are estimated outside the simulation (D2).
- `specs/trade/SPEC.md` P02: data, with the D1 rule.
- `crates/ceteris-pack/config/sources.toml`: Census Monthly Wholesale Trade Survey, BoC-BoE
  Sovereign Default Database; EIA and OECD roles extended.

## Consequences

- The coverage values fall for every good with a reading (agriculture about 1 month against 3,
  food about 0.6 against 2 at the 2007 reading), so the order and price responses change: a
  reviewed golden move after #629, with V1 rerun.
- The fits need the Census, EIA, Bank of Canada and OECD files, fetched owner-side (the egress
  proxy refuses those hosts), and the covariate series checked for open licences.
- A hazard coefficient whose estimate is not significant still enters at its estimate; changing
  the specification after seeing the fit is an RFC.

## References

- Bellas, D., Papaioannou, M. G. and Petrova, I. (2010). IMF WP/10/281.
- De Grauwe, P. and Ji, Y. (2013). Self-fulfilling crises in the Eurozone: an empirical test.
  Journal of International Money and Finance 34.
- Eaton, J. and Gersovitz, M. (1981). Debt with potential repudiation. Review of Economic
  Studies 48(2).
- Ferrucci, G. (2003). Bank of England WP 205.
