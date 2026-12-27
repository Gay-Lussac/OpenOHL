# The terrain background of a network's server

*Built 2026-12-27, in active development — not approved yet.* Aerial
photos and a height model of the whole area of a network, kept on the
server in tiles: coarse everywhere, in full detail in a corridor around
the lines. Two of three steps are built: **making the tiles**, and
**handing them out**, with the [web viewer](server.md#web-client) drawing
them in its plan and its 3D view. OHL-Design comes after (roadmap O50).

**A background only.** Nothing is measured on it and no check reads it:
clearances keep reading each line's own ground.

**Nothing is downloaded.** You bring the files, already on the server's
disk, as for OHL-Design's [height model](terrain-height-model.md). Look
at their terms: many offices give theirs free of charge and ask to be
named (`--photo-credit`, `--height-credit`).

## Make the background

On the server's own computer, beside the running server or before its
first start:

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

### Before it runs

It says how many files it reads, how many tiles it makes, **how much
room they take and how long it takes on this computer**. For the photos
both are measured, not taken from a table: it decodes and encodes a few
of your own pictures first, some seconds. **It refuses** when the disk
has not that much room with 5 GB left over, and stops by itself if
something else fills the disk meanwhile.

### Stop, and go on

Ctrl-C stops it at any time. **The photo tiles made are kept**, and the
same command goes on where it was; so it does after a power cut. The
same command also adds what is new:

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
  seconds and tells everybody connected. A tile already drawn stays as it
  was until the page is loaded again when the file changed on the same
  grid (a newer year's pictures).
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

### Who sees what

| | Who |
|---|---|
| The coarse tiles (photo pixels of `--beyond`, heights every 2 m) | everybody who may join the network, everywhere |
| The sharper ones in the corridor | who sees a line within half the corridor's width of them |
| The levels, the grid, the names in the credits | everybody who may join |

What a user sees of the lines comes from the network's
[rights](server.md#rights-on-a-network-phase-7-in-active-development); a
change of the rights counts at once, a line moved or added after a minute at
most. A sharp tile a user may not see is answered exactly like one that does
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
