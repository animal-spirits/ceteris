# RFC 0387. Scoring against the first release, and real-time data at each origin

Status: accepted
Date: 2026-11-30
Design sections: 15.4; specs/score/SPEC.md; amends ADR 0052 (vintages); applies ADR 0107
Release: 1.0, P9 (#739, #785, completeness audit row M13)

## Summary

ADR 0052 has each rolling origin read data as published then and scores against the latest
release. The packs are built on latest-vintage data (RFC 0238; ADR 0241), while the IMF WEO
benchmark is real-time, so the model starts each origin from revised data its rival never saw and
is scored against outcomes revised in the same direction: a look-ahead advantage that biases the
scorecard comparison (#785). #785 decided (2026-11-30, under Antonio's standing instruction of
that day) to score model and benchmark against the same outcome vintage, the first release, to
build the origin-pack headline aggregates from the origin's real-time vintage where an open source
has it, and to report the score both ways (Croushore 2011; Orphanides 2001). This RFC records
those decisions, the read rule they rest on, and how the scorer applies ADR 0107's sealed window.
The scorer side lands with it (`ceteris_score::vintage`, `sealed`, `metrics`); the pack side is
built in #226.

## Decisions

### D1. Which release is a forecast scored against?

Options:

- A. The first release, with the score against the latest release reported beside it. Every
  forecaster at the origin aimed at the same object, the number the agency would publish first,
  and the first release is defined for every series and source; the latest release keeps the
  comparison with the literature that scores against revised data (Stark and Croushore 2002).
- B. The latest release (ADR 0052 as written): revisions after the forecast enter the error, and
  a model initialised on revised data gains from them over a real-time benchmark.
- C. A fixed-age vintage (for example two years after the period): closer to the truth than the
  first release, but the age at which sources stop revising differs by source and country, and
  many open archives do not keep every vintage.

Recommendation: A, because it puts model and benchmark on one target with no look-ahead, and the
second score shows how much of the error is revision.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by evidence,
accepted now); Antonio may override.
Row: ADR 0447

### D2. What data does an origin pack start from?

Options:

- A. The headline aggregates of the origin year (GDP, prices, unemployment) from the real-time
  vintage of that year where an open source holds it, the OECD Original Release Data and Revisions
  Database for OECD members and ALFRED for the US; the rest stay latest-vintage and are flagged,
  and the scorecard reports flagged and unflagged origins apart. Built in the pack pipeline (#226).
- B. Latest vintage throughout (as now): the look-ahead advantage stays and is only disclosed.
- C. Score only countries with real-time data: removes the bias by dropping most of the world.

Recommendation: A, because it removes the advantage where open data allow and makes the rest
visible rather than hiding it or shrinking the sample.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30; Antonio may
override.
Row: ADR 0448

### D3. What may a run from an origin read?

Options:

- A. A release dated on or before the origin, 1 January of the origin year; a release on that day
  counts. The real-time benchmark follows the same rule: the last WEO published on or before the
  origin (the October edition of the year before). One rule for model and benchmark.
- B. Releases up to the April WEO of the origin year: gives both sides first estimates of the
  previous year, but the model's tick 0 is 1 January, so it would read data from its own future.

Recommendation: A, because the run starts on 1 January and both sides then know the same past.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30; Antonio may
override.
Row: ADR 0449

### D4. How does the scorer apply ADR 0107's sealed window?

Options:

- A. A period in 2019 to 2024 is refused, as an outcome and as an input an origin would read, unless
  the scorer holds the sealed-gate flag; the only way to get the flag is to open the gate, which
  writes a `### Sealed gate: <gate> (<date>)` entry at the top of the changelog's Unreleased
  section before any sealed value is read.
- B. Guard outcomes only: an origin after 2019 could still read sealed data as input.

Recommendation: A, because ADR 0107 seals the window, not only its targets.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30; Antonio may
override.
Row: none; ADR 0107 as built.

## Spec changes

- 15.4: one paragraph on the outcome vintage, origin data and the read rule (ADRs 0447 to 0449).
- specs/score/SPEC.md: vintages, the sealed gate and Monte Carlo error move from "not here yet"
  to the crate's contents; ADRs 0052 and 0107 read accepted (RFC 0375).

## References

- Croushore, D. (2011). Frontiers of real-time data analysis. Journal of Economic Literature 49(1).
- Orphanides, A. (2001). Monetary policy rules based on real-time data. American Economic Review
  91(4).
- Stark, T. and Croushore, D. (2002). Forecasting with a real-time data set for macroeconomists.
  Journal of Macroeconomics 24(4).
