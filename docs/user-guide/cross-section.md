# Cross-section

*Built, in active development (not approved yet).* A **cross-section**
is a cut across the line, shown as a **3D panel of its own** that holds
only what lies in the cut's slab: the 3D view, extracted. The cut's plane
is vertical: perpendicular to the alignment at a station — at an
alignment point along the bisector of the line angle, as a structure
stands there — or, at a structure, the plane holding its cross-arms (its
local x axis). How the slab is cut and what the readouts measure:
[theory › The cross-section](../theory/drawings.md#the-cross-section).

![Left: the alignment from above, the plane square to it, the slab ± depth along the line and ± width across, the next cut a step on. Right: the front view, looking ahead](../images/plans/cross-section-slab.svg)

*The plane, the slab (± depth along the line, ± width across) and the
front view.*

## The Cross-section window

Press **C** (not while typing in a field; ⌘C / Ctrl+C is left alone), or
**View › Cross-section…**, to open it. Its intro's **user guide ↗** opens
this section.

![The Cross-section window at a structure: the intro, At a station / At a structure, the alignment, Depth ±10 m, Width ±40 m, the search field and the list of structures with T3 chosen, Open cut and Close](../images/views/cross-section-window.png)

*At a structure (T3 selected when the window opened).*

![The Cross-section window at a station: the alignment, the station field with the station as shown and the alignment's range, Depth and Width](../images/views/cross-section-window-station.png)

*At a station.*

| Control | Unit, default, range | What it does |
|---|---|---|
| **At a station** / **At a structure** | at the structure selected, else a station | Where the plane is: square to the alignment at a station, or in a structure's cross-arm plane. |
| **Alignment** | the first alignment of what the profile shows (the alignment of the structure chosen) | The stations are along it; the cut looks ahead along it (increasing stations). |
| **Station** (at a station) | m as shown along the alignment; mid-span of the span selected, else 0 (the alignment's start to its end) | The station, with the alignment's start station and station equations ([Stations](tools-alignments.md#stations-start-station-station-equations-reversing-an-alignment)); beside it the station as shown and the alignment's range. A station in a gap of the equations is refused, saying why (in red). |
| **Depth ±** | m, 10 (0.1 to 1000) | Half the thickness of the slab along the line: what lies this far before and behind the plane is shown, projected onto it. Thicker: more of the spans and the ground beside the plane, a busier picture. |
| **Width ±** | m, the line width (1 to 5000) | Half the width across the line: what lies this far either side is shown. |
| the search field and the list (at a structure) | — | The line's structures (*id (type)*), filtered as you type; a click chooses one. A structure clicked in any view while the window is open is taken too (and the window turns to *At a structure*). |
| **Open cut** (or Enter) | — | Opens the cut in a tab of its own (greyed until a structure is chosen). |
| **Close** (or Escape) | — | Closes the window. |

A cut also opens at once from a structure's menu — a right-click on the
structure in a view, on its name in Properties, or on its ⤴ in the
Structures table: **Cross-section here** — and from the profile: its
right-click menu offers **Cross-section here (station …)**, at the
station under the pointer.

## The panel

![The application with the cut at structure T3: in the 3D view the slab's outline named Cut T3; below, the cut's panel beside the Profile tab: the bar with ⏮ ◀ ▶ ⏭, step, depth ±, width ±, Back to the cut view, Zoom to the wires, Orthographic / Perspective and Cross-section: user guide; the front view of the slab with the ground, the structure and the wires crossing the plane](../images/views/cross-section-panel.png)

*A cut at structure T3 of the example line: its panel (bottom, front
view) and its outline in the 3D view.*

Each cut is a tab of its own, beside the profile; several can be open. It
is the 3D view of the line — the same layers, the same weather case(s),
the same **Layers** ticks — with only what lies within ± the depth of the
plane and ± the width across drawn: the terrain surface, the LiDAR points,
the wires and jumpers, the structures (members or stick figure, strings,
attachment points, joints), the lines on the ground, the drawings and
every other layer of the 3D view, each cut exactly at the slab's sides.

It opens in the **front view**: orthographic (one scale everywhere),
looking **ahead** along the line, perpendicular to the plane — the left
of the line on the left, offsets across horizontal, heights vertical,
**1:1** — with the whole width in view. At the top: the station or
structure, the alignment, depth and width, the bearing looked along and
the weather case; under it the view (front view, looking ahead, left
and right, the heights' scale) and the ground the readout measures to
(the terrain surface by name, or *the LiDAR ground (lowest point every
0.5 m)*); the slab's sides (dashed brown) and the line's axis
(dashed blue); small axes (offset, height, ahead) and a scale bar at the
bottom.

**The bar**, in its order:

| Control | Unit, default, range | What it does |
|---|---|---|
| **⏮**, **⏭** | — | The cut to the structure before or after on the alignment. |
| **◀**, **▶** (or **,** and **.** with the pointer over the panel) | — | The cut one step back or ahead along the line. |
| **step** | m, 2 × depth (0.1 to 10 000) | How far ◀ ▶ move the cut. The default makes the slabs touch. |
| **depth ±** | m, as opened (0.1 to 1000) | The slab's half thickness along the line, as in the window. |
| **width ±** | m, as opened (1 to 5000) | The slab's half width across the line. |
| **Back to the cut view** (or **Home** with the pointer over the panel) | — | Back to the front view: looking ahead, orthographic, the whole width (or the wires) in view. |
| **Zoom to the wires** / **Whole cut** | the whole cut; on the wires while a field is drawn here | The front view on the conductors crossing the cut with 15 m around them, or from the ground to the top of the wires across the whole width. |
| **Orthographic** / **Perspective** | Orthographic | One scale everywhere (offsets and heights measured as drawn), or as the eye sees it. There is no vertical exaggeration in the panel. |
| **Cross-section: user guide ↗** | — | Opens this section. |

**Moving around** works exactly as in the 3D view: the same control
scheme and keys (Help › Controls › 3D), orbit, pan, zoom and fly. The
camera moves with the cut: it keeps where it is and how it is turned
relative to the plane (its height follows the ground at the plane).

**Working in it.** Everything works as in the 3D view: a click selects (a
wire's span, a structure, a string, a point, a LiDAR point… on every
weather case drawn), shared with the other views; the tool held acts on
the tool click (Move, Edit, Delete, the Link tool, Add string…), the drag
handles of the structure being edited show, Alt + drag selects LiDAR
points; what is outside the slab is never picked. The **measuring tools**
work as in the 3D view (decided 2026-11-12: the cut is "just an
extraction of the 3D view"): a click with a measuring tool measures, it
does not select.

**The readout** at the bottom, where the pointer's ray meets the plane:

| Readout | Unit | What it is |
|---|---|---|
| offset | m, left or right | Across the line from the axis, looking ahead. |
| height | m | The height of the point in the plane. |
| above the ground | m | Above the ground surface cut by the plane, else (no surface) the lowest LiDAR ground point of every 0.5 m across. |
| to the axis of *circuit phase* | m | The distance in the plane to the nearest wire where it crosses the plane, to its axis. |

The readouts are for looking, not clearances: *NOT ON THE SAFE SIDE* when
read as one (the wire's radius and a wire nearer just off the plane are
not counted; the LiDAR ground is its lowest points) — [theory](../theory/drawings.md#the-cross-section).
The clearances are measured by the checks. **Hovering the readout** says
so where the number is read: the distance is to the wire's axis (its
radius and a bundle's spread not deducted, a wire nearer just off the
plane not counted), the clearances are those of **Checks › Ground
clearances › Vertical clearances** and **Radial clearances** and of
**Checks › Wire clearances**, and, when the ground is the LiDAR ground,
that it is the lowest ground point of every 0.5 m across.

**In the main 3D view** every cut's slab is outlined (light blue, with its
name); a click on an outline (where nothing else is) brings the cut's
panel to the front. While the Magnetic or Electric field window draws its
*Cross-sections* in the panel, the front view starts on the wires.

## Good to know

The panel draws only when it is shown and something changed, like the 3D
view: only the chunks and point-cloud nodes meeting the slab are built,
the indexes of the large layers are shared with the 3D view, and the
LiDAR points of the readouts come from a grid index of the points loaded
(8 m cells), never from the whole cloud.

Not yet: the swing band, the clearance required around each conductor, a
gizmo to drag the plane in the 3D view, and an export of the front view
(SVG, PNG, DXF).
