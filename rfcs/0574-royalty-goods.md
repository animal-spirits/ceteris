# RFC 0574. Which goods pay royalties

Status: accepted
Date: 2026-12-24
Design sections: 9.6; money SPEC (Fiscal state, Fiscal start); refines ADR 0870
Release: 1.0, P5a (#1657)
Research: the pack's industry map (`ceteris-pack/src/econ/goods.rs`, `icio_industry`)

## Summary

ADR 0870 takes royalties "ad valorem on the tick's sales of each enterprise whose good is in ISIC
section B". The ten goods do not follow the section. Coal and other mining (good 2) is section B
alone: divisions 05, 07 and 08. Crude oil, gas and refined fuels (good 1) is 06 and 09 with
refining, 19, which is manufacturing. An enterprise's sales of good 1 do not say how much was
extracted.

## Decision

### D1. Which goods pay?

Options:

- A. Every good that holds a division of section B: goods 1 and 2 of the ten. The rate is the
  2000 revenue over the run's own base (ADR 0884), so each country collects its 2000 royalties
  whatever part of good 1 it refines, and one that only refines has no revenue to match and rate
  zero. A country that both extracts and refines taxes refining at the same rate, so its royalties
  follow the sales of both.
- B. Good 2 alone, the only pure one. Oil and gas would pay nothing. A country whose 2000 revenue
  is oil royalties has no base for them, and ADR 0894 then refuses the section.
- C. Good 1 at its share of extraction by country. The input-output table has that share, but no
  pack column does, and it would hold the 2000 share for the whole run. It is the better base once
  a goods table splits crude from refining, where A becomes exact with no share at all.

Recommendation: A, because it keeps the largest royalties, oil's, on the enterprises that pay them,
matches 2000 revenue in every country, and needs no data the goods table will not make redundant.

The list is state of the fiscal system (`Government::extractive`), set where the section is built,
as the energy goods of system 233 are. A goods table with more goods lists its own.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0970

## Spec changes

- Money SPEC, Fiscal state and Fiscal start: section B sales are the sales of the extractive goods,
  1 and 2 of the ten.
