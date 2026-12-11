# B1, a country price term on the external balance: does the E3 package need it?

Date: 2026-12-11. Issue #1164. Feeds RFC 0454. Harness and spike: branch `claude/1164-b1-spike`,
commit a69a942 (`crates/ceteris-calibrate/tests/zoo_dynamics.rs`; the spike adds kappa_e to the
anchored rule's nominal term). Not for merge.

## Question

T1 of `reports/modelling-research-2026-11-11.md` (zoo Z13) asks whether the E3 package alone
gives price-specie flow, which decides whether B1 is needed. B1 adds kappa_e (x_c - xbar) to
every price of country c, x_c its net money inflow over its income, xbar the income-weighted
mean, so the term is mean-zero. RFC 0341's follow-up records Antonio's note that the model
needs both a credit limit and a balance-of-payments price; RFC 0365 made ADR 0228 (Gabaix and
Maggiori exchange rates) that price for floating currencies. B1 would be the price for
countries that share a numeraire or a peg.

## Setup

T1 as in #1164: `two_islands()` (two countries of one province, one traded good each with a
sole origin, one local good, no intermediates), calibrated to its steady state, money fixed,
E3 package on (ADRs 0343 to 0345), drift off, a non-tariff barrier x3 on country 0's exports,
1,200 ticks beside an unshocked twin. The gap is country 0's money inflow per tick less the
twin's, over its base income. The spike computes x_c from the change in each country's money
(pops, enterprises, markets, rebate, dividend and government accounts) between repricings and
subtracts kappa_e (x_c - xbar) from the nominal term of each province of c.

## Results on the two islands

1. The balance closes without B1. Country 0's money stock rises by 0.134 of its income in two
   ticks, falls back to 0.1035 by tick 23 and settles at 0.1094 from tick 180. The per-tick gap
   is 0.104 at impact, 3.4e-3 at tick 2, and under 1e-3 of income from tick 10, apart from
   one event at ticks 99 to 103 (gap -2.5e-3, then +3.3e-4).
2. kappa_e does nothing measurable. Over kappa_e in -0.2, -0.05, 0, 0.05 and 0.2, country 1's
   lowest output moves between 0.9346 and 0.9368 of the twin (0.9359 at 0), the end state is
   the same to 1e-8, and the sign changes after the peak go from 3 (kappa_e -0.2) to 8
   (kappa_e 0.2): a positive gain only adds wiggles. The gap is an impulse that closes in two or
   three ticks, so x_c is near 0 after tick 3 and B1 has nothing to act on.
3. E3 settles at the frictionless equilibrium. The frictionless run of the shocked world
   (`EconParams { frictionless: true }`, 6,000 ticks) ends with country 1 at 0.97667 of the twin's
   output and employment 0.9084 of labour supply against 0.94 (u* 6%): the wage floor of ADRs
   0566 to 0568 binds, because country 1's consumer prices include the import at three times its
   cost and its wage has to fall 21% against the twin. The E3 run ends at 0.97667 too, with the
   same employment. So 2.3 points of T1's output loss are the shocked world's equilibrium, not
   an adjustment failure.
4. What fails T1 is the transient. Under E3, country 1's output is 0.936 of the twin at tick 11,
   0.958 of its own settled level. Its nominal wage falls about 0.5% a tick while its prices
   fall faster (its local good 0.82 of the twin at tick 13), so employment drops to 0.835 of supply
   by tick 12 before the wage catches up; the floor starts to bind near tick 99, which is likely
   the event in item 1 (inferred from the timing, not traced). This is the speed of the wage
   rule (kappa_w, the rigidity of ADR 0019), not a missing external closure.

## Results on the fixture

`small_world()` calibrated to its steady state, E3 on, 1,200 ticks beside an unshocked twin,
gap per country over its base income:

| Shock | kappa_e | Largest gap, ticks 121 to 240 | Lowest output, countries 0 to 3 |
| --- | --- | --- | --- |
| ntb x3, 0 to 1 | 0 | 1.5e-3 | 0.9449, 0.9704, 0.9974, 0.9888 |
| ntb x3, 0 to 1 | 0.05 | 8.8e-4 | 0.9511, 0.9792, 0.9981, 0.9907 |
| border x10 | 0 | 0.58 (country 3) | 0.9933, 0.9902, 0.994, 0.0 |
| border x10 | 0.05 | 0.29 (country 3) | 0.9937, 0.9903, 0.9943, 0.0006 |

- ntb x3: E3 closes every gap (under 1e-5 of income after tick 480). B1 at 0.05 shortens the
  tail and lifts the troughs by 0.6 and 0.9 points; the final money stocks are the same.
- Border x10: country 3, the island, loses money every tick, 5.2 incomes by tick 1,200 at
  kappa_e 0 and 11.3 at 0.05, with its output at 0. At kappa_e 0 the whole world collapses
  between ticks 1,081 and 1,200 (every country's output at 0.2% of the twin). This is the
  unbounded deficit of RFC 0341 and #985, which the credit limit is meant to bound; B1 doubles
  the drain instead of closing it.

## Why the toy and the fixture differ: the sign of B1 depends on Marshall-Lerner

Linearize two countries with fixed world money, setting aside the markets' own price response
to isolate B1's. Let r be country 0's log price level over
country 1's and m country 0's money over its base. The balance is B_0 = b_r r + b_m m, where
b_r < 0 if the Marshall-Lerner condition holds (the import demand elasticities sum above 1) and
b_m < 0 is absorption (more money, more spending, more imports). B1 gives
dr = kappa_e k B_0 with k = 1 / Y_0 + 1 / Y_1, and dm = B_0 / M_0. One eigenvalue is 0 (the
price level follows the money stock, which is price-specie flow), the other is
kappa_e k b_r + b_m / M_0. With Marshall-Lerner, any kappa_e > 0 speeds the closure, up to the
discrete-time edge |1 + kappa_e k b_r + b_m / M_0| < 1, a J2-style limit. Without it, b_r > 0
and kappa_e > 0 slows the closure and destabilizes it past kappa_e = -b_m / (M_0 k b_r).

On the two islands each good has one origin, so the only substitution is the households'
across goods (sigma 0.6): each import demand elasticity is about sigma (1 - s) = 0.4 at an
import share of a third (income effects ignored), and the sum, 0.8, is below 1. B1's positive
gain is on the wrong side there, which is what the added sign changes show. The fixture has
several origins per good at theta near 4, where the condition holds, and B1 helps a little.
The two-island toy cannot pass a price-specie test with any positive price closure; it tests
the quantity closure and the labour market.

## Conclusion

- B1 is not needed for the external balance to close under E3: without it the gap is under
  1e-3 of income from tick 10 on the two islands and in ticks 241 to 360 on the fixture's ntb
  x3 (1.9e-4 at most), and the two-island run settles at the frictionless equilibrium.
- It does not address the case it was meant for: the island at border x10 drains faster with
  it. That deficit is the credit limit's (#985, P5b).
- Where it helps (fixture ntb x3), the gain is small and rests on Marshall-Lerner, which fails
  in sole-origin worlds; kappa_e has no source (CA reversal speeds of Freund 2005 and
  Milesi-Ferretti and Razin 1998 are named in the note, unverified here).
- T1 stays not met under E3, and the cause is the wage rule's speed in country 1 (output 0.958
  of its settled level at tick 11) plus small tail oscillations of the balance, not the absence
  of a price closure. Restating T1 against the shocked equilibrium was considered and not done:
  it would change a pass criterion after seeing the result, and the transient still misses the
  sign rule.

Recommendation: defer B1. Revisit when the credit limit lands (P5b) and the island case is
bounded, or when a currency union is modelled and its members need an adjustment channel beyond
markets and wages.
