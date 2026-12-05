# RFC 0433. Critical inputs: partial Leontief at the ten goods

Status: accepted
Date: 2026-12-05
Design sections: 7.2, 17
Release: 1.0 behind a switch (#1018; #942, #985, #1003)
Research: [Critical inputs: which input shortages cut output](../docs/research/critical-inputs-2026-12-05.md)

## Summary

Output is capped by every input with a positive coefficient (ADR 0020 runs installed capacity
Leontief), so one input running dry zeroes the cell and its buyers in turn. Pichler et al. (2022)
bind output only on inputs that industry analysts rate critical, by half on important ones, and
not on the rest, and forecast UK output in 2020 with it. This RFC rates each ICIO industry pair
from its cost share at thresholds matching the survey's shares, with electricity critical, takes
the cost-weighted mean rating as each ten-good pair's binding weight phi, and caps output at
`cap - phi max(cap - M / coef, 0)` per input, in the traded step and the local chain alike. When
no input is short nothing changes, bit for bit. The rule runs behind a switch, off by default,
and turns on by default only when the criteria of D5, fixed here, pass.

## Decisions

### D1. Where does each input's criticality come from?

Options:

- A. The IHS Markit ratings of Pichler et al., mapped to the goods: the evidence itself, but no
  licence on record (ADRs 0005, 0050), so it cannot enter the pack.
- B. A cost-share threshold on the ten-good coefficients: licence-clean, but at ten goods the
  survey's 14.8% falls on self-inputs and services and leaves electricity out (0.007 to 0.109
  against a threshold of 0.16 on the CI pack), against the survey.
- C. A cost-share rating at the ICIO industry grid (50 industries, near the survey's 55): critical
  at or above s_c, important from s_m to s_c, the thresholds the 85.2nd and 73.9th percentiles of
  positive pairs over all countries of the 2000 table (the survey's 14.8% and 11.3%), and
  electricity, gas and steam (D35) critical wherever used, as the survey's most often critical
  input.
- D. A fixed list (energy and self-inputs critical, the rest not): no data behind the list.

Recommendation: C, because it matches the survey where the survey was taken, keeps the one input
the survey singles out, and uses only the table the pack already has a licence for. That cost
share predicts the rating is an assumption; P9's hindcast tests it.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-05.
Row: ADR 0576

### D2. How does a ten-good pair inherit the industry ratings?

Options:

- A. phi_gk, the flow-weighted mean rating (1, 0.5, 0) of the industry pairs it holds, per
  country: Pichler et al.'s rule exactly at one industry pair, the cost-weighted cut rate when a
  shortfall falls in proportion, and affine in the stock.
- B. The largest rating over the industry pairs: Leontief again, since nearly every ten-good pair
  holds some critical flow.
- C. Critical uses served first inside the aggregate: two kinks per input, and the ten-good stock
  carries no industry split to allocate.

Recommendation: A, because it is the exact rule at the survey's grid and the first-order aggregate
above it, with no new state.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-05.
Row: ADR 0577

### D3. What does a short input do to output and to its own use?

Options:

- A. `Y = min(VA / a_VA, min_k [cap - phi_gk max(cap - M_k / coef_k, 0)])` with cap the VA bound;
  the input used is `min(coef_k Y, M_k)`, so a partly binding input runs its stock down and is then
  not used, as in Pichler et al.; orders follow the inventory rule as now.
- B. A non-critical shortfall raises unit cost: no calibrated cost.

Recommendation: A, because it is the published rule, needs no new parameter, and keeps the order
rule, which already plans on the output the input would allow (ADR 0266).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-05.
Row: ADR 0578

### D4. Local inputs (goods 7 to 9)

Options:

- A. The same rule through the chain: a user's level of local good k becomes
  `1 - phi_ek (1 - G_ek(F))`, which is the chain's own form with floor
  `s'_ek = 1 - phi_ek (1 - s_ek)`, so pieces, fixed points and work bounds stand; the user draws
  and uses only what its stock and fill give, `min(coef_ek Y_e, b_ek + F_k (coef_ek cap_e -
  b_ek)^+)`.
- B. Local inputs stay Leontief: construction, rated important or not critical for most users,
  would still stop them.

Recommendation: A, because one rule for every input is the evidence's rule and the chain takes it
without a new solve.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-05.
Row: ADR 0579

### D5. Switch and gates

Options:

- A. Switch S24 (Leontief over every input, the default, or critical inputs). Gates before it is
  built: a nesting test (switch on, no input short: outputs and state hashes bit for bit those of
  the switch off), a regression test (an enterprise with a non-critical traded input at zero stock
  keeps producing with the switch on and stops with it off), and the goldens unchanged with the
  switch off. Then rerun the #942 (border x10, full pack, owner side), #985 (E3 x1.1) and #1003
  cases with it on and record them on the issues. It becomes the default, by a PR citing this row,
  when all of the following hold, fixed here before any run: the flagship scores 6 of 6 with it on;
  no case of the benchmark set (CI pack) that passes with it off fails with it on; and the three
  reruns show no new failure.
- B. On by default now: moves every shock run before the reruns are read.

Recommendation: A, because nesting makes it free at the steady state, the criteria are set before
the results, and the default moves only on them (ADR 0354 review at the phase gate).

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-05.
Row: ADR 0580

## Spec changes

- 7.2 (`spec/07-production-enterprises-and-technology.md`): critical inputs paragraph (ADRs 0576
  to 0580).
- 17: P193 s_c and P194 s_m (Data, set at pack build), S24 the switch.
- `specs/econ/SPEC.md` Production: the phi rule, the local floor, the input use, the pack column.

## Tests

`critical_inputs_nest_when_nothing_is_short`, `non_critical_input_at_zero_keeps_output`, the
goldens with the switch off; the phi column checked in `ceteris-pack` (every phi in [0, 1], D35
pairs at 1, the class shares of rated pairs within one pair of the targets).
