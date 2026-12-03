# RFC 0413. The country-to-currency table and the currency switches

Status: accepted
Date: 2026-12-03
Design sections: 9.2, 14.2, 16; money SPEC P5a exchange rates; econ SPEC Pack additions
Release: 1.0, P5a (layer off by default, ADR 0414)
Research: [Section switches with no path from a run](../docs/research/switch-inventory-2026-11-30.md); issue #734

## Summary

The currency layer of ADR 0228 (built by RFC 0366, ADRs 0403 to 0407; off by default as the P5b
nesting reference, ADR 0414) takes a currency index per country, and today only the P5
integration tests supply one, from literal maps. The pack has no country-to-currency table,
`EconInputs` keeps no ISO country codes, and RFC 0373 (ADR 0418) requires a switched-on section
to be built from the pack, refusing when its table is absent. This RFC fixes where the map comes
from, what date it describes, and how `section.currencies` and `section.fx` build from it, so
#734 can be wired.

## Decisions

### D1. Source and form of the map

Options:

- A. A curated file `crates/ceteris-pack/config/currencies.toml`: per pack country (ISO 3166
  alpha-3), each ISO 4217 alphabetic code it used with the dates it entered and left use, from
  the ISO 4217 lists of current and historic codes (SIX, the maintenance agency), ECB, BCEAO,
  BEAC and ECCB records for union membership. The pack build writes `econ_currencies.arrow`
  (country code, currency code, from, to) and refuses a pack country the file does not list.
  Countries that share a code share a currency; distinct codes pegged one to one (for example
  NAD, LSL and SZL to ZAR) are distinct currencies whose pegs are regimes (#947). The CI subset
  gives its aggregated rest of world one currency of its own (`const:ROW`).
- B. A map in code.
- C. Derive currencies from the de facto regime anchors (Ilzetzki, Reinhart and Rogoff).

Recommendation: A, because it is the pack path ADR 0418 requires, the facts are the
maintenance agency's own, and dated rows keep later union entries and dollarizations as data
rather than code; B is a second representation outside the pack, C confuses a peg with a
currency.

Decision: A, recommended, taken under Antonio's standing no-wait rule (2026-11-28) and his
"go with your suggestions on development" (2026-12-01), 2026-12-03.
Row: ADR 0525

### D2. Which date the layer reads

Options:

- A. The layer takes each country's currency in use on 2000-01-01 for the whole run. Later
  changes (Ecuador's dollarization in September 2000, Greece's euro entry in 2001, the later
  euro entries, Zimbabwe's multicurrency regime in 2009) are union events the layer does not
  yet have; they are a gap issue (#952), and holding the 2000 map is a marked shortcut.
- B. Build union-entry events now.

Recommendation: A, because the layer is off by default as the nesting reference (ADR 0414) and
an entry event moves balances and the anchor between currencies, which needs its own design;
the dated rows of D1 already hold what that design will read.

Decision: A, recommended, under the same rule, 2026-12-03.
Row: ADR 0526

### D3. The switches

Options:

- A. `section.currencies` builds the layer from `econ_currencies` (dense currency indices in
  order of first appearance over the pack's country order) and refuses naming the table when
  it is absent. `section.fx` builds the rate rule with P184 and P185 and refuses unless
  currencies are on, in the same edit list or earlier; neither takes a default shortcut.
- B. One switch for both.

Recommendation: A, because the layer without the rule is the nesting reference for P5b
(ADR 0414) and is a run worth having on its own; the ordering refusal is the inventory's
ordering assert.

Decision: A, recommended, under the same rule, 2026-12-03.
Row: ADR 0527

## Spec changes

- econ SPEC, Pack additions: `econ_currencies` and its build from `currencies.toml` (ADR 0525).
- money SPEC, P5a exchange rates: the currency per country comes from `econ_currencies` at
  2000-01-01 (ADR 0526); the two switches and their refusals (ADR 0527).
- 16: the ISO 4217 lists as a source of the 2000 pack (ADR 0525).
