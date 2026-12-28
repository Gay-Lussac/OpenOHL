# Tools: Measure

*Built, in active development (not approved yet).* The tools of the
**Measure** theme measure the line as it is drawn: distances, heights,
stations, clearances, angles — and **Follow and snap** measures to the
LiDAR along an object, **Note** writes a note on it. The measuring tools
change nothing in the line and need no editing rights; a measurement
kept, or a note, is put into the project, apart from the line — a viewer
of the project keeps their own too. This page explains each tool,
what it gives, and the **Measurements** panel where the results go. More
on the measuring tools: [Measuring](desktop-app.md#measuring).

## How the measuring tools work

![What the measuring tools give: a distance with its horizontal and vertical parts, its bearing in plan from grid north and its elevation angle; a height above ground from the bottom of the wire's lowest subconductor; each point's station and offset (positive to the right) on an alignment; the angle at the second of three points; a wire measured to its surface](../images/tools/measure-tools.svg)

*What the measuring tools give; how each value is computed:
[Measurements](../theory/measurements.md).*

1. Hold a measuring tool (the inventory, or Edit › Tools › Measure).
2. Point in the 3D view or a cross-section: the point under the cursor
   is **marked and named** before you click (a wire, a structure, a LiDAR
   point, the ground…). The status bar gives the cursor's **station and
   offset** on the nearest alignment and its height.
3. Click the points the tool asks for. Before the last click the value
   already **follows the cursor**: the line is drawn with its value at
   its middle.
4. With the last click the measurement goes to the **Measurements**
   panel, which opens with the first one (and frees a captured mouse).

**What a click takes**

| Clicked | The point measured |
|---|---|
| a wire (a span or a jumper) | the point of it clicked, in the weather case shown, measured to its **surface**: the subconductor nearest to the other end, less its radius ([theory](../theory/measurements.md#the-points-picked)) |
| a structure | its base |
| a string (its set) | its wire point, as placed |
| a LiDAR point or a survey point | the point |
| an alignment point | the point |
| anything else | the point under the cursor on the ground |

**Keys.** **Escape** gives up the points clicked so far and starts
again.

**Far from the ground made.** On a large line the ground is made where it
is asked for. While you move the pointer none is made: the point under it
is found on the ground there, and a height or clearance that would need
more follows the cursor only where the ground is. A click makes the
ground it needs beside the window, which stays free: "Making the ground
under the click…" is written at the pointer, and the point is placed when
it is there, the same as if it had been there before. **Escape** gives the
click up, a newer click replaces it, another tool drops it.

**From high up and where there is no ground** (2026-12-21). In the 3D view
the click goes down to the ground from any height, straight along the line
of sight: the point is the one you would get from lower down on the same
line. Where the project's ground does not reach under the click, no point
is taken and the tool says so ("there is no ground under the click…"):
click where the ground is, or on an object. The tools that place something
(alignment points, structures, the corners of an area of LiDAR points)
take the height of what the view looks at there and say which: check where
the point lies. In a project without any
ground every click takes that height, as before: load a ground to measure
heights ([terrain surfaces](terrain-surfaces.md)).

**A clamp with an estimated jumper** (said since 2026-12-28). Measured on a
wire or a jumper at a clamp that hangs on strings and carries a jumper, the
details name that clamp, **NOT ON THE SAFE SIDE**: with the estimate of the
jumpers' loads (the default) the wire can hang elsewhere, a few centimetres
as a rule, more on a slack span ([how
much](../theory/clearances.md#the-jumpers-loads-estimated)). Safe: *The jumper's
own pull* ([Calculation options](calculation-options.md#jumpers-on-the-clamps)).
It is said with the click, not while the value follows the cursor.

Values are shown to 0.01 (m or °) and copied in full. Every tool that
measures between two points (Distance, Stations, Wire to wire, Wire to
object) also gives the direction from the first point to the second:
its **bearing in plan** (from grid north, clockwise, 0–360°; none for a
point straight above the other) and its **elevation angle** (from the
horizontal, up positive) ([theory](../theory/measurements.md#direction-bearing-and-elevation)).

## The Measurements panel

![The Measurements panel: a distance measured, its value and its details, with Keep, Copy and Delete](../images/tools/tool-measure-distance.png)

The **Measurements** panel lists your measurements, the latest first. It
opens with the first measurement, or from **Edit › Tools › Measurements
panel**; **Dock as a panel** (📌 in its title bar) puts it beside the
pages, as Properties.

| Control | Default | What it does |
|---|---|---|
| **User guide ↗** | — | This section. |
| **Copy all** | — | All the measurements as tab-separated text, in full precision, on the clipboard. |
| **Save CSV…** | — | The same as a CSV file. |
| **Clear** | — | Empties the list (kept measurements stay in the project). |
| **Others' measurements**, **Others' notes** | ticked | Ticked: those other users kept are shown, in the panel and in the views. Yours only (also in Edit › Tools › Display options). |
| **Kept in the project** | — | The measurements and notes kept, each with its value as computed now, its kind and author, and **Delete** (undo brings it back). |
| each measurement | — | Its kind, its value, and **Keep**, **Copy**, **Delete**; **details** folded under it (the latest open): every part of it, the points clicked with their coordinates, the weather case, how each end was taken. |

The **details** of a measurement are its result rows (each tool's
section below lists them, with their units). **Copy all**, **Copy** and
**Save CSV…** write, per measurement, a line with its kind, the weather
case and each point clicked with its coordinates, then one line per row
(name, value in full, unit) and its notes; the measurements are
separated by an empty line.

**Keep** puts a measurement into the project:

- it is **shared**: every user sees it, with its author;
- it is kept apart from the line itself (no check is marked out of date;
  it is not in the line file);
- it is **computed again** from what it is attached to whenever the
  line, the weather case shown or its solution changes (a wire by the
  point of it clicked, a structure, a wire point, a span point, an
  alignment point, a LiDAR point or a free point by its coordinates);
- deleting what it is attached to **deletes it too**, in the same step.

Kept measurements and notes are drawn in orange in the plan, the profile
and the 3D view. The [Edit](tools-general.md#edit-on-a-kept-measurement-or-a-note)
tool on one changes its label or deletes it.

## Distance

**What it is for.** The distance between two points, and its parts.

**How to use it.** Hold **Distance**; click the first point, then the
second.

**What it gives** ([theory](../theory/measurements.md#distance)):

| Row | Unit | What it is |
|---|---|---|
| distance | m | first point to second (a wire: to its surface) |
| horizontal | m | its part in plan |
| vertical (second − first) | m | its height part, up positive |
| along *alignment* (both on one alignment) | m | the difference of their distances along it |
| across (offset change) | m | the change of their offsets from it |
| bearing in plan (from grid north, clockwise) | ° | of the line from the first point to the second, 0–360 (none for one point straight above the other) ([theory](../theory/measurements.md#direction-bearing-and-elevation)) |
| elevation angle (from the horizontal, up +) | ° | of the same line |

A wire is measured to its surface (its axis when its wire type is not in
the library — the details say which).

## Height above ground

**What it is for.** How high a point is above the ground straight under
it.

**How to use it.** Hold **Height above ground**; click a point — a wire,
a LiDAR point, a structure, or anywhere. One click.

**What it gives** ([theory](../theory/measurements.md#height-above-ground)):

| Row | Unit | What it is |
|---|---|---|
| height above ground | m | the point less the ground straight under it |
| point height | m | the point (a wire: the bottom of its lowest subconductor, its radius as solved — iced in a case with ice) |
| ground height | m | the ground the clearance checks use, straight under the point |

The details name that ground — the surface chosen for the checks, else
your ground — and, for a ground built from LiDAR (the lowest point per
cell), add its **NOT ON THE SAFE SIDE** note ([The ground in the
results](terrain-surfaces.md#the-ground-in-the-results)). With no ground
surface under the point, the details say so.

## Stations

**What it is for.** Where two points lie along the route.

**How to use it.** Hold **Stations**; click two points.

**What it gives** ([theory](../theory/measurements.md#stations)):

| Row | Unit | What it is |
|---|---|---|
| along *alignment* (both on one alignment) | m | the distance along it between them (a station equation between them: said, as it differs from their stations' difference) |
| first: station on *alignment*, first: offset | m | the first point's station as shown (start station and equations) and its offset, right of the direction of stationing positive |
| second: station on *alignment*, second: offset | m | the same for the second point |
| straight, in plan | m | the horizontal distance between them |
| bearing in plan (from grid north, clockwise) | ° | of the line from the first point to the second, 0–360 (none for one point straight above the other) ([theory](../theory/measurements.md#direction-bearing-and-elevation)) |
| elevation angle (from the horizontal, up +) | ° | of the same line |

On two alignments the details say there is no station difference; a
point near no alignment, *no alignment*.

## Wire to wire

**What it is for.** The shortest distance between two wires over their
whole spans.

**How to use it.** Hold **Wire to wire**; click a wire (a span or a
jumper), then another. Both clicks must be on wires (the status bar says
so otherwise).

**What it gives** ([theory](../theory/measurements.md#wire-to-wire)) — between the two
spans as solved in the weather case shown, every segment of one against
every segment of the other; where you clicked on the wires does not
matter:

| Row | Unit | What it is |
|---|---|---|
| shortest distance | m | between the two wires' surfaces |
| between the axes | m | between their axes (bundle axes) |
| horizontal, vertical (second − first) | m | the parts of the shortest line |
| angle from the vertical | ° | of the shortest line (0: one wire straight above the other) |
| bearing in plan (from grid north, clockwise) | ° | of the line from the first point to the second, 0–360 (none for one point straight above the other) ([theory](../theory/measurements.md#direction-bearing-and-elevation)) |
| elevation angle (from the horizontal, up +) | ° | of the same line |

*NOT ON THE SAFE SIDE (small)*: chords between solved points and a
bundle's subconductors taken apart only at the closest place — said in
the result's details, which point to the [radial
clearance checks](radial-clearances.md) for design values
([what it leaves out and what makes it safe](../theory/measurements.md#wire-to-wire)).

## Clearance at a point

**What it is for.** A wire's clearance to the ground where you click,
and the smallest along its span.

**How to use it.** Hold **Clearance at a point** (or right-click a span:
**Measure the clearance**); click a wire. One click.

**What it gives** ([theory](../theory/measurements.md#clearance-at-a-point)):

| Row | Unit | What it is |
|---|---|---|
| shortest to the ground here | m | at the point clicked, from each subconductor's surface to the nearest point of the ground surface (every triangle that can be nearer than the ground straight under it, exact), less the most the wire lies off its solved points |
| vertical clearance here | m | at the point clicked, from the bottom of the lowest subconductor (its radius measured vertically on the sloping wire) straight down, less the most the wire lies off its solved points |
| smallest vertical along the span | m | the smallest vertical clearance over the whole span: the lowest subconductor, at every edge of the ground's triangles under each piece of the solved wire, as the [vertical clearance check](vertical-clearances.md) measures it |
| smallest shortest along the span | m | the smallest shortest distance over the whole span: every subconductor every 0.5 m with the sampling bound, as the [radial clearance check](radial-clearances.md) measures it |

**The two values along the span** (since 2026-12-06) take every
subconductor between the solved points too, less the wire's radius as
solved (iced in a case with ice) and the most the wire lies off its
solved points — the same numbers as the clearance checks with a
distance of 0 ([theory](../theory/measurements.md#clearance-at-a-point)).
Before, they were taken on the bundle's axis at the solved points only
(up to half the bundle's height too high). On the example line (single
wires, no ice) they are lower by the polyline's bound and what lies
between the solved points: millimetres.

**The two values here** (since 2026-12-07) take the wire and the ground
as the clearance checks do: the radius as solved (iced in a case with
ice), less the most the wire lies off its solved points, to the ground
the checks use — named in the details, with its NOT ON THE SAFE SIDE
note for a LiDAR ground. **Height above ground** takes the same radius
and ground. Before, the values here took the bare wire and your ground
shown; they can only be lower now. On the example line: lower by at
least 1.8 mm in the everyday case and 14.6 mm in the
glaze-ice case (12.7 mm of ice), with your ground the checks' ground.

A measurement, not a check: no rule, no limit. For checks see [Vertical
clearances](vertical-clearances.md) and [Radial
clearances](radial-clearances.md).

## Wire to object

**What it is for.** The shortest distance from a wire to a structure or
a point.

**How to use it.** Hold **Wire to object**; click a wire (a span or a
jumper), then a structure or a point (a LiDAR or survey point, the
ground).

**What it gives** ([theory](../theory/measurements.md#wire-to-object)) — from the whole
span as solved in the case shown to the structure's lines (its members'
centre lines, else its stick drawing, and its strings) or to the point:

| Row | Unit | What it is |
|---|---|---|
| shortest distance to the centre lines (a structure), shortest distance (a point) | m | from the wire's surface to the structure's centre lines or to the point |
| between the axes | m | from the wire's axis |
| horizontal, vertical (second − first) | m | the parts of the shortest line |
| angle from the vertical | ° | of the shortest line |
| bearing in plan (from grid north, clockwise) | ° | of the line from the first point to the second, 0–360 (none for one point straight above the other) ([theory](../theory/measurements.md#direction-bearing-and-elevation)) |
| elevation angle (from the horizontal, up +) | ° | of the same line |

*NOT ON THE SAFE SIDE*: a structure's members and strings are taken as
their centre lines, without their width — the row says *to the centre
lines* and the details say what that leaves out (since 2026-12-06;
[what it leaves out and what makes it
safe](../theory/measurements.md#wire-to-object)).

## Angle between points

**What it is for.** The angle at a point between the lines to two
others.

**How to use it.** Hold **Angle between points**; click three points —
the **second is the vertex**.

**What it gives** ([theory](../theory/measurements.md#angle-between-points)):

| Row | Unit | What it is |
|---|---|---|
| angle at the second point | ° | between the lines to the first and the third, 0–180 |
| angle in plan | ° | the same, seen from above (none when an arm is vertical) |
| first arm (second to first), second arm (second to third) | m | their lengths |
| first arm: bearing in plan, first arm: elevation angle (and the second's) | ° | each arm's direction from the vertex |

Both arms are drawn. A wire is taken at the point of its axis clicked
(not its surface).

## Follow and snap

![The Follow and snap panel: the object followed, the LiDAR classes ticked and the search distance](../images/tools/tool-follow.png)

**What it is for.** Follow and snap measures from an object of the line
to the nearest LiDAR point along it, live, as you move the cursor along
the object — to find the closest vegetation or building along a span.

**How to use it**

1. Hold **Follow and snap**. Its panel opens (it can be docked).
2. Click a **wire** (a span), a **jumper** or a **structure**: it is
   selected and followed. A click on nothing takes the object selected
   (also a span point's or a spread's span, a string's or a point's
   structure).
3. Tick the **LiDAR classes** to snap to.
4. Move the cursor along the object: for the object's point under the
   cursor (elsewhere: the object's point nearest in plan to the cursor)
   the **nearest stored LiDAR point** of the classes ticked within the
   search distance is measured, to the wire's surface. The line jumps
   from point to point as the cursor moves, with no click.
5. **Click** to keep that measurement in the project (as Keep in the
   Measurements panel); the tool stays on the object for the next one.

**The panel**

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | This section. |
| **Following …** | — | *Click the object to follow* | — | The object followed, and under it what was found (or why nothing: loading, none within reach). |
| **Snap to the LiDAR classes**: a tick per class (its count) | — | those shown, except the line's own (conductors, shield wires, insulators, structures, by their roles in the class scheme) and noise | the classes of the point cloud | The classes the nearest point is taken from: a class left out is never measured to. |
| **Search within** | m | 30 | 1 – 200 | The search radius around the object: nothing of the classes within it, it says so — never a farther point. Larger: more points read (in the background), farther points found. |
| **Another object** (an object followed) | — | — | — | Lets go of the object, to click another. |

The measurement under the cursor (and the one kept by a click) is a
measurement as in the panel: **distance** to the wire's surface, its
parts, bearing and elevation ([theory](../theory/measurements.md#follow-and-snap));
a structure is taken as its members' centre lines (*NOT ON THE SAFE
SIDE*, [as Wire to object](../theory/measurements.md#wire-to-object)):
the status bar says *from the centre lines* and the measurement's
details carry the note, kept with it.

**Keys.** **N** jumps to the **closest spot of the whole object** (kept
until the cursor moves). **Escape** lets go of the object.

**Good to know**

- The points are the stored ones at full density, not the thinned ones
  drawn; those around the object are read once, in the background.
- A point on a structure is kept by its offset from the structure's
  base: it follows the structure moved, not turned.
- Closing the panel puts the tool away (Select is held again).

## Note

![The Note window: a note on structure T2 being typed, Keep and Cancel](../images/tools/tool-note.png)

**What it is for.** Note writes a note on an object or a point, kept in
the project for everyone working on it.

**How to use it**

1. Hold **Note**.
2. Click an object (a structure, a wire, a string, a span point, an
   alignment point, a LiDAR point) or a point on the ground. The
   **Note** window opens in the middle of the screen, ready to type.
3. Type the note, then **Keep** (Enter). **Cancel** (Escape) writes
   nothing.

| Control | Default | Allowed | What it does |
|---|---|---|---|
| **User guide ↗** | — | — | This section. |
| the text | empty, ready to type | free text, not empty (**Keep** greyed until typed: *Type the note first*) | The note, drawn where it is attached. |
| **Keep** (Enter) | — | — | Keeps it in the project (one step) and opens the Measurements panel. |
| **Cancel** (Escape) | — | — | Writes nothing. |

**Good to know**

- The note is **shared** with the others working on the project, drawn
  in the views with a short leader where it is attached, and **deleted
  with what it is attached to**.
- On a wire it is attached to the point of the wire clicked (its share
  of the span).
- **A viewer writes notes too**: Note needs no editing rights. A viewer
  keeps, deletes and undoes their own notes and measurements, never
  another's, and nothing of the line.
- The Edit tool on a note changes its text or deletes it; notes are
  listed under **Kept in the project** in the Measurements panel.
- **Undo**: keeping a note is one step.
