# One record each for government debt and a central bank's reserves

Date: 2026-12-11. Issue #1198. Feeds RFC 0454.

## Question

Deriving the sector matrices from the ledger (RFC 0453, #1196) found two positions held twice,
against law 12 (one fact, one representation):

1. Government debt: the ledger holds it as the government account's negative balance
   (ADR 0363); `Fiscal::debt` mirrors it and `Government::sheets` books each deficit as bonds
   held by banks against household deposits. The end-of-tick check only compared the two.
2. A peg's reserves: `CentralBank::reserves` is an `f64` cover reduced by the pressure the bank
   defends; the view books the reserve leg of each absorption from the journal in the currency's
   minor units. They move together but are not the same number, and when a defence failed the
   `f64` went to zero with no trade behind it.

Which one representation holds each, and what changes in the run?

## Findings

1. **Debt is the government account.** GFSM 2014 measures gross debt as the stock of the
   government's liabilities that need future payment (chapter 7), and the instrument of a
   liability is the claim that exists. In the run the only claim is money: every payment the
   government makes or receives is a ledger entry, so its liability is the negative balance of
   its account in the currency row, an overdraft on the mint. The fiscal sheets' bonds and
   deposits have no account, no holder agent and no journal entry; nothing in the run can pay or
   hold them. Deriving the ledger from the sheets is impossible (the payments are the ledger's);
   keeping both with a check is the status quo law 12 rules out. So the debt is the account's
   balance alone, interest is charged on minus that balance, and the check that kept the two
   equal becomes a check on the journal: only the fiscal flows (taxes, transfers, interest,
   dividends from state cells, money issued) move a government account, so every change in the
   debt is a fiscal flow. Bonds become a ledger instrument with Branch B's banks (P5b), which is
   when the debt's instrument changes.

2. **Reserves are numeraire money in the ledger.** Reserve assets are external assets readily
   available to and controlled by the monetary authority for financing payments imbalances and
   intervening in exchange markets (BPM6, 6.64). The run's only external asset is money of
   another currency. The US dollar held 71 percent of the world's allocated reserves when the
   euro launched in 1999 (IMF COFER, as reported by Arslanalp, Eichengreen and Simpson-Bell 2021),
   and the run's numeraire is the currency of the largest economy, the dollar in 2000. So a
   central bank's reserves are numeraire money in one ledger account per currency, opened with
   the currency layer after the financiers; union members share their currency's account, and
   the numeraire holds none of its own. An account per currency of the anchor's money was
   rejected: an account's currency is fixed when it opens, while a bank's anchor can change
   through the regime hazards, and the currency mix of reserves (COFER shares) belongs to the
   portfolio layer of 9.9, where reserve managers are an investor class. Reserves enter by an
   endowment issued by the numeraire's mint before the first tick; the pack has no reserves data
   yet, so every pack run holds none, as before.

3. **A peg's defence trades both legs.** In an open-economy stock-flow model with a fixed rate
   the central bank's reserves change by the balance of payments: it buys or sells its own
   currency against reserves at parity (Godley and Lavoie 2007, chapter 6). The run's absorption
   moved only the currency leg, financier to mint. With reserves in the ledger the bank posts
   both: the position of its currency from the financier to its mint, and its numeraire value at
   parity, rounded to a minor unit, from its reserve account to the numeraire's financier. An
   inflow runs the other way and adds to reserves. Every currency's balances still sum to zero,
   because each leg stays in its currency.

4. **A failed defence sells what is left.** In the first-generation crisis models the attack
   takes the remaining reserves in one go and the rate then floats (Krugman 1979; Flood and
   Garber 1984). The bank therefore sells all its reserves at parity, floored to a minor unit of
   its own currency so the value it pays stays within them, and the rate rule clears the rest of
   the position at the new floating rate. The old code set the cover to zero with no trade, so
   the reserves vanished.

5. **The view values reserves and books the revaluation.** A state's official reserves row is
   its currency's reserve account valued in its own currency at the exchange rate, held by the
   central bank against the rest of the world. A trade's currency leg is the acquisition (the
   bank pays reserves of the leg's value); the reserve leg moves numeraire money between two
   world accounts and touches no state. Any other change in the row's value, an exchange-rate
   move or the rounding of the two legs, is a holding gain or loss: valuation changes from
   exchange rates are recorded in the revaluation account, not as transactions (BPM6,
   chapter 9; 2025 SNA). The matrices now carry a revaluation matrix whose rows sum to zero (the
   central bank's gain is the rest of the world's loss), and the sheets move by exactly the
   acquisitions and revaluations. An issue of money (MINT) keeps ADR 0625's reserve leg, carried
   by the view.

## Measurements

On the fixture (`p5_fx.rs`, `p5_sfc.rs`, unit tests):

- A peg at parity 1 with 10,000 minor units of reserves absorbs an outflow of 4,000 (reserves
  6,000, the numeraire's financier 4,000), buys back 4,000 on an inflow (reserves 10,000), and on
  an outflow of 16,000 sells its 10,000 and floats on the remaining 6,000; every currency's
  balances sum to zero after each step.
- Every state's matrices close every tick over 36 ticks with the union, the peg endowed with
  reserves, the rate rule, monetary policy, fiscal policy and capital on.
- The fiscal step charges interest on the debt it is given; a payment into a government account
  under a non-fiscal flow fails the end-of-tick check.

## Shortcuts

- Reserves are numeraire money only; their currency composition waits for the portfolio layer
  (9.9) and its reserve-manager class.
- The pack holds no reserves until IMF IFS reserves are loaded, so every pack peg defends only
  what it has bought from inflows.
- The debt's instrument is money until bonds are a ledger instrument (P5b).

## References

- Arslanalp, S., Eichengreen, B. and Simpson-Bell, C. (2021). US dollar share of global foreign
  exchange reserves drops to 25-year low. IMF Blog, 5 May 2021 (IMF COFER data).
- Flood, R. and Garber, P. (1984). Collapsing exchange-rate regimes: some linear examples.
  Journal of International Economics 17, 1-13.
- Godley, W. and Lavoie, M. (2007). Monetary Economics. Palgrave Macmillan, chapter 6.
- IMF (2009). Balance of Payments and International Investment Position Manual, sixth edition
  (BPM6), 6.64 and chapter 9.
- IMF (2014). Government Finance Statistics Manual 2014, chapter 7.
- Krugman, P. (1979). A model of balance-of-payments crises. Journal of Money, Credit and
  Banking 11(3), 311-325.
- United Nations et al. (2025). System of National Accounts 2025.
