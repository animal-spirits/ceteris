# RFC 0671. How fast people change the inflation they expect

Status: accepted
Date: 2026-12-28
Design sections: 12.2, 17.1; money SPEC (Expectations), trade SPEC (P45); replaces ADR 0486, gives ADR 0485 its number
Release: 1.0, P5a (#852)
Research: none of its own; the sources are read below

## Summary

Prices and wages follow the inflation that people expect, which moves each month by a share of the last month's surprise: P45, 0.6% (ADR 0019). ADR 0486 would fit that share to two surveys of professional forecasters, whose files only an owner-side machine can fetch. Others have fitted the same rule to surveys and published what they found. This RFC takes P45 from them and ends the wait for the files.

## Evidence

The rule of ADR 0019 looks at one thing, the level of inflation: `pi^e <- pi^e + g (pi - pi^e)`. A gain `q` a quarter is `1 - (1 - q)^(1/3)` a month.

The same rule:

| Source | Fitted to | As printed | A month |
|---|---|---|---|
| Cieslak and Povala 2015, p. 2865 | surveys of expected inflation in the United States | 0.987 of the old value kept a month | 0.013 |
| The same, on the values used before | the literature on it, among them Kozicki and Tinsley 2001 and Orphanides and Williams 2005 | 0.974 to 0.995 | 0.005 to 0.026 |
| Markiewicz and Pick 2014, Table 2, adaptive expectations | US Survey of Professional Forecasters, consumer prices, 1981 to 2012 | 0.086 a quarter | 0.0295 |

Another rule, in which people re-estimate how inflation follows from its own past. Its gain is how fast they revise that equation. The equation itself already lets them follow last month's inflation, so its gain is the lower of the two for the same people (Markiewicz and Pick have 0.002 to 0.004 a quarter for it, beside 0.086):

| Source | Whose expectations | A month |
|---|---|---|
| Milani 2007, where P45's 0.006 has its nearest support | the United States, with the whole economy estimated | 0.0061 |
| Branch and Evans 2006, Table 1 | US Survey of Professional Forecasters, 1981 to 2002 | 0.0116 |
| Strobach and van der Cruijsen 2015, Table 5.3 | households of six euro countries, 1991 to 2013 | 0.0012 to 0.0305, middle 0.0046 |

So 0.006 lies inside what has been used, near its low end, and below both values that were fitted to surveys with this rule.

## Decisions

### D1. What is P45?

Options:

- A. 0.013 a month, the value fitted to surveys for this rule, with a range of 0.005 to 0.030.
- B. 0.006, as now, the owner's start value of 24 October. Its sources are a rule that this one is not (Milani 2007) and a gain that falls with the years of data (Poledna and others 2023).
- C. 0.030. One study, whose years hold the disinflation of the 1980s.
- D. Our own fit to the two surveys (ADR 0486). It repeats what others have done, on fewer years, and waits for files that cannot be fetched here, one of them without a licence to ship.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28. 0.006 was his start value of 24 October and every stored result moves, so it merges only with his approval of them.
Row: ADR 1207, which replaces ADR 0486

### D2. What gain has a freely falling currency?

ADR 0485 gives such a currency a gain read from Cagan (1956). Cagan's table could not be read from here.

Options:

- A. 0.17 a month (standard error 0.02), which Moffatt and Salies (2003, Table 1) fit to Hungary's prices and money of 1921 to 1925 with the same rule.
- B. P45 until Cagan's table is read. Expected inflation would then lag a hyperinflation by years.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1208

No run reads it yet: every float takes P45, since nothing in the model says when a currency starts or stops falling freely. That rule is #1949, and the value gets its register row with it.

### D3. What gain has the return that new firms expect?

With `section.entry_exit` on (off by default), an entrant's expected return also moves at P45. That is an expectation of profits, and the surveys above ask about inflation.

Options:

- A. It keeps 0.006 under a name of its own, P317. That is the gain of firms that learn from all they have seen, as those of Poledna and others (2023) do for growth and inflation: 0.004 to 0.006 a month on their sample.
- B. It follows P45. Firms then enter and leave twice as fast in a boom, for a reason that has nothing to do with them. On the test world their size moves by 6% in two years where RFC 0590's test allows 5%.
- C. P226, 0.6 a quarter, which the investment rule takes for the next year's output and returns (ADR 1044). An entrant looks at the seven years that a firm lives, not at one.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1210

## Pass criteria

Written before any run at another value than 0.006.

1. CI pack, the rate-rise test of the money milestone, the same members at 0.006 and at the new value: no check that passes at the first fails at the second.
2. A calm run of 50 years: jobs within a tenth of a percent, and no country's inflation beyond the record's (`swings_report`).
3. Borders a quarter dearer: prices stay calm for ten years (`dear_borders`).
4. The price rule stays inside its stability region (`steady_state`).

If 0.013 fails one of them, P45 stays at 0.006 and the miss is written down here.

## Results

CI pack and fixture, 2026-12-28, on the build of RFCs 0666 and 0670.

1. Met. Four members, with and without banks: every check has the same verdict at 0.006, 0.013 and 0.030. Household purchases without banks fail at all three, lower in 3, 2 and 2 of the four members. The answer to the rise grows a little with P45, here with banks:

   | P45 | Output at its lowest, month 24 | Prices, mean of the check's months | Credit, the same |
   |---|---|---|---|
   | 0.006 | -0.29% | -0.18% | -0.16% |
   | 0.013 | -0.31% | -0.20% | -0.18% |
   | 0.030 | -0.34% | -0.25% | -0.22% |

2. Met. Over 50 calm years output and jobs differ by at most a hundredth of a percent and price levels by 0.07%. `swings_report` passes.
3. Met. `dear_borders` passes.
4. Met. `steady_state` and the stability tests of `ceteris-calibrate` and `ceteris-econ` pass.

The stored results of `p2-econ`, `p3-workbench` and `pack-ci-state` move.

A calibration solves for a state at rest, where nobody is surprised, so P45 does not enter it. The static digest writes the new default as it wrote the old one, and calibrated packs and fit caches stay valid. A run that sets 0.006 itself gets a digest of its own.

The survey check of ADR 0487 still needs the survey files. It is a report until the calibration milestone, so #852 moves there with what is left of its list.

## Known limits

- One gain for all floats. The estimates for households differ by a factor of 25 between countries, and nothing here says why.

## Spec changes

- 12.2; 17.1: P45's value, range and source, and P317.
- money SPEC, Expectations and the parameter table; trade SPEC, P45.

## References

- Branch, W. and Evans, G. (2006). A simple recursive forecasting model. Economics Letters 91.
- Cieslak, A. and Povala, P. (2015). Expected returns in Treasury bonds. Review of Financial Studies 28(10).
- Markiewicz, A. and Pick, A. (2014). Adaptive learning and survey data. DNB Working Paper 411.
- Milani, F. (2007). Expectations, learning and macroeconomic persistence. Journal of Monetary Economics 54(7).
- Moffatt, P. and Salies, E. (2003). A note on the modelling of hyper-inflations. City University Discussion Paper 03/02.
- Poledna, S., Miess, M., Hommes, C. and Rabitsch, K. (2023). Economic forecasting with an agent-based model. European Economic Review 151.
- Strobach, L. and van der Cruijsen, C. (2015). The formation of European inflation expectations: One learning rule does not fit all. DNB Working Paper 472.
