# RFC 0659. The IMF lends to governments that lenders shut out

Status: accepted
Date: 2026-12-27
Design sections: 9.4, 17.1 (P294 to P296); money SPEC (Public debt)
Release: 1.0, P5b (#217)
Research: none of its own; the sources are read below

## Summary

A government that defaults finds no lenders for years (RFC 0654), and from one month to the next it spends no more than its revenue less interest. In the data the IMF lends to such governments. This RFC gives them a programme: dollars that go to the central bank, whose value the government spends in its own money, and pays back when the programme ends.

## Decisions

### D1. Who gets a programme?

- A. Every government that defaults, one programme at a time. From 40% to 70% of all programmes since the 1980s involved a default, a restructuring or arrears (Reinhart and Trebesch 2016). Whether a government asks for one is its own choice, which comes with the state AI (P6); one that nobody else lends to asks.
- B. Also a central bank that runs short of reserves (RFC 0229). It needs the short-term debt that reserves are held against, which no pack has.

Recommendation: A. B waits for its data.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27.
Row: ADR 1179

### D2. How much, for how long, at what rate?

- A. P294 = 4% of GDP, the median programme of the 1980s and of 2003 to 2007, paid out in equal parts over P295 = 3 years, the mean length of programmes by the late 1990s (Reinhart and Trebesch 2016, Figures 6 and 8), and paid back over the P296 = 2 years after them, since a stand-by loan of three years is due within five (Krahnke 2020). The rate is the policy rate of the numeraire's bank.
- B. The programmes of 2008 to 2013, 10% to 16% of GDP. They were few, large and European.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: ADR 1180

### D3. What does the money do?

- A. The financiers that hold the world's dollars hand them to the country's central bank, which pays the government their value in new money of its own. While lenders stay away the government may spend that much beyond its revenue, and never more than its budget rule plans, which is the programme's condition. Paying back goes the other way, and the central bank gives up reserves for it as far as it has them. The Fund's debt counts in the debt that lenders look at, and a default does not cut it: in 70 years 23 members fell into long arrears to the Fund, most of them poor or at war (Reinhart and Trebesch 2016).
- B. New dollars from the numeraire's mint. Nobody would owe them.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: ADR 1181

It is on wherever governments, monetary policy and currencies are (`section.fiscal`, `section.monetary`, `section.currencies`), as the rest of RFC 0654 is. Snapshots without a loan keep their form.

## Pass criteria

Fixed before the first run on a pack.

1. The first month's loan is in the central bank's reserves and in the government's spending, every sheet closes in every month of a programme, and nothing is owed at its end.
2. `debt_report`, members 0 to 3 for fifty years with the made-up budget of RFC 0654: every run finishes, emerging countries default 1% to 4% of the time a year, and no debt exceeds 200% of GDP.
3. In those runs a government that defaults cuts its spending by less in the year after than without the Fund.
4. No stored result moves.

## Results

Measured 28 December 2026 on the CI pack, `debt_report`, members 0 to 3 for fifty years, against the same build with loans of size 0.

1. **Met.** The three tests pass.
2. **Met.** Every run finishes. Emerging countries default 42 times, 1.9% of the time a year for each that can borrow; members of a shared bank 17 times, 0.7%; countries with their own bank never. These are the counts of RFC 0654, since a draw on the same stream decides a default. The largest debt at the decades that the report prints is 89% of GDP, and the dearest debt of the last ten years pays 8.0% a year, 7.9% without the Fund.
3. **Met.** In the year after a default a government spends 0.4% to 1.6% more than in the year before, in the mean of each member (12 to 15 defaults). Without the Fund it spends 1.3% to 1.5% less.
4. **Met.** No stored result moves.

## Known limits

- No programme without a default, so none before one: a programme that comes in time makes a default less likely, by 1.35 points in five years in 106 developing countries (Balima and Sy 2021).
- The Fund has no limit on what it lends in all, and quotas are not in the pack.
- It asks nothing beyond the budget rule.

## Spec changes

- 9.4, 17.1 (P294 to P296); money SPEC, Public debt.

## Tests

`fund.rs`: a programme pays out and is paid back; a snapshot keeps it. `world/tests/rfc0659.rs`: criterion 1, and a default opens a programme of P294 of GDP.

## References

- Balima, H. and A. Sy (2021). IMF-supported programs and sovereign debt crises. IMF Economic Review 69.
- Krahnke, T. (2020). Doing more with less: the catalytic function of IMF lending and the role of program size. Deutsche Bundesbank Discussion Paper 18/2020.
- Reinhart, C. and C. Trebesch (2016). The International Monetary Fund: 70 years of reinvention. Journal of Economic Perspectives 30(1). Read in an author's copy.
