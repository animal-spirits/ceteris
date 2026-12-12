# The shipping-density operator from sea-lane flows (2026-12-11)

Question (#751 item 4): what does the P3 operator of ADR 0087's shipping density compute, from
what, and in which table? The workbench SPEC says shipping density "from sea-lane flows" is the one
observable with an operator at P3; ADR 0087 says only "shipping density from trade flows on sea
lanes" and that operators are fitted on 2000-2010 and frozen.

## What the data measure

- The source is `wb-shipping-density` (World Bank and IMF Global Shipping Traffic Density,
  `crates/ceteris-pack/config/sources.toml`): AIS vessel positions counted per cell, one window,
  January 2015 to February 2021 as the manifest lists it. No reader exists yet.
- AIS density is traffic over water: most of it is on open-ocean lanes and approaches, not in any
  province. Port throughput is a different statistic (port calls, tonnes handled).
- The window starts in 2015, so ADR 0087's 2000-2010 fit and 2011-2020 holdout cannot hold for
  this observable: there is no AIS density for those years in the manifest.

## What the model has

Facts read from the code at main 60d0a28:

- Each traded good's crossings (gateway to gateway, between countries) carry per-tick
  `crossing_units` (`ceteris_trade::Sourced`, `source.rs`), filled by T2b dispatch and readable
  between ticks in `EconWorld.scratch.sourced`. Tonnes are units times `EconInputs.weight[g]`
  (tonnes per unit, BACI).
- A crossing's `Leg` keeps only cost per tonne and hours of its least-cost path. Paths are
  Dijkstra trees of cost and hours (`ceteris_geo::paths`), with no predecessor, so the edges a
  crossing uses are not known. Mode is not known either: a crossing between two ports may leave by
  road.
- The sea network is an H3 grid (resolution 3) of `Mode::Sea` edges plus chokepoint `Sea` and
  `Canal` links (`ceteris-pack` `geo/transport.rs`). Sea nodes carry no province. Every pack
  already writes each sea node's zone, its H3 resolution-1 parent (725 zones, `nodes.arrow`
  column `sea_zone`, `sea_zones.arrow`); the runtime graph does not load it yet.
- Domestic legs carry value only, no units, and no path.

## Options for the unit of the table

1. Per province, port throughput: tonnes through each province's port gateways. Needs the
   gateways' kind and path modes at runtime and the pack-to-economy province map. It measures
   ports, not the traffic AIS counts, and leaves open-ocean traffic out.
2. Per province, traffic in its waters: sea edges attributed to a coastal province (nearest, or EEZ
   polygons). Needs a new pack attribute and an owner-side pack build, and the attribution of open
   ocean to a province is arbitrary.
3. Per sea zone: tonne-km on sea edges by H3 resolution-1 zone. The zones are in every pack, AIS
   cells aggregate to them by the zone that holds each cell's centre, 725 rows a tick keep the table small, and no
   open-ocean traffic is lost or assigned to a province.

## The quantity

Tonne-km over the 12 months ending at the tick, so it matches the annual country-pair flow window
the model already keeps (`FlowWindow`) and averages out the month. For each crossing, tonnes
shipped that month times the length of each sea or canal edge on its least-cost path, the edge's
length split equally between its two end nodes' zones when they differ. International crossings
only at P3: domestic legs have no units and no path, so domestic coastal shipping is a marked
shortcut tracked by its own issue.

## Paths

Recording the predecessor edge in the same Dijkstra (`shortest_by`), with the same strict-less
relaxation and lower-node tie order, gives the edges of the very path whose cost the kernel uses.
Each crossing's sea part is then a short sparse list of (zone, km), built once per network for the
base and bulk-repriced legs and rebuilt when the network changes (a chokepoint closure or
`set_network`). Per-good iceberg legs are left on their class's path: a list per set is estimated at
about 85 MB at 600 gateways, and a run can have 45 sets (#1273).

## Fit

The observation operator that maps tonne-km to AIS counts (P142) is fitted where the data are:
cross-sectionally across sea zones, against the AIS window, with the model's tonne-km averaged over
the same months. That fit and its holdout belong with P142 and the subnational scorecard in P9.
P3 writes the model's tonne-km, the operator's input.

## Recommendation

Option 3 (per sea zone), tonne-km over 12 months on sea and canal edges of international crossings'
least-cost paths, paths from predecessor-tracked trees with the kernel's tie rule, and the AIS fit
cross-sectional in P9. Domestic coastal shipping is a tracked shortcut.
