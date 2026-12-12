## 20. Interface and Visualization

The interface is a Paradox-style map with time controls, plus two things Paradox games lack: a branch manager for comparing histories and an explainer that decomposes any number into its causes. 1.0 has one neutral chrome; narration, country flavour and seat chrome come after 1.0 (ADR 0240). The chrome has a high-contrast set meeting WCAG 2.2 AA with margin (ADR 0480); high contrast, reduced motion and reduced transparency follow the OS and can be set in View (ADR 0481); reduced motion stops the map's ease between ticks and reduced transparency makes rules and hover fills opaque, while chart bands keep their overlap (ADR 0483).

### 20.1 Map modes

| Group | Modes |
| --- | --- |
| Political | Owner, controller (war), subjects, alliances, claims, customs and currency unions |
| Physical | Terrain, crop suitability, resources (discovered / latent in god mode), infrastructure, disease environment, temperature anomaly, climate damages, emissions |
| Population | Density, growth, age structure, ethnic groups, religion, education, labour status, urbanization, migration flows (arrows) |
| Economy | GDP per capita, sector shares, wages, price of good g, price gap vs reference node, inventories, market access |
| Trade | Animated flow arcs by good, trade node regions, tariff walls, freight costs from a selected node |
| Finance | Currency regimes, sovereign spreads, bank stress, capital flows |
| Politics | Regime type, governing parties and vote shares, interest-group dominance, approval, grievance, protest, Political Stress Index |
| War | Fronts, armies, supply, blockades, devastation |
| Comparison | Branch difference for any of the above, masked by robustness across seeds |

### 20.2 Panels

- **Province / state inspectors**: every component, editable in god mode, with an 'apply at tick' field.
- **Ledgers**: state budget, trade balance, balance sheets, interest groups and laws; market panel with supply, demand, inventory and price history per node and good. A goods balance view gives, per good and subject at any indicator grain, its children and a total with production, consumption, net, imports, exports, inventory change and output against capacity, rounded for display only, sortable, groupable and drawn as a flow diagram (ADR 0659).
- **Explainer**: for any price, wage, flow or decision, a waterfall of contributions (for a price: local supply shock, import cost, tariff, demand from wages; for a decision: the utility terms of each option). Tooltips nest to three levels: a value's tooltip links its Pedia terms and Why channels to child tooltips; it stays open while hovered, closes on Esc, locks by command or by opening a child, and every link is reachable by Tab (ADR 0658).
- **Branch manager**: a tree of branches with fork ticks and intervention lists; select two to compare. A comparison marks the first tick the series on show diverges (the paired effect's interval excludes zero; with one member, the values differ) and opens the explainer there (ADR 0660). An edit can be previewed as a labelled temporary fork over 12 ticks by default, kept only on request (ADR 0661).
- **Ensemble view**: fan charts with quantile bands per branch; event-probability tables.
- **Timeline**: scrubber over snapshots; jump to any tick and fork.
- **Console**: CLI-equivalent commands for anything done by clicking, exported as a scenario file for reproducibility.

Nested tooltips, the goods balance view, the first divergence and the edit preview are lab-UI track work after the P3 gate (ADR 0657).

### 20.3 Time controls

Pause, five speeds, step one tick, run to date, and 'run ensemble from here' which forks K seeds in the background and streams summary statistics back to the map. A speed is simulated time per wall second (one day, week, month, quarter, then maximum); the simulation runs ahead of the presented time on its own threads, also while paused, and the map interpolates between ticks (ADR 0208).

