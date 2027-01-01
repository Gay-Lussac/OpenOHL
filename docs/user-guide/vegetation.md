# Vegetation and danger trees

*Built, in active development (not approved yet).* **Checks › Vegetation…**
in OHL-Design. This page explains the window for a line designer: what it
answers, how it works, every setting and every value you can set. The
calculation in detail, with its sources: [theory › Danger
trees](../theory/lidar-analysis.md#danger-trees). The window needs a
point cloud in the project (File › Import › LiDAR points) and a ground
surface for the falling trees.

## What it answers

**Which trees and bushes come too close to the wires — now, or after they
have grown until the next cut — and which trees could hit a wire if they
fell?** Every point of the point cloud's vegetation classes near the line
is measured to every wire in every position of the weather cases you
tick. A span with vegetation too close, or with a tree that could fall
into it, is listed; every such point and tree is drawn in the views.

![Vegetation: grow-in within c plus g plus b of the wire; a tree falling about the edge of its root ball within the allowance A](../images/check-windows/5-vegetation-and-danger-trees.svg)

*Grow-in: a point within c + g + b of the wire. Fall-in: a tree falling
about its root ball comes within A of the wire.*

Two questions are answered, each for every span:

- **Grow-in**: a vegetation point nearer a wire's surface than the
  required clearance **c**, plus the growth **g** until the next cut, plus
  a buffer **b**.
- **Fall-in** (danger trees): a vegetation point taken as the top of a
  tree standing on the ground below it; the tree, grown by g, falls
  towards the wire turning about the edge of its root ball. If it comes
  within the allowance **A** of a wire, it is a danger tree.

A point where the tree's base cannot be found on the ground is a
**questionable tree**: its fall is not worked out, and it is listed so
that you look at it ([below](#what-is-conservative-and-what-is-not)).

## How it works, step by step

![The check in six steps: the weather cases, the wire positions, the vegetation points, grow-in, fall-in, the results](../images/check-windows/9-vegetation-check-step-by-step.svg)

### 1. The weather cases

You tick the weather cases in *2 Scope* (none ticked: Run is greyed). A
case gives the temperature, the ice and the wind; the line is solved in
each, each section by its own calculation unless *Wires by* says
otherwise. Typically: the hottest case (the lowest sag) and a windy case
(the wires blown towards the trees).

### 2. The wire positions

In still air a wire hangs straight down from its attachments; with wind
it swings to the side. The window always checks a case without wind as
it is and a windy case **blown to the left and to the right** at its full
pressure. On request (in *4 Model › Wire positions*):

- the **swing arc** (on by default since 2026-11-12): every position between still air
  and the two blowouts, as a band from the smallest to the largest radius,
  widened by the **band margin** (0.15 m); three solves per windy case;
- the **wind steps** (off by default): still air and every pressure from
  0 up to the case's, in steps (50 Pa), each solved exactly;
- **unbalanced ice**: the span checked carries more ice than its
  neighbours, so it sags further — only on the spans with vegetation
  within reach.

![The swing band: the wire in still air and blown to each side, the band between the smallest and the largest radius, widened by the margin](../images/theory/swing-band.svg)

*The swing band between the blowouts, widened by its margin.*

Which to choose, with measured times: [Arc or steps: speed and
quality](../theory/lidar-analysis.md#arc-or-steps-speed-and-quality).

### 3. The vegetation points

The points of the **vegetation classes** (by default those whose role is
vegetation in the project's class scheme) are read again from the point
cloud for each run, within the **search distance** of the spans (50 m,
measured in plan from each span's chord). It is widened by itself to what
the check looks at: the largest distance any wire needs at its voltage
(or the tallest tree's fall), and how far the wires hang or swing from
their chords in the positions checked (since 2026-12-25). A windy case
or a larger distance therefore reads more points. They are checked as they
are read, a million at a time (since 2026-12-29), so the memory a run takes
does not grow with the density of the survey.

### 4. Grow-in: too close now or after growth

Each point is measured to the nearest **conductor surface** (each
subconductor of a bundle) in every position of every case. Nearer than
**c + g + b**, it grows in. c can be one distance or a distance by the
voltage of each wire's system (as the clearance rules write it); g is the
growth per year times the years until the next cut, in every direction.

Where a regulation gives a **horizontal and a vertical distance** instead
of one, choose *across and up (a rectangle)* in *3 Rules* (2026-12-25):
a point nearer the conductor's surface than the horizontal distance + g +
b in plan **and** than the vertical distance + g + b in height grows in.
The growth is added sideways as much as upward, and above the wire as
below it: more than a tree gains sideways, so on the safe side
([theory](../theory/lidar-analysis.md#grow-in-by-a-rectangle)). With both
distances equal to c, every point the radial way finds is found, and the
points in the rectangle's corners besides.

![Grow-in in the Setup tab, measured across and up: a horizontal and a vertical distance, growth, buffer and the drawing of the rectangle round the wire](../images/analyses/vegetation-rectangle.png)

*Grow-in by a rectangle: the two distances each as one number or by voltage.*

### 5. Fall-in: the danger trees

A point at least the **smallest tree** height above the ground is taken
as the top of a tree whose trunk stands straight below it. Its height,
grown by g, is h. The tree turns about a hinge on the ground at the edge
of its **root ball**, k × h from the trunk, towards each wire point (the
worst direction), and sweeps a sector down to where the ground stops it.
If the sector comes within **A** of a wire's surface in any position, the
tree is a danger tree; the margin says by how much.

![In the vertical plane through the tree's base B and a wire point q: the grown tree, the hinge H at the root-ball radius, the trunk's length L, the sector it sweeps down to its resting angle, and d_fall](../images/theory/fall-in.svg)

*A tree falling about its root ball (schematic, root ball enlarged).*

The tree's base is the ground (the surface of the checks) below the
point, taken only when a ground point lies within the set distance in
plan (5 m): where the ground is only interpolated across a large gap
(under dense trees, a steep slope) its height is not trusted. A point
without a base, near enough that a tree of the tallest height could reach
a span, is **questionable**.

### 6. The results

The **Results** tab opens by itself after a run. It starts with the
verdict: red, *✖ N spans with vegetation: grow-in … points, fall-in …
points — nearest … m to c: …*, or green, *✔ No vegetation within reach*;
never green while there are questionable trees, when the run [ended
early](#a-run-ended-early), or over a note that says something was not
checked, such as where the scan ends (since 2026-12-29; before, green with
the note under it). Without one vegetation point read near the wires nothing
was compared: said in the text's colour, no pass. Then the table, one row
per span with findings (*Only violations* on; untick it to see every span
near vegetation):

| Column | Meaning |
|---|---|
| Span | the span (a click goes to it) |
| c [m] | the clearance required at the span's voltage |
| Grow-in [points] | how many points grow in (each once, whatever its positions) |
| Fall-in [points] | how many points belong to danger trees: a point high enough that a tree with its top there would reach a wire when it falls; a tree has many of them |
| Nearest [m] | the nearest vegetation point to a wire's surface |
| Across × up [m], Nearest [m] | by a rectangle, in place of the two: the horizontal × vertical distance required, and those of the point deepest in the rectangle (hover: its margin) |
| Case, position | the case and position it is nearest in (`case`, `left`, `right`, `arc`, a step, `ice …`); of several points equally near, the first by x, y, z is named |
| Fall margin [m] | the worst falling tree's margin to A (negative: it reaches by that much) |
| Case, position (fall) | its case and position |

#### A run ended early

**Stop**, or the run's time limit, keeps what is finished (since
2026-12-29). The points are gone through along the line, a piece of some
2 km at a time, and a section counts as finished only when **every point
near it has been checked**, also those another section shares. For the
finished sections the results are those of a run gone through. Of the others
nothing is shown, also not what was already found near them, and each is
**NOT CHECKED** by name:

- the verdict begins with *NOT ALL CHECKED: 2 of 5 sections NOT CHECKED*
  and is red, whatever was found;
- the first note says what ended the run, how many of the points were
  checked, and which sections are missing;
- the table by span and the one by work site have a row for each section not
  checked, and so have their CSV files and **Export points CSV…**;
- the [report](reports.md#vegetation-and-danger-trees) lists them, the files
  for maps have them as lines in a layer of their own
  (`sections_not_checked`), and the run saved in the project holds them.

Why it can be unsafe: a tree near a wire of such a section is not in the
results. Safe: run the check to its end, or on these sections alone (*2
Scope*). Isoclearance lines are not drawn for a run ended early. A run ended
before any section was finished gives no result: the previous one stays
after **Stop**; after the time limit the window says so.

#### Work sites

**by work site** above the table groups the findings into areas for the
people who cut (2026-12-25), a row each, numbered from the worst margin
on:

| Column | Meaning |
|---|---|
| Points | the vegetation points found; one found at several spans counts once |
| Grow-in, Fall-in | how many of them grow in, how many belong to danger trees |
| Worst grow-in, Worst fall-in [m] | the smallest margin of each kind (negative: too close by that much) |
| Size, Area | the length between its two points farthest apart × the width square to it, and the area inside the outline of its points; the crowns beyond them and the room to work are not counted |
| Middle x, y | the mean of its points, in the line's coordinates |
| Spans | every span its points were found at |

A click on a site brings it into the views and lists its points: each
with its span, class, place and margins; a click on a point goes there.
**Export CSV…** writes the rows shown, **Full report (CSV)…** every
finding of every site with its site's number. As a page to print, with a
cross-section at each site's worst point and the questionable trees: [Plans &
sheets › Reports](reports.md#vegetation-and-danger-trees).

The **grouping distance** (10 m) says which findings belong together:
those no farther apart than this in plan, and those joined by a chain of
such steps. A larger distance gives fewer and larger sites — along a
forest edge one site can run over many spans —, a smaller one more and
smaller; 0 takes every place alone. It only sorts the findings: none is
added, left out or changed, and changing it does not run the check again
(about 0.1 s for 100 000 findings). Of more than 5 000 findings the
choice reads **by work site (…)** until they are grouped, a moment after
the result came; the window goes on meanwhile. A run saved before the work sites has
to be run again to see them.

![The Results tab, by work site: under the verdict the notes in red, then a row per site with its points, worst margins, size, area, middle and spans, the grouping distance above; below, the questionable trees with the span each is near and why its fall-in is not checked](../images/analyses/vegetation-sites.png)

*The work sites of the same run, invented trees: 16 at a grouping distance of 10 m.*

Above the table, in red: what was **NOT CHECKED** or is **NOT ON THE SAFE
SIDE** ([always in sight](desktop-app.md#red-notes-are-always-in-sight)).
Below it: the other **notes** (the scope, the unbalanced ice's solves), the **Questionable
trees** (open, in warning colour, when there are any: the span each is
near, its class, its coordinates, its distance in plan, why it has no
base) and the **Worst points** (folded: the worst of each span). Every
grow-in point (a dot) and every danger tree (its trunk from base to top)
is drawn in the 3D view, the plan and the profile while the window is
open, in the two colours of *5 Colours in the views*; the isoclearance
lines too, when asked for. The questionable trees listed are drawn with
them, each as a **violet cross**: neither found nor cleared. At the
bottom left of each view a word in its colour says what each mark is,
and how many points of questionable trees there are when not all are drawn.

![Plan and profile with the grow-in points, the danger trees' trunks and the questionable trees as violet crosses, each with its word at the bottom left](../images/analyses/vegetation-questionable.png)

*The findings in the plan and the profile, invented trees: the violet crosses stand where the scan has no ground point under the firs.*

**for maps** (2026-12-25) writes what was found for a GIS or a phone on
site, in four layers: `vegetation_points` (every finding with its kind,
its work site, class, span and margins), `work_sites` (the middle of
each, with its counts, worst margins, size and spans),
`work_site_outlines` (a line round the points of each) and
`questionable_trees` (numbered, the nearest first, with the class and the
reason); after [a run ended early](#a-run-ended-early) also
`sections_not_checked`. **Shapefiles…** in the line's
coordinates, zipped (a text longer than its table takes, as the spans of a
long site, ends with "…"); **KML…** in WGS 84, for an earth viewer. KML is
refused, with the reason, when the project's coordinates are invented or
local (no EPSG code): the places would be wrong; the shapefiles can still
be written. Results out of date are not written: run again first.

**Export points CSV…** writes every span's counts, its worst points and
every point found (with its case and position, and a row per questionable
tree); **Export CSV…** under the table writes its rows as shown;
both give each span's **From structure** and **To structure** beside it
(its first and last structure in the line's direction; 2026-12-02, only
in the files; a grow-in or danger-tree point without a span: empty);
**Export lines (CSV)…** the isoclearance lines. **Save in Performed
checks** keeps the run under the name typed in **save as** (settings,
cases, results, every point found): reopened from Checks › Performed
checks, it says *out of date* when the line, the LiDAR points or the
ground changed since. A name already saved is not overwritten at the
first click: the window says it exists and the button reads **Replace
the saved run**; a second click replaces it.

## The window, setting by setting

The Setup tab, top to bottom. The setup is kept in the project for each
branch (project setting `app.vegetation.<line>`), read again when
the project opens; a change after a run marks the results *out of date*
where it matters. Each section and field explains itself in its **(?)**
(on hover: a short line, then the longer text) and says on hover what it
changes; only the warnings (*NOT ON THE SAFE SIDE …*, a band margin
below 0.15 m), what blocks **Run** and the solves a windy case needs stay
written under the fields. The units are in the labels.

![The Vegetation window, Setup tab: 1 What it checks, 2 Scope, 3 Rules for grow-in and fall-in, 4 Model folded, the Run footer](../images/analyses/vegetation-setup.png)

*The Setup tab on the synthetic example line with invented trees beside it, a required clearance of 6 m, measured radially.*

### 1 What it checks

The question in short, with **How it is computed** folded below it (the
method in a paragraph and the drawing of the falling tree). **user guide
↗** opens this page.

### 2 Scope

- **Circuits**, **routes** and their **alignments**, **sections**: those
  checked (all ticked: the whole line). The line is still solved whole
  (sections solved together stay together); the spans out of scope are
  left out of the check, and the scope is said in the notes. With routes
  ticked in Versions › Working on…, a scope left untouched covers those
  routes, and they alone are solved; **Whole line** covers every route
  ([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)).
- **Weather cases**: the cases solved (a tick menu that stays open:
  search, All / None / Invert), and the project's **case groups** to tick
  several at once. None ticked: Run is greyed.

Fewer circuits, sections or cases: fewer solves, a faster run.

### 3 Rules

**Preset ▾** (*Choose a preset…*): the vegetation presets of the design-code plugins turned
on. Chosen, it is previewed — every value it sets and, for each of its
weather cases, whether your case of the same weather is used or a new one
created ([A preset's weather cases](design-codes.md#a-presets-weather-cases)).
**Apply preset** puts its values in (edit them freely after), creates the
cases it needs (one change, undone by Undo) and ticks them. Only its
vegetation part is taken ([Presets per check](design-codes.md#presets-per-check)).

#### Grow-in

| Setting | Default | What changes in the result | Time |
|---|---|---|---|
| **measured** | one distance all round (radially) | *across and up (a rectangle)*: a horizontal and a vertical distance in place of c; a preset's clearance sets it back to radially | the solves stay; with the swing arc the check of the points takes 2 times as long for one windy case, 5 times for 20 (1 million points: 2 s and 73 s) |
| **horizontal distance [m]**, **vertical distance [m]** | 5 m each (the program's; set yours) | by a rectangle only: larger, more grow-in points; each one distance or by voltage, as c | larger: more points read |
| **required clearance c [m]** | 5 m (the program's; set yours from the regulation you work to) | a larger c: more grow-in points; by voltage, each wire with its own system's distance | a larger c reads more points |
| **growth per year g [m]** and **years** | 0 and 0 | the growth g × years is added to c in every direction, and to each tree's height | none |
| **buffer b [m]** | 0 m | added to c (e.g. the survey's accuracy) | none |

#### Fall-in

| Setting | Default | What changes in the result | Time |
|---|---|---|---|
| **trees falling in** | on | off: no danger tree is looked for (grow-in only) | off: faster |
| **root-ball fraction k** | 0.05 | the hinge k × h from the trunk: a larger k, the tree reaches further | none |
| **the trunk turns on through the ground** | off | off: a falling trunk rests on the ground. On: it turns on through it, as some programs count it — more trees found below a steep slope, none changed on level ground | none |
| **allowance A [m]** | 2 m | what a falling tree must keep from the wire (flashover, buffers); larger: more danger trees; one distance or by voltage like c | a larger A reads more points |
| **smallest tree [m]** | 2 m | lower points are not trees | none |
| **tallest tree [m]** | 40 m | points are searched as far as a tree this tall can reach; questionable trees within that reach. A point higher above the ground than this makes no danger tree: the result says how many there are and how high (**NOT ON THE SAFE SIDE**, since 2026-12-24): set it above the highest tree of the area | a taller tree reads more points |
| **tree base to a ground point within [m]** | ticked, 5 m | the base is taken from the ground only with a ground point this near in plan; else the point is questionable. Unticked: every interpolated ground trusted | none |

### 4 Model (folded)

#### Wire positions

| Setting | Default | What changes in the result | Time |
|---|---|---|---|
| **swing arc** | on (since 2026-11-12) | every position between still air and the blowouts is checked: more findings, never fewer. **Off, with no wind steps: the positions between still air and the full blowouts are not checked** ([below](#what-is-conservative-and-what-is-not)) | 3 solves per windy case; the window says the solves |
| **band margin [m]** | 0.15 m | every distance to the swing band taken this much smaller (conservative); below 0.15 m the window warns: less safe | none |
| **jumper band margin** | greyed | this check leaves the jumpers out | — |
| **wind stepped** | off | still air and every pressure up to the case's solved exactly, from the sides chosen (the full pressure from both sides in any case); between two steps nothing | one solve per step and side: the window says how many and suggests the arc above 40 |
| **step [Pa]** | 50 Pa | a smaller step finds the wire nearer its worst place between steps | more steps, more solves |
| **from** | both sides | the sides the stepped wind blows from | half the steps' solves |
| **Wires by** | each section's own calculation | every wire solved by the calculation chosen (initial, after creep, after load, max sag; ruling span or finite elements) | finite elements are slower |
| **unbalanced ice** | off | the span checked solved in a weather case of its own with more ice than its neighbours: *the case's ice on the span* (the neighbours without), *more radial ice [mm]*, *more ice load per wire [N/m]*, *a load at mid-span [N]* (the whole bundle's); it sags further | one solve per span near vegetation, per case and side; the notes say how many |

#### Search

| Setting | Default | What changes in the result | Time |
|---|---|---|---|
| **classes** | by role: vegetation | the LiDAR classes checked as vegetation (a tick menu of the project's class scheme; *By role* goes back) | more classes, more points |
| **search distance ± [m]** | 50 m | the half width of the corridor read around the spans' chords (and over which the isoclearance lines are drawn); widened by itself to what the check looks at: the largest distance at the wires' voltages, the tallest tree, the wires' swing | a wider corridor reads more points |
| **points kept per span** | 10 | how many worst points per span the *Worst points* list keeps; every point found is still counted, listed in the CSV and drawn | none |
| **isoclearance lines** | off | the ground's clearance to the nearest wire contoured **every [m]** (5) up to **hide above [m]** (40) on a **grid [m]** (1); a drawing only, the checks use the exact distances | a finer grid or a wider corridor: longer |

### 5 Colours in the views

The colours of the grow-in points and of the danger trees (click a
swatch), kept with the project's view settings. The questionable trees'
violet cross is fixed, so that it is not taken for a finding. All are
drawn while the window is open; closing it takes them off the views,
reopening it (or a saved run) draws them again. Each is a layer of its
own in View › Layers (*Results*): *Vegetation: grow-in*, *Vegetation:
danger trees*, *Vegetation: questionable trees*.

### The footer

- **Use local conditions**: the line with its structures' local wind,
  snow and ice factors on the spans; said in the notes.
- Before **Run**, one line says what a run will do (the sections and
  cases, and about how many vegetation points lie along them: whole stored
  squares of 64 m, so a few more than are checked) and the time
  estimated from the last run on this computer since the program started.
  Before a first run there is none: it is estimated once the first points
  are checked. What blocks Run is said instead: no point cloud, no vegetation class,
  no weather case ticked, no circuit in scope.
- **Run** and **Stop**: the check runs in the background and says how many
  points it has checked and about how long it still takes, estimated from
  the points checked so far. The points may take three times the time
  estimated, at least an hour (settled once a tenth of them is checked):
  longer than that, and it ends by itself. **Stop** and the limit keep the
  sections finished ([a run ended early](#a-run-ended-early)).

![The Vegetation window, Results tab after a run: the verdict, the red headings of its notes with their numbers, the files for maps, the table by span and, below, the questionable trees](../images/analyses/vegetation-results.png)

*The Results tab after a run on the synthetic example line with invented trees, a required clearance of 6 m; there is no ground point under some of the firs of S1 span 2: questionable trees.*

## Every value you can set

The window keeps its setup in the project (`app.vegetation.<line>`, the
`settings` below with `scope` and `local`) and with every saved run. The
command line `ohl lidar vegetation` takes the same values as options.

| In the window | Kept as | Command line | Unit | Default | Meaning |
|---|---|---|---|---|---|
| Weather cases | `cases` | `--case`, `--weather` | names | the case shown | the cases solved |
| Circuits, routes, sections | `scope` | — | — | the whole line | the wires checked |
| classes | `classes` | `--classes`, `--role` | class numbers | by role `vegetation` | the points checked as vegetation |
| required clearance c | `clearance` | `--clearance` | m | 5 | one distance, `{ by_voltage = [[220, "7 m"], …] }` or `{ base = …, per_kv = …, above_kv = … }` |
| measured across and up | `clearance_across`, `clearance_up` (only when chosen) | `--clearance-across`, `--clearance-up` (both, in place of `--clearance`) | m | off; 5, 5 | the rectangle's horizontal and vertical distance, each as c |
| growth per year g | `growth_per_year` | `--growth` | m | 0 | growth each year |
| years | `years` | `--years` | years | 0 | until the next cut |
| buffer b | `buffer` | `--buffer` | m | 0 | added to c |
| trees falling in | `fall_in` | `--fall-in` | — | on (command line: off) | look for danger trees |
| root-ball fraction k | `root_ball` | `--root-ball` | share of h | 0.05 | the hinge's distance from the trunk |
| the trunk turns on through the ground | `fall_through_ground` | `--fall-through-ground` | — | off | the trunk not stopped by the ground |
| allowance A | `fall_allowance` | `--fall-allowance` | m | 2 | as c: one distance or by voltage |
| smallest tree | `min_tree_height` | — | m | 2 | lower points are not trees |
| tallest tree | `max_tree_height` | `--max-tree-height` | m | 40 | the reach searched |
| tree base to a ground point within | `max_base_ground_distance` | `--max-base-ground-distance` | m | 5 (none: no limit; `inf`) | a base only with a ground point this near |
| search distance | `search_distance` | `--corridor` | m | 50 | half width of the corridor read, at least what the check looks at |
| swing arc | `swing_arc` | `--swing-arc` | — | on in the window (a setting saved without it: off); off on the command line | the positions between the blowouts |
| band margin | `band_margin` | `--band-margin` | m | 0.15 | the band widened |
| band level every | `band_spacing` (at first `band_levels`, a count) | `--band-spacing` | Pa | 200 (0: none) | the band's intermediate solved pressures, at most this far apart |
| wind stepped, step | `wind_steps`, `wind_step` | `--wind-step` | Pa | off, 50 | still air and every pressure by the step |
| from | `wind_sides` | `--wind-sides` | `both`, `left`, `right` | both | the stepped wind's sides |
| unbalanced ice | `unbalanced_ice`, `unbalanced_ice_value` | `--unbalanced-ice` | `case`; mm; N/m; N (command line: `thickness=` in m) | off, 5 | see [Wire positions](#wire-positions) |
| points kept per span | `keep` | — (10) | points | 10 | the worst points listed |
| isoclearance lines | `isoclearance`: `interval`, `max_level`, `spacing` | `--isoclearance FILE`, `--iso-interval`, `--iso-max`, `--iso-spacing` | m | off; 5, 40, 1 | the contours of the ground's clearance |
| grouping distance (Results, *by work site*) | `site_distance` (only when changed) | `--site-distance` with `--sites FILE`, `--site-points FILE` | m | 10 | findings this near in plan are one work site |
| Wires by | `calculation` | — | e.g. `"max-sag-fe"` | each section's own | how the wires are solved |
| Use local conditions | `local` | — | — | off | the local wind, snow and ice factors |
| — (kept, unused) | `jumper_band_margin` | — | m | 0 | the jumpers are not checked here |

A design-code preset sets any of: the classes, c, A, the falling trunk,
g, years, b, k, the smallest and tallest tree, the base's ground point,
the search distance, the swing arc and the wind (steps, sides, band
margin), and names its weather cases.

## What is conservative and what is not

On the safe side (theory, [Danger trees](../theory/lidar-analysis.md#danger-trees)):

- every distance is to the conductor's surface, each subconductor;
- the growth is added in every direction, and to each tree's height; by
  a rectangle in full sideways and upward, below and above the wire;
- a tree falls straight towards each wire point, the worst direction for
  every point;
- falling uphill, the ground's angle is seen from the base (a larger
  sector);
- on the swing band, every radius and angle between still air and the
  blowouts, widened by the band margin of 0.15 m — with a band level
  every 200 Pa (the default) the wire between them lies at most 0.063 m outside the
  band on a real line of 930 spans (measured with 10 Pa steps), held by
  the margin; a tree's shelter by a ridge is not
  credited on the band;
- the questionable trees' list holds every point without a base that a
  tree of the tallest height could reach from (measured in plan, never
  farther than in space);
- a span on routes of different
  [parameters](route-parameters.md#which-parameters-a-section-takes) is taken under each
  route's, and its nearest point kept: the position names whose (since 2027-01-01;
  before, the first route's alone: run the check again on such a line).

Not on the safe side, and said in the results each time it applies:

- **Band levels 0** (with the swing arc, without the wind steps): the
  band of still air and the blowouts alone; between them the wire can lie
  outside the band by more than its margin; the results say *NOT ON THE
  SAFE SIDE: the swing band without levels …*. (A span the wind pulls to or above the line between its clamps is
  also checked at its wind steps of 10 Pa, said in the results.)
- **Questionable trees**: a point without a tree base is **not checked
  for fall-in**. The results say *NOT CHECKED, NOT ON THE SAFE SIDE: N
  vegetation points …*, the verdict is red, and they are listed (at most
  10 000, the nearest first; the number is of all) and drawn as violet
  crosses. Look at them on site
  or in the point cloud, or give the ground there and run again (where the
  point cloud has ground points, the note says so: **Build from LiDAR** under
  Project › Terrain › Terrain surfaces, that surface then chosen under
  **checks**). Their grow-in is checked as every point's.
- **A run ended early**, by Stop or its time limit: the sections not
  finished are NOT CHECKED, said by name
  ([what is kept](#a-run-ended-early)).
- **A straight trunk and no crown**: a leaning tree falls further one
  way, a crown reaches beyond its trunk. Said whenever the fall-in is
  checked.
- **A voltage above a distance table's last row** takes the last row's
  distance: a warning names the spans — extend the table.
- **The jumpers' loads estimated** (since 2026-12-28; the default): at a
  clamp hanging on strings with a jumper on it, the wires and the jumper can
  hang elsewhere than computed: in a trial up to 9 cm at suspension strings,
  a few centimetres at tension strings of tight spans, up to 79 cm at those of
  a slack span ([how much](../theory/clearances.md#the-jumpers-loads-estimated)).
  NOT ON THE SAFE SIDE: said in the results, the clamps named. Safe: *The
  jumper's own pull* ([Calculation options](calculation-options.md#jumpers-on-the-clamps)).
- **The structures rigid** in the wire solve: said in every result.
- **The ground stops the falling trunk** (the default): a rule that
  ignores the ground counts more trees below a steep slope; tick *the
  trunk turns on through the ground* to count them.
- **Without the swing arc and the wind steps** (the swing arc unticked) only still
  air and the full blowouts are checked: a point nearer a wire between
  them is not found. With a windy case ticked the window says so under
  the wind, and the results' notes: *NOT ON THE SAFE SIDE: without the
  swing arc or the wind steps only still air and the full blowouts are
  checked …*. Tick the swing arc (three solves per windy case).
- **The points the scan holds**: a part of a tree the scan did not see is
  not measured, the nearest point seen is.
- **The end of the scan** (since 2026-12-26): where the point cloud has a
  place without any point (8 m by 8 m or more) nearer to a span than a
  tree can count, the results say *NOT CHECKED, NOT ON THE SAFE SIDE: the
  point cloud has places without any point nearer to N spans …*, with both
  distances for each span. The scan ends or has a hole there, or it is water: give a
  point cloud reaching that far, or look at the map
  ([how it is found, and what is not](../theory/terrain.md#where-the-scan-ends-or-has-no-points)).
- The swing arc is a rigid swing about the attachments (a simplification
  covered by the band and its margin on the example lines:
  [theory](../theory/lidar-analysis.md#arc-or-steps-speed-and-quality)).

## Without the window

`ohl lidar vegetation` runs the same check from the command line, with
the options in the table above, a table per span on the screen and
`--csv` for every span's counts and worst points (and the questionable
trees), each span's `from_structure` and `to_structure` beside it, and
the work sites, the files for maps and the report with its
cross-sections (`--sites`, `--kml`, `--shapefile`, `--report`):
[Vegetation and danger trees](analyses.md#vegetation-and-danger-trees).

Since 2026-12-28 (built, in active development, not approved yet) it ends as
the other checks do
([exit status](getting-started.md#what-a-checks-exit-status-says)): 0 with
everything checked and no tree found, 1 with a tree too near or one that could
fall onto a wire, 2 for an error, 3 with none found but not everything
checked. Not checked are: a section that did not solve, places without points
beside the wires, a cloud without a point of the vegetation classes, files of
an import gone on without, trees without a base near a span, and with
`--fall-in` every falling tree where there is no ground. Without `--fall-in`
the falling trees are not asked for and do not count. Before, it ended with 0
whatever it found, and with 1 for an error: **a script that expects 0 with
trees found, or takes 1 for a failed run, has to change.**
