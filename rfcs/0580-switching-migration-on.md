# RFC 0580. Switching migration on: costs from the flows, and moves inside countries

Status: accepted
Date: 2026-12-24
Design sections: 6.5, 10.6; pop SPEC (Migration, Pack tables, Parameters); register P16, P17, P170
Release: 1.0, P4 (#730)
Research: papers and tables under Sources read

## Summary

System 227 moves persons between provinces by a logit on expected wages less moving costs. No run
could switch it on: its costs, dispersion and discount factor had no values, and nothing said how
many people move between the provinces of a country. This RFC gives each a value from data and adds
`section.migration`, which needs `section.population` and the pack's `econ_migrants` (RFC 0579).

## Decisions

### D1. How are the moving costs set?

Options:

- A. Invert them. At the switch, with the wages of that month, the costs are the ones that make the
  month's expected movers equal the table's, and the starting values `V` are the fixed point of the
  recursion at those costs and wages. With `s_od` the monthly share of origin o moving to d and
  `u = ln w`: `V_o = (u_o - nu ln s_oo) / (1 - beta)`,
  `m_od = beta (V_d - V_o) - nu ln(s_od / s_oo)`. Both are closed forms.
- B. The distance and border form of the pop SPEC, `c_d ln(1 + d / d_0) + c_b`, fitted by PPML.
  Three numbers for 200 countries miss most pairs, and every miss is a jump in the first months of
  a run that has nothing to do with what the player did.
- C. Values starting at zero. They take 1 / (1 - beta) months, 25 years, to settle, and the flows
  drift all the while.

Recommendation: A. It is the calibration Caliendo, Dvorkin and Parro's method assumes (their
counterfactuals start from the observed flows), and any later change of a flow then comes from a
change of wages. A move nobody made in the data stays impossible, as it does in theirs.
`MovingCost` and its three free coefficients are deleted.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0989

### D2. How strongly do people respond to wages?

The model has two numbers: the discount factor `beta` and the dispersion of tastes `nu`. If wages
rise for good by 1% in a destination, arrivals rise by `beta (1 - beta^T) / ((1 - beta) nu)` percent
after T months.

Options:

- A. `beta = 0.99^(1/3)` a month, Caliendo, Dvorkin and Parro's 0.99 a quarter, and `nu` such that
  the regression Ortega and Peri (2013) run gives their result on the model. They regress the log
  of yearly flows into 15 countries, 1980 to 2006, on last year's log income per person in the
  destination with destination and origin-year effects, and find 0.76. Relative incomes across
  countries are close to a random walk, and on one the model's slope is 77.51 / nu, so
  nu = 102.0.
- B. Caliendo, Dvorkin and Parro's own nu for moves between US states, 5.34 a quarter, 16.1 a month
  at the same long-run response. It answers a lasting 1% with 18.5% more movers in the long run. A
  country whose wages grow half again as much as another's would then see the flow change by a
  factor of over 1,000. Ortega and Peri's five-year data give 0.41 and their long differences 0.71,
  so the measured response does not grow with the horizon in that way.
- C. Two values of `nu`, inside and between countries. A nested logit, more state and a second
  estimate; no measured difference asks for it yet.

Recommendation: A. The model then answers a lasting 1% with 0.12% after one year, 0.53% after five,
0.97% after ten and 2.9% in the end. Kennan and Walker (2011) also find adjustment inside the United
States gradual, largely done in ten years. One result is faster: Bertoli and Fernandez-Huertas Moraga
(2013) find that 1% more income in the origin cuts arrivals in Spain by 3.1% after a year, over the
immigration boom of 1997 to 2009. That is one destination in one boom, and the 15 countries over 27
years are the better guide for a world.
Everybody reconsiders each month (`mu_move` = 1), since the shares are of all persons.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0990

### D3. How many people move inside a country?

Options:

- A. Census shares brought to the pack's provinces by Courgeau's law. A census asks where a person
  lived five years before; the share that lived in another zone is `k ln(n^2)` for a division into
  n zones, and `k` does not depend on the division. Bell and Muhidin (2009, Table 4) give the
  shares of 19 countries at up to four divisions each; `k` is their least-squares line through the
  origin. Other countries take their donor's `k` (same World Bank region, closest income), flagged.
  A country's moves are a fifth of its share a year, the same definition as the flows between
  countries, held in `econ_migrants` as the row with the country at both ends. Between two provinces
  they go in proportion to both populations over distance to the power 1.35, the middle of the 0.9
  to 1.8 that Stillwell and others (2016) find across countries. Nobody gains or loses on net at the
  start.
- B. No moves inside countries. The largest part of migration, 740 million people against 200
  million abroad by Bell and Muhidin's count, would be missing.
- C. Province flow matrices from IPUMS. IPUMS International does not allow redistribution.

Recommendation: A. Net moves toward cities are not in it: the settlement classes (#732) carry
them, fitted on built-up area.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0991

### D4. Which destinations does a province consider?

A dense set is 4,600 destinations for each of 4,600 provinces.

Options:

- A. For moves inside the country the 40 strongest destinations, which carry the whole outflow. Of
  the destination countries, the origin country's 24 largest flows, and beside them each
  destination's 3 largest origins; the flows kept are scaled so that every destination admits its
  whole total. Between two countries, origins and destinations both take their share of their
  country's population, matched along the province order, so a pair of countries has fewer entries
  than provinces in both together.
- B. Every pair. Over 20 million entries.
- C. Only each country's largest province as a gateway. Arrivals would pile up in one province.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0992

### D5. Do admission caps bind at the start?

ADR 0109 caps a country's yearly admissions at its observed inflow and rations the rest. Its reason
was that a pure logit needs very high costs to match the flows, which would then misprice every
other response.

Options:

- A. No country starts capped. The inverted costs hold everything that kept people out in the data,
  policy included, so a cap at the same flow would count the barrier twice. In this logit the
  response to wages depends on `nu` alone and not on the level of the costs, so ADR 0109's reason
  does not apply, and Ortega and Peri measure 0.76 on real flows with the policies of the time in
  force. A cap stays what a scenario sets.
- B. Caps at the table's flows. Arrivals could fall but never rise: any month above the average is
  turned away, so every flow would drift down.

Recommendation: A. The diaspora weight P17 and the irregular share P170 act only under a cap and
stay zero until a cap is fitted. The share of each origin among a destination's migrants, which P17
weighs, is now that origin's stock over all of them; the code had `stock / (stock + 1)`, one for any
origin with a few dozen persons.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0993 (amends ADRs 0109 and 0988)

## Tests, fixed before the code

1. The provinces' movers add to every row of the table; inside a country each province gains what it
   loses.
2. The first month's shares give the table's movers, and one step of the recursion returns the
   starting values.
3. Ortega and Peri's regression on the model's flows gives 0.76.
4. On the CI pack, a year with the switch on brings every country its table's arrivals within 10%,
   and persons are conserved each tick.

## Not covered

Labour supply does not read the cohorts yet (#1293), so movers do not change wages. The first real
flows come with the pack's `econ_migrants` (#949, one fetch on the Mac).

## Spec changes

- Pop SPEC: Migration, Pack tables, Parameters. Section 6.5's note on `nu`. Register P16.
- `specs/SWITCHES.md`: `section.migration`.

## Sources read

- Caliendo, Dvorkin and Parro (2019), working paper: https://fraser.stlouisfed.org//docs/publications/frbsl_wp/2015-009.pdf
- Ortega and Peri (2013), working paper: https://www.nber.org/papers/w18322.pdf
- Bertoli and Fernandez-Huertas Moraga (2013), working paper: https://halshs.archives-ouvertes.fr/hal-01981681v1/file/bf_mrm.pdf
- Kennan and Walker (2011), working paper: https://www.nber.org/papers/w9585.pdf
- Bell and Muhidin (2009), CC BY 3.0 IGO: https://hdr.undp.org/system/files/documents/hdrp200930.pdf
- Stillwell and others (2016): https://eprints.whiterose.ac.uk/id/eprint/96816/3/Submission%20for%20Symplectic.pdf
