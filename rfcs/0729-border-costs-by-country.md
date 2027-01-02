# RFC 0729. Border costs by country

Status: proposed
Date: 2027-01-02
Design sections: 5.4, 8.3, 15.2, 17.1 (P05); amends ADR 0092
Release: 1.0, P4 (#2213)

## Summary

The border cost of a good (P05) is fitted so that the whole world buys as much of its class abroad as in ICIO 2000. Nobody looked at single countries. On the CI pack every one of the 24 smaller European countries buys less at home than in ICIO, Estonia 3% of its goods against 60%, and the United States more, 87% against 81%. This RFC proposes a second factor on the border cost, one for each country, fitted to the share of goods that each country buys at home.

**Whether the full pack has the gap is not known yet.** `scripts/trade_report.sh` prints it there. If it hasn't, this RFC falls back to the CI pack's own fit (RFC 0490).

## Evidence

- The smaller the country, the larger the gap: on the CI pack the country factor that closes it falls by 0.14 for each log unit of GDP (correlation -0.95 over 32 countries).
- It is a known fault of models of this kind. In the standard model the import share falls with a country's size almost twice as steeply as in the data. Costs inside countries take a third off that and leave the rest (Ramondo, Rodríguez-Clare and Saborío-Rodríguez 2016). This model has costs inside countries already, by its provinces.
- A country factor can sit on what a country sells or on what it buys. Both fit trade flows equally well, and prices tell them apart: with the factor on the buyer's side poor countries would pay far more for traded goods than rich ones, an elasticity of -0.29 to income, and they don't (0.15 in the data, -0.04 with the factor on the seller's side; Waugh 2009).

Trial on the CI pack, 240 months without the shock. The factors were fitted to each country's total share bought at home, and to nothing else. The class costs (P05) stayed as they are. Everything in the table was held out:

| | Today | Buyer's side | Seller's side | Half each |
|---|---|---|---|---|
| Home share by country and good, mean gap in log odds | 1.88 | 1.02 | 1.07 | 1.03 |
| From whom a country buys, mean log gap weighted by trade | 0.57 | 0.46 | 0.41 | 0.53 |
| Each country's share of world exports, mean log gap | 0.69 | 0.42 | 0.26 | 0.29 |

So all three come nearer to data that they weren't fitted to, and the seller's side comes nearest on flows, as it does on prices in Waugh's.

## Decisions

### D1. On whose side?

- A. The seller's: a factor on every crossing out of a country.
- B. The buyer's.
- C. Half each.

Recommendation: A, by the held-out flows above and by Waugh's prices.

### D2. One factor for all goods, or one for each?

- A. One for a country. It leaves the home shares good by good as a test.
- B. One for each country and class of goods. It fits them all and leaves only flows to test. 32 countries and four classes give 128 numbers in place of 32.

Recommendation: A. The gap by good halves with it, and the rest is reported.

### D3. What about countries that ICIO doesn't have?

The small ICIO edition has 81 economies (RFC 0273) and the full pack over 200 countries.

- A. The line through the fitted factors against log GDP. Tested by leaving each ICIO country out in turn and predicting it.
- B. No factor. Small countries without data would then trade as freely as today, beside neighbours that don't.

Recommendation: A.

### D4. What happens to P05?

The class costs are fitted again together with the country factors, so that the world's share of each class still meets ICIO.

## Limits, fixed before the full pack is read

1. Without the switch nothing moves.
2. With it, every ICIO country's share bought at home is within a point of ICIO's, and the world's share of each class as now.
3. On the full pack each of the three held-out figures of the table is lower than today.
4. Left out in turn, the ICIO countries' factors are predicted with a mean error below half their spread.
5. The lines of RFC 0350 that hold today still hold: distance, openness by class, the formula for borders a tenth dearer, both Brexit cases, and the spread of theta.

Reported before and after, and deciding nothing: the nightly border check, jobs behind dear borders, borders ten times as dear, and the US-China case. A trial with the buyer's side left the nightly check where it was, at 0.939 in month 120.

It moves the calibration, epsilon with it, and every stored result on a pack. So it is off until the coordinator has read it, and stored results move only with the owner's approval.

## References

- Ramondo, N., Rodríguez-Clare, A. and Saborío-Rodríguez, M. (2016). Trade, domestic frictions, and scale effects. American Economic Review 106(10), 3159 to 3184. https://andres.econ.berkeley.edu/papers/Ramondo-Rodriguez-Clare-RRS-AER-2016.pdf
- Waugh, M. (2009). International trade and income differences. Federal Reserve Bank of Minneapolis staff report 435. https://www.waugheconomics.com/uploads/2/2/5/6/22563786/sr435_itid.pdf
