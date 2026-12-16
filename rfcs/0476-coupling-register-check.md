# RFC 0476. How the coupling register is checked

Status: accepted
Date: 2026-12-13
Design sections: 21.2; `specs/COUPLINGS.md`; ADRs 0080, 0663
Release: 1.0, P5a (#1323 item 5)
Research: none new; the register built from the code for #1322 is the evidence

## Summary

ADR 0080 makes `specs/COUPLINGS.md` a gate item from P5 and says the register is complete when
"every cross-module read in the code appears in it (checked by a script over declared read and
write sets, 19.4)". No system declares its read and write sets, and ADR 0663 decided they wait
for an RFC that comes with a second overlapped system. So the script ADR 0080 names has nothing
to read. Building the register for #1322 also showed how it rots: three module SPEC system tables
had drifted from the code, and the register's own rows name functions and tests that a rename
would silently orphan.

## Decisions

### D1. What does the register check verify while no system declares its read and write sets?

Options:

- A. Names and tests, on every PR, plus a completeness audit at each gate. `ceteris-rows check`
  reads the register table: every name in a row's Read in column is a function or module of the
  workspace, every name in its Test column a test with no `#[ignore]`, and a row with no test
  marks its Test cell **gap** or **inert** and cites the issue that holds it. Completeness, the
  part declared sets would give, stays the gate audit ADR 0080 already names (channel shutdown
  and reading the systems' code), until the declared-set RFC of ADR 0663 extends the script to
  those sets.
- B. Build declared read and write sets now so ADR 0080's script can run as written. Reverses
  ADR 0663 D2 for a check, and every system gains a declaration the compiler does not check.
- C. A manual review at each gate only. The register can rot between gates, as the SPEC system
  tables did.

Recommendation: A, because it catches the drift that was actually found, runs where every PR
already runs, costs no declaration on any system, and leaves the declared-set graph to the RFC
ADR 0663 reserves for it.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0687

## Spec changes

- 21.2: item 9, the coupling register and its check (ADR 0687).
- `specs/COUPLINGS.md`: how a row is checked and how a gap is marked (ADR 0687).
