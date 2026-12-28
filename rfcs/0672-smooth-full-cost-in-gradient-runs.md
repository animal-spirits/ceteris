# RFC 0672. Gradients see the full cost that a short market asks

Status: accepted
Date: 2026-12-28
Design sections: 15.2, 25 (ADR 0096)
Release: 1.0, P9 (#1931)
Research: none of its own; it carries ADR 0530 to the rule of RFC 0626

## Summary

With `section.full_cost` on, a market with more orders than goods asks at least its full cost (RFC 0626). The rule has four kinks: where orders pass goods, where stock passes its target, where the cost passes the price, and where the orders need more than normal labour. The calibration build turns every other minimum and maximum of a price into a soft one at a temperature tau (ADRs 0530 and 0533), but holds these at their outcome, so its derivatives miss them. The rule also reads the elasticity between labour and capital (`econ.sigma_fl`) as a constant, so no derivative with respect to it passes through the cost. With the section on by default (#1907) the two gradient tests had to switch it off.

## Decisions

### D1. How does the calibration build carry the full cost?

Options:

- A. Each of the four kinks takes the soft minimum or maximum of ADR 0530 at the build's temperature, over a ratio, so that tau means the same in every market. A run without a temperature keeps its results to the last bit.
- B. An ADR says that gradients are taken with the section off (status quo). A calibration would then fit another model than the one that runs.
- C. One smooth switch over the whole rule. It needs a width of its own, a new number with no source.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28; carries ADR 0530 further.
Row: ADR 1209

## Results

Both tests run with the default sections and pass on limits that have not moved. On the fixture from month 24, over 12 months:

- At tau 0.01 prices and wages stay within 0.063% of the release build, where ADR 0530 allows 0.1%.
- No price of 250 and no wage of 25 is unresolved for any of the four parameters. Of the 681 rounded outputs 0, 1, 4 and 0 are.

With the four soft forms alone 159 prices and 25 wages were unresolved for `econ.sigma_fl`, and none for the other three. The elasticity now enters through the seeds, as in the rest of the model.

## Known limits

- The labour test (`dual_gradients_of_labour_match_central_differences`) differentiates the release build, whose hard kinks stay. It passes with the section on: since RFC 0664 no market of the fixture rests on one.
- The bias uses more of its limit than with the section off (0.063% against 0.008% in the first run). A pack that misses it takes the next smaller tau.

## Tests

1. `smoothed_build_has_a_temperature_within_the_bias_budget`, with the section on: prices and wages after a year within a thousandth of the release build.
2. `smoothed_build_gradients_over_12_ticks_match_the_h_ladder`, with the section on: no price or wage unresolved.

## References

- ADR 0530 (RFC 0416), ADR 0533.
