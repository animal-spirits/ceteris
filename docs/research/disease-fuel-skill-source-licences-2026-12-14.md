# Licences of the four sources #949 lists without a manifest entry

Date: 2026-12-14. Issue #949. Pages read on 2026-12-14 (some served as cached copies from
2026-11-19 to 2026-12-13). Quotes are verbatim unless marked as summarised; long sentences are cut, and the full text is on
the page named.

## UNAIDS HIV estimates (AIDSinfo)

AIDSinfo (aidsinfo.unaids.org) has no data licence of its own; its terms link goes to the site
terms, https://unaids.org/en/terms-of-use: "Extracts of the information in the website may be
reviewed, reproduced or translated for research or private study but not for sale or for use in
conjunction with commercial purposes." Substantial reproduction or any other use "requires
explicit, prior authorization in writing". Use must acknowledge UNAIDS as the source. The
estimates spreadsheet runs from 1990 to the present, so 2000 country values exist, with gaps for
some countries.

Reading: non-commercial, no redistribution without written permission. It cannot feed the paid
build. WHO's data portal republishes UNAIDS figures, but WHO's terms exclude third-party
materials ("permission should be sought from the source provided"), so that route does not
change the licence.

## WHO TB estimates

ADR 0182 recorded CC BY-NC-SA 3.0 IGO. Two regimes now apply. The Global TB Programme data page
(https://www.who.int/teams/global-tuberculosis-programme/data) puts its CSVs under WHO's dataset
terms, which bar use "in conjunction with the promotion of a commercial enterprise" and resale.
The same indicators on data.who.int (for example the incidence rate,
https://data.who.int/indicators/i/EB68992/2674B39, publishing institution WHO_HQ_UCN_GTB_TME)
carry the portal's terms (https://data.who.int/about/data/terms-and-conditions): "these Datasets
are provided to you under a Creative Commons Attribution 4.0 International License (CC BY 4.0)",
with attribution as the item's metadata says and no implied endorsement. The indicator page gives
first data 1 January 2000 and most recent 31 December 2024. Whether TB prevalence (not only
incidence, mortality and treatment coverage) is on data.who.int is not yet checked.

Reading: take the TB series from data.who.int under CC BY 4.0. No share-alike remains, so ADR
0182's rule keeping WHO TB in its own derived table no longer has a reason.

## World Bank Comparable Returns to Education

The dataset's licence is on its Data Catalog page (datacatalog.worldbank.org, dataset 0059847),
which this environment cannot reach. No other World Bank page read states it: the working paper
WPS7020 is CC BY 3.0 IGO (the paper, not the data), and the World Bank dataset terms say Data
Catalog datasets carry "additional specific terms of use". Coverage: 1970 to 2014, 853 surveys,
142 economies, returns by level. ADR 0521 already names it as the 2000 skill-premium source and
calls it CC BY 4.0; that reading is unverified here.

Reading: the licence must be read on the catalog page before anything derived from it ships.

## Fuel excise and subsidy for 2000

Only GIZ International Fuel Prices (retail gasoline and diesel prices by country, 1991 to 2016
in survey years including 2000) reaches 2000. The copyright notice of GIZ's 2010/11 report
(https://sutp.org/files/contents/documents/resources/K_International%20Fuel%20Prices/GIZ_SUTP_IFP_2010-11_EN.pdf),
read only through a summarising fetch, allows reproduction for educational or non-profit purposes
and prohibits resale and commercial use; mirrors state CC BY or CC BY-SA, so the reading is non-commercial unless GIZ confirms
otherwise. GIZ's method takes the US retail price as "the international minimum benchmark for a
non-subsidised road transport policy" and the crude price as the threshold for very high
subsidies, so a per-litre wedge against a benchmark can be derived for 2000.

The World Bank republishes the GIZ series in WDI (EP.PMP.SGAS.CD, EP.PMP.DESL.CD). The WDI terms
(https://data.worldbank.org/summary-terms-of-use) give CC BY 4.0 "Unless indicated otherwise in
the data or indicator metadata", and third-party data "may not be redistributed or reused
without the consent of the original data provider". The manifest's `wdi` entry already bundles
only series whose API metadata shows License_Type CC BY-4.0; the two series' metadata was not
read (api.worldbank.org is unreachable here).

Rejected as not reaching 2000: the IEA fossil fuel subsidies database (CC BY 4.0, 2010 on), the
IMF fossil fuel subsidies data (commercial reuse needs IMF permission) and the OECD inventory of
support measures (about 2005 on, budgetary transfers, not per litre).

## Outcome

RFC 0494: UNAIDS user-fetch only; WHO TB from data.who.int under CC BY 4.0; Comparable Returns to
Education fetch-only at low confidence until its catalog licence is read; fuel wedges from the WDI
pump-price series once their metadata shows CC BY 4.0, with GIZ itself fetch-only.

## Read on the Mac, 2026-12-14 (the two items RFC 0494 left open)

Both hosts were read from the owner Mac after RFC 0494; this settles D3 and D4 as RFC 0494 wrote
them, so no new decision follows.

- **Comparable Returns to Education** (Data Catalog dataset 0059847, version 2, metadata last
  updated 2021-11-08). The page shows "License: Creative Commons Attribution 4.0" and "This
  dataset is licensed under Creative Commons Attribution 4.0", with the CreativeWork licence url
  https://datacatalog.worldbank.org/public-licenses?fragment=cc. The embedded record has
  `license_id` "Creative Commons Attribution 4.0" and `custom_license_information`,
  `license_reference` and `exception` all null, so no additional terms apply. The file is
  `Comparable Returns to Education Database.xlsx` (293.1 KB). Citation: Montenegro, C. E. and
  H. A. Patrinos (2021), "A data set of comparable estimates of the private rate of return to
  schooling in the world, 1970-2014", International Journal of Manpower. Under RFC 0494 D3 the
  entry moves to bundle, confidence high, commercial use allowed (`wb-returns-education`).
- **WDI pump prices** (EP.PMP.SGAS.CD gasoline, EP.PMP.DESL.CD diesel, US$ per litre). The
  series metadata under WDI (source 2) and under the WDI Database Archives (source 57) gives
  `License_Type` "CC BY-4.0", `License_URL` https://datacatalog.worldbank.org/public-licenses#cc-by
  and `Source` "German Agency for International Cooperation (GIZ)", with no third-party
  restriction field; the manifest's rule for third-party sources (WITS, IMF IFS, ICP) is the
  World Bank's licence type, so both series join the `wdi` allowlist (RFC 0494 D4).
  One practical point for the builder: the current WDI data endpoint no longer serves them
  ("The indicator was not found. It may have been deleted or archived"); the data are in the
  Archives source, one set per WDI release, and the 2024-07 release (version 202407) has 2000
  values for 199 economies for each series. A builder names the release it reads.
