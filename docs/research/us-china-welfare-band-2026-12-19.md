# The US-China 2018 welfare band: what the literature measures, per unit of the shock

Date: 2026-12-19. Issue #896; RFC 0372 (ADR 0416); study S1
(`comparable-model-benchmarks-2026-12-01.md`, recommendation R1). Post-result: the model's value
(USA +0.0044% of income, #684 fit; +0.0035% on the CI pack) was seen before this study.

## Question

The RFC 0350 band for US welfare in the US-China 2018 case is [-0.1%, -0.02%] of GDP, built on
Fajgelbaum et al. (2020). S1 found that the literature does not settle the sign, and the #896
comment of 2026-12-02 found that the band's source shock is several times the model's. What
band does the evidence support for the model's case, and in what unit?

## The case and its sources are different sizes

The model's case (`us-china-2018.shocks`) raises the US tariff on all imports from China by 6.1
points and China's on all US exports by 7.6, at 2000 exposure: US imports from China are 0.41% of
US income on the CI pack (`us-china-welfare-sign-2026-11-30.md`; the full pack's share is not
read here). Its Harberger scale H, imports from China over income times the tariff change, is
0.0041 x 0.061 = 2.5e-4 of income on the CI pack.

Each source's own H, from the figures in each paper (read 2026-12-19; quotes checked against the
text unless marked):

| Source | Shock | Covered imports | Tariff change | H |
|---|---|---|---|---|
| Fajgelbaum et al. 2020 (NBER WP 25638, rev. Oct 2019, p. 1, p. 5) | all 2018 US tariffs, all partners, with retaliation | $303bn, 12.7% of US imports; China about $247bn | 2.6% to 16.6% (14.0 points) | $42.4bn |
| Ju, Ma, Wang, Zhu 2023 (Toronto WP 760, p. 8, Table 6 p. 33) | wave 1: the Section 301 lists of July and August 2018 and China's retaliation | 818 + 284 lines; $34bn + $16bn (USTR releases of 15 June and 7 August 2018) | +25 points | $12.5bn, about 0.061% of GDP at 2018 GDP of about $20.5tn (estimate: the paper's GDP base was not read) |

Fajgelbaum et al.'s percentages are on a 2016 annual basis (p. 20); the ratios below are in
dollars and need no GDP.

## What each source says, per unit of H

| Source | US aggregate welfare | Per H |
|---|---|---|
| Fajgelbaum et al., with retaliation | -$7.2bn, -0.04% of GDP; zero not rejected (p. 2) | -0.17 |
| Fajgelbaum et al., without retaliation | +$0.5bn, not significant (pp. 2-3) | +0.012 |
| Ju et al., wave 1 with retaliation, no subsidy | +0.018% | +0.30 (estimate, GDP base) |
| Ju et al., wave 1 with retaliation, China's MIC 2025 subsidy | +0.020% | +0.33 (estimate) |
| Ju et al., wave 5 with retaliation | -0.031% to -0.050% | not normalised: coverage not stated |
| Caliendo and Parro 2023 (Annual Review 15:513-547) | dynamic -0.1%, real income about -0.14% | not used: read from a summary only, coverage not stated |

Components, Fajgelbaum et al. (p. 2, p. 20): buyers of imports lose $51bn (0.27% of GDP; $50.8bn
on p. 20), domestic producers gain $9.4bn (0.05%), and tariff revenue is the balance, $34.4bn
(by the identity -7.2 = -51 + 9.4 + R; the paper's own $34.3bn, 0.18%, is on a page not read).
Per H: buyer loss 1.20, revenue 0.81.

## Findings

1. A band in percent of GDP taken from Fajgelbaum et al. compares the model's shock with one about
   nine times its H as a share of income (2.5e-4 against $42.4bn over 2016 GDP of about $18.7tn,
   2.3e-3; the GDP level is an estimate), so a model that matched them per unit of H would sit
   near a ninth of the band's centre, outside the band. Per unit of H the comparison is like
   for like in size; the #896 comment's arithmetic (the model's components at 0.2x to 0.35x of
   Fajgelbaum's) is this effect.
2. The two like-for-like points with retaliation disagree in sign: -0.17 (Fajgelbaum et al., a
   short-run measured loss with complete pass-through) and +0.30 (Ju et al.'s wave 1, a
   quantitative general-equilibrium model whose terms-of-trade gain the US keeps). The China-only
   wave of Ju et al. is the closer object to the model's case, and the model's long-run steady
   state is closer to a GE evaluation than to a one-year reduced form (ADR 0416's horizon reading).
3. The model reads +0.14 per H on the CI pack (+3.55e-5 over 2.5e-4), inside the hull of the two
   points and of the same sign as the GE point. The full-pack value per H needs the full pack's
   import share, which is owner-side.
4. The component test S1 proposed (each within 0.5x to 2x of Fajgelbaum et al.'s dollar shares)
   fails by construction at 2000 exposure (finding 1). Per H it does not: at the model's 0.94
   pass-through the buyer loss is about 0.94 x ln 1.061 / 0.061 = 0.91 per H, inside 0.5x to 2x of
   1.20; revenue per H depends on how far imports from China fall and is the half that the
   aggregate sign test cannot see.
5. A sign test is not supported: the evidence includes both signs, no paper gives an interval for
   the aggregate, and Fajgelbaum et al. cannot reject zero.

## Consequence

Score the case per unit of its own H: US welfare in the hull of the like-for-like points,
[-0.17, +0.30], with the buyer loss and the tariff revenue on imports from China each within 0.5x
to 2x of Fajgelbaum et al.'s 1.20 and 0.81, so the band keeps a test the model can fail. The
all-partner shock of ADR 0416 D2 is then not needed for this band. Measuring H, the components
and the verdict on the full pack is owner-side.

## Sources

Fajgelbaum, Goldberg, Kennedy, Khandelwal 2020, https://www.nber.org/papers/w25638.pdf;
Ju, Ma, Wang, Zhu 2023, https://www.economics.utoronto.ca/public/workingPapers/tecipa-760.pdf;
Caliendo and Parro 2023, https://economics.yale.edu/sites/default/files/2023-10/caliendo-parro-2023-lessons-from-us-china-trade-relations.pdf;
USTR, 15 June 2018, https://ustr.gov/about-us/policy-offices/press-office/press-releases/2018/june/ustr-issues-tariffs-chinese-products;
USTR, 7 August 2018, https://ustr.gov/about-us/policy-offices/press-office/press-releases/2018/august/ustr-finalizes-second-tranche.

Unverified: Fajgelbaum et al.'s Table I partner split and the $34.3bn revenue page; Caliendo and
Parro's figures and coverage; Ju et al.'s GDP base. None of the bounds rests on Caliendo and
Parro; the upper bound rests on the GDP estimate for Ju et al.
