# RFC 0562. Migration and settlement moves carry their margins and draw who goes where

Status: accepted; D1 (ADR 0928) superseded by RFC 0563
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
  totals per choice-set entry against the exact flow;
- which cell's persons go to which destination is drawn by unbiased controlled rounding of the
  (cell, destination) table from a Philox stream, because every deterministic split tried biases
  the composition of the flows (finding 3).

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
- B. A carried split per choice-set entry against the exact flow. The origin's integer departures
  `U` (summed over its cells) and its exact departures `e = sum_c mu N_c (1 - s_oo)` are split
  over its destinations `d != o` with weights `w_d = s_od / (1 - s_oo)`. Each entry's carry `r_d`
  is its exact cumulative flow less its integer cumulative flow, and becomes
  `r_d + e w_d - C_d`. The integer totals `C_d` are a largest remainder to exactly `U` of the
  targets `U w_d + r_d - R w_d`, `R = sum_d r_d`: floors (none below zero), the rest one at a time
  to the largest residual, any surplus back from the smallest residual among entries with a
  positive allocation, ties to the lowest index.
- B0. B as first written: targets `U w_d + r_d`, the carry target less integer. The carries then
  track the rounded departures, not the exact flow. A cell expecting 0.5 departures a month
  departs 1 and 0 in turn, and if a destination's weight is 0.1 in the months with a departure and
  0.9 in the others, it gets 6 persons in 120 months against an exact 30, both carries ending at
  zero (review of PR #1727, reproduced by hand). The surplus rule as first written could also take
  a unit from an entry at zero (the review's five-entry example gives -1).
- C. Totals as the sum of the cells' own splits, with no total of their own. These miss pairs
  by up to 0.30% from sampling noise when the cells' splits are drawn (finding 4).

Recommendation: B. The targets sum to exactly `U`, and after the split the residual of entry
`d` is `r_d - R w_d`, with the new carries and the month's weights. So the largest remainder keeps
`|r_d - R w_d| < 1` whenever the targets below zero sum to more than -1 (floors in [0, 1), at most
one unit added to each). `R` changes each month by `e - U`, so it is the sum of the origin's
departure carries (ADR 0928) while no cell's count binds. In every month where the targets below
zero sum to more than -1, each entry's cumulative flow is then within `1 + |R| w_d` of its exact
flow: the origin's departure gap, at most one half person per cell, shared by weight, plus one
person. When they sum to -1 or less, the floors add more than one unit above the targets and the
surplus can leave an entry above one: the review of PR #1727 gives a state reached from zero carries
with `U = e = 1` and `R = 0` where one entry ends at 1.01. No bound is proven for those months, and
whether the excess can grow with the run is #1729. In the spike `|r_d - R w_d|` stayed within
1.05, above one only where the targets below zero summed to -1 or less, and `|r_d|` within 16.4,
the rest being `R w_d`, the origin's departure gap that finding 6 traces to the end carries of
emptied cells. For fixed weights a bound below one is
achievable (Tijdeman's chairman assignment; study, literature). Their sum is the origin's carried departures, so D1 and D2 agree.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23,
amended the same day on review before merge.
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
- D. Systematic sampling per cell on the totals, with a fix-up: each column above its total gives
  one unit at a time, drawn uniformly from its units, to the column furthest below. Biased: with
  row margins (1, 2) and column margins (1, 2), `E[X_00] = 8/27` where `1/3` is required, and the
  margins stay exact, so a margins-only test misses it (review of PR #1727). Exact enumeration
  confirms 8/27 and finds every entry biased in three of four small tables tried; 400,000 Philox
  draws give 0.2949, 52 standard errors below 1/3. Recorded as a negative result.
- E. Unbiased controlled rounding of the table `x_cd = R_c C_d / U` (Cox 1987; dependent rounding
  on the bipartite (cell, destination) graph, Gandhi, Khuller, Parthasarathy and Srinivasan
  2006; Doerr et al. 2006 for the matrix case), with `R_c` the cells' departures (D1) and `C_d`
  the destination totals (D2). Each entry is held exactly as its floor plus a fraction `f / U`,
  `f` an integer in [0, U). While an entry is fractional, a cycle of fractional entries is found by
  walking from the lowest-index row with one, each step to the lowest-index fractional entry not
  the one just used (every row and column with a fractional entry has a second, as its fractions
  sum to a whole number). Around the cycle `alpha` is added to and subtracted from the entries in
  turn with probability `beta / (alpha + beta)`, or `beta` the other way, `alpha` and `beta` the
  largest moves that keep every entry within its floor and ceiling. The draw is an integer uniform
  on [0, alpha + beta) by rejection from system 227's stream for (tick, origin).

Recommendation: E. Every step leaves each entry's expectation and both margins unchanged and makes
at least one entry whole, so each entry ends at its floor or ceiling, both margins are exact and
each entry's expectation is `R_c C_d / U`. Exact enumeration of every branch, in rational
arithmetic, confirms this on 43 small tables (1,030 branches), and 400,000 Philox draws agree
within 1.7 standard errors. On the CI pack over 10 years, groups are 1.14% rms against 1.33% for
D and 1.98% for C, every allocation entry was its floor or ceiling with both margins exact, and
the mean signed group error is within 1.7 standard errors of zero. It costs one draw per
step, 1,401 steps per origin a month on average, and the migration step took 7.1 times as long
as under D in the spike (657 ms against 93 ms a tick, release, one thread), so the criterion
fixed before the run failed on its cost limit of two (Tests). D is cheaper but biased,
the origins stay independent for a parallel loop, and the cost is a matter for the code PR's fast
stage. Every draw is a function of (seed, tick, system 227, the stream's kind, origin, draw index),
the draw index set by the fixed walk order, so the step stays thread-count independent
(ADR 0097).

Decision: E, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-23,
replacing D on review before merge.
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
  - the country's irregular total is `min(R, max(0, round(z R + k)))` of its rejected `R`, with
    a carry `k` per destination country held to [-0.5, 0.5], split over the entries by the
    carried split on their rejected, each entry capped at its rejected count, with an irregular
    carry per entry (the review's example: rejected (0, 2, 2) then (1, 3, 0) at `z = 0.2` gives
    the uncapped split's one unit to the entry with none rejected);
  - within an entry, the admitted, irregular and staying applicants are drawn from its cells by
    the controlled rounding of D3, on the table of its cells' applications by the three totals.

  Under a cap the carried split gives a unit only to an entry below its cap and floors are
  capped; the caps sum to at least the total, so the split exists.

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
    their counts, with a carry per (province, class); in a province whose three classes are all
    empty the weights are equal, as `Settlement::sync_totals` does now. The total is integer and
    exact, so `e = U` and `R` stays zero.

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
- An origin's cumulative flow to each destination stays within one person of its exact
  expectation plus its weight's share of the origin's departure gap, `|r_d - R w_d| < 1`, over
  120 months, with weights alternating 0.1 and 0.9 against departures alternating 1 and 0 (the
  review's example), and with constant weights. The surplus never takes a unit from an entry at
  zero (the review's five-entry example). A split whose targets below zero sum to -1 or less
  (the review's eight-entry state) reports its largest `|r_d - R w_d|`, with the bound set by
  #1729.
- The allocation keeps both margins exactly and every entry at its floor or ceiling. On small
  tables, the exact enumeration of every branch gives each entry's expectation `R_c C_d / U` in
  rational arithmetic, among them margins (1, 2) and (1, 2), where the fix-up gave 8/27.
- With a binding cap, admitted persons equal the room. Irregular migration from applications of
  one person each, at `z = 0.1`, records its expectation within one half per destination
  country, and no entry gets more irregular migrants than its rejected applicants.
- Settlement: a province whose classes are all empty takes its first persons in equal shares.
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

  After the review replaced D3's fix-up and D2's targets, a second criterion was fixed before the
  replacement's first run, on the same pack, years, stand-ins and seed (N0 to N7 in the spike's
  header). Results:
  - N0, exact enumeration and Monte Carlo on small tables: met (above, D3);
  - N1, world departures within 0.001% and countries of at least 100,000 persons within 0.05%:
    met, +0.0002% and Malta +0.029%;
  - N2, country pairs of at least 1,000 exact persons within 0.1%: met, 0.074%;
  - N3, world cross-border flows by sex and education within 0.05%: met, 0.007%;
  - N4, groups at most 1.98% rms with a mean signed error within 3 standard errors of zero: met,
    1.14% rms, mean +0.154% against 3 standard errors of 0.275%;
  - N5, departure carries in [-0.5, 0.5] and `|r_d - R w_d| < 2`: met, 0.5 and 1.05;
  - N6, conservation, floor or ceiling with exact margins, and a rerun equal bit for bit: met;
  - N7, the migration step at most twice the fix-up's time: failed, 7.1 times.

  The criterion is recorded as failed on N7 and is not changed after the run.
- Goldens: none move. Migration and settlement are off in every golden run.

## Follow-ups

- #1725: the code, before D1 (ADR 0109) is fitted or migration is wired.
- #1726: ADR 0914's deaths share the bound of finding 6 when a cell dies out. Measure it on the
  full pack with #1698's harness before changing anything.
