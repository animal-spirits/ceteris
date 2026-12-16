# RFC 0479. The settlement class size elasticity from the literature, and a class amenity inverted on the 1995 to 2000 drift

Status: accepted
Date: 2026-12-13
Design sections: 6.5, 17; specs/pop/SPEC.md D3; ADRs 0074, 0701
Release: 1.0, P5a (#1337)
Research: [The settlement class agglomeration term and the amenity residual](../docs/research/settlement-class-amenity-2026-12-13.md)

## Summary

The settlement class utility has a size elasticity `A_c` with no Section 17 row, and ADR 0701
plans to fit it to the 2000 class shares as the amenity residual. One cross-section cannot
identify a size elasticity: the literature identifies it only from exogenous shifts over time,
and the estimates that keep housing congestion separate, as P167 does, centre on zero. So `A_c`
becomes a literature row, 0 for town and city with a sensitivity band, and the residual moves
to a class amenity level per province, inverted on the 1995 to 2000 GHS-SMOD class drift so
that the 2000 world is not treated as a steady state. The free count stays at 56.

## Decisions

### D1. How is the class size elasticity `A_c` set?

Options:

- A. Free, fitted to the 2000 class shares and rural-to-urban flows (ADR 0701): two scalars,
  identified only by the cross-province correlation of class size and share.
- B. Literature: 0 for town and city (rural normalized to 0), sensitivity band -0.05 to 0.15.
  Zero scalars.
- C. Drop the term.

Recommendation: B. Spillover elasticities are identified only from exogenous shifts over time
(Ahlfeldt, Redding, Sturm and Wolf 2015; Allen and Arkolakis 2014), which a 2000 cross-section
lacks. With housing congestion carried by P167, quality of life net of housing and wages does
not fall with city size (Albouy 2008), and Bryan and Morten (2019) take 0 as their baseline with
-0.04 (Combes and Gobillon 2015) in robustness; Ahlfeldt et al.'s 0.15 bounds the band from
above. Productivity agglomeration (A5) is in the wage and P213, so `A_c` carries none of it.
C would remove the channel for the sensitivity runs.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0702

### D2. What carries the amenity residual?

Options:

- A. Nothing: the class shares the real wage leaves unexplained drift from tick 0.
- B. A class amenity level `B_pc` per province and class (rural 0), inverted so the model's
  2000 class shares are a steady state.
- C. `B_pc` inverted so the model's expected first-year class change in each province (logit
  shares before Hamilton rounding) matches the annualized GHS-SMOD change from 1995 to 2000.

Recommendation: C. Inverting for a location amenity is standard (Allen and Arkolakis 2014;
Bryan and Morten 2019), but 2000 is not a steady state: B would read ongoing urbanization as a
permanent rural amenity and stop it at tick 0. Dynamic models condition on the observed initial
allocation and its flows instead (Caliendo, Dvorkin and Parro 2019; Kleinman, Liu and Redding
2023); with no province flow data, the five-year GHS-SMOD drift stands in for the flows. A leaves
the model to drift for reasons it does not have.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0703

### D3. What do congestion and the moving costs fit to?

Options:

- A. As ADR 0701: the 2000 class shares and rural-to-urban flows.
- B. National gross rural-to-urban and urban-to-rural flows only, with `B_pc` re-inverted inside
  each trial, since `B_pc` absorbs the shares and the net flows exactly.

Recommendation: B. Once `B_pc` is inverted, shares carry no information left for P167 or the
moving costs; flows do. This amends ADR 0701: the premium is still fixed first, but `B_pc`, not
`A_c`, is the amenity residual.

Identification: raising every province's `B_pc` for class `c` by `delta_c` and each moving cost
`m_od` by `delta_d - delta_o` shifts each origin's scores by a constant and leaves every flow
unchanged, so only the symmetric part of the cost matrix is identified beside `B_pc`. The fit
therefore takes `m_od = m_do`, three off-diagonal costs, and any directional asymmetry is read as
amenity (symmetric costs as in Allen and Arkolakis 2014). The flow series (source, period) is
chosen and written into the population spec before the fit runs (#1343).

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-13.
Row: ADR 0704

## Spec changes

- 6.5: the class utility adds a class amenity; the size elasticity is from the literature
  (ADRs 0702 to 0704).
- 17: P214 (`A_c`, literature) and P215 (`B_pc`, data) after P213.
- specs/pop/SPEC.md D3: utility, fit order and shortcut; parameter table rows P214, P215.

## Shortcuts

- `B_pc` is zero until the pack has the GHS-SMOD class table for 1995 and 2000 (#949 is the
  owner-side pack rebuild).
- No sensitivity run until the D3 calibration runs; the band is recorded for it.

## Tests

1. With `B_pc` zero and `A_c` zero, the class step equals today's (the field defaults to zero).
2. The inversion reproduces a target expected first-year class change in a toy province to 1e-9.
3. A positive `B_pc` for the city raises the city share, other things fixed.

## Consequences

- No free scalar is spent; the count stays at 56.
- `Settlement` gains a `B_pc` field in the snapshot, zero by default, so no calibrated output
  moves.
- The D3 calibration inverts `B_pc` inside its fit of P167 and the moving costs.
