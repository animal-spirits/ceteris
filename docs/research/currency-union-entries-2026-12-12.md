# Currency-union entries and dollarizations after 2000 (#952)

Date: 2026-12-12. Main at 8c923cd. Question: which later currency changes the pack's table records,
what the currency layer would have to do at each, and what the history says about the rate at
which balances were converted. Feeds RFC 0472.

## What the table records

`crates/ceteris-pack/config/currencies.toml` (ADR 0525) gives every pack country its ISO 4217
codes from 2000 on, with dates. Reading each row whose `from` falls after 2000-01-01, and asking
whether another pack country used the new code before that date, splits the changes in two.

Entries into a currency another country already used (14; the issue listed 10 and missed
Timor-Leste and El Salvador; Bulgaria falls after the 2024 replay window). The conversion column
gives what the sources below state; the euro entrants' rates equal to their ERM II central rates
are the ECB's published record and were not re-read one by one for this study:

| From | Country | Leaves | Joins | Conversion (issuer's record) |
|---|---|---|---|---|
| 2000-01-24 | TLS | IDR (shared with IDN) | USD | UNTAET Regulation 2000/7; IDR stayed in parallel use to 2002-07 |
| 2000-03 | ECU | ECS | USD | 25,000 sucres to the dollar; USD legal tender 2000-03-13, sucre notes not legal tender from 2000-09-11 |
| 2001-01-01 | GRC | GRD | EUR | 340.750 drachmas to the euro, the ERM II central rate set on 2000-01-17 |
| 2001-01-01 | SLV | SVC | USD | 8.75 colones to the dollar, the Monetary Integration Law of 2001 |
| 2007-01-01 | SVN | SIT | EUR | ERM II central rate |
| 2008-01-01 | CYP, CNM | CYP | EUR | ERM II central rate (CNM, the UN buffer zone, moves with CYP) |
| 2008-01-01 | MLT | MTL | EUR | ERM II central rate |
| 2009-01-01 | SVK | SKK | EUR | ERM II central rate after its 2008 revaluation |
| 2011-01-01 | EST | EEK | EUR | ERM II central rate |
| 2014-01-01 | LVA | LVL | EUR | ERM II central rate |
| 2015-01-01 | LTU | LTL | EUR | ERM II central rate |
| 2023-01-01 | HRV | HRK | EUR | ERM II central rate |
| 2026-01-01 | BGR | BGN | EUR | ERM II central rate (the currency board rate) |

Code changes by every user of a currency at once (25): redenominations and new codes (AFA to
AFN, ROL to RON, TRL to TRY for TUR and CYN together, the three Venezuelan and four Zimbabwean
codes, ANG to XCG, and the rest). The model keeps money in its own units, normalised to the 2000
state, so a new local unit with a scale factor changes no model quantity. The table records no
exit from a shared currency into a new one and no split. Zimbabwe's 2009 to 2019 multicurrency
regime is not in the table (its own note).

None of the 14 was a commitment in force on 2000-01-01 in ADR 0241's sense: Ecuador announced
dollarization on 2000-01-09, UNTAET's regulation is of January 2000, and the Council admitted
Greece in June 2000. So a default run, which reads only the t0 state, has none of them, and ADR
0242 keeps endogenous union entry and exit out until 2.0. They are replay material: ADR 0241's
policy family lists regime changes, and a 2000 to 2010 replay without Greece in the euro, or
Ecuador and El Salvador on the dollar, mis-states those countries' money, rates and expectations
for most of the estimation window.

## The conversion rate

Every entry fixed its rate at a level the market already traded at. Euro entrants converted at
their ERM II central rate, around which the market rate had been held for at least two years by
the convergence criterion; Greece's central rate was revalued to 340.750 in January 2000 so that
it would be the conversion rate (ECB press release of 2000-01-17,
https://www.ecb.europa.eu/press/pr/date/2000/html/pr000117.en.html). Ecuador's 25,000 sucres
was the market rate at the January 2000 announcement (Minneapolis Fed, "Everything was a
dollar", 2007, https://minneapolisfed.org/article/2007/everything-was-a-dollar; Wikipedia's
Ecuadorian sucre page gives the same rate and dates). El Salvador's 8.75 was the rate the colón
was already pegged at before the law (the table's note gives the law; the peg's start was not
re-read for this study). So the policy is "convert at the prevailing rate",
not a chosen level: no holder gained or lost by the conversion itself.

In the model each currency's rate is 1 at the 2000 state and moves by system 231 after it. The
model's counterpart of "the prevailing rate" is its own cross rate e_X / e_U at the entry tick.
The historical rate divided by the 2000 market rate would add, at entry, a transfer between the
entrant's holders and everyone else equal to the model's own error in tracking that rate, which
is not a policy anyone took.

## What the layer holds, and what an entry touches

From `crates/ceteris-econ/src/currency.rs`, `fx.rs` and `world.rs` at main 8c923cd:

1. Accounts carry a currency tag (`of_account`); each currency has a mint, a financier and a
   reserve account, and each currency's accounts sum to zero. An entry re-tags every account of
   the entrant's country and converts its balance; the conversion residual has to land on a mint
   so the per-currency sums stay exact.
2. Currency indices must be dense (`Currencies::open` asserts it), and outputs and snapshots key
   per-currency series by index. Removing a currency would shift every later index mid-run.
3. A currency's bank is its first country by index (`fx.rs`, and `bank_country` in #1300). An
   entrant with a lower index than the incumbents would take over the union's policy: Ecuador
   (ECU) sorts before the United States (USA).
4. The money-anchored rule (trade SPEC) reads I0 and M0 "at t0 or at the last money edit": an
   existing convention for rebasing the anchor when a currency's money changes by an act rather
   than by the economy.
5. With RFC 0398 built (#778, PR #1300), each currency area keeps pi^e_a and the last index
   I_a. An entry changes the membership of two areas, so both indices change composition at the
   tick; without a rebase the next update would read the composition change as inflation.

## Edits

Replay edits are ordinary edits with `source: replay` (workbench SPEC, Calendar-blind and replay);
tariffs name countries by pack index (`tariff.<i>.<j>.<k>`). `EditKind::Replay` is reserved and
has no target today.
