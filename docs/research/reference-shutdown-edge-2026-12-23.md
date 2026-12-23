# A country shrinking to nothing: the reference near its shutdown edge, and the floor that takes it there

Date: 2026-12-23. Issue: #1702 (P3 gate item 6, #171). Main 1c5800fe. Stage: Right.

## Question

RFC 0557's continuation solves the CI pack at all nine months item 6 reads. On the full pack (the
owner's Mac, 7a79d969) it solved months 48, 84 and 144 and stopped on the way to month 204, at t
0.648 of the step from 144, with the step below 5e-5 and the fastest unknown the price of a local
good in one province of country 105, moving by 1.03 per unit of t. Is that a fold, a change of the
floors that bind, a cell losing its supply, or the end of the equilibrium?

The full pack is not in the cloud. The cases below make the same thing happen on the P2 fixture and
on the CI pack calibrated at 099f58b (1,340 provinces). That country 105 is such a case is inferred
from the same signs (a step that halves while no price moves fast, the residual of the first
predictor growing at a constant step), and is checked on the Mac.

## The case

The initial drift (ADR 0103) gives each country multipliers [alpha phi, phi] on A and L0: alpha its
TFP, phi its fixed factor F, written so because VA(A, F0 phi, L) = VA(A phi, F0, L / phi). Bulgaria
has the CI pack's largest phi, 4.9 at month 204. Its log drift is multiplied by k; on the fixture one
country takes alpha = 1 and phi = e^k.

## The step collapses near the shutdown edge

With sigma_FL = 0.8 (P08) labour's marginal product is bounded, so below a positive value-added
price an enterprise hires no one. Just above it output is a fourth power of the price gap: ln Q
falls without bound while ln p hardly moves. A cell whose demand dies out follows its price down
to that edge, a predictor step h crosses it once h^2 is of the order of the gap, and past it
ln(D / Q) is flat in the cell's own price. The step in t shrinks with the gap.

The same equation read the other way, p = MC(D), is smooth down to D = 0 and has a slope on both
sides of the edge. Reading cells below a hundredth of their base employment so:

| Case | ln(D / Q) everywhere | ln(MC(D) / p) near the edge |
|---|---|---|
| Fixture, country 1, k = 4 | stops at t 0.973, employment 3e-7 of natural | solves, 18 points, residual 1.6e-11 |
| Fixture, country 0, k = 4 | solves, 14 points | same root, 8 points |
| CI pack, Bulgaria k = 5, t 0.53 | step 1.3e-3 and falling | step 0.16 |
| CI pack, Bulgaria k = 7, t 0.39 | step 6e-4 | step 0.08 |

Roots agree where both converge, and no tolerance moves: a point is accepted only when ln(D / Q)
itself is within 1e-10 in every market.

## Past the edge there is an end

The fixture's k = 6 cases still stop, at ln phi 4.5, 4.0 and 4.9 in countries 0 to 2, and Bulgaria
k = 5 is stopping at ln phi 6.1. Here the unknowns run away: the fastest moves by 1.6e3, 1.9e2 and
5.1e3 per unit of t on the fixture and by 1.1e2 and rising on the CI pack, employment is 1e-9 to
1e-10 of the natural rate and prices of local goods diverge. That is the end of the equilibrium, not
a failed search.

The cause is the wage floor (ADRs 0566 to 0568), which grows with the A multiplier, alpha phi, in
the agent model (RFC 0428 D4) and the reference (ADR 0594) alike. The marginal product of labour
does not. At base employment it grows by

    m = alpha ((1 - s_L) phi^rho + s_L)^((1 - rho) / rho)

which for rho < 0 never passes alpha s_L^((1 - rho) / rho), however much capital comes. So a country
whose fixed factor grows enough has a floor above anything its workers can produce: every province
goes to its floor, employment falls, and once the floor's cost in local goods exceeds what labour
yields in them no price clears the market.

It is not only a limit case. At month 204 of the CI pack, on its own drift:

| Floor grows with | Bulgaria's employment, of natural | its provinces at the floor | provinces at the floor, all |
|---|---|---|---|
| alpha phi (now; Bulgaria 3.05) | 0.309 | 28 of 28 | 121 |
| m (Bulgaria 1.49) | 0.980 | 6 of 28 | 166 |

A fivefold rise in capital puts 69% of Bulgaria out of work. Where phi < 1 the error runs the other
way: Latvia's floor falls to 0.066 of its base while its marginal product falls to 0.158.

The floor's own source says what it should follow. Chodorow-Reich and Karabarbounis (2016; NBER
w19678, p. 4) measure the opportunity cost of employment against the marginal product of
employment, find its elasticity to it above 0.8 and typically close to 1 across specifications, and
say it moves roughly in proportion to it. Study 2026-12-04 (labour closure) maps their ratio to
floor / w0 because w0 is labour's marginal value product at the data state. With the floor at m,
Bulgaria k = 5 (phi 2,800) solves to t = 1.

## What follows

- The reference reads cells near the edge from their marginal cost. It changes no root and no
  criterion.
- The floor's growth under drift is a change of the model, in the agent model as in the reference,
  so the gate items read with the drift on are run again. RFC 0560.
- The capital gap itself deserves a look: `f_gap` is the log capital-output gap over s_L, exact where
  VA is Cobb-Douglas. At sigma_FL = 0.8 the ratio responds more to capital, so large gaps are
  overstated.

## Not shown here

Which country 105 is, its phi and s_L, and whether the full pack's month 204 and later have an
equilibrium with the floor at alpha phi.
