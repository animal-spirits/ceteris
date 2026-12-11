# The exchange-rate rule's rate convention: which way a policy-rate rise moves e_c

Date: 2026-12-11. Issue #1190. Feeds the RFC that corrects the rule of system 231.

## Question

ADR 0228's tests ask that "a policy-rate rise appreciates the currency on impact, then
depreciates it along the rate differential". The built rule (system 231, `fx.rs`) does the
opposite: a higher own rate lowers e_c on impact and keeps lowering it. The money SPEC explains
this as an effect of the anchoring expectation. This study checks whether it is the expectation
or the convention.

## The convention

RFC 0366 fixes e_c as numeraire per unit of c (base parity e_c(0) = 1, "numeraire per unit of c"),
and the code follows it: `fx::step` values the financier's balance as `q_c e_c`, and a deficit
lowers e_c (a depreciation).

ADR 0228 writes the rule as `E[e_c(t+1)] / e_c(t) (1 + i*) - (1 + i_c) = Gamma_c q_c`. The left
side is the expected excess return, in currency c, of holding the numeraire for a month only if
e_c is units of c per numeraire. With the layer's convention, one numeraire unit buys 1 / e_c(t)
of c, earns (1 + i_c), and converts back at E[e_c(t+1)], so the excess return of holding c is

    (1 + i_c) E[e_c(t+1)] / e_c(t) - (1 + i*)

This is the carry the financier is paid for holding the position q_c, as in Gabaix and Maggiori
(2015), where financiers long a currency demand an expected excess return proportional to the
position. Setting it to Gamma_c Q_c with E[e_c(t+1)] = m_c(t-1) gives

    e_c(t) = m_c(t-1) (1 + i_c) / (1 + i* + Gamma_c Q_c)

The code has `m_c (1 + i*) / (1 + i_c + Gamma_c Q_c)`: the two rates are swapped. The position
term keeps its sign under both readings (a long position in c lowers e_c, a deficit depreciates),
so only the response to rates is inverted.

## What the anchoring expectation does with the corrected rule

- Impact: m_c(t-1) is fixed when the rate rises, so e_c rises by (1 + i_c) / (1 + i*): the
  currency appreciates, as ADR 0228 asks and as uncovered interest parity requires.
- After a temporary rise: the expectation has moved only part of the way, so when the rate is back
  at i* the rate falls toward the expectation, reaching it only with no position (Γ_c Q_c = 0):
  it depreciates, as ADR 0228 asks.
- Under a persistent differential the anchoring expectation is always below the rate by the
  differential, which is the expected depreciation parity asks for, but the realised rate keeps
  rising because the expectation follows it (the unit root of RFC 0367). This is the heuristic's
  forecast error, not the convention; heuristic switching (12.2, ADR 0405) is where it would be
  addressed.

The SPEC's reading, that "appreciates on impact needs the heuristics of 12.2", does not hold:
with a fixed expectation, parity alone appreciates the currency on impact.

## Measurement

`ceteris_calibrate::policy_shock::measure` (#1188) on the calibrated CI pack, 100 bp shock to the
largest floating economy (country 30), half-life 3 months, 2 CRN members per arm. This is a
development check, not the gate run (ADR 0621 scores 32 members on the full pack).

| Rule | NEER at h = 0 | Output at h = 12 | Price level at h = 36 |
| --- | --- | --- | --- |
| As built (rates swapped) | -0.00083 (depreciates) | +0.00044 | +0.00015 |
| Corrected | +0.00083 (appreciates) | -0.00029, trough at month 11 | -0.00012 |

Commit 1de12de plus this fix, 2026-12-11. With the corrected rule the output trough, the price
level and the exchange rate on impact take the signs the literature reports (RFC 0451 study).

## Effect on earlier results

- ADR 0407's balance-of-payments gate (RFC 0366 D5, RFC 0367, `p5-bop-gate-2026-11-28.md`) ran
  with monetary policy off, so i_c = i* = 0 and the rule is the same under both readings. Its
  no-go stands and needs no re-measurement; `p5_bop.rs` passes unchanged.
- No golden runs the rule with monetary policy on.
- RFC 0451's pre-registered shock, windows and scoring do not depend on the rule's form; they
  are unchanged.

## References

- Gabaix, X. and Maggiori, M. (2015). International liquidity and exchange rate dynamics.
  Quarterly Journal of Economics 130(3), 1369-1420.
- Dornbusch, R. (1976). Expectations and exchange rate dynamics. Journal of Political Economy
  84(6), 1161-1176.
