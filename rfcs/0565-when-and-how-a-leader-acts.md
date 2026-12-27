# RFC 0565. When and how a country's leader acts

Status: accepted
Date: 2026-12-24
Design sections: 10.6, 12.1, 12.3, 17.1, 23.4, 23.8, 23.9; amends ADRs 0083, 0210 and 0229
Release: 2.0-alpha (P6) and 2.0-beta (P7); nothing in 1.0 or 1.x (#1751)
Research: [When and how a country's leader acts](../docs/research/leader-decisions-2026-12-24.md)

## Summary

Spec 12.3 gives each state a one-step planner and 23.8 puts a multi-year layer above it. Neither
says when a leader acts, how far ahead one looks, how one learns, how one reads a rival, or what the
planner must beat before it replaces ADR 0210's rules. This RFC fills those gaps with one loop per
(office, policy module). ADR 0210's rule is the leader's habit inside that loop, so the planner
contains its baseline and departs from it only as far as data supports.

Antonio's questions of 2026-12-24, answered:

| Question | Answer | Item |
| --- | --- | --- |
| What does the loop look like? | Observe, wake, list moves, score, choose, carry out, learn | D1 |
| When do they act? | On set dates, or when something is far off; a review usually ends in no change | D2 |
| Can it rest on theory? | Yes, each step has a published model, and each must beat simple rules on real decisions | D1 to D9 |
| Rational? | About their own survival and goals, with limited attention: habit reweighted by scores | D3, D5 |
| Short or long term? | As long as their hold on office, plus what they care about after leaving it | D4 |
| Adaptive? | Yes, slowly, from their own record and their neighbours' | D6 |
| Tit for tat? | As a lenient habit whose strength is estimated per lever and partner, never as the rule | D7 |

Unchanged: the coalition weights (12.3, 10.4), elections, votes and bodies (ADRs 0193 to 0195),
implementation (ADR 0083), leaders' tenure, traits and memory (ADRs 0066, 0184, 0185), crisis onset
and escalation (ADR 0254), the atrocity hazard (ADR 0226), learned policies (12.4) and the deferral
of language-model leaders (12.5).

## The loop

For module m (budget, taxes, trade, monetary, laws, diplomacy, military), the office o that holds its
competence (ADR 0195) and month t. In most states and modules that is the head of government. An
independent central bank keeps ADR 0210's rule, with its governor's trait (ADR 0184), and a union's
body decides for its members (10.3).

1. **Observe.** Published data with their lag and error (ADRs 0065, 0238), polls (ADR 0193), and
   rivals' moves as the state read them (ADR 0153). Never true state (A13).
2. **Wake (D2).** A set date, or one hazard draw. No wake, no decision.
3. **List moves.** At most eight: no change, the habit's proposal for all the module's levers, one
   and two steps up and down on the lever furthest from its habit, and, where a rival moved, match
   and concede. Moves that break a commitment in force (ADR 0162) or a treaty, or exceed the money
   and reserves at hand, are dropped. The module's SPEC gives the step per lever.
   Goals of the strategic layer (23.8) enter here as bounds.
4. **Score (D3, D4).** `Q(a) = p(a) E[V(a)] + (1 - p(a)) V(no change)`, with p the chance that the
   bill passes (ADR 0194) and the expectation over the rival's likely reply (D7).
5. **Choose (D5).** Habit reweighted by the scores, one keyed draw.
6. **Carry out.** A bill or an order, phased in by ADR 0083.
7. **Learn (D6, D7).** Compare outcomes with forecasts; update beliefs on own levers and on rivals.

## Decisions

### D1. What replaces ADR 0210's rules in 2.0?

Options:

- A. 12.3 as written: every module scores its candidates every month, with unspecified inertia and
  noise. Leaders act too often, and nothing ties the planner to the rules it replaces.
- B. The loop above, one per (office, module), with the module's rule as its habit: ADRs 0210 and
  0229, and ADR 0242's hazards for regimes and prudential settings.
- C. A policy trained by reinforcement learning (12.4). It needs the surrogate, explains itself
  poorly, and has no reason to act as governments did.
- D. A language model (12.5): deferred by the decision of 23 October 2026, and its choices are more
  alike than people's (Lin et al. 2025).

Recommendation: B. It is the smallest change that answers when, how far, and how they learn. It
keeps each score readable, and C can later replace step 4 without touching the rest.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0945

### D2. When does a leader act?

Options:

- A. Every month or quarter (12.1).
- B. Set dates only: budget, rate meeting, start of a term.
- C. Thresholds only.
- D. Both. A set date (ADR 0237's calendar, from the constitution and the body's rules) always
  wakes the module. In any other month it wakes with chance

  ```
  h = 1 - exp(-exp(b0 + b1 max(0, |g| - G) + b2 max(0, z - Z) + b3 N + b4 R + b5 ln(1 + q)))
  ```

  per module, with g the gap between the lever and its habit in units of the rule's residual s.d.
  (zero where the habit is no change), z the most extreme of a short list of stress readings
  (inflation, reserve cover, spread, unemployment, approval) as a percentile score, G and Z bands
  below which they are ignored, N one in the first year of a term, R one while a rival's move stands
  unanswered, and q the months since the last change.

Recommendation: D. An agent who pays both to look and to change mixes dates and thresholds, and
most of its reviews change nothing (Alvarez, Lippi and Paciello 2011). Budgets move in small steps
and rare jumps (Jones et al. 2009), stabilisations cluster after elections (Alesina, Ardagna and
Trebbi 2006), crises matter only when extreme (Drazen and Easterly 2001), and answers to trade
barriers take a median of 63 to 165 days (Furceri et al. 2023). The draw is ADR 0241's thinning: one
uniform per (office, module, month), so two branches wake together unless the state moved the rate.
A limit on how many modules one leader handles a month was considered and left out until D9 shows
a need.

Decision: D, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0946

### D3. What does a leader want?

12.3 has a weighted sum of goals; 10.6 has votes for democracies and survival for autocracies.

Options:

- A. Two objectives, chosen by regime label. 10.2 says labels never drive mechanics.
- B. One objective. The value of move a to the leader is

  ```
  V(a) = sum_{h=1..H} d^h { S_h(a) [w + u_h(a)] + (1 - S_h(a)) f u_h(a) - (S_{h-1}(a) - S_h(a)) F }
         + d^H [S_H(a) + (1 - S_H(a)) f] u_H(a) d / (1 - d)
  u_h(a) = sum_g pi_g dW_g,h(a) + sum_k v_k dG_k,h(a)
  ```

  S_h(a) is the chance of still holding office h quarters on; w the worth of office itself; pi_g the
  coalition's power shares (10.4) and dW_g the group's welfare change; G_k revenue, power, prestige
  and territory with weights v_k from the leader's traits (ADR 0184); d ordinary discounting; f how
  much the leader cares about what happens after leaving; F the expected penalty on losing it
  (ADR 0066). The last term carries the effects of quarter H on for good, so that debts left at the
  end of the window still count.
- C. National welfare alone. It carried 0.98 of the weight in US trade policy in 1983 (Goldberg and
  Maggi 1999), but it cannot say who gets protected, nor describe an autocrat.

Recommendation: B. S comes from the model's own exit hazards: vote intention, confidence votes and
term limits where offices are contested (ADRs 0192 to 0194), coup and removal hazards elsewhere (ADR
0066, 10.8). A democrat therefore courts voters and an autocrat the few who can remove them,
without a switch. The size of the winning coalition acts only through pi and S: its separate effect
is disputed (Clarke and Stone 2008; Morrow et al. 2008), so a direct term needs its own ablation.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0947

### D4. How far ahead do they look?

Options:

- A. One step (12.3).
- B. A fixed number of years for all.
- C. The horizon that D3's S implies, up to H = 20 quarters. Effects past one quarter use the
  believed effect paths of D6; plans with several moves stay with the strategic layer (23.8).

Recommendation: C. A leader who expects to leave inside the window enjoys what a loan buys while in
office and weighs the repayment after it by f, so borrows more: Seiferling (2020) finds 0.64 to 1.05
percent of GDP. A leader who cannot or need not be re-elected has an S that no move changes, so
stops playing to voters: US senators' protectionism before elections vanishes for the retiring and
the safe (Conconi, Facchini and Zanardi 2014). The same S gives both, with no separate rule for
elections. The evidence is not uniform. Defaults show no electoral timing (Foley-Fisher 2012), so D9
tests the horizon per module. Under ADR 0259 the horizon is not a difficulty setting; 23.4 and 23.8
still say that it is and are corrected here.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0948

### D5. How rational is the choice?

Options:

- A. The best score always wins.
- B. The best score plus an inertia bonus and noise, each tuned.
- C. Habit reweighted by scores:

  ```
  P(a) = r(a) exp(Q(a) / lambda) / sum_b r(b) exp(Q(b) / lambda)
  ```

  with r the habit and lambda the price of attention, one for all modules, scaled by the leader's
  competence (ADR 0184). The habit is the module's rule with its residual spread over the
  candidates. A module with no rule takes no change, plus the country's own rate and sizes of
  change.
- D. Named biases (loss aversion, sunk costs, framing), one parameter each.

Recommendation: C. It is the optimal choice of someone for whom attention is costly (Matejka and
McKay 2015), and gives inertia and error from one parameter. Taking r from an estimated rule and not
from the prior of their model is an approximation. The same formula predicted human Diplomacy play
as well as imitation did while playing better (Jacob et al. 2022). As lambda grows the leader is
ADR 0210's rule; as it falls to zero, a full optimiser. Politicians do show D's biases (Sheffer et
al. 2018), but C already gives the status quo its pull, and each further bias would need its own
ablation.

The draw is `argmax_a [ln r(a) + Q(a) / lambda + e_a]`, e_a a Gumbel variate from the counter stream
keyed by (seed, office, module, month, candidate). Branches share e, so a choice differs only where a
score moved.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0949

### D6. How do leaders learn what their levers do?

12.3 estimates effects "online from the simulation itself", which hands leaders the true model.

Options:

- A. Keep it.
- B. A belief per (state, lever, outcome): an effect path over H, started at the pooled estimate for
  2000, updated by constant-gain least squares on published data, with other states' episodes
  weighted down by distance. Choices treat the belief as true, and nobody experiments to learn.
- C. Full Bayesian learning with deliberate experiments.

Recommendation: B. Learning from oneself and one's neighbours matches 93.0 percent of
market-or-state choices in 133 countries, against 86.8 from own data alone (Buera, Monge-Naranjo and
Primiceri 2011, in sample). Constant-gain learning, acted on as if true, reproduces US inflation
policy (Primiceri 2006); his gain, 0.015 a quarter, is the starting value. Neither study needs
experiments. ADR 0083's diffusion term (P137) keeps imitation only, so that a neighbour's success
does not count twice.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0950

### D7. How do leaders treat rivals: tit for tat?

Options:

- A. Tit for tat. One misread move starts a feud that ends only with another error: with 5 percent
  of moves misread, two such leaders are at peace in 30 percent of rounds (study, toy).
- B. A lenient reply rule, the same for everyone. Two leaders who answer only two hostile moves in a
  row are at peace in 99 percent of rounds, but nothing in it knows whom it faces.
- C. Best response to beliefs about the rival's type. In the toy each tries its luck against a rival
  who might give way, and both end at war.
- D. A lenient habit with beliefs on top. The habit is an estimated reply rate per lever and
  partner. Beliefs are two numbers per directed pair and domain (trade, finance, military): the odds
  that j moves against i after i does, q1, and after i holds, q0.

Recommendation: D. Real replies vary too much for A or B. About 10 percent of temporary trade
barriers answer a partner's (Furceri et al. 2023), 74 percent of large economies' subsidies are
matched within a year (Evenett et al. 2024), and in the 2008 crisis partners' protection made one's
own less likely (Boffa and Olarreaga 2012). q1 below q0 expresses that last case; tit for tat
cannot. The rest of the design:

- The habit's reply is a lagged, partial answer, in the same or another sector, estimated on size,
  trade dependence, unemployment and alliance. It enters r of D5.
- Forgiveness comes from the habit: one hostile move rarely gets an answer, a repeated one does.
- q1 and q0 start at the pair's estimate and move by counts that decay. A hostile reading counts
  only by the chance that it was one. Trade measures are public, so there the doubt is whether one
  was aimed at the reader, a chance estimated with the habit. In finance and military domains the
  error is ADR 0153's.
- Scores include the likely reply, `q1 - q0` times its cost, before the move is made. That is how a
  threat deters (Blonigen and Bown 2001: a 10 to 18 percent lower chance of a US antidumping case or duty).
- Third parties read the same public record, weighted by similarity to the pair, since yielding
  invites challenges from others (Weisiger and Yarhi-Milo 2015).
- When j's leader changes, a share of the counts returns to the pair's estimate.
- A leader does not model the rival's beliefs about itself. Most policy elites reason one or two
  steps ahead (Hafner-Burton et al. 2014).
- Crises, war and settlement stay with ADR 0254 and 11.2, which read q1 and q0 as resolve.

In the toy a lenient habit alone did as well as the same habit with beliefs, beliefs without a habit
kept no peace unless each side began sure of an answer, and no rule passed every test set
beforehand. The beliefs therefore ship off and turn on per domain only if they pass D9. While they
are off, scores use the pair's estimated odds.

Decision: D, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0951

### D8. How is it kept deterministic, explainable and cheap?

Options:

- A. Leave it to the module's SPEC.
- B. Fix the contract now:
  - Draws are keyed as in D2 and D5. Reductions run in index order. Beliefs, last-change dates and
    unanswered moves are state and enter the snapshot and hash.
  - Every review writes one record: why it woke, the candidates, each term of each score, the habit,
    lambda, the beliefs used and the draw. The decision panel (20.2) and the chronicle (ADR 0049)
    read it. "It would have done otherwise if" is the runner-up's gap.
  - With lambda infinite, the habit without spread and always feasible, no reply habit, one wake a
    month, certain passage and instant phase-in, a run equals the rules run bit for bit.
  - Cost: at most 2 ms of the 8 ms politics line of 19.2, median, full pack. The strategic layer
    keeps its own 10 percent of the tick. If a one-day spike on the full pack misses 2 ms, the design
    returns here (law 6).

Recommendation: B. By estimate, 224 states with 7 modules draw 1,568 hazards a month. If 15 percent
wake, about 235 reviews score 8 moves over 20 quarters and 10 outcomes, near 0.4 million
multiply-adds. Beliefs on 224 x 223 directed pairs in 3 domains take under 5 MB. These are counts,
not measurements, and leave out exit chances, replies and passage. ADR 0194's exact vote count per
candidate would cost some 200 times the scoring, so step 4 uses a normal approximation by party bloc
and the exact count runs only on the bill that is tabled. The spike runs all of step 4.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0952

### D9. How is it estimated, and what must it beat?

23.8 lets the strategic layer into the lab profile once it passes "the policy-forecast gate
(roadmap, 0.6.0)". No file defines that gate. This item does, for single decisions.

Options:

- A. Pattern tests only (10.8's calibration targets).
- B. A gate on real decisions, module by module, fixed now.
- C. The macro scorecard only. It cannot tell a wrong decision from a wrong economy.

Recommendation: B, with C as a check that nothing got worse.

**Levers tested.**

| Lever | Period and unit | Counts as a move | Source, licence to audit (ADR 0005) |
| --- | --- | --- | --- |
| Primary balance | Year, state | Not scored on when: it moves every year | Fiscal pack tables' sources |
| Main corporate and VAT rates | Year, state | 0.5 points or more | OECD tax data |
| Temporary trade barriers | Quarter, directed pair | One or more new investigations | World Bank Temporary Trade Barriers Database |
| Sanctions (P7) | Year, directed pair | A new sanction | Global Sanctions Database |

A lever without a cleared source is reported as untested and keeps its rule.

**Estimation.** Outside the simulation, as ADRs 0210 and 0242 do, on observed states and decisions
up to 2010, by the joint likelihood of moves and of periods without one. Panels rarely show a review
that changed nothing, so waking and choosing separate only where reviews are dated, as budgets are;
elsewhere lambda is taken from the dated levers. S comes from the exit hazards of ADRs 0066 and
0193 fitted on observed leaders, pi from cabinet and party shares, group effects from D6's starting
estimates.

**Pruning.** Before the gate, on data up to 2010, each of D2's hazard, D4's horizon, D6's learning
and D7's beliefs is switched off alone, then all that did not help together, with one world region
left out at a time (15.7). What does not improve the left-out regions' scores stays off.

**Gate.** Run once per module on the pruned loop, one step ahead on 2011 to 2018, given the observed
state. It passes if all hold:

| Test | Measure | Pass |
| --- | --- | --- |
| G1. When | Brier score of "the lever moved this period" | Better than the first baseline |
| G2. How much | CRPS of the change over the period, no change included | Better than every baseline |
| G3. World | CRPS of growth and inflation at horizons 1 to 5 from the 2010 origin, replay off, 32 members, common random numbers | Mean at most 2 percent worse than with rules |

"Better" means that the 95 percent interval of the mean gain, bootstrapped by country (by importer
for pairs), excludes zero. The log score is reported and does not decide, as in 15.4. The sealed
years 2019 to 2024 are scored once per phase gate and reported, never used to choose (ADR 0107).

**Baselines.** First, the module's rule (no change where it has none) with each country's rate of
moving up to 2010, shrunk to the pooled rate so that none is zero or one. Second, no change. Third,
where party or group positions on the lever are sourced, their power-weighted mean, because simple
averages matched or beat strategic models on EU decisions (Bueno de Mesquita 2011; Schneider,
Steunenberg and Widgren 2006).

**Patterns**, reported beside the gate, on simulated runs:

- A government sure to lose the next election runs deficits 0.3 to 2.1 percent of GDP above one sure
  to win it, 0.5 to 2 times Seiferling's range.
- 5 to 20 percent of temporary trade barriers answer a partner's by the measure of Furceri et al.,
  with a median delay of 60 to 170 days.
- After one planted measure wrongly read as aimed at a state, at least 90 percent of pairs are back
  at their earlier barriers within eight quarters.

A module that passes follows 23.1: opt-in in the lab profile, default only at the next major,
which is 2.0 itself for one that passes before it ships. One that fails keeps its rule and the
result is recorded. The criteria change only by RFC. The strategic layer's multi-year plans are not
tested here; it stays in the extended profile until an RFC fixes a test for them (#1753).

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0953

### D10. When is each part built?

Options:

- A. In 1.x, as an option beside the rules. ADRs 0136 and 0239 keep politics out of 1.x.
- B. By phase:

| Part | Phase | Needs |
| --- | --- | --- |
| Loop, wake, objective, horizon, choice, own-lever learning; economic levers; the gate | P6, 2.0-alpha | Bodies, votes, approval, leaders (ADRs 0066, 0192 to 0195) |
| Reply habit and beliefs for trade | P6, 2.0-alpha | Trade agreements (ADR 0047) |
| Reply habit and beliefs for finance and military; third parties | P7, 2.0-beta | Diplomacy, intelligence (ADR 0153) |
| Strategic layer | P7, 2.0-beta | Surrogate, this loop |

  A module that has not passed D9 runs in the extended profile only (23.1). `specs/policy/SPEC.md`
  assigns the remaining parameter ids when P6 starts.

Recommendation: B. 1.0 and 1.x keep ADRs 0210, 0229 and 0242 as they are, and no work moves ahead
of the backend. The P6 work is #1752 and the P7 work #1753.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0954

## Parameters

Free: lambda, f and w, which take over P29 (planner inertia and noise, two free parameters before,
three now). Estimated on data: the wake hazard, the reply habit, the prior odds and their decay, and
F from leaders' fates after office. From the literature: d, the learning gain, the distance weight. The
error rate of readings is ADR 0153's.

## Spec changes

- 10.6: one objective for every regime (D3).
- 12.1: Tier 1a's frequency (D2).
- 12.3: rewritten as the loop, with the gate (D1 to D9).
- 23.4: difficulty no longer includes the planner's horizon (ADR 0259, D4).
- 17.1: P29 becomes lambda, f and w (D3, D5).
- 23.8: the horizon is not a difficulty setting, and the layer needs its own test (D4, D9).
- 23.9: two rows, and the strategic layer depends on the state planner (D9, D10).
- 24: the works read for the study.
