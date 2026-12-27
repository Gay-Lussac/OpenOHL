# Height model: a terrain background

*Built 2026-12-15, in active development — not approved yet.* A national
or regional height model (a digital terrain model delivered as GeoTIFF
height tiles or ESRI ASCII grids, e.g. a national 2 m model) is imported
once into the project as **one terrain background with automatic levels
of detail**: shaded in the **3D view** (finer near the camera, coarser
far away) and drawn as a **shaded relief under the plan view**, both
from the same tiles kept in the project. It shows where the line runs
in its landscape.

**A background only.** It never becomes the ground: clearances,
profiles, placing structures and every other check keep reading the
project's own ground (the terrain surface, the LiDAR ground). It works
offline from files already downloaded; OpenOHL downloads nothing.
Theory: [The height model](../theory/terrain.md#the-height-model).

## Import a height model

**File › Import › Height model…**

![The Import a height model window on the example project: a folder of four height files given, full detail within 2 km of the line, coarser beyond (a height every 40 m) within 50 km, and the estimate before Run: about 980 kB added, about 1 s, 14 tiles of which 9 at full detail](../images/terrain/height-model-import.png)

| Control | What it does |
|---|---|
| **Add a folder…**, **Add files…** | The height files: `.tif`/`.tiff` (GeoTIFF: 32/64-bit floats or 8/16/32-bit integers, deflate, LZW or none, in strips or tiles, one band) and `.asc` (ESRI ASCII grids). A folder's files are taken, and those one folder down. Their headers are read at once (the estimate below). LZW tiles whose chunks lack their end code (some producers leave it out) are read too, chunk by chunk. |
| **Full detail within … km of the line** | The files' own grid is kept within this distance of the line's alignments, and of the spans of structures that have no alignment within 50 m (how many is said); 2 km by default. |
| **Beyond: coarser, a height every … m** | Beyond it, only the levels from this spacing on (16 m from 2 m files by default). |
| **everywhere the files reach** / **else within … km of the line** | How far the coarser levels reach (50 km by default). |
| **Estimate** | Before **Run**: the files read, about how much the project grows and how long it takes, at rates measured (below; on a slower computer it takes longer). |
| **Run** | Imports in the background; under the window its stage, a bar of the bytes read, the time so far and left, and **Stop** ([While it runs](terrain-surfaces.md#while-it-runs-progress-and-stop)). **Stop keeps nothing**: the project is as it was. |

**The files must agree:** one sample spacing, their samples on one grid
(not shifted by part of a sample), north-up, square samples, one
coordinate system. Otherwise the import is refused with the reason
(resample or convert them first, e.g. with GDAL). The system is read from
the GeoTIFF keys or a `.prj` file next to the file; **a file naming
another EPSG system than the project's is refused**; files naming none
are taken to be in the project's system. Tiles may be of different years
and sizes: where they overlap, the file last in name order wins (the
newer year when the names start with it). No-data samples (the GeoTIFF's
no-data value, the grid's `NODATA_value`) stay holes.

**What is kept:** heights at 1 cm, losslessly compressed, in tiles of
256 × 256 cells with a pyramid of levels (each level every second sample
of the one below). A new import replaces the project's height model.

### From the command line

The same import without the window (for a script, or a whole country's
files): the same estimate first, then the tiles. OHL-Design shows the height
model when the project is opened the next time.

```bash
ohl project import-height-model line.ohl heights/ --dry-run   # what would be read and kept
ohl project import-height-model line.ohl heights/             # full detail within 2 km, every 8th sample to 50 km
ohl project import-height-model line.ohl heights/ --near 1 --far-level 4 --far 20
ohl project import-height-model line.ohl heights/ --everywhere  # the coarser levels as far as the files reach
```

### Measured

On an Apple M1 Max (8 reading threads, the files on its internal disk),
a 2 m national height model, about 8 300 km², tiles of 1 km (LZW float
GeoTIFF, 9.4 GB in all), around a line in the mountains:

| Import | Files read | Tiles kept | Project grows by | Time | Memory at most |
|---|---|---|---|---|---|
| full detail within 2 km, 16 m to 50 km (the default) | all 8 279 | 1 549 | 110 MB | 13 s | 240 MB |
| full detail everywhere | all 8 279 | 43 044 | 2.7 GB | 34 s | 540 MB |

The time is mostly reading the files (all of them in both cases: the
coarser levels are made from every file within 50 km). The estimate
before **Run** uses rates fitted to these two imports (750 MB of files
read and 2 000 tiles written a second, 70 kB a tile): it said 13 s and
108 MB, and 34 s and 3.0 GB. Opening the project
reads the height model's list of tiles only (2 ms after the first
import, 40 ms after the second); the project's opening time did not
change (11.5 s with it, 11.6 s without). In the 3D view the height model drew about 2.2 to 2.6 million
triangles (19 to 22 tiles) and a frame took 2.0 ms instead of 1.7 ms;
panning the plan view took 2.5 ms a frame at most while tiles were
shaded (the [frame benchmark](../development/performance.md), the
project's views whole and up close).

## How it is drawn

**Project › Terrain › Backgrounds** lists it with its spacing and its
lowest and highest heights:

- **Height model** — shows or hides it in both views (also in the Layers
  panel's *Backgrounds* group); **in the 3D view**, **in the plan view**
  each on its own;
- **Sun from … at …** — the sun's direction (clockwise from north; 315°,
  the north-west, by default) and height above the horizon (45°);
- **coloured by height** — a tint from green (lowest) through ochre and
  grey to white (highest), else grey;
- **slopes ×** — steepens the slopes for the shading only (1 by
  default); the 3D view's vertical exaggeration is its own;
- **Remove…** — removes it from the project (asked first).

These are **display settings, remembered on this computer**, not in the
project: changing them imports nothing again (the tiles are shaded
again as they are drawn).

![The 3D view of the example project with an invented height model: the line in a valley floor, the slopes rising away from it shaded from the north-west and tinted by height](../images/terrain/height-model-3d.png)

**3D view.** Tiles are read and meshed in the background as the view
needs them, the coarsest first; the tile whose error looks largest on
the screen is refined first, while it looks larger than the error
allowed (2 px) and within the **height model budget** (3 million
triangles); both on the [Level of detail page](desktop-app.md#the-level-of-detail-page).
Twice the budget is kept on the graphics card at most. Seams between
levels are closed by skirts. It is drawn **1 m lower** than its heights
so that the project's own ground and LiDAR points are drawn over it
near the line without flicker.

**Plan view.** The relief is shaded per tile at the level of the zoom
(its samples not finer than a screen pixel), under the orthophotos and
maps (hide those to see it alone). Tiles are read and shaded in the
background: while they are, the coarser ones are shown.

![The plan view of the example project zoomed out to 3.5 km with the orthophotos hidden: the relief of the invented height model under the line, its gullies lit from the north-west](../images/terrain/height-model-plan.png)

## Other actions

- **Changing the project's coordinate system** (a new project in the
  other system): the height model is left out of the new project, and
  the message says so; import it again in the new system.
- **Exports** (`.ohl.json`, LandXML, drawings): it is never exported;
  it is not part of the line.
- **Servers**: a server keeps lines, not backgrounds; the height model
  stays in the project file it was imported into, and a copy made by
  **File › Connect to…** has none (import it there if wanted).
  **Join routes from another project** takes the other project's routes,
  never its backgrounds or height model.
