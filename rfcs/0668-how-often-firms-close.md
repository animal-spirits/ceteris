# RFC 0668. How often firms close: one rate, checked against Canada's record

Status: accepted
Date: 2026-12-28
Design sections: 7.4, 15.7, 17.1 (P219)
Release: 1.0, P5a (#535)
Research: none of its own; the source is read below

## Summary

With `section.entry_exit` on, 2.5% of an enterprise's firms close in a quarter whatever they earn, and at rest as many start (P219, ADR 1027). The section was not to be a default before these rates are matched to the Business Dynamics Statistics of the United States (RFC 0590, shortcut 4), a table that only the owner's machine can fetch. Statistics Canada has published the same figures for 2000 to 2008 by industry, so the check can be made now.

## Decision

### D1. Does P219 differ between industries?

What the record says: in Canada's business sector 10.8% of the firms with employees were new in a year and 9.0% closed within it, on average over 2000 to 2008 (Ciobanu and Wang 2012, Table 1). Firms that opened and closed in the same year are left out.

| Industry | New, % a year | Closed, % a year |
|---|---|---|
| Agriculture | 8.4 | 9.3 |
| Mining | 13.1 | 8.7 |
| Utilities | 11.6 | 10.4 |
| Construction | 12.1 | 8.5 |
| Manufacturing, durable goods | 7.3 | 6.9 |
| Manufacturing, other goods | 6.6 | 8.1 |
| All goods | 10.0 | 8.4 |
| All services | 11.2 | 9.2 |
| All | 10.8 | 9.0 |

The model at rest, counted the same way: 9.6% new and 9.6% closed.

Options:

- A. One rate for all, as now. It lies between Canada's two, and goods and services as a whole lie within 1.6 points of it.
- B. A rate by industry, from the table. One country's order of industries for every country, and a new column in the pack. At rest nothing changes, since as many start as close. Only the speed at which firms come and go after a shock would.
- C. Wait for the statistics of the United States and Europe.

Recommendation: A. The bar was that the rate matches the record, and it does. B is worth its column once the tables of ADR 0495 give more than one country.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1199

The default of `section.entry_exit` goes to #1907, with the other sections that wait for the next approval of stored results. In 32 calm runs of 20 years no country swings more than its record with it, and the rate-shock score meets every criterion (#535, 28 December 2026).

## Spec changes

- 15.7: firm entry and exit rates are reported beside Canada's until the tables of ADR 0495 are in the pack.
- 17.1, P219: the source above.
- `specs/SWITCHES.md`.

## Tests

`entry_exit.rs`: at rest the share of firms that close in a year lies between Canada's two rates.

## Sources

- Ciobanu, O. and Wang, W. (2012), Firm Entry and Exit in Canada, 2000 to 2008, Economic Insights 4, Statistics Canada, Catalogue no. 11-626-X, Table 1. https://www150.statcan.gc.ca/n1/pub/11-626-x/11-626-x2012004-eng.pdf
