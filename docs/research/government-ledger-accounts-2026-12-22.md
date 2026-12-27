# Government ledger accounts and fiscal money flows

Date: 2026-12-22. Issue #1648 (#546 item 1). Feeds RFC 0542.

## Question

#546 (opened at the wiring of system 232, #528) says that taxes, spending and interest are booked
in the government account and the SFC matrices only, so nothing moves on the money ledger. That
is no longer the code. RFC 0349 (ADRs 0359 to 0363) opened one wide government account per
country in every world and the Flows TAX, GOV_TRANSFER and GOV_INTEREST; RFC 0454 (ADR 0627) made
that account the debt's only record; RFC 0461 (ADRs 0640 to 0642) and RFC 0481 (ADRs 0710, 0711)
pay energy wedges and one-off transfers through it. `systems/policy.rs` (`fiscal`) and
`systems/e4_distribute.rs` post every fiscal payment on the ledger today.

What the ledger money of the fiscal system still lacks, before #949 tables 11 and 12 let a run
switch it on from the pack:

1. The 2000 debt. Table 11 carries each country's debt in 2000, and the government account opens
   at zero. Under ADR 0627 the debt can only enter as the account's balance, and the ledger's
   money sums to zero, so the opening debt needs a counterpart account.
2. Four of the eight revenue instruments (tariffs, excises, resource royalties and state-enterprise
   profits, seigniorage) are charged by the kernel's formula on a base the caller gives and taken
   from pops by population (`fiscal`, the `other` sum). The run already collects tariffs on the
   ledger (TARIFF into the rebate account, paid back to pops at E4), energy excises (system 233,
   TAX) and state-cell profits (E4, DIVIDEND), so table 11's rates would count those three twice.
   Seigniorage taken from pops is no fiscal flow at all.
3. Interest is charged on minus the account's balance as system 232 reads it, after this tick's
   E3 one-offs and E4 corporate tax have moved it.
4. Nothing bounds the overdraft, and the end-of-tick check tests only which flows touch the account,
   not that the account moves by the budget the kernel computed.

## Findings

1. **One account per country is the treasury single account.** A treasury single account is a
   unified structure of government accounts that consolidates the government's cash in one
   balance (Fainboim Yaker and Pattanayak 2010, IMF WP/10/143; Pattanayak and Fainboim 2011, IMF
   Technical Notes and Manuals 11/04). It is normally held at the central bank. In the run every
   ledger balance is a claim on its currency's mint, which the sector matrices read as the
   central bank (ADR 0626), so the government account already is a TSA at the central bank.
   Revenue statistics in table 11 (UNU-WIDER GRD) and the debt series (IMF, World Bank fiscal
   space) are general government, consolidated across levels; GFSM 2014 consolidates general
   government into one sector for this reason. Subnational accounts add nothing until Section 10
   gives federal units budgets of their own (P6). A second account per country for debt, apart
   from the cash, has no instrument to hold until bonds are a ledger instrument (P5b, ADR 0627).

2. **The opening debt needs a holder, not a new record.** In Godley and Lavoie (2007, chapters 4
   and 5, models PC and LP) government bills are held by households and the central bank, and
   every stock has a counterpart in another sector; the balance-sheet matrix closes only so.
   Four counterparts are possible on a money-only ledger:
   - the pops, by wealth: their balances are one month's transactions money (pops are endowed
     with a month's dividends at load), so adding debt of the order of half a year's GDP would
     push every pop far above its target balance w* and the consumption rule would spend it at
     tick 1, a demand shock with no counterpart in 2000;
   - the mint: the central bank would hold all of the 2000 debt, its interest would return to the
     government as central-bank profit (GFSM 2014 1412), and the money anchor's M, minus the mint
     (ADR 0338), would drop by the debt at load;
   - nothing (open at zero): no interest on the 2000 stock, which was 2 to 4 percent of GDP in
     many OECD countries around 2000 (order of magnitude from OECD Economic Outlook general
     government net interest; not re-checked for this study), so r minus g and debt to revenue
     start wrong;
   - one inert account per country holding the stock: money is conserved, no pop's balance moves,
     M is unchanged (it is minus the mint), and P5b converts that account's balance into bond
     holdings by holder class (Arslanalp and Tsuda, 9.8). The holders in 2000 are mostly domestic
     financial institutions whose ultimate owners are households, and nonresidents; until P5b
     splits them the households sector is the closer single reading, and interest already goes to
     pops by wealth.

3. **Each revenue instrument has its own payer on the ledger.**
   - Customs duties are tax revenue of government (GFSM 1151). The run's TARIFF flow is the
     measured duty, so with the government's accounts on, the rebate account's receipts belong to
     the government account; charging table 11's tariff rate again would count them twice.
   - Excises are taxes on particular products, motor fuels, tobacco and alcohol among them (GFSM
     1142; taxes on products, SNA 2008 D.214). Fuel and carbon excises are the energy wedges of
     system 233 (ADRs 0640 to 0642). The rest fall on household consumption, so their base is pop
     spending, as VAT's is (ADR 0362), not population.
   - Royalties on subsoil resources are rent, property income of the government, not taxes (GFSM
     1415: "These payments are often described as 'royalties,' but they are rents"), accruing with
     extraction. Most petroleum and mineral royalty regimes are ad valorem on the value extracted
     (Daniel, Keen and McPherson 2010, known, not re-read). The payer is the extracting enterprise
     (ISIC section B), not the pops.
   - State-enterprise profits and central-bank profit transfers are dividends (GFSM 1412: "profits
     of central banks transferred to government units"). State-cell profits already reach the
     account under DIVIDEND at E4 (ADR 0278, #533). Seigniorage is the central bank's income on
     the money it issues and reaches the government only as such a transfer; the run's mint earns
     nothing until the central bank balance sheet exists, so there is nothing to transfer.
   - Employer social contributions are a separate GFSM item (1212), but their incidence falls
     largely on wages (Gruber 1997, Chile, full shifting to wages), so taking payroll from pops by
     wage income (ADR 0362) stands.

   The GFSM codes above were read in the GFSM 2001 text of chapter 5 (paragraphs 5.49, 5.60, 5.86,
   5.93); GFSM 2014 keeps the same codes for these items (known, not re-read for this study).

4. **Interest accrues on the stock outstanding over the period.** In Godley and Lavoie's models
   interest paid in period t is the rate of t-1 on the bills outstanding at the end of t-1, so the
   period's own flows earn nothing in it. The run reads the balance at system 232, after the E3
   one-offs and E4 corporate tax of the same tick. The opening balance is the account's balance
   less this tick's net postings to it, which the ledger's per-tick tally gives without a second
   record (`Ledger::track`, `Ledger::tally`).

5. **No borrowing limit exists without a bond market.** A ceiling on the overdraft would be a
   fiscal rule; spec 9.6 leaves budgets to the state AI under institutional rules (P6), and the
   market limit on borrowing is the spread and default of 9.4 (Eaton and Gersovitz 1981; Arellano
   2008), system 237 in P5b. Monetary financing, an overdraft at the central bank that EU law
   forbids (TFEU Article 123), is already reserved to the central bank balance sheet (ADR 0363).
   Until then the account's overdraft is the debt, as ADR 0627 reads it, and an amount beyond
   `i128` halts the tick (ADR 0214).

6. **Conservation checks.** The ledger's money already sums to zero at every tick (exact), the
   matrices close (ADRs 0623 to 0626, `p5_sfc.rs`), and only fiscal flows move a government
   account (ADR 0627). What no test asserts: that the account moves by exactly the budget the
   kernel computed. Stock-flow consistency asks that each sector's change in net financial assets
   equals its net lending (Godley and Lavoie 2007, ch. 2; Caverzasi and Godin 2015), which for the
   government is the identity revenue less spending less interest equals the change in its
   account, exact in integer minor units.

## What the evidence settles

- The account set stays one TSA per country (general government); no subnational or debt accounts.
- The 2000 debt opens as the account's overdraft against one inert holders' account per country,
  households sector, opened in every world (the ADR 0359 precedent keeps the layout independent
  of switches, which a forked branch that switches fiscal on needs).
- Tariffs are the TARIFF receipts, moved from the rebate account; non-energy excises from pops by
  spending; royalties ad valorem from section-B enterprises; state-enterprise profits by
  DIVIDEND only; seigniorage zero and refused until the central bank has income.
- Interest on the tick's opening balance.
- No overdraft ceiling before 237; the budget identity becomes an exact end-of-tick check.

## Not verified

- The interest-to-GDP range around 2000 is an order of magnitude from memory of OECD Economic
  Outlook tables, not re-read.
- Daniel, Keen and McPherson (2010) on ad valorem royalties, and the GFSM 2014 codes, are cited
  from knowledge; the GFSM 2001 chapter 5 text was read.
- Godley and Lavoie (2007) and Caverzasi and Godin (2015) are cited from knowledge of the texts.
