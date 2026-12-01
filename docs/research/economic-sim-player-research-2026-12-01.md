# What players and critics value in economic and grand-strategy sims

Date: 2026-12-01. Issue: queue study S3 (app, spec 20, `specs/app/SPEC.md`). Sources read on the
day; Steam figures move. Vaporlens is a third-party AI summary of Steam reviews, indicative only.

## Findings

| Game | Valued | Disliked | Source |
|---|---|---|---|
| Victoria 3 (2022) | Critics 83 (Metacritic), PC Gamer 84: "a slick simulation"; statistics the best feature; clear alert on a negative trade route | Players 72% at launch, "Mixed" for almost three years; "overly complex and opaque mechanics", "lack of agency" (Vaporlens); "not clear if that's down to bugs or invisible changes in other countries" (PC Gamer); "0 clue how the monetary system works" (forum); price capped at +/-75% of base, supply "unrealistically infinite" | [Steam](https://store.steampowered.com/app/529340), [PC Gamer](https://www.pcgamer.com/uk/victoria-3-review/), [GameStar](https://www.gamestar.de/artikel/victoria-3-presse-bejubelt-fans-steam-uneinig,3386027.html), [forum](https://admin-forum.paradoxplaza.com/forum/threads/the-fundamentally-broken-economics-of-victoria-3.1733170/post-30254086) |
| Victoria 3, "line goes up" | | A featured GDP line becomes the objective; every country plays alike; the designers "did not plan for" emergent results (communism overpowered) | [Scanlines](https://scanlines.substack.com/p/the-grand-strategy-game-that-rationalises), [PC Gamer](https://pcgamer.com/victoria-3-communism-op) |
| Victoria 3 UX (Dev Diaries 29, 61, 74, 76, 143, 152) | Nested tooltips with locking, a concept glossary, live previews, empty screens that explain themselves; patch 1.2 halved notifications, added per-type settings, auto-pause and explanations of market access and radicalism, two of them taken from mods | Graphs at launch lacked hover readouts, time ranges and correct axes; players asked for sortable columns; the local-price breakdown hidden as "never actually important" became the source of fiddly trade; late game slowed on many tiny pops and the simulation waiting on rendering. Reaching "Mostly Positive" came with the 1.9 rework that made trade autonomous | [DD 29](https://admin-forum.paradoxplaza.com/forum/developer-diary/victoria-3-dev-diary-29-user-experience.1506484), [DD 74](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-74-ux-improvements), [DD 76](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-76-performance), [DD 152](https://admin-forum.paradoxplaza.com/forum/developer-diary/victoria-3-dev-diary-152-whats-next-after-1-9.1825850) |
| Victoria 2, EU4, HOI4, CK3 | EU4 "(mostly) idiot-proof tooltips"; CK3 tooltips with tooltips, difficulty "from playing the game well … not from finding numbers"; Victoria 2 as a teaching tool because the simulation "provides the answers" | Victoria 2 capitalist AI "baffling", much "hidden in menus"; HOI4 combat "opaque", "cryptic stats" | [ACOUP](https://acoup.blog/2021/08/13/collections-teaching-paradox-victoria-ii-part-i-mechanics-and-gears/), [PC Gamer EU4](https://www.pcgamer.com/review/europa-universalis-iv-review/), [PC Gamer CK3](https://pcgamer.com/the-crusader-kings-3-team-is-working-hard-to-make-the-game-easier-to-learn) |
| Anno 1800 | Statistics screen (patch 6.0): production against consumption per good, current solid and potential striped, by island or group, history graphs | Values rounded to whole tons per minute; trade routes left out | [wiki](https://anno1800.fandom.com/wiki/Statistics) |
| Workers & Resources | About 91% positive on about 28,500 reviews; "granular texture of realism" | "Poor UI design", "steep learning curve": 55% positive among reviews written in the first two hours | [Vaporlens](https://vaporlens.app/app/784150/workers_resources_soviet_republic/stats/details), [PC Gamer](https://pcgamer.com/workers-and-resources-is-the-best-soviet-themed-city-builder-ive-ever-seen) |
| Factorio, Satisfactory | Factorio 2.0 per-surface and global statistics, a storage graph that shows a risk before it happens, totals that count hidden multipliers (FFF 408); Rate Calculator mod, 458K downloads | Satisfactory has no factory overview: more than 15 community planners, Sankey views and save analysers fill the gap | [FFF 408](https://cf-www.factorio.com/blog/post/fff-408), [Rate Calculator](https://mods.factorio.com/mod/RateCalculator), [Satisfactory tools](https://satisfactory.wiki.gg/wiki/Community_tools) |
| Democracy 4 | Hovering a policy draws lines to every factor it touches, speed showing strength; monitoring before, during and after a decision | The designer: "all the information is kinda there, but people still don't understand" swings in outcomes, a UI problem | [Gamewatcher](https://www.gamewatcher.com/democracy-4/review), [Cliffski](https://www.positech.co.uk/cliffsblog/category/democracy-4/page/4) |
| Offworld Trading Company | One price per good that every transaction moves | Steep start | [designer notes](https://www.designer-notes.com/otc-designer-notes-2-free-markets/) |
| Essays | Sylvester: a simulation's value is the mental model it projects; what the player cannot perceive is wasted; dense "hairballs" bury cause and effect. Fischer: open rules, expert UI modes | | [Simulation Dream](https://gamedeveloper.com/design/the-simulation-dream), [Transparency](https://gamedeveloper.com/design/game-design-principle-transparency) |

Not found or unverified: a Paradox GDC talk on information design; player reception of Anno's
statistics screen; primary sources on Workers & Resources' statistics screens; Capitalism Lab
evidence beyond the developer's testimonials.

## What the spec already covers

Spec 20 and the P3 workbench already hold the two answers players ask for most: an explainer
that decomposes any number into its causes (20.2, W4 Why panel, ADR 0049) and a branch manager
that compares histories (W1 to W3). Terms in tooltips and the Pedia panel (ADR 0158) are the
glossary. The simulation runs ahead of presentation on its own threads (ADR 0208), which avoids
Victoria 3's render-bound slowdown. The evidence supports keeping all of them in 1.0.

## Recommendations

Each is a gap against spec 20 and `specs/app/SPEC.md`; each needs spec text before code.

1. **Nested tooltips with a lock and a depth cap** (#899). A value's tooltip opens its
   explainer terms and Pedia terms, which open their own; lock by key as well as hover; at most
   three levels; keyboard reachable. Evidence: Victoria 3 DD 29, CK3, EU4.
2. **Goods balance view** (#900). Per good and region: production, consumption, net, capacity
   against actual, imports and exports, exact values (no rounding), with a flow (Sankey) view;
   the same at world, region, country, province and enterprise level. Evidence: Anno, Factorio
   FFF 408 and Rate Calculator, Satisfactory's 15 outside planners.
3. **Comparison adds the first divergence and its drivers** (#901). W2 and W3 show the first
   tick where two branches differ by more than tolerance and the W4 channel split of the
   difference. An edit preview is a short labelled fork, never a formula. Evidence: Democracy 4
   before and after tracking; Victoria 3 previews, which are designer heuristics.
4. **Watch conditions, not alerts** (#902). The user sets a condition on a series (a price above
   a level, a stock below zero); the run pauses or flags when it holds. No designer-written
   warning, since a warning implies an objective (no railroading, ADRs 0241, 0242). Evidence:
   Victoria 3's notification cut and auto-pause.
5. **No headline score; starter views** (#902). The default dashboard shows output beside
   distribution and welfare series, never one featured line; curated starter views (country,
   goods market) open into the full data. Evidence: "line goes up"; Workers & Resources' first
   two hours.
6. **Sortable tables and exports** (#900). Every table sorts and groups; every series exports
   (W6). Evidence: Victoria 3 DD 61 and the 1.2 trade lists.

Rejected for Ceteris, by the same evidence: price caps and single buy-sell prices that trade
realism for legibility (Victoria 3, Offworld); rebalancing an emergent result for play; pop
merging or any aggregation that changes results to buy speed (an RFC'd model change only).
Victoria 3's recovery through autonomous trade favours agents with inspectable reasons over
manual levers, which is the Ceteris design already.
