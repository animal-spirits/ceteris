# RFC 0576. Switching the fiscal system on from its tables

Status: accepted
Date: 2026-12-24
Design sections: 9.6, 14.2; money SPEC (Pack tables, Fiscal start)
Release: 1.0, P5a (#1651 item 1)
Research: none; the rules below complete RFCs 0545, 0546 and 0550

## Summary

RFCs 0545, 0546 and 0550 fixed what `section.fiscal` reads and how each rate and collection
efficiency is inverted against the run's tick-0 bases. Three things they left open have to be
settled to write it: where the switch finds a donor country, how it knows the first tick's bases
before the first tick, and what happens when another section is switched on after it. The pack does
not hold the tables yet (#949), so until the next rebuild the switch is refused by name.

## Decisions

### D1. How does the switch find a donor's collection efficiency?

ADR 0884 gives a country without a VAT or corporate efficiency of its own its donor's: the country
of the same World Bank region with the closest log GDP per person (P2's rule). The efficiencies
exist only in the run, since they depend on its bases, so the pack cannot pick the donor.

Options:

- A. The run reads each country's World Bank region from `econ_countries.region`, which the pack
  has (empty for the CI subset's rest of world, which then looks among all countries). GDP per person is
  the run's own base GDP over its base population.
- B. The pack ranks every country's donors in a table. It repeats what region and income already
  say.
- C. The nearest income alone, without regions. It drops half of the accepted rule.

Recommendation: A, because it keeps the accepted rule on facts the pack and the run already hold. On a tie the first country in pack order gives.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0974

### D2. How are the bases of the first tick known before it?

Options:

- A. Run the first tick on a copy of the world with every rate at zero, read each instrument's base
  from it, set the royalties, and run it once more: royalties leave the profit pool before
  corporate tax reads it (ADR 0870), and no other tax moves a base of the same tick. The rates are
  then set on the second copy's bases.
- B. Work the bases out from the inputs (wages, spending, profit, sales). It repeats the tick's
  arithmetic in a second place, which any change to the tick would leave wrong.
- C. Tax nothing in the first tick and set the rates from it at the second. The first month then has
  no revenue, and a run's rates depend on what its first month was edited to.

Recommendation: A, because it reads the bases where the tax does, so each inverted instrument
meets its 2000 revenue to the minor unit, which is ADR 0884's claim, and costs two ticks at load.
The copy is thrown away; the run's own first tick is unchanged.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0975

### D3. May another section go on after it?

Another section moves the bases (capital raises demand, population moves labour), and the rates
would then miss the 2000 revenue without saying so.

Options:

- A. `section.fiscal` goes on last. A section switched on after it is refused with a message that
  says to put it before.
- B. Any order, with the rates set again after every later switch. Switches would no longer be
  independent edits, and a scenario's log would not show the reset.
- C. Any order, the miss logged.

Recommendation: A, because it fails loud and costs the user a reordering.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0976

## Tests, fixed before the code

1. On a world with made-up tables, the first tick collects every inverted instrument's 2000 revenue
   within one minor unit, the table's rate is charged on what the government owes, and money is
   conserved.
2. The inversion's cases (published rate, part unrated, all unrated, efficiency above 1, rate above
   1, own, regional and nearest donors, none) give hand-worked values.
3. Without tables, with receipts no rate can meet, and for a section switched on after it, the switch
   is refused by name.
4. On the CI pack with one made-up set of tables for its 32 countries, test 1 holds and the economy
   moves.

## Not covered

The excises' cut by the energy wedges (ADR 0884) comes with `section.energy_policy`, which has no
builder yet. Until then the tables' excises stand whole. The debt of 2000 opens against its holders'
account (ADR 0869), which moves every world golden once and lands apart (#1657); until then each
government starts at zero and the run's log says so.

## Spec changes

- Money SPEC: Fiscal start names the two first ticks, the donor's income
  and the order.
- 14.2: `section.fiscal` goes on last.
