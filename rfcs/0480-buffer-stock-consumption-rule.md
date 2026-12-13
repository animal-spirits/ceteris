# RFC 0480. The buffer-stock consumption rule: an impact propensity apart from the wealth correction

Status: accepted
Date: 2026-12-13
Design sections: 8.6, 17; specs/econ/SPEC.md Final demand; specs/money/SPEC.md; ADR 0021
Release: 1.0, P5a (#1345)
Research: [The buffer-stock consumption rule: form, expected income and intertemporal MPCs](../docs/research/consumption-rule-2026-12-13.md)

## Summary

Section 8.6 states the consumption rule `C = m ye + lambda (W - w* ye)` and prices it in P37 at
four free scalars. The form is not identified (`m` and `w*` trade off in steady state), and the
impact response to a one-off transfer equals `lambda`, so it cannot match the intertemporal MPCs
that 8.6 names as its discipline. The rule becomes
`C = a1 (y - ye) + ye + lambda (A(t-1) - w* ye)`: an impact propensity `a1` on news in this
month's receipts, spending out of expected income, and a correction of last month's balance
toward a target. The 8.6 form is the case `a1 = lambda`, with its `w*` moved by
`(1 - lambda - m) / lambda` (unchanged only when `m = 1 - lambda`). `a1` and `lambda` are calibrated to the
iMPC targets fixed here, `g` (the speed of `ye`) is from the literature and `w*` is data, so P37
drops to 2 free scalars and the count to 54. The run default is the point that spends the whole
balance, which is what P2 does today, so the rule lands without moving a golden.

## Decisions

### D1. What form does the rule take?

Options:

- A. Keep 8.6: `C = m ye + lambda (W - w* ye)`, `W` the balance including this month's receipts.
- B. Expected-income Godley-Lavoie: `C = a1 (y - ye) + ye + lambda (A(t-1) - w* ye)`, `y` this
  month's receipts, `A(t-1)` the balance at the end of last month; `C` floored at 0 and capped at
  the balance `A(t-1) + y`.
- C. Plain Godley-Lavoie: `C = alpha1 y + alpha2 A(t-1)`, no expected income.

Recommendation: B. Under A the steady state is `W / ye = w* + (1 - m) / lambda`, so `m` and `w*`
are not separately identified, and the impact response is `lambda`, so no `lambda` at or below
0.10 a month gives both a year-0 iMPC near 0.5 and a smaller year 1. B nests A (`a1 = lambda`, B's `w*`
being A's plus `(1 - lambda - m) / lambda`, so the same only when `m = 1 - lambda`), separates impact from persistence, and has a closed-form response to a one-off transfer
(`dC(0) = a1`, `dC(t) = lambda (1 - a1) (1 - lambda)^(t-1)`). C has no expected income, so a
sustained income change is spent at `alpha1` for good and the 2000 world is not a steady state
of the rule.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0705

### D2. How is expected income `ye` formed?

Options:

- A. Adaptive: `ye(t) = ye(t-1) + g (y_reg(t) - ye(t-1))`, `g` from Friedman's adaptive weight
  of about 0.4 a year as a continuous rate, 0.033 a month (band 0.014 to 0.09); one-off
  transfers are left out of `y_reg`; `ye` starts at the first month's regular receipts.
- B. Fixed at the 2000 income.
- C. Rational expectations over the model's own income process.

Recommendation: A. B leaves growth unspent or overspent for decades. C needs a solved income
process per pop that the model does not have and departs from the bounded-rationality rules of
Section 8. With A, a sustained change in regular income is spent at `a1 + g (1 - a1 - lambda w*)`
at the margin, about 0.41, and the lottery evidence keeps its meaning because one-off receipts
do not move `ye`.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0706

### D3. What does each parameter cost, and at what values?

Options:

- A. As P37 today: `m`, `lambda` and `w*` free by wealth bracket, 4 scalars.
- B. One rule per country. `a1` and `lambda` free, calibrated to annual iMPCs fixed in advance:
  0.52, 0.18, 0.11, 0.07, 0.05 for years 0 to 4 and a five-year sum of about 0.9 (Fagereng, Holm
  and Natvik 2021; Auclert, Rognlie and Straub 2024), with a one-off transfer averaged over 12
  arrival months. The literature fit, `a1 = 0.40` and `lambda = 0.035` a month (bands 0.30 to
  0.45 and 0.03 to 0.06), is the starting point. `g` is a literature row. `w*` is data per
  country: household currency and deposits over monthly disposable income in the sector
  accounts, from the same series that sets the pops' initial balances, so the 2000 world is a
  steady state of the rule.
- C. As B with `a1` by education level.

Recommendation: B. Pops carry no wealth brackets, and one representative rule per country
matches the sector-account mean that `w*` reads. A and C spend scalars on heterogeneity that the
model has no state to carry; an education tilt is a sensitivity run, not a row. B costs 2 free
scalars, 2 fewer than P37 today.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0707

### D4. Which spending does the rule set?

Options:

- A. The pop's total spending, split as today over the households' PIGL share and the government
  and investment fixed shares (ADRs 0301, 0303), until governments and investment have their own
  budgets.
- B. Household consumption only, with the government and investment shares paid out of this
  month's receipts.

Recommendation: A for now. In P2 to P5a the pop's balance is the country's absorption (income
plus the transfer D_c, ADR 0303), and the government and investment demanders have no money of
their own. B splits one balance between a smoothing household and two pass-through demanders,
moves today's results even at the spend-all point (leftover balances would belong to the
household alone), and is undone when the fiscal follow-ups give governments budgets. When the
government and investment shares leave the pop, the rule covers households alone with no change
to its form. With capital on (system 234) enterprises buy the investment goods and the pop keeps
its investment share of what it is given unspent; the rule's saving is then the pop's only
saving, so `C` is grossed up by that share and spent in full on the household and government
shares, and `A / ye` still tends to `w*`. Keeping the share out of `C` as well would raise the
steady state to `w* + s / ((1 - s) lambda)` for an investment share `s` (amended after review,
2026-12-13).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0708

### D5. What is the run default?

Options:

- A. The spend-all point `a1 = 1, lambda = 1, w* = 0`, at which `C = A(t-1) + y`, the whole
  balance, exactly as P2 spends today (with capital on, off keeps the investment share as today
  and the section at this point spends the whole balance, D4). The rule is a section,
  `section.consumption`, off by default (off is the spend-all point and carries no state); a
  tick-0 switch turns it on at the literature start of D3, `a1 = 0.40`, `lambda = 0.035` and
  `g` of D2, with `w* = 0` until a tick-0 edit sets it, since the data value waits on #1346;
  tick-0 parameter edits set P37. The calibrated values become the
  default, the section on, in a named golden move once `w*` and the initial balances come from
  one series in the pack.
- B. The literature fit now, with `w*` from a placeholder ratio.

Recommendation: A. It keeps every golden and acceptance test bit-identical and adds no state to
a default snapshot, and the section is reachable from a run with a switch-on test, so it is
wired, not parked (ADRs 0353, 0419); as an off-by-default switch it carries a dated issue
(#1346, ADR 0354). B moves goldens on a placeholder `w*` that does not match the
initial balances, so every country starts out of steady state. The current spec's stand-in,
"m = 1, lambda = 0 (spend current income)", does not describe the code, which spends the whole
balance; A states what the code does. With the section on, the code computes `C` as the
balance less the three deviations from that point, so the spend-all values stay exact:
`C = (A(t-1) + y) - (1 - a1)(y - ye) - (1 - lambda) A(t-1) - lambda w* ye`.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0709

## Spec changes

- 8.6: the rule's form, expected income, costs, scope and default (ADRs 0705 to 0709).
- 17: P37 becomes `a1`, `lambda` (free, 2), `g` and `w*` its literature and data parts; the
  count falls to 54.
- specs/econ/SPEC.md Final demand: each pop spends the rule's `C`, at the spend-all default the
  whole balance.
- specs/money/SPEC.md: gate item 3 matches the iMPC targets of D3.

## Shortcuts

- Until the ledger has a flow kind for one-off transfers, every receipt is regular and moves
  `ye` (#1347). A transfer's impact response is then `a1 + g (1 - a1 - lambda w*)`, 0.408 at
  `g = 0.033` and `w* = 10` rather than 0.40, so the calibration and the matched-MPC comparison
  (#1346, #736) wait on #1347, and the iMPC tests feed the transfer past `ye` (`g = 0`).
- Government and investment demand stay inside the pop's spending until they have budgets of
  their own (D4, #1348).
- The calibrated default waits on `w*` and the initial balances from one sector-accounts series
  in the pack, an owner-side build (#1346).

## Tests

1. With the section off the run is bit-identical to today (goldens unchanged); with it on at
   the spend-all values, `C` equals the balance exactly for arbitrary `y`, `A(t-1)` and `ye`,
   and with capital off the run equals the section off bit for bit.
2. With `g = 0` and a one-off transfer, the monthly response matches the closed form of D1 to
   1e-12, and the annual iMPCs over 12 arrival months match 0.503, 0.173, 0.113, 0.074, 0.048
   to 0.005 at `a1 = 0.40, lambda = 0.035`.
3. Responses to a transfer sum to 1 over a long horizon.
4. With constant regular income, `A / ye` converges to `w*` and `C` to `ye`.
5. Splitting a pop in two with the same per-person state leaves aggregate spending unchanged.
6. State and journal hashes are bit-identical across thread counts, and across a snapshot and
   restore, with `section.consumption` on.
7. With capital on, what the pop is given less the investment share it keeps is `C` to 1e-9,
   and a run with both sections on is the same across thread counts.

## Consequences

- P37 loses 2 free scalars; the 1.0 count falls from 56 to 54 (cap and ceiling 60).
- With the section on, each pop gains two state values in a tagged snapshot section: its
  balance after last month's spending and `ye`. A default snapshot is unchanged.
- The S12 nesting test (#1295) and the HANK matched-MPC gate (#736) run under the calibrated
  rule of D3.
