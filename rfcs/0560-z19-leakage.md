# RFC 0560. Z19 runs as a SIM economy: income tax as the leakage, the consumption rule on

Status: accepted
Date: 2026-12-23
Design sections: 8.2, 9.6; `specs/econ/SPEC.md` (Equilibrium nesting); amends ADR 0911's Z19 test
Release: 1.0, P5a (#1711, from #1691 and #1650)
Research: [A steady state for Z19: taxes as the leakage, the consumption rule as the damping](../docs/research/z19-leakage-2026-12-23.md)

## Summary

RFC 0553 set Z19, the Leontief multiplier, as a government purchase at fixed prices (ADRs 0910
and 0911) with every tax at zero, the revenue shares summing to one and pops spending their whole
balance. That setup failed on PR #1713's code: it has no stationary state. The purchase is
borrowed, nothing leaks, and pops' money rises from 3.6e8 minor units at tick 0 to 3.6e9 at tick
1,199, with employment at the labour supply by tick 5 (#1711). In a stock-flow consistent
economy a borrowed purchase has a stationary state only when taxes on income close the deficit,
at `Y* = G / theta` (Godley and Lavoie 2007, ch. 3, model SIM), whatever pops' propensities. This
RFC sets Z19 up as a SIM economy: an income tax with no transfers paid out of it, a standing base
purchase that the tax balances at the calibrated state, the consumption rule at its literature
start to damp the path, and the shock a 1% and 10% rise of the base purchase. The grade and the
pass numbers SMALL 0.02 and LARGE 0.10 do not change. No engine code is needed: every piece is on
main or in PR #1713, and the change is the test's setup in `zoo_statics.rs`.

## Decisions

### D1. What is Z19's leakage?

Options:

- A. Taxes on income, as SIM. The fiscal system has the personal income instrument at rate theta
  (informality 0, capacity 1, compliance 1), every other rate 0, every spending share 0 and
  interest 0, so the purchase is the government's only spending and the tax is not paid back.
  From tick 0 a standing purchase `final_demand.0.<g>` of `G0_g = gamma f0_g p_g` stands, f0 and
  p each good's final demand and price in the run without purchase or tax, and
  `theta = G0 / W0`, W0 that run's wage income, the instrument's base: the calibrated state is
  then the base's stationary point. At tick 1 each purchase is set to `(1 + s) G0_g`. Stationary
  states need `theta W = G`, so SIM predicts `dW / W0 = s`. System 232 already takes the
  instrument from pops by wage income, and RFC 0542 D3 (ADR 0870) keeps that payer, so this
  needs neither #1657 nor its pack tables (#949).
- B. A household saving rule with no tax. The sectors' net lending sums to zero, so pops save
  the deficit every tick and their money rises by G whatever the rule; measured with the
  consumption rule on, money grows 8.0e6 minor units a tick and output reaches the cap at tick
  66. A hoarded saving rate would hold the flows while money and debt grow without bound, the
  stock-flow inconsistency SIM excludes, and is a household behaviour no ADR has.
- C. An impact multiplier read at a window fixed in advance on the old setup: no stationary state
  is read at all, and measured at ticks 2 to 6 the miss is 0.54 to 1.00 at 1% and 0.85 to 1.00 at
  10%, the cap binding from tick 2 at 10%.
- D. Balanced-budget finance, a tax equal to the purchase each tick: money stays constant and,
  with the purchase in the base composition, df is near zero, so the toy tests nothing; it is
  ADR 0910's rejected option D.

Recommendation: A, because a stationary state with a borrowed purchase exists only with a
leakage on income (Godley and Lavoie 2007; Kahn 1931; the Type II closure of Miller and Blair
2009, ch. 2, which is singular when all income is spent), its level is set by G and theta alone,
the engine already has the tax and its payer, and in the run the wage income moves by s to five
figures with `theta dW = dG` (study, finding 5).

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0925

### D2. Which consumption rule does Z19 run under?

Options:

- A. `section.consumption` on at tick 0, at its literature start (ADR 0709; `LITERATURE`, a1 0.40,
  lambda 0.035, g 0.0328, w* 0). Measured under D1 A: every base and shocked run is steady over
  its last 50 ticks to 2.3e-8 or less.
- B. The run default, which spends the whole balance every tick (ADR 0709, `SPEND_ALL`). Under D1
  A its stationary point repels: from a 0.08% first step output reaches the labour cap by tick
  55 and cycles between about 0.6 and 1.0 of supply, and at every gamma tried the largest
  |d ln x| over the last 50 ticks is 0.03 to 0.44. The likely cause is the demand-led rule's
  stock term acting as an inventory accelerator (Metzler 1941) with nothing to damp it.

Recommendation: A, because the stationary state of D1 does not depend on the rule's parameters,
so the rule tunes nothing that is graded; the rule is the household behaviour the design
calibrates (ADRs 0705 to 0709, on Fagereng, Holm and Natvik 2021), not one added for the test;
and the run default is the P2 stand-in that ADR 0709 replaces in a named golden move.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0926

### D3. How large is the shock, and when is the run read?

Options:

- A. The shock s is 1% and 10% of the base purchase (D1 A), graded at SMALL and LARGE as now;
  gamma is 0.05; the toy's unemployment is 0.20 (`ToyWorld::unemployment`, 0.06 by default); and
  both the base and the shocked run must pass, beside the labour-cap rule, an output steadiness
  check: the largest |ln(x_e(1,200) / x_e(1,150))| over enterprises with output is at most
  `benchmark::STATIONARY_TOL` (1e-6), the tolerance of the zoo's price check, which fixed prices
  make vacuous. Reported, not graded: `theta dW / dG` (1 at a SIM stationary state) and the
  output multiplier the old test reports.
- B. The shock as RFC 0553 sized it, s of each good's base final demand: with the base purchase
  a share gamma of final demand, the predicted move is `s / gamma` of the base, 20% and 200% at
  gamma 0.05, so the small shock is not small and the large one leaves any labour slack.
- C. As A without the steadiness check: one phase of the spend-all cycle grades at 0.0021, so
  the grade alone can pass a run that has not settled (study, finding 4).

Recommendation: A, because it makes the predicted move s itself, which is the pairing of SMALL
with a 1% move and LARGE with a 10% move that the zoo's numbers were fixed for; at 0.06 the 10%
move needs more employment than the 6% slack holds (study, finding 6), while at 0.20 the run ends
at 0.88 of supply; gamma 0.05 keeps the base's first ticks off the cap, which gamma 0.2 reaches
at tick 1, and the miss is 0.00068 at both, so gamma is not chosen to pass; and the steadiness
check is the zoo's own condition for reading a run, applied to quantities because prices do not
move.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0927

## Pass criterion

Unchanged: dx against `(I - A)^-1 df`, df all measured final demand, the largest miss over the
largest predicted move at most SMALL 0.02 at the 1% shock and LARGE 0.10 at the 10% shock, and a
failure, not a skip, if the labour cap binds at the read tick (ADR 0911). The measure was not
wrong; the setup had no state to measure.

The old setup failed. Its setup changes after a run, so the old and new are recorded here, as the
Right gate requires of any change made after seeing a result:

| | RFC 0553 (failed, #1711) | This RFC |
| --- | --- | --- |
| Tax | every rate 0 | personal income at `theta = G0 / W0` |
| Revenue paid out | shares 1/7 each, summing to 1 | shares 0 |
| Base purchase | none | `G0_g = 0.05 f0_g p_g` from tick 0 |
| Shock at tick 1 | `s f0_g p_g`, s 1% and 10% | `(1 + s) G0_g`, s 1% and 10% |
| Consumption | spend-all (run default) | `section.consumption` at its literature start |
| Unemployment | 0.06 | 0.20 |
| Read conditions | price steadiness, labour cap | output steadiness added, labour cap |
| SMALL, LARGE | 0.02, 0.10 | 0.02, 0.10 |

The new setup was run in a spike on PR #1713's head f1526cec before this RFC: miss 0.00068 at
both shocks and both gamma tried (0.05, 0.2), steadiness 2.3e-8 or less, cap slack at the read
tick (study, finding 5). The pass numbers were fixed before Z19's first run and are not changed
here; the choice between setups rests on whether a stationary state exists and is reached, which
is findings 1 to 4 and 7 to 9, not on the miss.

## Earlier decisions this touches

- ADR 0911: amended by D1 to D3; its Z19 test runs as this RFC sets it (`status_by`). The switch
  itself is unchanged.
- ADR 0910: kept; Z19 uses its edit twice, at tick 0 for the base and at tick 1 for the shock.
- ADRs 0359 to 0363, 0870: kept; D1 uses the personal income instrument and payer as they stand.
- ADRs 0705 to 0709: kept; D2 uses the tick-0 switch at the literature start.
- ADR 0873: kept; when #1657 lands, its budget check covers Z19's flows.

## Code

No engine code, rule or switch. The test change, in
`crates/ceteris-calibrate/tests/zoo_statics.rs`: `zero_fiscal` becomes the D1 government (or a new
helper beside it), the base run takes the tick-0 purchase and `section.consumption`, the toy sets
`unemployment` 0.20, the output steadiness check joins the labour-cap check, the `#[ignore]` goes,
and the module and test comments say what this RFC says. It lands in PR #1713 if that PR is still
open, which then closes #1711 and can claim Right for ADR 0911; otherwise in a follow-up issue,
"econ: run Z19 under RFC 0560's setup (ADRs 0925 to 0927)", depending on #1691, which closes #1711.

## Spec changes

- `specs/econ/SPEC.md`, Equilibrium nesting: Z19's setup, shock and read conditions as D1 to D3,
  and the statement that the test is ignored until the setup lands, replacing "with the code"
  (ADRs 0925 to 0927).
- `rfcs/0553-toy-edit-targets.md`, D4 Test: a note that the setup failed and that Z19 runs as
  this RFC sets it.
- `spec/rows.toml`: the three rows; ADR 0911 `status_by` RFC 0560 D1, D2, D3.

## Tests

- `z19_gross_output_moves_by_the_leontief_inverse_of_final_demand` under D1 to D3, graded as
  above, with the steadiness and labour-cap conditions on the base and both shocked runs.

## References

- Godley, W. and Lavoie, M. (2007). *Monetary Economics: An Integrated Approach to Credit, Money,
  Income, Production and Wealth*. Basingstoke: Palgrave Macmillan.
- Kahn, R. F. (1931). "The Relation of Home Investment to Unemployment." *Economic Journal*
  41(162), 173-198.
- Haavelmo, T. (1945). "Multiplier Effects of a Balanced Budget." *Econometrica* 13(4), 311-318.
- Miller, R. E. and Blair, P. D. (2009). *Input-Output Analysis: Foundations and Extensions*,
  2nd ed. Cambridge: Cambridge University Press.
- Metzler, L. A. (1941). "The Nature and Stability of Inventory Cycles." *Review of Economics and
  Statistics* 23(3), 113-129.
- Fagereng, A., Holm, M. B. and Natvik, G. J. (2021). "MPC Heterogeneity and Household Balance
  Sheets." *American Economic Journal: Macroeconomics* 13(4), 1-54.
