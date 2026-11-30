# Inflation expectations per currency area: rule, gain and survey sources (#778)

Date: 2026-11-30. Feeds RFC (#778). Desk study; no model run.

## Where the code stands

One world-wide adaptive expectation (`EconWorld::update_expectation`, ADR 0019):
`pi^e <- pi^e + g (ln(I_t / I_{t-1}) - pi^e)`, I_t the world price index of 12.2, g = P45
(start 0.006 per month, a learning gain of Poledna et al. 2023). Spec 8.2 says the expectation
is per currency area. The currencies layer (ADRs 0403 to 0407) already gives every country a
currency and every union one shared currency, so an area is a currency of that layer, and with
the layer off there is one area, the status quo. `specs/trade/SPEC.md` points the heuristic
switching of 12.2 (P19) at an expectations module that does not exist; ADR 0405 says switching
"follows when 12.2 is built".

## Open survey sources (licence check of 2026-11-30)

| Source | Series | Start | Terms found | Verdict |
| --- | --- | --- | --- | --- |
| Philadelphia Fed, Survey of Professional Forecasters | Headline CPI, Q4/Q4 and quarterly annualized; one-year CPI expectation (`Inflation.xlsx`); mean and median files | CPI from 1981:Q3; CPI10 from 1991:Q4 | Free download; no licence or reuse statement on the survey's FAQ and data pages; site footer "Copyright 2026. All rights reserved." Only the Moody's bond variables are marked not for public release | Usable for estimation; nothing redistributed; closed-source-only until the Bank's permission is asked |
| ECB Survey of Professional Forecasters | Euro-area HICP expectations, one and two years ahead and longer term | 1999:Q1 | ECB policy on reuse of ESCB statistics: free reuse including commercial, on condition the source is quoted ("Source: ECB statistics") and the statistics are not modified; third-party data excepted. Read through a fetch summary, so medium confidence | Usable; attribution |

Neither host is reachable from the cloud sessions (egress proxy, 403), so the files are fetched
owner-side. Consensus Economics covers most countries but is paid, so it is out. Other central
banks publish open surveys (Banco Central do Brasil Focus from 2001, Banxico and Banco Central
de Chile from 1999 to 2000, RBI SPF from 2007); they are candidates for a later per-class
check, not part of this decision, because their licences are not checked yet.

## What the literature says about the rule

- Adaptive (constant-gain) expectations are the learning rule of Evans and Honkapohja (2001)
  and the adaptive heuristic of Anufriev and Hommes (2012); Poledna et al. (2023) use it in an
  agent-based forecasting model.
- Coibion and Gorodnichenko (2015) regress the ex-post error of the average survey forecast on
  the forecast's revision. Under full information the coefficient is 0; they find it positive for
  the US SPF, which is what an information rigidity, including a constant-gain rule, implies.
  The regression applies identically to a model's expectation path, so it is a test of the rule
  that does not reuse the gain's own fit statistic.
- Pegs: under a credible peg the area's inflation expectation is the anchor's, since the
  exchange rate is fixed (relative purchasing-power parity at the peg).
- Very high inflation: expectations adjust faster (Cagan 1956 estimated short mean lags of
  expectation in seven hyperinflations; Marcet and Nicolini 2003 make the gain rise with
  forecast errors). No open survey covers these episodes for 2000 to 2010, so a gain for them
  can only come from the literature; Cagan's table is to be read at the build, not quoted here.

## Free-parameter count

A gain estimated from survey data is a data-pinned parameter (dof 0 in spec 17). A separate
free gain per regime class would add up to five dof against the cap of 60 (1.0 counts 72,
#805), so classes without open survey data take a structural rule or a literature value, not a
free parameter.

## Heuristic switching

Brock and Hommes (1997) switching (P19, intensity of choice from Anufriev and Hommes 2012)
adds a heuristic set and an intensity. Spec 15.7 admits a mechanism into the default run only
if it improves out-of-sample scores; no such ablation exists, and the P5a gate does not need
switching (ADR 0405's anchoring expectation is already a 12.2 heuristic). It is kept out of
1.0 unless an ablation shows a gain.

## References

- Anufriev, M. and Hommes, C. (2012). Evolutionary selection of individual expectations and
  aggregate outcomes in asset pricing experiments. AEJ: Microeconomics 4(4).
- Brock, W. A. and Hommes, C. H. (1997). A rational route to randomness. Econometrica 65(5).
- Cagan, P. (1956). The monetary dynamics of hyperinflation. In Friedman (ed.), Studies in the
  Quantity Theory of Money.
- Coibion, O. and Gorodnichenko, Y. (2015). Information rigidity and the expectations formation
  process. American Economic Review 105(8).
- Evans, G. W. and Honkapohja, S. (2001). Learning and Expectations in Macroeconomics.
- Ilzetzki, E., Reinhart, C. and Rogoff, K. (2019). Exchange arrangements entering the
  twenty-first century. QJE 134(2).
- Marcet, A. and Nicolini, J. P. (2003). Recurrent hyperinflations and learning. American
  Economic Review 93(5).
- Poledna, S., Miess, M. G., Hommes, C. and Rabitsch, K. (2023). Economic forecasting with an
  agent-based model. European Economic Review 151.
