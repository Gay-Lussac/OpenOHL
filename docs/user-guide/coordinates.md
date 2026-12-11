# Coordinate systems

Lines, surveys and point clouds are in a projected coordinate system in
metres (the line file's `crs`, e.g. `"EPSG:2056"`). OpenOHL knows the EPSG
registry and proj4 strings, and transforms points and whole lines between
systems — pure Rust, no native library, the same in WebAssembly plugins.

```bash
ohl crs info EPSG:2056
ohl crs transform --from EPSG:2056 --to EPSG:4326 2600000 1200000
# 7.438632421 46.951082772
ohl crs line line.ohl.json --to EPSG:32632 --out line-utm.ohl.json
```

`ohl crs line` needs a line whose `crs` is a real coordinate system (an
EPSG code or a proj4 string); the example line's, "local (invented)", is
not one, so it cannot be transformed.

- **Geographic** coordinates are longitude, latitude in degrees.
- **Heights are kept** by default: line, survey and LiDAR heights are
  usually orthometric (above a geoid) and no geoid model is applied.
  `--ellipsoidal` treats them as ellipsoidal heights through the datum
  shift (`--points 3` to give X Y Z).
- **A whole line** (`ohl crs line`): structure positions, attachment, leg
  and stick points, alignments and jumper supports move together; structure
  orientations follow the rotation between the two grids. Lines stay in
  projected systems. **Grid distances change** with each projection's scale
  (a span of 82.206 m in LV95 is 82.183 m in UTM 32N): check spans and
  stringing after moving a line.

<a id="in-the-desktop-application-line--terrain--coordinate-system"></a>

## In the desktop application: Project › Terrain › Coordinate system

The menu says the project's system (*Now: …*) and its height datum, and
opens three windows, each with its *Title: user guide ↗* to its section
below: **Define…**, **Coordinate system calculator…** and **Reproject
project…**. Built, in active development (not approved yet).

## Coordinate system: define

![The Coordinate system: define window: the system now and the height datum now, the coordinate-system picker with EPSG chosen, LV95 searched and EPSG:2056 chosen, the height datum's name and EPSG code, what the sheets will read, OK and Cancel](../images/terrain/coordinate-system-define.png)

Says which system the project's coordinates are in — **nothing moves**.
It is needed for every cartographic calculation: imports and exports in
other systems, longitude and latitude, reprojecting. It is an edit of the
line's settings: undone like any other. The window, top to bottom:

| Control | Default | What it does, and what changes |
|---|---|---|
| *Now:*, *Height datum now:* | — | The system and the height datum as they are. |
| **Coordinate system category** — **EPSG** / **proj4 string** / **PRJ file (WKT or proj4)** | EPSG (proj4 string for a project in one) | How the system is given: from the EPSG list with the [coordinate-system picker](#the-coordinate-system-picker), typed as a **proj4 string** (`+proj=tmerc +lat_0=… +units=m`), or read from a **PRJ file** (**Select PRJ file…**): WKT that names its EPSG code (`AUTHORITY["EPSG","2056"]`, WKT 2 `ID["EPSG",2056]`), WKT whose name is that of an EPSG system (also written as `CH1903+_LV95`), or a proj4 string. Other WKT is not read: choose its EPSG system instead. |
| *Chosen:* | the project's system | What was chosen, with its unit and area of use (or why it does not read, in red). **Geographic** systems (longitude, latitude) are refused: lines are designed in projected systems in metres. Nothing chosen keeps the project's system, also one no cartographic calculation reads (a local one, e.g. `local (invented)`). |
| **Height datum** — **Name** | the project's, else empty | The vertical datum the heights are in (`LN02`, `LHN95`…), optional. **Nothing is converted**: it says what the heights are. |
| **EPSG code** | the project's, else empty | The EPSG code of its vertical system (`5728` or `EPSG:5728`), optional; either or both of name and code. |
| *On the sheets:* | — | What the sheets' `{height_datum}` will read: the datum given first, then the vertical part of the coordinate system (`EPSG:2056+5728` → `EPSG:5728`), then the template's text for an empty field ([sheet templates](sheet-templates.md)). |
| **OK** / **Cancel** | — | OK sets both (greyed out for a viewer, a geographic system, or a code that is not a number). |

The height datum is shown in the menu, the window and the project's
properties (nothing selected), kept with the coordinate system (the line
settings) and written to the line file (`height_datum`, [line
files](line-file.md)). On the command line it is set as the coordinate
system is, with the line settings row: `ohl project apply project.ohl
--user ann '{"op": "put", "kind": "meta", "id": "line", "value":
{"name": "…", "crs": "EPSG:2056", "height_datum": {"name": "LN02",
"epsg": 5728}}}'` ([project files](project.md)).

**Every source's heights must be in the same height system**: the
line, the surveys, the terrain surfaces and the point clouds are taken as
they are; a cloud in ellipsoidal heights in a project in heights above
the geoid puts the ground tens of metres off. NOT ON THE SAFE SIDE when
the ground ends up too low: [Heights](../theory/terrain.md#heights).

## Coordinate system calculator

![The Coordinate system calculator: From EPSG:2056 and To EPSG:4326 side by side, Swap and Heights are ellipsoidal, the points typed on the left and the results on the right, Copy](../images/terrain/coordinate-system-calculator.png)

Converts points between two systems; the project changes in no way.

| Control | Default | What it does, and what changes |
|---|---|---|
| **From** (a [picker](#the-coordinate-system-picker)) | the project's system | The system the points are in. |
| **To** (a picker) | WGS84 (EPSG:4326) | The system of the results. |
| **Swap** | — | Turns it around: From and To exchanged, the results become the points. |
| **Heights are ellipsoidal** | unticked | Ticked: the third value goes through the datum shift as an ellipsoidal height (GNSS heights). Unticked: heights are kept as they are (heights above the geoid, as on lines and surveys). [Theory](../theory/terrain.md#heights) |
| the points (left) | empty | One point per line, `X Y` or `X Y Z` (east, north; longitude, latitude in degrees), separated by spaces, commas, semicolons or tabs; empty lines and lines starting with `#` are kept. |
| the results (right) | — | Follow as you type: degrees with 9 decimals (0.1 mm), metres with 4; a height with 4. A line that does not read: *— line n: …* instead. |
| **Copy** | — | Puts the results on the clipboard. |

![A cut through the earth: the ellipsoid, the geoid, a point with its height H above the geoid and h above the ellipsoid, N = h − H](../images/terrain/heights.svg)

## Reproject project

![The Reproject project window: From the project's system (EPSG:2056), To EPSG:32632 chosen in the picker, the new project file's name, the note on heights and grid distances, Reproject into the new project and Cancel](../images/terrain/reproject-project.png)

Moves the whole project into another (projected) system and writes it as
a **new project file**; the project you are in is not changed.

| Control | Default | What it does |
|---|---|---|
| *From:* | — | The project's system; *not defined* in red when it has none a calculation reads (**Define** first). |
| **To** (a [picker](#the-coordinate-system-picker)) | none | The new system. |
| **New project file**, **Choose…** | `<name> <system>.ohl` next to the project (set when a system is chosen) | Where the new project is written; an existing file is never replaced. |
| **Reproject into the new project** | — | Starts it (greyed out without a defined system, without a target, or while one runs). Only an **admin** of the project can reproject it. |
| **Cancel** | — | Closes the window. |

What is moved: every project line, every terrain surface (the
triangles are kept), every point cloud (each point moved and binned
again, its class, intensity and returns kept; the levels of detail
rebuilt) and every DXF drawing. Orthophotos are left out (they would
need resampling): import them again in the new system. It runs in the
background with a progress bar (LiDAR: about 1 µs per point, so 100
million points take a few minutes) and the new project opens when you
close the progress window. **Heights are kept.** In the new project the
move is a log entry of its own that cannot be undone (the terrain would
not follow): reproject back instead. The history of versions stays in the
old system.

**Grid distances change** with each projection's scale (a span of 82.206 m
in LV95 is 82.183 m in UTM 32N): span lengths, sags and tensions follow
the new grid — check spans and stringing after. [Grid
distances](../theory/terrain.md#grid-distances).

### The coordinate-system picker

Wherever a coordinate system is chosen in the desktop application — **Define…**,
both sides of the **calculator**, **Reproject project…**, a **new project**,
and **Import LAS/LAZ** into a new point cloud (**Choose…** beside its field) —
the **EPSG** choice is a searchable list:

- **Search** by EPSG code (`2056` or `EPSG:2056`), or by words of the name,
  the area of use or the unit, in any order, case and punctuation ignored
  (`lv95`, `UTM 32N WGS`, `CH1903+_LV95`, `us-ft`). A code typed whole is
  chosen at once; **Enter** takes the first row. An exact code is listed
  first, then the codes starting with the digits typed, then the names
  starting with the words typed, then the rest by code.
- Each row shows the **code**, the **name**, the **unit** (`degree`, `m`,
  `ft`, `us-ft`…, from the system's proj4 definition) and its **area of use**
  where the registry's definition gives one (a few hundred do; for most only
  the name tells where it is used, so a country name finds a system only
  when it is in its name or area). Hovering a row spells it out; the line
  under the list says what was chosen, with its unit.
- Only systems this program can **compute** are listed: the codes of the
  registry whose definition the projection library reads (a code of a
  projection it does not have is left out, so none is offered that would
  fail later). **Geocentric** systems (X, Y, Z from the earth's centre) are
  left out too: a line is not designed in them.

The command line (`--from`, `--to`, `ohl crs info`) takes codes and proj4
strings as before.

## Accuracy

Datum changes use the Helmert parameters of the definitions, not grid
files.

- **Switzerland, LV95 (EPSG:2056) ↔ WGS84**: compared with swisstopo's
  official transformation service REFRAME, with WGS84 taken as
  CHTRS95/ETRS89 as REFRAME does. The benchmark cases `crs-001` …
  `crs-012` (`benchmarks/crs/`) check positions to 1 cm; the tests of
  `ohl-crs` check positions and ellipsoidal heights to 1 cm.
- **Projection changes within one datum** (e.g. WGS84 ↔ UTM) follow the
  projection formulas (benchmark case `crs-013`, checked to 1 cm).
- **Datums that need distortion grids** (LV03 ↔ LV95, NAD27 ↔ NAD83, …) are
  approximated by their Helmert parameters; a PROJ-based plugin with grid
  files can provide them behind the same interface.
- With heights kept, a round trip through another datum returns within
  a few millimetres (about 1 mm in the tests; the datum shift's height
  change is dropped each way).
