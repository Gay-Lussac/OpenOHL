# Joint details (towers)

A lattice tower's or a portal's **joints in detail**: how each member end
is held at its joint — onto what, which leg bolted, the bolts, gauges,
pitch and distances —, the gusset plates, welds and splice covers, and
the checks of the joints after a run. The panels and windows of this
page are in OHL-Structure's **Design** menu; they need a tower at
level 3 (every member with a cross-section, a supported joint). Built,
in active development (not approved yet); how they came about:
[Joint details of towers](../development/joint-details.md).

**Geometry › Structure kind ›** lattice tower, portal, pole or other (the
menu stays open). A lattice tower or a portal has joint details; a pole
its Pole panels. One undo step; nothing is deleted: when a tower with
connections becomes a pole, the message says how many connections and
plates stay in the file, not shown.

| Window or panel | Opened from | What it does | Its section |
|---|---|---|---|
| **Joint details** | Design › Joint details; a joint selected; the Edit tool on a joint | one joint: its member ends, how each is held, its bolts, plates, welds, problems and checks | [below](#joint-details) |
| **Member details** | Design › Member details; a member selected | one member: its roll, its two ends, its capacities worked out live | [below](#member-details) |
| **Detail view** | View › Detail view; opened with Joint or Member details | the joint drawn (close-up, face view) or the member laid flat, with its own tools | [below](#the-detail-view) |
| **Orient angles** | Design › Orient angles… | the legs, chords and bracing of a tower without member orientations turned as built | [Orient angles](joint-layout.md#orient-angles) |
| **Bolt grade** | Design › Bolt grade… | a grade (its strengths) for the bolts of the members picked, a group or the tower | [Bolt grade](bolt-grade.md) |
| **Lay out joints** | Design › Lay out joints… (its one entry; the joints picked are ticked) | every member end placed so that it fits, with a preview, Apply as one undo step | [Lay out joints](joint-layout.md#lay-out-joints) |
| **Detailing practice** | Design › Detailing practice… | the shop's practice the layout follows (welded plates, plate thicknesses, faces) | [Detailing practice](detailing-practice.md) |
| **Review the joints left** | Design › Review the joints left… | the joints the layout did not lay out whole, by reason, ticked when reviewed | [Review the joints left](joint-review.md) |
| **Solve the clashes** | Joint details › Solve the clashes… | the joint's best whole solution, before and after, applied in one click | [Solve the clashes](joint-layout.md#solve-the-clashes) |
| **Use this detail at other joints** | Joint details › Use this detail at other joints… | the joint's connections, plates and bolts at its mirror images and at the same joint of other widths | [Use this detail…](joint-layout.md#use-this-detail-at-other-joints) |
| **Continuous members** | Design › Continuous members… | the pairs of members running on through a joint as one part | [Continuous members](structure-design.md#continuous-members) |

How the checks work: [Gusset plates and their welds](../theory/joint-plates.md),
[Joint bolt groups and the leg's bearing](../theory/joint-groups.md),
[Lap joints, covers and continuous members](../theory/joint-laps-splices.md),
[Estimated eccentricities](../theory/estimated-eccentricities.md); how the
layout places them: [Joint layout](../theory/joint-layout.md).

## Joint details

**Design › Joint details** shows the joint selected last (in the 3D
view, the Joints table, or picked in its list; the Detail view follows
the selection even when the panel is behind another tab; each joint with
how complete its details are, in its colour): its drawing in the
**Detail view**, a tab on top of the 3D view (2026-11-04: two panes by
default; View › Detail view shows or hides it, a right-click on a joint
or member: **Open in the Detail view**; no window over the view; **‹ 3D
view** above the drawing brings the 3D view back), and its tables in
**Joint details**, in front on the left with the other text and edit
panels (Member details for a member). Joint or Member details found in a
pane with a view are moved to the left when next opened; elsewhere they
stay where you put them.

![Joint details on joint N2 of an invented angle tower: the joint chosen with its completeness, its group, how the members are checked, the two folding drawings, the connections table with a row per member end and its buttons](../images/structure-app/structure-joint-details.png)

### The panel, control by control

The panel's controls, top to bottom as the panel draws them (12, then
14 per member end, counted from the rendered panel):

| Control | Unit, choices, default | What it does, what changes in the results |
|---|---|---|
| **Joint details: user guide ↗** | — | this section |
| **Joint ▾** | the joints of the tower, each in the colour of how complete it is; default the one selected last | the joint shown here and in the Detail view; beside it how many member ends and how complete (*given*, *partly assumed*, …) |
| *Group …*, *Members checked …* **(why?)** | — | the joint's group (leg running on, bracing, all in a flange's plane …) and whether the last run takes its details (the simple form leaves them out; the hover says why) |
| **Solve the clashes…** | — | opens [Solve the clashes](joint-layout.md#solve-the-clashes) for this joint; beside it the clashes by kind (*2 steel, 2 bolt*) |
| **▸ Problems (n)** | closed | the joint's problems by kind, each once ([below](#problems)) |
| *Laid out automatically*, *Needs a hand detail* | — | what [Lay out joints](joint-layout.md#lay-out-joints) set at this joint, or why it left it (Design › Lay out joints… opens with the joint picked ticked) |
| **Use this detail at other joints…** | — | the window [Use this detail at other joints](joint-layout.md#use-this-detail-at-other-joints) (its mirror images, and other widths of the body) |
| **+ Plate** | — | a gusset plate at the joint, the members bolting onto it chosen ([Defining the joints](#defining-the-joints)) |
| **Make a welded plate for every member** | — | one welded plate made of a plate per member ([Each leg onto its own plate](#each-leg-onto-its-own-plate)) |
| **+ Splice** | — | a splice of the leg running on through the joint ([Lap joints, double covers, continuous members](#lap-joints-double-covers-continuous-members)) |
| **▸ What the values mean** | open the first time | the leg bolted seen flat with each column dimensioned ([below](#what-the-values-mean)) |
| **▸ How member ends meet** | closed | the member ends in section: nested (Face), a double cover splice (+ Splice), continuous (Held); hover a name: what it is |
| Per member end: **Held ▾**, **Onto ▾**, **Face ▾**, **Leg ▾** | bolted, welded, …; the member or plate; inside or outside; long, short, both | how it is held, onto what, on which face of what it bolts onto, the leg bolted ([The connections table](#the-connections-table)); a value given turns blue → black, its source in its colour |
| Per member end: **Bolts** button | *n × M16 8.8*, or — | the bolt layout form above the table: library bolt or typed, count, diameter, hole, grade, gauge lines and gauges, pitch, end and edge distance ([Defining the joints](#defining-the-joints)) |
| Per member end, further right (scroll): **Planes ▾**, **Eccentric ▾**, **Restrained ▾**, then **Gauge mm**, **Pitch mm**, **End dist. mm**, **Edge dist. mm**, **Ecc. e mm**, **Steel stops mm**, **Shift mm** | mm; empty: the member's or worked out | the values of [What the values mean](#what-the-values-mean): a value typed is given at that end; right-click (or *not given here*) takes it back. In the results: the bolt group's check, the end distance and edge checks, the eccentricity the member check and the analysis take |

The values' sources and the end's rules: [The connections
table](#the-connections-table); what the checks make of them: [Joint bolt
groups](../theory/joint-groups.md), [Gusset plates and their
welds](../theory/joint-plates.md).

### What the values mean

**What the values mean** (2026-11-04; built, in active development, not
approved yet), a folding section right above the connections table
(open the first time; then it stays open or folded as you leave
it): the leg bolted of an angle seen flat, each value of the table
dimensioned and named as its column is — the hover of a name says what
it is, in the same words as the column's hover. With a bolt picked
(Edit in the Detail view), that member end's values are written beside
the names. As wide as the panel (narrower than 480 points: scrolled).
Where that end's bolts shear in two planes or more (between two plates,
or a built-up member's two angles on both faces of a plate), it says so
under the leg ("2 shear planes: between plates G1 and G1b"), the second
plate's outline dashed over the bolts (2026-11-27; built, in active
development, not approved yet; see
[Two plates on one end](joint-layout.md#two-plates-on-one-end)).

![The bolted leg of an angle seen flat, from its heel to its edge: the
gauge from the heel to the gauge line, the edge distance from it to the
leg's edge, the pitch between bolts, the end distance from the last bolt
to the member's end, the eccentricity e from the axis (the centroid
line) to the gauge line, where the steel stops from the work point, and
the shift of the axis beside the work point towards what the member
bolts onto; a second gauge line
faint](../images/joint-details/joint-values.svg)

![What the values mean with a bolt of D1 picked on an invented tower: D1's values written beside the names, and under the leg "2 shear planes: between plates G1 and G1b"](../images/structure-tools/two-plates-sketch.png)

- **Lines**: the gauge lines, rows of bolts along the leg, each at its
  own gauge from the heel (one to three; every second line staggered
  by half a pitch).
- **Gauge mm**: across the leg bolted, from its **heel** (the angle's
  corner) to the gauge line (the first line).
- **Pitch mm**: along a gauge line, from one bolt to the next.
- **End dist. mm**: along the member, from the **member's end** (where
  its steel stops) to the first bolt.
- **Edge dist. mm**: across the leg, from the gauge line (the outer
  one) to the **leg's edge** (its toe).
- **Ecc. e mm**: the eccentricity, across the leg, from the member's
  **axis** (its centroid line) to the gauge line.
- **Steel stops mm**: along the axis, from the **work point** to the
  member's end (worked out so it fits); the axis still runs to the work
  point.
- **Shift mm**: the member's end moved sideways to fit (+ towards what
  it bolts onto): its axis, and its force, pass beside the work point —
  an eccentricity the analysis takes.

The columns were **End mm**, **Edge mm**, **e mm** and **Stops mm**
before 2026-11-04 (the same values).

### The connections table

**The connections table**, one row per member end: the member (click:
select it), its end (i or j), class, the face it lies in, its angle to
the member it bolts onto (or the joint's leg), how it is held, onto
what, the leg bolted, the bolts, gauge lines, gauges, pitch, end and
edge distance, eccentric, restrained, the eccentricity. Each value's
colour says where it comes from (its hover too):
- **given** at the member end (`[[connection]]`);
- **the member's** design data, in italics (both ends alike);
- **worked out** (blue): onto the joint's leg (the members of class
  leg, else those within 30° of vertical; the largest, or the one in
  line for a leg); at an end with a connection, eccentric from one leg
  bolted (both legs: not); not restrained from one bolt, or from bolts
  onto a gusset plate only (ASCE 10-97 3.7.4.5). Whether two bolts or
  more onto a member restrain the end depends on the stiffness of the
  members at the joint (C3.7.4 (b)): the check works it out and says it
  in its results; this window leaves it not given — an end without a
  connection keeps the member's flags or the assumptions, as the check
  does; the eccentricity from the gauge and the section;
- **assumed** (orange): as the checks assume when nothing is given
  (one leg bolted, the ends eccentric, not restrained), or for the
  drawing only (gauges evenly across the leg, a pitch of three and an
  end distance of one and a half bolt diameters);
- **not given** (—).

The **gauge lines** of an end without a connection giving them come
from the **holes in one section** of the member's design data (what a
tower program's export gives, 2026-11-04): one leg bolted, a line per
hole; both legs bolted, half of them per leg (rounded up); one to three
lines, worked out, said below the table. Bolts staggered between two
lines put fewer holes in one section than there are lines: give the
gauge lines at the end then. No holes given: one line, assumed.

Above the table, a member whose **leg bolted does not lie flat** on
what it bolts onto (more than 5° off the plate's face or the flange of
the leg) is named — "N2: D1 (UA-83x52x6) bolted face 90° off the leg of
L1 — turn it" — with **Turn it flat**: its roll turned by the smallest
turn that lays it flat (one undo step; see **Roll** below). The other
notes on the member ends follow.

### Defining the joints

**Defining the joints** (stage 3, 2026-11-02). Every value of the
connections table is edited in place and given at that member end: a
list (held, onto — the members meeting there and the joint's plates —,
leg, gauge lines, eccentric, restrained) or a length typed in mm (the
first gauge, pitch, end and edge distance, eccentricity; `30`, `30 mm`
or `0.03 m`). **Not given here** in a list, or right-click a typed
value, clears it: back to the member's design data or what is worked
out. Each change is one undo step.

- **Bolts** (click the bolts of a row, or its **…** menu › Bolt layout):
  the bolt layout form above the table (no window) — a **bolt of the
  bolt libraries** (its diameter, hole and grade the library's; only its
  id is written) or one typed here, how many, diameter, hole, grade, one to
  three gauge lines (2: the second staggered by half a pitch; 3: the middle
  one) and their gauges, pitch,
  end and edge distance, starting from what the row shows. A bolt typed here,
  or one to which the library gives no strength, has none of its own: the form
  says that the check takes that of the member's own bolts. Not where its grade
  is another than theirs (2026-12-26; built, in active development, not
  approved yet): the shear of these bolts is then not checked, NOT ON THE SAFE
  SIDE, unless their grade is at least as strong (the member's strength then
  stands for theirs, with their own size, said), until you choose a library
  bolt that gives its strength or set the members'
  [bolt grade](bolt-grade.md). Bolts of another diameter whose grade is not
  given either are checked with the member's strength, NOT ON THE SAFE SIDE:
  they may be weaker. Shear planes
  written in the file by hand stay when another bolt is chosen
  (2026-12-25). It says how
  far the bolts reach along the member and what does not fit the leg (a
  gauge beyond the leg less the edge distance, a pitch no larger than the
  bolt). The layout is checked against the design code's minimum
  distances (its plugin's), else against the structure's default
  minimums (Design › Member cross-sections), said as *default minimum, assumed, not a
  code's*. **Apply** writes them all at that end (bolt points given
  before go).
- A row's **…** menu: **Clear this end**; **Same on every end of group
  …** / **of class …** (what is given here on both ends of every member
  of the same group or class, what they bolt onto kept); **Save as a
  preset…** and **Apply a preset**.
- **Use this detail at other joints…**: this joint's connections, plates
  and bolts at the other joints of its kind — its mirror images, and the
  same joint at other widths of the body. A list says first at each joint
  whether it fits and what is worked out again there; one undo step
  ([Use this detail at other joints](joint-layout.md#use-this-detail-at-other-joints)).
- **+ Plate** (2026-11-03): a gusset plate at the joint, on the joint's
  leg (10 mm to start: type its thickness); a joint may have several.
  The plates table gives each one's **Welded to** (a menu with a box per
  other plate of the joint — it stays open on a tick; each tick one undo
  step), thickness, material and the members bolted onto it (Onto); its
  id shows its properties above the table; 🗑 removes it (what bolted
  onto it: not given any more; the plates welded to it no longer name
  it).
- A **welded plate** (2026-11-04) is several plates **welded together**
  so that every member bolting onto the joint reaches one of them — not a
  plate of its own kind. **Make a welded plate for every member** builds
  it: one plate per plane the members arriving lie in with the joint's
  leg (within 10°; the legs themselves, modelling members, members held
  otherwise than bolted and splices in line with the leg left out, said),
  each member bolted onto the plate of its plane, each plate welded to
  the ones before it, the plates' outlines worked out round their bolts
  with the design code's end and edge distances in the plate (as for any
  plate without an outline); the joint's plates before are replaced (one
  undo step; its hover lists the plates it will make). The thickness is
  the largest of the joint's plates, at least 10 mm. Two plates of a
  welded plate that do not meet are said. The members bolt onto the
  plates of a welded plate as onto any plate. A file of
  2026-11-03 with `kind = "welded"` plates (then: welded onto the leg)
  reads those plates of a joint as one welded plate (one alone: a plate),
  said under the table, and written as `welded_to` at the next welding
  change.
- **Welds** (2026-11-04): under the plates table a row per pair of
  plates welded to each other — its **kind** (fillet, full penetration),
  its **size a** (the fillet's throat, mm; empty: not given, the weld not
  checked) and its **length** (mm; empty: the seam's length where the
  plates meet, shown in grey as worked out — one side; give the whole
  length, both sides together, when welded on both). Each change is one
  undo step, written as `[[plate.weld]]`; a plate's box (a plate picked)
  has its own welds' rows. The seam's label (`a6 × 220`) is drawn in the
  close-up and the face view.
  Its **sides** (2026-11-25, built, in active development): *not known*,
  *1 (one side)* — one fillet on one side of the plate — or *2 (both
  sides)* — a fillet on each side, the length given both together (each
  fillet half of it; empty, each the seam's length). Two fillets take a
  moment about the seam as a couple across the plate; one fillet is bent
  across, its root opened, and the check says SIA 263 6.3.6.5 asks such a
  fillet to be avoided; *not known* checks the worse of the two (on the
  safe side). Written as `sides` (the file then version 28); the label
  then reads `a6 × 220, 2 sides` ([theory](../theory/joint-plates.md#a-welds-sides-j7b)).

### The checks of the last run

- **Plate checks** (2026-11-04): after a run (Results › Run), Joint
  details lists the joint's plate checks — per plate each member's bolts
  in it and each weld — with the usage in the case shown, the largest
  over the cases and its case, and what governs with its clause;
  **Each check in case …** opens every check and what was assumed (in a
  scroll box). The 3D view's results mark each joint with plates by its
  worst usage, as the members (orange from 90 %, red above 100 %), and
  the structure report has a table of them. By the structure's capacity
  method: ASCE 10-97 (bearing 4.4, block shear Eq. 3.10-1 applied to the
  plate, net section 3.10.1, distances 4.5; no weld rule in the standard:
  welds not checked, said) or SIA 263 (bearing (76), net and block shear
  (82), (83), sections (38), (39), Table 17's distances, fillet welds
  (87), (88)) — each its bundled plugin's joint check since 2026-11-18,
  with the structure's parameter file for it (the panel shows each part's
  governing check; a weld ASCE 10-97 does not check reads NOT CHECKED, NOT
  ON THE SAFE SIDE); the simple check checks neither. A plate in compression
  (2026-11-18): checked as a strut of Whitmore's width over its free length
  (to the nearest bolt of a leg on it — since 2026-11-29, decision 22, or
  of the plate's own holding bolts, said in the row — else its edge),
  K = 2, by the code's column curve — an assumption on the safe side, said
  in the check's name; one bolt, or no free length known: not checked,
  said NOT ON THE SAFE SIDE
  ([theory](../theory/joint-plates.md#a-plate-in-compression-an-assumption)).
  A bent plate's **bend** is a row of its own; since 2026-11-29 (decision
  21) the eccentricity of a single angle bolted by one leg is taken on
  the plate only up to its yield, the rest in the member: such a row
  shows at least 100 % *(at yield)* with both numbers and is marked NOT
  ON THE SAFE SIDE with its three parts
  ([theory](../theory/joint-layout.md#the-bend-rows-eccentricity-on-the-plate-up-to-its-yield-the-rest-in-the-member-decision-21)). A frame member's end shear and moments at its bolts are taken
  with its axial force (2026-11-18; a force square to the plate pulls on
  the bolts: bolts in tension not checked, said). Every assumption is on
  the theory page
  [Gusset plates and their welds](../theory/joint-plates.md).
- **Joint checks** (2026-11-19, in active development, not approved
  yet): the same list (now **Joint checks (the last run)**) also has the
  checks of the joint itself, for a tower at level 3 or more checked by a
  design code: **a plate's bolts onto the leg holding it** (the leg bolted
  onto the plate carrying the other members' forces on it together, with
  their moment about its bolts) and **the bolts onto a member** at the
  joint — its bearing under every bolt through it, the forces of every
  member and plate on one bolt added (*Plate / member* shows the plate or
  the member, *Part* "its bolts onto L1" or "the bolts onto it (its
  bearing)"). What governs names the most loaded bolt, what it carries,
  its force and the check with its clause. **Usage of the joint** above
  the table is the largest of all its checks over the cases; the 3D view
  colours each joint by it and the structure report lists it per joint
  (*Joints — usage per joint*). A plate the joint's leg does not bolt
  onto reads NOT CHECKED, NOT ON THE SAFE SIDE (how it is held is not
  given, so a failure of the bolts holding it would not be found; give its
  own bolts onto the leg, `[plate.leg_bolts]`). Since 2026-12-04 a
  steep hanger or post of class bracing, redundant or crossing is not
  taken for the joint's leg by these checks: the ends bolted onto it are
  added to its own end bolts (*its end bolts with … laid onto it*), and
  a plate that only such a member's end would hold reads NOT CHECKED,
  NOT ON THE SAFE SIDE: *plate … is held by nothing* — give the plate
  bolts of its own onto the member it lies on. How the forces are gathered and each code's rules:
  [Joint bolt groups and the leg's bearing](../theory/joint-groups.md).
- **Since 2026-11-22** (in active development, not approved yet): where
  an end is bolted onto a member that **ends** at the joint (the joint
  layout lays a plan member onto a horizontal's level leg, say), that
  member's own end bolts carry the end's force with its own: the bolt
  groups follow the force through, and the joint has a row *Part* "its end
  bolts with P1 laid onto it" (each bolt's shear and the member's bearing
  under it, onto a plate the plate's too). Since the decision of the
  same day, a row *Part* "its own steel at its end bolts with P1 laid onto
  it" checks that member's net section and block shear there (its tension
  capacity by the design code's plugin against the larger of its own force
  and the resultant with the others'), and a plate's own checks under
  those bolts take that force too — a resultant turned more than 15° off
  the member's line said NOT ON THE SAFE SIDE on the plate's row (the plate
  checks take the force along the member, so a plate loaded across can
  fail sooner than shown; not covered yet). How:
  [the force through a member's own end bolts](../theory/joint-groups.md#the-force-through-a-members-own-end-bolts-l14).
- **Since 2026-11-19** (in active development, not approved yet):
  - **Bolts in tension** are checked with their prying: where a member's
    force or moment pulls the plies apart, each bolt's pull, the prying of
    the flanges it bends, the bolt in tension and in shear and tension
    together by the code, and each flange's bending. What governs names
    it ("bolt tension: pull … kN, prying … kN …", "bolt shear and tension
    together …", "bending of L1 under the bolt's pull …"). A gusset
    plate's own prying and bending are worked out too (the decision of 2026-11-19: the plate a flange without a web, "bending of
    plate G1 under the bolt's pull …"); only where its outline or the
    members' bolts on it are not known is it said NOT ON THE SAFE SIDE
    (its bending is then not worked out; give the outline or place the
    bolts).
  - **Bolts without strengths** (an import's bolts often have only a
    diameter and a shear capacity): their tension is not checked, said
    NOT ON THE SAFE SIDE (a bolt pulled too hard would not be found). **Design › Bolt grade…** gives the bolts of the
    members picked, a group's or the whole tower a grade (SIA 263:2013
    Table 2's strengths, recorded as set by command): [Bolt
    grade](bolt-grade.md).
  - **A joint that does not fit** as given (a bolt's hole not within the
    flange it bolts onto, a holding bolt outside the plate, holes in one
    part overlapping, a bolt beyond a member's end) reads **does not fit**
    in red — in the table, above it ("The joint: does not fit as given —
    …", the usage of its parts that fit beside), as a red joint in the 3D
    view and on its own row of the report's *Joints — usage per joint*,
    counted apart — never as a usage. Correct the joint's details and run
    again. Where it does not fit only where the placements were **assumed**
    (no connection given at those ends and not laid out by the joint
    layout: the bolts placed as the joint details assume them), it reads
    **does not fit as assumed — not detailed**, in orange, counted apart
    again (the run's summary, the report) — still failing, never a pass:
    detail the joint (by hand or Design › Lay out joints…) and run again
    (the decision of 2026-11-19).
  - **A row at an end left for a hand detail** (2026-12-09, question 72;
    in active development, not approved yet): where Design › Lay out
    joints… left a member end as it was (its layout record names the
    end), the checks read that end's default drawing, which nobody
    made. Such a row keeps its usage and colour (a row failing still
    fails, the joint's usage includes it); its *Part* ends with **— left
    for a hand detail (P1)** in blue, and above the table the joint says
    **N of its rows at ends left for a hand detail (P1), counted apart**.
    The results, the report and `ohl-structure-report` count such rows
    apart. Detail the end (by hand or Lay out joints…) and run again
    ([which rows](../theory/joint-groups.md#a-row-at-an-end-left-for-a-hand-detail-question-72)).
  - **Pieces of a leg in line that are not said continuous** each end at
    the joint (on the safe side, said in the notes: "… not said
    continuous: each taken as ending at the joint"). Where they are one
    piece, make them continuous (Design › Continuous members…).
  - **A plate on a leg running on through the joint** is held by its own
    bolts onto the leg, given in the structure file under the plate:

    ```toml
    [plate.leg_bolts]
    member = "L1"     # the leg at the joint (running on: either piece)
    leg = "long"      # optional: the flange the plate lies on
    bolts = { count = 2, diameter = "16 mm", grade = "8.8" }
    bolt_points = [["-60 mm", "30 mm"], ["60 mm", "30 mm"]]
    ```

    each bolt along the member from the joint (negative: past it, on the
    piece running on) and across its flange from the heel. The plate's
    outline worked out goes round them, the bill of materials counts them
    and the joint checks take them as the plate's bolts onto the leg (a
    file with them is written at structure file version 20). There is no
    window for them yet, and the 3D view, the close-up and the IFC export
    do not draw these bolts yet: type them in the file.

### Presets

**Presets** are kept in `Connections/connection-presets.ohlcp` next to
the structure file (format `ohl-connection-presets`; a `[[preset]]`
per name with the fields of a connection but `onto` and `bolt_points`),
for every structure in the folder; a file that cannot be read is said
above the table.

### Lap joints, double covers, continuous members

**Lap joints, double covers, continuous members** (2026-11-05, stages 2
and 4 of the [proposal](../development/joint-details.md#lap-joints-double-covers-continuous-members-proposal-2026-11-05);
built, in active development, not approved yet):

- **Face** (a column of the connections table): where a member end sits
  on the member it bolts onto — **outside** (the outer face of that
  member's leg, the heel's side), **inside** (its inner face) or
  **nested** (an angle heel into heel inside the other: a lap joint, one
  shear plane). Not given: worked out from how the member is turned
  (blue), as before. A face whose outstanding leg would pass through the
  other's leg is drawn there in red and said ("turn it"). **Nested**:
  both legs of the smaller angle lie on the inner faces of the larger
  one's legs; its heel is taken as **ground to clear the larger one's
  root fillet** (not ground it would sit r (1 − 1/√2) off along the
  diagonal, said); the bolts clamp both legs; the larger runs on past the
  work point over the bolts (its **Steel stops** below 0, worked out).
  The fit is said under the table, in red when it does not fit: each leg
  at most the other's less its thickness and root radius (an angle in an
  angle only; in line and turned alike within 5°, an assumption), the end
  and edge distances of the design code kept in both parts.
- **Planes**: the shear planes per bolt, worked out from the plies the
  bolts pass through (blue; its hover says why) — one lapped or nested
  onto a member or a plate, one per cover of a splice on the leg; the
  bolts' own `shear_planes` given wins (said when it differs).
- **+ Splice** (a menu that stays open on a tick): a tick box per member
  meeting at the joint (the members in line of the same section ticked
  at first) and **Add the splice**: covers **8 mm outer and inner on both
  legs** of an angle (two shear planes; on the flat part for other
  sections), every ticked end bolted onto it (its Onto) — one undo step.
  Its box lists the covers (face, leg, thickness typed in mm, its outline
  worked out round the bolts or given; 🗑 removes one: one shear plane
  fewer on that leg; **+ inner short**… adds one back), the shear planes
  and the bolts' grip of each end onto it, and 🗑 removes the splice. A
  cover is drawn as a plate on its face of the members' legs (green):
  round the bolts on that leg with the design code's end and edge
  distances in the cover, over the legs' widths, an inner cover clear of
  the root fillet; a leg without bolts over the members' bolts on the
  other leg. The bolts clamp the leg and the inner covers, then the
  outer covers. Flat covers only for now.
- **Continuous** (in the **Held** list: "continuous into L2"): the member
  runs on through the joint into the other as one part — no cut, no
  shift, no bolts there; one solid through the joint in the close-up and
  the 3D view (no end face between them). Offered only when the two are
  in line within 1° with the same section, roll and reference; otherwise
  greyed with the reason on hover. Both ends are written (one undo step);
  "not continuous (bolted again)" or another kind takes it back.
  **Design › Continuous members…** lists every such pair at every joint
  with a tick box (ticked at first: proposed), **Tick all** / **Tick
  none**, and **Apply (n)** writes the changes on both ends of each pair
  in one undo step. Nothing is made continuous by itself or by an
  import.
- **How member ends meet**, a folding section under What the values
  mean: the three cases in section (A nested, B double cover, C
  continuous; hover a name: what it is).

  ![Three cases in section: an angle nested in a larger one with one
  shear plane; an angle's leg between an outer and an inner cover with
  two shear planes; one bar running on through the joint with no
  bolt](../images/joint-details/joint-plies.svg)

  The covers and plates are drawn in the 3D view too (Display options ›
  Profiles as placed), a misfit in red. A bolt picked with Edit in the
  Detail view says what it clamps ("Clamps 5.0 + 7.0 = 12.0 mm").

### Bolts on both legs

**Bolts on both legs** (2026-11-05; built, in active development, not
approved yet). The **Leg** column of the joint table says which surface
of an angle the bolts go through: **long**, **short** or **both** (the
two sides of the corner — a leg splice nested heel into heel, covers on
both legs). With **both** the layout is laid on each leg, the bolts
shared (the leg lying on what it bolts onto first), each leg's gauges
from its own heel; the close-up, the 3D view, the joint sheet and the
IFC export draw each bolt square to its own leg. The face view and the
member view show and edit the bolts of the leg lying on what it bolts
onto (the member view both, the other leg folded out below the heel);
the other leg's are kept as they are when those are edited (as
`other_leg_points` once the layout becomes places by hand). The check
counts the holes of both legs in one cross-section.

### Each leg onto its own plate

**Each leg onto its own plate** (2026-11-08; built, in active
development, not approved yet). With **both**, the Leg cell offers
**other leg: …**: the plate the other leg bolts onto when it is not the
same as Onto — a member bolted onto **two plates at 90°**, each leg on
one, the plates apart or welded to each other (their **Welded to**, as
for any plates; a welded plate then holds both faces of the member).
The second plate lies against the other leg and is drawn round that
leg's bolts; their grip takes its thickness; it lists the member among
**Members onto it**; and the plate checks take each plate with the
bolts on it and the member's **whole force** (on the safe side: the split
between the legs is not known; [theory](../theory/joint-plates.md)). Not given: both
legs onto Onto, as before. Set with one leg, or naming no plate there:
said, not used.

### Problems

**Problems** (2026-11-08; since 2026-11-21 grouped, with one *Solve the
clashes*; built, in active development, not approved yet). When
something at the joint does not fit — a clash of steel, a plate or a
bolt, a member nested in one it is not in line with or turned across,
too wide to nest, bolts nearer an edge or the end than the code allows in
either part, a cut given that leaves too little, an outstanding leg
through the leg it bolts onto, a bolted face off the face it lies on —
the Joint details list it under **Problems (n)**, closed until opened,
**grouped by kind with counts**, each problem said once (no button per
problem). Beside it **Solve the clashes…** works out the joint's best
whole solution on copies of the structure — the layout, its proposals at
the joint, then the fixes of what is left (the other face, a turn, the
gauge or end distance that keeps both parts' edges, nesting the other way,
lapping instead of nesting) — and applies it in one click (one undo step):
[Solve the clashes](joint-layout.md#solve-the-clashes). It never pulls
back a leg or a member running on through the joint.

### The code's distances

**The code's distances** (2026-11-03). The member view shows each end's
minimums in one line above the drawing (since 2026-11-18 named by the
code's bundled plugin, `asce10-97 of the plugin asce10: end ≥ 21 mm`; before, `ASCE 10-97: end ≥ 21 mm
(4.5.1), spacing ≥ 52 mm (4.5.2), edge ≥ 19 mm (4.5.3, Eq. 4.5-7;
sheared edge) — P 30.2 kN per bolt from the analysis`), the bolt layout
form the same with what of the layout breaks them, and both views ring
in red every bolt that breaks one (the clause on hover). The force per
bolt P is the member's largest axial force over the last analysis
(Results) shared by its bolts; without an analysis, the most one bolt
can pass by the code (on the safe side): its shear capacity, by ASCE
10-97 since 2026-11-24 the smaller of that and its bearing in the part
(1.5 f_u d t, 4.4 — the joint checks still check the bearing); without
either, the force terms are left out (said). **The spacing** (since
2026-12-25, built, in active development, not approved yet) also leaves room to tighten
the nuts, the larger of the two: "spacing ≥ 37 mm (room to tighten the nuts,
27.7 mm across their points + 9.5 mm; for strength 13 mm, 4.5.2)"
([how](../theory/member-sizing.md#the-joint-fit-limits)). So bolts laid out closer
than that are now ringed; nothing is moved. The edge (since 2026-11-26): a
member's own leg of a rolled angle profile is taken as rolled (its toe as
rolled; the smaller minimum) unless the connection says `rolled_edge =
false` — give that for a toe that is flame-cut or sheared —, a plate's
edge as sheared (the larger minimum). Change the capacity
method and the tools follow its code (the simple check has none); a
code added later brings its own minimums.

### Complete, partly assumed, and what the check takes

A joint is **complete** when every member end's condition is given, the
member's or worked out; **partly assumed** when some of it is assumed;
**no connection data** when no end has any. Below level 3 the panel
lists the members meeting at the joint only.

**What the check takes from the table** (stages 4.1 and 4.2,
2026-11-02): the ASCE 10-97 member check takes each end's **eccentric**
and **restrained** exactly as the table shows them (given, the
member's, worked out, assumed — the rules are the check's own), the two
ends together choosing its slenderness curve; and at each end the
**bolts** (count, diameter, hole, shear planes, a library bolt's shear
capacity with the threads in or out of the shear plane and its
strength), the **holes** in one section (the gauge lines) and the **leg
bolted**, for the bolt shear, bearing and net section — the weaker end
governs. The end and edge distances, the pitch, the plates' own checks
and the eccentricity's value are shown but not used yet. A member with
no connection is checked from its design data as before. In the **FE
results**, what governs a member with connections says per end where
each condition comes from (`[joints: N2 eccentric (worked out: one leg
bolted), restrained (worked out: 2 bolts onto L2); N4 …]`) and names
the end that governs (`bolt shear at N2`); the end's bolt and what is
said of its data follow (`bolt M17: in no bolt library`; the member's
bolts are taken there, with the smaller number of the two, and the member
is NOT ON THE SAFE SIDE until the bolt is in a library or its `diameter`
is given). The run takes the bolts of the bolt libraries beside the structure (`Bolts/`).

## Member details

![Member details on diagonal D1 of an invented angle tower: the member chosen, its roll with the quarter-turn and Lay flat buttons, its two ends as rows of the connections table, its capacities worked out live](../images/structure-app/structure-member-details.png)

The panel's controls, top to bottom as the panel draws them (7, then
the two ends' rows as in Joint details):

| Control | Unit, choices, default | What it does, what changes in the results |
|---|---|---|
| **Member details: user guide ↗** | — | this section |
| **Member ▾** | the tower's members; default the one selected | the member shown; below it its cross-section, length and joints |
| **Roll** | degrees, typed (Enter); default 0 | the member turned about its axis (its `roll`, one undo step) |
| **−90°**, **+90°**, **180°** | — | a quarter turn back, on, a half turn |
| **Lay flat** | greyed with nothing it bolts onto | the smallest turn that lays its leg bolted flat on what it bolts onto (hover: each end's angle off) |
| **Resistance** (a frame) | — | the capacities worked out live by the structure's capacity method, what governs, KL/r, the usage under the last run's forces (below) |
| The two ends: **Held ▾**, **Onto ▾**, **Face ▾**, **Leg ▾**, **Bolts**, … | as in Joint details | the same `[[connection]]` values as the joints' rows ([The connections table](#the-connections-table)) |

**Design › Member details** (2026-11-02) shows a tower's member — the
one selected (the Edit tool opens it on the member clicked, once asked) or picked in
its list — from its own side:

- its **Roll** (2026-11-04: "a correction angle for the members to
  rotate them on their axis as one face need to come in contact with the
  plates"): the degrees typed (Enter), **−90°**, **+90°**, **180°** and
  **Lay flat** — the smallest turn that lays its leg bolted flat on the
  plate or the flange of the leg it bolts onto (at the end lying more
  than 5° off, else the first; a further 180° turns the outstanding leg
  the other way; its hover gives each end's angle off). Each one undo
  step, written as the member's `roll` (with an `orientation`, a turn
  after it). The same control is in the Detail view above a member and
  in the member's Inspector. **The roll turns the member's axes for the
  analysis too**: its bending axes (y, z) and so its stiffness in a
  frame, its member wind and the exports; a truss's axial force does not
  change. Members brought in from another program sometimes lie a
  quarter turn off: Joint details names them;
- its **two ends as rows of the connections table** (the joint at each
  end first): the same `[[connection]]` data the joints show and edit, so
  bolts, gauges, pitch, holes set here are the joint's, and the reverse;
  the bolt layout form and presets as in Joint details;
- its **resistance worked out live** (by the structure's design code,
  as the check works it out — each a plugin's since 2026-11-18: ASCE
  10-97 the bundled plugin `asce10`, SIA 263:2013 the bundled plugin
  `sia263`, another plugin's method — its title naming it, with the
  structure's parameter file for the plugin, `Plugins/<plugin>.toml`
  beside it, as a run takes it — worked out again when only that file
  changes, 2026-11-18; a plugin without capacities says why; the
  simple check, no design code: ASCE 10-97's as an aid, said): the tension and compression capacities and what governs each
  (the net section, the bolts' shear or bearing at an end, KL/r), KL/r,
  a slenderness beyond its class's limit, where each end's conditions
  come from and what was assumed — recomputed on every change; and the
  **usage** under the last FE run's largest tension and compression
  (Results › Run first: the bolts and holes do not change the forces,
  so the usage follows each change too; theory: [Member
  usage](../theory/structures-fe.md#member-usage), [Member capacity
  methods](../theory/structures-fe.md#member-capacity-methods), [The
  force through a member's own end bolts](../theory/joint-groups.md#the-force-through-a-members-own-end-bolts-l14));
- in the **Detail view**, its **leg bolted laid flat**: both ends (the
  middle broken out when long), the heel's edge below, the holes and
  their bolts (orange where their place is partly assumed), each end's
  end distance, pitch and gauge. A member with no single leg to lay
  flat — a built-up section (each of its parts drawn), an I or H, a
  tube — is drawn **from the side** instead (since 2026-11-10): its
  steel from where it stops at one end to where it stops at the other,
  its work line and work points, and its cross-section beside it. The
  holes and bolts laid flat, and the tools that place them, are for
  single angles only.

## The Detail view

The **Detail view** draws the joint of Joint details — as a **close-up**
or a **face view** — or the member of Member details laid flat. It is a
tab on top of the 3D view (View › Detail view shows or hides it; a
right-click on a joint or member: **Open in the Detail view**; **‹ 3D
view** above the drawing brings the 3D view back). It follows the
selection, also while Joint details is behind another tab. What is drawn
is what the checks take: the plates' outlines as cut ([A plate's outline
as cut](../theory/joint-plates.md#a-plates-outline-as-cut)), an end's
shift off the work point ([Eccentric member
ends](../theory/structures-fe.md#eccentric-member-ends-rigid-end-offsets)),
the code's distances ([The distances along a bolt's
force](../theory/joint-groups.md#the-distances-along-a-bolts-force)).

![The Detail view's close-up of joint N2: the members cut a little beyond the joint as their cross-sections, the bolts through the legs bolted, the controls above the drawing and the tools below it](../images/structure-app/structure-detail-view-close-up.png)

![The Detail view's face view of joint N2: the members' outlines square to the face, the gauge lines, the bolts with their end distances and pitch dimensioned, a label per member](../images/structure-app/structure-detail-view-face.png)

The controls above the drawing, as the view draws them (close-up 6,
face view 8, member 10, and the six tool slots below the drawing):

| Control | Choices, default | What it does |
|---|---|---|
| **Detail view: user guide ↗** | — | this section |
| **‹ 3D view** | — | the 3D view in front again |
| **Joint n** · **Close-up** · **Face view** | close-up first | the joint in 3D: drag to turn it, scroll to zoom ([Close-up](#close-up)); or the joint square to a face, as a shop drawing ([Face view](#face-view)) |
| **Reset view** (close-up) | — | the close-up's first view again |
| **face ▾** (face view) | the faces the joint's members lie in (*face y+* …) | the face drawn, seen from outside |
| **Save as SVG…**, **Save as PDF…** (face view) | — | the face view on an A4 sheet, scaled to fit (asks where) |
| **‹ Joint n** (member view) | one per end | back to the joint at that end |
| **Roll** › degrees, **−90°**, **+90°**, **180°**, **Lay flat** (member view, and Rotate member) | — | as in [Member details](#member-details) |
| The tool held: its icon, name and what a click does · **User guide ↗** | Edit first | the tool's section ([The Detail view's tools](#the-detail-views-tools)) |
| Tool slots **Edit**, **Add bolt**, **Move bolt**, **Remove bolt**, **Member end**, **Rotate member** | — | hold that tool ([OHL-Structure tools](structure-tools.md#the-detail-views-tools)) |
| With a bolt picked (Edit): **Bolt of the library ▾** and its values | the bolt libraries beside the structure | that end's bolts changed to the library's (one undo step); **Bolt layout…**, **Remove this bolt** |

![The Detail view's member view of D1: its leg bolted laid flat with the other leg folded out below the heel, both ends with where the steel stops, the holes and bolts with end distance, pitch and gauge, the Roll row and the tools](../images/structure-app/structure-detail-view-member.png)

The **Edit** tool of the 3D view on a tower's joint or member first asks
**Open … in the Detail view?** (2026-11-03): **Open the Detail view**
shows it there, in front, with its details in front on the left;
**Stay** keeps to the Inspector (its fields, as for any other object).
When the Detail view is open already (in front, or the tab behind the 3D
view), it is not asked again: the joint or member clicked is shown there
at once, the Detail view in front, its details in front on the left
(2026-11-04).

### Close-up

**Close-up**: the members meeting there as their cross-sections (angles
with their roll, so the leg bolted shows), cut a little beyond the
joint, the bolts through the leg bolted (red; grey where their layout is
partly assumed), the plates (blue; the plates of a **welded plate**
amber, their **weld seams** red where they meet; a plate without
an outline in the file lies on the leg of the corner member, in the
face of the bolts onto it, shaped to the
corner: over the corner leg's width where the members' bolts reach
along it, over each member's bolted leg from its first bolt to its
last, and **round every bolt onto it with the design code's distances
kept from its edge** — the end distance along the member, the edge
distance across it, worked out in the plate: its own thickness and
its material's steel (else the member's), the member end's force and
bolts (ASCE 10-97 4.5, SIA 263 Table 17; with the simple check, the end's own end and
edge distances, else 1.5 bolt diameters, assumed) — as the IFC export
lays it); drag to turn it, scroll to zoom, **Reset view**; the tool
**Rotate member** (below) rolls a member here. Bolts are
drawn on angles only. Every face is drawn in small pieces sorted by
their own depth, so the bolts stay in sight from every side (before
2026-11-03 a member's long faces could hide the heads when turned);
since 2026-11-04 the pieces are cut once per joint and file change —
finely round the bolts only, growing with the distance from them, at
most 40 000 — and only sorted again when the view turns, so turning
stays smooth (measured on a joint of 4 members, 25 bolts and a plate:
16 ms a frame before, 3.5 ms turning and 0.4 ms still after).
I/H, hollow and polygonal profiles are drawn by their outline (a box
before).
**A plate is drawn as a solid of its thickness** (2026-11-04; built, in
active development, not approved yet — before, a film in the face of
the bolts, hidden under the member's leg and behind the corner's, so a
plate never showed while the bolts through it got longer): its outline
in the face of the bolts onto it, the plate running through its
thickness away from the members bolted onto it — into the room they
were moved out by — its id and thickness written on it ("G1 · 10 mm"),
and the pointer over it says its thickness, material and the members
whose bolts clamp it (the face view too). A plate with **no member
bolted onto it and no outline in the file** has nothing to be drawn
round: its row in the plates table and its box say "no member bolted
onto it: no outline to draw", and no bolt clamps it (before, a small
disc at the work point, inside the leg's steel). Set a member end's
**Onto** to it: it is drawn round that member's bolts, and their grip
takes its thickness.

### Face view

**Face view**: the joint square to a face (x+, x−, y+, y−, or the plan
from above; the face most of its members lie in first), as a shop
drawing: the members' outlines, the gauge lines, the bolts, the end
distance and pitch dimensioned along each gauge line (mm), the gauge,
a label per member (its id, cross-section, bolts). **Save as SVG…** /
**Save as PDF…** put it on an A4 sheet at the largest of 1:2, 1:5,
1:10, 1:20, 1:50 that fits.

### The member laid flat

chosen in Member details' own list too). A member
opened from a joint (the Edit tool on it in the face view, or selected)
has **‹ Joint N2** buttons above it — the joint it came from first, then
its other end — and **Escape** (the pointer over the Detail view, or the
Detail view or its details in front) goes back to that joint.

### Where a member lands on the joint

**Where a member lands on the joint** (2026-11-02). By default every
member's axis runs to the joint's work point — the forces meet there —
and its **steel stops** where it fits: before the outstanding leg of the
angle it bolts onto, in the face they bolt in (worked out; **Steel stops mm**
in the table gives another). A member end can be **shifted sideways**
(**Shift mm**, + towards what it bolts onto) so it fits on a gusset plate
or beside another member: its force then passes beside the work point,
an **eccentricity** the analysis takes into account (the face view draws
each member's axis dashed, to the work point or beside it). A layout's
end distance is measured from where the steel stops.

### How the joint is drawn

**How the joint is drawn.** The model's member axes meet at the joint;
a real joint's legs lie back to back. The drawings shift each bolted
member across (along its bolts) so the leg bolted lies flat on the face
of the leg it bolts onto, turned towards it — for the drawings only, the
analysis keeps the axes. The leg bolted is the long or short one given;
otherwise the one that can lie flat against the other member (the
assumed leg follows it). A bolt is drawn as its hexagonal head on the
member's own side, its shank through both legs (the plate, when it bolts
onto one) and its nut. A member bolted onto a plate lies flat on it: its
leg bolted is the one parallel to the plate, which lies on the corner
member's leg in the plane of the members onto it. A bolt is drawn with the sizes of its library bolt
(`head_across_flats`, `head_height`, `nut_height`) or else, for the
drawing only, 1.5 diameters across the flats, a head of 0.65 and a nut
of 0.8 diameters. Members whose angles have no `orientation` lie as the
model turns them by default, often not as on a tower: give their legs'
directions (`orientation = "y-x+"`…) for a true picture.

### The Detail view's tools

**The Detail view's tools** (2026-11-03: a toolbar over the bottom of the
drawing, as the 3D view's hotbar — click a slot to hold its tool — and
above the drawing the tool held with what a click does, as the 3D view's
strip; Rotate member acts in the close-up, the others in the face view
and the member view — a tool taken in the other view switches the joint
to the view it acts in; Escape goes back to Edit). **Member end**,
**Move bolt** and **Rotate member** pick before they drag: a click picks the member end or the bolt
under the pointer — the end drawn blue, the bolt ringed blue, with a thin
outline on what a click would pick — and a drag moves only what is
picked; a drag started on something else picks that and moves nothing,
so it is always clear what a drag will change (each tool step by step:
[The Detail view's tools](structure-tools.md#the-detail-views-tools)):

- [**Edit**](structure-tools.md#edit-in-the-detail-view): a bolt, a
  plate or a member clicked — its properties in the details (a member:
  the member in detail);
- [**Add bolt**](structure-tools.md#add-bolt): a bolt where clicked, by
  the design code's distances (a new gauge line offered when there is no
  room) — where the code gives none (the simple check, a plugin without
  them) by the structure's **default minimums** (Design › Member cross-sections;
  said: *default minimum, assumed, not a code's*); the force per bolt
  they take without an analysis is the code plugin's own bolt capacity
  (2026-11-18);
- [**Move bolt**](structure-tools.md#move-bolt): a picked bolt dragged,
  or put on the angle's other leg (**L**);
- [**Remove bolt**](structure-tools.md#remove-bolt): a bolt clicked goes;
- [**Member end**](structure-tools.md#member-end): where a member's steel
  stops, and its end's shift;
- [**Rotate member**](structure-tools.md#rotate-member) (the close-up): a
  member rolled about its axis;
- **Plate around the bolts** (above the drawing, when a plate has no
  outline in the file): the outline it is drawn with — round its bolts
  with the code's distances kept — written into the file, to be edited;
  a plate's properties offer the same for that plate alone.

### A plate corrected by hand

**A plate corrected by hand** (2026-11-04; built, in active development,
not approved yet). When the automatic outline round the bolts does not
fit — a plate on the wrong side of a flange, a corner that clashes with
another member, an outline the shop wants simpler — a plate picked with
**Edit** shows **Plate details / outline** in its box:

- **Start from the automatic outline** (a plate without an outline in the
  file): the outline drawn round its bolts copied into the file as the
  plate's corners, to be edited (one undo step). From then on the plate
  keeps these corners and their plane whatever the bolts do.
  **Back to automatic** takes the outline out again: drawn round its
  bolts with the code's distances, in the plane of the members bolted
  onto it (one undo step).
- **The corners** in the plate's own plane, in mm: **u** along the
  joint's leg the plate lies on (else the first member bolted onto it),
  **v** square to it in the plane; 0, 0 is the work point laid square onto
  the plate (the box says how far the work point lies off the plate's
  plane). Each value typed and left (Enter, Tab or a click elsewhere)
  moves that corner in the plane; **🗑** takes a corner away (three stay
  at least); **+ corner** adds one midway between the selected corner
  (click its number) and the next, else between the last and the first.
  Each change is one undo step, written as the plate's `outline` in the
  same plane.
- **Plane offset** and **Move the plate**: every corner moved square to
  the plate's plane by the millimetres given (positive along the normal
  whose largest component points along +x, +y or +z), e.g. onto the
  other side of a flange; one undo step.
- Beside them the **edge distances** the plate keeps from each member's
  bolts and, in red, every bolt now nearer its edge than that, so a
  corrected outline shows at once whether it still keeps the code's
  distances; after a run its **checks** (each part's largest usage over
  the cases, that case and what governs). An outline changed after the
  run is checked again at the next run.
- In the **face view**, with Edit and such a plate picked, its corners
  are **handles**: a corner dragged moves in the plate's plane (the point
  of the plane seen under the pointer; one undo step on release). A plate
  seen more than about 45° off square in the face shown says so instead:
  its corners are dragged in a face more square to it, or typed in its
  box.

A bolt added or taken away turns that end's layout into its bolts'
places (`bolt_points`); the bolt layout form makes a regular layout
again. Every action is one undo step.

## Clashes

(2026-11-18; built, in active development.) Every solid at a joint is
tested against every other it does not bolt to: each member's steel as
placed (from where it stops out to half its length — the other half is
the other joint's), the plates and a splice's covers, and every bolt
with its head, shank and nut — since 2026-11-24 (L21) also a plate's own
bolts onto the member holding it (`[plate.leg_bolts]`, `[plate.also_bolts]`:
"the nut of plate G1's bolt 2 onto L1", in the plate's notes; since
2026-12-04 the own bolts of a plate on a flange's inner face are drawn
where the plate lies — the head on the flange's outer face, the nut
over the plate — and no longer from the outer face as if the plate lay
there). Two that run into each other by more than
1 mm (faces lying on each other only touch; the 1 mm is the program's
own tolerance for the drawings' rounding, not a standard's value) are a
**clash**: a problem of each member end in it under **Problems (n)**
("D12 and D13 run 6 mm into each other", "the nut of D12's bolt 2 and
L1 run 8 mm into each other"), the members and bolts in it red in the
close-up and the 3D view, a plate in it red with the clash in its notes.
**View › Display options › Joints with clashes** (off by default) colours
every joint with a clash red in the 3D view. The fix offered for a
member: its steel stopping further out (the depth and 5 mm more), tried
on a copy as every fix.

What bolts to what, and so is not tested: a member and what it bolts
onto (a member, and the member running on from it in line through the
joint; a plate; a splice's covers), the member it runs on into as one
part; a plate and the joint's leg it lies on, the plates of one welded
plate; a bolt and its own member; a bolt's shank and what its member
bolts onto (its head and nut are tested: they lie on its faces); the
bolts of two members one bolting onto the other (they may be the same
bolts); a bolt and a built-up member it bolts onto (taken as passing
through its angles with their fillers); a plate and the bolts of the leg it
lies on (a splice's: taken as passing through it too); a plate's own
holding bolt and its plate, its shank and the member it holds the plate
onto, and the bolts of an end bolted onto that member. A joint never laid out — a
tower brought in from another program, with its bolts where the program
assumes them — usually has many clashes: [Lay out joints](#lay-out-joints)
places its members so that they fit.

## Lay out joints

(2026-11-18; built, in active development.) **Design › Lay out joints…**
places a tower's member ends so
that they fit — pulled back, moved sideways only where needed, onto the
leg or onto gusset plates — with a preview of each joint before and after,
the joints left for a hand detail and why, and Apply as one undo step; the
layout follows later edits. The window, its settings and what it does:
[Lay out joints](joint-layout.md); how it works: the
[theory](../theory/joint-layout.md).
