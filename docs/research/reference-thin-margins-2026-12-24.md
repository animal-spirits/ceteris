# Iraq without capital: why the reference stops at month 204, and labour as an unknown

Date: 2026-12-24. Issue: #1702 (P3 gate item 6, #171). Follows
[2026-12-23](reference-shutdown-edge-2026-12-23.md). Stage: Right.

## Question

On the full pack the tariff comparison's reference solves months 48, 84 and 144 and stops on the way
to month 204, under either wage floor (RFC 0559's follow-up). The owner's Mac ran a diagnostic
(6ec132f3, 2026-12-24, 6 h 14 min):

| Start | Stops at t | Fastest unknown | d/dt |
|---|---|---|---|
| Month 144 | 0.630127 | ln p of good 8 in a province of country 105 | 1.03 |
| The calibration | 0.946641 | the same | 7.05 |

A pseudo-arclength continuation from each stop took 60 more points, t rising all along, so the branch
does not turn back there. It needed 9 to 11 Newton steps for steps of 1.5e-5 in t. An
equilibrium goes on past the stop, and the solver does not.

## Country 105 is Iraq, and loses its capital

At month 204 the pack's drift (ADR 0103) gives Iraq TFP 2.48 times and a fixed factor 2.14e-4 times
its 2000 level, at a labour share of 0.090. The drift has faded in by 0.814 there, so the pack holds
f_gap = -10.4: Iraq ends with 1/32,000 of its capital.

f_gap is the gap in ln K/Y over the labour share (Cobb-Douglas). Here the gap is -0.93, and dividing by
0.09 makes it -10.4. Two faults of #1715 meet in one country:

- The gap takes the steady state at the country's own growth of 1995 to 2000, Iraq's recovery from
  1995 included.
- Under the model's CES (sigma_FL 0.8) no fixed factor reaches that gap: the inversion needs 1 -
  (1 - s_L) e^(rho gap) > 0 and gets -0.15. K/Y cannot fall so far, because output falls with K.

The capital drift's backtest ran on PWT 11 on the same Mac on 2026-12-24, its criterion fixed beforehand
([study](capital-drift-backtest-2026-12-24.md)): no rule beats no drift. The rule as built errs by
0.567 in ln K/Y over 10 years against 0.268 with no drift, and by 0.826 against 0.421 over 20. By that
criterion the capital drift goes, which is #1715's change to make. The rest of this study is
about solving an economy like this one whatever makes it.

## What stalls

On the P2 fixture one country with Iraq's three numbers stops the same solver at t 0.389. On the CI
pack Lithuania at a labour share of 0.09, ln alpha 1.1 and ln phi -10.4 reproduces the Mac's
second stop: the same solver stops at t 0.937, and the one with outputs as unknowns (below), which
creeps on, has good 8 fastest from t 0.939, at 6.8 per unit of t.

With its capital gone the country's workers have almost nothing to work with. Its wage falls by
orders of magnitude, and in its labour-intensive cells the price is input cost to six digits: the
margin p - sum_k a_k q_k is 1e-6 of p. Three things follow.

1. **The acceptance test asks for digits an f64 does not have.** RFC 0559 accepts a point only when
   ln(D / Q) is within 1e-10 in every market, Q read off p. Where output's own-price elasticity is
   1e6, rounding ln p to an f64 moves ln Q by 1e-10. At the fixture's stops every equation is at 1e-12
   and the test sits at 1.0e-10 to 3.1e-10, 0.7 to 1.5 units of elasticity times 2.2e-16, and does not move.
2. **The Newton steps lose accuracy.** Other rows read labour and output off the same prices, and the
   finite differences behind GMRES see their noise: it reports convergence and leaves 0.4 of the
   residual.
3. **The rule for cells near the edge misses these cells.** It reads employment below 0.01 L0. A cell
   near capacity has employment far above L0 and a margin as thin: a price step of 1e-3 takes the whole
   margin and leaves the cell without output, so the step is refused.

## Labour as an unknown

General equilibrium models in mixed complementarity form carry prices and activity levels both as
unknowns, with a market-clearance row for the one and a zero-profit row for the other (Mathiesen 1985;
Rutherford 1995, 1999). The reference does the same where a margin is thin: labour L of the
enterprise is an unknown, with ln(MC(L) / p) = 0 as its equation, and output, use, wages and the
fixed factor's income are functions of L. Nothing is read off the margin any more.

The unknown is v = (L / L_ref)^-rho, L_ref the labour at the last point. Marginal cost is

    MC = w L0 / (A VA0 s_L) (s_L + (1 - s_L) (L / L0)^-rho)^((1 - rho) / -rho)

so MC^(-rho / (1 - rho)) is linear in v from the edge where supply stops (v = 0) to capacity
(v without bound). ln Q and ln L fall without bound at the edge. v does not.

| Case | Before (RFC 0559) | Output unknown, ln y | Labour unknown, v |
|---|---|---|---|
| Fixture, s_L 0.09, Iraq's drift, countries 0 to 2 | stop, t 0.36 to 0.39 | 25 to 29 points | 17 to 20 points |
| Fixture, s_L 0.03 | not run | 48 to 54 points | 22 to 27 points |
| CI pack, Latvia, s_L 0.09, ln alpha 0.9, ln phi -8.45 | at t 0.990 when stopped at 50 minutes, in steps of 1e-3 | solves, 1,318 s | not run |
| CI pack, Lithuania, s_L 0.09, ln alpha 1.1, ln phi -10.4 | stops, t 0.937 | creeps from t 0.93, 3e-4 a step | solves, 873 s |
| Fixture, the country of RFC 0559's test, k = 4 | solves | stops, t 0.993 | solves, plain residual 7e-12 |

The last row needs one more thing. As a country dies out its scale is a nearly singular direction: a
Newton step of 4e-3 along it raises residuals of 7e-9 to 4e-7, by its square, and the residual
test cuts it to nothing. The natural monotonicity test (Deuflhard 2004, section 3.3) accepts a step when
the correction that follows it at the same Jacobian is smaller, here at most half.

On the CI pack's own drift the nine months item 6 reads solve as before: the same provinces at the
floor and the same tariff effects to all seven digits printed, at residuals of 6e-13 or less.

## What the tolerance now says

Every equation is still held to 1e-10: each market's ln(D / Q), each thin enterprise's ln(MC / p), each
labour market. What is gone is a second reading of the first with Q recomputed from the rounded price.
Recomputed so, the roots above are within 1e-7 at margins of 1e-6 of the price.

## Not shown here

- Whether the full pack's months from 204 on solve. That is a run on the owner's Mac. Without the
  capital drift (#1715) those months are another economy, in which Iraq keeps its capital.
- That Iraq's margins on the full pack are as thin as in these cases. It is inferred from the same
  labour share and drift, the same good, and the same pattern of steps.
