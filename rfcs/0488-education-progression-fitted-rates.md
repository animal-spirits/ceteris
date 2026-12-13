# RFC 0488. Education progression: rates fitted to the reconstruction's five-year change

Status: accepted
Date: 2026-12-13
Design sections: 6.3, 17 (P164); specs/pop/SPEC.md State components, Pack tables, Education progression, Invariants; ADRs 0032, 0720, 0722, 0724, 0725, 0726, 0727
Release: 1.0, P4 (#1371, for #949)
Supersedes: ADRs 0725 and 0726 (RFC 0486 D1 and D2), before either was implemented

## Summary

RFC 0486 turned each five-year progression ratio of `econ_progression` (ADR 0720) into a yearly
rate by a closed form (ADR 0725) and split band 10-14's outflow on entry to 15-19 by the 10-14
row itself (ADR 0726). The review of PR #1378 found that neither reproduces the data under the
kernel's yearly ageing of a fifth of a band (ADR 0722):

- The closed form reproduces a steady cohort's attainment by 35 for one transition, not the
  five-year change the ratios measure. With `rho_{15-19,1} = 0.75` and every other ratio zero,
  the 1995 15-19 stock reaches 0.569 by 2000 under ADR 0725, not 0.75.
- The ratio's numerator (ADR 0720) is all new attainment of k or above, including people who
  were below k - 1 in 1995 and passed through it. ADR 0725 reads it as moves out of k - 1 alone,
  so with several transitions the realised ratio exceeds the input.
- The 10-14 row is the 2000 15-19 stock's ratio `S_k / S_{k-1}`. Used as the entry split, the
  15-19 rates then act on entrants who already hold the band's mid-band attainment, so the band
  holds more than the data.

This RFC replaces both with rates and an entry split the builder fits so the kernel reproduces
the reconstruction, and corrects one test statement of RFC 0484. Nothing of ADRs 0725 and 0726
was built: `pop.rs` still applies the raw ratios and the progression builder is not written.

## Decisions

### D1. How do the 1995 to 2000 changes become kernel rates?

Let `m_{b,k}` be the yearly probability of moving `k - 1 -> k` in band b (15-19 to 30-34). On
an ageing tick progression runs first, from the top level down so a person moves at most one
level a year, then ageing. Attainment above 34 is fixed.

Options:

- A. Fitted rates. For each country and sex the builder finds `m_{b,k}` so that the kernel's
  own step, run five years without deaths on the reconstruction's 1995 stock of band a by
  level, gives that stock the 2000 attainment the ratios imply,
  `T_{a,k} = S_k(1995, a) + rho_{a,k} (S_{k-1}(1995, a) - S_k(1995, a))`, at every k, for
  a = 15-19 to 30-34. A band-a stock ages through bands a and older, and its attainment at k or
  above depends on `m_{.,1..k}` only, so the rates solve from band 30-34 down and within a band
  from k = 1 up, each a monotone one-dimensional root, bisection to 1e-12. A target that no
  rate in [0, 1] reaches takes the nearer bound, counted in the build log. The table keeps the
  ratios as the record and adds the rates.
- B. ADR 0725's closed form, `q = 5 s / (1 + 4 s)` with rows acting half in their band and half
  in the next. Misses the five-year change and double counts pass-through, as above.
- C. The closed-cohort rate `s^(1/5)` per band. Exact only for a cell nobody leaves.

Recommendation: A. It is the only option under which the kernel reproduces the data it is
built from, the reconstruction's 1995 to 2000 change, under the kernel's own ageing, for every
combination of transitions. A prototype reproduces the 0.569 of B on the example above and
fits A to rounding. The fit runs once in the builder: 4 bands, 3 levels, 60 bisection steps,
each a five-year run of one band stock, per country and sex.

A country outside the reconstruction has no 1995 stock to fit on; it takes the ratios and rates
of its cohort donor (ADR 0727), replacing ADR 0720's subregion average, so its progression and
its cohort structure come from one country.

The response f (P164) scales each yearly rate, `min(m f, 1)`; f = 1 reproduces the data and
f = 0 freezes attainment.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0730 (supersedes ADR 0725; amends ADR 0720's fallback)

### D2. How do people enter 15-19?

Options:

- A. A fitted entry split. Band 10-14's yearly outflow (all at level 0) enters 15-19 at levels
  0 to 3 with shares `1 - r_1`, `r_1 (1 - r_2)`, `r_1 r_2 (1 - r_3)`, `r_1 r_2 r_3`, largest
  remainder. The builder fits `r_k`, from k = 1 up by bisection, so that the stationary stock
  of 15-19 under constant inflow, the fitted 15-19 rates and the yearly ageing of a fifth has
  the reconstruction's 2000 15-19 attainment `S_k(2000, 15-19)`. f scales `r_k` as it scales
  the rates.
- B. ADR 0726: the 10-14 row itself as the split. The band holds more than the data.
- C. No split: everyone enters at none and the 15-19 rates do all the moving, leaving the band
  with too little primary education.

Recommendation: A. The entrants arrive with the attainment the band's stock needs once its own
rates have acted, so 15-19 holds the reconstruction's attainment and nothing is counted twice.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0731 (supersedes ADR 0726)

## Wording fix (no decision)

- RFC 0484 Tests: a stationary open band fed a yearly inflow I holds `I / (1 - exp(-1 / e100))`
  persons just after the ageing tick and its yearly deaths equal I. RFC 0486 compared deaths
  with `l_100`; the inflow equals `l_100` only where the bands below reproduce the life table,
  which the yearly ageing of a fifth of a band does not, so the test checks the band's own
  identity.

## Spec changes

- specs/pop/SPEC.md State components: progression as fitted yearly rates by band, the donor's
  for a country outside the reconstruction.
- specs/pop/SPEC.md Pack tables: `econ_progression` keeps `rho_1..3` and adds `rate_1..3`.
- specs/pop/SPEC.md Education progression (A3): D1 and D2 replace ADRs 0725 and 0726.
- specs/pop/SPEC.md Invariants: the fit reproduces the reconstruction, 1e-9.
- spec/17 P164: the prior is the fitted rates at f = 1.

## Code changes

- #949 progression builder: reads the reconstruction's 1995 and 2000 rows, fits the rates and
  the entry split (D1, D2), writes `econ_progression` with country, sex, start band 2..6, the
  ratios `rho_1..3` and the rates `rate_1..3` (band 2: `r_k`; bands 3..6: `m_{b,k}`), and logs
  clamped ratios and rates.
- `pop.rs`: `Progression` holds the rates by band and the entry split; on an ageing tick
  progression runs from the top level down before ageing, and the 10-14 outflow splits on
  entry to 15-19. Population is off in every run, so no golden moves.

## Tests

- Reconstruction: a fixture country with non-zero ratios in every band and transition; the
  kernel run five years without deaths from each 1995 band stock gives `T_{a,k}` within 1e-9
  at every k (`fitted_rates_reproduce_the_five_year_change`).
- Entry: the stationary 15-19 stock under the fitted split and rates gives the 2000 15-19
  attainment within 1e-9 (`the_entry_split_reproduces_15_19`).
- A target out of reach takes the bound and is counted.
- One level a year: with every rate 1, a person at none is at level 1 after one tick.
- f = 1 reproduces the fixture; f = 0 freezes attainment; `m f` is capped at 1.

## Not decided here

- How f responds to spending and income (P164 calibration, Branch A).
