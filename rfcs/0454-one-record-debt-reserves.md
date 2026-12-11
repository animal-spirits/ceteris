# RFC 0454. One record each for government debt and a central bank's reserves

Status: accepted
Date: 2026-12-11
Design sections: 9.1, 9.2, 9.3, 9.5
Release: 1.0, P5a (#1198)
Research: [One record each for government debt and a central bank's reserves](../docs/research/one-record-debt-reserves-2026-12-11.md)

## Summary

The ledger view of RFC 0453 found two positions held twice (law 12). Government debt was the
government account's balance and also the fiscal system's debt and bond sheets; a peg's reserves
were an `f64` cover in the monetary system and a reserve leg booked by the view. This RFC keeps
one record of each in the ledger: the debt is the government account alone, and a central bank's
reserves are numeraire money in a ledger account per currency, which a peg's defence trades
against its own currency at parity, both legs posted. The view values reserves at the exchange
rate and books the change as a revaluation.

## Decisions

### D1. Government debt

Options:

- A. The government ledger account alone: the debt is minus its balance, interest is charged on
  that, and the fiscal debt field and bond sheets are deleted. The end-of-tick check becomes:
  only fiscal flows move a government account.
- B. The fiscal sheets alone, the ledger derived from them: the government's payments are
  ledger entries, so the ledger cannot be derived.
- C. Both, with the check that they agree: the status quo law 12 rules out.

Recommendation: A, because every payment of the government is a ledger entry and nothing in the
run holds the sheets' bonds or deposits; the debt's instrument changes when bonds are a ledger
instrument (P5b).

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0627

### D2. A central bank's reserves

Options:

- A. Numeraire money in one ledger account per currency, opened with the currency layer and
  shared by a union's members; the numeraire holds none. Reserves enter by an endowment issued
  by the numeraire's mint before the first tick, under a new flow RESERVES. The bank keeps only
  its short-term external debt, and its cover reads the account.
- B. One account per currency in the anchor's money: an account's currency is fixed when it
  opens, while a bank's anchor can change through the regime hazards.
- C. Keep the `f64` cover beside the view's reserve leg: two records.

Recommendation: A, because reserve assets are external assets the monetary authority controls
(BPM6 6.64), the run's only external asset is money of another currency, the dollar held 71
percent of allocated reserves in 1999 (IMF COFER) and the numeraire is the largest economy's
currency; the currency mix of reserves belongs to the portfolio layer of 9.9.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0628

### D3. A peg's defence

Options:

- A. The bank trades at parity, both legs under RESERVES: its currency's position from the
  financier to its mint, and that position's numeraire value, rounded to a minor unit, from its
  reserve account to the numeraire's financier (the other way for an inflow). The peg holds
  while reserves cover the outflow; when they do not, the bank sells all it has at parity,
  floored to a minor unit of its currency, and floats, and the rate rule clears the rest.
- B. As A, but a failed defence sells nothing and floats on the whole position.
- C. As before: only the currency leg posted, and a failed defence sets the cover to zero.

Recommendation: A, because a fixed-rate central bank's reserves move by the balance of payments
(Godley and Lavoie 2007, chapter 6) and the attack on a peg takes the remaining reserves before
the rate floats (Krugman 1979; Flood and Garber 1984); C makes reserves vanish with no trade.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0629

### D4. Reserves in the sector matrices

Options:

- A. A state's official reserves row is its currency's reserve account valued in its currency
  at the exchange rate, held by the central bank against the rest of the world. The trade's
  currency leg is the acquisition; the reserve leg moves money between two world accounts and
  touches no state; every other change in the row is a revaluation, carried in a revaluation
  matrix whose rows sum to zero. An issue of money (MINT) keeps ADR 0625's reserve leg.
- B. Book the reserve leg as an acquisition in the numeraire states' matrices: the reserve
  account is the rest of the world's to them, and their own sectors do not move.
- C. Hold reserves at their trade value: exchange-rate moves would never show.

Recommendation: A, because valuation changes from exchange rates are other changes in assets,
not transactions (BPM6 chapter 9; 2025 SNA), and the sheets then move by exactly the
acquisitions and revaluations.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0630

## Pass criteria

- The fiscal step charges interest on the debt it is given
  (`step_charges_interest_on_the_debt_it_is_given`), and a payment into a government account
  under a non-fiscal flow fails the end-of-tick check
  (`end_tick_catches_planted_accounting_violations`).
- A peg absorbs an outflow and an inflow from its reserves at parity, then sells what is left and
  floats, every currency's balances summing to zero
  (`a_peg_trades_the_position_against_its_reserves_then_breaks`).
- Every state's matrices close every tick with a peg endowed with reserves, revaluations
  included (`matrices_sum_to_zero_across_rows_and_columns_every_tick`).

## Spec changes

- spec/09 9.1: reserves in the ledger, valued at the exchange rate, revaluations booked.
- spec/09 9.3: the debt is the government account alone.
- spec/09 9.5: reserves are numeraire money until the portfolio layer.
- specs/money/SPEC.md: the fiscal paragraph, the peg's defence and the government-account
  invariant.
- specs/p5/PLAN.md, Tasks B1 and C1: the test names.
