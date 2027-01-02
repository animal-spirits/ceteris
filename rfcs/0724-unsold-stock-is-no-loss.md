# RFC 0724. Unsold stock is no loss yet

Status: accepted
Date: 2027-01-01
Design sections: 7.3, 8.2; econ SPEC (Income); amends ADR 0112 (Markets) where `section.stock_credit` is on
Release: 1.0, P5b (#1904)
Research: none of its own; how accountants value stock, and runs on the CI pack

## Summary

A province's merchants buy what its enterprises make, at the posted price, and sell what is ordered. At the end of the month their owners, the country's people, get what the merchants took in, or pay what they laid out (ADR 0112). So when goods go into the warehouse, people pay for them in that month as if they were lost. After a large shock they fall into debt, and who owes money buys nothing (RFC 0480). Less is sold, more goes into the warehouse, and the country stays there.

In `x10_restart` (borders ten times dearer, the nightly check, red since the data of #1529) Italy makes 0.43 of what it did after ten years. Its people owe 190 billion in year 5, and their income is below zero, while farms hold 22 months of a usual month's sales and food makers 10. With today's defaults and borders only twice as dear the world makes 0.90 of what it did.

This RFC charges people for goods when these are lost: when they spoil, or sell or stand in the books for less than what was paid. Until then the goods stand against what the merchants owe.

## Decisions

### D1. What do the owners pay for goods that merchants bought and didn't sell?

Inventories are carried at "the lower of cost and net realisable value", and a fall below cost is an expense of the period in which it happens (IAS 2, as Grant Thornton 2016 sums it up). What was paid for a good in the warehouse is no expense until the good is sold, spoils or loses its value. The stock that a market usually holds, P02 months of its orders, is the owners' own.

- A. What the merchants' debt is beyond the worth of all their stock.
- B. What it is beyond the worth of the stock above the usual one.
- C. As B, and a twelfth of the rest each month, since short-term credit runs for a year at most.
- D. What the goods have lost. The debt rises at most by what the stock above the usual one has gained in worth in the month, and falls with that worth. Goods that spoil, sell or get cheaper are no longer there to owe for, and the owners pay the difference in that month.
- E. All of it at once, as now.
- F. Nothing, as for an enterprise up to a cap. ADR 0112 built it for markets: prices rose thirteenfold, since services that nobody bought were a debt that nothing stood against.

World output over its start on the CI pack, border costs multiplied by the number in the first column. A scratch version on main e53c7d71, each form in turn:

| Borders | Setting | Month | E | A | B | C | D |
|---|---|---|---|---|---|---|---|
| x2 | today's defaults | 60 | 0.982 | 1.016 | 1.008 | | 1.008 |
| x2 | the same | 120 | 0.905 | 1.000 | 0.994 | | 0.993 |
| x3 | the same | 60 | 0.872 | 1.007 | 0.992 | 0.980 | 0.988 |
| x3 | the same | 120 | 0.743 | 0.993 | 0.987 | 0.976 | 0.985 |
| x10 | the same | 120 | 0.599 | 0.903 | 0.807 | | 0.775 |
| x10 | `x10_restart`'s, frictionless | 60 | 0.853 | 0.948 | 0.947 | 0.920 | 0.935 |
| x10 | the same | 120 | 0.939 | 0.959 | 0.953 | 0.928 | 0.943 |

A lets a growing world buy its usual stock on credit for ever, so people have more money each month. B lets goods that spoil every month be paid for with new debt until it reaches the worth of what is left. C needs a number, and it makes people pay for goods that are still good. D has neither fault.

Recommendation: D. It is what the accounts say, it needs no number, and it keeps most of what A and B bring.

Decision: D, under Antonio's standing rule (law 9, ADR 0528).
Row: ADR 1319

### D2. At which price is the stock worth something?

- A. The month's posted price, at which it sells. Markdowns (RFC 0592) lower that price when there is too much, and the owners bear the loss then.
- B. What was paid for it. Stock bought at a peak would hide the loss until it is sold.

Recommendation: A, which is the net realisable value.

Decision: A, under the same rule.
Row: ADR 1319

### D3. Where does it hold?

- A. Under `section.stock_credit`, off by default until the stored results that it moves are approved, and then on. The section can't be on with the E3 package, where merchants pay when they sell.
- B. Always. Every stored result of a run with a shock moves at once.

Recommendation: A.

Decision: A, under the same rule.
Row: ADR 1320

### D4. Can it be on without savings? (added 2027-01-02)

No. Without `section.consumption` households borrow without end, and with borders ten times as dear the section then makes prices run away: they stand at 8.3 times their start in month 120, against 4.3 times without it, and the run stops in month 628 when a payment no longer fits the ledger. It is refused until savings are on. No setting in use had it on without them, outside two tests of this RFC, which now turn savings on first and keep their limits.

Decision: refused, under the same rule.
Row: ADR 1330

## Limits

Written on 2027-01-01 after the first runs of A (borders twice and ten times dearer) and before every other run. A was the first choice then. Limits 1 and 7 ruled it out, and B and C after it. The limits are the same for D.

1. Without the section nothing moves. With it a calm year on the pack makes the same of every good within a millionth.
2. `x10_restart` passes at its limit of 5% in month 120. The limit and the month stay.
3. Borders 1.5 and 3 times dearer, today's defaults, 240 months: at the end of every year world output is at most a point below the run without the rule, and in month 240 it is at least 0.95.
4. Every criterion of the P5a and P5b gates that the CI pack meets without the rule, it meets with it: the rate rise with 32 runs, with and without banks.
5. The border test of P5a (#985), ten times dearer, 1,200 months, `border_report`'s sections: at rest by ADR 1131, within 0.42% over the last 50 months.
6. Every part on, 40 years: worlds 0 and 1 with their own chances and with seeds 837 to 844, which nobody has run, meet every line that they meet without the rule.
7. The fixture's runs from the data state and its stability tests pass with the section on.

## Results

CI pack, form D, 2027-01-01. Limits 1 and 3 were read on the code of this PR and on the scratch version with the same rule.

1. Met. With the section a calm year makes the same of every good within 1.3e-9 (`a_calm_year_owes_nothing`). Without it every test of `ceteris-econ` passes, its stored results unchanged.
2. Not met. `x10_restart`'s setting makes 0.943 in month 120 with the section and 0.939 without; 0.95 is asked. The first years are much better (0.935 against 0.853 in month 60), but from year 7 on the two are alike, 0.91 to 0.95. The nightly check stays red. Corrected on 2027-01-02: this RFC first said that everyone has work there whatever is sold. That is wrong. In month 120 between 7 and 40% of the people of Italy's worst provinces have work. What it costs is energy: with borders ten times dearer for every good but energy and what mines dig the world makes 0.992 in month 120, and with those two alone dearer 0.964. Firms here keep the inputs of 2000 whatever they cost (#2086). After 20 years the world is at 0.973 with the section and 0.923 without it, and 1% of what it makes goes unsold where 7% does.
3. Met. World output at the end of years:

| Borders | Section | 1 | 2 | 3 | 5 | 7 | 10 | 15 | 20 |
|---|---|---|---|---|---|---|---|---|---|
| x1.5 | off | 0.988 | 0.975 | 0.985 | 1.000 | 0.998 | 0.999 | 1.001 | 1.001 |
| x1.5 | on | 0.995 | 0.993 | 1.001 | 1.004 | 0.997 | 1.001 | 1.002 | 1.002 |
| x3 | off | 0.950 | 0.899 | 0.811 | 0.872 | 0.789 | 0.743 | 0.846 | 0.711 |
| x3 | on | 0.964 | 0.970 | 0.956 | 0.988 | 0.995 | 0.985 | 0.986 | 0.989 |

4. Met. Every criterion of both gates with the section as without it, 32 worlds each (output lowest in month 24 and in month 22 without it). A check beside them (#736) isn't: without banks people should buy less after the rise, and they buy 0.09% more in all 32, where without the section they buy 0.03% less. With banks they buy 0.03% less, in 27 of 32.
5. Met. Over the last 50 months prices move by 0.08%, and by 0.09% without the section; 0.42% is allowed. World output ends at 0.977 in both.
6. Met on 2027-01-02. Both worlds with their own chances and with seven of the eight seeds meet every line. Seed 840 misses one in both worlds, in the year of a large epidemic (3.4% and 3.5% less made, 3.1% allowed), and misses it by the same without the section.
7. Not met yet. On the fixture, which opens away from rest, stock beyond the usual one builds up for 25 years, and what merchants owe for it is money that people have. With growth and without it the two worlds then differ by 7% in their price level, where `a_growing_world_keeps_its_prices` allows 2%. Fourteen tests of the gradients can't run with the section, since it carries no tangents.
   That gap comes from the fixture's start. On the CI pack with every part on, price levels with the section and without it are on average 0.9% apart after 40 years in world 0 and 0.3% in world 1, by income of six large economies, and don't drift: the United States stand at 1.8% and 0.3%. China in world 0 is the furthest, 4%, where its prices move by more than that in some years of both runs.

So the section stays off. What it mends is real: with today's defaults a country hit by dearer borders no longer ends in debt for goods that are still in its warehouses.

## Known limits

- The credit has no price: merchants pay no interest on what they owe, as enterprises without banks don't.
- Nobody refuses a merchant credit, however long its goods lie there.
- With the gates' sections, where buyers change suppliers slowly, borders 1.5 times dearer still cost the world 15% in the first year and prices run away later. The section doesn't reach that: buyers go on ordering from sellers abroad who can't send more. In the defaults with slow suppliers alone the first year ends at 0.81, and at 0.94 when firms stop only for inputs that they can't do without (S24, #1025).

## Spec changes

- 7.3, `specs/econ/SPEC.md` (Income), `specs/SWITCHES.md`.

## References

- Grant Thornton (2016). IAS 2 Inventories, technical factsheet. Read on 2027-01-01; the standard's own page turned the fetch away.
- RFCs 0112, 0480, 0592, 0649, 0670.
