# Capital by asset class: which classes, how long they take to build and how fast they wear out

Date: 2026-12-11. Issue #534 (second of the two steps decided on #1094). Feeds RFC 0450.

## Question

RFC 0449 made the capital pipeline buy its goods, with one schedule for every enterprise's whole
investment bundle. ADR 0204 asks for capital by asset class, each with its own time to build and
depreciation, and sizes the memory for "two staged groups (structures, equipment)". Before
`section.capital` is switched on from a run, three questions need an answer: which classes the ten
goods can support, what stages, mean time to build and depreciation each class takes, and whether
the switch moves the full model's data state when it is on.

## Literature

Time to build differs by asset. Koeva (2000, "The Facts about Time-to-Build", IMF Working Paper
00/138) finds from plant-level project data that "average construction lead time for new plants
is around two years", counted from the announcement. Del Boca, Galeotti, Himmelberg and Rota
(2008, JEEA 6(4), 864-889), on Italian firm panels, find time-to-build effects of two to three
years for structures and none beyond one year for equipment. Kydland and Prescott (1982,
Econometrica 50(6)) set four quarters for the whole stock, the average of the two. A linear chain
of k stages with mean time T gives an Erlang completion time with coefficient of variation
1/sqrt(k); three stages for structures give the hump-shaped spending profile of a construction
project, and one stage for equipment gives the short, front-loaded delivery the firm data show.

Depreciation differs more. Penn World Table 8 (Inklaar and Timmer 2013, Table C1) uses 2% a year
for structures, 18.9% for transport equipment, 31.5% for computers and software, 11.5% for
communication equipment and 12.6% for other machinery. Inklaar, Woltjer and Gallardo Albarran
(2019, International Productivity Monitor 36) summarize PWT 9.1's rates as "2% for structures and
15% for machinery, equipment and other assets". Both fall inside the 1 to 35% range ADR 0204 set
for register P10.

Permits add a lag before construction starts. ADR 0204 maps it from the World Bank's Doing
Business "Dealing with construction permits" days (2004 to 2019), which the pack does not hold.

## Which classes the goods support

Of the ten goods, only Construction (good 8, ICIO F) is a structure; every other good that
carries GFCF (machinery, electronics and vehicles; chemicals and metals; light manufacturing;
services such as software and R&D; agriculture for cultivated assets) is equipment or other
assets in PWT's split. Transport equipment and ICT sit inside goods 6 and 9 with the rest of
machinery and services, so a third class would need GFCF by asset per country, which the pack
does not hold. Two classes, structures as the Construction good and equipment as the rest, are
what the data separate, and they match the memory ADR 0204 sized. Because the classes' goods are
disjoint, each class fills from its own goods: a construction shortage slows structures only.

Each enterprise's order is split over the classes by the cost of each class's goods in its mix at
switch-on buyer prices, and each class's mix is rescaled so a unit of that class costs a unit of
money, as RFC 0449's mix did for the whole order. The sum of the classes' orders is the order
RFC 0449 set, so nominal demand at switch-on is unchanged. Production reads the sum of the classes'
stocks.

## Parameters

| Class | Goods | Stages k | Mean time T | Depreciation | Permit lag |
| --- | --- | --- | --- | --- | --- |
| Structures | Construction | 3 | 24 months | 2% a year | 0 (shortcut) |
| Equipment | every other good | 1 | 6 months | 15% a year | 0 |

T for structures is Koeva's two years, the low end of Del Boca et al.'s two to three, counted from
the announcement, so it includes the permit time a separate lag would add; the lag is therefore 0
until the Doing Business mapping exists (#1186), and the lead time is not double counted. T for
equipment is the midpoint of the zero-to-one-year window Del Boca et al. find; it is an estimate
inside that window, not a measured value. Depreciation is PWT's two-class split; the monthly
retention factors are 0.98^(1/12) and 0.85^(1/12), so twelve months compound exactly to the annual
rates, and the monthly depreciation rates are one minus these, about 0.1682% and 1.3452%.

## Measurement

Calibrated CI pack, `section.capital` on against off, same seed, 120 monthly ticks
(`capital_drift_is_measured`, run by hand). Ratios on to off:

| Tick | Real output | Sum of posted prices | K / K0 |
| --- | --- | --- | --- |
| 1 | 1.00000 | 1.00877 | 0.99950 |
| 2 | 1.00783 | 1.01188 | 0.99959 |
| 3 | 1.00774 | 1.01390 | 0.99967 |
| 12 | 1.00080 | 1.02154 | 0.99996 |
| 24 | 0.99873 | 1.02603 | 1.00002 |
| 36 | 0.99757 | 1.02874 | 1.00003 |
| 48 | 0.99747 | 1.02873 | 1.00002 |
| 60 | 0.99797 | 1.02609 | 1.00002 |
| 72 | 0.99847 | 1.02293 | 1.00002 |
| 84 | 0.99866 | 1.02150 | 1.00001 |
| 96 | 0.99846 | 1.02237 | 1.00001 |
| 108 | 0.99813 | 1.02428 | 1.00001 |
| 120 | 0.99793 | 1.02536 | 1.00001 |

Over ten years sampled real output stays within 0.9975 to 1.0078 of the switch off (the largest gap
+0.78% at tick 2, within 0.26% from tick 24) and the sum of posted prices within +2.9%; at the
sampled ticks the capital stock stays within 0.05% of its switch-on level. The first months' rise in
prices and output is most likely the enterprises' input orders replacing the pops' investment purchases at
the same nominal size but at province buyer prices (not decomposed); it settles inside two years. The data state
stays close to a fixed point, as ADR 0204 asks of the 2000 pipeline.

## Recommendation

Two classes, structures (the Construction good; k 3, T 24 months, 2% a year) and equipment (every
other good; k 1, T 6 months, 15% a year), with no permit lag until the Doing Business table is in
the pack (#1186). Split each order by class cost, fill each class from its own goods, and let
production read the summed stock. `section.capital` switches both on at tick 0 and refuses a
world with no Construction good or no investment demand.
