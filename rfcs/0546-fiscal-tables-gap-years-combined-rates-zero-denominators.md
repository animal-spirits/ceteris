# RFC 0546. Fiscal tables: gap years, combined rates and zero denominators

Status: accepted
Date: 2026-12-22
Design sections: 9.6, 16; `specs/money/SPEC.md` (Pack tables, Equations: fiscal start); amends ADRs 0884, 0886, 0888, 0889 and 0891
Release: 1.0, P5a (#1666; follow-ups of #1664)
Research: [Fiscal pack tables: columns, sources and the values no table holds](../docs/research/fiscal-pack-tables-2026-12-22.md)

## Summary

Review of RFC 0545 (#1664, CodeRabbit; #1666) found three gaps that need a choice. ADR 0886 fills
a missing 2000 revenue year from the nearest year in 1998 to 2002, and ADR 0888 takes COFOG
groups from 2001 where 2000 lacks them, so years after the origin enter the origin's state,
against ADR 0812 (a gap is filled only from the latest year in the five before the origin, which
#1529 implements as `read::latest`). ADR 0891 combines every rate of a rest-of-world row by the
GDP-weighted mean, which does not keep interest over debt: debts of 10 and 90 at 2% and 10% bear
interest of 9.2, a rate of 9.2% on the combined 100, where the GDP-weighted mean of two equal
economies gives 6%; the same rule averages the published statutory rates with the zeros of
members that publish none. And ADR 0884's inversion and ADR 0889's interest rate divide by terms
that can be zero (a rate, a base, the formal share, the debt), so a country with no VAT, or
royalties with no mining, yields 0/0, which the clamp to 1 does not catch, and ADR 0884 lets
`kappa_adm` come from a donor whose own `kappa_adm` may be donated. This RFC decides the three.
The wording corrections of #1666's other two items are recorded at the end of RFC 0545.

## Decisions

### D1. Which years fill a gap in the fiscal tables?

Options:

- A. ADR 0812's window for every series the three tables read: the origin year's value where
  published, else the latest year from 1995 to 1999 (for an origin Y, Y - 5 to Y - 1;
  `read::latest`, #1529), the year recorded in `year`; a series with no value in the window
  takes the next fallback ADR 0886 or 0888 names (WDI group totals, then the donor; WDI health,
  education and defence, then the donor's ratio to GDP, `spending_imputed`). The end-1999 debt
  and the statutory rates in force on 1 January 2000 are dated inside the window already. COFOG
  groups (10.2 and 10.3 in 10, 01.7 in 01, 04.3 in 04): the country's share of the group in its
  division in the latest year from 1995 to 2000 that reports the group, applied to the origin
  year's division; else its donor's share (P2's rule, `econ::people::donor`, among countries that report
  the group in the window), `spending_imputed`; with no such country the build stops naming the
  group.
- B. A scoped exception to ADR 0812 for the fiscal tables, keeping 1998 to 2002 and groups from
  2001: Eurostat makes groups compulsory only from 2001, but a run then starts from data published
  for years after its origin, and at a later origin the exception reads years that origin's runs
  have not seen.
- C. Levels from the window, group shares from the nearest year either side: a smaller leak, but
  still a 2001 split taken as known in 2000.

Recommendation: A, because ADR 0812 and its code already govern every other pack series and no
run should read a year after its origin. What the window loses is small and confined: Revenue
Statistics carries annual data from 1965 (OECD members) and 1990 (regional editions), so a 2000
gap is rare and a 1995 to 1999 value is close; group shares inside a division move slowly; and
before P6 the split they set (pensions against other social transfers, interest out of general
services, fuel and energy out of infrastructure) matters only through general services and
infrastructure levels, since every category is paid as transfers by population (ADR 0361). The
builder counts the countries on each path and logs them (ADR 0862).

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0892

### D2. How do rates combine when rows are combined?

Options:

- A. Each rate by the weight of the stock or flow it prices, wherever the builder or `pack subset`
  combines members into one row (the CI fixture's rest of world; any pack country built from
  several source economies): `interest_rate` by a new rule `mean_by:debt`, weights the members'
  GDP times their `debt` (their debt levels), so the combined rate times the combined debt is the
  members' summed interest (9.2% in the example); with zero combined debt, the GDP-weighted mean of
  the members' rates (a rate no interest is charged on until debt is issued). `statutory_rate` by
  `mean_if:rate_published`: the GDP-weighted mean over members with a published rate, zero where
  none has one, `rate_published` by `any`. Shares of GDP keep the GDP-weighted `mean`, which is
  their combined ratio.
- B. The GDP-weighted mean for every rate (ADR 0891): the rest of world's interest is misstated by
  the spread of rates between low- and high-debt members, and its statutory rate is a mix of
  published rates and zeros that no member levies.
- C. Store interest as a share of GDP and divide at section load: the net-interest and donor
  fallbacks of ADR 0889 give a rate, not an amount, and the table would hold the rate twice.

Recommendation: A, because interest over debt is the quantity system 232 charges, a debt-weighted
mean is the unique combination that keeps it, the GDP-weighted mean stays exact for every column
that is a share of GDP, and a combined statutory rate should be a rate some member levies.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0893

### D3. What happens where a denominator is zero?

Options:

- A. Define each case; zero receipts stay finite, positive receipts with no base refuse:
  1. `R* = 0` for an inverted instrument (any of 0, 1, 2, 3, 5 and 6, including royalties with
     `R* = B = 0`): tau 0, kappa `kappa_adm` where the instrument takes it (1 if the country has
     none under rule 4), 1 for royalties; a published rate left unused is logged. The instrument
     raises nothing, and a later rate edit is costed at the country's efficiency.
  2. `R* > 0` with a published statutory rate of zero: the instrument takes the effective path
     (`kappa_adm`, effective tau), logged.
  3. `R* > 0` with `(1 - informality) B = 0`: the section refuses, naming the country, the
     instrument and the zero term.
  4. `kappa_adm` is the country's own VAT kappa where VAT is inverted against a published rate
     with `R* > 0`, else its own corporate kappa on the same terms, else the donor's (P2's rule)
     among countries with their own; never a donated value, so the result does not depend on the
     order countries are read. With no country to donate and an instrument that needs it, rule 1
     takes 1; any other need refuses the section.
  5. Interest rate (pack build): where the end-1999 gross debt is zero or missing, no ratio is
     taken; the country takes its donor's rate among countries with their own gross or net rate,
     `interest_imputed`. A zero opening debt then bears no interest at any rate.
- B. Replace a zero denominator by a small number or a NaN by zero: a data inconsistency (revenue
  with no base) passes silently and the run's revenue departs from the data without a record.
- C. Refuse on every zero denominator: a country with no VAT or sales tax in 2000, or no mining,
  would stop every run.

Recommendation: A, because a missing instrument is a fact of 2000 data (no VAT or general sales
tax in the Gulf states, no royalties without mining) that the run must hold as zero revenue,
revenue with no base is an error the builder or the run's bases made and must be named, and a
donor pool of measured values is how P2's rule is used elsewhere (ADR 0724).

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0894

## Earlier decisions this touches

- ADR 0812: applied to the fiscal tables (D1).
- ADR 0886: the nearest year in 1998 to 2002 is replaced by D1's window.
- ADR 0888: groups from 2001 are replaced by D1's window and the donor's group shares.
- ADR 0891: the rest of world's `interest_rate` and `statutory_rate` combine by D2's rules.
- ADR 0884: the zero cases and `kappa_adm`'s donor pool of D3.
- ADR 0889: the donor's rate also where the debt is zero or missing (D3).

## Follow-ups

- Builder (#949): D1's window and group shares; the subset rules `mean_by:<column>` and
  `mean_if:<flag>` in `crates/ceteris-pack/src/subset.rs`, with tests on the 9.2% example and on
  zero combined debt.
- Code (#1657, #1651): D3's cases at section load, each with a test (zero receipts finite, a
  refusal naming the zero term, a donor pool without donated values).

## Spec changes

- 9.6: the gap years (ADR 0892) and the zero cases of the inversion (ADR 0894).
- 16: the COFOG row's group years (ADR 0892).
- `specs/money/SPEC.md`, Pack tables: the window (ADR 0892), the combined rates (ADR 0893), the
  interest rate's donor where debt is zero (ADR 0894); Equations, fiscal start: the zero cases and
  `kappa_adm`'s donor pool (ADR 0894).
