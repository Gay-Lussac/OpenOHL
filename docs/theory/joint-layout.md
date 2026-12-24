# The automatic joint layout

*Built 2026-11-18, in active development.* How **Lay out joints**
(OHL-Structure, [user guide](../user-guide/joint-layout.md)) places a
tower joint's member ends so that they fit, and what that does to the
analysis and the checks. The code: `ohl_structure_link::joint_layout`
(the plan of one joint, a pure function), `layout_run` (the run on a
file, its record, following later edits), `clash` (the 3D check),
`joint_order` (the body, the arms and the top; L1).

> **Status (2026-11-30): the automatic layout does not lay out every
> joint yet.** On the eight private towers it is measured on, it lays out
> about half of the joints it can lay out whole — 3 420 of 6 365 (53.7 %,
> 2026-11-29, [the share](#the-share-of-joints-whole-decision-28); 3 392
> with one load case a tower and the plates' thickness chosen by the
> checks, 2026-11-30, [below](#a-plates-thickness-by-the-checks-where-load-cases-exist-decision-23)).
> The rest is listed with its reason in
> [Review the joints left](../user-guide/joint-review.md) for a person to
> detail or check. Its results are proposals to check: built, in active
> development, not approved yet.

## What is decided, and what is not

The layout decides, per member end bolting by one leg of an angle onto
the flange of a member at the joint: where its steel stops (`cut`), a
sideways move (`shift`) where needed, what it bolts onto (the flange or a
gusset plate), the member's roll that lays it flat, and the plates
(thickness, outline). It does **not** choose the bolts: an end's bolts
are those given (or its member's design data), else a connection preset
for its class, else two of a bolt picked in the window in one gauge line
— those are **provisional**, and a tower with provisional bolts stays at
level 3 for the joint details until the design codes choose the bolts:
since 2026-11-18 (third round) the core's level reads the layout's list
of provisional bolts, so every application, the command line and the
line's calculation level 4 leave the joint details out and say why.

## The angles' orientation first

The layout works from the members' rolls. A tower imported from an
export that carries no member orientation (the tower program's own
files have it, its export does not), or drawn by hand, has every angle
at the default orientation: its legs stand turned anyhow and much of the
bracing then lies on the inner face of a leg's flange, or its axis out of
the flange's plane. **Orient angles** (`ohl_structure_link::orient`)
turns them as a lattice tower is built, from the tower's shape alone:

- **Legs and chords** (class `leg`, or angles running on in line within
  10° through a joint and lying in no face of the legs — a face's
  diagonal running on through its crossing is bracing of that face, not a
  chord): heel out, a flange in each of the two faces
  meeting at the member. The faces come from the neighbouring legs'
  lines: the section of the tower's legs (for a leg; the chords for a
  chord) through the member's middle, seen along it — those within 70°
  of it whose lines a member joins to its line, lying in one plane with
  both within 5° (a face's bracing, a plan member; a portal's other
  column, joined only through its beam, and an arm's chord joined to a
  leg by the arm's bracing are not neighbours) — is a convex polygon of
  which the member is a corner; the two corners next to it
  give the two faces. Where the faces meet at θ ≠ 90° (seen along the
  member), no angle lies in both: the bisector of the angle's legs is
  put on the bisector of the faces, each flange |θ − 90°| / 2 off its
  face (said per member). For a square or rectangular body this is a
  fraction of a degree; for a triangular crossarm 15° — more than the 2°
  a member is laid flat within, so the bracing there needs a bent plate
  or a hand detail. Faces meeting at less than 45° or more than 135°
  (each flange more than 22.5° off) are taken as no corner: the member
  is left (an assumption of the tool).
- **Plan and hip members** (horizontal within 5°, in no steep face of
  the tower): one leg horizontal, the other pointing down — **an
  assumption** of this tool (no water lying in the angle), not a
  standard's; the horizontal leg towards the tower's middle.
- **Face members** (since 2026-11-18, tuning on real towers): every other
  single angle lying in a steep face of the tower — its two ends within
  20 mm (and 5 mm per metre of its length) of the face's plane, its middle
  between the face's two legs or chords — the face's diagonals,
  horizontals and redundants: one leg in the face, the other pointing out
  of the tower, so that it lies on the outer face of the legs' flanges
  (usual lattice practice: the bracing bolted on the outside of the legs).
  The leg in the face points down from the heel where it can (**an
  assumption** of this tool, as for the plan members: no water lying in
  the angle — not a standard's); an unequal angle's leg bolted (its design
  data) is the one in the face. The 20 mm is a tolerance of this tool, not
  a standard's.
- What lies in no face (a diagonal of a sloping crossarm's bottom face, an
  internal diaphragm) is left to the layout.

A roll is written to a hundredth of a degree; the same tower gives the
same rolls (a run again changes nothing).

## The order: the biggest profiles first

(**Decision (2026-11-18):** "pull everything back then line up the biggest
profiles and join them either continuously if they are the same and
aligned or with bolts together if they can fit within each other and if
not with a plate then bring the second biggest profiles back and try to
fit them on a surface of the bigger ones with bolts at first and if too
many are needed add a plate … finally if the angle at which the profile
is coming really doesn't allow for it then add a welded plate".) The
layout follows these steps; what is built and what is not:

| Step | What | Built |
|---|---|---|
| 0 | Every end pulled back: the values a run set taken out first, each end planned from its joint as it is without them | yes (as before) |
| 1a | The biggest pair of angles in line through the joint (the larger legs first): **one part** (`kind = "continuous"`) when they have the same section and are turned alike (the core's rule: in line within 1°, the same roll and reference) and **neither end has bolts** — a splice whose bolts would then go unchecked is left a bolted splice (on the safe side) | yes |
| 1b | The smaller **nested** in the bigger (`face = "nested"`, bolted to it) when its legs fit inside (each at most the bigger's leg less its thickness and root radius) and lie along the bigger's within 5° | yes |
| 1c | Other sections in line that do not nest, both with their bolts (a splice where the section changes), nothing else bolting onto them at the joint: each end bolted onto a **splice of covers**, outer and inner on each leg bolted ([below](#splices-step-1c)) | yes (2026-11-19); with an end bolting onto them there: as before (its bolts would pass through a cover: by hand) |
| 2a | The next members, by class and size, **bolted directly on a flange** of the bigger member where their bolts land on it | yes (as before) |
| 2b | Where not: **onto a plate** lying on that flange (in its plane) | yes (as before; every end of that flange's face onto the plate) |
| 3 | The smaller classes (redundants) the same way, after the bracing | yes (as before: the order bracing, redundants) |
| 4 | An end whose angle of arrival allows no flat fit on a flange or a plate in a flange's plane: a plate in its own plane, **welded** to a plate bolted to the bigger member ([below](#a-welded-plate-in-the-members-own-plane-step-4)) | yes (2026-11-19), where its member then lies at most a plate's thickness farther out than on a flat plate; else a hand detail, said |
| J2b | An end flat on a flange's inner face but leaving over the heel (through the angle's other leg): a **bent plate** — a flat in its plane folded round the heel onto the other leg, bolted there ([below](#a-bent-plate-round-the-other-leg-j2b)) | yes (2026-11-19), after the half turn onto the outer face; else a hand detail, said |

Only one pair is joined at a joint (its base), and none where a member
already runs on through it: a pair crossing the base (an X-brace's other
diagonal) bolts onto it. Joining one part where the ends have bolts would
leave a splice's bolts unchecked (NOT ON THE SAFE SIDE if a splice is
there: an overloaded bolt would not be found), so such a pair stays a
bolted splice. A member joined as one part
is never turned by the layout (its roll stays alike with its partner's).

"Too many bolts", before the codes choose the bolts: the provisional bolts
(the end's own, a preset's, else two of the bolt picked) are tried on the
flange: every bolt clear of the flange's other leg and root by the nut's
corner radius, and the edge distance from its toe (the code's, else the
default minimum). If they do not all land, the end goes onto a plate.

Tried and left out (measured on two real towers, 2026-11-18): some ends of
a flange's face bolted directly and the others onto a plate on the other
side of the work point — more joints then clashed than were laid out;
every end of the face goes onto the plate. On a **built-up** member, where
no plate is laid out, the ends whose bolts land on its angle's flange are
bolted to it and the others left (since L6, J6: onto a plate on the angle
facing them where the member's angles are known and that lays out more,
[below](#plates-on-a-built-up-member-j6)).

## Which member an end bolts onto

An end's `onto` given is kept. Where it is only worked out (the joint's
leg) or missing, the layout names one first — in its planning copy, as it
then writes it — so that the end's leg bolted is the one lying on that
member and a turn laying it flat is found (since 2026-11-18, tuning on
real towers; before, such ends were measured against the leg that was
not bolted and left with "its axis runs out of the face"):

- **Nothing named** (a crossing diagonal, a redundant at a diagonal's
  middle): the member running through the joint (in line with another
  member there, or one part with it), the one part first, then by class
  (leg, bracing, redundant), the wider, then — of two pieces in line not
  one part (J9, 2026-11-19) — the piece on the end's side (whose steel
  lies under its bolts: such pieces each end at the joint), the id.
- **The joint's leg, but in neither of its flanges' planes** (a plan
  diagonal meeting a vertical post; within 2°): a single angle running
  through the joint in a flange's plane of which the end's axis lies (the
  horizontal running through), chosen in the same order. The end then
  bolts flat onto that member, as built; none: the joint's leg kept (and
  the end is left for a bent plate or a hand detail, said).
- **Neither** (since 2026-11-22, L13, [below](#an-ends-host-chosen-by-the-plane-its-axis-lies-in-l13)):
  a member **ending** at the joint in a flange's plane of which the end's
  axis lies — a plan diagonal onto a face horizontal's level leg.

What an end bolts onto is what its restraint is worked out from (the
code's stiffness rule, as for any end bolted onto a member): the member
it is laid out onto, as detailed.

**Two ends bolting onto each other** (the mutual-host guard, the decision D16 of 2026-11-19, built with J9): where the ends named would
bolt onto each other — or one onto a piece in line with the other (the
pieces of a horizontal onto a redundant standing on them, the redundant
onto the horizontal) — laying out both would cut each back onto the
other, the bolts of one beyond the other's steel: physically impossible
(measured on the private real towers before: 5 128 joints). The one
running through the joint (in line with another of its members), else
the larger (class, the wider leg, the id), stays what the other bolts
onto; its own end is **left as it is**, said ("H1: it would bolt onto V
and V onto H2 (in line with it): … its own end left as it is"). Alone,
the guard leaves about a quarter of the ends laid out before (most of
them pieces in line); with J9's pieces confirmed one part, those run on
and nothing is left for it.

## Turned only where it helps

(**Decision (2026-11-18):** "only turn where it helps".) A member lying off what
it bolts onto (more than 2°, `FLAT_OFF`; 5° until the decision of
2026-11-19) is turned by the layout only when

1. one roll lays it flat at all its ends — those at joints not laid out
   in this run too (**one roll for the whole member**, J3 below): the
   turns that make each end flat lie within 2° of each other (a turn and
   a half turn more lay a leg flat alike; an equal-leg angle's other leg a
   quarter turn more); the middle of them is taken, so a turn never spoils
   an end that was flat;
2. no end of it at a joint not laid out in this run is laid out with its
   roll now (that joint would change unasked);
3. at least one of its joints is laid out **with** the turn (the member
   among the ends laid out there, after the clash check).

**Half a turn.** An end on the **inner face** of a flange (its outstanding
leg towards the angle's other leg) that cannot be laid out there — it
leaves the joint towards that other leg — is turned half a turn (its
outstanding leg to the other side: on the outer face, flat as before). As
lattice towers are built: an X-brace's two diagonals lie one on the outer
faces of the legs, the other on their inner faces, back to back where
they cross. The half turn is kept for a member only when more of its ends
are planned laid out with it and no joint of it loses an end laid out;
then as any turn (rule 3 below). A leg's or chord's roll is never turned.

A turn failing 3 is not made: the joints are planned again without it,
until every turn left helps (a member's roll unchanged is never worse for
the joints the run did not lay out). A roll the layout set before is
taken back — the member's roll as it was — when none of its joints is
laid out with it any more (both its joints left for a hand detail). A
roll set by Orient angles on a leg or chord is kept (the tower's shape).

### One roll for the whole member (J3)

(**Decision (2026-11-19):** "each angle's turn chosen for the whole member", then
the same day "you can do 90 degrees turn or more if necessary also start
with aligning the main legs then diagonals and finally secondary braces
with redundant members being last"; built the same day, in active
development, not approved yet. The code: `ohl_structure_link::whole_roll`,
`layout_run`.) An angle's roll is one value for the member: its two ends
cannot be laid flat each on its own. The turn is chosen from **both ends'
needs together**:

- **Each end's turns.** At each end, the turn that lays its leg bolted
  flat on the flange it bolts onto, and that turn and a half turn more
  (the same leg on the flange, its outstanding leg the other way). For an
  **equal-leg angle** whose leg bolted is not given as both legs, a
  quarter turn more as well: its *other* leg then lies on the flange — so
  **the leg bolted may change between its ends**, as it does on towers
  where a member runs from a horizontal flange to an upright one (a hip
  or plan member, a crossarm's bracing). Both legs of an equal-leg angle
  are alike for its check (one leg bolted, the eccentricity gauge to
  centroid), so nothing in the checks changes with it. An unequal angle's
  leg bolted is its design data (the long or short leg in its check):
  never changed by a quarter turn.
- **Within 2° of each other.** A turn of every end, those lying within
  2° of each other (each end then within 1° of flat after the middle of
  them is taken; `FLAT_OFF` — **the decided value** (2026-11-19: "2° for
  both"; 5° before), not a standard's: a leg bolted within 2° of its face
  is drawn and checked as flat on it, the bolts pulling it flat — **an
  assumption**, the smaller the nearer the safe side), as before J3.
  **Tried and left out** (measured on the private real towers,
  2026-11-19, at the 5° of then): taking a turn that leaves every end
  within the whole 5° of flat — the ends' turns up
  to 10° apart, an end out of its face's plane counted with it — laid out
  slightly *fewer* member ends (on ten of the towers 16 319 against
  16 336): the ends then lie up to 5° off and run into more after
  writing, and most members whose ends need turns 5° to 10° apart have an
  end whose axis runs out of the flange's plane besides.
- **Any turn, the smallest that does it** (**Decision:** "90 degrees turn or more
  if necessary"): the same legs at both ends first (so a member laid flat
  that way before keeps its turn), the leg changing only where that alone
  serves both ends; of several such turns the smallest. Else **not
  turned** — never forced — and said with both ends' turns ("… by
  different turns (one roll for the whole member: the turn would spoil
  the other end, whichever leg is bolted): not turned"); its ends left
  off their flange go to step 4's welded plate or a hand detail, as
  before.
- **Class by class** (the decided order): the **legs and chords** are not
  turned to suit what bolts onto them — their roll is the tower's shape
  (Orient angles: heel out, flanges in the faces); then the
  **diagonals** (bracing, class `bracing` or `crossing`, not lying
  horizontal); then the **secondary bracing** — horizontals, plan and hip
  members (bracing lying horizontal within 5°, or a plan member as Orient
  angles turned it) and the members of **no known class** (said: "no
  class given: turned with the secondary bracing"); the **redundants**
  last. Each class's turns are found with the classes before it turned
  (the joints worked out again in detail between classes), so a
  horizontal's turn fits the diagonals as they will be. The same order
  ranks a plane's ends in the search (below) and the planes, and which of
  two members in one clash is left first (the later class).
- **Kept as before**: a roll given by hand (unless *Replace values given
  by hand*), a member joined as one part, a member laid out elsewhere
  with its roll now; the turn made only where it helps (rule 3 above).
- **Orient angles agrees**: it keeps a plan or face member's roll the
  layout chose for both its ends (the record's `rolled`; listed in its
  window, *Rolls the joint layout chose for both ends kept*), and the
  layout starts from Orient angles' roll and departs from it only where
  the ends need it — a run of either after the other changes nothing.
  The **estimated eccentricities** (O45) plan with the same choice (the
  layout's planner run relaxed).

## Concentric first

Every end is first placed **concentric**: the members' gauge lines meet
at the work point (decided 2026-11-18). This is the usual
detailing practice of lattice towers: members connected directly to each
other with minimum eccentricity (ASCE 10-97, 5.1.3). The eccentricity
that remains — from the gauge line, through which the bolts pass, to the
angle's centroid — is the *normal framing eccentricity* of an angle
bolted by one leg, which ASCE 10-97 takes into the member's effective
slenderness (3.7.4.2, the curves for a concentric load and for normal
framing eccentricity at one or both ends; commentary C3.7.4, which ties
"normal" to a bolt pattern whose centroid lies between the heel and the
centre line of the connected leg) and leaves out of the analysis: the
moments of normal framing eccentricities are not computed in the truss
analysis but covered by the member selection (C2.4).

So a concentric end is **drawn** with its gauge line through the work
point (the record's `gauge` mark: a drawing and clash-check offset only,
like the seat of a leg on a flange), while the analysis keeps the
member's axis through the work point and the check takes the
eccentricity gauge to centroid as before (`member_ends`: one leg bolted,
the end eccentric). Nothing new enters the analysis.

**Assumption, on the safe side where the code's curve applies:** the
gauge used is the end's own (given), else the leg's middle (the drawing's
assumption, one gauge line). Commentary C3.7.4 asks for due consideration
when the bolts' centroid lies outside the heel–centre-line band; a gauge
given beyond the leg's centre line is kept as given (the layout never
moves a gauge) and, since 2026-11-25, the ASCE 10-97 check adds the
bending of the part beyond the centre line to the curve's compression
(P·Δe about the angle's principal axes, amplified, Eq. 3.12-1's form;
[ASCE 10-97](asce10.md#bolts-beyond-the-legs-centre-line)) — before,
checked as normal framing eccentricity, NOT ON THE SAFE SIDE. What that
still leaves out (the angle's lateral-torsional buckling under the
moment: no rule in the standard) is said on the member. SIA 263 takes
the real gauge in its N·e already.

## Pulled back: the cut

In each plane (a flange's outer or inner face), each end is a strip — its
leg bolted, from where its steel stops outwards — and is pulled back
(only along itself) until it clears:

- the flange's heel (the corner of the angle it lies on; on an inner
  face, also the angle's other leg and root, by half the gap);
- the strips of the ends placed before it, each widened by half the gap
  (in the decided order of the classes — diagonals, secondary bracing,
  redundants, [J3](#one-roll-for-the-whole-member-j3) —, then the wider
  leg, the larger angle to what it bolts onto, the id): the least cut is the farthest point, along this
  end, of the region where the widened strips overlap (an exact
  intersection of half-strips, clipped as convex polygons);
- the bolts already on that face that are not laid out (a leg's splice
  bolts): each a disc of its head's corner radius and half the gap;
- (since 2026-11-19, J1) the **fixed steel** of the joint where it reaches
  into the end's layer, by the gap: every part not laid out in this plan
  (the members in line, running on, not single angles, given by hand, and
  those left for a hand detail for their own sake — [below](#members-left-for-a-hand-detail-keep-their-place-j2)
  —, their bolts' heads and nuts, the plates and covers given by hand) and
  what the planes before laid out ([the search](#the-search-per-joint-j1)).
  Each piece the clash check cuts the joint into is clipped to the end's
  layer — from its face to two of its legs' (or the flange's, the
  thicker) thicknesses and 0.7 bolt diameters above it (its leg on a
  plate and its bolts' heads) — and seen from above as a convex polygon;
  the least cut is the farthest point of it, along the end, within the
  end's leg widened by the gap. Not what the end bolts onto (nor a member
  running on from it in line), nor what bolts onto the end; a bolt's shank
  through those is not in the way (its head and nut are). **An assumption
  of the tool**: the layer's height is the program's, not a standard's;
  steel above it is left to the clash check after writing, so nothing is
  forced either way.

The cut is rounded up to the millimetre. A cut beyond the **longest
pull-back** (a setting) or beyond half the member less its bolts does not
fit concentric.

## The search per joint (J1)

(**Request (2026-11-19):** "plan ideas to get the automatic layout working",
approved with the recommendations; built the same day, in active
development.) Before, the ends of a plane were placed one after the other
in the decided order, and one that did not fit was left — though the
others pulled back could have made room for it. Now each joint is
**searched**:

1. **The planes on the biggest members first** (on a leg, then on a
   diagonal, on the secondary bracing, on a redundant — the decided order
   of the classes, 2026-11-19; then by the member's id): what bolts
   onto a member laid out on a leg keeps clear of that member as laid out —
   its steel as a box from its cut to half its length, its outstanding leg
   as high as it is wide, its bolts' heads, a plate under it as the hull of
   its bolts with their edge distance. **An assumption, on the safe side for
   the fit** (the boxes hold the angle and more); what the boxes miss is
   caught by the clash check after writing.
2. **In each plane, every order that can matter.** At each step every end
   not placed yet is tried — concentric and pulled back, else the least
   sideways shift that fits ([above](#moved-sideways-the-shift)) —; an end
   that fits nowhere now fits nowhere later (each end placed only adds what
   the others keep clear of), so it is left; each end that fits is placed
   in turn, **in the decided order** (the class — diagonals, secondary
   bracing, redundants —, the wider leg, the larger angle, the id), and the rest searched again (backtracking). A placing
   already reached in another order is not searched again.
3. **The best**: the most ends placed; then the least eccentricity (the
   moves off concentric, summed); then the first found. The first found
   is the decided order filled one after the other (as before the
   search), so the decided order wins every tie — the search only departs
   from it where that lays out more or moves less. Typically a smaller
   member placed first and a bigger one pulled back past it, where the
   smaller one cannot be pulled back far enough within half its length
   less its bolts.
4. **Bounded**: at most **400 placings per joint** (`NODE_LIMIT`, the
   program's starting value — measured on the private real towers: see
   below —, not a standard's); a joint whose search stops there takes the
   best found and says so with each end it leaves ("… (the search stopped
   at its limit of 400 tries)").
5. **Pulled back past a clash** (the 3D search): after writing, a member
   whose laid-out steel, bolts or plate would run into anything is first
   pulled back past it — its least cut the point of the clash along it,
   the depth and the gap beyond its cut — and the joint planned again; up
   to three times per end while rounds are left (six rounds per run, the
   last two leaving such members as they were), then it is left as it was
   with the clash, as before. A cut given by hand is never pulled back.

Deterministic (the same joint and settings give the same plan: every
order and tie fixed by the members' order and ids), no new clash (what is
written runs into nothing but members left for a hand detail whose place
is not kept free, below), values given by hand kept (a cut, a shift, a
roll, what an end bolts onto: the search places round them). A longer cut
changes no member force (the analysis runs on the members' axes); a
shift, as before, is an eccentricity the analysis takes.

## Members left for a hand detail keep their place (J2)

(Approved 2026-11-19.) A joint that is not laid out whole keeps the
ends that fit; the members left are named with why ("N2: by hand R1 (its
place kept free), the rest laid out — R1: too short for its bolts …").
A member left **for its own sake** — it fits nowhere even alone: no roll
lays it flat, on an inner face running towards the other leg, built up,
too short for its bolts, its cut given by hand in the way — **keeps its
place as it is**: every end laid out keeps clear of its steel and bolts as
they are (in the plan, and in the clash check after writing, where a clash
with it counts as any clash), so the joint then needs only that member by
hand. **Not kept free** — said with what it runs into, as before:

- a member left for want of room beside the ends laid out ("no room on one
  plate", pulled back to clear one of them) or for a clash after writing:
  it runs into them as it is, and its hand detail takes it out of their
  way (it is the one that does not fit);
- a plate laid out under a member left (its hand detail may bolt it onto
  that very plate), and the members joined first (one part, nested,
  spliced — the biggest profiles, step 1).

**An assumption of the tool**: the place kept is the member as it is in
the file, not where its hand detail will put it; a hand detail that moves
it elsewhere may need the ends round it laid out again (Lay out joints
after the hand detail). Measured on two private real towers, keeping the
place free costs 0.2 and 1.7 % of the ends laid out (against the members
left kept clear of in the plan only); keeping the place of every member
left free — also of those left for want of room, plates under them refused too — cost a quarter to a third of them
(tried, left out).

## Moved sideways: the shift

Only where concentric does not fit, the end is moved sideways, either
way, the smallest move first, up to the **shift limit** (a setting) —
searched every 5 mm since L32 (before, a millimetre at a time:
[the searches to 5 mm](#the-pull-back-and-shift-searches-to-5-mm-l32)). The move is written as the connection's
`shift` (beyond the concentric place). The analysis takes it as a rigid
end offset (an eccentricity the force line passes the work point by):
the moments where a frame member meets the joint; where only bars meet
it, the shifted member's own check takes the moment (since 2026-11-18),
and a cable's is left out and said per member and case, **NOT ON THE SAFE
SIDE** there (a cable cannot bend: the moment is missing, so the members
round that joint can carry more than shown; check them by hand) ([Eccentric member ends](structures-fe.md#eccentric-member-ends-rigid-end-offsets)).
The code's slenderness curves cover only the normal framing eccentricity
(above), not this additional one. That is why a shift comes last and is
limited: on the real towers measured the layout needed a shift for
very few ends (see the settings below).

At level 3, where the joints are not laid out, the option **Estimated
eccentricities** (O45, 2026-11-19) takes the shifts this planner would
give — run relaxed, nothing written — and the shift limit as an upper
bound where no layout fits: [Estimated eccentricities](estimated-eccentricities.md).

## Onto the flange or onto a plate

When every bolt of a plane lands on the flange — at least the angle's
thickness, root radius and the nut's corner radius from the heel, and
at most the flange's width less the edge distance (the code's minimum
from its plugin, else the structure's default minimum edge distance —
1.5 bolt diameters to start with, `[default_bolt_minimums]`; a default
minimum, assumed, not a code's: it takes no force, so it may be smaller
than a code's would be, **NOT ON THE SAFE SIDE** in that sense: a bolt
nearer the edge than the code allows, with a smaller bearing or
tear-out capacity, would not be found; a code's plugin giving its
minimum, or a larger default, makes it safe) from it —
the ends bolt on directly. A provisional bolt's pitch and end distance
not given are the default minimum spacing and end distance (3 and 1.5
bolt diameters to start with), as the joints are drawn.
Otherwise every end of the plane goes onto one plate on that flange, each
pulled back further where needed so that its bolts lie past the flange's
toe (or heel) by the nut and the gap: the nuts behind the plate clear of
the flange. The plate is as thick as the thickest leg bolted on it, its
outline round the bolts with the code's end and edge distances (the rule
of [plates](joint-plates.md)), cut at the flange's heel by half the gap
so that the plates of a corner's two faces do not overlap. At a corner the
two plates are each bolted to their flange (usual lattice practice) or,
as a choice, welded together. On an **inner face** (since 2026-11-18) the
plate lies between the flange and the members as on the outer one, its
outline cut at the angle's thickness and root radius and half the gap
from the heel — clear of the angle's other leg and its root — and the
clash check sees it like any part. On a built-up leg no plate was laid
out (it is drawn through the work point, where its checks take it): a
hand detail — since L6 (J6, [below](#plates-on-a-built-up-member-j6)) a
plate on the angle facing the ends where the member's angles are known.

**On the steel of what it bolts onto** (J9 and D16, 2026-11-19): where the
member an end bolts onto **ends at the joint** — not one part through it
(`continuous`): pieces in line not confirmed one part, a member whose own
end is laid out here — the end bolts on directly only where every bolt
lies on that member's steel, past where it starts by the end distance (the
code's, else the default minimum): its cut as laid out in this plan, else
as given or worked out, else the work point. Otherwise the plane goes onto
a plate (as for bolts off the flange), else a hand detail. The planes
whose ends bolt onto a member whose own end is laid out here are planned
after that member's plane, so its cut is known. *Conservative*: the
pieces of a member in line are taken to end at the joint until the user
confirms them one part (the joint checks' own rule, O19 stage 4.5); a
bolt within the end distance of a cut is not counted as on the steel.

## A welded plate in the member's own plane (step 4)

(**Decision (2026-11-18):** "finaly if the angle at which the profile is coming
really doesn't allow for it then add a weleded plate that is also bolted
to the other profiles with the other part of the plate to fix it"; built
2026-11-19.) An end whose leg bolted lies more than 2° off the flange it
bolts onto and that no roll lays flat at both its ends (a hip or plan
member flat on a horizontal at one end and arriving off the leg's flange
at the other, a crossarm's face member at the chord) is laid out on two
plates welded into one: a plate **in its own plane** (its leg bolted lies
on it, its bolts through it) and the **flat plate** of its face on the
flange (as step 2b's, the face's other ends bolted onto it), joined where
their planes meet — a plate bent there, made of two plates welded.

- **Which face.** The flange in whose plane its axis lies most nearly
  (else the other one); on the flange's outer face, or on its **inner
  face** when it comes from the flange's other side (its axis behind the
  outer face — hip and plan members inside a leg's corner) or lies along
  it with its leg bolted facing away. Its leg bolted must face that face
  (else half a turn is tried, as for an inner face; else a hand detail),
  lie at most 75° off it (`TILT_MAX`, the program's starting value: the
  plate would stand nearly square to the flat one), and it must leave the
  joint away from the heel on an inner face (the angle's other leg) and
  not run down towards the flange more than 2° (`FLAT_OFF`).
- **On the flange's plane.** Its strip is laid out with the others (its
  cut, a shift) as its section's and its plate's footprint on the
  flange's plane, its lengths along it as they lie on that plane; its
  bolts past the flange's toe (or heel) by the nut and the gap as on a
  plate, and its plate past it by half the gap (under it, near the seam,
  the plate lies as low as the flat one).
- **The seam.** The member is moved along the flange's normal (so it
  stays where it was laid out across the flange; the drawing's seat,
  `PlateSeat::lift`) the least that keeps its leg bolted, from where its
  steel stops to past its bolts and to half its length, the gap (the
  weld's room) above the line where its plane meets the flat plate's
  face, and its bolts the edge distance (the code's in a plate of its
  leg's thickness, else the default minimum) from that line. Its plate:
  round its bolts with the end and edge distances (along and across the
  member, as a plate is drawn), down to the seam. The flat plate: round
  its own ends' bolts and the flange from the work point as far along as
  the seams reach, heel to toe, kept to its side of each seam and cut at
  the heel by half the gap; it must reach the flange over at least half a
  square of the flange's width (room for its own bolts to it — the
  program's starting value, not a standard's) and keep every bolt of its
  ends the edge distance from each seam.
- **The weld.** Both plates as thick as the thickest leg on them; welded
  from both sides along the seam, each side a throat of four tenths of
  that thickness in whole millimetres, at least 3 mm (`weld_throat`: a
  partly penetrated weld from both sides, **the layout's choice, not a
  standard's**), its length both sides together (`[[plate.weld]]` with
  `size`, `length` and — since 2026-11-25, J7b — `sides = 2`, automatic
  in the record; a weld given by hand keeps the user's values). SIA 263
  6.3.3.5 takes a partly penetrated weld as a fillet weld: the weld check
  of [plates](joint-plates.md) applies as it is (its force, its moments
  about the seam), each side a fillet of half the length. The members of
  each side lie in their plate's plane, so the moment about the seam's
  own line is nil for one welded plate on each side; where two plates in
  their own planes are welded to one flat plate, the moment of the
  other's member about a seam is not nil: the two fillets take it as a
  couple across the plate, its thickness the lever arm (**on the safe
  side**, [a weld's sides](joint-plates.md#a-welds-sides-j7b)). Until
  2026-11-25 the data said the weld's length on both sides together, not
  that it is two fillets, and such a weld was said **NOT ON THE SAFE
  SIDE**; a file laid out before keeps no `sides` until laid out again
  and is checked as the worse of one fillet and two (on the safe side).
  ASCE 10-97 has no weld rule: not checked, said.
- **Its line of action.** The member lies on its plate, so farther out of
  the flange than on a flat plate: by the gap's and its leg's rise over
  the tilt. The analysis keeps every member's axis through the work point
  (as for any gusset: its thickness and the leg's seat are drawn, not
  analysed). **Assumption, on the safe side by a limit:** a welded plate
  is laid out only where it puts the member's axis, at its bolts, at most
  **one plate thickness** farther out of the flange than a flat plate of
  the same thickness would (about what a filler plate adds); farther, the
  end is left for a hand detail with why ("its axis would lie 25 mm
  farther out of the flange than on a flat plate … not in the analysis").
  The joint eccentricity of a gusset (its thickness, the leg's seat) is
  not in the analysis anywhere — usual for lattice towers, **not a
  standard's rule**; the limit keeps a welded plate within it.
- **Never forced**, deterministic and followed as every plate: the
  plates' outlines and the weld are automatic values of the record (the
  plate in its own plane marked `own_plane`, so the joint details seat
  its member on it), a value given by hand on them is kept, and the clash
  check tests the plate in its own plane against the flange too (it does
  not lie on it).

## A bent plate round the other leg (J2b)

(Sent 2026-11-19: the example joint of a gusset plate folded along a
line so that its two flats follow two planes, members bolted on it from
both; approved the same day, before J3; built the same day, in active
development.) An end lying on a flange's **inner face** that leaves the
joint **over the heel** — towards the angle's other leg, through which it
would run — fits neither on the flange nor on a flat plate in the
flange's plane (that plate would have to pass through the other leg). It
goes onto a **bent plate**: one flat **in the end's own plane** (where
it lies, beyond the other leg's outer face), folded along the angle's
line — the line of the member it bolts onto — round the heel onto the
**other leg's outer face**, the second flat, bolted to that leg. Typical:
a plan or hip member arriving from inside a tower at a face horizontal
whose second leg points out of the tower.

- **The order.** A flat fit first: the half turn that lays such an end on
  the flange's outer face ([above](#turned-only-where-it-helps)) is
  checked as before the bent plates (the run plans its half turns with
  them off), then the bent plate, then a hand detail. The welded plate of
  step 4 is for an end no roll lays flat; the bent plate here is for an
  end flat on its plane but on the wrong side of the heel. A bent version
  of step 4's plate is not built: with the same limit on its offset it
  would lay out about the ends the welded plate does (its bend's room is
  about the weld's) — an open question (bent before welded, as
  galvanised towers are rarely welded?).
- **Where the end lies.** As it is drawn on the flange's inner face (its
  gauge line through the work point): only pulled back. The plate takes
  its leg's place — the flat in its plane lies where the flange would be,
  beyond the other leg — so it lies **no farther out** than directly on
  the flange (a flat plate would put it a plate's thickness farther):
  nothing new for the analysis, the plate offset of the estimated
  eccentricities 0. Its steel keeps beyond the other leg's outer face the
  plate's thickness, the bend's inside radius and half the gap; its bolts
  the plate's thickness, the radius and their edge distance in the plate
  (the code's, else the default minimum) — **an assumption on the safe
  side**: the plate runs on round the bend, no free edge there.
- **The plate.** As thick as the thickest leg on it (as every plate the
  layout makes); its **inside bend radius two thicknesses**, up to the
  millimetre (`BEND_RADIUS_RATIO`) — **the program's starting value, not a
  standard's**: the least radius a plate may be bent to cold is the
  steel's (its grade, thickness and the bend's direction to its rolling),
  to check by hand; a radius given on the bend is kept. The bend's angle
  is the angle between the two legs (90° for an angle).
- **The flat in the end's plane**: round its bolts with the end and edge
  distances (along and across the member, as a plate is drawn), to the
  bend line — where the two flats' middle planes meet. The ends of one
  plane share it.
- **The flat on the other leg**: from the bend line to that leg's toe, as
  far along as the bend and **two bolts onto the leg** (`[plate.leg_bolts]`,
  provisional: the end's bolt, the default spacing apart about the bend's
  middle, in one gauge line): their head clear of the bend — the inside
  radius and the nut's corner past the flange's thickness — and their nut
  clear of the flange's other leg and root, the edge distance (the
  code's, else the default minimum) from the leg's toe. Where the leg is
  too narrow for that the end is left for a hand detail, said ("no room
  for its own bolts on … other leg (55 mm wide; they need 36 mm from its
  heel and 24 mm from its toe)"). **An assumption of the tool**: the
  head's clearance from the bend is the program's rule, not a standard's.
  The provisional bolts keep the tower at level 3, as every provisional
  bolt.
- **The other leg's outer face.** Where ends are laid out there on a flat
  plate (step 2b), that plate is the bent plate's flat: as thick as the
  thicker of the two, its outline reaching over the flat's place too,
  bolted to the leg as above. Where an end is laid out there directly on
  the leg (step 2a) and the flat would lie under it, or ends there are on
  more than one plate, the end over the heel is left for a hand detail,
  said. The clash check after writing tests the rest, both flats as
  slabs to the bend line (a sharp corner: more steel than the bend has —
  on the safe side for the fit).
- **Its checks.** The two flats are two plates of the file, one part
  (`[plate.bend]`, [data model](../development/data-model.md)): each is
  checked as a flat plate with the members bolted onto it — their bolts,
  bearing, tearing, the Whitmore section — through the plate checks as
  they are; the flat on the leg is held by its own bolts onto the leg (the
  joints' own checks: the holding bolts with the resultant of the
  members' forces on the part and its moment, the leg's bearing under
  them; their tension with prying where the code's plugin works it out,
  [joint groups](joint-groups.md)). The member's force crosses the bend
  square to the flat on the leg; the **bend's own bending** under it is
  checked since 2026-11-19 by the code's plugin ([below](#the-bend-in-bending-2026-11-19));
  a plugin without that check: not checked, **NOT ON THE SAFE SIDE**, said
  on the row (a failure of the bend would not be found; a code's plugin
  with `joint-check-bends` checks it). No weld.
- **Its weight**: from the developed area — the two flats to the bend
  line less, per metre of bend, (r + t/2)(2 tan(θ/2) − θ): the straight
  lengths to that line against the arc, both at the middle of the
  thickness (**an assumption**: of the usual lines that keep their length
  the one giving the longest arc, the heavier count).
- **Never forced**, deterministic, followed as every plate: the bend and
  the flats' outlines are automatic values of the record (the flat in the
  members' plane marked `own_plane` and `bend`, the joint details seating
  its members on it square to it), a value given by hand on them kept.

### The bend in bending (2026-11-19)

(The decision of 2026-11-19; `ohl_structure_link` `bends`, the
plugins' `joint-check-bends`.) The section along the bend line — its
width the bend's length, its depth the plate's thickness — is a row of
the joint checks ("plate P1/P2, its bend") per load case.
OpenOHL works out what acts on it from the axial forces Nᵢ of the members
on the flat in their plane (each along its direction dᵢ from the joint;
a the flat's direction square to the bend line, away from it; l along
the bend line; n the flat's normal; o the bend's middle):

- across the bend N = Σ Nᵢ (dᵢ · a); along it V = |Σ Nᵢ (dᵢ · l)|;
- about the bend line M = Σ |Nᵢ (dᵢ · a)| eᵢ + |N| sin θ · d — eᵢ the
  distance of member i's force line out of the flat's middle plane (half
  the plate's thickness and the angle's centroid from the back of its leg
  bolted; another section: its steel's farthest point from its axis),
  θ the angle the plate turns through at the bend, d the lever from the
  bend line to the farthest bolt holding the other flat on the leg (else
  that flat's farthest edge, said);
- in the plate's plane M_in = |Σ Nᵢ ((cᵢ − o) × dᵢ) · n|, cᵢ the centroid
  of member i's bolts;
- (since 2026-11-25) **a frame member's end shear and moments**, where
  the case's end forces are known (OHL-Structure's runs): its shear
  \( \mathbf V_i \) (its end force on the plate square to its axis; the
  axial part is Nᵢ's, not taken twice) and moment \( \mathbf M_i \),
  carried to its bolts' centroid, \( \mathbf M_i + (\mathbf p - \mathbf c_i)
  \times \mathbf V_i \) (p the joint), and on to the bend's middle,
  \( + (\mathbf c_i - \mathbf o) \times \mathbf V_i \): the shear's part
  across the bend added to N, along it to V, square to the flat to V by
  size; the moment about the bend line to M by size, in the plate's
  plane to M_in, and its twist about the across axis a to M by size —
  *on the safe side*: a thin plate's largest torsion stress is
  \( 3T/(w t^2) \) (St-Venant's thin rectangle; S. Timoshenko & J. N.
  Goodier, *Theory of Elasticity*, 2nd ed., 1951), counted as a
  bending stress \( 6T/(w t^2) \), at least its von Mises equivalent
  \( \sqrt 3 \cdot 3T/(w t^2) \) and its Tresca one. Before, left out
  (said NOT ON THE SAFE SIDE below). No plugin interface changed: the
  same four values reach the plugin, larger.

- (since 2026-11-29, O44 L34, decision 21) **the lap's eccentricity
  apart**: of M, the part of the single angles bolted by one leg whose
  own check takes an eccentric connection is sent beside it, and the
  plugins take it on the plate only up to its yield
  ([the bend row's eccentricity](#the-bend-rows-eccentricity-on-the-plate-up-to-its-yield-the-rest-in-the-member-decision-21)).

*Conservative assumptions:* the members' moments about the bend line
added by size (the worst of their signs); the whole force across the
bend turned by the bend's angle and held at the farthest holding bolt,
the largest moment that flat's cantilever can give, **taken at the
bend** (where the flat bears on the leg's face, less); the normal and
the shear stresses taken at one point of the section (the codes'
checks below). **NOT ON THE SAFE SIDE** (by what it leaves out, so the
bend's stress can be higher than checked): the bend short across its
section — no buckling across it (the flats' own strut checks take
theirs); where the end forces are not known (a plate check given axial
forces only, `plate_usage_cases`), a frame member's end moments and shear
are not added at the bend — OHL-Structure's run gives them (above).
Not modelled yet: check such a bend by hand where its buckling may
govern.

The plugins apply their code to that section: **ASCE 10-97** Eq. 3.13-1
(P/P_a + M/M_a, P_a = F_y A on the gross section by 3.10.1, the
allowable moments F_y S of the gross elastic section by 3.14.1–3.14.3,
S = w t²/6 and t w²/6), with the shear along the bend by the yield
criterion of von Mises (R. von Mises, *Mechanik der festen Körper im
plastisch-deformablen Zustand*, Göttinger Nachrichten, 1913):
√(σ² + 3 τ²) ≤ F_y — the standard has no rule for it, **on the safe
side**; it gives no least bend radius (said). **SIA 263:2013** 4.3.5.4,
formula (6), the comparison stress of a plane state of stress
√(σ² + 3 τ²) ≤ f_y/γ_M1, the stresses elastic (5.2.1, 5.2.6: W_el —
**on the safe side**, no plastic resistance (5.1.3, W_pl) relied on in a
cold-bent zone); the inside radius against 5.7.1.2, Table 14 (the least
radius where a weld is made within 5 t of a cold bend: 1 t up to 3 mm,
1.5 t up to 6 mm, 2 t up to 12 mm, 3 t up to 24 mm, 10 t beyond) — a
smaller radius on a bent plate with a weld (where, not known) said NOT
ON THE SAFE SIDE, without a weld a note (the table does not apply). The
program's two thicknesses (`BEND_RADIUS_RATIO`) stays the starting
value (the decision of 2026-11-19: no shop value given).

## Splices (step 1c)

*Since O44 J7 (2026-11-19) the layout no longer makes these splices
itself: never written silently, they are proposed with the leg splices
([below](#leg-splices-proposed-j7)) — both pieces of no leg, with bolts,
nothing else on them, as here — and written when the user confirms.*
A splice an older run made is taken out by a run again (as here) and
proposed again. What follows is the rule as it was:

Two angles in line through the joint (within 5°, their legs along each
other within 5°: the nesting tolerance), of **other sections** that do
not nest, **both with their bolts** — where the section changes, a splice
must be — and with **no other end bolting onto them there** (nor onto
nothing named, which would be named one of them) are joined first: a `[[splice]]` at the joint, its covers on
both faces (outer and inner) of each leg bolted (both legs where the
ends bolt by both), as thick as the thicker member's leg, both ends
bolted onto it (`onto` the splice). Its bolts then pass through the
member's leg and two covers: two shear planes worked out from the plies
(a count given still wins, said where it differs), the covers checked
as plates for their share of the force by area — the checks of
[laps and splices](joint-laps-splices.md), unchanged. The members are
drawn on their work lines, butt at the joint (not lapped). A splice the
layout made is automatic (the record's `made`, `splice` and its covers'
thickness): a run again makes it again; one whose covers were changed by
hand is kept, the user's. Where an end bolts onto them at the joint —
on the private real towers every leg splice of other sections has its
bracing there (measured 2026-11-19: tried, every such splice's cover ran
into the bracing and left it, and joints laid out whole before were
lost) — no splice is made: the bracing's bolts would pass through a
cover, a detail by hand; the members stay as given.

**Not known where:** two angles in line of **one section**, turned alike,
with bolts (a leg's splice bolts are its members' design data, at both
ends of every leg member): spliced here, or one part through the joint
and spliced elsewhere — the data do not say. They are left as given
(drawn lapped, as before) and the joint says so ("… where the splice is
is not known …"), first among its reasons when the rest of it is left
too; giving the splice (or confirming the two one part, J9) lets the layout lay the
rest out. Never a splice bolt check dropped: one part is made only where
neither end has bolts (step 1a), else where the user confirms the pieces
one part ([J9](#pieces-in-line-one-part-confirmed-j9); the preview
proposes them).

## Pieces in line: one part, confirmed (J9)

(The decision D15 of 2026-11-19; built, in active development,
not approved yet.) Two pieces of one member line through a joint —
**the same section**, in line within 1° (the core's angle for one part,
`CONTINUOUS_ANGLE_DEG`), the same reference and orientation, their rolls
within 2° — with **nothing given there** of how they are joined are
**proposed one part** (`kind = "continuous"`) in the layout's preview,
for the user to confirm per joint or all at once (*Confirm all*), in one
undo step. It is **never a silent default**: a run only says them; until
confirmed each piece **ends at the joint** — in the joint checks (their
steel from their cut; O19 stage 4.5) and in the layout (above) — *on the
safe side*: a splice, if there is one, keeps its bolts checked; one part,
the pieces' bolts there are not a splice (their members' design bolts
stay at their other ends).

**Pieces of a leg with bolts** (their own or their members' design data)
are leg splice places since J7 (2026-11-19): proposed one part by the decided rule and listed with the leg splices
([below](#leg-splices-proposed-j7)).

Not proposed, and said why:

- a **splice given** at the joint naming either piece, a connection's
  `kind` given at either end, an end given by hand to bolt onto something
  else, or bolts given at an end: the joint is detailed as something
  else;
- other sections, references or orientations, or rolls more than 2°
  apart.

**Rolls a little apart.** Orient angles turns each piece to its face on
its own, so pieces of one member often differ by a fraction of a degree
(on the private real towers up to about a degree). The core reads two
pieces one part only with the same roll; confirming writes every piece of
a chain confirmed together the roll half-way between theirs (the mean of
their rolls) — a pair alone turns each piece by at most half the 2°. A
chain takes in the pieces **already one part** with any of its pieces
(given `continuous`; [L27](#a-run-again-on-a-laid-out-file-l27)): they get the chain's mean roll too, so
that a part already one is never left turned apart (each piece turns by
less than the spread of the chain's rolls — where a part joins, more than
half the 2°: the new piece is within 2° of its neighbour, the part's
other pieces turn with it). The 2° is the flatness
the joint details allow a leg bolted (`FLAT_OFF`): **the decided value**
(2026-11-19: "2° for both"; 5° before), not a standard's. Such a roll is then the user's (no longer the
layout's: a later run does not turn it back), and the layout never turns
pieces one part.

Confirmed, the pieces **run on** through the joint: they are not laid out
(nothing to pull back), what bolts onto them bolts onto the member
running through, and the joint checks see one member there (its bolts'
end distances from its steel through the joint, no splice). A run
replacing values given by hand keeps them (one part is what the steel
is, not a layout value). The layout's own values at the two ends (a
previous run's cut, shift, `onto`) are taken out when confirming.

**After writing** (J9 and D16): an end laid directly onto a member is
checked against that member **as written** — laid out in the same run, or
left as it was by the clash rounds (then as the file has it, not as the
plan saw it: e.g. its own `onto`, named only in the planning copy, is
not written for an end left, so its leg bolted may differ): each bolt's
hole within that member's flange, and on its steel where it ends at the
joint and its cut is known — the joint checks' own rule. An end that
would not fit so is left as it was too, said ("laid out, its bolt …
would not lie within its flange … (left as it was)"), and the joint is
planned again without it, as for a clash.

## Leg splices proposed (J7)

(The decisions of 2026-11-19 — "a change of section is a splice;
the same section is one part unless marked; a command proposes the
splice places and the user confirms"; "bracing bolted through the outer
splice cover: yes, after the splice places" —; built the same day, in
active development, not approved yet. The code:
`ohl_structure_link::leg_splices`.) The import gives a leg's splice bolts
as its members' design data: at **both** ends of every leg member, so
where the splices are is not in the data (on the private real towers
every leg piece but a few has them). The layout's preview proposes the
**splice places** of the legs; **nothing is written silently** — *Confirm*
per joint or *Confirm all*, one undo step each. Until confirmed each piece
**ends at the joint**, in the joint checks and in the layout (as for J9's
pieces in line): *on the safe side*.

- **A change of section: a splice.** Two pieces of a leg (both of class
  `leg`) in line through a joint (within 5°, their legs along each other
  within 5° — the nesting tolerance, `NESTED_ANGLE_DEG`, an assumption of
  the tool) of **other sections** (another section id: a change of
  thickness, size or steel) are proposed spliced: a `[[splice]]` at the
  joint, its **covers outer and inner on each leg bolted** (both legs where
  an end bolts by both; the model's flat covers), both ends bolted onto
  it. *Assumed, said in the proposal:*
  - the covers **as thick as the thicker piece's leg** — the program's
    starting value, not a standard's; the covers are then checked as
    plates for their share ([laps and splices](joint-laps-splices.md#covers)),
    which says when that is too thin;
  - the **bolts the import gives** (the pieces' design data); a piece
    without any gets **provisional** bolts (the preset for the class
    `leg`, else the bolt picked — two in one line), listed so: the tower
    stays level 3 until the codes choose them.
- **The same section: one part.** Pieces of one section of a leg with
  bolts are proposed one part — J9's pieces in line (the core's 1°, their
  rolls within 2°), flagged a leg splice place and listed here.
  Confirmed, their bolts are **not checked at that joint** (they are
  checked where the pieces are spliced): **NOT ON THE SAFE SIDE** where a
  splice of one section is really there (a leg longer than a stock
  length: its bolts then go unchecked, so an overloaded bolt would not be
  found) — the decided rule; to mark such a splice, give it by hand at
  the joint (it is then not proposed one part).
- **Not proposed**, said why: a splice given at the joint naming either
  piece; a `kind`, `onto`, `face` or bolts given by hand at either end;
  not two single angles (a built-up leg's splice: by hand); in line
  within more than 5° (a leg's knee); legs not along each other; the
  smaller angle nesting in the bigger (the layout bolts it nested, step
  1b).
- Two pieces of **no leg** of other sections, both with bolts and nothing
  else bolting onto them there (step 1c's rule), are proposed the same way.

**Confirmed**, a splice is the user's: a run (also one replacing values
given by hand) keeps it and its pieces' `onto`, and keeps their
provisional bolts listed as provisional; it is not proposed again.

### Bracing bolted through the outer cover

Once a splice is confirmed, a member end at the joint lapped on the
**outer face** of a spliced piece's leg where the splice has an **outer
cover** bolts **through the cover** (`Arrival::through`):

- it is **seated on the cover** — moved out of the leg by the cover's
  thickness; its bolts pass through the cover, the piece's leg and the
  inner covers on that leg: their **grip** is its own leg, then the outer
  cover, the leg and the inner cover (the inner cover counted wherever it
  lies under the bolt or not — *on the safe side for the bolt's length*;
  for the drawings and the bolt list only);
- the **outer cover is drawn round its bolts too** (the code's edge and
  end distances in the cover) and **checked as a plate for the end's whole
  force** — its bolts' bearing, block shear, section and distances
  (`plate_checks`): *on the safe side* — the leg under the cover takes
  none of it there;
- the **end's own checks are unchanged**: one shear plane (lapped), the
  bearing on its own leg and on the leg it bolts onto (the cover's
  thickness not added: *on the safe side*);
- **The end's extra offset** (since 2026-11-25): the end lies the cover's
  thickness **farther out of the leg** than lapped directly. Where the
  joint details are taken (level 4) that offset is an **offset of unknown
  sign** in the member's own check (`eccentricities::cover_offsets`, the
  core's `free_offsets`: along its bolts' axis, the outer covers'
  thickness on that leg; never in the solve) — its moment N·t whole and
  sign-free, *on the safe side* for the member, the joint's other members
  relieved of nothing; said in the run's notes ("… bolted through a
  splice's outer cover …"). Before, left out and said NOT ON THE SAFE
  SIDE. At level 3 the joint details are not read: as an end on a gusset
  plate there (O45 D), the offset is not analysed.
- **NOT ON THE SAFE SIDE**: the cover is a **packing** between the end
  and the leg: the bolt's bending across it is not checked — neither
  ASCE 10-97 nor SIA 263 gives a reduction for packings (searched, none
  found), other codes do for thick ones. A thick packing bends the bolt
  more, so its shear resistance can be lower than checked; until a
  rule is decided (roadmap O44, the question of 2026-11-25), keep
  covers thin under such ends or check their bolts by hand.

In the layout such an end's plane is the cover's face: the cover is no
obstacle to it, the splice's own bolts (their nuts on the cover) are — the
end is pulled back clear of them, as of any fixed steel. It is bolted
**directly only**: where its bolts do not land on the leg's flange (the
flange's rules, and J9's cut-back rule: every bolt on the piece's steel
past its cut by the end distance), it is **left for a hand detail**, said
("… a plate over the cover is not laid out") — a gusset plate over a
cover is not laid out automatically. An end on the leg's inner face is
not taken through an inner cover (the cover is fixed steel to it, as
before). The clash check takes an end through a cover as lying on it,
its bolts' shanks through it.

**Not confirmed**: no cover, the pieces end at the joint, the ends onto
them laid out as by J9 (onto a plate where their bolts do not land on
the piece's steel past its cut, else a hand detail) — *on the safe side*.

## No fit: a hand detail

An end that does not fit is **left exactly as it was** and listed with the
reason (two members within a few degrees: no room on one plate; an end
running towards the angle's other leg on an inner face; bolts that cannot
pass the flange within the longest pull-back; a member that no single
roll lays flat at both its ends whose welded plate does not fit, with
why); the rest of the joint is laid out. A splice the layout made counts
as a part of the two members it joins: a cover running into anything
leaves them as they were.
After writing, the joint details and the [clash check](#the-clash-check)
are worked out again. Where a laid-out part would run into anything, the
members of it — a member, its bolts, or the members on a plate — are left
as they were, with the clash ("laid out, … would run 6 mm into each
other"), and the rest of the joint is planned and checked again without
them (since 2026-11-18; before, the whole joint was left) — since
2026-11-19 (J1) after being pulled back past the clash up to three times
first ([the search](#the-search-per-joint-j1), point 5). Of two parts
laid out in one clash, the member is left before the members of a plate,
then the later class in the decided order before the earlier (a
redundant before the secondary bracing before a diagonal), then the
larger id. After six
such rounds a joint still clashing is left whole, as it was. Nothing is
forced: what is written runs into nothing but the members left for a
hand detail whose place is not kept free (whose clashes are said with
them; [J2](#members-left-for-a-hand-detail-keep-their-place-j2)).

## Laid out once, applied to the joints like it (J4)

(**Decision (2026-11-19):** "lay out once, apply to the joints like it"; built the
same day, in active development, not approved yet. The code:
`ohl_structure_link::joint_kinds`, `use_detail`.) A lattice tower
repeats its joints: its symmetry (mirror planes, quarter turns about its
axis) and its repeated panels.

- **Joints of one kind.** Two joints are of one kind when one of the
  eight rigid maps keeping the vertical — the identity, the quarter, half
  and three-quarter turns about the vertical, the mirrors in the two
  vertical planes of the axes and in the two diagonal ones —, with the
  move from one joint to the other, carries every member end of the one
  onto a member end of the other: the same **direction** (within 0.002 as
  the length of the difference of the unit vectors, about a tenth of a
  degree), the same **length** (within 2 mm), the same **cross-section
  turned alike** (its outline where it is, within 2 mm — so the rolls
  match), the same **class**. For the layout's run, also what the planner
  reads of each end: its bolts, its leg bolted, what it bolts onto (the
  matched member), where it sits, running on as one part, a cut or shift
  given, its bolts where they are; and no plate or splice at either joint.
  **The tolerances are the tool's, not a standard's** (a drawing's
  rounding). A tower's axis is taken vertical; the maps are about each
  joint's own work point, so the tower's centre need not be known.
  Deterministic: the joints in the file's order, the first of a kind its
  representative, the maps tried in a fixed order.
- **In a run.** One joint of each kind is planned; the others take its
  plan, mapped: the members said as theirs, the plates' outlines, heel
  lines, seams and bend lines moved, mirrored or turned there; the lengths
  as they are (a cut, a shift towards what the end bolts onto, a gauge's
  distance, a bolt along and across a leg: the same on a mirrored or turned
  joint). Every joint is then written and **checked for clashes in its own
  place**, as before; where a copy runs into anything its members are
  pulled back and the joint **planned on its own** (the clash rounds, as
  for any joint) — never forced. **An assumption of the tool**: the code's
  edge distances are taken alike for ends of one section, class and bolts
  (they are worked out per member from its code rules; the same rules
  give the same distances).
- **The command** *Use this detail at other joints*
  ([user guide](../user-guide/joint-layout.md#use-this-detail-at-other-joints);
  until 2026-12-21 *Apply this joint's detail to similar joints*)
  copies a joint's detail as it is in the file — laid out or detailed by
  hand — onto these joints, matched by their members only: its connections,
  plates and crossing bolts replace theirs, mapped as above; and onto the
  joints of the same kind at other widths ([below](#one-kind-of-joint-across-widths)).
  A copy counts as given by hand; of the layout's marks only those that say
  how an end or a plate lies go with it, and a provisional bolt stays
  provisional. A splice is not copied (by hand). One undo step.

## One kind of joint across widths

(2026-12-21; built, in active development, not approved yet. The code:
`ohl_structure_link::joint_kinds_near`, `use_detail`.) The panels of a
tapering body are the same panel at other sizes: from one level to the next
the braces run a few degrees flatter or steeper and the members are shorter.
The kinds above leave only the symmetry there, so a person details the same
joint once per level.

- **The kind.** Two joints are of one kind when, under one of the same eight
  maps, their member ends pair one to one with the same class and the same
  shape of cross-section, their directions within a limit (10° unless
  chosen otherwise) and turned alike within it; lengths, and the size of
  section when asked for, are free. **The limit is the tool's, not a
  standard's**: it says which joints are offered the detail, never that it
  holds there. Of several pairings the nearest is taken (the angles squared,
  summed); where another is as near, the match says so and is not used by
  itself.
- **A brace turned another way about its own axis** is still of the kind.
  First it is **left as it lies**: its bolts go through the leg that lies
  as the matched one's, at the same distances from its own heel and end,
  and the joint is looked at so. An angle running level from corner to
  opposite corner inside the body can only be served so, as its two ends
  see its standing leg on opposite sides. Only where that does not fit does
  the copy **turn** it. That changes designed steel, at its other end
  too: it is said with the member and the angle. Two copies that would turn
  one member two ways take it as the first of them has it. Where turned it
  does not fit either, it is left as it lies. Where the joint at the
  other end keeps a detail, that joint is looked at again with the member
  turned, and the copy does not fit when that detail no longer does. A
  member turned by hand, and one whose other end is at a joint detailed by
  hand, is turned only when a person ticks that joint. The member the
  others bolt onto is never turned.
- **Kept, always**: how each end is held, the leg bolted, its face; the
  number, size and grade of the bolts, their gauge lines, gauges, pitch and
  distances; a plate's thickness, steel and welds.
- **Worked out again** from the angles there: where along a member its
  bolts lie, so that they stay on the same line of the leg they go through;
  a plate's outline, carried there and laid in the plane its members' legs
  give there, drawn again round its bolts where one lies too near its edge;
  the angle of a bent plate; where the steel stops, only where the copy
  would run into something. On another size of section a gauge that leaves a
  bolt too near the edge is taken in proportion to that leg.
- **Whether it fits** is looked at on a copy in each joint's own place,
  against what the joint copied from shows itself: no more parts running
  into each other, no bolt nearer an end or an edge than the design code's
  distances (the structure's own minimums where no code gives any) by more
  than there, legs flat on what they bolt onto, bolts inside their plate.
  Where it does not, the joint gets the detail only when a person asks for
  it, and is then marked as needing a hand detail, with why.
- **This is not a check of strength.** No force is looked at, so a detail
  that fits may still be too weak where the forces are larger: the joint's
  checks are out of date after a copy and only a run says that it holds.

## The quick round (L1)

(**Decision (2026-11-19):** four ideas for the automatic layout, approved in this
order; built 2026-11-20, in active development, not approved yet. The
code: `ohl_structure_link::joint_order`, `layout_run`, `joint_layout`.)
Each idea has its own switch (`LayoutSettings::bottom_up`, `more_plates`,
`onto_search`, on by default; off: as before, for the comparison), was
measured on the private real towers alone and with the others
([below](#measured-l1-2026-11-20)) and is kept only where it helps.

### Bottom up, then out (a)

(**Decision:** "try to go bottom up and out. More things align on the body from
the bottom up and then less at the mast ends (arms and top)".) A tower's
joints are sorted into its **body**, its **arms** and its **top** from the
geometry alone, never from names (`joint_order`):

- **The body's outline at each height** is the convex hull of the points
  where the legs' lines pass that height — the members of class `leg`
  running within 30° of the vertical (an arm's chord of class `leg` lies
  flatter; one line: the outline is that point).
- A joint **in the outline** at its height (within 0.10 m: a drawing's
  rounding and a leg's own width) is of the body; **outside** it, of an
  arm — so is a joint at a height the legs do not reach; the body above the
  highest arm joint is the **top** (the peak), and so is what lies above the
  legs' highest point. The 30° and the 0.10 m are the tool's values, not a
  standard's.
- **The order**: the body from the bottom up, then the arms and the top
  working outwards — an arm joint by how far it lies outside the body's
  outline, a top joint by how far above the highest arm joint (or the
  legs) — each tie by height, then the id. No legs found: every joint of
  the body, from the bottom up. Deterministic.

**Where the order matters.** Each joint is planned from its own joint in
detail: the cut, the shift, the plates and the clash rounds of one joint
do not depend on another's, so in most of the run the order changes
nothing. It matters in two places, which now follow it:

1. **The joint a kind is planned at** (J4): the first of the kind in this
   order (before: in the file's order); the others take its plan, mapped,
   checked in their own place as before.
2. **A member's roll** is one value for all its ends (J3). Where no one
   roll lays every end flat and **none of its ends lies flat now**, the
   member was left as it was; now it is turned to lie flat at its end
   **first in the order** — the body's end before an arm's, the lower
   before the higher —, its other ends taking what comes (step 4's welded
   plate or a hand detail), said ("… turned to lie flat at N2, its end
   first bottom up, then out; its others as they come"). The turn is kept
   only where it helps (rule 3 above). **A turn never spoils an end that
   was flat**: tried — turning to the end first in the order whatever the
   others — it laid out fewer joints whole on a sample of the real towers
   (43.6 % against 43.9 % on six of them).

### Slightly more plates (b)

(**Request:** "maybe increase slightly the possibility of having plates".)
Today a face goes onto a plate only where the direct bolts do not land.
Now the plate is also tried:

- **In the plan**, where it leaves members for a hand detail: each face
  bolted directly (up to four per joint, `PLATE_TRIES`, the program's
  bound) planned on a plate instead; taken where that lays out **more** of
  the joint's ends — direct bolting wins a tie (the plate's penalty). On the
  real towers this almost never changes a plan: the planner's boxes do not
  hold the nuts behind a flange, which a plate would move away (L2).
- **After writing**, before an end bolted directly is given up: an end
  that would be left as it was — its clash or misfit not cleared by
  pulling it back (three times), or pulled back past its longest
  pull-back — is first put on a plate (its face onto one, once per end),
  kept where the plan then lays it out; the clash rounds check it as any
  end, a round being left to do so. Never forced.

**NOT ON THE SAFE SIDE** as for every plate the layout makes: an end on a
plate lies the plate's thickness farther out of the flange than bolted
directly, an offset not in the analysis (the joint eccentricity of a
gusset, usual for lattice towers, [above](#a-welded-plate-in-the-members-own-plane-step-4)):
its moment is missing, so the member's usage there can be too low; planned (roadmap O45 D: the seat offsets as rigid end offsets), meanwhile check such members by hand or keep a margin; (b) makes more such ends (measured below).

### Redundants and the body's diagonals bolted directly (c): tried, left out

(**Decision:** "Redundant members are usually bolted into another and diagonals
of the shaft too but it can depend".) Direct bolting onto another member
is already the first choice of every end: a face goes onto a plate only
where its bolts do not all land. Built and measured: on a face going onto
a plate, the redundants and the body's diagonals whose bolts land stayed
bolted directly, the others on the plate. **No gain** on the real towers
(below: 33 joints more whole of 64 760, 16 more not fitting as given): the members bolted directly ran into the plate of the others on
the same flange — the members leave the flange across the plate's place
beyond its toe —, as the mixed face tried on 2026-11-18. Left out; a
redundant bolted onto another member where that lays out more is what (d)
gives.

### What an end bolts onto, searched (d)

Today the member an end bolts onto (`onto`) is a fixed rule before the
plan ([above](#which-member-an-end-bolts-onto)). Now, for an end the
plans leave for a hand detail (its `onto` not given by hand, unless
replaced):

- **The other members it could bolt onto**: the single angles at the
  joint not in line with it (20° to 160°), in a flange's plane of which
  its axis lies (within 2°, `FLAT_OFF`), not bolting onto it nor running on
  into it — in **today's rule's order** (those running through the joint
  first, then the one part, by class, the wider, the piece on its side, the
  id). Today's choice is the first one tried and the tie-break: the joint
  keeps it unless another lays out more.
- **Each pass** names the next member for every such end in the planning
  copy (as the run names `onto` today) and plans those joints again; a
  joint takes the names where its plan lays out **more ends** and leaves no
  end as it is that was not before (an end named onto a member it cannot
  lie on is not laid out). At most **two passes** (`ONTO_TRIES`, the
  program's bound on the extra work).
- **The guard** (for (d) and for (b) in the plan): after the clash rounds,
  a joint whose plan L1 changed and that lays out **fewer ends than
  today's plan of it** is planned again as today (its names taken back) —
  one more pass of the clash rounds over those joints. Today's ends after
  the clash rounds are at most its planned ones, so a joint keeps L1's plan
  only where it does at least as well as today: *on the safe side for the
  comparison* (some gains are given up).
- Not for the planner relaxed (the estimated eccentricities, O45): without
  writing there are no clash rounds to judge by.
- The mutual-host guard (D16) applies as before; what an end bolts onto is
  what its restraint is worked out from, as detailed (unchanged).

### Three more of the joint checks' rules checked after writing (2026-11-20)

Found while measuring L1, on for every run: after writing, the run checks
as the joint checks do (as for an end laid onto a member, J9 and D16):

- the **holes of the ends bolted directly into one member** (or the run it
  is one part of) overlapping each other's or those of the other ends onto
  it as written — an end on a flange's outer face and one on its inner face
  bolted through the same place (holes nearer than their radii together,
  not one hole): the later end (class, then id) left as it was, said
  ("laid out, its holes in … would overlap those of … (left as it was)");
- **a plate's own bolts onto the member it lies on** (a bent plate's flat,
  J2b) outside its outline, or beyond the end of that member's steel
  where it ends at the joint (before its cut), as written: the members on
  the plate (and on what is bent or welded to it) left as they were, said.
  (The planner placed a bent plate's own bolts without that member's cut:
  placed on its steel since 2026-11-20, [below](#the-bent-plates-own-bolts-j2b-fix).)

The joint is planned again without them, as for a clash. Before, such
joints were written and the joint checks said them *does not fit, as
given*. The bent plate's own bolts drawn a few millimetres outside the
flat's outline on some members (where the flat is laid out and where its
bolts are drawn disagreed): looked into with L2 — the member under the
plate was drawn bolted by its other leg (its plate taken to lie on the
joint's leg), [below](#each-plate-on-the-member-it-lies-on-a); the check
stays.

## Clash-aware planning (L2)

(**Decision (2026-11-19):** the real 3D shapes while planning, not boxes; before
an end is given up for a clash, the other face or the plate's other side
tried — approved with the other ideas of that day; built 2026-11-20, in
active development, not approved yet. The code: `joint_layout`,
`layout_run`, `joints`.) Before L2 the members left after the clash
rounds were the biggest group of reasons on the private real towers
(about 36 800). Sorted by the two parts of each clash: a plate with a
member's steel about half of them, a bolt's head, nut or shank with a
plate a fifth, a member with a member an eighth, a plate with a plate a
tenth, and the bent plate's own bolts about 1 450 ([measured](#measured-the-bent-plates-own-bolts-and-l2-2026-11-20)).
Looking into them found two things the planner and the drawing did not
agree on, before any shape: a plate's member and a moved member. Three
parts, each a switch (`LayoutSettings::plate_on`, `exact_plan`,
`clash_tries`), on by default; measured alone and together.

### The bent plate's own bolts (J2b fix)

The two bolts holding a bent plate's flat on the other leg
([above](#a-bent-plate-round-the-other-leg-j2b)) were placed about the
middle of the ends' bolts, without looking at the member they bolt onto.
Now:

- **On that member's steel**: where it ends at the joint (not one part
  through it), past where its steel starts by the end distance (the
  code's, else the default minimum) — its cut as laid out in this plan,
  else as given or worked out, else the work point (*conservative*: a cut
  not known is taken at the work point); the pair moved out along it where
  needed, the flat with them.
- **Where that member will be drawn**: where its own end is laid out at
  the same joint, the plate is laid out where it will lie (moved across by
  its move and lifted onto its plate), so that the flat's outline and its
  bolts (drawn from that member) agree. On a member laid out on a welded
  plate in its own plane (step 4): not followed — the bent plate is not
  laid out there, said.
- **Not through a hole** of that member's own end or of an end bolted
  onto it, as written (the joint checks' rule): else the members on the
  plate left as they were, said.

Most of the bolts drawn outside the flat's outline (the question of L1)
came from the next point: the member under the plate drawn bolted by its
other leg.

### Each plate on the member it lies on (a)

The joint details took every plate to lie on the **joint's leg** (the
joint details' rule for a plate given by hand: the leg by class, else the
largest member near the vertical): its plane with one member on it
spanned by that member and the leg, the flange under its worked-out
outline the leg's, and in the clash check the plate and the leg (not
tested against each other). The layout lays plates on the flange of the
member an end bolts onto — at a bracing joint, a diagonal, a horizontal,
a chord of an arm. There the plate was drawn in another plane (its one
member drawn bolted by its other leg), with the leg's flange in its
outline, its clash with its own member reported and its clash with the
leg hidden. Now each plate the layout makes **names the member whose
flange it lies on** (`on`, structure file version 23,
[data model](../development/data-model.md)): drawn, seated, tested in the
clash check and in its own axes for corrections by hand on that
member. A plate given by hand without it: the joint's leg, as before.

Clashes hidden before are now seen — a plate on a member reaching over
the leg at the work point (*on the safe side*: such ends are now left,
said). The joint checks take the plate as it is now drawn (its plane,
its outline over the flange of the member it lies on); their rules are
unchanged.

### What the clash check sees, while planning (b)

The plan of a plane ([pulled back](#pulled-back-the-cut), [searched](#the-search-per-joint-j1))
kept each end clear of the fixed steel in a slab over its face: its leg
and its bolts' heads. Now, as the clash check after writing sees it:

- **Its outstanding leg to its full height**, over the leg's own band
  across the end: the fixed steel and what the planes before laid out, up
  to the leg's width over the face (and the thicker of the two legs
  more); the angle as its two legs, each a box (the root's fillet left
  out: more steel than the angle has — *on the safe side for the fit*).
- **Its bolts' nuts and the shanks beyond them behind the face**: each
  bolt's disc of the nut's corner radius, from the face to the thicker of
  its leg and the flange behind it and the nut and the shank's end (the
  drawing's proportions) — the deeper of the two cases, directly on the
  flange and on a plate (*an assumption on the safe side for the fit*).
- **Each plate's outline as it will be drawn** (the joint details' rule,
  [plates](joint-plates.md)): round the work point, each member's leg over
  its bolts (from its first bolt less the end distance, not before the work
  point, to its last plus it), each bolt's distances in the plate (its
  end and edge distances in a plate of the member's leg's thickness; the
  plate is as thick as the thickest — *on the safe side*: the outline at
  least as large as drawn), and the flange under it across its width as
  far along as those reach; cut at the heel as the run cuts it. Tested in
  its thickness against the fixed steel (not a member on it, the member it
  lies on or one in line with that, nor a member left for a hand detail —
  the run lets a plate lie under those), the plates and covers given by
  hand and what the planes before laid out. A plate that would run into
  something is not laid out: its members whose bolts land on the flange
  bolted directly (c, below), the others left for a hand detail, said
  ("… on a plate on N1, the plate would run into D4 …").
- **What the planes before laid out**, for the planes after: each end's
  legs, its bolts' heads and now their nuts and shanks behind the flange
  or plate, and its plate as drawn (before: the hull of its bolts).
- **A member laid out at the same joint is planned where it will be
  drawn**: the planes on it (their ends bolting onto it, a plate on it)
  come after its own plane (as for its cut, J9) and are now taken where it
  will lie — moved across by its move (its gauge line through the work
  point, a shift) and lifted onto its plate. Before, they were planned
  where it lay before the run, and the bolts and plates on it were drawn
  elsewhere than planned.

Each piece is the clash check's own: its corners, convex, clipped to the
slab and seen from above as a convex polygon; two convex polygons tested by
separating axes in the plane (exact for convex pieces), overlapping by more
than the clash check's tolerance. **Deterministic and bounded**: no new
search (the same placings per joint), the same order and tie-breaks; a run
again identical. **Not followed** (as before, left to the clash rounds
after writing): an end on a welded plate in its own plane (step 4) and
its plate, a bent plate's flat in the members' plane, a member on a
welded plate in its own plane as what others bolt onto.

### Tries before an end is left for a clash (c)

- **Bolted directly instead of on its plate**, where its bolts land on the
  flange: in the plan, where the plate would run into something (above);
  after writing, an end on a plate that would be left as it was for a
  clash, once per end while a round is left, kept where the plan then lays
  it out.
- **The other face of the flange (the half turn)**: an end the
  clash-aware plan leaves for what it, or its plate, would run into is
  tried half a turn round (its outstanding leg to the other side, so that
  it lies on the flange's other face), with the ends the run already
  turns so (an end on an inner face running towards the angle's other
  leg) — kept for a member only where more of its ends are laid out and
  no joint of it loses one, as those.
- **Not built**: the clashing end on a plate of its own on the same face.
  A plate reaches the work point and the flange under it whatever ends are
  on it: a second plate on the face would run into the first and into what
  the first ran into there.

### Two more of the joint checks' rules checked after writing

Found measuring L2 (for every run, as the three of L1,
[above](#three-more-of-the-joint-checks-rules-checked-after-writing-2026-11-20)):
the layout laid out more, and some joints were written that the joint
checks said *does not fit, as given*. Now the run also checks, as written:

- **the bolts of each member on a plate the layout made within the
  plate's outline** (a plate in its member's own plane and a bent plate's
  flat have their outlines laid out in the plan; a member drawn elsewhere
  than planned lies off them): else that member left as it was, said
  ("laid out, its bolts on a plate on N1 would lie outside the plate's
  outline (left as it was)");
- **a member not laid out at the joint bolting onto one that is**: its
  bolts, where they are, still within that member's flange and on its
  steel past its cut (the rule an end laid onto a member left as it was is
  checked by, J9 and D16, the other way round) — else the member laid out
  is left as it was, said ("laid out, D4 (as it is) would then not fit
  onto it: …"). Not asked of a member left for a hand detail: its hand
  detail places its bolts (J2).

The joint is planned again without them, as for a clash. *On the safe
side*: what does not fit is not written.

### Redundants and the body's diagonals bolted directly (L1 c), again

L1 (c) ([above](#redundants-and-the-bodys-diagonals-bolted-directly-c-tried-left-out))
was left out because the members bolted directly ran into the plate of
the others on the same flange — the plan did not see that plate. With the
plate's outline in the plan it does; built again as
`LayoutSettings::direct_first` and measured on top of L2 (below).

## L2's follow-ups (2026-11-20)

(The recommendations made with L2 — its questions 4, 5 and
6 —, small and on the safe side; built 2026-11-20, in active development,
not approved yet. The code: `joint_layout`, `layout_run`, `joints`.) Two
are switches (`LayoutSettings::short_plates`, `slide_holds`), on by
default; the third is a fix of the record.

### A plate stopping short of what it would run into (a)

A plate's outline worked out reaches the work point and the flange under
it (the rule for plates of 2026-11-02, "keep hidden in the shape of the
corner"). About 9 000 ends were left in L2's plan because their plate
would run into steel already there, mostly near the work point (a member
left as it is there, a mutual host's partner, a built-up member, a piece
in line). Now, where the outline round the work point would run into
something, the plan tries:

1. **Stopping short of the work point**: the outline round each member's
   leg bolted from where its nearer edge crosses the flange's toe (or its
   first bolt less its end distance, whichever is nearer the joint; not
   before the work point) to its last bolt plus the end distance, each
   bolt's ring of its end and edge distances in the plate (the code's,
   else the default minimums — as every plate's outline), and the flange
   under those across its whole width as far along as they reach; cut at
   the heel as before. The plate spans the whole free part between the
   flange and the bolts (the member's force crosses it there) and lies on
   the flange beside the legs.
2. **Cut straight short of what it would still run into**: where the short
   outline still runs into something, a straight cut — the line that
   parts that thing from what the plate must keep (the legs from the toe
   over their bolts and the bolts' rings) farthest, the plate stopping half
   the gap short of it (half of what parts them where that is less); at
   most four cuts (`CUT_TRIES`, the program's bound).
3. Kept where it then runs into nothing and still lies on the flange over
   at least half a square of the flange's width (room to bear on it; the
   program's value, as step 4's flat plate's); else the plate is not laid
   out, as before (said: "… the plate would run into D4 (stopping short of
   the work point too) …").

The plate is convex (a hull, cut by straight lines) and every bolt on it
keeps the code's end and edge distances from its edge: the cuts never
enter the rings. The run marks such a plate `short` in its record (the
joint details draw it so) and writes its outline with the cuts. **After
writing** the run checks, as the joint checks do, that every bolt on such
a plate keeps those distances from the outline as written (the plan and
the drawing may differ by a millimetre); else that member is left as it
was, said. Not for a flat plate with plates in their members' own planes
welded or bent from it (it must reach the seams and the flange from the
work point).

**The plate checks take the outline as cut** ([plates](joint-plates.md)):
the end and edge distances, the block shear's paths and the width the
sections are checked with are measured to the outline as written, so a
plate stopping short is checked as it is. The strut's **free length**
(a plate in compression) runs from the bolts towards the joint to the
plate's edge that way: at least to the flange's toe — the outline keeps the
legs from where they cross it — so the plate's free part beyond the flange
is in it; where the plate lies on the flange it is held on one side only,
by contact (*an assumption*, as before for the plate round the work point,
whose free length reached farther). **NOT ON THE SAFE SIDE** in the same
sense as every plate the layout makes: how the plate is fastened to the
flange it lies on is not modelled (the members' bolts hold it; a flange
running on through the joint has no bolts of its own there), so the
plate's free length, and with it its buckling, can be worse than checked
— unchanged by the short outline; not modelled yet: check how such a
plate in compression is held by hand.

### The bent plate's own bolts clear of the holes there (b)

J2b's two bolts holding a bent plate's flat on the other leg were placed
about the middle of the ends' bolts, then moved out along the leg past its
cut; about 670 ends were left after writing because the first holding bolt
fell on a hole there (most often the member's own first bolt). Now the
pair is **slid along the leg** — the least slide first, either way, away
from the work point on a tie, at most the longest pull-back — until each of
its bolts keeps the **default minimum spacing** from every hole through that
leg: the member's own end there and the ends bolted onto it, those laid out
in this plan where they will be, the others where they are. *On the safe
side*: the joint checks' rule is only that holes do not overlap; the
spacing keeps the heads and nuts apart too. No place within the longest
pull-back: the bent plate is not laid out, said.

### An `onto` given by hand kept in the record (c)

An end's `onto` given by hand (a member) is kept by the layout; where the
layout puts the end onto a plate on that member, the file then names the
plate. Before, the record took that value as the layout's, so a run again
took it out and the end was planned from the rule — the hand value lost.
Now the record keeps the hand value (`onto=D4` among the end's marks): a
run again puts it back before planning, the window says "onto (yours: D4,
kept)", an edit of the end's `onto` makes the new value the user's, and
*Replace values given by hand* replaces it as before.

## A plate bent by a few degrees (L3)

(**Decision (2026-11-19):** "a plate bent by a few degrees" for the ends whose
member needs rolls 5°–20° apart at its two ends — the second group of ends
left after L2; the example joint sent shows a gusset plate bent at a
corner. Built 2026-11-20, in active development, not approved yet. The
code: `joint_layout` (`Room`, `rooms_for`, `own_geometry`), switch
`LayoutSettings::small_bends`, on by default.) An angle's roll is one value
for the member (J3): where its ends need rolls a few degrees apart, one end
lies flat and the other is off its flange by the difference. Shops bend
the gusset (or the end's own connection plate) by that much so that the
brace lies flat on it.

- **Which end takes the bend.** The rules of J3 and L1 (a) unchanged: a
  turn never spoils an end that lies flat now, so where one end is flat it
  stays flat and the other takes the bend; where none is, the member is
  turned to lie flat at its end first bottom up, then out — the body's end
  before an arm's or the top's, the lower before the higher —, so the end
  on the arms and the top (or the higher one) takes the bend. *Not built*:
  preferring the end with fewer members (an open question).
- **The plate.** As step 4's plate in the member's own plane (its member's
  leg bolted lies on it, its bolts through it; round them with the end and
  edge distances down to the line where its plane meets the flat plate's
  face), but **bent from the flat plate on the flange** along that line —
  one plate, no weld (`[plate.bend]`, structure file version 22, as J2b's;
  no new field): its angle the angle between the member's leg and the
  flange, its inside radius two thicknesses (`BEND_RADIUS_RATIO`, the
  program's starting value as for J2b), its bend line where the two flats'
  middle planes meet. The flat plate on the flange is step 4's (the face's
  other ends on it, covering the bend line and the flange from the work
  point).
- **Away from the flange or towards it.** The flap may turn away from the
  flange (the member on the bend's inside, lifted the least that keeps it
  on the flap) or towards it past the flange's toe (the member on the
  outside, lowered the least that keeps it so): both are tried; of those
  that fit, the one moving the member's axis least from where it lies on a
  flat plate (away from the flange on a tie); then the welded plate of step
  4, as before; else a hand detail, said with why each does not fit.
- **The bend line clear of the bolts.** The bend's curved part reaches
  (r + t) tan(θ/2) either side of the line (r the inside radius, t the
  plate's thickness, θ the angle — the outside radius, *on the safe
  side*); the member's steel keeps half the gap beyond it, its bolts their
  edge distance (the code's in a plate of the member's leg's thickness,
  else the default minimum) beyond it. *An assumption of the tool*: the
  edge distance from a bend's curved part as from a free edge (the plate
  runs on there).
- **Its line of action.** As for step 4 (the same limit): the member's
  axis at its bolts at most **one plate thickness** farther out of the
  flange than on a flat plate — or, turned towards the flange, nearer —
  else not laid out so. The joint eccentricity of a gusset is not in the
  analysis (usual for lattice towers, not a standard's rule): the limit
  keeps the bent plate within it; **NOT ON THE SAFE SIDE** by that offset,
  as for every plate the layout makes (its moment is missing, so the member's usage there can be too low; planned (roadmap O45 D: the seat offsets as rigid end offsets), meanwhile check such members by hand or keep a margin). The estimated eccentricities (O45)
  take a bent plate's offset only where it is farther out (nearer: none,
  as a flat plate).
- **The bend in bending.** A row of the joint checks as every bend
  ([above](#the-bend-in-bending-2026-11-19); the decision C12):
  the plugins' `joint-check-bends`, unchanged — the strict check, no
  contact relief (this is not decided). For an end whose member lies
  along the bend line (its leg twisted about its axis — the usual case
  here) the force across the bend is small and the bend works mostly in
  shear along it and in its own plane; the flat on the flange has no bolts
  of its own onto the flange: the lever of the force across the bend to
  that flat's farthest edge (said, *on the safe side*). Measured below.
- **Never forced**, deterministic, followed as every plate: the bend and
  the flap's outline are automatic values of the record (`own_plane`,
  `bend`), a radius given by hand kept. Weighed from the developed area,
  drawn in the 3D view, close-up, sheets and IFC as J2b's bent plates (the
  bend's angle any).

## The bent end's turn and the end running back to its bend (L3b)

(**Decision (2026-11-20)**, L3's question 5 and its follow-ups. Built 2026-11-20,
in active development, not approved yet. The code: `layout_run` (step 2b's
quarter turns), `joint_layout` (`turned_end`, `own_geometry`'s `back`),
switches `LayoutSettings::bend_facing` and `LayoutSettings::bend_back`, on
by default, both with `small_bends`. No format change.)

- **Which way round the flat end lies.** A member whose ends need rolls a
  few degrees apart lies flat at one end; turned half a turn more it still
  lies flat there (its outstanding leg the other way), and an equal-leg
  angle a quarter turn more too (its other leg on the flange — mirrored
  about the heel). At the other end the turn decides whether the
  outstanding leg points away from the flange (a plate bent by as much
  takes it) or towards it (it would stand on the plate). The half turn was
  already tried for such ends (step 2b, kept for a member only where more
  of its ends are planned laid out and its joints lay out no fewer). Looked
  into on the real towers: the two ends' flanges lie within the few degrees
  of each other but on opposite sides of the member, so whichever turn
  faces the bent end's leg the right way faces the flat end's the wrong way
  (it then needs the flange's other face), and half turned about half of
  them (on a sample of the towers) then lie with their axis more than a
  plate's thickness out (step 4's limit: the leg's far edge lowest from the
  bend) — why most such ends stay left. **Built:** for an equal-leg angle
  the half turn did not help, the
  quarter turn that faces its bent end's leg away from the flange (worked
  out from the geometry, `turned_end`: the leg lying flatter there, how far
  off, which way its outstanding leg points on either of the flange's
  faces) is tried in one more planning pass and kept as the half turn is.
  A turn chosen from the geometry alone, without planning (the half turn
  or the other leg wherever it predicts more ends flat or bent), was
  measured and left out: fewer ends laid out (the predicted bent end still
  failing the axis limit and the flat end lost).
- **An end running back towards its bend.** Bent away from the flange,
  the flap rises from the bend line; an end whose member runs back down
  towards that line going away from the joint was refused (its steel would
  cross the line). It now takes the plate bent away too where its steel
  keeps clear of the bend — the curved part and half the gap beyond it, as
  every L3 bend — **wherever it lies over the flange**, to half the gap past
  the flange's toe (or heel); beyond, no flange or flat plate lies under it,
  and its steel may pass the plane of the flat plate's face there (*an
  assumption of the tool*; the clash check checks every solid after
  writing). Its bolts their edge distance beyond the curved part, its axis
  within one plate thickness of where a flat plate puts it — L3's limits,
  unchanged. Bent towards the flange (the other way) was tried already;
  it fails on the axis limit (the member lowered 5–20 mm, more than the
  plate's thickness) for nearly all of these ends. The flap on the joint's
  side of the bend line with the flat plate beyond it is **not built**: the
  flat plate would no longer cover the work point and the other ends on
  it, the flap standing over them.
- **Unchanged:** the bend check (C12, the plugins' strict check), the 20°
  bound (`BEND_SMALL_MAX`), the edge distance from a bend as from a free
  edge, the 2° and 5° tolerances; the tilted ends on an inner face running
  towards the other leg are not laid out (J2b's bent plate is not for
  tilted ends).

## Ends moved to bolt directly; one bolt through the leg looked into (L5)

(**Decision (2026-11-20)**, on the picture of the plate bent by a few degrees:
"you could move the 2 diagonal a bit forward maybe to have one bolt on the
main leg without them touching each other. The second bolt needs the plate
anyway but maybe shorter." Built 2026-11-20, in active development, not
approved yet. The code: `joint_layout` (`land_moved`, `narrow`, the guard
in `plan_joint_ctx`), the switch `LayoutSettings::direct_moved`, on by
default. **No format change**: a move is the end's `shift`.)

**One bolt through the leg, the rest on a shorter plate — looked into, not
built.** A gusset plate lies between the member and the flange. A bolt of
the member through the plate *and the leg* must lie on the flange as every
bolt bolted directly does (its nut behind the flange clear of the angle's
other leg and root, its edge distance from the toe); a bolt through the
member and the plate only must lie past the flange's toe by its nut and
the gap, its nut behind the plate where the flange is not (the rule of
[plates](#onto-the-flange-or-onto-a-plate)). Between the two, the member's
bolts must therefore lie apart *across the flange* by at least the edge
distance, the nut's corner radius and the gap: for 16 mm bolts and the
default minimums 24 + 13.9 + 10 ≈ 48 mm, for 20 mm bolts about 57 mm. One
gauge line at the default pitch of three diameters (48 and 60 mm) crosses
the flange by the pitch times the sine of the member's angle to it: enough
only for a member nearly square to the flange. Measured on every
thirteenth private real tower (six): of 6 626 member ends lying flat that
go onto a plate, 63 % have **one bolt** (nothing to split); the placement
fits for 248 ends (3.7 %) within a move of 60 mm, 128 of them without a
move, all within 26° of square to the flange (nine in ten within 14°)
and nine in ten with 20 mm bolts.
To write it, the format would have to say which bolts of an end also pass
through the member under the plate (a new field, structure file version
24), and the joint details, the clash check, the joint checks and the bill
of materials follow it — not built for so few ends (an open question). Found looking into it: a flat plate the layout lays on a leg
running through the joint is held to that leg by no bolt of its own; the
joint checks say the plate's holding *not checked* (as for any plate the
leg does not bolt onto); a bolt through the plate and the leg would hold
it (since L6, [below](#a-flat-plates-own-bolts-onto-the-member-running-through-l5o),
two provisional bolts of its own).

**Built: an end moved to bolt directly.** On a face that goes onto a plate
(some end's bolts do not land on the flange where the search placed it),
each end whose bolts do not land is placed again:

1. pulled back further, else
2. moved sideways by the least whole millimetre — "a bit forward" along
   what it bolts onto, away from the other ends — up to **the plate's
   thickness** (the thickest leg of the face's ends, as the plate would
   be),

until every bolt lands on the flange as for any end bolted directly
(clear of the heel's leg and root by the nut, the edge distance from the
toe, on the steel of what it bolts onto past where that starts by the end
distance), clear of the other ends of the face as they lie and of the
joint's fixed steel (the search's own rule, `cut_need`). Where every end of
the face then lands, **the face is bolted directly: no plate**. Otherwise
the face goes onto its plate as before. Moving only some ends of a face
off its plate (the others staying on it) was measured and left out: more
ends laid out, but fewer joints whole and more plates than moving whole
faces.

*The limit, on the safe side relative to the plate it replaces*: on the
plate, the end lies a plate's thickness out of the flange — an
eccentricity of the member's force out of the flange's plane that is
**not** in the analysis (as every gusset's offset: [above](#onto-the-flange-or-onto-a-plate),
O45 D). Moved by at most that thickness, its force passes the work point
by no more than the plate put it out, and **the move is in the analysis**:
it is the end's `shift`, a rigid end offset at level 4 ([Eccentric member
ends](structures-fe.md#eccentric-member-ends-rigid-end-offsets)), and at
level 3 with *Estimated eccentricities* on (O45: a laid-out shift read as
laid out). At level 3 without that option the move is, like every shift,
not in the analysis — **NOT ON THE SAFE SIDE** there (its moment is
missing, so the member's usage can be too low; turn *Estimated
eccentricities* on), as said for the shift ([above](#moved-sideways-the-shift)). Measured on every thirteenth
real tower: the new moves 1–8 mm (median 3); the extra elastic stress at
the far toe of the angle from N·e, over the axial stress, e·A/W, median
0.37, at most 0.92 — of the order of the plate's own offset's, which is
left out. Up to the shift limit (30 mm) instead: about a fifth fewer
plates and 1.5 points more joints whole, but moves of median 15 mm and
e·A/W median 1.9, at most 4.8 — **not** chosen (an open question,
with the usage it costs).

*The guard — the clear rule*: each joint is planned with and without the
moves; the plan with them is kept only where it lays out **more ends, or
as many on fewer plates**; else the plan without (no move). Deterministic
(both plans are). With the moves' search a millimetre at a time (every 5 mm
since L32), a run
takes about a quarter more time (measured below).

Each move is said with the end in the window's notes ("D2: moved 3 mm
sideways to bolt directly onto L1 (no plate): an eccentricity, its shift —
at most the plate's thickness").

## Holding bolts, plates on built-up members and the clashes after writing (L6)

(**Decision (2026-11-20)**, on L5's questions: "Go ahead with it" — next L5o,
then J6, then a look into the clashes after writing, L5m. Built
2026-11-20, in active development, not approved yet. The code:
`joint_layout` (`hold_flat`, `plate_holds`, `HoldRoom`; the switches
`LayoutSettings::hold_plates` and `built_up_plates`, on by default) and
`joints` (`PlateSeat::on_given`, `PartAngle::r`). **No format change**.)

### A flat plate's own bolts onto the member running through (L5o)

A gusset plate the layout lays on the flange of a member that runs on
through the joint is bolted to its members, but nothing of the joint's legs
bolts onto it: how the plate passes their forces into the member under it
was not given, and the joint checks said its holding *not checked* (NOT ON
THE SAFE SIDE, said). Such a plate now gets **its own provisional bolts
onto that member** (`[plate.leg_bolts]`), as the bent plate's flat has
them (J2b):

- **How many**: two; more where one member on the plate has more bolts —
  the most of one member's. *The program's starting value, not a code's*:
  there are no forces when the layout runs; the joint checks then check
  the plate's holding bolts under the forces of each case (the resultant of
  the members' forces on the plate with its moment about the bolts, shared
  elastically; [joint groups](joint-groups.md)) and the member's bearing
  under them. Where more do not fit, fewer, not fewer than two, said in the
  plan's notes.
- **Where**: one gauge line along the member, the default minimum spacing
  apart; each bolt **within the flange** by the rules of every bolt bolted
  directly (clear of the angle's other leg and root by the nut's corner
  radius, the edge distance from the toe; past the member's cut by the end
  distance where it ends at the joint); **inside the plate's planned
  outline** by the plate's edge and end distances, the larger all round
  (*on the safe side*: the plate drawn round them stays as planned); the
  default minimum spacing from every hole through the flange and every
  bolt on the plate (*on the safe side*: the joint checks' rule is only
  that holes do not overlap); its head clear of the members' legs on that
  face and of the fixed steel over it by half the gap, its nut clear of
  what lies behind the flange; on the flat plate's side of a plate bent or
  welded from it, its thickness and bend beside the seam. The places
  nearest the work point first, the gauge line in the middle of the band
  first, whole steps of 2 mm from the work point (the same places at a
  joint turned or mirrored, so that a joint laid out once per kind matches
  one laid out on its own).
- **Not given**: on a plate stopping short of the work point (its outline,
  drawn round its members' legs and cut short of what it runs into, would
  change with them; measured: members then left after writing — since L9
  given where that outline grown round them still fits, below), on a
  built-up member (`[plate.leg_bolts]` names one angle's leg; not read for
  a built-up member yet), and where two do not fit — the plate laid out
  without them, its holding still *not checked*, said.
- **The guard**: the run's guard on L1 (a joint laid out with fewer ends
  after writing than its plan without L1's b and c — now also without L5o
  and J6 — is planned again without them) keeps them only where they cost
  no end.

### Plates on a built-up member (J6)

An end onto a built-up member (two angles back to back or in a star, four
in a cross) was already **seated on the angle of it facing the end**
(2026-11-11) and bolted to it where its bolts land on that angle's flange.
Where they did not, no plate was laid out: a plate at a built-up leg was
drawn through the work point (where a plate lies enters its checks, so it
was not moved), and the ends were left for a hand detail — about 8 600 ends
on the private real towers, the largest single cause after the clashes.

Now, where the member's **angles are known** (the section's parts), the
face goes **onto a plate on the angle facing its ends**, as on a single
angle: the plate names that member (`on`), and the joint details seat a
plate whose member is given on the angle of a built-up member facing its
members (its flange under the plate that angle's). A plate added by hand
without naming its member stays through the work point, as before.

- **Kept clear of the member's other angles**: the plan's plate check sees
  the built-up member's own steel in the plate's slab (the angle it lies on
  is under its face, or beyond its heel's cut). A plate **between the
  angles**, where the packing lies, was not laid out here (by hand, said);
  since L15 it is for the ends whose leg lies across the gap
  ([below](#a-plate-between-a-built-up-members-angles-l15)), as thick as
  the gap.
- **The guard — the clear rule**: each joint with a built-up member whose
  angles are known is planned with and without it; the plan with it is kept
  only where it lays out **more ends, or as many on fewer plates**.
- **On the safe side, as for direct bolting onto a built-up member**: the
  ends bolt into one angle of the member; the force reaches the others
  through the member's stitch bolts and packing, as the member's design
  assumes (the analysis and the member check take the built-up section
  whole, as before).
- **Found and fixed**: a built-up member's angles had no root radius for
  the bolts landing on them — a nut could sit on the fillet. They now keep
  the section's root radius (on the safe side: fewer ends land directly on
  built-up members than before).

### The clashes after writing, broken down (L5m)

What the after-writing clash check finds (the steps before cannot see it:
the plan's own check uses the outlines as planned, the run checks them as
drawn) was counted on the private real towers by the pair of parts and
what each part's member is in the plan: laid out, left for a hand detail,
or left as it is (in line, running on as one part, not a single angle, the
partner of a member bolting onto it). No change was clearly safe to make
from it alone; the counts and the proposals are in the measured section
below. One was tried and left out: the steel of a member not laid out that
sits on a member laid out, moved with it in the plan — no change on the
sample (the clashes are not of that kind).

## An end seated where its member is drawn; the measuring traced (L7)

(**Decision (2026-11-20)**, on L6's questions: the clashes after writing next,
the order "not a fixed decision"; trace the difference of the measured
columns; fix the bent plate's bolts drawn off its flat. Built 2026-11-20,
in active development, not approved yet. The code: `joints`
(`member_seat`, `nest`, `SEAT_PASSES`) and `joint_kinds`
(`map_hold_legs`). **No format change**.)

### An end seated on a member that is itself seated (the joint details)

A member end lapped onto an angle is drawn with its leg on the face of that
angle's leg (its *seat*, 2026-11-05). The face was taken where the angle
would lie **on its work line**. But the angle is often drawn off its work
line itself: seated on a third member, shifted, or moved by the layout so
that its gauge line passes through the work point. The end then floated off
the angle by that much, in the drawings and in every check that reads
them, while the automatic layout planned the end, its plate or a plate's
own bolts on the angle where it is drawn.

An example (invented): a redundant R bolts onto a diagonal D, and D onto a
leg L. D is seated on L's face, 28 mm off its work line across the faces.
R was drawn on D's face as if D lay on its work line — 28 mm off D, its leg
through steel or in the air; a plate the layout laid on D for R's
neighbour was planned on D as drawn, and the clash check after writing
found the plate in R.

Now each end is seated on the angle **where that angle is drawn**: the
angle's own offset (its seat, shift and drawing offset) taken across the
face the end lies on (only across: along the face nothing changes), nested
ends in the angle as drawn too. The ends are worked out again with the
offsets of the pass before until no member some end bolts onto moves
(a chain of members each seated on the next needs one pass per link; at
most four, `SEAT_PASSES` — the program's bound, not a standard's). Two
ends bolting onto each other do not follow each other (they would chase).

*On the safe side*: the drawings, the clash check and the joint checks
see each end where it lies on what it bolts onto; before, clashes could be
missed or found where there were none. It changes the details of any file
with such ends, not only laid-out ones (files at level 3 and 4).

### A plate's own bolts named on the right leg at a joint like another

The layout lays out a joint once per kind and maps the plan onto the
joints like it (J4). A flat plate's own bolts name the leg of the member
they bolt into (`long` or `short`, L5o). Under a mirror, an angle's leg
along its section's y can be the matched member's leg along its z: the name
was copied, and the bolts were drawn on the other leg, off the plate. Now
the name is the leg the map carries the representative's leg onto.

### The measured columns traced (L6's question 6)

L5's measured "after" column laid out 32 652 joints whole with 61 800
plates; L6 measured the same code at 32 376 joints and 65 240 plates. The
code did not change between them. The cause is how the sweep ran: the
bundled code plugin (the default member check's bolt minimums: end, edge
and spacing distances) is found beside the program or above the current
folder. L5's later runs started in a folder where that plugin had been
built (for its design-case bend check), its earlier ones and L6's did
not: L5's "after" column used the code's minimums, its "before" column
and L6's the structure's default minimums. **A difference of the
measuring, not a regression and not a merge effect.** On the same
footing, L5's ends moved to bolt directly gave +218 joints laid out whole
(not +494) and 1.0 % fewer plates (not 6.2 %). The program as shipped
always finds the bundled plugin; from L7 on the measurements run with it.

### The bent plate's own bolts off its flat (L6's question 7)

Traced on the private towers: in most cases the member the bent plate's
flat lies on is **not laid out at that joint** (left for a hand detail, or
left as it is), and the run had **named what it bolts onto** in its
planning copy (an end bolting onto nothing named gets the member running
through the joint, L1 d's choices too). The plan sees that member seated on
the member named; the file does not get the name (the member is not laid
out), so it is drawn where the details work it out — elsewhere, up to tens
of millimetres. The flat was planned where the member was seen, its own
bolts are drawn on the member where it is: off the flat. The joint is then
taken back after writing (as before: no wrong part is written).

Tried and left out: writing the name for such members (those something the
plan writes lies on or bolts onto). The flats' bolts then land (on six
towers: 17 → 12 ends left for it), but those members' own assumed bolts
are then counted as placed by the layout (*given*: the decision of
2026-11-19 on what is given), and the joints not fitting as given rise
(34 → 102 on the six towers) for no more ends laid out. The fix proposed:
plan such a member where the file will draw it (the planning copy without
the run's names for the members it does not lay out) — in the roadmap.

### What is left after writing, and in which order

The order decided 2026-11-20 (plates into steel left as it is, members
left as they are no longer fitting, heads and nuts against plates) was a
starting point. Measured, the first cause of all three groups is the same:
ends drawn off the member they bolt onto (the seat above). Fixed first,
it removes about a third of the plates into steel and of the nuts against
plates; the members left as they are no longer fitting barely change
(their cause is another: a member left bolting onto one the plan cuts
back). The rest is counted in the measured section and proposed in the
roadmap.

## A joint planned where its members are drawn; the partners' bolts kept (L8)

(L7's proposals 3 to 6 in the order L7 recommended: built
on its own, reported. Built 2026-11-21, in active development, not
approved yet. The code: `layout_run` (`LayoutSettings::as_drawn`,
`AS_DRAWN_PASSES`) and `joint_layout` (`LayoutSettings::partner_bolts`,
`partner_misfit`, `PARTNER_LEFT`). **No format change**.)

### A member named but not laid out, planned where it is drawn (L7's proposal 3)

The run names what an end bolts onto in its planning copy where nothing
names it (the member running through the joint, and L1 d's choices), so
that the end's leg and turn are those on that member. It writes the name
only for an end it lays out. An end it does not lay out (left for a hand
detail, or left as it is) is then drawn without the name — where the
joint details work it out, often tens of millimetres away from where the
plan saw it. Whatever the plan laid on that member — a plate, the ends
bolting onto it, a bent plate's flat with its own bolts — was planned on
it where it no longer is, and the clash check after writing took those
ends back (L6's question 7: the bent flats' bolts outside the flat; also
plates and steel planned clear of a member drawn elsewhere).

Now, after the clash rounds, each joint with such an end is **planned
once more with the names of those ends taken out** of the planning copy —
the member where the file will draw it — and written again. It is kept
only where the joint then lays out more ends, or as many on no more
plates, and every member it laid out or left for a hand detail is still
one of those (no member it left for a hand detail now left as it is,
unsaid); else the names go back and the joint is planned as before. The
name stays where the end has its face given by hand (given for the member
named). At most two such passes (`AS_DRAWN_PASSES`, the program's bound;
the second rarely finds one more joint). Only the joints whose names
changed are worked out again; the others keep their plans of the pass
before (measured: the same layouts as planning every joint again, a
little quicker). Each joint so planned is said in the run's notes.

An example (invented): a redundant R bolts onto nothing named; the run
names the diagonal D running through, so R would lie seated on D. R is
left for a hand detail (too short for its bolts). A plate for the other
ends was planned clear of R where it lay on D; the file draws R on its
work line, 20 mm off, through the plate: after writing the plate's ends
were taken back. Planned again with R where the file draws it, the plate
keeps clear of it and the ends are laid out.

*On the safe side*: the plan sees the steel where the drawings and the
checks will see it; nothing is written that the checks after writing
would not pass (they run as before).

### The bolts of a member left as it is kept on the end it bolts onto (L7's proposal 4)

Of two members bolting onto each other the plan keeps one as the host,
its own end left as it is (the mutual-host guard, 2026-11-19), and lays
the other out onto it. The host's own bolts still go onto the member laid
out. The plan moved that member — its gauge line through the work point,
a shift — and cut it back, without asking whether the host's bolts would
still lie on its flange; after writing they often did not (off its
flange mostly), and the member laid out was taken back.

Now such an end keeps those bolts: a cut and move is taken only where
every hole of the member left as it is lies within the end's flange (the
joint checks' rule), past the end's cut by that bolt's end distance (the
code's, else the structure's default minimum: **assumed** where no code
gives one), and the end's own bolts the default minimum spacing from them
(also assumed). Where no cut within the longest pull-back and no move
within the shift limit does, the end is left for a hand detail in the
plan, said ("a bolt of a member left as it is that bolts onto it would not
stay on it…"), its place not kept free (as an end taken back after
writing) — before, it was laid out and then taken back. A member left by
the run's own rounds is not asked (its hand detail places its bolts, as
after writing). Measured on the 78 private towers: the ends taken back
after writing for it fall by nine tenths, about as many ends are laid out
(a dozen more) on fewer plates, a few dozen fewer joints whole; one joint
(repeated on seven towers of one type) now does not fit as given, said by
the joint checks — a member nested in the partner there carries its bolts
onto the end now left. Tried and left out: planning such a joint again
without the rule and keeping the plan with more ends — it laid out fewer
after writing.

*On the safe side*: the host's bolts stay on steel with their end
distance; the distances are the assumed defaults where no code gives
them, and the joint checks check them as they do every bolt.

### The bolts already there, found wherever the structure lies (found measuring)

The plan keeps an end clear of the bolts of the joint's members it does
not lay out lying on the same face. Those bolts were placed with the
joint's position added once more: they were missed unless the face passed
near the structure's origin (on real towers, almost never). Fixed: the
plan keeps clear of them as intended (*on the safe side*; the clash check
after writing saw them before too). Small on the towers measured.

### Heads and nuts against plates (L7's proposal 5) — tried, not kept

Keeping a member left for a hand detail clear, as high as an end's
outstanding leg reaches and behind the face where its nuts lie (as the
fixed steel is), changed nothing on six towers: not kept. Traced: the
heads and nuts against plates after writing are nearly all (on the 78
private towers, 1 751 of 1 754 ends) the **end's own** bolts against
another plate laid out at the same joint, not a hand member's (where the
plan misses them is the next thing to trace: the plan sees the ends and
plates of one plane against those of the planes before it). In the
roadmap.

### Plates into pieces running on as one part (L7's proposal 6) — traced, not fixed

Traced on one tower: the plate lies on a member onto whose face the run
of two pieces (one part through the joint) is also lapped; the plate's
outline, worked out round its bolts and the work point after writing,
reaches over the run, and runs into both pieces by the run's leg
thickness. The plan's check of the plate against the fixed steel uses its
planned outline. No change was clearly safe to make in the time: in the
roadmap (the plate's planned outline against the run, or the outline cut
short of it after writing as a plate stopping short is).

L5o on plates stopping short: not reached.

## A plate read in its own plane, plates planned as written, short plates held (L9)

(L8's questions 4, 5 and 6 in L8's order, then the run made faster; built on its own, reported. Built 2026-11-21, in active
development, not approved yet. The code: `joints` (`plate_seats`,
`bolts_near_edge`, the seat passes), `joint_layout`
(`LayoutSettings::reach_clear`, `LayoutSettings::short_holds`,
`short_round_holds`, `poly_need`), `layout_run` (the clashes after
writing) and `ohl_sections::Section::elastic_properties`. **No format
change**.)

### A plate's plane read from its whole outline (L8's question 4)

L8 traced the heads and nuts against plates after writing to an end's own
bolts. Traced further: nearly all of them lie against the end's **own**
plate, its bolts lying along the plate instead of through it. The run
writes a plate's outline (round its bolts, cut at the heel) to a tenth of
a millimetre; the joint details read the plate's plane back from it — from
its **first three corners**. Where the outline runs straight there (often:
its first corners on a cut), those three lie in a line, or nearly: the
plane came out far off. The end on the plate then took its other leg as
the one bolted (the one lying most nearly in that plane), and its bolts lay
along the plate. On the 78 private towers' written files, 12 345 of
56 513 plates' outlines (22 %) were so read more than 2° off, 4 615 more
than 45°.

Now a plate's plane is that of **all its corners** (Newell's method — the
clash check, the drawings and the plate checks already took it so), and a
plate's bolts are measured from its edges in that plane too. Every file
with plates whose outline is given is read so: also files laid out before,
and plates drawn by hand. *On the safe side*: the plate and the ends on it
drawn where they are; the plan was not wrong here — the file read back was.

What is left of the heads and nuts against plates (L9 Q1 in the roadmap):
mostly an end's own nut running 1 to 4 mm into its own plate where two
ends on one plate lie up to a few degrees off each other (each within the decided 2° of the flange it bolts onto) — the plate drawn in the plane of
the first end's bolts —, and a few ends on the plate's other face.

### An end on a plate on a member drawn off its line (found with L8's question 5)

The joint details seat each end where the member it bolts onto is drawn
(L7), passing over the joint again while some member moves. Whether to
pass again asked only whether some end bolts onto the moved member
directly. An end on a **plate** lying on that member was not asked: where
nothing else bolted onto the member, the plate and the ends on it were
drawn as if the member lay on its work line — off it by its seat and move
(found: a plate on a member seated on a plate, 31 mm off it, through the
run beside it). Now the member a plate lies on counts as well. *On the
safe side* (as L7): the drawings and checks see the steel where it lies.

An example (invented): D1 lapped on the leg's flange (seated across it);
D2 on a plate lying on D1, nothing bolted on D1 directly. Before, the plate
lay where D1 would lie on its work line — tens of millimetres into the leg;
now on D1's face.

### A welded plate's flat plate planned as written (L8's question 5)

An end no roll lays flat goes onto a plate in its own plane welded (or
bent) to a flat plate on the flange (step 4). The flat plate's outline,
worked out after writing, covers the seams and the flange under them and
under the work point, and the bolts of the ends flat on it. The plan never
checked that outline against the fixed steel — only the outline round the
flat ends' bolts, and not at all where no end lies flat on it. Where a run
(two pieces as one part, a leg) lay on the same face, the flat plate ran
into it by the run's leg thickness: the largest kind of plate clash left
after writing (L7's proposal 6).

Now the plan checks the flat plate **with its outline as the run will
write it** (`LayoutSettings::reach_clear`, on): round the work point, the
seams and the flange under them, kept to the seams' sides, cut at the heel
— against the fixed steel and what the planes before laid out, in its
thickness, as a flat plate's. Where it runs into something it **stops
short of the work point** — the seams and the flange under them only, and
the flat ends' legs from the flange's toe — and is cut straight short of
what it still runs into (each seam and each flat end's bolts with their
distances kept; at most `CUT_TRIES` cuts), kept where it then still lies
on the flange over half a square of its width. Else the ends in their own
planes are left for a hand detail in the plan, said ("that plate would run
into …"); the ends flat on it keep their plate, checked before. Of the two
ways L8 asked about — planned as written, or cut short as a short plate is
— both are used, in that order: the plate as written where it fits, cut
short only where it does not (the measurements below).

And after writing, a flat plate with nothing bolted on it belonged to no
member: a clash of it was nobody's, and stayed written. Now it is its
welded plates' members' (they are taken back for it, as for any clash).
**Before, such clashes were written unsaid — NOT ON THE SAFE SIDE before
L9** (a plate that does not fit was shown as fitting); fixed.

*On the safe side*: the plan sees the plate as written; what the checks
after writing would take back is not planned. Conservative: a plate cut
short may leave a member for a hand detail that a plate shaped by hand
would carry.

### A plate stopping short of the work point held by its own bolts (L5o, L6's question 2)

Since L5o a flat plate on a member running on through the joint has its
own provisional bolts onto that member (`[plate.leg_bolts]`), so that how
it is held is checked; not on a plate stopping short of the work point,
whose outline the bolts would change. Now (`LayoutSettings::short_holds`,
on) such a plate gets them too where its outline, **grown round them as
the joint details draw it** — its ends' short outline, each holding bolt
with the largest end or edge distance its plane's ends keep, and, cut
straight, the code's for the member it lies on (in the plate's thickness)
—, the flange under all of it as far along as those reach, cut at the heel
and by its straight cuts, still runs into nothing and keeps every holding
bolt that far from its edge; else none, said (as before). *An assumption,
on the safe side for the fit*: the plate as large as the largest of those
distances asks.

### Faster, the same results

The run took about 45 s per tower after L8 (median, six towers). Profiled
(the system's sampler on one tower): about half the time planning the
joints (most of it the least cut keeping an end clear of a footprint —
three polygon clips each, with a new list each, for every footprint and
every place tried), a third drawing the joints in detail after each round
(of which a tenth working out every section's plastic moduli, which the
joint details never read), and some looking up a joint's connections in
the file text. Made faster without changing a number:

- the least cut: a footprint wholly on one side of a clipping line is kept
  as it is, or is gone, as the clip would give it — clipped only where the
  line crosses it (and the clip's list made at its size once);
- the sections of the model the joint details build: their plastic moduli
  not worked out there (`Section::elastic_properties`: every other
  property the same, by the same arithmetic);
- a connection with more than two fields is not empty, without looking up
  its joint.

The written towers before and after were compared byte for byte on all 78
towers: the same. The time per tower (six private towers, back to back)
went from 45 s (L8) to 42.5 s with L9's other changes and to 33 s with
these (the median; the largest 50 → 45 → 34.5 s): below.

### Faster again, the same results (L35, 2026-11-28)

(Built 2026-11-28, in active development, not approved yet. The code:
`ohl_structure_link::memo`, `layout_run` (`plans_of`, `take_out_all`),
`connection_edits` (`remove_plates`). **No format change, no setting but the
tool's `--threads`.**)

The method is unchanged; only work done more than once is done once. A run
lays the tower out several times (each weighing of turns lays it out again),
and most joints are then planned with exactly what they were planned with
before. Three things follow from the plan of a joint being **a function of
what it is given only** (the joint in detail, the settings, the context of
the pass, the code's edge distances it asks for):

- a plan given exactly the same is the same plan, so within one run it is
  kept and given again. "Exactly" is checked, not assumed: every value is
  compared again with what was kept (every digit of every number), and the
  edge distances the plan asked the code for are asked again and compared;
- the plans of a pass can be worked out on several cores at once and are the
  same on any core; the pass itself — which joint takes which plan, in which
  order — stays as it was;
- nothing is kept beyond the run, so a plan never outlives a change of the
  tower, the libraries or the plugin.

Taking the layout of an earlier run out of the file is done in one pass
instead of plate by plate; each removal only takes values and emptied
connections out, so the file is the same in any order.

*No assumption, nothing rounded:* the written files of eight real towers, as
imported and laid out before, are the same byte for byte before and after,
and a test lays an invented body out with nothing kept, on one thread and on
four, and compares the files
([what was measured](../development/performance.md#automatic-joint-layout-the-runs-repeated-work-kept-several-cores-the-old-layout-taken-out-in-one-pass-2026-11-28)).

## Members on either side of a leg's flange; bolts that join nothing; a plate in its flange's plane (L10)

(**Decision (2026-11-21):** L9's questions answered "Keep what's built and
move forward"; the photographs sent of real towers — horizontals bolted
on the outer face of the leg's flange, the diagonal on its inner face,
meeting at one point without a plate —; the picture sent of two bolts
at a laid-out joint joining nothing. Built 2026-11-21, in active
development, not approved yet. The code: `other_face` and `layout_run`
(`other_faces`; the switches `LayoutSettings::other_face`, `face_pattern`,
`nothing_joined`, on by default), `joint_layout` (`BOLTS_JOIN_NOTHING`),
`joints` (`plate`) and `clash`. **No format change**.)

### Members on either side of a leg's flange (suggested)

Until L10 an end kept the face of the flange its member's roll gave it
(Orient angles puts a face's bracing on the outer faces of the legs); the
layout turned a member half a turn only where an end of it could not be
laid out at all on the face it had (above, *Half a turn*). Now, where two
or more ends lie on **one face of a leg's (or chord's) flange** and go
onto a plate there, or one of them is left for want of room beside
another, the run tries some of them on the flange's **other face** —
half a turn of its member, its outstanding leg to the other side, the same
leg bolted —, all such tries of the tower at once:

- **Which ends**: of a face's ends (single angles flat on the flange,
  their face not given by hand, their member not a leg or chord, not one
  part with another, its roll not given by hand, not turned already in
  this run), with `face_pattern` (on) **those following the photographs'
  pattern** — the diagonals from the outer face onto the inner one (all of
  them, while one end at least stays), a horizontal from the inner face
  onto the outer one —; else one end, the later class first (of two
  members in one clash the later class gives way), the narrower leg, the
  id.
- **The guard** (the decided weighing rule): a member is kept turned only
  where its joints then lay out **more ends, or as many on fewer plates**,
  and none of them fewer; planned once more with only those kept, until
  each still helps (at most three plans). A half turn moves every end of
  the member, so the guard weighs all its joints.
- **What the end must keep** on the other face is what every end on a
  face keeps (the search's own rules): on the inner face clear of the
  angle's other leg and its root (by half the gap), its bolts on the
  flange at least the angle's thickness, root radius and the nut's corner
  radius from the heel and the edge distance from the toe (the code's,
  else the structure's default minimums — assumed), clear of the bolts
  and nuts of the ends on the other face.

*The offset, and why it is not written as a shift.* On the other face the
end's leg lies the flange's thickness and its own (t_F + t_m) from where
it lay — **across the flange, out of the face**, along its bolts. The
connection's `shift` is a move *in* the face (across the member towards
what it bolts onto, [Moved sideways](#moved-sideways-the-shift)), which
the analysis takes as a rigid end offset; written there, the member would
be drawn and analysed that far beside its place in the face, where it is
not. The move across the flange is a **seat**, as every end's on a face:
the analysis takes the members' axes through the work point and leaves
out every seat across a flange — the outer face's as the inner's, and a
gusset plate's thickness (O45 D) —, **NOT ON THE SAFE SIDE in that sense,
for every end, before as now** (the seat's moment is missing, so a
member's usage can be too low; planned, roadmap O45 D: the seat offsets as
rigid end offsets — meanwhile the codes' curves for angles bolted by one
leg cover the usual framing eccentricity, not more). Measured from the work point across the
flange, an end on the **inner** face lies **nearer** than on the outer
one: the angle's centroid (on the work line) lies inside its heel by c
(about 0.28 of an equal angle's leg), and the end's leg then lies at
c − t_F − t_m/2 instead of c + t_m/2 — nearer whenever t_F ≤ 2c, which
holds for every rolled angle —, and nearer still than on the plate it
saves (a plate's thickness farther out). L5 limited a move in the face to
the plate's thickness, so that its force passes the work point by no more
than the plate would have put it out. The same rule here: the half turn
is **applied only where every end of the member so moved lies no farther
from the work point across the flange than it lies now** (on its plate, or
on the flange) — then less is left out of the analysis than before. The
other way, an end from the inner face onto the outer one (t_F + t_m
farther out), is **only proposed** in the run's notes, with the bending
stress that offset would add at the member's far fibre over its axial
stress (e·A/W, from its outline), not applied.

Measured on the private towers: on every thirteenth (six), the step alone: ends laid
out 9 519 → 9 541, joints whole the same (2 615), plates 5 085 → 5 109,
a run again identical 6/6. With all of L10, the time per tower (six
towers, back to back, twice, load 2 to 3) median 33 → 35 s, the largest
34.5 → 38 s (the step plans the tower once or twice more). The
plan's guard holds joint by joint (tried: weighing the member's joints
together, the same result); the plates written grow where a joint then
lays out more ends (an end that was left now on a bent plate, say), and
where the clash check after writing puts an end bolted directly in the
plan onto a plate. The photographs' pattern against the later class first:
the same ends, 8 more plates — no gain measured; kept (the decided
pattern, no end lost). On the 78 towers, alone: ends 128 092 → 128 237, joints
whole 36 130 → 36 102, plates 69 295 → 69 320, joints not fitting as
given 53 → 51, a run again identical 78/78; 1 586 ends turned onto the
other face (1 385 onto the inner one), 166 proposed the other way. Small:
on most faces going onto a plate the ends lie too close for either face
alone (the bolts and nuts of the other face in the way), and where the
plan saves a plate the clash check after writing takes some of it back
(to trace next).

### Bolts drawn that join nothing (from a picture)

An end left as it is that bolts onto nothing at the joint — of two pieces
in line not confirmed one part, the splice there not given — is drawn
with its bolts where it has them: given at the end, else its member's
design data (often a splice's, on both legs). They join nothing: no
member's or plate's steel under them. The layout counted such a joint as
laid out whole when its other ends were laid out (the picture sent: two
bolts standing on a leg joined to nothing, a plate beside them that could
not get its own holding bolts for their holes). Now (`nothing_joined`, on)
such a joint is **not whole**: that member by hand, said with why ("its
bolts join nothing — its 4 bolt(s) (its member's design data, 2 on each
leg) are drawn at this joint, but it bolts onto nothing here; by hand:
what it bolts onto or its splice given, or the pieces in line confirmed
one part"). Its bolts are **not** moved onto the layout's plate as the
plate's holding bolts: they are the end's own (in the member's design
data, for a splice's two shear planes, say), checked as such — using them
as the plate's would change what they are and what is checked (an open question). Confirming the pieces one part (J9) or giving the splice
removes them. Since 2026-11-22 (L14), where a plate of the layout lies on that
member's own flange, its end is bolted onto the plate and its bolts are the
plate's holding bolts ([below](#the-base-members-end-bolts-as-the-gussets-holding-bolts-l14)). On the safe side (a joint said not whole that the drawing
showed whole).

Measured: before, on the 78 private towers 1 289 such ends (3 217 bolts) lay in joints
counted whole (of 13 473 such ends at 9 558 laid-out joints); after, none in a
joint counted whole (on six towers the joints whole 2 615 → 2 533 for it,
nothing else changed; most such ends — nine in ten — already lay in joints
with a hand detail).

### A plate in its flange's plane; an end's own head and nut touching its own plate (L9's question 6)

L9 left about 790 heads and nuts against plates after writing, nearly all
an end's own nut 1–4 mm into its own plate where two ends on one plate lie
a few degrees off each other (each within the decided 2°). Traced (a
private measuring hook, removed): a plate the layout leaves to the joint
details to draw round its bolts lay in the plane of **its first member's
leg** — up to 2° off the flange it lies on; a second member 1–2° the other
way then lay into the plate by up to 4 mm over its bolts (the members are
seated on the flange at the work point, and a plate's thickness out along
their own leg's normal), and its nut, a grip's length behind its leg, with
it. Measured first, on six towers: the plate drawn in its flange's plane
alone made it worse (every end a little off the flange then had its nut
in the plate); with an end's own head and nut on its own plate touching
it, both together laid out the most.

- **The plate in its flange's plane** (the joint details; every file): a
  plate not given an outline, on a single angle's flange, all of whose
  members lie within the flatness allowed (`FLAT_OFF`, 2°) of that flange,
  is drawn in the flange's plane — its face against the flange's face its
  members lie over, their face a plate's thickness out. Otherwise (a member
  more than 2° off: a hand-made plate, perhaps bent) as before, in its first
  member's plane. The layout writes such a plate's outline so, and reads it
  back in that plane.
- **An end's own head and nut on its own plate** (the clash check): where
  the end's leg lies within 2° of the plate (its bolts' axis within 2° of
  the plate's normal), its head and nut lie on the plate's faces — they
  touch, as on a flange; checked as clashing only beyond that. This is the decided 2° rule (a leg within 2° of its face is drawn and checked as
  flat on it, the bolts pulling it flat — **an assumption**, the smaller
  the nearer the safe side): drawn, such a leg lies up to its 2° off the
  plate, so its nut a few millimetres into it.

Measured: on six towers (with the steps above), the heads and nuts
against plates after writing (ends taken back or left as they were)
58 → 17 with the touching alone, → 5 with the plate in its flange's plane
as well; the joints whole
2 533 → 2 565 → 2 578, ends 9 541 → 9 622 → 9 694, plates 5 109 → 5 131
→ 5 180 (more ends kept on their plates); the plane alone (tried first)
2 531 → 2 187 joints whole — not kept alone. On the 78 towers (all of
L10): nuts into plates after writing 776 → 20 ends, heads 19 → 5, and
taken back for them 47 → 27 and 31 → 21; members left after the clash
rounds 10 619 → 9 438.

### Plates into steel after writing traced (L9's question 7)

Traced (a private measuring hook, removed; two private towers, every
clash of a plate the run made with a member's steel over all the run's
rounds, about 2 900 pairs): seven in ten are against members left for a
hand detail at that joint (said with that member, no end taken back for
it: J2's rule), three in ten against members left as they are, a few
against ends laid out. Of those that take ends back, two in three are
**plates into a piece running on as one part through the joint** — a bent
plate's flat (the most), its flap in the member's own plane, a flat plate
—, mostly at crossings where the other pieces lie 20° to 45° off the
continuous piece's flange (no roll lays them flat) and the joint ends as a
hand detail anyway; then plates into the member the plate's end bolts onto
at its other leg, and others. A plate's own bolts outside its outline:
counted (below), not traced further. **Not fixed**: no kind was clearly
safe to change without the plan seeing that plate as written against that
piece (as L9 did for the welded plates' flat plates) — the next step
(an open question).

### The tests L8 could not write (L9's question 8)

Built from invented joints: the bolts already there kept clear of far from
the structure's origin (an end pulled back further past a lapped leg's
bolts, the same with the whole tower a kilometre away; before L8 they were
missed there); a plate stopping short of the work point (a channel beside
it) given its own holding bolts with `short_holds`, none without. **Not
built**: an end keeping its partner's bolts — on every invented joint
tried (a horizontal in two pieces and a redundant, of narrow and wide
angles, one or two bolts, gauges given) the end goes onto a plate past the
other member's toe, its cut then always past the partner's bolts (left
for L11).

### Both faces of one plate (a second picture): traced, left

Asked of a joint on a real tower: whether two diagonals could lie
on the two faces of one plate, bolted on different sides, instead of a flat
plate and a bent one. On the same tower laid out as the measurements run
(Orient angles, the pieces in line confirmed one part), that joint lays out
both diagonals bolted directly onto the horizontal's flange, no plate; the
picture's state came from other rolls. Ends on both faces of one plate (the
plate standing beyond the flange's heel, an end on its back face, bolts
taking both plies and the plate where they share holes) are a new kind of
plate for the planner, the clash check and the joint checks: **not built**
(left for L11; built with L11 below).

## Solve the clashes, an end moved to pass the flange on a plate, both faces of one plate, a leg turned against its joints (L11)

(**Decision (2026-11-21)**, from four pictures of a real tower: a leg splice
whose bracing "need a horizontal shift and a pull back as well as a plate,
then one plate for each plane of the main legs and everything bolted to
the plates"; two diagonals that "could be on the same plate just bolted on
different sides"; leg pieces "rotated along their axis 5° out of what
would be needed for the joints"; and Joint details' list of problems,
"this huge list that's a bit unreadable and where buttons don't seem to do
much". Built 2026-11-21, in active development, not approved yet. The
code: `solve` and `joint_fixes` (moved from the application), `both_faces`,
`leg_roll`, `joint_layout` (`shift_past_toe`, the switches
`LayoutSettings::plate_shift` and `both_faces`, on by default), `joints`
(`PlateSeat::back`), `layout_run` (`LayoutRun::leg_rolls`); the
application's `solve_window` and `joint_panel`. **No format change**.)

### Solve the clashes: one solution of a joint, weighed

A joint's problems were offered one by one, each with the fixes that
worked on a copy (2026-11-08). Now they are listed grouped and closed, and
one window works out the joint's best **whole** solution on copies of the
structure, in this order:

1. the layout of the joint alone (as Lay out joints, values given by hand
   kept), then with the values given by hand replaced;
2. where the layout proposes pieces in line one part or a leg splice place
   at the joint (J9, J7 — never written by a run), the same with those
   confirmed (**marked** in the solution's effects);
3. on the best so far, the fixes of the problems left
   (the joint fixes: the other face, a turn, a gauge or end
   distance, nesting the other way, lapping), one at a time, each kept only
   where the joint has fewer problems after it (at most 24 tries a round,
   four rounds: the program's bounds).

(Between 1 and 2, where the layout leaves something, the same with an end
moved sideways to pass the flange on a plate — below.)

**Weighed** by the clashes at the joint, then its other problems, then the
members left for a hand detail (fewer is better); the first of equal ones.
**Refused**, whatever its counts: a way that pulls back a leg or a member
running on through the joint (one part, or a piece in line with another
there — the example sent of a main leg's "steel stops at 17 mm" at a
splice), turns a leg, changes a member's section or moves its ends, or
leaves more clashes and problems at the other joints of the members
meeting there (a member turned turns at its other end too). The fixes no
longer pull back such members either. Where nothing is better: said, with
each way's counts and what blocks the layout.

### An end moved sideways to pass the flange on a plate

An end going onto a plate must have its bolts past the flange's edge by
their nut and the gap (on the plate, beyond the flange); where that needed
more than the longest pull-back, the end was left for a hand detail. Now
it is moved sideways — the least whole millimetre within the shift limit —
until its bolts pass within the pull-back, clear of the plane's other ends
as they lie and of the fixed steel, keeping a partner's bolts (L8): the decision "horizontal shift and a pull back as well as a plate". The move is
the end's `shift`, an eccentricity the analysis takes as every shift
(level 4, and level 3 with the estimated eccentricities; where only bars
meet the joint the member's own check takes the moment; a cable's left out,
**NOT ON THE SAFE SIDE**, as before: a cable cannot bend, so the moment
is missing and the members there can carry more than shown — check
them by hand). Kept at a joint only where its plan
lays out more ends, or as many on fewer plates (planned with and without).
**Off in a run of Lay out joints, tried per joint by Solve the clashes**:
measured on six private towers it laid out fewer ends at 11 joints and
more at 8 (an end moved sideways takes room its neighbours then miss after
writing), so it is not better in a run; for one joint, where the outcome is
weighed after writing, it is tried as a way of its own.

### One plate per plane; both faces of one plate

**One plate per plane**: two flat plates of a plan on flanges in one plane
(normals within 2°, 1 mm apart at most) of members one part through the
joint (a chord whose pieces are named apart) are one plate, its ends
shared, as thick as the thicker.

**Both faces of one plate**: an end the plan puts on a plate in its own
plane (bent or welded, step 4) whose leg lies flat (within the decided 2°)
in a flange's plane on the flange's **inner** side and leaves the joint
over the heel goes onto the **back** of the flat plate on that flange's
outer face — past the heel the flange is not there, the plate's back is
free. Its cut: its steel clear of the heel's line by the gap over its leg's
whole width on either side of its gauge line (**on the safe side**: the
leg lies on one side only), its bolts by their nut (the drawn nut's corner
radius) and the gap; at most the longest pull-back and its half length less
its bolts. The flat plate is then no longer cut at the heel; the own-plane
plate, and the flat it was bent from or welded to where nothing else is on
it, go. The run's clash check after writing takes back an end that still
runs into something; and **the run's guard** (`PlanCtx::no_l11`, as L1's):
a joint these steps changed that lays out fewer ends after writing than its
plan without them is planned again without them.

**Drawn there** (the joint details, every file): a plate on a leg's flange
with members on both sides of that flange — some with their own side
(where their bolts' heads are) out of the angle, some into it — has the
latter on its back: seated on the flange's inner face, then out by the
flange's thickness, their leg against the plate's back. Before L11 such a
member, given by hand, was drawn the flange's thickness and the plate's off
the plate, its bolts' grip as if it touched (a drawing that the clash check
could not see; on the safe side now: the member lies where it bolts). A
plate whose members are all on the inner side is still a plate on the inner
face, as before. Its plane and the side it is drawn through its thickness
are those of the members on its front.

### A leg turned against its joints

From the joints themselves: an angle bracing end can lie flat on a leg's
flange only when its axis lies in that flange's plane (its leg bolted
contains its axis). For each end bolting onto a leg piece (directly, onto
a plate on it, or — at a joint where pieces in line are turned alike —
onto the leg there), the plane through the leg's axis and the end's axis
is the plane a flange should lie in; the turn of the leg about its axis
that lays its nearer flange in that plane is that end's estimate
(`flat_roll` of the leg against the plane). An end whose plane lies more
than 15° from both flanges (a plan or hip member arriving between them)
says nothing (the program's value). A piece is **flagged** where at least
two members' ends say a turn, all the same way, within 4° of each other
(twice the decided 2°: two ends each flat within 2° agree), and their
middle is more than 2°; the turn proposed is the middle. The pieces in line
with it turned alike (their axes within 2°) are named with it and turned
alike in the proposal (one leg). The tower's faces through the neighbouring
legs — what Orient angles turns a leg to — are said beside it as a hint,
never flagged alone (**Decision:** "this doesn't mean much when we can clearly
see on the joint itself").

**Never applied silently**: the run lists them (`LayoutRun::leg_rolls`,
Lay out joints' preview); Solve the clashes works the joint's solution out
again with the leg turned and offers it ticked off, its counts beside it.

## The joints grouped by what comes in and how it lies (L12)

(**Decision (2026-11-21):** "grouping the joints based on how they are laid out
and what kind of members come in to better understand them and then try to
see if we would need to apply per group methods or have it working
differently based on the incoming parts to the joints … The goal is to lay
the joints so that it works most of the time." Built 2026-11-21, in active
development, not approved yet. The code: `joint_classes` (the description
and the group of a joint, a pure function), `leg_roll::piece_rolls`
(L11's leg turn read for any host piece), `layout_run` (the chord turns,
`LayoutSettings::chord_turns`, **off by default**); the application's
Joint details shows a joint's group. **No format change**.)

### A joint described

From the joint's details alone (never from names):

- **The host** — what the other ends bolt onto: of the members with a
  profile, the class first (legs, then bracing and crossing diagonals,
  then redundants: the order the layout ranks what an end bolts onto),
  then the largest steel area as drawn, then the larger leg; with the piece
  in line with it within 10° (its run), where there is one.
- **What runs through** along the host: its two pieces one part; two
  pieces of one section not one part; a splice given; the section changing
  without a splice; nothing (the host ends here).
- **Where it lies**: the body, an arm or the top (L1's order).
- **Every other end**: its class; a plan or hip member (level, in no steep
  face of the tower); single angle or built up, its size against the
  host's; its angle to the host; its bolts; and **how it lies against the
  host's two flanges** — how far its axis runs out of each flange's plane
  (an angle's legs, a built-up member's angles along the same two axes):
  within 2° *in* the plane (the decided 2° rule: it can lie flat there),
  within 16° *near* (a sloping face against a chord's flange: a triangular
  arm's faces lie about 15° off its chords' flanges), else *out* (a plan
  member at a leg, a member between two faces); and how far its leg
  bolted lies off that flange (its roll). The 10°, 16° and the class order
  are the program's values, not a standard's.

### The groups, and how they were chosen

A joint's group has three parts: **what the ends bolt onto** (a leg running
on, a leg splice, a leg ending here, a built-up leg, a chord running on
through a joint of an arm or the top, a member running on through a joint
of the body, a crossing of two members running on, nothing running
through, a built-up member, no host), **what comes in** (redundants only;
bracing; with a plan member; nothing) and **how the incoming ends lie**
(all in a flange's plane; some a few degrees out; some out of plane; none
to measure). Its name reads so: "leg running on · bracing · all in a
flange's plane".

Chosen on the 78 private real towers (kept privately), each joint
measured as imported and after Orient angles, with what the layout did at
each end and why an end was left. The first grouping took the place in the
tower and what runs through, then the incoming members' classes and
counts and the flanges they use. The place explained less than expected:
one kind of host lays out whole from 0 % to 98 % of its joints depending on
how the ends lie. **The plane of the incoming ends against the host's
flanges divides the joints best**, in every place and in both states:

| how the incoming ends lie | joints after Orient angles | laid out whole after Orient angles | as imported: joints | as imported: whole |
|---|---|---|---|---|
| all in a flange's plane | 41 745 | 80 % | 22 033 | 65 % |
| some a few degrees out (2° to 16°) | 6 623 | 13 % | 23 243 | 16 % |
| some out of plane (over 16°) | 10 918 | 5 % | 14 010 | 3 % |
| none to measure | 5 474 | 12 % | 5 474 | 6 % |

So the plane is a part of the group's name; the number of ends and the
flanges used are not (they matter within a group as **room**: of the
chords' joints with a plan member, all in plane, those with two ends are
91 % whole, with four 59 %, with six or more 16 %). 89 groups occur; the
30 largest hold 88 % of the joints:

| group | joints | share | the same joints whole as imported | whole after Orient angles | ends laid out after Orient | of the ends left by hand | main reasons left |
|---|---|---|---|---|---|---|---|
| chord running on (arm, top) · with plan members · all in a flange's plane | 8 333 | 12.9 % | 34 % | 70 % | 84 % | 8.3 % | roll set at its other end, a plate into steel, clashes after writing |
| member running on (body) · redundants · all in a flange's plane | 7 038 | 10.9 % | 62 % | 98 % | 98 % | 0.4 % | clashes after writing |
| chord running on (arm, top) · bracing · all in a flange's plane | 4 407 | 6.8 % | 75 % | 87 % | 93 % | 1.4 % | a neighbour left as it is, clashes |
| built-up member · redundants · all in a flange's plane | 3 656 | 5.6 % | 46 % | 47 % | 57 % | 6.3 % | its leg on the built-up member's other flange, built-up host |
| leg running on · redundants · all in a flange's plane | 3 262 | 5.0 % | 14 % | 98 % | 98 % | 0.3 % | pull-back |
| chord running on (arm, top) · redundants · all in a flange's plane | 2 937 | 4.5 % | 43 % | 97 % | 97 % | 0.2 % | — |
| built-up leg · redundants · all in a flange's plane | 2 736 | 4.2 % | 4 % | 97 % | 98 % | 0.4 % | — |
| leg running on · bracing · all in a flange's plane | 2 641 | 4.1 % | 52 % | 96 % | 98 % | 0.5 % | pull-back |
| member running on (body) · with plan members · all in a flange's plane | 2 594 | 4.0 % | 24 % | 83 % | 90 % | 1.1 % | bolts joining nothing |
| built-up member · redundants · some a few degrees out | 2 192 | 3.4 % | 15 % | 11 % | 29 % | 2.5 % | out of plane, a plate into steel |
| member running on (body) · with plan members · some a few degrees out | 1 281 | 2.0 % | 16 % | 20 % | 50 % | 3.3 % | out of plane, roll set at its other end |
| nothing runs through · bracing · some out of plane | 1 280 | 2.0 % | 0 % | 0 % | 41 % | 9.4 % | roll set at its other end, bolts joining nothing, too short |
| member running on (body) · with plan members · some out of plane | 1 244 | 1.9 % | 0 % | 0 % | 40 % | 5.8 % | out of plane, roll set at its other end |
| crossing · nothing · none to measure | 1 210 | 1.9 % | 23 % | 51 % | 94 % | 0.2 % | — |
| chord running on (arm, top) · with plan members · some out of plane | 1 182 | 1.8 % | 4 % | 1 % | 52 % | 5.5 % | roll set at its other end |
| built-up member · with plan members · some out of plane | 1 163 | 1.8 % | 3 % | 7 % | 25 % | 6.0 % | out of plane |
| leg running on · with plan members · some out of plane | 970 | 1.5 % | 0 % | 0 % | 71 % | 3.6 % | roll set at its other end (the plan and hip members) |
| nothing runs through · with plan members · all in a flange's plane | 948 | 1.5 % | 12 % | 21 % | 65 % | 2.0 % | bolts joining nothing |
| chord running on (arm, top) · with plan members · some a few degrees out | 877 | 1.4 % | 11 % | 11 % | 50 % | 3.4 % | roll set at its other end, out of plane |
| built-up leg · with plan members · some out of plane | 869 | 1.3 % | 0 % | 0 % | 50 % | 5.5 % | roll set at its other end, built-up host |
| nothing runs through · with plan members · some out of plane | 847 | 1.3 % | 8 % | 22 % | 53 % | 3.5 % | roll set at its other end, out of plane |
| chord running on (arm, top) · bracing · some a few degrees out | 747 | 1.2 % | 29 % | 14 % | 45 % | 1.7 % | roll set at its other end, inner face over the heel |
| built-up member · nothing · none to measure | 742 | 1.1 % | 4 % | 2 % | 33 % | 0.7 % | out of plane |
| chord running on (arm, top) · bracing · some out of plane | 712 | 1.1 % | 18 % | 24 % | 53 % | 2.5 % | roll set at its other end, clashes |
| chord running on (arm, top) · nothing · none to measure | 603 | 0.9 % | 0 % | 0 % | 0 % | 0 % | (nothing to lay out) |
| built-up leg · bracing · all in a flange's plane | 560 | 0.9 % | 13 % | 72 % | 83 % | 0.7 % | pull-back, built-up host |
| built-up member · bracing · none to measure | 489 | 0.8 % | 4 % | 4 % | 49 % | 0.3 % | out of plane |
| built-up member · bracing · all in a flange's plane | 424 | 0.7 % | 39 % | 40 % | 38 % | 1.1 % | built-up host |
| leg splice · with plan members · some out of plane | 416 | 0.6 % | 0 % | 0 % | 47 % | 2.5 % | roll set at its other end, a plate into steel, a neighbour left as it is |
| built-up member · bracing · some out of plane | 406 | 0.6 % | 1 % | 0 % | 29 % | 0.2 % | roll set at its other end, out of plane |

(*Roll set at its other end*: its bolted leg lies off the flange and no one
roll of its member lays both its ends flat, and the welded or bent plate in
its own plane does not fit; *out of plane*: its axis runs out of the face
of the flange it would lie on.)

### What leaves an end for a hand detail

Of the 43 909 ends left for a hand detail after Orient angles, by cause
(each end counted once, in this order):

| cause | ends | share |
|---|---|---|
| F. a leg splice (its cover in the way) | 1 122 | 2.6 % |
| D. its bolts join nothing (pieces in line not one part; at a joint where nothing runs through, the base member's own bolts) | 2 985 | 6.8 % |
| A. its axis more than 2° out of the host's flanges' planes | 19 013 | 43.3 % |
| B. its axis in a flange's plane, its leg bolted not flat there (its roll set at its other end, or its leg lying on the host's other flange) | 8 449 | 19.2 % |
| C. a built-up host (no plate on its angle yet: J6's rest) | 4 415 | 10.1 % |
| E. room: a plate into steel, a clash after writing, the pull-back, too short, a neighbour left as it is | 7 806 | 17.8 % |
| other | 119 | 0.3 % |

**Six in ten are geometric (A and B)**, in every place: the end does not
lie in the plane of the flange it would bolt onto, or its member's roll is
set by its other end. Of the ends out of plane by more than 2° (each
counted whatever its cause): from 2° to 5° 41 % are left (of 12 039 ends),
from 5° to 20° 82 % (of 7 355), from 20° to 45° 62 % (of 13 785). The plan and hip members are the
largest single family: with a plan member at the joint, 57 % of the ends
left (with plan members in 35 % of the joints).

### Per group, or general?

What the groups with most ends left need, measured:

- **Plan and hip members** (the groups "· with plan members · some out of
  plane", 30 % of the ends left): a level member arrives between a leg's
  or a chord's flanges, 30° to 45° out of each. Where a face's horizontal
  ends at the joint its outstanding leg is level (Orient angles turns a
  face member's other leg out of the tower), so the plan member could lie
  flat on it, or on a level plate across both horizontals (a plan gusset,
  the picture sent of a bent plate at a corner where the horizontals'
  flanges are not level). Today a plan member's host is a member running
  through, else the leg — never a member ending there except in the
  run's search of other members for an end left (L1 d). **General**: an
  end's host chosen by the plane of its axis — the flange of a member at
  the joint, running through or not, in whose plane it lies — before the
  biggest member. Not built (it changes what an end bolts onto everywhere;
  measured first).
- **Built-up hosts** (built-up members and legs, 19 % + 9 % of the ends
  left): an end whose axis lies in the plane of one of the built-up
  member's flanges, its leg bolted parallel to the other (its roll from
  its other end): seated on the flange its leg is parallel to, it is "out
  of the face" by up to 90° (1 547 such ends) — the joint details' seat on
  a built-up member is chosen by the end's leg, not by the plane its axis
  lies in; and no plate is yet laid on a built-up member's angle (J6's
  rest). **General**: the seat chosen by the plane of the axis (as for a
  single angle's flange already), then J6's plates.
- **Nothing runs through** (arm tips, K-braces' apexes, peaks; 18 % of the
  ends left, 16 % whole): the base member's own bolts join nothing (it
  bolts onto nothing), so such a joint cannot be whole; 565 joints (456
  where nothing runs through, 109 where a leg ends) are left only for that.
  **Per group**: the base member's end bolted onto the gusset the others
  bolt onto (its bolts the gusset's holding bolts) — L10's question 5, a
  format decision.
- **Chords a few degrees out** (chord or body member running on, "· some
  a few degrees out"): the chord's flanges lie 2° to 5° off the planes its
  joints' ends lie in (Orient angles turns a chord to the faces through its
  neighbouring chords; its joints' ends say otherwise). **Per group**: the
  chord turned to what its joints say — L11's leg turn read for a chord
  (below, a setting, off).
- **Room** (E, 18 %, mostly "chord running on · with plan members · all in
  a flange's plane"): crowding — four or more ends on two flanges; the
  general steps (both faces of a flange, one plate per plane, shifts) are
  where it is won.

**Recommendation: general rules driven by the incoming ends, not methods
per place.** The same three causes (an end out of its host's flange plane,
its roll set at its other end, room) leave ends in every place; what
differs between groups is how often. Two causes are specific to a group
and worth a step of their own: the base member where nothing runs through
(a format decision) and the chords whose joints say they are turned (built
as a setting, off).

### A chord turned against its joints (a setting, off by default)

L11's leg turn ([above](#a-leg-turned-against-its-joints)) read for the
host's pieces running on through a joint that are not legs
(`joint_classes::chord_pieces`; `piece_rolls`): an arm's chord, a body's
horizontal or diagonal running on. With `LayoutSettings::chord_turns` the
run (`layout_run::chord_turned`) works in rounds: the chords flagged on its
result so far — the pieces in line turned alike taken together as one
chord, their flagged pieces' turns all one way within 4°, turned by their
middle — all turned (as Orient angles turns a chord, before the members'
own turns) and the run made again; each chord kept where its joints lay
out more ends, or as many on fewer plates, none fewer at any of them
(planned again with only those until each still helps); the next round
from that result (at most four), until no chord flagged there helps — so
that a run again on the result mostly finds nothing more to turn (not
always, below). The turns kept
are written as the chords' rolls (the file's rolls, not in the layout
record's `rolled`: a later run keeps them) and said in the notes. **Off by
default**: a chord's roll is Orient angles' (as a leg's), still to be
decided. The analysis takes the turned roll as it takes any roll.

Measured on the 78 private real towers (after Orient angles, with the
bundled plugin), L11 → with the setting on: joints laid out whole 35 656 →
35 884 (230 gained, 2 lost), ends 130 097 → 130 943, plates 67 532 →
67 798; joint by joint 858 better (more ends, or as many on fewer plates)
and 60 worse; 1 760 members' rolls differ on 71 towers (the chords turned
and the bracing turned after them). The gains lie in the groups "· some a
few degrees out": member running on (body) · with plan members 258 → 319
whole, chord · with plan members 93 → 151, chord · bracing 107 → 148. The
time: four to five runs of the layout per tower, median 41 → 164 s, the
largest 67 → 327 s (all 78 towers, five at a time). Turning every flagged
chord without weighing gained more joints whole (+633) but made 1 396
joints worse (216 no longer whole); keeping each chord's turn where its
joints were better in that comparison (worked out after the runs, not in
a run) gave +342 whole and 138 worse. A run again on its result (six towers, every 13th): the same text on five; on the sixth the run again turns some chords back (their bracing, turned after them, says another turn — up to 9°): not stable there, **a run again not always identical with the setting on** (with it off, as before: 78/78). The time on those six towers, back to back: median 39 → 161 s, the largest 40 → 245 s.

**L11's leg turns measured** (its question 6, the turns it proposes after
Orient angles, applied before the run without weighing): 114 leg pieces
on 22 towers (mostly leg extensions Orient angles finds no faces for),
joints whole +54 (58 gained, 4 lost), ends +145, plates −28, 101 joints
better and 14 worse — the group "leg running on · redundants · some a few
degrees out" 3 → 60 whole of 70.

## An end's host chosen by the plane its axis lies in (L13)

(**Decision (2026-11-21)**, on L12's finding: "the goal is to lay the joints so
that it works most of the time"; L12's recommendation, general rules driven
by the incoming ends. Built 2026-11-22, in active development, not approved
yet. The code: `joint_layout::hosts_to_name_by` (`named_hosts`,
`host_ending_in_plane`), `layout_run` (the turns and the as-drawn pass),
`LayoutSettings::plane_hosts`, **on by default**. **No format change**.)

### The rule

An end bolts flat onto a flange only where its axis lies in that flange's
plane (its leg bolted contains its axis). L12 found that an end's axis
lying out of its host's flanges' planes leaves more ends for a hand detail
than any other cause (43 %), and that many of them lie in the plane of a
flange of **another member at the joint** — most often one **ending**
there: a plan or hip member at a leg, whose face horizontal ends at the leg
with its outstanding leg level (Orient angles turns a face member's other
leg out of the tower); two members of one face meeting where nothing runs
through. Today's choice ([above](#which-member-an-end-bolts-onto)) looks
only at the members running through the joint, then the joint's leg.

Now, for an end whose today's choice lies **more than 10°** out of its
flanges' planes (or that has none), and that no member running through
holds in a flange's plane: a single angle **ending** at the joint in a
flange's plane of which the end's axis lies (within the decided 2°) is
named what it bolts onto, before today's choice, where

- it is not one part with a member there, not running through, not in line
  with the end, and does not bolt onto the end;
- it is of a class at least the end's (leg, bracing, redundant) and as wide
  where of its class, the id deciding between equals — so two ends are never
  named onto each other, and a horizontal is never named onto the plan
  diagonal arriving on it;
- of several, the one the end's leg already lies flat on first (no turn:
  its member's other end keeps its own), then the class, the wider, the id;
- the end is not in line with a member at the joint (the plan leaves such
  an end as it is), and is not itself what another end is named onto by
  this rule (no chains of such names: measured, renaming both lost more
  joints than it gained);
- where nothing runs through the joint (an arm's tip, a K-brace's apex),
  only a plan or hip member (level within 5°) is so named: the base of
  such a joint waits for the decision on its own bolts (L12's
  question 3), and the face members named there made more joints worse
  than better (measured, below).

The 10° (`PLANE_HOST_OFF`) is the program's value, measured (below): an end
within 10° of today's choice's flange keeps it — a bent plate by a few
degrees lays many of those out.

### Weighed, never forced

- **The turn.** The end's member is turned to lie flat on its new host as
  any member (one roll for the whole member, J3). Where no one roll lays
  every end of it flat with the new host, the name is taken back (today's
  choice there): it never costs the member's other ends their turn.
- **Joint by joint, after writing** (the run's as-drawn pass, L8): every
  joint with such a name is planned once more without it — the end where
  the file draws it, its member turned as it would be without the name —
  and written; the joint keeps today's choice where that lays out as many
  ends or more on no more plates (a tie goes to today's choice), else the
  name and its turn are put back.
- A plate on the new host is laid out as on any member's flange (its
  `on`); a level plate across two horizontals (or a bent one where their
  outstanding legs are not level) is **not built**: each end goes onto its
  own host's flange or a plate there.

What an end bolts onto is what its restraint is worked out from (the
code's stiffness rule, as before): the analysis takes the new host as it
takes any member an end is laid out onto.

An end laid out onto a member that **ends** at the joint (this rule's
names, and L1 d's before them) brings its force into that member near its
end; that member's own end bolts (a member not a leg) then carry it too.
Until L14 the joint checks checked them for that member's own force only
(NOT ON THE SAFE SIDE, said: the forces brought in were missing, so
those bolts' usage was too low). **Since 2026-11-22 (L14) the bolt groups
follow the force through** ([joint groups](joint-groups.md#the-force-through-a-members-own-end-bolts-l14)):
that member's end bolts carry its force and those of the ends laid onto it
(each along its line, with their moment about the bolts' centroid, shared
elastically; each bolt the larger of that and its own force alone), in the
group of what it bolts onto, a plate's holding bolts, a weld of a welded
plate and a group of its own end bolts (its bearing). Since the decision of 2026-11-22 on L14's question 2 also that member's own steel at
those bolts (its net section, its block shear) and, onto a plate, the
plate's own checks under them, under the larger of its own force and the
resultant (before: its own force only, NOT ON THE SAFE SIDE as the steel's
usage was too low; what remains is said there, with its reason).

### Measured (L13's first step, 2026-11-22)

On the 78 private tower files after Orient angles, with the bundled code
plugin found, L12's settings (the pieces in line and the leg splice places
confirmed). "L12" is the main build before:

| | L12 | with the plane's host |
|---|---|---|
| joints laid out whole | 35 656 (55.1 %) | 35 692 (55.1 %) |
| member ends laid out / candidates | 130 097 / 183 476 | 130 444 / 184 468 |
| plates written | 67 532 | 67 894 |
| members left after the clash rounds | 9 485 | 10 127 |
| joints that do not fit, as given / as assumed | 48 / 11 552 | 48 / 11 552 |
| a run again identical | 78 of 78 | 78 of 78 |

Joint by joint: **390 better** (more ends, or as many on fewer plates, or
newly whole) and **41 worse** (40 joints newly whole, 4 no longer). 5 830
ends were named so before the take-backs; of the ends so named, 596 are laid
out that were left before, 15 left that were laid out. The gains lie where
plan and hip members come in: "nothing runs through · with plan members"
(all three planes: 161 joints better, 3 worse, ends 3 962 → 4 138), "chord
running on · with plan members · all in a flange's plane" (whole 5 864 →
5 893), "leg running on · with plan members · some out of plane" (whole 4 →
12), "member running on (body) · with plan members · some out of plane" (37
better, 7 worse); the worse mostly "chord running on · with plan members ·
some out of plane" (8 better, 18 worse: a plan member's other end, turned
for its new host). More ends are candidates (a plan member named onto a
horizontal is planned, where before it was left as it is): 992 more.

**Tried and left out** (each measured on all 78 towers): the ends 5° to 10°
out of today's choice's flange named too (250 joints worse, 137 better: a
bent plate lays many of them out); chains of such names (an end named onto
one itself renamed: 90 joints worse, 16 better where the end was laid out
before); the face members where nothing runs through (123 joints worse, 34
better).

### An end on a built-up member seated by the plane its axis lies in

(L13's second step, the decision on L12's question 2; built
2026-11-22, in active development, not approved yet. The code: the joint
details' leg bolted, `joints::leg_along_y`. **Every file**: the joint
details read it so; no format change.)

An end's **leg bolted** (where its design data does not say the long or
short leg of an unequal angle) is the one lying flat on the member it bolts
onto. Two things are new:

- **Onto a built-up member** whose angles' flanges' planes hold the end's
  axis in one of them (within the decided 2°): the leg lying in that plane —
  the seat chosen by the plane the axis lies in, as the layout's turn
  already chooses its flange. Before, the leg most nearly parallel to
  either flange was taken.
- **Bolting onto nothing named** (no `onto`, none worked out): the member
  the layout plans it onto (the one running through the joint, as today's
  rule names it) is what its leg is chosen against. Before, its long leg was
  taken whatever it lay on, so wherever the run's name for such an end was
  taken back (the as-drawn pass, L8) the layout measured it against the
  flange its other leg happened to lie parallel to — L12's 1 547 ends on
  built-up members "out of the face" by 60° to 76°: their axis lay in the
  member's other flange's plane all along.

L12 also read the joint details giving a built-up member running on the
redundant arriving on it as what it bolts onto (worked out: the joint's
"leg" is its most nearly upright member where no leg meets). **Traced, not
built**: on the 78 private towers after Orient angles, with the pieces in
line confirmed one part (as the measurements lay out), no built-up member
running on has such an `onto` (of 31 109 such ends; on the traced joint its
two pieces are one part, `onto` its partner). Where the pieces are not yet
confirmed, the rule stands as before.

What this leaves: such an end now lies flat on the right flange — often
on the **inner face** of one of the member's back-to-back angles, where it
runs towards that angle's other leg ("turn it, or lay it out by hand"), or
in the gap between the two angles where the gusset belongs. **Built since
L15** ([below](#a-plate-between-a-built-up-members-angles-l15)): a plate
between a built-up member's angles, in the gap, onto which such ends bolt.

Measured on the same 78 towers, L13's first step → with this one: joints
laid out whole 35 692 → 35 940 (248 newly whole, none lost), member ends
laid out 130 444 → 130 779, plates 67 894 → 67 917; joint by joint **601
better and 301 worse**. The gains: "built-up member · redundants · all in a
flange's plane" whole 1 727 → 1 900 (235 better, 114 worse), "built-up
member · redundants · some a few degrees out" 28 better, none worse. The
worse: mostly where a plan member now lies flat on a built-up member's
flange and goes onto a plate there that runs into steel after writing
("built-up member · with plan members · some out of plane": 68 better, 96
worse) — the members left after the clash rounds 10 127 → 11 875, those
left at a built-up member 2 554 → 3 954: such ends now reach the built-up
member's own limits (J6's rest) instead of being measured out of the face.
The time per tower (six towers, back to back, twice, nothing else
running), L12 → L13 (both steps): median 38.4 → 37.8 s, the largest 40.3 →
40.1 s — the same.

### Leg and chord turns offered, never applied silently

(The decisions to L12's questions 4 and 5; built 2026-11-22, in
active development, not approved yet. The code: the application's
`layout_window` (the preview's ticks), `solve` (Solve the clashes); the
run's own chord turns, `LayoutSettings::chord_turns`, stay **off**. **No
format change**: a turn applied is the member's roll, as any.)

- **Lay out joints' preview** lists every leg piece (L11) and every chord
  piece running on (L12, `joint_classes::chord_pieces`) whose joints say it
  is turned ([above](#a-leg-turned-against-its-joints)), read from the
  joints asked as the file is, each with a **tick, off by default**. With
  turns ticked the preview is worked out on the file with them applied
  (each piece and the pieces in line with it turned alike, to a hundredth
  of a degree) and says the run **with and without** them — joints laid
  out whole, member ends laid out, plates (measured: the layout run both
  ways). Apply writes the turns with the layout, one undo step.
- **Solve the clashes** offers a chord piece at the joint as it offers a
  leg piece: the joint's solution worked out again with it turned, ticked
  off.

**Why Orient angles' chord turn and the joints disagree by a few degrees**
(L12's question 4, traced on the 78 private towers after Orient angles):
of the chord pieces flagged whose roll Orient angles set as a chord, **every
one** (839) is flagged by exactly half the difference of its two faces from
square — the turn that puts one flange in one face (Orient angles' rule
puts the angle's legs' bisector on the faces' bisector, each flange half the
difference off its face). The faces meet off square by a few degrees (half
the difference under 2.5° for 422 of them, 2.5° to 5° for 136, 5° to 10°
for 250, more for 31): the ends of **both** faces lie that far off their
flanges; the joints' estimate counts only the ends bolting onto the piece
(directly or onto a plate on it) — at a traced arm chord the ends of one
face, laid out, said −2.4° and −1.8°, while those of the other face, left
by hand, said nothing. Turning the chord lays that face's ends flat and
puts the other face's twice as far off. **Not a fault of Orient angles to
fix at no cost**: a tried rule (a flange in the face that alone has members
ending on the chord) changed 2 of the 839 pieces — the faces carry members
on both sides. The ends of such faces are for the bent plate (a few
degrees), or the chord's turn weighed per chord (the ticks above, or the
run's setting).

## The base member's end bolts as the gusset's holding bolts (L14)

(The decision of 2026-11-22 to L12's question 3, which also settles
L10's question 5; built 2026-11-22, in active development, not approved
yet. `LayoutSettings::base_holds`, on; the plate's `held_by`, **structure
file version 24**.)

Where nothing runs through a joint (an arm tip, a K-brace's apex, the
pieces of a horizontal in line not one part) the layout lays the other
ends onto a plate on the **base member's** flange, and that member's own
end bolts (given at the end, or its design data's) were drawn **joining
nothing** — the joint not whole, the member by hand ([L10](#bolts-drawn-that-join-nothing-from-a-picture);
565 joints on the private towers were left for this alone, L12). Now:

- **The rule.** A member left by hand only because its bolts join
  nothing, with a flat plate of the plan lying on its own flange (not one
  in its members' own plane, not bent from one, its outline not laid out),
  bolted by one leg: **its end is bolted onto that plate**, its bolts going
  onto the flange the plate lies on (the joint details' leg lying flat
  against what it bolts onto — unless its leg bolted is given as the other
  one), and the plate is written **held by it** (`held_by`). **Not where an
  end left as it is bolts onto that member directly**: its bolts would
  share the flange with that end's (measured on the 78 private towers
  without this condition: 19 more joints that do not fit as given — holes
  overlapping, bolts off the flange as the joint details read it — for as
  many joints whole; with it, 2: one tower's pair of joints). Where the plan
  gave the plate provisional bolts of its own onto that member (L5o, placed
  clear of what is there), **those** become the member's end bolts (one
  gauge line at an even pitch, the first at least one and a half diameters
  from where its steel stops; written as its bolts, gauge, pitch and end
  distance, provisional); else its own bolts as drawn. A plate whose own
  bolts cannot be so written keeps them, the member by hand as before.
- **Applied as a plan is written** — after it has been weighed against the
  others (L8's pass, L13's names, the tries), so the end it gains never
  decides between plans (measured: applied while planning, it chose plans
  with more plates for that end, 16 joints worse on six towers; applied at
  writing, none worse) — at every joint whose plan leaves such a member,
  also one planned again in the clash rounds.
- **The clash check** after writing tests that end like any other: its bolts'
  heads and nuts, its steel. Where they run into something it is put back
  as it was, by hand, said with what it runs into (its bolts as drawn, near
  the work point, often meet another member's steel there).
- **The joint checks**: the plate's holding bolts are that member's bolts on
  it, checked as a leg's ([joint groups](joint-groups.md#a-plates-holding-bolts)):
  the resultant of the other members' forces on the plate with its moment,
  each bolt's shear, its bearing on the plate, the member's bearing under
  them. The forces of ends laid onto that member are not followed through
  its bolts (it holds a plate; L14's first step leaves such a member out).
- **Drawn**: the member stays where it is (the plate lies on its flange, so
  it is not moved by the plate's thickness).

Measured on the 78 private tower files (L13 main → with it; the bundled
plugin, after Orient angles, L13's settings): bolts joining nothing 3 303 →
2 833 ends, 121 plates written held by their base member, joints laid out
whole 35 940 → 35 964 (24 newly whole, none lost), member ends laid out
130 779 → 130 902, plates 67 917 → 67 928, joint by joint 108 better and 11
worse, joints that do not fit as given 48 → 50, a run again identical 78 of
78; the members left after the clash rounds 11 875 → 12 260 (such ends put
back for a clash — their bolts as drawn, near the work point, run into
another member's steel — left by hand as before). Most such members lie at
joints with other ends left by hand, so few joints become whole for this
alone.

## A plate between a built-up member's angles (L15)

(L14's item 3, J6's rest; built on its own, reported. Built
2026-11-22, in active development, not approved yet.
`LayoutSettings::between_plates`, on; the plate's `between`, **structure
file version 25**.)

Since L13 an end on a built-up member lies with its leg in the plane of the
angles' flange its axis lies in. Where that plane is the backs of two angles
back to back (or heel to heel, in a star or a cross) and the end's
outstanding leg points out of one back, across the gap, the end belongs on
a plate **between the angles**, where the packing lies — the classical
detail. Until now the layout laid such an end on the back of an angle with
a plate as thick as its leg, which ran into the other angle across the gap
(on the private real towers 342 ends so, and 15 more for a plate in the
end's own plane).

- **Which ends** (`joints::between_corner`): onto a built-up member whose
  angles are known; its leg bolted lying flat (within the decided 2°) on
  the back of one of its angles — the back towards another angle of the
  member across a gap, that angle's steel wholly beyond the gap — and its
  outstanding leg pointing out of that back, across the gap (it then lies
  on the plate's far face, the plane of the other angle's back). Of several
  such angles (four in a cross) the one the end does not leave away from,
  then the one moving it least.
- **The plate**: on the back of the one angle, **as thick as the gap** —
  the section's own (on imported sections fitted to its properties, and
  then often thinner than the legs on the plate); laid out only where the
  gap is at least **half the thickest leg on it** (`BETWEEN_LEAST`, *the
  program's value, not a code's*; else the ends by hand, said). The joint
  checks check the plate as thick as it is: the bearing under every bolt,
  its edges, its own sections. A plane of its own, never shared with ends
  lying on that back otherwise. Never bolted directly in the gap.
- **Its ends clear of the other angle**: the end lies in the plane of the
  other angle's back, so the plan now sees the member's own steel across
  the gap as in its way (before, the member an end bolts onto was never
  among what is in its way) and pulls the end back past it — beyond the
  backs' toes, or past the heels where the end leaves that way (the gap is
  open there between two angles back to back). Its bolts pass the angle
  the plate lies on by their nuts and the gap, as on any plate.
- **Its own bolts** (L5o) onto the member, through the plate and the angle
  on each of its faces where one lies there: two back to back — through
  both angles, **two shear planes** in the joint checks (unless the file
  gives them); in a star the other angle lies beside, not across: one
  plane. They lie on the angle's back within its flange by the rules of
  every holding bolt; the plate may **grow along the member** in the gap
  round them (nothing else lies there), its outline grown round them —
  each bolt with its distances in it — checked clear; else none, said (its
  holding *not checked*, as before).
- **Weighed, never forced**: every joint where an end is so planned is
  planned without too; the plan without is taken where it lays out more
  ends, or as many on fewer plates. **On a tie the plate between is
  kept** — it lies in the member's own plane (concentric with it), its
  bolts through both angles, where the other lies on an angle's outer face
  (an approved order changed, measured below). After writing, the run's
  guard plans a joint again without them where it was laid out with fewer
  ends than its plan without them (`PlanCtx::no_between`, as L11's guard),
  before the guard that plans it as before L1.
- **Drawn** (every file): a plate `between` on a built-up member is seated
  on the back of the angle its members look across (the same rule), in the
  plane of that back — its members within 2° of it lie flat on it, as on a
  single angle's flange (L10) —, its members on its far face. A plate said
  `between` on a member that is no built-up member of angles is drawn as any
  plate on it, said.
- **The clash check** tests a plate between the angles against the member
  it lies between (before, a plate and the member it lies on were never
  tested): it must lie in the gap, touching both angles only.
- **On the safe side, as for direct bolting onto a built-up member**: the
  ends' forces reach the member through the plate and its holding bolts
  (checked); the member's angles take them as its design assumes (the
  built-up section whole, as before). The member's bearing under the
  holding bolts is checked on one angle's thickness with the whole force
  (two angles back to back share it: on the safe side).

**Found along the way**: an end naming nothing it bolts onto, on a built-up
member, was planned on the *outer* face of the angle the joint details seat
it on by that angle's *inner* face (the plan's face came from what the file
says, the angle from the seat): its plate planned in the gap, drawn outside
it. Every such end on two angles back to back lies across their gap and is
now planned onto the plate between (or left, said, where the gap is too
thin); the plan without — weighed as above — kept the old face until L16
([below](#the-newest-step-never-leaving-a-joint-worse-the-plans-face-as-drawn-l16)),
which plans every end on the face the joint details seat it on.

**Measured** on the 78 private tower files (L14 main → with it; the bundled
plugin, after Orient angles, L14's settings): joints laid out whole 35 964 →
37 059 (+1 095), member ends laid out 130 902 → 133 015, plates 67 928 →
69 226, the members left after the clash rounds 12 260 → 11 670, joints that
do not fit as given 50 → 50 (as assumed 11 524 → 11 536), a run again
identical 78 of 78; joint by joint 1 490 better and **218 worse** (109 with
fewer ends — mostly where the plan with the plate between was taken back
after writing and the joint then planned as before L1, its plan as L14 made
it not reached again; 109 as many ends on more plates — a plate between and
one more for an end laid onto its member). 3 327 plates between the angles
written, 2 557 with their own bolts through the angles; the ends left with
a plate "into the member's other angle" 342 → 119. The joint checks on the
72 towers with loads (one vertical case): the rows of the plates between,
the members' bolts on them median usage 0.06, 412 of 8 173 over 1 (5 %;
the plates of the run as a whole 6.9 % — mostly the plate's buckling as a
strut where its members are pulled back far), their holding bolts median
0.07, 13 over 1.

## The newest step never leaving a joint worse; the plan's face as drawn (L16)

(L15's questions 3 and 4 and its item 4; built on its own,
reported. Built 2026-11-22, in active development, not approved yet. No
format change.)

- **A base member holds no plate where an end left with no connection
  bolts onto it** (L15's item 4). L14 makes the base member's own end bolts
  the holding bolts of the plate on its flange, but not where an end left
  as it is bolts onto that member directly. An end the run named onto
  another member only while planning (L8) is written without the name; the
  joint details then work out what it bolts onto as the joint's leg — and
  where that is the base member, its bolts were read on the base member's
  flange (on the private towers one tower's pair of joints: "does not fit
  as given"). The check now counts every end also as the file written
  gives it: what it bolts onto there, else the joint's leg worked out for
  it (`Arrival::joint_leg`).
- **The turns weighed as before L15.** Most joints L15 left worse (184 of
  218 on the private towers) had a member whose roll the run chose
  otherwise: the half turns (an end on the inner face, L10's other faces)
  are weighed on whole plans, and the plates between laid some ends out
  without them, so a turn another joint needed was not made. The turns are
  now weighed on plans without the plates between — the newest step
  never changes a member's roll —, the plans then made with them.
- **The run's fallback** (L15's question 3). A joint whose plan with the
  plates between lays out, after writing, fewer ends — **or as many on more
  plates** (the clash rounds' plates, before not counted) — than its plan
  without them is planned again without them; that plan is now planned as
  L14 planned it: the ends it leaves are searched for other members to
  bolt onto (L1 d) too — before, an end the plate between laid out was
  never searched —, the names written only when the joint falls back. Where
  the fallback then lays out less than the plan with the plates between
  did, that plan is taken again and kept: the best plan already known, no
  third try. The guard's measures (the ends of the plan without the plates
  between, without L11's steps, as before L1) are worked out again each
  time a joint is planned (an earlier pass's left out), and those of the
  plans weighed for L10's turns are kept (the plates between's were lost
  there).
- **The plan's face as drawn** (L15's question 4,
  `LayoutSettings::seat_as_drawn`, on): an end is planned on the face of
  the leg of what the layout lays it onto that the joint details then seat
  it on — one rule for both (`joints::seat_face`, the details' seat: the
  face given at the end, else the one turned towards its outer face; on a
  built-up member the angle facing it, chosen with the face given). Before,
  the plan took the face the end sat on what it bolted onto while planning
  — for an end naming nothing the joint's leg worked out, and where it did
  not lie flat on that leg no face at all (taken as the outer one): planned
  on the outer face, drawn on the inner (on two private towers about 120
  such ends each, every one where no face had been worked out).

**Measured** on the 78 private tower files (the bundled plugin, after
Orient angles, L14's settings; L15 main → items 1 and 2 → with the face as
drawn): joints laid out whole 37 059 → 37 031 → 37 100, member ends laid
out 133 015 → 133 060 → 133 075, plates 69 226 → 69 197 → 69 391, members
left after the clash rounds 11 670 → 11 744 → 11 366, joints that do not
fit as given 50 → 48 → 48, a run again identical 78 of 78 each. **Joint
by joint against L14** (before the plates between): L15 1 490 better and
218 worse; with items 1 and 2 1 517 better and **81 worse** (whole gained
1 070, lost 3) — of the 81, 41 still have a member turned otherwise (a
turn decided after writing, a member none of whose joints is laid out with
it), 42 lie where nothing runs through the joint. Against L15: 185 better,
43 worse (30 joints whole there no longer: the half turns L15 chose with
the plates between). **The face as drawn** alone (items 1 and 2 → with
it): 227 better and 221 worse (whole +69, ends +15, plates +194): the ends
an inner face cannot take (it runs towards the angle's other leg) are now
left, said, where before they were planned outside and drawn inside (left
so 1 002 → 1 645), and the plans' plates into steel 4 580 → 3 997; worse
mostly on built-up members (their angles' inner faces). The time per tower
(six towers, two at a time, back to back, twice): median 40.8 and 39.8 s →
41.7 and 41.1 s, the largest 41.9 and 40.7 s → 42.2 and 41.8 s.

## One plate in one gap; a turn tried as before the plates between (L17)

(L16's questions 2 and 3; built on its own, reported.
Built 2026-11-23, in active development, not approved yet. No format
change.)

- **One plate between in one gap.** L15 gave each end across a gap
  between a built-up member's angles a plane of its own, keyed by the back
  it lies on. Two ends across one gap from either side — mirror-image
  redundants at a built-up member's middle joint, say — or on the two
  pieces of a member one part through the joint then each had a plate in
  the one gap; the clash check after writing found the two plates in each
  other (as deep as the gap), the joint was taken back and fell back to
  plans without the plates between, often laying out less than before
  L15. The ends across one gap now share its plate: their plane is the
  gap's own (its normal turned one way, the gap's first back along it),
  each end on its own face of the plate — the joint details seat each on
  the face its outstanding leg looks out of, as before, and the plate in
  the gap whichever of them it is drawn from. The planner keeps the ends
  of the two faces apart in the plate's plane as it keeps those of one face
  apart (on the safe side: on different faces they could overlap there);
  the clash check after writing judges the plate and both ends as drawn.
- **A turn refused after writing, tried as before the plates between.**
  The turns are weighed on plans without the plates between (L16); a
  turned member that, once written, is laid out at none of its joints is
  not turned (its roll as before). Where one of its joints was planned
  onto a plate between, that joint is now first planned without them (the
  run's guard, as for a joint laid out worse with them; planned with them
  again where that lays out less there) and the turn kept if it then
  helps; refused only if it still helps none (each member tried once).
- **Tried, not kept**: an end on the inner face of a built-up member's
  angle running towards the angle's other leg (no bent plate round a
  built-up member's leg is laid out) turned half a turn onto a plate
  between, weighed with the plates between — measured on 70 of the private
  towers: 10 joints better, 17 worse, 4 no longer whole.

**Measured** on the 78 private tower files (the bundled plugin, after
Orient angles, L14's settings; L16 main → L17): joints laid out whole
37 100 → 37 315, member ends laid out 133 075 → 133 265, plates 69 391 →
69 295, members left after the clash rounds 11 366 → 11 179, joints that do
not fit as given 48 → 48 (as assumed 11 538 → 11 537), a run again
identical 78 of 78. Joint by joint 273 better and 47 worse (whole gained
217, lost 2): the gains on built-up members (a built-up member with
bracing on it, all in a flange's plane: whole 311 → 406 of 424; with
redundants 2 766 → 2 880 of 3 656); of the worse, 26 have a member whose
one roll now lays it out at a built-up joint on the shared plate (that
joint whole) and no longer onto a bent plate at its other joint, 21 lay
out as many ends on two plates where one was. Against L14 (before the
plates between): 1 761 better and 321 worse (L16: 1 744 and 301) — most of
those where L16 made plan and drawing agree. The time per tower (six
towers, two at a time, back to back, twice) unchanged within the scatter:
median 90.7 and 78.7 s → 77.9 and 83.2 s, the largest 104.2 and 84.8 s →
84.3 and 86.4 s (the computer busier than for L16's measurement).

## Lay out by planes first: rolls from the joints' planes (L18)

(**Decision (2026-11-22):** "the axes of the incoming members into a joint
define planes together and we should have the parts rotated accordingly
and then shifted and either bolted to each other when possible and if not
with a new plate, and if there are multiple planes … then we should go
from high to low"; approved the same day with the decisions in the
[decision log](../development/decisions.md#2026-11-23-joint-layout-lay-out-by-planes-first-rolls-from-the-joints-planes-l18).
Built 2026-11-23, in active development, not approved yet. No format
change.)

**Why.** An imported tower carries no member orientation. Orient angles
turned each leg and chord from the tower's outline alone: its heel out,
the middle of its legs on the middle of the two faces meeting at it — so
where the faces meet off square each flange lay off its face by half the
difference, and no flange in the plane of what bolts onto it. The layout
then lays the bracing flat on those flanges (one roll per member, J3) but
never turns a leg or chord. Measured on the private towers (L12): the
joints whose incoming ends all lie within 2° of the host's flange plane
are laid out whole four times as often as those with ends a few degrees
out.

**The planes of a joint** (`ohl_structure_link::joint_planes`). The
joint's host is what the other ends bolt onto (the joint groups' choice:
legs first, then the largest steel area, with its piece in line). Each
other end's axis and the host's axis span a plane through the host's axis;
seen along the host it is a line at an angle ψ from the host's y axis
towards its z axis (0° to 180°). The ends whose ψ lie within 2° of each
other are one plane (the tool's value — the decided flatness — not a
standard's). For each plane: the host's flange nearer to it (an angle's
flange along y lies in ψ = 0°, along z in ψ = 90°), the turn of the host
about its own axis laying that flange in it, and for each end the angle
its axis runs out of that flange's plane, asin(sin α · |sin(ψ − flange)|)
with α its angle to the host — what the decided 2° measures. The planes
are listed **high to low**: the biggest member's first (its steel area),
then the larger force where sizes tie and forces are known (the structure
file stores no analysis forces, so the layout orders by size alone —
said), then more ends. An end within 10° of the host's axis (in line)
spans no plane.

**Rolls from the planes** (`ohl_structure_link::plane_rolls`, Orient
angles' default since L18; the outline alone stays selectable for
comparison). An angle has **one roll along its whole length**, so a turn
laying a flange in one joint's plane must suit every joint the member
reaches; the pieces of a leg or chord in line through its joints (within
10°, turned alike within 2°) are **one run** turned alike. The turn δ of a
run, added to every piece's roll, is solved over every end at every joint
of the run:

- where a piece of the run is the host, each other end against the host's
  piece its axis lies nearer to (the host and its piece in line may belong
  to two runs: at a taper change past the in-line tolerance, the ends of
  the panel above belong to the piece above); another leg's piece
  arriving (a taper change, an extension) is spliced, not bolted flat by a
  flange, and gives no plane;
- where a piece bolts onto another member (an arm's chord onto a leg), its
  own leg against that flange (the joint details' flat turn, and how far it
  stays off however turned).

The δ chosen lays **the most ends within 2°** of their flange's plane;
**centred** in the turns that keep those ends within (the middle of the
overlap of their 2° bands: each as far inside as the others allow — a
later small change of the roll, such as pieces confirmed one part with
their rolls averaged, keeps them in); of several such, the widest overlap,
then the least sum of squares of all the ends' angles (each counted at most
16°: a few degrees' turn does not bring a member lying far out in), then the
smallest δ. δ stays within 22.5° of the outline's turn (each flange then at
most 22.5° from its face, as Orient angles' corner: the heel stays out of
the tower); a δ below 0.05° is none, so a run again changes nothing. The
runs are solved in the decided order — legs, then chords, then the face
members (bracing lying in a steep face) — each set on the joints as the
sets before left them. A leg the outline leaves (no faces found, a leg
extension) is turned from the roll it has, unless that was given by hand
and is not replaced. Orient angles lists each run's turn, its ends within
2° before and after and every end's angle before and after at each joint.

**Tried and not kept** (six private towers, every thirteenth, measured
against the outline's turn): the δ at the edge of the band rather than
centred — the ends at 2.0° fell out again when the one-part confirmation
averaged a chain's rolls (joints whole +24, plates +154, 306 joints worse
against 139 better); a member's own ends weighing a thousand hosted ends
(joints whole +42 instead of +60); each end weighed by its steel area
(+39 instead of +60); legs and chords alone, without the face members (+31
instead of +60).

**Automatic or proposed.** The decision: on an imported tower the
rolls from the planes may be set automatically, on a tower designed in
OpenOHL they stay proposals. What the file records decides: a roll set by
Orient angles (the layout record's `oriented`) or by the layout (`rolled`),
or no roll at all, is the program's; a roll, reference or orientation
without such a mark is the designer's. Orient angles is run on an import
(it carries no orientation) and keeps rolls given by hand unless asked to
replace them; what it sets is marked automatic and undone like any edit.

**Offered side by side** (Lay out joints, Solve the clashes). The leg's
and chord's runs at the joints asked that their joints' planes would turn
(from the file as it is, on the whole tower: a run reaches past the joints
asked) are listed beside the leg-rotation check's proposals (L11, the
piece and the pieces in line with it), each with its own tick: ticked by
default where the run's roll is the program's, not where given by hand;
one turn per member. A plane turn of a run whose roll is the program's is
ticked by default only where every joint it reaches is laid out better
with it (the run's guard, joint by joint: at none fewer ends nor as many on
more plates; in all more ends, or as many on fewer plates — the measured
column *weighed* below). **A turn is never judged on one joint** (**Decision:** "when turning a member both sides should be reverified"): every joint the
turned members reach (both ends of each piece; every joint of the run) is
laid out with the turn and its effect counted there — in Lay out joints the
whole, ends and plates at those joints without and with all the proposals
of its kind applied together; in Solve the clashes the joint's solution
worked out with every joint reached laid out, refused where those joints
are left with more clashes and problems.

**Plane by plane, high to low (step 3).** The plan already lays a joint
out plane by plane — the ends on one flange's face one plane, bolted
directly where every bolt lands on the flange, else onto one plate on that
flange shared by the plane's ends, moved sideways within the shift limit
only where the pull-back does not suffice (J1, L1) — with the planes taken
by the rank of what they bolt onto, then its id. Taking a rank's planes
from the biggest member down (class, then the wider leg) measured worse on
the six towers (joints whole −4 after the outline's rolls, −15 after the
planes', more plates): a setting (`planes_high_to_low`), off. Not built:
the special passes rewritten as one general procedure, and the forces in
the order or in the choice between bolting directly and a plate (the
structure file stores no analysis forces).

**Measured** on the 78 private tower files (the bundled plugin, L14's
settings, the layout without the bends' checks; each column after its
Orient angles): *L17* the outline's turn (reproduces L17 main exactly);
*planes* Orient angles v2 automatic; *L11* the outline's turn and every leg
and chord turn the leg-rotation check flags applied (its proposals); *both*
v2, then L11's proposals on the result; *weighed* v2 with each run's turn
kept only where every joint its members reach is laid out better (the
run's guard; 2 844 of 20 836 runs turned kept):

| | L17 | planes | L11 | both | weighed |
|---|---|---|---|---|---|
| member ends within 2° of their host's flange plane (before the layout) | 79.2 % | 81.0 % | 80.8 % | 81.5 % | 80.0 % |
| joints laid out whole | 37 315 | 38 042 | 38 046 | 38 317 | 37 882 |
| member ends laid out | 133 265 | 135 259 | 134 466 | 135 912 | 135 444 |
| plates written | 69 295 | 69 840 | 68 392 | 69 172 | 69 927 |
| members left after the clash rounds | 11 179 | 11 670 | 11 268 | 11 919 | 11 273 |
| not fitting as given | 48 | 46 | 48 | 46 | 48 |
| joints better / worse than L17 | — | 3 461 / 2 400 | 2 776 / 1 414 | 4 450 / 2 593 | 1 935 / 293 |
| whole gained / lost | — | 1 128 / 401 | 948 / 217 | 1 434 / 432 | 613 / 46 |

Of the planes' 2 400 worse joints 2 365 have a member turned otherwise
(the turn helps one joint of a run and costs another — what the weighed
column takes back). The gains are where the ends lie a few degrees out of
the host's flanges: a body's member running on with plan members, some a
few degrees out, whole 255 → 692 (planes), 713 (L11), 739 (both), 400
(weighed) of 1 281; an arm's chord with bracing a few degrees out 107 →
300, 245, 385, 234 of 747. Found: a built-up leg with bracing, all in a
flange's plane, loses whole joints with every unweighed turn (413 → 338,
333, 334 of 560; weighed 411) — the bracing's one roll turned for its other
end. The per-joint bound: turning each joint's host on its own as far as
22.5°, the ends within 2° at angle hosts of one tower rise from 82.5 % to
87 % only — most ends out of plane are so by the geometry (plan and hip
members between the flanges, members of another face), not by a roll.
The time per tower (six towers, two at a time, back to back, twice;
other work on the computer, load 4 to 10): Orient angles median 0.25 and
0.31 s → 2.0 and 2.0 s (the largest 0.37 and 0.40 → 2.3 and 2.4 s: the
joints in detail once per set of runs); the layout after it median 71.3
and 80.0 s → 79.2 and 81.8 s, the largest 80.2 and 81.8 → 84.8 and 88.5 s
(more ends laid out). A run again identical: 16 of 16 towers run again (every sixth and the first four; not all 78, for the time).

## Turns weighed over every joint they reach (L19)

(**Decision (2026-11-22):** "when turning a member both sides should be
reverified"; roadmap O44 L19: built on its own, reported.
Built 2026-11-23, in active development, not approved yet. The layout
record gains a list, `plane_turns`; no version change.)

**Why.** Orient angles v2 (L18) turns each leg's, chord's and face
member's run from its joints' planes without laying anything out: the
turn lays the most ends within 2° of a flange's plane over all the run's
joints — but an end within 2° is not yet an end laid out, and an angle has
one roll along its whole length. On the private towers the turns applied
unweighed left 2 400 joints worse than the outline's turn, 2 365 of them
with a member turned otherwise: the turn helped one joint of its run and
cost another.

**Listed, not weighed yet.** Orient angles lists each run it turns from
the planes in the layout record (`plane_turns`: each member, its roll
before the turn and with it as written, the run's kind and its first
member). A row counts only while the member's roll is still the one
written with the turn: a roll changed since is the user's and never taken
back. Pieces confirmed one part (J9) get one roll, half-way between
theirs; where every piece of the chain is listed, the rolls before are
averaged alike, so that taking the turns back leaves them one roll (as
confirming them without the turns would); runs whose pieces are written
one part are weighed as one, and a run one part with a piece not listed
is left as written (taking it back would part what is one part). Orient
angles from the outline alone takes the rows of what it sets.

**Weighed by the layout run** (`ohl_structure_link::weighed_turns`,
`LayoutSettings::weigh_turns`, on by default) — a turn only by a run
that lays out every joint it reaches (a run on a few joints leaves the
others listed for a whole run):

1. every turn taken back (each member at its roll before) and the tower
   laid out: the base;
2. stage by stage in the decided order — the legs' and chords' runs, then
   the face members' — the stage's turns applied on top of those kept so
   far and the tower laid out again. A turn is kept only where **every
   joint its members reach** (both ends of every piece; every joint of its
   run) is laid out **no worse** than before the stage — no fewer member
   ends laid out, nor as many on more plates, nor no longer whole — **and
   one better** (more ends, as many on fewer plates, or whole where it was
   not): the run's guard with a joint's wholeness added, the decided rule;
3. **past the turned members**: a joint anywhere in the tower laid out
   worse than before the stage, where a member meets whose roll the layout
   wrote otherwise (a bracing member's one roll, chosen by the layout for
   all its ends — J3 —, turned for its end at the turned member), refuses
   the turns reaching that member's joints (and a turn whose own member it
   is) — the decision "both sides" one member further;
4. the turns kept laid out again without those refused and weighed again
   there (a turn may have helped only beside one refused), until every turn
   kept still helps — at most four layouts more per stage; none of the
   stage kept where they do not agree by then;
5. a turn refused: its members back to the roll before, said in the run's
   notes ("… taken back (joint(s) … laid out worse with it …); offered in
   Lay out joints"), and offered by Lay out joints beside the leg-rotation
   check's proposals (unticked: it lays no joint out better).

Since every stage keeps no joint worse than before it, the result keeps
no joint worse than the base — except where a joint changes with neither
a turn reaching it nor a member turned otherwise meeting it (the layout's
order: joints planned in turn see what is laid out before them); those
are counted in the run's notes and below. The rows go with the run: the
file written lists none of the turns weighed, so a run again lays out the
same. Lay out joints weighs them once, on the whole tower, when its
preview is first worked out, and lays the rest (the proposals' effects)
out from the file so settled.

**Not on the safe side?** The weighing chooses between two rolls of the
same members; neither changes a member's size, work point or what is
checked: nothing here is less safe than the layout without it.

**Measured** on the 78 private tower files (the bundled plugin, L14's
settings, the layout without the bends' checks; each column after its
Orient angles): *L17* the outline's turn and *L18* the planes' turns
unweighed (reproducing L17 main and L18 main exactly), *weighed* the
planes' turns weighed by the run, *base* the weighing's base laid out
(every turn taken back):

| | L17 | L18 | base | weighed |
|---|---|---|---|---|
| joints laid out whole | 37 315 | 38 042 | 37 434 | 37 796 |
| member ends laid out | 133 265 | 135 259 | 133 610 | 135 194 |
| plates written | 69 295 | 69 840 | 69 211 | 69 763 |
| members left after the clash rounds | 11 179 | 11 670 | 11 177 | 11 179 |
| not fitting as given | 48 | 46 | 48 | 46 |
| joints better / worse than L17 | — | 3 461 / 2 400 | 225 / 80 | 1 679 / 122 |
| … than the base | | | — | 1 456 / 44 |
| … than L18 | | | | 2 391 / 1 946 |

Weighed keeps 66 % of the joints whole the unweighed turns gained (+481
of +727) and 97 % of their member ends (+1 929 of +1 994), with no more
members left after the clash rounds than L17 and 122 joints worse than
L17 instead of 2 400: 44 of them worse than the base (where no turn
reaches and no member turned otherwise meets them — the layout's order),
the rest where the base itself differs from L17 (pieces confirmed one part
after the turns, their rolls averaged then; runs one part with a piece not
listed, left as written). L18's offline weighing (each run's turn kept
where every joint it reaches lay out better, judged on the unweighed
layout and not laid out again) had +567 whole and 293 worse. Kept: 18 of
156 legs' runs turned, 462 of 1 938 chords', 684 of 18 519 face
members' — most turns lay no joint out better. By group: a body's member
running on with plan members, a few degrees out, whole 255 → 692 (L18) →
406 (weighed) of 1 281; an arm's chord with bracing a few degrees out
107 → 300 → 200 of 747; and the unweighed turns' losses gone — a built-up
leg with bracing all in a flange's plane 413 → 338 → 411 of 560, an arm's
chord with plan members all in plane 6 019 → 5 956 → 6 013 of 8 259.

*Both weighed* — the leg-rotation check's turns (L11) applied on top and
weighed as a stage between the legs' and chords' and the face members' —
was measured on every third tower (26; its time):

| every third tower (26) | L17 | L18 | weighed | both weighed |
|---|---|---|---|---|
| joints laid out whole | 12 161 | 12 382 | 12 304 | 12 342 |
| member ends laid out | 42 967 | 43 587 | 43 572 | 43 797 |
| plates written | 22 232 | 22 409 | 22 368 | 22 314 |
| members left after the clash rounds | 3 223 | 3 423 | 3 226 | 3 262 |
| joints better / worse than L17 | — | 1 083 / 768 | 539 / 43 | 828 / 90 |
| … than L18 | | | | 929 / 503 |
| … than weighed | | | | 317 / 48 |

Both weighed lays out the most member ends on fewer plates than L18
(+830 against +620 ends, +82 against +177 plates), 82 % of L18's joints
whole, 90 joints worse than L17 (L18: 768). A run again on the weighed
result: identical on 8 of 8 towers (every sixth; the rows go with the
first run, so a run again weighs nothing).

The time per tower (six towers, every thirteenth, two at a time, back to
back, twice; other work on the computer, load 2.6 to 7.6): the layout run
after Orient angles with the turns unweighed (L18) median 45.0 and 70.9 s
(the largest 53.8 and 77.5 s); weighed 265.7 and 335.3 s (320.7 and
379.0 s) — about five and a half layouts (the base, each stage's turns,
the stages' turns kept laid out again; 2 on the smallest tower, where no
turn helped); both weighed 426.7 and 433.9 s (599.9 and 605.2 s). Paid
once per imported tower: the file written lists nothing more to weigh.

**Plates with several bends, welded assemblies of several plates** (**Decision (2026-11-23):** asked about them, "go ahead to improve"; measured, the
planner not built yet). What the layout leaves that they could take, from
the reasons it gives (the weighed column, 78 private towers; an upper
bound — every such end taken as laid out): 6 780 member ends whose plate
welded in their own plane would have their outstanding leg stand on the
flat plate — it points into the flange, so a flap in the member's plane
does not free it (half a turn of the member, which its other end refuses,
or a stand-off holding the flap clear would); 5 674 whose axis that plate
would put farther out of the flange than one plate's thickness (the rule
keeping the line of action within what the analysis takes; a joggle, two
bends, could bring the axis back only where the leg lies at most 15° off
the flange — 1 806 of them); 7 266 on a
flange's inner face running towards the angle's other leg (a plate
wrapping the leg). Were all of these laid out, up to 5 130 joints more
would be whole. The format already carries both: a chain of bends (a flat
bent from a bent flat) is one part of its flats, each bend on the flat
naming it, drawn flat by flat, weighed from the developed area and
checked bend by bend (tested on an invented joint); a welded assembly is
every plate joined by `welded_to`, any number of them.

## A level plate across two horizontals (L20)

(L19's question 6 and the decision "go ahead to improve" of 2026-11-23;
roadmap O44 L20: built on its own, reported. Built
2026-11-24, in active development, not approved yet. Structure file
version 26: a plate's `[plate.also_bolts]`.)

**Why.** A plan or hip member at a tower's corner, or where a plan member
meets two horizontals, lies level; the leg or the member running through
the joint stands steep, so its leg bolted lies on none of their flanges
(no roll lays it flat at both its ends), and L13 names a member ending at
the joint only where one horizontal of a class at least its own carries
it. L19 counted 6 793 plan and hip ends left so on the 78 private towers,
5 092 of them where two other horizontals (or one and a leg) meet. Usual
practice joins such ends on a horizontal plate lying on the level legs of
the horizontals and bolted to them.

**Which ends, which plate** (`joint_layout::level_pair`,
`LayoutSettings::level_plates`, on by default). For a level end (within
5°, a single angle): two other single angles at the joint, each level and
**ending** there (not one part with a member, not in line with another of
its members), not in line with the end nor with each other (20° to 160°),
neither bolting onto it, each with a flange in whose plane the end's axis
lies (2°), and those two flanges' outer faces **in one plane**: their
normals within 2°, their faces within the clash check's tolerance (1 mm)
of each other at the joint. Of such pairs the first by class, then the
wider, then the id; the plate lies on the first, its own bolts onto both.
The run names the first for the end (in its planning copy, as L13 names a
member) only where nothing else is named for it: its axis in no flange's
plane of today's choice nor of a member running through the joint, not
within 10° of today's choice's flange (a bent plate lays most of those
out), and no member ending there named by L13. Weighed as L13's names (the
run's as-drawn pass plans the joint again without them and keeps the plan
without where it is not better; a name whose turn no one roll gives with
the member's other ends is taken back). *Measured, not kept*: naming it
before a member running through wherever it already lay flat on the
level legs took an end from joints laid out whole (12 joints worse on four
private towers, a bracing member's name costing the plan member bolted
onto it).

**The plate** (`joint_layout::level_holds`). The plan lays the end onto
the first holder's level leg as any end onto a member: directly where its
bolts land, else onto a flat plate there held by its own provisional bolts
onto that member (L5o) — grown along it as a plate between a built-up
member's angles is (L15), so that those bolts find room past the end's
leg. Then, after every plane of the joint is laid out, the second
holder's bolts (`joint_layout::level_partner`: for any flat plate on a
level member carrying a level end — also one the run named otherwise,
and a first or second holder running on through the joint —, another
level single angle not in line with the end nor with the first holder,
its level leg's outer face in one plane with the first's, by class, the
wider, the id):

- both holders **as drawn**: each moved and lifted as the plan lays its
  own end out (its gauge line through the work point moves it within the
  face it bolts onto); their level legs still in one plane within 1 mm,
  else none (said: "… lies N mm out of the plate's plane");
- the plate's ends taken onto the second holder's flange (the same plane,
  its axes), as the plan places them; the bolts placed as the first
  holder's are (`plate_holds`): as many as onto the first, one gauge line
  along the second holder, within its flange (clear of its heel's leg and
  root by the nut, its edge distance from its toe), past where its steel
  starts by its end distance, inside the plate grown over that flange by
  its edge and end distances, the default minimum spacing from every hole
  through that flange and every bolt on the plate, each head clear of the
  legs on the plate and of what is fixed over the face, each nut of what
  is fixed behind it;
- the plate grown round them (each with its distances, the flange under
  them) clear of what it would run into (as any plate the plan grows),
  each bolt inside the plate's heel line and straight cuts by its
  distances;
- not for a plate in a member's own plane, a bent plate, a plate between
  a built-up member's angles, or one whose outline the plan lays out.

Where they do not fit, said ("H2: no level plate across two horizontals
— …"); the plate stays held by the first alone, as before. Written as the
plate's `[plate.also_bolts]` (the fields of `[plate.leg_bolts]`, the
second member), provisional as the first holder's. **Weighed per joint**:
the bolts onto the second holder only add to a plan; a joint laid out
with fewer ends after the clash rounds than its plan without them, or as
many on more plates, is planned again without them (the run's guard,
`PlanCtx::no_level`, as for L11's and L15's steps).

**Drawn, clash-checked, checked.** Joint details draw the second
holder's end as bolted onto the plate by those bolts (as the leg's for
`[plate.leg_bolts]`), the plate's outline worked out round every bolt on
it. The clash check tests the plate against every part of the joint
except the members bolted onto it (both holders: it lies on them); since
L21 its holding bolts are pieces of it too
([below](#a-plates-own-holding-bolts-in-the-clash-check-l21-item-2)). The
after-writing checks take both holders' bolts alike (inside the outline,
on the member's steel past its cut, no hole overlapped). The joint checks
take both as the plate's holding bolts (`joint_groups`): each holder's
group carries the forces of every other end on the plate (each along its
line through its bolts' centroid, the resultant's moment about these
bolts' centroid, shared elastically) **whole** — *on the safe side*: how
the two share them is not counted on —; each holder's flange in bearing
under its bolts; and the ends on the plate ride on each holder ending at
the joint (L14's path: its own end bolts carry their forces too, each
bolt the larger of with and without them).

**The force the plate passes between its holders** (L21, 2026-11-24;
before, said NOT ON THE SAFE SIDE on the plate's holding rows — the force
passed was missing, so those bolts' usage could be too low): each
holder's holding bolts, its own end bolts and its own steel there also
take the other holder's force passed through the plate, each share from
none to the whole and the other ends' forces whole or none, the larger
bolt by bolt — a statically safe bound
([joint checks](joint-groups.md#the-force-a-level-plate-passes-between-its-two-holders-l21)).

**Not on the safe side.** The end on the plate
lies a plate's thickness out of the holders' level legs, as on any plate
(its framing eccentricity, gauge to centroid, as for any end bolted by one
leg: the code's slenderness curve) — the plate's thickness beyond that is
not in the analysis: its moment is missing, so the member's usage there can be too low; planned (roadmap O45 D: the seat offsets as rigid end offsets), meanwhile check such members by hand or keep a margin. No member's size or work point
changes.

## The welded plate's axis offset carried into the analysis (L20 item 2)

(L19's question 7a and the decision "go ahead to improve" of 2026-11-23;
roadmap O44 L20, built on its own, reported. Built 2026-11-24, in active
development, not approved yet. No format change: a mark in the layout's
record.)

**Why.** Step 4's plate in an end's own plane, welded to the flat plate
on the flange, lifts the member so that its leg bolted lies on it: its
axis then lies farther out of the flange than on a flat plate. Since
2026-11-19 such an end was laid out only where that is at most a plate's
thickness (about where a filler would put it): the analysis does not
take a line of action farther off the work point. L19 counted 5 674 member
ends refused so on the 78 private towers, 5 065 of them within 40 mm.

**What changed** (`LayoutSettings::own_offset_analysed`, on by default):

- the layout lays such an end out up to `joint_layout::OWN_OUT_MAX` =
  **40 mm** farther out (**the program's value, not a standard's**:
  measured, it takes about nine in ten of the ends refused before);
  farther still, a hand detail as before, said ("… more than the 40 mm
  the analysis takes for a plate in its own plane");
- the plate's offset is recorded with it (the record's mark
  `axis_out=<mm>`, `layout_run::OWN_OUT`; `LayoutRecord::own_out`);
- the **estimated eccentricities** (O45, an option at level 3, off by
  default; their rules unchanged) take it as that end's plate offset: an
  end laid out keeps its shift as written and, now, that offset — **whole
  and of either sign** in its member's own check (N·e, as O45's plate
  offsets), the cases solved without and with the estimates, each member
  and plate its larger usage;
- where the analysis does not take it — the option off, or the joint
  details taken (level 4: the connections' shifts only) — the run says
  **NOT ON THE SAFE SIDE**: how many such plates and the largest offset
  (their moment is missing, so those members' usage can be too low; at
  level 3 *Estimated eccentricities* takes them in);
- an end still left off its flange is given the plate case's upper bound
  at the larger of its leg's thickness and 40 mm (O45 A1, on the safe
  side: such a plate may now put it that far);
- **weighed per joint**: at a joint with an end off its flange the plan
  is made with and without these plates and the one laying out more ends,
  or as many on fewer plates, kept — on a tie the plan without (measured
  on two private towers before: an end left either way but tried on such a
  plate moved its plane's other ends onto plates, 10 joints as many ends
  on more plates); and after writing, a joint laid out with fewer ends
  than its plan without them, or as many on more plates, is planned again
  without them (the run's guard of the level plates, `PlanCtx::no_level`:
  an end laid out on such a plate whose neighbour the clash rounds then
  took back).

**Not on the safe side.** Without the estimated eccentricities (their
default) and at level 4 these offsets are not analysed: said on every run
of such a structure — their moments are missing, so those members' usage
can be too low; at level 3 turn *Estimated eccentricities* on; at level 4
not modelled yet — check those members by hand. The welded plate itself is drawn, clash-checked and
checked (its weld, its own sections) as before.

## A plate's own holding bolts in the clash check (L21 item 2)

(L20's question 3; roadmap O44 L21, built on its own, reported. Built
2026-11-24, in active development, not approved yet. No format change.)

**Before.** A plate's own bolts onto the member holding it
(`[plate.leg_bolts]` since 2026-11-19, the layout's L5o; `[plate.also_bolts]`
since L20) were drawn and checked but were **no pieces of the clash
check**: the plan places them clear (each head and nut by its footprint
against what is fixed over and behind the face, the default spacing from
the holes through that flange), and nothing tested them after writing.

**Now** each such bolt is a part of the clash check
(`ClashPart::PlateBolt`: the plate, the member, its place): its head,
shank and nut, drawn as the holder's end bolted onto the plate draws them
(the head on the holder's side, the nut on the plate's face). Not tested:
the bolt and its own plate; its shank and the member it holds the plate
onto, with a member running on in line (its head and nut lie on that
member's faces and are tested; a built-up member: the whole bolt, as for
an end's bolts); it and the bolts of an end bolted onto that member (they
may be the same bolts). Everything else is tested: the holder's own end
bolts, the other ends' steel and bolts, other plates. A clash is said as
any other (Joint details' problems of the member ends in it, the plate's
notes: "the nut of plate G1's bolt 2 onto L1 and D3 run 4 mm into each
other"); for the layout run's checks after writing it is the plate's (its
members laid out are pulled back, then left as they were, as for a clash
of the plate itself); the plan's fixed steel to place round is unchanged
(those bolts are placed by the plan itself).

**Measured first** (kept privately; L20 main's layouts of 32 of the 78
private towers, read again with the new pieces): **2 418 new clashes** at
978 of 29 312 joints (3.3 %; 10 605 plate holding ends) — the pieces in
them: 1 184 heads, 894 shanks, 340 nuts; what they run into: another
plate 1 151, a member 969, a bolt 298; depth under 2 mm 171, 2–5 mm 804,
5–10 mm 930, 10 mm or more 513. **Turned the other way** (the head on the
plate's face) the same plate and holder still clash at 514 of 531 (on 16
of those towers): the bolt's side does not help. Traced (a horizontal with
two gussets on the same face of its flange, one for the diagonals below,
one for those above): the second gusset, drawn a few millimetres off the
flange, lies over the first one's holding bolts — the plan places a
plate's own bolts clear of what is fixed but not of the other plates and
ends it lays out itself, nor of the bolts on the holder's other flange in
the angle's corner. **The run's reaction** (the guard after writing,
as for a clash of the plate), on eight private towers (the four L20 used
and the next four of its subset; L20 main as the base, the same
settings): 583 such clashes at 234 of 6 852 joints before; after, joints
whole 4 304 → 4 278, member ends laid out 15 337 → 15 233 (−0.7 %),
plates 8 527 → 8 382, 70 joints better and 139 worse (97 with fewer
ends, 42 as many ends on more plates; on the first four, 60 of the 64
worse had such a clash; better: the weighed turns kept otherwise); 170
such clashes left at 71 joints (with
members left as they were — their clashes are said, not acted on, as for
every part — or where the clash rounds ran out). A run again identical (one
tower).

## A plate's own holding bolts placed clear of what the plan lays out (L22)

(L21's question 4; roadmap O44 L22, built on its own, reported. Built
2026-11-24, in active development, not approved yet. No format change;
`LayoutSettings::holds_clear`, on by default; off: as before.)

**Before.** The plan placed a plate's own holding bolts (L5o,
`[plate.leg_bolts]`) clear of what is fixed at the joint and of what the
planes planned before that plate laid out — but not of what the plan lays
out **after** it: a second plate on the same face over the first one's
bolts, the ends and plates of later planes, their bolts' heads and nuts
on the holder's other flange in the angle's corner, the other plates' own
holding bolts. L21's clash check found those after writing, and the run
then took the plate's members back.

**Now**, at the end of each plan of a joint, each plate's own holding
bolts as placed are tested against everything the plan laid out there
and what it leaves as drawn (the members not laid out and their bolts,
plates and covers given by hand): each bolt as the joint details draw it
(L21) — its head behind the flange (0.65 bolt diameters high), its shank
through flange and plate, its nut and the shank beyond it over the plate
(0.8 + 0.3 diameters; the drawing's proportions, not a standard's) —, as
the square round the head's and nut's corner circle (*on the safe side*:
the square holds the hexagon whichever way it is turned) through that
slab, against each piece's footprint in it; an overlap of more than the
clash check's tolerance (1 mm) is a meeting. Excused as in the clash
check: its own plate and the ends on it (placed clear by the plan's own
rules), the member it holds the plate onto, the bolts of ends bolted onto
that member; not tested either, unlike the clash check, a member running
on in line with that member (another piece of the leg, perhaps thicker:
its head and nut against it are left to the check after writing — tried,
see below). Where one meets
something, the joint is **planned again** with that plate's bolts kept
clear of everything of the joint in their slab (by the nut's corner
radius and half the gap, as L5o keeps them clear of fixed steel) — along
the holder, across its flange, fewer where no more fit (at least two; the
joint checks check them, as before), inside the plate's outline by the
edge and end distances the plan already keeps —, at most twice
(`HOLD_TRIES`, the program's bound on the time; what was found in the way
gathered). The plan again is kept only where fewer of those bolts meet
something **and** it lays out as many ends, leaves no more members for a
hand detail and has as many plates held by their own bolts; else the
first plan, as before. Where no place inside the plate is clear the
bolts are placed as before and the plan's note says so ("not clear of the
plates, ends and bolts laid out after it at this joint …, placed as
before — the check after writing tests them"). Deterministic: the same
joint gives the same plan.

Not yet kept clear (the check after writing tests them, as since L21): a
level plate's bolts onto its second holder (`[plate.also_bolts]`, L20), a
bent plate's flat's own bolts (J2b), and the plates L11 puts on both
faces of one plate after the plan.

**Measured** (kept privately; the same eight private towers as L21, the
same settings):

| | L20 main | L21 main | L22 |
|---|---|---|---|
| joints laid out whole (of 6 852) | 4 304 | 4 278 | 4 283 |
| member ends laid out | 15 337 | 15 233 | 15 240 |
| plates | 8 527 | 8 382 | 8 406 |
| plates' own holding ends written | 2 658 | 2 552 | 2 599 |
| a plate's own bolts in a clash after writing (joints) | 583 (234) | 170 (71) | 164 (69) |
| joints better / worse than L21 main | | | 18 / 15 |

A small step: the plan finds such meetings and moves the bolts at some
joints (more plates keep their own bolts, a few more ends), but most of
what L21's guard took back stays taken back. Traced, the clashes left lie
where no place inside the plate is clear — heads into another piece of
the leg running on in line (often thicker), a plate of a member left as
it was over the whole flange — or the plan's joint is not the one the
run finally writes (the run plans a joint several times: with members
left, pulled back, without L11's steps). **Tried, measured, not kept**:
the plate grown along the holder round its bolts where no place inside
is clear (as L15's and L20's plates): 12 joints of one kind laid out
with an end fewer after writing (8 towers: whole 4 273, ends 15 234);
the octagon round the corner circle, the members in line with the holder
against head and nut, and the plate drawn round its own bolts for the
planes planned after it: on the first four towers the same counts as
without. The run's results vary by some tens of joints with any change
of the plans (the weighed turns follow every joint), so differences of
that size are within that spread.

## A plate's own holding bolts tested by the clash check after writing: tried, not kept (L23)

(L22's questions 2 and 3, approved 2026-11-24; roadmap
O44 L23. Tried 2026-11-25, measured, not kept; no change to the program.)

**Why.** L22's plan tests a plate's own holding bolts against what it
lays out with its own geometry — close to, not the same as, what Joint
details draws: a plate seated a few millimetres off the flange, its
outline grown round every bolt on it, a member in line with the holder
drawn with its own section. The clash check after writing (L21) then
finds some of those bolts in a clash the plan had not seen, and the run
takes the plate's members back.

**Testing every candidate inside the plan** (the joint written, drawn and
clash-checked for each candidate bolt place) would cost a joint's whole
detail per candidate — the run's check after writing, which already draws
the joint as written, costs about that per joint and round — for
thousands of joints planned several times each. **Tried instead**: the
candidates the plan chooses tested by that check, and the plan told what
it found — where the check after writing finds a plate's own holding bolt
(of a flat plate held by its own bolts, L5o) in a clash, the joint planned
again first with that plate's bolts kept clear of the part they ran into
as the joint details draw it (the clash check's own convex pieces), each
part once per joint, before the plate's members are pulled back; taken
only where the plan again lays out as many ends with as many plates held
by their own bolts. Three forms, then the plate grown along its holder
where no place inside is clear (L22's question 3, tried again with it):

| four private towers (3 111 joints) | joints whole | member ends | plates | a plate's own bolts in a clash after writing (joints) | plates' own holding ends | joints better / worse than L22 | layout time |
|---|---|---|---|---|---|---|---|
| L22 main | 2 093 | 7 103 | 3 756 | 78 (28) | 1 345 | — | — |
| the plan again where it lays out as many ends | 2 093 | 7 103 | 3 756 | 78 (28) | 1 351 | 0 / 0 | about 1.8 times¹ |
| and the plate grown where no place inside is clear | 2 078 | 7 088 | 3 747 | 78 (28) | 1 321 | 12 / 15 | about 2.2 times¹ |
| not for a clash with a member left as it was (said, not acted on) | 2 090 | 7 100 | 3 759 | 87 (31) | 1 357 | 0 / 3 | +8 %² |
| and only where nothing but those bolts moves | 2 090 | 7 100 | 3 759 | 87 (31) | 1 357 | 0 / 3 | |

¹ under a varying load of other work, not comparable; ² against a run
beside it at the same time (one with the next section's change). Measured,
as L21's and L22's comparisons were, with the structure's default minimum
distances (the measuring setup's code plugin had lost its WebAssembly
file — found in L23); both sides alike.

No form lays out an end more; the first changes no joint (six more
holding ends) at a much longer run; the plate grown along its holder
again loses an end at the same kind of joint as in L22 (12 joints of one
kind on three towers); the last two leave one joint kind on three towers
an end short (the bolts moved, the next round's clash rounds then take
another member back) and nine more such clashes. Traced: the clashes
left are where no place inside the plate is clear — heads into another
piece of the leg in line, often thicker, or a plate of a member left as
it was over the whole flange; moving the bolts there only moves the
clash. **Not kept** (the decided rule: no joint worse). Next (an open question): those plates need another holding — the member's own end
bolts (L14) where they reach, or a hand detail, said as now.

## The members' turns and the far-out welded plates: tried, not kept (L23)

(L21's item 3: L20 item 2's joints left worse — the offset step kept on
(decided 2026-11-24). Tried 2026-11-25, measured, not kept; no change to
the program.)

**Why.** L20 item 2 lays an end out on a plate in its own plane welded to
the flat plate even where that puts its axis up to 40 mm farther out (the
offset recorded for the analysis), weighed joint by joint. But an angle
has one roll along its whole length, and the run chooses some turns — the
half and quarter turns (steps 2b, L3b) and L10's other faces — by counting
the ends its plans lay out at all the member's joints. With the welded
plates in those counts, a turn that laid one end of a member out could be
refused because its other end, at another joint, now went onto a welded
plate without it (L20 measured 22 joints worse on four private towers).

**Tried**: those turns chosen on plans **without** the welded plates (as
the plates between a built-up member's angles have been since L16), the
joints then planned with them where the rolls let them — so that such a
plate never changes a member's roll. **Measured worse** (four private
towers, against L22 main): 24 joints better, 28 worse, 30 member ends and
49 plates fewer. Traced: the welded plates gain mostly *through* turns —
a member turned so that its end goes onto a welded plate lets the other
ends of that joint onto plates too (one joint: three ends laid out with
the turn, none without). Taking the welded plates out of the turns' counts
loses those gains to save the few joints a turn costs. **Next** (an open question): weigh each turn the welded plates change as L19 weighs the
plane turns — the turn decided with and without them, and the one with
them kept only where every joint its member reaches is laid out no worse
and one better. Built in L28
([below](#the-turns-the-far-out-welded-plates-change-decided-with-and-without-them-l28)).

## The joggle (L19's question 7b): measured, not built (L23)

A joggle — a plate bent twice — was to bring back the axis of an end at
most 15° off its flange that a plate in its own plane puts farther out
than one plate's thickness. **It cannot, by geometry**: the member's leg
is straight, so over the flange its lowest point must lie at least a plate
thickness above the flange's face (the plate under it), and from there its
leg rises at its angle θ to the flange along the slope to its bolts: the
axis at the bolts lies at least (that distance) · sin θ farther out than
on a flat plate, whatever the plate under it does between the flange and
the leg. A plate in its own plane welded to the flat plate already comes
within the seam's room (the gap, 10 mm, along the slope: about 1 mm at
7°) of that bound; a single bend within the bend's curved part. On the
eight private towers L21–L23 measure, of the 60 ends at most 15° off
refused so, **5** would come within a plate's thickness with no room at
the seam at all (and 20 if also their bolts' edge distance to the bend
were nothing — which no plate allows). So nothing was built; an open question instead (the roadmap's L23 block). Instead (L28): a plate bent once carrying its axis offset
up to 40 mm where no welded plate fits
([below](#a-plate-bent-once-carrying-its-axis-offset-l28-item-2)).

## An outstanding leg pointing into the flange: a half or a quarter turn, weighed (L25)

Built 2026-11-25, in active development, not approved yet (**Decision (2026-11-24):** *"probably a half turn if possible then other options"* and
*"maybe a 90 degrees turn might be better so you could also consider
it"*; `ohl_structure_link::flange_turns`, `LayoutSettings::flange_half`
and `flange_quarter`, both on).

An end lying off its flange whose **outstanding leg points into the
flange** cannot take a plate in its own plane welded to the flat plate
(step 4): that leg would stand on the flat plate. The run already tries
two turns on its plans alone — the half turn (step 2b) and, for an
equal-leg angle at most 20° off, the quarter turn that turns that leg away
(L3b) — kept where more of the member's ends are planned laid out. What is
left after them is now weighed **after writing**, as L19 weighs the turns
from the joints' planes:

1. After the run (and after L19's weighing), every member left with such
   an end is a candidate — unless it is a leg or a chord (Orient angles'),
   is one part with another (given, or joined by the run), is no single
   angle, or reaches a joint the run did not lay out. A member weighed
   before (its row in the layout record still its own) is not weighed
   again.
2. The tower is laid out three more times: with every candidate turned by
   **half a turn**, by **a quarter turn one way** (+90°), and by **a
   quarter turn the other way** (−90°), each roll added to the roll the
   run wrote. A turned member keeps its roll in that run (the run never
   turns it again).
3. A turn passes for a member where **every joint the member reaches**
   (both its ends) is laid out no worse than without it (no fewer member
   ends, not as many on more plates, not whole where it was) and one
   better, and where no joint elsewhere is laid out worse at which a
   member the layout turned otherwise meets one of its joints (L19's
   guard past the turned members).
4. Of the turns that pass, the one laying out **more member ends** at the
   member's joints is kept; on a tie **the half turn** (the same leg
   bolted, the decided first choice), then the fewer plates, then +90°
   before −90°.
5. The members kept are laid out together and each weighed again against
   the run without any turn, those no longer passing dropped, until all
   still pass (at most four rounds, as L19); where they never agree, none
   is kept.

**The quarter turn bolts the other leg.** On an equal-leg angle that leg
is as wide. On an unequal angle it is the other width: the plan takes its
bolts, gauges and edge distances from that leg as from any leg (the
code's minimum distances for that leg's thickness and width), and the
words say so. It is tried only where **no leg is given** — neither the
member's `connected_leg` nor the end's `leg`: a value given is never
changed silently. The member check is unchanged by the turn: without a
leg given the bundled ASCE 10-97 plugin takes an unequal angle bolted by
its short leg (said in its notes) whichever leg the joint bolts — the
smaller net section, on the safe side.

**Applied or offered.** Where the member's roll is the program's (no roll
given, one the layout or Orient angles set — an imported tower's —, or
values given by hand replaced) the turn kept is **applied**: the roll
written turned and recorded in the layout record's `flange_turns` (the
roll before and with it, half or quarter, the words). Where the roll is
the designer's it is **never applied unasked**: the turn that would pass
is **offered** in Lay out joints with its effect as weighed, and applied
when ticked. A member where neither turn passes is left as it is, its row
saying so (the other options — a stand-off, a welded assembly of three
parts — later). Member size and work point are never changed; the roll
only as said.

**Nothing left out that was not before.** A turn changes which face the
end lies on and which leg is bolted; the joint is then laid out, written
and checked as any other (the clash rounds, the joint checks, the plates'
checks). An offset the new seat brings is handled as for any end (the
welded plate's axis offset carried into the analysis with the estimated
eccentricities, L20 item 2; said NOT ON THE SAFE SIDE without them, as
before).

**Time.** Three whole layouts and one or more to confirm, once per tower
(the rows then say which members were weighed); measured below.

**Measured** (2026-11-25, kept privately): the eight private towers L21–L23
measure (6 852 joints), the same settings as L23 (Orient angles' turns
weighed, J9's and J7a's proposals confirmed, no run again, no bend
check), with the bundled ASCE 10-97 plugin built fresh and checked to load
before every run (its minimum distances in force; L23 found the earlier
setup without them); the base is main before L25 with the same setup.

| | base | half and quarter weighed (the default) |
|---|---|---|
| joints laid out whole | 4 218 | 4 253 (+35) |
| member ends laid out | 15 141 | 15 268 (+127) |
| plates | 8 047 | 8 196 (+149) |
| joints better / worse than the base | — | 124 / 0 |
| ends left with the outstanding leg into the flange | 460 | 335 |
| members weighed | — | 326 |
| … half a turn kept | — | 83 |
| … a quarter turn kept (−90° / +90°) | — | 46 (29 / 17) |
| … a turn passing alone, not after the turns kept together | — | 23 |
| … neither turn helps (left) | — | 174 |

Each turn alone, on four of the towers (3 111 joints; the same base):

| | base | half turn only | quarter turn only | both weighed |
|---|---|---|---|---|
| joints laid out whole | 2 065 | 2 072 | 2 068 | 2 072 |
| member ends laid out | 7 025 | 7 046 | 7 052 | 7 062 |
| plates | 3 508 | 3 536 | 3 547 | 3 565 |
| joints better / worse than the base | — | 23 / 0 | 30 / 0 | 38 / 0 |
| members turned (of 103 weighed) | — | 21 | 39 | 45 (21 half, 24 quarter) |
| ends left with the outstanding leg into the flange | 135 | 117 | 101 | 94 |

Both weighed lay out the most ends and better joints; neither alone does
as well (the half turn alone the same joints whole, 16 ends fewer; the
quarter turn alone more ends than the half turn but 4 joints whole fewer).

The half turn wins about two in three of the members turned, the quarter
turn the rest. Every member weighed on these towers is an equal-leg
angle: the unequal angle's quarter turn is not measured on them (tested
on an invented body: tried where no leg is given, not where the member's
`connected_leg` is). No joint
is laid out worse (the rule: every joint a member reaches no worse, one
better). The plates rise with the ends: the ends gained mostly go onto a
plate. The weighing laid each tower out four or five more times — about
as long again as L19's weighing of Orient angles' turns (measured under a
varying load of other work; once per tower).

## A stand-off where neither turn helps: built, measured, not kept (L26)

(L25's question 2; **Decision (2026-11-24):** *"probably a half turn if
possible then other options"*. Built and measured 2026-11-25, then taken
out again: on the private towers no stand-off passed. No change to the
program.)

**Why.** An end whose outstanding leg points into the flange cannot lie on
a plate in its own plane welded to the flat plate (step 4): its
outstanding leg would stand on the flat plate. L25 turns such a member by
half or a quarter turn where that helps every joint it reaches; on the
eight private towers 174 members (335 ends) were left where neither turn
helps.

**The form tried: a welded assembly of three parts.**

1. The plane's **flat plate** on the flange (as step 4's).
2. A **web**: a plate square to the flat plate, in the plane of the
   member's axis and the flat plate's normal, centred on the axis, from
   the gap short of where the member's steel stops towards the joint,
   welded to the flat plate along its foot (both sides).
3. A **gusset** in the member's own plane on the back of its leg bolted
   (away from the flange), round its bolts with their end and edge
   distances and over the web's top, welded on the web (both sides); the
   member hangs under it, its outstanding leg towards the flange.

The member was **lifted** the least that keeps its corners (the
outstanding leg's toe among them) and its bolts' heads inside the angle
the gap clear of the flat plate, and **pulled back** (within the longest
pull-back) only so far that the web's foot, with its welds' room, stays on
the flange clear of its heel side (found on a private tower: a web past
the heel made the flat plate under it run into the angle's other leg).
Member size, work point and roll were never changed.

**Limits and checks, as built** (all on the safe side, or said):

- its axis offset (against the same member flat on a flat plate) at most
  the 40 mm the analysis takes (L20 item 2's limit), recorded for the
  estimated eccentricities; beyond, refused;
- the **web sized** so that its root carries the member's whole gross
  section at yield: under a force A·fy on the member's line, the part along
  the web shearing the root (parabolic, 1.5 times the mean), the part square
  to the flat plate pressing or pulling it, its moment about the root's
  middle bending it in its plane — the largest von Mises stress over 21
  points of the root's depth at most the web's yield strength (elastic;
  the area taken as t (b + h), at least the angle's gross area); as thick
  as the plates or thicker in half steps up to three times, at most 150 mm
  long (the program's value), its ends at least two fillet legs high;
- the gusset's bolts and both welds by the existing checks (the code
  plugin; the welds with the moments of the member's force about them);
- **NOT ON THE SAFE SIDE, said on a row of the joint checks**: the web's
  own section per load case — no code plugin export checks a plate's
  section in its own plane (a new export would change what OpenOHL sends a
  plugin); what made it safe: the sizing above, with the web's steel at
  least the member's and a plate's yield taken with the member's factor.

**Weighed** as L25 weighs the turns: only members whose `flange_turns`
row says neither turn helps; the tower laid out once with all of them
allowed a stand-off, a member passing where every joint it reaches is laid
out no worse and one better after writing (and no joint elsewhere worse
where a member turned otherwise meets one of its joints), then confirmed
together. Off by default (it changes the default layout), a tick in Lay
out joints, the detailing practice able to forbid it.

**Measured** (2026-11-25, kept privately): the eight private towers of
L21–L25 (6 852 joints), the base main (L25 kept) with the bundled ASCE
10-97 plugin built fresh and checked to load (the code's distances in
force), the same settings as L23–L25; the stand-off run on each tower file
the base laid out (its L25 rows in place: only the stand-off weighed).
The base reproduced L25's result exactly (4 253 joints whole, 15 268 ends,
8 196 plates).

| seven towers, 5 794 joints | base | stand-offs weighed |
|---|---|---|
| members weighed for a stand-off | — | 138 |
| … a stand-off kept | — | **0** (none written) |
| ends left with the outstanding leg into the flange | 252 | 252 |
| joints whole / member ends / plates | 3 613 / 12 924 / 6 812 | 3 644 / 12 960 / 6 829 (a run again, below) |
| the weighing's layouts, time | — | one more per tower, 4 411 s on the seven (under a heavy load of other work) |

The eighth tower's run ended without a result (stopped before its first
layout had ended; not traced, not measured). With no stand-off kept the run is
the base's file laid out again — the program then plans as main (no member
may take a stand-off) —, so the other rows' differences are those of **a
run again**: on one tower identical, on three of them 31 joints better and
6 laid out with as many ends on one more plate (each tower's same two
joints; not checked against main's own run again on those three, stopped
for time — an open question).

The ends tried, by why the stand-off did not take them (144 ends, by how
far their leg lies off the flange):

| why | under 5° | 5°–10° | 10°–20° | 20°–45° | 45° or more |
|---|---|---|---|---|---|
| the joint laid out no better with it (the plan without such plates kept) | 6 | 49 | 24 | 3 | — |
| the web too low for its welds (the gusset down to the flat plate) | — | — | 6 | 8 | 31 |
| the web longer than 150 mm, three plates thick | 8 | 2 | — | — | — |
| its axis more than 40 mm out | — | — | 2 | 2 | — |
| the web past the flange's heel side (pulling back does not help) | — | 3 | — | — | — |

**Why none passed.** Most of these ends lie in crowded joints: the joint
was laid out no better with the stand-off allowed — the plan without such
plates kept (L20 item 2 weighs them so; what stopped the plan with it is
then not recorded) — at about six in ten of the ends tried, most of them
5°–20° off (one traced on a private tower: the joint's
members already ran into each other as drawn; the stand-off did not change
that). Where the gusset is steep (most ends 20° off or more) it comes down
to the flat plate before the web can stand under it ("too low for its
welds"). Near the flange's plane (under 5°–10° off) the member's whole
gross section at yield, carried at the lever of a lifted member, needs a
web longer than 150 mm even three plates thick. A few would put the axis
more than 40 mm out. **Not kept**: the code was taken out again; the
members stay left for a hand detail as after L25.

**Next** (an open question): a lighter web is possible only with a check
per load case (the member's actual force, not its gross section at yield)
— a code plugin export for a plate's section in its own plane (additive,
asked first) — and the crowded joints need their members' places solved
first (L11's *Solve the clashes*), not a new part.

## A run again on a laid-out file (L27)

(Built 2026-11-25, in active development, not approved yet.) L26 found a
run again on a laid-out tower file not idempotent on three of eight
private towers: joints better, and on each of the three the same two
joints with as many ends on one more plate. That run again was made as
the first run is — the pieces in line and leg splice places proposed
*then* confirmed first. Traced to three causes:

- **The run's turns bring more pieces within the 2° of one part.** L19's
  weighed turns and L25's half and quarter turns change rolls; after the
  run some pieces in line, more than 2° apart before, are within 2° of
  their neighbours and are proposed one part (seven on each of the three
  towers). Confirmed, the joints they pass through lose those ends (they
  run on through), which reads as "better". That is a new input — the
  user's confirmation (D15), never the run's —, not the run: the first run
  cannot reach it, as the proposals are read before the turns.
- **A defect in confirming: a piece confirmed onto a part already one
  turned with its new partner alone.** Confirming wrote the two pieces the
  roll half-way between them; the pieces already one part with one of them
  (given `continuous`) kept the old roll, so that part was turned apart by
  up to half the 2° — and the core reads pieces one part only with the same
  roll: the part was silently two pieces again (the user's earlier
  confirmation undone; each piece then ends at the joint — on the safe
  side, but not what was confirmed), and the joint between them laid out
  otherwise (the "one more plate"). **Fixed:** a chain confirmed takes in
  the pieces already one part with any of its pieces; all get its mean
  roll ([above](#pieces-in-line-one-part-confirmed-j9)). (Tried too and
  measured worse: the part keeping its roll — the roll most of its pieces
  have — and only the pieces confirmed now turned to it.) Tested on an
  invented line in three pieces (two one part, the third turned 1.5°):
  confirmed, all three one roll, one part throughout, and a run and a run
  again give the same file; the test fails without the fix.
- **In the run itself: members the kept turns leave pointing into the
  flange.** L25 weighs the members the run leaves with an outstanding leg
  pointing into the flange; the turns it keeps change the layout of their
  joints, and other members (laid out before, so not weighed) may then be
  left so. Only a run again weighed them: their rows written (none kept on
  these towers), the run again as long as a weighing. **Fixed:** they are
  weighed in further passes of the same run until a pass finds none (three
  passes at most, `FLANGE_PASSES`; members still left after the last are
  said in the notes).

**Measured** (2026-11-25, kept privately; the eight private towers, 6 852
joints, and the setup L25 and L26 measure — Orient angles' turns weighed,
the pieces in line and leg splice places confirmed before the first run,
no bend check; the base the first run L25 and L26 measured; the bundled
ASCE 10-97 plugin built fresh and checked to load before every run):

| | joints whole | member ends | plates | joints better / worse |
|---|---|---|---|---|
| base, first run (eight towers) | 4 253 | 15 268 | 8 196 | — |
| a run again on its file, nothing confirmed (eight towers) | 4 253 | 15 268 | 8 196 | 0 / 0 |
| … and a run again on that (eight towers) | 4 253 | 15 268 | 8 196 | 0 / 0 |
| three towers, base | 1 915 | 6 396 | 3 243 | — |
| … confirmed again, run again, before the fix | 1 945 | 6 432 | 3 261 | 30 / 6 |
| … the same with the fix | 1 921 | 6 393 | 3 222 | 30 / 18 |
| … with the part keeping its roll (tried, not kept) | 1 927 | 6 384 | 3 222 | 18 / 12 |

- **The run alone is idempotent in its joints**: on its own result
  (nothing confirmed in between) every joint of the eight towers is laid
  out as before. The file differed only on four towers, by one or two
  `flange_turns` rows (the members the kept turns left pointing into the
  flange, weighed by the run again; none kept), and that run again took
  about as long as the first run's weighing (4 000–5 250 s against 55–1 200
  s where there was nothing more to weigh). With the passes the first run
  weighs them: a run again on that result is the same file, byte for byte,
  on all eight towers.
- **The first run is unchanged by the fix to confirming**: the files it
  lays out (after the confirmations) are byte for byte the same on all
  eight towers; on the smallest tower the first run's file is byte for
  byte the base's.
- **Confirmed again, then run again**: with the fix the two joints of each
  tower are laid out as before (no more plate), the part's pieces one roll;
  the joints the newly confirmed pieces pass through, or whose pieces turn
  with them (by up to about 1°), change either way — more joints worse than
  before the fix, where the part was silently two pieces and its laid-out
  pieces were not turned. A user's confirmation changes the steel; the run
  then lays out what is confirmed.

## Solve the clashes after the run, and the joints left by reason (L30)

(Built 2026-11-26, in active development, not approved yet. **Decision
(2026-11-26):** *"Okay go ahead with the second run then and also setup ways
to study the latest joint and lay them out. The goal is not to reach 100%
but not far off so that a human can relatively quickly check the missing
joints"*. L27's question 4. The code: `solve_pass`, `left_reasons`,
`LayoutSettings::solve_left` (off by default), `LayoutRun::solved`, the
command line `ohl-structure-layout`; the application's Lay out joints.
**No format change**: the pass writes the fields, plates and record rows a
run writes.)

### The pass after the run

`LayoutSettings::solve_left`, off by default, a tick in Lay out joints.
After the run — its weighed turns (L19), L25's passes included — every
joint the run left not whole (written with member ends left for a hand
detail, or not written though the layout had ends there) is given to
[Solve the clashes](#solve-the-clashes-an-end-moved-to-pass-the-flange-on-a-plate-both-faces-of-one-plate-a-leg-turned-against-its-joints-l11),
one joint after the other in the run's order, each on the file as the
joints before it left it. It tries what the window tries, less what is the
user's to decide: **no proposal confirmed** (pieces in line one part, a
leg splice: D15), **no leg or chord turn proposed**, values given by hand
replaced only where the run replaces them. A way is **taken** only where:

- the joint is **better on every count**: no more clashes, no more other
  problems and no more members left for a hand detail than the run left,
  and fewer of one (the window takes the fewest clashes first; the pass
  asks more — never worse in any of the three);
- **every joint around** (the other joints of the members meeting there)
  has no more clashes and other problems, **joint by joint** (the window's
  guard sums them);
- it changes **no value given by hand** (a field of a member end the
  layout record does not keep as the layout's; a roll the designer gave,
  unless the run replaces values given by hand) and turns no member whose
  roll a weighing of the run set (L19, L25);
- and, as the window refuses anyway, it pulls back no leg nor member
  running on, turns no leg, changes no section, moves no end (work point).

Of the ways that pass, the one with the fewest clashes, then problems,
then members left is taken. **Every turn and move is said**: the run's
notes give, per joint solved, the way, the counts before → after and its
marked effects ("MARKED (it turns or moves steel: check it): …" — a
member turned about its axis, an end moved sideways, an eccentricity the
analysis takes); the run keeps the joints solved with all their effects
(`LayoutRun::solved`). The values it writes are recorded as the layout's
(the ends' fields, the members turned with their roll before), so that a
later run takes them out first, lays the joint out as the run does and
solves it again: **a run again on the result gives the same file**
(tested on an invented tower; measured below).

Conservative: a joint the pass only **fixes** (the ends left as they
were, their clashes or problems fewer) stays **not whole** — its members
left are still for a hand detail, each with the run's reason. A joint is
counted whole after the pass only where it is laid out with no member left
and no clash, as a run counts it.

### The joints left by reason

`ohl_structure_link::left_reasons`: the type `LeftReason`,
`LeftReason::of(words)`, `joints_left(text)` from a laid-out file's
record, `joints_left_of_run(run)`, `counts`; the command line's
`ohl-structure-layout left`. The layout says for every end it leaves why;
the words are sorted into seventeen classes (fifteen for an end left; two more since L34 for a joint
written that is not whole: [honest counts](#honest-counts-step-1)), each with what a person
checking the joint looks at:

| Class | The layout's words | What to look at |
|---|---|---|
| clash | laid out, it would run into another part | the two parts named |
| not-fit-after | laid out, what it bolts onto would then not fit | detail both together |
| leg-off-flange | its leg off the flange, no turn lays it flat; no bent or welded plate fits | the roll, a bent plate, a hand detail |
| axis-out-of-face | its axis out of the flange's face by more than a bent plate takes | the plane it lies in |
| leg-into-flange | its outstanding leg points into the flange | the roll (turns weighed), a stand-off |
| inner-face | on the inner face, towards the angle's other leg | the face, the turn |
| bolts-off-flange | its bolts do not all land on the flange (built up, splice cover) | a plate across |
| plate-runs-into | its plate would run into another part | the plate's outline |
| pull-back | more pull-back than the longest | a longer pull-back, a shift |
| too-short | too short for its bolts | fewer or smaller bolts |
| partner-left | a member left would lose a bolt | the member beside it first |
| bolts-join-nothing | its design data's bolts drawn where it bolts onto nothing | the member's data |
| given-by-hand | a value given by hand keeps it | keep or replace it |
| form | a form the layout does not make here | by hand |
| plate-not-held | (L34) written, but nothing holds a plate there | the plate's own bolts onto the member it lies on, the end lapped instead, or by hand |
| clash-left | (L34) written, but parts still run into each other there | the two parts named: Solve the clashes, a level offset or a filler, by hand |
| other | none of the above | the words |

The classes are read from the words (the layout's own, unchanged); every
class's words are tested against the texts the layout builds, and on
invented towers every reason a run gives has a class. A joint's main
class is the class most of its ends left have.

### How flat an end naming nothing lies, measured on what it is planned onto

`LayoutSettings::host_flat`, **on by default** (off: as before). The
joint details measure how flat an end's leg lies only on the member it
names (`onto`, given or worked out); an end naming nothing had no such
measure, and the planner — which plans it onto the member running through
the joint — took it as lying flat. Laid out so, an end whose leg lies
several degrees off that member's flange was bolted flat onto it (more
than the decided 2°, never said), or, where its axis ran out of the
flange's face, left with *its axis runs n° out of the face* though a bent
plate or a plate in its own plane takes such an end. Now such an end has
how far its leg lies off measured on the member it is planned onto, as
the joint details measure it on a member it names (the flange whose face
runs most nearly along it, of two alike the nearer): off by more than the
2°, it goes the way of every end off its flange — a turn where one lays it
flat at both its ends, a plate bent by as much, a plate in its own plane
(each with its own limits and checks, unchanged), else a hand detail with
why. **On the safe side**: no end is bolted flat that lies more than 2°
off what it bolts onto; nothing new is assumed (the plates and their
offsets are the ones the layout makes for every end off its flange).
Tested on an invented K-brace (an end 30° off naming nothing: onto a plate
in its own plane, as when it names the leg; off: as before).

**Measured** (2026-11-26, kept privately; the eight private towers,
6 852 joints; the base a run on L27's laid files, nothing confirmed, as L27
measured it (4 253 whole on all eight); the bundled ASCE
10-97 plugin built fresh and checked to load before every run):

| | joints whole | member ends | plates | joints better / worse |
|---|---|---|---|---|
| base | 4 253 (62.1 %) | 15 268 | 8 196 | — |
| measured on the planned host | 4 238 (61.9 %) | 15 331 | 8 350 | 130 / 70 |

**Fifteen joints fewer whole, and that is the safe side**: 51 joints are
no longer whole and 36 are newly whole. Of the 70 joints worse, 59 lay out
fewer ends: at 56 of them an end that was bolted flat **lies 2° to 20°
off** the member it bolts onto (44 of them 2° to 5°) and is now left with
why — before, it was laid out off the decided 2°, never said; 3 have a
welded plate's flat plate running into another member; 11 lay out as many
ends on one more plate. The ends left with *its axis runs n° out of the
face* (928) are now measured as lying off the flange (the class
*leg-off-flange*, 1 347 → 2 180 ends) — the reason a person reads is now
how far off and which plate does not fit. **Slower**: the newly found ends
whose outstanding leg points into the flange are weighed by L25 (21 to 62
members per tower, a half or a quarter turn kept for 72 of 284 on seven
towers), so a run takes 4 to 9 times as long (on the same loaded machine
at the same time: 1 414 → 5 913 s and 1 467 → 6 201 s on two towers,
2 258 → 14 995 s on a third); the smallest tower (no such end) is
unchanged, byte for byte.

### L20's guard per end: tried, not kept

About 500 ends on the eight towers are left with *its axis would lie n mm
farther out of the flange than on a flat plate (more than a plate's t
mm…)*, most within the 40 mm the analysis takes for a plate in its own
plane (L20 item 2). Taken first to be L20's guard (a joint laid out with
fewer ends after writing with such plates than without is planned again
without them, the whole joint), the guard was tried dropping the offset
only for the ends the joint left after writing, then the whole joint.
**Measured: no change** — on three of the eight towers the files byte
for byte the same (stopped there); traced on the smallest tower, the
guard never had such a plate to drop at those joints: there the plan
with the offset lays out as many ends on as many plates as the plan
without it, and L20 item 2 keeps the plan without on a tie (in each of its
plans of those five joints). The words are the plan without's; with the
offset the joint lays out no more ends.
**Taken out again**, no change to the program; an open question
(below).

### Measured: what is left for a person (2026-11-26)

On the eight private towers (6 852 joints; kept privately), the run as
L27 left it lays **4 253 joints out whole (62.1 %)**; 487 have nothing for
the layout (no member end it lays out); **2 112 are left for a person**.
Their main classes (the class most of a joint's ends have): leg off the
flange 662, axis out of the flange's face 546, a clash after laying out
308, a plate running into another part 152, bolts joining nothing 137,
bolts off the flange 81, not fitting after 61, the inner face 53, more
pull-back than the longest 40, too short 38, a member left losing a bolt
30, a form not made 4, other 0. With the flatness measured on the planned
host (above) the axis-out-of-face class empties into leg-off-flange.

**The pass** (Solve the clashes after the run):

| | joints tried | solved | now whole | no clash left after | clashes at the joints solved | s per joint |
|---|---|---|---|---|---|---|
| the smallest tower, every joint left | 42 | 36 | 2 | 15 | 202 → 85 | 21 |
| four large towers, every eighth joint left (on the planned-host files) | 161 | 109 | 0 | 10 | 1 368 → 814 | 82 |
| one large tower, its first 40 joints left | 40 | 32 | 0 | 5 | 404 → 210 | 113 |

- It **clears clashes** (about 40 % to 60 % fewer at the joints it solves;
  other problems and members left a little fewer), but it **rarely makes a
  joint whole**: the joints left are mostly left for reasons a clash
  solution does not touch (a leg off its flange, its axis out of the
  face, bolts joining nothing). On the large towers about seven joints in
  ten are solved, none whole.
- **Marked** (a member turned or an end moved): 1 joint on the smallest
  tower, 9 of the 109 on the large ones — each said in the notes.
- **A run again gives the same file**: on the smallest tower, with and
  without the planned-host flatness (the pass's file also the same across
  the two builds).
- **Time**: about 20 s per joint left on a lightly loaded machine, 80 to
  110 s on a heavily loaded one (four to ten jobs on ten cores) — on a
  large tower with 270 to 340 joints left, **hours**. Full runs of the pass
  on the large towers did not finish within six hours on the loaded
  machine; they were measured on samples (above).
- **What the person checks**: the joints left, class by class, with the
  layout's words (`ohl-structure-layout left`, the review list) — about
  three in ten of a tower's joints on these towers.

## The joints left, for review (L31)

(Built 2026-11-26, in active development, not approved yet; **Decision (2026-11-26):** *"setup ways to study the latest joint and lay them out. The
goal is not to reach 100% but not far off so that a human can relatively
quickly check the missing joints"*;
[user guide](../user-guide/joint-review.md).) Nothing here lays out or
checks anything: the list is read from the structure file
(`ohl_structure_link::joint_review`).

- **Counted**: the joints where two or more members meet, and any other
  joint the layout record names. **Whole**: in the record's laid-out
  joints and not among its joints needing a hand detail. **Left**: every
  other — laid out in part, not laid out, or with no reason recorded (the
  layout found nothing it could lay out there, or no run asked it; listed
  last, so that the counts add up to the joints counted).
- **The reasons** are the record's, per joint one text of its members'
  reasons joined by "; " (as Lay out joints and Joint details show it),
  split again per member: at a "; " outside brackets where the next reason
  begins with a name and ":" or with "laid out:".
- **The groups**: one reason, one group, decided in one function
  (`reason_group`) — today from the reasons' words, in the order of the
  causes counted [above](#what-leaves-an-end-for-a-hand-detail) (a leg
  splice, bolts joining nothing, out of the flange's plane, the leg bolted
  not flat, a built-up member), then room in its kinds (a clash or a check
  after writing, a plate into steel, the pull-back, a member left as it is,
  no room on one plate, too short), then any other. A joint is in the
  group of its first reason in that order. When the layout gives its own
  classes of reasons (O44 L30), that function's body becomes one line
  calling them; the list, the window and the command line follow.
- **The tick**: `reviewed` on the joint's `[[node]]` (structure file
  version 29) holds a stamp of the joint's layout when it was ticked — a
  64-bit FNV-1a hash of the joint as written: its own table, the members
  meeting there (place, section, roll, design data) and their joints'
  places, its connections, plates and splices, and what the record says of
  it, each value in one canonical text (spacing, comments and the order of
  keys not counted). The joint reads as reviewed only while its layout
  gives the same stamp, so **any change of its layout clears the tick**
  (a run, an edit followed, a value changed by hand, Solve the clashes),
  without the layout's code knowing of ticks. A change elsewhere (another
  joint, a member's buckling length) keeps it. **NOT ON THE SAFE SIDE where
  a tick is taken for a check**: what is left out — a ticked joint is still
  not laid out by the program where it was left, and the layout's checks
  after writing (the clash check, bolts within their edge and end
  distances, holes not overlapping) never ran on what was detailed there
  by hand; why it can be unsafe — the tick takes the joint out of the
  list's "to go", so a joint ticked too early hides a clash or a bolt too
  near an edge from the reviewer; what makes it safe — the tick changes no
  check: Joint details' problems, the clash colours and the analysis' joint
  checks read the joint as written, ticked or not, and a joint is to be
  ticked only once Joint details shows no problem the reviewer has not
  accepted.
## The turns the far-out welded plates change, decided with and without them (L28)

(L23's question 3, the decision "use recommendations for l23 to l25" of
2026-11-25; roadmap O44 L28: built on its own, reported.
Built 2026-11-26, in active development, not approved yet. The layout
record gains a list, `own_turns`; no version change.)

**Why.** L20 item 2 lays an end out on a plate in its own plane welded to
the flat plate even where that puts its axis up to 40 mm farther out (the
offset recorded for the analysis). The run chooses its half and quarter
turns (steps 2b, L3b) and L10's other faces by counting the ends its plans
lay out at all the member's joints — with those plates in the counts. An
angle has one roll along its whole length, so such a plate can make a turn
look better at one joint while another joint of the same member loses an
end (L20 measured 22 such joints on four private towers), or make a better
turn look worse. Choosing every turn without them (L23) was worse overall:
the welded plates gain mostly *through* turns.

**What the run does** (`ohl_structure_link::own_turns`,
`LayoutSettings::own_turns_weighed`, on by default):

1. after the run (and L19's weighing of Orient angles' turns), the tower is
   laid out once more with those turns chosen **without** the far-out
   welded plates (`LayoutSettings::turns_without_own`, L23's variant: the
   joints then planned with them where the rolls let them, as always);
2. every member whose roll that changes — *a turn the welded plates
   change* — is decided over **every joint it reaches**, after writing, as
   L19 weighs Orient angles' turns: the roll chosen **with** the plates is
   kept only where each of those joints is laid out no worse than without
   them and one better (more member ends, as many on fewer plates, or whole
   where it was not), and no joint elsewhere is worse where a member turned
   otherwise meets the member's joints; else the roll chosen **without**
   them — on a tie too (the plates would then put an offset into the
   analysis for nothing: L20's tie rule);
3. the rolls without them are held and the tower laid out with them; the
   members kept with the plates are weighed again there, until every one
   still helps (at most four layouts more, `WEIGH_ROUNDS`; none kept with
   the plates where they do not agree by then);
4. **in passes**: a roll held without the plates changes the layout of its
   joints, and the turns chosen without them may then write another
   member's roll otherwise — decided in a further pass on the file so
   settled, until a pass holds no roll (three passes at most,
   `OWN_PASSES`; members left after the last are said). Without the passes
   a run again on an invented body found one more member to decide; with
   them a run again changes nothing (tested); and with L25's half and
   quarter turns in rounds: where L25 turns a member, both are made again
   on the file so settled (three rounds at most, `ROUNDS`) — with item 2
   on, a run again otherwise decided more on an invented body;
5. each member decided is said in the run's notes — both rolls, its
   joints' member ends and plates either way, which roll was kept and why
   ("… the roll without them kept (joint(s) … laid out worse with them);
   held by later runs") — and recorded in the layout record's `own_turns`.
   A roll kept without the plates is held by later runs (never turned
   again, as L25's turns); a row still the member's is not decided again,
   so a run again on the result changes nothing. Members one part with
   another (their rolls stay alike) were not decided (they kept the roll
   chosen with the plates, said); since L32 a whole part is decided at
   once ([below](#a-whole-part-decided-at-once-l32)). Then L25's half and
   quarter turns are weighed on the file so settled.

**Not on the safe side?** The weighing chooses between two rolls the run
would write anyway; it changes no member's size, work point or what is
checked. Where the roll without the plates is kept, fewer ends may lie on
far-out welded plates — fewer offsets for the analysis to carry (said NOT
ON THE SAFE SIDE where the analysis does not take them, as since L20).

**Measured** (2026-11-26, kept privately; the eight private towers' files
L27 laid out, laid out again — the run L28 adds to — with the bundled
ASCE 10-97 plugin built fresh and checked to load before every run; the
base the same run without L28, every joint as L27's; the machine shared
with other work, load 100–160, so the times are rough):

| | towers | joints whole | member ends | plates | joints better / worse |
|---|---|---|---|---|---|
| item 1 alone (the turns decided) | three | 1 110 → 1 110 | 4 535 → 4 539 | 2 555 → 2 563 | 4 / 0 |
| item 2 alone (a plate bent once, below) | seven | 3 618 → 3 629 | 13 135 → 13 170 | 7 110 → 7 192 | 36 / 12 |
| **both, as built** | seven (5 882 joints) | 3 618 → 3 627 | 13 135 → 13 177 | 7 110 → 7 193 | 72 / 21 |

- With both on, **131 members decided** on the six towers where any
  differ (the smallest has none): the roll with the welded plates kept at
  65, without them at 66; in passes — the second and third pass decided 2
  to 4 members each; on one tower the third pass still held one roll (said
  in its notes: a run again may decide more there).
- **9 to 17 members per tower one part with another** whose roll the
  plates change are not decided (said): their rolls stay alike, so the
  whole part would have to be decided at once — an open question.
- Against the base, both lay out 72 joints better and 21 worse (+42
  member ends); item 2 alone on the same seven towers 36 better and 12
  worse (+35): the decisions add joints better and some worse — among them
  those the approved rule gives up (a roll kept without the plates where
  with them its joints were better at one and worse at another, or alike).
- **Time**: the layout of the tower once more with the turns chosen without
  the plates, one to three layouts more where members are held, a pass
  more each time a roll is held — on these towers two to six layouts more
  (said in each run's notes with their seconds). The measured times say
  little under the machine's changing load (item 1 alone: 3.4 and 6.7
  times as long as without on two towers). Paid on every run (a run again
  too: at least one layout more), as the welded plates' effect on the
  turns can only be seen by laying the tower out both ways.
- **Item 1 alone** was measured on three towers only (the five others
  stopped by the runs' time limit under the machine's load); there it lays
  out 4 member ends more, 4 joints better, none worse. The eighth tower of
  *both* stopped likewise.

## A plate bent once carrying its axis offset (L28 item 2)

(L23's question 5 — the joggle dropped, instead a plate bent once carrying
its axis offset into the analysis up to 40 mm as the welded plate does,
measured first; the decision "use recommendations for l23 to l25" of
2026-11-25. Built 2026-11-26, in active development, not approved yet. No
format change: the record's `axis_out` mark on a bent plate too.)

**Why.** A plate bent from the flat plate by an end's few degrees (L3, up
to 20°) was laid out only where the end's axis then lies at most a plate's
thickness out of (or nearer) the flange; beyond, the plate welded in the
end's own plane (step 4) is tried, which L20 item 2 lets put the axis up to
40 mm out, the offset recorded for the analysis. The fabrication order puts
one bend before a weld. The two offsets agree within about a millimetre
(the offset is the leg's own slope, not the plate: L23), so a bent plate
gains only where the welded plate does not fit (its seam, its flat plate,
its member's steel in the seam's room) — or where the practice makes no
welds.

**What changed** (`LayoutSettings::bent_offset_analysed`, on by default;
only with `own_offset_analysed`):

- a plate bent once may put its member's axis up to `own_out_max` (40 mm,
  **the program's value, not a standard's**, L20's) out of or nearer the
  flange; farther, a hand detail as before, said;
- **only where no plate welded in the end's own plane fits**: among the
  plates an end off its flange can take, such a bend is ranked after the
  welded plate (a bend within a plate's thickness keeps its place before
  it, as since L3);
- the offset is recorded with the plate (the record's `axis_out=<mm>`
  mark, its size) and carried into the analysis as the welded plate's —
  the estimated eccentricities take it whole and of either sign in its
  member's own check; without them, or at level 4, the run says **NOT ON
  THE SAFE SIDE** with how many such plates (welded or bent) and the
  largest offset;
- weighed per joint as the welded plates are (L20 item 2: the plan with and
  without them, the better kept, a tie without; after writing, a joint laid
  out worse than its plan without them planned again without them).

**Measured first, two forms** (2026-11-26, kept privately; the eight
private towers' files L27 laid out, laid out again with the bundled
ASCE 10-97 plugin built fresh and checked to load before every run; the
base the same run without the step — every joint as L27's):

| | towers | joints whole | member ends | plates | joints better / worse |
|---|---|---|---|---|---|
| bent first (before the welded plate; tried) | five | 2 427 → 2 432 | 9 100 → 9 114 | 5 032 → 5 065 | 26 / 18 |
| bent only where no welded plate fits, the same five | five | 2 427 → 2 434 | 9 100 → 9 125 | 5 032 → 5 089 | 26 / 9 |
| bent only where no welded plate fits (**kept**) | eight (6 852 joints) | 4 253 → 4 266 | 15 268 → 15 316 | 8 196 → 8 308 | 49 / 14 |

Bent first, such plates took the welded plates' places (on two towers 76
of 103 welded plates became bent ones) and the joints around lost more
ends than they gained there; ranked after the welded plate the bends take
mostly ends nothing else took: on the eight towers 65 more bent plates, 49
more plates with an offset recorded, 7 fewer welded ones; 48 more member
ends, 13 more joints whole. The 14 joints worse (5 with 7 ends fewer, 9 with
as many ends on one or two more plates; the same few joint kinds on several
towers) lie where an end laid out on such a plate changes the plan of its
neighbours: an open question (as L20's welded plates left some).
**Time**: a run about as long (within the spread of the machine's load);
on one tower a member then left with an outstanding leg pointing into the
flange was weighed by L25 (four layouts more, a half turn kept).

**Not on the safe side.** As for the welded plate (L20 item 2): the offset
is analysed only with the estimated eccentricities at level 3; otherwise
said on every run — its moment is missing, so those members' usage can be
too low; at level 3 turn *Estimated eccentricities* on; at level 4 not
modelled yet — check those members by hand. The bend itself is checked as
every bent plate's (L3's bend row; the measurements ran without the bends'
checks, as L25–L27 did).

## A whole part decided at once (L32)

(L28's question 3, the decision "Okay with recommendations go ahead" of
2026-11-27; roadmap O44 L32. Built 2026-11-27, in active development, not
approved yet. No format change: the layout record's `own_turns` gains a
row for every member of a part.)

**Why.** L28 decides each member whose roll the far-out welded plates
change over every joint it reaches — but left the members one part with
another (written `continuous`: a leg's or chord's run, a bracing through a
joint) with the roll chosen with the plates (9 to 17 such members per
tower on the private towers): deciding one piece of a part alone could
turn it apart from the others.

**What the run does** (`ohl_structure_link::own_turns`, with
`LayoutSettings::own_turns_weighed`): the members one part with each other
— joined by `continuous` connections in the file or in either layout —
form one candidate, as L19 weighs a run in line (one candidate, all its
members turned as one, `weighed_turns::TurnCandidate`): its reach is every
joint any of its members reaches; L28's rule unchanged — every member at
its roll chosen with the plates only where each of those joints is laid
out no worse than with every member at its roll chosen without them and
one better, and no joint elsewhere worse where a member turned otherwise
meets them; else every member at its roll without them, held by later
runs (a tie too). Never some pieces one way and some the other; the
rolls either way are the ones the run writes — where the pieces' rolls lie
more than 2° apart along the part (`PART_ALIKE_DEG`, J9's 2°), the notes
say so ("not alike along the part: … apart"; see the measurement). Each part
is said once in the notes ("…, …: one part, decided at once (O44 L32):
…", both rolls of each member where they differ, the
joints' ends and plates either way, which kept and why) and every member
gets its row in `own_turns` (the same kind). A part with a member reaching
a joint the run does not lay out (a run on some joints only) is left with
the roll chosen with the plates, said. Tested on an invented body: a
decided member split into two pieces in line written one part — both
decided together, each kind once, a run again the same file.

**Not on the safe side?** As L28: the weighing chooses between two sets of
rolls the run writes anyway; no member's size, work point or check
changes.

**Measured** (2026-11-27, kept privately; the eight private towers' files
L27 laid out, laid out again with the default settings — L28's weighing
on — with the bundled ASCE 10-97 plugin built fresh and checked to load
before every run; time as CPU time; 6 852 joints; the base the same run
on today's program before L32):

| | joints whole | member ends | plates | joints better / worse | CPU time |
|---|---|---|---|---|---|
| base (before L32) | 4 235 | 15 382 | 8 446 | — | 12 855 s |
| a whole part at once (A alone) | 4 234 | 15 367 | 8 392 | 25 / 16 | 12 939 s (+0.7 %) |
| **L32 as built** (A, L1's guard's fallback taken back, the 5 mm scan) | 4 234 | 15 450 | 8 479 | 105 / 21 | 13 228 s (+2.9 %) |

- **59 parts decided** on six of the eight towers (A alone; 64 with the
  whole of L32; parts of two members; 26 kept at their rolls with the far-out plates, 33 held at
  their rolls without them); the run lays the tower out no more often
  than before (a part is one candidate among the others).
- A alone lays out 25 joints better and 16 worse (15 member ends fewer,
  54 plates fewer): deciding a part's pieces together changes rolls L28
  left as the run wrote them, and L28's approved rule (the roll with the
  plates kept only where every joint is no worse and one better; mixed
  cases and ties without them) then gives up some joints the run's own
  rolls laid out better. **Found on the way**: the run itself writes the
  pieces of a part with rolls 180° apart (one piece half-turned alone: the
  run's half and quarter turns and L10's other faces choose each member's
  roll by its own joints) — 33 of the 59 parts with the far-out plates, 14
  without them; 24 of the parts kept so. Where a part held at its rolls
  without the plates brings them alike again, ends the run had laid out
  with the pieces apart are lost: the 8 joints worse on the two tension
  towers of one design are all of that kind. Pieces of one part turned
  apart cannot be built as one piece — an open question (turn a part as
  a whole in the run's own turns).
- With the whole of L32 (the guard's fallback taken back, item B; the
  5 mm scan, item D) the run lays out 68 member ends more than before L32,
  105 joints better and 21 worse, in 2.9 % more CPU time.

## Item 2's joints laid out worse, traced (L32)

(L28's question 6, the decision "Okay with recommendations go ahead" of
2026-11-27; roadmap O44 L32 item B. Built 2026-11-27, in active
development, not approved yet.)

L28 item 2 (a plate bent once carrying its axis offset, only where no
welded plate fits) laid out 14 joints of the eight private towers worse
(49 better). Traced again on today's program (the same towers, item 2 on
and off, L28 item 1 off as when it was measured):

- **A bracing's half turn** (two joints on each of the three suspension
  towers of one design, mirrored; one joint on a fourth tower): the member
  is turned half a turn because at its *other* joint the far-out bent plate
  lays out an end with the turn — counted in the turn's choice — and at
  this joint the turn leaves it, another end taking its place on two more
  plates (as many ends, one plate → three). A turn the far-out plates
  change: in the default run L28 item 1 decides it with and without them
  over every joint the member reaches (L28's run with both items on had
  none of these joints worse).
- **A piece of a part half-turned** (two joints of one tower, mirrored):
  the same, for a piece written one part with the next — its turn changed
  by the far-out plates while L28 item 1 left parts undecided. Decided now
  as a whole part ([above](#a-whole-part-decided-at-once-l32)).
- **L1's guard falling back worse** (five joints on the two tension
  towers of one design): with item 2, the joint's plan *as today*
  (without L1's choices of what an end bolts onto) counts an end on a
  far-out bent plate; written, the clash rounds take ends back, so the
  joint lays out fewer ends than that plan and L1's guard plans it again as
  today — which, written, lays out fewer still (three ends → one); L20's
  guard then plans it without the far-out plates, still as today (one
  end). Each guard compares the joint written against a *plan*, never
  against what the joint laid out before the guard. **Fixed**
  (`LayoutSettings::guard_taken_back`, on by default): a joint L1's guard
  planned again as today that then lays out worse than before the guard
  (fewer ends, or as many on more plates) is taken back to its plan before
  the guard, L1's choices written again, and not guarded so again. A
  first form (L1's guard skipped where the joint met L20's reference) laid
  out one joint worse on one tower and was replaced.

**Measured** (2026-11-27, kept privately; the eight private towers' files
L27 laid out, laid out again without L28 item 1 — as item 2 was measured
— with the bundled ASCE 10-97 plugin built fresh and checked to load
before every run; time as CPU time; 6 852 joints): with the fallback taken
back, 4 246 → 4 247 joints whole, 15 379 → 15 447 member ends, 8 464 →
8 531 plates; **65 joints better, 2 worse** (one end fewer at each);
the run 11 % longer (6 384 → 7 111 s: the joints taken back are planned
and written once more). Against the same run with
item 2 off (four towers), the tension tower's three such joints are no
longer worse; the turn-caused ones stay worse in this run without item 1.

**Item 2 in the run as built** (the default run with all of L32, item 2
on against off, six of the eight towers — the two left out are of the
first suspension tower's design): 3 017 → 3 013 joints whole, 11 202 →
11 236 member ends, 6 183 → 6 256 plates, **42 joints better, 9 worse**
(L28 measured 49 / 14 without item 1). None of the traced kinds is left:
the half-turned bracings are decided by L28 item 1, the half-turned piece
by the whole part, the guard's fallback taken back. Left: on one tension
tower two joint kinds, each four times mirrored (8 joints, whole → not
whole, one end fewer), where item 1 decided a bracing's turn on a *mixed
case* (with the plates one of its joints better, the other worse) for the
roll without them — L28's approved rule — and that roll is not the one
the run writes with item 2 off (the other members' rolls differ there);
and one joint on another tower with one plate more. Both stay, said here:
the first is the approved rule's (L28's question 2), the second one plate.

## A fourth pass, measured (L32)

(L28's question 7, the decision "Okay with recommendations go ahead" of
2026-11-27; roadmap O44 L32 item C. Measured 2026-11-27, nothing changed.)

L28's passes (`own_turns::OWN_PASSES`) and its rounds with L25's turns
(`own_turns::ROUNDS`) stop at three. Measured on the eight private towers
(the default run): before L32 no tower's third pass held a roll any
more; with L32 as built one tower's did (said in its notes). There the
passes and rounds at four (a program built so for the measurement): the
fourth pass decided one member more — kept at its roll with the far-out
plates, so nothing held — and laid out every joint exactly as with three
(joints whole, member ends, plates and plate length the same), the run 7 %
longer (2 531 → 2 719 s CPU). On the other seven towers a fourth pass
never runs (their passes end earlier). **Kept at three**: the fourth pass
pays nothing measurable; the member it would decide is decided by a run
again (said in the notes).

## The pull-back and shift searches to 5 mm (L32)

(**Request (2026-11-27):** *"For the pull back value, maybe it's worth
pulling back more then bringing it back or using a bisection to find the
optimal value within 5mm more precision is not needed"*; roadmap O44 L32
item D. Built 2026-11-27, in active development, not approved yet.)

**Which searches.** The ordinary concentric cut is computed directly —
the least cut that clears the flange's heel, the bolts and the steel,
rounded up to the millimetre — with no search: exact, unchanged. Four
searches stepped a millimetre at a time over the pull-back or the shift
range, checking a place at each step:

- a bent plate's two holding bolts slid along the other leg until clear of
  its holes (J2b's follow-up, up to the longest pull-back either way: up
  to 600 checks);
- an end moved sideways when its concentric cut does not fit (the shift,
  up to the shift limit either way);
- an end going onto a plate moved sideways so that its bolts pass the
  flange within the pull-back (L11);
- an end of a face moved sideways to bolt directly instead of on a plate
  (L5).

(The search for a plate's own holding bolts' place inside its outline
steps 2 mm over the plate, not over the pull-back or shift range: left.)

**The forms** (`LayoutSettings::range_search`, `RangeSearch`;
`RANGE_PRECISION` 5 mm, **the decided value, not a standard's**):

- *a millimetre at a time* (before L32): from the nearest, the least that
  fits to the millimetre;
- *bisection* (the decision "pulling back more then bringing it back"):
  the far end first; where it fits there, brought back by halving the
  range until the place taken (always one checked and found to fit) is
  within 5 mm of one checked and found not to fit; where the far end does
  not fit, every 5 mm from the nearest. About eight checks instead of up
  to 300 per direction. Bisection takes *fitting once* as *fitting further
  out*: where something else is met further out (a hole, another member)
  it can take the far stretch — a longer slide or a larger shift than the
  least, still a place that fits;
- *a 5 mm scan*: every 5 mm from the nearest, the far end last; never
  skips a stretch that fits wider than 5 mm.

*On the safe side*: whatever the form, the place taken is one that was
checked and fits — an end never gets less clearance than it needs, and
the cut that follows a shift is computed as before (exact, rounded up).
A coarser form can only move a pair of holding bolts up to 5 mm farther,
or shift an end up to 5 mm more than the least (the shift an eccentricity
the analysis takes, as every shift) — or, by bisection where something is
met further out, take the far stretch. This is the only place where the
layout's computed values are coarsened, as allowed.

**Measured** (2026-11-27, kept privately; the eight private towers' files
L27 laid out, laid out again — a run without L28 item 1, so that only the
searches differ — with the bundled ASCE 10-97 plugin built fresh and
checked to load before every run; time as CPU time; 6 852 joints):

| form | joints whole | member ends | plates | plate length (largest extent, summed) | joints better / worse | CPU time |
|---|---|---|---|---|---|---|
| a millimetre at a time | 4 246 | 15 379 | 8 464 | 1 599.6 m | — | 6 384 s |
| bisection | 4 246 | 15 371 | 8 456 | 1 598.8 m | 2 / 2 | 6 316 s (−1.1 %) |
| **5 mm scan (kept)** | 4 246 | 15 391 | 8 478 | 1 604.5 m | 14 / 0 | 6 309 s (−1.2 %) |

- **Time**: the searches are a very small part of a run — whichever form,
  the run takes about as long (about 1 % less, within the spread of
  repeated runs). The aim of a quicker search is met per search
  (bisection: about 8 checks instead of up to 300 per direction; the scan
  up to 60), not in the run.
- **Bisection** laid out two joints worse (one joint kind, mirrored: an
  end moved sideways to bolt directly where the millimetre search had left
  it on its plate, so three ends lost their plate's host — five ends → one)
  and two better: not kept.
- **The 5 mm scan** laid out no joint worse and 14 better (12 ends more on
  two towers of one design, one joint kind repeated: a member laid out on
  a plate at a shift on the 5 mm grid where the least shift clashed after
  writing), plates 0.3 % longer in all. **Kept as the default**
  (`RangeSearch::Scan`): no joint worse than the millimetre search and the
  run no slower (the rule set for it: the faster form whose joints are no
  worse); the millimetre search stays selectable (`RangeSearch::Millimetre`).
  *On the safe side* as above: a shift or slide up to 4 mm more than the
  least, each place checked; the shift is carried into the analysis as
  every shift.

## The joint layout made physically sound (L34)

(Built 2026-11-28, in active development, not approved yet. **Request
(2026-11-28):** *"Can you please also review the physical aspects of the joint
layout so that what's done make sense"*; an engineering review of the
layout's results on eight private real towers followed, with ten questions
each with a recommendation; **Decision:** *"Go ahead with recommendations"*
([decision log](../development/decisions.md)). Built in steps, each
measured before the next. The capacity method of the review and of the
measurements here: ASCE 10-97.)

What the review found, in short: the joints bolted directly on big legs
look like what a detailer builds; most of the rest did not. About two
thirds of the laid-out ends sat on a gusset plate, three quarters of all
laid-out ends are one-bolt ends, and about two thirds of the plates were
bolted to nothing — where a detailer laps the end onto the flange and
bolts it. The reasons were all in the layout's own rules, not in the
towers.

### Honest counts (step 1)

(The code: `not_whole`, `LayoutSettings::whole_honest` — on by default —,
`LeftReason::PlateNotHeld`, `LeftReason::ClashLeft`,
`JointOutcome::whole`; the command line's `--whole-as-before`. **No
format change**: the layout record's `hand` rows get two more kinds of
words.)

**The rule before.** A joint the layout wrote counted as *laid out whole*
when no member end was left for a hand detail. That count took no notice
of two things the file itself shows:

- **a plate bolted to nothing.** A plate carries its members' bolts past
  the flange's toe or heel by design; what joins it to the member it lies
  on is its *own* bolts onto that member (`[plate.leg_bolts]`, L5o). Those
  are not given on a plate stopping short of the work point without room
  for them, on a built-up member, where two do not fit, or where a guard
  takes them back. Such a plate hangs on its members only: it passes no
  force into the joint, and a one-bolt member on it is a mechanism. The
  joint checks said so per plate ("NOT CHECKED, NOT ON THE SAFE SIDE: how
  plate … is held") — the count did not.
- **a clash left** between parts the run does not lay out there (a
  built-up member through a chord, pieces in line each drawing a bolt at
  the work point, two members running through one another in one layer).

**The rule now** (decision 10: a joint is whole *"not with an
unheld plate or a clash left"*). After the run — after Solve the clashes
and the second plates — every joint it wrote is looked at **as written**:
the joint details of the file after the run, the one clash check.

*A plate is held* when it, or a plate welded to it, bent from it or paired
with it (one part), has at least one of:

1. bolts of its own onto a member (`[plate.leg_bolts]`,
   `[plate.also_bolts]`);
2. a member whose end bolts are said to hold it (`held_by`, L14) and whose
   end is bolted onto it;
3. its place between a built-up member's angles (`between`, L15);
4. a bolt of a member on it that also passes through another member's
   flange — within that flange's width with its hole whole, along that
   member's steel, and no farther from the flange's face than the steel
   between them (the leg, the plate, the flange) and 5 mm (the program's
   tolerance for the drawing's seat, not a standard's): the plate is then
   a packing under a bolt that joins the two members;
5. every member end of the joint on it (at least two members): the plate
   is the joint itself, with nothing else to be held to.

A plate with none of these is said: *"nothing holds plate G3: … — D1 on
it passes no force into the rest of the joint"*. At a joint with no end
left, the clashes the joint details list there are said: *"a clash left: …
and … run … mm into each other"* (the first five one by one, the rest
counted in one more row — the program's bound on the record's length; at
a joint with ends left already the ends' own reasons say its clashes, and
only its plates are added). Both are added to the joint's reasons (the run's outcome and
the record's `hand` row): the joint is then **not whole** in the run's
counts, the run's notes ("honest counts (L34): …"), Lay out joints, the
review of the joints left and `ohl-structure-layout left`, under two new
reason classes — *plate-not-held* and *clash-left* — each with what a
person looks at. Nothing of the file's steel, bolts or plates is changed
by this: the counts and the record's reasons only.

**What it does not say.** Whether the holding bolts a plate *has* are
enough is the joint checks' question ([Joint bolt
groups](joint-groups.md)), not this one: a plate with one holding bolt
counts as held here. (Step 3 gives a plate as many holding bolts as its
members' bolts on the larger side.)

**Conservative.** The look can only take a joint out of the whole ones,
never put one in. Rule 4 reads the drawing's geometry with a 5 mm
tolerance along the bolt: a plate counted as held by it that is not is the
one way this count could be too kind — it is the reader's to check where
the joint checks say a plate's holding is not given.

**Measured** on the eight private towers (a run again on the files
oriented and laid out; ASCE 10-97):

| The eight towers (6 852 joints asked, 5 967 written) | Counted before | Counted honestly |
|---|---|---|
| Joints whole | 4 234 | **2 410** |
| of the 4 234: with a plate that nothing holds | — | 1 778 |
| of the 4 234: with a clash left | — | 142 |
| Plates (parts) that nothing holds, at all written joints | — | 4 462 of 8 499 plates |

(96 joints have both. The engineering review counted plates, by its own
look before this was built: 4 711 of 7 251 plate assemblies — a plate
with those welded to it or bent from it — fastened to nothing, 2 423 of
them at joints counted whole; rules 4 and 5 above count a packing under a
bolt through a flange and a plate that is the joint itself as held too.)
The look costs the joint
details of the file once more: about 2 s on a tower of about 1 000
joints, measured; the run itself took 15 to 45 minutes on these towers
when this was measured (before L35 made it faster).

### Lap first (step 2, decision 1)

(The code: `LayoutSettings::lap_first` — on by default —,
`LayoutSettings::lap_bolts_max` (2), `joint_layout::land_lapped`,
`cut_need_lap`, `EndPlan::lapped`, the record's mark `lap`. **Structure
file version 32**: a member end's `cut` may lie below 0.)

**What a detailer does, and what the layout did.** A light bracing or
redundant member is lapped onto the flange of the member it bolts onto:
its end runs across the flange to the heel or to the root fillet, and its
bolt goes through the flange on the usual back mark. The layout stopped
every end's steel at the work point — the point where the members' lines
meet, on the centroid line of the member bolted onto, which lies only
about 0.28 of the leg's width from the heel. Two consequences, both from
that one rule:

- an end **arriving over the heel** could never reach the flange: its
  steel stopped at the centroid line, its bolt beyond the heel — onto a
  plate;
- an end **leaving towards the toe** with its bolts farther along than the
  toe's edge distance allows could not be drawn back over the third of the
  flange between heel and centroid — onto a plate.

**The rule.** On a face that would go onto a plate because an end's bolts
do not land on the flange, each end that is

- not a leg (class rank diagonal, secondary or redundant),
- of at most `lap_bolts_max` bolts (the program's default 2: light
  bracing and redundants; not a standard's value),
- crossing the flange at more than about 15° (below it, sliding the end
  along its axis hardly moves its bolts across the flange: sine 0.26, the
  program's value),
- with no cut given by hand, lying flat on the flange (not on a bent or
  welded plate, not between a built-up member's angles, not on a splice's
  cover)

is **slid along its own axis** — pulled back, or its steel run *past the
work point* (a cut below 0) — until every bolt lies on the flange's band:

\\[ t + r + r_{nut} \;\le\; y_{bolt} \;\le\; b - e_{edge} \\]

(from the heel across the flange: the flange's thickness \\(t\\), its root
radius \\(r\\), the nut's corner radius \\(r_{nut}\\) — the nut and washer
clear of the fillet, never on it —, the leg's width \\(b\\), the edge
distance \\(e_{edge}\\) the bolt keeps from the toe) and on the steel of
the member bolted onto past where that starts by the end distance. Its
steel stays

- on the flange's side of the **heel** (on the inner face: of the **root
  fillet**, \\(t + r\\) and half the gap) — the corners of its square end
  too;
- for an end leaving the joint over the heel, not past the flange's
  **toe**;
- clear of the face's other ends as they lie, of the bolts already there
  and of the fixed steel, by the gap — everything the cut already kept it
  clear of;
- no farther past the work point than the longest pull-back.

Of the cuts that fit, the one that puts **the middle of the end's bolts
nearest the middle of that band** — about the usual back mark of the
flange (for a 100 × 10 angle and M16 bolts: between 36 mm and the toe's
edge distance) — is taken, to the millimetre. Where every end of the face
then lands (as it lay, or lapped), the face is **bolted directly: no
plate**. Tried before L5's sideways move and before a plate; where it does
not fit, as before. The clash check after writing sees the lapped end as
any other (an end that then runs into something is pulled back, or goes
onto a plate, in the run's rounds). L1's guard keeps its fallback: its
plain plan does not lap.

**Never silent.** Each lapped end is said in its joint's notes — *"D1:
lapped onto L2's flange (L34, lap first) — its steel run 66 mm past the
work point (onto the flange towards its toe, not beyond it), its bolt(s)
on the flange between the root fillet and the toe's edge distance: bolted
directly, no plate; its line still through the work point (not moved
sideways: no eccentricity added)"* — and marked `lap` at the end in the
layout's record; its `cut` is the layout's automatic value as any other
(a run again takes it out and plans afresh; turned off, the lap goes).

**The eccentricity: none added.** The end is slid **along its own line**,
which still runs through the work point: the member's force acts where it
acted before. Nothing is moved sideways, so no shift is written and
nothing new enters or is left out of the analysis — at level 3 and at
level 4 alike (level 4 reads the end's real sideways offset, its `shift`:
0 for a lapped end). What changes is only *where along that line* the
bolt sits: on the flange, off the centroid line of the member bolted onto
by up to the flange's band. That is the condition of every member bolted
directly onto a flange, lapped or not:

- for the **lapped member itself** the codes' rules for an angle bolted by
  one leg apply unchanged: ASCE 10-97 3.7.4.2 (the effective slenderness
  of a member with *normal framing eccentricity* at one or both ends, Eqs.
  3.7-6 and 3.7-7), 3.10.2 and 3.10.3 (tension on the net area of an angle
  connected by one leg at 0.9 F<sub>y</sub>: "eccentricity of load on
  angle members is provided for in Section 3.10.2"), 3.12 (in compression
  it "is provided for in Sections 3.7.4.2 and 3.8.3"). Its commentary
  C3.7.4 says what *normal* means: "the centroid of the bolt pattern is
  located between the heel of the angle and the centerline of the
  connected leg" — a statement about the member's **own** gauge, which
  lapping does not change. SIA 263: as [Angles bolted by one
  leg](sia263.md#angles-bolted-by-one-leg-the-eccentricity) gives it;
- for the **member bolted onto**, the force enters its flange at the bolt
  instead of at its centroid line. The component of the lapped member's
  force along that member then acts off its centroid by the bolt's
  distance from it across the flange (at most the flange's band), and out
  of its plane by the flange's own offset — as for every bracing bolted
  onto a leg's flange. **NOT ON THE SAFE SIDE, said here because it is
  true of every end bolted directly, before L34 too:** *left out* — the
  bending of the member bolted onto from the bolts lying off its centroid
  line (level 3 takes every member's force at the work point; level 4
  takes the ends' sideways shifts, not the bolts' places along the
  flange); *why it can be unsafe* — the leg's or chord's stress is larger
  by that moment over its section modulus, most where one heavy bracing
  frames in alone; *what makes it safe* — the codes treat it as the usual
  framing condition of a latticed tower for legs with bracing on both
  faces (ASCE 10-97 3.7.4.1 and Figure 3.2 give the leg's slenderness
  with the bracing framing in), a lapped end is light by this rule (at
  most two bolts), and the moment can be checked by hand from the bolt's
  place in the joint details where a single end's force is large.

**What is not built of answer 1.** The answer allows the end's work point
on the **gauge line** of the member bolted onto instead of its centroid
line — a move of the end sideways, which *is* an eccentricity (a shift,
read by the level 4 analysis). Sliding along the axis needs none and was
built first; the sideways move to the gauge line is left for the cases
sliding does not solve (two ends of one face that both want the place at
the work point — the shared bolt of answer 2), with its own measurement.

**Conservative.** The band is the layout's own landing rule (the nut clear
of the fillet, the toe's edge distance as the code plugin or the defaults
give it) — a lapped end keeps exactly the distances an end bolted directly
kept before. The steel never passes the heel or the toe. A lapped end is
checked by the joint checks as any end bolted directly (its bolt in single
shear through its leg and the flange: one shear plane, from the geometry).

**Measured** on the eight private towers (a run again; ASCE 10-97):

| The eight towers (6 852 joints asked) | Step 1 (no lap) | Lap first |
|---|---|---|
| Joints whole (honest count) | 2 410 | **2 581** (183 gained, 12 lost) |
| Joints whole as counted before L34 | 4 234 | 4 227 |
| Member ends bolted directly | 4 823 | 5 268 |
| Member ends on plates | 10 704 | 10 244 |
| One-bolt ends on plates | 7 183 | 6 801 |
| Plates | 8 499 | 8 108 (−4.6 %) |
| Plates (parts) that nothing holds | 4 462 | 4 050 |
| Ends lapped | — | 803 (462 with their steel past the work point; 703 one-bolt ends) |
| Joints better / worse (more ends laid out, or as many on fewer plates) | — | 423 / 75 |
| CPU time (user) | 14 219 s | 14 193 s (the same) |

(The joints worse are traced below.) Twenty of the lapped joints
were looked at one by one, before and after (rendered from the joint
details): the plate under a single light end gone, the end run across the
flange with its bolt on it; where two ends share a face, one lapped and
the other often still on its plate. The joints worse are traced
[below](#the-joints-lap-first-wrote-worse-traced).

**Why not more.** Most one-bolt ends stay on their plates. Counted on one
tower why an end that could be lapped was not (each try of the planner
counted, so shares only): for 44 % the nut of its bolt through the flange
would sit in the steel of **a member on the flange's other face** — the
place where a detailer puts *one bolt through both members and the flange*
(decision 2, not built yet: it needs the two ends' lines to meet
on the flange's band, the gauge-line move above); for 25 % other steel of
the joint lies in its way on the flange; for 18 % another end of the same
face keeps it from the work point; for 14 % a bolt is already there. Ends
of three or four bolts (not lapped by rule) and ends off their flange come
on top. Lap first is therefore the first of the rules that take the plates
away, not the whole of it.


### The joints lap first wrote worse, traced

(Traced 2026-11-28; a first reaction built, measured useless and taken
out again; the lap's joint-level comparison built and measured
2026-11-29 — [below](#the-lap-weighed-joint-by-joint). The code:
`LayoutSettings::lap_weighed`, `PlanCtx::no_lap`, the run's guard
`Guard::lap`, `no_lap`, `lap_tried`, `lap_kept` in `layout_run.rs`.)

Lap first laid out more ends at most joints and fewer at some (measured
above on three towers: 17; on the five towers whose runs were done when
this was traced: 39 joints "worse" by the old measure — fewer ends, or
as many on more plates). Each was looked at before and
after (the file's connections, plates and reasons at the joint). Two
classes:

- **The before state was not real** (28 of the 39): the ends it "lost" stood on plates that nothing held
  (step 1's count), or the joint has one plate more *and one end more
  bolted directly* (a lapped end, the others on a new plate with its own
  holding bolts). By the honest count these joints are no worse; by the
  count of ends and plates they are. Nothing to fix: step 3 below no
  longer plans the plates that made the old count look better.
- **A lap written, then refused by the checks after writing**
  (11: 7 joints whole before and not after, 4 bolted directly
  before and on a plate after — none of them has a lapped end in the
  result). The plan lapped an end; written, its steel or its nut ran into
  something the plan does not see in its plane. The run's rounds then did
  what they do with any end in a clash: pulled it back (up to three
  times — it stayed lapped, a little shorter, and clashed again), then
  put it onto a plate. But lap first comes *before* L5's sideways move and
  before the shared plate in the plan, so those — which laid the joint
  out whole without the lap — were never reached. **First built for
  it** (2026-11-28): an end lapped that the checks after writing would
  pull back, put onto a plate or leave was first planned again not
  lapped at that joint (once per end).

**That first reaction measured on the eight private towers
(2026-11-29), turned off, and taken out.** The run with it against the
run without it: **five joints changed, none of the eleven** it was built
for. Four of the five went from whole to not whole — their plan without
the lap had a plate that nothing holds, the lap had none —; joints whole
2 581 to 2 577. At the eleven the lap is refused another way than
through the lapped end's own pull-back, plate or leave (the rounds act
on another end of the face, or the joint is planned again by a guard):
the reaction never saw them. It was a setting, off, until 2026-11-29;
the comparison below replaces it, and the setting and its code are gone
(a reaction on one end cannot know whether the *joint* is better off).

#### The lap weighed joint by joint

(Built and measured 2026-11-29: the review's question 17 as recommended.
In active development, not approved yet.)

A lap is planned face by face and looks only at its own face: it takes
an end off a plate, and the plan counts one plate fewer. What the plan
cannot see is what the joint becomes *after writing* — the checks after
writing may refuse the lap (above), or the other ends of the joint, which
shared the plate the lapped end no longer needs, now each need one of
their own (measured: the commonest case — two ends on one flat plate
without the lap; with it one end lapped, the other on two plates, one of
them bent). So the lap is weighed **per joint, after writing**, the way
the run already weighs the plates between a built-up member's angles
(L15, L16):

1. where the plan of a joint has a lapped end, the run also takes the
   joint's plan **without the lap first** (`PlanCtx::no_lap`: the same
   joint, the same settings, lap first off for it), and notes how many
   ends and plates that plan lays out;
2. after the checks after writing and their rounds, a joint that is
   **laid out with fewer ends than that plan, or with as many on more
   plates**, is planned again without the lap first and written so;
3. should it then lay out *less* than it did with its laps (a plan
   counts ends the writing cannot always keep), it is planned **with its
   laps again and kept so** — the better of the two as written, never a
   third try. This way back is worked out before the run's other guards,
   which leave such a joint alone in that pass (measured on a private
   tower: without this, L1's guard took six such joints for joints that
   had laid out nothing, planned them as before L1 and left them not
   written).

The measure is the run's own everywhere (more ends; as many on fewer
plates): it does not rank a lapped end above an end on a plate that is
held. **Not weighed** — said so that the count is read rightly: a joint
is compared with *its own* plan without the lap, in the run as it is.
What the laps changed in the run's other choices is not undone: a member
the run would have turned without the laps, and the names of what a
member bolts onto that the run searched with lapped plans (measured
below: 36 joints, none of them with a lapped end).

**Measured on the eight private towers (6 852 joints), against the run
before (2026-11-29):**

| | before | the lap weighed |
|---|---|---|
| Joints better / worse than before | — | **58 / 0** |
| Joints whole | 3 465 | 3 465 |
| Ends laid out | 12 927 | 12 929 |
| — bolted directly (lapped) | 5 570 (842) | 5 508 (782) |
| — on plates | 7 384 | 7 448 |
| Plates | 5 095 | **5 041** |
| — bent | 535 | **479** |
| Joints worse with lap first than in a run without it | 94 (56 with a lapped end) | **36 (none with a lapped end)** |
| Joints better with lap first than in a run without it | 363 | 363 |
| CPU time (user, eight towers) | 2 774 s | 2 887 s (+4 %) |

Of the 36 joints still laid out worse than in a run without lap first,
six are the same joint on three towers of one family and its mirror
image — two of the eleven traced above: without the laps the run turns
a light member there and bolts both ends directly; with them the turn is
not made (its weighing counted the lapped plan as laid out), the lap is
refused after writing and the end goes onto a plate; the joint's own
plan without the lap, the member not turned, is no better. The other
thirty have no lapped end and no member turned otherwise: the run named
what a member bolts onto otherwise (L1's search, made with lapped
plans). The other nine of the eleven are laid out the same with and
without lap first since the plates' rules of step 3 (below).

**A turn weighed again where a lap is refused (question 24 as
recommended; built 2026-11-29, off by default:
`LayoutSettings::lap_turn_again`).** Where the checks after writing
refuse a lapped end at a joint of a member the half turns may turn, that
member's half turn is weighed once more with its joints planned without
the lap first, by the half turns' own rule (more of the member's ends
planned laid out, its joints no fewer); chosen, the member is turned and
the joints where the lap was refused are planned without the lap first
(the run's guard, with its way back). **Measured on the eight private
towers: no effect.** On the tower traced the two members of the six
joints are weighed and chosen (one of their ends laid out instead of
none in the plans), and the run then takes the turn back — the written
files are the same with the setting on and off. Why is not traced yet;
the setting stays off until it is.

**The review's checks at 100 %, 20 % and 10 % of bolt capacity** (as
above):

| Check (rows failing at 100 % / 20 % / 10 %, of the rows checked) | Before | The lap weighed |
|---|---|---|
| Plate buckling | 2 261 / 1 367 / 633 of 2 267 | 2 263 / 1 369 / 633 of 2 269 |
| A plate's holding bolts | 3 157 / 271 / 21 of 4 563 | 3 149 / 276 / 21 of 4 579 |
| Bent plates' bend | 535 / 480 / 445 of 535 | 479 / 424 / 389 of 479 |

The 56 bent plates no longer planned are 56 failing bend rows fewer; the
flat plates' rows hardly move (about sixty ends more on plates that
were there anyway).

**A lapped end edited by hand** (the same step): Member end's drag in a
joint's face view moves a lapped end from where it lies, past the work
point, down to the heel rule of the lap (the corners of its square end on
the flange's side of the heel — inner face: the root fillet —, or the toe
for an end leaving over the heel: `hand_cut_floor`); before, the drag
clamped the cut at 0 and a lapped end jumped back to the work point. The
connections table's *Where the steel stops* takes a value below 0, and
writes structure file version 32 with it. The fix "steel stops at … mm
(pulled back … mm)" of Joint details starts from where the steel really
stops. The member's own view shows a member from work point to work
point: there a drag stops at the work point, as before.

### Plates that are real (step 3)

(Built 2026-11-28, measured on the eight private towers and **on by
default since 2026-11-29**; in active development, not approved yet. The
code: `LayoutSettings::holds_required`, `hold_need`, `plate_free_ratio`
(`PLATE_FREE_RATIO`), `plate_least` (`PLATE_LEAST_START`),
`own_plane_welded`; `LayoutSettings::plates_before_l34` turns the four
off, `plates_real_l34` on; the command line's `--plates-as-before`. **No
format change**; the detailing practice's defaults changed with it — no
welded plates, a least thickness of 6 mm.)

Step 1 counted the plates that nothing holds; this step no
longer plans them, and gives the plates it plans what a detailer gives a gusset. Four
rules, decisions 7, 3, 8 and 6:

**Holding bolts: as many as the members' bolts on the larger side
(answer 7).** A flat plate that none of the joint's legs bolts onto, and
not the end of the member it lies on, is joined to that member by bolts of
its own through the flange (`[plate.leg_bolts]`, L5o). Before: two, or as
many as the one member on it with most, and fewer where they did not fit
— or none, the plate planned all the same. Now:

- **how many**: the members on the plate are split by the side of the
  line of the member it lies on they leave the joint on — towards the
  flange's toe, or over its heel. The plate needs as many holding bolts
  as **the bolts of the members on the side that has more**, at least
  two. Two diagonals on one side (a K) count together: one may pull
  while the other pushes, and their parts along the member then add.
  Members on opposite sides pass part of their forces to each other
  through the plate: the larger side's bolts are asked. The members on
  plates welded to it or bent from it count with it (their forces pass
  through it). *An assumption of the program on the safe side by count —
  not a code's rule*: the bolts are the plate's members' own size, and
  the joint checks check the holding bolts with the forces where load
  cases exist, as before ([Joint bolt groups](joint-groups.md));
- **none fewer**: first inside the plate's outline as planned (as
  before); where they do not all fit there, the **plate is grown along
  the member** it lies on, across the flange, as far as that many bolts
  at the default spacing need (as a plate between a built-up member's
  angles grows), and the bolts placed on it — kept where the grown
  outline runs into nothing. Said in the notes: *"a plate on L2: grown
  along it for its holding bolts (as many as its members' bolts on the
  larger side, L34)"*;
- **else not planned**: a plate that does not get them is not made. Its
  ends are left for a hand detail, each with why: *"D1: the plate it
  would go onto would be held by nothing (4 holding bolts asked: as many
  as its members' bolts on the larger side, L34) — a plate on L2: no
  provisional bolts of its own onto L2 — no room on L2's flange …"*.
  Held without bolts of its own, as before: a plate a leg of the joint or
  the end of the member it lies on bolts onto, a plate with an end whose
  bolts pass through the flange under it too (a packing), a plate between
  a built-up member's angles;
- **a bent plate's flat** (J2b: round the heel) is held by two bolts: it
  is made only where the members on it have at most two bolts together;
- **after writing**: a plate of the plan that nothing holds *as written*
  (step 1's own look) is taken back — its ends first tried bolted
  directly (L2 c), else left as they were, said, and the joint planned
  again.

A flat plate with nothing on it but plates welded to it or bent from it
(every end off the flange) is asked for its holding bolts too. On the
invented joints tried, the seams of those plates leave no room for them
on a narrow flange: such plates are then not planned (before: planned,
held by nothing). The ends a few degrees off their flange that lose their
bent plate this way are the ones decision 5 bolts flat
([below](#ends-a-few-degrees-off-their-flange-bolted-flat-decision-5)).

**A least thickness of 6 mm (answer 3).** A plate is as thick as the
thickest leg on it, and at least the detailing practice's least thickness
— **6 mm** by default (`PLATE_LEAST_START`, the detailing practice's
`plates.least_thickness`; before this step: none), *the program's value,
a practice value*: ASCE 10-97 3.3 says "Minimum thicknesses of
1/8 in. (3 mm) for members and 3/16 in. (5 mm) for connection plates are
suggested"; 6 mm was chosen for stressed plates. The practice's list
of thicknesses (the shop's stock) applies as before
([L29](#the-practice-measured-its-plate-thicknesses-and-its-editor-l29)).
A plate thicker than the thickest leg on it puts its members farther out
of the flange: said per plate and marked NOT ON THE SAFE SIDE as L29
does. The least thickness holds for a plate **between a built-up
member's angles** too (L29's rule): that plate is as thick as the gap,
and a gap thinner than 6 mm gets no plate — its ends are left for a hand
detail. (Measured below: 195 such plates stood on the eight towers. The
words such an end is left with were those of the plan made without the
plate between — *"on the inner face of …'s flange it runs towards the
angle's other leg"* —; since 2026-11-29 the end keeps the thickness's
reason beside them,
[below](#a-plates-thickness-from-the-stock-list-by-the-bound-of-its-free-length).) A practice with a smaller least thickness, or `0 mm`, lays them
out as before.

**The pull-back onto a plate bounded by the plate's thickness
(answer 8).** Before, an end on a plate could be pulled back as far as the
longest pull-back (300 mm) whatever the plate's thickness: a 4 mm plate
300 mm long in compression. Now the **first bolt** of an end on a flat
plate lies at most

\\[ L \;\le\; \frac{200}{K \sqrt{12}}\; t \;\approx\; 28.9\, t \qquad (K = 2) \\]

from the work point (\\(t\\): the plate's thickness as planned for that
end — the thicker of its own leg and the least thickness; 173 mm on a
6 mm plate, 231 mm on 8 mm). The plate between the work point and the
bolt is taken as the strut the plate buckling check takes — the bundled
ASCE 10-97 plugin's own assumption, neither ASCE 10-97 nor SIA 263 giving
a rule for a gusset: radius of gyration \\(t/\sqrt{12}\\), \\(K = 2\\) —
at the largest slenderness ASCE 10-97 3.4 allows a member "carrying
calculated compressive stress" other than a leg: "other members: KL/r <
200". Beyond it the end is left for a hand detail, said (*"… its first
bolt would lie 212 mm from the work point, more than 29 times the
plate's thickness (6 mm: 173 mm — the plate's free length in compression,
L34; a thicker plate, or lay it out by hand)"*). **A bound for the layout
before any force is known, not a check**: *conservative* in taking the
whole length from the work point as free (the flange under the plate and
its holding bolts hold it nearer the bolt), *not conservative against the
check* in one respect, said: the plate buckling check measures the free
length to the plate's edge or to a leg's bolt, which can be longer than
to the work point — the check, with the forces, decides afterwards as
before. Ends on plates in their own plane (welded, bent) and on a plate
between a built-up member's angles are not bounded by this rule.

**Welded gussets off by default (answer 6).** A galvanised bolted tower
has no shop welds on its gussets: no plate is welded
in a member's own plane (step 4) unless the practice allows it — the
detailing practice's default no longer allows `welded` (before this
step: allowed); a practice that lists it turns these plates on again.
An end off its flange that would have got a welded plate is tried on a
plate bent by as much (L3), else left for a hand detail, said (*"no plate
welded in its own plane (the detailing practice makes no welds)"*).

**Two interplays, found on invented joints and solved before the rules
were turned on.**

- *The bound of answer 8 and the flange's other face (L10).* An end whose
  plate would be too long is left for a hand detail in the first plan —
  and the pass that bolts an end on the flange's other face started only
  from plates with two or more ends, or from an end left for want of
  room: it no longer reached such a face. Now an end the plates' rules
  leave (its plate too long for its thickness, or held by nothing) gives
  that pass its face too, with every other end lying flat on the same
  face of that flange; the pass weighs the half turns as before (kept
  only where the member's joints lay out more ends, or as many on fewer
  plates). On L10's invented joint the three ends are bolted directly
  again, the diagonals on the inner face, no plate — the file the same
  as with the rules off.
- *More holding bolts and a second plate (L33).* A second plate on the
  leg's other face that takes the first plate's leg bolts as its own took
  those falling within its outline; with more holding bolts one fell
  just outside it, its nut on the plate's edge — a clash, the second
  plate refused. Now a leg bolt whose **nut** would touch the second
  plate joins its bolt group too (the plate reaches round it with the
  code's distances). Where no place fits, the run's note says each place
  tried and why, as before (*"two plates on one end (L33): … none given a
  second plate — …"*).

**Not built of step 3**: the bent plates' rule (a plate bent only where
the bend check passes with the member's force, or with its bolts'
capacity where there are no loads) — the bend rows below are as bad as
before; why they fail is worked out
[below](#why-the-bend-and-the-plate-buckling-rows-fail-by-hand).

**Conservative.** Every rule can only take a plate or an end out of the
plan or make a plate thicker or longer, never add an end that was not
laid out before; what is taken out is left for a hand detail with its
reason. The count of holding bolts is by number, not by force: where the
members' bolts on the plate are larger than the holding bolts could be
(they are the same size here: one bolt size per joint) or where prying
governs, the joint checks say so with the forces.

**Measured** on the eight private towers (a run again; ASCE 10-97; the
run before step 3 — lap first, the plates as before — against the run
with the four rules on and the two interplays solved; counted at the
joints each run wrote):

| The eight towers (6 852 joints asked) | Before step 3 | Step 3 on |
|---|---|---|
| Joints whole (honest count) | 2 577 | **3 056** (802 gained, 323 lost) |
| Joints whole as counted before L34 | 4 227 | 3 130 |
| Joints written | 5 965 | 5 320 |
| Member ends laid out | 15 427 | 11 629 (−25 %) |
| Member ends bolted directly | 5 256 | 5 624 |
| of them lapped | 798 | 890 |
| Member ends on plates | 10 228 | 6 073 |
| One-bolt ends on plates | 6 791 | 4 528 |
| Plates | 8 081 | 4 845 (−40 %) |
| Plates (parts) that nothing holds | 4 055 | **0** |
| Plates with bolts of their own onto the member they lie on | 2 530 | 3 990 |
| Plates thinner than 5 mm / 5 to under 6 mm / 6 mm or more | 4 338 / 1 744 / 1 999 | 0 / 0 / 4 845 |
| Bent plates | 918 | 805 |
| Clashes left at the joints written | 316 | 150 |
| CPU time (user) | 3 347 s | 2 852 s (−15 %) |

Read with care: **the ends "lost" were not laid out before either** in
the sense the review asked for — they stood on plates that nothing held,
on plates thinner than a gusset should be, or far out on a thin plate.
What the layout now writes is less, and real: every plate it makes is
held, at least 6 mm thick, and no end sits farther out on it than its
thickness allows. By the old measure (more ends, or as many on fewer
plates) 336 joints are better and 2 481 worse; by the honest count 802
joints became whole and 323 no longer are.

*The 323 joints no longer whole*, by what their ends are left with: at
141 the plate would be too long for its thickness (answer 8) and nothing
else; 96 had a plate between a built-up member's angles thinner than
6 mm (above); 34 a bent plate whose flat gets no holding bolts or would
carry more than two member bolts; 15 a welded plate; 1 a plate not held
as written; 36 other knock-on effects of the thicker and longer plates.
(On a file laid out before, a joint the run now leaves keeps the old
layout's values in the file, with its reasons in the record — the counts
above leave those out: 1 218 plates and 1 324 ends of the earlier run.)

*Turned off, nothing changes*: with the four rules off
(`plates_before_l34`, `--plates-as-before`) the run writes the files of
before step 3 byte for byte on all eight towers (measured then; since
the ends bolted flat were built, with their angle at 0 too —
`--pull-flat 0`).

*The two interplays solved and the lap's reaction off* — the run with the
rules on as first built against the final one: 67 joints better, 28
worse, joints whole 3 040 to 3 056 (17 gained, 1 lost).

**The review's checks at 100 %, 20 % and 10 % of bolt capacity**, before
and after. No load cases were run on these towers; as in the review every
member is put at its own end bolts' capacity (the number of its bolts
times the code's force per bolt), in tension and in compression — an
upper bound of what an end can pass — and a check "fails at 20 %" when
its usage at that force is above 5. Counted at the joints each run wrote:

| Check (rows failing at 100 % / 20 % / 10 % of bolt capacity, of the rows checked) | Before step 3 | Step 3 on |
|---|---|---|
| Plate buckling (compression rows with a Whitmore width: two or more bolts) | 3 440 / 2 333 / 1 588 of 3 454 | 1 573 / 936 / 410 of 1 577 |
| A plate's holding bolts | 2 199 / 275 / 130 of 2 724 | 2 814 / 272 / 28 of 3 999 |
| "How the plate is held is not given" (not checked, NOT ON THE SAFE SIDE) | 2 593 plates | 38 |
| Bent plates' bend | 916 / 825 / 726 of 918 | 805 / 708 / 582 of 805 |

So: the plates that buckle at a tenth of their members' capacity fall
from 1 588 to 410 (the least thickness and the bound of answer 8), the
plates whose holding the joint checks cannot check from 2 593 to 38, and
the holding bolts failing at a tenth from 130 to 28. **Still not good
enough, said plainly:** with every member at its bolts' full capacity at
once almost every plate with a Whitmore width still fails the plugin's
buckling check (a 6 mm plate as a strut with K = 2), and 70 % of the
holding rows fail — the count of answer 7 is a floor by number, and the
resultant of two diagonals at capacity with its moment about the holding
bolts asks more. The joint checks decide with the real forces where load
cases exist; the bent plates wait for their own rule.

### Ends a few degrees off their flange bolted flat (decision 5)

(Built and measured on the eight private towers 2026-11-29; in active
development, not approved yet. The code: `LayoutSettings::pull_flat`
(`PULL_FLAT_START`, 5°), `pull_flat_bolts` (`PULL_FLAT_BOLTS`, 2),
`EndPlan::pulled`, the record's mark `pulled_flat=` (`layout_run::PULLED`),
`joints::pull_in`, `Arrival::pulled`; the command line's `--pull-flat`.
**No format change**: a mark of the layout's record only.)

The review found plates folded by 2° to 5° for one-bolt ends — a third of
all bent plates. Nobody folds a gusset by a few degrees: the bolts pull a
light angle flat. So, before a plate bent by as much (L3) is tried:

- **which ends**: an end whose bolted leg lies more than the flatness (2°)
  and **at most 5°** off the flange it bolts onto — *the program's
  default, a practice value, not a code's* —, of a member that is **not a
  leg**, with **at most two bolts**, that no other end of the joint bolts
  onto (what bolts onto a member is seated on it as it lies);
- **planned as an end lying flat**: on the flange directly, lapped, or on
  a flat plate, by every rule of a flat end (its axis may run up to that
  angle out of the flange's face);
- **weighed per joint**: the joint is planned without the pull-in too
  (such an end on a plate bent by as much, as before), and that plan is
  kept where it lays out more of the joint's ends, or as many on fewer
  plates; on a tie the pull-in;
- **said, recorded, drawn**: the run's note per end (*"D1: bolted flat,
  pulled in by its bolt(s) onto L2's flange — its leg lies 3.4° off it
  (its own line 1.2° out of the flange's face, the rest a twist about
  that line; …"*), the record's mark with the angle (`pulled_flat=3.4`),
  and the joint details: an end so marked is **drawn lying flat** — its
  direction and its section's axes turned about the work point, the
  shortest way, until its bolted leg lies on the face it bolts onto —, so
  its seat, its bolts, their grip and the **clash check** are those of
  the end as bolted; its member's own line and its other end are not
  changed. The end's notes say it. A plate without an outline that such
  an end goes onto is drawn on its member's flange (before: in the plane
  its members' lines span, which the pulled end's line is a little off).
  A mark gone stale — the end now lying more than half a degree farther
  off than recorded (its member turned by hand since) — is not drawn
  flat: the end as it lies, said (*"… drawn as it lies — lay the joint
  out again"*); the mark is the user's once what the end bolts onto is
  edited.

**The angle has two parts**, said in the note: the end's own line out of
the flange's face, and a twist about that line. Pulling in the twist of
a light open angle costs little: the shear stress of a leg \\(t\\) thick
twisted by \\(\vartheta\\) over a free length \\(L\\) is about
\\(G\,t\,\vartheta/L\\) — for a 5 mm leg twisted 5° over 2 m, 17 N/mm²
(\\(G\\) = 77 000 N/mm²). An end whose **line** runs out of the face must
be bent in over the lap: by more than a degree or two that reaches yield
in a short stiff end — in practice such an end is cranked in the shop.

**NOT ON THE SAFE SIDE**, said with every such end: *what is left out* —
the stress the pull-in locks into the member's end, its bolts and the
flange is in no check (neither the member check nor the joint checks
know of it); *why it can be unsafe* — it adds to the member's own stress
at its end, and an end bent in by its line's angle over the lap can
reach yield there; *what makes it safe* — the member long and light
against the lap and the angle mostly a twist (the usual fit-up of
bracing; the rule takes one- and two-bolt ends of members that are not
legs only), else turn the member, give a bent plate by hand, or set the
angle to 0 (`--pull-flat 0`): the layout then plans the plate bent by as
much, as before.

**Conservative.** The clash check and the joint checks see the end where
it is bolted (flat), not where its member's line would put it. The
member's analysis is not changed: its line stays through the work
points. A leg, an end with three bolts or more, or one more than 5° off
is never pulled in.

**Measured before building** (the run before, the eight private towers):
of 805 bent plates 281 bend by at most 5° (111 by at most 3°, 345 by at
most 10°; the other 460 are folded 90° round a flange's heel); 271 of the
281 carry one end of at most two bolts. Beside them 120 ends of at most
two bolts lay 2° to 5° off a member with no plate at all (left for a hand
detail).

**Measured** (a run again; before → with the rule; counted at the joints
each run wrote):

| The eight towers (6 852 joints asked) | Before | Ends up to 5° off bolted flat |
|---|---|---|
| Joints whole (honest count) | 3 056 | **3 146** (102 gained, 12 lost) |
| Joints written | 5 320 | 5 457 |
| Member ends laid out | 11 629 | 11 926 |
| Member ends bolted directly | 5 624 | 5 877 |
| of them lapped | 890 | 912 |
| Member ends on plates | 6 073 | 6 117 |
| One-bolt ends on plates | 4 528 | 4 549 |
| Plates | 4 845 | 4 605 |
| Bent plates | 805 | **598** |
| Ends bolted flat, pulled in | — | **514** (251 directly on the flange, 263 on a flat plate; 471 with one bolt, 43 with two) |
| Clashes left at the joints written | 150 | 176 |
| CPU time (user) | 2 852 s | 3 074 s (+8 %) |

By the old measure (more ends, or as many on fewer plates) 417 joints are
better and 66 worse.

*The 514 ends pulled in*, by their angle: 238 lie 2° to 3° off, 185 3° to
4°, 91 4° to 5°. **Their angle is mostly not a twist**, measured: at 36
the end's own line is at most 1° out of the flange's face, at 174 1° to
2°, at **304 more than 2°** (56 more than 3.5°) — ends that in practice
are cranked in the shop, each said with its line's angle in its note (an open question in the roadmap: whether an end whose own line runs more
than a degree or two out should be pulled in at all).

*Clashes*: drawn as they lay before (their leg a few degrees off, in the
flange), 268 of these 514 ends were named in a clash at their joint;
drawn flat as bolted, 109 are — nearly all with another member's end
that the layout left as it was (its steel to the work point): such a
joint is listed with a clash left and not counted whole, as before. That
is where the 26 more clashes left at the joints written come from.

*The 66 joints worse* (48 with fewer ends): at two thirds of the joints
with fewer ends a member has another roll than before — a knock-on of
the turns, which the run weighs by the ends laid out, now counting the
ends pulled in —; at 12 the joint is no longer whole, 8 of them by an
end now flat on a plate whose first bolt lies beyond 28.9 plate
thicknesses (the bound of answer 8 does not hold on a bent plate; a
thicker plate is the next step). Without the weighing per joint (the
rule as first built) 91 joints were worse and 15 no longer whole.

*Turned off, nothing changes*: with the angle at 0 the run writes the
files of before byte for byte on all eight towers.

**The review's checks at 100 %, 20 % and 10 % of bolt capacity** (as
above; counted at the joints each run wrote):

| Check (rows failing at 100 % / 20 % / 10 %, of the rows checked) | Before | With the rule |
|---|---|---|
| Bent plates' bend | 805 / 708 / 582 of 805 | 598 / 541 / 500 of 598 |
| Plate buckling | 1 573 / 936 / 410 of 1 577 | 1 598 / 956 / 422 of 1 600 |
| A plate's holding bolts | 2 814 / 272 / 28 of 3 999 | 2 792 / 264 / 24 of 3 966 |

The bent plates left are those folded 90° round a flange's heel and
those bent by more than 5°: nearly all still fail (their rule is the
next step).

#### Only a twist is pulled in (decision 19)

(Built in part 2026-11-29, in active development, not approved yet. The
code: `LayoutSettings::pull_flat_line`, `PULL_FLAT_LINE`,
`NOT_PULLED_LINE`.) **Off by default**: the limit stands at the
pull-in's 5° — no limit of the line's own, the run as before — until the
rule reaches every end (below); what follows describes it turned on at
2° (`ohl-structure-layout run --pull-flat-line 2`).

The angle a leg lies off its flange has two parts: the end's **own
line** running out of the flange's face, and a **twist** about that
line. The bolts take up a twist; an end whose line runs out of the face
would be bent in over the lap. Asked what to do with those (question
19), the decision was *"I feel like we should have a plate in such
cases"*. So a light end is pulled in only where its own line runs at
most `pull_flat_line` out of the face — meant: the flatness, 2°, **the
program's value, a practice value, not a code's** —; beyond it
the end is planned as before the pull-in: onto a plate bent by as much,
or left for a hand detail. The joint's notes say why it is not pulled
in, with both angles.

**Not reaching every end yet** — said so that the numbers are read
rightly: an end that a file laid out before already marks as pulled in
is planned so again, whatever its line (the planner takes the mark as
drawn). Counted on the eight private towers before building: of 512 ends
pulled in, 270 have their line more than 2° out of the face (58 more
than 3.5°). Measured, run again on those files: 98 of the 270 leave the
pull-in, 171 stay.

| Eight private towers, 6 852 joints | before | the line's limit at 2° |
|---|---|---|
| Ends pulled in (their line more than 2° out) | 512 (270) | 414 (171) |
| Joints whole | 3 473 | 3 420 (6 gained, 59 lost) |
| Joints better / worse | — | 33 / 248 |
| Ends laid out | 12 941 | 12 752 |
| — bolted directly | 5 589 | 5 471 |
| — on plates | 7 379 | 7 308 |
| Plates (bent) | 4 999 (479) | 5 072 (585) |
| CPU time (user, eight towers) | 2 978 s | 2 888 s |

With the limit as wide as the pull-in (5°) the files are those of
before, byte for byte. The joints lost are ends that now ask for a
plate bent by 2° to 5°, which often does not fit (no room for its
holding bolts, or it would run into a neighbour): the plate decided
on is planned where it fits and the end is left, said, where it
does not. **Conservative**: fewer ends are pulled in, none more; the
stress a pull-in locks into an end bent in by its line is the NOT ON
THE SAFE SIDE of the pull-in's own note, and this rule takes those ends
away.

#### Decision 19 finished: on by default, a value of the detailing practice

(Built and measured on the eight private towers 2026-11-29; in active
development, not approved yet. **This replaces the state described just
above** — "built in part, off by default", "171 ends stay pulled in".
The code: `LayoutSettings::pull_flat_line` (default `PULL_FLAT_LINE`,
2°), the detailing practice's `limits.pull_in_line_deg`
(`DetailingPractice::pull_in_line_deg`; **structure file version 34**
where a file's practice gives it, the practice's own version 3),
`ohl-structure-layout run --pull-flat-line`.)

**Decision (2026-11-29):** *"I feel like we should have a plate in such
cases."* So a light end is pulled in only where its own line runs at
most 2° out of the flange's face — the flatness: **the program's value,
a practice value, not a code's** (the practice takes 0° to 5°; 5° is no
limit of the line's own, for a shop that cranks such ends; above the
flatness NOT ON THE SAFE SIDE, said with each end pulled in) —; beyond
it the end goes onto a plate bent by as much, or is left for a hand
detail where no such plate fits, each said.

**It reaches every end.** A run decides each end anew: the marks of a
file laid out before (`pulled_flat=`) are taken out of the run's
planning copy with the layout's other automatic values, so the joint
details give the end as it lies and the limit decides (a test on an
invented joint: laid out at 5°, run again at 2°, the same file as the
run from the file never laid out). The "171 ends above 2° that stay
pulled in" of the first measure were a counting mistake: the notes of
the ends *refused* for their line were counted as ends pulled in.
Counted on the planner's own note: of 512 ends pulled in before, 270
had their line more than 2° out; with the limit **none** has, and 215
ends (a twist only) are still bolted flat.

| Eight private towers, 6 852 joints | no limit of the line's own (before) | the line's limit at 2° (the default, with the half turn below) |
|---|---|---|
| Ends pulled in (their line more than 2° out) | 512 (270) | **215 (0)** |
| Joints whole | 3 473 | 3 420 (6 gained, 59 lost) |
| Joints better / worse (more ends, or as many on fewer plates) | — | 33 / 248 |
| Joints written | 5 547 | 5 417 |
| Ends laid out | 12 941 | 12 752 |
| — bolted directly | 5 589 | 5 471 |
| — on plates | 7 379 | 7 308 |
| Plates (bent) | 4 999 (479) | 5 072 (585) |
| CPU time (user, eight towers) | 2 978 s | 2 888 s |

With the limit as wide as the pull-in (5°) the files are those of
before, byte for byte.

**What becomes of the ends no longer pulled in**, traced end by end (the
planner's note per end). 477 ends are refused the pull-in for their
line. **99 go onto a plate bent by as much.** 378 are left for a hand
detail, each with its reason — 202 of them were left before too (124
bolt onto a built-up member), **176 were bolted flat before**:

| Why no plate (the 176 ends pulled in before and now left) | Ends |
|---|---|
| it bolts onto a **built-up member**: the plate bent by as much would lie on one of its angles, and a plate on a built-up member's angle is not laid out yet (the roadmap's J6's rest) — said so at 71 (the words now name the angle the end lies off by); at 63 more said as *"its outstanding leg points towards the flange"*, the face an end off its flange is given by the side its line leaves on — of these about 40 bolt onto a built-up member too (measured with the rule tried below) | about 110 |
| its back lies on the flange's **inner face and it runs towards the angle's other leg**: a plate bent round the heel is made for an end lying flat only | 20 to 28 |
| **no bent plate fits**: its seam would pass too near a bolt or cut the flat plate, or the end runs up towards its bend away from the joint (and no plate is welded: the practice) | 11 to 29 |
| its plate **cannot get its holding bolts** (as many as the member's bolts) | 11 |

So a joint is not lost where a plate fits: the ends left need forms the
layout does not make yet — foremost a plate on the angle of a built-up
member. Of the **59 joints no longer whole**, 41 have such an end (26 of
them are no longer written at all: their one end to lay out is left),
and 18 have none — knock-ons: a neighbour's new bent plate or its
holding bolt runs into a plate there (13 ends, refused by the checks
after writing), or a member is turned another way (the turns are weighed
by the ends laid out).

**Tried, not kept**: an end at most 5° off planned onto its bent plate
on the face of the flange *its back is turned to* (where the joint
details seat it) instead of the face its line leaves from. Measured
against the rule above: 9 ends more on a bent plate and 7 joints more
whole, but 16 ends fewer on bent plates, 34 ends bolted directly moved
onto plates, 12 joints better and 47 worse — taken out again.

**The review's checks** with every member at its bolts' capacity, the
rows failing at 100 % / 20 % / 10 % of it (counted at the joints each
run wrote; the run after without the half turn below — six joints'
difference):

| Check (rows failing at 100 % / 20 % / 10 %, of the rows checked) | Before | The line's limit at 2° |
|---|---|---|
| Bent plates' bend | 479 / 424 / 389 of 479 | 585 / 531 / 453 of 585 |
| Plate buckling | 2 263 / 1 369 / 633 of 2 269 | 2 242 / 1 357 / 633 of 2 246 |
| A plate's holding bolts | 3 126 / 276 / 21 of 4 537 | 3 127 / 289 / 24 of 4 509 |

**Conservative**: fewer ends are pulled in, none more; the stress a
pull-in locks into an end bent in by its line is the NOT ON THE SAFE
SIDE of the pull-in's own note, and this rule takes those ends away.
The bent plates that come instead are checked by the bend row as every
bent plate (failing widely at the bolts' capacity: the checks choosing
the thickness are the next step).

#### The half turn weighed again where a lap is refused: on by default (question 24)

(`LayoutSettings::lap_turn_again`, on since 2026-11-29;
`ohl-structure-layout run --no-lap-turn-again` turns it off.) First
measured without effect: with no limit of the line's own the written
files of the eight towers are the same with it on and off. Traced on
the tower concerned: in the layout the run keeps there, the member's end
at the joint is on a plate and no lapped end of it is refused after
writing — the rule's case does not arise (the lines of the first
diagnostic came from the layouts the run weighs and does not keep).
With the line's limit at 2° the case arises in the layout kept, the two
members of each tower are turned half a turn (said in the notes: *"…
turned half a turn after its lap was refused …"*) and the turn stays:
**six joints more laid out whole** (one joint and its mirror image on
three towers), **none worse**, the other five towers the same files.
The table above is with it on; without it 3 414 joints are whole (6
gained, 65 lost against before).

#### One end flat, plates at the other (decision 20): what the run does, and the first end tried

**Decision (2026-11-29):** *"it should make one end flat and use a
construction with plates at the other. Mostly from the feet up to the
arm's end."* — and on the far end: *"For 20 ok for 2 to 5 degrees to
bolt it flat"*.

The run makes no middle roll: one roll for a whole member is taken only
where it lays **every** end flat within the flatness (2°); else the
member lies flat at one end and its other ends are planned as they come.
With decision 19 that is the rule decided: at the far end a **twist** of
2° to 5° is bolted flat, pulled in; an end whose own line runs out of
the face — anything else — goes onto a plate bent by as much, or is
left for a hand detail where none fits, said. Which end is the flat
one: where the member lies flat at **none** of its ends it is turned to
lie flat at its end first bottom up, then out (L1 (a),
`LayoutSettings::bottom_up`); where it lies flat at one end already it
stays so.

**Tried: the first end also where another end lies flat**
(`LayoutSettings::first_end_flat`, `ohl-structure-layout run
--first-end-flat`; **off by default**): such a member is turned to lie
flat at its first end bottom up, then out, said in the notes (*"…
turned from the end it lay flat at to lie flat at N12 …"*) and recorded
as every roll the run changes; a turn that helps none of the member's
joints is not made, as for every turn. Measured on the eight private
towers against the same run without it (the half turn above off in
both): 535 members so turned, joints whole
3 414 → 3 399 (13 gained, 28 lost), joints better / worse 113 / 134, the run about
a quarter longer. Fewer joints whole — as when L1 tried it —, so "mostly"
is kept as: the first end where none lies flat, else the end that lies
flat (an open question in the roadmap: a weighed form, kept member by
member only where its joints are no worse, would be the next step).

#### The earlier layout at the joints a run leaves (decision 16)

(Built 2026-11-29, in active development, not approved yet.
**Decision (2026-11-29):** *"16 can be removed if approved"* — the
earlier layout may be taken out when the user approves it. The code:
`earlier_layout` (`left`, `take_out`), `LayoutSettings::take_out_left`
(off), `LayoutRun::earlier`, `earlier_out`; Lay out joints' tick;
`ohl-structure-layout run --take-out-left`. **No format change.**)

A run writes the joints it lays out and leaves every other joint exactly
as it was, with why. On a file laid out before, a joint the run now
leaves therefore keeps the earlier layout: its plates and the values at
its member ends. Since the plates' rules (step 3) that matters — the
earlier layout's plates at such a joint may be held by nothing, thinner
than the least thickness or longer than the bound allows, and they are
still drawn, counted and checked.

- **Listed, always.** After the run, per joint asked and not written,
  the layout record of the written file is read: the plates (and
  splices) the layout made there and the member ends with a value it set
  (a mark that is no field of the file — a lap, an end bolted flat —
  does not count). The window shows the counts and the list before
  Apply; the run's notes say *"an earlier layout kept at 3 joint(s) this
  run leaves (…): 4 plate(s) it made and its values at 7 member end(s)
  stay in the file, listed as left with why — a run takes them out only
  when asked …"*.
- **Taken out only when asked.** With the setting, each such joint's
  automatic values are taken out as a run takes them out before it
  writes a joint anew (`strip_joint`): the plates the layout made, its
  values at the member ends, its provisional bolts. **Values given by
  hand stay**; a splice the layout made that was changed by hand since
  stays, with its members' ends onto it; the members' rolls stay (one
  roll for the whole member, weighed by the run over all its joints).
  The joint leaves the record's joints laid out and keeps its reasons
  (it stays in the list of joints left). The clashes at the joints asked
  are counted again on the file as it then is. The notes say *"the
  earlier layout taken out at 3 joint(s) this run leaves (…): 4 plate(s)
  it made and its values at 7 member end(s) — asked for (off by
  default); values given by hand kept; …"*.
- **Never at a joint the run wrote** (there the run itself replaced the
  earlier layout), never silently, and in the window not before Apply:
  the tick is not an input of the preview — the take-out is made on the
  preview's result when applying, in the same undo step.

**On the safe side.** Off, nothing changes (the files of before, byte
for byte). On, steel that today's rules refuse is removed from the
model and the joint stands as not laid out, listed for a hand detail: no
check passes for it. *Not on the safe side would be the opposite* — an
earlier plate that nothing holds left in a file and read as a detail;
that is why the count of such joints is said in the notes of every run.

**Measured** (the eight private towers, files laid out before, run
again; counted with the probe): 579 joints the run leaves carry
an earlier layout — 999 plates and the layout's values at
1 052 member ends. Off: the written files are those of the run
before, byte for byte (compared on three of the towers). On: those plates and values are gone and nothing
else differs — joints whole, ends laid out and plates at the joints
written the same (on the three towers run both ways: each joint's outcome the same, the files with 413 plates fewer — the earlier ones); the run's time the same within the measurement (three towers: 1 461 s against 1 517 s of CPU, the clashes counted once more).

#### The share of joints whole (decision 28)

(2026-11-29; `left_reasons::WholeShare`, `joint_review::ReviewList::nothing`.)
**Decision (2026-11-29):** *"28 to 31 ok as recommended"* — the joints
with nothing the layout lays out are counted apart. The preview of Lay
out joints, the review of the joints left and `ohl-structure-layout`
(`run`, `left`) now give the joints whole as a share of **the joints the
layout can lay out** — whole plus left for a person to check —, and say
how many joints have nothing to lay out beside it: every member running
on, none bolting there, or only members the layout does not lay out. In
a run that is every joint asked that is neither whole nor in the list of
joints left; in a file read later, a joint that has nothing laid out and
no reason in the record. A count only. On the eight private towers:
3 420 whole of 6 365 (53.7 %), 487 apart, of
6 852 asked.

**What is at them (question 74 (b), 2026-12-10).** *Decision
(2026-12-10): "Unless it's very critical go ahead with recommendations"
— as recommended: the nodes inside one part counted apart, not as "not
whole".* They already were in the share (above); a run now also says
what is at the joints it counts apart, from the layout's words for their
members (`left_reasons::NothingKinds`; a count only, nothing written):
**nodes inside one part** — every member there runs on into another as
one part, all one run: a node of the model with nothing to join;
**crossings** — two or more runs, each one part through the joint, with
no bolt between them in the file (the analysis joins them at the node,
but no bolt there is drawn, counted or checked: question 74 (a)'s
crossing bolt); **an end bolting onto nothing** there, the others running
on (the model's question; by hand); and **the rest** — only members the
layout does not lay out (a built-up member's end, an end given by hand).
A file read later (`ohl-structure-layout left`) gives the count without
the kinds: the record keeps no words for joints it never laid out. On
the eight private towers with the defaults (2026-12-10): 4 188 whole of
the 6 514 joints the layout can lay out (64.3 %); 338 counted apart —
119 nodes inside one part, 85 crossings, 24 with an end onto nothing,
110 the rest. The traces of questions 74–76 counted every joint not
whole, these 338 among them; the share never did.

### A plate's thickness from the stock list, by the bound of its free length

(Built and measured on the eight private towers 2026-11-29; in active
development, not approved yet. The code: `LayoutSettings::plate_stock`
(`PLATE_STOCK_START`), `LayoutSettings::stock`, `RAISED_BY_BOUND`;
`plates_before_l34` empties the series. **No format change.** Questions
13 and 15 taken as recommended.)

The bound of answer 8 — an end's first bolt at most 28.9 plate
thicknesses from the work point — left an end for a hand detail wherever
a plate of the least thickness was too long (141 joints no longer whole
by it alone). A detailer takes a thicker plate. So now, where an end's
first bolt on a flat plate lies beyond the bound at the plate's own
thickness, the plate takes **the thinnest thickness of the stock list
that brings it within the bound**:

- **the stock list** is the detailing practice's list of plate
  thicknesses where it gives one; where it gives none, the program's
  series **6, 8, 10, 12, 15, 20 mm** (`PLATE_STOCK_START` — *the
  program's values, a practice value, not a standard's*: common plate
  thicknesses from the least to 20 mm; a thicker gusset for bracing is a
  hand detail);
- a plate with several ends is as thick as the thickest any of them
  asks, never thinner than the thickest leg on it and the least
  thickness (as before);
- **none of the list reaches**: the end is left for a hand detail as
  before, the words now with how far the thickest listed plate reaches
  (*"… its first bolt would lie 612 mm from the work point, more than 29
  times the plate's thickness (6 mm: 173.2 mm — the plate's free length
  in compression, L34; the thickest plate of the stock list, 20 mm,
  reaches 577.4 mm; lay it out by hand)"*);
- **said per plate** in the joint's notes and counted in the run's note
  of the plates thicker than their legs, with the practice's own NOT ON
  THE SAFE SIDE words (a thicker plate puts its members' axes farther out
  of the flange: the three parts in
  [L29](#the-practice-measured-its-plate-thicknesses-and-its-editor-l29)):
  *"a plate on L2 for D1 is 10 mm thick by the detailing practice's plate
  thicknesses (the thickest leg on it 5 mm): its members sit 5 mm farther
  out of the flange — raised to keep D1's first bolt, 212 mm from the
  work point, within 29 plate thicknesses (the plate's free length in
  compression, L34; the program's stock series, the practice lists none:
  6, 8, 10, 12, 15, 20 mm)"*. The written plate has that thickness; the
  joint details' grip, bolt lengths and the clash check follow it as for
  every plate.

A plate between a built-up member's angles keeps the gap's thickness, and
a plate in its member's own plane (bent, welded) is not bounded by this
rule (as before). **The words of an end left because that gap is thinner
than the least plate thickness** now stay with the end where another plan
of the joint is taken (*"… — and across the gap between L1's angles, a
plate between them would be 3.5 mm thick (the gap), thinner than the
detailing practice's least plate thickness (6 mm — the gap is L1's own
steel: a wider gap, or a practice with a smaller least plate thickness,
lays it out; else by hand)"*; question 14: the gap is the given steel,
never changed).

**Conservative.** The bound is the same; only the plate grows, never the
bound. A thicker plate's extra eccentricity is said per plate (NOT ON THE
SAFE SIDE, its three parts as L29 gives them). The planner's clearances
were taken with the plate's own thickness: what a thicker plate then runs
into is found by the clash check after writing, as for every plan.

**Measured** (a run again, the eight private towers; with the ends
bolted flat → with the thickness by the bound; counted at the joints each
run wrote):

| The eight towers (6 852 joints asked) | Before (ends bolted flat) | Thickness by the bound |
|---|---|---|
| Joints whole (honest count) | 3 146 | **3 465** (325 gained, 6 lost) |
| Joints written | 5 457 | 5 547 |
| Member ends laid out | 11 926 | **12 927** |
| Member ends bolted directly | 5 877 | 5 570 |
| of them lapped | 912 | 842 |
| Member ends on plates | 6 117 | 7 384 |
| One-bolt ends on plates | 4 549 | 5 149 |
| Plates | 4 605 | 5 095 |
| Plates of 6 mm / 7 to 9 mm / 10 mm or more | 4 028 / 338 / 239 | 3 591 / 760 / 744 |
| Plates of 8 / 10 / 12 mm | 136 / 63 / 18 | 623 / 426 / 165 |
| Bent plates | 598 | 535 |
| Clashes left at the joints written | 176 | 182 |
| CPU time (user) | 3 074 s | 2 774 s (−10 %) |

About 1 000 plates are raised — to 8, 10 or 12 mm; none needed 15 or
20 mm (the longest pull-back, 300 mm, keeps a first bolt within what a
12 mm plate reaches, 346 mm). By the old measure 777 joints are better
and 147 worse.

Read with care, as before: **1 000 ends more are laid out — 1 270 more
on plates, 300 fewer bolted directly.** Where the plan that bolts some
ends of a face directly left another end for a hand detail, and the plate
with every end on it was refused by the bound, the layout now takes the
plate with every end (more ends laid out is its measure) — a thicker,
longer plate where two ends stood directly on the flange and a third was
left. The plates are held, at least 6 mm thick and within the bound; they
are more, not fewer (4 605 to 5 095). *The 147 joints worse*: 43 with
fewer ends (knock-ons: a plate not held as written, a turn weighed
otherwise), the others with as many ends on more plates; 6 joints are no
longer whole.

*With no series* (`plate_stock` empty) the run writes the steel, bolts,
plates and connections of before on the two towers compared; only the
words of the ends left for a gap thinner than the least plate thickness
differ (said above).

**The review's checks at 100 %, 20 % and 10 % of bolt capacity** (as
above):

| Check (rows failing at 100 % / 20 % / 10 %, of the rows checked) | Before | Thickness by the bound |
|---|---|---|
| Plate buckling | 1 598 / 956 / 422 of 1 600 | 2 261 / 1 367 / 633 of 2 267 |
| A plate's holding bolts | 2 792 / 264 / 24 of 3 966 | 3 157 / 271 / 21 of 4 563 |
| Bent plates' bend | 598 / 541 / 500 of 598 | 535 / 480 / 445 of 535 |

**Said plainly**: the plates raised are as long as the bound allows
(\\(KL/r\\) up to 200 from the work point to the first bolt, and the
check measures farther, to the plate's edge), so the buckling rows
failing rise with them — 633 at a tenth of the bolts' capacity where 422
were. The bound keeps a plate within the slenderness ASCE 10-97 3.4
allows a member; it does not make the plate pass the plugin's strut
check at its members' bolt capacity. Why that row fails as it does, and
what a thickness chosen by the checks would be, is worked out next.

### Why the bend and the plate buckling rows fail, by hand

(Investigated 2026-11-29 before letting the checks choose a plate's
thickness — the next step, not built. The rows are the joint checks' own,
with every member at its end bolts' capacity as in the review; ten
typical failing rows of each kind were worked by hand from the rows' own
numbers, kept privately. **No check is changed here**: what is more
severe than the mechanics is put as an open question.)

**The bend row** ([the bend's check](joint-groups.md)) takes the bend's
section — its length \\(w\\) by the plate's thickness \\(t\\), elastic:
\\(S = w t^2/6\\), \\(S_{in} = t w^2/6\\) — under the members' force
across the bend \\(P\\), the moment about the bend line

\\[ M = \sum |P|\, e \;+\; |P| \sin\vartheta \cdot d \\]

(\\(e\\): half the plate and the angle's centroid from the back of its
bolted leg, taken wholly by the plate, by size; \\(d\\): from the bend
line to the farthest holding bolt of the flat on the flange — the force
across a bend of angle \\(\vartheta\\) held by that flat as a cantilever)
and the moment in the plate's plane \\(M_{in}\\) = \\(P\\) times the
distance of the member's line from the bend's middle. Measured on the
805 bent plates of the run before (medians): a bend 49 to 59 mm long in
a 6 mm plate (\\(S \approx\\) 300 mm³: 0.1 kN m at 355 N/mm²); \\(e\\)
18 to 20 mm; \\(d\\) 29 mm at the plates folded 90°; the member's line
55 to 63 mm from the bend's middle. One row by hand — a bend 41 mm long
folded 90°, one bolt of 21.6 kN: \\(M\\) = 21.6 × (16 + 26) mm = 0.91
kN m on \\(S\\) = 41 × 6²/6 = 246 mm³: 3 618 N/mm²; \\(M_{in}\\) = 21.6 ×
119 mm = 2.56 kN m on 6 × 41²/6 = 1 681 mm³: 1 523; \\(P/A\\) 88; in all
5 229 of 355 N/mm², usage 14.5. So:

1. the section is a few centimetres of thin plate taken elastically;
2. the moment about the bend line is the member's whole force times 40
   to 60 mm (its eccentricity out of the plate, and at a 90° fold the
   cantilever to the holding bolts);
3. the member's line passes several centimetres beside the bend's
   middle.

At a tenth of the bolts' capacity 582 of 805 still fail (413 of the 425
folded 90°). **A thicker plate of the list**: at the bolts' capacity
none passes on 601 bends (20 to 25 mm on 164); at a tenth of it 6 mm
passes on 213, 8 mm on 185, 10 mm on 175, 12 to 20 mm on 232.

*More severe than the mechanics in part* (said, not changed): the lap's
eccentricity \\(P e\\) is shared between the member, the plate and what
holds them by their stiffness, and the plate at the bend is by far the
softest — the codes take the eccentric connection in the member's own
capacity; putting all of it on the plate's elastic section is an upper
bound (40 to 85 % of \\(M\\) at the small bends, about 40 % at the 90°
folds). *Right in kind*: the force across a 90° fold and the in-plane
moment are equilibrium — a thin plate folded 90° cannot pass a member's
force across the fold, only along it.

**The plate buckling row** takes a strut of Whitmore's width — **at most
the width the plate's sections take** — by the plate's thickness, over
the plate's free length with \\(K = 2\\) and \\(r = t/\sqrt{12}\\), on
ASCE 10-97 3.6's column curve; the free length runs from the member's
bolt nearest the joint to the nearest bolt of one of the joint's *legs*
on the same plate, else **to the plate's edge** (the bundled plugin's
own assumptions, each said on the safe side). Measured on the 1 577 rows
of the run before: the width is the capped one on **every row** (39 to
74 mm, the member's leg; median 45); the free length 169 mm (to the
plate's own nearest holding bolt, where it has one ahead: 69 mm);
\\(KL/r\\) 157; \\(F_a\\) 80 N/mm²; the demand 180 kN. One row by hand —
two bolts, 118 kN, 45 mm × 6 mm, free length 186 mm: \\(KL/r\\) = 2 ×
186 × √12 / 6 = 215, beyond \\(C_c = \pi\sqrt{2E/F_y}\\) = 106, so
\\(F_a = \pi^2 E/(KL/r)^2\\) = 42.8 N/mm²; 42.8 × 45 × 6 = 11.6 kN;
usage 10.2. So:

1. the strut is only as wide as the member's own leg: at yield a 45 × 6
   mm strip carries 96 kN — less than two bolts' capacity, whatever its
   length;
2. the free length runs to the plate's far edge with \\(K = 2\\); the
   plate's own holding bolts and the flange it lies on are not taken as
   holding it;
3. the demand — every member at its bolts' capacity at once — is several
   times what a light member carries itself.

**A thicker plate of the list**: at the bolts' capacity 8 to 12 mm
passes on 315 rows, 14 to 16 mm on 475, 20 to 25 mm on 491, none on 292;
at a fifth of it 6 to 8 mm on 823, 10 to 16 mm on 730; at a tenth 6 to
8 mm on 1 116. With the free length to the plate's nearest holding bolt
the thicknesses fall by about one step of the list.

*More severe than the mechanics in two respects* (said, not changed):
the free length past the plate's own holding bolts and over the flange
the plate lies on, and the width capped at the member's leg where the
plate is wider. \\(K = 2\\) stays the conservative assumption it is said
to be.

**The rows as they come out since 2026-11-29** (decisions 22 and 21
built: [the free length](#the-plate-buckling-rows-free-length-to-the-plates-own-holding-bolts-decision-22),
[the bend's eccentricity](#the-bend-rows-eccentricity-on-the-plate-up-to-its-yield-the-rest-in-the-member-decision-21);
the eight private towers as laid out with decision 19, every member at
its bolts' capacity, rows failing at 100 / 20 / 10 % of it):

| Check | As worked by hand above (before) | Now |
|---|---|---|
| Plate buckling | 2 242 / 1 357 / 633 of 2 246 | 2 208 / 408 / 117 of 2 246 |
| Bent plates' bend | 585 / 531 / 453 of 585 | 585 / 392 / 272 of 585 (at yield, passing and marked: none / 189 / 309) |
| A plate's holding bolts | 3 127 / 289 / 24 of 4 509 | 3 127 / 289 / 24 of 4 509 (unchanged) |

What fails now is no longer what was more severe than the mechanics: it is the strip as wide as the member's leg under several bolts' capacity, the moment in the plate's plane, the force across a fold — and the demand itself, every member at its bolts' capacity at once.

**What follows for the layout** (the next step, with open questions
in the roadmap): where load cases exist the checks can choose the
thickness — the forces are then the members' own. Without them, at the
bolts' capacity, most plates with a member of two or more bolts would
become 12 to 20 mm thick and every bent plate would be refused; whether
that, or a share of the capacity, or the member's own capacity is the
measure without loads is still to be decided.

### The plate buckling row's free length to the plate's own holding bolts (decision 22)

(Built 2026-11-29, in active development, not approved yet.
**Decision (2026-11-29):** *"22 ok"* — as recommended: the plate's own
holding bolts within the spread hold the plate, as a leg's bolts do; the
width's cap and \\(K = 2\\) stay. The code: `plate_checks::free_length`
(`free_length_how`, `FreeTo`). **No interface or plugin change**: the
length is OpenOHL's own and reaches the plugins as before
(`joint-check-moments`' `free-length`); only its value changes.)

The row's strut ([a plate in compression](joint-plates.md#a-plate-in-compression-an-assumption))
ran from the member's bolt nearest the joint to the nearest bolt of one
of the joint's *legs* on the plate, else to the plate's far edge — past
the plate's own holding bolts, as if nothing held it there. It now stops
at **the nearest of the plate's own holding bolts within the bolt
group's spread** (Whitmore's 30° about the gauge lines' middle, the same
test as for a leg's bolt): the bolts through the flange the plate lies on
(`leg_bolts`; a level plate's `also_bolts`) and the end bolts of the
member that holds it (`held_by`). Such a bolt clamps the plate onto the
flange: out of its plane the plate cannot move there. The row's notes
say it (*"the plate's free length in compression runs to its own nearest
holding bolt within D1's spread, 62 mm …"*).

**Conservative, kept:** the strut's width capped at the width the
plate's sections take (the member's leg on every row measured);
\\(K = 2\\) (fixed at one end, free to sway at the other — though the end
at a holding bolt does not sway); the flange under the plate between its
bolts not counted as holding it; a holding bolt outside the spread not
counted; another member's bolts not counted. Nothing here is NOT ON THE
SAFE SIDE: a plate's free length never runs past a point where the plate
is bolted down.

**Measured** (the review's rows on the eight private towers, the same
written files before and after — the layout does not change —, every
member at its bolts' capacity; rows failing at 100 / 20 / 10 % of it):

| Check | Before | With the holding bolts |
|---|---|---|
| Plate buckling | 2 242 / 1 357 / 633 of 2 246 | 2 208 / 408 / 117 of 2 246 |
| Bent plates' bend | 585 / 531 / 453 of 585 | 585 / 531 / 453 of 585 (unchanged) |
| A plate's holding bolts | 3 127 / 289 / 24 of 4 509 | 3 127 / 289 / 24 of 4 509 (unchanged) |

On 1 438 of the 2 246 rows the free length now runs to one of the plate's own holding bolts. At the bolts' whole capacity nearly every row still fails (a strip as wide as the member's leg carries less than two bolts' capacity even at yield, whatever its length); at a fifth of it 408 rows fail where 1 357 did, at a tenth 117 where 633 did.

### The bend row's eccentricity: on the plate up to its yield, the rest in the member (decision 21)

(Built 2026-11-29, in active development, not approved yet.
**Decision (2026-11-29):** *"21 ok and write it in the theory it will
need to be adapted based on the codes plugins"* — the recommendation
approved: keep the equilibrium parts of the bend's check and bound the
eccentricity moment \\(P e\\) by the plate's plastic moment at the bend;
beyond it the plate yields and the member takes the rest, as its own
check assumes. A change of the bundled code plugins' bend check, each by
its own code. The code: `bends::bend_eccentric`, the plugins'
`bends::check_bend_eccentric`, the additive interface
`joint-check-bends-eccentric`. **No format change.**)

**The mechanics.** An angle bolted by one leg onto a plate pulls along
its centroid line, a distance \\(e\\) out of the plate's middle plane
(half the plate and the angle's centroid from the back of its bolted
leg). The moment \\(P e\\) is not an equilibrium moment of the plate
alone: the member and the plate share it by their stiffness. Any share
\\(m\\) between 0 and \\(P e\\) on the plate, with \\(P e - m\\) bending the
member, is in equilibrium; a ductile structure carries the load if one
such share breaks no yield condition (the static, or lower-bound, theorem
of plastic limit analysis: W. Prager and P. G. Hodge, *Theory of
Perfectly Plastic Solids*, 1951). The design codes choose the share that
puts all of \\(P e\\) **in the member**: their rules for an angle bolted
by one leg are that choice (below, code by code). The plate at a bend —
a few centimetres of thin plate — is by far the softer part; it attracts
moment only until its section yields, never more than its plastic moment

\\[ M_{pl} = \frac{w\,t^2}{4}\, f_y \\]

(\\(w\\) the bend's length, \\(t\\) the plate's thickness; a rectangle's
plastic section modulus \\(w t^2/4\\), 1.5 times its elastic one), and
less where the section also carries the force across the bend and the
equilibrium moments.

**What OpenOHL sends.** Of the moment about the bend line
([the bend in bending](#the-bend-in-bending-2026-11-19)),

\\[ M = \underbrace{\sum_{\text{one leg}} |N_i (d_i \cdot a)|\, e_i}_{M_e}
 \;+\; \sum_{\text{others}} |N_i (d_i \cdot a)|\, e_i \;+\; |N| \sin\vartheta \cdot d \;+\; \dots \\]

the part \\(M_e\\) of **the single angles bolted by one leg whose own
check takes an eccentric connection** is sent beside \\(M\\). Everything
else stays an equilibrium moment as before: the force across the bend
held by the flat on the flange (\\(|N| \sin\vartheta \cdot d\\)), a frame
member's end moments, and the eccentricity of any member whose own check
does not take it (a tube, a built-up member, an angle the check is told
is connected concentrically) — *on the safe side*. The moment in the
plate's plane, the force across the bend and the shear along it are
equilibrium too and unchanged.

**The row** (both bundled plugins, each with its code's resistance):

1. with the whole \\(M\\) on the elastic section the row is worked out
   as before. Where it passes, it stays as it was: the plate carries the
   eccentricity elastically;
2. where it does not, **the bend is taken as yielding under the
   eccentricity**: the plate takes of \\(M_e\\) what its section has left
   (at most \\(M_{pl}\\)), the member the rest. The equilibrium parts
   alone — \\(N\\), \\(V\\), \\(M - M_e\\), \\(M_{in}\\), by the code's
   rule on the elastic section, as before — give \\(u_{eq}\\); the row
   shows \\(\max(u_{eq},\, 1)\\): **1 (at yield)** where the equilibrium
   parts pass, \\(u_{eq}\\) where they do not;
3. the row's words give both (*"… with the whole eccentricity √(σ² + 3τ²)
   1 647 MPa, above F_y 355 MPa — the bend yields under it: the plate
   takes at most what its section has left (its plastic moment w t² F_y/4
   0.16 kN m; the eccentricity 2.5 times it), the member the rest … Without
   it: … 313 MPa, 88 % of F_y … — shown: 100 % (at yield)"*), and the row
   is marked NOT ON THE SAFE SIDE with its three parts (below).

So a plate folded 90° under a force across the fold fails as before (the
cantilever \\(|N| \sin\vartheta \cdot d\\) is equilibrium), and so does a
bend whose member's line passes far beside its middle (\\(M_{in}\\)); a
plate bent by a few degrees no longer fails for the lap's eccentricity
alone — the moment a flat gusset under the same lapped angle has too,
where no check ever put it on the plate.

**By hand** (the plugins' tests; a bend 50 mm long in a 6 mm plate,
\\(f_y\\) = 355 N/mm²: \\(A\\) = 300 mm², \\(S\\) = 50 × 6²/6 = 300 mm³,
\\(S_{in}\\) = 6 × 50²/6 = 2 500 mm³, \\(M_{pl}\\) = 50 × 6² × 355/4 =
0.160 kN m). \\(N\\) = 20 kN, \\(M\\) = 0.45 kN m of which \\(M_e\\) = 20 kN
× 20 mm = 0.40, \\(M_{in}\\) = 0.2 kN m. With all of it: 66.7 + 1 500 + 80
= 1 647 N/mm², 4.6 times \\(f_y\\) — the bend yields (\\(M_e\\) is 2.5
times \\(M_{pl}\\)). The equilibrium parts: 66.7 + 0.05/0.3 × 1 000 + 80 =
313 N/mm², 88 % by ASCE 10-97 (93 % by SIA 263 with \\(\gamma_{M1}\\) =
1.05): shown 100 %, at yield, marked. With \\(N\\) = 30 kN and \\(M_{in}\\)
= 0.3 kN m the equilibrium parts give 387 N/mm², 109 % (114 %): fails.

**Code by code** (each clause read in the edition named; numbers only
from the documents).

*ASCE 10-97.* What it says: the eccentricity of load on an angle member
is provided for in the member's design — in compression by the effective
slenderness of 3.7.4.2 (normal framing eccentricity at one end, Eq.
3.7-6, or at both, Eq. 3.7-7; 3.12 says so in its first sentence), in
tension by 3.10.2's design stress of 0.9 \\(F_y\\) on the net area of an
angle connected by one leg (3.10.3; 3.13's first sentence); its
commentary on the analysis says that moments from normal framing
eccentricities are not calculated in the analysis but considered in the
member selection, and its commentary on 3.7.4 that normal framing
eccentricity means the bolt pattern's centroid between the heel and the
centre line of the connected leg. For other members 3.9.10 asks for the
bending stresses by 3.12. It has **no rule for a connection plate's
bending** and **no plastic section capacity**: allowable moments are the
design stress times the elastic section modulus (3.14.1). What the
program adds: the bound of the plate's share by its yield, with
\\(M_{pl} = w t^2 F_y/4\\) from mechanics, said in the row as the
program's rule; the equilibrium parts by Eq. 3.13-1 with 3.10.1 and
3.14.1 to 3.14.3 as before, the shear by von Mises' criterion.
*Conservative*: the elastic section and the peak stresses at one point
for the equilibrium parts.

*SIA 263:2013.* What it says: in a truss the bending from eccentricities
in and out of the plane is considered in the check of the bars (5.4.1.2);
a single angle placed eccentrically buckles about its minor axis with
\\(L_K = 0.9\,L\\) (5.4.1.6); a single angle bolted by one row has its
connection's resistance limited for the eccentricity (6.2.4.4; one bolt:
6.2.4.5; several rows: 6.2.4.6 asks for particular attention); for a
joint between an angle, by one of its legs, and another part, the
eccentricity is taken *either in the angle's section or in the other
part* (6.3.5.2, in the chapter on welded joints). A section's plastic
resistance may be used with internal forces worked out elastically where
the section's proportions allow it (4.3.4.1; 5.1.1.2: a plastic model of
the section must satisfy equilibrium and nowhere exceed \\(f_y\\); 5.1.3
for bending), with \\(\gamma_{M1}\\) of 4.1.3. What the program adds: it
takes the eccentricity **in the angle** — the plugin's member check has
it (5.4.1.2 in compression, 6.2.4.4 in tension:
[SIA 263](sia263.md#angles-bolted-by-one-leg-the-eccentricity)) — and
bounds the plate's share by its yield, \\(M_{pl} = w t^2 f_y/(4
\gamma_{M1})\\); the equilibrium parts by 4.3.5.4, formula (6), with the
elastic stresses (5.2.1, 5.2.6) as before. *Conservative*: no plastic
resistance is relied on for the equilibrium parts in the cold-bent zone
(Table 14 of 5.7.1.2 on the radius stays as it was). *An interpretation*:
6.3.5.2 stands with the welds; it is read as the code's general view of
an angle joined by one leg, the bolted case being covered by 5.4.1.2 and
6.2.4.4 to 6.2.4.6.

*EN 50341-1:2001* (no bundled structure-code plugin applies it; written
here for a plugin that does). What it says: lattice towers are normally
taken as pin-jointed trusses (7.3.5.2.1 a); bending moments due to normal
eccentricities are treated in the selection of the buckling cases
(7.3.5.2.1 c) 4) — annex J, J.9.1 (3): the end connections of bracing
members connected by one leg produce eccentricities and restraints that
affect the member's capacity, taken by the buckling case of Table J.1;
J.8 for the effective slenderness); an angle connected by one leg in
tension has the resistances of J.4.1 (one bolt; two or more bolts);
connections are generally nominally pinned (7.3.6.1.3); sections are
class 3 or 4 (7.3.5.3) with the cross-section resistances of J.4.2 to
J.4.4 on the effective elastic section and \\(\gamma_{M1}\\) of
7.3.5.1.1; for what it does not specify, ENV 1993-1-1 applies (7.3.1).
It has **no rule for a gusset plate's bending**. A plugin by it would
therefore take the eccentricity in the member through its buckling case
and J.4.1, check the bend's equilibrium parts by J.4.4's linear sum with
\\(f_y/\gamma_{M1}\\), and bound the plate's share as here — the bound
being this program's rule, not the standard's.

**NOT ON THE SAFE SIDE, said on every row that yields** — the plate is
taken as yielding at the bend and the member as carrying the rest:

- *what is left out*: how often the load comes back and the ductility of
  the cold-bent zone; a member's eccentricity beyond what its code's rule
  for an angle bolted by one leg covers (the plate's thickness adds half
  of itself to it: the practice's note on thicker plates);
- *why it can be unsafe*: a bend that yields again and again under a
  recurring load can crack (low-cycle fatigue) though every case passes
  once; a member with a larger eccentricity than its curve assumes
  carries less;
- *what makes it safe*: a plate thick enough that the bend stays below
  yield with the whole eccentricity under the loads that recur (the row
  then reads as before, below 100 %); the end bolted directly onto the
  flange or between two plates (no eccentricity at the bend); or the bend
  checked by hand for repeated loads.

**Conservative assumptions kept**: \\(M_e\\) by size, summed over the
members; only single angles whose own check takes the eccentricity count
towards it; the equilibrium parts as before (the cantilever to the
farthest holding bolt taken at the bend, the elastic section, the peak
normal stress and the shear at one point).

**A plugin without the new export** is called as before with the whole
moment on the bend (more severe); the row says so.

**Open question 37** (roadmap O44 L34): this reading — a row at yield
passes, shows 100 % and is marked. **Recommended:** keep; when the checks
choose a plate's thickness, prefer the thinnest listed thickness whose
bend stays below yield with the whole eccentricity. Taken as recommended
(2026-11-29) until decided: decision 23 is built so
([below](#a-plates-thickness-by-the-checks-where-load-cases-exist-decision-23)).

**Measured** (the review's rows on the eight private towers, the same
written files, every member at its bolts' capacity; rows failing at 100 /
20 / 10 % of it; "at yield": rows shown at 100 % and marked):

| Bent plates' bend | Before | With decision 21 |
|---|---|---|
| Rows failing at 100 / 20 / 10 % | 585 / 531 / 453 of 585 | 585 / 392 / 272 of 585 |
| Rows at yield (passing, marked) at 100 / 20 / 10 % | — | none / 189 / 309 |

At the bolts' whole capacity every bend still fails by its equilibrium parts — the moment in the plate's plane and, at the folds, the force across the bend. At a tenth of it 272 fail (453 before), 309 pass at yield, marked, and 4 pass below yield.

### A plate's thickness by the checks where load cases exist (decision 23)

(Built and measured 2026-11-30; in active development, not approved yet.
The code: `plate_by_checks`, `LayoutSettings::thickness_by_checks`,
`PlanCtx::thick`, `PlanCtx::no_bend`, `RAISED_BY_CHECKS`,
`BEND_BY_CHECKS`. **No check, interface, plugin or format change.**)

**Decision (2026-11-29):** *"23 ok"*. Before any force is known the
layout cannot check a plate: its thickness is the detailing practice's
least thickness, raised only by the bound of its free length (above).
The measure "every member at its bolts' capacity" is far too severe to
choose by — nearly every plate fails it at any listed thickness (the
hand calculation above). So:

- **Without load cases the checks do not choose.** The run says so in
  its notes (*"the plates' thickness not chosen by the checks (decision
  23): no load case …"*); the joint checks check every plate later with
  the forces, as before.
- **With load cases** (the file's own, or a table given on the command
  line) **the checks choose, after the run**:
  1. the written file is solved with its load cases and the joint
     checks' rows are worked out by the structure's code plugin, exactly
     as in the results;
  2. a plate whose **plate buckling row** or **bend row** fails — or
     whose bend passes only *at yield* (decision 21) — is weighed at
     every thicker thickness of the stock list (the detailing practice's
     list, else the program's series 6, 8, 10, 12, 15, 20 mm): the same
     written file with only that plate's thickness changed, the same
     member forces, the rows worked out again. A bent plate's two flats
     are one plate: one thickness;
  3. the plate takes **the thinnest listed thickness whose rows pass**.
     **Open question 37, taken as recommended (2026-11-29):** a thickness
     whose bend stays below yield with the whole eccentricity is
     preferred; a plate *at yield* (passing, marked NOT ON THE SAFE SIDE
     by its row) is taken only where no listed thickness keeps the bend
     below yield, and the run's notes count those plates;
  4. **a bent plate no listed thickness makes pass is not planned**: its
     end is left for a hand detail with the reason (*"… no listed plate
     thickness makes its bend pass: the bend 934 % at 7 mm, 122 % at the
     thickest listed, 20 mm …"*). A flat plate whose buckling row no
     listed thickness makes pass is said in the notes and left as it is
     (the checks show it failing, as before);
  5. the joints concerned — only they, and only joints this run wrote
     (a plate an earlier run or a person made at a joint the run leaves
     is not the layout's to change) — are **laid out again** on the
     written file with what was asked, and the written file is checked
     again — a thicker plate moves its
     members out and may change the plan —, at most four rounds (the
     program's bound on the extra work, not a standard's). What still
     fails as written is listed in the run's notes with why (a row that
     still fails at the thickest listed thickness; a row that does not
     change with the plate's thickness — not traced yet).
- **NOT ON THE SAFE SIDE for a type with height or leg extensions** (said
  in the run's notes since 2026-12-24, as with the
  [two plates](#two-plates-on-one-member-end-l33)): (1) the forces are
  those of the structure on its own feet, and the joints of an extension's
  own piece are not in them; (2) on an extension the forces at a joint can
  be larger, so a plate chosen here can be too thin there; (3) run the load
  cases on each extension, which checks the joints as they are laid out.

**The planner's inputs.** What the checks asked reaches a joint's plan as
two values the run tells it: per member the least thickness of the plate
its end lies on, with the row that asked for it, and the members refused
a bent plate. They are part of what a plan is made of (a plan kept
within a run is found again only for the same values), and a joint
something was asked of is planned on its own, never from the plan of a
joint like it.

**What is conservative, what is not.** The rows are the code plugin's,
unchanged, with the load cases' forces: no assumption is added. A plate
made thicker puts its members farther out of the flange by the extra
thickness — **NOT ON THE SAFE SIDE**, marked in the plate's note as every
plate thicker than its legs: *left out* — the analysis does not take an
end's seat out of the flange on a gusset plate; *why it can be unsafe* —
that offset is a moment at the member's end the member check does not
see; *what makes it safe* — the analysis at level 4 with the end's real
offset (O45 D). The forces are those of the file as first written: a
thicker plate changes the member forces only through level 4's offsets,
and each round solves the file as written again. The rows chosen by are
the plate buckling and the bend rows only; every other row of a plate
(its bolts' bearing, its net section, its block shear) falls with a
thicker plate and is checked in the results as before.

**To be adapted by the code plugins.** Which rows a code has for a plate
in compression and for a bend is the plugin's: the bundled ASCE 10-97 and
SIA 263 plugins give "plate buckling as a strut" and the bend row with
"(at yield)"; a plugin with neither gives nothing to choose by, and the
run's notes say how many plates had such a row.

**Turned off** by Lay out joints' tick "Plate thickness by the checks
(with load cases)" (on by default) or the command line's
`ohl-structure-layout run --no-thickness-by-checks`. Without load cases
nothing changes but the note (measured below).

**Open questions** (roadmap O44 L34):

- **38. The joints whole the step costs.** With one load case a tower,
  28 of 3 420 whole joints are no longer whole (a thicker plate moves its
  members out; an end refused a bent plate is left), for 458 ends on
  plates the checks pass and 58 bent plates fewer. **Recommended:** keep
  it on by default — a joint counted whole with a plate that fails its
  check is not a joint a person can pass quickly; the tick and the
  command line's flag turn it off.
- **39. Plates still failing as written** (160 of 2 285 with such a
  row). Some fail at 20 mm too; at others the plate buckling row does not
  change with the plate's thickness, which is not traced yet.
  **Recommended:** trace the second kind first (the row's strut may be
  another ply); then, for a flat plate no listed thickness makes pass,
  leave the end for a hand detail as a bent plate's is, said — today it
  is only said.

**Measured** (the eight private towers, each with a load table of one
case; against the same run without the step): 2 285 plates had a plate buckling or a bend row; 458 ends lie on a plate the checks made thicker (plates of 6 mm 3 565 to 3 225, 8 mm 620 to 642, 10 mm 420 to 514, 12 mm 164 to 241, 15 mm none to 25, 20 mm none to 29), 19 ends were refused a bent plate (bent plates 585 to 527), the joints concerned were laid out again twice a tower (17 rounds in all), and 160 plates still fail one of the two rows as written (a row failing at 20 mm too, or one that does not change with the plate's thickness — not traced yet); no bend is left at yield. Joints whole 3 420 to 3 392 of 6 852 (28 lost, none gained: a thicker plate moves its members out, a refused bend leaves its end), ends laid out 12 752 to 12 710, plates 5 072 to 4 966, clashes left 182 as before. The review's rows on the written files, every member at its bolts' capacity, failing at 100 / 20 / 10 %: bends 585 / 392 / 272 of 585 to 525 / 301 / 196 of 527, plate buckling 2 208 / 408 / 117 of 2 246 to 2 150 / 296 / 66 of 2 225, holding bolts 3 127 / 289 / 24 of 4 509 to 3 069 / 248 / 25 of 4 467. Time: the run's CPU 44 % more (3 161 to 4 546 s on the eight towers; the step itself 286 s by the clock in all, about 36 s a tower). Without a load table the smallest tower's file is byte for byte the one before, with the note.

### One bolt through two light ends and the flange (decision 2)

Built 2026-11-29, in active development, not approved yet
(`LayoutSettings::shared_bolt`, on; `joint_layout::land_shared`; the
module `shared_bolt`; structure file version 33).

**What the review found, and the decision.** Where two light ends
meet on one flange, each wants the same few centimetres of the flange's
band, and the layout before gave each end a bolt of its own: the second
end's nut would sit in the first end's leg on the flange's other face, so
the second went onto a plate (with two holding bolts) or was left. Decision 2 (2026-11-28): *one bolt through two redundants and the
host*, with answer 1's second half — the ends' lines through the common
bolt point on the flange's gauge band.

**The rule.** On a face that would go onto a plate, an end that cannot be
lapped ([lap first](#lap-first-step-2-decision-1)) is paired with
an end already placed in the same plan where all of this holds:

- both are single angles lying flat, **not legs, with one bolt each**, not
  pulled in flat, not on a bent plate, a splice's cover or between a
  built-up member's angles, and nothing of the joint bolts onto the end
  already placed;
- they bolt onto the **same member**, on the **two faces of one flange**
  (the faces back to back, the flange's thickness apart);
- the end already placed is **bolted directly** (not on a plate) and does
  not share its bolt yet;
- **their bolts are the same** — diameter, grade, library bolt (the decided rule of 2026-11-27, one bolt size per joint; a member's own bolt
  is never changed by the layout): where they differ the pair is left
  unshared and the note says so, with both sizes.

Both ends are then **placed anew with one common bolt point** G on the
flange's band (between the root fillet, the nut clear of it, and the toe's
edge distance, as for a lapped end). Each end's line is moved sideways so
that it runs through G — its `shift`, at most the shift limit — and the
end is slid along itself so that its one bolt is at G (its cut, within the
longest pull-back either way, below 0 where its steel runs past the work
point; never below a least cut a clash asked). Each end keeps a lapped
end's rules: its steel on the flange's side of the heel (inner face: of
the root fillet), not past the toe, clear of the ends of its own face and
of everything else laid out or fixed — only the *other end of the pair*
behind the face and its bolt are not in the way: they are the shared
bolt's own plies. Of the points that fit — a 2 mm grid over the band and
the first end's bolt where it lay — the one that makes **the larger of the
two shifts least** (then their sum) is taken; at most 80 points are
worked out in full, the nearest first (the program's bound on the time).
Where nothing fits, nothing is shared: the end goes on as before (a
sideways move, a plate, or left).

**Two ends on the same face are stacked on one bolt only where the
detailing practice allows it** (decision 25, below; off by default).
Otherwise the run's pass that bolts an end on a
flange's **other face** (L10: half a turn of its member, weighed on the
whole tower, kept only where its joints lay out more ends or as many on
fewer plates and none fewer anywhere, and applied only where the end's leg
then lies no farther from the work point across the flange) now takes
such a face of **any single angle's flange**, not only a leg's or a
chord's, where every end of the face is a light one-bolt end: one of them
is tried on the other face and the two may then share.

**What it is physically.** One bolt through three plies: the first end's
leg, the flange, the second end's leg; head on one leg, nut on the other.

- *The bolt's shear.* At the first end's face of the flange the bolt is
  sheared by that end's force, at the second end's face by the second
  end's force: **one shear plane for each end's own force**. Each end's
  check is its own, as before, with its own force, one plane, its own
  bearing and its own end and edge distances. (It is not a bolt in double
  shear: the two planes carry different forces.)
- *The flange's bearing at the one hole* is under **both forces
  together**. The joint checks' group of the bolts onto a member
  ([joint groups](joint-groups.md)) sums, case by case, the forces of
  bolts that are one physical bolt and checks the member's bearing and
  distances under the resultant: the shared bolt is one bolt of that
  group, carrying both ends (the group's note says so). The same-case
  vector sum is the true load on the hole — nothing is added or changed
  in that check.
- *The grip* is the three plies; the bolt is longer by the second leg.
  Drawn once (by the end on the flange's outer face, else the first by
  id), counted once in the bill of material with that grip; the other
  end keeps its hole.
- *Not checked, said:* the bolt's bending over the longer grip (as for
  every bolt here: the codes' shear and bearing rules for packs this thin
  take it as covered); the leg under the head and the nut is 5 to 8 mm
  steel as at any lapped end.

**The eccentricity.** A lapped end's bolt lies off the centroid line of
the member bolted onto — the normal framing eccentricity of an angle
bolted by one leg, which the codes' rules for such angles cover (ASCE
10-97 3.7.4.2's curves with C3.7.4's condition; SIA 263:2013 6.3.5.2:
the eccentricity taken into account in the angle's section or in the
other piece). The **shift** is more than that: the member's line no
longer passes through the work point. ASCE 10-97 5.1.3 asks for members
connected with minimum eccentricity and C2.4 leaves only the normal
framing eccentricities out of the analysis; SIA 263:2013 6.5.1 asks for
the moments where the centroid lines do not meet. So the shift's moment
(force × shift) belongs in the analysis: it **is** there at level 4 (the
end's `shift`, a rigid end offset) and at level 3 with *Estimated
eccentricities* on; at level 3 without that option it is **NOT ON THE
SAFE SIDE**, said in each end's note with its three parts — *left out*:
the moment of the end's force times its shift in the member bolted onto
and in the end's own member; *why it can be unsafe*: a slender host or a
member near its capacity gets a bending no check sees; *what makes it
safe*: that option or level 4, or both members having that reserve. The
shift limit (the layout's setting, 30 mm to start with) bounds it.
*Conservative choices, marked:* the larger of the two shifts made least
(not their sum, not the plate saved); the first end moved only together
with the second.

**Written and read.** Each end's `shares_bolt` names the other
(structure file **version 33**, written only where an end shares; the
layout's automatic value as its `cut` and `shift`: a run again takes it
out and plans afresh; a user may give it by hand). The joint details take
the pair as one bolt only where it still holds — both ends naming each
other, one bolt each, onto the same member, the bolts' axes opposite,
their places within 1 mm across the axis (the program's value), the same
size and grade; else **the mark is void and said** in the end's notes,
and the two bolts are drawn, counted and tested as two (in one place:
the clash check shows it). The clash check takes the shared bolt as
bolted through both ends; the run's check that two ends' holes in one
member do not overlap takes the pair as one hole.

**Measured on the eight private towers** (6 852 joints; the run without
it is the run before, byte for byte on all eight):

| | before | with the shared bolt |
|---|---|---|
| joints written | 5 547 | 5 547 |
| joints whole (honestly counted) | 3 465 | 3 473 |
| clashes left at written joints | 182 | 182 |
| ends laid out | 12 929 | 12 941 |
| ends bolted directly / on plates | 5 508 / 7 448 | 5 589 / 7 379 |
| one-bolt ends on plates | 5 211 | 5 142 |
| plates (bent) | 5 041 (479) | 4 999 (479) |
| unheld plates | 0 | 0 |
| ends sharing a bolt (pairs) | — | 102 (51, at 51 joints) |
| CPU time (user), s | 2 886 | 2 983 |

Joint by joint: **50 better, none worse**, 8 more whole, none lost. The 51
pairs bolt onto legs (16), bracing members (31) and redundants (4); their
shifts are 4.7 to 23.3 mm, the median 13.8 mm, nine in ten at most
19.3 mm; 72 of the 102 ends run past the work point. The checks of the
review at the members' bolt capacity (100 / 20 / 10 %), at the joints
written: the bend rows 479 / 424 / 389 of 479 and the plate buckling rows
2 263 / 1 369 / 633 of 2 269 as before (no bent plate and no plate with a
Whitmore width went); the holding bolts 3 149 / 276 / 21 of 4 579 before,
3 126 / 276 / 21 of 4 537 after (42 plates fewer).

**Reading.** The effect is small, as counted before building: of the
light ends that could not be lapped, 1 117 had the nut in a light end on
the flange's other face, but for only 114 was that the only thing in the
way, and a pair shares only where both ends then fit at one point within
the shift limit with the same bolt. The large group — 4 598 light ends
with a light end of the joint in the **same** face in the way, the only
blocker for 1 747 — is reached only through the other face (38 member
turns differ from the run before) or by stacking, which is not built
(question 25). Looked at, 21 of the 50 joints before and after: two light
ends at a chord, each on its own small plate with two holding bolts,
become two ends on one bolt with no plate; a K of two light ends on one
plate becomes the same; two light ends in line on the two faces, each
with its own bolt 25 to 50 mm apart, come onto one bolt; at one joint two
clashes go with the second bolt.

### Two light ends stacked on one face (decision 25)

**Decision (2026-11-29):** stacking is a practice option, off by default,
with a pack plate (no joggle), the plane next to the flange checked for
the sum of the two forces' magnitudes. Built 2026-12-02, in active
development (not approved yet): the detailing practice's
`faces.stack_light_ends` (`DetailingPractice::stack_light_ends`,
`LayoutSettings::stack_light`; **structure file version 35**, the
practice's own format version 4).

**What is made.** Where the lap first rule cannot land a light one-bolt
end (not a leg) on its flange and another light one-bolt end of the
**same face** qualifies (a single angle flat on the flange, the same bolt
size and grade, nothing bolted onto either), the two are placed anew
with **one bolt through three plies**: the lower end's leg flat on the
flange, the upper end's leg on the lower end's leg, the flange behind.
Each line is moved sideways to the common bolt (its shift, at most the
shift limit) and slid along itself; of the places that fit — the lower
end's bolt where it lay, then a 2 mm grid over the flange's band — the
one that makes the larger of the two shifts least. Both orders (which
end lies below) are tried, the end in the way as the lower one first.
The upper end is written with `stacked_on` naming the lower one.

**The pack.** The lower end's leg *is* the upper end's packing: the
upper end lies that leg's thickness off the flange, held on it by the
common bolt. No separate pack plate is made and nothing is joggled (an
upper end bolted beside the lower leg on a pack plate of its own is not
built: open question 40).

**What must fit** (all checked before the pair is taken): each bolt on
the flange's band between the root fillet (the nut clear of it) and the
toe's edge distance; each end's steel on the flange's side of the heel,
clear of the other ends of the face and of the fixed steel as a lapped
end's; and the **upper end's leg clear of the lower end's outstanding
leg and root fillet** — it lies on the flat of the lower leg only (no
gap is asked between the two: they bolt together; the upper leg's edge
may reach the fillet's start). This last rule is what decides most
pairs. Why it is rare: about the common bolt the upper leg needs its end and edge distances of steel (20 mm and more for an M16 bolt), while the lower angle's root fillet starts only its gauge less its thickness and root radius from the bolt (13 mm for a 45 × 5 angle with its bolt 25 mm from the heel) — two angles of the same small size cannot lie leg on leg about one bolt; it fits where the lower leg is much wider than the upper one, or the two run nearly parallel.

**The checks.** The upper end keeps its own check: one shear plane
(between the two legs), its own force, its own bearing and distances.
The lower end's bolt is sheared next to the flange by both forces: the
joint checks take the upper end as laid onto the lower one (the groups
of a member's end bolts with the ends laid onto it, L14) and add its
force **by its size along the lower end's own force — the sum of the two
sizes**. *Conservative assumption:* two forces never add to more than
the sum of their sizes; the true resultant is smaller wherever the two
members are not in line and both in tension or both in compression. The
flange's bearing at the hole is checked the same way (one hole, the
lower end's, with the upper end laid onto it). No rule of a code plugin
changes: the plugins receive the forces as for any end with ends laid
onto it.

**NOT ON THE SAFE SIDE — the upper end's offset.** *Left out:* the upper
end's line lies the lower leg's thickness farther out of the flange's
face than an end bolted directly; the moment of its force times that
offset, in the member itself and in the member both bolt onto, is in no
check. *Why it can be unsafe:* a code's rule for an angle bolted by one
leg takes the member lying on what it bolts onto; a slender member or
one near its capacity has no reserve for the added eccentricity. *What
makes it safe:* a member with that reserve, or its capacity taken with
that offset by hand. Said in the run's notes at every stacked end,
together with each line's sideways shift (as for the shared bolt).

**The joint details** lift the upper end by the lower leg's thickness,
draw and count **one bolt** (the upper end's, its grip through the three
plies) and take the bolt as bolted through both ends in the clash check.
A `stacked_on` that no longer holds — the other end gone, not on the same
flange and face, not one bolt each, the bolts apart by more than 1 mm
across their axis or of different sizes — is void and said; both ends
then count their own bolt and the clash check shows the two in one place.

**Measured** (the eight private towers, the practice's option on against
off): with the option on no pair is stacked on any of the eight towers (6 852 joints, 9 794 one-bolt ends) — the written files are those without it byte for byte: joints whole 3 392, plates 4 966, ends laid out 12 710, no joint better or worse, the run's time the same (3 227 and 3 158 s of CPU, within the noise); on invented joints a 45 × 5 end stacks on a 100 × 10 end, two 45 × 5 ends do not. Off (the default), the files are those of before byte for
byte.

### A plan's level end onto a horizontal a few degrees out of its plane (decision 29, first part)

(Built 2026-12-03, in active development, not approved yet. **Decision
(2026-11-29):** as recommended — "a plate in the plan's plane bolted onto
the horizontal flanges of the members meeting there, held as review point
7 asks, no weld; where only a leg is there, by hand". No file format
changes; no check and no code plugin's rule changes.)

**What was counted first** (the eight private towers as written before
this step: 6 852 joints, 3 392 whole). 635 level ends are left with their
leg more than 20° off the flange they would bolt onto — the diagonals and
struts of a horizontal plan arriving at a leg —, at 461 joints, the only
cause at 214. A member with a level flange meets nearly all of them: at
242 ends two or more such flanges lie within 2° of the end's axis, at 175
one within 2° and another within 10°, at 128 the nearest lies 2° to 5°
out, at 88 5° to 10° out, at 2 farther. So the forms that should reach
them exist — a member ending at the joint named by the plane the end's
axis lies in
([L13](#an-ends-host-chosen-by-the-plane-its-axis-lies-in-l13)), the
level plate across two horizontals
([L20](#a-level-plate-across-two-horizontals-l20)) — but both ask for a
flange within 2° of the end's axis. Traced on two of the towers (99 such
ends): **44 never get a name by their plane** — at 32 a horizontal of a
class and width that may carry the end ends at the joint with its
outstanding leg 2° to 5° out of the plan's plane (the slope of a tapered
face: Orient angles turns a face member's other leg out of the tower,
square to the face), at 8 the horizontal is lighter than the end, at 4
there is none; **55 are named and the plan with the name fails**: the
plate on the horizontal would run into another part (29), the end lies
on the inner face of the horizontal's flange towards its other leg and a
bent plate round that leg finds no room for its own bolts (8), no roll
lays the end flat there and the practice makes no welds (8), a clash
after writing (5), others (5). The run then plans the joint with the end
where the file draws it and says the leg's flange, which hides those
reasons.

**The rule** (`joint_layout::named_hosts`, `host_ending_within`,
`LayoutSettings::level_near`, **off by default** for what was measured
below; tried with 10° — `LEVEL_NEAR_OFF`, the program's value, not a
code's). For a level end (within 5°, a
single angle) whose axis runs **more than 20°** (`LEVEL_PLATE_FROM`, the
decision's limit) out of the flanges of what today's rule names for it,
not in line with a member at the joint, for which neither L13 nor L20
names a member: a **level** single angle **ending** at the joint whose
flange's plane the end's axis runs out of by at most the setting is named
what it bolts onto — under L13's other conditions (not one part with a
member there, not running through, not in line with the end, not bolting
onto it, of a class at least the end's and as wide where of its class),
the flange nearest the end's axis first (to half a degree), then the
class, the wider, the id.

**The member's roll** (`layout_run`, with the turns). L13 takes a name
back where no one roll lays every end of the member flat within 2°; an
end named by this rule cannot lie flat on its flange (its axis runs out
of it), so it asks nothing of the roll beyond the setting: the member's
other ends decide the roll (all its ends so named: the middle of their
turns — its leg level, in the plan's plane); where that roll leaves the
named end farther off than the setting, the name is taken back as L13's.

**What the plan then does** is what it does for any end a few degrees
off its flange: bolted flat where only a twist of at most 5° with its own
line within 2° of the face
([decision 5 and 19](#ends-a-few-degrees-off-their-flange-bolted-flat-decision-5)),
else onto a **plate bent by as much**
([L3](#a-plate-bent-by-a-few-degrees-l3)) — the flat on the horizontal's
flange, bolted to it by its own holding bolts, as many as its member
bolts on the larger side (review point 7), its thickness from the stock
list; no weld. The bend's own check, the plate's checks and the end's
eccentricity are those of every bent plate (nothing new is assumed; the
bent plate's NOT ON THE SAFE SIDE notes apply as they stand). The
horizontal **ends** at the joint, so its own end bolts carry the plan
member's force too (L14's path, checked). **Weighed joint by joint** as
L13's names: the run's as-drawn pass plans the joint once more without
the name and keeps that plan where it lays out as many ends or more on no
more plates.

**Where only a leg is there** (no level member ends at the joint within
the setting), the end is left for a hand detail with its reason, as
before.

**Measured** (the eight private towers with the rule at 10°, against
the step before; the load tables with one case a tower): joints whole 3 392 → 3 392 (none gained, none lost); 44 joints better (more ends at 24, as many ends on fewer plates at 20) and 38 worse (fewer ends at 19, as many on more plates at 19) — the weighing is joint by joint, and a member's roll decided anew moves its ends at its other joints; ends laid out 12 710 → 12 715, plates 4 966 → 4 996 (bent 527 → 554), clashes left after writing 182 → 190, the level ends left more than 20° off 635 → 616 (at 461 → 446 joints); the run's time unchanged (3 220 → 3 223 s of processor time).
With 5° instead of 10°: the same files byte for byte on all eight towers (no end 5° to 10° out keeps its name). **So the rule is off by default**: it
makes no joint whole, and it leaves nearly as many joints worse as
better. `ohl-structure-layout run --level-near 10` turns it on; without
it the files are those of before byte for byte (run on two of the
towers).

**Weighed member-wide since 2026-12-03** (decision 30's sum over the
member's joints, [below](#a-refused-turn-weighed-once-more-as-a-sum-over-the-members-joints-decision-30)):
with 10°, 117 members weighed on the eight private towers, the names kept at 8 of them (all on one tower) and refused at 109 (the member's joints together lay out no more ends, or one of them is laid out worse); 8 joints better (more ends), none worse, joints whole 3 455 as before, ends laid out 12 963 → 12 971, plates 5 112 → 5 128, clashes left after writing 210 at 89 joints as before; the run's processor time 3 322 → 4 078 s (the tower is laid out twice more for the weighing).

**Still to build** (decision 29's plate itself, open question 41): the
ends whose plan with a name fails — most of all a plate on the
horizontal that would run into another part — need the plate laid in the
plan's plane across the horizontals' level legs clear of the leg, with
its own outline; the run's notes should also say the reason the plan
with the name failed, not only the leg's flange.

### Why a plan with a name failed, said and counted; the plate's first two rules (decision 29, question 41)

(Built 2026-12-03, in active development, not approved yet. No file
format changes; no check and no code plugin's rule changes. The two rules
are settings, **off by default** for what was measured below.)

**Said in the notes.** Where the run names what a member bolts onto, the
plan with that name does not lay the member out and the joint planned
again where the file draws it is kept, the note of that joint now ends
with the reason, member by member: "…; with the name — G onto H: on a
plate on H, the plate would run into D (…)" — the plan's own words for
the member, a clash after writing, "laid out there, the joint no better
for it" or "the joint not written". Before, only the reason of the plan
kept was said (the leg's flange), which hid why the horizontal did not
take the end. The written files do not change (the eight private towers:
the same byte for byte).

**Counted with it** (the eight private towers as written with the
defaults of 2026-12-03: 6 852 joints, 3 455 whole). 635 level ends are
left more than 20° off the flange they would bolt onto, at 461 joints
(the only cause at 231). By what the notes say of the plan with a name
— ends / joints (joints where the family is the only cause):

| the plan with the run's name | ends | joints (only cause) |
|---|---|---|
| never named (no horizontal within 2° of its axis ends there, or it is lighter) | 280 | 240 (123) |
| named, its plate would run into another part | 158 | 115 (50) |
| named, its outstanding leg points towards the flange | 53 | 53 (29) |
| named, no roll lays it flat and the practice makes no welds | 35 | 35 (27) |
| named, its plate cannot get its holding bolts | 34 | 31 (13) |
| named, a clash after writing | 27 | 25 (6) |
| named, the inner face (towards the horizontal's other leg) | 19 | 17 (11) |
| named, the joint not written with the name | 15 | 8 (6) |
| named, bolts off the steel or outside the plate after writing | 13 | 13 (4) |
| named, the pull-back | 1 | 1 (0) |

Of the 158 ends whose plate would run into another part (154 with their
geometry read): at 118 the horizontal lies on the end's side of the work
point, at 36 on the far side (more than 90° from the end); at 18 the
plate carries ends leaving on both sides of the work point. What the
plate runs into is a face diagonal ending at the joint (58), a member
running on through it (47: a horizontal, a redundant), the leg (39),
another member ending there (10).

**Traced** (two of the towers, the plan's own geometry printed for every
such plate). Two causes, neither of them the name's 2° tolerance: (a)
one plate takes **every** end named onto a horizontal, also one leaving
on the far side of the work point — the part of the plate no cut may
take (the legs over their bolts) then spans the work point, where the
leg stands; (b) a face diagonal or the leg's flange passes **through the
plate's thickness** between the horizontal's steel and the end's bolts,
under the end's own leg: the end is pulled back only as far as its own
steel asks (the diagonal passes under it), so the part of the plate
under the end overlaps the diagonal by a few millimetres to a few
centimetres and no straight cut clears it.

**The two rules** (`LayoutSettings::level_side`, `plate_back`; both off
by default):

- **The horizontal on the end's side** (`level_side`,
  `joint_layout::far_side`): a level end is named by its plane (L13's
  name, L20's first holder, the name a few degrees out above) only onto
  a level member ending at the joint that runs at most 110°
  (`LEVEL_SIDE_MAX`, the program's value, not a code's: an end square to
  the horizontal still lies on its flange beside the work point) from
  the end; of a level plate's two holders the one on the end's side is
  the one the plate lies on. Where only a horizontal on the far side is
  there, the end keeps today's choice — by hand at the leg, as the
  decision says.
- **The ends pulled back until the plate under them is clear**
  (`plate_back`: `Level` for a plate within 10° of level — a horizontal
  plan's plate —, `All` for every flat plate): where the outline stopping
  short of the work point still runs into something after its straight
  cuts, the ends on the plate are pulled back along their own lines,
  5 mm at a time, until the outline round them is clear and still lies
  on the flange — each within the longest pull-back and its own length,
  no end whose cut is given by hand, no bolt of a member left as it is
  off its steel. The plate's free length stays bounded as for every
  plate (the first bolt within 28.9 plate thicknesses of the work
  point): where the pull-back passes that bound, the thinnest stock
  thickness that reaches is taken, none that thick: not pulled back.
  Said in the plan's notes ("a plate on H for G: its ends pulled back
  25 mm more, so that the plate under them stops clear of D …"). The
  plate's holding bolts, its checks and the clash check after writing
  are those of every plate; *nothing new is assumed*: a longer free
  length is a thicker plate or a plate the checks fail, never unsaid.

**Measured** (the eight private towers against the defaults of
2026-12-03, the load tables with one case a tower; 6 852 joints, 3 455
whole, 12 963 ends laid out on 5 112 plates):

| | joints whole | joints better / worse | ends laid out | plates |
|---|---|---|---|---|
| the horizontal on the end's side alone | 3 455 → 3 455 | 3 / 2 | 12 963 → 12 963 | 5 112 → 5 111 |
| with the ends pulled back, level plates | 3 455 → 3 455 | 9 / 3 | 12 963 → 12 966 | 5 112 → 5 110 |
| with the ends pulled back, every flat plate | 3 455 → 3 457 (2 gained, none lost) | 28 / 9 | 12 963 → 12 979 | 5 112 → 5 114 |
| the last with the names a few degrees out (10°, weighed member-wide) | 3 455 → 3 457 | 36 / 9 | 12 963 → 12 987 | 5 112 → 5 130 |

A joint is better where more of its ends are laid out or fewer plates
carry them, worse the other way. The clashes left after writing go from
210 at 89 joints to 218 at 91 with the ends pulled back; the run's time
does not change beyond the scatter between two runs.

**So both rules are off by default**: the naming rule alone and the
pull-back on level plates make no joint whole, the pull-back on every
flat plate two of 6 852, and the joints laid out better stand against
joints laid out worse and a few more clashes left. The
horizontal on the far side was rarely the only thing in the way (the end
on its own side fails on a face diagonal as well), and a pull-back
within the bounds seldom clears a diagonal that crosses the whole width
of the horizontal's level leg: of the 158 ends whose plate ran into
another part 16 get clear, and 20 more ends then stop at a plate that
cannot get its holding bolts (a plate stopping short is not grown along
the horizontal for them). The names a few degrees out on top lay out 12
of the 280 ends never named, on 16 plates more and a run about a
quarter longer, and make no joint whole. `ohl-structure-layout run --level-side`
and `--plate-back level` (or `all`) turn them on; without them the
written files are those of before byte for byte (run on one tower).

**Still to build** (the plate itself, open question 41): the largest
family is the ends **never named** (280): a horizontal 2° to 10° out of
the plan's plane (the name a few degrees out, above, reaches those, and
its plans then fail as the named ones do), a horizontal lighter than the
end, or none. For the named ones the count says where the plate has to
change: its outline must pass a face diagonal standing in its thickness
(a notch or a plate on the other face of the level leg — the outline is
convex today), the end's half turn must be weighed with the plate (53
ends with the outstanding leg towards the flange), and the plate must be
allowed to grow along the horizontal for its holding bolts when it
stops short of the work point (34).

### A plate on a built-up member's angle held by its own bolts (decision 31, first part)

(Built 2026-12-03, in active development, not approved yet. **Decision
(2026-11-29):** as recommended — built-up members next: first the end
lapped or bolted onto the flange of the nearer angle, then built-up
members arriving, then a plate joining ends where nothing runs through.
No file format changes — the structure file version stays 35 —; no check
and no code plugin's rule changes. `LayoutSettings::built_up_holds`, on;
`ohl-structure-layout run --no-built-up-holds`.)

**What was counted first** (the eight private towers as written before
this step: 6 852 joints, 3 392 whole). Built-up members keep 467 joints
from whole as the only cause, in two families:

- **Ends bolting onto a built-up member**: 485 ends at 277 joints, the
  only cause at 138. Every such member's angles are known: 306 ends bolt
  onto a bracing member or redundant of two angles back to back, 179
  onto a built-up leg; the member runs on through the joint at 385. The
  ends are single angles — 295 bracing, 190 redundants; 216 with one
  bolt, 159 with two, 110 with three or more — and lie flat on the angle
  facing them (304 within 2°). So the first clause of the decision — the
  end on the flange of the nearer angle — is what the layout already
  tries: the end is seated on the angle facing it
  ([J6](#plates-on-a-built-up-member-j6)), bolted where its bolts land,
  slid along its line ([lap first](#lap-first-step-2-decision-1)), moved
  sideways ([L5](#ends-moved-to-bolt-directly-one-bolt-through-the-leg-looked-into-l5)),
  else its face goes onto a plate on that angle. The words these ends
  are left with ("built up: a plate on it is drawn through the work
  point") are those of the plan without that plate, which the joint's
  guard falls back to. **Traced on two of the towers** (143 such ends,
  the plan with the plate against the plan without): at **52** the plate
  on the angle got **no holding bolts** — none were made onto a
  built-up member's angle, and since [step 3](#plates-that-are-real-step-3)
  a plate without them is not planned; at 38 the plate would run into
  another part; at 33 the plan with the plate lays the end out but is
  not kept (it lays out no more ends, or as many on more plates, than
  the plan without); at 12 a member left as it is would lose a bolt off
  the end; 8 others (no weld, the pull-back, holding bolts that do not
  fit).
- **Joints where only built-up members end**: 329 joints, counted apart
  as "nothing to lay out". 584 built-up ends, every one two angles back
  to back — 440 bracing, 144 redundants; one bolt at 152, two at 252,
  three at 128, more at 52; 332 name nothing they bolt onto, 180 a
  built-up member, 72 a single angle. At 63 of these joints two
  built-up members only run on (nothing bolts there; with 8 more where
  four do: [counted again](#built-up-members-arriving-counted-before-the-form-decision-31-second-part-open-question-44)).

The first family's largest reason is a missing form the layout already
half makes, so that is built first; the second family needs the built-up
member as the *arriving* end — a new form (open question 44).

**The rule** (`joint_layout::hold_flat_as`, `joints::plate_leg_arrival`).
A flat plate on the **outer face of an angle of a built-up member** whose
angles are known (two back to back, two in a star, four in a cross) gets
its own holding bolts **through that angle's flange**, exactly as a plate
on a single angle does: as many as its members' bolts on the larger side
(review point 7), each clear of the root fillet by the nut, of the toe by
the edge distance and of the holes there, inside the plate — the plate
grown along the member for them where needed, its grown outline clear of
the member's other angles and of everything else. Written as the plate's
bolts onto the member it lies on (`[plate.leg_bolts]`, no `leg`: the
plate tells the flange); the joint details read them on the angle the
plate lies on — the one facing the first member on the plate, as the
plate itself is drawn —, each along the member from the work point and
across that flange from that angle's heel, through that flange and the
plate (one shear plane). The clash check, the joint checks (the holding
bolts' group, the flange's bearing with that angle's thickness, the
plate's own sections), the honest count and the close-up take them as
any plate's holding bolts. A plate **between** the angles is held as
before ([L15](#a-plate-between-a-built-up-members-angles-l15)); a
built-up member whose angles are not known gets no such plate, as
before. The rule holds a plate **an end lies flat on**: a plate on such
an angle that carries only bent or welded plates gets no bolts of its
own from it, as before (the joint details would not read them there;
since 2026-12-05 a bent plate's flat on such an angle is held by bolts
naming that angle — [question 50 (a)](#a-plate-bent-round-an-angle-of-a-built-up-member-question-50-a)).

**NOT ON THE SAFE SIDE, said in the run's notes for each such plate**:
the plate's force enters **one angle** of the built-up member. *What is
left out*: the stitch bolts and packing that pass this force on to the
member's other angles are not checked (their shear between the angles
next to the joint; the member check takes the built-up section whole and
marks its stitch bolts as not checked too). *Why it can be unsafe*:
where they are few or far from the joint, the one angle carries the
plate's force alone that far. *What makes it safe*: stitch bolts or a
packing plate at the joint designed for that force, or the member
passing its check as that one angle alone. Conservative in the checks
that are made: the bearing under the holding bolts is taken on the one
flange they pass through.

**Measured** (the eight private towers, the load tables with one case a
tower, against the step before): joints whole 3 392 → 3 432 (64 gained, 24 lost); 224 joints better (more ends at 171, as many ends on fewer plates at 53; 75 written that were not) and 68 worse (fewer ends at 44, as many on more plates at 24; 7 no longer written); joints written 5 412 → 5 480; ends laid out 12 710 → 12 932 (282 gained, 60 lost); plates 4 966 → 5 124, of them with bolts of their own 4 472 → 4 697; clashes left after writing 182 → 202 (at 83 → 81 joints); the ends left because what they bolt onto is built up 485 → 263 (the only cause at 138 → 78 joints); the run's processor time 3 296 → 3 237 s (no more: within the scatter between two runs). **The 24 joints no longer whole**: at 16 an end laid out on such a plate runs into another part after writing and is taken back; at 7 a plate planned as a packing under bolts that pass through the flange is found held by nothing as written; at 1 a plate would run into another part — at that step the rule was
weighed in the plan only (the joint's guard keeps the plan with the plate
only where it lays out more ends, or as many on fewer plates). Off
(`--no-built-up-holds`, two of the towers): the files of before byte for
byte.

**Weighed by the run too** (2026-12-03, open question 43's
recommendation, its first half; `LayoutSettings::built_up_weighed`, on;
`ohl-structure-layout run --built-up-unweighed` turns it off), as the
plates between a built-up member's angles are (L15, L16), in two ways.
(1) *The run's guard*: a joint written with such a plate that lays out
fewer member ends after the checks after writing than its plan without
the rule lays out, or as many on more plates, is planned again without
the rule (`PlanCtx::no_built`), and with it again, kept so, where that
then lays out less (never a third try) — also at a joint L1's guard
plans as today. (2) *The turns chosen without the rule*: the run weighs
the members' turns (the half turn of step 2b, the quarter turn, the
other face of L10) on plans without the rule and makes the plans with it
afterwards — the newest step never changes a member's roll. Traced first on two of the towers (the 40 joints laid out worse than before the rule, 13 of them no longer whole): 16 have no such plate in their plan at all — 12 of the 13 no longer whole among them: a member meeting them was turned otherwise, on plans that counted an end on such a plate as laid out —; 21 are laid out better than their own plan without the rule (what they lost against the step before lies in those turns too); 2 are laid out worse than their plan without the rule, at joints L1's guard had planned as today; 1 other.
So the guard alone changes nothing (measured: the written files the same
byte for byte on all eight towers), and the turns are where the joints
were lost. **Measured** (the eight private towers, against the rule
weighed in the plan only): joints whole 3 432 → 3 455 (23 gained, none lost); 69 joints better (more ends at 41, as many ends on fewer plates at 28) and 33 worse (fewer ends at 22, as many on more plates at 11); ends laid out 12 932 → 12 963, plates 5 124 → 5 112, clashes left after writing 202 → 210 (at 81 → 89 joints); the run's processor time 3 375 → 3 322 s (within the scatter between two runs). Against the step before the rule: joints whole 3 392 → 3 455 (64 gained, 1 lost, where it was 64 gained and 24 lost), 205 joints better and 5 worse (it was 224 and 68), ends laid out 12 710 → 12 963.

![Joint details on an invented K joint whose leg is two angles back to back, before Lay out joint: the two three-bolt diagonals drawn through the leg's angle, in red](../images/structure-tools/built-up-holds-before.png)

![The same joint after Lay out joint: both diagonals on plate G1 on the outer face of the leg's angle, the plate held by six bolts of its own through that angle's flange](../images/structure-tools/built-up-holds-after.png)

**Still to build** (decision 31's rest): the plates that would run into another part (the second reason
traced); built-up members arriving
([counted, the form awaiting a decision](#built-up-members-arriving-counted-before-the-form-decision-31-second-part-open-question-44));
a plate joining ends where nothing runs through.

### A refused turn weighed once more as a sum over the member's joints (decision 30)

(Built 2026-12-03, in active development, not approved yet. **Decision
(2026-11-29):** as recommended — a refused turn "weighed once more as a
sum over the member's joints (more ends laid out in all, no joint that
was whole lost), measured". No file format changes — a row of the layout
record's `flange_turns` only says more in its words —; no check and no
code plugin's rule changes.)

A member left with an end whose outstanding leg points into the flange
is laid out turned by half a turn and by a quarter turn either way, and
a turn is kept only where **each** joint the member reaches is laid out
no worse and one better (L25). Decision 30 weighs the members so left
once more, **member-wide** (`LayoutSettings::flange_sum`;
`ohl-structure-layout run --flange-sum`):

- **The guard** (`weighed_turns::helps_sum`): over the joints the member
  reaches, more member ends are laid out in all with the turn, and no
  joint that was whole is no longer so — one of its joints may lose an
  end where the others gain more. The joints are counted honestly here
  (a joint with a plate that nothing holds or a clash left as written is
  not whole).
- **Elsewhere** (`weighed_turns::knock_on_sum`): no joint that is none
  of the member's own is laid out worse where a member the layout turned
  otherwise meets the member's joints.
- **Together**: on the layout with the turns kept joint by joint, each
  member's best way that passes (the most ends, then the half turn, then
  the fewer plates) is laid out with the others' and weighed again with
  those still passing until they agree (four rounds at most); none is
  kept where a joint that was whole is lost elsewhere that no turn
  accounts for, or where the joints of the turns kept do not lay out
  more ends together (each joint counted once).
- **Whose roll**: only where the roll is the program's; a roll given by
  hand is never turned so (the joint-by-joint turn is still offered).
- **Once**: the row of a member weighed so says "as a sum over its
  joints" with the outcome; it is not weighed again. A row written
  before the rule, or with it off, is weighed once more by a run with
  the rule on. A turn kept is written as any turn kept (the member's
  roll, the row with the roll before), its words naming the joints laid
  out with fewer ends.

This is a count of member ends, not a judgment of the joints' worth: a
joint that loses an end is one more for a person to detail, the others
gain; the rule never gives up a joint that was whole. Conservative
choices: the turn must lay out strictly more ends, and a joint elsewhere
laid out worse refuses it.

**Measured** (the eight private towers, the load tables with one case a
tower, against the step before): a turn was kept as a sum at 7 members on 2 of the 8 towers (of the roughly 600 members the weighing left without a turn: with most of them a turn lays out no more ends at all, so the sum has nothing to weigh); joints whole 3 455 → 3 457 (2 gained, none lost); 31 joints better (more ends at 19, as many ends on fewer plates at 12) and 9 worse (fewer ends at 9); ends laid out 12 963 → 12 981 (27 gained, 9 lost), plates 5 112 → 5 120, clashes left after writing 210 at 89 joints as before; the run's processor time 3 322 → 4 156 s (a quarter more: every member left is laid out once more). The gain is small against the time, so the setting stays off by default (open question 45).

**The same weighing for a plan's level ends named onto a horizontal a few
degrees out of its plane** (decision 29's first part,
`LayoutSettings::level_near`; `level_weighed.rs`,
`LayoutSettings::level_near_weighed`, on with the rule;
`ohl-structure-layout run --level-near-unweighed` turns it off): that
rule weighed its names joint by joint, while the member's roll decided
anew moves its ends at its other joints. Now, before the run, the tower
is laid out without the rule and with it, and a member the rule would
name is kept only where its joints pass the guard above against the
layout without the rule; the others are never named so
(`LayoutSettings::level_near_not`), and the tower is laid out again
until the members kept agree (four rounds at most; none kept where they
never agree). The run is then made with the members kept. **Measured**
with 10°: 117 members weighed on the eight private towers, the names kept at 8 of them (all on one tower) and refused at 109 (the member's joints together lay out no more ends, or one of them is laid out worse); 8 joints better (more ends), none worse, joints whole 3 455 as before, ends laid out 12 963 → 12 971, plates 5 112 → 5 128, clashes left after writing 210 at 89 joints as before; the run's processor time 3 322 → 4 078 s (the tower is laid out twice more for the weighing).

### Built-up members arriving: counted before the form (decision 31, second part; open question 44)

(Counted 2026-12-03; the words built, in active development, not
approved yet. **Decision (2026-11-29):** as recommended — "28 to 31 ok
as recommended"; 31's second part is the built-up member as the
*arriving* end. No new decision here: this section is what was counted
within it, and why the form itself waits for
[open question 44](https://github.com/Gay-Lussac/OpenOHL/blob/main/ROADMAP.md).)

The layout lays out **single angles only** as ends. A built-up member
ending at a joint is left as it is, and the joint details draw no bolts
of such an end at all — its two angles, the two shear planes its design
data give it and the grip through both legs are not placed. The form
recommended for it is its two angles **astride a gusset as thick as the
gap between them**, bolted through both angles and the gusset; before
building it, the ends were counted on the eight private towers by what
lies in the plane of their gap (the geometry of the joint details as
drawn; "parallel" within 5°, "in the plane" within 2 mm).

**The count.** 329 joints have only built-up members ending or running
on: 584 built-up ends at 258 joints, every one two angles back to back (at the other 71 of the 329 joints no built-up member ends at all: two of them run on through the joint at 63, four at 8).
Of the 584 ends:

| what lies in the plane of the end's gap | ends |
|---|---|
| the gap of another built-up member, that member running on through the joint (the plate between its angles, L15, would carry both) | 118 (the two gaps equal at 12) |
| the gap of another built-up member that ends there too (a plate joining ends where nothing runs through: decision 31's third part) | 171 (equal at 114) |
| the gap of a built-up member in line with it (a splice) | 16 |
| a flange's face in the gap's face (a gusset in the gap would lie on it) | 2 |
| a flange parallel to the gap but beside it (the end would be moved sideways onto it, as a single angle is seated) | 157 (within 2° at 88, 2° to 5° at 69) |
| a flange *in* the gap (the end astride the flange itself) | 0 |
| nothing parallel to the gap within 5° | 120 |

**The gaps.** The sections' gaps are 0 mm at 48 ends, 2.1 to 3.0 mm at
212, 3.5 to 3.9 mm at 212, 4.5 to 5.8 mm at 104 and 6.2 mm at 8 — 0.4
to 0.8 of the angles' own thickness (5 to 10 mm), mostly near 0.6: on
imported sections the gap is fitted to the section's properties, it is
not a gusset's thickness. A gusset as thick as the gap would therefore be
**thinner than the practice's least plate thickness** (6 mm,
[decision 3](#plates-that-are-real-step-3)) at **576 of the 584 ends**,
and thinner than half the angles' own legs at 72 — the plate between a
built-up member's angles (L15) is refused for both reasons already. With
the default practice the form as recommended reaches 4 ends and **no
joint**; were any gap above 0 taken as it is, 347 ends at best and 103
joints where every built-up end has a plane to go to. So the form is
**not built yet**: what thickness the gusset takes where the section's
gap is not one is a decision first (open question 44), and the form
itself is new through the joint details (a built-up end's bolts drawn),
the clash check's solids and the joint checks' input.

**Built: the words** (`joint_layout::no_single_angle`, `back_gap`,
`NO_SINGLE_ANGLE`). An end left because it is no single angle now says,
for two angles back to back, the gap between their backs and whether a
gusset in that gap would be thinner than the practice's least plate
thickness — *"no single angle (two angles back to back, 2.9 mm apart: a
gusset in that gap would be thinner than the practice's least plate
thickness, 6 mm — its end is not laid out, by hand)"* —, so a person
detailing the end sees that the gap is to be looked at first. And a
member **running on** through a joint as one part is said to run on
whatever its section (before, a built-up member running on was said "no
single angle", as if an end of it were left there: the 71 joints above).
Words only: nothing is laid out differently — measured, the written
files and the joints' counts of the eight private towers are the same
byte for byte.

### The gusset between a built-up member's angles at the practice's thickness; a built-up end astride it (question 44, first form)

(Built 2026-12-04, in active development, not approved yet.
**Decision (2026-12-04):** *"Go ahead with recommendations but keep in
mind the speed of the calculations"* — question 44 as recommended: (a)
the gusset takes the practice's thickness and the end's two angles are
drawn astride it at the joint, said, the section untouched; (b) built in
the order given; (c) through the connection record's fields.
`LayoutSettings::gusset_practice`, on; `ohl-structure-layout run
--no-gusset-practice` gives the run of before, byte for byte. The module
`astride` of the link crate. **The first of the three forms is built**:
an end whose gap lies in the plane of the gap of a built-up member
running on. The second and third forms, the bent plate round a built-up
member's angle (question 50 (a)) and its file field are still to
build.)

**What a gusset in a gap is.** A member of two angles back to back holds
a gusset in the gap between its angles: the plate between the angles of
a member running on through the joint
([L15](#a-plate-between-a-built-up-members-angles-l15)), or the plate
its own end is bolted onto, one angle on each face — the end **astride**
the gusset. Until now such a plate was as thick as the section's gap and
refused where that is thinner than the practice's least plate (6 mm) or
than half the thickest leg on it — on the eight private towers at nearly
every built-up member, since an imported section's gap is fitted to the
section's properties
([the count](#built-up-members-arriving-counted-before-the-form-decision-31-second-part-open-question-44)).

**The gusset's thickness.** The gusset takes the practice's plate
thickness for the member's own leg thickness
(`LayoutSettings::plate_thickness`: never thinner than the leg, at
least the practice's least thickness, from its stock list) — or the
section's gap where that is larger. *The program's rule, a practice
value, not a code's.* The rule that a plate between is at least half
the thickest leg on it stays.

**The angles astride it, at the joint only** (`astride::spread`). Where
the gusset is thicker than the section's gap, the member's two angles
are taken **as far apart as the gusset is thick at that joint**: each
moved by half the difference away from the middle of the gap. The same
in the plan and in the joint details as written — the details read it
from the file alone: a member with a plate `between` its angles (every
piece that is one part with the member the plate is `on`), and a member
whose own end is bolted `onto` a plate, each where the plate is thicker
than the section's gap by more than 0.1 mm. The clash check, the
drawings and the bolts' grips follow the angles as moved. **The
section's properties, the member's check and the analysis are not
touched** — the gap is the file's steel: each member so drawn says it
in its notes, with the proposal — *"its two angles are taken 6 mm apart
at this joint, astride the gusset G1 (6 mm thick: the detailing
practice's plate, or the gap it lies in where that is wider), though
its section gives a gap of 4 mm — proposed: give
the section its real gap (the section's properties and the analysis are
not touched)"*.

- **Conservative, marked:** the member's capacity is worked out with
  the section's own gap, the smaller one: its radius of gyration about
  the axis parallel to the backs is then the smaller, its buckling
  capacity about that axis no larger than with the real gap. The gusset
  fills the gap as drawn at the joint; between joints the stitch bolts
  and packings are the member's own design (not checked, as before).

**An end astride the gusset** (`astride::single_view`). A member of two
angles back to back **ending** at a joint, across the gap of a built-up
member running on — its own backs in the planes of that member's backs,
its leg at the gap within 2° of them (the rule of every plate between) —
is laid out as **one of its angles**: the one whose legs run along the
section's own axes. Everything a single angle's end has is worked out
for that angle — its seat on the gusset's far face, its bolts on its
gauge line, its cut clear of the member running on, its end, edge and
pitch distances, the plate's outline round its bolts —, and the other
angle is its mirror image on the gusset's other face: two angles back
to back are symmetric about the middle of their gap, and so is the
member running on. The bolts pass through angle, gusset and angle:

- **the grip** is the angle's leg, the gusset and the other angle's leg
  (the bolt's length and its nut drawn so, the clash check with them);
- **two shear planes**, worked out from the plies (*"its two angles
  astride the gusset: an angle on each face of the plate: angle, plate,
  angle"*), unless the end's record gives them;
- **bearing on one leg with the end's whole force**: the joint checks
  take the end's bolt group as on one leg's thickness — *conservative,
  marked*: two legs share the force;
- **onto a plate only**: such an end is never bolted directly onto a
  member, lapped, sharing a bolt, stacked or pulled in flat (one angle
  of two alone would carry it);
- the gusset is held by its own bolts through both angles of the member
  running on (L15, two shear planes), counted and placed as every
  plate's holding bolts.

An end of two angles that lies in no such gap — its gap parallel to a
flange beside it, another built-up member ending there too, more than
2° off — is left as before, with the words of before (*"no single
angle (two angles back to back, … apart …)"*): the second and third
forms. An end another end of the joint names as what it bolts onto is
left too (that end is seated on it as it is).

**The member's own check.** The core's member ends read a built-up
end's shear planes from the plate *filling* its section's gap
(`member_ends::fills_gap`: no more than the gap, at most 2 mm less).
A gusset thicker than the section's gap does not fill it by that rule,
so the member's own check takes one plane worked out — not proved, so
the member's design data count as before. **On the safe side** (never
more planes than before); that the core reads the gusset as laid out was
open question 55 — decided and built 2026-12-05: two planes, [the
section on question 55](#a-built-up-end-astride-a-gusset-the-members-own-shear-planes-question-55).

**Measured** on the eight private towers (6 852 joints, one-case load
tables; against the defaults of the step before, the same files byte
for byte with the rule off): joints whole 3 927 → 4 053 (126 gained, none lost; 63.7 % of the 6 365 joints the layout can lay out, 61.7 % before); 223 joints better and 17 worse (as many ends on more plates at 14, fewer ends at 3; none of the 17 was whole; at 12 of them a member of the joint is turned otherwise by the run's weighing — a neighbour's effect); joints written 5 595 → 5 778; ends laid out 13 891 → 14 244; plates 5 705 → 5 908 (bent 763 → 751, with bolts of their own 5 134 → 5 223); plates between a built-up member's angles 278 → 431, of them thicker than their member's section gap 0 → 299, at 291 joints (by thickness now: 6 mm 139, 7 mm 34, 8 mm 84, 9 mm 28, 10 mm 54, 14 to 14.6 mm 92); built-up ends astride a gusset 0 → 26, at 22 joints; clashes left after writing 272 at 115 joints → 290 at 124 (183 joints more are written, each with the clashes of the members left as they are).

**What is left of the built-up family.** Most of the gain is single angles across a thin gap, which the plate between now takes: an end on a flange's inner face is the only cause at 166 → 84 joints (a cause at 325 → 195; 495 → 270 ends), built-up members at 316 → 267 (a cause at 389 → 331; 504 → 407 ends). Of the 118 built-up ends counted for the first form, 18 were on a plate after that step; why the others were not is traced below (a member of two angles in a cross running on). A plate running into a part is the only cause at 51 → 83 joints and a plate not held at 82 → 94: joints that had other causes before. In the run before, 130 of the 278 plates between were thinner than 6 mm (2.9 to 5.8 mm) although the practice's least thickness holds there. **Traced (2026-12-04):** none of them was made by that run — all 130 stand at joints the run did not write, the layout of an earlier run kept as it was (each exactly as thick as its section's gap, on members of two angles back to back with legs 5 to 8 mm thick; the same plates with the same thickness are in the run's input files). With the rule those joints are laid out again and none is left.

**Traced: why most of the 118 ends were not astride — a member of two
angles in a cross running on** (2026-12-04; built, in active
development, not approved yet). Of the 118 built-up ends counted for
the first form, 18 were on a plate after the step above, 12 were astride
in the plan's view but left (8 as they are, 4 with a row for a hand
detail), and **88 lie across the gap of a member of two angles in a
cross** (a star) running on: the plan took a gusset's host only from
members of two angles back to back (`astride::backs`), so those ends
kept "no single angle". The plan's view (`astride::planner_view`) now
takes **any built-up member running on** as a host: the gusset lies in
the gap between the cross's two angles, as thick as the practice's plate
or as that gap where the gap is wider, held by bolts through the host,
and the end is laid out astride it exactly as above. The joint details
say at the end, as before, how far apart its angles are taken at the
joint — *"… astride the gusset G1 (11 mm thick: the detailing
practice's plate, or the gap it lies in where that is wider), though
its section gives a gap of 4 mm — proposed: …"*. Checked by hand on an
invented joint (two angles 61 × 7 in a cross running on, a bracing of
two thin angles back to back ending across its 11 mm gap: the plate
between 11 mm thick and held, two shear planes, the grip from 6 to
17 mm; a second run writes the same). Measured on the eight private
towers against the step before: joints whole 4 022 → 4 046 (24 gained, none lost); 52 joints better, none worse; joints written 5 806 → 5 852; ends laid out 14 254 → 14 342; plates 5 929 → 6 007 (bent 754 as before, with bolts of their own 5 235 → 5 311); clashes left after writing 324 at 145 joints → 316 at 137; the run's processor time 3 465 → 3 494 s (within the scatter). Of the 118 ends now: 50
on a plate, 40 left with a row for a hand detail (the plate would run
into a member or another plate, a clash after writing, the longest
pull-back), 24 left as they are, 4 planned at a joint that is not
written. No file format, check, core, interface or plugin rule changed;
no new setting (part of `gusset_practice`).

**Speed.** The run's processor time 3 236 → 3 126 s (no more: within the scatter between two runs, both with other work on the machine); the structure checks of the eight towers as laid out 15.6 → 15.5 s (their rows 44 960 → 45 184; the rows of the files of before are the same with this code, 8 of 8 files).

### The joint's legs for the plates' hold rule: a steep bracing is none (open question 43, second half)

(Built 2026-12-03, in active development, not approved yet. Within
decision 10 — a joint is never counted whole with a plate that nothing
holds — and decision 7, the plates' holding bolts
([plates that are real](#plates-that-are-real-step-3)); open question
43's recommendation, its second half: the plates found held by nothing
as written traced. `joint_layout::hold_legs`,
`LayoutSettings::hold_class_legs`, on; `ohl-structure-layout run
--hold-steep-as-legs` turns it off.)

**What was found.** A flat plate is planned without bolts of its own
onto the member it lies on in three cases: one of the **joint's legs**
is on it, that member's own end is on it, or an end on it has its bolts
through the flange under it (the plate a packing). After writing, the
run looks at each plate as written ([honest counts](#honest-counts-step-1))
and takes back the ends of a plate nothing holds — *"a plate on … for it
would be held by nothing as written"*: 311 ends at 291 joints of the
eight private towers, the only cause at 99. On two of the towers the
run was made to say, for each such plate, why its plan had taken it as
held: 329 such plates at 219 joints — and **every one** carried a member taken for a leg of the joint, none was a packing under bolts through the flange, none had the host's own end on it. The 331 "legs" on them: 255 bracing members, 70 redundants and 6 crossing members, each within 30° of vertical, with one bolt at 195 and two at 136; the plates lie on bracing members of an arm (291), the body (22) or the top (16), at joints none of the tower's legs reaches. The joint's legs are *the members of class `leg`, else those within
30° of vertical* (`welds::joint_legs`) — the second half is meant for a
file without member classes; at a joint of an arm it named a hanger or
a post, whose own one or two bolts hold no plate. (These plates were
called "packings" in open question 43; the trace says they are not.)

**The rule.** For the hold rule a member whose **own class says it is
no leg** — `bracing`, `redundant`, `crossing` — is never one of the
joint's legs. The plate it lies on is held like any other: bolts of its
own through the flange of the member it lies on, as many as its
members' bolts on the larger side (at least two), the plate grown along
that member for them where they do not fit inside it — and not planned
where it cannot get them, its ends left for a hand detail with that
reason. A member of class `leg` and a member without a class are taken
as before. *On the safe side*: the rule only asks more plates to have
bolts of their own, never fewer; what the checks ask of those bolts is
unchanged.

**Measured** (the eight private towers, the load tables with one case a
tower, against the step before): joints whole 3 455 → 3 790 (335 gained, none lost; 59.5 % of the 6 365 joints the layout can lay out, 54.3 % before); 530 joints better (more ends at 485 — 92 of them written that were not —, as many ends on fewer plates at 45) and 28 worse (fewer ends at 17, as many on more plates at 11); joints written 5 483 → 5 570; ends laid out 12 963 → 13 633 (687 gained, 17 lost); plates 5 112 → 5 522, of them with bolts of their own 4 664 → 5 098; the ends taken back because their plate would be held by nothing as written 311 → 0 (at 291 joints, the only cause at 99); the ends whose plate cannot get its holding bolts 676 → 587; clashes left after writing 210 → 257 (at 89 → 116 joints: each of the 27 joints more lays out more ends than before and was not whole before); the run's processor time 3 353 → 3 302 s (within the scatter between two runs). The 28 joints laid out worse are neighbours' effects — an end
there now left off its flange, on the inner face or with a plate into
another part, where the joint's plates changed —; none was whole
before. Off (`--hold-steep-as-legs`, two of the towers): the files of
before byte for byte. No picture yet (an invented joint is in the
tests: a K-brace on a chord of class bracing with one diagonal 22° off
the vertical).

### An end left a few degrees off its flange: which rule of the pull-in refused it

(Traced, built and measured on the eight private towers 2026-12-03; in
active development, not approved yet. Within decision 5 — an end up to
5° off its flange is bolted flat, pulled in — and decision 19, the
limit of the end's own line
([above](#only-a-twist-is-pulled-in-decision-19)).
`LayoutSettings::pull_refused_said`, on; `NOT_PULLED_WHY`. Words only:
no steel, bolt or plate changed.)

**What was asked.** After the hold rule's legs the largest single group
of joints not whole is the one where the only cause is a bolted leg
lying off its flange by **at most 5°** — 251 joints, 399 ends — although
an end that little off is the one the pull-in was made for. Why were
they left?

**What the rows say** (eight towers, the 399 ends): the end's
outstanding leg points towards the flange 161; the plate bent by as
much would lie on a built-up member 119; the end is on the inner face
towards the other leg 88; no bent plate fits 31. 334 of the 399 are
redundants with one bolt. Of the 161, 134 carry a row of the flange
turns saying no turn helps (every turn no better 87, a turn makes a
joint worse 47); 13 were turned a quarter already.

**What the pull-in itself said**, traced on two towers with its own try
written out for each end (172 ends at most 5° off left there):

| What refused the pull-in | Ends |
|---|---|
| its strip fits, but the end's own line runs more than 2° out of the flange's face — decision 19's limit (2° to 3°: 72; 3° to 5°: 28) | 100 |
| its try fails on the inner face towards the other leg: the member bolted onto is built up, and no plate is bent round a leg there | 37 |
| another end of the joint bolts onto this one | 14 |
| the end has more than the two bolts a pulled-in end may have | 14 |
| no try (the end planned another way) | 9 |

**None is refused by a hole clearance, a slot or a pack**, and none by
an error of the layout: the rule that refuses most is a **decided
value** — the line's limit of 2°, the detailing practice's
`limits.pull_in_line_deg`, which a practice may set from 0° to 5° —,
then forms the program does not make (a plate on a built-up member's
inner face). Nothing was changed in what is bolted flat: a wider limit
is a practice value nobody has decided (open question 46).

**Built: the row says the rule.** An end left with *"its bolted leg
lies …° off the flange"* that is at most 5° off (the pull-in's own
angle) and was refused by one of the pull-in's rules now ends with
*"(not bolted flat, pulled in, though at most 5° off: …)"* and the rule:
*its own line runs 2.6° out of the flange's face, more than the 2.0° an
end's line may (the detailing practice's `limits.pull_in_line_deg`)*;
*its 3 bolts are more than the 2 an end pulled in may have*; *another
end of the joint bolts onto it*; *it is a leg*. A person checking the
joint reads at once whether the practice's value is what stands in the
way. *On the safe side*: words only.

**Measured** (eight private towers). The files written are those of before (no joint better or worse, 13 633 ends on 5 522 plates; with the words off, byte for byte). Of the 636 ends at most 5° off left at the joints not whole, the row names the line's limit at 344 (the line 2° to 2.5° out of the face: 146; 2.5° to 3°: 137; 3° to 3.5°: 12; 3.5° to 4°: 23; 4° to 5°: 26), another end bolting onto it at 117 and more than two bolts at 22; 153 carry no rule (the pull-in's own try failed — on the inner face at 67 — or the end is planned another way). Of the 251 joints, every end left is refused for its line alone at **157**: the largest line among them is at most 2.5° at 55, at most 3° at 141, 4° at 145, 5° at 157 — the most a wider limit could reach. **Measured with the limit at 3°** (`ohl-structure-layout run --pull-flat-line 3`, the eight towers, against the default of 2°): joints whole 3 829 → 3 942 (118 gained, 5 lost; 61.9 % of the 6 365 joints the layout can lay out); 216 joints better and 25 worse (fewer ends at 16, as many ends on more plates at 9); ends laid out 13 748 → 13 972; plates 5 557 → 5 553 (bent 661 → 512: ends bolted flat instead of on a plate bent by 2° to 3°); the joints whose only cause is a leg at most 5° off its flange 250 → 110; clashes left after writing 245 → 244; the run's processor time 2 937 → 2 962 s (no more). At the 5 joints lost an end that shared a plate with others is now bolted flat, and the plate of the others no longer fits (it would run into a part at four; two ends more than 30° off are left at one). **The default was not changed**: 2° is a decided value (open question 46).

### Bolts joining nothing and clashes after writing, traced; an end 10° to 20° off a run bolts onto it

(Traced, built and measured on the eight private towers 2026-12-03; in
active development, not approved yet. `LayoutSettings::end_in_line`,
`END_IN_LINE`, 10°; `ohl-structure-layout run --end-in-line 20` gives
the run of before. No file format, check or plugin rule changed.)

**Bolts joining nothing** (*"its bolts join nothing — … it bolts onto
nothing here"*: the only cause at 116 joints, 293 ends at 263 joints in
all). By what stands at the joint, from the run's own description of
each end:

| Cause | Ends at the 116 joints | Ends at all 263 |
|---|---|---|
| nothing runs through the joint and other ends are laid onto this one — a hanger or post the joint details take for "the joint's leg" (the steepest member where none is of class leg), or a chord's end | 27 | 138 |
| nothing runs through, nothing is laid onto it | 2 | 19 |
| an end 17.5° to 20° off the line of a member running through, taken as **in line** with it | 48 | 51 |
| a leg's end with bolts on both its legs and no splice given | 17 | 17 |
| a piece in line with one of the same section, not confirmed one part (the run measured confirms none: a person's tick in Lay out joints) | 34 | 62 |
| a change of section in line, no splice | 0 | 6 |

The third row is the layout's own: an end was taken as *in line with
what it bolts onto — a splice or one part* within 20° of that member's
line, and so never laid out. The 48 ends are one-bolt redundants at
18.4° (1 in 3) to a redundant running on, 32 joints on three towers —
no splice. Everywhere else the program calls two members in line within
10° (`joint_classes::IN_LINE_DEG`).

**The rule.** An end is in line with the member it would bolt onto
within `end_in_line`, **10°** — the program's own angle for "in line",
no new value; 20° gives the run of before. Farther off it is an end
bolting onto that member: planned onto its flange like any other, with
the same distances, pull-back limit and checks after writing — an end
too shallow to fit is left with that reason. Which pieces make a **run
through** the joint (two pieces within 20° of one line) is not changed:
measured on two towers with the runs narrowed to 15° as well, 13 joints
were laid out worse (kinked chords no longer running through), against
4 with the end's angle alone. *On the safe side*: the rule only lays
out ends that were left; each is checked as every end bolted directly.

**Measured** (eight private towers, against the step before): joints whole 3 790 → **3 829** (48 gained, 9 lost; 60.2 % of the 6 365 joints the layout can lay out, 59.5 % before); 128 joints better and 23 worse (fewer ends at 9, as many ends on more plates at 14, 10 of those still whole); joints written 5 570 → 5 575; ends laid out 13 633 → 13 748; plates 5 522 → 5 557 (bent 623 → 661, with bolts of their own 5 098 → 5 093); bolts joining nothing the only cause at 116 → 68 joints, a cause at 263 → 210 (293 → 240 ends; none left of the third row); clashes left after writing 257 at 116 joints → 245 at 104; the run's processor time 3 248 → 2 937 s (within the scatter between two runs). **The 9 joints lost** are three joints of one family of towers, each on three of them. At six, the end 10° to 20° off the run had been taken as a piece in line and left alone, uncounted: it needs a pull-back of 344 mm to pass the flange, more than the 300 mm allowed, and is now left with that reason — the joint was counted whole with an end that nothing joined. At three, the end now laid out onto the run takes a plate of its own with a second member, and an end 26° off its flange that shared a plate before is left for a hand detail: a joint laid out worse, counted as such. With `--end-in-line 20` and the words of the section above off: the files of before byte for byte (two towers).

**Clashes after writing** (the only cause at 157 joints, a cause at 419).
At the 157 joints, by the two parts the check after writing names: a
part of the layout against a member's steel — the head of a plate's
holding bolt 42, an end's own bolt 42 (head 16, shank 20, nut 6), a
plate 28; a plate against a plate 27; a plate against another plate's
holding bolt 18; a member left as it is that would lose a bolt off the
end laid out 28; a plate's own bolts outside its outline or beyond the
end of the steel 31; an end's bolt beyond the end of the steel 4. The
depths said: at most 2 mm at 13, 2 to 5 mm at 33, 5 to 10 mm at 93,
more at 25 — few are near misses. Traced on two towers with the plan
said at each clash (61 rows): the steel run into is a member **the plan
does not place at that joint** — one running on through it, a leg's
other piece, or a member left as it is — at 37; two plates on two
members at 11 (those members running on or not placed at 9); a plate
against a holding bolt of another plate at 6; two members at 6. In none
of the 12 rows of a holding bolt's head against a member is that member
on the plate itself. So these are not errors of one plane's plan: the
plan of a plane knows its own ends and the bolts already on its face,
and meets the joint's other steel only in the check after writing,
which then takes the end back. **Not built**: placing a plate's holding
bolts and outline clear of the solids of the members the plan does not
move is the next step (the search for holding bolts already avoids
what a first plan ran into, `holds_clear`; it would take every
member's solid from the start) — reported as open question 47; built
since for the bent plates and the holding bolts,
[below](#bent-plates-and-holding-bolts-placed-clear-of-the-joints-steel-in-the-plan-open-question-47).

### The joint's legs in the checks: the same fallback, traced (open question 48)

(Traced and counted on the eight private towers as written
2026-12-03. **No check changed** by this section: it reports what the
checks did that day and where that was not on the safe side. Since
2026-12-04 the link crate's checks take the legs by class:
[below](#the-checks-take-the-joints-legs-by-class-the-decision-on-question-48).)

The layout's hold rule no longer takes a steep bracing for the joint's
leg ([above](#the-joints-legs-for-the-plates-hold-rule-a-steep-bracing-is-none-open-question-43-second-half)).
The **checks** still do: `welds::joint_legs` — the members of class
`leg`, else every member within 30° of vertical — is what the bolt
groups and the plate rows ask. Of the 6 852 joints, 1 553 have a member
of class leg; at **1 945** the fallback names members whose own class
is bracing (1 504 members), redundant (814) or crossing (24) — hangers,
posts and steep bracings at joints no leg of the tower reaches. What
the checks make of such a member, in three places:

| Where the checks ask for the joint's legs | What it does for a steep bracing taken as a leg | Counted | Safe side? |
|---|---|---|---|
| **Riders** (`joint_groups::riders`): the forces of the ends bolted onto a member that ends at the joint are added to that member's own end bolts — not for a leg, whose steel runs on | none added, though the member **ends** at the joint and its own one or two bolts pass the riders' forces on | 753 members at 734 joints, 1 715 ends bolted onto them; the member's own end has 1 bolt at 509, 2 at 228; the riders together have more bolts than it at 495 | **NOT ON THE SAFE SIDE**: the end bolts of the member are checked for its own force only. Left out: the riders' forces. Unsafe where they do not cancel within the member. Safe: riders added as for any member ending at the joint |
| **A plate's holders** (`holding_groups`, `plate_holders`): a leg's end bolts on a plate hold it | the member's end bolts count as the plate's hold, and get the plate's force as a holding group | 781 plates at 767 joints carry such a member's end; 661 have bolts of their own or a holder said; **120 have none** and count as held by that end | the extra holding group is on the safe side (one more group checked). The 120 plates are **not**: a member ending on the plate holds it no more than any other end — nothing is said for them (the layout's own look after writing judges by class and does not count such a joint whole) |
| **Plate buckling's free length** (`plate_checks::free_length_how`): it stops at a leg's bolt on the plate | stops at the steep member's bolt | 4 member ends on 4 plates; without it the length runs to the plate's edge, length over thickness 38 → 43 at the median, 44 at most | not on the safe side (a shorter length), small: 4 plates |

The same fallback stands in the **core** (`member_ends::joint_leg`, the
member an end bolts onto where nothing says so): 8 596 ends at the
1 945 joints have such a member worked out as their joint's leg, and
2 320 of them bolt onto it by that alone. It is where the 138 ends of
[bolts joining nothing](#bolts-joining-nothing-and-clashes-after-writing-traced-an-end-10-to-20-off-a-run-bolts-onto-it)
with other ends laid onto a hanger come from. A change there changes
what the layout plans at those joints and is a change of the core: not
made, asked (open question 48).

### Bent plates and holding bolts placed clear of the joint's steel in the plan (open question 47)

(Traced, built and measured on the eight private towers 2026-12-03; in
active development, not approved yet. `LayoutSettings::solids_clear`,
on; `ohl-structure-layout run --no-solids-clear` gives the run of
before, byte for byte. No file format, check or plugin rule changed;
the plan reads the joint's parts from the joint itself, as before — no
new input.)

**Traced first** (two towers, the plan said at each clash found after
writing): a member against a **bent** plate 31 — a member
the plan does not place at the joint: one for which no place was found
10, one running on that the plate's own member bolts onto 9, another
one running on 8, a leg running on 2, a member laid out 2 —; a plate
against a plate with a bent one among them 11; the head of a **flat**
plate's holding bolt against a member in line with the one the plate
lies on, nested in it or lapped onto it (a leg's other piece 8, a
bracing's 7); a plate against the shank of another plate's holding
bolt 8; an end's own bolt against a member the plan does not place 19.
Two causes in the plan itself:

- a bent plate was tested only against the holes in the leg it goes
  round and the ends on that leg's face — never against the joint's
  other steel;
- a flat plate's holding bolts never looked at a member **in line**
  with the one they bolt the plate onto: such a member counted as that
  member itself, on whose flange they sit, though its steel lies
  *behind* that flange where a leg's upper piece is nested in the
  lower one.

**The rules.**

1. *A bent plate keeps clear.* Its flat on the other leg, its flat in
   its ends' own plane and its two holding bolts (head, shank and nut
   as the joint details draw them, `BOLT_DRAWN`) are tested against
   the convex pieces the clash check itself uses: the members the plan
   does not move and their bolts, the plates and covers given by hand,
   the ends, plates and holding bolts the plan laid out before, and the
   bent plates before it. Each as its footprint in the slab the part
   fills, overlapping by more than the clash check's tolerance
   (separating axes: exact for convex footprints); the holding bolts by
   the square round the nut's corner circle plus half the gap — *on the
   safe side*: the square holds the hexagon whichever way it is turned.
   Not in the way, as the clash check and the flat plates' rule have
   it: the members on the plate, the member whose leg it goes round,
   the shank of a bolt through that member, and a member the plan
   itself leaves for a hand detail (the run lets a plate lie under
   those and says so).
2. *Its holding bolts slide clear.* The slide along the leg that
   already kept them off the holes there now also asks that heads,
   shanks and nuts and the flat round them are clear of that steel.
3. *Its ends are pulled back until it is clear.* A bent plate that
   would still run into something is tried with its ends pulled back
   along themselves, 10 mm at a time (`BENT_BACK_STEP`, the program's
   value: how finely the search looks) up to the longest pull-back
   (`pull_back`), and the first place clear is taken, said in the
   notes: *"D1: pulled back 30 mm more for the bent plate round L1's
   leg to keep clear of the joint's other steel"*. This is what the run
   did before, one clash and one writing at a time. None clear: the
   plate is not planned and its ends are left for a hand detail with
   what it would run into — *"a bent plate round that leg does not fit:
   its flat on L1's other leg would run into V2"*.
4. *A flat plate's holding bolts keep clear of a member in line.* The
   steel of the members in line with the one the plate lies on (within
   20° of its line; none for a built-up member, whose angles the
   built-up rule looks after) is taken as footprints behind the flange
   (the bolts' heads) and over the plate (their nuts); a place is taken
   only where the square round the head is off them. The first search
   then places the bolts past the lap — the plate grown along the
   member for them, as for any holding bolts — or the plate is not
   planned, with the reason the hold rule already gives.

*On the safe side*: the rules only refuse or move parts that would run
into steel; whatever is planned is still checked after writing by the
clash check, which has the last word. No calculated value changes.

**Measured** (eight private towers, against the step before): joints whole 3 829 → **3 883** (54 gained, none lost; 61.0 % of the 6 365 joints the layout can lay out, 60.2 % before); 125 joints better and 41 worse (fewer ends at 28, none of them whole before; as many ends on more plates at 13, the 6 of them whole before still whole); joints written 5 575 → 5 588; ends laid out 13 748 → 13 830; plates 5 557 → 5 647 (bent 661 → 709, with bolts of their own 5 093 → 5 128); a clash after writing the only cause at 171 → 111 joints, a cause at 428 → 322; the run's processor time 3 057 → 2 676 s (12 % less: fewer plans are written, found clashing and planned again). By
the two parts the clash check names, rows before → after: a member
against a plate 74 → 11; the head of a plate's holding bolt against a
member 47 → 3; a plate against a plate 43 → 27; an end's own bolt
against a member — head 51 → 35, shank 33 → 13, nut 13 → 79 (at 31
joints) —; two members 28 → 27; a holding bolt's head against a plate
20 → 21, its shank 6 → 7; two holding bolts 7 → 8. 85 bent plates have
their ends pulled back by rule 3: 10 to 30 mm at 34, 40 to 80 mm at 11,
120 to 260 mm at 40.

*No joint whole before is lost.* The 28 joints with fewer ends were
not whole before either. 16 of them are four mirrored joints of four
towers: a leg's upper piece nested in the lower one, two bracings onto
a plate on the lower piece. Before, the plate's holding bolts were
found in the nested piece after writing and that piece was left as it
was, the clash said, with four ends laid out. Now the holding bolts
are clear, and the check after writing goes on to find the **nuts of
the bracings' own bolts** in the nested piece (the 79 rows above): two
ends are taken back, with that reason. Neither count was a joint
whole; the row now names what a person has to solve there. At the
other 12 a plate, a bent plate or a welded plate finds no clear place
in the plan. Clashes left after writing 245 at 104 joints →
289 at 115: the 11 joints more were not written at all before and are
now written in part (one or two ends), each with the 4 clashes of the
members left as they are — counted only at joints written.

**Without rule 3** the same run lost 12 joints whole before (55
gained): four joints on three towers where the run had pulled the ends
of a clashing bent plate back, 13 mm a round, until it was clear. A
plate refused in the plan never reached those rounds; rule 3 does the
same search in the plan.

**Tried, not kept.** The ends' own bolts kept clear, in the plan, of a
member in line with the one they bolt onto that lies behind the flange
(the 79 rows): measured on two towers against rules 1 to 4, 4 joints
whole gained and 6 lost, 9 joints better and 93 worse, 87 plates more
— the plan answers by putting ends onto plates that the check after
writing then finds no better. Taken out again. What solves those
joints is the splice's own detail (a nested lap shorter than the
bracings' bolts reach, or the bracings above it): a person's choice.

**Plate against plate, and a plate against another plate's holding
bolt** (after the rules above, eight towers: a plate against a plate 27
rows, the head of a holding bolt against a plate 21, its shank 7, two
holding bolts 8 — 63 rows; traced on two towers, 18 rows with the plan
said). 13 of the 18 are **two flat plates that each hold themselves by
bolts of their own on the same stretch of one member** — on one
member, or on the two pieces of a member in line —: the holding bolts of one pass through the part of
the other that is grown round its own holding bolts. 3 are two bent
plates round the two legs of one member, 2 a flat plate and a bent
one. The plan saw the first plate with the outline round its members'
bolts only, not grown round its holding bolts. **Tried, not kept**:
the plate put among the solids laid out with its outline grown round
its holding bolts — measured on two towers, 1 joint whole gained and 7
lost, 5 joints better and 13 worse, and the rows hardly change (a
holding bolt's shank against a plate 7 → 6, its head 3 → 4): the
plates after it are refused, and the holding bolts planned again find
no other place — each plate asks as many holding bolts as its members
have bolts (decision 7) on a flange too short for both rows. Not a
fault of one search: the two plates want the same steel. What would
solve it is a new form — one row of bolts through both plates and the
flange between them, as two light ends share a bolt (decision 2) — or
one plate for both planes: open question 49.

**The three joints an end 10° to 20° off a run lays out worse**
([above](#bolts-joining-nothing-and-clashes-after-writing-traced-an-end-10-to-20-off-a-run-bolts-onto-it)),
traced: one joint of one family of towers, on three of them. A
one-bolt member of a horizontal plan lies 16.7° off another end of the
same section. While two members counted as in line within 20°, the two
went together onto the plate on the member running through, the plan's
member pulled back 227 mm; within 10° they are no pair, and the plan's
member is planned onto a bracing it lies 26° off the flange of, where
no plate fits (the inner face). Neither is clearly right — a 227 mm
pull-back on a plate raised to 10 mm for it, or an end left for a
person — so nothing is changed: it is one of the plans' members more
than 20° off their flange (decision 29's plate).

### A bent plate's flat held by as many bolts as its members have; the ends left on an inner face counted

(Counted, built and measured on the eight private towers 2026-12-03; in
active development, not approved yet. `LayoutSettings::bent_holds`, on;
`ohl-structure-layout run --no-bent-holds` gives the run of before,
byte for byte. No file format, check, core or plugin rule changed; the
plan got no new input.)

**Counted first.** 576 ends at 369 joints were left on the inner face
of the flange they bolt onto, running towards the angle's other leg
(the only cause at 207 joints) — by what kept them from a bent plate
round that leg:

| What refused the bent plate | Ends | Joints | Joints where it is the only cause |
|---|---|---|---|
| the member the end bolts onto is built up: no bent plate is tried | 270 | 156 | 98 |
| its flat, held by two bolts, would carry more member bolts than two (decision 7) | 155 | 81 | 64 |
| the other leg is too narrow for the holding bolts | 85 | 82 | 29 |
| the other leg's face carries a plate of other ends | 24 | 15 | 4 |
| the flat would run into another part | 20 | 20 | 0 |
| the member it bolts onto is itself laid out on a welded plate in its own plane | 14 | 14 | 12 |
| the holding bolts find no clear place along the leg | 6 | 3 | 0 |
| no listed plate thickness makes the bend pass (decision 23) | 2 | 2 | 0 |

**The rule.** The second row was the layout's own limit: a bent
plate's flat on the other leg always had two holding bolts, and since
a plate's holding bolts must be at least as many as its members' bolts
on the larger side (decision 7), a bent plate carrying one end with
three bolts, or two ends with two each, was refused. The flat now gets
**as many holding bolts as its members have bolts** (its ends all
leave over the heel, one side; the ends on the other leg's face whose
plate the flat is are counted with them — *on the safe side*): in one
row along the other leg on the gauge line the two had, the default
minimum spacing apart, centred on the ends' bolts, slid along the leg
together as the two were (clear of the holes there, of the joint's
steel and, where the member ends at the joint, on its steel), the flat
as long as the row and its end distances. Nothing else of the bent
plate changes: its thickness, its bend and the checks of each flat and
of the bend are as before, and the joint checks check the holding
bolts as they do a flat plate's.

**Measured** (eight private towers, against the step before): joints whole 3 883 → 3 930 (48 gained, 1 lost; 61.7 % of the 6 365 joints the layout can lay out, 61.0 % before); 81 joints better and 4 worse (none of the 4 whole before); joints written 5 588 → 5 608; ends laid out 13 830 → 13 980; plates 5 647 → 5 795 (bent 709 → 779: 3 of the 70 more with three holding bolts, 20 with four, 47 with six); an end on the inner face the only cause at 207 → 151 joints, a cause at 369 → 303; the run's processor time 2 733 → 2 815 s (3 % more).
*The one joint lost* is a neighbour's effect: with the rule the joint
at one end of a member is laid out with one more end and that member
turned half a turn; its turned leg then lies under the head of a
plate's holding bolt at the joint in the middle of the same member
(the member's other half is not turned; the clash is said there). The
4 joints laid out worse are on one tower, none whole before. Clashes
left after writing 289 at 115 joints → 320 at 126: 10 joints not
written before are written in part (2 ends each), each with the 3
clashes of the members left as they are; the eleventh is the joint
lost.

**What is left on an inner face** (447 ends at 303 joints, the only
cause at 151): a built-up member 270 ends at 156 joints (the only
cause at 98); the other leg too narrow for the holding bolts 91 at 88
(29); the flat into another part 34 at 28 (6); a plate of other ends
on the other leg's face 25 at 16 (4); the member bolted onto on a
welded plate 14 at 14 (12); no clear place for the holding bolts 10 at
5 (2); the bend 3 at 3. *The built-up members*, traced on two towers
(48 ends): each is two angles back to back, the end lies on the inner
face of the back-to-back leg of the angle facing it and runs towards
that angle's outstanding leg, whose outer face is free on the far
side — the place a bent plate's flat takes at a single angle. It is
not tried because that flat carries no member, and the joint details
read the angle a plate's own bolts pass through from the first member
on the plate (`[plate.leg_bolts]` names a member and its leg, not an
angle of a built-up member): a change of the structure file and the
joint details, open question 50.

### A plate that cannot get its holding bolts: the test that refuses, said and counted

(Counted, built and measured on the eight private towers 2026-12-04; in
active development, not approved yet. The rows' words are new; the two
rules tried, `LayoutSettings::hold_grown_wide` and
`LayoutSettings::short_grown`, are off — `ohl-structure-layout run
--hold-grown-wide --short-grown` turns them on. No file format, check,
core or plugin rule changed; the plan got no new input.)

**The words.** A plate that carries members needs bolts of its own
onto the member it lies on, as many as its members' bolts on the
larger side (decision 7). They are looked for inside the plate as
planned, then inside the plate grown along that member; where neither
finds a place the plate is not planned and its ends are left for a
hand detail. The row said only that there was no place "inside the
plate, clear of the holes there, the members' legs and the steel in
the way", and why the grown plate was refused was not said at all. The
row now names **what refuses**. A row of places is tested for eight
things — the plate's outline, the start of the member's steel (where
the member ends at the joint), the holes and bolts there, the members'
legs on the plate, the seams of the plates bent or welded from it, the
steel standing over the face, the steel behind the flange, what is
laid out after it — and the words give the fewest of them that refuse
a row: "a place is there but for X" (the row nearest the work point
that one test alone refuses), "but for X with Y" (each pair, where two
together are the fewest), or "three or more of these refuse every
place". A plate shorter than the row says its length and the row's.
Only the last try's tests are worked out — the plate as planned where
it is not grown after, else the grown plate, said after "the plate
grown along M for them:". At a grown plate only the rows inside it
count (a row past its end is no finding), and where no row lies inside
it the words say that no row keeps its distances from the plate's
edges along the member (the flange's root, a seam or a cut). The files
are the same byte for byte but for these words. The second look at the
places is made only where a plate is refused; measured on the eight
towers the run's processor time is 2 773 → 2 800 s (within the scatter between
two runs).

**Counted** (eight private towers, the 577 ends left because their
plate cannot get its holding bolts, at 369 joints, the only cause at
86) — the plate as planned:

| What refuses the bolts inside the plate as planned | Ends | Joints |
|---|---|---|
| a place is there but for the plate's outline | 173 | 133 |
| three or more of the tests refuse every place | 113 | 84 |
| the plate is shorter than the row of bolts | 80 | 48 |
| the outline with the steel behind the flange | 56 | 44 |
| the outline with the holes and bolts there | 26 | 23 |
| the outline with the start of the member's steel | 22 | 22 |
| the outline with the steel standing over the face (open question 41 (a)'s kind) | 21 | 13 |
| the outline with the seams | 18 | 18 |
| the seams alone | 15 | 15 |
| a built-up member with no member flat on the plate | 14 | 14 |
| the holes and bolts alone | 8 | 8 |
| the flange too narrow for a bolt | 3 | 3 |
| other pairs | 28 | |

The grown plate: not tried at 280 ends (a plate stopping short of the
work point was never grown); at 235 ends no row keeps its distances
from the plate's edges along the member; at 22 the bolts find a place
but the outline round them would run into a member (20) or a plate
(2); the others are the built-up member (14), the start of the
member's steel or a seam (16), the narrow flange (3) and a few more.

**What the 235 are** (traced on one tower with the room, the distances
and the gauge lines printed): the grown plate is 1.5 m long and still
no row lies inside it, because across the flange no gauge line keeps
the bolts' distance in the plate (29 mm for a 16 mm bolt: the larger
of its edge and end distances, *on the safe side*) from the plate's
edge along the member. The plate lies on the flange's **inner face**,
its edge at the angle's root, on an angle 45 to 60 mm wide — the gauge
lines a bolt may take there lie 18 to 34 mm from the heel —, or it is
bounded by the **seam** of a plate bent from it, 17 to 22 mm from the
heel, from which the bolts keep the same distance. This is no fault of
the search: such a plate cannot be held by bolts of this size on this
face, and the end needs another form (the plate on the outer face, a
smaller holding bolt — the same question as a bent plate's narrow leg,
open question 50 (b)).

**Two rules tried, both off.** (1) `hold_grown_wide`: the grown plate
may be wider than the plate as planned where its bolts are — past the
flange's heel on an outer face and past its toe by what the bolts'
distances ask, the gauge lines staying on the flange. (2)
`short_grown` (open question 41 (b)): a plate stopping short of the
work point is grown along the member too, within its straight cuts and
the seams' sides, its outline round the bolts tested clear as a short
plate's always was. Measured together on the eight towers against the
step before: joints whole 3 930 → 3 889 (60 gained, 101 lost); 358 joints better and 323 worse; joints written 5 608 → 5 649; ends laid out 13 980 → 14 197; plates 5 795 → 6 144 (with bolts of their own 5 198 → 5 580); the ends left because their plate cannot get its holding bolts 577 → 373; clashes left after writing 320 at 126 joints → 308 at 122; the run's processor time 2 773 → 3 150 s. More ends are laid out, but 101 joints that were
whole are lost for 60 gained: the holding bolts placed farther along
the member run into a second plate on the same stretch of it (open
question 49) or lie under the leg of the member's other piece where
the two pieces of one part are turned differently (the next section),
found by the clash check after writing. Both stay off until those two
are settled; growing the plate by more than one reach each way was
tried on one tower and made fewer joints whole at a longer run (not
kept).

### The pieces of one part are not turned alone

(Traced, built and measured on the eight private towers 2026-12-04; in
active development, not approved yet. `LayoutSettings::one_part_kept`,
on; `ohl-structure-layout run --no-one-part-kept` gives the run
before. No file format, check, core or plugin rule changed; the plan
got no new input.)

**What was traced.** A member that runs through a joint — a diagonal
through the crossing, a bracing member through a redundant member's
end — is given in the file as two pieces with a connection of the kind
`continuous` between them: one piece of steel. The core reads two
pieces as one part only where they are in line and have the same
section, roll, reference and orientation; where the rolls differ it
reads them apart and says so. The run's own turns — the turn that lays
an end's bolted leg flat onto what it bolts onto, the half turn for an
end on the inner face or for what its plate would run into, the half
turns of step 2b — never turned a piece **the run itself had joined**
as one part. But a piece **given** one part in the file (confirmed by
a person, or joined by a run before) was not kept: the run turned the
piece at the joint it looked at and left the other. Counted in the
files of the step before: of the 6 043 pairs of pieces said one part through a joint, 120 were written with two rolls (61 a half turn apart, 30 more within a degree of a half turn, 26 less than 1° apart, 2 between 1° and 5°, 1 a quarter turn; 90 bracing members, 30 redundant members); of the joints between the two pieces 96 were counted whole, 10 written but not whole, 14 not written. A joint counted whole there was not
whole in steel: one angle cannot have two rolls, and the plates and
bolts on each side were laid out for a different lie of the same leg.

**The rule.** The pieces given one part through a joint are kept from
the run's own turns exactly as the pieces the run joins are — neither
is turned. Where a turn would have laid such a piece flat, a note says
it: "M: lies off what it bolts onto at J; one part with N through K:
not turned alone (one piece of steel has one roll)". The end then
stays off its flange or on the inner face and is laid out by what
those cases have (a plate welded in the member's plane, a bent plate)
or left for a hand detail with its row.

**Measured** on the eight private towers against the step before (the
rows' words, the two rules off): joints whole 3 930 → 3 897 (6 gained, 39 lost); 122 joints better and 150 worse; joints written 5 608 → 5 595; ends laid out 13 980 → 13 853; plates 5 795 → 5 631 (bent 779 → 739, with bolts of their own 5 198 → 5 084); clashes left after writing 320 at 126 joints → 268 at 111; the run's processor time 2 800 → 2 471 s; no pair of pieces said one
part is written with two rolls any more (0 of 6 043); 975 notes. This
is **an honest loss**: 33 joints fewer are counted whole, because 96
joints were counted whole with a member drawn as one piece and turned
two ways. The joints lost are ends a few degrees off their flange or
on an inner face that a turn of one piece alone had laid flat; the run
is shorter because fewer turns are weighed. Step 1's two rules (the
grown plate wider, a short plate grown) on top of this rule: joints whole 3 897 → 3 892 (51 gained, 56 lost; without this rule 60 gained, 101 lost), 343 joints better and 234 worse, ends laid out 13 853 → 14 108, plates 5 631 → 5 934, the ends left because their plate cannot get its holding bolts 586 → 379, clashes left after writing 268 at 111 joints → 236 at 95 — nearly even now; they stay off, the joints still lost having a grown plate that runs into a plate on the next member (open question 49's kind).

**Both pieces turned together** — the other physically sound answer:
the whole part turned, every piece of it, the turn weighed at all the
joints of all its pieces — is built since (question 51, the next
section; off by default).

### A part of several pieces turned as a whole (question 51)

(Built and measured on the eight private towers 2026-12-05, as decided
2026-12-04; in active development, not approved yet.
`LayoutSettings::one_part_together`, **off by default** —
`ohl-structure-layout run --one-part-together` turns it on. A layout
rule only: no file format, check, core, interface or plugin rule
changed; the plan got no new input.)

Since 2026-12-05 the rule is made as one last round after the run
without the parts' turns, its floor what that run writes
([question 56](#a-parts-pieces-turned-together-as-a-last-round-question-56));
the numbers below are those of the first form.

**The rule.** The pieces of a member that are one part through a joint
— given so in the file or joined so by the run —, which the rule above
keeps from being turned alone, are turned **together, by one angle**:

- *The turn that lays an end flat.* Where an end of any piece asks for
  a turn, one turn is worked out for the whole part over every end of
  every piece (the ends where two pieces meet as one part left out), as
  a member's turn is over its two ends: the middle of the turns the
  ends ask for, every end within the flatness allowed, else no turn. A
  part is turned only where every piece is in the run's hands (none
  held, laid out elsewhere, a leg or a chord, or rolled by hand) and
  the pieces are drawn in the same sense — the core reads pieces as one
  part only with the same roll, so a part with a piece drawn the other
  way is not turned, and the notes say so.
- *The half turn* (an end on a flange's inner face that cannot be laid
  out there) is kept for the part only where more of its pieces' ends
  are planned laid out and no joint of any piece lays out fewer ends.
- *Made only where no joint of the part is laid out worse.* The joints
  of the part's pieces are planned without the parts' turns first. A
  part's turn is refused where a joint of it is planned with fewer
  ends with the turn, and taken back — for all its pieces — where a
  joint of it is *written* with fewer ends than that plan (with the
  bent plates) has, or where the turn helps no joint of any piece.
  Each is said in the run's notes: *"A and B: one part, turned together
  by 3.20° …"*, *"… not turned together: J would be laid out with fewer
  ends with the turn; its roll as before"*.

Checked by hand on an invented X-brace (one diagonal in two pieces, one
part through the crossing, 30° and 45° off the legs' faces): both
pieces get the same roll, still one part in the file, and the crossing
lays out both diagonals' ends where it laid out one; a second run
writes the same.

**Measured** on the eight private towers, the rule on against off (the
state of the day, the built-up ends across a cross's gap laid out):
joints whole 4 077 → 4 090 (32 gained, 19 lost); 172 joints better and 135 worse; joints written 5 831 → 5 856; ends laid out 14 323 → 14 427; plates 5 990 → 6 082 (bent 749 → 779, with bolts of their own 5 304 → 5 362); clashes left after writing 282 at 116 joints → 308 at 131; the run's processor time 3 094 → 3 714 s (20 % more). 171 parts are turned to lay an end flat and 148 half a turn; 276 notes still say a piece is not turned alone (975 before any part was turned). Measured in three steps: with no test of the joints, the parts' turns lost more whole joints than they gained (39 gained, 70 lost — 32 of the lost: an end that had been on a bent plate now on a flat one whose holding bolt's head is found in another plate after writing); with the turn refused where a joint of the part is planned with fewer ends, and taken back where one is written with fewer ends than its plan without the turn and without bent plates, 35 gained and 53 lost; with that plan made with the bent plates, 32 gained and 19 lost.

**Off by default.** The rule gains more whole joints than it loses,
but it is not what was asked yet: 17 of the 19 joints lost are joints of a turned part's own pieces (2 are not): the test compares with the first plan made without the parts' turns, and the run without the rule ends with more ends laid out at those joints than that plan has (why — the other members' turns made after it, or the plates the turns are weighed without — is not traced yet); and the run takes a fifth longer (each turn taken back writes a
round again), above the tenth a new rule may add. Open question 56 in
the roadmap.

### The checks take the joint's legs by class (the decision on question 48)

(Built and measured on the eight private towers 2026-12-04; in active
development, not approved yet. **Decision (2026-12-04):** "Go ahead
with recommendations but keep in mind the speed of the calculations" —
question 48's recommendation: the link crate's checks first. No file
format, plugin rule or interface changed; the layout got no new input.)

**The rule.** Where a joint has no member of class `leg`, the checks
took every member within 30° of vertical for the joint's leg
([traced above](#the-joints-legs-in-the-checks-the-same-fallback-traced-open-question-48)).
They now take the joint's legs as the layout's hold rule does
(`welds::check_legs`): the members of class `leg`, else those within
30° of vertical **whose own class does not say they are no leg** —
never a member of class `bracing`, `redundant` or `crossing`. A member
without a class within 30° of vertical is still a leg. Three answers
change, each to the stricter side:

1. **Riders.** A steep hanger or post that *ends* at the joint is a
   member ending there like any other: the forces of the ends bolted
   onto it are added to its own end bolts, and its own steel at those
   bolts is checked under the larger of its own force and the resultant
   ([the force through a member's own end bolts](joint-groups.md#the-force-through-a-members-own-end-bolts-l14)).
2. **A plate's holders.** The end bolts of such a member on a plate no
   longer hold the plate. A plate with no bolts of its own onto a member
   (`[plate.leg_bolts]`) and no member said to hold it (`held_by`) at a
   joint whose only "legs" were such members reads **NOT CHECKED, NOT ON
   THE SAFE SIDE: plate … is held by nothing** — left out: the bolts
   holding it and the bearing under them; unsafe because a failure there
   would not be found; safe: the plate's own bolts onto the member it
   lies on, given in the file. The layout's second plate on a member end
   (L33) asks for the holders the same way (`plate_holders`).
3. **Plate buckling's free length** runs on past such a member's bolts
   to the next bolt that holds the plate, else to the plate's edge.

**Checked by hand** on an invented arm joint (a level chord and a
vertical hanger ending at it, both of class bracing, and a diagonal):
the diagonal laid onto the hanger pushes with 20 kN along
(4, 0, −5)/√41, the hanger pulls with 30 kN along +z — the hanger's two
end bolts carry 30·(0, 0, 1) − 20·(0.6247, 0, −0.7809) =
(−12.494, 0, 45.617) kN, 47.297 kN, where they were checked for the
hanger's own 30 kN; a plate carrying the hanger's and the diagonal's
ends with no bolts of its own reads held by nothing, where the hanger's
bolts were checked as its holding bolts; the free length of the
diagonal's bolts on that plate runs past the hanger's bolts. With the
hanger of class `leg` each answer is as before.

**Measured: the structure checks** of the eight private towers as laid
out by the step before, each with its one-case load table (ASCE 10-97;
17 285 member rows, 26 898 joint rows — the plates' parts and the bolts
onto a member):

| | before | after |
|---|---|---|
| member rows changed | | 0 of 17 285 |
| joint rows | 26 898 | 27 491 |
| rows new | | 1 557: a member's end bolts with the ends laid onto it 419, and its own steel there 419; holding bolts 189; bolts onto a member 131; said not checked 399 |
| rows no longer made | | 964: holding bolts counted through the steep member 486, and the bearing under them 478 |
| new rows with a usage; above 1.0; the largest | | 1 154; 232; 16.2 |
| rows in both that change | | 482 (477 up, 5 down) |
| rows above 1.0 that were not | | 95 (bolts onto a member 53, holding bolts 36, a member's bolts in a plate 6) |
| the largest increase | 0.04 | 40.2 (a plate's holding bolts) |
| plates said held by nothing, or how they are held not given | 144 | 215 (155 held by nothing — 71 of them counted as held by a steep member's end before, nothing said; 84 named that member as the leg not bolted onto them —, 60 as before) |
| no row said not checked is lost | | 0 of 223 |
| the checks' processor time, eight towers | 11.91 s | 11.89 s |

The five rows that go down are bolts whose force **rises** (one from
6.8 to 78.4 kN) and turns: the governing check was an edge distance
square to the bolt's force, which is another edge's now. With SIA 263
(the bundled `sia263`) the same rows are made and lost; 461 rows in both
change (456 up, 5 down), 108 go above 1.0 that were not and 1 no longer
is, 304 of the new rows are above 1.0 (the largest 17.0); its time
12.81 → 12.98 s. The code plugins read the same groups and needed no
change.

**Measured: the layout run** (it asks the same holders for a second
plate, and chooses the plates' thickness by the checks): joints whole
3 897 → 3 897 (none gained, none lost), 1 joint better and none worse
(one plate fewer: 5 631 → 5 630), ends laid out 13 853 as before,
clashes left after writing 268 at 111 joints as before; the run's
processor time 2 471 → 2 473 s.

**The core's part** (`member_ends::joint_leg`, what an end bolts onto
where nothing says so) was measured on a copy with a second fallback
and is not built: the fallback by class and,
where no leg is found so, the largest member running on through the
joint that the end is not in line with. On the same files no member
row changes; the joints with a bearing row of the bolts onto a member
go from 5 928 to 6 209 and those rows from 10 444 to 10 765, but 33
joints lose every bearing row (79 rows) and 441 have fewer; of the
rows in both 1 502 change (545 up, 957 down), 491 lose their usage,
186 are no longer above 1.0 and 116 are that were not. The layout run
with it: joints whole 3 897 → 3 936 (119 gained, 80 lost), 788 joints
better and 499 worse, joints written 5 595 → 5 467, ends laid out
13 853 → 13 854, plates 5 630 → 5 237, clashes left after writing 268
at 111 joints → 186 at 71, the run's processor time 2 473 → 2 214 s.
The condition decided for it — no bearing row lost, every answer
stricter or equal — is not met, so the core is unchanged (open
question 52 in the roadmap).

### A plate's outline notched round a member standing in it (question 41 (a))

**Decision (2026-12-04):** "Go ahead with recommendations but keep in
mind the speed of the calculations" — question 41's recommendation (a):
the plate's outline passing a member that stands in its thickness, by a
notch or by the plate on the level leg's other face. Built, in active
development (not approved yet).

**Which form.** Counted first on the eight private towers, at every plate the plan refuses because it would run into a part (380 ends left for it by the rows' classes; an upper bound — the holding bolts, the ends' own steel on the other face and the checks not tried): a notch round the parts, never under an end's own leg, would clear the outline of 122 ends; the plate on the flange's other face 24 as it is and 144 with a notch there too; either form 162; neither 214. Of the 48 level or named ends among them a notch reaches 26 and the other face as it is 5. At the 51 joints where it is the only cause a notch reaches every such end at 4, either form at 6. The notch reaches about five times as many ends
as the other face as it is, and the other face adds 40 ends to it at
most, each needing the ends moved across the flange: the **notch** is
built, the other face is not.

**The rule** (`LayoutSettings::notch_plates`, **off by default**;
`ohl-structure-layout run --notch-plates`). A flat plate's outline that
stops short of the work point and still runs into a member of the joint
(or a member's bolt) that no straight cut clears is notched round it:
the member's footprints in the plate's thickness together, grown by
half the gap all round, taken out of the outline (`notch::grown`,
`notch::bite`). A notch is made only where it

- stays clear of every end's own leg on the plate from the flange's toe
  over its bolts, and of the bolts' end and edge distances (the plate
  under a leg carries that end's force to the flange);
- bites the outline from one side: no hole, the plate in one piece;
- leaves the plate on the flange over half a square of its width;
- is one of at most three, each round a member — not round another
  plate, a splice's cover or a part not of the joint;
- is not asked where an end on the plate can be bolted onto the flange
  directly instead.

The plate's holding bolts keep the plate's ring from a notch's edges as
from its outline. The notch's corners are *as cut* (square): a radius
or a drilled corner is the fabricator's and does not change its size.
Each notch is said in the run's notes; the outline is written as the
plate's `outline` — a simple polygon that is no longer convex, no new
file form — and where the outline as drawn cannot take the notch it is
left out and the clash check after writing speaks.

**What reads a notched outline.** The plate's 3D solid (cut into
triangles by its ears), its clash pieces (convex parts: a part standing
in the notch is clear of them), its area and weight, and the drawing
read any simple polygon. The checks:

- a bolt's end and edge distances run to the nearest edge, a notch's
  where that is nearer;
- the width the net and gross sections cross is no wider than the
  section **symmetric about the member's line** at a notch's inner
  corner between the member's last bolt and the joint — twice the
  smaller distance from the line to the plate's edge or notch
  (`plate_checks::notch_width`). *Conservative*: the steel beyond the
  mirror image of the nearer boundary carries nothing, so the section
  taken has its centre on the force's line and a notch on one side
  brings no bending in the plate's plane into the check. Where the
  line passes through a notch the width is 0 and the row says so;
- plate buckling's free length runs on past a notch to the plate's own
  edge (`plate_checks::far_edge`); *conservative*: the longer length;
- a bolt's distance to a notched outline is measured to its edges
  themselves, not to their lines (`joints::bolts_near_edge`).

A corner counts as turning inwards from about 6° (outlines are written
in rounded millimetres; of 5 308 written outlines 1 367 have a corner
turning inwards by a rounding). The code plugins are given the bolt
groups' distances and widths, not the outline: no plugin rule or
interface changed. Checked by hand: the notch's area, a second notch, a
corner taken, a hole and two pieces refused; the symmetric section (70
mm of a 100 mm plate notched 25 mm deep, 35 mm from the line); the free
length past a notch; a member's leg standing in the notch clear of the
plate's solid and 20 mm into the same plate without it.

**Measured.** Measured on the eight private towers (6 852 joints, one-case load tables) against the step before: with the notch on, joints whole 3 897 → 3 893 (none gained, 4 lost); 35 joints better and 8 worse; ends laid out 13 853 → 13 877; plates 5 630 → 5 629; the ends left because their plate would run into a part 415 → 314 (the only cause at 51 → 32 joints, a cause at 256 → 219), those left because their plate cannot get its holding bolts 586 → 683 (the only cause at 82 → 105 joints, a cause at 288 → 324); clashes left after writing 268 → 272; the run's processor time 2 508 → 2 473 s. A notched plate clears its member but mostly cannot then get its holding bolts: the member standing in it takes their place on the flange. A first form let the notch pass under an end's own leg (clear of its bolts' distances only): 227 ends fewer left for the plate's outline, 241 more for its holding bolts, 12 ends fewer laid out in all, 4 whole joints lost for 2 gained, and its plates' sections read 0 where a member's line passes through the notch — not kept. Without the rule "not where an end can be bolted directly": 4 whole joints lost, none gained, 41 joints better and 17 worse. Four ends at four joints of two towers lie on plates whose outline already had a corner turning inwards: their bolts were measured to the *line* of an edge beyond its end and said too near it; measured to the edge itself they keep their place (4 joints better, none worse, none whole more or fewer; each keeps a clash that is said). The structure checks of the eight towers as laid out before (ASCE 10-97, one case each): the same rows at seven towers (the eighth's earlier rows were of another layout and are not compared); no row reads a notched section; their processor time 11.89 → 11.94 s. On the towers laid out with the notch on, 19 check rows read a notched section.

**Why it is off.** No joint more is whole with it and the notched
plates mostly end at the next refusal; it costs little time. What would
make it count is the holding bolts of the notched plate — the plate
grown along the member for them (question 41 (b), waiting for question
49's form) — and then the checks' rows of those plates read with it.
No before/after picture yet: no joint of the invented tower asks for a
notch.

### Two plates on the two faces of one flange share one row of holding bolts (question 49 (a))

**Decision (2026-12-04):** "Go ahead with recommendations but keep in
mind the speed of the calculations" — question 49's recommendation:
(a) where two plates lie on the two faces of one flange, one row of
holding bolts through plate, flange and plate, counted for both — as
many as the larger of the two asks, each bolt checked in double shear
with both plates' forces, as the shared bolt of two light ends
(decision 2); (b) where they lie side by side on one face, one plate
for both planes' ends. Form (a) is built, in active development (not
approved yet); form (b) is not built (below).

**Counted first.** On three of the eight private towers, every time a
plate was given its holding bolts while another plate already held
itself on the same member or on a piece in line with it (over the plans tried): where the two
are parallel they lie almost always on **the two faces of one flange**
— one on the outer face, one on the inner face, the faces exactly one
flange thickness apart — and the second plate gets no bolts at 48
joints of the same member (and at about as many of two pieces in line)
although the first plate's row has at least as many bolts as it asks.
Two plates **side by side on one face** of two pieces in line are far
fewer (a plate without bolts at 12 joints), and a flat plate and a
bent plate's flat on the same face are already one plate.

**The rule** (`LayoutSettings::hold_shared`, on by default;
`ohl-structure-layout run --no-hold-shared` gives the run of before).
A flat plate that needs bolts of its own onto the member it lies on
looks first at a plate planned before it on the **other face of the
same flange** — of the same member, or of a piece in line with it that
is one part with it through the joint and has the same flange. Where
that plate holds itself by at least as many bolts as this plate asks
(decision 7: as many as its members' bolts on the larger side), this
plate takes **those bolts**, where each of them passes every test a
bolt of its own would: inside this plate's outline by its edge and end
distances (as planned; else as grown along the member), on the
member's steel, the default spacing from the holes there and from the
bolts on this plate, clear of this plate's ends' legs, of the seams
and of the steel on its side. Only where they do not fit is a row of
its own looked for, as before. A plate that asks more bolts than the
first has does not take them (it looks for its own row; said by the
rule that refuses, as before). The two plates are written with the
same `[plate.leg_bolts]` — the same member, leg, bolts and places —
and the run's notes say it: *"held by the n holding bolt(s) of the
plate on the other face of …'s flange — one row through plate, flange
and plate"*. One bolt size per joint is kept: the row is the first
plate's.

**The row made longer where the second plate asks more**
(`LayoutSettings::hold_shared_more`, on by default; `ohl-structure-layout run --no-hold-shared-more` gives the run before; the decision's
words: *"as many as the larger of the two asks"*; built 2026-12-04, in
active development, not approved yet). Where the second plate asks
more bolts than the first plate's row has and finds no row of its own,
the joint is planned **once more** with the first plate asked for as
many bolts as the second needs: its row is looked for anew with that
number — inside its outline as planned, else with the plate grown
along the member, by every test of a row of its own — and the second
plate then takes that row, as above. The plan again is kept only where
it lays out more member ends and leaves no more members for a hand
detail; else the first plan stands. One bolt size per joint is kept
(the row stays the first plate's); the checks read the longer row as
any shared row (each plate's plane with its own force — the first
plate's bolts are then more than its own members ask, on the safe
side — and the flange's bearing under both). Checked on an invented
joint: a gusset's row asked longer has as many bolts as asked, on one
line at the same spacing; asked for no more than it has, it is the row
of before. **Measured.** On the eight private towers, against the step before: joints whole 3 927 as before (none gained, none lost); three joints better (as many member ends or more on fewer plates), none worse; member ends laid out 13 890 → 13 891; plates 5 710 → 5 705; clashes left 272 at 115 joints as before; the layout run's processor time 3 130 → 3 100 s (both with other work on the machine): no cost beyond the scatter. **No pair of plates more shares a row.** Traced on one tower: in about two thirds of the plans made again the first plate's row comes as long as asked (2 → 4 bolts), but the second plate is one stopping short of the work point, shorter along the member than that row, and such a plate is not grown for holding bolts (`short_grown`, off by default: question 41 (b)); in most of the others the first plate finds no place for the longer row (8 or 9 bolts asked) and the first plan stands. Tried and not kept: a short plate grown along the member for the other face's row only — six joints with as many ends on fewer plates, none whole, no pair more written, the effect not traced to the row itself.

**What the joint details make of it** (`shared_hold`; no mark in the
file: two plates of a joint whose own bolts onto the same member lie
at the same places within a millimetre, of the same size and number,
one plate on the outer and one on the inner face). One row is **drawn
and counted**: the outer plate's — the heads beyond the inner plate,
the nuts beyond the outer one, the grip through the three plies —; the
inner plate keeps the places (its outline round them, its distances)
and draws none. The clash check takes each bolt as passing through
both plates. Bolts at other places, of other sizes or numbers, or two
plates on the same face stay two rows (two bolts in one place: the
clash check shows it).

**What the checks read.** Each plate keeps its own holding group: its
bolts under its own members' forces on **one shear plane** — its own
face of the flange. A bolt through plate, flange and plate is sheared
at each face by the force of the plate lying there, not by both: the
two planes of the double shear are checked each with its own force
(as the two ends of decision 2's shared bolt). The **flange** between
them bears both at the one hole: the group of the bolts onto the
member sums, case by case and as vectors, what the bolts in one hole
carry — its bearing, its distances and its net section under the two
plates' forces together (said in the row's notes). *Conservative:*
each plate's bolts are checked as if that plate alone loaded them on
its plane (no relief by the other plate), and the flange with the
vector sum. Checked by hand on an invented joint (a leg, a plate on
each face of its flange, a diagonal on each, two M16 through all
three): each plate's holding row is the row of that diagonal loaded
alone; with one diagonal loaded the flange's bearing force is that
plate's; with both, the most loaded bolt bears the vector sum of the
two plates' shares — each diagonal's force shared equally by the two
bolts plus its moment about their middle by their lever arms — to
within a newton of the hand calculation. The code plugins read the
same groups; no plugin rule, plugin interface, core or file format
changed.

**Measured.** Measured on the eight private towers (6 852 joints, one-case load tables) against the step before: joints whole 3 897 → 3 927 (30 gained, none lost; 61.7 % of the 6 365 joints the layout can lay out, 61.2 % before); 35 joints better and 3 worse (none of the 3 whole before); joints written 5 595 as before; ends laid out 13 857 → 13 889; plates 5 634 → 5 711 (bent 739 → 766, with bolts of their own 5 087 → 5 137); 36 pairs of plates are written on one row (34 rows of two bolts, 2 of four); a clash after writing the only cause at 109 → 85 joints (a cause at 188 → 189), a plate that cannot get its holding bolts the only cause at 82 joints as before (a cause at 288 → 285); clashes left after writing 272 at 115 joints as before; the run's processor time 2 474 → 2 530 s (2.3 % more). The structure checks of the eight towers (ASCE 10-97, one case each): on the layout of the step before every row is the same (eight of eight towers, compared row by row: no check changed where no row is shared); on the new layout 34 bearing rows say that two plates share their holding bolts; the checks' processor time 11.9 s before and after. The three joints laid out worse are
neighbours' effects (a plate now laid out takes the place an end had
at the next joint of the same member); none was whole before.

**Not built, and why.** *Form (b)*, one plate for two planes side by
side on one face: counted, it is the smaller part (12 joints of three
towers where the second plate gets no bolts), and one plate across
two pieces in line that are not one part would join them as a splice
does — a load path the layout must not make by itself; where the
pieces are one part the planes can be joined, still to build. *A
first plate with fewer bolts than the second asks* (25 joints of three
towers when counted): built since, see "The row made longer" above.
*No before/after picture yet:* no joint of the invented tower takes a
shared row (its ends on the two faces of a flange go onto one plate
with both faces used, or find rows apart), and an invented K-brace
with one diagonal turned does the same; the rule's test on the
invented tower holds it to what is written (the same bolts on both
plates, one row drawn, no clash of the row with either plate, a run
again the same). **Found on the way:** the joint details drew the own
bolts of a plate on a flange's **inner** face from the flange's outer
face as if the plate lay there — corrected in the next section.

### A plate on a flange's inner face: its own bolts drawn where it lies

(O44 L34, 2026-12-04; built, in active development, not approved yet.
A correction of the joint details' geometry, not a design choice: open
question 53 of the step before.)

**What was wrong.** A plate's own bolts onto the member it lies on
(`[plate.leg_bolts]`, `[plate.also_bolts]`) were drawn from the
flange's **outer** face with the plate's thickness beyond it, whichever
face the plate lay on. For a plate on the **inner** face each bolt was
drawn shifted by the plate's thickness — its head inside the plate, its
nut clear of the outer face by the plate's thickness — and the clash
check after writing tested it there.

**What is drawn now** (`joints::plate_leg_arrival`, `held_inner`). The
face is read from the plate's plane at its first bolt (beyond the
flange from its outer face: the inner face). There the bolts' places
lie on the face between flange and plate and their axis points out
through the flange: the **head on the flange's outer face**, the shank
through flange and plate, the **nut and the shank's end over the
plate**. That is the slab the layout always kept clear for these bolts
(behind the flange the head, over the plate the nut): plan and drawing
now agree. A plate on the outer face, on an angle of a built-up member
or between its angles is drawn as before; so is a row shared by two
plates (the outer plate draws it through the three plies). A bolt's
length, its place across its axis and the bill of materials do not
change.

**What reads the place.** Three readers are held to what they read
before, because they compare in one plane what lies in one flange:

- the holes of one flange are compared **on its outer face**
  (`held_hole`): the bearing group of the member in the joint checks
  (bolts in one hole, holes overlapping) and the run's test after
  writing for holes overlapping in the member the plate is held onto;
- the groups' planes take the bolts' axis **into the flange** on both
  faces (`joint_groups`): the places said in the checks' rows are those
  of before;
- a plate with no member's bolts on it (its members on plates bent from
  it or welded to it) has its thickness laid from its outline **back to
  the flange**, as a plate with members on it.

What does change in the checks are the distances measured in space
from a point of the plate to one of its holding bolts: they now run to
the bolt on the plate's face; before, to its place on the far face of
the flange, one flange thickness off the plate. These are the lever of
a bent plate's force about its bend to the hold's farthest bolt
(shorter; the earlier value was longer than the plate itself allows)
and the plate's free length in compression to its nearest holding bolt
(a millimetre either way).

**Checked by hand** on an invented joint (a leg, a 10 mm plate on the
inner face of its 7 mm flange with two M16 of its own, a second plate
on the outer face with its row 20 mm farther along the leg as the
reference): the inner plate's bolts lie 7 mm on from the outer face,
their axis against the outer plate's; each bolt's steel reaches from
10.4 mm beyond the outer face (the head, 0.65 d) to 34.6 mm inside it
(flange 7, plate 10, nut and shank end 1.1 d = 17.6); its hole is
compared on the outer face; with the diagonal on the plate nothing of
the bolts runs into plate, leg or diagonal; the same plate with only
its own bolts is the same solid.

**An invented joint that read differently.** A leg in two pieces, the
upper nested 150 mm into the lower, a diagonal on a plate on the lower
piece's inner face (the joint of the rule that keeps holding bolts
clear of the joint's steel, above): a run without that rule found a
holding bolt's head in the nested piece. That head was drawn on the
wrong side of the flange; drawn on the outer face, where the nested
piece is not, nothing runs into it and the run without the rule lays
the joint out too. The rule itself (the slab kept clear: the head
behind the flange, the nut over the plate) is unchanged; of the rows
it took away when measured — "the head of a plate's holding bolt
against a member 47 → 3" — those at plates on an inner face were rows
of the wrong drawing (how many of the 47 was not counted). In this joint the
plate lies on the same face as the nested piece's flange along the
lap, and the clash check said nothing between the two (question 54:
traced and corrected, [below](#a-plate-against-a-member-lapping-the-one-it-lies-on-question-54);
the plate lies on the outer face since).

**Measured.** On the eight private towers, against the run before (the same code with the bolts drawn as before): joints whole 3 927 → 3 927 (none gained, none lost); two joints better and one worse, none of them whole (the worse one: a holding bolt's head is now found in a plate where two shanks were found before); member ends laid out 13 889 → 13 890; plates 5 711 → 5 710 (bent 766 as before, with their own bolts 5 137 → 5 136); clashes left 272 at 115 joints as before; the families of the joints not whole as before (leg off the flange 896 as only cause and 707 shared); the layout run's processor time 3 210 → 3 130 s, both measured with other work on the machine (about 2 530 s alone): no change beyond the scatter. The structure checks (ASCE 10-97, one-case tables, on the same laid-out files with the old and the new reading): members' rows 17 285, the same; joint rows 27 621 and 27 621, none only in one; the bearing rows the same; the usage differs in 58 rows — 30 rows of a member's bolts in a plate (the plate's free length; 12 up by at most 0.4 %, 18 down), 2 rows of holding bolts down, 26 rows of a bent plate's bend down (about 7.5 %: the lever to the hold) — none crosses 1.0; the words differ in 94 rows and 31 free-length notes (the free length to the nearest holding bolt, a millimetre either way); processor time 15.6 s both.

### A plate against a member lapping the one it lies on (question 54)

(Traced, corrected and measured on the eight private towers 2026-12-04;
in active development, not approved yet. The clash check's correction
is always on; the plan's rule is `LayoutSettings::lapped_clear`, on —
`ohl-structure-layout run --no-lapped-clear` plans as before. No file
format, structure check, core, interface or plugin rule changed.)

**Traced by hand** on the invented joint above (a leg in two pieces,
the upper nested 150 mm into the lower, a diagonal on a 6 mm plate on
the lower piece's inner face): the plate's solid and the nested piece's
flange share 44 mm across the flange, the 150 mm of the lap along the
leg and the plate's whole thickness — two pieces of steel in one place.
The clash check's pieces are exactly these solids; the pair was **never
tested**. A plate was excused against every member *in line* with the
member it lies on (a plate on one piece of a leg lies against the next
piece end to end, and touching there is no clash), and a nested piece
is in line with the piece it is nested in. The plan had the same gap: a
plate's outline was not held against the other piece of the leg.

**The correction.** The excuse holds only for two members in line that
do **not lap** (`clash::laps`: measured from the work point along each
member's own line, the two members' steel overlaps by more than the
check's 1 mm — one of them has a cut below 0 that the other's cut does
not make room for). Against a member lapping the one it lies on — a
leg's other piece nested in it or lapped onto it — a plate is tested
like against any other member. In the plan (`lapped_clear`), a plate's
outline is kept clear of such a member's steel as it is of the members
running through the joint: the plate goes on the other face, stops
short, or its end is left for a hand detail with the member it would
run into. In the invented joint the plate now lies on the lower piece's
outer face, its two holding bolts past the lap, the joint whole and
nothing running into anything; with the plan's rule off, the check
after writing names the nested piece and the plate, and the end is
left.

**Measured.** In the files of the step before, read with the corrected
check: 16 plates lie in a member lapping the one they lie on, at 10
joints of five towers, 1.9 to 8.0 mm deep (median 5.9 mm) — none of
the 10 joints was counted whole. A run with the correction alone finds
them after writing and takes the leg's lapped end back at those 10
joints; every total stays (joints whole 4 053). With the plan's rule,
against the step before: joints whole 4 053 → 4 053 (none gained, none lost); 9 joints better and 14 worse, none of them whole (13 with fewer ends, 1 with as many ends on more plates); joints written 5 778 → 5 785; ends laid out 14 244 → 14 235; plates 5 908 → 5 912 (bent 751 → 749, with bolts of their own 5 223 → 5 228); clashes left after writing 290 at 124 joints, as before; the run's processor time 3 177 → 3 293 s (3 216 s with the check's correction alone): within the scatter of runs beside other work. The 10 leg joints are laid out
again, their plates clear of the lap; the joints laid out worse are
ends whose plate no longer fits beside the lap (left with their row)
and their neighbours' turns. The structure checks were not run again
(no check changed).

### Question 41 (b)'s two rules and the notch measured again (2026-12-04)

(O44 L34; the three settings built before — `notch_plates`,
`hold_grown_wide`, `short_grown` — measured on top of the shared row,
its longer form and the corrected place of a plate's own bolts on an
inner face. Nothing new built.)

On the eight private towers (6 852 joints, one-case load tables), each against the defaults of the step before (joints whole 3 927, member ends 13 891, plates 5 705, clashes left 272 at 115 joints, processor time 3 100 s; all runs with other work on the machine): **the notch alone** — joints whole 3 923 (none gained, 4 lost), 31 joints better and 8 worse, ends 13 911, plates 5 700, clashes left as before, processor time 3 084 s (no cost); **question 41 (b)'s two rules alone** (`hold_grown_wide`, `short_grown`) — joints whole 3 914 (49 gained, 62 lost), 331 joints better and 239 worse, joints written 5 595 → 5 631, ends 14 138, plates 6 001, clashes left 240 at 99 joints, processor time 3 247 s (+5 %); **all three together** — joints whole 3 913 (71 gained, 85 lost), 463 joints better and 278 worse, joints written 5 657, ends 14 198, plates 5 978, clashes left 272 at 115 joints, processor time 3 946 s (+27 %, above the speed rule's 10 %). When measured before the shared row and the bolts' corrected place, the two rules together gave 60 gained and 101 lost: the balance is better (−14 in place of −41) and still a loss of whole joints, and together with the notch the run is too slow.

**All three stay off by default.** The rule to turn them on — a gain
together without losing a whole joint, or each loss honest and said,
within the speed rule — is not met: more member ends are laid out
(+307 with all three) and more joints written, but more whole joints
are lost than gained, and the losses are not yet read one by one
(with the earlier measurement: grown plates whose holding bolts or
outline then clash after writing). The pairs of plates sharing one row
are the same in all three runs: the row made longer does not gain from
`short_grown` either.

**The joints the two rules lose, read by class (2026-12-05).** The two
rules of (b) (`hold_grown_wide`, `short_grown`) on again, on the state
of that day (measured with a part's pieces turned together,
[question 51](#a-part-of-several-pieces-turned-as-a-whole-question-51)),
on the eight private towers: joints whole 4 057 → 4 033 (60 gained, 84 lost); 350 joints better and 272 worse; joints written 5 855 → 5 878; ends laid out 14 366 → 14 580; plates 6 037 → 6 305 (bent 753 → 743, with bolts of their own 5 341 → 5 638); clashes left after writing 322 at 140 joints → 279 at 123; the run's processor time 3 522 → 3 859 s (10 % more). By the rows of the ends left at the 84 joints (a joint can have more than one): at 32 a plate would run into a member of the joint, and stopped short of the work point it would lie on its flange over less than half a square of its width; at 20 a plate would run into a plate on another member, the same said; at 6 the shank of a plate's holding bolt is found in another plate after writing; at 6 a plate's own bolts would lie beyond the end of their member's steel; at 6 a bent plate does not fit (no room for its own bolts, or the place of a welded plate not followed); at 6 other rows (holes overlapping, a bolt nearer the plate's edge than its distances, a leg off its flange). At 66 of the 84 joints an end is turned otherwise than without the rules — the run's weighing of the turns counts the ends on grown plates —, at 18 none is.
The dominant class is the growth itself: a plate made longer or wider
for its holding bolts is grown without looking at what stands beside
it, runs into a neighbour or its plate, and the end is then left where
the plate that was not grown had carried it. Nothing is turned on.

### A grown plate kept to the side that is clear (question 41 (b), first step)

(Built 2026-12-05, in active development, not approved yet.
**Decision (2026-12-04):** *"Go ahead with recommendations"* — question
41 (b) as recommended: first a plate grown only as far as its outline
stays clear, towards the side that is clear, then the turns weighed
without the growth, each measured. `LayoutSettings::grown_clear`, **off
by default**; `ohl-structure-layout run --hold-grown-wide --short-grown
--grown-clear` turns it on with the two rules. No file format, check,
interface or plugin rule changed.)

**What it does.** Where one of the two rules of (b) grows a plate for its
holding bolts — wider than planned (`hold_grown_wide`), or a plate
stopping short of the work point (`short_grown`) —, the plate is grown
along the member each way **only as far as the outline its bolts could be
drawn with there stays clear** of the joint's members and of the plates
laid out before it: the room grown that way across the band the holding
bolts may take on the flange (clear of the heel's leg and root by the
nut, the edge distance from the toe) and the plate's distances round
them (*on the safe side*: as wide as any row of bolts could make it),
the longest clear growth found by halving the range, to the holding
bolts' own search step (2 mm; *an assumption*: what the plate runs into
stands farther out the more it grows). A way not clear even ungrown is
not grown at all. Where neither way is clear the plate is not grown by
the two rules: a plate stopping short is then not grown (its ends left
as without `short_grown`, with the words *"either way along it its
outline would run into …"*), any other plate gets the room it has
without `hold_grown_wide`. The plates planned after it keep clear of its
outline grown round its holding bolts (before: of its outline as
planned; the clash check after writing found the rest). The outline
round the bolts chosen is tested afterwards as before.

**Measured** on the eight private towers (6 852 joints, one-case load
tables), each against the defaults of the day (joints whole 4 093,
member ends 14 361, plates 6 080, clashes left 335 at 145 joints):

| run | joints whole | gained / lost | better / worse | written | ends | plates (bent, with own bolts) | clashes left |
|---|---|---|---|---|---|---|---|
| the two rules alone | 4 080 | 49 / 62 | 360 / 212 | 5 932 | 14 632 | 6 345 (750, 5 683) | 365 at 151 joints |
| the two rules and `grown_clear` | 4 041 | 41 / 93 | 410 / 274 | 5 940 | 14 613 | 6 313 (733, 5 666) | 395 at 169 joints |

The run's processor time with `grown_clear` and the two rules, side by
side with the defaults tower by tower in one sitting: 4 050 → 4 203 s
(4 % more). Off, the run writes the files of before byte for byte.

**It stays off: it loses more whole joints than the two rules alone**
(against them 8 gained, 47 lost). Of the 47, at 22 a plate is refused in
the plan because it would run into a part — among them the plates of
later planes kept clear of a grown outline —, at 22 two plates, or a
plate and a holding bolt's head, still run into each other after
writing, at 10 an end is turned otherwise; only 5 joints carry the words
of a plate grown neither way. What loses whole joints with the two rules
is not where a plate grows: at 60 of the 62 joints the two rules lose, an
end is turned otherwise than without them — the run's weighing of the
turns counts the ends on grown plates, and in the turn it then takes a
plate stopping short of the work point would lie on its flange over less
than half a square of its width (32 joints), or runs into a plate on
another member (20). That is the recommendation's second step: the
turns weighed on plans without the growth (open question 41 (b) in the
roadmap).

### The turns weighed on plans without the growth (question 41 (b), second step)

**Decision (2026-12-05):** "Ok with recommendations, speed part after
part 30" — step (2), the turns weighed on plans without the growth,
built and measured with and without step (1); the two rules and step
(1) stay off until then. Built 2026-12-06, in active development, not
approved yet; `LayoutSettings::turns_without_growth`, **on** — it acts
only with `hold_grown_wide` or `short_grown`, both off by default, so the
defaults write the files of before byte for byte;
`ohl-structure-layout run --hold-grown-wide --short-grown
--turns-with-growth` weighs the turns with the grown plates, as before.

As the run weighs the members' turns without the plates between a
built-up member's angles (L16) and without a plate's holding bolts on a
built-up member's angle (decision 31), it now weighs them without the
growth of the two rules of (b): the plans on which the half turns, the
quarter turns and the other faces are chosen are made with neither
rule; the plans the run writes are made with the rules afterwards. The
newest rule never changes a member's roll through that weighing.

**Measured** on the eight private towers (6 852 joints, one-case load
tables), in two pairs of runs side by side tower by tower, nothing else
running, the same binary (the defaults' 24 files the same byte for byte
as before):

| run | joints whole | gained / lost against the defaults | better / worse | written | ends laid out | plates (bent, with bolts of their own) | clashes left after writing |
|---|---|---|---|---|---|---|---|
| the defaults | 4 093 | — | — | 5 876 | 14 361 | 6 080 (775, 5 374) | 335 at 145 joints |
| the two rules, the turns weighed with the growth (as before) | 4 080 | 49 / 62 | 360 / 212 | 5 932 | 14 632 | 6 345 (750, 5 683) | 365 at 151 joints |
| the two rules, the turns weighed without the growth | **4 120** | **29 / 2** | 277 / 43 | 5 931 | 14 654 | 6 268 (761, 5 593) | 397 at 167 joints |
| the two rules and `grown_clear`, the turns weighed without the growth | 4 090 | 23 / 26 | 335 / 91 | 5 939 | 14 656 | 6 262 (765, 5 581) | 419 at 181 joints |

The run's processor time against the defaults in the same sitting: the
two rules with the turns weighed without the growth 2 456 → 2 641 s
(7.5 % more), with `grown_clear` as well 2 616 s (6.5 % more); the two
rules as before 2 660 s (8.3 % more, the other sitting). Against the two
rules as before, weighing the turns without the growth gains 62 whole
joints and loses 22, at no added time; `grown_clear` on top of it loses
again (10 gained, 40 lost).

**The two joints still lost** are one joint of an arm and its mirror
image. A member that no one roll lays flat at both its ends is turned
to lie flat at its other end, bottom up first (decision 20); the turn is
kept only where an end of it is then laid out. Without the rules both
its ends are laid out with the turn (at this joint 2° off the other end's
turn, bolted flat), and the joint is whole; with the rules the plans
with the grown plates lay out neither of its ends, the turn is taken
back (its roll as the file had it), and at this joint the member then
lies 25° off its flange — left for a hand detail. That test, which keeps
a turn only where it helps a joint, still reads the plans with the
growth (open question 63 of the roadmap).

**Result: off.** The two rules with the turns weighed without the growth
make 29 joints whole and lose 2, within the speed rule — but a whole
joint is lost, so `hold_grown_wide` and `short_grown` stay **off by
default**; `grown_clear` stays off (it loses more than it gains).
`turns_without_growth` stays on: it changes nothing while the two rules
are off, and with them it is the better weighing.

### The test that keeps a turn, read without the growth (question 63)

**Decision (2026-12-06):** "Unless it's very critical go ahead with
recommendations" — the test that keeps a member's turn only where an end
of it is laid out reads the plans without the growth too, as the turns
are weighed; measured; the two rules on by default only if then no whole
joint is lost against the defaults and the time stays within a tenth.
Built and measured 2026-12-07; **not kept**.

As built for the measurement: where the plans with the growth lay out no
end of a turned member, its joints were planned once more without the
growth (with the run's guard as it stood, recording nothing), and the
turn was kept where those plans lay out an end of it.

**Measured** on the eight private towers with the two rules, against the
defaults in one sitting (the defaults' 24 files the same byte for byte):
joints whole 4 093 → 4 083 (29 gained, **39 lost**); 291 joints better
and 80 worse; joints written 5 876 → 5 930; ends laid out 14 361 →
14 633; plates 6 080 → 6 210; clashes left after writing 335 at 145
joints → 397 at 167; processor time 5.1 % more. Against the two rules
with the test as before (4 120 whole, the other sitting): 37 whole
joints lost, none gained; 78 turns more kept (547 refused, 625 before).

**Why:** a turn kept because the plans without the growth lay out an end
of it is written with the growth all the same — and those plans lay out
no end of it there. The member then lies turned with nothing laid out
at its joints, where with the test as before it went back to its roll
and its neighbours were planned for that. The two joints of question 41
(b)'s second step stay lost too (the turn kept, its joints still planned
with the growth). Reading the test without the growth only helps where
the joints of such a turn are also planned without the growth (open
question 64 of the roadmap).

**Result:** the reading is not kept (the code as before); the two rules
`hold_grown_wide` and `short_grown` stay **off by default**, `grown_clear`
off, `turns_without_growth` on.

### The guard for the growth (question 64)

**Decision (2026-12-07):** "go ahead with recommendations" — a guard for
the growth of question 41 (b)'s two rules as for L15, L20, the lap and
decision 31; the two rules measured again with it and turned on by
default only if then no whole joint is lost against the defaults and the
time stays within a tenth. Built 2026-12-08, in active development, not
approved yet; `LayoutSettings::grown_weighed`, **on** — it acts only with
`hold_grown_wide` or `short_grown`, both off by default, so the defaults
write the files of before byte for byte;
`ohl-structure-layout run --hold-grown-wide --short-grown
--grown-unweighed` weighs the growth in the plan only, as before.

A joint whose plan says a plate grown along its member for its holding
bolts (laid out or refused so) is also planned without the two rules
(`PlanCtx::no_grown`: the plan with both rules off). Written with the
growth and laid out with fewer ends after the checks after writing than
that plan lays out, or as many on more plates, it is planned again
without the growth; should it then lay out less than with the growth,
it is planned with it again and kept so (never a third try) — as the
run's guards weigh the plates between a built-up member's angles, the
lap first and decision 31's holding bolts. The guard is the last of the
run's guards in a pass: a joint another guard plans again is weighed
after that.

**Measured** on the eight private towers (6 852 joints, one-case load
tables), four runs side by side tower by tower in one sitting (the
defaults' 24 files the same byte for byte as before):

| run | joints whole | gained / lost against the defaults | better / worse | written | ends laid out | plates (bent, with bolts of their own) | clashes left after writing | processor time |
|---|---|---|---|---|---|---|---|---|
| the defaults | 4 122 | — | — | 5 972 | 14 524 | 6 377 (846, 5 500) | 351 at 153 joints | 2 595 s |
| the two rules, without the guard | 4 149 | 29 / 2 | 285 / 51 | 6 015 | 14 812 | 6 545 (825, 5 714) | 413 at 175 joints | 2 830 s (9.0 % more) |
| the two rules with the guard | 4 149 | 29 / 2 | 286 / 35 | 6 024 | 14 832 | 6 561 (816, 5 721) | 413 at 175 joints | 3 104 s (19.6 % more) |
| the two rules with the guard, the test keeping a turn read without the growth (question 63) | 4 112 | 29 / 39 | 297 / 75 | 6 023 | 14 802 | 6 503 (794, 5 685) | 413 at 175 joints | 3 073 s (18.4 % more) |

Against the two rules without it, the guard makes no joint whole more
and loses none; 19 joints are laid out better (more ends, or as many on
fewer plates) and 2 worse, at 9.7 % more processor time. **The two
joints still lost** are the joint of an arm and its mirror image of
question 41 (b)'s second step: there the member's turn of decision 20 is
taken back before any guard weighs the joint (no end of it laid out with
the growth), so the guard never sees it. Reading the test that keeps a
turn on the plans without the growth as well (question 63), so that the
guard could plan such a joint without the growth, again loses 37 whole
joints against the guard alone (none gained), as question 63's reading
did without the guard (not traced further).

**Result: off.** A whole joint is still lost and the time is above a
tenth, so `hold_grown_wide` and `short_grown` stay **off by default**;
question 63's reading is not kept (the code as before). The guard stays
on: it changes nothing while the two rules are off, and with them it
lays out fewer joints worse (35 against 51).

### A plate bent round an angle of a built-up member (question 50 (a))

(Built 2026-12-05, in active development, not approved yet.
**Decision (2026-12-04):** *"Go ahead with recommendations but keep in
mind the speed of the calculations"* — question 50 (a) as recommended:
`[plate.leg_bolts]` may name the angle of a built-up member, then the
bent plate there, built together with question 44.
`LayoutSettings::bent_built_up`, on; `ohl-structure-layout run
--no-bent-built-up` gives the run of before. **Structure file version
36**: `[plate.leg_bolts]` `angle` — a core change, approved with the
decision: additive, older files read unchanged.)

**The end it is for.** An end bolted onto a member of two angles back
to back can lie on the **inner face** of the leg of the angle facing it
— the face towards that angle's other leg — and run from the joint
towards that other leg: its steel would cross it. On a single angle the
layout takes such an end onto a plate **bent round the other leg**
([J2b](#measured-j2b-the-bent-plate-2026-11-19)): one flat in the end's
plane, carrying it, the other flat on the other leg's outer face, held
there by bolts of its own. On a built-up member the same place exists —
the other leg of the angle facing the end, whose outer face is free —
wherever the end is not taken onto a plate between the angles (the run
plans a joint without such plates where they lay out less there) —, but
the plate was not tried there: its flat on that leg carries no
member, and the joint details found the angle a plate's own bolts pass
through only from the first member on the plate. Such an end was left,
"turn it, or lay it out by hand".

**What is built.** The plate's own bolts may now name the angle they
pass through: `[plate.leg_bolts]` `angle`, its place among the
section's angles counted from 1 (`[[section.part]]`), with `leg` that
angle's long or short leg. The joint details draw the bolts through that
angle's leg (`joints::plate_leg_arrival`), whatever members the plate
carries; the clash check and the joint checks take them from there as
any plate's holding bolts. The plan reads the angle facing the end as a
single angle (`joints::facing_part`) and lays out the bent plate round
its other leg exactly as on a single angle — the end pulled back past
the bend, the flat on the other leg held by as many bolts as its members
have ([`bent_holds`](#a-bent-plates-flat-held-by-as-many-bolts-as-its-members-have-the-ends-left-on-an-inner-face-counted)),
the plate's thickness by the practice and the checks, refused with its
reason where it does not fit. A file is written at version 36 only where
a plate's bolts name an angle.

**NOT ON THE SAFE SIDE, said in the run's notes for each such plate**,
as for every plate on a built-up member's angle
([decision 31](#a-plate-on-a-built-up-members-angle-held-by-its-own-bolts-decision-31-first-part)):
the plate's force enters **one angle** of the built-up member. *What is
left out*: the stitch bolts and packing that pass this force on to the
member's other angles are not checked. *Why it can be unsafe*: where
they are few or far from the joint, the one angle carries the plate's
force alone that far. *What makes it safe*: stitch bolts or a packing
plate at the joint designed for that force, or the member passing its
check as that one angle alone. Conservative in the checks that are made:
the bearing under the holding bolts is taken on the one leg they pass
through.

**Measured** on the eight private towers (6 852 joints, one-case load
tables) against the step before: joints whole 4 077 → 4 087 (10 gained, none lost); 14 joints better and 8 worse; joints written 5 831 → 5 843; ends laid out 14 323 → 14 347; plates 5 990 → 6 043 (bent 749 → 780, with bolts of their own 5 304 → 5 326); clashes left after writing 282 at 116 joints → 292 at 118; the run's processor time 4 730 → 5 171 s (both runs beside other work on the machine), timed again on a quiet machine (2026-12-05: both runs in one sitting, tower by tower side by side, nothing else running): 3 972 → 3 960 s of processor time on the eight towers (0.3 % less; each tower within ±5 %, the scatter between two runs) — no time added, the rule stays on.
31 plates' bolts name an angle (three of the eight towers are written
at version 36). Of the 117 ends left on the inner face of a built-up
member's flange before, 22 are laid out (21 of them on a bent plate);
of the 36 lying flat, 20 are on a bent plate and 16 still left — at 12 the flat on the other
leg would run into another part of the joint. The other 81 lie a few
degrees off the flange and go the way of an end off its flange (a turn,
a welded plate in its own plane), which the bent plate does not
follow; 2 of them are laid out.

### Question 44's second and third forms: traced (2026-12-05)

(Traced only; the second form is built since, [below](#a-built-up-end-astride-a-gusset-on-a-flanges-face-question-44-second-form).) The second form puts the gusset on the
face of a flange parallel to a built-up end's gap, held by bolts of its
own through that flange, the end moved sideways onto it; the third
joins built-up ends where nothing runs through the joint. Counted on
the eight private towers as laid out today: **199 joints** are not
whole only because of built-up ends left "no single angle" (417 ends).
At **every one of them a member runs on** through the joint — a single
angle at 140 (a leg), a built-up member at 59 — so the third form as
decided, a plate joining built-up ends where nothing runs through,
reaches none of them: their gusset must be held by what runs on, which
is the second form. By what the ends bolt onto: a built-up member ending
there 178 ends, a built-up member running on 109 (beside its gap, not in
it: the first form does not take them), a single angle running on 130.

What stands in the way of the second form is geometric. A built-up end
astride a gusset that lies on a flange's face has its **inner angle in
the flange's own plane**: the angle on the gusset's far face lies where
the flange is. Unlike the first form — where the gusset lies in a gap
and the end's two angles lie in the planes of the host's two angles,
each kept clear of it the same way — the end must here stop short of
the flange's edge (its inner angle clear of the flange and the member's
other leg), and the gusset must reach past that edge from its holding
bolts on the flange to the end's bolts. The plan has no such end yet (an
end on a plate on a flange is seated on the plate's far face and may lie
over the flange), nor the joint details (an end astride is drawn in a
gap), nor a check of the inner angle against the flange beyond the
clash check after writing. The file needs no new field: the gusset is
`on` the flange's member with `[plate.leg_bolts]` (and, on a built-up
member's angle, the `angle` of version 36), the end `onto` the gusset.

### A built-up end astride a gusset on a flange's face (question 44, second form)

(Built 2026-12-05, in active development, not approved yet.
**Decision (2026-12-04):** *"Go ahead with recommendations but keep in
mind the speed of the calculations"* — question 44 as recommended, (b) in
the order given: after the gusset between a built-up member's angles, the
ends with a flange parallel, the gusset on that flange's face, held as
review point 7 asks. `LayoutSettings::astride_face`, on;
`ohl-structure-layout run --no-astride-face` gives the run of before. No
file format change: the gusset is `on` the flange's member with
`[plate.leg_bolts]` (on a built-up member's angle, with the `angle` of
version 36), the end `onto` the gusset, as for any plate.)

**The end it is for.** A member of two angles back to back ending at the
joint whose backs lie parallel to a flange of what it bolts onto — a
single angle, or an angle of a built-up member — and in no gap of a
built-up member (that is the first form). Astride a gusset, one of its
angles lies on the gusset's far face and the other on its near face:
**in the flange's own plane**. So the gusset lies on the flange's outer
face, held there by bolts of its own through the flange, and reaches past
the flange's **toe**; the end is pulled back along its axis until both
edges of its leg — its outstanding leg stands at one of them — lie past
the toe by half the gap (`cut_need_lap`, the toe rule). Its bolts then
pass through its two angles and the gusset beyond the flange: two shear
planes, the grip through angle, gusset and angle, the end's two angles
drawn as far apart as the gusset is thick (the first form's
`astride::as_written`, said with the proposal to give the section its
real gap).

**Where it is not tried, said in the end's row** (*"no single angle …;
astride a plate on M's flange: …"*):

- the end does not leave the joint over the toe at least as steeply as a
  lapped end (`LAP_SLOPE_MIN`, about 15°): its other angle would have to
  lie where the flange or the member's other leg is;
- the angle the plan reads (`astride::single_view`: the one whose legs run
  along the section's own axes) lies on the flange's **inner** face: no
  plate is laid out there (as for every end on an inner face);
- its backs lie off the flange by more than the flatness, a splice's cover
  lies on that face, or what places the end is given by hand.

What the plan does not see of the other angle — another part of the joint
behind the flange's face past its toe (an end on the flange's inner face
running past the toe, a plate there) — the clash check after writing
does: such a joint is written with the clash left and is not counted
whole ([decision 10](#honest-counts-step-1)).

**Measured** on the eight private towers (6 852 joints, one-case load tables) against the step before: joints whole 4 087 → 4 095 (8 gained, none lost); 83 joints better and 2 worse; joints written 5 843 → 5 898; ends laid out 14 347 → 14 438; plates 6 043 → 6 111 (with bolts of their own 5 313 → 5 387); clashes left after writing 292 at 118 joints → 338 at 150 — the 32 joints more are joints now written with every end laid out where two other parts of the joint, which the run does not lay out, run 4 to 7 mm into each other (not counted whole, as before when they were not written); the run's processor time 3 596 → 3 635 s (1 % more, the two runs side by side tower by tower: within the scatter). 206 built-up ends are planned astride a plate on a flange's face (130 at joints written). Of the built-up ends still left, the form was not tried at 318 because the angle the plan reads lies on the flange's inner face, at 270 because the backs lie off the flange, at 124 because the end does not leave over the toe, at 24 because a splice's cover lies there; at most of the rest nothing it could bolt onto has a flange parallel to its backs (counted over the rows of every plan of the run). Off (`--no-astride-face`), the run writes the files of before byte for byte.

### The plate buckling rows that seemed not to change with the thickness (question 39)

(Traced 2026-12-05; no check changed.) After a run, the plates' step by
the checks
([decision 23](#a-plates-thickness-by-the-checks-where-load-cases-exist-decision-23)) lists the
plates still failing as written, and for some says *"its rows do not
change with its thickness"*. On the eight private towers as laid out
today the step lists 84 plates, 67 of them with these words. Each of
the 67 was set to 20 mm, the thickest listed, in a copy of its tower's
file, and the joint checks run on both: as written every one fails its
plate buckling row (a strut of the Whitmore width with the members' end
moments); at 20 mm **none is governed by plate buckling any more**. The
member rows of those plates are then governed by the end distance in
the plate at 34 (32 failing), by the net section of the plate at 30
(22 passing, 8 failing) and by a bolt at 3 (passing).

Why the words are wrong: each row of the joint checks reaches the step
with its **governing check only** — at 20 mm the end distance or the
net section, no plate buckling entry. The step reads a row without a
plate buckling entry as *not weighed at that thickness*, keeps the
plate's first stand as its last, and the two being equal it writes that
the rows do not change. The plate buckling row does change: it passes.
What fails at 20 mm is mostly the end distance: ASCE 10-97 4.5.1, Eq.
4.5-3, asks *e* ≥ *t* + *d*/2 in the connected part for punched holes,
and the bolts in the copied file stand where the plate's layout at its
own thickness put them (25 mm from the end, 28 mm asked at 20 mm). The
candidate is weighed with the thicker plate's thickness only, not laid
out again with it.

**Open — Recommended** (under question 39 of the roadmap): the step
weighs a thicker candidate by its plate buckling and bend entries
whatever governs the row — the rows reaching it would have to carry
every check, not only the governing one (whether the joint checks' own
answer has them is to be read first; if the plugins' answer gives the
governing check only, that is an additive interface question) — and
says where a thicker plate then fails another rule; until then the words
are corrected to say that at the thicker thicknesses another check
governs. Then, as decided, a flat plate no listed thickness makes pass
is left for a hand detail.

**Built 2026-12-05 — the decided part** (in active development, not
approved yet; no check changed). **Decision (2026-12-04):** *"Go ahead
with recommendations but keep in mind the speed of the calculations"* —
question 39 as recommended: the row traced first, then a flat plate no
listed thickness makes pass left for a hand detail.

- **The words.** Where a thicker listed thickness than the last one
  weighed gives rows with no plate buckling entry, the step keeps the
  check governing them there (the worst row of the plate, its clause)
  and says so: *"… at 20 mm plate buckling no longer governs its rows —
  end distance in the plate 25 mm, ≥ 28 mm (ASCE 10-97 4.5.1) does,
  112 %, failing (a thickness is weighed by its plate buckling row
  only; question 39)"*. "Its rows do not change with its thickness" is
  said only where they really do not. The thickness is still weighed by
  the plate buckling row only (the open recommendation above).
- **The hand detail** (`plate_by_checks`, `FLAT_BY_CHECKS`): a **flat**
  plate whose plate buckling row is weighed at the thickest listed
  thickness and still fails there — no thicker plate passes — is not
  kept: the ends on it are left for a hand detail, *"no listed plate
  thickness makes its plate buckling row pass: 250 % at 6 mm, 130 % at
  the thickest listed, 20 mm (decision 23, question 39; lay it out by
  hand)"*, and their joints are laid out again without them, as a bent
  plate's bend has been ([decision 23](#a-plates-thickness-by-the-checks-where-load-cases-exist-decision-23)).
  A plate whose rows carry no plate buckling entry at the thickest
  thickness is not known to fail there and stays, said as above. The
  planner gets the ends through `PlanCtx::by_hand` (a field of the
  plan's key), planned as members the run's rounds leave.

**Measured** on the eight private towers (one-case load tables) against
the step before: joints whole 4 095 → 4 093 (none gained, 2 lost); no joint better and 30 worse — at every one of the 30 an end is left for a hand detail by this rule; joints written 5 898 → 5 876; ends laid out 14 438 → 14 361; plates 6 111 → 6 080; clashes left after writing 338 at 150 joints → 335 at 145; 106 ends left for a hand detail by the rule; plates still failing as written 207 → 171; the run's processor time 3 982 → 4 002 s (0.5 % more, the two runs side by side tower by tower: within the scatter); of the plates still failing that the notes list (at most 12 a tower; 84 listed), none says any more that its rows do not change: at 20 mm the end distance in the plate governs 47 (ASCE 10-97 4.5.1, Eq. 4.5-3), the plate's net section 37; 28 of them pass there, 56 fail.

### A part's pieces turned together: the joints lost, traced (question 56)

(Traced 2026-12-05; `one_part_together` stays off.) With the rule on
(the run of 2026-12-05 against the defaults), 19 joints whole without
it are not whole. At 17 a piece of a part turned together ends or runs
through (10 turned by an angle, 7 half a turn), at 2 none. Joint by
joint:

- at **11** fewer member ends are laid out. At 9 of them an end that the
  run without the rule had laid on a **plate bent by a few degrees** is
  left: the part's turn makes it lie 5° to 6° off the part's flange,
  beyond what a plate bent by a few degrees takes, and no turn of its own
  lays it flat at both its ends. Without the rule the end had been
  brought to the bent plate by the run's weighing of the members' own
  turns, made after the first plan — so the test's floor, the first plan
  made without the parts' turns, had fewer ends at those joints than the
  run without the rule writes, and the turn passed the test;
- at **8** as many ends are laid out, but **clashes are left after
  writing** (1 to 4 at each): the test counts ends only, not clashes.

What making it right and faster would take: the floor taken from what
the run **without the parts' turns writes** at each joint — its ends
laid out *and* its clashes left —, the parts' turns weighed as a last
round after that run, and a turn taken back where a joint of its pieces
is then written worse, the joints touched planned again only (the run's
kept plans serve the others). The rule's time today (+20 %) is the
turns weighed in every round; one last round on the parts' joints is
expected to cost a fraction of that — to be measured.
**Open — Recommended** (under question 56 of the roadmap): build that
order, measure it, and turn the rule on only if it then loses no whole
joint and adds less than a tenth to the run's time.
**Decision (2026-12-05):** "Ok with recommendations". Built and measured
2026-12-05 ([the last round](#a-parts-pieces-turned-together-as-a-last-round-question-56)):
no whole joint lost, but half as much run time again — the rule stays
off.

### A built-up end astride a gusset: the member's own shear planes (question 55)

**Decision (2026-12-05):** "Ok with recommendations" — the core takes a
gusset a built-up end is astride as filling the end's gap. Built
2026-12-05, in active development, not approved yet; a **core change**
(`ohl_structures_fe::member_ends::fills_gap`, read by
`member_ends::worked_planes`).

The joint details read every end of two angles back to back bolted by
one leg onto a plate as **astride** it — one angle on each face, the
two angles at the joint as far apart as the plate is thick, whatever
the section's gap (`astride::as_written`; the gusset at the practice's
thickness, question 44) — and their checks count the end's bolts in two
shear planes: angle, plate, angle. The core's member ends counted two
only where the plate *filled* the section's gap (no more than the gap,
at most 2 mm less); a gusset thicker than the gap gave one plane worked
out, not proved, so the member's design data counted. Now
`fills_gap` takes a plate **no more than 2 mm thinner than the gap, or
thicker**: two planes worked out and proved (`proved_planes`), over the
member's design data (the difference said in the end's notes, as for
every proved plane). The words say which: *"its two angles astride
plate G1 (12 mm, thicker than their 10 mm gap: at the joint the angles
are as far apart as the plate): an angle on each face of the plate:
angle, plate, angle"*.

- **What reads it:** the member's own check where the joint details are
  taken (`joint_details = true` at level 4: the end's bolt shear,
  count × planes × the capacity per plane), the member's capacity shown
  in Joint details (`member_view::member_capacity_in`), the bolt tools'
  force basis without a plugin (`bolt_shear_per_bolt`) and the plugins'
  `end_bolts` (they take the planes sent, `planes` and `planes-why`; no
  plugin rule or interface changed). The joint checks counted two
  already (their own rule for an end astride); nothing changes there.
- **Not changed:** a plate thinner than the gap by more than 2 mm stays
  one plane — packings would be needed (SIA 263 7.4.1.2), which are
  not counted; an end bolted by both legs, or onto a member, one plane
  as before. This narrows the recommendation's "whatever the section's
  gap" on the safe side: the joint details draw no packing there.
- **On the safe side:** the two planes are the plies the joint details
  draw (the gusset between the angles at the joint, the bolt through
  angle, gusset, angle). The section's properties and the analysis keep
  the section's narrower gap (a smaller second moment about the axis
  along the backs than the gusset's spacing would give: conservative for
  the member's buckling), and the proposal to give the section its real
  gap is still said at each such member (question 44).
- **Hand check** (test `a_built_up_end_astride_a_gusset_thicker_than_its_gap_has_two_planes`):
  a bracing of two angles 60 × 60 × 6 back to back, 10 mm apart, one
  plane and two bolts of 60 kN per plane in its design data, bolted by
  one leg onto a 12 mm gusset — plies 6 + 12 + 6 mm, two planes, one
  bolt's shear 2 × 60 kN = 120 kN (before: the data's one plane,
  60 kN); onto a 6 mm gusset in the same gap (4 mm thinner) one plane,
  60 kN.

**Measured** on the eight private towers as written with the defaults
(4 093 joints whole): 177 ends of two angles back to back are bolted
onto a plate thicker than their section's gap, at 140 joints (none onto
a plate filling the gap, none onto a thinner one); their member's design
data give two planes at 173 of them already and one at 4. The structure
checks of the eight towers as laid out (ASCE 10-97 and SIA 263, the
one-case load tables) give **the same rows**, 8 of 8 files byte for byte
for each code: the members are checked in the simple form there (level
3: the connections are not taken), and the joint checks counted two
planes already. The layout's written files are **the same byte for
byte** (24 of 24, the run with the change side by side with the run
without it, tower by tower): nothing in the plan reads the member ends'
planes. Time: the layout run's processor time 3 218 → 3 221 s (0.1 %,
within the scatter), the structure checks 15.9 → 15.7 s. Where the rows
will change is a tower at level 4: there, of the 177 ends, the 4 whose
design data give one plane get two (their bolt shear doubled, the
member's tension and compression rows by bolt shear at that end lower),
the 173 others keep the two of their data, now proved by the plies.

### A part's pieces turned together as a last round (question 56)

**Decision (2026-12-05):** "Ok with recommendations" — the part turn
made right, off by default. Built 2026-12-05, in active development,
not approved yet; `LayoutSettings::one_part_together` stays **off by
default** (`ohl-structure-layout run --one-part-together` turns it on).

The rule of question 51 weighed the parts' turns inside the run and took
a turn back against the first plan made without them — a floor too low
(the members' own turns, weighed after it, bring more ends to those
joints) that counted ends only (traced above). With the rule on, the
run is now made in this order (`layout_run::parts_last_round`):

1. the run **without the parts' turns**, all of it (the turns weighed,
   the plates' thickness by the checks, the second plates, the honest
   count); what it writes at each joint is the **floor**: the ends laid
   out (none where not written), the clashes left, whole or not
   (`part_floor_of`);
2. the parts of several pieces in the file it wrote (given one part, or
   joined so by the run) that a turn of the whole part may help, by the
   words the run's own turns answer: a piece said to lie off what it
   bolts onto and *"not turned alone"*, or left at a joint for what half
   a turn may clear (on a flange's inner face, its outstanding leg
   towards the flange, or — with the clash-aware plan — a plate running
   into a part: `half_turn_asked`, the same test the run's half turns
   use); **only the joints of their pieces are planned again**, as a
   run asked for those joints with the parts' turns on — the rest of the
   file as the first run wrote it (a member with an end laid out at a
   joint not asked is never turned, as in any run asked for some joints;
   the plans repeated from the first run are kept, `crate::memo`);
3. a joint written **below its floor** — fewer ends, more clashes left,
   or no longer whole — takes back the turn of every part turned with a
   piece there (`LayoutSettings::parts_not_turned`), and the round is
   made again on the joints of the parts it turned, less those taken
   back (a part the round did not turn would not be turned on the same
   file again); where no turned part has a piece at such a joint (the
   joints planned again otherwise), again on the turned parts' joints
   only; at most three rounds
   (`PART_ROUNDS`), else the run without the parts' turns as it is,
   the parts taken back said;
4. a round with no joint below the floor is kept: its joints in place of
   the first run's, its notes on the parts added, and one note saying how
   many parts were turned and joints planned again.

No joint is written worse than without the rule by those three counts
(a joint may have as many ends on more plates: the floor does not count
plates). Tested on the invented crossing of question 51: the part is
turned in the last round, no joint below the run without the rule, and
a part given as taken back is not turned (the file of the run without
the rule).

**Measured first** with every part that had a piece left for a hand
detail as a candidate, and every candidate not taken back tried again
in the next round — on the eight private towers, the defaults against
the rule on, side by side tower by tower (the same binary; with the
rule off the files are the same byte for byte as without this step):
joints whole 4 093 → 4 109 (16 gained, **none lost**); 76 joints better
and 15 worse (each with as many ends on more plates — no joint below
the floor); joints written 5 876 → 5 892; ends laid out 14 361 →
14 438; plates 6 080 → 6 120 (bent 775 → 769, with bolts of their own
5 374 → 5 416); clashes left after writing 335 at 145 joints, the same.
On six towers a round was kept (74 parts turned, 188 joints planned
again), on one the rounds ended with joints below the floor (4 parts
taken back, the run without the turns kept), on one no part had a piece
left. The run's processor time 3 253 → 6 700 s (**106 % more**). Read
with a diagnostic run on two towers: the first round planned 521 and
580 joints again (the joints of 200 and 227 candidate parts — about half
of each tower) and turned 8 and 14 parts, taking 202 s and 181 s, nearly
as long as the run without the turns (233 s and 224 s); a round on the
turned parts' joints alone (21 and 26 joints) took 5 s and 6 s. Hence
the narrower candidates and the narrower later rounds above.
**Measured again** with the candidates and the later rounds as above
(the same eight towers, the defaults against the rule on, side by side
tower by tower in one sitting, the same binary; with the rule off the
files are the same byte for byte as without this step): joints whole
4 093 → 4 114 (21 gained, **none lost**); 82 joints better and 20
worse (each with as many ends on more plates — no joint below the
floor); joints written 5 876 → 5 895; ends laid out 14 361 → 14 451;
plates 6 080 → 6 139 (bent 775 → 774, with bolts of their own 5 374 →
5 430); clashes left after writing 335 at 145 joints, the same. On
seven towers a round was kept (76 parts turned together, 191 joints
planned again; no part taken back), on one the round turned no part
(the run without the turns kept). The run's processor time 3 336 →
4 988 s (**50 % more**; 29 % to 80 % by tower — the first round, on
the joints of every candidate part, is still most of it).

**Result: off by default.** No whole joint is lost, but the time rises
by half, far above the tenth a new rule may add — so
`one_part_together` stays off, measured and said. Open question 62 of
the roadmap asks for the next step: only the parts a turn would
actually change planned again.

### The parts' turns found first (question 62)

**Decision (2026-12-06):** "go ahead" — each candidate part's turn
worked out first without planning, only the joints of the parts it
would turn planned again; on only with no whole joint lost and under
about a tenth more time, else kept off as a setting. Built 2026-12-06,
in active development, not approved yet;
`LayoutSettings::parts_turn_first`, **off by default**
(`ohl-structure-layout run --one-part-together --parts-turn-first`
turns it on with the parts' turns; alone it does nothing).

With the setting on, the last round of the item above is preceded by
one step (`layout_run::parts_found`): on the file the run without the
parts' turns wrote, at the joints of every candidate part, the run's
own choice of the turns is made with the parts' turns on — as far as
the half turns and quarter turns, and stopped there: nothing is
written, no clash round is made and none of the run's later steps
(the turns weighed over whole layouts, the plates' thickness by the
checks, the second plates). What it finds:

- a part's **one roll** that lays its pieces' ends flat — from the
  pieces' ends in detail, as the run's own turn does it; **no plan is
  made** for it;
- a part's turn refused where a joint of its pieces is planned with
  fewer ends than without it, and a part's **half turn** kept where more
  of its pieces' ends are planned laid out — these two **cannot be found
  without plans** (the roadmap's question said so), and are weighed on
  the plans of the candidates' joints only, once each.

The round then lays out again only the joints of the parts so found (a
part not found is not turned by the round either), and decides again,
on its own plans and against the floor, which of them it keeps — the
rest of the rule as in the item above. One note says how many of the
candidate parts were found.

**Measured** on the eight private towers (6 852 joints, one-case load
tables), the defaults against the parts' turns with the setting on,
side by side tower by tower in one sitting, nothing else running (the
same binary; with the setting off the files are the same byte for byte
as before, the defaults' 24 files and those with `one_part_together`
alone): joints whole 4 093 → 4 114 (21 gained, **none lost**) — the
same joints whole as the round over every candidate part; 93 joints
better and 28 worse (each with as many ends on more plates); joints
written 5 876 → 5 898; ends laid out 14 361 → 14 460; plates 6 080 →
6 145 (bent 775 → 790, with bolts of their own 5 374 → 5 420); clashes
left after writing 335 at 145 joints, the same. Of 1 003 candidate
parts 236 were found (0 to 47 a tower), and the rounds kept turned 78.
The run's processor time 2 517 → 3 022 s (**20 % more**; 5 % to 32 %
by tower), the clock time 1 476 → 1 740 s (18 % more) — against 50 %
more with the round over every candidate part.

**Result: off by default.** No whole joint is lost and the time added
is less than half of what it was, but still twice the tenth a new rule
may add — so `parts_turn_first` stays **off** as a setting, and so does
`one_part_together`; together they are a last look at a tower (about a
fifth more time).

### A plate bent by an end's few degrees on a built-up member's angle (question 60)

**Decision (2026-12-05):** "Ok with recommendations, speed part after
part 30" — built behind its own setting, off by default, and measured;
turned on only with no whole joint lost and within the speed rule. Built
2026-12-07, in active development, not approved yet;
`LayoutSettings::tilted_built_up_holds`, **on** after the measurement;
`ohl-structure-layout run --no-tilted-built-up-holds` gives the run of
before.

**Counted first.** 186 ends of the eight private towers (at 125 joints)
were left with the words that the plate bent by as much as the end lies
off its flange "would lie on X, which is built up". Every one of the
members X is a built-up member of angles (159 two angles back to back,
27 four in a star) whose angles the joint details know, and the run
plans plates on such an angle (J6, decision 31). Of the three conditions
behind those words, the angles unknown held at none; the words come from
plans made without the plates on a built-up member's angles — J6's own
comparison, where the plan with them lays out no more, and the run's
guard, which plans a joint as before L1 (both seen at 91 of the ends; at
the others the plan was a joint kind's, mapped). Planned with the plates
on the angle, those ends were left mostly because the plate they would
go onto would be held by nothing: its flat on the angle carries no end
lying flat on it, only the plate bent from it by the end's few degrees,
and the holding bolts through an angle of a built-up member were given
only where an end lies flat on the plate (the joint details read the
angle from that end).

**The rule.** Such a flat — on the outer face of an angle of a built-up
member, carrying only plates bent from it (or welded to it) — gets bolts
of its own through the angle its first end faces, as the joint details
seat that end, named in the file (`[plate.leg_bolts]` `angle`, structure
file version 36, as question 50 (a)'s plate); the bolts are placed and
checked as every plate's holding bolts on a built-up member's angle
(decision 31), with its note: NOT ON THE SAFE SIDE — the stitch bolts and
packing that pass the plate's force on to the member's other angles are
not checked (left out: their shear between the angles next to the joint;
it can be unsafe where they are few or far from the joint — the one angle
then carries the plate's force alone that far; safe where stitch bolts or
a packing plate at the joint are designed for that force, or the member
passes its check as that one angle alone).

**Measured** on the eight private towers (6 852 joints, one-case load
tables) against the defaults, the two runs side by side tower by tower
(the defaults' 24 files the same byte for byte as before): joints whole
4 093 → 4 122 (**29 gained, none lost**); 134 joints better and 8 worse;
joints written 5 876 → 5 972; ends laid out 14 361 → 14 524; plates
6 080 → 6 377 (bent 775 → 846, with bolts of their own 5 374 → 5 500);
clashes left after writing 335 at 145 joints → 351 at 153; the ends left
with the words above 186 → 71 (at 52 joints); the run's processor time
2 582 → 2 650 s (2.6 % more; the same program on both sides of such a
pair differs by 0.2 % in all). The structure checks of the towers as laid
out (ASCE 10-97) run on the new files.

**Result: on by default** — no whole joint lost, within the tenth.

### An end whose leg's back faces away from the face it is planned on (question 58)

**Decision (2026-12-05):** "Ok with recommendations, speed part after
part 30" — built behind its own setting, off by default, and measured;
turned on only with no whole joint lost and within the speed rule. Built
2026-12-08, in active development, not approved yet;
`LayoutSettings::back_to_inner_face`, **off** after this measurement,
**on by default** since question 65 (next section);
`ohl-structure-layout run --no-back-to-inner-face` turns it off.

**Counted first.** On the eight private towers with the defaults, 745
ends at 589 joints are refused with the words that their outstanding leg
points towards the flange (it would stand on the plate) and lie at most
20° off the flange, their line more than 2° out of the face towards the
outer side, leaving the joint over the toe: the end lies on the right
flange but the wrong way round, its back away from the flange's outer
face.

**The rule.** Where both flanges of what such an end bolts onto refuse
it, it is tried on the same flange's **inner** face, where its back faces
the flange — at most 20° off (`BACK_INNER_MAX`), its line more than the
flat limit out of the face towards the outer side and leaving over the
toe (so that it stays clear of the angle's other leg), and not across a
built-up member's gap. On that face it then follows the rules of every
end there: bolted flat within the pull-in, or on a plate bent by its few
degrees. Within one plan the seat is kept only where the plan lays out
more of the joint's ends, or as many on fewer plates, than without it; on
a tie the plan without.

The end's line then lies across the flange from where the outer face
would put it. The notes say so for every such end: NOT ON THE SAFE SIDE —
*left out:* that framing eccentricity, in the analysis (the member's line
as the model has it) and in the codes' rules for angles bolted by one
leg where they do not cover an end on a plate out of the flange's plane;
*why it can be unsafe:* the bending it adds to the end and to the member
it bolts onto is not checked; *what makes it safe:* the joint checked
with its eccentricities (calculation level 4, the joint details on) or
the end laid out by hand.

**Measured** on the eight private towers (6 852 joints, one-case load
tables) against the defaults, the two runs side by side tower by tower
(the defaults' 24 files the same byte for byte as before):

| | defaults | with the inner face |
|---|---|---|
| joints whole | 4 122 | 4 123 (13 gained, **12 lost**) |
| joints better / worse | | 57 / 22 |
| joints written | 5 972 | 5 977 |
| ends laid out | 14 524 | 14 604 |
| plates (bent; with bolts of their own) | 6 377 (846; 5 500) | 6 455 (888; 5 536) |
| clashes left after writing | 351 at 153 joints | 351 at 153 joints |
| processor time | 2 658 s | 2 623 s (1.3 % less) |

The 12 joints lost are one joint of an arm, its mirror images and the
same joint on two more towers: an end the defaults lay out on a bent
plate is seated on the inner face and then left, the plate bent from
there passing too close to another end's bolts. Traced since (question 65, next section): the plan already left it. Without
the comparison within the plan (the inner face tried only after both
flanges): 13 gained, 14 lost; with the inner face tried before the other
flange: 13 gained, 14 lost as well, 61 joints better and 27 worse. The
structure checks of the towers as laid out (ASCE 10-97) run on the new
files with no error.

**Result: off by default** — a whole joint is lost (open question 65: a
run guard for the seat). **On by default since 2026-12-08:** see the next
section.

### The seat on the inner face traced, and its guard (question 65)

**Decision (2026-12-08):** "go ahead with recommendations" — first
traced whether the plan already leaves the end or only the written
joint; then a run guard for the seat as question 64's; the seat measured
again with it and turned on by default only if then no whole joint is
lost against the defaults and the time stays within a tenth. Built
2026-12-08, in active development, not approved yet;
`LayoutSettings::back_in_weighed`, **on**;
`LayoutSettings::back_to_inner_face` **on by default** now
(`ohl-structure-layout run --no-back-to-inner-face` gives the run before,
`--back-in-unweighed` weighs the seat in the plan only).

**Traced** on one of the lost joints with a diagnostic run (every plan
the joint was given, with and without the seat): the plan already left
the end, not only the written joint. Question 58's comparison within the
plan chose the plan without the seat (a tie: as many ends on as many
plates), but two steps after it planned the joint again with the seat on
— the comparison of the plates in their members' own planes farther out
than a plate's thickness (L20 item 2), which takes the plan without them
on a tie, and the faces forced onto a plate where an end is left — and
so brought the seat back: the end was seated on the inner face, the plate
bent from there passed too close to another end's bolts, and the end was
left, while the plan without the seat lays it out on a bent plate on the
other face (after the faces forced onto a plate). Now, where the plan
without the seat is kept, every step after the comparison plans without
it too.

**The guard.** A joint whose plan seats an end on the inner face is also
planned without the seat (`PlanCtx::no_back_in`). Written with the seat
and laid out with fewer ends after the checks after writing than that
plan lays out, or as many on more plates, it is planned again without
the seat; should it then lay out less than with it, it is planned with it
again and kept so (never a third try) — as the run's guards weigh the
plates between a built-up member's angles, the lap first, decision 31's
holding bolts and question 64's growth. It is the last of the run's
guards in a pass.

**Measured** on the eight private towers (6 852 joints, one-case load
tables), three runs side by side tower by tower in one sitting (the
defaults' 24 files the same byte for byte as before):

| run | joints whole | gained / lost against the defaults | better / worse | written | ends laid out | plates (bent, with bolts of their own) | clashes left after writing | processor time |
|---|---|---|---|---|---|---|---|---|
| the defaults (seat off) | 4 122 | — | — | 5 972 | 14 524 | 6 377 (846, 5 500) | 351 at 153 joints | 2 632 s |
| the seat, the plan's steps fixed, no guard | 4 135 | 13 / 0 | 49 / 6 | 5 981 | 14 604 | 6 487 (904, 5 552) | 351 at 153 joints | 2 581 s (2.0 % less) |
| the seat with the guard | 4 135 | 13 / 0 | 53 / 6 | 5 981 | 14 604 | 6 483 (900, 5 552) | 351 at 153 joints | 2 614 s (0.7 % less) |

With the guard, 99 ends are seated on an inner face at 79 joints (75 of
them on a plate bent by their few degrees, 24 left for a hand detail
where the plan with the seat still lays out more of the joint's other
ends); the joint family lost before is whole again. Against the run
without the guard it makes no joint whole more and 4 joints better (none
worse). The structure checks of the towers as laid out with the guard
(ASCE 10-97) run on the new files with no error.

**Result: on by default** — no whole joint lost, the time within the
tenth. Each seated end keeps its NOT ON THE SAFE SIDE note (above).

### The bent plate's far flat turned into the end's own plane (question 59, first form)

**Decision (2026-12-05):** "Ok with recommendations, speed part after
part 30" — built behind its own setting, off by default, and measured;
turned on only with no whole joint lost and within the speed rule. Built
2026-12-08, in active development, not approved yet;
`LayoutSettings::tilted_over_heel`, **off** when built — **on by default
since 2026-12-09** ([question 68](#the-turned-flat-on-by-default-question-68));
`ohl-structure-layout run --no-tilted-over-heel` gives the run before.

**The rule.** An end on a flange's inner face running towards the
angle's other leg goes onto a plate bent round that leg
([J2b](#measured-j2b-the-bent-plate-2026-11-19)) only where it lies flat.
With the setting, an end at most 10° off (`TURNED_OVER_MAX`) whose bolted
leg holds the direction of the member it bolts onto within 1°
(`TURNED_OVER_TWIST`) goes onto such a plate with its far flat in the
end's own plane: the flat made along the member it bolts onto (the 1°
twist at most left between the end's leg and the flat), through the
end's heel as drawn, the bend line where the two flats' middle planes
meet, the bend made by the right angle and the end's few degrees
(written in `[plate.bend]`'s `angle`, each flat its own outline: no file
format change). The end's lengths are read on the flange's plane as a
plate in its own plane's are; its pull-back past the bend is read there
too, with half the plate's thickness times the tangent of its few
degrees more (*on the safe side*: the distance in the flat's own plane
is at least the one read on the flange's plane less that). The holding
bolts on the other leg keep their distance from the bend wherever it
lies. Each such end is said NOT ON THE SAFE SIDE — *left out:* the twist
its leg keeps against the flat (at most 1°), pulled out by its bolts,
and the stress that locks into the end, its bolts and the plate; *why it
can be unsafe:* that stress adds to the end's own at its bolts; *what
makes it safe:* a twist within the flatness every end is bolted flat
with, else the end laid out by hand.

**Measured** on the eight private towers (6 852 joints, one-case load
tables) against the defaults (now with question 65), the two runs side by
side tower by tower (the defaults' 24 files the same byte for byte):

| | defaults | with the turned flat |
|---|---|---|
| joints whole | 4 135 | 4 129 (none gained, **6 lost**) |
| joints better / worse | | 34 / 49 |
| joints written | 5 981 | 5 968 |
| ends laid out | 14 604 | 14 547 |
| plates (bent; with bolts of their own) | 6 483 (900; 5 552) | 6 386 (866; 5 500) |
| clashes left after writing | 351 at 153 joints | 351 at 153 joints |
| processor time | 2 584 s | 2 454 s (5.0 % less) |

**No end is laid out on a turned flat.** Of the ends the setting takes,
60 are refused because their own plane as drawn passes above the corner
of the angle (the bend would lie outside it), 121 because the other
leg's face holds a plate already that the flat cannot be part of, and 45
for want of room for the holding bolts there; the others are refused as
before, now with the bent plate's words, so the run's turns that laid
some of them out before (decision 20) are most likely no longer asked
— the 6 joints lost (three joints, each with one mirror image, on two
towers). Traced since: not the words — the inner face took the end before
the other flange was tried
([below](#the-six-joints-lost-with-the-turned-flat-traced-question-66)).
The structure checks of the towers as laid out (ASCE 10-97) run on the
new files with no error.

**Result: off by default** (open question 66: the flat turned about the
plate's own bend line, the end moved square onto it as every end on a
bent plate is drawn).

### The six joints lost with the turned flat, traced (question 66)

**Decision (2026-12-08):** "go ahead with recommendations" — first the 6
joints lost with question 59's first form traced, then the far flat turned
about the bent plate's own bend line (below). Built 2026-12-08, in active
development, not approved yet.

**Traced.** The six joints are three joints, each with its mirror image,
on two towers; at every one an end a few degrees off leaves over the heel
on a flange's inner face, and the member it bolts onto is built up. Without
the setting that face refuses the end ("turn it, or lay it out by hand")
and the plan tries the end on the member's other flange, where it lies on
the outer face of the angle facing it: a plate bent by its few degrees
there, held by bolts of its own through that angle
([question 60](#a-plate-bent-by-an-ends-few-degrees-on-a-built-up-members-angle-question-60))
— the joint whole. With the setting the inner face took the end at once
(the bent plate with its far flat turned), so the other flange was no
longer tried; the turned flat then asked more pull-back than the longest
(304 and 383 mm against 300 mm), and the end was left. The run's turns
were still asked (the refusal says the end runs towards the angle's other
leg, and the pull-back's words are among those the run turns for): the
words were not the cause.

**Fixed:** the turned flat is tried **last** — only where neither flange
takes the end as it lies and the seat on the inner face (question 58) does
not either, on the flange it lies along first, then the other.

**Measured** on the eight private towers (6 852 joints, one-case load
tables) against the defaults, the two runs side by side tower by tower in
one sitting (the defaults' 24 files the same byte for byte as before):

| | defaults | with the turned flat, tried last |
|---|---|---|
| joints whole | 4 135 | 4 135 (none gained, none lost) |
| joints better / worse | | 30 / 6 |
| joints written | 5 981 | 5 986 |
| ends laid out | 14 604 | 14 620 |
| plates (bent; with bolts of their own) | 6 483 (900; 5 552) | 6 484 (900; 5 552) |
| clashes left after writing | 351 at 153 joints | 351 at 153 joints |
| processor time | 2 654 s | 2 570 s (3.2 % less) |

The six joints are whole again. Still **no end is laid out on a turned
flat** as question 59's first form draws it (its plane as drawn above the
angle's corner, a plate on the other leg's face, no room for the holding
bolts); the joints better and worse (not traced one by one) change where
an end the turned flat takes is then refused with the bent plate's words
instead of at once — the run's turns and rounds then go another way at
that joint and at the joints of the members they turn.

### The far flat turned about the bent plate's own bend line (question 66)

**Decision (2026-12-08):** "go ahead with recommendations" — built behind
question 59's setting, off by default, measured; on by default only if no
whole joint is lost and the time stays within a tenth. Built 2026-12-08,
in active development, not approved yet;
`LayoutSettings::tilted_over_heel`, **off** when built — **on by default
since 2026-12-09** ([question 68](#the-turned-flat-on-by-default-question-68));
`ohl-structure-layout run --no-tilted-over-heel` gives the run before.

**The rule.** The bent plate keeps J2b's bend line — where its two flats'
middle planes meet when bent at the right angle: half the plate beyond the
other leg's outer face, the flange's thickness less half the plate down
that leg — and its far flat is turned about it by the end's few degrees,
so that it lies parallel to the end's own plane (the end's bolted leg's
plane, the twist of at most 1° about the member it bolts onto taken out).
The end is **moved square onto the flat** from where it is drawn — along
the flat's normal, as the joint details draw every end on a plate standing
within about 10° of square to the flat one — so each of its points keeps
its distance along the flat from the bend line: *s* = (*Q* − *B*)·*w*, *Q*
the point as drawn, *B* the bend line, *w* across the flat away from the
other leg. Its pull-back is read in *s*: its leg's edges past where the
bend's inside radius meets the flat by half the gap, its bolts by their
edge distance, the bend running (*t*ₚ/2 + *r*)·tan(*φ*/2) from the bend
line across the flat (*φ* the bend's angle, 90° and the end's few degrees
either way; at the right angle *t*ₚ/2 + *r*, J2b's). The flat's outline
is drawn round the bolts as they lie on it (each end's and edge distance
read on the flange's plane and lifted onto the end's plane: never
shorter). The holding bolts on the other leg keep J2b's gauge, and more
where the bend asks it: their nut past where the bend's inside radius
meets the flat on the leg, and — the far flat turned towards the nut —
past that flat's face over the bolt's length beyond the plate. The flat
on the other leg may be a plate already laid out there with bolts of its
own: the bent plate's holding bolts (as many as the bolts of the ends on
both flats) take their place. Ends turned alike on one flange share one
flat. The turned flat is tried last (above).

Each such end is said **NOT ON THE SAFE SIDE**, in two parts — *left
out:* (1) the twist its leg keeps against the flat (at most 1°), pulled
out by its bolts, and the stress that locks into the end, its bolts and
the plate; (2) the move square onto the flat (said in millimetres): the
end's line lies that much across its own plane from where the analysis
has it, a framing eccentricity, in the analysis and in the codes' rules
for angles bolted by one leg; *why it can be unsafe:* the locked-in
stress adds to the end's own at its bolts, and the eccentricity's bending
in the end and in the member it bolts onto is not checked; *what makes it
safe:* a twist within the flatness every end is bolted flat with, and the
joint checked with its eccentricities (calculation level 4, the joint
details on), else the end laid out by hand. The bend's angle is written in
`[plate.bend]` and the far flat's outline as every flat's: no file format
change; the plate's drawing, bill of materials and checks read the bend
as written.

**Found on the way:** question 59's first form took the far flat's normal
from the other leg's outer face instead of the end's bolted leg (a name
used twice in the program): its flat was never turned by the end's
degrees, which is why its plane so often passed above the angle's corner.
Fixed here.

**Measured** on the eight private towers (6 852 joints, one-case load
tables) against the defaults, the two runs side by side tower by tower in
one sitting (the defaults' 24 files the same byte for byte as before):

| | defaults | with the turned flat |
|---|---|---|
| joints whole | 4 135 | 4 175 (45 gained, **5 lost**) |
| joints better / worse | | 187 / 25 |
| joints written | 5 981 | 6 082 |
| ends laid out | 14 604 | 14 817 |
| plates (bent; with bolts of their own) | 6 483 (900; 5 552) | 6 830 (1 093; 5 703) |
| clashes left after writing | 351 at 153 joints | 395 at 164 joints |
| processor time | 2 600 s | 2 691 s (3.5 % more) |

234 ends are laid out on a turned flat at 177 joints, 47 of them whole;
their few degrees 2 to 9°, the bend 88 to 99°; moved square onto the flat
by 1 mm (median), at most 12 mm for nine in ten, 57 mm at most. Every
joint gained has an end on a turned flat. The 44 more clashes left all
stand at 11 joints with such an end, not whole before either: two ends
moved square onto their flats run into each other (the plan reads the
ends where they are drawn, not moved). **The 5 joints lost** are
knock-ons of the run's turns: at three (one joint on three towers) the
run turns a member half a turn so that its other end lays out one more
end there on a turned flat (that joint still not whole), and at this
joint the member is then left; at two (a joint and its mirror image) a
member whose other end now lies on a turned flat runs 1 mm into a nut
here. The run weighs a turn by the ends it lays out, not by whole joints.
The structure checks of the towers as laid out (ASCE 10-97) run on the
new files with no error.

**Result: off by default** — 5 whole joints lost (open question 67: a run
guard for the turned flat, as for the seat on the inner face, and the
plan reading the ends moved square onto the flat).

### The run's guard for the turned flat, and the ends read where they are moved (question 67)

**Decision (2026-12-09):** "Unless it's very critical go ahead with
recommendations" — a run guard for the turned flat as questions 64's and
65's, the plan reading each end on a turned flat where it is moved to,
the move bounded (below), the run's turn weighing looked at, and the
turned flat measured again for the default. Built 2026-12-09, in active
development, not approved yet; `LayoutSettings::turned_weighed` and
`LayoutSettings::turned_solids`, both **on**, acting only with
`LayoutSettings::tilted_over_heel` (off by default when built — the
defaults' files the same byte for byte; on by default since
[question 68](#the-turned-flat-on-by-default-question-68)); `ohl-structure-layout run --turned-unweighed`
leaves the guard out, `--turned-read-drawn` reads the ends where they are
drawn.

**The 44 clashes of question 66, looked at again.** They were not two
ends moved square onto their flats running into each other. All 44 are
between members running through the 11 joints as one part where they
cross (two built-up diagonals at 8 of them, two single-angle redundants at
3): at
each joint an end was left before, and at a joint with an end left only
the clashes of the ends left are said (the clash check after writing,
"honest counts"); with every end laid out the joint's own clashes are said
— steel the layout does not move, there before. They are not counted
against the turned flat below.

**The guard.** A joint whose plan lays an end on a turned flat is also
planned without the turned flat (`PlanCtx::no_turned_over`). Written with
it and laid out with fewer ends after the checks after writing than that
plan lays out, or as many on more plates, it is planned again without it;
should it then lay out less than with it, it is planned with it again and
kept so (never a third try) — as the run's guards weigh question 64's
growth and question 65's seat. It is the last of the run's guards in a
pass; its flags go into the plans' memo key with the others.

**The ends read where they are moved.** The bent plates are made after
every plane of the joint is laid out; an end on a turned flat is moved
square onto it (by the distance between where it is drawn and the flat's
face). The plan now builds that end's steel there — its leg from its cut
to half its length, its outstanding leg at the heel's edge as high as it
is wide, each bolt's head and (with the exact plan) its nut and the shank
beyond it, boxes round the steel, *on the safe side* as the plan's other
solids — and keeps it clear of what the bent plate's flats keep clear of:
the joint's steel the plan does not move, the ends laid out on the joint's
other planes, the bent plates made before it and the ends on their turned
flats (which the bent plates after it then keep clear of too). Running
into something, the end is pulled back along itself a step at a time
(10 mm) up to the longest pull-back; still not clear, it is left with
words saying the move and what it runs into.

**Measured** on the eight private towers (6 852 joints, one-case load
tables), three runs side by side tower by tower in one sitting (the
defaults' 24 files the same byte for byte as before):

| run | joints whole | gained / lost against the defaults | better / worse | written | ends laid out | plates (with a bend; with bolts of their own, as written) | clashes left after writing | processor time |
|---|---|---|---|---|---|---|---|---|
| the defaults (turned flat off) | 4 135 | — | — | 5 981 | 14 604 | 6 483 (863; 5 541) | 351 at 153 joints | 2 463 s |
| the turned flat, its ends read where moved, no guard | 4 183 | 53 / 5 | 184 / 25 | 6 082 | 14 822 | 6 843 (1 064; 5 700) | 395 at 164 joints | 2 585 s (4.9 % more) |
| the turned flat, its ends read where moved, with the guard | 4 183 | 53 / 5 | 184 / 15 | 6 082 | 14 827 | 6 841 (1 053; 5 709) | 395 at 164 joints | 2 620 s (6.3 % more) |

(Question 66's run, the ends read where drawn and no guard, in another
sitting: 4 175, 45 gained and 5 lost, 187 better and 25 worse.) Reading
the ends where they are moved makes 8 joints whole more (four joints and
their mirror images, on two towers): an end there ran 1 to 3 mm into the
end on the turned flat after writing and the joint was left as it was;
the plan now pulls the end on the turned flat back until clear. The guard
makes 10 joints worse fewer (25 → 15) and no joint whole more. With both,
229 ends lie on a turned flat at 164 joints (moved 1 mm median, 10 mm for
nine in ten, 57 mm at most). The 44 clashes more stand at the 11 joints
said above. The structure checks of the towers as laid out (ASCE 10-97)
were not run again: no plate shape is new.

**Result:** the guard and the ends read where moved stay on (they act
only with the turned flat); the turned flat itself stays off for now —
the 5 whole joints question 66 lost are still lost, the same five: a
member's turn or roll at another joint (the knock-ons of question 66),
which a guard weighing one joint at a time does not reach (the move's
bound and the run's turns below).

### The move square onto the turned flat bounded (question 67)

An end on a turned flat is moved square onto it by the distance between
where it is drawn and the flat's face — a framing eccentricity the checks
leave out (said NOT ON THE SAFE SIDE in its note, question 66). The move
is now bounded: an end needing more than the bound is left, with words
saying the move and the bound ("it would be moved 12.4 mm square onto its
turned flat, more than the 10.0 mm an end may be moved …"). *On the safe
side*: the bound keeps the eccentricity left out of the checks small.
`LayoutSettings::turned_move_max`, **10 mm** — the program's bound, not a
standard's (none was given) — and `LayoutSettings::turned_move_by_plate`,
**off** (on: also at most the plate's thickness);
`ohl-structure-layout run --turned-move-max MM`, `--turned-move-by-plate`.

The decision asked for the smaller of 10 mm and the plate's thickness by
default, measured against 10 mm alone, and kept unless it measured worse
in whole joints. **Measured** on the eight private towers with the turned
flat on (and the guard and the ends read where moved), in the same
sitting as the table above:

| bound | joints whole | gained / lost against the defaults | better / worse | written | ends laid out | plates (with a bend) | ends on a turned flat (joints) | moved, median / nine in ten / most | ends left by the bound | processor time against the defaults |
|---|---|---|---|---|---|---|---|---|---|---|
| none (the table above) | 4 183 | 53 / 5 | 184 / 15 | 6 082 | 14 827 | 6 841 (1 053) | 229 (164) | 1 / 10 / 57 mm | — | 6.3 % more |
| the smaller of 10 mm and the plate's thickness | 4 176 | 43 / 2 | 133 / 15 | 6 066 | 14 769 | 6 761 (1 010) | 174 (119) | 1 / 5 / 8 mm | 102 | 2.5 % more |
| 10 mm alone | 4 186 | 53 / 2 | 166 / 12 | 6 082 | 14 812 | 6 819 (1 035) | 208 (143) | 1 / 9 / 10 mm | 67 | 3.3 % more |

**Result:** 10 mm alone is kept as the default — the smaller of 10 mm and
the plate's thickness measured 10 joints whole fewer (most plates under a
turned flat are 6 to 8 mm). The bound brings back three of the five joints
question 66 lost (the same joint on three towers: its member laid out
there as with the defaults again — with a larger move refused at its other
joint the run no longer gives the member another roll; not traced end to
end); 2 are still
lost (one joint and its mirror image on one tower, a member's small roll
change asked by a turned flat at its other joint — its nut then runs 1 mm
into a member there).

### The turned flat measured again for the default (question 67)

**The run's turn weighing.** The 2 joints still lost are one joint and
its mirror image on one tower: the run's turn stage changes a member's
roll by less than a degree so that its end at its other joint lies on a
turned flat; at the joint lost its nut then runs 1 mm into a member. The
run weighs such a turn by the ends laid out over the member's joints, and
by whole joints only after writing (L25's flange turns); the guard above
weighs one joint at a time and does not reach it. Not built in this part
(open question 68: such a turn weighed by whole joints first).

**`tilted_over_heel`** with the guard, the ends read where moved and the
move's bound (10 mm), against the defaults: 4 186 joints whole (53 gained,
**2 lost**), 166 joints better and 12 worse, processor time 3.3 % more.
A whole joint is lost: it stays **off** (question 63's rule: on by default
only with no whole joint lost and within a tenth of the time).

### A turn by a turned flat weighed by whole joints first (question 68)

*The decision of 2026-12-09; built, in active development (not approved
yet); `LayoutSettings::turned_whole_first`, **on**, acting only with
`tilted_over_heel` (when built the defaults' files the same byte for
byte; the turned flat is on by default since the measurement below);
`ohl-structure-layout run --turned-turns-by-ends` leaves it out.*

**What it is.** The run keeps a member's turn where an end of the member
is laid out with it at one of its joints, and weighs it by the ends laid
out — not by whole joints. With the turned flat on, a turn of less than a
degree can lay a member's end out on a turned flat at one joint while its
nut then runs 1 mm into a member at its other joint: one end more there,
one end fewer here, and a joint that was whole is not. The run now weighs
such turns by **whole joints first**:

1. When the run has written the tower, the turns it keeps for members
   with an end on a turned flat at one of their joints, and a joint of
   theirs not whole, are its candidates (each member once; the pieces of
   a part turned as a whole are not weighed alone).
2. The run is made again with all of them taken back (their rolls as
   before, their joints and those of the members meeting there planned
   and written again).
3. A member whose joints are then whole more often than with its turn
   keeps its roll as before, said in the run's notes ("not turned:
   weighed by whole joints first", with both counts). Where none is, the
   run as first written is kept as it is; else the run is made again with
   only those turns taken back.

"Whole" here is as the run knows it while it writes: written, with no end
left for a hand detail. The look at the joints as written (a plate that
nothing holds, a clash left) comes after the run and is not part of the
weighing; it is counted in the measures below. *On the safe side:* the
rule only takes turns back, so every end it changes goes back to the roll
it was drawn with.

**Measured** on the eight private towers (6 852 joints, one-case load
tables), the three sets run tower by tower in one sitting:

| run | joints whole | gained / lost against the defaults | better / worse | written | ends laid out | plates (bent) | clashes left | processor time against the defaults |
|---|---|---|---|---|---|---|---|---|
| defaults (turned flat off) | 4 135 | — | — | 5 981 | 14 604 | 6 483 (900) | 351 at 153 joints | — |
| turned flat on, turns by the ends they lay out | 4 186 | 53 / 2 | 166 / 12 | 6 082 | 14 812 | 6 819 (1 069) | 395 at 164 joints | 4.3 % more |
| turned flat on, turns by whole joints first | 4 188 | 53 / **0** | 166 / 10 | 6 082 | 14 814 | 6 819 (1 069) | 395 at 164 joints | 8.1 % more |

The defaults wrote the same files as before byte for byte, and so did the
turned flat without the rule (question 67's run); with the rule only one
tower's files changed. 60 turns were weighed on seven towers; 4 were taken
back, all on that tower: the member whose turn lost the 2 joints and its
mirror image, and a member meeting it at the joint lost and its mirror
image (its joints whole twice without its turn, once with it). The 2
joints lost before are whole again; nothing else changed. The time is the
run made once more on every tower where such a turn is found (3.6 % more
than the turned flat without the rule), most of it where nothing is taken
back.

### The turned flat on by default (question 68)

With the run's guard, the ends read where moved, the move's bound and the
turns weighed by whole joints first, the turned flat
(`LayoutSettings::tilted_over_heel`) meets question 63's rule: against the
defaults no joint whole is lost and the processor time stays within a
tenth. It is **on by default since 2026-12-09**;
`ohl-structure-layout run --no-tilted-over-heel` gives the run before.
Measured twice on the eight private towers, each time the two runs tower
by tower in one sitting:

| sitting | joints whole | gained / lost | better / worse | ends on a turned flat | processor time |
|---|---|---|---|---|---|
| first (the table above) | 4 135 → 4 188 | 53 / 0 | 166 / 10 | as above | 8.1 % more |
| second (the new default against the turned flat off) | 4 135 → 4 188 | 53 / 0 | 166 / 10 | the same files | 7.1 % more |

The second sitting's files are those of the first byte for byte (the new
default's and those with the turned flat off, which are the earlier
defaults'). The time differs from tower to tower by more than the whole
(one tower 19 % more, another 9 % less): the tenth is met in the sum, not
on every tower. Each end on a turned flat is said NOT ON THE SAFE SIDE in
its joint's notes (the twist left between its leg and the flat, at most
1°, and the move square onto the flat, at most 10 mm, as a framing
eccentricity; what makes it safe is said there).

### The structure checks with the turned flat on (question 70)

The structure checks (ASCE 10-97, the towers' one-case load tables,
the members in the simple form at level 3) were run on the eight
private towers as laid out with the new defaults and with the turned
flat off: **they run with no error on every tower**. The members'
rows are the same (17 285, none failing: at level 3 the joint details
are not taken). The plates' rows grow with the plates laid out
(28 849 → 29 519); the rows failing (a usage above 1, or a part that
does not fit) grow from 4 261 to 4 374 — most of them were there with
the turned flat off (net sections, plate buckling, end and edge
distances asked by the forces, bolts off a flange), and the layout
does not size a plate by its load beyond the thickness. Counted joint by
joint, 109 joints have more failing rows and 25 fewer; of the 183 rows
failing anew, nearly all are at joints with an end on a turned flat:

| at an end on a turned flat | rows |
|---|---|
| the edge or end distance in the plate short by less than 0.1 mm (usage 1.000–1.004) | 46 |
| the edge or end distance in the plate short by 1–4 mm | 22 |
| the edge distance asked by the force (25 mm) not met | 5 |
| a bolt of an end laid onto another end: its end distance in that end's steel | about 35 |
| an end's bolt not within the flange of the end it bolts onto (does not fit) | 16 |
| net section, plate buckling | 4 |

Traced on one end (an equal angle 45 × 4 on a 10 mm bent plate): **(1)**
the turned flat's outline is drawn round each bolt with the **end's**
edge and end distance (the rules at its own leg's thickness, here
17.9 and 19.2 mm), where the check asks the **plate's** (19 and 21 mm
at 10 mm); **(2)** where an end's axis runs a few degrees out of the
flange's plane and its drawn leg lies off the work point, the plan
reads its bolts along it up to about 3 mm short of where the joint
details draw them (the heel's offset read across the flange only;
measured on one tower: within 0.6 mm at 50 bolts, about 3 mm at 10),
so the bolt lies that much nearer the flat's far edge (here 16 mm where
19 are asked); **(3)** the outline touches its distance exactly and is
written to 0.1 mm, so a row may fail by less than 0.1 mm. The layout
does not say these; **the checks find every one of them** (each such
plate's row fails and says by how much). Open question 70 asks for the
fix (recommended: all three, measured).

### The turned flat's plate keeps the checks' distances (question 70)

*Decision (2026-12-09): "Unless it's very critical go ahead with
recommendations" — fix all three causes, measured against the defaults
and with the structure checks run on the written files. Built
2026-12-09, in active development (not approved yet);
`LayoutSettings::turned_plate_distances`, **on by default**, acting only
with the turned flat (`ohl-structure-layout run
--no-turned-plate-distances` gives the run before).*

The turned flat's outline is still drawn round each of its ends' bolts
(an octagon round an ellipse, never inside it), now:

1. **(a) With the plate's distances.** Round each bolt the larger of the
   end's own minimum edge and end distances and the **plate's**: the
   code's rules asked for the plate's thickness, as a plate of no
   member's class (a redundant member's lower minimums are its own, not
   the plate's) and, the plate's steel not given, of the weakest steel
   of the members at the joint. The checks take the weakest steel of
   the members *onto that plate*, which is never weaker — *on the safe
   side*: the ring may be a little larger than the check asks. The
   force the plate's checks take (the analysis's per bolt) is not known
   when the layout runs; the rules are asked without it, as for every
   plate the layout makes (the bolt's own shear capacity as the force
   where the code's plugin asks one).
2. **(b) Round the bolt where the joint details draw it.** The joint
   details draw an end on a turned flat with its gauge line through the
   work point and its leg seated on the flat, moved along its own leg's
   normal. The plan placed the end on the flange's plane from its heel
   as given and dropped its points square to the flange onto the plane
   through that heel; where the end's leg lies some degrees off the
   flange and the heel tens of millimetres off the work point along the
   leg's normal, that put its bolts up to about 3 mm off across the
   flat from where they are drawn (traced on one end: 2.1 mm, its heel
   26 mm off along the normal, 6° off the flange). The plan now reads
   each point of such an end in 3D as the details draw it — along the
   end by its length, across its leg from its line through the work
   point — on the plane through the work point square to its leg; the
   seat along that leg's normal moves no point along or across the
   flat beyond the twist (at most 1°, 0.5 mm at 30 mm).
3. **(c) Grown by what writing takes off.** The outline's points are
   written to 0.1 mm (a side at most 0.09 mm off its line), the end's
   cut and shift to 0.1 mm (each at most 0.05 mm): together at most
   0.19 mm, and every ring is grown by **0.2 mm** — *on the safe side*,
   the plate as written never keeps less than the distance asked.

Measured on the eight private towers, against the defaults with the
setting off, in one sitting (the same program; the structure checks,
ASCE 10-97, on each run's written files):

| | setting off | on (the default) |
|---|---|---|
| joints whole | 4 188 | 4 188 (none gained, none lost; 1 better) |
| ends laid out / plates (bent) | 14 814 / 6 819 (1 069) | 14 815 / 6 821 (1 070) |
| processor time | 3 077 s | 3 134 s (+1.9 %) |
| the members' rows (none failing) | 17 285 | 17 285, none changed |
| the plates' rows / failing | 29 519 / 4 374 | 29 523 / 4 263 |
| rows failing anew against the turned flat off | 151 | 49 |
| of them: an edge or end distance in the plate, at an end on a turned flat | 78 | **0** |
| of them: a bolt of an end laid onto another end | 30 | 6 |
| of them: an end's bolt not within the flange it bolts onto | 16 | 16 |

The setting off writes the files of the defaults before it byte for
byte (but for question 67's message, whose runs of spaces are mended).
**No edge or end distance in a turned flat's plate fails any more**, no
whole joint is lost and no member's row changes. The rows left of the
two last kinds are all at ends **left for a hand detail** (traced on
both runs: 6 of 6 and 16 of 16 at turned flats; the two others at
joints with no turned flat, as before): the checks read such an end's
default drawing — laid onto another end, or with its bolt off the
flange it would bolt onto — which the layout did not make; the joint is
not counted whole, and its words say why. The other rows failing anew
(net sections, plate buckling, bolts' bending of a plate) are asked by
the forces, which the layout does not size a plate by beyond its
thickness, as at every plate it makes.

### An end with its back away, leaving over the heel, onto the turned flat (question 69)

*Decision (2026-12-09): "Unless it's very critical go ahead with
recommendations" — trace the ends first, then build the form the trace
points to, behind its own setting, measured; on by default only by
question 63's rule. Built 2026-12-09, in active development (not
approved yet); `LayoutSettings::back_over_heel`, **off by default**,
acting only with the turned flat; `ohl-structure-layout run
--back-over-heel` turns it on.*

**Traced.** With the turned flat on by default, 50 ends at 45 joints
(the only cause of those joints: an end a few degrees off whose
outstanding leg points towards the flange) were left with no form said
to be tried. Each plan of the run was followed for them, every face
tried and every refusal: (1) on the flange it names, its outer face —
its outstanding leg would stand on the plate; (2) on the other flange —
its axis runs 80–85° out of that face, or the plate in its own plane
would be welded (the practice makes no welds) and a plate bent by as
much puts its axis too far out; (3) the inner face's seat (question 58)
— asked only for ends leaving the joint over the toe; (4) the turned
flat (questions 59 and 66) — asked only for ends read on the inner
face's side leaving over the heel, and these are read on the outer
face. Read on the face they name, 31 of the 50 have their leg's back
away from the outer face, leave the joint **over the heel** and their
axis runs 2–9° out of the outer face (of these, the leg's twist off the
member they bolt onto is at most 1° at 15, at most 3° at 3, more at
13); 8 leave over the toe (the seat refused, mostly for a twist of more
than 3°); the 11 others were read so in the run's trial turns. Of the
50 members, 32 were weighed for a half and a quarter turn (neither
helps over their joints), 18 not (a joint of theirs the run does not
lay out).

**The form.** Such an end — its leg's back away from the outer face,
leaving over the heel, at most the turned flat's 10° off, its axis not
behind the outer face by more than the flatness — is read on the inner
face's side, where it leaves over the heel: onto the bent plate round
the other leg with its far flat turned into its own plane, with all of
that form's bounds (its leg's twist off the member it bolts onto at
most 1°, the move square onto the flat bounded, the run's guard, the
NOT ON THE SAFE SIDE note of every end on a turned flat). Tried last,
after the seat and the turned flat as they were; where it does not fit,
the first refusal is said as before.

**Measured** on the eight private towers, the two runs tower by tower in
one sitting (the defaults' files the earlier defaults' byte for byte):

| | defaults | with `back_over_heel` |
|---|---|---|
| joints whole | 4 188 | 4 228 (40 gained, **none lost**) |
| joints better / worse (ends, then plates) | | 64 / 15 |
| ends laid out | 14 814 | 14 884 |
| ends on a turned flat (joints) | 208 (143) | 275 (203) |
| plates (bent) | 6 819 (1 069) | 6 961 (1 138) |
| processor time | 2 709 s | 2 862 s (5.6 % more; one tower 39 % more) |

Of the 45 joints traced, 18 are whole; of the 50 ends, 18 are laid out
(9 on a turned flat), 21 still refused on the outer face (the reading
above does not hold for them in the run's last plan, or the turned
flat refuses them), 10 refused by the bent plate round the other leg
(its flat there would run into a part, or lie on another end's plate).
The structure checks of the towers so laid out run with no error; the
plate rows failing grow from 4 374 to 4 485, nearly all at ends on a
turned flat, for the causes of question 70 (edge and end distances in
the flat short by up to a few millimetres, the flat's net section,
ends laid onto other ends).

Question 63's rule is met (no whole joint lost, 5.6 % more time), but
the setting **stays off by default** until question 70's fix: on, it
lays 67 more ends on turned flats, and the turned flat's plates are
those that fall a few millimetres short of the checks' distances.
Recommended (in question 70): turn it on with that fix, measured again.

**Measured again with question 70's fix** (2026-12-09, one sitting,
against the new defaults): joints whole 4 188 → 4 228 (**40 gained,
none lost** — the two joints it lost before at one tower, an end read
onto the turned flat in place of a quarter turn of its member, are
whole again), 64 joints better and 16 worse, 68 more ends on turned
flats, processor time 5.1 % more. The structure checks on its written
files: the members' rows unchanged; **no edge or end distance fails
anew**; the rows failing anew at joints with an end on a turned flat
are 24 net sections of the plate (asked by the forces, which the
layout does not size a plate by; 271 more plate rows, of which 9 %
fail anew, against 14 % failing of all plate rows) and 9 at ends left
for a hand detail (their default drawing: 6 laid onto another end, 3
bolts not within the flange). By the rule decided for this step — on
only if no new failing row appears at its ends — it **stays off**:
new failing rows appear, though none of a kind the layout decides.
Open question 71 asks whether rows asked by the forces and rows of
ends left for a hand detail count (recommended: they do not; then on).

**Measured by question 71's rule** (2026-12-10, one sitting, against
the defaults with question 72's marks, [the rule
below](#which-new-failing-rows-count-for-a-form-on-by-default-question-71)):
joints whole 4 188 → 4 228 (**40 gained, none lost**), processor time
2 740 s → 2 892 s (5.5 % more), plates 6 821 → 6 959. Of the plate rows
(29 523 → 29 794) 57 fail anew, counted over every joint: 40 asked by
the forces (24 net sections at joints with a turned flat, as above; 16
at other joints: 8 plates bent under a bolt's pull, 6 plates as struts,
2 bolts in shear and tension), 9 at ends left for a hand detail (6 end
distances at a bolt carrying an end with a hand-left end laid onto it, 3
bolts not within the flange) — and **8 the layout's geometry decides**:
at two joint designs (four faces each, on two towers) the form lays an
end onto a plate held on another member by two provisional bolts, and
that plate's end distance at a holding bolt, along the bolt's force, is
20.9 mm against the 21 mm asked (0.6 % short). The rule is not met: the
setting **stays off by default**. The same kind of row already fails
277 times with the defaults (holding bolts of plates laid out; 84 rows
less than 2 % short, 191 by 2–6 %, 2 more): the plate round a holding
bolt is laid out with the member's distances along the member, not with
the checks' end distance along the bolt's force. Open question 73 asks
for that fix, then this setting measured again.

### The checks' rows at ends left for a hand detail (question 72)

*Built 2026-12-09, in active development, not approved yet.*
**Decision (2026-12-09):** "Unless it's very critical go ahead with
recommendations" — question 72 as recommended. An end this layout leaves
for a hand detail is left exactly as it was, and the structure checks
read its default drawing, which nobody made: a row failing there failed
like a row of a detailed joint. The plate checks now say such a row
**"left for a hand detail (P1)"** and count it apart, its result kept;
which rows, and where they are counted, is on the joint checks' page
([A row at an end left for a hand
detail](joint-groups.md#a-row-at-an-end-left-for-a-hand-detail-question-72)).
No layout output changes. On the eight private towers as laid out with
the defaults, 1 984 of the 4 263 plate rows failing are at ends left for
a hand detail (1 744 of them the rows that do not fit as assumed), so
2 279 fail at ends laid out.

### Which new failing rows count for a form on by default (question 71)

*Decided 2026-12-09; a rule of the measurements, nothing in the
program.* **Decision (2026-12-09):** "Unless it's very critical go
ahead with recommendations" — question 71 as recommended. A form of the
layout built off by default is turned on by default only if, measured
against the defaults in one sitting, it gains whole joints, loses none,
stays within a tenth more processor time (question 63's rule), and **no
row of the plate checks that the layout's geometry decides fails anew at
the ends it lays out**. Counted:

1. **Rows the geometry decides** — a row that does not fit as assumed
   (its misfit), or whose governing check is an edge or end distance, a
   spacing or pitch, or a clash. The layout places every bolt, plate
   outline and part: such a row failing anew is the layout's own doing,
   and the form waits for a fix.
2. **Not counted**: rows asked by the forces — net section, bearing,
   block shear, bolt shear and tension, a plate's bending or buckling,
   welds — because the layout sizes no plate or bolt by the forces (the
   checks do, and the designer acts on them; a form that lays out more
   ends gives more such rows by its count alone); and rows at ends left
   for a hand detail ([question
   72](joint-groups.md#a-row-at-an-end-left-for-a-hand-detail-question-72)),
   because they read a default drawing nobody made.
3. **Every row still reported**: the rows not counted are listed with
   the count, by kind, in the measurement; they stay in the checks
   failing with their usage. The rule decides a default, never a result.

*Why on the safe side:* a rule of when a setting is on changes no
check; every row failing, counted for the rule or not, is shown failing
in the results, the joint checks, the report and the command line.
Measured with it: [question
69's form](#an-end-with-its-back-away-leaving-over-the-heel-onto-the-turned-flat-question-69)
(it stays off: 8 rows the geometry decides fail anew).

### A plate keeps the checks' end distance round its holding bolts (question 73)

*Decision (2026-12-10): "Unless it's very critical go ahead with
recommendations" — question 73 as recommended. Built 2026-12-10, in
active development (not approved yet); `LayoutSettings::hold_plate_distances`,
**off by default** for now (`ohl-structure-layout run
--hold-plate-distances` turns it on).*

The joint checks read a plate's end distance at its own holding bolts
(the bolts through the member it is held to, `[plate.leg_bolts]` and
`[plate.also_bolts]`) **along the bolt's force** — the resultant of the
other members' forces on the plate, any way in its plane — with the
plate's own minimums. The joint details draw a plate with no written
outline round those bolts with the end distance of the member they pass
through along that member and its edge distance across it. Where the
force runs across the member, the drawn plate keeps only the edge
distance that way, and the row fails by a few millimetres: with the
defaults on eight private towers 277 such rows (84 under 2 % short, 191
by 2–6 %), every one on a plate with no written outline.

With the setting on, the run writes the outline of each such plate whose
drawn outline comes nearer a holding bolt than the larger of the
member's and the plate's edge and end distances, at the holding bolts'
own diameter: round a circle of that radius plus 0.2 mm at each holding
bolt, the whole outline grown by 0.2 mm for what writing takes off
(*on the safe side*: the written plate keeps the distance asked
whichever way the force runs). The plate's minimums are the code's rules
at the plate's thickness, as a plate of no member's class, of the
weakest steel at the joint — the checks take the weakest steel of the
members onto that plate, never weaker. A plate another plate is welded
or bent onto keeps its outline (growing it moved the flats of bent
plates and lost joints, below). The plan places the bolts as before.

**Measured** (2026-12-10, one sitting, eight private towers, against the
defaults; the structure checks run on the written files):

| Variant | Joints whole | Processor time | Holding-bolt end-distance rows failing |
|---|---|---|---|
| Defaults | 4 188 | 2 792 s | 277 |
| A plan keeping the bolts that far in (one tower) | −22 on that tower | — | 64 → 0 on that tower |
| Outline written, the member's bolt diameter | 4 192 (13 gained, 9 lost) | 2 780 s | 275 |
| The same with question 69's form on | 4 232 | 2 931 s | 283 |

The plan-side variant was dropped: plates kept that far in were held by
nothing at 22 joints. The written outline lost 9 joints where a bent
plate's flat grew into its plate buckling row; and it took the edge
rule at the host member's bolt diameter, not the holding bolts', so the
rows barely moved. Both are fixed in the program as built (the holding
bolts' diameter; plates with a plate welded or bent onto them left as
they were), **not yet measured** — so the setting stays off. Recommended
(question 78): measure the fixed form against the defaults in one
sitting, on by default if it loses no whole joint and stays within the
speed rule; then question 69's form again by [question 71's
rule](#which-new-failing-rows-count-for-a-form-on-by-default-question-71).

**The fixed form measured (question 78, 2026-12-10).** *Decision
(2026-12-10): "Unless it's very critical go ahead with recommendations" —
question 78 as recommended.* One sitting, eight private towers, the
structure checks run on the written files:

| Variant | Joints whole | Processor time | Holding-bolt end-distance rows failing | Rows the geometry decides failing anew |
|---|---|---|---|---|
| Defaults (the same files as before, byte for byte) | 4 188 | 2 913 s | 277 | — |
| `hold_plate_distances` on | 4 180 (8 lost, 39 joints worse) | 2 929 s (+0.6 %) | 275 | 10 |
| The same with question 69's form on | 4 220 (+40 against the row above, none lost) | 3 099 s (+6.0 % against the defaults) | 283 | 8 more |

None of the three conditions is met, so **the setting stays off**, and
with it question 69's form (the same 8 rows as before: a holding bolt's
end distance 20.9 mm against 21 mm at two joint designs, four faces
each). What the numbers show: every one of the 277 rows is on a plate
whose outline the run already writes (cut at the flange's heel, or
reaching or cut short), and with the setting on those outlines grow only
by the 0.2 mm of rounding — the setting reads its holding bolts as far
enough inside the outline, while the checks read 20–20.5 mm along the
bolt's force against 21 mm. The two read the same plate differently, and
that is not traced yet. The 8 joints lost are plates grown into their
plate buckling row (no listed thickness makes it pass), as before.
Open question 79 asks to trace one plate both ways before anything more
is measured.

### A crossing bolt where two runs cross (question 77)

*Decision (2026-12-10): "Unless it's very critical go ahead with
recommendations" — question 77 as recommended. Built 2026-12-10, in
active development (not approved yet); `LayoutSettings::crossing_bolt`,
**off by default** (`ohl-structure-layout run --crossing-bolt` turns it
on).*

**The file.** A crossing bolt has its own table, `[[crossing]]`
(structure file version 39; the numbers 37 and 38 had been taken by
then): the joint, the two members (one piece of each run, both running
on through the joint as one part), the bolts and a packing's thickness
where the legs do not touch. Which legs it passes through is worked out
— the two whose faces face each other — so the table cannot name a leg
that does not. A file is written at 39 only when it has one; every file
of before reads and writes as before; an older program refuses a file
at 39, as for every new table. The analysis does not read it (it joins
the two runs at the node, as before); the joint details do not draw it,
the clash check does not test it and the checks do not check it yet —
so a joint with a crossing bolt is **not counted whole**: it is counted
apart ("crossing(s) with a crossing bolt written, not drawn nor checked
yet").

**The layout.** After the run, at each joint with nothing else to lay
out whose members are two runs crossing, each one part through the
joint (the run's own words for them), the two single angles are read at
the joint: for each pair of legs whose outer faces' normals lie within
5° of opposite, the gap between the faces along the first's normal. A
gap above 0.5 mm takes a packing, at most 16 mm thick by default
(`crossing_packing_max`: the common bolt's own diameter; a thicker one
bends the bolt, and its checks are not built). A gap below 0 is how the
model has it: both members' lines meet at the node, so the legs facing
each other overlap by as much as the two lines lie behind their faces;
in the joint they lie back to back, their lines that far apart across
them. The bolt is taken while the overlap is no more than that, and
said **NOT ON THE SAFE SIDE** — left out: that offset, in the analysis
(both lines through the node) and in the checks; why it can be unsafe:
the moment it adds at the crossing is not checked; what makes it safe:
the joint detailed and checked by hand, or the members modelled with
that offset. Each leg must have room for the bolt across it — the
member's gauge, else one worked out midway between the least (the nut
clear of the root fillet and the other leg) and the most (the edge
distance kept to the toe; the member's, else 1.3 bolt diameters, the
larger of the codes' rules for a sheared edge at M16–M24 — on the safe
side) — and the two runs must cross at 20° or more (nearer parallel
their legs overlap along a length: more than one bolt's joint). The bolt
is one of the members' design data (their diameters must agree; the
grade where given); of several pairs, the one with the smallest gap.
Where none fits, the joint's notes say why.

**Measured** (2026-12-10, one sitting, eight private towers, against the
defaults): of the 85 crossings, the 74 of two runs were asked (the 11 of
three runs are not); **none got a bolt** — every one refused with "no
legs facing each other" (no two legs whose faces' normals lie within 5°
of opposite). Everything else the same as with the setting off: the
joints, the written files but for the crossings (none), the checks'
rows byte for byte; processor time 2 989 → 2 983 s (the same within the
noise). So these towers' crossings are not laid back to back as the
rule reads them; how their legs lie is not traced yet (open question
80). The setting stays off.

### The joints not whole by one cause, traced (questions 74–76)

*Traced 2026-12-10; nothing built.* Of the joints the defaults leave not
whole on the eight private towers, the three largest classes whose only
cause is one reason were traced, joint by joint, to the reason behind
the reason; each is an open question in the roadmap (O44, L34), with a
recommendation and what it may bring:

- **Nothing there for the layout** (228 joints): 85 crossings of two or
  three members' runs, each one part through the joint, with no bolt in
  the file (the analysis joins them at the node; no bolt there is drawn,
  counted or checked — question 74 recommends a crossing bolt, off by
  default and measured); 119 nodes of the model inside one part (nothing
  to join: to be counted apart, not as "not whole"); 24 ends bolting onto
  nothing (left for a hand detail, as now).
- **An end off the flange, its outstanding leg towards it** (214
  joints): within 10° 104 — 39 kept by decision 46's 2° pull-in, 20
  because another end bolts onto them, 45 with no form said tried
  (question 75: traced as question 69 was, then built off by default and
  measured); beyond 10° the turned flat's bound and the practice's no
  welds leave them.
- **An end off the flange a plate in its own plane would need welded**
  (204 joints): within 10° 108 — 67 kept by decision 46's 2° pull-in, 18
  whose bent plate would run onto another part, 13 out of its reach, 10
  on a built-up member (question 76: the turned flat tried for the 67).

## A bigger member where a joint needs room

*O49 stage 3, the decision of 2026-12-09; built, in active development
(not approved yet); off by default (`--bigger-members`).* The roadmap's
ranked options (O44, L5) put a larger member eleventh, after the plates,
bends, welds, the shift and a larger offset: a change of the design. L5f
measured that a flange 10, 20 or 30 mm wider would let 9, 17 or 23 % of
the ends on plates bolt directly, and proposed it to the designer with its
usage, never applied. This step applies it, weighed, where asked:

1. **Where**: the joints the run's own layout left not whole. Per joint
   the **host** — the member at it with the widest leg (`sizing::leg_width`: an
   equal angle's leg, an unequal or built-up angle's narrower one), not
   one of the ends left — and the ends left there. The hosts by the ends
   they host, most first; one per member group, at most 24 groups (the
   program's bound on the work, not a standard's).
2. **What**: the member sizer ([Member sizing](member-sizing.md)) with
   *room* asked for those members: only their groups are sized, each from
   its family's sections whose legs are wider than now (by at least
   1 mm), the lightest passing the code's check, its limits and the
   joint-fit limits at the load cases' forces, solved again with the new
   sections (the structure's own cases, or the table given with
   `--loads`); every other group left as it is. A group none of whose
   wider sections passes, or whose wider section would need other bolts,
   is not changed, said (one bolt size per joint: a member's bolts are not
   this step's).
3. **Weighed**: the joints of the changed groups' members laid out again
   with the run's own layout; per joint its ends laid out, its clashes
   left and whether it is whole before and after — since question 18
   (Decision (2026-12-09), built the same day) **with the counts after
   writing**: the look at each joint as written (its clashes left, a
   plate that nothing holds; the honest count the run ends with) on the
   file before and on the file with the changed groups, over **every
   joint a changed member reaches** — the joints of its members and of
   the members one part with them, also those not laid out again (their
   plans unchanged, the wider member beside them). A group is **kept only
   where at least one of its joints lays out better and none worse**;
   else all of its changes are taken back and the remaining groups sized
   and laid out again (the forces change with them), at most 3 rounds.
   The comparison is against the layout's own result at those joints —
   its plates, bends and offsets within the shift limit — so a bigger
   member is kept only where those did less.
4. **Said**: every group kept in the run's notes (its section before and
   after, its mass change, its usage, the joints it helps) and in the
   notes of each joint helped; every group tried and not kept with why;
   the count, the rounds and the time.

On the safe side: the new section passes the member checks at the
re-solved forces (the sizer's own rule), the other groups' usages are
the sizer's at those forces, and the later steps (a plate's thickness by
the checks, Solve the clashes, the second plates, the honest counts)
run after it as before. The step changes the level 3 design: the joints
of a changed member that already laid out whole are laid out again and
must not get worse, or the change is not kept.

**Measured** (2026-12-09, the eight private towers run again on their
laid-out files with their load tables, one sitting): with the setting
off every written file is byte for byte the run before it (only the
times in the notes differ). On: 29 groups made bigger on seven towers
(+2.0 t of steel in all, each passing at its usage), 88 more ends laid
out (+0.6 %) and 47 more plates, but **no joint more laid out whole**
(4 135 both ways, none gained, none lost), and the processor time +43 %
(the sizer's runs and the joints laid out again). On one tower four
joints (one joint and its mirror images) got three clashes each that
the weighing did not see: they show only in the honest count after
writing, which runs after this step, so the step's "none worse" missed
them (question 18). Off by default therefore: it gained no whole joint
and cost far more than a tenth of the time. Since question 18 the
weighing takes the counts after writing (step 3 above). **Measured again**
(2026-12-09, against the defaults of that day — the turned flat and its
plate's distances on —, the eight towers in one sitting, each tower off
and on one after the other): off, every written file byte for byte the
defaults' run; on, 36 groups made bigger on seven towers (+2.1 t), 78
more ends (+0.5 %) and 34 more plates, 87 joints laid out better and 7
worse, but **no joint more laid out whole** (4 188 → 4 187: none gained,
one lost — a joint none of the changed members reaches, so the loss
comes from the run made again around the changes, not from a weighed
group), clashes left 395 at 164 joints → 407 at 168, and the processor
time +39 %. It stays **off** (Decision (2026-12-09): on only when it gains
whole joints with no loss within a tenth of the time).

## The clash check

Every solid at a joint — each member's steel as placed from its cut to
half its length, plates, covers, each bolt's head, shank and nut (since
L21 also a plate's own holding bolts) — is cut
into convex pieces and each pair of pieces of parts that do not bolt to
each other is tested by separating axes (the faces' normals and the
edges' cross products: exact for convex polyhedra). A pair overlapping
by more than 1 mm along every axis is a clash, the depth the least of
those overlaps (the 1 mm: the drawings' rounding and touching faces; the
program's own tolerance, not a standard's). A plate is not tested
against a member in line with the one it lies on where the two meet end
to end; where they lap — a leg's other piece nested in it or lapped
onto it — it is tested (since 2026-12-04,
[question 54](#a-plate-against-a-member-lapping-the-one-it-lies-on-question-54)).

## Deterministic, and following edits

The same file and settings give the same layout: a run first takes out
the values a run set before (the record; the members' rolls back to what
they were), so that it starts from the same joint; ties are broken by
member id; lengths are rounded as written (a tenth of a millimetre, the
cut up to the millimetre). A run again on its own result changes nothing
(tested, and on the 78 tower files of the real line measured below; with
L19's and L25's weighing on eight private towers since L27 —
[a run again on a laid-out file](#a-run-again-on-a-laid-out-file-l27)).

An edit near a laid-out joint (a member's section, roll or bolts, a
plate's thickness, a value at an end, a joint moved, a setting) lays that
joint out again in the same undo step; a value the user changed is theirs
and kept. A plate made thicker moves the members on it out (their seat)
and lengthens their bolts (the grip), as before; the cuts follow.

Only the joints an edit touches are laid out again, and their details are
worked out from the file cut down to what they read (since 2026-11-18,
`ohl_structure_link::reduce`): every joint, the members meeting at them,
the members meeting those members' other joints (an end's conditions
read the other end's: one end eccentric, the other not; what a member
bolts onto holds it by its stiffness against the members at that joint),
the members they name (what they bolt onto, run on into, a crossing
partner), their connections, the plates and splices at their joints and
the layout record's marks of their ends. The details of those joints are
the same as from the whole file — tested on invented towers, and the
files written by the follow compared byte for byte with the follow
working from the whole file on edits of seven real towers (below).

## The settings

None of them is a standard's value (none was given, 2026-11-18):

| Setting | Start | Why |
|---|---|---|
| Gap between steel | 10 mm | invented starting value |
| Longest pull-back | 300 mm | measured on the 78 tower files of a private real line (579 to 3 030 members): with no limit, the concentric cut of the ends laid out is at most 136 mm for 95 % of the ends of every tower (100 mm for half of the towers), the largest 344 mm; 300 mm keeps the long plates to members at small angles |
| Shift limit | 30 mm | measured on the same towers: with the pull-back at 300 mm, 37 of 18 289 ends laid out needed a shift, the largest 20 mm |

Not settings, the program's starting values (J1, 2026-11-19), measured on
the same towers:

| Value | Start | Why |
|---|---|---|
| Placings searched per joint | 400 | never reached on the 78 tower files (the most ends of one plane there: a handful); 1 (no search) gave the same shares there, 2 000 the same layouts on the two towers tried |
| Pulled back past a clash | 3 times per end, 6 rounds | 0 (4 rounds): 33.9 % of the joints laid out whole instead of 44.1 %, 53.9 % of the ends instead of 62.8 %; 2 (5 rounds): on two towers the same joints whole, about 1 % fewer ends, about 10 % quicker |
| Faces bolted directly tried on a plate per joint (L1 b) | 4 | a bound on the extra work; the plate rarely lays out more in the plan (the planner does not see the nuts behind a flange) |
| Passes of other members an end could bolt onto (L1 d) | 2 | a bound on the extra work |
| An end on a plate bolted directly instead, after writing (L2 c) | once per end | a bound on the extra work; the half turn for a clash once per member, with the half turns already tried |
| How deep behind a face an end's nuts are kept clear of steel (L2 b) | the thicker of its leg and the flange, and 1.1 bolt diameters | the drawing's nut (0.8 d) and the shank beyond it (0.3 d), not a standard's: the deeper of bolting directly and on a plate |
| Straight cuts of a plate stopping short (L2's follow-up a) | 4 | a bound on the extra work |
| How much a plate stopping short must lie on the flange (L2's follow-up a) | half a square of the flange's width | room to bear on it, as step 4's flat plate; not a standard's |
| How far off its flange an end is put on a plate bent by as much (L3) | 20° | the decided range of the ends whose member needs rolls 5°–20° apart; beyond, welded (step 4) |
| How far an end of a face going onto a plate is moved to bolt directly (L5) | the plate's thickness (at most the shift limit) | on the safe side relative to the plate it replaces: no larger an eccentricity than the plate's own offset out of the flange, and in the analysis as a shift; the shift limit measured on six private real towers (about a fifth fewer plates, but moves of 15 mm median): an open question |
| How far out of today's choice's flange an end must lie to be named onto a member ending at the joint by its plane (L13) | 10° | measured on the 78 private towers: the ends 5° to 10° out made 250 joints worse and 137 better (a bent plate lays many out); those farther out 1 to 4 times more better than worse |
| Passes planning a joint again with the members named but not laid out where the file draws them (L8) | 2 | a bound on the extra work: on six private real towers the second pass found 3 more joints (of about 1 190 in the first), one plate more |
| How finely the searches over the pull-back or the shift range step (L32, `RANGE_PRECISION`, `RangeSearch::Scan`) | every 5 mm | the decided value ("within 5mm more precision is not needed"); measured on the eight private towers: no joint worse than a millimetre at a time, 14 better, the run's time within 1 % ([the searches to 5 mm](#the-pull-back-and-shift-searches-to-5-mm-l32)) |
| A joint written with a plate that nothing holds or a clash left not counted whole (L34 step 1, `LayoutSettings::whole_honest`) | on | decision 10; changes the counts only, no steel, bolt or plate; measured on the eight private towers: 2 410 joints whole instead of 4 234 (1 778 of those had a plate that nothing holds, 142 a clash left); the same steel, bolts and plates ([honest counts](#honest-counts-step-1)); off: counted as before |
| A light end lapped onto the flange it bolts onto before a plate (L34 step 2, `LayoutSettings::lap_first`) | on | decision 1; measured on the eight private towers: 803 ends lapped, 391 plates fewer (8 499 to 8 108), 171 joints more whole (2 410 to 2 581: 183 gained, 12 lost), 423 joints better and 75 worse (traced below) ([lap first](#lap-first-step-2-decision-1)); off: an end's steel never passes the work point |
| The most bolts of an end that may be lapped (L34, `LayoutSettings::lap_bolts_max`) | 2 | the program's default (light bracing and redundants), not a standard's; 0: none lapped |
| A plate's holding bolts as many as its members' bolts on the larger side, a plate without them not planned (L34 step 3, `LayoutSettings::holds_required`) | on | decision 7; measured on the eight private towers with the three settings below: no plate that nothing holds (4 055 before), 3 990 of 4 845 plates with bolts of their own, joints whole 2 577 to 3 056, ends laid out 15 427 to 11 629, the run 15 % shorter ([plates that are real](#plates-that-are-real-step-3)); off: as before L34 |
| An end's first bolt on a plate at most this many plate thicknesses from the work point (L34 step 3, `LayoutSettings::plate_free_ratio`) | 200 / (2 √12) ≈ 28.9 | decision 8; ASCE 10-97 3.4's KL/r < 200 with the plate buckling check's strut (K = 2, r = t/√12); measured with the others: 141 joints no longer whole by this bound alone, plates failing the buckling check at a tenth of bolt capacity 1 588 to 410; 0: no bound |
| The least plate thickness (L34 step 3, `LayoutSettings::plate_least`, the practice's `plates.least_thickness`) | 6 mm | decision 3; ASCE 10-97 3.3 suggests 3/16 in. (5 mm) for connection plates; measured with the others: no plate under 6 mm (6 082 of 8 081 before), 96 joints no longer whole whose plate between a built-up member's angles is a thinner gap; 0: none |
| Plates welded in a member's own plane (L34 step 3, `LayoutSettings::own_plane_welded`, the practice's `welded`) | off | decision 6 (a galvanised bolted tower); measured with the others: 15 joints no longer whole that had a welded plate; on (a practice that welds): as before |
| A joint written with its laps weighed against its plan without them (L34, `LayoutSettings::lap_weighed`) | on | question 17 as recommended; measured on the eight private towers: 58 joints better, none worse, 54 plates fewer (5 095 to 5 041), the joints laid out worse with lap first than without it 94 to 36, the run 4 % longer ([the lap weighed joint by joint](#the-lap-weighed-joint-by-joint)); off: as before 2026-11-29 |
| A member's half turn weighed once more where its lapped end is refused after writing (L34, `LayoutSettings::lap_turn_again`) | off | question 24 as recommended; measured on the eight private towers: no effect (the turn chosen is taken back by the run, the files the same on and off; not traced yet), no measurable time |
| The most a light end's own line may run out of the flange's face and the end still be pulled in (L34, `LayoutSettings::pull_flat_line`) | 5° (off: as wide as the pull-in; built in part) | decision 19; at 2° (the flatness, the value meant: the program's, a practice value): measured on the eight private towers, run again on files laid out with the pull-in (before → with the limit): ends pulled in 512 → 414, joints whole 3 473 → 3 420 (6 gained, 59 lost), 33 joints better and 248 worse, ends laid out 12 941 → 12 752, plates 4 999 → 5 072 (bent 479 → 585), the run 3 % shorter; not yet reaching ends a file already marks as pulled in ([only a twist is pulled in](#only-a-twist-is-pulled-in-decision-19)); as wide as the pull-in: as before |
| A plate's thickness chosen by the checks where load cases exist (L34, `LayoutSettings::thickness_by_checks`; at most 4 rounds, `plate_by_checks::ROUNDS`) | on | decision 23; without load cases nothing changes but a note; measured on the eight private towers with a load table of one case: 458 ends on a plate made thicker (to 8, 10, 12, 15 or 20 mm), 19 ends refused a bent plate, 160 of 2 285 plates still failing as written, said; joints whole 3 420 to 3 392, plates 5 072 to 4 966; the plate buckling rows failing at a tenth of bolt capacity 117 to 66, the bends 272 to 196 |
| The earlier layout taken out at the joints the run leaves (L34, `LayoutSettings::take_out_left`) | off | decision 16: nothing of a file is taken out unasked; measured on the eight private towers run again: 579 joints left with an earlier layout (999 plates, 1 052 member ends) — off, the files of before; on, those gone, nothing else changed ([the earlier layout](#the-earlier-layout-at-the-joints-a-run-leaves-decision-16)) |
| One bolt through two light ends and the flange (L34, `LayoutSettings::shared_bolt`; the grid of the common point 2 mm, at most 80 points worked out in full, the bolts within 1 mm to count as one: the program's values) | on | decision 2; measured on the eight private towers: 51 pairs share a bolt, 50 joints better, none worse, 42 plates fewer (5 041 to 4 999), 8 more joints whole (3 465 to 3 473); off: the files of before, byte for byte; the run 3 % longer (2 886 to 2 983 s of CPU) |
| A plate on a built-up member's angle held by its own bolts weighed by the run (L34, decision 31, `LayoutSettings::built_up_weighed`: the run's guard, and the members' turns chosen on plans without the rule) | on | open question 43's recommendation, first half; measured on the eight private towers against the rule weighed in the plan only: joints whole 3 432 → 3 455 (23 gained, none lost); 69 joints better (more ends at 41, as many ends on fewer plates at 28) and 33 worse (fewer ends at 22, as many on more plates at 11); ends laid out 12 932 → 12 963, plates 5 124 → 5 112, clashes left after writing 202 → 210 (at 81 → 89 joints); the run's processor time 3 375 → 3 322 s (within the scatter between two runs). Against the step before the rule: joints whole 3 392 → 3 455 (64 gained, 1 lost, where it was 64 gained and 24 lost), 205 joints better and 5 worse (it was 224 and 68), ends laid out 12 710 → 12 963. Off: as on 2026-12-03 before |
| The joint's legs for the plates' hold rule never a member of class bracing, redundant or crossing (L34, open question 43, `LayoutSettings::hold_class_legs`) | on | measured on the eight private towers: joints whole 3 455 → 3 790 (335 gained, none lost; 59.5 % of the 6 365 joints the layout can lay out, 54.3 % before); 530 joints better (more ends at 485 — 92 of them written that were not —, as many ends on fewer plates at 45) and 28 worse (fewer ends at 17, as many on more plates at 11); joints written 5 483 → 5 570; ends laid out 12 963 → 13 633 (687 gained, 17 lost); plates 5 112 → 5 522, of them with bolts of their own 4 664 → 5 098; the ends taken back because their plate would be held by nothing as written 311 → 0 (at 291 joints, the only cause at 99); the ends whose plate cannot get its holding bolts 676 → 587; clashes left after writing 210 → 257 (at 89 → 116 joints: each of the 27 joints more lays out more ends than before and was not whole before); the run's processor time 3 353 → 3 302 s (within the scatter between two runs); off: the files of before byte for byte (two towers) | none measured |
| An end left at most 5° off its flange says which rule of the pull-in refused it (L34, `LayoutSettings::pull_refused_said`) | on | words only: the files written are the same; on the eight private towers 344 of the 636 such ends name the line's limit (`limits.pull_in_line_deg`), 117 another end bolting onto them, 22 their bolts | none |
| An end is in line with the member it would bolt onto within (L34, `LayoutSettings::end_in_line`; `ohl-structure-layout run --end-in-line DEG`) | 10° (20°: the run of before) | an end 10° to 20° off a member running through bolts onto it instead of being left as a piece in line. Measured on the eight private towers: joints whole 3 790 → 3 829 (48 gained, 9 lost — 6 of them counted whole before with an end nothing joined); 128 joints better, 23 worse; ends 13 633 → 13 748 on 5 522 → 5 557 plates; bolts joining nothing the only cause at 116 → 68 joints; clashes left 257 → 245 | none measured (3 248 → 2 937 s of processor time, within the scatter) |
| Bent plates and plates' holding bolts placed clear of the joint's steel in the plan (L34, open question 47, `LayoutSettings::solids_clear`; `ohl-structure-layout run --no-solids-clear` turns it off) | on | a bent plate, its holding bolts and a flat plate's holding bolts keep clear of the members the plan does not move, in the plan instead of after writing; a bent plate's ends pulled back 10 mm at a time (`BENT_BACK_STEP`) until it is clear. Measured on the eight private towers: joints whole 3 829 → 3 883 (54 gained, none lost); 125 joints better, 41 worse (none whole before); ends 13 748 → 13 830 on 5 557 → 5 647 plates; a clash after writing the only cause at 171 → 111 joints | faster: 3 057 → 2 676 s of processor time (12 % less) |
| A plate's outline kept clear of a member lapping the one it lies on — a leg's other piece nested in it or lapped onto it (L34, question 54, `LayoutSettings::lapped_clear`; `ohl-structure-layout run --no-lapped-clear` plans as before; the clash check tests the pair either way) | on | measured on the eight private towers: 16 plates lay in a lapped piece at 10 joints, none counted whole; joints whole 4 053 → 4 053 (none gained, none lost); 9 joints better and 14 worse, none of them whole (13 with fewer ends, 1 with as many ends on more plates); joints written 5 778 → 5 785; ends laid out 14 244 → 14 235; plates 5 908 → 5 912 (bent 751 → 749, with bolts of their own 5 223 → 5 228); clashes left after writing 290 at 124 joints, as before; the run's processor time 3 177 → 3 293 s (3 216 s with the check's correction alone): within the scatter of runs beside other work | none beyond the scatter |
| A part of several pieces turned as a whole: its pieces by one angle, as a last round after the run without the parts' turns, a turn taken back where a joint of its pieces is written below what that run wrote (fewer ends, more clashes left, or no longer whole) (L34, questions 51 and 56, `LayoutSettings::one_part_together`, `parts_not_turned`; `ohl-structure-layout run --one-part-together` turns it on) | off | measured on the eight private towers, on against off (2026-12-05, the last round): joints whole 4 093 → 4 114 (21 gained, none lost); 82 joints better and 20 worse (as many ends on more plates); joints written 5 876 → 5 895; ends laid out 14 361 → 14 451; plates 6 080 → 6 139 (bent 775 → 774, with bolts of their own 5 374 → 5 430); clashes left after writing 335 at 145 joints, the same; the run's processor time 3 336 → 4 988 s (50 % more) | 50 % more (the round plans the joints of every candidate part again): off by default for it; with `parts_turn_first` 20 % more (question 62) |
| The parts' turns found first in that last round: each candidate part's turn worked out as the run's own turn choice does it (its one roll from its pieces' ends, no plan; a part's refusal and half turn weighed on the candidates' plans), nothing written, and only the joints of the parts found laid out again (L34, question 62, `LayoutSettings::parts_turn_first`; `ohl-structure-layout run --one-part-together --parts-turn-first`) | off | measured on the eight private towers with `one_part_together`, against the defaults (2026-12-06, one sitting): joints whole 4 093 → 4 114 (21 gained, none lost; the same joints whole as without it); 93 joints better and 28 worse (as many ends on more plates); ends laid out 14 361 → 14 460; plates 6 080 → 6 145; clashes left 335 at 145 joints, the same; 236 of 1 003 candidate parts found, 78 turned | 20 % more processor time with the parts' turns (50 % without it): off by default |
| The pieces of a member given one part through a joint are not turned alone by the run's own turns (L34, `LayoutSettings::one_part_kept`; `ohl-structure-layout run --no-one-part-kept` gives the run before) | on | no member written as one piece with two rolls (before: 120 of 6 043 pairs on the eight private towers, 96 of their joints counted whole). Measured: joints whole 3 930 → 3 897 (6 gained, 39 lost); 122 joints better and 150 worse; joints written 5 608 → 5 595; ends laid out 13 980 → 13 853; plates 5 795 → 5 631 (bent 779 → 739, with bolts of their own 5 198 → 5 084); clashes left after writing 320 at 126 joints → 268 at 111; the run's processor time 2 800 → 2 471 s — an honest loss | 12 % less (fewer turns weighed) |
| A plate grown for its holding bolts wider than the plate as planned (L34, `LayoutSettings::hold_grown_wide`; `ohl-structure-layout run --hold-grown-wide` turns it on) and a plate stopping short of the work point grown too (L34, open question 41 (b), `LayoutSettings::short_grown`; `--short-grown`) | off | more ends laid out, fewer joints whole. Measured together on the eight private towers: joints whole 3 930 → 3 889 (60 gained, 101 lost); 358 joints better and 323 worse; joints written 5 608 → 5 649; ends laid out 13 980 → 14 197; plates 5 795 → 6 144 (with bolts of their own 5 198 → 5 580); the ends left because their plate cannot get its holding bolts 577 → 373; clashes left after writing 320 at 126 joints → 308 at 122; the run's processor time 2 773 → 3 150 s | 14 % more with both on |
| The members' turns weighed on plans without the growth of the two rules above (L34, question 41 (b)'s second step, `LayoutSettings::turns_without_growth`; `ohl-structure-layout run --turns-with-growth` weighs them with it, as before) | on (acts only with the two rules) | with the two rules, on the eight private towers against the defaults: joints whole 4 093 → 4 120 (29 gained, 2 lost; as before 49 gained, 62 lost); ends laid out 14 361 → 14 654; plates 6 080 → 6 268; clashes left 335 at 145 joints → 397 at 167 | none beyond the two rules' (7.5 % more than the defaults) |
| Two plates on the two faces of one flange share one row of holding bolts — the second takes the first's where they fit, before a row of its own (L34, question 49 (a), `LayoutSettings::hold_shared`; `ohl-structure-layout run --no-hold-shared` turns it off) | on | Measured on the eight private towers (6 852 joints, one-case load tables) against the step before: joints whole 3 897 → 3 927 (30 gained, none lost; 61.7 % of the 6 365 joints the layout can lay out, 61.2 % before); 35 joints better and 3 worse (none of the 3 whole before); joints written 5 595 as before; ends laid out 13 857 → 13 889; plates 5 634 → 5 711 (bent 739 → 766, with bolts of their own 5 087 → 5 137); 36 pairs of plates are written on one row (34 rows of two bolts, 2 of four); a clash after writing the only cause at 109 → 85 joints (a cause at 188 → 189), a plate that cannot get its holding bolts the only cause at 82 joints as before (a cause at 288 → 285); clashes left after writing 272 at 115 joints as before; the run's processor time 2 474 → 2 530 s (2.3 % more). The structure checks of the eight towers (ASCE 10-97, one case each): on the layout of the step before every row is the same (eight of eight towers, compared row by row: no check changed where no row is shared); on the new layout 34 bearing rows say that two plates share their holding bolts; the checks' processor time 11.9 s before and after |
| A plate's outline notched round a member of the joint standing in its thickness (L34, question 41 (a), `LayoutSettings::notch_plates`; `ohl-structure-layout run --notch-plates` turns it on) | off | Measured on the eight private towers (6 852 joints, one-case load tables) against the step before: with the notch on, joints whole 3 897 → 3 893 (none gained, 4 lost); 35 joints better and 8 worse; ends laid out 13 853 → 13 877; plates 5 630 → 5 629; the ends left because their plate would run into a part 415 → 314 (the only cause at 51 → 32 joints, a cause at 256 → 219), those left because their plate cannot get its holding bolts 586 → 683 (the only cause at 82 → 105 joints, a cause at 288 → 324); clashes left after writing 268 → 272; the run's processor time 2 508 → 2 473 s. A notched plate clears its member but mostly cannot then get its holding bolts: the member standing in it takes their place on the flange. | 2 508 → 2 473 s with the notch on, 2 527 s with it off (the runs scatter by about 1 %): no cost measured |
| A plate bent round an angle of a built-up member, its flat held by bolts naming that angle (L34, question 50 (a), `LayoutSettings::bent_built_up`; `ohl-structure-layout run --no-bent-built-up` gives the run before) | on | an end on the inner face of a built-up member's leg running towards that angle's other leg goes onto a bent plate there as on a single angle; `[plate.leg_bolts]` `angle`, structure file version 36 where written; NOT ON THE SAFE SIDE (the stitch bolts and packing not checked), said. Measured on the eight private towers: joints whole 4 077 → 4 087 (10 gained, none lost); 14 joints better and 8 worse; joints written 5 831 → 5 843; ends laid out 14 323 → 14 347; plates 5 990 → 6 043 (bent 749 → 780, with bolts of their own 5 304 → 5 326; 31 plates' bolts naming an angle); clashes left after writing 282 at 116 joints → 292 at 118 | none: 3 972 → 3 960 s of processor time on the eight towers on a quiet machine (2026-12-05, the two runs side by side; 4 730 → 5 171 s measured first beside other work) |
| A built-up end astride a gusset on a flange's face: two angles back to back ending at a joint, their backs parallel to a flange of what they bolt onto, astride a plate on that flange's outer face held by its own bolts, the end pulled back until its other angle lies past the flange's toe (L34, question 44's second form, `LayoutSettings::astride_face`; `ohl-structure-layout run --no-astride-face` gives the run before) | on | measured on the eight private towers: joints whole 4 087 → 4 095 (8 gained, none lost); 83 joints better and 2 worse; joints written 5 843 → 5 898; ends laid out 14 347 → 14 438; plates 6 043 → 6 111 (with bolts of their own 5 313 → 5 387); clashes left after writing 292 at 118 joints → 338 at 150 — the 32 joints more are joints now written with every end laid out where two other parts of the joint, which the run does not lay out, run 4 to 7 mm into each other (not counted whole, as before when they were not written); the run's processor time 3 596 → 3 635 s (1 % more, the two runs side by side tower by tower: within the scatter) | see the measurement |
| A plate bent by an end's few degrees on a built-up member's angle held by its own bolts: a flat on the outer face of an angle of a built-up member carrying only plates bent from it (or welded to it) gets bolts of its own through the angle its first end faces, named in the file (L34, question 60, `LayoutSettings::tilted_built_up_holds`; `ohl-structure-layout run --no-tilted-built-up-holds` gives the run before) | on | measured on the eight private towers: joints whole 4 093 → 4 122 (29 gained, none lost); 134 joints better and 8 worse; ends laid out 14 361 → 14 524; plates 6 080 → 6 377 (bent 775 → 846, with bolts of their own 5 374 → 5 500); clashes left after writing 335 at 145 joints → 351 at 153 | 2.6 % more processor time (2 582 → 2 650 s, the two runs side by side) |
| A bent plate's flat held by as many bolts as its members have (L34, `LayoutSettings::bent_holds`; `ohl-structure-layout run --no-bent-holds` turns it off) | on | one row of holding bolts along the angle's other leg instead of two bolts and a refusal where the members have more (decision 7). Measured on the eight private towers: joints whole 3 883 → 3 930 (48 gained, 1 lost; 61.7 % of the 6 365 joints the layout can lay out, 61.0 % before); 81 joints better and 4 worse (none of the 4 whole before); joints written 5 588 → 5 608; ends laid out 13 830 → 13 980; plates 5 647 → 5 795 (bent 709 → 779: 3 of the 70 more with three holding bolts, 20 with four, 47 with six); an end on the inner face the only cause at 207 → 151 joints, a cause at 369 → 303 | 3 % more: 2 733 → 2 815 s of processor time on the eight towers |
| A refused turn weighed once more as a sum over the member's joints (L34, decision 30, `LayoutSettings::flange_sum`) | off | decision 30; measured on the eight private towers: a turn was kept as a sum at 7 members on 2 of the 8 towers (of the roughly 600 members the weighing left without a turn: with most of them a turn lays out no more ends at all, so the sum has nothing to weigh); joints whole 3 455 → 3 457 (2 gained, none lost); 31 joints better (more ends at 19, as many ends on fewer plates at 12) and 9 worse (fewer ends at 9); ends laid out 12 963 → 12 981 (27 gained, 9 lost), plates 5 112 → 5 120, clashes left after writing 210 at 89 joints as before; the run's processor time 3 322 → 4 156 s (a quarter more: every member left is laid out once more). |
| A level end named by its plane only onto a horizontal on its own side of the work point (L34, decision 29's plate, `LayoutSettings::level_side`) | off | no joint whole more; 3 joints better, 2 worse (eight private towers, 6 852 joints) | none measured |
| The ends on a plate pulled back until its outline stopping short of the work point is clear, a thicker stock thickness where the free length asks (L34, decision 29's plate, `LayoutSettings::plate_back`: off, level plates, every flat plate) | off | level plates: no joint whole more, 9 joints better, 3 worse; every flat plate: 2 joints whole more of 6 852, 28 better, 9 worse, 8 clashes more left after writing | none measured (within the scatter between two runs) |
| A plan's level ends named onto a horizontal a few degrees out of its plane weighed member-wide (L34, decisions 29 and 30, `LayoutSettings::level_near_weighed`; it does nothing while `level_near` is off) | on | measured with 10° on the eight private towers: 117 members weighed on the eight private towers, the names kept at 8 of them (all on one tower) and refused at 109 (the member's joints together lay out no more ends, or one of them is laid out worse); 8 joints better (more ends), none worse, joints whole 3 455 as before, ends laid out 12 963 → 12 971, plates 5 112 → 5 128, clashes left after writing 210 at 89 joints as before; the run's processor time 3 322 → 4 078 s (the tower is laid out twice more for the weighing). |
| L1's guard's fallback taken back where it writes the joint worse (L32, `LayoutSettings::guard_taken_back`) | on | measured on the eight private towers (a run without L28 item 1): 65 joints better, 2 worse, the run 11 % longer ([item 2's joints traced](#item-2s-joints-laid-out-worse-traced-l32)); off: as before |

## The detailing practice (L24)

(**Decision (2026-11-24):** the layout's detailing rules pluggable as data,
the engine staying in the program, with six design questions answered by
their recommendations; roadmap O44 L24, built 2026-11-25 as recommended,
in active development, not approved yet;
[plugins](../development/plugins.md#detailing-practice).)

**Why.** Shops and utilities detail towers differently: some never weld,
some keep every gusset round the work point, some bolt three bolts where
others bolt two. Until L24 those preferences were constants in the code.
A **detailing practice** holds them as data and the layout follows it.

**Where it comes from.** The structure file's own `[layout_practice]`
table (structure file version 27) over the answer of the code plugin of
its member check (its optional `layout-practice` export), **value by
value**, over the default — the layout as it was before L24 exactly
(every value the constant the code had), so that an empty table lays out
as today.

**What it holds** (each with its default):

| Preference | Default | What the layout does with it |
|---|---|---|
| Fabrication order | direct → plate → bend → bends → welded; welded not allowed since L34 step 3 (before: all allowed) | a form not allowed is never made (an end needing it is left for a hand detail, said); the order decides only ties — the weighing keeps its rule, more ends or as many on fewer plates — today between a plate bent by a few degrees and one welded in the member's own plane (both fit an end: the earlier in the order is taken); "bends" (several bends) not built |
| Faces of a leg's flange | a diagonal onto the inner face first | L10's order of the ends tried on the other face |
| Members on either side of a flange | yes | L10's half turn onto the other face |
| Both faces of one plate | yes | L11 |
| Gap, pull-back, shift | 10, 300, 30 mm | the Lay out joints window's starting values (the settings above) |
| Flatness | 2° | where the planner decides an end lies flat on its flange, and the roll for a whole member |
| Bolted flat: the end's own line out of the face, at most (L34, decision 19; `limits.pull_in_line_deg`, structure file version 34 where given) | 2° | which ends a few degrees off their flange are bolted flat, pulled in (a twist only), and which get a plate bent by as much |
| Small bend, at most | 20° | L3's plate bent by a few degrees |
| Two light ends stacked on one face (L34, decision 25; the detailing practice's `faces.stack_light_ends`, structure file version 35 where given) | off | where a light one-bolt end cannot be lapped for another light one-bolt end of the same face, the two on one bolt through both legs and the flange; the upper end's offset NOT ON THE SAFE SIDE (said); measured: with the option on no pair is stacked on any of the eight towers (6 852 joints, 9 794 one-bolt ends) — the written files are those without it byte for byte: joints whole 3 392, plates 4 966, ends laid out 12 710, no joint better or worse, the run's time the same (3 227 and 3 158 s of CPU, within the noise); on invented joints a 45 × 5 end stacks on a 100 × 10 end, two 45 × 5 ends do not |
| Welded plate's axis offset, at most | 40 mm | L20 item 2 |
| Bend's inside radius | 2 thicknesses | J2b's and L3's bent plates |
| Plate between angles, least gap | 0.5 × the thickest leg | L15 |
| Plates may stop short of the work point | yes | L2's follow-up (a) |
| The picked bolt's pattern | 2 in one line | the provisional bolts of an end without bolts or a class preset |
| Per member class | none | the picked bolt's pattern per class (as the connection presets are); per joint kind later |
| Plate thickness (L29) | the thickest leg on it, at least 6 mm since L34 step 3 (before: no least) | a least thickness and the thicknesses the shop makes: the thinnest listed at least as thick as the thickest leg and the least, never thinner ([L29](#the-practice-measured-its-plate-thicknesses-and-its-editor-l29)) |

**On the safe side.** A practice only chooses among what the engine does
already: it turns forms off, orders a tie and changes the program's
numbers, never adds a way of detailing. The core's checks are no values
of a practice: the clash check, the joint checks after writing (the
code's distances, holes overlapping, the bend check, the NOT ON THE SAFE
SIDE words) and the guard that no step leaves a joint worse run whatever
it says. Every value is checked and a practice with one out of its range
is refused — not used, the default used instead, said in Lay out joints
and in the run's notes — with what, why, what to give instead and whose
table:

- the flatness 1° to 2°: the joint details take an end as lying flat up
  to 2° (the decided value, 2026-11-19); a looser practice would bolt
  flat ends they see off their flange — a forced fit whose locked-in
  bending no check takes. **Not changed with it**: the joint details, the
  clash check, the joints' planes and groups, Orient angles and the
  level plates' in-plane tests keep 2°, so a stricter practice puts more
  ends onto bent or welded plates but never lets one count as flat that
  the joint details see off;
- the shift up to 30 mm and the welded plate's axis offset up to 40 mm:
  what the estimated eccentricities take as their upper bounds where no
  plan exists (O45, decided 2026-11-19, until J5 checks the moment
  instead of refusing the end) — a larger value would let the layout make
  an offset beyond what the analysis is told;
- a bend's inside radius at least one plate thickness (a tighter bend
  may crack; the code plugins' bend checks check the radius against their
  code, and without such a check the bend is said NOT ON THE SAFE SIDE as
  before);
- the plate between a built-up member's angles at least half the
  thickest leg on it (the program's least, L15);
- 2 to 8 bolts in one gauge line, for the structure and per class: one
  bolt per end is the codes' question (J8), two lines for the picked bolt
  wait on the codes' bolt choice;
- "direct" and "plate" always allowed: the layout has no way without
  them; the five forms each once.

**Shown, and recorded.** Lay out joints shows, below its preview, the
practice in force, where it comes from, why one given is not used, and
each value with where it comes from (this file, the code plugin, the
default) and its effect. A run records the plugin's answer in the layout
record; an edit's follow and the estimated eccentricities lay the file's
table over it, as the run did. **Expected cost** (as written when L24
was built): none measurable — reading a practice is microseconds; a form
not allowed makes a run a little faster, never slower. **Measured in
[L29](#the-practice-measured-its-plate-thicknesses-and-its-editor-l29)
otherwise**: reading stays microseconds, but every end a stricter value
leaves unplaced by the first try goes through the later, costlier passes
— a form not allowed made a run again about five times as long.

**Tested** (`practice_tests.rs`, `ohl-structure-tests/tests/detailing_practice.rs`):
the default practice leaves the engine's settings exactly as they were
(also with switches off) and lays an invented K-brace out to the same
plans, the same file (but for its `[layout_practice]` table) and the
same estimated eccentricities, its diagonal flat, 10° and 30° off; the
file's values over the plugin's value by value, each value's source; a
shop without bends puts the 10° diagonal on a welded plate, one whose
order puts the welded plate first too, one without bends and welds
leaves it for a hand detail, said; an axis offset limit of 0 leaves the
30° diagonal by hand; three bolts per end, four for the bracing class;
every refusal, in the run's notes too; the record's plugin answer; the
example plugin's practice through the real host.

## The practice measured, its plate thicknesses and its editor (L29)

(**Decision (2026-11-25):** *"use recommendations for l23 to l25"* — L24's
questions 2 to 5 taken as recommended; built 2026-11-26, in active
development, not approved yet;
[user guide](../user-guide/detailing-practice.md),
[decisions](../development/decisions.md#2026-11-26-joint-layout-the-detailing-practice-measured-its-plate-thicknesses-and-its-editor-o44-l29).)

**The plate thickness rules.** Until L29 every plate the layout makes was
as thick as the thickest leg bolted on it. A practice may now give a
**least thickness** and **the thicknesses the shop makes** (its stock):
a plate takes the thinnest listed at least as thick as the thickest leg
on it and the least (no list: the larger of the two). **Thicker only**:
never thinner than the thickest leg on it, whatever is given; without a
rule exactly as before. Where no listed thickness is that thick, the
plate is not made and its ends are left for a hand detail, with why. A
plate between a built-up member's angles is as thick as the gap (L15):
the least holds for it (a thinner gap: by hand), the list does not. The
rule is applied wherever the plan makes a plate (the flat plate, the
bent plate round the heel and by a few degrees, the plate welded in its
member's own plane takes the flat plate's) and wherever it estimates one
before choosing (the room for the bend, the nuts behind a plate, the
seam's keep), so that the plan sees the plate as the joint details will
draw it. Not changed: the L5 move limit (the leg's thickness, the
smaller, on the safe side) and step 4's "a plate's thickness farther
out" (the leg's, the stricter).

**NOT ON THE SAFE SIDE** where a plate is made thicker than the thickest
leg on it — said in Lay out joints, in each such joint's notes (the plate,
its thickness, the thickest leg, how much farther out its members sit)
and in the run's notes: *what is left out* — the analysis does not take an
end's seat out of the flange on a gusset plate (one plate's thickness, as
for every plate, O45 D), and a thicker plate puts its members' axes
farther out by the extra thickness; *why it can be unsafe* — that offset
is a moment at the member's end no member check sees, so its usage can be
too low; *what makes it safe* — the member checks' rules for an angle
bolted by one leg take its end's eccentricity as far as the code says, a
list close to the legs' thicknesses keeps the extra small (each plate
says by how much), and an eccentricity written by hand at such an end is
taken by the analysis. A thicker plate is stronger in its own checks
(bearing, sections, block shear), and the bend checks take its radius
with it.

**Lay out joints' own settings** stay the user's choice for each run
(question 4): the practice gives the window's starting values. Where a
run's gap is smaller, its pull-back longer or its shift larger than the
practice in force (or its gap below the 2 mm the clash check sees), the
window says so under its settings and the run's notes say it too; the
practice is unchanged, the run's values kept in the layout record as
before. The program's default is no shop's practice: nothing is said
without a practice given.

**The editor** (question 5): Design › Detailing practice… (or *Edit…*
under Lay out joints' practice) — a tool window in the tool-window
pattern (its own guide page, numbered sections, every field's effect and
time behind its (?), Escape cancels). It writes the file's own
`[layout_practice]` with only the values that differ from what it is laid
over (the code plugin's practice, else the default), one undo step, the
file raised to version 27, or 30 with a thickness rule. Every value is
checked as the run checks it; Save waits while one is refused.

**Measured** (question 2; 2026-11-26/27, kept privately; **three of the
eight private towers** L26 and L27 measure — the three quickest, a small
dead-end tower and two tension towers, 1 996 of the 6 852
joints: the machine was shared with other measuring runs, and the eight
would have taken days; the other five are still to be measured; the
bundled ASCE 10-97 plugin built fresh and checked to load before every
run; each value changed alone, given as the file's own
`[layout_practice]`, in **a run again on the laid-out towers** — L27's
result, the turns weighed and recorded by the first run kept — against
the same run again with no practice: 1 110 joints whole, 4 535 ends
laid out, 2 555 plates, 604 s of CPU time, about 4 000 kg of plate
steel). **Time is CPU time** (two threads), not wall time, which the
shared machine made meaningless; the values that change no result took
+4 to +12 %, so a change within about 15 % reads *within noise*. Joints
better / worse: more ends laid out (or as many on fewer plates) / fewer
(or more plates). Plate steel: the plates' outlines × their thicknesses.

| Value changed (default) | joints whole | ends laid out | plates | joints better / worse | CPU time | plates made thicker | plate steel |
|---|---|---|---|---|---|---|---|
| Fabrication: bend not allowed (all allowed) | −16 | −65 | −143 | 67 / 85 | +371 % | — | −5 % |
| Fabrication: welded not allowed (all allowed) | −8 | −134 | −241 | 26 / 103 | +397 % | — | −1 % |
| Fabrication order: welded before bend (bend first) | 0 | 0 | 0 | 0 / 0 | within noise | — | 0 |
| Faces of a flange: the later class first (diagonal inner first) | +1 | +2 | −6 | 9 / 0 | within noise | — | 0 |
| Members on either side of a flange: no (yes) | −9 | −25 | −17 | 16 / 26 | within noise | — | +1 % |
| Both faces of one plate: no (yes) | 0 | 0 | +78 | 0 / 53 | within noise | — | +1 % |
| Gap 20 mm (10 mm) | −17 | −51 | +83 | 55 / 162 | +341 % | — | +9 % |
| Pull-back 150 mm (300 mm) | −191 | −758 | −689 | 65 / 441 | +562 % | — | −39 % |
| Shift 15 mm (30 mm) | 0 | +20 | +8 | 20 / 0 | within noise | — | +2 % |
| Flatness 1° (2°) | −82 | −161 | +211 | 31 / 266 | +533 % | — | −4 % |
| Small bend at most 10° (20°) | 0 | 0 | 0 | 0 / 0 | within noise | — | 0 |
| Welded plate's axis offset at most 20 mm (40 mm) | −8 | −17 | −23 | 13 / 52 | +372 % | — | +3 % |
| Bend's inside radius 3 × thickness (2 ×) | +14 | +14 | −13 | 25 / 12 | within noise | — | 0 |
| Plate between angles, least gap 1.0 × leg (0.5 ×) | −26 | −54 | −26 | 2 / 30 | +160 % | — | 0 |
| Plates may stop short: no (yes) | −50 | −224 | −191 | 50 / 218 | +398 % | — | −11 % |
| Picked bolt: 3 in one line (2) | 0 | −8 | −4 | 0 / 8 | within noise | — | 0 |
| Bracing class: 3 bolts (none) | 0 | −8 | −4 | 0 / 8 | within noise | — | 0 |
| Least plate thickness 6 mm (none) | −37 | −98 | −72 | 24 / 88 | +334 % | 1 408 | +6 % |
| Plate thicknesses 6, 8, 10, 12, 15, 20, 25 mm (none) | +8 | +1 | −17 | 30 / 35 | +379 % | 1 704 | +10 % |
| Least 8 mm and that list (none) | −49 | −106 | −89 | 49 / 111 | +412 % | 2 032 | +25 % |

**What it shows.** (1) **A stricter value costs time as well as
joints**: every end it leaves unplaced by the first try goes through the
later, costlier passes (the pull-backs, the shifts, the weighed
members), so a form not allowed made the run again about five times as
long, not a little faster as L24 expected; the time is a run again's —
there the joints a value does not change are only confirmed — so in a
first run, which lays out every joint anyway, the same value's share of
the time is smaller (not measured). (2) The largest effects on the
joints: a shorter pull-back, a stricter flatness, plates not stopping
short, a larger gap. (3) No effect on these towers: welded before bend
in the order, the small bend's limit at 10°. (4) Two values did better
than the default: a smaller shift (20 ends more, none worse — why is not
looked into yet, probably the smaller step finding places the larger one
passes over; it also lowers
the estimated eccentricities' upper bound) and a larger bend radius (14
joints more whole, 25 better, 12 worse). Not changed for that: the
defaults are the layout as it was (L24), and a practice is the shop's;
both are offered for a decision. (5) **The plate thickness rules** make
many plates thicker — with a 6 mm least, 1 408 of the 2 555 (on the small
tower 316 of them, with no change in time; the rest, and the time, on
the two larger) — and leave a few more joints for a hand
detail where the thicker plate runs into something; a list close to the
legs' thicknesses (6 to 25 mm) changes almost nothing in the joints (8
whole more, 35 worse, 30 better) but makes 1 704 plates thicker and adds
10 % of plate steel. Each thicker plate is said NOT ON THE SAFE SIDE
(above). Each field's (?) in the editor and in Lay out joints says its
row of this table.

## Measured (J1 and J2, 2026-11-19)

On the 78 tower files of a private real line (Orient angles, then Lay
out joints, values given by hand replaced; the same files and settings as
the rounds before):

| | before (2026-11-19) | J1 and J2 |
|---|---|---|
| joints laid out whole | 27.6 % | 44.1 % |
| member ends laid out (of those the layout places) | 48.9 % | 62.8 % |
| joints with a hand detail | 66.2 % | 49.7 % |
| clashes at the joints after (of before) | 61.6 % | 46.3 % |
| a run again identical | 78 of 78 | 78 of 78 |
| time of a whole tower (2 190 to 3 030 members, measured one after the other) | 6–9 s | 10–15 s |

Where it came from: the joint's fixed steel and what the planes before
laid out seen in the plan, and the ends pulled back past a clash after
writing. The search over the orders of a plane's ends changed nothing on
these towers (its first path, the decided order, was the best found at
every joint; it lays out the synthetic joints of the tests that the decided order filled one after the other leaves) — kept, as it costs
nothing measurable there, but it **stops paying** on real towers: their
planes hold few ends, and what is left is not a matter of order.

What is left (joints with it; only it, of the joints with a hand detail):
a member that no roll lays flat at both its ends, its welded plate not
fitting (39 %; 13 %) — the turn of the whole member, J3, or a bent
plate —; a clash after writing (39 %; 18 %); an end on an inner face
running towards the other leg (29 %; 13 %); a built-up member (20 %;
13 %); too short for its bolts (6 %; 3 %).

The window shows each member's usage before and after for the last run's
cases and the time the layout took.

## Measured (J2b, the bent plate, 2026-11-19)

On the same 78 tower files and settings:

| | J1 and J2 | with the bent plate |
|---|---|---|
| joints laid out whole | 44.1 % | 45.8 % |
| member ends laid out (of those the layout places) | 62.8 % | 64.3 % |
| joints with a hand detail | 49.7 % | 47.9 % |
| clashes at the joints after (of before) | 46.3 % | 44.4 % |
| a run again identical | 78 of 78 | 78 of 78 |
| time of a whole tower (measured one after the other) | | about 5 % more |
| joints that do not fit with the joint checks | 32.3 % | 31.8 % |
| ends the estimated eccentricities bound from above | 24.3 % | 22.0 % |

Bent plates were laid out at about 6 % of the joints. Of the ends over
the heel, about two fifths are still left: most for want of room for the
holding bolts on narrow legs (45–55 mm), some for a clash after writing
(said with it) — never forced. An inside radius of one thickness instead
of two changed almost nothing (on nine of the towers: 0.1 % more ends).
The bolts across a narrow flange that do not fit (the does-not-fit
investigation) are almost all on ends not laid out: a flat plate takes
them wherever the layout lays the end out; they fall as more joints are
laid out, not with the plate's kind.

## Measured (J3 and J4, 2026-11-19)

On the same 78 tower files and settings (the files now with their bolt
grade, version 21; the J2b column measured again on them, the same
numbers):

| | J2b | J3 (the decided order of the classes) | J3 and J4 |
|---|---|---|---|
| joints laid out whole | 45.8 % | 45.8 % | 45.9 % |
| member ends laid out (of those the layout places) | 64.3 % | 64.2 % | 64.3 % |
| joints with a hand detail | 47.9 % | 47.9 % | 47.9 % |
| clashes at the joints after (of before) | 44.4 % | 44.5 % | 44.4 % |
| a run again identical | 78 of 78 | 78 of 78 | 78 of 78 |
| joints that took a plan of a joint like them | — | — | 30 % |
| ends the estimated eccentricities bound from above | 22.0 % | | 22.0 % |
| joints that do not fit with the joint checks | 31.9 % | | 31.8 % |
| time of a whole tower (five towers, one after the other) | | about 5 % more | as J3 (±2 %) |

**J3 stops paying here**: whatever the roll, most members left off their
flange need turns at their two ends more than 5° apart (5° to 20° for
seven in ten of them) — the faces they bolt onto are turned against each
other about the member, which no roll removes (step 4's welded plate with
a larger offset, J5, or a bent version of it). A quarter turn changing
the leg bolted served 8 members on the 78 towers; the class by class
order and the legs never turned to suit bracing (816 leg ends now kept
off what they bolt onto, said) changed the shares by less than 0.1 %. J1's search in the decided order of the classes against the biggest member first within the
bracing (as before): the same joints whole within 7 of 64 760, 0.06 %
fewer ends — the decided order kept. Taking a turn leaving every end
within the whole 5° of flat (tried) laid out fewer ends.

**J4** lays out a third of the joints with the plan of a joint like them
(the tower's symmetry: on the square bodies most joints have three or
seven others), a few more of them whole than planned on their own (34
joints, the ties of the search now broken alike), and makes the joints of
one kind identical. **It saves no time measurably**: planning is about 1
to 1.5 % of a run (the joint details worked out in each round and the clash
checks take the rest, and each copy must be checked in its own place).

## Measured (J9 and the mutual-host guard, 2026-11-19)

On the same 78 tower files and settings (kept privately), with the joint
checks' "does not fit" (one case; misfits depend on neither loads nor
code):

| | before | the guard alone | J9, nothing confirmed | J9, every proposal confirmed (an upper bound) |
|---|---|---|---|---|
| joints laid out whole | 46.1 % | 42.1 % | 36.2 % | 41.9 % |
| joints with a hand detail | 47.7 % | 51.7 % | 57.6 % | 50.2 % |
| member ends laid out (of those the layout places) | 64.6 % | 57.3 % | 51.0 % | 56.1 % |
| ends left by the guard | — | 32 391 | 33 684 | 7 195 |
| joints with members bolting onto each other | 10 167 | 0 | 2 | 0 |
| joints that do not fit | 31.8 % | 34.4 % | 35.6 % | 28.8 % |
| … of them as given (the rest as assumed — not detailed) | 6 764 | 2 210 | 839 | 605 |
| a run again identical | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 |

46 819 pairs of pieces in line were proposed, 13 071 not (10 620 pieces of
legs with splice bolts — J7's —, the rest turned more than 5° apart); most
proposals needed one roll (the pieces 0.1° to 1.1° apart after Orient
angles). The guard alone loses a quarter of the ends, as expected; with
the pieces confirmed it leaves a fifth as many. Not confirmed, the layout
treats the pieces as ending at the joint, as the checks do: it writes
almost no misfit of its own (839 joints, from 6 764) but lays out fewer
joints whole — ends bolting across the gap go onto plates, and on a
built-up leg (no plate laid out there) to a hand detail. Confirmed, the
fewest joints do not fit (28.8 %); the joints laid out whole before and
not now were physically impossible (members cut back onto each other,
bolts beyond the steel). The leg splices (J7) are now the main limit
("ends laid out" is not comparable across the columns: pieces one part
run on, nothing to lay out). No change in time measurable.

## Measured (J7a and the 2° flatness, 2026-11-19)

On the same 78 tower files and settings (kept privately), J9's proposals
confirmed in every column, with the joint checks' "does not fit" (one
case):

| | before, at 5° | before, at 2° | J7a, leg places not confirmed | J7a, every leg place confirmed (an upper bound) |
|---|---|---|---|---|
| joints laid out whole | 41.9 % | 39.1 % | 39.1 % | 41.5 % |
| joints with a hand detail | 50.2 % | 53.0 % | 53.0 % | 50.6 % |
| member ends laid out (of those the layout places) | 56.1 % | 53.2 % | 53.1 % | 55.3 % |
| joints that do not fit | 28.8 % | 29.6 % | 29.6 % | 29.8 % |
| … of them as given (the rest as assumed — not detailed) | 605 | 525 | 525 | 475 |
| pieces in line proposed one part (J9) | 46 819 | 46 355 | 46 355 | 46 355 |
| leg pieces of one section proposed one part | — | — | 10 572 | 10 572 |
| leg splices proposed / not | — | — | 503 / 1 349 | 503 written |
| member ends bolted through an outer cover | — | — | — | 1 336 |
| a run again identical | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 |

**The 2° flatness alone** (the decision of 2026-11-19, the second
column against the first) lays out fewer joints whole (−2.8 points) and
fewer ends (−2.9 points): ends lying 2° to 5° off their flange now go to
step 4's welded plate or a hand detail (as said, "its bolted leg lies …°
off the flange"); fewer joints misfit as given (605 → 525), and 464
pieces in line fewer are proposed one part.

**The leg splice places** (the last two columns): confirmed, joints laid
out whole 39.1 % → 41.5 %, ends 53.1 % → 55.3 %, joints misfitting as
given 525 → 475. Not proposed: 624 pairs not of two single angles
(built-up legs), 554 where the smaller angle nests in the bigger, 104
legs meeting at more than 5° (knees), 67 turned apart. Every leg piece at
a change of section had its bolts from the import (no provisional bolts
needed). Of the bracing ends at the splices confirmed, 1 336 bolt through
the outer cover; 1 242 are left for a hand detail because their bolts do
not land on the leg's flange clear of the splice's own bolts (their nuts
on the cover) — the main limit now; plates on a leg's inner face run into
the inner covers (about 450 such clashes said). Joints that do not fit
rise a little (15 793 → 15 847, mostly as assumed): fewer joints are
checked as written (the confirmed pieces run on) and the covers bring
plates of their own to check. No change in time.

## Measured (L1, 2026-11-20)

On the same 78 tower files and settings (kept privately; J9's proposals
and J7a's leg splice places confirmed in every column, the 2° flatness),
with the joint checks' "does not fit" (one case). "After writing" is the
run with the three after-writing checks above and no L1 switch; each L1
column adds its switch to it:

| | before | after writing | (a) | (b) | (d) | (a), (b) and (d) |
|---|---|---|---|---|---|---|
| joints laid out whole | 41.5 % | 41.4 % | 41.7 % | 41.7 % | 42.2 % | 42.7 % |
| … of the body | 44.0 % | 43.9 % | 44.2 % | 44.3 % | 44.6 % | 45.2 % |
| … of the arms and the top | 38.3 % | 38.3 % | 38.6 % | 38.4 % | 39.1 % | 39.5 % |
| joints with a hand detail | 50.6 % | 50.7 % | 50.4 % | 50.4 % | 49.9 % | 49.5 % |
| member ends laid out | 55.3 % | 55.2 % | 55.4 % | 55.5 % | 55.9 % | 56.5 % |
| joints that do not fit | 29.8 % | 29.8 % | 29.7 % | 29.8 % | 29.7 % | 29.7 % |
| … of them as given | 475 | 41 | 41 | 41 | 40 | 41 |
| plates written | 48 570 | 47 963 | 48 412 | 48 687 | 49 945 | 50 756 |
| a run again identical | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 |
| time per tower, median / largest | 12.3 / 18.8 s | 12.2 / 18.7 s | 13.0 / 19.7 s | 16.1 / 23.9 s | 16.1 / 25.7 s | 20.7 / 33.2 s |

Of the tower's joints 56 % are of the body, 44 % of the arms and the top.

- **The after-writing checks** take the joints said *does not fit, as
  given* from 475 to 41 (nine in ten), for 34 joints fewer laid out whole
  (0.1 point): the layout no longer writes those misfits.
- **(a)** lays out 190 more joints whole (+0.3 point) — on the body and on
  the arms alike —, 7 % more time.
- **(b)** lays out 193 more joints whole (+0.3 point) with 724 plates more
  (+1.5 %); about a third more time (the joints planned again with a
  plate).
- **(d)** lays out 485 more joints whole (+0.8 point; the ends left on a
  built-up member 10 337 → 8 712, off their flange 30 860 → 29 224); about
  a third more time.
- **Together**: 799 more joints whole than without them (41.4 % →
  42.7 %), ends 55.2 % → 56.5 %, 2 793 plates more (+5.8 %), no misfit
  more; the time per tower about 1.7 times (median 12.2 → 20.7 s).
- **(c)** measured on its own (against the run with the first two
  after-writing checks): 33 joints more whole (+0.05 point), 16 more
  joints not fitting as given, about 40 % more time — left out.

The gains stay small: the two big groups left are untouched by L1 — the
members left after the clash rounds (about 36 000 hand-detail reasons)
and the ends off their flange that need rolls 5°–20° apart at their two
ends (about 29 000): L2 and L3.

## Measured (the bent plate's own bolts and L2, 2026-11-20)

On the same 78 tower files and settings as L1 (kept privately; J9's
proposals and J7a's leg splice places confirmed in every column, L1's (a),
(b) and (d) on). "Before" is L1's result; "bolts" the bent plate's own
bolts placed on the host's steel alone (measured before the two
after-writing checks of L2); "+ checks" with them (every column after it
has them); "(a)", "(b)", "(c)" each L2 part alone on top of that, "(a),
(b)" the two without the tries; "L2" the three together (the default
now); "+ L1 (c)" with L1 (c) on top:

| | before | bolts | + checks | (a) | (b) | (c) | (a), (b) | L2 | + L1 (c) |
|---|---|---|---|---|---|---|---|---|---|
| joints laid out whole | 42.7 % | 44.1 % | 43.7 % | 45.6 % | 44.7 % | 43.7 % | 48.3 % | 48.6 % | 48.2 % |
| … of the body | 45.2 % | 47.3 % | 47.3 % | 46.6 % | 48.8 % | 47.3 % | 48.1 % | 48.2 % | 47.9 % |
| … of the arms and the top | 39.5 % | 40.1 % | 39.0 % | 44.3 % | 39.4 % | 39.0 % | 48.6 % | 49.0 % | 48.7 % |
| joints with a hand detail | 49.5 % | 48.0 % | 48.4 % | 46.5 % | 47.5 % | 48.4 % | 43.8 % | 43.5 % | 43.9 % |
| member ends laid out | 56.5 % | 57.2 % | 55.9 % | 59.7 % | 56.3 % | 55.8 % | 61.4 % | 61.8 % | 61.9 % |
| joints that do not fit | 29.7 % | 29.3 % | 29.3 % | 26.3 % | 29.7 % | 29.3 % | 24.8 % | 24.7 % | 24.8 % |
| … of them as given | 41 | 39 | 39 | 35 | 38 | 39 | 46 | 42 | 42 |
| plates written | 50 756 | 53 238 | 50 135 | 54 571 | 51 245 | 50 022 | 57 715 | 58 424 | 59 576 |
| members left for a clash (reasons) | 36 837 | 35 943 | 39 652 | 30 447 | 32 845 | 39 561 | 23 730 | 22 960 | 22 990 |
| a run again identical | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 |

The clash-kind reasons before L2, by the two parts named (36 837): a
plate with a member's steel 18 968 (51 %), a bolt's head, nut or shank
with a plate 6 942 (19 %), a member with a member 4 627 (13 %), a plate
with a plate 3 412 (9 %), the bent plate's own bolts 1 456 (4 %), a bolt
with a member's steel 965, a cover with a plate 362. With L2: after
writing, a plate with steel 3 991, a bolt with a plate 3 439, a member with
a member 1 618, a plate with a plate 495, a bolt with steel 876, the
bent plate's own bolts 1 047; said in the plan (a plate that would run
into something, not written) 8 945; the after-writing checks of joint
rules 2 522.

- **The bent plate's own bolts** lay out 949 more joints whole and 1 392
  more ends; the ends left for those bolts 1 456 → 872 (686 of them now for
  a hole of another member there, found once the bolts lie on the steel).
- **The two after-writing checks** (for every run) take 2 384 ends back
  out — joints that would have been written not fitting (most of them
  said *does not fit, as assumed* before): *on the safe side*.
- **(a) Plates on their member**: +1 253 joints whole, +6 753 ends against
  "+ checks", most on the arms and the top (39.0 % → 44.3 %), where the
  plates lie on chords and bracing rather than on the legs; 4 436 plates
  more; the joints not fitting 29.3 % → 26.3 %. A body joint's plates lie
  mostly on the leg: little change there.
- **(b) Clash-aware planning alone** (without (a)): +638 joints whole,
  +699 ends, the body most (47.3 % → 48.8 %); 9 568 ends said in the plan
  (their plate would run into something) rather than written and taken
  back.
- **(c) The tries alone**: nothing (their half turn and their in-plan part
  need (b); after writing alone: 1 joint more whole, 195 ends fewer).
- **Together** (L2) more than the sum: joints whole 42.7 % → 48.6 %
  (+3 834; the arms and the top 39.5 % → 49.0 %), ends 56.5 % → 61.8 %
  (+9 811), the joints that do not fit 29.7 % → 24.7 %, as given 41 → 42
  (members left for a hand detail whose bolts no longer fit the member laid
  out under them, said; their hand detail places them), plates +15 %, a run
  again identical 78 of 78. The tries (c) on top of (a) and (b): 170
  joints more whole, 938 ends more, 4 fewer not fitting as given — kept.
- **L1 (c) on top**: 231 joints fewer whole, 31 ends more, 1 152 plates
  more — left out again (the members bolted directly now keep clear of the
  plate in the plan, but bolting them directly does not lay out more).
- **Time** (every thirteenth tower, six, laid out back to back twice under
  the same load, as L1's times were taken): the median per tower 19.3 s
  before, 18.2 and 16.9 s with L2 — about the same or a little quicker
  (fewer clash rounds: the plan sees what they would find) —, the largest
  21.9 and 21.5 s before, 24.8 and 23.0 s with L2 (about a tenth more).
  The full columns ran several at a time on a shared machine: their times
  are not compared.

What is left: the ends off their flange needing rolls 5°–20° apart (about
29 000, L3); the plates that would run into something at the work point
(about 9 000 said in the plan: on a face with fixed steel at the work
point — a plate always reaches it); the bolts with a plate after writing
(about 3 400: mostly the nuts of members bolted through the flange behind a
plate on its other face); built-up members (about 8 300, J6); the bent
plate's own bolts through another member's hole (about 670).

## Measured (L2's follow-ups and L3, 2026-11-20)

On the same 78 tower files and settings as L2 (kept privately; J9's
proposals and J7a's leg splice places confirmed in every column, L1's (a),
(b), (d) and L2's three parts on). "Before" is L2's result (measured again:
the same to the unit); "(a)" the short plates alone, "(b)" the holding
bolts slid alone, "Part 1" the two with (c); "L3" the plates bent by a few
degrees on top (the default now). (c) changes nothing on these files (they
give no `onto` by hand, and the run replaced values given by hand): the
same as before on every thirteenth tower.

| | before | (a) | (b) | Part 1 | L3 |
|---|---|---|---|---|---|
| joints laid out whole | 48.6 % | 49.0 % | 48.6 % | 49.0 % | 49.7 % |
| … of the body | 48.2 % | 48.9 % | 48.3 % | 49.0 % | 49.5 % |
| … of the arms and the top | 49.0 % | 49.1 % | 49.0 % | 49.1 % | 50.0 % |
| joints with a hand detail | 43.5 % | 43.1 % | 43.5 % | 43.1 % | 42.4 % |
| member ends laid out | 61.8 % | 64.0 % | 61.9 % | 64.0 % | 64.7 % |
| joints that do not fit | 24.7 % | 24.5 % | 24.7 % | 24.5 % | 24.1 % |
| … of them as given | 42 | 34 | 36 | 28 | 28 |
| plates written | 58 424 | 60 379 | 58 641 | 60 543 | 62 936 |
| plates said in the plan to run into steel | 8 290 | 5 396 | 8 333 | 5 439 | 5 458 |
| ends left for a bent plate's own bolts over a hole | 668 | 639 | 129 | 127 | 132 |
| ends off their flange, at most 20° off, left | 17 840 | 17 384 | 17 836 | 17 381 | 15 907 |
| welded plates (step 4) / L3 bent plates written | 2 934 / 0 | 2 758 / 0 | 2 957 / 0 | 2 758 / 0 | 11 / 4 085 |
| a run again identical | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 |

- **(a) Short plates**: 5 533 plates stop short of the work point (cut
  straight where needed); the plates said in the plan to run into steel
  8 290 → 5 396, ends laid out +3 848, joints whole +274. Some of the
  plates written so run into something after writing (plate with steel,
  left: 2 727 → 3 378) — the clash rounds take them back, as for any
  plate. The joints that do not fit as given 42 → 34. The rest of "its
  plate would run into": steel on the members' own path (a member left at
  the work point lying across the legs' band, a piece in line not one
  part), which no cut short of it clears.
- **(b) The holding bolts slid**: +13 joints whole, +134 ends, the joints
  not fitting as given 42 → 36; the ends left for a hole under a holding
  bolt 668 → 129 (with (a): 127) (not looked into yet: holes the plan does not see where
  they will be drawn); 33 bent plates found no place within the longest
  pull-back (said).
- **L3**: 4 085 bent plates written, and the welded plates of step 4
  2 758 → 11 (a bent plate fits wherever the welded one did: its curved
  part takes less room than the weld's gap) — the welds a galvanised tower
  avoids are almost gone. The ends off their flange at most 20° off left
  17 381 → 15 907 (under 5° off 5 817 → 4 647; 5°–10° 6 246 → 5 871; 10°–20°
  about the same): most bent plates are of 2°–5°. Of the ends 5°–20° off
  still left (11 260): their outstanding leg towards the flange (the roll
  that lays the other end flat turns this one's leg the wrong way round)
  4 100; on an inner face running towards the other leg 2 639; the axis
  more than a plate's thickness out (the low edge of the leg the far one
  from the bend) 2 598; running towards the bend away from the joint
  1 600. Joints whole +453, ends +1 136, plates +2 393.
- **The bend check (C12, the plugins' strict check, no relief)** under the
  comparison's one vertical case (64 towers with it): of the L3 bends
  checked (4 035), **3 365 pass (83 %)**, median usage 0.20, 90 % below
  1.49, the largest 6.97 (a 38 mm long bend of a 5 mm plate: the force
  across a short bend held at the far edge of the flat on the flange); by
  angle, under 5° 84 % pass, 5°–10° 81 %, 10°–20° 92 % (53 bends). Usages:
  ≤ 0.25: 2 256; 0.25–0.5: 596; 0.5–0.75: 324; 0.75–1: 189; 1–1.5: 269;
  1.5–2: 178; 2–3: 141; above 3: 82. The bends of J2b (90°, round the other
  leg) under the same case: 50 % pass, median 1.00, the largest 22. One
  vertical case, not the design's: an indication, not a check of the
  towers.
- **Time** (every thirteenth tower, six, laid out back to back twice):
  the median per tower 17.5 and 18.2 s before, 19.3 and 20.1 s with
  everything on (about a tenth more: the short plates' cuts and the bent
  plates' tries), the largest 24.1 and 24.3 s before, 21.4 and 22.0 s
  after. The full columns ran four at a time on a shared machine: their
  times are not compared.

## Measured (L3b, 2026-11-20)

On the same 78 tower files and settings as L3 (kept privately; J9's
proposals and J7a's leg splice places confirmed in every column, L1's (a),
(b), (d), L2's three parts, L2's follow-ups and L3 on). "Before" is L3's
result (measured again: the same to the unit); "(1)" the other leg tried
for the bent end alone, "(2)" the end running back to its bend alone,
"both" the two (the default now).

| | before | (1) | (2) | both |
|---|---|---|---|---|
| joints laid out whole | 32 193 (49.71 %) | 32 232 (49.77 %) | 32 201 (49.72 %) | 32 240 (49.78 %) |
| … of the body | 17 991 (49.5 %) | 18 027 (49.6 %) | 17 991 (49.5 %) | 18 027 (49.6 %) |
| … of the arms and the top | 14 202 (50.0 %) | 14 205 (50.0 %) | 14 210 (50.0 %) | 14 213 (50.0 %) |
| member ends laid out | 115 225 (64.66 %) | 115 424 (64.77 %) | 115 357 (64.74 %) | 115 556 (64.85 %) |
| joints that do not fit, as assumed / as given | 12 932 / 28 | 12 934 / 28 | 12 932 / 28 | 12 934 / 28 |
| plates written | 62 936 | 63 287 | 63 145 | 63 497 |
| ends 5°–20° off left | 11 260 | 11 086 | 11 211 | 11 037 |
| … their outstanding leg towards the flange | 4 100 | 3 948 | 4 108 | 3 955 |
| … running back towards the bend | 1 600 | 1 604 | 1 525 | 1 529 |
| L3 bends written; passing the bend check | 4 085; 83 % | 4 281; 83 % | 4 202; 84 % | 4 398; 84 % |
| a run again identical | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 |

- **(1)**: about 2 700 equal-leg members tried with their other leg, about
  250 kept: +39 joints whole, +199 ends, the ends with their outstanding
  leg towards the flange 4 100 → 3 948. The rest stay left for the reason
  found above (the axis more than a plate's thickness out, or the flat end
  on the flange's other face). The turn picked from the geometry alone
  (left out): on every thirteenth tower one joint whole fewer and 25 ends
  fewer than before.
- **(2)**: alone, the ends running back to their bend 5°–20° off left
  1 600 → 1 525, +8 joints whole (on the arms and the top), +132 ends, 117
  more L3 bends; on top of (1) the same again. Of the ends still left so,
  most now fail the axis limit by a few millimetres (their steel kept
  clear of the bend to the flange's toe lifts them).
- **The bend check (C12, unchanged)** under the comparison's one vertical
  case: the L3 bends 83 % → 84 % pass (median usage 0.20 → 0.22, the
  largest 6.97 as before); J2b's 50 % as before.
- **The holding bolts over a hole after writing**: 132 → 131 ends left so.
  Looked into: in every case seen the hole is the end of the member the
  plate is held to, not laid out at that joint, drawn after writing
  where the plan did not see it — its `onto` named only in the planning
  copy (about six in ten), or its end off its flange (about a third). Not
  fixed (no simple fix: the plan would need that end as it will be drawn
  without the run's values; an open question).
- **Time**: every thirteenth tower, six, laid out back to back twice: the
  median per tower 19.3 and 19.7 s before, 20.0 and 21.0 s with both on
  (about 3–6 % more: the quarter turns' planning pass), the largest 21.0 and
  21.4 s before, 21.9 and 22.8 s after. The full columns ran up to eight at
  a time on a shared machine: their times are not compared.

## Measured (L5, 2026-11-20)

On the same 78 private tower files and settings as L3b (J9's proposals and
J7a's leg splice places confirmed, every switch before on). "Before" is the
main build of 2026-11-20 measured again (it differs a little from L3b's
column: the work merged since); "L5" with the moves (the default now).

(Corrected with L7, 2026-11-20: the "L5" column ran with the bundled code
plugin's bolt minimums, the "before" column with the structure's default
minimums — a difference of the measuring, see
[L7](#the-measured-columns-traced-l6s-question-6). On the same footing the
moves laid out 218 more joints whole, not 494, and 1.0 % fewer plates, not
6.2 %.)

| | before | L5 |
|---|---|---|
| joints laid out whole | 32 158 (49.7 %) | 32 652 (50.4 %) |
| … of the body | 17 909 (49.3 %) | 18 413 (50.7 %) |
| … of the arms and the top | 14 249 (50.1 %) | 14 239 (50.1 %) |
| member ends laid out | 115 759 (65.0 %) | 116 426 (65.3 %) |
| joints that do not fit, as assumed / as given | 12 999 / 26 | 12 926 / 28 |
| plates written | 65 878 | 61 800 (−6.2 %) |
| … their weight (the bill of materials) | 94.2 t (73 towers) | 90.8 t (−3.7 %) |
| shifts written | 346 | 2 333 |
| a run again identical | 78 of 78 | 78 of 78 |

- **The moves on all 78**: 1 987 shifts written that were not; 1 867 of them
  at most 8 mm (median 3 mm) — the moves; 112 above 14 mm, the ordinary
  shifts (up to the shift limit) of plans that changed with them. e·A/W of
  the new shifts median 0.37, nine in ten below 0.67. The 2 more joints not
  fitting as given: at both, a member left for a hand detail whose bolts (as
  they are) no longer fit the member laid out under it (L2's question 3).

- **The moves on every thirteenth tower** (six): the moves written 1–8 mm
  (median 3); the member's extra stress at its far toe from N·e over the
  axial stress (e·A/W, the angle's elastic modulus in the plane of its
  connected leg) median 0.37, at most 0.92. Moving only some ends of a face
  off its plate: more ends (+0.3 points) but fewer joints whole and more
  plates than moving whole faces — left out. Up to the shift limit (30 mm),
  on top of L5: +0.6 points of the joints whole, +0.6 of the ends, 12 %
  fewer plates, but moves of 18 mm median and e·A/W median 2.3, at most 4.8
  — not chosen.
- **One bolt through the leg** (looked into): of 6 626 flat ends going onto
  plates on the six towers, 63 % have one bolt; the placement fits 248
  (3.7 %), 128 without a move — within 26° of square to the flange, nine in
  ten with 20 mm bolts.
- **The bend check under the design cases** (L3's question 4): the line's
  load case library of the comparison (8 cases: −20, 10 and 40 °C; 0 °C with
  20 N/m of ice, ×1.3 on the vertical; 10 °C with 300 Pa of wind ×1.5 from
  the left, the right, ahead and behind, with the wind on the members of the
  body, 300 Pa × 1.5 on their profiles; **checking values, not a design
  code's**), the wire loads from the line's own calculation at the
  structure's points, each case solved as the analysis does (63 of the 78
  towers solved every case; in the others some cases did not settle — "axial
  compression above the elastic buckling load" — and those bends are
  checked with the cases that did), the ASCE plugin's strict check
  (unchanged): L3's bends
  (angle below 45°, 5 008 checked): **80 % pass under the vertical case
  (median usage 0.26), 57 % under the design cases (median 0.83, nine in
  ten below 4.1, the largest 22.9)**; J2b's bends round the other leg
  (4 871): 49 % (median 1.04) → **24 %** (median 2.88). The design cases
  give 2.3 times the vertical case's usage at the median; the ice case
  governs about four bends in ten, the wind cases the rest. 1 212 of the
  L3 bends and 1 273 of J2b's pass under the vertical case and not under
  the design cases.
- **A packing plate under the bent flap** (L3b's question 4; measured
  without L5, the axis allowed two plate thicknesses out instead of one):
  +1.0 point of the joints whole, +0.9 of the ends, the ends ≤ 20° off left
  1 052 → 917 on the six towers; of them those with their outstanding leg
  towards the flange (the packing's target) only 257 → 246, the rest the
  axis-limit group. Not built: the member a further plate's thickness out
  of the flange, an offset not in the analysis (NOT ON THE SAFE SIDE until
  O45 D: its moment would be missing, so the member's usage too low).
- **Time**: every thirteenth tower, six, laid out back to back twice at a quiet
  moment: the median per tower 19.6 s before, 24.8 s with L5 (both passes
  alike), the largest 21.3 s → 26.7 s — about a quarter more: each joint
  planned twice (the guard) and the moves searched a millimetre at a time.
  The full columns ran beside other work on a shared machine: their
  times are not compared.

## Measured (L6, 2026-11-20)

On the same 78 private tower files and settings as L5 (J9's proposals and
J7a's leg splice places confirmed, every switch before on). "Before" is
the main build of 2026-11-20 measured again (with L5); "L5o" adds the flat
plates' own bolts and J6's root radius of a built-up member's angles (J6's
plates off); "L6" all of it (the default now).

| | before | L5o | L6 |
|---|---|---|---|
| joints laid out whole | 32 376 (50.0 %) | 32 234 (49.8 %) | 33 776 (52.2 %) |
| member ends laid out | 116 245 (65.2 %) | 115 672 (64.9 %) | 122 441 (68.7 %) |
| ends left: built-up member | 8 197 | — | 1 857 |
| plates written | 65 240 | 64 898 | 71 499 |
| … their steel (the bill of materials, 73 towers) | 92.6 t | 88.7 t | 107.4 t |
| bolts (the bill of materials) | 183 149 | 213 018 | 224 254 |
| plates whose holding is not checked | 24 491 | 18 732 | 21 565 |
| plates' holding groups checked | 6 392 | 20 045 | 19 184 |
| shifts written | 1 789 | 1 752 | 1 704 |
| joints that do not fit, as given / as assumed | 26 / 13 007 | 26 / 13 082 | 26 / 13 204 |
| a run again identical | 78 of 78 | 78 of 78 | 78 of 78 |

- **L5o**: about 13 650 more plates are held by their own bolts (holding
  groups 6 392 → 20 045); the plates whose holding is not checked fall by
  a quarter. Those left: plates stopping short of the work point, plates on
  a built-up member, plates where two bolts do not fit. On their own the
  holding bolts cost about as many joints laid out whole as they gain
  (99 more, about 100 fewer, the run's guard taking most back); the 142
  fewer of the column are mostly J6's root radius: about 180 joints whose
  ends no longer land directly on a built-up member's angle (on the safe
  side). The bolts count about 30 000 more (two or more per plate).
- **J6**: 1 542 more joints laid out whole than L5o (+2.4 points), 6 769
  more ends; the ends left for a built-up member 8 197 → 1 857 (those left:
  a plate between the angles, or the plan with the plate laying out no
  more). About 6 600 more plates, their steel about a fifth more (the
  plates the hand detail would have made, now counted).
- **The clashes after writing** (L5m, counted on L6's run; about 14 300
  member ends left at the time of writing, by the pair of parts and what
  each part's member is): a plate laid out running into the steel of a
  member left as it is — a piece running on as one part with another, a
  section not a single angle, the partner of a member bolting onto it —
  about 3 900; a member left as it is whose bolts (as assumed) no longer
  fit the member laid out under it (off its flange or beyond its steel)
  about 1 700; a head or nut of a member end against a plate about 2 500;
  steel against steel of pieces in line or ends left for a hand detail
  about 1 900; a plate's own bolts outside its outline after writing about
  370 (most of them J2b's bent flats, before L6 too). One traced: a plate
  4 mm thick on a member's flange running 4 mm into a member drawn on its
  work line (no bolts, no seat) at the work point, which the plan's plate
  check did not see. Not changed; proposals in the roadmap (O44 L6).
- **Time**: every thirteenth tower (six), laid out back to back twice, the
  machine shared (load 7–11, another build beside it): the median per
  tower 26.7 and 26.9 s before, 33.7 and 36.2 s with L6 — about 30 % more
  —, the largest 28.5 s → 41.5 and 42.6 s: J6's guard plans each joint
  with a built-up member twice more, and the holding bolts' places are
  searched 2 mm at a time. The full columns ran beside other work: their
  times are not compared.

## Measured (L7, 2026-11-20)

On the same 78 private tower files and settings as L6, now **with the
bundled code plugin found** (its bolt minimums, as the program ships; L6
measured without it — see
[L7](#the-measured-columns-traced-l6s-question-6)). "Before" is the main
build with L6, measured again so; "L7" with the seat and the legs mapped.

| | before | L7 |
|---|---|---|
| joints laid out whole | 33 611 (51.9 %) | 34 024 (52.5 %) |
| member ends laid out | 121 850 (68.4 %) | 123 412 (69.4 %) |
| plates written | 67 432 | 69 154 |
| … their steel (the bill of materials, 73 towers) | 105.3 t | 111.8 t |
| bolts (the bill of materials) | 221 923 | 230 566 |
| plates' holding groups checked | 18 269 | 21 042 |
| plates whose holding is not checked | 20 937 | 21 270 |
| shifts written | 2 188 | 2 112 |
| joints that do not fit, as given / as assumed | 28 / 13 028 | 35 / 12 906 |
| a run again identical | 78 of 78 | 78 of 78 |

The member ends left at writing, by the record's reasons:

| | before | L7 |
|---|---|---|
| a plate into steel | 4 089 | 3 117 |
| a nut into a plate | 1 519 | 1 204 |
| a head into a plate | 1 079 | 1 128 |
| steel into steel | 1 588 | 1 562 |
| a member left as it is no longer fitting | 1 755 | 1 734 |
| a plate's own bolts outside its outline | 294 | 228 |
| holes overlapping, bolts beyond a member's end | 141 | 249 |

- **The seat**: per joint 762 more joints laid out whole, 349 fewer (mostly
  clashes the plan still does not foresee, now found where the steel
  lies). A plate into steel after writing falls by a quarter, a nut into a
  plate by a fifth. The plates and bolts rise with the ends laid out. The
  joints not fitting as given rise by seven on the one tower whose bolts
  are given: ends now drawn on what they bolt onto where it is.
- **The legs mapped**: about 2 800 more plates held by their own bolts
  (holding groups); the plates whose holding is not checked rise a little
  with the plates.
- **What is left** (with the members' parts as the plan sees them, on six
  of the towers): plates into the steel of pieces running on as one part
  and of sections not single angles, the partner of a member bolting onto
  it no longer fitting (off its flange mostly), heads and nuts of members
  left for a hand detail against plates on members left as they are. In
  the roadmap (O44 L7).

## Measured (L8, 2026-11-21)

On the same 78 private tower files and settings as L7, with the bundled
code plugin found. "Before" is the main build with L7; "as drawn" adds a
joint planned again with the members named but not laid out where the
file draws them (and the bolts already there found wherever the
structure lies); "L8" adds the partners' bolts kept.

| | before | as drawn | L8 |
|---|---|---|---|
| joints laid out whole | 34 024 (52.5 %) | 34 560 (53.4 %) | 34 515 (53.3 %) |
| member ends laid out | 123 412 (69.4 %) | 126 350 (70.7 %) | 126 362 (70.1 %) |
| plates written | 69 154 | 70 860 | 70 722 |
| … their steel (the bill of materials, 73 towers) | 111.8 t | 116.1 t | 115.8 t |
| bolts (the bill of materials) | 230 566 | 235 201 | 235 797 |
| plates' holding groups checked | 21 042 | 20 610 | 20 797 |
| plates whose holding is not checked | 21 270 | 21 759 | 20 973 |
| shifts written | 2 112 | 2 295 | 2 314 |
| joints that do not fit, as given / as assumed | 35 / 12 906 | 35 / 12 877 | 42 / 12 883 |
| a run again identical | 78 of 78 | 78 of 78 | 78 of 78 |
| time per tower, median (six towers, back to back, twice) | 30 s | 41 s | 45 s |

(The share of ends is of the ends the plan asks about; L8 asks about more
— an end left for a partner's bolts is now one the plan names, before it
was taken back after writing: 178 608 → 180 314.)

The member ends left at writing, by the record's reasons:

| | before | as drawn | L8 |
|---|---|---|---|
| the plan: its plate into steel | 6 380 | 4 681 | 4 446 |
| a plate into steel | 3 117 | 2 272 | 2 326 |
| a member left as it is no longer fitting | 1 734 | 1 379 | 152 |
| steel into steel | 1 562 | 962 | 942 |
| a nut into a plate | 1 204 | 1 051 | 1 073 |
| a head into a plate | 1 128 | 701 | 681 |
| a plate's own bolts outside its outline | 228 | 37 | 39 |
| holes overlapping, bolts beyond a member's end | 249 | 100 | 79 |

- **As drawn**: per joint 561 more joints laid out whole, 25 fewer; about
  2 900 more ends, 1 700 more plates with them. The bent flats' bolts off
  their flat (L6's question 7) fall from 228 to 37 ends; every kind of
  clash after writing falls, most the plates into steel (planned and after
  writing) and steel into steel. Slower: the joints with such members are
  worked out and checked once more.
- **The partners' bolts**: the members left as they are no longer fitting
  fall by nine tenths (1 379 → 152; the rest not traced yet — an end off
  its flange or leaving over the heel is not asked in the plan); about as many ends
  on 138 fewer plates; 45 fewer joints whole (32 won, 77 lost: the end now
  left in the plan, the joint planned around it); plates whose holding is
  not checked fall by 786. The seven joints more not fitting as given are
  one joint repeated on seven towers of one type (above).

## Measured (L9, 2026-11-21)

On the same 78 private tower files and settings as L8, with the bundled
code plugin found. "Before" is the main build with L8; "plane" adds a
plate's plane read from its whole outline; "as written" adds an end on a
plate seated where the plate's member is drawn and the welded plates' flat
plates planned as written; "L9" adds a flat plate's clashes after writing
owned by its welded plates' members and the holding bolts on plates
stopping short of the work point (and the speed, which changes no number:
the written files of all 78 towers the same byte for byte).

| | before | plane | as written | L9 |
|---|---|---|---|---|
| joints laid out whole | 34 515 (53.3 %) | 35 435 (54.7 %) | 36 406 (56.2 %) | 36 130 (55.8 %) |
| member ends laid out | 126 362 (70.1 %) | 128 561 (71.3 %) | 129 270 (71.6 %) | 128 092 (71.0 %) |
| plates written | 70 722 | 72 063 | 70 940 | 69 295 |
| … their steel (the bill of materials, 72 towers) | 115.8 t | 121.3 t | 122.4 t | 120.6 t |
| bolts (the bill of materials) | 235 797 | 242 698 | 245 161 | 244 497 |
| plates' holding groups checked | 20 797 | 21 520 | 21 908 | 22 443 |
| plates whose holding is not checked | 20 973 | 21 733 | 22 003 | 21 049 |
| shifts written | 2 314 | 2 349 | 2 379 | 2 412 |
| joints that do not fit, as given / as assumed | 42 / 12 883 | 50 / 12 567 | 51 / 11 576 | 53 / 11 633 |
| a run again identical | 78 of 78 | 78 of 78 | 78 of 78 | 78 of 78 |

The member ends left at writing, by the record's reasons:

| | before | plane | as written | L9 |
|---|---|---|---|---|
| the plan: its plate into steel | 4 446 | 4 206 | 4 049 | 4 051 |
| a plate into steel | 2 326 | 2 300 | 1 410 | 1 517 |
| a nut into a plate | 1 073 | 788 | 785 | 776 |
| a head into a plate | 681 | 19 | 19 | 19 |
| steel into steel | 942 | 777 | 518 | 479 |
| a member left as it is no longer fitting | 152 | 158 | 147 | 131 |
| a plate's own bolts outside its outline | 39 | 25 | 69 | 24 |
| holes overlapping, bolts beyond a member's end | 79 | 81 | 67 | 55 |

- **The plane**: 920 more joints laid out whole, 2 200 more ends; the
  heads against plates after writing all but gone (681 → 19), the nuts a
  quarter fewer; "does not fit, as assumed" 316 fewer (the joint checks
  read the plates in their planes too). Eight joints more not fitting as
  given: the mirrored twins of two joints known since L8 (now laid out on
  both sides of the tower), said by the joint checks.
- **As written**: 971 more joints whole, about 700 more ends on 1 100 fewer
  plates; the plates into steel after writing 2 300 → 1 410, steel into
  steel 777 → 518, "does not fit, as assumed" 991 fewer. The plates' own
  bolts outside their outline rise (25 → 69): holding bolts on flat plates
  now kept whose outline, kept to their seams, leaves them out — next.
- **L9**: owning a flat plate's clashes after writing takes back ends
  that were laid out with such a clash written unsaid (the most of the
  1 178 fewer ends; the plates into steel after writing count them now,
  1 410 → 1 517); the short plates' holding bolts, measured alone on six
  towers: holding groups checked 1 747 → 1 835, plates whose holding is not
  checked 1 624 → 1 558, for 3 fewer joints whole and 18 fewer ends (of
  9 537).

The time per tower (the layout alone, six towers — every 13th —, two at
a time, back to back, twice; nothing else running, load 3 to 8; seconds,
sorted):

| | first | second | median | largest |
|---|---|---|---|---|
| before (L8) | 4.4 39.8 45.8 46.0 46.9 49.9 | 4.4 43.6 44.4 44.5 46.8 49.9 | 45.9 / 44.5 | 49.9 |
| L9 without the speed | 4.5 36.8 40.6 44.3 45.2 45.2 | 4.4 36.8 40.7 44.4 45.1 45.1 | 42.5 / 42.5 | 45.2 |
| L9 | 3.8 29.1 32.3 33.5 34.3 34.5 | 3.9 29.1 32.3 33.7 34.2 34.6 | 32.9 / 33.0 | 34.6 |

## Measured (L11, 2026-11-21)

On the same 78 private tower files and settings as L10, with the bundled
code plugin found. "L10" is the main build before; "L11" adds one plate per
plane and both faces of one plate (on in a run) and the run's guard; the
end moved to pass the flange on a plate is off in a run (below).

| | L10 | L11 |
|---|---|---|
| joints laid out whole | 35 687 (55.1 %) | 35 656 (55.1 %) |
| member ends laid out / candidates | 130 329 / 183 541 (71.0 %) | 130 097 / 183 476 (70.9 %) |
| plates written | 70 140 | 67 532 |
| one plate per plane (pairs) / ends on a plate's back | – | 822 / 755 |
| shifts written | 2 675 | 2 744 |
| members left after the clash rounds | 9 438 | 9 485 |
| plates whose holding is not checked / holding groups | 21 394 / 23 340 | 21 195 / 22 238 |
| joints that do not fit, as given / as assumed | 48 / 11 461 | 48 / 11 552 |
| a run again identical | 78 of 78 | 78 of 78 |

Joint by joint (each joint's ends laid out, plates, whole): 1 675 joints
better (more ends, or as many on fewer plates, or newly whole), 240 worse
(fewer ends, or as many on more plates, or no longer whole; 80 no longer
whole, 49 newly whole). The run's guard plans a joint again without the new
steps where it lays out fewer ends after writing than its plan without them;
the joints still worse lose an end through a change at a neighbouring joint
(a member turned or a plate grown there), which the guard of one joint does
not see — to trace next.

**The end moved to pass the flange on a plate, measured alone** on every
thirteenth tower (six): fewer ends at 11 joints, more at 8, plates +2; with
both steps 109 joints better and 28 worse, with both faces alone 99 and 15.
It is therefore off in a run and tried per joint by Solve the clashes, where
the joint's outcome after writing decides.

The time per tower (six towers, back to back, twice, nothing else running)
median 35 → 38.5 s, the largest 38 → 41 s: the plans made again without the
new steps for the guard.

**The leg-rotation check**: after Orient angles (as the measurements lay
out), 114 of 9 429 leg pieces with estimates flagged, on 22 towers — 110 of
them leg extensions' pieces Orient angles finds no faces for (±3.8° to
±4.1°), four at ±13.5° where Orient's faces say 0°; on the towers as
imported (the import's rolls, no Orient) 4 212 of 8 695.

## Two plates on one member end (L33)

(2026-11-27, with O49 stage 1b; built, in active development, not
approved yet.) **Request:** *"Also make sure the joint layout can have 2
plates if needed and shows them properly"*.

**What it is.** A second plate on the other face of an end's bolted leg,
the end between it and the plate it bolts onto (the first plate), the
end's bolts through the three: two shear planes. A plate bolted only by the
end's bolts carries no net force (statics), so the second plate is **held
by bolts of its own** through a **packing** as thick as the end's leg into
the first plate, nearer the joint than the end's steel
(`[plate.paired]`, structure file version 31).

**When Lay out joints plans it** (setting on by default): after the run,
where an end laid onto a plate (bolted by one leg, not already paired)
fails the code's check by the bolt shear at that end — the plugin's
capacity, tension or compression, governed by "bolt shear at" that joint,
with the forces of the file's own load cases (the command line: a table
with `--loads`); no load case: not weighed, said. Its plan:

1. its own bolts: the end's bolt, on the end's first gauge line, as many as
   half the end's largest force needs by the code's force one bolt passes
   in the first plate (`bolt_rules`), two at least, from the end's steel
   back towards the work point at the code's end distance and spacing;
2. each inside the first plate with the code's edge and end distance, and
   past the work point none (else not planned, said);
3. its outline: from the last own bolt's end distance to the end's last
   bolt's, across from the gauge less the edge distance to the farthest
   line's plus it — not nearer the heel than the leg's thickness and root
   radius (else it would run into the end's other leg: not planned, said);
   the first plate's thickness and steel;
4. **kept only where it measures better**: the end's force over its
   capacity falls (the plugin's capacity with the joint details taken) and
   the joint has no more clashes than without it; otherwise taken back,
   said, with the clashes it would bring in words. The end's bolts pass
   through the second plate (their head or nut on its face): not a clash
   (`clash.rs`; before 2026-11-27 they were counted, and no second plate
   was ever kept). It needs room between the end's steel and the first
   plate's own bolts onto the leg: where the end stops close to the joint,
   it runs into those bolts and is taken back (on the invented tower of
   the user guide's pictures, kept with the end stopping 260 mm from the
   work point).

**NOT ON THE SAFE SIDE for a type with extensions** (said in the run's
notes since 2026-12-24): the ends are weighed with the forces of the
structure on its own feet, as
[a plate's thickness is](#a-plates-thickness-by-the-checks-where-load-cases-exist-decision-23).

**The forces' split** — **conservative**: the first plate keeps the end's
full force in its checks (as before); the second plate and its own bolts
take half — the share each plane takes in the codes' bolt shear rule that
gives the two planes (ASCE 10-97 4.1, 4.3.2; SIA 263 Table 16 per plane);
no code read gives another split (open question). The second plate's
own bolts are checked by Lay out joints only: **NOT ON THE SAFE SIDE** in
Results' joint checks (said with the joint): (1) those bolts and SIA 263
6.2.2.5's reduction for a packing thicker than d/3 are left out there,
(2) a change of forces after the layout could overload them unseen, (3) lay
the joints out again after the forces change, or check them by hand.

**Drawn** in the 3D view, the Detail tab, the close-ups and the joint
sheets (the plate, its packing, its own bolts; the end's bolts longer by
its thickness), Joint details' sketch saying the two planes; counted in the
bill of materials (the plate, the packing, its bolts by their grip);
picking the plate or its packing selects it.

**Not built**: a second plate where one plate would be thicker than the
practice's thickest (the first plate keeps the full force, so a second
never thins it).

**Measured** on the eight private towers (one vertical case; kept
privately): see O49 stage 1b in the roadmap.


**Question 76 traced (2026-12-10).** The 67 ends refused because their
line would be pulled into the face beyond decision 46's 2° lie on a
flange's outer face, 2–10° off. The turned flat is built for ends on the
inner face leaving over the heel (and, with question 69's form, the
back away over the heel): it does not reach them, and with question
69's form on only 2 of their joints are whole. Their words name only
the first form refused (the welded plate), so why the plate bent by
their few degrees is not taken is not known yet (open question 81).
Nothing built.

**Question 75 traced (2026-12-10).** Of the 45 joints whose ends lie at
most 10° off with their outstanding leg towards the flange and no form's
words, 18 are whole with question 69's form on (built, off by default,
held off by question 71's rule until question 79 is settled), and of the
39 refused by decision 46's 2° another 15; the other 27 of the 45 name
only the welded plate refused (22) or a bent plate whose flat runs into
a part (10 words). The trace points to question 69's form; nothing new
built (open question 82).
### The second plate's room and the joint's bolt size (O49 stage 1c)

Built 2026-11-27, in active development, not approved yet (the decisions of that day to O49 stage 1b's question 4, and *"for the bolts
please try to use the same ones for a joint"*).

- **Where its own bolts lie**, tried in this order, each kept only where
  the end's usage falls and its joint has no more clashes (one round of
  the step each; each end said with what was tried and why not): (1) its
  own bolts on the end's gauge line nearer the joint than the end's steel
  (as L33 was built) — not where any other bolt of the first plate falls
  within it; (2) **the first plate's leg bolts as its own** where they
  fall within it: the leg bolts toward the joint (on the first plate's
  other face, clear of the end's steel and its other leg; as many as half
  the end's force needs by the code's force one bolt passes), the plate
  grown round every leg bolt that then falls within it (another member's
  bolt there: refused) — one bolt group through the leg, the first plate,
  the packing and the second plate, their grip through all four, drawn
  once; (3) its own bolts **beside the end's**, past the end's leg's toe
  (the plate stopped short of the leg bolts), the packing alongside the
  end from its toe on. Every placement: inside the first plate with the
  code's distances, its corners inside it, clear of the end's other leg.
  No file format change (version 31): leg bolts shared are found where a
  second plate's own bolt lies on one (within a quarter of a diameter
  across the bolts' axis).
- **The packing's outline** is the second plate's own where the end's leg
  is not (toward the joint from the end's steel, or past its toe), so its
  edges keep the distances the plate's do (before: 1.5 bolt diameters
  round its bolts, below SIA 263 Table 17's e_1 for an M16).
- **Its own bolts are the joint's bolt size**: the end's, or the leg's
  where it shares them.
- **Provisional bolts at the joint's size** (`bolt_sizes::joint_size`): a
  member end without bolts of its own gets the layout's provisional bolts
  (its class's preset, the practice's picked bolt) at the joint's size
  where the joint's ends with bolts have one diameter — the preset's count
  and lines kept, its pitch and end distance left to the code's rules for
  that bolt; said in the bolts' words. A plate's own holding bolts already
  take the bolts of the member they bolt it onto.
- **What stays mixed is listed** (`bolt_sizes::mixed_note`): after every
  run, the joints asked whose bolts are of several sizes (members' own,
  laid-out ends', plates' own), in the run's notes (the first 20, then how
  many more).
- **Measured** (eight private towers, kept privately; every bolt's shear
  capacity divided by four, one vertical case, `--loads`): 20 ends laid
  onto a plate weighed, none failing by its bolt shear at that end (the
  towers' ends are mostly lapped directly), so no second plate and none of
  the new rooms needed there; about 1 980 s of CPU time for the eight, as
  stage 1b's run (1 978 s); 2 970 joints listed with mixed bolt sizes (the
  towers as built). The rooms are shown on the invented tower of the user
  guide (the first plate's three leg bolts shared, 133 % to 67 %, no clash)
  and checked by validation `structsize-005`.
