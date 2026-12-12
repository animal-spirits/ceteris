# User-facing text of the app (ADR 0220). Slint markup reads these through the generated
# `Strings` global; an id here is a property, or a function when the message has variables.

## Window and menus

app-name = Ceteris Paribus
window-document = { $document } - Ceteris Paribus
menu-ceteris = Ceteris
menu-about = About Ceteris Paribus
menu-credits = Credits
menu-file = File
menu-new = New
menu-open = Open…
menu-save = Save
menu-save-as = Save As…
menu-resimulate = Re-simulate on This Build…
menu-view = View
menu-branches = Branches
menu-pedia = Pedia
menu-ui-scale = UI scale { $percent }%
menu-high-contrast = High Contrast
menu-reduce-motion = Reduce Motion
menu-reduce-transparency = Reduce Transparency

## Shared

close = Close
dismiss = Dismiss
credits = Credits
pair = { $first }, { $second }

## About and Credits

about-tagline = Deterministic, forkable world simulator from 1 January 2000.
about-version = Version { $version }
about-licences = Code: { $licence }. Data: each source keeps its own licence (Credits). Third-party software: THIRD-PARTY-NOTICES.txt beside the app.

## Why

why = Why
why-explain = Explain this difference

## Equilibrium comparison

comparison = Equilibrium model
comparison-run = Compare this branch

## Branches

branches = Branches
branch-none = no branch session
branch-at-tick = { $branch } at tick { $tick }
branch-field-hint = id or tick; Enter sends a registry line
branch-field = Branch command
branch-fork = Fork here
branch-seek = Seek
branch-edit = Edit
branch-run-to = Run to
edit-log = Edit log
edit-log-empty = no edits on this branch

## Map layers and legends

map = Map
map-of = Map: { $layer }
layer-political = Political
layer-terrain = Terrain
layer-resources = Resources
layer-freight = Freight cost
layer-counties = Counties
measure-price = Price
measure-output = Output
measure-net-exports = Net exports
measure-wage = Wage
measure-unemployment = Unemployment
measure-difference = Difference
good-agriculture = Agriculture
good-oil-gas = Oil and gas
good-mining = Mining
good-food = Food
good-light-manufacturing = Light mfg
good-chemicals = Chemicals
good-machinery = Machinery
good-utilities = Utilities
good-construction = Construction
good-services = Services
mineral-all = all groups
mineral-precious = precious
mineral-base = base
mineral-ferrous = ferrous
mineral-energy = energy
mineral-industrial = industrial

## Clock

clock-play = Play
clock-pause = Pause
clock-step = Step
clock-tick = tick { $tick }
clock-sim-bound = sim-bound

## Halt

halt-no-bundle = No bundle was written.
halt-bundle = Repro bundle: { $folder }
halt-open-folder = Open bundle folder
halt-report = Report a problem

## Setup

setup-title = Ceteris Paribus: setup
setup-heading = Setting up Ceteris Paribus
setup-optional = { $licence }, optional upgrade
setup-open-page = Open page
setup-manual = Files downloaded by hand: type or paste the file's path and press Enter. It is accepted when it matches the expected checksum.
setup-path = Path of a downloaded file
setup-build = Build the pack

## Branch caches

caches-delete = Delete
caches-keep = Keep
thin-apply = Thin
thin-later = Not now
