# RFC 0402. Sources for firm entry and exit rates and for survey inflation expectations

Status: accepted
Date: 2026-11-30
Design sections: 15.7; `crates/ceteris-pack/config/sources.toml`; ADRs 0005, 0050, 0202, 0468, 0486, 0487
Release: 1.0, P9 (#811, from RFC 0384)
Research: none (a licence and coverage check of three providers' pages, recorded in the source entries)

## Summary

RFC 0384 (ADR 0468) left two 15.7 micro moments not computable for want of a registered source:
firm entry and exit rates, the moment of P52 once the entry-exit kernel (ADR 0202) is wired, and
survey inflation expectations. RFC 0398 has since registered the Philadelphia Fed and ECB Surveys
of Professional Forecasters, fitted the floating expectation gain to them over 2000 to 2010 outside
the model (ADR 0486), and fixed a survey check on 2011 to 2018 (ADR 0487). This RFC registers the
entry and exit sources and moves the survey row to a held-out test on that check. The entry and
exit row stays not computable until the kernel is wired, but no longer for want of data.

## Decisions

### D1. Which sources carry firm entry and exit rates?

Options:

- A. Census BDS for the US, Eurostat business demography for the EU and EFTA, OECD SDBS business
  demography as a complement for other OECD members that report. All three publish counts or
  rates of entries and exits by industry and size over 2000 to 2010 (BDS 1978 to 2023; Eurostat
  births from 1998 and deaths from 1997; SDBS from 1981), and all three are open: US federal work
  (17 U.S.C. 105), Eurostat's reuse notice and the OECD's CC BY 4.0, the readings already relied on
  for `census-cbp`, `eurostat-sbs-regional` and `oecd-stats`.
- B. OECD SDBS alone. One definition across countries, but it reports employer enterprises only
  and lists no countries on its page, so coverage of the US and of 2000 is unknown until a fetch.
- C. Eurostat SBS (the money SPEC's second name for P52). SBS has enterprise counts by size, not
  births and deaths, so it identifies the firm-size distribution, not entry and exit.

Recommendation: A, because each economy is read from its statistical office's own register-based
series with an open licence, the US and EU legs are known to cover 2000 to 2010, and SDBS fills
the rest without becoming the only source. The 2008 NACE break in the Eurostat series is carried
as a flag, not bridged.

Decision: A, taken under Antonio's standing rule of 2026-11-30 (decide on evidence, accept the
recommended option, do not wait); Antonio may override.
Row: ADR 0495

### D2. What kind is the survey inflation expectations moment now?

Options:

- A. Held-out test: the Coibion-Gorodnichenko error-on-revision coefficient of the model's area
  expectations over 2011 to 2018, against the survey coefficient's 90% interval (ADR 0487). The
  gain is fitted to the surveys over 2000 to 2010 only, so nothing in the model is fitted to the
  test window. Report-only until P9, as ADR 0487 says.
- B. Target: fit the gain to the whole 2000 to 2018 survey window. Uses more data, but leaves no
  survey test of the expectation rule.
- C. Keep it not computable until the per-area rule is built after the freeze.

Recommendation: A, because the source and the pass band are already fixed by ADRs 0486 and 0487,
the windows do not overlap, and a moment used as a target is never also a test (15.7).
Not computable (C) would misstate the record: the data are registered now, and the check runs as
soon as the rule is built.

Decision: A, taken under the same standing rule; Antonio may override.
Row: ADR 0496

## Spec changes

- 15.7, micro moments table: entry and exit rates stay not computable, with their sources named
  (ADR 0495); survey inflation expectations become a held-out test on the ADR 0487 check (ADR 0496).
- `sources.toml`: `census-bds` and `eurostat-bd` (primary) and `oecd-sdbs-bd` (complement), each
  with `use`, licence notes and the coverage read on 2026-11-30.

## Consequences

- The fetches are owner-side where the cloud proxy refuses the hosts, as for `census-cbp`.
- The Eurostat and OECD licence readings are the October checks of their general notices; the
  business-demography pages state no terms of their own. Re-read both before an open release.
- When the entry-exit kernel is wired (#629 lifted, ADR 0202), the PR that wires it moves the row
  to target and states the rate definition against the BDS denominator.

## References

- Coibion, O. and Gorodnichenko, Y. (2015). Information rigidity and the expectations formation
  process. American Economic Review 105(8).
- Davis, S. J., Haltiwanger, J. C. and Schuh, S. (1996). Job Creation and Destruction. MIT Press.
- Eurostat and OECD (2007). Eurostat-OECD Manual on Business Demography Statistics.
