# The buffer-stock consumption rule: form, expected income and intertemporal MPCs

Status: study, for decision. Date: 2026-12-13. Issue #1345 (P5a; Section 8.6, P37, ADR 0021).
Feeds RFC 0480. The figures below come from a script that simulates the rule month by month
(not committed); no model code was built or run.

Markers: [V] the figure was read on the source page or PDF for this study; [R] recalled and not
checked here.

## Question

Section 8.6 states the rule `C = m ye + lambda (W - w* ye)` with `W` the pop's wealth and `ye`
expected permanent income, and P37 prices it at four free scalars by wealth bracket. P2 runs a
stand-in that the spec calls "m = 1, lambda = 0 (spend current income)" while the code spends the
whole balance. Before the rule is built: is the form identified, can it match the intertemporal
MPCs that 8.6 names as its discipline, how is `ye` formed, and what does each parameter cost?

## Findings

1. Targets. Fagereng, Holm and Natvik (2021, AEJ: Macro 13(4)), Norwegian lottery winners:
   spending out of a windfall 0.523 in the year of the win [V, Tables 3 and 4], then decaying
   to a cumulative response near 0.9 after five years [V, figure]; responses fall with liquid
   assets [V, Table 8]. Auclert, Rognlie and Straub (2024, JPE) summarize the annual iMPC
   matrix as M00 about 0.51 and M10 about 0.18 [V; volume and pages R].
2. The 8.6 form is not identified. With `W` including this month's receipts, the steady state
   is `W / ye = w* + (1 - m) / lambda`, so `m` and `w*` trade off one for one against any
   observed wealth ratio. And with `ye` fixed, the impact response to a one-off transfer equals
   `lambda`: no `lambda` at or below 0.10 a month gives a year-1 iMPC below year 0 together
   with a year-0 iMPC near 0.5. Impact and persistence are one parameter.
3. A Godley and Lavoie (2007, ch. 3) form, `C = alpha1 y + alpha2 A(t-1)`, separates them
   [V, alpha1 0.6, alpha2 0.4 per period]. Keeping expected income gives
   `C = a1 (y - ye) + ye + lambda (A(t-1) - w* ye)`, with `A(t-1)` the balance at the end of
   last month and `y` this month's receipts. The 8.6 form is the case `a1 = lambda` with `w*`
   moved by `(1 - lambda - m) / lambda`, the same `w*` only when `m = 1 - lambda`.
4. For a one-off transfer that bypasses `ye`, the response is closed form:
   `dC(0) = a1`, `dC(t) = lambda (1 - a1) (1 - lambda)^(t-1)`. Averaging over 12 uniform arrival
   months, `a1 = 0.40` and `lambda = 0.035` per month give annual iMPCs 0.503, 0.173, 0.113,
   0.074, 0.048, about 0.91 over five years, and the responses sum to 1. The fitted band is
   a1 0.30 to 0.45, lambda 0.03 to 0.06.
5. If the transfer is fed into `ye` (g = 0.033), year 0 rises to 0.53 to 0.60 depending on
   `w*`, and the five-year sum overshoots 1 at low `w*`. One-off receipts must bypass `ye` for
   the targets to mean what the lottery evidence means.
6. Expected income. Friedman (1957, Table 15) estimates an adaptive weight near 0.4 per year
   [R]; as a continuous rate that is `g = 1 - exp(-0.4 / 12) = 0.033` a month, band 0.014 to
   0.09.
7. Target wealth ratio. In steady state `A = w* ye` and `C = ye`. Household currency and
   deposits over disposable income in the sector accounts (Fed Z.1 B.101, ECB QSA) give a
   per-country `w*` [R, about 10 to 14 months for the US]. It is a mean, not a median, which
   matches one representative rule per country.
8. Comparable agent-based rules: Assenza, Delli Gatti and Grazzini (2015, JEDC) use
   `xi = 0.96, chi = 0.05` [V]; Caiani et al. (2016, JEDC eq. 3.16) use a Godley-Lavoie rule
   [R, table values]. Kaplan, Violante and Weidner (2014): 31.2 percent of US households are
   hand-to-mouth [V], one source of the liquid-wealth gradient that one rule per country leaves
   to a later sensitivity run.
9. Feedback. The marginal response of spending to a sustained change in regular income is
   `a1 + g (1 - a1 - lambda w*)`, about 0.41, against about 0.98 for the P2 stand-in. This is a
   candidate reason, not tested, why the stand-in fails S12's nesting (#1213, #1295).

## Options and recommendation

- Form: the expected-income Godley-Lavoie form of finding 3. It nests 8.6, separates impact from
  persistence, and has a closed-form test.
- `ye`: adaptive at `g` from the literature; one-off transfers bypass it.
- Costs: `a1` and `lambda` free (2 scalars, calibrated to the iMPC targets fixed here), `g`
  literature, `w*` data per country. P37 drops from 4 to 2 free scalars.
- Default: the point `a1 = 1, lambda = 1, w* = 0` spends the whole balance exactly, which is
  what P2 does, so the rule can land without moving a golden. Switching to the calibrated
  values is a named golden move once `w*` and the initial balances come from one series.

## Sources

Fagereng, Holm and Natvik (2021); Auclert, Rognlie and Straub (2024); Godley and Lavoie (2007,
Monetary Economics, ch. 3); Friedman (1957, A Theory of the Consumption Function); Assenza, Delli
Gatti and Grazzini (2015); Caiani, Godin, Caverzasi, Gallegati, Kinsella and Stiglitz (2016);
Kaplan, Violante and Weidner (2014, BPEA); Jappelli and Pistaferri (2014, AEJ: Macro);
Allen and Carroll (2001) and Carroll (2001) on buffer-stock targets [R, not re-read].
