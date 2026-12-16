# RFC 0487. Cohorts for pack countries without WPP rows, and provinces without persons

Status: accepted
Date: 2026-12-13
Design sections: 6.1, 6.3; specs/pop/SPEC.md State components; ADRs 0717, 0724, 0727
Release: 1.0, P4 (#949)

## Summary

`econ_cohorts` (ADR 0717) scales each pack country's structure to UN WPP 2000 by sex and band,
then splits each country cell over its provinces by the econ pops. Two cases have no rule. The
pack keeps economies that WPP does not list: Natural Earth's own codes such as ATC, CYN, SOL and
the other territories in `currencies.toml`, whose people WPP counts in a sovereign's rows. And a
country can have WPP persons but no persons in its provinces (WorldPop finds none), so the
province split has nothing to weigh by. The full build stops on either. This RFC fixes both.

## Decisions

### D1. Which WPP rows does a pack country without its own take?

Options:

- A. Its sovereign's rows, shared. The countries on one set of rows (the sovereign and its
  territories without rows) split each sex and band cell by their persons in the pack, largest
  remainder, so the rows' total is kept exactly. Where none of them has persons, the rows' own
  country keeps the cell. A country with neither rows nor a sovereign with rows is zero if it
  has no persons, else the build stops.
- B. The sovereign's structure scaled to the country's own pack persons. Counts the people twice,
  once in the sovereign's WPP total and once on the territory.
- C. Zero for every such country. Keeps WPP's totals but leaves inhabited economies (CYN, SOL)
  with no people while the econ pops give them some.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13. WPP's
world total is kept, no one is counted twice, and each economy's people follow the pack's own
persons, as the province split already does. The economy shares the sovereign's age and sex
structure, an approximation (marked) that matters only for territories.

### D2. How does a country cell split over provinces with no persons?

Options:

- A. Evenly over the country's provinces, by largest remainder.
- B. Stop the build.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13. The cell
total is WPP's and has to be placed; with no weights, even shares are the neutral choice.
WorldPop missing a country is a data gap, not a reason to drop its people.

## Spec changes

`specs/pop/SPEC.md` State components, cohort count N: the source names D1's sharing and D2's
even split, and spells out P2's donor rule (same World Bank region, closest log GDP per person;
every candidate where none is in the region), as the review of RFC 0486 asked (wording, ADR 0727
unchanged).

## Code changes

`econ::cohorts::wpp_totals` builds each country's WPP persons by D1; `cohorts::provinces` splits
evenly by D2; the build report lists the countries on a sovereign's rows. The WPP reader rejects
a count that is not finite or is negative.

## Tests

`tests/cohorts.rs`: a territory shares its sovereign's rows by persons with the total kept, a
territory with no persons gets zero, rows with no persons stay with their country, a country with
neither rows nor a sovereign's but with persons is an error; a country with no persons splits
evenly; the reader rejects nan, negative and infinite counts.
