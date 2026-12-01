# Comparable models against the RFC 0350 bands

Date: 2026-12-01. Issue: queue study S1 (P9 Branch C, #740; RFC 0350). Literature read in the
source unless marked unverified. Model results quoted from
[rfc0350-bands-fitted.md](rfc0350-bands-fitted.md) (2026-11-24) and #559.

**Post-result caveat.** Every band below except the short-run elasticity has already been scored
against the model. Under RFC 0350 and the development laws, any band change these findings support
needs a new RFC that says so, and its evidence is the literature dispersion only, never the model's
distance to the edge.

## 1. What comparable models validate

| Model | What it is checked against | Pass rule | Trade validated |
|---|---|---|---|
| Poledna, Miess, Hommes, Rabitsch 2023 (EER), Austria | Out-of-sample GDP, inflation, components, 2010Q2 to 2019Q4, horizons 1 to 12 quarters, 500 runs; VAR(1), VECM, AR(1), two-region DSGE | RMSE parity by modified Diebold-Mariano; ABM "not significantly" better than VAR(1), comparable to AR(1) and DSGE (Tables 3 and 4) | Exports and imports exogenous AR(1), scored as series only |
| Hommes et al. 2025 (JEDC), CANVAS, Canada | Same design, VAR(1) and ToTEM | Beats ToTEM on GDP growth | Imports endogenous, exports AR(1) |
| Di Domenico, Catalano, Riccetti 2025, Italy | Same design, AR(1), VAR(1), ARMA | Worse than AR(1) and VAR on GDP at 4 quarters or less | Exogenous, not scored |
| Wiese et al. 2024, 38 OECD countries | Neural posterior estimation; 20 origins 2013 to 2017 | +41% (1 quarter) and +62% (3 years) over AR(1) on GDP; 33 of 38 countries | Matched flows, not a forecast target |
| Eurace@Unibi (Barde, van der Hoog 2017) | MIC over 513 calibrations, 31 datasets | Model confidence set at 90%; no threshold | No |
| Mark-0 (Gualdi et al. 2015; Bouchaud et al. 2018) | Phase diagram, no data calibration | "Numbers not to be taken literally" | Closed |
| CATS (Bianchi et al. 2007) | 6,422 Italian firms 1996 to 2001, firm by firm | At most 20% deviation by 2001 (81% then 88% pass); KS at 95% on distributions | No |
| K+S (Dosi et al. 2010 to 2019) | Stylized facts (volatility ranking, comovement, fat tails, Okun, Phillips, Beveridge); SVAR links, 65% to 80% (Fagiolo et al. 2019) | Qualitative | Multi-country: exporter share and premia only |
| Axtell (2017) | Firm size Zipf, growth-variance scaling (model 0.054 against data 0.06 to 0.16), job flows | Visual | No |
| Pichler et al. 2022, UK COVID | Real-time 2020Q2 GDP | -21.5% against ONS -22.1% | Exogenous |

Findings:

1. No surveyed macro ABM validates import shares, trade elasticities, gravity or the welfare
   effect of a trade shock. Trade is an exogenous AR(1) (Poledna lineage) or a qualitative exporter
   fact (K+S). RFC 0350's trade bands have no ABM precedent; their comparators are the trade
   literature of section 2.
2. Published ABMs set no numeric tolerance on stylized facts. The one forecasting standard is
   "not significantly worse than AR(1) and VAR(1)" by modified Diebold-Mariano at 1 to 12
   quarters. The pre-registered scorer (`specs/inference/PREREGISTRATION.md`, median relative CRPS
   against AR(1) below 1 at one year, coverage in [0.80, 0.97]) is stricter than that and stays.
3. Validation practice (Grazzini and Richiardi 2015; Platt 2020): moments must be stationary and
   ergodic, tested by runs tests within and across runs; at least as many moments as parameters;
   common random numbers. Platt finds Bayesian estimation beats method of simulated moments, MIC
   and GSL-div. Both bear on S2 and E2, not on the bands.

## 2. Each band against the trade literature

| Moment | Band | Literature | Verdict |
|---|---|---|---|
| H2 distance elasticity | [-1.1, -0.7] | Disdier and Head: mean -0.91, median -0.87, s.d. 0.39, 5th to 95th percentile -0.28 to -1.55 (1,467 estimates). Head and Mayer 2014: all -0.89, structural median -1.14. Yotov et al. 2016: PPML with fixed effects -0.84 (0.03), OLS with fixed effects -1.22 | Keep. The model's estimator is PPML (`ceteris_reference::ppml::distance_elasticity`), whose like-for-like value (-0.84) is inside. Widening to the structural s.d. ([-1.51, -0.69]) would not change the -0.472 miss (#559) |
| Hard Brexit, UK welfare | [-4.0%, -1.33%] | Static, with intermediates: -2.66 (Dhingra et al. 2017), -2.9 (Mayer, Vicard, Zignago 2019), -2.76, 90% CI [-3.32, -2.19] (Felbermayr et al. 2022). Without intermediates -1.0. Dynamic and ex post 2 to 3 times larger (HM Treasury, Born et al., Bloom et al. 2025: GDP -6% to -8%) | Keep. It holds every static estimate with intermediates, which is the model class. The miss (-0.758%) is below all of them; RFC 0370 owns it |
| Soft Brexit, UK welfare | [-2.0%, -0.67%] | -1.34 (EEA, Dhingra), -0.93, CI [-1.65, -0.21] (deep FTA, Felbermayr), -2.4 (RTA) and -0.8 without intermediates (Mayer et al.) | Keep. "Soft" differs across studies; the shock file must name the scenario it replicates (Dhingra EEA), which it does |
| EU27 and Japan sign | negative | Every static estimate | Keep |
| ACR-IO | no wrong sign, median [0.8, 1.25], corr >= 0.9 | Within the ACR class the formula is exact; structure (sectors, input-output) moves gains 3 to 7 times (Costinot and Rodriguez-Clare 2014). No published factor tolerance | Keep. The band tests the model against its own class's formula, which is the right test |
| Openness per class | [1/1.5, 1.5] | No published tolerance; data match | Keep |
| Border x10 | 0.5x to 2x ACR | Same as ACR-IO | Keep |
| US-China pass-through | [0.8, 1.2] | 0.995 (0.040) at the border (Amiti, Redding, Weinstein 2019); 0.92 to 0.98 (Cavallo et al. 2021); steel about 0.5 after a year; retail about 0.04 per unit of tariff | Keep, scored on border import prices of Chinese goods, not retail |
| US-China welfare | [-0.1%, -0.02%] of GDP | -0.04% with retaliation, "cannot reject" zero, no interval (Fajgelbaum et al. 2020); +0.003% (+$0.5bn) without retaliation; first wave +0.020%, fifth -0.031% (Ju et al. 2023); static -0.14%, dynamic -0.1% (Caliendo and Parro 2023). Components: consumers -0.27% of GDP, producers +$9.4bn, revenue +$34.3bn | **Not supported as a sign test.** The literature's range is about +0.02% to -0.14% and its central estimate is not distinguishable from zero. A band that excludes zero is narrower than the evidence. See recommendation R1 |
| PPML theta max/min | >= 3 | Disaggregated ratios 4 (Fontagne et al. 2022, section medians) to over 100 (Caliendo and Parro 2015) | Keep; loose but consistent with every source |
| Short-run elasticity | [0.5, 1.5], LR/SR >= 1.5 | Boehm, Levchenko, Pandalai-Nayar 2023: 0.26 (0.07) on impact, 0.76 (0.11) after one year, 2.12 (0.32) after ten | Keep, with the horizon fixed at one year after the tariff change (h = 1), which the band's centre matches; the impact value 0.26 is outside it |

## 3. Ex-post record of trade models

Sector-level predictions of the 1992 NAFTA models correlate with outcomes about zero (Kehoe 2005,
via Kehoe and Rossbach); GTAP on eight 2002 to 2015 agreements averages -0.00, Caliendo-Parro on
NAFTA -0.01, against 0.33 to 0.49 for the naive "least-traded products" rule (Kehoe, Pujolas,
Rossbach 2017). Aggregate import growth was underpredicted 2.6 to 20 times, Eaton-Kortum-style
models best (Fox, Shikher, Tsigas 2015). Adao, Costinot and Donaldson's test of Fajgelbaum et
al.'s model does not reject it at the preferred instrument (beta 1.55, s.e. 0.54) with a raw
prediction correlation near 0.1. None of the bands tests this; R3 adds it as a benchmark.

## Recommendations

- **R1 (#896; RFC, post-result; feeds RFC 0372).** US-China welfare: replace the sign-excluding band
  with the literature range [-0.14%, +0.02%] of GDP, and add the component test the literature
  does report: the US consumer loss and the tariff revenue each within 0.5x to 2x of Fajgelbaum et
  al. (-0.27% and +0.18% of GDP on their GDP base). The RFC states that the model (+0.0044%) was
  seen first and that the evidence is the literature dispersion; the component test is the
  stricter half. The shock already carries China's retaliation (7.6 points,
  `us-china-2018.shocks`), so the case is like for like with Fajgelbaum et al.'s headline. RFC
  0372's decomposition stays the first step: it says which term carries the gain, and this range
  says whether a small gain is outside the evidence (it is not).
- **R2 (#897; spec text, no band move).** Name the comparator of each band: H2 is PPML with fixed
  effects (Yotov et al. -0.84), pass-through is border prices of Chinese goods, the short-run
  elasticity is the one-year horizon of BLP-N. Each pins what the band measures.
- **R3 (#898; new benchmark, P9).** An ex-post trade-liberalisation benchmark: sector-level correlation
  of predicted against observed trade growth for China's WTO accession, pre-registered to beat the
  least-traded-products rule (Kehoe et al. 2017). It joins the natural-experiment table (#814).
- **R4 (no change).** Keep Brexit, signs, ACR-IO, openness, x10, theta spread and pass-through as
  fixed. The literature supports them, and the Brexit misses belong to RFC 0370.
- **R5 (scorer, no change).** Keep the pre-registered CRPS criterion; it is stricter than the ABM
  standard (DM parity with AR(1) and VAR(1)). Add the Poledna-lineage design (quarterly origins,
  1 to 12 quarters, 500 runs) as the reported comparison for Austria and Italy where BeforeIT.jl
  runs separately (P9 C1).

## Sources

Poledna et al. 2023, https://irihs.ihs.ac.at/id/eprint/6453/1/poledna-miess-et-al-2023-economic-forecasting-with-an-agent-based-model.pdf;
Hommes et al. 2025, https://pure.uva.nl/ws/files/267878999/1-s2.0-S0165188924001787-main.pdf;
Di Domenico et al. 2025, https://u-pad.unimc.it/bitstream/11393/353890/1/Ec%20Mod%202025.pdf;
Wiese et al. 2024, https://arxiv.org/pdf/2409.18760;
Glielmo et al. 2025 (BeforeIT.jl), https://arxiv.org/html/2502.13267v1;
Barde and van der Hoog 2017, https://www.kent.ac.uk/economics/repec/1712.pdf;
Gualdi et al. 2015, https://arxiv.org/pdf/1307.5319v2.pdf;
Bianchi et al. 2007, https://faculty.sites.iastate.edu/tesfatsi/archive/tesfatsi/EmpValidACE.BianchiEtAl.pdf;
Dosi et al. 2010, https://www.lem.sssup.it/WPLem/files/2008-21.pdf;
Dosi, Roventini, Russo 2019, https://www.lem.sssup.it/WPLem/files/2017-32.pdf;
Fagiolo et al. 2019, https://www.lem.sssup.it/WPLem/files/2017-23.pdf;
Axtell 2017, https://cmepr.gmu.edu/wp-content/uploads/2017/09/Firms-v3.pdf;
Pichler et al. 2022, https://pmc.ncbi.nlm.nih.gov/articles/PMC9472492;
Grazzini and Richiardi 2015, https://www.nuffield.ox.ac.uk/economics/Papers/2014/ABMestimation-ergodicv.18.pdf;
Platt 2020, https://ar5iv.labs.arxiv.org/html/1902.05938;
Disdier and Head (working paper), https://blogs.ubc.ca/khead/files/2016/07/meta.pdf;
Head and Mayer 2014, https://www.cepii.fr/PDF_PUB/wp/2013/wp2013-27.pdf;
Yotov et al. 2016, https://unctad.org/node/31558;
Dhingra et al. 2017, https://eprints.lse.ac.uk/83612/1/dp1478.pdf;
Mayer, Vicard, Zignago 2019, https://www.banque-france.fr/system/files/2023-05/wp673.pdf;
Felbermayr et al. 2022, https://link.springer.com/content/pdf/10.1007/s10290-021-00436-z.pdf;
Bloom et al. 2025, https://www.nber.org/papers/w34459;
Amiti, Redding, Weinstein 2019, https://www.princeton.edu/~reddings/papers/CEPR-DP13564.pdf;
Cavallo et al. 2021, https://www.nber.org/papers/w26396.pdf;
Fajgelbaum et al. 2020, https://www.nber.org/papers/w25638.pdf;
Caliendo and Parro 2023, https://economics.yale.edu/sites/default/files/2023-10/caliendo-parro-2023-lessons-from-us-china-trade-relations.pdf;
Ju et al. 2023, https://www.economics.utoronto.ca/public/workingPapers/tecipa-760.pdf;
Boehm, Levchenko, Pandalai-Nayar 2023, https://nber.org/system/files/working_papers/w27064/w27064.pdf;
Simonovska and Waugh 2014, https://www.nber.org/papers/w16796.pdf;
Caliendo and Parro 2015, https://www.nber.org/papers/w18508.pdf;
Fontagne et al. 2022, https://pmc.ncbi.nlm.nih.gov/articles/PMC9679656;
Arkolakis, Costinot, Rodriguez-Clare 2012, https://eml.berkeley.edu/~arodeml/Papers/ACR_2012_published.pdf;
Costinot and Rodriguez-Clare 2014, https://www.nber.org/papers/w18896.pdf;
Kehoe and Rossbach, https://www.dallasfed.org/-/media/Documents/research/pubs/nafta20/nafta20c1.pdf;
Kehoe, Pujolas, Rossbach 2017, https://www.minneapolisfed.org/research/sr/sr537.pdf;
Fox, Shikher, Tsigas 2015, https://www.gtap.agecon.purdue.edu/resources/res_download.asp?D_ID=7539;
Adao, Costinot, Donaldson 2022, https://economics.yale.edu/sites/default/files/2022-10/ACD.pdf.

Unverified: Santos Silva and Tenreyro 2006 table; Delli Gatti et al. 2011; Eurace handbook chapter;
Kehoe 2005 original (read through Kehoe and Rossbach).
