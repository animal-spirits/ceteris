# Reading UN Demographic Yearbook table 50 into headship rates by five-year band

Date: 2026-12-14. Issue #949 (table 5, `econ_headship`), for #729. Written in a cloud session
without network access to the sources and without the pinned file, which is on the owner's
machine. "Read" below means read this session; everything else is marked unverified.

## Question

ADR 0721 fixes the source (table 50 over WPP population, the census nearest 2000 within 1995 to
2005, bands 0 to 2 zero, bands above the last open group at its value, clamped to [0, 1],
subregion then region fallback). The pinned file has properties the ADR does not settle. How are
its age groups read onto the model's 21 bands, which record is a country's when it has several,
what happens to households of unknown age or size, and what are "subregion" and "region" in a
pack with no M49 table?

## What was read

1. `rfcs/0483-population-pack-tables.md` D6 and `docs/research/population-pack-tables-2026-12-13.md`
   finding 6: the decision above; "Country coverage near 2000 is unverified".
2. The owner-side note on #949 after the scrape (2026-12-14), the only description of the file
   available here: 80,881 rows, 137 countries and areas, years 1995 to 2024, 275 country-year
   pairs; "64 countries have a record in 1995 to 2005, 50 in 1998 to 2002"; Area is "Total" on
   every row; sex Total (27,893 rows), Male (26,491), Female (26,497); "59 distinct age bands,
   and household sizes '1 person' to '6 persons and over' plus 'All households', with some
   countries using '4 persons and over', '5 persons and over' or 'Unknown size'"; record types
   "census de jure complete tabulation (61,780 rows), census de facto (18,107), estimate de jure
   (504), sample survey de jure (490)"; reliability "final (80,013), provisional (868)"; "age
   bands differ by country (10-year, 5-year, open-ended), and a country-year can carry a
   different bracket scheme from another year".
3. `scripts/scrape_undata_dyb50.py`: the file's eleven columns and its quoting (every cell
   quoted, thousands separators removed from Value, footnote numbers only).
4. `rfcs/0484-twenty-one-age-bands.md` D3: "The pack has no M49 subregion table", which is why
   the cohorts took P2's donor instead of ADR 0717's subregion.
5. `crates/ceteris-pack/src/read/wpp.rs` and the WPP headers in `tests/mortality.rs` and
   `tests/fertility.rs`: the WPP 2024 files carry `LocID`, `ParentID` and `Location` beside
   `ISO3_code`. That the population-by-age file has the same three columns is unverified (its
   test fixture uses a shortened header); the reader fails by name if one is missing.

## What was not read

- The file itself: the 59 age labels, the country names and which records repeat a country and
  year. The label parser and the name table are written from the note in item 2 and from how
  UNdata and WPP are known to spell countries, and both stop the build by name on anything they
  do not know.
- The literature, beyond the three pages below. Shryock and Siegel on prorating unknown ages,
  WPP's methodology report on the de facto count, and the census Principles themselves are
  from memory and unverified.

## Literature read (2026-12-14, through a fetch tool that returns extracts)

- United Nations, Dept. of Economic and Social Affairs (1973), "Methods of projecting households
  and families", Population studies no. 54, ST/SOA/ser. A/54, manual 7 of the Manuals on methods
  of estimating population (CiNii record BA69067115, https://ci.nii.ac.jp/ncid/BA69067115). The
  book's text was not read.
- ONS, "Methodology used to produce household projections for England: 2018-based", section 4:
  "household representative rates (HRRs), which can be multiplied by the household population
  figures to produce a projected number of households"; "The HRR is the proportion of people in
  a demographic group who were the household reference person"; it lies "between zero and one".
  Rates are by quinary age group and sex. This is the identity D1 and D2 apply: households of a
  group over its persons, by five-year band and sex, in [0, 1].
- UN Statistics Division, technical report on household characteristics, ESA/STAT/2004/6
  (https://unstats.un.org/unsd/Demographic/products/dyb/techreport/hhchar.pdf), para 52: the
  Principles define the head as "that person in the household who is acknowledged as such by
  the other members", and "There is no definition of reference person in the Principles". Table
  50's "head" is therefore the household's own choice, not a rule. The half of the report that
  was read says nothing of de jure against de facto counts.

## Findings

1. A rate held constant inside a source group is the only reading that keeps the identity
   above for the group: households of the group over its persons, applied to each five-year
   band inside it, returns the group's households on the census-year population. An
   interpolated five-year profile (a spline or Sprague multipliers on cumulated households)
   needs the count below the first group and above the last, which the table does not give,
   and can leave [0, 1] where headship rises steeply, between 15 and 29. The cost of the
   constant rate is known and one-sided: inside a ten-year group the younger band's rate is too
   high and the older band's too low. The build log counts the records with such groups.
2. Records list overlapping groups (per item 2: "4 persons and over" beside "6 persons and
   over"; UNdata tables commonly list an open group beside its parts). A sum over all rows
   double counts, so the groups have to be reduced to a disjoint cover first; the finest cover
   loses the least information.
3. The table's unit is the household with its reference person's age and sex, so a record with
   only "Total" sex cannot give rates by sex. Splitting it by another country's sex ratio of
   heads would import the fact the table exists to measure.
4. WPP's denominators are de facto. With both a de facto and a de jure census record for one
   year, the de facto numerator matches the denominator's concept. This only orders records of
   the same class, year and reliability; 76 percent of rows are de jure and are used as they
   are, a mismatch that is recorded here and not corrected.
5. WPP's location tree is the UN's own geographic grouping (country, subregion, region, World)
   and is in a file the pack already pins, so the fallback ADR 0721 names can be built without
   a new source. Whether every country's parent is a subregion is unverified (Northern America
   has none in the M49 standard); walking the tree upward from the country handles either case.
6. No headship source by education was looked for again; ADR 0721's flat education index
   stands.

## Recommendation

RFC DRAFT-headship-table, D1 to D5: finest disjoint cover and a constant rate per source group;
"All households" before a sum over sizes; unknown ages prorated; census before estimate before
survey, nearest 2000 with the earlier year on a tie, final before provisional, de facto before
de jure; fallback up WPP's tree, weighted by WPP 2000 persons by sex and band; names placed by a
committed table and WPP's names, the build stopping on a name it cannot place.

## Checks for the first build on the pinned file

The build log line gives the economies with a record (the note says 64 countries have one in
the window; fewer if some have no rows by sex), the fallback levels, the clamped bands and the
unusable records by name. Men aged 40 to 44 should be between about 0.6 and 0.95 in most
countries and women well below men (an expectation from memory, not a pass criterion).
