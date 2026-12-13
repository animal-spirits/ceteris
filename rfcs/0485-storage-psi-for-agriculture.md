# RFC 0485. Storage speculation intensity psi for agriculture

Status: proposed
Date: 2026-12-13
Design sections: 17 (P144); specs/trade/SPEC.md Competitive storage, Storage loop, Parameters; ADRs 0091, 0280, 0613
Release: 1.0, pre-P3 (#1373, for #588)
Research: [Storage speculation intensity psi for agriculture](../docs/research/storage-psi-good0-2026-12-13.md)

## Summary

With storage on at the owner-approved values, the full pack's frictionless calibration fails in
one block of 233: the anchored nominal scan (ADR 0613) finds no stable kappa_m in cell 55's
block. Good 0's psi of 20 fails, 16 and below pass (#1373). psi is derived from a monthly
stock-persistence rate lambda, psi = lambda s / (zeta (k + delta)), and the register cites 0.14
for grains from Gorton, Hayashi and Rouwenhorst (2013, Table 2). The published paper gives only
the median across all commodities (autocorrelation above 0.85); the one version with grain rows
(Yale ICF WP 07-08, 2008, Table 2) gives lambda 0.03 to 0.29 for six grains, median 0.075. On
the test world the failing mode is the anchored rule's good-level term reaching the stored good's
expectation; no gain cap mends it. This RFC re-derives good 0's psi from the grain rows, keeps
one value per good and records the coupling as a separate question.

## Decisions

### D1. What is good 0's psi?

Options:

- A. 20 as approved (lambda 0.144). The storage-on frictionless calibration does not exist on
  the full pack, so #588's D3 moments cannot be validated with storage on.
- B. 16 (lambda 0.115), the largest value seen to pass. Inside the grain spread, but within 12
  percent of the worst block's limit (16 to 18), which calibration and P9 refits move.
- C. 10.42 (lambda 0.075), the median of the six grain rows of GHR's Table 2 (2008), GHR's own
  summary statistic; the 31-commodity median (0.08, psi 11.1) agrees. 0.58 to 0.65 of the
  worst block's limit. The register's range becomes psi 5.6 to 33.3 (wheat 0.04 to soybeans
  0.24, the three main grains).
- D. 8.5, the share m = P03d (0.5) of the worst block's limit. Inside the grain spread, but the
  value would be set by a stability margin rather than by the evidence.

Recommendation: C, because it is the central value of the only grain-level estimates found,
summarised as their source does, and it leaves a margin of about 40 percent without tuning a
behavioural parameter to the model's stability. The citation in P144 is corrected either way:
0.14 is not a grain figure in any version read.

Decision: pending, Antonio (approved storage values are his, ADR 0091).
Row: none yet

### D2. One psi per good in every block, or per block or country?

Options:

- A. One value per good, as now.
- B. A per-block cap, psi at the share m of each block's psi limit: the stable blocks keep the
  evidence value and the unstable ones are capped.
- C. Values per country.

Recommendation: A. No source found estimates storage adjustment speed by country; the
cross-country difference found (Abbott 2014) is public against private stockholding, a policy
the model would carry as its own mechanism, not a private-storage parameter. B would make
storage behaviour follow the network's stability rather than data, and C has no data.

Decision: pending, Antonio.
Row: none yet

## Not decided here

On the p2 fixture the same error appears at psi 120 and above: with kappa_b 0 the failing blocks
sit at their slow storage root (0.9994 to 0.9999), any positive kappa_b pushes them past 1, and
lowering good 0's kappa_b alone makes it worse. Whether a stored good's expectation should follow
the anchored step's good-level term is a design question of its own (#1375). Whether cell 55's
block fails by the same mode is not verified; its pack is on the Mac.

## Spec changes

- DESIGN 17 P144: agriculture's value and range, the corrected citation (D1).
- specs/trade/SPEC.md Competitive storage, Parameters: lambda and psi for good 0, the derived
  0.075 a month (D1); one value per good restated (D2).
- `TradeParams::with_storage` and the tests that read the approved values, in the PR that takes
  the rows; a storage-on recalibration of the full pack confirms every block before #588's st
  member runs.
