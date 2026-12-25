# The 3D, plan and profile views

*Built, in active development (not approved yet).* The three pages that
show the line: the **3D** view, the **Plan** and the **Profile**. They are
opened and closed in **View › Pages** (a tick per page; the rarer pages
under **Advanced**), whose **Views: user guide ↗** opens this page; the
Profile page's bar has its own **Profile: user guide ↗**. The other
pages (Properties, Model, Next steps …):
[OHL-Design › Views](desktop-app.md#views); a cut across the line:
[Cross-section](cross-section.md). Clicks, keys and the control schemes:
[Controls](desktop-app.md#controls).

![View › Pages: the ticks of the pages, Advanced, Views: user guide](../images/views/view-menu.png)

*The View menu: Fit views, the pages, Views: user guide ↗, and below
the other display choices.*

The views draw the line as solved in the weather case(s) shown
([Weather cases shown](desktop-app.md#weather-cases-shown)); what each
shows is chosen in the Model page's **Layers**. Nothing in them is a
check: the clearances and fields are measured by the checks, the views
show their results.

## The 3D view

![OHL-Design with the example line: the Model page's layers on the left, the 3D view in the middle with the structures, strings and wires in their phase colours and the hotbar of tools, the Profile page below it, Properties on the right](../images/views/view-3d.png)

*The example line in the 3D view (middle), as the application opens.*

The ground (shaded), the LiDAR points coloured by class role (vegetation
green, buildings red, water blue, wires yellow…), the structures, strings,
the wires in their phase colours — bundles as their subconductors,
`bundle_spacing` apart (one section, solved and selected as one), held at
every clamp by a yoke: a bar for two, a triangle for three, a polygon for
more; the back and ahead spans and the jumpers end on its corners — and
the alignments. The tools of the hotbar act here
([Tools](tools.md)); navigation: [Controls](desktop-app.md#controls). The
height exaggeration is in the Model page. It has no bar of its own: its
choices are in the menus (View, the Model page's Layers).

## The plan view

![OHL-Design with the Plan page in front: the example line's wires and structures T1 to T7 from above, north up, and a 200 m scale bar](../images/views/plan-view.png)

*The example line in the plan view (middle).*

The alignments, wires and structures from above, **north up**, with a
scale bar and, at the bottom right, the easting and northing under the
cursor. Drag moves, scroll zooms at the pointer, a double-click centres.
A left-click selects and a right-click opens the object's menu whatever
tool is held (the tools act in the 3D view only). With **View › Sheet
preview** ticked, each sheet of the drawing export is shown as its band
along the alignment (the line width each side), its match lines and its
number ([Sheet preview](drawings.md#sheet-preview)). It has no bar of
its own.

## The profile view

![The Profile page of the example line: its bar with Profile of route main, line width ±40 m, Profile sheets and Profile: user guide; the structures T1 to T5 and the wires by station, the height axis on the right](../images/views/profile-view.png)

*The Profile page of the example line.*

The ground along the centreline, the structures and the wires by
station: the spans between the structures following each other along
the alignment, and those to a structure of the route **away from the
alignment** (more than 5 m beside it and not tied to one of its points —
a connection or termination beside the line): projected at its station,
fainter, its distance from the alignment written after its name (*C1
(80 m right)*); the spans along the alignment go on past it. The line
angles and spans ahead (stationing, structure loads) are taken along the
alignment's structures, without those away.

The ground of a surface of more than 200 000 points is drawn a moment after
the line (built 2026-12-17, in active development, not approved yet): until
then the view says **the ground along the line is being drawn…**, or, where
an earlier one is still shown, that it is from before the change.

The profile view is **continuous** along the route: it never breaks into
sheets. Sheets — their format, scales and breaks — belong to the drawing
exports ([Profile sheets](profile-sheets.md)).

**The bar**, in its order:

| Control | Unit, default, range | What it does |
|---|---|---|
| **Profile of** | the first route worked on, else the route with the most structures | (the routes worked on first, the rest under [Other routes](working-on.md#lists-you-choose-from)) **route** *id* (its alignments one after the other, in their order), **alignment** *id* alone, or **all alignments, in order** (the first, then the second…, each starting where the one before ends, its name at the start; offered with more than one alignment). Choosing one shows it whole. |
| **line width ±** | m, 40 (1 to 2000) | What is shown that far left and right of the alignment, projected on the profile: the ground at both edges (thin, darker), the survey points of the terrain surface (dots), the LiDAR points loaded (in their class colours; classes hidden in Project › Terrain › LiDAR classes shown left out) and the 3D lines and points of the drawings (DXF, in their colours; flat 2D drawings and hidden drawings left out); a structure away from the alignment only within it, wires out to one beyond it cut at it. **The same setting** as **Line width** in Plans & sheets › Profile sheets…, kept with the project line ([Drawings › Line width](drawings.md#line-width)). |
| **Profile sheets** | — | A menu of ticks that stays open: **Show the export's sheets over the profile and the plan** (off), the export's settings in a line, **Profile sheets…**, **Sheet preview: user guide ↗** ([Sheet preview](drawings.md#sheet-preview)). |
| **Profile: user guide ↗** | — | Opens this section. |

![The plan of a sheet: the axis, the line width either side, the corridor's edges, the side profiles; a structure beside the line within the line width drawn, one beyond it not, a crossing wire cut at the edge](../images/plans/line-width-band.svg)

*What the line width takes in (drawn for a sheet's plan; the profile
shows the same band projected).*

**Heights** fit the stretch shown, or keep the ratio chosen in **View ›
Profile aspect ratio** (a menu that stays open, yours only): **Fit the
heights (changes when zooming)** (the default), **1:1 (true scale)**,
**1:2**, **1:5**, **1:10**, **1:20**, **1:50** (heights × that), or
**1:** a ratio of your own (0.1 to 500); a fixed ratio is written at the
top left. Scroll zooms at the pointer
(at a fixed ratio the height under the pointer stays under it), drag
moves (also up and down at a fixed ratio), a double-click shows the whole
route. A left-click selects, a right-click opens the object's menu —
**Cross-section here (station …)** among its entries.

The profile shows the **sheet preview** when ticked (match lines, the
sheets' numbers in a strip along the bottom, the export's warnings above
the view) and, as asked, the lines on the ground, the vegetation's
grow-in, fall-in and questionable trees, the clearance markers and the
measurements.
