# HANK reference: spike and published checks

Date: 2026-11-30. Issue #218; ADR 0025; RFC 0373. Branch `claude/project-thread-wuaqhj`, base
main 470f0fc. No simulation kernel or wiring changed; the reference is an oracle in
`ceteris-reference` and never enters a run's hash, so the kernel freeze (#629) is untouched.

## Question

Can a Rust sequence-space reference (one-asset household by EGM and the lottery, fake-news
Jacobians, dense LU for general equilibrium) reproduce published responses within the
tolerances fixed in `specs/money/SPEC.md` (HANK reference) before the first run, fast enough to
use at production size?

Go/no-go, written before the timing run: go if the four published checks pass at their fixed
tolerances and fake-news Jacobians at seven income states, 500 asset points and T = 300 take
under 10 s in release.

## Calibrations

- Risky household: beta 0.98, EIS 0.5, r 0.01, Rouwenhorst 7 states, rho 0.966, sd 0.5, assets
  on [0, 200] with 200 double-exponential points (500 for timing). Steady state to 1e-11 in the
  asset policy, distribution to 1e-13.
- Representative agent: one income state, beta 0.99, r = 1/beta - 1, EIS 0.5, assets on
  [-1, 10] with 200 points, all mass at zero assets.
- Gali: kappa 0.1, phi_pi 1.5, phi_y 0.125, rho 0.5, T = 300, first 40 periods compared.

## Results

First run, fake-news step h = 1e-4 as written in the SPEC: three checks passed, the brute-force
check missed. Max abs error of fake news against brute force (T = 40, 200 points):

| Jacobian | brute-force step 1e-4 | 1e-5 | 1e-6 | 1e-7 |
| --- | --- | --- | --- | --- |
| C to r | 5.87e-6 | 4.79e-6 | 5.88e-6 | 5.87e-6 |
| C to Z | 8.37e-8 | 8.93e-8 | 9.52e-8 | 9.74e-8 |
| A to r | 1.61e-4 | 1.04e-4 | 1.26e-4 | 1.26e-4 |
| A to Z | 5.17e-7 | 4.90e-7 | 5.27e-7 | 7.61e-7 |

The gap does not move with the brute-force step, so it sits in the fake-news side. With the
brute-force step held at 1e-6, the fake-news step decides it:

| fake-news step | C to r | C to Z | A to r | A to Z |
| --- | --- | --- | --- | --- |
| 1e-4 | 5.88e-6 | 9.52e-8 | 1.26e-4 | 5.27e-7 |
| 1e-5 | 1.09e-6 | 7.76e-9 | 2.19e-5 | 4.83e-8 |
| 1e-6 | 2.66e-9 | 2.90e-9 | 2.51e-8 | 2.39e-8 |
| 1e-7 | 3.19e-9 | 5.28e-9 | 3.23e-8 | 8.65e-8 |

Cause: the backward step is piecewise smooth (linear interpolation between endogenous-grid nodes
and the borrowing limit), so a central difference of width 2h across a kink has an error of
order h, largest for r, which moves every household's cash on hand. The error is the
reference's own approximation, not a defect in either algorithm; it falls linearly with h until
roundoff takes over near 1e-7. The grid also shrinks it (A to r at h = 1e-4: 1.6e-4 at 200
points, 5.5e-5 at 500, 4.2e-6 at 1,000). RFC 0373 sets both steps to 1e-6; no tolerance moved.

At h = 1e-6, every check passes its fixed tolerance:

| Check | Tolerance | Measured |
| --- | --- | --- |
| Brute force, worst of four Jacobians | 1e-6 | 2.51e-8 |
| Present-value budget, every column, T = 300 | 1e-8 | 1.59e-10 |
| RA iMPCs `(1 - beta) beta^s`, T = 200 | 1e-8 | 5.52e-10 |
| Gali output and inflation, 40 periods | 1e-8 | 4.15e-11 |

Timing (release, this 4-core container): fake-news Jacobians at 7 x 500 states and T = 300 take
1.11 s.

## Verdict

Go: all four checks pass and the production-size Jacobian takes 1.1 s against a 10 s bar.

## Not covered

No tabulated published response of a model with idiosyncratic risk was available to transcribe,
so the heterogeneous household is checked by the brute-force Jacobian and the exact budget
identity, and the general-equilibrium path by its representative-agent limit against Gali's
closed form. Per-state calibration (income process, P35, fiscal rule, openness) and the
matched-MPC comparison of gate item 3 wait on the P5a consumption rule (m, lambda).
