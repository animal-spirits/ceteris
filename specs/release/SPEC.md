# Release SPEC

Status: draft
Phase: R
Design sections: 14, 16, 19, 20.2, 21.1 (R Release)
ADRs: 0005, 0050, 0113, 0127, 0128, 0158, 0207
Plan: `specs/release/PLAN.md`

## Purpose

The release owns what turns the engine into a 1.0 a user can fetch, build and run on a clean
machine: pack profiles, the user-side fetch and build, cross-architecture hashes, the signed macOS
build, the pedia and hash publication. It owns no simulation code. This spec is written branch by
branch (plan, Branch 0): the pedia section is complete; pack profiles, fetch and build, packaging
and hash publication are specified when their branches start (plan Branches A to D, F).

## Pedia (ADR 0158; plan Branch E; #229)

Tool: `tools/pedia` (crate `ceteris-pedia`, binary `pedia`). `pedia --out DIR` writes one Markdown
file per page and `index.md`. It reads only `spec/*.md`, `spec/rows.toml` and
`docs/pedia/terms.toml`, through the parsers of `ceteris-rows`, so a page and the rows check never
disagree on what a code or a decision is.

| Page | Id | File | Title | Body | Source |
|---|---|---|---|---|---|
| Register code | the code (`P03a`) | `P03a.md` | the row's second cell | each other cell under its table header | `spec/<file>.md:<line>` of the row |
| Decision | `ADR 0158` | `ADR-0158.md` | the topic's link text in `rows.toml` | the deciding RFC and the sections it changed | the RFC file |
| Spec section | `§14.4` | `s14.4.md` | the heading text | the text up to the next heading | `spec/<file>.md:<line>` of the heading |

Every page ends with `Source: <file> at <commit>`, the commit being `git rev-parse HEAD`, suffixed
`+dirty` when the tree differs from it. A page lists, under "See", the pages its body names (ADR
citations in the `ceteris-rows` forms, register codes, `§` sections) and, for a code or section
page, the deciding ADRs: every decision whose `sections` in `rows.toml` lists the page's section
(a code's section is the nearest numbered heading above its row). A mention with no page (a
provisional or retired code, a cited ADR not in the registry) stays plain text.

`docs/pedia/terms.toml` holds the app's terms, one `[[term]]` with `name` and `page` (a page id).
`index.md` lists them with links. The build fails when a term names a page that does not exist or
two pages share an id.

The app bundles the pages at build time and shows terms in tooltips with their pages in a
panel: `specs/app/SPEC.md`, Pedia view.

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| Sourced pages | every page names an existing source file and the commit | exact | `every_pedia_page_names_a_source_file_and_commit` |
| No dangling terms | every term names an existing page | exact | `build_fails_on_a_dangling_term_link` |
| Deciding ADRs | a section page links the decisions that list its section | exact | `a_parameter_page_carries_its_deciding_adrs` |

## Test plan

- `tools/pedia/tests/pedia.rs`: the three tests above, on the repository's own spec and on a
  fixture root.
- Unit tests in `tools/pedia/src/lib.rs`: table headers, section bounds, a code's section, links
  to known and unknown mentions.

## Open questions

- Per-code deciding ADRs: `rows.toml` names sections, not codes, so a code page lists every
  decision on its section (for §17.1, about thirty). Narrowing it needs the registry to name codes,
  a format change and therefore an RFC; not needed for the minimum pedia.
- Rendering of equations and Markdown in the app's panel: it shows the page text as written,
  with emphasis markers removed; LaTeX stays source text until the panel gets a renderer.
