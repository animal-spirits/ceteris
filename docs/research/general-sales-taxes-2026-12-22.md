# General sales taxes and the VAT instrument

Date: 2026-12-22. Issue #1668 (found under #1666). Feeds RFC 0550.

## Question

9.6 names the instrument "VAT and sales taxes", but ADR 0886 fills its revenue from OECD Revenue
Statistics code 5111 (VAT) alone, so single-stage sales taxes (5112) and cumulative turnover taxes
(5113) fall into `other_revenue`, which no rate moves. ADR 0884 then inverts the instrument's
collection efficiency kappa at the VAT standard rate, and that kappa is the country's
`kappa_adm` for every instrument without a statutory rate. Two questions:

1. Which revenue codes does the instrument hold?
2. If it holds sales or turnover taxes beside a VAT, how are tau and kappa set so that kappa stays
   a VAT collection efficiency?

The issue's side question, whether `informality` combines by GDP or by employment weight, is
settled by ADR 0902 (RFC 0549): informality is now the shadow economy over official GDP, a share of
GDP, whose combined ratio is exactly the GDP-weighted mean ADR 0891 already uses. Nothing to decide.

## Criterion, fixed before the comparison

An option passes when all four hold:

1. Coverage of the heading. Every general tax on goods and services in the 2000 data is either in
   the instrument or in `other_revenue` for a stated reason, the same way for every country.
2. kappa's meaning. Where a statutory VAT rate is published, kappa is the VAT's own collection
   efficiency (C-efficiency, Keen 2013), at most 1 for a country whose VAT has no unusual base,
   because `kappa_adm` carries it to the income, payroll and excise instruments (ADR 0884).
3. Exact start. Each inverted instrument still meets its 2000 revenue on the run's tick-0 base
   (ADR 0884).
4. Pack format. Nothing the builder cannot read from a cleared source (ADRs 0886, 0903).

## Evidence

**The OECD heading.** The Interpretative Guide (A.1, paragraphs 59 to 63; read through a summary of
the OECD page, to be checked against the PDF by the builder) groups 5110 "General taxes" as value
added taxes (5111, "general consumption taxes charged on value added", whatever the deduction
method or stages), sales taxes (5112, "general taxes levied at one stage only", manufacturing,
wholesale or retail) and turnover and other general taxes (5113, multi-stage cumulative taxes
levied on each transaction without credit for input tax). The three are one OECD heading, the
general consumption taxes; 5120 (specific taxes: excises 5121, customs 5123) is the other half of
5100. Source: oecd.org, Global Revenue Statistics, "OECD classification of taxes and
Interpretative Guide".

**Where 5112 matters around 2000.**

| Country | 5111 | 5112 | Source |
| --- | --- | --- | --- |
| Canada, 2000 | 3.2% of GDP (GST, HST) | C$19.4 bn of a C$55.3 bn 5110, about 1.7 to 1.8% of GDP (derived) | Revenue Statistics 2025 Table 5.4; 2019 Table 3.14 |
| United States, 2000 | 0 | state and local general sales taxes, 2.2% of GDP in 2002 | Revenue Statistics 2019 Table 3.14; CTT 2004 via Gale and Stephens-Davidowitz (2005) |
| Australia, "2000" (fiscal 2000-01) | 3.4% of GDP (GST from 1 July 2000) | A$2.0 bn, about 0.3% of GDP, residual wholesale sales tax | Revenue Statistics 2025 Table 5.4 |
| Colombia, 2000 | COP 8.4 tn | COP 1.1 tn, about 0.5% of GDP (GDP from memory) | Revenue Statistics 2025 |
| India, before the 2005 state VAT | 0 | state sales taxes, about 3% of GDP | memory, unverified |
| Malaysia, sales tax until 2015 | 0 | about 1.5% of GDP | memory, unverified |

Single-stage sales taxes also stood in 2000 in Botswana, Eswatini, Zimbabwe, Sierra Leone and
Angola (memory, unverified). Under ADR 0886 every one of these countries holds its general
consumption tax in `other_revenue`, so the United States, India and Malaysia start with a VAT
instrument of zero receipts and tau 0 (ADR 0894), and no rate edit reaches the largest consumption
tax of the world's largest economy.

**Same base, different collection.** A retail sales tax and a VAT both aim at final consumption;
a working VAT is equivalent to a tax on final sales, while a retail sales tax collects only at the
last sale (Ebrill, Keen, Bodin and Summers 2001; Ebrill 2002, F&D). In practice a retail sales tax
also falls on business inputs: about 41 percent of US state sales tax (Ring 1999: consumers bear
59 percent across states; EY for COST: 42.8 percent in fiscal 2003, 41.7 in fiscal 2017), more
than half of Australia's wholesale sales tax (Treasury, Economic Roundup, Autumn 2003), and
almost half of Canada's old federal manufacturers' sales tax (Bird 2012). Provinces that moved
from a retail sales tax to a VAT saw machinery and equipment investment rise (Smart and Bird
2009). The engine's VAT-and-sales base is pop spending (ADR 0884), which has no business-input
leg; that is a model gap for any instrument on that base and is filed apart (Follow-ups).

**C-efficiency is defined on the VAT alone.** Keen (2013, IMF WP 13/111) defines C-efficiency as
VAT revenue over the standard rate times consumption, the OECD's VAT revenue ratio (Consumption Tax
Trends: VAT over final consumption net of VAT, times the standard rate), and finds that changes in
VAT revenue over GDP come mainly from it rather than from rate changes. CTT computes no ratio for
the United States, which has no VAT, and for Canada takes the federal GST as the standard rate. No
paper found here computes a C-efficiency for a combined GST and provincial sales tax.

**What each option does to kappa (illustration).** Canada in 2000: GST 7 percent, 5111 3.2 and
5112 about 1.7 percent of GDP; with consumption net of these taxes near 52 percent of GDP (memory,
unverified) and informality aside, kappa on 5111 alone is about 3.2 / (0.07 x 52) = 0.88, close to
CTT's VRR for Canada; on 5111 and 5112 together at the GST rate it is about 4.9 / (0.07 x 52) =
1.35, clamped to 1 by ADR 0884 with an effective tau, and Canada's `kappa_adm` then says its
income, payroll and excise administration collects everything due. The same happens wherever a
sales tax sits beside a VAT at the federal rate.

**Sub-national rates.** CTT reports US combined state and local rates (2026 edition: 1.82 to
10.13 percent in 45 states) and names Canada's HST, PST and QST; whether a table for 1 January 2000
exists could not be read here (CTT PDFs blocked). No open source found gives a single national
sales-tax rate for 2000 in the countries above.

## Options

1. **5111 only (ADR 0886 as it stands).** Fails criterion 1 against 9.6's own instrument and
   leaves the US, India and Malaysia without a consumption-tax lever.
2. **5110 inverted at the VAT rate.** Passes 1 and 3, fails 2 (Canada's kappa 1.35 clamped, and
   `kappa_adm` with it).
3. **5110 on the effective path wherever 5112 or 5113 is non-zero.** Passes 1 and 3; kappa is then
   `kappa_adm` from the corporate tax for Canada and every mixed country, so criterion 2 fails in
   the other direction: the VAT's own efficiency is discarded where it is measured.
4. **5110, kappa from the VAT part at the VAT rate, the rest as an effective addition to tau.**
   The table carries `unrated_revenue` (5112 and 5113) beside `revenue` (5110); with a published
   rate, `kappa = (R* - U*) / (tau (1 - informality) B)` and the instrument's tau is
   `R* / (kappa (1 - informality) B)`, the VAT rate plus the sales and turnover taxes as an
   effective rate on the same base. Passes 1 to 4: kappa is the VAT's C-efficiency, the 2000
   revenue is met exactly, and both columns come from Global Revenue Statistics.
5. **A ninth instrument for sales and turnover taxes.** Passes 1 to 3 but changes the instrument
   count, every table keyed on it and the policy surface, for two taxes on the same base that the
   engine prices identically; fails 4 in effort, not in data.

Option 4 passes on every criterion. Without a published VAT rate (the United States, India,
Malaysia, every country outside CTT), the instrument is on ADR 0884's effective path already, and
`unrated_revenue` changes nothing there.

## Limits

- The figures for India, Malaysia and the African sales taxes are from memory; the builder reads
  the actual 5112 and 5113 rows. The Interpretative Guide wording was read through a summary.
- The pop-spending base has no business-input leg, so a sales tax that falls 40 percent on inputs
  is modelled as if it fell on consumption; 2000 revenue is still met exactly.
- Revenue Statistics labels Australia's fiscal 2000-01 as "2000", so the year read for Australia
  is after the 1 July 2000 GST, while tick 0 is January 2000 under the wholesale sales tax; that
  is a window question for every fiscal-year reporter and is filed apart (Follow-ups).

## Sources

- OECD, Global Revenue Statistics, "OECD classification of taxes and Interpretative Guide" (oecd.org).
- OECD, Revenue Statistics 2019, Table 3.14; Revenue Statistics 2025, detailed country tables 1965-2023 (oecd.org).
- OECD, Consumption Tax Trends 2024 and 2026 (oecd.org).
- Gale, W. and S. Stephens-Davidowitz (2005), "Consumption taxes in the United States and abroad", Tax Policy Center.
- Keen, M. (2013), "The anatomy of the VAT", IMF Working Paper 13/111.
- Ebrill, L., M. Keen, J.-P. Bodin and V. Summers (2001), The Modern VAT, IMF; Ebrill et al. (2002), Finance and Development 39(2).
- Ring, R. J. (1999), "Consumers' share and producers' share of the general sales tax", National Tax Journal 52(1), 79-90.
- EY for the Council On State Taxation (2019), state and local sales taxes on business inputs.
- Bird, R. M. (2012), ICePP Working Paper 12-21, Georgia State University.
- Smart, M. and R. M. Bird (2009), National Tax Journal 62(4), 591-609.
- Australian Treasury (2003), Economic Roundup, Autumn 2003.
