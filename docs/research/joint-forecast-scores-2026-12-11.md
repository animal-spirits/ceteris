# Scoring a joint forecast: the energy and variogram scores

Date: 2026-12-11. Issue: #1108 (research radar #1101; ADR 0052; spec 15.4). Main 5e35262.
Stage: Working and Right for the two functions; no model run is scored with them yet (P9).

## Question

ADR 0052 scores each variable on its own: CRPS, log score, interval coverage and score, PIT.
Spec 15.4's first target is a country's GDP growth, inflation and unemployment together. A
forecast can get each margin right and their dependence wrong (a run where growth and
unemployment move together, or a stagflation it cannot produce), and no univariate score sees
that. Which multivariate proper scores should the scorer add, with which estimator, and how are
they read?

## Evidence

**The candidates.** For ensemble forecasts the literature has three in use (Gneiting and
Raftery 2007; Pic, Dombry, Naveau and Taillardat 2025, ASCMO 11, 23-58):

- The energy score, `ES(F, y) = E||X - y|| - 1/2 E||X - X'||`, strictly proper and the CRPS in
  one dimension. Pic et al. report it weakly sensitive to dependence: more sensitive to errors of
  the mean than of the variance or dependence (Pinson and Tastu 2013), a lack of sensitivity to
  the dependence that Scheuerer and Hamill (2015) confirm, and its discrimination falls as the
  dimension grows.
- The variogram score of order p, `VS_p(F, y) = sum_ij w_ij (E|X_i - X_j|^p - |y_i - y_j|^p)^2`
  (Scheuerer and Hamill 2015, MWR 143(4), 1321-1334), which targets the dependence and is
  "distinctly more discriminative with respect to the correlation structure" in their tests. It
  is proper, not strictly proper, and cannot see a bias shared by every component (Pic et al.).
- Scores built on a covariance estimate (Dawid-Sebastiani, the multivariate log score under a
  Gaussian fit) need the ensemble covariance's inverse and a distributional assumption; with 32
  members they are usable but rest on the fit, and ADR 0052's log score already covers the
  margins.

So neither of the two ensemble scores is enough alone: the energy score sees location and barely
sees dependence, the variogram score sees dependence and not a common shift. Read together they
cover both.

**The estimator.** The scorer's CRPS is the fair ensemble estimator (Ferro 2014): the spread
term divides by m (m - 1), an unbiased estimate of the score of the distribution the members are
drawn from. The same U-statistic gives a fair energy score, `mean ||x_i - y|| - sum_ij ||x_i -
x_j|| / (2 m (m - 1))`, which equals the fair CRPS in one dimension. The plug-in form (divide by
2 m^2, the scoringRules default) is biased upward by the ensemble size, which would make a
32-member and a 64-member run of the same model score differently. For the variogram score the
ensemble mean of `|x_ki - x_kj|^p` is the natural estimate, as in Scheuerer and Hamill and in the
scoringrules packages (Jordan, Kruger and Lerch 2019, JSS 90(12)); its default order is 0.5, and
a fractional order keeps one large difference from swamping the sum. Macro variables have no
spatial distance to weight by (Scheuerer and Hamill weight by inverse distance), so the weights
are 1 unless a caller gives them.

**Scale.** The energy score's norm weighs a unit of every variable alike, and the variogram
score compares differences between variables. Both need the variables on one scale. GDP growth,
inflation and the unemployment rate are all published in percent, so a country's joint forecast
of the three is on one scale as published; a joint forecast that mixes units is out of scope.

**Checks on the two functions** (`crates/ceteris-score/tests/metrics.rs`, pass numbers fixed
before the first run):

- Closed form: for X ~ N(0, I_2), E||X|| = sqrt(pi / 2) and E||X - X'|| = sqrt(pi), so
  ES(N(0, I_2), 0) = 0.36709. A deterministic 2,400-member grid (60 Rayleigh radii, 40 angles)
  gives 0.36684, inside the 5e-3 fixed beforehand.
- One variable: the energy score equals the fair CRPS within 1e-12.
- By hand: members (0, 0) and (0, 2) at y = (1, 1) give VS_0.5 = 1 with unit weights; weights
  scale each pair's term; shifting y by a common constant leaves it unchanged.
- Member order: both scores are bit-identical under a permutation of the members (sorted
  lexicographically before summing, as the CRPS sorts).
- Dependence: outcomes correlated at 0.8, scored over 576 grid outcomes. A forecast with the
  right margins and correlation against one with the right margins and none: the variogram
  score rises from 0.1549 to 0.3759 (+143%), the energy score from 0.8376 to 0.8625 (+3.0%).
  The pass rule, fixed before the run, was that the variogram score's relative gain exceed four
  times the energy score's; it is about 48 times.

## Options

1. Keep univariate scores only.
2. Add the energy score only.
3. Add the energy score and the variogram score of order 0.5, fair estimators, reported side by
   side for joint forecasts of variables on one scale.
4. Add 3 and a Gaussian-fit Dawid-Sebastiani score.

## Recommendation

Option 3: the two ensemble scores cover location and dependence between them, need no
distributional assumption, and share the CRPS's fair estimator. Dawid-Sebastiani rests on a
covariance fit and adds little beside the variogram score at d = 3; it can be added by RFC if the
scorecard shows a need. The joint scores are reported beside the univariate ones under ADR 0052's
comparisons, report-only until P9 like the rest of the scorecard (RFC 0314 D3).

## Sources

- Ferro, C. A. T. (2014). Fair scores for ensemble forecasts. QJRMS 140, 1917-1923.
- Gneiting, T. and Raftery, A. E. (2007). Strictly proper scoring rules, prediction, and
  estimation. JASA 102, 359-378.
- Jordan, A., Kruger, F. and Lerch, S. (2019). Evaluating probabilistic forecasts with
  scoringRules. Journal of Statistical Software 90(12).
- Pic, R., Dombry, C., Naveau, P. and Taillardat, M. (2025). Proper scoring rules for
  multivariate probabilistic forecasts based on aggregation and transformation. ASCMO 11, 23-58.
  https://doi.org/10.5194/ascmo-11-23-2025
- Pinson, P. and Tastu, J. (2013). Discrimination ability of the energy score. DTU report.
- Scheuerer, M. and Hamill, T. M. (2015). Variogram-based proper scoring rules for probabilistic
  forecasts of multivariate quantities. Monthly Weather Review 143(4), 1321-1334.
  https://doi.org/10.1175/mwr-d-14-00269.1
