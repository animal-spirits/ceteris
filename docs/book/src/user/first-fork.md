# Your first fork

A **scenario** is one file: the start year, the seeds of its runs, and a tree of **branches**.
Each branch except the first has a parent and a fork tick (one tick is one month), and carries
an **edit log**: the changes applied on that branch and when. The file is the whole record; the
engine recomputes everything else from it, so two people with the same file, engine and pack get
the same states.

## In the app

1. File, New (Ctrl+N) starts a scenario with one branch, `main`.
2. Run the clock with Space or F5; F10 steps one tick, and 1 to 5 set the speed.
3. Open the branch manager with B (or View, Branches). It lists the branches and the edit log of
   the current branch.
4. Type an id in the field and press **Fork here**: a new branch starts at the cursor tick, with
   the current branch as its parent.
5. Type an edit and press **Edit**. An edit is `KIND TARGET VALUE`, where the kind is `policy`,
   `param` or `state`. For example `policy tariff.226.41.0 0.25` sets the tariff that country 226
   charges on tariff group 0 from country 41 to 25 percent. An edit at tick 0 applies before the
   run; at a later tick it applies when the run reaches it.
6. **Seek** moves the cursor to a tick; running continues from there.
7. File, Save (Ctrl+S) writes the scenario file.

Every button sends a line of the command registry, and the field accepts those lines directly,
so `branch.fork tariff` typed and entered does the same as the button.

## On the command line

The scenario verbs read and write the file in place:

```sh
ceteris new my.toml --pack-hash HASH --engine BUILD --seeds 0,1,2,3
ceteris fork my.toml --from main --at 12 --id tariff
ceteris edit my.toml --branch tariff --at 13 --kind policy --target tariff.226.41.0 --value 0.25
```

`rebase` moves a branch onto another at a tick, and `cherry-pick` copies chosen edits between
branches; both print the edits they had to skip.

## Opening a scenario from another build

A scenario file names the engine build and the pack it was made with. A file from another build
opens read-only: you can browse its branches and edit log but not run, fork or edit it. File,
Re-simulate on This Build writes a copy pinned to this build as a new file and opens it; the
original is never overwritten. On the command line:

```sh
ceteris resimulate old.toml --pack DIR --out new.toml
```
