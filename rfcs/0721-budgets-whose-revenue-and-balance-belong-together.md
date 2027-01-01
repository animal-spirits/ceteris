# RFC 0721. Budgets whose revenue and balance belong together

Status: accepted
Date: 2027-01-01
Design sections: 9.6, 16
Release: 1.0, P5a (#2193)
Amends: RFC 0545 D4 and D6, RFC 0578 D3

## Summary

Primary spending is total revenue less the primary balance (ADR 0888). That holds only where both are of one government in one year. The sources of 2000 break it in five ways, and two of them stopped the build: the United Arab Emirates and Kuwait came out with negative spending. This RFC says when revenue and balance belong together, and what gives the spending where they don't.

| What is wrong | Example, percent of GDP |
|---|---|
| Revenue of another year | Kuwait: revenue 43.8 in 1998, balance 52.7 in 2000, after the oil price had doubled |
| Revenue of another government | United Arab Emirates: 6.5, which fits the federal budget alone, against a balance of 10.7 for the emirates too |
| A donor's revenue | Saudi Arabia, Qatar and Oman take the taxes of Israel, 34. The workbook of the balances has their tax revenue at 4, 3 and 2 on average over 1990 to 2016 |
| A unit that changed | Sudan: revenue 799 in 1999. Venezuela: consumption 0.0 |
| A donor's balance | Iran: revenue 21.2 less Algeria's 12.5 leaves 8.8, less than its government consumed |

No source of total revenue with oil income in 2000 has a licence that allows our use. UNU-WIDER's GRD, the IMF's GFS, the Global Macro Database and UNdata are all barred.

## Decisions

### D1. When is spending revenue less the balance?

- A. Where total revenue is general government's (Eurostat, OECD), or else is of the year of the balance and the difference pays at least for what the government consumed. A share of GDP below 1 or above 100 percent counts as missing.
- B. Wherever there is a total, as now.

Recommendation: A. In the 22 countries whose general government reports both, revenue less the balance is within about 2 points of GDP of the reported spending, but for Iceland (5.6), Australia (4.3) and Norway (3.4). Where the World Bank has revenue of the same year, the median gap to the country's own accounts is 6 percent over 35 countries. The widest gaps were Bhutan, Mali and Nicaragua, whose grants are missing from revenue, and consumption finds such cases.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1312

### D2. What is spending where they don't belong together?

- A. Government consumption of 2000 (WDI NE.CON.GOVT.ZS) times what the country's own central government accounts show it spends for each unit it consumes, in their latest year from 1995: expense and net investment less interest. Without such accounts the middle ratio of the countries that have them and no general government accounts, 1.38 over 51 countries. Revenue outside the instruments is then what pays for that spending and leaves the balance. Where consumption is missing too, a donor's.
- B. The same with a donor's ratio.
- C. A ratio fitted on consumption, income, oil rents, health spending or region.
- D. A donor's level of spending.
- E. Keep the level at or above zero. It hides the fault.

Each way was tried on the countries with accounts, leaving out the one it predicts. The gaps are in logs.

| Way | Countries | Root mean square | Median |
|---|---|---|---|
| A, own accounts one to four years earlier | 61 to 71 | 0.10 to 0.15 | 0.03 to 0.07 |
| A, middle ratio | 52 | 0.234 | 0.145 |
| B | 52 | 0.327 | 0.207 |
| C, the best of six | 52 | 0.227 | 0.149 |
| D | 74 | 0.513 | 0.358 |

Recommendation: A. A fit does no better than one number.

Where taxes of the year are measured and only the rest of revenue is missing, that rest stays a donor's (ADR 0982), since the rest is the smaller part: over 79 countries the median gap of the level is 0.13 that way and 0.24 by consumption. An oil state is the exception, since there the rest is the oil.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1313

### D3. Whose taxes does a country without any take?

- A. Those of the closest country by income in its region, as now, but among all countries with taxes, the World Bank's too, and an oil state's only from oil states: oil and gas rents above a tenth of GDP.
- B. As now, from the OECD's Revenue Statistics alone.
- C. A donor's taxes scaled to the workbook's average tax revenue. It is the closest, but the average runs from 1990 to 2016, and nothing from after the origin enters the pack (ADR 0812). It serves as the check here.

| Way | 43 countries without taxes, against the average | The 11 oil states among them |
|---|---|---|
| A | 0.60 | 0.62 |
| A without the oil rule | 0.61 | 0.83 |
| B | 0.94 | 1.40 |

Root mean squares of log gaps. A limit of 5 or 15 percent instead of 10 gives 0.60 for all.

Recommendation: A. Saudi Arabia and Oman now take Bahrain's taxes, 3 percent of GDP, and Qatar those of the Emirates.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1314

### D4. What is the balance where the workbook has none?

- A. The one of the country's own central government accounts of the origin year, else a donor's.
- B. A donor's, as now.

Recommendation: A, because a balance swings from year to year and a donor's has nothing to do with it. Iran gets a surplus of 1.2 percent of GDP in place of Algeria's 12.5.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1315

## Limits

The build stops and names every country whose primary spending is not above zero and at most GDP.

## Results

The builder of this PR on the source files as fetched in December 2026, for the 194 economies that the World Bank gives an income, 2027-01-01. The mining shares and the shadow economy were stand-ins, which the levels below don't use.

- Every economy gets a budget. Spending is below the government's own consumption in two, Timor-Leste, whose consumption is above GDP in the source, and Vanuatu.
- Against the central government accounts of 2000 in 39 countries the median gap is 0.11. The wide ones, Argentina, India, Kazakhstan and El Salvador, spend more as general government than as central government.
- Against primary spending of 2000 in the IMF's notices, read for this check and not used in the pack (total spending less the workbook's interest where a notice has no primary balance):

| | Here | IMF |
|---|---|---|
| Kuwait | 34 | 40 |
| Saudi Arabia | 36 | 30 |
| United Arab Emirates | 27 | 33 |
| Oman | 26 | 34 |
| Libya | 25 | 31 |
| Gabon | 13 | 16 |
| Nigeria | 16 | 32 |

Nigeria is the worst. It has no consumption in the source and takes a donor's.

## What it does not do

- It adds no tables to a pack. They need an owner-side build (#2193).
- The overall balance without a primary one is not used, as in Hong Kong.

## Spec changes

- 9.6: total revenue and primary spending (ADRs 1312 to 1315).
- 16.1: the World Bank row gains three series (ADR 1313).
- `specs/money/SPEC.md`: Pack tables.

## References

- Kose, M. A., Kurlat, S., Ohnsorge, F. and Sugawara, N. (2017). A cross-country database of fiscal space. CAMA Working Paper 48/2017.
- International Monetary Fund, Public Information Notices 03/2, 02/121, 03/30, 02/127, 05/28, 02/50 and 03/1.
