# RFC 0692. One catch-up rate for every sector, and formality without a rule of its own

Status: accepted
Date: 2026-12-30
Design sections: 7.5, 7.6, 6.3, 17; ADRs 0031, 0353, 0354, 0783
Release: 1.0, P4 Branch E (#536)
Research: the papers named below, read for #220; [Do poorer countries catch up in productivity?](../docs/research/catch-up-backtest-2026-12-29.md)

## Summary

ADR 0031 decided two things that were built and never reached a run. A factor by class of sector on the rate at which countries catch up, with factories fastest. And workers who move between informal and formal work as the state enforces its rules. Both waited for RFC 0691, which now gives countries a catch-up. The first turns out to rest on a finding that a wider record does not repeat. The second has no data for a single one of its five numbers and nothing in the model that reads its result. This RFC takes both out, with their two parameters, and leaves what remains open to issues.

## Decisions

### D1. Do factories catch up faster?

Rodrik (2013) found that output per worker in manufacturing converges in every country from 1965 to 2005, whatever its schools and institutions. His record is the UNIDO survey, which holds large formal firms. Herrendorf, Rogerson and Valentinyi (2022) take the national accounts, with small and informal firms and the self-employed, for 64 countries from 1990 to 2018. Where both exist, for more than 40% of countries the survey covers less than half of the workers in manufacturing. Their coefficients, growth a year on the log of the productivity a country starts with, standard errors in brackets:

| | By itself | Given what each country converges to |
|---|---|---|
| Whole economy | -0.008 (0.001) | -0.041 (0.011) |
| Manufacturing | -0.003 (0.002) | -0.046 (0.014) |
| Agriculture | -0.002 (0.001) | -0.128 (0.023) |
| Market services, 34 countries | -0.009 (0.003) | -0.041 (0.013) |

On 41 countries from 1995 to 2005 the survey gives factories -0.020 (0.006), and the national accounts of the same countries -0.007 (0.005). So the factories that converge are the large ones. A sector as the model has it holds all of them, and it converges no faster than the whole economy. Only farms differ, given the country.

Options:

- A. One rate for all sectors, that of RFC 0691. The factor by class goes, and P162 with it.
- B. Factories faster, at the survey's rate. It gives the small and informal factories of poor countries a boom that their national accounts do not show.
- C. Farms faster by a factor of three. RFC 0691's rule is on total factor productivity, and this rate is on output per worker. Part of it is people leaving farms, which the model already has them do for higher wages (ADR 0105), so it would count twice.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-30.
Row: ADR 1250

### D2. What becomes of formalization?

The kernel holds formal and informal workers by province, and moves them by a logit of what formality brings, what it costs and what evasion risks. It needs a rate, a benefit, a cost, a penalty and a dispersion, and enforcement by province. No source in the register has any of them for 2000. Nothing in the model reads the result: taxes take the informal part of each base from the tables of 2000 (ADR 0902), and firms have no informal cells.

La Porta and Shleifer (2014) read the record otherwise. A few informal firms become formal, but most disappear because they cannot compete, and the informal part of an economy shrinks as its formal part grows.

Options:

- A. Delete the kernel and P163. The shares of 2000 stay, as they do today. An issue asks whether they should fall as a country grows richer, on data by country and year that the register already has a source for (`wb-shadow-2010`, 1999 to 2007).
- B. Keep it parked, off the record of any run, for a third phase.
- C. Wire it with numbers by hand.

Recommendation: A. ADR 0354 has a kernel wired, dated or deleted, and the evidence points to another rule than the one built.

Decision: A, recommended, taken under the same rule, 2026-12-30.
Row: ADR 1251

## What stays of ADR 0031

Its aim, that the model shows how economies move from farms to factories to services, and its targets (Economic Transformation Database). Two forces are left to bring it about, those of 7.6: people buy other things as they grow richer (`section.consumption`, Alder, Boppart and Mueller 2022), which is built, and productivity that grows at different speeds by sector, which is not (#221). In the United States from 1947 to 2010 total factor productivity grew by 3.3% a year on farms, 1.5% in manufacturing and 1.0% in services (Herrendorf, Herrington and Valentinyi 2015).

## Spec changes

- `spec/07` 7.5 and 7.6: one rate; what is built. `spec/17`: P162 and P163 go; five free parameters fewer.
- `specs/pop/SPEC.md`: the section and the register line. `specs/p4/PLAN.md` Branch E, `specs/p8/PLAN.md` Tasks A and E2, `specs/SWITCHES.md`: two kernels without a run path are left, under the cap of three.
- `crates/ceteris-econ/src/structural.rs` is deleted.

## Sources

- Alder, S., Boppart, T. and Mueller, A. (2022). A Theory of Structural Change That Can Fit the Data. American Economic Journal: Macroeconomics 14.
- Herrendorf, B., Herrington, C. and Valentinyi, A. (2015). Sectoral Technology and Structural Transformation. American Economic Journal: Macroeconomics 7; Table 2 of the authors' manuscript.
- Herrendorf, B., Rogerson, R. and Valentinyi, A. (2022). New Evidence on Sectoral Labor Productivity: Implications for Industrialization and Development. Version of February 2023, Tables 8 and 9 and the UNIDO comparison.
- La Porta, R. and Shleifer, A. (2014). Informality and Development. Journal of Economic Perspectives 28; its abstract.
- Rodrik, D. (2013). Unconditional Convergence in Manufacturing. Quarterly Journal of Economics 128, as cited in ADR 0031.
