# Stability of the wage rule, and why the #905 box diverges at high kappa_w

Date: 2026-12-01. Main 82e91d0. Issue #910 (formal verification, item 1), from queue study S2 and
its CI-pack rerun (#905). Feeds RFC 0408.

## Summary

The divergence that #905 found at high kappa_w on the calibrated CI pack is the monthly wage rule
overshooting on each province's labour market, not the price rule and not the calibration's
solve. Near the steady state a province's wage deviation e = ln w - ln w* moves as

```
e' = (1 - kappa_w Lambda_i) e,     Lambda_i = -dx_i / d ln w
```

with x_i the excess labour demand of the targets and Lambda_i the province's labour-demand slope.
Past kappa_w Lambda_i = 2 the wage flips sign every month and grows (a period-2 sawtooth). On the
CI pack Lambda_i reaches 7.6, so the limit is 2 / 7.6 = 0.26, inside P39's prior of 0.05 to 0.5,
whose top is about ten times what wage Phillips curves estimate. The proof below gives the
condition; RFC 0408 caps each province's gain at the share P03d of its limit, as ADRs 0263 and
0506 do for the price gains, and narrows P39 to the evidence.

## Measurements

All on the calibrated CI pack (`tests/fixtures/pack-ci` calibrated by `ceteris calibrate`,
no epsilon fit), at main 82e91d0 before the cap.

- **The slope.** The coupled block of ADR 0267 linearizes each country's tick; its per-province
  sum of L beta over enterprises is Lambda_i. Largest 7.6 (`block_region`, `max sum L beta`).
  A companion probe that read Lambda_i from the targets by difference at month 24 of the default
  run found the same maximum (7.57), a median of 1.92 over the 1,340 provinces and a 90th
  percentile of 2.99. The largest are Chinese provinces where agriculture, at the
  pack's labour-share clip of 0.95, holds 34 to 43% of employment: a CES labour target at given
  output price has wage elasticity sigma_FL / (1 - s_L) = 0.8 / 0.05 = 16.
- **The coupled limit.** With every other parameter at its default, the first kappa_w at which a
  block's radius exceeds 1 + P157 is between 0.2359 and 0.2363 (`block_region PACK kappa_w`, 12
  bisections). The scalar limit is 2 / 7.6 = 0.263; coupling to prices and household demand
  lowers it by a tenth.
- **The box points.** At each of the 32 Latin hypercube points of #905 (kappa2 0), the block's
  largest radius at the run's own parameters exceeds 1 at 23 points and rises with kappa_w (1.12
  at kappa_w 0.121 and kappa1 0.362; 1.61 at 0.256; 2.93 at 0.47). The block counts a point
  unstable when either branch of the rule (rise, cut) is, which is the condition for every sign
  of pi^e. A 1e-6 shock to every wage stays near 1e-6 at a block-stable point (radius 0.984) and
  grows 1e3 to 1e5 fold at unstable ones before it saturates at 1e-3 to 7e-2 (`identification
  probe`).
- **What the growth measure misses.** The companion probe classified the 32 points by
  kappa_w > (2 - delta_w) / (1 - delta_w) / 7.57 (the limit with downward rigidity while pi^e is
  small, below): 7 predicted unstable, 25 stable. The growth measure flags 5; the other 2 (kappa_w
  0.378 and 0.334, delta_w 0.21 and 0.29) saw every month at their clip c_max, where the step's
  tangent is held at zero (ADR 0096), so the derivative stops growing. The harness now counts
  provinces whose wage change flips sign every month from 36 to 47 beside the growth.

## With the cap (RFC 0408)

The same 32 points (kappa2 0, P39 still drawn over 0.05 to 0.5) rerun with each province's gain
capped at the share P03d of its limit (`identification growth 32`): 1 point grows more than
tenfold and none saws, against 5 growing and 7 unstable before. The one left (kappa_w 0.454,
kappa1 0.469, the box's largest kappa1, eta 0.843) is not the wage rule alone: its block radius
at its own gains is 1.34 with the cap applied, because the per-market and block caps of kappa1
are computed at the default kappa_w 0.1 (ADR 0267), and at 0.454 the provinces whose cap does
not bind (Lambda_i below 2 m / kappa_w = 2.2) run the wage loop near z = 1 against prices at
the largest gain. That point lies outside the evidence range of P39. Block limits at a run's
own speeds are #908's.

On the narrowed box (P39 drawn over 0.01 to 0.15, RFC 0408 D3; the same 32 Latin hypercube
points otherwise, kappa2 0, cap on): none grows more than tenfold and none saws. The largest
growth is 8.5, at kappa1 0.469 (kappa_w 0.136), the same corner as above; the median is 1.3.
`identification growth 32`, 13 minutes.

## Proof

Hold the province's output prices, input prices and pi^e for the step (the wage loop at a gain
past its limit flips every month, faster than a price gain of 0.05 to 0.5 moves prices), and
linearize the targets at the steady state, where x_i + u*_i = 0.

**Lemma 1 (one province, no rigidity).** The step is e' = (1 - z) e with z = kappa_w Lambda_i > 0.
It converges monotonically if z <= 1 and with alternating sign if 1 < z < 2; it diverges with
alternating sign if z > 2. Proof: |1 - z| < 1 if and only if 0 < z < 2.

**Lemma 2 (rigidity, any constant pi^e).** Let output prices rise at pi^e, so x_i depends on the
real wage, and let e be the real wage's deviation, ln w - ln P - (ln w* - ln P*). The step is
e' = F(e) = e + phi(pi^e - z e) - pi^e, with phi(s) = s for s >= 0 and (1 - delta_w) s for s < 0.
F is continuous and piecewise affine with slopes 1 - z (a rise) and 1 - (1 - delta_w) z (a cut).
If 0 < z < 2 both slopes lie in (-1, 1), so F is a contraction with constant max(|1 - z|,
|1 - (1 - delta_w) z|) < 1: it has one fixed point (e = 0 when pi^e >= 0) and every path
converges to it, whatever the sequence of rises and cuts. z < 2 is also necessary: with pi^e
large enough that every step is a rise, F has slope 1 - z throughout.

**Lemma 3 (rigidity, pi^e = 0).** If pi^e is zero the step rises when e < 0 and falls when e > 0.
For z > 1 the sign alternates, and two months multiply e by (1 - z)(1 - (1 - delta_w) z), which is
below 1 in magnitude if and only if z < (2 - delta_w) / (1 - delta_w): 2 at delta_w 0, 3 at
0.5. This weaker limit is what the 32 points follow, but an inflationary state removes it, so the
spec states Lemma 2's.

**Lemma 4 (the clip).** With the clip and pi^e = 0 the step is e' = e - sat(z e), sat cutting at
c_max. Where it binds, the step moves e toward 0 by c_max < z |e| < 2 |e|, so |e'| < |e|: the clip
does not break the convergence of Lemma 1, it only slows it.

**Proposition (the cap).** With each province's gain capped at kappa_w,i = min(kappa_w,
2 m / Lambda_i), m the gain share P03d in (0, 1), z_i <= 2 m < 2 in every province, so Lemmas 2
and 4 hold with room 2 (1 - m).

**The coupled tick.** Prices, employment, input orders and household demand join the provinces
of a country (ADR 0267). By the linearization theorem for maps (Perron), the steady state of the
smooth branches is locally asymptotically stable when the spectral radius of the block's map is
below 1; the block measures it per branch. With rigidity the map is piecewise linear, and below 1
on each branch is necessary but not sufficient in more than one dimension (the joint spectral
radius decides). So the coupled statement is measured, not proved: the block evaluates the
capped rule on each branch, and the tests check runs. Lemma 2's contraction covers the province
alone.

## Evidence on kappa_w

Near the steady state x_i + u*_i moves with minus the unemployment gap, so a point of gap moves
annual wage inflation by about 12 kappa_w points (approximate: x is the targets' excess, which
leads measured unemployment by the employment lag).

| Source | Wage inflation on unemployment | kappa_w per month |
|---|---|---|
| Gali and Gambetti (2019), NBER WP 25476, US, Table 1A | 0.29 (1964-2007), 0.58 (1986-2007), 0.11 (2007-2017), annualized | 0.024, 0.048, 0.009 |
| Leduc and Wilson (2017), FRBSF Economic Letter 2017-30, 27 US metro areas, 1991-2015 | 0.35 (0.45 to 2008, 0.14 after) | 0.029 |
| Gali (2011), JEEA 9(3), US quarterly 1964-2007 | level effect 0.099 a quarter; impact coefficient 0.552 | 0.033; 0.18 as an upper bound |

The estimates put kappa_w at 0.01 to 0.05 a month, and nothing above about 0.15 to 0.2. At 0.15
the condition holds on every CI-pack province before the cap: 0.15 x 7.6 = 1.14 < 2.

The literature on discrete-time tatonnement names the same failure: Saari (1985, Econometrica
53(5)) built two-point cycles of iterative price mechanisms; Bala, Majumdar and Mitra (1998,
JEBO 33(3-4)) and Goeree, Hommes and Weddepohl (1998, same issue) show period doubling and chaos
as the adjustment speed grows. The remedy there is a smaller step, or a step scaled by the local
slope, which is what the cap is.

## Not settled here

- The 0.95 labour-share clip sets the largest slopes. Agricultural labour shares near 1 likely
  count self-employed mixed income as labour; a study of the clip and of sigma_FL against the
  labour-demand literature (Lichter, Peichl and Siegloch 2015, EER 80, a meta-analysis of 1,334
  estimates) would lower Lambda. The cap makes runs safe without it.
- kappa2 on (#908) diverges at every kappa_w and is a separate mechanism.

## Reproduce

```
cp -R tests/fixtures/pack-ci PACK
cargo run --release --bin ceteris -- calibrate --pack PACK --out CAL --no-epsilon-fit && cp CAL/* PACK/
CETERIS_PACK=PACK KAPPA2=0 cargo run --release -p ceteris-calibrate --example identification -- growth 32 > growth.txt
cargo run --release -p ceteris-calibrate --example block_region -- PACK growth.txt
cargo run --release -p ceteris-calibrate --example block_region -- PACK kappa_w
CETERIS_PACK=PACK cargo run --release -p ceteris-calibrate --example identification -- probe X1 ... X8
```
