# Backgrounds: orthophotos, maps and drawings

Orthophotos, maps and DXF drawings (e.g. the cadastre) are kept in the
project file and drawn under the line. They are imported from **File ›
Import › Orthophotos or maps…** and **File › Import › DXF drawing…**;
**Project › Terrain › Backgrounds** shows or hides them and removes them.
Like point clouds and surfaces they belong to the project, not to the
line: they are not logged and not undone. They are pictures only:
nothing is measured on them and no check reads them. Each window's
*Title: user guide ↗* opens its section here. Built, in active
development (not approved yet).

## Import orthophotos or maps

![The Import orthophotos or maps window: the kind (orthophotos or a map), Add files and Add a folder, the files chosen, the layer name, the converter for ECW files, and Import](../images/terrain/import-orthophotos.png)

North-up images in the project's coordinate system, copied into the
project as JPEG tiles of 256 pixels with a zoom pyramid and drawn under
the plan view. The window, top to bottom:

| Control | Default | What it does, and what changes |
|---|---|---|
| **They are** — **orthophotos** / **a map** | orthophotos | The layer's kind. A **map** is drawn under the plan view like an orthophoto, and the **route and situation plans** and the **sheets' key map** take the maps first (every layer when the project has none; the sheets' plan takes the layers its template or the export names). Changing the kind changes the default layer name (*Orthophoto* ↔ *Map*) while it is not your own. The kind can be turned later in the Backgrounds menu. |
| **Add files…** | — | Adds images: GeoTIFF, or TIFF, JPEG, PNG with a world file next to them; ECW. |
| **Add a folder…** | — | Adds every image of a folder (sorted by name). |
| **Clear** | — | Empties the list (shown once there are files). |
| the list, *n file(s)* | — | The files to import (a file added twice is listed once). |
| **Layer** | *Orthophoto* (*Map* for a map) | The layer the images go into, shown or hidden as one. An image of the same name in the same layer is replaced. Must not be empty. |
| **Converter** (shown when an ECW file is listed), **Find**, **Browse…** | the last one used on this computer, else one found in the usual places | GDAL's `gdal_translate` **with the ECW driver**, which you install yourself (ECW decoding needs a licensed SDK: it is not part of OpenOHL, and GDAL's usual builds leave it out). **Find** looks in the usual places (PATH, Homebrew, QGIS, OSGeo4W). Each `.ecw` is converted into a temporary GeoTIFF (its own georeferencing, else the `.eww` world file next to it), imported, and the temporary file removed. |
| **Import** | — | Starts the import in the background (greyed out with no file, outside a project, or while another import runs). |

Under the controls the window says the project's coordinate system: *a
GeoTIFF naming another EPSG system is refused*.

**Where an image lies.** Its GeoTIFF tags, or its **world file**
(`.tfw`, `.jgw`, `.pgw`, `.wld`, or the extension with `w`): six numbers,
the pixel size and the upper-left pixel's centre. Rotated images are
refused. [Theory](../theory/terrain.md#where-an-image-lies).

![A world file's six numbers placing a north-up image: the upper-left pixel's centre, the pixel width and height](../images/terrain/world-file.svg)

**TIFF variants read**: uncompressed, LZW, deflate, PackBits and
**JPEG-compressed** TIFFs, in strips or tiled, grey, RGB or RGBA of 8 or
16 bits — and **JPEG-compressed YCbCr** TIFFs, as GDAL writes them with
`COMPRESS=JPEG PHOTOMETRIC=YCBCR` and many mapping agencies publish
their orthophotos (the JPEG tables in the file's `JPEGTables` tag, the
chroma subsampled): their strips or tiles are decoded and turned into
RGB as JPEG defines it. A TIFF of any other kind — a palette, CMYK, CIE
Lab, floating point, more bands — is refused with a message naming it
(for example *palette, 8 bits, uncompressed, in strips*) and the
workaround: convert it to a JPEG with a world file (`.jgw`), or to a
plain RGB TIFF, e.g.
`gdal_translate -co COMPRESS=DEFLATE -co PHOTOMETRIC=RGB in.tif out.tif`
(`-expand rgb` for a palette). Without a GDAL with the ECW driver,
convert ECW files once yourself (QGIS with ECW support, or the ECW
vendor's free tools) to GeoTIFF — some mapping agencies publish their
orthophotos as GeoTIFF directly.

**What the import does.** Each image is decoded whole (3 bytes per
pixel: 10 000 × 10 000 pixels need 300 MB) and cut into tiles with a
zoom pyramid (each level half the last, down to one tile; about a third
more): the plan view reads only the tiles in sight at the level of the
zoom (a coarse level first). Plain black or white tiles (no data) are
not kept. It runs in the background with a progress window; when it is
done, the window says how many images went into the layer and which were
not imported and why, and the layer is shown in the views at once — the
project stays open (the weather cases solved, the windows, the view and
the selection kept).

## Import DXF drawing

![The Import DXF drawing window: Choose a DXF file, the file chosen, the drawing's name, and Import](../images/terrain/import-dxf.png)

| Control | Default | What it does |
|---|---|---|
| **Choose a DXF file…** | — | The file (its path shown beside it). |
| **Name** | the file's name | The drawing's name in the project. Where the project has a drawing of that name, **Import** [asks first](library-editors.md#the-name-is-taken): overwrite it (no Undo), or keep both. Must not be empty. |
| **Import** | — | Imports it in the background (greyed out with no file, outside a project, or while another import runs). |

An ASCII DXF file (any version; binary DXF is refused): lines, polylines
(with their arcs), circles, arcs, ellipses, points and texts, by layer,
in their colours (the DXF colour index or true colour; BYLAYER, BYBLOCK),
at their own heights; blocks are inserted (scaled, turned, nested up to 8
deep) with their attributes. Hatches, dimensions, splines, faces and
meshes are counted and not drawn. Layers switched off in the file are
not drawn. Coordinates are taken as they are (the project's system and
units). When done, the progress window says *Drawing name: n lines, n
points, n texts on n layers*, what was not drawn (*HATCH ×3*), and the
extent (eastings, northings, heights) — check it lies where the line is.
The drawing is shown in the plan and 3D views at once (switched on even
if a drawing of that name was hidden). [Theory](../theory/terrain.md#dxf-drawings).

## Remove backgrounds

![The Remove backgrounds window: an orthophoto layer and a drawing, each with Remove…; the first asked, with Remove: sure and Keep](../images/terrain/remove-backgrounds.png)

**Project › Terrain › Backgrounds › Remove backgrounds…** lists each
orthophoto layer (*Orthophotos name (n images)*) and each drawing
(*Drawing name (n items)*), each with **Remove…**; a second click,
**Remove: sure**, removes it from the project (it cannot be undone:
import it again), **Keep** changes nothing. The views follow at once
and the window closes. A viewer sees *Read-only: nothing can be
removed.*

## The Backgrounds menu

![The Project › Terrain › Backgrounds menu: Remove backgrounds, the orthophoto layers with their kind and the drawings, each ticked, the server's aerial photos in the plan view, ticked, and on the ground of the 3D view, not ticked, the server's tiles kept on this computer, and Backgrounds: user guide](../images/terrain/backgrounds-menu.png)

**Project › Terrain › Backgrounds** (a menu of ticks: it stays open while
you tick):

| Entry | What it does |
|---|---|
| *Import: File › Import › …* | Where the imports are. |
| **Remove backgrounds…** | Opens [Remove backgrounds](#remove-backgrounds) (greyed out with none). |
| **Orthophotos and maps (plan view)** | Every image layer on or off (*Orthophotos: none* without any). |
| a tick per layer (*name (n)*) and its kind button (**orthophoto** / **map**) | The layer on or off; a click on the kind turns it (kept in the project, for everyone; maps are taken first by the plans and the key map). |
| **Drawings (plan and 3D views)** | Every drawing on or off (*Drawings: none* without any). |
| a tick per drawing | The drawing on or off. |
| **Server's aerial photos (plan)** | The photos of the network's server joined, on or off; greyed out without any ([The terrain background of a network's server](server-background.md#in-ohl-design)). |
| **Server's photos on the ground (3D)** | The same photos over the ground of the 3D view, on or off; there when the server has heights or the project a height model. |
| **Server's tiles kept on this computer** | How much of the disk they may take, what they take now, **Empty** ([The tiles kept on this computer](server-background.md#the-tiles-kept-on-this-computer)). |
| **Backgrounds: user guide ↗** | This section. |

What is shown is yours (remembered on this computer, like the other view
choices); both kinds are shown when a project opens.

- **Orthophotos** are drawn in the **plan view** only.
- **Drawings** are drawn in the **plan view** (texts from 6 pixels high,
  turned as in the file) and in the **3D view** at their own heights —
  nothing is draped on the ground: a 2D drawing (heights 0) lies at
  height 0. Texts are not drawn in 3D. Their levels of detail:
  [Level of detail](desktop-app.md#level-of-detail).

**Reproject project** (Project › Terrain › Coordinate system) moves the
drawings with the project; orthophotos would need resampling, so they are
left out of the new project: import them again in the new system
([Reproject project](coordinates.md#reproject-project)).
