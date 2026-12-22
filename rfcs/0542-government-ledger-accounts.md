# RFC 0542. Government ledger accounts and fiscal money flows: the 2000 debt, each revenue instrument's payer, interest timing and the budget check

Status: accepted
Date: 2026-12-22
Design sections: 9.6; `specs/money/SPEC.md` (Fiscal state, Invariants)
Release: 1.0, P5a (#1648, #546 item 1)
Research: [Government ledger accounts and fiscal money flows](../docs/research/government-ledger-accounts-2026-12-22.md)

## Summary

#546 item 1 asks for government ledger accounts and Flows so that fiscal policy moves money.
Most of that is decided and built: one wide government account per country in every world
(ADR 0359), the Flows TAX, GOV_TRANSFER and GOV_INTEREST (ADR 0360), spending as transfers by
population (ADR 0361), collection once per tick (ADR 0362), borrowing as a negative balance
(ADR 0363), the account as the debt's only record (ADR 0627), energy wedges (ADRs 0640 to 0642)
and one-off transfers (ADRs 0710, 0711) through it. #546's description predates those rows.

What is left before #949 tables 11 and 12 let a run switch the fiscal system on from the pack:
the 2000 debt has no place to open, since ADR 0627 allows the debt only as the account's balance
and the ledger's money sums to zero; four revenue instruments are charged from pops by population
on a base the caller supplies, which counts tariffs, fuel excises and state-cell profits twice and
makes seigniorage a head tax; interest is charged on a balance this tick's E3 and E4 have already
moved; and no check ties the account to the budget the kernel computed. This RFC decides those,
and confirms the account set and the overdraft rule against the evidence. Every item keeps the
fiscal-off world equal to its status quo but for one layout change (D2, D7).

## Decisions

### D1. Which government ledger accounts exist?

Options:

- A. One wide account per country, as now (ADR 0359): the general government's treasury single
  account, a claim on its currency's mint, which the matrices read as the central bank. No
  subnational accounts until Section 10 gives federal units their own budgets (P6), and no
  separate debt account until bonds are a ledger instrument (P5b, ADR 0627). The tariff rebate
  account stays a collection account (D3).
- B. Two accounts per country now, cash and debt: the debt account would hold minus the debt
  against the cash account's plus, a pair that records nothing a single balance does not until
  there is a bond to hold.
- C. Subnational accounts per province with autonomy (10.3) now: the revenue and debt data of
  tables 11 and 12 are general government, so their split would be invented.

Recommendation: A, because a treasury single account consolidates the government's cash in one
balance held at the central bank (Fainboim Yaker and Pattanayak 2010; Pattanayak and Fainboim
2011), the source statistics are consolidated general government (GFSM 2014), and the account
already sits in the central bank's currency row (ADR 0626).

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0868

### D2. Where does the 2000 debt open, and who holds it?

Options:

- A. One wide debt holders' account per country, opened at load in every world right after the
  government accounts, zero and untouched with the fiscal system off. When the fiscal section opens,
  before the first tick, the government account pays the country's general government gross debt
  at the end of 1999 (table 11) to it under a new Flow GOV_DEBT, a financial transaction with no
  row of the transactions-flow matrix (as MINT and RESERVES). The account is inert in P5a: it
  never spends and only GOV_DEBT moves it. The matrices read it as households; interest still goes
  to pops by dividend share, as system 232 pays it (#546). P5b turns its balance into bond
  holdings by holder class (9.8). A country with no debt figure opens at zero, flagged as the
  pack's imputation flags are.
- B. The pops by wealth hold it: their balances are one month's transactions money, so a stock
  of the order of half a year's GDP would put every pop far above its target balance w* and the
  consumption rule would spend it at tick 1.
- C. The mint holds it: the central bank would own all of the 2000 debt, its interest would come
  back to the government as central-bank profit, and the money anchor's M (minus the mint,
  ADR 0338) would drop by the debt.
- D. Open at zero: no interest on the 2000 stock, so r minus g and debt to revenue start wrong,
  and table 11's debt column goes unused.

Recommendation: A, because every stock needs a counterpart for the matrices to close (Godley and
Lavoie 2007, models PC and LP), A moves no pop's balance and leaves M unchanged, keeps the debt's
one record in the government account (ADR 0627), and gives P5b one balance to split; opening it
in every world follows ADR 0359 and keeps the layout independent of switches, which a branch that
switches fiscal on mid-run needs.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0869

### D3. Who pays each revenue instrument on the ledger?

Options:

- A. Each instrument from its own payer, none by population:
  - personal income and payroll from pops by wage income, VAT from pops by spending, corporate
    tax from the profit pool at E4 (ADR 0362, unchanged);
  - tariffs: with the fiscal system on, E4 moves the rebate account's TARIFF receipts to the
    government account under TAX before the rebate payout, so the rebate pays nothing to pops;
    the instrument's revenue is those receipts, and table 11's tariff column validates them. With
    fiscal off the rebate pays pops by population as before;
  - excises: fuel and carbon are the wedges of system 233 (ADRs 0640 to 0642); the instrument's
    rate covers the other excises only and is taken from pops by spending, as VAT;
  - resource royalties: ad valorem on the tick's sales of each enterprise whose good is in ISIC
    section B, taken from it at E4 before its payout, under TAX; state-enterprise profits reach the
    account only by the state cells' DIVIDEND (ADR 0278), never by the kernel's formula;
  - seigniorage: zero; `with_fiscal` refuses a nonzero rate until the central bank has income,
    which then reaches the government under DIVIDEND.
- B. As now: the four instruments by formula on a supplied base, from pops by population. Counts
  tariffs, fuel excises and state-cell profits twice once table 11's rates are loaded, and takes
  seigniorage as a head tax.
- C. A for tariffs and seigniorage; excises and royalties stay by population until P6.

Recommendation: A, because customs duties are government revenue (GFSM 1151) and the run already
measures them; excises are taxes on products (GFSM 1142, SNA 2008 D.214) whose non-fuel part
falls on household consumption; royalties are rent paid by the extracting enterprise, usually ad
valorem (GFSM 1415; Daniel, Keen and McPherson 2010); central-bank profit transfers are dividends
(GFSM 1412) and the mint earns nothing yet; and a collection with no payer is a silent fallback
(law 13). The matrices keep royalties in the taxes row until a property-income row other than
interest and dividends exists; that is a known simplification against GFSM 1415.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0870

### D4. On which balance is interest charged, and in what order does the tick move the account?

Options:

- A. Interest on minus the account's balance at the start of the tick: the balance less this
  tick's net postings to it, which the ledger's per-tick tally of the fiscal Flows gives
  (`Ledger::track`), so nothing new is stored. The tick moves the account in this order: E3
  one-offs (ADR 0710); E4 state-cell dividends, royalties, the tariff move and corporate tax, by
  enterprise and then country in ID order; system 232, per country in ID order, taxes, then
  transfers, then interest; system 233's wedges. The kernel's revenue for the spending share is
  what E4 and 232 collected; 233's wedges move the debt, not that tick's spending.
- B. As now: interest on the balance system 232 reads, after the tick's one-offs and corporate
  tax.

Recommendation: A, because interest in period t is paid on the stock outstanding at the end of
t-1 (Godley and Lavoie 2007, ch. 4 and 5), which makes it independent of where in the tick a
flow lands; every split is integer and in ID order (largest remainder or the cumulative split of E4) inside
sequential systems, so state and journal hashes stay identical across thread counts.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0871

### D5. What happens when the government account would overdraw?

Options:

- A. Nothing limits it in P5a: the overdraft is the debt (ADRs 0363, 0627); the market limit is
  the spread and default of 9.4, system 237 (P5b), and monetary financing waits for the central
  bank balance sheet (ADR 0363). A balance beyond `i128` halts the tick (ADR 0214).
- B. A ceiling as a share of GDP that cuts spending at the bound: a fiscal rule, which 9.6 leaves
  to the state AI under institutional rules (P6).
- C. Monetary financing past a threshold: contradicts ADR 0363 before the central bank has a
  balance sheet.

Recommendation: A, because no bond market exists to refuse the debt before 237 (Eaton and
Gersovitz 1981; Arellano 2008), and a ceiling fixed now would be a budget rule set ahead of the
institutions that set budgets.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0872

### D6. Which conservation invariants hold, at what tolerance, checked where?

Options:

- A. Exact, in integer minor units, at every tick's end (`EconWorld::end_tick`) and in tests:
  1. The ledger's money sums to zero (unchanged).
  2. Only fiscal Flows move a government account (ADR 0627), the list adding GOV_DEBT; only
     GOV_DEBT moves a debt holders' account, so with fiscal on it holds the opening debt at
     every tick of P5a.
  3. Each country's budget closes: the change of its government account over the tick equals the
     TAX and DIVIDEND it received less the GOV_TRANSFER, GOV_INTEREST and ONE_OFF it paid, and the
     TAX it received at E4 and in 232 equals the sum of the kernel's revenue vector for the tick.
  4. The sector matrices close with the holders' account in households (ADR 0626's checks).
  Tests: `government_budget_equals_its_ledger_postings_every_tick`,
  `debt_holders_account_holds_the_opening_debt`, the existing
  `end_tick_catches_planted_accounting_violations` extended with a planted GOV_DEBT posting after
  load, and `matrices_sum_to_zero_across_rows_and_columns_every_tick`.
- B. Keep the current checks (money sum, flow list): a budget posted twice or not at all passes.

Recommendation: A, because a sector's net lending equals its change in net financial assets
(Godley and Lavoie 2007, ch. 2; Caverzasi and Godin 2015) and the ledger's integer money makes
the identity exact; B leaves the kernel and the ledger free to disagree.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0873

### D7. What does the change do to the journal, the hash domains and the goldens?

Options:

- A. One new Flow, GOV_DEBT = Flow 17 (the unknown-flow test in `sfc.rs` moves to Flow 18), and
  one new account per country after the government accounts. Every world's ledger layout and
  state hash move once, in a reviewed re-bless commit of the implementing PR (a class B golden
  move); journals change only with the fiscal system on. The fiscal snapshot section keeps its tag,
  since the opening debt lives in the ledger; a checkpoint from before the change is refused at
  restore by its account count.
- B. Open the holders' accounts only when fiscal is on, so no golden moves: the layout then
  depends on a switch, against the choice of ADR 0359.

Recommendation: A, because it follows ADR 0359 and moves the goldens once for a layout that no
later switch changes.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0874

## Earlier decisions this touches

- ADRs 0359 to 0363, 0627: kept. D1 and D5 confirm 0359 and 0363; D2 adds a counterpart to the
  debt, not a second record of it, so 0627 stands; D6 extends 0627's check.
- ADR 0362: kept; D3 adds royalties and the tariff move at E4, where 0362 already collects
  corporate tax.
- ADR 0626 (sectors of the ledger's accounts): extended by the holders' account, read as
  households.
- The tariff rebate by population (owner, 2026-10-25): holds with fiscal off; with fiscal on the
  receipts become government revenue, which the spending share pays back as transfers by
  population (ADR 0361).
- #546's description ("nothing moves on the money ledger") is out of date since RFC 0349.

## Shortcuts that stay

- Spending is a held share of revenue and paid as transfers by population until P6 budgets (#546
  item 2, ADR 0361); the government as a buyer waits for the same.
- Interest goes to pops by wealth, not to the holders by class, and its rate is held, not the
  policy rate or a spread (#546 item 3, system 237).
- Nonresident holders of the debt are read as households until P5b.
- EU members keep their customs duties, which in 2000 went mostly to the EU budget, until
  supranational bodies have accounts (10.3).
- Royalties sit in the taxes row of the matrices.

## Spec changes

- 9.6: the treasury single account, the 2000 debt and its holders' account, each instrument's payer,
  interest on the opening balance, no overdraft limit before 237, the budget check (ADRs 0868 to
  0874).
- `specs/money/SPEC.md`, Equations (Fiscal state) and Invariants: the same, with the tests of D6
  (ADRs 0868 to 0874).
