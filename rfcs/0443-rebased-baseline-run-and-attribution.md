# RFC 0443. A rebased regression baseline: which run it is and what it may absorb

Status: accepted
Date: 2026-12-09
Design sections: 19.2
Release: 1.0, P3 gate item 5 (#1092, #171)
Research: [Labour's per-system cost since 2026-11-12](../docs/research/labour-cost-bisect-2026-12-09.md)

## Summary

ADR 0601 (RFC 0442) moves a system's 20% regression baseline when an accepted decision states,
with a measurement, that it raises that system's cost: the new baseline is the first measurement
on the gate's host and pack after the decision is accepted. Review of RFC 0442 found two gaps.
A measurement taken after acceptance but before the decision's code lands does not contain the
cost the decision accepted, so as a baseline it fails the gate on the intended rise, the failure
ADR 0601 exists to remove. And a run that does contain the decision's code also contains every
other change since the old baseline, so an unrelated rise in that window enters the new baseline
and is never gated. This RFC amends ADR 0601 on both points. RFC 0442 stays the record of the
decision it took.

## Decisions

### D1. Which measurement becomes the new baseline?

Options:

- A. The first measurement on the gate's host and pack after the decision is accepted (ADR 0601
  as accepted): a run before the code lands becomes the baseline, and the gate then fails on the
  intended rise.
- B. The first measurement on the gate's host and pack of a revision that contains the
  implementation of that decision; a measurement after acceptance but before the code lands
  does not count.

Recommendation: B, because the baseline has to contain the cost the decision accepted or the
gate reads that cost as a regression; B is A without the one case A gets wrong.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-09.
Row: ADR 0602

### D2. What may the new baseline absorb?

Options:

- A. Whatever the qualifying run measures: a rise that lands between the old baseline and that
  run, for any other reason, enters the new baseline and is never gated.
- B. The decision's measured rise and at most the gate's 20% besides: the PR that records the new
  baseline checks that it is at most 1.2 times the old baseline times the decision's cost ratio
  (new over old, at the decision's parent and merge commits), with that ratio measured on the
  gate's host, on the gate's pack where those commits can read it and on fixture worlds
  otherwise. Ratios of several such decisions between two baselines multiply. A larger new
  baseline blocks as a regression until the excess is bisected and fixed or covered by its own
  accepted decision.
- C. As B, with the ratio taken from the decision's own measurement on whatever host it used.
- D. A bisect of every rebased run on the gate's host: exact attribution, at a bisect per rebase.

Recommendation: B, because it applies the gate's own 20% test to whatever rise is left after the
decision's measured part, so an unrelated rise is caught at the rebase as at any other run, with
no new threshold. C fails on evidence: labour's two steps measured on the Linux cloud host with
fixture worlds (the study's bisect: 3.84, 3.44 and 6.93 times at 10, 20 and 45 goods) put the
Mac full-pack run of 2026-12-06 at 0.98, 1.28 and 0.79 times the 2026-11-12 Mac baseline times
those ratios, a spread of 0.49, more than twice the gate's 20%, so a ratio does not carry
across host and pack. D buys precision finer than the gate's 20% grain uses.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-09.
Row: ADR 0603

## Spec changes

- 19.2: the gate's baseline moves at the first gate-host run containing the decision's code
  (ADR 0602, amending ADR 0601), and the recording PR checks the new baseline against the old
  baseline times the decision's gate-host cost ratio (ADR 0603); labour's check names RFC 0408's
  and RFC 0423's steps.
- 19 (tooling): the per-system 20% gate names ADRs 0601 to 0603.

## Consequences

- Labour's baseline (gate item 5) is the first quiet Mac full-pack run on main with #1127. The PR
  that records it measures RFC 0408's step (6efe3b0^ to 6efe3b0) and RFC 0423's step (68a8a17^ to
  68a8a17) on the Mac, at 10, 20 and 45 goods, and checks the run against 1.2 times the 2026-11-12
  Mac baseline (9.5 / 19.6 / 60.7 ms) times their product.
- RFC 0442's option B and row 0601 keep their accepted text.
