# RFC 0679. Canals and straits close by chance

Status: accepted
Date: 2026-12-28
Design sections: 5.3, 13.3, 17.1; econ SPEC (Trade), geo SPEC (Edge prices)
Release: 1.0, P8 (#222)
Research: none of its own; the sources are read below

## Summary

The transport graph can close a passage, and a world can be given another network between two months, but no run does either. ADR 0242 gives every chokepoint a chance of closing, how long and how much of it, and default runs know no dates (ADR 0241). This RFC builds that for the ten passages of the pack: Suez, Panama, the Turkish Straits, Gibraltar, the Danish Straits, Dover, Hormuz, Bab-el-Mandeb, Malacca and Singapore. It is the other half of #222, after the epidemics of RFC 0669.

## Decisions

### D1. How often does a passage close?

A closure here takes more than half of a passage's traffic away for more than a month. Since 1900 there were five, leaving out what the two world wars closed:

| Passage | Closed | Months | Cause |
|---|---|---|---|
| Panama Canal | September 1915 to April 1916 | 7 | landslides |
| Suez Canal | November 1956 to April 1957 | 5 | war |
| Suez Canal | June 1967 to June 1975 | 96 | war |
| Bab-el-Mandeb | since December 2023 | 36 and more | attacks on ships; tonnage in October 2026 is still 46% below that of October 2023 |
| Strait of Hormuz | since the end of February 2026 | 10 and more | war |

Left out as too short: Suez in 2004 (3 days) and 2021 (6 days), Panama in 2010 (17 hours), the Turkish Straits in 1912 (weeks). Left out as too small: the tanker war of 1984 to 1987 (a quarter of the traffic of Hormuz) and the drought at Panama in 2023 and 2024 (29% fewer ships in the fiscal year 2024, a third fewer at worst).

That is five in 1,256 years of passages, 0.40% a year for each, or one in 25 years somewhere.

Options:

- A. The same chance for every passage. The counts do not tell the passages apart: their spread is no wider than chance gives (p = 0.38), and a chance that varies by passage fits no better at one parameter more.
- B. A chance by passage. The record is too thin, as A says.
- C. A chance that follows wars and states near the passage. Four of the five were war. Wars are a mechanism of 2.0 (ADR 0242), which then takes these over.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1219

### D2. How long does it last?

Options:

- A. The same chance of opening again every month: three of the five ended in the 154 months that they lasted together, 1.95% a month, 51 months on average and 35 at the median. The two that go on count for the months so far.
- B. Durations from a log-normal or a Weibull distribution, which remember how long it has been. They fit no better at one parameter more (AIC 33.3 and 33.5 against 31.6).

Recommendation: A. Few closures leave both figures wide: the 95% interval is 18 to 250 months here and 0.13 to 0.93% a year in D1. Shorter closures than a month move no monthly price that the model has, and are left out.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1220

### D3. What does a closure do to the network?

Nobody passed Suez from 1967 to 1975. Hormuz and Bab-el-Mandeb are different: ships still pass, at a price, and those with another way take it. In October 2026 a barrel from the Gulf to Asia cost 37 dollars on a large tanker, more than five times the price before the war, and insurance alone took 6 to 10% of a ship's value for one passage against 0.25% before.

Options:

- A. A canal shuts, and all go round. A strait stays open at a price: what a tonne pays more, 114 dollars of 2000 (37 dollars less a fifth, 7.33 barrels a tonne, prices up 1.9 times since 2000), about 9,000 km by sea at the model's rate. Whoever has a shorter way round takes it, as at Bab-el-Mandeb, and whoever has none pays, as in the Gulf.
- B. Every closed passage shuts. An island in the Gulf then has no way to trade at all, and a country behind Hormuz only roads.
- C. A closure takes a share of a passage's capacity away. The least-cost paths of the network have no capacity to run out of.

Recommendation: A. The price of October 2026 is a high one, from the worst of that crisis. It holds the scarcity of ships as well as the danger, since both are what an exporter pays.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1221

### D4. How does it reach the economy?

The month after a passage closes or opens, the network is built again from the graph and the trade kernel follows. Goods already at sea arrive as they would have. Trade shares follow at once, or slowly where partial adjustment (P53) is on. No price, wage or stock moves by itself.

Options:

- A. As `section.chokepoints`, off by default. The world keeps the ways of building its network, which the pack's loader gives it, so a world without a graph is refused by name. Snapshots say which passages are closed, and a restore builds the network that they name.
- B. Precompute the networks of all 1,024 sets of closed passages.

Recommendation: A. It takes one build of the network for each closing and opening, about eight in a century.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1222

Piracy, which ADR 0242 has as a premium on freight along poor coasts, needs the yearly incident counts of the International Maritime Bureau in the pack. It stays out of 1.0 and is filed as its own issue.

On the packs built before RFC 0678, Panama, Malacca, Singapore and Dover close without effect, since ships pass them over land or no edge has their tag.

## Pass criteria

Fixed before the first run in the economy.

1. With the section on and every passage open, a run's output and prices are the same bits as without it.
2. Over 100,000 months of ten passages, the draws close one at P320 a year and keep it closed P321 months, each within 5%.
3. With all ten passages closed, every leg of the network is still there, and once they open again the network is the same bits as at the start.
4. On the CI pack, with Suez closed for three years, trade between the countries whose sea way gets longer falls by 0.3 to 0.56% for every percent of distance (Feyrer 2021, the closing and opening of Suez in 1967 and 1975, full after about three years).
5. Eight members of the CI pack run for a century with the section on, and none halts.

## Results

1. Met (`an_open_sea_changes_nothing`, and `chokepoints_switch_on` on the CI pack).
2. Met (`closures_follow_the_record`).
3. Met on the CI pack (`chokepoints_switch_on`).
4. Met in part. With Suez closed 38 of 806 country pairs go a longer way, all but a few of them between Europe and China or Japan. Weighed by their trade, it falls 0.52% for every percent of distance after three years. Weighing every pair alike, as Feyrer does, it falls 0.88%, half as much again as his highest. The small traders of the Balkans, Greece and Cyprus lose most: China's exports to Bulgaria fall 15% as the way gets 17% longer, since ports on the North Sea and a longer way by land take the place of ports nearby. With partial adjustment on (a half-life of 30.6 months) the figures are 0.53 and 0.90, so slow adjustment is not what is missing. World trade falls 0.16% and world output 0.004% in this small world of Europe, the United States, China and Japan.
5. Met: seeds 1 to 8 end their century, with 2 to 8 closures each and 37 together, where 32 are expected. The closures leave world output in the last month the same to four digits in all eight.

So trade between small and distant countries reacts too much to the cost of the way. The section stays off until the full pack, with every country and the sea lanes of RFC 0678, has been put to the same test.

## Sources

- Suez, Panama: the histories of both canals (Wikipedia, "Suez Canal", "Panama Canal"; Rodrigue, *Port Economics, Management and Policy*, "Interoceanic passages").
- Panama 2023 and 2024: Panama Canal Authority figures as reported by Ballast Markets.
- Bab-el-Mandeb: Lloyd's List Intelligence as reported by Al Jazeera, 5 December 2026.
- Hormuz: International Energy Agency, Marsh, S&P Global and Argus as reported by Alupetra and Transport Intelligence, December 2026.
- Feyrer (2021), "Distance, trade, and income: the 1967 to 1975 closing of the Suez Canal as a natural experiment", *Journal of Development Economics*.
