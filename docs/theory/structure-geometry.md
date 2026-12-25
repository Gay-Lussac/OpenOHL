# Structure geometry: strings, generators, extensions, poles

How OHL-Structure places what its Geometry and Body panels describe: the
wire points below their strings, the joints and members the body
generators build, an extension's piece and longer legs, and a pole's
outline. The user guide's sections: [Geometry](../user-guide/structure-geometry.md),
[Body](../user-guide/structure-body.md). The analysis of what is built:
[Structure analysis](structures-fe.md). Built, in active development
(not approved yet).

This is the program's own construction, plain vector geometry: no design
code prescribes how a body is laid out. Where a standard says what a
member is for (a redundant member), it is cited.

## Axes

Every position is in the **structure's axes**: x to the right of the line
looking ahead, y ahead, z up, the origin at the centre at the level the
file calls its foot (`foot`, default 0) — the axes of
[Structure analysis](structures-fe.md#model-and-axes). Angles in plan are
measured **clockwise from ahead (+y)**, seen from above: 0° ahead, 90° to
the right (+x), 180° back, 270° to the left.

## A string places its wire point

A string of length \\( L \\) hanging from attachment point \\( \mathbf P \\)
at **angle** \\( a \\) from straight down and **direction** \\( d \\) in
plan puts its wire point at

\\[ \mathbf W = \mathbf P + L\,\mathbf u(a, d), \qquad \mathbf u = (\sin a \sin d,\; \sin a \cos d,\; -\cos a). \\]

\\( a = 0 \\): straight down (a suspension string in still air); 90°:
horizontal (a strain string, or a horizontal post); 180°: straight up (a
post insulator standing on its base). The direction is stored relative to
the structure's ahead (`ahead`, the compass); the Strings table shows it
with that angle added, so the number typed is the direction in plan the
user sees ([Strings](../user-guide/structure-geometry.md#strings)).

![A string from its attachment point: the angle from straight down and the direction in plan, clockwise from ahead](../images/structures/string-angles.svg)

*A string's angle from straight down and its direction in plan.*

The string is a straight rod in this geometry: the stick figure where the
wire points hang in still air. How a string swings under wind and wire
loads is the line's solve ([Finite-element wire systems](wirefe.md)); how
it is checked, [String checks](string-checks.md).

## Two strings to one wire point

Two strings of lengths \\( L_a \\) from \\( \mathbf A \\) and \\( L_b \\) from
\\( \mathbf B \\) (a V string, a strain string with its jumper support)
meet where both lengths reach. With \\( D = |\mathbf B - \mathbf A| \\) and
\\( \hat{\mathbf e} = (\mathbf B - \mathbf A)/D \\), those points are a circle
about the line AB:

\\[ s = \frac{L_a^2 - L_b^2 + D^2}{2D}, \qquad h = \sqrt{L_a^2 - s^2}, \qquad \mathbf C = \mathbf A + s\,\hat{\mathbf e}, \\]

centre \\( \mathbf C \\), radius \\( h \\), in the plane normal to
\\( \hat{\mathbf e} \\). Of that circle the wire point is the point nearest
where the first string's own direction points
(\\( \mathbf A + L_a \mathbf u(a, d) \\)): \\( \mathbf W = \mathbf C + h\,\hat{\mathbf v} \\),
\\( \hat{\mathbf v} \\) that point's direction from \\( \mathbf C \\) normal to
\\( \hat{\mathbf e} \\) (if it lies on the line AB: straight down, a hanging
V at its lowest). The angle and direction of both strings then follow from
\\( \mathbf W \\); the table shows them, not editable
(`ohl_structures::v_meeting`).

**Refused:** lengths that cannot meet — \\( D > L_a + L_b \\) or
\\( D < |L_a - L_b| \\) — and two points at one place: the wire point is
not placed and the table says why.

## Legs and panels

The *legs and panels* generator builds a **frustum**, or frustums on top
of each other: four legs, a corner each in the quarters x > 0, y > 0 (A),
x < 0, y > 0 (B), x < 0, y < 0 (C), x > 0, y < 0 (D).

- **Levels**: the feet (`bottom`, default the file's foot), then each
  panel's top, lowest first.
- **Widths** across (x) and along (y) at a level \\( z \\): on the straight
  line between the widths given below and above it — the feet, a panel's
  own **width** where ticked, the waist (the last panel's top) — and
  beyond the ends the end's line carried on:

  \\[ w(z) = w_k + (w_{k+1} - w_k)\,\frac{z - z_k}{z_{k+1} - z_k}. \\]

  A width given off the straight line of its neighbours is where the
  **slope changes** (a body with straight legs above a flared foot, say).
- **Corners** at each level: \\( (\pm w_x/2, \pm w_y/2, z) \\); the legs join
  them level to level.
- **Bracing** of each face of a panel (seen from outside): *single* (one
  diagonal, bottom left to top right, the same in every panel), *x* (both
  diagonals, crossing without a joint), *k* (two diagonals from the
  bottom corners to a joint in the middle of the top edge), *diamond*
  (from joints in the middles of the legs to joints in the middles of the
  bottom and top edges), *warren* (one diagonal, its direction alternating
  from panel to panel). K and diamond add the joints in the middles of
  the horizontal edges and the **horizontals** there; diamond adds joints
  in the middles of the legs.
- **Redundants** (*one*, *two*): secondary members in a panel's faces,
  each new joint on a member and braced to a joint held already, so the
  face stays triangulated; the members they lie on are cut there into
  pieces (`{id}-1`, `-2`…) in their own group, the legs at their
  middles; the redundants go to the group `body-redundant-<panel>`. *One*,
  by the face's bracing: **x** — a joint at the crossing of the diagonals,
  braced to the middles of both legs; **single** and **warren** — the
  diagonal's middle on a horizontal between the legs' middles, the two
  quadrilaterals either side braced from the diagonal's ends; **k** —
  each diagonal's middle braced to its leg's middle and to the top corner
  on its side; **diamond** — each side's middle braced to the corner it
  faces. *Two*: also the middle of each half so made, braced the same way.
- **Plan bracing** at a level: *x* (two diagonals corner to corner,
  crossing without a joint) or *diamond* (joints in the middles of the
  four edges, joined in a square, and a cross from them through the
  centre). A panel's own plan goes first; otherwise the body's **plan
  bracing where the slope changes and at the crossarms' levels**
  (`plan_auto`) puts it at each level where the slope changes and at each
  level a crossarm's roots are on.

![The legs and panels generator: the widths at the feet and at the waist across and along, the level of the feet and each panel's top, a panel's own width where the slope changes](../images/structure-app/legs-and-panels.svg)

![A panel's bracing patterns single, x, k, diamond and warren; one and two levels of redundants; plan bracing x and diamond](../images/structure-app/bracing-patterns.svg)

**What redundants are for** (ASCE 10-97, 1.3 *Definitions*, p. 1;
commentary C2.4, p. 26): redundant members "reduce the unbraced length of
primary members by providing intermediate support"; a first-order
elastic analysis gives them no force. OHL-Structure analyses them as
members like any other; their effect on the main members' buckling
lengths is the capacity method's ([Buckling lengths from what braces the
member](asce10.md#buckling-lengths-from-what-braces-the-member)), and
the force a code asks them to carry is the optional check
[redundant force](structures-fe.md#optional-checks-redundant-members-force-climbing-load).

**Simplification:** the patterns are schematic: the joints are at the
work points of the members' lines (as ASCE 10-97, C2.4, p. 26: "at the
intersections of the centroidal axes"), the members straight between
them, no eccentricity. Where the steel is seated off its work line, the
joint details and their checks take it ([Joint
details](../user-guide/structure-joints.md#joint-details)).

## Proportions of the proposed body

*Body from the attachment points* ([user guide](../user-guide/structure-body.md#body-from-the-attachment-points))
proposes a body from the feet and the points alone. Its proportions are
**measured, not guessed**: from open laser scanning data of overhead lines,
7 985 lattice masts of 131 lines whose legs and arms are all well seen (a
mast with a leg or an arm not seen is left out). They say where masts of
one country usually are; they are **no rule and no check**. Whether the
structure stands, and how strong it must be, is for the calculation with
its cross-sections and load cases.

With *L* the longest arm from the axis to its tip and *s* the height
between the lowest and the highest arm, all in metres:

| Proposed | Formula | The masts measured (median; eight of ten between) |
|---|---|---|
| Width at the lowest arm | 0.22 + 0.21 · *L* + 0.075 · *s* | half are within 0.30 m of the formula, nine of ten within 0.79 m |
| Width at the feet | the width at the lowest arm + 0.080 per metre below it | 0.080 m per metre; 0.060 to 0.191 |
| Width above the lowest arm | 0.072 less per metre | 0.072; 0.059 to 0.089 |
| Height of an arm at the body | 0.75 + 0.15 · the arm's length from the axis | 0.21 m less to 0.34 m more than the formula |
| Slope of crossed bracing | 37° | 1 637 crossed panels: 37°; 28° to 47° |
| Slope of single bracing | 28° | 30 984 diagonals: 28°; 22° to 36° (flatter where the face is wide: 32° at 1 to 2 m, 24° at 5 to 6 m) |

As ratios, by the number of arm levels with an arm on both sides:

| Arm levels | Masts | Height, m | Width at the feet / height | Width at the lowest arm / longest arm | Width at the highest / at the lowest arm |
|---|---|---|---|---|---|
| 2 | 190 | 43 (30–60) | 0.120 (0.095–0.151) | 0.25 (0.20–0.30) | 0.83 (0.79–0.86) |
| 3 | 6 749 | 49 (38–63) | 0.108 (0.092–0.176) | 0.35 (0.31–0.41) | 0.66 (0.62–0.71) |
| 4 | 787 | 61 (48–76) | 0.108 (0.086–0.159) | 0.41 (0.34–0.49) | 0.55 (0.52–0.61) |

The body is square in plan (the width along the line over that across it:
1.00 to 1.02). The widths are of the outside of the steel; the proposal
takes them for the work lines, so it is a few centimetres wider than such a
mast. K, diamond and warren patterns were not measured: K and diamond take
the crossed slope, warren the single one.

**The panels.** A panel is as high as its faces' slope makes it for the
body's width there. From level z₀ (width w₀) to z₁ (width w₁), with
k = (w₁ − w₀)/(z₁ − z₀) and the slope α, the number of panels is
ln(w₁/w₀)/(k · tan α), rounded, and their tops divide it so that every
panel keeps the same slope (a body of constant width: equal panels). Each
arm adds a panel of its own height at the body, so the upper chords start
at a level of the body made for them.

**Does it stand?** The drawing is solved with one probe section (the same
for every member, its size without meaning) and 1 kN at every attachment
point, across the line, along it and down, on its supports. A joint free to
move in a direction is named. It says that the bracing is complete, not
that it is strong or stiff enough: buckling, strength and the real loads
come with the [calculation](structures-fe.md).

## Crossarms

For each **point** ticked, an arm from the body face on its side:

- **Its side and axis**: the arm goes along x when the point is further
  from the axis across than along (else along y), on the point's side.
- **Its roots**: on that face, the level of the body at or below the
  point (the **lower root**) and the next level above (the **upper
  root**); a point at the top of the body hangs from the top and the
  level below. Each root is a pair of joints, the face's two ends.
- **Triangular**: a chord from each lower root joint and from each upper
  root joint to the tip, the tip a joint at the point (the point put on
  it); groups `<id>-bottom` and `<id>-top`.
- **Rectangular**: the point's tip on the bottom chords and a second tip
  one root spacing (upper root less lower root) above it; the bottom
  chords from the lower roots to the point's tip, the top chords from the
  upper roots to the second tip, the two tips joined and a diagonal from
  each lower root to the second tip. At the top of the body (no level
  above) the point is on the top chords and the second tip below it.
- **Several points on one arm**: the points on one side at one level make
  one arm, the outermost at its tip; at each other point a section of
  the arm (joints where its chords pass, the point braced to them),
  between sections the chords and a diagonal in each side face.

The point is on the arm's tip joint, so its loads reach the members
([Attachment points, rigid links](structures-fe.md#attachment-points-rigid-links-and-joints-on-members)).

![Crossarms seen across the line: triangular (its upper and lower roots, its tip at the point), rectangular (its top and bottom tips), several points on one arm, and the peak above the top](../images/structure-app/crossarms.svg)

## Peak

From the joints at the top of the body (not the crossarms' joints) to a
tip at each earth-wire point ticked, or with none ticked to one tip on
the axis at the **height above the top** (default 4 m) above the top
level.

## Copy a face

The members of one face (x+, x−, y+, y−) of a legs-and-panels body
mirrored onto the opposite face: each joint's coordinate across that
face changes sign; a member that is there already is not doubled.

## Symmetry

With a mirror on, a joint or member added, moved or deleted takes its
images along: about x = 0 (left and right of the line), y = 0 (ahead and
back) or both: \\( (x, y, z) \to (-x, y, z) \\), \\( (x, -y, z) \\),
\\( (-x, -y, z) \\). A joint within 1 mm of a mirror plane stays on it.
**Make symmetric** adds every image missing.

**The cross-section of an image.** A roll is an angle about the member's own
axes, and those are not the mirror image of the source's: with the mirror
\\( \mathbf M \\), the source's section axes \\( \mathbf y, \mathbf z \\) and
its outline's corners \\( (y_i, z_i) \\) from the centroid, the image has to
have a corner at every

\\[ \mathbf p_i = \mathbf M\,(y_i\,\mathbf y + z_i\,\mathbf z). \\]

The roll that does it is found from the outline itself: each roll that turns
one corner of the image's outline onto a \\( \mathbf p_i \\) as far from the
centroid is tried, and the one with every corner within 2 mm of its place is
taken. For a section with a plane of symmetry (an equal angle, a channel, a
tube) there always is one. An angle with **unequal** legs is not its own
mirror image: no roll does it. Its image runs the other way round (its two
joints swapped), which is its mirror image again; the end each value belongs
to is said by the joint, so nothing else changes. A member with neither
reference, orientation nor roll has no turn anybody gave: its image gets none
either, and **Orient angles** turns both. A section in no library cannot be
compared: its member is copied as it is and named (its turn is **not checked
there**).

## Extensions

An extension of height \\( \Delta z \\) lengthens the structure below its
feet: placed, everything above the feet rises by \\( \Delta z \\). In the
structure's own axes the body stays; the extension's **piece** is below
it, from \\( z_\text{foot} - \Delta z \\) to \\( z_\text{foot} \\).

- **Build the piece**: under every foot \\( \mathbf F \\) of the body (its
  supported joints, else its lowest joints), a
  joint \\( \Delta z \\) lower on the line of the foot's leg (the member
  rising most steeply from it) carried on downwards:
  \\( \mathbf F + \Delta z\,(\mathbf F - \mathbf T)/(z_T - z_F) \\), \\( \mathbf T \\)
  the leg's upper joint; straight down where no member rises from it. The
  new joint takes the foot's support (none: pinned), the foot loses it; a leg member
  joins them; the faces between neighbouring new joints are braced as
  chosen (*legs only*, *single diagonal*, *X bracing*; *horizontals* at
  the bottom on request).
- **A leg longer** (+ Leg): the support joint in the leg's quarter (A to
  D as above; the lowest there), slid along its leg member until it is
  \\( \Delta z_\text{leg} \\) lower — the leg member stretched along its
  own line; with no member rising from it, straight down. Every member
  ending at it follows it.

![An extension's piece below the feet with X bracing, and one leg made longer along its own line](../images/structure-app/extension-piece.svg)

**Not checked:** a pole on an extension rises with it; the piece below a
pole's feet is not checked by the pole check ([Pole
check](structures-fe.md#pole-check)).

## A pole's outline

A pole is described by its **outline**: a diameter at each height
\\( z_i \\) (from the feet up), the outside lines straight between them:

\\[ D(z) = D_i + (D_{i+1} - D_i)\,\frac{z - z_i}{z_{i+1} - z_i}. \\]

A **round** pole's circumference is \\( \pi D \\). A **polygonal** pole of
\\( n \\) sides has its diameter **across the flats**; its circumference
(perimeter) is

\\[ C = n\,D \tan(\pi/n), \\]

so a circumference typed gives \\( D = C / (n \tan(\pi/n)) \\)
(`ohl_structures::pole::polygon_width`). The **embedment** is the length
below the ground line (the feet), not drawn in the outline.

![A pole's outline: rows at the feet, half-way up and at the top, each with its diameter, straight between them; the embedment below the ground line; round and polygonal cross-sections with D across the flats](../images/structure-app/pole-outline.svg)

How the pole is checked from its outline: [Pole check](structures-fe.md#pole-check)
(and [ASCE/SEI 48-19](asce48.md), [SIA 265](sia265.md)).

**The wind on the shaft** is the pressure × the pole's **drag** × \\( D(z) \\)
per metre of height: [The pole's drag](structures-fe.md#the-poles-drag)
(the drag given; none given, a round pole 1.2 by SIA 261:2014 Tableau 72,
conservative, and a polygon the member wind's 2.1 on its width across
the corners, assumed, conservative; decided 2026-12-06 and 2026-12-08,
before 1 for every pole, not said).

![A polygonal shaft's cross-section](../images/theory/polygon-shaft.svg)

## Insert a joint on a member

A joint inserted at fraction \\( t \\) of a member from its first joint
\\( \mathbf A \\) to \\( \mathbf B \\) lies at \\( \mathbf A + t(\mathbf B - \mathbf A) \\);
the member is split there into two pieces with every field of the
member, each saying what it was cut from (`cut_from`).

**The joint braces nothing by itself.** The pieces buckle as the member
did: each axis between the points that hold it, through the inserted joint
unless another member holds that direction there (2026-12-25; before, each
piece kept the whole member's length on every axis). An `lk` you type wins.
Details: [Attachment points, rigid links and joints on
members](structures-fe.md#attachment-points-rigid-links-and-joints-on-members).
