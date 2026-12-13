# RFC 0472. Currency-union entries and dollarizations as replay events

Status: accepted
Date: 2026-12-12
Design sections: 9.2, 14.2; money SPEC (Purpose, State components, Exchange rates, Invariants);
workbench SPEC (Calendar-blind and replay); amends the shortcut of ADR 0526
Release: 1.0, P5a (#952)
Research: [Currency-union entries and dollarizations after 2000](../docs/research/currency-union-entries-2026-12-12.md)

## Summary

The currency layer holds each country's 2000-01-01 currency for the whole run (ADR 0526), a
marked shortcut. The pack's table (ADR 0525) already records 14 later entries into a currency
another country used: Timor-Leste, Ecuador and El Salvador onto the dollar, and Greece and ten
later members onto the euro. None was a commitment in force at t0 (ADR 0241), and ADR 0242 keeps
endogenous union entry and exit out until 2.0, so the default run is untouched. This RFC makes
the observed entries replay events of the policy family, says which table rows are events, how
an entry converts balances and retires a currency, how it merges the per-area expectation of
ADR 0484 and the money anchor, and fixes which bank sets a union's policy.

## Decisions

### D1. Do observed union entries enter 1.0, and from where?

Options:

- A. As replay events of the policy family (ADR 0241, switch S07), emitted by the replay loader
  from the dated rows of `econ_currencies` (ADR 0525), with no second tape. A default run reads
  none; a user may write the same edit by hand as a counterfactual.
- B. Defer to 2.0 with ADR 0242's union hazard: a 2000 to 2010 replay keeps Greece on the
  drachma and Ecuador and El Salvador on their own currencies for most of the estimation window.
- C. Apply them in the default run as scheduled events: breaks ADR 0241's calendar-blind rule.

Recommendation: A, because replay is where observed policy belongs, the table already holds the
dates from the issuers' own records, and one source avoids a second representation of the same
facts.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0670

### D2. Which rows of the table are entry events?

Options:

- A. A row is an entry when another pack country used its code before the row's `from`. A code
  change by every user of a currency on the same date is a relabel and emits nothing: the model
  keeps money in its own units, so a new local unit changes no model quantity. Any other change
  (a country leaving a shared currency for a new code, a split) is refused by the loader with an
  error naming the row, until an RFC designs it. On today's table: 14 entries (13 inside the
  2000 to 2024 replay window), 25 relabels, no refusal.
- B. Every code change is an event: relabels convert balances at 1, which costs a pass over the
  accounts and changes nothing.

Recommendation: A, because it emits an event only where the layer's state must change and fails
loud on the cases nobody has designed.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0671

### D3. The edit

Options:

- A. `Edit { kind: Policy, source: replay, target: "currency_union.<country>.<host>", value: 1 }`,
  countries by pack index as tariff edits name them; `<host>` is any country using the joined
  currency at the edit's tick. It applies at the tick boundary with the other edits (workbench
  SPEC, Edit vocabulary). The layer must be on, `<country>` must not already share `<host>`'s
  currency, and any value other than 1 is refused. Without the layer the edit is refused
  (`NeedsSection`), as other section edits are.
- B. A new edit kind: `EditKind::Replay` is reserved for replay control and an entry is an
  in-world policy act like a tariff, which the log already separates from god-mode edits.

Recommendation: A, because it reuses the edit path and its ordering, and the same edit serves a
counterfactual entry (the United Kingdom in 2002) and the removal of an observed one.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0672

### D4. The conversion rate

Options:

- A. The model's cross rate at the entry tick, e_X / e_U: one unit of X becomes e_X / e_U units
  of U, so no balance changes value in the numeraire.
- B. The historical conversion rate divided by the 2000-01-01 market rate.

Recommendation: A, because every entrant converted at the rate the market already traded at (the
ERM II central rate, 340.750 drachmas for Greece; 25,000 sucres and 8.75 colones at the existing
rate), so the policy was "convert at the prevailing rate"; the model's prevailing rate is its own.
B would add, at entry, a transfer to or from the entrant's holders equal to the model's error in
tracking the rate, which nobody decided.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0673

### D5. Accounts, balances and the currency left behind

Options:

- A. Every account of the entrant's country moves to U: its tag changes and its balance b
  becomes round(b e_X / e_U), to the nearest minor unit, ties to even, through the two mints, with
  the rounding residual on U's mint, so each currency's accounts still sum to zero exactly. When
  X has no country left, its financier's balance converts onto U's financier the same way and its
  reserve, a numeraire account, moves to U's reserve. X keeps its index, retired: e_X and m_X
  stay at their entry values, system 231 skips it, it has no area and its accounts are empty.
  When X keeps other countries (the rupiah after Timor-Leste), it carries on unchanged.
- B. Renumber the currencies at entry: every later per-currency series and snapshot field
  shifts index mid-run.

Recommendation: A, because indices stay stable identities for outputs and snapshots, and the
conversion is exact in integer money.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0674

### D6. Expectations and the money anchor at entry

Options:

- A. From the entry tick the entrant's provinces read U's pi^e (ADR 0484); pi^e_U keeps its
  value, and X's is dropped when X retires. The last index I_a of U, and of X if X carries on,
  is re-taken at the tick on the new membership at current prices, so the next update sees no
  composition change as inflation. U's money anchor re-takes I0 and M0 at the tick, as the trade
  SPEC's money-anchored rule does at a money edit.
- B. Set pi^e_U to the membership-weighted mean of the two areas' values: lets the entrant move
  the union's expectation, which ADR 0485 gives to the union's own index and regime.

Recommendation: A, because an area has one expectation (ADR 0484) and the rebases keep both
rules from reading a change of membership as a change of prices or money.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0675

### D7. Which bank sets a union's policy after an entry

Options:

- A. Each currency's bank is fixed when the layer opens, by today's rule (its first country by
  index), and stored in the layer's state; an entry keeps it. The entrant's bank leaves policy
  from the entry tick: its rate is no longer read by system 231 and its regime row closes.
- B. Keep deriving the bank from the first country by index: Ecuador's entry would take over the
  dollar's policy, since ECU sorts before USA.

Recommendation: A, because an entrant adopts the union's policy and never sets it. Which country's
bank a shared currency starts with is the regime question of #947 and is unchanged here.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0676

## Spec changes

- money SPEC, Purpose: endogenous union entry and exit stay out until 2.0 (ADR 0242); observed
  entries are replay events (ADR 0670).
- money SPEC, State components: the currency's bank and its retired flag (ADRs 0674, 0676).
- money SPEC, Exchange rates: the entry rule replaces the shortcut sentence (ADRs 0670 to 0676).
- money SPEC, Invariants and Test plan: conservation at entry, entry at unit rates moves nothing
  real with the expectation gain at 0, replay off is unchanged, snapshot across an entry, and the
  loader's split of the table.
- workbench SPEC, Calendar-blind and replay: the policy family's targets include union entries
  from `econ_currencies` (ADR 0670).

## Build

Issue #952 builds it after #778 (PR #1300) merges, since D6 reads the per-area state. The
currencies snapshot gains the bank and retired fields and takes a new tag; earlier snapshots are
refused, as with every version of that section.

Build notes from the #1301 review, each recommended and taken under Antonio's standing rule (ADR
0528), 2026-12-12, in #952:

- D5: an entry that would leave the numeraire with no country is refused, since other currencies'
  reserves and the world accounts are numeraire and cannot move with X's own accounts.
- D5: an entry while e_X and e_U differ is refused, since prices, wages and base values are in
  local units and converting balances alone would move real value; converting them is #1302 (a
  marked shortcut; every rate is 1 until `section.fx`). Decided by RFC 0482 (ADRs 0712 to 0715), built by #1302.
- D6: when X carries on, its money anchor I0 and M0 are re-taken with U's, since the entrant's
  balances leave X's money stock.
- D7: when the entrant held X's bank and X carries on, X's next remaining country by index takes
  the bank. The entrant's regime and neutral-rate filter pass to its heir, X's next bank if X
  carries on and U's bank if X retires, when the heir anchored on the entrant; every other bank
  pegging to or following the entrant re-points to the heir, keeping its tie to X's currency. The
  entrant follows the root of U's bank's follower chain, and no bank follows itself. A bank whose
  anchor is itself a follower or a peg takes its rate through the chain once #1305 lands (from
  the #1304 and #1307 reviews).
- D4: a retiring X's reserves, numeraire money, go to U's financier when U is the numeraire,
  which holds no reserves of its own (from the #1304 review).
- D1: entries are read after the currency map's date, 2000-01-01, and ticked from it, the
  pack's t0, never from the scenario's start-year label, which is a label only and not in the run
  hash (workbench SPEC, Calendar-blind; from the #1304 review). Within a tick the engine applies
  a user's edits before replay's, as for tape rows.
- The unit-rate invariant holds with the money anchor and monetary policy off, as well as the
  expectation gain at 0: the anchor's base reset and the entrant's bank leaving policy are real
  changes by design.
