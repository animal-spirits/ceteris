# RFC 0588. Infrastructure spending buys investment goods

Status: accepted
Date: 2026-12-24
Design sections: 7.4, 9.6, 14.2; money SPEC (Government purchases)
Release: 1.0, P5a (#1793)
Research: none; extends RFC 0587

## Summary

RFC 0587 left infrastructure spending as a payment to pops. Raising it built public capital (ADR 0977)
while the money went into consumption. This RFC has the government buy the investment goods.

## Decisions

### D1. What does infrastructure spending buy?

Options:

- A. The goods of the investment share of final demand, by the same rules as government consumption: a held
  part of the spending, set aside a month ahead, bought from the government's account. The government takes
  over that part of the pops' investment share, so the first month's demand does not change.
- B. Construction alone. Public investment also buys machinery and equipment, and no table of the pack splits it.
- C. Pops keep the money, as now.

Recommendation: A. Infrastructure is about 3% of GDP and investment about a quarter, so all of the spending buys goods; a country
that spends more than its investment share pays the rest to pops.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1017

### D2. What happens to enterprises' investment with `section.capital` on?

With capital on, enterprises buy the investment goods and pops save their investment share. The orders were set
to buy all of the country's investment.

Options:

- A. When the fiscal system goes on, every pipeline of the country hands over the government's part: its order, its work in progress, its
  capital and the capital it is measured against all shrink by that part, as do the order rule's references. Output reads the ratio of capital to
  its reference, which stays 1.
- B. Orders shrink and capital does not. Capital then falls toward the smaller orders, and output with it.
- C. Orders stay. The country invests its public part twice.

Recommendation: A. Public capital has its own stock and effect (ADR 0977).

In the first month of a run enterprises also stock up on investment goods. The government keeps no stocks, so that first
order is smaller by the part it took over.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 1018

## Results

CI pack, the made-up budget of RFC 0587, one country (6), 3% of revenue more on one category from month 25,
units sold in month 60 against the run without the edit; commit of this PR, 2026-12-24:

| Spending raised | All goods | Construction | Services | All goods, capital on |
|---|---|---|---|---|
| Infrastructure | +1.0% | +4.3% | +1.4% | +0.7% |
| Defence | -0.3% | +0.5% | +0.9% | -1.0% |
| Pensions | -0.1% | +1.3% | +0.7% | -0.6% |

No tax pays for the edit. Employment is fixed by the labour supply on this pack, so defence and pensions raise prices and
draw in imports; only infrastructure adds output, through public capital. Over five years without an edit the world price index moves
0.05%.

## Tests

1. Demand on every market in the first month is equal with and without the section, to 1e-9, with infrastructure in the budget.
2. An infrastructure edit raises purchases by its whole amount.
3. With capital and the order rule on, each enterprise needs `1 - taken` of the goods it needed, and its capital factor stays 1.

## Earlier decisions this touches

- ADR 1015: infrastructure moves from the payments to pops to the purchases.
- ADR 0615: with the fiscal system on, pops save and enterprises order the private part of investment.

## Spec changes

- 7.4, 9.6, 14.2; money SPEC, Government purchases.
