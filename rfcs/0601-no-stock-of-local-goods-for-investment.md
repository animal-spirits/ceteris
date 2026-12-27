# RFC 0601. Investment buys construction and services as the work uses them

Status: accepted
Date: 2026-12-24
Design sections: 7.4; econ SPEC (System 204, Inventory and orders)
Release: 1.0, P5a (#1188)
Research: none of its own; the runs are below

## Summary

With `section.capital` on, enterprises keep `1 + cover` = 2 months of every good their building projects need, local goods included. Those are utilities, construction and services, which nobody can store. After a month in which a local market falls short, every enterprise orders the
whole stock back at once, on top of the month's work. The price rises on that order, supply answers some months later when the stock is full again, and the price falls: an eight-month cycle that starts in the first month and does not die out where prices adjust fast. This RFC takes the stock away.

## Decisions

### D1. How much of a local good does an enterprise order for its investment?

Options:

- A. The month's need `n_k` at full progress. What it does not get, it does not reorder: the work moves on by the share it did get, and the rest is still in the pipeline. The System of National Accounts says that services "cannot be traded separately from their production" and
  cannot be held in inventories (chapter 6, 6.17 and 6.19), and records a structure built under contract as bought "in stages as the work proceeds" (chapter 10, 10.74).
- B. Two months, as now.
- C. Two months, refilled over several months. It would add a parameter for a stock that does not exist.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1048

Traded goods keep their stock: equipment and materials can be stored, and they travel for months. The buffer of local goods for an enterprise's own production is unchanged (ADR 0020).

## Results

CI pack, no shock, `section.capital` and the order rule on, with monetary, currencies and fx; world price index over its start; commit of this PR, 2026-12-24:

| Ensemble member | Month | Before | After |
| --- | --- | --- | --- |
| 1 | 60 | 1.28 | 1.08 |
| 1 | 180 | 2.71 | 1.29 |
| 27 | 60 | 1.10 | 1.06 |
| 27 | 120 | 1.17 | 1.13 |

Members 1 and 27 are the two whose rate-shock runs overflow on the full pack (#1188). Of member 1's drawn parameters, the price speed alone (0.138 a month, default 0.05) starts the cycle.

The score of the 32-member rate shock on the CI pack goes on #1188, as does the full-pack run.

Known limits:

- Local prices of one country still cycle in member 1 after month 120. Its cause is open (#1188).
- The limits on the price speed count investment as spending that falls when prices rise, where the orders are fixed quantities. For member 1, counting them as fixed lowers the largest stable speed by 13% in one country and 4% in another, raises it by 3% in a third and
  moves it by at most 0.1% in the other 29. The run stays inside the limit either way, so this waits (#1188).
- Border costs times 10 with capital on still ends in runaway prices, later than before: the index at month 36 is 3.6 instead of 5.8 (#985).

Off by default, so no golden moves.

## Tests

1. One more unit of a month's work raises the order of a local good by one unit, and that of a traded good by the months the enterprise stocks.

## Spec changes

- 7.4; econ SPEC, System 204.

## References

- United Nations, European Commission, IMF, OECD and World Bank. System of National Accounts 2008, chapters 6 and 10, read in the United Nations' drafts of the two chapters.
