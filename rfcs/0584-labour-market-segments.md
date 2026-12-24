# RFC 0584. Labour market segments by skill and sector: what the build decided

Status: accepted
Date: 2026-12-24
Design sections: 6.3, 7.2, 14.2; pop SPEC (Skills and switching, State, System order); econ SPEC (Labour)
Release: 1.0, P4 Branch C (#733)

## Summary

RFC 0412 decided that E1 clears a wage per province, sector and skill, behind `section.skills` and
`section.sector_switching`. Building it left four points open: how the skill mix differs between
sectors, where the numbers come from, what keeps small sectors from filling up at equal wages, and what
frictionless settings mean for workers who are slow to move. This RFC settles them. The `WageGrid`
side state is deleted.

## Decisions

### D1. How does the mix of skills differ between sectors?

RFC 0412 gave each country one weight `alpha` on tertiary labour. One weight makes every difference in
the mix a difference in the premium: finance, with many graduates, would pay them less than farming
does, and everyone would move in the first month.

Options:

- A. A weight for each enterprise. It is set so that at one premium in the whole province the enterprise
  hires its sector's mix. In the share form of the CES the weight is the tertiary share of its labour
  pay. The shares come from a table by country and good, their odds moved by one factor a province so
  that both groups find work at the natural rate. Sector-specific weights are the standard form in the
  trade literature (Parro 2013; Burstein and Vogel 2017).
- B. One weight a country, as RFC 0412 has it.

Recommendation: A. It keeps every enterprise's wage bill and labour of 2000, so nothing moves on the
switch but the split of pay between the two groups, which is what the premium says.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1007 (amends ADRs 0519 and 0521)

### D2. Where do the pay shares come from?

RFC 0412 named ILOSTAT employment by activity and education, with IPUMS-International where it has
gaps. IPUMS is rejected in the source manifest (no redistribution), and the ILOSTAT table was not
found.

Options:

- A. The Socio-Economic Accounts of the WIOD 2013 release: hours and labour pay by skill and industry for
  40 economies from 1995, CC BY 4.0. Their tertiary pay share is the number D1 needs. A country
  outside them takes the mean share by good of the covered economies in its income group, a marked
  shortcut.
- B. Employment shares by sector turned into pay shares with the premium.

Recommendation: A. The page of the release states the licence. The names and years of the columns are
checked when the file is fetched. The premium keeps its source (ADR 0521). Until both tables are in
the pack `section.skills` is refused by name; `section.sector_switching` needs neither.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1008 (amends ADR 0522)

### D3. What keeps workers where they were in 2000?

The logit of RFC 0412 has only wages and a leaving cost. At equal wages it spreads workers evenly over
ten sectors, so services would empty into mining.

Options:

- A. A pull for each sector, province and skill, set so that the shares of 2000 stay put at the wages of
  2000. With one leaving cost for all pairs the pulls have a closed form given their sum. This is the
  sector-specific utility of the estimated model (Artuc, Chaudhuri and McLaren 2010).
- B. No pull, and a transition at the start of every run.

Recommendation: A. Shares are kept as fractions of a skill's labour supply, not as whole persons as RFC
0412 had it: the labour force they split is itself a fraction of the cohorts, which count persons
(ADR 1004). The expected wage is of the log of the sector's wage over the province's, which leaves the
choice unchanged and needs no conversion when a country changes currency.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1009 (amends ADRs 0523 and 0524)

### D4. What do frictionless settings do?

ADR 0519 asks for the wage that clears each segment. By skill that works: one premium and one level
clear both groups. By sector it was built and tried on the CI pack. After a 2% cut in the demand for
one good, electricity wages in one country cycled with growing swings, from a third to ten times
their start within 20 years, while under the wage rule the same shock kept every sector within 3% over
30 years. Demand for electricity hardly answers its price, so a clearing wage overshoots, and workers
who look back at a year of wages follow it late: the cobweb of Freeman (1976).

Options:

- A. Refuse the two together by name. Frictionless is the reference with no friction in the labour market,
  and slow changes of sector are one.
- B. Forward-looking workers, who would not chase past wages. RFC 0412 D6 left that recursion out.
- C. Clear by sector and accept the cycles.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1010 (amends ADR 0519)

## What the segments do

On the fixture, a fifth more graduates lower the premium in every country within ten years. When every
country buys less of one good, its sector's wages are more than 5% lower after two years with nine in
ten of its workers still there, and more than a tenth of them have left after twenty. On the CI pack
the steady state holds with either split on. After a 10% cut in the demand for one good both splits
together settle within 30 years under the wage rule, with output within 0.1%.

## Tests, fixed before the code

1. Each enterprise's wage bill and labour, and each province's labour supply, are those without segments.
2. The switching kernel gives the two moments of ADR 0523: 21.6% of a sector's workers leave in a year,
   and a lasting 1% wage gap moves relative employment by 3.45%.
3. Nobody moves at the wages of 2000.
4. A sector that loses demand loses wages first and workers later; more graduates lower the premium.
5. The state survives a snapshot, a seek and any thread count.

## Not covered

- The two pack tables and the fetch of the accounts (#1785).
- Disease and age do not differ by skill in the labour force beyond what the cohorts hold.
- Time: with frictionless settings a month with `section.skills` takes up to ten times as long after a
  shock. Under the wage rule a month takes up to half as long again.

## Spec changes

- pop SPEC: Skills and switching, State, System order. econ SPEC: Labour.
- `specs/COUPLINGS.md` row 15, `specs/SWITCHES.md` two rows, `specs/p4/PLAN.md` C1 and C2.
