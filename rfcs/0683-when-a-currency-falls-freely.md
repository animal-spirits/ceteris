# RFC 0683. When a currency falls freely

Status: accepted
Date: 2026-12-29
Design sections: 9.2, 12.2; money SPEC (P5a exchange rates, Expectations); amends ADR 1125, completes ADR 1208
Release: 1.0, P9 (#1949, #1962)
Research: none of its own; the sources are read below

## Summary

Two rules of the money model were measured in calm countries and are wrong in a very high inflation.

- People learn inflation at 1.3% of the gap a month (P45). In a hyperinflation they learn thirteen times faster, and RFC 0671 gave a currency that falls freely that speed. No run read it, since nothing said when a currency falls freely (#1949).
- The rate that currency traders expect closes 1.9% a month of its gap to purchasing power (P272). As an average of the two rates and not of their logs it can't fall faster than 1.9% a month. So where prices rise by 3% a month, the currency grows 1% dearer every month for as long as that lasts. In Slovenia on the CI pack, with borders 1.8 times dearer, prices stood at 16 million times the opening's and the currency at 1.08 (RFC 0682, #1962).

This RFC says when a currency falls freely, and what is different then.

## What the data say

- Ilzetzki, Reinhart and Rogoff (2019) class as freely falling the currencies of countries "whose year-on-year inflation exceeded 40% for 12 consecutive months" (p. 605), or as a note on p. 618 has it "all the cases where the 12-month inflation rate exceeds 40%".
- In very high inflation prices and the dollar move together within the month. The correlation of their levels in the same month is 0.997 in Bolivia (1983 to 1986, 26% a month), 0.999 in Israel (1982 to 1985, 11%), 0.99 in Brazil (1980 to 1985 and 1985 to 1990) and 0.97 in Argentina in 1989 (49%), where it is 0.24 and 0.00 two months ahead and behind (Dornbusch, Sturzenegger and Wolf 1990, Table 3).
- P272 is the half-life of the real rate of ten currencies of low inflation against the dollar (Ca' Zorzi and Rubaszek 2020). It says nothing of a large rise in prices, of which these countries had none.
- Over 151 countries the real rate comes back faster where inflation is higher (Curran and Velic 2019).

## Decisions

### D1. When does a currency fall freely?

- A. While its prices are more than 40% above those of a year ago, as its central bank reads them (RFC 0595). ADR 0485 already gives each currency its speed of learning by the classes of these authors.
- B. A, and also for six months after a month in which the currency fell by 25%, their rule for currency crashes. In a crash the exchange rate runs ahead of prices, and what is learnt here is the pace of prices. No source gives a speed for a crash.
- C. A speed that rises with inflation. Pfauti (2026) finds that American households learn twice as fast once inflation passes 4% a year. That is a second step between P45 and 0.17 in a country where prices never rose by 40%, and it needs the same estimate for other countries before every float takes it.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-29.
Row: ADR 1232

People then learn at 0.17 a month (P324, ADR 1208). The rule needs no new state, and without central banks no currency falls freely. A peg takes the expected inflation of its anchor as before (ADR 0485).

### D2. What do currency traders expect of a rate when prices rise?

- A. That it falls by as much as prices rose more than abroad, in the same month, while the currency falls freely. What it was too dear by when it began to fall freely comes back with P272.
- B. A at every inflation. Tried first, and rejected by the third test below: on the CI pack Bulgaria's currency and prices swing by more than half in a year from year 13 of a calm run on, where they move by 3% to 5% with D. A small country's prices follow its currency almost one for one, and with B its currency follows its prices one for one, so nothing holds either. The countries behind P272 are calm ones, and their data don't ask for B.
- C. That it falls by the inflation that the price rule expects. Even at 17% a month a currency would end about six times too dear once inflation jumps to 30% a month.
- D. As now, whatever prices do.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-29; amends ADR 1125.
Row: ADR 1231

The bank's stance still moves the currency on top (RFC 0624). While the numeraire itself falls freely, every other currency's expected rate moves with prices.

## Tests

The first four were fixed before any run, and so was the fifth with three times the money, which proved too little to pass 40%. Its larger amounts and the sixth were fixed after B had failed the third, and before A of D2 ran.

1. Fixture: a country whose prices rise by 5% a month is learnt at 0.17 from the seventh month on, when the year passes 40%, and at P45 again five months after its prices stop. Other countries stay at P45. Its currency is never too dear by more than a year's 40% and two months' rise, and half of that is gone after 36 months more.
2. CI pack, the 32 members of the rate-rise test: every criterion of P5a and P5b that is met before is met after.
3. CI pack, the same 32 members for 20 years without a shock: none stops, and the highest inflation of a year in any country rises by less than a point.
4. CI pack, four members for 100 years with slow trade (S12), where RFC 0636 found rates that ran away: all four finish.
5. CI pack: Sweden's money three, ten and thirty times as large from the third year on. All runs of sixty years finish. Where Sweden's prices rise by more than 40% in a year they do so for a time and no longer.
6. In those runs Sweden's real exchange rate stays within 40% of the opening's.

## Results

CI pack, 2026-12-29.

**1.** Met (`people_learn_faster_while_a_currency_falls_freely`, `a_currency_falls_with_its_prices_once_they_rise_fast`).

**2.** Met. Every criterion of both gates is met before and after, and every printed figure is the same: no currency falls freely after a rate rise.

**3.** Met. In 32 calm runs of 20 years no currency falls freely, so every printed figure is as before. The most any country's prices rise in a year is 3.8 to 6.5 points, always Bulgaria's.

**4.** Met. Four calm centuries, too, print the same figures as before.

**5.** Met. All runs finish. With three times the money Sweden's prices never rise by more than 13% in a year, so its currency doesn't fall freely and nothing changes. With ten and thirty times it does so once.

| Sweden's money | 10 times, as before | 10 times, with this RFC | 30 times, as before | 30 times, with this RFC |
|---|---|---|---|---|
| Falls freely, months | - | 33 to 81 | - | 27 to 80 |
| Prices after two years, times the opening's | 2.0 | 2.8 | 3.9 | 17.5 |
| after five years | 3.4 | 10.8 | 9.1 | 88 |
| after sixty years, times the calm run's | 9.9 | 13 | 30 | 34 |
| Currency too dear by, at most | 58% | 30% | 202% | 56% |
| Output at its lowest, against the month before | -5% | -15% | -16% | -22% |

Prices reach the rise in money three to five years on, where 33 years on they had reached nine tenths of it. They overshoot, to 15 and 92 times the calm run's in years 8 to 11, and the slump that ends the inflation is deeper: seven years in, at thirty times, prices rise by 19% a year, while people still expect 26% and the central bank's rate is 80%.

**6.** Missed at thirty times: the currency is 56% too dear in month 37, at the end of the first year, ten months after its prices passed the line. At ten times it stays between -31% and +30%, at three times between -11% and +13%.

Beside the tests: where a shock starts a hyperinflation, it now goes on as a real one does, and money outgrows the ledger sooner. Runs with borders 2, 3, 5 and 10 times dearer stopped in months 450, 372, 320 and 68; they now stop in months 271, 119, 90 and 37 (#1904).

## Spec changes

- 9.2, 12.2, 17.1 (P45, P272, P324, P325), money SPEC. `section.currencies` and `section.fx` are off by default, so no stored result moves.

## Sources

- Ca' Zorzi, M. and Rubaszek, M. (2020), as read in RFC 0636.
- Curran, M. and Velic, A. (2019). Real exchange rate persistence and country characteristics: A global analysis. Journal of International Money and Finance 97. Abstract. https://ideas.repec.org/a/eee/jimfin/v97y2019icp35-56.html
- Dornbusch, R., Sturzenegger, F. and Wolf, H. (1990). Extreme Inflation: Dynamics and Stabilization. Brookings Papers on Economic Activity 1990(2). https://www.brookings.edu/wp-content/uploads/1990/06/1990b_bpea_dornbusch_sturznegger_wolf_fischer_barro.pdf
- Ilzetzki, E., Reinhart, C. and Rogoff, K. (2019). Exchange arrangements entering the twenty-first century: which anchor will hold? Quarterly Journal of Economics 134(2). https://rogoff.scholars.harvard.edu/sites/g/files/omnuum5901/files/rogoff/files/ilzetki_reinhart_rogoff_qje_2019.pdf
- Moffatt, P. and Salies, E. (2003), as read in RFC 0671.
- Pfauti, O. (2026). The inflation attention threshold and inflation surges. American Economic Review 116(11). https://arxiv.org/html/2308.09480v3
