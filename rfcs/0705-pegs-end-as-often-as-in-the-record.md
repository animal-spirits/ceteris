# RFC 0705. Pegs end, and begin again, as often as in the record

Status: accepted
Date: 2026-12-30
Design sections: 9.2, 9.12, 17
Release: 1.0, P9 (#2002)
Research: the papers named below

## Summary

A currency that is pegged in 2000 stays pegged for a whole run unless its bank runs out of reserves, and since RFC 0704 that hardly happens. ADR 0242 (D4) asks for pegs that end and begin by chance, with the chances of the record. The kernel for that is written and no run switches it on, because it waits for a fit on the record since 1970 (P9, B3). This RFC gives it published lengths until then.

## What the record says

| Source | Record | A peg lasts | Not pegged lasts |
|---|---|---|---|
| Husain, Mody and Rogoff (2005), table 1 | All countries, 1975 to 2001, by what a currency did on all its markets | 23.2 years; 46.0 in rich, 8.4 in emerging and 27.3 in developing countries | 18.4 years for bands and managed floats, 14.3 for free floats |
| Klein and Shambaugh (2008), tables 2 to 5 | 125 countries, 1973 to 2004, by whether a rate stayed within 2% of the anchor's for a year | 4.7 years, half of them two years or less | about as long |

The two count different things. In the second a currency that moves by 3% in one year ends one spell and begins another, and most spells are short ones of currencies that drift in and out of the band. The pack's pegs of 2000 are those that Ilzetzki, Reinhart and Rogoff put in their hardest class, which is the kind that the first counts.

In the second study the chance that a peg ends in a year is 18.4%, and that a currency which floats pegs again is 16.8%.

## Decisions

### D1. How often does a peg end?

Options:

- A. With the same chance each month, so that pegs last P348 = 23.2 years on average, the mean of all countries in the first study.
- B. As A by a country's income: 46.0, 8.4 and 27.3 years. Bulgaria, Estonia, Latvia, Lithuania and Croatia would leave their pegs within eight years on average. All five held until they took the euro.
- C. As the second study has it, with a chance that falls from 44% in the second year to 8% in the sixth. Our pegs aren't of that kind, and how old each was in 2000 isn't in the pack.
- D. Never but by a lack of reserves, as now.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30, behind `section.peg_spells`, off by default until the P5a gate is through. The chances don't depend yet on inflation, reserves or income, which ADR 0242 asks for: the published estimates don't give their units. The fit of B3 brings them.
Row: ADR 1279

### D2. What happens after a peg?

Options:

- A. The bank floats by its own rule. It pegs again, to the anchor that it had, after P349 = 25.5 years on average: P348 times 18.4 over 16.8, the two chances of the second study. That counts for a bank whose reserves ran out as well. A bank that floats in 2000 never pegs, since the pack has no anchor for it.
- B. It floats for good. Pegs would die out, where in the record a float becomes a peg nearly as often as a peg becomes a float.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1279

### D3. At which rate does a peg begin again?

Options:

- A. At the rate of the day.
- B. At the parity of 2000. The currency would jump by all that it had moved since.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1279

### D4. Where does the currency go when a peg ends?

With `section.moving_parity` on, a currency whose bank ran out of reserves is expected P344 below the rate it held, and that counts as parity from then on (ADR 1273). Since RFC 0704 lenders pay in place of the reserves.

Options:

- A. The same holds in part when a bank gives its peg up: by the part that what lenders hold is of the P347 that they take at most. A country that owes nothing sees no fall, and one that owes all that it can is as one whose reserves are gone. There is no debt at which the fall jumps.
- B. Always towards the parity that it has. In a run with option B Bulgaria gave up its peg in year 29 with debts of a third of a year's output. Its currency fell by 20% and stood 35% above that four years later, too dear for its exports, and only 71.3% of its workers had a job in year 40. In the record of 72 devaluations the currency was 0.14 to 0.17 cheaper in each of the three years after (Kamin 1988, table 8).

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-31.
Row: ADR 1279

## What this leaves open

- The eleven pegs of the CI pack lasted longer than the average does: in twenty years about six of them would end, where one did, China's in 2005. Nine held until their countries took the euro and Denmark's holds still. Entries into the euro stay a matter of the record (RFC 0472).
- Bands and managed floats are no regimes of their own yet, so a bank that leaves its peg floats freely.

## Results

CI pack, 2026-12-31, on the price level of RFC 0709, with the limits of `every_part_together` as they were. Every run has 40 years and every other finished part, the rules of RFCs 0706 and 0707 included.

| Seeds | Pegs end | Runs | Pass | World's workers with a job, least | Any country, least | Prices off target over ten years, most, points a year |
|---|---|---|---|---|---|---|
| Limit | | | | 90% | 72.5% | 2.3 |
| Defaults, 101 to 107 and 301 to 304, seen before | no | 24 | 24 | 90.9% | 74.5% (Bulgaria, member 0, seed 104) | 2.27 (China, member 0, seed 304) |
| 501 to 508, unseen, run once | no | 16 | 16 | 90.6% | 75.0% (Bulgaria, member 0, seed 504) | 2.02 (China, member 0, seed 505) |
| 101, 104, 105, 107 and 302, seen before | yes | 10 | 9 | 90.9% | 68.4% (Bulgaria, member 0, seed 104) | 1.95 (China, member 1, seed 104) |

Before RFCs 0706 and 0707, on the same price level and without pegs that end, the least were 90.1% of the world's workers and 72.7% of Bulgaria's (RFC 0709).

The miss is Bulgaria in year 29. Its peg ends after a boom and six years of a slump, its currency falls, and imported inputs cost more in the same month while posted prices follow over months. Firms then want fewer workers. How fast they act on it is P41, and how fast pay gives way is P39. Both are free parameters that no fit has set yet, and member 0 draws 0.79 a month for P41, where the record of RFC 0706 gives about 0.06. So `every_part_together` leaves this section out until they are fitted (#2018), as it does with `section.output_target` and `section.outside_option`. The limit stays.

No stored result moves.

## Spec changes

- `spec/09` 9.2, `spec/17` P348 and P349, `specs/money/SPEC.md`, `specs/SWITCHES.md`, `specs/p9/PLAN.md`, ADR 1279.

## Sources

- Husain, Mody and Rogoff (2005), Exchange rate regime durability and performance in developing versus advanced economies, Journal of Monetary Economics 52 (1).
- Klein and Shambaugh (2008), The dynamics of exchange rate regimes: fixes, floats, and flips, Journal of International Economics 75 (1).
- Kamin (1988), Devaluation, external balance, and macroeconomic performance: a look at the numbers, Princeton Studies in International Finance 62.
