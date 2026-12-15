# Plan and profile drawings

*Built, in active development (not approved yet).* The drawings compute
nothing an analysis does not: they place what is solved and checked on
paper. This page says how a route is cut into sheets and which paper
they take, how the plan is straightened along the route (or turned along
each sheet: the true plan), how the sheets choose their height ranges,
how the clearance line and the lines below
the lowest conductor are made, where the elevations stand, how the route
and situation plans lay out their sheets, how the phase plan groups the
structures, and what a cross-section cuts. The windows:
[Profile sheets](../user-guide/profile-sheets.md),
[Route plan](../user-guide/route-plan.md),
[Situation plans](../user-guide/situation-plans.md),
[Phase plan](../user-guide/phase-plan.md),
[Cross-section](../user-guide/cross-section.md).

Labels **Conservative**, **Simplification** and **NOT ON THE SAFE SIDE**
as in [Staying on the safe side](../development/safe-side.md). A drawing
is no check: where a drawing could be read as a clearance statement, the
mark says so.

## Scales and what a submission asks

The scales offered follow the Swiss directive on plan submissions
(ESTI No. 235, version 0721, 2.2.1 d) and e), p. 7, and 2.2.2 a), p. 8):

| Drawing | Asked | OpenOHL |
|---|---|---|
| Overview plan with municipal boundaries | 1:5000 to 1:25 000 | Route plan: 1:5000 to 1:25 000, default 1:10 000 |
| Situation plans with parcel boundaries up to 50 m each side of the line | 1:500 to 1:2000 | Situation plans: 1:500 to 1:2000, default 1:1000 |
| Longitudinal profile (long-span lines; lines with structures over 20 m, 2.2.1 h)) | 1:500 to 1:2000 along, 1:200 to 1:500 in height | Profile sheets: any scale from 1:10 to 1:100 000, default 1:2000 / 1:200 |
| Phase plan (more complex systems, 2.2.1 c)) | the phase sequence and the phases' places with the structures' figures | Phase plan: a schematic, no scale |

The same directive asks for a scale bar and, on geographic plans, a north
arrow (1.3.5, p. 5) and a legend of every colour, symbol and line type
(1.3.3, p. 4): the templates' furniture
([Sheet templates](../user-guide/sheet-templates.md)). It also asks that
the profile show the **top conductor at its least sag and the lowest
conductor at its largest sag** (2.2.2 a), p. 8): on the profile sheets
the preset **Plan submission** chooses those cases
([The weather cases of a plan submission](#the-weather-cases-of-a-plan-submission));
without it the cases are those chosen per circuit (**Weather cases per
circuit**, **the other weather cases too**).

## Where a sheet ends

![Each sheet holds as many whole spans as fit and ends at a structure on the line; a break within the break clearance of another structure moves back](../images/plans/profile-sheet-breaks.svg)

A sheet of paper size W × H at the horizontal scale 1:k holds the route
length

L = w_panel · k / 1000 (m),

w_panel the width (mm) the template leaves for the panels. From the
route's first structure (or the station range's start) at station s₀, a
sheet ends at the farthest **free place** s with s − s₀ ≤ L; the next
sheet starts there. A free place is a structure standing on the line or
an alignment point without a structure, at least c · k / 1000 metres
along the route from what is drawn of every other structure (its
station, its attachment points, its stick drawing), c the **Sheet
breaks** clearance on paper (default 2 mm: 4 m at 1:2000). A structure
beside the line (more than 5 m off the alignment, not on one of its
points) never ends a sheet. When no free place lies within L, the sheet
runs on to the next one, longer than its paper, and the export warns.
Nothing is computed from where the sheets end: the profile itself is
continuous.

## The paper of the sheets

With **optimised from the ticked sizes**, every allowed size in each
allowed orientation is laid out exactly as the export would (the same
breaks, the same height ranges), at the scales set, never changed. The
layouts are ranked, in this order, by:

1. the number of warnings (a span longer than the sheet, a datum step,
   structure tops cut, elevations overlapping, a sheet running on);
2. the **empty paper**: the panels' width past the route drawn plus the
   profile panel's height above the profile, summed over the sheets (the
   template's furniture not counted);
3. the paper's area, summed over the sheets;
4. the number of sheets, then the largest sheet.

With both orientations allowed, one more layout turns each sheet as suits
it (portrait where the profile needs the height); with **different sizes
allowed**, the sheets of a route may take different sizes of one
standard. The ISO A and B sizes are those of ISO 216, the long A sizes as
listed for ISO 5457, the ANSI and ARCH sizes from their inch sizes (none
of these standards is in the project's reference library: the sizes are
the well-known ones, not cited from a page). **Simplification:** the
ranking is a fixed order, not a weighted sum; a layout with one warning
less always wins.

## The plan straightened along the route

![The plan of a sheet: the axis, the line width either side, the corridor's edges, the side profiles; a structure beside the line within the line width drawn, one beyond it not, a crossing wire cut at the edge](../images/plans/line-width-band.svg)

Every point (x, y) of the plan is projected on the route's centreline:
its **station** s (the distance along the centreline to the foot of the
perpendicular, the nearest segment's) and its **offset** o (the
perpendicular distance, right of the line looking ahead positive). The
plan draws it at (s / k, o / k_across) on paper, k the horizontal scale
and k_across the **Plan across** scale (default k). What is drawn:

- structures and wires with |o| ≤ the **Line width** (default 40 m); a
  wire leaving the band is cut where it crosses |o| = line width (linear
  between its solved points);
- a **side profile** at offset o_i: the ground along the polyline at
  constant offset o_i from the centreline, dashed in the profile;
- the corridor's edges at ± its half width.

**Simplification — the bends.** At an angle point the projection takes
the nearest segment: on the outside of a bend the stations jump (a gap),
on the inside two segments overlap, by about o · tan(α/2) for a line
angle α. The sheets are for reading, not for measuring off the axis at a
bend; the distances along the line and the heights in the profile are
exact.

## The true plan, turned along each sheet

With the plan at *true plan*
([The true plan](../user-guide/profile-sheets.md#the-true-plan)) nothing
is straightened: a point p = (x, y) of the ground is drawn where it lies,
turned and at one scale. For a sheet from station s₀ to s₁, A and B are
the axis's points there, the **chord** c = |B − A|, u = (B − A) / c the
direction drawn along the paper and n = (u_y, −u_x) the direction to its
right. Each point goes to

x_paper = x_m + ((p − O) · u) · k,  y_paper = y_axis + ((p − O) · n) · k,

k the horizontal scale in mm per m (both ways), x_m the plan panel's
middle along the paper, y_axis where the straightened plan's axis runs.
O is the chord's middle moved across by the middle of the stretch's
bulge: of the axis's bends between s₀ and s₁, with A and B, e_min and
e_max are the least and the largest distance across the chord (right
positive), and O = (A + B) / 2 + n · (e_min + e_max) / 2. The stretch
runs left to right with its bulge centred in the panel; a straight
stretch lies on the straightened plan's axis, its ends at the panel's
ends.

**Changed from the first idea, and why:** with the chord on the axis (O
at the chord's middle) a bend's bulge took one side of the panel only;
centred, the panel holds twice the bulge before anything is cut. The
chord is kept along the paper (not the stretch's mean direction) so the
sheet's two ends stand at one height, where the sheets before and after
join.

**Where a station stands.** The axis from s₀ to s₁ is longer than its
chord by what its bends take, so on a bend a station s stands at
x_plan(s), not at the profile's x(s) = x_left + (s − s₀) · k. The sheet
says the largest |x_plan(s) − x(s)| over its stretch (65 stations and
every bend) when it reaches 0.5 mm on paper, and the axis carries a tick
at each station of the profile's grid with the station written under it:
**read a station in the plan at its tick, not straight above the
profile.** For one bend of angle α in the middle of the stretch the
ends come in by about (s₁ − s₀) · (1 − cos(α/2)) / 2 each (10° over
640 m: 1.2 m; 40° over the same: 19 m). On a straight stretch the two
line up exactly.

**What is cut.** The panel keeps its height (the line width, the
corridor and the plan across scale, as for the straightened plan); what
lies outside it is cut at its edge. A structure of the stretch whose
position, or a wire with a point of the stretch, lies outside the panel
is named in the sheet's warnings (and counted by the optimised paper's
ranking as any other warning): never cut silently. A taller panel
(`[layout] plan_height`), a wider line width or a smaller scale shows it.

**Taken back to the ground.** Structures, wires, members, poles,
isoclearance lines and the project's drawings keep their project
coordinates and are turned exactly. The markers, the LiDAR points and
the profile's side lines are kept by station and offset; each is drawn
at the point of that station and offset: exact for every LiDAR point
(kept only where that gives back its own place) and for a point beside a
segment. **Simplification:** a marker or a side line's point outside a
bend, in the wedge where the nearest point of the axis is the bend
itself, is drawn on the normal of one of the two segments — off by up to
its offset times the bend's angle in radians; drawing only. The
orthophoto is read at each pixel's point of the ground through the turn
(turned, not warped). The project's drawings and the orthophoto fill the
panel: the corridor's band that limits them under the straightened plan
is no band along a turned one.

**Display only:** the true plan computes nothing and no clearance is
read off it. An annotation placed in it keeps the station and offset of
the point under the click (the ground point projected on the axis): it
stays on its sheet whichever plan is drawn.

## A plan detail inset: a window of the true plan

A detail inset ([Plan detail insets](../user-guide/profile-sheets.md#plan-detail-insets))
draws the true plan once more, through the same mapping, into its own
window W (its box under its title row, on paper) at its own scale:

x_paper = x_W + ((p − P) · u) · k_d,  y_paper = y_W + ((p − P) · n) · k_d,

(x_W, y_W) the window's middle, k_d = 1000 / N mm per m for the inset's
scale 1:N, P the ground point of its place — a structure's position as
the line holds it now, or the point of the station and offset picked —
and u, n as above:

- **turned as the sheet** (the default): u is the sheet's chord
  direction, the true plan's (whether the sheet's own plan is drawn
  straightened or true), so what lies right of the line on the sheet lies
  right of it, below the axis, in the inset too, and the inset does not
  turn when the plan view is changed;
- **north up**: u = (1, 0) (east to the right, north up).

A north arrow (n turned back: north = (u_y, −u_x) on paper) is drawn
either way.

**What it holds**: what the sheets' plan holds, each where it stands on
the ground (the same items, by the same code): the project's drawings
and orthophotos under it, the axis with its station ticks, the
corridor's edges, side lines, isoclearance lines, wires, structures with
their members or symbol and name, markers, LiDAR points; the texts at
their size on paper (a drawing's texts at their size on the ground, at
k_d). The window reaches |W| / (2 k_d) + |offset| m along the route
either way from its place (|W| its diagonal): everything that can fall
in it. **Cut at its frame**: what leaves the window is cut at its edge
(one clip region) — an inset is a window onto the plan, and nothing is
said about it.

**Its mark** on the sheet's plan is the window's outline taken back:
each side in eight pieces, each point to the ground through the inset's
turn (p = P + a · u + c · n for a point a, c mm from the window's middle
over k_d), then onto the sheet — on a true plan through the sheet's turn
(an exact rectangle, of the window's size times k / k_d), on a
straightened plan by its station and offset (the point projected onto
the axis: the rectangle bends where the route bends, as everything on a
straightened plan does). It is cut at the plan panel; one wholly outside
the panel is said.

**Never stale, never empty without a word**: the inset keeps only what
it shows (a structure's id, or a station and offset), its scale, label
and turn — never a picture. It is drawn from the current line each
time; a structure moved, it is drawn where it stands now and on the sheet
holding it. A place that no longer exists — a structure deleted or
renamed, a text that does not read — draws the frame and its title with
**NOT AVAILABLE** and why, and says it in the sheet's warnings; a point
the route no longer reaches (shortened) is on no sheet and said in the
warnings, as every annotation no sheet shows.

**Display only**, as the true plan: nothing is computed from an inset.

## The clearance line

![A profile panel: the ground on the axis, the side profiles dashed, a span's wire and the clearance line d above the ground](../images/plans/clearance-line.svg)

The clearance line is the ground profile on the axis raised by d:

z_c(s) = z_ground(s) + d.

d is typed (**ground +** m, 0 to 100 m, default 7 m), or **from the
ground rule**: the largest vertical required distance of the project's
ground rules over the line's voltages, read as the clearance checks read
it ([Clearances](clearances.md)). With **which ground rule** one rule by
name, only that rule. **Conservative** for the drawing: one line at the
largest distance of all the circuits, not one per circuit (the lines
below the lowest conductor, below, are per circuit). The line is drawn
over the ground on the axis only, not over the side profiles: a
clearance to the ground beside the axis is read from the checks.

The line is a drawing aid: whether a wire stays above it is read on the
sheet, not computed; [Vertical clearances](../user-guide/vertical-clearances.md)
gives the numbers.

## The profile's height range on a sheet

The profile panel takes the whole height left between the plan and the
band rows. Its **vertical scale is never changed**. On each sheet:

1. **Everything fits** — the ground (on the axis and beside it), the
   required-clearance line above the ground, the wires, the structures and
   room for their names: one height range, the ground near the bottom of
   the panel.
2. **Only the essentials fit** — the ground, the clearance line and each
   wire's **lowest point** in the sheet (what the ground clearance is
   about): one height range from the lowest of them; the structures' tops
   (and the wires near their attachments) are cut at the panel's top, a
   break mark on each shaft cut, a warning naming the structures.
3. **Not even the essentials fit** — the **datum is stepped**: the sheet
   is split at structures on the line into parts, each as long as its
   essentials fit, each with its own height range, a double line across
   the panel at the step and its own height labels; the warning says where
   and by how much (`datum stepped at T4 (+5 m)`). A single span whose
   essentials alone do not fit is drawn from its lowest point, its top
   cut, warned — unless that would leave even the wires' lowest point
   above the panel (a span over a deep valley): then the span's wires are
   drawn whole when they fit (else from their lowest point, a little
   ground below, the top cut) and the **ground is cut** at the panel's
   bottom, a break mark and `ground cut, lowest 1 234 m` written where
   it is lowest. The wires matter more than a valley floor
   far below them; the warning says what was cut.

The profile is never empty, and the ground is on the sheet (cut only
under a span over a deep valley). The
continuous drawing (no sheets) takes the height it needs.

![Three profile panels: everything fits; only the essentials fit with the structures' tops cut; the datum stepped at a structure with a double line](../images/theory/sheet-ranges.svg)

*The three ways a sheet takes its height range, the vertical scale unchanged (schematic).*

## The weather cases of a plan submission

A plan submission's longitudinal profile shows the top conductor at its
least sag and the lowest conductor at its largest sag (ESTI No. 235,
2.2.2 a), p. 8). The preset **Plan submission** of the Profile sheets
window ([page](../user-guide/profile-sheets.md#plan-submission)) chooses
the case each wire is drawn in, once every weather case of the project
is solved:

1. **The wires of a span.** For each section and span, its height is the
   mean height of its two clamps (in the first weather case without
   wind, else the first case); the spans are grouped by their two
   structures.
2. **Top and lowest.** In each span the wires within 0.5 m of the
   highest are its top wires, those within 0.5 m of the lowest its lowest
   wires (the level tolerance of the lines under the lowest arm). Earth
   wires count: the Swiss ordinance defines an earth wire as a conductor
   connected to the earth (LeV, SR 734.31, Annex 1, 5, p. 44).
3. **The sag** of a section in a case: the largest, over its spans, of
   the vertical distance from the chord between the clamps to the wire —
   the ordinance's definition of a conductor's sag (LeV, Annex 1, 20,
   p. 45) — in the case as it is drawn: a case with wind from its own
   side only (since 2026-12-15; before, both sides drawn). The sag is the
   same from either side where a span is mirrored about its chord (a
   straight line); only the blown-out position in plan differs. At an
   angle structure the strings swing differently towards the inside and
   the outside of the angle, so the other side's sag may differ a little;
   a project that has the case from both sides takes both.
4. **The case.** A section that is a top wire of a span and the lowest of
   none is drawn in the case of its least sag; every other section in the
   case of its largest sag. Ties: the first case in the project's order.
   The sheet's title says which cases were taken, e.g. *Plan submission:
   the top wires at their least sag (case …), the lowest and the others at
   their largest sag (case …)*.

On the example line (`examples/synthetic-line`, five weather cases) the
two phases of circuit 1 hang at one level and the branch is alone in its
spans: no wire is above the lowest, and every wire is drawn at its
largest sag, *max temperature*. With one phase raised 5 m it is the top
wire and is drawn at its least sag, which there is *high wind* (600 Pa
at 15 °C: blown out, its vertical sag is smaller than in still air at
10 °C), the others at *max temperature* (the test
`plan_submission_draws_the_top_wires_at_least_and_the_others_at_largest_sag`
compares every case's sags by hand).

- **Conservative — the wires between.** The directive asks for the top
  and the lowest conductor only; the wires between are drawn at their
  largest sag too (as low as they hang), not in the case shown.
- **Conservative — a wire alone or both top and lowest.** A wire alone in
  its span, or lowest in one span and top in another, is drawn at its
  largest sag: the ground clearance is what the profile is read for; its
  least sag is not drawn.
- **Simplification — every case compared, wind included.** A wire blown
  out has a smaller vertical sag, so the least sag can come from a windy
  case: the top wire is then drawn where it hangs highest among all the
  cases, which is what the least sag shows.
- **NOT ON THE SAFE SIDE — one case per section.** What is left out: each
  section takes one case for all its spans, the case of its spans'
  largest (least) sag; with finite elements, flexible structures or
  shared strings a span can reach its own largest sag in another case.
  Why it can be unsafe: a lowest wire can then be drawn a little higher
  in that span than it can hang, and a ground clearance read off the
  profile be too large (in a ruling-span section every span's sag changes
  alike between cases, so the case is the same). What makes it safe: a
  drawing is no check — Vertical and Radial clearances check every span in
  every case asked for ([Clearances](clearances.md)), and **the other
  weather cases too** draws every case dashed.

## Lines below the lowest conductor

For each circuit (its sections' circuit name) the line is

z(s) = min over its spans in the chosen weather case(s) of z_wire(s) − d

at every station s where one of its wires is drawn: the **lower
envelope** of its conductors (each span interpolated linearly between its
solved points), lowered by d, the vertical ground clearance its rule
requires. Jumpers are left out (they hang at the structures).

![Above, the plan: the corridor of half width w, its near side and the LiDAR points within it. Below, the profile: a circuit's wires, their lower envelope and the line d below it](../images/theory/lowest-line.svg)

*The line below the lowest conductor: the lower envelope of the circuit's wires, lowered by \\( d \\) (schematic).*

- d: the clearance rules for the ground (`target = "ground"`, a `vertical`
  required clearance) that check the circuit's voltage (`voltages`, none: all),
  at the circuit's nominal voltage (the highest of its sections' systems;
  earthed: 0 kV) by the required clearance's form — a distance, a table by
  voltage (`by_voltage`), or `base + per_kv · (U − above_kv)` — as the
  clearance checks read it ([Terrain and ground
  clearance](../user-guide/terrain.md)). A voltage above a table's last
  row gives no line and a note.
- The weather cases: those the rule names (`cases`, wildcards); none named:
  the drawn case whose wires of the circuit reach lowest (the largest
  sag), said in the legend.

**Conservative:** where several ground rules check a circuit, the line
uses the **largest** of their distances (the strictest line on the
sheet), with that rule's weather cases; the checks themselves report each
rule on its own. The exact treatment would draw one line per rule.

The line is a drawing aid: whether the ground stays below it is read on
the sheet, not computed; the ground clearance check gives the numbers.

Its label (`label_at = "auto"`) is placed by trying, every 2 mm along
the sheet, the place just above and just below the line: the one over
the fewest structures (each structure's width from its base to the room
for its name), then over the fewest points of the wires, the ground
lines and the other such lines (every 1 mm along them), then nearest the
sheet's middle; above before below. Only the label moves.

## The corridor's sides

The ground along the corridor's edges is the ground profile at the
offsets ± w (w the corridor's half width; right positive) along the
centreline, made as the side profiles are. The **near side** — nearest
the reader of the profile — is by default the right one looking along
increasing stations: with the stations increasing to the right on paper,
a reader of the profile looks across the line from its right side (and
that side is the plan's lower edge). The template may say the left.

The two side lines may run elsewhere (`[corridor] profile_lines`):

- **At a distance d from the axis**: the ground profile at the offsets
  ± d, made the same way, whatever w is.
- **Under the outermost conductors of the lowest arm.** For each side of
  the axis and each span along the alignment, of the wires counted (the
  circuits chosen; by default those carrying a system) whose mean end
  offset has that side's sign, take those whose end at the span's first
  structure lies within 0.5 m of the lowest such end, and of these the
  one whose two ends are on average farthest from the axis (plus half the
  bundle's width b/2 for a bundle). The side line is the plan trace of
  that wire as solved in a weather case without wind — shifted b/2
  outwards, perpendicular to its chord, for a bundle — and the ground is
  the surface's profile under each piece of that trace, every ground
  point drawn at the station of its projection on the centreline. The
  trace of one span is joined to the next span's by the straight segment
  between the two wire ends at the structure.

  Without wind a wire hangs in the vertical plane through its two ends, so
  its plan trace is the straight line between its solved ends; these move
  with temperature and ice only by the strings' swing along the line.
  Any case without wind therefore gives the same line to within that
  swing; the case the conductors are drawn in is taken when it has no
  wind, else the first one without. **Drawing only:** nothing is computed
  from these lines, and they are no clearance statement — the ground
  under a conductor blown out by wind is not on them (that is what the
  clearance checks and the corridor's edges are for). **Not conservative,
  said on the sheets:** when no case without wind is solved, the straight
  chord between the wires' attachment points is drawn instead (no string
  swing), with a warning.

## LiDAR points

A LiDAR point (x, y, z) of a class drawn is projected on the route's
centreline (station s, offset o) and kept when |o| ≤ w (the corridor's
half width, else the line width) and it lies beside the centreline, not
beyond its ends; the profile shows it at (s, z), the plan at (s, o).
**Drawing only:** one dot per class is drawn in each square paper cell of
the template's `cell` (0.2 mm); the points themselves are not changed
and no number is computed from them here.

## Elevations

![Three elevations along the line: above at 90°, below at 90° turned half a turn, above at 60°; the base offset from the line and the dashed leaders](../images/plans/elevation-placement.svg)

Each structure drawn along the line is drawn **seen along the line**:
its members, else its pole's outline, else its stick drawing (or, on
request, a stick figure), every point (u, z) of it — u across the line
from the structure's axis, z above its base — at the elevation's scale
1:k_e (default the horizontal scale, else **elevations at 1:**). On the
plan its base stands at the structure's station, the **base** offset b
(mm on paper, default 10 mm, 0 to 500 mm) above or below the line; its
height makes the angle θ (default 90°, −180° to 180°) with the line,
pointing away from it. On paper (x along the line, y up the sheet, mm;
σ = +1 above the line, −1 below), the base is B = (s / k, σ · b) and a
point (u, z) of the structure lands at

P = B + σ · (z / k_e) · (cos θ, sin θ) + σ · (u / k_e) · (sin θ, −cos θ),

so at 90° it stands perpendicular to the line, top up the sheet above the
line and top down the sheet below it (turned half a turn). A dashed leader joins where the structure stands
in the plan to B. Labels and chains of heights are written beside it, a
text at least 1.2 × its size from the next ([Drawings ›
Elevations](../user-guide/drawings.md#elevations)). **Drawing only:**
elevations are never moved; two of the line's own that overlap are
warned. The heights written (arms, string lengths) are those of the
structure's own points and strings as solved in the case shown.

## Route plan and situation plans: the sheets along the route

![The route walked from its start, each sheet north up taking as much of the route as fits in 90 % of its drawing area, the next sheet starting a tenth of that stretch back](../images/plans/route-plan-frames.svg)

Both plans are drawn **north up** at their scale 1:k. The template's
frame leaves a drawing area of w × h mm, which holds W = w · k / 1000 by
H = h · k / 1000 metres. The route's centreline is cut into pieces no
longer than min(W, H) / 8 and walked from its start: a sheet takes the
centreline's points while their bounding box stays within 0.9 W by
0.9 H, and is centred on that box; the next sheet starts a tenth of the
points taken back, so neighbouring sheets overlap. The orthophotos are
drawn under a white veil (40 % by default) in SVG, PDF and PNG.

**The automatic paper** (the route plan's default): A4, A3, A2, A1, A0,
each landscape then portrait, are tried in turn; the first on which the
route takes **one sheet** is chosen. When none does, A0 in the
orientation with the fewest sheets. The sheets are counted, not drawn.

**Simplification — fitted to the axis:** the frames are placed on the
centreline alone; a corridor edge or a wire within 5 % of a sheet's edge
lies in its margin, and what reaches beyond the drawing area is cut. The
next sheet shows it.

## The phase plan

![Three structures seen along the line; T1 and T2 with the same arrangement form one column, at T3 two phases change places: a new column and the tracks crossing](../images/plans/phase-plan-columns.svg)

At every structure **on the line** (not those beside it), in station
order, the wires **leaving it ahead** (the last structure: those
arriving) in the case shown are taken: each span (not a jumper) with an
end within 15 m along the line of the structure. A wire is placed where
its strings hang on the structure: from the string whose lower end is
nearest its clamp (within 3 m) up through the strings it hangs from to
the structure's points (a V: the middle of its legs' tops), else at the
clamp itself; two clamps of the same circuit and phase within 0.5 m
across and 1 m in height are one wire.

The **arrangement** of a structure is, for each wire, the triple (level,
place, circuit and phase): the levels are the wires' heights from the top,
heights within 1 m of each other one level; the place counts on the level
from the left looking ahead. A run of structures in a row with the same
arrangement is one **column** (headed "first–last"); a change — phases
changing places, a circuit leaving or joining, another arm — starts the
next. Between two columns each wire's track runs from its lane in the
first to its lane in the second, so the tracks cross where the phases
change places. **Drawing only:** the comparison is by level and place,
not by height or offset, so structures of different sizes with the same
arrangement share a column; it is a schematic in the case shown,
whatever the cases the sheets take.

## The cross-section

![Left: the alignment from above, the plane square to it, the slab ± depth along the line and ± width across, the next cut a step on. Right: the front view, looking ahead](../images/plans/cross-section-slab.svg)

A cut is a vertical **plane** through a point O of the alignment with
the unit direction a looking ahead:

- at a station s: O the alignment's point at s, a its direction there,
  at an alignment point the bisector of the two segments (as a structure
  stands there);
- at a structure: O its position, a its local y axis (so its cross-arms,
  its local x axis, lie in the plane), turned round when it points
  against the alignment.

For a point P, along(P) = (P − O) · a and offset(P) = (P − O) · r, r
the horizontal unit vector right of a. The panel shows what lies in the
**slab** |along| ≤ depth (default 10 m), |offset| ≤ width (default the
line width): every polyline (wires, members, strings, the ground lines,
the drawings) is clipped to the slab's box (Liang–Barsky) and drawn at
(offset, height). Where a wire crosses the plane (along changes sign)
its crossing point is interpolated between its solved points. ◀ ▶ move
O by the **step** along the alignment (default 2 × depth, so the slabs
touch), ⏮ ⏭ to the structure before or after.

**The readouts** where the pointer's ray meets the plane: the offset, the
height, the **height above the ground** — the ground surface cut by the
plane, else, without a surface, the lowest LiDAR ground-class point of
every 0.5 m across the slab (broken where 2 m have none) — and the
**distance in the plane to the nearest wire crossing it**, written *… m
to the axis of circuit phase*. Hovering the readout says that it is for
looking, not a clearance, that the clearances are the checks' and, on a
LiDAR ground, that the ground is its lowest points.

- **NOT ON THE SAFE SIDE — the readouts as clearances.** What is left
  out: the distance is to the wire's axis where it crosses the plane, its
  radius (and a bundle's spread) not deducted, and a wire nearer to the
  pointer elsewhere in the slab (before or behind the plane) is not
  looked at; without a ground surface, the height above the ground is to
  the lowest LiDAR ground point of each 0.5 m strip, so it is larger than
  to the points above it, by up to their spread. Why it can be unsafe: a
  clearance read off the panel can be larger than the real one, by the
  radius, by the ground points' spread, or by a lower wire just off the
  plane. What makes it safe: the readouts are for looking; the clearance
  checks ([Vertical](../user-guide/vertical-clearances.md),
  [Radial](../user-guide/radial-clearances.md),
  [Wire clearances](../user-guide/wire-clearances.md)) measure to the
  wire's surface along the whole span, and the ground used is named in
  the panel's header ("the ground surface (…)", or "the LiDAR ground
  (lowest point every 0.5 m)"); the readout says *to the axis of …* and
  its hover text says all this where the number is read.

## Sources

- ESTI No. 235 (version 0721, valid from 2021-07-01), *Richtlinien gemäss
  Art. 2 und 4 der VPeA*: 1.3.3 (legend, p. 4), 1.3.5 (scale, scale bar,
  north arrow, p. 5), 2.2.1 c) to e) (phase plan, overview plan
  1:5000 to 1:25 000, situation plans 1:500 to 1:2000, p. 7), 2.2.1 h)
  (a longitudinal profile for structures over 20 m, p. 8), 2.2.2 a)
  (longitudinal profiles 1:500 to 1:2000 along and 1:200 to 1:500 in
  height, the top conductor at its least and the lowest at its largest
  sag, p. 8).
- LeV, *Verordnung über elektrische Leitungen* (SR 734.31, version of
  2025-08-01), Annex 1: 5 (an earth wire, a conductor connected to the
  earth, p. 44), 20 (a conductor's sag, measured vertically from the
  chord between its attachments, p. 45).
- The rest of this page is geometry of OpenOHL's own (projection on the
  centreline, clipping to a box, the sheet breaks and the frames); no
  standard prescribes it.
