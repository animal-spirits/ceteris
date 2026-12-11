# The workbench's replay and fork: how many ticks one request may step

Date: 2026-12-11. Issue: #1180 item 1 (CodeRabbit scan of 8 December, follow-up of #1171).
Stage: Working.

## Question

`Workbench::at(branch, tick)` loads the branch's nearest earlier snapshot, or its parent's state
at the fork tick, and steps the sim to `tick`. Nothing bounds how far it steps. The tick comes
from the user (the app's run-to verb) or from a scenario file (a branch's fork tick, which the
app's switch verb moves the cursor to), and a scenario file can come from someone else. The
workbench SPEC's Bounds table caps edits, branches and queries but not this. What bound should
one request have?

## Evidence

1. Reach. `fork_tick` is a `u32` read from the scenario's TOML, and `Scenario::validate` checks
   only that a child has one. A shared scenario whose branch forks at tick 4,294,967,295 has the
   app's branch host step that many ticks when the user switches to it. At the quiet-host tick
   of 34 ms (spec 19.2, 10 goods) that is about 4.6 years of computing, with no message; the
   only way out is to quit the app. This is CWE-834 (excessive iteration) and CWE-770
   (allocation of resources without limits or throttling).
2. Horizon. The model runs open-ended (spec 1 and 2; ADR 0241). ADR 0236 bounds every state
   table by a rule that keeps it bounded as the run goes on (caps, aggregation, archives) and
   states the expected size at 2150 as a reference, not as an end. A calendar cap would make
   the workbench end where the design does not.
3. Reference length. The design's budgets are stated for one run to 2150 from 1 January 2000:
   1,800 monthly ticks (spec 19.2 disk budget; the workbench SPEC's chunk store row). A fresh
   cache replaying such a run from tick 0 is the longest request the design plans for. At 34 ms
   per tick it takes about a minute, and at the 160 ms ceiling about 4.8 minutes.
4. Progress. Snapshots are taken on the retention grid (ADR 0212): every 12 ticks for 25 years,
   then every 60, and at most 16 times wider after thinning (`WIDEST`), so at most 960 ticks
   apart. A request that stops after stepping B ticks leaves its snapshots in the store, and the
   next request starts from the last of them. With B above 960 every request advances at least
   B - 960 ticks, so a far tick is still reachable by asking again, and none hangs.
5. Where the work runs. The app runs branch requests on its branch host thread, not the UI
   thread, so a bounded request keeps the window responsive; the bound is about the request,
   not the UI.

## Outcome

One request steps at most 1,800 ticks, the length of the design's reference run, counted across
the branch and the ancestors it replays through. Past that, `at` stops with an error that names
the branch, the tick reached and the tick asked for; the snapshots taken on the way stay, so
asking again goes on from the last one. No calendar cap: a branch may fork or edit at any tick,
and an open-ended run reaches it in steps. 1,800 is above the widest snapshot interval (960), so
repeated requests always progress.

## References

- MITRE CWE-834, Excessive Iteration; CWE-770, Allocation of Resources Without Limits or
  Throttling.
- ADR 0212 (retention tiers), ADR 0236 (bounded state tables), ADR 0241 (no script, open-ended).
