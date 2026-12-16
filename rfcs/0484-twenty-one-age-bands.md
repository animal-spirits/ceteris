# RFC 0484. Twenty-one age bands, the open band closed by life expectancy at 100

Status: accepted
Date: 2026-12-13
Design sections: 6.1, 6.2; specs/pop/SPEC.md State components, Ageing, Mortality, Pack tables; ADRs 0031, 0716, 0717, 0718
Release: 1.0, P4 (#1368, for #949)

## Summary

The pop SPEC says "a = 0..20 (0-4 to 95-99) plus a = 21 for 100 and over: 22 bands", and
`pop.rs` sets `N_AGE = 22`. Five-year bands 0-4 to 95-99 are 20 bands, so with 100 and over
the list has 21. Every 2000 source ends at 100 and over (WPP 2024 population and life tables,
the Wittgenstein reconstruction), so a 22nd band has no data. The Brass model also reads l at
`N_AGE + 1` edges (0 to 110) and treats the open band as a five-year band, where WPP gives l at
0 to 100 and life expectancy at 100. This RFC fixes the count at 21 and closes the open band
with the standard demographic rule, a death rate of one over life expectancy, and gives the
countries outside the reconstruction P2's donor in place of an M49 subregion.

## Decisions

### D1. How many age bands?

Options:

- A. 21: a = 0..19 the five-year bands 0-4 to 95-99, a = 20 the open band 100 and over. Ageing
  moves a fifth of a band a year for a < 20; band 20 is absorbing. With 4,594 provinces the
  cells are 4,594 x 21 x 2 x 4 = 771,792.
- B. 22: a = 20 for 100-104 and a = 21 for 105 and over, WPP's 100 and over split by a Kannisto
  extension of the 2000 life tables (Thatcher, Kannisto and Vaupel 1998), and l extended to 105
  and 110 the same way.
- C. 22 as now, band 21 kept and always empty.

Recommendation: A. It is the list the SPEC and the code comment already give, and it matches
every source band for band. B invents a split no source reports, for persons over 105, well
under one in ten thousand of the 2000 population (estimate). C carries a band that is never
filled and makes every per-band loop and the snapshot carry it.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0722

### D2. How does the open band's mortality close?

Options:

- A. The standard l_x^std is read at the 21 edges x = 0, 5, ..., 100. Bands 0 to 19 keep the
  Brass survival ratio l_{a+1} / l_a spread over 60 months. The open band's yearly death rate is
  m = 1 / e_100, so its monthly risk is 1 - exp(-1 / (12 e_100)), with e_100 the country's WPP
  2000 life expectancy at 100 by sex, the same at every education (`econ_mortality` gains
  `e100` by sex). It does not respond to alpha: a marked shortcut.
- B. As A with the World standard's e_100 for every country.
- C. A Kannisto model of mortality above 80 fitted to each Brass table, giving an e_100 that
  moves with alpha.

Recommendation: A. In a life table the open interval's rate is the inverse of its life
expectancy, since its person-years are l_x e_x and all l_x die in it (Preston, Heuveline and
Guillot 2001, Demography, ch. 3), and WPP publishes e_100 by country and sex. B drops the
national level WPP gives at no cost. C would make the band respond to alpha, but fits a second
model for a band that holds few persons and whose response the SPEC does not ask for; it can
replace A later without a format change beyond its parameters.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0723

### D3. Which shares do countries outside the reconstruction take?

ADR 0717 gives them their UN M49 subregion's population-weighted shares by sex, band and
education. The pack has no M49 subregion table, and P2 already imputes the same fact, a
country's education mix, by a donor rule (`econ/people.rs`: same World Bank region, closest
log GDP per person).

Options:

- A. The (sex, band, education) shares of P2's donor among the reconstruction's countries,
  scaled to the country's WPP 2000 counts by sex and band; amends ADR 0717's fallback.
- B. M49 subregion shares as ADR 0717 says, with a new M49 subregion source in the pack.

Recommendation: A. One imputation rule for one fact: the cohorts and `econ_pops` of a country
outside the reconstruction then rest on the same donor where P2 used one, and no new source
enters the pack. B adds a source and a second rule that can pick a different neighbour for the
same country.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0724

## Spec changes

- specs/pop/SPEC.md State components: 21 bands (a = 0..19 five-year, a = 20 100 and over).
- specs/pop/SPEC.md Ageing: a < 20 moves, band 20 absorbing.
- specs/pop/SPEC.md Mortality: the open band's rate 1 / e_100 (D2).
- specs/pop/SPEC.md Pack tables: `econ_cohorts` band 0..20; `econ_mortality` gains e100 by sex;
  the bounds read 771,792 cells; the cohort source's fallback is P2's donor (D3).
- specs/pop/SPEC.md Pack tables: `econ_mortality_standard` carries e at every edge (e at 100
  closes the open band).

## Code changes

- `pop.rs`: `N_AGE = 21`; `Brass.std_l` at `N_AGE` edges and `Brass.e100` by sex; the open
  band's monthly risk from e100; the snapshot encodes the new fields. Population is off in
  every run today, so no golden moves.

## Tests

- Ageing: band 19 feeds band 20, band 20 keeps its persons apart from deaths.
- The open band's monthly risk is 1 - exp(-1 / (12 e100)); a stationary open band fed a yearly
  inflow I holds I / (1 - exp(-1 / e100)) persons just after the ageing tick and its yearly
  deaths equal I (corrected by RFC 0488; the text compared deaths with l_100 / e_100).
- Snapshot round trip with the new fields.
