# The 7.4 investment rule: a country total on the user cost, an anchored logit over cells

Status: study, for decision. Date: 2026-12-13. Issue #214 (P5a quarterly investment step, 7.4,
ADRs 0202, 0204). Feeds RFC 0477. No code was built or run for
this study; every figure about the model's response is labelled an estimate.

## Question

Section 7.4 has owners allocate new capital "by a logit over expected return net of risk,
compared to the cost of capital (a Tobin-q style rule)". Today each pipeline places a fixed order
every tick (ADRs 0366, 0615 to 0618): `Capital::order[j]`, set once at switch-on. ADR 0231 fixed
the cost of capital (weighted cost, Hall-Jorgenson user cost) but not the rule that reads it.
Gate P5a item 2 (RFC 0451) needs a policy-rate shock to move output by 0.1 to 3%; the CI-pack
check gives 0.024% because the rate reaches the economy only through the exchange rate (#1188).

The rule has two hard requirements. At the 2000 data state it returns the stand-in orders bit
for bit, so switching it on moves nothing. It reads the policy rate through ADR 0231's user cost,
so a rate rise lowers investment.

## What the run has

1. `Capital` holds one pipeline per (enterprise, asset class), `order[j]` per tick in capital
   units (a unit costs a unit of money at switch-on buyer prices), `mix[j]` locked at switch-on,
   and `base[j]` = K0. `capital_of(e)` sums the classes. K0 = I / delta by
   `Capital::steady_state`.
2. `systems::investment` (system 234) takes no tick and discards the vector `Capital::invest`
   returns, the capital-equivalent work paid per pipeline this tick.
3. `distribute` records `w.profit[e]` = the enterprise's cash before the payout, then pays all
   positive cash out. Enterprises pay for pipeline goods from that cash (ADR 0615), so profit is
   net of investment purchases and of any carried loss. Nothing is retained.
4. `Policy::rates[c]` is the annual policy rate per country as of the last step of system 230;
   `Policy::base_output` is real value added at the first step. `RateShock` (ADR 0619) adds a
   decaying term with a 3-month half-life.
5. `Capital::encode` writes the tag and the class count. Any new state (expectations,
   accumulators, references) changes the snapshot format, which the RFC must cover.

## Literature

Every number below was read from a fetched page or PDF (see Sources).

- **Wurgler (2000, JFE 58, 187-214).** Per country c, over industries i and years t:
  `ln(I_ict / I_ic,t-1) = alpha_c + eta_c ln(V_ict / V_ic,t-1) + e_ict`, I gross fixed capital
  formation, V value added (equation 1, Section 2.2). Sample: 65 non-socialist countries, 28
  three-digit ISIC manufacturing industries, 1963 to 1995. Section 3.1: "The average country
  elasticity is 0.429 and the cross-country standard deviation is 0.288." Table 2 as read from
  the fetched copy: Germany 0.988 (highest), United States 0.723, India 0.100, Bolivia -0.202
  (lowest). Brazil and China are not in the sample. The per-country column must be transcribed
  from Table 2 by hand in the RFC's data step; only the four values above were read here.
- **Chirinko, Fazzari and Meyer (1999, J. Public Economics 74, 53-80; Levy WP 175).** Compustat
  panel, 1981 to 1991, about 26,071 firm-years; dependent variable I_t / K_t-1; distributed lags
  of the percentage changes in the user cost and in sales; the user-cost elasticity is the sum of
  the user-cost lag coefficients. Abstract: "we obtain a precisely estimated but small value for
  the UCE of about -0.25". Introduction: "the UCE is in the neighborhood of -0.25 with a standard
  error of 0.03 to 0.06"; pooled OLS before bias corrections gives -0.660 (standard error 0.041).
  The sales coefficients were not read and are not used.
- **Gilchrist and Zakrajsek (2007, NBER WP 13174).** Abstract only: "a 1 percentage point
  increase in the user cost of capital implies a reduction in the investment rate of 50 to 75
  basis points" and "in the long run, a 1 percent reduction in the stock of capital". The body
  was not fetched, so no table figure is used; the abstract supports a long-run elasticity near
  one as the upper sensitivity case.
- **Zwick and Mahon (2017, AER 107(1); NBER WP 21876).** Abstract: bonus depreciation "raised
  investment in eligible capital relative to ineligible capital by 10.4% between 2001 and 2004"
  and "16.9% between 2008 and 2010". Section 3.3: "a tax term elasticity of -1.6". This is the
  response of eligible relative to ineligible equipment to a tax change, strongest in small
  firms; it is not an aggregate response to the interest rate and is not used as a target.
- Hall and Jorgenson's user cost is ADR 0231's. The flexible-accelerator form below (desired
  capital proportional to output and to the user cost to the power -sigma) is the specification
  Chirinko, Fazzari and Meyer estimate. Hayashi (1982) is cited for option (c) from general
  knowledge; nothing numeric is taken from it.

## Findings

1. **A single logit with an outside option over-constrains one parameter.** In candidate (a)
   the same dispersion sets how sharply capital moves between cells and how much of it leaves
   for the outside option when the rate rises. Wurgler's 0.429 and Chirinko's -0.25 are different
   moments; one P11 cannot be fitted to both. It also needs a pool of investable funds per
   country, which P5a does not have (no owner portfolios, nothing retained).
2. **Per-cell q (candidate c) needs what ADR 0231 declined.** Marginal q is not observed without
   equity prices (ADR 0231 rejected option 2), and it adds an adjustment-cost parameter per
   cell. The pipeline's stages and permit lag (ADR 0618) already give the delays that adjustment
   costs stand for.
3. **The nested form separates the two moments.** A country total per asset class moves with the
   user cost at a literature elasticity; shares within the country move with relative returns at
   P11. The share step is invariant to a common shift in the user cost, so the rate is not
   counted twice.
4. **The total needs an output term.** A total that reads only the user cost keeps real orders
   fixed while the economy grows, so investment over output falls every year and plan item D3
   (investment-to-GDP path against PWT) cannot hold. A q-ratio total with sigma = 0.25 on the
   return closes a capital gap at about delta times sigma a year, too slowly to keep up with 3%
   growth. Desired capital proportional to expected output, the form Chirinko et al. estimate,
   keeps investment over output constant at a constant user cost.
5. **Bit-identity at the data state is by construction, with care in the arithmetic.** Write
   every factor as a ratio to its own stored reference, computed by the same code path. Then at
   the reference state: `x / x == 1.0`, `libm::pow(1.0, y) == 1.0`, `libm::exp(0.0) == 1.0`, the
   weighted sum of base orders equals the plain sum term by term in the same order, and
   `O0 * 1.0 * 1.0 == O0`. Any form that recomputes a share and multiplies by a total
   (`I_c * s_j`) fails this by rounding.
6. **Profit must have investment added back.** `w.profit[e]` is net of the cell's own pipeline
   purchases. A return on it falls when the cell invests, which is a spurious negative feedback,
   and at the steady state it measures surplus less replacement. The add-back available without
   new accounting is the work `Capital::invest` already returns, valued at current buyer prices
   through the pipeline's mix. It differs from purchases by the change in the stock of investment
   goods, which smoothing absorbs.
7. **The return's reference cannot come from the first ticks.** The capital-stock-flow study
   found enterprise cash below zero in ticks 1 to 5 while investment goods' stocks build. A
   reference taken from base gross operating surplus instead imports any standing gap between
   ledger cash flow and base surplus (taxes, wedges, timing of dispatch payments) as a signal at
   the data state. A reference locked from the run after a fixed warm-up avoids both.
8. **Sampling the rate once a quarter aliases the gate shock.** The shock's half-life is 3
   months, equal to the refresh period. The decision should read the mean of the quarter's three
   monthly rates.
9. **Investment alone may sit at the lower edge of the gate's depth.** Estimate, not a
   measurement, with assumed values: equipment user-cost rate 0.21 (r 0.08, delta 0.15, expected
   inflation 0.02), structures 0.08, pass-through of the policy rate to r of 0.9. A 100 bp shock
   raises the equipment rate by about 4% and the structures rate by about 11% at the peak; at
   sigma = 0.25 orders fall about 1% and 3%, decaying with the shock and spread by time to build.
   If investment is a fifth of output the first-round fall in demand is of the order of 0.1 to
   0.4% of output at the peak quarter before multipliers. Sigma is fixed from the literature
   before the gate run and is not tuned to the depth criterion (development laws); the
   consumption rule and the credit stock are the other two channels #1188 names.

## Design

Indices: e enterprise, a asset class, j = (e, a) pipeline, c country, q quarter. O0_j is the
stand-in order per tick; all sums run in pipeline index order within the country, serially.

```
r_e     = w_D (i_c + s_c)(1 - tau_c) + w_E (i_c + premium_c)      ADR 0231, P5a form
k_e,a   = r_e + 12 delta_a - pi_e_c                               user-cost rate, annual
m_c,a   = (V_e_c / V0_c) * pow(kbar_c,a / kbar0_c,a, -sigma)      country total, per class
rho_e   = 12 (profit_e + P_e . work_e) / (P_e . K_e)              gross return, quarter mean
x_j     = rho_e_exp - k_e,a
z_j     = exp(beta_c * (x_j - x0_j))
A_c,a   = sum_j O0_j z_j / sum_j O0_j
order_j = O0_j * m_c,a * z_j / A_c,a
```

- i_c is the mean of the quarter's three `Policy::rates[c]`. The risk-free rate is the policy
  rate until P5b has a yield curve (shortcut).
- A class whose stand-in total sum_j O0_j is zero in a country keeps its zero orders; its A,
  kbar and m are not computed.
- kbar is the O0-weighted mean of k over the country's pipelines of class a. kbar0, V0 and x0
  are stored references. V_e and pi_e are adaptive expectations (12.2, one heuristic per
  expectation, ADR 0488) on the country's real value added and on the currency area's expected
  inflation (ADR 0019), which already exists.
- rho_e_exp is adaptive on rho_e: `rho_exp += g (rho - rho_exp)` once a quarter.
- The shares are a logit with alternative-specific constants ln O0_j, so they equal base shares
  when x = x0. Orders are positive by construction. The country total of orders is
  `m * sum O0` up to rounding.
- The rule uses no HashMap, calls `libm::exp` and `libm::pow` on f64 only, and has no
  parallel reduction.

## Options and recommendations

**D1. Order rule.** (a) logit with an outside option at the cost of capital; (b) nested: country
total by a user-cost elasticity, allocation by an anchored logit; (c) per-cell Tobin's q with
adjustment costs. **Recommend (b)**, by findings 1 to 3 and 5.

**D2. Country total.** (i) user cost only, `pow(kbar/kbar0, -sigma)`; (ii) flexible accelerator,
expected output times the user-cost term; (iii) q-ratio, `pow((rho/k)/(rho0/k0), sigma)`.
**Recommend (ii)**, by finding 4. The unit elasticity on output is constant returns, not a
fitted parameter. Known limit: K0 = I/delta is a zero-growth steady state, so in a growing
economy capital over output settles below its 2000 value; D3 reports it.

**D3. Aggregate elasticity sigma.** (i) 0.25, Chirinko, Fazzari and Meyer; (ii) 1.0, the long
run of Gilchrist and Zakrajsek's abstract; (iii) free. **Recommend (i)** as a literature
parameter with range 0.18 to 1.0, registered beside P11 with 0 free. Run (ii) as the named
sensitivity case. The value is fixed before the gate run.

**D4. Return per cell.** (i) `w.profit[e]` over K; (ii) profit plus investment added back, over
capital at current bundle prices; (iii) base surplus scaled by output. **Recommend (ii)**, by
finding 6: add back `Capital::invest`'s returned work valued at the buyer prices of the
enterprise's province through `mix`, divide by `capital_of(e)` valued the same way, annualise.
Gross of depreciation, because the user cost includes delta. A cell with K = 0 takes z = 1.

**D5. Expectation.** (i) last quarter's return; (ii) adaptive with one gain; (iii) heuristic
switching. **Recommend (ii)**; (iii) is out of 1.0 by ADR 0488. No literature value for the gain
was verified here. Recommend reusing the area's fitted inflation-expectation gain (ADRs 0485,
0486) converted to a quarterly step, so no parameter is added; the RFC states this is a
borrowed gain.

**D6. Reference of the return.** (i) base gross operating surplus over K0 from the inputs;
(ii) locked from the run after a fixed warm-up. **Recommend (ii)**, by finding 7: z = 1 for the
first four quarters; at the refresh of tick 12 x0_j is set to the current x_j, so z stays 1
there and moves afterwards. The country total m is live from switch-on: V0 and kbar0 are the
first refresh's own means, so m is 1 there and moves from the second refresh. Four quarters is a fixed constant chosen before any run.

**D7. Cadence.** (i) recompute every tick; (ii) refresh when `tick % 3 == 0` (tick 0 is January
2000, so these are calendar quarters), hold the monthly order for three ticks; (iii) place a
quarter's order in one tick. **Recommend (ii).** `order[j]` stays a per-tick amount, so no
division by three and the stand-in identity holds. Monthly: the pipeline steps, and three
accumulators add up (profit, work paid, policy rate). Quarterly, at the refresh, before orders
are admitted: quarter means, expectation updates, m, z, new `order`. System 234 needs the tick
or `Capital` carries a month counter; the second keeps the system's signature and is the
smaller change. (iii) breaks the data-state identity and makes goods demand lumpy. Ticks 0 to 2
place O0; the first refresh, at tick 3, sets expectations, V0 and kbar0 to the means of ticks 0
to 2, so m = z = 1 and the order keeps O0's bits; the refresh at tick t uses ticks t - 3 to t - 1.

**D8. Calibrating P11.** (i) one global beta fitted to 0.429; (ii) a free beta per country;
(iii) `beta_c = P11 * eta_c / 0.429`, eta_c Wurgler's Table 2 estimate where the country is in
his sample and 0.429 elsewhere, negative estimates set to zero. **Recommend (iii).** P11 stays
one free parameter as the register says, and Wurgler's cross-country pattern enters as data.
Fit: run 2000 to 2010, regress the annual log change of each sector's orders on the log change
of its value added with a country intercept, as his equation 1; choose P11 by bisection so the
mean simulated elasticity over his sample countries is 0.429. Report the simulated per-country
values against Table 2 as validation, not as fitted targets. Caveats to record: his sample is
manufacturing 1963 to 1995, the model's sectors are coarser and cover the whole economy, and
with beta = 0 the simulated elasticity is not zero, because m moves all sectors with output and
his regression has no year effects. The register's P11 target changes from "Capital allocation
dispersion" to the Wurgler elasticity.

**D9. P5a shortcuts.** (i) wait for P5b; (ii) ship in P5a with marked shortcuts. **Recommend
(ii)**, each shortcut with an issue:

1. Funding stays enterprise cash, with no retained earnings, no loans, no collateral cap and no
   equity issue. ADR 0231's funding order and its collateral test wait for P5b.
2. s_credit a fixed spread and r_E the risk-free rate plus a fixed premium (ADR 0231). The
   risk-free rate is the policy rate.
3. w_D and w_E at country level if the pack has no cell leverage yet; tau from the fiscal block
   when it is on, else 0.
4. Expected capital-goods inflation is the area's expected inflation, not the class bundle's.
5. Allocation is within a country. Owners are not distinguished and the foreign share stays the
   fixed `ent_foreign`; no cross-border reallocation.
6. No entry or exit (ADR 0202 is separate).
7. The add-back uses work put in place, not purchases.

## Tests the RFC should name

1. `investment_rule_off_equals_status_quo`: with the rule's switch off, state and journal hashes
   equal today's with capital on.
2. `data_state_orders_equal_stand_in_bitwise`: at the reference state every `order[j]` has the
   same bits as O0_j, on the toy world and the CI pack, at tick 0 and through the warm-up with
   the rate and expected output held.
3. `policy_rate_rise_lowers_orders`: a P209 shock lowers every class total in the shocked
   country at the next refresh, structures by a larger share than equipment, and leaves a
   country whose bank does not take that rate unchanged.
4. `higher_return_cell_gains_share`: with a positive P11 and a country with positive eta_c,
   after the warm-up raising one cell's return raises its share and lowers every other share in
   its country and class, the country total unchanged; at the default P11 of 0 shares stay put.
5. `shares_invariant_to_common_cost_shift`: adding a constant to every k in a country leaves z/A
   unchanged within a tolerance recorded in the RFC.
6. `user_cost_elasticity_is_sigma`: the log change of a class total over the log change of kbar
   equals -sigma.
7. `simulated_wurgler_elasticity_within_band`: the mean simulated elasticity over Wurgler's
   sample countries lies in a band fixed in the RFC before the run. Proposed: 0.33 to 0.53,
   about 0.1 either side of 0.429; the lead fixes it.
8. Orders are finite and positive on the full pack for 120 ticks; hashes are identical across
   runs and thread counts; a snapshot taken mid-quarter resumes bit-identically.

## Recommendation

1. Adopt the nested rule: per country and asset class a total equal to the stand-in total times
   expected output growth times the user-cost ratio to the power -sigma; within it an anchored
   logit on expected gross return less the user-cost rate (D1 b, D2 ii).
2. Sigma = 0.25 from Chirinko, Fazzari and Meyer, fixed in advance, with 1.0 as the sensitivity
   run (D3 i).
3. Return = profit plus investment added back over capital at current prices, adaptive, with the
   reference locked after four quarters (D4 ii, D5 ii, D6 ii).
4. Refresh at calendar quarters from quarter means; the order stays a monthly amount (D7 ii).
5. P11 is one free scale on Wurgler's per-country elasticities, fitted to a mean simulated
   elasticity of 0.429 (D8 iii).
6. Ship in P5a with the seven shortcuts marked (D9 ii).

Open for measurement when the rule is built: the gate depth with investment alone (finding 9),
the drift of shares after the warm-up on the full pack, and the capital-output path against PWT.
Not done here: this study is not yet listed in `docs/research/README.md`.

## Sources

- Wurgler (2000): https://core.ac.uk/download/43023884.pdf
- Chirinko, Fazzari and Meyer (1999), Levy Economics Institute WP 175:
  https://www.levyinstitute.org/pubs/wp175.pdf
- Gilchrist and Zakrajsek (2007), abstract page: https://www.nber.org/papers/w13174
- Zwick and Mahon (2017), NBER WP 21876: https://www.nber.org/papers/w21876.pdf
