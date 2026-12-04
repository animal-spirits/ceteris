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

PENDING

## Answer

PENDING

## Negative results

- A floor in world price index units (first prototype): simpler, but the value of not working
  is consumed locally; with a border shock local consumer prices move against the world index,
  so it understates the floor where traded goods get dearer.
