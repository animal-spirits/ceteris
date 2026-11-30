# Release SPEC

Status: draft
Phase: R
Design sections: 14, 16, 19, 20.2, 21.1 (R Release)
ADRs: 0005, 0050, 0113, 0127, 0128, 0158, 0207, 0497, 0498, 0499
Plan: `specs/release/PLAN.md`

## Purpose

The release owns what turns the engine into a 1.0 a user can fetch, build and run on a clean
machine: pack profiles, the user-side fetch and build, cross-architecture hashes, the signed macOS
build, the pedia and hash publication. It owns no simulation code. This spec is written branch by
branch (plan, Branch 0): the pedia and the installed layout are complete; pack profiles, fetch and
build, signing and hash publication are specified when their branches start (plan Branches A to D,
F).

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

## Packaging and installed layout (RFC 0403; #802)

`scripts/package_app.sh` stages `dist/<os>-<arch>/` for the host platform.

| Platform | Layout |
|---|---|
| Linux | flat: `ceteris-app`, `ceteris`, `config/`, `pack/` (with `PREBUILT_PACK`), `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES.txt`, `DATA-CREDITS.txt`, `share/applications`, `share/icons/hicolor` |
| macOS | `Ceteris.app/Contents/`: `Info.plist` (from `release/macos/Info.plist`, identifier `io.github.animal-spirits.ceteris`, version from `app/Cargo.toml`, minimum macOS 11.0); `MacOS/ceteris-app`, `MacOS/ceteris`; `Resources/` with `config/`, `pack/`, `ceteris.icns` and the four notice files |

Both carry `SHA256SUMS` over every staged file. Steam depots map the staged tree recursively.

Roots (ADR 0497). `ceteris_pack::sources::workspace_root` is, in order: the current directory when
it holds `crates/ceteris-pack/config/sources.toml`; in a download (an executable with a shipped
`config/` beside it or in `../Resources`), the per-user local data folder of `directories`
(`ProjectDirs::from("", "", "Ceteris")`, the autosave's folder); else the checkout the binary was
built from. In a download, each file of the shipped `config/` is copied to
`<root>/crates/ceteris-pack/config` when the copy there differs; the cache is `<root>/data/cache`
and a built pack `<root>/data/packs/<year>`. The app opens `CETERIS_PACK`; else the root's pack
when its format is this build's; else the shipped `pack/`; else the root's pack, which setup builds
or rebuilds.

Source archive (ADR 0499). `ceteris pack archive-stage DIR` writes each file of a `mirror_ok`
source to `DIR/<name>` with `/` in its cache name replaced by `__` and fails when two names
collide; a `mirror` in `fetch.toml` ends with `/<that name>`. `scripts/publish_pack_zenodo.sh`
refuses a directory with subdirectories.

## Invariants

| Invariant | Statement | Tolerance | Checked where |
|---|---|---|---|
| Sourced pages | every page names an existing source file and the commit | exact | `every_pedia_page_names_a_source_file_and_commit` |
| No dangling terms | every term names an existing page | exact | `build_fails_on_a_dangling_term_link` |
| Deciding ADRs | a section page links the decisions that list its section | exact | `a_parameter_page_carries_its_deciding_adrs` |
| Install root | a download finds its shipped configuration in either layout and refreshes the per-user copy without touching the cache | exact | `shipped_files_are_found_beside_the_executable_or_in_the_bundle`, `sync_copies_changed_configuration_and_keeps_the_cache` |
| Flat archive | archive names are unique and every mirror URL ends with one | exact | `mirror_urls_end_with_the_files_archive_name`, `archive_stages_only_verified_mirror_ok_files` |
| Bundle | the bundle runs `ceteris-app` with its icon and ships the configuration | exact | `macos_bundle_runs_the_app_binary_with_its_icon`, `both_layouts_ship_the_pack_configuration` |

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
