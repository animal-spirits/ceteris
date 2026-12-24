# Balanced-growth spike: labour step against the moving reference (#211)

Date: 2026-11-30. Main 470f0fc, P2 fixture (4 countries, 25 provinces), release build, cloud
Linux. One-day spike for #211 (ADR 0243, econ SPEC "Moving reference"); spike code not merged.
No pack run: no built pack in the cloud session.

## Question and go/no-go (fixed before the run)

Can the ABM track the moving GE reference within ADR 0243's 1% band? A labour-force trend of
n per month makes a first-order system with time constant tau lag its target by about n tau.
Spike: step country 0's labour force by 1% at tick 0 (scaling pops' labour force and province
supply after the world is built from the data state), run frictionless, and measure the ticks
until the country-0 wage gap in excess of the unstepped run falls to 1/e of its first value.
Go if tau <= 4 ticks, so that n = 0.25% a month (3% a year, an assumed upper value of 1995 to 2005
labour-force growth) lags by at most 1%.

## Finding 1: the merged path solver broke Walras's law

`path::at_month` scaled province labour supply but not pops' effective labour e_k LF_k. Pops' wage
shares are e_k LF_k / L^s, so pops were paid 1 / (1 + n)^t of the wage bill. The labour equation
the price index replaces (province 10) then did not clear at the root:

| Common labour step | Dropped-equation residual | Province 10 reference wage |
|---|---|---|
| 0.1% | -0.0113 | +1.4% |
| 0.3% | -0.0328 | +4.2% |
| 1% | -0.0990 | +14.2% |

The ABM, which pays the whole bill, settled 0.8% from the unstepped reference and 12.9% (wage),
10.4% (price) from the stepped one at tick 600. Scaling pops' effective labour with their
province's closes it: residual 5e-11 or less at every step size. The existing test
`growing_country_labour_moves_the_reference` checks only the solved residual, so it passed.
Fixed in this PR with `country_trend_path_clears_the_dropped_labour_market`.

Population was not scaled either, so on the path income per person grew at n_i + g_i, not g_i.
RFC 0376 D1 grows population with the labour force on the reference path.

## Finding 2: after the fix, go

Gaps to the stepped reference (max relative, index-normalized as V1), frictionless:

| Step | Tick 240 wage / price | Tick 600 wage / price |
|---|---|---|
| none (V1 floor) | 4.7e-4 / 9.4e-4 | |
| common 1% | 9.4e-4 / 2.0e-3 | 1.2e-3 / 2.5e-3 |
| country 0, 0.5% | 6.0e-4 / 1.0e-3 | 3.9e-4 / 6.1e-4 |
| country 0, 1% | 7.8e-4 / 1.4e-3 | 7.4e-4 / 1.1e-3 |
| last country (island), 1% | 4.6e-4 / 1.1e-3 | 6.3e-4 / 1.3e-3 |

Step response: the excess country-0 wage gap is 0.85% at tick 1 (the reference wage moves 0.64%)
and below 1/e of that by tick 2. tau = 2 ticks, lag 0.5% at n = 0.25% a month: **go**. The bound
holds up to n = 0.5% a month (6.2% a year).

With frictions on (default parameters) tau is 15 ticks, a 3.75% lag at the same n. ADR 0243's 1%
test is frictionless, so this does not fail it. The no-burn-in test compares the gap over ticks 1
to 12 with ticks 109 to 120; a steady lag is the same at both ends. With frictions the ABM sits
about n tau behind the path, which is the friction ADR 0243 says the gap measures.

Path solve cost: 26 annual dates (25 years) in 1.5 s on the fixture, 0.06 s a date.

## Limits

- A step is a proxy for a ramp; the n tau rule assumes first-order adjustment.
- Fixture only. The pack's n_i are not built yet; the 0.25% a month bound is assumed, not read
  from ILOSTAT. Countries above 0.5% a month would need a smaller tau or a looser band.
- The 1995 to 2005 labour-force means can exceed population growth (participation); D1 grows
  population at n_i on the reference path only. P4 demography sets the ABM's population.

## Money width

Ledger balances are already `i128` in memory (ADR 0106); narrow accounts are asserted within i64
and encoded as 8 bytes. ADR 0243 option (a) makes every account wide: arithmetic is unchanged and
only the snapshot encoding and the range check change, so no speed spike is needed. It moves
every golden hash once.

## What waits for the kernel freeze

Pack trend columns (n_i from ILOSTAT), stage 5 trends, the wage rule with g_i (RFC 0376 D2) and
all-wide money each change the run path or a golden. They land after the flagship passes and
the freeze lifts (`reports/delivery-risk-2026-11-13.md`).

## Update, 2026-12-24

The labour force now follows the cohorts, so a run was compared with the moving reference (RFC 0585). The
gap was larger than this spike's lag rule allows, because money did not grow with the economy. With money
that grows with the workforce's output, the gaps are within the band and neither trend columns nor deflated
pipelines are needed.
