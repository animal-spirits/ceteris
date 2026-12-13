# RFC 0489. Mortality for pack countries without WPP rows or without adults

Status: accepted
Date: 2026-12-13
Design sections: 6.1, 6.2; specs/pop/SPEC.md State components; ADRs 0718, 0723, 0728
Release: 1.0, P4 (#949)

## Summary

`econ_mortality` (ADRs 0718, 0723) fits each pack country's Brass line on its WPP 2000 life
tables and sets a level per education from its cohorts aged 15 and over. Two cases have no rule,
the same two RFC 0487 met for cohorts. A pack economy WPP does not list (ATC, CYN, SOL and the
other territories) has no life table of its own. And a country can have no persons aged 15 and
over (a territory with no pack persons gets zero cohorts under ADR 0728), so the education levels
have no weights. The full build stops on either.

## Decisions

### D1. Which life tables does a pack country without its own take?

Options:

- A. The tables of the WPP rows its cohorts use (ADR 0728): its own, else its sovereign's.
- B. The World standard.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13. Mortality
then follows the same source as the people it applies to; the territory shares the sovereign's
mortality as it shares its age and sex structure, an approximation (marked) for territories only.

### D2. What row does a country with no persons aged 15 and over get?

Options:

- A. The row of the country whose WPP rows it uses, where that country has adults; else the
  World standard's own line (slope 1, level 0 at every education, e100 the standard's).
- B. Stop the build.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13. The row
applies to no one at the start; it only has to be defined for persons who arrive later, and the
sovereign's is the closest evidence.

## Spec changes

`specs/pop/SPEC.md` State components, Brass slope beta and level alpha: the source names D1 and
D2.

## Code changes

The econ build takes each country's life tables from the parts of the country whose WPP rows its
cohorts use (`cohorts::Wpp::via`) and gives a country without adults that country's row, else
`mortality::standard_row`.

## Tests

`tests/mortality.rs`: the standard's own row has slope 1 and level 0, and a country without adults
is reported, not fitted.
