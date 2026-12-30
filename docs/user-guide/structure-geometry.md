# OHL-Structure: Geometry

The **Geometry** menu of [OHL-Structure](structure-app.md) holds the
structure's stick figure, level 1: the **attachment points** where strings
hang, the **strings**, the **wire points** at their lower ends where the
wires are clamped, the **sets** (the wire positions the line strings its
wires to), and the structure's own fields. The line application edits the
same objects in its structure screen; the body (joints and members) is in
[Body](structure-body.md), the design in [Design](structure-design.md).
Built, in active development (not approved yet).

The words are the [Glossary](glossary.md#structures)'s. Positions are in
the structure's axes: x to the right of the line looking ahead, y ahead,
z up, in metres, 0;0 at the centre at the level of the feet. How a string
places its wire point: [Structure geometry](../theory/structure-geometry.md#a-string-places-its-wire-point).

| Menu entry | What |
|---|---|
| **Structure kind ›** | lattice tower, portal, pole or other (the menu stays open while ticking). A lattice tower or a portal has joint details; a pole its Pole panels (Body › Pole, Design › Pole design). One undo step; nothing is deleted: when a tower with connections becomes a pole, the message says how many connections and plates stay in the file, not shown. |
| **Points & strings** | the panel [below](#points--strings) |
| **Wire points & sets** | the panel [below](#wire-points--sets) |
| **Structure fields** | the panel [below](#structure-fields) |
| **Add a point**, **One string below the point**, **Two strings to one wire point** | the tools of the same names, on what is selected ([the tools row](#the-tools-row)) |

Every panel has at its top **Title: user guide ↗**, opening its section
here.

## The tools row

At the top of **Points & strings** and **Wire points & sets** (and, with
the body's actions, of [Joints](structure-body.md#joints) and
[Members](structure-body.md#members)), one row of buttons acting on what
is picked (in the 3D view or the tables; Shift + click adds one). Each is
the hotbar tool of the same name ([OHL-Structure tools](structure-tools.md));
each change is one undo step.

| Button | Enabled when | What it does |
|---|---|---|
| **Add a point** | always | a new attachment point, standing alone: on the joint picked, else at the top of the stick figure |
| **One string below the point** | one attachment point picked | a string hanging straight down from it, its **length** the [Strings](#strings) toolbar's; a new wire point at its end |
| **Two strings to one wire point** | two attachment points picked | a string from each to one new wire point where both lengths meet ([theory](../theory/structure-geometry.md#two-strings-to-one-wire-point)) |
| **Link** (a toggle) | always | holds the [Link tool](#attachment-points-joints-and-the-link-tool): click a point, then an attach joint |
| **Delete selected…** | something picked | lists everything picked and what goes with each (the strings of a point, the wire point of a string…), asked first; one undo step |
| **Fit** | always | the 3D view shows the whole structure |
| the selection | — | what is picked, in yellow |

## Points & strings

Two tabs: **Attachment points** and **Strings**.

### Attachment points

The structure's attachment points, one row each: where a string hangs.

![The Attachment points tab of Points & strings on the example lattice tower: the tools row, then each point with its position, its joint, its offset from the joint and the offset's length, and the number of strings hanging from it](../images/structure-app/structure-attachment-points.png)

| Column | Unit, range | What it is, what a change does |
|---|---|---|
| **attachment point** | label | its name (unique among the points and wire points). A right-click: **Link to a joint…** (the Link tool on this point), **Unlink** (it keeps its place, linked to no joint). A double-click turns the 3D view onto it. |
| **x**, **y**, **z** | m | where it is. Typed: a point on a joint stays on it, its offset follows (the new position less the joint's); its strings and their wire points move with it. One undo step. |
| **joint** | a joint's id, or — | the joint it is linked to: chosen in its cell from the **attach joints** (with a search; or an id typed, **Link to joint …**). The point moves there — asked *Move the point onto the joint* or *Keep its position* when it is more than 1 mm off ([the question](#attachment-points-joints-and-the-link-tool)). **line differs** when the line application links it elsewhere at a placed structure ([the line's links](structure-app.md#the-lines-links-from-ohl-design)). |
| **offset x**, **offset y**, **offset z** | m | its offset from its joint: a **rigid link** (drawn as a magenta rod) whose moment the analysis applies at the joint ([theory](../theory/structures-fe.md#attachment-points-rigid-links-and-joints-on-members)). Typed for a point on a joint; *—* for a point on its own joint (no offset). |
| **length** | m | the offset's length (read only) |
| **strings** | count | the strings hanging from it (read only) |

**The other side too (…)** under the table (shown when a point has none
across the line; since 2026-12-21) gives the points named there one across
the line each, with the same strings and the next free set numbers, so a
second circuit is not typed again; with points picked, those alone. One
undo step.

With no point yet the tab says how to add one. What a link changes in
the results: a point on no joint of the members carries its strings'
loads nowhere — the header's Advice and the results say so, **NOT ON THE
SAFE SIDE**, until it is linked ([Attachment points, joints and the Link
tool](#attachment-points-joints-and-the-link-tool)).

![A rigid link: an attachment point at an offset from its joint, the force moved to the joint with its moment](../images/glossary/rigid-link.svg)

### Strings

The strings, one row each: an insulator string, a rod or a post from its
attachment point to its wire point.

![The Strings tab of Points & strings on the example lattice tower: the toolbar (+ New string, From the library, length), then each string with what it hangs from, its wire point, kind, assembly, length, angle, direction, weight, wind area, compression, post and limits](../images/structure-app/structure-strings.png)

**The toolbar**, above the table:

| Control | Unit, default, range | What it does |
|---|---|---|
| **+ New string** | — | a string hanging straight down from the attachment point picked, at **length**, to a new wire point |
| **From the library…** | a list of the insulator assemblies | the same, the string taking the assembly chosen (its length, weight, wind area and limits) |
| **length** | m, 0.05–50 | the length of a new string; shared with the string tools' strip |

**The columns**, in the table's order:

| Column | Unit, default, range | What it is, what a change does |
|---|---|---|
| **insulator** | label | its name |
| **hangs from** | an attachment point | the point it hangs from: another moves its top there, its wire point follows |
| **wire point** | a wire point | its lower end: another joins it to that wire point (two strings to one wire point) |
| **kind** | suspension / strain | a **suspension** string swings with the wires in the line; a **strain** string holds a wire's end (a dead end): the line solves them differently ([Glossary](glossary.md#structures)) |
| **assembly** | *— (a length)* or an assembly id | an insulator assembly of the library ([Structure and insulator libraries](structure-library.md)): its length, weight, wind area and limits are taken; *—*: a plain length |
| **length** | m, 0.01–50 (the assembly's when it has one) | from the attachment point to the wire point; the wire point moves |
| **angle** | °, 0–180 | from straight down: 0 hangs, 90 horizontal, 180 stands up (a post). Editable for one string to its wire point; with two, computed from where they meet and shown read only |
| **direction** | °, 0–360 | in plan, clockwise from ahead, seen from above (90: to the right). Shown with the structure's ahead added. As the angle: editable for one string only |
| **weight** | N, 0–1 000 000 (default: the assembly's) | its weight, a vertical load at its wire point in the line's solve and the structure's loads |
| **wind area** | m², 0–100 | its area facing the wind, for its wind load in the line |
| **compression** | tick + N, 0–10 000 000 | its compression rating (a post's): unticked, not given |
| **post** | — / *library post* / **fixed** / **hinged** | a post insulator ([below](#post-insulators-on-the-structure)); then, each ticked to give it: **rating** N (1–100 000 000), **exit** ° (−90–90), **in plan** ° (0–360), for a fixed post **ice Ø** mm (1–2000) and **deflection** mm (up to 1000) **under** kN (0.001–10 000), and for a hinged post **friction** N·m (0–10 000 000) |
| **limits** | ticks: **load** N (100 000 when first ticked, 1–1 000 000 000), **swing** ° (60), **across** ° (60), **along** ° (30), each 0–180 | the string's limits: its largest load and swing angles. An assembly's are shown dimmed (inherited); ticked: the string's own. Optional: unticked, not given. Compared by OHL-Design's [String checks](string-checks.md) ([theory](../theory/string-checks.md)) |
| **description** | text | free text |
| **🗑** | — | deletes the string (its wire point too when no other string reaches it); one undo step |

![A string's angle from straight down and its direction in plan](../images/structures/string-angles.svg)

**What changes in the results:** the length, angle and direction place
the wire point, so the wires' geometry in the line (their sags, the
clearances) and the arm of every force on the structure; the weight and
wind area are loads in the line's solve and so in the forces the line
sends ([Started for a placed structure](structure-app.md#started-for-a-placed-structure));
the limits change the string checks only.

### Post insulators on the structure

*2026-11-15.* A string of the structure can be a **post insulator**
([Post insulators on a type](structure-library.md#post-insulators-on-a-type),
[theory](../theory/post-insulators.md)): in **Geometry › Points &
strings › Strings**, its **post** column:

1. **—**: a plain string (or *library post* when its assembly is a post
   of the insulator library: a post whatever the column says).
2. **fixed**: a post on a fixed base, a cantilever. Its moment goes to
   the structure with its force ([Load cases](structure-loads.md)): at the joint
   carrying its point where a frame member meets it, else left out and
   said **NOT ON THE SAFE SIDE** (the members there then carry more than
   computed; make the joint a frame joint). A fixed post holds its wire point alone:
   a second string there is refused.
3. **hinged**: a post on a hinged base (a braced line post): it only
   pushes or pulls and another string to its wire point, its **brace**,
   holds it — forces only, no moment. Give the brace first (a string from
   another point to the post's wire point while it is not yet a post),
   then choose *hinged*: a hinged post without a brace is refused.

Then, for a post, each ticked to give it: **rating** (its cantilever
rating across it at its top, N; unticked: its library post's, else not
checked), **exit** (the angle from the horizontal at which its clamp
holds a jumper; unticked: level) and **in plan** (that clamp's direction,
clockwise seen from above as the strings' directions, which also holds the
clamp of a jumper [passing
through](../theory/jumpers.md#a-clamp-held-in-one-direction) in that line;
unticked: towards the jumper's other end), for a fixed post **ice Ø** (its diameter over the
sheds, mm, for [the ice on the post
itself](../theory/post-insulators.md#the-ice-on-the-post-itself); unticked:
its library post's, else no ice on it, said **NOT ON THE SAFE SIDE** in a
line's cases with ice; the file is raised to version 43 when it gets one)
and **deflection** (how far its top moves across it, mm, **under** which
load there, kN, both from its data sheet: type how far, then the load; in a
line its top then [gives
way](../theory/post-insulators.md#a-post-that-gives-way-its-deflection) with
the wire on it; unticked: its library post's, else rigid, said **NOT ON THE
SAFE SIDE** for the distances at its top; 2026-12-30, *built, in active development — not approved yet*; the file is raised to version 45 when it gets one),
and for a hinged post **friction** (its hinge
friction, N·m: the moment its hinge holds before the post turns — stick,
then slip —, the moment going into the structure at the post's base;
unticked: frictionless; the hover says its effect; the file is raised to
version 15 when it gets one). Its compression rating is the **compression**
column. Its length and direction are the string's (**angle** 180°:
upright). Every change is one undo step; the file is raised to version
13 when it gets a post field (an older program then says *newer
version* instead of dropping the post). A strain post and a post standing
on another string's wire point are refused, as in the line.

![Post insulators: fixed (a cantilever) and hinged with its brace, the clamp's exit angle and direction in plan](../images/tools/post-shapes.svg)

**Drawn in the 3D view**: a post as a thick line from its base point to
its wire point, in the strings' colour; at its base a **fixed** post's
base plate (a small square across it) or a **hinged** post's **hinge**
(a small circle about its base) — its brace is drawn as a string to the
same wire point; where its clamp's direction in plan is given, a thin
line from its top in that direction (its exit angle).

## Wire points & sets

Two tabs: **Wire points** and **Sets**. The tools row is the
[same](#the-tools-row).

### Wire points

The wire points, one row each: the lower end of one or two strings, or a
point of its own where a wire is clamped to the structure directly.

![The Wire points tab of Wire points & sets on the example lattice tower: each wire point with its position, the strings holding it, the set on it and its counterweight](../images/structure-app/structure-wire-points.png)

| Column | Unit, default, range | What it is, what a change does |
|---|---|---|
| **wire point** | label | its name. A double-click turns the 3D view onto it |
| **x**, **y**, **z** | m | where it is: worked out from its strings (read only); typed only when no string reaches it (*— (fixed)*: a wire clamped to the structure) |
| **held by** | strings | the strings ending there |
| **below it** | strings | the strings hanging from it (a string whose top is this wire point, read only) |
| **set** | a set number | the set on it (edited in [Sets](#sets)) |
| **counterweight** | N, 0–1 000 000 | a weight hanging at it: a vertical load at the wire point in the line's solve (it holds a suspension string down against uplift and swing) and on the structure, also where no wire hangs or the wire is fixed to the structure |

### Sets

A **set** is a wire position the line application strings its wires to
(set 1, 2…: [Glossary](glossary.md#structures)), on one wire point.

![The Sets tab of Wire points & sets: each set with its number, its wire point and its kind, and the button adding a set on a wire point](../images/structure-app/structure-sets.png)

| Column or control | Unit, default, range | What it does |
|---|---|---|
| **set** | 1–99 999 | its number, unique on the structure: the line's sections and jumpers end here |
| **on wire point** | a wire point | where its wire is clamped |
| **kind** | suspension / strain / fixed (no string) | from its strings, read only: suspension (the wire runs through), strain (the wire ends), fixed (no string) |
| **🗑** | — | takes the set off (the wire point stays); the line's sections strung to it then lack it |
| **+ Set on wire point…** | a list of the wire points without a set | a new set there, numbered with the next free number |

## Structure fields

The structure's own fields and its extensions' heights.

![The Structure fields panel: the id and name, the height and the level of the feet each with a tick, and the extensions with their names and heights](../images/structure-app/structure-structure-fields.png)

| Control | Unit, default, range | What it does |
|---|---|---|
| **id** | read only | the structure's id: the line refers to it (given by New structure; renamed in the file only) |
| **name** | text | its name, in the lists of the line application |
| **height** | tick + m (unticked: the highest point) | the top of the mast in the **stick drawing** (a level 1 structure drawn as a mast and arms, here and in the line application); never lower than the highest point. Nothing is computed from it |
| **feet at** | tick + m (unticked: 0, the ground) | the level of the feet in the structure's z (`foot`): the ground at the structure's centre when placed (every point's height above ground follows), the level extensions are measured from and the 3D view's ground grid |
| **Extensions**: **name**, **dz** | text; m | each extension's name and height: placed on one, the structure rises by `dz` ([Extensions](structure-body.md#extensions) for its piece and legs) |
| **🗑** | — | deletes the extension |
| **+ Extension** | — | a new extension, +3 m, then +6 m… |

## Attachment points, joints and the Link tool

An attachment point is linked to a **joint** of the structure
([Glossary](glossary.md#structures)) — the joint it sits on — or, since
2026-11-15, **stands alone**, linked to no joint (a new point does, and
an unlinked one: **Decision:** *"an attachment point by itself then linked"*).
A point and a joint are **separate objects**, even with the same name:
a joint is found by its id, a point by its label, never one by the
other. A **string hangs from an attachment point, never from a joint**
(a file whose string names a joint as its top is refused, with the
fix). A point standing alone belongs to the stick figure (level 1):
on a structure with members, the strings hanging from it are not
attached to the 3D structure — allowed, with a warning in the header's
Advice and in the results (their loads left out, **NOT ON THE SAFE
SIDE**), until it is linked. Files written before may give a point at a
position of its own: read as before (on the joint at its place, said in
the Advice, or — a stick figure's point — its own place). A point cannot
be put on a member (a bar): it needs a joint. A joint inserted on a member
cuts it; the pieces buckle as the member did, each axis between the points
that hold it (since 2026-12-25; members cut before:
[Lengths kept from a cut](structure-design.md#lengths-kept-from-a-cut)). A point may sit at an **offset** from its joint: a
**rigid link**, drawn as a magenta rod, whose moment the analysis
applies at the joint (where a frame member meets it; [Results](structure-results.md#fe-results)).
A joint has a **kind**: *attach* (strings hang here), *support* (the
structure stands here), or none — set in the Joints table, or worked
out (*auto*). A joint is an attach joint only while attachment points
are on it (decided 2026-11-16): when its last point leaves — moved to
another joint (the list, Link, Move attachment point, OHL-Design's Move
attachment point on the type), unlinked or deleted — its kind goes back
to *auto* (none, or support where the structure stands on it), in the
same edit (one undo step brings back both). To put a point there again,
set its kind to attach first. A joint that never had a point keeps the
kind you gave it.

![An attachment point at an offset from its joint](../images/tools/attachment-offset.svg)

- **Link tool** (Edit › Tools › Link, **Link** on the Geometry and
  Body panels, the hotbar's Link, or **Link to a joint…** in a point's
  right-click menu): click an attachment point, then an attach joint — the
  point is linked to that joint **where it is**, its distance from the
  joint kept as its offset; one edit, one undo step. While a point is
  chosen, only the **attach joints** are ringed in green and take the
  link (2026-10-21); the one under the pointer is joined to the point
  with the offset and its **moment arm** (its length across the
  vertical, the arm of a vertical load) written beside it. Another joint
  under the pointer says *not an attach joint: set its kind to attach in
  OHL-Structure* — set it in the Joints table (**Kind**), then link. Relinking a linked point is the same two clicks. A
  **right-click** or **Escape** cancels the point chosen; a second one
  lets go of the tool.
- **The list** (Geometry › Points & strings, the **joint** column): a
  point's joint is chosen in its row — a list of the attach joints with
  a search field, or a joint's id typed (**Link to joint …**). Another
  joint moves the point there; the strings hanging from it follow. One
  edit, one undo step.
- **The question** (the list, Link, Move attachment point): a point not
  on the joint it is linked to (farther than 1 mm) asks **Move the point
  onto the joint** (the default: the point and its strings move, no
  offset) or **Keep its position** (its distance kept as its offset);
  within 1 mm it goes onto the joint without asking. The answer is part
  of the one edit.
- **Move attachment point** (the tool): click a joint carrying points
  (several: a small window lists them, with what hangs from each), then
  the joint to move the point to — [OHL-Structure tools](structure-tools.md#move-attachment-point).
- **Unlink** (a point's menu, in the view or the Attachment points
  table, or the Inspector): the point keeps its place, standing alone,
  linked to no joint (its strings' loads then reach no member: the
  header's Advice and the results say so until it is linked again).
- **The link follows edits** (2026-10-21): an attachment point on a
  joint that is moved — typed in the Attachment points table or the
  Inspector, or dragged in the view with the Move tool — stays on its joint, its offset recomputed (the new
  position less the joint's, in the structure's axes), one undo step;
  the joint does not move. A joint moved takes its points along at
  their offsets. **Offsets** can also be typed directly.
- **Insert a joint** on a member (a right-click on the member in the 3D
  view, or on its name in the [Member cross-sections](structure-design.md#member-cross-sections)
  table; the Insert a joint tool): an attach joint at the
  fraction **at** of its length from its first joint, the member split
  there into two pieces that stay **continuous** — the same cross-section,
  kind and other fields on both sides (a rigid connection, not a hinge),
  the first keeping its id, the second `<id>-2`. The joint braces nothing
  by itself: the pieces buckle as the member did, each axis between the
  points that hold it, up to the new joint only where another member holds
  that direction there
  ([theory](../theory/structure-geometry.md#insert-a-joint-on-a-member)) —
  one undo step. Then link
  a point to it with the Link tool. A point on a joint that only bars
  (trusses) meet in a line cannot take a load across them: the results
  refuse it with the fix (make the members frames, or add a member to
  the joint). Files written before with points along a member open with
  such joints inserted (shown as changes not saved).

## Good to know

- Every change is one undo step (Edit › Undo); a value dragged is one
  step.
- The same objects are edited in the line application's structure
  screen ([The structure screen](structure-screen.md)); saved here, every
  structure of the type follows in the line.
- The **Design steps** list what is still missing
  ([Design steps](structure-app.md#design-steps)).
