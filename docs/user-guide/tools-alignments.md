# Tools: Alignments

*Built, in active development (not approved yet).* The three tools of
the **Alignments** theme lay out where the line runs: **New alignment**
draws an alignment point by point, **Add alignment point** places a
single point, **Edit alignment** changes the course of an alignment
already there. This page explains each tool and its windows. A route is a
path of the line made of alignments; an alignment is the polyline through
alignment points along which the structures stand ([Glossary](glossary.md#the-line-and-its-route),
[Routes and alignments](desktop-app.md#routes-and-alignments)). The
tutorial lays out a first alignment step by step: [2. The route and the
alignment](../tutorial/02-route-and-alignment.md).

While an alignment tool is held, alignment points, structures and the
LiDAR points shown can be clicked, whatever Edit › Snap says. The
**survey points** of the ground can be clicked only while they are drawn:
tick **Edit › Snap › Survey points**
([what it draws](desktop-app.md#survey-points-drawn)). A click picks:

| Clicked | The point taken |
|---|---|
| an alignment point | that point, as it is (shared by both alignments: a junction) |
| a structure | a new point tied under the structure (it follows the structure) |
| a LiDAR point shown, a survey point drawn | a new point at its exact E, N and height |
| anything else (the ground) | a new point, its coordinates asked for in a window |

The status bar says what each click took and where it is (*Point taken:
LiDAR point (class 2), E …, N …, height …*). **Type coordinates…**, at the
start of the line under the hotbar, opens the same window without a
click: for points given in a list.

## New alignment

**What it is for.** New alignment draws a new alignment through points
you click in order, then puts it on a route. It is in a new user's
hotbar (slot 9), and a new project holds it after its first steps.

**How to use it**

1. Hold **New alignment**.
2. Click the alignment's points in order, in the 3D view or a
   cross-section (the table above says what each click takes). The
   points laid out are joined by a draft line; the status bar counts
   them. On the ground, the **Point coordinates** window asks for the
   point first (below); **Type coordinates…** under the hotbar opens it
   without a click.
3. Press **Enter**: the **New alignment: its route** window opens.
4. Choose its route (or name a new one), then **Make the alignment**.

**Keys.** **Enter** ends the points and asks for the route.
**Backspace** takes the last point back. **Escape** gives every point up
(the tool stays held; in first person the first Escape only frees the
mouse, the points kept, and the second gives them up).

![The Point coordinates window: E, N and height of the point clicked, Add the point and Cancel](../images/tools/tool-new-alignment-point.png)

**The Point coordinates window** opens when the click finds nothing to
take, and from **Type coordinates…**. The keyboard is in E, what is there
selected: type E, press Tab, type N, press Enter.

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | This section. |
| **E (m)**, **N (m)** | m | where you clicked (Type coordinates…: empty) | numbers (`2'600'000` is read) | The point's easting and northing in the project's coordinates ([coordinates](../theory/conventions.md#coordinate-conventions)): the alignment's course, so its stations, line angles and every structure placed on it. |
| **height (m)** | m | the ground's at the E and N in the window; it follows them until you type a height. Where the ground does not reach, or the project has none, it is empty and the window says so | a number | Its height: an alignment point's own height is where a structure on it stands with **base on the ground** unticked. |
| **Add the point** (Enter) / **Cancel** (Escape, ×) | — | — | — | Adds it to the points laid out / leaves it out (the points so far stay). |

All three are needed, as numbers (an apostrophe as thousands separator,
`2'600'000`, is read). Type other values to put the point elsewhere: the
height offered is then the ground's there. A height you typed stays, also
when you change E or N afterwards; empty the field to have the ground's
again.
**Add the point** (Enter) adds it; **Cancel**, **Escape** or the
window's × closes the window and leaves the point out — the points laid
out so far stay, and the tool goes on.

![The New alignment: its route window: the line's routes, a new route's name, Make the alignment and Back](../images/tools/tool-new-alignment.png)

**The route window** (*New alignment: its route*): an alignment belongs
to one route.

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | This section. |
| (the count) | — | — | — | How many points, and how many of them are existing points (shared). |
| the routes | — | the route you work on (Versions › Working on…, when it is one), else the one route of the points it shares, else the line's only route | one per route of the line | The route it belongs to: the route filters of the views and tables and the route's profile show it. |
| **+ New route** | — | empty (with no route yet, a name is proposed) | a name not taken (a name taken says so) | A new route: a line is a route first, then its alignments. |
| **Make the alignment** / **Create the route and the alignment** (Enter) | — | — | — | Makes it (and the new route) as one step. |
| **Back** (Escape, ×) | — | — | — | Back to laying out the points, the points kept. |

**Make the alignment** makes it on the route chosen; with a new route's
name typed the button reads **Create the route and the alignment** and
makes both (Enter does the same). **Back**, **Escape** or the window's
× returns to laying out the points, the points kept.

**Good to know**

- The alignment gets the next free id; its new points get ids of their
  own; its first point is selected afterwards.
- A point already on the new alignment cannot be clicked twice (the
  status bar says so).
- The first point of an empty line brings the 3D view and the plan to
  it.
- Opening a menu gives up the points being laid out.
- **Undo**: the route, the new points and the alignment are made in one
  step; Edit › Undo (⌘Z) takes them all back.

## Add alignment point

![The New alignment point window: its coordinates and whether it joins the nearest alignment](../images/tools/tool-add-alignment-point.png)

**What it is for.** Add alignment point places one alignment point: on
no alignment yet (to be used by New alignment later), or put into the
nearest alignment between its two closest points.

**How to use it**

1. Hold **Add alignment point** (from the inventory or Edit › Tools ›
   Alignments; or right-click a survey or LiDAR point: **Add alignment
   point here…**).
2. Click a LiDAR point, a survey point drawn, a structure, or the ground
   — or **Type coordinates…** under the hotbar. The **New alignment
   point** window opens.
3. Check the coordinates and the tick, then **Add the point**.

**The window**

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | This section. |
| **tied under *structure* (it follows it)** (a structure clicked) | — | ticked | — | The point sits under the structure and follows it. Untick it to type the coordinates. |
| **E (m)**, **N (m)**, **height (m)** | m | those of what was clicked (the ground: where you clicked, and the ground's height at the E and N in the window, as in Point coordinates) | numbers, all three needed | Where the point goes ([coordinates](../theory/conventions.md#coordinate-conventions)). |
| **connect it to the nearest alignment (between its two closest points)** | — | unticked | — | Ticked: put into the nearest alignment between its two closest points — the alignment's course, stations and line angles change there. Unticked: on no alignment yet. |
| **Add the point** (Enter) / **Cancel** (Escape, ×) | — | — | — | Adds it and selects it (one step) / leaves it out. |

**Add the point** (Enter) adds it and selects it; **Cancel** (Escape)
leaves it out.

**Good to know**

- A click on an existing alignment point adds nothing: the status bar
  says there is an alignment point there already.
- Points on no alignment are drawn too and can be picked one after
  another by New alignment, as String wire picks strings.
- **Undo**: one step.

## Edit alignment

**What it is for.** Edit alignment changes the course of an alignment:
it replaces the stretch between two of its points by new points, extends
it from one of its ends, or branches a new alignment from a point in its
middle.

**How to use it**

1. Hold **Edit alignment** (from the inventory or Edit › Tools ›
   Alignments).
2. Click a point **of the alignment** to start from. (A click elsewhere
   first says *click a point of an alignment first*.)
3. Click the new points in order — taken as for New alignment; an
   existing point is shared; on the ground the **Point coordinates**
   window asks for the point.
4. Finish:
   - click **another point of the same alignment**: the points between
     the two are replaced by the new ones;
   - or, having started from its **first or last point**, press
     **Enter**: the new points are added there, before its first or
     after its last;
   - or, having started from a point **in its middle**, press **Enter**:
     an alignment has two ends only, so the points make a **new
     alignment** from that point, and the route window opens as for New
     alignment.

**Keys.** **Enter** finishes at an end (or branches). **Backspace**
takes the last point back. **Escape** gives the new points up.

**Good to know**

- The points taken off the alignment are not deleted: they stay, on no
  alignment unless on another.
- Structures already placed stay where they are when the alignment
  changes; **Put it on the line again** in a structure's Placement…
  window turns one back onto the line.
- **Undo**: the whole change is one step.

## Stations: start station, station equations, reversing an alignment

*Built, in active development (not approved yet).* An alignment's
stations normally start at 0 at its first point. An existing line is
often known by other stations: its alignment may start at a given
station, and its stationing may jump (a **station equation**, where an
older and a newer stationing meet). Both are set in the **Alignments
table** (the Tables list, or the quick bar's command list), and an
alignment is reversed from the same table.

**What it is for.** The stations shown and typed — the
profile's title, the profile sheets (the
station grid, the structures' stations, the station band, a sheet's
range and title fields), the staking table and `ohl staking`, `ohl line
--stations`, the stations table of the CSV and XLSX exports, the
profile's CSV and XML exports, the **Cross-section** window, the
cut's title and the profile's *Cross-section here (station …)*, the
**measuring tools** (the Stations tool and the readout), a span point
placed by station (`st. 12520 m`) in the **Span objects** table, the Add
span objects window and a span point's Properties, the **station bounds**
of the Load cases per group window (on a chosen alignment) and the
structures' stations in a load case's own list, the cuts' rows of the
Magnetic and Electric field windows, the stations of **Spot structures**
and `ohl magnetic` / `ohl electric --cut ALIGNMENT@STATION` (and the
stations of `--forbid` for spotting) — follow the
alignment's stationing.

**How to use it**

1. Open the **Alignments table**.
2. In **start station**, type the station of the alignment's first point,
   in metres (`12000`) or kilometres and metres (`12+000`). Empty: 0.
3. In **station equations**, type each break as `back = ahead`, in
   order along the alignment, separated by `;` — e.g. `12500 = 12600;
   13400 = 13350`: where the station shown reaches 12 500 it goes on from
   12 600 (a gap of 100 m), later from 13 400 back to 13 350 (an overlap:
   the stations 13 350 to 13 400 are met twice). Each break must come
   after the one before (the first after the start station); one that
   does not is refused, saying which.
4. **Apply**: one change, one undo.

**Reversing an alignment.** Right-click an alignment's **⤴** button in
the Alignments table and choose **Reverse this alignment**: its points
are put in the other order, so its stations run from its other end. One
change, one undo; reversing it again gives the same project back.

What reversing changes, and what it does not:

| | After reversing |
|---|---|
| The stations along it | from the other end; the start station is kept (the new first point takes it) |
| Offsets from it, line angles | change side: right becomes left, a turn to the right becomes a turn to the left |
| A span point placed at a station on it, a structure group's station bounds on it | measured from the other end: the same place, the same structures |
| Structures | unchanged: their orientation, their strings and posts (in the structure's own axes) do not turn |
| Sections, jumpers | unchanged: a section's order is the way it is strung; its spans, span points, local winds and forces are counted in that order as before |
| A wind "from the right" (across the line or at an angle to it) | from the right of the **new** direction: the other side physically. A case from the right before is the case from the left after. The same for load cases given by a structure's back and ahead spans |
| Circuits without a start given | they run along the line from the end that comes first: their order may turn (nothing physical depends on it) |

The sags, tensions and clearances are the same after reversing when the
wind cases are mirrored (a test compares every span). A section's wind
side is taken from the alignment **its spans are measured on**
(decided 2026-12-06, see [Wind on the line](../theory/wind.md)): on
a line with several alignments, reversing one turns the side of the
sections along it, not of those along another. A jumper takes the side
of **the sections it joins** (the alignment its first section is
measured on; decided 2026-12-06, built 2026-12-07): at a junction,
reversing one alignment turns the jumpers joining its sections, not
those joining the other's.

**Good to know**

- Every calculation, and every station kept in the line file, is the
  distance from the alignment's first point: the start station and the
  equations change only what is shown and typed. Changing them moves
  nothing.
- A station typed in a gap of the equations is refused, saying why (no
  place has it); one in an overlap is its first place along the
  alignment. A station *dragged* across a gap goes on from its end.
- The difference **along** the alignment (the Distance and Stations
  measuring tools) is the distance, not the stations' difference: across
  an equation the two differ, and the Stations tool says so.
- An alignment **with station equations is not reversed**: take them
  off, reverse it, then give them again from its other end.
- What is kept outside the line by station — a field window's cuts, a
  working set's station range, a sheet range typed in the Profile sheets
  window — is not changed by reversing: look at them after (moving them
  with the alignment is a later item of the roadmap).
- The line file is written as version 25 only when an alignment has a
  start station or an equation ([Line files](line-file.md)).
- **Not yet**: the station range of a working set picked after File ›
  Connect to… still takes the distance from the alignment's first point
  (it is picked before the line is opened). The station bounds of a
  group rule on *any alignment* are the distances from each alignment's
  first point (each alignment has its own stationing).
