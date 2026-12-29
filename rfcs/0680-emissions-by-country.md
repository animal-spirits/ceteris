# RFC 0680. Greenhouse gas emissions by country

Status: accepted
Date: 2026-12-29
Design sections: 7.7, 13.1, 16; econ SPEC (Observables)
Release: 1.0, P8 (#221)
Research: none of its own; the sources are named below

## Summary

1.0 computes emissions and nothing more of the climate (ADR 0207). Section 7.7 wants CO2 and the other greenhouse gases of every country each month, from the fuel its firms and households use and from what its mines, factories and farms make. The model has both every month and counts no gas. This RFC adds the count: a pack table of what each country emitted at the origin, by source, and an observable that moves each source with its activity in the run. Nothing in the model reads it, so no run and no golden changes.

## Decisions

### D1. Where do the emissions of the origin come from?

Options:

- A. PRIMAP-hist v2.6 (CC BY 4.0, pinned since #503), its scenario that takes what countries report first (HISTCR): CO2, methane and nitrous oxide by country and IPCC 2006 category. Its fuel combustion does not say which fuel, so coal's part is that of the carbon in the coal, oil and gas that the country burns by the EIA (`INTL.zip`, already read), at the IPCC's default 94.6, 73.3 and 56.1 tonnes of CO2 a terajoule.
- B. Work them out from energy use and emission factors alone. That gives CO2 from fuels and nothing for cement, cattle or coal mines, and differs from what countries report.
- C. IEA-EDGAR. Its licence (CC BY-NC-ND) keeps it out of a release pack (#503).

Recommendation: A. The coal split is applied to methane and nitrous oxide of combustion too, which are 1% of its warming.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-29.
Row: ADR 1223

### D2. What moves each source in a run?

Options:

- A. The activity it comes from, in units, so that prices don't count: a source emits per unit what it did in the state the run opens in, the model's 2000.

| Source | PRIMAP-hist | Moves with |
|---|---|---|
| oil and gas burnt | 1.A, less coal | units of fuel used by firms other than refineries and by households and the state |
| coal burnt | 1.A, coal's part | units of coal used by firms other than mines and builders, and by households and the state |
| coal mines | 1.B.1 | output of coal and mining |
| oil and gas wells and pipes | 1.B.2, 1.B.3 | output of oil, gas and fuels |
| industrial processes | 2 | output of chemicals and metals, cement included |
| farms | M.AG | output of agriculture |
| waste and other | 4, 5 | people |
| land use | M.LULUCF, mean of the five years to the origin | nothing: the model has no land yet |

- B. Each country's total with its real output. It misses what the split is for: a country that moves from steel to services, or from coal to gas.
- C. One factor of CO2 per unit for the whole world. A unit of the model's fuel good is a dollar's worth at base prices, and a dollar buys other carbon in Russia than in Japan.

Recommendation: A. Refineries turn crude into fuel that others burn, so theirs would count twice. Mines pass ores on, and builders use stone and sand, which are in the same good as coal. Smelters use ore and coke together, so metals stay in.

Decision: A, recommended, taken under the same rule, 2026-12-29.
Row: ADR 1224

### D3. Where does it show?

Options:

- A. `EconWorld::emissions` for a month, and `run_history_emissions` beside the other history files of `ceteris run --history`. Read after the tick, no state, no digest.
- B. A system that keeps cumulative emissions in the state. The emulator of 1.1 will want that and can add it then; now it would put bytes in every snapshot that nothing reads.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-29.
Row: ADR 1225

## What it does not do

- A country without a row in PRIMAP-hist takes its donor's emissions per dollar of GDP, without land use, flagged.
- Fuels don't get cleaner and firms don't use less of them per unit of output: that is the learning and substitution of Branches C and D.
- International ships and planes are in no country's emissions in PRIMAP-hist. The model's fuel use has them inside transport services, so they move the total and don't add to it.
- Fuel that households ask for and don't get in a shortage counts as burnt.

## Tests, fixed before the results

1. A run with the table has the state digest, output and prices of the run without it.
2. Twice the fuel, output and people give twice the emissions of every source but land.
3. On the CI pack, over the first year, the median country of each source stays within 10% of what it emitted at the origin and every country within 30%.
4. On the next full pack, coal is 36 to 42% of the CO2 from fuels in 2000. The Global Carbon Budget 2025 has 9.16 Gt from coal, 10.21 from oil and 4.73 from gas, 38%, with ships and planes. Checked at the build of #1529, not here: the file can't be fetched from the cloud.
5. The gate of P8 compares 2000 to 2010 by country with PRIMAP-hist, once growth is fitted (#221 stays open for it).

## Results

1 and 2 pass. 3 passes on the CI pack: over the first year the median country burns 1.004 times the oil and gas and 1.001 times the coal of its opening state (0.94 to 1.03 and 0.99 to 1.03 across the 32 countries), and every other source stays within 0.1%.

A first version took a month at the origin from the accounts of 2000 (value added, cost shares and final demand shares at base prices) and failed 3: the median country burnt 1.11 times its oil and gas, from 0.10 to 1.79. The calibration moves output, inputs and prices off those accounts to a state that the model can keep, so the ratio is to that state, where every run starts (D2). The criterion stayed as it was.

## Spec changes

- `spec/07` 7.7: how emissions are counted (ADRs 1223 and 1224).
- `spec/13` 13.1 item 1: what is built and what waits for the emulator.
- `spec/16`: PRIMAP-hist's table.
- `specs/econ/SPEC.md`: the observable and its history file (ADR 1225).
- `specs/p8/PLAN.md`: Branch E.
