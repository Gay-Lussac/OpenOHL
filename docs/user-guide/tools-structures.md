# Tools: Structures

*Built, in active development (not approved yet).* The eight tools of the
**Structures** theme place and change structures: **Add structure**
stands a new one on the line, **Place by station** stands one at a
station and offset on an alignment, **Move structure** moves one, **Replace
structure** puts another structure type in its place, **Link attachment
point** links an attachment point to a joint of its type, **Move
attachment point** moves one to another joint of its type, **Add
string** hangs a new string on a structure (or puts a spacer between two
wires), and **Add post insulator** stands a post insulator on it. This page explains each tool, its windows and every field. The
words structure, structure type, attachment point, string, wire point and
set are those of the [Glossary](glossary.md#structures). The tutorial
places structures and looks at their strings in [3. The
structures](../tutorial/03-structures.md) and [4. The set
numbers](../tutorial/04-strings.md).

## Add structure

![The Add structure window: id, type, where it stands, its orientation, and a 3D preview with a compass](../images/tools/tool-add-structure.png)

**What it is for.** Add structure stands a new structure where you
click: on an alignment point (tied to it, turned along the line) or on
the ground. Its type brings its attachment points, strings and wire
points with it.

**How to use it**

1. Hold **Add structure** (slot 6 of the default hotbar).
2. Click an **alignment point** without a structure, or the **ground**,
   in the 3D view or a cross-section (or right-click an alignment point:
   **Add structure here…**). The **Add structure** window opens.
3. Choose its **type**, check where it stands, then **Apply** (Enter).

**The window, control by control** — left column top to bottom, the
preview on the right, the tables below, Apply and Cancel at the bottom.
The same window opens from a structure's **Properties › Placement…**
(titled *Structure T3*), with **Put it on the line again** and without
*Also on other points*. Every value is in the structure's row of the
line file ([Structures](line-file.md#structures)).

![Where a new structure stands and how it is turned: from the side, the base on the ground (ticked) or at the alignment point's own height (unticked), a type's feet the height adjustment above the base; in plan, a line turning at the structure, its cross-arms (x, its right) on the bisector of the line angle and y ahead along the line, the orientation counter-clockwise from east](../images/tools/structure-placement.svg)

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | Opens this section (from Placement… too). |
| **New structure from a template…** (only with no structure type in the library) | — | — | — | Opens [New structure from a template](new-structure-from-a-template.md); this window stays open. Above it the warning that a structure without a type holds no wire until strings are added by hand. |
| **id** | — | the next after the line's last (`T7` → `T8`) | unique in the line; typed only when new | Its name in every view, table and file. |
| **type** (?) | — | the nearest structure's type; *(none: points given here)* | the library's structure types | The button opens the [Structure picker](structure-picker.md) (type and extension). The type brings its attachment points, strings, wire points, body and loads; another type changes everything hung on it (use [Replace structure](#replace-structure) on a strung structure). |
| **extension** (a type with extensions) | — | *(base)* | *(base)* or the type's extensions | A taller or shorter body: every point of the type moves up or down with it — the wires' heights, sags and clearances change. |
| **height adjustment** (a type) | m | 0 | any (negative: below the base) | How far the type's feet stand above its base (foundations): every point of the type moves up by it (drawing above). |
| **description** | — | empty | free text | Shown in Properties and the tables. |
| **soil resistivity**: **measured** and its value | Ω·m | unticked (100 when first ticked) | 0.1 – 1 000 000 | The soil resistivity at this structure. The [Line parameters](analyses.md#electrical-line-parameters) take on each span the geometric mean of its two structures' values (one measured: that one; none: the line's): the earth-return impedance changes ([theory](../theory/line-parameters.md#series-impedance)). |
| **earthing resistance**: **measured** and its value | Ω | unticked (10 when first ticked) | 0.01 – 100 000 | The resistance of its earthing to remote earth. The [Magnetic field](magnetic-field.md) (earth wires through the structures) leads the earth wires' current to the ground through it: a lower value, more current into the ground near the structure ([theory](../theory/magnetic-field.md#earth-wire-currents)). Unticked: the line's value, else 10 Ω. |
| **routes** (?) and **+ New route…** | — | those of the alignment it stands on | the line's routes; a new name | The routes it is on (the route filters of the views and tables, the route's profile). Standing on an alignment point or within 5 m of an alignment: that alignment's routes, by themselves (said under the ticks). Away from every alignment (a crossing line): tick its routes, or name a new one. |
| **Put it on the line again** (Placement… only) | — | — | — | Onto its alignment point (or the nearest free one within 5 m), turned along the line there. Refused, with the reason, when none is within 5 m. |
| **at coordinates** / **on an alignment point** | — | on the point clicked (or within 5 m of a free one), else at coordinates | — | How its place is given. *On an alignment point* is greyed when the line has none. |
| the **alignment point** list | — | the point clicked | the alignments' points (`PX — alignment #3 — E …, N …`; a point under another structure greyed) | The structure stands on the point, **tied to it**: the alignment follows the structure when it moves. |
| **base on the ground** | — | ticked when there is ground under it (new); unticked (Placement…) | — | Ticked: its base on the terrain there (z follows the ground). Unticked: on an alignment point, at the point's own height; at coordinates, the **z** typed. A base higher or lower raises or lowers every point of it. |
| **Also on other points of this alignment (n ticked)** (new, on an alignment point) | — | folded; no point ticked | the alignment's other points (those under a structure left out) | Each point with a tick, **All**, **None**, and a **Type** — *(the type above)* or another (a strain type at the angle points). Every point ticked gets a structure in the same step, tied to its point and turned along the line there. |
| **E**, **N**, **z** (at coordinates) | m | where you clicked; z the ground's | any (z only with *base on the ground* unticked) | The project's coordinates of its base ([coordinates](../theory/conventions.md#coordinate-conventions)). |
| **Orientation** (?): **along the line** | — | ticked where there is a line (new); unticked (Placement…) | — | Ticked: it faces ahead along the alignment, its cross-arms (its right, the x axis) on the bisector of the line angle there ([theory](../theory/conventions.md#coordinate-conventions)). Turning it turns every point, string and wire point with it: the wires' directions, the swing of the strings and the loads in the structure's axes change. |
| the **angle** beside it (unticked) | ° | the structure's (new: along the line) | any (counter-clockwise from east) | The direction of its right (local x, the cross-arms), counter-clockwise from east. |
| **the preview** | — | — | — | The structure in its own axes with a compass on the ground — ahead (green), right (red) and north (blue). Drag turns it, right-drag pans, the wheel zooms, a double-click fits it. |
| **a post insulator on a pedestal (post support)** (new, without a type) | — | unticked (ticked by Add post insulator on the ground) | — | Its **pedestal**, **post** and **set**: [A post on the ground](#a-post-on-the-ground-a-post-support). |
| **Points where strings hang** (?) (without a type): each point's **label**, **across**, **along**, **up**, description, **×**; **+ point** | —, m | the structure's points (a new one: mirrored across from the last, else 20 m up) | labels unique; **×** not while strings hang from it | The attachment points of a structure without a type, in its axes: across (to the right looking ahead), along (ahead), up from its base. Strings are hung on them with [Add string](#add-string). Moving a point moves its strings and the wires on them. |
| **Foot movements (measured)**: **source**, **date** | — | empty | free text | Who measured, how, and when ([Foot movements](calculation-level.md#foot-movements)). |
| each **foot**: its joint, **across**, **ahead**, **up**, **tilt right**, **tilt ahead**, **×**; **+ foot** | —, mm, ° | none | a support joint of its type, or *all (every foot alike)*; tilts −10° – 10° | What a foot did since the design (a foundation settled, a leg pushed out, a pole's base tilted). Its points move with them in the views and every rigid solve; a structure on more feet than it needs is strained by a foot moved apart, and the structure checks take the larger of with and without them ([theory](../theory/structure-flexibility.md#foot-movements)). Without a structure model only *all* (the structure moved as one body) can be taken. |
| **Foundation and ground** (Placement… only; folded, its title says what is given): **foundation**, **ground**, **confirmed for this structure** | — | none | the project's foundations and grounds | What it stands on: [Foundation and ground](#foundation-and-ground). |
| **Apply** (Enter) / **Cancel** (Escape) | — | — | Apply refused, with the reason, while a value is wrong (an id taken, a route missing) | Apply makes the structure — and those on the other points ticked, and a new route — as **one step**; Cancel changes nothing. |

**Good to know**

- With no structure type in the library the window says so: without a
  type a structure holds no wire until strings are added by hand.
  **New structure from a template…** opens that window (this one stays
  open).
- With no ground under the click, the window opens on the first free
  alignment point.
- Everything can be changed later: the strings with [Edit](tools-general.md#edit-on-a-structure),
  the placement in **Properties › Placement…**.
- **Undo**: the structure (and those on the other points ticked, and a
  new route) is one step.

## Foundation and ground

Which foundation a structure stands on, and which ground is there. In the
structure's window (**Properties › Placement…**), the part **Foundation and
ground**, or in the [Structures table](tables.md).

Status: built, in active development (not approved yet).

![The part Foundation and ground of a structure's window in an invented line: the foundation and the ground picked, how far away the ground was taken, and the tick that it is confirmed for this structure](../images/tools/structure-foundation-form.png)

1. **Open in OHL-Foundations…** (Properties, or the row's menu in the Structures table) opens
   the structure there with its loads. Make, calculate and check what it stands on
   ([OHL-Foundations](foundations-app.md)). What is saved there is kept in the project.
2. Press **Use for** the structure there: the line takes the foundation, the ground and
   whether it is confirmed, as one edit, to be undone here.

All structures of the line in one table, to see what is missing, to choose for several at once and
to run them together:
[Foundations of every structure…](foundations-of-a-line.md).

They can be [drawn under the structures](foundations-of-a-line.md#in-the-3d-view-and-the-bill-of-ohl-design)
in the 3D view, and their concrete, formwork and steel [added up](bom-and-cost.md#foundations).

Or pick them here, where they are made already:

1. Pick the **foundation** and the **ground**. The grounds stand with the nearest first.
2. Look at the ground: is it the one under this structure? Then tick **confirmed for
   this structure**.
3. **Apply**.

| Control | What it does |
|---|---|
| **foundation**, **ground** | The project's files, by the `id` each says. *(none)* takes the link away. |
| The distance | How far the ground was taken from here, measured level. *Not known*: its file gives no place, or another coordinate system than the line's. |
| **confirmed for this structure** | You looked at it. It holds for this ground and this place: with another ground it goes, and a structure moved by more than 1 m is not confirmed any more. The window then says how far away it was confirmed. |

- **An id no file says, or two files say**: nothing is taken, the window and the table
  say so, and the link stays. Never is one of two picked for you.
- **The line stays the truth.** Where it says something else by now than when a choice was made
  in OHL-Foundations, a window shows both and nothing is changed.
- **No result of the line gets out of date** by it: the wires, the clearances and the
  loads do not read it.
- **A copy** takes the foundation along, not the ground. A structure **replaced** by
  another type keeps both; check that the foundation still fits.
- Why 1 m: read from another survey the same structure lands centimetres to decimetres
  beside where it was. A structure really moved goes further. The height is left out: it
  says nothing of which ground it is on.

## Place by station

![The Place by station window: alignment, station and offset, id, type, orientation, the cursor's snap step, where it goes, then T8 in the span T1–T2 with Join the wires ticked and S1 and S2 each with one structure clamped in, Place and Cancel](../images/tools/tool-station.png)

**What it is for.** Place by station stands a new structure at a
**station** and an **offset** on an alignment, typed or clicked, instead
of where the mouse happens to be; it **moves a structure by station**
(along the alignment, or to another offset) and places **copies** of a
structure — one at a station, or **every so many metres from one station
to another**. While the tool is held, the 3D view
**snaps the cursor to the alignment** and writes the station and the
offset under it; what the window would place is drawn where it goes
(light blue: its base, a line across it along its cross-arms, its type's
outline) before you place it. A structure put into a **strung span**
**joins its wires** there: at a suspension set the wire is clamped in,
at a dead-end set the section is split in two
(*Putting a structure into a strung span*, below).

![Place by station in the 3D view: the cursor snapped to the alignment with its station and offset beside it, and the structure the window would place drawn in light blue where it goes](../images/tools/station-drawn.png)

**How to use it**

1. Hold **Place by station** (Edit › Tools, or the inventory: theme
   Structures).
2. Move the mouse in the 3D view (or a cross-section): a ring shows
   where the cursor snaps on the nearest alignment, with its alignment,
   station and offset (*main st. 0+152.0 · on the alignment*).
3. Click: the **Place by station** window opens there. Another click
   takes the station and offset clicked into the open window.
4. Type the station or the offset exactly, choose the type, check where
   it goes (the line above the buttons), then **Place** (Enter).

**Moving a structure by station**

![The Move T3 by station window: Move T3 chosen at the top, its alignment, station and offset where it stands, the orientation as it stands, the note that it is strung and stays in its sections, the warning that it is untied from its alignment point, Move and Cancel](../images/tools/tool-station-move.png)

1. With the tool held, click the **structure** in the 3D view (or
   right-click it anywhere: **Move or copy by station…**). The window opens as
   **Move *T3* by station**, at its own station and offset on the
   alignment it stands on (not snapped).
2. Type the new station or offset, or click the ground: the place
   clicked (snapped) is taken. The structure is drawn where it goes.
3. **Move** (Enter) moves it as one step.

**Copies of a structure by station**

![The Copies of T2 window: Copies of T2 chosen at the top, copies every 100 m from station 0+340 to 1+200, 7 copies, the two stations left out where T3 and T4 stand, Join the wires ticked with 7 of 7 places in a strung span, 3 not joined, and the copies listed by station in a box that scrolls, Place 7 copies and Cancel](../images/tools/tool-station-copies.png)

1. Click the structure as for a move, then choose **Copies of *T2***
   at the top of the window.
2. **One, at a station**: type the station and offset (or click the
   ground). **Every … m from … to …**: type the first station, the
   last, and the spacing; a click on the ground takes the last
   station. The window counts the copies, says which stations are left
   out (a structure standing there), and draws every copy where it goes.
3. **Place *n* copies** (Enter) places them all as one step.

![Copies of T2 every 100 m drawn in the 3D view before they are placed, each in light blue where it goes along the alignment](../images/tools/station-copies-drawn.png)

**Putting a structure into a strung span**

![The Place by station window with a dead-end type between T1 and T2: the line saying T8 falls in the span T1–T2 as a dead-end at sets 1 and 11, Join the wires ticked, and below it S1 and S2 each split in two with the names of the two parts](../images/tools/tool-station-split.png)

A new structure, a copy or a structure moved by station that stands
**in a strung span** — between two structures standing one after the
other along the alignment, with sections running from one to the
other, and within 5 m of the straight line between them in plan —
**joins the wires** of that span, in the same step as it is placed:

1. Place it as above. Under *At E …* the window says the span it falls
   in and, per section, how it is joined: *T8 in the span T1–T2: S1
   suspension at set 1, S2 suspension at set 11*.
2. **Join the wires** is ticked (it shows only where a place falls in a
   strung span). The lines under it say what each section becomes —
   *3 structures clamped in, 7 spans now (its ends and its rule kept:
   25.0 kN at 15 °C)*, or *split in 2: S1 (T1 … T8), S4 (T8 … T5)* —
   and what else changes (a clipped section back in the blocks, a
   jumper added).
3. **Place** (or Move, Place *n* copies) places the structure and joins
   the wires as **one step**. Unticked, the structure stands in the span
   and the wires pass by it, as before.

How a section is joined:

| The structure's wire point the section takes | What becomes of the section |
|---|---|
| **Suspension** (no strain string to it) | The structure's wire point is put into its points (**clamped in**): it keeps its ends, its id and **its own tension rule, unchanged** (a horizontal tension, a catenary constant, a sag in the ruling span or in a span it keeps). A **clipped-in** section goes back to the blocks, as [String wire](tools-wires.md#string-wire) does when its spans change: at the condition it was sagged to before clipping, else at its tension in the case shown (said in the window; clip it in again). |
| **Dead-end** (a strain string to it) | The section is **split in two** there: the part behind keeps its id, the part ahead takes the next free id after the line's last section (both named in the window). Each part keeps the section's cable, circuit, phase, system, bundle, tension rule, condition and method, weather, display cases, colour and columns; a sag given in a span is kept by the part holding that span, the other part takes it in its own ruling span (said). |
| **Two dead-end wire points on one attachment point** (the two sides of a tension structure) | As a dead-end: the part behind ends at the wire point facing back, the part ahead starts at the other, and a **jumper** joins them (sag 15 % of their distance, 0.3–3 m, as [Add jumper](tools-wires.md#add-jumper) makes one; change it later in its window). |

- **Which wire point takes which section**: as [Replace
  structure](#replace-structure) proposes — the same set as the
  section has at one of the span's two structures, else the same side
  (left, middle, right looking ahead) in the same height order. A wire
  point takes one section.
- **Nothing is joined at a place** (the window says why, in orange):
  when a section of the span finds no wire point on the structure (*T8
  has no wire point for section S2 (set 11 of T1, left, 26.5 m up)*),
  when a section has **span points on that span** (move or delete them
  first: their places along the span would change) or is **sagged in
  that span** (give it its sag in another span, or a tension, first). The
  structure is still placed; the wires pass by it.
- **Local wind and ice** of the span split stay on both its halves;
  those of the other spans, the span points and their spreads stay on
  their spans (in the part that holds them). Jumpers tapped and spacers
  on a span point that goes to the new part follow it.
- **Copies** every so many metres: every copy in a strung span is
  joined — several in one span in their order along it, a section split
  at each dead-end — all in the one step of the copies. The window lists
  each copy in a strung span with its station and how it is joined, and
  what each section becomes, in boxes that scroll.
- **Moving a structure that is strung already** keeps it in its
  sections, as before (said in the window); taking a structure out of a
  section, or deleting one, does not join the wires on either side —
  that is not built here.
- **Results**: the sections joined or split are solved again as after
  any edit; a part of a split section is solved as a section of its own
  (nothing solved before for the section kept for it).

**The window**

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | Opens this section. |
| **New structure** / **Move *id*** / **Copies of *id*** | — | New structure; Move *id* when a structure is clicked | Move and Copies greyed until a structure is clicked | What the window does: a new structure, the structure clicked moved, or copies of it placed. |
| **Copies**: **one, at a station** / **every … m from … to …** (copies) | — | one | — | One copy at the station, or copies every so many metres between two stations. |
| **From station**, **To station** (?) (copies every) | m | one spacing after the structure, three spacings farther (within the alignment) | as Station; either way round | The first copy's station and the last station a copy may stand at (both ends included when the spacing reaches them). |
| **Every (m)** (?) (copies every) | m | 300 | 1 – 100 000 | The distance between the copies along the alignment in plan (station equations do not change it). |
| **Alignment** (?) | — | the one clicked nearest (moving: the one it stands on) | the line's alignments with a length | The stations are along it, ahead from its first point to its last. |
| **Station** (?) | m | where you clicked (snapped) | from the alignment's first station to its last; not in a gap of its station equations | As shown along the alignment: its start station and its station equations ([Alignments table](tables.md#the-alignments-table)). What is kept is the distance from its first point. Beside it: the station as written and the alignment's first and last. |
| **Offset (m)** (?) | m | where you clicked (snapped) | −10 000 – 10 000 | Horizontal and square to the alignment: **positive to the right** looking ahead, negative to the left, 0 on it. Within 5 m the structure is on the alignment; farther it stands **beside** it, on its route by itself (a connection beside the line), not in the run of the line along it. |
| **Id** (new) | — | the next after the line's last (`T7` → `T8`) | unique in the line | Its name in every view, table and file. Copies take the next free ids after the line's last, in station order. |
| **Type** (?) and its **extension** (new) | — | the nearest structure's type; *(base)* | the library's structure types, *(none)* | The type brings its attachment points, strings, wire points, body and loads ([Add structure](#add-structure)); *(none)*: a structure without a type, its points given later in its window. |
| **Orientation** (?): **along the alignment** / **as it stands** (moving) / **given** and its angle | ° | along the alignment | any (counter-clockwise from east) | Along the alignment: it faces ahead along it, its right (the cross-arms) square to it — **at an angle point on the bisector of the line angle**. As it stands: its orientation kept. Given: the direction of its right (local x), counter-clockwise from east ([theory](../theory/conventions.md#coordinate-conventions)). Turning a structure turns its points, strings and wire points with it about its base. |
| **Cursor snaps every** (?) | m | 1 | 0.01 – 1 000 | In the 3D view the cursor goes onto the alignment when it is within 5 m of it and to the stations every so many metres as shown (an alignment point within 2 m: onto the point); farther off, the offset to every so many metres too. It changes only where a click puts the station, nothing computed. |
| the line **At E …, N …, z …** | m, ° | — | — | Where its base goes, whether on the ground (else at the alignment's height there: no ground known), how it is turned, and when it stands on an alignment point (tied to it) or beside the alignment. |
| the warning **It stands on alignment point … (tied)** (moving) | — | — | — | Moved off the alignment point it is tied to, the structure is untied: the point stays where it is, so the alignment — and every station along it — does not move. |
| the lines ***n* copies, every …** and **Left out, …** (copies) | — | — | — | How many copies, from which station to which; the stations left out because a structure stands within 1 m there (the first five named). |
| **Place all *n* (more than 200)** (copies) | — | unticked | — | More than 200 copies at once are placed only when ticked; more than 5 000 are refused (place them in parts). |
| the line ***T8* in the span *T1*–*T2*: …** (copies: one per copy, with its station, in a box that scrolls) | — | — | — | The strung span a place falls in and, per section, how it is joined (suspension or dead-end, at which set) — or why nothing is joined there (orange). *Not in a strung span*: no wire passes there. |
| **Join the wires** (?) | — | ticked | shown where a place falls in a strung span | Ticked: the sections of the span are joined at the structure as *Putting a structure into a strung span* says, in the same step. Unticked: the structure stands in the span, the wires pass by it. |
| the lines ***S1*: …** (in a box that scrolls) | — | — | — | What each section becomes (clamped in, its spans now and the rule it keeps; or split, the parts named) and what else changes (a clipped section back in the blocks, a sag taken in a ruling span, a jumper added). |
| the note **It is strung (…)** (moving) | — | — | — | A structure strung already stays in its sections when moved; taking it out of a section is not built here. |
| **Place** / **Move** / **Place *n* copies** (Enter) / **Cancel** (Escape) | — | — | greyed, with the reason in red, while it cannot be done | Place adds the structure, Move moves it, Place *n* copies adds them all, as **one step**; the window closes, the tool stays held for the next. Cancel changes nothing. |

**Good to know**

- **On an alignment point**: a station within 5 cm of an alignment
  point's, with no offset, is the point itself — the structure stands
  on it and is **tied** to it, as [Add structure](#add-structure) ties
  it (the alignment then follows the structure when it moves).
- **Refused**: a place within 1 m of a structure already standing there
  (the window says which), a station in a gap of the station equations,
  an id taken.
- **Moving**: its own attachment points, strings and wire points move
  (and turn) with it, the wires on them follow and the sections through
  it are solved again, as with [Move structure](#move-structure); a
  point linked to a joint keeps its joint. Moved more than 5 m off the
  alignment, a structure that gave itself no routes gives itself the
  alignment's route.
- **Copies** take from the structure copied its type and extension,
  height adjustment, its own attachment points, strings and wire points
  (turned with it about its base when the orientation differs), its
  description and columns; **not** what was measured or set at its own
  place (soil resistivity, earthing resistance, foot movements, local
  conditions, the ground it stands on). A copy on a free alignment point is tied to it.
- **The base** stands on the ground where the ground is known;
  elsewhere at the alignment's height at that station (between its
  points' heights). Change it later in **Properties › Placement…**.
- Where no wire passes, nothing is strung: the new structure's wires
  are strung with [String wire](tools-wires.md#string-wire); the same
  for copies (the window says so). In a strung span the wires are joined
  (*Putting a structure into a strung span*, above).
- **Undo**: the structure (and its alignment point tied) is one step;
  a move (with its untying) is one step; all the copies placed at once
  are one step — with the wires joined, the sections changed, split and
  the jumpers added in the same step.

## Move structure

![The Move structure window: E, N, z with how far each moved, base on the ground, Apply and Cancel](../images/tools/tool-move.png)

**What it is for.** Move structure moves a structure to coordinates you
type, showing it there live before you apply.

**How to use it**

1. Press **M** (or hold the tool, slot 2 of the default hotbar).
2. Click a structure in the 3D view or a cross-section (or right-click
   it anywhere: **Move…**). The **Move structure *id*** window opens.
3. Type where it goes. The views show it there at once and its wires
   are solved again as you type.
4. **Apply** (Enter) keeps it; **Cancel** (Escape) puts it back.

**The window**

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | Opens this section. |
| **E (m)**, **N (m)**, and **Δ** beside each | m | where it stands | any | The project's coordinates of its base, east and north ([coordinates](../theory/conventions.md#coordinate-conventions)); Δ: how far it moved. The views show it there as you type and its wires are solved again: the spans next to it get longer or shorter — a section in the blocks is sagged again to its condition, a clipped-in one keeps its spans' lengths, so its tensions and sags change ([theory](../theory/wirefe.md#sections-sagging-and-clamping)). |
| **z (m)** | m | its base's height | any (typed only with *base on the ground* unticked) | The height of its base: every point of it, and its wires there, move up or down with it. |
| **base on the ground** | — | unticked | — | Ticked: the base stays on the terrain wherever it goes (z follows the ground). |
| moved … horizontally | m | — | — | How far it moved in plan. |
| **Apply** (Enter) / **Cancel** (Escape) | — | — | — | Apply keeps it there as one step; Cancel puts it back (nothing changes). |

**Good to know**

- A structure being moved by another user on the server cannot be moved
  (the status bar says by whom).
- A structure tied to an alignment point takes the point along. To
  move it along the alignment instead, by station, use
  [Place by station](#place-by-station): the point stays.
- With a structure's screen open, Move structure held also drags its
  points in the 3D view: see [The structure screen](structure-screen.md).
- **Undo**: the move is one step; Edit › Undo (⌘Z) takes it back.

## Replace structure

![The Replace structure window: the old wire points with the new set for each, the attachment points and what each becomes, and what is removed](../images/tools/tool-replace.png)

**What it is for.** Replace structure puts another structure type in a
structure's place: it keeps its id, place, orientation and height
adjustment, and its wires are moved to the new type's wire points.

**How to use it**

1. Hold **Replace structure** (from the inventory or Edit › Tools ›
   Structures; or right-click a structure: **Replace structure…**; or
   **Replace…** in its Properties).
2. Click a structure. The structure picker opens on its current type,
   titled **Replace structure *id* — the new structure type**.
3. Choose the new type (and an extension), then **Choose** (**Cancel**
   changes nothing).
4. If every wire point where something ends is also on the new type,
   nothing else goes and every attachment point has a joint at its very
   place, the structure is replaced at once (the status bar says how many
   wires were rewired). Otherwise the **Replace structure *id* by
   *type*** window opens.

**The window**

The wire points of the old structure, one row each:

| Column | What it shows |
|---|---|
| **set**, **label** | The old wire point (its set number and name). |
| **side**, **height** | Left, right or middle looking ahead; its height above the base, m. |
| **ends here** | The sections, jumpers and conductor-path starts that end there. |
| **new set** | Where they go on the new type: one of its wire points (proposed: the same set, else the one on the same side in the same height order), or **none (removed)**. |

**Attachment points (*n*)**, one row per old attachment point, in a
scroll box:

| Column | What it shows |
|---|---|
| **point**, **side**, **height**, **strings** | The old point and the strings hanging from it. |
| **match** | **exact** (a joint of the new type at its very place: taken), else the **nearest** attach joint, its distance and moment arm, or *attach joints equally near: choose*, or *no attach joint*. |
| **becomes** | Your choice: the joint offered (the point stays where it is, the distance kept as its offset), another attach joint of the new type, the new type's own point of the same label, or **remove** (with what hangs only from it). |

A point kept at a distance from its joint becomes a **rigid link**: its
offset's moment is applied at the joint by the structure analysis — the
moment arm shown in **match** ([drawing](#link-attachment-point),
[theory](../theory/structures-fe.md#attachment-points-rigid-links-and-joints-on-members)).
**new set** moves the sections and jumpers to that wire point: their
spans' lengths and heights there change, and they are solved again.

Under them, **Removed or dropped with it**: everything that would go —
sections, the jumpers at them or on taps on them, their spacers, the old
structure's own points, strings and wire points, jumper clamps on wire
points the new type lacks. The sections and jumpers removed are drawn
**red** in the 3D view while the window is open.

**Replace** applies it; it waits until every attachment point has a
choice (nothing is dropped silently). **Cancel**, **Escape** or the
window's × change nothing. The window takes no Enter.

**Good to know**

- The extension is kept when the new type has one of the same name;
  otherwise the structure is placed without one, and the window (or the
  status bar) says so.
- Two old wire points onto one new one, or a set the new type lacks, is
  refused with the reason.
- **Undo**: the replacement and everything removed with it are one
  step.

## Link attachment point

![The Link A1 of T2 to joint L10B window: the sentence asking how the point goes to the joint with its distance, the (?) and the User guide button, the choice Move the point onto the joint or Keep its position with the offset x, y, z from the joint, and Link and Cancel](../images/tools/tool-link-point.png)

**What it is for.** Link attachment point links an attachment point
(where a string hangs) to a **joint** of its structure's type: onto the
joint, or where the point is — its distance from the joint kept as its
**offset**, a rigid link whose moment the structure analysis applies at
the joint ([Glossary](glossary.md#structures)).

**How to use it**

1. Hold **Link attachment point** (from the inventory or Edit › Tools ›
   Structures; or right-click an attachment point: **Link to a
   joint…**). While it is held, attachment points can be clicked.
2. Click an **attachment point** of a structure with a type. The status
   bar says how many joints it may be linked to, and its type's **attach
   joints** are ringed in the 3D view.
3. Move the pointer over a ringed joint: the offset (x, y, z in the
   structure's axes), its length and its moment arm (its length across
   the vertical) are written beside it.
4. Click the ringed joint: on the joint, the point is linked at once;
   not on it (farther than 1 mm), the **Link *point* of *structure* to
   joint *joint*** window asks how (below).

**The window** (only when the point is not on the joint; decided 2026-11-15)

![An attachment point linked to a joint: the attach joint on the cross-arm, the attachment point where the string hangs a little away from it, the offset x, y, z from the joint (the rigid link), and the moment arm — the offset across the vertical](../images/tools/attachment-offset.svg)

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| the sentence | m | — | — | How far the point is from the joint. |
| **User guide ↗** | — | — | — | Opens this section. |
| **Move the point onto the joint** | — | chosen | — | The point moves onto the joint, the strings hanging from it with it; no offset. The strings' tops, so the wire points under them and the wires, move by the distance. |
| **Keep its position (offset x, y, z from the joint)** | m | — | — | The point stays where it is; its distance from the joint, in the structure's axes (x across to the right, y ahead, z up), becomes its **offset**: a rigid link whose moment the structure analysis applies at the joint — the joint's moment grows with the offset across the vertical (its moment arm) ([theory](../theory/structures-fe.md#attachment-points-rigid-links-and-joints-on-members)). Nothing in the wires moves. |
| **Link** (Enter) / **Cancel** (Escape) | — | — | — | Link applies it as one step; Cancel changes nothing. Why a link is refused is said in the window, which stays open. |

**Keys.** **Escape**, or a click elsewhere, cancels the point chosen.

**Good to know**

- Only **attach joints** take a link. Another joint under the pointer
  says *not an attach joint: set its kind to attach in OHL-Structure*.
- A structure without a type has no joints (its points are their own);
  a wire point is not linked (it hangs from its string).
- Relinking a linked point is the same two clicks. **Unlink** is in the
  point's Properties; an unlinked point is drawn red, and until it is
  linked again its structure is checked without the loads of the strings
  hanging from it, **NOT ON THE SAFE SIDE**, which the results say.
- A linked point moved later keeps its joint; its offset follows.
- An attachment point and a joint are separate objects, even with the
  same name (a derived type's point `A1` on its joint `A1`): the joint
  is found by its id only.
- **Undo**: one step (the link and the move onto the joint together).

## Move attachment point

![The Move A1 of T2 to joint A2 window: the sentence asking how the point goes to the joint with its distance, onto the joint or its position kept at the offset, then T2 only (relink) or the type type-02 (all its structures), and Move and Cancel](../images/tools/tool-move-point.png)

**What it is for.** Move attachment point moves an attachment point of a
structure with a 3D type to another **joint** of that type (decided 2026-11-15) — for this structure only, or in the type, for all its
structures. It is the tool for a structure added with a 3D type where
there was none: its points are linked as the type links them, and here
one is moved to the joint it belongs on. The strings hanging from the
point follow it.

**How to use it**

1. Hold **Move attachment point** (from the inventory or Edit › Tools ›
   Structures; or right-click an attachment point: **Move to a
   joint…**).
2. Click an **attachment point** of a structure with a type. When
   several points are at that place, a small window lists them — each
   with the strings hanging from it and the sets of their wire points —
   and you click the one to move. The type's **attach joints** are
   ringed in the 3D view, as for Link attachment point.
3. Click the ringed joint to move it to. The **Move *point* of
   *structure* to joint *joint*** window opens.
4. Choose, then **Move** (Enter).

**The window**

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | Opens this section. |
| **Move the point onto the joint** / **Keep its position (offset x, y, z from the joint)** | m | onto the joint | shown when the point is not on the joint (farther than 1 mm) | As for [Link attachment point](#link-attachment-point): onto it (the point and its strings move there) or its position kept, its distance becoming its offset (a rigid link). |
| ***structure* only (relink)** | — | chosen | — | This placed structure's own link (the line's relink): one change of the project, undone by Edit › Undo. |
| **The type *type* (all its structures)** | — | — | refused while the type is open in OHL-Structure | The structure type's file, changed with the same edit functions OHL-Structure uses, then read again: every structure of the type follows (one that has its own link of the point keeps it); the file is saved into the project (Edit › Undo does not take it back). |

When several points are at the place clicked, a first window, **Move
attachment point — *structure***, lists them (**point** — a button per
point — and **what hangs there**: the strings and the sets of their wire
points); a click chooses the one to move, **Escape** cancels.

**Move** (Enter) applies it, **Cancel** (Escape) changes nothing.

**Keys.** **Escape** closes the chooser or the window, else cancels the
point chosen.

**Good to know**

- Only attach joints take a point; a support joint takes no strings.
- **The type**: the joint the point leaves is an attach joint only
  while attachment points are on it (2026-11-16). When the last one
  leaves, the joint goes back to its plain kind (none, or support where
  the structure stands on it) and is no longer ringed; to move a point
  back there, set its kind to attach in OHL-Structure first. *This
  structure only* changes no structure file: the type's joints keep
  their kinds.
- **The type** is refused while the type is open in OHL-Structure (its
  own copy would overwrite the change): move the point there, or close
  it first.
- **OHL-Structure is told**: a structure open there gets the new link
  of *this structure only* in its line values, and says *T7: point A1
  linked to joint 42Y (from OHL-Design)*; a point moved there reaches
  the line when the structure file is saved there, and the status bar
  here says *T7: point A1 linked to joint 42Y (from OHL-Structure)*.
  ([The line's links](structure-app.md#the-lines-links-from-ohl-design).)
- **Undo**: *this structure only* is one step of Edit › Undo. *The
  type* changes the type's file, kept in the project as a save of the
  Structure types page: Edit › Undo does not take it back — move the
  point back the same way.

## Add string

![The Add strings window: the set and shape, the new string with what it hangs from, its length and direction, and its wire point](../images/tools/tool-add-string.png)

**What it is for.** Add string hangs a new string on a structure — from
an attachment point, or below a wire point. Clicking two span points it
puts a **spacer** between two wires instead.

**How to use it**

1. Hold **Add string** (slot 7 of the default hotbar). While it is held,
   attachment points, wire points, strings and span points can be
   clicked.
2. Click:

   | Clicked | What opens |
   |---|---|
   | an attachment point | **Add strings to *structure***: one string hanging from it, its wire point 3 m straight down, at the next free set |
   | a wire point | its strings' window, with a new string hanging below it at the next free set (two tension strings from a string's wire point are made this way) |
   | a structure, or one of its strings | **Add strings to *structure***: one string from the first attachment point no string hangs from yet (a structure without points: a new point 20 m up), at the next free set |
   | a span point, then a span point of another wire in the same span | **Add spacer** (below) |

3. Set the string, then **Apply** (Enter).

**The window** is the strings window explained under [Edit on a
string](tools-general.md#edit-on-a-string), with two fields more at its
top for a new string:

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | Opens this section (Edit on a string opens [its own](tools-general.md#edit-on-a-string)). |
| **set** | — | the next free set of the structure | 1 – 9999; not one of the structure's wire points already (Apply refused) | The set number of the new string's wire point: a section or a jumper ends on it ([String wire](tools-wires.md#string-wire) picks it). |
| **shape**: **replace with…** | — | — (one string, its wire point 3 m straight down) | *One string*, *Two strings to one wire point*, *Two strings to one wire point, a string below*, *A string, two tension strings from its wire point*; the post insulators *upright*, *horizontal*, *braced* | Replaces the strings in the window by that shape, from the point clicked; then every field below is the [strings window's](tools-general.md#edit-on-a-string). A V (two strings to one wire point) holds the wire point from two sides: it swings less across the line than one string ([theory](../theory/wirefe.md#truss-elements)). |

**Add spacer.** Click a span point, then a span point of another wire of
the same span: the **Add spacer** window opens, with the fields
explained under [Edit on a spacer](tools-general.md#edit-on-a-spacer). A
bare end point gets the spacer clamp of the object templates. The first
span point again, or **Escape**, cancels. Both sections must be solved
by finite elements (not the ruling span).

**Good to know**

- New strings hang from the points the structure has; a new attachment
  point is made only when you ask for one (**+ point**) or a shape needs
  one. On a structure with a type, a new point is put on one of its
  type's attach joints.
- A new string's wire point gets a set, so a section or jumper can end
  there. For a suspension string that a jumper should pass through, untick
  its wire point's **set**.
- On a structure with a type, the strings added are the structure's own,
  over its type's.
- **Undo**: Apply is one step.

## Add post insulator

![The Add post insulator window: the post standing on the point clicked, its ratings, its jumper exit angle, its direction and length, its wire point](../images/tools/tool-add-post.png)

**What it is for.** Add post insulator (2026-11-14) stands a **post
insulator** on a structure: an insulator standing on a point of the
structure — its base, earthed — and holding a wire point at its top. A
**fixed** post holds the wire point rigidly as a cantilever (a station
post upright, a line post horizontal); a **hinged** post (a braced line
post) turns about its base and is held by a brace string to its top. How
a post carries its load and how it is checked is explained in [Post
insulators](../theory/post-insulators.md).

**How to use it**

1. Hold **Add post insulator** (Edit › Tools › Structures, or the
   inventory; put it in a hotbar slot to keep it at hand). While it is
   held, structures and their points can be clicked.
2. Click:

   | Clicked | What opens |
   |---|---|
   | a point of a structure | **Add post insulator to *structure***: an upright post standing on it, its wire point 1.5 m above, at the next free set |
   | a structure, or one of its strings | the same, on the first point no string hangs from yet (a structure without points: a new point 20 m up) |
   | the ground | **Add post support**: a new structure without a type with a post insulator on a pedestal ([below](#a-post-on-the-ground-a-post-support)) |

   The right-click menu of a structure or a point offers **Add post
   insulator…** too.
3. Choose its **shape**, set its length, direction and ratings, then
   **Apply** (Enter).

**The window** is the strings window ([Edit on a
string](tools-general.md#edit-on-a-string)) with the post's own fields:

![The post insulator shapes seen across the line: upright (a station post, its wire point straight above, down/up 180°), horizontal (a line post, level out to the side, held as a cantilever — its cantilever rating the load across its top; a jumper leaves its clamp at the jumper exit angle from the horizontal) and braced (a hinged horizontal post and a brace string from a point 1.5 m above its base)](../images/tools/post-shapes.svg)

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | Opens this section. |
| **set**, **shape** | — | the next free set; upright | as for [Add string](#add-string); the shapes **Post insulator, upright**, **horizontal**, **braced** | **Upright** (a station post): its wire point straight above. **Horizontal** (a line post): level, out to the side of the structure the point is on. **Braced**: a hinged horizontal post and a brace string from a point 1.5 m above its base to its top. 1.5 m is a length to start from: set the real one. |
| **stands on** (?) | — | the point clicked | the structure's points (and new ones) | The point its base stands on (earthed). Its load goes there with the moment of its length ([theory](../theory/post-insulators.md#its-load-on-the-structure-the-moment-of-its-height)). |
| **weight**, **wind area** | N, m² | 0 (a library post's when it names one) | 0 or more | Its own weight and the area the wind blows on: at its middle for a fixed post (a load of its base with half its length as lever), half at each end for a hinged one ([wind](../theory/wind.md#strings-objects-spacers-jumpers-posts)). |
| **ratings along it**: **compression**, **tension** | N | unticked (20 000 when first ticked) | 1 – 10⁹ | What it is rated for along its axis (its data sheet). Ticked: compared with its load in Checks › String checks (a hinged post beyond its compression is flagged in the solve too); unticked: not given (a library post's, when the string names one) ([theory](../theory/post-insulators.md#its-ratings-checked)). |
| **post insulator** | — | ticked | — | Unticked, it becomes an ordinary string (its post fields cleared). |
| **hinged base (braced)** | — | unticked (ticked by *braced*) | — | It turns about its base and only pushes or pulls: another string at its wire point (its brace) must hold it — Apply is refused without one ([theory](../theory/post-insulators.md#a-braced-post-hinged)). |
| **hinge friction** (hinged) | N·m | unticked: frictionless (100 when first ticked) | 0 or more | The moment its hinge holds before the post turns: it stays where it is given while the moment needed is at most this (stick), else turns until the moment is this (slip); the moment goes into the structure at the post's base. Frictionless: the structure's longitudinal load is **NOT ON THE SAFE SIDE** if the real hinge sticks (said in every load case) ([theory](../theory/post-insulators.md#a-pivoting-post-held-by-what-is-attached-to-it)). |
| **cantilever rating** (fixed) | N | unticked (8 000 when first ticked) | 1 or more | The load across it at its top it is rated for; compared with its bending moment at its base over its length (Checks › String checks). |
| **ice diameter** (fixed) | mm | unticked (200 when first ticked) | 1 – 2000 | Its diameter over the sheds, from its data sheet (2026-12-26). Ticked: in the cases with ice the post carries its own ice, the gaps between the sheds full of it, and the wind on the iced width; both go to its base. Unticked: its library post's; without one there either, no ice on the post, said **NOT ON THE SAFE SIDE** in the cases with ice ([theory](../theory/post-insulators.md#the-ice-on-the-post-itself)). |
| **deflection** (fixed) | mm, kN | unticked (its library post's when first ticked, else 0 mm under 1 kN: type the data sheet's) | above 0, up to 1000 mm; above 0 | How far its top moves across it **under** which load there, from its data sheet (2026-12-28, *built, in active development — not approved yet*). Ticked: its top [gives way](../theory/post-insulators.md#a-post-that-gives-way-its-deflection) with the wire or jumper on it; its ratings and the loads at its base take the larger of that and of the rigid post. Unticked: its library post's; without either rigid, **NOT ON THE SAFE SIDE** for distances at its top. |
| **jumper exit angle** | ° | unticked: level (0 when first ticked) | −90 – 90 | The angle from the horizontal at which its clamp holds a jumper ending at its wire point (negative: down). Fixed to the structure: it does not turn with the wind. It sets the jumper's shape at that end — its sag and its clearances to the structure ([theory](../theory/post-insulators.md#a-jumper-at-its-top-a-fixed-exit-angle)). |
| **in plan** | ° | unticked: towards the jumper's other end (0 when first ticked) | 0 – 360 | The exit's direction in plan, in the structure's axes (0 ahead, 90 right). |
| **down/up**, **direction**, **length** | °, °, m | 180° (upright), 1.5 m | 0 – 180; 0 – 360; 0.01 – 50 | Where its wire point is from its base: 180° straight up, 90° level; the direction in plan (as for strings, [drawing](tools-general.md#edit-on-a-string)); its length. The wire point's height and reach move the wires held there. |
| **wire point**, **set**, **clamp**, **counterweight** | —, —, —, N | `W…`, the set above, suspension, 0 | as for [strings](tools-general.md#edit-on-a-string) | Its wire point at its top, with the set a section or jumper ends at. |
| **Apply** (Enter) / **Cancel** (Escape) | — | — | refused while a field is wrong (a fixed post sharing its wire point, a hinged one without a brace) | One step; Cancel changes nothing. |

**Good to know**

- A fixed post holds its wire point alone: another string ending at the
  same wire point is refused (a braced post is a hinged one).
- **A post for a jumper** (2026-12-26): with its wire point's **set**
  ticked, a jumper **ends** at its top, at the exit angle; with the set
  unticked, a jumper **passes through** a clamp there that turns freely
  ([Add jumper](tools-wires.md#add-jumper)).
- **The braced shape pivots** (decided 2026-11-15): its one brace from
  straight above its base leaves it free to turn about the vertical
  through its base, so its top swings along the line until the spans'
  pulls on it balance — the conductor holds it there, as it holds a
  suspension string; a jumper alone holds it, solved together with the
  post (the jumper's end moves with the post's top); with nothing
  attached it is free: the loads say so and have its own weight and wind. A
  second brace (one ahead, one back of the post's base) locks it. The
  hinge is frictionless by default: every load case says the structure's
  longitudinal load is NOT ON THE SAFE SIDE there (a hinge that sticks
  passes more of the pull into the structure; give the hinge friction
  below to take it) ([Structure
  library](structure-library.md#post-insulators-on-a-type), [theory](../theory/post-insulators.md#a-pivoting-post-held-by-what-is-attached-to-it)).
- **Hinge friction** (a hinged post's, ticked to give it, N·m): the moment
  its hinge holds before the post turns. The post stays where it is given
  while the moment needed is at most this (stick), else it turns until the
  moment is this (slip); the moment goes into the structure at the post's
  base, and the load cases say the longitudinal load includes it up to
  this value. Unticked: frictionless. The hover over the box says the
  same; OHL-Structure's post column has it too (**friction**).
- A post is never a tension string.
- Opening a post with **Edit** shows the same fields: they are kept when
  you Apply.
- A rigid conductor carried on posts is not built yet.
- **Undo**: Apply is one step.
- On a structure with a type, the post added is the structure's own. To
  give every structure of a type the post, put it in the type
  (2026-11-15): in OHL-Structure's Strings table ([Post insulators on the
  structure](structure-geometry.md#post-insulators-on-the-structure)) or in the
  file ([Post insulators on a type](structure-library.md#post-insulators-on-a-type)).
  A typed structure's posts load and are checked exactly as one made
  here, and are drawn the same way.
- The **Structure editor** of a structure without a type (**Strings and
  points…** in Properties) keeps its posts (2026-11-15; before, its
  Apply made them plain strings), and **Make it a type…** writes them
  into the type (structure file version 13).

### A post on the ground: a post support

![The Add post support window: a structure without a type, the post support ticked with its pedestal, post and set, the warning about the pedestal's own loads](../images/tools/tool-add-post-support.png)

Clicked on the ground, Add post insulator opens **Add post support**:
the structure window ([Add structure](#add-structure)) for a new
structure **without a type**, with **a post insulator on a pedestal
(post support)** ticked. The same tick is offered in Add structure for
any new structure without a type.

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **a post insulator on a pedestal (post support)** | — | ticked | — | Unticked: an ordinary structure without a type ([Add structure](#add-structure)). |
| **pedestal** | m | 2.5 | 0 or more | Its height above the structure's base: the post and its wire point stand that much higher. |
| **post** | m | 1.5 | 0.01 or more | The post insulator's length: its wire point that much above the pedestal. |
| **set** | — | 1 | 1 – 9999 | The set of its wire point: a section or a jumper ends there. |

The rest of the window (id, description, routes, where it stands) is
[Add structure's](#add-structure).

**Apply** makes, in one step, the structure, a point on top of the
pedestal (`PED`), an upright post insulator standing on it (`P1`) and its
wire point at its top (`W1`, the set given). Change the post afterwards
with **Edit** on it (its length, direction, ratings, exit angle).

**NOT ON THE SAFE SIDE for its foundation**, said in the window: the
pedestal is only a point here. Its loads on the ground are those of the
post and the wires (the post's moment of its length at the pedestal's
top included), **not the pedestal's own** weight and the wind on it. A
structure type for the pedestal (a column member, checked in
OHL-Structure) gives them — not built yet.

