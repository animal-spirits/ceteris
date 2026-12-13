# RFC 0486. Education progression: yearly rates from five-year ratios, and the entry into 15-19

Status: accepted; D1 and D2 (ADRs 0725, 0726) superseded by RFC 0488 before implementation
Date: 2026-12-13
Design sections: 6.3, 17 (P164); specs/pop/SPEC.md State components, Pack tables, Mortality, Education progression; ADRs 0032, 0717, 0720, 0723, 0724
Release: 1.0, P4 (#1371, for #949)

## Summary

`econ_progression` (ADR 0720) holds five-year ratios: for a start band a (10-14 to 30-34 in
1995) and a level k, the share of the cohort at level k - 1 that reached level k or above by
2000, when the cohort is in band a + 1. Start band 10-14 is different: its ratio is the 2000
15-19 cohort's stock ratio S_k / S_{k-1}, since the reconstruction does not classify ages under
15. The kernel (`pop.rs`) applies one ratio per sex and transition, `min(rho f, 1)`, on every
yearly ageing tick, to bands 15-19 to 30-34. So a five-year ratio is applied as a yearly one,
the ratios have no band, and start band 10-14 has no defined use. This RFC fixes how the rows
become yearly per-band rates, how the 10-14 row enters, and folds four wording fixes the review
of RFCs 0483 and 0484 found.

## Decisions

### D1. How does a five-year ratio become a yearly rate?

The kernel ages a fifth of each cell a year (ADR 0722), so the time a person spends in a band
is geometric with mean five years, not exactly five. Let P be the five-year probability of
moving `e -> e + 1` in a band (after D2 and the response f) and s = 1 - P.

Options:

- A. A flow-through rate. On each ageing tick progression runs first, then ageing. The yearly
  probability of staying at the level is `q = 5 s / (1 + 4 s)`, so that of an entry cohort
  the share leaving the band without moving is `sum_d (1/5)(4/5)^(d-1) q^d = q / (5 - 4 q) = s`
  exactly. The yearly share moved is `1 - q`.
- B. The closed-cohort rate `q = s^(1/5)`: five yearly steps on a closed cell reproduce P.
- C. A five-yearly step: P applied whole once every five years.

Recommendation: A. The ratio measures what share of a cohort moved while it passed through the
band, and under the kernel's own ageing A reproduces that share exactly for every entry cohort,
so a cohort's lifetime attainment matches the reconstruction's. B is exact only for a cell
nobody leaves; under geometric ageing it moves too few: P = 0.1, 0.3, 0.5, 0.8 come out as
0.096, 0.27, 0.426, 0.655. C makes attainment jump every fifth year and runs on a clock the
ageing does not share. A is a closed form, one division per rate, computed once per country
and sex when the table loads and again only when f changes.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0725

### D2. Which band does each row act in, and how does the 10-14 row enter?

Write s_a = 1 - rho_a for start band a = 3..6 (15-19 to 30-34) and a transition k. The 1995 to
2000 interval runs from the middle of band a to the middle of band a + 1, so half of each row
falls in band a and half in band a + 1.

Options:

- A. Entry split and halves. The 10-14 row splits the yearly outflow of band 10-14 (all at
  education 0) across levels on entry to 15-19: shares `1 - r1`, `r1 (1 - r2)`,
  `r1 r2 (1 - r3)`, `r1 r2 r3`, with `r_k = min(rho_{2,k} f, 1)`, largest remainder so the
  counts sum to the outflow. In bands 15-19 to 30-34 the five-year probability of staying is
  `S_3 = sqrt(s_3)`, `S_4 = sqrt(s_3 s_4)`, `S_5 = sqrt(s_4 s_5)`, `S_6 = sqrt(s_5) s_6` (the
  second half of the 30-34 row, ages 35 to 37.5, folds into 30-34 since attainment above 34 is
  fixed), and P = 1 - S before f.
- B. Entry split as A; row a acts whole in band a.
- C. No entry split: the 10-14 row acts in band 15-19, `S_3 = s_2 sqrt(s_3)`, the rest as A.

Recommendation: A. The 10-14 row is a stock, the attainment of 15-19 year olds at the middle
of the band, and most of the move into level 1 (below secondary) happens before 15, so entrants
should arrive with it. The halves put each later move where the interval says it happens, and
the products give `S_3 S_4 S_5 S_6 = s_3 s_4 s_5 s_6`, so a person entering 15-19 at level
k - 1 reaches k by 35 with the reconstruction's chance. B gives the same lifetime but moves each step about two and a
half years early. C starts every 15 year old at none, so the band's stock holds too little
primary education for as long as the run lasts.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0726

### D3. Which donor do countries outside the reconstruction take for cohorts?

ADR 0724 says "P2's donor". P2's donor rule (`econ/people.rs`: same World Bank region, closest
log GDP per person) runs over every country with education data, so P2's donor can be a
Barro-Lee country with no reconstruction cohorts. The cohort builder (#1377) applies the same
rule over the reconstruction's countries only.

Options:

- A. P2's rule over the reconstruction's countries; the donor can differ from P2's own.
- B. P2's own donor where it is in the reconstruction, else A.

Recommendation: A. One rule, and the donor always has cohort data. B adds a branch that picks
the same country in most cases and a different rule in the rest.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0727 (amends ADR 0724's wording)

## Wording fixes (no decision)

- specs/pop/SPEC.md Mortality: `l_x^std` is `econ_mortality_standard` (WPP 2024 World 2000 by
  sex), not the WCDE standard schedule.
- specs/pop/SPEC.md Pack tables: the World e at 100 in `econ_mortality_standard` is reference
  only; the open band closes on the country's `econ_mortality` e100 (ADR 0723).
- RFC 0484 Tests: in a stationary population the open band's yearly deaths equal l_100, since
  its persons number l_100 e_100 and die at 1 / e_100; the text said l_100 / e_100.

## Spec changes

- specs/pop/SPEC.md State components: rho keyed by start band 10-14 to 30-34; the cohort
  fallback donor (D3).
- specs/pop/SPEC.md Pack tables: `econ_progression` rows and their use (D2); the reference e.
- specs/pop/SPEC.md Mortality: `l_x^std` source.
- specs/pop/SPEC.md Education progression (A3): D1 and D2.
- spec/17 P164: the prior is `econ_progression`, not WCDE schedules.

## Code changes

- `pop.rs`: `Progression.rho` gains the start band (10-14 to 30-34); band probabilities from D2
  and yearly rates from D1; the 10-14 outflow splits on entry to 15-19 inside ageing; on an
  ageing tick progression runs before ageing. Population is off in every run, so no golden
  moves. Lands with the #949 progression builder.

## Tests

- Flow-through: 10^9 entrants at level k - 1 in one band, no deaths, progression then ageing
  each year until the band holds fewer than five persons: the share of its outflow still at
  k - 1 is 1 - P within 1e-6.
- Lifetime: with only the move into level 1 non-zero, one 10-14 outflow of 10^9 run through
  15-19 to 30-34: the share reaching 35-39 at level 1 is `1 - (1 - r_1) s_3 s_4 s_5 s_6` within
  1e-6.
- rho 1 moves the whole level in the first year; rho 0 moves nobody; f scales P before the
  conversion and f = 0 freezes attainment.

## Not decided here

- How f responds to spending and income (P164 calibration, Branch A).
