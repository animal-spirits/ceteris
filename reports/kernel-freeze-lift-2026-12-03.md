# Kernel freeze lifted, 3 December 2026

Status: decision record. Antonio lifted the kernel freeze on 2026-12-03 at 02:20Z ("Lift it", in
the project chat, answering the coordinator's question that the lift condition was met).

## The freeze

Set on 2026-11-13 (`reports/delivery-risk-2026-11-13.md`, `reports/work-hierarchy-2026-11-14.md`
group 3): no new kernels and no new wiring until one flagship counterfactual passes its RFC 0350
bands on the pack. Diagnosis, RFCs, studies and test code went on inside it; the RFC 0365
exception (ADR 0228 in P5a) was the one named exception. #629 carried it on the board.

## The condition, and how it was met

Flagship run run-20261202T185252Z, rescored without a refit on main 2e207994, passed all six
gates (table on #802, 2026-12-03T02:15Z):

| Gate | Band | Result |
|---|---|---|
| F1 hard Brexit, UK welfare | [-4.0%, -1.33%] | -1.617% |
| F2 soft Brexit, UK welfare | [-2.0%, -0.67%] | -0.846% |
| F3 EU27 and Japan, border x1.1 | negative, both | JPN -0.500%, EU27 -2.175% |
| G1 H2 distance elasticity | [-1.1, -0.7] | -0.7278 |
| G2 openness per class vs ICIO | [0.667, 1.5] every class | 0.990 to 1.083 |
| G3 ACR-IO, border x1.1 | 0 wrong sign, median [0.8, 1.25], corr >= 0.9 | 0 wrong, 1.168, 0.984 |

## Caveat

The pass is a rescore after two corrections that landed once the miss was known, not a new fit.
#939 fixed how the scorer reads G2 and G3; neither verdict changed. #944 (fixing #943) measures
Brexit welfare against a baseline where the EU, UK included, keeps integrating, as Dhingra et al.
(2017) define the "No Future EU Integration" cost. F1 and F2 entered their bands through #944,
not through a refit (F1 -0.851% to -1.617%, F2 -0.360% to -0.846%). Both corrections were made to
match the source and the band definitions, which RFC 0350 fixed in advance; no band moved. A fresh
fit on main would make the pass clean. Border x10 still panics with a ledger overflow (#942); it is
reported, not scored, under RFC 0378.

## Order of work after the lift

After the CI audit (#922):

1. #942, the x10 root-cause fix once its diagnosis is posted; with #694 if it is the ADR 0341
   island zero-output mechanism.
2. #629 and the run-level switch wiring, #729 to #734 (RFC 0373).
3. #575, the bank archetypes (RFC 0352).
4. The standing-rule ADR, #502, #911, #227.

#723 (RFC 0371 one price clip) still needs Antonio's D1/D2 decision. Other items that were built
"after the freeze" (#630, #631, #751, #755, #778, #779, #814) keep their own prerequisites and
queue positions; the freeze no longer holds them.
