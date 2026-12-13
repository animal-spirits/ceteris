# The settlement class agglomeration term and the amenity residual

Status: study, for decision. Date: 2026-12-13. Issue #1337 (P5a; specs/pop/SPEC.md D3, ADRs
0074, 0701, system 229). Feeds RFC 0479. No code was built or run for this study.

Markers: [V] the figure was read on the source page or PDF for this study; [R] recalled and not
checked here.

## Question

The class utility in system 229 is `u_pc = r_c(y) + ln w_p + A_c ln(N_pc + 1) - P167 N_pc / H_pc`.
ADR 0701 fixes P213 (`r_c`) first and fits `A_c`, congestion (P167) and the class moving costs to
the 2000 GHS-SMOD class shares and rural-to-urban flows, so `A_c` reads as the amenity residual.
`A_c` has no Section 17 row. What is it, how is it set, and how many free scalars does it cost?
The free count is 56 against a cap of 60.

## Findings

1. Published size elasticities of amenities, in models whose congestion term matches P167:
   - Ahlfeldt, Redding, Sturm and Wolf (2015, Econometrica 83(6)): residential amenity
     spillover about 0.15 and productivity about 0.07, at city-block scale, with housing
     priced separately [V, introduction]. Table V standard errors about 0.05 and 0.012 [R].
   - Albouy (2008, NBER WP 14472): quality of life net of housing and wages "does not decrease
     with city size" [V, abstract]. This is the closest analogue to `A_c`.
   - Bryan and Morten (2019, JPE 127(5)): amenity congestion 0 in the baseline, 0 to -0.08 in
     robustness, citing about -0.04 from Combes and Gobillon (2015) [V].
   - Allen and Arkolakis (2014, QJE 129(3)): alpha 0.1 and beta -0.3 in the published welfare
     table, IV estimates 0.35 and -0.34 in NBER WP 19181 [V]. Their beta bundles housing, as
     does lambda 0.32 in Desmet, Nagy and Rossi-Hansberg (2018, JPE 126(3)) [V]. Neither
     applies where P167 carries housing congestion.
2. No paper estimates a size elasticity for rural, town and city class choice. Productivity
   elasticities (Combes, Duranton and Gobillon 2010: 0.02 to 0.05 after sorting [V]; larger in
   developing countries, Grover, Lall and Timmis 2021 [V]) belong in wages, which P213 and the
   province wage already carry. Putting them in `A_c` counts them twice.
3. Identification. Every source above identifies a spillover elasticity only from an exogenous
   shift over time (the Berlin Wall, the Interstate Highway instrument) [V]. With one
   cross-section of class shares, `A_c` is identified only from the cross-province correlation
   of class size and share, which mostly picks up province size and unobserved class amenities.
   Fitting `A_c` as ADR 0701 plans would spend two free scalars on a parameter the data cannot
   pin down.
4. Inversion. Recovering an amenity level per location by inverting the choice model on
   observed population is standard (Allen and Arkolakis 2014; Ahlfeldt et al. 2015; Bryan and
   Morten 2019) [V]. Static inversions assume the observed year is an equilibrium. The 2000
   world is not: urbanization is under way, and an inversion on 2000 stocks would read it as a
   permanent rural amenity and set the model's urban drift at tick 0 to zero by construction.
   Dynamic work conditions on the observed initial allocation and its flows instead and does
   not assume a steady state (Caliendo, Dvorkin and Parro 2019, Econometrica 87(3) [V];
   Kleinman, Liu and Redding 2023, Econometrica 91(2) [V]).
5. Without province flow data, the trend in class shares stands in for flows: GHS-SMOD has
   epochs every five years from 1975 [R], so the 1995 to 2000 change, annualized, gives each
   province's class drift at the start.

## Options

- A. `A_c` free, fitted to shares and flows (ADR 0701 as written): two free scalars, weakly
  identified (finding 3).
- B. `A_c` from the literature, baseline 0 for town and city, sensitivity band -0.05 to 0.15
  (Bryan and Morten's congestion to Ahlfeldt et al.'s spillover); a class amenity level per
  province and class recovered by inversion so the model's first-year class change matches the
  1995 to 2000 GHS-SMOD drift. Zero free scalars.
- C. As B, but invert on 2000 stocks as a steady state. Zero free scalars, but no urban drift
  at tick 0 (finding 4).

Recommendation: B. It costs no free scalar, takes the slope from the only kind of evidence
that identifies it, and puts the residual in a level the data do identify without pretending
2000 is a steady state.

## Consequences for the code

`Settlement::agglomeration` is already zero, so the baseline changes nothing calibrated. The
amenity level needs a new field (zero until the pack has the GHS-SMOD class table) and an
inversion step in the calibration; both are build work after the RFC.
