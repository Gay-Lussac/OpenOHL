# Terrain, point clouds, coordinates and backgrounds

How OpenOHL makes the ground the checks measure to, how it keeps and
shows LiDAR points, how it moves coordinates between systems, where it
puts background images, and how it draws the lines on the ground beside
the line. The windows that set all this are described in the user guide:
[Terrain surfaces (TIN)](../user-guide/terrain-surfaces.md),
[Backgrounds](../user-guide/backgrounds.md),
[Coordinate systems](../user-guide/coordinates.md),
[LiDAR points](../user-guide/lidar-points.md) and
[Lines on the ground beside the line](../user-guide/lines-on-the-ground.md).
Labels **Conservative**, **Simplification** and **NOT ON THE SAFE SIDE**
as in [Conventions](conventions.md#conservative-assumptions-and-simplifications).
Built, in active development (not approved yet).

## The terrain surface (TIN)

The ground is a **triangulated irregular network** (TIN): points with a
height, joined into triangles that do not overlap, seen from above
(`ohl_terrain::Terrain`). Survey points and LiDAR ground points are
triangulated by a **constrained Delaunay triangulation** (the
[spade](https://crates.io/crates/spade) library): of all the ways to join
the points, the one whose triangles' circumcircles hold no other point
(the triangles as little slender as the points allow), keeping the
breaklines as edges. A finished mesh (LandXML, OBJ, a terrain plugin) is
used as it is, its triangles not changed.

### Height between the points

The ground height at a plan position \\( (x, y) \\) inside a triangle
with corners \\( P_1, P_2, P_3 \\) is the plane through them:

\\[ z(x, y) = \lambda_1 z_1 + \lambda_2 z_2 + \lambda_3 z_3 \\]

with \\( \lambda_i \\) the barycentric coordinates of \\( (x, y) \\) in
the triangle (\\( \lambda_1 + \lambda_2 + \lambda_3 = 1 \\), all
\\( \ge 0 \\) inside). A profile along a segment has a point at **every
edge it crosses**, with straight ground between them: the exact TIN, no
sampling step (`Terrain::profile`). The clearance checks measure to the
same planes ([Vertical and radial clearances](clearances.md#the-ground-under-the-arc)).

- **NOT ON THE SAFE SIDE — the ground between the points.** What is left
  out: the ground between the points the surface is made of; it is taken
  as the planes of the triangles. Why it can be unsafe: a hump, a ridge,
  an embankment or a wall foot between the points is higher than the
  plane under it, so the clearance of a wire above it is smaller than
  reported. What makes it safe: points dense enough for the ground (a
  LiDAR survey gives several a square metre; a survey on foot takes the
  breaks of slope), **breaklines** along ridges, ditches and road edges
  ([below](#breaklines)), and point rules on the LiDAR classes of
  objects that stand on the ground
  ([Down to the ground](clearances.md#down-to-the-ground-a-wire-beside-a-tall-object)).

### Breaklines

Consecutive survey points (in file order) with the same non-empty
breakline id are joined by edges the triangulation must keep
(`Terrain::from_points`). Without them a triangle may cut across a ditch
or the crest of an embankment, and the plane under the wire is lower
than the crest. A breakline edge that would cross an earlier one is left
out and counted in the output (it would make the surface fold). Points
with the same \\( x \\) and \\( y \\) are merged: the first is kept.

### The longest side

With a **longest side** \\( L \\) (`max_edge`), every triangle with a
side longer than \\( L \\) is left out after the triangulation
(`Terrain::from_triangulation`): across a gap in the data — a lake, a
building taken out of the ground classes, a strip not flown — there is
then **no ground**, rather than a plane invented across it.

![Ground points seen from above with a gap: with the longest side 50 m the long triangles across the gap are left out and there is no ground there; with 10 000 m the gap is spanned by long triangles](../images/terrain/longest-side.svg)

- **Simplification:** a large \\( L \\) spans gaps with long planes; over
  a gap with a hidden hump this is on the unsafe side for a clearance, as
  above. A small \\( L \\) leaves holes: a wire over a hole has no ground
  under it, and the clearance checks say so rather than pass it.

### Outside the surface

Outside its triangles (beyond the convex hull of the points, or in a
hole) the surface has **no height**: no ground is extrapolated. The
checks list every span with no ground under a piece of its wire, as **not
checked, not on the safe side** ([user
guide](../user-guide/terrain.md#what-was-not-checked)); the profile
breaks the ground line there. The look is made along the whole solved
wire as seen from above, against the triangles' edges, in every weather
case (and wind position) of the check, on the surface the rule measures
to; the length without ground, over the wire's, is the share given. The fields
and the rolling sphere, which need the ground beside the line too, take
the ground at the structures' feet, straight between them, where the
surface has none, and say at how many places and how far out.

Since 2026-12-26 the checks also look at where the ground ends *beside*
a wire. A rule needs the ground as far in plan as its radial distance
from the wire's surface (and as the band its vertical distance is taken
in). The surface ends at its **rim**: the sides of triangles with no
ground on their other side, at the outer edge and round holes (1 cm
outside a side is looked at, so that a crack between two triangles of an
imported mesh is no end). Where a rim comes nearer to the wire in plan
than the rule needs the ground, in any weather case or wind position (a
swing band with its margin), the span is **not checked, not on the safe
side**, with both distances. What lies beyond the rim is not known, so
this is said also where the ground at the rim is far below the wire.

### How far beside the spans points and ground are read

A point cloud is read within a corridor beside the spans' **chords**
(straight in plan from wire point to wire point). A check sees all it
looks at only if the corridor is at least

\\[ w = \max_{\text{wires}} \left( r + s \right) \\]

wide: \\( r \\) how far the rules look from the wire in plan at its
voltage (the largest distance required and the search margin, 5 m by
default), \\( s \\) how far the wire's points lie from their own span's
chord in the weather case, swung out by the wind. The checks solve the
wires, work out \\( w \\) and read the cloud that far (to the next 10 m,
so that several windy cases are not each read for), the corridor chosen at
least: the command line again where `--corridor` was narrower, the windows
*Wire clearances* and *Thermal rating* of OHL-Design once their wires are
solved (the thermal limit at the lowest and the highest temperature
tried). `ohl zones` reads the ground once its wires are solved. The
points of `ohl zones` and of the windows *Vertical* and *Radial
clearances* are read around the wires in each position, as before.

Until 2026-12-26 the corridor alone was read, 60 m by default, and what
lay beyond was **not looked at and not said**. When is 60 m enough? When
the distance required and the swing together stay below 60 m. The
longest span for which they do, computed with this program for an
aluminium-steel conductor of 28.1 mm and 15.97 N/m (the shipped
`acsr-drake-26-7`) between level fixed ends, strung to a horizontal
tension \\( H \\) at 10 °C, the wind square to the span at 10 °C:

| Distance required | Swing that is left | \\( H \\) = 18 kN, wind 300 / 600 / 1200 Pa | \\( H \\) = 25 kN | \\( H \\) = 35 kN |
|---|---|---|---|---|
| 5 m | 55 m | 1021 / 819 / 730 m | 1205 / 965 / 855 m | 1427 / 1138 / 997 m |
| 8 m | 52 m | 993 / 797 / 710 m | 1172 / 938 / 830 m | 1388 / 1106 / 968 m |
| 10 m | 50 m | 974 / 781 / 696 m | 1150 / 920 / 814 m | 1361 / 1084 / 948 m |
| 12.6 m | 47.4 m | 949 / 761 / 677 m | 1120 / 895 / 792 m | 1326 / 1055 / 922 m |
| 15 m | 45 m | 925 / 741 / 660 m | 1091 / 872 / 771 m | 1292 / 1028 / 897 m |
| 20 m | 40 m | 872 / 699 / 621 m | 1029 / 822 / 725 m | 1218 / 968 / 842 m |

The voltage counts through the distance required alone. A suspension
string swings with the wire: its length times the sine of its angle comes
off the swing that is left. A hot wire, a lighter or a slacker one swings
farther, a shorter span less (the swing grows about with the square of
the span). So a result made before that date by `ohl line`, `ohl report
wires`, the thermal limits or the two windows is concerned where a span of some 600 m or
more was checked in a strong wind with the default corridor, or any span
with a corridor set much narrower; run it again.

The ground of a line opened in OHL-Design is not made wider by a check: it
is said where it ends too near a wire (above).

### Where the scan ends, or has no points

A point cloud read far enough can itself end nearer than a rule looks:
the corridor flown, or cut out at the import, was narrower. "No tree
within the distance" is then only "nothing measured there". So the checks
with rules to points, the thermal limit and the tree check also look at
where the cloud has **no point of any class** (2026-12-26). A place that
was scanned has at least its ground, roofs or treetops, whatever the
rule's own classes are.

- The plan is divided into cells of 2 m; a cell with a point in it was
  scanned. Noise (the class scheme's role *noise*) and withheld points do
  not count.
- A **gap** is a square of 4 × 4 cells (8 m) without a point, at any place
  on the grid of cells. Wherever a square of 10 m along the grid fits in
  what was not scanned there is one. The end of a scan is a gap that does
  not end.
- What was not scanned begins at most a cell's diagonal, \\( 2\sqrt{2} \\)
  m, nearer than the gap, so that much is taken off the distance from the
  wire to the gap: at an edge longer than a gap the distance told is
  **never more than the true one**, and up to some 5 m less.
- Each piece of wire is looked at in plan in every position checked
  (a swing band with its margin), as far as the rule looks from it at its
  voltage: the distance required and the search margin; for a vertical
  rule its band. The tree check takes each span's chord, with the swing in
  all its positions added to the distance at which a tree can count.
- A gap nearer than that: the span is **not checked, not on the safe
  side**, with both distances.
- A search beyond 1.1 million km² around the line, or with more than
  4 300 km² without a point, is refused with its size (2026-12-29): only a
  typing error reaches so far. A section whose solved wire hangs absurdly low
  counts as not solved and widens no search
  ([which, and why](../user-guide/terrain.md#a-section-whose-wire-hangs-absurdly-low)).

**Said too often** (on the safe side): open water returns few or no
points, so a lake or a wide river under or beside a wire is a gap. The
check cannot tell it from the end of the scan; a look at the map can. A
cloud of which only some classes were kept (the trees alone) has gaps
wherever the others lay: give the whole one.

**Not found** (not on the safe side, a simplification): a hole narrower
than 10 m, such as the shadow behind a wall or a missed strip between two
flight lines. In a cloud of about a point per m² or less, single cells
are empty everywhere, and a smaller gap would be said all along the line.
A cell with one stray point counts as scanned, and so does one with noise
that the class scheme does not call noise. Coded survey points have no
such look: a survey says nothing of what it left out.

The look takes every point of the cloud into account but does not read
them all: first the coarsest level of detail, and only around the places
that leaves empty the finer ones, down to every point. The gaps are the
same as from all points at once (a test compares them). A cloud in a
project is gone through in squares of 2 km, one held at a time, and a
hundred thousand points are decoded at a time, so the memory does not grow
with the network; COPC and LAS tiles hold 128 bytes
per 64 m square along the line.

### Heights that are none

A height \\( z < -500 \\) m or \\( z > 9000 \\) m is no ground's: the
lowest dry ground of the Earth is the shore of the Dead Sea, near −440 m
and falling by about a metre a year, the highest the summit of Mount
Everest, 8849 m. Files use such numbers (−9999, −32768, 10³⁰) for "no
data". The bounds leave some room at both ends and need no list of the
numbers in use. The point is kept in the triangulation and **every
triangle at it is left out**, so there is no ground around it; left out
before the triangulation, long triangles would have joined across the
place and made up a ground there. **Not found**: a mark within the bounds
(0, −99) cannot be told from a height.

### Two points at one place

A wall or a rock edge measured at its top and its foot gives two points at
one \( (x, y) \) (to the last digit written). A TIN has one height at a
place: **the highest is taken**, whatever the order of the points. *On the
safe side* for a clearance to the ground; *not on the safe side* for the
height of a tree standing at the foot, which is taken from the top. Points
more than 1 cm apart in height are counted and said. The slope beside the
wall runs from its top to the next point: its foot is not in the surface;
measured a few centimetres apart in plan, both are.

### Contour lines

The contour line of a level \( z_k = k\,\Delta \) (\( \Delta \) the
interval) is where the plane \( z = z_k \) cuts the TIN
(`Terrain::contours`, O37 part 2). A triangle is a plane, so the level
crosses it along one straight segment between two of its edges, at

\[ p = p_a + \frac{z_k - z_a}{z_b - z_a}\,(p_b - p_a) \]

on an edge \( (a, b) \) whose corners lie on both sides of the level —
the surface's own interpolation ([Height between the
points](#height-between-the-points)), nothing smoothed or added. A
corner exactly at a level counts as above it, so a level touching a
corner from above draws nothing there and a level lying along an edge
is drawn once. The segments are joined where they share an edge's
crossing (the crossing placed from the edge's lower-numbered corner, so
both triangles of an edge place it alike); a line round a hill closes on
its first point. Levels with more than 20 000 lines, or more than
20 million segments, are refused (choose a larger interval).

A drawing only: no check reads the contour lines. Their heights are the
levels exactly; their places are exact on the surface (to 0.1 mm in a
DXF). The plan's thinned copies (points closer than 0.5, 2, 8 or 32 m to
the last kept, the coarsest under about a pixel) coarsen the drawing
only.

## Ground from LiDAR

When no terrain surface is active, or with **Build from LiDAR**, the
ground is built from the LiDAR points of the **ground classes** — the
classes the scheme gives the role `ground`, or those ticked in the
window — (`ohl_lidar::LowestPerCell`, `surfaces::build_from_lidar`,
`model::read_cloud`):

1. every point of those classes within the corridor (or of the whole
   cloud) is read from the stored blocks — never from the points the
   view shows;
2. the plan is cut into square cells of side \\( c \\) (default 1 m),
   aligned to the coordinate origin: a point \\( (x, y) \\) falls into
   cell \\( (\lfloor x/c \rfloor, \lfloor y/c \rfloor) \\);
3. **the lowest point of each cell is kept**;
4. the points kept are triangulated (Delaunay, no breaklines) with the
   longest side \\( L \\) (default 50 m), in pieces
   ([below](#the-ground-in-pieces)).

### The lowest point of each cell

![A cut through the ground: ground-class points scattered a little about the real ground, one point kept in each cell, the lowest; the surface through them lies a little below the highest points and loses a ridge narrower than a cell](../images/terrain/lowest-per-cell.svg)

The lowest point is kept because ground classes hold points a little
above the ground (low vegetation, objects the classification left in);
the lowest is the most likely to be bare ground. On even ground the
points kept lie on the ground and the surface follows it (points on a
plane triangulate to that plane, whatever the cell).

- **NOT ON THE SAFE SIDE — the lowest point of each cell.** What is left
  out: the other ground-class points of each cell, and with them the
  part of the ground that is higher than the lowest point: the scatter
  of the points about the ground (the survey's noise, a few
  centimetres), and ground features narrower than about two cells — a
  narrow ridge, a kerb, an embankment crest between cells. Why it can be
  unsafe: the surface lies on the lower edge of the points, so a wire's
  vertical clearance to it is larger than to the higher points, by up to
  the spread of the ground points within a cell. What makes it safe: a
  smaller **cell** (a cell under the point spacing keeps every point),
  a terrain surface checked by the surveyor imported instead, or a
  clearance rule on the **ground-class points** themselves (a point
  rule, which takes every stored point:
  [Targets](clearances.md#targets-and-how-far-points-are-read)). Measured
  on a real 25 km line (private data, checked locally): span clearances
  to this ground matched those to a commercial program's TIN to a median
  of 2 mm, 94 % of 930 spans within 10 cm. **Said with every result**
  (decided 2026-12-07): each clearance result measured to the ground
  names it — *Ground: LiDAR ground: lowest point per 1 m cell*, a stored
  surface built from LiDAR *(built from LiDAR: lowest point per 1 m
  cell)* — and repeats this note in the not-safe colour
  ([The ground in the results](../user-guide/terrain-surfaces.md#the-ground-in-the-results));
  the command line prints it under its *ground:* line. Not built yet: a
  cell option *highest* or *median* for a ground the checks use
  (ROADMAP U16).

### The ground in pieces

Built 2026-12-17, in active development, not approved yet
(`ohl_terrain::pieces`, `ohl_io::ground_pieces`). The points kept are
triangulated in squares of 1 024 m, each with the points up to
\\( 1.2\,L \\) around it (60 m), several squares at a time. **The pieces
together are the triangulation of all the points at once**, triangle by
triangle; the cut into squares does not show in any height:

- Every triangle belongs to the square its centre lies in. With no side
  above \\( L \\) its corners lie within \\( L/\sqrt 3 \\) of the centre, so
  within the border: the square has all three.
- A triangle found in a square is one of the whole ground if no point
  at all lies inside the circle through its corners. Where that circle
  leaves the points of the square (flat triangles at the edge of the
  corridor), the points beyond are looked up, and the triangle goes if one
  lies inside. The test is exact, without rounding (J. R. Shewchuk,
  *Adaptive Precision Floating-Point Arithmetic and Fast Robust Geometric
  Predicates*, Discrete & Computational Geometry 18, 1997).
- Each triangle's corners are in one order, the first by \\( x \\), then
  \\( y \\), in front, and the triangles are in the order of their corners:
  the heights are the same to the last bit whichever pieces were made, when
  and in what order.

**Made when asked.** Not every piece needs to be there: what asks for the
height at a place, the triangles near it or the ground along a line gets the
pieces that may reach it, each made first where it is not there yet, from
the same points. So a result never comes from a ground with a piece
missing, and it is the same whichever pieces were made before. Where a
piece cannot be made, the answer is refused, not given without it.

**Made along the line** (2027-01-01, `ohl_io::ground_walk`). Every ground
point of a long line takes more memory as one ground than a computer has: some
330 bytes a point while it is made, 68 while it is held. The commands
therefore check the line in the order of the ground, not the ground in the
order of the line:

- Every weather case, calculation and set of parameters is solved first. The
  spans are then grouped by the square under the middle of each, the groups
  taken from one end of the line to the nearest next, and each group is
  checked in all of them while its squares are there. Taken in the order of
  the line, ten cases one after the other, the squares of a long line would
  have been made 77 times over; so 1.03 times.
- What a group needs is the ground within the largest distance its rules look,
  around the wires as they hang in each case. Those squares are never let go
  before the group is done; of the others the farthest go first once all
  together take more than 1.5 GB. A square made again is the same to the last
  bit (above), so the limit shows in no result.
- The results go back in the order of the line. They are those of the ground
  made at once, to the last bit: the clearance of a wire to the ground depends
  on that wire and the ground near it alone.
- **A square that cannot be made** is tried once. Each span that needs it is
  said as not checked, NOT ON THE SAFE SIDE, with the reason: what is left out
  is the ground there; the wire can be nearer to it than what is shown; the
  check run again with the file readable makes it safe.

**Four points and more on one circle.** With no other point inside, such
points can be joined in several ways, and each is a Delaunay triangulation:
the four corners of a cell of a regular grid along either diagonal. Which way
was taken depended on the order the points were read in. Now the **highest**
way is taken: over four points the diagonal that lies higher where the two
cross, so nowhere below the other; over more the way of the greatest volume
under it (each triangle's area times the sum of its corners' heights). Over
five points and more that way is the highest on the whole, not at every
place: another way may lie above it at some places (very rare in LiDAR
points: five or more exactly on one circle). Where that way has a side
above \\( L \\), the way that leaves out the least ground is taken, and of
those the highest. "On one circle" is meant exactly, for the
coordinates as the computer holds them; points a rounding away from one
circle have one Delaunay triangulation only, and keep it.

What was measured on a line of 175 million LiDAR points (9.3 million cells,
18.5 million triangles): 98 triangles at 49 places are others than before;
the ground is higher there by at most 26 cm, and nowhere lower; everywhere
else the heights are the same to less than a millionth of a millimetre.

What the rule means for what reads the ground:

- **Distances from a wire down to the ground and the height of a wire
  above ground**: on the safe side, compared with the other ways to join the
  same points: the ground is the higher one (over five points and more on
  one circle, the higher one on the whole, see above).
- **NOT ON THE SAFE SIDE — what is measured up from the ground: the height
  of a tree (danger trees, vegetation) and of a point above the ground.**
  What is left out: the lower way to join the points at a tie. Why it can
  be unsafe: a tree's height is its top less the ground below it; a higher
  ground gives a shorter tree, so a smaller reach when it falls, and a
  point at a smaller height above the ground may fall below the smallest
  tree height and not be taken as a tree. By how much: at most the
  difference of the two ways at the tree's base, there only (at ties: on
  the line measured above, at most 26 cm at 49 places, mm to cm nearly
  everywhere else it happens). What makes it safe: the danger-tree check's
  clearance allowance \\( A \\) (2 m by default) is larger than that; with
  \\( A = 0 \\) it is not covered, and the base is to be checked from the
  points themselves where a tie lies under a tree that comes close.
- **Electric and magnetic fields at a height above the ground**: the point
  looked at lies higher, so nearer to the conductors above it. On the safe
  side for the field of the conductors above; the rule makes no claim for a
  place where the field grows downwards.
- **Where a structure stands (its foot, leg extensions, spotting)**: no safe
  side. A higher ground lifts the structure, and the wires with it, by up to
  the same amount: the clearance in the middle of the span can come out
  larger than with the other way. The foot is to be set from the survey of
  the place, as before.
- **Heights of structures and supports above the ground** (loads that grow
  with the height above ground, the staking table): no safe side; a higher
  ground gives a smaller height above it, by up to the same amount.
- **The thermal rating by clearance**: as the distances to the ground.

The rule is for the ground made from LiDAR points. Survey points imported as
a survey, and meshes, are joined as before.

### The classes the ground is built from

The window's tick list offers every class of the point cloud; by default
those with the `ground` role in the class scheme
([Class schemes](#class-schemes)). A class ticked that holds objects
(buildings, vegetation) lifts the ground under them to their tops: on the
safe side for a clearance to the ground, but the objects are then ground
for every check, and a vertical clearance to them is taken as one to the
ground's rule. A ground class left out leaves the ground lower there, or
a hole.

### Near the line

**Near the line only** reads the points within a corridor of half width
\\( w \\) — the model's LiDAR corridor, 60 m by default (`--corridor`) —
of every span's chord in plan (`ohl_lidar::Corridor::along_spans`:
points within \\( w \\) of a chord, round at the structures). Unticked,
the whole cloud is read.

![The line seen from above, structures joined by the spans' chords, a band of the corridor half width round every chord; the points inside it are read, those outside are not](../images/terrain/near-the-line.svg)

A ground only near the line has no height farther out: a wire blown out
beyond \\( w \\), a check reaching farther, or the lines on the ground
beyond it find no ground there and say so.

## Imported surfaces

- **LandXML** (`.xml`): every `<Surface>` with `<Faces>`, its points read
  as *northing easting elevation* (the LandXML order); triangles as given.
- **OBJ** (`.obj`): `v x y z` (x east, y north, z up) and `f a b c …`
  (polygons fanned into triangles).
- **Survey points** (`.csv`, `.xyz`): triangulated as above, with their
  breaklines and the option `max_edge`.
- **Survey points of a DXF, a shapefile or a KML** (`.dxf`, `.shp`,
  `.kml`, `.kmz`; O37 part 2): the drawing's `POINT`s and block
  insertions, the shapefile's point and multipoint records, the KML
  Placemarks' Points (`ohl_io::survey_formats`), then triangulated and
  kept as a CSV survey's.
- **Terrain plugins**: the triangles the plugin returns.

### Points without a height

A point read without a height is never given one by a rule of thumb
(`ohl_io::surfaces::import_into`): the import is refused, or the point
takes the height of a surface of the project the user names at its plan
place (`heights_from`, the surface's own interpolation: [Height between
the points](#height-between-the-points)), or it is left out
(`no_height=leave_out`) — counted each time. A point outside the named
surface has no height there either: refused or left out, never
extrapolated. A height of exactly 0 counts as none unless the user says
otherwise (`zero_is_height=yes`): DXF drawings place 2D points at 0 and
globe programs write 0 for a point on the ground. **Conservative:** a
point at 0 taken as a height would pull the triangulated ground down to
sea level around it, and a ground too low makes every clearance to it
too large; taken as no height, it is refused or takes a surveyed
surface's height. A point given a surface's height adds no new height
to the terrain there (the surface's own); its code still makes it a
target ([Survey codes](#survey-codes)).

### Heights of KML points

KML has one coordinate system, WGS 84 longitude and latitude, converted
into the project's like any file in another system. Its altitudes
(`altitudeMode` `absolute`) are metres above mean sea level as the EGM96
geoid gives it; points on the ground (`clampToGround`, KML's default)
or relative to it have no height of their own (above).

- **NOT ON THE SAFE SIDE — KML altitudes kept.** What is left out: a
  conversion from EGM96 heights to the project's height system; the
  altitude is taken as it is (the import says so under the window). Why
  it can be unsafe: the two height systems differ by up to a metre or
  more in places, and a ground put too low makes every clearance to it
  too large. What makes it safe: KML points with heights measured in the
  project's height system (and written as absolute altitudes), or
  checked against a known point when imported; or the points saved on
  the ground (no altitude) and given the heights of a surveyed surface
  (`heights_from`).

**Its coordinate system** (**Decision (2026-12-08):** converted into the
project's where a conversion is defined). A surface file names its plan
system by the import option `crs=EPSG:<code>`, else (LandXML) by its
`<CoordinateSystem epsgCode="…">`, else by a `.prj` file beside it (ESRI
WKT). Another system than the project's is converted into it before the
surface is checked and stored (`ohl_io::surfaces::import_into`), as a
point cloud is ([The files' coordinate systems](#the-files-coordinate-systems)):
exact within one datum, else through the Helmert parameters (NOT ON THE
SAFE SIDE where the datum needs a grid, said), from which to which and
the largest shift over its points said; heights kept. A system without
a defined conversion (a `.prj` naming none the registry holds) is
refused. A file naming none is taken in the project's system and height
datum as it is: *coordinate system not given in the file — taken as the
project's* (`ohl_io::surfaces::NOT_GIVEN`). A finished mesh is checked for finite
coordinates and triangles that name existing points; triangles without
area are dropped (`Terrain::from_mesh`).

### Overlapping triangles

Triangles that overlap in plan make a mesh that is not one height per
plan position (a bridge deck over the ground, a mesh folded on itself, a
triangle given twice): the height there would be taken from one of them.
Every import looks for them (`Terrain::overlaps`): each pair of
triangles sharing a cell of the surface's plan grid is clipped one by
the other (Sutherland–Hodgman); an overlap of more than 1 mm² is one
(neighbours sharing an edge overlap in a line, not an area). The planes'
height difference is linear over the overlap, so its largest value is
at a corner of the overlap polygon:

\\[ \Delta z_{\max} = \max_{v \in \text{overlap}} \left| z_A(v) - z_B(v) \right| \\]

- \\( \Delta z_{\max} \le 1 \\) cm for every pair: kept, the import says
  how many pairs and where;
- more than 1 cm for any pair: **refused**, with the count and a place
  — two grounds there, one of which a check could miss.

- **Conservative:** 1 cm is below the accuracy of any survey; a surface
  refused can be imported once the triangles above the ground are taken
  out.

**Within one surface only** (**Decision (2026-12-08):** "This applies
to only one ground. Multiple could be imported as this might be needed
for foundation calculations later"). Two stored surfaces over the same
ground (a planned excavation under the survey) are not one mesh: each
is one height per plan position on its own, so they are not checked
against each other. A new surface whose plan extent meets another's is
kept apart and named, and the import says which it overlaps. A check
never mixes them: it measures to one surface (the next section), so a
second surface cannot raise or lower the ground a clearance is measured
to unless it is chosen for that check.

## Which surface a check uses

Each user chooses an **active** surface: it is their ground — drawn,
used by the profile, by placing structures, and by the checks while the
project names no surface for them. The project may name one surface the
**checks** use, the same for everyone (`app.check_surface`); a rule may
name a surface of its own ([Targets](clearances.md#targets-and-how-far-points-are-read)). With
neither, the checks take each user's ground: two users with different
active surfaces then get different clearances, so a project checked by
several people should name the surface of the checks.

Who **opens or joins** a project for the first time on a computer starts with
the surface of the checks, else with the only one the project keeps. Where it
keeps several and names none, none is taken: the ground built from the LiDAR
ground classes stands in, or there is none, and every result on it says NOT ON
THE SAFE SIDE: *no ground is chosen on this computer* ([No ground is
chosen](../user-guide/terrain-surfaces.md#no-ground-is-chosen); since
2026-12-31). That ground may also be chosen on purpose, as a surface is. A
result then names it, with what the lowest point of each cell leaves out
([The lowest point of each cell](#the-lowest-point-of-each-cell)), and no longer
says that nobody chose it.

On the command line `ohl` starts the same way at every run: the surface of the
checks, else the only one, named on a line of its own; of several without a
choice none, said.

## Point clouds

### Coordinates on the cloud's scale

A point cloud is stored in the project in blocks of one chunk (64 m
square by default) and one class, its coordinates as integers of the
cloud's **scale** (0.001 m) relative to the chunk
([Point clouds](../user-guide/project.md#point-clouds)). A point
imported from a LAS/LAZ file is rounded to the scale: within 0.5 mm of
where the file put it. Exported again, it is written on the same scale:
the same coordinates. The **chunk size** (8–1024 m) changes only how the
points are grouped (how much a check or the view reads at a time), never
a coordinate.

The coordinate system given at the import is kept with the cloud as a
label. The files' own systems are checked against the project's before
a point is read ([below](#the-files-coordinate-systems)); the import
also warns about each file lying far from the line (it is read anyway).
Heights: see [Heights](#heights).

### The files' coordinate systems

A LAS/LAZ file names its coordinate system in its header's records
(ASPRS LAS specification, not yet in the project's reference library):
LAS 1.4 by a **WKT** record (`LASF_Projection`, record 2112), older
files by **GeoTIFF keys** (`LASF_Projection`, record 34735: the
projected system, key 3072, else the geographic one, 2048; the vertical
one, 4096; a code from 1024 is an EPSG code, 32767 user-defined, named
by its citation). A WKT text is read by its structure
(`ohl_crs::wkt::parts`): a compound system (`COMPD_CS`, `COMPOUNDCRS`)
gives a plan part and a vertical part, each with its own
`AUTHORITY["EPSG", …]` or `ID["EPSG", …]` (not its datum's inside it); a
part without a code is matched by its name among the EPSG registry's
systems. Each part is compared with the project's — its line's
coordinate system (a compound `EPSG:2056+5728` gives both) and height
datum (`ohl_lidar::crs::check`):

| The file's part | Compared with the project's | Result |
|---|---|---|
| plan system | the same (equal code or the same definition) | imported |
| plan system | another, the **same datum** (both definitions place the same ellipsoid the same way: `ohl_crs::same_datum`) | refused, unless **Convert** is ticked: then every point goes through the projections only (no datum shift), exact to the millimetre, before it is rounded to the cloud's scale |
| plan system | another, a datum shift between them | refused (the Helmert approximation of some datums is not exact) |
| heights | another code | refused: heights are never converted (no geoid model) |
| none given, or not identified | — | imported, *coordinate system not given in the file — taken as the project's* (or *not identified — check it*) in the result and kept in the cloud's notes |

- **NOT ON THE SAFE SIDE — a file naming no system.** What is left out:
  the check of its coordinates and heights; it is taken as in the
  project's systems. Why it can be unsafe: a file in another plan system
  lands elsewhere (warned when far from the line only), one in other
  heights puts the ground higher or lower ([Heights](#heights)). What
  makes it safe: the warning, kept with the cloud, read and the file's
  systems checked with whoever made the survey — the structures'
  foundations on the ground, a known point compared.

### The share shown

The 3D view draws a **share** of the cloud near the camera (default
25 %; classes of up to 20 000 points always whole), thinned farther away
by the [Level of detail](../user-guide/desktop-app.md#level-of-detail)
table, or streamed under a point budget. This is **display only**: the
ground, the checks, vegetation and the as-built wires read every stored
point of the classes they need.

![The share of points held near the camera, a quarter of it from 500 m, a twentieth from 1.5 km, nothing beyond 3 km](../images/terrain/survey-share.svg)

A point not drawn cannot be clicked or snapped to
([Clicking LiDAR points](../user-guide/desktop-app.md#level-of-detail)).

### Changing points

A point changed by the Edit tool (its coordinates, its class) is taken
out of its block and put into the block of its new chunk and class,
rounded to the scale (`change_points`,
[Changing points](../user-guide/project.md#changing-points)). Undo puts
every stored byte back. A point moved or reclassified changes what the
checks find: the ground built from the cloud is built again, the
clearance checks run again, the results computed from points (vegetation,
as-built wires, the clearance windows) say they are out of date.

### Withheld points

A point **withheld** (the Edit window's action *withhold (delete)*;
decided 2026-12-08: "delete as *withheld* (the LAS flag), a purge
later") keeps everything it had — coordinates, class, intensity,
returns — but is stored apart, in blocks of withheld points as the
others are stored (`pointcloud_withheld`). Nothing that reads the cloud
reads those blocks: the views do not draw a withheld point, the checks
do not take it, an export does not write it, the counts per class do not
count it. It is the LAS *withheld* flag (a point to be ignored, kept in
the file) kept as a place instead of a bit, so that a view or a check
never has to test it point by point and an older build, which does not
know the blocks, sees the point gone too.

Withholding is a change of the point's block, exactly as a change of its
class is: the point leaves its block and joins the withheld block of its
chunk and class; the undo puts it back at its place — every stored byte
as before, the levels of detail too. So a withhold is logged as the
points it changed (some 7.5 bytes a point), never as a copy of the
cloud.

**NOT ON THE SAFE SIDE.** A check leaves the withheld points out. What is
left out: every withheld point of the classes the check reads. Why it can
be unsafe: a point withheld by mistake that is real — a tree, a building,
the ground nearer the wires than the points kept, a point of a wire
fitted — is not taken into account, so a clearance can come out larger
than it is. What makes it safe: each point withheld was a wrong point
(noise, a bird, a vehicle passing, a duplicate). So it is never silent:
every check that reads the cloud says how many withheld points of its
classes it left out (the vegetation, wire clearance, clearance window,
spotting and as-built wire results, the words of a ground built from the
LiDAR ground classes, the CLI's naming of the cloud), and the results
computed before are marked out of date when points are withheld or
restored. Edit › Undo restores them. Where their number cannot be read, it
is not taken for none: the check is NOT CHECKED, with the reason. The same
holds for the class scheme, by whose roles a check chooses its points.

### Actions on many points

An action is one selection and one change (withhold, a class) applied as
**one undo step**. One command of the log takes at most 10⁶ points; an
action on more (up to 5 × 10⁶) is several commands in one batch — one log
entry, all or nothing. Held in memory three times while it is applied
(the changes asked, as applied, and their inverse: some 100 bytes a point
each, so about 1.5 GB at 5 × 10⁶ points), which is why an action is
limited and a larger selection is split by area. From 10⁵ points on the
action (and its undo or redo) runs in the background with its progress
and **Stop**; a Stop refuses the whole action — nothing is changed, the
log keeps no entry. The time before Apply is an estimate from measured
rates ([Performance](../development/performance.md#lidar-points-withheld-and-changed-o41-2026-12-13)).

### Selecting LiDAR points

The LiDAR editing window ([Edit LiDAR points](../user-guide/tools-terrain.md#edit-lidar-points))
selects points by a **description**, never by the points a view draws
(a view far away draws a share of them): the description is decided for
every point stored in the project file.

**Steps and set operations.** A selection is a list of steps applied in
order to a set that starts empty. Each step holds the points meeting
every criterion it ticks (none ticked: every point); *add* joins its
points to the set (union), *subtract* takes them away (difference),
*intersect* keeps only the points also in it (intersection). *Invert*
then takes every point of the cloud not in the set. So an empty
selection holds no point, its inverse every point, and the inverse of
every point none. The action *crop* is a withhold of the inverse; a
class change leaves out the points of the new class already.

**Each criterion, exactly.** A point is decided from its stored integer
coordinates (on the cloud's scale, 1 mm by default) and its stored
class, intensity and return:

- **An area** is a closed polygon in plan (x, y). A point lies inside
  when it is within half the cloud's scale of an edge (the edge belongs
  to the area), else when a ray from it crosses the edges an odd number
  of times (the even–odd rule). *Outside* is every point not inside, so
  a point on the edge is never both, never neither. An area of fewer
  than three corners or enclosing nothing is refused.
- **A height band** holds a point whose height above the surface at its
  (x, y), z − h(x, y), lies from *from* to *to* (both included; negative
  below). h is the surface's own interpolation (on a terrain surface,
  linear on its triangle). Where the surface has no height — outside its
  triangles — the point is not in the band; these points are counted
  and said in the preview.
- **Classes, intensity, returns** are compared as stored; the return
  number is the stored one (1: the first of its pulse), *last* the return
  whose number is its pulse's number of returns. Both ends of a range are
  included.

**Blocks decided whole.** The cloud is stored in blocks, one per square
chunk of the plan and class ([Point clouds](#point-clouds)). Before a
block is read it is decided as a whole from its chunk's rectangle and
its class: the class decides it exactly; an area decides it when no edge
of the polygon passes through the rectangle (grown by the half scale on
each side), then every point of the rectangle is on the same side as its
centre. A block wholly out is not read; one wholly in is counted from
its stored count (the preview) or taken whole (Apply); the others are
read and every point decided. The band, the intensity and the returns
are always decided point by point. The result is the same as deciding
every point; tests compare it point by point on a cloud of 16 000
points.

**What is approximate.** Nothing in the selection itself: the decision
is exact on the stored points. The band is as exact as its surface: a
TIN built from the ground points, or imported, is itself an
approximation of the ground (its triangles between measured points), so
a point near the band's limits can be in or out by the surface's own
error there.

**NOT ON THE SAFE SIDE (a crop with a band).** What is left out: points
where the band's surface has no height are never in the band, so a crop
whose selection holds a band withholds them. Why it can be unsafe: real
points beyond the surface — a tree, a building, the ground at a corridor
edge — go from every check, so a clearance there can come out larger
than it is. What makes it safe: a surface covering the whole corridor
(the preview then counts no such point); else the preview says how many
there are, and the withheld points can be restored (the action *restore
withheld*, or Edit › Undo).

**Large selections.** One action changes at most 5 × 10⁶ points
([Actions on many points](#actions-on-many-points)). A larger selection
is offered split by area — the cloud's blocks in order of their chunks,
cut every 5 × 10⁶ points — into several actions, each its own undo step;
the split must be ticked before Apply. A Stop during the split keeps the
actions already applied (said), the one under way changes nothing.

### Duplicate points

The **Clean** section of the LiDAR editing window
([Clean: duplicate points](../user-guide/tools-terrain.md#clean-duplicate-points))
and `ohl pointcloud dedup` find duplicate points over the whole cloud
(decided 2026-12-08: duplicates within 5 mm, the first imported kept,
same-place points of another class reported only). Withheld points are
not looked at: they are already gone for every view and check.

**Three kinds, decided exactly.** Each point is decided from its stored
integer coordinates (on the cloud's scale, 1 mm by default) and its
stored class:

- **Exact**: two or more points of one class at the same stored
  coordinates. Of each such place one point is kept; the others are the
  *copies* the action withholds. Counted: the copies (the point kept
  not).
- **Same place, another class**: points at the same stored coordinates
  as a point of another class. Every such point is counted, in its
  class.
- **Near**: points of one class whose distance in 3D from another,
  √(Δx² + Δy² + Δz²), is at most 5 mm (both ends included), not at the
  same place. Every such point is counted once, in its class, however
  many points it is near. On the 1 mm scale the test is on whole numbers
  (Δx² + Δy² + Δz² ≤ 25), so no rounding decides it.

**Which point is kept, and why.** The first imported. The store keeps a
block's points sorted by plan position; since 2026-12-13 an import puts
the points already stored before the new ones and sorts *stably*, so
points at one place keep the order they were imported in (a file's
points in the file's order). The first of a place in its block is
therefore the first imported, and that one is kept: a later survey
repeating a point does not replace the one the project was designed
with. Blocks written before 2026-12-13 keep an order that is fixed but
not the import's (the sort did not keep the order of points at one
place): there the first in the block is kept all the same — a fixed,
repeatable choice, but not necessarily the first imported. The copies
of a place may differ from the point kept in intensity or return
number; only the coordinates and the class make a duplicate.

**Only reported, and why that is the safe side.** Points at one place
with different classes are one surface point classified twice (e.g. by
two flight strips); which class is right is not for a rule to decide,
and withholding either could take a vegetation or a building point out
of a clearance check. Near points of one class are, in a survey of
overlapping flight strips, real measurements of the same surface a few
millimetres apart; withholding them would thin the cloud where it is
densest and change nothing a check needs. Keeping both is never less
safe: a check reads every point, and a point counted twice cannot make a
clearance larger.

**How they are found.** Chunk by chunk (all classes of a chunk read
together), so the memory is one batch of chunks (about 10⁶ points, or
one chunk when larger), never the whole cloud:

1. Each point gets a plan **cell** of side *t* + 1 units (*t* = 5 units
   for 5 mm on the 1 mm scale): two points within 5 mm lie in the same
   or in neighbouring cells.
2. The chunk's points are sorted by cell, height, position, class and
   index. Points at one place are then next to each other: runs of the
   same coordinates give the exact copies (same class; the lowest index,
   the first imported, kept) and the places shared by two classes.
3. Each cell is compared with itself and with its neighbours after it
   (above, and the three to the right), each pair of cells once; within
   a pair, only points within 5 mm in height are compared (both sorted
   by height). A pair of one class within 5 mm, not at the same place,
   marks both points near.
4. **Chunk borders.** The points within 5 mm of their chunk's edge are
   kept aside with whether they are near already (about 4 × 5 mm / 64 m
   of the points, 0.03 %). When every chunk is done they are compared the
   same way, only pairs from different chunks counting: a point near one
   across the border, not yet near in its own chunk, is counted then. A
   pair across a corner (diagonal chunks) is found the same way. Two
   points at one place always lie in one chunk.

Chunks are decided in parallel (up to 8 cores) and merged in chunk
order: the result is the same every time. Tests plant duplicates of
each kind inside chunks, across a chunk's edge and its corner, and
compare a dense cloud of 2 200 points in 36 chunks with a comparison of
every pair.

**Examples to check by hand.** Up to ten pairs per kind and class are
kept, in chunk order, each with its distance; the window's ⤴ selects
both points and brings the 3D view within 3 m of them. Withholding is
then one action, one undo step (split by area above 5 × 10⁶ points as a
selection is: [Selecting LiDAR points](#selecting-lidar-points)); the
withheld copies stay in the project, restorable.

**What is approximate.** Nothing: the decision is exact on the stored
coordinates. Points that were different in the files but round to the
same millimetre on import are exact duplicates here (the scale is the
cloud's resolution).

### Overlapping tiles at import

Files added to a cloud that already holds points
([Files over points already stored](../user-guide/lidar-points.md#files-over-points-already-stored)):

- **The footprint** of a file is the rectangle of its header's bounds
  (the lowest and highest x and y the LAS header gives for its points),
  its corners converted with the points when the files are in another
  coordinate system (the edges straight between them). A point on a
  footprint's edge is inside it (as for an area:
  [Selecting LiDAR points](#selecting-lidar-points)).
- **Counted before the choice**: the stored points inside the
  footprints, per class (blocks wholly inside counted from their stored
  counts), and — reading only the files whose footprint holds stored
  points — their points already stored exactly (same coordinates on the
  cloud's scale, same class). Points repeated within the new files are
  not counted there.
- **Add all** (the default): every point added; where flight strips
  overlap both sets stay (real data, as near duplicates are).
- **Skip duplicates**: a new point at the same stored coordinates as a
  point of its class already in the cloud — stored before, or from an
  earlier file of the same import — is not added; the stored one, the
  first imported, stays (the rule of exact duplicates above). Points
  repeated within one file are added; *Find duplicates* finds them.
- **Replace the area**: before any point is added, the stored points
  inside the footprints are withheld (in bands of chunk columns of about
  10⁶ points), then every new point is added. The withheld points stay
  in the project and are restored with the LiDAR editing window's
  *restore withheld*. An import is not an undo step of the project's log,
  so Edit › Undo does not restore them.

**NOT ON THE SAFE SIDE (replace the area).** What is left out: every
stored point inside a file's rectangle, also where the new file has no
point (a tile cut along a boundary, a gap in its survey). Why it can be
unsafe: a tree or a building measured only by the old survey goes from
every check there, so a clearance can come out larger than it is. What
makes it safe: files covering their rectangles (a regular tiling); the
import says how many points it withheld, every check says how many
withheld points it left out, and *restore withheld* over the area
brings them back. Add all or skip duplicates withhold nothing.

### LAS export

Points are written as LAS 1.4 point format 6 (classes 0–255; LAZ when
the file ends in `.laz`), on the cloud's scale, with their class,
intensity and return number and count as imported; colours, GPS times
and extra bytes are not kept at import, so they are not written.
**Only around the line** writes the points inside one north-up
rectangle: the smallest rectangle round every structure of the line,
grown by the margin on every side (`survey_io::line_area`). Kept so
(decided 2026-12-07): simple, and never too little — a line that turns
gets the corners between too; the window's note says so.

![The line's structures seen from above; the export rectangle is the structures' extent grown by the margin, not a band along the line](../images/terrain/export-area.svg)

## Class schemes

A class number means what the survey's specification says. A **class
scheme** (`.ohlc`) names every class and gives it **roles**; every tool
selects classes by role (`ground`, `vegetation`, `conductor`,
`building`, …), so any classification works
([Class schemes](../user-guide/terrain.md#class-schemes-ohlc)). A
class's display colour is its own (`color`), else one from its roles, in
this order: noise magenta, vegetation green, building, substation or
tank red, water blue, conductor, wire or jumper yellow, railway or
ropeway violet, road or bridge grey, structure, pole or insulator white,
ground brown, any other blue-grey (`scene::role_color`). A colour
changes nothing but the drawing; a **role** changes what the checks
read: a scheme chosen for a project decides which points are ground,
vegetation or wires for that user's checks.

### Survey codes

A survey point's feature code takes a class of the scheme through its
`[[survey_code]]` entries (decided 2026-12-08: the same classes and
roles as the LiDAR points, one rule set for both;
`ohl_lidar::survey::split`):

- a code with **no entry** (or no code): the point is ground, as
  before; the codes not mapped are counted and listed;
- a **ground class** (the `ground` role): the point stays in the TIN; it
  is also a target of the point rules of its class, raised by the
  entry's height (a road surface with a vehicle on it);
- **any other class**: the point leaves the TIN — the ground is
  triangulated from the others, so a crossing wire or a roof surveyed
  among the ground points no longer makes a bump — and is a target of
  the point rules of its class only, raised by the entry's height (an
  object surveyed at its foot).

A target is checked as a LiDAR point of its class is: the vertical and
radial measures, `vertical_band`, *down to the ground*
([Clearances](clearances.md)). **On the safe side?** Taking a point out
of the TIN lowers the ground there to what its neighbours give: safe
only because the point is checked as an object instead, by the rules of
its class. Where no point rule of a check takes the class, the point is
checked by nothing and the results say so, **NOT ON THE SAFE SIDE**: a
wire can come closer to that object than any rule allows without a
finding — a rule on the class (or its role), or a ground class for the
code, makes it safe. The height is the user's: a height too low puts
the target too low (a smaller clearance would be found with the true
one), so it is a value to take from the object, not to guess low. A
point whose code maps to a ground class with a height stays in the TIN
at its surveyed height (the ground stays true) and the raised target is
an extra target. Breaklines keep joining the points of their id that
stay ground (a point left out of a road edge joins its neighbours).
Cost: one pattern match per point and entry, and the triangulation of
the points that stay (as before); a survey file is read once when the
project opens and sorted again in milliseconds when the codes change.

### Survey points kept with a surface

A survey imported into a project keeps its points with the surface
(O28 question 1, O37; *built, in active development — not approved
yet*). Two grounds are made from them:

- **the stored mesh**: every point **on**, triangulated with the
  surface's longest side, codes **unsorted** — what every reader of the
  surface takes (`ohl zones`, the exports, a rule's own surface, the
  surface of the checks when it is not the ground). A coded object (a
  crossing wire, a roof) is a bump in it: the ground is higher there than
  it is, so a ground clearance measured to it is smaller than the true
  one — **conservative**; the object is not a target of its own there.
- **the desktop's ground**, when the surface is the ground: the points on
  sorted by the class scheme's survey codes as a survey file's are
  ([Survey codes](#survey-codes)).

**Points turned off or filtered out on import** are in neither: the
ground between their neighbours is interpolated, and they are no target.
**NOT ON THE SAFE SIDE**, and said by every check reading the survey with
the counts: *what is left out*: the points turned off and filtered out;
*why it can be unsafe*: a point left out that is real ground higher than
its neighbours, or a real obstacle, would be nearer the wires than
checked; *what makes it safe*: leaving out only wrong points (a
mis-measurement, a duplicate) or points away from the line — the list is
in the Survey points window, where they are turned on again. Each change
of the points is one logged command applied in one transaction with the
mesh triangulated again; the clearance results on the ground are then out
of date.

## Coordinate systems

### Transformations

A coordinate system is an EPSG code (its definition from the EPSG
registry as a proj4 string) or a proj4 string (`ohl_crs`, the pure-Rust
port [proj4rs](https://crates.io/crates/proj4rs)). A point goes from one
system to another by

1. the inverse projection of the first system: easting, northing →
   longitude, latitude on its ellipsoid;
2. the **datum shift**: to geocentric \\( X, Y, Z \\) on the first
   ellipsoid, the seven-parameter Helmert transformation of its
   definition (`+towgs84`: three shifts, three rotations, a scale) to
   WGS84 and the inverse one to the second datum, back to longitude,
   latitude on the second ellipsoid;
3. the projection of the second system.

Within one datum step 2 is empty. Datums whose official transformation
uses a distortion grid (LV03 ↔ LV95, NAD27 ↔ NAD83) are approximated by
their Helmert parameters only; the accuracy reached is in the user
guide's [Accuracy](../user-guide/coordinates.md#accuracy).

### Heights

![A cut through the earth: the ellipsoid, the geoid above or below it, a point; H its height above the geoid, h above the ellipsoid, N = h − H the geoid height](../images/terrain/heights.svg)

Lines, surveys and LiDAR are usually in **orthometric** heights
\\( H \\) (above the geoid, a height system such as LN02 or LHN95); GNSS
gives **ellipsoidal** heights \\( h = H + N \\), \\( N \\) the geoid
height. By default heights are **kept**: \\( H \\) passes through a
transformation unchanged, no geoid model applied. **Heights are
ellipsoidal** passes them through the datum shift as \\( h \\) (the
\\( Z \\) of step 2), for GNSS heights only.

- **NOT ON THE SAFE SIDE — heights of another datum.** What is left out:
  a conversion between height systems; every source's heights (line,
  survey, terrain surface, point cloud) are taken as they are, and the
  project's **height datum** is a label for the sheets, converting
  nothing. Why it can be unsafe: a survey or a cloud in ellipsoidal
  heights (or another height system) imported into a project in
  orthometric heights puts the ground higher or lower by the difference
  — tens of metres between ellipsoidal and orthometric heights, a few
  decimetres between two national height systems — and a ground put too
  low makes every clearance to it too large. What makes it safe: every
  source in the same height system. A LAS/LAZ file that names its height
  system is refused when it is another than the project's height datum
  ([The files' coordinate systems](#the-files-coordinate-systems)): no
  transformation between two height systems is defined offline (decided
  2026-12-08: converted only where one is; a geoid model, which would
  convert ellipsoidal heights, is not included). A file naming none, a
  survey file and a terrain surface (whose formats name no height
  system) are imported with the warning *coordinate system not given in
  the file — taken as the project's* (or their plan system converted, the
  heights kept): check them when imported (the structures' foundations
  on the ground, a known point compared).

### Grid distances

A projection keeps angles (the conformal ones used for lines) but not
lengths: a distance in the grid is the true one on the ellipsoid times
the projection's **scale factor** at that place (and the height's
reduction to the ellipsoid). The same span is a few centimetres longer or
shorter in another projection (82.206 m in LV95 is 82.183 m in UTM 32N).
**Reproject project** moves every point; span lengths, and so sags and
tensions, follow the new grid: check spans and stringing after.

- **Simplification:** a span's length is its grid length in the project's
  system, not its length on the ground (the scale factor and the height
  reduction left out, a few hundred parts per million at most in a
  national grid). It goes either way for a sag; for the conformal
  national grids lines are designed in, the difference is a few
  centimetres a kilometre.

## Backgrounds

### Where an image lies

An orthophoto or map is placed by its **world file** or its GeoTIFF
tags: north-up only (`ohl_background::georef`). A world file holds six
numbers \\( A, D, B, E, C, F \\) (one per line): \\( A \\) the pixel
width, \\( D, B \\) the rotation terms (must be 0: a rotated image is
refused), \\( E \\) the pixel height (negative: rows go south),
\\( C, F \\) the easting and northing of the centre of the upper-left
pixel. The image's corner is then \\( (C - A/2,\ F - E/2) \\), and it
spans \\( A \\) times its width east and \\( |E| \\) times its height
south.

![A north-up image's pixel grid: the centre of the upper-left pixel is C, F; A the pixel width, −E the pixel height; the six lines of the world file](../images/terrain/world-file.svg)

The image is cut into JPEG tiles of 256 pixels with a zoom pyramid (each
level half the last), drawn under the plan view: what is shown is the
image, resampled by the tiles; **nothing is measured on it**, it is
a background only.

### DXF drawings

A DXF drawing is read in its own coordinates (taken as the project's
system and units), each entity at its own heights; nothing is draped on
the ground and nothing is checked against it. Its levels of detail
simplify its lines for the view only (0.2 m from 300 m, 1.5 m from
2 km, by default).

### The height model

*Built 2026-12-15, in active development — not approved yet.* A height
model (GeoTIFF height tiles or ESRI ASCII grids, user guide:
[Height model](../user-guide/terrain-height-model.md)) is kept as a
**background only**: no clearance, profile, placement or other check
reads it; they keep reading the project's own ground (the active
surface, the LiDAR ground). It is shaded in the 3D view and drawn as a
relief under the plan view, both from the same stored tiles
(`ohl_background::height`).

**The pyramid.** Level 0 is the files' own grid: one height per sample,
at the sample's centre (a GeoTIFF's corner, half a sample in). Level
\\( k \\) keeps every \\( 2^k \\)-th sample of level 0 each way, so its
samples **are** level-0 samples (no averaging) and a coarser surface
passes exactly through the finer one's samples where both have one. A
tile holds 256 × 256 cells, i.e. 257 × 257 samples: its last row and
column are the next tile's first, so a tile is meshed on its own. Full
detail (from level 0) is kept within the distance asked of the line;
beyond it, from the level asked (e.g. 16 m), up to the farther distance.
Where files overlap, the file last in name order wins (e.g. the newer
year, when the names carry it).

**The heights kept.** Each height is rounded to **1 cm** (at most
0.5 cm off the file's value; the files' own accuracy is decimetres).
The rounded heights are predicted from their west, north and north-west
neighbours \\( a, b, c \\) by the median edge predictor of LOCO-I
(Weinberger, Seroussi and Sapiro 2000): \\( \hat z = \min(a, b) \\) if
\\( c \ge \max(a, b) \\), \\( \max(a, b) \\) if \\( c \le \min(a, b) \\),
else \\( a + b - c \\). The residuals (zig-zag coded, their four bytes in
four planes) are compressed with Zstandard (RFC 8878); no-data samples are
kept in a bit mask. This is lossless at 1 cm. **Simplification:** heights
are kept at 1 cm, not at the file's float precision; for the view only,
nothing measures on them.

**The error of a tile.** For each tile the import keeps its
**deviation** \\( \delta \\): the largest vertical distance between its
samples and the surface the next coarser level draws there (that
level's samples, each of its cells drawn as two triangles split along
the diagonal from the north-east to the south-west corner, as the 3D
view meshes it: a sample on a cell's edge is measured from the edge's
middle, one at a cell's centre from the diagonal's middle). The error of a tile is how far
the surface it draws may lie from the finest level kept under it:

\\[ \varepsilon(T) = \max_{C \in \text{children}(T)} \big(\delta(C) + \varepsilon(C)\big), \qquad \varepsilon = 0 \text{ at the finest level kept} \\]

(an upper bound: the deviations add up level by level).

**Which tiles are drawn (3D).** Chunked levels of detail (Ulrich 2002):
a tile's error seen from the eye at distance \\( d \\) (the nearest
point of its box) covers

\\[ \rho = \frac{\varepsilon}{d} \cdot \frac{h}{2 \tan(\varphi / 2)} \\]

pixels, \\( h \\) the view's height in pixels and \\( \varphi \\) its
vertical field of view (the projection of a vertex's error in
Lindstrom et al. 1996). Each frame, starting from the coarsest tiles in
view, the tile with the largest \\( \rho \\) is replaced by its children
while \\( \rho \\) is above the error allowed (2 px by default) and the
triangles drawn stay within the budget (3 million by default; both on
the Level of detail page). Where only some of a tile's children are
kept (the edge of the full detail), the tile is drawn with those
quarters left out. Tiles of different levels side by side would leave
cracks; each tile has a **skirt**, a band down from its edges as deep as
its error plus one sample spacing, which closes them. Tiles are read
and meshed in the background; until a tile is read its nearest coarser
tile read is drawn, so a frame never waits. **Simplification:** the
3D view draws the height model 1 m lower than its heights, so the
project's own ground (within 1 m of it) is drawn over it without
flicker; where the project's ground lies more than 1 m below the height
model, the height model hides it — hide the height model there
(Project › Terrain › Backgrounds).

**With a server's photos over it** (OHL-Design's 3D view) the ground is
drawn in squares of 32 × 32 cells, each a photo tile's square, two
triangles a cell split from north-east to south-west. Its heights are the
project's height model's or the server's, bilinear, 1 m low. Unlike the height model alone it
never covers the project's own ground: over each triangle of a cell the
drawn surface and a triangle of the project's ground are two planes, so
their difference is largest at a corner of the polygon both share. The
cell's three corners go down by the largest difference found, plus 1 m, and by
no more. Along a slope both follow that is only what they differ by, however wide
the cell. Cells of 128 m and wider are held against the lowest place of each
16 m square of the ground instead; they are drawn from afar only.
**Simplification:** a corner lowered lowers the neighbouring cells with it, which shows as a
trench of up to a cell's width beside the project's ground. For looking at
only: nothing reads these heights.

**The shading.** Each sample's slope and aspect come from Horn's 3 × 3
gradients (Horn 1981):

\\[ \frac{\partial z}{\partial x} = \frac{(z_{3} + 2z_{6} + z_{9}) - (z_{1} + 2z_{4} + z_{7})}{8\,s}, \qquad
\frac{\partial z}{\partial y} = \frac{(z_{1} + 2z_{2} + z_{3}) - (z_{7} + 2z_{8} + z_{9})}{8\,s} \\]

(\\( z_1 \dots z_9 \\) the neighbours row by row from the north-west,
\\( s \\) the spacing), i.e. the mean, weighted 1, 2, 1, of the central
differences of the three rows (columns). At a tile's edge and next to
no data a row's difference is one-sided (\\( (z_6 - z_5)/s \\) when
\\( z_4 \\) is missing) and a row without its middle sample is left out
of the mean, so a plane is shaded alike up to the tile's edge and two
tiles meet without a seam. The gradients are multiplied by the slope
exaggeration of the display settings. The light falling on it, for a
sun at zenith angle \\( \theta = 90° - \text{altitude} \\) and azimuth
\\( \alpha \\) (clockwise from north), is the reflectance of a
Lambertian surface in Horn's paper:

\\[ L = \max\big(0,\ \cos\theta \cos\beta + \sin\theta \sin\beta \cos(\alpha' - A)\big) \\]

with \\( \beta \\) the slope, \\( A \\) the aspect and \\( \alpha' \\)
the sun's direction in the aspect's angle convention (the cosine of the
angle between the surface's normal and the sun; a test checks it
against that cosine on planes). The colour is \\( (0.3 + 0.7 L) \\)
times a height tint (green, ochre, grey, white from the lowest to the
highest height of the model) or a grey. The plan view draws the tiles
of the level whose spacing is not finer than a screen pixel over the
coarser ones.

### Aerial photos in tiles

*Built 2026-12-27, in active development — not approved yet.* The aerial
photos of a server's [terrain background](../user-guide/server-background.md)
are **pictures only**: nothing is measured on them and no check reads
them (`ohl_background::photo`).

**The grid.** Square tiles of 256 × 256 pixels, columns east and rows
south from one corner that never moves. Level 0 has the pixel \\( p \\) of
the finest picture of the first import, level \\( k \\) pixels of
\\( 2^k p \\) (\\( k \\) may be negative: finer pictures added later). A
picture of pixel \\( q \\) gives the tiles of level
\\( k = \operatorname{round}(\log_2 (q / p)) \\): never more than
\\( \sqrt{2} \\) finer or coarser than itself. Where its pixels lie on the
grid's they are taken as they are; else each is interpolated between the
four around it. **Simplification:** a picture with pixels of the grid's
size that is shifted against it gives each tile the nearest of its
pixels, at most half a pixel off its place.

**Which tiles.** From the pictures' own level within the distance asked
of the lines, and from the far level on everywhere. The corridor is
chosen in whole squares of the last level before the far one (some 200 m
wide with pixels of 10 cm), each measured from its rectangle to the
line's nearest straight piece: so it is a little wider than asked, and no
tile holds its edge. The lines are the alignments; where a structure has
none within 50 m, the straight spans of its sections, and without spans
the structures one after the other (up to 2 km apart). A far tile is made
of the coarsest pictures that show all that any of them shows of it,
else of all there are.

**The coarser levels.** Each pixel is the mean of the four finer ones on
it that show a picture. A tile already made of a coarse picture keeps it
where there is no finer one. **Not at the far level beside a corridor:**
its tiles, and so all coarser ones, are made of the pictures alone and
are the same wherever the lines run. Only the finer levels tell where
that is.

**What is kept.** A tile is a JPEG (baseline, quality 85 unless asked
otherwise, no chroma subsampling), the only thing that loses anything,
and exactly, one bit a pixel, where there is no picture: transparent, of
the value the file names as "no data", or beyond the picture's edge.
**Simplification:** a coarser level is made of tiles that went through
JPEG once per level; and a tile all black or all white counts as no
picture, for that is how producers fill gaps.

**Room and time before it runs** are measured on up to three of the
pictures to be read, taken along the way: the time to decode them for
each pixel, and the bytes and time of up to 24 of their tiles for each
level; then multiplied by what is to be made. Several threads are
counted at 0.8 of one's rate each. It is never less than reading all the
pictures one after the other takes at the rate measured, nor than writing
400 MB a second.

## Lines on the ground beside the line

**View › Lines on the ground beside the line** draws, on each side, the
outer edge of the band within a **distance** \\( d \\) of the line:
display only, never a check, never written to a result
(`crate::ground_lines`).

![A line of three spans from above: the wires in still air and blown out from both sides; the line on the ground the distance beyond the outermost wire on each side, bulging where the span swings out, closed round the end; the option from the line's axis](../images/terrain/ground-lines-band.svg)

### The band

From the **outermost conductor** (the default): the line is taken as it
is built — every span of every section between two structures (a span
held by several sections, or by several weather cases, once with all
their wires), whatever route, branch or alignment it is on, in its own
direction. Along each span, across its own chord every 2 m, the line
takes on each side the point farthest out that is still within \\( d \\)
of a wire of that span (or of the jumpers at its ends; a jumper on a tap
in a span counts with that span), in any weather case displayed and
**both wind sides**: the outer edge of the band, so a span blown out by
the wind bulges outward in its middle. Every subconductor of a bundle
counts. From the **line's axis**: the same with the alignment instead of
the wires (every leg of every alignment), the same in every weather case.

The sides are followed from span to span round each structure: on the
outer side of an angle the cross direction turns about the structure in
steps of 5° and the line rounds the corner at \\( d \\); on the inner
side — of an angle, or between a branch and the route it leaves — the
lines of the spans cross and are cut off where they meet. **At an end**
(a structure with one span: the last tower, a portal, a substation
gantry) the line closes round it: 180° in steps of 5°, \\( d \\) beyond
the ends of the wires and jumpers there (round a single wire's end,
straight across between the outermost ones when there are several) —
never nearer than \\( d \\) to a wire (decided 2026-10-22: a square end
would leave the distance round the wires' ends unkept). Where a span
holds no wire within \\( d \\) of its chord, the line is broken there.
Last, whatever still lies within \\( d \\) of a wire of another span —
another route beside or across, with *One envelope for all routes* — is
cut off and the pieces are joined where they cut each other: the outer
envelope, never crossing itself.

- **Simplification:** between its points every 2 m the line is straight;
  where a blown-out conductor curves sharply near its clamp, or round a
  wire's end, it may come a few centimetres nearer than \\( d \\) (on a
  circle of 10 m, 5 cm at most). The lines are a drawing, not a check:
  a distance to keep is checked by the clearance windows.

### Draped on the ground

The plan line is draped on the active terrain surface (or the survey file
given), with a point where it crosses each triangle edge, so it follows
the TIN exactly; broken where it leaves the surface. Without a terrain
surface it lies on the ground built from the LiDAR ground classes
([above](#ground-from-lidar)) within the LiDAR corridor: the model's
(60 m by default; the checks' ground), or a wider one of the lines' own
(up to 200 m, built in the background, the checks' ground unchanged).
Without either, the heights of the alignment's points, linear along it,
every 2 m. Drawn 0.2 m above the ground in the 3D view so that the
ground does not hide it.

## Legs, guys and stakes on the ground

What the staking table sets out at each structure
([Staking table](../user-guide/staking-table.md);
`ohl_construction::legs`, `ohl_construction::stakes`): where each leg
and each guy meets the ground, the extension of the structure's type to
choose, and the reference stakes. Post-processing of the line as placed
and the terrain surface ([height between the points](#height-between-the-points));
nothing is solved.

### Where a leg meets the ground

A foot \\( F \\) is a supported joint of the structure's type with the
structure's extension, placed as the structure places it (its height
adjustment applied). Its **leg member** is, of the members ending at it
(guys left out), the one rising most steeply to a joint \\( O \\) above it
— the member a leg extension stretches. The leg's line below the foot
runs along

\\[ \mathbf d = \frac{F - O}{\lvert F - O \rvert}, \qquad
\mathbf p(s) = F + s\,\mathbf d , \\]

(straight down when no member rises from the foot), at the **batter**
\\( \arccos(-d_z) \\) from the vertical. With \\( g(x, y) \\) the ground's
height,

- the **reveal** is \\( r = F_z - g(F_x, F_y) \\): the foot's height above
  the ground straight below it (negative: in the ground);
- the **length to the ground** \\( s^\ast \\) is the first zero of the gap
  \\( f(s) = p_z(s) - g(p_x(s), p_y(s)) \\) from \\( s = 0 \\): searched
  down the leg (\\( s > 0 \\)) when \\( r \ge 0 \\), up it (\\( s < 0 \\))
  when the foot is in the ground; in steps of 0.25 m up to 50 m, the step
  where \\( f \\) changes sign halved down to 0.1 mm and the last interval
  taken by a straight line between its ends (exact within one triangle
  of the surface, where \\( g \\) is a plane);
- the leg member's length to the ground is \\( \lvert F - O \rvert + s^\ast \\).

A foot whose ground is unknown (outside the surface), or whose line
leaves the surface before it meets the ground, gets no value: it is
said, never guessed.

- **Simplification:** a crossing of the ground and back within one
  0.25 m step is not seen; the triangles of a survey or LiDAR surface
  are larger than that, and the first crossing found is the one the
  leg reaches first.
- **NOT ON THE SAFE SIDE — the ground under a foot.** Left out: the
  ground's shape around the foot (the foundation's width) and the
  surface's accuracy between its points; the reveal is taken straight
  below the foot's centre. Why it can be unsafe: on a slope the ground
  at the foundation's downhill edge is lower than below its centre, so
  the foundation is shallower there than the reveal says. What makes it
  safe: keep the least reveal above the foundation's half-width times
  the slope, and survey each leg's spot before the foundations are set.

### The extension to choose

The reveals asked, \\( [r_{\min}, r_{\max}] \\) (0 to 1 m by default), are
what the foundations take: a foot higher than \\( r_{\max} \\) is **short
of the ground**, one lower than \\( r_{\min} \\) **too deep**. The
candidates are the extensions of the structure's type of the
structure's own height (the same `dz`: the attachment points, the sags
and the clearances stay as they are) — the type as written among them
when its height is that — each foot placed with the extension's legs
lowered along their leg members ([Extensions and leg extensions](../user-guide/structure-library.md#extensions-and-leg-extensions)).
In this order:

1. the extension as placed, when every foot is within the reveals;
2. else the one with every foot within them whose farthest reveal from
   the middle of the range is least (ties: the first in the type's
   file);
3. else the one with **every leg reaching the ground**
   (\\( r \le r_{\max} \\)) whose lowest reveal is highest — said, with
   by how much each foot stands deeper than asked;
4. else none: said, with by how much the least short one leaves each
   foot short.

- **Conservative:** an extension leaving a leg short of the ground is
  never chosen, not even the one nearest to fitting; a foot whose ground
  is unknown leaves the choice empty.
- **NOT ON THE SAFE SIDE — the structure as analysed.** Left out: the
  line's checks and the structure's analysis take the extension as
  placed; another extension chosen here changes the legs' lengths,
  their buckling and the forces in them. Why it can be unsafe: a longer
  leg buckles at a lower force than the one checked. What makes it safe:
  set the extension chosen on the structure in the line and run the
  structure checks again.

**A leg extension per leg** (decided 2026-12-13; [the format](../user-guide/structure-library.md#a-leg-extension-per-leg)).
A structure choosing its legs one by one from its type's set stands
here with them: each chosen leg's foot lies lower along its leg member
by the leg extension's \\( \Delta z \\), at
\\( \mathbf{p} = \mathbf{p}_0 + \hat{\mathbf{d}}\,\Delta z / (-\hat d_z) \\)
with \\( \hat{\mathbf{d}} \\) the leg member's unit direction downward
(straight down without one), the same rule as an extension's own leg.
Its reveal, the leg's line to the ground and the row *as placed* are
taken there; the attachment points do not move. Choosing each leg on
its own here is still to build.

### Guys

A guy is a cable member of the type from a joint \\( A \\) (its
attachment) to a supported joint \\( G \\) (its anchor). Its line
\\( \mathbf p(s) = A + s\,\mathbf u \\), \\( \mathbf u = (G - A) / \lvert G - A \rvert \\),
produced or shortened to the ground (the first zero of the gap as for a
leg, searched up to \\( 3 \lvert G - A \rvert + 50 \\) m) gives the
**anchor on the ground** \\( G' \\): the guy's **length** \\( \lvert G' - A \rvert \\),
its **lead** (the horizontal distance of \\( G' \\) from the structure's
centre) and bearing, its angle from the horizontal, and the ground's
**slope** at the anchor along the guy,
\\( \arctan\big( (g(G' + \mathbf e) - g(G' - \mathbf e)) / 2 \big) \\)
with \\( \mathbf e \\) the guy's direction in plan over 1 m (positive
rising away from the structure).

- **Simplification:** the length is the straight line; a guy's sag under
  its own weight lengthens it by about \\( (wL/H)^2 / 24 \\) of its length
  (\\( w \\) its weight per metre, \\( H \\) its tension), well under a
  millimetre per metre at a working pretension; the fittings' take-up
  sets the sag and the pretension on site.
- **NOT ON THE SAFE SIDE — a guy longer than modelled.** Left out: the
  length found here is not taken back into the structure's analysis,
  which has the type's anchor. Why it can be unsafe: a longer guy of the
  same direction is softer (its stretch for one force grows with its
  length), so the structure deflects more than analysed. What makes it
  safe: where the length here is much longer than modelled (both are
  listed), analyse the structure with the guy's length here.

### Reference stakes

At a structure on an alignment's run with structures \\( B \\) before and
\\( C \\) after it, the line's direction ahead is the sum of the two
spans' unit directions,

\\[ \mathbf t = \frac{\mathbf u_1 + \mathbf u_2}{\lvert \mathbf u_1 + \mathbf u_2 \rvert},
\qquad \mathbf u_1 = \frac{P - B}{\lvert P - B \rvert}, \;
\mathbf u_2 = \frac{C - P}{\lvert C - P \rvert}, \\]

(the one span's at the ends), and its right \\( \mathbf n = (t_y, -t_x) \\)
is the **bisector** of the line angle. The left and right reference
stakes lie at \\( Q \mp d\,\mathbf n \\), the ahead and back ones at
\\( Q \pm d\,\mathbf t \\), \\( Q \\) the structure hub (its centre) or the
centreline hub (the alignment's point at its station). Off an
alignment's run, or on none, the structure's own axes are taken (said).
Each point's station and offset are its projection onto the alignment
in plan (the closest point of its legs; a point in the outer wedge of an
angle point projects onto the angle point).

## Sources

The methods here are standard computational geometry (the Delaunay
triangulation, barycentric interpolation, the lower envelope of points
per cell) and the published definitions of the file formats and
coordinate systems: the ASPRS LAS specification (point formats,
classes), the LandXML schema (surfaces), the world-file convention of
georeferenced images, the EPSG registry and the proj4 definitions
(projections, Helmert parameters). None of these documents is in the
project's reference library yet, so no section or page is cited here
(an open question of the [help review](../development/help-review-2026-12-06.md#open-questions)).
The coordinate transformations are checked against swisstopo's official
transformation service REFRAME (benchmark cases `benchmarks/crs/`,
[Accuracy](../user-guide/coordinates.md#accuracy)).

Height model (above): B. K. P. Horn, "Hill shading and the reflectance
map", *Proceedings of the IEEE* 69 (1), 1981, pp. 14–47 (slope and
aspect from 3 × 3 gradients, the reflectance of a Lambertian surface);
T. Ulrich, "Rendering massive terrains using chunked level of detail
control", SIGGRAPH 2002 course notes "Super-size it! Scaling up to
massive virtual worlds" (chunks, their geometric error, skirts);
P. Lindstrom, D. Koller, W. Ribarsky, L. F. Hodges, N. Faust,
G. A. Turner, "Real-time, continuous level of detail rendering of height
fields", *SIGGRAPH '96 Proceedings*, 1996, pp. 109–118 (the screen-space
error of a simplified height field); M. J. Weinberger, G. Seroussi,
G. Sapiro, "The LOCO-I lossless image compression algorithm: principles
and standardization into JPEG-LS", *IEEE Transactions on Image
Processing* 9 (8), 2000, pp. 1309–1324 (the median edge predictor);
Y. Collet, M. Kucherawy (ed.), *Zstandard Compression* (RFC 8878),
2021. None is in the
project's reference library yet; no page is cited.
