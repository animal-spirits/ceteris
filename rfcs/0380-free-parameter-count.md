# RFC 0380. The free-parameter count and the cap of 60 in `ceteris-rows check`

Status: accepted
Date: 2026-11-30
Design sections: 15.1, 15.6, 17.1, 26
Release: 1.0 (#786)
Research: none; the count method is Fagiolo, Guerini, Lamperti, Moneta and Roventini (2019)

## Summary

Spec 15.1 targets fewer than 60 free behavioural parameters and 15.6 promises that every tuned
parameter is in the register, but 17.1 stopped at P56 before jumping to P144, P53 to P142 had no
rows, and nothing counted against the cap. This RFC completes 17.1, gives each row a kind, a
scalar-equivalent dof and a scope, and has `ceteris-rows check` enforce the count. Completed, the
register counts 72 free dof in 1.0 scope, 12 over the cap.

## Decisions

### D1. How is a row counted?

Options:

- A. Each row gets a kind (free, literature, data, numerical, scenario), a dof and a scope (1.0,
  1.1, 1.x, 2.0, held, from ADR 0207). Free rows count their estimated scalars: a vector counts each
  element estimated, elements tied by a rule count the rule's parameters (Fagiolo et al. 2019).
  Literature priors estimated within their range, data-determined values, parameters fitted
  outside the simulation by direct structural estimation (15.2), numerical tolerances and scenario
  inputs count 0. Only 1.0 rows count against the 1.0 cap.
- B. Count rows, not scalars. Understates vectors: P02 is ten parameters, one per good.
- C. Count every row tuned in any way, literature priors included. Overstates: a prior estimated
  within a published range is not a free degree of freedom in 15.1's three layers.

Recommendation: A. It is the count 15.1's layers define and the one the ABM validation literature
uses.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every recommended
option); Antonio may override.
Row: ADR 0429

### D2. What does the check do while the count is above 60?

Options:

- A. A count line states the 1.0 count, the cap (60) and a ceiling. The check fails when the line
  disagrees with the table, when the count exceeds the ceiling, or when the ceiling is below the
  cap or above it once the count is within it. The ceiling starts at 72 and only falls; it reaches
  the cap by the P9 gate (#805). Every new free row needs a matching reduction elsewhere.
- B. Fail above 60 now. CI goes red on every PR until behaviour changes that need their own RFCs and
  golden reviews land, and kernel freeze #629 blocks some of them.
- C. Raise the cap to 72. A departure from 15.1's anti-overfitting promise with no evidence that
  the extra parameters earn their keep.

Recommendation: A. It stops growth today and forces the reduction before estimation starts, without
holding unrelated work hostage.

Decision: A, recommended, under the same go-ahead; Antonio may override.
Row: ADR 0429

### D3. Which codes need a row?

Options:

- A. Every P code of two or more digits mentioned in `spec/*.md` has a row in 17.1 or is listed on
  its "Codes without a row" line (never allocated, or provisional numbers since renumbered). Rows
  are added for P53 to P142 from their ADRs, and for P143, P147, P152 and P158.
- B. Only codes in 1.0 scope. Leaves 15.6's "every tuned parameter is in the register" unchecked
  for later releases.

Recommendation: A.

Decision: A, recommended, under the same go-ahead; Antonio may override.
Row: ADR 0429

## Consequences

- 1.0 counts 72 (Markets 17, Finance 7, five modules at 5). 1.x counts 59, 2.0 46, held 2.
- #805 lists the reductions: P02 tied to a perishability rule (saves about 9), P21 estimated by
  panel regression outside the simulation (saves 7), and ablation at the P4 and P9 gates.
- Kinds of the new rows follow their ADRs' own words (data with ranges, literature, estimated on a
  named dataset); they are refined, not re-decided, when each ADR is built.

## Spec changes

17.1 gains Kind, dof and Scope columns, rows P53 to P142, P143, P147, P152 and P158, a "Codes
without a row" line and a count line.

## Tests

`tools/rows/src/register.rs` unit tests (escaped pipes, bad kinds, scopes and dof, unlisted codes,
the count line); `tools/rows/tests/repo.rs` runs the check on the repository.
