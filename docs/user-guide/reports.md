# Reports

*Built 2026-12-12, in active development (not approved yet); roadmap
O34, parts 1 to 3; the seventh report 2026-12-23, seven more 2026-12-25,
three more 2026-12-26.*
One window, **Plans & sheets › Reports…**, makes seventeen reports of the
line as documents:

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
- **Wire clearance report** — the findings of the last wire clearance
  check (Checks › Wire clearances: between the line's wires, to other
  lines, to the ground and LiDAR points by a rule file) and **a
  cross-section at each**: both wires of a pair in their own case and
  wind, the wires there, the ground, the required zone
  ([below](#wire-clearance-report)).
- **Internal clearance report** — every part measured by the last
  internal clearance check (Checks › Internal clearances) and **a view
  to scale at the worst**: the structure's members round the part, the
  wires and strings in the row's case, the required distance
  ([below](#internal-clearance-report)).
- **Galloping report** — every pair of wires compared by the last run of
  Checks › Galloping ellipses and **a cross-section at each pair closer
  than required**: both wires at rest and their ellipses
  ([below](#galloping-report)).
- **Temperature limited by the clearances** — per section the highest
  temperature that keeps every ground and point rule, from the last
  search of Checks › Thermal rating › Clearance, **a cross-section** at the
  clearance that fails just above it, and the current that heats the wire
  to it ([below](#temperature-limited-by-the-clearances)).
- **Vegetation and danger trees** — the findings of the last run of Checks ›
  Vegetation in work sites, **a cross-section** at the worst point of each,
  and always the questionable trees, whose fall could not be checked
  ([below](#vegetation-and-danger-trees)).
- **Load cases by a design code** — the table of Project › Structures ›
  [Load cases of every structure by a design code](line-made-cases.md):
  each structure's kind, load cases, usage and what is not checked
  ([below](#load-cases-by-a-design-code)).
- **Wind and weight spans** — at each wire point of each structure the
  wind span and the weight span of the back span, of the ahead span and
  the whole, in every weather case and condition of the wires ticked
  ([below](#wind-and-weight-spans)).
- **Departure angles and blowout** — the vertical and horizontal angle of
  the wire back and ahead of each wire point and the angle it turns,
  with the wind from both sides; how far each span is blown out to the
  right and to the left of the alignment
  ([below](#departure-angles-and-blowout)).
- **Structure loads** — the loads on every structure in every load case of
  the last run of Checks › Structure loads, factored and not, with **a
  drawing of the forces**; where the routes' parameters differ, under which
  set or combination of sets ([below](#structure-loads)).
- **Usage** — how much of what is allowed the wires, the strings and the
  structures use, the governing row of each, from the last runs of their
  checks ([below](#usage)).
- **Alignment points** — station, coordinates, line angle, the lengths
  between and the structure at each ([below](#alignment-points)).
- **Material per structure** — the bill of parts as a page: each
  structure's parts with where they come from, and all of them added up
  ([below](#material-per-structure)).
- **Wire data** — every field of the wire types the line uses, their
  source, and their stress-strain polynomials with the curves
  ([below](#wire-data)).

Each report is **one printable page** (HTML, no external resources:
open it in any web browser and print it, or print it to PDF; headings
stay with what follows and a table's header repeats on every printed
page). All but the criteria, the load cases by a design code, the
usage and the wire data also go to **KML** (Google Earth and GIS, WGS84) and to **shapefiles** (the
line's coordinates).
None of them changes the line, and every number is one the program
already shows elsewhere — tested: the spans' points, sags and tensions
are the solved weather case's (as a span's properties and
`ohl line --spans-csv` give them), the sagging data the section window's
[Sagging panel](sagging.md)'s, the wire lengths the bill of materials'
cut lengths, the clearance report's findings the check's own as its
window and `ohl zones` list them, the wind and weight spans those the
structures' usage is made from, the structure loads those of their
window, the usage the checks' own. The command line gives the same: `ohl report`
([below](#on-the-command-line)). Implemented in `crates/ohl-reports`
(the reports), `crates/ohl-document` (the printable page every report
shares, also the [stringing charts](stringing-charts.md)') and the
window `crates/ohl-app/src/reports.rs`.


## The window

**Plans & sheets › Reports…** opens the window on its **Setup** tab. Set
the four numbered parts, then **Run** at the bottom: the footer says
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
| Line summary, Criteria report, Structure heights, Clearance report, Wire clearance report, Internal clearance report, Load cases by a design code, Wind and weight spans, Departure angles and blowout, Structure loads, Usage, Alignment points, Material per structure, Wire data | The report made; under them what it holds. | Line summary |

### 2 What it covers

| Control | What it does | Default |
|---|---|---|
| Circuits, Routes and alignments, Sections | As in the checks: the sections of the circuits, routes or alignments ticked, or ticked one by one (none ticked: the whole line). The summary takes these sections and the structures holding them; the heights and the material the structures holding them; the wire data the wire types of these sections and of their structures' jumpers. | The whole line |
| Weather case (line summary) | The weather case of the spans' attachment, mid and low points. Each section is in its own state (initial, after creep, after load, max sag; Sections table). For the lowest points take the case of the largest sag (the hottest or the iced one). A case not solved yet is solved in the run. | The case shown |
| Weather case (structure heights, with the wires) | The weather case of the wires' heights above the ground. For the highest wires take the coldest case without wind and ice (the least sag). A case not solved yet is solved in the run. | The coldest case without wind and ice |
| Wire clearance report, Internal clearance report | No choice: the **last run** of Checks › Wire clearances (its rule file, cases, wind, circuits and routes as its window has them) or of Checks › Internal clearances (its rules, cases and scope). The line under it says how that run stands — not run yet, how many clearances (parts) were below a rule and how many cross-sections (views) it holds, or, in orange, that it is out of date. | — |
| Load cases by a design code | No choice: the table as its window has it, whole. The line under it is the table's head line: red where it says that not all is checked or not on the safe side, else orange unless every structure is checked and within its capacity. Greyed until the table was read once. | — |
| Vertical clearances, Radial clearances (clearance report) | Which check's **last run** the report takes (Checks › Ground clearances › Vertical clearances… or Radial clearances…): its rules, wind, circuits and routes as its window has them. Under the choice: how that run stands — not run yet, how many spans were below a rule and how many cross-sections it holds, or, in orange, what changed since (the line, the LiDAR points, the ground, the window's rules or settings: run the check again). | Vertical clearances |
| Weather cases (wind and weight spans, departure angles) | The weather cases the line is solved in for the report, ticked in a menu that stays open. | Every case, also those added later |
| Structure loads | No choice: the **last run** of [Checks › Structure loads](structure-loads-window.md), with the structures, load cases and settings of its window. The line under it says how it stands: not run yet, how many load cases and drawings it holds, or, in orange, that it is out of date. | — |
| Usage | No choice: the **last runs** of Checks › Wire tensions, Checks › Strings and Checks › Structure loads, each with its own scope. The line under it says how each stands: not run, its last run, or out of date with what changed. Nothing is computed again. Greyed until one of them was run. | — |
| Routes and alignments (alignment points) | The alignments ticked and those of the routes ticked. | Every alignment |

The criteria report is always the whole line's. The clearance report
covers what its check covered.

With routes ticked in Versions › Working on…, an untouched scope covers those
routes; **Whole line** covers every route. The report then says first "Kept
to route …: … sections checked; … other routes not checked"
([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)).

### 3 Options

| Control | What it does | Default |
|---|---|---|
| Sagging data (line summary) | Per section the Sagging panel at its stringing temperature: per span the length, sag, horizontal tension, catenary constant and the return time of 3 waves; the ruling span. About 2 ms per section. | Ticked |
| Wire lengths (line summary) | Per section the cut (unstressed) lengths of the bill of materials, per wire and for every subconductor, and their totals by wire type. About 2 ms per section. | Ticked |
| Wires' height above the ground (structure heights) | Each span's wire at its highest above the ground under it, in the weather case of *2 What it covers*, flagged above the limit too. About 0.03 ms per span on one thread, the sections side by side ([Time](#time)); the case is solved first when it is not solved yet. Without a ground surface the wires are left out, said. | Ticked |
| Height limit (m) (structure heights) | The height above the ground above which a structure or a wire is flagged (aviation marking), from the rules that apply to the line. **Empty: the lowest `[aviation]` limit of the project's rule files** ([below](#the-aviation-limit-in-a-rule-file)), said in the report with its file; none there either: **not checked** — the report says so, and names a rule file that does not read. The program assumes no number. | Empty |
| Each section's own calculation (departure angles) | Each section in the condition and by the method set for it (Sections table), as the views draw it. One more solve of the line per weather case and wind side. | Ticked |
| as strung; after creep; after the heaviest load; after creep or load, whichever sags more (wind and weight spans, departure angles) | The conditions of the wires the report is made in, every section by finite elements: one more solve of the line per weather case for each. After creep or load the wires hang lower: the vertical angles are larger, and the weight spans differ where the supports stand at different heights. | as strung |
| Use local conditions (at the bottom; wind and weight spans, departure angles) | Solves the line with the structures' local wind, snow and ice on their spans, as in the checks: the wind for strength (wind and weight spans) or for clearances (departure angles). | Not ticked |
| Each structure on its own page (structure loads, material per structure) | On the printable page every structure starts a new printed page: a sheet of its own to hand on. | Not ticked |
| (usage, alignment points, wire data) | No options. | — |
| (clearance reports) | No options: the report is the check's. Cross-sections (views) are drawn for the worst 1000 findings below a rule and, in the clearance and internal clearance reports, for every rule's lowest; the table lists every finding (row). | — |

### 4 The project's notes

![The Reports window, Setup tab: the project's notes of an invented line in their text box, with Keep in the project and Discard](../images/reports/reports-notes.png)

A text of your own on the **first page** of every report of this line,
under its result: the client, the basis of the design, what a reader has to
know. No calculation reads it.

| Control | What it does | Default |
|---|---|---|
| On the first page of the report | Prints the notes; not ticked: the page without them. | Ticked |
| The text | An empty line starts a new paragraph, a line starting with `- ` is an item of a list. | Empty: nothing printed |
| Keep in the project | Keeps the text in the project (`.ohl`): one change, undone as one. Needs the right to change the project's libraries. Until then a report is printed with the notes kept before. | — |
| Discard | Back to the notes as the project has them. | — |
| Take the notes of line… | The other lines of the project that have notes: the one picked puts its text into the box, to change and keep. | — |

Each line of a project has its own notes. Changed on two branches, they are a
**conflict** you settle when you merge them; a program that does not know them
keeps them. A single line file has none of its own: a file beside it is read,
`example.ohlnotes` for `example.ohl.json`:

```toml
format = "ohl-project-notes"
version = 1
text = """
Client: Example Grid (invented)

- Ice: zone 2 of the criteria"""
```

On the command line: `ohl project notes FILE.ohl [--set TEXT.txt --user NAME]`
shows or keeps them; `ohl report … --notes FILE.ohlnotes` takes others,
`--no-notes` none. A project made from a line file starts without notes: the
file beside the line is not taken in, its text is kept in the project here.

### The report

![The Reports window, Results tab: the line summary of the synthetic example, its notes, the buttons for the printable page, KML and shapefiles, and the spans' table](../images/reports/reports-summary.png)

At the top, what was made in one line, in a box that says how it is
judged, in words and by its colour — in the same words and colours on the
printed page and, as `result:`, on the command line:

| Box | Meaning |
|---|---|
| **Values only, nothing judged** (grey) | The report compares nothing: wind and weight spans, alignment points, criteria, a line summary made in full |
| **NOT ALL CHECKED** (red, as in the checks' own windows) | Nothing is over, but something was not compared: no limit given, a check not run or out of date, a section that did not solve, a run stopped |
| **Every value compared is within its limit** (green) | Every value was compared with a limit, and holds |
| **Beyond a limit** (red) | A value is over its limit, or a check failed |

**Printed in black and white**, the page still tells them apart: by these
words, and by the frame, broken round *NOT ALL CHECKED* and unbroken round the
others. A line that says **NOT ON THE SAFE SIDE**, **NOT CHECKED** or **NOT ALL
CHECKED** is red on the page and has a bar at its left (since 2026-12-27;
before, the box was amber and these lines purple). The [tables on a
sheet](profile-sheets.md#tables-on-a-sheet) follow the same rule.

Directly under it, always written, everything that is **NOT CHECKED** or
**NOT ON THE SAFE SIDE**. The line in the box counts both (*Every pair keeps
its requirement; 1 not checked, 3 not on the safe side: see below*), so that
it cannot be read or quoted without them; the box of a check's own window
says the same, with the numbers of its headings. A note NOT ON THE SAFE SIDE
alone does not take the green away: the values were compared and hold, and the note says what the
calculation leaves out.

<a id="notes-on-a-page"></a>**On a page these notes have the headings of the
windows** (since 2026-12-29; built, in active development, not approved yet),
in the same order and each with its number: *Not checked*, *Not on the safe
side*, with more than eight of them by what they are about (*Jumpers*,
*Strings and posts*, …), then *Notes*. Nothing is folded and nothing is
shortened: every text stands whole. The reports of OHL-Structure and
OHL-Foundations are written the same way.

Then **Notes**: how each value is defined, which
state and weather case it is in, and the sections not made with why.

A distance is written with two decimals (the internal clearances with
three). One below its requirement by less than that is written with as many
as it takes to see it, in the reports, the windows' tables and the commands
alike: *3.996 m* against *4.000 m*, never *4.00 m* against *4.00 m*.

| Button | What it does |
|---|---|
| Printable page (HTML)… | Writes the whole report as one page. Open it in a web browser to read it, print it or save it as PDF. |
| KML… | Writes its points and lines in WGS84 (from the line's coordinate system; refused, said, when the line has none or an invented one), heights kept above sea level (not corrected to a geoid). Flagged structures red. Greyed for the criteria (no points). |
| Shapefiles… | Writes its points and lines as zipped shapefiles in the line's coordinates (`.shp`, `.shx`, `.dbf`, `.cpg`, and `.prj` for an EPSG system). Greyed for the criteria. |
| Add to the document | Puts the report shown into the [document of several reports](#several-reports-in-one-document). Greyed while it is out of date. |

Under the buttons, the report's main table (sorted, filtered and copied
as every result table; **CSV…** writes it): the line summary's spans
(its sections when there is no weather case), the heights' structures
(those above the limit red), the criteria's weather cases, the
clearance report's findings (those below a rule red). A row beyond a
limit is **red**, a row not checked or worth a look (a weight span below
0: *uplift*; a part *not counted*) **amber**, and a word says it as well:
the report's own **Status** or **Result** column, else a first column
**Flag**. The printed page shows the same; a CSV file of `ohl report` has
it in its last column, `flagged` (`beyond limit`, `not checked`, …). A report with
more than one table has them side by side under **Table**: pick one to
read, sort and write it.

**Columns** opens a menu that stays open: a column not ticked is left out of
the table, its CSV and the printable page, in every table of the report that
has it; **Show all** brings them back. The first column of a table always
stays, the page says under each table which columns were left out, and a row
beyond a limit or not checked keeps its word (a column **Flag** comes where
the report's own is left out). The choice is kept on this computer, for each
report. KML and shapefiles always hold everything.

![The Reports window, Results tab: the Columns menu of the alignment points, open, with one column not ticked and left out of the table](../images/reports/reports-columns.png)

![The Reports window, Results tab: the structure heights of the synthetic example with a limit of 28 m, the structures above it red, the wires above it counted in the verdict](../images/reports/reports-heights.png)

### Several reports in one document

![The Reports window, Results tab: over the results a document of two reports, the alignment points and the material per structure, each with Up and Remove, and Write the document](../images/reports/reports-several.png)

**Add to the document** puts the report shown into a document you put
together; make the next one and add it too. The document is listed over the
results until you empty it or close the project (it is not kept in the
project):

| Control | What it does |
|---|---|
| Up | Moves the report before the one over it. |
| Remove | Takes it out of the document. |
| Write the document (HTML)… | Writes one printable page: how all of them are judged together, the project's notes once, the **contents** (each report with its result, linked), then each report as it was added, on a new printed page. |
| Empty it | Takes every report out. |

The whole is judged by the worst of them: one beyond a limit, and the
document is **Beyond a limit**; one not all checked, and it is **NOT ALL
CHECKED**. A report whose line, ground, check or files changed since it was
added is said **out of date** in the list and **NOT CHECKED** in the
document: make it again, add it anew and remove the older one. The same
report may be in it twice, made with other settings.

On the command line `--also KIND` (repeatable) puts further reports into
the page of `--html`, all with the same options.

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

A section that did not solve in the weather case has no spans in the
summary: it is named with the reason at the top and under *Spans*, the
summary is marked **NOT CHECKED**, and the least height and the largest
sag do not hold for it (since 2026-12-26).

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
one row each. Nothing in it is computed. A rule or load case file that
is not there or does not read is **NOT CHECKED**, with the reason, under
the head line, which counts it (since 2026-12-27).

### Structure heights

Per structure its type, position, the ground under its centre, its
**top** (the highest point modelled: its points, the points of its
members, its wire points, as drawn) and its **height** — the top above
the lower of its base and the ground under its centre (the larger of
the two heights). With a limit, those above it are flagged (red,
*above*), and the count is said; without, *unchecked*. Its GIS layer
`heights` holds the top, the height, the limit and the flag.

**Equipment** fixed to a structure (`[[equipment]]` of its type,
[Structure loads](structure-loads.md)) counts since 2026-12-28 (built, in
active development, not approved yet): the top of its box, raised with the
extension. Where a piece is the highest point, the column **Highest part**
(GIS: `highest`) names it, *equipment Antenna*; the other structures say
*structure* there, and without such a piece there is no column. A piece
without a size counts to its middle, said as **not on the safe side**. One at
a joint that is not its structure type's own has no known place: **NOT
CHECKED**, named with its structure.

**A pole** counts to its top since 2027-01-01 (built, in active development, not
approved yet), also where no arm or wire point is that high: its outline
(`[pole]`) or its own file (`.ohlp`), raised with the extension. A file that is
not there or does not read: **NOT CHECKED**, named with its structure.

**On the plan sheets** the same tops count, equipment and poles included: in the
table *Heights of the sheet's structures*
([Profile sheets](profile-sheets.md)), in the `structure_height` band row and the
`{height}` of a `structures` row ([Sheet
templates](sheet-templates.md)), and in the heights beside the
elevations.

**Wires** (ticked, with a ground surface): per span the wire at its
highest above the ground under it — a span over a valley can stand
higher than the structures at its ends — with where (x, y, the wire's
height and the ground's), in the weather case chosen, flagged above
the same limit. It is found as the ground clearances are, at every
crossing of the ground's triangles along every piece of the wire's
solved polyline, where the ground and the piece are both straight; the
polyline lies on or above the wire (its points on the catenary, the
wire sagging between them), so the height is never less than the
wire's. Spans with no ground under them are counted and said. A
section that did not solve has no height: it is named with the reason,
the verdict counts it as **NOT CHECKED** and never reads as below the
limit (since 2026-12-26). The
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
A rule file that **does not read** may hold the only limit, or a lower one:
the report then says **NOT CHECKED** with the file and why, in its verdict
and among what is not on the safe side, until the file is corrected or a
limit is typed (the command line stops with the error).
The program writes no number of its own. The Vertical and Radial
clearances windows, and since 2026-12-25 every check window with a rule
file, **keep** an `[aviation]` table their rule file (or a
preset loaded into them) gives: not checked there, it is said under
their rules (*Aviation height limit read with the rules: …*) and written
back with them, so a design code's preset can give it through any
window (decided 2026-12-12, O34 question f).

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
| Wires crossing the plane | Black dots, labelled *section/span*: every span and jumper solved in the finding's wind position, their centre lines. Wires the check did not solve (of routes or circuits not checked) are not there, and the legend says so |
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

Two things keep every drawing of the reports readable (this one, the
wire clearance report's and the internal clearance report's; since
2026-12-12):

- **A long empty height is left out.** When the wires stand far above
  the ground (more than about 12 m of nothing between the lowest wire
  or zone and the ground's top, and at least a third of the drawing's
  height), the height axis is **broken** there: two zigzag lines across
  the drawing, no grid between them, and the words under the drawing
  say which heights are left out (*The heights from 501 m to 517 m are
  left out …*). Above and below the break the drawing stays to scale,
  one scale both ways, so the zone, the wires and the ground can be
  measured on paper; only a distance drawn across the break is not to
  scale — its value is written. The heights shown are 2 m kept each
  side of the break, in whole metres; the drawing is larger for it (the
  wire clearance report's example: 21 px a metre instead of 13). In the
  wire clearance report the ground is drawn to 40 m below its highest
  point in the plane; lower ground runs along the drawing's bottom.
- **Labels keep clear.** Each name and the distance's words go to the
  first of a few places round their point (right, left, above, below,
  then farther) that crosses no line drawn (the distance, the other
  wire, the ground, the members) and no other label or mark, inside the
  drawing; where none is free, the one crossing least. The distance's
  words come first, then the wire found, the target, the other wires'
  names. Every label has a white halo.

![The Reports window, Setup tab, the clearance report chosen: the Vertical clearances window's last run, its findings and cross-sections](../images/reports/reports-clearances-setup.png)

![The Reports window, Results tab: the clearance report of the synthetic example, every span below a ground rule of 30 m, its findings red](../images/reports/reports-clearances.png)

Its GIS layers: `clearance_points` (the wire point found) and
`clearance_marks` (the segment measured), each with the drawing's
number, status, rule, span, structures, case, wind, target, found,
required and margin; those below their rule red in KML.

**An out-of-date check**: when the line, the LiDAR points, the ground or
the window's rules or settings changed since the check ran, the Setup
tab says what in orange, and the report says **NOT CHECKED** first: what
changed, and to run the check again.

**The report shown** gets out of date itself (**Run again**): when the line
changed; for the summary and the heights also the ground, the scope, the
weather case, the options or the height limit; for a report of a check when
that check ran again or got out of date. Another report chosen in the list
changes nothing before **Run**.

### Wire clearance report

*Built 2026-12-12 (O34 part 3), in active development, not approved
yet.* Made from the last run of **Checks › Wire clearances** (the
Clearances window, its rule file `.ohlr`): nothing is computed again —
the findings, distances and required values are the check's, in the
order its window lists them (tested). Each finding is the lowest of a
rule, a measure (vertical or radial) and a wire (or a pair of wires)
over the wind positions and case pairs of the check; the check keeps,
when it records one, a cross-section at it from the wires it measured
(a few microseconds; the wires crossing the plane and the ground are
added for the worst 1000 only, [Time](#time)).

1. **What it holds**: the check and its weather cases, how found,
   required and margin are defined, what the drawings show, and what is
   **NOT ON THE SAFE SIDE** or **NOT CHECKED** (the check's own notes so
   marked, the structures rigid in the wire solve, a check out of date).
2. **Rules**: each rule's lowest clearances, as the window says them.
3. **Findings**, worst first (all red: each is below its rule): the
   drawing's number, the rule, the measure, the wire and its structures,
   circuit and phase, the target (the other wire, the ground, a LiDAR
   class), the case and wind (a case pair *first × second*), found,
   required and margin (m), how many pieces or points were too close,
   how many wind positions were below the rule, the two points.
4. **Notes**: the check's other notes (the export's neighbour lines
   read, …).
5. **Cross-sections**, one per finding drawn.

![A cross-section of the wire clearance report on the synthetic example: the wire found, the other wire of the pair crossing the plane beside it, the radial zone round the wire, the distance found and required, the ground far below set off by a break in the height axis](../images/reports/wire-clearance-cross-section.png)

The drawing is to scale in the vertical plane through the wire point
found, **square to that wire** in plan (the piece of it nearest the
point), looking along it (right is right), at least 15 m and up to
100 m each side:

| What | Drawn |
|---|---|
| The wire point found | Red, labelled with its wire |
| The other wire of a pair | Blue: its piece within 10 m of the plane seen along the wire (a crossing line shows as a line across, a wire beside as a short stroke), and a dot where it crosses the plane — in **its own** case and wind (a case pair: the second case's) |
| The wires crossing the plane | Black dots, labelled *section span*: every span and jumper of the line in the finding's wind position. Wires the check did not solve (of routes or circuits not checked) are not there, and the legend says so. On the swing arc between the blowouts only the pair is drawn (the other wires' positions at that swing are not kept, said) |
| The target | × , named: the other wire's point, the ground, a LiDAR point |
| The ground | Brown, filled: the surface the rule checks (else the check's ground), when there is one |
| The required zone | Red, dashed, from the wire's centre line: a vertical rule's zone (its band either side, its distance deep), a radial rule's circle, a screen's band |
| The distance | Black, written *found < required*: between the two points found **in space**, drawn as seen along the wire (a vertical one straight over the target, the wire's height carried across dotted); a target off the plane has its distance along said under the heading |

The ground far below the wires is set off by a break in the height
axis, and the labels keep clear of the lines and of each other, as in
the [clearance report](#clearance-report)'s drawings.

Its GIS layers: `wire_clearance_points` (the wire point) and
`wire_clearance_marks` (the segment measured), each with the drawing's
number, rule, measure, wire, structures, target, case, found, required
and margin.

![The Reports window, Results tab: the wire clearance report of the synthetic example, the phases closer than a rule of 30 m, its findings red](../images/reports/reports-wire-clearances.png)

### Internal clearance report

*Built 2026-12-12 (O34 part 3), in active development, not approved
yet.* Made from the last run of **Checks › Internal clearances**: every
row as the check gives it (one per rule, structure, case and part: a
conductor near the structure, a jumper, a string's wire point, a
string's electrified shape), the smallest margin first, in the order
its window and `ohl internal` list them (tested). The check keeps, while
its cases are solved, a view at each row below a rule (the worst 1000)
and at each rule's lowest.

1. **What it holds**, the **NOT ON THE SAFE SIDE** notes (the check's
   own, the structures rigid, the rows measured to a member's centre
   line — its size left out — and the structures not checked, level 1).
2. **Rules**: their cases, voltages, parts and reach.
3. **Parts measured**: the drawing's number, below or keeps (below
   red), the rule, case, structure, part, nearest member or grounded
   shape, found, required and margin (m, three decimals as the window),
   to its surface or centre line, the part's point and the structure's
   nearest point.
4. **Notes**, and the **views**.

![A view of the internal clearance report on the typed example: the structure's members round the conductor's point found, the nearest member orange, the wires and strings of the case, the required distance as a circle](../images/reports/internal-clearance-view.png)

A view is to scale, looking along the line's wire nearest the part
(right is right), a box round the part's point found (at least 6 m and
up to 25 m each side; what lies outside is cut off at its edge): the
structure's members inside it (grey, the nearest orange), the line's
wires (the part's own red) and strings (green) as solved in the row's
case, the part's point (red: below, blue: a rule's lowest), the nearest
point of the structure (×), the distance found between them (in space,
drawn as seen) and the **required distance as a circle** round the
part's point — the sphere seen along the line, so a member drawn inside
the circle can lie in front of or behind it; the distance written is
the check's.

Its GIS layers: `internal_points` (the part's point) and
`internal_marks` (the segment to the structure), with the drawing's
number, status, rule, case, structure, part, nearest, found, required
and margin.

**An out-of-date check** (both reports): when the model or what the
check read changed since it ran, the Setup tab says so in orange and
the report says **NOT CHECKED** first: what changed, and to run the check
again.

### Galloping report

*Built 2026-12-26 (O34 part 8), in active development, not approved
yet.* Made from the last run of **Checks › [Galloping
ellipses](galloping.md)**, by every method it was run with: every pair as
the window lists it (tested), none computed again.

1. **What it holds**: how many pairs were compared, how many are closer
   than required, the smallest distance; the **NOT ON THE SAFE SIDE**
   notes; a section that did not solve is **NOT CHECKED**, and the head
   line is then never a pass.
2. **Methods**: the axes of the ellipses and the loops of each method, in
   words, as its parameter file gives them. The program gives no
   coefficients of its own.
3. **Pairs closer than required**, the shortfall largest first, and the
   nearest pair of each method: both wires, the structures of the span, the
   distance, the required one and the margin (m), where along the span, the
   axes of both ellipses.
4. **Every pair** (its own CSV on the command line), and the
   **cross-sections** (at most the 1000 worst).

![A cross-section of the galloping report on the synthetic example: two phases at rest with their tilted ellipses, red and blue, the required distance round the first one dashed, and the distance between the ellipses](../images/reports/galloping-cross-section.png)

A cross-section is to scale, square to the span where the two ellipses
are nearest, looking along it: the first wire at rest and its ellipse
(red), the other's (blue), the **required distance** with both wires' outer
radii round the first ellipse (red, dashed), the other wires there (dots).
Its legend says what is not drawn: the jumpers, the wires of sections not
solved and, when only some routes or circuits were checked, the wires of the
others.

Its GIS layer: `galloping_pairs`, a line between the two wires at rest,
with the method, the case, both wires, the distance, the required one and
the margin.

![The Reports window, Results tab: the galloping report of the synthetic example, its pairs with their distance, the nearest first](../images/reports/reports-galloping.png)

### Temperature limited by the clearances

*Built 2026-12-26 (O34 part 9), in active development, not approved
yet.* Made from the last search of **Checks › Thermal rating ›
[Clearance](thermal-rating.md#clearance)** (**Find**: *the clearance limit*): the
limit, the rule and the clearance of each section as the page lists them
(tested). The search solves each section once more at the temperature its
clearance was found at, for the cross-section: one solve beside about
twenty.

1. **What it holds**: how many sections, the lowest limit, how many are
   below a clearance at the lowest temperature already (**over**), above
   the range, or NOT CHECKED; the search's own notes, among them the
   ground that ends too near and what the wires' solve leaves out.
2. **Ambient cases**, as the Thermal rating window has them now.
3. **Sections**, in the line's order: the limit (°C), the rule, span and
   structures of the clearance that fails just above it, the distance found
   and required (m) at the temperature tried, and in each ambient case the
   steady current per phase that heats the wire to the limit, by the
   window's method. Above the range: *at least* the current for its top.
4. **Cross-sections**, the lowest limit first (at most 1000).

![A cross-section of the temperature limited by the clearances on the synthetic example: the wire at the temperature tried, the ground below it, the distance found and required](../images/reports/thermal-limit-cross-section.png)

A cross-section is drawn as the [wire clearance
report's](#wire-clearance-report), with the wire at the temperature the
clearance fails at. The other wires are not in it: each section is heated
on its own.

Another method or other ambient cases in the Thermal rating window make
the report out of date (its currents change), a check *at the current* does
not.

Its GIS layer: `clearance_limits`, a line from the wire to the target, with
the section, the limit, the rule, the distance found and required and the
temperature.

![The Reports window, Results tab: the temperature limited by the clearances of the synthetic example, a row per section with its limit, rule and span](../images/reports/reports-thermal-limit.png)

### Vegetation and danger trees

*Built 2026-12-26 (O34 part 10), in active development, not approved
yet.* Made from the last run of **Checks › [Vegetation](vegetation.md)**, or
the saved run its window shows: the findings, the margins and the
[work sites](vegetation.md#work-sites) are the check's own (tested), with
the grouping distance its window has now. The cross-sections are cut on the
wires as the check solved them: it keeps those of the spans it found
something near, with its result. A saved run holds no wires, so the report
solves them once more; no points are read again. A run out of date gets no
cross-sections, and says so.

1. **What it holds**: how many work sites and vegetation points, how many
   grow in, how many belong to a tree that could fall onto a wire, the worst
   margin, and how many trees are questionable; what is NOT CHECKED or NOT
   ON THE SAFE SIDE; how each value is defined, with the distances, the
   growth and the buffer of the run.
2. **Work sites**, the worst first: spans, points, how many grow in and
   fall in, the worst margin of each kind (m, negative: too close by that
   much), length, width and area, the middle.
3. **Questionable trees**, always there: the vegetation points near a wire
   without a tree base on the ground, the nearest to a wire first, each with
   its span, place and why its fall was not checked. With one of them the
   report never says that everything holds. The check lists the nearest
   10 000; the count above the list is that of all.
   Before the work sites, only after [a run ended
   early](vegetation.md#a-run-ended-early): **Sections not checked**, by
   name. The headline then begins with NOT ALL CHECKED, and nothing is said
   to hold.
4. **Cross-sections**, one per site at its worst point (at most 1000).

![A cross-section of the danger trees on invented trees: the tree as measured, grown and falling towards the wire, the arc of its top and the allowance beyond it, the ground](../images/reports/danger-tree-cross-section.png)

A cross-section stands in the vertical plane through the point and the
wire point found, to scale. For a tree that falls: its trunk as measured
(green), its growth and its fall (dashed), the arc its top describes about
the edge of its root ball, and the allowance and the wire's size beyond it
(red, dashed). Where the ground stops the trunk before it points at the
wire, the words under the drawing say so: the margin is then taken from
where it rests. For a point that grows in: the distance asked for round the
wire with the growth and the buffer, or the rectangle. The site's other
points and the other wires are not drawn.

The table *points* beside it holds every finding with its site's number.
There can be millions: since 2026-12-28 a row is written only when it is
shown, searched, sorted by or saved, so the table takes little memory. With
some five million rows a new search and the CSV take two to three seconds, a sort
half a second
([measured](../development/performance.md#the-danger-tree-reports-table-of-points-2026-12-28)).
Its GIS layers are those of `ohl lidar vegetation --shapefile`: the findings,
the sites with their outlines and the questionable trees (and the sections
not checked, after a run ended early). They are written a
point at a time, so five million take no more memory than five. The table of a
shapefile takes some 1.1 kB a point, more than 2 GB from about 1.9 million
points: not every program reads one so large; the KML and the CSV have no such
limit.

![The Reports window, Results tab: the vegetation and danger trees of invented trees along the synthetic example, a row per work site, the questionable trees counted above](../images/reports/reports-danger-trees.png)

### Load cases by a design code

1. **The head line** of the table: how many structures are confirmed,
   checked and over, and the largest usage with how many it covers.
2. Directly under it, what is not checked or not on the safe side: each
   reason once, with its structures; **NOT ON THE SAFE SIDE** first.
3. **Results**: per structure its kind, the number of load cases, the
   result, the usage and the load case, clause and part governing.
   Structures over 100 % and failed runs red.
4. **Kinds of the structures**: the kind, the one proposed, your
   confirmation and why.
5. **How it was made**: the plugin and its code, how the wires' forces were
   solved, what the usage is.

When the line changed since the table was read, the report says **OUT OF
DATE** and gives no usage: press **Read again** and **Run** in the table's
window. The CSV has all of it, a row per structure. No points or lines, so
no KML and shapefiles. On the command line: `ohl structure made-cases
--report` ([there](line-made-cases.md#on-the-command-line)).

### Wind and weight spans

At each wire point of each structure, in each weather case and condition
of the wires ticked, the values from which Checks › Structure loads
makes the structure's usage — the same numbers, not a second
calculation:

- **Wind span**, back and ahead: half the horizontal distance to the
  structure at the other end of the span, times the span's local wind
  factor where it has one. **Wind span = back + ahead.**
- **Weight span**, back and ahead: the **vertical load** of the span's
  wire on the wire point as solved, without the weight of the strings,
  **over the load per metre** of that wire (its weight with its ice in the
  case). It is not the distance between the low points: the two agree for
  a level line, and only this one also holds with ice on some spans only.
  Below 0 the wires pull the point up (uplift): the row is red.
- **Other**: what no span carries — a jumper, hanging weights, the
  weight assumed of a tension string given without one —, as metres of
  span. **Back + ahead + other = weight span** (tested). Where the spans
  at a point have different loads per metre, *other* is taken over the
  largest and over the smallest of them, and the weight span is given as
  the least and the largest.

*Back* and *ahead* follow the first alignment the structure stands on,
whatever the order of a section's points; the column beside names the
structure at the other end. A dead end's back and ahead wires joined by a
jumper are one wire point. The loads are those of a load case with
factors 1 and no wire broken, the structures rigid.

The page holds the definitions, what is not on the safe side, then
**Structures** (the largest wind span, the least and the largest weight
span of each, where and in which case — the values compared with the
allowable spans of its type) and the table of every wire point. KML and
shapefiles: a point per structure.

![The Reports window, Setup tab, the wind and weight spans chosen: the circuits, routes, sections and weather cases, and the conditions of the wires](../images/reports/reports-spans-setup.png)

![The Reports window, Results tab: the wind and weight spans of the synthetic example, a row per wire point and weather case, back and ahead, the note of what is not on the safe side above it](../images/reports/reports-spans.png)

### Departure angles and blowout

![Left, from above: the horizontal angles φ of the back and the ahead wire to the axis of the structure, both positive to the right of the line. Right, from the side: the vertical angles β below the horizontal and the angle γ turned between the back wire carried on and the ahead wire](../images/reports/departure-angles.svg)

The angles are those of the wire's tangent at the wire point, taken from
the solved shape:

| Angle | What it is | Sign |
|---|---|---|
| Vertical, β (back, ahead) | Between the wire leaving the point and the horizontal | Below the horizontal positive, above it (uplift) negative |
| Horizontal, φ (back, ahead) | In plan, between the wire and the axis of the structure on that side | To the right of the line positive on both sides. On a structure turned along the bisector of a line angle to the right each side is half of it in still air, where the wires run parallel to the line |
| Turned, γ | In space, between the back wire carried on straight and the ahead wire: what a clamp or a sheave there bends the wire by | 0 for a wire going straight through |

φ back + φ ahead is the angle turned in plan. A case with wind across the
line is taken with the wind **from the right and from the left**; a case
with a wind direction of its own as it is given.

The **blowout** is how far each span reaches to the right and to the left
of its alignment in the cases taken, with the point where it does: the
measure of the right-of-way check (`ohl blowout`) with no width allowed.

**Limits.** A clamp or a string's fitting allows an angle its maker states.
Write it into a rule file as a
[`[[departure_limit]]`](terrain.md#limits-of-the-departure-angles-departure_limit)
— the most below and above the horizontal, in plan and turned, for which
strings, insulators, wires and weather cases, with its source —, and the
report compares every angle with it: a table with the largest value, the
limit and the usage, those over red. The rule files are the project's
(the clearance rules and the checks' rule files; on the command line
`--rules`, else every `.ohlr` next to the line). No number is assumed: an
angle without a limit, a wire point no limit takes, a weather case a
limit names that is not in the report, and a rule file that does not read
are said, NOT CHECKED.

The page holds the angles against their limits, the largest and the least
of each angle with its case, the blowout, and every weather case. KML and
shapefiles: a point per wire point, and the points of the largest blowout.

![The Reports window, Results tab: the departure angles of the synthetic example without a limit, said NOT CHECKED, the largest and least vertical angle of each wire point with its weather case](../images/reports/reports-departure.png)

### Structure loads

The loads of the last run of Checks › Structure loads (`ohl report
structure-loads`: computed as `ohl line --load-cases` does), as they are:

1. **NOT CHECKED** first: no run, or one out of date with what changed
   since; a load case not computed; loads incomplete because a wire at the
   structure did not solve; structures without loads in the run.
2. **Load cases**: weather case, condition of the wires, factors, on how
   many structures; under each what it assumes (the wind's side, broken or
   removed wires, local conditions, ice on the structures).
3. **Largest loads of each structure**, factored: the largest one
   with where it acts and its load case, then the largest transverse, longitudinal,
   downward and upward component, each with its load case. They need not
   act together.
4. **Structure by structure and load case**: every load with its number,
   point, sets and sections, transverse, longitudinal and vertical, factored
   and not (kN); its moment about the point where it acts away from it (a post
   insulator); and the **drawing**: the structure to scale, looking ahead
   and seen from the right, an arrow for each load with its number, blue at
   an attachment point, orange on the structure's own body. The arrows' scale
   is the same in every load case of a structure, so its drawings compare.

![The drawing of the forces of an invented tower in wind from the right: looking ahead the wires' loads to the left and down in blue and the wind on the tower's own body in orange; seen from the right the same loads, nearly all down; numbered as in the table, with the scale of the forces](../images/reports/structure-loads-drawing.png)

The directions are the structure's own: transverse to the right looking
ahead, longitudinal ahead, vertical down; negative the other way. The
structure's own weight is not among the loads. The wind on its own body is
where its type gives wind areas; a load case with wind without it is said
NOT ON THE SAFE SIDE as the whole load on the structure.

**Parameters**: on a line whose routes have different
[parameters](route-parameters.md), each structure and load case names the set, or
the combination of sets, its loads are under: the one with the larger usage
(without a usage the larger load), as Checks › Structure loads keeps it. What
is not taken — more combinations than are computed — stands above the tables,
NOT ALL CHECKED.

**Each solve**: with a wire broken in every span, or at calculation levels 3
and 4, a component given is the largest over several solves. The components
then need not act together: said NOT ON THE SAFE SIDE as one load, and a
table lists every solve (without the loads on the structure's own body, the
same in each).

At most 1000 drawings: every structure's load case with its largest load
first, then the next ones; said when some are left out. The tables hold
every load. KML and shapefiles: a point per load where it acts, with its
components.

![The Reports window, Results tab: the structure loads of the synthetic example, every load with its load case, point and components in kN](../images/reports/reports-structure-loads.png)

### Usage

1. **NOT CHECKED** first, before any number: a check not run, one that
   did not finish, one out of date with what changed since, and every
   wire, string or structure without a result.
2. **Wires** (Checks › Wire tensions): per section and wire type the
   governing rule, case and usage of its tension.
3. **Strings** (Checks › Strings): per structure and string the
   governing load, swing or uplift rule. A string that gives no maximum
   load is **not all checked**, never a pass, when a rule asks for its load;
   its usage stays empty where no load or swing was compared.
4. **Structures** (Checks › Structure loads): per structure the governing
   load case and what governs in it. What marks the usage in **any** of its
   load cases stands beside the status and, with these cases, in the note
   (since 2027-01-01), also of a structure that is over: *over, incomplete*.
   **Incomplete**: a wire not solved is not in its loads. **Not all checked**:
   something is left out. **Approximate**: a tension-only member was kept
   although it did not settle. With any of them the usage can be higher than
   shown.

Directly above the tables, what is not on the safe side: with the
structures, also what their load cases say of the loads (since 2026-12-28),
each once with its cases.

One row each, the largest usage first; over what is allowed, not checked
or failed red. The usages are the checks' own. A row of what is not
checked stands above every usage. No points or lines, so no KML and
shapefiles.

![The Reports window, Results tab: the usage report of the synthetic example with the tension and string checks run and the structures not, said NOT CHECKED; a wire over and the strings without a maximum load red](../images/reports/reports-usage.png)

### Alignment points

Each alignment's points in its order: station, horizontal distance along
it, X, Y and Z, the line angle with its side (R right, L left), the bearing
and the length to the next point, the structure standing on the point
(none: a dash) and its description; under each alignment its length, the
number of points and of angle points. Station and distance differ where
the alignment starts at a station of its own or has station equations.
KML and shapefiles: the points and the alignments as lines.

![The Reports window, Results tab: the alignment points of the synthetic example, the main route and its branch, with station, distance and coordinates](../images/reports/reports-alignments.png)

### Material per structure

The [bill of parts](bom-and-cost.md#parts) of the parts library (Libraries ›
Parts) as a page, the numbers those of **Bill of materials › Parts…** and
`ohl parts` (tested):

1. **NOT COUNTED** first: a structure type or insulator assembly the parts
   library does not list, a part an assembly names that it does not hold.
   What concerns one structure stands at that structure.
2. **All structures**: each part added up, its unit, mass and keys (a
   supplier's code, …), and on how many structures it is.
3. **Structure by structure**: type, extension, routes and mass; its parts
   with their quantity, unit, mass and where they come from (the structure
   type, its extension, an insulator assembly and how many of it, the
   assemblies between).

Not in it: prices; the wires, jumpers, spacers, dampers and drums (the [bill
of materials](bom-and-cost.md)); the foundations (Bill of materials: parts ›
Foundations). A part whose mass the library does not give is counted, its
mass left out and said. In the window, **Table** shows the parts of every
structure, the structures with their mass, or the totals. KML and
shapefiles: a point per structure with its mass.

![The Reports window, Results tab: the material per structure of the synthetic example, what the parts library does not hold said first, each structure's parts with quantity, mass and source](../images/reports/reports-material.png)

### Wire data

A sheet per wire type that a section taken, or a jumper of its structures,
uses:

1. **Used by, source, file**: the sections and the number of jumpers; the
   source as the [wire file](wire-library.md) gives it (none: said). A wire
   file has no field for a licence: what it says of one stands in its source
   or in the comments at its head, printed at the end of the sheet.
2. **Every field** as the program read it, in metric units, and beside an
   empty one what the program does without it (*not given: 20 °C taken*).
3. **Derived from them**: the whole wire's area, modulus, axial stiffness,
   thermal expansion, weight and bending stiffnesses, as the calculations
   take them, and what the outer strands do above the knee point in this line.
4. **Polynomials**: the coefficients of the initial and the creep curve of
   each component, in the unit and on the area the wire file gives.
5. **The curves drawn**: the tension of one wire against its strain at the
   temperature of its curves, up to the rated tensile strength — the
   initial curve, the curve after creep, and for a wire with a core the
   outer strands and the core, which add up to it. The same curves as the
   wire library's and a span's properties ([The graph](wire-library.md#the-graph)).
   Under it the strains at 10 to 70 % of the rated tensile strength.

![The curve of an invented wire as the wire data sheet draws it: the tension against the strain, the initial curve, the curve after creep below it, those of its outer strands and its core, and the rated tensile strength](../images/reports/wire-data-curve.svg)

A wire type that is not in the wire library is named first, NOT CHECKED.
**Table** also gives the points of the curves (`F-curves.csv`). The program
checks that the data can be computed with, not that they are the maker's:
compare them with the maker's data sheet. No points or lines, so no KML and
shapefiles.

![The Reports window, Results tab: the wire data of the synthetic example, a row per field of each wire type with its value and note](../images/reports/reports-wire-data.png)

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
- **Line summary, the jumpers' loads estimated** (the default; the clamps
  named, since 2026-12-28): at a clamp on strings with a jumper on it the
  wires can hang lower or pull harder than shown ([how
  much](../theory/clearances.md#what-it-changes-of-the-fields-the-tensions-and-a-measurement)).
  Choose *The jumper's own pull* ([Calculation
  options](calculation-options.md#jumpers-on-the-clamps)).
- **Line summary, what the wires' solve leaves out** (since 2026-12-28 also in
  the window; before, only on the page of `ohl report summary`): strings without
  a weight or a wind area, a local wind or ice factor below 1, a bimetallic wire
  past its knee point, what a section says of its own solve. Of the
  sections taken only; the command prints every note.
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
- **Structure heights, what the wires' solve leaves out** (with the
  wires, since 2026-12-27): the structures rigid — one drawn over to the
  harder pull tightens the wires on its other side, and a wire can then
  hang higher than computed: keep a margin on the limit; strings without
  a weight or a wind area; what a section says of its own solve. Of the
  sections taken only.
- **Structure heights, what is not modelled**: fittings, lightning rods,
  antennas and lights not modelled stand above the top; add them to a
  structure close to the limit, or model them (OHL-Structure, **Loads ›
  Equipment…**).
- **Structure heights, equipment without a size** (since 2026-12-28): it
  counts to its middle, what stands above that is left out; give its size.
  The plan sheets that write a height say it too, in red on top of each.
- **Structure heights, the ground under the centre only**: on a slope
  the ground beside the structure lies lower; for a structure close to
  the limit take the height from the lowest ground at its feet.
- **Clearance report**: what its check says is not on the safe side
  (the structures rigid in the wire solve, the swing band's levels, …),
  sections the check did not solve, and a check out of date (above).
- **Wire clearance report**: what its check says is not on the safe
  side or not checked (the swing arc's notes, the ground and points on
  the arc, case pairs, routes left out), the structures rigid, a check
  out of date. A finding on the swing arc is drawn with its two wires
  only.
- **Internal clearance report**: the rows to a member's centre line
  (its size left out: the surface is nearer by up to half its width;
  give the section a profile, or keep that margin), the structures not
  checked (no body), the structures rigid (the body is not deflected),
  a check out of date.
- **Wind and weight spans**: only the weather cases and conditions
  ticked, every wire whole; the least weight span is often the one of the
  coldest case, the largest the one with the most ice: take every case. A
  section not solved is missing in its structures' weight spans: named,
  NOT CHECKED. With the jumpers' loads **estimated** (the default) the
  largest weight span at a clamp with a jumper on it can be larger, the
  least smaller, by up to 14 m in trials; the clamps are named (since
  2026-12-28 in the words of the weight spans; before, in those of the
  structure loads). Choose *The jumper's own pull*. The nearly
  taut jumpers whose own pull is missing in the loads there are named too (since
  2026-12-29, [how much](../theory/jumpers.md#where-the-own-pull-is-missing)).
- **Departure angles and blowout**: only the cases ticked, no broken
  wire; an angle is compared only with the limits of the project's rule
  files (none: NOT CHECKED; write what the clamp's or the string's maker
  allows into one); the blowout is
  measured at the points the wire is drawn by, and the report gives by
  how much the wire can lie further out between two of them; without an
  alignment there is no blowout (NOT CHECKED). The structures are taken as
  rigid: one that bends under the wires' pull changes the angles at it and
  carries the wires further out than shown. With the jumpers' loads **estimated**
  (the default) a wire can leave a clamp with a jumper on it steeper, less
  steep or further to a side, and be blown out further: by 0.02° and 1 cm in
  trials, on a slack span by 1.4° and 6 cm; the clamps are named (since
  2026-12-28 in these words; before, in those of a distance). Choose *The
  jumper's own pull*.
- **Wire data**: a wire type that gives no creep data for its model is
  computed after creep as before it: with the years it hangs lower than
  computed (put the maker's creep data into the wire file); a bimetallic wire computed as a bird cage, with limited
  compression or as a gap type: said as in every result, with why.
- **Structure loads**: the wind on a structure's own body where its type gives
  no wind areas (give them, or add it by hand); loads given as the largest over several solves are
  no load acting together (*each solve* lists them); loads of a line not solved again since it
  changed; combinations of the routes' parameters not computed: each said
  above the tables with what makes it safe.
- **Galloping report**: the check's own: the ellipses only against each
  other, not against the structures and their equipment (said with every
  result since 2026-12-28), the ground, jumpers or other lines; the
  coefficients are the parameter file's. What makes it safe stands with
  each ([Galloping ellipses](galloping.md#what-is-conservative-and-what-is-not)).
- **Temperature limited by the clearances**: only the ground and point
  rules; at a higher temperature a wire also comes nearer to wires below it
  and to other lines: check those with Checks › Wire clearances at the limit.
  The steady current holds in its ambient case only
  ([Thermal rating](thermal-rating.md#what-is-conservative-and-what-is-not)).
- **Vegetation and danger trees**: the questionable trees, NOT CHECKED; a
  part of a tree the scan did not see; without the swing arc or the wind
  steps, the wires between still air and the full blowouts
  ([Vegetation](vegetation.md#what-is-conservative-and-what-is-not)).
- **Usage**: each check's own (its notes stand in the report), a check not
  run or out of date (above). A usage below 100 % says nothing about what
  a check does not look at.

## On the command line

```bash
ohl report summary  LINE --weather CASES.ohlwc [--case NAME] [--terrain SURVEY.csv | --surface NAME] \
    [--section ID …] [--circuit NAME …] [--no-sagging] [--no-wire-lengths] [--threads N] \
    [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report criteria LINE [--weather CASES.ohlwc] [--rules R.ohlr …] [--load-cases L.ohllc] [--html F.html]
ohl report heights  LINE [--terrain SURVEY.csv | --surface NAME] [--height-limit M] [--rules R.ohlr …] \
    [--weather CASES.ohlwc [--case NAME]] [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report clearances LINE --rules R.ohlr [--measure vertical|radial] [--weather CASES.ohlwc] [--case NAME] \
    [--terrain SURVEY.csv | --surface NAME | --lidar-ground] [--cloud SPEC | --no-cloud] [--circuit NAME …] \
    [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report wires LINE --rules R.ohlr --weather CASES.ohlwc [--case NAME] [--terrain SURVEY.csv] \
    [--cloud SPEC] [--other-line OTHER.ohl.json …] [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report internal LINE --rules R.ohlr --weather CASES.ohlwc [--case NAME] \
    [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report galloping LINE --weather CASES.ohlwc [--params P.ohlg] [--case NAME] [--local] \
    [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report thermal-limit LINE --rules R.ohlr [--weather CASES.ohlwc --case NAME] [--terrain SURVEY.csv] [--cloud SPEC] \
    [--ambient A.ohlta [--ambient-case NAME …]] [--method ieee738|cigre601|cigre207] [--min-temp C] [--max-temp C] \
    [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report spans LINE --weather CASES.ohlwc [--case NAME] [--condition initial|creep|load|max_sag …] \
    [--section ID …] [--circuit NAME …] [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report departure LINE --weather CASES.ohlwc [--case NAME] [--condition …] [--section ID …] \
    [--circuit NAME …] [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report structure-loads LINE --weather CASES.ohlwc [--load-cases L.ohllc] [--case LOADCASE] [--local] \
    [--section ID …] [--circuit NAME …] [--page-each] [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report usage LINE --weather CASES.ohlwc [--case NAME] [--rules R.ohlr …] [--load-cases L.ohllc] \
    [--html F.html] [--csv F.csv]
ohl report alignments LINE [--alignment ID …] [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report material LINE [--parts F.ohlparts|FOLDER] [--section ID …] [--circuit NAME …] [--page-each] \
    [--html F.html] [--csv F.csv] [--kml F.kml] [--shapefile F.zip]
ohl report wire-data LINE [--section ID …] [--circuit NAME …] [--html F.html] [--csv F.csv]
ohl report KIND LINE … --also KIND [--also KIND …] --html F.html
ohl report KIND LINE … --without COLUMN [--without COLUMN …]
```

The spans and the departure angles take every case of `--weather`, or
those `--case` names (`*` `?`); without `--condition` the spans are made
with the wires as strung, the departure angles by each section's own
calculation. On the command line there is no last run, so `ohl report
usage` **runs the three checks** itself, as `ohl tensions`, `ohl strings`
and `ohl line --load-cases` do: the tension and the string rules from
`--rules` (else from the `.ohlr` files next to the line; one file with
rules of each kind), the load cases from `--load-cases` (else the one
`.ohllc` next to the line). What has no rules or no load cases is said
first, NOT CHECKED. `ohl report structure-loads` computes the loads of
every structure in the same load cases; `--case` takes the load cases of
that name (`*` `?`), `--section` and `--circuit` the structures holding
them. `--local` takes the structures' local conditions in both. `--csv` writes the main table, and the report's other
tables beside it (`F-structures.csv`, `F-blowout.csv`, …).

`ohl report material` takes the parts library as `ohl parts` does:
`--parts`, else the project's own, else the `.ohlparts` files next to the
line.

The wire clearance report runs the check as `ohl line --rules` does
(each case solved with its jumpers, the rules by their calculation, the
case pairs; its lines printed) and takes its envelope: per rule, measure
and wire (pair) the lowest over the cases, below the rule — the counts
of pieces too close are not kept there (the column stays empty). A jumper
that can rest in two shapes without wind is in it in both (*jumper J1,
other shape*), with a note. The
internal clearance report runs `ohl internal` with the same rule file
and cases.

`ohl report galloping` runs `ohl clearance galloping` with the parameters
of `--params` (else the one `.ohlg` next to the line) in the weather cases
the file names, or those of `--case`; `--csv` writes the pairs closer than
required, `F-every-pair.csv` beside it every pair. `ohl report
thermal-limit` searches as `ohl thermal clearance-limit` does with the same
files (steps of 10 °C, then to 0.5 °C), the whole line; `--ambient` adds
the currents at the limits.

**An option that the report asked does not take is refused**, with the
reports that take it (*wires: --surface is not taken (the reports that take
it: summary, heights, clearances)*). With `--also`, an option that only some
of the reports take is said for the others in a line. The clearances, the
wires, the internal clearances and the thermal limit check **one** rule file:
several `--rules` are refused.

The vegetation and danger trees are an option of the check's own command:
`ohl lidar vegetation LINE … --report F.html` writes the page beside its
other files, from the same run
([Vegetation and danger trees](analyses.md#vegetation-and-danger-trees)).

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
of the checks, else its active surface, else the only one it keeps, is
taken by default. The clearance report takes the LiDAR points' ground
instead with `--lidar-ground`, as `ohl zones` does. The
criteria take every `.ohlr` file next to the line unless `--rules` is
given, and the one `.ohllc` next to it unless `--load-cases` is. `--csv`
writes the main table (the summary's spans, else its sections; the
heights' structures). `--without COLUMN` leaves a column out of the page
and the CSV files by its name, as the **Columns** menu does.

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
load average 6 to 11; part 2's rows load average 2 to 4, part 4's 4 to 7), by

```bash
cargo test --profile bench-fast -p ohl-reports --test country_speed -- --ignored --nocapture
```

| Step | Time |
|---|---|
| The weather case of the points solved (when it is not solved yet) | 15.8 s (50 934 of 50 936 sections) |
| The line summary without sagging data and wire lengths | 2.1 s |
| … with the sagging data | 22.5 s (2.0 ms per section on one thread; 61 sections not made then: the Sagging panel did not settle at their stringing temperature, said — none since 2026-12-12, [the stretch's second stop](../theory/sagtension.md#the-wires-own-weight-is-conserved)) |
| … with the wire lengths | 21.5 s (1.9 ms per section on one thread; none not made since 2026-12-13 — 3 before, where a probe of the search over the sheaves failed: [it climbs back now](../theory/sagtension.md#sagging-outputs)) |
| Its printable page | 0.35 s (70 MB), 0.51 s with the sagging data (101 MB) |
| Its shapefiles | 8.0 s (153 MB zipped: 102 104 spans' wires and their points) |
| The structure heights with their page | 14 ms (12 000 structures) |
| … the wires' heights above the ground (part 2; a corridor TIN of 60 000 points) | 0.66 s (102 104 spans; 0.03 ms per span on one thread); the page 0.15 s (29 MB) |
| Clearance report: the cross-sections, kept by the vertical check as it runs (a ground rule of 30 m: 96 177 spans below) | 0.17 s for the 1000 drawn (0.17 ms each), within the check's 79 s |
| … the report: its rows and page with 1000 drawings | 0.49 s (47 MB) |
| … its shapefiles | 2.5 s (15 MB) |
| Wire clearance report (part 3): the cross-sections kept by the check as it records its findings | 0.10 s for 102 104 findings (1.0 µs each); the wires crossing and the ground for the worst 1000: 9.4 ms (the index of the wires 12 ms) |
| … the report: its rows and page | 0.49 s (53 MB, 1000 drawings); its shapefiles 2.2 s (11 MB) |
| Wind and weight spans (part 4), one weather case, the sections solved in it | 38.0 s; the report 0.33 s (110 005 rows, 43 MB) |
| Departure angles and blowout (part 4), one still weather case, the sections solved in it | 36.8 s (a case with wind is solved from both sides, not measured: about twice that); the report 1.7 s (204 220 rows, 133 MB) |
| Alignment points and their report (part 4) | 0.27 s (3 036 rows) |
| Structure loads | Not measured on the country: it reads the last run and solves nothing |
| Usage | Not measured on the country: it reads the checks' last runs and solves nothing |
| Internal clearance report: the views kept by the check | Not measured on the country: its structures have no type, so no body (NOT CHECKED). On the typed example (30 rows below a rule) the whole `ohl report internal`, check and views, takes 0.07 s |

Before **Run** the footer estimates from these times (then from the last
run). A whole country's page is large for a web browser: for printing,
take a route or a circuit (*2 What it covers*); the CSV and the
shapefiles take the whole.
