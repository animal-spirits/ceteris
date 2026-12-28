# RFC 0673. Price cuts on unsold stock are on by default

Status: accepted
Date: 2026-12-28
Design sections: 8.2, 14.2
Release: 1.0, P5a (#1907, #1932)
Research: none of its own; it takes up D3 of RFC 0666

## Summary

RFC 0666 turned on three of four finished sections and left out `section.markdowns`: after borders a tenth dearer three countries never settled with it. RFC 0670 found why and mended it. Its row said that the section becomes a default with the next approval of stored results. RFC 0671 needs such an approval too, so both go together.

## Decisions

### D1. Do sellers with far too much stock cut its price in every world?

Options:

- A. Yes, in every world. The gates run with it on already: the rate-shock gate and the border run at ten times the costs. Without it a market with years of unsold stock keeps its price, and its makers go on producing for the warehouse.
- B. No. The default model then differs from the one that its gates test.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28. The stored results that it moves wait for his approval.
Row: ADR 1211

The value 0 at the start of a run switches it off (RFC 0666 D2).

## Pass criteria

Written before any run with the section on by default.

1. `p3_gate_ci` and `p3_reference_ci`, the closed gate of P3 and the tariff against the reference model, pass unchanged.
2. The benchmark tests of `ceteris-calibrate`, ACR formula included, pass unchanged.
3. `dear_borders`, `household_response`, `sfc_ci`, `price_level`, `steady_state` and `swings_report` pass unchanged.
4. A calm run of 50 years: world output and jobs within a tenth of a percent of the run without it.

## Results

1. `p3_reference_ci` passes unchanged: every month and ten-year figure of the tariff that it compares agrees with the reference model, 44 of 44. `p3_gate_ci` passes too: with common random numbers all four intervals of the tariff are narrower than with independent ones (6.6e8 wide against 2.3e9 for US manufacturing output), the null intervention gives its parent back, and a run relabelled from 2000 to 2100 keeps its hashes.
2. Met. The benchmark tests and `acr_formula_holds_under_costlier_borders` pass unchanged.
3. Met. All six pass unchanged.
4. Met. With the section on and off, 50 calm years of the CI pack print the same world output and jobs to four digits at every year.

What changed in tests:

| Test | Change | Reason |
|---|---|---|
| `frictionless_unemployment_is_the_natural_rate` | 34 rationed cells where 54 stood | the list holds cells of the old default; the assertion on unemployment is untouched |
| `autarky_has_no_selection` | a buyer's price is compared with the market's price times Gamma, where it was compared with the market's price | the test allows Gamma four roundings of its own (RFC 0200) and allowed the two together no more than that; at the new prices they add up to five. With Gamma taken out the price is still up to five roundings off, from the powers in the price index, so the allowance is sixteen |
| `rfc0625` | `section.markdowns` off | price cuts hide the posted-price rule that the test is about |

## Spec changes

- 8.2 and 14.2; econ SPEC and trade SPEC, Markdowns; `specs/SWITCHES.md`.

## References

- RFC 0592, RFC 0666, RFC 0670.
