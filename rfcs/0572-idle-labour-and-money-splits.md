# RFC 0572. Labour held past the local chain, and one rule for each money split

Status: accepted
Date: 2026-12-24
Design sections: 7.3, 9.6; econ and money SPEC; amends the reading of ADRs 0553, 0908, 0910 and 0911
Release: 1.0, P5a follow-up (#1719, #1720, #1721)
Research: measured on the fixture at main e430061c (below)

## Summary

Reviews of #1713 left three questions. E1 checks a province's local chain at the labour targets, then
labour supply rations them, and the ration is not checked again (#1719). RFC 0553 describes a
government purchase as split "largest remainder ... as ONE_OFF", but ONE_OFF rounds cumulative
shares (#1720). And the export tax's leg is split by cumulative shares where
`.claude/rules/rust.md` asks for largest remainders (#1721). This RFC keeps the code on all three and
makes the texts say what it does.

## Decisions

### D1. Is the local chain checked again after labour supply rations the targets?

Rationing scales every target of a province by one factor, so its enterprises' outputs fall almost
together, and a user of a local input is left short only by the difference in their labour shares.
Measured on the fixture (177 enterprises, 25 provinces) over the three ticks after traded demand is
tripled, the worst case with local demand times 0.2, 1 or 3:

| Setting | Provinces rationed | Labour not needed for the tick's output |
| --- | --- | --- |
| ordinary stocks of local inputs, any speed, fixed prices or the wage rule | 14 to 25 | none |
| every local input stock destroyed first, employment speed 1, fixed prices | 24 | 0.7% |
| the same under the wage rule | 25 | 1.6% |
| the same at the starting employment speed, 0.3 | 6 to 25 | none under fixed prices, 0.2% under the wage rule |

Options:

- A. As built: the chain is read at the targets. E2 still caps output by the chain, so no goods come
  from the idle labour; it is paid for a month.
- B. Run the chain again on the allocated labour and share out what it frees, until neither moves: up
  to two more chain runs per province and tick in one of the most expensive systems, and new
  numbers in every golden, to remove an effect that needs empty stocks to exist.
- C. B under fixed prices only: two hiring rules, for an effect the wage rule has at twice the size.

Recommendation: A. ADR 0553 says the chain is run "on the output its labour targets give", and
employment follows targets only at speed eta, so an enterprise holds labour past its need in many
ticks by design.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0967

### D2. Which rule splits a payment into parts?

Both rules give parts that add up to the total, each within one minor unit of its share. Cumulative
rounding (`split`) pays part j the rounded cumulative share through j less that through j - 1, in
one pass. Largest remainder floors every share and gives the units left to the largest remainders,
so no part exceeds the ceiling of its share.

Options:

- A. Name the rule each split uses. Cumulative shares: wages, dividends, rebates, transfers,
  interest, ONE_OFF, trade payments through gateways and the export-tax leg among them. Largest
  remainder where a part must not exceed its weight, or where a group's first members must not
  gain: taxes and royalties taken from balances, and the government purchase over provinces.
- B. Largest remainder everywhere: a sort per split in the trade settlement, and every golden moves,
  to change which payee gets a minor unit, a ten-thousandth of a model unit.

Recommendation: A, because no result depends on the difference. The rule file's sentence becomes
"exact integer splits whose parts add up to the total".

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0968

## Fixed with it

A `money_scale` edit posts at a tick boundary and the next tick takes the postings over (ADR 0909).
Made before the run opened, they were not in the snapshot of tick 0, so a seek to the start lost them
from the journal. A snapshot now carries postings that wait, in a section of its own; a snapshot
with none is unchanged, byte for byte.

## Consequences

- No golden moves.
- RFC 0553 D3's "as ONE_OFF" is read as "parts adding up to the total, as ONE_OFF's do".

## Spec changes

- econ SPEC, labour targets: where the chain is read (ADR 0967).
- money SPEC, government flows: the rule of each split (ADR 0968).
- `.claude/rules/rust.md`: the money-split line.
