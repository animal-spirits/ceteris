# RFC 0629. A run with investment starts in its steady state

Status: accepted
Date: 2026-12-26
Design sections: 7.4, 9.5; econ SPEC (Income, Transfers), money SPEC (Tick)
Release: 1.0, P5a (#1848, #217)
Research: none of its own; the source is read below

## Summary

With `section.capital` on, every run opens with a boom and a bust that no shock causes. In the first month enterprises in the United States pay for 1.8 months of investment and go into debt, prices jump by 0.6%, and in some runs the policy rate climbs to 7.5% and falls to zero by month 18. The rate-shock score reads a shock in month 12, so it measures the answer to a rate rise in the middle of that. Three gaps between the calibrated state and the state with investment cause it, and this RFC closes them. Capital is off by default.

## Decisions

### D1. What do enterprises hold when they start to pay for investment?

An enterprise keeps `COVER + L` months of the traded goods it uses, L the months they travel. It opens with that stock for its output and with none for its investment, so its first order is the month's work and the whole stock at once.

- A. It opens with the stock for its investment as well.
- B. The stock is built over some months. This is demand that the calibrated state does not have, spread thinner.

Recommendation: A, as for the stocks for output.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1114

### D2. What income do the transfers between countries scale with?

A country's transfer is its current-account deficit over its GDP in 2000 times its national income (ADRs 0100, 0315). The code reads its pops' income. Once enterprises keep part of their profits for investment, that income falls by what they keep, about a quarter, and the transfers with it, though GDP has not changed. The United States then lacks 8 billion dollars a month, 1% of its output, for the imports it still buys.

- A. National income is the pops' income and what enterprises keep for the month's investment, both of this month.
- B. The transfers scale with value added. The world and the calibration without capital would move as well.

Recommendation: A: what a corporation retains is part of national income.

Decision: A, recommended, taken under the same rule, 2026-12-26; amends ADR 0315.
Row: ADR 1115

### D3. What part of an enterprise's profit is its foreign owners'?

The calibration counts as income from abroad the foreign-owned share of the whole profit (ADR 0310), and each country's trade balance is its current account less that income. With capital on the owners abroad receive their share of what is left after investment, about a third of it, and the calibrated trade no longer balances. The balance of payments counts what a foreign affiliate retains as paid to its owners and invested back (BPM6 11.34, 11.40).

- A. The owners abroad receive their share of the profit before the month's investment, at most what the enterprise pays out. The owners at home pay for the investment.
- B. The present rule, with the trade balances calibrated to it. That needs a second calibration for runs with capital.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-26; extends ADR 0310.
Row: ADR 1116

## Results

CI pack, the sections of the rate-shock gate, 2026-12-26.

**The first two years**, United States, no shock, no banks, parameters at their centre. Prices open at 1.017:

| | Prices, month 3 | Prices, month 24 | Household money, month 24 against month 0 |
|---|---|---|---|
| Before | 1.024 | 0.995 | -30% |
| D1 | 1.017 | 0.993 | -29% |
| D1 and D2 | 1.017 | 1.010 | -9% |
| D1, D2 and D3 | 1.017 | 1.015 | -5% |

**Calm runs** (`swings_report`, 32 members, twenty years, with banks and RFC 0628), standard deviations in points, the middle and the largest run:

| | Before | | With this RFC | | Record |
|---|---|---|---|---|---|
| Inflation, United States | 0.53 | 1.29 | 0.19 | 0.53 | 1.20 |
| Inflation, Germany | 0.72 | 2.21 | 0.25 | 0.78 | 0.91 |
| Inflation, Japan | 0.82 | 1.83 | 0.52 | 1.21 | 1.01 |
| Inflation, United Kingdom | 0.64 | 1.58 | 0.46 | 1.02 | 0.86 |
| Inflation, Sweden | 0.42 | 1.10 | 0.16 | 0.49 | 1.12 |
| Growth, United States | 0.71 | 1.06 | 0.26 | 0.40 | 1.47 |
| Policy rate, United States | 0.55 | 1.09 | 0.21 | 0.66 | 1.31 |

Nothing drives these runs, so less is better: the record holds the shocks as well. Germany's largest run no longer swings more than the record. Japan's and the United Kingdom's still do, by a fifth.

**The rate-shock score** (32 members, a surprise rise of 1 point in the United States):

| | Without banks | | With banks and RFC 0628 | |
|---|---|---|---|---|
| | Before (RFC 0626) | With this RFC | Before | With this RFC |
| Output at its lowest | -0.80%, month 8 | -0.51%, month 6 | -0.90%, month 9 | -0.51%, month 6 |
| Output, months 6 to 24 | -0.20% | -0.16% | -0.20% | -0.17% |
| Prices, months 24 to 48 | -0.12% | -0.03% | -0.005%, not met | -0.02% |
| Currency on impact | +1.8% | +1.9% | +1.8% | +1.9% |
| Real credit of enterprises, months 12 to 36 | | | -0.10% | +0.25%, not met |

P5a's criteria are all met. At P5b prices now meet theirs and credit does not: the bust that fell in the window had lowered it. Prices fall by half a percent within half a year, sooner than in the data, and debt follows them slowly, so what is owed is worth more. This is open under #217; the shock, the windows and the criteria stay as they are.

## Known limits

- BPM6 takes the consumption of fixed capital off an affiliate's earnings (11.45). The calibration does not, so income from abroad is too large in it by the wear of what foreigners own, with capital on or off.
- With banks on, the profit of a month includes what the enterprise borrowed in the month before, and the owners abroad receive their share of that too.
- With the fiscal system on, the taxes on profits and on trade are not in the income that the transfers scale with either (#1860).

## Tests

1. In the first month with capital on an enterprise orders one month's work of each traded good more than without, to 2%.
2. Each country's net transfers and its net income from abroad in the first month are the same with capital on and off, to 3% of the largest.
3. The first two years with capital on, the rate-shock score at both gates and the swings of 32 calm runs.

## Spec changes

- 7.4 (ADR 1114), 9.5 (ADR 1115); econ SPEC (Income, ADR 1116; Transfers). No golden has capital on, so none moves.

## References

- International Monetary Fund (2009). Balance of payments and international investment position manual, sixth edition (BPM6), chapter 11.
