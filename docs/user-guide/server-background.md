# The terrain background of a network's server

*Built 2026-12-27, in active development — not approved yet.* Aerial
photos and a height model of the whole area of a network, kept on the
server in tiles: coarse everywhere, in full detail in a corridor around
the lines. Built are: **making the tiles**, **handing them out**, with the
[web viewer](server.md#web-client) drawing them in its plan and its 3D view, and
the photos [in OHL-Design's plan view](#in-ohl-design). Its 3D view
comes after (roadmap O50).

**A background only.** Nothing is measured on it and no check reads it:
clearances keep reading each line's own ground.

**Nothing is downloaded.** You bring the files, already on the server's
disk, as for OHL-Design's [height model](terrain-height-model.md). Look
at their terms: many offices give theirs free of charge and ask to be
named (`--photo-credit`, `--height-credit`).

## Make the background

On the server's own computer, beside the running server or before its
first start: with the command below, or in [a window of
OHL-Server](#make-the-background-in-ohl-server) where that app hosts the
network. Both do the same.

```sh
ohl network background import /var/lib/ohl/country.ohlbg \
    --photos /data/photos-10cm /data/photos-2m --heights /data/heights-2m \
    --photo-credit "© the office that made them" --dry-run
```

`--dry-run` says what would be made; without it the same is said, then
it runs. The lines come from the network's database (`OHL_DATABASE_URL`
or `--database`): their alignments, and where structures
have no alignment within 50 m, the spans between them. It says how many
such structures there are.

| Option | Default | What it does |
|---|---|---|
| `--photos PATH…` | — | Aerial photos: GeoTIFF, or TIFF, JPEG, PNG with a world file, north-up; files or folders (and one folder down). Several sets of different pixels go in together: the fine one is used near the lines, the coarse one elsewhere. Of two pictures of the same place and size, the last in name order is taken (the newer year when the name carries it). |
| `--heights PATH…` | — | Heights as for OHL-Design: GeoTIFF heights or ESRI ASCII grids, [one spacing and one grid](terrain-height-model.md#import-a-height-model). |
| `--corridor KM` | 1 | Width of the strip in full detail, half on each side of the lines; in whole squares of about 200 m, so at least that wide. |
| `--everywhere` | off | Full detail as far as the files reach. |
| `--beyond M` | 2 | Outside the corridor: photo pixels of about this size, heights not closer than this. Heights every 2 m are kept everywhere. |
| `--along PROJECT` | — | The corridor around the lines of a project file instead of the network's; repeatable. |
| `--quality N` | 85 | JPEG quality of the photo tiles. Lower takes less room and shows it. |
| `--photo-credit`, `--height-credit` | — | Who made them, shown with them. |
| `--dry-run` | off | Says what would be read and made, writes nothing. |

`ohl network background show FILE` says what a file holds, level by
level; `remove FILE --photos` (or `--heights`) empties it.

### Make the background in OHL-Server

![The window with its fields filled in, and what the files give: the room and the time above, the details below](../images/ohl-server/ohl-server-tiles.png)

1. Open it with **Make…** beside *Terrain background* on the start page, or
   with **Terrain background…** in the top bar while the app hosts. The
   lines are read from the database named on the start page.
2. Name the **background file**, add **aerial photos**, **heights** or both.
3. **Look at the files.** Below the fields it says how much room the tiles
   take and how long it lasts, then the details. Nothing is written yet. A
   change of a field asks for another look.
4. **Run.** The bar shows how far it is and about how long it still takes.
   The server goes on beside it.

| Field or button | Default | What it does |
|---|---|---|
| **Background file**, **Choose…** | the one on the start page | The file the tiles go into (`.ohlbg`). One that is there is added to. |
| **Aerial photos** | none | As `--photos`. **Add files…**, **Add a folder…** (its files and those one folder down), **Remove**, **Clear**. |
| **Heights** | none | As `--heights`. They replace the heights already in the file. |
| **Corridor** | 1 km | Width of the strip in full detail around the lines. **full detail everywhere** goes as far as the files reach, for everybody on the network, and takes far more room and time. |
| **Beyond it** | 2 m | Outside the corridor: photo pixels of about this size, heights not closer than this. |
| **Picture quality** | 85 | JPEG quality of the photo tiles. Lower takes less room and shows it. |
| **Photos by**, **Heights by** | empty | Who made them, shown wherever they are drawn. Empty: as it is in the file. |
| **Look at the files** | | Reads the files' places and sizes and tries a few pictures. Greyed until there are files and a file name. |
| **Run** | | Makes the tiles. Greyed where the disk has not the room, or nothing is left to do. |
| **Stop** | | Ends it after the pictures being read. [What is kept](#stop-and-go-on). |
| **Close the window** (Escape) | | It goes on. The button in the top bar says how far it is and opens the window again. |
| **Cancel** | | Closes the window; nothing is written. |

![While it runs: the bar, and Stop](../images/ohl-server/ohl-server-tiles-running.png)

At the end it says what was made and which pictures could not be read. The
file is then named on the start page if none was. A server that was
started with this file hands them out from then on (a web page already open:
once it is loaded again); otherwise start it again. While the app hosts a
server, the tiles are made by two threads only, to leave the rest of the computer to the
edits. On a computer with ten cores that takes about three times as long. For a
whole country, start the app without hosting. Closing the app while tiles are made asks first.

### Before it runs

It says how many files it reads, how many tiles it makes, **how much
room they take and how long it takes on this computer**. For the photos
both are measured, not taken from a table: it decodes and encodes a few
of your own pictures first, some seconds. **It refuses** when the disk
has not that much room with 5 GB left over, and stops by itself if
something else fills the disk meanwhile.

### Stop, and go on

Ctrl-C (**Stop** in the window) stops it at any time. **The photo tiles made are kept**, and the
same command goes on where it was; so it does after a power cut. In the
window, look at the same files again and **Run**. The same command also adds what is new:

- **further pictures or a newer year**: only those are read, and their
  neighbours where a tile lies on both;
- **further lines, or a wider corridor**: only the pictures along them.
  A narrower corridor removes nothing: make a new file for that.

A picture that cannot be read is named at the end, its place stays empty
or coarse, and the next run tries it again. The heights are made in one
go: stopped, they are made anew.

### How much it takes

Measured with eight invented pictures of 1 km × 1 km with pixels of
10 cm, on a computer with ten cores busy with other work: 1.6 GB of
pictures gave a file of 126 MB for the corridor in 4.6 s, and of 207 MB
everywhere in 6.2 s. It had said 129 and 207 MB, 3.7 and 4.6 s: on a busy
computer it takes longer than said.

**Reckoned from that, not measured**, for 6 700 km of lines in a country
of 41 000 km². The room depends on what the pictures show; the second
figure takes tiles as large as an office's own files are (60 MB a km²).

| | Room | Time |
|---|---|---|
| Photos of 10 cm in a corridor of 1 km | 200 to 650 GB | 2 to 3 hours; more from a slow disk: 900 GB are read |
| Photos of about 2 m everywhere | 4 to 13 GB | minutes |
| Heights every 2 m everywhere | about 14 GB | about 3 minutes |

## Hand it out

Start the server with the file:

```sh
ohl network serve … --background /var/lib/ohl/country.ohlbg
```

or name it in **Terrain background** of
[OHL-Server's host mode](ohl-server.md#host-mode). Only who starts the
server names the file; nobody connected can. The server only reads it, by
threads of their own, beside the edits.

- **The file can come later, or change.** The server looks at it every ten
  seconds. Another file put in its place is told to everybody connected, and
  their views are drawn anew. Tiles added to the file that is there (further
  pictures, a newer year) go to whoever asks from then on; a page already
  open shows them once it is loaded again.
- **Missing or damaged, the server runs on without it** and says why, in its
  log and in OHL-Server under **Operations › Settings** (*background*). A
  tile that cannot be read is left out and counted there.
- **A file of a project** (`ohl serve`) hands out no background.

### In the web viewer

Under **Display**, once the server has a background:

- **Terrain background** shows or hides it (remembered in the browser).
- **Plan:** the aerial photos under the lines, a little darkened so that
  the lines stand out. Heights alone are not drawn
  in the plan.
- **3D:** the ground, with the photos over it, or in grey without photos. It
  needs WebGPU; without it the lines are drawn as before, and the text under
  the tick says so.
- **Who made the photos and heights** (`--photo-credit`, `--height-credit`)
  stands in the picture's corner as long as they are drawn, so it is on
  every screenshot too.

![The 3D view: the line over the ground with the photos](../images/ohl-server/web-viewer-background-3d.png)

![The plan with the photos under the line](../images/ohl-server/web-viewer-background-plan.png)

*An invented line and landscape. Whose photos and heights they are: bottom right.*

Moving never waits: the coarse tiles come first, and a place whose sharp
tile is still on its way shows the next coarser one. What left the view is
no longer sent. The line under **Detail** says how many pieces are drawn
and how many are on their way.

### In OHL-Design

In a project joined on a network whose server has aerial photos, they lie
under the **plan view**: above the shaded height model, below the project's own
orthophotos. **Project › Terrain › Backgrounds › Server's aerial photos
(plan)** (also in the Layers panel's *Backgrounds* group) shows or hides them;
they are shown at first. Greyed out, its hover text says why there are none.

![The plan view with the server's photos under the line; top right, whose they are](../images/ohl-server/server-photos-plan.png)

*An invented line and landscape.*

- **For looking at only.** No check, no ground clearance and no export of
  terrain reads them, the photos or the heights. The view's upper right corner says so, and whose they are.
- **Only the server you joined is asked**, on the connection that is there.
- **Moving never waits.** A place whose sharp tile is on its way shows the
  next coarser one. Very far out, where a photo would be a few pixels, none is drawn.
- **Not drawn in another coordinate system** than the project's: the hover text
  says so.

**In the 3D view** the photos lie over the ground:
**Project › Terrain › Backgrounds › Server's photos on the ground (3D)**. It is **off** at first:
every frame takes about 1 ms longer with it on a fast computer (3.5 instead of 2.5 ms on a country of 12 000 structures;
[measured](../development/performance.md#the-servers-photos-in-the-views-2026-12-27)), and more on one with a small graphics
chip, which was not measured. Switch it on where the view stays fluid. The photos of the plan view cost nothing measurable: they are on.

![The 3D view: the line over the project's own ground, the server's photos over the land around it; top right, whose photos and heights they are](../images/ohl-server/server-photos-3d.png)

*An invented line and landscape.*

- **Over which heights:** the project's own [height model](terrain-height-model.md) where it has one (the photos
  end where that ends), else the server's heights. The height model's own shading
  is not drawn meanwhile; it shows through where there is no photo.
- **The project's own ground is always in front.** It is what checks use, so it is never covered: the photos
  lie 1 m below their heights, and under the project's ground at least 1 m below that. Where the two
  heights differ, the photos' ground is lowered there by the difference: near by, a step along the edge of
  the project's ground, as high as the two differ. Far away one cell of the photos' ground is wider (some tens of metres),
  and the step with it: a shallow trench along the line. It is of the picture only.
- **Moving never waits**, as in the plan view. Until the first tiles are there the view draws the ground as without photos. After a change of
  the project's ground the photos' ground follows a moment later.
- **The panels of cuts** do not draw them.
- **The graphics card's memory** used for it is fixed: 160 MB, half of that on a small one. Where the graphics card cannot
  draw them, the program says so once and the view stays as without them.

**What you looked at is kept on this computer**, in OpenOHL's own cache
folder, readable by you only, never in the project, an export or a package:
up to 5 GB unless [set otherwise](#the-tiles-kept-on-this-computer), the tiles used least recently go first. The server is still asked for every tile
and says whether the one kept here is still the right one; it is then not sent again.

- **A tile you may no longer see** is deleted here as soon as the view asks for it,
  with all sharper ones below it. Sharp tiles that an exported working set could still show are asked
  about each time you connect, looked at or not. When the server has another
  background file, the tiles of the one before are deleted.
  Where that cannot be done at once (another program holds the file, the disk is full) it is
  tried again until it is, and nothing of those places is shown meanwhile.
  When the server says that you are no longer a user of its network, all its tiles are deleted
  here as you try to join.
- **Without the server** the photos are drawn only in a [working set exported for
  offline work](offline-working-set.md) with OHL-Design on this computer: the sharp ones inside its
  area, the coarse ones everywhere, as far as you looked at them before. The
  next connection says what you may still see. **A computer that never connects
  again keeps them.** An export made by the command line, or carried to
  another computer, has none.
- **A damaged file** of tiles is put aside and a new one made. Two running
  copies of OHL-Design share the file.
- **No sheet, table or picture that the programs write has them:** plans and sheets draw the
  project's own [orthophotos and maps](backgrounds.md) only.

#### The tiles kept on this computer

**Project › Terrain › Backgrounds › Server's tiles kept on this computer**, and the same at the end of
[Calculation options](calculation-options.md#disk-every-project-this-computer):

| Control | Unit | Default | Allowed | What it does |
|---|---|---|---|---|
| **Server's photos and heights kept, at most** | GB | 5 | 0.1 to 1000 | The room they may take, for every server and project together. Beyond it the least recently used go. Lower: less of the disk, and more is sent again when you look at it. Higher: larger areas stay. Taken when you let go of the mouse or press Enter; kept for every project on this computer. |
| **Default** (shown when another is set) | | | | Back to 5 GB. |
| **Empty**, then **Empty: sure** or **Keep** | | | | Deletes every tile kept, of every server and user. Joined to a server, the views fetch theirs again. A working set exported before shows no photos any more until you export it again. No project is changed. |

Below stands what they take now (looked at every 2 seconds while this is shown), and, in the colour of
warnings, what there is to say:

| It says | What it means |
|---|---|
| *Nothing can be kept now: …* | The file cannot be opened or made (another program holds it, no right to the folder). The photos are drawn as the server sends them, and sent again the next time. |
| *The tiles kept: the file was damaged or not ours: it was put aside, a new one made.* | Nothing to do. The file put aside is deleted at a later start, or by **Empty**. |
| *The tiles kept: no more tiles are kept: the disk has less than 5 GB left.* | What is there stays and is used; new ones are drawn only. Free some of the disk, or empty them. |
| *Not emptied yet: …* | Another program holds the file. It is tried again until it is done. |

### Who sees what

| | Who |
|---|---|
| The coarse tiles (photo pixels of `--beyond`, heights every 2 m) | everybody who may join the network, everywhere |
| The sharper ones in the corridor | who sees a line within half the corridor's width of them |
| The levels, the grid, the names in the credits | everybody who may join |

What a user sees of the lines comes from the network's
[rights](server.md#rights-on-a-network-phase-7-in-active-development); a
change of the rights counts at once, a line moved or added within a minute and
a half. A sharp tile a user may not see is answered exactly like one that does
not exist, so nobody learns from it that a line runs there. One thing cannot be hidden:
**a sharp tile near a line they see may be there because of another line.**
With `--everywhere` the sharp tiles are for everybody.

### Limits

At most 256 tiles in one request, 24 MB a second and 1 MB waiting for each
client, two tiles read at once for all. Clients take turns, tile by tile,
and tiles give way to edits on the same connection.

## Where it is kept

In one file of its own (`.ohlbg`), not in the database: the network's
backups stay small, and a lost background is made again from the
pictures. Leave it out of the server's backups, or copy it once. Put it
on a disk with room to grow; it may be another one than the database's.
How it is laid out: [the tiles](../theory/terrain.md#aerial-photos-in-tiles)
and [the data model](../development/data-model.md).

## What is left out

- **Heights closer than 2 m in the corridor** beside others elsewhere:
  the height files must have one spacing. Files every 0.5 m work, kept
  as they are in the corridor and every 2 m beyond.
- **Turned pictures** and pictures in another coordinate system are
  refused: convert them first.
- **ECW files**: convert them to GeoTIFF first, as for
  [orthophotos](backgrounds.md#import-orthophotos-or-maps).
