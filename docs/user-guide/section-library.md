# Cross-section library (`.ohlsec`)

A **cross-section library** holds standard profiles — angles, channels, I and
H cross-sections, tubes, round bars, pole shafts — and their materials. A
structure at [level 3](structure-library.md#detail-levels) refers to its
cross-sections there by id, so every structure of a project line shares one
set of profiles
(see [How structures refer to it](#how-structures-refer-to-it)).
OpenOHL computes each profile's properties from its dimensions; values
you give replace the computed ones.

The profiles you build with are **your data** (supplier tables, drawings).
So that a project does not begin empty, OpenOHL ships
[libraries of common European sizes](#the-libraries-to-start-with) and, to
try the program with, [invented examples](#the-shipped-examples).

The file is TOML with units on every quantity, like the other libraries;
an unknown key is an error that names it.

```toml
format = "ohl-sections"          # optional header
version = 1
name = "Project sections"
description = "Angles and tubes of the tower family"
default_material = "steel-a"     # for sections naming no material

[[material]]
id = "steel-a"                   # letters, digits, - _ .
name = "Steel A"
elasticity = "210 GPa"           # E
shear_modulus = "81 GPa"         # G (default E / 2.6)
density = "7850 kg/m3"           # default 0
yield = "355 MPa"                # fy, optional
ultimate = "490 MPa"             # fu, optional
partial_factors = { gamma_m0 = 1.0, gamma_m1 = 1.1 }   # optional, by name

[[section]]
id = "L-61x7"
name = "Angle 61 × 7"
description = ""
shape = "equal_angle"
material = "steel-a"             # optional: default_material
h = "61 mm"
t = "7 mm"
r = "8 mm"                       # root radius (default 0)
```

Partial factors are kept by name for the code checks (plugins) that will
use them; OpenOHL itself does not read them.

**One grade's thickness variants** (`grade`, version 3, 2026-12-09): a
steel's thicker sections often lie under a material of their own with a
lower yield strength (e.g. `steel-a` up to 16 mm and `steel-a-16` above).
Give both materials the same `grade` and the member sizer (Choose the
members, Create the members from the outline) takes their sections as
**one family**: one list ordered by mass, each section checked with its
own material's strength, so a group can step from a thin angle of one to a
thick angle of the other:

```toml
version = 3
[[material]]
id = "steel-a"
grade = "steel-a"
yield = "355 MPa"                # … the other values as above
[[material]]
id = "steel-a-16"
grade = "steel-a"                # the same grade, over 16 mm
yield = "345 MPa"
```

Without `grade` each material is a family of
its own, as before. Nothing else reads it. The library editor's material
form has a **grade** field (below); writing one raises the file to
version 3. **The same profile twice** in one family (the same mass, area
and radii of gyration, e.g. an angle listed under both materials of a
grade): the member sizer takes only the one with the higher yield
strength (as high: the first by id) — the other is never the better
choice — and says which it left out (question 17, 2026-12-09); a group
whose own section is the one left out keeps it as its start.

## The libraries to start with

*2026-12-25, built, in active development, not approved yet.* Common
profiles and steels from free data, in `libraries/start/sections`:

| Name | File | What it holds |
|---|---|---|
| **European steels** | `european-steels.ohlsec` | S235, S275, S355 and S460N, each up to 16 mm and over 16 up to 40 mm thick |
| **European equal angles** | `european-equal-angles.ohlsec` | 55 sizes, `L20x3` to `L200x26` |
| **European unequal angles** | `european-unequal-angles.ohlsec` | 37 sizes, `L50x30x4` to `L200x100x16` (`h` the long leg) |
| **European channels** | `european-channels.ohlsec` | 23 sizes with parallel flanges, `UPE80` to `UPE400` and `UAP80` to `UAP300` |
| **European round tubes** | `european-round-tubes.ohlsec` | 198 sizes, `CHS60.3x2.6` to 1219 mm, for members and poles |

> **Compare every size and strength you use with your supplier's before a
> real design.** They are not a maker's table, and whether a size is still
> in the standard or rolled today is not checked.

They are offered by name, beside the examples that say *(invented)*:

- in OHL-Structure's **Libraries** panel, under **Shipped with OpenOHL**:
  **Bring** copies one beside the structure;
- in **File › Import › Cross-section libraries**;
- in **New structure…**: *Copy European angles, their steels and metric
  bolts beside it* (not ticked by default);
- in [Create the members](outline-members.md) and [Choose the
  members](member-sizing.md) where there is no angle to choose from.

**Nothing is taken by itself.** A library counts once it is in the
`Sections/` folder of a structure, so what a structure has to choose from
does not change with a new version of the program. It then counts for every
structure of that folder. In OHL-Design a project takes the `Sections/`
folder beside it as before; `ohl` takes `--sections
libraries/start/sections`.

**The steels.** Every profile names S355, `s355-t16` up to 16 mm thick and
`s355-t40` above; for another steel make copies of them, a whole file at once:
[The same profiles in another steel](#the-same-profiles-in-another-steel). The steels come
with the profiles. Where a library of yours has steels of the same ids
already, yours are kept and the message says which file they are in; where it
has some of them only, nothing is brought and the message says why.

**The member sizer** ([Choose the members](member-sizing.md)) keeps each
group in its own family, the same shape and the same steel: a structure
whose members have the invented angles stays with those after the European
ones are brought. Two cases to know:

- members of a **steel of your own whose id or `grade` is `s355`** are one
  family with these angles: there are then more to choose from, and a lighter
  one may be chosen;
- **Create the members** starts, unless you choose a family, from the equal
  angles of the steel that has the most of them. Beside the fifteen invented
  ones that is the European series; of copies in several steels, as many in
  each, the lowest yield strength.

A longer family takes longer to try, each size is one check
([measured](member-sizing.md#how-long-a-longer-family-takes)).

**How far each value was checked** (2026-12-25)

| What | From | Checked |
|---|---|---|
| Dimensions of the equal angles | Blueprints (MIT licence) and BOLTS (LGPL-2.1-or-later); each entry says which, and *one source only* where it is one | the sizes both have agree |
| Dimensions of the unequal angles, tubes | Blueprints, *one source only* but for three angles | one against BOLTS, two against a maker's sheet |
| Dimensions of the channels | BOLTS | the same in IfcOpenShell |
| Area and second moments of the angles | worked out from the dimensions with the root radius and both toe radii, rounded down to four digits | calculated a second time by a test of the program: at most 0.2 % below, never above; the same calculation for the 80 equal and 6 unequal angles of two makers' tables gives their values within 2 %, the least second moment, which counts for buckling, up to 1.6 % **above** a table's rounded value |
| Steels | **minimum** values, as steel makers publish them for EN 10025-2 and -3; the tensile strength the lower end of its range | Eurocode 3's own table gives more for some; the lower was taken |

No design code's factor is in any of them. Not there: rectangular tubes,
I- and H-sections, channels with sloped flanges (the program does not draw
those), American profiles (whether the only source found may be passed on is
not known).

The licences and the authors' notices are in `libraries/start` beside the
programs and in `THIRD-PARTY-NOTICES.txt`.

## The shipped examples

Two files in `libraries/sections`, both **invented** (every name says so;
no maker rolls these sizes): to try with, not to build with.

| File | What it holds |
|---|---|
| `example-sections.ohlsec` | one profile of each shape, to see the format |
| `example-angles.ohlsec` | a series of fifteen equal angles, 43 × 4 to 253 × 25 mm, of an invented steel (yield strength 330 MPa): wide enough to size a lattice pylon with [Create the members](structure-design.md#create-the-members-from-the-outline) and [Choose the members](structure-design.md#choose-the-members) |

A new structure takes both along (*Copy the example cross-sections, bolts
and insulators beside it*). Where a structure's libraries hold one equal
angle or none, the two windows say so and offer **Bring the European equal
angles** and **Bring the example angles (invented)**.

## Shapes

Cross-section axes: **y** along the width `b`, **z** along the height `h`.
`iy` is about y — the strong axis of an I-section. Positions (the
centroid) are measured from the lower left of the profile's outline box:
the heel of an angle, the back of a channel's web at its bottom flange.

| `shape` | Dimensions | Drawn as |
|---|---|---|
| `equal_angle` | `h`, `t`, `r` | legs `h` along y and z from the heel |
| `unequal_angle` | `h` (along z), `b` (along y), `t`, `r` | the same |
| `channel` | `h`, `b`, `tw`, `tf`, `r` | web along z, flanges towards +y, parallel flanges |
| `i_section` | `h`, `b`, `tw`, `tf`, `r` | I and H sections, parallel flanges |
| `rectangular_hollow` | `h`, `b`, `t` | sharp corners |
| `circular_hollow` | `d` (outside), `t` | tube |
| `round_bar` | `d` | solid |
| `polygonal_hollow` | `sides`, `d` (across flats), `t` | a pole's shaft, a side at the bottom |
| `general` | `h`, `b` (outline box) | nothing computed: give `area`, `iy`, `iz` (and what else is needed) |
| `double_angle` | `h`, `b`, `t`, `r`, `gap`, `back` | two angles back to back: the legs back to back along z, `gap` apart, the other legs along y pointing away from each other at the bottom |
| `star_angle` | `h`, `b`, `t`, `r`, `gap` | two angles heel to heel in a star, the second turned 180°: legs `h` along ±z, `b` along ±y, the backs `gap` apart both ways |
| `cross_angle` | `h`, `t`, `r`, `gap` | four equal angles heel to heel round a point: a cross of double legs, the backs `gap` apart both ways |
| `double_channel` | `h`, `b`, `tw`, `tf`, `r`, `gap` | two channels of the `channel` dimensions back to back (2026-11-04; built, in active development, not approved yet): webs along z, `gap` apart (required, 0 when they touch), flanges pointing away from each other — symmetric about both axes; each channel's own properties for buckling between the stitch bolts, the torsion the two channels' sum, the warping left out (on the safe side) |

`r` (root radius, the fillets between the plates) may be left out (0). A
dimension a shape does not take is an error ("b is not a dimension of
equal_angle").

### Built-up members

*2026-11-02, built, in active development, not approved yet.* A member
made of several angles bolted together (by stitch bolts along it, with a
filler or gusset plate between them) is one of the three built-up
shapes, each made of one angle of legs `h` and `b` and thickness `t`:

- `b` may be left out: equal legs. A `cross_angle` takes equal legs only.
- **`gap` is required**: the space between the angles' backs — the filler
  or gusset plate's thickness, `"0 mm"` when they touch. There is no
  default: a missing or negative gap is an error. A star's and a cross's
  gap is the same both ways.
- `back` (`"long"` or `"short"`, a `double_angle` with unequal legs only):
  which legs lie back to back. With equal legs it may be left out.

```toml
[[section]]
id = "2L-80x60x6"
name = "Two angles 80 × 60 × 6, short legs back to back (invented)"
shape = "double_angle"
h = "80 mm"
b = "60 mm"
t = "6 mm"
r = "7 mm"
gap = "10 mm"                    # the filler plate
back = "short"

[[section]]
id = "4X-90x8"
name = "Four angles 90 × 8 in a cross (invented)"
shape = "cross_angle"
h = "90 mm"
t = "8 mm"
r = "9 mm"
gap = "12 mm"                    # the gusset
```

Their properties are those of the angles **acting together** (the
parallel-axis theorem over the drawn angles, root radii included): the
area, the second moments about y, z and the principal axes — a star's lie
at 45°, about the diagonal through both angles the smallest —, the
elastic and plastic moduli, the wind width (the whole outline, the gap
included) and the weight. The **torsion constant** is the sum of the
angles' (they are joined only at the stitch bolts, so they do not form a
closed cell). Each angle's own properties are kept too: OHL-Structure's
form shows **iv, one angle**, its smallest radius of gyration, with which
it buckles on its own between the stitch bolts. The checks do not use it
yet (the rules for built-up members are a later stage), and the member
is drawn as the outline with the gap filled.

## Properties

Computed for every shape (`Section::properties`):

| Property | Key to give it | Unit | |
|---|---|---|---|
| area A | `area` | `mm2`, `cm2` | |
| second moments about y, z | `iy`, `iz` | `cm4`, `mm4`, `in4` | about the centroid |
| product ∫yz dA, principal values and angle | `iu`, `iv` | `cm4` | angles: u major, v minor |
| torsion constant | `it` | `cm4` | see below |
| elastic moduli about y, z (and u, v) | `wel_y`, `wel_z` | `cm3`, `mm3`, `in3` | second moment over the farthest fibre |
| plastic moduli about y, z | `wpl_y`, `wpl_z` | `cm3` | about the axis halving the area |
| radii of gyration about y, z, u, v | `gyration_y`, `gyration_z`, `gyration_u`, `gyration_v` | `mm` | √(I / A) |
| shear areas along y, z | `shear_area_y`, `shear_area_z` | `mm2` | see below |

A given value replaces the computed one; radii of gyration you do not
give follow from the final area and second moments, principal values you
do not give from the final `iy`, `iz`.

What is exact and what is approximate:

- **Area, centroid, second moments, principal axes, elastic and plastic
  moduli** are exact for the drawn shape, root radii included. Not drawn:
  the toe radii of angles and flanges, sloped flanges, the corner radii
  of rectangular tubes (sharp corners). For a profile whose table values
  include those, give the table's values.
- **Torsion constant**: exact for tubes and round bars; Bredt's formula
  on the mid-wall line for rectangular and polygonal tubes; the sum of
  b·t³/3 over the plates for angles, channels and I-sections (fillets
  left out).
- **Shear areas**: the plates parallel to the shear for angles, channels,
  I-sections (web between the flanges; both flanges) and rectangular
  tubes (in proportion to the sides); half the area for round and
  polygonal tubes; 0.9 A for a round bar.
- **Built-up shapes**: as their angles above; the torsion constant is
  the sum of the angles' (b·t³/3 each, fillets left out); the shear
  areas the sum of the angles'. The angles act together as one section:
  how far that holds depends on the stitch bolts (checked later, not
  yet).
- A `general` cross-section has only what you give; its elastic and plastic
  moduli and torsion constant stay unknown unless given.

## Wind on the profile

The body wind of a level 3 structure is computed from the surface of its
profiles (the [member wind](structure-analysis.md#member-wind-body-wind-at-level-3)
of the finite-element check). `Section::wind_width(direction)` gives the profile's **width
seen by the wind**: the extent of its outline normal to a wind blowing
in the cross-section's plane at `direction` (from y towards z). Per metre of
member, the projected area is that width × 1 m
(`wind_area_per_length`).

Approximation: the silhouette of the whole outline. An angle's two legs
do not shield each other (at 45° the width is the diagonal extent of the
legs), a tube's width is its diameter in every direction, and no drag
factor is applied here — the member wind applies the drag factor: the
structure model's `drag`, or the library's wind factors below. A
`general` cross-section's width is that of its outline box.

## Wind factors for structures (`[wind]`)

A library file may hold one `[wind]` table: the **drag and shielding
factors** of a design code for the member wind of lattice structures. They
are **data** — from a design-code plugin (its `structure-wind`, written as
`<plugin>-wind.ohlsec` into the cross-section library, see [Design
codes](design-codes.md#wind-factors-for-structures)) or typed from your
standard. OpenOHL ships none.

```toml
[wind]
source = "my code, parameter file of 2026-10"   # shown with the results
drag = { equal_angle = 2.0, circular_hollow = 1.2 }   # per shape (invented)
member_law = "inclination"        # version 2; "sin2": the old law, comparison only

[wind.inclination.equal_angle]    # version 2: factor on an inclined member's force
angle = [0, 30, 60]               # β, degrees from the member's normal: 0, rising, ≤ 90
factor = [1.0, 0.9, 0.7]          # invented

[wind.face_drag]                  # a lattice face's drag by its solidity ratio
solidity = [0.1, 0.3, 0.5]        # rising, 0–1
factor = [3.0, 2.6, 2.2]          # invented

[wind.shielding]                  # factor on the members of a face behind another
solidity = [0.1, 0.3, 0.5]        # of the face in front, rising, 0–1
spacing = [0.5, 2.0]              # optional: distance between the faces / breadth
factor = [[0.9, 0.7, 0.5], [1.0, 0.8, 0.6]]   # a row per spacing (one flat row without)
```

Every part is optional. `drag` and `inclination` keys are the shapes of
the table above. `inclination` (format version 2, 2026-11-15: a file using
it or `member_law` says `version = 2`) is the factor on the force normal
to a member at the angle β between the wind and the member's normal,
linear between the angles, beyond the last angle its factor tapered with
the projected area (× cos β / cos β_last); a
shape without a curve takes SIA 261:2014 Tableau 74's, from the bundled plugin `sia263`.
`member_law = "sin2"` puts back the cross-flow law sin²θ for comparison —
not on the safe side (it gives inclined members less wind than the
default), said in every result.
Values between the table's points are interpolated linearly (bilinear with
`spacing`); **outside the table's range nothing is taken**: a face's
solidity outside `face_drag` falls back to the shape's drag, a member
behind a face outside `shielding` is not shielded, and the notes count
them. Shielding factors are 0–1 (0: a code that puts the whole force on
the near faces, with a face drag for the whole cross-section). A folder holds one
`[wind]` table at most: a second one in another file is an error naming
it.

What the member wind does with them — the faces of the lattice found from
the geometry, their solidity ratios, which face is in front of which
member — is in [Wind on lattice structures](../theory/structure-wind.md).
Without a `[wind]` table (and no `[analysis] drag` in the structure) the
member wind takes each shape's force coefficient of SIA 261:2014 Tableaux
71 and 72 and the inclination factors of Tableau 74, nothing shielded,
and the results say so.

## Typing cross-sections in OHL-Structure

**Design › Cross-sections & materials**, tab **Cross-section library**, lists the
cross-sections of the library the structure reads (`--sections`, else
`Sections/` beside the structure file; started from the line application,
the project line's library, which OHL-Design keeps in the project when a
file there changes) with their shape, material, area, file and how many
members of the structure use them; one line says which wind factors the
library has.

- **+ New cross-section** opens the form: id, name, description, **shape** (the
  shapes above), **material** (the library's materials, or the file's
  `default_material`) and the shape's dimensions typed with their units
  (`61 mm`; a number alone is taken in mm, and written so; `sides` a number, `back` long or short); a `general`
  cross-section takes its area and
  second moments. The **properties** are computed as you type — area,
  second moments about y, z and the principal axes, torsion constant,
  elastic and plastic moduli, radii of gyration, centroid, and the weight
  per metre (area × the material's density) — by the cross-section library
  itself, so they are the values the checks use. What is wrong is said in
  the library's words (a missing dimension, plates that do not fit, a
  length without its unit, an id another file of the library has); a
  material the library lacks is a warning. **Save** writes the cross-section
  into its file (new cross-sections go into the file chosen, the first by
  default; with no file yet, `sections.ohlsec` is made).
- **✏** edits a cross-section in place (its other keys — properties given,
  comments — kept; dimensions the new shape does not take removed),
  **copy** duplicates it (a free id, `L-61x7-copy`), **🗑** deletes it after
  asking (saying how many members of the structure use it).
- Each change is written at once and is **one step of Edit › Undo**, in
  order with the structure file's edits (a change made outside since is
  not undone, and said).
- Members then pick the cross-section in **Design › Member cross-sections** and
  **Groups**: their cross-section lists hold the library's cross-sections first, then
  the file's own `[[section]]` tables. **With more than twenty** the list has a
  search above it (words of the id, the name and the shape, sizes by their
  numbers: `l100 10`, `round 168`) and a heading per shape; within a shape the
  order is the library's own. The Cross-section library's own list has the
  same search, there also by steel and file.

**Materials** (2026-10-25), below the cross-sections: the library's
materials with their grade, E, G, density, fy and fu and their file. **+ New
material** opens the form: id, name, description, **grade** (2026-12-09:
the steel grade it is a thickness variant of — materials naming one grade
are one family for the member sizer (above);
empty: none written; writing one raises the file to version 3), `elasticity` (E,
required), `shear_modulus` (G; empty: E / 2.6, Poisson's ratio 0.3, as the
library takes it), `density`, `yield` (fy), `ultimate` (fu), each typed
with its unit (`210 GPa`, `7850 kg/m3`), and the **partial factors** as
`name = value, …` (`gamma_m0 = 1.0`). What is wrong is said in the
library's words; an id a material of another file of the library has is
refused, new or renamed, with both files named (2026-12-25: the library is read as
a whole and would not read any more). **Save** writes it into the file chosen for new
cross-sections. **✏** edits one (its comments kept; renamed, the file's
cross-sections naming it and its `default_material` follow), **copy**
duplicates it, **🗑** deletes it — refused while a cross-section of its file
names it or it is the file's `default_material`. Each change is one step
of Edit › Undo, as for the cross-sections.

### The same profiles in another steel

*2026-12-25, built, in active development, not approved yet.*

**What it does.** **Same profiles in another steel…**, beside *+ New
cross-section*, copies cross-sections of the library, one or a whole file, into
another steel the library has: `L100x10` of S355 becomes `L100x10-s235`. Each
copy gets the steel's entry **for its thickness**; what no entry fits is
refused and said. The cross-sections copied, and the members that have them, stay
as they are.

![The form in the Cross-section library tab: steel s235 with its two entries, up to 16 and up to 40 mm, the file of 55 equal angles ticked, what is written and one bar refused; below it the list with its ticks](../images/structure-tools/steel-copies.png)

1. Open **Design › Cross-sections & materials**, tab **Cross-section library**, and
   press **Same profiles in another steel…**.
2. Choose the **Steel**. Not among them? Add its materials first (**+ New
   material**, one per range of thickness with the same **grade**, or bring the
   [European steels](#the-libraries-to-start-with)).
3. Tick a **Whole file**, or single cross-sections in the list below; with a
   search, **Tick all listed** ticks what it finds.
4. Read what will be written and what not; **Write the copies**.

| Setting | Default | What it does |
|---|---|---|
| **Steel** | none | the materials that name one **grade** are one steel; a material without a grade is one by itself |
| **up to … mm** beside each material | read from the end of the material's id: `-t16` is up to 16 mm | up to which thickness its strength is given. Where the id does not say it, type it from the steel's table; until then no profile takes that material |
| **Whole file** | not ticked | ticks or unticks all cross-sections of the file |
| **copy** (list) | not ticked | one cross-section; **Untick all** clears them |
| **Write the copies** | — | writes them into one file beside the others: `european-equal-angles-s235.ohlsec` where all are of one file, else `profiles-s235.ohlsec`; added at its end if it is there. Where the library is a single file, into that one. **One step of Edit › Undo** |
| **Cancel** (Escape) | — | nothing is written |

**Which entry a profile gets**: the one with the smallest range its thickness is
in. The thickness is that of its **thickest** plate, on the safe side: of a channel
or an I-section the larger of web and flange, of a tube the wall, of a round
bar the diameter. A profile thicker than every range is refused ("60 mm thick:
s235 is given up to 40 mm only"), never given a strength for thinner plates; so is a
`general` cross-section, whose plates are not known.

**No id twice**: refused too are a profile that is in the steel already (under
whatever id) and a copy whose id another cross-section has. Pressing it again
therefore writes only what is new.

**What the copies keep**: dimensions, given properties, comments, the
description (where the dimensions are from) and once, in the file, the head of the file
they are from with its sources and licence. Whether a mill sells a size in
that steel is not known to the program: ask your supplier.

**What follows**: the copies are a [family](member-sizing.md) of their own for the
member sizer, so groups of the first steel go on choosing among theirs. The
strengths are those of the materials: no value is changed.

## Several files

The applications and `ohl` read one cross-section library: the project
line's, or the file or folder given. Libraries can be merged in code
(`SectionLibrary::merge`: a cross-section or material whose id is already
there is left out, the earlier one wins); a user's own cross-section library
beside the project's is not read yet. In one file
an id given twice is an error; a folder of `.ohlsec` files is read in
name order, an id in two of them an error. A material a cross-section names
may be in another file read together; a material missing from all of
them is reported.

## How structures refer to it

A member of a structure (in its type's `.ohls`, or a separate `.ohlfe`
model) names its cross-section by id,

```toml
[[member]]
id = "leg1"
nodes = ["B1", "A1"]
section = "L-61x7"
```

and the id is looked up **in the project's cross-section library first, then in
the structure's own `[[section]]` tables** (read by the finite-element
check, [Structure analysis](structure-analysis.md#structure-models-ohlfe)):
the profile's properties and its material's E, G, density and yield. An
id in neither is refused, naming it. A structure file alone does not
check its ids against a library: the structure model does, when it is
built.

In a project the cross-section library is stored like the other library kinds
of the project file, per project line (kind `sections`), so every
structure of the line uses the same profiles: when the project opens
without one, the `.ohlsec` files of the `Sections/` folder next to it
(else those next to it) are copied in — never the shipped example — and
exported with the other libraries (see [Library
editors](library-editors.md)). For a line file the `Sections/`
folder (else the files next to it) is read directly. `ohl line` and `ohl
structures fe` take `--sections <file|folder>`; `ohl line` reads the
`Sections/` folder next to the line by default.

Member groups (one cross-section for many members) are set in the structure
application (**Design › Groups**): the group's cross-section is written on
each of its members, so it resolves the same way.
