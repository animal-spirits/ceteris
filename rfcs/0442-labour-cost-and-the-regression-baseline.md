# RFC 0442. Labour's cost after RFCs 0408 and 0423, and the regression gate's baseline

Status: accepted
Date: 2026-12-09
Design sections: 19.2
Release: 1.0, P3 gate item 5 (#1092, #171)
Research: [Labour's per-system cost since 2026-11-12](../docs/research/labour-cost-bisect-2026-12-09.md)

## Summary

P3 gate item 5 fails on labour: +278% to +448% against the 2026-11-12 run, over the 20%
per-system regression gate (spec 19.2, ADR 0235). The bisect (#1092) finds two steps, each the
arithmetic of an accepted decision: RFC 0408's gain cap reads Lambda_i by a central difference,
three target evaluations per province, and RFC 0423 runs the province's local chain in each. The
one avoidable cost, rebuilding the province on each call, is removed bit-identically by #1127.
This RFC records the cost as intended, gives the regression gate a rule for a cost an accepted
decision raises, and rebases labour's baseline under that rule.

## Decisions

### D1. Is labour's cost kept, or cut by changing how Lambda_i is read?

Options:

- A. Kept: the three chain runs stay as RFCs 0408 and 0423 specify, with #1127's bit-identical
  reuse; labour's regression baseline is rebased (D2).
- B. A one-sided difference for Lambda_i: two chain runs, about a third less; first-order error
  in the slope the gain cap reads, every run's bits and the goldens move.
- C. A chain-free bound on Lambda_i: one chain run; the cap reads a slope that ignores the local
  chain RFC 0423 put in labour's targets, so cap and targets disagree where the chain binds.
- D. An exact slope by a tangent through the chain: about two runs' cost, exact up to the
  chain's kinks; the chain has no derivative yet, so a spike first.

Recommendation: A, because the cost buys the stability cap and the same-tick chain that two
accepted decisions chose on evidence, B and C trade their accuracy for speed (law 3: never
before Right), and D is unscoped until a spike gives a number. D can follow as its own issue:
a spike with a go/no-go figure, and its slope only by a later RFC, since it moves bits.

Decision: A, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-09.
Row: ADR 0600

### D2. What does the 20% per-system regression gate compare a system with?

Options:

- A. The last recorded baseline, whatever changed since (now): a cost an accepted decision raises
  fails the gate until someone rebases it by hand, and the gate reads that failure as a
  regression.
- B. The first measurement on the gate's host and pack, of a revision that contains the
  implementation of the last accepted decision that states, with a measurement, that it raises
  that system's cost (a measurement taken after acceptance but before that code lands does not
  count); that decision's PR or its
  follow-up records the new baseline in `tests/perf/history.csv` and the gate record. Any other
  rise over 20% still blocks.
- C. The whole tick only: no per-system gate.

Recommendation: B, because the gate exists to catch unintended cost, and B keeps it exact for
that while letting an evidence-backed decision move its own system's baseline in the open; A
leaves the gate red on intended work, and C loses the per-system localisation that found this
step in one bisect.

Labour under B: RFCs 0408 and 0423 raised its cost (measured in this RFC's study), so labour's
baseline is the first quiet Mac full-pack run (`scripts/bench_quiet.sh`, one thread, synthetic
10, 20 and 45 goods) on main with #1127; until that run, gate item 5 reads labour as rebased
with its measurement pending. Other systems keep the 2026-11-12 baseline.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-09.
Row: ADR 0601

## Spec changes

- 19.2: labour's goods-indexed cost includes three runs of the province's local chain per
  province (ADR 0600); the 20% regression gate's baseline rule (ADR 0601), with labour's
  baseline pending the Mac run on main with #1127.
- 19 (tooling): the per-system 20% gate names its baseline rule (ADR 0601).

## Consequences

- Gate item 5's labour line moves from failed to pending its baseline measurement on the Mac.
- The 45-goods tick against the 160 ms ceiling is unchanged by this RFC and stays open.
- A tangent-slope spike may follow as its own issue.
