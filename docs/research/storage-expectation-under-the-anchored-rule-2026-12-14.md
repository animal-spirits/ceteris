# The storage expectation under the money-anchored rule

Date: 2026-12-14. Issue #1375 (found by #1373). Main 939ad4d.

## Question

A stored good's origin market keeps an expected log-price change pi^e_og that moves by g_s
(P146) toward the cell's step (ADR 0091). Under the money-anchored rule (ADR 0338) that step is
a_o (l_o - lbar_g) + kappa_b (lbar_g - lbar) - kappa_m (ln(I / I0) - ln(M / M0)). #1375 reports
that on the p2 fixture with good 0's psi at 120 the calibration stops ("the anchored nominal
block of cell 0 is unstable at every gain scale down to 2^-12"), that zeroing kappa_b brings the
radius below 1, and asks whether the expectation should follow the own term only.

## What the literature says storers forecast

- Deaton and Laroque (1996, JPE 104(5), read in the source): "for positive inventories, the
  expected price next period must be the current price plus carrying costs" (p. 901); "There is
  a constant real rate of interest r" (p. 901); "The price data are indexes of annual average
  prices divided by an index of the U.S. consumer price index" (p. 906). One market per
  commodity: the price forecast is the commodity's own price, the whole of it.
- Deaton and Laroque (1992, REStud 59(1)): abstract only (NBER WP 3439). "The classical theory
  of commodity price determination integrates myopic supply and demand on the one hand with
  competitive storage (speculation) under rational expectations on the other." The body was not
  read.
- Frankel and Hardouvelis (1983, NBER WP 1121, read in the source): "Commodities are storable
  and thus subject to the arbitrage condition that their expected rate of change minus storage
  costs, is equal to the short-term nominal interest rate." The arbitrage is on the nominal
  price change against a nominal rate. P56's k holds a nominal rate (0.0047 a month, the 2000
  US bill rate), so the matching expectation is the nominal step, nominal term included.
- Santeramo (2021, MPRA 107454, read in the source), storage with trade between two markets:
  "Rational arbitrageurs, based on their information sets, forecast prices at exporting and
  importing location" (p. 6); storage is not chosen when "prices at time t+1 and time t are
  expected to differ by less than storage costs" (p. 30). The storer forecasts its location's
  price, which trade ties to the other market's.
- Williams and Wright (1991), Storage and Commodity Markets: only the publisher's chapter
  summaries were readable. Competitive equilibrium with storage: "many risk-neutral,
  price-taking storers"; "the way in which expectations are generated is important".
  Interaction of storage and trade: "National storage responds in quite different ways to world
  prices and availability". The chapters were not read.
- Mitra and Boussard (2011, Fordham DP 2011-05, read in the source): storers with a Nerlovian
  adaptive expectation of the market price; "the equilibrium point is an unstable saddle point
  for a wide range of parameters"; storage "may contribute to the endogenous volatility of
  agricultural commodity prices by increasing the likelihood that prices become chaotic". A
  storage loop with backward-looking expectations that leaves its region at high speculation
  is a known property, not a defect of one rule.
- Westerhoff and Reitz (2005, Physica A 349): abstract only. Trend-extrapolating traders in
  the US corn market reinforce mispricings.
- Gouel (2012, J. Economic Surveys 26(1)): not read (the postprint server refused the fetch).

No source read has a storer forecasting its price relative to the same good elsewhere. The
relative term a_o (l_o - lbar_g) is zero for every origin when a shock is common to the good
(a world harvest failure), which is the shock competitive storage exists for (DESIGN 15.7).

## The stock-flow rule's precedent

Under the stock-flow rule pi^e_og follows the cell's whole step, the world pi^e included (trade
SPEC, Competitive storage; `Markets::reprice`). The block map's row reads g_s kappa_i e_i
because the map is linearised at pi^e = 0, and kappa_i e_i there carries the good-level part of
the gap at the same gain. The anchored rule's whole step is the same rule, not a wider one.

## The fixture

Throwaway probe on main 939ad4d (not committed; the psi 120 stop and its three radii are kept
by `psi_120_stops_the_fixture_and_names_the_mode`): the p2 fixture calibrated with storage on at
the approved values except good 0's psi, the anchored blocks built as `block::nominal_limits`
builds them (a_o at its J2 cap, kappa_b at its cap, P177 0.2), four blocks (57, 57, 57, 6
cells), 55 stored cells. Radius is the worst block's. Expectation rules tried:

- A: the relative term, a_o (l_o - lbar_g).
- B: the whole step (as built).
- C1: the step less the nominal term. C2: the step less the index's change (a real step).
- D: a_o l_o, the stock-flow map's form. E: the relative and nominal terms.

Reproduction: at psi 120 the default mode stops with the issue's error under B. Frictionless
calibrates at 10.42, 60, 70 and 90 to 120, with no finite limit.

First failing psi, default mode (60, 70, 80, 90, 100, 110, 120 tried):

| Rule | No limit binds | Limits bind | Calibration stops |
| --- | --- | --- | --- |
| B, C1, C2, D | to 70 | 80 (kappa_m 0.022 to 0.148, a_o limit 0.017 to 0.022) | 90 |
| A, E | to 80 | 90 (kappa_m 0.029 to 0.033, a_o limit 0.013) | 100 |

At psi 10.42 and 40 every rule reads the same to four digits: 0.9940 at the run's gains and at
gains / m, the expectation's own root 1 - g_s.

At psi 80, gains / m: B 1.0029, C1 1.0028, C2 1.0031, D 1.0035, A 0.9997, E 0.9999. The
good-level term reaching the expectation is what tips the block first; the nominal term does
nothing.

At psi 120, radius by a_o scale (2 is gains / m, 1 the run's gains), kappa_m 0.2:

| a_o scale | 2 | 1 | 0.5 | 0.25 | 0.1 | 0.025 | 2^-12 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| B | 1.0212 | 1.0166 | 1.0141 | 1.0131 | 1.0158 | 1.0229 | 1.0251 |
| A | 1.0174 | 1.0132 | 1.0106 | 1.0092 | 1.0157 | 1.0229 | 1.0251 |
| C2 | 1.0212 | 1.0170 | 1.0144 | 1.0132 | 1.0158 | 1.0229 | 1.0251 |
| D | 1.0236 | 1.0158 | 1.0120 | 1.0098 | 1.0157 | 1.0229 | 1.0251 |
| stock-flow map, all gains scaled | 1.0722 | 1.0220 | 1.0138 | 1.0081 | 1.0035 | 1.0009 | 0.9999 |

No rule has a stable a_o at psi 120. At kappa_m 0 and a_o at its cap the worst block reads
1.0140 under B, 1.0103 under A, 1.0143 under C2 and 1.0134 under D. With g_s 0 (no expectation
at all) the worst block reads 1.0072 at P177 0.2, and cell 0's block 1.0018 at kappa_m 0
(1.0096 with the expectation as built), inside the tolerance P157: without an expectation the
scan would find a small kappa_m. With kappa_b 0 the same block reads 1.0113, no better. So the
storage loop's own momentum at the origin gain holds the block out, and every rule keeps that
term. psi 120 is 2.4 times the single market's psi limit (49.75 at the fixture's eps, trade
SPEC, Storage loop). The stock-flow rule's map is outside too (1.022) and its block scale
brings it back only at 2.5% of its gains (scale 0.0249, 0.0242, 0.0303).

The issue's table does not show what it was read to show. Its rows are at a_o x 2^-12, and
there the anchored map is unstable at kappa_b's cap whatever storage does: 1.0263 at psi 10.42
(kappa_m 0.2; 1.016 at kappa_m 0), 1.04 with the stored states removed. Below about a quarter of
its capped a_o the map is outside at every psi (1.017 at 0.1, psi 10.42). "kappa_b 0 mends it" is
that mode, kappa_b with no origin gain beside it, not the expectation's coupling. ADR 0593
left the scale off kappa_b ("Not measured"); scaling kappa_b with a_o brings the small-gain
end to 1.000 to 1.005, and scaling kappa_m too to 0.998 to 1.001 (psi 10.42), 1.0002 to 1.0015
at psi 120 below scale 0.1.

## The CI pack

The CI pack (`tests/fixtures/pack-ci`, 1340 provinces, 32 countries), exported with storage
on, no epsilon fit, good 0's psi set by the probe, rules B and A:

| psi | mode | B | A |
|---|---|---|---|
| 10.42 | default | calibrates, no finite limit | not run |
| 20 | default | calibrates, kappa_m 0.2, 150 cells a_o-limited, smallest limit 0.02606 | the same figures |
| 20 | frictionless | calibrates, no finite limit | calibrates, no finite limit |
| 40 | both | not run (probe stopped, about 25 minutes a psi) | not run |

At psi 20 the two rules give the same limits to the printed digits. The CI pack does not
reproduce the full pack's frictionless stop between psi 18 and 20 (#1373), so cell 55's mode
is not measured here; it needs the full pack on the Mac.

## Reading

1. The coupling #1375 names is real but small: dropping the good-level term from the
   expectation moves the fixture's first failing psi from 90 to 100. It does not lift the
   limit, and psi 120 fails under every rule.
2. The fixture's failure is in the default mode at psi 80 to 90, eight times the approved
   10.42. The full pack's is frictionless at psi 18 to 20 in one block of 103 cells (#1373).
   The fixture does not reproduce the pack's mode, so nothing here says what would move cell
   55's limit.
3. Storers forecast their own price, whole (Deaton and Laroque; Frankel and Hardouvelis;
   Santeramo). Rule A would stop storage from reading a shock common to the good. The whole
   step is also what the stock-flow rule does.
4. What the anchored limits can scale is a separate question from what storers expect: a_o
   alone cannot bring a block back below about a quarter of its cap, whatever psi is.

## Not read or not done

- Williams and Wright (1991): summaries only. Deaton and Laroque (1992), Westerhoff and Reitz
  (2005): abstracts only. Gouel (2012): not read.
- The full pack's cell 55 block: not probed (the pack is on the Mac).
- No run, only the block maps: the rules differ in a run by the same terms the maps carry.
