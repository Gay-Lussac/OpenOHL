# Terrain and ground clearance

OpenOHL builds a terrain surface from survey points and checks how far every
solved wire is above it.

```bash
cargo run -p ohl-cli -- line examples/synthetic-line/synthetic-line.ohl.json --temperature 80 \
  --terrain examples/synthetic-line/synthetic-survey.csv --clearance 7 --html line.html
```

```text
terrain: 2960 points, 5694 triangles — loaded and 10 spans checked in 7.7ms
  lowest vertical ground clearance 4.64 m: section S2 span 1 at (464.0, 6.7)
  spans below the required 7.00 m: 1
    section S2         span   1:   4.64 m at (464.0, 6.7, wire 512.92 m)
```

| Option | Meaning |
|---|---|
| `--terrain FILE` | Survey points (below). Enables the clearance check; the viewer draws the ground. |
| `--clearance M` | Required vertical ground clearance, m: spans below it are listed and marked in the viewer. |
| `--rules FILE` | Clearance rules (`.ohlr`, below): vertical and radial clearances to the ground, LiDAR classes, other lines and other wires of this line. `--clearance M` adds a vertical ground rule. |
| `--other-line FILE` | Another line for wire-to-wire clearances; repeatable. Solved in the same weather case: a line file (`.ohl.json`) with this line's libraries, a project (`.ohl`) with **its own** wires, structure types and insulator assemblies, its routes' own versions among them (since 2026-12-31; before, with this line's). What the project does not hold itself is taken from the option given for it, else as `ohl line` on that project takes it; the output says where each library came from. Where its own libraries cannot be read, or lack a wire, a type or an assembly its line names, that line is **NOT CHECKED**: no other library is taken for it. |
| `--clearance-route ID`, `--clearance-alignment ID` | Check the clearances only on the sections and jumpers on these routes or alignments, by id (repeatable; both given: on either). The points of `--pointcloud` or `--lidar` are then read along these sections only, and along those their jumpers hang from (since 2026-12-29; the output says along how many): on a large line much less memory and time, the same clearances. With `--html` or `--drawings` the ground is still read along the whole line, to draw it. An id the line does not have is refused, in the words of a rule file's `[check]` refusal (2026-12-15): `--clearance-route: no route with the id "north" on the line (their wires would not be checked); the line's routes: "main", "branch"` — a name given for an id is said as such; the first 20 ids of each list are named, the others counted. **Only the sections chosen are solved** (2026-12-30), with those their solution reads and those near enough to be compared with them: [below](#only-the-routes-chosen-solved). |
| `--clearance-csv FILE` | Every clearance found: `case,rule,measure,section,span,from_structure,to_structure,other_section,other_span,other_from_structure,other_to_structure,clearance_m,required_m,violations,wire_x,…,target_x,…,class,governing_case` — each span's first and last structure in the line's direction beside it (2026-12-02; empty for a jumper and for another line's wire). A jumper in its second shape without wind: `"jumper:J1, other shape"` (in quotes, for its comma). What was not checked comes last: `case` *not checked*, the rule, and why in `measure`; a section or jumper that does not solve in a weather case has such a row with the case, its name and the reason (2027-01-01). |

Run it once per weather case that governs clearance (e.g. maximum operating
temperature, ice), with `--temperature`, `--ice-thickness` and
`--wind-pressure`. Blown-out wires are checked over the ground they are blown
over.

### Only the routes chosen solved

*Built 2026-12-30, in active development (not approved yet).*

With `--clearance-route` or `--clearance-alignment`, `ohl line` solves the
sections and jumpers chosen, those of other routes near enough to be compared
with them, and what their solution reads: sections tied to
them by a string, a post, a spacer or a tap jumper, and those at both ends of
their jumpers ([how it is told](../theory/scoped-checks.md#checks-run-on-the-routes-worked-on),
as in OHL-Design with routes worked on). Their tensions and clearances are
those of the whole line, to the last digit.

- **Said once, first:** `only the routes and alignments chosen are solved: 4
  sections and 2 jumpers, with 1 more section their solution reads; compared
  with 6 sections and 1 jumper of the line's others, …`. The tables of tensions
  and jumpers list those chosen; the line's other sections are neither listed
  nor checked themselves. On a short line these can be all sections: then the
  whole line is solved, said there, and the same is listed.
- **What shows the whole line solves the whole line:** `--html`, `--csv`,
  `--spans-csv`, `--drawings`, `--drawing-specs`, `--export`, and
  `--calculation-level 3` and `4`, where the structures' deflection joins all
  sections.
- **Wires of routes not chosen are measured to.** A rule between the wires of
  the line itself compares each wire chosen with every other wire of the line,
  as OHL-Design does with routes worked on: the rows are those of the whole
  line in which a wire chosen takes part. (Until 2026-12-30 the wires chosen
  were compared with each other only.) Two wires of routes not chosen are not
  compared with each other; the ground, the points and other lines are checked
  under the wires chosen.
- **Which others are solved:** those with a wire that can come as near as the
  rules look (their distance and their search margin), told before they are
  solved: each wire up to 1.5 times as long as the straight line between its
  ends (on the safe side: more are solved than needed). They are solved under
  their own routes' parameters and wire types.
- **Not all checked** (exit status 3 where nothing is below its clearance)
  where one of these does not solve, by name; and where a wire solved lies
  outside that bound, because one farther away may then have been left out.
  The safe way is the whole line: no route or alignment chosen.

![A profile of three spans: ground points joined by triangles into one surface; over the first span a vertical distance straight down to the ground, over the second a radial distance to a tree's points, a class of their own; under the third no ground, because the points there lie farther apart than the longest triangle side, and the span is said not to be checked](../images/terrain/ground-of-a-check.svg)

*What a check measures to: the ground made of the points, the points of a
class, and where there is no ground. How each is set:
[Clearance rules](#clearance-rules-ohlr), [Ground from LiDAR](#ground-from-lidar),
[What was not checked](#what-was-not-checked).*

## Plan and profile drawings

`--drawings DIR` writes, for every route, a plan and profile sheet `ROUTE.svg` and the profiles as `ROUTE-profile.csv`:

```bash
ohl line project.ohl --pointcloud project.ohl --temperature 80 --rules rules.ohlr \
  --clearance 7 --drawings sheets --side-offset -15 --side-offset 15
```

- **Profile**: ground along the route centreline (exact TIN profile), side ground profiles at `--side-offset` (right positive), the required-clearance line (ground + `--clearance`), structures with their stations, the route's wires and jumpers coloured by phase, and violation markers.
- **Plan**: straightened along the route (station × offset at true scale), aligned with the profile.
- Scales `--hscale 2000 --vscale 200` (1:2000 / 1:200 by default); the plan across the line `--plan-scale 1000` (default: the horizontal scale — along the line the plan always keeps the horizontal scale to stay aligned with the profile); plan half width `--plan-width 40` (also `--line-width`): the **line width**, what is drawn along the line — a structure beside the line (a connection away from the alignment) only within it, wires cut at it (see [Drawings](drawings.md#line-width)); in the desktop app the same setting as the Profile page's line width. It is not the LiDAR `--corridor` (the points read for the ground and the checks).
- **Sheets**: `--page A1` (A0–A4 landscape, or `WIDTHxHEIGHT` in mm) splits each route **at structures** — as many whole spans as fit per sheet, the place ending a sheet starting the next (match line): a structure on the line (never one beside it, such as a connection, however near) or an alignment point without a structure, at least the break clearance on paper (`--break-clearance`, default 2 mm, 0 to 20) from what is drawn of every other structure (see [Drawings](drawings.md#sheets)) — into `ROUTE-sheet-NN.svg`, each with its own height range and a title block (line, route, sheet n/N, station range, structures, scales, format, weather case). A span longer than the sheet or a profile taller than it is drawn anyway and reported as a warning: change the scales or the format.
- **Logos**: `--logo company.svg:30` (SVG, PNG or JPEG, width in mm; repeatable) in the title block.

The sheet layout (title block, margins) is built in for now; company templates will come as a layout plugin. For DXF, PDF, PNG and XML, station ranges and the profile alone, see [Drawings and profile exports](drawings.md) (`ohl drawing`).

## Clearance rules (`.ohlr`)

Every rule names a **target** and the required **vertical** and/or **radial** clearance:

- **vertical**: to the ground, the wire's height above it directly below (negative: the wire is below the ground); to points, the vertical separation from points within `vertical_band` (default 0.5 m) of the wire in plan, above or below it; to other wires, the vertical separation where the wires cross in plan.
- **radial**: the shortest 3D distance between the wire and the target.
- **To the surface**: every clearance is measured to the conductor's surface — the distance from its axis less its radius (half its diameter, iced in a weather case with ice) and less the bound of its polyline (see [Clearance](#clearance)); between two wires, both wires' radii and bounds.
- **Bundles** (sections with `bundle_spacing`): to the nearest subconductor's surface — the lowest one for vertical clearances below the wire, the highest above it, each subconductor for radial clearances.

```toml
format = "ohl-clearance-rules"
version = 1
name = "Example rules"

[[rule]]
name = "Ground"
target = "ground"
vertical = "7 m"
radial = "6.5 m"

[[rule]]
name = "Vegetation"
target = "points"            # LiDAR points, by role and/or class number
roles = ["vegetation"]
classes = [99]
vertical = "5 m"
radial = "4 m"

[[rule]]
name = "Phase to phase"
target = "same_line"         # other wires of this line: same span and other spans
radial = "3 m"

[[rule]]
name = "Crossed lines"
target = "other_lines"       # wires of the lines given with --other-line
vertical = "4.5 m"
radial = "4.5 m"
```

| Field | Meaning |
|---|---|
| `target` | `ground`, `points`, `same_line` or `other_lines`. |
| `roles`, `classes` | Points rules: classes by role (resolved with `--lidar-classes`) and/or by number. |
| `surface` | Ground rules: the terrain surface (TIN layer) of the project checked, by name, e.g. `"TIN 2024"`; default: the surface the checks use (the project's surface of the checks, or `--terrain`). A TIN of a few triangles per square metre is checked faster than the LiDAR points it was made from. Read from the project file the line comes from (`ohl line FILE.ohl --rules …`, `ohl zones`, `ohl thermal clearance-limit FILE.ohl`); a name the project does not hold is noted and its rule not checked. The thermal limit (`ohl thermal clearance-limit`, Checks › Thermal rating… › Run) refuses to run instead, as a limit found without that rule could be too high. |
| `vertical`, `radial` | Required clearances (at least one): a distance, or depending on the voltage (below). |
| `pair_voltage` | Wire rules: the voltage of a pair of wires is the `higher` of the two systems' nominal voltages (default), their `sum`, or the `difference` — the actual voltage between the two conductors from phase angles and DC polarities. |
| `vertical_band` | Points count for vertical clearance within this horizontal distance of the wire (default 0.5 m); points farther away in plan are left out entirely (no slanting or 3D distance). For the ground: the highest ground within this distance (default 0: straight below the wire). The distance is the wire's height over the point at the point's place along the wire, and it is drawn vertical, from the point straight up to that height (2026-10-22). |
| `screen` | `true`: a **screen** (2026-10-27) — a horizontal distance of a code the rule has no measure for (e.g. a lamp post's 5 m + 0.01 m/kV in plan): the `vertical` requirement is then the half width b of a band in plan (fixed or by the wire's voltage), and every point of the rule's classes within b of the wire in plan is reported, at any height. The results say it plainly — "6.10 m in plan, within b = 8.80 m" — and give the distance in plan and b (the windows, the Wire clearances window, the plan's labels, `ohl zones` and its CSV), not a vertical clearance. Points targets only. One rule for every voltage (its b by voltage). |
| `to_ground` | `true` / `false`: **down to the ground** (2026-11-11; points targets with a `vertical` distance, not with `screen`). **Not given** (also every older file): by the terrain's classes — on when all the rule's classes are classes the terrain surface is built from (the class scheme's ground role; `--ground-role` for `ohl line`), said in the results once per rule; with only some such classes it stays off and the results name both sides so that the rule can be split; with no such class known the results say that no rule took it. An explicit value always wins. This default changes results of before 2026-11-11 in the conservative direction only (more findings for rules on the terrain's classes, never fewer). On, each point then stands for the whole height from the ground up to it — a building, a mast: a wire within `vertical_band` of the point in plan, at or below the point's height, is inside the object (clearance 0, a finding); above the point the clearance is measured as without it. Without it the vertical measure looks only above and below each point, so a wire passing beside a tall object below its top is missed unless the classes are also checked radially or by a screen; the results then carry a note starting "NOT ON THE SAFE SIDE", once per rule ([theory](../theory/clearances.md#down-to-the-ground-a-wire-beside-a-tall-object)). Not for vegetation or crossing lines: every point above a wire counts. A file that gives it (`true` or `false`) is written as version 2 (an older program refuses it instead of checking without it); a file that does not is written as version 1, as before — a default taken in a run is never written into the file. |
| `vertical_depth` | Vertical clearances to points and the ground: the depth along the line of the area under the wire (`vertical_band` its half width across), e.g. `"0.2 m"`. The clearance is the shortest vertical distance between the wire and a point of the area: a point is compared with the wire's lowest point within that depth around it (its highest for a point above the wire). Default 0: the wire straight above the point. |
| `voltages` | Optional: only the wires of these nominal voltages are checked, e.g. `[220]` (kV; `0` for earthed wires); default: all. Wire rules: the first wire of a pair. A distance by voltage (a table or base + per kV) needs none: one rule covers every voltage (2026-10-21; [A rule's voltages](desktop-app.md#a-rules-voltages)). |
| `wires` | Which wires are checked: `"sections"` (the spans), `"jumpers"`, or `"both"` (default). |
| `altitude` | Optional (2026-11-09): the distances grow with the height above sea level, e.g. `{ from = "1000 m", per_1000_m = 0.14 }` — +14 % per 1000 m above 1000 m (the Swiss LeV's Table 2.4.1). Taken at the **highest point of the wire** checked (the higher wire of a pair), so never below the point measured: on the safe side. Heights are the project's (its vertical datum); a project in local heights should not use it. Also on `[[internal_rule]]`, at the structure's highest point. The rule's summary shows it. |
| `search_margin` | Targets are reported within the required distance plus this (default 5 m); crossings of other wires are always reported. The radial clearance to the ground too since 2026-11-05 (before, a lowest beyond it was still sought: slow under swing arcs high above a valley); a wire below the ground always counts. |
| `include_same_phase` | `same_line`: also check wires of the same circuit and phase (default: no). |
| `circuits` | `same_line`: `"different"` checks only pairs of wires of different circuits (circuit to circuit, e.g. the two circuits of a double-circuit structure; a phase and an earth wire), `"same"` only pairs of the same circuit (phase to phase); default `"any"`. Combine with `case_pairs` for one circuit iced and the other not. |
| `cases` | Weather cases the rule applies to, by name (`*` `?` wildcards); default: all cases run. |
| `exclude_near_ends` | Exclusion zone: the wire within this horizontal distance of its ends (clamps) is not checked, e.g. `"10 m"` — where wires converge at supports by design. |
| `exclude_spans_at` | Exclusion zone: spans ending at these structures are not checked, e.g. `["con_*"]` for down-leads into cable terminations (wildcards). |
| `case_pairs` | Wire rules: `[["glaze ice", "max temperature"]]` — the first wire in the first case, the second wire in the second (e.g. an iced upper wire sagging towards a hot lower one); checked after all cases are solved. |
| `calculation` | (2026-11-01) How every wire is solved for this rule, e.g. `"max-sag-fe"` for the ground: a condition (`initial`, `creep`, `load`, `max-sag`) and a method (`rs`, `fe`) as a section's calculation is named; none: each section's own (or the `[check]` method). Each weather case is solved once per calculation the rules ask; a case pair's two cases both by its rule's. Read by the Wire clearances window, the vertical and radial windows, `ohl line` and `ohl zones`. |

A rule file may hold a `[wind]` table. The desktop [vertical and radial clearance windows](desktop-app.md#vertical-and-radial-clearances) and [`ohl zones`](#vertical-and-radial-clearances-without-the-window-ohl-zones) read it (the windows write it); `ohl line` ignores it and checks each weather case as it is:

```toml
[wind]
steps = true        # every pressure from 0 up to the case's, in steps
step = "50 Pa"
sides = "both"      # both, left or right
arc = true          # each span also on its swing arc (2026-10-20; default false)
band_margin = "0.15 m"  # the swing band's margin (2026-10-21; default 0.15 m)
jumper_band_margin = "0.3 m"  # the jumpers' bands' own margin (2026-10-21; default 0 m)
band_spacing = "200 Pa"  # a band level at least every … (2026-11-16; default 200 Pa; "0 Pa": none)
```

`sides` is for the weather cases without a direction. A case that gives
its own `wind_direction` (2026-11-15) takes, with `both`, the direction
and its mirror about the line (across: 90° and 270°; at an angle θ: θ and
360° − θ; along the line, 0° or 180°, once); with `left` or `right`, its
direction alone — never turned to the side asked for.

`arc = true` adds each span's swing arc between still air and the full
blowouts of the sides chosen (three solves per windy case; since
2026-10-21 a band of every radius from the smallest to the largest of the
three positions, widened by the band margin; see [Arc or
steps](../theory/clearances.md#arc-or-steps-speed-and-quality)); alone or
with the steps; since 2026-10-21 the jumpers a rule checks have bands of
their own. A file without it reads as before, and is written without it.
`band_margin` (2026-10-21, a length ≥ 0): every distance to a swing band
is taken this much smaller; default 0.15 m (conservative: the measured
worst excess plus an allowance); a smaller value is on your
responsibility. Written only when not the default (older programs refuse
a file with it: an unknown key); a design code's preset may set it.
`jumper_band_margin` (2026-10-21, the decision; a length ≥ 0):
the jumpers' bands' own margin, default 0 m — no widening: a jumper's
band then does not hold it between its blowouts (a simplification on
your responsibility; exact: the steps), so enter a value for your
jumpers. Written only when not 0.
`band_spacing` (2026-11-16, a pressure: 0, or 10 Pa to 10 000 Pa): the
band also holds the wire solved at pressures between still air and the
full one at most this far apart, from each side — evenly, ⌈pressure /
spacing⌉ − 1 of them at k/(n + 1) of the case's pressure, rounded to
10 Pa (a 500 Pa case at 200 Pa: 170 and 330 Pa; 1300 Pa: six) — each one
more solve a side (with the steps, those they solve already cost
nothing). Default 200 Pa, measured on a real line ([Wind
positions](../theory/clearances.md#wind-positions)): about 0.3 mm outside
the band per pascal between levels, 0.063 m at 200 Pa, within the 0.15 m
band margin. More than 200 Pa is beyond what was measured within the
margin and said NOT ON THE SAFE SIDE in the results; `"0 Pa"` is the band
of still air and the blowouts alone (before 2026-11-16), not on the safe
side for long and steep spans, said too. Written only when not the
default. A file of 2026-11-16 with `band_levels = n` (a count a side, at
least one every 200 Pa) is read as it asked — the same levels as then,
never fewer — and written back so until the spacing is set; `band_spacing`
wins when a file has both.

and a `[check]` table — what those windows and `ohl zones` solve and
read (who takes which key: [the table below](#who-takes-what-of-check)):

```toml
[check]
circuits = ["North", "South"]   # circuit names; none: every circuit
method = "fe"                   # every section by finite elements ("rs": ruling span); none: each section's own
search_distance = "30 m"        # LiDAR points farther from the wires are ignored
routes = ["north"]              # route ids; with alignments none: the whole line (2026-10-27)
alignments = ["A 2"]            # alignment ids, besides whole routes
cases = ["hot*", "ice"]         # the Wire clearances window: the weather cases run; none: every case of the rules (2026-10-28)
```

`circuits` names the circuits by their names. A name the line does not
have is refused (2026-12-15): `ohl zones`, the reports and the desktop
windows that read the list stop with the names given and the line's
circuit names, as `--circuits` does — a check that left out the wires of
a circuit it does not know would not be on the safe side. An id is
refused too, with its circuit's name.

`routes` and `alignments` (2026-10-27; built, in active development, not
approved yet): only the sections and jumpers with a structure on a route
or an alignment named are solved and checked (a section reaching into
another route is taken whole). The desktop windows and the Clearances
tab keep their choice of circuits, routes and alignments here; the
Wire clearances window its weather cases too (`cases`, 2026-10-28; built, in
active development: names with `*` `?`, none: every case of the rules)
and its wind in `[wind]` (its steps and sides, and `arc = true`: since
2026-10-28 the wires against each other swung together by one wind —
[the desktop application](desktop-app.md), Wire clearances window).

`routes`, `alignments` and `sections` name their objects by id. An id
the line does not have is refused (2026-12-15), as an unknown circuit
is: `ohl zones` (unless `--route` or `--alignment` replaces the lists),
the reports and the desktop windows that read the lists stop with the
ids given that the line lacks and the line's own ids of that kind (the
first 20 of each, then how many more) — an id that chose no wire would
leave the wires it was meant to take unchecked, unsaid. A route's or an
alignment's name given for its id is refused as such, with its id.
`sections` (the Wire tensions, String checks, Internal clearances and
Ice shedding windows, and `ohl ice-shedding`) is read by those only;
`ohl zones` and the Vertical, Radial and Wire clearances windows do not
use it.

#### Who takes what of `[check]`

Since 2026-12-28 (built, in active development, not approved yet) no check
drops a key without a word:

| Check | `circuits`, `routes`, `alignments` | `sections` | `cases` | `method` | `search_distance` |
|---|---|---|---|---|---|
| `ohl zones`, Vertical and Radial clearances | taken | said | said | taken | taken |
| Wire clearances window | taken | said | taken | taken | said |
| Thermal rating window, its Clearance page | its own scope, said | its own scope, said | the case heated, said | taken | said |
| `ohl line --rules`, `ohl thermal … --rules`, `ohl report wires` | said | said | said | taken | said |
| `ohl ice-shedding`, Ice shedding window | taken | taken | taken | taken | reads no points |
| Wire tensions, String checks, Internal clearances windows | taken | taken | said | said: NOT CHECKED | reads no points |
| `ohl tensions`, `ohl strings`, `ohl internal`, `ohl lightning`, Lightning shielding window | said | said | said | said: NOT CHECKED | reads no points |
| `ohl spot` | said | said | said | its own wire | said |

- *taken*: the check does it. `local` is taken by every check but
  `ohl thermal` and the Thermal rating window, which say so where a
  structure gives a factor on the wind or the ice of the case heated.
- *said*: a note names the key and what it holds: the check looks at more
  than the file asks, never at less.
- *said: NOT CHECKED*: each section is solved by its own calculation, not by
  the method the file asks for, and the other one can give larger sags or
  pulls. The command then ends with status 3 (it ended with 0 before) unless
  something fails. To be safe, give the sections that calculation, or the rule
  its own `calculation` where it takes one. Nothing is said when every section
  is solved by that method already.
- A rule's own `calculation` goes before `method` in every check.
- `--clearance-route` and `--clearance-alignment` limit `ohl line`, `--case`
  the weather cases of every command; given, they go before the file's.

Design-code plugins may give such rule files as **clearance presets**
for those windows ([Design codes](design-codes.md#clearance-presets)),
and **rule presets** for any rule set — ground, objects, crossings, wire
to wire ([Design codes](design-codes.md#rule-presets)). In the desktop
application the rule tables of the Wire clearances window and the clearance windows
set every distance in the three forms below
([Distances by voltage](desktop-app.md#distances-by-voltage)).

### The aviation height limit (`[aviation]`)

Optional (2026-12-12; rule file version 3, written only when the file has
it): the height above the ground above which the [structure heights
report](reports.md#the-aviation-limit-in-a-rule-file) flags a structure
or a span's wire for aviation marking.

```toml
[aviation]
height_limit = "60 m"
source = "where it comes from (a law's article, a code's clause)"
```

| Key | Meaning |
|---|---|
| `height_limit` | above the ground, above 0; not given: no limit (not checked, said) |
| `source` | free text, said with the limit in the report |

The report takes the lowest limit of the project's rule files; a limit
typed in the Reports window or given with `--height-limit` overrides it.
No number is assumed.

### Limits of the departure angles (`[[departure_limit]]`)

*Built, in active development (not approved yet).* Optional (2026-12-25;
rule file version 4, written only when the file has one): what a
suspension clamp, an armour rod or a string's fitting allows the wire
leaving it, compared by the
[departure angles report](reports.md#departure-angles-and-blowout).

```toml
[[departure_limit]]
name = "Suspension clamp A"
strings = "suspension"
insulators = ["SU-*"]
max_down_deg = 15.0
max_up_deg = 5.0
source = "where it comes from (a data sheet, a code's clause)"
```

(The numbers are invented.)

| Key | Meaning |
|---|---|
| `name` | said with each angle in the report |
| `strings` | `all` (default), `suspension` or `strain` (dead ends) |
| `insulators` | only wire points held by a string of one of these insulator types (`*` `?`); not given: any, also without a string |
| `wires` | only these wire types (`*` `?`); not given: every one |
| `cases` | the weather cases it applies to (`*` `?`); not given: every one |
| `max_down_deg` | the most below the horizontal, degrees |
| `max_up_deg` | the most above the horizontal (0: no uplift at all) |
| `max_horizontal_deg` | the most in plan, to either side of the structure's axis |
| `max_turned_deg` | the most turned in space between the back and the ahead wire |
| `source` | free text, said with the limit |

Every number is optional, from 0 to 180: one not given is **not checked**,
and the report says so. The program assumes none. A wire point several
limits take is checked by each of them. The clearance and check windows
of OHL-Design keep the tables their rule file (or a preset loaded into
them) gives and write them back; they are not checked there.

### Clearances by voltage

Each section belongs to an electrical system ([systems](line-file.md#electrical-systems): AC or DC, voltage, phase angles) through its conductor path, independent of the wire type; its spans and jumpers are checked with the required clearance for the system's nominal voltage. `vertical` and `radial` can be a distance, a table by voltage, or a formula:

```toml
[[rule]]
name = "Buildings"
target = "points"
roles = ["building"]
# Rows [up to kV, distance]: the first row whose voltage is not exceeded.
vertical = { by_voltage = [[0, "5 m"], [150, "6 m"], [245, "6.5 m"], [420, "7.5 m"]] }
# base + per_kv · (U − above_kv) above above_kv, else base.
radial = { base = "5 m", per_kv = "0.01 m", above_kv = 50 }
```

With one rule per group of LiDAR classes (vegetation, buildings, roads, railways…), each with its own voltage table, the required clearance follows both the class and the voltage. Earthed sections (no system: earth wires, OPGW) are checked as 0 kV — give a `0` row for them. Between wires, `pair_voltage = "difference"` uses the voltage actually between the two conductors: two phases of a 380 kV system meet the 380 kV row, the same phase of two parallel systems the 0 kV row, a phase and an earth wire 219 kV. A voltage above a table's last row stops the run with an error naming the rule, before any check (`ohl line`, `ohl zones` and the windows alike).

How a required clearance is evaluated for a nominal voltage U (kV; earthed wires U = 0; wire rules: the pair's voltage):

- a distance d: d at every voltage;
- a table of rows (U₁, d₁), (U₂, d₂), … with U₁ < U₂ < …: the d of the first row with U ≤ Uᵢ (a row "up to" its voltage, that voltage included); no row when U is above the last one — an error, not the last row's distance;
- a formula: base + per_kv · max(0, U − above_kv). Example: base 7 m, per_kv 0.01 m, above_kv 0 gives 7 + 0.01 · 220 = 9.2 m at 220 kV, 10.8 m at 380 kV, 7 m for earth wires. `per_kv` is written as a length (`"0.01 m"`, meaning metres per kV).

Nothing is interpolated between the rows of a table: a voltage between two rows takes the upper row's distance (the larger one when distances grow with the voltage). A required clearance that cannot be written in these forms (a larger of two values, a term depending on something other than the voltage) needs two rules, each checked on its own. The report prints the voltages found; the CSV's `required_m` and the envelope rows give the required clearance of each wire or pair.

### Envelopes over weather cases

With several weather cases (`--weather`), each case is reported in turn, then the **envelope**: for every rule and every wire (or wire pair), the lowest vertical and radial clearance over all cases with the **case that governs** it, and the cases in which a required clearance is not met:

```text
envelope over 3 weather cases (glaze ice, max temperature, rime ice + wind) and 1 case pairs (glaze ice × max temperature):
  rule "Ground": lowest vertical 4.64 m (S2 span 1, max temperature); lowest radial 4.63 m (S2 span 1, max temperature)
    below the required clearance in some case: 1
      S2 span 1: vertical 4.64 m (max temperature), radial 4.63 m (max temperature) — in: glaze ice, max temperature
```

The clearance CSV holds each case's rows and then the envelope rows (`case = envelope`, last column `governing_case`). The plan and profile sheets draw every case's wires — the first solid, the others dashed, dotted… (named in the title block) — the envelope of the wire positions.

**A jumper that can rest in two shapes without wind** (a stiff loop that can lie to either side; since 2026-12-17) is checked in both, in every case without wind: the second as a wire of its own, `jumper:J1, other shape`, in the printed pairs, the CSV, the envelope and the [wire clearance report](reports.md). It is checked against the ground, the points, this line's wires and the other lines' wires; two such jumpers side by side, also of two lines, in all four pairs. A note names them. In a wind such a jumper is checked blown from its shape of lowest energy alone: said **NOT ON THE SAFE SIDE**, with what makes it safe ([theory](../theory/jumpers.md#a-second-shape-in-still-air)).

Wires sharing an end point (adjacent spans, a jumper and the sections it joins) are connected and never checked against each other. Point rules are evaluated during the same LiDAR pass that collects the ground. [`examples/synthetic-line/clearance-rules.ohlr`](https://github.com/Gay-Lussac/OpenOHL/blob/main/examples/synthetic-line/clearance-rules.ohlr) and the crossing line `crossing-line.ohl.json` next to it show all wire rules on the synthetic model. Rule values come from the design code or the utility; the desktop clearance windows edit rules per LiDAR class, and design-code plugins may give rule files as clearance presets.

### Wire tension rules (`[[tension_rule]]`)

Since 2026-10-22 a rule file may hold **tension rules** for the wire
tension check (Checks › [Wire tensions…](wire-tensions.md)
and `ohl tensions`): optional `[[tension_rule]]` tables, beside or
instead of the clearance rules. A file without them reads as before;
`ohl line` and the clearance windows ignore them. A preset declares the
check with `checks = ["tension"]` (or holds tension rules); string
rules: [below](#string-rules-string_rule).

```toml
[[tension_rule]]
name = "Iced (invented 0.45 RTS)"
cases = ["glaze ice", "rime ice + wind"]   # optional; none: every case
factor = 0.45                              # allowed = factor × RTS (> 0)
measure = "max"                            # "max" (default) or "horizontal"
targets = { wire_types = ["acsr-*"], systems = ["S1", "none"], circuits = ["North"] }  # optional; none: every wire
```

| Key | Meaning |
|---|---|
| `name` | for the reports |
| `cases` | weather case names (`*` `?` wildcards); none: every case |
| `calculation` | (2026-11-01) how every wire is solved for the rule: a condition and a method as a section's calculation is named (`initial-fe`, `creep-rs`, `load-fe`, `max-sag-fe`, …); none: each section's own calculation. Each weather case is solved once per calculation the rules ask; a finding names the calculation beside its case |
| `factor` | the allowed tension as a factor of the wire type's rated tensile strength; above 0. **No factor is built in**: the example's are invented |
| `tension` | (rule file version 2, 2026-11-11, in place of `factor`) the allowed tension itself, `"25 kN"` |
| `catenary_constant` | (version 2, in place of `factor`) the largest catenary constant H / w, `"1800 m"`: the **horizontal** tension over the bare weight per metre of the wire as strung (`measure` is left out). In an iced case the bare weight is still used: the stricter reading |
| `measure` | `max`: the tension at the span's most tensioned support (default); `horizontal`: the horizontal tension |
| `targets` | `wire_types` (ids, wildcards), `systems` (ids; `none`: the sections without a system), `circuits` (names); a wire counts when it is in every list given; none: every wire |

**Without the window:**

```sh
ohl tensions examples/synthetic-line/synthetic-line.ohl.json \
  --weather examples/synthetic-line/weather-cases.ohlwc \
  --rules examples/synthetic-line/tension-rules.ohlr --csv tensions.csv
```

prints every span of every wire in each weather case of a rule — rule,
case, section, span, tension, allowed, usage %, pass or FAIL — the
largest usage first, and writes them as CSV with `--csv` (`rule, case,
section, span, from_structure, to_structure, wire_type, measure,
tension_n, rts_n, factor, allowed_n, usage_pct, status, x, y, z, limit`,
the point the most tensioned support; the span's structures since
2026-12-02). Exit
status 0: every span within its allowed tension, 1: some above, 2: an
error (a rule file without tension rules too), 3: none above, but not
everything checked ([exit status](getting-started.md#what-a-checks-exit-status-says)). With `[check] local =
true` in the rule file it takes the structures' [local
conditions](weather.md#local-conditions), and it says in every run whether
they were taken (2026-12-22). The example's rule file
(`examples/synthetic-line/tension-rules.ohlr`) uses **invented** factors.
The CSV ends with a `limit` column (`0.45 × RTS`, `H/w ≤ 1800 m`,
`25.00 kN`).

**Sag to limits** (*built, in active development — not approved yet*):

```sh
ohl tensions line.ohl.json --weather cases.ohlwc --rules rules.ohlr \
  --sag-to-limits [--sections S1,S3] [--write] [--seconds 60]
```

gives each section in the blocks (or those named) the **largest
stringing tension that keeps every tension rule** — at its stringing
temperature and in its stringing's condition (initial, after creep or
after load) — then prints the check of the line so sagged. Per section:
the tension found, the rule, case and span that govern, every rule's
usage. What it does to the results: the **tightest** line the rules
allow — the least sag, the highest tensions and structure loads; check
clearances and structures after it. Time: about 40 trial solves of a
section per weather case of the rules (seconds per section); `--seconds`
caps a section (60 by default: the tension found so far is then given,
within the rules but not the tightest, and said). Nothing is written
without `--write`: the stringings found are printed as JSON. With
`--write` a line file is rewritten with them; in a project each is one
logged, undoable change (`--user`). A rule file edited later never
re-sags a line: run the command again. Sections sharing an assembly or
a spacer are sagged one at a time, the others as they are. A design-code
preset's tension rules ([Design codes](design-codes.md)) drive it like
any other rule file. Theory: [Sag-tension › Sag to limits on the
line](../theory/sagtension.md#sag-to-limits-on-the-line).

### Lightning shielding rules (`[[lightning_rule]]`)

Since 2026-10-31 a rule file may hold **lightning shielding rules** for
the shielding check (Checks › Electrical › [Lightning shielding…](lightning-shielding.md)
and `ohl lightning`): optional `[[lightning_rule]]` tables. A file
without them reads as before; the other checks ignore them. A preset
declares the check with `checks = ["lightning"]` (or holds lightning
rules). Built, in active development (not approved yet). The window,
setting by setting: [Lightning shielding](lightning-shielding.md); the
theory: [Lightning shielding](../theory/lightning-shielding.md).

```toml
[[lightning_rule]]
name = "shielding angle (invented 30°/45°)"
cases = ["max temperature"]   # optional; none: every case
shield_cases = ["everyday"]   # optional: the shielding wires in these cases; none: the phases' case
calculation = "max-sag-fe"    # optional: how the phases are solved; none: each section's own
shield_calculation = "initial-fe"  # optional: how the shielding wires are solved; none: each section's own
method = "angle"
outer_angle = 30.0            # degrees from the vertical, not between two shielding wires
inner_angle = 45.0            # between two shielding wires (default: the outer one)

[[lightning_rule]]
name = "rolling sphere (invented 8 kA)"
method = "sphere"
stroke_current = 8.0          # kA: r = A·I^b (or striking_distance = 38.6, in m)
# distance_a = 10.0           # A, m (default 10); distance_b = 0.65: b (default 0.65)
# ground_factor = 1.0         # β: the ground's striking distance β·r (default 1)
step = 5.0                    # m between the cross-sections along a span (default 5)
shields = ["gsw-*"]           # optional: the shielding wire types; none: every earthed wire
targets = { circuits = ["North"] }  # optional: the phases protected; none: every phase
```

| Key | Meaning |
|---|---|
| `name` | for the reports |
| `cases` | weather case names (`*` `?` wildcards); none: every case |
| `shield_cases` | (2026-11-01) the shielding wires' own weather cases (wildcards): each case of `cases` is checked with the shielding wires solved in each of these (e.g. the phases at their highest temperature, the earth wires carrying no load current at an everyday temperature); none: the shielding wires in the phases' case. `ohl lightning` reads them from the same weather file as the cases checked |
| `calculation`, `shield_calculation` | (2026-11-01) how the phases and the shielding wires are solved: a condition and a method as a section's calculation is named (`initial-fe`, `creep-rs`, `load-fe`, `max-sag-fe`, …; or as listed, `Max Sag FE`); none: each section's own calculation. A row names the calculation when one is given |
| `method` | `angle` (a fixed shielding angle) or `sphere` (the rolling sphere of the electrogeometric model) |
| `outer_angle`, `inner_angle` | (angle) degrees from the vertical through a shielding wire: for a phase between two shielding wires the inner angle, elsewhere the outer; above 0 and below 90 |
| `striking_distance` | (sphere) the striking distance to the wires, m |
| `stroke_current`, `distance_a`, `distance_b` | (sphere) instead: a stroke current I (kA), the distance r = A·I^b (A = 10, b = 0.65 by default) |
| `ground_factor` | (sphere) β: the striking distance to the ground is β·r (default 1) |
| `step` | the cross-sections' step along each span, m (default 5; at least 0.1) |
| `shields` | the wire types that shield (wildcards); none: every earthed wire (a section without a system) |
| `targets` | the phases protected: `wire_types`, `systems`, `circuits`, as in the tension rules; only sections with a system are phases |

**No value is built in**: the angles, the striking distance or current
and β are the user's or a design code's; the example's are invented.

**Without the window:**

```sh
ohl lightning examples/lightning/shielded-line.ohl.json \
  --weather examples/lightning/weather-cases.ohlwc \
  --rules examples/lightning/shielded-line.lightning-rules.ohlr --csv lightning.csv
```

prints per phase and span in each weather case of a rule — rule, case,
section, span, phase, span length, **length exposed**, where it is
worst (m along the span), the **margin** (the angle the phase needs; or
r_max, the largest striking distance still reaching it, and its stroke
current) and covered or EXPOSED — the exposed first, the longest
exposure first. `--csv` writes them (`rule, method, case, section, span,
from, to, phase, span_length_m, exposed_m, worst_along_m, worst_depth,
margin, current_ka, status`), `--json` the rows and every
cross-section. The ground: `--terrain` or `--surface`, else the
project's surface of the checks, else the only one it keeps, else its
point cloud's ground (`--lidar-ground`: that one whatever surfaces there
are), else straight between the structures' feet (a warning). Exit status 0: every
phase covered, 1: some exposed, 2: an error, 3: none exposed, but not
everything checked ([exit status](getting-started.md#what-a-checks-exit-status-says)). The example line
(`examples/lightning/`, the synthetic line's five structures with a
third phase and two earth wires, invented) and its rules show both
methods.

### String rules (`[[string_rule]]`)

Since 2026-10-24 a rule file may hold **string rules** for the string
check (Checks › [String checks…](desktop-app.md#string-checks) and `ohl
strings`): optional `[[string_rule]]` tables. A file without them reads
as before; the other checks ignore them. A preset declares the check with
`checks = ["strings"]` (or holds string rules) — a design-code plugin's
template for the values to respect.

```toml
[[string_rule]]
name = "Suspension swing (invented 55°)"
cases = ["high wind"]          # optional; none: every case
strings = "suspension"         # "all" (default), "suspension" or "strain"
voltages = [220.0]             # optional; none: every voltage (0: earth wires)
load = true                    # the strings' own maximum load (default true)
swing = true                   # the strings' own swing limits (default true)
uplift = true                  # suspension strings going slack (default true)
max_swing_across_deg = 55.0    # optional: the rule's own swing limits, degrees
# max_swing_deg, max_swing_along_deg likewise
strength_factor = 2.0          # optional: every rating divided by it (none: 1)
```

| Key | Meaning |
|---|---|
| `name` | for the reports |
| `cases` | weather case names (`*` `?` wildcards); none: every case |
| `calculation` | (2026-11-01) how every wire is solved for the rule: a condition and a method as a section's calculation is named (`initial-fe`, `creep-rs`, `load-fe`, `max-sag-fe`, …); none: each section's own calculation. Each weather case is solved once per calculation the rules ask; a finding names the calculation beside its case |
| `strings` | which strings: `suspension` (not dead ends), `strain` (dead ends, as the solve treats them: flagged `strain`, or the string holding the clamp at a section's end), `all` |
| `voltages` | the nominal voltages of their sections, kV; none: every voltage |
| `load` | the string's axial force against **its own** `max_load` (the string's, else its library entry's) — a plain comparison; a string without one: not checked, counted in a note. A post insulator: its ratings — a fixed post's cantilever load (its base moment over its height), compression and tension; a hinged post's compression and tension as solved (2026-11-14, [Post insulators](../theory/post-insulators.md#its-ratings-checked)) |
| `swing` | its swing as solved against **its own** swing limits (`max_swing`, `max_swing_across`, `max_swing_along`), where it has them |
| `max_swing_deg`, `max_swing_across_deg`, `max_swing_along_deg` | the rule's own limits (above 0°, at most 180°): from straight down, across and along the line (either side), checked for every string the rule takes; each limit given (the string's and the rule's) is its own row |
| `uplift` | a suspension string that **goes slack** (pushed while it takes tension only) or, one that may push (`compression` given), pushed beyond that limit, or that **the wire lifts** (since 2026-12-17: it slants or stands up, still in tension) |
| `strength_factor` | (2026-12-06, optional, at least 1) the partial factor γM on the strings' and posts' mechanical ratings: every load limit — `max_load`, a post's `cantilever_load`, `compression` and tension, the `compression` a string may take for `uplift` — is the rating divided by it. None: 1, the ratings as given, and every result says *NOT ON THE SAFE SIDE — no strength factor* (EN 50341-1:2001, 10.7 asks at least 2.0 on the failing load; [theory](../theory/string-checks.md#load)). A file with it is written as version 2 (an older program refuses the key) |

No limit is built in: the strings' are yours, the rules' a design
code's or yours (the examples' are invented).

**Without the window:**

```sh
ohl strings examples/synthetic-line/synthetic-line.ohl.json \
  --weather examples/synthetic-line/weather-cases.ohlwc \
  --rules my-string-rules.ohlr --csv strings.csv
```

prints every limit of every string in each weather case of a rule —
rule, case, string, check, value, limit, usage %, pass or FAIL —
failures first, then the largest usage, and writes them as CSV with
`--csv` (`rule, case, structure, string, kind, section, point, measure,
limit_from, strength_factor, value, limit, unit, usage_pct, status, x, y,
z`, the point the string's wire point; `strength_factor` the factor a
load row's rating was divided by, 1.0 without one, empty for the
other rows) and `rating` (`failing_load`, `design_value`,
`failing_load_not_stated`: what the string's ratings are, 2026-12-08).
Failing loads compared without a strength factor are said first, as a
warning (*Failing loads compared without a strength factor — …*: what is
compared, what EN 50341-1:2001 10.7 asks, what to do). Exit status 0: every string within its
limits, 1: some beyond, 2: an error (a rule file without string rules
too), 3: none beyond, but not everything checked ([exit
status](getting-started.md#what-a-checks-exit-status-says)).

### Internal clearance rules (`[[internal_rule]]`)

Since 2026-10-25 a rule file may hold **internal clearance rules**: the
electrified parts at each structure against the structure's own body
(`ohl internal`; the desktop window: [Internal clearances](internal-clearances.md)). Optional
`[[internal_rule]]` tables; a file without them reads as before, the
other checks ignore them. A preset declares the check with `checks =
["internal"]` (or holds internal rules).

```toml
[[internal_rule]]
name = "Body (invented 1.5 m)"
cases = ["high wind"]          # optional; none: every case
voltages = [220.0]             # optional; none: every electrified part
insulation = "high"            # optional: only the systems of this insulation level (low or high)
distance = "1.5 m"             # or { by_voltage = [[up to kV, "m"], …] } or { base, per_kv, above_kv }
conductors = true              # the conductors near the structure (default true)
jumpers = true                 # the jumpers at it (default true)
string_ends = true             # the strings' wire points (default true)
shapes = true                  # the volumes on the strings (default true)
reach = "20 m"                 # how far along each span from its clamp (default 20 m)
distance_wind = "1.2 m"        # optional: in the cases with wind (invented)
```

| Key | Meaning |
|---|---|
| `name` | for the reports |
| `cases` | weather case names (`*` `?` wildcards); none: every case |
| `voltages` | the nominal voltages of the parts' sections, kV; none: every electrified part (earth wires are never checked) |
| `insulation` | optional (2026-11-11; rule file version 2, written only when a rule has it): `"low"` or `"high"` — the rule takes only the parts of the systems of that **insulation level** (Project › Sections › Electrical systems, column *insulation*; a system that gives none is **high**). Without the key the rule takes every part, as before. A table with a low and a high row per voltage is two rules, one for each level (below). Every rule that takes a part gives its own row, as before — there is no precedence among rules. A circuit that only rules of the other level would take is **not checked**, and the results say so, once per circuit: "NOT CHECKED, NOT ON THE SAFE SIDE: no internal rule for <circuit> (insulation high)". The results name the condition with the rule: `Phase to steel (insulation low)` |
| `distance` | the distance to keep, required: a distance, a table by voltage or a formula, as the clearance rules' `vertical` / `radial`; a part whose voltage the table does not reach is not checked (a note says so) |
| `conductors` | each span's conductor from its clamp at the structure out to `reach` (in plan along the solved wire), as solved in the case (the strings' swing included); a bundle subconductor by subconductor |
| `jumpers` | each jumper with an end on the structure, as solved |
| `string_ends` | each string's wire point (its bottom) as solved, not in still air — only on a string with an electrified volume (2026-10-27): without one the wire point is the conductor's clamp, already measured with the conductor (to its surface), so only the conductor's distance to the structure is given |
| `shapes` | the volumes on the strings (2026-10-25): each string's electrified shapes as parts, and every part measured against the grounded shapes too; `false`: neither (the first part's check) |
| `reach` | above 0 m; default 20 m |
| `distance_wind` | optional (the rule decided 2026-10-25): the distance to keep in the cases **with wind** (a wind pressure above 0), in the forms of `distance`; none: `distance` in every case |

A voltage with a low and a high row, with and without wind (the distances
INVENTED):

```toml
[[internal_rule]]
name = "Phase to steel"
voltages = [220.0]
insulation = "low"
distance = "1.6 m"
distance_wind = "1.0 m"

[[internal_rule]]
name = "Phase to steel"
voltages = [220.0]
insulation = "high"
distance = "2.0 m"
distance_wind = "1.3 m"
```

What is measured: only **structures at detail level 2 or 3** (a body:
members, a pole); a level-1 structure is listed as *not checked*. Each
part against **every member** of the body, to the member's **surface**
where its section's profile is known (the member as drawn), else to its
**centre line** — the member's size then left out, **on the unsafe
side**: a note names each structure with such members and every row
says which. The distances are exact on the solved polylines, to the
wire's surface: its radius in the case (iced with ice) and the bound of
how far the wire lies off its polyline are taken off (conservative). A
string's wire point counts as a point (its fittings' size is not
counted: on the unsafe side, unless they are given as volumes).

**Volumes on the strings** (2026-10-25, the next part): the shapes of
each string's insulator assembly ([Insulator assemblies](structure-library.md#volumes-on-the-strings)),
its own overriding them by name, placed on the string as solved by the
assembly's freedoms and strings. Each **electrified** shape is a part
(`string S1 clamp`; several strings: `string S1 horn (string 2)`), and
every part is measured against the body and the **grounded** shapes of
every string at the structure (`shape string S1 top fitting` in the
member column); insulated shapes are not clearance targets. The shapes'
distances are exact on the convex solids (a lower bound within 1 nm:
conservative); how they are placed and what is approximate is in the
theory manual, [Internal clearances](../theory/internal-clearances.md).
The insulator library is `--insulators` (default: the project's, else
the shipped one); a line without any string carrying volumes says so.

```sh
ohl internal examples/synthetic-line/synthetic-line-typed.ohl.json \
  --structures examples/synthetic-line/Structures \
  --weather examples/synthetic-line/weather-cases.ohlwc \
  --rules my-internal-rules.ohlr --csv internal.csv
```

prints the structures not checked, the notes, and one row per rule,
structure, case and part — its smallest distance, the required one, the
nearest member, whether to its surface or its centre line, pass or
FAIL — the smallest margin first, and writes them as CSV with `--csv`
(the member column names a grounded shape as `shape string S1 …`;
`rule, case, structure, part, member, distance_m, required_m,
margin_m, to, status, x, y, z, member_x, member_y, member_z`: the point
of the part and of the member nearest each other). `--sections` gives
the cross-section library (the members' profiles); `--time-limit`
(seconds, default 600) stops a run that takes too long. Exit status 0:
every part keeps its distance, 1: some too near, 2: an error (a rule
file without internal rules too), 3: none too near, but not everything
checked ([exit status](getting-started.md#what-a-checks-exit-status-says)). No distance is built in.

## Vertical and radial clearances without the window (`ohl zones`)

`ohl zones` runs the check of the desktop
[vertical and radial clearance windows](desktop-app.md#vertical-and-radial-clearances)
without the program: a rule file gives the rules, the zone, the wind and
what is solved; the project gives the point cloud and the ground.

```bash
ohl zones project.ohl --rules vertical-clearances.ohlr
ohl zones examples/synthetic-line/synthetic-line.ohl.json --rules rules.ohlr \
  --weather examples/synthetic-line/weather-cases.ohlwc \
  --terrain examples/synthetic-line/synthetic-survey.csv --csv zones.csv
```

```text
vertical clearances: Demo (rules.ohlr) — 1 rule row(s); zone ±0 m in slices of 0 m, wind stepped by 100 Pa from the left and the right, method fe
libraries:
  cables: libraries/cables (shipped)
  structures: examples/synthetic-line/Structures (next to the file)
  insulators: libraries/insulators (shipped)
weather: examples/synthetic-line/weather-cases.ohlwc — 5 case(s), 2 wind position(s)
ground: survey file examples/synthetic-line/synthetic-survey.csv
points: not needed
solved 3 section(s) in 2 wind position(s) in 283.8ms; checked in 10.0ms; 0 LiDAR points read
1 span below a rule
  status    rule      span        case & wind       target surface m required m    count
  violation Ground    S2 span 2   max temperature   ground      4.70       7.50 16 pieces
```

The rule file is read as the windows import it: its ground and point
rules with a clearance of one measure — **vertical** or **radial**, the
only one the file has (a file with both needs `--measure vertical` or
`--measure radial`); a required clearance by voltage stays one row, each wire
checked with the distance of its voltage (a rule that lists `voltages`
gives one row with those voltages, 2026-10-21); roles become the classes of the class scheme; the first rule's
`vertical_band` and `vertical_depth` are the zone's width and depth. The
`[wind]` table sets the wind (default: the cases' own pressure from both
sides), the `[check]` table the circuits, the calculation method and the
search distance. A window's own rule file (**Export…**, or **File ›
Export › Libraries…**) and a design code's clearance preset work as they
are.

| Option | Meaning |
|---|---|
| `--rules FILE` | The rule file (`.ohlr`); for a project, also the name of one of its own rule files. |
| `--measure vertical\|radial` | The measure, for a rule file with both. |
| `--weather FILE` | Weather cases (`.ohlwc`; for a project, also the name of one of its own). Default: the file of the same name as the rule file, next to it or in a `weather` folder beside it (a design code's preset), else the project's weather case file used last, else the project's first weather case file. A file used last that is not in the project is not read: the answer says so, give it here. |
| `--case NAME` | Only these weather cases (wildcards; repeatable). Default: every case the rules name. |
| `--cloud SPEC` | Point cloud: `FILE.ohl`, `FILE.ohl#name` or `FILE.copc.laz`. Default: the project's own point cloud, if it holds one; of several one has to be named. `--no-cloud` reads none. |
| `--terrain FILE`, `--surface NAME` | The ground: survey points, or a surface stored in the project. Default: the project's surface of the checks, else its active surface (as set by an earlier build), else the only one it keeps, else the ground classes of the point cloud along the spans (lowest point per square metre, triangles of up to 50 m) — as the program builds it. |
| `--lidar-ground` | The ground classes of the point cloud as the ground, whatever surfaces the project keeps. |
| `--lidar-classes FILE` | Class scheme (`.ohlc`); default the point cloud's own, else ASPRS. |
| `--library`, `--structures`, `--insulators` | As for `ohl line`: for a project, the libraries it keeps with its current line; else (and for a kind the project holds none of) the shipped wire and insulator libraries, the `Structures` folder next to the file. |
| `--swing-arc`, `--wind-step PA`, `--wind-sides both\|left\|right`, `--band-margin M`, `--jumper-band-margin M` | Override the rule file's `[wind]`: add the swing arc, step the wind by this step, the sides, the swing band's margin (m, 2026-10-21; default the file's, else 0.15 m), the jumpers' bands' own margin (m, 2026-10-21; default the file's, else 0 m). |
| `--search-distance M`, `--circuits NAME`, `--method fe\|rs` | Override the rule file's `[check]` (`--circuits` repeatable, by id or name; `""`: the sections without a circuit). An unknown circuit is refused, in `--circuits` and, without it, in the rule file's `circuits` (2026-12-15). |
| `--route ID`, `--alignment ID` | Check only the sections and jumpers on these routes or alignments (repeatable, 2026-10-27; override the rule file's `routes` and `alignments`; an unknown id is refused, in these options and, without them, in the rule file's lists, 2026-12-15, in the same words: `--route: no route with the id "north" on the line …`). `ohl line --rules` takes `--clearance-route` and `--clearance-alignment` for the same (`--route` names the route drawn in `ohl drawing`). |
| `--csv FILE` | Every finding: `status` (`violation`, then `ok` for each rule's lowest clearance that keeps it), rule, section, span, the span's `from_structure` and `to_structure` (2026-12-02; empty for a jumper), case, wind pressure and side (`arc` on the swing arc), target, class, clearance and required distance, count, the wire and target points, and `arc_deg` (the angle on the swing arc, degrees from the vertical, positive to the right; empty off it). On a line whose routes have [parameters of their own](route-parameters.md#which-parameters-a-section-takes) one more column at the end, `parameters`: under whose the wire was found there (empty: as drawn; since 2027-01-01). |
| `--time-limit S` | Stop after this many seconds: solving every wind position and reading the points. Default (2026-10-27): 900 s and 20 s more per million LiDAR points of the rules' classes in the cloud, as the desktop windows; printed before the run, and said with what makes a run faster when reached. |

The report says where each library came from (`cables: the project's
(2 files)`, `--library`, shipped, next to the file), lists the sections
solved, the wind positions, the LiDAR points read and the time taken —
since 2026-10-27 with where the time went (solving, indexing the wires,
reading the points, checking them, the slowest rules with their reach in
plan, and hints) — then
the findings as the window shows them: the violations, worst first, then
each rule's lowest clearance. A rule of several voltages makes one row
with them (2026-10-21; a note `no wire of 110 or 150 kV` when the line has
none of them); rules of the same name stay together in the summary: one
line `NAME: nothing within reach (220, 380 kV)` per rule name, and one note
`no wire of 150, 125, 110 kV: 12 rule rows not used` for the rows of
voltages the line does not have (a note repeated is printed once with its count). The CSV keeps one
row per finding. The exit
status is **0** with no violation, **1** with violations, **2** on an
error (a rule file with both measures, no weather case, the time limit),
**3** with no violation found but [not everything
checked](#what-was-not-checked) — for scripts and batch runs.

While it runs (2026-11-05), `ohl zones` writes how far it has got to
the standard error every 30 s — the step, its share, the LiDAR points
checked and the time left at the pace so far:

```text
progress: step 5 of 5: checking the ground — 41 %, about 6 min left (4 min in the step)
```

### What was not checked

*Built 2026-12-24, in active development, not approved yet.* A check can
only say something of what it looked at. What it could not look at is
listed, in the command's output, in the windows' **Results** tab and in
the reports, each with what is left out, why that can be unsafe and what
makes it safe:

| Not checked | Why | What to do |
|---|---|---|
| a **span**, with the share of it | a rule to the ground (or to a surface) has no ground under that part of the wire: the terrain ends before the line does, or has a hole there | give the terrain there |
| a **span**, with how far beside it the ground goes | the ground ends nearer beside the wire, where it hangs or swings, than the rule's radial distance (or the band of its vertical one): ground farther out can be too near (2026-12-26) | give ground as far as the note says: a survey or terrain surface reaching farther out; from LiDAR, a surface built with **near the line only** off, or a larger `--corridor` |
| a **span**, with how far beside it the scan goes | the point cloud has a place without any point (8 m by 8 m or more) nearer to the wire, where it hangs or swings, than a rule to points looks: the scan ends or has a hole there, or it is water; what stands there was not measured (2026-12-26) | give a point cloud reaching as far as the note says: one scanned, or cut out of the whole scan, farther out from the line; over open water look at the map |
| a **rule** | none of the weather cases it names was run; no ground, no such surface, no LiDAR points given; the class scheme has none of its classes | give what is missing, or correct the name in the rule |
| a **weather case** a rule names | the project has none of that name (renamed or deleted elsewhere, or mistyped); the rule is checked in its other cases | give the case that name in the weather case library, or correct the name in the rule |

```text
NOT CHECKED, NOT ON THE SAFE SIDE: rule "Ground": no ground under 2 spans: S2 span 1 (100 % of it), S2 span 2 (100 % of it); the wire can be nearer to the ground there than required: give the terrain there
NOT CHECKED, NOT ON THE SAFE SIDE: rule "Ground": the ground ends nearer to 1 span than the 18.1 m it has to be looked at: S1 span 1 (5.0 m beside it); ground farther out can be nearer to the wire than required: give ground as far as 18.1 m beside the wires, where they swing too (a survey or terrain surface reaching farther out; from LiDAR, a surface built without "near the line only" or a larger --corridor)
NOT CHECKED, NOT ON THE SAFE SIDE: rule "Trees": the point cloud has places without any point nearer to 1 span than the 15.1 m they have to be looked at: S1 span 1 (7.6 m beside it); the scan ends or has a hole there, or it is water; what stands there was not measured and can be nearer to the wire than required: give a point cloud that reaches 15.1 m beside the wires, where they swing too (one scanned, or cut out of the whole scan, farther out); over open water look at the map
```

While anything is on that list no check says that every span is clear:
the verdict reads **NOT ALL CHECKED** in red, with what was found of the
rest behind it, and a command ends with the status 3
([exit status](getting-started.md#what-a-checks-exit-status-says)). The
command prints one note per rule and the first 20 spans; the CSV and the
windows' tables have a row for every one (status `not checked`; a click
on it goes to the span). A span is on the list from the first piece of
its wire that has no ground under it, so also a span of which one end
stands beyond the terrain.

Before, a span without any ground under it was passed over in silence,
and a line whose terrain ended half way was "clear". Until 2026-12-26 a
terrain that ended *beside* a wire, nearer than a radial rule looks, was
not said either; and `ohl line`, `ohl report wires`, the thermal limits
and the windows *Wire clearances* and *Thermal rating* read a point cloud
within `--corridor` (60 m) alone, also where the wires swing farther than
that. They now read it as far as the rules look from the wires where they
swing, and say so
([how far, and which earlier results are concerned](../theory/terrain.md#how-far-beside-the-spans-points-and-ground-are-read)).
And a point cloud that itself ended nearer than a rule looks was passed as
"nothing there"; it is now said
([how that is found, and what is not](../theory/terrain.md#where-the-scan-ends-or-has-no-points)).
A span on the list for the end of the scan keeps its findings: what was
measured is checked as before.

#### A section whose wire hangs absurdly low

Since 2026-12-29 (built, in active development, not approved yet) a section
whose solved wire is no real one counts as **not solved**: a wire of a span
more than 100 m, and farther than its clamps are apart, from the straight line
between them. The same for a jumper. It comes from a typing error: 1 N for
1000 N, or a jumper's length in millimetres. The check names it (*no usable
solution: the wire of its span 1 hangs … from the straight line between its
ends*). Correct its tension (**Project › Sections**) and run the check again.
Since 2026-12-31 the views name such a jumper too, among what is not solved, and do
not draw it; before, it hung kilometres deep in them, with its values.
The other sections are checked as without it. Before, such a wire made the
check look for points as far beside the whole line as it hangs low, until the
computer had no memory left.

A search that would still reach too far (a distance of 1 000 km typed) stops
at once and says how far. The measure is no limit of a standard: a section that
hangs far too low, but less than its span, is checked as it is.

#### A section too slack for its suspension clamps

Since 2026-12-29 (built, in active development, not approved yet) a section
**in the blocks** whose solve lost some of its wire counts as **not solved**
too. It happens where the tension typed is so small, or the sag typed so large,
that a span hangs by more than about a fifth of its length: the wire can then
no longer be shared out over the suspension clamps, and the solve ended with
less wire than the section is strung with. It then hangs higher than strung, so
its distances to the ground came out too large, and nothing said so. On the
example line every tension from 150 to 3 200 N gave the same wire, at some
3 300 N. The same can happen in one weather case alone, under ice for example.

The check names the section, how much wire is missing, what was typed and the
tensions it was solved with (*no usable solution: … of its … of wire are
missing in it*). Look at the tension or sag typed first (**Project ›
Sections**): with 1 000 N the example's first
section would hang lower than its spans are long, and is not solved either way. If the section really hangs so slack, **Project › Criteria ›
Calculation options › Sections in the blocks › Simplified (equal H)** solves
it as strung ([what that leaves
out](calculation-options.md#sections-in-the-blocks)).

A tension other than the one typed is no error in itself: over the suspension
clamps the spans' horizontal tensions differ from it by some percent on uneven
ground.

Every check on ground, points and wires, the zones, the danger trees, the
temperature limit, the internal clearances, the fields and checks on a
network, `ohl line` and the line summary say so. So do:

| Where | Such a section |
|---|---|
| 3D view, plan, profile and the sheets drawn from them | drawn **dashed red** as every section not solved, with the reason; the jumpers on it are not solved either |
| Sections table | **H [kN]** and **max sag [m]** read *not solved*; a target typed there that only such a wire would meet is refused |
| String checks, wire tensions | no row of it; a red note **NOT CHECKED** with the reason, so the result is never green |
| Structure loads | no load of it; its structures are **incomplete** in that case, also in what is sent to OHL-Structure |
| Stringing chart, clipping offsets, Sagging panel | not made for it, with the reason |
| Clipping in (section window, Sections table, import) | refused, with the reason: with its lengths fixed so, nothing could tell the missing wire any more |
| Bill of materials | counted with all the wire it is strung with, by *Simplified (equal H)*, said in a note |

Since 2026-12-30 (built, in active development, not approved yet) also:

| Where | Such a section |
|---|---|
| Report *Departure angles and blowout* | no angle and no blowout of it; **NOT CHECKED** with the reason |
| Ice shedding, the simplified jump and the jump over time | no distance of it, **NOT CHECKED** with the reason; over time also where it loses wire only once part of its spans have shed |
| `ohl electrical` (line parameters, fields), `ohl lightning` | not among the wires, named with the reason; with a limit to check, exit status 3 (not all checked) |
| As-built wires | its spans are not compared: **NOT ALL COMPARED** with the reason |
| Web viewer, a country server's tiles | not drawn; named with the reason |
| Versions, a branch's **engineering impact** | no sag, tension or clearance on that side; the reason instead |
| `ohl project apply --solve` | counted among those that fail to solve, and named |
| [Sag to the limits](wire-tensions.md#sag-to-the-limits), `ohl tensions --sag-to-limits` | not sagged where only such a wire would keep the rules: **NOT CHECKED** with the reason |
| As-built wires, the temperature at the survey | none where the sag surveyed is larger than that of the hottest wire that can be solved; a note gives the reason |
| `ohl line --calculation-level 3` or `4` | named in each case, with no change of its tension and sag; a note says that the structures' deflection has its forces |

**NOT ON THE SAFE SIDE: with a broken wire, wire lost in that case alone is
not found.** *Left out:* where a load case breaks the whole phase in a span,
how much wire the other spans should hold is not known; only wire missing
already at the stringing condition is found. *Why it can be unsafe:* the loads
of a section that loses wire under that case's ice alone are too small. *What
makes it safe:* solve it with *Simplified (equal H)*, which loses none, or
string it tighter. Since 2026-12-30 the structure loads say so themselves, in
the notes of each load case that breaks a wire of a section in the blocks of
which another span hangs by more than a tenth of its length: the section, that
span and how deep it hangs. The note goes to OHL-Structure and OHL-Foundations
with the cases of the structures the section is on, and stands on their results.

## Survey files

Plain text, one point per line, separated by commas, semicolons, tabs or
spaces. Empty lines and lines starting with `#` are ignored. Coordinates are
metres in the line's coordinate system.

Without a header the columns are `x y z [code] [line]`:

```text
# x, y, z, feature code, breakline id
2600010.00,1200020.00,512.31,GND,
2600030.00,1200020.00,512.80,ROAD,road-left
```

With a header, columns are found by name, so other layouts work too:

| Column | Names |
|---|---|
| x (easting) | `x`, `e`, `east`, `easting` |
| y (northing) | `y`, `n`, `north`, `northing` |
| z (elevation) | `z`, `h`, `elev`, `elevation`, `height` |
| feature code | `code`, `d`, `desc`, `description`, `feature` |
| breakline id | `line`, `breakline`, `string` |

Other columns (e.g. a point number) are ignored, so a PNEZD export only needs
the header `p,n,e,z,d`.

- **Feature codes** are kept with each point (e.g. `GND`, `ROAD`, `XW`).
  The class scheme's survey codes give a code a class (since 2026-12-12,
  [Survey codes](lidar-points.md#survey-codes)): a ground class stays in
  the terrain, any other class leaves it and is checked by the point
  rules of its class, at the object height the code gives. A code with
  no class is ground, as before, and listed. `ohl line` and `ohl zones`
  take the codes of `--lidar-classes` (else the point cloud's scheme,
  else the standard classes, which have none); `ohl line` accepts point
  rules with only `--terrain` then. The other commands reading a survey
  file (`ohl staking`, `ohl electrical`, `ohl lightning`, `ohl report`,
  `ohl cost`) still take every point as ground.
- **Breaklines**: consecutive points (in file order) with the same non-empty
  breakline id are joined by edges the triangulation must keep — ridges,
  ditches, road edges, embankment toes. Without them a triangle may cut
  across a ditch. A breakline edge that would cross an earlier breakline is
  skipped and counted in the output.
- Points with the same x and y are merged: the **highest** is kept (since
  2026-12-24, before by their order), and points more than 1 cm lower are
  counted in the check's notes. To keep both top and foot of a wall, give
  them a few centimetres apart in plan.
- **Heights that no ground has** (since 2026-12-24): a height below
  −500 m or above 9000 m is no height but a mark for "no data" (−9999,
  −32768, 1e30 and others are in use; the ground of the Earth lies
  between about −440 m and 8850 m). Such a point is left out, counted in
  the output, and **the ground is left open where it stood**: no plane is
  laid across, for what is there is not known. A wire over that hole is
  [not checked](#what-was-not-checked) there. Such heights are taken by no
  source: survey files, LiDAR points (left out before the lowest of a cell
  is taken; the gap is then spanned up to the longest triangle side, as any
  other), terrain files (grids and triangles), height services, and
  surfaces stored in a project before. Heights in feet or with another zero that go beyond
  these bounds are said in the same way, not taken silently.

## Ground from LiDAR

```bash
cargo run --release -p ohl-cli -- line LINE.ohl.json --lidar TILES_DIR \
  --lidar-classes SCHEME.ohlc --clearance 8
```

| Option | Meaning |
|---|---|
| `--lidar PATH` | LAS / LAZ file or directory of tiles. (`--pointcloud` instead reads a project's point cloud or a COPC file, only the blocks or octree nodes of the corridor: [Point clouds](project.md#point-clouds).) |
| `--lidar-classes FILE` | Class scheme (below); default: ASPRS LAS 1.4 standard classes. |
| `--ground-role ROLE` | Classes with this role make the terrain surface (default `ground`). |
| `--corridor M` | Points within M of the spans' chords are read (default 60 m), farther out where the rules look farther from the wires as they swing (2026-12-26: said, *read within … m of the spans' chords, as far as the check looks*). Every tile is read (the bounds in tile headers are not trusted); points flagged *withheld* are left out. |
| `--max-edge M` | Longest triangle side (default 50 m): no ground is invented across larger gaps. |
| `--thin M` | Optional: keep the lowest ground point per M × M cell. Without it every ground point counts ([A long line, every ground point](#a-long-line-every-ground-point)). |
| `--time-limit SECONDS` | How long the rules may be checked against the points where there are more than are held at once: above some 4 million of the rules' classes near the line they are read a second time, a stretch at a time, each checked in every weather case (since 2026-12-30; the same results, the memory of three stretches). Default: 15 minutes and 20 s per million points, for each weather case. Ended there, what was found stays, the points not compared are said as *NOT ALL CHECKED*, and the exit status is 3 (1 where something is not kept). |

#### A long line, every ground point

Since 2027-01-01, in active development (not approved yet). With a point cloud
stored in a project, the ground of `ohl line` and of `ohl thermal` is made in
[pieces of 1 km](../theory/terrain.md#the-ground-in-pieces), each when the
spans near it are checked, and let go when it is far behind. Every clearance,
every span without ground and every row are the same to the last digit as with
the ground made at once. The first lines say how many points and pieces it
has:

`ground: LiDAR ground: every point of classes [2, 9, 11]: 1200000 points, 6 pieces of 1 km, each made where the wires are checked`

- **Memory:** the pieces kept take at most 1.5 GB, those being made about
  1.7 GB, whatever the length of the line. With the line, its points and what
  the system keeps back for the program, 7 to 8 GB in all with 24 million
  ground points and with 224 million (measured); made at once it would be
  some 330 bytes a point, 9.6 GB and about 70 GB.
- **Time:** the pieces are made on every core: 44 s with 24 million points
  (at once 32 s), 12 minutes with 224 million. `--thin 1` takes as long as
  before, and 2 GB. `ohl thermal clearance-limit` goes from section
  to section: 24 million points in 3.7 GB (at once 8.7), a tenth slower.
- **A piece that cannot be made** (the file cannot be read there): every span
  near it is said as *NOT CHECKED, NOT ON THE SAFE SIDE* with the reason, in
  the list and in the CSV, and the exit status is 3 where nothing else is
  found. No other height is ever taken for it. The distance to what there is
  of the ground is given all the same.
- **The points changed while it runs** (an import into the same project): it
  ends and asks to be run again, as before.
- **Made at once all the same:** a LAS or LAZ file, a COPC file, a
  `--terrain` file, `--max-edge` above 256 m, and a run that draws the ground
  (`--html`, `--drawings`, `ohl drawing`, the reports). Above 30 million
  ground points such a run first says how much memory it takes, and goes on.
  The other commands make it at once too.

`ohl lidar info PATH --classes [--scheme FILE]` lists the tiles and counts the points of every class, with the scheme's names and roles (`ohl lidar info examples/synthetic-line/synthetic-lidar.las --classes`: the example's invented tile, ground, vegetation, a building and wire points).

### Class schemes (`.ohlc`)

What a class number means depends on who classified the data — the ASPRS LAS standard, or a utility's or surveyor's own specification. A class scheme names every class and gives it **roles**; tools select classes by role, so any classification works. A class can have several roles, and roles are free words:

```toml
format = "ohl-lidar-classes"
version = 1
id = "my-survey"
name = "Survey company X, project Y"
source = "Survey specification v2"   # optional: where the scheme comes from

[[class]]
code = 1
name = "Terrain"
roles = ["ground"]

[[class]]
code = 5
name = "Asphalt road"
roles = ["ground", "road"]
```

The ASPRS LAS 1.4 scheme is in [`libraries/lidar-classes/asprs-las-1.4.ohlc`](https://github.com/Gay-Lussac/OpenOHL/blob/main/libraries/lidar-classes/asprs-las-1.4.ohlc) (ground: 2, water 9, road surface 11). Used by OpenOHL: `ground` (the terrain surface), `vegetation` (vegetation analysis), `conductor` and `shield_wire` (as-built wire fitting), and any role a clearance rule names; the application also colours points by role. Suggested: `vegetation`, `building`, `water`, `road`, `railway`, `bridge`, `structure`, `insulator`, `conductor`, `shield_wire`, `load_object`, `other_line_structure`, `other_line_conductor`, `object`, `noise`, `temporary`, `unclassified`.

On a real 25 km line (private data, checked locally), ground built this way from 99.6 million LiDAR points (11.3 million in the utility's ground classes, 22.6 million triangles, about one minute) gave span clearances matching those on the TIN of a commercial program to a median of 2 mm (94 % of 930 spans within 10 cm).

A class may have a display **colour**, `color = "#rrggbb"`; without one, its colour comes from its roles (ground brown, vegetation green, buildings red, water blue, wires yellow…). In the application, Project › Terrain › Survey data › **Class colours…** edits them per class and saves the scheme to a file ([Class colours](lidar-points.md#class-colours)); the scheme used is each user's choice (for a project or every project), so the same point cloud can be read with another scheme (e.g. a utility's own class numbers stored as ASPRS).

### The ground made after the opening

In OHL-Design a line with more than 20 million LiDAR points opens before its
ground is made (built 2026-12-17, in active development, not approved yet):
the lines, the points and a height model are there first, and the status bar
says **making the ground from the LiDAR points…** until the ground is there.

**Nothing is calculated without the ground.** Until it is there, **Run** and
**Run again** are grey in every check window with the reason beside them, a
result kept from before stays as it was, the wire clearance
check asked for earlier starts by itself once the ground is there, drawings,
tower spotting and the staking table say why they wait, and the project
cannot be edited (a structure placed then would not stand on the ground).
The measuring tools say that the ground is still being made.
Moving the views, selecting, and choosing the routes worked on do not wait.
Where the ground cannot be made, the status bar says **no ground** with the
reason on hover, and the checks stay refused. The next opening takes the
ground kept on this computer
([The grounds made from LiDAR points kept](calculation-options.md#the-grounds-made-from-lidar-points-kept)).

**Near the routes worked on first.** The ground is made in pieces of 1 km
([The ground in pieces](../theory/terrain.md#the-ground-in-pieces)). At the
opening, and whenever other routes are ticked in **Versions › Working on…**,
the pieces within 100 m of the spans of the routes worked on are made, and
what needs the ground waits for those only (a few seconds; the status bar
says so). A piece anywhere else is made when something asks for it — a
height looked up, a check reaching beyond, the staking table of the whole
line —, so that no result is ever worked out where a piece is missing. The
3D view, the plan's contours and the lines on the ground show the pieces
made so far: the ground of routes not worked on may not be drawn. The
alignments and their points are draped on those pieces, and the 3D view
turns about the ground drawn under the cursor: where no piece is there yet,
an alignment is drawn at the heights of its points. A piece
that cannot be made (the project file moved away, say) refuses what asked
for it, with the reason. Where the pieces of the routes worked on alone would take
more than the [memory set for the ground and the LiDAR
points](calculation-options.md#the-memory-for-the-ground-and-the-lidar-points),
the ground is refused with the amounts, and the checks with it; ticking fewer
routes or setting more memory makes it.

**After the points or classes change** (since 2026-12-28; built, in active
development, not approved yet). Another class scheme with other ground
classes, points imported, ground points edited or an edit of them undone:
the ground is made again, on a small line too. From the change on

- every result on the ground is **out of date** and says so, before the new
  ground is there;
- what needs the ground **waits** for the new one, as at the opening: Run
  grey with the reason, the wire clearance check started by itself
  afterwards, the project not edited (**Undo** works, but not [while points
  are imported](lidar-points.md#while-points-are-imported));
- the views go on drawing the ground of before until the new one comes.

The wait was 2 seconds on a 20 km line with 20 million LiDAR points; it grows
with the points near the routes worked on. Another change meanwhile is waited for too. Of a long line only the pieces
near changed points are made again where the others are
[kept on this computer](calculation-options.md#the-grounds-made-from-lidar-points-kept).
Where the points hold too few of a ground class afterwards, there is no
ground any more, and the status bar says so.

### LiDAR points by place

Where a line has more LiDAR points than are held in memory (a thinned share
of them is, for the views; built 2026-12-17, in active development, not
approved yet), the profile and the cross-sections read the points near them
from the project file: every point where they are few, else the finest
level of detail that holds them (a quarter, a sixteenth, … of the points),
spread over the place. The view says which share it shows, and while they
are read the thinned share is shown, said too. The checks never take the
points held for the views: they read theirs from the file.

The 3D view draws as many points as its budget asks for ([Point
budget](desktop-app.md#point-budget)), fewer where the memory set for the
ground and the points is reached; it says so at its top left.

**The points per class are counted after the opening** (built 2026-12-25, in
active development, not approved yet). Of a project's cloud of more than
20 million points the window opens before its points are counted by class:
the counting reads the list of the cloud's blocks, which grows with the
points. While it lasts the status bar says *counting the LiDAR points…*
(on hover: what waits). The checks wait for it — their notes on withheld
points and their time limits come from the counts —: **Run** is grey with
the reason, and a check asked for before starts by itself or says why it
did not run. The lists of the classes, **Edit LiDAR points** and **Build
from LiDAR** say that the points are still being counted, and the 3D view
draws its points once they are. Moving the views, editing the line and
choosing the routes worked on do not wait. Points changed meanwhile are
counted again; no count is ever shown half read. Where the points cannot be
counted (the project file moved away, say) the status bar says so in red
with **Read again**, and no check runs until they are.

A project file written before 2026-12-18 has no index of its LiDAR blocks: it
is made once, after the first opening (*making the index of the LiDAR
blocks (once)…*). Nothing can be written to the project until it is there,
said with the reason where an edit is tried. Closing the project, or opening
another, stops both.

## The terrain surface

The points are triangulated (constrained Delaunay, the
[spade](https://crates.io/crates/spade) library) into a TIN. A finished
mesh (an imported TIN, or the output of a terrain-building plugin) can be
used as it is. The ground
height anywhere inside the surveyed area (the convex hull of the points) is
the linear interpolation on the triangle below. Outside it there is no
ground: spans that are not fully over the survey are reported.

How exact the surface is, and where it is not on the safe side:
[The terrain surface (TIN)](../theory/terrain.md#the-terrain-surface-tin).

## Backgrounds: orthophotos, maps and drawings

Orthophotos, maps and DXF drawings kept in the project and drawn under
the line — **File › Import › Orthophotos or maps…**, **File › Import ›
DXF drawing…** and **Project › Terrain › Backgrounds** — have a page of
their own: [Backgrounds](backgrounds.md).

## Terrain surfaces in the project

A project keeps any number of terrain surfaces (TINs) by name; one is
the ground. **Project › Terrain › Terrain surfaces (TIN)…** — importing,
building from the LiDAR, the ground, the checks' surface, rename, export,
delete, and the `ohl surface` commands — has a page of its own:
[Terrain surfaces (TIN)](terrain-surfaces.md).

## Clearance

For every span (and every jumper, reported as `jumper:<id>`) the **vertical** distance from the wire's surface down to the ground is
evaluated under every piece of the solved wire, at every TIN edge crossing,
and the smallest value is reported with its location (the point on the
wire's axis it is measured from).

**Every clearance is to the conductor's surface** — to the ground, to
LiDAR points, to other wires, in zones, for vegetation, galloping, the
right of way and the distance between conductors: the distance measured
from the conductor's axis (each subconductor's) less

- the conductor's **radius**: half its diameter, and in a weather case
  with ice half its iced diameter — \\( d/2 + t \\) for a radial thickness
  \\( t \\), \\( \sqrt{d^2 + 4A/\pi}/2 \\) for an ice load (its area
  \\( A \\) from the case's ice density, else glaze ice, see
  [Weather cases](weather.md#how-ice-loads-a-wire));
- the **polyline's bound**: the wire is a polyline of closely spaced points
  on the solved catenary, and between two points the catenary lies off
  their chord by at most the sagitta \\( R - \sqrt{R^2 - L^2/4} \\) of the
  piece's length \\( L \\) on a circle of radius \\( R = H/w \\) — the
  catenary curves at most \\( w/H \\), at its low point (a few
  millimetres: about 1.8 mm for the 4.8 m pieces of a 305 m span of the example line
  at \\( H/w \\) ≈ 1570 m);

and between two wires, both wires' radii and bounds. A clearance reported
is therefore never more than the exact one to the surface.

How exact the clearances are (labels as in the [theory manual](../theory/conventions.md#conservative-assumptions-and-simplifications)):

- **Conservative:** the polyline's bound is taken off every clearance, below and above the wire, although the catenary lies below its chords (a clearance to a target above the wire is low by up to twice the bound, a few millimetres). Exact: the distance to the catenary itself.
- **Conservative:** the radial distance to the ground is taken from points every 0.5 m (at most) along the wire, and the shortest one \\( D \\) is lowered to \\( \sqrt{D^2 - (s/2)^2} \\) for points \\( s \\) apart: no point of the wire between them can be nearer the ground than that (where the wire comes nearest, it runs square to the line to the ground, so the nearest point taken is at most \\( \sqrt{d^2 + (s/2)^2} \\) away). The clearance is low by at most \\( s^2/8d \\) (3 mm at 10 m). Exact: the distance from the continuous wire.
- **Conservative:** in a weather case with ice, the iced radius all along every wire (the case's ice on every span, as for its loads). Exact: the ice where it is.
- **Simplification:** a wire swung by the wind lies off its chords in the swung plane, so its plan position too differs from the polyline's by up to the bound times the sine of the swing; over ground sloping across the line the ground under it is then higher or lower by the slope times that (micrometres to a millimetre, either way). Exact: the distance to the catenary itself.
- Bundles: each subconductor where the bundle's spacing puts it, to its own surface (exact for the bundle's geometry); galloping and the right of way take the bundle's outer envelope ([Galloping](../theory/galloping.md)).

Several weather cases are checked together with [envelopes](#envelopes-over-weather-cases); exclusion zones near the wire ends are rule fields (`exclude_near_ends`, `exclude_spans_at`); the plan and profile sheets draw the required-clearance line and the violations.

## Example data

[`examples/synthetic-line/synthetic-survey.csv`](https://github.com/Gay-Lussac/OpenOHL/blob/main/examples/synthetic-line/synthetic-survey.csv)
is invented ground for the synthetic example line, generated by
[`make_synthetic_survey.py`](https://github.com/Gay-Lussac/OpenOHL/blob/main/examples/synthetic-line/make_synthetic_survey.py):
smooth ground through the structure bases, an 8 m hill under span T2–T3 and a
road embankment surveyed as two breaklines across span T4–T5.
