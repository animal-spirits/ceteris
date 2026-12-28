# RFC 0675. The distance fit starts near its answer

Status: accepted
Date: 2026-12-28
Design sections: 15.3
Release: 1.0, P9 (#1478)
Research: none; it amends ADR 0373 and builds on RFC 0355

## Summary

A trial of the distance fit searches the border frictions and the elasticity of coal and other mining again in each of its passes. Every search starts from the far ends of what is allowed: a friction of 10 and an elasticity of 20.9, where trade can hardly balance. One Sinkhorn scaling there takes up to 1,000,000 sweeps. On the full pack of 2000 with the data of #1529 the first three trials took about four hours each. The run was stopped after 25 hours, when the fourth had said nothing for twelve.

The answers are known to be near: they are the inputs' own values, fitted on the pack before. Each search now starts there and widens only if the answer lies outside.

## Decisions

### D1. Where do the searches of a trial start?

Options:

- A. From the inputs' own values, the frictions in every pass and the elasticity in the first, later from the pass before. The bracket widens fourfold until the root is inside, up to the ends allowed today.
- B. From the trial before. A trial would then depend on the order of the search, and one read from the cache would not be the one that a run without a cache computes.
- C. As today, but a scaling that has stood still for a while gives up. Tried on the P2 fixture and unsafe: with borders at 100,000 a scaling stood still for 50,000 sweeps and converged after 91,598.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1213

ADR 0373 keeps fits from a seed out of `epsilon.json`, since a seed from a file makes the result depend on more than the inputs. Here the start is part of the inputs, so the fit stays a function of them alone, and the border fit at given scales is the same in whichever pass it is made (#1426). Its root moves within the tolerance of the search, 1e-9 for a friction and 1e-6 for the elasticity.

The border fit of `--epsilon-from FILE --refit-border` starts from the inputs' own frictions too.

A border friction whose share lies on its floor keeps the wide bracket and its rule (#973).

## Pass criteria

Written before any run.

1. The tests of the distance fit pass, with no tolerance changed.
2. On the P2 fixture the fit gives the same epsilon as before within 1e-6, in fewer sweeps.
3. On the full pack with the data of #1529 a trial takes less than an hour. The owner's machine measures it.

## Results

1. Met. One test read a fit again from the wide bracket and compared bits (#1426). It now starts where the fit does; its tolerance is still zero. A first version, whose frictions started from the pass before, failed it.
2. Met. Targets made at epsilon 0.4 on the P2 fixture, theta_2 fitted too:

| | before | now |
|---|---|---|
| epsilon | 0.4165883560 | 0.4165883578 |
| theta_2 | 9.9765221 | 9.9765222 |
| sweeps, whole fit | 339,567 | 130,862 |
| sweeps, one trial | 34,910 | 11,104 |

3. Open until the owner's machine has run it. `--epsilon-from FILE --refit-border` needs no trial at all, only one border fit.

## Spec changes

- 15.3; appendix A; econ SPEC, the epsilon fit.

## References

- RFC 0353 (ADR 0373); RFC 0355; RFC 0364, whose D on seeding later rounds this takes for the brackets; #973; #1478; #1498; #1529.
