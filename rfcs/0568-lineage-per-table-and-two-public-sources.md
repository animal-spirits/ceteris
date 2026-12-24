# RFC 0568. Lineage by the tables a file feeds, and two sources kept in the public test pack

Status: accepted
Date: 2026-12-24
Design sections: 16; amends ADRs 0374 and 0860
Release: 1.0, P9 (owner-side pack build; #1737)
Research: code read at main 7404855f; the FAO database terms of use and the New York Fed's terms of
use, read 2026-12-24 (a design reading, not legal advice)

## Summary

The manifest of the recut CI pack (#1708) names FAOSTAT and the New York Fed's r* estimates as
sources of all 18 econ tables. The build reads FAOSTAT for one table, `econ_supply_shocks.arrow`
(one number, good 0's shock size), and the estimates for one, `econ_monetary.arrow` (`r_star` and
`g`). ADR 0860 gives every econ table every source the build opened, which it states as an upper
bound. This RFC narrows the bound to the tables a file is read for (D1), and records Antonio's
decision to keep values derived from both sources in the public test pack with their credits (D2).

## Decisions

### D1. How fine is an econ table's lineage?

Options:

- A. As ADR 0860: every source the build opened. Safe, and wrong about 17 of 18 tables for a source
  read for one.
- B. By the tables each file is read for. A reader whose result goes into named tables alone opens its
  files inside `Cache::only_for(tables, ..)`; a file opened only there feeds those tables, and one
  opened anywhere else, or in both, feeds every econ table. An econ table's lineage is the world's
  sources and those of the files that feed it. Scopes: supply shocks; the central banks; tariffs and
  trade agreements; the province downscaling proxies; the current account, SEA and AAMNE into
  `econ_countries`; UN table 50 into `econ_headship`; WPP and the WIC reconstruction into the six
  population tables. The currency table's source is that of `econ_currencies` and `econ_monetary`.
- C. A hand-kept list of sources per table: it drifts from the code with nothing to fail.

Recommendation: B. It stays an upper bound, since a file read without a scope still counts for every
table, so a table is never under-credited by a forgotten scope; the one way to under-credit is to
send a scoped reader's result into another table, which its call site shows. It is RFC 0539 D2's
option C without tracking values. The subset's `row_members.arrow`, two columns of the input's
`econ_countries.arrow`, takes that table's lineage in place of the whole pack's.

Decision: B, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-24.
Row: ADR 0959

### D2. May the public test pack carry values derived from FAOSTAT and the New York Fed?

ADR 0374 ships only sources whose licences allow redistribution in a derived table, names FAOSTAT
among them, and excludes share-alike ones because a share-alike file would constrain the
simulator's licence. FAOSTAT is CC BY 4.0: adapting and passing on are allowed with FAO's citation
and a note of changes, without implied endorsement and not to promote a commercial enterprise
(settled for all packs on 2026-11-11, #498). The New York Fed allows use, copying, distribution
and derived works, for business too; the copy carries its copyright line, changed content is
labelled and not attributed to the bank, no endorsement is implied, and the content is passed on
under the same terms, none more restrictive.

Options:

- A. Keep both, add the credits.
- B. Keep FAOSTAT and take the New York Fed's rates out of the public test pack, reading ADR 0374's
  exclusion of share-alike data to cover its condition.
- C. Take both out.

Recommendation as put to him: B. Decision: A, Antonio, 2026-12-24 ("Keep both, add credits").
Row: ADR 0960

How the pass-on condition sits with ADRs 0005 and 0374: it binds the bank's content, here two
columns of one table, and asks nothing of the code or of the other tables, so it does not reach the
simulator's licence, the reason ADR 0374 gives for its exclusion. The columns ship under the bank's
own terms, as ADR 0005 already has share-alike sources do (`shipped_under` in `sources.toml`), and
`NOTICE` says so. ADR 0374's exclusion of share-alike sources otherwise stands: this is an exception
for one source, not a new rule.

## Consequences

- `sources.toml`: both entries go from `fetch` to `bundle-aggregates`, their attributions become the
  terms' own forms with the changes stated, and `ny-fed-hlw` gains `shipped_under`. An export's
  notice then credits them and no longer lists them among sources to keep for one's own use, which
  their terms do not ask.
- `NOTICE` credits both, says what was changed, passes the bank's terms on, and says that the test
  pack's tables are under their sources' terms and not the AGPL.
- No pack format, table or hash changes: the pack hash does not cover the lineage (RFC 0383). A pack's
  manifest takes the new lineage at its next build; the CI pack's at its next cut.
- Tests: `a_file_feeds_the_tables_it_is_opened_for`, the manifest's and the subset's lineage tests,
  `the_registered_faostat_and_new_york_fed_credits_travel_with_an_export`, and owner-side
  `a_file_read_for_one_table_feeds_no_other` on the full build.

## Follow-ups

- The test pack also derives county names and areas from geoBoundaries files, ten of whose
  countries' files are share-alike (#1764).
