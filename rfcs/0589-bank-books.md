# RFC 0589. Banks: loans, losses and the zombie share

Status: accepted
Date: 2026-12-24
Design sections: 7.4, 9.1, 9.11, 14.2, 17.1; money SPEC (Banks, Pack tables)
Release: 1.0, P5b (#575, first slice of F1)
Research: none; builds RFC 0352 (ADRs 0367 to 0369)

## Summary

In a run, an enterprise's loss is an overdraft at no interest, and what goes beyond three months of its sales (P148) is charged at once
to the country's households as its owners (ADR 0112). Nobody lends, and nobody can hold a bad loan. `section.banks` gives each
country the five archetypes of 9.11. They hold its enterprises' loans, earn interest, bear the losses and keep
capital against them. The share of bad loans they roll over because a write-off would break their capital minimum is `z_b`
(ADR 0368), which firm entry and exit (#535) wait for.

## Decisions

### D1. How do banks sit on the money ledger?

A balance below zero on the ledger is already a claim of the banking system, and one above zero its debt.

Options:

- A. One bank account per country, opened by the switch. An enterprise's overdraft is its negative balance, as now. The loans of the
  opening year (term loans) and the deposits that fund them are a book beside the ledger, so the account holds equity plus deposits less term
  loans, and it opens empty. The archetypes split that account in the book.
- B. A loan account per enterprise and bank, and deposits as pops' balances. The 2000 stock of deposits is many months of income; pops spend
  their balances, so opening it would raise demand at once.
- C. Books only, with no ledger account. Money paid as interest would then leave the ledger.

Recommendation: A. No balance moves at the opening, off worlds have no new account, and the identity is checked every tick.

Term loans stay at their opening value: new lending for investment is ADR 0231's funding order, a later slice.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1019

### D2. What do borrowers pay and where does it go?

Options:

- A. Each archetype's 2000 loan rate on term loans and overdrafts, moved one for one with the policy rate since the opening. The bank pays its funding
  rate, moved alike, on deposits, and its running costs net of fees. Both reach households through the profit pool, after corporate tax, and its
  dividends before it. An overdraft beyond the loss cap earns the bank nothing, as US banks report such loans (nonaccrual).
- B. Interest on everything, bad loans too. Bad debt then compounds at 8% a year, and the bank books income it will never receive.
- C. No interest until the asset markets of 9.9 exist.

Recommendation: A. The full and immediate pass-through is a shortcut until it has a source (#575).

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1020

### D3. Who bears a loss beyond the cap?

ADR 0368 defines `z_b`. This fixes the arithmetic.

Options:

- A. The bank writes off `R = min(X, (E - m W) / (1 - m))` of the bad debt `X` and rolls the rest over; `z_b = 1 - R / X`. `E` is its capital
  after the month's income and costs, `W` its term loans and overdrafts at the 100% weight of claims on the private sector, and `m` the
  8% of the 1988 Basel Accord, in force in 2000. Owners pay nothing, as limited liability has it. Countries without a book keep ADR 0112's rule.
- B. The bank writes off everything and goes below its minimum. There is then no forbearance and `z_b` is 0.

Recommendation: A, ADR 0368 as written.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1021

### D4. What does a bank pay its owners?

Options:

- A. What leaves its capital closing 34.5% a year of the gap to its 2000 ratio, and nothing that would take it below the minimum. Berger, DeYoung,
  Flannery, Lee and Oztekin (2008) find that US bank holding companies hold targets well above the minimum and close 28% to 41% of the
  gap a year; 34.5% is the middle (P218).
- B. All profit, always. A loss is then never made good.
- C. Nothing until the ratio is back. Faster than the evidence.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1022

### D5. What does the pack carry?

Options:

- A. `econ_banks`: per country and archetype, loans to enterprises at the end of 1999 over 2000 GDP, total capital over risk-weighted assets, and the
  loan, funding and net cost rates of 2000. A country without national accounts data has zero rows and no banks (ADR 0369). A country's loans go to its
  enterprises by base gross operating surplus, which pays the interest.
- B. Hard-coded values for the few countries read so far.

Recommendation: A. The table waits for its sources on the Mac (#949); until then the switch is refused by name, as for the fiscal tables.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1023

## Data

The United States, read on 2026-12-24 and used by the tests. Loans to nonfinancial business at the end of 1999: banks 1,168.5 billion dollars, finance companies 391.1,
savings institutions 16.7 (Federal Reserve Z.1 of 2001-03-09, L.102 to L.104), 16% of GDP. Rates and capital: FDIC Quarterly Banking
Profile, fourth quarter 2000, full year, by asset size.

| Archetype | Read from | Share of loans | Capital over risk-weighted assets | Loan rate | Funding rate | Net cost |
|---|---|---|---|---|---|---|
| Global systemic | banks above $10bn | 0.52 | 11.48% | 8.20% | 4.46% | 0.91% |
| Domestic universal | banks $1bn to $10bn | 0.10 | 12.81% | 8.48% | 4.20% | 1.40% |
| Regional | banks below $1bn, savings institutions | 0.13 | 14.88% | 8.49% | 3.97% | 2.28% |
| State-owned | none | 0 | | | | |
| Nonbank lenders | finance companies | 0.25 | 12.81% | 8.48% | 4.20% | 1.40% |

Banks' loans are split by size in proportion to assets, since the Profile gives business loans only in total. The rates are yields on all earning assets, and
finance companies take the middle banks' values; both are stand-ins for the tests, not pack values.

## Results

CI pack, the US row in every country, border costs times 2 from month 0, 120 months; commit of this PR, 2026-12-24:

- Without a shock no enterprise overdraws, no bank loses capital, and output stays within 0.004% of the run without banks over five years. The
  difference is interest that leaves profits before foreign owners are paid.
- With it, three countries' banks roll over most of their bad loans from month 2: overdrafts reach 24% of a year's GDP in one and 92% in another within a year. The bad
  loans take five to ten years to clear.
- World output with and without banks differs by less than 0.01%. Nothing yet reads `z_b`: rolled-over enterprises already ran on in
  this model, and only entry, exit and lending limits will tell them apart.

ADR 0353's count of kernels without a path from a run stays at five: banks land with their switch and a passing switch-on test (#1094, D1).

## Tests

1. The books open at the table's ratios and move no balance; the sector matrices close every tick, banks included (`bank_balance_sheets_close_every_tick`).
2. In a calm month a bank's capital stays put and all it earns is paid out.
3. A bank at its 2000 ratio writes a loss off from its capital and owners pay nothing; one just above the minimum rolls most of it over and stays above the
   minimum; with its capital restored it writes the rest off (ADR 0202's test).
4. A point on the policy rate raises the interest paid by a point of the loans.
5. Snapshot, `money_scale` and a currency-union entry keep the books equal to the ledger.
6. On the CI pack the switch moves prices and quantities under a border shock.

## Later slices of #575

1. The monthly fixed-point loop of 9.7 and the four contagion channels.
2. Lending that tightens as capital runs short, and ADR 0231's funding order for investment.
3. Deposit insurance and the safety net.
4. Term loans of enterprises that exit (with #535).
5. Pass-through of the policy rate from data.

## Spec changes

- 7.4, 9.1, 9.11, 14.2, 17.1 (P218); money SPEC: Pack tables, Banks, System order, Invariants, Parameters.

## References

- Basle Committee on Banking Supervision (1988). International Convergence of Capital Measurement and Capital Standards.
- Berger, A. N., DeYoung, R., Flannery, M. J., Lee, D. and Oztekin, O. (2008). How do large banking organizations manage their capital ratios? Federal Reserve Bank of Kansas City RWP 08-01.
