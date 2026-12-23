# RFC 0553. Edit targets for an export tax, a money-stock scale and fixed-price final demand

Status: accepted
Date: 2026-12-22
Design sections: 8.2, 8.5, 9.6, 14.2; `specs/trade/SPEC.md` (Equations, Payments, Money-anchored rule); `specs/money/SPEC.md` (fiscal state, Invariants); `specs/econ/SPEC.md` (Equilibrium nesting); amends ADRs 0361, 0627, 0870 and 0873
Release: 1.0, P5a (#1650, from #1225)
Research: [Edit targets for Z10, Z17 and Z19](../docs/research/toy-edit-targets-2026-12-22.md)

## Summary

Three toys of the zoo have no edit target for their shock (`reports/toy-zoo-batch1-and-baseline-inventory-2026-11-11.md`,
sections 1 and 3). Z10 Lerner symmetry needs an export tax: `Wedges` holds import tariffs and
non-tariff barriers only (ADR 0337), and an export tax is also a policy lever the CLI lacks. Z17
quantity-theory neutrality needs a scale on the money stock, and the anchored price rule (ADR 0338)
must see it as a change in M against an unchanged M0. Z19 the Leontief multiplier needs fixed
prices and an exogenous final demand; the study found that holding prices is not enough, since
E1's labour targets are set by the value-added price against the wage, so output must also become
demand-led. This RFC names four targets with their value domains, op support, tick rule, refusals
and the test that makes each true. The pass criteria stay as written in
`reports/toy-models-and-literature-baseline-2026-11-11.md`; where that report states a result
without a number, the zoo's numbers SMALL 0.02 and LARGE 0.10 (`crates/ceteris-calibrate/tests/zoo_statics.rs`,
fixed before the zoo's first run) are used, fixed here before these toys' first run. No code
changes here; the code follows in a separate PR on #1650.

## Decisions

### D1. How is an export tax or subsidy edited?

Options:

- A. A pair wedge: Policy edit `export_tax.<exporter>.<importer>.<group>`, country indices and the
  tariff group as `tariff.*`, the levying country first as for a tariff. The value x is an ad
  valorem rate on the origin price, finite and above -1, a negative value a subsidy; default 0.
  `Wedges` gains `export_tax`, the tariff's shape and index `(importer * n + exporter) * 2 + group`,
  empty meaning 0. The crossing's duty becomes `(1 + t)(1 + x)`, so
  `k = m_a m_b (tau (1 + nu) ntb (1 + t)(1 + x))^-theta`, a routing wedge with no goods lost; the
  tariff is levied on the price the importer pays the exporter, export tax included (WTO Customs
  Valuation Agreement, Article 1). At dispatch the destination pays `p_o (1 + x)(1 + t)` per
  shipped unit, the tariff `t p_o (1 + x)` going to the importer's rebate account as now; on the
  crossing the exporter's gateway pays `x p_o` to the exporter's rebate account under a Flow of
  its own, `EXPORT_TAX`, in its currency, and passes `p_o` to the origin, so each gateway still
  nets to zero; a subsidy is the same posting with the sign reversed, the rebate account paying
  the gateway. E4 pays the rebate account to the country's pops by population as it pays tariff
  revenue; with fiscal on, E4 moves the EXPORT_TAX receipts to the government account with the
  TARIFF receipts, and the tariff instrument becomes the taxes on international trade (GFSM 1151
  and 1152). `set` only, as tariffs (ADR 0382); in force from the edit's tick, the kernel rebuilt
  once per run of consecutive tariff and export-tax edits with the lagged crossings kept, as
  tariffs are. `tariff_inputs` and the 14.7 reference model carry it as they carry tariffs.
  Refused, before anything changes: an index out of range, exporter equal to importer (no
  crossing carries it), a value not finite or at most -1 (`OutOfRange`), `op = mul`
  (`MulNotSupported`), a query (`QueryNeedsState`).
- B. One uniform rate per exporting country, `export_tax.<country>`: covers Z10, but not a tax on
  one partner or one good group, which 8.5's export restrictions are.
- C. No new wedge: write the partner's import tariff instead. The partner, not the taxing country,
  collects, so the revenue and the toy are wrong.

Recommendation: A, because it is the only option that taxes the side Lerner's theorem names with
the revenue where the theorem puts it, stacks with the tariff on the valuation base customs law
uses, and reuses the tariff's index, kernel path and rebate. An empty table adds no leg, no
snapshot bytes and no hash input, so default runs and goldens do not move.

Test (Z10): two countries of one province, three traded goods, no transfer and no foreign
ownership (balanced trade), calibrated and run frictionless from the steady state as Z6 and Z7
(`zoo_statics.rs`, 1,200 ticks, the steadiness check of `benchmark::base_scorable`). Run A puts
`tariff.1.0.<g>` = t on both groups; run B puts `export_tax.1.0.<g>` = t on both groups; t = 0.01
and 0.1. Graded on every real outcome read at the last tick (each enterprise's output and
employment, each pop's units bought of each good, each country pair's units shipped per good,
each country's real income): the largest `|ln q_A - ln q_B|` over the largest `|ln q_A - ln q_0|`
from the untaxed run is at most SMALL 0.02 at t = 0.01 and LARGE 0.10 at t = 0.1. Reported, not
graded: `ln(w_1 / w_0)` in A less that in B against `ln(1 + t)`. A unit test checks the crossing
factor and the two revenue postings, and one that an empty table leaves the fixture's state hash
unchanged.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0908

### D2. Which edit scales the money stock, and what scales with it?

Options:

- A. A god-mode State edit `money_scale.<country>` with value lambda, finite and above 0: every
  money balance of the currency the country uses (without the currency layer the world's one
  money, so any country index scales it) is multiplied by lambda, each balance to the nearest
  minor unit, ties to even: pops, enterprises, province markets, gateways, the rebate, dividend,
  transfer and foreign accounts, the government account (so the debt scales), the debt holders'
  account, and with currencies the financier and reserve accounts of that currency. The
  currency's mint takes minus the sum of the changes, under a Flow of its own, `MONEY_SCALE`, so
  the money identity holds exactly and M becomes `lambda M` up to that rounding. The integer
  amounts that stand for balances off the ledger scale the same way: each pop's
  `Consumption::after` and a pending one-off transfer of the country's currency. Prices, wages,
  incomes, expectations, the anchor chain, policy price levels and fiscal bases do not scale, nor
  do static nominal references (ADR 0713); the anchor's I0 and M0 are not re-taken, so the
  anchored rule targets `I0 M / M0` at the money after the scale (`lambda I0` for a first scale,
  the product of the factors after several, up to rounding); if the anchor has not yet taken its base (a tick-0 edit
  before the first repricing), it takes it at the current index and the money before the scale.
  Applies at its tick boundary, any tick, like other State edits; `set` only, the value being
  the factor. Refused, before anything changes: a country out of range, lambda not finite or not
  above 0, a scaled amount beyond its type (`OutOfRange`), `op = mul` (`MulNotSupported`), a
  query (`QueryNeedsState`). The sector matrices count MONEY_SCALE as an other change with no
  transactions-flow row, as GOV_DEBT; ADR 0627's rule that only fiscal flows move a government
  account, and ADR 0873's that only GOV_DEBT moves a holders' account, admit MONEY_SCALE.
- B. Scale pop balances only, as ADR 0338's nominal-shock test mints: moves money from the other
  holders' share and leaves the debt's nominal value, a real shock by construction (Patinkin 1965;
  Metzler 1951).
- C. Scale every nominal level too (prices, wages, incomes): a change of unit, as a union entry's
  restatement (ADR 0712), neutral by construction, so the toy tests nothing.
- D. As A, but re-take I0 and M0 at the scale, as the trade SPEC does "at the last money edit":
  the anchor then holds the index at I0 against `lambda M` and fights the excess demand.

Recommendation: A, because neutrality is a statement about a proportional change of every
nominal stock, debts included (Hume 1752; Patinkin 1965; Lucas 1996), so only A meets its
conditions while leaving the price system to find the new level; the trade SPEC's re-take is for
a change of unit (ADR 0675), and this RFC says so there. A binding static nominal reference after
the scale is the model's own nominal rigidity, which the toy reports.

Test (Z17): the two-country toy of Z2, calibrated, the anchored rule on (`PriceAnchor::default()`,
E1), frictionless, drift, fiscal and monetary off, run from the steady state; `money_scale.0` at
tick 1 with lambda 1.01, 1.1 and 2, against the run without it under the same seed, read at
tick 1,200 after the steadiness check. Every posted price of an active cell and every province
wage: `|ln(x' / x) - ln lambda|` at most SMALL 0.02 times `ln lambda` at 1.01 and LARGE 0.10
times `ln lambda` at 1.1 and 2. Every real outcome as in D1's test: `|ln(q' / q)|` within the same
bounds. A unit test checks that the money identity is exact after the scale, that each balance is
the rounded product and that the anchor's base is not re-taken.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0909

### D3. How is an exogenous final demand edited?

Options:

- A. A Policy edit `final_demand.<country>.<good>` with value v, model money per month in the
  country's unit (`round_half_even(v x MINOR_PER_UNIT)` minor units), finite and at least 0,
  default 0. It stands from the edit's tick until a later edit sets it again; 0 ends it. At each
  tick's E3 the country's government buys the good with it: the amount is split over the
  country's provinces by population (largest remainder, parts adding up to the total, as
  ONE_OFF), and each province's part is spent at its buyer price through the same sourcing as the
  government's ADR 0099 share, the units delivered consumed as final demand. The government
  account pays its destination market for what is filled under a Flow of its own,
  `FINAL_DEMAND`, the government-consumption row of the transactions-flow matrix; unfilled
  spending stays in the account, which borrows when short (ADR 0363). The government's ADR 0099
  share of pop spending is unchanged, so ADR 0361 holds except for the edited amount. `set` only;
  refused, before anything changes: no fiscal system (`NeedsSection`, as `one_off`), a country or
  good out of range, v not finite, below 0, or with `v x MINOR_PER_UNIT` beyond the ledger's
  minor-unit range (`OutOfRange`), `op = mul` (`MulNotSupported`), a
  query (`QueryNeedsState`). The standing amounts enter the fiscal snapshot only when one is
  nonzero, so goldens do not move; ADR 0873's budget identity adds FINAL_DEMAND to the
  account's payments.
- B. As A in units per month: the payment then follows prices the government does not set, which
  a budget does not do; at fixed prices it is the same shock.
- C. As A, paid by the mint: monetary financing, which ADR 0363 excludes until the central bank's
  balance sheet, and a change in M under the anchor.
- D. Paid by the country's pops, a shift of their spending: a reallocation, not an exogenous
  demand.

Recommendation: A, because the government account is the one exogenous payer the design has
(ADRs 0359, 0363), budgets appropriate money (GFSM 2014), every flow keeps a payer and a Flow, and
the target is the lever P6's budgets extend.

Test (Z19): with D4 below.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0910

### D4. How does a run hold prices fixed for the Leontief multiplier?

Options:

- A. A tick-0 module-switch edit `econ.fixed_prices` (value 0 or 1, `EconParams::fixed_prices`,
  default off). On, no market reprices and no wage moves: every posted price (traded and local)
  and every province and wage-grid wage keeps its value, and pi^e stays 0 and is not updated.
  Output is demand-led: each enterprise's labour target is the labour its production needs, at
  its current capital and input coefficients, for its share of `Q*` on its origin market: on a
  traded market whose price rule has a stock term `Q* = max(0, D (1 - kappa2_cell (S - S*) /
  S*_eff))`, D last tick's demand and S* = coverage D; `Q* = D` with no stock term wherever the
  price rule reads none, whatever its kappa2_cell: a local market, which keeps no stock (unsold
  output perishes), and a traded good with coverage 0 or whose origin stores (ADR 0091); shared over the market's enterprises by base output `A VA0 / a_VA`, capped at
  the province's labour supply and by the input caps of ADR 0266 and 0578, employment moving at
  eta (P41) as always. Markets still clear, ration and record as now. No new parameter. Refused
  with `trade.anchor` on, `frictionless` on or `section.re_storage` on (each moves prices or
  wages), whichever of the pair comes first, by a new `EditError` that names both; at a later tick
  `SwitchAfterStart`; another value `OutOfRange`. Ruled an instrument
  in the switch register (a nesting tool run by the Z19 test, never the default); its row lands
  with the code, since the register is generated from it.
- B. No switch: `trade.kappa1`, `trade.kappa2` and `econ.kappa_w` at 0 hold prices and wages, but
  E1's labour targets are set by the value-added price against the wage (`labour_target`), so
  output does not follow demand and the multiplier is zero.
- C. A switch that holds prices only: as B.

Recommendation: A, because the open Leontief model is demand-determined at fixed prices
(Leontief 1936; Miller and Blair 2009; Malinvaud 1977), the engine's targets are not, and the
demand-led rule with an inventory correction is the form of Pichler et al. (2022) that 8.2 already
cites, built from the price rule's own stock term so no new parameter is needed.

Test (Z19): one country of two provinces with three traded goods and one local, an input matrix A
with a spectral radius below 1, fiscal attached with zero rates, calibrated; `econ.fixed_prices`
and `econ.technology` 1 (fixed Leontief) at tick 0, `econ.eta` 1, drift off; at tick 1
`final_demand.0.<g>` at 1% and 10% of the good's base final demand in money. Read at tick 1,200
after the steadiness check, against the run without it: gross output of each good `dx` against
`(I - A)^-1 df`, df the change in all final demand of each good measured from the run (household,
government, investment and the edited purchase), the largest miss over the largest predicted move
at most SMALL 0.02 at 1% and LARGE 0.10 at 10%. Reported, not graded: the ratio of the change in
total gross output to the edited amount (the multiplier with households endogenous). The test
fails, not skips, if the labour-supply cap binds at the read tick. A unit test checks that no
price, wage or pi^e moves over 120 ticks under the switch and that each refusal is named.

Note, 2026-12-23: this setup has no stationary state and failed on the code (#1711). Z19 runs
as RFC 0560 sets it (ADRs 0925 to 0927): an income tax as the leakage, a base purchase, the
consumption rule on, the shock a rise of the base purchase; the grade and SMALL and LARGE are
unchanged.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0911

## Earlier decisions this touches

- ADR 0337: kept; `ntb` and `export_tax` share the tariff's index.
- ADR 0338: kept; the anchor's I0 and M0 are re-taken only at a change of unit (ADR 0675), not at
  `money_scale` (D2).
- ADR 0361: amended by D3: the government buys what a `final_demand` edit sets; its ADR 0099 share
  of pop spending and the transfers of its spending are unchanged.
- ADR 0382: kept; the four targets take `set` only.
- ADR 0627 and ADR 0873: amended by D2 and D3: MONEY_SCALE also moves a government account and a
  holders' account, and the budget identity adds FINAL_DEMAND payments and the MONEY_SCALE term.
- ADR 0870: amended by D1: with fiscal on, the tariff instrument's revenue is the TARIFF and
  EXPORT_TAX receipts (GFSM 1151 and 1152).
- ADR 0710: kept; a pending one-off transfer scales with the money (D2).
- ADR 0821: kept; `econ.fixed_prices` is a tick-0 switch edit of the same form, not a 17.2
  alternative.

## Shortcuts that stay

- No export tax is loaded at t0: the pack has no table of 2000 export taxes (Revenue Statistics
  5124 or a tariff source's export duties), so every run starts at 0; a pack table is a
  follow-up.
- `tariff.*` edits still take any value; a domain check (finite, above -1) is a follow-up, kept
  apart so tariff edits' behaviour does not change here.
- `money_scale` does not scale static nominal references (ADR 0713), so a binding loss cap after a
  scale is a real effect of the scale; the Z17 toy reports it if it appears.

## Follow-ups

- Code, #1691: the four targets in `crates/ceteris-econ/src/edit.rs`, `Wedges::export_tax`
  and its kernel and payment path in `ceteris-trade` and `systems/trade.rs`, the reference model,
  the three Flows, the switch and its register row, the unit tests above, and Z10, Z17 and Z19 in
  `zoo_statics.rs`.
- An export-tax pack table (#1693); a domain check on tariff edits (#1692).

## Spec changes

- 14.2: the four targets in the Policy, State and Module switch rows; the `mul` sentence lists them
  (ADRs 0908 to 0911).
- 8.5: export taxes and subsidies are built wedges, revenue to the exporting state (ADR 0908).
- 8.2: the fixed-price, demand-led mode (ADR 0911).
- 9.6: government final-demand purchases; the money-stock scale and the government account
  (ADRs 0909, 0910).
- `specs/trade/SPEC.md`: Equations (the crossing factor and `Wedges.export_tax`), Payments (the
  EXPORT_TAX posting), Money-anchored rule (no re-take at `money_scale`) (ADRs 0908, 0909).
- `specs/money/SPEC.md`: fiscal state (FINAL_DEMAND, EXPORT_TAX receipts, MONEY_SCALE) and the
  government invariants (ADRs 0908 to 0910).
- `specs/econ/SPEC.md`, Equilibrium nesting: the fixed-price mode and Z19 (ADR 0911).
