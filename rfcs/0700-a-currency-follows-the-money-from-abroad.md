# RFC 0700. A currency follows the money from abroad

Status: accepted
Date: 2026-12-30
Design sections: 9.2, 9.5, 17; ADRs 1125, 1257, 1258
Release: 1.0, P8 (#2001)
Research: the papers named below

## Summary

With `section.fading_transfers` the deficit of the United States in 2000 fades, and its prices then miss their target by 0.9 points a year for 15 years. Its goods have to get cheaper abroad so that trade brings in what the transfers no longer do. Here the dollar hardly falls, so its prices fall instead, and with them those of every country tied to it. The rate goes back to a parity that is the average of past real rates, and nothing tells the market that a country has less money coming in. This RFC moves parity with the transfers, by what trade needs to make up for them.

## What goes wrong

Member 1 of the CI pack with every finished section on. Beside a run in which the transfers stay, the dollar in real terms is cheaper by 8 to 19% after 12 years, against the euro, the pound, the yen and the rest of the world. All of it comes from prices. In the market the dollar gets dearer, by 5 to 12% after 20 years, since other prices rise more and parity is a matter of prices. Its output is meanwhile 1 to 1.5% above potential with a real rate a point below neutral.

## What the record says

| Source | A balance that improves by a point of output goes with a currency that is cheaper by |
|---|---|
| United States, Germany, Japan, 1970 to 1998 (Lane and Milesi-Ferretti 2002) | 6.4% |
| 18 other rich countries, the same | 0.3% |
| All 21, the same | 0.7% |
| A deficit of 5% of the United States' output that closes, in a model of three regions (Obstfeld and Rogoff 2005) | 6.6% |
| 25 deficits of about 5% of output that turned, 1980 to 1997 (Freund 2000) | 10 to 20% for the whole |

Countries that trade less of what they make need more. How far trade answers a price takes years to show. In 183 economies, 1995 to 2018, a price 1% higher lowered trade by 0.76% after one year, 1.24% after five and 2.12% after ten, where it stays (Boehm, Levchenko and Pandalai-Nayar 2023). For a currency that is 1% cheaper, with exports and imports that both answer so, the balance improves by 2 x 2.12 - 1 = 3.2% of what the country trades.

## Decisions

### D1. What does parity do when transfers fade?

Options:

- A. It moves with them. Each month a currency's countries lose some of their transfers. The currency is expected cheaper by that over P341 times what they trade with others, half their exports and imports. The numeraire moves in the same way, and a country that paid transfers gets a dearer currency. What the average of past rates does (ADR 1257) stays. P341 = 6.4, measured below.
- B. As A, with P341 = 3.2 from the record. Trade in the model answers prices more than that (P01: 2.9 to 7.7 by good), so the market would expect a dollar that trade doesn't need.
- C. As A, with P341 as trade answers in the first six years: 4.1 for the dollar and 2.2 for the pound, when each is expected 10% cheaper from the first month and transfers stay. A rate that has to hold for decades should not rest on the first years.
- D. A larger P184, so that the positions of financiers move rates more. It moves every currency for every reason, and its value is Antonio's.
- E. A model of equilibrium rates in full. Such models forecast worse than the average of past rates (RFC 0694, D1).

P341 is one over the slope through zero across the 21 currencies of the CI pack beside the dollar, weighted by output, since the rule has no constant. On one side stands what each lost in transfers over what it trades, less the dollar's. On the other stands how much its real rate moved, in a run with every section on in which transfers fade beside one in which they stay, with parity as it is today:

| Years after the start | Member 0 | Member 1 |
|---|---|---|
| 10 | 5.9 | 5.8 |
| 15 | 4.9 | 5.1 |
| 20 | 5.8 | 6.1 |
| 25 | 8.2 | 7.5 |
| 30 | 8.1 | 6.6 |

The mean is 6.4. These real rates came about by prices alone, so they are what trade asks for and not what the market expected. A slope with a constant gives 3.9 to 5.9, mean 4.9. That was tried first, and 1.4 before it, from a guess of what the United States trades: 12% of its output, where it is 4.5% in this pack.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1271


## Results

With the rules of RFCs 0699 to 0702 the prices of the United States stay within 1.0 point a year of their target over every ten years of 40, in both members, and within 0.8 from year 15 on. In years 11 to 20 they missed it by 0.9 before.

## Spec changes

- `spec/09` 9.2, `spec/17` P341, `specs/money/SPEC.md`, `specs/econ/SPEC.md`, ADR 1271.

## Sources

- Boehm, Levchenko and Pandalai-Nayar (2023), The long and short (run) of trade elasticities, American Economic Review 113(4).
- Freund (2000), Current account adjustment in industrialized countries, International Finance Discussion Paper 692.
- Lane and Milesi-Ferretti (2002), External wealth, the trade balance, and the real exchange rate, European Economic Review 46(6).
- Obstfeld and Rogoff (2005), Global current account imbalances and exchange rate adjustments, Brookings Papers on Economic Activity 2005(1).
