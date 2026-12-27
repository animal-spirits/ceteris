# RFC 0555. The population kernel's monthly deaths and births carry their rounding remainders

Status: accepted; D1 and D2 (ADRs 0914, 0915) superseded by RFC 0563
Date: 2026-12-22
Design sections: 6.2; `specs/pop/SPEC.md` (State components, Mortality, Fertility, RNG, Open questions)
Release: 1.0, P4 (#1696; found under #1695)
Research: [Rounding the population kernel's monthly deaths and births without bias](../docs/research/pop-rounding-carry-2026-12-22.md)

## Summary

The kernel rounds each month's deaths per (province, band) and each province's births with no
remainder carried, so a cell whose monthly expectation is under one half records nothing all
year and one between one half and one and a half records one every month. On the full pack of
#1673 this alone moves 40 countries' 2000 CDR by more than ADR 0898's 0.5 per 1000 (Slovenia
-1.79), and five small countries record no deaths in 2000 (study, finding 2). The largest
remainder split also gives a small province's single monthly birth to the male cell every month
(finding 3). This RFC carries each cell's remainder from month to month, as ageing's residue
does, so every cell's cumulative flow stays within one half of its exact expectation. No golden
moves: population is off in every golden run (measured with the code, 2026-12-23).

## Decisions

### D1. How are a month's deaths rounded?

Options:

- A. As now: per (province, band), `round(sum of exact)` split over sex and education by largest
  remainder, nothing carried. Biased in small cells (study, findings 1 to 3).
- B. Per cell, with a carry: each (province, band, sex, education) cell dies
  `min(N, max(0, round(N q + carry)))`, `round` half away from zero, and keeps
  `carry + N q - deaths` as its carry, clamped to [-0.5, 0.5].
- C. Stochastic rounding from a seeded stream per cell: unbiased in expectation, adds variance,
  a random stream and draw-order sensitivity (finding 5).

Recommendation: B, because it removes the bias exactly and deterministically with no random
stream, cell by cell, as the age residue does (finding 4); A is the bias and C trades it for
noise.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0914

### D2. How are a month's births rounded and split by sex?

Options:

- A. As now: per province `round(exact)`, split 105 to 100 by largest remainder, nothing carried.
- B. Per (province, sex), with a carry: births of sex s are `max(0, round(B s_s + carry_s))`, B the
  province's exact births and s_s the sex's share of 105 to 100, the carry keeping the
  difference; newborns enter band 0, education 0, as now.
- C. Stochastic rounding, as D1 C.

Recommendation: B, for the reasons of D1; it also ends the male bias of a small province's
single monthly birth (finding 3).

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0915

### D3. How are the carries held?

Options:

- A. `f64` per cell and per (province, sex), zero at the start of a run, encoded in the snapshot
  after the age residues; 6.2 MB more state on the full pack (finding 6).
- B. Fixed-point integers: smaller, but the quantum brings back a bias of up to one quantum a
  month.

Recommendation: A, because the kernel computes the exact expectation in `f64` and a quantised
carry would not be exact; the state stays deterministic and thread independent, each carry
updated by its own province's step.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-22.
Row: ADR 0916

## Spec changes

- `specs/pop/SPEC.md`, State components: rows for the death carry and the birth carry (ADR 0916).
- `specs/pop/SPEC.md`, Mortality: deaths per cell with the carry (ADR 0914).
- `specs/pop/SPEC.md`, Fertility: births per sex with the carry (ADR 0915).
- `specs/pop/SPEC.md`, RNG and Open questions: question 1 closed by ADRs 0914 and 0915.

## Tests

- A province expecting 0.3 deaths a month in one cell records 3 or 4 deaths over a year, and
  its cumulative deaths stay within one half of the exact expectation every month.
- A province expecting 0.4 births a month has 4 or 5 births in a year, about as many of each sex
  as 105 to 100 gives, within one per sex.
- Where the cap or the zero floor binds the carry stays within [-0.5, 0.5], and a cell refilled
  after it empties keeps its cumulative deaths within one half of their expectation over the
  months where neither binds.
- The carries round-trip through the snapshot and are equal across thread counts; state and
  journal hashes bit-identical across runs and thread counts.
- Goldens: none move, as population is off in every golden run; on the CI pack's first year with
  population on, deaths move from 44,849,170 to 44,855,875 and births from 107,090,095 to
  107,089,862 (`population_ci`).

## Follow-ups

- Education progression (yearly) and the migration and settlement moves round by largest
  remainder without a carry; measure their bias before changing them (#1698).
- #1695: ADR 0898's criterion is reported again on the full pack after this and the ageing
  change land.
