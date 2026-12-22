# RFC 0550. General sales taxes in the VAT instrument

Status: accepted
Date: 2026-12-22
Design sections: 9.6, 16; `specs/money/SPEC.md` (Pack tables; Fiscal start); amends ADRs 0884 and 0886
Release: 1.0, P5a (#1668; follow-up of RFC 0545 D4)
Research: [General sales taxes and the VAT instrument](../docs/research/general-sales-taxes-2026-12-22.md)

## Summary

9.6 names the instrument "VAT and sales taxes", but ADR 0886 fills it from Revenue Statistics
code 5111 (VAT) only, so single-stage sales taxes (5112) and cumulative turnover taxes (5113) sit
in `other_revenue`, which no rate moves. The United States, India and Malaysia then start with a
VAT instrument of zero receipts, and Canada's provincial sales taxes (about 1.7 percent of GDP in
2000 beside 3.2 for the GST) are out of reach of any rate edit. Moving them in naively breaks ADR
0884: inverted at the 7 percent GST rate, Canada's kappa would be about 1.35, clamped to 1, and
`kappa_adm` would carry that to its income, payroll and excise instruments. The study fixed a
criterion first (the whole OECD heading 5110 in or out for a stated reason, kappa the VAT's own
C-efficiency where a rate is published, the 2000 revenue met exactly, cleared sources only). One
option passes: the instrument holds 5110, kappa is inverted on the VAT part at the VAT rate, and
the sales and turnover taxes enter tau as an effective addition on the same base. No code or pack
data change here; the builder is #1683.

The issue's side question, whether combined rows weight `informality` by GDP or employment, needs
no decision: since ADR 0902 informality is a share of GDP, and the GDP-weighted mean (ADR 0891) is
its exact combined ratio.

## Decisions

### D1. Which revenue codes does the VAT-and-sales instrument hold?

Options:

- A. Global Revenue Statistics 5110, general taxes on goods and services: VAT (5111), sales taxes
  (5112) and turnover and other general taxes (5113), with a new `econ_revenue` column
  `unrated_revenue` holding 5112 plus 5113 for instrument 2 (0 for every other instrument, and on
  WDI-split and donor rows, which carry no code detail); the WDI step's donor proportion for the
  instrument is the donor's 5110 share of 5100; `rate_published` holds only where the country's
  own 5111 is above zero. A combined row's `unrated_revenue` is, over the combined GDP, the
  members' own `unrated_revenue` plus the whole instrument revenue of each member without a
  published rate (a new `pack subset` rule `unrated_unless:rate_published`), so the combined
  statutory rate (ADR 0893, the mean over members that publish one) prices only those members'
  VAT receipts; with no member publishing, the row has no published rate and the column is unused.
- B. 5111 only (ADR 0886 as it stands): the instrument 9.6 names excludes half of itself, and the
  US, India and Malaysia hold their consumption tax where no rate moves it.
- C. A ninth instrument for 5112 and 5113: the same base (pop spending) and the same pricing as
  instrument 2, at the cost of a new key in every fiscal table and the policy surface.

Recommendation: A, because 5110 is the OECD's own heading for the general consumption taxes and
9.6's instrument, the column keeps the code detail D2 needs, every value comes from the table ADR
0886 already reads, and a VAT rate published for a country with no VAT receipts in 2000 has no
base to price.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0904

### D2. How are tau and kappa set when the instrument holds VAT and sales or turnover taxes?

Options:

- A. kappa from the VAT part, the rest as effective tau: with `U*` the table's `unrated_revenue`
  times GDP per tick and a published VAT rate `t`, `kappa = (R* - U*) / (t (1 - informality) B)`,
  clamped to 1 as ADR 0884 does, and the instrument's tau is `R* / (kappa (1 - informality) B)`:
  `t` plus the sales and turnover taxes' effective rate `U* / (kappa (1 - informality) B)` on the
  same base where kappa is not clamped, and also the VAT receipts above `t` on the formal base
  where it is (the effective tau ADR 0884's clamp already gives);
  `kappa_adm` is this kappa. With `R* - U* <= 0` the published rate is logged unused and the
  instrument takes the effective path (`kappa_adm`, ADR 0894's rule). Without a published rate the
  instrument is on ADR 0884's effective path and `U*` changes nothing.
- B. Invert the whole of 5110 at the VAT rate: Canada's kappa about 1.35, clamped, and every
  country with a sales tax beside a VAT reports its administration as collecting everything due.
- C. The effective path wherever `U*` is above zero: the VAT's own efficiency is discarded where
  it is measured, and Canada's `kappa_adm` becomes its corporate kappa.

Recommendation: A, because C-efficiency is defined on the VAT and its standard rate (Keen 2013;
the OECD's VAT revenue ratio), so kappa and `kappa_adm` keep the meaning ADR 0884 gives them, the
instrument's 2000 revenue is still met exactly, and a rate edit moves the statutory part the way
a VAT change is costed while the sales taxes stay in the instrument's revenue.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0905

## Earlier decisions this touches

- ADR 0886: instrument 2 reads 5110 with `unrated_revenue`, and the WDI split uses 5110 (D1).
- ADR 0884: the VAT kappa is inverted on the rated part, tau holds the rest (D2).
- ADR 0894: kept; a published rate with no VAT receipts is one more case of its effective path.
- ADR 0891 and ADR 0893: kept; `unrated_revenue` is a share of GDP, combined over members as D1 says,
  and so is `informality` (ADR 0902).

## Shortcuts that stay

- The instrument's base is pop spending, so a sales tax's share on business inputs (about 41
  percent in the US) is priced as if it fell on consumption (#1684).

## Follow-ups

- Builder (#1683, after #949): D1's column, mapping and WDI proportion; D2 at section load.
- Business inputs in a sales tax's base (#1684).
- Fiscal-year reporters whose labelled 2000 ends after the origin, Australia's GST among them
  (#1685).

## Spec changes

- 9.6: the instrument's codes and the inversion on the VAT part (ADRs 0904, 0905).
- `specs/money/SPEC.md`, Pack tables: the `unrated_revenue` column, the combining rule and the
  revenue codes (ADR 0904); Fiscal start: the inversion (ADR 0905).
