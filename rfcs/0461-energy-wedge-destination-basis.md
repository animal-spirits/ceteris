# RFC 0461. The energy wedge on one destination basis

Status: accepted
Date: 2026-12-11
Design sections: 7.7, 9.6; applies ADR 0278
Release: 1.0, P5 (system 233, off by default); #631
Research: [The energy wedge on one destination basis](../docs/research/energy-wedge-destination-basis-2026-12-11.md)

## Summary

System 233 holds fuel excises and subsidies as per-unit wedges (ADR 0278). It used three bases
for one wedge: households alone chose at it, the amount was charged on units the country's
markets sold (so exports paid and imports did not), and households and enterprises paid by
planned units. On 2026-11-17 Antonio chose the destination basis (#631). This RFC records that
decision and the three choices the code needs to carry it out: which units count as bought, how
the amount stays exact in the ledger, and whether the wage floor moves with the wedge.

## Decisions

### D1. On what basis does the wedge act?

Options:

- A. Destination basis: every buyer in a country, household or enterprise, chooses at the buyer
  price (market price plus the wedge) and pays the wedge on the units it bought; an import pays,
  an export does not.
- B. Origin basis as a producer-side wedge: the price effect moves to the seller and buyers stop
  paying.
- C. Keep the three bases, written down as a marked shortcut with a pinning test.

Recommendation: A, because an excise and a consumer subsidy are measured on consumption in the
taxing state (Coady, Parry, Le and Shang 2019, IMF WP/19/89; GATT Article III:2), and firms
decide at purchasers' prices (SNA 2008, chapter 6).

Decision: A, Antonio, 2026-11-17 ("go with the most correct long term options"), recorded on
#631.
Row: ADR 0640

### D2. Which units are bought?

Options:

- A. Planned units (status quo): household demand and enterprise orders as posted, filled or
  not.
- B. Filled units this tick: of a traded good the delivered units of each order, home slot and
  pipeline slots; of a local good the units an enterprise drew at E2 plus the units each buyer
  took at clearing.
- C. Units ordered this tick, whether or not they arrive.

Recommendation: B, because only B adds up to what the country absorbed: on the fixture the
buyers' units equal the arrivals of every traded energy good and the markets' sales of every
local one, within 1e-9. A charges units never delivered, and C charges a unit in the month it is
ordered and leaves the units that arrive from earlier orders untaxed.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0641

### D3. How does the amount stay exact in the ledger?

Options:

- A. For each country and energy good, the wedge (minor units per unit) times the units bought,
  rounded half to even once, then split over the buyers by their units with parts that add up to
  it exactly.
- B. Each buyer's part rounded on its own: the parts miss the total by up to half a minor unit
  per buyer.
- C. Fixed-point quantities so the product is an integer: a model-wide change to how goods are
  held.

Recommendation: A, because a real quantity times an integer wedge has no exact integer value,
and A converts it to money once, the way every priced flow is (`world::to_minor`, IEEE 754
roundTiesToEven), with every payment an exact integer. This is how the 2026-11-17 decision's
integer rule is met.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0642

### D4. Does labour's wage floor move to the buyer index?

Options:

- A. The floor z w0 P / P0 stays on the market index, P and P0 both at market prices, while P0
  holds no wedge.
- B. P at the buyer index over P0 at base market prices: switching the policy on raises the
  floor by the wedge alone.
- C. Both at purchasers' prices: right in the long run, but P0 needs the 2000 wedges in the
  base, which the pack does not yet hold (ADR 0278 leaves their sources to ADR 0005).

Recommendation: A now, C when the 2000 rates enter the base, because a ratio of a buyer price
to a market price moves the floor on the switch alone, and the floor is a real value that the
switch does not change.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11; C is
#1216.
Row: ADR 0643

## Spec changes

- 7.7: a fuel wedge acts on the destination basis (ADRs 0640 to 0643).
- `specs/money/SPEC.md`, fiscal state: the amount and who pays it.

## Tests

`energy_wedge_is_paid_on_the_units_bought_in_the_country` (`crates/ceteris-econ/src/world.rs`)
pins incidence: with a wedge in one country, the government's receipt equals the rounded wedge
times the units bought there, each buyer pays its exact part, households and enterprises both
pay, no other account moves, and labour's employment moves in that country only. It fails if
labour values inputs at the market index.
