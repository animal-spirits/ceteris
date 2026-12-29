# Do poorer countries catch up in productivity, and by which rule? A backtest fixed in advance

Date: 2026-12-29. Issue #220. Feeds the RFC that builds ADR 0108's catch-up term. The backtest runs owner-side on PWT 11;
its result will stand at the end.

## Question

The model's countries grow apart from the world only by the drift of ADR 0103: their TFP trend of 1995 to 2000, halving every
seven years. After 2020 no country gains on another. ADR 0108 wants the term that follows, a catch-up with a speed that
depends on education and institutions, estimated outside the simulation, and the drift cut to what is left after it.

## What the literature finds

| Source | Data | Finding |
| --- | --- | --- |
| Benhabib and Spiegel (2005) | TFP of 84 economies, 1960 to 1995 | Growth a year `0.0159 ln S - 0.0122 ln S (A / A_US)`, S years of schooling, standard errors 0.0017 and 0.0029; the logistic form fits better than the exponential one of Nelson and Phelps. Under about 1.8 years of schooling a country falls behind |
| Kremer, Willis and You (2021) | GDP per person | No convergence before 1990. In 2005 to 2015 a country grew 0.79 points a year faster per log unit that it was poorer (t = 5.2), 1.14 with ten correlates |
| Castello-Climent and Domenech (2022) | GDP per person, 140 economies | In the 2000s 1.36 points a year per log unit of income once human capital is held, and 4.2 per log unit of human capital (0.24 and 0.87); 0.90 and 2.5 in the 2010s. Democracy and political rights change the first figure by a tenth |
| Muller, Stock and Watson (2022) | GDP per person, 113 economies, 118 years | One common trend of 1.85% a year. The distance of a country to it halves in 233 years at the median (130 to 389) |

The rule of 1960 to 1995 and the convergence of the 2000s agree: schooling rose in the poor countries, so more of them passed
the threshold. At a TFP of 0.3 of the United States' and six years of schooling, the first rule gives 1.3 points a year.

Institutions: ADR 0108 names V-Dem. In the last two sources what democracy adds is small and gone by 2005 to 2015, and V-Dem is
CC BY-SA, which a release pack can't take without sharing alike. The rules tested have schooling alone.

## The backtest

`crates/ceteris-pack/tests/catch_up_backtest.rs`, on TFP against the United States', whose definitions and criterion were
written before any run on PWT. Origins every five years from 1960 to 1990, outcomes 10 and 20 years on and never after 2000.

- Status quo: no change, and the drift as built.
- Rules: Benhabib and Spiegel's with their coefficients; the same form refitted on the other origins; a constant share of the
  gap; that and human capital; and each of the four with the drift that is left.
- Taken: the rule with the lowest root mean square error, of those that beat both no change and the drift at both horizons,
  unweighted and by GDP. None: no catch-up is built, and the model keeps the drift.
- The decade 2000 to 2010 is printed for every rule after the choice.

On made-up economies the criterion finds the rule that made the data, and takes none where there is no catch-up.

## Limits

- TFP levels at current PPPs are measured with error, and a level measured too low looks like catching up later. The refitted
  rules are scored on origins they were not fitted on, which the same error reaches.
- Economies that PWT has no TFP level for (most of the poorest) are not scored.
- Overlapping spells and the same economies at several origins: the errors are not independent.

## Sources

- Benhabib, J. and Spiegel, M. (2005). Human Capital and Technology Diffusion. Handbook of Economic Growth 1A, chapter 13; read as FRBSF Working Paper 2003-02.
- Kremer, M., Willis, J. and You, Y. (2021). Converging to Convergence. NBER Macroeconomics Annual 36; read as BFI Working Paper 2021-136.
- Castello-Climent, A. and Domenech, R. (2022). Converging to Convergence: The Role of Human Capital. BBVA Research Working Paper 22/12.
- Muller, U., Stock, J. and Watson, M. (2022). An Econometric Model of International Growth Dynamics for Long-Horizon Forecasting. Review of Economics and Statistics 104.
