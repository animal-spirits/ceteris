# Coupled-block limits off the default parameters: the prior members outside the region

Date: 2026-12-06. Issues: #1047 (from #1039; P3 gate item 6, #171). Pack: the CI pack calibrated
at format 12, runs with scratch code on main 539d9ed (not merged). Stage: Right.

## Question

ADR 0267 caps each cell's price gain at the share m (P03d) of its coupled block's limit gain,
and the calibration computes that limit at the default kappa1 (P03a, 0.05), m (0.5), eta (P41,
0.3) and wage parameters (P39 0.1, P40 0.5). A block within its margin there gets an infinite
limit. The P3 prior ensemble draws kappa1 log-uniform on 0.05 to 0.5 (the default is its lower
end), m on 0 to 1, kappa_w on 0.01 to 0.15 and eta on 0.1 to 1. trade SPEC, Block gain, says
so: "a run elsewhere is capped at the default limit's share, which the calibration at those
settings would refine". #1039 found a C4 member whose wage effect swings. Is it outside the
stability region, and what should cap a run off the defaults?

## Measurements

**The eight C4 members' block radius at their own draws** (`block::blocks` at each member's
kappa1, m, kappa_w and eta, wage caps of ADR 0511 applied; largest over the 32 blocks; P157 counts
a block stable to 1.002):

| Member | kappa1 | m | kappa_w | eta | Radius |
|---|---|---|---|---|---|
| 0 | 0.094 | 0.20 | 0.027 | 0.79 | 0.993 |
| 1 | 0.138 | 0.34 | 0.082 | 0.22 | 0.988 |
| 2 | 0.165 | 0.75 | 0.022 | 0.70 | 1.031 |
| 3 | 0.398 | 0.31 | 0.081 | 0.11 | 1.025 |
| 4 | 0.433 | 0.29 | 0.021 | 0.65 | 1.001 |
| 5 | 0.061 | 0.96 | 0.098 | 0.41 | 0.986 |
| 6 | 0.174 | 0.45 | 0.018 | 0.62 | 0.994 |
| 7 | 0.078 | 0.45 | 0.134 | 0.60 | 0.983 |

Members 2 and 3 are outside; member 4 is inside the tolerance. At member 3's draws, 3 of the 32
blocks leave (258 cells at 1.003, 942 at 1.004, 150 at 1.025).

**What moves member 3's radius** (one parameter changed from its draws): eta 0.3 gives 1.0007,
eta 0.2 1.017, kappa_w 0.04 1.019, m 0.15 1.032. At the default kappa1 0.05 with its m,
kappa_w and eta it is 0.989 (0.988 at the defaults). kappa1 and a low eta together take it out;
at the default eta, member 3 would be inside.

**What a run outside the region does** (member 3 alone, the J2 tariff at month 24):

- Drift off, as calibrated: the baseline rests at the steady state (mean wage 1,207.40 through
  month 720). The tariff starts an oscillation of about 30 months that grows over months 250 to
  450 and saturates near +-0.8 around a shifted mean, +2.3, the opposite sign to the reference
  (#1030's reversal at month 264).
- Drift on: from about month 400 the baseline wage runs a 34-month cycle (autocorrelation 1.00
  at lag 34) of about 1.1% (975 to 997); the tariff's effect, -0.34, is read against a cycle of
  +-11, so the graded ratio swings with the phase: 0.66, 1.09, 1.01, 2.09, 1.80, 1.63, 1.15 at
  months 144, 264, 384, 504, 600, 900 and 1,200.

**The same member with its block limits measured at its own parameters** (each leaving block's
scale b by bisection, gains b kappa_cell at radius at most 1.002, written into the run's
`MarketElasticity::limit`; this probe caps at the edge, without ADR 0267's margin m, so the rule
as specified damps more):

| Months | Drift off: wage sd | Drift off: effect | Drift on: wage sd | Drift on: effect |
|---|---|---|---|---|
| 480 to 600, before | 0.000 | +2.20 (sd 0.52) | 7.25 | -0.37 (sd 0.32) |
| 480 to 600, after | 0.000 | -0.53 (sd 0.06) | 1.14 | -0.32 (sd 0.05) |
| 600 to 720, before | 0.000 | +2.30 (sd 0.42) | 6.97 | -0.35 (sd 0.24) |
| 600 to 720, after | 0.000 | -0.48 (sd 0.09) | 1.11 | -0.32 (sd 0.16) |

The cycle goes, the drift-off effect takes the reference's sign, and the drift-on effect is
-0.32 against the drifted reference's -0.33 at month 720. The remaining drift-on wage spread
(sd 1.1 against 7.0) is a small residual oscillation and the drift's slow decline.

**A finite limit for every block at the defaults** (scale searched above b = 1 on the default
gains): every block's edge sits at about b = 2 (min 1.996, median 2.19 at eta 0.3; 2.00 and 2.22
at eta 0.1), which is the per-market edge of the cells already at their per-market cap (2 / J =
the gain over m at m 0.5). Capping at m L then cuts member 3's gains to about 0.031 in 12,356 of
12,358 cells, below the default 0.05, and brings it to 0.991. It caps the wrong thing: the
coupling is not what binds there.

**Cost** (CI pack, 4 cores): `block::blocks` at a parameter set 6 s, one radius pass over the
32 blocks 18 s, then about 10 passes over the leaving blocks alone. The calibration itself, which
the blocks need today, is 14 min.

## Reading

- ADR 0267's cap holds at the defaults and nowhere else that a draw can reach. A block within its
  margin at kappa1 0.05 has no cap at 0.4, and the limit is at eta 0.3 while the prior goes to
  0.1. The per-market cap (ADR 0263) and the wage cap (ADR 0511) are evaluated at the run's own
  parameters; the block cap is the one guard that is not.
- Outside the region a run's dynamics are a cycle, not an equilibrium path, and a comparison read
  at one tick samples its phase. That is not a property of the economics the gate grades.
- Measuring the limit at the run's own parameters removes the cycle with the margin to spare.
  Extending the default limit to every block does not: at the defaults the edge is the per-market
  one, and the coupling that member 3 meets appears only at its eta.

## Options

- **A. Measure each block's limit at the run's own parameters.** The same rule (ADR 0267: scale
  b with gains kappa_cell / m, limit b kappa_cell / m), evaluated at the run's kappa1, m, eta,
  kappa_w, delta_w and mode wherever they differ from the calibration's. Needs the block map at
  run time: the calibration writes its parameter-free coefficients to the pack and the run builds
  the blocks from them. Cost a block build and one radius pass per distinct parameter set, plus
  bisection of the blocks that leave; a run at the defaults reads the stored limits and does not
  move.
- **B. A finite default limit for every block.** Measured above: too tight (cuts gains below the
  default in nearly every cell) and still blind to eta.
- **C. Truncate the prior to the region.** Redraw a member whose blocks leave. Needs the same
  measurement as A, changes the registered prior after results, and drops members instead of
  slowing their blocks, as the per-market cap does.
- **D. Record only.** Leaves members 2 and 3 cycling in the graded ensemble, against the stated
  purpose of ADRs 0263, 0267 and 0511 (every value the search or the prior tries stays inside
  the region, 15.2).

Recommendation: A, because it is the rule the design already has, evaluated where a run is, as
the per-market and wage caps already are; it is measured to remove the cycle; and it leaves the
defaults, their goldens and the calibration's limits unchanged. Every run off the defaults
should get it, not only the prior ensembles: a sweep or an edit of kappa1 or eta is the same
case.

## Sources

- `docs/research/wage-rule-stability-2026-12-01.md` (ADR 0511's wage cap and the block limit in
  kappa_w).
- trade SPEC, Block gain (ADR 0267) and Per-market gain (ADR 0263).
- #1039 (the member), #1030 (the reversal at month 264).
