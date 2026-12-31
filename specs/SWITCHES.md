# Switch register

ADR: 0354 (law 9b), 0784, 0785 (RFC 0508)
Reviewed: P5a gate, 2026-12-27, main 89cc7ee3 (#213)

Every setting a run can change that turns a mechanism on or off or picks between model
variants. At each phase gate every switch that is off by default becomes the default (a named
golden move), gets a dated issue, or is deleted (ADR 0354); this table is that review, kept
current between gates.

The first three columns are generated from the code by `cargo run -p ceteris-rows -- switches`,
which reads the switch surfaces listed in `tools/rows/src/switches.rs`: the fields of
`EconParams`, `TradeParams` and `TransportParams` whose type is `bool`, an `Option` or an enum,
or whose doc names a Section 17.2 code; the section targets of `crates/ceteris-econ/src/sections.rs`;
and the export's `StorageMode`. A new switch on any of them fails `ceteris-rows check` on every
PR until its row is ruled. The other columns are the review:

- **dated**: off by default, with an open issue that owns the default-or-delete decision, in a
  phase milestone with a due date (Due: the milestone's code and date). Its gate reviews it again.
- **delete**: to be deleted by the dated issue.
- **on**: on by default (the switch became the default); its off position is the status quo
  that switch-off tests reproduce.
- **instrument**: a nesting or attribution tool that a CI run exercises and that is never meant
  to be the default (the P3 review, #1095); Notes names the run.

Kernels with no run path have no switch yet and are counted under wire-or-park (ADR 0353), 10
against the cap of three at 2026-12-21 (ADR 0783; population wired by #729) and 6 since the switches of fiscal (#1651),
migration (#730), settlement (#732) and energy policy (#629), 5 since the labour segments (#733), 4 since firm entry and exit (#535), 3 since the state cells (#629), and 2 since structural change was taken out (RFC 0692, #536): the section whose test in
`crates/ceteris-calibrate/tests/section_switches.rs` is ignored (disease, #731) and the parked
kernel (route choice #235). A section gets its row
here when its switch lands. Run-start and
diagnostic flags (`--data-state`, `--from-equilibrium`, `--perturb`, `--inject-halt`,
`--timing`), solver options and free parameters at a start value (P03b `kappa2`) are not
switches (#1095).

| Switch | Defined in | Default | ADR | Ruling | Issue | Due | Notes |
|---|---|---|---|---|---|---|---|
| `calibrate.storage` | `crates/ceteris-calibrate/src/lib.rs` | `Off` | ADRs 0091 and 0542 | dated | #1138 | P9 2027-03-31 | P56 and P144 competitive storage (`On`, `TradeParams::with_storage`) and the RE switch (`Re`), from `calibrate --storage` or `--re-storage`; the default waits on the P9 holdout fit (ADR 0091) |
| `econ.clearing_prices` | `crates/ceteris-econ/src/params.rs` | `false` | ADRs 1109 to 1112 | instrument | - | - | S01's Walrasian option, a 17.2 alternative picked by the tick-0 switch edit `econ.price_formation`; the tests of `world/tests/rfc0465.rs` and the report `clearing_report` run it (#207) |
| `econ.critical_inputs` | `crates/ceteris-econ/src/params.rs` | `false` | ADRs 0576 to 0580 | dated | #1025 | P9 2027-03-31 | S24; becomes the default once ADR 0580's criteria pass on the full pack |
| `econ.drift` | `crates/ceteris-econ/src/params.rs` | `true` | ADR 0103 | on | - | - | S23; `run --no-drift` turns it off for steady-state tests |
| `econ.fixed_prices` | `crates/ceteris-econ/src/params.rs` | `false` | ADR 0911 | instrument | - | - | The fixprice nesting with demand-led output, picked by the tick-0 switch edit `econ.fixed_prices`; the edit test `fixed_prices_hold_every_price_wage_and_expectation_for_120_ticks` runs it, and the Z19 Leontief test in `zoo_statics.rs` once it has a steady state (#1691) |
| `econ.frictionless` | `crates/ceteris-econ/src/params.rs` | `false` | ADRs 0022 and 0583 | instrument | - | - | V1 and H1 nesting: `benchmark::world` turns it on, so the pack-ci benchmark and the nightly p3-reference steps run it (#1095) |
| `econ.rationing` | `crates/ceteris-econ/src/params.rs` | `Rationing::Priority` | ADRs 0020 and 0821 | instrument | - | - | S11 `Proportional` and `Mixed`, a 17.2 alternative picked by the tick-0 switch edit `econ.rationing`; the scenario-cli test `a_tick_zero_switch_edit_picks_a_section_17_2_alternative` runs it (#1139) |
| `econ.technology` | `crates/ceteris-econ/src/params.rs` | `Technology::PuttyClay` | ADRs 0020 and 0821 | instrument | - | - | S09 `FixedLeontief`, a 17.2 alternative picked by the tick-0 switch edit `econ.technology`; the edit test `model_alternatives_are_tick_zero_switches` runs it (#1139) |
| `econ.transfers` | `crates/ceteris-econ/src/params.rs` | `Transfers::FixedShares` | ADRs 0100 and 0822 | dated | #225 | P9 2027-03-31 | S22 `ObservedPath` (lab profile), reached through replay from the P9 hindcast with replay on; `Off` serves inputs without transfers and is out of scope (#1139) |
| `section.anchored_expectations` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1281 | dated | #2062 | P5b 2027-02-12 | People expect their central bank's target in part; needs `section.monetary`; the default waits for the P5a verdict, whose lines it moves |
| `section.banks` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0367 to 0369, 1019 to 1023, 1028, 1029, 1040 to 1043, 1045 to 1047 and 1051 to 1053 | dated | #575 | P5b 2027-02-12 | Each country's banks from the pack's `econ_banks`, which a later pack build adds; not a default before the contagion loop |
| `section.capital` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0204, 0617 and 0618 | dated | #214 | P5a 2027-01-29 | Shortcuts #1186; a golden for the switched-on configuration #1455 |
| `section.catch_up` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1246 to 1249 | dated | #220 | P8 2027-03-05 | Poorer countries gain on the United States by how far they are behind and how well schooled they are; needs the pack's `econ_catch_up`, and `section.consumption` for more than 15 years; the default waits for the test of growth from 2000 to 2010 |
| `section.chokepoints` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1219 to 1222 | dated | #2076 | P8 2027-03-05 | Canals and straits close by chance and open again; the default waits for the Suez test of RFC 0679 on the first full pack built after ADR 1218 |
| `section.consumption` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0709, 1122 and 1123 | dated | #1346 | P9 2027-03-31 | The default once P37 is calibrated and w* and the initial balances come from one pack series (RFC 0480) |
| `section.contract_shares` | `crates/ceteris-econ/src/sections.rs` | `on` | ADRs 1196 to 1198 | on | - | - | A scarce local good is shared by what each enterprise used at the opening, and what they go without counts as unfilled orders; its value 0 switches it off |
| `section.currencies` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0525 to 0527 | dated | #213 | P5a 2027-01-29 | Wired by #734; a golden for the switched-on configuration #1455 |
| `section.dear_money` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1161 to 1164 | dated | #2062 | P5b 2027-02-12 | Households buy less while their bank's rate is above its neutral one; needs `section.consumption` and `section.monetary`; on in the rate-shock gate with banks; becomes part of `section.consumption` after the P5a verdict (RFC 0653) |
| `section.energy_policy` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0278, 0417, 0418, 0999 to 1003 and 1013 | dated | #949 | P4 2027-01-29 | The fiscal system with the fuel taxes of 2000 from the pack's `econ_energy_wedges`, which the next pack build adds; in place of `section.fiscal`, goes on last; `energy_tax` edits change a tax (ADR 1013) |
| `section.entry_exit` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0202, 1024 to 1027, 1055 to 1057 and 1199 | dated | #1907 | P5b 2027-02-12 | Firms enter and leave each enterprise every quarter; reads the banks' bad loans with `section.banks` on; fewer start where the real cost of capital rises; the default at an approval of the goldens after the P5a verdict (RFC 0668) |
| `section.epidemics` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1200 to 1204 and 1264 to 1266 | dated | #2076 | P8 2027-03-05 | New diseases break out by chance and spread; needs `section.population`, and becomes the default with it |
| `section.export_prices` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1103 to 1105 | dated | #1907 | P5b 2027-02-12 | Needs `section.currencies`, excludes S12; exporters post prices in dollars or euros and change 9% of them a month; not in the rate-shock gate or a default before inflation in calm runs is as steady as in the data |
| `section.fading_transfers` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1258 | dated | #1987 | P8 2027-03-05 | The transfers of 2000 fade with P334; the default waits for the P5a verdict, whose lines it moves |
| `section.fiscal` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0417, 0418, 0884, 0974 to 0976 and 1014 to 1018 | dated | #949 | P4 2027-01-29 | Government accounts, taxes, spending and governments' own purchases from the pack's fiscal tables, which the next pack build adds; the 2000 debt follows with #1657; goes on last (#1651) |
| `section.fuel_saving` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1259 | dated | #221 | P8 2027-03-05 | Firms and households burn less fuel for the same work as their country grows; needs a pack whose goods have the fuels; the default waits for the test of emissions from 2000 to 2010 on the full pack |
| `section.full_cost` | `crates/ceteris-econ/src/sections.rs` | `on` | ADRs 1106, 1107, 1130, 1193, 1195 and 1196 | on | - | - | A market with more orders than goods asks at least what its orders cost to make; off with `trade.anchor`; its value 0 switches it off |
| `section.fx` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0403 to 0407 and 0527 | dated | #213 | P5a 2027-01-29 | Needs `section.currencies` |
| `section.growth` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1227 to 1230 | dated | #220 | P8 2027-03-05 | What a worker can make rises by 1.85% a year everywhere; the default waits for the catch-up of poorer countries and the test of growth from 2000 to 2010 |
| `section.housing` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1069 to 1072 | dated | #217 | P5b 2027-02-12 | House prices and home building by province; needs `section.investment_rule`; mortgages with `section.banks` on (ADRs 1073 to 1076) |
| `section.iceberg_paths` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0279, 0779 and 0839 | dated | #1483 | P9 2027-03-31 | The run surface of `transport.path_choice`: refused unless the calibration was solved on least-iceberg legs (RFC 0530); ablation, then the default with P04d or deletion |
| `section.investment_rule` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0694, 0696 and 1194 | dated | #214 | P5a 2027-01-29 | Needs `section.capital`; its shortcuts wait on #1328 and #1329 (ADR 0696) |
| `section.lending_limits` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1182 to 1185 | dated | #2062 | P5b 2027-02-12 | Governments limit mortgages by themselves; needs `section.banks` and `section.housing`; becomes part of `section.housing` after the P5b verdict (RFC 0660) |
| `section.lent_deficits` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1277 | dated | #2062 | P5b 2027-02-12 | Lenders abroad pay for the deficits of a country that pegs; needs `section.currencies`; the default waits for the P5a verdict, whose lines it moves |
| `section.local_refill` | `crates/ceteris-econ/src/sections.rs` | `on` | ADRs 1049, 1086, 1087 and 1196 | on | - | - | Enterprises refill their stock of local goods over months, not in one; its value 0 switches it off |
| `section.markdowns` | `crates/ceteris-econ/src/sections.rs` | `on` | ADRs 1030, 1031, 1205 and 1211 | on | - | - | Sellers with far more stock than they need cut its price until it clears, and its makers stop; its value 0 switches it off |
| `section.migration` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0417, 0418 and 0989 to 0993 | dated | #949 | P4 2027-01-29 | Moves inside and between countries from the pack's `econ_migrants`, which the next pack build adds; needs `section.population`; movers change the labour force where they leave and arrive (ADR 1004) (#730) |
| `section.monetary` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0176, 0417 and 0418 | dated | #213 | P5a 2027-01-29 | One bank per country from the pack; the HLW update stays off (#1314) |
| `section.moving_parity` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1257 | dated | #1987 | P8 2027-03-05 | A currency goes back to the average of its own past real rates; needs `section.currencies`; the default waits for the P5a verdict, whose lines it moves |
| `section.oil_market` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1290 | dated | #2031 | P8 2027-03-05 | The world's market sets the price of oil and fields answer it slowly; needs a pack whose goods have oil; the default waits for the P5a verdict, whose lines it moves, and for the runs to 2150 with it on |
| `section.output_target` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1093, 1094, 1151 to 1153, 1159, 1160 and 1178 | dated | #1904 | P9 2027-03-31 | Enterprises hire for no more than they expect to sell, and local goods are paid for when sold; not a default before the wage speed P39 is fitted: with draws above 0.05 a month, which its sources do not support, some members swing on their own over decades (RFC 0658, #1904). It moves every golden with sticky prices |
| `section.outside_option` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1186 to 1188 | dated | #1907 | P5b 2027-02-12 | The floor of the wage moves with what work pays in the country; the default at the next approval of the goldens, together with the reference's floor (RFC 0661) |
| `section.own_rates` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1272 | dated | #2004 | P8 2027-03-05 | A pegged bank sets part of its rate itself; needs `section.monetary`; the default waits for the P5a verdict, whose lines it moves |
| `section.pay_growth` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1275 | dated | #2062 | P5b 2027-02-12 | Pay rises with the gains that people are used to and with what they make more; the default waits for the P5a verdict, whose lines it moves |
| `section.payouts` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1137 to 1139 | dated | #575 | P5b 2027-02-12 | Enterprises change what they pay out slowly and repay their loans with the rest; needs `section.banks`; on in the rate-shock gate with banks; a default with the banks |
| `section.peg_spells` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1279 | dated | #2018 | P9 2027-03-31 | Pegs end by chance and begin again; needs `section.monetary`; not in the run of every part or a default before the speed of wages and of hiring is fitted (P39, P41) |
| `section.population` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0417, 0418, 0716 to 0721, 1004 to 1006 and 1011 | dated | #949 | P4 2027-01-29 | Cohorts, mortality, fertility and education progression from the pack, each province at its country's rows (#729, #1653); labour force, demand per person and transfers follow the cohorts (RFC 0583), and money the output they add (RFC 0585); the default waits on the life-table kernel |
| `section.re_storage` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0541 and 0542 | dated | #1138 | P9 2027-03-31 | The run surface of `trade.re_storage`: refused unless the calibration was solved under it (RFC 0419) |
| `section.risk_appetite` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1090 to 1092 | dated | #217 | P5b 2027-02-12 | One price of risk for every country; needs `section.investment_rule`; not a default before crisis frequencies are nearer the record |
| `section.sector_growth` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 1252 to 1256 | dated | #221 | P8 2027-03-05 | What a worker makes grows fastest on farms and slowest in services; the default waits for the sector shares of 2010 on the full pack |
| `section.sector_switching` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0519, 0520, 0523, 0524, 1009, 1010, 1267, 1268 and 1270 | dated | #1785 | P4 2027-01-29 | Workers belong to a sector and move between those of their province on expected wages and the chance of a job; needs no table; excludes `frictionless` |
| `section.settlement` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0417, 0418, 0701 to 0704 and 0994 to 0998 | dated | #949 | P4 2027-01-29 | Rural, town and city persons from the pack's `econ_settlement`, which the next pack build adds; needs `section.migration`; no system reads the classes yet (#2047) |
| `section.skills` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0519 to 0522, 1007 and 1008 | dated | #1785 | P4 2027-01-29 | Tertiary workers and the rest at wages of their own, from `econ_skill_premium` and `econ_sector_skill`, which a later pack build adds |
| `section.slow_farms` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1274 | dated | #2062 | P5b 2027-02-12 | Farms change their hiring no faster than land goes in and out of crops; the default waits for the P5a verdict, whose lines it moves |
| `section.slow_layoffs` | `crates/ceteris-econ/src/sections.rs` | `off` | ADR 1280 | dated | #2062 | P5b 2027-02-12 | No enterprise lets more of its workers go in a month than left in the worst month of the record; the default waits for the P5a verdict, whose lines it moves |
| `section.state_cells` | `crates/ceteris-econ/src/sections.rs` | `off` | ADRs 0278, 0417, 0418 and 1215 to 1217 | dated | #949 | P4 2027-01-29 | The state's part of the profits of oil, gas and power, from the pack's `econ_state_share`, which a later pack build adds; goes on before `section.fiscal` or `section.energy_policy` |
| `trade.anchor` | `crates/ceteris-trade/src/params.rs` | `None` | ADRs 0338, 0343 and 0571 | instrument | - | - | The E1 rule and the E3 package, `run --price-anchor e1` or `e3`; no longer planned as the default (ADR 1133), kept to compare price rules; `price_anchor_cli.rs` runs both |
| `trade.re_storage` | `crates/ceteris-trade/src/params.rs` | `None` | ADRs 0111, 0541 and 0542 | dated | #1138 | P9 2027-03-31 | Set from a calibration solved under `calibrate.storage` `Re`; the report-only pack-ci re-storage job runs it |
| `trade.rho` | `crates/ceteris-trade/src/params.rs` | `vec![1.0; N_CLASSES]` | ADRs 0590, 0638 and 0639 | dated | #1295 | P5b 2027-02-12 | S12; off is rho = 1 for every class; the default needs ADR 0590's test and the nesting of ADR 0668 |
| `transport.path_choice` | `crates/ceteris-geo/src/graph.rs` | `PathChoice::Freight` | ADRs 0279, 0779 and 0839 | dated | #1483 | P9 2027-03-31 | `Iceberg`, least-iceberg legs: a run takes it from a calibration under `--iceberg-paths` with `section.iceberg_paths` (RFC 0530); the ablation, then the default with P04d or deletion |
