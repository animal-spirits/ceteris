# RFC 0477. The 7.4 investment rule: a country total on the user cost, an anchored logit over cells

Status: accepted
Date: 2026-12-13
Design sections: 7.4, 17 (P11 and a new aggregate elasticity); ADRs 0204, 0231, 0366, 0485, 0488, 0615 to 0619
Release: 1.0, P5a (#214)
Research: [The 7.4 investment rule](../docs/research/investment-logit-2026-12-13.md)

## Summary

Today each pipeline places the same order every tick, set once at switch-on (ADRs 0366, 0616).
Section 7.4 asks for a quarterly logit over (province, sector) options on expected return
against the cost of capital. ADR 0231 fixed that cost (weighted cost, Hall-Jorgenson user cost)
but not the rule that reads it. With no such rule the policy rate reaches the economy only
through the exchange rate. On the CI pack, P5a gate item 2's output depth is 0.024% against a
0.1% floor (#1188).

This RFC sets the rule in two levels. A country total per asset class follows expected output
and the user cost at a literature elasticity. An anchored logit then splits it over the
country's cells by expected gross return less the user-cost rate. At the reference state every
factor is a ratio to its own stored value, so the orders equal the stand-in's bit for bit and
switching the rule on moves nothing. The switch is off by default (ADR 0354).

## Decisions

### D1. What form does the order rule take?

Options:

- A. A single logit over the country's cells and an outside option priced at the cost of
  capital.
- B. Nested. A country total per asset class moves with the user cost, and an anchored logit
  splits it over cells by relative return.
- C. A Tobin's q per cell with an adjustment cost (Hayashi 1982).

Recommendation: B. In A one dispersion parameter sets both how sharply capital moves between
cells and how much leaves when the rate rises. Those are two moments with two literature values
(Wurgler 2000; Chirinko, Fazzari and Meyer 1999), and A also needs an investable pool that P5a
does not have. C needs marginal q, which equity prices would give and ADR 0231 declined, plus an
adjustment cost per cell. The pipeline's stages and permit lag (ADR 0618) already supply those
delays. In B the within-country step is invariant to a common shift in the user cost, so the
rate is counted once.

`order_j = O0_j * m_(c,a) * z_j / A_(c,a)`, where `A_(c,a) = sum_j O0_j z_j / sum_j O0_j` over
the country's pipelines of class a, in index order. O0_j is the stand-in order. A class whose
stand-in total `sum_j O0_j` is zero in a country keeps its zero orders, and its A, kbar and m are
not computed.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0688

### D2. What sets the country total?

Options:

- A. The user cost only: `m = (kbar / kbar0)^(-sigma)`.
- B. Flexible accelerator: `m = (V_e / V0) (kbar / kbar0)^(-sigma)`. V_e is expected real value
  added of the country, and kbar is the O0-weighted mean user-cost rate of the class,
  `k = max(r - pi_e, 0) + delta_a`, with r the cost of capital (D10), pi_e the area's expected
  inflation taken to a year (12 times its monthly log points) and delta_a the class's P10 annual
  rate, `1 - (1 - delta)^12`. The floor keeps k positive: with D10's spreads it binds only
  where expected inflation exceeds the policy rate by more than two points.
- C. A q ratio: `m = ((rho / k) / (rho0 / k0))^sigma`.

Recommendation: B, the form Chirinko, Fazzari and Meyer estimate. Desired capital is
proportional to output, so investment over output is constant at a constant user cost. A keeps
real orders flat while the economy grows. C closes a capital gap at about delta times sigma a
year, too slowly for 3% growth. The unit elasticity on output is constant returns, not a fitted
parameter. Known limit: K0 = I / delta is a zero-growth steady state, so in a growing economy
capital over output settles below its 2000 value. The rule's first measurement reports it.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0689

### D3. What is the user-cost elasticity sigma?

Options:

- A. 0.25: Chirinko, Fazzari and Meyer (1999), "about -0.25", standard error 0.03 to 0.06, on
  a Compustat panel from 1981 to 1991.
- B. 1.0: the long-run response in Gilchrist and Zakrajsek (2007), "a 1 percent reduction in
  the stock of capital" per 1 percent of user cost.
- C. Free, fitted to the gate's depth.

Recommendation: A, as a literature parameter (new register row, range 0.18 to 1.0, 0 free),
fixed before any gate run. B is the named sensitivity run. C would tune a parameter to a pass
criterion, which the development laws forbid. The study estimates that investment alone may
only reach the lower edge of the 0.1% depth at 0.25. The consumption rule and a credit stock
are the other two channels #1188 names, and the elasticity is not raised to cover them.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0690

### D4. What return does a cell earn?

Options:

- A. `w.profit[e]` over capital.
- B. Profit with investment added back, over capital at current prices:
  `rho_e = 12 (profit_e + P_e . work_e) / (P_e . K_e)`. work_e is what `Capital::invest` returns
  this tick (discarded today), and P_e holds the buyer prices of the enterprise's province,
  weighted through the pipeline's mix.
- C. Base gross operating surplus scaled by output.

Recommendation: B. `w.profit[e]` is net of the cell's own pipeline purchases (ADR 0615), so with
A a cell's return falls when it invests, which is a spurious negative feedback. B uses work put
in place rather than purchases, and the two differ by the change in the stock of investment
goods, which smoothing absorbs. The return is gross of depreciation because the user cost
includes delta. A cell with no capital takes z = 1. C reads no run outcome.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0691

### D5. How are returns and output expected?

Options:

- A. Last quarter's value.
- B. Adaptive, at the currency area's inflation-expectation gain P45 (ADRs 0485, 0486) taken to
  a quarterly step, `1 - (1 - g)^3`.
- C. Heuristic switching (12.2, P19).

Recommendation: B. One heuristic per expectation is the 1.0 rule (ADR 0488), and borrowing the
area's gain adds no parameter. C is out of 1.0 by ADR 0488. A makes the logit respond to one
quarter's noise. The borrowed gain is recorded as a borrowed value. The expected capital-goods
inflation in the user cost is the area's expected inflation.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0692

### D6. What is the reference of the logit?

Options:

- A. Base gross operating surplus over K0, from the inputs.
- B. Locked from the run after a fixed warm-up of four quarters: z = 1 until then, and at the
  refresh of tick 12 x0_j takes the current x_j.

Recommendation: B. Enterprise cash runs below zero for the first ticks while stocks of
investment goods build (capital-stock-flow study, 2026-12-11), and A would read any standing gap
between ledger cash flow and base surplus (taxes, wedges, payment timing) as a signal at the
data state. The country total m is live from switch-on: V0 and kbar0 are the first refresh's
own means, so m is 1 there and moves from the second refresh.
The four quarters are fixed here, before any run.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0693

### D7. When is the order refreshed?

Options:

- A. Every tick.
- B. At calendar quarters, when `tick % 3 == 0` (tick 0 is January 2000), from the quarter's
  monthly means of profit, work, capital and the policy rate. The order stays a per-tick amount
  for the next three ticks.
- C. A quarter's order placed in one tick.

Recommendation: B, the quarterly cadence of 7.4. Reading the quarter's mean rate, not one
month's, keeps the gate shock (half-life 3 months, P210) from aliasing against the refresh.
Keeping the order per tick keeps the stand-in identity and goods demand smooth. C breaks both.
The month counter lives in `Capital`, so system 234 keeps its signature. The months count
from switch-on, which is tick 0 for the tick-0 edit. Ticks 0 to 2 place O0. The first refresh,
at tick 3, takes the means of ticks 0 to 2, sets the expected return and output to them and V0
and kbar0 to their values, so m and z are 1 and every order keeps the bits of O0. The refresh at
tick t uses the means of ticks t - 3 to t - 1, and the fourth, at tick 12, locks x0. The tick-0
edit `section.investment_rule`
switches the rule on and is refused unless `section.capital` is on; its state (counter, quarter
sums, expectations, references) is a tagged part of the capital section of the snapshot, absent
when the rule is off, so a snapshot without it is unchanged.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0694

### D8. How is P11 calibrated?

Options:

- A. One global dispersion fitted to Wurgler's mean elasticity.
- B. A free dispersion per country.
- C. `beta_c = P11 eta_c / 0.429`, with eta_c Wurgler's Table 2 estimate where the country is in
  his sample, 0.429 elsewhere, and a negative estimate set to 0. P11 is fitted once so that the
  mean simulated elasticity over his sample countries is 0.429.

Recommendation: C. P11 stays one free parameter, as the register has it, and Wurgler's
cross-country pattern enters as data. The fit runs 2000 to 2010 and regresses the annual log
change of each sector's orders on the log change of its value added, with a country intercept,
as his equation 1. P11 is found by bisection. Simulated per-country elasticities are reported
against Table 2 as validation, not as targets. Wurgler (2000, Section 3.1): "The average country
elasticity is 0.429 and the cross-country standard deviation is 0.288", over 65 countries and
28 manufacturing industries, 1963 to 1995. Caveats are recorded with the fit: his sample is
manufacturing, the model's sectors cover the whole economy, and with beta = 0 the simulated
elasticity is not zero, because m moves every sector with output. P11's target in the register
becomes the Wurgler elasticity. The pass band for the test `simulated_wurgler_elasticity_within_band`
is fixed here, before any run: 0.329 to 0.529, the mean plus or minus 0.1, which is about 2.8
standard errors of his cross-country mean.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0695

### D9. Does the rule ship in P5a before banks?

Options:

- A. Wait for P5b's banks and funding.
- B. Ship in P5a, off by default, with marked shortcuts.

Recommendation: B. Gate item 2 needs a rate channel to investment in P5a. Each shortcut is marked
in the code and tracked by an issue:

1. Funding stays enterprise cash (ADR 0615): no retained earnings, loans, collateral cap or
   equity issue. ADR 0231's funding order waits for P5b.
2. The credit spread is fixed over the policy rate, r_E is the risk-free rate plus a fixed
   premium (ADR 0231's P5a form), and the risk-free rate is the policy rate (D10).
3. Debt and equity weights are at country level until the pack has cell leverage. The tax rate
   comes from the fiscal section when it is on, else it is 0.
4. Expected capital-goods inflation is the area's expected inflation, not the class bundle's.
5. Allocation is within a country, and the foreign share stays the fixed `ent_foreign`.
6. No entry or exit (ADR 0202 is wired separately, #535).
7. The add-back uses work put in place, not purchases.
8. Wurgler's Table 2 is not yet in the pack, so eta_c is 0.429 for every country and beta_c is
   P11 until it is (#1329, with the per-country cost of capital of D10).
9. P11 is 0 until its fit runs (D8), so until then the within-country step is inert and the
   rule moves only the country totals (#1328).

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0696

### D10. What cost of capital does P5a use before the pack has 2000 spreads and leverage?

Options:

- A. Per-country 2000 data in the pack (lending spreads, financial-accounts leverage, equity
  premia), the rule refusing to switch on without the table.
- B. One set of values from United States 2000 data for every country until the pack holds them,
  a marked shortcut with its issue.
- C. The policy rate alone.

Recommendation: B now, A as its issue. ADR 0231's P5a form is `r = w_D (i + s) (1 - tau) + w_E
(i + e)`. The values, P212:

- s = 2.12 points: Moody's seasoned Baa yield less the effective federal funds rate, both the
  mean of 2000's twelve monthly figures on FRED (8.36% and 6.24%).
- e = 2.05%: Damodaran's implied equity premium (free cash flow to equity) in his 1999 row,
  computed at the end of 1999.
- w_D = w_E = 0.5. No 2000 debt-to-capital figure was verified for this RFC. Because s and e
  differ by 0.07 points, r lies between i + 2.05 and i + 2.12 points for any weight, so the
  weight barely moves the rule. tau is the corporate rate of the fiscal section when it is on,
  else 0.

A waits on the owner-side pack (#949). C drops ADR 0231's spreads and makes a 100 bp shock a
larger share of k than the data imply.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0697

## Tests

1. `investment_rule_off_equals_status_quo`: with the rule off and capital on, state and journal
   hashes equal today's.
2. `data_state_orders_equal_stand_in_bitwise`: at the reference state every order has the bits
   of O0_j, through the warm-up with the rate and expected output held.
3. `policy_rate_rise_lowers_orders`: a rate rise lowers every class total in its country at the
   next refresh, structures by a larger share than equipment, and leaves another bank's country
   unchanged.
4. `higher_return_cell_gains_share`: with a positive P11 and a country with positive eta_c,
   after the warm-up a higher return raises that cell's share and lowers the others in its
   country and class, with the total unchanged; at the default P11 of 0 the shares do not move.
5. `shares_invariant_to_common_cost_shift`: adding a constant to every user-cost rate in a
   country leaves z / A unchanged to 1e-12.
6. `user_cost_elasticity_is_sigma`: the log change of a class total over the log change of kbar
   is -sigma to 1e-12.
7. `simulated_wurgler_elasticity_within_band`: 0.329 to 0.529 (D8), with the fit.
8. Orders finite and positive on the CI pack for 120 ticks; hashes identical across runs and
   thread counts; a snapshot taken mid-quarter resumes bit-identically.
9. `zero_order_class_stays_zero`: a country class with no stand-in orders keeps orders of exactly
   0.0 through every refresh, and every other order stays finite.

## References

- Chirinko, R. S., S. M. Fazzari and A. P. Meyer (1999). How responsive is business capital
  formation to its user cost? An exploration with micro data. Journal of Public Economics 74,
  53-80 (Levy Economics Institute WP 175).
- Damodaran, A. Implied equity risk premiums, United States, annual table (pages.stern.nyu.edu,
  read 2026-12-13).
- Federal Reserve Bank of St. Louis, FRED series BAA and FEDFUNDS, monthly, 2000 (read
  2026-12-13).
- Gilchrist, S. and E. Zakrajsek (2007). Investment and the cost of capital: new evidence from
  the corporate bond market. NBER WP 13174.
- Hayashi, F. (1982). Tobin's marginal q and average q: a neoclassical interpretation.
  Econometrica 50(1), 213-224.
- Wurgler, J. (2000). Financial markets and the allocation of capital. Journal of Financial
  Economics 58, 187-214.

## Spec changes

- 7.4: the order rule, its return, cadence, reference and shortcuts replace the fixed-order
  stand-in paragraph's "Until the logit exists" clause (D1 to D7, D9, D10).
- 14: `section.investment_rule` joins the section switches (D7).
- 17: P11's target becomes Wurgler's elasticity with the per-country scaling (D8). A new row
  holds sigma (D3). A new row holds P5a's cost-of-capital values (D10).
