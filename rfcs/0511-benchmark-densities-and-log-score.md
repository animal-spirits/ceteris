# RFC 0511. The macro benchmarks' predictive distributions and the log score

Status: accepted
Date: 2026-12-17
Design sections: 15.4; specifies ADR 0052's benchmarks and log score for the macro targets
Release: 1.0, P9 scorer (#740)
Research: none new; the evidence is the literature cited under each item and the closed forms
checked in `crates/ceteris-score/tests/benchmark.rs`

## Summary

ADR 0052 names the scorecard's benchmarks (random walk, AR(1), a small VAR, the IMF WEO and a
combination of these) and its metrics (CRPS, log score, coverage, PIT), and
`specs/inference/PREREGISTRATION.md` section 4 scores GDP growth, CPI inflation and unemployment
by country with all of them. Neither says how a benchmark becomes a predictive distribution, how
an ensemble of K = 32 members gets a log score, how a WEO point forecast enters a probabilistic
score, or how the combination is formed and scored. Spec 15.4 cites Poledna et al. (2023) and
Wiese et al. (2024) for the AR(1) and VAR comparison; both papers compare point forecasts by
their errors, so the predictive distribution is ours to fix. This RFC fixes the four estimators before any score is
computed (PREREGISTRATION.md section 2), so the benchmark side of the scorecard cannot be tuned
after a result. All four are Gaussian or mixtures of Gaussians, scored in closed form, so a
benchmark's score carries no Monte Carlo error, and the model's own scores keep the fair
ensemble estimators of ADRs 0647 and 0648.

## Decisions

### D1. How does an ensemble forecast get a log score?

The log score is `-ln f(y)` (negatively oriented, lower is better, as the CRPS), strictly proper
(Gneiting and Raftery 2007). An ensemble has no density, so one must be estimated from its
members. Krueger, Lerch, Thorarinsdottir and Gneiting (2021, International Statistical Review
89(2)) compare the estimators for forecasts known only through a sample: a Gaussian fit is not
consistent unless the forecast is Gaussian; a kernel density estimate is consistent but needs
larger samples than the empirical CDF the CRPS uses; with only a sample they prefer the CRPS,
and with known conditional densities they prefer the mixture of those densities. The scorer's
members come from a simulator, so no conditional density is available, and a crisis ensemble
can be skewed or bimodal, which is what a Gaussian fit cannot see. A Gaussian kernel with a
rule-of-thumb bandwidth `h` adds `h^2` to the members' variance: at K = 32 with the rule below,
a Gaussian ensemble's density has 28% more variance than its members, so the model's log score
would pay for the estimator while the benchmarks' log scores (D2 to D4) are exact.

Options:

- A. Gaussian fit to the members' mean and standard deviation (the Dawid-Sebastiani score up to
  an affine map): proper for the first two moments only, not consistent for a non-Gaussian
  ensemble (Krueger et al. 2021).
- B. Gaussian kernel density, bandwidth `1.06 min(s, IQR / 1.34) m^(-1/5)` (Scott 1992; R's
  `bw.nrd`, the default of the scoringRules package, Jordan, Krueger and Lerch 2019):
  consistent, and comparable with published sample log scores, but widened by `h^2`.
- C. B with the variance correction of Jones (1991): members are rescaled about their mean by
  `a = sqrt(m / (m - 1) (1 - h^2 / s^2))`, so the density's variance is the members' unbiased
  variance `s^2` and its mean is their mean. Consistent like B (`a` tends to 1), with the
  leading small-sample inflation removed. The density is evaluated by log-sum-exp in sorted
  member order, so a far miss scores finite and large rather than infinite, and the score does
  not depend on member order. Where the quartiles coincide, `s` alone sets the bandwidth (the
  fallback of R's `bw.nrd0`); members with no spread at all have no density, and the scorer
  refuses them by name.
- D. No log score for ensembles: Krueger et al.'s advice taken to its end, but ADR 0052 and
  PREREGISTRATION.md section 4 name the log score.

Recommendation: C, because it is consistent, keeps the ensemble's shape (which the model's
skewed and bimodal paths need), and does not charge the model a 28% variance penalty at K = 32 that the
closed-form benchmarks never pay. The log score stays reported beside the CRPS and is never a
pass rule (PREREGISTRATION.md section 4 passes on coverage and relative CRPS), which is where
Krueger et al. put the weaker sample estimator. Rejected: A, not consistent; B, its bias falls
on one side of every model-against-benchmark comparison; D, drops a registered metric.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-17
(#740).
Row: ADR 0792

### D2. What are the random walk's, the AR(1)'s and the small VAR's predictive distributions?

Targets are annual and in percent: GDP growth, CPI inflation and the unemployment rate, each
modelled as published (a growth rate, not a level). Each benchmark is fitted at the origin to the
real-time vintage it may read (ADR 0462): every year that vintage holds, an expanding window; the
VAR on the three series' common span. The samples are short, 20 to 30 annual observations,
where parameter uncertainty is not small: at one year ahead from 24 fitted years it adds
`x' (X'X)^-1 x` to the AR(1)'s forecast variance, 4% when the last value sits at the sample
mean and 14% when it sits a standard deviation and a half away.

Options:

- A. Plug-in Gaussian: OLS estimates treated as known, iterated mean, variance from the moving
  average weights and the residual (co)variance. Underdispersed in short samples, which lowers
  the bar the model must clear in coverage and makes the AR(1) look worse in CRPS than it is.
- B. Gaussian with the estimation term. Random walk: mean the last value, variance
  `h sigma^2`, `sigma^2` the mean squared first difference (no drift, nothing else estimated).
  AR(1) and VAR(1) with intercepts by OLS, equation by equation (efficient because the
  regressors are common); `Sigma` the residual cross-product over `T - k`; the h-step mean
  iterated from the last observation; the h-step covariance the innovation term
  `sum_{j<h} A^j Sigma A^j'` plus the delta-method estimation term `G V G'`, with `G` the
  derivative of the h-step mean with respect to the coefficients at the estimates, conditional
  on the last observation, and `V = Sigma (x) (X'X)^-1` (Luetkepohl 2005, section 3.5; Fuller and
  Hasza 1981). At one step this is exactly the OLS prediction variance
  `s^2 (1 + x' (X'X)^-1 x)`. The AR(1) is the VAR(1) of one variable, one code path. Lag order
  fixed at 1, as spec 15.4's AR(1): with three variables and 20 to 30
  years an information criterion would choose 1 nearly always, and a fixed order leaves no
  selection step to vary across origins.
- C. Bayesian posterior predictive under the flat prior, by simulation from the
  normal-inverse-Wishart posterior: exact under the model (Student-t at one step), but every
  benchmark score then carries Monte Carlo error and a seed, and the combination of D4 loses
  its closed form.
- D. Residual bootstrap (Thombs and Schucany 1990): the costs of C plus resampling choices.

Recommendation: B, because it carries the parameter uncertainty that dominates at these sample
sizes, reduces to the textbook OLS prediction interval at one step, and stays Gaussian, so the
CRPS and log score are exact (Gneiting et al. 2005) and the combination of D4 is closed form.
A fit with fewer residual degrees of freedom than one, collinear regressors or a residual
variance that is zero up to rounding (below 1e-20 of the mean square of the series it
explains) is an error, never a fallback. Rejected: A, underdispersed by construction; C and D,
simulation noise in a benchmark for a gain of the t tails over the Gaussian at about 20
degrees of freedom.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-17
(#740).
Row: ADR 0793

### D3. How does a WEO point forecast enter the CRPS and the log score?

The WEO publishes a point forecast per country, variable and horizon, without a density. The
CRPS of a point forecast is its absolute error (Gneiting and Raftery 2007, section 4.2), which
makes a point forecast comparable with the model's CRPS; its log score is infinite unless it
hits exactly, and it has no PIT or band. The combination of D4 needs the WEO as a distribution.
Past forecast errors measure a forecaster's uncertainty well and in real time (Knueppel 2014,
International Journal of Forecasting 30(2)); the IMF's own WEO fan chart starts from the
dispersion of its historical errors (Elekdag and Kannan 2009).

Options:

- A. The point alone: CRPS the absolute error; no log score, PIT or coverage, and no WEO in the
  combination.
- B. A Gaussian centred on the WEO point, standard deviation the root mean square of the WEO's
  past real-time errors for that country, variable and horizon: forecasts from vintages
  published by the origin, for years whose first release was published by the origin (ADRs
  0460, 0462). Root mean square about zero, not the standard deviation about the mean error,
  so the WEO's own bias is not corrected away.
- C. B, with the point's absolute error reported beside it as the WEO's own CRPS.
- D. A density from the dispersion of other forecasters (Consensus Economics): a licensed source
  not registered in `sources.toml`, and disagreement understates uncertainty.

Recommendation: C, because the Gaussian of B gives the WEO a log score, PIT, band and place in
the combination from the IMF's own track record, while the point's absolute error keeps the
number that describes what the IMF actually published. No past error, or a zero root mean
square, is an error.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-17
(#740).
Row: ADR 0794

### D4. What is the equal-weight combination, and how is it scored?

Options:

- A. The linear pool: the equal-weight mixture of the four predictive densities (random walk,
  AR(1), the VAR's marginal, WEO). Equal weights beat estimated ones out of sample often enough
  to have a name, the forecast combination puzzle (Stock and Watson 2004; Smith and Wallis
  2009; Claeskens et al. 2016), and need no estimation window. The linear pool of Gaussians is
  a Gaussian mixture, whose CRPS is closed form,
  `sum_i w_i A(y - mu_i, sigma_i^2) - 1/2 sum_ij w_i w_j A(mu_i - mu_j, sigma_i^2 + sigma_j^2)`
  with `A(mu, s^2) = E|N(mu, s^2)|` (Grimit et al. 2006), and whose log score is
  `-ln sum_i w_i phi_i(y)`, by log-sum-exp. A component that is missing for a country (no WEO
  vintage, too short a span for the VAR) is left out and the weight split among the rest; the
  report names the components.
- B. A Gaussian around the mean of the four points with the average variance: not a combination
  of distributions, and it loses the disagreement between benchmarks.
- C. A logarithmic or beta-transformed linear pool (Gneiting and Ranjan 2013): corrects the
  linear pool's overdispersion, but its parameters must be estimated, so it is no longer equal
  weight.
- D. The mixture scored by sampling and the fair ensemble CRPS: Monte Carlo error where a
  closed form exists.

Recommendation: A, because it is the combination ADR 0052 and PREREGISTRATION.md section 4 name
(equal weight), it combines distributions rather than points (Hall and Mitchell 2007; Geweke and
Amisano 2011), and its CRPS and log score are exact. The linear pool is overdispersed when its
components are each calibrated (Gneiting and Ranjan 2013); that shows in its coverage and is
reported, not corrected, since a correction would need a fitted parameter.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-17
(#740).
Row: ADR 0795

## References

- Claeskens, G., Magnus, J. R., Vasnev, A. L. and Wang, W. (2016). The forecast combination
  puzzle: a simple theoretical explanation. International Journal of Forecasting 32(3).
- Elekdag, S. and Kannan, P. (2009). Incorporating market information into the construction of
  the fan chart. IMF Working Paper 09/178.
- Fuller, W. A. and Hasza, D. P. (1981). Properties of predictors for autoregressive time
  series. Journal of the American Statistical Association 76(373).
- Geweke, J. and Amisano, G. (2011). Optimal prediction pools. Journal of Econometrics 164(1).
- Gneiting, T. and Raftery, A. E. (2007). Strictly proper scoring rules, prediction, and
  estimation. Journal of the American Statistical Association 102(477).
- Gneiting, T., Raftery, A. E., Westveld, A. H. and Goldman, T. (2005). Calibrated probabilistic
  forecasting using ensemble model output statistics and minimum CRPS estimation. Monthly
  Weather Review 133(5).
- Gneiting, T. and Ranjan, R. (2013). Combining predictive distributions. Electronic Journal of
  Statistics 7.
- Grimit, E. P., Gneiting, T., Berrocal, V. J. and Johnson, N. A. (2006). The continuous ranked
  probability score for circular variables and its application to mesoscale forecast ensemble
  verification. Quarterly Journal of the Royal Meteorological Society 132.
- Hall, S. G. and Mitchell, J. (2007). Combining density forecasts. International Journal of
  Forecasting 23(1).
- Jones, M. C. (1991). On correcting for variance inflation in kernel density estimation.
  Computational Statistics and Data Analysis 11(1).
- Jordan, A., Krueger, F. and Lerch, S. (2019). Evaluating probabilistic forecasts with
  scoringRules. Journal of Statistical Software 90(12).
- Knueppel, M. (2014). Efficient estimation of forecast uncertainty based on recent forecast
  errors. International Journal of Forecasting 30(2).
- Krueger, F., Lerch, S., Thorarinsdottir, T. and Gneiting, T. (2021). Predictive inference
  based on Markov chain Monte Carlo output. International Statistical Review 89(2).
- Luetkepohl, H. (2005). New Introduction to Multiple Time Series Analysis. Springer, section 3.5.
- Poledna, S., Miess, M. G., Hommes, C. and Rabitsch, K. (2023). Economic forecasting with an
  agent-based model. European Economic Review 151.
- Scott, D. W. (1992). Multivariate Density Estimation. Wiley.
- Smith, J. and Wallis, K. F. (2009). A simple explanation of the forecast combination puzzle.
  Oxford Bulletin of Economics and Statistics 71(3).
- Stock, J. H. and Watson, M. W. (2004). Combination forecasts of output growth in a
  seven-country data set. Journal of Forecasting 23(6).
- Thombs, L. A. and Schucany, W. R. (1990). Bootstrap prediction intervals for autoregression.
  Journal of the American Statistical Association 85(410).
- Wiese, S. et al. (2024). Forecasting macroeconomic dynamics using a calibrated data-driven
  agent-based model. arXiv 2409.18760.

Volume and issue numbers were written from memory and are to verify against the sources before
a study cites them; no estimator above depends on them.

## Spec changes

- 15.4: the forecasts paragraph names the log score and how an ensemble gets one (ADR 0792), the
  three time-series benchmarks' predictive distributions (ADR 0793), the WEO's (ADR 0794) and
  the equal-weight combination (ADR 0795).

## Tests

`crates/ceteris-score/tests/benchmark.rs`, pass numbers fixed before the first run:

- the Gaussian CRPS and log score at hand-derived points (1e-12), and the Gaussian CRPS against
  the fair ensemble CRPS of a large sample within three Monte Carlo standard errors;
- an AR(1) fitted to a five-point series against its hand OLS fit, one- and two-step means and
  variances (1e-12); the VAR(1) of one variable is the AR(1) bit for bit; a VAR(1) of two
  variables recovers its generating coefficients on a long simulated path; reordering the
  variables permutes the forecasts (1e-12); too short, collinear or exactly fitted samples are
  errors;
- the random walk and the WEO Gaussian against hand values; no past WEO error is an error;
- the mixture's closed-form CRPS against the fair ensemble CRPS of a large sample from it within
  three Monte Carlo standard errors, a one-component mixture equal to its Gaussian, and the
  mixture's log score against direct evaluation;
- the ensemble log score: a hand value at two members, invariance to member order, shift and
  scale equivariance, convergence to the Gaussian log score on a large Gaussian ensemble, a
  finite score for a far miss, and the refusal of members with no spread.
