# Terrain surfaces (TIN)

**Project › Terrain › Terrain surfaces (TIN)…** keeps the project's terrain
surfaces — TINs, *triangulated irregular networks* — by name, compressed
in the project file: it imports them from files, builds them from the
LiDAR ground classes, chooses the one that is **the ground**, shows
others in colour, and renames, exports or deletes them. Its **Terrain
surfaces (TIN): user guide ↗** opens this page. Built, in active
development (not approved yet).

![The Terrain surfaces (TIN) window on the example project: the table of surfaces with the survey imported and a surface built from the LiDAR, the last row for the ground made from the LiDAR points, then the sections Import ground data and Build from LiDAR with the class list](../images/terrain/terrain-surfaces.png)

The **active** surface is your ground: drawn, used for profiles, for
placing structures and — unless the project names a surface for the
checks — for the clearance checks. When a project with an active surface
opens, the ground is read from it (a 12.7-million-triangle surface: about
1 s) instead of being built from the LiDAR every time. How the ground is
made, and what is exact about it: [Terrain](../theory/terrain.md#the-terrain-surface-tin).

A line file (`.ohl.json`) keeps no surfaces: the window then says *open a
project (.ohl)*. A viewer sees the window read-only. With a project
joined on a server, surfaces are imported and built on the hosting
computer (the window says so).

## Available ground data

The surfaces kept in the project, one row each. Over the table:

- **Checks use:** the surface the checks use for everyone, or *each
  user's ground*;
- **Ground now:** where your ground comes from — *surface name*, the
  survey file, *made from the LiDAR points*, *shown* (another ground built
  when the model opened), or *none*. Under it, in red, *Nobody chose it on
  this computer* where that is so ([No ground is
  chosen](#no-ground-is-chosen)).

| Column | What it is | What changes when it changes |
|---|---|---|
| **ground** (radio) | The surface that is your ground. Your own choice, remembered on this computer for this project, never written to the project nor sent to a server. | The ground drawn, the profile's ground line, the heights structures are placed at, and the clearance checks' ground while **checks** names none. The new ground is read in the background and drawn at once. [Theory](../theory/terrain.md#which-surface-a-check-uses) |
| **shown** (tick and colour) | On the ground's row: the ground shown or hidden (the layer *Ground*). On another row: that surface drawn too, in its colour (the layer *Other surfaces*, in chunks with levels of detail like the ground); the colour button picks it: **OK** (or Enter) in its picker applies the colour, **Cancel** (Escape, or a click outside) keeps it — the surface is drawn again once, not at each step of the picker. Yours, like **ground**. | The drawing only. |
| **checks** (radio) | The surface the checks (clearances) use, **one for everyone** — a project setting (needs edit rights). A second click on the chosen one: none, each user's ground. | Every clearance check of every user measures to this surface; a rule may still name a surface of its own. [Theory](../theory/terrain.md#which-surface-a-check-uses) |
| **name** | The surface's name (a text field while renaming: Enter keeps it). | — |
| **points**, **triangles** | Its size. | — |
| **source** | Where it came from: the file (and format), or *LiDAR classes 2, 1 m cells, sides ≤ 50 m, near the line*. | — |
| **kept** | When it was stored, and by whom. | — |
| **Rename** | Renames it (needs edit rights; not on a joined project). | The active and shown choices follow the new name. |
| **Export…** | Writes it as LandXML (`.xml`) or OBJ (`.obj`). | — |
| **Delete** | Deletes it from the project after **Delete the surface?** — **Delete** or **Cancel**. It cannot be undone: export first to keep a copy. | Deleting the active surface: the ground is built again from the LiDAR ground classes (or none). |

**The last row, *made from the LiDAR points*,** stands there when the project
has a point cloud (since 2026-12-31; built, in active development, not
approved yet). It is the ground OHL-Design makes from the points of the ground
classes near the line at every opening. Its **ground** button chooses it on
purpose: no result says any more that no ground is chosen. Each still names it
(*Ground: LiDAR ground: lowest point per 1 m cell …*), with what such a ground
leaves out. The choice is yours, remembered on this computer. It stays when you
import or build another surface, until you choose one. It cannot be the
**checks**' ground: that is a surface kept in the project. To give everybody's
checks this ground, choose it, click **Keep the ground shown as a surface**, and
tick the surface *ground* in **checks**. The button is grey where the class
scheme has no ground class.

**While a surface is read** that is to be the ground, or that the checks use
(since 2026-12-28; built, in active development, not approved yet), what
needs the ground waits for it: **Run** is grey with *the terrain surface
"…" is still being read* beside it, and the results on the ground of before
are out of date. Where a surface chosen cannot be read, or is stopped, the
ground of before stays, under its own name; the status line says why.

**Keep the ground shown as a surface** (offered when there is a ground
but no active surface): keeps the ground built when the model opened
(from the LiDAR or a survey file) as the surface *ground*, so the next
opening reads it instead of building it again. A ground built from the
LiDAR keeps its source (*LiDAR classes 2, 1 m cells, sides ≤ 50 m, near
the line*), so the clearance results still say it was built from LiDAR
([The ground in the results](#the-ground-in-the-results)).

## Import ground data

A surface from a file. **The first surface kept becomes the ground when
no surface is**, unless you chose the ground *made from the LiDAR points*.

| Control | Default | What it does |
|---|---|---|
| **name** | empty (*its own*) | The name kept; empty: the surface's own name in the file, else the file's name. Names are never shared: a second gets *(2)*. |
| **format** | *from the extension* | The reader: *from the extension*, or one of the formats listed (built-in and those of the terrain plugins in use, File › Plugins › Plugin manager), each with its extension and origin. |
| **options** | empty (hint `max_edge=50`) | Options of the reader, `key=value` separated by commas. Survey points take **`max_edge`**: the longest triangle side in metres ([The longest side](../theory/terrain.md#the-longest-side)). Every format takes **`crs`**: the file's coordinate system (`crs=EPSG:32632`), converted into the project's (below). Survey points also take the **filter** (below): `codes_only`, `codes_out`, `area`, `z_min`, `z_max`; DXF, shapefile and KML points take `code_field`, `heights_from`, `no_height` and `zero_is_height` ([Survey points from DXF, shapefiles and KML](#survey-points-from-dxf-shapefiles-and-kml)). The hover lists them all. |
| **Import…** | — | Chooses the file and imports it in the background: its stage, progress and **Stop** under the window ([While it runs](#while-it-runs-progress-and-stop)). |

| Format | Extension | What is read |
|---|---|---|
| LandXML | `.xml` | every TIN surface of the file (`<Surface>` with `<Faces>`; points are *northing easting elevation*) |
| OBJ | `.obj` | a mesh (`v x y z`, `f a b c …`) |
| Survey points | `.csv`, `.xyz` | triangulated, breaklines kept ([Survey files](terrain.md#survey-files)); option `max_edge=50` leaves out longer triangles; **the points are kept with the surface**, with their codes ([Survey points](#survey-points)) |
| Survey points of a drawing or a GIS file | `.dxf`, `.shp`, `.kml`, `.kmz` | points triangulated and kept with the surface like a CSV survey's, codes from a layer, a column or a name ([below](#survey-points-from-dxf-shapefiles-and-kml)) |
| Terrain plugins | as they say | e.g. `plugins/examples/esri-grid` (ESRI ASCII grids, `.asc`) |

**Its coordinate system** (*built, in active development — not approved
yet*; **Decision (2026-12-08):** "It should be converted to the current
system if coordinates are detected from another system"). The file's
plan system is the option **`crs`**, else a LandXML file's
`<CoordinateSystem epsgCode="…">`, else a `.prj` file of the same name
beside it. Another than the project's is **converted** into it: the
import says from which to which and the largest shift (*converted from
EPSG:32632 — WGS 84 / UTM zone 32N to the project's EPSG:2056 — CH1903+ /
LV95, the largest shift 4575 km; heights kept — a datum shift through the two
systems' Helmert parameters …*: **NOT ON THE SAFE SIDE where the datum
needs a distortion grid**, up to about a metre — check against known
points). A system without a defined conversion is refused. Heights are
kept as they are. A file naming no system is taken in the project's
system and height datum, as it is, and the import says under the window
*name: coordinate system not given in the file — taken as the project's*
(check that the file is in the project's system and heights before using
it: [Heights](../theory/terrain.md#heights)).

**Triangles that overlap in plan** (two heights at one place: a bridge
deck over the ground, a mesh folded on itself, a triangle given twice)
are looked for at every import of a finished mesh (LandXML, OBJ, a
plugin's):

- heights within 1 cm of each other where they overlap: the surface is
  kept and the import says how many pairs and where (*3 pairs of
  triangles overlap in plan (two heights at one place; heights up to
  0.004 m apart), e.g. at 2600120.5, 1200433.0 — kept: the heights
  agree within 1 cm*);
- heights more than 1 cm apart: **refused** with the same words and the
  number of such pairs — the ground there would be taken from one of
  them. Remove the triangles above the ground and import it again.

Survey points are triangulated and never overlap. How each format is
read: [Imported surfaces](../theory/terrain.md#imported-surfaces).

**Several surfaces at one place** (**Decision (2026-12-08):** several
surfaces may be wanted; *built, in active development (not approved
yet)*). The overlap check above looks **within one surface only**. A
second surface over the same ground — an excavation, a planned road, a
bridge deck kept apart — is allowed: it is kept as a surface of its own,
named, and the import says which surfaces it overlaps in plan
(*overlaps in plan the surface(s) "survey 2026" — kept apart as a
surface of its own (each surface is checked for overlaps within itself
only); the clearance checks keep measuring to the ground chosen for
them*). Importing it changes neither your active surface nor the
surface of the checks: the checks measure to **one** surface, the one
chosen for them (*surface of the checks*, else your active surface), and
every result names it ([The ground in the results](#the-ground-in-the-results)).
To check against the other, choose it for the checks or give a rule its
own surface.

**Survey points filtered on import** (O37, *built, in active
development — not approved yet*). The options of a survey file's import
leave points out:

| Option | Example | Leaves out |
|---|---|---|
| `codes_only` | `codes_only=GND;ROAD*` | every point whose code matches none of the patterns (`*` any text, `?` one character, any case), and every point without a code |
| `codes_out` | `codes_out=TREE*;VEG` | every point whose code matches one of the patterns |
| `area` | `area=2600000 1200000 2601500 1200800` | every point outside the rectangle *x min, y min, x max, y max* (m, the project's system, after the conversion) |
| `z_min`, `z_max` | `z_min=350` | every point below or above the height (m) |

Lists are separated by `;` or spaces (the commas separate the options).
A point is counted once, for the first reason in the table's order. The
points left out are **kept in the project, filtered out**: in neither
the terrain nor the targets, turned on again in the [Survey
points](#survey-points) window like a point turned off. The import says
how many and why under the window (*6 of 25 survey points filtered out on
import (1 by their code, 5 outside the area) — kept in the project,
turned off: …*), and every check reading the survey says so again (*NOT
ON THE SAFE SIDE: … filtered out on import are in neither the terrain nor
the targets …*). A mesh format refuses the filter options.

### While it runs: progress and Stop

*Built 2026-12-14, in active development — not approved yet.* An import,
a surface built from the LiDAR (below), and a surface read (made active,
shown, or read for the checks) run in the background; under the window
each says what it does:

![The Terrain surfaces window with an import under way: the job named, its stage "reading the data", the bar at 62 %, the time so far and about 15 s left in this stage, and Stop](../images/terrain/surface-import-progress.png)

- **its stage** in words, in the order they come: *reading the file*,
  *reading the data* (the reader at work on the file's content),
  *converting the coordinates* (only when the file's system is another),
  *triangulating the points* (survey points), *checking the surface
  "name"* (indices, areas, overlaps), *storing in the project*. A surface
  built from the LiDAR: *reading the LiDAR points*, *triangulating the
  ground*, *storing in the project*. A surface read: *reading the surface
  from the project*, then *indexing the triangles* (or *triangulating the
  survey points* when it keeps them);
- **a bar of the stage** with its share done where the stage is
  measured: the file's bytes read; the bytes of a LandXML, OBJ or CSV/XYZ
  file read by its reader; the LiDAR points read when the whole cloud is
  read (near the line only, the points read so far are counted, with no
  share: how many lie near the line is known only at the end). **The
  other stages are not measured** and the bar says *this stage is not
  measured*: the readers of DXF, shapefiles, KML and **of terrain
  plugins** (they do not report how far they are; a plugin's format
  cannot be changed for it), the triangulation, the checks and storing;
- **the time so far** (the whole job) and **an estimate of the time left
  in the stage**, from the rate measured in it: *estimating…* until 2 % of
  the stage is done, *no estimate* in a stage not measured. There is no
  estimate of the whole job: the stages take very different times by
  format and size;
- **Stop**: stops the job and **keeps nothing — the project stays as it
  was**: nothing is written to the project before *storing in the
  project*. A stopped job says so under the window (*importing ground.obj: stopped
  — nothing was kept, the project is as it was*). Stop works between the
  pieces of a stage (every few thousand lines or 65 536 LiDAR points); in
  a stage not measured (a plugin's reader, the triangulation) it takes
  effect when that stage ends. From *storing in the project* on, **Stop
  is greyed**: a surface is stored whole or not at all, so the job
  finishes.

The progress costs nothing measurable (measured 2026-12-14, five runs
each way, medians): an import of a 184 MB OBJ (a 5 m grid, 6.0 million
triangles) 2.17 s with it, 2.18 s without; reading that surface back
0.48 s both ways; a surface built from a project's LiDAR 0.61 s both
ways. Of the import, reading the file took 0.02 s (from the disk cache),
reading the data 0.66 s, checking the surface 0.89 s and storing it
0.61 s.

### Survey points from DXF, shapefiles and KML

*Built, in active development — not approved yet* (O37 part 2). Survey
points drawn in a CAD drawing or kept in a GIS file are read as a survey:
**triangulated, kept with the surface with their codes**, filtered,
converted and edited exactly as a CSV survey's ([Survey
points](#survey-points)).

| Format | What is read | The code | Its system |
|---|---|---|---|
| DXF (`.dxf`, ASCII) | every `POINT` and every block insertion (`INSERT`, its insertion point) among the drawing's entities; points inside blocks are a symbol's, not read | the layer's name; `code_field=block`: the block's name (a `POINT` keeps its layer's) | the project's, unless `crs` or a `.prj` beside the file says otherwise |
| Shapefile (`.shp`, or a `.zip` holding one) | every point of the Point, PointZ, PointM, MultiPoint, MultiPointZ and MultiPointM records (a multipoint's points share its row); lines and polygons are counted, not read | the `.dbf` column `code_field` names; without it a column named `code`, `pointcode`, `point_code`, `feature` or `fcode`; else no code (ground), and the import lists the columns | its `.prj` (beside it, or in the zip) |
| KML (`.kml`), KMZ (`.kmz`) | every Placemark's Point (also inside a MultiGeometry) | the Placemark's name; `code_field=<field>`: that ExtendedData field (`<Data name>` or `<SimpleData name>`) | always WGS 84 (longitude, latitude), converted into the project's; refused when the project names no coordinate system |

![The Terrain surfaces window after a DXF of survey points imported with heights_from: the points read, those given the survey surface's height, counted under the window](../images/terrain/survey-dxf-import.png)

**Heights.** A point the file gives **no height** — a PointM or 2D point
in a shapefile, a DXF point without its *z*, a KML point on the ground
(`clampToGround`, the default) or relative to it — is **never given a
height silently**:

| Option | What it does |
|---|---|
| *(none)* | **refused**: *2 of 19 points have no height in the file — not imported (no height is made up); give heights_from=… or no_height=leave_out …* |
| `heights_from=<surface>` | each such point takes the height of that surface of the project at its place; a point outside it is refused (or left out with `no_height=leave_out`); the import says how many took it: *2 of 19 points without a height in the file took the height of the surface "survey 2025" at their place* |
| `no_height=leave_out` | such points are left out, counted (*1 of 19 points without a height left out*); not kept (there is no height to give them) |
| `zero_is_height=yes` | a height of exactly 0 counts as a height; without it a point at 0 is **without a height** (drawings and globe programs put points without heights at 0), said with the count |

A KML point has a height only with `altitudeMode` `absolute`; KML
altitudes are above mean sea level (EGM96) and are taken as heights in
the project's height system **without conversion**, said under the
window (*NOT ON THE SAFE SIDE*: see [Heights of KML
points](../theory/terrain.md#heights-of-kml-points)). The filter of the
import applies after the heights, so `z_min` and `z_max` see them. A
survey read on its own (no project, `ohl surface import` always has
one) needs every height in the file.

The import says under the window what it read: *17 points read: 16
POINT, 1 block insertions (INSERT); codes from the layer names*, *codes
from the column PTCODE*, *3 records of lines or polygons not read …*,
*4 points read (WGS 84): 3 with an absolute altitude taken as their
height, 1 on the ground …*. From the command line:

```sh
ohl surface import points.dxf --into project.ohl --user me \
    --option heights_from="survey 2025" --option code_field=block
ohl surface import poles.shp --into project.ohl --user me --option code_field=PTCODE
```

## Survey points

![The Survey points window: the surface's counts, an area drawn in the plan with the ROAD codes, the points inside listed, one point being changed](../images/terrain/survey-points.png)

**What it is for**: the survey points kept with the ground surface (a
survey file imported into the project, O28 and O37; *built, in active
development — not approved yet*): change one point, turn points off or
on, or change their code inside an area, without importing the file
again. **Project › Terrain › Survey points…**.

**Decision (2026-12-06):** "Unless it's very critical go ahead with
recommendations" — a survey imported as a surface keeps its coded points
beside the surface's mesh, sorted by the class scheme's survey codes when
the project opens ([Survey codes](lidar-points.md#survey-codes)), as a
survey file opened with the project is.

How to use it:

1. Make the surface imported from survey points the ground (**Active** in
   [Terrain surfaces (TIN)](#terrain-surfaces-tin)). The window says so
   when the ground keeps no survey points.
2. Open **Project › Terrain › Survey points…**, or draw an area in the
   **plan**: **Alt + drag** a box, **Alt + Shift + drag** a lasso (the
   window opens on it when the ground keeps survey points).
3. Choose which points (area, codes, states) and what they become, then
   **Apply to N point(s)** — or **Edit** in a row of the list, change the
   point under **One point** and **Apply to the point**.

| Field | What it does |
|---|---|
| *Surface … points — on, turned off, filtered out* | the surface and its counts |
| **Area** | *Whole survey*; *Rectangle* (x min, y min, x max, y max, m); *Drawn in the plan* (the last box or lasso drawn there with Alt + drag) |
| **Codes** | patterns separated by commas (`ROAD*, BLD?`); empty: every code |
| **Points** | *all*, those *on*, those *off or filtered* |
| **Make them** | *off*, *on*, or *of code* … (the class scheme then sorts them) |
| **Apply to N point(s)** | one change of the project: only the points it changes are counted and logged |
| the list | the first 200 points inside: number, x, y, z, code, state, **Edit** |
| **One point** | x, y, z (m), code, **on**; **Apply to the point** |
| **Close** (Escape) | closes; what was applied stays |

Good to know:

- **One undo step** per Apply (Edit › Undo, Ctrl+Z), however many points
  it changed; the change is logged with only the points it changes,
  never a copy of the survey, and every branch sees it (the
  surfaces belong to the project, as the point clouds do).
- After each change (and its undo) the **ground and the coded targets are
  made again** from the points on, and the clearance results on the
  ground are out of date (the wire clearances checked again; the other
  checks say so).
- **Points turned off or filtered out are never silently gone**: every
  check reading the survey (Wire clearances, Vertical and Radial
  clearances) says how many: *NOT ON THE SAFE SIDE: n survey point(s)
  turned off and m filtered out on import are in neither the terrain nor
  the targets — a point left out that is real ground or a real obstacle
  higher than the terrain kept would be nearer the wires than checked;
  safe when each was a wrong point (a mis-measurement, a duplicate) or
  lies away from the line*.
- The **stored mesh** of the surface (what `ohl zones`, the exports and
  the other surfaces' readers take) is the points **on**, triangulated
  with their codes unsorted: a coded object is a bump in it — higher
  ground, on the safe side for the ground clearances.
- Refused, said under the window: a point changed since (by someone
  else, or the surface imported again: undo then refuses too), fewer than
  three points left on.
- A user whose edit rights are limited to kinds, objects or an area
  cannot change survey points (they have no area of their own yet).
- Reading a surface with survey points needs this version (project file
  version 10): an older program refuses the project.

Survey points **turned off** are drawn as grey rings in the plan (with
the Ground layer) and in the profile; points **filtered out on import**
are not drawn, and the Survey points window counts them (*… 12 turned
off (grey rings in the plan and profile), 6 filtered out on import (not
drawn)*).

## Contour lines

*Built, in active development — not approved yet* (O37 part 2).
**Project › Terrain › Contour lines…** draws the contour lines of the
ground in the plan (the **Contour lines (plan)** layer, *Ground & survey*
group of the Layers list, hidden until asked for) and writes them with
their heights. **A drawing only**: no check reads them; the clearances
are measured to the surface itself.

![The Contour lines window over the plan: the synthetic project's ground every 1 m, index contours every 5 m labelled](../images/terrain/contour-lines.png)

| Control | Default | What it does |
|---|---|---|
| **Surface** | *the ground* | The ground (the surface or LiDAR ground the views and checks use), or another surface shown (*Show* in Terrain surfaces). |
| **Interval** | 1 m | A level every this many metres, at its multiples (0.05–500 m). Halving it roughly doubles the lines and the time. |
| **Index contour every** | 5th | Every n-th level drawn heavier and labelled with its height (0: none); in the files the layer `CONTOUR_INDEX` (DXF) or `INDEX` = 1 (shapefile). |
| **Show in the plan** | off | The Contour lines layer (the same tick as in the Layers list). Ticked, the lines are made in the background; the line under the settings says how many and how long they took (*the ground (surface synthetic-survey): 40 lines (9 index), 3522 points, made in 0.00 s*). |
| **Write DXF…** | — | A DXF (R12): a 3D polyline per line at its height, layers `CONTOUR` (brown) and `CONTOUR_INDEX` (dark red); closed lines closed. Enabled once the lines are made. |
| **Write shapefile…** | — | A zipped shapefile `contours`: PolyLineZ, columns `ELEV` (m) and `INDEX` (1 or 0), a `.prj` in the project's coordinate system when it is an EPSG system (else none, said). |
| **Close** | — | Closes the window (Escape too); the layer stays as ticked. |

The lines are made again only when the surface or the settings change
(a re-import, an edit of the survey points, another interval). Zoomed
out, the plan draws a thinned copy of each line (points closer than about
a pixel left out): only the drawing is coarsened; the files hold every
point. How they are found: [Contour lines](../theory/terrain.md#contour-lines).
From the command line:

```sh
ohl surface contours project.ohl "survey" contours.dxf --interval 0.5 --index 4
ohl surface contours project.ohl "survey" contours.zip   # a zipped shapefile
```

**Time** (measured, [Performance](../development/performance.md#contour-lines-o37-part-2-2026-12-12)):
a surface of a million points makes its 1 m contours in 0.05 s (0.25 m:
0.2 s) and writes them in 0.16 s (21 MB of DXF); the example project's
survey in milliseconds.

## Profile between two points

*Built, in active development — not approved yet* (O37 part 2).
**Project › Terrain › Profile between two points…** draws a vertical cut
from **A** to **B** anywhere — across a valley, along a road, between two
structures of different lines: the ground, the other surfaces shown and
the wires crossing it, with the distances along from A. The cut is drawn
in the plan as a dashed yellow line A–B while the window is open.

![The Profile between two points window: the cut across the synthetic line, the ground in brown, the wires where they cross it, the table under it](../images/terrain/profile-between-two-points.png)

| Control | What it does |
|---|---|
| **A**, **B** (x, y) | The two ends in the project's coordinate system, m; filled in by a pick. |
| **Take** | Takes A and B as typed (refused when they are not numbers or are the same point). |
| **Pick in the plan** | The next two clicks in the plan are A and B (a dashed line follows the pointer after A); Escape in the plan cancels. |
| the chart | Distances from A across, heights up (the heights fill the chart: not to scale), a grid with its values; the ground brown, each other surface in its colour, each wire a dot with its circuit and phase. Under the pointer: the distance from A and the ground's height there. |
| the table | Each wire crossing: its circuit and phase, distance from A, height and height above the ground there (m); the length A–B. |
| **Close** | Closes the window (Escape too). |

The wires are those of the weather case shown (with the cases drawn
with it, each as it is given), every span and jumper crossing
the cut between A and B, as in a [cross-section](cross-section.md). **A
wire's height above the ground is the vertical distance at that place: a
reading, not a clearance check** (the clearances are in Checks). The
cut is made again every frame while the window is open, so it follows
edits and new solutions. Printing it is not offered yet; a cross-section
at a station of the line prints with the profile sheets. How the
surfaces are cut: [Height between the points](../theory/terrain.md#height-between-the-points).

## Build from LiDAR

A surface from the project's point cloud: the lowest point of each cell
of the classes ticked, triangulated. Greyed out, with *The model has no
LiDAR points.*, without a point cloud.

| Control | Unit | Default | Range | What it does, and what changes |
|---|---|---|---|---|
| **Classes the ground is built from** (a tick per class: code, name, points; it scrolls) | — | the classes with the `ground` role | any | Only points of the classes ticked make the ground. A class of objects ticked lifts the ground to their tops; a ground class left out leaves holes. [Theory](../theory/terrain.md#the-classes-the-ground-is-built-from) |
| **Ground classes** / **All** / **None** | — | — | — | Tick the classes with the `ground` role, every class, or none at once. |
| **surface name** | — | *LiDAR ground* | — | The name the new surface is kept under (*(2)* added if taken). |
| **cell** | m | 1 | 0.1–50 | The lowest point of each square cell is kept. Smaller: more points, closer to every ground point (a cell under the point spacing keeps every point), larger surface. Larger: fewer points, the ground lower where points scatter, narrow ridges lost — **NOT ON THE SAFE SIDE** for a clearance to the surface by up to the points' spread in a cell. [Theory](../theory/terrain.md#the-lowest-point-of-each-cell) |
| **longest side** | m | 50 | 1–10 000 | Triangles with a longer side are left out: no ground across gaps in the data. Smaller: holes where points are sparse; larger: planes invented across gaps. [Theory](../theory/terrain.md#the-longest-side) |
| **near the line only** | — | ticked | — | Only the points within the model's LiDAR corridor (±60 m of the spans' chords by default) are read: quicker, and the surface ends there. Unticked: the whole cloud. [Theory](../theory/terrain.md#near-the-line) |
| **Build** | — | — | — | Builds and keeps it in the background (exit clause: 10 minutes of reading). Greyed out with no class ticked. |

![A cut through the ground: one point kept in each cell, the lowest; the surface through them lies a little below the highest points and loses a ridge narrower than a cell](../images/terrain/lowest-per-cell.svg)

![Ground points from above with a gap: with a longest side of 50 m there is no ground across it, with 10 000 m it is spanned by long triangles](../images/terrain/longest-side.svg)

![The corridor: a band of the corridor half width round every span's chord; only the points inside it are read](../images/terrain/near-the-line.svg)

## The ground in the results

Every clearance result measured to the ground names it, above its table
(Checks › Ground clearances › Vertical clearances and Radial clearances,
the Wire clearances window of a rule file, the clearance page of Checks ›
Thermal rating… and, in the Measurements panel, **Height above ground**
and **Clearance at a point**):

- *Ground: terrain surface "survey 2026"* — the surface of the checks,
  else your active surface;
- *Ground of rule "Road": terrain surface "road TIN"* — a rule's own
  surface;
- *Ground: survey file ground.csv* — a survey file given at start;
- *Ground: LiDAR ground: lowest point per 1 m cell (classes 2, within
  60 m of the spans)* — built from the LiDAR when the model opened; a
  stored surface built from LiDAR says *(built from LiDAR: lowest point
  per 1 m cell)*.

A ground built from LiDAR adds, in red, **Ground — NOT
ON THE SAFE SIDE**: what it leaves out (the other points of each cell,
ground narrower than a cell), why it can be unsafe (a clearance to it
can be larger than to the ground points by up to their spread in a
cell) and what makes it safe (a rule to the LiDAR points of the ground
classes, which reads every stored point, or a terrain surface checked by
the surveyor). [Theory](../theory/terrain.md#the-lowest-point-of-each-cell)

### No ground is chosen

*Since 2026-12-31; built, in active development, not approved yet.* The
project keeps terrain surfaces and you chose none of them, nor the ground made
from the LiDAR points: you opened or joined for the first time a project with
several and none for the checks, you opened it before without choosing one, or
the surface that was the ground was deleted. The ground made from the LiDAR
points is then taken, or there is none. That is said

- over the **3D view** and the **profile**: *No ground is chosen*;
- in the **status bar**, in red: **no ground chosen**. The pointer on it shows
  the whole text, a click opens this window;
- in red with every result made on that ground: the clearance checks, the
  thermal rating's clearances, the vegetation and shielding checks, the fields'
  profiles and cuts, the engineering impact of a merge, the measurements, the reports that name the ground, the
  staking table, the bill of the foundations, the files for OHL-Foundations,
  the spotting and the drawings.

It is **not on the safe side**: where the LiDAR ground lies lower than the
surface meant, a wire too near the ground is not found; without any ground
nothing is checked against it. To make it safe, click in the column **ground**
the surface that is yours, or in **checks** the one for everybody, and run
again. Where the LiDAR ground is the one meant, choose its row.

**A project opened or joined for the first time on a computer** starts with
the surface of the checks, else with the only one it keeps, and nothing of
this is said. Once you have opened it, OHL-Design chooses nothing for you.

**`ohl` on the command line** knows no choice of yours. It takes the surface
given with `--surface`, else the surface of the checks, else the only one the
project keeps; that one it names on a line of its own (*ground: surface survey
2026, the only one the project keeps (none is chosen for the checks)*). Where the
project keeps several and none is given or chosen, `ohl zones`, `ohl report
clearances`, `ohl lightning` and `ohl electrical` (`magnetic`, `electric`, `fields`, `gradient`,
`parameters`) take the LiDAR ground, or none; `ohl staking`, `ohl report
heights` and `summary`, and the engineering impact of `ohl project` take none.
Each says so in the same words (*NOT ON THE SAFE SIDE: no ground is chosen for
this run, …*). Where the LiDAR ground is the one meant, give `--lidar-ground` to
`ohl zones`, `ohl report clearances`, `ohl lightning` or `ohl electrical`: it is taken whatever surfaces
there are, and nothing red is said of it. `ohl lidar vegetation` always takes the
ground of the points it is given.

### A surface that cannot be read

Where the surface of the checks **cannot be read** (a damaged file, a
surface that is gone), the line says so in the same colour with the reason:
*Ground: NOT ON THE SAFE SIDE: the terrain surface of the checks, "survey
2026", could not be read (…)*, and what was taken instead: the ground shown,
or none. The vegetation check, the shielding check and the fields' profiles
and cuts say it among their notes, the reports where they name the ground
(since 2026-12-27; before, only the log did). Open the project anew, or
choose another surface for the checks, and run again.

## Under the sections

While a job runs, a line per job with a spinner and its time
(*building LiDAR ground — 3.2 s*, *importing…*); then what was done, or
why not (in red).

## Good to know

- Reading, building and storing run in the background: the views stay
  usable.
- The ground is also built from the LiDAR when the model opens and no
  surface is active, the same way (1 m cells, sides ≤ 50 m, the
  model's corridor): **Build from LiDAR** with the defaults gives the
  same ground, kept.
- A surface is part of the project (all users see it); which one is
  active and which are shown is each user's.
- Not undone: surfaces, like point clouds, belong to the project, not to
  a branch, and are not in its log.
- The checks' marks on the ground: [Terrain](../theory/terrain.md) —
  the ground between the points and the lowest point of each cell are
  **NOT ON THE SAFE SIDE**, each with what makes it safe.

From the command line:

```bash
# on the example project (Project files › The example project):
ohl surface list example.ohl
ohl surface rename example.ohl synthetic-survey "survey 2026" --user tester
ohl surface export example.ohl "survey 2026" ground.xml
ohl surface delete example.ohl "survey 2026" --user tester
# in general:
ohl surface import ground.xml --into example.ohl --user tester [--name N] [--format F] [--option max_edge=50] [--plugin DIR] [--replace]
ohl surface formats [--plugin DIR]
```

Ground profiles follow the TIN exactly: a profile point at every triangle
edge crossed, with straight ground between them — no sampling step to
choose and no ridge missed between samples.
