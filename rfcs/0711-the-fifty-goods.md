# RFC 0711. The fifty goods, and where the model finds what it needs among them

Status: accepted
Date: 2026-12-31
Design sections: 7.1, 7.2, 8.3; ADRs 0091, 0092, 0271, 0273, 0274, 0408
Release: 1.0, P8 (#206)
Research: ADRs 0271 and 0273; the ICIO 2025 edition's list of industries

## Summary

Oil, gas, power, carbon prices and the switch to new energy (P8, branches B to D) need goods that the ten of P2 merge: crude oil with petrol, coal with gravel, power with water. ADR 0271 proposed one good per industry of the ICIO tables and has waited since October. The pack builder had the ten built in, and nine places of the model look for a good by its name among the ten. This RFC accepts the fifty, makes the list a value that the builder is given, and says which of the fifty stands where one of the ten stood and with which parameters each starts. The ten stay the default until a pack with the fifty is built and calibrated, which needs the full data.

## Decisions

### D1. Are the goods the fifty industries?

Options:

- A. As ADRs 0271 and 0273 have it: one good per industry, 26 traded and 24 local, mining services the first of the local ones.
- B. About twenty goods that split only what energy needs. Cheaper to run, but the tables would be merged once more, the elasticities of trade stay averages over unlike goods, and the list would be drawn again for the next need.
- C. The ten, with energy beside them in tables of its own. The energy branches would then keep two accounts of the same fuel.

Recommendation: A. The tables come in that form, so nothing is merged and nothing chosen by hand. A month of a made-up world with 45 goods passed its budgets at P3's gate.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-31.
Row: ADR 0271, accepted; it moves from P4 to P8, before Branch B

### D2. Which of the fifty does each part of the model look for?

| Part | Among the ten | Among the fifty |
|---|---|---|
| Farms' speeds of growth and of hiring (RFCs 0693, 0702) | Agriculture | crops and livestock, forestry, fishing |
| Emissions of soils and herds (RFC 0680) | Agriculture | crops and livestock |
| Emissions of processes | Chemicals and metals | chemicals; glass, cement and ceramics; iron and steel; other metals |
| Fuel burnt (RFCs 0680, 0695) | crude oil, gas and refined fuels; coal and other mining | crude oil and gas; refined fuels; coal |
| Royalties (ADR 0970) | the same two | those, ores and other minerals, without refined fuels |
| Taxes and subsidies on energy (ADR 1001) | crude and refined oil are one good; utilities | crude oil and gas, refined fuels, electricity and gas supply |
| The state's part of profits (ADR 1215) | crude oil, gas and refined fuels; utilities | crude oil and gas; electricity and gas supply |
| Homes (`section.housing`) | Services | real estate |

Each keeps what it stood for. Three get closer to their record: refineries no longer pay royalties or belong to the state's part of oil fields, builders' gravel no longer counts as coal, and a tax on petrol no longer falls on crude.

Options:

- A. By name, from one list in the model that knows both sets.
- B. A column of roles in the pack. The pack format would change for something that only the model reads.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-31.
Row: ADR 1287

### D3. What changes in the rules that build the pack?

- **Oil and gas from rents (ADRs 0249, 0256, 0270).** The world's column is that of extraction alone, without mining services, which are a good of their own.
- **Where mines stand.** Coal goes by coal mines, ores and other minerals by mineral sites. The ten's good of both weighs them by its part of coal, as before.
- **Classes of the trade elasticity.** Three to seven (ADR 0274). Coal's split from its class (ADR 0408) was made for a good that held coal, ores and stone. A good of coal alone takes the class that the rule gives it, and the fit of the calibration says whether it can stay there.
- **Shocks to supply (P189).** Crops, crude oil and gas, coal and other metals have a record and take it; the others have none.
- **Older editions.** A table that joins two industries is refused by name.
- **Storage and tariffs.** Those that can be stored are the fifty's parts of the ten that could: farms' goods, what is dug and pumped, refined fuels, chemicals and metals (ADR 0091). The rate for primary goods goes to SITC 0 to 4 and 68, as the World Bank averages it: farms, mines, food, refined fuels and metals other than iron and steel (ADR 0092).

Options:

- A. These.
- B. Each good keeps the rule of the one of the ten that it was part of. Ores would then stand where coal mines are, and forests would get the shocks of wheat.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-31.
Row: ADR 1288

### D4. Where do a good's other parameters come from?

A good's trade elasticity comes from the pack, by its class. The cost of a day in transit (P43), what a store loses and costs (P56, P144, P145), the freight of tankers and bulk ships (P154, P155) and how fast buyers switch (P53) were set for the ten.

Options:

- A. The pack says which of the ten each good was part of, and the good starts with that one's values. Freight goes by the ten's class and not by the good's own: ADR 0274 puts electrical equipment and paper in one class with coal, and neither travels in bulk.
- B. Each parameter is estimated again for the fifty before anything runs. Transit costs can be (ADR 0277's method on the lines of each good), but the pack has to exist first.
- C. Freight goes by the class of the trade elasticity, as with the ten.

Recommendation: A, and then B's estimates as the calibration of the fifty makes them.

Decision: A, recommended, taken under the same rule, 2026-12-31.
Row: ADR 1289

### D5. How is a pack with the fifty asked for?

Options:

- A. `ceteris pack build --econ-only --goods 50` on a copy of a built pack, whose map and people don't depend on the goods. Without `--goods` a pack keeps the goods it has, so building one again can't turn the fifty into the ten.
- B. A line in `pack.toml`. It is pinned by the manifest of every pack, and the two lists are to be compared from the same configuration.

With either, the fit of the calibration leaves every trade elasticity of the fifty where its class puts it. It moves the one of good 2 among the ten, which held coal, ores and stone together (RFC 0355, D3). Coal's answer, that the fit says whether it can stay in its class (D3), is then read from its border cost.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2027-01-01.
Row: ADR 1318

## Tests

Written before the results:

1. The ten give every table and every run the bits they had.
2. The fifty are the industries of the 2025 edition, each once, in its order but for mining services.
3. Every division of the statistics of trade and of labour finds its goods among the fifty.
4. Each part of the model finds the goods of the table in D2, and a small world with goods of the fifty opens the sections that look for one and runs.
5. A world with seven classes runs and is read back from a snapshot. Of the fifty, coal, oil, ores, stone and refined fuels pay the freight of bulk, and no other good does.

6. A pack built again without `--goods` keeps its list, and a number other than 10 or 50 is refused.

The model's half (1, 4 and 5) comes first. The builder's half waits for the data rebuild of #1529, which changes the same reader.

The pack of 2000 with the fifty, its calibration and the test of the elasticities (H2) need the full data and the Mac.
