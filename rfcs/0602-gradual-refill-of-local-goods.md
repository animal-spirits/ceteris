# RFC 0602. Enterprises refill their stock of local goods over months

Status: accepted
Date: 2026-12-25
Design sections: 7.3, 8.2, 17.1 (P229); econ SPEC (System 204, Inventory and orders)
Release: 1.0, P5a (#1188)
Research: none of its own; the source is read below

## Summary

Enterprises keep two months of the local goods they use: utilities, construction and services. When a province makes too little of one, they draw on that stock, and the month after they order all of it back. The refill then dwarfs what they use. In ensemble member 1 on the CI pack, one province's users draw 163,000 units in month 150 and order
614,000 to refill. The price follows the orders, supply follows the price, and once the stock is full the orders vanish: local prices that jump 30% a month, up and down, for years. RFC 0170 planned a partial correction of that gap and it was never built. This RFC builds it, for local goods.

## Decisions

### D1. How much of the gap does a month's order close?

Options:

- A. P229 = 40%. In monthly data on about 700 manufacturing firms the median persistence of a stock gap is 0.6 a month (Schuh 1996, in Ramey and West 1999), and a gap lasts 2.5 months on average (Schuh 1996, in Khan and Thomas 2003).
- B. All of it, as now.
- C. 5% to 20% a quarter, as aggregate data say. Khan and Thomas (2003) show that aggregation makes measured adjustment too slow: a model that closes 27% a quarter measures as 15%. An enterprise here stands for the firms of one province and sector, closer to the firm data.

Recommendation: A. Range: 15% (the 6.5 months that Schuh finds in his most aggregated data) to 40%.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1049

What an enterprise needs for its investment is ordered in full (ADR 1048), and stock above the target is used up first, as now. Traded goods keep their order: they travel for months, and the order counts what is on its way (ADR 0170).

### D2. How is it switched on?

`section.local_refill`, off by default, a switch at tick 0. This RFC does not decide the default. The results below cut both ways after a border shock, so the full pack decides: the members that overflowed (#1188) and the border runs (#985), with the switch and without it. On by default it would also move the golden `p2-econ.txt` from month 12 on, which needs an approval of its own.

Decision: taken under the same rule, 2026-12-25.
Row: ADR 1050

## Results

CI pack, the five sections of the policy-shock gate on, no shock, RFC 0601 in; commit of this PR, 2026-12-25:

| Ensemble member | | Off | On |
| --- | --- | --- | --- |
| 1 | world price index, month 180 | 1.29 | 1.20 |
| 1 | local prices that moved over 10% in month 180 | 51 | 0 |
| 27 | world price index, month 120 | 1.13 | 1.12 |
| 27 | local prices that moved over 10% in month 120 | 13 | 2 |

Of the 30 months of member 1 looked at, every sixth of 180, local prices move by over 10% in one with the switch on: four of them, in month 18. With capital, banks and a government account on, border costs times 2 leave the index at month 120 within 1% (1.227 off, 1.235 on). At times 10 the index at month 36 is 3.3 instead of 3.6, and prices still run away later (#985).

At the default price speed there is no cycle to stop, and the switch has a cost. Moves of local prices by over 10% in a month after border costs times 2, all of them rises:

| | Year 1 | Year 2 | Years 3 to 5 | Years 1 to 5 |
| --- | --- | --- | --- | --- |
| Capital off, switch off | 457 | 227 | 385 | 1,069 |
| Capital off, switch on | 104 | 509 | 527 | 1,140 |
| Capital on, switch off | 704 | 667 | 204 | 1,575 |
| Capital on, switch on | 255 | 2,332 | 104 | 2,691 |

Stocks that refill slowly spread the shock's shortages into the second year. Output and the price index move by less than 1% either way.

## Tests

1. Off, a month's order fills the whole gap. On, it fills 40% of it for local goods and all of it for traded ones.
2. A full stock orders nothing either way.
3. The switch survives a snapshot.
4. CI pack, border costs times 2: in the first year fewer local prices jump by more than 10% in a month.

## Spec changes

- 8.2, 14 (the list of switches), 17.1 (P229); econ SPEC, System 204; SWITCHES.

## References

- Khan, A. and J. Thomas (2003). Inventories and the business cycle: an equilibrium analysis of (S,s) policies. NBER working paper 10078.
- Ramey, V. and K. West (1999). Inventories. Handbook of Macroeconomics 1B, chapter 13.
- Schuh, S. (1996). Evidence on the link between firm-level and aggregate inventory behavior. Federal Reserve Board, as read in the two above.
