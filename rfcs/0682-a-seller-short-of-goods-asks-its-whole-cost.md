# RFC 0682. A seller short of goods asks its whole cost

Status: accepted
Date: 2026-12-29
Design sections: 8.2; trade SPEC (Price rule)
Release: 1.0, P5b (#1961)
Research: none of its own; the sources are read below

## Summary

A market with more orders than goods moves its price toward what the goods cost to make (RFCs 0626, 0641, 0664), but by no more in a month than the clip of the price rule, a factor of e^0.3. The clip is a guard on the rule that reads orders and stocks. On costs it locks a shortage in: where makers need each other's goods and one price has run ahead, all of them rise by the clip, so their relative prices never move and those that sell below cost stay closed. This RFC takes the clip off the cost.

## What goes wrong

Ensemble member 3 on the full map, calm, with money and banks, stops in month 235 on 9ce8e48d: a payment no longer fits the ledger. Burundi's prices are then 6.7 million times the opening's. It starts in one province of seventeen, and it starts without price cuts, with slow expectations and without banks too, some months later.

- Power, building and services of the province need each other. Services and building sell for less than their inputs cost, so their makers want no workers and let them go as fast as the model allows, 10.4% a month.
- What little is made is ordered many times over, so all three prices rise by the clip every month. The dearest good's makers get no inputs; the others' cost rises as fast as their price.
- Expected inflation follows, the central bank follows that, and the rest of the country follows both.

Two earlier decisions met the same thing. RFC 0626 found it in Malta and Bulgaria, and ADR 0543 raised the clip of some goods because "a lower clip on goods made from storable inputs than on those inputs lets the input cost outrun the price, so value added stays negative and output does not restart".

## Decisions

### D1. How far may a month move a price toward the cost?

What the record says:

- A large rise in costs is passed on fast. After the energy costs of 2022 the frequency of price changes more than doubled in every sector and country studied, and "prices are adjusted rapidly when markups are misaligned"; a model with a fixed rate of price changes misses it (Cavallo, Lippi and Miyahara 2024).
- In Argentina the expected life of a price was 4.5 months at zero inflation and about a week in the hyperinflation of mid-1989 (Alvarez, Beraja, Gonzalez-Rozada and Neumeyer 2019).

So a seller with a queue at its door that loses money on each unit does not wait months to ask what it pays.

Options:

- A. As far as it is. The price still moves only by the share of its orders that the market cannot fill (ADR 1193). A price that follows its cost cannot run away by itself: with wages given, the costs of goods made from each other settle at a finite multiple of the wage, because every good takes less than its own worth of the others.
- B. By a larger clip. Any clip that binds on all the makers at once keeps their relative prices as they are.
- C. As now, by the clip, and makers whose price does not cover their inputs stop buying inputs. It takes orders away and leaves the relative prices as they are, so the makers stay closed.
- D. A cap on inflation or on expected inflation. It hides the lock: the province stays closed behind steady prices.

B, C and D were not run.

Recommendation: A. It takes a limit away and adds no number.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-29.
Row: ADR 1226

## Pass criteria

Fixed after four runs of member 3 on the CI pack with dearer borders had shown that A ends the lock there (criterion 2), and before every other run.

1. The opening world of a calibrated pack stays where it is, and no stored result of a run without a border or cost shock moves.
2. Member 3 on the CI pack, with money and banks and borders 1.8 and 2.2 times dearer from the first month, finishes twenty years. Without A it stops in months 136 and 140.
3. The 32 calm members on the CI pack finish twenty years, and none has a year of higher inflation than the highest without A.
4. The rate-shock score, without and with banks, meets every criterion that it meets without A.
5. `e3_x10_ensemble_record`, borders ten times dearer in the model without money, stays in its bands.
6. On the full map member 3 finishes twenty years, and so do the other 31 (owner-side).

## Results

CI pack, 32 countries. To compare, a run counts how often a market moves toward a cost that lies beyond the clip. Where the count is zero the clip never acts, and the run is the same to the bit with it and without it.

1. Not met by one of the four sets: the stored results of the engine, of the acceptance tests and of the CI pack do not move, but two of the eight lines of `tests/golden/p3-workbench.txt` do. They are the fourth member of each branch, whose draw of the parameters has a market of a small province short of 40 to 60% of what is ordered at a price of 70% of the cost, for months, without any shock. The clip held its way back to the cost, and now it does not. After 24 months that market's price is 3.6% higher and it makes 5% more; prices of the others differ by 0.2 to 0.3% in the median and 4% at most. The other six lines are the same to the bit. The new lines wait for the owner's approval.
2. Met. Highest price level of a country after 20 years, times the opening's:

| Borders | With the clip | Without |
|---|---|---|
| 1.8 | stops in month 136, Slovenia 16 million times in month 132 | 2.0, Poland |
| 2.2 | stops in month 140, Slovenia 1.9 million times in month 132 | 4.1, Germany |
| 2.5 | not run | 4.8, Germany |

World output after 20 years is 6.17, 5.67 and 5.67 trillion.

3. Met. None of the 32 stops. In 31 the count is zero. In member 3, the one that stops on the full map, it is 16 in 240 months: the highest inflation of a year is the same to four digits (5.2%, Bulgaria), and world output after 20 years differs by 3 parts in 100 million.
4. Met. In all 32 members, without and with banks, the count is zero from the first month to the last that the score reads. So every figure of the score is the same.
5. Met: 32 of 32 on both figures, every line the same as with the clip.
6. Waits for the owner's machine (#1961).

Where the money of a runaway comes from (Slovenia, borders 1.8, with the clip): firms pay wages out of overdrafts that their sales no longer cover. In month 132 they owe 13 quadrillion of its smallest units of money, and its people hold 12. Banks write part of it off, and transfers from abroad, set in its own money, grow with its prices.

## What this leaves open

- Where borders cost 1.8 to 2.5 times as much, the country with the highest prices still ends 20 years at 2 to 5 times the opening's (#1904).
- A currency does not follow prices in a very high inflation (#1962). Slovenia's stood at 1.08 of the opening's with prices at 16 million times.

## Spec changes

- 8.2, trade SPEC (Price rule).

## Tests

`rfc0626.rs`: a seller asks its cost however far it is; makers that need each other are back at their costs within a year after one price has run ahead, where the clip leaves them below it.

## Sources

- Cavallo, A., Lippi, F. and Miyahara, K. (2024), Large shocks travel fast, American Economic Review: Insights 6(4). https://www.hbs.edu/ris/Publication%20Files/Large_shocks_AERI_March24_200194e8-8549-453a-b967-b9372e12ff99.pdf
- Alvarez, F., Beraja, M., Gonzalez-Rozada, M. and Neumeyer, P. A. (2019), From hyperinflation to stable prices: Argentina's evidence on menu cost models, Quarterly Journal of Economics 134(1). https://economics.mit.edu/sites/default/files/publications/qjy022.pdf
