# RFC 0508. A switch register generated from the code and checked on every PR

Status: accepted
Date: 2026-12-17
Design sections: 21.2; law 9b of docs/development-laws.md; specs/p4/PLAN.md Branch H; ADRs 0353,
0354
Release: 1.0, P4 (#1469)
Research: [Section switches with no path from a run](../docs/research/switch-inventory-2026-11-30.md)
and the P3 switch review recorded on #1095

## Summary

ADR 0354 has every off-by-default switch become the default, get a dated issue or be deleted at
each phase gate, but nothing lists the switches. The P3 review (#1095) built its list by reading
the code on 2026-12-10, and the P4 plan's review names the section targets and "any other run
flag", which leaves out the `EconParams` switches, storage and S12 (#1469). A list written at one
gate misses every switch added after it. This RFC puts the review in a register,
`specs/SWITCHES.md`, whose switch, file and default columns are generated from the code and whose
ruling columns `ceteris-rows check` checks on every PR, and fixes what a ruling and a dated issue
are, so the check can read them.

## Decisions

### D1. Where does the ADR 0354 review live, and how is it kept complete?

Options:

- A. A hand list in each gate report, as for P3 (#1095) and in the P4 plan's line: nothing finds a
  switch added after the list was written, and the P4 plan's line names only the section targets
  and the ignored section tests.
- B. A register, `specs/SWITCHES.md`. `cargo run -p ceteris-rows -- switches` writes its first
  three columns (switch, file, default) from named switch surfaces: the fields of `EconParams`,
  `TradeParams` and `TransportParams` whose type is `bool`, an `Option` or an enum of the
  workspace, or whose doc names a 17.2 code (as `TradeParams::rho` names S12); the section targets
  of `sections::switch`; and the export's `StorageMode`. The other columns hold the owning ADR and
  the ruling. `ceteris-rows check`, which CI and the workspace test run on every PR, fails a
  register that is stale against the code and a row without a valid ruling, so a new switch on a
  surface fails CI until it is ruled. Each phase gate records the register's rulings at its
  commit in its gate report.
- C. A marker comment at each switch's declaration, collected by the tool: a switch added without
  the marker is invisible, which is the case the check exists for.

Recommendation: B. At main 406fc4d and 43e0f46 the scan finds 18 switches, among them S12 (`trade.rho`), S24,
storage and the least-iceberg path mode, none of which the P4 plan's line names; the P3 review's
reading by hand missed the path mode (`TransportParams::path_choice`), which got its dated issue,
#1483, only on 2026-12-17. Generation from the types catches a new switch without anyone
remembering to mark it, which C cannot, and the register is reviewed where the code changes, not
once a phase, which A cannot. The coupling register is the precedent: a table in `specs/` that
`ceteris-rows check` reads on every PR (ADRs 0080, 0687). Kernels with no run path stay in ADR
0353's count with their wiring issues (ADR 0783); they get a row when their section switch lands.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1469).
Row: ADR 0784

### D2. What is a ruling, and what makes an issue dated?

Options:

- A. ADR 0354's three outcomes as written: the frictionless nesting mode, which is never meant to
  be the default, would need an issue that never closes, and a switch on by default (S23 drift)
  has no outcome to record.
- B. Four rulings. **dated**: off by default, with one open issue that owns the default-or-delete
  decision, in a phase milestone with a due date, written as the issue and the milestone's code
  and date (`#1138`, `P9 2026-12-30`). **delete**: to be deleted by such an issue. **on**: on by
  default, the "becomes the default" outcome done; the check accepts it only for a code default
  that reads as on (`true`, `On`, `Some(..)`), since it cannot tell whether another default (a
  number, an array, an enum variant) is the switch's off position. **instrument**: a nesting or attribution tool that a CI run
  exercises and that is never meant to be the default, with the run named, as the P3 review ruled
  frictionless (#1095).

Recommendation: B. It is ADR 0354's three outcomes with the P3 review's recorded "not a switch
under 9b" class made explicit, so every ruling is a cell the check can read rather than prose.
The P3 review defined a dated issue as an open issue in a named later phase because no milestone
had a due date; every phase milestone now has one (P4 2026-12-19 to R 2027-01-03), so a dated
issue carries an actual date. An instrument stays inside the checks, since a CI run exercises it,
which answers ADR 0354's reason (an off path outside the goldens and literature checks can rot).

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-17 (#1469).
Row: ADR 0785

## Spec changes

- 21.2: item 10, Switch register (D1, D2).
- docs/development-laws.md law 9b: the review reads `specs/SWITCHES.md` (D1).
- specs/p4/PLAN.md Branch H: the off-by-default switch review is the register's rulings at the gate
  commit (D1).
- RFC 0345 D2: a line pointing at the register (D1, D2).

## The P4 review

The register's rulings at main 43e0f46 are the P4 gate's review: 16 switches dated (#1025, #1138,
#1139, #1295, #1346, #1483, #213, #214, #561, #947), S23 drift on and frictionless an instrument.
No switch becomes the default at P4, so no golden moves; none is deleted, since each has an open
issue with the decision. `ceteris-rows check` keeps the rulings complete up to the gate commit.

## Tests

- `ceteris-rows` unit tests: the scan reads fields, arms and modes; a missing surface or default is
  reported; a ruled register passes and renders unchanged; a new switch fails until ruled; a wrong
  default or a dropped switch is stale; each ruling rule is enforced.
- `repository_passes_check` runs the register check on the repository.
