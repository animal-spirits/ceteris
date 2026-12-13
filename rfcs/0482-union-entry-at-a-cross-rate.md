# RFC 0482. Currency-union entry at a cross rate: converting the entrant's local state

Status: accepted
Date: 2026-12-13
Design sections: 9.2; specs/money/SPEC.md Exchange rates; specs/econ/SPEC.md Currencies; specs/pop/SPEC.md Migration; ADRs 0673 to 0675; closes the RFC 0472 build-note shortcut
Release: 1.0, P5b (#1302)
Research: [Currency-union entry at a cross rate: what converts, and how static references follow](../docs/research/union-entry-cross-rate-2026-12-13.md)

## Summary

ADR 0673 converts an entrant's balances at the model's cross rate r = e_X / e_U, and the #952
build refuses an entry while the rates differ, because prices, wages and base values are local
and converting balances alone would move real value. That refusal keeps every euro entry after
2001 out of runs with the rate rule on. This RFC converts the rest of the entrant's local state
at the same rate, carries static references through a per-country unit factor, makes migration
compare wages in the numeraire (one of two paths that compare local units across currencies; the
other, the E3 price refresh, is a code bug against the econ SPEC, #1357), and fixes the test that
shows no real quantity moves. The legal model is the euro's: Regulation 974/98 substitutes the
euro at the conversion rate and reads every reference to a national unit at that rate.

## Decisions

### D1. Which of the entrant's state converts at the entry?

Options:

- A. Every level held in the entrant's local unit, at r: posted prices of its provinces' cells and
  its destinations' buyer prices; province wages and the wage grid; pop income, enterprise sales
  and profit; the anchor chain's last buyer prices of its cells; the monetary policy's price
  levels; the fiscal instrument bases, energy wedges, the consumption rule's carried balance and
  expected income, and the quarterly investment rule's money sums; money tangents in gradient
  runs. f64 levels multiply by r; integer minor-unit amounts round to the nearest minor unit, ties
  to even, as balances do (ADR 0674); the smoothed sourcing price, a log level, shifts by
  `-(theta + 1) ln r`, and derived state is recomputed. All of it happens before ADR 0675's
  re-take of indices and money anchor. Quantities, shares, rates and numeraire amounts do not move.
- B. Prices and wages only.
- C. Keep refusing an entry while the rates differ.

Recommendation: A. It is the euro's rule, every nominal amount at the one rate (974/98 Articles 3
and 14, study finding 1), and the only option under which no real quantity moves. B leaves the
carried balance, the investment sums and the policy price levels a factor r off: a transfer
nobody decided and an inflation print of ln r at the entrant's rule. C keeps the shortcut.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0712

### D2. How do static per-country references follow?

Options:

- A. A per-country unit factor `u_c` in the currency layer's state: 1 when the layer opens,
  multiplied by r at each of the country's entries, applied wherever a static nominal reference
  is read at run time (today the enterprise loss cap) and carried in the snapshot.
- B. Rewrite the layout and inputs at the entry.
- C. Restate the static references in real terms.

Recommendation: A. The inputs are the calibration record: their digest names the pack and the
snapshot's static part, and the export writes them, so B would make a run's inputs differ from
its pack and a snapshot that rebuilds the layout would lose the rewrite. C changes quantities that
are nominal by construction. Only one static nominal reference is read at run time (study finding
3), so A is one multiplication there and one number per country in the snapshot.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0713

### D3. In which unit does migration compare wages across countries?

Options:

- A. The numeraire: utility reads `ln(w_p e_c)`, e_c the rate of the province's currency, 1
  without the currency layer.
- B. The real wage `ln(w_p / P_p)`.
- C. Local units, as now.

Recommendation: A. It changes nothing at unit rates, so no default run or golden moves, and makes
cross-border choices independent of the unit each country counts in (#1358). B may be the right
utility for the Caliendo, Dvorkin and Parro recursion, but it moves every run with migration on
and is a pop calibration question, not part of an entry. C lets a redenomination move people.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0714

### D4. What test shows that an entry moves nothing real?

Options:

- A. Two tests. Entry-tick exactness at r = 2 and r = 1/2: every converted f64 level is r times
  its value before, bitwise; integer amounts exactly at 2 and within half a minor unit at 1/2;
  the smoothed sourcing log price shifted by exactly `-(theta + 1) ln r`; every quantity, share and
  amount held in the numeraire unchanged. And redenomination neutrality: the fixture
  with its entrant redenominated by 2 at tick 0 (the conversion of D1 and D2 with no change of
  currency) and the entrant's rate set to 1/2, rates held, against the same fixture unconverted;
  both enter the host's union at tick 24, at the cross rate 1/2 and at unit rates; over ticks 1 to
  48 every country's quantities, and every price, wage and balance valued in the numeraire, agree
  within 1e-4 relative. The tolerance is fixed here, before any run.
- B. Entry-tick exactness only.

Recommendation: A. Payments round to minor units each tick, so the two runs differ by rounding,
near 1e-11 relative on the fixture's payment sizes before feedback, while a quantity left
unconverted is off by a factor of 2: 1e-4 sits far from both (study finding 6). B
cannot catch a field missed from D1's list that is read only in later ticks.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0715

## Spec changes

- specs/money/SPEC.md Exchange rates: the entry converts the entrant's local state (D1) and
  static references through `u_c` (D2); the refusal while rates differ is gone.
- specs/econ/SPEC.md Currencies: the per-country unit factor and what it scales.
- specs/pop/SPEC.md Migration: utility in the numeraire (D3).
- specs/money/SPEC.md Invariants: the two tests of D4.
- RFC 0472 build notes: the rates-differ shortcut is closed by this RFC.

## Prerequisites

- #1357: the E3 buyer-price refresh converts at the rates, as T2 and the econ SPEC already do.
  Without it no test of D4 can pass.

## Tests

The two tests of D4, in `crates/ceteris-econ/src/world.rs`, with the entry-tick test also run for
an entrant whose old currency carries on.

## Build

Issue #1302 builds it after #1357 (PR #1359) and #1358. Build notes, each recommended and taken
under Antonio's standing rule (ADR 0528), 2026-12-13, in #1302:

- D4: the fixture is the investment fixture with a currency per country (and, for the
  carry-on case, two countries sharing one), the wage grid, monetary and fiscal policy, energy
  wedges, the consumption rule, capital, the investment rule, the E3 money anchor and sourcing at
  partial adjustment on, so every field of D1's list moves.
- D4 found a third path that compares local units across currencies: the money anchor's
  good-level means weighted each origin at its posted price in its own currency. They now weight
  it in the numeraire, e_o p_o (Q_o + D_o) / 2, bitwise as before at unit rates (#1363, fixed in
  the same PR). With it the neutrality gap is 2.4e-11 relative against the 1e-4 fixed here; with
  the entry's conversion removed it is 2.0.
- D1: gradient runs refuse the currency layer (`EconWorld::lift`), so no tangent converts.
