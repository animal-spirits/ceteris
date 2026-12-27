# RFC 0534. Country codes and borders at the 2019 and 2022 origins

Status: accepted
Date: 2026-12-19
Design sections: 5.2, 16.1
Release: 1.0 (P9, #1573; RFC 0533)
Research: none; the sources and code read for this RFC are cited below

## Summary

RFC 0533 gives the sealed window its scores from origin packs at 2019 and 2022, and ADR 0811 stops
a build until `borders_Y.toml` exists for its origin. Since 2010 South Sudan became independent
(9 July 2011), Curacao and Sint Maarten became countries of the Kingdom of the Netherlands
(10 October 2010) with Bonaire, Sint Eustatius and Saba becoming Dutch municipalities, and Russia
took control of Crimea and Sevastopol (March 2014), which the UN General Assembly did not
recognise (resolution 68/262, 27 March 2014). From April 2014 armed groups held part of Donetsk
and Luhansk oblasts; Russia recognised them on 21 February 2022 and declared them annexed on
30 September 2022, after both origins. This RFC settles the borders, codes and currencies of the
two origins.

## Decisions

### D1. Where are Crimea and Sevastopol at 2019 and 2022?

Options:

- A. In Russia, Natural Earth's default: Russia administered them on both dates, their legal
  tender was the rouble from 1 June 2014, and their trade and output enter Russia's statistics,
  not Ukraine's. Ukraine's claim is recorded as a disputed area (`disputed_Y.toml`, a later part
  of #1573), as Serbia's claim on Kosovo is at 2010.
- B. In Ukraine, as at 2000 to 2010: the province map would give Ukraine an economy it did not
  administer or measure, against the de facto rule every other entry follows (Northern Cyprus,
  Abkhazia, Kosovo).

Recommendation: A, because the province map follows who administered the territory on the
origin date (ADR 0816 D2), which is also whose statistics and currency the pack's sources carry;
the claim stays visible as a disputed area.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0847

### D2. Where are Donetsk and Luhansk oblasts at 2019 and 2022?

Options:

- A. Whole in Ukraine, Natural Earth's default: a province is kept whole (ADR 0251), the armed
  groups held part of each oblast, no state recognised them before Russia did on 21 February
  2022, and neither date falls after the September 2022 annexation.
- B. Split by the 2015 contact line: the pack has no unit below the oblast and no source draws
  the line as a boundary layer, so B needs a new geometry with no source.

Recommendation: A, because the pack keeps provinces whole and records control of part of one as
a disputed area rather than redrawing it.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0847

### D3. Which codes do South Sudan, Curacao and Sint Maarten carry?

Options:

- A. Natural Earth's adm0_a3, the pack's code for every country: SDS for South Sudan (ISO 3166
  SSD), CUW and SXM (the ISO codes). The readers already map a pack code to its source code by
  Natural Earth's ISO_A3 (`read::people::parts`), so SDS reads the sources' SSD; what changes is
  `PARTS`, which folds SSD into SDN and CUW and SXM into ANT and must apply only at origins
  where the pack has no SDS, CUW or SXM. That reader change belongs to the origin-year build
  (#226), which no 2019 or 2022 pack can skip.
- B. The ISO codes (SSD): the pack would mix code systems, every reader table that names SDS
  (`borders_2000.toml`, `borders_2005.toml`, `borders_2010.toml`) would need a second key, and
  the hindcast join across origins (ADR 0241) would see South Sudan under two codes.

Recommendation: A, because one code system serves every origin, as KOS does, and the readers
already translate it.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0848

### D4. What currencies do those three list?

`currencies.toml` is one undated map whose every country must have a currency in use at every
origin's start (ADR 0816 D3).

Options:

- A. The currencies their territories used from 2000, as SRB and MNE list them: for SDS the
  Sudanese dinar, the Sudanese pound from 10 January 2007 and the South Sudanese pound from
  18 July 2011; for CUW and SXM the Netherlands Antillean guilder until the Caribbean guilder of
  31 March 2025, the rows ANT already has.
- B. Rows only from each country's start: the map would fail every earlier origin's parse, or the
  file would need dating by origin.

Recommendation: A, because it keeps one map that answers every origin. South Sudan's 2011 change
is an exit from a currency Sudan keeps, which the replay refuses (RFC 0472, ADR 0671); no pack
meets it, since South Sudan stands only from the 2019 origin, after the exit.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-19.
Row: ADR 0848

## Spec changes

- 5.2: at 2019 and 2022, South Sudan, Curacao and Sint Maarten stand separately, Crimea is in
  Russia and Donetsk and Luhansk are whole in Ukraine (ADRs 0847, 0848).
- `crates/ceteris-pack/config/borders_2019.toml`, `borders_2022.toml`; `currencies.toml` gains
  SDS, CUW and SXM.

## Evidence

- Code read at main 32be1a17: `crates/ceteris-pack/src/geo/provinces.rs` (`borders`),
  `crates/ceteris-pack/src/read/people.rs` (`PARTS`, `parts`),
  `crates/ceteris-pack/src/econ/currencies.rs` (`parse`), `borders_2010.toml`.
- Dates are the commonly recorded ones: South Sudan's independence (9 July 2011) and its pound
  (18 July 2011); the dissolution of the Netherlands Antilles (10 October 2010); Russia's treaty
  on Crimea (18 March 2014) and the rouble as sole legal tender there (1 June 2014); UNGA
  resolution 68/262 (27 March 2014); Russia's recognition (21 February 2022) and annexation
  (30 September 2022) of the Donetsk and Luhansk entities; North Macedonia's name (12 February
  2019). The Caribbean guilder's date is the one `currencies.toml` already gives for ANT.
- That Russian statistics include Crimea and Sevastopol from 2014 and Ukrainian statistics
  exclude them is inferred from the two agencies' published coverage notes, not read for this
  RFC.
