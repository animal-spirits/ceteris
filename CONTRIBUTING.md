# Contributing

Issues and problem reports are welcome. Pull requests from outside contributors are merged only
after the contributor agrees to the [CLA](CLA.md) by writing the sentence for the individual or
the corporate form in the pull request. The CLA lets the owner offer commercial licences
alongside AGPL-3.0-or-later (RFC 0343, RFC 0344).

The developer guide in [`docs/book/`](docs/book/src/SUMMARY.md) covers building, testing, the data
pack, the determinism rules and the decision process. Before opening a pull request, run the
checks it lists (fmt, clippy, tests, `ceteris-rows check`, `scripts/check_missing_docs.sh`).
Commits use conventional prefixes. A change to the design or to an accepted decision starts as
an RFC in `rfcs/`.
