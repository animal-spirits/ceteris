# RFC 0537. Spec text brought to the built code: estimation, data pipeline, trade policy, anchor sums, benchmark gate

Status: accepted
Date: 2026-12-19
Design sections: 5.2, 5.6, 8.5, 15.2, 16, 16.1, 19.4; `specs/trade/SPEC.md`
Release: 1.0
Research: issue #1472 (architecture audit at ca82e95), each row re-read against main eb763606 on 2026-12-19

## Summary

The 2026-12-16 audit listed seven places where spec text disagrees with the code (#1472). Two are
already settled: the econ event log (RFC 0509, ADRs 0786 to 0789) and the quarterly and annual
cadences (RFC 0510, ADRs 0790 and 0791; quarterly investment stays #214). For the other five the
text describes either a plan an accepted ADR already changed or a feature 1.0 does not build. This
RFC amends that text to what is built and names the issue for each piece still to build. No code
changes.

## Decisions

### D1. Spec 15.2: what are simulated moments, variational inference and multi-fidelity emulation as built?

Options:

- A. Say as built: simulated moments are the E2 band search (ADRs 0424 to 0436), simulated
  statistics against pre-registered targets under common random numbers, each speed fitted by
  coordinate bisection; trade shares and fertility are fitted by direct structural estimation.
  Variational inference is not built and whether 1.0 builds it is #1610; multi-fidelity is #1112.
- B. Leave the table: it reads as if three methods ran that do not.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0853

### D2. Spec 5 and 16: tables, transport sources and the manifest

Pack tables are Arrow IPC (ADR 0008), with the Parquet writer dropped (ADRs 0113 and 0197). The
transport graph is built from Natural Earth and OurAirports (ADR 0007); OpenStreetMap is fetched
but has no reader (#1470). The manifest records each fetched file's source, name and SHA-256,
each written file's hash and lineage and the build stats; licences reach exports through lineage
(ADR 0499) and imputation is flagged in each table's columns. "98 sources" is out of date (the
manifest lists 156).

Options:

- A. Amend 5.2, 5.6, 16 and 16.1 to that, drop the source count, and leave tool versions and
  imputation flags in the manifest to #1467.
- B. Leave the text: it contradicts accepted ADRs.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0854

### D3. Spec 8.5: which policy wedges does 1.0 model?

The code applies tariffs and non-tariff barriers. ADR 0207 moves ADR 0045 (quotas, export bans)
out of 1.0, and RFC 0385 D1 puts sanctions in P7. RFC 0385 also puts the 2005 end of the textile
quotas into the 1.0 China-shock tape (#814), which needs a way in without a quota mechanism.

Options:

- A. Say 1.0 models tariffs and NTB ad valorem equivalents; quotas, export controls and bans
  leave with ADR 0045, sanctions are P7; the 2005 quota end enters the tape as a fall in the
  affected goods' NTB equivalent, the standard tariff-equivalent treatment of binding quotas.
- B. Build quotas for 1.0: reverses ADR 0207's phase decision for one event.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0855

### D4. Trade SPEC, money-anchored rule: how is lbar summed?

The SPEC says "one `fixed_sum` reduction per good per tick"; `reprice_anchored` sums each good's
terms serially in cell order and the per-good totals in good order, with no `fixed_sum`.

Options:

- A. Amend the SPEC to the serial order, which is deterministic at any thread count, and pin it
  with a test (#1611).
- B. Change the code to `fixed_sum`: moves results with the anchor on for no correctness gain.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0856

### D5. Spec 19.4: does CI block benchmark regressions?

ADR 0004 (accepted) keeps the benchmark gate off CI until a dedicated runner exists; CI compiles
the benchmarks only. The ADR 0601 to 0605 cap was applied once by hand.

Options:

- A. Say the 20 percent gate against the ADR 0601 to 0605 baseline blocks a merge once a
  dedicated runner exists (ADR 0004), and is run by hand on the quiet host until then (#202).
- B. Leave "in CI ... block merges": false today.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0857

## Spec changes

- 15.2: an as-built paragraph after the methods table (ADR 0853).
- 5.2 infrastructure row, 5.6 licensing note, 16 intro and OpenStreetMap row, 16.1 pipeline
  sentence (ADR 0854).
- 8.5: as built for 1.0 (ADR 0855).
- `specs/trade/SPEC.md`, money-anchored rule: the summation order (ADR 0856).
- 19.4: the benchmark gate (ADR 0857).

## Follow-ups

- #1610: variational inference for 1.0, or an RFC dropping it.
- #1611: a test that pins the anchor's summation order.
- #814: the 2005 quota end as an NTB change in the China-shock tape.
- #202: commit the hand-run labour rows to `tests/perf/history.csv`, refuse dirty runs as a
  baseline, and a script that checks the cap.
