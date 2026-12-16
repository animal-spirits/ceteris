# Class real wages for the settlement logit

Status: study, for decision. Date: 2026-12-13. Issue #1325 (P5a; specs/pop/SPEC.md D3, ADR
0074, system 229). Feeds RFC 0478. No code was built or run for this study.

Markers: [V] the figure was read on the source page or PDF for this study; [R] recalled and not
checked here. Every figure about the model's response is labelled an estimate.

## Question

System 229 passes each province's single wage to all three classes (rural, town, city), so
`log w` cancels in the class logit and no wage moves a class (#1325; coupling register row 16
is inert). What class wage should the logit read, from what source, and how does it interact
with the agglomeration term `A_c log(N_c + 1)` and congestion (P167)?

## What the run has

1. `Settlement::utility` is `log w[p, c] + A_c log(N + 1) - P167 N / H`; the class logit moves
   a share `mu_move` of each class each month with moving cost `m[o, d]`.
2. The province wage `w` is per effective labour unit in the numeraire. The wage grid (225)
   splits it over sectors and skills, but sector wages differ only by skill mix, so the grid
   carries no agricultural productivity gap.
3. No class sector mix, class price level or class income exists. The pack reads GDP per
   capita in current USD near 2000 (WDI NY.GDP.MKTP.CD over SP.POP.TOTL, ADB KIDB where WDI has
   none; `ceteris-pack` `read/icio.rs`) and the Kummu GDP PPP grid, which is uniform inside each
   admin unit by construction [V], so neither gives a gap between classes.
4. `price_levels` gives each country's consumer price level each tick.

## Literature

**Raw gaps are large; the causal real premium is a quarter to a half of them.**

- Young (2013, QJE 128(4)): the urban-rural gap is 40% of within-country inequality in 65 DHS
  countries, and sorting by skill accounts for it [V, abstract].
- Gollin, Lagakos and Waugh (2014, QJE): the non-agricultural to agricultural value added per
  worker ratio has median 2.6 raw and 1.9 after hours and human capital; cost of living does
  not close it [V, NBER WP 19628, Tables 1 and 3]. This is a sector gap, not a place gap.
- Hicks, Kleemans, Li and Miguel (NBER WP 23253; JEEA 2021 [R]): urban-rural gaps of 54 log
  points (Indonesia) and 86 (Kenya) fall to about 0.2 and 16.5 with individual fixed effects
  [V, Table 6].
- Lagakos, Marshall, Mobarak, Vernot and Waugh (NBER WP 26868): cross-sectional consumption gaps
  0.41 to 0.74 in six countries; movers gain 0.17 to 0.34, 0.23 on average; Bryan, Chowdhury and
  Mobarak's experimental LATE in Bangladesh is 0.36 against an observational 0.09 [V, Tables 3
  and 7].
- Gollin, Kirchberger and Lagakos (2021, JUE 121, 103301): urban amenities in 20 African
  countries are at least as good as rural ones, so urban premia are not compensation for worse
  amenities [V].

**The one source on the Degree of Urbanisation classes.** Nakamura, Combes, Moellerherm,
Robert, Roberts, Stewart and Yakubenko (2023, World Bank PRWP 10620), 16 Sub-Saharan African
countries around 2015, log per capita consumption relative to rural [V, Table 5]:

| Specification | City (urban centre) | Town (urban cluster) |
| --- | --- | --- |
| Nominal, no controls | 0.809 | 0.203 |
| Spatially deflated, no controls | 0.659 | 0.146 |
| Deflated, demographic and education controls | 0.405 | 0.068 |
| Deflated, plus employment controls | 0.296 | 0.028 |

The town premium is about one sixth of the city premium. The implied cost-of-living gap is 0.15
log points for cities and 0.06 for towns, housing included.

**Income gradient.** Ananian and Dellaferrera (ILO Working Paper 107), 58 countries, 2019 or
latest year, national urban definitions, nominal hourly wages: rural employees earn 24% less;
the gap left after education, experience and occupation is 23 points in low-income countries,
11 in middle-income and 7 in high-income [V]. Jordan, Palestine and Yemen have negative gaps
[V]; country values are in an image only.

**Rich countries.** Combes, Duranton, Gobillon and Roux (2010): wage-density elasticity 0.051
raw, 0.02 preferred after sorting and instruments [V]. De la Roca and Puga (2017, REStud
84(1)): Madrid pays 52% more than rural Spain raw; city-size elasticity 0.048 pooled, 0.025 with
fixed effects, 0.049 medium-term with learning [V]. A city premium of 0.05 to 0.10 after sorting
is the range these give [estimate].

## Double counting with A_c

With a class wage `w_c` that rises in class size, utility has a size elasticity of the wage
term plus `A_c`. If `A_c` is fitted to class shares while the wage term cancels (today), it
absorbs the productivity effect, and adding a wage premium counts it twice. Quantitative
spatial models separate the two with different data: wages identify productivity and the
population that real wages leave unexplained identifies amenities (Allen and Arkolakis 2014,
QJE; Ahlfeldt, Redding, Sturm and Wolf 2015, Econometrica; Redding and Rossi-Hansberg 2017
[R]). So the premium must be fixed from wage data before `A_c` and P167 are fitted, and `A_c`
then reads as the amenity residual. `A_c` is not yet fitted (it is zero in `Settlement::new`),
so nothing calibrated today has to move.

## Data for 2000

| Source | Use | Licence |
| --- | --- | --- |
| Nakamura et al. (2023), Table 5 | Low-income class anchors | Published estimates, cited |
| ILO WP 107 | Gradient by income group | Published, cited |
| Eurostat ilc_di17 | Check: mean income by class in 34 European countries from 2003, PPS | Eurostat reuse policy [R] |
| GHS-SMOD 2000 | Class shares (target, not premium) | CC BY 4.0 [R] |
| DHS, IPUMS, LIS, Global Data Lab | Offline estimation only | Not redistributable |

No open dataset gives class wages for every country in 2000, so the premium is a parametric
function of income, shipped as a coefficient table with its citations.

## Options for the class wage

1. A real premium per class by national income, from the literature above.
2. Class wages from the model's sector wages weighted by each class's sector mix. Needs class
   sector mix in 2000, which exists only in microdata that cannot ship, and the grid's sector
   wages carry no agricultural gap (point 2 above), so the result would not be the gap the
   literature measures.
3. Drop the wage term from the class logit (issue option 2). Urbanization then has no economic
   driver, and the 2000 to 2020 urbanization targets (ADR 0611, V9) are met by a free `A_c`.

Option 1 is the only one with data behind it for every country.

## Which premium

Model persons in a province are homogeneous within a class, so the premium the logit reads is
the gain a mover gets, not the cross-sectional gap that includes sorting. Nakamura et al.'s
deflated estimate with demographic and education controls (city 0.405, town 0.068) matches
that: it removes sorting on observables but keeps the sector change through which migration
pays. The city value is close to Bryan et al.'s experimental 0.36; Lagakos et al.'s mover gain
(0.23) averages towns and cities, so it lies between the two class values. Employment controls would remove that sector channel, so that column is not
used. The premium is real, so the logit needs no class price level; a nominal class wage would
need the 0.15 and 0.06 price gaps, which only matter once another system reads class incomes.

## Form over income

The ILO gaps fall with income, 23, 11 and 7 points. Scaling the low-income anchors by 11/23
and 7/23 gives city 0.405, 0.194, 0.123 and town 0.068, 0.033, 0.021 [estimate]. The ILO gaps
are nominal, so this assumes the price gap falls in the same proportion. The high-income city
value, 0.123, sits above the 0.05 to 0.10 that the rich-country fixed-effects work gives; the
RFC records it as a known tension for the P9 calibration report rather than mixing two sources
into one curve.

Income groups are the World Bank's for fiscal 2021, from 2019 GNI per capita (Atlas): low up to
1,035 USD, high above 12,535 [R]. Anchors at ln 1,035, ln 12,535 and their geometric midpoint
3,602 (a convention), interpolated linearly in ln y and flat outside, avoid extrapolating a line
past the data. Income y is the pack's GDP per capita in current USD near 2000 (point 3), raised
to 2019 dollars by the US CPI-U ratio 255.657 / 172.2 = 1.4847 [R], times the country's real
wage index (person-weighted province wage over the country price level) divided by its tick-0
value. The
province wage level still cancels inside a province, which is right: a raise common to every
class should not move people between them. The economy reaches 229 through y, so coupling row
16 becomes live, with a negative sign: richer countries have smaller premia.

## Calibration

The premium is a literature row, fixed before any fit (development law, Right gate). Then
`A_c`, P167 and the moving costs are fitted to two targets: the 2000 class shares from GHS-SMOD
and rural-to-urban flows consistent with Young's one in four or five lifetime movers. Countries
with their own negative evidence (Jordan, Palestine, Yemen) get the common gradient until a
per-country table exists; that is a marked shortcut.

## Estimates of the effect

At low income a city premium of 0.405 against a logit dispersion of 1 puts the city's choice
weight up by a factor of about 1.5 before congestion [estimate]. Whether the 2000 to 2010
urbanization of ADR 0611 is matched depends on the fit of `A_c` and P167, which waits on the
GHSL class split in the pack (#949).
