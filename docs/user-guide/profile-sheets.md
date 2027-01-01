# Profile sheets

*Built, in active development (not approved yet).* **Plans & sheets ›
Profile sheets…** in OHL-Design. This page explains the window for a line
designer: what the sheets are for, how a route is cut into sheets, and
every setting. The window's **How it works: user guide ↗** button opens
this page. Everything the drawings hold in detail (structures, line
width, elevations, files, the profile CSV and XML):
[Drawings and profile exports](drawings.md); the template's every key:
[Sheet templates](sheet-templates.md); how the sheets end, the paper is
chosen, the plan is straightened and the profile's height range is
chosen: [theory › Plan and profile drawings](../theory/drawings.md).

## What they are for

**How high do the wires hang over the ground along the route, span by
span, and where does each structure stand?** A profile sheet shows a
stretch of a route as **plan and profile**: the plan, straightened along
the route, above the profile, both at the same horizontal scale so they
line up station by station; the profile with the ground, the side ground,
the required-clearance line, the structures and the wires; under it the
template's **band rows** (stations, spans and what else the template
lists). A route is cut into as many sheets as it needs, each in the frame
and title block of the sheet template. The same window writes the
profile's numbers as CSV and XML.

![A profile sheet: the plan above the profile, the band rows under it, match lines at the sheet's ends, the legend, key map and title block of the template](../images/plans/profile-sheet-layout.svg)

*A profile sheet (schematic). The template places the panels; by default
the plan is above the profile.*

The sheets are for the export only: the Profile page stays one continuous
view along the route, without sheet breaks. **Show the export's sheets
over the profile and the plan** (in this window) shows where they would
break ([Sheet preview](drawings.md#sheet-preview)).

The route plan, the situation plans and the phase plan take this window's
weather cases, each with its own template and route
([Route plan](route-plan.md), [Situation plans](situation-plans.md),
[Phase plan](phase-plan.md)).

## How it works, step by step

### 1. The route and its weather cases

Each route chosen in **Route** is drawn on sheets of its own, in its own
files. The wires are drawn in the weather case of each circuit (**Weather
cases per circuit**, else the template's `[cases]`, else the case shown),
or as a plan submission asks with the preset **Plan submission** (the top
wires at their least sag, the others at their largest),
solid; with **the other weather cases too**, every other case dashed. A
case not solved yet is solved while the window is open, and the export
waits for it (with every weather case ticked: all of them, the message
saying how many are still being solved; every case of a real line of
187 weather cases took about 240 s in the background).

### 2. How a route is cut into sheets

![Each sheet holds as many whole spans as fit and ends at a structure on the line; a break within the break clearance of another structure moves back](../images/plans/profile-sheet-breaks.svg)

From the paper and the template, the export knows how many metres of
route one sheet holds at the **horizontal scale**. Starting at the
route's first structure (or at the station range's start), each sheet
takes **as many whole spans as fit** and ends at the last free place
within its reach; the next sheet starts there (a **match line**). A
sheet never ends in the middle of a span. A free place is:

- a structure **on the line** (on the alignment), or an alignment point
  without a structure;
- at least the **Sheet breaks** clearance on paper (2 mm by default)
  from what is drawn of every other structure.

A structure **beside the line** (a connection away from the alignment)
never ends a sheet. With [several station ranges](#several-station-ranges)
each range is cut alone, the same way. When the farthest place within reach is not free, the
break moves back to the last one that is. When none fits, the sheet runs
on to the next free place: it is drawn anyway, longer than its paper, and
the export warns. A span longer than the sheet is drawn anyway too, with a
warning.

<a id="several-station-ranges"></a>
**Several station ranges.** *Built, in active development (not approved
yet).* Ticked **Stations**, **+ a range** adds another range: only those
stretches of the route are drawn, each range its **own series of
sheets** — starting at its first station, cut at structures as above,
ending at its last — one after the other in **station order** (typed in
any order, either end first) and **numbered on**: with 3 sheets in the
first range and 2 in the second, the second's are sheets 4 and 5 of the
set (*Sheet 4 / 5*), its files `R-sheet-04…`, one PDF holding all. A
range's last sheet holds its end station (an annotation placed there is
on it). The route's own notes (its curves, its side lines) are said once,
on the first sheet. Ranges may touch (one ends where the next starts) but
not overlap: a stretch would be drawn twice — the window says so under
the ranges and the export refuses. With the optimised paper, every
candidate is laid out range by range and the one best over all of them
is kept (one choice for the set). The sheet preview's **Sheet n of N**
counts every range's sheets. One continuous drawing, the profile's CSV
and XML and the model space run from the first range's start to the last
range's end (said in the warnings for the continuous drawing).

### 3. The plan above the profile

The plan shows the line width (± m, **Line width**) either side of the
axis, straightened along the route: the axis, the corridor, the wires,
the structures, and, as asked, the project's drawings and orthophotos
under it, the isoclearance lines of the last vegetation check, and the
structures' **elevations**. Along the route it is at the horizontal
scale; across, at the same scale unless **Plan across** gives its own.
With **Plan** at *true plan* it is the ground as it lies instead, each
sheet turned along its chord: [The true plan](#the-true-plan).

### 4. The profile and its heights

The profile panel takes the height left on the sheet. Its heights are at
the **vertical scale**, which is never changed. Its height range fits the
ground, the clearance line and the wires' lowest points; when the
structures' tops do not fit they are cut at the panel's top (warned);
when not even the ground and the wires fit, the **datum is stepped** at a
structure (warned). Details: [Sheets](drawings.md#sheets) and the
[theory](../theory/drawings.md#the-profiles-height-range-on-a-sheet).

### 5. The band rows, the sheet's ends and the furniture

Under the profile the template's band rows. A structure at a sheet's end
is drawn whole on both sheets. Around the panels the template's frame,
legend, key map, scale bars, north arrow, revision and stringing tables,
notes and title block, with this window's values (sheet *n*/*N*, the
first and last structure, the station range, the scales).

Where files of an import into the point cloud are missing for good, a line in
red over the panels says NOT ALL CHECKED and names them, on every sheet
([Files lost for good](lidar-points.md#files-lost-for-good)).

### 6. The paper

![Every ticked size in each allowed orientation laid out and ranked: fewest warnings, then least empty paper, then least paper, then fewest sheets](../images/plans/profile-sheet-paper.svg)

With a fixed paper every sheet is that size (landscape, or **portrait**).
With **optimised from the ticked sizes**, every ticked size in each
allowed orientation is laid out exactly as the export would, at the
scales set (never changed), and the layout kept per route is the one
with the fewest warnings, then the least empty paper in the panels, then
the least paper, then the fewest sheets, then the smallest largest sheet.
**different sizes allowed** lets a route's sheets take different sizes of
one standard; **same paper on every route** chooses one for all routes.
The export says which layout each route took. More in [Paper size and
orientation](drawings.md#paper-size-and-orientation).

### 7. The files

The drawing is written in the formats ticked, one set of files per route
([The files](#the-files)), into the folder chosen. With **DXF** ticked,
**DXF version** chooses R12 (opens everywhere) or R2010 (line weights,
true colours, fills and images):

![The Profile sheets window with PDF and DXF ticked and the DXF version list open under the formats: as the template (R12), R12, R2010](../images/plans/profile-sheets-dxf-version.png)

## The window, setting by setting

![The Profile sheets window on the example line: the template, the route, the paper A3 split at structures, the scales 1:2000 and 1:200, the line width ±40 m, the sheet breaks 2 mm, the stations, the clearance line, side profiles, plan across, logos, elevations, PNG, the formats, the folded sections, the ticks, the name and folder, Export](../images/plans/profile-sheets-window.png)

*The window as it opens on the example line (the defaults).*

In the window's order. The settings are kept in the project per branch (project setting `app.drawings.<line>`), except the route and the
folder ([In the desktop app](drawings.md#in-the-desktop-app)). They are
for the export only: the Profile page stays one continuous view and no
computed number changes with them.

### The settings grid

| Setting | Unit, default, range | What it does, what changes in the drawing | Theory |
|---|---|---|---|
| **How it works: user guide ↗** | — | Opens this page. | — |
| **Template** | the built-in template | The page, frame, title block, band rows, legend, key map and styles. A list (built in, the project's, the library folder's, a plugin's), **Load file…** (a `.ohlsheet` kept in the project, [asked first](library-editors.md#the-name-is-taken) where the project has another of that name) and **Save as file…**. A template that does not read is said under it. Every key: [Sheet templates](sheet-templates.md). | — |
| **Route** | every route | *every route*, or one route (*id name*): each route on sheets of its own, in its own files. More routes: more files, one drawing each. | — |
| **Paper** | A3, split at structures | **one continuous drawing** (no sheets: the route at the scales, as long as it is); **the template's: …, split at structures** (when the template gives a page); **optimised: size and orientation from the ticked sizes**; or a ticked size, **split at structures**. A larger paper holds more route per sheet: fewer sheets. Optimised lays out every candidate (longer than a fixed paper; the time is not measured yet). | [Where a sheet ends](../theory/drawings.md#where-a-sheet-ends), [The paper](../theory/drawings.md#the-paper-of-the-sheets) |
| **portrait** (beside a fixed paper) | off | The sheets turned to portrait: less route per sheet, a taller profile panel (fewer datum steps). Greyed for one continuous drawing. | [Height range](../theory/drawings.md#the-profiles-height-range-on-a-sheet) |
| with optimised: orientation | landscape or portrait | **landscape or portrait**, **landscape only**, **portrait only**: the orientations tried. Both: also a layout with each sheet turned as suits it. | [The paper](../theory/drawings.md#the-paper-of-the-sheets) |
| with optimised: **different sizes allowed** | off | A route's sheets may take different sizes of one standard (e.g. A3 and A4), to use less paper. More candidates. | [The paper](../theory/drawings.md#the-paper-of-the-sheets) |
| with optimised: **same paper on every route** | off | One paper for every route (only with *every route* and more than one route; greyed otherwise). | [The paper](../theory/drawings.md#the-paper-of-the-sheets) |
| with optimised: **Compare sizes** / **Hide** | — | Lists every candidate for the first route drawn, best first (its warnings, paper and how full its sheets are), in a box that scrolls. The note above it names the ranking's steps in order: the fewest warnings, the least empty paper in the panels, the least paper, the fewest sheets (then the smallest largest sheet). | [The paper](../theory/drawings.md#the-paper-of-the-sheets) |
| **Paper sizes (n ticked)** (folded) | ISO A0–A4 ticked | A tick per size, by standard (ISO A with the long A sizes, ISO B, ANSI, ARCH): the sizes offered in **Paper** and those the optimiser may choose from. | [Paper size and orientation](drawings.md#paper-size-and-orientation) |
| **Scale** horizontal 1: | 2000 (10 to 100 000) | Along the route, plan and profile. A larger number: more route per sheet, fewer sheets, everything smaller. | [Scales](../theory/drawings.md#scales-and-what-a-submission-asks) |
| **Scale** vertical 1: | 200 (10 to 100 000) | The profile's heights. Its ratio to the horizontal scale is the exaggeration (10 × by default). A larger number: a flatter profile, fewer datum steps. | [Height range](../theory/drawings.md#the-profiles-height-range-on-a-sheet) |
| **Line width** ± | m, 40 (1 to 2000) | How far either side of the axis the plan shows, and which structures beside the line and wires are drawn (a wire leaving it is cut at its edge). The same setting as the Profile page's **line width ±**. Not where sheets end. | [The plan straightened](../theory/drawings.md#the-plan-straightened-along-the-route) |
| **Sheet breaks** | mm on paper, 2 (0 to 20, 0.1 steps) | The clearance on paper between a sheet break and what is drawn of every other structure (2 mm = 4 m at 1:2000). Larger: breaks move back more often, sheets end earlier, maybe more sheets. | [Where a sheet ends](../theory/drawings.md#where-a-sheet-ends) |
| **Stations** **from** … **to** … | m, off; 0 to 1000 when ticked first | Only this station range, as shown along the alignment (its start station and equations): the first sheet starts and the last ends at it. Fewer sheets. | [Where a sheet ends](../theory/drawings.md#where-a-sheet-ends) |
| **+ a range**, **range n: from … to …**, **×** (when ticked) | m; the next 1000 m after the last range | Another station range: its own series of sheets in the same set, numbered on after the one before, in station order ([Several station ranges](#several-station-ranges)); **×** removes it. Ranges that overlap are said under them and refused by the export. More ranges: more sheets, none between them. | [Where a sheet ends](../theory/drawings.md#where-a-sheet-ends) |
| **Clearance line**: **ground +** | m, off; 7 when ticked (0 to 100) | A line that far above the ground on the axis in the profile (typed; greyed while it comes from a rule). | [The clearance line](../theory/drawings.md#the-clearance-line) |
| **Clearance line**: which ground rule | **the largest for each circuit** | Shown when the project has ground rules: the rule the clearance line and the lines below the lowest conductor take — one by name, or for each circuit the largest of its voltage. Kept with the project's drawing settings. | [The clearance line](../theory/drawings.md#the-clearance-line), [Lines below the lowest conductor](../theory/drawings.md#lines-below-the-lowest-conductor) |
| **Clearance line**: **from the ground rule "…" (… m)** | on, when the project has a ground rule with a vertical distance | The line at that rule's largest vertical distance over the line's voltages (Checks › Ground clearances, else the rule file chosen) instead of the typed one. | [The clearance line](../theory/drawings.md#the-clearance-line) |
| **Side profiles** | m, none (−2000 to 2000 each) | **+** adds a ground profile beside the axis at an offset (right positive looking ahead; the first at 10 m, the next on the other side), dashed in the profile; **×** removes it. | [The plan straightened](../theory/drawings.md#the-plan-straightened-along-the-route) |
| **Plan** | **as the template (straightened)** | **straightened along the route** (each station right above its place in the profile; at a bend the ground stretched or shown twice) or **true plan (turned, not straightened)**: the ground as it lies, each sheet turned so its chord runs along the paper, at the horizontal scale both ways, a north arrow on each; on a bend a station stands apart from its place in the profile (said on the sheet, stations ticked on the axis), what leaves the panel cut and warned. Its place above or below the profile is the template's `[layout] order`. Same time to draw. Kept with the project's drawing settings. See [The true plan](#the-true-plan). | [The true plan](../theory/drawings.md#the-true-plan-turned-along-each-sheet) |
| **Plan across** **own scale 1:** | off; half the horizontal scale's number when ticked (10 to 100 000) | The plan across the line at its own scale (along it the horizontal scale stays, to line up with the profile): a wider or narrower band on the same paper. | [The plan straightened](../theory/drawings.md#the-plan-straightened-along-the-route) |
| **Logos** | none; mm width 30 (1 to 500) | **Add a logo…** (SVG, PNG, JPEG) into the title block, its width in mm; **×** removes it. A logo that only the project names (added on another computer) is read where it lies beside the project; else the export says so. DXF R12 holds no images: PNG and JPEG logos are left out of it (DXF R2010: an image file beside the DXF). | — |
| **Elevations** | **off** | **off**, **above**, **below**: each structure seen along the line on the plan, a leader from where it stands. The plan panel grows to hold them. See [Elevations](drawings.md#elevations). | [Elevations](../theory/drawings.md#elevations) |
| **Elevations**: **base** | mm on paper, 10 (0 to 500) | From the line to the elevation's base. Greyed while off. | [Elevations](../theory/drawings.md#elevations) |
| **Elevations**: **at** | °, 90 (−180 to 180) | The angle between the line and the elevation's height (90°: perpendicular; 0°: along the line). Greyed while off. | [Elevations](../theory/drawings.md#elevations) |
| **PNG** | dpi, 150 (30 to 600) | The PNG images' resolution (also the route plan's and the other plans'). Higher: larger images, longer to write. | — |
| **Formats** | PDF | **SVG**, **DXF**, **PDF**, **PNG**, **CSV**, **XML** (each says what it writes on hover). PNG renders each sheet: the longest. | [The files](#the-files) |
| **DXF version** (with DXF ticked) | as the template (R12 in the built-in one) | **as the template (…)**, **R12** or **R2010** (each says what it holds on hover), for the sheets and the model space; the Route plan, Situation plans and Phase plan windows write the version chosen here too (else their own template's). R12 opens in every CAD program but has no line weights, true colours, fills or images; R2010 keeps the pens' weights and colours, the tables' white ground, the logos and the orthophoto (as image files beside each DXF: keep them in its folder). Same drawing, the same time, smaller files ([measured](#what-the-dxf-version-costs)). Neither has been opened in a given CAD program yet. | [Files](drawings.md#files) |

![The plan of a sheet: the axis, the line width either side, the corridor's edges, the side profiles; a structure beside the line within the line width drawn, one beyond it not, a crossing wire cut at the edge](../images/plans/line-width-band.svg)

*Line width, side profiles and the corridor in the plan.*

![A profile panel: the ground on the axis, the side profiles dashed, a span's wire and the clearance line d above the ground](../images/plans/clearance-line.svg)

*The clearance line: the ground on the axis + d.*

![Three elevations along the line: above at 90°, below at 90°, above at 60°; the base offset from the line and the dashed leaders](../images/plans/elevation-placement.svg)

*Elevations: above or below, the base offset and the angle.*

![The Profile sheets window with the optimised paper: the orientation, different sizes allowed, same paper on every route, Compare sizes; elevations above; two side profiles; two station ranges](../images/plans/profile-sheets-optimised.png)

*With **optimised from the ticked sizes**, elevations above, two side
profiles and two station ranges (100–500 m and 700–1100 m).*

### Below the grid (folded sections)

![The folded sections open: weather cases per circuit with the drawn and stringing case of each circuit, the versions of the line, more of the template with the corridor, LiDAR classes, the profile side lines, the backgrounds under the plan and the key map, the lines below the lowest conductor, the band rows and the elevation options](../images/plans/profile-sheets-sections.png)

*The folded sections opened (the example line).*

**Values of the template (title block, band rows)** — a field per value
the template asks for (its label; **\*** when required, the export says
which are missing): a text field, or for a value per sheet a row per
sheet (**sheet** n, its text, **×**) and **+ a sheet's value**. Empty
template: *The template asks for no values.*

**Weather cases per circuit (drawn, stringing tension)** — first the
preset, then a row per circuit (and **earth wires**), two choices each.
A row is a section's electrical system; a section without a system of
its own on a conductor path that has one (a branch jumpered onto a
circuit, as the example's *Branch*) is its circuit's row, by the
circuit's name; **earth wires** are only the sections with no system on
their whole conductor path (earthed), and take the template's
earth-wire case. **Decision (2026-12-07):** "go ahead with
recommendations" — before, every section without a system was an earth
wire here. The sheet's `sag` and `stringing` bands key their lines
the same (2026-12-09; before, a branch's line there read *earth wires*).

<a id="plan-submission"></a>
**Plan submission: the top wires at their least sag, the others at their
largest** (off) — the weather cases a plan submission's longitudinal
profile asks for: the top conductor at its least sag and the lowest
conductor at its largest (ESTI No. 235, 2.2.2 a)). Ticked, OpenOHL
chooses the drawn case of every wire itself, from all the project's
weather cases:

1. In each span the wires within 0.5 m of the highest are its **top
   wires** (the earth wires count), those within 0.5 m of the lowest its
   **lowest wires**.
2. A top wire (and the lowest of no span) is drawn in the weather case of
   its **least sag**; every other wire — the lowest, those between, a wire
   alone in its span — in the case of its **largest sag**, each section by
   its spans' largest sag, in the case as it is drawn. **A case with wind
   is drawn from its own side only** (as every view draws it since
   2026-12-15, [Weather cases shown](desktop-app.md#weather-cases-shown)):
   its sag is the same from either side (at angle structures nearly so,
   [theory](../theory/drawings.md#the-weather-cases-of-a-plan-submission)),
   so the same case is chosen; only the wires' blown-out position in the
   plan differs. To draw the other
   side too, the project needs the case with the opposite direction (e.g.
   *storm — from the left (270°)* beside *storm — from the right (90°)*):
   tick **the other weather cases too (dashed)** below and it is drawn
   dashed with the others (in the views: tick both in View › Display
   weather cases…).
3. Every weather case is solved first, in the background while the window
   is open: under the tick the window says how many are still to solve,
   then what was chosen, e.g. *Plan submission: the top wires at their
   least sag (case high wind), the lowest and the others at their largest
   sag (case max temperature)*; the **Drawn** column shows each circuit's
   chosen cases and cannot be changed while the preset is on. The export
   and the preview wait until every case is solved.
4. **On the sheet** the same sentence is the title's third line.

![The weather cases per circuit with Plan submission ticked on the example line: under the tick what it took, every wire at its largest sag (case max temperature; no wire above the lowest), and the Drawn column showing Plan submission: max temperature for each circuit](../images/plans/profile-sheets-plan-submission.png)

*Plan submission ticked on the example line, every case solved.*

What changes: only the case each wire is drawn in (solid) — the top wires
higher, the others lower than in a cold case; the dashed other cases and
the stringing band are as without it. The preset is the profile's: the
route, situation and phase plans keep the cases per circuit. Kept with
the project's drawing settings. How the cases are chosen and what is left
out: [theory](../theory/drawings.md#the-weather-cases-of-a-plan-submission).
On the example line the two phases of circuit 1 hang at one level and the
branch alone in its spans, so no wire is above the lowest: *every wire at
its largest sag (case max temperature; no wire above the lowest)*.

| Column | Default | What it does |
|---|---|---|
| **Drawn** | the template's `[cases]` case, else **the case shown** | The case the circuit's wires are drawn in, solid. A case not solved yet is solved while the window is open; the export waits for it. |
| **Stringing** | the template's stringing case, else **none** | The case whose tension a `stringing` band row writes. |

A template's case given as a temperature takes the still case at it.

**Revisions (n)** (when the template has a revision table) — the rows,
oldest first, each **Rev**, **Date**, **What changed**, **By**,
**Checked** (text) and **×** (delete); **Add a row** (the next index:
A → B, 3 → 4; today's date) and **Add the last version commit** (its
date, message and author; greyed without one).

**Versions of the line, roles** — **This line**: its role (**as it is**,
or a role of the template's `[roles]` or the usual ones — new, existing,
to remove …): its pens. Each other branch drawn with it: its role,
its label (`{name}`, `{voltage}`) and **×**; **Add a branch…**
adds one (role *existing*). Without other branches: *No other
branch (Versions › Working on…)*.

**More of the template** — the template's own options, over its values:

| Setting | Unit, default, range | What it does | Theory |
|---|---|---|---|
| **corridor ±** | m; the template's width, else 25 (0 to 10 000) | Its edges in the plan, the key map and the route and situation plans (their **the corridor**). | [The corridor's sides](../theory/drawings.md#the-corridors-sides) |
| **LiDAR classes** | the template's (greyed when it draws none) | The classes drawn as dots where the template draws LiDAR points, typed `2, 3, 5`. | [LiDAR points](../theory/drawings.md#lidar-points) |
| **profile side lines** | as the template says | Where the profile's two side ground lines run: the corridor's edges, **at a distance** (m, 0.1 to 10 000), or under the lowest arm (then **Circuits: n of m**, a tick menu that stays open: the phase circuits ticked, earthed ones marked; **Default**). | [The corridor's sides](../theory/drawings.md#the-corridors-sides) |
| **the project's drawings under the plan** | the template's | Its DXF drawings straightened along the line under the plan (layer `OHL_BACKGROUND_DRAWINGS`); greyed when the project has none. | [Sheet templates](sheet-templates.md#drawings-and-orthophotos-under-the-plan) |
| **the project's orthophotos under the plan** | the template's | Its orthophotos resampled along the line under a white veil (SVG, PDF, PNG; DXF has no images). | [Sheet templates](sheet-templates.md#drawings-and-orthophotos-under-the-plan) |
| **the project's drawings under the key map**, **… orthophotos under the key map** | the template's | The same around the route in the small map, north up; greyed when the template has no key map. | — |
| **lines below the lowest conductor (the project's ground rules)** | off | For each circuit its lowest conductor lowered by the ground clearance its rule requires. | [Lines below the lowest conductor](../theory/drawings.md#lines-below-the-lowest-conductor) |
| **the template's band rows** | on (greyed without rows) | The rows under the profile. | — |
| **elevations at 1:** | off; the template's, else 1000 (10 to 100 000) | The elevations' own scale instead of the horizontal one. | [Elevations](../theory/drawings.md#elevations) |
| **elevation labels:** **number**, **type**, **height**, **vertical string length**, **heights to and between the arms**, **arm heights** | the template's | The texts written beside each elevation. | [Drawings › Elevations](drawings.md#elevations) |
| **elevations as stick figures** | the template's, else off | The stick figure even where members or a pole's outline exist: easier to read at a small scale. | [Elevations](../theory/drawings.md#elevations) |

Each key: [Sheet templates](sheet-templates.md).

### The ticks under them

| Setting | Default | What it changes |
|---|---|---|
| **Preview sheet**, **sheet** n | off, 1 (1 to 999) | One sheet as the export draws it, in a window of its own ([The Sheet preview window](#the-sheet-preview-window)). |
| **the profile alone (no plan)** | off | No plan panel: a taller profile; the files are named `…-profile`. |
| **the other weather cases too (dashed)** | off | Every other weather case's wires, dashed, each from its own solution; the cases not solved yet are solved in the background while the window is open (not kept up by edits at once), and the export waits for all of them. |
| **the violations of the last clearance check (n) as markers** | on (shown only when there are any) | The violations of the last clearance check as markers. |
| **Show the export's sheets over the profile and the plan** | off | The [sheet preview](drawings.md#sheet-preview) over the views; nothing computed differently. |
| **Isoclearance lines of Checks › Vegetation: n on the plan** / **Leave them out** | shown after a vegetation run that computed them | The isoclearance lines on the plan (layer `OHL_ISOCLEARANCE`), or not ([Vegetation](vegetation.md)). |

### Name, folder, Export

| Setting | Default | What it changes |
|---|---|---|
| **Name** | empty: *the route's name* | The name of the files in place of the route's. Several routes at once: each route's id follows the name. **×** clears it. Kept in the project. |
| **Folder** | none | **Choose…** the folder written into; always in sight above **Export**. The plan windows write here too when they have none of their own. |
| **Export** | — | At the bottom of the window, always in sight: the settings above it scroll (since 2026-12-31). Writes the files in the background with a progress window; the window stays open for the next export. What went wrong is written above it. 30 minutes per route at most (exit clause). |

## The Sheet preview window

![The Sheet preview window: its user guide button, the route, Sheet 1 of 2 with ◀ ▶, the sheet's size (420 × 297 mm) and the sheet as the export draws it: the plan, the profile with T1 to T3 and the title line](../images/plans/sheet-preview-window.png)

*Sheet 1 of the example line, A3 at 1:2000 / 1:200 (the Profile sheets
window open beside it).*

![The Sheet preview window showing page 0, the title page with its drawing list, its pages list open with Page 0: title page and drawing list, Page 0.1: notes, Sheet 1 of 2, Sheet 2 of 2 and Page A1: appendix](../images/plans/sheet-preview-pages.png)

*A set with a title page, notes and an appendix: page 0 shown, the pages
list open.*

**Preview sheet** (in the ticks above) opens it: **one sheet drawn by
the export itself** with the window's settings, as a picture, with the
export's warnings for it. Nothing is written. It opens beside the Profile
sheets window; where the screen has too little room for both, over the edge
of it.

| Control | What it does |
|---|---|
| **Sheet preview: user guide ↗** | Opens this section. |
| **Route** (when the drawing has more than one route) | The route whose sheet is shown; choosing one shows its sheet 1. |
| **◀**, **Sheet n of N**, **▶** | The sheet before or after (greyed at the ends); the number is also the window's **sheet** n. With [title, notes and appendix pages](#title-notes-and-appendix-pages) ◀ ▶ step through every page of the set in order — `0`, `0.1` …, the sheets, `A1` … |
| the pages list (in place of **Sheet n of N** when the set has [title, notes or appendix pages](#title-notes-and-appendix-pages)) | Every page of the set in order, *Page 0: title page and drawing list*, *Page 0.1: notes*, *Sheet 1 of N* …, *Page A1: appendix*; choosing one shows it as the export draws it. The annotation tools act on the plan and profile sheets only. |
| *updating…* | Shown while the sheet is being drawn: in the background, the windows usable meanwhile; a new route or sheet at once, other settings once they have stayed unchanged for half a second (typing a value draws once, not at every key). |
| the size line | The sheet's paper in mm, as the export draws it. |
| the warnings | The export's warnings for this route, under [headings that open](desktop-app.md#the-notes-of-a-result) (since 2026-12-29) (a sheet running on, a span longer than the sheet, a stepped datum, structure tops cut, elevations overlapping), in a box that scrolls. |
| **Use 1:N** (since 2026-12-31) | Under the warnings when the sheet's profile does not fit its panel in height (structure tops cut, the datum stepped): sets **Scale › vertical 1:** to N, the first of the usual scales (1:50, 100, 200, 250, 500, 1000, 2000, 2500, 5000, 10 000) after the one set at which **every sheet of this route** has its whole profile. A click changes the window's scale and nothing else: the template stays as it is. Not shown where none of them fits. |
| **Annotate** (?) and its tools | Lines, arrows, clouds, dimensions and texts drawn by hand on the sheet: [Annotations on a sheet](#annotations-on-a-sheet); tables placed on it (**Table**): [Tables on a sheet](#tables-on-a-sheet); windows of the true plan at a larger scale (**Detail**): [Plan detail insets](#plan-detail-insets). |
| the sheet | The page at the window's width; scroll to see the rest. The annotation tools act on it. |

Closing the window unticks **Preview sheet**. The sheets over the
profile and the plan (all of them, as bands and match lines) are the
other preview: [Sheet preview](drawings.md#sheet-preview).

## The true plan

![A sheet of the example line from station 300 over the 10° bend at T3, A3 at 1:2000: above, the true plan turned along the sheet's chord, the axis bending at T3, the stations ticked on it, a north arrow at the top right and the note on the bend over the plan's right end; below, the profile](../images/plans/sheet-true-plan.png)

*The example line's main route from station 300 to T4, A3 at 1:2000 /
1:200, **Plan** at *true plan*: the sheet holds the 10° bend at T3.*

![The Profile sheets window with the Plan list open over the settings grid: as the template (straightened), straightened along the route, true plan (turned, not straightened)](../images/plans/profile-sheets-plan-view.png)

*The **Plan** row of the settings grid, its list open.*

The straightened plan stands every station right above its place in the
profile, so the two are read together, but it is not the ground as it
lies: at a bend the outside is stretched and the inside shown twice. The
**true plan** draws the ground as it lies, at the horizontal scale both
ways, turned for each sheet:

1. **Each sheet's stretch is turned along its chord** — the straight line
   from the axis at the sheet's first station to the axis at its last —
   so the stretch runs left to right on the paper. The chord's middle
   stands at the panel's middle; across, the stretch's axis is centred
   in the panel (a bend's bulge shared out to both sides).
2. **Everything the plan holds stands where it is**: the axis, the
   corridor's edges, the structures, wires, isoclearance lines, side
   lines, markers, LiDAR points, and the project's drawings and
   orthophotos under them — turned, not warped (a right angle stays one).
3. **To read plan and profile together**: the axis has a tick at each of
   the profile's grid stations, with its station written under it; the
   structures have their names as in the straightened plan; a match line
   crosses the axis at the sheet's first and last station.
4. **A north arrow** at the plan's top right on every sheet (also when
   the template's `[north_arrow] place` is `"off"`: a turned plan is not
   read without it).
5. **On a bend**, a station does not stand above its place in the
   profile: the sheet says, over the plan's right end, by how much at most
   (*True plan: on this bend a station stands up to 0.6 mm (1 m) apart in
   plan and profile; read the stations at the ticks on the axis* on the
   sheet above: one bend of 10°). On a
   straight sheet nothing is said: there the two line up.
6. **What leaves the panel is cut at its edge and said** (the preview's
   and the export's warnings): a structure of the sheet's stretch, or a
   wire with a point of it, outside the panel — *the true plan cuts 1
   structure of the sheet's stretch at its panel's edge: T4 — a taller
   plan panel …*. A wider **Line width**, the template's `[layout]
   plan_height` or a smaller scale shows them.

What stays as it is: the profile, the bands, the sheets' breaks and
paper (the same sheets as straightened), the key map. What changes:

- **Plan across** sets only the panel's height: the true plan is at the
  horizontal scale both ways (said in the warnings when it differs).
- The structures' **elevations** on the plan are left out of the true
  plan (they stand along the straightened axis) and said; in their own
  strip above the profile (`order = ["profile", "plan", "bands"]`,
  elevations above the line) they are drawn as before.
- The corridor does not limit the backgrounds to a band: the drawings
  and the orthophoto fill the panel (the drawings within the reach they
  are read in, three times the line width).
- **Annotations** in the plan are kept by station and offset as before
  and drawn where that point is on the ground: one placed on a true
  plan stays at its place when the plan is straightened again; a
  dimension in it measures on the ground.

Every writer draws it as the preview shows it (SVG, PDF, PNG, DXF R12
and R2010); DXF R12 has no images, so the orthophoto is left out of it
as under the straightened plan. In the template: `[layout] plan_view =
"true"` ([Sheet templates](sheet-templates.md#the-panels)); on the command
line `--plan-view true`. How it is made:
[The true plan](../theory/drawings.md#the-true-plan-turned-along-each-sheet).

### The time the true plan takes

The example line's whole set (both routes, three sheets, A3 at 1:2000,
PDF, SVG, DXF and PNG, `ohl drawing`, release build, three runs each,
alternating) took 0.628–0.631 s straightened and 0.667–0.671 s as the
true plan: +0.04 s, the station texts on the axis drawn into the PNG
(without PNG both 0.130–0.136 s). The files: 2.565 MB against 2.558 MB
(+0.3 %). Turning costs nothing to speak of; the sheets' breaks and paper
are the same.

## Annotations on a sheet

*Built, in active development (not approved yet).* **Lines, arrows,
clouds, dimensions, texts and leaders drawn by hand on the sheets** — a remark
for the builder, a cloud round what changed, a height marked — kept with
the project and drawn on every output of the sheets (PDF, SVG, DXF, PNG)
exactly as in the preview, without a CAD program afterwards. They are
placed on the [Sheet preview window](#the-sheet-preview-window)'s sheet:
the Profile and Plan pages take no tool.

![The Sheet preview window with annotations: an arrow with its text and a dimension of 8.00 m in the profile, a cloud in the plan, the text Issued for review on the paper, the arrow selected with Edit and Delete above the sheet, and the Add a text window open](../images/plans/sheet-annotations.png)

*Sheet 1 of the example line with an arrow, a dimension, a cloud and a
text; the arrow selected, the Text tool's window open.*

### How to use them

1. **Plans & sheets › Profile sheets…**, tick **Preview sheet**: the
   Sheet preview window opens on a sheet (◀ ▶ for the others).
2. In the row **Annotate**, click a tool:

   | Tool | Clicks | Then |
   |---|---|---|
   | **Select** | click an annotation; drag it; double-click it | selected (outlined, said above the sheet with **Edit…** and **Delete**); moved where it is dropped; its window to edit it |
   | **Text** | where the text starts | its window: the text and its size, **Add the text** |
   | **Leader** | the point it shows (in the plan or the profile), then where its text goes (on the paper) | its window: the text and its size, **Add the leader** ([below](#leaders)) |
   | **Arrow** | its tail (where its text goes), then its head | its window: the text at its tail (may be empty), **Add the arrow** |
   | **Line** | its two ends | added at once |
   | **Dimension** | its two ends | its window: the text in place of the length (empty: the length), **Add the dimension** |
   | **Cloud** | two opposite corners | added at once: a cloud round that rectangle |

3. The sheet is drawn again with it (*updating…*), as the export draws
   it.

**Escape** takes back a first point placed, else the selection; in a
window, it cancels. **Delete** (or Backspace) deletes the annotation
selected. Every addition, move, change and deletion is **one undo
step** (Edit › Undo) and is shared with everyone on the project's
server like any edit.

### Where an annotation stays

Where the **first click** falls decides what the annotation is tied to;
its other point is taken in the same place:

| First click | Kept as | Drawn |
|---|---|---|
| in the **plan** panel | its station along the route and its offset from the axis (m) | on every sheet whose plan shows that stretch, cut at the panel's edges (a line across a match line: its part on each sheet) |
| in the **profile** panel | its station along the route and its height (m) | on every sheet whose profile shows that stretch, at that height (a stepped datum: in its part's range), cut at the panel's edges |
| **elsewhere on the paper** (the frame, the margin, the title block) | its place on the paper (mm from the top left corner) and the station of the sheet's middle | on the one sheet holding that station |

So an annotation stays on "its" sheet when the sheet set is made again
with **other stations, another paper or other scales**: in the plan and
the profile it moves with the route's drawing; on the paper it goes to
the sheet that now holds its station, at the same place on the paper
(a smaller paper may leave it outside: the sheet's warnings say *… runs
partly / lies wholly outside the paper*; move it on the Sheet preview). An annotation
**no sheet shows** — outside the stations drawn, or in the plan with
**the profile alone** — is not lost: the export and the preview say
*n annotations on no sheet* with their names. Deleting the route's
alignment deletes its annotations in the same undo step.

### Leaders

*Built, in active development (not approved yet).* A **leader** is a
text on the paper with a line and an arrow head to a point of the plan
or the profile — the usual remark on a sheet ("road crossing", "access
gate"): the text stays where there is room, the head on what it names.

![The Sheet preview window with two leaders: Road crossing, required 7.0 m, its line to a point of the profile, and Access gate, its line to a point of the plan; the first selected, and the Add a leader window open for a third](../images/plans/sheet-leaders.png)

*Sheet 1 of the example line with a leader to the profile and one to the
plan; the first selected, the Leader tool's window open for a third.*

- **Placing**: the **Leader** tool, then a click on **the point it
  shows** in the plan or the profile (a click on the paper first is
  refused and said), then a click **where its text goes** — anywhere on
  the paper, the panels too — then its text in the window (required).
- **Which sheet**: the leader is drawn on the one sheet holding its
  point's station. Its text keeps its place on the paper (mm from the top
  left corner); when the set is made again with other stations or
  scales, the leader goes with its point to the sheet now holding it,
  its text at the same place on that paper (its line may then run
  longer or cross the sheet: move the text). A leader to the plan on
  sheets with **the profile alone** is on no sheet, said as the other
  annotations.
- **Its line** leaves the text's side facing the point (the right side
  when the point lies right of the text's middle, else the left), level
  with the middle of its first line, 1 mm from the text, and is not cut
  at the panels' edges.
- **Moving** (Select): pressed on **its text**, the text alone moves and
  its line follows; pressed on **its head**, the point alone moves (in
  its plan or profile; dragged onto the next sheet's stretch, the
  leader goes to that sheet); pressed on **its line**, both move.
  **Edit…** changes the text and size.

### The window (Text, Leader, Arrow, Dimension; Edit…)

| Field | What it does |
|---|---|
| **Text** | A text's or a leader's text (required; a line break starts a new line); an arrow's text at its tail; a dimension's text in place of the length. |
| **Size (mm)** | The text's height on paper, 1 to 20 mm, 2.5 by default. |
| **Delete** (editing) | Takes it off the sheets (Undo brings it back). |
| **Add the text** / **Add the leader** / **Add the arrow** / **Add the dimension** / **Apply** | Keeps it (greyed for a text or a leader without text). Enter starts a new line of the text, so the action is clicked. |
| **Cancel** | Closes the window; nothing changes (also Escape). |

### What a dimension writes

Without a text of its own, a dimension writes what its two ends span:

- **in the plan**: the distance between them in the plan as drawn —
  straightened along the route, so on a curved route it is the distance
  along and across the axis, not the true distance on the ground, m to
  0.1;
- **in the profile**: the height between them (m to 0.01) when it
  stands more upright than flat on the paper, else the distance along
  the route (m to 0.1);
- **on the paper**: their distance on the paper, mm.

It is a drawn dimension, not a check: it is not on or off the safe side,
and the clearances of the line are those of
[the checks](vertical-clearances.md). It is computed again from its
points whenever the sheet is drawn; points placed in the profile keep
their height when the line changes, so a dimension placed to a wire does
not follow the wire (use a measurement of
[the measuring tools](tools-measure.md) for a value that follows the
line).

### How they are drawn

On their own layer `OHL_ANNOTATION` (magenta, 0.35 mm; a template's
[`[layers.OHL_ANNOTATION]`](sheet-templates.md) changes the pen), over
everything else on the sheet, in every format the sheets are written
in. Not drawn on **one continuous drawing** nor in the model-space DXF
files (`R-plan-model.dxf`, `R-profile-model.dxf`).

### From the command line

`ohl drawing` on a **project file** (`.ohl`) draws its annotations on the
sheets as the window does; a line file (`.ohl.json`) has none. They are
placed in the desktop application only.

### Good to know

- Who: a designer or an admin adds, moves, changes and deletes any
  annotation; a viewer only their own (as the kept measurements and
  notes).
- They are kept with the branch (each branch its own), apart from
  the line itself: the line's checks and reports do not see them.
- The time they take: the example line's whole sheet set (six sheets
  in PDF, SVG, DXF and PNG) took 1.09–1.10 s with 15 annotations against
  1.07–1.08 s without (`ohl drawing` on the project, three runs each).

## Tables on a sheet

*Built, in active development (not approved yet).* **Tables placed on
the sheets as insets** — the pairs of a phase distance check, the
vegetation spans, the bill of materials or the heights of the sheet's
structures — beside the revision and stringing tables, drawn on every
output (PDF, SVG, DXF, PNG) as in the preview. A table is placed like
the [annotations](#annotations-on-a-sheet), with the **Table** tool of
the Sheet preview window, and kept with them in the project; its rows
are made **each time the sheets are drawn**, from the line as saved and
the check reports kept with it — never copied onto the sheet once and
left to go stale.

![The Sheet preview window with two tables on the sheet: the bill of materials of the sheet's structures, and a phase distance check report marked OUT OF DATE in red with what changed on the line since, its rows continued on the next sheet; the Add a table window open with its source chosen](../images/plans/sheet-tables.png)

*Sheet 1 of the example line with the bill of materials of its
structures and a saved check report (out of date: a structure was moved
after it was saved); the Table tool's window open.*

### How to place one

1. Run a check and save it in [**Checks › Performed checks**](performed-checks.md) (the check's
   window: **Save in Performed checks**) if the table is to show a
   check's results.
2. In the Sheet preview window, click **Table** in the row **Annotate**,
   then **two opposite corners** of the room the table may take — on
   the paper, wherever you click (a table is tied to the paper, not to
   the plan or the profile).
3. Its window: choose the **Table** and its **Size**, then **Add the
   table**.

| Field | What it does |
|---|---|
| **Table** | Where its rows come from (below). |
| **Size (mm)** | The height of its text on paper, 1 to 20 mm (2 mm by default); each row is 1.7 times as high. |
| **Add the table** / **Apply** | Keeps it. |
| **Delete** (editing) | Takes it off the sheets (Undo brings it back). |
| **Cancel** | Closes the window; nothing changes (also Escape). |

**Select** picks it (a click inside it), **drags it** to move it, and
**drags one of its four corners** (the small squares on the selection)
to make it larger or smaller; a double-click or **Edit…** opens its
window to choose another table or size. Each change is one undo step,
shared like any edit.

### The tables offered

| Table | Its rows | On which sheets |
|---|---|---|
| **Bill of materials of the sheet's structures** | per structure type (and extension), per insulator assembly and per piece of [equipment](bom-and-cost.md#equipment) of the structures the sheet holds: the count and which structures; alike rows added up | on **every sheet** of the route, each with its own structures |
| **Bill of parts of the sheet's structures** (built 2026-12-13, in active development, not approved yet) | per part of the structures the sheet holds, from the project's [parts library](bom-and-cost.md#parts) (their types, extensions and insulator assemblies opened down to parts): the quantity in its unit and which structures; alike rows added up; how many notes on what the library does not give, under its title; no parts library: said instead of the table | on every sheet, each with its own |
| **Heights of the sheet's structures** | per structure the sheet holds: its type, the ground under it, its top and its height above the ground (as the [Structure heights report](reports.md#structure-heights) computes them, with the equipment on it, named where it is the highest part, and a pole's top; without a ground surface above its base, said in the title) | on every sheet, each with its own |
| **Check report "name"** — one per report saved on the branch | the report's rows over the whole line, in the columns of the check's own results table ([below](#a-check-reports-columns)); a plugin's check the first eight plain fields (by name) of the longest list in its results, else its result in one line. The title says the check, the report's name, its status, date and author | on the sheet it was placed on, **continued on the next sheets** |

A structure on a match line is counted on the sheet it starts (the
route's last one on the last sheet), so the bills of all the sheets add
up to the line's structures and insulator assemblies. Wire lengths,
hardware and spans are per section, not per structure: they are in the
line's [bill of materials](bom-and-cost.md), not on a sheet.

### A check report's columns

*Built, in active development (not approved yet).* Each built-in check's
table on a sheet takes the columns of the results table in its own window,
as saved with the report; rows **in bold** are those below what is required
or at or above a limit:

| Check | Rows | Columns | Bold |
|---|---|---|---|
| Distance between conductors, unequal wind | the pairs below z or near it, worst first | case, spans, conductors, distance (m), z (m), conductor below z (m) | a conductor below z |
| Vegetation | the spans | section, span, required (m), grow-in, fall-in, nearest (m) | — |
| Ice shedding | the pairs, smallest margin first | span, other wire (each *section span n*, counted from 1), case, jump (m), before (m), after (m), required (m) | after the jump below the required clearance |
| Safety volume | the volumes | volume, circuit, voltage (kV), distance (m), volume (m³) | — |
| Magnetic field | the profiles | span, station (m), along the line (m), max (µT), at (m), margin (µT) to the limit, limit line (m) — from … to, or *below the limit* | over the limit |
| Electric field | the profiles | span, station (m), max (kV/m), at (m), margin (kV/m) to the limit | over the limit |

Left out on a sheet, kept in the window: the rule's number and where along
the span (ice shedding), the meshes' own figures (safety volume), the points
of each profile (the fields). A **plugin's check** keeps the generic columns:
a plugin giving its own table with its results would change the plugin
interface, an open question in the [roadmap](https://github.com/Gay-Lussac/OpenOHL/blob/main/ROADMAP.md).

### Out of date, not available, too long — always said

- **OUT OF DATE** (red, under the title): a check report saved before
  the line changed — the line's state when it was saved (its objects'
  fingerprints) against the line now — with what changed (*changed
  since: 1 structure changed*). Run the check again and save it under
  the same name: the table follows at once.
- **NOT AVAILABLE** (red): a report deleted or renamed, a branch
  without it, a line file (reports are kept in a project) — with why.
- **How many notes of the check warn** (red, under the title, since
  2026-12-27): a saved check report's notes that say NOT ON THE SAFE SIDE or
  NOT CHECKED are counted there (*2 notes of the check say NOT ON THE SAFE
  SIDE: read them in its report*). The notes themselves are in the report.
- **NOT ALL COUNTED** (red, under the title of the bill of parts, since
  2026-12-27): how many notes the whole line has on what the parts library
  does not give (a structure type, an insulator assembly or a part not in
  it). Their parts are missing from the table. The notes are written out in
  the [bill of parts](bom-and-cost.md#parts) and under the table in the
  [appendix](#title-notes-and-appendix-pages).
- **NOT ON THE SAFE SIDE**, **NOT CHECKED**, **NOT ALL CHECKED** in a cell
  or in what a table says about itself: red, with a bar at the left, so
  that a sheet printed in black and white says it too (since 2026-12-27).
  A DXF has the texts in red without the bar.
- **Too many rows**: rows that do not fit a report's table **continue
  in the same place on the next sheet** (*continued on sheet 2*; the
  next sheet's table titled *(continued)*); on the route's last sheet,
  and for the tables of the sheet's structures, the rest is cut: *… 12
  more rows left out: make the table taller*.

Each of these is in the sheet's warnings too (the preview, the export's
report, `ohl drawing`'s output), never only on paper.

### How they are drawn

As the revision and stringing tables: framed down to the last row
written (the rectangle placed is the room it may take), a bold title and
heading, numbers right-aligned, the columns as wide as their widest text
(the same on every continued sheet) scaled to the room; a text still too
wide is made smaller, then shortened with "…". On their own layer
`OHL_TABLES` (black, 0.25 mm; a template's
[`[layers.OHL_TABLES]`](sheet-templates.md) changes the pen), in the
template's text colour; the warnings in red. **On a white ground**: a
white rectangle as large as its frame lies under it, so the plan's grid,
the wires or the orthophoto under a table do not show through (SVG, PDF,
PNG, the preview, DXF R2010 as a solid hatch). DXF R12 cannot fill:
there the ground is left out and said (the file's comments, the export's
warning "the white ground of tables and detail insets left out"), and the drawing under a
table shows through it — place it on free paper for an R12 file, or
choose **DXF version** R2010. (The ground is the same in the appendix
pages, white on white.)

### From the command line

`ohl drawing` on a project file draws its tables with the project's
reports and the line read; it prints how long reading their sources
took (*tables on the sheets: 2 sources read (284µs)*), and the sheets'
warnings say what is out of date or not available.

### The time they take

The example line's whole sheet set (six sheets, A3 at 1:1000, PDF, SVG,
DXF and PNG; `ohl drawing` on the project, three runs each) took
1.07–1.08 s without tables and 1.22 s with two — the bill of the
sheet's structures on every sheet and a report of 60 rows continued
over the main route's four sheets. The difference is the PNG's text:
without PNG both took 0.12–0.13 s. Reading the two sources took 0.3 ms.
The Sheet preview draws a sheet the same way (its image), so a sheet
with a long table takes a few hundredths of a second longer to show.

## Plan detail insets

*Built, in active development (not approved yet).* **A window of the
true plan at a larger scale**, placed on a sheet — a structure's
footprint and its wires at 1:500, a crossing at 1:250 — with its frame,
title, scale and north arrow, and a mark on the sheet's plan where it
lies. It is placed like the [tables](#tables-on-a-sheet), with the
**Detail** tool of the Sheet preview window, and kept with the
project's annotations (one command, one undo step, shared like any
edit); what it shows is drawn **each time the sheets are drawn**, from
the line as it is — never a picture kept once.

![A sheet of the example line from station 300, A3 at 1:2000, the true plan above with two dashed marks, A round T3 and B over a clearance marker between T2 and T3; below, over the profile, Detail B: the point picked at 1:250 north up, showing the wires and the marker, and Detail A: structure T3 at 1:500 turned as the sheet, showing T3, the axis bending at it with its station ticks and the wires; each with its north arrow and scale bar](../images/plans/sheet-detail-insets.png)

*The example line's main route from station 300, A3 at 1:2000, true
plan: Detail A at T3 (1:500, turned as the sheet) and Detail B at a
point between T2 and T3 (1:250, north up), each marked on the plan.*

![The Sheet preview window with Detail A at T2 selected (its ring on the plan) and Detail B on the sheet, and the Add a detail on the sheets window open: Shows structure T3, Scale 1:500 with the scales offered, Label, Turned as the sheet or north up, Size](../images/plans/sheet-detail-window.png)

*The Sheet preview with two insets on sheet 1; the **Detail** tool's
window open for a third, at T3.*

### How to place one

1. In the Sheet preview window, click **Detail** in the row
   **Annotate**.
2. Click **the place it shows in the sheet's plan**: on a structure
   (within 3 mm of it on the paper) it shows that structure; elsewhere
   the point clicked (a crossing, a road, a gate). A click outside the
   plan is refused (*a detail starts at the place it shows: click in the
   sheet's plan*).
3. Click **two opposite corners of its box** on the paper — anywhere on
   the sheet, over the profile too: the box has a white ground.
4. Its window: choose what it **Shows**, its **Scale**, **Label** and
   how it is **Turned**, then **Add the detail**.

| Field | What it does |
|---|---|
| **Shows** | A structure of the route (the inset follows it: drawn where it stands now, on the sheet holding it; NOT AVAILABLE on the sheet if it is deleted or renamed), or *the point picked* (kept by its station and offset). |
| **Scale 1:** | The inset's own scale, 1:500 by default; any from 1:10 to 1:10 000, or one of the scales offered (1:100, 1:200, 1:250, 1:500, 1:1000, 1:2000). A smaller number shows less ground, larger. |
| **Label** | Written in its title (*Detail A*) and beside its mark on the plan; may be left empty (*Detail*). |
| **Turned** | **as the sheet** (the default): turned as the sheet's true plan, the sheet's chord along the paper — whether the sheet's own plan is straightened or true — so what lies right of the line on the sheet lies right of it in the inset. **north up**: north at the top. A north arrow is drawn either way. |
| **Size (mm)** | The height of its title, 1 to 20 mm (2.5 mm by default); the title row is 1.7 times as high. |
| **Add the detail** / **Apply** | Keeps it. |
| **Delete** (editing) | Takes it off the sheets (Undo brings it back). |
| **Cancel** | Closes the window; nothing changes (also Escape). |

**Select** picks it (a click in its box or on its place in the plan:
a ring marks the place), **drags its box** to move it (its place stays),
**drags a corner** to make it larger or smaller, and — for *the point
picked* — **drags the ring** to move the place (one showing a
structure follows the structure: choose *the point picked* in its
window first). A double-click or **Edit…** opens its window; **Delete**
(or the Delete key) deletes it. Each change is one undo step. Escape
takes back the place or the first corner while placing.

**Why "as the sheet" by default**: the inset then reads like the plan
above it — the line runs along the paper the same way, the same side
right of it — and stays the same when the plan view is changed between
straightened and true. North up suits a detail to be matched with a map;
the north arrow is there in both.

### What it draws

- **The window**: the true plan around its place at its own scale,
  through the same mapping as the [true plan](#the-true-plan) — the
  project's drawings and orthophotos under it, the axis with its station
  ticks, the corridor's edges, side lines, isoclearance lines, wires,
  structures (their members or symbol) with their names, markers, LiDAR
  points. What leaves the window is **cut at its frame**: an inset is a
  window, nothing is said about that.
- **Its frame and title row**: the title (*Detail A: structure T3*,
  *Detail B: the point picked*) and the scale (*1:500*) at the right; a
  **north arrow** at the window's top right and a **scale bar** at its
  bottom left, drawn over the window as on the sheet's plan.
- **A white ground** as large as its box: the sheet under it does not
  show through (SVG, PDF, PNG, the preview, DXF R2010). DXF R12 cannot
  fill: there the ground is left out and said, as under the
  [tables](#tables-on-a-sheet).
- **Its mark on the sheet's plan**: the window's outline where it lies,
  dashed, with the inset's label — a rectangle on a true plan; on a
  straightened plan the outline taken onto it by station and offset
  (bent where the route bends). A place outside the plan panel is said;
  a sheet drawing the profile alone draws the inset without a mark and
  says so.
- On the layer `OHL_DETAIL` (black, 0.35 mm; the template's
  [`[layers.OHL_DETAIL]`](sheet-templates.md) changes the pen) for the
  frame, title, scale, north arrow, ground and mark; what the window
  shows keeps its own layers (`OHL_WIRES`, `OHL_STRUCTURES` …), so a CAD
  program shows and hides it with the plan's.

### Never stale, never empty without a word

The inset keeps what it shows (a structure's id, or the station and
offset of the point), its scale, label and turn — never a picture. A
structure moved is drawn where it stands now, on the sheet holding it
now. **NOT AVAILABLE** (red, in its box) with why, and in the sheet's
warnings (the preview, the export, `ohl drawing`): a structure deleted
or renamed (*structure T9 is not on this route's sheets (deleted,
renamed or moved away)*), a text that does not read, a box too small
for a window (at least 10 mm each way under its title). A point the
route no longer reaches is on no sheet and said, as every annotation no
sheet shows. Deleting a structure does not delete the insets showing it:
they say NOT AVAILABLE until another place is chosen (**Edit…**) or they
are deleted.

### From the command line

`ohl drawing` on a project file draws its detail insets with the other
annotations; their warnings are in its output.

### The time they take

The example line's sheet set (main route from station 300 to 1260, two
sheets, A3 at 1:2000, true plan, PDF, SVG, DXF and PNG; `ohl drawing` on
the project, release-optimised build, three runs each, alternating) took
0.494–0.500 s without insets and 0.702–0.703 s with two (A at T3, 1:500;
B at a point, 1:250): about 0.1 s more per inset, nearly all of it in
the PNG (its window drawn into pixels); without the PNG 0.121 s against
0.124–0.125 s. The files: 1.908 MB against 2.196 MB (+15 %: the SVG
418 → 625 kB, as each inset holds the wires and texts of its window
again; the PDF 49.5 → 54.5 kB, the DXF 935 → 981 kB, the PNG 505 →
536 kB). The Sheet preview draws a sheet the same way (its image), so a
sheet with an inset takes about a tenth of a second longer to show.

## Material lists over the structures

*Built, in active development (not approved yet).* **A material list per
structure** in its text block: over each structure's name and station in the
profile, what the [bill of materials](bom-and-cost.md) counts for it —
its type and extension, and its insulator assemblies, counted. The template
turns them on and chooses what they list
([`[structure_materials]`](sheet-templates.md#material-lists-over-the-structures)):

| Form | Lists |
|---|---|
| `short` (default) | the type and extension (`DA 400 +3`), each assembly counted (`3 × I-123`) |
| `full` | as short, each assembly with the wire points it holds (`3 × I-123: L1 L2 L3`) |
| `parts` | the type and extension, then the structure's parts from the project's [parts library](bom-and-cost.md#parts), each counted in its unit (`4 pcs EX-EARTH-ROD`); what the library does not give (its type, an extension or an insulator assembly not listed, a part not in it) said under them and in the warnings; no parts library: *parts not known* and why (built 2026-12-13, in active development, not approved yet) |

![Part of sheet 1 of the example line with the material lists on: over each structure's name and station, its type and its insulator assemblies counted](../images/plans/sheet-material-lists.png)

*Part of sheet 1 of the example line with `[structure_materials] show = true`
(short form).*

- **From the line as saved**, each time the sheets are drawn (the preview, the
  export, `ohl drawing` — a line file too): what the bill counts, structure by
  structure. Wire lengths, hardware and spans are counted per section, not per
  structure: they are not in the lists (the line's bill has them).
- **Never an empty list printed silently**: a structure without a type says
  *type not known*; a section point whose wire point the structure does not have
  says *set n: no wire point, strings not counted*; a structure drawn that is not
  on the line drawn says *parts not known*. Each is said in the sheet's warnings
  too (*material list of T5: …*). Template on but the lists not made: said.
- **Room**: the profile keeps room for the longest list over the tops, as for
  the names (the heights a sheet needs grow: a stepped datum or tops cut may come
  sooner, said as before). A list goes centred over its name; when it would lie
  over a neighbour's list or name, a sag label, or a line of a structure drawn
  in the profile — its own (a top cut at the panel's top puts the name over the
  mast) or a neighbour's — beside its mast on the right, else on the left, else
  beside what is drawn of its structure at the list's height, on the right, then
  on the left; when none is clear it is drawn centred and said: *material lists
  of T3, T4 lie over another text or a structure drawn in the profile* — a
  larger horizontal scale, a smaller text (`size`) or the short form. The wires,
  the ground and the curves' labels are not avoided (the lists lie over the
  structures' tops, where those rarely are).
- Drawn on the layer `OHL_MATERIALS`, in every output, on the sheets and on one
  continuous drawing; not for the other versions of the line drawn.
- The time they take: see [below](#the-time-material-lists-take).

### The time material lists take

Measured on the example line (`synthetic-line-typed.ohl.json`, A3 at 1:1000,
PDF, SVG, DXF and PNG, 7 sheets, `ohl drawing`, release build, three runs each
after a first one): the whole sheet set 1.12 s with the built-in template,
1.13 s with `[structure_materials] show = true` (+0.01 s).

## Title, notes and appendix pages

*Built, in active development (not approved yet).* A set of sheets may
have pages besides its plan and profile sheets, each on the paper of the
set's first sheet, in the template's frame and title block:

![The title page of the example line's set: the title lines in large type, then the drawing list with every page of the set — the title page, the notes, four plan and profile sheets in two station ranges, the appendix — and the title block saying sheet 0](../images/plans/sheet-title-page.png)

*The title page of a set over two station ranges (the example line, A3).*

- **The title page** (sheet `0`): the template's title lines in large
  type (the project, the line, the route's heading, the titles; a line
  whose value is not given is left out, a line the same as one before
  written once), then the **drawing list**: every page of the set in
  order — its number, what it holds, a sheet's stations and the
  structures at its ends ("– T2": the sheet starts between two structures
  and ends at T2), with several station ranges each sheet's range, its
  paper. A list too long for the page goes on over pages `0.1`, `0.2` …,
  listed too.
- **Notes pages** (`0.1` … after the list's own pages): the template's
  standard notes, then the project's, a paragraph each (an empty line
  parts them), under the heading *Notes*, continued over as many pages as
  they need. Without a title page the notes start at `0.1`.
- **The appendix** (`A1`, `A2` … after the last sheet): the tables ticked,
  in the order ticked, each whole and continued over as many pages as it
  needs ("continued on sheet A2"). Offered: the **bill of materials of the
  line in full** (the structures by type, the insulator assemblies, the
  wires' cut lengths by cable and role, every subconductor, the
  [equipment](bom-and-cost.md#equipment) on the structures, the spans — as
  Lines › Bill of materials counts them without a cost file; the
  hardware, counted only with a cost file, is said as left out), the
  **bill of materials of the structures** and **their heights** (over
  every structure the set's sheets hold) and every **check report** saved
  on the branch (its window's columns, as on a sheet:
  [Tables on a sheet](#tables-on-a-sheet)).

The plan and profile sheets keep their numbers (1 …); in the title block
`{sheet}` is the page's number, `{sheets}` the count of plan and profile
sheets.

**Never stale silently.** An appendix table from a report saved before the
line changed says **OUT OF DATE** and why on every page it is on, and in
the export's warnings; a table that cannot be made (a report gone) says
**NOT AVAILABLE** and why, in the same places. A table's own note (what
was estimated or left out) is written under its title on every page.

**Where they are set.** In the Profile sheets window, the folded section
**Title, notes and appendix pages (n)** (n: the kinds of pages and tables
chosen):

![The folded section Title, notes and appendix pages open: the title page ticked, two paragraphs of notes, the bill of materials of the line in full and the heights of the structures ticked for the appendix](../images/plans/profile-sheets-set-pages.png)

*The section open: the title page on, two notes, two appendix tables.*

| Setting | Unit / default | What it does |
|---|---|---|
| **a title page with the drawing list** | the template's `[set_pages] title_page` (off in the built-in) | Sheet 0 with the drawing list. Kept with the project only when it differs from the template's |
| **Notes** | text; empty | The project's notes, after the template's standard notes; paragraphs parted by an empty line |
| **Appendix** ticks | none | The tables of the appendix, in the order ticked. A table chosen that is no longer offered is said under the ticks (**×** removes it); the export writes it as NOT AVAILABLE |

**Kept where.** The house style — whether a set has a title page, the
title lines, the standard notes, the text sizes — is the template's
(`[set_pages]`, [Sheet templates](sheet-templates.md#title-notes-and-appendix-pages)):
the same for every project drawn with it. The project's own notes, its
appendix and a title page switched on or off for this project are kept
with the sheet's values (`[pages]` in a `--fields` file, the branch's drawing settings in the app), as the title block's values are.
Old templates and projects have none: no extra pages, drawn as before.

**Files.** The PDF holds every page in order (title, notes, sheets,
appendix); SVG, PNG and DXF write a file per page, numbered
`R-sheet-00`, `R-sheet-00.1` …, `R-sheet-01` …, `R-sheet-A1` …. The
**Sheet preview** lists them before and after the sheets and shows each
as the export draws it ([The Sheet preview window](#the-sheet-preview-window));
one continuous drawing has none.

**From the command line.** `ohl drawing … --fields values.toml` with

```toml
[pages]
title_page = true
notes = """Heights above the datum named in the title block.

Crossings are drawn as surveyed."""
appendix = ["bill", "heights", "report:pairs"]
```

(keys: `bill`, `bom`, `parts`, `heights`, `report:NAME`).

### The time the extra pages take

Measured on the example line (`synthetic-line-typed.ohl.json`, both
routes, A3 at 1:1000, PDF, SVG, DXF and PNG, `ohl drawing`, optimised
build, three runs each after a first one): the whole set 1.13 s without
extra pages, 1.49 s with a title page, a notes page and an appendix page
per route (the bill of the line in full and the heights; +0.35 s, of
which reading the two tables 5 ms: the rest is writing six more pages in
four formats, about as long as a sheet takes). The pages need no solve of
their own; the bill of the line in full solves each section once in still
air. The app's export runs in the background with its progress bar, as
before.

## What the DXF version costs

The example line's whole set in DXF alone (both routes, six sheets and
four model-space files, A3 at 1:1000, `ohl drawing`, release build, three
runs each, alternating) took 0.117–0.118 s in R12 and 0.117–0.118 s in
R2010: the same. The R2010 files are smaller — 1.04 MB against 1.43 MB
in all (−27 %; a sheet 69 kB against 107 kB) — because a polyline is
one entity with its points in R2010 and one entity per point in R12; the
handles, owners and tables R2010 adds weigh less than that. With PNG or
JPEG logos or the orthophoto, R2010 writes each image's file beside the
sheet as well (its size as it came).

## The files

For route `R` (`R-profile…` with the profile alone; a **Name** in place of
`R`):

| Format | One continuous drawing | Sheets |
|---|---|---|
| SVG, PNG, DXF | `R.svg`, `R.png`, `R.dxf` | `R-sheet-01.svg` … (with [title, notes and appendix pages](#title-notes-and-appendix-pages): `R-sheet-00`, `R-sheet-00.1` … before, `R-sheet-A1` … after) |
| PDF | `R.pdf` (one page) | `R.pdf`, a page per sheet (and per extra page, in order) |
| DXF model space | `R-plan-model.dxf` (not with the profile alone), `R-profile-model.dxf` | the same |
| DXF R2010's images | `R-image-1.png` … | `R-sheet-01-image-1.png` … (a sheet's logos and orthophoto, `.png` or `.jpg` as they came; the DXF refers to them by name) |
| CSV, XML | `R-profile.csv`, `R-profile.xml` | the same |

What each format holds: [Files](drawings.md#files).

## From the command line

`ohl drawing` solves the line as `ohl line` does and writes the same
sheets:

```bash
ohl drawing examples/synthetic-line/synthetic-line.ohl.json \
  --terrain examples/synthetic-line/synthetic-survey.csv \
  --weather examples/synthetic-line/weather-cases.ohlwc --clearance 7 \
  --route main --format pdf,dxf,csv --page A3 \
  --hscale 1:2000 --vscale 1:500 --from 0+100 --to 1+000 --out drawings
```

| In the window | Command line |
|---|---|
| Template, its values, revisions | `--sheet-template`, `--field`, `--fields`, `--revision` |
| Title page, notes, appendix | `[pages]` in the `--fields` file ([Title, notes and appendix pages](#title-notes-and-appendix-pages)) |
| Route | `--route ID` (repeatable; default every route) |
| Paper, portrait | `--page` (a size, `WIDTHxHEIGHT`, or `optimised`; none: one continuous drawing), `--orientation` |
| optimised: sizes, different sizes, same paper | `--paper-sizes`, `--mixed-sizes`, `--same-paper` |
| Scale | `--hscale`, `--vscale` |
| Line width | `--plan-width` (also `--line-width`) |
| Sheet breaks | `--break-clearance` |
| Stations, + a range | `--from`, `--to` (repeatable: the n-th `--from` with the n-th `--to`) |
| Clearance line | `--clearance`, `--rules` |
| Side profiles | `--side-offset` (repeatable) |
| Plan | `--plan-view straightened|true` |
| Plan across | `--plan-scale` |
| Logos | `--logo FILE[:WIDTH_MM]` |
| Elevations | `--elevations`, `--elevation-offset`, `--elevation-rotation`, `--elevation-scale`, `--elevation-labels`, `--elevation-stick` |
| PNG | `--dpi` |
| Formats | `--format` (default `svg`) |
| Versions of the line, roles | `--version LINE=ROLE[:LABEL]`, `--role`. A branch with library files or route releases other than those of the branch worked on is drawn with its own (said) |
| More of the template | `--corridor-width`, `--profile-lines`, `--profile-distance`, `--profile-circuits`, `--sheet-lidar-classes`, `--plan-drawings`, `--plan-orthophoto`, `--no-plan-backgrounds`, `--key-map-drawings`, `--key-map-orthophoto`, `--conductor-clearance`, `--no-bands` |
| the profile alone | `--profile-only` |
| Folder | `--out` |

Every option: [From the command line](drawings.md#from-the-command-line).
On the command line the weather cases are the template's `[cases]` (one
for the conductors, one for the earth wires, the stringing case), else
the first case given solid and the others dashed; there is no choice per
circuit as in **Weather cases per circuit**, no **Compare sizes**, no
**Name** and no preview.

## What is not there yet

- No DWG files. DXF R12 has no line weights, true colours, fills or
  images (the orthophotos and PNG/JPEG logos are left out of it, with a
  warning); DXF R2010 has them, but neither version has been opened in a
  given CAD program yet.
- No title block editor in the app: the template file is edited
  ([Sheet templates](sheet-templates.md)).
- PDF fonts are not embedded.
- The true plan has no coordinate grid; its texts (names, stations, and
  those of a detail inset) stand upright on the paper, not turned with
  the plan. A detail inset shows a structure or a point picked: the line
  holds no crossing objects yet, so a crossing is shown as a point.
- Annotations are drawn on the sheets only, not on one continuous
  drawing; a polyline of more than two points and rotated texts are not
  there yet; a leader has one point (not several heads). A plugin's
  check report shows generic columns (the first eight plain fields of
  its results); in DXF R12 a table has no white ground.
- The time the optimised paper and **Compare sizes** take is not measured
  yet.
- A title page is per route (no one title page over several routes
  exported together); a plugin's own table is not offered for the
  appendix.
- A sheet that runs on, a span longer than the sheet, a stepped datum or
  structure tops cut are drawn anyway and warned: change the scales or the
  paper (for the last two the preview offers the scale, **Use 1:N**).

Nothing on the sheets is a check: they draw the line as solved, with the
clearance line and the markers of the checks you ran. There is nothing on
or off the safe side in the drawing itself; the clearances it shows are
those of [the checks](vertical-clearances.md).
