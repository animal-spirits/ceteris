# RFC 0581. Switching the settlement classes on: rural, town and city from satellite layers

Status: accepted
Date: 2026-12-24
Design sections: 6.5, 16; pop SPEC (D3, Pack tables, Parameters); register P167, P168, P215
Release: 1.0, P4 (#732, #1343, #949 table 10)
Research: [Class amenity](../docs/research/settlement-class-amenity-2026-12-13.md); sources and numbers below

## Summary

System 229 splits each province's persons into rural areas, towns and cities and moves them between
the three. No run could switch it on: the pack had no persons by class, and its dispersion, moving
costs and congestion had no values. This RFC builds the table, gives each parameter a value from
data, and adds `section.settlement`, which needs `section.migration`.

## Decisions

### D1. Which layers give the classes?

Options:

- A. The Joint Research Centre's GHS-SMOD R2023A over GHS-POP R2023A (CC BY 4.0), both on the same
  30 arc second grid, for 1995 and 2000. SMOD applies the Degree of Urbanisation, the definition the
  UN Statistical Commission endorsed for comparing countries: urban centres (code 30) are cities;
  suburban, semi-dense and dense urban clusters (21 to 23) are towns; the rest is rural.
- B. National urban shares from the UN's World Urbanization Prospects. Each country's own definition
  of urban, no towns and no provinces.

Recommendation: A, named already by ADRs 0703 and 0704.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0994

### D2. What does the pack hold?

Options:

- A. `econ_settlement`, by province and class: `persons`, the pack's population of the province in
  the layers' shares at the origin, and `persons_before`, the same population in the shares of five
  years before. The pack's own totals stay the one count of people. The CI subset sums both over
  the rest of world's members. Written where the four layers are cached.
- B. GHS-POP's own counts. A second population beside the one the pack scales to national totals.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0995

### D3. What change does the first year carry on?

ADR 0703 inverts the class amenity so that the first year continues the yearly change of 1995 to
2000. A straight line can take a small class below nobody.

Options:

- A. A class that lost share goes on losing it at the same rate a month, `(now / before)^(1/60)`, and
  the classes that gained take what it loses in proportion to their gains.
- B. The straight line, cut at zero.

Recommendation: A, because it needs no cut and equals the line for small changes. A class nobody
lives in stays empty; new cities inside a province without one are not in 1.0.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0996

### D4. How often do people move, and how strongly do wages pull?

ADR 0704 asks for symmetric moving costs fitted to gross flows between country and town, from a
series named before the fit.

Options:

- A. One cost for each country, the same for every move and both ways, at which the share of its
  people of towns and cities who move to the country in a year is the one censuses find, with the
  amenities inverted again at each trial. The shares: 0.59% in North America and Europe (US Census
  2000, 6.17 million people from metropolitan to other counties in five years); 0.64% in Latin
  America, the median of Brazil 2000, Panama 2000, Paraguay 2002 and Nicaragua 2005 (Rodriguez 2008,
  Table 9: 0.35, 0.55, 0.73 and 1.04%); 1.4% in Asia, the Middle East and North Africa and 3.4% in
  Africa south of the Sahara, the medians of 1960 to 2014 censuses in Bocquier, Menashe-Oren and Nie
  (2023). The choice reads the wage of the month, so its dispersion is the inverse of the income
  response migration uses, `nu` = 1 / 0.76.
- B. Three costs, one for each pair. The series tell only the country from towns and cities
  together, so the other two would be free.

Recommendation: A. The moves the other way follow: they are the return moves plus the province's net
change.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0997 (amends ADR 0704)

### D5. Congestion and slums

Options:

- A. P167 = 0.03 and housing at the start equal to the persons it holds. Congestion then costs a
  class 0.03% for each 1% it grows, inside the range Combes, Duranton and Gobillon (2019) find for the
  costs of French cities: 0.03 at 100,000 people to 0.08 for Paris, about half that where the city's
  area can grow, as a satellite-drawn city's does. Slums (P168) stay off, because no housing stock
  or supply is in the pack.
- B. P167 fitted with the costs, as ADR 0704 says. The amenities absorb the net flows and the cost
  the gross ones, so nothing is left to fit it to.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0998 (amends ADR 0704)

## Tests, fixed before the code

1. Pixels go to the class of their code and the province of their centre; grids that differ and codes
   that are no class are refused.
2. The first month's expected classes are D3's in provinces with one, two and three classes, and the
   share of urban people who return is the country's.
3. On the CI pack a year with the switch on continues the change before it within a quarter.
4. In the CI subset the rest of world adds its members' persons.

## Not covered

No system reads the classes yet: city wages, disease and housing follow with their own issues. The
layers are fetched once on the Mac (`scripts/fetch_table_sources.py`, #949); their sample type could
not be read from the cloud, so the raster reader takes the four types GDAL writes such layers in.

## Spec changes

- Pop SPEC: D3, Pack tables, Parameters. Register P167, P168, P215. Section 16's GHSL row.
- `specs/SWITCHES.md`: `section.settlement`.

## Sources read

- GHS-SMOD, codes and licence: https://registry.opendata.aws/ghs-smod/
- Bocquier, Menashe-Oren and Nie (2023), Demographic Research 48: https://www.demographic-research.org/volumes/vol48/24/48-24.pdf
- Rodriguez (2008), UN expert group on population distribution: https://www.un.org/development/desa/pd/sites/www.un.org.development.desa.pd/files/unpd_egm_200801_spatial_distribution_of_the_population_rodriguez.pdf
- US Census Bureau (2003), CENSR-9: https://www.census.gov/content/dam/Census/library/publications/2003/dec/censr-9.pdf
- Combes, Duranton and Gobillon (2019), working paper: https://halshs.archives-ouvertes.fr/halshs-01938356v1/file/2018-pierre-philippe-combes-the-cost-of-agglomeration-land-prices-in-cities.pdf
