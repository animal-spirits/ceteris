# RFC 0666. Gradual refill, contract shares and full cost are the default

Status: accepted, merges once the owner approves the stored results that it moves
Date: 2026-12-28
Design sections: 8.2, 7.4, 14, 21.2; ends the default questions of RFCs 0618, 0626, 0641 and 0667 under ADR 0354
Release: 1.0, P5b (#1907)
Research: none of its own; the sources are those of the four RFCs

## Summary

Four sections are built, decided and off: sellers with far too much stock cut its price until it clears (`section.markdowns`), orders of local goods go to their target over months (`section.local_refill`), a scarce local good is shared by what each enterprise used at the opening (`section.contract_shares`), and a seller short of goods asks at least what they cost (`section.full_cost`). This RFC opens every world with the last three. Markdowns stay off, because a frozen test fails with them.

## Decisions

### D1. Which worlds open with them?

- A. All but those with the money anchor (`trade.anchor`), which open without `section.full_cost`. The anchor is a price rule of its own, no longer planned as the default (ADR 1133). A floor of cost under it lets costs and prices chase each other after a border shock, while the anchor pulls prices to the money there is.
- B. All worlds. Then two tests of the anchored rule fail (RFC 0664, Results).
- C. Only runs of the CLI. Tests and instruments would go on measuring another model.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28. The stored results stay his to approve.
Row: ADR 1196

### D2. How is one switched off?

- A. By its own target with the value 0 at the start of a run, as `econ.drift` is. The old default stays within reach for comparisons (ADR 0785).
- B. Not at all. The nesting tests of the three RFCs then go.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1196

### D3. Are markdowns among them?

The gates use them: the rate-shock gate and the border run at ten times the costs. With them on by default `acr_formula_holds_under_costlier_borders` fails. It compares each country's loss after borders a tenth dearer with the formula of Arkolakis, Costinot and Rodríguez-Clare, which holds between two steady states, and reads month 1,200. CI pack:

| Sections on | Countries of 32 whose prices are not at rest (ADR 1131, read for the country: at most 0.42% over 50 months) | Correlation, at least 0.9 | Median ratio, 0.8 to 1.25 |
|---|---|---|---|
| none | none | 0.924 | 1.158 |
| the three | none | 0.924 | 1.159 |
| the three and markdowns | Slovenia (2.40%), Portugal (0.99%), Latvia (0.55%) | 0.425 | 1.184 |

Slovenia's loss is then 79%, against 8% by the formula. Income in 1e9, 1.51 at the opening; fuel is what its fuel industry makes, times the opening's:

| Month | Income, no section on | Fuel | Income, markdowns alone | Fuel | Income, the three | Fuel |
|---|---|---|---|---|---|---|
| 24 | -1.64 | 315 | 1.56 | 47 | -1.62 | 313 |
| 48 | -1.44 | 299 | 1.07 | 200 | -1.43 | 298 |
| 96 | -0.01 | 131 | 0.82 | 140 | 0.01 | 128 |
| 192 | 0.92 | 44 | 0.58 | 183 | 0.26 | 112 |
| 288 | 1.18 | 8 | 1.04 | 48 | 1.02 | 24 |
| 384 | 1.21 | 6 | 1.25 | 1 | 1.18 | 11 |

An industry with 0.07% of the country's jobs grows a hundredfold for orders that are not there. Without markdowns the glut lasts a decade, its owners lose more than the whole country earns, and the country then settles. With them the glut clears in two years and comes back every four years or so, for the whole century.

- A. Markdowns stay off by default until a country settles with them (#1932). Runs that switch them on keep them.
- B. They go on, and the test leaves out countries that are not at rest. It would then pass, over 29 countries at 0.920. But the test is frozen, and changing what it reads to admit a section that fails it is what law 2 forbids.
- C. They go on once Slovenia is cured. Two cures were tried and failed: hiring for no more than what sells (`section.output_target`), and makers of goods that can be stored held to a year's orders of stock.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1196

## Pass criteria

Fixed before the first run.

1. Every test of behaviour passes as it stands. A test that holds a number of the old default gets the new number or switches the section off, and each is listed below with the reason.
2. No tolerance and no band changes.
3. The gates of P3 and P5 that ran with the sections on stay as they are. Those that ran without them run again (listed below).

## Results

1. Met. On the fixtures and on the CI pack with the calibration of 26 December and today's tables, every test of behaviour passes as it stands. What changed in tests:

| Test | Change | Reason |
|---|---|---|
| `short_input_is_ordered_on_notional_output_...`, `assert_order_rule` | a local good is ordered at `LOCAL_REFILL` of its gap | they restate the order rule, which `section.local_refill` changes |
| `frictionless_unemployment_is_the_natural_rate` | of 54 rationed cells (5, 21) leaves and (8, 18) joins | the list holds cells of the old default; the assertion on unemployment is untouched |
| `dual_gradients_of_labour_...`, `smoothed_build_gradients_...` | `section.full_cost` off | full cost has a kink where a seller turns short; a gradient has no one value there |

2. Met: no tolerance and no band changed.
3. The first run, with all four on, failed one test of the CI pack, which D3 answers. With the three on every test of `benchmark`, `steady_state`, `price_level`, `sfc_ci`, `household_response` and `swings_report` passes on the CI pack. The P3 gate (`p3_gate_ci`) and the tariff against the reference model, without frictions and at the settled horizon (`p3_reference_ci`), pass with the three on, as they did with all four: the tariff agrees with the reference on all five outcomes at month 504. The full pack's P3 runs behind the verdict of 25 December (`tests/perf/p3-gate.md`) had the sections off and have not run again. That needs an owner-side run.

Stored results that move, first line of each (a run's state at month 0 holds the switches):

| File | Before | After |
|---|---|---|
| `tests/golden/p2-econ.txt` | `6586df66...` | `97e5350b...` |
| `tests/golden/p3-workbench.txt` | `40f13fd4...` (main, member 0) | `00ebb12f...` |
| `tests/golden/pack-ci-state.txt` | `209164ee...` | `6b60ccfe...` |

What this does to a calm run, CI pack, 50 years without a shock (output against the first month's, jobs and prices against the opening's):

| Month | Output, before | After | Jobs, before | After | Price levels by country, before | After |
|---|---|---|---|---|---|---|
| 12 | 0.9996 | 0.9996 | 0.9996 | 0.9996 | 0.9960 to 1.0046 | 0.9959 to 1.0048 |
| 60 | 0.9990 | 0.9990 | 0.9989 | 0.9989 | 0.9794 to 1.0109 | 0.9795 to 1.0112 |
| 120 | 0.9994 | 0.9994 | 0.9992 | 0.9992 | 0.9705 to 1.0189 | 0.9706 to 1.0190 |
| 240 | 1.0002 | 1.0002 | 0.9996 | 0.9996 | 0.9614 to 1.0257 | 0.9614 to 1.0257 |
| 600 | 1.0010 | 1.0010 | 1.0000 | 1.0000 | 0.9545 to 1.0273 | 0.9545 to 1.0273 |

The sections act on shortages and gluts, and a calm run has few.

## Spec changes

- 8.2, 7.4, 14, trade SPEC, `specs/SWITCHES.md`.
