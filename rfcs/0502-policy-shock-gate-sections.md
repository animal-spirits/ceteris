# RFC 0502. The policy-shock gate runs the investment rule, and reads the shocked numeraire's rate

Status: accepted
Date: 2026-12-15
Design sections: 9.2, 14.5, 21.1; amends ADR 0619 (RFC 0451 D1)
Release: P5a, gate item 2 (#1188)
Research: none (the Mac's diagnosis of the zero response on #1188, and the measure's own algebra)

## Summary

RFC 0451 D1 runs the policy-rate shock on the P5a gate configuration with `section.monetary`,
`section.currencies` and `section.fx` on. In that configuration the policy rate reaches the
economy only through the exchange-rate rule: investment reads the rate through
`investment_rule::cost_of_capital` (system 234), and the investment rule needs
`section.investment_rule` over `section.capital`, neither of which the gate switches on. The Mac's
run on the full pack (2026-12-15, seeds 5 and 27) gave an output response of exactly zero. With
both sections on, seed 5's output falls (trough -0.00103 at h 12) and its prices fall, meeting the
output and price criteria; the two exchange-rate criteria are not met (no appreciation on impact,
the largest appreciation at h 48). The shocked country, the United States (226), is the
numeraire, which raised the question whether the exchange-rate criteria can be read at all.

This RFC adds the two sections to the gate (D1) and keeps the exchange-rate measure and its
criteria (D2): the nominal effective rate is a mean of cross rates, so the numeraire carries no
special reading, and the misses are the model's result for the shock RFC 0451 chose. Seed 27
fails in its baseline arm as well (a ledger overflow from the currency-block instability at
gain_share 0.978) and is outside this RFC.

## Decisions

### D1. The gate's sections

Options:

- A. Keep ADR 0619's three sections: the rate moves only the exchange rate, so output and credit
  answer through trade alone; the Mac measured an exact zero output response, which no setting of
  the criteria can read as a transmission the item asks for.
- B. Add `section.capital` and `section.investment_rule`, in that order after `section.fx`: the
  rate reaches demand through the cost of capital, the channel every study RFC 0451 D2 cites
  identifies (CEE 1999; Gertler and Karadi 2015), and the configuration P5a builds for it.
- C. Switch on every section the pack supports: runs channels the item does not name and whose own
  gates are open, so a pass or a miss could not be laid to the monetary channel.

Recommendation: B, because it is the smallest configuration in which the rate has a path to
demand, the path the literature behind the windows measures, and the one the Mac's run shows
moving output and prices with the predicted signs and timing.

Decision: B, under Antonio's standing rule (ADR 0528) and his "Write the RFC", 2026-12-15.
Row: ADR 0769

### D2. The exchange-rate criteria when the shocked country is the numeraire

The measure is `neer = sum_j w_j (ln e_c - ln e_j)` on base-year trade weights, `e` numeraire per
unit. Renaming the numeraire adds one constant to every `ln e`, which cancels in each term, so the
measure is the trade-weighted mean of the cross rates `e_c / e_j` whatever the numeraire. For the
numeraire `ln e_c` is 0 at every tick, and the measure is minus the weighted mean of the partners'
moves: the same quantity, not a degenerate one.

Options:

- A. Keep RFC 0451 D2's measure, windows and shocked country. The criteria read the cross rates
  the studies report for a United States shock (the broad dollar index; Eichenbaum and Evans 1995,
  Scholl and Uhlig 2008, Grundler, Mayer and Scharler 2023). The misses stand as the gate's
  result and their cause is diagnosed under its own issue (#1433).
- B. Shock the largest floating economy that is not the numeraire: the evidence D1 of RFC 0451
  rests on is measured for the United States; a shock elsewhere is scored against windows no study
  measured there, and it is chosen after seeing a miss.
- C. Score the exchange rate on floating partners only, dropping currencies pegged to the dollar:
  the measured dollar indices include pegged partners, so the criterion would no longer read what
  the studies measured, and it too is chosen after seeing a miss.

Recommendation: A, because the numeraire does not change what the measure reads, so nothing about
the criterion was wrong; changing the country or the partner set after a miss would move a pass
criterion to fit a result, which the development laws forbid without a measurement error, and
there is none.

Decision: A, under Antonio's standing rule (ADR 0528) and his "Write the RFC", 2026-12-15.
Row: ADR 0770

## Pass criteria

RFC 0451's windows, thresholds, scoring and ensemble are unchanged. The gate configuration is
ADR 0619's with the two sections of D1 added; the shock, its size, month and half-life are
unchanged.

## Implementation

`policy_shock::SECTIONS` adds `section.capital` and `section.investment_rule` after
`section.fx`; `logs` switches all five at tick 0 in both arms. A test checks that on the fixture
world the shock moves output in the first year with the investment rule on, and that the
measure is the same when the numeraire is renamed. The gate run on the full pack is the Mac's,
after merge (#1188).

## Spec changes

- specs/money/SPEC.md, the P5a policy-shock test row: the five sections.
- specs/p5/PLAN.md, gate P5a item 2: the five sections, pointing to this RFC.
