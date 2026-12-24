# Z13 (T1) on a world where Marshall-Lerner holds

Date: 2026-12-24. Issue #1643, after RFC 0541. Test: `crates/ceteris-calibrate/tests/zoo_dynamics.rs`.

## Question

RFC 0541 kept T1's rules and moved the test: the two islands, each the only origin of its good,
cannot show a price-specie flow. Does the E3 package return the external balance on a world where
import demand is elastic, by the rules fixed on 2026-11-11?

## World

`two_countries(0.0)`, the zoo's Z2 world: two identical countries of two provinces, both making both
traded goods, one local good, no intermediates. Before the first graded run the test checks the
Marshall-Lerner sum from the steady state's import shares, counting substitution across origins
alone, `theta (1 - lambda)`: 15.95, against 0 on the two islands. The shock is T1's, a non-tariff
barrier x3 on country 0's exports, money fixed, drift off, 1,200 ticks beside an unshocked twin.

## Results

The gap is country 0's money gained a tick over the twin's, as a share of income.

| kappa_w, delta_w | Deficit at the peak | Half-life, ticks | Swings after the peak, over it (tick) | Lowest output, country 0 and 1 |
| --- | --- | --- | --- | --- |
| 0.1, 0.5 (starting) | -0.0111, tick 0 | 15 | -0.071 (174), +0.0075 (486), -0.0010 (840) | 0.955, 0.995 |
| 0.1, 0 | -0.0111, tick 0 | 15 | -0.072 (169), +0.0073 (477) | 0.975, 0.997 |
| 0.2, 0.5 | -0.0111, tick 0 | 15 | -0.071 (168), +0.0070 (475) | 0.975, 0.997 |

- Met at all three: country 0 runs the deficit, the half-life is measured, output stays above 0.95.
- Not met at any: at most one overshoot. The gap crosses zero two or three times, counting a
  sign from a thousandth of the peak. The second swing is 0.8% of the peak, 8e-5 of income.
- Country 0 loses 11.3% of a month's income in money and both countries end within 7e-6 of the
  twin's output: the flow stops by itself, which is Hume's mechanism.
- The swings are not the wage rule's: with wages and employment frictionless they are -0.070 (164)
  and +0.0066 (466). What sets their period has not been traced.
- Lowest output follows the effective downward wage speed `(1 - delta_w) kappa_w`, as on the two
  islands: 0.955 at 0.05 a month, 0.975 at 0.1.

## Conclusion

The E3 package gives a price-specie flow where import demand is elastic. T1 is still not met as a
whole: its overshoot rule fails by a small damped swing. The rule is not changed after the result.
Z13 stays a report until P39 and P40 are fitted (RFC 0541); the wage speed moves the output rule and
not the swings, so the fit will not settle the overshoot rule.
