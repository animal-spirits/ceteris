# RFC 0618. Stocks of local goods refill over months in the gate, then by default

Status: accepted
Date: 2026-12-25
Design sections: 8.2, 14, 15.5; econ SPEC (System 204, Inventory and orders); money SPEC (test plan); settles RFC 0602 D2
Release: 1.0, P5a (#1188)
Research: none of its own

## Summary

Enterprises keep two months of the utilities, construction and services they use, and order any gap back at once unless `section.local_refill` is on (RFC 0602). That switch has been off until runs decide. They now do. On the CI pack ensemble member 1 stops in month 236 with every section on, and the cause is this stock: builders and service companies in
Malta reorder three times each change in their sales, their output swings eight to one, they pile up overdrafts, the currency loses its value and the ledger overflows. With the switch on Malta stays calm. On the full pack the 32-member rate shock stops for the same reason or one like it: in member 1 one small country holds nearly all of the world's price rise. This RFC puts the switch in the
configuration of the gate and makes it the default at the next approval of the goldens.

## Decisions

### D1. What happens to the stock of local goods?

Let `rho` be the largest eigenvalue of a province's use of local goods in making local goods, `y` their output, `D` what everyone else buys and `g` the part of a stock gap that a month's order closes. With two months of stock, output next month is `D + rho y` plus the order for the stock, `g (2 rho y - h)`. Shocks die out at a rate `sqrt(rho (1 + g))` a month when the path swings.

Options:

- A. Close P229 = 40% of the gap a month (RFC 0602, ADR 1049).
- B. Close all of it, as now without the switch. In Malta `rho` is 0.43 (the CI pack's countries run from 0.22 to 0.57), so a swing keeps 92% of its size each month, and little else has to push for it to grow. At 40% it keeps 77%.
- C. Keep no stock, since nobody can store a service, as RFC 0601 has it for investment. Tried and dropped: supply is set by the labour hired at the start of the month, so any month in which demand is higher is a shortage; with no reserve the shortage cuts output, the cut lowers the labour hired next, and Malta's output falls to 4% of potential within four years. The reserve stands for what the model leaves out: people work longer hours, and customers wait.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1086

### D2. Where is it on?

Options:

- A. In the configuration of the rate-shock gate and the reports that share it (`policy_shock::SECTIONS`) now, and by default at the next approval of the goldens, since it moves `p2-econ.txt` from month 12 on.
- B. On the full pack's word alone, as RFC 0602 had it. The full pack ran on 2026-12-25 without the switch in its two 32-member scores, and both stopped: in member 3 at month 49, and with banks in member 2 at month 59.

Recommendation: A. The shock, the windows and the criteria of the gate do not change. The run that failed is on record (#1188), and the next one says whether this was the cause there too.

Decision: A, recommended, taken under the same rule, 2026-12-25.
Row: ADR 1087, which supersedes ADR 1050

## Results

CI pack, ensemble members of `register_priors`, the sections of the gate with banks, entry and exit and housing; commit of this PR, 2026-12-25.

Member 1 to month 240, Malta:

| | At once | 40% a month |
|---|---|---|
| Stops | month 236, ledger overflow | does not stop |
| Consumer prices over month 1's, month 144 | 1.79 | 1.03 |
| Overdrafts of its enterprises over a month's wages, month 133 and month 132 | 1.6 | 0.03 |

Ten years of 32 countries, `|d ln CPI|` over twelve months:

| Member | | Moves over 10%, of 320 | Over 25% | Largest | Mean spread of employment over time |
|---|---|---|---|---|---|
| 0 | at once | 0 | 0 | 0.04 | 0.0168 |
| | 40% | 0 | 0 | 0.04 | 0.0167 |
| 1 | at once | 1 | 0 | 0.10 | 0.0194 |
| | 40% | 0 | 0 | 0.06 | 0.0151 |
| 2 | at once | 0 | 0 | 0.08 | 0.0200 |
| | 40% | 0 | 0 | 0.07 | 0.0183 |
| 3 | at once | 26 | 5 | 0.48 | 0.0330 |
| | 40% | 17 | 2 | 0.32 | 0.0312 |

What else was tried on Malta, and did not help: letting its people work in any of its councils; the investment that enterprises give up when they are short of money (RFC 0597), taken out or remembered from quarter to quarter.

Rate-shock score, 32 members on the CI pack, the shock on the United States: every criterion is met. The largest fall of output is 0.150% in month 10 (at least 0.1% is asked; the last score with stocks refilled at once, which had banks on, gave 0.149% in month 10), and prices are 0.11% lower after four years.

Known limits: member 3 draws a price speed eight times the default (0.40 a month) and an elasticity of demand of 0.11. With the switch on it runs to month 240, but Malta's prices rise ninefold and Belgium's by a third in some years. Whether such a draw is plausible is for the calibration (P9) to say.

## Tests

1. RFC 0602's.
2. The rate-shock score on the CI pack with the new configuration.

## Spec changes

- 8.2; econ SPEC, System 204; money SPEC, the policy-shock test; SWITCHES.

## References

- RFC 0602's.
