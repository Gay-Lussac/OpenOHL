# Wire clearances

*Built, in active development (not approved yet).* **Checks › Wire
clearances** in OHL-Design, its results in the **Wire clearances** window.
This page explains the check for a line designer: what it answers, how it
works, every setting of the menu and the window, and every field a rule
and the rule file can hold. The calculation in detail, with its sources:
[theory › Wire to wire on the swing arc](../theory/clearances.md#wire-to-wire-on-the-swing-arc).
To the ground and to what stands around the line, the two ground
clearance windows do the same with rules typed in the window:
[Vertical clearances](vertical-clearances.md) and
[Radial clearances](radial-clearances.md).

## What it answers

**Do the wires of this line keep their distance from each other — phase
to phase, circuit to circuit, phase to earth wire, where wires cross
within the line — in every weather case and wind position your rules
name, and is that enough for the rules of your rule file?** The rules come
from a clearance rule file (`.ohlr`, the same file `ohl line --rules`
reads); each wire pair nearer than a rule allows is listed and marked in
red in the views.

The same rule file may also hold rules to the ground and to LiDAR points:
the window checks them too, at the wind positions it solves (the vertical
and radial windows check those on the swing arc as well). Rules to the
wires of **other lines** are not run here: the results list them as
skipped, and `ohl line --other-line` checks them
([Without the window](#without-the-window)) — except on an **offline
working set's file**, whose export holds the other lines near: there
they take those lines' wires, said in the window
([Checks with the export's neighbours](offline-working-set.md#checks-with-the-exports-neighbours)).

![Wire-to-wire clearance: two wires, their closest approach surface to surface, the exclusion near the ends, the pair's voltage and a weather case pair](../images/check-windows/3-wire-to-wire-clearance.svg)

*Two wires of one span: their closest approach, surface to surface; the
part near the ends left out; the pair's voltage; an iced upper wire over
a hot lower one (a case pair).*

![The Wire clearances window, Setup tab, on the example line: 1 What it checks with the buttons Vertical… and Radial…, 2 Scope with Circuits, Routes and Weather cases 5 of 5, 3 Rules with the rule file, its six rules and the first rule's fields below, and the footer with Run and after every edit; 4 Model lies below, scrolled](../images/clearances/wire-clearances-setup.png)

*The window as it opens (Setup tab), on the example line with its example
rule file (invented values).*

## How it works, step by step

![The check in six steps: the weather cases, the wind positions with one wind swinging all wires, the wire pairs, the distance surface to surface, the rule's distance at the pair's voltage, the results and red marks](../images/check-windows/9-wire-check-step-by-step.svg)

### 1. The weather cases

Each rule names the weather cases it applies in (none named: every case
of the project). **Every case some rule names is run** — not only the
case shown in the views — less those you tick out in *2 Scope*. Each case
gives the temperature, the ice and the wind pressure; the line is solved
in it as in the rest of OHL-Design, each section by its own calculation
unless the rule says otherwise (its *Calculation*).

![Left, a span in profile: the wire at a cold temperature, at its maximum temperature and with ice, lower in each; right, the cut at mid-span: the wire in still air and blown by a wind from the left, the swing angle and the swing arc](../images/clearances/clearance-cases.svg)

*The weather cases a rule names, each solved. Regulations name the cases:
EN 50341-1:2001 5.4.3, Table 5.4.3 (p. 84) gives the clearances within the
span in still air at the maximum temperature, with ice, and under wind.
How each case is solved: [theory › The weather cases and the solve](../theory/clearances.md#the-weather-cases-and-the-solve).*

### 2. The wind positions

With nothing ticked under *4 Model › Wind*, each case is checked at its
own wind pressure, with the wind from each side chosen (left, right or
both, looking ahead along the line: a wind from the left blows the wires
to the right); a case without wind once, in still air.
Two options add positions:

- the **wind steps**: still air and every pressure from 0 up to the
  case's, in steps (50 Pa), each solved exactly. One solve per step and
  side.
- the **swing arc**: in each windy case **one wind swings every wire
  together**, from still air to the full blowout, each span at its own
  angle about the line through its attachments (a heavy span swings less
  than a light one at the same pressure, as it does). The pressures are
  taken so close that no point of a wire moves more than 0.1 m between two
  of them, and the wires are checked against each other at each. Three
  solves per windy case (still air, left, right), and one per **band
  level** and side: wires solved at pressures between, at most 200 Pa
  apart, which the band of each wire also holds.
  A span the wind pulls to or above the line between its clamps (a steep
  span with the wind along it), which its band does not hold, or one
  without a band, is checked at its **wind steps** too (2026-12-14): every
  10 Pa from each side, its section and the sections within the rules'
  reach solved once more after the bands — with their jumpers when a rule
  between the wires takes jumpers — and that span checked there against
  them, the ground and the points (the findings there read "… of … Pa
  from …"). The results say how many such spans a case has; a case
  without one costs nothing more.
- a jumper with **two stable shapes in still air** (a loop that can lie
  to either side) is checked in both (2026-12-14), against every other
  wire, the ground and the points. Two such jumpers are checked in all four
  pairs of their shapes, also where the other one is another route's or
  another line's (2026-12-17; before, the other line's jumper and the mixed
  pairs were taken in the first shape alone). The wire then reads *jumper
  J1, other shape* and the case "no wind, the jumpers' other stable shape".
  In the wind it is solved from its
  shape of lowest energy; where no falling wind reaches the other shape the
  results say NOT ON THE SAFE SIDE (check its shape on site).

![Left, in plan: a wind from the left blows the wire to the right, looking ahead along the line; middle, the wind steps: the wire solved at 0, Δp, 2Δp … up to the case's pressure P, exact there and blind between; right, the swing arc: a band covering every angle between still air and the blowouts](../images/clearances/wind-choice.svg)

*The side, the wind steps and the swing arc.*

![The swing band: the wire in still air and blown to each side, the band between the smallest and the largest radius, widened by the margin](../images/theory/swing-band.svg)

*One wire's swing between still air and its blowouts. Between the wires
the window swings them together, each wire taken thicker by the band
margin and half the step.*

![Two cuts square to a span's axis: left, a band of still air and the two blowouts only, the wire at a pressure between lying outside it (not on the safe side); right, with band levels at most s Pa apart, the band from the smallest to the largest radius of all of them holds the wire, widened by the band margin m](../images/clearances/band-levels.svg)

*Why the band levels: a wire solved between still air and the full wind
can lie outside the band of three positions; with the levels the band
holds it ([theory › Wind positions](../theory/clearances.md#wind-positions)).*

Which to choose, with measured times:
[Arc or steps: speed and quality](../theory/clearances.md#arc-or-steps-speed-and-quality).

### 3. The wire pairs

A rule **between the wires of this line** (`target = "same_line"`) looks
at every pair of the line's wires — in the same span and in other spans,
the jumpers too — that the rule takes:

- **Circuits**: every pair, only pairs of the same circuit (phase to
  phase), or only pairs of different circuits (circuit to circuit, or a
  phase and an earth wire).
- **The same phase too**: wires of the same circuit and phase (the back
  and ahead spans, its jumpers) are left out unless ticked.
- **Voltages**: only the wires of these voltages (the first wire of a
  pair).
- **Wires**: the sections' spans, the jumpers, or both.

Wires that share an end point (two spans at one clamp, a jumper and the
spans it joins) are never checked against each other.

### 4. The distance between two wires

The distance is measured **surface to surface**: from axis to axis, less
both conductors' radii (iced in a case with ice) and the bounds of their
polylines; a bundle from each subconductor.

- **Radial**: the shortest distance in 3D between the two wires.
- **Vertical**: the separation where the two wires cross in plan.

![Across the line: the vertical measured straight up within the zone's width; the radial, the shortest distance in any direction](../images/theory/vertical-radial.svg)

*The two measures. Between two wires the vertical is taken where they
cross in plan; the radial in any direction.*

### 5. Case pairs and exclusion zones

- **Case pairs** (wire rules): the first wire in one weather case, the
  second in another — an iced upper wire over a lower one without ice,
  one circuit at its maximum sag and the other with its ice dropped. Each
  case at its own full wind (case pairs are not swung, not stepped). A
  pair naming a case that is not run is said in the notes.
- **Exclusion zones**, where wires come close by design: the wire within
  a horizontal distance of its ends (the clamps; *near the ends [m]*) and
  the spans ending at structures you name (*spans at*, `*` `?`
  wildcards; e.g. down-leads to cable terminations) are not checked.

![Left, two wires of one span from the side: the upper wire in the first case of a case pair (with ice, it sags more) and the lower in the second (without ice), the distance c between them smaller than in either case alone; right, the exclusion near the ends: the wire within the horizontal distance e of its clamp is not checked](../images/clearances/case-pairs.svg)

*A case pair and the exclusion near the ends
([theory › Wire to wire on the swing arc](../theory/clearances.md#wire-to-wire-on-the-swing-arc)).*

### 6. The rule's distance at the pair's voltage

The distance found is compared with the rule's distance: one distance, a
table "up to kV: distance", or a base plus an amount per kV. For a pair
of wires the voltage is the **pair's**: the higher of the two (default),
the sum of both, or the voltage actually between the two conductors from
their phase angles (two phases of one system: the system's voltage; the
same phase of two parallel systems: 0 kV). Earth wires count as 0 kV. No
distance is given for you: take it from the regulation you work to
([theory › The rule's distance](../theory/clearances.md#the-rules-distance)).

![How a clearance rule is set and read: a rule table, the three forms of a distance evaluated at the line's voltages, and how a span is checked against a rule](../images/check-windows/6-how-a-rule-is-set.svg)

*A rule's distance in its three forms, and how one span is checked.*

### 7. The results and the red marks

The **Results** tab starts with the verdict: red, *✖ N violations in 3
weather cases (12 wind positions) — worst radial 1.46 m of 4.00 m: …*, or
green, *✔ Every rule met in …*; a click on a red verdict goes to the worst.
With nothing within reach of the rules no distance was compared: said in the
text's colour, no pass (since 2026-12-29; before, green).
A rule file with rules to the ground names the ground under it, with the
NOT ON THE SAFE SIDE note of a ground built from LiDAR
([The ground in the results](terrain-surfaces.md#the-ground-in-the-results)).
Below it, in red, what else is not on the safe side
([always in sight](desktop-app.md#red-notes-are-always-in-sight)), then the
notes (folded): each rule's lowest clearance, what was skipped and why. With routes ticked in
**Versions › Working on…** (since 2026-12-10), a line first says which routes
were checked and which other routes' sections were read as targets
within the rules' reach ("Working on route main: 2 section(s) and 0
jumper(s) checked; read as targets, read-only, within the rules' reach
(*r* m): 1 section(s) of route branch …"), or that none was within reach
([Working on chosen routes](working-on.md#the-calculations)): a pair
between a checked wire and another route's is found and listed, a pair
of two of the other routes' wires is not. Then one row per rule,
measure and wire pair below its rule, the worst first:

![The Results tab after a run on the example line: the red verdict "16 violations in 5 weather cases (7 wind positions) … NOT ALL CHECKED", the ground measured to, the red headings of its notes with their numbers, first what was not checked, then what is not on the safe side, Notes folded, Only violations unticked, Search, Group by and Export CSV, the table with the columns Wire, Other wire, Rule, Measure, Required, Found, Margin and Case (Count further right)](../images/clearances/wire-clearances-results.png)

*The Results tab after a run (the example rule file, invented values),
with Only violations unticked.*

| Column | Unit | Meaning | How it is found |
|---|---|---|---|
| **Wire** | — | the span or jumper | — |
| **Other wire** | — | the other wire of the pair (`-` for the ground or a point) | [The wire pairs](#3-the-wire-pairs) |
| **Rule** | — | the rule's name | — |
| **Measure** | — | vertical or radial (a screen: the distance in plan) | [The two measures](../theory/clearances.md#the-two-measures) |
| **Required [m]** | m | the rule's distance at the wire's or pair's voltage (and altitude) | [The rule's distance](../theory/clearances.md#the-rules-distance) |
| **Found [m]** | m | the lowest over every position, to the conductor's surface; on the arc less half a step and the band margin | [Wire to wire on the swing arc](../theory/clearances.md#wire-to-wire-on-the-swing-arc) |
| **Margin [m]** | m | found less required: negative below the rule (red) | — |
| **Case** | — | the weather case and wind ("high wind, 300 of 600 Pa from the left"; on the arc "high wind, swing arc: 240 of 600 Pa from the left"), or the case pair, that governs | [Wind positions](../theory/clearances.md#wind-positions) |
| **Count** | count | how many wind positions and case pairs are below the rule | — |

**What was not checked** (since 2026-12-24) stands in red under the
verdict and as rows of the table, one per span (for rules to the ground, with the share of it that
has no ground under it) or per rule; while there is any, the verdict is
red and says **NOT ALL CHECKED**. A click on such a row goes to the
span. What can be on the list, and what to do about it:
[What was not checked](terrain.md#what-was-not-checked).

Sort by any column, group by rule, wire, measure or case, *Export CSV…*
(the file also has each span's **From structure** and **To structure**
after Wire, and **Other from structure** and **Other to structure** after
Other wire: the first and last structure in the line's direction; empty
for a jumper, the ground or a point — 2026-12-02, only in the file).
A click on a row selects the wire, draws it in the case and wind that
governs and brings the views to it. The findings are drawn in **red** in
the 3D view, the plan and the profile while the window is open.

## The window, setting by setting

### The Checks menu

**Checks › Wire clearances** (a menu that stays open while you tick):

| Entry | What it does |
|---|---|
| **Run checks** | runs the check with the rule file chosen (also the quick bar's *Check wire clearances ✔*) |
| **also after every edit** | the check runs again after each edit and change of weather case; the window keeps the tab you are on |
| **Rule file ▸** | the rule file checked, when the project keeps several |
| **Add a rule file…** | a `.ohlr` chosen on the computer, checked, then kept in the project (next to the line file; [asked first](library-editors.md#the-name-is-taken) where another rule file has that name) and chosen |
| **Show results** | opens the Wire clearances window |

`examples/starter/rules` has a rule file with invented values to learn
with. Without any rule file the window says so and offers **Add a rule
file…** and the two ground clearance windows.

Every setting of the window is kept in the rule file chosen (its
`[check]` and `[wind]` tables) as soon as the mouse is released, and a
change marks the results *out of date* (**Run again** at the top). Each
section and field explains itself in its **(?)** or on hover; only
warnings, what blocks **Run** and the solves a windy case needs stay
written under the fields.

### 1 What it checks

The question in short, with **How it is computed** folded below it (the
method in a paragraph and the drawing of the 3D distance). **To the
ground and LiDAR points: Vertical… / Radial…** open the two ground
clearance windows. **user guide ↗** opens this page.

### 2 Scope

| Setting | Default | What changes in the result | Time |
|---|---|---|---|
| **Circuits** | all ticked (also those added later) | only the wires of the circuits ticked are checked; none ticked: Run is greyed | fewer sections solved |
| **Routes** and their **alignments** | none: the whole line | only the sections with a structure on one ticked; *Versions › Working on…* narrows it further — the other routes' sections within the rules' reach then read as targets only ([Working on chosen routes](working-on.md#the-calculations)) | fewer sections solved |
| **Weather cases** | every case of the rules | a case ticked out is not run; none of the rules' cases left: Run is greyed | one solve per case and wind position fewer |

The line under the scope says what Run checks: *Run checks 3 weather
case(s) of the rules (…) at 12 wind position(s)*.

### 3 Rules

- **Rule file**: the file checked (a dropdown when several are kept), its
  number of rules, **Add…** another. A file that cannot be read says why.
- The rules, one row each (name, target, voltages, weather cases,
  distances in words, what is left out). **Click a rule to edit it
  below.**
- **Preset ▾**, **Import…** / **Export…**, **Add rule…** (to the ground,
  between the wires of this line, to the wires of other lines; rules to
  LiDAR classes come from the ground clearance windows or a preset),
  **Duplicate**, **Remove** (asked first), **Move up**, **Move down**.
- **Merge rules by voltage…** (only when there is something to merge):
  rules alike but for one voltage each become one rule with a table by
  voltage, previewed first ([A rule's voltages](desktop-app.md#a-rules-voltages)).
- **Remove all rules** (asked first; the file's `[wind]` and `[check]`
  stay).

A change is written when the mouse is released and every rule is
complete; for a project's rule file each change is one command (Edit ›
Undo takes it back). Comments, the fields the editor does not show and
the file's order stay as they are. The fields of a rule are in the
[table below](#every-field-of-a-rule).

### 4 Model: the wind (folded)

In the window's order. The wind settings are the same in the ground
windows ([Vertical clearances › Wind and zone](vertical-clearances.md#3-wind-and-zone));
their symbols: [theory › The wind settings in short](../theory/clearances.md#the-wind-settings-in-short).

| Setting | Unit | Default | Range | What changes in the result | Time | Theory |
|---|---|---|---|---|---|---|
| **swing arc** | tick | off | on / off | the wires checked against each other while one wind swings them all together: every pressure between still air and the blowouts; more findings, never fewer | 3 solves per windy case (2 with one side) and the band levels, then the wire pairs at many pressures | [Wire to wire on the swing arc](../theory/clearances.md#wire-to-wire-on-the-swing-arc) |
| **wind stepped** | tick | off | on / off | still air and every pressure up to the case's solved exactly; between two steps nothing | one solve per step and side: the window says how many ("25 solves for a windy case of 600 Pa") and suggests the arc above 40 | [Wind positions](../theory/clearances.md#wind-positions) |
| **step** (beside *wind stepped*, greyed while it is off) | Pa | 50 (the project's `clearance_wind_step`) | 1–10 000 (at most 200 steps a side: a finer step is made larger) | a smaller step finds the wires nearer their worst place between steps | more steps, more solves | [Arc or steps](../theory/clearances.md#arc-or-steps-speed-and-quality) |
| **from** | — | both sides | both sides, the left, the right | where the wind comes from, looking ahead along the line (from the left the wires are blown to the right); one side alone: only that side's positions | half the windy solves | [The wind settings](../theory/clearances.md#the-wind-settings-in-short) |
| **band level every** (with the swing arc) | Pa | 200 | 0 (none), 10–10 000; a button **200 Pa** (shown once changed) sets it back | each wire's band also holds the wire solved at pressures between still air and the full one, at most this far apart. 0: **NOT ON THE SAFE SIDE** (said in red and in the results); above 200 Pa: **NOT ON THE SAFE SIDE** (beyond what was measured within the margin) | one solve per level and side (4 a side for a case of 1000 Pa) | [Wind positions](../theory/clearances.md#wind-positions) |
| **band margin** (with the swing arc) | m | 0.15 | 0–5; a button **0.15 m** (shown once changed) sets it back | every wire taken this much thicker (conservative); below 0.15 m an orange line says it is less safe | none | [Wind positions](../theory/clearances.md#wind-positions) |
| **jumper band margin** (with the swing arc) | m | 0 | 0–5; a button **0 m** (shown once changed) sets it back | every jumper taken this much thicker. **At 0 m not on the safe side** between the blowouts (see [below](#what-is-conservative-and-what-is-not)) | none | [Wire to wire on the swing arc](../theory/clearances.md#wire-to-wire-on-the-swing-arc) |

The drawing beside the wind shows the positions checked; the **(?)**
beside *Wind* explains how the swing arc works between the wires. With
the swing arc on, red lines under the wind say before you run what is
not on the safe side or not checked (and *NOT CHECKED on the swing arc or
the wind steps: the case pairs …* with the steps too) — *NOT ON THE SAFE SIDE: jumpers
checked on their swing band without a margin …* (a rule between the
wires that takes jumpers, a jumper band margin of 0 m, no wind steps) and
*NOT CHECKED here: the ground and LiDAR points on the swing arc …* (a
rule to the ground or points) — and the results say the same.

### The footer

- **Run** and **Stop**: the check runs in the background; the progress
  shows the wind positions solved, then the LiDAR points read, and the
  time left. Stop keeps the previous results. Its time limit is the
  ground windows' (900 s and 20 s more per million LiDAR points of the
  rules' classes), for each wind position. The points are read and checked
  in parts, so a dense survey needs hardly more memory than a light one.
- **after every edit**: as in the menu.
- After a run, beside Run: the cases checked and the time it took.

## Every field of a rule

The window's rule editor and the rule file
([Clearance rules](terrain.md#clearance-rules-ohlr)) hold the same rule,
a `[[rule]]` table. A rule needs a `name`, a `target` and at least one of
`vertical` and `radial`.

| In the window | In the rule file | Unit | Default | Meaning |
|---|---|---|---|---|
| Name | `name` | — | "Rule n" | the rule's name in the results |
| Add rule… (its kind) | `target` | `"same_line"`, `"other_lines"`, `"ground"`, `"points"` | — | between the wires of this line; to other lines' wires (`ohl line --other-line`, or here on an offline working set's file with its export's neighbours); to the ground; to LiDAR points |
| Vertical | `vertical` | m | none | the separation where two wires cross in plan (to the ground or points: straight below or above); a distance `"4 m"`, `{ by_voltage = [[110, "3 m"], …] }` or `{ base = …, per_kv = …, above_kv = … }` |
| Radial | `radial` | m | none | the shortest 3D distance; the same three forms |
| Voltages | `voltages` | kV | every voltage | only the wires of these nominal voltages (0: earthed wires); for a pair, its first wire |
| Weather cases | `cases` | names (`*` `?`) | every case | the cases the rule applies in |
| Calculation | `calculation` | e.g. `"max-sag-fe"` | each section's own | how every wire is solved for this rule (initial, after creep, after load, max sag; RS or FE); a case pair's two cases both by it |
| Case pairs | `case_pairs` | pairs of case names | none | wire rules: the first wire in the first case, the second in the second |
| Pair voltage | `pair_voltage` | `"higher"`, `"sum"`, `"difference"` | `"higher"` | wire rules: the voltage a pair's distance is taken at |
| Circuits | `circuits` | `"any"`, `"same"`, `"different"` | `"any"` | `same_line`: every pair, phase to phase, or circuit to circuit |
| the same phase too | `include_same_phase` | true / false | false | `same_line`: wires of the same circuit and phase checked too |
| Left out: near the ends [m] | `exclude_near_ends` | m | 0 (none) | the wire within this horizontal distance of its ends is not checked |
| Left out: spans at | `exclude_spans_at` | structure names (`*` `?`) | none | spans ending at these structures are not checked |
| — (shown in the distance) | `altitude = { from, per_1000_m }` | m, share | none | the distances grow by this share per 1000 m above `from`, taken at the highest point of the wire (of the higher wire of a pair) |
| — (kept, not shown) | `wires` | `"sections"`, `"jumpers"`, `"both"` | `"both"` | the sections' spans, the jumpers, or both |
| — (kept, not shown) | `search_margin` | m | 5 m (the project's `clearance_search_margin`) | targets are reported within the required distance plus this; crossings of other wires always |
| — (kept, not shown) | `classes`, `roles` | class numbers, role names | none | `points` rules: the LiDAR classes, by number or by the class scheme's role |
| — (kept, not shown) | `surface` | a TIN layer's name | the surface of the checks | `ground` rules: the terrain surface checked |
| — (kept, not shown) | `vertical_band` | m | 0.5 m to points, 0 to the ground (the project's `clearance_vertical_band`) | ground and point rules: the half width across the line of the vertical zone |
| — (kept, not shown) | `vertical_depth` | m | 0 | ground and point rules: the depth along the line of the vertical zone |
| — (kept, not shown) | `screen` | true / false | false | point rules: the vertical distance is the half width of a band in plan ([screen rules](terrain.md#clearance-rules-ohlr)) |
| — (kept, not shown) | `to_ground` | true / false | by the terrain's classes | point rules: each point stands for the height from the ground up to it |

The window edits *Case pairs*, *Pair voltage* and *Left out* for rules
between wires (and to other lines; *Circuits* for `same_line` only); a
file may give the exclusions on any rule. The meaning of every field in
the file, with examples: [Clearance rules](terrain.md#clearance-rules-ohlr).

The rest of the file:

| Table | Key | Default | Meaning |
|---|---|---|---|
| (top) | `format`, `version`, `name` | `"ohl-clearance-rules"`, 1 or 2 | the file's kind, its version (2 when a rule gives `to_ground`) and name |
| `[wind]` | `arc` | false | **swing arc** |
| `[wind]` | `band_margin` | `"0.15 m"` | **band margin** |
| `[wind]` | `jumper_band_margin` | `"0 m"` | **jumper band margin** |
| `[wind]` | `band_spacing` | `"200 Pa"` | **band level every … Pa** |
| `[wind]` | `steps` | false | **wind stepped** |
| `[wind]` | `step` | the project's `clearance_wind_step` (50 Pa) | **step** |
| `[wind]` | `sides` | `"both"` | **from**: `both`, `left`, `right` |
| `[check]` | `circuits`, `routes`, `alignments` | every circuit, the whole line; a circuit, route or alignment the line does not have: Run refused, with the names or ids given and the line's (2026-12-15) | **2 Scope** |
| `[check]` | `cases` | every case of the rules | **2 Scope › Weather cases** |
| `[check]` | `method` | each section's own | not shown here: every section solved by `"fe"` or `"rs"` (the window applies it) |

The `[check]` keys `search_distance`, `local`, `sections`,
`wind_study_min` and `wind_study_cases`, and the tables
`[[tension_rule]]`, `[[string_rule]]`, `[[internal_rule]]`,
`[[lightning_rule]]`, `[[ice_shedding_rule]]`, `[vegetation]` and
`checks`, belong to other check windows: this window does not use them
and keeps them in the file. The results say a `sections` or
`search_distance` that was left, and a `method` that was taken ([Who takes
what of `[check]`](terrain.md#who-takes-what-of-check)). A file holding only tension or ice shedding
rules is not listed here.

## What is conservative and what is not

On the safe side (theory, [Wire to wire on the swing arc](../theory/clearances.md#wire-to-wire-on-the-swing-arc)):

- every distance is to the conductor's surface: both radii (iced in a case
  with ice) and the bounds of both polylines taken off;
- on the swing arc each wire is taken thicker by half the movement between
  two pressures and by the band margin (0.15 m: with a band level every
  200 Pa, the default, the measured worst excess on a real line of 930 spans, 0.063 m,
  plus an allowance);
- a voltage between two rows of a table takes the upper row's distance
  (nothing is interpolated);
- with `altitude`, the distance is taken at the highest point of the wire
  (the higher wire of a pair).

Not on the safe side, or not checked (*said*: in the results' notes each
time it applies):

- **Band levels switched off (0) or more than 200 Pa apart**, with the
  swing arc: a wire between still air and its full blowout can lie
  outside its band by more than the band margin covers (measured on a
  real line of 930 spans without levels: up to 0.69 m across the line;
  about 0.3 mm per pascal between levels). Keep a level every 200 Pa or
  less, or tick the wind steps. *Said* in the results
  ([theory](../theory/clearances.md#wind-positions)).
- **Jumpers on the swing arc at a jumper band margin of 0 m** (the
  default), without the wind steps: between its blowouts a jumper can lie
  outside its swing (up to 0.36 m on the example line and 2.1 m on a real line; with the default band levels 0.07 m on the example line and, solving the jumpers as the wind rises and falls, up to 0.13 m on the real line (0.62 m before 2026-11-17, 1.9 m before 2026-11-16)). Enter a jumper
  band margin for your jumpers or tick the wind steps. *Said*, and under
  the wind before Run.
- **A jumper with a second stable shape in still air**, in the wind: both
  shapes are checked in still air, but its wind positions are solved from
  its shape of lowest energy. What is left out: its positions in the
  wind when it hangs in the other shape; why it can be unsafe: blown from
  there it can swing elsewhere than its band holds, nearer a wire than
  shown; what makes it safe: its shape seen on site, or the still air
  after a wind from a side being that shape (then said as checked).
  *Said* where no falling wind reaches the other shape
  ([theory](../theory/jumpers.md#a-second-shape-in-still-air)).
- **Case pairs** are checked at each case's full wind only, not swung or
  stepped. *Said* with the swing arc or the steps on, and under the wind
  before Run.
- **The ground and LiDAR points** are checked here only at the positions
  solved (still air, the full blowouts and the steps when ticked), not on
  the swing arc between: the Vertical and Radial clearance windows check
  them there. *Said* with the swing arc on, and under the wind before Run.
- **Radial distances to LiDAR points** are measured only to the points
  scanned: anything the scan missed is not checked (said in the notes,
  as in the radial window). *Said.*
- **Rules to other lines** are not run here (said in the notes).
- **The jumpers' loads estimated** (since 2026-12-28; the default): at a
  clamp hanging on strings with a jumper on it, the wires and the jumper can
  hang elsewhere than computed: in a trial up to 9 cm at suspension strings,
  a few centimetres at tension strings of tight spans, up to 79 cm at those of
  a slack span ([how much](../theory/clearances.md#the-jumpers-loads-estimated)).
  NOT ON THE SAFE SIDE: said in the results, the clamps named. Safe: *The
  jumper's own pull* ([Calculation options](calculation-options.md#jumpers-on-the-clamps)).
- **The structures rigid** in the wire solve, as in every clearance check
  ([theory](../theory/clearances.md#the-weather-cases-and-the-solve)).
- The swing arc is a rigid swing about the attachments (a simplification;
  the margins cover it on the example lines:
  [theory](../theory/clearances.md#wind-positions)).
- Rules that the window skips (no ground, no point cloud, no class that
  matches, a case pair whose cases are not run) are said in the notes.

## Without the window

`ohl line FILE --rules RULES.ohlr` runs the same rules from the command
line, in the weather case given (`--temperature`, `--ice-thickness`,
`--wind-pressure`) or in several (`--weather FILE.ohlwc`, with an
envelope over them and the case pairs), and **`--other-line FILE`**
(repeatable) adds the wires of other lines, a project's solved with its own
libraries, for the `other_lines` rules
([Terrain and ground clearance](terrain.md),
[Envelopes over weather cases](terrain.md#envelopes-over-weather-cases)).
What the solve of another line's wires leaves out (a string without a weight
or a wind area, no creep data …) is said with that line's name before it
([list](../theory/clearances.md#what-the-wires-solve-leaves-out)).
`ohl line` checks each case as it is: it ignores `[wind]` (no steps, no
swing arc) and `[check]`.
