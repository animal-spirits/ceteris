# RFC 0609. Interest on public debt follows the policy rate as debt is renewed

Status: accepted
Date: 2026-12-25
Design sections: 9.4, 9.6, 9.10, 17.1 (P236); money SPEC (Fiscal)
Release: 1.0, P5b (#546, #217)
Research: none of its own; the sources are read below

## Summary

Each government pays the interest rate of 2000 on its debt for the whole run (ADR 0889). A central bank that raises or cuts its rate changes nothing for the treasury. DESIGN 9.10 anchors government yields on the policy rate. This RFC lets the rate on the debt follow it, at the speed
at which old debt is replaced by new. The premium for default risk of 9.4 comes on top once its coefficients are estimated (#859).

## Decisions

### D1. What rate does new debt pay?

Options:

- A. The rate that the debt paid in 2000 plus the change of the country's policy rate since. The rate of 2000 already holds the country's own premium over its policy rate.
- B. A long yield that itself follows the policy rate slowly, as the rate of new firms does (P231). With it the best fit to the United States from 2001 to 2004 is twice as bad (sum of squared errors 1.55 against 0.75).
- C. The policy rate itself. The debt of 2000 did not pay it.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1065

### D2. How fast does the debt take the new rate?

Options:

- A. P236 = 0.35 of the gap a year in every country. In 2000 34.8% of the marketable federal debt in private hands was due within a year (Economic Report of the President 2007, Table B-88), and the share of the gap that fits the average rate the United States paid in fiscal 2001 to 2004 best is
  0.349. The two do not share data.
- B. The inverse of the average maturity, 7.1 years in advanced economies (Kose, Kurlat, Ohnsorge and Sugawara 2017): 0.14 a year. The average hides the bills that are renewed several times a year; the rate would still be 5.1% in fiscal 2004, when the United States paid 4.1%.
- C. A share per country. The World Bank's fiscal space database has the average maturity of bonds for 89 countries and debt due within a year only from 2011.

Recommendation: A, until the pack has C.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1066

## Results

The model's rule with the federal funds rate of January 2000 to September 2004, against interest on federal debt held by the public over the mean debt of the fiscal year (Budget 2006):

| Fiscal year | Paid | Rule |
|---|---|---|
| 2000 | 6.4% | start |
| 2001 | 6.2% | 6.6% |
| 2002 | 5.1% | 5.6% |
| 2003 | 4.3% | 4.5% |
| 2004 | 4.1% | 3.6% |

The published shares of GDP have one decimal, so each paid rate is known to about 0.15 points. Governments still start a run without the debt of 2000 (#1657), so in a run only the debt made since pays.

## Tests

1. A lasting rise of the policy rate raises the rate on the debt by P236 of it in a year; no change moves nothing; the rate stays at 0 or above.
2. The path of the United States above, within 0.6 points in every year.
3. In a run a rate rise raises what a government pays, a run without monetary policy keeps the rate of 2000, and the rates survive a snapshot.

## Spec changes

- 9.4, 9.6, 17.1 (P236); money SPEC, Fiscal. The fiscal section of the snapshot has a new tag, 0x3A6E_6F16.

## References

- Board of Governors of the Federal Reserve System. Federal funds effective rate (FEDFUNDS), monthly; read on FRED.
- Council of Economic Advisers (2007). Economic Report of the President, Table B-88.
- Kose, M. A., Kurlat, S., Ohnsorge, F. and Sugawara, N. (2017). A cross-country database of fiscal space. World Bank Policy Research Working Paper 8157.
- Office of Management and Budget (2005). Budget of the United States Government, Fiscal Year 2006, Analytical Perspectives, Table 16-1.
