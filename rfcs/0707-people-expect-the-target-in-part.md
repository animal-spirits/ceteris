# RFC 0707. People expect their central bank's target in part

Status: accepted
Date: 2026-12-31
Design sections: 8.2, 9.2, 12.2, 17
Release: 1.0, P9 (#2013)
Research: the papers named below

## Summary

In runs in which China leaves its peg (RFC 0705), its prices then rise about 2 points a year less than its bank aims at, for as long as it floats. The economy is near normal employment and the bank's rate is low, but people expect the inflation of the past to go on and nothing else, so what was low stays low. When China pegs again and people take over what those of the anchor expect, inflation is back at 2% within a year. In the record forecasts lean on the bank's target for most of their weight. This RFC has the model's people do so in part.

## What the record says

| Source | Record | Weight of past inflation in what is expected |
|---|---|---|
| Mehrotra and Yetman (2018), table 2, a year ahead | 44 economies, 2005 to 2012 | China 0.36, United States 0.27, euro area 0.22, India 0.43; the rest goes to an anchor, for China 2.87% |
| Ehrmann (2015), table 3, next calendar year | Ten economies whose bank has a target, 1990 to 2014 | 0.24 in all; 0.15 near the target and 0.37 after nine months or more well below it; Japan 0.58 |

The first four figures are 1 - alpha(12) of their decay function at the published b and c. Both are forecasts of professionals. People and firms learn more slowly, which P45 has (RFC 0671): it says how fast they take up what is new, and this RFC says what part of it they expect to go on.

The bank's own rate can't do the work alone. In runs in which banks learn their neutral rate (the filter of Holston, Laubach and Williams, #1314), China's bank raises its estimate from 3.0 to 4.5% while prices fall behind, and inflation is as low as without it.

## Decisions

### D1. What do people expect of inflation?

Options:

- A. P351 = 0.36 of the inflation of the past and for the rest their bank's target, at the speed of P45: China's figure, close to that of ten other economies after a long time below target. Where prices run away nobody expects the target (P324). A country that pegs goes on taking its anchor's.
- B. The mean over countries, near 0.25. It ties prices closer to the target, where the evidence is that long misses loosen it.
- C. A weight of each country's own. Table 2 has 44 of them, and the pack would need all.
- D. As now, all of it.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-31, behind `section.anchored_expectations`, off by default until the P5a gate is through.
Row: ADR 1281

### D2. Is one month's jump of prices a free fall?

In a run on the price level from before RFC 0709 in which Bulgaria's peg ends, its currency falls by 44% (log) and consumers pay 33% more the month after. That puts the year at 40.2%, so the country counts as one whose currency falls freely (P325), and people learn at 0.17 a month in place of 0.013. The next month the currency comes back by 5% and prices fall by 7%. People take from that one month that prices go on falling by 12.8% a year, go back to learning slowly, and two years later still expect 10.8%. Pay and prices sink with that belief. On the basket of RFC 0709 the same fall brings 18%, so it takes a larger one to get there.

The authors of the class mean lasting inflation: prices above 40% "for 12 consecutive months" (Ilzetzki, Reinhart and Rogoff 2019, p. 605, as quoted in RFC 0683). After one jump the year's rise stays above 40% for a year at most and then is gone.

Options:

- A. The year's rise doesn't count the month in which prices rose most. Prices that rise by 3.2% or more in each month still count, from the twelfth on. One fall of the currency doesn't.
- B. The class begins once the year's rise has been above 40% for twelve months. It is the authors' own rule, but they look back; a run would learn of a free fall a year late, when prices may be 20 times as high.
- C. As now.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-31, behind the same switch; amends ADR 1232.
Row: ADR 1282

### D3. Which prices do people judge their pay by?

With `section.pay_growth` (RFC 0703) people ask for the gains on prices that they are used to. Those are counted over prices as they were. In the estimate behind that rule people expect the inflation of last year, so what they were used to and what they expect speak of the same prices (Ball and Moffitt 2001). With D1 they don't: where prices fall short of the target year after year, pay is set for the target, each year's gain on actual prices is larger than what was asked, and people get used to that. In Bulgaria's slump of member 0, seed 104, they come to ask for 5% a year with three in ten out of work.

Options:

- A. By the prices that they expected when they were paid: a gain is what pay rose by beyond that.
- B. As now, by prices as they were.

Recommendation: A. Where people expect past inflation in full, as in the estimate, it is the same rule in the long run.

Decision: A, recommended, taken under the same rule, 2026-12-31, behind the same switch.
Row: ADR 1283

## What this leaves open

- A target is believed from the first month on. In 2000 few banks outside the rich countries had one.
- How firmly people hold to a target doesn't change with how long the bank misses it.

## Results

In the run of RFC 0705 in which China leaves its peg (member 1, seed 105, on the price level from before RFC 0709) its prices end 1.6 points a year below target and not 2.4. People in Bulgaria's slump of member 0, seed 104, no longer come to ask for more each year: with D3 they ask for less as it goes on, and 70.8% of the workers have a job at its bottom and not 67.2% (both with the prices that RFC 0706 took out again). The runs of every part are in RFC 0705: with this section and that of RFC 0706 on and no peg that ends, all 40 pass.

China's prices come close to the limit on the other side in member 0, seed 304: 2.27 points a year above target over years 27 to 37, where 2.3 is asked.

## Spec changes

- `spec/09` 9.2, `spec/17` P351, `specs/money/SPEC.md`, `specs/SWITCHES.md`, `specs/p9/PLAN.md`, ADR 1281.

## Sources

- Mehrotra and Yetman (2018), Decaying expectations: what inflation forecasts tell us about the anchoring of inflation expectations, International Journal of Central Banking 14 (5); BIS working paper 464.
- Ehrmann (2015), Targeting inflation from below: how do inflation expectations behave?, International Journal of Central Banking 11, supplement 1.
