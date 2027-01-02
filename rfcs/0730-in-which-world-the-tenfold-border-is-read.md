# RFC 0730. In which world borders ten times as dear are read

Status: proposed
Date: 2027-01-02
Design sections: 15.7; ADRs 0364, 0407, 0765, 0766, 1132
Release: 1.0, P4 (#2042)

## Summary

One line of P4's literature check makes every border ten times as dear. The run has to last 1,500 months, prices may rise by 7% at most, and the middle country's loss must be between half and twice what the gains formula says. It misses: on the full pack the run stops in month 266. What stops it is household debt. The benchmark's world has neither savings nor a limit on borrowing, so after five years households owe 2.3 times all the money there was at the start, and prices follow what they spend.

This RFC proposes to read the line where households save, enterprises make what they expect to sell, and prices carry markdowns. P5a's border test reads that world already (ADR 1132). **The line still misses there, and no limit changes.** On the CI pack the loss moves away from its limit in that world, 3.46 times the formula's against 2.23 today. Prices move nearer to theirs, a highest level of 1.21 against 5.17.

## Evidence

CI pack, commit 1117519cd, borders ten times as dear:

| | Months | Highest prices | Middle country's loss over the formula's | Countries |
|---|---|---|---|---|
| Asked | 1,500 | 1.07 | 0.5 to 2 | |
| Today's world | 1,500 | 5.17 | 2.23 | 23 |
| With savings, expected sales and markdowns | 1,500 | 1.21 | 3.46 | 30 |
| The same, read in month 600 | 600 | 1.21 | 3.31 | 26 |
| and new machines that need less of what is dear (RFC 0727) | 600 | 1.20 | 1.53 | 28 |
| and border costs by size (RFC 0729, proposed, slope 0.17) | 600 | 1.20 | 3.38 | 24 |
| and both | 600 | 1.19 | 1.42 | 26 |

**The gains formula assumes that everyone keeps their job.** It compares two economies at full work with balanced trade (Arkolakis, Costinot and Rodríguez-Clare 2012). In the world with savings 11 countries of 32 still have 99% of their jobs after 50 years, and the middle one of them loses 1.48 times what the formula says. In 15 others the middle one loses 3.9 times. The last six can't be compared in that month: Croatia, Hungary, Latvia, Slovakia and Slovenia have households that earn less than nothing in that month, as the losses of enterprises and merchants fall on them, and Estonia buys a good from home in one run and not in the other. In month 1,500, which the table shows, 30 countries can be compared. Estonia has none of its jobs left, Cyprus 3%, Bulgaria 12% and Portugal 13%.

**Fixed recipes are behind the lost jobs.** An enterprise needs as much of every part as in 2000, however dear. Where parts come from abroad at ten times the border cost, what it sells is worth less than what it uses, and no wage is low enough to keep it open. That is inferred from what the next run does, and not measured enterprise by enterprise. Machines that need less of what is dear (RFC 0727, its speed and elasticity from published estimates, off by default) bring the middle country to 1.53 times the formula.

**The 7% on prices isn't from the record.** It was set for a build of the currency layer on a small test world, with a price rule that ties prices to money and has since been left (ADRs 0407 and 0414). That world made 1% less at its lowest. Here the world makes 19% less in month 12 with the same money, and prices stand 19% higher in that month. By month 60 they are 1% below their start, and they end 4% above it.

## Decisions

### D1. In which world is the line read?

- A. Today's: no savings, and no limit on what households borrow.
- B. With `section.consumption`, `section.output_target` and `section.markdowns`, as P5a's border test (ADR 1132). Today's world stays printed beside it.
- C. B with new machines too.

Recommendation: B. It's the world that the other border test reads, and the formula's balanced trade can't hold where debt grows without end. C waits until RFC 0727 is on by default, which its own limits decide.

### D2. Over which countries is the loss compared?

- A. All that ICIO has, as today. The countries where work stays within 1% are printed beside them.
- B. Only those where work stays within 1%, since the formula speaks of them alone. Then the line would no longer see that small countries lose all their jobs, which is the fault.

Recommendation: A, and the limits of 0.5 and 2 stay.

### D3. What about the 7% on prices?

It stays. It is a line of a gate, so a change is the owner's. What the numbers say: a world that makes 19% less with the same money can't keep its prices within 7%, and the 7% comes from another model.

## Known limits

- All of it is the CI pack. The full pack takes its turn on the Mac with the report test `border_x10_with_savings_is_reported`.
- The first year's 19% is the jump itself: goods on order no longer come, and enterprises stop for want of them. Nobody has seen borders get ten times as dear overnight, so no record says how large it should be.
- The rows with 600 months stop before the 1,500 that the line asks.

## References

- Arkolakis, C., Costinot, A. and Rodríguez-Clare, A. (2012). New trade models, same old gains? American Economic Review 102(1), 94 to 130.
- RFCs 0350, 0366, 0368, 0500, 0727.
