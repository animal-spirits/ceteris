## 12. Agent Decision-Making

Decisions are made in tiers of increasing cost and decreasing frequency: cheap behavioural rules for millions of pop and enterprise choices, utility-scoring planners for states, and optional learned or language-model policies for rare, high-stakes state decisions.

### 12.1 Tiers

| Tier | Agents | Method | Frequency | Status |
| --- | --- | --- | --- | --- |
| 0 | Pops, enterprises, merchants, banks | Behavioural rules with heuristic expectations | Monthly | Core, required |
| 1a | States, interest groups, parties | Utility-scoring planner (Paradox-like weights, but derived from coalition preferences) | On set dates and on triggers drawn monthly (ADR 0946) | Core, required |
| 1b | States | Learned policies (multi-agent RL) trained on a fast surrogate | Quarterly | Phase 10 |
| 2 | State leaders | LLM proposals for crises, treaties, war and peace, validated and logged | Event-driven, rare | Deferred beyond v1 |

### 12.2 Expectations (Tier 0)

Agents forecast prices, wages and demand using a set of simple heuristics (adaptive, trend-following, anchoring to a long-run mean) and switch between them by recent forecasting performance, the heuristic-switching model of Brock and Hommes (1997), whose parameters have laboratory estimates (Anufriev and Hommes 2012). The intensity of choice controls how quickly agents herd onto the best-performing rule, a known source of endogenous cycles.

The inflation that the price and wage rules expect (ADR 0019) is the currency area's: an adaptive expectation on a price index over the buyer prices of all goods in the area's countries, weighted by base consumption, what was bought and not what was spent (ADR 1278), renewed at the pace of once a year while sectors grow apart (ADR 1300), local goods included at their country's price level p_c (ADR 0284); with the currencies layer off there is one area, the world (ADR 0484). Its gain follows the area's coarse de facto regime class: floating areas take 1.3% of each month's surprise, which others have fitted to surveys of expected inflation (ADR 1207), pegged areas take their anchor area's expectation, and areas whose prices rose by more than 40% over the last twelve months take 17%, fitted to a hyperinflation (ADRs 0485, 1208 and 1232). The rule is checked against survey expectations by the error-on-revision regression of Coibion and Gorodnichenko (2015) on 2011 to 2018 (ADR 0487).

Heuristic switching stays out of 1.0 unless an ablation on the out-of-sample scores of 15.7 shows a gain; until then each expectation in the model uses one heuristic (ADR 0488).

### 12.3 State planner (Tier 1a)

In 1.x every lever follows its estimated rule (ADRs 0210, 0229, 0242). From P6 the office that holds a module's competence (ADR 0195) decides, one loop per office and policy module (budget, taxes, trade, monetary, laws, diplomacy, military), with the module's rule as the habit inside it; an independent central bank keeps its rule (ADR 0945):

1. **Observe** published data, polls and rivals' moves as read, never true state (A13).
2. **Wake** on a set date (budget, rate meeting, start of a term), or by one monthly hazard draw that rises with the lever's gap from its habit beyond a band, with extreme stress readings, in the first year of a term, with an unanswered move by a rival, and with time since the last change (ADR 0946). A review may end in no change.
3. **List moves**: at most eight, among them no change and the habit's proposal, inside commitments, treaties and means.
4. **Score** each move: Q(a) = p(a) E[V(a)] + (1 - p(a)) V(no change), with p its chance of passing and the expectation over rivals' replies.
5. **Choose** by habit reweighted by the scores.
6. **Carry out** through votes and phased implementation.
7. **Learn** from the difference between outcome and forecast.

**Objective.** One for every regime (ADR 0947). With S\_h(a) the chance of still holding office h quarters after move a:

```latex
V(a) = \sum_{h=1}^{H} \delta^h \left\{ S_h(a)\,[\omega + u_h(a)] + (1 - S_h(a))\, \varphi\, u_h(a) - (S_{h-1}(a) - S_h(a))\, F \right\} + \delta^H [S_H(a) + (1 - S_H(a))\,\varphi]\, \frac{\delta}{1-\delta}\, u_H(a), \qquad u_h(a) = \sum_g \pi_g \Delta W_{g,h}(a) + \sum_k v_k \Delta G_{k,h}(a)
```

where pi\_g are the ruling coalition's power shares (10.4), W\_g group welfare, G\_k revenue, power, prestige and territorial goals, omega the worth of office, phi the weight on what happens after leaving and F the expected penalty on losing office. S comes from the model's exit hazards, so elections, confidence votes, term limits and coups enter without a regime switch. S also sets the horizon, up to H = 20 quarters (ADR 0948).

**Choice.** With habit r and price of attention lambda (P29), the form that is optimal under costly attention (Matejka and McKay 2015; ADR 0949):

```latex
P(a) = \frac{r(a)\, e^{Q(a)/\lambda}}{\sum_b r(b)\, e^{Q(b)/\lambda}}
```

A large lambda gives the rule, a small one the optimiser.

**Learning.** A state holds a belief about each lever's effect path, updated by constant-gain least squares on published data and on other states' episodes, near ones most. Choices treat the belief as true, and nobody experiments to learn (ADR 0950).

**Rivals.** Leaders reply by a lenient habit estimated per lever and partner. On top of it, per directed pair and domain (trade, finance, military), they may hold two beliefs: the odds that the other moves against them after they do, and after they hold. One hostile move rarely gets an answer, a repeated one does, and a hostile reading counts by the chance that it was one. Scores include the likely reply. The beliefs are off until they earn their place at the gate. Tit for tat is not used (ADR 0951).

**Contract.** Draws are keyed by seed, office, module and month; every review records why it woke, its candidates, the terms of each score, the habit, the beliefs and the draw; the planner costs at most 2 ms of the politics line of 19.2 (ADR 0952).

**Policy-forecast gate** (ADR 0953). Parts of the loop that do not improve left-out regions on data up to 2010 are switched off first. A module then passes if, one step ahead on observed decisions of 2011 to 2018, it beats its rule on when the lever moves (Brier score) and beats the rule, no change and, where sourced, the power-weighted mean of party or group positions on by how much (CRPS), by 95 percent intervals, with growth and inflation scores at most 2 percent worse than under rules. The years 2019 to 2024 are reported, never used to choose. A module that passes joins the lab profile as opt-in and is the default only from the next major (23.1), 2.0 itself if it passes before that ships; until then it runs in the extended profile only. Economic levers and trade replies come with P6, the other domains with P7 (ADR 0954).

### 12.4 Learned policies (Tier 1b)

Following the two-level reinforcement-learning design of the AI Economist (Zheng et al. 2022), state policies can be trained against populations of other state policies on a fast surrogate of the full model (a neural emulator of monthly macro transitions per state). Learned policies address the Lucas critique: behaviour adapts when the policy regime changes. They are evaluated against Tier 1a on historical plausibility metrics before being enabled.

### 12.5 Language-model leaders (Tier 2)

LLM agents are an active research area for economic simulation, from EconAgent (Li et al. 2024) to multi-agent macro simulators reproducing Okun and Phillips relations. In Ceteris Paribus they are deferred beyond v1 (decision of 23 Oct 2026). If added later, they would cover rare decisions where qualitative reasoning matters (crisis diplomacy, treaty drafting, peace terms), under these rules:

- The LLM receives a structured situation report and returns a structured action from the same action space as Tier 1a; a validator rejects infeasible actions.
- **Anonymization**: states, people and dates are renamed (for example 'State 17, year 64') so the model cannot pattern-match to real history and railroad outcomes it knows happened.
- **Determinism**: decisions are cached by a hash of the situation report and recorded in the event log, so replays and branches are reproducible without re-querying.
- **Known limits**: Lin et al. (2025) find LLM agents' expectations more homogeneous than human respondents', and outputs are prompt-sensitive; Tier 2 results are always compared against Tier 1a baselines.

### 12.6 Steward mode

Steward mode lands in 2.0-alpha; 1.x exposes no seat (ADR 0239). In Steward mode the user replaces Tier 1a for one state. The same action space is exposed through the UI, so anything the user can do, the AI can do, and vice versa.

