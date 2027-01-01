# Internal clearances

The internal clearances (roadmap O6; in active development, not approved
yet) are the distances between the electrified parts at a structure and
the structure itself: its body (levels 2 and 3) and the grounded fittings
on its strings. This page says how they are measured and which
assumptions are **Conservative** (a distance never more than the exact
one), **NOT ON THE SAFE SIDE** (a distance that may be more than the real
one: each says what is left out, why it can be unsafe and what makes it
safe) or a **Simplification** (neither: a simpler geometry). The
user's side is in [Internal clearances](../user-guide/internal-clearances.md)
(the window, step by step, every setting and every field of a rule) and
[Clearance rules](../user-guide/terrain.md#internal-clearance-rules-internal_rule).

## What is measured

![A structure seen along the line: a suspension string swung by the wind towards the body, the conductor at its clamp with an electrified grading ring, grounded fittings at the string's top, and the smallest distance from the electrified parts to the nearest member against the required distance](../images/theory/internal-clearance.svg)

At each structure with a body (detail level 2 or 3), in each weather case
of a rule, as solved (the strings' swing included):

- the **conductors** near it: each span's wire from its clamp out to the
  rule's reach (default 20 m, in plan along the solved wire), a bundle
  subconductor by subconductor;
- its **jumpers** (without wind in [both shapes](#a-jumper-that-can-rest-in-two-shapes) where one can rest in two);
- its strings' **live ends** (their wire points, as points);
- the **electrified volumes** on its strings (second part).

Each against **every member** of the body and against the **grounded
volumes** of every string at the structure. Electrified parts are not
measured against each other (they are at the line's potential), grounded
ones not against the body (they are at the structure's). Insulated
volumes (the insulator itself) are drawn, never clearance targets: their
length is insulation, not a clearance. Earth wires are not electrified.

One row per rule, structure, case and part: its smallest distance, the
member or volume it is nearest, the required distance.

### A jumper that can rest in two shapes

A stiff jumper can have two stable shapes without wind, metres apart
([A second shape in still air](jumpers.md#a-second-shape-in-still-air)).
Which one a real jumper is in depends on how it was hung and on the winds
since; the line is solved with the one of lowest energy. Since 2026-12-17
this check measures **both** in every case without wind, with ice too, and
gives the smaller distance: the part then reads *jumper J1, other shape*
where it is the other shape's (the views draw the shape of lowest energy;
the mark stands at the other one). A note gives both distances where the
jumper comes nearest. The other shape is the one the solve found while
looking for the lowest: nothing is solved again, and a jumper with one
shape gets the numbers it had. The required distance is taken at the
higher of the two shapes where it grows with the altitude
(**conservative**).

**NOT ON THE SAFE SIDE — that jumper in the wind.** What is left out: its
positions in the wind when it hangs in the other shape; every wind position
is solved rising from the shape of lowest energy. Why it can be unsafe:
blown from the other shape it can come nearer to the body than shown. What
makes it safe: a hinged clamp, another clamp angle or a smaller sag, so
that one shape is left; or its shape checked on site, or those positions by
hand. **Said** with the jumpers and how far apart their shapes are. Also
left out: a third shape, if the search found more than two, and another
jumper hanging on a point of this one, which is measured where the shape of
lowest energy holds it.

### The reach along a span

![Seen from above: a structure, a suspension string's clamp and the conductor leaving into the span; the conductor is measured to the structure's members only within the rule's reach, a horizontal distance along the span from the clamp](../images/clearances/internal-reach.svg)

A conductor is measured from its clamp out to the rule's **reach**
\( L_r \) (`reach`, the window's **Reach [m]**, 20 m by default, 1–200 m
in the window): the part of its solved polyline whose horizontal length
from the clamp, along the wire, is at most \( L_r \) (the segment that
crosses \( L_r \) is cut there). Within the reach every piece of the wire
is measured; beyond it nothing.

**NOT ON THE SAFE SIDE — a reach shorter than the body.** What is left
out: the conductor farther out than the reach. Why it can be unsafe: a
conductor leaving the clamp under or beside a part of the body farther
away in plan than \( L_r \) (a wide cross-arm, a portal's other leg, a
conductor leaving at a sharp line angle) can come closest there, and
that distance is not checked. What makes it safe: a reach of at least
\( r_{\max} + c \), with \( r_{\max} \) the largest horizontal
distance from any clamp to any point of the structure's members (their
centre lines and solids) and \( c \) the required distance: the wire
beyond the reach lies at least \( L_r \) from the clamp in plan, so no
member point can be nearer to it than \( L_r - r_{\max} \ge c \) (20 m
holds for bodies narrower than \( 20 - c \) from the clamp). **Said**
(decided 2026-12-06): per structure and rule, from each conductor's
solved clamp in each case, where \( r_{\max} + c > L_r \) — *NOT ON
THE SAFE SIDE: T3: members up to 14.20 m from a conductor's clamp in
plan, which with the required 3.50 m is more than the reach of "rule"
(15 m): the conductor beyond the reach is not checked, so it can come
nearer to those members than required without being reported; a reach
of at least 17.7 m covers them* (the largest \( r_{\max} + c \) over the
cases, rounded up to 0.1 m; the box of the members first, their points
only when it reaches beyond: `internal::reach_short`). The wire's
horizontal length along it is taken as its distance from the clamp in
plan; a conductor bending back towards the structure in plan within
\( L_r \) (not met on a span) would be nearer. The distances between the conductors in the span are
the wire clearances' ([Wire clearances](../user-guide/wire-clearances.md)).

## Distances

**Wires** (conductors, jumpers) are their solved polylines. The distance
between two segments, or a segment and a triangle, is exact (closest
points, Ericson's *Real-Time Collision Detection* §5.1). From the
distance between the wire's polyline and the target the subconductor's
radius in the case (iced with ice) is taken off, and the bound of how far
the real catenary lies off its polyline (its largest sagitta, from the
catenary's smallest radius of curvature) — **conservative**: the distance
reported is never more than the exact one to the wire's surface.

**Members** are measured to their **surface** where their solid is known
(a member whose section has a profile in the section library, a pole's
outline: triangles), else to their **centre line**. A part ending inside
a closed solid counts as 0 (into it).

**NOT ON THE SAFE SIDE — members without a known section.** What is left
out: the member's size (half its width or more) when its section has no
profile. Why it can be unsafe: the real distance to its surface is
smaller than the one to its centre line by that much. What makes it
safe: a profile for the section in the section library (the member is
then measured to its surface). Said per structure — *NOT ON THE SAFE
SIDE: T3: 12 of 340 members measured to their centre lines, their size
not counted, so the real distances can be smaller; give their sections a
profile* (the full form since 2026-12-06) — and on every row (*To: centre
line*).

**A string's live end** is a point: the size of its fittings is not
counted unless they are given as volumes.

**NOT ON THE SAFE SIDE — strings without volumes.** What is left out: the
size of the fittings at the string's live end (clamps, horns, yokes).
Why it can be unsafe: they stand out from the conductor towards the body,
so the live part's real distance is smaller. What makes it safe: shapes
for the insulator assembly (Project › Structures › String shapes, or the
String builder). **Said where it applies** (2026-11-08): per structure,
*NOT ON THE SAFE SIDE: T3: 4 string(s) without volumes — their fittings'
size (clamps, horns, yokes) not counted, the conductor measured from its
clamp …*, with the first ten labels.

**NOT ON THE SAFE SIDE — strings without the shapes of their type**
(2026-12-27). A string of the structure's own stands over its structure
type's string of the same label, whole. What is left out: the shapes the
type gives that string, where the structure's own has none (strings changed
before 2026-12-27 lost them). Why it can be unsafe: a horn or a ring not
measured may stand nearer than the parts that are. What makes it safe: the
shapes given again (the button **Take the type's shapes back** of the
[results](../user-guide/internal-clearances.md#the-results)). Said per
structure where the string has no shape at
all, or has the same library entry as the type's string. Not said where the
string has another entry with shapes of its own, some shapes of its own, or
another label: these may be meant, and cannot be told from a loss.

**The equipment fixed to a structure** (2026-12-28; built, in active
development, not approved yet). Each piece of the structure type's
[equipment](structure-wind.md#equipment-fixed-to-a-structure) is one more
target, earthed as a member is: its box, twelve triangles about its middle
\\(m\\), square to the structure's axes, and a segment from \\(m\\) to its
joint, or to the pole's axis at the height of \\(m\\). A corner \\(c\\) of the
type stands at \\( f + R(\varphi)\,(c + (0, 0, \Delta z)) \\): \\(f\\) the
structure's feet, \\(R\\) its turn \\(\varphi\\) about the vertical,
\\(\Delta z\\) its extension's height less the level of the feet, as the
points of the type are placed. The distance is that to a member's triangles
and centre lines above; where the rule grows with the altitude, a box above
the members raises the highest point (conservative).

**NOT ON THE SAFE SIDE — what is not known of the equipment.** Said once for
the line, by structure type:

- *Whether a piece is live.* What is left out: a live piece's own distances
  to the structure and to other wires. Why it can be unsafe: they can be too
  small without being found. What makes it safe: these distances by hand.
- *The size of what holds it.* Its bracket is a segment here; its real
  surface is nearer by about half its width. What makes it safe: that much
  more distance where a row is to the piece's centre line.
- *A piece without a size* has no surface: its middle and its segment stand
  for it, and its surface is nearer. What makes it safe: its size.
- *A piece at a joint that is not one of the type's own* has no known place:
  not measured to, *NOT CHECKED*. What makes it safe: its middle typed.

**Volumes** are convex solids: spheres, cylinders, cones (truncated or
not) and boxes, and the points, segments and triangles they are measured
against. The distance between two convex solids is found with the
Gilbert–Johnson–Keerthi algorithm (GJK, in van den Bergen's form) on
their support functions (the point of a solid farthest along a
direction). At every step it has a point of the two solids' difference
and a direction \\(v\\): every point of the difference lies at least
\\( v \cdot w / \lVert v \rVert \\) along \\(v\\), where \\(w\\) is the
difference's support against \\(v\\) — a **lower bound** of the distance.
The algorithm stops when the bound is within 1 nm of the distance found,
and reports the bound: **conservative**, and exact to 1 nm. For points,
segments, triangles and boxes (polytopes) it ends in finitely many steps;
for cylinders and cones it converges (each step brings the bound up); it
stops after 200 steps at the latest, still with a lower bound. A sphere is
its centre grown by its radius: the distance to its centre less the
radius, exact. Two solids that touch or overlap are 0 apart (a sphere's
radius beyond that: negative, into it). A volume whose centre lies inside
a member's closed solid counts as 0.

**A torus** (a grading ring, 2026-10-31, **Request:** "the builder window with
a torus"; built, in active development, not approved yet) is the one
volume that is **not convex**, so GJK cannot measure it whole. It is its
centre circle — radius \\(R = (D - t)/2\\), \\(D\\) its outer diameter,
\\(t\\) its tube's — grown by the tube's radius \\(r = t/2\\): every point
of it lies within \\(r\\) of the circle.

- **Against a point or a sphere: exact.** From a point at distance
  \\(\rho\\) from the ring's axis and \\(h\\) above its plane, the nearest
  point of the circle is \\(\sqrt{(\rho - R)^2 + h^2}\\) away; the
  distance to the torus is that less \\(r\\) (and a sphere's radius).
- **Against a segment, a triangle, a box, a cylinder or cone, or another
  torus: by chords, conservative.** The circle is replaced by the polygon
  of \\(n\\) equal chords inscribed in it. A point of the circle lies at most
  the **sagitta** \\(s = R\,(1 - \cos(\pi/n))\\) from its chord, so every
  point of the torus lies within \\(r + s\\) of a chord: each chord is
  measured as a convex segment by GJK, grown by \\(r + s\\), and the least
  of them taken. The distance found is **never more than the exact one
  (conservative)** and at most \\(2s\\) less (a chord lies inside the circle
  by at most \\(s\\), and is grown by \\(s\\) more). \\(n\\) is chosen from
  \\(R\\) so that \\(s \le 0.25\\) mm (at least 24 chords): the distance is
  **at most 0.5 mm below the exact one**. Two tori: both circles by their
  chords, at most 1 mm below. *Conservative assumption:* the chords'
  margin is added in full, everywhere along the ring, where the exact
  shortfall is smaller between the chords' ends.

Measured against the exact distances (tests: by hand — a segment through
the hole, a plane over the ring, a box beside it, two stacked rings, two
linked rings — and against 60 random segments, each sampled at 20 000
points in closed form), the distance found was never above the exact one
and never more than \\(2s\\) below.

## Placing the volumes on a solved string

The volumes belong to the string's insulator assembly (the string
library); a line's string may override one by name. Each is given by its
position along the string from the top (a fraction of the length or
metres), its size, an offset from the string's axis and its electrical
state.

The string is solved as a straight member from its top to its wire point;
the solve knows no twist and no bending of the string. The volumes are
placed on that solved axis, in the string's **own axes**: the axis (top to
wire point), *across* and *along*.

- **A suspension string.** The volumes' axis takes the solved swing
  across (the string's angle from straight down in the structure's
  across–vertical plane) and along (in the along–vertical plane) where
  that **freedom is free**; where it is **blocked** it keeps the angle the
  string has in still air, as placed in the line. *Across* is the
  structure's across axis where the **twist** is blocked, else the level
  direction across the conductor at the wire point (as solved: towards its
  neighbouring clamps), made square to the axis; *along* is square to
  both (ahead for a string hanging straight down). A string pointing less
  than about 3° below level is not swung by its freedoms. **Simplification:**
  a blocked freedom turns the volumes only, not the string; the solve's
  string swings as it does.
- **A strain string.** Its axis is the conductor's pull, as solved; the
  freedoms are not used. *Across* is level, square to the axis, to the
  structure's right; *along* is square to both, upwards.
- **Where each volume is.** Its centre is on the **solved** axis at its
  distance from the top (a fraction of the solved length, or metres),
  moved by its offsets along *across* and *along*. Its own axis (a
  cylinder's, a cone's, a box's length, a torus's: the ring square to the
  string, around it) lies along the axis the freedoms give.

**Several strings in one assembly** (double, triple): the line models them
as one string on their middle. Each string's copy of a volume is moved by
that string's offset — side by side across, one behind the other along,
or at the corners of an equilateral triangle of side *spacing* centred on
the axis — parallel to the modelled string; a **shared** volume (a yoke
plate) is placed once, on the modelled axis. **Simplification:** the strings'
own tops and the yoke's linkage are not modelled; each copy is parallel to
the modelled string. Two strings to one clamp (a V) are two strings of the
line: each leg carries the assembly's volumes.

## Rules

A rule gives the weather cases, the voltages, the parts and the distance
to keep — fixed, by voltage or by a formula — and optionally **another in
the cases with wind** (`distance_wind`: a wind pressure above 0; decided 2026-10-19). An optional `altitude` term (2026-11-09) makes the
distances grow with the height above sea level, taken at the **highest
point of the structure** (its members and grounded shapes) or of the
part measured, whichever is higher — *conservative*: never below any
point measured ([Distances growing with the altitude](clearances.md#distances-growing-with-the-altitude)).
An optional **insulation** condition (decided 2026-11-11; `insulation =
"low"` / `"high"`) restricts a rule to the parts of the systems of that
insulation level (the system's own value in the line; none given:
high), so that a code's table with a low and a high row per voltage is
two rules. How a part's rule is chosen is unchanged: **every** rule
whose cases, voltages and — now — insulation condition take the part
checks it and gives its own row; there is no precedence among rules, and
a rule without the condition takes every part as before. A circuit whose
voltage only rules of the *other* level take is **not checked — NOT ON
THE SAFE SIDE**: it is never skipped silently, the results name it once
per circuit. A system's level given wrongly as low is measured against
the smaller distance: the level is the user's statement about the line,
and the results name the row applied (`… (insulation low)`).
With **Use local conditions** ticked the cases
are solved again on the line with the structures' wind for clearances
and wire ice on their spans, and a structure's **wind study** is taken
there (below). No distance is built in.

**With wind.** A case *with wind* is one whose wind pressure is above 0;
in it a rule's `distance_wind` is taken when it gives one. The idea is the
code's: EN 50341-1:2001, Table 5.4.3 (p. 84), *at the tower*, gives the
clearances between phases \( D_{pp} \) and from phase conductors to
earthed parts \( D_{el} \) in still air at the maximum conductor
temperature and with ice, reduced by a factor \( k_1 \) under wind
other than the extreme wind (an overvoltage while the conductor is moved
by the wind being unlikely), and \( D_{50Hz} \) under the extreme wind;
\( k_1 \) and the winds are left to the national annexes; 5.4.2.2.3
(p. 83) names the three wind cases. The LeV's Annex 6 gives its distances
to the structures; ESTI 240, Art. 33 (p. 10), adds that these rest on
standardised test voltages. Which distance holds in which case is the
rule's: the check applies the two it is given, and a case with wind and a
rule without `distance_wind` takes `distance` (in the codes above the
still-air distance is the larger one: on the safe side).

## Wind study at a structure

*Built, in active development, not approved yet* (decided 2026-11-04:
"make the wind study local"). A structure's local conditions may give a
wind study's pressure \\( q_s \\) (`local.wind_study`, Pa) for the
conductors' distances to it. With **Use local conditions** ticked, each
weather case \\( c \\) of the rules with wind (\\( q_c > 0 \\)) that the check's
`[check] wind_study_cases` takes (none listed: every one) is solved
again on the line as written with its pressure replaced:

\\[ q = \max(q_s,\ q_{min}) \\]

\\( q_{min} \\) the check's least (`[check] wind_study_min`; none: no
bound) — a value below it is raised to it, said. The structure's rows in
that case are taken from this run only (named `<case> (wind study q
Pa)`); the other structures keep the case's run. The spans' own local
winds apply on \\( q \\); the structures' **wind clearance** factors do not
(the study replaces the wind there). A wind study raised to the least is
on the safe side (more wind, more swing). Source of the bound: ESTI 240,
Art. 33 (p. 10): where a wind study shows lower wind pressures, the wind
pressure for the conductors' distances to the structures may be reduced
down to 300 N/m², following EN 50341-1 — hence the window offers 300 Pa
when **Least pressure** is ticked (1–10 000 Pa).

**NOT ON THE SAFE SIDE — a wind study lower than the case's wind,
without a least pressure.** What is left out: the case's own wind at
that structure. Why it can be unsafe: less wind swings the strings less,
so the distances found are larger than under the case's wind. What makes
it safe: the study itself (it is the engineer's to justify) and a least
pressure from the code that holds the line (300 Pa under the source
above). Before 2026-11-04 a weather case group's `structure_wind` column
gave it, for the group's cases.

## Routes of different parameters

Since 2027-01-01 a section on several such routes is measured under each of
their parameter sets, and a jumper in every combination of the sets at its ends;
the worst is kept:
[Parameters per route](route-parameters.md#the-internal-clearances-under-every-set).

## Cost and exit clause

Per structure and case, every part near it is measured against every
member and volume there, pruned by axis-aligned boxes: a member or volume
farther in its box than the nearest found so far is not looked at. A
structure takes milliseconds; one budget step is taken per structure in
each case and rule, and the run stops at the time limit (the command
line's `--time-limit`, the window's ten minutes) with what it says.

## Validation

Unit tests in `crates/ohl-clearance/src/internal.rs`, on invented
geometry:

- `nearest_on_a_synthetic_body`: a vertical member with a wire 3 m from
  it, and a box member with a wire 2 m from its face: the exact
  distances, to the member's line and to its surface.
- `the_example_line`: on the example line, a vertical member 2 m beside
  each wire point: every part found, the string ends 2 m off, the
  conductors that less their radius; the other structures listed as
  level 1; overrides taking a structure out of a case; a required
  distance by voltage.
- `the_volumes_on_the_strings`: the volumes placed on a solved string
  (the horns, the yoke of a double string once, its top fittings twice),
  a shape overridden as insulated left out, the distance with wind.
- `internal_sets::tests`: a line of two parameter sets against the same line
  under each alone: every part as near as in the nearer of the two; the states
  of a jumper, its ends at the clamps of each section's set; a fitting of another
  section under another set, by hand.
- `internal_rules_in_a_rule_file`: the rule tables read and written
  back, their defaults, bad values refused.
