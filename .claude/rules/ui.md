---
paths:
  - "app/**"
---
## UI design rules

Adopted 2026-12-07 from "LLM UI Smells" (https://gist.github.com/birep/bb865b2799d3f86d55fde62d7911afbb). Test for every visual choice: if it only exists to show that its maker knew how to make it, delete it.

1. No eyebrow labels. No small uppercase, letter-spaced or monospace labels above headings, cards or links. The heading says what the section is.
2. No internals in copy. User-facing text never names the stack, build tools, architecture, pipeline state or raw field names. Read every string as the user would.
3. No fake telemetry. No pulsing or blinking dots, and no LIVE, ACTIVE, SYNCED or "in development" badges on normal, permanent states. Show a status only when it is exceptional or differs between items; animate only work that is actually in flight.
4. No default palettes. No indigo or violet primaries, diagonal gradients, glows or blurred gradient blobs. A neutral palette with one deliberate accent, flat fills.
5. No card furniture. No notched or tabbed cards, no cards inside cards, no grids of identical bordered boxes. Separate content with space, rules and type hierarchy; give the main content the most room.
6. No emoji in headings, navigation, buttons or bullets. Use an icon only where it adds clarity, from one consistent single-weight set.
7. Literal copy. No Elevate, Supercharge, Unleash, Streamline, Empower, Seamless, Next-gen or slogans. Say what the thing does. A hint never repeats its button.
8. No stock "tasteful" look. Don't reach for a cream background, an editorial serif paired with a mono, terracotta, clay or sage accents, or decorative `//`. Fit the design to the medium and the domain; where a brand-kit choice resembles this look, the domain must motivate it.

Before merging a UI change, check it against these eight rules and say in the PR body that you did.

For the Ceteris app:
- Show a status only for exceptional simulation states (paused, diverged, failed, behind real time). A normal running simulation gets no pulse or badge.
- Numbers use tabular figures and show their units. No decorative motion in map or chart views.
