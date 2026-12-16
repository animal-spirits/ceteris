# RFC 0491. Fertility for merged pack countries and countries without women 15 to 49

Status: accepted
Date: 2026-12-13
Design sections: 6.2; specs/pop/SPEC.md State components and pack tables; ADRs 0719, 0728, 0735
Release: 1.0, P4 (#949)

## Summary

`econ_fertility` (ADR 0719) splits a country's WPP 2000 TFR by education and shifts its mean age
at childbearing, both recentred on WPP's national values over the country's women aged 15 to 49.
Three points have no rule. A pack country whose cohorts come from several WPP locations
(`read::people::parts`) has several TFR and MAC values. A country with no women aged 15 to 49
(a territory with zero cohorts under ADR 0728) has no weights to recentre on. And the pack
table spec says notes mark the tertiary ratio and the offsets as estimates, but a pack table
carries no schema metadata beyond `pack_format`.

## Decisions

### D1. How do the WPP locations of a merged pack country combine?

Options:

- A. TFR the mean of the parts' TFR weighted by their WPP women aged 15 to 49; mean age the mean
  of the parts' MAC weighted by their births (women times TFR).
- B. The largest part's values.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13. A
period TFR summed over a merged population is the women-weighted mean of its parts' TFR to
first order, and the mean age of the merged births is the births-weighted mean of the parts'.

### D2. What row does a country with no women aged 15 to 49 get?

Options:

- A. The row of the country whose WPP rows it uses, where that country has women 15 to 49;
  else the World row: WPP's World 2000 TFR and MAC, recentred over every pack country's women.
- B. Stop the build.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13. As for
mortality (ADR 0735), the row applies to no one at the start and only has to be defined for
women who arrive later; the sovereign's is the closest evidence.

### D3. How does the table mark its estimates?

Options:

- A. Two Boolean columns: `tfr_estimated` (true for tertiary, whose ratio is secondary's) and
  `mu_estimated` (true for every row, the offsets being estimates).
- B. Schema metadata, which the pack table writer refuses (only `pack_format`).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13. The
`econ_headship` fallback flag is a column the same way. The columns of `econ_fertility.arrow`
are `country, edu, tfr, mu, tfr_estimated, mu_estimated`.

## Spec changes

`specs/pop/SPEC.md`: the fertility rows of State components name D1 and D2, and the pack table
row of `econ_fertility.arrow` names D3's columns.

## Code changes

`econ::fertility` combines a merged country's parts by D1, gives a country without women 15 to
49 the row D2 names, and writes the flags of D3. The build fails if the WPP file has no World
row.

## Tests

`tests/fertility.rs`: a merged country averages its parts by D1 and a single part passes
through bit-exact; the fallback order of D2; the columns and flags of D3.
