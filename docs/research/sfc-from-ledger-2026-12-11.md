# P5a gate item 1: the sector matrices from the ledger and its journal

Date: 2026-12-11. Issue #1196. Feeds RFC 0453.

## Question

Spec/09 9.1 asks that each economy's balance-sheet and transactions-flow matrices (Godley and
Lavoie 2007, chapter 2) be computed every tick and sum to zero across rows and columns, and that
agent-level claims aggregate exactly to them (Caverzasi and Godin 2015). `sfc.rs` held the
matrices and closed them in unit tests on random claims; nothing built them from a run, and the
A1 box waited on Branch A2's who-to-whom data. What can be built now, from what the run already
holds, without a second set of books (law 12)?

## What the run holds

Every money position is a ledger account and every money movement is a journal entry with a
flow tag; the journal holds the whole tick until the next `begin_tick`. The accounts:

| Account | Count | What it is |
| --- | --- | --- |
| pop | per pop | a household's money |
| enterprise | per enterprise | an enterprise's signed cash |
| market | per province | the province market's cash flow, paid out every tick |
| gateway | per gateway | the border crossing's trade payments, zero at tick end |
| transit | per traded good | goods in flight; no money |
| rebate | per country | tariff revenue, paid to pops by population |
| dividend | per country | the profit pool, empty between ticks |
| government | per country | the fiscal account, minus the debt (ADR 0363) |
| mint | one, or one per currency | minus all money it ever issued |
| transfer, foreign | one each, optional | world clearing accounts for ADR 0100's transfers and ADR 0310's foreign dividends, zero at tick end |
| financier | per currency, with the layer on | the rest of the world's net position in the currency (RFC 0366) |

With the currency layer on, every account has a currency and each currency's balances sum to
zero; every payment stays inside one currency, crossing a border through the two financiers.

The flows the ledger posts in a tick, and who pays whom:

| Flow | Payer to payee |
| --- | --- |
| WAGE | enterprise to pop |
| PURCHASE | pop or enterprise to its market (final, intermediate and capital goods) |
| SALE | market to enterprise |
| TRADE | market to gateway, gateway to gateway or financier, gateway to market |
| TARIFF | market to its country's rebate account |
| DIVIDEND | enterprise and market to the pool, pool to pops, enterprise to government (state share) |
| FOREIGN_DIVIDEND | enterprise to the world dividend account, that account to owners' pools |
| REBATE | rebate account to pops |
| TRANSFER | pops to the world transfer account and back (ADR 0100) |
| TAX | pool, pop or enterprise to government |
| GOV_TRANSFER | government to pop or enterprise (subsidy) |
| GOV_INTEREST | government to pop |
| WRITE_OFF | pops to the pool, pool to an enterprise past its loss cap |
| MINT | in a tick only a peg's absorption, financier to mint or back (`fx::absorb`); at load and at the layer's opening, the initial money (since RFC 0454 a peg's trade posts under RESERVES) |

## Findings

1. **Economy.** Spec 9.1 defines the economy as the state, with the rest of the world as all
   other states. Money is per currency, so a state's matrices are in its currency's units and
   hold only that currency's accounts. The rest of the world is every other account of the
   currency: other members of a union, the world clearing accounts and the financier. The
   currency's mint is the central bank of each member state (one central bank for many states,
   9.2's union row). With the layer off, every state shares the numeraire and the one mint.
   A per-currency-area view would hide intra-union trade; a world view would have no rest of
   the world at all.

2. **Sectors.** Pops are households. Enterprises, markets, gateways and the profit pools are
   non-financial enterprises: the market and the pool are pass-through accounts of the
   enterprise sector (empty between ticks), and the gateway is the importer and exporter. Taking
   the gateway as an enterprise puts the border where it is in the run: within a union
   gateway-to-gateway payments cross between states, and outside it the financier is the
   counterparty. Government and rebate accounts are government (the tariff is a tax on
   products, the rebate a transfer). No account is a bank yet, so the banks' column is zero.

3. **Rows.** Wages, purchases (consumption; intermediate and capital purchases net inside the
   enterprise column, which has no current and capital split), trade (net exports), tariffs and
   taxes, dividends at home and abroad, transfers (rebates, ADR 0100's transfers, subsidies),
   interest on the government's debt. Write-offs are owners covering losses accumulated past a
   cap: transfers to cover deficits accumulated over more than one period are capital transfers
   (GFSM 2014, 6.124; 2025 SNA, 11.239), so the flow matrix gains a capital-transfers row. Every
   flow the ledger posts has a row or is MINT; an unknown flow fails loud.

4. **Instruments.** The ledger's money is one instrument, outside money issued by the mint:
   the currency row. A negative balance (the government's debt, an enterprise's loss within its
   cap) is a liability in that row. Loans, bonds, equity and deposits stay zero until their
   branches land.

5. **The peg's reserve leg.** A peg's absorption moves money between the financier and the
   mint with no current flow: the central bank buys its currency back. Without the other leg the
   central bank's net worth would jump and the columns would not close. The view books the
   reserve leg from the journal (the payer of the money takes reserves of the same value) and
   carries the reserve positions since it started. The run holds a peg's reserves only as the
   bank's f64 cover in `monetary.rs`, in other units; the two are not the same representation,
   which is filed as #1198 and resolved by RFC 0454.

6. **A second representation already exists.** The fiscal system keeps its own per-country
   sheets (`Government::sheets`): the deficit as bonds held by banks against household deposits.
   The ledger holds the same debt as the government account's negative balance. The view reads
   the ledger, so its government column shows the debt in the currency row, not as bonds. Law 12
   calls for one representation; the fiscal sheets should be derived from the ledger view once
   bonds are an instrument the ledger holds. Filed as #1198; RFC 0454 deletes the fiscal sheets.

7. **Where it is computed.** The matrices are a function of the ledger and the tick's journal, so
   computing them inside the tick adds no state, and keeping them out leaves the hashes, goldens
   and snapshots untouched. What the closure checks is not the arithmetic of `post` (columns
   close by construction for every entry the view reads) but three facts of the run: each
   currency's balances sum to zero (instrument rows), the journal holds every money movement of
   the tick (sheets move by exactly the acquisitions) and the reserve leg is booked.

## Measurements

The fixture, 36 ticks, every state, every tick (`p5_sfc.rs`):

- layer off, with transfers and foreign owners: matrices close every tick; the consumption,
  wage, net-export, tax, transfer and dividend rows move;
- a union of states 0 and 1, state 3 pegged to state 2's currency with ample reserves, the rate
  rule, monetary policy, the fiscal system and capital: close every tick; the interest row moves
  and the peg absorbs (reserve leg nonzero);
- a write-off past an enterprise's cap: a capital transfer from households to enterprises, and
  the matrices close;
- each state's currency row equals the sum of its agents' claims on the mint, in any order.

The CI pack (`sfc_ci.rs`, format-14 calibration, main a562a0e, 2026-12-11): all 32 states close
every tick over 24 months in the release configuration and with the P5a sections on, 2 s each
on 4 threads after loading.

## Shortcuts and negative results

- The banks' column, and every instrument row but currency and reserves, is zero until A2 and
  the bank branch land (A1 box).
- The enterprise column has no capital account, so the investment row is zero: capital
  purchases net within the sector.
- Initial sheets from national financial accounts are still A1's open box.

## References

- Godley, W. and Lavoie, M. (2007), Monetary Economics, chapter 2.
- Caverzasi, E. and Godin, A. (2015), Post-Keynesian stock-flow-consistent modelling: a survey,
  Cambridge Journal of Economics 39(1).
- IMF (2014), Government Finance Statistics Manual 2014, paragraph 6.124.
- United Nations et al. (2025), System of National Accounts 2025, paragraph 11.239.
