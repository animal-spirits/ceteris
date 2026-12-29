# Text the app formats in Rust (ADR 0220): status lines, errors, notes, legends and
# inspector rows, through `ceteris_app::strings::tr`. Ids are prefixed by the module that uses them.

## Shared

yes = yes
no = no
unit-km2 = { $value } km²
unit-m = { $value } m
unit-usd-per-t = { $value } USD/t
unit-days = { $value } days
not-a-number = n/a
size-b = { $value } B
size-kb = { $value } kB
size-mb = { $value } MB
size-gb = { $value } GB
percent = { $value }%

## Inspector

inspect-economy = Economy, tick { $tick } ({ $date })
inspect-markets = Markets: price, stock, supply, orders
inspect-enterprises = Enterprises: employment, output, profit
inspect-pops = Pops: labour force, employed, income
inspect-edu-below-secondary = Below secondary
inspect-edu-secondary = Secondary
inspect-edu-tertiary = Tertiary
inspect-edu-other = Other
inspect-wage = Wage
inspect-province-id = Province ID
inspect-country = Country (2000)
inspect-sovereign = Sovereign
inspect-area = Area
inspect-elevation = Mean elevation
inspect-tri = Ruggedness (TRI)
inspect-terrain = Terrain
inspect-coastal = Coastal
inspect-ports = Ports
inspect-airports = Airports
inspect-rail = Rail border crossing
inspect-dev-slice = Development slice
inspect-sites = Sites, { $group }
inspect-unnamed = unnamed
inspect-county = County
inspect-county-level = County level
inspect-county-area = County area
inspect-county-elevation = County elevation
inspect-county-tri = County TRI
inspect-origin = Origin
inspect-freight = Freight cost
inspect-transit = Transit time
inspect-disputed = Disputed area
inspect-disputed-kind = Kind
inspect-disputed-held = Held by (2000)
inspect-disputed-claimed = Claimed by
inspect-source = Source
inspect-disputed-source = Natural Earth disputed areas 5.1.2, 2000 situation
inspect-pedia = Pedia
describe-disputed = { $place }; disputed area: { $name }

## Map modes and legends

range-to = { $low } to { $high }
range-plus = { $low }+
legend-range = { $range } { $unit }
legend-sites = { $range } { $one ->
        [yes] site
       *[no] sites
    }
legend-side = { $side } { $range } { $unit }
legend-under = { $side } under { $value } { $unit }
legend-in = in
legend-out = out
unit-usd-t = USD/t
unit-world-index = x world index
unit-per-month = per month
unit-per-labour-unit = per labour unit
unit-percent = %
mode-loading = The economy is loading
mode-political = Countries, 1 January 2000
mode-political-note = Colours only separate neighbours; click a province for its country.
mode-terrain = Terrain
mode-terrain-note = From ETOPO 2022 elevation and ruggedness (TRI).
mode-resources = Mineral sites, { $group }
mode-resources-all = all groups
mode-resources-none = none recorded
mode-resources-note = USGS MRDS producing and past-producing sites; about 89% are in the United States.
mode-cost = Freight cost per tonne
mode-cost-origin = Click a province to set the origin.
mode-cost-from = Freight cost per tonne from origin
mode-cost-note = Least-cost path over road, rail, sea and air; 2000 USD, prior parameters (P04).
mode-at-tick = tick { $tick }
mode-price = Price of { $good }
mode-output = Output of { $good }
mode-net-exports = Net exports of { $good }
mode-net-exports-local = A local good: it does not ship between provinces.
mode-wage = Wage
mode-unemployment = Unemployment
mode-price-note = Buyer price over the world price index, { $at }.
mode-output-note = At the province's market price, numeraire per month, { $at }.
mode-net-exports-note = Sales of the province's market less its buyers' purchases, numeraire per month, { $at }.
mode-wage-note = Numeraire per effective labour unit and month, { $at }.
mode-unemployment-note = Share of the labour force not employed, { $at }.

## Credits

credits-pack = The { $count } sources your data pack is built from.
credits-unlisted = { $error }. Listing every source a pack can use.
credits-no-manifest = No data pack manifest found. Listing every source a pack can use.

## Difference maps and effects

diff-no-change = no change
diff-note = Branch minus baseline. Hatched: under { $percent }% of members agree on the sign.
effects-no-values = this map mode has no values
effects-no-seeds = the scenario has no seeds
effects-minus = { $branch } minus { $baseline }
effects-mean = Mean difference
effects-interval = { $percent }% interval
effects-agree = Members agreeing on the sign
effects-share = { $percent }% of { $members }

## Fan charts

fan-above = { $place }: { $branch } above { $baseline } by { $gap } { $unit }
fan-below = { $place }: { $branch } below { $baseline } by { $gap } { $unit }
fan-level = { $place }: { $branch } level with { $baseline }
fan-source = { $branch } and { $baseline }, { $members } members each, to { $date }
fan-caption = { $series }, { $unit }; lines median, bands 5th to 95th percentile
fan-clear = { $branch } minus { $baseline }: the band ends clear of zero
fan-across = { $branch } minus { $baseline }: the band ends across zero
fan-paired-caption = { $series }, { $unit }; line mean, band 5th to 95th percentile of paired members
fan-difference = difference
fan-zero = zero

## Pedia

pedia = Pedia
pedia-index = Terms of the app, each with its page.
pedia-source = Source: { $file } at { $commit }
pedia-tip = { $id }: { $title }. F1 opens the pedia.

## Setup

setup-ready = ready
setup-resumes = resumes at { $size }
setup-wrong-manual = wrong file, replace it
setup-wrong = checksum mismatch, fetched again
setup-status-manual = download by hand
setup-waiting = waiting
setup-disk = Needs { $need }; { $free } free.
setup-disk-short = Needs { $need } but only { $free } is free. Free some space to continue.
setup-not-a-file = { $file } is not a regular file
setup-too-large = { $file } is larger than any file still expected
setup-unexpected = Not one of the expected files (got { $got }). Still expected:{ $expected }
setup-rebuild = The pack on disk predates this version. It will be rebuilt from the cached sources, with no new download, in about { $minutes } min.

## Why panel

why-prices = prices
why-wages = wages
why-trade-shares = trade shares
why-direct = direct
why-no-value = { $title } has no value in this province
why-line = { $channel } { $share } ({ $low } to { $high })

## Freight

freight-unavailable = freight cost unavailable: { $error }
freight-mismatch = freight cost unavailable: the pack's provinces.arrow and web/provinces.json differ; rebuild the pack

## Window: status, errors and dialogs

economy-not-loaded = the economy did not load: { $error }
pack-year-out-of-range = { $pack }: year { $year } out of range
economy-loading = loading the economy
scenario-no-seed = the scenario has no seed
scenario-no-branch = the scenario has no branch
scenario-wrong-year = the scenario starts in { $start } but the pack's origin is { $pack }; a scenario runs only from its pack's year
scenario-untitled = an untitled scenario
scenario-last-failed = the last scenario did not open: { $error }
scenario-filter = Ceteris scenario
scenario-file-stem = scenario
autosave-restored = Restored unsaved changes to { $name } from the autosave. Save to keep them.
autosave-unreadable = the autosave could not be read: { $error }
autosave-error = autosave: { $error }
autosave-off = autosave is off: { $error }
settings-error = settings: { $error }
settings-off = settings are not saved this session: { $error }
dialog-save = Save
dialog-dont-save = Don't Save
dialog-cancel = Cancel
dialog-unsaved = Unsaved changes
dialog-unsaved-question = Save the changes to { $name }? Unsaved changes are lost.
resimulate-same-build = This scenario was made with this build; it runs as it is.
resimulate-new-file = Re-simulating writes a new file and never changes the original.
diff-title = { $series }, { $pair }
diff-run-note = { $note } Tick { $tick }, { $members } members.
diff-running = Running { $members } members of both branches to tick { $tick }.
diff-failed = The difference map could not run: { $error }
branch-row-fork = fork t{ $tick }, { $edits } edits
branch-row-root = root, { $edits } edits
why-still = The branch does not move { $series } here.
why-note = { $series } at { $date }: { $total } { $unit }, split over the channels by Shapley value; { $members } members, { $percent }% intervals.
why-running = Rerunning { $members } members with each channel shut in turn.
why-failed = The channels could not be split: { $error }
comparison-settled = Graded at { $date }, once every outcome had settled; ten-year mark { $ten }. { $members } members.
comparison-unsettled = No settled horizon: graded at { $date }, the last checkpoint, with outcomes still moving; ten-year mark { $ten }. { $members } members.
comparison-running = Running { $members } members of both branches to each checkpoint and solving the equilibrium model there.
comparison-failed = The equilibrium comparison could not run: { $error }
comparison-agrees = Agrees
comparison-flagged = Flagged
comparison-ten-agrees = Ten years: agrees
comparison-ten-flagged = Ten years: flagged
comparison-ten-adjusting = Ten years: still adjusting
comparison-importer-output = Importer output
comparison-exporter-output = Exporter output
comparison-flow = Exporter to importer trade
comparison-importer-price = Importer price of the good
comparison-mean-wage = Mean wage
halt-bundle-failed = could not write the repro bundle: { $error }
halt-title = Run halted at tick { $tick }: { $kind }
counties-missing = counties not found, rebuild the pack: { $error }
provinces-mismatch = { $folder }: { $features } fill features, { $provinces } provinces and { $countries } country entries do not match, rebuild the pack
disputed-missing = disputed areas not found, rebuild the pack: { $error }

## Files

document-untitled = Untitled
file-no-name = not a file name
file-none-open = no scenario is open

## Branch caches (#796)

caches-offer = Branch caches from { $one ->
        [yes] another build
       *[no] { $count } other builds
    } use { $size }. Each can be recomputed from its scenario.
caches-deleted = Deleted, { $size } freed.
caches-over-budget = This build's branch cache holds { $size } of its { $budget } budget.

## Thinning the branch store (ADR 0212, #838)

thin-offer = The branch store holds { $size }, over its { $budget } budget. Snapshots of { $branches } every { $early } months for their first 25 years and every { $late } after would free { $frees }.
thin-unused = The branch store holds { $size }, over its { $budget } budget. Deleting snapshots left by earlier runs, which no branch uses now, would free { $frees }.
thin-unused-too = That includes { $unused } of snapshots left by earlier runs, which no branch uses now.
thin-short = The store would still be over its budget.
thin-nothing = The branch store holds { $size }, over its { $budget } budget, and only the branch on show has snapshots to thin.
thin-done = Thinned, { $size } freed.
