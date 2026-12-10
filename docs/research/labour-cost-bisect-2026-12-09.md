# Labour's per-system cost since 2026-11-12: where it comes from and what lowers it

Date: 2026-12-09. Issue: #1092. Feeds RFC 0442.

## Question

P3 gate item 5 (#171) fails on the labour system: on the full pack the Mac run of 2026-12-06
(main 1d7189f, one thread, synthetic goods worlds) measured labour at 35.9 / 86.8 / 332.7 ms at
10 / 20 / 45 goods, against 9.5 / 19.6 / 60.7 ms on 2026-11-12 (342847b): +278% to +448%, over
the 20% per-system regression gate (spec 19.2, ADR 0235). Every other system is within about
25%, and the whole tick within 20% at 10 and 20 goods. Is labour's cost a bug, avoidable, or
what accepted decisions intend?

## Bisect

Linux cloud host, 4 cores, `RAYON_NUM_THREADS=1`, `cargo bench -p ceteris-econ --bench goods --
labour`, fixture worlds (no pack, so no calibration-format drift across commits), criterion
median. Not a quiet host; the steps are 1.6 to 4 times, far above its noise.

| Commit | labour/10 | labour/20 | labour/45 |
|---|---|---|---|
| 342847b (2026-11-12 baseline) | 163 µs | 335 µs | 703 µs |
| 2afed10 (E1/E2 generic over Real) | 172 | 344 | 717 |
| 6efe3b0^ | 156 | 375 | 714 |
| 6efe3b0 (#916, RFC 0408) | 259 | 470 | 1,002 |
| 68a8a17^ | 251 | 480 | 1,050 |
| 68a8a17 (#977, RFC 0423) | 580 | 1,319 | 5,186 |
| f1e695f (wage floor) | 685 | 1,327 | 4,821 |
| main 4df9ba1 | 545 | 1,221 | 4,169 |

Two steps, each from an accepted RFC; the Real retrofit and the wage floor add nothing beyond
noise:

1. RFC 0408 (#916): the wage gain cap reads each province's labour-demand slope Lambda_i by a
   central difference in ln w, so labour evaluates the province's targets three times, about
   +60% at 10 goods.
2. RFC 0423 (#977): each of those evaluations runs the province's same-tick local chain
   (`local_caps`), about 2.3 times at 10 goods and 5 times at 45, since the chain's cost grows
   with the local goods.

Callgrind at main 4df9ba1, labour/45: `local_caps` is 90% of labour's instructions (555M of
616M), `local::fills` 372M of it and `local::Province::new` 98M.

## What is avoidable without changing bits

`Province::new` rebuilt the province's coefficients, stocks and producers on each call, though
only the capped outputs and their floors change between the three evaluations. #1127 builds the
province once a tick and sets its caps per call (`Province::set_cap`); the goldens do not move.
Callgrind, labour/45 on the fixture against main 8c1e63a: `local_caps` 241.0k to 208.6k
instructions a call (-13.4%), labour 272.7k to 255.1k per `local_caps` call (-6.5%); criterion
on the same host labour/45 2,788 to 2,558 µs. `local::fills` is then 74.5% of labour's
instructions: the rest is the chain itself, run as the two RFCs specify.

## What lowers it further, and what each costs

- A one-sided difference for Lambda_i: two evaluations in place of three, about a third of the
  chain cost. Its error is first order in the step (central: second order), it moves every
  run's bits and the goldens, and RFC 0408's cap reads the slope it would perturb.
- A chain-free bound on Lambda_i: the slope read from the targets without the local chain. Runs
  the chain once, but caps the wage rule on a slope that ignores the same-tick local chain RFC
  0423 put in labour's targets, so the cap and the targets disagree where the chain binds.
- An exact slope by a tangent through the chain: one chain run plus its forward-mode tangent,
  exact up to the chain's kinks (min and max in `fills`), at roughly two runs' cost. Needs the
  chain's derivative, which does not exist; a spike before any build (law: spike before build).

## Reading

The cost is intended: each step is the arithmetic of an accepted decision, and the only waste,
the rebuild, is removed bit-identically by #1127. The 20% gate compared labour with a baseline
taken before both decisions, so it cannot pass without undoing one of them. The gate needs a
rule for a cost an accepted decision raises, and labour's baseline moves to the first gate-host
measurement that includes RFCs 0408, 0423 and #1127.

## Not settled here

- The 45-goods tick against the 160 ms ceiling (19.2): a separate question, measured on the
  quiet Mac.
- Whether the tangent slope pays: only a spike can say.
