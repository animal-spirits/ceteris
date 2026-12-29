# Ceteris Paribus: ODD description

The model described in the ODD protocol, second update (Grimm et al. 2020), so that a reader
outside the project can review and replicate it (spec 15.7). It describes the model as built, the
economic core that runs in 1.0, not the full design: spec sections name what is planned. Each
element links the specs that hold the detail. The process list in element 3 is checked against
the code's schedule by `crates/ceteris-econ/tests/odd.rs`, which fails when a system is added,
removed or reordered without this file.

## 1. Purpose and patterns

**Purpose.** Ceteris Paribus is a deterministic, forkable, agent-based world simulator that starts
on 1 January 2000 from observed data. Its purpose is counterfactual analysis: a user edits a
policy, a shock or a parameter in a fork of a run, and the model reports how the world economy
would have evolved differently from the baseline, with an ensemble band (spec 1, 2, 14). It is
built to explain mechanisms, not to forecast point values.

**Patterns.** The model is judged against patterns fixed in advance (spec 15; pre-registration in
`specs/inference/PREREGISTRATION.md`):

- Trade: the gravity distance elasticity, ACR welfare gains from trade, openness per class, the
  short- and long-run trade elasticities, and the welfare effects of Brexit, costlier borders and
  the 2018 US-China tariffs (the free-moment gates of spec 15.7).
- Macro: GDP growth, inflation and unemployment by country scored out of sample from rolling
  origins against AR(1), VAR and IMF WEO benchmarks (spec 15.4).
- Micro: price-change frequencies, marginal propensities to consume, job-finding and separation
  rates, firm entry and exit (spec 15.7, targets).
- Natural experiments: the China shock, the 2018 tariffs and the 2022 energy shock (spec 15.5).

## 2. Entities, state variables and scales

All quantities of goods and money are held in one double-entry ledger (`ceteris_core::ledger`);
every transfer is an entry between two accounts, so stocks are conserved by construction
(spec 4.6, `specs/core/SPEC.md`).

| Entity | State variables |
| --- | --- |
| Country | government account and budget, policy rate and regime (when monetary policy is on), exchange rate and financier balance (when the external-balance closure is on), tariff rebate account, profit pool, drift of productivity and the fixed factor |
| Province | wage per effective labour unit, labour supply, market for each good (price, inventory, last demand, supply and sales), cohort cells of population when population is on |
| Pop | money balance, employed persons, income last tick, education and skill, settlement class; a group of people sharing a province and characteristics, not one person (spec 6) |
| Enterprise | sector and province, employment, input stocks, input coefficients and value-added coefficient, output, sales, profit, retained loss, capital pipeline when capital is on |
| Market | origin market of each traded good per province and province market of each local good: posted price, merchant inventory |
| Shipment | traded goods paid for and in flight per buyer, by arrival tick (the transit pipeline) |
| Gateway | international payments of a country, netting to zero every tick |
| World | expected inflation, world price index, the trade network and its gravity kernel, the mint (all money ever issued), the world transfer and dividend accounts |

Global state is the tick, the trade wedges (tariffs, non-tariff barriers) and the parameters of
spec 17. The full state is the world value: systems are stateless functions of it, so a snapshot
is the whole state and a run is reproducible from its seed, inputs and edits (spec 4.5).

**Scales.** One tick is one month, from January 2000. Space is the province grid of the pack:
first-level administrative units from Natural Earth admin-1, whole or merged where small
(ADRs 0114, 0251), joined by a multimodal transport network (spec 5, `specs/geo/SPEC.md`).
Goods are the sectors of the OECD ICIO table, split into traded goods, shipped through the
network with transit lags, and local goods (utilities, construction, services), produced and used
in the same tick in their province (spec 7, 8).

## 3. Process overview and scheduling

Each tick runs the systems below that are due, in this order (`ceteris_econ::systems::schedule`); a
switchable system is a no-op when its switch is off. Heavy per-entity work runs in parallel into
fixed slots, and every ledger operation is then applied serially in ID order, so results do not
depend on the thread count (spec 4.5). After the last system, `State::end_tick` asserts the
accounting invariants of spec 4.6; a violation halts the run with a repro bundle (ADR 0214).

1. `deliver` (201): advances the trade kernel's lagged crossings and the productivity drift, then
   moves goods due this tick from transit to their buyers; pops consume on arrival, enterprises
   stock inputs.
2. `labour` (202): labour targets from the current own price, last tick's input prices and the
   wage, capped by the inputs on hand; the wage rule on expected inflation and excess demand
   against the natural rate; employment moves toward its target. With skill or sector segments on,
   each has its own wage.
3. `produce` (203): Leontief output from employment, traded input stocks and the same-tick chain
   of local goods; output goes to the market as supply; wages are paid to the province's pops.
4. `demand` (204): pops form household demand (PIGL preferences) and enterprises order
   inputs on planned output; buyer prices are refreshed.
5. `source` (205): spreads each destination's spending on every traded good over the origins at
   posted delivered prices (the gravity kernel) and places the orders.
6. `clear` (206): merchants' stock spoils and storage orders are placed; origin markets clear
   orders against output and stock, rationing a shortfall between buyer classes; province markets
   of local goods hand out what the chain left.
7. `dispatch` (207): ships filled orders into the transit pipeline, buyers pay origin price plus
   tariff through the gateways, and markets pay their producers for units sold.
8. `reprice` (208): the stock-flow price rule with expected inflation on every active market,
   then the update of expected inflation from the world price index (ADR 0019).
9. `distribute` (209): corporate tax and payouts from the profit pools to pops (foreign-owned
   shares through the world dividend account), cross-country transfers, and loss write-offs.
10. `education` (223): in month 0 of each year (ticks 0, 12, 24 ...), education progression on
    the cohort cells.
11. `epidemics` (226): pandemics that break out by chance or by a scenario, and a month of each that runs (RFC 0669; off
    by default).
12. `demography` (220): every month, deaths at life-table rates and exits to the next age
    group on the month-start stock (10-14 entering 15-19 spread over education levels), then
    fertility into age 0 and the disease step on the cohort cells (RFC 0556).
13. `sectors` (225): workers move between the sectors of their province on expected wages, with
    sector switching on.
14. `migration` (227): internal migration and capped international admissions.
15. `settlement` (229): settlement-class counts follow the cohort totals per province.
16. `monetary` (230): each central bank's policy rate from its currency area's price level and output gap, with
    hazard-driven regime switches.
17. `risk_appetite` (238): the world price of risk, one autoregressive series drawn each month and moved by
    surprises of the policy rate at the centre (RFC 0620; off by default).
18. `fx` (231): the exchange-rate rule of the external-balance closure (ADR 0228).
19. `fiscal` (232): taxes on wage income, payroll and spending, the money set aside for next month's
    government purchases, transfers and interest; deficits are debt on the government account.
20. `energy_policy` (233): energy excises and subsidies held at their 2000 rates (ADR 0278),
    then what households will save for the debt their government took on this month (RFC 0623).
21. `investment` (234): advances the capital pipelines.
22. `housing` (236): each province's stock of homes and their price (RFC 0611).
23. `investment_order` (243): in the last month of each quarter (ticks 2, 5, 8 ...), the order
    rule's refresh of the next quarter's orders.
24. `firms` (244): firms' return and failures each month, and each quarter the entry and exit of
    firms in every enterprise.
25. `chokepoints` (245): canals and straits that close by chance or open again; the trade network follows from the next
    month on (RFC 0679; off by default).
26. `drop_zeros` (246): logs each currency whose prices ran away and that drops three zeros before the next month (RFC
    0686).
27. `assert` (210): in debug builds, checks the invariants inside the tick, so a violation stops
    where it arose.

Interventions and replay tapes are applied before the systems of their tick (spec 4.4, step 1;
ADR 0241).
Spec 4.3's quarterly and annual processes that exist run as the quarterly and annual systems
above (ADRs 0790, 0791); the rest are monthly.

## 4. Design concepts

- **Basic principles.** Stock-flow consistent accounting (Godley and Lavoie) with decentralised
  price and wage setting, structural gravity trade (Arkolakis, Costinot and Rodriguez-Clare 2012)
  and input-output production. Markets need not clear: prices adjust over time to stock-flow
  gaps, so disequilibrium, shortages and inventories are explicit (spec 3, 8).
- **Emergence.** Trade flows, prices, wages, unemployment, inflation, income distribution and the
  transmission of shocks across countries emerge from the interaction of markets, enterprises and
  pops. Accounting identities are imposed by the ledger and do not emerge.
- **Adaptation.** Enterprises adjust employment and input orders to planned output and input
  availability; pops reallocate spending with prices; workers switch sectors and migrate; prices
  and wages adapt to excess demand.
- **Objectives.** Pops maximise utility over goods under PIGL preferences; enterprises plan
  output on demand and costs. Explicit objective functions are stated in each submodel's spec.
- **Learning.** None in the economic core: behavioural rules are fixed by calibration.
- **Prediction.** Expectations are adaptive: expected inflation follows the world price index
  (ADR 0019); no agent solves for model-consistent expectations.
- **Sensing.** Agents see current posted prices and last tick's input prices and incomes; spec
  12 plans lagged, noisy signals.
- **Interaction.** Indirect, through markets and the ledger: orders, shipments, wages, payouts,
  taxes and transfers. There is no direct agent-to-agent communication in the core.
- **Stochasticity.** The economic core is deterministic. Where a system draws randomness (the
  monetary regime hazard), it uses a counter-based stream keyed by seed, tick, system, entity kind
  and entity, so results do not depend on order or thread count (spec 4.5). Ensembles vary the
  seed and posterior parameter draws (spec 15).
- **Collectives.** Pops are collectives of people sharing a province and characteristics;
  countries own profit pools and government accounts.
- **Observation.** Per-tick records of prices, quantities, flows and the ledger, history at a
  chosen cadence (`ceteris run --history`), and state and journal hashes used to check
  determinism across runs and thread counts (spec 4.5, 20).

## 5. Initialization

A run starts from a pack, built reproducibly from pinned sources for one origin year (2000, with
2005 and 2010 origin packs for validation; ADR 0482) by `ceteris pack build` (spec 16). The pack
gives provinces, transport, population, enterprises with their input coefficients, trade shares
and wedges, and fiscal and monetary starting values. The economy then starts at its calibrated
steady state when the pack carries one for this build (`drop_stale_calibration` drops a stale
one), so a run with no edits stays near the data in its first months. Money is issued once by the
mint at load; with population on, each country's then grows with the output its workforce adds (ADR 1011). Differences between runs from the same pack come only from edits, the seed and
ensemble kicks.

## 6. Input data

During a run the model reads no external series except:

- replay tapes and scheduled interventions, which set policy levers or shocks at given ticks
  (spec 14, ADR 0241);
- the productivity and fixed-factor drift recorded in the pack (S23, ADR 0103).

The sources behind the pack, their licences and release policies are listed in
`crates/ceteris-pack/config/sources.toml`; the files and their hashes in `fetch.toml`.

## 7. Submodels

Each submodel's equations, parameters (spec 17 IDs), invariants and tests are in its spec:

| Submodel | Systems | Spec |
| --- | --- | --- |
| Ledger, schedule, determinism, snapshots | all | `specs/core/SPEC.md` |
| Labour, production, demand, distribution | `labour`, `produce`, `demand`, `distribute` | `specs/econ/SPEC.md` |
| Sourcing, clearing, dispatch, transit, prices | `deliver`, `source`, `clear`, `dispatch`, `reprice` | `specs/trade/SPEC.md` |
| Population, labour segments, migration, settlement | `demography`, `labour`, `sectors`, `migration`, `settlement` | `specs/pop/SPEC.md` |
| Monetary policy, exchange rates, fiscal policy, energy policy, capital | `monetary`, `fx`, `fiscal`, `energy_policy`, `investment` | `specs/money/SPEC.md` |
| Provinces and transport network | (pack) | `specs/geo/SPEC.md` |

## References

- Grimm, V., Railsback, S. F., Vincenot, C. E., et al. (2020). The ODD protocol for describing
  agent-based and other simulation models: a second update to improve clarity, replication, and
  structural realism. Journal of Artificial Societies and Social Simulation 23(2), 7.
- Arkolakis, C., Costinot, A. and Rodriguez-Clare, A. (2012). New trade models, same old gains?
  American Economic Review 102(1), 94-130.
- Godley, W. and Lavoie, M. (2007). Monetary Economics. Palgrave Macmillan.
