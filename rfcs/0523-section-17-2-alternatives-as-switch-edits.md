# RFC 0523. Section 17.2 alternatives S09 and S11 as tick-0 switch edits

Status: accepted
Date: 2026-12-18
Design sections: 14.2, 17.2
Release: 1.0 (P9, #1139)
Research: none; the decision follows ADRs 0020, 0100, 0119, 0241 and 0354

## Summary

The P3 switch review (#1095) found three Section 17.2 alternatives that only tests reach: S09
fixed 2000 Leontief coefficients (`Technology::FixedLeontief`), S11 proportional and mixed
rationing (`Rationing::Proportional`, `Rationing::Mixed`) and S22's observed transfer path
(`Transfers::ObservedPath`). ADR 0354 asks that each be reachable from a run or deleted by the P9
gate (#1139). Their consumers are the multiverse (ADR 0119), which runs an experiment across 17.2
switches, and the P9 hindcast (#225).

## Decisions

### D1. How does a run pick S09 and S11?

Options:

- A. A module-switch edit at tick 0, as `frictionless` and `section.<name>` are (14.2): targets
  `econ.technology` and `econ.rationing`, the value the variant's position in its 17.2 row (S09:
  0 putty-clay, 1 fixed Leontief; S11: 0 priority, 1 proportional, 2 mixed), the codes the
  snapshot already writes. Scenario files, ensembles and a future multiverse read edits, and the
  run hash covers them.
- B. Flags on `ceteris run` (`--technology`, `--rationing`): reach only that verb; a scenario,
  an ensemble and the multiverse would each need their own path, and the run hash would not
  record the choice.
- C. Delete both alternatives and amend 17.2: drops model-uncertainty variants that ADR 0020
  kept for the robustness rule under 17.2's table.

Recommendation: A, because it is the one path every run already reads, it is recorded in the run
hash and the edit log, and it adds no surface. Another value, or the edit after tick 0, is
refused (`OutOfRange`, `SwitchAfterStart`). Both stay off by default under ADR 0020; their
switch-register ruling becomes `instrument`, a variant a CI run exercises and never meant to be
the default (the register's definition, ADR 0785), exercised by
`scenario_cli::a_tick_zero_switch_edit_picks_a_section_17_2_alternative` and the edit tests.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0821

### D2. How does a run reach S22's observed path?

Options:

- A. Through replay (ADR 0241): the observed current-account path is a tape keyed by calendar
  date, which a default run never reads after t0 (`check_calendar_blind` refuses it at tick 1).
  Its run path is the hindcast with replay on (#225, P9), which owns the switch from here; no
  edit target now.
- B. A tick-0 switch edit `econ.transfers` now: every default run would refuse it at tick 1, so
  it would add a target no run can use.
- C. Delete the observed path: drops the lab profile that ADR 0100, as amended, keeps for the
  conditional scorecard.

Recommendation: A, because ADR 0241 already makes the observed path a replay instrument, and B
adds a dead target.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0822

## Spec changes

- 14.2: the module-switch paragraph names the S09 and S11 targets and their codes (ADR 0821).
- 17.2: S09 and S11 name their switch edits; S22's observed path names replay (ADRs 0821, 0822).
- `specs/SWITCHES.md`: S09 and S11 ruled `instrument`; S22 dated under #225 (ADRs 0821, 0822).
