# RFC 0444. A rebased baseline's cost ratio: one per implementation step, and how a fixed excess clears

Status: accepted
Date: 2026-12-09
Design sections: 19.2
Release: 1.0, P3 gate item 5 (#1092, #171)
Research: [Labour's per-system cost since 2026-11-12](../docs/research/labour-cost-bisect-2026-12-09.md)

## Summary

ADR 0603 (RFC 0443) caps a rebased regression baseline at 1.2 times the old baseline times the
decision's cost ratio, new over old at the decision's parent and merge commits, the ratios of
several decisions multiplying. Review of RFC 0443 found three gaps. Two decisions implemented by
one merge share its parent and merge commits, so the product counts that merge's rise twice. A
merge that carries another change beside the decision's implementation puts that change's rise
into the ratio, so it is never gated. And a baseline that fails the cap stays the selected run
after the excess is fixed, so only a covering decision could clear it. This RFC amends ADR 0603 on
the three points. RFC 0443 stays the record of the decision it took.

## Decisions

### D1. What cost ratio does a decision contribute?

Options:

- A. New over old at the decision's parent and merge commits, one ratio per decision (ADR 0603 as
  accepted): a shared merge counts twice, and another change in the merge enters the allowance.
- B. The ratio of the decision's implementation step: new over old at the step's parent and at
  that parent with only the decision's implementation applied. A step counts once however many
  decisions it implements; the ratios of distinct steps multiply. Another change in the same merge
  is outside the step, so it stays under the 20%.
- C. As B, with no isolation: the step's ratio taken at its merge commit, so a mixed merge's other
  change still enters the allowance.

Recommendation: B, because the allowance is meant to be the accepted decision's rise and nothing
else; A double-counts a shared merge (an old baseline of 100 and one shared doubling allow 480
instead of 240) and, like C, lets a change in the same merge pass ungated. Labour's two steps
(RFC 0408 at 6efe3b0, RFC 0423 at 68a8a17) are distinct and each holds only its decision's
implementation of labour, so their ratios are taken at their own commits.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-09.
Row: ADR 0604

### D2. What clears a rebased baseline that fails the cap?

Options:

- A. Only an accepted decision that covers the excess, its step's ratio joining the product.
- B. Either that, or a fix: once the excess is fixed, the new baseline is the first measurement on
  the gate's host and pack of a revision containing the fix, checked against the same cap.

Recommendation: B, because a regression that is fixed should leave the baseline where the accepted
decisions put it, as the gate does for any other run; A forces a decision to record a rise that no
longer exists.

Decision: B, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-09.
Row: ADR 0605

## Spec changes

- 19.2: the recording PR's check uses the cost ratio of each decision's implementation step,
  measured without the rest of its merge and counted once (ADR 0604, amending ADR 0603), and a
  baseline that fails it is replaced, once the excess is fixed, by the first run of a revision
  with the fix (ADR 0605).
- 19 (tooling): the per-system 20% gate names ADRs 0601 to 0605.

## Consequences

- Labour's check (RFC 0443) is unchanged in practice: its two steps are distinct, each holds only
  its decision's labour implementation, and the product is measured on the Mac.
- RFC 0443's option B and row 0603 keep their accepted text.
