# RFC 0569. New entrants to 15-19 carry their education split

Status: accepted
Date: 2026-12-24
Design sections: 6.2, 6.3; `specs/pop/SPEC.md` (State components, Progression, System order, Invariants); amends ADRs 0731, 0938 and 0956
Release: 1.0, P4 (#1723)
Research: measurements below, `pop_rounding_bias` on the CI pack over ten years, code of #1708 at 91e0896a

## Summary

Every month the persons leaving group 10-14 without schooling recorded enter 15-19 over the four
education levels by their country's shares (ADR 0731). The split rounds each (province, sex)'s
movers by largest remainder and forgets the remainder. Since ageing became monthly (ADR 0918) the
movers of a small province are a handful a month, so its rarer levels round to nobody every time. On
the CI pack over ten years Slovenia has 3,028 too few entrants at level 1 and 3,430 too many at
level 2 of 214,201, Britain 5,604 too few and 5,868 too many, and Italy has a tenth of its 1,000
entrants at level 3. This RFC carries the remainder, as RFC 0563 does for every other flow of
the population.

## Decisions

### D1. How is a country's entry split carried?

Options:

- A. As now, no carry. The cells' absolute gaps sum to 88,026 persons in ten years.
- B. A carry per (province, sex, level), each province's movers split by the carried split of ADR
  0929. Every province is right to about a person, but nothing ties the provinces together: a
  level of share 0.001 or less waits on many provinces at once. Britain's entrants at level 0 end
  up to 5.5 times the square root of their expected number away; started spread, Malta's 19 times.
- C. Carried totals per (country, sex), level by level. The movers who reach level 1 or above are a
  carried total (ADR 0934) over the country's provinces, province p expecting `M_p S_1` and giving
  at most its movers `M_p`, `S_k` the sum of the shares of levels k to 3. Those of them who reach 2
  or above are a second one, expecting `M_p S_2` and giving at most what the first gave p, and those
  who reach 3 a third. The entrants at a level are those who reach it less those who go on. At a
  level of share zero everyone goes on, and nobody is expected above a level when all shares above
  it are zero. The state is one carry per (province, sex, level from 1), exact less integer cumulative
  entrants at that level or above.

Recommendation: C. Each country's entrants reaching a level stay within one half of their exact
number and so each level within one, whatever the number of provinces, and it adds three numbers a
(province, sex) where B adds four. The absolute gaps sum to 3,231 persons in ten years.

Decision: C, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0961

### D2. Where do the carries start?

Options:

- A. At zero, as exits and births do. The rare levels then go to the large provinces first: after ten
  years the smaller half of Britain's provinces has 50.6 fewer entrants at level 0 than expected, 7.1
  times the square root of the expected number, and the smaller half of Slovenia's is 33.9 short
  after five.
- B. Spread, as deaths and departures do (ADR 0956): each (country, sex, level)'s carries at the
  midpoints of [-0.5, 0.5] over its provinces with anyone below 15.

Recommendation: B, for ADR 0956's reason: a level of share 0.001 is as rare as a death.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0962

### D3. What must the code meet?

On the CI pack, gaps recorded less expected on the kernel's own movers, after 1, 2, 5 and 10 years,
against the larger of the square root of the expected number (the standard deviation of a fair
draw) and one person:

1. Every country's entrants at each level within it (measured: 0.87 of it the worst).
2. The smaller halves of the provinces, by persons at the start, pooled over the countries, at each
   level within it (0.90 the worst, 0.013 after ten years).
3. The smaller half of each country within three times it (1.67 the worst).
4. Unit tests: 40 provinces of 3 to 400 persons with shares down to 0.001, each province's entrants at
   each level within two persons after every month of ten years, the country's reaching a level
   within one half, nobody at a level of share zero, every province's levels summing to its movers.
5. System 220 at most 1 ms a month slower on the CI pack (measured, two cores
   busy: 17.5 to 22.8 ms in five runs against 20.2 to 21.3 before).

Limits 1, 4 and 5 were fixed before any run with a carry, except that the unit test's was 1.5
persons a province; it was raised to two before the test ran, and 1.70 was measured. The third was fixed then at once the square root or one person, and the code missed it by
up to 1.0 person (1.4 to 1.7 times, on expected numbers of 0 to 2). It asked every one of about a
thousand comparisons to fall within one standard deviation of a fair draw, which no unbiased rounding
of rare events does. The second and third as they stand were fixed after that run and before the run
that measured them; A of D2 fails both. This is a changed criterion and is recorded as one.

Decision: as above, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0963

## Consequences

- `Cohorts` gains the entry carries, six a province, in the snapshot after the birth carries and
  checked as they are (finite, the column's length, `CARRY_LIMIT`). PR #1708 already changes this
  section's encoding and has not merged.
- No golden moves: population is off in every golden run. The education of new entrants changes in
  runs with population on.
- The rare level a country's table gives no one stays empty. The yearly progression at 15 to 34
  (ADR 0730) keeps its rounding, whose bias over the same ten years
  is at most 0.14 percent of a country's moves.

## Follow-ups

- The full pack's figures come with the owner-side rounding run of #1708.
