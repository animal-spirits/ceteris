# Toy zoo batch 1 status (W2) and literature baseline inventory (W4), 11 November 2026

Follows `reports/toy-models-and-literature-baseline-2026-11-11.md` (sections 2, 3.1, 4). Status as of
this PR; the inventory is a code scan (field names and ADR references), not a run.

## 1. W2: batch 1 status

Simulator tier needs a steady state to compare against. `ToyWorld` carries none (`steady: None`);
a 2-country 2-good toy started from its data state settles within about 1% of prices 1 and
drifts slowly after 120 ticks, so a before/after comparison on it is good to a few percent at
best. Comparative-statics toys (Z2, Z3, Z5, Z6, Z7, Z19, Z20) therefore need a toy steady-state
calibration (stages 1 to 5 on `ToyWorld`) first. That is the larger half of W2 and is not in this PR.

| Toy | Status | Note |
|---|---|---|
| Z35 Lotka | done, passes | `crates/ceteris-econ/tests/zoo_pop.rs`; growth within 0.003/yr, band shares within 0.01 |
| Z36 momentum | done, finding | simulator momentum 1.158 at 150 y against 1.238 analytic (6.4% low, pass number 2%); test ignored until explained. The cohort model's growth at replacement fertility is -0.0003/yr (rounding, mixed residence), so a 600-year read decays to 1.012. Horizon change was made after seeing results and is recorded in the test |
| Z2, Z3, Z5, Z6, Z7, Z19, Z20 | waits on toy steady state | as above |
| Z10 Lerner | not expressible | `Wedges` has import tariffs and NTBs only, no export tax |
| Z17 quantity theory | not expressible | no edit target that scales the money stock |
| Z13 Hume, Z11 cobweb, Z14 beer game | open | Z13 needs money held fixed across two countries (E3/B1 spike); Z11 overlaps `p2_price_rule_sweep`; Z14 needs the self-input chain (T3) |

Sea legs and storables are not added: no listed toy needs them yet.

## 2. W4: reconciliation inventory

Classes: **exists** (a parameter or switch reverts it on the default code path), **addable** (code
exists for the literature form or it is one branch, default path untouched), **build-time** (set
when the pack or calibration is built, not at run), **not revertible**, **unchecked** (no ADR
reference found in code; needs a read of the spec).

| ADR | Reconciliation | Class | Evidence / note |
|---|---|---|---|
| 0274 | per-class thetas | exists | `TradeParams.theta`, `theta_class`, `theta_scale`; all-4 is a data change |
| 0092 | fitted border nu | exists | `TradeParams.border_nu`, edit `trade.border_nu.<g>` (0 reverts); calibration reads it |
| 0272 | log-distance friction | unchecked | no ADR reference in crates |
| 0200 | EK-index buyer price | unchecked | used in `world.rs`, `inputs.rs`; no switch seen |
| 0247 | bulk rate | exists (probable) | `bulk_rate()` is an Option on `bulk_sea`, `bulk_port`; confirm zero classes turns it off |
| 0263, 0267 | per-market and block caps | addable | only `c_max`, `c_max_storable` are parameters; caps are in code |
| 0338 | money anchor | exists | `TradeParams.anchor: Option<PriceAnchor>`, None = aggregate rule bit for bit |
| 0340 | bounded gap | unchecked | `market.rs`, `p5_price_anchor.rs`; no switch seen |
| 0343, 0344 | chained index, pay on sales, credit line | exists | one switch, `TradeParams.e3` (off by default) |
| 0106 | widths | unchecked | `c_max` is a value, not a switch |
| 0256, 0270, 0281 | oil technology, extraction column, rents to VA | build-time | pack ICIO build (`ceteris-pack` icio); fixture and toys unaffected |
| 0266 | input-capped employment | addable | in `world.rs`/`systems.rs`, no switch |
| 0094 | country weight inversion | not revertible | needed to calibrate at all (report 3.1) |
| 0112 | loss write-off | exists | `EconParams.write_off_months = INFINITY` |
| 0100, 0308 | transfers and RAS | exists / build-time | `Transfers::Off`; RAS in `ceteris-calibrate` balance, build-time. The r_g rescale was removed, not revertible without old code |
| 0280 | storage partial adjustment | exists (probable) | `storage_gain`; confirm 1 gives the ADR 0091 form |
| 0109 | admission caps | addable | `admission.rs`, no switch seen |

Counts: 6 exists plus 2 probable, 3 build-time, 4 addable, 4 unchecked, 2 not revertible
(0094, the r_g rescale). Not covered: the other of the 41 audited alterations of 30 October
(this table follows the 3.1 list only), and ADRs after 0344.

Next for W5: read the four unchecked specs; confirm the two probables with a one-line test each;
decide with Antonio (open question 1 of the baseline report) whether the four addable switches
need an RFC or an issue (research-only, off by default, citing the ADR: an issue, per his
11-11 ruling).

## 3. Update, 30 November 2026 (#474, on main fd331cb)

**Toy steady state.** A `ToyWorld` now calibrates like a pack: export with `write_inputs`, solve
stages 1 to 5 with `steady::calibrate`, write and load the tables. The one code change is
`TradeParams::for_goods`, which maps the default per-good values onto a toy's goods table, so the
calibration digest and the steady-state check accept the toy (the identity for the P2 goods).
Calibrated toys are stationary at the benchmark harness's bound (1e-6 over the last 50 ticks).

**Batch 1, comparative statics** (`crates/ceteris-calibrate/tests/zoo_statics.rs`; pass numbers
fixed before the first run: 2% at a 1% shock, 10% at a 10% shock):

| Toy | Result | Miss at x1.01 | Miss at x1.1 |
|---|---|---|---|
| Z2 Armington, ACR | passes | 0.000 (both countries) | 0.0001 |
| Z5 roundabout, a = 0.3, ACR x 1/(1 - a) | passes | 0.0001 | 0.0003 |
| Z20 Hulten, value-added share | passes | 0.0004 | 0.0040 |

Finding on the way: the first Z2 run, at the builder's million people per province, missed at
x1.01 by 1.7% and 3.0%. Incomes are held in money minor units, 1.7e-6 of a toy income of 60 a
month, which is 1.7% of a 1% shock's welfare change. Z2 and Z5 now run at a billion people per
province; the pass numbers did not change. A toy graded on welfare changes below about 1e-4
needs that scale.

Still open in W2: Z3 and Z6 (each needs its own toy and estimator), Z7 (needs a transfer edit
target), Z19 (needs fixed prices and an exogenous final demand edit target; neither exists, so
it joins Z10 and Z17 as not expressible for now), Z11, Z13, Z14 as in section 1.

**The four unchecked ADRs**, read against their RFCs and the code:

| ADR | Reconciliation | Class | Evidence |
|---|---|---|---|
| 0272 | log-distance friction | exists | `Network::pair_distance` None gives D = 1 on every crossing (`kernel.rs`); epsilon 0 does the same |
| 0200 | EK-index buyer price | addable | Gamma is a data constant per cell (`ProvinceData::gamma`), so q = Gamma P equals the literature's 1 / alpha at the base point only; the literature form needs one branch recomputing Gamma each tick |
| 0340 | bounded gap | exists | used only in `Markets::reprice_anchored`; `TradeParams.anchor` None runs the aggregate rule (as ADR 0338) |
| 0106 | widths, clip on the gap | exists (partly) | `c_max_storable = c_max` reverts the width; the gap-only clip equals the designed clip while pi^e is 0 (P45 gain 0), not otherwise |

Counts after this update: 9 exists plus 2 probable, 3 build-time, 5 addable, 2 not revertible.

## 4. Update, 11 December 2026 (#474, on main 49a3459)

**Z11 cobweb** (`crates/ceteris-trade/tests/zoo_cobweb.rs`): one origin market through
`Markets::clear` and `Markets::reprice` as built, output set from the price posted the tick before
(eta 1), kappa2 0. Near the steady state the rule has the one root 1 - kappa1 J, J = E + eps (J2
of ADR 0263 at eta 1); at kappa1 = 1 / E the root is -eps / E, Ezekiel's theorem.

| Case (E 2) | Root | Result |
|---|---|---|
| kappa1 1 / E, eps 1.6 (slope ratio 0.8) | -0.8 | converges, sign alternates |
| kappa1 1 / E, eps 2.5 (slope ratio 1.25) | -1.25 | diverges |
| kappa1 J = 1.9 | -0.9 | converges |
| kappa1 J = 2.1 | -1.1 | diverges |
| kappa1 J = 0.5 | 0.5 | converges monotonically |

Every per-tick ratio over the first 20 ticks is within 1e-6 of the root. The first run failed
both pass numbers for a reason in the test, not the model: they sat below the resolution of a
price near 1 (about 2e-16 in log price). The amended checks add that resolution as an absolute
floor and are recorded in the file with the old values.

**Z3 gravity** (`crates/ceteris-calibrate/tests/zoo_statics.rs`): six countries of one province
on a line, every two gateways of different countries joined (`ToyWorld::all_crossings`, new),
freight 1 USD per tonne-km, the ADR 0272 dark cost on at epsilon 1 (d_0 200 km), calibrated and
run frictionless like the other toys. PPML of the run's country-pair values (international pairs,
exporter and importer effects) on the log route cost, recomputed from the legs as the CES
aggregate over gateway paths, and on the log relative distance:

| Good | theta | Estimated theta | Estimated epsilon (true 1) |
|---|---|---|---|
| 0 | 7.68 | 7.680000 (miss 3e-10) | 1.000000 (5e-10) |
| 1 | 16.91 | 16.910000 (miss 2e-15) | 1.000000 (8e-15) |

Pass number 1e-3, fixed before the first run. The run's flows are exactly the kernel's gravity,
so the estimator and the H2 machinery recover both elasticities.

Observation from reading the code, not yet run: the kernel raises each path to -theta_g times
P150 (`theta_scale`), while the dark cost's exponent is epsilon / theta_g without P150
(`PairDistance::factor`), so at a theta scale other than 1 the trade elasticity to distance is
epsilon times the scale, where RFC 0272 says it does not scale with theta. The calibration
refuses a toy built at scale 1.4, so the zoo cannot show it; filed as #1151 and fixed in the
kernel by #1154.

Still open in W2: Z6 (needs its own toy and a fixed-factor return), Z7 (needs a transfer edit
target), Z13, Z14.

## 5. Update, 11 December 2026 (#474, on main efb2ec1)

**Z6 specific factors** (`crates/ceteris-calibrate/tests/zoo_statics.rs`): two countries of one
province, three goods with no intermediate use, so each enterprise is labour plus its own fixed
capital and the province's labour moves between them at one wage (Jones 1971). Country 1 puts
an ad valorem tariff on its imports from country 0; the test reads country 1's prices, wage and
each sector's profit from the run, and predicts the return to the fixed factor from the base labour
share s_L: r^ = p^ + s_L / (1 - s_L) (p^ - w^).

| Tariff | Good | p^ | w^ | r^ | Jones | Miss (of the largest move) |
|---|---|---|---|---|---|---|
| +0.01 | 0 | 2.4574e-3 | 2.5415e-3 | 2.3546e-3 | 2.3546e-3 | 4.6e-6 |
| +0.01 | 1 | 2.5705e-3 | 2.5415e-3 | 2.6059e-3 | 2.6059e-3 | 1.8e-6 |
| +0.01 | 2 | 2.5966e-3 | 2.5415e-3 | 2.6639e-3 | 2.6639e-3 | 1.5e-6 |
| +0.10 | 0 | 2.3787e-2 | 2.4367e-2 | 2.3077e-2 | 2.3077e-2 | 3.3e-6 |
| +0.10 | 1 | 2.4602e-2 | 2.4367e-2 | 2.4889e-2 | 2.4889e-2 | 4.8e-7 |
| +0.10 | 2 | 2.4713e-2 | 2.4367e-2 | 2.5135e-2 | 2.5135e-2 | 9.0e-7 |

Pass numbers SMALL 0.02 and LARGE 0.10 of the largest predicted move, the ones Z2 and Z5 use,
fixed before the first run. The wage change lies strictly between the price changes, and the
fixed factor in the sector whose price rose most gains more than any price rose while the one in
the sector whose price rose least gains less: the magnification effect holds at both sizes.

**Z7 transfer problem** (same file; Keynes 1929, Ohlin 1929; Dekle, Eaton and Kortum 2008): two
countries of one province and three goods, country 0 receiving a transfer of r of its income from
country 1 (ADR 0100's `countries.transfer`), calibrated to that steady state. The transfer is then
set to 0 and the run read at its last tick; the reference model solves the same calibration with
and without the transfer. Graded on the change in the log of country 0's wage over country 1's.

| Transfer r | Simulated | Reference | Miss (relative) |
|---|---|---|---|
| 0.01 | -5.16514e-2 | -5.16514e-2 | 1.1e-7 |
| 0.10 | -2.69320e-1 | -2.69320e-1 | 4.3e-8 |

Pass numbers SMALL 0.02 and LARGE 0.10, relative, fixed before the first run, and both changes
negative: removing the transfer lowers the former recipient's relative wage, the orthodox sign
with home bias. The size (about five times r at 1%, under three times at 10%) comes from the
toy's local good and trade costs keeping most spending at home; the reference model gives the
same number.

Still open in W2: Z13 (needs the anchored-money package) and Z14 (needs a supply chain to carry
the bullwhip).
