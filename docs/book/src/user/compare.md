# Comparing branches

One run of a branch shows one possible history. To say what an edit did, Ceteris runs the branch
and its parent over the scenario's seeds, with each seed's random draws shared by both (common
random numbers), and reports the **paired effect**: branch minus parent, member by member, with a
90 percent bootstrap interval over members and the share of members agreeing on the sign.

## In the app

The map modes are political, terrain, resources, freight cost, and the economy modes: price,
output and net exports (by good), wage and unemployment.

- **Difference.** On a branch with a parent, the Difference toggle beside the economy modes shows
  the current mode as branch minus parent per province at the cursor, on a diverging scale. A
  province whose members disagree on the sign is striped. The runs happen on a thread of their
  own; the map updates when they finish.
- **Inspector.** Picking a province adds the mean difference, its 90% interval and the share of
  members agreeing on the sign.
- **Fan charts.** With the difference on, the inspector shows the branch and the parent from tick
  0 to the cursor as the median and the 5th to 95th percentile of the members, and beside it the
  paired difference with its band against zero. The title states the finding.
- **Why.** "Explain this difference" splits the effect into a direct part and the channels that
  can be shut (prices, wages, trade shares), as shares of the mean effect with intervals. A part
  whose interval crosses zero is greyed.

## On the command line

The comparison verbs take the scenario file and a branch; `effects`, `explain` and `blame`
compare it with its parent unless `--baseline A` names another branch:

```sh
ceteris ensemble my.toml --branch tariff --ticks 24 --pack DIR --out out/
ceteris effects  my.toml --branch tariff --ticks 24 --pack DIR --out out/
ceteris explain  my.toml --branch tariff --ticks 24 --pack DIR --out out/
ceteris blame    my.toml --branch tariff --ticks 24 --pack DIR
```

`--fixture` in place of `--pack DIR` runs on the small test economy. `ensemble` writes every
member's outcomes (of the baseline too, when one is named), `effects` the paired effects and
`explain` the channel shares; their tables are described in [Exporting results](export.md).
`blame` prints the branch's own edits ranked by their leave-one-out effect, averaged over the
seeds, per outcome.

## Reading an effect

An interval that excludes zero says the members agree on more than noise; it does not say the
model is right. What the model has been checked against, and how, is in
[Validation and pre-registration](../methods/validation.md). Example scenarios are in
[`scenarios/`](https://github.com/animal-spirits/ceteris/tree/main/scenarios).
