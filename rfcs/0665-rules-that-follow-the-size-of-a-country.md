# RFC 0665. Investment and full cost follow the size of a country

Status: accepted
Date: 2026-12-28
Design sections: 7.4, 8.2; amends ADRs 1088, 1144 and 1130
Release: 1.0, P4 (#1924)
Research: none of its own; the sources are those of RFCs 0619 and 0641

## Summary

Nobody had run a century with `section.population` on since births and lives change (RFCs 0657 and 0662). On the CI pack all four members finish, but in two of them Japan's inflation cycle grows from decade to decade while its workforce falls to 40% of what it was. The same members without population stay calm. Two rules of the P5b configuration carry a size from 2000: what enterprises invest on top of keeping their capital, and the normal employment at which a full cost is read. This RFC lets both follow the country.

## Decisions

### D1. How large is a change of capital?

A change of 1% in the capital that firms want is `1 / P255` = 5.8% of a year's orders (ADR 1088). The rule adds that to O0, the orders of the first month, while the orders that keep capital follow output (ADR 0689). In a country whose output has halved, 1% more capital then takes twice the share of its orders that it should, so investment swings twice as hard. In one whose output has doubled it takes half, so capital comes late.

- A. The change is a share of the orders that keep capital, `m`, not of O0. Chirinko, Fazzari and Meyer (1999) estimate it so: investment over the capital that the firm has.
- B. A share of the capital in the pipelines. It is the same thing in a steady state, but it needs the aggregate of capital by class, and P255 is not the model's own ratio (RFC 0619, D1 option B).

Recommendation: A. At the opening size nothing changes, bit for bit.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1194

### D2. What is normal employment?

With `section.full_cost` on, a seller short of goods asks what the last unit of its orders costs, at most at normal employment, where it is the full cost (ADR 1130). Normal employment is that of the opening state. Where the workforce has shrunk by half no maker can hire so many, and the bound no longer binds: each order more raises the cost, and the price with it. Where the workforce has doubled it binds at half of what is normal.

- A. Normal employment moves with the workforce of the province, as potential output does (`systems/policy.rs`).
- B. The bound stays. Then the rule is a different one in a country that shrinks.

Recommendation: A. Without `section.population` nothing changes.

Decision: A, recommended, taken under the same rule, 2026-12-28.
Row: ADR 1195

## Pass criteria

Fixed before the first run of the two together.

1. In four members of 100 years on the CI pack, with population on and the sections of the rate-shock gate, no country's inflation swings more than its record in any decade.
2. The rate-shock score with banks, 32 members on the CI pack, meets every criterion that it meets without this change.
3. No stored result moves.

## Results

On the CI pack.

1. Met. In members 0 to 3 no country's inflation, growth or policy rate swings more than its record in any decade. Over the century Japan's inflation has a standard deviation of at most 0.10 points, against 4.38 before RFCs 0664 and 0665 and 1.01 in its record. The same four members with banks as well (`BANKS=1`), run before RFC 0664's second decision, are as calm: 0.12 points at most in Japan, and nothing beyond the record.
2. Met. Every criterion passes: output is 0.26% lower at its trough in month 22, prices 0.19%, credit 0.21%, and household purchases are lower in 32 of 32 members.
3. Met.

What each part does alone, as the range of Japan's yearly inflation in member 3, in points by decade, all with RFC 0664:

| Decade | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|
| Neither | 0.8 | 1.0 | 1.1 | 1.0 | 1.0 | 1.9 | 3.6 |
| D1 | 0.8 | 0.9 | 0.8 | 0.2 | 0.2 | 0.1 | 0.1 |
| D2 | 0.8 | 0.7 | 0.4 | 0.2 | 0.2 | 0.3 | 0.5 |
| Both | 0.7 | 0.6 | 0.2 | 0.1 | 0.1 | 0.1 | 0.1 |

## Spec changes

- 7.4, 8.2, trade SPEC (Price rule).

## Tests

1. A fall of output by a hundredth takes the same share off orders at half, once and twice the opening size.
2. With twice the workforce normal employment is twice as high, and the full cost with it.
