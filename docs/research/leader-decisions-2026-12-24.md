# When and how a country's leader acts: evidence for the state planner

2026-12-24, main 4a1a4035, issue #1751. Feeds RFC 0565.

## Question

Antonio, 2026-12-24: what would the person running a country do with its levers, and when? What
should the loop look like, can it rest on theory, and should leaders be rational, short or long
term, adaptive, tit for tat?

Each source below was read for this study: the paper itself where a link says paper, the abstract
only where it says abstract. Page text came through a web reader, so a figure should be checked
against the PDF before it becomes a calibration target.

## What the design already holds

| Part | Where | State |
| --- | --- | --- |
| Goals: weighted sum over survival, revenue, power, prestige, territory, group welfare | 12.3 | Decided; weights are the coalition's power shares |
| Choice: best of a few candidates by a one-step model, with inertia and noise | 12.3 | No form for inertia or noise |
| When: "monthly / quarterly" | 12.1 | No rule for what starts a decision |
| Decision points (budgets, rate meetings) | ADR 0237 | For seats, as pause triggers |
| Leader, tenure, exit hazard, penalty after office | ADR 0066 | Proposed |
| Traits and memory | ADRs 0184, 0185 | Proposed |
| Looking years ahead | 23.8 | Goals, plans, rollouts, within 10% of the tick |
| Learning lever effects | 12.3 | "Estimated online from the simulation itself": the leader knows the model |
| Beliefs about a rival | 11.1 trust, 0153 fog of war, 0199 loyalty | Nothing on how a rival answers a move |
| Reply to a rival's move | ADR 0048 P91 (military spending), ADR 0254 M4 (attacks) | None for trade or sanctions |
| Baseline | ADRs 0210, 0229 | Rules per lever |
| Gate to replace the baseline | 23.8 "policy-forecast gate (roadmap, 0.6.0)" | Not written anywhere in the repository |

A search of `rfcs/`, `spec/` and `docs/research/` for tit for tat, retaliation, reciprocity,
trigger, planner and belief found no rule for when a leader acts or how one learns a rival.

## Findings

### 1. When do governments act?

- An agent who pays to look and pays to change reviews at chosen times, waits longer or shorter by
  the state it last saw, and ends most reviews without a change. An observation cost alone gives
  calendar rules, a change cost alone gives threshold rules (Alvarez, Lippi and Paciello 2011,
  [paper](https://nber.org/system/files/working_papers/w15852/w15852.pdf); firms, not governments).
- Budget changes in Western democracies follow a power function: mostly small, sometimes very
  large, across presidential and parliamentary systems (Jones et al. 2009,
  [abstract](https://hal-sciencespo.archives-ouvertes.fr/hal-03601769)).
- Stabilisations start in crises under strong governments, and at the beginning of a term, right
  after an election (Alesina, Ardagna and Trebbi 2006,
  [paper](https://www.nber.org/papers/w12049.pdf), 1960 to 2003).
- The crisis effect holds for inflation and black market premiums at about the 96th percentile and
  above, and not for deficits or growth (Drazen and Easterly 2001,
  [paper](https://scispace.com/pdf/do-crises-induce-reform-simple-empirical-tests-of-1dnuyzznej.pdf)).
  Triggers sit far out in the tail.

### 2. What do they want?

- US protection in 1983 fits a government that puts 0.98 of its weight on welfare and 0.02 on
  contributions (Goldberg and Maggi 1999, [paper](https://core.ac.uk/download/357379182.pdf)).
- Redistribution explains about a third of US tariff variation in 2017; sector weights carry most of
  it and swing states little (Adao, Sturm Becko, Costinot and Donaldson 2026,
  [draft](https://economics.mit.edu/sites/default/files/2026-09/Draft_ECMAformat_091326.pdf)).
- With political weights by industry, Nash tariffs average 63 percent and a trade war costs
  governments 2.9 percent; the aggregates barely move with the weights (Ossa 2014,
  [paper](https://nber.org/system/files/working_papers/w17347/w17347.pdf)). His weights are fitted to
  tariffs, so the fit to tariffs is not a test.
- The effect of the winning coalition's size is disputed. Clarke and Stone (2008,
  [paper](https://www.sas.rochester.edu/psc/stone/articles/clarkestone2008.pdf)) find that it
  disappears, changes sign or shrinks once democracy is controlled for; Morrow et al. (2008,
  [abstract](https://www.cambridge.org/core/journals/american-political-science-review/article/retesting-selectorate-theory-separating-the-effects-of-w-from-other-elements-of-democracy/8118520035F5FBE7E9FD19DD9E2E75B2))
  answer with 28 of 31 outcomes in its favour.

### 3. Short or long term?

- A government certain to lose office runs deficits 0.64 to 1.05 percent of GDP higher than one
  certain to stay (Seiferling 2020,
  [paper](https://discovery-pp.ucl.ac.uk/id/eprint/10068003/1/Deficits%20and%20Finite%20Planning%20Horizon_PSRM_noapx_11_18.pdf),
  79 countries, 1980 to 2012). The loss measure is a shift in plurality, not an exit; the quadratic
  form, worst near even odds, holds in one of his two measures. The effect is real and small.
- US senators in the last two years of a term are about 10 points less likely to back trade
  liberalisation. The gap vanishes for those retiring or in safe seats, so it comes from fear of
  losing, not from the calendar (Conconi, Facchini and Zanardi 2014,
  [paper](https://repec.cepr.org/repec/cpr/ceprdp/DP8561.pdf)).
- Pairs of democracies where a leader faces a binding term limit are about as conflict-prone as
  autocratic pairs (Conconi, Sahuguet and Zanardi 2014, as summarised in their
  [2017 theory paper](https://eprints.lancs.ac.uk/85887/1/TermLimits_Conflicts_April5_2017.pdf)).
- Property rights improve with an autocrat's time in power, within countries too (Clague, Keefer,
  Knack and Olson 1996, [paper](https://mpra.ub.uni-muenchen.de/25720/1/MPRA_paper_25720.pdf)); one
  instrumented estimate reverses sign.
- Against: sovereign defaults show no timing over electoral terms (Foley-Fisher 2012,
  [abstract](https://www.federalreserve.gov/econres/ifdp/the-timing-of-sovereign-defaults-over-electoral-terms.htm)).
  The horizon effect has to be tested lever by lever.

### 4. Rational?

- A decision-maker for whom attention is costly chooses option i with probability
  `P0_i exp(v_i / lambda) / sum_j P0_j exp(v_j / lambda)`, where `P0_i` is the chance of i before
  looking (Matejka and McKay 2015, [paper](https://cerge-ei.cz/pdf/wp/Wp442.pdf)). Inertia and error
  are one formula. In their model `P0` follows from the prior; fitting it to habits is an
  approximation.
- In no-press Diplomacy, search anchored to a policy learned from human play kept its accuracy at
  predicting humans while scoring about 1.4 times better, and with a light anchor beat unanchored
  search on both (Jacob et al. 2022, [paper](https://arxiv.org/pdf/2112.07544)). It is the same
  formula, with the habit as `P0`.
- Elected politicians in Belgium, Canada and Israel are as or more prone than citizens to
  escalate sunk costs, keep the status quo and follow framing (Sheffer et al. 2018,
  [abstract](https://www.cambridge.org/core/product/3ABB868FCF033666C9FBC22D7D97F24E)).
- 92 US policy elites were more patient than students and reasoned further, mostly one or two
  steps ahead of others (Hafner-Burton et al. 2014, [paper](https://ehb.ucsd.edu/pdfs/dmp.pdf);
  convenience sample).
- A warning. On 162 EU decisions, the plain mean of the actors' positions had a mean error of 22.5
  percent against 22.8 for a game with Bayesian learning of types (Bueno de Mesquita 2011,
  [paper](https://openup.uni-potsdam.de/pluginfile.php/190534/mod_resource/content/1/BdM.2011.A%20New%20Model%20for%20Predicting%20Policy%20Choices.CMPS.pdf)).
  The comparison book on the same data reports that a power-weighted average of positions
  predicted best and procedural games worst (Schneider, Steunenberg and Widgren 2006,
  [chapter](https://kops.uni-konstanz.de/bitstreams/6acee2ee-2877-4269-a1e5-fb059e6c2bde/download)).
  Strategic depth has to beat a simple average before it is believed.

### 5. Adaptive?

- Governments that learn growth effects from their own and their neighbours' record, near
  neighbours most, match 93.0 percent of market-or-state choices in 133 countries, 1950 to 2001;
  learning from own data alone 86.8, from everyone equally 69.4 (Buera, Monge-Naranjo and Primiceri
  2011, [paper](https://www.nber.org/papers/w14595.pdf), Table 3). This is in sample, and the paper
  reports no last-year's-policy benchmark. Dates are much harder: 12.9 percent of switches in the
  right year, 60.4 within three years.
- A Federal Reserve that re-estimates its model with a constant gain (0.015 a quarter, 0.03 for the
  natural rate) and then acts as if the estimate were true reproduces the US inflation of the
  1970s, and the marginal likelihood prefers it to the alternatives (Primiceri 2006,
  [paper](https://nber.org/system/files/working_papers/w11147/w11147.pdf)).
- Neither has governments experiment in order to learn.

### 6. Tit for tat?

| Lever | What the data show | Source |
| --- | --- | --- |
| Temporary trade barriers, 25 economies, 1989 to 2019 | About 10 percent answer a partner's; median gap 63 days for China, 81 US, 100 EU, 165 all; usually another sector; more by large countries and when unemployment is high | Furceri et al. 2023, [paper](https://www.cepii.fr/PDF_PUB/wp/2023/wp2023-08.pdf) |
| Measures in the 2008 crisis | No retaliation; a partner's protection made one's own less likely | Boffa and Olarreaga 2012, [abstract](https://www.sciencedirect.com/science/article/abs/pii/S0165176512004946) |
| Subsidies by China, the EU and the US, 2023 | 73.8 percent matched on the same product within a year | Evenett et al. 2024, [paper](https://www.imf.org/-/media/files/publications/wp/2024/english/wpiea2024001-print-pdf.pdf.md) |
| US antidumping, 1980 to 1998 | The threat of a reply lowers the odds of naming a country by 11 to 18 percent and of a duty by 10 to 13, per standard deviation | Blonigen and Bown 2001, [paper](https://www.nber.org/papers/w8576.pdf) |
| 2018 tariffs | Replies chosen for political pain; China's at a cost to itself, the EU's not | Fetzer and Schwarz 2019, [paper](https://warwick.ac.uk/fac/soc/economics/research/centres/cage/manage/publications/97_fetzer.pdf) |
| Bosnian war | The government answered in kind; Serb forces answered some outside pressure inversely | Goldstein and Pevehouse 1997, [paper](https://scispace.com/pdf/reciprocity-bullying-and-international-cooperation-time-52n7qk2uz9.pdf) |
| Militarized disputes | A country that yielded last year is more than twice as likely to be challenged | Weisiger and Yarhi-Milo 2015, [paper](https://www.cambridge.org/core/product/8BF54EA849FC4925FDC4C43FB9A810C4/core-reader); the ten-year decay is their coding |

The odds of a reply run from below zero to about three in four by lever and partner, so no fixed
reply rule fits. The threat of a reply works before any move is made.

When moves can go wrong, strict tit for tat does not recover from one error (Zagorsky et al. 2013,
[paper](https://arxiv.org/pdf/1308.4256)); in the laboratory the best earners are slow to punish and
quick to forgive (Fudenberg, Rand and Dreber 2012,
[abstract](https://econpapers.repec.org/RePEc:aea:aecrev:v:102:y:2012:i:2:p:720-49)).

## Toy comparison of reply rules

`spikes/leader-decisions/reply_rules.py`, run as `python3 reply_rules.py 0.05` (a second argument
reseeds it); output in `results.txt`, criteria in `CRITERIA.md`. Two leaders hold or escalate for 200 rounds, 100 times.
Payoffs: 0 each when both hold, +1 for escalating alone, -2 for being hit alone, -1 each when both
escalate. Each misreads the other's move with probability eps.

The four criteria were fixed before the first run. That run held the first six rules. "Replies" and
"anchored" were added after it, on the same criteria, because the belief rule failed, and "noisy two
tats", the anchored rules' habit alone, last, to separate habit from beliefs.

| Rule | Peace with itself, eps 0.05 / 0.125 (K1, at least 0.80) | Against one who always hits (K2, at least -1.15) | Better than tit for tat against tit for tat (K3) | Mean of four rivals within 0.05 of the best (K4) |
| --- | --- | --- | --- | --- |
| Tit for tat | 0.30 / 0.25, fails | passes | equal | fails |
| Generous, forgives 1 in 3 | 0.84 / 0.70, fails at 0.125 | -1.37 / -1.43, fails | passes | fails |
| Tit for two tats | 0.99 / 0.96 | -1.11 / -1.24, fails at 0.125 | passes | passes |
| Noisy two tats, the habit alone | 0.95 / 0.92 | -1.20 / -1.32, fails | passes | passes at 0.05; misses by 0.008 at 0.125 |
| Beliefs on three rival types | 0.01 / 0.00, fails | passes | passes | passes |
| Beliefs on reply odds, prior 0.3 to 0.7 | 0.01 to 0.35, fails | -1.12 to -1.21 | mostly passes | passes |
| Beliefs on reply odds, prior 0.9 | 1.00 / 1.00 | -1.20 / -1.27, fails | passes | passes |
| Habit (two tats) times beliefs, six settings | 0.81 to 0.98 / 0.79 to 0.93 | -1.16 to -1.30, fails | passes | passes at 0.05; at 0.125 misses by up to 0.003 |

- No rule passes everything. Tit for two tats misses one test of eight.
- Tit for tat holds the peace in under a third of rounds at a 5 percent misread rate.
- Beliefs alone keep the peace only when each side starts sure that the other will answer. With a
  lower prior each tries its luck and both end at war. Anchoring them to a lenient habit removes
  most of that dependence on the prior.
- The habit alone does as well as the habit with beliefs in this toy, so the peace comes from the
  habit. Beliefs are worth their
  cost only if rivals really differ, as the table above says, and only a test on data can show it.

Two seedings of the reply-odds rule at prior 0.7 gave peace shares of 0.35 and 0.29 at eps 0.05, so
its row is rough. One payoff matrix and one belief decay were tried.

## Reading

1. Leaders review at dates and when something is far off, and most reviews change nothing.
2. One objective covers regimes if staying in office depends on the action. The survival chance then
   sets the horizon, and both the senators and the deficits follow from it.
3. Choice is a habit reweighted by scores. The habit is ADR 0210's rule, so the planner contains its
   own baseline.
4. Leaders learn lever effects slowly, from themselves and their neighbours, and do not experiment.
5. Reply odds are estimated per lever and partner, with a lenient habit, and beliefs on top must
   prove themselves.
6. Simple baselines are strong here. Each part needs its own test against ADR 0210's rule, against
   no change, and against the power-weighted average of positions.
