# The energy wedge on one destination basis

Date: 2026-12-11. Issue: #631 (ADR 0278, ADRs 0359, 0360). Main 42d0ca5.
Stage: Working and Right for system 233 (a code change with a test that pins incidence). The
energy policy is off by default, so no default run moves.

## Question

System 233 holds per-unit fuel excises and subsidies on goods B06, C19 and D (ADR 0278). The
kernel wiring review of 2026-11-17 found it used three bases for one wedge: households alone saw
it in demand, the amount was the wedge times units sold by the country's markets (origin), and
the payers were households and enterprises by planned units. On 2026-11-17 Antonio chose option
A, the destination basis ("go with the most correct long term options", recorded on #631): one
basis for behaviour, amount and payer, enterprises choosing inputs at the buyer price, and the
amount in integer arithmetic. Four questions remain for the code: which units count as bought,
how the amount meets the integer rule, whether the wage floor moves to the buyer index, and what
pins incidence.

## Evidence

**What an excise and a consumer subsidy are measured on.** The price-gap method that the IMF and
the IEA use for consumer energy subsidies values a subsidy as the gap between the reference
price and the price paid times the quantity consumed in the country (Coady, Parry, Le and Shang
2019, IMF WP/19/89, section II; Koplow 2009, IISD Global Subsidies Initiative, which also
lists what the method leaves out). A fuel excise is levied on release for consumption in the
taxing state, on imports at the border and not on exports (the destination principle; GATT
Article III:2 for imports and the border adjustment of indirect taxes on exports). Lockwood, de
Meza and Myles (1994, Journal of International Economics 36) show that origin and destination
regimes are equivalent only under conditions the model does not impose (uniform rates across
goods, flexible exchange rates), so the basis is not a free choice once rates differ by good and
state, as ADR 0278's do. So the amount is the wedge times units bought in the country.

**Who chooses at the wedge.** In the national accounts intermediate consumption is valued at
purchasers' prices, which include taxes on products less subsidies (SNA 2008, chapter 6), the
price a firm decides at. Statutory incidence does not change who bears a per-unit tax in a
competitive market (Fullerton and Metcalf 2002, Handbook of Public Economics vol. 4), but the
model reaches that economic incidence only if every buyer who pays the wedge also chooses at it.
Before this change enterprises paid an excise they never saw.

**Which units are bought.** In the kernel a traded good's order is spending, units times the
delivered price, and its units arrive over the home slot and four pipeline slots
(`Order::home`, `Order::slots`); a local good is drawn by enterprises at E2 in `produce` and bought by
households and enterprises at clearing in `clear`. A first version of the test that counted only
clearing purchases found 26.4 million units bought against 120.5 million sold on the fixture's
local good 7: the E2 draws were missing. With them, the buyers' units equal the arrivals of
every traded energy good and the province markets' sales of every local one, within 1e-9, on
the fixture after three ticks.

**The integer rule.** A wedge is minor units per physical unit and a quantity is a real number,
so the product cannot be an exact integer for every quantity. The ledger's rule (`.claude/rules/
rust.md`: money moves are exact `i64` with exact splits) is met elsewhere by converting a real
amount to minor units once, half to even (`world::to_minor`, IEEE 754 roundTiesToEven), and
splitting it exactly. The old code rounded half away from zero (`f64::round`) and truncated the
wedge into the price index (`wedge as i64` on a numeraire value). Rounding each buyer's part
separately makes the parts miss the total by up to half a unit per buyer.

**The wage floor.** Labour's floor is z w0 P / P0 at the province's consumer prices (ADRs 0566
to 0568), with P0 built on base delivered prices (`world::wage_floors`). The energy policy has
no 2000 rates in the pack yet (ADR 0278 leaves their sources to ADR 0005; the policy enters
through `EconWorld::with_energy_policy`), so P0 holds no wedge. A floor over the buyer index with
that P0 would rise by the wedge the moment the policy is switched on, a step no labour-market
source supports. A floor on purchasers' prices is right once P0 is built at base purchasers'
prices, which needs the 2000 rates in the base.

## Results of the change

On the test fixture with a wedge in country 0 alone on goods 1, 2 and 7 (one twentieth, three
twentieths and one twentieth of a unit), one more pass of system 233 on the state after three
ticks moves country 0's government account by exactly the rounded wedge times the units bought,
every buyer there by minus its exact part, households and enterprises both among them, and no
other account. The buyer index carries the wedge in country 0 only. Labour on clones of that
state moves employment in country 0 and leaves every other country's employment bit-identical.
Reverting labour's input valuation to the market index fails the test.

## Recommendations

1. D1: the destination basis as decided on 2026-11-17, households and enterprises choosing at
   the buyer price and paying on what they bought; an import pays, an export does not.
2. D2: units bought are filled units: delivered units of traded orders this tick, home and
   pipeline, and of local goods the E2 draws plus clearing purchases.
3. D3: one product per country and energy good, rounded half to even once, split by units with
   parts that sum exactly.
4. D4: the wage floor stays on the market index while P0 holds no wedge; its move to the buyer
   index waits on the 2000 rates in the base (#1216).
