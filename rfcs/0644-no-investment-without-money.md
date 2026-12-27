# RFC 0644. No investment without money

Status: accepted
Date: 2026-12-27
Design sections: 7.4
Release: 1.0, P5a (#1188, #1848)
Research: none; follows RFCs 0477 and 0597

## Summary

On the full pack prices run away in a few small countries, Libya and Iraq first, in 8 of 32 members without banks and 4 with them (#1188). Everybody works, the currency holds, the policy rate passes 400% a year, and prices rise by 30% a month. The small pack does the same without banks when one country's enterprises order more capital goods than it can make. Orders are amounts of goods, every account can be overdrawn without limit or interest, and only the banks section makes an enterprise give up what it cannot pay for (RFC 0597). With banks the same run stays calm. ADR 0696 says that without banks enterprises invest from their own cash. This RFC makes that so.

## Decisions

### D1. What bounds investment where there are no banks?

Options:

- A. The rule of ADR 1043: an enterprise cuts its next quarter's orders by the share of the last quarter's investment that left its month overdrawn, from the fifth quarter on. Without banks there are no loans, so its own money of the month is all it has.
- B. The price of capital goods in the user cost. Chirinko, Fazzari and Meyer (1999), the source of the elasticity P211, have it there: their user cost is a product of the relative price of the asset, a tax term and the required return (note 31 of the working paper). It belongs in the rule, and #1887 keeps it. It does not stop this run: at 0.25 and a year late, prices still rise 800,000 times in nine years.
- C. Orders in money, so that dearer goods are fewer goods at once. Prices then peak at 7 times their start after three years, and run away again after seven.
- D. Take back the year's wait of RFC 0633. Prices then rise 20 times before the policy rate stops them, and with B on top they run away again after five years. It is also not what the study finds.
- E. Status quo.

Recommendation: A. It needs no parameter and is what the spec already says.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27; amends ADRs 0696 and 1043.
Row: ADR 1141

## Pass criteria

Fixed before the runs, on the CI pack unless it says otherwise.

1. Member 3 without banks, with one country's orders at ten times from month 13: its prices rise by less than 1% a month from month 60 on. Today they rise by 40% a month in Lithuania.
2. The rate-shock score without banks meets every criterion with 32 members.
3. The same 32 members last twenty years without banks.
4. On the full pack all 32 members last the score's five years without banks. Owner-side.

## Results

CI pack, 2026-12-27.

1. **Missed by the letter.** The runaway is gone. With orders at ten times, Lithuania's prices stay between 0.80 and 1.07 times the data state's for nine years and Bulgaria's between 0.87 and 1.37, where Lithuania's reached 43,000 after five. In their upswings they still rise by up to 2.0% and 1.1% a month after month 60. The limit of 1% was set for a runaway and does not allow for the investment cycle of such an order boom.
2. **Met.** Output is 0.10% lower on average over months 6 to 24 and lowest in month 22, by 0.20%. Prices are 0.13% lower and the currency gains 1.96% at once.
3. **Met.** All 32 last. The standard deviation of yearly inflation after the second year is at most 0.31 points in the five countries of the report, in Japan.
4. Open, owner-side.

## Known limits

- With banks this changes nothing, and 4 of 32 members of the full pack stop with them. #1188 stays open for those.
- An enterprise that makes a loss for another reason than its investment also cuts its orders, as with banks.

## Tests

1. An enterprise short of a third of one of three equal months' investment places eight ninths of its orders. One short of all of a month's places two thirds, and the next quarter all.
2. Without banks, a country whose orders are ten times what they were does not see its prices run away.

## Spec changes

- 7.4, money SPEC. The rule's part of a snapshot has the tag 0x3A6E_6F31. `section.investment_rule` is off by default, so no golden moves.

## References

- Chirinko, R. S., S. M. Fazzari and A. P. Meyer (1999). How responsive is business capital formation to its user cost? An exploration with micro data. Journal of Public Economics 74(1). Read as Levy Economics Institute working paper 175.
