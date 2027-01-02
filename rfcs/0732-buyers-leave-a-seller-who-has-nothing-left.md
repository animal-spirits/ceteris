# RFC 0732. Slow buyers leave a seller for what it can't deliver

Status: accepted
Date: 2027-01-02
Design sections: 8.3; ADRs 0027, 0633, 1294, 1295
Release: 1.0, P5b (#2217)

## Summary

Under S12 a buyer's shares of its sellers move only when prices or border costs do, half of the way in 30.6 months. They don't move when a seller has nothing to sell. So buyers go on ordering from an empty shelf for years, go without, and in the end their country stops.

The case at hand is a world whose borders cost a quarter more (#2217). Imported oil gets dearer, and orders turn to the oil of the buyer's own country, which has too little of it. In Austria that oil is gone in month 2, in Spain in month 60, in Japan in month 83. Other sellers have plenty. Oil goes into what is made in fixed proportions, so output falls to between 0.05 and 0.25 of what it was, and prices rise 17% in Austria, 46% in Spain and sixfold in Japan. Without the lag the same borders cost no country more than 8% in prices.

This RFC lets a buyer leave a seller at once for the part of its orders that the seller didn't fill, and come back at the pace that the lag has already.

## The record

The lag was fitted to changes of tariffs, where every seller still delivers (RFC 0635). What buyers do when a seller can't deliver is another question, and the record answers it in the same way in four cases.

- **American steel, 1959.** A strike shut 85% of the country's steel works for 116 days. Imports rose from 2.8% of what the country used in 1958 to 5.8% in 1959, in the same year. They were 4.5% in 1960 and 4.5% in 1961, and never went back to the share of 1958 (U.S. Geological Survey, Iron and Steel Statistics, steel table; imports over apparent consumption). The Congressional Budget Office's history of the industry names the strike as the cause (1982, p. 5). From 1962 on imports rose ahead of each round of wage talks, so later years say nothing here.
- **Japan, 2011.** Firms that bought from the region of the earthquake had new suppliers elsewhere within the year and lost no sales that can be seen. The share of suppliers inside the region fell sharply in 2011 and went on falling to 2018: buyers didn't come back (RIETI discussion paper 24-E-067, sections 4.2, 4.3 and 5.2).
- **India, 2020.** Where suppliers were locked down, firms broke off with them: links that ended account for about 82% of the fall in what firms bought, and purchases from suppliers that they kept fell by only 6%. In the months after, old and new suppliers came in to a like extent, so buyers didn't return in full (Khanna, Morales and Pandalai-Nayar, Supply Chain Resilience, sections 3.1 to 3.3). Goods that are the same from any seller, as oil is, had more broken links than others (section 4.3).
- **Oil, 1973.** The embargo on the United States and the Netherlands was met by the oil companies within weeks with oil from elsewhere, so that every customer was short by a like part, about 7% (Venn, The October 1973 energy crisis, notes 33 and 48).

One study points the other way. American importers of Colombian flowers held on to sellers whose roads were flooded for some weeks, and ended 8 points fewer of those ties, as long as their other sellers delivered (Martinez 2026, section 5). Those sellers were late and not empty, and after two years nothing was left of it.

So buyers leave fast and come back slowly. None of these sources gives the pace of the return as a number that could replace P53. Steel's is no faster: between 1960 and 1961 none of the gap closed that can be told from noise, where P53 closes a quarter in a year. It is one case, in which foreign steel also got cheaper.

## Decisions

### D1. What does a slow buyer do when a seller can't fill its orders?

- A. Nothing (as built). Orders stay where they were, and the buyer waits for its price to move the shares.
- B. It leaves for the part that wasn't filled. Where a country's sellers together filled the part f of the month's orders for a good, the quantity weight that buyers hold of that country is multiplied by f. From then on it closes rho of its gap a month, as after any other change. Every buyer does so, at home and abroad.
- C. It orders what is missing from others in the same month. The clearing of a month would need further rounds, and the record speaks of weeks to months.
- D. No lag for oil. Oil is where it was found, and every good in fixed proportions has the same fault.

Recommendation: B. It is what the record shows, for every good, and has no new state or switch. Where every order is filled nothing changes, so a calm world keeps its path to the last bit.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1334

### D2. How far can a seller fall?

A seller that delivers nothing would lose all its buyers, and in logs there is no way back from that. After years with nothing to sell it would also need decades to return.

- A. Without a floor, beyond one for a single month.
- B. The held weight never falls, for want of goods, under a thousandth of what the seller's price asks for. A seller that is back after any time without goods is then at a third of its usual weight after seven years. The thousandth only has to be small: the limits below must hold with a hundredth and with a ten-thousandth too.

Recommendation: B.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1334

## Limits

Written before any run that they judge. Known beforehand, from a first trial of D1 without D2: with borders 1.25 times as dear no price level rises by more than 13% in 12 years and world output stays within 1%. With borders twice as dear prices in China still rise fourfold from year 8 on, where they rise by 28% at most without the lag. With borders ten times as dear they still run away.

1. With S12 off every golden and state hash stays as it is. With S12 on, a month in which every order is filled leaves every state as it was before this RFC.
2. A country that fills half of its orders for a month loses half of its weight and has half of the gap back after 30.6 months. All its sellers lose the same part.
3. Borders 1.25 times as dear: the two nightly tests of #2217 pass with the limits that they have.
4. Two worlds that nobody has run with this rule, borders 1.5 and 0.75 times as dear, for 12 years: no country's price level goes above 1.25 times its highest in the same world without the lag, and world output stays within 5% of that world's in every year.
5. The lines of the P5a and P5b gates are given before and after. A line that changes from met to missed stops the merge.
6. The fit of the lag's pace to the record (RFC 0635) stays within its own tolerance.

## Results

On the CI pack, 2 January 2027, with the sections of the P5b gate, banks included.

1. Met by the tests: `a_month_with_every_order_filled_changes_nothing`, and the goldens as they are.
2. Met: `world::tests::rfc0732`.
3. Met. With borders 1.25 times as dear no price level rises by more than 13% in 12 years, and the run with borders ten times as dear no longer stops in month 101.
4. Met. With borders 1.5 times as dear China is farthest from the world without the lag, its highest price level 1.10 times as high, and world output is 3.6% lower in the worst year. With borders 0.75 times as dear it is Malta with 1.08, and 0.4%. A floor of a hundredth or a ten-thousandth moves no price level in the four highest of any year by more than 0.01, and world output by 0.7% in one year at the most.
5. Given below. Every line of both gates is met before and after, 32 of 32 worlds each.
6. Met. At a half-life of 30.6 months the ratio that the fit goes by is 0.3611, and was 0.3612 (P198: 0.3585).

| Line | P5a before | P5a after | P5b before | P5b after |
|---|---|---|---|---|
| Output below | -0.00087 | -0.00086 | -0.00135 | -0.00135 |
| Depth of output | 0.00189 | 0.00189 | 0.00231 | 0.00231 |
| Month of the trough | 22 | 22 | 22 | 22 |
| Prices below | -0.00163 | -0.00163 | -0.00244 | -0.00244 |
| Currency on impact | 0.01857 | 0.01857 | 0.01854 | 0.01854 |
| Credit below | | | -0.00216 | -0.00216 |
| Household purchases | -0.00030 | -0.00030 | -0.00181 | -0.00181 |

What it doesn't mend: with borders twice as dear prices in China still rise fourfold, from month 85 on. Its makers sit on up to a hundred months of unsold goods, stop, and sell out, one good after another, and by then the country has little work. That is the cycle of unsold goods of #1904. With borders ten times as dear prices still run away, in Estonia, Slovenia, Slovakia and Latvia the most.

## Spec changes

- 8.3, sourcing inertia: what buyers hold of a country falls by the part of its orders that it didn't fill.
- 17.2, S12: the row.
- `specs/trade/SPEC.md`, sourcing inertia.
