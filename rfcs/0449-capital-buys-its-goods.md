# RFC 0449. Capital that buys its goods: enterprises pay for the pipeline, pops save the investment share

Status: accepted
Date: 2026-12-11
Design sections: 7.4, 8.6
Release: 1.0, P5 (#534, ordered by #1094)
Research: [Capital that pays for its goods: who buys the pipeline's inputs, and how big is the order](../docs/research/capital-stock-flow-2026-12-11.md)

## Summary

The capital switch (ADR 0204, RFC 0351, ADR 0366) fills every pipeline stage without anyone
buying the goods, while the pops' fixed investment shares (ADRs 0301 to 0306) buy the same goods
and consume them on arrival. Capital appears from nothing and the investment spending vanishes.
#1094 ordered the fix before the switch is wired into a run. This RFC decides who buys the
pipeline's goods and with what money (D1), and the order that stands in for the 7.4 logit (D2).
With the switch off nothing changes. With it on, the toy world's real output stays within 0.3% of
the switch off over 20 years and posted prices within 2.4%.

## Decisions

### D1. Who buys the pipeline's goods, and who pays?

Options:

- A. Enterprises buy them through their E3 input orders and pay from their own cash; system 234
  draws what the stages need from the enterprise's stock and fills by the scarcest good; pops keep
  their investment share unspent as saving: the stock-flow closure of Godley and Lavoie (2007)
  and of the agent-based models built on it (Dosi et al. 2010, Caiani et al. 2016), and 7.4's
  "financed from retained earnings".
- B. As A, but household and government demand are rescaled by 1/(1 - s) so pops still spend all
  their money: nominal demand rises by 1/(1 - s); measured +10% on the price level.
- C. Pops keep buying the investment goods and the arrivals are routed to the enterprises'
  pipelines: the pop pays for a firm's capital, and the firm's investment does not depend on its
  own cash or surplus, which the 7.4 logit and section 9's credit need.

Recommendation: A, because every unit of capital is then a unit of goods bought and paid by the
enterprise that holds it, nominal demand is unchanged at switch-on, and retained earnings finance
investment as 7.4 states.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0615

### D2. How large is each enterprise's order until the logit exists?

Options:

- A. Each country orders the sum of its investment shares times its pops' money plus this tick's
  wages, at switch-on; split over its enterprises by base gross operating surplus,
  (1 - s_L) times base value added; each enterprise's goods mix is the investment shares over the
  buyer price index at its province, so a unit of capital costs a unit of money at switch-on;
  fixed per tick. Amends ADR 0366's order of the GFCF share times value added.
- B. Shares times the pops' money alone: half the investment the pops bought; measured 10%
  deflation.
- C. Shares times last tick's income: undefined at tick 0, where the income accounts are zero.

Recommendation: A, because it reproduces the pops' investment spending at switch-on, puts the
investment where the capital income is, and is the only base defined at tick 0.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0616

## Pass criteria

Fixed before the build: with the switch off the goldens do not move; with it on, the goods drawn
at switch-on prices equal the work the pipeline pays, the ledger invariants hold every tick,
capital accumulates through the pipeline from goods bought, and state hashes agree across 1 and 4
threads and after a snapshot replay. Drift of the full pack's data state with the switch on is a
measurement, reported when the switch is wired into a run (#534's next step), not a criterion.

## Spec changes

- spec/07 7.4: the stand-in order and its financing are ADR 0616 and ADR 0615; ADR 0366's order
  rule is amended.
- specs/econ/SPEC.md, Three demanders: with capital on, pops keep the investment share unspent
  and enterprises buy the pipeline's goods (ADR 0615).
- specs/money/SPEC.md, system 234: draws the pipeline's goods from the enterprise's stock
  (ADR 0615).
