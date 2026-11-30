# US-China 2018 welfare sign: economics, not accounting

Date: 2026-11-30. Issue #709; RFC 0370 (PR 716, proposed). Kernel freeze: diagnostics only, no
kernel or band change.

## Question

The RFC 0350 US-China 2018 case gives USA welfare +0.0044% (full pack, #684 fit) against the
band [-0.1%, -0.02%]. RFC 0370 narrowed the cause to a third-country terms-of-trade gain or an
accounting defect in pop income (rebate, payments). Which is it?

## Method

`benchmark::welfare` measures d ln I - sum Omega d ln q from pop income and buyer prices. The
trade envelope measures the same welfare from trade flows alone, never reading pop income or
the rebate: for an economy whose only distortions are tariffs,

dW = [sum over partners and traded goods of X d ln p_X - M d ln p_M + t p dM] / I

(export and import terms of trade at origin unit values, Tornqvist weights over base and shocked
flows; tariff revenue on quantity changes, trapezoid in t, so base MFN tariffs on diverted
trade count). An accounting defect in income shows up as a gap between the two that the trade
side cannot produce. `crates/ceteris-calibrate/tests/us_china_envelope.rs` (pack-gated,
report-only) runs both on five shocks.

Pack: the CI pack (`tests/fixtures/pack-ci`, 32 countries, `calibrate --no-epsilon-fit`), default
price rule, 1,200 ticks. It reproduces the miss: USA +0.0035% (full pack +0.0044%). All runs
stationary (max |d ln p| over the last 50 ticks at most 1.3e-7). CI-pack numbers are
indicative; the full pack at the #703 rescore stays the authority (RFC 0353).

## Result (USA, share of income, 1e-5)

| Shock | Measured | Envelope | Exports ToT | Imports CHN ToT | Imports other ToT | Revenue CHN | Revenue other | Gap |
|---|---|---|---|---|---|---|---|---|
| RFC 0350 file (US 6.1, CHN 7.6 points) | +3.55 | +1.08 | +2.74 | +1.64 | +1.15 | -5.41 | +0.97 | +2.47 |
| US tariff only, 6.1 | +10.30 | +6.67 | +5.49 | +2.52 | +2.30 | -5.15 | +1.51 | +3.63 |
| China retaliation only, 7.6 | -6.79 | -5.56 | -2.79 | -0.96 | -1.14 | -0.14 | -0.54 | -1.23 |
| US tariff only, 3.05 | +6.47 | +4.57 | +2.96 | +1.45 | +1.29 | -1.95 | +0.82 | +1.90 |
| US tariff only, 12.2 | +12.55 | +5.44 | +9.50 | +3.87 | +3.71 | -14.26 | +2.61 | +7.11 |

Base: US imports 7.2% of income, from China 0.41%, exports 3.1%; US base tariffs on China
2.35% (primary) and 2.06% (manufactured).

## Findings

1. The sign is economic. The envelope, which reads no income or rebate, gives a US gain of
   +1.1e-5 for the RFC 0350 shock. The terms-of-trade gain (+5.5e-5: US export prices up,
   China's and third countries' export prices down) exceeds the efficiency loss on Chinese
   imports net of revenue on trade diverted to MFN-tariffed partners (-4.4e-5). This is the
   long-run optimal-tariff channel of RFC 0370 item 1. Only 30% of it is on China; 70% is
   third-country terms of trade on both sides of the US account.
2. The US tariff alone has the textbook optimal-tariff shape: the gain rises from 3.05 to 6.1
   points and falls from 6.1 to 12.2 in the envelope (4.6, 6.7, 5.4). China's retaliation alone
   is a loss. The RFC 0350 shock is close to their sum (+10.30 - 6.79 = +3.51 against +3.55).
3. Not a rebate miscount. The China rebate is about 2.5e-4 of income at 6.1 points (estimate from the flows above); dropping or
   double counting it would move welfare by that much. The gap is a tenth of it.
4. A residual exists and is first order: measured minus envelope is +1.9, +3.6, +7.1 (1e-5) at
   3.05, 6.1 and 12.2 points, linear in t (gap/t 6.2e-4, 5.9e-4, 5.8e-4). Second-order
   approximation error would scale with t^2. Candidates, unmeasured: income outside goods
   trade that the envelope leaves out (market cash and freight margins paid as dividends,
   foreign dividends of ADR 0310), and unit-value composition in the terms of trade. Either
   way, removing the whole residual leaves the sign positive (finding 1), so it is not the
   cause of the miss.
5. The RFC 0370 D1 statistic on the CI pack: T = (d ln I_US - d ln I_row) x imports = +1.2e-4
   against welfare plus the hand efficiency loss, 3.5e-5 + 1.5e-4 = 1.85e-4: within a factor
   of 2, so D1 A would read horizon mismatch. Indicative only; D1 is read at the #703 full-pack
   rescore. The hand loss of 0.015% assumed China imports at 1% of income; the pack has 0.41%
   and a measured China efficiency-net-of-revenue term of -5.4e-5.

## Consequence

- The root cause is the model object: a long-run general-equilibrium steady state in which a
  6.1-point US tariff on China is below the optimal tariff, scored against a short-run
  measured loss with complete pass-through (Fajgelbaum et al. 2020). This supports the
  tier-2 horizon-mismatch reading of RFC 0370 D1 A, owner mechanism #200 (short-run price
  response), and D2 A (all-partner shock), subject to the full-pack read at #703.
- No accounting bug was found that moves the sign, so no pinning test is added. The first-order
  residual (finding 4) is open, below the sign, owner Antonio, recorded here for the #703 read.
