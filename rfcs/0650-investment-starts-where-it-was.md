# RFC 0650. Switched on, investment stays where it was and is paid by those who paid it

Status: accepted
Date: 2026-12-27
Design sections: 7.4, 9.5; econ SPEC (Income), money SPEC (Capital)
Release: 1.0, P5a (#1188, #1899)
Research: none of its own; it completes RFCs 0449 and 0629

## Summary

The data state has households buy the investment goods: each spends the same share of its money on them, in its own province. `section.capital` hands this to the enterprises. Each country's sum stays the same, and two other things change in the first month without a cause.

- **Where.** Each enterprise orders its part by gross operating surplus, whatever its province (ADR 0616). Construction has to be made in the province that orders it. On the CI pack Malta's largest province gets 0.71 of the orders for what its builders make, another 1.26, and 24% of the country's construction is in the wrong province. China has 16%, Hungary 9%, the United States 5%; all 31 countries with more than one province have some.
- **Who pays.** The owners alone, since what is invested comes off the payouts. Households that own little used to invest and now spend that money on other things, and owners less. Local services lose orders where owners live.

Malta then loses 21% of its jobs in five years with no shock, and none with the section off.

On the full pack one run of the P5a gate still stops, member 11, in Libya (#1188). Its log (82fe15a1) shows this. In month 3 the builders of its oil province get 1.95 times the orders that they can fill, and those of the other two provinces shown 0.83. By month 9 the oil province's construction costs 15 times as much and holds 5.4 times its workers, taken from the oil wells, which keep a third of theirs, and the other two have lost over seven tenths of their builders. The oil stops, and prices rise without end.

## Decisions

### D1. Where does a country's investment go?

Options:

- A. It stays in the province whose households made it. Within the province each enterprise orders its part by gross operating surplus, as now. What a province without any surplus invested is split over the country as now.
- B. By surplus over the country, as now, with the builders of each province calibrated to it. The pack's value added by province comes from data, and the split by surplus does not.
- C. By value added. It is closer to A than B is, and still not the data state.

Recommendation: A. The section then changes no order in the first month. How investment moves later is for the rule of 7.4.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-27; amends ADR 0616.
Row: ADR 1154

### D2. What if a province's investment is more than its enterprises earn?

In 7 of the 32 countries a few provinces invest more than their base surplus, up to 1.9 times, 0.02% to 2.6% of a country's investment. Without another source their enterprises go into debt every month and cut their orders (RFC 0644).

Options:

- A. The country's owners pay for the part of its investment that an enterprise's base surplus does not cover, out of the month's payouts and at most those. The part is fixed at switch-on; the rest is the enterprise's to earn, so RFC 0644 still binds.
- B. The province invests no more than it earns, and the rest goes to the country's other provinces. That moves work again.
- C. Loans. Only runs with banks have them, and a loan that no profit repays grows without end.

Recommendation: A. Capital moves within a country every day, and the data state implies this much of it.

Decision: A, recommended, taken under the same rule, 2026-12-27.
Row: ADR 1155

### D3. Which households does the investment come from?

Options:

- A. From each by its income of the month, as in the data state. Each gets its part of the profits before investment, by wealth, and gives up the same share of its income for the investment: what enterprises keep is saved for their owners and what households save goes into enterprises, and only the sum of the two is in the data.
- B. From the owners by wealth, as now. The calibration would have to change with the section: households' budgets, and the services of each province.

Recommendation: A.

Decision: A, recommended, taken under the same rule, 2026-12-27; amends ADR 0615.
Row: ADR 1156

## Pass criteria

Fixed before the runs of the code of this RFC. A rough version had shown member 0 of the first two.

1. In the first month with the section on, orders for each local good are within 1% of what is made in every province of the CI pack.
2. CI pack, no shock, no banks, five years, members 0 and 11: no country loses over 3 points more of its jobs than with the section off.
3. The rate-shock score meets every criterion that it meets now, in 32 members, with banks and without.
4. 32 members for twenty years with banks all finish, and the largest swing of yearly inflation in the United States and Japan is no larger than now (0.16 and 0.67 points).
5. The matrices close, and no stored result moves.
6. The full pack: member 11 does not stop. An owner-side run decides it, and #1188 stays open until it does.

## Results

CI pack, main b293c283 with this change, 2026-12-27.

**1.** Met: in every province the orders for electricity, construction and services equal what is made, to three digits, in the first month.

**2.** Met. Jobs lost at the worst month of five years:

| | Capital off | Capital as before | With this RFC |
|---|---|---|---|
| Member 0: Malta | below 1% | 21.0% | below 0.7% |
| Bulgaria | 7.4% | 8.0% | 7.7% |
| Hungary | below 1% | 5.2% | below 0.7% |
| Japan | 0.9% | 4.3% | 1.9% |
| Czechia | 2.0% | 5.0% | 2.5% |
| Member 11: Malta | below 0.7% | 13.1% | below 1.2% |

Bulgaria's loss is its productivity trend of the years before 2000. No country loses over 1.6 points more than with capital off (Hungary, member 11). D1 alone leaves Malta at 13%.

**3.** Met: every criterion at both gates, in 32 members. Output is 0.10% lower in months 6 to 24 without banks and 0.12% with them, prices 0.13% and 0.16%, enterprise credit 0.35%. Household purchases fall by 0.11% with banks, in all 32 members.

**4.** Met: all 32 finish. The largest standard deviation of yearly inflation is 0.16 points in the United States and 0.27 in Japan, where it was 0.67.

**5.** Met. **6.** waits for an owner-side run.

## Known limits

- Home owners' payouts are reduced by what foreign owners do not pay for (RFC 0629), and every household shares that.
- Wealth keeps its shares of 2000: a household that saves more does not come to own more. That was so before.

## Tests

1. `each_province_keeps_its_investment`: D1.
2. `investment_opens_at_rest`: D1 and D3.
3. `owners_pay_for_what_a_surplus_does_not_cover`: D2, and the matrices close.

## Spec changes

- 7.4 (ADRs 1154 and 1155), econ SPEC (Income, ADR 1156). The snapshot's capital section gains one number per enterprise. `section.capital` is off by default, so no golden moves.
