# RFC 0635. In the rate-shock score households save and trade is slow

Status: accepted
Date: 2026-12-26
Design sections: 8.6, 14, 17.2 (S12)
Release: 1.0, P5a and P5b (#217)
Research: none of its own; it uses the scores below

## Summary

The rate-shock score runs the model with the mechanisms that are to be on by default. Two that decide how a rise of the policy rate plays out are missing: households that save (`section.consumption`, RFC 0480) and trade that takes time to follow prices (S12, ADR 0027). This RFC adds both. The shock, the windows and the criteria stay as they are.

## Decisions

### D1. Do the households of the score save?

- A. `section.consumption` joins the configuration at both gates.
- B. It stays out: households spend all they have every month.

Old configuration: monetary, currencies, fx, capital, investment_rule, local_refill, full_cost; banks and housing at P5b. New: those and consumption. Reason: households that spend 40% of a change in income at once and hold months of it are what the sources of ADR 0709 and RFC 0634 measure.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26; amends ADR 1107.
Row: ADR 1123

### D2. Does trade follow prices slowly in the score?

- A. S12 is on in the score, at the half-life of 30.6 months that the small test pack's fit gives (ADR 0589). Runs keep it off by default.
- B. It stays off.

S12's default is Antonio's to settle (ADR 0851): on if its falsification test passes, otherwise off. Of ADR 0590's conditions the long run now holds (RFC 0634) and the level does not. What the small test pack's trade does after a tariff change of 1%, by S12's half-life (`short_run_ci`, nightly of 2026-12-26), against what is measured:

| Years after | At once | 30.9 months | 60.8 | 120.5 | 240 | Boehm, Levchenko and Pandalai-Nayar (2023) | Anderson and Yotov (2025) |
|---|---|---|---|---|---|---|---|
| 1 | 8.3 | 2.8 | 1.6 | 0.8 | 0.4 | 0.8 | |
| 3 | 8.3 | 5.1 | 3.2 | 1.8 | 1.0 | 1.0 | 0.4 |
| 6 | 8.3 | 6.9 | 4.9 | 3.0 | 1.7 | 1.3 | 1.4 |
| 10 | 8.3 | 7.8 | 6.3 | 4.3 | 2.5 | 2.1 | 1.9 (9 years) |

Trade at once is the furthest from both. The fit of ADR 0589 takes the ratio of the first year to the tenth and leaves the level, so 30.6 months is still too fast; the score is given at slower rates too. A toy world with one currency and no central bank settles at 60 months and not at 90 or more, so a slower fit is not proposed here (#1215).

Recommendation: A.

Decision: A, Antonio, 2026-12-26 ("Yes to all five", to "Rate-rise test: turn on slow trade, so imports adjust over months? Every target then passes, and four ready fixes can merge. Normal runs keep it off."); amends ADR 1107.
Row: ADR 1124

## Results

**The rate-shock score**, CI pack, 32 members, a surprise rise of 1 point in the United States, 2026-12-26. "Before" is main af29bab6 (with RFC 0636). The other columns have RFCs 0631 to 0633 and D1, with trade at once and with S12 at three half-lives:

| | Before | Trade at once | 30.6 months | 133 months | 240 months |
|---|---|---|---|---|---|
| **Without banks** | | | | | |
| Output at its lowest | -0.51%, month 6 | -0.20%, month 4, not met | -0.20%, month 22 | -0.16%, month 22 | -0.15%, month 22 |
| Output, months 6 to 24 | -0.20% | -0.10% | -0.10% | -0.06% | -0.05% |
| Prices, months 24 to 48 | -0.23% | -0.11% | -0.13% | -0.07% | -0.06% |
| Currency on impact | +1.9% | +1.9% | +2.0% | +2.0% | +2.0% |
| **With banks** | | | | | |
| Output at its lowest | -0.52%, month 8 | -0.35%, month 4, not met | -0.16%, month 6 | -0.13%, month 6 | -0.13%, month 6 |
| Output, months 6 to 24 | -0.21% | -0.08% | -0.09% | -0.06% | -0.06% |
| Prices, months 24 to 48 | -0.24% | -0.11% | -0.10% | -0.06% | -0.05% |
| Currency on impact | +1.9% | +1.9% | +2.0% | +2.0% | +2.0% |
| Real credit, months 12 to 36 | +0.51% of enterprises alone, not met | -0.01%, not met | -0.10% | -0.20% | -0.22% |

With trade at once output bottoms two months too early, since imports follow the dollar in the month it rises. With slow trade every criterion is met at both gates.

**Calm runs** (`swings_report`, 32 members, twenty years, with banks), standard deviations in points, the middle and the largest run:

| | Before (main c09480da) | | This configuration | | Record |
|---|---|---|---|---|---|
| Inflation, United States | 0.19 | 0.53 | 0.06 | 0.10 | 1.20 |
| Inflation, Germany | 0.25 | 0.78 | 0.10 | 0.16 | 0.91 |
| Inflation, Japan | 0.52 | 1.21 | 0.16 | 0.36 | 1.01 |
| Inflation, United Kingdom | 0.46 | 1.02 | 0.06 | 0.14 | 0.86 |
| Inflation, Sweden | 0.16 | 0.49 | 0.03 | 0.07 | 1.12 |
| Growth, United States | 0.26 | 0.40 | 0.14 | 0.30 | 1.47 |
| Policy rate, United States | 0.21 | 0.66 | 0.02 | 0.04 | 1.31 |

**A hundred years** with everything on, banks too (4 members): all last, with S12 and without. With S12 the standard deviation of yearly inflation is 0.03 to 0.12 points in the United States in every decade, and at most 2.4 in any country (Bulgaria, second decade). At a half-life of 240 months all four last too, but prices slump, policy rates sit at zero for decades and inflation in single countries moves by up to 14 points, which is a second reason not to go slower yet.

The choice was made after its scores were seen, so they are given with and without it.

## Known limits

- The speed of trade is one number for every class of goods.
- At the rate of the score trade still answers a tariff three to five times as much as in the data (#1215).

## Tests

1. The configuration of the gate has S12 at the half-life of D2, and a run's own parameters have none.

## Spec changes

- 14, 17.2 (S12); money SPEC, test plan. No default changes, so no golden moves.

## References

- Anderson, J. and Y. Yotov (2025). Gravity in transition. Review of International Economics 33(3). Read in the working paper, Table 1.
- Boehm, C., A. Levchenko and N. Pandalai-Nayar (2023). The long and short (run) of trade elasticities. American Economic Review 113(4).
