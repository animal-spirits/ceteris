# RFC 0466. The shipping-density operator from sea-lane flows

Status: accepted
Date: 2026-12-11
Design sections: 14 (`specs/workbench/SPEC.md`, Outputs), 17.1 (P142); ADR 0087
Release: 1.0, P3 (Task F2, #751 item 4)
Research: [The shipping-density operator from sea-lane flows](../docs/research/shipping-density-operator-2026-12-11.md)

## Summary

ADR 0087 adds synthetic observables scored against satellite products, and the workbench SPEC
gives shipping density "from sea-lane flows" the one operator at P3, with a table of one value per
province, member and tick. Neither says what is computed. AIS density counts vessel positions over
water, mostly on open-ocean lanes that belong to no province, and the manifest's AIS window is
January 2015 to February 2021, so ADR 0087's 2000-2010 fit cannot apply to it. The model knows
each crossing's tonnes per month but not the edges of its path. This RFC fixes the table's unit,
the quantity, how paths are recovered, and where the fit lives.

## Decisions

### D1. Unit and quantity of the `shipping_density` table

Options:

- A. Per province: tonnes through the province's port gateways. Measures port throughput, which is
  not what AIS counts, and leaves out open-ocean traffic.
- B. Per province: traffic in the province's waters, sea edges attributed to a coastal province.
  Needs a new pack attribute and an owner-side build; open ocean is assigned arbitrarily.
- C. Per sea zone (the pack's H3 resolution-1 zones, 725, already in `nodes.arrow`): tonne-km over
  the 12 months ending at the tick on the sea and canal edges of international crossings'
  least-cost paths; an edge whose two end nodes lie in different zones splits its length equally
  between them, and an edge with one zoned end (a port's connector to the sea) gives it all to
  that end's zone. The table's key is (branch, member, tick, zone). Domestic legs, which carry no
  units or path, are left out: a marked shortcut, #1271.

Recommendation: C, because it measures the traffic AIS counts, loses none of it, needs no new pack
data, and the AIS cells aggregate to the zones by the zone holding each cell's centre.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0654

### D2. Recovering the edges of a crossing's path

Options:

- A. Record the predecessor edge in `shortest_by` with its existing strict-less relaxation and
  lower-node tie order, so the edges are those of the path whose cost the kernel prices. Each
  crossing keeps a sparse list of (zone, km) for its sea and canal edges, built with the network
  for the base and bulk leg sets and rebuilt when the network changes. A good priced on its own
  iceberg legs (ADR 0279) is attributed on its class's base or bulk path, a marked shortcut
  (#1273): estimated at about 85 MB per list at 600 gateways and 356,080 crossings, one list per
  iceberg set would reach about 3.8 GB with a set per traded good.
- B. A separate path search for the operator (as in `ceteris-calibrate`'s cost trees). Its tie
  rule differs, so on ties its path can differ from the one the kernel prices.

Recommendation: A, because one path per crossing is computed once and shared (one fact, one
representation), and the observable then follows the same route as the cost.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0655

### D3. Where the operator's fit lives

Options:

- A. As ADR 0087: fitted on 2000-2010 and frozen. Impossible here: the AIS window starts in 2015.
- B. P142's shipping part is fitted cross-sectionally across sea zones against the AIS window, with
  the model's tonne-km averaged over the same months, in P9 with the subnational scorecard; P3
  writes tonne-km, the operator's input.

Recommendation: B, because it is the only fit the data allow, and fitting belongs with the
scorecard that uses it.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-11.
Row: ADR 0656

## Spec changes

- `specs/workbench/SPEC.md`, Outputs: the shipping-density operator is per sea zone, tonne-km over
  12 months on international crossings' sea and canal edges, paths as the kernel prices them
  (ADRs 0654, 0655).
- 17.1, P142: shipping density added; its fit is cross-sectional across sea zones against the
  AIS window, in P9 (ADR 0656).
