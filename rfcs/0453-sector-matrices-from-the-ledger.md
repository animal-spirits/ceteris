# RFC 0453. The sector matrices from the ledger and its journal

Status: accepted
Date: 2026-12-11
Design sections: 9.1, 9.2, 21.2
Release: 1.0, P5a (#1196)
Research: [P5a gate item 1: the sector matrices from the ledger and its journal](../docs/research/sfc-from-ledger-2026-12-11.md)

## Summary

P5a gate item 1 asks that the balance-sheet and transactions-flow matrices of 9.1 close every
tick across rows and columns and that agent claims aggregate to them exactly. The ledger already
holds every money position and its journal every money movement with a flow tag. This RFC
derives each state's matrices from them every tick, as a view of the run that holds no state, and
checks the closure on the fixture and the CI pack. Instruments the ledger does not hold stay
zero until their branches land.

## Decisions

### D1. Which economy a pair of matrices describes

Options:

- A. One pair per state, in its currency's minor units: the state's own accounts by sector, its
  currency's mint as its central bank, and every other account of the currency (other union
  members, the world clearing accounts, the financier) as the rest of the world. With the
  currency layer off every state shares the numeraire and its one mint.
- B. One pair per currency area: intra-union trade and transfers are domestic, and a state in a
  union has no matrices of its own.
- C. One world pair: nothing is the rest of the world.

Recommendation: A, because 9.1 defines the economy as the state and the rest of the world as all
other states, and a state's money is its currency's, so its rows close exactly when its
currency's balances sum to zero.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0623

### D2. The sector of each account

Options:

- A. Pops are households; enterprises, province markets, gateways and profit pools are
  enterprises (the market and the pool are the sector's pass-through accounts, empty between
  ticks, and the gateway its importer and exporter); government and tariff-rebate accounts are
  government; the mint is the central bank; financiers and the world transfer, dividend and
  transit accounts have no home state and are the rest of the world. No account is a bank yet.
- B. As A, with gateways as the rest of the world: payments between two members of a union then
  cross to the rest of the world and back inside each state's matrices, and a union member's
  trade with its partners shows in neither state's net exports.
- C. Markets and pools as a sector of their own: 9.1 has no such sector.

Recommendation: A, because it puts the border where the run crosses it: between two states'
gateways within a currency, and at the financier across currencies.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0624

### D3. The row of each flow, and the instruments

Options:

- A. WAGE to wages; PURCHASE and SALE to consumption (intermediate and capital purchases net in
  the enterprise column); TRADE to net exports; TARIFF and TAX to taxes; DIVIDEND and
  FOREIGN_DIVIDEND to dividends; REBATE, TRANSFER and GOV_TRANSFER to transfers; GOV_INTEREST to
  interest; WRITE_OFF to a new capital-transfers row, since transfers that cover deficits
  accumulated over more than one period are capital transfers (GFSM 2014, 6.124; 2025 SNA,
  11.239). The ledger's money is the currency row, a negative balance a liability there. A MINT
  entry in a tick, a peg's absorption, is a financial transaction: the payer of the money takes
  reserves of the same value, booked from the journal into the reserves row, which the view
  carries since it started (shortcut until reserves are in the ledger, #1198). An unknown flow
  fails loud.
- B. As A with WRITE_OFF as negative dividends: owners' loss cover is not distributed profit.
- C. Leave MINT out: the central bank's net worth would jump by each absorption and its column
  would not close.

Recommendation: A, because every flow the ledger posts then has its national-accounts row and
the peg's absorption keeps both legs.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0625

### D4. Where the matrices are computed and how "every tick" is checked

Options:

- A. A derived view, `sfc::LedgerView`, outside the world's state: it reads the ledger and the
  tick's journal after a step and gives every state's sheets before and after, its flows and its
  acquisitions. Tests check the closure every tick: the fixture with the layer off and with a
  union, a peg, the rate rule, monetary policy, fiscal policy and capital on; the CI pack in its
  release configuration and with the P5a sections on (the small-pack job's bench part). A tick in
  which accounts open (a section switched on mid-run) restarts the view.
- B. Compute the matrices in the tick and keep them in the state: the same numbers, a larger
  snapshot and a new hash domain, for no information the ledger does not hold.

Recommendation: A, because the matrices are a function of the ledger and its journal, so keeping
them out of the state leaves hashes, goldens and snapshots unchanged and keeps one
representation of money (law 12).

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0626

## Pass criteria

- Every state's matrices close every tick over 36 ticks of the fixture, with the layer off and
  with every P5a mechanism on; the rows the run uses move, and the peg absorbs
  (`matrices_sum_to_zero_across_rows_and_columns_every_tick`).
- Each state's currency row equals its agents' claims on the mint summed by sector, in any order
  (`agent_claims_aggregate_to_sector_matrices_exactly`).
- A write-off is a capital transfer from households to enterprises
  (`a_write_off_is_a_capital_transfer`).
- Every state of the calibrated CI pack closes every tick over 24 months in both configurations
  (`pack_matrices_close_every_tick`).

## Spec changes

- spec/09 9.1: the matrices are derived each tick from the ledger and its journal per state.
- specs/p5/PLAN.md, Task A1: the box records what is met and what waits on A2.
