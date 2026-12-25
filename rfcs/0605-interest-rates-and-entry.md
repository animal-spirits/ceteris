# RFC 0605. Interest rates and the entry of firms

Status: accepted
Date: 2026-12-25
Design sections: 7.4, 17.1 (P52, P231); econ SPEC, Firm entry and exit; ADRs 1026, 0697
Release: 1.0, P5a (#535)

## Summary

RFC 0590 left two shortcuts: the interest rate does not discount what a new firm is worth, and entrants do not pay their costs. This RFC closes both. A higher real cost of capital now lowers the value of an entrant, so fewer firms start. Entry costs stay uncharged, with a reason instead of a shortcut.

## Decisions

### D1. How does the rate enter an entrant's value?

A firm's surplus lasts until the firm dies, a share `d = 1 - (1 - P219)^4 = 9.6%` a year. At a real rate `R` a yearly surplus of 1 is then worth `1 / (R + d)`.

Options:

- A. `v = v0 (r^e / J) (R0 + d) / (R^L + d)`, `R^L` the real rate entrants discount at (D2) and `R0` its value in the first quarter. `R` is the cost of capital of the 7.4 order rule (policy rate, credit spread, equity premium, corporate tax and the premium of banks short of capital) less the inflation of the last twelve months, as the central bank measures it (RFC 0595) and as Holston, Laubach and Williams measure their real rate, not below 0. The model's expected inflation would not do: it starts at 0, while the opening policy rate has the target inflation in it. Without a central bank no nominal rate answers inflation, and `R` is the spread alone.
- B. Leave it out. Tight money and thin banks then slow investment but never the birth of firms.

Recommendation: A. It adds no parameter, uses the rate that investment already uses, and is exactly 1 where no rate moves.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1055

### D2. How fast does a change in the rate reach entrants?

At `R` near 5% the value lasts `1 / (R + d)`, about seven years. A full point on the rate for all that time takes 7% off it. But a policy move is mostly short: Gurkaynak, Sack and Swanson (2005, Table 5) find that a one-point surprise in the policy rate moves the five-year Treasury yield by 0.28 (standard error 0.04) and the ten-year yield by 0.13 (0.04).

Options:

- A. Entrants discount at a long rate that closes P231 = 0.2 of its gap to the current rate each quarter: the response of a yield between five and ten years on impact, and all of a change that lasts, half of it within three to four quarters.
- B. The current rate. A one-point policy move would cut entry by about a fifth in its first quarter.
- C. Only the policy rule's own forecast of its rate. The model's agents have no such forecast.

Recommendation: A. Estimates of entry after a one-point tightening are small to moderate and disagree. Read (2020) finds 0.9% fewer new establishments after three years, not significant (1992 to 2016). Gamber (2025) finds 2.6% fewer establishments after six quarters, births and deaths together (1993 to 2019). Lee and Van Zandweghe (2015) find no significant response of births. A is in this range, B is above it.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1056

### D3. Do entrants pay their costs?

Options:

- A. No charge. The capital that new firms need is bought by the cell's orders (7.4), so charging it again would count it twice. What is left is the cost of becoming a firm. Official fees average 47% of a year's GDP per head over 85 countries in 1999, 66% with the time they take, and 0.5% and 1.7% in the United States (Djankov, La Porta, Lopez-de-Silanes and Shleifer 2002, Table III). The replacement of dying firms is in the accounts of 2000 that the model starts from, so only entry beyond it could be charged. For a firm of five workers 66% of GDP per head is about 13% of a year's output. The largest rise in RFC 0590's runs, 11.5% more firms over fifteen years, would then cost 0.1% of the sector's output a year.
- B. Charge labour or goods at P52 per entrant. It needs a cost per sector that no source gives net of capital, for an effect of that size.

Recommendation: A, and P52 leaves the register's open data: the level cancels in the entry rule and is not charged.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-25.
Row: ADR 1057

## Results

CI pack, `section.monetary` and `section.entry_exit` on, a one-point rise of the United States policy rate from month 13, against the run without it; United States firms weighted by base value added; 2026-12-25.

| Month | Short rise (half-life 3 months): rate, points | Entrants | Size of the firms | Lasting rise: rate, points | Entrants | Size of the firms |
|---|---|---|---|---|---|---|
| 15 | +0.63 | -2.6% | -0.1% | +1.0 | -3.2% | -0.1% |
| 18 | +0.31 | -3.3% | -0.2% | +1.0 | -5.6% | -0.3% |
| 24 | +0.08 | -2.6% | -0.3% | +1.0 | -8.6% | -0.7% |
| 36 | -0.01 | -0.9% | -0.4% | +1.0 | -11.1% | -1.8% |

The short rise stays between Read's insignificant 0.9% on entrants and Gamber's 2.6% on all establishments.

The run without a rise is not at rest: entrants are worth 12% more after three years. The central banks of the model see no inflation where their target is 2%, and hold real rates 1.7 points under neutral for good. That is not this rule's doing, and the 7.4 order rule has it too. #1818 fixes it for both.

## Tests

1. A real rate a point higher moves an entrant's value by P231 of the full effect in the first quarter and by all of it in the end, and the size of the cell follows; a rate that does not move leaves the value at exactly 1.
2. A policy-rate shock lowers the value and the entry of firms in the country it hits.
3. With no central bank and no banks the value stays at exactly 1.
4. The rates survive a snapshot.

## Spec changes

- 7.4, 17.1 (P52, P231); econ SPEC, Firm entry and exit; specs/SWITCHES.md.

## References

- Djankov, S., R. La Porta, F. Lopez-de-Silanes and A. Shleifer (2002). The regulation of entry. Quarterly Journal of Economics 117(1), 1-37.
- Gamber, W. (2025). Firm dynamics, inflation, and the transmission of monetary policy. Federal Reserve Board, FEDS 2026-003.
- Gurkaynak, R. S., B. Sack and E. T. Swanson (2005). Do actions speak louder than words? The response of asset prices to monetary policy actions and statements. International Journal of Central Banking 1(1), 55-93.
- Lee, Y. and W. Van Zandweghe (2015). Monetary policy and firm entry and exit. Federal Reserve Bank of Kansas City, The Macro Bulletin, 20 August 2015.
- Read, M. (2020). Monetary policy and firm dynamics. arXiv:2011.03514.
