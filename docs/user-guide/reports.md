# Reports

*Built 2026-12-12, in active development (not approved yet); roadmap
O34, parts 1 and 2.* One window, **Plans & sheets › Reports…**, makes
four reports of the line as documents:

- **Line summary** — statistics, circuits, structures; for every span
  the attachment points, the mid-span point and the low point in one
  weather case with the ground under them; the sections with their
  stringing, ruling span, sagging data and wire lengths.
- **Criteria report** — the weather cases, the final conditions
  (Creep-Stretch), each section's state, the rule files (clearance,
  tension, string, internal, lightning and ice-shedding rules, each file
  also as written), the load cases and the settings (Calculation
  options, Default values, Bimetallic conductor model).
- **Structure heights** — each structure's highest point and its height
  above the ground, and each span's wire at its highest above the
  ground, flagged above a limit (aviation marking) you give or a rule
  file gives.
- **Clearance report** — the findings of the last vertical or radial
  clearance check (Checks › Ground clearances) in a table, and **a
  cross-section at each finding**, drawn to scale: the wires there in
  the finding's wind position, the wire point checked, the target, the
  ground, the required zone, the distance and the required value
  ([below](#clearance-report)).

Each report is **one printable page** (HTML, no external resources:
open it in any web browser and print it, or print it to PDF; headings
stay with what follows and a table's header repeats on every printed
page). The line summary, the heights and the clearance report also go
to **KML** (Google Earth and GIS, WGS84) and to **shapefiles** (the
line's coordinates).
None of them changes the line, and every number is one the program
already shows elsewhere — tested: the spans' points, sags and tensions
are the solved weather case's (as a span's properties and
`ohl line --spans-csv` give them), the sagging data the section window's
[Sagging panel](sagging.md)'s, the wire lengths the bill of materials'
cut lengths, the clearance report's findings the check's own as its
window and `ohl zones` list them. The command line gives the same: `ohl report`
([below](#on-the-command-line)). Implemented in `crates/ohl-reports`
(the reports), `crates/ohl-document` (the printable page every report
shares, also the [stringing charts](stringing-charts.md)') and the
window `crates/ohl-app/src/reports.rs`.


## The window

**Plans & sheets › Reports…** opens the window on its **Setup** tab. Set
the three numbered parts, then **Run** at the bottom: the footer says
beforehand what a run computes and about how long it takes (estimated
before the first run, from the last run after); while it runs a bar
shows the sections done and the time left, and **Stop** ends it (the
sections made are kept, and the report says it was stopped). The
**Results** tab opens when it is done. A banner says when the line
changed since the last run; **Run** again then.

![The Reports window, Setup tab, on the synthetic example: the line summary chosen, the circuits, routes, sections and the weather case of the points, the sagging data and wire lengths ticked](../images/reports/reports-setup.png)

### 1 Report

| Control | What it does | Default |
|---|---|---|
| Line summary, Criteria report, Structure heights, Clearance report | The report made; under them what it holds. | Line summary |

### 2 What it covers

| Control | What it does | Default |
|---|---|---|
| Circuits, Routes and alignments, Sections | As in the checks: the sections of the circuits, routes or alignments ticked, or ticked one by one (none ticked: the whole line). The summary takes these sections and the structures holding them; the heights the structures holding them. | The whole line |
| Weather case (line summary) | The weather case of the spans' attachment, mid and low points. Each section is in its own state (initial, after creep, after load, max sag; Sections table). For the lowest points take the case of the largest sag (the hottest or the iced one). A case not solved yet is solved in the run. | The case shown |
| Weather case (structure heights, with the wires) | The weather case of the wires' heights above the ground. For the highest wires take the coldest case without wind and ice (the least sag). A case not solved yet is solved in the run. | The coldest case without wind and ice |
| Vertical clearances, Radial clearances (clearance report) | Which check's **last run** the report takes (Checks › Ground clearances › Vertical clearances… or Radial clearances…): its rules, wind, circuits and routes as its window has them. Under the choice: how that run stands — not run yet, how many spans were below a rule and how many cross-sections it holds, or, in orange, what changed since (the line, the LiDAR points, the ground, the window's rules or settings: run the check again). | Vertical clearances |

The criteria report is always the whole line's. The clearance report
covers what its check covered.

### 3 Options

| Control | What it does | Default |
|---|---|---|
| Sagging data (line summary) | Per section the Sagging panel at its stringing temperature: per span the length, sag, horizontal tension, catenary constant and the return time of 3 waves; the ruling span. About 2 ms per section. | Ticked |
| Wire lengths (line summary) | Per section the cut (unstressed) lengths of the bill of materials, per wire and for every subconductor, and their totals by wire type. About 2 ms per section. | Ticked |
| Wires' height above the ground (structure heights) | Each span's wire at its highest above the ground under it, in the weather case of *2 What it covers*, flagged above the limit too. About 0.03 ms per span on one thread, the sections side by side ([Time](#time)); the case is solved first when it is not solved yet. Without a ground surface the wires are left out, said. | Ticked |
| Height limit (m) (structure heights) | The height above the ground above which a structure or a wire is flagged (aviation marking), from the rules that apply to the line. **Empty: the lowest `[aviation]` limit of the project's rule files** ([below](#the-aviation-limit-in-a-rule-file)), said in the report with its file; none there either: **not checked** — the report says so. The program assumes no number. | Empty |
| (clearance report) | No options: the report is the check's. Cross-sections are drawn for the worst 1000 findings below a rule and for every rule's lowest clearance; the table lists every finding. | — |

### The report

![The Reports window, Results tab: the line summary of the synthetic example, its notes, the buttons for the printable page, KML and shapefiles, and the spans' table](../images/reports/reports-summary.png)

At the top, what was made in one line (in red when a structure is
above the limit, a section was not made in full, or the run was
stopped); under it, always written, what is **NOT ON THE SAFE SIDE**;
then **Notes**: how each value is defined, which state and weather case
it is in, and the sections not made with why.

| Button | What it does |
|---|---|
| Printable page (HTML)… | Writes the whole report as one page. Open it in a web browser to read it, print it or save it as PDF. |
| KML… | Writes its points and lines in WGS84 (from the line's coordinate system; refused, said, when the line has none or an invented one), heights kept above sea level (not corrected to a geoid). Flagged structures red. Greyed for the criteria (no points). |
| Shapefiles… | Writes its points and lines as zipped shapefiles in the line's coordinates (`.shp`, `.shx`, `.dbf`, `.cpg`, and `.prj` for an EPSG system). Greyed for the criteria. |

Under the buttons, the report's main table (sorted, filtered and copied
as every result table; **CSV…** writes it): the line summary's spans
(its sections when there is no weather case), the heights' structures
(those above the limit red), the criteria's weather cases, the
clearance report's findings (those below a rule red).

![The Reports window, Results tab: the structure heights of the synthetic example with a limit of 28 m, the structures above it red, the wires above it counted in the verdict](../images/reports/reports-heights.png)

## What each report holds

### Line summary

1. **What it holds**: the coordinates (the line's system), the weather
   case and how the spans' values are defined, where the ground comes
   from, and what is not on the safe side.
2. **Statistics**: structures, structure types, sections, spans between
   two structures (horizontal, between the structures' centres:
   shortest, mean, longest, added up), wire spans, circuits, the
   alignments' centrelines added up; with a weather case the least
   height of a low point above the ground under it and the largest sag,
   each with its span.
3. **Circuits**: name, system, voltage, sections, description.
4. **Structures**: id, type, extension, position (the base), the ground
   under the centre, routes.
5. **Spans** (with a weather case): per span its section, number,
   structures, circuit and phase, the section's state; the attachment
   points (the clamps as solved in that case: a swung suspension string
   moves them), the mid point (the wire at half the horizontal distance
   between the clamps) with the ground under it, the low point with the
   ground under it and its height above it, the sag (the largest
   vertical distance below the chord), H and T max (per wire).
6. **Sections**: circuit, phase, wire, bundle, first and last
   structures, spans, state, how it is strung, ruling span, cut length
   per wire and for all wires.
7. **Sagging data** (ticked): per section, at its stringing temperature,
   initial and in the blocks, bare wire, still air — the Sagging panel.
8. **Wire lengths by wire type** (ticked): the cut lengths added up by
   wire type and role (conductor, earth wire). No stringing allowance:
   the bill of materials adds it.

Its GIS layers: `structures`, `attachments`, `mid_points`, `low_points`
(with `ground_m` and `above_m`) and `spans` (the wire as solved, a line
per span), each with the section, span, structures, circuit, phase,
state and weather case.

### Criteria report

The weather cases (temperature, wind, ice, tags, description, and where
they come from); the final conditions (the cases after creep and after
load, the hot stages); how many sections are in each state; each rule
file of the project (the clearance rules, and those of the wire
tension, string, internal clearance, lightning and ice-shedding checks,
where they exist): the clearance rules as a table (to what, vertical,
radial, weather cases, calculation), the other rules by name, then the
file **as written**; the load cases (weather case, wire condition,
factors, broken or removed wires) and the file as written; the settings,
one row each. Nothing in it is computed.

### Structure heights

Per structure its type, position, the ground under its centre, its
**top** (the highest point modelled: its points, the points of its
members, its wire points, as drawn) and its **height** — the top above
the lower of its base and the ground under its centre (the larger of
the two heights). With a limit, those above it are flagged (red,
*above*), and the count is said; without, *unchecked*. Its GIS layer
`heights` holds the top, the height, the limit and the flag.

**Wires** (ticked, with a ground surface): per span the wire at its
highest above the ground under it — a span over a valley can stand
higher than the structures at its ends — with where (x, y, the wire's
height and the ground's), in the weather case chosen, flagged above
the same limit. It is found as the ground clearances are, at every
crossing of the ground's triangles along every piece of the wire's
solved polyline, where the ground and the piece are both straight; the
polyline lies on or above the wire (its points on the catenary, the
wire sagging between them), so the height is never less than the
wire's. Spans with no ground under them are counted and said. The
page's **Wires** table and the GIS layer `wire_heights` hold them; the
window's table lists the structures, its verdict counts both.

#### The aviation limit in a rule file

A rule file (`.ohlr`) may keep the limit, so that it stays with the
project and a design code's preset can give it:

```toml
[aviation]
height_limit = "60 m"   # above the ground; a structure or a wire higher is flagged
source = "where the limit comes from (a law's article, a code's clause)"
```

The table is optional (rule file version 3, written only when a file has
it; older files read as before); an empty table, or none, gives no
limit. The report takes the **lowest** limit of the project's rule files
(the clearance rules and the checks' rule files; on the command line
`--rules`, else every `.ohlr` next to the line) and names its file and
source. A limit typed in the window, or `--height-limit`, overrides it,
said as *given in the Reports window* / *given with --height-limit*.
The program writes no number of its own. (The Vertical and Radial
clearances windows keep only their rules in their files: an `[aviation]`
table belongs in the project's rule file.)

### Clearance report

Made from the last run of **Checks › Ground clearances › Vertical
clearances…** or **Radial clearances…**: nothing is computed again — the
findings, distances and required values are the check's, in the order
its window and `ohl zones` list them (tested). The check keeps, as it
runs, a cross-section at each finding while its wires are solved
(about 0.2 ms per cross-section, [Time](#time)).

1. **What it holds**: the check (which window, vertical or radial), the
   sections and wind positions solved, how found, required and margin
   are defined, what the drawings show, and what is **NOT ON THE SAFE
   SIDE** (the check's own notes, the structures rigid in the wire
   solve, sections not solved; an out-of-date check, below).
2. **Rules**: each rule's voltages, weather cases, distance, targets and
   wires.
3. **Findings**: those below their rule (worst first, red) and each
   rule's lowest clearance that keeps it: the drawing's number, the
   rule, the span and its structures, circuit and phase, the case and
   the wind position, the target, found, required and margin (m), how
   many pieces or points were too close, the wire point and the target.
   A screen rule: the distance in plan and its band, as its window says.
4. **Notes**: the check's other notes.
5. **Cross-sections**, one per finding: a heading with the span, the
   rule, found, required and margin; a line with the structures, the
   circuit, the case and wind, the target and the two points; and the
   drawing.

![A cross-section of the clearance report on the synthetic example: the wire point found, the vertical zone of 30 m below it, the ground target and the distance measured, the other wires crossing the plane](../images/reports/clearance-cross-section.png)

The drawing is to scale (the same scale across and up), in the vertical
plane through the wire point found, square to the span in plan, looking
along the span from its back structure to its ahead one (right is
right), at least 15 m and up to 100 m each side:

| What | Drawn |
|---|---|
| Wires crossing the plane | Black dots, labelled *section/span*: every span and jumper solved in the finding's wind position, their centre lines |
| The wire point checked | Red (below its rule) or blue (a rule's lowest), labelled with its span |
| The target | × — brown for the ground, purple for a LiDAR class, named |
| The ground | Brown, filled: the surface the rule checks along the plane |
| The required zone | Red, dashed: a vertical rule's zone (its width either side, its distance deep, from the wire's centre line), a radial rule's circle of its distance, a screen's band |
| The swing band | Blue: on a swing arc, the wire anywhere between its blowouts (widened by its margin), its axis a dot |
| The distance | Black: as the check measured it (vertical: straight over the target, the wire's height carried across dotted), written *found < required* in red or *found ≥ required* in blue |

The check measures to the wire's **surface** (its radius and the most
its polyline lies off it taken off); the drawing shows centre lines and
draws the zone from the centre line — the numbers written are the
check's. A target off the plane (a vertical rule takes the wire at its
lowest over a slice 0.2 m deep) is drawn where it stands across and its
distance along is said.

![The Reports window, Setup tab, the clearance report chosen: the Vertical clearances window's last run, its findings and cross-sections](../images/reports/reports-clearances-setup.png)

![The Reports window, Results tab: the clearance report of the synthetic example, every span below a ground rule of 30 m, its findings red](../images/reports/reports-clearances.png)

Its GIS layers: `clearance_points` (the wire point found) and
`clearance_marks` (the segment measured), each with the drawing's
number, status, rule, span, structures, case, wind, target, found,
required and margin; those below their rule red in KML.

**An out-of-date check**: when the line, the LiDAR points, the ground or
the window's rules or settings changed since the check ran, the Setup
tab says what in orange, and the report opens with *NOT ON THE SAFE SIDE
— the check is out of date* (what changed, why that can bring a wire
closer, and to run the check again).

## Not on the safe side

Each report says what it leaves out, why that can be unsafe and what
makes it safe:

- **Line summary, one weather case**: the points are those of the case
  chosen; in a hotter or iced case the wires hang lower. Make the
  summary in the case of the largest sag, and take the clearances from
  Checks › Ground clearances, which go through every case.
- **Line summary, the height above the ground is not a clearance**: on
  sloping or uneven ground the wire comes nearest the ground away from
  its lowest point and away from straight under it. Take the clearances
  from Checks › Ground clearances.
- **Line summary, sheave friction** (sagging data): the sheaves are
  taken frictionless; sag on control spans near both ends of the
  section and check the sags after clipping in.
- **Structure heights, the wires in one weather case** (with the wires):
  in a colder case, or with a section in an earlier state (initial
  rather than after creep), a wire over a valley hangs higher; take the
  coldest case without wind and ice (the default) and, for the highest
  wires, the sections' initial state. **Without the wires** (no case or
  no ground): a span over a valley can stand higher above the ground
  than its structures; make the report with a weather case and the
  ground, or read the wires' height in the profile.
- **Structure heights, what is not modelled**: fittings, lightning rods,
  antennas and lights not modelled stand above the top; add them to a
  structure close to the limit, or model them.
- **Structure heights, the ground under the centre only**: on a slope
  the ground beside the structure lies lower; for a structure close to
  the limit take the height from the lowest ground at its feet.
- **Clearance report**: what its check says is not on the safe side
  (the structures rigid in the wire solve, the swing band's levels, …),
  sections the check did not solve, and a check out of date (above).

## On the command line

```bash
ohl report summary  LINE --weather CASES.ohlwc [--case NAME] [--terrain SURVEY.csv | --surface NAME] \
    [--section ID …] [--circuit NAME …] [--no-sagging] [--no-wire-lengths] [--threads N] \
    [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report criteria LINE [--weather CASES.ohlwc] [--rules R.ohlr …] [--load-cases L.ohllc] [--html F.html]
ohl report heights  LINE [--terrain SURVEY.csv | --surface NAME] [--height-limit M] [--rules R.ohlr …] \
    [--weather CASES.ohlwc [--case NAME]] [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report clearances LINE --rules R.ohlr [--measure vertical|radial] [--weather CASES.ohlwc] [--case NAME] \
    [--terrain SURVEY.csv | --surface NAME] [--cloud SPEC | --no-cloud] [--circuit NAME …] \
    [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
```

The heights' limit is `--height-limit`, else the lowest `[aviation]`
limit of `--rules` (else of every `.ohlr` next to the line); the wires
are in it with `--weather` and the ground, in `--case` (default: the
coldest case without wind and ice). The clearance report runs the check
as `ohl zones` does with the same rule file, weather, ground and point
cloud (the rule file's `[check]` and `[wind]` taken), prints its
findings, then writes the report; `--csv` writes its findings table.

`LINE` is a line file (`.ohl.json`) or a project (`.ohl`), with the
library options of `ohl line`. The weather case of the summary's points
is `--case` (default: the first of `--weather`; without `--weather` the
summary has no points, said). The ground is `--terrain` (survey points)
or `--surface` (a project's stored surface); for a project its surface
of the checks, else its active surface, is taken by default. The
criteria take every `.ohlr` file next to the line unless `--rules` is
given, and the one `.ohllc` next to it unless `--load-cases` is. `--csv`
writes the main table (the summary's spans, else its sections; the
heights' structures).

```bash
ohl report summary examples/synthetic-line/synthetic-line.ohl.json \
    --weather examples/synthetic-line/weather-cases.ohlwc \
    --terrain examples/synthetic-line/synthetic-survey.csv --html summary.html
ohl report heights examples/synthetic-line/synthetic-line.ohl.json \
    --terrain examples/synthetic-line/synthetic-survey.csv --height-limit 28 --html heights.html
ohl report clearances examples/synthetic-line/synthetic-line.ohl.json \
    --rules examples/synthetic-line/clearance-rules.ohlr --measure vertical --no-cloud \
    --weather examples/synthetic-line/weather-cases.ohlwc \
    --terrain examples/synthetic-line/synthetic-survey.csv --html clearances.html
```

## Time

Measured on the synthetic country (12 000 pylons, 50 936 sections,
102 104 spans; `ohl_synth::country`, the weather cases of the example;
optimised build, 5 threads — the window's default, half the computer's —,
load average 6 to 11; part 2's rows load average 2 to 4), by

```bash
cargo test --profile bench-fast -p ohl-reports --test country_speed -- --ignored --nocapture
```

| Step | Time |
|---|---|
| The weather case of the points solved (when it is not solved yet) | 15.8 s (50 934 of 50 936 sections) |
| The line summary without sagging data and wire lengths | 2.1 s |
| … with the sagging data | 22.5 s (2.0 ms per section on one thread; 61 sections not made: the Sagging panel does not settle at their stringing temperature, said) |
| … with the wire lengths | 21.5 s (1.9 ms per section on one thread; 3 not made, said) |
| Its printable page | 0.35 s (70 MB), 0.51 s with the sagging data (101 MB) |
| Its shapefiles | 8.0 s (153 MB zipped: 102 104 spans' wires and their points) |
| The structure heights with their page | 14 ms (12 000 structures) |
| … the wires' heights above the ground (part 2; a corridor TIN of 60 000 points) | 0.66 s (102 104 spans; 0.03 ms per span on one thread); the page 0.15 s (29 MB) |
| Clearance report: the cross-sections, kept by the vertical check as it runs (a ground rule of 30 m: 96 177 spans below) | 0.17 s for the 1000 drawn (0.17 ms each), within the check's 79 s |
| … the report: its rows and page with 1000 drawings | 0.49 s (47 MB) |
| … its shapefiles | 2.5 s (15 MB) |

Before **Run** the footer estimates from these times (then from the last
run). A whole country's page is large for a web browser: for printing,
take a route or a circuit (*2 What it covers*); the CSV and the
shapefiles take the whole.
