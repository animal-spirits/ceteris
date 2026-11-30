# Introduction

Ceteris Paribus is a deterministic, forkable, agent-based simulation of the world economy from
1 January 2000. You fork history at any month, change something (a tariff, a policy rate, a
border), and compare the branch with the history it left, over many seeded runs. The same
scenario file, engine build and data pack give the same state hashes on every machine and at any
thread count, so a result can be checked by anyone who reruns it.

This book has three parts:

- The **user guide** covers installing the app, forking a branch, comparing it with its parent and
  exporting the results, in the app and on the command line.
- **Methods** points to the model description, the module specifications and the validation
  protocol behind the numbers.
- The **developer guide** covers building, testing, the data pack, the determinism rules every
  change follows, and how a design decision is made and recorded.

Terms used across the app are explained in the pedia, opened from View, Pedia or with F1 in the
app. Its entries live in
[`docs/pedia/terms.toml`](https://github.com/animal-spirits/ceteris/blob/main/docs/pedia/terms.toml).
