# RFC 0733. Two checks that the money spec promised

Status: accepted
Date: 2027-01-02
Design sections: 15.3; specs/money/SPEC.md; RFCs 0019, 0453
Release: 1.0, P5a (#2060)

## Summary

The money spec plans a system 240 that closes every country's balance sheets and flows in each month of every run. It was never built, and the tests do the same check. RFC 0019 asks for a test that a lasting change of inflation leaves the real economy alone. It was never written. This RFC drops the first and adds the second.

## Decisions

### D1. Are the matrices checked inside every run?

- A. Build system 240. It needs last month's ledger beside this month's in every run, and costs time in each month.
- B. Leave it to the tests, and drop 240. Every posting moves an amount from one account to another, so the rows of the matrices close by how the ledger is built. What can go wrong is a flow that the matrices don't know, or one booked under the wrong name. Both come with a change of the code and not with a run. `sfc_ci` looks for them on every pull request, in each country and month, on data and with the sections of each P5 gate on. The P5a gate does so for 1,200 months on the full map. What a run alone can break is checked in the run already: budgets, debt, bank books, currencies and goods (`EconWorld::end_tick`).

Recommendation: B.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1335

### D2. What does a lasting change of inflation leave alone?

Every central bank aims for two points more a year from month 24 on. Twenty years later every country makes within 1% of what it makes in the run without the change, V1's tolerance, and the policy rate of the United States stands two points higher, within half a point. The sections are those of the P5b gate. Horizon and tolerance were set before the first run (#2060 for the 1%).

Decision: as written, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1336

## Results

CI pack, 2 January 2027. Output less that of the run without the change:

| Year after the change | World | Farthest country |
|---|---|---|
| 1 | +0.02% | Estonia, +0.14% |
| 2 | +0.01% | Bulgaria, +0.30% |
| 5 | 0.00% | Bulgaria, +0.10% |
| 10 | 0.00% | Bulgaria, +0.65% |
| 12 | 0.00% | Bulgaria, +0.77% (the most) |
| 20 | +0.01% | Bulgaria, +0.23% |

With a target one point lower instead, the farthest country after 20 years is Bulgaria with -0.14%, and never more than 0.8% off. With the sections of the P5a gate it is Bulgaria too, with +0.18%.

## Spec changes

- `specs/money/SPEC.md`: system 240 is gone, and the row of the matrices names the tests.
- 15.3, V1: the test of neutrality.
- `scripts/pack-ci.sh`: the test runs every night.
