# RFC 0385. The natural-experiment table for 1.0: episodes, resolution and the sealed window

Status: accepted
Date: 2026-11-30
Design sections: 15.5, 15.6; `specs/inference/PREREGISTRATION.md` sections 4 and 7
Release: 1.0 (P9 acceptance, #781)
Research: none; sources read for this RFC are cited with their page below

## Summary

Spec 15.5 lists five episodes for 1.0. As the model stands two of them need channels that are
deferred (2008: ADRs 0170, 0172, 0173; COVID: ADR 0169), the China shock is set against Autor,
Dorn and Hanson's 722 commuting zones while the model has US states and no WTO-accession tape,
tariffs come in two groups so product-level pass-through cannot be replicated, and COVID and 2022
fall inside the sealed window (2019-2024) with no rule for their tapes. PREREGISTRATION section 7
has no natural-experiment rows. This RFC fixes the 1.0 table to what the model can honestly
test, each at the model's resolution against a benchmark brought to it, and the rule by which
tapes meet the seal.

## Decisions

### D1. Which episodes are in the 1.0 table?

Options:

- A. China shock (2001-2007), the 2018 US-China tariffs and the 2022 energy shock in 1.0. The
  2008 trade collapse moves to 1.x with ADRs 0170 (input stocks), 0172 (forbearance and trade
  finance) and 0173 (consumer durables), the channels the Great Trade Collapse literature credits;
  COVID 2020 moves to 1.x with ADR 0169 (hours and short-time work). The financial sanctions of
  2022 are P7 (2.0).
- B. Keep all five and score 2008 and COVID without their channels. A miss would then measure
  the missing channel, not the model, and could not be read.
- C. Drop the table from 1.0. Removes the only causal, out-of-equilibrium tests in the ladder
  (V4).

Recommendation: A.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option); Antonio may override.
Row: ADR 0441

### D2. At what resolution, and against which benchmark, is each 1.0 episode tested?

Options:

- A. Each at the model's resolution against a benchmark re-aggregated to it:
  1. **China shock.** Replay adds a WTO-accession tape (D3 lists its sources). The test is the
     cross-state slope of the change in manufacturing employment per working-age person on the
     change in import exposure from China per worker, 2000-2007 put on decadal terms, both
     computed from the model, regressed across US states with population weights. The benchmark
     is Autor, Dorn and Hanson's specification (NBER WP 18054, Table 3, column 6, p. 16)
     re-estimated on their public replication data with commuting zones aggregated to states; its
     estimate and 95% interval go in PREREGISTRATION section 7 before the first run. The
     commuting-zone value, -0.596 (s.e. 0.099), is context, not a pass bound: aggregation changes
     the slope. Because a cross-region regression identifies only relative effects (Adao,
     Arkolakis and Esposito 2019), the model's national manufacturing employment effect against a
     no-tape branch is reported beside the slope and not scored, and the model's exposure growth
     is reported beside the paper's $1,839 per worker for 2000-2007 (p. 19). The slope is never a
     calibration target, so it stays an untargeted test inside the 2000-2010 window.
  2. **2018 tariffs.** Aggregate import-price pass-through and welfare, under the RFC 0350 bands
     already in spec 15.7 (pass-through [0.8, 1.2] after Amiti, Redding and Weinstein 2019;
     welfare [-0.1%, -0.02%] of GDP after Fajgelbaum et al. 2020). Product-level pass-through and
     diversion by product are out of reach with two tariff groups and are not claimed.
  3. **2022 energy shock.** Replay adds the cut in Russian pipeline gas to Europe as a supply
     tape; prices are model outcomes. The test is the fall in German natural-gas use over July to
     December 2022 against the same run without the tape (common random numbers). The benchmark
     is Ruhnau, Stiewe, Muessel and Hirth (2023, Nature Energy), temperature-adjusted savings of
     23% on average over the second half of 2022, all sectors (abstract). The paper prints no
     interval, so the pass is the 0.5x to 2x band of section 4: 11.5% to 46%. Industry and small
     consumers are reported separately and not scored. Marked shortcut: the paper's counterfactual
     is a trend and seasonality baseline, the model's is the paired branch.
- B. Disaggregate the model (commuting zones, product-level tariffs) to meet the papers. New
  geography and goods add parameters faster than accuracy (15.7, excluded as bloat).
- C. Compare against the papers' headline numbers as printed. Compares statistics of different
  units and samples; a pass or miss would mean nothing.

Recommendation: A.

Decision: A, recommended, under the same go-ahead; Antonio may override.
Row: ADR 0442

### D3. How do episode tapes meet the sealed window?

Options:

- A. A tape is built only from shock-side data (tariff schedules, quotas, supply volumes), never
  from an outcome the episode scores. Its file and SHA-256 are entered in PREREGISTRATION section
  7 before its first run, and for an episode in the sealed window (2022) before the seal opens.
  A sealed episode is scored only by the scorer under the sealed-gate flag, once per phase gate,
  recorded in the changelog and never used to choose (ADR 0107). Tapes and sources:
  - China shock: China's accession tariff path (WTO schedule CLII; WITS TRAINS applied rates
    2001-2007), the end of textile and clothing quotas in January 2005 (Agreement on Textiles and
    Clothing), and US permanent normal trade relations from January 2002 as a fall in the US-China
    border friction sized by the NTR gap of Pierce and Schott (2016).
  - 2018 tariffs: the existing `us-china-2018.shocks` tape (econ SPEC, Fajgelbaum et al. 2020 Table I: US +6.1 points on imports from China, China +7.6 points on US exports, equal across the two tariff groups).
  - 2022 energy shock: monthly physical pipeline flows from Russia at EU entry points, 2021-2022
    (ENTSOG Transparency Platform), as a cut in Russian gas supply to Europe.
- B. Build tapes from observed prices. Feeds the outcome in and leaves nothing to test.
- C. Keep 2022 out until 1.1 because it sits in the sealed window. Loses the one energy episode
  when a frozen, shock-side tape keeps the seal intact.

Recommendation: A.

Decision: A, recommended, under the same go-ahead; Antonio may override.
Row: ADR 0443

## Consequences

- Spec 15.5's table gains a release column; 2008 and COVID read 1.x with their channels named.
- PREREGISTRATION section 4 gains the tape rule; section 7 gains one row per 1.0 episode, with the
  benchmark source and place, the tape and its sources, and an empty hash until built. Empty means
  not built: the scorer refuses it.
- Building the tapes, the state-level ADH estimate and the episode scorer is #814 (China
  shock), #815 (2022 gas); 2008 and COVID wait on #816.

## Spec changes

15.5 (episode table and its preamble).

## Tests

None in this RFC. The episode scorer (#814, #815) refuses an episode whose section 7 row has
no hash, under the scorer's existing target-file rule (PREREGISTRATION section 2, rule 3).
