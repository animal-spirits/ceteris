# RFC 0450. Capital by asset class, switched on from a run

Status: accepted
Date: 2026-12-11
Design sections: 7.4, 14.2, 17
Release: 1.0, P5 (#534, ordered by #1094)
Research: [Capital by asset class: which classes, how long they take to build and how fast they wear out](../docs/research/capital-asset-classes-2026-12-11.md)

## Summary

RFC 0449 made the capital pipeline buy its goods, with one schedule for each enterprise's whole
investment bundle. ADR 0204 asks for capital by asset class with its own time to build and
depreciation, and #534 asks for the switch to be turned on from a run. This RFC decides the
classes and how an order is split over them (D1), and each class's stages, mean time to build,
depreciation and permit lag (D2). The tick-0 edit `section.capital` builds both classes. On the
calibrated CI pack, over ten years, it keeps sampled real output at 0.9975 to 1.0078 of the switch
off (the largest gap +0.78% at tick 2) and the sum of posted prices within +2.9%.

## Decisions

### D1. Which asset classes, and how does an order reach them?

Options:

- A. Two classes: structures, the Construction good, and equipment, every other good. Each
  enterprise's order is split by the cost of each class's goods in its mix at switch-on buyer
  prices, each class's mix rescaled so a unit costs a unit; each class fills from its own goods;
  production reads the sum of the classes' stocks at switch-on prices. The classes ADR 0204 sized
  the memory for, and the only split the ten goods support.
- B. ADR 0204's full list (machinery and equipment, structures, ICT and software, dwellings,
  public capital): transport equipment and ICT sit inside goods 6 and 9 with other machinery and
  services, so the split would need GFCF by asset per country, which the pack does not hold;
  dwellings and public capital have their own ADRs (0040, 0042).
- C. One class, as RFC 0449 left it: one schedule cannot give structures two years and equipment
  months, and one depreciation rate cannot be both PWT's 2% and 15%.

Recommendation: A, because it is the split the data support, matches ADR 0204's memory sizing, and
keeps a construction shortage from slowing equipment.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0617

### D2. Each class's schedule and depreciation

Options:

- A. Structures: k 3 stages, mean time 24 months (Koeva 2000; Del Boca, Galeotti, Himmelberg and
  Rota 2008), 2% a year. Equipment: k 1 stage, mean time 6 months (inside the one-year window of
  Del Boca et al.), 15% a year (PWT, Inklaar, Woltjer and Gallardo Albarran 2019). Permit lag 0:
  Koeva's two years count from the announcement and so include the permit time; the per-country
  Doing Business lag is a marked shortcut (#1186). Monthly rates compound to the annual ones.
- B. As A with Kydland and Prescott's (1982) four quarters for both classes: the average stock's
  lag, too short for structures and too long for equipment.
- C. As A with Doing Business permit days added to the structures lag: counts the permit time
  twice while T is Koeva's announcement-to-completion figure, and the pack holds no permit table.

Recommendation: A, because each value is the class's measured lead time or PWT's rate, and none is
counted twice.

Decision: A, under Antonio's standing rule (law 9, ADR 0528), 2026-12-11.
Row: ADR 0618

## Pass criteria

Fixed before the build: with the switch off the goldens do not move; one class gives RFC 0449's
pipeline bit for bit; with two classes each class runs on its own schedule and goods, a stock-out
of one class's goods slows only that class, the classes' orders sum to RFC 0449's order, and the
capital section survives a snapshot round trip; twelve months of each monthly depreciation rate
give the annual rate to 1e-14; `section.capital` moves the CI pack's economy and refuses a world
with no Construction good or no investment demand. Drift of the CI pack over ten years is a
measurement, reported in the study, not a criterion.

## Spec changes

- spec/07 7.4: two classes and how the order splits (ADR 0617), their schedules (ADR 0618), and
  `section.capital` turning them on.
- spec/14: `section.capital` builds the two classes and refuses without a Construction good or
  investment demand.
- spec/17: P204 to P208 for the stages, mean times and permit lag; P10 gives the two classes'
  rates within ADR 0204's 1 to 35%.
- specs/money/SPEC.md: the pipeline is bounded by two classes.
