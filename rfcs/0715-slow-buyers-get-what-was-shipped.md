# RFC 0715. Buyers who change their seller slowly get what those sellers shipped

Status: accepted
Date: 2026-12-31
Design sections: 8.3; ADRs 0027, 0633, 0634
Release: 1.0, P8 (#2034)
Amends: ADR 0634 (RFC 0458 D2)

## Summary

Under S12 a buyer's shares of its sellers move slowly toward those of a free choice. ADR 0634 gave the buyer the price index of the free choice all the same, so the units that arrive were those of a basket that nobody had shipped. RFC 0458 took the gap for small, of second order. It is small in calm years and grows with the square of how far sellers' prices have drifted apart: after a loss of oil for good, with the oil price of RFC 0712, 5.7% of what was shipped came out of nowhere in the worst month.

This RFC counts what arrives by the shares that buyers hold. It also puts the lag where RFC 0027 decided it, between countries: the code had every seller lag, those of the buyer's own country and those of one foreign country against each other too.

## Decisions

### D1. How many units does a buyer get whose shares lag?

- A. As many as at the shares of a free choice (ADR 0634). It is exact where nothing lags, and too many everywhere else.
- B. The CES aggregate, with the elasticity theta + 1 that the free choice has, of what each of its sellers ships. With s\_o the share of its spending that a source holds and w\_o / Phi that of a free choice at today's costs, the price of a unit is

```
P = [ sum_o (w_o / Phi)^(1 / (theta + 1)) s_o^(theta / (theta + 1)) ]^(-(theta + 1) / theta) Phi^(-1 / theta)
```

  It is the free choice's index where s = w / Phi, and above it everywhere else. A duty or a freight rate still reaches the buyer in the month in which it changes: by the envelope theorem the first order is the held share times the change in cost, the complete pass-through of Amiti, Redding and Weinstein (2019) that ADR 0634 was for. It has no state of its own, so the steady state doesn't depend on the path, and no parameter.
- C. The sum of the units of every seller. It takes the goods of two countries for the same good, which theta denies, and moves the steady state.
- D. Sourcing without a lag for oil alone. Oil's buyers do change faster than those of machines, but the rule is the same for every traded good, and the other goods would keep it.

Recommendation: B. It is the only one that gives what was shipped, for every good, with the elasticity that the shares already have.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1294

### D2. Between which sellers do buyers change slowly?

RFC 0027 reads: "Domestic legs adjust instantly: inertia sits in cross-border sourcing, which is where the evidence is." The code smooths the posted price of every seller, so a buyer also takes years to leave a seller for its neighbour in the same country.

- A. Between any two sellers (as built).
- B. Between countries. A buyer chooses freely among the sellers of a country by their posted prices, and holds what it buys from the country as a whole: the lag is on the price of the country's sellers together, (sum\_o p\_o^(-theta))^(-1/theta), and every seller of the country carries the same gap.
- C. Between countries, with no lag on the buyer's own country. The own country's share is one minus the others', so its lag is theirs; a gap that leaves it out would let the home share jump and the foreign ones not.

The record that rho is fitted to is that of trade between countries after changes of tariffs (RFC 0635, on Boehm, Levchenko and Pandalai-Nayak 2023); it says nothing about sellers inside one. A lag there gives a single seller whose price has jumped its old buyers for years, and it is not measured.

Recommendation: B. It is what RFC 0027 decided and what the fit measures.

Decision: B, under the owner's standing rule (law 9, ADR 0528).
Row: ADR 1295

## Limits

1 to 3 are held by tests. 4 and 5 were written before any run that they judge.

1. With S12 off every golden and state hash stays as it is.
2. For every traded good, at random prices, duties and lags, a buyer gets the aggregate of the units that each route brings, within 1e-9, and never more than at a free choice.
3. A new duty raises the slow buyer's price in its first month, by at least as much as that of a buyer who has already changed.
4. The half-life of the lag (30.6 months, RFC 0635) is fitted again under the new count. If it moves by more than the fit's own tolerance, the new one goes to the owner before it is used.
5. The P5b gate's lines and the run to 2150 are given before and after. A line that changes from met to missed stops the merge.

## Results

1. Met: no golden or state hash moves.

2 and 3. Met (`a_held_basket_brings_what_was_shipped`, `buyers_are_free_within_a_country_and_slow_between_countries`). The month's check of the ledger now works out what every buyer is due from the prices alone and holds it against what was shipped. With the old rule put back, `sticky_sourcing_runs_through_a_tariff_edit` and `smoothed_prices_round_trip` stop in their first month.

How much more than was shipped the old rule handed out, of what a good's buyers got:

| | Oil | The other goods |
|---|---|---|
| Calm years | 0.001% at most | 0.001% at most |
| A rate rise, worst month | 0.015% | 0.015% |
| A duty of 10 points on everything | 0.6% | 0.1 to 0.6% |
| A lasting loss of oil | 5.7% | 0.03% |
| The run to 2150, worst month | 49% | 18% (chemicals and metals) |

4. The half-life stays: at 30.6 months the ratio of the fit is 0.3611 by the old rule and by the new (P198 is 0.3585), and no year's elasticity moves by more than 0.001.

5. P5b on the CI pack, means over 32 worlds; every line met before and after:

| Line | Old rule | New rule |
|---|---|---|
| Trough of output, month | 22 | 22 |
| Output below the path | -0.00135 | -0.00136 |
| Depth of output | 0.00231 | 0.00232 |
| Prices | -0.00242 | -0.00242 |
| Exchange rate | 0.01853 | 0.01853 |
| Credit | -0.00215 | -0.00211 |
| Purchases | -0.00184 | -0.00189 |

P5a's lines move by 0.00001 at most, and all are met.

The run to 2150 changes from met to missed:

| World | Old rule: per worker, % a year; at work, % | New rule alone | New rule with RFCs 0716, 0717 and 0718 |
|---|---|---|---|
| 0 | 1.90; 98.4 | 1.61; 97.6 | 1.83; 98.4 |
| 1 | 1.88; 95.1 | about 1.8; 65 to 70, missed | 1.84; 95.3 |
| 2 | met | stops in month 1792, missed | 1.83; 99.1 |
| 3 | 1.82; 95.5 | 1.76; 94.2, Germany's prices -1.15 a year, missed | 1.84; 94.2 |

By limit 5 this stops the merge of the rule until those three are ready. What the old rule handed out for nothing had kept older faults out of sight: prices that never look at warehouses (RFC 0716), factories whose inputs eat their whole price after a century and income counted at the prices of 2000 (RFC 0717), and homes that outgrow income for ever (RFC 0718). They follow this one directly, and no run to 2150 is read in between.

## Spec changes

- 8.3: the buyer pays, through the CES aggregate of what its sellers ship at the shares it holds (ADR 1294), in place of the target kernel's index; the lag is on a country's sellers together (ADR 1295).

## References

- Amiti, M., S. Redding and D. Weinstein (2019). The Impact of the 2018 Tariffs on Prices and Welfare. Journal of Economic Perspectives 33(4).
