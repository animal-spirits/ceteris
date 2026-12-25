# RFC 0604. The write-off threshold from the accounts of failed firms

Status: accepted
Date: 2026-12-25
Design sections: 7.4, 17.1 (P148); ADRs 0112, 0509, 1021
Release: 1.0, P5b (#909)

## Summary

P148 is how much loss an enterprise carries, in months of its base sales, before the rest is written off. RFC 0407 held it at 3 months, a free parameter with no target, until firm exit and credit were in the model. They now are (RFCs 0589, 0590, 0597). This RFC reads the target from the accounts of firms that failed and keeps 3 months.

## Evidence

Laitinen, Lukason and Suvas (2014) follow 558 small and medium firms from six European countries (93 each; failures from 1995 to 2012) over the four years before bankruptcy. Their Table 3 gives medians for four kinds of failure. The loss a firm absorbs is the fall of its equity, a share of its assets; dividing by yearly sales over assets four years before failure gives years of base sales.

| Kind of failure | Firms | Equity / assets, 4 years before | 2 years before | 1 year before | Sales / assets, 4 years before | Loss carried, months of sales: to the last accounts | with one more year like the last |
|---|---|---|---|---|---|---|---|
| 1 | 80 | 13.95% | 11.27% | 1.57% | 3.66 | 0.4 | 0.7 |
| 2 | 72 | 16.02% | 8.28% | 2.20% | 1.58 | 1.0 | 1.5 |
| 3 | 343 | 20.82% | 14.12% | 3.80% | 1.23 | 1.7 | 2.7 |
| 4 | 63 | 15.83% | -34.93% | -47.22% | 0.54 | 14.0 | 16.7 |
| Mean, weighted by firms | 558 | | | | | 2.8 | 3.8 |

The two loss columns bracket the failure date, which falls within the year after the last accounts. The numbers are ratios of medians, not medians of ratios, and equity may already have fallen before the fourth year.

Boata (2019) finds falls of the same size for 1,653 insolvent firms: from 23.2% to -0.4% of assets in France and from 23.3% to -4.8% in Spain between the fourth and the last year, though 20.6% to 16.1% in Germany.

Runs hardly depend on the value. CI pack, border costs doubled, capital, the order rule, entry and exit, fiscal and banks on, month 60:

| P148, months | Price index | Output, 1e12 | Overdrafts written off, share of loans |
|---|---|---|---|
| 1.7 | 1.144 | 6.582 | 0.97% |
| 3 | 1.145 | 6.582 | 0.58% |
| 3.8 | 1.145 | 6.582 | 0.42% |

## Decisions

### D1. What sets P148?

Options:

- A. The literature: 3 months, inside the 2.8 to 3.8 of the mean failed firm, with a band of 1.7 (the most common kind of failure, to the last accounts) to 3.8. P148 leaves the free parameters.
- B. A fit of the share of zombie firms (McGowan, Andrews and Millot 2018), the target RFC 0407 named. It counts firms ten years or older with interest cover below one for three years; the model has cells of firms and no firm age.
- C. The mean of the bracket, 3.3 months. It claims a precision the ratios of medians do not have, and it moves every golden for a change no result shows.

Recommendation: A. A cell stands for many firms, so the mean firm is the right one to match, and the evidence contains the value in use.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-25; replaces ADR 0509.
Row: ADR 1054

## Spec changes

- 17.1, P148: literature, no free degree of freedom; the count falls from 53 to 52.
- econ SPEC, loss write-off and the parameter table.

## References

- Laitinen, E. K., O. Lukason and A. Suvas (2014). Are firm failure processes different? Evidence from seven countries. Investment Management and Financial Innovations 11(4), 212-221. Table 3 and Table 1A.
- Boata, A. (2019). Three indicators can reveal SME insolvency risk up to four years in advance. Allianz Trade, Economic Research, 24 September 2019 (date from the address of the Allianz copy).
