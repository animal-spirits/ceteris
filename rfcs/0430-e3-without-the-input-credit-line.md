# RFC 0430. E3 without the credit line on traded input orders

Status: accepted
Date: 2026-12-05
Design sections: 8.2, 9; econ SPEC E3 package; trade SPEC Money-anchored rule
Release: 1.0, P5 (#999; from #942, blocks #561)
Research: [e3-credit-line-border-2026-12-05.md](../docs/research/e3-credit-line-border-2026-12-05.md)

## Summary

ADR 0344 limits an enterprise's traded input orders under the E3 package to its cash plus one
loss cap. On the 2000 pack that line turns border x1.1 into a permanent stop of production in
import-dependent provinces: firms reach the line, their orders are cut, output swings period 2
with a growing amplitude and stops at 0, and a firm at the line that sells nothing cannot leave
it. The stopped cells then climb without bound under the anchored rule, the run overflows the
ledger (main f1e695fa) and, before the wage floors, gave EU27 welfare of -2317.6% and a G3
correlation of -0.653 (#942). Without the line the same run settles and G3 and F3 pass with the
values of the anchor-off rule (G3 0 wrong, median 1.161, correlation 0.985; EU27 -2.151%). On the
fixture that motivated the line the x10 ensemble keeps its count (31 of 32, as on main). This RFC
withdraws the line and keeps the other two parts of the package (ADRs 0343, 0345).

## Decisions

### D1. Are traded input orders limited by cash under the E3 package?

Options:

- A. No: orders follow the inventory rule of econ SPEC E3 as without the package; pay on sales
  and the chained anchor index stay. Full pack x1.1 settles, G3 and F3 pass; fixture x10 ensemble
  31 of 32 (main 31 of 32); E3 steady state, nominal shock and replay tests hold.
- B. Keep one loss cap until A9 credit with interest, repayment and exit (#985; #575, #217,
  #535): E3 cannot score G3 or F3 on the full pack until then, and #561 stays blocked.
- C. A larger line (#985 tried a millionfold on the CI pack: x1.1 holds): the threshold moves with
  the pack and the number would be tuned to one pack.

Recommendation: A, because the line is what fails on the full pack, every test of the package
holds without it, and a line with no way off it is the absorbing state #985 describes; the
finance layer's limit with interest and exit (B's A9) is the place a credit limit belongs.

Decision: A, Antonio, 2026-12-05.
Row: ADR 0571

## Spec changes

- econ SPEC, E3 package: the credit-line sentences are replaced by its withdrawal (ADR 0571); the
  currencies paragraph drops the credit line from the E3 payments.
- trade SPEC, Money-anchored rule: the E3 package is pay on sales and the chained index.
- spec/rows.toml: ADR 0571, amending ADR 0344.
