# OHL-Structure: Design

The **Design** menu of [OHL-Structure](structure-app.md) holds level 3:
the **supports**, every member's **cross-section** and kind with the
finite-element check's **settings**, the member **groups**, the file's
cross-sections and materials and the cross-section library, a pole's
**design**, and the windows that choose members, create them from an
outline and join members through their joints. The joints' bolts and
plates (level 4) are in [Joint details and Member
details](structure-joints.md#joint-details); the body's geometry
in [Body](structure-body.md). Built, in active development (not approved
yet).

The analysis these settings feed: [Structure analysis](../theory/structures-fe.md);
the member checks by design code: [ASCE 10-97](../theory/asce10.md),
[SIA 263:2013](../theory/sia263.md).

| Menu entry | What |
|---|---|
| **Supports**, **Member cross-sections**, **Groups**, **Cross-sections & materials** | the panels below |
| **Pole design** | a pole's design ([below](#pole-design); not for a tower without a pole) |
| **Joint details**, **Member details** | the joints' and members' details, with the Detail view ([Joint details](structure-joints.md#joint-details); not for a pole) |
| **Weight & quantities** | the panel [below](#weight--quantities) (towers) |
| **Choose the members…** | the member sizer's window ([below](#choose-the-members)) |
| **Create the members from the outline…** | ([below](#create-the-members-from-the-outline)) |
| **Continuous members…** | ([below](#continuous-members)) |
| **Support the feet (pinned)** | as the button of [Supports](#supports) |

Every panel has at its top **Title: user guide ↗**, every window its
**User guide ↗**, opening its section.

## Supports

Where the structure stands on its foundation.

![The Supports panel on the example lattice tower: the Support the feet button, then each joint with its height and its support](../images/structure-app/structure-supports.png)

| Control or column | Values | What it does |
|---|---|---|
| **Support the feet (pinned)** | — | every joint at the lowest level pinned (one undo step) |
| **joint** | id | the joint |
| **z** | m | its height (read only) |
| **support** | — / **pinned** / **fixed** | **pinned**: held in x, y and z, free to turn; **fixed**: held in the three directions and the three rotations; —: free. One undo step |

**What changes in the results:** the reactions are taken there; a
structure with no supported joint has no level 3 (*no supported joint*)
and cannot be solved. A **fixed** support holds moments only where a
frame member meets the joint (trusses take none): a lattice tower's feet
are usually pinned ([Model and axes](../theory/structures-fe.md#model-and-axes)).

## Member cross-sections

The finite-element check's settings, then every member's cross-section,
kind and own values.

![The Member cross-sections panel on the example lattice tower: the Analysis row (stabilise joints, tension-only: no compression, redundant force, climbing load, dead-load factor, capacities), the default bolt minimums, then each member with its cross-section, kind, k, lk, legs, capacities and dead-load factor](../images/structure-app/structure-member-cross-sections.png)

**The Analysis row** (`[analysis]` of the file; each change one undo
step, the file raised to the version that reads it):

| Control | Unit, default | What it does, what changes in the results |
|---|---|---|
| **stabilise joints** | tick, on | holds the joint directions no member stiffens (a joint of members in one plane, a truss joint's rotations): without it such a model is a mechanism and is refused; the results list the joints held ([Joint stabilisation](../theory/structures-fe.md#joint-stabilisation)) |
| **tension-only: no compression** | tick, off | ticked: the tension-only members (kind tension) carry no compression at all — slack as soon as shortened —, their compression going to the other members; a joint held only by shortened tension-only members is then held by nothing and that load case is refused, the joint named. Off: compression up to their own buckling load (capped by their design compression resistance), bowed beyond it. Writes `tension_compression = "none"` (file version 14) ([Tension-only members](../theory/structures-fe.md#tension-only-members-compression-up-to-their-buckling-load-or-none)) |
| **redundant force [%]** | %, empty: off | every redundant member also checked for that share of the compression in the member it braces (the member passing straight through its end joint within 10°), in compression and in tension; its usage the larger. Practice 1 to 2.5 % (ASCE 10-97, C3.7.4: practice, not a requirement). A redundant whose braced member cannot be found is said not on the safe side. File version 16 ([Optional checks](../theory/structures-fe.md#optional-checks-redundant-members-force-climbing-load)) |
| **climbing load** | N, empty: off | every member but cables checked for that vertical load at mid-length, alone (with no load case), simply supported, plus its own weight, against first yield; listed under *Climbing* in the FE results apart from the cases' usage (e.g. 1100 N, ASCE 10-97, C2.2). File version 16 ([Optional checks](../theory/structures-fe.md#optional-checks-redundant-members-force-climbing-load)) |
| **dead-load factor** | number, empty: 1 | the factor on the members' self-weight for bolts, plates and the like (typically 1.1–1.4); a member's own **DLF** replaces it. Empty: 1, said **NOT ON THE SAFE SIDE** in every run's notes ([Elements](../theory/structures-fe.md#elements)); with joint details, [Weight & quantities](#weight--quantities) decides how a run takes the self-weight |
| **capacities** | **asce10-97** (default) / **sia263-2013** / **simple** / a plugin's method | the member capacity method: ASCE 10-97 (effective slenderness, local buckling, bolted angles); SIA 263:2013 (buckling curves, section classes); **simple** (Euler buckling, gross yield — not a design code, unsafe compared with them); a plugin's method (a run refused when that plugin is not installed) ([Member capacity methods](../theory/structures-fe.md#member-capacity-methods)) |

**default bolt minimums [d]**: **end**, **edge**, **spacing** in bolt
diameters (empty: 1.5, 1.5 and 3). A default minimum, assumed, not a
code's: what the bolt tools, the bolt layout, the plate outlines and
Lay out joints keep where no design code gives minimums (the simple
check, a plugin without them); never in place of a code's own (ASCE
10-97 4.5, SIA 263 Table 17 through their plugins). They change where
bolts may go, not the members' checks; smaller than a code's would be,
a bolt may sit closer to an edge than a code allows — said where it
applies. `[default_bolt_minimums]`, file version 18
([Minimum distances of bolts](../theory/asce10.md#minimum-distances-of-bolts)).

**The members' table** (values typed with units, written when the cell
is left; each one undo step):

| Column | Unit, default, range | What it does, what changes in the results |
|---|---|---|
| **member** | id | a right-click: **Insert a joint** at **at** (0.001–0.999 of its length from its first joint): the member split there into two pieces of the same fields, the second `<id>-2`, the two buckling as the member did ([Insert a joint](../theory/structure-geometry.md#insert-a-joint-on-a-member)) |
| **cross-section** | the library's, then the file's; *— (a stick)* | its area, second moments and radii of gyration: its stiffness, self-weight and capacity ([Cross-section library](section-library.md)). A stick has no capacity: level 3 lists it |
| **kind** | **truss** (default) / **frame** / **cable** / **tension** | **truss**: axial only; **frame**: bending and torsion too (rotations at its joints; a fixed support or an offset's moment needs one); **cable**: tension only, a guy; **tension**: a truss in tension, compression only up to its own buckling load (or none, with *tension-only: no compression*). File version 5 ([Elements](../theory/structures-fe.md#elements)) |
| **k** | tick + 0.1–5 (unticked: not given) | the effective length factor for buckling: ticked, the buckling length is k × its length; unticked (the hover: "unticked: the buckling lengths from what braces the member"), the member checks work the buckling lengths out from what braces the member ([ASCE 10-97](../theory/asce10.md#buckling-lengths-from-what-braces-the-member), [SIA 263](../theory/sia263.md#flexural-buckling)) |
| **lk** | length (empty: k × L, or from the bracing) | its buckling length, instead of k × length; it wins over the bracing. A member cut at an attachment point: empty, its pieces taken as the member they were cut from ([Buckling lengths](../theory/asce10.md#buckling-lengths-from-what-braces-the-member)) |
| **legs** | two structure directions, e.g. `x+y-` (empty: reference and roll) | an angle's legs (its local y, z) towards two directions of the structure ([Model and axes](../theory/structures-fe.md#model-and-axes)) |
| **N tension** | force (empty: the cross-section's) | its tension capacity, instead of the cross-section's |
| **N compression** | force (empty: computed) | its compression capacity, instead of the cross-section's and the buckling load |
| **DLF** | number (empty: the analysis's) | the factor on its own self-weight, instead of the dead-load factor above |

#### Lengths kept from a cut

*Since 2026-12-25; built, in active development (not approved yet).* A joint
put on a member for an attachment point cuts it in two. Until 2026-12-25 the
cut wrote the whole member's length on both pieces as their **lk**. That reads
as a length you typed, and wins over the bracing, which can give a longer
one: the usage is then too low, **NOT ON THE SAFE SIDE**, and the results say
so with the members.

Whether you or the cut wrote it cannot be told from the file, so nothing is
changed by itself. While the structure has such members, a line above the
table counts them, with the button **Lengths kept from a cut…**:

1. Click it: the members are listed with their pieces and the **lk** they keep.
2. Take the tick off those whose length you typed.
3. **Take them from the bracing**. The ticked pieces lose their **lk** and say
   what they were cut from (`cut_from`): a design code then takes each axis
   between the points that hold it. **Cancel** leaves everything as it is.

One undo step. The file is raised to version 42, which older versions of the
program refuse. The usage can rise (a longer length) or fall (another member
holds the joint). The simple check keeps the whole length. Only pieces in line
with one same **lk**, together that long, and without a **k** or length ratios
of their own are listed. In a structure model file (`.ohlfe`), put
`cut_from = "<the member's id>"` in place of the pieces' `lk` and
`version = 8`.

A larger cross-section or a shorter buckling length raises the
capacity (lowers the usage); a frame member takes moments where a
truss would not; a capacity typed is taken as given — **not checked**
against the cross-section (it is the user's), the member's result
saying *(given)* ([Member usage](../theory/structures-fe.md#member-usage)).

## Groups

A cross-section, kind and values per member group, written on every
member of the group.

![The Groups panel on the example lattice tower, which has no member group yet: the panel then says so and how to make one](../images/structure-app/structure-groups.png)

| Column | Values | What it does |
|---|---|---|
| *n groups picked*: **one cross-section for all…** | with two groups or more picked (⌘ or Ctrl and click) | written on every member of these groups, one undo step |
| **group** | name | a click picks its members; with ⌘ or Ctrl held, with those picked already |
| **members** | count | its members |
| **cross-section** | as in Member cross-sections, *mixed* when its members differ | written on every member of the group |
| **kind** | truss / frame / cable / tension, *mixed* | written on every member of the group |
| **lk**, **N tension**, **N compression**, **DLF** | as in [Member cross-sections](#member-cross-sections), *mixed* when they differ | written on every member of the group |

Groups are made in [Body](structure-body.md#member-groups); with none
the panel says so.

## Cross-sections & materials

Three tabs: the file's **Cross-sections** and **Materials**
(`[[section]]`, `[[material]]` tables), and the **Cross-section library**
beside the file. The members' lists hold the library's cross-sections
first, then the file's.

### Cross-sections

![The Cross-sections tab: each cross-section of the file with its fields and values, and + Cross-section](../images/structure-app/structure-cross-sections.png)

| Control | What it does |
|---|---|
| **section *id*** and **🗑** | each cross-section of the file; 🗑 deletes it |
| field, value | its fields, typed with units (`area` = `1500 mm2`, `i_min` = `40 cm4`, `material` = `steel`…); a field emptied is removed |
| **new field**, **value** | adds a field |
| **+ Cross-section** | a new one, `S1`: 1000 mm², 40 cm⁴ and the first material (a steel material added when there is none) |

The fields and what each changes: [Cross-section library](section-library.md#properties).

### Materials

![The Materials tab: each material of the file with its fields, and + Material](../images/structure-app/structure-materials.png)

As the cross-sections: each `[[material]]` with its fields (`e`, `g`,
`density`, `fy`…), **new field**, **🗑**; **+ Material** adds `steel`
(210 GPa, 81 GPa, 7850 kg/m³, 355 MPa). The modulus sets the members'
stiffness, the density their self-weight, the yield stress their
capacity (theory: [Elements](../theory/structures-fe.md#elements),
[Member usage](../theory/structures-fe.md#member-usage)).

### Cross-section library

![The Cross-section library tab: the library's cross-sections with their shapes and properties computed as typed](../images/structure-app/structure-cross-section-library.png)

The cross-section library's cross-sections: new, edit, duplicate,
delete, their properties computed as typed, each change one undo step:
[Typing cross-sections in OHL-Structure](section-library.md#typing-cross-sections-in-ohl-structure).

## Pole design

**Design › Pole design**: what the pole is made of and how strong it is
(the outline: [Body › Pole](structure-body.md#pole)).

![The Pole design panel: material, cross-section, solid, wall, fibre stress, moment capacity, elasticity, density, drag, and what level 3 still lacks](../images/structure-app/structure-pole-design.png)

| Control | Unit, default | What it does |
|---|---|---|
| **material** | wood / steel / concrete / other | the pole's material; the fields below follow it (a field already given is always shown). A hollow steel shaft with its yield stress is checked by its code ([ASCE/SEI 48-19](../theory/asce48.md), or SIA 263), a solid wood pole with its strength class by SIA 265 ([Pole check](../theory/structures-fe.md#pole-check)) |
| **cross-section** | *— (wall typed)* or a hollow cross-section of the library | every polygonal or circular hollow cross-section: its wall, and its material's yield stress, elasticity and density when not typed. One of another shape than the outline gives the pole its shape and its width at the ground. The shortest way to a steel pole: choose one, then correct the outline |
| **solid** | tick *no hollow* | `wall = "solid"`: no hollow; it stands for the wall at level 3. Unticked, the wall is not given until typed or a cross-section is chosen |
| **wall** | length, e.g. 8 mm, or `solid`; a bare number is mm | the wall thickness (none: from the cross-section); another word is refused |
| **yield stress** | stress; a bare number is MPa; empty: the cross-section's material's | steel: the shaft is checked by its code, local buckling of a thin wall, shear and torsion included |
| **bend radius** | length, mm; empty: sharp corners (on the safe side) | a polygonal steel shaft's inside bend radius |
| **code** | asce48-19 (default) or sia263-2013 | the code a hollow steel shaft is checked by |
| **strength class** | C16, C24, C30, D30 (the list of the SIA 265 check's plugin) | wood, solid: checked by SIA 265, shear and torsion included. A class it does not know is said here, and the pole is then not checked: **NOT ON THE SAFE SIDE** |
| **moisture class** | 1, 2 or 3; empty: 3 (on the safe side) | the wood's, SIA 265 |
| **fibre stress** | stress, e.g. 55 MPa; a bare number is MPa | not of steel: the bending strength; capacity = fibre stress × section modulus at each height. Bending only: no shear, no torsion, no local buckling — said **NOT ON THE SAFE SIDE**. When given, the codes' checks are not made |
| **moment capacity** | moment, e.g. 900 kN m; a bare number is kN m | at the ground line, instead of a computed one; higher up it is lowered with the taper; bending only, as above |
| **elasticity** | stress, e.g. 210 GPa; a bare number is GPa | its modulus: P-Delta, what the pole's bending under its loads adds to its moments. Empty: none, the moments first order, the usage too low — said **NOT ON THE SAFE SIDE** here, on the result and in the head line, where the pole counts as *without the pole's elasticity*, not *ready to calculate* |
| **density** | e.g. 7850 kg/m³ | the pole's own weight, in its axial force and the P-Delta model. Empty (and no cross-section whose material gives one): the pole has no weight of its own — said **NOT ON THE SAFE SIDE** here and on every result; **Take a material's density** offers those of the cross-section library's materials |
| **drag** | a number; empty: round 1.2, polygon 2.1 / cos(180°/n) | the shape factor on the wind on the shaft (pressure × drag × diameter). Empty (decided 2026-12-06 and 2026-12-08): a round pole takes 1.2, SIA 261 Tableau 72's largest for bars and tubes (conservative: most poles at a design pressure take 0.5–0.7 there — type it to take it); a polygonal pole of n sides takes the member wind's 2.1 for a polygonal tube (SIA 261 Tableau 71's boxes; a polygon is not in the table: assumed, conservative) on its width across the corners — 2.27 for 8 sides, 2.17 for 12 on the diameter across flats; a pole of many sides takes less: type its drag ([The pole's drag](../theory/structures-fe.md#the-poles-drag); [in the results](structure-results.md#the-poles-drag)) |

**take…** beside an empty yield stress or elasticity offers the values of
the cross-section library's materials, for wood the strength class's 5 %
modulus (on the safe side); a typed value wins.

The arms of a pole are drawn only: they are neither designed nor checked
here, and neither is the foundation. Their weight, and the wind, ice and
snow on them, are not in the shaft's check either, which is not on the
safe side ([Pole check](../theory/structures-fe.md#pole-check)); in
OHL-Structure they can be typed as forces at points in the structure's
load cases.

Under them: the number of capacity rows by height (`[[pole.capacity]]`,
edited in the file), then what level 3 still lacks, or *The pole check
can read the pole (level 3)*. Each change is one undo step.
How the pole is checked: [Pole check](../theory/structures-fe.md#pole-check).

## Choose the members

**Design › Choose the members…**: for each member group of a level 3
structure, the lightest section of the section library that passes the
design check and its limits and can still be bolted; it proposes, you
accept (Apply, one undo step). Its window, every control, the bolts and what is on
the safe side: [Choose the members](member-sizing.md); the method:
[The member sizer](../theory/member-sizing.md).

## Create the members from the outline

**Design › Create the members from the outline…**: for an outline (a
level 2 structure whose members are sticks), which section each member
gets so that it becomes a level 3 design that passes its design check;
it proposes, you accept (Apply, one undo step). Its
window and every control: [Create the members from the
outline](outline-members.md); the method: [Members created from an
outline](../theory/outline-members.md).

## Continuous members

**Design › Continuous members…** (towers): which pairs of members run on
through their joint as **one part** — a leg running through a panel
point, a chord through an arm's joint — instead of ending there.

![The Continuous members window on the example lattice tower: the pairs in line of the same section at their joints, each with a tick, Tick all, Tick none, and Apply with the number of changes](../images/structure-app/structure-continuous-members.png)

| Control | What it does |
|---|---|
| **User guide ↗**, **(?)** | this section; what the window does |
| **Tick all**, **Tick none** | ticks every pair, or none |
| a tick per pair, *member into other at joint* (*(one part now)* when it is already) | the pairs that can be one part: members **in line within 1°**, of the **same cross-section, roll and reference**, meeting at the joint. At first every pair is ticked (proposed); nothing is set by itself. With none: *No pair in line of the same section.* |
| **Apply (n)** | writes the changes — pairs ticked made one part, pairs unticked that were one part made two ends again — in one undo step; greyed *Nothing changed* while nothing differs |
| **Cancel** (or Escape) | closes without writing |

**What changes** ([theory](../theory/joint-laps-splices.md#continuous-members)):

- **no connection is checked** at that joint for the two ends: no bolt
  shear, bearing, net section or block shear (no holes); the tension there
  is the gross section; no cut, no shift and no bolts there;
- the end is **concentric** ("continuous into …"): the slenderness takes
  the concentric case there (ASCE 10-97 3.7.4.2);
- the end is **not taken as restrained** against rotation from the
  continuity and the **buckling length is unchanged** (joint to joint) —
  both **on the safe side**;
- the **analysis is unchanged**: the two members already share the
  joint's node; with the analysis option *end releases* on, a continuous
  end is never released (it is not a bolted end);
- the Detail view draws one solid, the lists count one part.

A pair made continuous where the steel is in fact spliced loses the
splice's checks: make a pair continuous only where the member runs
through.

## Weight & quantities

(2026-11-19; built, in active development.) **Design › Weight &
quantities** (a panel, towers only) counts and weighs what the tower is
built from and says which self-weight a run takes. It counts again in the
background whenever the file or the libraries change (a few tenths of a
second on a real tower of 1 000 joints).

![The Weight & quantities panel on an invented joint: the Self weight choices (larger of counted and factor, dead-load factor only, counted mass only), the totals of members, plates and bolts with their light count, the counted mass against the members × the dead-load factor, the notes as headings with their numbers, Not on the safe side (2) in red and Notes (2), and the bill of materials](../images/structure-quantities.png)

1. **Self weight** — where a run's self-weight comes from once every joint
   is defined (one undo step; `self_weight_from` in the file, version 19):
   - **Larger of counted and factor** (the default, until the counting is
     validated): where the weight loads the tower, the larger of the
     counted mass (heavy count) and the members' steel × the dead-load
     factor; where it holds the tower (cases whose self-weight factor is
     below 1), the lesser of the light count and the members × the factor.
     The counted mass can only raise a load.
   - **Dead-load factor only**: as before; a run says NOT ON THE SAFE SIDE
     where the counted mass is above it (the self-weight taken is then too
     low).
   - **Counted mass only**: the counted mass alone — NOT ON THE SAFE SIDE
     until the counting is validated (galvanising, fillers and fittings
     are not in it, so the weight can be too low where it loads the tower;
     the default bounds both sides).

   The line under it says what a run takes now; the run's notes say which
   value governed.
2. **The totals**: per kind (members, plates, covers, bolts, welds) the
   pieces (**count**), the mass (**mass [kg]**) and the **light count
   [kg]**, the **total**, and the counted mass against the members × the
   dead-load factor (as a factor and in per cent). Under them the notes, as
   headings with their numbers that open to short lines and these to the whole
   text ([how](desktop-app.md#the-notes-of-a-result)): in red **Not on the
   safe side (n)**, what makes the mass too low; **Notes (n)**, how each part
   was weighed and what else to know.
3. **Bill of materials (n lines)** (folded): one line per **kind** and
   **item** — a member's cross-section, `plate 10 mm S355`, `cover 8 mm`, a
   bolt by its library id or `M16 8.8` and its grip, `fillet a 6 mm` —
   with the **count**, the **quantity** (length, area or pieces) and the
   **mass [kg]**; *automatic* where the automatic joint layout laid the
   parts out, *estimated* where a mass is estimated (a bolt without a mass
   in its library, a weld without a size, a plate outline worked out round
   its bolts).
4. **Joints not defined (n), their parts not counted**: each with why
   (members without a connection, left for a hand detail, a bolted end
   without bolts, a plate without an outline).
5. **Bill of materials (xlsx)…** writes the bill, every part, the joints
   not defined and the notes as a workbook (also File › Export).

What is counted, from which records, both counts and the switch of the
self-weight: [Weight and quantities of a lattice tower](../theory/structure-weight.md).

| Field | What it does |
|---|---|
| Self weight | Larger of counted and factor (default) · Dead-load factor only · Counted mass only (not on the safe side) |
| Bill of materials (xlsx)… | asks where, writes the workbook (greyed until counted) |

**Good to know**

- The **heavy count** takes each doubt on the heavy side (holes not
  deducted, a weld without a size at the largest throat SIA 263 allows,
  both sides): the weight that loads the tower. The **light count** takes
  them on the light side (holes deducted, members to where their steel
  stops): for the cases whose self-weight factor is below 1 (the weight
  holding the tower: uplift, overturning) a run takes the lesser of it and
  the members × the factor.
- Not counted (said): galvanising, fillers and packs, step bolts, ladders
  and other fittings not modelled as parts, the washers of a bolt without
  a library mass, the welds of a welded member end.
- A run says in its notes which self-weight it took and why; the
  structure report has a section *Weight and quantities*.
- The line's checks in OHL-Design keep the dead-load factor (the core has
  no joint details).
