# RFC 0524. Shipping density: domestic legs by sea

Status: accepted
Date: 2026-12-18 (D2 order amended 2026-12-18, #1550: the text now states the class-first order the code uses)
Design sections: 14 (`specs/workbench/SPEC.md`, Outputs)
Release: 1.0 (P9, #1271)
Research: none; the decision follows ADRs 0654 and 0655 and RFC 0466's study

## Summary

ADR 0654 counts in the shipping-density observable only the sea and canal edges of international
crossings, because a domestic leg carries value but no units and no path; it marked the gap as a
shortcut (#1271). Coastal and inter-island shipping inside one country (China, Indonesia, Japan,
the US Gulf and Great Lakes, Europe's short-sea trade) is then missing from the simulated
tonne-km, and P142's cross-sectional fit across sea zones (ADR 0656) would read the gap as an
operator effect. The pack has 265,558 domestic legs beside 356,080 crossings. This RFC gives
domestic legs units and paths and adds them to the same per-zone sum.

## Decisions

### D1. A domestic leg's units

Options:

- A. The leg's value at the origin's price: `domestic_value / p_o`, origin units before any
  iceberg loss, the basis of `crossing_units` and the one the flow window already uses for a
  domestic pair's units. Nothing new is kept in dispatch.
- B. A `domestic_units` column in `Sourced`, filled in dispatch like `crossing_units`: one more
  vector per good and member (about 2 MB per good at the pack's domestic legs) for a second
  representation of a quantity the value and price already give.

Recommendation: A, because it is the same quantity on the same basis as the crossings', derived
where the flow window derives it, with no new state.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-18.
Row: ADR 0823

### D2. A domestic leg's path

Options:

- A. The predecessor edges of the province's least-cost tree, the very tree whose cost prices the
  leg, base or bulk by the good's class (ADR 0655), kept per domestic leg as (zone, km) with ADR
  0654's split rule and rebuilt with the network; each zone sums the base class's crossings, then
  its domestic legs, then the bulk class's, each in leg order. A good on its own iceberg legs keeps
  its class's path (#1273).
- B. A separate search for the operator: its ties can pick another path than the one priced.

Recommendation: A, because one path per leg is computed once and shared with the cost, and the
sum stays in one order whatever the thread count.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-18.
Row: ADR 0824

### D3. Access legs

An access leg joins a province to a gateway of its own country; one can sail (an island province
to a mainland port).

Options:

- A. Count them now: the inbound side needs units at the gateway, which dispatch does not keep
  per leg, so a new field in `Sourced`, sized before its share is known.
- B. Leave them out as a marked shortcut (#1546): measure on the full pack the share of access
  legs that sail and their sea km first, then add them if material.

Recommendation: B, because the size of the gap is unmeasured and A's cost is a new dispatch
field; the measurement decides.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-18.
Row: ADR 0825

## Spec changes

- `specs/workbench/SPEC.md`, Outputs: the shipping-density table counts the sea and canal edges
  of domestic legs too, at their value over the origin's price; access legs are a marked shortcut
  (#1546).
