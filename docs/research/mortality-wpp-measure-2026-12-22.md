# How ADR 0898's crude death rate is measured

Date: 2026-12-22. Issue #1695 (found under #1673). Feeds RFC 0554 (ADRs 0912, 0913).

## Question

The #1673 rebuild (main 72ac123b with #1675 and #1676) leaves 30 of 222 countries outside ADR
0898's criterion in `ceteris-calibrate/tests/mortality_wpp.rs` on the full pack, while the recut
CI pack passes 31 of 31. 29 miss on the crude death rate (CDR) alone, every one below WPP; Sudan
misses on CDR, e0 and the band rates. Is the pack, the kernel or the test wrong?

## Sources

- WPP 2024 Demographic Indicators, medium variant, 2000 (`WPP2024_Demographic_Indicators_Medium.csv.gz`,
  pinned in the fetch cache): CDR, CBR, Q5, IMR, 1 July population and deaths, read owner-side on
  the Mac on 2026-12-22 and quoted from that session's report; not read here (the UN host is not
  reachable from the cloud session).
- The model CDRs are the test's own lines from the same run (`~/ceteris-logs/pop-1673/mortality-wpp-full.log`).
- The code: `crates/ceteris-calibrate/tests/mortality_wpp.rs`, `crates/ceteris-econ/src/pop.rs`
  (`Demography::step_in`, `Cohorts::die_with`, `Cohorts::bear`), `crates/ceteris-pack/src/econ/mortality.rs`
  (`country_tables`), `crates/ceteris-pack/src/read/people.rs` (`PARTS`).

## Findings

1. **The test's CDR is not the kernel's year.** It takes "deaths over a year of monthly risk
   without ageing, over persons" on the 1 January 2000 stock. A run steps system 223 (education
   and ageing on the ageing tick) and system 220 (mortality, then fertility) every month, so the
   year's newborns enter band 0 and die at its risk in the months left in 2000. WPP's CDR is the
   year's deaths over the 1 July population, newborns' deaths included. The test leaves them
   out, and it divides by the January stock, which its year without ageing depletes in the old
   bands, where WPP divides by the mid-year population.

2. **The newborns' deaths account for the 28 high-fertility gaps.** With band 0's constant
   monthly risk `q0 = -ln(1 - Q5) / 60` from WPP's Q5 and births spread over the year (each
   newborn in 2000 lives 5.5 months of it after the month of its birth, on average), the deaths
   the test leaves out are `CBR q0 5.5` per 1000. Against the gaps (WPP CDR minus the test's):

   | Country | Gap | CBR q0 5.5 | Residual |
   | --- | --- | --- | --- |
   | NER | 1.38 | 1.27 | 0.11 |
   | SLE | 1.24 | 1.06 | 0.18 |
   | AGO | 1.13 | 0.99 | 0.14 |
   | TCD | 1.04 | 0.97 | 0.07 |
   | MLI | 1.03 | 0.89 | 0.14 |
   | LBR | 1.00 | 0.82 | 0.18 |
   | AFG | 0.99 | 0.67 | 0.32 |
   | MOZ | 0.89 | 0.76 | 0.13 |
   | SOM | 0.89 | 0.87 | 0.02 |
   | RWA | 0.86 | 0.76 | 0.10 |
   | NGA | 0.85 | 0.81 | 0.04 |
   | GNB | 0.84 | 0.74 | 0.10 |
   | BFA | 0.83 | 0.81 | 0.02 |
   | CAF | 0.74 | 0.70 | 0.04 |
   | CIV | 0.73 | 0.61 | 0.12 |
   | MWI | 0.73 | 0.75 | -0.02 |
   | UGA | 0.70 | 0.68 | 0.02 |
   | ZMB | 0.70 | 0.69 | 0.01 |
   | GIN | 0.69 | 0.70 | -0.01 |
   | COD | 0.67 | 0.72 | -0.05 |
   | BDI | 0.60 | 0.65 | -0.05 |
   | CMR | 0.60 | 0.58 | 0.02 |
   | STP | 0.57 | 0.30 | 0.27 |
   | ZWE | 0.56 | 0.33 | 0.23 |
   | ETH | 0.55 | 0.63 | -0.08 |
   | BEN | 0.52 | 0.57 | -0.05 |
   | GNQ | 0.52 | 0.63 | -0.11 |
   | TZA | 0.52 | 0.52 | 0.00 |

   Correlation 0.88; residuals -0.11 to 0.32, mean 0.07 per 1000. The recut CI pack's 31
   countries have low birth rates and child mortality, so the term is a few hundredths there,
   which is why CI did not show it. The residual is of the size of the January denominator's
   effect (finding 4) and of the approximation (births spread evenly, Q5 for band 0's risk).

3. **Sudan is compared with another country.** The pack's Sudan of 1 January 2000 is `PARTS`
   SDN plus SSD, and the builder's table is both parts' WPP tables weighted by population
   (`country_tables`). The test holds it to WPP's SDN rows alone, which are post-2011 Sudan.
   With South Sudan, WPP's 2000 deaths are 277.4 + 104.4 thousand over 27,816.7 + 6,032.3
   thousand persons: CDR 11.28, against SDN's 9.97. The model's 10.68 is then 0.60 low, as the
   others are, and its e0 (54.94 and 59.09 by sex) is that of the combined table, not of SDN's
   (56.66 and 61.44).

4. **Montserrat is the January denominator.** Its newborns' term is 0.01 per 1000 (CBR 8.75,
   Q5 14.05), so finding 2 does not explain its 0.74. A CBR under 9 with a CDR of 16 means a
   very old population (it had about 5,000 persons after the 1995 to 1997 eruptions). The test's
   year without ageing removes the dying from the old bands with no one ageing in, and divides
   by the January stock: per band the measured rate is `1 - exp(-h)` against WPP's rate `h` over
   the mid-year persons, short by about `h^2 / 2` per person, which is largest where the old
   bands are large. This is inferred from the formula; the diagnostic in RFC 0554's test prints
   the measure over the January stock and over the year's mean persons for every country, which
   settles it on the full pack.

5. **A kernel bias found on the way (#1696).** `Cohorts::die_with` rounds each (province, band)'s
   monthly deaths and `Cohorts::bear` each province's monthly births to the nearest person, with
   no residue carried, so a cell expecting under half a person a month records none. It is not
   in the test's present measure (which counts in reals) but is in the kernel's year, so a small
   country such as Montserrat can still miss under RFC 0554's measure for that reason.

## Conclusion

The pack and the builder are as ADR 0898 specifies; the test measures something other than WPP
does. Measure the CDR as a run steps the kernel through 2000 (ageing, births, deaths over the
year's mean persons), and hold a country that WPP splits to its parts combined. The limits stay.
Whatever misses after that is the kernel's (band 0's constant hazard, #1696), and a fix there
moves the goldens.

## Correction (2026-12-22, after the rerun)

Finding 2 is wrong as an explanation. Under RFC 0554's measure, which counts the newborns'
deaths, the full pack's rerun put 113 of 224 countries outside the CDR limit, and the
high-fertility countries stayed below WPP. The 0.88 correlation reflects
that both the gap and the newborns' term grow with fertility and child mortality; it did not
show that the term closes the gap. Owner-side diagnostics on branch `claude/1695-kernel-effects`
(`kernel_effects`, commits 6e5e53f7, 479335b8, 7c73efd8) measured the kernel's year against
float copies of it:

- The January ageing step (#1671) moves the CDR most, in both directions: without rounding and
  with no ageing at all only 2 countries are outside, with ageing on the January tick 115, with
  a fifth of each band ageing every month 26.
- The monthly rounding (finding 5, #1696) moves 40 countries by more than 0.5 per 1000 on its
  own; RFC 0555 carries the remainders.
- Ageing every month at each band's stationary hazard rate, or at the density at its upper
  edge, clears the old countries (Germany, Italy, Bulgaria, Croatia, Monaco) and leaves 22
  outside, 21 of them low: Afghanistan and 20 high-fertility countries in Africa.
- Splitting band 0 into age 0 at WPP's infant mortality and ages 1 to 4, five-year survival
  kept, clears only Côte d'Ivoire and Zambia and adds Burundi.

The cause of the remaining low countries is open under #1695; a diagnostic of deaths by age
and sex against WPP's (`deaths_by_age`) places it by band. Finding 4 (Montserrat) also stands
unconfirmed: under no ageing and no rounding Montserrat is one of the two still outside.
