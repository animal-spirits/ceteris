# RFC 0608. Depositors run on weak banks

Status: accepted
Date: 2026-12-25
Design sections: 9.1, 9.3, 9.11, 17.1 (P232 to P235); money SPEC (Banks)
Release: 1.0, P5b (#575)
Research: none of its own; the sources are read below

## Summary

DESIGN 9.11 names runs as a channel of contagion. In the model a bank can roll over more bad loans than it has capital, and its depositors stay. This RFC lets them
leave: a bank that has lost much of its capital may be run, its central bank fills the gap, and it stops renewing loans until the gap is closed.

## Decisions

### D1. Which banks are run?

Options:

- A. Weak banks only. A bank may be run while its capital ratio, net of the bad loans it has rolled over, is P232 = 36% or more below its target. Baron, Verner and Xiong (2021; NBER
  26908) study 46 countries from 1870 to 2016: panics began on average 7.5 months after bank equity crashed, when it had lost 36%, and panics without an equity crash had no
  significant effect on output or credit. In the runs of 1863 to 1934 strong banks survived, and the shrinkage of banks that survived a run is small and insignificant for the strong ones (Correia, Luck and Verner 2026).
- B. Any bank, by a sunspot (Diamond and Dybvig 1983). A run on a sound bank in India took 11% of its deposits in a week, and activity was back to normal within days (Iyer, Puri and Ryan
  2016), so at a monthly step it leaves nothing.
- C. No runs.

Recommendation: A. P232 comes from the market value of equity and the model has book values, so counting the bad loans that the bank has not written off is what makes the two comparable.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1061

### D2. When does the run come?

Options:

- A. By chance, P233 = 0.24 a year, on all weak banks of the country together. Of the 143 crash episodes in Baron, Verner and Xiong's sample, 34 came with a panic, and both are episodes of a country's banking system. One draw a
  month for each country with a weak bank, on a stream of its own (14.4), so an ensemble shows how likely a run is.
- B. As A with a draw for each bank. With five weak banks some run would come in 75 of 100 years instead of 24, and almost never on all of them.
- C. At once when the threshold is passed. Three quarters of the equity crashes in the data had no panic.

Recommendation: A, as DESIGN 9.11 asks. The sample gives a chance per episode; taking an episode for a year is an assumption.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1062

### D3. How much leaves, and who pays?

Options:

- A. P234 = 19.2% of the bank's deposits, the fall of deposits in the four years after a run in 184 countries from 1800 to 2022 (Jamilov, Koenig, Mueller and Saidi 2024). The central bank lends the bank as much. Its lending in 151 crises
  peaked at a median 20.2% of deposits and foreign liabilities (Laeven and Valencia 2018), a second source for the same size. Households then hold the central bank's money instead of a deposit. No ledger account moves, so a run does not turn
  savings into spending.
- B. As A, but the money moves to the households' accounts. Without the buffer-stock rule they would spend it the next month and a run would raise demand.
- C. No lender of last resort: the bank closes. The model has no bank closures, and a government already steps in after P227.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1063

### D4. What does the bank do then?

Options:

- A. Until its loans have shrunk by what the central bank lent, it makes no new loan and does not renew those that mature, one part in P235 = 12.8 a month: new business loans of United States banks ran for 389 days on
  average in 2000 (Federal Reserve, survey of terms of business lending). The enterprises pay in proportion to their loans, as with any repayment (ADR 1041), and one that is overdrawn by it cuts its orders (ADR 1043). Another run can
  come only after that.
- B. It pays more for its funding and lends on. In the data credit falls: 9.1 points of GDP in three years after a crash with a panic, 3.4 after one without.

Recommendation: A. The section `section.capital` holds the lending, so without it a run changes the balance sheets and nothing else.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1064

## Results

Measured 2026-12-25 on the CI pack over five years with border costs doubled, with capital, the order rule, entry and exit, fiscal and banks on and US bank terms in every country, two seeds, against
the same run without this RFC.

- Two runs come in five years on each of two seeds, all in small countries whose enterprises trade most: Bulgaria and Portugal on one, Malta and Slovenia on the other. In three of the four every bank of the country was run; in Portugal one was weak.
- Where every bank is run, loans to enterprises are 15% to 16% below the twin's within a year, and 11% below after four and a half years. One small bank costs Portugal 1.7%. In the data a panic comes with 5.7 points of GDP more credit lost in three years.
- Investment orders move both ways by quarter, with no clear fall: enterprises pay the loans from cash they hold, so few are overdrawn. World output, orders and prices are the same to three digits.
- In the test world a run on the largest bank leaves the country's loans 5.8% lower after a year and its orders 0.06% lower.

## Known limits

- A run does not reach sound banks: interbank claims are not in the model yet.
- Deposit insurance has no lever. It made runs less likely to become systemic (Jamilov and others: 0.39 against 0.68 before 2007), and P233 averages over countries with and without it.
- Foreign-currency deposits and the central bank's own limits, such as a peg, play no part.

## Tests

1. A bank is weak at the threshold and not above it, and not while its central bank funds it.
2. A run takes P234 of one bank's deposits, the central bank's row carries it, the matrices close, no money moves, only weak banks are run, and over 12 seeds the runs come about as often as P233 says.
3. The bank renews and makes no loan until the run is paid for, and lends again after.
4. In a run with investment, enterprises owe and order less than in a twin without the run.
5. A run survives a snapshot.

## Spec changes

- 9.1, 9.3, 9.11, 17.1 (P232 to P235); money SPEC, Banks. The banks section of the snapshot has a new tag, 0x3A6E_6F1C, and the event log is written with banks on.

## References

- Baron, M., Verner, E. and Xiong, W. (2021). Banking crises without panics. Quarterly Journal of Economics 136. Read as NBER working paper 26908.
- Board of Governors of the Federal Reserve System. Survey of terms of business lending (E.2), weighted-average maturity of commercial and industrial loans, all commercial banks (EDANQ), 2000: 376, 411, 394 and 374 days; read on FRED.
- Correia, S., Luck, S. and Verner, E. (2026). Bank runs with and without bank failure. arXiv 2601.20285.
- Iyer, R., Puri, M. and Ryan, N. (2016). A tale of two runs: depositor responses to bank solvency risk. Journal of Finance 71.
- Jamilov, R., Koenig, T., Mueller, K. and Saidi, F. (2024). Two centuries of systemic bank runs.
- Laeven, L. and Valencia, F. (2018). Systemic banking crises revisited. IMF working paper 18/206.
