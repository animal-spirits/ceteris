# The reference's labour closure where value added cannot pay a wage

Date: 2026-12-04. Issue: #993 (from #992; refs #989, #942). Main 9ec17a4. Stage: Right.

## Question

On the CI pack the reference GE model has no equilibrium past border x2.28: value added per unit
in one Slovenian province (1189) reaches zero, and with employment held at the natural rate,
N = (1 - u*) L^s, its wage goes to zero with it (study of 2026-12-04 on continuation, ADR 0565).
Should the reference admit unemployment above u* where value added cannot pay a positive wage,
and if so, with which closure?

## What the agent model does at that corner

The frictionless agent model clears each province at N on its labour targets (econ SPEC,
Frictionless mode; ADRs 0089, 0093, 0266). Where no enterprise would hire at any wage it has no
root, and the wage halves each tick (ADR 0554 keeps it instead where the local chain blocks every
hire). Nothing stops the halving: the wage rule has downward rigidity (P40, off when
frictionless) but no floor, and minimum wages, which design 8.7 lists, are not built. So the
frictionless agent model's rest point at such a corner is a wage near zero, which is the
reference's non-existence seen dynamically: its x10 run (#989) never reaches a rest point there.

A zero-wage corner cannot close the reference either. At w = 0 an enterprise with positive value
added per unit wants unbounded labour (the CES labour target is infinite at w = 0), so a corner
equilibrium needs value added per unit exactly zero in every hiring sector of the province, with
employment indeterminate there: labour becomes a free good (Mathiesen 1985), and ln w, the
reference's unknown, has no value.

## Closures in the literature

| Closure | Where used | Static equilibrium past the corner |
| --- | --- | --- |
| Full employment, flexible wage | Most CGE and quantitative trade models (Boeters and Savard 2011, CPB DP 201; Costinot and Rodriguez-Clare 2014) | None here: the current closure |
| Fixed or minimum wage, unemployment | CGE "Keynesian" closures; minimum wages by household class (Dixon and Rimmer 2003, in Boeters and Savard) | Yes where a floor is legislated |
| Wage curve | Blanchflower and Oswald; regional CGE (Boeters and Savard) | Yes, but moves every equilibrium |
| Downward nominal wage rigidity, W_t >= delta W_{t-1} with slackness | Rodriguez-Clare, Ulate and Vasquez (NBER w27905), China shock | No floor at a steady state: the long run is full employment |
| Non-employment with an outside value | Caliendo, Dvorkin and Parro (2019): non-employment as a state with home production; Kim and Vogel (2021, AER: Insights): unemployment benefits as the outside option with matching; home production (Benhabib, Rogerson and Wright 1991) | Yes: workers do not work below the value of not working |

Kim and Vogel's evidence (2018 draft, pp. 9-10) is the case for an employment margin: for
non-college workers, the China shock's effect on income per head runs mostly through employment
(30%) and participation (54%), not wages. A closure that holds employment at the natural rate
puts all of a large shock on the wage.

## The value of non-employment

Chodorow-Reich and Karabarbounis (2016, JPE; NBER w19678 rev. 2015, Table 4, p. 33) measure
the flow opportunity cost of employment z = b + xi (forgone benefits plus the value of
non-working time in consumption units) relative to the after-tax marginal product of
employment: 0.47 with separable preferences and with constant Frisch elasticity, 0.75 and 0.96
with non-separable preferences, the last calibrated to rationalise Hagedorn and Manovskii's
0.955. Benefits alone are 0.06 of the marginal product in the US. Other values in use: Shimer
(2005) 0.40 (benefits only), Hall and Milgrom (2008) 0.71.

In the model the base wage w0 is the marginal value product of labour at the data state (the
calibration sets it from s_L VA0 / N), so z / MPL maps to floor / w0.

## The closure prototyped

Each province's labour market is the complementarity

```
w_i >= z w0_i P_i / P_i0,   L*_i <= N_i,   one of them binding
```

with P_i the province's consumer price index (its row of the world index's weights, the base
from the export's base prices), so the floor is a real value in the province's own consumption
units and the system stays homogeneous of degree zero in prices and wages. It is solved as
phi(a, b) = 0, phi the Fischer-Burmeister function, a = ln(w / floor), b = (N - L*) / N: phi is
b to first order wherever the floor is slack, so the root is the natural-rate root there.
Households are paid the wage bill w L* (w N where labour clears), so the goods markets' values of
excess demand sum to zero (Walras's law) and the price index replaces the equation of the active
market with the largest base output value instead of a labour equation. On the growth path the
floor grows with productivity, as the wage does on a balanced path.

At z = 0.47 the floor is slack at the data state of every pack (w = w0, a = ln(1 / 0.47) = 0.76)
and the fixture's reference is unchanged within its golden tolerances. A fixture province whose
productivity falls to a fifth stops at its floor with unemployment above u*
(`a_province_below_its_floor_takes_unemployment`).

## Results on the CI pack

The border sweep of RFC 0427 rerun under the floor closure, from the #989 exports (border x1, x3,
x5, x10; CI pack at main 9ec17a4 with this change), by continuation from the base root
(`ceteris reference solve --from`). The base root has every floor slack (lowest
a = ln(w / floor) = 0.26, Slovenian provinces 1150 and 1214; 1189 at 0.33).

| Border | Converged | Residual | Seconds | Provinces at the floor | World employment below N |
| --- | --- | --- | --- | --- | --- |
| x3 | yes, t = 1 | 2.8e-13 | 3,357 | 384 of 1,340 | 0.30% |
| x5 | yes, t = 1 | 3.7e-13 | 4,060 | 500 | 0.46% |
| x10 | yes, t = 1 | 7.9e-12 | 5,062 | 531 | 0.63% |

The step in t never fell below 0.02, where the natural-rate branch had needed 1e-4 near
x2.26. Every province satisfies the complementarity: at the floor, a = 0 to 1e-10 and L* < N; off
it, L* = N.

Unemployment (u, against labour supply) in the countries with a province at the floor, provinces
at the floor in brackets, and the real wage bill (wage over the province's consumer index times
employment, summed) relative to the border x1 root:

| Country | u at x3 | u at x5 | u at x10 | Wage bill x3 | x5 | x10 |
| --- | --- | --- | --- | --- | --- | --- |
| MLT | 88% (57/57) | 93% (57/57) | 96% (57/57) | 0.09 | 0.04 | 0.03 |
| CYP | 69% (5/5) | 78% (5/5) | 86% (5/5) | 0.17 | 0.12 | 0.08 |
| EST | 45% (13/15) | 69% (15/15) | 81% (15/15) | 0.22 | 0.12 | 0.07 |
| SVK | 64% (8/8) | 72% (8/8) | 75% (8/8) | 0.18 | 0.14 | 0.13 |
| LUX | 50% (3/3) | 66% (3/3) | 74% (3/3) | 0.24 | 0.16 | 0.12 |
| LTU | 45% (10/10) | 60% (10/10) | 68% (10/10) | 0.27 | 0.20 | 0.16 |
| LVA | 28% (61/116) | 51% (116/116) | 67% (116/116) | 0.35 | 0.23 | 0.16 |
| HRV | 41% (19/21) | 53% (21/21) | 60% (21/21) | 0.32 | 0.26 | 0.22 |
| SVN | 32% (119/177) | 41% (158/177) | 44% (163/177) | 0.34 | 0.30 | 0.28 |
| BGR | 26% (14/28) | 34% (19/28) | 38% (23/28) | 0.39 | 0.34 | 0.31 |
| HUN | 29% (21/43) | 36% (28/43) | 38% (28/43) | 0.36 | 0.32 | 0.31 |
| GRC | 11% (1/13) | 20% (3/13) | 38% (12/13) | 0.55 | 0.44 | 0.33 |
| CZE | 25% (14/14) | 32% (14/14) | 34% (14/14) | 0.37 | 0.33 | 0.33 |
| ROU | 15% (30/42) | 24% (41/42) | 28% (42/42) | 0.48 | 0.42 | 0.40 |
| ITA | | | 17% (6/110) | 0.84 | 0.75 | 0.57 |
| AUT, BEL, NLD, IRL, PRT, GBR | 6 to 8%, 1 to 7 provinces | | | 0.51 to 0.91 at x10 | | |

No province of CHN, DEU, DNK, ESP, FIN, FRA, JPN, POL, SWE, USA or ROW reaches its floor; their
real wage bills at x10 are 0.59 (DNK) to 0.98 (CHN) of the x1 root's. Slovenia's province 1189,
where the natural-rate branch ended, is at its floor from x3 with u = 79% (x3), 83% (x5), 84%
(x10).

Sources: `e993` sweep logs and solutions at this branch's head; the per-province figures from the
solutions' `wages.arrow`, `enterprises.arrow` and `prices.arrow` with `model::evaluate` for the
consumer index (a throwaway diagnostic, not committed).

## Answer

Yes. With the floor at the value of non-employment the reference has an equilibrium at border
x3, x5 and x10 on the CI pack, reached by continuation from the base root with residuals below
1e-11, so the border x10 criterion (ADR 0090) has a reference. The shock lands where Kim and
Vogel put a large one, on employment: small, open economies that import most of their
intermediate inputs (Malta, Cyprus, the Baltic states, Slovakia, Luxembourg) lose most of their
employment, the large ones none. The magnitudes are those of a frictionless static model under a
uniform tripling to tenfold of every border crossing's cost, near autarky for those economies;
they are the reference's answer, not a calibrated forecast. The agent model takes the same floor
next (D4, #996), with this sweep as its oracle.

## Negative results

- A floor in world price index units (first prototype): simpler, but the value of not working
  is consumed locally; with a border shock local consumer prices move against the world index,
  so it understates the floor where traded goods get dearer.
