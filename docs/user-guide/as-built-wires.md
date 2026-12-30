# As-built wires

*Built, in active development (not approved yet).* **Checks › As-built
wires…** in OHL-Design: a catenary fitted to the LiDAR points of the wire
classes in every span, compared with the model, and the conductor
temperature at the survey. This page explains the window setting by
setting; its **As-built wires: user guide ↗** opens it. How the fit and
the temperature are found:
[theory › As-built wires](../theory/lidar-analysis.md#as-built-wires).

## What it answers

**Do the wires hang as modelled, and how hot were they at the survey?**
Per span, the points of the wire classes near the modelled wire are
fitted with a catenary; its sag and its mid-span height are compared with
the model solved in still air; the model is then solved hotter or colder
until it sags the same: the conductor temperature at the survey.

![A span: LiDAR points of the wire classes along it, an outlier above the wire dropped, the fitted catenary and the model in still air, the sag difference between them](../images/analyses/wire-fit.svg)

*The fit: the points near the modelled wire, outliers dropped, the fitted
catenary against the model.*

![The As-built wires window, Setup tab: 1 What it checks, 2 Scope with the circuits, routes and sections, 3 Model opened with Model temperature, Points across, Points up or down, Survey temperature and Structures, 4 Time of scan with Read the time of scan, the Run footer](../images/analyses/as-built-wires-setup.png)

*The window, Setup tab with *3 Model* opened, on the synthetic example
line with its point cloud.*

**What it needs:** a point cloud in the project with points classified as
wires (roles `conductor`, `shield_wire`: [LiDAR classification](analyses.md#lidar-classification));
without one, **Run** is greyed and says where to import one. Sections
with creep or load conditions need their weather cases.

## The window, setting by setting

### 1 What it checks

The question in short, the longer text in its **(?)**, and **How it is
computed** with the drawing. **As-built wires: user guide ↗** opens this
page.

### 2 Scope

**Circuits**, **Routes** and **Sections** (the shared picker:
[The scope of a check](desktop-app.md#the-scope-of-a-check)): the spans
fitted. Kept in the project. With routes ticked in Versions › Working on…, a
scope left untouched covers those routes; **Whole line** covers every route
([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)).

### 3 Model (folded)

A labelled row each, a line under them saying what each changes.

| Setting | Unit | Default | Range | What it does — what changes in the result | Theory |
|---|---|---|---|---|---|
| **Model temperature** | °C | 15 | any | the conductor temperature of the still-air case the model is solved in and compared with: *Model sag* and *Δmid* change, the fit itself does not | [As-built wires](../theory/lidar-analysis.md#as-built-wires) |
| **Points across** | m | 1.0 | 0.05 to 10 | the largest plan distance of a point from the span's vertical plane to be fitted. Larger takes in points of a neighbouring wire or of vegetation; smaller leaves out a wire hanging far from the model (*too few points*) | [As-built wires](../theory/lidar-analysis.md#as-built-wires) |
| **Points up or down** | m | 3.0 | 0.1 to 30 | the largest height difference of a point from the modelled wire. Same trade as across: a wire sagging much more than modelled needs more | [As-built wires](../theory/lidar-analysis.md#as-built-wires) |
| **Survey temperature** — **estimate it** | — | on | on / off | per span fitted, the temperature at which the model's sag equals the fitted one (searched from −30 to 120 °C, about six section solves a span): the *Temperature* column and the mean. Off: a shorter run, no temperature | [As-built wires](../theory/lidar-analysis.md#as-built-wires) |
| **Structures** — **as deflected in the reference case (when current)** | — | on | on / off | while the line's [reference state of the structures](calculation-level.md#the-reference-state-of-the-structures) is current, the model's attachment points are those of the structures solved in the reference case (with the survey day's weather as reference case, the model matches the scan); off, or no current state: as drawn. With a reference of each section's own case in use, each span is compared in its own section's case, not in still air at the model temperature. The results say which. Time: none | [Structure flexibility](../theory/structure-flexibility.md) |

Fixed, not in the window: 5 % of the span left out at each end (clamps,
jumpers, strings) and at least 20 points for a fit (the command line has
them).

### 4 Time of scan

*Built, in active development (not approved yet)* (**Decision
(2026-12-08):** "displaying the time of scan would help"). **Read the
time of scan** reads, in the background, when each section's wires of
the scope were scanned: the first and last time stamp of the points of
the wire classes over its spans (as wide as *Points across* plus 2 m),
one line per section — the same text as the Sections table's
**Scanned** column ([Tables › The Sections table](tables.md#the-sections-table)).
Use it to set a section's **Display [°C]** (or the reference case) for
the scan's condition; no weather case is made.

| What it shows | When |
|---|---|
| `2026-05-12 12:41–13:05 local time (UTC+02:00)` | the files hold adjusted standard GPS time: a date and time in this computer's local time, its offset from UTC said (GPS time is ahead of UTC by the leap seconds, taken off) |
| `Tue 10:41–11:05 GPS time of week (no date in the files)` | the files hold GPS week time: a day of the week and a time, no date |
| *no time stamps (N wire points without: LAS point format 0 or 2)* | the points have no time (LAS point formats 0 and 2) |
| *no time stamps (no wire point read over its spans)* | no wire point found over its spans in the files |

The notes under the list say which files were not read (moved, deleted)
and whether the files mix both kinds of GPS time.

**After an import** (since 2026-12-28) the times read before are **out of
date**, as a section's points may now be of another day: the window says so
above the list, the Sections table before each time. **Read the time of scan**
reads them again; it waits while points are imported.

**Where the times come from.** The project's point store keeps no time
stamps: they are read from the LAS/LAZ files the cloud was imported
from, where they still are — each file read whole, about 1 minute per
10⁸ points (exit clause: 30 minutes). Files whose extent misses every
span are skipped. A cloud converted from another coordinate system at
import keeps its files in that system: its points do not meet the spans
(*no time stamps*). A cloud that names no files (a COPC file read in
place, a project joined from a server) has none to read.

### The footer

The line saying what a run will do (the spans in the scope), **Run** and
**Stop** ([The Run footer](desktop-app.md#check-windows-the-run-footer)).

## The results

![The As-built wires window, Results tab after a run: fitted spans and mean survey temperature above the table of spans with points, rms, sag, model sag, sag and mid-span differences and temperature](../images/analyses/as-built-wires-results.png)

*The Results tab after a run on the synthetic example line.*

Above the table: what the structures were taken as (reference case or
as drawn), *fitted n of m spans* and the mean survey temperature; in the
warning colour the sections that did not solve (*NOT ALL COMPARED*: their
spans are not in the table) and the spans whose temperature could not be
found, each with the reason. One row
per span of the scope (the shared table:
[The results table everywhere](desktop-app.md#the-results-table-everywhere),
without a filter); a row clicked selects the span.

| Column | Unit | What it is |
|---|---|---|
| **Span** | — | the section and span (from 1), with its structures |
| **Points** | — | points fitted (outliers dropped); *too few points* when below 20; an error in the error colour |
| **rms [m]** | m | the root mean square of the points' vertical distances from the fitted catenary |
| **Sag [m]** | m | the fitted wire's sag (largest vertical distance below the chord) |
| **Model sag [m]** | m | the model's sag in the compared case |
| **Δsag [m]** | m | fitted minus model: positive, the wire hangs lower than modelled |
| **Δmid [m]** | m | the height difference at mid-span, fitted minus model |
| **Temperature [°C]** | °C | the conductor temperature at the survey (empty: not estimated, outside −30 to 120 °C, or, said in a note, the wire [too slack to be solved](terrain.md#a-section-too-slack-for-its-suspension-clamps) at the sag surveyed) |

**Export CSV…** writes the rows (`as-built-table.csv`). The results are
marked *out of date* when the line or the points change
([Results out of date](desktop-app.md#results-out-of-date)).

## What is assumed

- **Simplification:** still air at the survey — the points are taken in
  the vertical plane through the chord; a wire blown sideways gives a
  smaller sag, so a lower temperature
  ([theory](../theory/lidar-analysis.md#as-built-wires)).
- The temperature is that of the model's sag–temperature relation: errors
  of the model (stringing tension, creep) show up as temperature.
- A bundle's subconductors are fitted together, through their middle.

## Without the window

```text
ohl lidar fit-wires LINE.ohl.json (--lidar FILE.las | --pointcloud PROJECT.ohl#NAME)
    [--role conductor --role shield_wire] [--lateral 1] [--vertical 3]
    [--temperature 15] [--min-temperature -30 --max-temperature 120]
    [--no-temperature] [--weather CASES.ohlwc]
    [--structure-reference use|ignore] [--csv OUT.csv]
```

The CSV has a row per span: section, span, `from_structure`,
`to_structure`, then the fit; and a row *not checked: …* for each
section that did not solve and each span that could not be fitted. An
example run:
[Analyses › As-built wires](analyses.md#as-built-wires).
