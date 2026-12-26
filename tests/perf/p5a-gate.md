# P5a gate report (specs/p5/PLAN.md)

**Open.** Measured so far, all on the CI pack, on a 4-core Linux host, 26 December 2026.

| Item | Asked | Measured | Commit | Met |
|---|---|---|---|---|
| 1 | Every state's matrices close every month and equal its agents' claims | 32 states over 1,200 months, in the default model and with the sections of the rate-shock score (`sfc_ci`, `SFC_TICKS=1200`) | 58c09bd0 | yes |
| 2 | A rise of the policy rate moves output, prices and the currency as RFC 0451 fixed it, 32 members | Output lowest in month 22 at -0.20%, prices at -0.13% over months 24 to 48, the currency up at once (`policy_shock_ci`) | 90e659b8 | yes |
| 21.2 | No invariant breaks in 100 years | Four runs of 1,200 months with everything on (RFC 0635); borders ten times dearer for 1,200 months (`border_report`) | 90e659b8 | yes |
| ADR 1131 | Borders ten times dearer, frictionless, with households that save, output targets and markdowns: prices weighted by sales move by at most 0.42% over the last 50 months, 0.1% a year, on the CI pack and on the full pack | CI pack 0.33%, 0.08% a year. The largest move of one price was fivefold, and markets that moved by more than 1% hold 5% of sales. Full pack not run (#985) | 90e659b8 | CI pack yes, full pack open |
| ADR 0080 | Every coupling in the tick has a test (`specs/COUPLINGS.md`) | `cargo run -p ceteris-rows -- check` | 58c09bd0 | yes |
| 19.2 | The tick within its budgets with the P5a sections on | not measured | | |

Still to come: the score and the matrices on the full pack, and the budgets, both on the Mac.
