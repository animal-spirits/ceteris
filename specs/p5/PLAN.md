# P5 Implementation Plan: money, finance and the state

**Goal:** Add the monetary, financial and fiscal layer to the population economy of P4, in the two gates of ADR 0207: P5a money and fiscal, P5b banks, debt and flows (spec/21 section 21.1 item 6; spec/09). This plan is a skeleton at the level of tasks and named tests; each branch's detailed task plan is written when it starts, against the kernel signatures the previous phase leaves.

**Gate P5a (spec/21 item 6):**

1. Stock-flow-consistent matrices close every tick: balance-sheet and transactions-flow matrices of spec/09 section 9.1 sum to zero across rows and columns, and agent claims aggregate exactly to the sector matrices.
2. A policy-rate shock moves output, inflation and the exchange rate with plausible signs and lags. Pre-registered by RFC 0451 (ADRs 0619 to 0621): a P209 = 100 bp addition to the United States' rule in run month 12, half-life P210 = 3 months, with monetary policy, currencies, fx, capital and the investment rule on (RFC 0502, ADR 0769), local goods refilled over months (RFC 0618, ADR 1087), prices that cover full costs (RFC 0626, ADR 1107), households that save and slow trade (RFC 0635, ADRs 1123 and 1124); the exchange-rate criteria read cross rates whichever currency is the numeraire (ADR 0770); over 48 months, output troughs at months 6 to 30 at a depth of 0.1 to 3% and is below baseline over months 6 to 24; the price level is below baseline over months 24 to 48; the effective exchange rate appreciates over months 0 to 2 and peaks by month 36; signs by the 90% CRN interval of the window mean over 32 members, timings and depth on the ensemble mean. Its credit criterion is item 5 (ADR 0774).

**Gate P5b (spec/21 item 6):**

3. Responses to a payment and to a rate rise as in the sequence-space HANK reference (ADR 0025), in two halves. After a one-off payment to all households, at clearing prices and with foresight, the extra income added up over 1, 2, 3 and 5 years is within a tenth of what the model's own households give by their rule alone, and that rule spends 46 to 82% of a lasting rise of income in the year it starts, two standard errors around the survey's 64% (ADRs 1135 and 1136). After a rise of the policy rate, output and household purchases are lower on average over months 6 to 24, prices are lower over months 24 to 48, and purchases are lowest within a year of the reference's lowest month (ADR 1134), with households that buy less while money is dear (RFC 0653, ADR 1164).
4. Sovereign spreads respond to debt and stress.
5. The shock of item 2 moves real private credit below baseline over months 12 to 36, by the 90% CRN interval of the window mean over 32 members; a run with no private loans does not meet it (ADRs 0621, 0774).

Both gates also need spec/21 section 21.2 done (invariants over 100 years, budgets in 19.2, the 20% regression gate), the coupling register check of ADR 0080 for the modules implemented, and the P5 criterion carried over from pre-P3: the x10 border shock runs 1,200 ticks frictionless with no invariant violation, with `section.consumption`, `section.output_target` and `section.markdowns` on, and the mean over all markets of |ln p(1,200) - ln p(1,150)|, weighted by the value supplied, is at most 0.0042, 0.1% a year, on the CI pack and on the full pack; the largest move of one price is reported beside it (ADRs 1131 and 1132, which amend ADRs 0090 and 0341).

**Starts from:** main after the P4 gate. Kernel signatures are those P4 leaves.

**Spec:** new `specs/money/SPEC.md` (balance sheets, regimes, rules, fiscal state, banks, debt, flows, bounds, test plan); `specs/econ/SPEC.md` (investment, price rule), `specs/trade/SPEC.md` (price rule, services); spec/09, 07 (7.4), 15, 17, 19, 21; ADRs 0025, 0040, 0042, 0043, 0080, 0090, 0168, 0172, 0176, 0202, 0204, 0242, and RFC 0286.

**Out of P5:** ADR 0207's 1.x and 2.0 items; monetary union entry and exit (fixed at t0 until 2.0, ADR 0242); endogenous immigration or fiscal politics (P6); hazards of pandemics and technology jumps (P8); non-1.0 asset classes beyond those of 9.10 that ADR 0207 defers.

## Open points for the owner

| # | Question | Default if not answered |
|---|---|---|
| O1 | Closed: RFC 0337 accepted ADRs 0025, 0040, 0042, 0043, 0080, 0090, 0168, 0176, 0202 and 0204 as written (owner, 2026-11-10) | Done |
| O2 | Build order inside P5a: balance sheets first (spec/09 section 9.14 stage 1), or the price rule and storage fix first because they change the real economy's goldens? | Balance sheets first; Branch E (price rule) before any branch that re-blesses, so one re-bless covers it |
| O3 | JST Macrohistory is likely non-commercial and priors-only (9.14); BIS, IMF and ECB commercial terms are unconfirmed. Which holdings series ship in the paid build? | Research pack only until #231 (NC audit) answers |

## Global constraints

P3's and P4's constraints carry over (determinism at 1, 3 and all threads with `fixed_sum`; no `HashMap` reaching state; exact money, with full-width accounts where flows can exceed i64; goldens change only in a commit whose subject says re-bless and why; register codes and decision ids from `cargo run -p ceteris-rows -- next-code P` and `-- next N`, only in the PR that writes them; calendar-blind). Also:

- **Switches.** Every mechanism has a switch whose off position reproduces the status quo bit for bit; the test is named `<mechanism>_off_equals_status_quo`.
- **Closure.** Goods and money invariants close every tick with the new instruments (work in progress, claims, reserves).
- **Bounds.** Every new table states its bound and size at 2150 in its SPEC (ADR 0236).
- **Finance parameter budget.** At most 12 of the 60 free behavioural parameters are finance (9.14); each new free parameter says which of the 12 it spends.

---

## Branch 0: `p5/records` (before code)

- [x] Write `specs/money/SPEC.md` from `specs/TEMPLATE.md`: sector balance sheets and the matrices of 9.1, regimes and rules of 9.2, fiscal state of 9.6, banks and asset markets of 9.3, 9.10 and 9.11, sovereign debt of 9.4, flows of 9.5 and 9.12, bounds, test plan from this plan.
- [~] (`specs/COUPLINGS.md` lists the couplings in the tick through P5a with their tests, #1322 and #1323; row 16 is inert until settlement has class wages, #1325; the register entries check waits) RFC for O1 with the register entries of each ADR (P35, P171, P172, P173, P174, P175, P176 and those of 0025, 0090, 0168, 0202, 0204 as they are today) checked against `spec/rows.toml`. Create `specs/COUPLINGS.md` (ADR 0080) with the module pairs implemented through P4 and their tests.
- [x] Commit `docs(money): p5 spec and accepted p5 adrs`.

## Branch E: `p5/price-rule` (ADR 0090, RFC 0286; #215, #216)

### Task E1: Split price rule with the money anchor (ADR 0338)

- [x] Origin-market rule of ADR 0338 (trade SPEC, Money-anchored rule): `dlnp = clip(a_o (l_o - lbar_g) + kappa_b (lbar_g - lbar) - kappa_m (ln(I/I0) - ln(M/M0)) - stock term)`, `a_o = kappa_r / E_g`; one reduction per good per tick with `fixed_sum`. Before the build: the Mac pack data-state run and the derived kappa_b (RFC 0338, Before the build; the fixture part is done, the Mac pack run is pending, and the rule stays off by default until it passes).
- [ ] Tests: `price_rule_off_equals_status_quo` (goldens, unchanged); `fixture_steady_state_unchanged` and `nominal_shock_returns_within_30_ticks` (done, `p5_price_anchor.rs`); `x10_border_shock_converges_frictionless` is carried by E3 (ADRs 0339, 0341). Re-bless, if the rule is switched on by default, in its own commit.

### Task E2: Storage-on frictionless fix (RFC 0286)

- [ ] Fix the storage-on misses on all 16 V1 starts and the fixture tests, as RFC 0286 records the screen and the tests any fix must pass. Failing test first: the recorded screen. Commit.
- [x] Screen harness: `rfc0286_screen_is_reported` (`p2_gate.rs`, ignored) runs the eight starts of a pack for 6,000 ticks under `CETERIS_PRICE_ANCHOR` (`off`, `e1`, `e3`; `ceteris run --price-anchor`); a storage-on calibration (ADR 0356, `ceteris calibrate --storage`) gives the other eight. The free-moment tests of `benchmark.rs` and `p2_gate.rs` read the same variable. Runbook `docs/free-moment-rerun.md`.
- [x] Bounded origin gap of the anchored rule (ADR 0340, RFC 0339): l_o = 2 (D + b - Q) / (D + b + Q). Test `x10_border_shock_keeps_the_index_off_the_bound` (fails with the Q-floor gap). The RFC 0286 screen with the anchor and this gap runs on the Mac (pending).

### Task E3: Zero-output production trap (ADR 0341; no longer planned as the default, ADR 1133)

- [x] Built behind `PriceAnchor::e3` (ADRs 0343 to 0345, RFC 0342): chained anchor index over cells that trade, pay on sales; the traded-input credit line of one loss cap is withdrawn (ADR 0571, RFC 0430, #999). Tests `e3_x10_ensemble_record` (RFC 0378; the single-run x10 test it replaced was one draw), `e3_steady_state_unchanged`, `e3_nominal_shock_returns_within_30_ticks`, `e3_snapshot_replays` (`p5_price_anchor.rs`). Pack runs (data state, RFC 0286 screen) pending on the Mac.

- [ ] Diagnose on the fixture why output dies province by province at x10 with the index held (spike: Q halves each tick while D > 0; hypothesis the Leontief zero state is absorbing, inputs ordered on constrained output, and the eta 1 labour flip). Spec and RFC before code. Carries `x10_border_shock_converges_frictionless` (ADR 0339).

## Branch A: `p5/balance-sheets` (spec/09 section 9.1, #213)

### Task A1: Sector balance sheets and the matrices

**Interfaces:** sector accounts for households, enterprises, banks, government, central bank and rest of world; balance-sheet matrix and transactions-flow matrix computed every tick; initial sheets from national financial accounts where available and imputed elsewhere.

- [~] (RFC 0453, ADRs 0623 to 0626: `sfc::LedgerView` derives every state's matrices from the ledger and its journal each tick, outside the state; `matrices_sum_to_zero_across_rows_and_columns_every_tick` and `agent_claims_aggregate_to_sector_matrices_exactly` pass on the fixture and `pack_matrices_close_every_tick` on the CI pack; instruments other than currency and reserves, the national-accounts initial sheets and `sfc_off_equals_status_quo` wait on Branch A2 and P5b; #1198 removes the second representation of reserves and government bonds) Failing tests: `matrices_sum_to_zero_across_rows_and_columns_every_tick`; `agent_claims_aggregate_to_sector_matrices_exactly`; `sfc_off_equals_status_quo`. Implement, commit.

### Task A2: Who-to-whom holdings

- [ ] Instrument by holder matrix of 9.8 from IMF CPIS, ECB securities holdings and US TIC (research pack); net international investment positions. Test: `who_to_whom_row_and_column_sums_equal_positions`.

## Branch B: `p5/regimes-and-rules` (spec/09 section 9.2, ADR 0176)

- [~] (in the tick as system 230 behind `section.monetary`, #529; `peg_defends_while_reserves_cover_the_pressure`, `union_members_share_one_rate` and the lower-bound purchase test pass; the regimes of 2000 come from the exchange rates of wb-gem, ADR 0677, in place of IRR; asset purchases are #2068, bands and capital controls #2067) **B1** Regime classification at t0 from Ilzetzki, Reinhart and Rogoff; Taylor-type rule with effective lower bound and asset purchases at the bound; band defence from reserves; hard peg; dollarization; union with one central bank. Tests: `regime_off_equals_status_quo`; `peg_defends_while_reserves_cover_the_pressure`; `union_members_share_one_rate`.
- [~] (kernel in `regime_hazard.rs`, wired into system 230 off by default for peg and free-float only, test `regime_hazards_off_keep_pegs_and_on_break_them`; `transition_hazards_at_zero_keep_regimes_fixed` and a thinning-frequency test pass; constant chances run behind `section.peg_spells`, RFC 0705; the fit of the coefficients moved to P9 Branch B3) **B2** Regime transition hazards on inflation, reserve cover and recent peg breaks (ADR 0242). Test: `transition_hazards_at_zero_keep_regimes_fixed`.
- [~] (kernel in `hlw.rs`, read by system 230 through `Policy::with_hlw`, off until its parameters are in the pack, #1314 and #1677; annual one-sided filter with parameters as inputs; `frozen_filter_leaves_hashes_unchanged` and a synthetic recovery test pass; the published US, euro area and UK parameters and series, `filter_reproduces_published_hlw_estimates_within_bands`, and the holdout test wait on the pack data, ADR 0182) **B3** Endogenous neutral rate (ADR 0176): annual one-sided HLW Kalman filter with published variances, P35 as the initial value. Tests: `frozen_filter_leaves_hashes_unchanged`; `filter_reproduces_published_hlw_estimates_within_bands` (US, euro area, UK); `lower_bound_share_2009_2015_rises_toward_history` (holdout).
- [ ] **B4** The policy-rate gate: a rate shock in a toy economy and on the full pack moves output, inflation and the exchange rate with the expected signs and lags, scored as RFC 0451 pre-registers; credit is scored at the P5b gate once F1 builds loans (ADR 0774). Test: `policy_rate_shock_has_plausible_signs_and_lags`.

## Branch C: `p5/fiscal-state` (spec/09 section 9.6, ADR 0042)

- [~] (in the tick as system 232 behind `section.fiscal`; `informality_shrinks_the_base` and `step_charges_interest_on_the_debt_it_is_given` pass, the debt held only in the government account (RFC 0454); the pack's tables wait, #949) **C1** Revenue instruments `R = tau x Base x kappa x compliance` with fiscal capacity kappa per instrument that investment builds and depreciation erodes; spending categories; deficits financed by borrowing. Tests: `fiscal_off_equals_status_quo`; `informality_shrinks_the_base`; `step_charges_interest_on_the_debt_it_is_given`.
- [~] (in the tick with the fiscal system, ADRs 0977 to 0979, #1775; `without_an_edit_public_capital_changes_nothing` and `infrastructure_raises_output_along_the_stock` pass, and `a_multiplier_is_larger_the_more_slack_there_is` orders the multipliers on the CI pack (RFC 0617, #1829); r minus g per state is #2059) **C2** Public capital `A = A_cal k^P173`, `k` the stock over its path at the opening share (ADR 0977); r minus g reported per state. Tests: `without_an_edit_public_capital_changes_nothing`; `a_multiplier_is_larger_the_more_slack_there_is`.

- [~] (in the tick as system 233, off by default (`with_energy_policy`, #532): households choose at the buyer price, excise and subsidy settle between buyers and the government account on units sold, origin basis; `energy_wedges_off_equals_status_quo_and_on_books_the_government_account` passes; the budget sees the revenue, ADR 1003; the 2000 rates per state wait on the pack data, #949) **C3** Energy policy held at t0 (ADR 0278): fuel excises and subsidies as per-unit wedges on goods B06, C19 and D at their 2000 rates per state, held for the run like trade policy; a subsidy is a fiscal cost at the wedge times quantity. Tests: `energy_wedges_off_equals_status_quo`; `subsidy_cost_equals_wedge_times_quantity`.
- [~] (in the tick inside `distribute`, off by default (`section.state_cells`, RFC 0677, #533): the state share of an enterprise's payout books to the government account; `state_cells_off_equals_status_quo_and_on_posts_profits_to_the_government_account` passes; the pack state shares from OECD SOE data and IMF Fiscal Monitor and the 7.4 logit for state-cell investment wait) **C4** State energy cells (ADR 0278, applying ADR 0201's ownership split to crude oil and gas extraction and power only): a cell splits where the state share is at least 5% of (province, sector) VA in 2000; state cells' profits go to the state's account and their investment follows the 7.4 logit like any owner. Tests: `state_cell_split_off_equals_status_quo`; `state_cell_profits_reach_the_government_account`.

## Branch D: `p5/investment` (ADRs 0202, 0204; #214)

- [~] (in the tick as system 234, off by default (`with_capital`, #534): production reads K as A (K/K0)^(1-s_L) (RFC 0351), GFCF-share order per enterprise, no goods draw; `capital_off_equals_status_quo_and_on_accumulates_through_the_pipeline` passes; the four tests pass on the kernel; stage-0 steady state is `I(1-r)/r`, others `I/r`, `r = k/T`, because the order joins stage 0 before it flows; cash calls and the loss of paused work are #2074) **D1** Capital formation by asset class (machinery, structures, ICT, dwellings, public core and other) priced on province markets from the ICIO investment column, orders with a schedule, coefficients locked at order. Tests: `instant_orders_equal_the_instant_rule_bit_for_bit`; `goods_and_money_close_with_work_in_progress`; `steady_state_2000_pipeline_holds_for_100_years`; `price_shock_after_order_keeps_pre_shock_coefficients`.
- [~] (in the tick as system 244, off by default (`section.entry_exit`, #535, RFC 0590); `free_entry_mass_scales_with_labour_and_not_trade_costs`, `cutoff_rise_removes_exactly_the_share` and `entry_exit_off_equals_fixed_mass_path` pass; entrants are not charged a cost, ADR 1057, and one rate of exit holds for all, ADR 1199; the records of firms are #2112) **D2** Firm entry, exit and the zombie band, quarterly per cell. Tests: `free_entry_mass_scales_with_labour_and_not_trade_costs`; `cutoff_rise_removes_exactly_the_share`; `entry_exit_off_equals_fixed_mass_path`. The zombie share needs the bank capital gap (Branch F); with `z_b = 0` there are no zombies.
- [ ] (#2059) **D3** Investment-to-GDP and capital-output paths 2000-2010 within tolerance of PWT (reported at the P5a gate, asserted at P9).

## Branch F: `p5/banks-and-housing` (spec/09 sections 9.3, 9.10, 9.11; ADR 0040, #217)

- [~] (in the tick inside E4, off by default (`section.banks`, #575, RFC 0589): books, interest, losses and `z_b`, then rescues, runs, the lending premium and a capital minimum; `bank_balance_sheets_close_every_tick` passes; what waits is listed in #575 and #2071 to #2073) **F1** Bank archetypes, the monthly fixed-point loop, the four contagion channels, deposit insurance and the safety net. Tests: `banks_off_equals_status_quo`; `bank_balance_sheets_close_every_tick`; `run_threshold_triggers_contagion_through_interbank_exposures`.
- [x] (house prices and building RFC 0611, mortgages RFC 0612, limits on lending RFC 0613, off by default (`section.housing`, #217); P171 one value until the land map (#2070), momentum in place of P172's investors, no separate LTI or DSTI limit; `a_limit_tames_a_boom`) **F2** Housing supply elasticity per province (land unavailability and regulation, P171), mortgage caps by LTV, LTI and DSTI (macroprudential levers), investor demand under extrapolative expectations (P172). Tests: `non_binding_caps_and_zero_investors_equal_status_quo`; `tighter_ltv_lowers_the_peak_of_prices_and_credit_in_a_toy_boom`.
- [x] (credit and house prices by their downturns, `cycles.rs` in `crisis_report`, RFC 0616; no share prices in the model yet, #2063) **F3** Equity and housing price paths and credit-to-GDP against targets of 9.14, reported.

## Branch G: `p5/sovereign-and-flows` (spec/09 sections 9.4, 9.5, 9.12; ADR 0043)

- [~] (the premium on new debt and the default hazard are in the tick, RFC 0654, #217; the IMF lends after a default, RFC 0659) **G1** Sovereign debt, default hazard, spreads from debt and stress, IMF lending into arrears under conditionality. Test: `spreads_respond_to_debt_and_stress` (gate item 4).
- [~] (one haircut and one mean time away from the market, set from data, RFC 0654; creditor classes and bargaining wait for their claims in the pack) **G2** Creditor classes, restructuring by bargaining on capacity to pay with holdouts reduced by collective action clauses, market exclusion with a reputation period (P175, P176). Tests: `haircut_distribution_and_default_durations_within_tolerance_of_cruces_trebesch`; `larger_haircuts_give_deeper_post_default_losses`.
- [ ] **G3** Capital flows, reserves, the global financial cycle, the dollar and capital controls (9.5, 9.12). Test: `flows_off_equals_status_quo`; `current_account_and_financial_account_close_each_tick`. Risk appetite is built (RFC 0620). The rest: #2067 for the dollar, swap lines and capital controls, #2064 for the world's asset market.

## Branch H: `p5/hank-reference` (ADR 0025, #218)

- [~] (MPC harness and the closed-form test are in `crates/ceteris-econ/tests/p5_mpc.rs`; the reference is in `ceteris-reference` (`hank` module, #218) and passes the published checks of the money SPEC in `crates/ceteris-reference/tests/hank.rs`; the matched-MPC test is `crates/ceteris-calibrate/tests/household_response.rs`, RFC 0640, #736; per-state calibration is not built) Sequence-space HANK reference in Rust in `ceteris-reference`. Failing tests first: `closed_form_case_mpc_matrix_is_scaled_identity` (the spend-all point a1 = 1, lambda = 1 of RFC 0480: intertemporal MPC matrix is `(1 - s_c - g_c)` times the identity, spending out of income is 1); then `the_economy_answers_a_payment_as_its_own_households_do` (gate item 3).

## Branch I: `p5/hazards` (ADR 0242, #219; P5b share)

- [x] (regimes in system 230, runs on banks RFC 0608, sovereign default RFC 0654, limits on mortgages RFC 0660, `section.lending_limits`; each draws one uniform per country and month on its own stream; the model has no lever yet for the other prudential settings of ADR 0242, #2071) Regime and prudential hazards register with the thinning primitive of P3 (`hazard.rs`); epidemic and technology-jump hazards belong to P8. Tests: `zero_rate_hazards_leave_hashes_unchanged`; `branches_share_events_of_untouched_hazards`.

## Branch J: `p5/services-trade` (ADR 0168, #158)

- [ ] Traded services by a country-pair gravity kernel without routes (PPML on BaTiS), tourism as a logit over destinations buying the destination's local services; border closures and advisories as wedges. Tests: `services_off_equals_status_quo`; `ppml_on_simulated_services_flows_recovers_elasticity_and_friction`; `tourism_economies_earn_their_surplus_from_trade_not_transfers` (Aruba, Bermuda, Andorra, Antigua, Palau, Macao household income share rises toward data); `replayed_2020_border_closures_reproduce_travel_receipt_falls`.

## Branch K: gates

- [ ] (on one commit and the full map, #2058; the literature benchmark, #2057) P5a gate: matrices close every tick, policy-rate shock table, x10 criterion, budgets against 19.2, coupling register complete. Recorded in `tests/perf/p5a-gate.md` and the SPEC.
- [ ] P5b gate: HANK comparison, spread response, the policy-rate shock's credit criterion (ADR 0774), crisis frequencies reported against 9.14 targets (`crisis_report.rs`, ADR 1081), budgets, coupling register. Recorded in `tests/perf/p5b-gate.md`. Mac and the full pack.

## Dependencies

E before any branch that re-blesses; A before B, C, D, F, G; B before G; C before D (public capital classes); F before the zombie share of D2; H independent after A; I after D and F; J independent after A. P5a is Branches E, A, B, C, D (D1, D3); P5b is F, G, H, I, D2, J.
