# P5a gate item 2: what a policy-rate shock should do, and how the gate scores it

Date: 2026-12-11. Issue #1099. Feeds the RFC that pre-registers P5a gate item 2.

## Question

`specs/p5/PLAN.md` gate P5a item 2 reads: "A policy-rate shock moves credit, output, inflation and
the exchange rate with plausible signs and lags." It names no shock, horizon, window or tolerance,
and the development laws require pass criteria fixed before the run. This study collects what the
empirical literature says about the four responses, so the shock, the windows and the scoring can
be fixed now, before any P5a gate run.

## Literature

**Output.** Ramey (2016, "Macroeconomic Shocks and Their Propagation", Handbook of
Macroeconomics 2A, chapter 2) compares the main identifications for the United States. Christiano,
Eichenbaum and Evans (1999) give an industrial-production trough of about 0.5% or less per 100 bp,
21 months after the shock. Romer and Romer (2004) give a trough of 1.38% in their VAR, and
Coibion's (2012) medium estimate is 2 to 3% at about 18 months. Gertler and Karadi (2015),
identified from high-frequency surprises, give about 2.2% at 18 months. Miranda-Agrippino and Ricco
(2021, AEJ: Macroeconomics 13(3), 74-107) remove the central bank's information effect from the
high-frequency instrument and find tightening "clearly contractionary", with weaker demand, labour
and credit conditions. Outside the United States, Brandao-Marques, Gelos, Harjes, Sahay and Xue
(2020, IMF Working Paper 20/35), with local projections on 40 emerging and developing economies,
find output falls 1.1% per 100 bp, with the peak about 7 months after the shock when the exchange
rate channel is active and about 10 months when it is not, and no transmission to output in
countries without inflation targeting. Ramey's summary is that all the standard methods give
"rather small effects". Industrial production moves more than GDP, so a GDP trough per 100 bp sits
below these figures.

**Prices.** In Christiano, Eichenbaum and Evans (1999) prices rise slightly at first (the price
puzzle) and are lower after about four years. In Romer and Romer (2004) prices are flat for about
nine months, do not change for 22 months by Ramey's reading, and fall until the fourth year.
Gertler and Karadi (2015) show no price puzzle. In the emerging-market panel, prices fall about
0.33% per 100 bp after 11 months, and only where inflation is targeted. The common finding is a
lower price level two to four years out, with no reliable sign in the first year.

**Exchange rate.** A contractionary pure policy surprise appreciates the currency on impact
(Grundler, Mayer and Scharler 2023, Open Economies Review 34, 341-369: "a strong, but transitory,
appreciation on impact", as Dornbusch overshooting predicts). Recursive VARs instead find delayed
overshooting, with the largest appreciation one to three years out (Eichenbaum and Evans 1995, QJE
110(4)); Scholl and Uhlig (2008, Journal of International Economics 76(1)) find it under sign
restrictions too, and Grundler et al. attribute the delayed part to information shocks peaking
about two years out. Both families agree on appreciation; they differ on when it peaks.

**Credit.** Real estate and consumer loans fall sharply after a tightening, while commercial and
industrial loans do not, and may rise at first (den Haan, Sumner and Yamashiro 2007, JME 54(3)).
Barraza, Civelli and Zaniboni (2019, JFQA 54(2)) trace that early rise to drawdowns of existing
credit lines at large banks, with banks shortening maturities on new loans. Total private credit
therefore falls with a lag and has no reliable sign in the first year.

**Regime.** Transmission to output and prices is found where the currency floats and inflation
is targeted (Brandao-Marques et al. 2020); pegs import the anchor's rate (ADR 0176).

## What the model has today

The floating rule of system 230 is `i = max(lb, r* + pi + a_pi (pi - pi*) + a_y y)` with no
smoothing term, so a shock has to enter the rule as an additive term with its own persistence.
On main the policy rate reaches the real economy only through the exchange-rate rule of
`section.fx` (`fx.rs`); the consumption rule with m and lambda (ADR 0025) and the 7.4 investment
logit do not yet read it, and no stock of private loans exists (bank credit is Branch F, P5b).
The exchange-rate layer and rule are off by default in P5a (ADR 0414). Pre-registering now
therefore fixes the bar the P5a build has to meet; it does not claim the model meets it today.

## Shock

A 100 bp (annual) addition to the shocked country's rule, decaying with a half-life of three
months: Christiano, Eichenbaum and Evans's funds rate returns to zero by about six months, where a
three-month half-life leaves a quarter of the shock. The rule's own response to lower output and
inflation is left in the path, as in the empirical studies, which measure responses to the
innovation with the policy feedback included. The shocked country is the United States, the
largest floating economy of 2000, whose central bank sets its rate by a rule (ADR 0176), and the
one most of the evidence measures. The Federal Reserve had no formal inflation target in 2000; the
emerging-market finding that transmission needs a modern framework concerns credibility and
independence, which it had.
The shock enters in month 12 of the run, so switch-on transients are a year old; paired runs remove
what remains.

## Windows

Months h after the shock, h = 0 the shock month, horizon 48:

| Outcome | Measure | Sign | Window |
| --- | --- | --- | --- |
| Output | Real value added, log difference | negative | Trough at h 6 to 30 (7 to 21 in the studies); mean over h 6 to 24 below zero; trough depth 0.1% to 3% |
| Prices | Consumer price level, log difference | negative | No criterion before h 12 (price puzzle, flat prices); mean over h 24 to 48 below zero |
| Exchange rate | Nominal effective rate, trade-weighted, log difference, up = appreciation | positive | Mean over h 0 to 2 above zero (impact); largest appreciation at h 0 to 36 |
| Credit | Real stock of loans to private non-financial agents | negative | No criterion before h 12 (credit-line drawdowns); mean over h 12 to 36 below zero |

The output depth band is a plausibility bound, not a point target: 0.1% excludes a response that
is a sign in name only, and 3% is the top of the industrial-production estimates, which GDP sits
below.

## Scoring

The counterfactual engine's paired effects (spec 14.5): a branch with the shock and its baseline
under the same draws, over the spec 14 ensemble. A sign criterion is met when the 90% CRN interval
of the window mean lies wholly on its side of zero; a timing criterion is read on the ensemble mean
path; the depth band on the ensemble mean trough. K = 32 members, as RFC 0378 uses for the x10
gate. A run that carries no stock of private loans does not meet the credit criterion: the item
stays unmet until the P5a build provides one, and is not waived by its absence.

## Recommendation

Pre-register the shock, windows and scoring above, run on the P5a gate configuration with
`section.monetary`, `section.currencies` and `section.fx` on, scored on the full pack and checked
on the CI pack, at its largest floating economy, as `policy_rate_shock_has_plausible_signs_and_lags`.
