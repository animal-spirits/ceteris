# RFC 0729. Border costs by country

Status: proposed
Date: 2027-01-02
Design sections: 5.4, 8.3, 15.2, 17.1 (P05); amends ADR 0092
Release: 1.0, P4 (#2213)

## Summary

The border cost of a good (P05) is fitted so that the whole world buys as much of its class abroad as in ICIO 2000. Nobody looked at single countries. On the CI pack every one of the 24 smaller European countries buys less at home than in ICIO, Estonia 3% of its goods against 60%, and the United States more, 87% against 81%. This RFC proposes a second factor on what each country sells abroad, that falls with the country's size. Its one slope is fitted to the share of goods that the countries buy at home.

**Whether the full pack has the gap is not known yet.** `scripts/trade_report.sh` prints it there, and the rule is fixed here before it is read. The gap counts if more than a quarter of the ICIO countries buy more than 1.5 times, or less than 1/1.5 of, the share abroad that they buy in ICIO, which is the band that RFC 0350 has for openness by class. On the CI pack it is 20 of 32. If the full pack has no gap, nothing here is built and the CI pack gets its own fit (RFC 0490).

## Evidence

- The smaller the country, the larger the gap: on the CI pack the country factor that closes it falls by 0.14 for each log unit of GDP (correlation -0.95 over 32 countries).
- It is a known fault of models of this kind. In the standard model the import share falls with a country's size almost twice as steeply as in the data. Costs inside countries take a third off that and leave the rest (Ramondo, Rodríguez-Clare and Saborío-Rodríguez 2016). This model has costs inside countries already, by its provinces.
- A country factor can sit on what a country sells or on what it buys. Both fit trade flows equally well, and prices tell them apart: with the factor on the buyer's side poor countries would pay far more for traded goods than rich ones, an elasticity of -0.29 to income, and they don't (0.15 in the data, -0.04 with the factor on the seller's side; Waugh 2009).

Trials on the CI pack, 240 months without the shock. Each was fitted to each country's total share bought at home and to nothing else. The class costs (P05) stayed as they are. The last three columns were held out:

| | Countries outside the band, of 32 | Home share by country and good, mean gap in log odds | From whom a country buys, mean log gap weighted by trade | Each country's share of world exports, mean log gap |
|---|---|---|---|---|
| Today | 20 | 1.88 | 0.57 | 0.69 |
| A factor for each country, buyer's side, fit stopped early | 3 | 1.02 | 0.46 | 0.42 |
| The same, seller's side | 2 | 1.07 | 0.41 | 0.26 |
| The same, half each | 0 | 1.03 | 0.53 | 0.29 |
| Seller's side, fit run on until it settles | 0 | 1.43 | 0.41 | 0.48 to 0.56 |
| Seller's side, one line through log GDP, slope 0.14 | 4 | 1.12 | 0.49 | 0.27 |
| slope 0.20 | 2 | 1.50 | 0.49 | 0.37 |
| slope 0.28 | 5 | 1.89 | 0.52 | 0.69 |
| slope 0.17, no factor below 1 | 2 | 1.38 | 0.54 | 0.30 |

The seller's side comes nearest on flows, as it does on prices in Waugh's.

**An exact fit for each country asks too much of one number.** From two starts far apart (every factor at 1, and factors drawn between 0.74 and 2.7) 26 of the 32 countries end at the same factor to 1%, so for them the solution is the same. The other six don't settle. Estonia and Malta go to 13 to 24 times the border cost, and the United States and the rest of the world go to a fifth and a tenth of it, and the United States stays short of its imports all the same. The closer the fit gets to the totals, the worse it does on exports, from 0.26 to 0.56.

**One line by size does as much with one number.** It brings 28 to 30 of the 32 countries into the band, and keeps most of the gain on what it wasn't fitted to.

## Decisions

### D1. On whose side?

- A. The seller's: a factor on every crossing out of a country.
- B. The buyer's.
- C. Half each.

Recommendation: A, by the held-out flows above and by Waugh's prices.

### D2. One factor for each country, or one line?

- A. A factor for each country, fitted exactly. 32 numbers on the CI pack, 81 on the full one.
- B. One line: ln f of a country = -b (ln GDP - c), with one slope b for the world. GDP is that of 2000 in US dollars at market rates, the column `gdp` of `econ_countries`. b is the slope with the smallest mean gap in log odds between the ICIO countries' shares bought at home and ICIO's. c isn't fitted: it puts the mean of ln f at 0, weighted by each country's exports of goods in 2000 (BACI), so that the average crossing costs what the class says. In the trials it was -0.03 to -0.07, weighted by ICIO's exports. Each country's own gap to the line is reported.
- C. A factor for each country and class of goods. It fits them all and leaves only flows to test.

Recommendation: B. It is a change from the first draft, which had A. A has no settled solution for six countries, and does worse on what it wasn't fitted to. On the CI pack the slope of B comes out near 0.17 to 0.20.

### D3. What about countries that ICIO doesn't have?

The small ICIO edition has 81 economies (RFC 0273) and the full pack over 200 countries.

- A. The same line.
- B. No factor. Small countries without data would then trade as freely as today, beside neighbours that don't.

Recommendation: A. Most countries without ICIO data are smaller than all that have it, so leaving one country out at a time only tests the middle of the line. Limit 4 therefore also leaves out the smallest quarter of the ICIO countries together.

### D4. What happens to P05?

The class costs are fitted again at every slope that is tried, so that the world's share of each class still meets ICIO. They can't make up for where the line stands in two places: classes at zero cost already (fuels and mining), and pairs at the floor of D5. That is why D2 fixes its level beforehand.

One fit of the class costs takes about ten minutes on the full pack (RFC 0688). Eight slopes take about an hour and a half on the Mac. The fits of limit 4 with countries left out read the same eight runs: the class costs stay those of all countries, and only the choice of the slope leaves the country out. They cost nothing more.

### D5. What keeps a border cost at 1 or more?

A large seller needs cheaper borders than the class cost gives, and no border can cost less than nothing. What country a pays to sell good g abroad is max(1, (1 + nu of g's class) x f of a), where 1 is no cost at all.

The code has a weaker floor today: a crossing with its transport can't cost less than nothing (ADR 0551). The trials ran with that one, and it stopped 3.8% of the crossings of a good. This decision is stricter, since a factor should lower a border and not the freight.

With the line, only the largest sellers can reach the bound: fuels and mining from the United States and the rest of the world, whose class cost is zero already, and with a steep slope the goods whose class costs 31%. In the last row of the table no factor at all may fall below 1. That is stricter still, and the United States and the rest of the world are then the two outside the band, both buying too little abroad. The report names every pair of a seller and a good at the bound.

### D6. Is it size or income?

Waugh's export costs are high for poor countries, and a line by total GDP gives a large poor one, like India, Indonesia or Nigeria, a low cost. The CI pack is mostly Europe and can't tell the two apart.

On the full pack, what each ICIO country's share is still off by at the fitted slope, in log odds, is set against log GDP per head. If that slope is more than two standard errors (robust to unequal variance) from zero, the line is not built, and the question goes back to an RFC with the figures. No second number gets added on the spot.

## Limits, fixed before the full pack is read

1. Without the switch nothing moves.
2. With it, at most a quarter of the ICIO countries are outside the band of 1/1.5 to 1.5 on the share that they buy abroad, and the world's share of each class is as now. A country with every good at the bound (D5) counts as outside. A class that is at zero cost today (ADR 0092) stays exempt.
3. On the full pack each of the three held-out figures of the table is lower than today for the ICIO countries. The countries outside ICIO, where the line only extends, are reported apart against BACI 2000: from whom they buy, and their share of world exports. BACI has no purchases at home, so their imports over GDP stand in for the third. For them too none may be higher than today.
4. Left out of the choice of the slope one at a time, no ICIO country moves it by a tenth or more, and at least three in four are nearer to their share than today. With the smallest quarter left out together, at least three in four of those are nearer too.
5. Over eight slopes from 0 to 0.5 the mean gap falls and then rises, with one lowest point, and the slope is read between its neighbours by a parabola. At that slope the class costs come out within 0.001 from a start at zero and from a start at today's.
6. What is left over has no clear slope against GDP per head (D6).
7. Every line of RFC 0350 that holds today still holds:

| Line | Band | Full pack, 2027-01-01, commit 08fc2cc93 |
|---|---|---|
| Distance elasticity | -1.1 to -0.7 | -0.726 |
| Hard Brexit, welfare of the United Kingdom | -4% to -1.33% | -1.546% |
| Soft Brexit | -2% to -0.67% | -0.796% |
| Borders a tenth dearer, EU27 and Japan | below 0 | -2.134% and -0.503% |
| The same against the gains formula | none of the wrong sign, median 0.8 to 1.25, correlation from 0.9 | 0, 1.214, 0.984 |
| Openness by class over ICIO's | 1/1.5 to 1.5 | 0.988 to 1.087 |
| Spread of theta across classes | from 3 | 5.811 |

Distance, soft Brexit and the median of the formula are near an edge of their bands, so these three are the likeliest to break.

Reported before and after, and deciding nothing: the nightly border check, jobs behind dear borders, borders ten times as dear, and the US-China case. In trials on the CI pack the nightly check didn't move with the buyer's side (0.939 of output in month 120, with it and without). Borders ten times as dear stay where they were against the gains formula: with the line at slope 0.17 the middle country loses 3.4 times what the formula says, and 3.3 times without it, both with savings on and read in month 600 (RFC 0730). A factor for each country made it 6.3.

It moves the calibration, epsilon with it, and every stored result on a pack. So it is off by default, and stored results move only with the owner's approval.

## References

- Ramondo, N., Rodríguez-Clare, A. and Saborío-Rodríguez, M. (2016). Trade, domestic frictions, and scale effects. American Economic Review 106(10), 3159 to 3184. https://andres.econ.berkeley.edu/papers/Ramondo-Rodriguez-Clare-RRS-AER-2016.pdf
- Waugh, M. (2009). International trade and income differences. Federal Reserve Bank of Minneapolis staff report 435. https://www.waugheconomics.com/uploads/2/2/5/6/22563786/sr435_itid.pdf
