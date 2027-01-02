# RFC 0728. What the nightly border check reads

Status: accepted
Date: 2027-01-02
Design sections: 21.2; amends RFC 0371 D2 (the switch-on test)
Release: 1.0, P5b (#1904)

## Summary

`x10_restart` makes borders ten times as dear and asks that output in month 120 is within 5% of the opening's (RFC 0371). It was written for a trap in which output fell to nothing and never came back. That trap is gone, and the check now tells worlds apart that differ by a few points. For that its figure is poor in two ways. It reads one month, and a month lies up to four points from the same month a year away. And it adds up everything made, parts included, so a maker that needs fewer parts for the same good counts as a loss. This RFC proposes to read the whole tenth year, net of the parts. The limit stays at 5%.

## Evidence

CI pack, today's defaults and with `section.input_choice` (RFC 0727), output over the opening's. "Old" is month 120, everything made. "New" is the tenth year, net of parts.

| Borders | Old, defaults | New, defaults | Old, with input choice | New, with input choice |
|---|---|---|---|---|
| 3 times | 0.996 | 0.991 | 0.985 | 0.992 |
| 4 times | 0.988 | 0.987 | 0.978 | 0.989 |
| 5 times | 0.990 | 0.983 | 0.973 | 0.986 |
| 6 times | 0.991 | 0.983 | 0.970 | 0.983 |
| 7 times | 0.987 | 0.975 | 0.968 | 0.980 |
| 8 times | 0.980 | 0.969 | 0.965 | 0.978 |
| 9 times | 0.976 | 0.949 | 0.962 | 0.976 |
| 10 times | 0.939 | 0.940 | 0.959 | 0.966 |
| 11 times | 0.920 | 0.933 | 0.962 | 0.968 |
| 12 times | 0.913 | 0.919 | 0.959 | 0.966 |
| 13 times | 0.916 | 0.892 | 0.943 | 0.940 |
| 14 times | 0.910 | 0.881 | 0.929 | 0.926 |

- The new figure falls or stands still with every step of the border cost, to within 0.2 points, in both columns. The old one with the defaults rises at three steps and falls by four points between nine and ten times.
- At nine times today's defaults pass the old check and miss the new one. At ten times they miss both. So the new figure is no easier.
- With input choice the old figure says that the rule costs output at every border below ten times. The new one says that it doesn't at any.

## Decisions

### D1. Which output?

- A. Net of parts: what each enterprise made at the opening's price of its good, less what it used at the opening's buyer prices. It is real value added with both sides at fixed prices, as national accounts measure GDP, and it can't be moved by a change of how many times a part is counted.
- B. Everything made, as now.
- C. What households and governments buy. It leaves out investment and stocks, and a world that eats its stocks looks well.

Recommendation: A.

Decision: A, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1329

### D2. Over which months?

- A. Months 109 to 120, the tenth year. The horizon of RFC 0371 stays, and one month's swing counts for a twelfth.
- B. Month 120, as now.
- C. Years 6 to 10. It reads how fast a world recovers too, which is another question.

Recommendation: A.

Decision: A, under the same rule.
Row: ADR 1329

### D3. Which limit?

- A. 5%, as it is. Today's defaults stay red at 6.0%.
- B. Another one, from the record. There is no record of borders ten times as dear, so there is nothing to take it from.

Recommendation: A.

Decision: A. No limit changes.

Everything else of the check stays: the pack, the world, the shock and the ten years. It prints the old figure beside the new one.

## Known limits

- The CI pack alone. The full pack has its own line for this shock in the benchmark.
- What melts on the way over a border counts as made, in the new figure as in the old. So what people get falls by more than either says.
