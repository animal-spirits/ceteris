# Central banks on 1 January 2000: regimes, r* and policy-rule coefficients (#947)

Date: 2026-12-13. Main at 6eaefd6. Question: where the pack can take each central bank's 2000
regime and anchor, its starting neutral rate r* and trend growth, and its P35 rule coefficients,
under which terms, and what each source leaves uncovered. Feeds RFC 0473.

Today `section.monetary` floats every bank on Taylor (1993, p. 202): r* 2%, pi* 2%, a_pi 0.5,
a_y 0.5, lower bound 0 (`crates/ceteris-econ/src/sections.rs`, a marked shortcut under ADR 0418).
The money SPEC (ADR 0176) wants P35 per bank, the 2000 r* from published HLW estimates (ADR 0182)
and the 2000 regime per country.

Access limits: this session's proxy refused downloads from newyorkfed.org and
federalreserve.gov, and the fetch tool returned no content for any `.xlsx`. No spreadsheet was
read, so every quarterly HLW value below is unread. Values marked "unverified" were not read at
their primary source.

## 1. Neutral rate r* in 2000

### What HLW publish

The NY Fed page (https://www.newyorkfed.org/research/policy/rstar, read 2026-10-26 copy) covers
three economies: the United States, Canada and the euro area. Holston, Laubach and Williams
(2023, "Measuring the Natural Rate of Interest after COVID-19") no longer estimate the United
Kingdom: a longer sample weakened the link between the UK output gap and the real-rate gap.
The current-estimates workbook
(`Holston_Laubach_Williams_current_estimates.xlsx`) holds the one-sided (filtered) quarterly
r*, trend growth g and z per economy; the page dates each vintage. HLW (2017) set the loading
of r* on trend growth to one (`r* = g + z`).

Annual averages bracket 2000 (HLW 2023, Table 3; HLW 2017 working paper, Table 3 for the UK):

| Economy | 1990 | 2007 |
|---|---|---|
| United States | 3.6 | 2.5 |
| Canada | 3.6 | 2.7 |
| Euro area | 2.5 | 2.2 |
| United Kingdom (2017 vintage) | 2.9 | 2.6 |

Linear interpolation to 2000 gives about 2.9, 3.1, 2.3 and 2.7. That is not an HLW figure: the
1999Q4 values have to be read from the workbook of a pinned vintage. HLW 2023, Table 1 puts the
standard error of r* at 1.18 points for the US, 1.71 for Canada and 3.64 for the euro area.

Terms (https://www.newyorkfed.org/privacy/termsofuse): a non-exclusive licence to use, copy,
distribute and modify Content, with the NY Fed's copyright notice and source identifiers kept,
and no modification attributed to the NY Fed. The bar on commercial distribution covers Staff
Reports and Working Papers, not the data.

### Other panels

None gives a downloadable one-sided r* for many countries under an explicit open licence:

| Panel | Coverage | Why not |
|---|---|---|
| Ferreira, Lott and Richards, FEDS Note, 2025 (Fed Board CSV) | 11 advanced economies, half-yearly from 1960 | Two-sided and revised monthly; Haver and ICE inputs "used with permission"; no licence |
| Fiorentini et al., Banco de Espana WP 1822, 2018 | 17 economies, annual to 2016 | Figures only |
| Davis et al., NBER WP 31787, 2023 | 10 economies | Smoothed; figures only |
| Del Negro et al., JIE 2019 | 7 economies, annual | Smoothed |
| Ruch, World Bank PRWP 9711, 2021 | 20 inflation-targeting emerging economies | Values not tabulated per country in the copy read; licence unverified; average r* about 6.2% in 2000 |

What the panels agree on: advanced-economy r* moves together. HLW (2017) find a common
downward trend across their four economies, and Del Negro et al. (2019) find a world trend
that accounts for most of the movement in each country's rate. That is the evidence for giving
a bank HLW do not cover the covered banks' common level rather than a value of its own.

Trend growth over the 1990s from PWT would give each bank a value of its own (`r* = g` with
`z = 0`), but the transition economies' 1990s averages are negative (their output fell for most
of the decade), which would put a floating bank's intercept below zero for a reason unrelated to
its neutral rate.

## 2. Taylor-rule coefficients near 2000

The model's rule is `i = max(lb, r* + pi + a_pi (pi - pi*) + a_y y)` on current published
inflation and gap, with no smoothing. A study's long-run inflation response phi_pi maps to
`a_pi = phi_pi - 1` and its gap response phi_y to `a_y`. P35's range (spec/17) is inflation
above 1 and output positive, so a phi_pi at or below 1 is outside it.

Candidate estimates read in this study (long-run, with smoothing rho where the study has it):

| Bank | Study | Sample | Form | phi_pi | phi_y |
|---|---|---|---|---|---|
| United States | Clarida, Gali and Gertler (2000), QJE, Table II | 1979:3 to 1996:4 | forward one quarter, smoothed | 2.15 | 0.93 |
| United States | Nikolsko-Rzhevskyy (2008), U. Houston WP 2008-01, Table 6 | 1982 to 2007 | real-time forecasts | 2.84 | 0.26 |
| Euro area | Gerdesmeier and Roffia (2003), ECB WP 206, Table 1 | 1985:1 to 2002:2, synthetic before 1999 | contemporaneous, smoothed | 1.93 | 0.28 |
| ECB | Sauer and Sturm (2003), CESifo WP 1110, Tables 2 and 5 | 1999:1 to 2003:3 | contemporaneous 0.03 to 0.57; survey forecasts 1.88 | see form | 0.37 to 0.89 |
| Canada | Dong (2008), Bank of Canada WP 2008-24, Table 6 | 1970 to 2006 | DSGE posterior, smoothed | 1.27 | 0.98 |
| Australia | Dong (2008), Table 5 | from 1984 | same | 1.41 | 1.27 |
| New Zealand | Dong (2008), Table 7 | from 1985 | same | 1.50 | 0.90 |
| United Kingdom | Dong (2008), Table 17 | 1992:4 to 2006:4 | same | 1.54 | 1.00 |
| Korea, Taiwan, Thailand, Chile, Mexico, Peru | Mohanty and Klau (2004), BIS WP 149, Table B | early 1990s to 2002 | contemporaneous, open economy | 1.10 to 1.53 | 0.47 to 1.48 |
| India, Philippines, Brazil, Czech Rep., Hungary, Poland | same | same | same | 0.29 to 0.80 | 0.43 to 3.50 |

Mohanty and Klau's South Africa row (phi_pi 4.00, rho 0.98) has a smoothing near one, so its
long-run values are unstable. The Gerdesmeier and Roffia and Sauer and Sturm column mappings
were inferred from garbled table headers. No estimate covering Japan in the late 1990s was
verified, and Ito and Mishkin (2004) argue against fitting one near the zero bound.

Hofmann and Bogdanova (2012, BIS Quarterly Review) impose 1.5 and 0.5 for 28 economies rather
than estimate them, which is Taylor (1993) in total-response form.

Each figure above came through a fetch of the paper's text and has to be re-read at its table
before it enters the pack.

## 3. Exchange-rate regimes on 1 January 2000

IMF Annual Report 2000, Table II.18, "Exchange Rate Arrangements and Anchors of Monetary Policy
as of December 31, 1999": 185 members in 8 classes, 37 with no separate legal tender, 8 currency
boards, 45 conventional pegs (32 against one currency, 13 against a basket), 6 horizontal
bands, 5 crawling pegs, 7 crawling bands, 27 managed floats and 50 independent floats. The
table does not name the anchor of a single-currency peg. The IMF's terms let users reuse Data
with attribution but ask for permission before commercial reuse; whether an Annual Report table
is Data or Content is unclear, and asking would be a request in the owner's name.

The pack's sources register (`crates/ceteris-pack/config/sources.toml`) already settles the
route: IRR (`irr-regimes`) states no licence and is excluded from the paid build, with the open
path "derive a Shambaugh-style classification (2% band against the anchor) from wb-gem exchange
rates and ship it as our own data"; `wb-gem` (World Bank Global Economic Monitor, CC BY 4.0) is
registered with that role. No pack code reads wb-gem yet and `fetch.toml` has no entry for it.

Shambaugh (2004, QJE 119(1)): a country is pegged in a year when its official monthly rate
against the base currency stays within a plus or minus 2% band all year, or is unchanged in
eleven of its twelve months (one realignment); one-year pegs are dropped so that a calm year is
not read as a peg. Reinhart and Rogoff
(2004) call a non-peg with twelve-month inflation above 40% freely falling, which ADR 0485 needs
for its class 5. Dual markets (IRR class 6) need parallel rates, which wb-gem does not carry.

Unions and dollarized countries are already in the pack: `econ_currencies` (ADR 0525) gives
every country its currency, so the euro area, the CFA zones, the ECCU and Panama share one
currency each, and the regime table needs one row per currency, not per country.

Checks the derived table should pass against the IMF list: Hong Kong, Argentina, Estonia,
Lithuania, Bulgaria and Bosnia pegged (currency boards); the CFA francs pegged to the euro; the
Gulf states, China and Malaysia pegged to the dollar; Lesotho, Namibia and Swaziland to the
rand; Bhutan and Nepal to the rupee. Basket peggers (Latvia, Kuwait, Botswana and ten more) have
no single anchor and float in a model without baskets. Ecuador floats on 31 December 1999 and
falls freely; it dollarizes in March 2000, which RFC 0472 already replays.

## Open items for the build

1. Read 1999Q4 r*, g and z for the US, Canada and the euro area from a pinned HLW vintage on a
   machine that can reach newyorkfed.org; record the vintage date and checksum.
2. Fetch wb-gem's monthly exchange rates and CPI for 1998 and 1999; add the file to `fetch.toml`.
3. Re-read each P35 candidate at its table; record table and page per row.
4. Map HLW's quarterly filter parameters to the annual form of `hlw.rs` (a separate study).
