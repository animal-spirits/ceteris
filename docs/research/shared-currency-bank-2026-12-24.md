# Which country's bank sets a shared currency's rate, and what it reads

Date: 2026-12-24. Issue #1433. Feeds RFC 0571.

## Question

The policy-rate shock of P5a gate item 2 (ADR 0619) on the full pack, country 226, the United
States, moved output and prices with the expected signs and left the effective exchange rate at
0.00000 over months 0 to 2, its largest move at month 48 (Mac, main 195a552a, RFC 0504). The rule
of system 231 raises the shocked currency by the rate differential in the first month: about 0.0008
for 100 bp. Why did the full pack show nothing?

## What the terms show

System 231 sets `ln e_j(t) = ln m_j(t-1) + ln((1 + i_j) / (1 + i*)) - Gamma_j Q_j(t)`, so the
response of the trade-weighted rate splits exactly into the expectation's, the rate
differential's and the financier's premium's. `policy_shock_fx.rs` prints the split. On the
recut CI pack (branch of #1708 at 792c432d, calibrated without the epsilon fit, member 0, country
30, the United States, 1e-6 log points):

| Month | Effective rate | Expectation | Rate differential | Premium | Own rate, bp |
| --- | --- | --- | --- | --- | --- |
| 0 | 785 | 0 | 785 | 0 | 100.0 |
| 1 | 627 | 44 | 602 | -20 | 79.4 |
| 3 | 439 | 104 | 374 | -38 | 50.0 |
| 6 | 305 | 148 | 184 | -27 | 25.0 |
| 12 | 140 | 159 | -82 | 63 | -15.1 |
| 24 | 335 | 215 | 62 | 58 | -1.0 |
| 48 | 321 | 306 | 6 | 9 | -2.6 |

- The appreciation comes at once and is the differential; its largest month is 0.
- It does not return to zero: the anchoring expectation keeps `1 - 2^(-1/12)` of every past
  move (the unit root of RFC 0367), which leaves about 40% of the first month's move at month 48.
- Pegs on the dollar (China, weight 0.058) hold through month 12, which takes 6% off the impact. In
  this run China's peg has broken by month 24.

So neither the partners' rules nor the expectation cancels the shock on this pack. What differs on
the full pack is the list of countries.

## The cause

Both places that choose a currency's bank, `Currencies::open` and `sections::central_banks`, take
the first country by index. The CI pack has one dollar country. The full pack lists countries by
ISO code, and `currencies.toml` puts ASM, FSM, GUM, IOT, MHL, MNP, PAN, PGA, PLW, PRI and TCA on
the dollar before USA. The numeraire's rate `i*` was American Samoa's. (Read from the code and the
table; the full pack is not on this host.)

- On main 195a552a every bank floated on Taylor (1993), so the shock raised the United States' own
  rate, which its investment read, and no exchange rate read it.
- Since #947 the other countries of a currency follow its first one. The United States now follows
  American Samoa: a shock on it moves nothing, and "the largest floating economy" is another country.

Reproduction: the same CI pack with Malta (index 22) put on the dollar, ahead of the United States
(30).

| Code | Largest floating economy | Effective rate at month 0 | Own rate at month 0, bp |
| --- | --- | --- | --- |
| Before | 31, the rest of the world | 0 | 0 |
| After | 30, the United States | 0.000784 | 100 |

The same holds for the euro, whose first country is Austria on the CI pack, and for every other
shared currency. It is more than whose shock counts: the bank read its own country's inflation and
output gap, so the dollar's rate answered American Samoa's prices. RFC 0496's study records a
numeraire rate of 146% a year at month 58 of member 5; whether that was American Samoa's inflation
has not been checked.

## What the banks read

- ECB, introductory statement of 13 October 1998
  (https://www.ecb.europa.eu/press/pressconf/1998/html/is981013.en.html): price stability is "a
  year-on-year increase in the Harmonised Index of Consumer Prices (HICP) for the euro area of
  below 2%", and the Council "will base its decisions on monetary, economic and financial
  developments in the euro area as a whole". The page was read through a fetch tool.
- `econ_monetary` already holds the euro's r*, g and pi* for the euro area (ADRs 0678, 0680).
- The Federal Reserve's mandate is the United States' economy. The pack's other dollar countries
  weigh little in the area's consumption and output, so the area's figures and the United States'
  are close; their size on the full pack has not been measured.

## Effect on earlier results

- `section.monetary`, `section.currencies` and `section.fx` are off by default
  (`specs/SWITCHES.md`). No golden, no flagship run and no P3 gate item switches them on.
- Every full-pack run of P5a gate item 2 before this change read the wrong bank. Its exchange-rate
  criteria have to be measured again; its output and price results on main 195a552a rest on the
  United States' own rate but on exchange rates that followed American Samoa.
- Seed 27's overflow (#1188) is in the baseline of the same configuration, so its exchange rates
  followed the same bank. Whether it still overflows is a full-pack run.

## Limits

- One member, on the CI pack, without the epsilon fit. The 32-member score on this pack is a
  development check, not the gate (ADR 0621).
- A currency area's price level weighs its countries by consumption at base prices, not by the
  HICP's yearly country weights.
