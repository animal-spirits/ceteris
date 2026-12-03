# RFC 0412. Skill groups and sector switching: acceptance and landing

Status: accepted
Date: 2026-12-03
Design sections: 14.2, 17.1; pop SPEC Branch C; econ SPEC Labour market
Release: 1.0, P4 (Branch C)
Research: [Wage grid parameters: skill premium and sector switching](../docs/research/wage-grid-parameters-2026-12-03.md); issue #733

## Summary

ADR 0105 (proposed) decided two skill groups under a CES and sector-specific wages with logit
reallocation, the wage rule applying per (province, sector, skill). The code has two kernels
(`SkillCes`, `SectorSwitching`) and a side state (`WageGrid`, system 225) that splits the
province wage by CES marginal products. In that side state sector wages within a skill differ
only by the sector's skill mix, no sector demand shock reaches the switching kernel, and the
grid never feeds back into E1, so it cannot produce the trade-shock incidence ADR 0105 exists
for. ADR 0105 also left open the labour units, the premium source, the initial assignment of
workers, how ACM's annual estimates become monthly parameters, and what "expected wages" are.
This RFC accepts ADR 0105, fixes those five points from the study, and names the switches,
so #733 can be wired under RFC 0373 (ADRs 0417 to 0419).

## Decisions

### D1. Where the skill and sector wages live

Options:

- A. Accept ADR 0105 as written: E1 clears one wage per (province, sector, skill) segment, each
  with the wage rule and u* wedge (ADR 0089) and the frictionless root (ADR 0093); enterprises
  hire both skills at their segment wages under the CES. The `WageGrid` side state is deleted
  when the segments land; until then #733 stays unwired.
- B. Wire the `WageGrid` side state now as the section: wired in the count, but a second wage
  representation beside E1 with no feedback and no sector incidence.

Recommendation: A, because B would count a kernel as wired that does not implement the
accepted model, and two wage states for one labour market is a second representation of one
fact; ADR 0105's purpose (local, persistent incidence of trade shocks) needs sector wages from
sector labour demand.

Decision: A, recommended, taken under Antonio's standing no-wait rule (2026-11-28) and his
"go with your suggestions on development" (2026-12-01), 2026-12-03.
Row: ADR 0519

### D2. Switch names

Options:

- A. Two independent switches, `section.skills` (segments by skill) and
  `section.sector_switching` (segments by sector, with the switching kernel), replacing the one
  name `section.wage_grid` in 14.2; both on gives (province, sector, skill) segments.
- B. One switch `section.wage_grid` for both.

Recommendation: A, because ADR 0105 requires the two to be separable for ablation, and
`section.wage_grid` was never implemented (no file or run carries it).

Decision: A, recommended, under the same rule, 2026-12-03.
Row: ADR 0520

### D3. Labour units and the premium target

Options:

- A. Supplies in efficiency units inside each group (P42 `e_k`, as ADR 0105 says); alpha per
  country is fitted so the model's mean earnings per head, tertiary over the rest
  (headcount-weighted), equal the data premium. Data: the World Bank Comparable Returns to
  Education database (CC BY 4.0), each country's survey nearest 2000, converted to a premium
  by the study's rule (section 1); OECD Education at a Glance 2000 Table E5.1 is the
  cross-check. A country without a survey takes 1.6 if high income (median of the eight OECD
  premiums, lane 1.33 to 1.83) and 2.2 otherwise (estimate from Montenegro and Patrinos 2014),
  each a marked shortcut. s = 1.6 (Katz and Murphy 1992; Ciccone and Peri 2005).
- B. Supplies in heads, target T/low directly.
- C. Efficiency units with the target T/b (tertiary over below secondary).

Recommendation: A, because it keeps P42's efficiency weights (ADR 0105) and matches the moment
the data measure (mean earnings per head by group) rather than a ratio of wages per efficiency
unit that no survey reports; B drops P42 inside the low group, C compares a different moment.

Decision: A, recommended, under the same rule, 2026-12-03.
Row: ADR 0521

### D4. Initial workers by (province, sector, skill)

Options:

- A. A pack table of employment shares by (country, sector, skill) from ILOSTAT employment by
  economic activity and education (IPUMS-International where ILOSTAT lacks 2000 to 2002),
  applied to each province's 2000 enterprise employment and balanced by RAS to the province's
  tertiary share from `econ_pops`, largest-remainder to integers. Without the table the switch
  refuses (ADR 0418).
- B. No table: every sector takes the province's skill mix.

Recommendation: A, because the skill mix differs sharply by sector (agriculture's tertiary share
is far below finance's) and B would start every sector at the same premium; the sources are in
the manifest (`ilostat`, `ipums-international`).

Decision: A, recommended, under the same rule, 2026-12-03.
Row: ADR 0522

### D5. Monthly switching parameters from Artuc, Chaudhuri and McLaren (2010)

Options:

- A. Match ACM's own model under fixed, permanent wages on two moments, the annual gross
  outflow G and the long-run semi-elasticity of relative employment to a permanent wage gap,
  at the pack's sector count n, with m = 1 (everyone re-chooses each month, as in ACM). At
  n = 10 and ACM's benchmark (beta 0.97, nu 1.884, C 6.565, annualised): cost 3.48 and
  omega 0.574 (G 0.216, semi-elasticity 3.45, half-life 2.5 years). Lane: the beta 0.9
  estimates (cost 2.44, omega 0.381) to the data-mean G of ACM Table 4.
- B. Calvo form: cost 0, m = 0.0227, omega 0.290 at n = 10 (same moments, weaker response to
  large gaps).
- C. Carry ACM's nu and C over by a change of units.

Recommendation: A, because it reproduces ACM's moments exactly and keeps their exponential
response to large gaps; C has no valid mapping (ACM's workers respond to present values, the
kernel's to a wage), and B caps flows at m. The numbers are from the NBER working paper and the
2008 draft; they are checked against AER 100(3) Table 3 before the register values are used in
a calibration (#950).

Decision: A, recommended, under the same rule, 2026-12-03.
Row: ADR 0523

### D6. Expected wages for the switching choice

Options:

- A. An exponentially weighted mean of the segment wage with weight 1/12 a month, started at
  the 2000 wage and carried in the snapshot.
- B. The current month's segment wage.
- C. Forward-looking values (Caliendo, Dvorkin and Parro 2019).

Recommendation: A, because with B a one-month gap moves the stock about five times ACM's
response (study, caveat 1), and C needs the value recursion of the migration section for a
choice ACM fit with a static gap; A is the smallest change that removes the over-reaction.

Decision: A, recommended, under the same rule, 2026-12-03.
Row: ADR 0524

## Spec changes

- 14.2: the switch list names `section.skills` and `section.sector_switching` in place of
  `section.wage_grid` (ADR 0520).
- pop SPEC, Branch C: segments in E1 (ADR 0519), units, premium target and sources (ADR 0521),
  initial assignment (ADR 0522), parameter matching (ADR 0523), expected wages (ADR 0524); the
  state table row for the assignment names its table.
- 17.1: P186 (s), P187 (m, cost, omega) and P188 (expected-wage weight), ADRs 0521, 0523, 0524.
