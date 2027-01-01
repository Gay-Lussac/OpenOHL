# Distance between conductors

*Built, in active development (not approved yet).* Two windows of
OHL-Design opened from the **Checks** menu when a **check plugin** that
runs them is in use: **Distance between conductors…** (in the span, in
still air or in any weather case) and **Distance between conductors under
unequal wind…**. This page explains both for a line designer: what they
answer, what OpenOHL measures and how, every setting and what is on the
safe side. The measuring in detail, with its sources:
[theory › Distance between conductors](../theory/distance-between-conductors.md); the code:
[Distance between conductors: the core's part](../development/phase-distance-check.md).

## What it answers

**Do two conductors of the line come closer to each other than the
design code allows?** A design code may require a distance between two
conductors that depends on where along the span one looks — on the local
sag, the suspension strings, the angle of the line joining them, the
voltages — or a fixed distance while the wind blows them unequally. The
work is shared:

- **OpenOHL measures** the conductors: which pairs there are, where along
  the span, the distance d between them, the angle β, the local sag f,
  the string length l_k, the sag between phase spacers, the swing under
  unequal wind. This page explains that part.
- **The plugin gives the required distance z** at each place, from its
  rule and its values. OpenOHL has **no rule of its own** for these two
  checks: without a plugin that runs them the windows are not in the
  menu. The plugin's own page — the button **the plugin's rule ↗** in the
  window, shown when the plugin ships one — explains its rule, its values
  and where they come from.

Per pair the result is the worst place (the smallest margin d − z) and,
in the span, the length of conductor below z.

![What OpenOHL measures: the pairs, the stations, d and β, the local sag and the string length, the swing under unequal wind, and the distance z the plugin gives](../images/check-windows/distance-between-conductors-step-by-step.svg)

*Left to right, top to bottom: the steps below. The plugin answers
step 6.*

![The Distance between conductors window, Setup tab, on the example line with an invented test plugin: 1 What it checks with how it is measured and the plugin's rule, 2 Scope with Weather cases 1 of 5, Wires by, Circuits and Routes, 3 Rules with the plugin's values (an invented distance z of 3 m), 4 Model folded, and the footer with Run and Use local conditions](../images/clearances/distance-between-conductors-setup.png)

*The window in the span (Setup tab), run by an invented test plugin.*

## Which plugin

File › Plugins › Plugin manager lists the plugins; a check plugin in use
adds its checks to the Checks menu, in the submenu it names (e.g. the
design code's name). Its values file (the distances, factors and tables
its rule reads) ships with it and is shown in the window, locked;
[Design codes](design-codes.md) explains the plugins of a project. A
check plugin answers through OpenOHL's `check` interface
([Writing plugins](../development/plugins.md#check-plugins)); nothing of
its rule is built into OpenOHL.

## In the span: how it is measured, step by step

### 1. The weather cases and the wires solved

Each weather case ticked is checked **on its own**: both conductors of a
pair always from the same case. The line is solved in the case as in the
rest of OHL-Design (each section by its own calculation, or as **Wires
by** says), with the structures' local wind and wire ice when **Use local
conditions** is ticked. A section that cannot be solved is named in the
notes and not checked.

### 2. The pairs

Every two conductors **hanging between the same two structures** — of
the circuits in the scope — are a pair. A bundle is measured by its
subconductors: each station of one to the nearest subconductor of the
other. Not paired, because they cannot flash over to each other:

- a jumper with anything;
- two earth wires;
- two conductors of the same circuit and phase (one potential);
- two conductors sharing a clamp.

With **Nearby spans** ticked, conductors **not** between the same two
structures — another line's span, the next span — are paired too where
they come within the maximum distance of each other (20 m by default),
and measured only where closer than that.

### 3. The stations along the span

On the first conductor of a pair, a **station** P every Δs of its length
(0.1 m by default), its two ends included; then the same on the second
conductor against the first, so a short and a long conductor are both
covered.

![Left, two conductors of one span from the side: stations every Δs along the first, the closest point of the other found continuously, d at each station and the true minimum between two stations at most Δs/2 lower; right, under unequal wind: the cut across the span, one conductor at a wind p and the other at a share of it, the closest approach d](../images/clearances/stations-levels.svg)

*The stations, and the levels under unequal wind. Between two stations the
true distance is at most Δs/2 smaller than the smallest measured
([theory › Stations and the distance d](../theory/distance-between-conductors.md#stations-and-the-distance-d)).*

### 4. d and β at each station

At each station P, OpenOHL searches the **closest point Q** of the other
conductor (in 3D, continuously along it, not at its stations):

- **d** = |PQ|, the distance between the two conductors' **axes**, less
  the small error bound of the wires as computed (a few millimetres): d is
  never above the true distance between the axes. The other clearance
  checks measure to the conductors' surfaces; here the codes define the
  distance between axes, and a plugin whose code means the surfaces adds
  the two radii to its z.
- **β**, the angle of PQ from the vertical, in the vertical plane through
  P and Q (not square to the span: at a large line angle a cut square to
  the span would compare points far apart along the other conductor;
  [theory](../theory/distance-between-conductors.md#the-angle-β)).

### 5. The local sag f

At P and at Q, each conductor's **local sag**: the vertical distance from
its **chord** — the straight line between its two clamps — down to the
conductor. It is 0 at the clamps and largest near mid-span. A station
within 2 m of a clamp is marked *at a clamp (f ≈ 0)* in the results: there
z is the plugin's term without the sag
([theory › The local sag f](../theory/distance-between-conductors.md#the-local-sag-f)).

### 6. The string length l_k

Each conductor's **l_k** at its point: the height that lets it swing
across the line, taken at each end of its span and **linear between the
two ends**. At an end it is found from the conductor's clamp up through
the strings holding it, each piece free to swing across adding its
length (decided 2026-12-18):

| At the end | l_k there |
|---|---|
| a suspension string alone | its length |
| two strings to one point, their legs ahead and behind (a V along the line) | its height, seen along the line |
| two strings to one point, their legs left and right (a V across the line, opening by 10° or more seen along the line) | 0 — it holds the conductor across |
| a string below a V across the line | that string's length |
| a tension string | nothing of its own; what holds its other end is followed |
| two tension strings hanging from a suspension piece (a TAK) | the suspension piece: an I-string's length, a V along the line's height, 0 on a V across; pieces in a row added |
| a post insulator, a wire clamped straight to the structure | 0 |
| **a section's first or last point** | the strings holding the conductor count as **tension strings**, whatever an import marked; a TAK there still counts its suspension piece |

Theory: [The string length l_k](../theory/distance-between-conductors.md#the-string-length-l_k).

### 7. Phase spacers: the sag between them

When **phase spacers** join the two conductors in the span, each spacer
is taken as an attachment point: each conductor's **largest sag between
its spacer clamps** (each stretch below its own chord, the span's clamps
included) is measured and given to the plugin besides the local sag. The
local sag f stays the one below the span's chord.

### 8. The required distance and the worst station

Per pair OpenOHL gives the plugin what its rule needs besides the
stations — whether both are in one electrical system, whether they hang
between the same two structures, each one's nominal voltage (none: an
earth wire), the plugin's columns of their sections (e.g. an insulation
level per circuit, set in the window), the mean conductor height of the
span, the diameters and masses, the sags between spacers — and per
station the six numbers d, β, f of each, l_k of each. The plugin returns
**z** at each station, its own numbers (shown with the worst station) and
the rule it applied.

Per pair the result keeps the **worst station** (the smallest d − z: its
two points, d, z, the measured values, the plugin's numbers, the rule)
and the **length of conductor below z** (on the conductor where it is
longest, each stretch counted once).

## Under unequal wind: how it is measured

Panel 5 of the drawing [above](#what-it-answers): the two conductors
swung by unequal wind, their closest approach d.

### 1. The wind levels

**One weather case** gives the wind (its pressure) and keeps its
temperature and ice. The line is solved at every **wind step** (50 Pa by
default) from no wind up to the case's pressure — the case's own always
included — and at the **share** of each step (60 % by default), so the
largest difference of wind is always among the levels. Still air once,
every other level with the wind **from each side**. The levels are solved
side by side on the computer's cores
([theory › Under unequal wind](../theory/distance-between-conductors.md#under-unequal-wind-the-levels-and-the-share)).

### 2. The pairs

The pairs as in the span (in still air); nearby pairs where their boxes,
over all the levels, come within the maximum distance.

### 3. The closest approach, exact

For each pair, every combination: one conductor at a level p, the other
at a level from the share of p up to p, both ways round, the wind on both
from the same side (still air with either). For each combination the
**shortest distance between the two wires' axes**, segment against
segment — **exact**, not at stations (a bundle by its subconductors).
The closest of all is kept, with the two winds and the side.

### 4. The required distance

The plugin is asked once per pair, with one station: d and β, no sag and
no string (zeros). It returns z, its own numbers and the rule.

## The window, setting by setting

Both windows have the same Setup, top to bottom; what differs is said.
The setup is kept in the project per branch and marks the results
*out of date* when changed. Each section and field explains itself in its
**(?)** or on hover. Always written in the window: what blocks **Run**,
every warning and error (the plugin not loaded, a value refused), the time
a run should take, and in the results every note.

### 1 What it checks

The question in short, with **How it is computed** folded below it:
first the plugin's explanation of its rule, then OpenOHL's measuring.
**how it is measured ↗** opens this page; **the plugin's rule ↗** opens
the plugin's own page on the check (only when the plugin ships one).

### 2 Scope

| Setting | Default | What changes in the result | Time | Theory |
|---|---|---|---|---|
| **Weather cases** (in the span) — *n of m*, a tick menu | the still-air cases at 10 °C | each case ticked checked on its own; more cases, more rows | one solve and one measuring of the line per case | [Sources](../theory/distance-between-conductors.md#sources) |
| **Weather case** (under unequal wind) — one | the plugin's suggested case when the project has it, else the windiest | the wind the steps go up to, its temperature and ice | the number of wind levels (below) | [Under unequal wind](../theory/distance-between-conductors.md#under-unequal-wind-the-levels-and-the-share) |
| **Wires by** | each section's own calculation | every wire solved in that condition and by that method (e.g. the final sag after creep) | finite elements slower than ruling span | [Clearances › The weather cases and the solve](../theory/clearances.md#the-weather-cases-and-the-solve) |
| **Circuits** | every circuit | only pairs whose two conductors are in circuits ticked; none: Run greyed | fewer pairs | — |
| **Routes** and **alignments** | the whole line; with routes ticked in Versions › Working on…, those routes | only the pairs off structures on those ticked | fewer pairs; with routes worked on only they and what is near are solved | — |

With routes ticked in Versions › Working on…, the wires of the other routes
are read as targets: those at the same structures and, with **Nearby
conductors too**, every wire that can come within the **Max distance** of
one checked. The result says which routes were read and how far it looked.
**Whole line** checks every route
([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)).

### 3 Rules

The plugin's part, shown for transparency:

- **Choose a values file…**: another values file instead of the values
  used (its extension the plugin's); **Forget the file** goes back.
- **The plugin's choices** (e.g. a diagram or a class), each with its
  hover; the option the plugin gives by default until changed.
- **Circuits checked and their …** (when the plugin needs a value per
  circuit, such as an insulation level): each circuit ticked with its
  voltage and that value, chosen here for all its sections — the same
  value as the column of the Electrical circuits table. An earth wire
  circuit takes its phases' value.
- **Values used**: the values file as tables, and where it comes from
  (the plugin's, a file chosen, a saved report, or the project's copy).
  Locked; an **admin** of the project may **Edit values** (a cell at a
  time, checked by the plugin) and **Save in the project**: the project's
  copy, headed with who edited it and when, used by every run on the
  project and kept in each report. **Back to the plugin's** removes the
  copy.

None of these costs time.

### 4 Model

Folded: the defaults are sound. Each setting says its effect on hover and
in its (?); **user guide ↗** opens this section. Below them the window
always says *NOT ON THE SAFE SIDE (a simplification)*: nothing is measured
between two stations (under unequal wind: two wind steps); and, while
*Nearby spans* is off, *NOT CHECKED: pairs not between the same two
structures*.

| Setting | Unit | Default | Range | What changes in the result | Time | Theory |
|---|---|---|---|---|---|---|
| **Stations every** (in the span) | m | 0.1 | 0.1–50 | where along a conductor d is measured; the true minimum lies at most half of it below the one found (0.05 m by default) | the stations grow as 1 / Δs: half the spacing, about twice the measuring | [Stations and the distance d](../theory/distance-between-conductors.md#stations-and-the-distance-d) |
| **Wind step** (under unequal wind) | Pa | 50 | 1–1000 | the wind levels from none to the case's; smaller, more levels between which the closest approach is looked for | each level is a solve of the line; the combinations grow with the square of the levels | [Under unequal wind](../theory/distance-between-conductors.md#under-unequal-wind-the-levels-and-the-share) |
| **Other conductor's wind from** (under unequal wind) | % | 60 | 0–100 | the other conductor at this share of the first's wind up to the same; lower, more unequal swings and closer approaches | another level per step | [Under unequal wind](../theory/distance-between-conductors.md#under-unequal-wind-the-levels-and-the-share) |
| **Nearby spans** and **within** | tick, m | off; 20 | 1–200 | also pairs not between the same two structures, measured where closer than the distance; keep it above the largest z | more pairs | [Under unequal wind](../theory/distance-between-conductors.md#under-unequal-wind-the-levels-and-the-share) (NOT CHECKED) |

### The footer

- **Use local conditions**: the structures' local wind for clearances and
  wire ice put on their spans before the solve; said in the notes. Its
  hover says the effect and the time it took last.
- Before **Run**, one line says what a run will do — the sections and
  spans in the scope, in how many cases — and the time it should take
  (measured on the window's last run on this computer; before the first,
  *time measured on the first run*); greyed, **Before Run: …** says why
  (the plugin not loaded, no weather case or no circuit ticked).
- **Run** and **Stop**: the check runs in the background; Stop keeps the
  previous results. Under unequal wind the footer counts the run's two
  steps — the line solved at each wind level, then the pairs measured —
  with a bar and the time left.

On a long line (930 conductors, 5593 pairs) the measuring in the span took
about a second on all cores; under unequal wind, a case of 2400 Pa in
steps of 50 Pa (175 levels) about 100 s to solve and 47 s to measure, and
a case of 650 Pa in steps of 50 Pa (27 levels) about 15 s to solve and a
few seconds to measure.

### The results

The **Results** tab starts with the verdict: red, *✖ N pairs below z —
worst d − z …* (its spans and case), or green, *✔ Every pair at z or more*
(with no pair to compare, in the text's colour);
a click on it brings the views to the worst pair. One line below says the
plugin's code (and its choice), the pairs checked, those below z and — in
the span — the metres of conductor below z. When pairs are below z,
**Show all not met** (ticked by default) draws every one of them at once
in the 3D view while the results are shown — its two wires as the check
computed them, thin, and the line between the worst station's points in
red, labelled with d, z and the case where it is long enough on the
screen to read; unticked, only the pair clicked. Out of date, they are
dimmed. Then the table, worst first
(*Only violations* on by default; sortable; grouped by case, span or
rule):

![The Results tab after a run in the span with the invented test plugin: Save in the library, the green verdict "Every pair at z or more (4 pairs)", under it the red headings of its notes with their numbers, the line with the plugin, the pairs checked and the metres below z, Only violations unticked, then the table with the columns Case, Span, From structure, To structure, Circuit, Other span, Other structures, Other circuit, C, Voltage and d (the rest further right)](../images/clearances/distance-between-conductors-results.png)

*The Results tab in the span, Only violations unticked (an invented test
plugin and values).*

![The window under unequal wind, Setup tab: one weather case (high wind, 600 Pa), Wires by, Circuits and Routes, the plugin's values, and 4 Model open with Wind step, Other conductor's wind from 60 %, Nearby spans unticked, the NOT ON THE SAFE SIDE line and the NOT CHECKED line in red](../images/clearances/unequal-wind-setup.png)

*The window under unequal wind (Setup tab; the wind step set to 200 Pa for the picture, 50 Pa by default).*

| Column | Meaning |
|---|---|
| Case | the weather case |
| Span, Circuit; Other span, Other circuit | the two conductors (section and span; circuit and phase, or earth wire) |
| From structure, To structure | the span's first and last structure, in the line's direction |
| Other structures | the other conductor's span: its first – last structure (in the same span the same as From – To; a nearby span its own) |
| C | the kind of pair the plugin's values distinguish: within one electrical system (or towards an earth wire), or between systems |
| Voltage [kV] | the nominal voltage used |
| d [m] | the distance found (between the axes, less both wires' bounds; [theory](../theory/distance-between-conductors.md#stations-and-the-distance-d)) |
| z [m] | the distance required there (the plugin's) |
| d − z [m] | the margin; below 0 in red |
| Below [m] (in the span) | the length of conductor below z |
| f [m], l_k [m] (in the span) | each conductor's local sag and string length at the worst station ([f](../theory/distance-between-conductors.md#the-local-sag-f), [l_k](../theory/distance-between-conductors.md#the-string-length-l_k)) |
| β [°] | the angle of the line joining them from the vertical ([theory](../theory/distance-between-conductors.md#the-angle-β)) |
| k (in the span) | the plugin's own numbers at the worst station |
| C table [m] | the plugin's C as read from its values, **before** the height correction; — where the plugin does not give it (a plugin or a saved report from before 2026-12-01) |
| C [m] | the C used, **after** the plugin's height correction (e.g. a share per 1000 m of mean conductor height above a given height); below that height the same as C table |
| Mean height [m] | the span's mean conductor height above sea level, at which the height correction is taken (— in a report saved before 2026-12-01) |
| Wind [Pa], Wind from (under unequal wind) | the wind on each conductor at the closest approach, and its side |
| Rule | the plugin's rule applied |
| Note | *at a clamp (f ≈ 0)*, *nearby span* |
| vs saved | after a run again of a saved report: new, fixed, worse, better |

A click on a row selects the span, draws the pair's sections **in the
result's weather case**, and draws the line between the two points in the
3D view, labelled with d and z, on top of the pair's two conductors **as
the check computed them** — the subconductor of each the worst station is
on, labelled *circuit phase in case* (in the span) or with its wind
(under unequal wind); nothing solved again. So the line always sits on
the wires it was measured between, even when the window's *Wires by* or
*Use local conditions* made the check solve them differently from the
view, or when a saved report's case has since been renamed (said beside
it: *not among the weather cases now*). In the span the wires are kept
for the pairs a saved report keeps (below z or within 1 m of it); a pair
further above z draws its line on the sections in its case, as before.
The lines and wires go when the window closes.

![OHL-Design with the Distance between conductors window over the 3D view: the red verdict "4 pairs below z", the notes in red, Show all not met ticked, the table of the four pairs; in the 3D view the clicked pair's two conductors labelled "Example 1 L1 in everyday" and "Example 1 L2 in everyday" with the line "d 11.26 m · z 12.00 m" between them, the other pairs' wires thin in yellow](../images/clearances/distance-between-conductors-not-met.png)

*Every pair below z shown, the worst one clicked (the invented test
plugin with z set to 12 m on the synthetic line).* **Export CSV…**
writes the rows shown, **Full report (CSV)…** every pair kept with every
value (the spans' structures, the sags, the plugin's numbers — C before
and after the height correction, with the mean height —, the winds, the
points' coordinates, and last
[whether it holds](analyses.md#galloping-ellipses-ohlg)). What is not checked or not on the safe side stands in
red above the table; the other notes (sections not solved, local
conditions) are folded below it.

**Save in the library of performed checks** keeps the run under a name
([Performed checks](analyses.md#the-library-of-performed-checks)): its
parameters (the values file's text included), the pairs below z and
within 1 m of it, the counts. Opened again it shows its results and
whether the line changed since; **Run** runs it again with its
parameters, shows each pair against the saved run and asks whether to
replace it. A report saved before 2026-12-01 kept no structures, no C
before the height correction and no mean height: opened, it shows the
structures of its spans as the line has them now, and — for the other
two.

## Every setting kept

The window keeps its setup as a project setting per branch,
`app.phase_distance.<line>` (in the span) and `app.unequal_wind.<line>`
(under unequal wind), a JSON object:

| In the window | Key | Unit | Default | Meaning |
|---|---|---|---|---|
| Weather cases / Weather case | `cases` | names | the still-air cases at 10 °C / the suggested or windiest case | the cases checked (under unequal wind one) |
| Circuits | `circuits` | names | every circuit | the circuits checked (also in `scope`) |
| Circuits, Routes, alignments | `scope` | names | every circuit, the whole line | the scope |
| Wires by | `calculation` | e.g. `"max-sag-fe"` | each section's own | how every wire is solved |
| the plugin's choices | `choices` | option numbers | the plugin's defaults | the plugin's choices, in its order |
| Stations every | `spacing` | m | 0.1 | Δs |
| Nearby spans | `nearby` | true / false | false | pairs not between the same structures too |
| within | `max_distance` | m | 20 | how close a nearby pair must come |
| Wind step | `wind_step` | Pa | 50 | under unequal wind |
| Other conductor's wind from | `low_share` | share (0 … 1) | 0.6 | under unequal wind |
| Use local conditions | `local` | true / false | false | the structures' local wind and wire ice |

A values file chosen with **Choose a values file…** is used for the
session only; the project's copy of the values is kept in the project
(edited by an admin), the plugin's own ships with it.

## What is conservative and what is not

OpenOHL's side — the measuring (labels as in the [theory
manual](../theory/conventions.md#conservative-assumptions-and-simplifications);
each explained in [theory › Distance between conductors](../theory/distance-between-conductors.md)):

- **On the safe side:** d is between the axes **less** both wires' error
  bounds (a few millimetres), never above the true distance between the
  axes.
- **The value at a dead end:** at every section end the strings holding
  the conductor count as tension strings, whatever they are marked
  (tension strings hold a section's ends and do not let it swing across);
  a TAK there counts its suspension piece; at a suspension string its
  full length. Not a conservative choice: a longer l_k asks for a larger
  distance, so 0 is right only where the conductor is held across.
- **A V along or across:** its legs, seen along the line, opening by less
  than 10° swing across as one piece (its height counts), from 10° they
  hold the conductor (0).
- **Exact:** under unequal wind, the closest approach between the two
  wires at the levels measured (segment against segment).
- **NOT ON THE SAFE SIDE (a simplification), in the span:** the distance
  is measured at stations every Δs; the closest point of the other
  conductor is searched continuously, but between two stations of the
  first the true minimum may be smaller — **at most Δs/2** (0.05 m with
  the default), since the distance changes no faster than the station
  moves; z between stations is not looked at either. What makes it safe:
  a smaller Δs (the bound halves with it), or a plugin adding Δs/2 to z.
- **NOT ON THE SAFE SIDE (a simplification), under unequal wind:** the
  wind is taken at the levels only; a closest approach between two steps
  is not measured, so a closer approach between two steps can be missed.
  The share of each step is always among the levels, so the largest
  difference of wind is; what makes it safe: a smaller step.
- **The jumpers' loads estimated** (since 2026-12-28; the default): at a
  clamp hanging on strings with a jumper on it, the wires and the jumper can
  hang elsewhere than computed: in a trial up to 9 cm at suspension strings,
  a few centimetres at tension strings of tight spans, up to 79 cm at those of
  a slack span ([how much](../theory/clearances.md#the-jumpers-loads-estimated)).
  NOT ON THE SAFE SIDE: said in the results, the clamps named. Safe: *The
  jumper's own pull* ([Calculation options](calculation-options.md#jumpers-on-the-clamps)).
- **NOT ON THE SAFE SIDE, the structures rigid:** where structures give
  under the wires' pull, two wires can come nearer together, and a larger
  sag can ask for a larger z; they can also be further apart, which is not
  known. Said with every result. What makes it safe: a margin on z ([theory › The
  structures rigid, by check](../theory/clearances.md#the-structures-rigid-by-check)).
- **NOT CHECKED:** nearby pairs farther apart than the maximum distance,
  or all of them when *Nearby spans* is off — keep the distance above the
  largest z; a section that could not be solved in a case (said in the
  notes); a jumper, two earth wires, one phase's conductors, two sharing
  a clamp.
- **A model, not a measure:** l_k linear between the span's ends, and f
  below the chord between the clamps, are the quantities OpenOHL gives
  the plugin; whether a code's rule takes them so is the plugin's to say
  on its page.

The plugin's side — its rule, its values, whether it adds radii or
margins — is the plugin's: its page (**the plugin's rule ↗**) says what
in it is conservative.

## Without the window

There is no command line for these two checks yet: they run in the
desktop app with their plugin in use. A run saved in Performed checks
keeps its parameters and results in the project and can be exported as
CSV from the window. To time the check under unequal wind on a project of
your own, the benchmark `unequal_wind_benchmark`
(`crates/ohl-app/src/bench.rs`).
