# RFC 0504. When the policy-shock gate's credit criterion is read

Status: accepted
Date: 2026-12-16
Design sections: 9.2, 21.1; amends ADR 0621 (RFC 0451)
Release: P5a gate item 2 and the P5b gate (#1188)
Research: none (RFC 0451 cites the credit literature; the gate run on main 195a552a, #1188)

## Summary

P5a gate item 2 (ADRs 0619 to 0621) asks that real private credit fall below baseline over months
12 to 36 after a 100 bp rate shock, and ADR 0621 says a run with no stock of private loans does not
meet the criterion, absence not being a waiver. No P5a branch builds a private loan stock: bank
balance sheets and lending are Branch F (`p5/banks-and-housing`, spec/09 section 9.3), a P5b
branch. The gate run on main 195a552a (seed 5, the United States) read `CreditBelow` as NaN, as
ADR 0621 expects, so item 2 cannot pass in P5a as the gates now stand. D1 asks where the credit
criterion is read. It moves a criterion between gates, which RFC 0451 named as Antonio's own
question.

The exchange-rate criteria are not changed. ADR 0770 (RFC 0502 D2) settled, before this run, that
the effective rate is a trade-weighted mean of cross rates and does not depend on which currency is
the numeraire, and `the_effective_rate_does_not_depend_on_the_numeraire` tests it. The run measured
the rate: the mean over months 0 to 2 was 0.00000 and the ensemble mean peaked at month 48. Changing
the shocked country, the partner set or the windows now would change a pass criterion after seeing
a result, which the stage gates forbid without a measurement error, and none is known. Under the fx
rule a 100 bp US rise lowers every floating partner's rate against the dollar by about 0.0008 on
impact, so a zero impact is a model question; #1433 diagnoses it. The `Members` miss (1 of 32) is
the run's size, not a criterion.

## Decisions

### D1. Where the credit criterion of item 2 is read

Options:

- A. Keep ADR 0621: item 2 stays unmet until a P5a branch builds a private loan stock. None does,
  so P5a cannot close until a loan stock exists, in practice after Branch F's F1.
- B. Read the credit criterion at the P5b gate, unchanged: the same shock, size, month, half-life,
  windows, measure (real private credit, mean over months 12 to 36 below baseline, by the 90% CRN
  interval over 32 members) and the rule that a run without loans does not meet it. P5a item 2 is
  scored on output, prices, the exchange rate and members. Edits spec/21 section 21.1 item 6, the
  P5 plan's gate lists and the credit line of ADR 0621.
- C. Read credit from a P5a stock that is not bank loans (trade credit, firms' net claims):
  changes what the criterion measures, after a run.
- D. Build a minimal private loan stock in P5a, ahead of F1: keeps the criterion in P5a, but
  builds lending without the bank archetypes and monthly fixed point of F1, to be rebuilt in P5b.

Recommendation: B, because the evidence the criterion rests on measures bank loans (Bernanke and
Blinder 1992: bank loans fall only with a lag after a funds-rate rise; den Haan, Sumner
and Yamashiro 2007, by loan type; Barraza, Civelli and Zaniboni 2019), the model builds bank loans
in P5b, and B reads the pre-registered criterion unchanged where its stock first exists. B was
listed in RFC 0451 before any run. A leaves P5a unable to close for a reason that is not a defect
of P5a's money and fiscal layer; C measures something else; D builds the loan book twice.

Decision: B, by Antonio on 2026-12-16 ("Move it to p5b"); it moves a criterion between gates,
his own question under law 9 and RFC 0451.
Row: ADR 0774.

## Spec changes

spec/21 section 21.1 item 6 (P5a accept drops "credit", P5b accept gains the credit criterion of
ADR 0621), specs/p5/PLAN.md gate lists, B4 and the gate branch, and the scoring of
`crates/ceteris-calibrate/src/policy_shock.rs` split by gate.

## Build notes

`policy_shock::score` takes the gate: the P5a set has no `CreditBelow`, the P5b set has it;
`measure` reads credit once Branch F's loan stock exists. Tests: the P5a set passes the textbook
response with `credit` None; the P5b set does not.
