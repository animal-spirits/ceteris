# RFC 0667. Scarce local goods are shared by contract

Status: accepted
Date: 2026-12-28
Design sections: 8.2, 14.2; econ SPEC (Production)
Release: 1.0, P5b (#1904, #1907)
Research: none of its own; the sources are read below

## Summary

Power, building and services cannot be stored, so in each province the month's output of the three is shared out among those who use it (ADRs 0020 and 0093). When one is short, every enterprise gets the same share of what it needs for its capacity. An enterprise that wants to grow a hundredfold then takes most of the good, and the makers of the three, who need each other's goods, get next to nothing. Builders without power build less, power stations without builders make less, and the fall can end at zero. Hiring follows what can be made (ADR 0553), so nobody is hired, the province stays at zero, and its prices rise by the most that the price rule allows every month.

At twice the border costs of 2000 up to 18 of Slovenia's 177 provinces in the CI pack are at zero at the same time (#1904). One province of Malta that stops takes the country's price index up by a factor of 700,000 in fourteen years.

DESIGN 8.2 asks for "intermediate users by contract". This RFC says what the contract is, and what a user orders of a good that it cannot get.

## Decisions

### D1. Who gets how much of a scarce local good?

What the record says:

- Suppliers who cannot fill all orders share out what they have by what each buyer took before. The US rules of 1973 gave each buyer of petrol the share of its purchases of the same month of 1972 (Emergency Petroleum Allocation Act; Shell v. Nelson 1980). Car makers allocate by past sales, and consumer goods have been put on the same footing (Cachon and Lariviere 1999; Kellogg Insight).
- Sharing by need has fed a shortage before. In February 2021 Texas cut power to gas plants that feed its power stations, and power cuts were behind 21.5% of the fall in gas output (FERC and NERC 2021).
- Between sectors no rule has been settled by data: "it is hard to calibrate how firms distribute output in case of supply constraints to empirical data and so the rationing choice is often ad-hoc" (Pichler and Farmer 2022).

Options:

- A. In proportion to what each used at the opening, and what one does not need goes to the others. At the opening the users take no more than is made. So where every maker can make a share x of its opening output, everyone's part is enough for x of theirs, and no province falls to zero while its makers have capacity.
- B. The makers of local goods first, then the others, each group in equal shares of its need. Tried: Slovenia recovers, and the province of Malta still stops, because one maker that wants to grow can starve the other two.
- C. By last month's use. Closer to the record, but a province that has stopped used nothing last month, so it stays stopped.
- D. Equal shares of need, as now.

Recommendation: A, as `section.contract_shares`, off by default until the next approval of stored results (#1907), since runs with borders ten times dearer are short of local goods. A share of 2000 grows stale in a run of a century. It is read only where a good is short, and only its proportions within a province count.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1197

### D2. Does anyone hear of what an enterprise goes without?

D1 alone missed criterion 3. A maker whose price does not cover its inputs wants to make nothing, so its users are left with nothing to share. They then order for the output that they are left with. The maker sees no unfilled orders, its price stays below its cost, and it does not come back. In province 946 of Malta services went that way in the fourteenth year with borders twice as dear, power followed, and its price rose to ten million times the old one.

What the record says:

- Buyers do not cut their orders to what a short supplier can deliver. They order more than they want, up to twice the need where half is filled (Whang and Lee, Stanford).
- In the theory of markets that ration, what a buyer signals on a market takes account of the limits it meets on the others, not of the limit on that market (Benassy 1975, as surveyed in MPRA 115011). ADR 0266 follows it for traded inputs.

Options:

- A. What the enterprise would have used of the good this month, at the output that its labour target and its traded inputs allow, counts among the orders that the good's makers could not fill. The full cost rule reads it (RFC 0626), so the price moves toward what the good costs to make, and no further. It is no order for later, since a local good cannot be kept.
- B. The enterprise orders the good for that output, as ADR 0266 has it for traded inputs. Tried. It cures Malta, but enterprises that cannot work buy up what others need, and with borders ten times dearer the model without money comes to a stop in all 32 members, where it passes in all 32 without the rule.
- C. The price rule reads the unmet use too, without a purchase. Tried. The same model stops in the same way: with every enterprise wanting the whole workforce, local prices rise past what their users can pay.
- D. As now.

Recommendation: A. The lock is a price below cost, and A ends it at cost. Without `section.full_cost` it changes nothing.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1198

## Pass criteria

1 to 4 were fixed before the first run of D1. D2 was added after the first run of criterion 3, and criterion 5 after the first run of its option B.

1. In 2,000 random provinces whose makers' capacities are from 1e-16 to 1e8 times the opening's, every enterprise makes at least the lesser of its capacity and the share of its opening output that the worst-off maker can make.
2. Where nothing is short, a run is the same bits with the section on.
3. At twice the border costs of 2000, with the rate-shock gate's sections, banks and `section.outside_option`, no province stops for more than a year, and no country's prices rise more over twenty years than without the section.
4. The rate-shock score with banks, 32 members on the CI pack, meets every criterion that it meets without the section.
5. With the section on, `e3_x10_ensemble_record` stays in its bands (27 to 32 of 32): borders ten times dearer in the model without money.

## Results

1. Met (`contract_shares.rs`).
2. Met on the fixture with investment (`rfc0667.rs`).
3. The first half is met, the second is missed by Malta. CI pack, one seed, twice the border costs of 2000 from the first month, 20 years, banks and `section.outside_option` on. A province counts as stopped in a month in which it makes less than a thousandth of its opening value added.

| | without | with |
|---|---|---|
| Provinces that stop in some month | 146 | 0 |
| Longest stop, months | 29, to the end | 0 |
| Slovenia's prices after 20 years, times the opening's | 7,171 | 16.1 |
| Malta's | 49.7 | 71.0 |
| World output against the opening's | 0.980 | 0.979 |

With D1 alone Malta's prices end at 7.2 million times the opening's. Without `section.outside_option` they end at 11.9 times with D1 and D2, and Slovenia's at 7.0.

To see whether the miss is the section's doing, the same run was made at three more border costs, after the miss. Highest price level after 20 years, times the opening's:

| Border costs | Slovenia without | Slovenia with | Malta without | Malta with |
|---|---|---|---|---|
| 1.8 | 26.3 | 9.5 | 32.7 | 9.6 |
| 2.2 | 18.7 (year 17) | 17.4 | 1,132,573 (year 17) | 82.2 |
| 2.5 | 20,298 | 19.3 | 98.9 | 129.5 |

Without the section at least one of the two runs away at each of 2, 2.2 and 2.5, and at 2.2 the run stops in its eighteenth year. With it neither does. What is left is a steady rise of about a quarter a year in Malta, which has the same size with the section and without it where no province stops. It is an open item of #1904: the economy is small and pays twice as much to trade.

4. Met. Every figure of the score is the same to the last digit printed, since no local good runs short in those runs. The score was run with option B of D2; A acts only where a local good is short too.
5. Met: 32 of 32, on both of its figures. With option B or C of D2 none passes.

At ten times the border costs the section does not keep the world whole: the rest of the world runs out of a traded good in the fourth year, and the shortage feeds itself down to zero as it did with local goods. The run stops in month 69 (#1904).

## Spec changes

- 8.2, 14.2, econ SPEC (Production), `specs/SWITCHES.md`.

## Tests

`contract_shares.rs`: a shortage is shared by contract, and criterion 1. `rfc0667.rs`: criterion 2, what an enterprise goes without lifts the good's price toward its cost, and the section survives a snapshot.

## Sources

- Cachon, G. P. and Lariviere, M. A. (1999), Capacity allocation using past sales: when to turn-and-earn, Management Science 45(5). https://www.kellogg.northwestern.edu/academics-research/research/detail/1999/capacity-allocation-using-past-sales-when-to-turn-and/ (abstract page)
- Kellogg Insight, The trick to turn-and-earn. https://insight.kellogg.northwestern.edu/article/the_trick_to_turn_and_earn
- Shell Oil Co. v. Nelson Oil Co., 627 F.2d 228 (Temporary Emergency Court of Appeals 1980). https://www.courtlistener.com/opinion/9313388/shell-oil-co-v-nelson-oil-co/
- FERC, NERC and regional entity staff (2021), The February 2021 cold weather outages in Texas and the South Central United States, presentation, slides 13 and 26. https://www.nerc.com/globalassets/standards/projects/2021-07/ferc-presentation-phase-2.pdf
- Pichler, A. and Farmer, J. D. (2022), Simultaneous supply and demand constraints in input-output networks: the case of Covid-19 in Germany, Italy, and Spain, Economic Systems Research 34(3). https://arxiv.org/pdf/2101.07818
- Whang, S. and Lee, H., Eliminating the bullwhip effect in supply chains, Stanford Business Insights. https://www.gsb.stanford.edu/insights/whang-lee-eliminating-bullwhip-effect-supply-chains
- Survey of non-Walrasian disequilibrium economic theory, MPRA Paper 115011, on Benassy, J.-P. (1975), Neo-Keynesian disequilibrium theory in a monetary economy, Review of Economic Studies 42(4). https://mpra.ub.uni-muenchen.de/115011/1/MPRA_paper_115011.pdf
