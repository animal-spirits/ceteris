# RFC 0536. Decision status in the registry, and a sweep of the proposed decisions code cites

Status: accepted
Date: 2026-12-19
Design sections: 21.2; `spec/rows.toml`; `rfcs/README.md`; `docs/development-laws.md`
Release: 1.0, process
Research: the sweep table under D2 (each ADR's file, the RFCs that later accept or defer it, and the code that cites it, read at main fb6c8424 on 2026-12-19)

## Summary

Where a decision stands was written in three places that drift: the RFC file's `Status:` line,
the index in `rfcs/README.md`, and the RFCs that later accept a decision without touching its file
(RFCs 0001 to 0281 are a record and are never rewritten). At main fb6c8424, 78 ADRs whose file
reads proposed were cited in code 772 times; 43 of them had been accepted by a later RFC, which
nothing outside that RFC recorded. `rows check` read no status at all (#1471).

This RFC makes `spec/rows.toml` the one record of status, has `rows check` hold code and the
index to it, accepts under the standing rule the cited decisions that only waited on paperwork,
and settles the status line of the development laws.

## Decisions

### D1. Where does a decision's status live, and what is checked?

Options:

- A. Each `[[entry]]` of `spec/rows.toml` carries `status` (proposed, accepted, deferred,
  rejected or superseded). A later RFC that changes it sets that entry's `status` and names
  itself in `status_by`; the earlier RFC file is not rewritten. `rows check` fails when a `//`
  comment in `crates/` or `app/` cites a proposed decision whose entry gives no `pending` reason,
  and when the status word of an index row in `rfcs/README.md` differs from the one status of
  that RFC's entries. `render` adds a status column to `spec/appendix-a.md`.
- B. Keep status in the RFC files and parse their `Status:` lines: the older files cannot be
  rewritten, so an acceptance by a later RFC would never show.
- C. Status only in the index: free text, already mixed with notes, and nothing ties it to code.

Recommendation: A. One field per entry is data the check can read; `status_by` keeps the record
of who accepted what without rewriting the record files; `pending` makes each open decision that
code relies on say why it is open, so the exception is visible and reviewed rather than silent.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0850

### D2. Which of the 78 cited proposed decisions are accepted now?

The status each entry starts from is its file's first status word, with these later acceptances
applied: RFC 0301 (ADR 0099), RFC 0302 (ADR 0104), RFC 0311 D1 to D3 (ADRs 0234 to 0236), RFC
0312 D1 (fifteen ADRs), RFC 0318 D1 to D3 (ADR 0212, and the built parts of ADRs 0211 and 0128),
RFC 0335 D1 (seven ADRs), RFC 0337 D1 to D10 (ten ADRs), RFC 0365 D1 (ADR 0228), RFC 0375 D1 to
D6 (six ADRs) and RFC 0394 (the guide half of ADR 0219). That leaves 35 of the 78:

| Group | ADRs | Why open |
| --- | --- | --- |
| Owner chose the option, no RFC accepted it | 0091, 0183, 0213, 0214, 0215, 0231, 0264, 0265; RFC 0282's 0282 to 0286, 0289, 0290, 0317 | Antonio ruled each between 2026-10-25 and 2026-11-01; only the acceptance was never written |
| No ruling, nothing reserved | 0049, 0087, 0143, 0155, 0188, 0220, 0221, 0232; 0120 and 0201 (moved out of 1.0 by ADR 0207, status kept) | Never put to a decision |
| Kept open by Antonio's own ruling | 0027 and 0116 (RFC 0318 D3), 0108 (RFC 0332 D1, until its tests and goldens are green) | His decision |
| Reserved to Antonio (law 9) | 0182 (data-source licences), 0217 (redistribution and credits), 0222 (disputed-border presentation, reviewed before release) | Licences and public presentation |
| Cited only outside `crates/` and `app/` (the parser's test strings in `tools/rows`, scripts) | 0003, 0055, 0057, 0141, 0159 | Not code that relies on them; stay proposed |

Options:

- A. Accept the first two groups as written, as amended and as ruled, except the LLM auditor of
  ADR 0120 (it spends on a model API, which law 9 reserves): its fuzzer and stylized-fact library
  are accepted. ADR 0091's storage-on gate stays in P5 (ADR 0286). ADR 0214 is accepted with its
  usage statistics dropped (ADR 0342). RFC 0282's D3 stays superseded by its D6. The third and
  fourth groups stay proposed, each entry with a `pending` reason; the fourth goes to Antonio.
- B. Accept every cited decision: overrides his own rulings to keep three open, and decides
  licence and release questions law 9 keeps for him.
- C. Accept none and give all 35 a `pending` reason: leaves 26 decisions with no open question
  looking undecided.

Recommendation: A. The owner-chosen group records answers he already gave; the second group has
no reserved content and code is built on each; the rest are his.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0851

### D3. What is the status of the development laws?

`docs/development-laws.md` still reads "Status: draft for Antonio" (8 November), though RFCs
0345 and 0414 amended its laws as accepted rules and every agent works under them.

Options:

- A. In force: the laws as amended by later RFCs, changed only by an RFC; the plans in Part B
  stay dated estimates.
- B. Leave draft: the file then says the rules everyone follows are not yet rules.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0852

## Spec changes

- `spec/rows.toml`: `status` on every entry, `status_by` where a later RFC set it, `pending` on
  ADRs 0027, 0108, 0116, 0182, 0217 and 0222 (ADRs 0850, 0851).
- `spec/appendix-a.md`: the generated table gains a Status column (ADR 0850).
- `rfcs/README.md`: 25 index rows follow the registry (ADRs 0850, 0851).
- `docs/development-laws.md`: the status line (ADR 0852).
- `tools/rows`: the status field and the two checks (ADR 0850).

## Open

- Statuses of decisions code does not cite start from their files and the acceptances above. A
  supersession that a later RFC made without an "accept" heading is not swept; the index check
  flags any that the index already records.
- Antonio's questions: ADRs 0182, 0217 and 0222.
