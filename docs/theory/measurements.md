# Measurements

*Built, in active development (not approved yet).* Implemented in
`crates/ohl-app` (`measure.rs`, `follow.rs`; the closest points of
segments and triangles from `ohl_clearance::geometry`). The measuring
tools of the desktop app ([Tools: Measure](../user-guide/tools-measure.md))
measure the line **as it is drawn**: the wires as solved in the weather
case shown, the structures as placed, the ground surface the checks use,
the LiDAR points as stored. This page says how each value is computed.
It is plain vector geometry in the project's coordinates
([Coordinate conventions](conventions.md#coordinate-conventions)): no
design code or standard applies, and none of the project's reference
documents is cited. **A measurement is not a check**: it takes no rule
and no limit; the clearance checks are in
[Clearances](clearances.md).

![What the measuring tools give: a distance with its horizontal and vertical parts, its bearing in plan from grid north and its elevation angle; a height above ground from the bottom of the wire's lowest subconductor; each point's station and offset (positive to the right) on an alignment; the angle at the second of three points; a wire measured to its surface](../images/tools/measure-tools.svg)

## The points picked

A click takes a point of what is under the cursor:

| Clicked | The point |
|---|---|
| a wire (a span or a jumper) | the point of the wire clicked, as a share of the span (the jumper) along its solved shape in the weather case shown; with each **subconductor's axis** there (the bundle laid out around the axis) and the wire's radius from the wire library |
| a structure | its base |
| a string (its set) | its wire point, as placed |
| a LiDAR point, a survey point, an alignment point | the point |
| anything else | the point under the cursor on the ground |

**A wire's surface.** Towards another point \\( q \\), a wire is taken at
the subconductor axis \\( a \\) nearest to \\( q \\), moved by the
radius \\( r \\) towards \\( q \\):

\\[ p = a + r\,\frac{q - a}{\lVert q - a \rVert} \\]

so a distance to a wire is the distance to its surface: exact for a
cylinder of radius \\( r \\) around that axis. A wire whose type is not
in the library is taken at its axis (\\( r = 0 \\)), said in the details.

**NOT ON THE SAFE SIDE — a wire or jumper at a clamp whose jumper's load is
estimated** (the default; said in the details since 2026-12-28). *What is left
out:* the jumper's tension and stiffness, which move a clamp hanging on
strings, the wires of its spans and the jumper. *Why it can be unsafe:* they can
hang lower, higher or further to a side than where they were measured, and a
distance to them be smaller ([how
much](clearances.md#the-jumpers-loads-estimated)). *What makes it safe:* *The
jumper's own pull* (Project › Criteria › Calculation options). Named are the
clamps at the two ends of the span picked and those a jumper picked hangs on, or
the jumper or section it is tapped to; not a wire point *as placed*, which
does not move.

## Direction: bearing and elevation

Between two points \\( p \\) and \\( q \\), with
\\( d = q - p = (d_E, d_N, d_z) \\) and \\( h = \sqrt{d_E^2 + d_N^2} \\):

- **bearing in plan** \\( = \operatorname{atan2}(d_E, d_N) \\), from grid
  north, clockwise, 0–360° (none when \\( h = 0 \\): one point straight
  above the other);
- **elevation angle** \\( = \operatorname{atan2}(d_z, h) \\), from the
  horizontal, up positive.

Grid north is the project's y axis: it differs from true north by the
meridian convergence of the coordinate system.

## Distance

The **distance** \\( \lVert d \rVert \\), its **horizontal** part
\\( h \\) and its **vertical** part \\( d_z \\) (second − first). With
both points on one alignment, **along** the alignment (the difference of
their distances along it) and **across** (the change of their offsets),
as in [Stations](#stations). A wire is taken at its surface towards the
other point.

## Height above ground

The bottom of the wire at the point clicked — the lowest subconductor's
axis less the radius as solved (iced in a case with ice) — and the ground
straight under it:

\\[ \text{height above ground} = z_{\min} - r - z_{\text{ground}}(E, N) \\]

with the **point height** and the **ground height** beside it. The ground
is the one the clearance checks use: the surface chosen for the checks,
else your ground ([Which surface a check
uses](terrain.md#which-surface-a-check-uses)) — its triangles; the
details name it, with its **NOT ON THE SAFE SIDE** note for a LiDAR
ground of the lowest point per cell ([The ground in the
results](../user-guide/terrain-surfaces.md#the-ground-in-the-results));
with none under the point the details say so. Exact at the point clicked.

## Stations

Each point's **station** and **offset** on the nearest alignment: its
foot on the alignment's polyline in plan, the distance along it from its
start converted to the station shown (its start station and station
equations, from the Alignments table), and the signed distance from it in
plan (right of the direction of stationing positive). Both points on one
alignment: the difference **along** it. Where a station equation lies
between them the distance along is not their stations' difference: the
details say so. On two alignments, no difference is given. The
**straight, in plan** distance is \\( h \\).

## Wire to wire

The **shortest distance** between two spans (or jumpers) as solved in
the weather case shown: every segment of one solved polyline against
every segment of the other, the closest points of two segments found
exactly; the pair of points nearest each other kept. At those two points
each wire is taken at its subconductor nearest the other, at its surface
(above); the distance **between the axes** is given too, with the
horizontal and vertical parts, the **angle from the vertical**
\\( \operatorname{atan2}(h, |d_z|) \\), and the bearing and elevation of
the shortest line.

**NOT ON THE SAFE SIDE (small) — chords and a bundle's
subconductors.** *What is left out:* (1) between two of the span's
solved points the wire is taken straight, the chord of the curve; (2)
the place of the closest approach is found on the bundles' axes, the
subconductors are taken apart only there. *Why it can be unsafe:* (1)
the real wire lies off its chord by the curve's sag between two
neighbouring points (it shrinks with the square of their spacing), on
either side of the distance; (2) the closest pair of subconductors can
be nearest a little away from that place, so the distance found can be
larger than the true smallest distance between the subconductors'
surfaces — by at most the bundle's radius times the angle between the
two wires' directions, small for wires nearly parallel. *What makes it
safe:* for a design value use the [radial clearance
checks](clearances.md#the-two-measures), which take every subconductor
of a bundle; or read the **between
the axes** value less the two bundles' radii (half the spacing plus the
wire's radius, for a two-wire bundle; the circle through the
subconductors' axes plus the wire's radius, in general). Since
2026-12-06 the result's details say so with every Wire to wire
measurement.

## Clearance at a point

At the point clicked:

- **vertical clearance here**: the lowest subconductor's axis less its
  radius measured vertically — \\( r \sqrt{1 + m^2} \\) on a piece of
  slope \\( m \\), as the vertical check takes it — less the ground
  straight under it;
- **shortest to the ground here**: from each subconductor's axis the
  nearest point of the ground surface — over every triangle within a
  plan radius of the height above the ground straight under it plus 1 m
  (no farther triangle can be nearer), the closest point on a triangle
  found exactly — less the radius; the smallest over the subconductors.

Both **here** take the wire and the ground as the clearance checks do
(decided 2026-12-07): the radius as solved (iced in a case with ice),
less the most the wire lies off its solved points (the solver's bound),
and the checks' ground, named in the details. Exact at the point, but
for the bound taken off in full (**Conservative**). Before 2026-12-07
they took the bare wire's radius, none of the bound and the ground shown
— higher by those, never lower; on the example line
(`examples/synthetic-line`) at least 1.8 mm lower in the
everyday case and 14.6 mm in the glaze-ice case (12.7 mm of ice).

Along the whole span (on the click; decided
2026-12-06: as the clearance checks measure it):

- **smallest vertical along the span**: the lowest subconductor of each
  piece of the solved wire (measured vertically on the sloping piece),
  at every place where the piece crosses an edge of the ground's
  triangles in plan and at its ends — the highest ground under a
  straight piece is at one of them, so the smallest is exact for the
  straight pieces — less the wire's radius;
- **smallest shortest along the span**: every subconductor sampled every
  \\( s \le 0.5 \\) m along each piece, each sample's nearest point of
  the ground surface found exactly; the smallest sample distance
  \\( D \\) lowered to \\( \sqrt{D^2 - (s/2)^2} \\), a lower bound of
  the distance from the straight piece
  ([Clearance](../user-guide/terrain.md#clearance)), less
  the wire's radius.

Both less, besides, the most the wire lies off its solved polyline (the
solver's bound), so the curve between two solved points is covered:
the values are those of the [vertical](../user-guide/vertical-clearances.md)
and [radial clearance](../user-guide/radial-clearances.md) checks with
a distance of 0 (`ohl_clearance::checks::ground_check`). The wire's
radius is the one **as solved**: iced in a case with ice, as for the
values **here**. **Conservative:** the polyline's bound is taken off in full, and the
shortest's sampling bound. Before 2026-12-06 the values along the span
were taken on the bundle's axis at the solved points only — up to half
the bundle's height plus what lies between the points too high; they
can only be lower now, never higher.

## Wire to object

The **shortest distance** from the whole span (jumper) as solved in the
case shown to a structure or a point: to a structure, every segment of
the span against every line of the structure — its members' centre
lines (else its stick drawing) and its strings' lines — exactly; to a
point, the nearest point of the span's polyline. The wire is taken at its
surface (above); the structure's lines are taken as **lines**. With it:
between the axes, the horizontal and vertical parts, the angle from the
vertical, the bearing and the elevation angle.

**NOT ON THE SAFE SIDE — a structure's members and strings taken as
lines.** *What is left out:* the members' and insulators' own width (a
member's flange, an insulator's sheds). *Why it can be unsafe:* the
distance is measured to centre lines, so it is larger than the distance
to the member's or insulator's surface by half its width (some
centimetres for a lattice member, up to about 0.15 m for an insulator's
sheds); the bundle's subconductors are taken apart only at the closest
point, as in [Wire to wire](#wire-to-wire). *What makes it safe:* take
off half the member's width (the insulator's shed radius) by hand, or
use the [internal clearance checks](internal-clearances.md), which
measure to the members' and fittings' outlines. Since 2026-12-06 the row
to a structure is named **shortest distance to the centre lines** and
the details carry this note (so does a distance from a point of a
structure's lines, as Follow and snap measures it).

## Angle between points

At the second point (the vertex) \\( o \\), between the lines to the
first \\( a \\) and the third \\( c \\), with \\( u = a - o \\) and
\\( v = c - o \\):

\\[ \theta = \operatorname{atan2}(\lVert u \times v \rVert,\; u \cdot v) \\]

(0–180°; stable for small and for nearly straight angles). The **angle
in plan** is the same with the vertical parts set to zero. Each arm's
length, bearing and elevation angle are given. A wire is taken at the
point of its axis clicked, not its surface.

## Follow and snap

For the object followed — a wire (its solved axis), a jumper or a
structure (its members' centre lines, else its stick drawing, and its
strings) — the object's point under the cursor (else the point of the
object nearest in plan to the cursor) and the **nearest stored LiDAR
point** of the classes ticked within the search distance, in 3D, found
exactly over plan cells of the points (rings of cells around the point
until no farther ring can hold a nearer point). A wire is measured to its
surface. **N** takes the **closest spot of the whole object**: every
point within the search distance measured to every segment of the
object's lines, the nearest pair kept. Nothing within the search
distance: it says so — never a farther point.

The points are the stored ones at full density (not the thinned ones
drawn). A structure is taken as lines: the
[NOT ON THE SAFE SIDE mark of Wire to object](#wire-to-object) applies.

## Kept measurements

A measurement kept is stored with what each point is attached to — a
wire by its share of the span clicked, a structure, a wire point, a span
point, an alignment point, a LiDAR point, or a free point by its
coordinates — and **computed again** with the formulas above whenever
the line, the weather case shown or its solution changes. When it cannot
be computed (what it is attached to is not solved in that case), its
last value is shown with its case and the reason. Deleting what it is
attached to deletes it in the same step.
