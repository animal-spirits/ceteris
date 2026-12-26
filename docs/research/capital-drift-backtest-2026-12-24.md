# The initial capital drift: what the rule does to China, Latvia and Bulgaria, and a backtest fixed in advance

Date: 2026-12-24. Issue #1715. Feeds RFC 0596, which amends ADR 0103. The backtest ran owner-side on PWT 11.0 on
2026-12-24 (commit 7786c22c); its result is at the end.

## Question

#1715 asks for the capital gap to be inverted as the CES the model uses instead of as
Cobb-Douglas. The size of the result raises an earlier question: is the gap itself right?

## What the pack holds

`f_gap` and the labour share of the committed CI pack's 32 states, with the CES inverse at sigma_FL
0.8. F / F0 is where the fixed factor ends once the drift has faded.

| Country | Gap in ln K/Y | F / F0, Cobb-Douglas (now) | F / F0, CES |
| --- | --- | --- | --- |
| Bulgaria | +1.00 | 7.04 | 5.84 |
| Japan | +0.36 | 1.86 | 1.83 |
| United States | -0.08 | 0.89 | 0.89 |
| China | -0.28 | 0.62 | 0.61 |
| France | -0.46 | 0.49 | 0.47 |
| Lithuania | -1.21 | 0.10 | 0.06 |
| Latvia | -1.96 | 0.024 | 0.005 |

- 29 of 32 states lose capital. China loses 38% of it, where ADR 0103 was written for "Chinese and
  Indian capital deepening".
- Latvia at F / F0 of 0.024 has value added at 11% of its 2000 level at fixed labour and TFP (CES,
  labour share 0.526). The CES inverse of the same gap makes it 3.5%.
- So correcting the inversion alone makes the worst cases worse. The issue's example, a large
  positive gap, is one country of 32.

## Why

The steady state is `s / (n + g + delta)`. ADR 0103's build takes g from the country's own trend of
GDP per person over 1995 to 2000. That treats the spell as permanent, while the same ADR
fades the country's TFP drift to zero with half-life h: once it has faded the country grows with
the world. A fast grower therefore gets a low K/Y* and loses capital because it grew fast.
In the Solow model the g that sets the steady state is the long-run one.

Two more parts of the rule are open:

- The gap is closed "at fixed A and L", but A moves by its own drift; holding K/Y at K/Y* also needs
  F to follow A. The inversion should take the gap plus the TFP drift's total.
- K/Y in PWT is measured with error, most where the initial stock is a guess and in the former Soviet
  states, whose stocks outlived their output. The TFP drift is shrunk for noise; the capital gap is
  not.

## The backtest

`crates/ceteris-pack/tests/drift_backtest.rs`. Origins every five years from 1960 to 1990, outcomes 10
and 20 years on and never after 2000, so no holdout year is read. Four rules: no drift; the gap at
the country's own g (as built); at the world's GDP-weighted g; and that gap times the slope of
outcome on prediction over the other origins.

Criterion, fixed before any run on PWT: the root mean square error of the change in ln K/Y, at both
horizons, unweighted and by GDP. A rule is eligible if it beats no drift on all four. The eligible
rule with the lowest mean of the four, each over no drift's, is taken. With none eligible the
capital drift is dropped.

On forty made-up Solow economies with growth spells in the window the criterion takes the shrunk
world rule: 0.77 to 0.86 of no drift's error at 10 years and 0.69 to 0.78 at 20, against 1.4 to 2.4
for the rule as built. That shows the test works, not what PWT says.

## Limits

- The former Soviet states have no origin before 2000 in PWT, so the backtest cannot score them.
- P153's half-life is held at its start, 7 years. Solow's own speed, `s_L (n + g + delta)`, gives about
  14; the printed slope at each horizon is the evidence for h.
- Origins 20 years apart overlap and economies repeat, so the errors are not independent.

## Next

The owner-side run, then the RFC: the growth rate, the shrinkage, the CES inverse at the run's
sigma_FL with the TFP drift added, and whether P153 is shared by the two drifts. A changed drift moves
every run with S23 on, so it goes to the full pack together with the wage floor (#1717).

## Result

Root mean square error of the change in ln K/Y, PWT 11.0, criterion as fixed above:

| Horizon | Rule | Unweighted | By GDP |
| --- | --- | --- | --- |
| 10 years, 900 pairs | none | 0.2677 | 0.1904 |
| | own growth (as built) | 0.5666 | 0.3367 |
| | world growth | 0.5805 | 0.3272 |
| | shrunk world | 0.2677 | 0.1904 |
| 20 years, 595 pairs | none | 0.4208 | 0.3113 |
| | own growth (as built) | 0.8263 | 0.5049 |
| | world growth | 0.8541 | 0.4871 |
| | shrunk world | 0.4208 | 0.3113 |

The slope of outcome on prediction is 0.000, so the shrunk rule is no drift. No rule is eligible, and the capital drift is dropped.
A slope of zero says that the gap to `s / (n + g + delta)`, measured this way, held no information on where K/Y went. It does not say why: the ratio may be measured with too much error,
or saving, growth and depreciation may not have stayed where the window had them.
