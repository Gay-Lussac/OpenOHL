# Staking table

*Built 2026-11-14, in active development (not approved yet); **Request:** "can
you go ahead and make a staking table".* *Stakes, legs and guys built
2026-12-12, in active development (not approved yet).* The staking table
lists what a survey crew needs to **set the structures out on site**:
where each structure stands along its alignment and in coordinates, the
ground there, which way it faces, and — for a lattice tower whose type is
modelled to its feet — where each foot goes; the **points staked** at
each structure (hubs, reference stakes, feet, guy anchors, the
alignment's points); each **leg's and guy's length to the ground** with
the **extension to choose**; and a **printable sheet per structure**. It
is read from the line as it is and the project's ground; nothing in the
model changes. Implemented in `crates/ohl-line/src/staking.rs`
(`ohl_line::staking`), `crates/ohl-construction/src/stakes.rs`,
`legs.rs` and `staking_report.rs`, the window
`crates/ohl-app/src/staking.rs` and `ohl staking`.

## Opening it

1. Open the project (or a line file) with its structure library and,
   for the ground columns, a terrain surface (the project's active
   surface).
2. **Project › Structures › Staking table…**. It is computed at once, in the
   background. After edits, **Run** (bottom left) computes it again; a
   banner says when the line or the ground changed since.
3. Set the [settings](#settings) (the reference stakes, the reveals of
   the feet) and **Run** again when they changed: the window says so.
4. Choose a tab: **Structures**, **Feet**, **Stakes**, **Legs**,
   **Extensions** or **Guys**. **Export CSV…** writes the rows shown;
   **Full report (CSV)…** writes every row with every field, as the
   command line does. **Search** filters the rows; **Group by** groups
   them (by alignment, for instance). **Notes** under the table say what
   each column holds and what was assumed.
5. **Sheets (HTML)…** writes a [sheet per structure](#a-sheet-per-structure).

The **(?)** beside the window's first sentence explains every column;
**Staking table: user guide ↗** opens this page. The footer says how long
the last run took; while it runs, a bar shows the structures done and the
time left, and **Stop** keeps the previous results.

![The Staking table window on the synthetic example: one row per structure and alignment, with its station, offset, line angle, spans and coordinates](../images/plans/staking-structures.png)

## Structures

One row per structure **and alignment**, alignment by alignment in
station order. A structure on two alignments (the Y pylon where a branch
leaves) is listed on both, with its station on each. Structures on no
alignment come last, without a station (the notes count them).

| Column | What it is |
|---|---|
| Alignment | The alignment's name; *(no alignment)* for a structure on none. |
| Structure, Type, Ext. | The structure, its type and its height extension (empty for an untyped structure). |
| Station (m) | The horizontal distance along the alignment to the structure's centre projected onto it. |
| Offset (m) | The horizontal distance of the centre from the alignment, **positive to the right looking ahead**. A structure standing on an alignment point has 0. |
| Line angle | The angle the line turns at the structure, between its back span and its ahead span in plan: **R** turning right, **L** turning left; 0 at the ends of the alignment and for a structure off the alignment's run (beside it: a connection, a termination). |
| Back span, Ahead span (m) | The horizontal distances to the structures before and after it along the alignment's run (empty at the ends, and for a structure off the run). |
| Easting, Northing, Elevation (m) | The structure's **centre at the ground as placed** — the point the structure is given at. |
| Ground (m) | The project's terrain surface under the centre; empty where there is no surface. |
| Above ground (m) | Elevation − Ground: 0 when the structure stands on the terrain; otherwise how far it was placed above (+) or below (−) it — worth checking before staking. |
| Height adj. (m) | How far the type's feet stand above that point: the foundations' reveal set on the structure. |
| Bearing (°) | The direction **ahead** along the line, degrees clockwise from grid north (0–360). The cross-arms are square to it; at an angle structure the structure is turned to the bisector, so the bearing is that of the bisector. |

## Feet

![The Feet tab: the four feet of each lattice tower, with their legs, offsets in the structure's axes, coordinates and the ground under each](../images/plans/staking-feet.png)

For every typed structure whose type is modelled to its feet — its
**supported joints** (detail level 3, [Structure libraries](structure-library.md#detail-levels))
— one row per foot, with the structure's extension applied: an
extension's own joints carry the feet, and a **leg extension** lowers its
leg ([Extensions and leg extensions](structure-library.md#extensions-and-leg-extensions)). A type without supported
joints (levels 1 and 2, a pole) gives the centre only; the notes count
those structures.

| Column | What it is |
|---|---|
| Structure, Joint | The structure and the joint of its type. |
| Leg | **A** right-ahead, **B** left-ahead, **C** left-back, **D** right-back — the quarters the leg extensions name; empty for a foot on an axis (a pole's). |
| Right, Ahead (m) | The foot's offset from the structure's centre in the structure's axes. |
| Easting, Northing, Elevation (m) | Where the foot is: the structure's centre, raised by its height adjustment, its type placed with its orientation and extension. |
| Ground (m) | The terrain under the foot. |
| Above ground (m) | Elevation − Ground: how far the foot stands above (+) or below (−) the ground there. On sloping ground the four feet differ: this is where leg extensions or foundation heights are chosen. |

## Settings

| Setting | What it does | Effect, time |
|---|---|---|
| Reference stakes: **left**, **right**, **ahead**, **back** (m) | The distances of the four reference stakes from the hub; 0 leaves a stake out. Defaults: 10 m left and right, none ahead or back. | Only the Stakes tab and the sheets; no time to speak of. |
| **from** structure hub / centreline hub | The point they are set from: the structure's centre, or the alignment's point at its station (the same point unless the structure stands beside the alignment). | As above. |
| Reveals of the feet: **least**, **largest** (m) | How high above the ground straight below it a foot may stand, as the foundations take it. Defaults 0 and 1 m. | Which feet are *short of the ground* or *too deep*, and the extension chosen; no time to speak of. |
| Sheets **from**, **to** | The first and last structure of the sheets, by id, in the table's order (empty: the first, the last). | Only the sheets. |

## Stakes

![The Stakes tab: at each structure its hubs, the reference stakes left and right, its feet and guy anchors, with the alignment's points among them](../images/plans/staking-stakes.png)

One row per point set out, alignment by alignment in station order (a
structure's points together, the alignment's points among them; a
structure on two alignments is staked on both):

| Point | What it is |
|---|---|
| alignment point | A point of the alignment (an angle point, an end), with the **line angle** there. |
| structure hub | The structure's centre at the ground as placed. |
| centreline hub | The alignment's point at the structure's station — the same as the structure hub unless the structure stands beside the alignment. |
| left, right reference | Left and right of the hub at the distances set: **along the line's bisector at an angle structure** (square to the line on a straight run), so the line through them crosses the hub where the structure's cross-arms lie. |
| ahead, back reference | Ahead and back of the hub along the line, square to the left and right ones. |
| foot | A foot of a typed structure, as in the Feet tab, named by its leg (A–D) and joint. |
| guy anchor | Where a guy meets the ground ([Guys](#guys)); its **Distance** is the guy's **lead**. |

| Column | What it is |
|---|---|
| Station, Offset (m) | The point projected onto the alignment, horizontally; offset positive to the right looking ahead. At an angle structure the left and right stakes have stations a little before and after the hub's (they lie on the bisector). |
| Easting, Northing (m) | Where it is, in the line's coordinate system. |
| Ground (m) | The terrain surface there (the structure hub's elevation as placed where there is none). |
| Distance (m) | Horizontal, from the structure hub. |
| Bearing (°) | From the structure hub, clockwise from grid north. |
| From ahead (°) | Clockwise from the line's direction ahead at the structure: 90 for the right stake, 270 for the left. |

A structure off an alignment's run (beside it) or on no alignment takes
its own axes for the reference stakes (the notes count them); a
structure turned more than 0.5° from the line's bisector is counted too
— its reference stakes follow the line, its feet the structure.

## Legs

![The Legs tab: each foot's reveal above the ground, how it fits the reveals set, and the leg's length to the ground along its slope](../images/plans/staking-legs.png)

For every typed structure whose type is modelled to its feet, one row per
foot (a guy's anchor is not a leg: it is in the Guys tab), with the
structure's extension as placed. A foot that does not fit the reveals
set has its reveal and fit in red.

| Column | What it is |
|---|---|
| Structure, Leg | The structure and the foot: its leg A–D and joint (a pole's base: its joint). |
| Foot (m) | The foot's elevation. |
| Ground (m) | The terrain straight below the foot. |
| Reveal (m) | Foot − Ground: how high the foot stands above the ground (negative: in the ground). |
| Fit | *fits* (within the reveals set), *short of the ground* (higher than the largest), *too deep* (lower than the least), or *no ground* (outside the surface), with why a value is missing. |
| To ground (m) | Along the leg's line — its leg member produced below the foot — from the foot to the ground: positive, the leg is that much short of the ground along its slope; negative, the foot is that much in the ground. |
| Member, Total (m) | The leg member's length, and its length to the ground (Member + To ground). |
| Batter (°) | The leg's angle from the vertical. |

How the line meets the ground is in the [theory](../theory/terrain.md#where-a-leg-meets-the-ground).

## Extensions

![The Extensions tab: per structure the extension as placed, the one to choose and why](../images/plans/staking-extensions.png)

One row per structure with legs: its **extension as placed**, the
extension **to choose** and why. Only the extensions of the type with
**the structure's own height** are tried (the same `dz`: the attachment
points, the sags and the clearances stay as they are); each lowers some
legs ([Extensions and leg extensions](structure-library.md#extensions-and-leg-extensions)).
The one as placed is kept when every foot fits; else the one fitting
nearest the middle of the reveals set; else the least deep one that
**reaches the ground with every leg** (red: *deeper than asked*, with by
how much); else **none** (red: *none reaches*, with by how much the least
short one falls short). An extension leaving a leg short of the ground
is never chosen. A different extension is a design change: apply it
(below) or set it on the structure (the [structure picker](structure-picker.md)'s
**Extension**, from Edit or the Structures table), and run the structure
checks again.

### Each leg on its own

*Built (2026-12-14), in active development, not approved yet.* A type
with a **set of leg extensions** ([A leg extension per leg](structure-library.md#a-leg-extension-per-leg))
gets each leg chosen on its own, as in practice: for each extension of
the structure's height, each foot takes from the set (or none) the
length that fits **nearest the middle** of the reveals set; where none
fits, the **least deep** length that reaches the ground; where none
reaches, the one least short (the row then *none reaches*). A leg short
of the ground is never chosen. A leg's options are worked out along its
own leg line from the extension's foot (the length's own drop, as the
type lowers it); the legs chosen are then checked with the type's own
model of the extension and legs (every foot within 1 mm) before the row
offers them. The extension with legs chosen then competes with the
plain extensions by the same rules. The legs are named by letter (A–D
by quarter), or by the foot's joint where a letter would name another
joint. **To choose** reads, for example, *(none) with leg C +0.1, leg D
+0.2*; the Feet, Legs and Stakes tabs and the row *as placed* take the
legs a structure already has. A type without a set gives the table of
before, bit for bit (measured on a synthetic country of 3 000 towers on
sloping ground: the same files, the same time, 4.5 s; with a set of four
lengths 3 % longer).

### Apply the extension chosen

![The Extensions tab with T4 picked: Apply the extension chosen, and beside it "T4: from (none) to (none) with leg C +0.1, leg D +0.2"; the table below with T2 kept and T4 to change](../images/plans/staking-apply.png)

Click a structure's row, then **Apply the extension chosen**: the
structure takes the extension and the legs chosen as **one edit**
(Edit › Undo gives the project back as it was). The line beside the
button says what it would do (*T4: from … to …*), or why it cannot: no
row clicked, nothing chosen, nothing to change, a project open
read-only, or the structure changed since the table was made (Run
again). After it the window says to **run the structure checks again**
(Checks › Compute structure loads): the legs and the extension change
the structure's model, its members' lengths, buckling and forces. Run
here again for the table with them: the structure is then kept as
placed. The 3D view draws the structure with its new legs at once; the
[internal clearances](internal-clearances.md) take them the next time
they are run.

Each leg can also be changed by hand in the structure's
[Properties](project-windows.md#properties) (**Legs**).

## Guys

![The Guys tab: each guy's length to its anchor on the ground, its lead, bearing, angle and the ground's slope there](../images/plans/staking-guys.png)

A guy is a **cable** member of the type from a joint to a supported joint
(its anchor). Its line is produced (or shortened) until it meets the
ground: the **anchor on the ground**.

| Column | What it is |
|---|---|
| Structure, Guy | The structure and the guy's member. |
| Modelled (m) | From the attachment to the type's anchor. |
| Length (m) | From the attachment to the anchor on the ground, straight. |
| Lead (m) | The anchor's horizontal distance from the structure's centre. |
| Bearing (°) | The anchor's bearing from the structure's centre. |
| Angle (°) | The guy's angle from the horizontal. |
| Slope (°) | The ground's slope at the anchor along the guy, positive rising away from the structure. |
| Note | Why the anchor was not found (no ground, the line leaves the surface). |

## A sheet per structure

**Sheets (HTML)…** writes one page with a printed page per structure
(from and to as set), printed or saved as PDF by a web browser: what the
columns mean and what is **not on the safe side** first, then for each
structure its staking row (type, the extension to choose, station,
offset, line angle, spans, coordinates, ground, the bearings of the
structure and of the line and the turn between them), a **plan sketch**
to scale with the line ahead upwards (the hub, the centreline, the
reference stakes, the feet, the guy anchors with their guys, a north
arrow and a scale), the points set out, the legs, the extensions tried
and the guys.

![A sheet's plan sketch: the line ahead upwards, the structure hub, the centreline, the reference stakes left and right, the four feet, the north arrow and the scale](../images/plans/staking-sheet.png)

## Not on the safe side

Said above the tables they concern (Legs: the first; Extensions: the
first two; Guys: the third) and on the sheets
([theory](../theory/terrain.md#legs-guys-and-stakes-on-the-ground)):

- **The ground under a foot** is taken straight below its centre: on a
  slope the foundation's downhill edge is lower. Keep the least reveal
  above the foundation's half-width times the slope, and survey each
  leg's spot before the foundations are set.
- **The structure as analysed** has the extension as placed: set an
  extension chosen here on the structure and run the structure checks
  again.
- **A guy longer than modelled** is softer than the analysis takes it:
  where the length here is much longer than modelled, analyse the
  structure with it.

## Coordinates and what is not included

- Coordinates are the **line's**, in its coordinate reference system, and
  elevations in its **height datum**; both are named in the notes. Bearings
  are from **grid north** of that system (not true or magnetic north).
- Distances are horizontal.
- **Not included**: foundation dimensions and excavation, a leg
  extension chosen per leg on its own (a type's extensions only, as
  written), and the structures of other branches. In the Feet tab
  a guyed type's anchor is listed as a supported joint; the Guys tab
  finds it on the ground.

## Without the window: `ohl staking`

```bash
ohl staking examples/synthetic-line/synthetic-line-typed.ohl.json --terrain examples/synthetic-line/synthetic-survey.csv --csv staking.csv --feet-csv feet.csv
```

It prints both tables and the notes; the options below add the rest
(without them the output is as above). The structure types come from
`--structures` (default: the project's own, else the `Structures` folder next to
the line). The
ground comes from `--terrain` (a survey file) or `--surface` (a terrain
surface of the project); for a project without either, its surface of the
checks, else the only one it keeps; else the ground columns stay empty and the command says so.
`--csv` writes the structures, `--feet-csv` the feet, `--json` the whole
table.

CSV columns — structures:
`alignment,structure,type,extension,station,offset,line_angle_deg,back_span,ahead_span,easting,northing,elevation,ground,above_ground,height_adjust,bearing_deg`
(the line angle signed, positive turning right); feet:
`structure,joint,leg,right,ahead,easting,northing,elevation,ground,above_ground`.
Empty: not there (no ground, no station).

```bash
ohl staking examples/synthetic-line/synthetic-line-typed.ohl.json --terrain examples/synthetic-line/synthetic-survey.csv --stakes --legs --stakes-csv stakes.csv --legs-csv legs.csv --choices-csv extensions.csv --guys-csv guys.csv --sheets sheets.html
```

| Option | What it does |
|---|---|
| `--stakes`, `--stakes-csv FILE` | Print the points set out, write them as CSV. |
| `--left`, `--right`, `--ahead`, `--back` M | The reference stakes' distances (10, 10, 0, 0; 0: none). |
| `--from-centreline` | Set them from the centreline hub. |
| `--legs`, `--legs-csv FILE`, `--choices-csv FILE`, `--guys-csv FILE` | Print the legs, the extension to choose and the guys; write each as CSV. |
| `--reveal-min`, `--reveal-max` M | The reveals of the feet (0 and 1). |
| `--sheets FILE`, `--sheet-from ID`, `--sheet-to ID` | Write a sheet per structure (HTML), from and to these structures. |
| `--threads N` | Threads for the legs and guys (default: half the computer's). |

CSV columns — stakes:
`alignment,structure,kind,label,station,offset,easting,northing,ground,distance,bearing_deg,from_ahead_deg,line_angle_deg`;
legs:
`structure,joint,leg,easting,northing,elevation,ground,reveal,fit,member,member_length,batter_deg,to_ground,total,meets_easting,meets_northing,meets_elevation,note`;
extensions: `structure,type,as_placed,verdict,chosen,words` (*as_placed* and
*chosen* with their legs, as in the tab: *(none) with leg C +0.1*); guys:
`structure,member,attachment_joint,anchor_joint,attachment_elevation,modelled_length,anchor_easting,anchor_northing,anchor_elevation,length,lead,bearing_deg,angle_deg,slope_deg,note`.

*Validation:* `ohl-line` `staking::tests` (stations in order along each
alignment, a span the distance between the centres, the four feet of a
lattice tower in their quarters at their distance and height, the notes
without a library or ground; bearings and legs); `ohl-construction`
`stakes::tests` (hubs, reference stakes on the bisector at an angle
structure, ahead and back, a guyed pole's anchors with their lead),
`legs::tests` (flat ground: the reveal and the length along the leg by
hand, the feet where the staking table puts them; sloping ground: the
extension changed, deeper than asked, none reaching, no ground; a guyed
pole's guys on flat and rising ground by hand) and
`staking_report::tests` (a sheet per structure); `ohl-cli`
`tests/staking.rs`; the app's `staking_table_window`.
