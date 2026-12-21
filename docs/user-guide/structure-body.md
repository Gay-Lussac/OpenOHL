# OHL-Structure: Body

The **Body** menu of [OHL-Structure](structure-app.md) holds level 2: the
structure's **joints** and **members**, the **generators** that build a
lattice body from a few dimensions, a pole's **outline**, and the
**extensions** below the feet. Level 1 (the points, strings and wire
points) is in [Geometry](structure-geometry.md); cross-sections, supports
and the analysis settings are in [Design](structure-design.md). Built, in
active development (not approved yet).

How the generators, extensions and the pole's outline place their joints:
[Structure geometry](../theory/structure-geometry.md). The analysis of
what is built: [Structure analysis](../theory/structures-fe.md).

| Menu entry | What |
|---|---|
| **Joints**, **Members**, **Generators**, **Pole**, **Extensions** | the panels below (Pole not for a tower without a pole) |
| **Add a joint**, **Add a member**, **Point on the joint** | the tools of the same names, on what is selected ([the tools row](#the-tools-row)) |
| **Symmetry ›** | none, or a mirror (x, y, both); **Make symmetric** ([below](#symmetry)) |

Every panel has at its top **Title: user guide ↗**, opening its section
here.

## The tools row

At the top of **Joints** and **Members**: the body's tools on what is
picked (in the 3D view or the tables; Shift + click adds one), each the
hotbar tool of the same name ([OHL-Structure tools](structure-tools.md));
then the members' group. Each change is one undo step.

| Control | Enabled when | What it does |
|---|---|---|
| **Add a joint** | always | a new joint above the joint picked |
| **Add a member** | two joints picked | a member between them (no cross-section yet: a stick) |
| **Point on the joint** | one attachable joint picked (not a support joint) | a new attachment point on that joint, which becomes an attach joint |
| **Link** (a toggle) | always | the [Link tool](structure-geometry.md#attachment-points-joints-and-the-link-tool) |
| **Delete selected…** | something picked | lists everything picked and what goes with each (the members of a joint…), asked first; one undo step |
| **Fit** | always | the 3D view shows the whole structure |
| the symmetry's icon | — | the body's symmetry on hover (set in Body › Symmetry or with the Symmetry tool) |
| **group** | text (hint *e.g. body-leg*) | the member group to set |
| **Set on N member(s)** | members picked and a group typed | the group on the members picked; a member joining a group whose members share a cross-section takes it |
| **No group** | members picked | takes them out of their group |

## Joints

The joints of the body, one row each: where members meet, strings hang
(through the attachment points on them) and the structure stands.

![The Joints panel on the example lattice tower: the tools row and the group, then each joint with its position, its kind, the members meeting it and the attachment points on it](../images/structure-app/structure-joints.png)

| Column | Unit, values | What it is, what a change does |
|---|---|---|
| **joint** | id | its id. A double-click turns the 3D view onto it |
| **x**, **y**, **z** | m | where it is: typed or dragged (one undo step), the members meeting it and the points on it follow (the points at their offsets); with a [symmetry](#symmetry) on, its images move too |
| **kind** | *auto (…)* / **attach** / **support** | **attach**: strings hang here (through the attachment points linked to it); **support**: the structure stands here on its foundation; *auto*: not written, worked out and shown in brackets — *auto (attach)*, *auto (support)* or *auto (none)* (attach when a point is linked to it, support when it has a support). A joint carrying a point cannot be made a support joint; an attach joint goes back to *auto* when its last point leaves (2026-11-16). One undo step |
| **members** | count | the members meeting it |
| **points** | labels | the attachment points linked to it |

What it changes: a joint's position is the work point of every member
meeting it (the lengths, the angles, the buckling lengths); its kind
decides where points may be linked ([Attachment points, joints and the
Link tool](structure-geometry.md#attachment-points-joints-and-the-link-tool)).
Its support is set in [Supports](structure-design.md#supports).

### Joints to detail

![The fold Joints to detail at the top of the Joints panel, on an invented tapering body: 3 kinds for 16 joints, each with its members, how many of its joints are detailed and its next step](../images/structure-app/structure-joint-kinds.png)

(2026-12-21; built, in active development, not approved yet.) A tower with
63 joints has far fewer joints to work out: the same joint comes back at its
four corners and in every panel. Open **Joints to detail** at the top of the
panel: one line per kind of joint, those that come back most often first.

| What it shows | What it does |
|---|---|
| the first line | the kinds, the joints, how many are detailed, how many feet wait for their base detail, how many kinds are finished |
| **J10 and 7 more** | the joints of the kind; a click shows them in the 3D view |
| *2 leg, 4 bracing* | the members arriving at each of them, by class (by group where a member has no class) |
| **not detailed**, **1 of 8 detailed**, **detailed** | how far the kind is. A joint is detailed when each of its member ends has its joint detail and no hand detail is asked for there: the one rule of whole of the [list of joints](joint-layout.md#the-list-of-joints) |
| **4 feet: base detail by hand (stub or base plate)** | in the warning colour: joints whole but for the leg's end on the foundation, whose base is given by hand. Never detailed, and their kind never finished; counted apart |
| **Open J10** | nothing detailed yet: opens the joint in the [Detail view](structure-joints.md#the-detail-view), to detail it once |
| **Use J10's at the others…** | one is detailed: opens [Use this detail at other joints](joint-layout.md#use-this-detail-at-other-joints) for it |

Joints are of one kind when their members arrive in the same classes and
directions (within 10°), mirrored or turned, at any width of the body; the
column **kind** below is another thing (what hangs or stands there).
**Detailed does not mean that the joint holds**: the calculation says that.

## Members

The members, one row each: a bar between two joints.

![The Members panel on the example lattice tower: the tools row with the group, the show filter and Pick them, then each member with its joints, length, group, cross-section and the generator that made it](../images/structure-app/structure-members.png)

| Control or column | Values | What it does |
|---|---|---|
| **show** | all members / no group / each group | filters the table |
| **Pick them** | — | picks the members shown (then set their group in the tools row) |
| **member** | id | its id; a click picks it, a double-click turns the 3D view onto it |
| **from**, **to** | joints | its two joints (read only; the member is drawn between them) |
| **length** | m | between its joints' work points (read only) |
| **group** | a group, or — | its member group (set in the tools row) |
| **cross-section** | a cross-section, or — | read only here; chosen in [Member cross-sections](structure-design.md#member-cross-sections) or per group in [Groups](structure-design.md#groups) |
| **made by** | a generator's id, or *by hand* | the generator that built it; a [rebuild](#generators) replaces only what a generator made |

### Member groups

Pick members (Shift + click adds one, in the view or the Members table;
**Pick them** picks the members the filter shows), type a group and
**Set on N member(s)**; **No group** takes them out. The generators give
their members groups (`body-leg`, `body-bracing-3`,
`body-redundant-2`, `arm1-top`…). In **Design › Groups** a cross-section
and a kind are chosen per group and written on each of its members; a
member joining a group whose members share a cross-section takes it
([Groups](structure-design.md#groups)).

## Generators

The body is built from a few dimensions with **generators**, then
completed by hand; the file keeps each generator's inputs, so it can be
built again ([format](structure-library.md#body-generators-groups-and-symmetry)).

![The Generators panel with the legs-and-panels form open: the widths at the feet and at the waist, the plan bracing choice, the panels with their tops, widths, bracing, horizontals, redundants and plan, and the preview of what it builds](../images/structure-app/structure-generators.png)

**The panel:**

| Control | What it does |
|---|---|
| **Propose the whole body…** | opens [Body from the attachment points](#body-from-the-attachment-points): everything below in one window |
| **Or one part at a time:** **legs and panels**, **crossarms**, **peak**, **copy a face** | opens the form of a new generator of that kind (below) |
| **Rebuild all** | every generator built again from its inputs, in file order (hand edits stay) |
| the table: **generator**, **kind**, **joints**, **members** | each generator of the file, with the joints and members it made |
| **Edit** | opens its form again: change its inputs, see the result, apply |
| **Rebuild** | builds it again: what it made is replaced, hand edits stay |
| **Remove…** | removes it and what it made, after **Remove** / **Cancel** |

**The form**: the kind's name, **id** (editable only for a new one: the
`made_by` of what it builds, its joints and members named after it), the
kind's fields (below), then the **preview** — what it would build, drawn
in the view in turquoise and counted under the form (*preview (in the
view): N new joint(s), M member(s)*), or why it cannot be built in red —,
**Apply** (writes it into the file, one undo step) and **Close**.

**Rebuild** replaces only what the generator made. What was set on its
joints and members (a cross-section, a kind, a group, a support) stays
when they come again (the same inputs give the same ids); joints and
members made by hand are never touched; a joint it no longer makes stays
while a member made by hand or a point uses it, and is listed under the
table (*kept, as made by hand*).

### Body from the attachment points

**Body › Body from the attachment points…**, *Propose the whole body…* at the
top of Generators, or *Propose the body…* in the
[Design steps](structure-app.md#design-steps) (since 2026-12-21; built, in
active development, not approved yet): legs, panels, arms, peak and feet in
one window, proposed from the structure's feet and its attachment points,
drawn in the 3D view while you change them, built with one **Apply** (one
undo step). It needs an attachment point beside the axis.

![Body from the attachment points on an invented structure with two circuits: the widths, the bracing, the arms with their height at the body, the peak and the feet; It stands in green; the body drawn in the 3D view beside it](../images/structure-app/structure-body-window.png)

The proposal's proportions are
[measured on lattice masts](../theory/structure-geometry.md#proportions-of-the-proposed-body):
where they usually are, not a rule and not a check.

| Control | Proposed | What it does |
|---|---|---|
| *On one side of the line only: …*, **The other side too** | shown when a point has none across the line | gives each such point one across the line, with the same strings and the next free set numbers (a second circuit); one undo step, and the body is proposed anew |
| **Width at the feet** | the width at the lowest arm and 0.08 m more per metre below it | across and along the line alike; beside it its share of the height |
| **Width at the lowest arm** | from the longest arm and the height between the arms | where the legs change slope |
| **Width at the top** | 0.072 m less per metre above the lowest arm | where the highest arm's upper chords start |
| **Bracing**, **slope** | crossed, 37° | the pattern of the four faces and the slope the panels' heights are made from: steeper makes fewer, higher panels; another pattern brings its usual slope |
| **Redundants** | none | short members that halve (one) or quarter (two) the free lengths in the panels below the arms |
| **Plan bracing** | x | bracing lying flat in the body at the arms and where the slope changes |
| **Arms**: *at*, *to the points*, *reach*, **height at the body** | 0.75 m and 0.15 m per metre of the arm | how much higher the upper chords start than the lower ones; the body gets a panel of that height there. Points on one side at one level share one arm |
| **Peak to …** | ticked when a point lies on the axis above the arms | four members from the top of the body to it |
| *…: in the middle of the body* | shown when a point lies on the axis inside the body | a middle phase, hung from the body's four corners at its next level up |
| **Support the feet (pinned)** | ticked | every joint at the lowest level held in place |
| *n joints, n members* | | what Apply builds |
| *It stands* / *It does not stand: …* | | whether every joint is held in all directions, asked of the drawing with a probe section and small loads; a joint that is free is named. It says nothing of strength: that is the calculation's |
| *Takes the place of …* | shown when the file has generators | the body, crossarm and peak generators there are are replaced; members that stay keep their cross-section, what something else refers to is kept and said |
| **Apply**, **Back to the proposal**, **Cancel** (Escape) | | builds it; every value as proposed; closes without a change |

Afterwards the three generators *body*, *arms* and *peak* are in the table
below, where each panel can still be changed on its own.

### Legs and panels

A frustum (or frustums on each other) of four legs, braced panel by
panel ([theory](../theory/structure-geometry.md#legs-and-panels)).

| Control | Unit, default | What it does |
|---|---|---|
| **feet: across**, **along** | m, 6 and 6 | the width at the feet across (x) and along (y) the line |
| **waist: across**, **along** | m, 2 and 2 | the width at the top of the last panel |
| **feet at** | tick + m (unticked: the file's foot) | the level of the feet |
| **plan bracing where the slope changes and at the crossarms' levels** | none / x / diamond | plan bracing at the levels where a panel's width changes the slope, and at the two levels each crossarm generator starts from (the body is built again by itself when a crossarm is added); a panel's own plan goes first |
| **panel** | 1, 2… | the panels, lowest first |
| **top** | m | the level of the panel's top (z) |
| **width** | tick + across, along, m (unticked: on the line between the widths below and above) | the body's width at the panel's top; the slope can change there. The last panel's is the **waist** |
| **bracing** | single / x / k / diamond / warren | the bracing of the panel's four faces |
| **horizontals** | tick | horizontals at the panel's top (K and diamond write those they need) |
| **redundants** | none / one / two | secondary members in the faces: one level (the main diagonals cut at their middle or crossing, braced to the legs' middles) or two (the halves cut again); group `body-redundant-<panel>` |
| **plan** | none / x / diamond | plan bracing at the panel's top: x (corner to corner) or diamond (between the horizontals' middles, with a cross to the centre) |
| **½** | — | cuts the panel in two of equal height, both as it is |
| **×** | — | removes the panel |
| **+ Panel** | — | a panel on top, as high as the one below |

A new body goes up to the lowest arm (the waist under the crossarms) in
four X panels, then (since 2026-10-24) one panel to each higher arm level
at the waist's width, so every arm has body joints beside it; without
arms, four panels to the height. (Until 2026-12-21 the
form opened on an error, *the last panel's width is the waist*, for every
structure with arms at two or more heights.)

An angle a generator makes or moves is turned into the faces in the same
step, as [Orient angles](joint-layout.md#orient-angles) turns it, once it
has a cross-section (since 2026-12-21; at first a generator's members have
none: Create the members gives them one, and turns them). It counts as
turned by the program, so Lay out joints may still turn it; a turn typed by
hand stays.

![The legs and panels generator: the widths at the feet and at the waist, a panel's top, a panel's own width where the slope changes](../images/structure-app/legs-and-panels.svg)

![A panel's bracing: single, x, k, diamond, warren; redundants one and two; plan bracing x and diamond](../images/structure-app/bracing-patterns.svg)

**What changes in the results:** the widths and panel tops set every
member's length and angle (and so the forces in the legs and bracing
under the same loads: a wider base takes an overturning moment with less
leg force); the bracing pattern decides which members carry the shear
and how long the legs are between braced points; redundants shorten the
main members' buckling lengths, by the capacity method's rules
([Buckling lengths](../theory/asce10.md#buckling-lengths-from-what-braces-the-member)).

### Crossarms

An arm from the body face on its side to each point ticked
([theory](../theory/structure-geometry.md#crossarms)).

| Control | Default | What it does |
|---|---|---|
| **shape** | triangular | **triangular**: four chords from the body face to one tip at the point; **rectangular**: a bottom tip at the point, a top tip above it, a vertical and diagonals |
| **several points on one arm** | off | the points on one side that start from the same body joints make one arm: the outermost at its tip, the others each on a section along it |
| the points, a tick each | the points off the structure's axis (those on it are the peak's) | the points that get an arm; each is put on its arm's tip joint, so it carries its loads in the analysis |

On a pole the crossarm generator says so: a pole's points are checked
where they are (Pole design).

![Crossarms seen across the line: triangular, rectangular, several points on one arm, and the peak](../images/structure-app/crossarms.svg)

### Peak

| Control | Default | What it does |
|---|---|---|
| the points, a tick each | the points on the axis above the feet + 1 m | a tip at each earth-wire point ticked, joined to the joints at the top of the body; a point on the axis **inside** the body (a middle phase, since 2026-12-21) hangs from the body's corners at its next level up |
| **height above the top** | m, 4 (shown when no point is ticked) | one tip on the axis that high above the top |

### Copy a face

| Control | What it does |
|---|---|
| **face of** | the legs-and-panels generator whose face is copied |
| **x+**, **x-**, **y+**, **y-** | the face copied |
| **copied to the opposite face** | the members on that face (a redundant added by hand, say) mirrored onto the opposite face, without doubling those there already |

### Symmetry

**Body › Symmetry ›** (or the Symmetry tool; since 2026-11-03 no longer
on the Joints and Members panels, its icon shows it): none, x, y or both.
With it on, a joint or member added, moved (dragged in the view or typed
in the Joints table) or deleted takes its mirror images along — about
x = 0 (left and right of the line), y = 0 (ahead and back) or both. A
joint on a mirror plane stays on it. **Make symmetric** adds the mirror
images every joint and member lacks, each member's cross-section turned as
the mirror puts it
([theory](../theory/structure-geometry.md#symmetry)).

## Pole

**Body › Pole** (a structure of kind pole, or with a pole): the pole's
outline by height. The view draws it as a wireframe: a ring at each
height and lines along the pole.

![The Pole panel of a pole structure: the cross-section (round or polygon and its sides), the embedment, and the outline with a diameter and circumference at each height](../images/structure-app/structure-pole.png)

| Control | Unit, default, range | What it does |
|---|---|---|
| **Bring it into this file** | — | shown when the pole is a named `.ohlp` file next to this one: its diameters become a two-height outline from the feet, its other fields copied (one undo step; the pole check gives the same numbers). A `.ohlp` without a wall brings none: level 3 lists it until you type a thickness, tick solid or pick a cross-section |
| **Describe the pole** | — | shown when there is no pole: an outline from the feet to the top, to be adjusted |
| **cross-section** | round / polygon | round, or a regular polygon (its diameters across flats, as poles are made) |
| **sides** | 3–64, 12 | a polygon's number of sides |
| **embedment** | m, 0–20 | the depth in the ground: the pole's length is its height plus this |
| **Outline**: **z** | m | a row's height from the feet (the ground line) |
| **diameter** | mm, 1–10 000 | the outside diameter there (a polygon: across flats); straight between the rows |
| **circumference** | mm | π D for a round pole, n D tan(π/n) for a polygon (read only) |
| **🗑** | — | deletes the height |
| **+ Height** | — | a height half-way up the top step (the first time, the feet and the top) |
| **Remove the pole** | — | removes its outline and design (Undo brings them back) |
| **Copy the pole** | — | its outline and design, with its cross-section and material, to the clipboard |
| **Paste a pole**, **Paste a pole in its place** (or ⌘V) | — | the pole copied here or in another structure, one undo step; a cross-section or material that is missing here [comes along](structure-tools.md#into-another-structure). Points, strings and load cases do not |

Diameters at two heights at least make level 2. Its design (material,
wall, strength): [Pole design](structure-design.md#pole-design).

![A pole's outline: a diameter at each height, straight between them; the embedment; round and polygonal cross-sections, D across the flats](../images/structure-app/pole-outline.svg)

**What changes in the results:** the diameters give the cross-section at
every height of the [pole check](../theory/structures-fe.md#pole-check)
(its section modulus, so the stress under a moment) and the wind on the
shaft; the embedment sets the ground line the moment is checked from.

## Extensions

**Body › Extensions**: the extensions below the feet; placed on one, the
structure rises by its `dz`.

![The Extensions panel of the example lattice tower: the extensions, the one picked with its dz, the piece's bracing and Build the piece, the legs, and the piece's joints and members](../images/structure-app/structure-extensions.png)

| Control | Unit, default, range | What it does |
|---|---|---|
| **extension** (a label each) | name (*+3 (3 m)*, *, body* when it has a piece) | picks the extension the panel edits |
| **+ Extension** | — | a new extension, +3 m, then +6 m… |
| **show in 3D** | tick, off | the view shows the structure standing on it: its piece below the feet (lilac), legs lowered, as the finite-element model has them |
| **dz** | m, 0–60 | its height: placed, everything above the feet rises by it |
| **🗑 Delete extension** | — | this extension with its piece and legs (Undo brings it back) |
| **piece**: bracing | legs only / single diagonal / X bracing | how **Build the piece** braces the faces |
| **horizontals** | tick | a horizontal at the bottom of each face |
| **Build the piece** | — | under every foot of the body (its supported joints, else its lowest) a joint `dz` lower along the foot's leg, with the foot's support; a leg member to the foot and the faces braced. Replaces the extension's own joints and members |
| **by hand**: **Joint** | — | a joint at the bottom of the piece, under the centre (then move it) |
| **Member between the 2 picked joints** | — | a member of the extension between two joints picked |
| **legs**: **leg A**…, **dz** | m, 0.001–20 | one leg longer than the others: its support goes `dz` lower along its leg member. A: x > 0, y > 0; B: x < 0, y > 0; C: x < 0, y < 0; D: x > 0, y < 0 — or a joint id |
| **🗑** (a leg) | — | the leg as long as the others again |
| leg, **dz**, **+ Leg** | A–D; m, 0.001–20 | adds a longer leg |
| **joints (n)**: **joint**, **x**, **y**, **z**, **support**, **🗑** | m; — / pinned / fixed | the piece's joints, their supports; 🗑 deletes a joint and its members |
| **members (n)**: **member**, **from**, **to**, **cross-section**, **🗑** | text | the piece's members and their cross-sections; 🗑 deletes one |

Every change is one undo step. The header lists, for level 3, an
extension member without a cross-section or a piece without a support,
and as advice an extension without members (*the FE model leaves it
out*). **FE results** solve the structure on the extension chosen there
([Extensions in the model](structure-analysis.md#extensions-in-the-model)).

![An extension's piece below the feet with X bracing, and one leg made longer along its own line](../images/structure-app/extension-piece.svg)

![Extensions of a structure: the same body on extensions of different heights](../images/glossary/extensions.svg)

How the piece and the legs are placed: [Extensions](../theory/structure-geometry.md#extensions).
