# RFC 0382. The E2 macro series, ensembles and calibration search

Status: accepted
Date: 2026-11-30
Design sections: 15.2; ADRs 0019, 0107, 0403, 0424, 0425; `specs/inference/PREREGISTRATION.md` sections 2 and 3
Release: 1.0 (P9 Branch E2, #242, #755)
Research: none (measurement choices on existing state; the statistics and bands are pre-registered)

## Summary

Branch E2 calibrates five speeds jointly (PREREGISTRATION.md section 3). RFC 0377 fixed the two
shock designs for kappa1 and kappa2. The other three statistics are slopes and shares of annual
country series: US CPI inflation less expected inflation on the unemployment gap (kappa_w), the
share of notional wage cuts still realised (delta_w), and the Okun coefficient (eta). The model
records none of these series by country: it has a world price index, a world expectation, and
wages, employment and output by province and enterprise. The registration names the statistics
but leaves open how each series is read from a run, what an ensemble member is, how the five
statistics are pooled over members, which 20 economies the Okun share rule counts, and how the
five parameters are searched. This RFC fixes those, before any E2 run.

Kernel freeze (#629, ADRs 0417 to 0419): every item reads state the default schedule already
writes, or sets parameters through existing edit targets. Nothing is added to the schedule.

## Decisions

### D1. How are the annual country series read from a run?

Options:

- A. Monthly, per country c, from the world at the end of each tick: the price level P_c is the
  consumption-weighted buyer price level of system 230 (`index_weights` over c's cells, in c's
  own currency, ADR 0403); unemployment u_c = 100 (1 - sum L / sum LS) over c's provinces,
  effective units, as the run history; real output Y_c = sum over c's enterprises of
  va0_e Y_e,t / Y0_e, with Y0_e = A_e va0_e / a_VA,e the enterprise's base output, so output is
  valued at each enterprise's 2000 value added per unit; expected inflation pi^e_c = 1200 pi^e,
  the world adaptive expectation of ADR 0019, annualised. Annual values are means over the 12
  months of each calendar year (output: the sum). Inflation in year y is
  100 ln(P_c,y / P_c,y-1) on annual-mean price levels. The Phillips regression uses 2001 to
  2010 (10 years, inflation needs 2000); the unemployment gap is the HP cycle at lambda 100 over
  2000 to 2010 read at those years. The Okun regression uses 2000 to 2010 (11 years).
- B. A GDP deflator (nominal over real output) in place of the consumption price level: the
  Phillips moment of Stock and Watson is on CPI inflation, so it would not be the registered
  data analogue.
- C. Gross output at base prices in place of value added: counts intermediate inputs, so output
  swings with input use, not with GDP.

Recommendation: A, because each series is the model's closest analogue of the data series the
moments use (CPI-U annual averages, the BLS unemployment rate, real GDP at constant prices), and
two of them already exist as measured in the run (system 230's level, the history's rate).
Marked shortcuts: real output at fixed 2000 value added per unit is double deflation only under
fixed input coefficients, which putty-clay substitution relaxes; the expectation is the world's,
the only one the model's wage rule reads, where the data use US survey expectations.

Decision: A, taken under Antonio's standing approval of recommended options (2026-11-30, his
queue message), 2026-11-30.
Row: ADR 0432

### D2. What are the paired delta_w = 0 branch and its observations?

Options:

- A. Per member, a branch with `econ.delta_w` set to 0 at tick 0 beside the member's run at the
  calibrated delta_w, under common random numbers. An observation is a (US province, year) for
  2001 to 2010; its annual nominal wage change is ln(w_Dec y / w_Dec y-1), the province wage in
  its own currency (ADR 0403) in December. A notional cut is a negative change in the delta_w = 0
  branch; the statistic is the share of notional cuts whose change in the calibrated run is also
  negative (`speeds::realised_cut_share`), pooled over members.
- B. Annual-mean wages in place of December to December: averaging smooths a cut over two
  calendar years, where the data's base-wage change is year on year for the same worker.
- C. Monthly changes: the data condition on annual changes of job-stayers.

Recommendation: A, the closest analogue of the year-on-year base-wage change of Grigsby, Hurst
and Yildirmaz (2021).

Decision: A, taken under Antonio's standing approval of recommended options, 2026-11-30.
Row: ADR 0433

### D3. What is an ensemble member, and how are the statistics pooled over members?

The default schedule's only random draws are the regime hazards (system 230); the members of
`ceteris_econ::ensemble` differ by drawing the register's dynamic parameters
(`register_priors`, stream ids 1 to 4) as tick-0 edits.

Options:

- A. Member k is ensemble seed k for k = 0 to K - 1 (K = 32, ADR 0107), drawing every register
  prior except the five parameters being calibrated (today `trade.gain_share` only), and the
  five set as tick-0 parameter edits. Slopes (Phillips, Okun) pool every member's annual
  observations, each member's gaps filtered on its own series, into one least-squares slope;
  shares (delta_w) pool the observations; half-lives pool every member's markets (kappa1:
  per-market half-lives; kappa2: the per-month median gap over all members' markets). The Monte
  Carlo standard error is batch means with one batch per member (the standard deviation of the
  K per-member statistics over the square root of K) for slopes, quantiles and half-lives, and
  binomial for the share, as section 2 of the registration fixes.
- B. Members that differ only by seed, with no prior draws: their runs are identical while the
  regime hazards are off, so the Monte Carlo error would be zero by construction and pooling
  would add nothing.
- C. Draw the five calibrated parameters too: the statistic would then not be a function of the
  values being calibrated.

Recommendation: A, because it is the workbench's existing member definition with only the
calibrated parameters held, and it gives each statistic the error the registration asks for.

Decision: A, taken under Antonio's standing approval of recommended options, 2026-11-30.
Row: ADR 0434

### D4. Which 20 advanced economies does the Okun share rule count?

Options:

- A. The 20 advanced economies of Ball, Leigh and Loungani (2017), by ISO3 code, as listed in
  the source (NBER WP 18668, section V p. 15: OECD members of 1985 with populations above one
  million; names from Table 5, p. 28): AUS, AUT, BEL, CAN, DNK, FIN, FRA, DEU, IRL, ITA, JPN,
  NLD, NZL, NOR, PRT, ESP, SWE, CHE, GBR, USA. Each is fitted on its own D1 series; the rule passes when at least 14
  of the 20 (70%) have their pooled coefficient in [-0.54, -0.23]. A country missing from the
  pack counts as outside the band, so the rule cannot pass by dropping countries.
- B. The IMF's current advanced-economy group: a different sample from the one the band was
  read on.

Recommendation: A, because the band is the source's spread over these countries.

Decision: A, taken under Antonio's standing approval of recommended options, 2026-11-30.
Row: ADR 0435

### D5. How are the five parameters searched?

Each statistic moves mainly with its own parameter: the Calvo frequency with kappa1, the
inventory half-life with kappa2, the Phillips slope with kappa_w, the cut share with delta_w,
the Okun coefficient with eta. The bands are pass bands, not point targets.

Options:

- A. Coordinate bisection in rounds, in the order kappa1, kappa2, kappa_w, delta_w, eta, the
  others held at their current values. kappa2 is tried at 0 first and kept there if its bound
  and kappa1's band both pass (the registration's rule). Otherwise each parameter is bisected,
  at K = 32, on its statistic against the midpoint of its band, inside its prior range (kappa1
  0.05 to 0.5 on a log scale, kappa2 0 to 0.5, kappa_w 0.05 to 0.5, delta_w 0 to 1, eta 0.1 to
  1), at most 8 steps, stopping early when the statistic is inside the band. If the statistic
  at the two ends of the range does not straddle the band, the parameter is left at the nearer
  end and recorded as a miss; nothing is extrapolated. A round ends after eta; the search stops
  when all five pass on their point estimates or after 3 rounds. Then the edge rule of section 2
  applies once: a statistic within two standard errors of a band edge is recomputed at K = 256
  in the lab profile and judged on that. A miss goes to Antonio with the table, as the
  registration says.
- B. Simulated method of moments, minimising a weighted distance of the five statistics from
  their band midpoints with Nelder-Mead: needs a weighting matrix the registration does not
  give, takes more runs, and treats a pass band as a point target.
- C. A grid over the five parameters: at even 5 points each, 3,125 K = 32 ensembles.

Recommendation: A, because it uses the near-diagonal structure, never leaves the priors, needs
at most 3 x 5 x 8 ensembles, and a band that cannot be reached is found and reported rather than
forced.

Decision: A, taken under Antonio's standing approval of recommended options, 2026-11-30.
Row: ADR 0436

## Spec changes

- 15.2: the E2 series, members, pooling, Okun country set and search (ADRs 0432 to 0436).

## Migration

1. Code PR (#755): the country series and the delta_w branch in
   `crates/ceteris-calibrate/src/speed_series.rs`, the member pooling and the search in
   `crates/ceteris-calibrate/src/speed_search.rs`, with tests on synthetic series and a short
   run on the P2 fixture.
2. The pre-registered test `each_speed_parameter_hits_its_moment_within_the_pre_registered_tolerance`
   runs the search on the full pack; it is ignored in CI and run owner-side.

## As built

- ADRs 0432 and 0433: `crates/ceteris-calibrate/src/speed_series.rs` (`Month::read`,
  `Annual`, `wage_changes`).
- ADR 0434: `Ensemble` in `crates/ceteris-calibrate/src/speed_search.rs`, with the pooled
  statistics in `speed_series.rs`. `trade.kappa2` became a parameter edit target so a member
  can set it at tick 0. On the P2 fixture the two members draw only `trade.gain_share`, and its
  cap does not bind there, so they coincide and every batch-means error is 0. The regime hazards
  are off by default. If the full pack's members also coincide, the edge rule has no error to
  read; the owner-side run reports it (#755).
- ADR 0435: the 20 ISO3 codes in `crates/ceteris-calibrate/tests/speed_search.rs`.
- ADR 0436: `search`, tested on synthetic monotone statistics (every band reached, a band out
  of reach is a miss at the nearer end, the share rule, and the edge rule at K = 256). The
  pre-registered test is ignored in CI and runs owner-side on the full pack.
