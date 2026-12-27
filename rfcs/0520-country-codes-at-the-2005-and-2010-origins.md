# RFC 0520. Country codes and borders at the 2005 and 2010 origins

Status: accepted
Date: 2026-12-18
Design sections: 5.2, 16.1
Release: 1.0 (P9 Branch D, #226)
Research: none; the sources and code read for this RFC are cited below

## Summary

ADR 0811 names the borders config by origin, `borders_Y.toml`, and a build for 2005 or 2010
stops until the file exists. Section 5.2 describes only 2000: South Sudan in Sudan, Serbia and
Montenegro in Yugoslavia (code YUG, a code Natural Earth does not carry), Crimea in Ukraine.
Between 2000 and 2010 the Federal Republic of Yugoslavia was renamed Serbia and Montenegro
(Constitutional Charter, 4 February 2003) and ISO 3166 changed its code from YUG to SCG
(23 July 2003); Montenegro left the union in June 2006 and Serbia and Montenegro took codes SRB
and MNE; East Timor became independent as Timor-Leste on 20 May 2002; Kosovo declared
independence on 17 February 2008 and governed itself under its own constitution from June 2008,
with Security Council resolution 1244 still in force and Serbia claiming it. This RFC settles the
codes those states carry at each origin and the borders files that record them.

## Decisions

### D1. Which code does Serbia and Montenegro carry at the 2005 origin?

Options:

- A. YUG, the code of the same state at 2000, with the name of the origin: "Serbia and
  Montenegro". The state, its territory and its provinces are the 2000 ones; only its name and
  its ISO code changed. A merged entity of Natural Earth units keeps one code at every origin
  where it exists, as ANT already does. The readers need no change: they map source codes to
  pack countries by the pack's own codes (`PARTS` YUG to SRB and MNE, `ALIASES` SCG to YUG,
  gravity's SCG to YUG, BACI's SCG folded into SRB), so a 2005 pack reads exactly as 2000 does.
- B. SCG, its ISO 3166 code on 1 January 2005: the same state gets two codes across origins, so
  a cross-origin comparison (the hindcast from 2000 and 2005, ADR 0241) must join them; every
  reader table and `currencies.toml` needs an SCG row repeating YUG's; and 2000 already departs
  from ISO-at-origin (it uses TLS where ISO 3166 had TMP), so B would not make the rule uniform.

Recommendation: A, because a code identifies a country's economy and state across origins, the
name is what ADR 0143 makes dated, and A needs no reader change.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0816

### D2. Which countries and sovereigns does the 2010 origin take?

Options:

- A. Natural Earth's defaults wherever the situation on 1 January 2010 matches its release:
  Serbia SRB and Montenegro MNE as separate countries, Kosovo KOS as its own sovereign (its
  government held the territory under its 2008 constitution; Serbia's claim and resolution 1244
  are recorded in `disputed_2010.toml`, step 3b of #226). Remaps stay only for what had not yet
  happened: South Sudan in Sudan (independent July 2011), Curacao, Sint Maarten and the BES
  islands in the Netherlands Antilles (dissolved 10 October 2010), the leases and Crimea.
- B. Keep Kosovo under Serbia as 2000 keeps it under Yugoslavia: resolution 1244 was in force,
  but UNMIK no longer governed after June 2008 and 65 UN members recognised Kosovo by 2010, so
  the province map would assign the territory to a state that did not administer it, against
  the de facto rule every other entry follows (Northern Cyprus, Somaliland, Abkhazia).

Recommendation: A, because every country and sovereign then follows who administered the
territory on the origin date, the rule the 2000 file states, and the claim stays visible in the
disputed areas.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0816

### D3. Where do the currencies of countries that exist only at later origins go?

`currencies.toml` requires each listed country's periods to cover the origin's start
(`econ::currencies::parse`), and it is one file for every origin.

Options:

- A. List SRB and MNE with the currencies their territories used from 2000 (YUM, CSD, RSD for
  Serbia; DEM from 2 November 1999 and then EUR for Montenegro, DEM read as a euro denomination
  as for Kosovo). The file stays one undated map and every origin's parse passes.
- B. Date the file by origin like the borders: three copies of 250 rows that differ in two.

Recommendation: A, because one map of dated periods already answers every origin, and B would
copy every row three times.

Decision: A, recommended, under Antonio's standing rule (law 9, ADR 0528), 2026-12-18.
Row: ADR 0816

## Spec changes

- 5.2: provinces are remapped to 1 January of the origin by `borders_Y.toml`; a merged entity
  keeps its code at every origin, named for the origin; other countries and sovereigns follow
  Natural Earth where its record matches the origin (ADR 0816).
- `specs/p9/PLAN.md` Branch D: step 3 in parts, borders and currencies first.

## Evidence

- Code read at main 002bbbb2: `crates/ceteris-pack/src/geo/provinces.rs` (`borders`, the default
  sovereign from Natural Earth's `SOV_A3`), `crates/ceteris-pack/src/read/people.rs` (`PARTS`),
  `crates/ceteris-pack/src/econ/tariffs.rs` (`ALIASES`), `crates/ceteris-pack/src/read/baci.rs`
  (SCG folded into SRB), `crates/ceteris-calibrate/src/gravity.rs` (`pack_index`),
  `crates/ceteris-pack/src/econ/currencies.rs` (`parse`, `periods`).
- ISO 3166 change of YU/YUG to CS/SCG on 23 July 2003, as reported to the tz list on 14 August
  2003 (mm.icann.org/pipermail/tz/2003-August/012126.html); RS and ME announced on 27 September
  2006 (mm.icann.org/pipermail/tz/2006-September/013855.html).
- Montenegro's currency: the Central Bank of Montenegro's history, as given in the Wikipedia
  article on the bank (read 2026-12-18): the DEM official beside the dinar from 2 November 1999,
  its only currency from January 2001, the euro from 2002.
- Dates of the other changes (Timor-Leste 20 May 2002, Montenegro's independence June 2006,
  Kosovo's declaration 17 February 2008, the Netherlands Antilles' dissolution 10 October 2010,
  South Sudan July 2011) are the commonly recorded ones; the 2010 recognition count is an
  approximate figure.
