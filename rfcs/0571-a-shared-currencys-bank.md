# RFC 0571. A shared currency's bank: its largest country's, reading the whole area

Status: accepted
Date: 2026-12-24
Design sections: 9.2; money SPEC (State components, Policy rule); amends ADR 0676
Release: 1.0, P5a gate item 2 (#1433, #1188)
Research: [Which country's bank sets a shared currency's rate, and what it reads](../docs/research/shared-currency-bank-2026-12-24.md)

## Summary

A currency's rate is set by the first of its countries by index, on that country's own prices and
output. RFC 0472 D7 kept that rule and left the choice to #947; RFC 0473 took each bank's
parameters from the pack and did not revisit it. On the full pack the first dollar country is
American Samoa, so a United States shock moved no exchange rate, and the dollar's rate answered
American Samoa's inflation. This RFC picks the bank (D1) and what it reads (D2).

## Decisions

### D1. Which country's bank sets a shared currency's rate?

Options:

- A. The first by index, as now: American Samoa for the dollar on the full pack, Austria for the
  euro on the CI pack.
- B. The largest by base nominal GDP, the lowest index on a tie: the rule that already picks the
  numeraire. It gives the issuer wherever one country issues the currency (USA, AUS, GBR, NZL, DNK),
  and a member that stands for the union where a union does. When it leaves for another
  currency the largest country left takes over (ADR 0676's succession, by size instead of index).
- C. An issuer column in `currencies.toml`: names the issuer directly, needs a new field in the pack
  for each origin year, and has no country to name for the ECB, the BCEAO, the BEAC or the ECCB.

Recommendation: B, because it uses data the run already has, agrees with the numeraire's rule and
is right for every currency one country issues. With D2 the choice decides only which country a
rate shock names.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0965

A rate shock on a country whose bank pegs to or follows another is refused with
`EditError::FollowsRate`: it moved nothing, and nothing said so.

### D2. What does the bank read?

Options:

- A. Its own country's price level, output and potential, as now. For the euro that is Germany's.
- B. The currency area's: the consumption-weighted price level of all its cells, and the sums of its
  countries' real value added and potential. The ECB defines price stability on the euro area's
  HICP and decides on "developments in the euro area as a whole"; `econ_monetary` already holds the
  euro area's r* and target. A currency with one country reads what it reads today.

Recommendation: B, because it is what a union's bank does, and the area's figures are close to the
issuer's where one country dominates. At a union entry the area's membership changes: each bank's
remembered price levels and base output are rescaled by the ratio of the area's current value on
the new membership to that on the old, so the next step reads no inflation or growth from the
change, as ADR 0675 does for the area's price index.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0966

## Consequences

- The three sections are off by default and no golden switches them on: no golden moves.
- Full-pack runs of P5a gate item 2 made before this are void for the exchange rate. The gate is run
  again on the full pack with RFC 0451's criteria, windows and members unchanged.
- ADR 0770 stands: the effective rate does not depend on the numeraire. The miss it left to #1433 was
  the shocked bank, not the measure.

## Spec changes

- money SPEC, State components: the currency's bank (ADR 0965).
- money SPEC, Policy rule: what a bank observes, and the entry's rescaling (ADR 0966).
- money SPEC, Exchange rates and tests: succession by size; the two tests.
