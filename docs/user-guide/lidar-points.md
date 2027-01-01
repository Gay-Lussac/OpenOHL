# LiDAR points in OHL-Design

A project (`.ohl`) keeps its LiDAR survey as a **point cloud**: imported
from LAS/LAZ files, binned into chunks of the project grid, compressed
in the project file ([Point clouds](project.md#point-clouds)). This page
goes through the windows that bring points in and out, show them, colour
them and change them; each window's *Title: user guide ↗* opens its
section here. How the points are kept, thinned and read:
[Point clouds](../theory/terrain.md#point-clouds). Built, in active
development (not approved yet).

| Window | Where |
|---|---|
| [Import LAS/LAZ](#import-laslaz) | File › Import › LiDAR points (LAS/LAZ)… |
| [Export LAS/LAZ](#export-laslaz) | File › Export › LiDAR points (LAS/LAZ)… |
| [Survey data display options](#survey-data-display-options) | Project › Terrain › Survey data › Survey data display options… |
| [Class colours](#class-colours) | Project › Terrain › Survey data › Class colours… |
| [LiDAR point(s)](#editing-lidar-points) | the Edit tool on a LiDAR point, or a box or lasso round many |

## Import LAS/LAZ

![The Import LAS/LAZ window: Choose files and Choose a folder, the files chosen, the point cloud to import into, its coordinate system with Choose…, the chunk size, the class scheme with Choose…, the note that files in another coordinate system are converted into the project's, the note that a new point cloud is made, and Import](../images/terrain/import-las.png)

Points are imported into a project only (a line file says *point clouds
are imported into a project (.ohl)*), by a user who may edit it. The
window, top to bottom:

| Control | Unit | Default | Range | What it does, and what changes |
|---|---|---|---|---|
| **Choose files…** | — | — | — | LAS or LAZ files (several at once). |
| **Choose a folder…** | — | — | — | Every LAS/LAZ file of a folder (tiles of a survey). |
| *no file chosen* / the file / *n files in …* | — | — | — | What will be imported. |
| **Into the point cloud** (a list and a text field) | — | the project's first point cloud, else *lidar* | — | The point cloud the points go into: one of the list, or a new name typed (*A new point cloud of the project.*). Into an existing cloud the points are **added** (blocks already there are merged): the three rows below are then that cloud's own and not shown. |
| **Coordinate system**, **Choose…** (a new cloud) | — | the project's system | — | The cloud's label, typed (EPSG code or proj4) or picked with the [coordinate-system picker](coordinates.md#the-coordinate-system-picker), kept with the cloud. The files' own system is read from them and checked against the project's ([below](#the-files-coordinate-systems)); this label is what they are compared with only when the project's line names no system. |
| **Chunk size, m** (a new cloud) | m | 64 | 8–1024 | The side of the square blocks the cloud is binned in (64 m: four chunks per 256 m tile of the project grid). Smaller: finer blocks, more of them; larger: fewer, bigger blocks read whole. It changes how much is read at a time, never a coordinate or a result: every point within a check's reach is read whatever the size. [Theory](../theory/terrain.md#coordinates-on-the-clouds-scale) |
| **Class scheme (.ohlc)**, **Choose…**, **From a plugin** (a new cloud) | — | the scheme you use (Class colours) if it is a file, else *ASPRS (default)* | — | The names, roles and colours of the classes, kept with the cloud. A scheme that cannot be read never stops the import: the standard classes are used and the result says so. [Class schemes](terrain.md#class-schemes-ohlc) |
| *Files in another coordinate system are converted into the project's.* | — | — | — | A line saying so (since 2026-12-08 there is no tick: **Decision (2026-12-08):** "It should be converted to the current system if coordinates are detected from another system"). A file in another plan system is converted into the project's while it is read — exact to the millimetre within one datum, else through the systems' Helmert parameters —, the result saying from which to which and the largest shift; refused only where no conversion is defined. Heights in another height system are refused (below). About 1 µs more a point. [Theory](../theory/terrain.md#the-files-coordinate-systems) |
| *⚠ …* (an existing cloud) | — | — | — | What earlier imports into this cloud warned about (its notes: a coordinate system not given, taken as the project's). |
| *Overlap: …*, **add all** / **skip duplicates** / **replace the area** (an existing cloud) | — | add all | — | Shown when the files overlap points of the cloud: what they overlap, and what the import does there ([below](#files-over-points-already-stored)). |
| **Import** | — | — | — | Starts the import in the background (greyed out without files or a name). |

The import runs in a progress window (*Importing n files into "name"*):
first *reading the files' coordinate systems*, then file by file (*2/5
name.laz (n points)*; exit clause: 2 hours for each file, however many
there are). When done it says how many
points from how many files went in and how many the cloud now has, the
conversion made (*converted from EPSG:32632 — WGS 84 / UTM zone 32N to
the project's EPSG:2056 — CH1903+ / LV95, the largest shift 4575 km;
heights kept — a datum shift through the two systems' Helmert parameters
…*; kept in the cloud's notes too), with a warning for each file lying
far from the line (read anyway), for a coordinate or height system not
given in the files (below) and for a class scheme not used; *What was
imported is read into the views now.* — the points are read again in the
background at once, the project staying open. **Close** closes the window
(the reading does not wait for it).

### While points are imported

Since 2026-12-28 (built, in active development, not approved yet). From the
start of the import until its points are read, the points, and a ground made
of them, are of before it:

- no check, report or drawing runs (**Run** grey with the reason), and the
  project is not edited; **Undo** and **Redo** wait too. The status bar says
  *LiDAR points are still being imported into the project…*;
- every result on the points is **out of date** from the start on, and so are
  the [times of scan](as-built-wires.md#4-time-of-scan);
- moving the views, selecting and choosing the routes worked on do not wait.

The same holds while an action on many points
([Edit LiDAR points](tools-terrain.md#edit-lidar-points)) runs in the
background.

**Another program importing into the open project** (a second window,
`ohl pointcloud import`) is noticed within a second or so: the files go in one
by one, each whole, so the project would hold a part of the points. The
status bar says **LiDAR points not whole**, with the file still to come on
hover; the checks wait, and where the ground is made of the points the
drawings and edits too. When that import ends its points are read by
themselves. An import begun less than about a second ago is not known yet: a
check started in that moment is marked out of date as soon as it is.

An `ohl` command that computes with the points refuses meanwhile, status not
0: *NOT CHECKED: the point cloud is not whole: b.laz of an import not in yet
…*. It refuses as well where an import began or ended while it was reading.
So do both exports to LAS, LAZ and COPC. `ohl pointcloud info` says **NOT WHOLE**.

**An import cut off** (its program closed, the computer switched off) leaves
the project in that state, and the checks go on waiting. Import the same files
again with **skip duplicates**: the import window works meanwhile. Edits are
possible again three hours after the import began or its last file went in.
Another import does not end the wait: the points of the missing files are
still missing. They are known by their folder and name, so put moved files
back first. If one of them stops with an error, those not in stay missing.

#### Files lost for good

Since 2026-12-28 (built, in active development, not approved yet). Files of an
import cut off that do not exist any more cannot be imported again. The checks
can go on without them, but only when you say so:

1. **Go on without them…** beside **LiDAR points not whole** in the status
   bar. It is grey for three hours after the import began or its last file went
   in: until then it may
   still be running in another window or program.
2. The question names every missing file with its folder. **Cancel**, or
   Escape, changes nothing.
3. **Go on without them** reads the points again; checks, reports and drawings
   run.

![The question Go on without LiDAR files: the one file whose import was cut off, with its folder; that importing it again is better; in red that every result on the points then says NOT ALL CHECKED and names the file, for everyone who opens the project, until it is imported; Go on without them and Cancel](../images/terrain/lost-files.png)

The files stay missing, and that is said until they are imported:

- the status bar shows **LiDAR files missing**, with their names on hover;
- every result on the points, or on a ground built from them, says **NOT ALL
  CHECKED, NOT ON THE SAFE SIDE** with their names: a tree or a rise of the
  ground that only these files hold is not found. The checks do not say "every
  rule met", and `ohl` ends with status 3 where it does so for anything not
  checked;
- a [terrain surface](terrain.md) built from the points meanwhile keeps saying
  so also after the files are in, until it is built again.

Every plan and profile sheet, and the continuous drawing, says it on top in
red, short, as a cross-section does: *NOT ALL CHECKED: without the LiDAR points
of tile-0412.laz* (of more than five files, five names and how many more). It
stands there where the ground or the points drawn are made of the cloud. The
whole note is in the list of warnings after the export. The route, situation
and phase plans, the title, notes and appendix pages, and the profile's CSV and
XML do not carry it.

**Exported points.** A LAS, LAZ or COPC file has no place for it. So the export
says it at its end, in red, and writes a text beside the file, for whoever opens
it later: *survey.laz.NOT-ALL-POINTS.txt*, with the files missing. Pass both on. The
text goes away when the same file is exported again with every point in.

**Versions compared.** The page *Changes* of the window Versions and `ohl project
diff` say it too. The points are the same for both versions: those there now.

Importing the files after all, under the folder and name they had, ends it.
With a command:

```bash
ohl pointcloud without project.ohl          # names the files, changes nothing
ohl pointcloud without project.ohl --yes    # goes on without them
```

**Read again.** Where the points cannot be read again after an import (the
file locked or moved away), the status bar says **LiDAR points not read** with
the reason on hover, and everything on the points waits. **Read again** beside
it reads them again.

**Joined to a server**, points are imported on the hosting computer; a copy
joined before keeps the points it came with until it joins again. An edit of
points by somebody else arrives by itself, and the ground made of them is
waited for ([The ground after the points
change](terrain.md#the-ground-made-after-the-opening)).

### The files' coordinate systems

Each file's horizontal and vertical systems are read from its header —
the WKT record of LAS 1.4, else the GeoTIFF keys of older files (the
projected system, else the geographic one, and the vertical one) — and
compared with the project's: its line's coordinate system and height
datum ([Project › Terrain › Coordinate system › Define…](coordinates.md#coordinate-system-define);
a compound `EPSG:2056+5728` gives both).

| The file names | What happens |
|---|---|
| the project's systems | Imported. |
| another plan system | **Converted** into the project's (2026-12-08), said with both systems and the largest shift of the files' extents. Within one datum (a change of projection) exact to the millimetre; across datums through the systems' Helmert parameters, said: **NOT ON THE SAFE SIDE where the datum needs a distortion grid** — the grid's corrections are left out, so positions can be off by up to about a metre and the clearances to these points with them; safe for datums without a grid (the Helmert parameters are their definition) or files converted with the grid first: check against known points. |
| a plan system without a defined conversion | **Refused**, said why: *a.laz: its coordinates are in …, the project's in … — not imported: no conversion between the two is defined (the file's not in the coordinate systems OpenOHL holds).* Convert the file first, or move the project (Reproject project). |
| other heights | **Refused**, with the reason: no transformation between two height systems is defined offline — ellipsoidal heights and heights above a geoid differ by the geoid's height (tens of metres, varying from place to place), which needs a geoid model, and none is included. Convert the file's heights first (the surveyor's software, or the national mapping agency's service). |
| no system | Imported, with *a.laz: coordinate system not given in the file — taken as the project's* in the result and in the cloud's notes. |
| the plan system, not the heights | Imported, with *height system not given in the file — taken as the project's*. |
| a system without an EPSG code that no registry name matches | Imported, with *… named in the file but not identified — taken as the project's: check it*. |
| a system, the project none | Imported, not compared, said; a new cloud without a label takes the files'. |

A warning shared by many files is said once, with how many and the
first names (*12 of 40 files (a.laz, b.laz, c.laz, …): …*). Why: a cloud
in another system lands elsewhere, and one in ellipsoidal heights in a
project in heights above the geoid puts the ground tens of metres off —
every clearance to it wrong ([Heights](../theory/terrain.md#heights)).

Each point keeps its coordinates on the cloud's scale (0.001 m), its
class, intensity and returns. A point's class
decides what it is for the checks through its **roles** in the class
scheme: ground, vegetation, building…

### Files over points already stored

When files go into an existing point cloud, the window counts in the
background what they overlap (*counting the points the files overlap…*),
from the files' headers and the cloud: nothing is read twice at import.
Where they overlap nothing it says *The files overlap no point of this
cloud.*; else:

| Control | Default | What it does, and what changes |
|---|---|---|
| *Overlap: n of the files (m points) lie over k points of this cloud (per class); d of their points are already stored exactly (per class).* | — | What the files overlap: the stored points inside their footprints (each file's rectangle from its header, converted with the points), and the files' points at the same coordinates and class as a stored point (only the overlapping files are read for this). |
| **add all** | ticked | Every point added. Where flight strips overlap, both sets stay (real data). |
| **skip duplicates** | — | A point already stored exactly (same coordinates on the cloud's 1 mm scale, same class) is not added: the stored one, the first imported, stays. The others are added. |
| **replace the area** | — | The stored points inside the files' footprints are withheld first (kept in the project, gone for every view and check), then every point added. NOT ON THE SAFE SIDE where a file does not cover its rectangle: old points there go from every check — the import says how many it withheld, and *restore withheld* in [Edit LiDAR points](tools-terrain.md#edit-lidar-points) brings them back. |

If an import stops midway (a file that cannot be read, Stop), the files
before are in the cloud, and with **replace the area** the stored points of
**every** file's rectangle are withheld already. The message says which
files are in and how many points are withheld: import the remaining files with
**add all**, or restore the withheld points.

When done, the import adds *n points already stored exactly not added*
or *n stored points in the files' footprints withheld* to what it says.
An import is not an undo step: points it withheld are restored with the
LiDAR editing window, not with Edit › Undo. On the command line:
`ohl pointcloud import TILES --into project.ohl --overlap
add|skip-duplicates|replace` (default `add`) says the overlap before and
what it skipped or withheld after. How the footprints and the
duplicates are decided: [Overlapping tiles at import](../theory/terrain.md#overlapping-tiles-at-import).

## Export LAS/LAZ

![The Export LAS/LAZ window: every class or only the classes shown, the whole survey or only around the line with its margin beyond the structures, the class scheme next to it ticked, the note on the format and on the area written, and Choose where and export](../images/terrain/export-las.png)

| Control | Unit | Default | Range | What it does, and what changes |
|---|---|---|---|---|
| **every class** / **only the classes shown (n hidden)** | — | every class | — | The classes written: all, or those shown in [Survey data display options](#survey-data-display-options). |
| **the whole survey** / **only around the line, … m beyond its structures** | m | the whole survey; 100 m | 0–10 000 | The area written: every point, or those inside the rectangle (in plan) round all the line's structures, grown by the margin on every side. It is a rectangle, not a band along the spans: a line that turns gets the corners between — more than needed, never too little (the window's note says so). Refused when the line has no structures. [Theory](../theory/terrain.md#las-export) |
| **the class scheme next to it (.ohlc)** | — | ticked | — | Writes the cloud's class scheme beside the file, same name, `.ohlc`: a program or a later import reads the classes' names and roles from it. |
| **Choose where and export…** | — | `<cloud>.laz` | — | Asks for the file (`.laz` compressed, or `.las`) and writes it in the background. |

The file is **LAS 1.4, point format 6** (classes 0–255), coordinates on
the survey's scale, classes, intensities and returns as imported; points
changed in OpenOHL are written as changed. The note under the controls
says this, and that *only around the line* is the north-up rectangle
round the structures, not a band along the spans. Where points of lost files
are missing, a text beside the file names them (*Exported points*, above).

![The export area in plan: the structures of the line, their bounding rectangle, grown by the margin on every side; the points inside it are written](../images/terrain/export-area.svg)

## Several point clouds in a project

*Since 2026-12-31; built, in active development, not approved yet.* A project
with one point cloud is read with it. Where it keeps **several**, OHL-Design
reads the one you choose, and none until you did: it does not pick one, the
checks would run against points nobody chose.

- **Choose it** in *Project › Terrain › Survey data › **Point cloud***, or in
  the status bar: while none is chosen, **no point cloud chosen** stands there
  in red; a click on it lists the clouds.

  ![The menu Project, Terrain, Survey data, Point cloud open: the two clouds of the project, scan-1 and scan-2, none of them marked; under Point cloud stands "LiDAR: no point cloud chosen"](../images/terrain/point-cloud-menu.png)

- The choice is **yours, on this computer**, as the ground you look at. It is
  not kept in the project and changes nothing for others. It stays until you
  choose another one or the cloud is deleted.
- **Until one is chosen** the project opens and can be worked on, without
  points. Everything that would read them says in red *NOT CHECKED: no LiDAR
  points are read*, with the clouds there are: the clearance checks with rules
  to points, the checks on a ground that would be made from the points, the
  thermal rating's clearances, spotting, the building fields, the reports, the
  drawings and the cuts. The vegetation check and the as-built wires, which are
  nothing without points, do not start and say the same.
- That is **not on the safe side**: a tree, a building or a ground that only
  the points show can be too near a wire without being found. Choose the cloud
  and run the check again.
- **A second cloud imported** into a project with one, here or by another
  program: from then on none is chosen, and the points shown before go, with
  the ground made from them.

`ohl` and `ohl-design --pointcloud` take the cloud as `FILE.ohl#NAME`. A
command that needs one and is not told which, or is told one that is not
there, stops and names those the project has.
The file ends at its ending, `.ohl` (or `.copc.laz`): a folder, the file and
the cloud's name may hold a `#` themselves.

## Survey data display options

![The Survey data display options window: Classes shown with All, None and Invert, the kinds ticked, the filter, the class list with a class hidden, the share of points shown near the camera, Apply and Revert with changes not applied](../images/terrain/survey-data-display-options.png)

Which classes are drawn and how many of their points. Nothing changes
until **Apply**: the window keeps what you tick until then (reloading the
points at every tick lagged).

| Control | Unit | Default | Range | What it does, and what changes |
|---|---|---|---|---|
| **Classes shown:** **All** / **None** / **Invert** | — | — | — | Every class shown, none, or each the other way. |
| **By kind:** a tick per kind present — **ground**, **vegetation**, **buildings**, **wires and structures**, **traffic**, **noise** | — | — | — | The classes whose roles are of that kind (hover: how many) shown or hidden at once. Buildings take the roles building, substation and tank; wires and structures the conductor, wire, jumper, structure, pole and insulator roles; traffic road, railway, ropeway and bridge. |
| **Filter:** | — | empty | — | Lists only the classes whose number, name or roles contain the text. |
| the class list (a tick, *code name*, *n points*) | — | the classes shown now | — | A click shows or hides a class; press and drag up or down to give every class passed the same state. Hover: its roles. |
| **Points shown near the camera** | % of the cloud | 25 % | 0.1–100 % (a logarithmic slider) | The share of the survey held and drawn near the camera; farther away the [Level of detail](desktop-app.md#level-of-detail) table's shares and render distance thin them further. 100 %: every point near the camera. A class of up to 20 000 points is always shown whole. [Theory](../theory/terrain.md#the-share-shown) |
| **Apply** / **Revert**, *changes not applied* | — | — | — | Apply shows the classes and the share chosen (the points are read again once); Revert goes back to what is shown. Both greyed out while nothing differs. Closing the window drops what is not applied. |

**What it changes.** The drawing only — the 3D view, the profile, what
can be clicked (a hidden class is neither drawn nor clicked), and the export's *only the
classes shown*. The checks read the cloud's points of their own classes,
all of them, whatever is shown.

![The share shown: near the camera 25 % of the points, farther the level-of-detail shares; a small class always whole](../images/terrain/survey-share.svg)

## Class colours

![The Class colours window: the scheme in use (here the point cloud's own), the scheme for every project, Open a scheme, Save, Save as, Use for every project, Back to the cloud's own, then the table of classes with their names, roles, points and colours](../images/terrain/class-colours.png)

The class scheme in use — names, roles and colours of the classes — and
its colours, which you can change. *Scheme: name — file* (or *the point
cloud's own*) heads it; under it the scheme for every project, *your
choice, remembered on this computer (not in the project)*.

| Control | What it does |
|---|---|
| **Open a scheme…** | Uses a class scheme file (`.ohlc`) for this project: its names, roles and colours. |
| **From a plugin** (when plugins bring schemes) | Uses a scheme of a plugin in use. |
| **Save** | Writes the colours changed to the scheme's file (greyed out without a file or changes: **Save as…** first). |
| **Save as…** | Writes the scheme with its colours to a new file and uses it. |
| **Use for every project** | Makes this scheme file the one every project uses on this computer. |
| **Back to the cloud's own** | This project: the class scheme stored with its point cloud. |

| Column | What it is |
|---|---|
| **class** | The class number (0–255): every class of the cloud and every class of the scheme. |
| **name** | Its name in the scheme, or *(not in the scheme)*. |
| **roles** | What the class is for the checks (ground, vegetation, building…). A class's roles are set in the scheme file, not here. |
| **points** | How many points of the cloud are of the class (— none). |
| **colour** | The colour it is drawn in: a click opens the picker, **OK** (or Enter) applies the colour chosen in every view, **Cancel** (Escape, or a click outside) keeps it as it was — the views are drawn again once, not at each step of the picker. |
| **↺** | Back to the colour of its roles (greyed out while it has none of its own). |

**What it changes.** The colours change the drawing only. Choosing
another scheme changes the classes' **roles** too, and so which points
each check reads (the ground classes, the vegetation…): the views are read
again, and where the ground classes change, the ground made of the LiDAR
points too. The roles' colours and the format:
[Class schemes](terrain.md#class-schemes-ohlc); why roles, not
numbers: [Class schemes](../theory/terrain.md#class-schemes).

**A scheme that does not read** (built 2026-12-26, in active development, not
approved yet). Where the scheme chosen, or the one stored with the point
cloud, cannot be read, the views use another one — the cloud's own, else the
standard classes — so that the project still opens. But which classes a
clearance rule looks at is then not known, so no check runs: the status bar
says *class scheme not read* in red, this window says why. **Open a scheme…**
with the right one, or, if the classes shown are the right ones, keep them
with **Save as…**; the checks then run.

### Survey codes

![The Class colours window's Survey codes table on the example line: the codes GND, ROAD*, BLD* and XW with their classes, heights, the survey points each takes and whether they stay in the terrain, then what the codes did](../images/terrain/survey-codes.png)

A survey file's points carry a **feature code** (its `code` column,
[Survey files](terrain.md#survey-files)). Under the classes, the window's
**Survey codes** table gives each code a class of the scheme — the same
classes and roles as the LiDAR points, so one set of clearance rules
checks both (decided 2026-12-08). The table is part of the scheme and is
saved with it (**Save**, **Save as…**); a change applies at once: the
survey's points are sorted again, the ground triangulated again and the
views drawn again (milliseconds for thousands of points).

| Column | Unit | Default | What it is |
|---|---|---|---|
| **code** | — | `CODE` (Add a code) | The feature code: `*` any text, `?` one character, any case (`ROAD*` takes `ROAD`, `road-left`…). The first row that matches a point's code is its class. |
| **class** | — | the scheme's first class that is not ground | The class it takes, from the scheme's classes (its roles say what it is). |
| **height (m)** | m | 0 | The object standing on the surveyed point: the target is that much above the point — a building measured at its foot, a vehicle on a road. 0 for a point surveyed on the object itself (a wire, a roof). 0 to 500. |
| **points** | — | — | The survey points the row takes (a point taken by an earlier row is not counted again). |
| **terrain** | — | — | **stays**: a ground class — the point stays in the terrain surface (and is a target of the point rules of its class at its height). **leaves**: any other class — the point leaves the terrain surface (no bump in the ground where a crossing wire or a roof was surveyed) and is a target of the point rules of its class only. |
| **Remove** | — | — | Removes the row. |

- **Add a code** adds a row; under the table, **+ CODE (n)** adds a code
  of the survey file that no row takes yet. Such codes stay ground, as
  before codes were read, and are listed (with their points) here and in
  the log when the project opens.
- Under it, what the codes did: how many points are targets, by class,
  and how many left the terrain surface.
- *No survey file in this model* when the project was opened without
  one: the codes apply to a survey file opened with the project (a
  surface stored in the project keeps no codes).

**What it changes.** The ground, and what the point rules check: a
coded point is a target of the rules whose classes or roles take its
class — the Clearances tab, the Vertical and Radial clearances windows,
`ohl line` and `ohl zones` (the same `--lidar-classes` scheme) — with
the LiDAR points. **No coded point goes silent**: one that no rule checks is
said under the results as **NOT ON THE SAFE SIDE**, by its code and class. A
rule counts only where it applies in a weather case that is checked (since
2026-12-25) and takes one of the wires checked: a rule with `voltages =
[110]` on a line of 220 kV checks nothing (since 2026-12-26; the result
says *no wire of 110 kV*).

- **A point that left the terrain** and that no point rule takes: nothing
  checks the wires against it (it is not ground either). A point rule on its
  class or role, or a ground class for its code, makes it safe.
- **A point that stays ground** and that no point rule takes (said since
  2026-12-25): the ground rule checks the ground there, not the object standing
  on it (the *height* of its code: a vehicle on a road); without a ground rule
  nothing checks it. A point rule on its class or role makes it safe.

The profile and the plan draw each coded object (a point that left
the terrain, or one with a height) as a triangle in its class's colour
with its code beside it where there is room — in the profile with a
stem down to the surveyed point when it has a height; the plan with the
**Ground** layer (below: the example's road points, 4.5 m targets on
stems with the code *ROAD*, in the profile under span T4–T5). Classes
hidden in
[Survey data display options](#survey-data-display-options) are left
out. The example's scheme `examples/synthetic-line/survey-codes.ohlc`
maps the example survey's codes: the road points stay ground and are
targets 4.5 m above the road. Theory:
[Survey codes](../theory/terrain.md#survey-codes).

![OHL-Design on the example line with the example's survey codes: in the profile under span T4–T5 the road's points drawn as grey triangles 4.5 m above the road on stems, labelled ROAD](../images/terrain/survey-codes-profile.png)

## Editing LiDAR points

![The LiDAR point window: its intro with User guide, the action (change or withhold), the point's easting, northing and height in metres, its class, its roles, intensity and returns as stored, and the note on what Apply changes](../images/terrain/lidar-point.png)

With LiDAR points clickable (Edit › Snap › LiDAR points), the **Edit**
tool on a point drawn opens the **LiDAR point** window; **Alt + drag**
(a box) or **Alt + Shift + drag** (a lasso) in the 3D view or the profile
selects every point drawn inside and opens **LiDAR points (n)**. The
selection, the times measured and the limits:
[Editing](desktop-app.md#editing). The window's intro line (*User
guide ↗*) opens this section.

To select points of the **whole cloud** (not only those drawn), hold the
tool [Edit LiDAR points](tools-terrain.md#edit-lidar-points), in order:

1. Take it (its hotbar slot, the inventory, or **Edit › Tools › Edit
   LiDAR points**): nothing opens and the view does not move.
2. Click the corners of an area on the ground in the 3D view as it is;
   **Backspace** takes one back, the view moves between clicks. **Look
   down** in the hint under the hotbar turns the view straight down for
   an area exact in plan.
3. **Enter** closes the area and opens the LiDAR editing window with it
   (fewer than three corners: nothing opens, the status line says why).

A window opens when an area is finished: Enter for clicked corners (the
LiDAR editing window), or releasing a box or lasso (**LiDAR points
(n)**, at once, whatever tool is held).

**Duplicate points** (overlapping flight strips, tiles imported twice):
**Project › Terrain › Find duplicate LiDAR points…** opens the LiDAR
editing window at once at its **Clean** section, with no area to draw
(*in an area* unticked); the tool is not taken and the view does not
move (2026-12-15). **Find duplicates** searches the whole cloud; Escape
or Cancel closes the window. The section, step by step:
[Clean: duplicate points](tools-terrain.md#clean-duplicate-points).

| Control | What it does |
|---|---|
| **action**: **change** / **withhold (delete)** | *change* (the default): the coordinates (one point) or the class, below. *withhold (delete)*: the points are deleted as **withheld** — see [Withholding points](#withholding-points); the coordinates and the class are then shown, not changed. |

**One point:**

| Control | Unit | What it does |
|---|---|---|
| **easting**, **northing**, **height** | m, to the cloud's scale | The point as stored (behind the one drawn, which is drawn to the millimetre); changed here, it moves. |
| **class** | — | The classes of the project's scheme by number and name (the point's own too when the scheme lacks it). |
| **roles** | — | The roles of the class chosen (shown when it has any). |
| **as stored** | — | Intensity and returns: kept as they are. |

**Several points:**

| Control | What it does |
|---|---|
| ***n* points selected — new class** | One new class for all of them (coordinates change one point at a time). With *withhold*: *n points selected* only. |
| **change the points of class:** (with *withhold*: **withhold the points of class:**) a tick per class among them, with its count | Points of the classes unticked are left as they are. **All** ticks every class, **None** unticks them all (2026-12-14). |
| *n points change class* / *n points are withheld* — *the time* | Of the classes ticked, those the action changes (for *change*: not of the new class already), and the time it is estimated to take (measured rates). More than 5 000 000 (one action's limit): said in red — untick classes or select a smaller area. |
| the list | Each point's coordinates and class (it scrolls). |

**Apply** (Enter) changes them as one action (one undo step; on a server
sent like every edit); **Cancel** (Escape) changes nothing. It is refused
when a point was changed meanwhile. An action on more than 1 000 000
points (one command's limit) is several commands in one log entry, still
one undo step. A viewer, or a cloud that is not the project's own (LiDAR
files or a COPC file given at start), sees the window read-only, with the
reason.

**Withhold all (delete)** (several points, between Apply and Cancel;
2026-12-14) selects and removes in one click: it ticks every class,
chooses *withhold* and applies — the same as those three steps and Apply:
one action, one undo step (Edit › Undo restores every point), in the
background from 100 000 points on with its progress and Stop; a box or
lasso holds at most 5 000 000 points (one action), more are refused when
drawn. Greyed for a viewer, with the reason.

While the window is open the 3D view still moves (drag, pan, the wheel,
the movement keys over the view): a click in the view does not capture
the mouse in the first-person scheme while LiDAR points are edited, and
the window stays open. **Escape** goes back one level at a time: while a
box or lasso is dragged it gives that up only; then it closes this window
(as Cancel); with the tool **Edit LiDAR points** held, the next Escapes
step back through that tool
([its Escape](tools-terrain.md#edit-lidar-points)); else the next one
holds Select again.

**Many points: in the background.** From 100 000 points on, Apply closes
the window and the action runs in the background in the window
**Applying to LiDAR points**: what it does, a progress bar, the time so
far and the time estimated, and **Stop**. Nothing else can be edited
meanwhile (the edit tools say why); the views stay. **Stop** stops it:
nothing is changed (the whole action is one transaction, rolled back),
the status line says so. The undo or redo of such an action runs the same
way. Joined to a server, the server applies it and the app waits for the
answer, as for every edit.

### Withholding points

![The LiDAR points window for 40 points: the action withhold (delete) chosen, the ticks per class with All and None, the count of points withheld and the time estimated, and the buttons Apply, Withhold all (delete) and Cancel](../images/terrain/lidar-points-withhold.png)

A point **withheld** stays in the project with everything it had, but is
gone for everything that reads the cloud: the views do not draw it, the
checks do not take it, an export does not write it, the counts per class
do not count it (decided 2026-12-08: "delete as *withheld* (the LAS
flag), a purge later"). **Edit › Undo** restores the points of the
action; *Purge withheld points* (removing them for good) is not built
yet. Every check that reads the cloud says how many withheld points of
its classes it left out, as a NOT ON THE SAFE SIDE note (the vegetation,
wire clearance, clearance window, spotting and as-built wire results,
the words of a ground built from the LiDAR ground classes); `ohl
pointcloud info` lists them per class. Where the withheld points cannot be
read (a damaged file), no check takes them for none: in the program no check
runs, with the reason, and an `ohl` command that would name them stops with
it (built 2026-12-26, in active development, not approved yet). A cloud with
withheld points is
not moved into another coordinate system until they are restored.
[Withheld points](../theory/terrain.md#withheld-points).

**What changes.** The point is stored again in its chunk and class (a
withheld point: among the withheld points), the
counts per class follow, the views read the cloud again, the clearances
are checked again, and the ground built from the cloud when the project
opened is built again when a ground point changed. Results computed from
the points (vegetation, as-built wires, the clearance windows) show they
are out of date ([Results out of date](desktop-app.md#results-out-of-date)).
[Changing points](../theory/terrain.md#changing-points).
