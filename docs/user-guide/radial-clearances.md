# Radial clearances

*Built, in active development (not approved yet).* **Checks › Ground
clearances › Radial clearances…** in OHL-Design. This page explains the
window for a line designer: what it answers, how it works, every setting
and every field of a rule. The calculation in detail, with its sources:
[theory › Vertical and radial clearances](../theory/clearances.md). The
vertical window works the same way with a vertical distance in a zone
under the wire instead of the 3D one: [Vertical clearances](vertical-clearances.md).

## What it answers

**How close do the wires come to the ground and to what stands around
them — in any direction, below, beside or above — in every wind position
of the weather cases you name, and is that enough for your rules?** Each
span (and jumper) is compared with every rule that applies to it; a span
nearer than a rule allows is listed and marked in red in the views.

![Radial clearance: the shortest distance in any direction, the wire in still air and blown to the left and right, the swing band between the smallest and largest radius and its margin](../images/check-windows/2-radial-clearance-and-swing.svg)

*The radial clearance: the shortest distance from the wire in any
direction, in still air, blown to each side and anywhere on the swing
band between.*

![The Radial clearances window, Setup tab, on the example line: 1 What it checks, 2 Rules with one rule to the ground at an invented 12 m and its fields below, 3 Wind with the swing arc ticked, and the Run footer](../images/clearances/radial-clearances-setup.png)

*The window as it opens (Setup tab), on the example line with one rule
to the ground at an invented 12 m (no regulation's value). Its sections
are explained [setting by setting](#the-window-setting-by-setting).*

## How it works, step by step

![The check in six steps: the weather cases, the wire positions, the distance in any direction, the ground and LiDAR points near the wire, the rule's distance compared with the distance found, the results and red marks](../images/check-windows/8-radial-check-step-by-step.svg)

### 1. The weather cases

Each rule names the weather cases it applies in (none named: every case of
the project). A case gives the temperature, the ice and the wind pressure;
the line is solved in it as in the rest of OHL-Design, each section by its
own calculation unless the rule or the window says otherwise. Only the
cases some rule names are solved.

![Left, a span in profile: the wire at a cold temperature, at its maximum temperature and with ice, lower in each, and the vertical clearance c from the lowest wire to the ground; right, the cut at mid-span: the wire in still air and blown by a wind from the left, the swing angle and the swing arc](../images/clearances/clearance-cases.svg)

*Which cases to name is the regulation's: a design code asks for the
clearance at the wire's largest sag and with the wind from still air up
to the design wind; a clearance it does not call vertical or horizontal
is the shortest distance — the radial one (EN 50341-1:2001, 5.4.1 and
5.4.2.2, pp. 81–83; the Swiss LeV, Art. 34 para. 1 and Annex 3, the
*Direktabstand*). The window checks the cases you name; it chooses none
for you ([theory](../theory/clearances.md#the-weather-cases-and-the-solve)).*

### 2. The wire positions

In still air a wire hangs straight down from its attachments. With wind it
swings to the side. The window checks the wire in:

- **still air** and **with the wind from each side chosen** (from the
  left, from the right or both, looking ahead along the line; a wind from
  the left blows the wire to the right) at the case's full pressure,
  always;
- the **swing arc** (on by default): every position between still air and
  the two blowouts. The span is swung as one about the line through its
  attachments, as a band from the smallest to the largest radius of its
  solved positions — still air, the blowouts and the **band levels** (the
  wire solved at pressures between, at least one every 200 Pa) — widened
  by the **band margin** (0.15 m). Three solves per windy case and one
  per band level and side.
  A span the wind pulls to or above the line between its clamps (a steep
  span with the wind along it), or one without a band, is checked at its
  wind steps too — every 10 Pa from each side, its sections alone solved
  once more after the bands (2026-12-14; the results say how many, and
  the findings there read "… of … Pa from …"); a case without such a span
  costs nothing more.
- a jumper with **two stable shapes in still air** (a loop that can lie
  to either side) is checked in both (2026-12-14): a finding in the other
  one reads "no wind, the jumpers' other stable shape". In the wind it is
  solved from its shape of lowest energy; where no falling wind
  reaches the other shape the results say NOT ON THE SAFE SIDE (check its
  shape on site).
- the **wind steps** (off by default): still air and every pressure from
  0 up to the case's, in steps (50 Pa), each solved exactly. One solve per
  step and side.

![Left, in plan: a wind from the left blows the wire to the right, looking ahead along the line; middle, the wind steps: the wire solved at 0, Δp, 2Δp … up to the case's pressure P, exact there and blind between; right, the swing arc: a band covering every angle between still air and the blowouts](../images/clearances/wind-choice.svg)

*The three settings of the wind: the sides, the steps and the arc.*

![The swing band: the wire in still air and blown to each side, the band between the smallest and the largest radius, widened by the margin](../images/theory/swing-band.svg)

*The swing band between the blowouts, widened by its margin.*

![Two cuts square to a span's axis: left, a band of still air and the two blowouts only, the wire at a pressure between lying outside it (not on the safe side); right, with band levels at most s Pa apart, the band from the smallest to the largest radius of all of them holds the wire, widened by the band margin m](../images/clearances/band-levels.svg)

*Why the band has levels: between still air and the blowouts a long or
steep span can pass nearer the axis than all three positions. A level at
least every 200 Pa (the default) keeps the wire within 0.063 m of the
band, which the margin of 0.15 m holds (measured;
[theory](../theory/clearances.md#wind-positions)).*

Which to choose, with measured times:
[Arc or steps: speed and quality](../theory/clearances.md#arc-or-steps-speed-and-quality).

### 3. The distance in any direction

The radial window has **no zone to set**: it takes the **shortest 3D
distance** from the wire to each target, wherever the target lies —
below, beside or above the wire. A bundle is measured from each
subconductor. With the swing arc the distance is to the nearest place of
the band: inside the band 0, else the gap to its inner or outer radius or
to its end edges ([theory](../theory/clearances.md#the-radial-distance-to-the-arc)).

![Across the line: the vertical measured straight up within the zone's width; the radial, the shortest distance in any direction](../images/theory/vertical-radial.svg)

*The two measures side by side: the vertical window looks straight up
within its zone; the radial window in every direction.*

### 4. What is near: the ground, a TIN, the LiDAR points

A rule names its **targets**: the ground (the terrain surface of the
checks, or a TIN layer of the project by name) and/or **LiDAR classes** of
the point cloud (buildings, vegetation, roads…). The LiDAR points are read
again from the point cloud for each run, only those of the rules' classes
near the wires: up to the rules' largest distance and a margin (or the
distance set in *5 Model*). A wall beside the wire counts as soon as the
point cloud holds points of it — no "down to the ground" is needed here,
unlike the vertical window.

### 5. The rule's distance

The distance found is measured from the target to the **conductor's
surface** (each subconductor of a bundle) and compared with the rule's
distance at the wire's voltage: one distance, a table "up to kV:
distance", or a base plus an amount per kV. No distance is given for you:
take it from the regulation you work to.

![How a clearance rule is set and read: a rule table, the three forms of a distance evaluated at the line's voltages, and how a span is checked against a rule](../images/check-windows/6-how-a-rule-is-set.svg)

*A rule's distance in its three forms, and how one span is checked.*

### 6. The results and the red marks

![The Results tab after a run on the example line: the red verdict "3 spans below a rule — worst margin −7.31 m", the red headings of its notes with their numbers, Only violations, Search, Group by and Export CSV, the table with the columns Span, Rule, Required, To surface, Margin, Case and wind, Target and Too close, then Notes and Where the time went folded](../images/clearances/radial-clearances-results.png)

*The Results tab on the example line with the invented 12 m rule: three
spans below it at the maximum temperature, the worst first.*

The **Results** tab starts with the verdict: red, *✖ N spans below a rule —
worst margin …*, or green, *✔ Every span clear — worst margin …*; a click
on it goes to the worst span. With nothing within reach of the rules no
distance was compared: said in the text's colour, no pass (since 2026-12-29;
before, green). One line below says how many spans are below
a rule and how many LiDAR points were read. Under it, for rules to the
ground, the **ground measured to** (*Ground: terrain surface "…"*,
*Ground of rule "…": …* for a rule's own surface, *Ground: LiDAR ground:
lowest point per 1 m cell (…)*), and for a ground built from LiDAR its
**NOT ON THE SAFE SIDE** note in red
([The ground in the results](terrain-surfaces.md#the-ground-in-the-results)).
Then one row per span and rule
below it, the worst first:

| Column | Unit | What it says | How it is found |
|---|---|---|---|
| **Span** | — | the section's span (or the jumper) | the span with the smallest margin for this rule |
| **Rule** | — | the rule's name | — |
| **Required [m]** | m | the rule's distance at the wire's voltage (and altitude) | [The rule's distance](../theory/clearances.md#the-rules-distance) |
| **To surface [m]** | m | the clearance found: the shortest 3D distance from the target to the conductor's surface (each subconductor of a bundle) | [The two measures](../theory/clearances.md#the-two-measures); on the arc, [to the arc](../theory/clearances.md#the-radial-distance-to-the-arc) |
| **Margin [m]** | m | found less required: negative below the rule (red) | — |
| **Case and wind** | — | the weather case and the wind position where it is found: a pressure and side, or the swing arc and its angle there (still air: the case alone) | [Wind positions](../theory/clearances.md#wind-positions) |
| **Target** | — | the ground, or the LiDAR class (number and name) | — |
| **Too close** | count | how many LiDAR points (or wire pieces over the ground) are nearer than required | — |
| *in the file only* | — | **From structure**, **To structure**: the span's first and last structure in the line's direction | — |

**What was not checked** (since 2026-12-24) stands in red under the
verdict and as rows of the table, one per span (with the share of it that
has no ground under it) or per rule; while there is any, the verdict is
red and says **NOT ALL CHECKED**. A click on such a row goes to the
span. What can be on the list, and what to do about it:
[What was not checked](terrain.md#what-was-not-checked).

**Only violations**, **Search**, **Group by** (rule, span, target) and
**Export CSV…** act on the table. A click on a row brings the views to the
span, drawn in its weather case and wind position. Each finding is drawn
in **red** in the 3D view, the cross-section, the profile and the plan
while the window is open: from the wire to the target. What was not
checked or is **NOT ON THE SAFE SIDE** stands in red above the table
([always in sight](desktop-app.md#red-notes-are-always-in-sight)). Under
it, folded: **Notes**, with each rule's lowest clearance and what was
assumed, and **Where the time went**, the measured times of the run.

## The window, setting by setting

The Setup tab, top to bottom. Every setting is kept in the project's rule
file of the window (`<model>.radial-clearances.ohlr`) as soon as the
mouse is released, and a change marks the results *out of date*. Each
section and field explains itself in its **(?)** (on hover: a short line,
then the longer text); only warnings, what blocks **Run** and the solves
a windy case needs stay written under the fields.

### 1 What it checks

The question in short, with **How it is computed** folded below it (the
method in a paragraph and the drawing of the 3D distance). **user guide ↗**
opens this page.

### 2 Rules

The rules, one row each. **Click a rule to edit it below**: the row is
highlighted and its fields appear under the list, titled
*Editing rule n: name*. A new rule (**Add rule**, **Duplicate**) is
opened there at once. Each field says on hover what it changes.

- **Preset ▾**: the rules of a design-code plugin or of the project; the
  chosen preset is shown first, then **Merge** (by name) or **Replace**
  (its rules, wind and what it solves). Its weather cases are matched to
  the project's ([Presets per check](design-codes.md#presets-per-check)).
- **Import…** / **Export…**: rule files (`.ohlr`).
- **Add rule**, **Duplicate**, **Remove** (asked first), **Move up**,
  **Move down**. The window always keeps one rule; a new window starts
  with **Ground**, its distance *to set*. **Run** is greyed out, with the
  reason, while a rule has no distance or no target.
- *Aviation height limit read with the rules: …* (a grey line under the
  rules, only when there is one): the `[aviation]` table of the rule
  file or preset read (Import…, Preset ▾, the project's file) is kept,
  not checked here, and written back with the rules — the structure
  heights report takes it ([Reports](reports.md#the-aviation-limit-in-a-rule-file);
  decided 2026-12-12). The same for the limits of the departure angles, and
  for the rules of other checks in the window's own file (*Also in this rule
  file: …*).

The fields of a rule are in the [table below](#every-field-of-a-rule).

### 3 Wind

The controls in the window's order, left to right and top to bottom. The
drawing beside them shows the positions checked; under the wind one line
says how many solves a windy case of the rules' largest pressure needs.

| Control | Unit | Default | Range | What it does — and what changes in the results | Time | Theory |
|---|---|---|---|---|---|---|
| **swing arc** | tick | on | on / off | every position between still air and the blowouts is checked as a band: more findings, never fewer, than the blowouts alone | 3 solves per windy case (2 with one side) and the band levels; the ground against the band's surfaces | [Wind positions](../theory/clearances.md#wind-positions) |
| **wind stepped** | tick | off | on / off | still air and every pressure up to the case's solved exactly; between two steps nothing | one solve per step and side: the window says how many ("121 solves for a windy case of 600 Pa") and suggests the arc above 40 | [Wind positions](../theory/clearances.md#wind-positions) |
| **step** (beside *wind stepped*, greyed while it is off) | Pa | 50 | 1–10 000 (at most 200 steps a side: a finer step is made larger) | a smaller step finds the wire nearer its worst place between steps | more steps, more solves | [Arc or steps](../theory/clearances.md#arc-or-steps-speed-and-quality) |
| **from** | — | both sides | both sides, the left, the right | where the wind comes from, looking ahead along the line (from the left the wire is blown to the right); one side alone: only that side's blowouts, band and steps | half the windy solves | [The wind settings](../theory/clearances.md#the-wind-settings-in-short) |
| **band level every** (with the swing arc) | Pa | 200 | 0 (none), 10–10 000; a button **200 Pa** (shown once changed) sets it back | the band also holds the wire solved at pressures between still air and the full one, at most this far apart. 0: **NOT ON THE SAFE SIDE** (said in red and in the results); above 200 Pa: **NOT ON THE SAFE SIDE** (beyond what was measured within the margin) | one solve per level and side (4 a side for a case of 1000 Pa) | [Wind positions](../theory/clearances.md#wind-positions) |
| **band margin** (with the swing arc) | m | 0.15 | 0–5; a button **0.15 m** (shown once changed) sets it back | every distance to a span's band taken this much smaller (conservative); below 0.15 m an orange line says it is less safe | none | [Wind positions](../theory/clearances.md#wind-positions) |
| **jumper band margin** (with the swing arc) | m | 0 | 0–5; a button **0 m** (shown once changed) sets it back | every distance to a jumper's band taken this much smaller. **At 0 m not on the safe side** between the blowouts (see [below](#what-is-conservative-and-what-is-not)) | none | [Wind positions](../theory/clearances.md#wind-positions) |

With the swing arc alone, a jumper band margin of 0 m and a rule that
checks jumpers, a warning under the wind says *NOT ON THE SAFE SIDE for
the jumpers …* before you run. Under the wind one line says that the
radial window has no zone to set (the distance is in 3D): the zone's
width and depth of the vertical window have no meaning here. The defaults
are the program's, unless the rule file states others (its `[wind]`
table; a `[wind]` without `step` takes the project's
`clearance_wind_step`). A rule file whose `[wind]` table has no `arc` key keeps the arc off: that is how
files written with the arc off read.

### 4 Scope

| Control | Default | What it does — and what changes in the results | Time |
|---|---|---|---|
| **Circuits: …** (a tick menu) | every one (also those added later) | only the wires of the circuits ticked are checked; none ticked: Run greyed | fewer sections solved |
| **Routes: …** and their **alignments** (a tick menu) | the whole line | only the sections with a structure on a route or alignment ticked; *Versions › Working on…* narrows it further ([Working on chosen routes](working-on.md)) | fewer sections solved |

The line under them repeats the scope in words. The rules give their
own voltages and weather cases besides (*2 Rules*).

### 5 Model: more options (folded)

| Control | Unit | Default | Range | What it does — and what changes in the results | Time | Theory |
|---|---|---|---|---|---|---|
| **Solved by** | — | each section's calculation | each section's calculation, finite elements (FE), ruling span (RS) | every section by this method for this check (each keeps its cable condition: initial, after creep …); a rule's own *Calculation* wins | finite elements are slower than ruling span | [The weather cases and the solve](../theory/clearances.md#the-weather-cases-and-the-solve) |
| **Ignore LiDAR points farther than … m from the wires** | m | unticked (as far as the rules reach); 30 m when ticked | 0.5–500 | points farther from every wire position (and swing band) are not read nor compared; within the distance never a different clearance — keep it at or above the rules' largest distance: below it, NOT ON THE SAFE SIDE, said under it and in the results' notes (the distance kept as given) | fewer points read: faster | [Targets and how far points are read](../theory/clearances.md#targets-and-how-far-points-are-read) |

![A cut at a span: the wire's positions and swing band, and the distance around them within which the LiDAR points are read; points inside are read and compared, points outside are not read](../images/clearances/search-distance.svg)

*Ignore LiDAR points farther than … m: only the points within the
distance of the wire's positions are read.*

Below what a rule of LiDAR classes needs — its largest distance at the
line's voltages (and, before Run, its altitude term at the line's highest
point; the run takes each wire's own highest point) — the window writes
in red under the setting, and the results' notes repeat it: *NOT ON
THE SAFE SIDE: LiDAR points farther than D m from the wires ignored,
below the c m that "rule" asks: the points between D m and c m from the
wires are not compared, so a nearer obstacle there is not reported. Set
Ignore LiDAR points farther than to at least c m, or untick it.* The
distance is never changed for you ([theory](../theory/clearances.md#targets-and-how-far-points-are-read)).

### The footer

- **Use local conditions** (tick, off): the line with its structures'
  local wind, snow and ice factors on the spans; said in the notes; kept
  in the rule file (`[check] local`)
  ([Local conditions](weather.md#local-conditions)).
- Before **Run**, one line says what a run will do: the wind positions ×
  the sections, the rules, how far from the wires the widest rule counts
  points (its distance and the margin), the LiDAR points of the rules'
  classes and the **time limit** (900 s and 20 s more per million LiDAR
  points of the rules' classes).
- **Run** and **Stop**: the check runs in the background, each step with
  its own bar and time left; Stop keeps the previous results.
- **Where the time went** (under the results, folded): the measured times
  and plain hints.

## Every field of a rule

The window's rule editor and the rule file
([Clearance rules](terrain.md#clearance-rules-ohlr)) hold the same rule.
A radial rule in the file is a `[[rule]]` table with a `radial`
distance; the window writes one table per target kind (the points, the
ground) and reads them back as one row.

| In the window | In the rule file | Unit | Default | Meaning |
|---|---|---|---|---|
| Name | `name` | — | "Rule n" (the first: "Ground") | the rule's name in the results |
| Targets: terrain surface | `target = "ground"`, `surface` | — | the surface of the checks | the ground near the wire: none, the project's surface of the checks, or a TIN layer by name |
| Targets: LiDAR classes | `target = "points"`, `classes`, `roles` | class numbers | none | the points of these classes; `roles` take the classes of the class scheme with that role |
| Voltages | `voltages` | kV | every voltage | only the wires of these nominal voltages (0: earthed wires) |
| Weather cases | `cases` | names (`*` `?`) | every case | the cases the rule applies in |
| Calculation | `calculation` | e.g. `"max-sag-fe"` | each section's own | how every wire is solved for this rule (initial, after creep, after load, max sag; RS or FE) |
| Distance | `radial` | m | none (to set) | `"4 m"`, `{ by_voltage = [[110, "3 m"], …] }` or `{ base = …, per_kv = …, above_kv = … }` ([theory](../theory/clearances.md#the-rules-distance)) |
| Wires | `wires` | `"sections"`, `"jumpers"`, `"both"` | both | the sections' spans, the jumpers, or both |
| — (shown in the distance) | `altitude = { from, per_1000_m }` | m, share | none | the distance grows by this share per 1000 m above `from` |
| — (not used here) | `vertical`, `vertical_band`, `vertical_depth`, `to_ground` | — | — | the vertical window's distance and zone; the radial distance needs no zone and finds a wall beside the wire by its own points |
| — (not used here) | `screen` | — | — | a screen is a vertical rule: the radial window never writes it |
| — (not kept) | `exclude_near_ends`, `exclude_spans_at` | — | — | exclusion zones: the window says it does not keep them |
| — (not used here) | `search_margin`, `pair_voltage`, `include_same_phase`, `case_pairs`, `circuits` | — | — | for `ohl line` and rules between wires; a rule between wires is left out, said |

Read by the window from the whole file:

| Table | Key | Default | Meaning |
|---|---|---|---|
| `[wind]` | `steps` | false | **wind stepped** |
| `[wind]` | `step` | `"50 Pa"` | **step** |
| `[wind]` | `sides` | `"both"` | **from**: `both`, `left`, `right` |
| `[wind]` | `arc` | false when the table omits it (a new window: on) | **swing arc** |
| `[wind]` | `band_margin` | `"0.15 m"` | **band margin** |
| `[wind]` | `jumper_band_margin` | `"0 m"` | **jumper band margin** |
| `[wind]` | `band_spacing` | `"200 Pa"` | **band level every … Pa** |
| `[check]` | `circuits`, `routes`, `alignments` | every circuit, the whole line; a circuit, route or alignment the line does not have: Run refused, with the names or ids given and the line's (2026-12-15) | **Scope** |
| `[check]` | `method` | each section's own | **Solved by**: `"fe"`, `"rs"` |
| `[check]` | `search_distance` | none | **Ignore LiDAR points farther than** |
| `[check]` | `local` | false | **Use local conditions** |

The `[check]` keys `cases`, `sections`, `wind_study_min` and
`wind_study_cases` belong to other check windows; this window does not use
them.

## What is conservative and what is not

On the safe side (theory, [Wind positions](../theory/clearances.md#wind-positions)
and [The radial distance to the arc](../theory/clearances.md#the-radial-distance-to-the-arc)):

- the swing band holds every radius and every angle between still air and
  the blowouts, widened by the band margin of 0.15 m — with a band level
  every 200 Pa (the default) the wire between them lies at most 0.063 m outside the
  band on a real line of 930 spans (measured with 10 Pa steps), held by
  the margin;
- on the band, a bundle is taken as its outer envelope, with the largest
  allowance of the three solved wires;
- the distance to the ground is taken from points along the wire at most
  0.5 m apart and lowered so that no place between them can be nearer
  ([Clearance](terrain.md#clearance));
- every distance is to the conductor's surface.

Not on the safe side, and said in the results each time it applies:

- **Band levels 0** (with the swing arc, without the wind steps): the
  band of still air and the blowouts alone; between them the wire can lie
  outside the band by more than its margin (up to 0.69 m at 1300 Pa on a
  real line), so a clearance can be smaller than shown. The results say
  *NOT ON THE SAFE SIDE: the swing band without levels …*; set a level
  every 200 Pa (the default) or tick the wind steps.
- **Band levels more than 200 Pa apart**: beyond the spacing measured
  within the band margin (about 0.3 mm outside the band per pascal
  between levels), a clearance can be smaller than shown; the window and
  the results say so. Set levels 200 Pa apart or less, or tick the wind
  steps.
- **Spans the wind pulls to or above the line between their clamps** (a wind
  along an inclined span at a high pressure; with the swing arc, without
  the wind steps): the band does not hold such a wire between its
  levels. The results say *NOT ON THE SAFE SIDE: … spans whose wire the
  wind pulls to or above the line between its clamps …*; tick the wind steps.
- **Jumpers with the swing arc, without the wind steps, at a jumper band
  margin of 0 m** (the default): a jumper's band does not hold the jumper
  between its blowouts (up to 0.36 m outside on the example line and 2.1 m on a real line; with the default band levels 0.07 m on the example line and, solving the jumpers as the wind rises and falls, up to 0.13 m on the real line (0.62 m before 2026-11-17, 1.9 m before 2026-11-16)). The
  results then say *NOT ON THE SAFE SIDE: jumpers checked on their swing
  band without a margin …*, and the window says it under the setting.
  Enter a jumper band margin for your jumpers or tick the wind steps.
- **The jumpers' loads estimated** (since 2026-12-28; the default): at a
  clamp hanging on strings with a jumper on it, the wires and the jumper can
  hang elsewhere than computed: in a trial up to 9 cm at suspension strings,
  a few centimetres at tension strings of tight spans, up to 79 cm at those of
  a slack span ([how much](../theory/clearances.md#the-jumpers-loads-estimated)).
  NOT ON THE SAFE SIDE: said in the results, the clamps named. Safe: *The
  jumper's own pull* ([Calculation options](calculation-options.md#jumpers-on-the-clamps)).
- **The structures rigid** in the wire solve: a structure that gives under
  the wires' pull lets them hang lower, so a clearance below them can be
  smaller than shown. The clearance checks do not take the calculation
  level yet (the wire tensions, string checks and structure loads do):
  said in every result — on a line at level 3 or 4 naming that level and
  that this check still solves the structures rigid (2026-11-24); keep a
  margin.
- The swing arc is a rigid swing about the attachments (a
  simplification; the band and its margin cover it on the example lines:
  [theory](../theory/clearances.md#wind-positions)).

The distance is to the points the point cloud holds: a part of an object
the scan did not see is not measured, the nearest point seen is. **Not on
the safe side**, and said in every result that measured to LiDAR points
(2026-11-12): "NOT ON THE SAFE SIDE: the radial distance is measured only
to the points scanned; anything the scan missed (a wall, a roof edge, a
thin object) is not checked and can be closer than shown. Draw such
objects, or check them on site."

## Without the window

`ohl zones --rules FILE --measure radial` runs the same check from the
command line on the window's rule file (`--measure` only for a file with
both distances) ([`ohl zones`](terrain.md#vertical-and-radial-clearances-without-the-window-ohl-zones)).
