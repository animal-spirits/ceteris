# RFC 0627. A calibration computes the same bits on every machine

Status: accepted
Date: 2026-12-26
Design sections: 19.4; `clippy.toml` (ADR 0097)
Release: 1.0, P5a (#1604)
Research: none

## Summary

The engine takes its transcendental functions from the pure-Rust `libm`, and lints keep the platform's out (ADR 0097). The crates that calibrate a pack are exempt, because their output is shipped as pack data and no run computes it again. The nightly does compute it again: it calibrates the CI pack and compares the hash of a run from it with `tests/golden/pack-ci-state.txt`. That test has failed since the hash was stored. This RFC lifts the exemption.

## What goes wrong

glibc picks its `exp`, `log` and `pow` by the features of the processor, and macOS has its own. Their results differ in the last bit now and then, and a fixed point of hundreds of iterations carries the difference into every number of the calibration. The same source and the same pack give these hashes at tick 0:

| Machine | Hash |
|---|---|
| Stored, from the owner's Mac (2026-12-14) | `c2924dc1` |
| GitHub's runner (#1852) | `55842800` |
| A cloud host (Xeon with AVX-512) | `7b54c557` |

On the cloud host, turning AVX2 and FMA off in glibc changes the first number the calibration prints. A new hash from any one machine would fail on the others.

## Decisions

### D1. Where do the calibration's transcendental functions come from?

Options:

- A. `libm`, in `ceteris-calibrate`, `ceteris-reference` and `ceteris-inference`, and the lint exemption of the three goes. The reference model stays an independent implementation of the equations; it no longer has an arithmetic of its own, which was never what it checks.
- B. As now, and the golden compares a few numbers to a tolerance. A move of the run's bits, which is what a golden is for, would pass.
- C. As now, and the calibrated CI pack is committed, so that the run starts from fixed data. That is 56 MB at every change of the calibration, and the full pack would still depend on the machine that built it.

Recommendation: A. It is the rule that 19.4 states already.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-26.
Row: ADR 1108

`statrs` takes its logarithm from the platform, so the income dispersion of a Gini coefficient above 0.5 did too. `demand::lognormal_sigma` now inverts `libm::erf` by Newton's method.

## Results

Reproducibility, on the CI pack, each calibration run to its end and its 18 files compared byte for byte:

| Second run | Files that differ |
|---|---|
| glibc without its AVX2 and FMA variants | 0 |
| Another libm that moves one result in eight by one unit in the last place, as another machine's would | 0 |

Against the same calibration with glibc's functions, the fitted prices, outputs, wages, money and coefficients move by at most 5.3e-14 of their value, goods in transit by 2.9e-13, and the lead times of routes by 4.5e-11.

The hash at tick 0 of a run from it is `00dcfe1d`. The stored `c2924dc1` cannot be reached from today's code on any machine: it is of 2026-12-14, and `GOOD2_THETA_FITTED` went from 8.9251 to 8.9075 on 2026-12-21 with the flagship refit (#1646). That moves the calibration by up to 3.1% in single cells, such as an enterprise's use of one input, and by 1.2e-5 in wages and output. The nightly, red already, did not report it. So the stored hash moves once for both reasons, by a reviewed re-bless.

Solves of the reference model take 1.7 to 1.9 times as long (`equilibrium` 4.7 to 8.1 s, `continuation` 31 to 59 s, one thread). The nightly's reference job, about 73 minutes of its 120, gets about 12 longer. A shipped calibration does not change until it is next cut.

## Tests

1. Clippy denies the platform's functions in the three crates.
2. The CI pack calibrated under other platform functions gives the same files (above).
3. `pack_ci_golden` on GitHub's runner gives the hash of the cloud host.

## Spec changes

- 19.4: the rule names the calibration and the reference model.
