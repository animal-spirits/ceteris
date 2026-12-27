# P5a gate report (specs/p5/PLAN.md)

**Open: three measurements on the full pack are missing.** The full pack ran on a Mac with 14 cores,
the CI pack on a Linux host with 4, on 26 and 27 December 2026. Each row says which commit it ran on.

| Item | Asked | Measured | Commit | Met |
|---|---|---|---|---|
| 1 | Every state's matrices close every month and equal its agents' claims | CI pack: 32 states over 1,200 months, in the default model and with the sections of the rate-shock score (`sfc_ci`, `SFC_TICKS=1200`) | 58c09bd0 | CI pack yes, full pack not run |
| 2 | A rise of the policy rate moves output, prices and the currency as RFC 0451 fixed it, 32 members | Full pack: every criterion met, no member stops; output lowest in month 22 at -0.22%, prices -0.11% over months 24 to 48, the dollar up 1.7% at once. CI pack: the same signs, output lowest in month 22 at -0.20% (`policy_shock_ci`) | full 4e3bf56b, CI 90e659b8 | yes |
| 21.2 | No invariant breaks in 100 years | CI pack: 32 runs of 1,200 months with banks. Full pack: 32 runs of 240 months with banks, and 1,200 months without friction after borders ten times dearer | CI 54ad3dec, full 1e9b4080 | CI pack yes, full pack 20 years |
| ADR 1131 | Borders ten times dearer, frictionless, with households that save, output targets and markdowns: prices weighted by sales move by at most 0.42% over the last 50 months, 0.1% a year, on both packs | Full pack 0.38%, 0.09% a year; the largest move of one price was 45-fold, and markets that moved by more than 1% hold 3.5% of sales. CI pack 0.12%, 0.03% a year (`border_report`) | 1e9b4080 | yes |
| #1848 | Calm runs swing less than the record (RFC 0648) | Full pack: 32 runs of 20 years with banks, inflation, growth and policy rates below the record in every one; United States inflation 0.08 points in the middle run and 0.56 in the worst, 1.20 in the record (`swings_report`) | 1e9b4080 | yes |
| ADR 0080 | Every coupling in the tick has a test (`specs/COUPLINGS.md`) | `cargo run -p ceteris-rows -- check` | this one | yes |
| ADR 0354 | Every switch is on by default, has a dated issue or goes | Reviewed 27 December 2026 (`specs/SWITCHES.md`); four kernels have no path from a run, where ADR 0353 allows three | this one | switches yes, kernels one over |
| 19.2 | The tick within its budgets with the P5a sections on | not measured | | |
| 21.2 | No system more than 20% slower than its baseline | P3's figures are at 8015a091 and older (`p3-gate.md`) | | |

What is left runs owner-side on the full pack: item 1 over 1,200 months, `flatness` with the P5a sections on
(`FLATNESS_SECTIONS`), at one thread for its ratio and with every core for the budgets, and the
20% comparison of `p3-gate.md`.

Not in this gate: borders twice as dear and more with currencies, central banks and banks on stop a
run after 6 to 31 years (#1904).
