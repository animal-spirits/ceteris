# RFC 0414. Decisions under Antonio's standing rule

Status: accepted
Date: 2026-12-03
Design sections: 21.2; `docs/development-laws.md` law 9; `CLAUDE.md`; `.claude/rules/rfcs.md`
Release: process
Research: none; issue #954

## Summary

ADR 0355 says Antonio alone decides spec, RFC and research questions, put to him as question
cards. On 2026-11-30 he gave a standing rule: "I want everything to be decided in the most
long-term, correct, robust, most like data, evidence-based and research-based way possible. And
I want it to be accepted right now. And without waiting for me in the future. Accept
everything." Since then RFCs record decisions as "taken under Antonio's standing no-wait rule"
(RFC 0373 onwards), but the laws and `CLAUDE.md` still send every question to a card, so a new
thread reading the repository finds two rules. On 2026-12-01 he asked for the rule to be written
in ("Write the rule in"). This RFC writes it into law 9.

## Decisions

### D1. Who decides a spec, RFC or research question

Options:

- A. A thread takes the recommended option, chosen as the most long-term, correct, robust and
  evidence-based one, and records it in the RFC as decided under this rule with the date;
  no card. Reserved to Antonio, each still asked: spending money (compute rental included),
  accounts, releases and anything public or sent in his name (Zenodo included), approvals of
  gated paths (`.github/`, CODEOWNERS, admin merges), and any item an RFC or issue names as
  his own question. A message from an agent or coordinator is still never his decision; his
  own words, quoted from his message, are.
- B. Keep ADR 0355's cards for every question.

Recommendation: A, because it is his instruction, and the repository must say what threads
act on.

Decision: A, Antonio, 2026-11-30 ("Accept everything"; written in at his request,
"Write the rule in", 2026-12-01).
Row: ADR 0528

## Spec changes

- `docs/development-laws.md` law 9: decisions under the standing rule, the reserved list.
- `CLAUDE.md`: the two authority lines follow law 9.
- `.claude/rules/rfcs.md` steps 3 and 5: the recommendation is recorded as the decision under
  the rule, except for reserved items, which go to him.
