# Sources for headship rates by education

Date: 2026-12-14. Issue #1405, the marked shortcut in ADR 0721 (one headship rate across the
education index). Written in a cloud session. "Read" means a page read this session, with the
clause quoted; everything else is marked unverified.

## Question

Is there an open source of household headship (or reference-person) rates by educational
attainment, by country, age and sex, that the pack can bundle or fetch, and if so, how should its
ratios scale the table 50 rates?

## Findings

1. **IPUMS International** (read: international.ipums.org/international/terms.shtml). Its samples
   carry the relationship to head (RELATE) and attainment (EDATTAIN: less than primary, primary,
   secondary, university), so a table could be computed. The terms say "redistribution of the
   data to third parties is prohibited", "Commercial use is strictly prohibited" and use is "for
   scholarly research and educational purposes only". Derived tables are not addressed. An open
   pack that allows commercial reuse conflicts with these terms, which is why `sources.toml`
   already lists it with `commercial_use = false`. Per-sample EDATTAIN coverage is unverified;
   IPUMS notes that the definition of head "differs across samples".
2. **DHS household schedules** (read: dhsprogram.com/Data/terms-of-use.cfm). About 90 low and
   middle income countries, education in four levels. The terms say "micro-level data will not
   be re-distributed, either directly or within any tool/dashboard" and the data may "not be used
   for any marketing or commercial venture". Aggregates are not addressed. STATcompiler's standard
   household tables give the head's sex, not age or education; its licence is unverified (a
   data.gov catalogue record says CC BY 4.0, not DHS's own page).
3. **Eurostat EU-LFS `lfst_hhinded`** (read: ec.europa.eu/eurostat/help/copyright-notice; CC BY 4.0
   there covers editorial content only, while "Reuse of statistical data ... for commercial or
   non-commercial purposes is authorised provided the source is acknowledged" under the
   Commission's reuse decision of 12 December 2011; data for countries other than the EU, EFTA and
   candidates "may not be reused for commercial purposes", which takes in the table's UK rows). It
   counts persons by household type and education (ISCED 0-2, 3-4, 5-8) in about 34 European
   countries from about 2006, with coarse ages (18-24, 25-49, 55-64, 65+). It has no head or
   reference-person dimension, so a headship rate would need an assumption (a single adult heads
   one household, an adult in a couple half of one) that fails for adults living with parents.
4. **Eurostat 2011 census hypercubes** (Regulation 519/2010; licence as in 3). Cross SEX, HST.H,
   EDU and AGE.M. Whether HST.H identifies a reference person is unverified; it appears to be
   family-nucleus status. The year is 2011, outside the model's 1995 to 2005 window.
5. **Others.** LIS: "Use of the microdata for commercial purposes is never permitted" (read).
   Global Living Arrangements Database (Sci Data 2025, doi:10.1038/s41597-025-05787-y): built from
   IPUMS, no headship indicator, data licence on a host unreachable here (unverified). OECD and
   CEPAL/REDATAM: no headship-by-education table found.
6. **Method in the literature.** Headship models take education as dummies in a logit or probit
   (Haurin and Rosenthal 2007, Real Estate Economics 35(4), doi:10.1111/j.1540-6229.2007.00196.x;
   Paciorek 2016, Real Estate Economics 44(1), DOI unverified). The standard household projection
   model, ProFamy (Zeng et al. 2013, Demography 50(3), doi:10.1007/s13524-012-0171-3), carries no
   education. If ratios are ever applied, a shift in log-odds calibrated so the population-weighted
   mean over education reproduces the table 50 rate keeps h in [0, 1] and the table's totals; a
   multiplicative ratio does not (it passes 1 where h is high, older men).

## Conclusion

No open source gives headship by education for the world. The two sources that identify the head
by education bar redistribution and commercial use; the one reusable source does not identify the
head and covers Europe only, so a gradient from it would make education matter in Europe because
of data availability, not behaviour. The flat index stays, as ADR 0721 marks it, and #1405 stays
open as the shortcut's tracker. It is unblocked by either a new open source or written permission
from IPUMS or DHS to publish a derived table, which is a request in the owner's name.

Negative result: the Eurostat proxy was considered and rejected for the reasons in finding 3.
