# RFC 0570. The carried split's residuals are bounded by the number of entries, not the length of the run

Status: accepted
Date: 2026-12-24
Design sections: 6.2, 6.5; `specs/pop/SPEC.md` (Equations: carried totals; Invariants); amends ADRs 0929 and 0934
Release: 1.0, P4 (#1729)
Research: Adler, Berenbrink, Friedetzky, Goldberg, Goldberg and Paterson (2003), A proportionate fair
scheduling rule with good worst-case performance, SPAA 2003
(https://www.cs.ox.ac.uk/people/leslieann.goldberg/papers/buckets.pdf)

## Summary

The carried split of ADR 0929 hands a month's integer total to the entries by largest remainder, each
entry carrying its exact cumulative flow less its integer one. RFC 0562 proved that an entry stays
within one person of its share only in months where the targets below zero sum to more than -1, and
left open whether the gap can grow with the run otherwise (#1729). It cannot. With `n` entries, `R` the
sum of the carries and `|R| <= g` through the run, the residual `x_d = r_d - R w_d` after every split
satisfies, from a zero start and with no cap binding,

    -1 - 2 g < x_d <= (1 + g) (H_n - 1) + g (H_{n-1} + 1),   H_n = 1 + 1/2 + ... + 1/n.

With `g = 0` that is `H_n - 1`, and there is a sequence of weights that reaches it. This RFC keeps the
rule and states the bound.

## Proof

*The rule serves the largest residual.* Let `t_d = U w_d + r_d - R w_d` be the targets, which sum to `U`.
The units an entry could take are worth `t_d, t_d - 1, t_d - 2, ...`. Floors at zero and above, then
the units left to the largest residuals or the surplus back from the smallest, take the `U` largest
of these values: a floor takes an entry's values of one and above, the residuals left are the values
in [0, 1) or below, and a unit given back is the smallest value taken. That is the rule that hands
out `U` units one at a time, each to the entry whose target less units is largest: the emptiest
bucket rule of Adler et al.

*Above.* For a set `L` of entries write `r(L)` and `x(L)` for the sums of its carries and residuals; they
differ by `R w(L)`, at most `g`. Let `k b_k` be the largest `-r(L)` any set `L` of `n - k` entries has had
after a split, so `b_n = 0`. After a split let `K` be a set of `k` entries, `L` the others.

- No unit went to `L`. Then `r(L)` did not fall, since `r_d` grows by `e w_d >= 0`, and `-r(L) <= k b_k` still.
- One did. Take the last, to `d`. `d` then had the largest residual, at least what each entry of `K` had
  then and so has now: `x_d >= a - 1`, `a` the average of `x` over `K`. The residuals sum to zero, so without
  `d`, `x(L \ d) = -k a - x_d <= 1 - (k + 1) a`, while `x(L \ d) >= r(L \ d) - g >= -(k + 1) b_{k+1} - g`. Hence
  `a <= b_{k+1} + (1 + g) / (k + 1)` and `-r(L) <= k a + g`.

So `b_k <= b_{k+1} + (1 + g) / (k + 1) + g / k`, and `b_1 <= (1 + g) (H_n - 1) + g H_{n-1}`. An entry's residual is
minus those of the others, at most `b_1 + g`, the claim. With `g = 0` it is `H_n - 1`. A start other than
zero adds its largest carry in size.

*Below.* When a unit is given, the residuals sum to the units not yet given, at least one, so the
largest is positive and its entry stays above -1; an entry not served does not fall, but for the
change of `R w_d`, at most `2 g`.

*Reached.* Spread each month's one unit evenly over the entries not yet served, starting with all `n`. The last
one has had `1/n + 1/(n-1) + ... + 1/2 = H_n - 1` and nothing given. No rule that has to hand out the
month's units before it knows the next month's weights does better: whichever entry it serves, the
same sequence leaves one unserved (Adler et al., Theorem 1, for their count within the step).

## Decision

### D1. Does the rule change?

Options:

- A. Keep it and state the bound. For 64 destinations and an origin's departure gap of one half, 8.5 persons
  at the very worst, whatever the length of the run; the largest seen on the CI pack is 1.05.
- B. Tijdeman's chairman assignment, below one person for any `n`. It serves the entry whose next unit falls due
  first, so it has to know the coming months' weights, which depend on wages not yet computed.
- C. Clamp the residuals. The cumulative flows would no longer follow the exact ones, which is what
  the carry is for (RFC 0563 D5).

Recommendation: A. It is the best any rule can do without the future's weights, up to the terms in `g`.
No range is checked at decode: where a member's cap binds none holds, and the checks on finite
carries and their sum (#1745) already keep the arithmetic safe.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0964

## Consequences

- No code, state or hash changes. The docs of `carried_split` and the SPEC state the bound.
- `the_split_stays_bounded_when_negative_targets_sum_below_minus_one` holds the bound: on the
  sequence that reaches it for 2 to 200 entries, which it must also reach, and on random weights with
  `R` within one half.
- What RFC 0562 calls the destination error, `1 + |R| w_d`, is this bound's in the months it leaves out.
