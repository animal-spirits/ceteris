# RFC 0478. Class real wages for the settlement logit: a selection-adjusted premium by income

Status: accepted
Date: 2026-12-13
Design sections: 6.5, 17; specs/pop/SPEC.md D3; ADRs 0074, 0611
Release: 1.0, P5a (#1325)
Research: [Class real wages for the settlement logit](../docs/research/settlement-class-wages-2026-12-13.md)

## Summary

System 229 gives each province's one wage to all three settlement classes, so the wage term
cancels in the class logit and no wage moves a class (#1325). The urban wage gap is the main
reason people move to cities, so the logit should read a class real wage. No open source gives
class wages for every country in 2000, so the class wage is the province wage times a real
premium per class that falls with national income: city 0.405 and town 0.068 log points at low
income (Nakamura et al. 2023), scaled at middle and high income by the ILO's unexplained gaps.
The premium is a literature row fixed before the agglomeration term and congestion are fitted,
so the agglomeration term reads as an amenity residual and nothing is counted twice.

## Decisions

### D1. What makes class wages differ?

Options:

- A. A real premium per class by national income, from the literature.
- B. Class wages from the model's sector wages weighted by each class's sector mix.
- C. Drop the wage term from the class logit and the coupling register row.

Recommendation: A. B needs class sector mix in 2000, which exists only in microdata that cannot
ship, and the wage grid's sector wages differ only by skill mix, so B would not carry the gap the
literature measures. C leaves urbanization with no economic driver and puts the 2000 to 2010
urbanization of ADR 0611 on a free agglomeration term.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0698

### D2. Which premium: raw, deflated, or selection-adjusted?

Options:

- A. The raw nominal gap (city 0.809, town 0.203 in Nakamura et al. Table 5).
- B. The spatially deflated gap with no controls (0.659, 0.146).
- C. The deflated gap with demographic and education controls (0.405, 0.068).
- D. C plus employment controls (0.296, 0.028).

Recommendation: C. Persons in a class are alike, so the logit needs a mover's gain, not a
cross-section that includes sorting by skill (Young 2013; Hicks et al. 2017). C removes sorting
on observables and keeps the sector change through which moving pays. The city value is
close to Bryan, Chowdhury and Mobarak's experimental 0.36; Lagakos et al.'s mover gain (0.23)
averages towns and cities, so it lies between the two class values. D removes that sector channel. A and B count sorting as a wage.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0699

### D3. How does the premium move with income?

Options:

- A. One value per class for every country and year.
- B. A line in ln y fitted through the anchors and extrapolated.
- C. Piecewise linear in ln y between three anchors, flat outside, with the low-income anchor
  from D2 and the middle and high anchors scaled by the ILO's unexplained gaps (11/23, 7/23).

Recommendation: C. The gap falls with income in every source (ILO 23, 11, 7 points;
Gollin, Lagakos, Ma and Mandi 2025), so A overstates rich-country pull. B extrapolates past
the data. Anchors sit at 1,035, 3,602 and 12,535 USD of 2019 (the World Bank fiscal 2021
low-income ceiling, the high-income floor and their geometric midpoint, a convention). Income y
is the pack's GDP per capita in current USD near 2000 (WDI NY.GDP.MKTP.CD over SP.POP.TOTL, ADB
KIDB where WDI has none) times 1.4847 (US CPI-U, 2019 over 2000), times the country's real wage
index divided by its tick-0 value; the index is the person-weighted province wage over the
country price level. At fixed y the province wage cancels inside a province, since a raise
common to all classes should move nobody; the economy reaches 229 through y.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0700

### D4. How is the premium kept apart from the agglomeration term?

Options:

- A. Fix the premium in advance from wage data, then fit the agglomeration term, congestion
  (P167) and the moving costs to the 2000 class shares (GHS-SMOD) and to rural-to-urban flows,
  so the agglomeration term is the amenity residual.
- B. Fit the premium and the agglomeration term jointly to class shares.

Recommendation: A. The two terms have different data in quantitative spatial models: wages
identify productivity, and the population that real wages leave unexplained identifies
amenities (Allen and Arkolakis 2014; Ahlfeldt, Redding, Sturm and Wolf 2015). B cannot tell
them apart from shares alone and changes a literature row after seeing results. The
agglomeration term is zero in code today, so nothing calibrated moves.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0701

## Spec changes

- 6.5: settlement classes read a class real wage, the province wage times the class premium
  (ADR 0698).
- 17: new row P213, the class premium table and its anchors (ADRs 0699, 0700).
- specs/pop/SPEC.md D3: the class utility, the premium, y, the order of the fit and the
  shortcuts (ADRs 0698 to 0701); parameter table row P213.

## Shortcuts

1. One gradient for every country. Jordan, Palestine and Yemen show negative gaps in the ILO
   data; they get the common curve until a per-country table exists.
2. No class price level. The logit reads the real premium; a nominal class wage needs the price
   gaps of Nakamura et al. (0.15 city, 0.06 town) once another system reads class incomes.
3. The ILO gaps are nominal; the scaling assumes the price gap falls in proportion. The
   high-income city value, 0.123, is above the 0.05 to 0.10 of the rich-country fixed-effects
   work (Combes et al. 2010; De la Roca and Puga 2017); the P9 calibration report records it.

## Tests

1. With settlement on and income inside the interpolation range, raising one country's real
   wage index lowers its premium and moves class shares; a wage change common to a province's
   classes moves nothing at fixed y.
2. The premium equals the anchors at the anchor incomes, falls strictly between them, is flat
   outside them (equal premia at two incomes in a tail), and is continuous at the midpoint.
3. The coupling register row 16 test turns from inert to live.
4. Snapshot restore carries the tick-0 real wage index, bit-identical across runs and threads.

## Consequences

Urbanization gets its main economic driver, and the economy reaches settlement through income.
The class shares stay a fit of the agglomeration term and congestion, now on top of a fixed
wage premium, and that fit waits on the GHSL class split in the pack (#949).
