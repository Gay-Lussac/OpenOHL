# Post insulators

*Built, in active development (not approved yet); decided 2026-11-14:
"put post insulators on structures … so that we can make connections to
a rigid piece".* Implemented in `crates/ohl-line` (`assembly.rs`,
`solve.rs`, `jumper.rs`) and `crates/ohl-loads`. A **post insulator**
stands on a point of the structure — its **base**, the earthed end — and
holds a wire point at its other end, its **top**, as a cantilever: it
takes the load across it in bending, not as a string that swings. It is
placed with the **Add post insulator** tool, or given as a string with
`post` (line file version 17), or a string naming a library post (`kind = "post"`, insulator file version 6), or a structure type's string with `post` (structure file version 13, [below](#in-ohl-structure-the-moment-on-the-pylon)): an upright
station post (`angle_deg` 180), a horizontal line post (90), or any
direction between.

## In the wires' solve: a fixed point

Without a **deflection** ([below](#a-post-that-gives-way-its-deflection)) the
post is taken as **rigid**: its top does not move. The wire point it
holds is fixed to the structure where the post puts it (its base, its
length, its direction), as a wire clamped to the structure: the section's
node there is a fixed node, and its reaction is the post's load. A post
holds its wire point alone (another string at the same wire point is
refused: a braced post is a hinged one, below) and is never a strain
string.

**Jumpers on its clamp.** A jumper ending at the post's top puts its
load on a clamp fixed to the structure: it goes straight into the post's
load, as the jumpers' loads on a hanging clamp go into its strings — the
estimated load (half the jumper's weight, ice and wind) or the jumper's
own pull, as the line's calculation options say. Where no section ends
at the post's top (a jumper from a dead end to the post), the jumper's
end load is the post's alone. *(Before 2026-11-14 a jumper's load on any
clamp fixed to the structure — a post's top, a wire point without
strings — was left out of the structure loads: not on the safe side.)*

**Simplification:** a real post bends under its load: its top moves by
its deflection — millimetres to a few centimetres at its rated load, from
its data sheet. Rigid, it is **on the safe side for the post's own load**
(a support that does not give way takes all the unbalanced pull of the
spans) but **not for the clearances**: the conductor at the top may sit
up to the post's deflection farther than computed. Exact: the post with its
deflection, next.

## A post that gives way: its deflection

*2026-12-28, built, in active development (not approved yet).* For a **fixed**
post that gives its **deflection** (`deflection`): how far its top moves across
it, \\( \delta \\), under a load \\( P \\) there. Both are on its data sheet, often as
the deflection at the cantilever rating. The post is then a spring at its top:

\\[ k = \frac{P}{\delta}, \qquad
    \mathbf u = \frac{\mathbf F - (\mathbf F \cdot \mathbf a)\,\mathbf a}{k}
    + \frac{L}{EA}\,(\mathbf F \cdot \mathbf a)\,\mathbf a \\]

with \\( \mathbf u \\) the way of the top, \\( \mathbf F \\) the force on it and
\\( \mathbf a \\) the post's axis: the same \\( k \\) in every direction across it, and
along it the stiffness \\( EA/L \\) its assembly gives. A post without the value is
rigid as before: every result the same, bit for bit.

![A post that gives way: the top moves by u until its spring holds the wires' force; the load stays at the top as drawn, with the moment u × F](../images/theory/post-deflection.svg)

**Where a section is held at its top,** the clamp is a free node of the wires'
solve on that spring, in the stringing too: the spans reach the tension asked
with the top where it then stands. In the blocks the sheave on the top
leaves it the pull it leaves a string. By hand, two level spans clipped in with
lengths that pull alike when strung (300 m and 100 m, 15 kN, 20 °C), at −20 °C:
the top moves along the line by \\( x \\) with

\\[ k\,x = H_2(S_2 - x) - H_1(S_1 + x), \\]

each \\( H \\) from its catenary by bisection. The solve agrees to 10 µm.

**Where only jumpers end at its top or pass through its clamp,** the top and
its jumpers are solved together: the jumpers are solved again with the top moved
until it is where the spring puts it under their own force (to 1 µm; tops that
share jumpers together). A jumper that is taut holds the top back, and the solve
takes that in. *Exit clause:* 12 plain passes, then at most 25 steps of Newton's
method; without a balance the jumpers there are not solved, by name.

**The larger of both.** The post's **ratings** and the **loads on the
structure** take, value by value, the larger of the post giving way and of every
post rigid, as for the [flexible structures](structure-flexibility.md). A post
that gives way evens out the spans' pulls, so its own load along the line gets smaller,
and a data sheet's deflection is a value of one test. **Conservative:** the
values of one point can come from both solves. Where a load acts one way in one
solve and the other way in the other, only the larger is kept: said, with the
points, **NOT ON THE SAFE SIDE**, with what makes it safe (the case also computed
without the deflections). Distances, sags and tensions are those of the post
giving way.

**The load's place.** The force acts at the top where it is. The loads keep the
post's lever as drawn and carry the rest as a moment
\\( \mathbf u \times \mathbf F \\) at the base.
On a standing or a level post this moment adds to the base's; on a **hanging**
post the pull down turns the top back and relieves it. **Conservative:** the
relief is not counted: about each axis the base takes the larger of the
moment with the post giving way and of the rigid post's, each with all of its force.

**What it costs:** one more solve of the line for the ratings, and one for each
solve of the structure loads. Only with a deflection given.

**Held rigid all the same,** and said **NOT ON THE SAFE SIDE for distances**
(safe: a margin of the deflection at its load), is a post at whose top

- two sections end (each is solved with the clamp held);
- a section is solved by the ruling span, which holds every clamp;
- a jumper given by its tension ends, or one that also ends at a hinged post.

**Simplifications,** all small: the clamp keeps its direction, where a real top
turns by \\( \tfrac32 \delta / L \\); the post's own wind and a jumper's moment on
its clamp bend it a little too, and are in its ratings but not in \\( \mathbf u \\)
(the wind along it moves the top as \\( \tfrac38 \\) of it at the top would); a
jumper given by its sag is cut with the tops as drawn; a rigid jumper between two
tops does not hold them apart. Not shown to be on either side.

**NOT ON THE SAFE SIDE without the deflection.** *What is left out:* the way of
the top. *Why it can be unsafe:* the wire or jumper there can be further aside or
lower, by the deflection at its load. *What makes it safe:* give the deflection,
or a margin of that much on the distances.

## Its load on the structure: the moment of its height

The force \\( \mathbf F \\) the wires put on the post's top acts at the
top, a lever \\( \mathbf r \\) (top − base) away from the base point. The
structure takes it at the base as the same force and the moment

\\[ \mathbf M = \mathbf r \times \mathbf F \\]

— for an upright post of height \\( h \\) and a load \\( F_\perp \\)
across it, \\( M = h\,F_\perp \\), the post's bending moment at its base
(the quantity its cantilever rating is given for, at its top). The load is
reported as the base point's, its lever kept (`AttachmentLoad::lever`,
labelled "A1 (post, 1.60 m)"), and its moment summed per point with the
factored forces. The structure analysis puts the moment at the base
point's joint where a frame member meets it. **NOT ON THE SAFE SIDE
where it cannot**: at a joint only trusses meet, the moment is left out
and the result says so — the members near the joint then carry more than
computed; a frame joint there takes it. **The pole check takes it**
(since 2026-11-25; before, left out and said NOT ON THE SAFE SIDE): the
moment at its point bends every section of the pole below it (about the
two horizontal axes) and twists it (about the vertical one; a design
code's check takes the torsion), and it is in the P-Delta model with the
force — exactly the couple of forces it is, nothing assumed.

**Its own weight and wind**, at its middle (lever \\( \mathbf r / 2 \\)):
its weight, and the wind on its wind area — the line's, across the line,
times the structure's local wind factor, as on the strings. Where a load case
gives [the spans their own weather](wirefe.md#a-load-cases-own-weather-on-single-spans),
the wind on a **fixed** post, and on a **hinged** one that holds only a jumper's
end with its brace, is also times the largest of those wind factors on
the spans beside the structure, never below 1 (2026-12-26, hinged posts
2026-12-27; a hinged post that holds a span's wire takes the larger of its two
spans'). **Conservative:** less wind on a span takes none off the post. **On a line
without an alignment** across the line means across the structure's own ahead
axis, for every wind, one at an angle too: there is no line to measure the angle
from (hinged posts at a jumper's end since 2026-12-27: before, no wind on them
there, not on the safe side). In a case with
ice, a post that gives its ice diameter has its own ice too (next).

## The ice on the post itself

*2026-12-26, built, in active development (not approved yet).* For a **fixed**
post that gives its **ice diameter** \\( D \\) (`ice_diameter`: the diameter
over its sheds, from its data sheet). The post is taken as a cylinder of that
diameter and its length \\( L \\), with the weather case's ice, thickness
\\( t \\) and density \\( \rho \\), all round it and on its ends:

\\[ G_i = \rho g \, \frac{\pi}{4} (D + 2t)^2 (L + 2t), \qquad
    A_i = \max(A_w, D L) \, \frac{(D + 2t)(L + 2t)}{D L}. \\]

The ice's weight \\( G_i \\) is added to the post's own, and the wind blows on
\\( A_i \\) in place of the bare wind area \\( A_w \\), both at the post's
middle. They go to the base with the moment of half the post's length and into
the post's ratings. The wires' ice and their load on the post do not change.

![The ice on a post: a cylinder over the sheds with the case's ice round it, the gaps full; its weight and the wind on it go to the base](../images/theory/post-ice.svg)

**Conservative**, on purpose:

- **The gaps between the sheds are full of ice**, and the post's own body is
  not taken out of that cylinder. Already with the thinnest ice the whole
  cylinder counts. Exact: the ice that lies on the sheds and in the gaps.
- **A case that gives a load per metre of wire** \\( w \\) has another thickness
  on every wire: the thinner the wire, the thicker the ice. The post takes
  the thickest it can be, that of a wire of no diameter,
  \\( t = \sqrt{w / (\pi \rho g)} \\), with the case's density, else glaze
  ice. For 20 N/m of glaze ice: 26.7 mm, against 15.6 mm on a wire of 30 mm.
- **The wind meets the whole iced side.** A wind area given larger than
  \\( D L \\) (a drag factor in it) keeps its excess in the same measure.
- **The ice there is the largest near the post**: the case's, times the
  structure's local ice factor (the largest of the spans beside it), times a
  load case's own ice on a span beside it where that is more than the case's.
  Less ice on a span takes none off the post.

**Where the wire pulls the post up, the ice helps it**, and ice taken too heavy
is then not on the safe side. So:

- **The ratings** (string check) take the worst of the post with all of that
  ice, without its weight, without the wind on it, and without both. Nothing
  in between is worse: the load on the post grows in proportion to each.
  The check names the posts where less ice governs. This is a level or a leaning
  post: on an upright or hanging one the pull at its top is the tension or the
  compression, whatever its ice.
- **The structure loads** hold one load per point, with all of the ice.
  **NOT ON THE SAFE SIDE** where the post's base carries more with less of it,
  and said in that case with the posts and both values. *What is left out:* the
  same case with less ice on the post. *Why it can be unsafe:* the pull up, the
  force across or the moment at the base is then larger. *What makes it safe:*
  the case computed once more without the posts' ice diameter, and the worse
  taken. At level 3 and 4 and with a broken wire in every span, every solve is
  looked at.
- **Uplift elsewhere** (a leg, a foundation) is relieved by every weight on
  the structure, this ice too, and that is not said: check it in a case without
  ice as well.

*Worked by hand* (the tests' values): a level post 1.6 m long, 450 N, 768.5 N of
ice, pulled up with 2000 N at its top. Its moment is 1.6 × 2000 − 0.8 × 450 =
2840 N·m without the ice and 2225 N·m with it; 2840 N·m is checked, 1775 N
across its top.

**NOT ON THE SAFE SIDE without the ice diameter.** *What is left out:* the ice
on the post and the wind on it. *Why it can be unsafe:* the post and the
structure at its base carry more weight, and with wind more moment, than
computed. *What makes it safe:* give the ice diameter, at the post or at its
insulator assembly. The structure loads say it in every case with ice, and the
string check too, naming the posts.

**Hinged posts and insulator strings have no ice of their own yet.** For hinged
posts the structure loads say so: NOT ON THE SAFE SIDE for the post, its braces
and the structure; safe: a weight and a wind area given with the ice in them,
which then count in every case. Loads entered by hand in OHL-Structure have no
ice on a post either: enter it with the weight.

**What the standards ask.** No value of a standard is in the program. EN
50341-1:2001 leaves the ice on parts other than the conductors to be derived
from that on the conductors, without a rule of its own (4.2.3.1), and lets the
wind on iced insulators be treated like that on iced conductors with a drag
factor that fits (4.2.4.1). The Swiss ordinance on power lines (LeV, SR 734.31,
state 2025-08-01) counts the insulators' own weight in every load assumption
(annex 14, 2.2); its additional load is by definition on the conductors, cables
and the frames of outdoor stations (annex 1, 38), and its wind acts on the line
without additional load (annex 15, 1.2). So a case after the LeV does not ask
for the ice on a post: with an ice diameter given, the result is above what it
asks.

*Worked by hand* (the tests' values): a post 1.6 m long, 220 mm over its sheds,
450 N, 0.3 m², in 20 mm of ice at 900 kg/m³ and a wind of 300 Pa: a cylinder
0.26 m wide and 1.64 m long, 768.5 N of ice; the wind on 0.4264 m², 127.9 N in
place of 90 N; at the base 1218.5 N in place of 450 N from the post itself, and
102.3 N·m in place of 72 N·m.

## In OHL-Structure: the moment on the pylon

*2026-11-14.* A fixed post's moment reaches **OHL-Structure** too: the
line sends, per point and case, the moment of each force component (across,
along, vertical) at the post's lever and the jumpers' moment on its clamp
(the line-values file, version 8); a structure load case's line forces take
them with **their own factors** — the moment of the transverse force times
the transverse factor, and so on, the clamp's moment times the largest
factor — so the factored moment is exact, not estimated. The finite-element
check puts it at the post's base joint **where a frame member meets it**;
where only trusses meet, it is left out and the result says **NOT ON THE
SAFE SIDE**. The pole check takes it at its point (since 2026-11-25:
[the pole check](structures-fe.md)), bending and twisting the pole below
it; before, it was left out there and said NOT ON THE SAFE SIDE.
A **hinged** (braced) post sends no moment: its force and its brace's reach
their points as plain forces. A share of the spans' pull (back / ahead below
100 %) does not scale the post's moment: from the whole pulls, on the safe
side for shares of 100 % or less (said on the row).

**On a structure type** (*2026-11-15*). A structure type's string can be
a post with the same fields (`post`, `hinged`, `cantilever_load`,
`exit_angle`, `exit_direction`; structure file version 13, [Post
insulators on a type](../user-guide/structure-library.md#post-insulators-on-a-type)).
Resolving the line puts them on the line's strings of every structure of
the type: the post is then the same object as one made by hand, and
everything on this page applies to it unchanged — the rigid fixed point,
the moment of its height, its own weight and wind, the jumper's clamp, the
checks of its ratings and the moment sent to OHL-Structure, with the same
NOT ON THE SAFE SIDE notes where they apply. No simplification is added:
the tests compare a typed post's loads and line values with a hand-made
one's. The type is refused where the line would refuse its strings (a
fixed post sharing its wire point, a hinged post without a brace, a strain
post, a post standing on a wire point). OHL-Structure edits a type's posts
(fixed or hinged, rating, exit angles) and draws them: a fixed post with
its base plate, a hinged post with its hinge and its brace.

**A fault fixed on the way:** at a post's base the line has two loads —
what acts at the post's top, and the post's own weight and wind at its
middle. OHL-Structure read only the first of them: forces were missing (not
on the safe side) between 2026-11-14's first step and this one. The values
are now summed per point.

## A jumper at its top: a fixed exit angle

The clamp on a post's top holds a jumper (or a conductor's end) **in a
direction fixed to the structure** (**Decision:** "on the post the flexible
should come in and have a fixed exit angle"): `exit_angle_deg` from the
horizontal (none: level) and `exit_direction_deg` in plan in the
structure's axes (none: towards the jumper's other end as given). Unlike a
section's end clamp, it does not turn with the wind. The jumper is solved
as the elastic rod with that end clamped
([Jumpers](jumpers.md#clamped-jumper-an-elastic-rod)): its bending stiffness
carries the direction into it.

**Its moment on the clamp.** Held in a direction \( \mathbf e \), the
rod's end piece (length \( \ell \), direction \( \mathbf d \)) stores
the energy \( (2EI/\ell)(1 - \mathbf d \cdot \mathbf e) \); turning the
clamp by a small rotation \( \boldsymbol\omega \) changes it by
\( -\boldsymbol\omega \cdot (2EI/\ell)\, \mathbf e \times \mathbf d \), so
the jumper's moment on the clamp is

\[ \mathbf C = \frac{2EI}{\ell}\, \mathbf e \times \mathbf d \]

(the whole bundle's: times the subconductors). It is added to the post's
base moment, \( \mathbf M = \mathbf r \times \mathbf F + \mathbf C \), in
the structure loads (a moment of its own at the base point,
`AttachmentLoad::couple`) and in the post's check. **Simplification, on
the safe side:** factored by the largest of the load case's three factors
(the moment comes from the jumper's weight, ice and wind together).

**NOT ON THE SAFE SIDE with the estimated jumper loads** (the line's
default): the jumper's end *force* on the clamp is then the estimate the
sections take (half its weight, ice and wind), while the moment is the
rod's — and the clamp's moment shifts the jumper's load between its ends,
so the two are not one state, and the error can go either way. The
structure loads and the string check say so, naming the jumpers — those of the
routes that take the estimate, where routes have
[parameters of their own](route-parameters.md) (the string check since
2026-12-28, and since 2026-12-29 also where no section ends at the post). Exact:
the jumpers' own pull (calculation options, `jumper_loads = "pull"`):
force and moment both from the solved rod. A jumper given no bending
stiffness (`bending_stiffness` 0) is hinged: no moment. On a **hinged**
post's clamp the jumper's moment is not taken (the post's bending from it
is not checked).

## A jumper passing through its clamp

*2026-12-26; built, in active development (not approved yet).* **Decision
(2026-12-26):** "Yes go ahead", to a post that is only a suspension clamp for
a jumper to pass through. The wire point then has **no set**, and the jumper
names it as a support clamp. The clamp's middle is held at the post's top in
all three directions, and the clamp turns freely there
([how it is solved](jumpers.md#a-clamp-on-a-post-insulator)).

The jumper's force \( \mathbf F \) on the top is the solved jumper's own (not
an estimate). It goes the same way as a wire's: to the base point with
\( \mathbf M = \mathbf r \times \mathbf F \), into the post's ratings
([below](#its-ratings-checked)), and with its moment to OHL-Structure. The
post's own weight and wind come once, at its middle, as for every fixed post
(before, half of each was added a second time at its base).

By hand, for an upright post of height \( h \), with the jumper's push across
the line \( F_\perp \), its weight on the post \( F_v \), the post's own weight
\( W \) and wind \( Q \): the moment at its base is
\( h\,F_\perp + \tfrac12 h\,Q \), its cantilever load at the top
\( F_\perp + \tfrac12 Q \), its compression \( F_v + W \).

**NOT ON THE SAFE SIDE where the clamp cannot turn:** the jumper's own bending
moment on the post is then left out. The results name the jumpers and say what
makes it safe.

| | The jumper ends at the post | The jumper passes through |
|---|---|---|
| Its wire point | with a set | without a set |
| The jumper there | held at the post's exit angle | free to turn, straight through the clamp |
| On the post | force, and the moment of the clamp | force only |
| Its length | each jumper its own | one jumper, the clamp at a share of its length |

## A braced post: hinged

A **braced line post** stands on a **hinged base** (`hinged`): it turns
about its base, so it carries its load along it only — it pushes or
pulls, a two-force member — and another string at its wire point, its
**brace**, holds it in place (a hinged post without one is refused: it
would fall over). The post and its brace are then an assembly like a V:
its wire point moves with them in the solve, each member's force as
solved (tension positive), the post a member that may push (its
compression rating, when given, flags it beyond; else unlimited). Its own
weight and wind are those of a string: half at each end. With the brace
at 45° above a level post, the brace carries the load on the clamp
divided by \( \sin 45° \) and the post pushes with its horizontal part —
the statics the test checks.

### A pivoting post: held by what is attached to it

*Decided 2026-11-15: "Pivoting should simply be tied to the jumper or
piece it's attached to. And while nothing is attached to it it should just
move freely. It's not the best solution but it should represent the
truth. If braced then some degrees of freedom are locked."*

The post and its braces are pinned at both ends: the post turns about its
hinge in **every direction its braces leave free**, and nothing in the
assembly gives it a stiffness there. With **one brace** (or braces whose
bases lie on one line with the post's base, e.g. straight above it) the
pair turns freely about the line through their bases — for the usual
braced line post, the vertical through its base: its top can move along
the circle of its length, along the line. With two braces off that line
(one ahead and one back) every direction is locked.

**What holds it is what is attached to its top.**

- **The conductor** (a section ends at its top): its top is a free node of
  the section's solve, held by the post and the brace as bars (each its
  axial stiffness, the post pushing as well as pulling) and by the spans
  clamped there. Along the free direction only the wire holds it: the post
  **swings along the line until the wires' pulls balance**, as a
  suspension string swings — at the solved top the wires' pull has no part
  along the circle,
  \( (\mathbf F_{back} + \mathbf F_{ahead}) \cdot \mathbf t = 0 \)
  (\( \mathbf t \) the circle's tangent; the members' weights act down,
  across it for a vertical axis). The spans' tension difference is relieved
  by that swing: a post free to turn about a vertical line takes along the
  line only what its swing turns of the spans' pull across the line
  \( F_\perp \): \( H_{ahead} - H_{back} \approx F_\perp \tan\varphi \). The
  test's hand check: two level 300 m spans clipped in with 300.70 m and
  300.40 m of wire, a 1.5 m level post braced from 1.5 m above its base:
  the angle at which the two elastic catenaries' pulls on the top at
  \( (1.5 \sin\varphi, -1.5\cos\varphi) \) have no part along the circle,
  found by bisection — \( \varphi = 5.70° \), the top 14.9 cm along the
  line, the spans' \( H \) then within 0.1 N; the brace's force from the
  vertical balance, the post's from the horizontal one: the solve agrees
  to 1 µm and 10⁻⁶.
- **In the blocks** (a section strung by tension rolls over sheaves in
  every weather case, [Wire finite elements](wirefe.md)): a suspension
  string swings to the sheave's resultant there. A pivoting post has no
  such position of its own — solved alone under the sheave's pull it
  turns without end (before 2026-11-15 the rolling then did not settle and
  the section was reported not solved). While the length is shared out
  over the sheaves the post is taken where it is given to point (as the
  crew clamps it); the swing comes in the solve that follows, where the
  clamped wire holds it. **Simplification**: the sheave on its top shares
  the length as at its given position, not at its swung one (millimetres
  to centimetres along the line); exact: the post's swing in the sharing.
  Not shown to be on either side; the swing in the solve is exact for the
  lengths shared.
- **A jumper only** (no section ends at its top): the post is **solved
  together with its jumpers** (decided 2026-11-15: *"Should the jumper be
  solved together with the post? — yes"*). A pivoting post has one degree
  of freedom, its turn \( \varphi \) about its free line: its top on the
  circle \( \mathbf c(\varphi) = \mathbf o + s\,\mathbf a + \rho(\hat{\mathbf
  e}_0 \cos\varphi + \mathbf a \times \hat{\mathbf e}_0 \sin\varphi) \)
  (\( \mathbf a \) the axis, \( \rho \) the top's distance from it,
  \( \hat{\mathbf e}_0 \) towards the top as given). For a turn, every
  jumper ending at its top is solved again by the jumper solver with that
  end on \( \mathbf c(\varphi) \) — the clamp's fixed exit direction
  turned with the post — and the moment about the axis of what is on the
  top is
  \( M(\varphi) = \mathbf a \cdot [\mathbf r \times (\textstyle\sum
  \mathbf F_j + \tfrac12 \sum W_i (-\mathbf z) + \tfrac12 \sum A_i
  \mathbf q + \mathbf W_c)] + \mathbf a \cdot \sum \mathbf C_j \)
  (the jumpers' pull and their moment on a clamp holding them in a fixed
  direction, half of each member's weight and wind, a counterweight). The
  post settles where its hinge holds that moment — nothing without
  friction, \( M = 0 \). It is found **from where the post is given**
  (where the crew sets it): stepping out the way \( M(0) \) drives it,
  0.5° growing to 15°, until \( M \) changes sign, then the Illinois method
  to \( 10^{-9} \) of the moment's size — the first balance on its way,
  a stable one (turned further, the moment turns it back), not another
  further round. The jumpers' shapes, sags and pulls are those solved with
  the post there (shown and checked so); the post's and its brace's forces
  come from the statics at that top (each on its base with half its weight
  and wind). Posts that share a jumper (one at each end) are settled in
  turn, each with the other where it is, pass after pass until no turn
  changes by more than \( 10^{-9} \) rad. **Exit clauses**: a whole turn
  without a balance (the load turns it without end), 120 evaluations per
  settling, 20 passes for posts sharing jumpers — then its jumpers are not
  solved and its loads not computed, said (*free to pivot; its loads not
  computed*), nothing made up.

  A pull towards a point inside the post's circle — a fixed load there
  would push the post back over its hinge — settles where the top comes
  nearest that point (the jumper then pulls the post straight towards its
  hinge: a stable balance, the jumper's length holding it): it may lie far
  round (in the loads test, a jumper from the conductor's clamp across the
  line in a 500 Pa wind, about 107°). **Not checked**: whether the
  structure's body is in the way of so large a turn — the model knows only
  the post, its braces and the wires.

  **The jumper's wind with the post turned** keeps the direction and size
  it has on the jumper as given. The jumper's wind is the full pressure
  square to it in plan ([Jumpers](jumpers.md), conservative for its swing);
  turned with the jumper as the post turns, that push would drive the post
  round without end (found on the loads test: no balance within a whole
  turn) — no wind blowing from one side does that. The full pressure kept
  on a jumper turned from square to it is on the safe side for its swing;
  for the post's turn it is the wind from one fixed direction, as it
  should be.

  The test's hand check (and benchmark tbins-007, against an independent
  quadrature catenary and bisection): a 1.5 m level post braced from
  1.5 m above its base, a jumper of 4.0 m of wire without bending
  stiffness from its top to a point fixed at (3, −2.5, 9) m. In still air
  the jumper hangs in the vertical plane through its ends: its pull on
  the top points in plan at the fixed point, and the post settles with
  the top, the axis and that point in one vertical plane, turned
  \( \arctan(3/2.5) = 50.194° \). The solve agrees to \( 10^{-6} \)
  degrees; the members' forces to \( 10^{-6} \).

  *Before 2026-11-15* the post was turned alone under the jumper's pull as
  solved to its top where given, the jumper not solved again: in the same
  case 71.57°, 21° too far; and a pull towards the hinge was reported as
  having no balance. That simplification and its note (NOT ON THE SAFE
  SIDE for the forces' directions in plan) are gone.

  **A rigid jumper** (a tube) ending at a pivoting post holds the post as
  a brace would — its length fixes the top's distance from its other end —
  with a force along it the rigid jumper's model does not carry (it shares
  its weight and wind between its ends only): it is **not solved**, said
  (*a rigid jumper holds the post as a brace would, its force along it not
  modelled*), its loads not computed. A jumper's **support clamp** on a
  pivoting post's strings is solved within that jumper (the post and its
  brace as rigid strings holding the clamp, the post pushing as well as
  pulling — before 2026-11-15 a hinged post there hung as a tension-only
  string); a post holding both a jumper's end and another jumper's support
  clamp is not solved, said.

  **Simplification** (stated, not shown to be on either side): a jumper
  given by its sag is cut with the post where it is given (its design
  case), not with the post settled in still air.
- **Nothing**: free. No stiffness is made up for it: it hangs as its own and
  its brace's weight, the wind on them and a counterweight turn it, and
  their forces are in the structure's loads (since 2026-12-27; before, they
  were not computed: not on the safe side). Every load case says so (*hinged
  post P at T: nothing holds it (free to pivot); its own and its brace's
  weight and the wind on them are in T's loads, as they hang*). Its hinge's
  friction holds it nowhere (**Simplification:** the friction's moment on the
  base is not counted; it is at most the friction given, and turns the post's
  few forces, not a wire's). Where no balance is found, its members are taken
  [as drawn](structure-loads.md#strings-and-counterweights-without-a-wire).
  The string checks do not check it, said.

**The hinge is frictionless by default** — **Decision (2026-11-15):**
*"No friction moment"*, then *"keep that written for the pylon but keep it
frictionless for now with an option to add it if needed"*): safe for the
post and for its swing (the post turns as far as anything can turn it).
**NOT ON THE SAFE SIDE for the structure's longitudinal load**, said with
every load case for each pivoting post (a section or a jumper holding it):
free, the post passes along the line only what its swing turns of the
pull across it, and the spans' pull difference stays in the wire; a hinge
that sticks (friction, corrosion, ice) holds the post where it is and
passes part of that difference into the structure, as a fixed post passes
all of it. The post's and brace's own forces are those of the swung
geometry, a little different from the unswung one.

**A hinge friction**, where needed (a hinged post's `hinge_friction_nm`,
N·m; none: frictionless): the simplest honest law, **stick and slip** about
the post's free line, from where the post is given in every solve (the
stringing state, where the crew sets it — not from the case before: no
history between cases). The hinge holds the post where it is given while
the moment needed to hold it there is at most the friction \( M_f \)
(**stick**); else the post turns the way the load drives it until the
moment about its axis has fallen to \( M_f \), the hinge holding \( M_f \)
against the turn (**slip**). In a section's solve a sticking post is held
by a stiff bar across it at its top (its turning only; 100 m long, ten
times its stiffest member) whose force times the top's distance from the
axis is the hinge's moment; a slipping one carries \( M_f / \rho \) across
it at its top (kept square to it as it turns), and a slipping post turned
back past where it is given sticks again — at most 12 solves, then the
section is reported not solved. With jumpers only, the settling above with
\( |M| \le M_f \) as the stick test and \( M = \pm M_f \) as the slip
balance. The loads then: the force across the post \( \mathbf F_h \) is
the post's shear; the structure takes it at the post's base, reversed, with
its moment there \( -(\mathbf c - \mathbf b) \times \mathbf F_h \) — about
the axis the hinge's moment — and a jumper's moment on the clamp passed
the same way; the note for the pylon then says that its longitudinal load
**includes the hinge's moment up to that value** — still NOT ON THE SAFE
SIDE where the real hinge holds more. Not modelled: a moment that depends
on the force on the hinge (a coefficient of friction times the pin's
load), and the order of the cases (each starts from the post as given).

**Its loads on the structure**: the post's axial force at its hinge and
each brace's at its base, each with half its weight — as for strings
(`SectionShape::attachment_loads`); they reach the structure loads and
the line values sent to OHL-Structure as plain forces at those points (no
moment: a frictionless hinge passes none; with a hinge friction, the
hinge's moment and force at the post's base as above,
`Support::moment`).

## Its ratings checked

**Checks › String checks…** (a rule with `load`) checks each fixed post
in each weather case against its own ratings, where given (each is an
optional limit: unchecked when empty, the notes count the posts without
any):

- **Cantilever load.** The data sheet's rating is the load across the
  post at its top it withstands; the post fails in bending at its base.
  The check takes the bending moment at the base — the wires' force at
  the top (sections and jumpers), the post's own wind and weight at its
  middle, the jumpers' moment on its clamp,
  \( \mathbf M = \mathbf r \times \mathbf F + \tfrac12 \mathbf r \times
  \mathbf F_{own} + \mathbf C \) — its part across the axis
  \( M_\perp \), and compares the **equivalent load at the top**
  \( M_\perp / h \) with the rating.
- **Compression** and **tension** along it (`compression`, `max_load`):
  the force along its axis, the worse of its top (the wires alone) and its
  base (with its own weight).
- The twist about its axis (from the clamp's moment) is computed but not
  checked: posts are given no torsion rating.

A hinged post is checked from its solved force: its compression and
tension against its ratings; no uplift row (it may push). With a hinge
friction its hinge's moment is the bending moment at its base: compared
with its cantilever rating as \( M / h \) (a section's post; a post held
by jumpers only is not in the string check). The loads are
the weather case's (unfactored unless the case carries a code's load
factors); each rating is divided by the rule's **strength factor**
\( \gamma_M \) where the rule gives one (decided 2026-12-06; the limit
shown is the rating / \( \gamma_M \), *From* says *string / 2*), else
taken as given.

**NOT ON THE SAFE SIDE — a rule without a strength factor.** *What is
left out:* the partial factor on the post's mechanical ratings. EN
50341-1:2001, 10.7 (*Mechanical requirements*, p. 132) applies a partial
factor for the material \( \gamma_M \) of at least 2.0 (empirical
approach; a higher value may be specified in the project specification;
with the general approach the national annexes may give other values,
lower ones too) to the insulator's specified mechanical (or
electro-mechanical) failing load (EN 60383-1 or IEC 61109). *Why it can
be unsafe:* with the data sheet's failing loads as the ratings and no
factor, a post loaded to 100 % passes with no margin against its
failing load, where the code asks for twice that load before it fails.
The results say so above the table:
*Failing loads compared without a strength factor (…)*. *What makes it safe:*
give the rule its **strength factor** (for EN 50341-1, 2.0 or the
project's), or state the ratings as **design values** (already divided
by it: *ratings are* in the library or the structure), or use a design-code
plugin whose preset sets the factor. The same holds for the strings'
maximum load ([String checks › Load](string-checks.md#load)).

## Not yet

- A rigid conductor carried on posts — the
  [plan](../development/decisions.md#2026-11-14).
- A pedestal's own loads: a post on the ground stands on a **post
  support** ([Add post insulator](../user-guide/tools-structures.md#a-post-on-the-ground-a-post-support)),
  a structure without a type whose pedestal is a point — its loads on the
  ground lack the pedestal's weight and wind (said NOT ON THE SAFE SIDE
  for its foundation in the window). A pedestal structure type would
  carry them. Posts are placed with
  the [Add post insulator](../user-guide/tools-structures.md#add-post-insulator)
  tool (2026-11-14).
- The ice on a hinged post.
- A jumper **passing through** a post's clamp but held there in one direction
  (at the exit angle): today the clamp turns freely.

*Validation:* `ohl-loads` `post_tests` (the load at the top with its
lever, the moment, the post's own weight and wind at its middle, the
clamp fixed; a jumper on the post's top reaching its base, its far end
on a wire point no section ends at, the clamp's moment in the structure
loads; a braced post pushing and its brace pulling against statics),
`ohl-line` `insulator_ice` (the ice on a post by hand: a thickness, a load per
metre, wind across and at an angle, local ice, a load case's own ice; without the
diameter to the bit as before; a post pulled up with less of its ice),
`ohl-loads` `a_posts_own_ice_is_in_its_base_load` and
`a_post_pulled_up_says_what_its_ice_takes_off`,
`ohl-clearance` `a_posts_own_ice_is_checked_or_said` and
`a_post_pulled_up_is_checked_without_its_ice`,
`ohl-line` `jumper::post_clamp_tests` (a jumper passing through: upright, level
and hanging posts, one or two, in the middle or not, in still air and in wind
from either side, against closed-form catenaries in every stretch; the same
jumper on a string that settles at the same place; the ratings by hand),
`ohl-loads` `a_jumper_through_a_post_loads_its_base_once`, `ohl-clearance`
`a_post_holding_a_jumper_is_checked_against_its_ratings`, `ohl-structure-tests`
`a_jumper_through_a_post_sends_its_moment`,
`ohl-line` `a_post_holds_the_jumper_in_a_fixed_direction` and
`post::tests` (the split into bending, torsion, tension and compression),
`ohl-clearance` `a_post_is_checked_against_its_ratings`, the insulator
library's round trip; on a structure type: `ohl-structures`
`version_13_post_strings`, `ohl-line` `a_type_strings_posts_reach_the_line`,
`ohl-loads` `a_typed_post_loads_as_one_made_by_hand`, `ohl-structure-tests`
`a_typed_posts_moment_reaches_the_pylon` and
`a_typed_hinged_post_sends_forces_only`; a pivoting post: `ohl-line`
`pivot_tests` (one brace pivots, two do not; the swing against the hand
check; in the blocks over sheaves and with equal H, an inclined span, wind,
a weight in one span: settled and balanced along the circle) and
`post::tests` (alone under a load: the swing atan(300 / 400) and the
statics; nothing attached said), `ohl-loads`
`a_jumper_holds_a_pivoting_post`, `ohl-structure-tests`
`a_typed_post_with_one_brace_pivots_and_sends_forces` (the example line in
every weather case); benchmark `tbins-006` (`benchmarks/wirefe/textbook-insulators.toml`:
the swing, the spans' tensions and the members' forces against an
independent reference — quadrature catenaries and Newton on the clamp,
`benchmarks/reference/textbook_reference.py pivot` — to 10⁻⁷). Solved
together with a jumper (2026-11-15): `ohl-line` `post::jumper_pivot_tests`
(the settled turn against the closed form \( \arctan(3/2.5) \), stable
either side, the decoupled 71.57°; the members' statics; stick and slip;
a rigid jumper said; the friction's validation), the rewritten
`ohl-loads` `a_jumper_holds_a_pivoting_post` (the loads the statics at
the settled top, no moment of the pull about the axis), benchmark
`tbins-007` (the turn, the top, the pull and the members' forces against
an independent quadrature catenary with stepping and bisection on the
turn, to 10⁻⁶). The hinge friction in a section: `pivot_tests`
`a_hinge_friction_sticks_or_slips` (sticking: the spans' difference held,
the couple at A1 the wires' moment, the forces on the structure the wires'
pull and the weights; slipping: the wires' moment the friction, the turn
less than without).
