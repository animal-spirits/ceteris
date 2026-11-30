# Decisions, RFCs and the spec

The repository is the single record of the design.

- The design is [`spec/`](https://github.com/animal-spirits/ceteris/tree/main/spec), one file per section. Module specifications are
  `specs/<module>/SPEC.md`, written from [`specs/TEMPLATE.md`](https://github.com/animal-spirits/ceteris/blob/main/specs/TEMPLATE.md): every
  equation names its register IDs and every invariant has a tolerance and the test that checks it.
- A decision is a row in [`spec/rows.toml`](https://github.com/animal-spirits/ceteris/blob/main/spec/rows.toml), cited as ADR NNNN. Appendix A of
  the spec is generated from it.
- A change to the design or to an accepted decision starts as an RFC in
  [`rfcs/`](https://github.com/animal-spirits/ceteris/tree/main/rfcs), copied from [`rfcs/0000-template.md`](https://github.com/animal-spirits/ceteris/blob/main/rfcs/0000-template.md). Each
  question is put to the owner with options and one recommendation, and the answer is recorded in
  the RFC.
- Research behind an RFC is a study listed in
  [`docs/research/README.md`](https://github.com/animal-spirits/ceteris/blob/main/docs/research/README.md) the same day.

## Numbering

Row numbers and codes are taken only in the pull request that writes them into the spec:

```sh
cargo run -p ceteris-rows -- next 3          # three row ids
cargo run -p ceteris-rows -- next-code P     # the next code of a family
cargo run -p ceteris-rows -- render          # regenerate Appendix A
cargo run -p ceteris-rows -- check
```

If another pull request takes the same numbers first, `check` fails or the merge conflicts:
merge main and renumber. Drafts, studies and notes never carry a number.

## Changelog

User-visible changes get an entry under Unreleased in [`CHANGELOG.md`](https://github.com/animal-spirits/ceteris/blob/main/CHANGELOG.md). Commits
use conventional prefixes (`feat(econ):`, `docs(adr):`, `build:`). Outside contributions need
the [CLA](https://github.com/animal-spirits/ceteris/blob/main/CLA.md), as [`CONTRIBUTING.md`](https://github.com/animal-spirits/ceteris/blob/main/CONTRIBUTING.md) explains.
