# Trade SPEC

Status: approved (owner, 2026-10-23)
Phase: P2
Design sections: 3.4, 4.4, 4.6, 5.4, 8.1, 8.2, 8.3, 8.4, 8.5, 17 (P01-P05, S01, S02, S05), 19.4, 21.1 (P2); ADRs 0012, 0015, 0016, 0017, 0018, 0019, 0020, 0021, 0022, 0023, 0093 (kernel range, log-domain weights) and 0097 (dispatch)

## Purpose

`ceteris-trade` owns province markets and the movement of goods between them: one price and
one inventory per (province, good), the stock-flow price rule, the two-level trade kernel built
from `ceteris-geo` path costs, destination sourcing (ADR 0015), origin clearing across ticks (ADR
0016), the per-buyer pipeline of goods on order, and the payments that go with shipments. It does not own production, labour or demand (`specs/econ/SPEC.md`); it sees
them only as quantities offered to and demanded from each market.

## Deviations from DESIGN.md (approved with the spec)

| Design | P2 | Why |
|---|---|---|
| Develop P1-P3 on a European slice (21) | Full globe, 4,594 provinces | Owner decision; ADR 0012 |
| Per-tick unbalanced Sinkhorn over both marginals (8.3) | Destination sourcing in value (ADR 0015): each destination spreads its spending over origins with Eaton-Kortum shares K_od p_o^-theta / Phi_d on the two-level kernel; origin markets clear the orders against output and merchant stock across ticks, one normalization per tick (ADR 0016). Balanced Sinkhorn is the S02 full solve, in the GE reference only | Flows keep the gravity form and are homogeneous of degree zero in prices; one destination normalization followed by the origin price update is one Sinkhorn sweep spread over ticks, with the same frictionless fixed point. ADRs 0013, 0015, 0016 |
| Per-unit plus iceberg costs (5.4, A7) | Iceberg only (S05 = iceberg): tau = 1 + c w_g + lambda_g T at reference prices, the second term the time cost of transit (Hummels and Schaur 2013) standing in for 5.4's carrying cost; risk and per-unit composition effects deferred to P8 (freight) | Per-unit costs need a transport sector that owns fleets; iceberg nests exactly in the GE reference. Freight alone gives distance elasticities far below H2's range (owner decision: add the literature time cost, nothing fitted to H2) |
| Route-choice costs with A = t^-theta, the trade elasticity (ADR 0017 as accepted) | Least-cost legs (S05) in P2; route choice with a separate dispersion theta_r (P44) is built and tested but off, deferred past P2 (owner decision, 2026-10-24) | With theta the spectral radius on the P1 graph is 6.5 (coal) to 27 (machinery) at theta 5; with theta_r at its prior's upper end (182) still 2.96 (coal) to 6.04 (machinery), and radius 0.99 needs theta_r 4,700 to 880,000, driven by short sea-grid edges. Per-edge factors also compound (coal Rotterdam to Shanghai 13.1 against 3.6 under S05). ADR 0017, Deferral |
| Kernels per (theta class, weight class) (ADR 0018) | Kernels per traded good, each good at its theta class's value (5 classes, ADRs 0023, 0101 and 0408); `TradeParams.theta_class` carries the map | In P2 each good has its own weight w_g, so weight classes are goods and theta classes add no kernels while goods number 7 (ADR 0018, Mapping to P2 as built) |
| Utilities, construction and services traded through demand frictions (7.1) | Not traded between provinces in P2 | Province-local markets; cross-province service frictions arrive with P8 |
| Walrasian clearing mode (S01) | Built, off by default (Clearing prices, below; ADRs 1109 to 1112) | V1 uses the stock-flow rule converging to the GE reference, which is the stronger test; the mode is for comparison with the rule |
| Buyers price goods at the posted price (8.2) | Buyers of a traded good pay q_d = Gamma_d,g P_d, the CES index P_d = p_min Phi_d^(-1/theta) times a constant per cell fixed at the calibration point, where it makes q_d the delivered unit price of the physical arrivals, 1 / alpha_d (ADR 0200; owner ruling 2026-10-30, option A). Every route carries the selection multiplier s_r = c_r / q_d, c_r = p_o (1 + t) tau_r its physical delivered cost, so a unit of spending arrives as 1 / q_d units whatever its origin | Eaton-Kortum: a destination buys from each origin only the goods that origin is best at, so the price paid does not depend on the source and is the index (ADR 0200). The earlier rule, q_d = 1 / alpha_d at every price (owner decision, 2026-10-24), priced each origin's goods at its average cost: a rise in a border cost could lower q_d, and the ACR welfare formula failed (benchmark of 2026-10-28). Gamma per cell keeps the ADR 0089 steady state, and d ln q_d = d ln P_d away from it |
| Merchant stocks targeted by coverage (8.2) | Enterprises order up to an inventory position (stock plus goods on order) of (1 + cover + L) months of use, cover = 1, L the sourcing-weighted expected months in transit of the input (owner decision, 2026-10-24); see the econ SPEC | A fixed two-month position that counts goods on order cannot hold a month in transit: importers bound at the equilibrium and V1 failed on the island (MIGRATION Task 3) |
| Rationing within the tick after Pichler et al. (2022): priority by default (households' essential consumption, then intermediate users by contract, then the rest), proportional and mixed as S11 (8.2, 17.2) | S11 is `EconParams.rationing`, shared between intermediate users (index 0) and households (index 1) of what a market has: S + Q at an origin market (T3), the output left after the same-tick chain at a local market (T3; econ SPEC, Production). With A available and orders D_int, D_hh, D = D_int + D_hh, every class is filled when D <= A; otherwise: **Proportional** fills both at A / D. **Mixed** fills intermediate users at min(1, A / D_int) and households at max(A - D_int, 0) / D_hh (1 without household orders). **Priority** (default) serves households' essential consumption first, then intermediate users pro rata, then the rest; with `section.essentials` on (off by default, ADRs 1310 and 1311) the essential part of the orders is E, and households get min(E, A), intermediate users min(1, (A - E)^+ / D_int), and households what those leave (`Rationing::fill_first`, `essential_orders_come_first`); E of a traded good is what its buyers' essential spending orders at the origin through the same sourcing, worked out only for a good that is short somewhere. Without the section E = 0 and Priority fills as Mixed (`mixed_rationing_matches_definition`). Inside the same-tick chain intermediate users of a local good are served before households: the chain runs at E2, before household demand is posted (ADR 0020, Mapping to P2 as built); with the section the producer first keeps the essential orders of the month before (`Province::keeping`) | Sources. Pichler, Pangallo, del Rio-Chanona, Lafond and Farmer (2022, JEDC 144, 104527, Section 2.2.2, eqs. (15) to (17), p. 8) use proportional rationing only: industry j delivers O_ji x_j / d_j to industry i, households receive c^d_i x_i / d_i; for other rules they refer to Pichler and Farmer (2021). That paper (Economic Systems Research 34(3), 2022, 273-293; read as arXiv 2101.07818v2, Section 4.2) defines (a) strict proportional rationing (Algorithm 1, eqs. (7) to (11), p. 8: r_i = x_i^max / d_i for all customers) and (b) mixed proportional/priority rationing (Algorithm 2, eqs. (12) to (16), p. 9): intermediate customers are rationed pro rata on r_i = x_i^max / sum_j a_ij d_j (eq. 12), so final demand plays no part in the bottleneck, and final demand takes the residual f_i = max(x_i - sum_j a_ij x_j, 0) (eq. 15). Mixed above is (b) with x_i^max = A, Proportional is (a). Their (c), priority as largest customer first, is not built: DESIGN 8.2 names its own priority order |
| Stock-flow price rule at kappa1 0.2, kappa2 0.1 (8.2) | Inventory term off by default (kappa2 = 0) and slower price speed (kappa1 = 0.05) (owner decisions 2026-10-24: kappa1 0.02 for stability, then 0.05 with expected inflation, MIGRATION Task 6) | The derived region (Stability region, below; ADR 0019) puts kappa1 0.2 outside for the theta-10.57 goods and kappa2 0.05 outside in the default mode. At kappa1 0.02 the world price level returns too slowly for the expectation loop: every P45 gain in the prior broke V1 (0.006: 1.02e-2) or the ledger (0.25 and up); at 0.05 with gain 0.006 V1 is 3.14e-5 and a small deviation decays by 0.99644 / 0.99676 per tick (frictionless / default; the blessed fixture after MIGRATION Task 8, reproduced by `p2_expectation_sweep.rs`; 2.4e-5 and 0.9963 / 0.9969 when measured at Task 6). Growth factor per tick of a small deviation from the fixture's GE equilibrium, ticks 300 to 600, at the per-good thetas (MIGRATION Task 6, pi^e = 0; frictionless / default): kappa1 0.02, kappa2 0: 0.9954 / 0.9954, the same with every crossing lag at 3; kappa1 0.05: 0.9862 / 0.9871; 0.1: 0.9718 / 0.9756 (lag 3 the same); 0.2: 1.0000 / 1.0000 (oscillates, lag 3 the same). kappa2 0.05: kappa1 0.02: 0.9876 / ledger overflow (lag 3: 0.9881 / 0.9998); 0.05: 0.9738 / 1.0014; 0.1: 0.9999 / 0.9978; 0.2: 1.0000 / 1.0000. The stock integrates the gap and feeds the money and trade-balance loop (Task 7b) |

## State components

| Component | Entity | Type | Units | Initialized from |
|---|---|---|---|---|
| Price p | (province, good) | `f64` | numeraire per unit | 1.0 (2000 world reference price) in the data state; the calibrated posted price in the calibrated steady state (econ SPEC, Initial state; ADR 0089) |
| Inventory S | (province, traded good) | `f64`, also held in the ledger | units | s_g x the origin's own base output Y0 in the data state; the calibrated S = s_g Q in the steady state (econ SPEC, Initial state) |
| Last demand D (orders by class at origins), last supply Q, last sales | (province, good) | `f64` | units per month | zero; the calibrated D = Q = sales in the steady state |
| Clip ticks: ticks at which the price step clip bound | (province, good) | `u32` | ticks | zero |
| Expected inflation pi^e and the world price index I of its last update | world; one per currency area with the currency layer on (ADR 0484) | `f64` | log points per month; numeraire | 0 and the index at the initial prices (the data state's, or the calibrated steady state's) |
| Buyer price q_d (traded) or posted price (local) | (province, good) | `f64` | numeraire per arriving unit | sourcing at the initial posted prices (the data state's, or the calibrated steady state's) |
| Selection constant Gamma_d,g (ADR 0200) | (province, traded good) | `f64` (`ProvinceData::gamma`; static) | | the data state's 1 / (alpha_d P_d) at prices 1, or the calibration tables' value at the calibrated prices; 1 where no origin is reachable |
| Trade kernel legs | domestic pairs, province-gateway legs, gateway pairs, per traded good | `f64` K = tau^-theta_g and the reciprocals 1 / tau, 1 / (tau (1 + nu)), 1 / (1 + t), CSR | | least-cost leg costs (S05) at load; per-leg factors from `Network.route_taus` where the benchmark's iceberg shocks set them (ADR 0778); rebuilt when the graph version moves |
| Transit lag | (gateway pair, traded good) | `u8` | months | the hours of the good's least-cost crossing |
| Pipeline: goods paid for and in flight | (delivery slot 1 to 4, traded good, buyer), stored good-major (ADR 0332; snapshot bytes buyer-major, ADR 0333) | `f64` | units | empty; in the calibrated steady state, j ticks ahead one month of the shipments of every arrival slot j or later |
| Tariff wedge, and NTB factor and export tax where set | (importer country, exporter country, tariff group) | `f32` | ad valorem | 2000 tariffs (econ pack); the border friction nu is per good, `TradeParams::border_nu` |
| Per-market expectation pi^e_og and storage order b | (province, stored good) | `f64` | log points per month; units | 0 (Competitive storage, below) |
| Smoothed sourcing weights (S12), demand forecast Q_bar, the anchor's base and chain, posted export prices | each with its switch | `f64` | | opened by the switch (their paragraphs, below) |
| Market, gateway, transit accounts | ledger | money `i64`, goods `f64` | | opened at load |

A unit of good g is the quantity worth one 2000 US dollar at the world reference price. Goods
are innermost in every goods-indexed array (19.4). The goods count is a pack value, not a
compile-time constant: `Goods` (`ceteris_trade::goods`) holds the rows of `econ_goods` (names,
the traded prefix, storable flags, tariff groups, PIGL categories), and every goods-indexed
array is sized from it. Traded goods come first, `0..traded`, local goods after. `TradeParams`
carries its `Goods`, and its per-good vectors have one entry per good (`check_goods`). P2 has 10
goods, 7 traded (`goods::p2`), which the fixture and the 2000 pack use.

## Equations

Symbols: o origin province, d destination province, a and b gateways, A and B countries,
g good, theta = theta_g = P01 of good g (its class's value, ADR 0023) times P150 (1 by default), w_g weight per value (tonnes per unit, econ pack), c path cost per tonne
(`ceteris-geo`).

**Leg factors.** Least-cost legs unless the network carries per-leg factors (`Network.route_taus`,
`LegTaus`), which replace them leg by leg. The comparative-statics benchmark's border and
non-tariff shocks (`ceteris_calibrate::shock`, ADRs 0200, 0207, RFC 0370) set them: they fold
the kernel's least-cost factors, bulk legs included, into `route_taus` and scale the shocked
crossings, and the fixture's unreachable island does the same (ADR 0778). Route choice would set
them too (below, parked):

- Least-cost legs (S05; the P2 default, the fixture and the pack): for a leg with least-cost path cost c (USD per tonne)
  and transit time T (days, hours along the same path / 24),
  `tau_leg,g = 1 + c * w_g + lambda_g * T` (iceberg; geo SPEC mapping at p = 1).
  *Bulk freight rate (ADR 0247).* For a good of a class of freight c (`TradeParams::freight_class`, the theta class among the ten goods, ADR 1289) with P154 `bulk_sea[c]` or P155
  `bulk_port[c]` other than 1, c and T are those of the least-cost path on the graph repriced
  with the sea cost per tonne-km (P04c, sea and canal edges) times `bulk_sea[c]` and the listed
  and minor port fees (P04m) times `bulk_port[c]`, everything else at P04 (`Network.bulk`, legs
  with the same endpoints in the same order as the base lists, built by
  `EconInputs::network_from_graph`). On by default (owner ruling 2026-10-30; ADR 0247, As built):
  classes 3 (good 2) and 4 (good 1) use the bulk legs at the sourced values, classes 0 to 2 the base
  legs (ADR 0408). Every class off 1 must share one pair of multipliers. The fixture's hand-built network
  builds its bulk legs itself (sea crossings at P154 times its sea cost per tonne-km; it has no
  ports, so P155 scales nothing); hand-built test networks without bulk legs and the fixture's
  unreachable island (route taus) run with the rate off (`TradeParams::bulk_off`); the island
  folds the bulk legs into its route taus for the goods of a bulk class. A network
  with bulk legs and route taus is rejected. `BulkLegs`
  records the multipliers it was built with, and the kernel rejects parameters whose bulk rate
  (classes, P154, P155) differs from the network's, so P154 and P155 take effect only through
  the network built at load. Tests:
  `bulk_legs_price_the_bulk_classes`, `bulk_rate_must_match_the_network` (kernel),
  `bulk_rate_rejects_nan`, `bulk_rate_is_on_for_class_3_by_default` (params), `bulk_rate_reprices_sea_and_port_fees` (geo),
  `bulk_legs_follow_the_bulk_paths`, `bulk_rate_can_switch_the_path` (econ pack),
  `routing_matches_rust` (reference CLI).
- Least-iceberg legs (ADR 0279, accepted 2026-11-01; built, off until its ablation test passes,
  an off-by-default mode, #1483 (ADR 0779): `TransportParams::path_choice = Iceberg`, read from
  the graph's parameters by `EconInputs::network_from_graph`, or chosen by
  `EconInputs::network_on`; a run reaches it with its calibration (RFC 0530 D1, ADR 0839):
  `ceteris export` and `ceteris calibrate --pack` take `--iceberg-paths`, the loader builds the
  inputs on the legs the calibration's digest names, and `--switch iceberg_paths`
  (`section.iceberg_paths`) pairs with such a calibration both ways; switch-on test
  `section_switches::iceberg_paths_switch_on` on the CI pack calibrated on the legs,
  `scripts/pack-ci-iceberg.sh`): per traded good, the leg's path minimises
  `sum_e (w_g c_e + lambda_g h_e / 24)`, so `tau_leg,g = 1 + that minimum`; the hours come from
  the same path. Domestic, access and crossing legs all use it. Goods with equal
  `lambda_g / w_g` and the same bulk freight rate share one leg set (`Network.good_legs`:
  `GoodLegs::set` names each traded good's set in `GoodLegs::sets`, one entry per traded
  good (P3 G2: the traded prefix of the pack's goods);
  each set has the base lists' endpoints in their order, since the weight changes no edge's
  reachability). A bulk class's goods take their trees on the graph at the bulk rate, so the
  kernel's bulk check is unchanged. The kernel prices a good on its set when `good_legs` is
  present, else as above; route taus and good legs together are rejected. The inputs digest
  appends the sets only when present. `ceteris_calibrate::costs::country_costs` follows
  `Transport::path_choice` (default: `TransportParams::default().path_choice`) with the same
  per-good weights, so the gravity sample sees the kernel's paths. The export's `legs` table
  keeps the base and bulk legs only; the reference reads the kernel tables, which carry each
  good's factors. A graph repriced at other parameters takes their `path_choice`. The freight-cost trees stay for the map mode. Tests:
  `iceberg_flies_light_goods_and_ships_heavy_ones`, `iceberg_at_zero_time_cost_is_freight` and
  `iceberg_tree_is_least_weight` (geo paths), `good_legs_price_each_good_on_its_set`,
  `good_legs_must_match_the_time_costs` and `good_legs_must_match_the_base_legs` (kernel),
  `iceberg_legs_price_each_good_on_its_paths`, `iceberg_at_zero_time_cost_is_freight` and
  `iceberg_legs_are_thread_count_independent` (econ pack),
  `iceberg_country_costs_follow_the_kernel` (calibrate gravity).
- Route choice (ADR 0017; built and tested in `ceteris-geo`, parked: no run reaches it, wiring
  issue #235, after 1.0, ADR 0777; the pack leaves `Network.route_taus` `None`): per good,
  `tau_leg,g = z^(-1/theta_r)` over every walk on the transport graph with edge factors
  `t = 1 + c_kl w_g + lambda_g hours_kl / 24` and dispersion theta_r (P44), and the transit
  time is the route-probability-weighted hours (geo SPEC, Route choice). Domestic legs solve on
  the country's subgraph, access and crossing legs from each gateway on the whole graph. Factors
  below 1 are rejected (a leg would create goods).

```
K_leg,g   = tau_leg,g ^ -theta
```

lambda_g is the ad valorem cost of a day in transit (P43). Crossing lags use the leg's hours
under either source. Inside a province trade is costless (A2): K_oo = 1.

**Active markets.** A traded cell (o, g) has an origin market if an enterprise of province o
produces g with positive capacity (A VA0 > 0); a local cell (d, g) has a province market if
anyone at d buys g (its country's final demand share Omega_g > 0 or a local enterprise uses g
as an input). Only active cells carry a price state; destinations are every province with
spending. Origin weights are held in log scale, per country (ADR 0093): ln w_o = -theta ln(p_o /
p_A) with p_A the lowest active price of o's country A, and the country's shift s_A = -theta
ln(p_A / p_min). Each destination d of country B splits its access Phi_d into a home part (its
home and domestic routes, in B's origin scale s_B) and an abroad part (through its gateways, in
B's destination scale s'_B, the largest shift among the foreign countries with a gateway that has
access and a crossing with K > 0 into B), and combines the two in log space. A crossing's terms
move from A's origin scale into B's destination scale by exp(s_A - s'_B) <= 1, computed once per
good and price vector for linked pairs only, and cannot overflow. Spending per unit of access
E_d / Phi_d is taken per part, in that part's scale: where the two scales differ by more than
709.78, so that the exponential of their difference overflows, the other part is moved into this
part's scale in log space, and it overflows only when its true value does, leaving this part a
share below part / f64::MAX, taken as 0. Where E_d / Phi_d itself is beyond f64 (a part near the
smallest normal f64 times large spending), every destination's E_d / Phi_d is carried as 2^-k of
its value and the orders and dispatched flows built on it are scaled back by 2^k, so flows stay
finite and spending is conserved; k is 0 otherwise, which leaves every bit unchanged. The GE
reference keeps one global scale and divides E_d by Phi_d directly, so it matches only where
neither underflows nor overflows, as on every pack and fixture price vector. A term is lost to
underflow only when it is below about 1e-308 of the largest term of its part, kernel factors
aside, so a price spread between countries alone makes no destination unreachable. There is no
weight floor: a destination is unreachable (buys nothing, infinite buyer price) only when
neither part is at least the smallest normal f64, that is when no path with K > 0 leads to it
from an active origin or every such path's product of weight and kernel factors underflows (for
example legs near tau 1e4 at theta 64.85, each K about 4e-260). Where a source is so dear (about
1e57 against its buyers' best at theta 5) that the units it ships, value / p_o, fall below the
smallest normal f64, those units lose their precision.

**Two-level kernel.** Domestic pairs (o and d in the same country) use the direct path:
K_od = tau_od^-theta, dense within each country. A cross-border pair is reached only through
gateways of the two countries:

```
K_od = sum over a in G(A), b in G(B) of  K_oa * m_a * K_ab * m_b * K_bd
K_ab = (tau_ab * (1 + nu_g) * D_AB,g * ntb_AB,g * (1 + t_AB,g) * (1 + x_AB,g)) ^ -theta_g
ln D_AB,g = (s_c epsilon / theta_g) * (ln d_AB - ln d_0,c)
```

D is the distance cost that freight does not carry (ADRs 0272, 0375, 0412, 0415): epsilon P158, s_c P179 per
theta class c, d_AB the population-weighted distance between the countries. It is an iceberg cost, destroyed at
the crossing with nu. `ceteris calibrate --pack` fits it by default (`--no-epsilon-fit` leaves it out; econ
SPEC, Calibration) and `Network::pair_distance` carries it. Without a calibration's distance tables D = 1, as on
the fixture.

m_a is the gateway's mass (ADR 0092), its share of its country's 2000 trade throughput, so the
masses of a country's gateways sum to 1 (`Network.gateway_mass`, checked to 1e-12 at
`Kernel::build`): access no longer grows with the number of gateway pairs, and duplicating a
gateway with half its mass on each copy changes no flow (`duplicating_a_gateway_with_half_mass_changes_no_flow`,
1e-12). The pack has no throughput per gateway, so every gateway of a country with k gateways
takes 1/k. The masses fold into the crossing factor, k = m_a m_b K_ab, so the low-rank
evaluation and the stored reciprocals are unchanged. nu_c is the border friction of good g
(P05, one per good, `TradeParams::border_nu_of`): its theta class's value (each friction group is a class, ADR 0408, which subsumes ADR 0276). Factors are f64: an f32 ln K resolves K only to 1.5e-5 at tau 1e4 and theta 64.85
(about 4e-260, `kernel_round_trip_at_extreme_tau`), beyond ADR 0093's 1e-7, so K is
stored in f64 (ADR 0093's second option), which holds it down to about 1e-308.

nu is the non-tariff border friction (P05): an iceberg cost, destroyed at the crossing and
tallied as border loss. `Wedges.ntb` (ADR 0337) multiplies it per (importer, exporter, tariff group), an iceberg factor of at least 1, empty meaning 1: the crossing loss is `tau (1 + nu_g) D ntb`. Edit targets `trade.border_nu.<good>` (ADR 0336) and `ntb.<i>.<e>.<g>` (test `ntb_edit_sets_the_wedge_survives_snapshot_and_rejects_bad_values`, kernel test `crossing_includes_border_and_tariff`). An empty `ntb` adds nothing to the snapshot, so existing goldens do not move; an edited one rides after the tariffs in the snapshot's tariff list. t is the applied tariff: a routing wedge only, no goods lost; its revenue
is paid in money (Payments, below). `Wedges.export_tax` (ADR 0908) is the exporter's ad valorem tax x on the origin price, above -1 (a negative x a subsidy), same index as `tariff`, empty meaning 0; edit target `export_tax.<exporter>.<importer>.<group>`, `set` only. The duty stacks as `(1 + t)(1 + x)`, the tariff levied on the price including the export tax (WTO Customs Valuation Agreement, Article 1), so the crossing factor is `m_a m_b (tau (1 + nu) D ntb (1 + t)(1 + x))^-theta_g`, also a routing wedge only. An empty table adds no leg, no snapshot bytes and no hash input, so existing goldens do not move. The sum over gateway pairs is
the entropic route choice of Allen and Arkolakis (2022): parallel routes add access. Gateways
belong to one country; a land crossing is two gateways, one on each side, joined by the crossing
edge.

**Sourcing (ADR 0015).** Each tick destination d spends E_d,g (numeraire, tariff included) on
good g: households by PIGL at the buyer price (ADR 0021), enterprises their input orders times
the buyer price (econ SPEC). Spending goes over origins and routes with Eaton-Kortum shares at posted
prices (naive expectations, S04 adaptive-only in P2):

```
X_od = E_d * K_od * w_o / Phi_d,      Phi_d = sum_o K_od * w_o,      w_o = (p_o / p_min)^-theta
P_d  = p_min * Phi_d^(-1/theta)       (CES index, tariff included)
```

K carries the tariff on crossings, so X is what d pays: origin o is ordered X / (p_o (1 + t))
units and ships them, and its route melts them by the physical tau (iceberg, and the border loss
on crossings). The home route (o = d, K = 1) is part of the sum. Buyers pay the CES index
(ADR 0200, selection on trade links):

```
q_d = Gamma_d * P_d                   (buyer price, tariff included)
s_r = p_o (1 + t) tau_r / q_d         (selection multiplier of route r from o to d)
```

A shipped unit arrives as s_r delivered units, so every route delivers X / q_d units and a unit of
spending buys 1 / q_d units whatever the origin: in Eaton-Kortum a destination buys from a far
origin only the goods that origin is best at, so the price paid is the same for every source.
The gain is real output of the origin's best producers, which need 1 / s_r of the cell's
average inputs per delivered unit (econ SPEC, Production); the dispatch books it as the
selection term, delivered units less the units that survive the melt, beside the melt itself.
It is negative on a route whose physical cost is below q_d (the kernel cost also carries the
time cost, the border friction nu and the gateway masses, which melt nothing).

Gamma_d,g is fixed per cell where the world was calibrated: there q_d equals the delivered unit
price of the physical arrivals, 1 / alpha_d with alpha_d = sum over routes of X / (E_d p_o (1 + t)
tau), the buyer price before ADR 0200. In the data state that is 1 / (alpha_d P_d) at prices 1
(`world::base_delivered_prices`); a calibrated world reads it from the calibration tables (econ
SPEC, Calibration). Away from that point q_d moves with P_d alone, so d ln q_d = d ln P_d and the
ACR welfare formula holds exactly. No pow is needed: the dispatch carries value by arrival slot
through the gateways and divides by q_d at the destination. (ADR 0200 first wrote s_od =
Gamma^-1 (K_od / pi_od)^(1/theta); that is p_o / P_d, without the trade cost; errata in the ADR.)
The arrival slots (0 home, 1 domestic or a lag-0 crossing, 2 to 4 a crossing with lag 1 to 3)
weighted by delivered units, which is by value, give the expected lead L_d,g in months.

**Sourcing inertia (S12; ADRs 0027, 0633, 1117, 1294, 1295, 1334; built, off by default under ADRs 0590 and
0638).** Design in spec 8.3. With S12 on, each cross-border source holds a quantity weight, the
gateway weight per unit delivered K_ab / (tau (1 + nu) (1 + t)) (nu P05) and the price of the
origin country's sellers together, (sum_o p_o^-theta_g)^(-1/theta_g), in the numeraire at the month's exchange rates (ADR
1117), at power -(theta_g + 1) (theta_g P01), and both move toward the kernel above in logs (ADR 1142) at the
monthly rate rho (P53, one rate for every class, ADR 0588; `TradeParams::rho`,
`partial_adjustment`, and
`world::next_smoothed_price`); the spending weight is each times its current cost, every seller of a
country carries the country's gap, so buyers choose freely among them (ADR 1295), and buyers
pay the current delivered price at once. What they get for it is the CES aggregate of what the sellers they hold ship them
(ADR 1294): with s_r = w~_r / Phi~ the spending held on a route and w_r = K_r p_o^-theta that of a free choice, a unit costs
(sum_r w_r^(1/(theta+1)) s_r^(theta/(theta+1)))^-((theta+1)/theta), a second pass of the low-rank evaluation below over
`Kernel::held_basket`, whose k is k*^(1/(theta+1)) k^(theta/(theta+1)), at the origin prices p^(1/(theta+1)) p~^(theta/(theta+1)). Once the month's
orders are cleared, `EconWorld::leave_unserved` multiplies the weight held of each country and traded good by the part of its
orders that its sellers together filled, down to a thousandth of what its price asks for; it comes back at rho (ADR 1334). At rho = 1, the default, every weight is
its target and the run is the rule above bit for bit. Tests: `sticky_sourcing_runs_through_a_tariff_edit`,
`sticky_sourcing_is_as_slow_for_an_exchange_rate_as_for_a_price`, `a_duty_reaches_a_slow_buyer_at_once`,
`buyers_are_free_within_a_country_and_slow_between_countries`,
`a_held_basket_brings_what_was_shipped` (every traded good), `world::tests::rfc0732`,
`smoothed_prices_round_trip`, `restore_rejects_invalid_sourcing_state`; V1 does not nest above a
half-life of 2 to 4 months (#1213).

**Low-rank evaluation.** International terms never materialize K_od. Backwards, on the origin
weights:

```
v'_a = sum_{o in A} K_oa w_o          (origin access at gateway a)
u'_b = sum_a v'_a K_ab                 (access of destination gateway b to foreign origins)
Phi_d = w_d + sum_{o in B} K_od w_o + sum_b K_bd u'_b
```

Orders split as a Markov chain: d sends E_d K_bd u'_b / Phi_d to gateway b, b splits by
K_ab v'_a / u'_b over origin gateways (the tariff stays at the crossing), a by K_oa w_o / v'_a over
origins. Dispatch runs the same split forwards with destination weights E_d / Phi_d, scaled by
each origin's fill; iceberg losses apply per leg, the border loss on the crossing. Cost per good:
O(sum_A n_A^2 + P k + G^2 + C^2), with k gateways per country, G about 600 and C countries (the
scale factors).

**Dispatch (ADR 0097).** Each good's dispatch is one pass that ships both buyer classes side by side and adds every
leg's terms to its targets in a fixed order, so its bits do not depend on the thread count. What the tick reads
adds one class after the other in the order of the legs, as a pass per class would (#1942); `survived`, `paid` and
`received`, which only checks and reports read, add up the two classes' sums. `arrivals` and the access
sums of the destination gateways are shared out in the same blocks. The tick runs
the goods in parallel, and a good shares its pass out in blocks: domestic and access legs by
origin country, crossings and the last leg to buyers by destination country, each block with about
as many legs (`Blocks`, fixed when the kernel is built and not by the thread count, #1939). No
target is in two blocks, so the bits are those of one pass; only `lost` and `selected`, which the
invariants read, add up block by block. Losses and duties multiply by the reciprocals the kernel stores
(1 / tau, 1 / (tau (1 + nu) D ntb), 1 / (1 + t)), and the divisions by the price p_o, the onward access
z_a and the destination access y_b are by reciprocals hoisted per origin, per origin gateway and
per destination gateway (by division where y_b or z_a is subnormal and its reciprocal
overflows). x (1 / d) rounds differently from x / d, so these bits differ from the divisions of
the first build. A gather by target, bit-identical to this pass, was built and measured slower
inside the tick (ADR 0097, As built), and removed. So was a fused pass of the seven goods, goods
innermost and bit-identical: it does a quarter less arithmetic than seven passes, but as one task
the parallel source and dispatch stage with it took 28.5 ms against about 7.7 ms for the stage
with the per-good scatter (ADR 0097, As built).

**Payments.** Buyers pay at dispatch for what is filled: p_o (1 + t) per shipped unit, so a
fully filled destination pays E_d. Each buyer pays its share of its class's filled spending to
its destination market, rounded half to even per buyer and good; unfilled spending stays with
the buyer. The market passes it on: domestic legs to the origin market directly; on a crossing
the tariff t p_o per unit goes to the importer's rebate account (`specs/econ/SPEC.md`, income)
and the rest moves d to b to a to o along the same split, so each gateway account nets to zero
every tick (payments round to minor units per leg; gateway splits round cumulatively). With an export tax the buyer pays p_o (1 + x)(1 + t), the tariff is t p_o (1 + x), and the exporter's gateway a pays x p_o per unit to the exporter's rebate account under `EXPORT_TAX`, in its currency, before passing p_o on, so a still nets to zero; a subsidy is the same posting reversed, from the rebate account to the gateway (ADR 0908). A home
purchase moves no money across legs: the market is both the buyer's market and the origin. The
origin market receives p_o per unit sold.

**Market cash flow (merchant rule, ADR 0112).** A province market buys all the output of its
producers at its posted price at E2 (p Q, flow SALE), whether or not it sells it, and carries
what it does not sell as stock without revaluing it; a local good's unsold output perishes
(`clear_local` tallies it as spoilage), a pure cash loss of p times the unsold amount. With
`section.output_target` on the market pays for a local good after clearing instead, p times the
units sold over its enterprises by output (`pay_sales`; ADRs 1151 to 1153), and has no such loss. Buyers pay
it at E2 (local draws by enterprises), T2b and T3 (p_o per unit sold at an origin, and the buyer
price for local goods), so its signed cash flow in a tick is
revenue minus p Q: negative while it builds stock or sells below the price it paid, positive while
it draws stock down. At E4 it passes that cash flow, whatever its sign, to its country's profit pool
(econ SPEC, Income), so a market carries no balance between ticks and no limited liability or
write-off applies to it. At a steady state sales equal Q and the cash flow is 0, except at the
origins of competitively stored goods, whose output also replaces spoilage: sales are Q / (1 +
delta_g s_g) and the cash flow is -p delta_g S (Competitive storage below).

**Transit.** A shipment dispatched at tick t is delivered at t + s, s its arrival slot: home
purchases at once (s = 0), domestic shipments and lag-0 crossings at t + 1, crossings at
t + 1 + lag_ab, lag_ab = round(hours_ab / 730), capped at 3. Goods in flight sit in a transit
account per good and in the buyer's pipeline; on arrival pops consume them and enterprises add
them to their input stocks. The iceberg and border losses are destroyed at dispatch (tallied
as transport).

**Origin market, traded good (ADR 0016).** At tick t, supply Q = this tick's output of the
province's producers; buyers everywhere place orders D at the origin (intermediate users and
households, origin units). Sales = min(D, S + Q); a shortfall is rationed by S11 (Deviations, rationing row; default
Priority: intermediate users first, households share the rest, DESIGN 8.2). S' = S + Q - sales: excess
supply goes to merchant inventory. Then (8.2):

```
dlnp = pi^e + clip( kappa1_cell (D - Q)/Q  -  kappa2 (S' - S*)/S*,  -c_max_g, c_max_g ),   S* = s_g D
```

kappa1_cell is kappa1 (P03a) capped per market at the share m (P03d) of its stability limit (ADR
0263; Stability region, Per-market gain) and at the share m of its coupled block's limit gain
(ADR 0267; Stability region, Block gain): kappa1 itself in every market of inputs without a
calibration.

With `section.output_target` or `section.markdowns` on, Q in this step is the output that the makers would make if they could sell it,
`Scratch::spare` (econ SPEC, Output target; ADRs 1094 and 1206); the stock and the sales are those of the output made.

**Markdowns (RFC 0592, ADRs 1030, 1031 and 1211; `section.markdowns`, on by default).** With `Markets::markdowns` on, a market
of a good without competitive storage that has orders and holds more than M = P224 (2) times its target stock takes the lower of the step above and

```
dlnp = pi^e - P223 min(1, S' / (M S*) - 1),   P223 = 0.0275 a month
```

so sellers with twice M times their target cut by the whole of P223. In the money-anchored rule minus the nominal term stands for pi^e. The rule reads the stock and not the flow:
a market whose own production has stopped still marks down while months of sales are left, where the gap (D - Q)/Q alone would raise the price. Up to M times the target the
step is the same bits as with the rule off.
With `section.stocked_prices` on and `D > Q` the same formula holds with P223 = 0 (RFC 0719, ADR 1305): while the stock sells its price neither falls further nor rises for orders that the stock fills. A further cut draws in buyers who follow prices slowly, and who are still coming when the stock is gone.
Makers stop at that stock: E1 caps the output at a market of a good that keeps a stock at what is ordered and missing up to `M S*` (RFC 0670, ADR 1205; econ SPEC, Output target).

**Full cost (RFCs 0626, 0641 and 0682, ADRs 1106, 1107, 1130, 1195 and 1226; `section.full_cost`, on by default but with the money anchor, ADR 1196).** After the step the price of a market with D > H, H = Q + max(0, S - s_g D) its output and its stock S
above target, moves toward its cost by the share of its orders that it cannot fill (ADR 1193):

```
p' = p exp(dlnp) + (1 - H / D) max( 0, C - p exp(dlnp) ),   C = sum_k coef_k P_k + a_VA w / MPL(L),
L = min( L(D q_e / Q), L0 )
```

C is the cost of the last unit that the enterprise at the origin makes of its orders, at this tick's buyer prices and wage: its inputs, and the value-added price at which its hiring rule makes them (`full_cost::unit_costs`). L(q) is the labour that makes q and MPL what one more worker adds, both of production's CES, and an enterprise takes the part of the orders D that it has of the market's output Q (q_e / Q). L0 is the enterprise's opening labour times its province's workforce over the opening one (ADR 1195). At L0 with the opening workforce the last term is a_VA w L0 / (s_L A VA0), the full cost with the normal return on capital, and C stays there for more orders. An enterprise that makes nothing asks the full cost. At the calibrated steady state C = p to 5e-16. A market without an enterprise, or whose enterprise cannot get an input, keeps the step. With `section.output_target` on, Q is what the enterprises could sell, as above.

The clip does not bound the way to C (ADR 1226): where makers need each other's goods and all their prices rise by the clip, their relative prices stay where those makers closed, and the shortage does not end.

The clip bounds the gap terms only (ADR 0106): expected inflation passes through unclipped, so a
sustained inflation or collapse is bounded by the expectation rule, not by the numerical guard.
c_max_g is c_max (P03c, 0.3) for every good (ADR 0543): commodity prices move more than 0.1 in
a month in the data (oil fell about 30% in one month in late 2008), and a lower clip on goods made
from storable inputs than on those inputs lets the input cost outrun the price, so value added
stays negative and output does not restart after a border shock (RFC 0371). Until ADR 0543 the
storable commodities, goods 0, 1, 2, 5, clipped at 0.3 (P151, retired) and every other good at
0.1.

The nearest published price process without an auctioneer has each seller post the price at which the
money offered to it buys its whole output, `dlnp = ln(D / Q)` (Mandel and Veetil 2026,
arXiv:2603.05367, firms on a production network). That is this rule with kappa1 = 1 on the log gap and no
stocks. Merchants here hold stocks, so a gap moves the stock first and the price by part of it. Their
result that shocks from many months overlap and so average out carries over to any price that takes
months to adjust.

pi^e is the merchants' expected inflation (ADR 0019), with unit pass-through: a homogeneity
restriction, not a parameter. Expectations are adaptive only (S04). With the currency layer off there is one area,
the world in the numeraire; on, each currency area keeps its own pi^e on its own index and a peg takes its
anchor's (ADRs 0484, 0485). After T4 each tick

```
pi^e <- pi^e + g ( ln(I_t / I_{t-1}) - pi^e )      (P45)
```

with I_t the world price index over buyer prices (q_d of traded goods, the posted price of local
goods) at this tick's E3, weighted by base household consumption (`price_index_weights`, the
weights of V1 and of the GE reference's normalization; cells with an infinite buyer price are
left out). The inflation observed is that of the last repricing, as the adaptive heuristic of
12.2 forecasts from the last observed price. At a steady state I is constant and pi^e = 0, so the
GE reference is unchanged. Every tick the clip binds on the gap terms at a cell is counted
(`clip_ticks`, run export).

**Clearing prices (S01; RFC 0465, ADRs 1109 to 1112; `econ.price_formation` = 1, off by default).** In place of the price rule. Before E1 of each tick (`clearing::clear_prices`) the unknowns are ln p and ln Y of every market with an enterprise. A trial copies the world, sets them, pays the wage bill of Y to the province's pops by effective employment (by effective labour force where nobody works), runs E3 with each enterprise ordering `coef_k Y` and its pipelines' goods, and runs T2. The gaps of a market are `r_p = ln(MC(Y) / p)`, with `MC(Y) = sum_k coef_k q_k + a_VA w / VA'(L(a_VA Y))` at the buyer prices q and the wage w of the last tick, and `r_Y = ln(D / Y)`, D the orders. Each market steps by `dln p = (r_p + m r_Y) / (1 + m f)` and `dln Y = r_Y - f dln p`, m the elasticity of its marginal cost and f = 1 + theta_g for a traded good and 0.5 for a local one, and Anderson's method mixes the last ten trials. ln p stays within the clip `c_max` of its last value plus pi^e. The search ends at a widest gap of 1e-3 among the markets not at that bound, or after 60 trials at the one with the smallest sum of squared gaps, since one market that cannot clear keeps the widest gap as it is (#1869); `Scratch::clearing` says how. T4 then only updates pi^e. Refused with `trade.anchor`, `econ.fixed_prices`, `section.re_storage` and `section.output_target`.

**Money-anchored rule per currency (ADR 0404).** With the ADR 0228 closure on, each currency anchors on its own money stock and its own index in local currency; the world index is reported in the numeraire at e_c.

**Posted export prices (ADRs 1103 to 1105, `section.export_prices`, off by default).** It needs `section.currencies` and is refused while any P53 rate is below 1 (S12). Off, a buyer abroad pays p_o e_A, the origin's price at
its currency's rate. On, country A posts X_Ag for good g in its invoicing currency x and T1 first moves it,

```
X_Ag <- X_Ag + h ( pbar_Ag / e_x - X_Ag )      (h = P266)
mu_Ag = X_Ag e_x / pbar_Ag
```

with pbar_Ag the mean of its provinces' p_o e_A by their base value added in g. Every sourcing of the month then prices what
crosses the border at mu_Ag p_o e_A: a crossing's weight takes the factor mu_Ag^-theta, its orders buy 1 / mu_Ag times the
units, its value crosses and pays tariffs at the posted price, and the origin's market receives it. Home and domestic routes
read p_o. At mu = 1 every amount is bit for bit that of the section off
(`an_export_markup_is_an_export_tax_that_the_exporter_keeps`).

**Money-anchored rule (ADR 0338; built as `TradeParams::anchor`, off by default).** P5 Branch E1 replaces the aggregate
term of ADR 0090 with a money anchor and a good-level term. With l_o = 2 (D_o + b_o - Q_o) / (D_o + b_o + Q_o), 0 where both are 0 (ADR 0340: bounded in [-2, 2] at zero output, first order equal to (D - Q) / Q at the steady state, no Q floor),
lbar_g the mean of l_o over the active origins of good g weighted by e_o p_o (Q_o + D_o) / 2, e_o
the rate of o's currency (1 without the currency layer; #1363), lbar the same over all markets (each good's sums taken serially in cell order, then the per-good totals summed in good order; ADR 0856), I the world price index
above and M the money issued by the mint:

```
dlnp_o = clip( a_o (l_o - lbar_g) + kappa_b (lbar_g - lbar)
               - kappa_m (ln(I / I0) - ln(M / M0)) - kappa2 stock term,  -c_max_g, c_max_g )
```

a_o is kappa_r / E_g (P03a; E_g = theta_g + 1 traded, 1 local), kappa_b the good-level gain (P178), kappa_m the anchor gain (P177, redefined from kappa_n), I0 and M0 the values at
t0 or at the last change of unit (a currency-union entry, ADR 0675); a `money_scale` edit changes M and not M0, taking the base first at the money before the scale if the rule has not yet taken it, so the rule then targets I0 M / M0 at the money after the scale, lambda I0 for a first scale (ADR 0909). The stock term reads kappa2_cell at the cell's own a_o (ADR 0573; Per-market inventory gain). Both gains are capped at the share m = P03d of their stability limits, as kappa1_cell is (RFC 0426): a_o at min(a_o, 2 m / J_cell, m L^a_cell), L^a_cell the block limit of a_o from this rule's own block map (ADRs 0562, 0591, 0593; Block gain; `MarketElasticity::gain_cap`), and kappa_b per good at min(P178, 2 m / J_g, m min K^b_cell over the good's cells), J_g the mean J of the good's markets weighted by p (Q + D) / 2 at the calibrated steady state and K^b_cell the joint block limit below (ADRs 0563, 0841; `world::good_gain_caps`); inputs without a calibration leave both uncapped. A market with D + b + Q = 0 keeps its price and expectation (ADR 0564): no term carries information about it. On the CI pack under E3 the caps take the stability radius from 4.19 to 1 within the measurement's resolution (0.998 over 120 ticks; on the regenerated pack 1.0004 x/ 1.0008 over 600 ticks, the off rule's 0.9996 x/ 1.0009, ADR 0572) and hold border x1 exactly to tick 200 (`docs/research/e3-anchor-gain-limits-2026-12-04.md`, `docs/research/stability-radius-window-2026-12-05.md`). pi^e is not added: the level target carries the nominal mode. The x10 criterion stays a P5a
gate item (ADR 0339), carried by task E3, the zero-output production trap (ADR 0341): with the Q-floor gap one origin at Q near 0 put l_o at 1e4 to 1e11, set lbar_g and lbar through its weight p D / 2, and stepped every other price at -c_max to the price bound; with the bounded gap the index holds at x10 on the fixture but output dies province by province (`x10_border_shock_keeps_the_index_off_the_bound`; `docs/research/p5-e2-zero-output-step-spike-2026-11-10.md`). The
switch off reproduces the rule above bit for bit (the status-quo goldens, which run with the anchor off). Fixture at P178 0.3, P177 0.2, kappa_r 0.25 traded and 0.05 local, no pi^e (`p5_price_anchor.rs`): a 5% money shock returns the index to within 1% of the new level at tick 9 (frictionless and default); the data state ends with V1 price 1.9e-9 frictionless and 2.5e-7 default, peak index 1.034 (tick 56 and 71), last-50-tick max |dlnp| 5e-11 and 2e-9; the as-built rule reaches 1.9e-6 and 5.2e-6. Pack data-state run pending (Mac). The reductions run serially in cell order. Spike
numbers: `docs/research/p5-price-anchor-spike-2026-11-10.md`.

**E3 package (ADRs 0343 to 0345, RFC 0342; built as `PriceAnchor::e3`, anchor mode only, off by default).** With it on, I in the nominal term is the chained index over cells that trade: `ln I_t = ln I_{t-1} + sum_c s_c ln(q_c,t / q_c,t-1)` over the cells bought at both repricings (traded cells with a finite buyer price, local cells with sales > 0), `s_c` the base consumption weight times last repricing's buyer price, normalised over those cells; the first repricing starts the chain at the fixed-weight index. A price nobody pays cannot move the price level. The chain (prices, cells bought, level) is state. The reported index and V1 stay fixed-weight; I0 is the chain's level when it is first taken, which is the fixed-weight index, and a union entry takes it again from the chain (ADR 0675). Reason: at x10 the island's idle local cells (Q = 0, D > 0) climbed to 316x base and lifted the fixed-weight I from 1.04 to 1.37 with money unchanged, deflating every other price to 3% (`docs/research/p5-e3-mainland-deflation-2026-11-10.md`). Pay on sales of econ SPEC E2 is the other part; the credit line on traded input orders that was the third is withdrawn (ADR 0571, RFC 0430).

**Competitive storage (ADR 0091)** replaces the stock rule for the storable commodities, goods 0,
1, 2 and 5 (`goods::STORABLE`), where it is on (`TradeParams::stores`: psi or delta positive;
a positive delta with psi 0, a stock that spoils with nothing targeting it, the slowly growing
root of the Storage loop below, is refused by `TradeParams::check_storage` in `EconWorld::new`
and in the calibration, as is a stored good without a positive cover s, zeta or k + delta, by
which the order of ADR 0280 divides). It
is off by default (owner ruling 2026-10-31; since g_s 0.006 the approved values pass the checks of
the Storage loop below, and turning storage on is the owner's call), so P144 and P56's delta
default to 0 and those goods run the stock rule, bit for bit as before ADR 0091, kappa2 included; `TradeParams::with_storage` sets the approved values. Each such origin market keeps an expected log-price change
pi^e_og, 0 at the start of a run and at a steady state, updated after its own T4 step:

```
pi^e_og <- pi^e_og + g_s ( dlnp_og - pi^e_og )        (P146; dlnp_og the step of the cell, pi^e included)
```

Under the money-anchored rule dlnp_og is that rule's whole clipped step, the good-level and
nominal terms included (RFC 0495; `Markets::reprice_anchored`,
`anchored_storage_expectation_follows_the_whole_step`), as the stock-flow rule's is its whole
step. A storer's return is its own price change against the carrying cost k, which holds a
nominal rate (Frankel and Hardouvelis 1983; Deaton and Laroque 1996), and the relative term
alone is zero at every origin when a shock is common to the good. On the fixture with good 0's
psi raised, default mode, the anchored limits bind from psi 80 and the calibration stops from
90 (unlimited to 70; 10.42 approved), measured with a_o scaled alone, before ADR 0840; under the joint
scale the fixture calibrates at psi 120 (`psi_120_calibrates_under_the_joint_scale`). An expectation on the relative term alone moves these to
90 and 100, and no rule tried holds 120, where the block is outside at kappa_m 0 (1.0096) and
with kappa_b 0 as well (1.0113), and at 1.0018 with g_s 0
(`docs/research/storage-expectation-under-the-anchored-rule-2026-12-14.md`). At psi 10.42 and 40 every rule reads
0.9940, the expectation's root 1 - g_s.

At T3, before clearing, the stock S carried into the tick loses delta_g S (P56, destroyed in the
ledger and tallied as spoilage), and the merchants place a storage order against this tick's
buyer orders D = D_int + D_hh, a partial adjustment toward a target stock (ADR 0280, amending
ADR 0091; Lovell 1961):

```
S*_og    = s_g D max( 0, 1 + pi^e_og / (zeta_g (k_g + delta_g)) )          (P02, P56 k_g and delta_g, P145)
b_og     = max( delta_g S + lambda_g (S*_og - S),  -(1 - delta_g) S )
lambda_g = psi_g zeta_g (k_g + delta_g) / s_g                                (P144)
```

S\* is the stock at which ADR 0091's expected net return of holding, pi^e + (k + delta)(z^-zeta -
1) with z = S / (s_g D) the cover and (k + delta) z^-zeta the convenience yield, is zero to first
order in pi^e (Working 1949); at pi^e = 0 it is P02 cover s_g D. lambda_g is the monthly
stock-persistence rate 1 - rho of Gorton, Hayashi and Rouwenhorst (2013) from which P144 psi is
derived (DESIGN 17), 0.075 (ADR 0732), 0.15, 0.05 and 0.067 for goods 0, 1, 2 and 5 at the approved values, one value per good in every block (ADR 0733):
no new parameter (`TradeParams::storage_target`, `storage_adjustment`). The order is linear in S
and D, so its response to buyers' orders is lambda s_g (1 + pi^e / c) everywhere, where ADR
0091's first rule, delta S + psi D x, had psi (x + c z^-zeta), unbounded as cover falls (ADR 0280
Context). The floor is the stock left after spoilage: merchants never offer more than they hold,
so S' >= 0; at lambda < 1 it does not bind. With no buyers (D = 0) S\* = 0 and merchants release
lambda S a month. The storage order is an order at the origin: the price step reads D + b in
place of D,

```
dlnp = pi^e + clip( kappa1_cell (D + b - Q)/Q, -c_max_g, c_max_g )
```

and the kappa2 term of the stock rule is off for these goods. Physically the market's stock
stays what it does not sell (S' = (1 - delta) S + Q - sales, buyers served first by S11): the
order is filled through the price, so at a steady price D + b = Q and S' - S = lambda (S\* - S)
exactly.
A release (b < 0) is supply the price rule sees; a purchase is demand. At a steady state pi^e = 0
and S = S\* = s_g D, so b = delta S, and output covers sales and spoilage: Q = (1 + delta_g s_g) D,
the market's cash flow p (sales - Q) = -p delta S each tick, passed to the country's profit pool
(Market cash flow above). The calibration and the GE reference hold this point (econ SPEC,
Calibration and GE reference): origins sell Q / (1 + delta_g s_g) and stocks are s_g D. With
psi = delta = 0 (the default) storage is off and the stock rule applies.

**Province market, local good** (utilities, construction, services): Q = local output. Its
intermediate users draw from it within the tick, at E2, in the same-tick chain (ADR 0020; econ
SPEC, Production); those draws are part of D and of sales. At T3 the rest of Q is shared between
enterprise orders (stock refills) and households by S11; unsold output perishes (destroyed,
tallied as spoilage); s_g = 0, so only the first term applies.

Q or S* of zero (a province with no supply of g) uses the denominator max(Q, Q_floor) with
Q_floor = 1e-9 of the world mean of Q for that good.

### Stability region

The rule is a proportional-integral controller on the inventory gap (8.2): excess demand is the
flow, the stock deviation its integral. Linearize one origin market around a steady state (p\*,
Q\* = D\*, S\* = s_g D\*) with pi^e = 0 (the clip acts on the gap terms only, ADR 0106, so a
constant pi^e shifts every price by the same log step and leaves the region unchanged): x = ln p - ln p\*, q the output deviation (Q - Q\*)/Q\*,
sigma = S / (s_g D\*) - 1. As built, E1 hires toward the labour target at this tick's price (P41
eta), T3 clears this tick's orders and T4 reads the stock after clearing against this tick's
target s_g D_t:

```
q_t         = (1 - eta) q_{t-1} + eta eps x_t
e_t         = (D_t - Q_t) / Q_t = -E x_t - q_t
sigma_{t+1} = sigma_t - e_t / s_g
x_{t+1}     = x_t + kappa1 e_t - kappa2 (sigma_{t+1} + E x_t)
```

The last term is the moving target: a price rise cuts D by E x and with it S\*, so the stock
looks in excess and kappa2 adds kappa2 E to the proportional gain. The state (x_t, q_{t-1},
sigma_t) moves by

```
      [ 1 - k A - kappa2 E   -k B      -kappa2 ]
M  =  [ eta eps               B         0      ]      A = E + eta eps,  B = 1 - eta,
      [ A / s_g               B / s_g   1      ]      k = kappa1 + kappa2 / s_g
```

with characteristic polynomial P(lambda) = lambda^3 + a2 lambda^2 + a1 lambda + a0:

```
a2 = E (kappa1 + kappa2) + E kappa2 / s_g + eta eps (kappa1 + kappa2 / s_g) + eta - 3
a1 = (eta - 2) E (kappa1 + kappa2) + (eta - 1) E kappa2 / s_g - eta eps kappa1 - 2 eta + 3
a0 = (1 - eta) (E (kappa1 + kappa2) - 1)
```

The region is the set of (kappa1, kappa2) where the spectral radius of M is below 1, which by the
Jury conditions for a cubic holds if and only if

```
(J1)  P(1)  = eta kappa2 (E + eps) / s_g > 0
(J2)  P(-1) < 0,  i.e.  kappa1 (E + eta eps / (2 - eta))
                      + kappa2 (E (1 + 1 / (2 s_g)) + eta eps / (2 s_g (2 - eta))) < 2
(J3)  |a0| < 1
(J4)  1 - a0^2 > |a1 - a0 a2|
```

Elasticities. E is the elasticity of the units ordered at the origin to its own price. Under
origin clearing with destination sourcing the margin of one origin among many is the sourcing
elasticity: orders in value fall with p^-theta_g and units are value over p, so E = theta_g + 1.
An origin that is its destinations' only source faces their total demand instead, bounded by the
CES elasticity sigma (P06, 0.6) for households (Leontief input orders are inelastic). The region
below is the intersection over E from sigma to theta_g + 1: the kappa1 limit comes from the
small origin (J2), the kappa2 limit in the default mode mostly from total demand (J4). eps is the supply
elasticity of the labour target at given wage and input prices, s_L sigma_FL / ((1 - s_L) a_VA)
(normalized CES, Equations of the econ SPEC), 0.90 to 2.61 on the fixture; eta is P41 (0.3, or 1
frictionless); s_g is P02.

Region at the P01 values, kappa1 limit as kappa2 goes to 0 (J2) and first kappa2 that fails at
kappa1 = 0.05 (the default) and 0.02 (the earlier start value), default mode (eta 0.3) / frictionless (eta 1), over E in [0.6, theta_g + 1] and the
fixture's eps:

| Good | theta_g | s_g | kappa1 limit | kappa2 limit at kappa1 0.05 (default) | at kappa1 0.02 |
|---|---|---|---|---|---|
| 0 Agriculture | 7.68 | 3 | 0.222 / 0.191 | 0.152 / 0.141 | 0.179 / 0.172 |
| 1 Crude oil, gas and refined fuels | 16.91 | 1 | 0.110 / 0.102 | 0.040 / 0.037 | 0.016 / 0.058 |
| 2 Coal and other mining | 9.27 | 2 | 0.189 / 0.165 | 0.114 / 0.105 | 0.040 / 0.132 |
| 3 Food | 2.91 | 2 | 0.473 / 0.349 | 0.360 / 0.321 | 0.040 / 0.353 |
| 4 Light manufacturing | 7.68 | 2 | 0.222 / 0.191 | 0.142 / 0.130 | 0.040 / 0.158 |
| 5 Chemicals and metals | 2.91 | 2 | 0.458 / 0.307 | 0.109 / 0.302 | 0.031 / 0.337 |
| 6 Machinery, electronics, vehicles | 4.14 | 2 | 0.366 / 0.287 | 0.265 / 0.240 | 0.040 / 0.270 |

Limits are the first failing value on a 0.0005 grid (`ceteris calibrate stability` prints the rows from the fixture export).

**Good-level gain kappa_b (P178, ADR 0338; derived; measured on the fixture at 0.3, Money-anchored rule above).** With the within-good term summing to zero (weights of lbar_g), the good-level term `kappa_b (lbar_g - lbar)` is a proportional controller on the good's relative price x_g: the gap falls with x_g at the across-goods elasticity E_b, so it is the (x, q) block above with kappa1 = kappa_b, kappa2 = 0, E = E_b and the same eta and eps. E_b is the household CES elasticity sigma (P06, 0.6) at most; inputs are Leontief, so E_b in [0.1, 0.6] by the household share. Spectral radius over E_b in {0.1, 0.3, 0.6}, eps in {0.90, 1.5, 2.61} and eta in {0.3, 1} (kappa_b grid 0.01):

| kappa_b | 0.02 | 0.05 | 0.1 | 0.2 | 0.3 | 0.5 |
|---|---|---|---|---|---|---|
| worst case | 0.980 | 0.950 | 0.900 | 0.828 | 0.824 | 0.816 |

The limit (J2) is 0.63 (frictionless, E_b 0.6, eps 2.61); the default mode has none below 1.89. The worst case bottoms out at kappa_b 0.3, about half the limit, so **P178 = 0.3**, replacing the spike's 0.02 to 0.05 (which left the mode at 0.95 to 0.98 per tick, the slow drift of 2.5e-4 to 7.5e-4 per tick at 1,200 ticks). The single-good linearization ignores coupling with kappa_m and the origin terms; RFC 0338, Before the build, requires the fixture and pack measurement at 0.3 before E1 merges, and a different value after seeing results needs that RFC amended. The pack measurement (RFC 0426) found the loop's E is not E_b but the J of the good's markets, 1.5 to 11.5 on the CI pack, which puts its J2 edge at 2 / J_g (0.173 to 0.352 in eight goods; measured edge between 0.21 and 0.255): P178 stays 0.3 as the ceiling and each good is capped at 2 P03d / J_g (ADR 0563).

The default (kappa1 0.05, kappa2 0) lies on the edge kappa2 = 0 of the region and counts as
inside (owner ruling, MIGRATION Task 6): J1 holds with equality, so the stock has a unit root (it
keeps what a transient leaves, as decided: inventories are untargeted in P2) while J2 to J4 hold,
kappa1 at 0.11 to 0.49 of its limit (the top at theta 16.91; 0.10 to 0.30 at the P01 values
before ADR 0101), and prices and output return to the steady state (spectral
radius of the (x, q) block 0.29 to 0.93; 0.72 to 0.97 at kappa1 0.02, at the earlier values). The
derivation agreed with the fixture at the P01 values before ADR 0101 (10.57, 5.19 and 2.62),
where the rest of this paragraph was measured: kappa1 0.2 lies beyond the theta-10.57 limits and oscillates;
kappa2 0.05 at kappa1 0.02 lies outside in the default mode for goods 1 to 6 and inside
frictionless, and the fixture overflows in the first and decays in the second (Deviations).
`price_rule_stability.rs` checks the conditions against a toy market run through
`Markets::clear` and `Markets::reprice` (11 pairs inside and 10 outside by at least 10% in each
coordinate). This region, for the rule as built and with E from theta_g + 1 down to sigma,
replaces the simplified 3 x 3 of the migration plan (owner ruling, MIGRATION Task 6): reading the
stock before clearing against a fixed target misclassifies that toy market both ways (at E =
13.55, theta 12.55 as before the OECD key, it calls (0.02, 0.06) unstable and (0.1, 0.06) stable).

On the 2000 pack (PLAN Task 20; `ceteris calibrate stability EXPORT` on a pack export), at the
P01 values before ADR 0101 and with refined petroleum in good 5 (the pack is rebuilt and
recalibrated with the four classes in a later task, and this table with it).
The supply elasticities eps of the pack's traded enterprises run from 0.09 to 30.4 (medians 1.5 to
3.0 by good; fixture 0.90 to 2.61), since value-added shares go down to 0.04:

| Good | theta_g | s_g | kappa1 limit | kappa2 limit at kappa1 0.05 (default) | at kappa1 0.02 |
|---|---|---|---|---|---|
| 0 Agriculture | 10.57 | 3 | 0.150 / 0.094 | 0.097 / 0.062 | 0.033 / 0.104 |
| 1 Crude oil and gas | 10.57 | 1 | 0.124 / 0.053 | 0.026 / 0.004 | 0.009 / 0.041 |
| 2 Coal and other mining | 10.57 | 2 | 0.152 / 0.097 | 0.062 / 0.058 | 0.021 / 0.095 |
| 3 Food | 2.62 | 2 | 0.276 / 0.083 | 0.056 / 0.082 | 0.020 / 0.157 |
| 4 Light manufacturing | 10.57 | 2 | 0.118 / 0.048 | 0.055 / 0.000 | 0.019 / 0.053 |
| 5 Chemicals, refined fuels, metals | 10.57 | 2 | 0.125 / 0.054 | 0.055 / 0.008 | 0.019 / 0.061 |
| 6 Machinery, electronics, vehicles | 5.19 | 2 | 0.203 / 0.074 | 0.056 / 0.050 | 0.020 / 0.113 |

Storage loop (ADR 0091). A competitively stored good adds the market's expectation pi^e_og as a
fourth state and replaces kappa2 by the storage order. Linearize around Q\* = D\* / rho, rho =
1 / (1 + delta s), S\* = s D\*, pi^e_og = 0, with c = zeta (k + delta), the slope of the
convenience yield at z = 1, and lambda s = psi c: b - delta S\* = D\* ( delta s sigma + psi pi -
psi c (sigma + E x) ), since S\* - S = s D\* (pi / c - E x - sigma) to first order. ADR 0091's
first rule, delta S + psi D x with z - 1 = sigma + E x, has the same first-order terms, so ADR 0280
leaves this map, J's storage factor, the psi limit and the block map as they were
(`partial_adjustment_keeps_the_storage_loop`, calibrate `tests/storage_loop.rs`: the toy market's
tangent map against `storage_matrix`). Following the tick as above, with pi the market's
expectation before the step and kappa = kappa1_cell:

```
q_t         = (1 - eta) q_{t-1} + eta eps x_t
e_t         = rho ( -E (1 + psi c) x_t + (delta s - psi c) sigma_t + psi pi_t ) - q_t
sigma_{t+1} = (1 - delta) sigma_t + (E x_t + q_t / rho) / s
x_{t+1}     = x_t + kappa e_t
pi_{t+1}    = (1 - g_s) pi_t + g_s kappa e_t
```

so the state (x_t, q_{t-1}, sigma_t, pi_t) moves by

```
      [ 1 - kappa A          -kappa B          kappa C           kappa rho psi             ]
M  =  [ eta eps              B                 0                 0                         ]
      [ (E + eta eps/rho)/s  B / (rho s)       1 - delta         0                         ]
      [ -g_s kappa A         -g_s kappa B      g_s kappa C       1 - g_s + g_s kappa rho psi ]
```

with A = rho E (1 + psi c) + eta eps, B = 1 - eta, C = rho (delta s - psi c). With psi = delta = 0
the pi row decouples (its root 1 - g_s) and the rest is the 3 x 3 above at kappa2 = 0. The stock
is now targeted: the storage order works as an inventory term of gain kappa rho (psi c - delta s),
so the unit root of the kappa2 = 0 edge leaves (for goods 0, 1, 2, 5 at the P144 to P146 values,
kappa rho psi c is 0.011, 0.0075, 0.005 and 0.0067 at kappa 0.05). The momentum loop through pi
has gain 1 - g_s + g_s kappa rho psi, near 1 where kappa psi is near 1 (agriculture at the
default kappa1: kappa psi = 0.52). Stability is the Schur-Cohn test on the characteristic
polynomial of M (`ceteris_calibrate::stability::storage_stable`; for a quartic, the Jury
conditions of the 3 x 3 in general form), and `stability_with_storage_matches_simulation`
(calibrate `tests/storage_loop.rs`, on `storage_matrix` itself) checks it against the toy market of agriculture run through
`Markets::store`, `clear` and `reprice`. The -1 root of the (x, q) block is J2 with E replaced by
rho E (1 + psi c): the storage order raises the static elasticity of the orders by psi c and
divides it by the spoilage share, so the Per-market gain below uses that J for these goods.

kappa1 limit of the storage loop at the approved values, g_s 0.006 (first failing value on the
0.0005 grid, over E in [0.6, theta_g + 1] and the fixture's eps; default mode / frictionless),
and psi limit (first failing psi on the 0.05 grid, both modes, over E in [0.3, theta_g + 1] and
the fixture's eps, each market at its Per-market gain with J carrying the storage response at
that psi; `ceteris_calibrate::stability::psi_limit`); `ceteris calibrate stability --storage`,
kept by `storage_table_of_the_fixture`:

| Good | theta_g | s_g | kappa1 limit with storage | psi limit, fixture eps |
|---|---|---|---|---|
| 0 Agriculture | 7.68 | 3 | 0.191 / 0.168 | 49.75 |
| 1 Crude oil, gas and refined fuels | 16.91 | 1 | 0.103 / 0.096 | 2.50 |
| 2 Coal and other mining | 9.27 | 2 | 0.177 / 0.157 | 25.60 |
| 5 Chemicals and metals | 2.91 | 2 | 0.424 / 0.295 | 28.70 |

The default kappa1 0.05 is at most 0.52 of every limit. det(I - M) = c eta g_s kappa psi (E + eps)
/ s is positive for positive parameters, so no real root crosses +1: the storage loop leaves the
region through a slow complex pair, the stock-price cycle that the momentum drives (loop gain
kappa rho psi, 0.52 for agriculture at kappa1 0.05). g_s scales that loop and leaves the stock's
pull psi c alone. At the earlier g_s 0.08 agriculture's limit was 0.054 / 0.170, and over the
pack's eps range (0.09 to 30.4) agriculture at E near 0.6 and low eps was outside (radius 1.003).
At g_s 0.006, over the pack's eps range, the limits are 0.121 / 0.0505 for agriculture (at the earlier psi 20), 0.083 /
0.0425 and 0.082 / 0.041 for goods 1 and 2 and 0.212 / 0.0595 for good 5; every frictionless
limit there comes from eps 30.4 at J above 36, the -1 side that the Per-market gain caps. With the
cap applied, over E down to 0.3 (the island's effective E, below) and the pack's eps, psi's limit
is 43.5, 2.1, 22.35 and 26.5 for goods 0, 1, 2, 5 (14.75 for agriculture at g_s 0.08), so the
approved psi sit at 24% (ADR 0732; 46% at the earlier 20), 48%, 16% and 22% of it, each within the share m = P03d
(`psi_limits_of_the_approved_storage_values`). Agriculture's limit binds in the default mode at
E 0.3 and eps 30.4, where J is 5.9 and the market runs at kappa1 0.05 uncapped: a complex pair
at about 40 degrees crosses the unit circle (`psi_limit_is_the_first_failing_grid_value`).
That corner pairs the island's E with the pack's largest eps, which no single market of the
fixture has; at E 0.2 the limit is 42.5. Without the cap it is 23.9, from the frictionless -1
side at large J.

In the fixture world, from the GE reference perturbed by 1% (`small_perturbation_decays`), the
approved values with g_s 0.006 decay by 0.991 a tick frictionless and 0.992 in the default mode.
At g_s 0.08 the default mode grew by 1.0069 a tick (agriculture of the island province,
calibrated E 1.76 and eps 0.99, whose own income feeds back on its demand and leaves an effective
E of about 0.3, below the region's sigma floor); with psi = 0 the stock's spoilage term alone
grows by 1.0004 (nothing targets the stock). V1 from the data state fails at 1,200 ticks at
every value set tried (a 1.5% to 1.65% price gap, coal), from slow convergence, not instability:
prices are within 0.06% at 3,600 ticks but flows 1.5% off, 2.1% at 4,800, and 1.4e-4 at 6,000, so
V1's horizon is 6,000 ticks where storage is on (econ SPEC, P2 gate; owner, 2026-10-31). And the stockout claim of ADR 0091 did not hold as first written: on the toy
agriculture market a 30% cut held 12 months raises the price by 0.64 in logs (0.20 for the
surplus) but the stock stops at 0.23 of target, since the Working-Kaldor convenience yield z^-zeta
grows without bound as cover falls (ADR 0091's first rule; under ADR 0280's partial adjustment the
values are in Tests). Against Deaton and Laroque's benchmark, no stock and the
flow clearing each month (0.59 for that cut at E 0.6), the rule smooths: 0.10 for a 3-month cut,
0.23 for 6 months. The stock rule with storage off is not that benchmark, since at kappa2 = 0 its
price does not read the stock (B7 follow-up). ADR 0091's Tests were amended to these two claims
(owner, 2026-10-31).

Rational-expectations storage switch (ADR 0111; RFC 0419, ADRs 0535 to 0542; off by default,
P9 decides the default by ADR 0111's moments). The release rule's target follows the adaptive
expectation pi; the switch replaces it by the competitive storage policy of Deaton and Laroque
(1992). For a stored good g with storage loss delta and cost k (P56) and supply shock sigma_g
(P189, written by the pack build into `econ_supply_shocks.arrow`, ADR 0546), the policy `I(x)` of a market with inverse demand `q^(-1/E)`, normal supply 1, availability
`x = (1 - delta) I + z`, `z` i.i.d. lognormal of mean 1 and log sd sigma_g a tick, carries
`I >= 0` with `(1 + k) p = (1 - delta) E[p']` where `I > 0` (ADR 0535). `ceteris_trade::re_storage`
solves it by the endogenous grid method on 200 points `I_max (j / 199)^2` with 32 Gauss-Hermite
nodes, tolerance 1e-12, `I_max` doubled until the grid spans a shock 6 sd above its log mean
(ADR 0540), and holds one `Table` per good: solves on a log grid of E with neighbours 10% apart
covering the run's stored cells, built in parallel at world build, interpolated linearly in ln E
(ADR 0539; ADR 0111's pack table is not used, since E is per cell). With `(x_n, I_n)` the
deterministic steady state, the fixed point of `x = 1 + (1 - delta) I(x)`, at E_cell, the
market's target is (ADR 0537)

```
w     = (s D - Q_bar I_n) / (1 - delta I_n)       working stock, s = P02, D the market's demand
N     = Q_bar - delta w                            normal net supply
x_hat = ((1 - delta) S + Q - w) / N                availability
T     = w + N I(x_hat)                             in place of S* in b = delta S + lambda (T - S)
```

so `T = s D` at `S = s D`, `Q = Q_bar` and the calibrated state is unchanged; a market with
`s rho < I_n` (w < 0) is refused, and pi is neither read nor updated. `Q_bar` is the market's
normal supply, `Q_bar' = (1 - g_n) Q_bar + g_n Q` after the order (g_n = 2/13, P190; ADR 0538),
started at the steady supply (at a data-state start, which has none, at the market's first
supply) and encoded only when the switch is on; sigma_g missing for a stored good refuses the
switch (ADR 0536), and so do inputs without the calibration's market elasticities (E_cell). Linearised on `(x_t, q_{t-1}, sigma_t, n_t)`, `n` the
deviation of `Q_bar`, the Storage loop's map becomes (ADR 0541)

```
       [ 1 - kappa A'          -kappa a B        kappa rho C'     -kappa lambda I' m ]
M_RE = [ eta eps                B                0                0                  ]
       [ (E + eta eps/rho)/s    B / (rho s)      1 - delta        0                  ]
       [ g_n eta eps            g_n B            0                1 - g_n            ]
```

with `I' = I'(x_n)`, `Lambda = psi c = lambda s`, `kappa_w = (1 - delta x_n) / (1 - delta I_n)`,
`R = 1 + Lambda (1 - I' kappa_w)`, `a = 1 - lambda I'`, `A' = rho E R + a eta eps`,
`C' = delta s - Lambda (1 - (1 - delta) I')`, `m = x_n - kappa_w I_n`; at `I' = 0` it is M without
the pi row. J's storage factor is `rho R` on demand and `a` on supply, and the calibration's block
limits are computed under the switch, recorded in its structural digest (a start calibrated
without the switch refuses a run with it, and the reverse). At agriculture's P56 values and the
tick shock 0.0727 the steady speculative stock is 0.094, 0.050 and 0.024 months of supply at E 0.3,
0.6 and 1 (slope I' 0.80, 0.72, 0.65), none at E 2 and above, against 1 to 3 months of cover.
On agriculture's toy market at E 0.6 a 30% cut held 12 months moves ln p by 0.34 and a 30% surplus
by 0.12; a 3-month cut by 0.08 (0.10 under the adaptive rule). Built: the solver and its tables
(PR A of #227); the switch in `TradeParams::re_storage`, `Markets::enable_re_storage` and
`Markets::store`, `EconWorld::new` and the snapshot, and `M_RE`
(`ceteris_calibrate::stability::storage_matrix_re`) (PR B); each stored market's loop
`TradeParams::re_loop` at its policy (`cell_policies`, built once in the econ `Layout` and handed
to the markets), carried by J (`MarketElasticity::j`, the run's price gains) and by the block map
(`ceteris_calibrate::block`, states (sigma, n), whose single stored market is `M_RE`) (PR C).
Wired (#962): `ceteris calibrate --pack DIR --re-storage` exports and calibrates under the
approved storage values and the switch, sigma_g from the pack's `econ_supply_shocks` (absent
goods NaN, so a stored good without one is refused) and P190; the export's `params.json` carries
`re_storage_sigma` and `re_storage_normal_gain` only then, and the calibration's block map reads
them. The structural digest encodes the switch, so the calibrated inputs set
`EconInputs::re_storage` and `trade_params` carries it. A run turns it on with
`--switch re_storage` (`section.re_storage`, built with the world): `ceteris run` refuses the
switch on a pack calibrated without it and a pack calibrated under it without the switch, and the
edit refuses a world built without it (`EditError::NotCalibratedUnder`). Switch-on test on the CI
pack calibrated under it (`section_switches::re_storage_switches_on`, `scripts/pack-ci-re.sh`):
under border x2 the stored goods' supply is 1.094 of base at tick 36 and their stocks 1.127,
where the pack calibrated with `--storage` and the switch off draws them to 0.973 (supply 1.090).

Per-market gain (ADR 0263). Each cell's gain is
kappa1_cell = kappa1 min(1, J_ref / J_cell), J_ref = 2 m / kappa1 with m = P03d (start 0.5, so
J_ref 20 at kappa1 0.05; `TradeParams::price_gain`), J_cell = E_cell + eta eps_cell / (2 - eta) at
the run's eta (P41; 1 frictionless). E_cell = 1 + theta_g - (theta_g + 1) Pi_cell for traded
cells, Pi_cell the cell's share of its buyers' purchases weighted by the units it sells to each
(Leontief inputs, sigma_d 0; at buyer price Gamma P_d, ADR 0200, the own-price elasticity of
these orders is exactly E), computed per leg with the leg factors squared (two passes over the
kernel legs: one destination sum of the spending, one with squared leg factors; a pair joined by
several routes leaves out the cross terms between them; a traded cell that reaches no buyer with
spending has Pi 0, so E = 1 + theta_g); local cells E = sigma (P06). At the origins of the
competitively stored goods 0, 1, 2 and 5 E_cell carries the storage order's response, the factor
(1 + psi_g zeta_g (k_g + delta_g)) / (1 + delta_g s_g) of the Storage loop above, at the default
P56, P144, P145 and P02 of the run (`TradeParams::order_response`, `MarketElasticity::j`); on
the calibrated fixture with storage on the largest J is 14.3 in the default mode (15.6
frictionless), below J_ref, so no cell is capped per market; with storage off (the default) the
factor is 1. eps_cell is
the largest over the cell's enterprises of s_L sigma_FL / ((1 - s_L) a_VA) (ADR 0263, As built: the
enterprise maximum, which the ADR's numbers rest on). The calibration computes E_cell and eps_cell
at the calibrated prices and spending (`ceteris_calibrate::elasticity`) and writes them to
`econ_calib_cells.arrow` (since calibration format 6); `EconWorld::new` combines them with the run's
eta, once, and the gain stays fixed for the run (`EconWorld::set_network` keeps it, as it keeps
the calibrated coefficients; only a recalibration recomputes J). Inputs without a calibration
(the generated fixture, an uncalibrated pack) run kappa1 in every market; a data-state start of
calibrated inputs keeps their gains, as it keeps their coefficients, and is refused under
structural parameters other than the calibration's (`structural_digest`), as a steady start is.
On main's 0256 pack the study found no cell capped in the default mode (J at most 16.9; on the
fixture `no_cell_capped_in_the_default_mode`); this branch's pre-0256 scratch pack caps 383
traded cells there (J up to 32.4, Lesotho g1 on Senegal's donor good-1 column, a_VA 0.0213,
which 14 no-rent economies share and ADR 0256 does not replace), so the default-mode claim is
pending B8 and an owner ruling (ADR 0263, As built). Frictionless it slows the traded cells
above 20 (298 on the 0256 pack) and removes the São Tomé cycle below. J2 bounds one market only: coupled modes
across goods (Albania g5 to g1 and g2) are bounded by the block gain below (ADR 0267).

Stock term of the record (`section.stocked_prices`, RFC 0716, off by default; `econ::world::stocked_gains`). While a gap closes slowly
the price is near where the rule's two terms cancel, kappa1 (D - Q) / Q = kappa2 (S - S*) / S*, so the part of the gap that goes in a
month is kappa2 / (kappa1 s_g). That of P261 a quarter is r = -ln(1 - P261) / 3 = 0.0445 a month, and kappa2_cell = r kappa1_cell s_g
(ADR 1296), at most the share m = P03d of the cell's limit and of its block's, as below. The cell's limit is the lower of two (ADR
1297): L^k2 of the region above, and `slow_stability::kappa2_limit_slow`, where the orders are -E z with z' = z + rho (x' - z) (S12,
P53), a fourth state. With a = 1 - eta and b = 1 - rho its polynomial is (l - 1)^2 (l - a)(l - b) + (l - 1) kappa2 E rho l (l - a) +
((l - 1) kappa1 + l kappa2 / s_g)(E rho l (l - a) + eta eps l (l - b)), tested by Schur-Cohn. At rho = 1 it is l times that of the region
above. The money-anchored rule keeps its own stock term. Tests: `slow_buyers_at_rate_one_react_at_once`,
`slow_buyers_leave_less_room_for_the_stock_term`, `stocks_go_back_to_their_target`, `the_stock_term_comes_and_goes_with_the_section`,
`slow_buyers_hold_the_stock_term_back`.

Per-market inventory gain (ADR 0506). Each stocked cell's inventory gain is kappa2_cell =
min(kappa2, m L2_cell), m = P03d, where L2_cell is the cell's kappa2 limit at its own gain
kappa1_cell: the first kappa2 on the 0.0005 grid of the table above at which the cell's
(kappa1_cell, kappa2) fails J1 to J4 at E_cell, eps_cell, s_g and the run's eta, refined by 64
bisections to the boundary in the step before it, so kappa2_cell is continuous in kappa1, eta and
m (`ceteris_trade::stability::kappa2_limit`, `TradeParams::inventory_gain`). A cell whose region
reaches past kappa2 / m keeps kappa2; kappa2 0 gives 0. It is computed with kappa1_cell, once,
like it, from the calibration's E_cell and eps_cell (`MarketElasticity::inventory_gain`,
`inventory_gains`); inputs without a calibration run kappa2 in every market, as they run kappa1.
The stock term of the rule reads kappa2_cell. The money-anchored rule reads it too, with L2_cell
at the cell's capped origin gain a_o in place of kappa1_cell (ADR 0573): its single-market map is
the one above with kappa1 replaced by the cell's own gain, a_o (1 - w_o) + kappa_b w_o (1 - W_g)
with w_o its weight in lbar_g, which is a_o for a cell of small weight. Both rules also cap
kappa2_cell at the share m of the block stock limit below (ADRs 0574, 0575): kappa2_cell =
min(kappa2, m L2_cell, m K_b) (`MarketElasticity::inventory_gain`, `stock`); kappa2 is 0 by
default (ADR 0508). On the CI pack (RFC 0432) the per-market cap alone leaves a same-sign mode in
Chinese fuel, the country's block, from K between 0.05 and 0.1 (stock-flow) and between 0.02 and
0.05 (E3). With the block cap (#908, calibration format 11 at main 518f34a, 2026-12-05) that mode
is gone: the radius at kappa2 0.05 and 0.1 is 1.0005 and 0.9994 (stock-flow) and 1.0001 and
0.9990 (E3), each within its resolution of 1 and the slow local mode of Latvia and Slovenia that
the map has with the stock term off (1.0009 and 1.0022).

Block gain (ADR 0267). A country's markets move together through the tick: buyers substitute
between the country's origins of a good, its enterprises order inputs from its markets in
proportion to their output and to the months their inputs spend in transit, their output answers
their input costs and their wage, the wage answers their labour demand, and its households spend
the wages and the national profit pool on its traded and local goods. Linearize the tick of a
country around the calibrated steady state with pi^e = 0 and kappa2 = 0, as for J2: x_i is the
log price deviation of cell i (its active traded cells and its local cells with output), q_k the
output deviation of enterprise k, omega_p the log wage deviation of province p, W_p the relative
deviation of its wage bill, P the relative deviation of the country's profit pool, and a slot
s = (province d, traded good h) a place where the country's enterprises or households buy h. A
place r is a cell or a slot; its price is x_r for a cell and y_s for a slot. Following the order
of a tick (E1 at this tick's own price and last tick's buyer prices, the wage, E2, E3 at this
tick's buyer prices and money, T3, T4, then E4's profit pool, spent at the next E3):

```
y_s,t   = sum_(o -> s) a_os x_o,t                              buyer price of slot s at E3
q*_k    = eps_k x_own(k),t - sum_(places r of k) c_kr price_r,t-1          labour target
omega_t = sum_(k at p) L_k q*_k / sum_(k at p) L_k beta_k                  frictionless
omega_t = omega_t-1 + kappa_w sum_(k at p) L_k (q*_k - beta_k omega_t-1)   wage rule
q_k     = (1 - eta) q_k,t-1 + eta (q*_k - beta_k omega_p)    omega_t frictionless, omega_t-1 rule
W_p     = omega_p,t + sum_(k at p) L_k q_k / (1 - u*_p)
L_s,t   = sum_(o -> s) l_os x_o,t                              months in transit at E3
h_r     = sum_(r') S_rr' price_r',t + A_r W_p + B_r P_t-1 - S_r price_r,t   households at r
z_s     = sum_(k at s) v_ks (q_k + H_s (q_k - q_k,t-1) + L_s,t - L_s,t-1) + h_s
o_i     = - sum_j E_ij x_j,t + sum_(i -> s) u_is z_s + sum_(k draws i) d_ki q_k + h_i
e_i     = o_i - sum_(k own i) w_k q_k
          [+ rho_i ((delta s - psi c) sigma_i,t + psi pi_i,t)          at a stored good's origin]
P_t     = sum_i R_i (x_i + o_i / r_i) - sum_p B_p W_p
          - sum_(k, r) b_kr (price_r,t + q_k [+ H_s (q_k - q_k,t-1) + L_s,t - L_s,t-1 at a slot])
x_i,t+1 = x_i,t + kappa_i e_i
sigma_i,t+1 = (1 - delta) sigma_i,t + (sum_(k own i) w_k q_k / rho_i - o_i / r_i) / s   stored
pi_i,t+1    = (1 - g_s) pi_i,t + g_s kappa_i e_i                                    stored
```

with, at the calibrated point (`ceteris_calibrate::block`; w_o the origin weight, Phi_d the
destination's sum and t_i the destination sum of the Per-market gain, k_od the factor of the
domestic leg o -> d, 1 at home; every money term over the country's profit pool
sum_k (1 - s_L) a_VA V_k):

- E_ii = E_cell for a traded cell; for two origins i != j of one good g in the country
  E_ij = -(1 + theta_g) w_j T2_ij / t_i, T2_ij the sum over shared last legs of the products of
  the two origins' factors times spend_d / Phi_d^2: destinations both reach at home or over one
  domestic leg, and gateways both access, weighted by the squared routes beyond (the Pi_cell
  convention: routes that do not share their last leg leave out their cross terms). This is the
  elasticity of i's orders to j's price from buyers holding their delivered units at Gamma P_d,
  the off-diagonal of (1 + theta) (I - Pi). A local cell's own-price response comes from its
  households (h_i) alone.
- Slots and routes: an origin o reaches slot s = (d, h) at home or over one domestic leg of the
  country (routes through gateways join provinces of different countries and are left out);
  a_os = w_o k_od / Phi_d, o's share of the slot's CES index (so of its buyer price, ADR 0200);
  u_is = k_id / t_i; l_os = -theta_h a_os (lag_os - L_s), lag 0 at home and 1 over a domestic
  leg: under selection every route delivers spending / q_d units (ADR 0200), so the slot's
  expected months in transit, the arrivals' mean slot, move with the origins' spending shares,
  d ln (w_o / Phi_d) = -theta (x_o - sum a x).
- Enterprise k at province p: eps_k = s_L sigma_FL / ((1 - s_L) a_VA) its own supply elasticity
  (the eps of the Per-market gain, per enterprise), beta_k = eps_k a_VA = s_L sigma_FL / (1 - s_L)
  the elasticity of its output to the wage, since d ln Y = (sigma_FL s_L / (1 - s_L)) d ln (p_VA /
  w) at the base point of the normalized CES and d ln p_VA = (x_own - sum_r s_kr price_r) / a_VA
  (econ SPEC, Labour target); c_kr = eps_k s_kr, s_kr = spend_kr / V_k the input's cost share at
  r, a traded slot (spend_kh) or a local cell (coef_kr Y_k at its posted price); L_k = L0_k /
  (L^s_p s_L), its weight in the province's excess labour demand (d x_p = sum_k L_k (q*_k -
  beta_k omega)); at a slot v_ks = spend_kh / Phi_d, so that sum_s u_is v_ks is the share of i's
  orders that k places; at a local cell d_ki = coef_ki Y_k / Q_i, its draw from this tick's
  output; b_kr = spend_kr; w_k is k's share of its cell's output, an enterprise selling in no
  cell (no output there) has no own term.
- The wage: frictionless, the province's wage clears its labour market within E1, sum_k L_k
  (q*_k - beta_k omega_t) = 0, and the targets and output are at omega_t; under the wage rule
  (P39) the targets are set at last tick's wage and the rule steps it on their excess demand.
  Downward rigidity (P40) makes the rule's gain kappa_w on a rise and (1 - delta_w) kappa_w on a
  cut: the block's radius is the larger of the map's at the two gains (each branch is the tick's
  linearization on one side). Each province's gains are scaled by min(1, 2 m / (kappa_w
  Lambda_p)), Lambda_p = sum_k L_k beta_k, as the run caps them (econ SPEC, Wages; ADR 0511). W_p is the wage bill paid at E2, B_p its size.
- At a competitively stored good's origin the order terms of its row (E_ij and u_is) carry the
  same factor r_i = (1 + psi c) / (1 + delta s) as its E_cell: every change in its buyers' orders
  moves the storage order with it, and the row is normalized by Q = D / rho. o_i is then r_i
  times the relative change of its buyers' orders D, which its sales follow. Its stock sigma_i =
  dS / S\* and its expectation pi^e_og are states, as in the Storage loop: the storage order adds
  rho ((delta s - psi c) sigma + psi pi) to the gap, the stock takes output less sales (S\* = s D,
  Q = D / rho) and loses delta of itself, and the expectation moves by g_s toward the step (under
  the money-anchored rule that rule's whole step, RFC 0495;
  `anchored_block_expectation_follows_the_whole_step`). With
  storage off (r_i = 1, no stored cell) the map is the one without storage, bit for bit. (The
  B7 merge's map took revenue as R_i (x + q + e), which overstates a stored cell's sales by
  r_i, and left the two states out; B7 review I1 and I2.)
- H_s = 1 + cover + L (econ SPEC, Production: the order-up-to position holds (1 + cover + L)
  months of use, so a change in use moves the order by H times the change on top of the use, and
  a change in L by L's change; cover is P149, `systems::COVER`).
- Households (h_r, at a slot over Phi_d, in z units, at a local cell over the value of its output p Q): S_r is
  their spending at r, S_rr' = sum_pops S_k,r d ln S_k,r / d ln q_r' at this tick's prices,
  A_r = sum_pops S_k,r (d ln S_k,r / d ln M_k) wage_k / M_k and B_r the same with the pop's
  dividend, its share of the pool (by wealth where the inputs have it, ADR 0308, else by population): the derivatives of each pop's PIGL and CES demand
  (econ SPEC, Final demand) in its buyer prices and its money M_k = wage_k + dividend_k + rebate_k plus
  its transfer (ADR 0100) at the calibrated point, exact, from `demand::elasticities` (#1053).
  Units are spending over price, hence the -S_r price_r term. Pops spend at E3 this tick's wages
  and last tick's dividends.
- The pool: P_t is what E4 pays out, the country's market revenue (traded cells sell their
  demand, merchant stock taking the gap, so revenue R_i (1 + x + o / r) with R_i = p D at the
  steady state: p Q, but p Q / (1 + delta s) at a stored good's origin, whose storage order is
  not a sale, ADR 0091) less wages and input purchases. A local cell's revenue is min(D, Q): the unsold
  output perishes and a shortfall leaves the households' money unspent, so the money the
  country's households hold next tick moves by R_i e_i either way; the linearization puts it in
  the pool.

Left out, each stated: rebates (held at the steady state; the tariffs they return come from
imports); transfers (held at the steady state); profits paid to foreign owners (the pool is the whole and all of it
goes to the country's own pops, while E4 pays that share abroad, ADR 0310); expected inflation (0, as for J2); local input orders, which sit at their zero kink at the steady state (local stocks at target;
an order fills only where a user's output passes its past peak, so along a mode at radius r
its size is about (1 - 1/r) of the move: 0 at the stability limit); foreign prices and wages
(held, so a block is one country). The profit pool and the households' income join every cell
of a country, so a block is a country.

One cell with one enterprise at given wages, without households or pool, is the single-market
map above (kappa2 0), whose -1 root is J2 (`Wage::Given`, the measurement's reduction). The
block's gain scale b is 1 where the map with gains kappa_cell / m (m = P03d) is stable, so that
the block keeps the margin m of its stability limit that the Per-market gain gives each market;
else the lower end of a bisection of (0, 1] to 2^-12: a value at which the map is stable at
gains b kappa_cell / m and unstable one grid step above. The stable set need not be an interval
(at member 3's draws on the CI pack a block leaves the region between 0.45 and 1.15 of its gains
and comes back above, #1050), so b is kept only where the map is also stable on 16 equal steps
from the run's gains b kappa_cell up to that edge; where a step x kappa_cell is unstable, the
edge is searched again by the same bisection of (0, x m] (ADR 0598); where no lower edge holds
its steps (a block unstable at small gains, which no cap from above mends, #1052), b is the
first bisection's, and where the map is unstable at it, the scale 1 included, the limits are an
error naming the block and its radius, as a block with no stable scale is (#1181). Where the
bisection's edge
holds its segment, as in every block at the defaults on the fixture and the CI pack, b is the
bisection's. A block with no such scale on the grid has no stable scale, b = 0, and the
calibration stops on it (B9 review; it kept the smallest, 2^-12, at which it is unstable). The map is stable when its
spectral radius, measured as the growth rate of its iterates over the second half of 4,000
ticks from a fixed start vector, is at most 1 + 2e-3 (P157: a market at its own cap has radius 1
there; on the fixture's blocks the measurement is within 5.4e-4 of the Gelfand limit
||M^k||^(1/k) at k = 2^40, `block_radius_matches_the_matrix_powers`). Each decision is screened
first (ADR 0612): the largest Ritz value of 60 Arnoldi steps of the map from the same start vector
(modified Gram-Schmidt applied twice; where a new vector's norm is below 1e-12 the start's Krylov
space is invariant, and the steps go on from a fixed vector orthogonal to the basis, as ARPACK
restarts, so that no mode outside that space is missed, `ritz_radius_restarts_past_an_invariant_start`;
the Hessenberg matrix's eigenvalues by shifted QR) decides the map
stable where it is at most 1 + 2e-3 - 0.015, and every other map is measured. Ritz values of a
non-normal map can lie outside its spectrum, so the screen calls no map unstable; on eight
CI-pack members it decided every traced pass as the measurement does, and the stored limits are
unchanged
(`the_radius_screen_decides_as_the_power_measurement`). ITERATIONS, BISECTIONS, the screen's
steps and its band are numerical constants of the measurement; the tolerance decides which blocks are capped, so
it is registered. The calibration checks every capped block's map stable at its gains
b kappa_cell by the same criterion (radius at most 1 + 2e-3) and stops otherwise.

The block's limit gain is b kappa_cell / m per cell, infinite for a block within its margin and
for a cell in no block. The calibration computes it at the default kappa1 (P03a), m (P03d),
eta and wage parameters (P39 to P41), for the default mode and frictionless, and writes it to
`econ_calib_cells.arrow` (`block_limit_default`, `block_limit_frictionless`; calibration format
9), into `MarketElasticity::limit` (inputs digest). A run takes the limit of its wage regime
(the frictionless switch) and caps each cell at its share m of it:

```
kappa1_cell = min( kappa1, 2 m / J_cell, m L_cell )                  (MarketElasticity::price_gain)
```

At the defaults this is b kappa1 min(1, J_ref / J_cell). A run whose kappa1 (P03a), m (P03d),
eta (P41), wage gains (P39, P40; not frictionless, where wages clear), mode or anchor gains differ
from the calibration's measures its blocks' scales and limits at its own parameters, by the same
rule, margin m and tolerance (P157), and so the stock and anchored limits below (ADR 0596): the
calibration stores each block's coefficients that do not depend on those parameters, the block map
(`econ_calib_block_*.arrow`, `ceteris_econ_io::block_tables`, calibration format 13, ADR 0597), and
`world::run_elasticity` builds each block at the run's J, gains and wage regime, once per parameter
set in a process (`block::BlockMap::measured`): the price limit always, the anchored one under the
money-anchored rule, the stock limit of the run's rule where kappa2 > 0. At the calibration's
parameters the run reads the stored limits, which its measurement reproduces bit for bit
(`run_limits.rs`). With `CETERIS_LIMITS` naming a folder, a measured limit is kept there and read back bit for bit by the
next process with the same inputs, block map, parameters and measuring code (`kept_limits`, #1884). A run outside every stable gain scale of a block stops with that block named.
(Before ADR 0596 a run off the defaults kept the default limit, so a block within its margin at
kappa1 0.05 had no cap at the prior's larger kappa1 and lower eta: two of the eight C4 members on
the CI pack ran at block radius 1.031 and 1.025, one of them in a 34-month wage cycle, #1039.) The
structural parameters stay the calibration's. The map is built
at the export's storage parameters (`goods.storage_loss` and the P56 money cost, P144, P145 and
P146 of `params.json`; storage off on the fixture and the pack, ADR 0091), and all five are in
the structural digest (`structural_digest`), so a run under other storage parameters than its
calibration's is refused, at a calibrated start and at a data-state start of calibrated inputs,
as for theta: its limits would be stale. Turning storage on is recalibrating (ADR 0091). The
steady state does not depend on the gains, so the limits leave it and the calibration unchanged.

Block stock limit (ADRs 0574, 0575). The map above is at kappa2 = 0. With
the stock term on, each stocked cell i (coverage s_g > 0, good not competitively stored) adds its
stock deviation sigma_i = dS / S\* as a state and the stock term to its step, as the
single-market map does (T4 reads the stock after clearing against this tick's target s D_t):

```
sigma_i,t+1 = sigma_i,t + (sum_(k own i) w_k q_k - o_i) / s_g
x_i,t+1     = x_i,t + kappa_i e_i - k2_i (sigma_i,t+1 - o_i)
```

The block's stock limit K_b is measured at the run's price gains kappa1_cell with stock gains
k2_i = min(K, L2_cell), L2_cell read up to 1 (a step that closes the whole relative gap), and is
the first level at which the map leaves the stable set (P157, as the gain scale b is): the
stable set in K need not be an interval (a single market at E 0.6, eta 0.3, eps 2.61, cover 1,
kappa1 0.05 is stable to 0.037, unstable from 0.04 to 0.5 and stable again from 0.8), so K_b is
read from a scan of [0, U] in 16 steps of U / 16, U the largest L2_cell of the block, and a
bisection inside the first unstable step to 2^-12 U; it is infinite where no step is unstable
(`block::stock_limits`, `Block::stock_limit`). At K = 0 the stock state is a unit root, stable
within the tolerance. A run caps kappa2_cell at m K_b. Under the money-anchored rule (ADR 0575) the map's price step is that
rule's own, a_o (e_i - l_g) + kappa_b,g (l_g - lbar) - kappa_m nu - k2_i (sigma_i,t+1 - o_i),
with l_g the mean of e over the good's origins in the block at their world weights p (Q + D) / 2
(foreign origins held at 0), lbar the same over all the block's markets, nu the block's places'
share of the change in its currency's index at the index weights (money held), a_o at its cap
(ADR 0592: min(a_o, 2 m / J_cell, m L^a_cell)), kappa_b,g at its (ADR 0563) and the default
anchor parameters. The calibration writes K_b
for both rules, default mode and frictionless, beside the block limit in `econ_calib_cells.arrow` (`stock_limit_default`,
`stock_limit_frictionless`, `anchored_stock_limit_default`, `anchored_stock_limit_frictionless`;
calibration format 11).

Anchored block limit of a_o (ADRs 0591, 0593, 0840). Under the money-anchored rule the block limit of
the origin gain comes from that rule's own block map at kappa2 0 (the step above without the stock
term), not from the stock-flow map: the gain scale b is found as above with the own term's gain
a_i / m, a_i = min(a_o, 2 m / J_cell), and kappa_b,g (at its per-good cap min(P178, 2 m / J_g)) and
kappa_m (from P177, not from the run's kappa_m) scaled by the same b (ADR 0840, amending ADR 0593's a_o alone: scaled alone, a_o leaves the fixture's region below
a quarter of its run gain at every psi and does not come back, where the joint map stays inside down
to 2^-12, `docs/research/anchored-joint-gain-scale-2026-12-18.md`). The limit L^a_cell is b a_i / m
where b < 1 and infinite otherwise, and K^b_cell = b kappa_b,g / m likewise; a run caps kappa_b,g at
m min K^b_cell over the good's cells, and the kappa_m scan below measures each block at those caps
from b P177 (ADR 0841). The order is: this joint scan (b, L^a_cell, K^b_cell), then the kappa_m scan
at its caps (K^m_cell), then the anchored stock limits and the check of every block at the run's
gains (ADR 0841; #1564). Both are computed at the default anchor parameters, default mode and
frictionless, and written beside the others (`anchored_block_limit_default`,
`anchored_block_limit_frictionless`, calibration format 12; K^b_cell as `good_block_limit_default`,
`good_block_limit_frictionless`, format 15; `block::anchored_limits`,
`MarketElasticity::anchored_limit`, `MarketElasticity::good_limit`). The
stock-flow rule keeps L_cell. On the CI pack (main a1bd6c5, 2026-12-06) no block's anchored scale
is below 1 in either mode, so L^a_cell is infinite everywhere, where the stock-flow L_cell bound
a_o in 153 cells (default) and 1,456 (frictionless); the E3 stability radius is 0.9996 x/ 1.0008
(1.0004 x/ 1.0009 at the stock-flow caps; 1.0000 x/ 1.0007 recalibrated at format 12 with the
anchored stock limit at the new cap), 1 within resolution
(`docs/research/anchored-block-gain-cap-2026-12-06.md`).

Anchored block limit of kappa_m (ADRs 0613, 0614). The anchor gain kappa_m (P177) has a block
limit of its own, read from the same map with a_o and kappa_b,g at the run's caps from the joint scan above (a_o at
min(a_i, m L^a_cell), kappa_b,g at min(P178, 2 m / J_g, m min K^b_cell)), from the block's joint scale b:
each block's scale c of kappa_m is the bisection's edge c b P177 / m, checked stable on 16 equal
steps from c b P177 up to it and searched again below an unstable step (ADR 0598's scan), and the
limit K^m_cell is c b P177 / m where c b < 1 and infinite otherwise (b is 1 where the joint scan
left the block at scale 1, so the rule reads as ADRs 0613 and 0614 there); at P177
0 every K^m_cell is infinite, as there is no gain to cap (#1181). kappa_m is
one value for every currency, so a run's kappa_m is P177 capped at m min_cell K^m_cell in its
mode, and the anchored stock limits are measured at that kappa_m rather than at P177; a_o's
anchored limits come before it, from the joint scan at P177 (ADR 0841). The calibration stores K^m_cell per cell, default mode and frictionless
(`nominal_block_limit_default`, `nominal_block_limit_frictionless`; calibration format 14;
`block::nominal_limits`, `MarketElasticity::nominal_gain`); a run off the calibration's
parameters measures it (`Limit::Nominal`, ADR 0596). Where the scan did not hold a block's scale
and the map is unstable there, the scale 1 included, the anchored limits are an error naming the
block and its radius, as a block with no stable scale is (ADR 0591); for a block with no stable
kappa_m the error adds its radius at kappa_m 0, with the storage expectation's gain 0 and with
kappa_b 0 (#1375). On the calibrated fixture
three of four blocks are stable at P177 with their edges at 0.231 to 0.333, so kappa_m runs at
0.116 (0.117 frictionless); in the factor-shares test world the three blocks are unstable at P177
at any a_o below 1.35 times its J2-capped value and run at kappa_m 0.076, radius 0.991
(`docs/research/anchored-nominal-gain-block-cap-2026-12-11.md`).
On the CI pack (format 14, branch off main 891c80f, 2026-12-11) no block's scale of kappa_m is below 1
in either mode, so kappa_m runs at P177.

On the CI pack (main 518f34a, 2026-12-05; 13,400 cells) K_b is finite in 12,358 cells in the
default mode and 11,041 frictionless; its smallest values are 0.026 and 0.027 (stock-flow) and
0.013 (309 cells) and 0.029 (anchored; 0.028 in 153 cells with a_o at its anchored block cap,
format 12, ADR 0592).

On the calibrated fixture no block is beyond its margin with storage off (4 blocks, one per country, of 57 or 6
cells; largest radius at gains / m 0.974 at eta 0.3, 0.982 at eta 1, a slow mode of the
profit pool and the households near 1). With storage on at the approved values (g_s 0.006; the
fixture calibrated with storage on, `block_limits_with_storage_on`; 55 stored cells) the default
mode caps no block (largest radius at gains / m 0.994) and frictionless caps 1 of the 4 (57
cells; radius 1.0077 at gains / m). Leaving the stock and expectation states out reads 1.022 and
1.152 there: such a map has the storage order's response to the orders (the factor r) but not
its pull back toward the target stock, so it overstates the radius. The first build's map, of traded
cells only, scaled 3 of the 4 in both modes (1.075 and 1.208). On this branch's scratch pack (format 8, the k263 pack
recalibrated; 233 blocks, 39,888 cells, the largest Great Britain's 1,787) the default mode caps
11 blocks (1,551 cells): Sudan 0.244 and Lesotho 0.333, whose radius at the per-market gains
themselves is 1.359 and 1.197, then Zimbabwe, Benin, Togo (radius 1.034, 1.032, 1.007 there),
Tanzania, Madagascar, Zambia, Switzerland, Singapore and Belgium. Frictionless it caps 41 (9,454
cells), from Sudan 0.341 and Lesotho 0.432, with Albania 0.706 (radius 1.247 at gains / m),
France 0.721 (842 cells), Armenia 0.970 and Bosnia 0.998 (ADR 0267, As built, for the runs).

In the default mode the default kappa1 0.05 is 0.18 to 0.42 of its limit. Frictionless it lies
outside for light manufacturing: J2 fails for the two light-manufacturing enterprises of São Tomé
and Príncipe (eps 30.4 against 2 / kappa1 - theta - 1 = 28.4; no other enterprise of any good is
above its limit). Their prices settle on a period-2 cycle (about 0.7% either side of the
reference, output alternating between about 32 and 48 thousand units, the merchant stock growing
by about 2,300 units a tick, which kappa2 = 0 leaves untargeted) in every frictionless run moved
off the steady state; the default mode damps it. Growth per tick of the largest price deviation
from the steady state, ticks 300 to 600 after the 1% perturbation, crossing lags as built, with
limited liability of enterprises (Task 20 fix round 1; `p2_expectation_sweep.rs`,
`pack_decay_by_gain`, logs in the Task 20 scratchpad, `r1/pack_decay*.log`; frictionless /
default): at the defaults (gain 0.006) 1.00000 (the cycle) / 0.99230, and 0.99007 / 0.99230
leaving out São Tomé's two provinces (`EXCLUDE=3545,3546`); at gain 0 1.00000 / 0.99280, and
0.98951 / 0.99280 without them (before limited liability, frictionless without them 0.99169 and
0.99148, the default mode the same). The grid (`p2_price_rule_sweep.rs`, `pack_grid`,
`r1/pack_grid.log`, largest deviation over every cell, growth and the deviation at 600 in
brackets): kappa2 0: kappa1 0.02: 0.9932 (4.6e-4) / 0.9935 (5.5e-4); 0.05: 1.0000 (9.7e-3) /
0.9923 (4.3e-5); 0.1: 1.0000 (0.43) / 0.9962 (1.5e-5); 0.2: 1.0000 (1.1) / 1.0003 (0.46)
(frictionless first stopped at tick 202 on a false inventory violation, since fixed; rerun with
the write-off, `r3/pack_grid_k1_0.2.log`). kappa2 0.05: kappa1 0.02:
1.0016 (0.12) / ledger overflow; 0.05: 1.0001 (0.14) / ledger overflow; 0.1: 1.0010 (0.56) /
0.9980 (0.096); 0.2: 0.9997 (1.7) / 1.0003 (0.50). The pack's small value-added shares shrink
the region that the fixture drew: every kappa2 0.05 point and kappa1 0.2 leave it, and at
kappa1 0.1 the frictionless deviation does not decay. The table above is
`r1/stability_table.log`.

Nominal mode. pi^e adds a world mode outside the one-market region: with money fixed, a common
deviation X of the price level lowers household real demand, e = -h X, and the rule pulls X back
at a = kappa1 h per tick (h the household share of orders, about 0.24 on the fixture: a = 0.0048
at kappa1 0.02, the convergence rate of the world index from the data state, and about 0.012 at
the default 0.05). With the update above,
X_{t+1} = (1 - a) X_t + pi^e_t and pi^e_{t+1} = (1 - g) pi^e_t + g (X_t - X_{t-1}), with
characteristic polynomial lambda^3 + (a + g - 2) lambda^2 + (a g - a - 2 g + 1) lambda + g:
stable if and only if 0 < g < (4 - 2a) / (4 - a) and a < 2 (1 - g^2), but the first-order return
at 1 - a becomes a damped oscillation of modulus about sqrt(1 - a (1 - g)): at a = 0.0048 the
slowest root is 0.9952 at g = 0 and 0.9976 to 0.9993 for g from 0.006 to 0.9 (1.0012 at g = 1),
too slow for V1 from the data state; at a = 0.012 it is 0.9941 at g = 0.006 (0.9950 at 0.1,
0.9978 at 0.65), and the defaults pass V1 (MIGRATION Task 6).

## System order

| System ID | Name | Cadence | Reads | Writes | Position in tick pipeline (4.4) |
|---|---|---|---|---|---|
| T1 | deliver | Monthly | pipeline | buyers' goods (consumed or stocked), pipeline | before production |
| T2 | source | Monthly | destination spending, prices, kernel | orders at origins | after demand (E3) |
| T3 | clear | Monthly | orders, output, inventory | sales, fills, inventory; local markets | markets |
| T2b | dispatch | Monthly | fills, sourcing of T2 | shipments, pipeline, payments, tariffs | after clearing |
| T4 | reprice | Monthly | D, Q, S, pi^e, buyer prices | prices, clip counts, pi^e and I | after dispatch |
| T0 | kernel | On graph version change | path cache, wedges | kernel legs | load and shocks |

The full order with econ systems is in `specs/econ/SPEC.md`.

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| Goods | Ledger goods identity (core), melt and spoilage in the one destroyed total of each good | 1e-9 relative | `Ledger::check`, every tick |
| Selection | Goods the dispatch creates less those it destroys, per good, equal the selection term less the melt of `dispatch` (`Sourced::selected - Sourced::lost`, ADR 0200) | 1e-9 of the good's delivered and shipped units, plus 1e-12 of its market turnover | every tick (`EconWorld::end_tick`); `goods_invariant_holds_with_selection` |
| Buyer price | Spending q_d at d, fully filled, delivers one unit; q_d = Gamma_d P_d | 1e-12 relative | `buyers_pay_the_ces_index` |
| Gateway clearing | Each gateway's money and goods net to zero every tick | exact money, 1e-9 goods | every tick |
| Sourcing | sum_o X_od = E_d for each reachable destination and good | 1e-12 relative | `source` unit and property tests |
| Dispatch mass | units dispatched = origin sales, each origin and good | 1e-12 of the larger, plus the rounding of products below the normal range that the kernel carries, plus 2^-1022 (derivation below) | every tick; `dispatch_carries_the_rounding_below_the_normal_range`, `dispatch_tolerance_covers_the_carried_rounding` |
| Inventory sign | S >= 0, and the market account holds S | exact; holding to 1e-9 of the turnover S + Q + D (Task 20 round 3) | every tick |
| Storage floor | b >= -(1 - delta) S at every stored good's origin, so the stock never goes below 0; spoilage delta S destroyed in the ledger and tallied | exact | `storage_never_sells_below_zero`, `storage_conserves_goods_and_money`, every tick (ledger) |
| Price bounds | Prices finite and positive | exact | every tick |
| Two-level vs single-level | On small worlds, flows from the gateway kernel versus direct-path kernel: median absolute log difference reported, spending conserved in both | report only | `tests/trade_nesting.rs` |
| Pipeline | goods in the transit accounts = goods in the pipeline, per good. True by construction right after T2b, which brings each transit account to the goods in flight (ADR 0200); the Selection invariant checks what that adjustment creates or destroys | 1e-9 relative, plus 1e-12 of the good's market turnover | every tick |
| Thread independence | 1 and 8 threads, identical hashes | exact | P2 acceptance |

Dispatch mass tolerance (2026-10-31, owner ruling on x10, ADR 0090). Origin o's sales of good g
are S_o = sum_c f_c D_c, the fill f_c of each class times its orders, and `dispatch` ships the
same units along the routes again: each route starts from m = 2^up f_c w_o (w_o the origin's
weight, 2^up the reach rescale) and multiplies by the route's factors (K_oa, reach_d or z_a, the
net ratio, 1 / p_o). In the normal range each product rounds by at most eps / 2 relative, a few
per route, inside 1e-12 of the flows. A product below 2^-1022 (subnormal) rounds by up to
2^-1075 absolute, and every factor applied after it scales that error into the units, so its
relative error is 2^-1075 over the product, not eps: no tolerance relative to the cell's own
flows bounds it. The kernel carries the bound instead:

    |dispatched_o - S_o| <= 1e-12 max(dispatched_o, S_o) + R_o + 2^-1022
    R_o = shipped_rounding_o + sum_c f_c orders_rounding_oc + sum_c [f_c < 2^-1022] 2^-1075 D_c

shipped_rounding_o (`Sourced::shipped_rounding`, written by `dispatch`) adds, for each product
of a route below 2^-1022, 2^-1075 times the factors after it (2^up times them for f_c w_o, which
is formed before the rescale); orders_rounding_oc (`Sourced::orders_rounding`, written by
`source`) does the same for the products of the orders that carry w_o (w_o reach_o, K w_o, K w_o
/ v_a, then the division by p_o, before the rescale back by 2^up); and a subnormal fill holds
avail / D to 2^-1075 only. The destination-side sums the two passes compute separately (reach,
y, z and the backward gateway sums) are taken to be normal or 0: they scale with spending per
unit of access and are not tracked, an assumption. 2^-1022 is the floor for results below the
normal range, as before. On the x10 run (frictionless, every crossing's tau x 10) the reach
rescale is 0 at every tick; the stop at tick 55 (`scratchpad/block/pack`; tick 54 on the k263
pack) was a cell with fill 2.1e-303 and weight 1.3e-7, so m = 2.8e-310, its routes' first
products subnormal and multiplied back up to sales of 1.5e-297: dispatched and sales differed
by 1.3e-9 relative, which the bound covers. Under this tolerance the run passes the dispatch
check and stops at tick 61 on a payment that does not fit the ledger (world index 1.2e3), the
collapse ADR 0090 places beyond P2's range.

## Parameters

| ID | Name | Prior / value | Class |
|---|---|---|---|
| P01 | Trade elasticity theta_g per traded good, in classes (ADRs 0018, 0023 and 0101) | 2.91 to 16.91, the range of the class values (widened from 4 to 8, ADR 0018; from 2.62 to 10.57, ADR 0101). Values: class 0 (food; chemicals and metals) 2.91, class 1 (machinery, electronics and vehicles) 4.14, class 2 (agriculture; light manufacturing) 7.68, class 3 (coal and other mining) theta_2 fitted inside 13.53 +- 2 s.e. (ADRs 0408, 0409; the pack table records the literature 13.53), class 4 (crude oil, gas and refined fuels) 16.91 (the joint theta of fuels and coal), derived by the ADR 0023 rule from the OECD concordance: Caliendo and Parro (2015, Table 1 p. 18, 99% sample) sector estimates with Auto and Other Transport at 8.22 as in the authors' replication vector (ADR 0023, Amendment 2026-10-29), harmonic means over each good's HS lines with 2000 BACI trade weights (9.11, 17.64, 13.53, 2.62, 7.46, 3.00, 4.14 for goods 0 to 6), grouped into the fewest classes within a factor 1.5, each at the harmonic mean over its lines, after which good 2 is split off (ADR 0408; the pack build's `model_classes`); local goods 0. Direct PPML estimates recorded as diagnostics, ADR 0022; the theta estimate is pooled with directed-pair effects on MAcMap-HS6 2001 good-level tariffs, a research estimate (ADRs 0503 to 0505) | Literature |
| P150 | Theta scale, multiplies every theta_g where the kernel is built (ADR 0101) | 1; tariff experiments report the lane {0.6, 1, 1.4} until direct estimates replace the literature values | Free (experiment lane) |
| P02 | Inventory target coverage s_g | Measured (ADR 0489): mean 2000 to 2010 inventories over monthly sales of US merchant wholesalers by the good's NAICS kinds of business, EIA stocks over use for goods 1 and 2; local goods 0 by construction. Until the values land: agriculture 3, oil and gas 1, coal and mining 2, food 2, manufactures 2 | Data |
| P03a | kappa1 | 0.01 to 0.5 per month, start 0.05 (prior widened from 0.05 by owner decision, for stability; start 0.02, then 0.05 by owner decision 2026-10-24 so the expectation loop of ADR 0019 passes V1, MIGRATION Task 6) | Free |
| P03b | kappa2 | 0 to 0.5 per month, start 0: inventory term off, inventories untargeted in P2 (prior widened from 0.05 by owner decision) | Free |
| P03c | Price step clip c_max of every good, on the gap terms only (pi^e passes through, ADR 0106; one value for every good, ADR 0543) | 0.3 log points per month; every tick it binds is counted per market (`clip_ticks` in `run_prices`) | Free (numerical) |
| P191 | Wage step clip c_max_wage, on the gap term only (ADR 0106; split from P03c by ADR 0543), `TradeParams::c_max_wage` | 0.1 log points per month; every tick it binds is counted per province (`clip_ticks` in `run_wages`) | Free |
| P03d | Share m of each market's J2 limit that its gain may use, and of each coupled block's stability limit (ADRs 0263, 0267) | 0 to 1, start 0.5: kappa1_cell = min(kappa1, 2 m / J_cell, m L_cell), L_cell the block's limit gain | Free |
| P157 | Block stability tolerance (`block::TOLERANCE`, ADR 0267): a block is stable while its measured radius is at most 1 + this | 2e-3 (not tuned) | Free (numerical) |
| P56 | Storage loss delta_g and money cost k_g per month, goods 0, 1, 2, 5 (ADR 0091), `TradeParams::storage_loss`, `storage_cost` | delta 0 by default (storage off, owner ruling 2026-10-31); approved (`with_storage`) 0.003, 0.0005, 0.001, 0; k 0.009, 0.011, 0.007, 0.0067 (interest 0.0047 included; DESIGN 17, P56) | Literature (weak) |
| P144 | Speculation intensity psi_g, months, `TradeParams::speculation` | 0 by default (storage off); approved (`with_storage`) 10.42, 1.0, 3.571, 5.714 (good 0 by RFC 0485, ADR 0732); derived from a stock-persistence target, psi = lambda s / (zeta (k + delta)), except good 5: 5.714 is the source sheet's 40 (at zeta 0.5) rescaled to zeta 3.5, 40 x 0.5 / 3.5, where the formula at zeta 3.5 gives 5.54 (owner-approved as rescaled; DESIGN 17). The storage order adjusts at lambda = psi zeta (k + delta) / s, 0.075, 0.15, 0.05, 0.067 a month (ADR 0280; good 0 0.144 at the earlier psi 20): derived from psi, no new parameter | Free |
| P145 | Convenience-yield elasticity zeta_g, `TradeParams::convenience` | 1.8, 13, 3.5, 3.5 (DESIGN 17) | Free |
| P146 | Gain g_s of the per-market expectation pi^e_og, `TradeParams::storage_gain` | 0.006 per month (0.004 to 0.65; DESIGN 17) | Free |
| P04 | Mode costs | geo SPEC (direct PPML estimate recorded as a diagnostic, ADR 0022: not identified) | Literature + calibrated |
| P154 | Bulk freight rate: multiplier on the sea cost per tonne-km per class of freight, `TradeParams::bulk_sea` (ADRs 0247, 1289) | 1, 1, 1, 0.017 and 0.017 (classes 3 and 4, the bulk classes since ADR 0408 split fuels into class 4; 0.026 over the old P04c 0.008, rescaled to P04c's 0.0121 by ADR 0269, owner 2026-10-31), on by default (owner ruling 2026-10-30; ADR 0247, As built): the slope s = 2.05e-4 USD per tonne-km (s.e. 7.0e-5) of a least-squares line through the 2000 voyage rates per tonne of class-3 cargoes in UNCTAD's Review of Maritime Transport 2001 (ch. IV, paras. 82 and 96, pp. 51 and 54) and 2002 (ch. VII, pp. 107 to 108), eight routes (iron ore and coal in Capesize bulk carriers, crude and products in tankers) against their sea km on the pack graph (Port Hedland to Rotterdam round the Cape, 19,450 km: no loaded Capesize transited Suez in 2000; no route canal-routed, so no canal fee netted), over P04c; dry-bulk routes alone 0.039 over 0.008, 0.026 over 0.0121. Not fitted to the cross-border share | Literature |
| P155 | Bulk freight rate: multiplier on the listed and minor port fees per class of freight, `TradeParams::bulk_port` (ADRs 0247, 1289) | 1, 1, 1, 0.40 and 0.40 (classes 3 and 4), on by default (as P154): half the line's fixed part F = 6.47 USD/t (s.e. 0.89; one port call at each end) over P04m's listed-port fee of 8; dry-bulk routes alone 0.29. The quoted rates are port to port, so terminal cargo handling is not identified | Literature |
| P05 | Border friction nu per good, ad valorem equivalent (ADRs 0092, 0276) | Calibrated per theta class to ICIO 2000's cross-border share of its goods (ADR 0408, which subsumes ADR 0276's split; `ceteris_calibrate::border`, econ SPEC Calibration), read from the calibration tables into `TradeParams::border_nu`, one value per good (`EconInputs::trade_params`); default (uncalibrated worlds and the fixture) 0.3 for every good, the start of the old prior log-uniform 0.1 to 1.0. Direct PPML estimate recorded as a diagnostic, ADR 0022 (2000 BACI with ICIO domestic flows; value kept, owner 2026-10-24): 0.204 (s.e. 0.035) at the same-fit thetas (11 to 14); about 3.0 for food at the class value 2.62 | Calibrated |
| P158 | Elasticity epsilon of the distance cost D (ADR 0272) | Calibrated: the pooled PPML distance coefficient of the model equals the data's (`ceteris_calibrate::epsilon`, econ SPEC Calibration); 0 without the distance tables | Calibrated |
| P179 | Scale s_c of epsilon per theta class (ADR 0415) | Calibrated to each class's own distance coefficient | Calibrated |
| P43 | Time cost of transit lambda_g, ad valorem per day | manufactures (goods 4 to 6) 0.006 to 0.021, start 0.010 (Hummels and Schaur 2013); food 0.003 to 0.010, start 0.005; primary (goods 0 to 2) 0 to 0.006, start 0.002 | Literature for manufactures; free for food and primary |
| P45 | Expectation gain g of pi^e (ADR 0019), `params::EXPECTATION_GAIN` | 0.013 per month, range 0.005 to 0.030 (RFC 0671, ADR 1207). Cieslak and Povala (2015, RFS 28(10), p. 2865) fit this rule to surveys of expected inflation in the United States and keep 0.987 of the old value a month; values used before them keep 0.974 to 0.995; Markiewicz and Pick (2014, DNB WP 411, Table 2) fit 0.086 a quarter to the US Survey of Professional Forecasters. Was 0.006 (owner decision 2026-10-24, MIGRATION Task 6) in a prior of 0.004 to 0.65, from Poledna et al. (2023), whose firms re-estimate an AR(1) on a growing sample (gain 1/n), to the adaptive heuristic of Anufriev and Hommes (2012), per experimental period. The static digest writes the default as 0.006, so calibrated packs keep theirs | Literature |
| P44 | Route-choice dispersion theta_r (ADR 0017); unused in P2 (ADR 0017 deferred) | 41 to 182, value 111.5: Fan, Lu and Luo (2021, pp. 21 and 23, Table 3; Table 4 p. 28), routing elasticity on China's road network from exporters' port choice and price gaps, 111.5 (s.e. 35.4; bootstrap p10 to p90 103.5 to 127.3), prior = estimate +- 2 s.e. The other route-choice models set it equal to the trade elasticity by assumption: 8 in Allen and Arkolakis (2022, p. 2936) and Fuchs and Wong (2026, pp. 16 and 36), 4 in Ganapati, Wong and Ziv (2024, p. 268; p. 254 fn. 27 names a separate route elasticity as an alternative, not estimated). On the P1 graph the spectral radius at the prior's upper end is 2.96 (coal) to 6.04 (machinery), and radius 0.99 needs theta_r 4,700 to 880,000 (MIGRATION Task 4 report), so no value in the prior passes | Literature |

Data, not parameters: weight per value w_g (BACI 2000), tariffs t (WDI applied rates, CEPII
agreement flags), gateway set (pack).

## Equilibrium nesting

Steady state of T1-T4 with any stable kappa: prices stop moving when every origin sells its
output (D = Q) and every local market clears (and S = S* when kappa2 > 0; with the default
kappa2 = 0 the stock stays where the transient left it). That is the structural-gravity
equilibrium of destination sourcing, computed directly by the GE reference model
(`ceteris-reference`, econ SPEC) on the same kernel. V1: frictionless runs reach it within
1%. H2 per theta class (ADR 0264): a PPML on ln(1 + tariff) of the flows valued at what the
importer pays (value times 1 + t: the kernel carries (1 + t)^-theta on spending, so the origin
value's tariff elasticity is theta + 1), with the model's country-pair kernel net of tariffs as the
cost control, recovers the class's theta within max(2 pair-clustered standard errors, 1% of
theta) (ADRs 0018 and 0092). The distance elasticity of PPML on simulated country-pair flows (the origin value of the
shipped units) is reported against the data's -0.7 to -1.1, not gated: the pooled
coefficient is what epsilon is fitted to (ADR 0272), so it stays a diagnostic. S02:
balanced Sinkhorn on the dense kernel with the equilibrium's origin supplies and destination
expenditures reproduces the sourcing flows (1e-8, reference test), and a Rust run started at the
reference with every crossing lag at 0 stays within 1e-6 of it (`equilibrium_is_a_fixed_point`).

H2 after the nu fit (pre-P3 B2, 2026-10-30; 2000 pack with the B1 econ tables, gateway masses and
home shares, scratch, not installed; `p2_gate.rs`): at nu 2.677, 0.803, 0.400 and 0 (class 3
clamped, ADR 0092), distance -0.509 (s.e. 0.014), **outside** -1.1 to -0.7; per class (theta_c
against the PPML estimate +- 2 pair-clustered s.e.) class 0 2.91 against 2.221 to 2.566, class 1
4.14 against 2.993 to 4.021, class 2 7.68 against 7.231 to 7.998 (pass), class 3 16.91 against
9.686 to 15.086. Before the fit (nu 0.3 for every class) distance was -0.433. With the bulk
freight rate on (ADR 0247; the default since the owner ruling of 2026-10-30) distance is -0.463,
class 3 has a root (nu 0.0078) and passes (15.692 to 17.171). No band was changed; the distance
miss is for the owner (B8).

## Test plan

- Unit: leg factors and tariff wedges; theta per good (`kernel_uses_theta_per_good`) and price
  homogeneity of the shares per good at each good's theta; route-choice factors and hours used per good when the
  network carries them (`kernel_uses_route_taus_when_present`), factors below 1 rejected; kernel low-rank products against dense K on small
  worlds; sourcing against the dense route table and closed-form Eaton-Kortum shares, dispatch
  conservation, unreachable destinations, extreme prices (proptest); selection (ADR 0200): the
  two-country toy's welfare change equals the ACR formula lambda_dd'^(-1/theta)
  (`two_country_welfare_equals_acr`), a higher tau on one link never lowers q_d
  (`raising_tau_never_lowers_the_buyer_price`, proptest), a leg without flow adds no selection
  term (`inactive_leg_has_no_selection_term`); pipeline slots and
  wraparound; origin clearing, rationing classes (`mixed_rationing_matches_definition`: S11 Mixed
  on a hand-computed two-class shortage, equal to Priority without essential consumption), price
  clip, zero-supply floor; expected
  inflation in the rule (`reprice_adds_expected_inflation`), outside the clip
  (`clip_lets_expected_inflation_through`), one clip for every good (ADR 0543,
  `every_good_clips_at_c_max`) and clip counts (`clip_ticks_count_bindings`).
- Stability: the Jury conditions against a toy market run through `Markets`
  (`stability_region_matches_simulation`), the default on the region's kappa2 = 0 edge
  (`default_lies_on_the_untargeted_stock_edge`) and a frictionless market beyond J2 that cycles
  at kappa1 and settles at its capped gain (`capped_gain_settles_a_market_beyond_j2`), in
  `tests/price_rule_stability.rs`. Per-market gain (ADR 0263): the cap
  (`price_gain_caps_at_the_share_of_the_limit`), the gain per cell in the rule
  (`reprice_uses_the_gain_of_each_cell`), E_cell against a finite difference of the orders on
  the calibrated fixture (`own_price_elasticity_matches_finite_difference`, calibrate crate),
  eps_cell (`supply_elasticity_is_the_enterprise_maximum`) and J at the run's eta
  (`gain_per_cell_follows_eta`, econ crate). Per-market inventory gain (ADR 0506): the limit is
  the region's boundary (`kappa2_limit_is_the_region_boundary`) and continuous in kappa1
  (`kappa2_limit_is_continuous_in_kappa1`), the cap (`inventory_gain_caps_at_the_share_of_the_limit`)
  and every stocked cell inside its region at both etas (`inventory_gain_per_cell_stays_inside_the_region`,
  econ crate). Block gain (ADR 0267): the single-market block at given wages is
  the J2 map (`single_market_is_the_j2_map`), a clearing wage absorbs the own price of a
  province's only enterprise (`a_clearing_wage_absorbs_the_own_price`), the wage rule takes the
  larger radius of its two branches (`the_rule_takes_the_larger_radius_of_its_branches`), a pair
  stable alone and unstable coupled is scaled into its margin
  (`coupled_pair_is_scaled_into_its_margin`) and an uncoupled pair keeps its gains
  (`uncoupled_pair_keeps_its_gains`, `ceteris_calibrate::block`); E_ij against a finite
  difference of the orders (`cross_price_elasticity_matches_finite_difference`) and the input
  order shares against the flows (`input_order_shares_match_the_flows`) on the calibrated
  fixture; the measured radius against the Gelfand limit of the map's matrix
  (`block_radius_matches_the_matrix_powers`); the map against the tick, a coupled block of the
  fixture beyond its limit growing in `EconWorld` at the map's radius to within P157, for
  substitution and for input orders, in both modes (`block_map_growth_matches_the_tick`, which
  fails with H = cover + L, with the input costs at this tick's prices and with the map of the
  first build); the written limits and no capped block on the fixture
  (`block_limits_of_the_calibration`), with storage on the map's stored states and the limits at
the export's storage parameters (`block_limits_with_storage_on`; a stored market at given wages
is the Storage loop's 4 x 4 map, `stored_market_is_the_storage_loop`; its revenue follows the
buyers' orders, `stored_revenue_follows_the_buyers_orders`), the refusal of other storage
parameters (`calibrated_start_rejects_other_storage_parameters`,
`data_state_start_refuses_elasticities_of_other_storage_parameters`, econ crate), the check on load (`block_limits_must_be_positive`) and
  the cap continuous in kappa1, P03d and eta (`block_limit_caps_the_gain_continuously`, econ
  crate).
- Storage (ADR 0091; the tests run with storage on, `TradeParams::with_storage`, and the
  default's off switch is checked in `storage_never_sells_below_zero`): orders equal spoilage at a steady state
  (`storage_orders_equal_spoilage_at_steady_state`), the floor (`storage_never_sells_below_zero`),
  the Deaton-Laroque asymmetry on agriculture, a 30% harvest cut for 12 months raising the price
  more than a 30% surplus lowers it (`stockout_raises_price_more_than_surplus_lowers_it`), a 3-month
  30% cut raising it by less than half the flow-clearing price without stock, ln(1 / 0.7) / 0.6
  (`storage_smooths_a_short_cut_below_flow_clearing`), and the 12-month cut drawing the stock below
  half its target while the geometric release at lambda keeps it above zero
  (`cut_draws_the_stock_to_a_pipeline_floor`; ADR 0280: rise 0.356 against fall 0.266, 3-month rise
  0.086 against a bound of 0.297, lowest stock 0.13 of target), a stockout spike below the
  flow-clearing price (`stockout_spike_stays_below_flow_clearing`: fuels at Algeria's E 11.24,
  orders doubled for one tick, peak below ln 2 / E = 0.062; 0.600 under the first rule), a dead
  market not bidding its price up (`stock_without_supply_or_buyers_does_not_bid_the_price_up`),
  the toy market's tangent map equal to the Storage loop's (`partial_adjustment_keeps_the_storage_loop`), conservation with spoilage tallied on the
  fixture world (`storage_conserves_goods_and_money`, econ `p2_properties.rs`: the market
  account loses delta S bit for bit, the ledger's tally of destroyed goods rises by exactly the
  losses, and at pi^e -10 the order is the release delta S - lambda S, above the floor), the refusal of a loss without
  speculation (`storage_loss_without_speculation_is_refused`), the stage 5 state
  with storage (`stage5_state_is_stationary_under_the_stock_rules`, calibrate) and the storage
  loop against the toy market (`stability_with_storage_matches_simulation`). The two last claims
  replace "stocks hit zero only on the cut side" (ADR 0091 Tests, amended 2026-10-31).
- The storage expectation under the money-anchored rule (RFC 0495): two origins of agriculture
  with the same shortfall take the same step from the good-level and nominal terms alone and
  their expectation moves by g_s times it (`anchored_storage_expectation_follows_the_whole_step`,
  `market.rs`); on the fixture with storage on the anchored block map's expectation row is
  (1 - g_s) pi + g_s (x_t+1 - x_t) at every stored cell
  (`anchored_block_expectation_follows_the_whole_step`, calibrate); with good 0's psi at 120 the
  fixture calibrates under the joint scale and its joint scan caps a_o and kappa_b in the
  default mode (`psi_120_calibrates_under_the_joint_scale`, calibrate; ADR 0840, where a_o
  scaled alone left a block with no stable kappa_m); the anchored scale multiplies the whole step
  (`anchored_scale_multiplies_the_whole_step`, calibrate).
- Rational-expectations storage (RFC 0419, ADRs 0540 and 0542), `re_storage`: the Gauss-Hermite
  rule integrates the normal moments (`hermite_integrates_the_normal_moments`); price falls and
  carry-out rises with availability at a slope in [0, 1) (`policy_is_monotone_with_slope_below_one`);
  the relative Euler residual between grid points at most 2e-3 by a 150-node rule, and the
  inequality where nothing is carried (`euler_residual_between_the_grid_points_is_within_the_bound`;
  worst 8.1e-4 at E 0.3, sigma 0.0727); the steady stock rising with sigma and a fixed point
  (`steady_stock_rises_with_the_shock`); interpolation in ln E within 1e-3 of normal supply
  (`table_interpolates_between_elasticities_within_the_bound`; worst 8.0e-4 over E 0.2 to 5); the
  table equal on one thread (`table_is_the_same_on_one_thread`); the carry-out's tangent
  (`carry_has_the_slope_as_tangent`). With the switch: nothing encoded when off
  (`re_storage_off_equals_status_quo`, the goldens unchanged), a world keeping its invariants
  for 36 ticks with Q_bar in its snapshot (`re_storage_runs_and_round_trips`), inputs without
  elasticities refused (`re_storage_refuses_inputs_without_elasticities`); on the toy market the
  steady state kept (`switch_keeps_the_steady_state`), the asymmetry of a 30% cut against a 30%
  surplus over 12 months (`switch_stockout_raises_price_more_than_surplus_lowers_it`),
  conservation with spoilage tallied (`switch_conserves_goods_with_spoilage_tallied`), the
  refusals (`switch_refuses_a_market_it_cannot_hold`), and the tangent map over 1 and 5 ticks
  equal to `M_RE` to 1e-7 for each stored good (`switch_tangent_is_the_storage_loop_under_it`).
- Property: goods and money conservation through T1-T4 under random supply and demand;
  gateway accounts net to zero; prices stay finite.
- Nesting: two-level versus direct kernel on small worlds; sourcing versus balanced Sinkhorn at
  the equilibrium (S02).
- Golden: covered by `tests/golden/p2-econ.txt` (econ SPEC).
- Benchmarks (criterion, `cargo bench -p ceteris-econ`): `source` and `dispatch` on the full pack (7
  traded goods; `source_dispatch` budget 8 ms per tick on the M4 Pro, re-budgeted from 5 ms by the
  owner on 2026-10-26, measured 7.9 ms; 19.2 at rev 226), `clear_reprice` (budget 2 ms; 0.25 ms
with the per-cell gain of ADR 0263, M4 Pro on AC, the B scratch pack, criterion median 2026-10-30),
  `kernel_build` (not per tick; budget 2 s).
  After the stored reciprocals and the log-domain weights (ADRs 0093, 0097; M4 Pro, AC, 98 W, full
  pack from its calibrated steady state, criterion medians, 2026-10-26), with the serial dispatch
  per good: `source_dispatch_parallel` 7.73 to 7.80 ms in three runs and 8.24 ms in one, at the
  8 ms budget; `unit_source_dispatch_parallel` 6.1 to 6.5 ms; a whole tick 35.1 to 35.2 ms in
  three runs and 38.4 ms in a noisy fourth, just over the 35 ms budget; one good's dispatch 4.8
  to 6.1 ms (bimodal by the core it lands on). The gather dispatch by target measured 10.3 to
  10.4 ms and 44.4 to 44.7 ms in the same alternating rounds and was removed (ADR 0097, As
  built). Measured 2026-10-27 in alternating rounds against the fused multi-good pass:
  `source_dispatch_parallel` 7.70 to 7.78 ms with the scatter, 28.3 to 28.7 ms with the fused
  pass, which was not kept.
  Re-measured on the branch head (2026-10-27, AC, 98 W, no other job; two rounds, each a
  separate criterion run): `source_dispatch_parallel` 8.54 and 8.41 ms, which missed the 8 ms
  budget in both runs (5 to 7% over; the earlier runs on 2026-10-26 and 2026-10-27 gave 7.7 to
  7.8 ms); a whole tick 37.3 and 35.5 ms, which missed the 35 ms budget in both runs;
  `unit_source_dispatch_parallel` 6.55 and 6.56 ms.
  Tick speed-up (2026-11-01, no output change: state hash and ledger journal identical over 24
  full-pack ticks on Linux x86 and the M4 Pro). Measured on the M4 Pro in a quiet sim loop
  before it: a tick 39 ms, of which T2b 17.9 (per-good dispatch tasks 10, then 7.3 serial:
  ledger posting 4.8, goods moves 2.5) and E3 8 (the unit dispatch of the price refresh 7).
  Changes: the E3 price refresh runs `arrivals`, the unit dispatch reduced to what the
  delivered prices and lead times read (bit-identical to `dispatch`'s arrivals, tested);
  T2b posts every good's entries in one `Ledger::post_all` after the goods moves, applies the
  chunk sums in parallel over accounts and copies the journal in parallel. Criterion on the
  idle M4 Pro (2026-11-03, two rounds, medians): a tick 46.1 ms before, 41.2 after; consume
  7.8 to 6.0; dispatch 24.3 to 22.6. Tried and dropped: a `trade_legs` that builds its legs in
  parallel (nested inside the per-good tasks, tick 43.7 ms, dispatch 24.8) and a chunked
  parallel dispatch per good (dispatch 27.2 against 24.4 ms). Profile of the per-good region
  (7 goods, 14 threads): its wall time is the slowest good, 11.9 ms, against 71 ms of task
  time, and the serial tail is 6.8 ms; the crossing pass (2.3 to 3.7 ms per good) is the
  largest part of the kernel dispatch.
  T2b goods moves by good (RFC 0287 item 2, ADR 0294; 2026-11-04): each good's goods moves run
  at the end of its own per-good task on its ledger column (`Ledger::take_columns`,
  `GoodColumn`, `Ledger::put_columns`, account chunks in parallel), its pipeline shipments are
  listed and applied by `Pipeline::push_all` with the four slots in parallel, each in good
  then list order. Every quantity and tally sums the same terms in the same order, so the
  `identity` example's state and journal hashes equal `main`'s over 24 full-pack ticks at 1 and
  14 threads. Sim loop with `--timing`, 60 ticks, three alternating rounds on the M4 Pro (load
  10 to 22): dispatch 17.4 to 17.5 ms before, 16.2 to 16.4 after; a tick 40.0 before, 38.8 to
  39.2 after. The serial tail is now the column write-back and `push_all`, 1.2 ms.
  The end_tick income check (RFC 0287 item 3, 2026-11-04) reads `Ledger::tally` of WAGE,
  DIVIDEND and REBATE, kept as they are posted, instead of scanning the whole journal; the
  journal stays one contiguous record. Same alternating rounds: end_tick 3.55 to 3.61 ms before,
  2.67 to 2.69 after; the tick 38.3 to 38.6 before, 37.8 to 38.2 after, within the noise of
  that load.
  `Pipeline::in_flight_all` (RFC 0287 item 4, 2026-11-04) runs the goods in parallel, each by
  `Pipeline::in_flight`, the same sum in the same order; its three calls a tick (T1, T2b, E5)
  stay three, since E5's transit check must read the pipeline itself. Alternating rounds
  against the serial loop, load 17 to 31: the three calls 2.30 to 2.39 ms a tick before, 1.18
  to 1.26 after in three of four rounds (2.52 in a noisy one).
  Pipeline layout (RFC 0319 S1 to S3, ADRs 0332 to 0334; 2026-11-09): the slots are good-major;
  `Pipeline::push_all` is one task per good adding its list in order to its own contiguous run
  of each slot (no bucket sort), and T1 delivers each good from the contiguous run of the due
  slot. `Pipeline::pop_due` and `push_all` each end their per-good task by summing the good's
  in-flight total (storage slots, then buyers, from -0.0), which `in_flight_cached` returns, so
  the separate scan is gone. `Ledger::good_totals` sums the strided columns without the
  transposed copy (`fixed_sum_columns`, the same tree as `fixed_sum`), and the ledger sign and
  Leontief end_tick checks run in parallel reporting the first violation by index. Class A:
  state and journal hashes and every golden unchanged. Timings and the 19.2 table follow in S4.
  T1 and T3's local goods by good (RFC 0287 item 6, 2026-11-04): T1 delivers each traded good
  on its ledger column in parallel (its deliveries in buyer order, then its largest); T3 clears
  each local good on its column in parallel and posts the purchases with `Ledger::post` in
  province then good order, the serial loop's journal order. Same alternating rounds, load 6 to
  8: deliver 1.52 to 1.54 ms before, 1.11 to 1.14 after; clear 1.69 to 1.70 before, 1.36 to
  1.45 after. E2 produce was tried with its SALE, WAGE and PURCHASE transfers posted as one
  block: 4.5 ms before, 4.7 after (the per-chunk sums over every account cost more than the
  serial transfers), so it keeps its transfers; distribute reads balances and is unchanged.
  Crossing weights (RFC 0287 item 8, 2026-11-04): `dispatch` and `arrivals` keep each
  crossing's weight `k carry y_b` from the pass that sums z_a to the pass that shares it out
  (the same product), instead of recomputing it. Same alternating rounds, load 4 to 7: T2b's
  kernel time summed over goods 42.4 to 42.9 ms before, 39.7 to 40.9 after; its slowest good
  10.6 to 11.8 before, 10.1 to 10.2 after. Tried and not kept: the z pass parallel over origin
  gateways inside each good's task (slowest good unchanged, 10.3 to 10.5 ms), and two rows
  interleaved in the z pass (kernel time 41.9 to 42.7 ms, slower).
  E3 PIGL once per province (RFC 0287 item 10, 2026-11-04; econ SPEC demand): the part of a
  pop's PIGL demand that depends only on its country's weights and the buyer prices (category
  indexes, within-category shares, Dtilde(P), B(P) and `scale (Dt / B)^gamma`, `demand::PiglAt`)
  is computed once per province and shared by its pops, with the same operations in the same
  order (`pigl` itself goes through `PiglAt`). Same alternating rounds, load 4 to 8: demand
  5.91 to 5.96 ms before, 5.59 to 5.71 after (of which the price refresh, 4.2, is unchanged).
  The `pow` in E1 labour sits in each enterprise's CES target at each trial wage and is not
  shared; fewer parallel regions was not pursued after items 7 and 9 put allocation and
  posting below the noise.
  E3's price refresh overlaps T1 to E2 (RFC 0287 item 11, 2026-11-04; 19.4, systems with
  disjoint read and write sets run concurrently): it reads only the posted prices, the active
  markets, the kernel and Gamma, which nothing changes between T1 and E3 (T4 reprices), and
  writes the buyer price index and lead, which nothing reads before E3 (E1 reads last tick's
  index). T1 begins it on the thread pool (`EconWorld::start_refresh`) on copies of the prices
  and active markets, into a new index and lead and the traded goods' sourcing scratch; E3
  (`refresh_price_index`) waits for it, helping the pool, and takes its result, the same values
  as computing it there. A refresh begun and not taken (systems run singly) is dropped by the
  next start; a clone of the world waits for it. Alternating rounds against item 10, load 9 to
  14: a tick 35.9 to 36.0 ms before, 33.8 to 34.0 after in three of four rounds (one noisy
  round each); demand 5.9 to 6.1 before, 1.5 after, while deliver (1.3 to 3.0) and labour
  (1.2 to 1.5) slow as they share the cores with it.
  mimalloc (ADR 0297, 2026-11-04) is the global allocator of the `ceteris` binary, the
  `identity` example and, since 2026-12-29, the `flatness` bench, which times what the binary runs; allocation never touches results (identity equal to `main` at 1 and 14
  threads). Alternating rounds against the system allocator: E2's local chain 1.8 to 2.5 ms
  before, 0.6 to 0.8 after, produce 5.6 to 6.2 before, 4.2 to 4.8 after in every round; the tick
  lower in 5 of 6 rounds of a loaded run (44 to 48 ms), by 0.9 to 2.3 ms (median about 1.3).
  The criterion benches keep the system allocator.

## Open questions

- Pre-P3 benchmark (C7, 2026-11-06): the three ADR 0207 cases and the Brexit, distance and
  US-China records are in the econ SPEC, "Pre-P3 benchmark". H2 distance (-0.45) and the Brexit
  magnitudes were tier-2 misses then; the distance cost of ADR 0272 is built and fitted since. Since 2026-12-03 (#560)
  both Brexit cases are in band (hard -1.617%, soft -0.846%, flagship rescore on #802); the
  like-for-like shortfall, untraded services and 2000 exposure (ADR 0550), is P5b's services trade (#158).

- Gateway count and selection rule are an agent default (22.2); the rule is in the econ SPEC
  pack section. As built (Task 17, controller ruling): 600 gateways (286 ports, 171 airports,
  143 land crossings; ADR 0251). Each country's land crossing points, the merged endpoints of its
  cross-border road and rail edges, join its ports and airports as candidates of the k-medoids,
  one count rule for all; a crossing is not a gateway pair of its own, which would have made
  about 2,700 gateways. Every pair of gateways of different countries is a crossing leg: 356,080
  per traded good, beside 265,558 domestic and 20,705 access legs. That count sets the cost of
  `source` and `dispatch` (Benchmarks above). Task 19b tried to prune crossings by contribution
  and kept nothing: within a country pair every crossing's tau is within about 1.3 times the
  best and each live one carries at least 1% of its pair's largest flow, only the 10,710
  crossings to countries without an economy province are exactly negligible (about 0.25 ms), and
  the 5 ms budget needs about 190,000 crossings, which moves Phi_d by 50% to 95%. Owner decision
  (2026-10-26): the budget moves to 8 ms and the gateway count and rule move to the ADR 0092
  rework after the P2 gate. Once the gateway masses (ADR 0092) land with the border friction fit,
  access no longer grows with the number of gateway pairs and the count can be set for speed.
  Measured without the masses (ADR 0097, As built, 2026-10-27): 300 gateways by the same rule
  halve parallel source and dispatch (4.7 against 9.7 ms, cold, unit spending) but move ln Phi_d
  by medians of 0.03 to 2.0 by good, and the 300 pack does not calibrate (100 passes), so H2 was
  not run there; at 600 H2 distance is -0.744 (-0.753 before ADR 0251). No count is proposed before the masses land.
  With the masses and the nu fit (2026-10-30, ADR 0097): the 300 pack fits nu but its calibration
  fails in pass 3's Sinkhorn (100,000 sweeps, residual 4.2e-5); no count is proposed.
- Expectations are adaptive only (S04); sourcing uses posted prices (naive). Each currency area has its own pi^e,
  every float at the one gain P45; the gain of the freely falling class, 0.17 a month (ADR 1208), holds
  while prices have risen by P325 in a year (ADR 1232; `specs/money/SPEC.md`, Expectations; ADRs 0484 to 0487).
  Heuristic switching (12.2, P19) stays out of 1.0 unless an ablation shows an out-of-sample
  gain (ADR 0488).
- Freight capacity and endogenous freight rates (8.4) are after 1.0 (ADR 0180).
- Storage parameters (ADR 0091, DESIGN 17 P56, P144 to P146) are weakly sourced: delta_g and the
  physical part of k_g rest on 1995 and 2017 extension rates, post-2008 tank and warehouse rents
  and judgement for fuels and coal (no 2000-dated storage rates were found); psi_g is derived from
  a stock-persistence target, not estimated; zeta_g of goods 2 and 5 is the owner's choice between
  two routes that differ tenfold; g_s is judgement. P9 refits them to commodity price and stock
  dynamics (FAO, EIA, LME).
- Inventories of food, light manufacturing and machinery (goods 3, 4, 6) are untargeted in P2
  (kappa2 = 0): stocks keep what a transient leaves (4.7 to 47 times target cover on the fixture
  after 1,200 ticks from the data state, before ADR 0091). Revisit with expectations (12.2), which
  can make an inventory target stable, or with P9 calibration. Goods 0, 1, 2 and 5 target their
  stock through competitive storage (ADR 0091) where it is on; it is off by default (owner ruling
  2026-10-31), so in the default all seven traded goods are untargeted. The approved values with
  g_s 0.006 pass the stability checks and V1 at 6,000 ticks on the fixture; on the 2000 pack,
  under ADR 0280's order, the default mode passes V1 and the frictionless mode misses it (seed 20,
  Switzerland's good-1 cells; the data state, France's province 1094; ADR 0280 As built). Turning
  it on is open (Storage loop).
