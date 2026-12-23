# RFC 0562. Migration and settlement moves carry their margins and draw who goes where

Status: accepted
Date: 2026-12-23
Design sections: 6.5; `specs/pop/SPEC.md` (State components, Migration, System order, RNG, Invariants, Open questions)
Release: 1.0, P4 (#1722; measured under #1698, PR #1724)
Research: [Rounding migration and settlement moves without bias](https://claude.ai/artifact/DgHrHRzgexr3xXM9RAzvE2)

## Summary

System 227 rounds `round(mu N)` movers per origin cell and splits them over the choice set, the
origin itself included, by largest remainder, with nothing carried. On the CI pack over 10 years
at stand-in parameters, world departures fall 0.31% short of their exact flow, Malta's by 42.9%
and Slovenia's by 20.7% (PR #1724). Each (origin country, destination country, sex, education)
group is 60% off by root mean square (study, finding 1). A fit of D1 (ADR 0109) to the 2000-2010
bilateral stocks would absorb this into nu and the moving costs. This RFC settles the rounding
before D1 is fitted or wired:

- the margins carry their remainders as ADRs 0914 to 0916 do: departures per cell, destination
  totals per choice-set entry;
- which cell's persons go to which destination is drawn by systematic sampling from a Philox
  stream, because every deterministic split tried biases the composition of the flows (finding 3).

Settlement (system 229) and admission rationing follow the same rule. The code goes in a later
PR. No golden moves, as migration and settlement are parked and off in every golden run.

## Decisions

### D1. How are a month's departures from an origin cell rounded?

Options:

- A. As now: `round(mu N)` movers, split over every member of the choice set with the stay, by
  largest remainder, nothing carried. World -0.307%, Malta -42.9% (finding 1).
- B. Option 1 of #1722: movers carried per cell, the split including the stay carried per
  (origin, destination). +0.0002% in the world, but it carries a stay column no flow reads.
- C. Departures carried per cell, the stay implicit: each (origin province, cell) departs
  `min(N, max(0, round(mu N (1 - s_oo) + k)))`, `round` half away from zero, `s_oo` the stay
  share, with a carry `k` that becomes `mu N (1 - s_oo) + k - departures`, held to [-0.5, 0.5].
  The cell's stayers are the rest. World +0.0002%. Malta +0.022% and Slovenia +0.015%, inside
  the half-person bound per cell (findings 2 and 6).
- D. Option 3 of #1722: no cell rounding, the (origin, destination) totals carried and
  apportioned back over cells. Country totals within 0.001%, but the composition is 306% off at
  worst (finding 3).
- E. Binomial departures from a Philox stream. Unbiased, but 21 countries are outside 0.01% from
  sampling noise alone (finding 5).

Recommendation: C. Each cell's cumulative departures stay within one half person of their exact
expectation, deterministically and with one carry per cell, as deaths do under ADR 0914. It
leaves no stay column. Option 2 of #1722 without a carry was measured too: still -6.5% in Malta.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0928

### D2. How are an origin's departures split into destination totals?

Options:

- A. Largest remainder per cell with nothing carried, as now: country pairs up to 100% off.
- B. A carried split per choice-set entry: the origin's integer departures `U` (summed over its
  cells) are split over its destinations `d != o` with weights `w_d = s_od / (1 - s_oo)`. The
  split is a largest remainder of the targets `U w_d + r_d` to exactly `U`: floors (none below
  zero), the rest one at a time to the largest residual and any surplus back from the smallest,
  ties to the lowest index. `r_d` becomes target less integer. Pairs within 0.073% (finding 4),
  carries within 1.05 in the spike.
- C. Totals as the sum of the cells' own splits, with no total of their own. These miss pairs
  by up to 0.30% from sampling noise when the cells' splits are drawn (finding 4).

Recommendation: B. The bilateral totals D1 is fitted to then stay within a bound of their exact
flow that does not grow with the run: within 1.2 persons per entry in the spike. For fixed
weights a bound below one is achievable (Tijdeman's chairman assignment; study, literature).
Their sum is the origin's carried departures, so D1 and D2 agree.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0929

### D3. Which cells' persons go to which destination?

Options:

- A. A deterministic carried split per cell, the carry per entry shared across cells. In fixed or
  shuffled cell order, or with randomly phased carries, groups are up to 70% to 77% off, because
  large cells fill destinations by floors and small cells take the rare destinations' leftover
  units (finding 3).
- B. Overlap of the cells' arcs with the destinations' arcs on a circle at a random shift.
  Unbiased with exact margins, but lumpy: 8.6% rms by group.
- C. Multinomial draws per cell: unbiased, 2.0% rms by group, but the totals lose D2's bound.
- D. Systematic sampling per cell on the totals, with a fix-up. Each cell's departures are
  split over the destinations by systematic sampling on the integer totals of D2. The start is
  drawn from system 227's stream for (tick, origin), in cell order. Each entry is then the floor
  or ceiling of `R_c C_d / U`. Each column above its total then gives one unit at a time to the
  column furthest below its own (ties to the lowest index), the unit drawn uniformly from the
  column above's units in cell order. World cross-border flows by sex and education are within
  0.016%, groups 1.3% rms, pairs within D2's total (finding 4).
- E. Dependent (controlled) rounding of the matrix `R_c C_d / U` (Doerr et al. 2006): exact
  margins and unbiased entries without a fix-up, at a higher cost per origin.

Recommendation: D. It is unbiased, its noise is below that of multinomial sampling, and it keeps
D1's and D2's margins exactly. It costs about 0.3% as many fix-up moves as departures, and its
sampling pass needs no sort. E is the refinement if a later measurement needs smaller noise.
Every draw is a function of (seed, tick, system 227, the stream's kind, origin, draw index), so
the step stays thread-count independent (ADR 0097).

Decision: D, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0930

### D4. How are capped admissions and irregular migration rounded?

Options:

- A. As now: `proportional` and the irregular share `z` of the rejected round per
  (origin, cell, destination) application by largest remainder, nothing carried
  (`admission.rs:70, 107`). Applications are mostly below one person, so `z r` rounds to none
  and irregular migration vanishes (finding 7).
- B. Carried margins with a drawn interior, as D2 and D3:
  - when a destination country's room binds, its integer room is split over the choice-set
    entries applying to it by D2's carried split on their exact rationed admissions, each entry
    capped at its applications, with an admission carry per entry;
  - the country's irregular total is `max(0, round(z R + k))` of its rejected `R`, with a carry
    `k` per destination country held to [-0.5, 0.5], split over the entries by the carried split
    on their rejected, capped at them, with an irregular carry per entry;
  - within an entry, the admitted and irregular applicants are drawn from its cells by systematic
    sampling, as D3, the rest staying.

Recommendation: B, for consistency with D1 to D3. Admissions are uncapped in every current run,
as Q_d has no data, so B is decided on D3's evidence and is tested in the code PR with a binding
synthetic cap.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0931

### D5. How are settlement's class moves and class rescale rounded?

Options:

- A. As now: `round(mu N)` per class and a largest remainder over the classes with the stay, and
  the monthly rescale of each province's split to its cohort total by largest remainder, nothing
  carried. Biased by +0.03 per mille at stand-ins; the same class takes the rescale's extra person
  each month (finding 7).
- B. As D1 and D2:
  - each (province, class) departs `min(N, max(0, round(mu N (1 - s_cc) + k)))` with a carry per
    (province, class);
  - departures are split over the other two classes by D2's carried split with a carry per
    (province, origin class, destination class);
  - the rescale is D2's carried split of the province total over the classes in proportion to
    their counts, with a carry per (province, class).

  A class has no cells inside it, so no draw is needed.

Recommendation: B, for consistency. It bounds each class's cumulative flow within the bounds of
D1 and D2.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0932

### D6. How are the carries held?

Options:

- A. As ADR 0916: `f64`, zero at the start of a run, encoded in the snapshot sections of systems
  227 and 229; a decode refuses a carry outside its range. On the full pack this adds:
  - 6.2 MB of departure carries and 0.55 MB of split carries (at 16 destinations);
  - 1.2 MB of admission carries;
  - 0.44 MB for settlement.
- B. Carries started at random phases: measured no better (+0.029% in Malta against +0.028%,
  finding 6).
- C. Fixed-point carries: smaller, but a quantised carry brings back a bias of up to one quantum
  a month (RFC 0555, D3).

Recommendation: A, as RFC 0555 decided for deaths and births.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23.
Row: ADR 0933

## Spec changes

- `specs/pop/SPEC.md`, State components: rows for the departure, split, admission and settlement
  carries (ADRs 0928, 0929, 0931 to 0933).
- `specs/pop/SPEC.md`, Migration: departures, destination totals and the drawn allocation
  (ADRs 0928 to 0930), capped admissions (ADR 0931), settlement moves and rescale (ADR 0932).
- `specs/pop/SPEC.md`, System order: steps of systems 227 and 229 (ADRs 0928 to 0932).
- `specs/pop/SPEC.md`, RNG: system 227 draws (ADR 0930).
- `specs/pop/SPEC.md`, Invariants: carried rounding extended to the moves (ADRs 0928, 0929,
  0932).
- `specs/pop/SPEC.md`, Open questions: question 1 records the CI-pack figures and closes for the
  moves.

## Tests

The code PR (to be filed: "pop: carried margins and a drawn split for migration, admissions and
settlement (RFC 0562)") lands these tests:

- A cell expecting 0.3 departures a month has 3 or 4 in a year, and its cumulative departures
  stay within one half of their exact expectation.
- An origin's cumulative flow to each destination stays within 2 persons of its exact
  expectation over 120 months, and every split carry within (-2, 2).
- The allocation keeps both margins exactly. Over many seeds, each cell's mean flow to each
  destination converges to `R_c C_d / U`.
- With a binding cap, admitted persons equal the room. Irregular migration from applications of
  one person each, at `z = 0.1`, records its expectation within one half per destination
  country.
- Settlement: each (province, class)'s cumulative departures and rescaled count stay within the
  same bounds.
- Carries round-trip through the snapshot. State and journal hashes are bit-identical across
  runs and at 1, 3 and all threads.
- The measurement of PR #1724 on the CI pack over 10 years at stand-ins:
  - world departures within 0.001%;
  - every country of at least 100,000 persons within 0.05%;
  - every country pair of at least 1,000 exact persons within 0.1%;
  - world cross-border flows by sex and education within 0.05%.

  The spike gave +0.0002%, 0.022%, 0.073% and 0.016%. These limits were set after the spike, by
  this RFC. The spike's criterion, fixed before its first run, failed on two counts:
  - C1 wanted every country of at least 100,000 persons within 0.01%, and Malta (+0.022%) and
    Slovenia (+0.015%) were outside. The gap is the end carries of cells the departure empties,
    which are bounded at one half person each.
  - C3 wanted every (pair, sex, education) group of at least 1,000 persons within 1%, and 48 of 154
    were outside. Multinomial noise alone gives 8.3% there.

  The study records both results.
- Goldens: none move. Migration and settlement are off in every golden run.

## Follow-ups

- #1725: the code, before D1 (ADR 0109) is fitted or migration is wired.
- #1726: ADR 0914's deaths share the bound of finding 6 when a cell dies out. Measure it on the
  full pack with #1698's harness before changing anything.
