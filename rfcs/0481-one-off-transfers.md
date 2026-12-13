# RFC 0481. One-off transfers: a policy edit and a flow kind that expected income ignores

Status: accepted
Date: 2026-12-13
Design sections: 8.6, 9.6, 14.2; specs/econ/SPEC.md Final demand; specs/money/SPEC.md Fiscal state; ADRs 0359 to 0361, 0706
Release: 1.0, P5a (#1347)
Research: [The buffer-stock consumption rule: form, expected income and intertemporal MPCs](../docs/research/consumption-rule-2026-12-13.md)

## Summary

ADR 0706 has expected income `ye` adapt to regular receipts and ignore one-off transfers, so that
the lottery-based iMPC targets of ADR 0707 keep their meaning (Fagereng, Holm and Natvik 2021).
Nothing in a run is one-off today: wages, dividends, rebates, trade transfers and the fiscal
transfers of ADR 0361 recur every month, so the RFC 0480 shortcut counts every receipt as
regular (#1347). A transfer fed into `ye` has impact response `a1 + g (1 - a1 - lambda w*)`, 0.408
rather than 0.40 at the literature start and `w* = 10`, and moves the year-0 iMPC to 0.53 to 0.60
(study, finding 5). This RFC adds the one-off transfer a counterfactual needs, a stimulus cheque
paid by a policy edit, under a flow kind of its own that `ye` leaves out.

## Decisions

### D1. What carries a one-off receipt into a run?

Options:

- A. A Policy edit `one_off.<country>` whose value is an amount per person in model money,
  paid at the edit's tick from the country's government account and split over its pops by
  population as the fiscal transfers of ADR 0361 are, cumulative shares rounded half to even so
  the parts add up to the total. Like the energy
  wedges and state cells, it needs the fiscal system, since the government account is untouched
  while fiscal is off (ADR 0359); it is refused for a value that is not finite and positive.
- B. A test hook that credits pops directly, with no edit.
- C. As A, paid by the mint: a money-financed transfer.

Recommendation: A. A one-off transfer is a fiscal act, the stimulus payment that the iMPC
literature also measures (Parker, Souleles, Johnson and McClelland 2013), and paying it from the
government account keeps ADR 0363's deficit accounting: the cheque is borrowing, charged interest
like any deficit. B gives the counterfactual engine nothing to run. C is a monetary operation
with a different balance-sheet counterpart; a money-financed drop is a later monetary edit, not
this one. The edit reaches a run wherever the fiscal system does (#546, #629).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0710

### D2. How does expected income leave it out?

Options:

- A. A Flow `ONE_OFF`, a current transfer in the transactions-flow matrix's transfers row. The
  payment records each pop's part with the consumption section when it is on, and the rule
  subtracts it from this month's receipts for `ye` alone: `ye_t = ye_{t-1} + g (y - o - ye_{t-1})`
  with `o` the one-off receipts since the last spending, while `C` still reads the whole `y`.
  The edit records the amount due, and E3 of the edit's tick pays it before the rule reads the
  balances, so the payment is in that tick's journal and `o` is zero between ticks and adds
  nothing to a snapshot.
- B. No new flow: the payment records its parts with the consumption section under
  GOV_TRANSFER.
- C. A per-account tally by flow kind in the ledger, read by the rule.

Recommendation: A. The journal then shows the one-off transfer apart from the recurring fiscal
transfers, which the sector accounts also separate (other current transfers against social
benefits), and the rule reads exactly what was paid. B makes the transfers row unreadable for
an experiment that is about this flow. C adds a tally to every account for one reader.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0711

## Spec changes

- 8.6: one-off transfers are the Flow `ONE_OFF`, paid by `one_off.<country>`; `ye` leaves them
  out (ADRs 0706, 0710, 0711).
- 9.6 and specs/money/SPEC.md Fiscal state: the government account's Flows gain `ONE_OFF`.
- 14.2: the Policy row lists `one_off.<country>`.
- specs/econ/SPEC.md Final demand: `ye` reads regular receipts, `y - o`.

## Shortcuts

- The edit needs the fiscal system, which has no run-level switch yet (#546, #629).

## Tests

1. With the consumption section on at the literature start and `g = 0.033`, a one-off transfer
   is spent `a1` at impact to 1e-12 and leaves `ye` where the same run without it has it.
2. The edit pays exactly `round_half_even(v x population x MINOR_PER_UNIT)` minor units per
   country from the government account, split by population with parts adding up to it, and the ledger and the
   transactions-flow matrix close.
3. Refused without the fiscal system, for a country out of range, and for a value that is not
   finite and positive.
4. State hashes are bit-identical across thread counts and across a snapshot and restore with a
   one-off transfer in the run.

## Consequences

- One Flow tag (`ONE_OFF`) and one Policy target are added. A run with no such edit posts
  nothing new, so goldens and hashes are unchanged.
- The RFC 0480 shortcut of #1347 closes, and the matched-MPC comparison (#736) and the
  calibration (#1346) can feed transfers through the rule's own path.
