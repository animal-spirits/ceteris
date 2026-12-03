# Wage grid parameters: skill premium and sector switching (ADR 0105)

Study, 2026-12-03, for issue #733. Values for the skill CES (s, alpha) and the sector-switching
kernel (m, cost, omega) of ADR 0105, read from the sources listed at the end. Kernels read:
`crates/ceteris-econ/src/{skills.rs,sectors.rs,wagegrid.rs}`, `rfcs/0105-skill-groups-and-sector-switching-costs.md`,
`specs/pop/SPEC.md` (Branch C), `specs/econ/SPEC.md` P42.

Labels: **[read]** = number read in a source opened. **[derived]** = arithmetic shown here. **[estimate]** = a derived
number that rests on an assumption that cannot be checked here. The value iteration behind the ACM moments is
described in section 2; the scripts were scratch and are not kept, so the closed forms are given for re-derivation.

---

## 1. Skill premium in 2000 (tertiary over non-tertiary)

### Source opened

OECD, *Education at a Glance 2000*, indicator E5 "Earnings and educational attainment", **Table E5.1** (p. 297):
"Relative earnings of 25 to 64 and 30 to 44 year-olds with income from employment (ISCED 3/4 = 100) by level of
educational attainment and gender". Reference years 1995 to 1998, varying by country. Pages read at
https://www.fi.muni.cz/~zlatuska/VS/PagesFromOECD.pdf (pages from the 2000 edition, © OECD 2000).

- This is the closest OECD cross-section to 2000 that the study could open. The 2001 to 2003 editions are on oecd.org, which
  refused the fetch (robots). The ERIC copy of EAG 2002 (ED473773) has only the table of contents; there the table is
  A13.1, not A11.1.
- Measure [read]: pre-tax income from work. Annual for most countries; monthly for France, Spain and Switzerland. Covers
  everyone with employment income, so part-time workers are included. Earnings ratios therefore include
  hours-of-work differences, so they run a little above hourly-wage premia.

Rows for ages 25-64, men and women [read]. Columns: below upper secondary, tertiary type B, tertiary type A plus advanced
research. Upper secondary = 100.

| | below | 5B | 5A/6 |
|---|---|---|---|
| AUS 1997 | 79 | 103 | 136 |
| CAN 1997 | 82 | 107 | 151 |
| CZE 1998 | 68 | 150 | 180 |
| DNK 1997 | 85 | 115 | 140 |
| FIN 1996 | 97 | 121 | 186 |
| FRA 1998 | 84 | 126 | 169 |
| DEU 1997 | 81 | 108 | 163 |
| HUN 1998 | 68 | (in 5A) | 179 |
| IRL 1997 | 76 | 117 | 183 |
| ITA 1995 | 76 | (in 5A) | 156 |
| NLD 1996 | 84 | (in 5A) | 137 |
| NZL 1998 | 77 | (in 5A) | 148 |
| NOR 1997 | 85 | (in 5A) | 138 |
| PRT 1997 | 62 | 139 | 192 |
| ESP 1995 | 76 | 96 | 161 |
| SWE 1997 | 90 | (in 5A) | 129 |
| CHE 1998 | 74 | 137 | 162 |
| GBR 1998 | 64 | 125 | 168 |
| USA 1998 | 70 | 116 | 184 |

[derived] Means over the 19 countries: below upper secondary 77.8; 5A/6 161.2 (median 162).

Attainment weights [read]: OECD *EAG 2003*, as reproduced by ABS 4102.0 *Australian Social Trends 2004*, table
"Distribution of persons aged 25-64 years by level of educational attainment", 2001.
https://www.abs.gov.au/AUSSTATS/ABS@.NSF/2f762f95845417aeca25706c00834efa/4AD51A5B3AB75161CA256E9E0029A339
Shares in percent, in the order below upper secondary / upper secondary / tertiary B / tertiary A:

- AUS 41/30/10/19
- CAN 18/40/21/20
- FRA 36/41/11/12
- ITA 55/35/(in A)/10
- NZL 24/47/15/14
- SWE 19/49/15/17
- GBR 17/57/8/18
- USA 13/50/9/28
- Non-OECD rows: IDN 1999 77/18/2/3; MYS 1998 65/27/0/8

### Combining the low group: the weighting rule

Let `b` be the below-upper-secondary index, `U` = 100, `T` the tertiary index, and `s_b`, `s_u`, `s_B`, `s_A` the
attainment shares.

```
T        = (s_B * I_5B + s_A * I_5A) / (s_B + s_A)      (5B and 5A weighted by their attainment shares)
low      = (s_b * b + s_u * 100) / (s_b + s_u)          (headcount-weighted mean of the two low levels)
premium  = T / low
```

The low group is weighted by headcount (each level's share of the 25-64 population) because `WageGrid` and
`SkillCes::alpha_for_premium` take headcounts (`u64` workers per skill). A worker-share weighting would be better, but
EAG 2000 E5.1 gives no employment shares by level.

[derived] Results for the eight countries that have both tables. The years mix: earnings 1995-98, shares 2001.

| | T | low | premium T/low | T/U (tertiary over upper secondary only) |
|---|---|---|---|---|
| AUS | 124.6 | 87.9 | 1.42 | 1.25 |
| CAN | 128.5 | 94.4 | 1.36 | 1.29 |
| FRA | 148.4 | 92.5 | 1.60 | 1.48 |
| ITA | 156.0 | 85.3 | 1.83 | 1.56 |
| NZL | 148.0 | 92.2 | 1.61 | 1.48 |
| SWE | 129.0 | 97.2 | 1.33 | 1.29 |
| GBR | 154.8 | 91.7 | 1.69 | 1.55 |
| USA | 167.5 | 93.8 | 1.79 | 1.68 |

Median 1.60, mean 1.58, geometric mean 1.57.

### Recommended default

- **Premium default for high-income countries: 1.6** (w_h/w_l, headcount low group). This is the median of the eight
  premiums derived above from EAG 2000 Table E5.1 and the EAG 2003 attainment table. Lane: 1.33 to 1.83, the observed
  range.
- **Developing-country regional default (estimate): about 2.2.**
  - [read] World Bank blog on Montenegro and Patrinos, *Comparable estimates of returns to schooling around the world*
    (WPS 7020, 2014): average private returns per extra year are tertiary 15%, primary 11%, secondary 7.4%. Built from
    853 surveys in 142 economies, 1970 to 2014.
    https://blogs.worldbank.org/en/education/new-comparable-dataset-finds-investments-education-tertiary-particular-lead-higher
  - [estimate] Assume tertiary is 4 years beyond upper secondary: T/U = exp(0.15 × 4) = 1.82.
  - [estimate] Assume the low group is 70% below upper secondary, about 4 years short of upper secondary at 7.4% a year:
    b/U = exp(-0.296) = 0.744. Then low = 0.7 × 0.744 + 0.3 = 0.821, and the premium is 1.82 / 0.821 = 2.2.
  - These are survey-pooled Mincer slopes, not 2000-specific. The study could not open the paper itself: its WDS PDF link
    redirects to a search page.
- The RFC's named sources, ILOSTAT and SEDLAC, were not opened. The study makes no claims about them.

### A unit convention to settle before calibrating alpha

- P42 (econ SPEC, line 1500) sets `e_k` to: below secondary 1, secondary 1.4 to 1.6, tertiary 2.0 to 2.6.
- ADR 0105 says `e_k` weights levels *inside* the low group. If `L_l` is measured in efficiency units (`e_b = 1`), then
  `w_l` is the wage of a below-secondary worker. The matching target is T/b, not T/low. For the OECD mean that is
  161/78 ≈ 2.1 (5A/6 only), and for the US 167.5/70 = 2.4.
- If `L_l` is in heads, as `wagegrid.rs` does now, use T/low (1.6).
- Consistency check [derived]: the data's U/b is 100/77.8 = 1.29, below P42's secondary/below range of 1.4 to 1.6.
  P42's tertiary/secondary of about 2.3/1.5 = 1.53 matches E5.1's 5A/6 ratio of 1.61.
- Whichever convention is picked, `alpha_for_premium` must be fed supplies in the same units as the target.

### Per-country table with a usable licence

- **World Bank, Comparable Returns to Education Database**.
  - Licence **CC BY 4.0** [read on the catalog page]. 142 economies, 1970 to 2014, Excel (293 KB, updated
    2021-11-05). Not downloaded.
  - Catalog: https://datacatalog.worldbank.org/int/search/dataset/0059847/Comparable-Returns-to-Education
  - The catalog does not list its variables, so check whether returns by level (tertiary) are in the file before relying
    on it. To use it: pick each country's survey nearest to 2000, then convert returns to a premium as above.
- **OECD EAG relative-earnings tables**: per country, ~2000. The study did not verify their licence.

---

## 2. Sector switching: m, omega, cost from Artuc, Chaudhuri and McLaren (2010)

### Sources opened

- ACM, July 9, 2008 draft (AEA 2009 conference copy): https://aeaweb.org/conference/2009/retrieve.php?pdfid=366
- NBER WP 13465 (2007): https://www.nber.org/papers/w13465.pdf
- The study could not open the published AER text: aeaweb.org's PDF needs a login. The numbers below are the drafts'. **Check
  them against AER 100(3) Table 3 before they enter the register.**

[read] What the drafts give. Page numbers follow the WebFetch extraction and are approximate.

- **Data and model.**
  - US March CPS, men aged 25-64, full-time, 26+ weeks worked, 1975 to 2000 (p. 14-15). Six sectors: Agric/Mining,
    Construction, Manufacturing, Transport/Comm/Utilities, Trade, Other services incl. government.
  - Wages are normalised so that the average annual wage = 1 (Sec. 3).
  - The idiosyncratic shock is extreme value with variance π²ν²/6 (Sec. 2.3).
  - β = 0.97 is imposed, not estimated: it is "very poorly identified" (p. 18).
  - Estimating equation (9): `ln m_ij,t - ln m_ii,t = -((1-β)/ν) C + (β/ν)(w_j,t+1 - w_i,t+1) + β(ln m_ij,t+1 - ln m_jj,t+1) + μ`.
  - Steady state with equal wages (eq. 10): `m_ij = 1 / (exp(C/ν) + n - 1)`.
- **Annualisation (Sec. 5.2).** The March CPS is read as a 5-month window: K = 5, chosen to fit NLSY flows. The
  annualised matrix is m̃^(12/5).
- **Benchmark estimate, annualised flows**: 2008 draft Table 3 Panel IV; NBER Table 6 Panel II.
  - At β = 0.97: **ν = 1.884 (t = 3.846), C = 6.565 (t = 3.381)**, in units of average annual wage, "about six and a
    half times average annual wages" (NBER p. 24).
  - At β = 0.9: ν = 1.217 (t = 5.700), C = 4.703 (t = 5.626).
  - The unannualised levels give ν = 2.897 and C = 13.210.
- **Gross annual mobility, 1 - m_ii, annualised**: 2008 draft Table 4 (NBER Table 5). Raw March-CPS rates run from 2.8%
  to 7.1%.

| Agric/Min | Const | Manuf | Trans/Util | Trade | Services |
|---|---|---|---|---|---|
| 0.161 | 0.130 | 0.068 | 0.083 | 0.122 | 0.065 |

  [derived] Unweighted mean: 0.105.
- **Adjustment speed.** After a 30% fall in the manufacturing price, the manufacturing employment share goes from 25% to
  16%. The transition is "substantially complete within 8 years", with "95% of the reallocation" done in 8 years
  (p. 30, conclusion). That simulation has endogenous wages and perfect foresight.
- **No flow elasticity is reported.** The only wage coefficient is β/ν in eq. (9), and no number is given for it. The
  "elasticities" 0.88 (employment) and 0.38 (wage) are responses to the manufacturing price, not flow elasticities.

### Why a direct parameter mapping does not exist

- ACM workers respond to the present value of the wage gap, β(V_j − V_i)/ν. The kernel's workers respond to the
  current log wage gap, Δ/ω.
- So a static logit cannot match both of ACM's responses at once:
  - The response to a transitory gap: one year ahead, log-odds rise by β/ν = 0.515 per unit of annual wage [derived].
  - The response to a permanent gap.
- ν and C cannot simply be "moved to monthly" in units, so ADR 0105's wording overstates what is possible.

### The defensible mapping: match ACM's own model under fixed, permanent wages

- With wages fixed and permanent, ACM's values solve the Bellman equation
  `V_i = w_i + ν ln Σ_j exp((βV_j − C_ij)/ν)`. Employment is then a Markov chain with a constant annual matrix M.
- The kernel with fixed wages is a Markov chain with a constant monthly matrix K.
- The study makes K¹² match M on the two moments that govern a persistent shock:
  - **G**, the annual gross outflow rate. In a symmetric chain this also fixes the convergence eigenvalue, since
    1 − λ_A = 1 − n/(n−1)·G.
  - **ε**, the long-run semi-elasticity of relative employment, d ln(L_1/L_2), with respect to a permanent wage gap.
    Around w = 1 a gap of one annual-wage unit is one log point.

[derived] The study solved ACM's model numerically with symmetric sectors (value iteration, ν and C as above, β = 0.97):

| | G (annual gross) | ε (LR semi-elasticity) | PV gap per unit permanent wage gap | annual eigenvalue | half-life | 95% |
|---|---|---|---|---|---|---|
| n = 6 (ACM's sectors) | 0.133 | 5.13 | 5.42 | 0.8405 | 4.0 y | 17.2 y |
| n = 10 (Ceteris goods, same C, ν) | 0.216 | 3.45 | – | 0.760 | 2.5 y | 10.9 y |

- Check: eq. (10) gives `m_ij = 1/(e^(6.565/1.884) + 5) = 1/(32.61 + 5) = 0.0266`, so G = 5 × 0.0266 = 0.133. ✓
- The model-implied G of 0.133 is close to the data mean of 0.105 in ACM Table 4.
- Option value cuts the PV gap from 1/(1−β) = 33 to 5.4. That is why ε is about 5, not about 17.

**Identification in the kernel.** With fixed wages, only two things are identified: m·q (the gross flow) and ω (the
elasticity). That leaves one free normalisation, so the study gives two closed forms.

- **Normalisation A, ACM-like: m = 1** (everyone re-chooses each period, as in ACM).
  - With `q = e^(−c/ω) / (1 + (n−1)e^(−c/ω))` and monthly decay `λ_m = n q = 1 − (1 − λ_A)^(1/12)`:
    `cost/ω = ln((1 − (n−1)q)/q)` and `ω ≈ 2(1 − λ_m/2)/ε`.
  - This keeps ACM's exponential response to large gaps.
- **Normalisation B, Calvo: cost = 0**, `m = 1 − (1 − λ_A)^(1/12)`, `ω = 1/ε`.
  - Flows are capped at m, so the response to large gaps is weaker than ACM's.

Worked arithmetic for n = 6, benchmark:

- λ_A = 6/5 × 0.1329 = 0.1595
- λ_m = 1 − 0.8405^(1/12) = 0.01437
- B: m = 0.01437, ω = 1/5.133 = 0.195
- A: q = 0.01437/6 = 0.002396; cost/ω = ln(0.98802/0.002396) = 6.02; ω = 0.387 (numerical fit; 2/5.133 = 0.390);
  cost = 2.33
- Both normalisations reproduce G = 0.1329, ε = 5.133 and a half-life of 3.99 years exactly. Checked numerically on
  K¹².

### Recommended values (estimates, monthly, log-wage units)

| case | m | cost | omega | matches |
|---|---|---|---|---|
| **A, n = 10, ACM C and ν carried over (recommended)** | **1** | **3.48** | **0.574** | G = 0.216, ε = 3.45, half-life 2.5 y |
| A, n = 6 moments (G = 0.133, ε = 5.13) | 1 | 2.33 | 0.387 | ACM's six-sector economy |
| A, data-anchored (G = 0.105, ε = 5.13), n = 10 | 1 | 2.66 | 0.388 | ACM Table 4 mean flow |
| B, n = 10 | 0.0227 | 0 | 0.290 | same as row 1 |
| B, n = 6 | 0.0144 | 0 | 0.195 | same as row 2 |
| A, n = 10, β = 0.9 estimates (ν 1.217, C 4.703) | 1 | 2.44 | 0.381 | G = 0.159, ε = 5.21, half-life 3.6 y |

**Lanes.** One standard error on C or ν alone moves the results a lot:

- At n = 10, G runs from 0.075 to 0.44 and ε from 1.6 to 12.
- C and ν are estimated jointly, and their ratio C/ν is what the flows pin down. Their covariance isn't reported in what I
  opened.
- So use the β = 0.97 vs 0.9 pair and the model vs data-mean G as the lane, not independent ± s.e. on C and ν.

### Caveats for the ADR and the tests

1. **Transitory gaps.** The kernel over-reacts to short-lived wage gaps [estimate].
   - A one-month gap Δ moves ACM's log-odds by about 0.515/12 = 0.043 Δ.
   - In the kernel (A, n = 6) it moves them by 1/ω = 2.6 Δ for that month.
   - The effect on the stock that month is about 5× ACM's.
   - Feed the kernel smoothed "expected wages" (for example a 12-month EWMA), as the RFC's wording implies, not the
     current month's grid wage.
2. **The "8 years" moment includes endogenous wages.** With fixed wages, the kernel's half-life is the closed-form
   λ_m above. This is what `demand_shock_gap_closes_at_the_closed_form_logit_rate` should use.
   - [derived, linearised] With a sector labour-demand semi-elasticity η, the gap closes at about λ(1 + ε/η) instead of
     λ.
   - ACM's 17 years with fixed wages vs 8 years with endogenous wages implies ε/η ≈ 1.1 in their simulation [estimate].
3. **Wiring gap.** In `wagegrid.rs`, sector wages within a skill group differ only through each sector's skill mix,
   because the province wage is split by CES marginal products. No sector-specific demand shock reaches the switching
   kernel yet, so the China-shock test in ADR 0105 cannot produce sector incidence until sector wages come from sector
   labour demand.
4. **Pooled population.** ACM pooled all education levels of full-time men. They give no per-skill values, so both skill
   groups take the same (m, cost, ω).
5. **Annualisation.** The benchmark relies on ACM's K = 5 annualisation. The raw-flow estimate (C = 13.2, ν = 2.9) gives
   G = 0.050 and ε = 7.4 at n = 6 [derived].

### Sources actually opened

- ACM 2008 draft: https://aeaweb.org/conference/2009/retrieve.php?pdfid=366
- ACM NBER WP 13465: https://www.nber.org/papers/w13465.pdf
- AER landing page (citation only, text paywalled): http://www.aeaweb.org/articles.php?doi=10.1257/aer.100.3.1008
- OECD EAG 2000 Table E5.1 pages: https://www.fi.muni.cz/~zlatuska/VS/PagesFromOECD.pdf
- ABS 4102.0 (EAG 2003 attainment table): https://www.abs.gov.au/AUSSTATS/ABS@.NSF/2f762f95845417aeca25706c00834efa/4AD51A5B3AB75161CA256E9E0029A339
- World Bank blog (Montenegro and Patrinos): https://blogs.worldbank.org/en/education/new-comparable-dataset-finds-investments-education-tertiary-particular-lead-higher
- World Bank data catalog: https://datacatalog.worldbank.org/int/search/dataset/0059847/Comparable-Returns-to-Education
- ERIC EAG 2002 (contents only): https://files.eric.ed.gov/fulltext/ED473773.pdf
