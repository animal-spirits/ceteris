# The rational-expectations storage switch: model, shock size and solver accuracy

Study, 2026-12-03, for issue #227 (P9 Branch A, item A2; ADR 0111's amendment to ADR 0091).
Code read: `crates/ceteris-trade/src/{market.rs,params.rs}` (`Markets::store`, `reprice`,
`storage_target`, `storage_adjustment`, `order_response`), `crates/ceteris-econ/src/{inputs.rs,world.rs}`
(`MarketElasticity`, the world encoding), `crates/ceteris-calibrate/src/{block.rs,stability.rs}`
(`storage_matrix`, the stored block). Main 21e5bc1, 2026-12-03.

Labels: **[read]** = a number read in a source opened. **[measured]** = a number this study's solver
produced (prototype, now `ceteris_trade::re_storage`). **[derived]** = arithmetic shown here.
**[estimate]** = rests on an assumption that cannot be checked here. Two sources are working-paper
versions, so their page numbers may differ from the journal versions.

## 1. What ADR 0111 asks

ADR 0111 (amendment to ADR 0091): "a rational-expectations policy function (Deaton and Laroque
1992), solved offline on a grid of availability and stored as a lookup table in the pack, is added
as an alternative switch; the run interpolates it, which is deterministic and costs one table
read per market. P9 makes it the default only if it beats adaptive expectations on commodity price
and stock moments (FAO, EIA, LME)." RFC 0375 D6 and the inference SPEC (Branch A) put the build in
P9 at A2, with `re_storage_off_equals_status_quo`.

The release rule (ADR 0280): the origin market of a stored good orders `b = delta S + lambda (S* - S)`,
`lambda = psi zeta (k + delta) / s`, toward `S* = s D max(0, 1 + pi / (zeta (k + delta)))`, with
`pi` the market's adaptive expected log-price change (P146). Stocks chase past prices; the switch
replaces the expectation with the model-consistent one.

## 2. The model in the literature

Deaton and Laroque (1992), REStud **[read]**: i.i.d. standard normal harvests discretised to 10
equally likely points (p. 908); r = 0.05 on annual price indices (p. 909); linear inverse demand
(eq. 3); spoilage from 0.059 (maize) to 0.147 (rice) in Table 1 (p. 911). Competitive storers carry
`I >= 0` with `(1 + k) p = (1 - delta) E[p']` where `I > 0`, and `p = f(x)` where `I = 0`.

Settings in later estimations **[read]**:

| Source | Shocks | Demand | r | Storage cost | Numerics |
| --- | --- | --- | --- | --- | --- |
| Gouel and Legrand (TSE WP 776, 2018 version) | normal, mean 0 (p. 5); sigma 0.0214 calibrated, 0.018 to 0.022 estimated (pp. 15, 17) | linear, elasticity at the mean -0.02 to -0.03 (Table 5) | 2% a year, trend 2.6% (pp. 13-14) | k 0.037 to 0.070 (inelastic supply, Table 5); no depreciation | endogenous grid, 11 Gauss-Hermite nodes, 50 grid points, 10 decimal places (pp. 6-7) |
| Cafiero, Bobenrieth and Bobenrieth (FAO 2011, ch. 15) | normal i.i.d. | linear, slopes -0.68 (maize) to -2.25 (sugar), Table 15.3 | 2% | k 0.023 to 0.065; depreciation 0 | "a large number of grid nodes", 10 Gauss-Hermite nodes |
| Gouel (2010 WP; Comput. Econ. 2013), Table 1 | multiplicative, mean 1, sd 0.15 | elasticity -0.3, supply 0.2 | 3% | delta 0.01, marginal cost 0.01 | 9 nodes; 20-point spline |
| RECS guide v0.5, pp. 10-12, 28 | mean 1, sd 0.05 | elasticity -0.2 | 3% | k 0.06 | 7 nodes; 30 spline points from 50% below to 80% above steady availability |
| Kleppe and Oglend (arXiv 1701.02156) | 64 points over 6 sd | | | | two grids of 128 points; upper limit 1.5 times the largest shock over delta |

Accuracy in the literature **[read]**: Gouel (2010 WP, Table 3, p. 19), log10 of the maximum Euler
error -2.92 at 20 nodes (1.2e-3), -3.56 at 100, -4.92 at 1000; the endogenous grid method at least
three times faster but less accurate (Table 6). Kleppe and Oglend fix 400 iterations, a largest
change of about 1e-3. The FAO chapter notes that earlier estimates were "extremely sensitive" to the
accuracy of the approximation, and Kleppe and Oglend cite Cafiero et al. (2011) that coarse grids
bias the estimates.

## 3. Shock size

The run's tick is a month; the estimation literature is annual. A model with i.i.d. lognormal
supply shocks per tick of log sd `sigma_m` gives annual production with log sd about
`sigma_m / sqrt(12)` **[derived]**, so `sigma_m = sqrt(12) sigma_a` matches the annual variance of
detrended production.

| Good | Annual sigma_a | Source | sigma_m |
| --- | --- | --- | --- |
| 0 Agriculture | 0.021 | Gouel and Legrand, Table 2 p. 9 (CV of detrended production, maize, rice, soybeans and wheat in calories, 1961-2006) **[read]** | 0.0727 **[derived]** |
| 1 Crude oil, gas, refined fuels | 0.026 to 0.032 as a model residual | IMF WP/17/15, Table 3 p. 18 (supply-shock sigma, annual 1983-2014) **[read]**; not measured production | not set |
| 2 Coal and other mining | not found | | not set |
| 5 Chemicals and metals | not found; world copper mine output 11.5 to 13.7 Mt 1997-2001 | USGS Minerals Yearbook 2001, Copper, Table 1 **[read]** | not set |

Kilian (NBER 2005, sec. 3.7) puts exogenous monthly oil-supply shocks at +4% to -7% of world crude
output **[read]**, events rather than a standard deviation. No monthly sd of world oil, copper or
coal production was found. The pack carries FAOSTAT (good 0, CC BY 4.0), EIA International Energy
Statistics (goods 1 and 2, public domain) and USGS DS140 (good 5, public domain)
(`crates/ceteris-pack/config/sources.toml`). This study's fetches of EIA and the USGS file were
refused (proxy, 403), so the per-good value has to be computed at pack build, owner-side, from
1980-1999 annual world production about a linear trend (before the 2000 start, so no look-ahead).
Agriculture's 0.021 is the check on that computation.

## 4. Stocks around 2000

**[read]** unless marked: world cereal stocks over use 35.6%, 36.4%, 36.0% and 33.8% for 1997/98
to 2000/01 (FAO Food Outlook, Feb 2002, p. 1; ratios computed); OECD forward demand cover about
52.5 days in November 2000 (IEA Oil Market Report, 16 Jan 2004; inferred from "1.5 days below
2000"); world refined copper stocks 1.32 Mt at end-2000, about 32 days of use (USGS Minerals
Yearbook 2001, p. 22.5; days computed). Coal: not found.

These are total stocks. The engine's merchant cover P02 (ADR 0489) is 3, 1, 2 and 2 months for
goods 0, 1, 2 and 5, measured from wholesale inventories. Most of it is working stock: section 6.

## 5. Solver and its accuracy [measured]

Normalised market: inverse demand `f(q) = q^(-1/E)`, normal supply 1, availability
`x = (1 - delta) I + z` with `z` lognormal of mean 1 and log sd `sigma`, `beta = (1 - delta) / (1 + k)`.
Endogenous grid method on `I_j = I_max (j / 199)^2`, 200 points: `psi(I) = beta sum w_n p((1 - delta) I + z_n)`
over Gauss-Hermite nodes, `X_j = psi_j^(-E) + I_j`; below `X_0` nothing is carried and `p = f(x)`.
`I_max` doubles from 1 until consumption at the largest stock exceeds `z_max - delta I_max`, with
`z_max` the shock 6 sd above the mean of its log (Kleppe and Oglend's span). Iteration stops when
every grid price moves by at most 1e-12 of itself.

Euler residual between the grid points (midpoints of the lower half of the grid, where the
stationary distribution lives), by a 150-node rule, relative to the price, agriculture's P56 values
(delta 0.003, k 0.009):

| Nodes | Shock span | E 0.3, sigma 0.087 | worst over the cases |
| --- | --- | --- | --- |
| 16 | all nodes | above 1e-3 | grid 800 or 1600 did not help: quadrature error at the kink `x_0` |
| 64 | all nodes | | the extreme node pushed `I_max` to 256 and coarsened the grid |
| 32 | 6 sd | 1.0e-3 | 4.5e-4, 6.9e-5, 1.6e-4 at the other probes |

Final module (`re_storage::tests`, release build, 4 threads): at sigma 0.0727 the worst residual
is 8.1e-4 (E 0.3), 5.3e-4 (E 0.6), 1.5e-4 (E 2); at sigma 0.02, 1.6e-4 (E 0.6) and 3.3e-6 (E 11).
All are inside Gouel's 20-node maximum (1.2e-3). Interpolating the policy linearly in `ln E`
between solves 10% apart gives a carry-out within 8.0e-4 of normal supply of the exact solve at
the midpoints, over E 0.2 to 5. One solve takes 0.003 to 0.29 s; a table of 39 solves over E 0.3
to 11 takes 0.87 s on 4 threads. The bound of 2e-3 on the residual was set after this prototype
ran: it is a numerical tolerance, not a pass criterion of the model.

Policies at sigma 0.0727, delta 0.003, k 0.009 **[measured]**: the deterministic steady state
(the fixed point of `x = 1 + (1 - delta) I(x)`) carries 0.094, 0.050 and 0.024 months of normal
supply at E 0.3, 0.6 and 1, with slopes `I'` of 0.80, 0.72 and 0.65 there; at E 2 and above
nothing is carried at the steady state (`x_0` above 1), though surpluses are stored. A larger
shock raises the steady stock: 0 at sigma 0.005 and 0.02, 0.050 at 0.0727, 0.198 at 0.15 (E 0.6).

## 6. Mapping the policy onto the engine

The engine's stock `S` (P02 cover, months of demand) is mostly working stock: the speculative
stock above is 0.02 to 0.09 months against 1 to 3 months of cover. Options:

- A. Keep ADR 0280's partial adjustment and replace only the target: `T = w + N I(x_hat)` with a
  working stock `w`, the normal net supply `N = Q_bar - delta w` and availability
  `x_hat = ((1 - delta) S + Q - w) / N`. Choosing `w = (s D - Q_bar I_n) / (1 - delta I_n)` makes
  `T = s D` at the steady state, so the calibrated state is unchanged **[derived]**: at `S = s D`,
  `Q = Q_bar`, `x_hat = x_n` and `w + N I_n = s D`. `w >= 0` needs `s rho >= I_n` with
  `rho = 1 / (1 + delta s)`; at the values above `I_n` is at most 0.1 against `s rho` of at least 1.
- B. Instant carry-out (`lambda = 1`): the RE stock without ADR 0280's measured persistence.
- C. Pure Deaton-Laroque, the whole stock speculative: contradicts the measured cover.

`Q_bar` cannot be this tick's supply, which would hide a supply cut. A constant calibrated supply
ignores growth. An exponentially weighted mean with gain 2/13 has mean age 5.5 ticks, the age of a
12-month window, the horizon Gorton, Hayashi and Rouwenhorst (2013) use for the inventory norm
(as for P146's first value); under 0.25% monthly growth it lags by about 1.4% **[derived]**.

## 7. Where the policy lives

ADR 0111 put the table in the pack. The policy depends on E, and the engine's demand elasticity
is per origin cell (`MarketElasticity::demand`, from the calibration), up to about 14,000 cells
**[estimate]**. A pack table would have to fix E per good, or carry a table per cell. A solve per
cell at world build costs about 0.1 s each, too slow. A table per good over a log grid of E
covering the run's stored cells (39 solves over 0.3 to 11, 0.87 s on 4 threads), interpolated
linearly in `ln E`, keeps the accuracy of section 5 and is rebuilt from the run's own inputs, so a
change of P56 or sigma cannot leave a stale table.

## 8. Caveats

1. The literature's world demand elasticities (-0.02 to -0.35) are far below the engine's cell
   elasticities (0.3 and up), which include substitution between origins. The speculative stock
   is correspondingly small. P9's moments (ADR 0111) decide whether the switch beats the release
   rule; this study does not.
2. Shocks are i.i.d. per tick. Harvests are annual and persistent within the year (Gouel and
   Legrand's one-year autocorrelation of production, 0.163). An annual-period model is the
   alternative; it does not fit a monthly tick without a seasonal state.
3. Sigma for goods 0, 1, 2 and 5 is measured at pack build (addendum below). Agriculture's value is 1.55 times the literature check.

## Addendum: the pack's shock sizes (#960, RFC 0421, 2026-12-03)

First owner-side build of `econ_supply_shocks.arrow` (Mac, full 2000 pack, sources as pinned). Method
as section 3: sigma = sqrt(12) times the sd of log world production about an OLS linear trend, 20
annual points 1980 to 1999, n - 2 degrees of freedom **[measured]**.

| Good | Series | Annual sd | sigma per tick |
| --- | --- | --- | --- |
| 0 Agriculture | FAOSTAT world cereals, primary (item 1717), tonnes | 0.0325 | 0.1127 |
| 1 Crude oil, gas, refined fuels | EIA crude oil incl. lease condensate plus dry natural gas, MTOE, summed over countries | 0.0264 | 0.0914 |
| 2 Coal and other mining | EIA coal, MTOE, summed over countries | 0.0479 | 0.1659 |
| 5 Chemicals and metals | USGS DS140 aluminum, copper, iron and steel (steel sheet), lead, nickel, zinc, tons at 2000 unit values | 0.0385 | 0.1333 |

Two data findings from the first build, fixed in the readers and recorded here:

1. **EIA's world crude oil row is not a world total before 1993.** `INTL.57-1-WORL-MTOE` reads 1,476
   MTOE in 1980 and 910 in 1985, then 3,246 in 1993 and 3,557 in 1999; summed over the country
   rows the same series is 3,224 (1980), 2,905 (1985), 3,247 (1993) and 3,557 (1999). Used as it
   stands the row gives an annual sd of 0.139 (sigma 0.48 a tick) for oil plus gas, a coverage break
   read as volatility. The reader now sums the country rows (three-letter codes) for every fuel.
   Gas agrees with its world row to 1.1%; coal to 4.0% (annual sd 0.0479 summed, 0.0517 from the
   world row).
2. **The iron and steel workbook's first sheet is pig iron,** whose unit value is not available.
   The series is its third sheet, steel (world production 850 Mt and unit value 375 $/t in 2000);
   the reader takes a sheet number per workbook.

**Agriculture against the literature check: 0.0325 annual against 0.021, a factor 1.55.** Not tuned
away. The differences from Gouel and Legrand (2017, Table 2) are the aggregate (all primary
cereals in tonnes, against maize, rice, soybeans and wheat in calories), the window (1980 to 1999,
against 1961 to 2006) and the detrending. The window does not explain it in this direction: the
same series over 1961 to 2006 gives 0.0687 and over 1961 to 1999 0.0578 **[measured]**, higher, not
lower. The 1980 to 1999 value is what
RFC 0421 D1 specifies; whether to detrend differently is a question for the owner.

**Follow-up (RFC 0424, #978, 2026-12-04).** The rise with the window is the trend misfitting, not
larger shocks: world crop output grew close to linearly in tonnes, so a line in logs leaves its
concave log in the residuals, more of it the longer the window. RFC 0424 measures good 0 as
Gouel and Legrand's four crops in calories about a least-squares line in levels, uses that trend
for every good, starts each window at the source's first year (1961 at the earliest), reports
first differences as robustness, and has the build compute Gouel and Legrand's own measure on
their 1961 to 2006 sample against 0.021.

**Owner-side build under RFC 0424 (#962, #978, 2026-12-04).** `pack build --econ-only` at main
56c7a980 on the 2000 pack, sources as pinned **[measured]**:

| Good | Window | Annual sd, about a line in levels | First differences / sqrt(2) | sigma per tick |
| --- | --- | --- | --- | --- |
| 0 Agriculture (four crops, kcal) | 1961 to 1999 | 0.0310 | 0.0305 | 0.1074 |
| 1 Crude oil, gas, refined fuels | 1980 to 1999 | 0.0271 | 0.0154 | 0.0938 |
| 2 Coal and other mining | 1980 to 1999 | 0.0468 | 0.0156 | 0.1621 |
| 5 Chemicals and metals | 1961 to 1999 | 0.0996 | 0.0310 | 0.3452 |

Gouel and Legrand's own measure on good 0's series over 1961 to 2006: **0.0217 against their
0.021**: the series reproduces the literature value under their measure and sample. The pack's
own figure, the RFC 0424 measure on 1961 to 1999, is 0.0310, 1.48 times 0.021 (1.55 at the first
build, 0.0325); what remains is the difference between the two measures and windows, not the
series. For good 0 the two estimators
agree (0.0310 and 0.0305). For goods 1, 2 and 5 the line in levels gives two to three times the
first-difference figure; good 5 most (0.0996 against 0.0310, sigma 0.3452 a tick against 0.1333 at
the first build), where metals output over 1961 to 1999 grew faster than a line, so the line in
levels leaves curvature in the residuals, the mirror of what the line in logs did to crops.
Recorded, not tuned: RFC 0424 D2 fixes one trend for all four goods, and the switch is off by
default.

DS140 files pinned (S3 copies of the files behind the USGS page; latest release of each on
2026-12-03): aluminum, iron and steel, lead, zinc 2021; copper 2020; nickel 2019.

## Sources

- Deaton, A. and G. Laroque (1992). On the behaviour of commodity prices. REStud 59(1).
- Gouel, C. and N. Legrand (2017). Estimating the competitive storage model with trending commodity prices. JAE; TSE WP 776 (2018 version read).
- Cafiero, C., E. Bobenrieth and J. Bobenrieth (2011). FAO, Safeguarding food security in volatile global markets, ch. 15.
- Gouel, C. (2013). Comparing numerical methods for solving the competitive storage model. Computational Economics 41; AgFoodTrade WP 2010-03 read.
- Gouel, C. (2013). RECS toolbox guide, version 0.5. AGRODEP.
- Kleppe, T. and A. Oglend (2017). Estimating the competitive storage model: a simulated likelihood approach. arXiv 1701.02156.
- Gorton, G., F. Hayashi and K. G. Rouwenhorst (2013). The fundamentals of commodity futures returns. Review of Finance 17.
- IMF WP/17/15 (2017), Oil prices and the global economy. Kilian, L. (2005), Exogenous oil supply shocks, NBER working paper.
- FAO Food Outlook, February 2002. IEA Oil Market Report, 16 January 2004. USGS Minerals Yearbook 2001, Copper.
