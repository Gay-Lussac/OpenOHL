# Structure analysis (`.ohlfe`, `.ohlp`)

Besides the allowable spans and load trees of a structure type ([Structure libraries](structure-library.md#capacity)), OpenOHL can check a structure by **analysis**:

- a **structure model**: a 3D finite-element model of a lattice tower, frame or guyed mast — member forces and how much of its capacity each member uses. It is the members of a type that is a full design ([detail level 3](structure-library.md#detail-levels): every member with a cross-section, a joint with a `support` — springs alone do not count), in the type's own `.ohls`; or a separate `.ohlfe` file the type names;
- a **pole** (`.ohlp`, or the structure's own `[pole]` table): wood, steel or concrete pole — bending moment along the pole against its moment capacity.

Every structure of that type is then checked in every load case with the factored attachment loads ([Load cases](loads.md)). The theory is in [Structure analysis](../theory/structures-fe.md).

```toml
# In the structure type (.ohls), before the [[point]] tables:
model = "DL380-tangent.ohlfe"   # optional: a separate model, relative to the .ohls file
pole = "wood-14m"               # id of a .ohlp file in the same folder (or its file name),
                                # or a [pole] table in the file (Structure libraries › Poles)
```

In a project, the `.ohlfe` and `.ohlp` files of the structure folder are copied into the project file when it opens, and read from there after (see [Library editors](library-editors.md)); a model in a subfolder is not, so keep them next to the `.ohls`.

All values in these files are **your data** (drawings, supplier tables, the pole manufacturer or the design code). OpenOHL ships only invented examples: `examples/synthetic-line/Structures/type-02.ohls` (a small lattice tower, its members in the type) and `steel-pole-30m.ohlp`.

## Structure models (.ohlfe)

The tables below go into the structure type itself (a full design), or into a separate `.ohlfe` file with this header:

```toml
format = "ohl-structure-model"
version = 1
name = "Example tower"

[analysis]
nonlinear = true          # P-Delta (default); false: first order
self_weight = true        # members' weight × the load case's vertical factor (default)
drag = 1.0                # member wind: drag factor on the profiles (none: the shape's SIA 261 coefficient)
stabilise = true          # hold joint directions no member stiffens (default; below)
dead_load_factor = 1.0    # members' self-weight × this: bolts, plates (default 1; below)
# single_angle_moments = true  # also check a single angle's frame end moments (version 4; below)
# capacity = "plugin:<plugin>/<method>"  # or a plugin's member check (version 12; see below)
# capacity = "simple"     # member capacities: asce10-97 (default), sia263-2013 or simple (version 4; below)
# tension_compression = "none"  # tension-only members: no compression (version 6); default "buckling" (below)
# redundant_force = 2.5   # optional (off by default): redundant members also for 2.5 % of the braced member's compression (version 7; below)
# climbing_load = "1100 N"  # optional (off by default): every member for this vertical load at mid-length, alone (version 7; below)

[[material]]
id = "steel"
elasticity = "210 GPa"
shear_modulus = "81 GPa"  # default E / 2.6
density = "7850 kg/m3"
yield = "355 MPa"         # capacities need it (ASCE 10-97, or A·fy and W·fy)
# ultimate = "490 MPa"    # bolt bearing (ASCE 10-97; version 4)

[[section]]
id = "leg"
material = "steel"
area = "1500 mm2"
i_min = "80 cm4"          # buckling (default: the smaller of iy, iz)
# frames also: iy, iz, torsion (J), wy, wz; allowables instead of the yield:
# tension, compression (N), moment_y, moment_z ("kN m")

[[node]]
id = "B1"
point = ["-2.5 m", "-2.5 m", "0 m"]   # structure axes: x right, y ahead, z up
support = "pinned"        # fixed | pinned | a list of "x", "y", "z", "rx", "ry", "rz"
# spring = [kx, ky, kz, krx, kry, krz]  (N/m, N·m/rad)

[[node]]
id = "A1"
point = ["6 m", "0 m", "30 m"]
attachment = "A1"         # carries the type's point A1 (version 1: [set, phase])

[[member]]
id = "leg1"
nodes = ["B1", "L1A"]
section = "leg"           # the section library's first, then a [[section]] table
kind = "truss"            # truss (default) | frame | cable | tension (version 2)
# bending = true          # tension: also bends, as a frame (version 3)
# check = false           # a modelling member: solved, not checked (version 3)
k = 1.0                   # effective length factor for buckling
# lk = "2.4 m"            # or the effective length itself (instead of k × length)
# cut_from = "L1"         # a piece of member L1 cut at an attachment point: it buckles as L1 (version 8)
# capacity_tension = "180 kN"      # the member's capacities, instead of the computed
# capacity_compression = "95 kN"   #   ones (compression: buckling included)
# dead_load_factor = 1.3  # its self-weight × this, instead of [analysis]'s
# frame: reference = [0, 0, 1] (a direction in the local x–y plane), roll = "0 deg"
# or: orientation = "x+y-"  # an angle's legs (local y, z) towards +x and −y
#     (a roll with it turns them further: a correction, 2026-11-04)
# cable: pretension = "15 kN" (tension only)

[[load]]                  # optional: the model's own load case
node = "A1"
force = ["4 kN", "0 kN", "-9 kN"]
```

Units: lengths, areas (`mm2`, `cm2`, `m2`), stresses, forces as elsewhere; second moments in `cm4`, `mm4`, `m4`, `in4`; cross-section moduli in `cm3`, `mm3`, `m3`, `in3`; moments in `kN m`, `N m`, `kip ft`. A plain number is SI.

**Attachments**: a node with `attachment = "label"` (in a structure type, also a `[[point]]` with `node = "…"`) receives the factored loads at that point of the structure type (where strings hang): transverse along x, longitudinal along y, vertical downwards. A point cannot be put on a member (2026-10-21): to hang one part-way along a member, a joint is inserted on the member (the member split there, continuous) and the point is on that joint. A file written before that places a `[[point]]` along a member (`member`, `at`) is read so: a joint of kind attach inserted there, the member split into two continuous pieces, each buckling over the whole member ([theory](../theory/structures-fe.md#attachment-points-rigid-links-and-joints-on-members)). A joint carrying a point where only bars (trusses, cables, tension-only members) meet in a line or a plane cannot take a load across them: the solve is refused with the fix (make the members frames, or add a member to the joint). Version 1 models' `attachment = [set, phase]` names the point `A<set>-<phase>`. A loaded point without a node in the model is reported in the usage notes and its load is left out.

**Cross-sections from the cross-section library**: a member's `section = "<id>"` is
looked up first in the project's [cross-section library](section-library.md)
(`.ohlsec`), then in the file's own `[[section]]` tables; a library
cross-section of the same id as a table replaces it. Its properties are the
profile's (area, iy, iz, the torsion constant — iy + iz for a `general`
cross-section without one —, the minor principal second moment for buckling
(a table of the file that gives `i_min` alone: it counts about every axis; one that gives neither it nor both
`iy` and `iz`: a compressed member's buckling cannot be checked, said NOT ON THE SAFE SIDE with the member since
2026-12-26),
the elastic moduli) and its material's (E, G, density, yield; no
allowables, so the capacity comes from the yield). A library cross-section's
material missing, or an id in neither place, is refused, naming it. A
member whose cross-section comes from the library has a **profile**: it takes
the member wind (below). Without a cross-section library (a line file with no
`Sections/` folder, `ohl structures fe` without `--sections`) the tables
alone are read, as before.

**Members**: trusses take axial force only; frames are 3D beams (six degrees of freedom at their nodes); cables take tension only and may be pretensioned — a cable that would be compressed goes slack (guys); `tension` members are trusses in tension and in compression up to their own buckling load, bowed beyond it (slack without a second moment), without pretension (below). Truss-only nodes have no rotations. A model file with a `tension` member is version 2 (an older program says it is newer); one with `bending` or `check` is version 3.

**Members that are only part of the model** (`check = false`): a member that carries a load into the structure but is not real steel to be checked — what tower programs call a *fictitious* member: a rod an insulator hangs from, a link to an attachment point. It is solved like any other member and its forces are shown; it has no usage (*not checked (modelling member)*) and never governs.

**Supports and springs**: `support` fixes directions of a joint, `spring` holds them elastically (a foundation's stiffness: N/m for x, y, z, N·m/rad for rx, ry, rz). The **reactions** are reported at every joint with either: a fixed direction gives the support's force, a sprung one the spring's force (−k × its travel), translations and rotations alike, first order and with P-Delta — so Σ reactions balance Σ loads, self-weight included, whether the structure stands on supports, springs or both (the out-of-balance of OHL-Structure's FE results, the sum `ohl structures fe` prints). A direction given both a support and a spring does not move: the support takes everything, the spring nothing.

**Optional checks** (2026-11-15, both off by default; [theory](../theory/structures-fe.md#optional-checks-redundant-members-force-climbing-load)):

- `redundant_force = 2.5` — every **redundant member** (design class `redundant`) is also checked for that percentage of the compression in the member it braces: the member passing straight through its end joint (within 10°), its compression there in each load case. Checked in compression and in tension by the member's own capacities; its usage is the larger of its own force's and this one, and what governs says which (`[redundant force: 2.5 % of 100.00 kN, the compression of AM at M (the member it braces): 2.50 kN — governs; own force 0 %]`). A redundant bracing a redundant takes the percentage of that member's design force. Where no member passes straight through either end joint, the member says the check was not done (not on the safe side: its usage can be higher than shown). 1 to 2.5 % is common design practice (ASCE 10-97, commentary C3.7.4) — not a requirement of the standard: the percentage is yours.
- `climbing_load = "1100 N"` — **every member but cables, whatever its slope** (since 2026-11-25; before, only those within 30° of the horizontal), is checked for that **vertical** load at mid-length, **alone** (no load case, no factors), simply supported, its own weight added, against first yield (no permanent distortion; ASCE 10-97, commentary C2.2, suggests 1100 N): the part of the load across the member bends it, the part along it compresses it — taken whole, and it amplifies the bending (1/(1 − N/N_cr)). A flat member is checked as before; a vertical one in compression only. A member whose section lacks what the check needs (elastic modulus, yield strength, area or second moment) is listed as not checked, said not on the safe side. The results are a list of their own — *Climbing* in OHL-Structure's FE results, after the cases in `ohl structures fe` (and a `climbing` column in its CSV), a note in OHL-Design's structure usage — never part of a load case's usage. Effect, measured on 73 lattice towers: about twice as many members checked as with the flat ones only, half as many again over first yield (the added ones between 30° and 50° from the horizontal); a few milliseconds per tower.

On the command line `ohl structures fe --redundant-force 2.5 --climbing-load "1100 N"` sets them whatever the model says (`0` turns one off). In OHL-Structure: Design › Member cross-sections › Analysis, *redundant force [%]* and *climbing load* (empty: off).

**A joint moving far against its own members** (2026-11-15) is named in a warning, not refused: when a joint moves more than 10 % of its members' mean length relative to the mean of their other ends (and at least as far as that mean itself), the notes say `WARNING, NOT ON THE SAFE SIDE until checked: 1 joint(s) moved more than 10 % of their members' mean length relative to their other ends (a local near-mechanism, e.g. a flat grillage sagging; …): J 196 mm (20 % of 1.00 m)` — in OHL-Structure's FE results, OHL-Design's structure usage notes and `ohl structures fe`. A flat panel of trusses sagging under its own weight, or a joint held almost only in one plane, does that while the whole structure stays far below the refusal limit (half its size). Check those joints: brace them out of their plane, or make the members frames ([theory](../theory/structures-fe.md#second-order-p-delta)).

### Tension-only members

Tower programs model light bracing that buckles under a small compression as **tension-only**. `kind = "tension"` carries tension as a truss and compression **up to its own buckling load** and no more:

- its buckling load is the elastic (Euler) load \\( N_{cr} = \pi^2 E I_{min} / L_k^2 \\) from its own cross-section and length — \\( L_k \\) its `lk` when it gives one, else its `k` × its length, `k` = 1 by default (pinned ends);
- compressed less than that, it is a truss (a stocky tension-only member solves exactly as a truss);
- shortened further, it is **bowed**: it carries \\( N_{cr} \\) and no more (no stiffness of its own; its force stays);
- a cross-section without a second moment (`i_min`, `iy`, `iz` all 0) has \\( N_{cr} = 0 \\): the member goes **slack** in compression (force 0), as before.

This is the default law (`[analysis] tension_compression = "buckling"`, or no key). A model can instead say **no compression** (`tension_compression = "none"`, 2026-11-15): every tension-only member goes **slack** as soon as it is shortened, whatever its second moment — not even its buckling load is carried. Built, in active development, not approved yet.

- **Where**: OHL-Structure, Design › Member cross-sections, the Analysis row: tick *tension-only: no compression* (one undoable edit; the structure file is raised to version 14). A model file (`.ohlfe`) with the key is version 6. `ohl structures fe --tension-compression none` (or `buckling`) runs it so whatever the model says. OHL-Design's structure usage uses the structure type's setting.
- **What it does**: the compression those members would have carried goes to the other members — more load on the members they relieved, on the safe side for them (not a bound for every member of a statically indeterminate structure: where it matters, run both and take the worse). A joint held **only** by tension-only members that are shortened is then held by nothing: as for any joint of slack members (below), its own load across the free directions is held within the stabilisation's limits and listed in the notes; beyond them that load case is **refused**, the joint named, and the refusal adds `the model's tension-only members carry no compression (tension_compression = "none"): a joint held only by them when they are shortened is held by nothing`. Switch a model to see which structures then lose a support; nothing changes for a model until it is switched.
- **Said**: the notes read `model: tension-only members (no compression): 15 of 140 slack (4 solve(s)): D3, …` and a slack member's usage `slack (no compression)`.

With the default, the light compression real bracing takes is in the results, and a part held only by such members is not left free. They are not sagging cables (use `cable` for guys). The solver, the way tower programs do it:

1. solves the model with every member;
2. **bows** (or slackens) each tension-only member compressed beyond its buckling load, and **puts back** each bowed or slack one that the structure now loads less;
3. solves again, until the set does not change.

**Tension-only members that bend** (`kind = "tension"` with `bending = true`): tower programs also have tension-only *beams* — members that buckle away under compression but, while they are in, bend and twist like frames. Their bending holds what a tension-only truss cannot: a joint in the middle of a straight rod loaded across it (an insulator hung from the middle of a rod between two crossarm chords), the crossing of two diagonals whose halves are such members. While in the model such a member is a frame and is checked as one; bowed or slack it is a tension-only truss (its buckling load or nothing, no bending). An imported tower whose program calls these members tension-only beams should be imported with `bending = true` on them.

Tension-only members that meet at a joint on one line — a diagonal drawn in two halves through its crossing — count as **one tie**: they bow (or go slack) or come back together, by the tie's stretch from end to end, at the smallest buckling load of its halves (a half alone would only hang from the crossing). Where a joint on such a line is held by something else — a load, a spring, another member — the halves can carry different forces: when the tie would hide a compressed half, or when the set goes round (a cycle: some members going taut and slack in turn), the tie is **split** and its members switched one by one, and the iterations run again.

With P-Delta the set is found first order, then the model is solved with P-Delta from that set (each solve converged before the set is updated; the set is checked again after the P-Delta solve). Members left out together can leave a panel free to sway that one of them alone would hold — both diagonals of an X panel shortened by its legs under a heavy vertical load: one of them is stretched as soon as the panel sways. A solve that becomes a mechanism after members were bowed or slackened is therefore repeated with only the more shortened half of them out (down to one; when even one member's leaving makes a mechanism, the structure needs it beyond its buckling load — with no compression: needs it in compression at all — and the mechanism is reported).

A joint held only by members gone slack or bowed — the crossing of an X bracing whose compressed diagonal is out, a mid-joint of two such diagonals — has no stiffness of its own in some directions; the joint stabilisation (below) holds them **exactly as for a truss-only joint**, on the model of each solve's active members. Such a joint carries only what is loaded on it in that direction (its self-weight share, as for any stabilised joint; reported in the notes, refused above the same limits). Held within the limits, it is named in a warning at the end of the tension-only note (2026-11-15): `WARNING: 1 joint(s) held by the stabilisation where their shortened tension-only members would hold them (within its limits, not refused — check them): M`. Whether a member out is loaded again is judged with its joints there placed where the members out at them are in balance, so the two halves of a diagonal through a held crossing shorten alike.

Results: a **slack** member has force 0 and uses 0 % (`slack`); a **bowed** member's force is its buckling load (compression) and what governs says `bowed: carries its buckling load 0.83 kN — compression 0.8 kN of 355.0 kN`. A tension-only member's compression is checked against its given compression capacity, else the allowable compression, else area × yield — not against the Euler load again: the solve has taken buckling into account. The notes say `model: tension-only members (compression up to their buckling load): 3 of 140 slack, 12 bowed (4 solve(s)): D3, …; bowed (carry their buckling load): D12 0.83 kN, …` (the structure usage notes, OHL-Structure's FE results, where members are marked *slack* or *bowed*, and `ohl structures fe`). A model without tension-only members is solved exactly as before; so is one whose cross-sections give no second moment (all its tension-only members slack in compression, as before).

**Example** (`benchmarks/structures-fe`, `structfe-011`): an X-braced panel 4 m × 3 m, 10 kN across its top, diagonals of 1000 mm² and 1 cm⁴: the compressed diagonal (5 m) bows at π² × 210 GPa × 1 cm⁴ / (5 m)² = 0.83 kN, the stretched one carries 12.50 − 0.83 = 11.67 kN (12.50 kN without a second moment, the other then slack).

#### When the set does not settle (last resort, approximate)

When single members still go taut and slack in turn after the ties were split — or after 1000 solves in all — the program does **not** stop; as a last resort it:

1. keeps the members going round **active, as ordinary truss members** (they may then carry compression beyond their buckling load, which a tension-only member cannot);
2. solves again, the other tension-only members still switched as above (repeated if another set goes round; at worst every tension-only member is kept active);
3. **flags the result**: the notes say `tension-only members kept active because the set did not settle: D12, D14 — approximate (last resort)` (the structure usage notes, OHL-Structure's FE results, `ohl structures fe`); each of those members' usage says *kept active (did not settle)*; and the structure's usage is marked **approximate** — never a plain pass (the usage CSV's `incomplete` column says `approximate: fe (tension-only members kept active, set did not settle)`, `ohl line` lists the structures and cases, OHL-Design colours them as approximate).

No model tested so far needs it — the case that used to (a pair of diagonals in halves through a joint 1 mm off the line, held otherwise only by a weak spring) now settles with its ties split. If one does, check the members named and the part around them: a part the model holds only through them. A better update of the set, which would always settle, is on the roadmap for later.

**Joint stabilisation** (`stabilise = true`, the default). Lattice towers drawn as trusses — as most tower programs draw them — have joints that no member stiffens in some direction: a joint whose members all lie in one plane (the joints of a K or diamond bracing in a tower face, a bracing crossing joined at its crossing) is free across that plane; a joint of members on one line is free across the line; a chain of frames on one line, with no other frame and no rotational support at its joints, is free to spin about it. Solved as they are, such models are mechanisms. With stabilisation, when the solve finds a mechanism (or buckling), these directions are found from the geometry and held — exactly when the direction is along x, y or z (that degree of freedom removed, as a support would), else by a spring along it as stiff as the joint's stiffest member — and the model is solved again. A model that solves without it is solved exactly as before, bit for bit: the stabilisation only starts when the first solve fails. The usage notes (and the FE results of the structure application, and `ohl structures fe`) then say what was held: `model: stabilised 9 joint direction(s) without stiffness at 9 joint(s): L1 y, R1 y, …; largest force held 0.130 kN at M2 (0.45 % of the reactions)`. A joint on a straight line of members — a member cut by the joint, as at a redundant's joint on a diagonal, a K joint on a horizontal or a plan bracing's middle joint — is held **relative to the ends of its line** instead (a spring as stiff, on its motion less the line's): it follows its face as the cut member would carry it, so with P-Delta it does not hold the face's sway, and what is loaded on it across the line (its self-weight's share) goes to the line's ends, carried by the structure. Other held directions — a joint of a plane truss, say — are held to the ground. A held direction carries only what is loaded along it — the out-of-plane part of the self-weight at a joint of a battered face, say; held to the ground, the structure then does not carry it. When a hold **to the ground** carries more than 1 % of the loads *and* more than a quarter of its own joint's load (a load across a plane no member holds), the model is refused naming the joints (`mechanism: joint(s) M2 loaded in a direction no member holds …`). A hold **relative to its line** is not refused however much it carries (the decision of 2026-10-19): its load goes to the line's ends, as if the member the joint cuts were a beam — so check such a joint: above the same limits the notes flag it, `LARGE: 1 hold(s) relative to their lines take more than 1 % of the loads (carried by the lines' ends, not refused — check those joints): M z 1.00 kN`. The members along that line are not checked for that bending; a load really meant to be carried across a member needs a member that bends (`frame`, or `bending = true` on a tension-only one). What is not one joint's own freedom stays a **mechanism**: a part that can move as a whole (a missing support, a frame of four bars without a diagonal) is reported with the joints that move (`mechanism: node C is free to move in x, with 2 joints: C, D …`). With `stabilise = false` such models fail as mechanisms, as before.

A joint counts as free across a plane (or a line) when its members lie within about 0.06° of it. **Imported lattice towers** whose source program rounds the joint coordinates (to four significant digits, say: up to 5 mm at 10–99 m) can put a joint meant to lie in a plane a little off it: then it is not free, but its stiffness across the plane is a millionth or so of the rest — a joint that moves metres under its own weight, or a model that buckles at once with P-Delta (`unstable: …`). Such a model is not a mechanism to stabilise; its geometry is wrong. An importer should place the joints where the source model defines them (a joint at a fraction of the line between two others on that line) rather than at the rounded coordinates.

**Dead-load factor** (`dead_load_factor`, default 1): the members' self-weight is multiplied by it — the allowance for what the members do not model, bolts, gusset plates, galvanising (tower programs typically use 1.1–1.4 for a lattice tower, up to about 2.4 on light bracing). A member's own `dead_load_factor` replaces the structure's for it (set per member, or for a whole group in **Design › Groups**). It scales the self-weight loads exactly (the load case's vertical factor still applies on top) and the weight the structure application adds up for its load sum; `ohl structures fe` shows the members' weight with and without the factors. 1, or none, changes nothing.

**Usage** per member, against its capacity times the load case's strength factor. The capacities come from the **capacity method** (`capacity` in `[analysis]`, version 4; OHL-Structure: Design › *capacities*; `ohl structures fe --capacity`): **`asce10-97`** (the default since 2026-10-27; built, in active development, not approved yet) — ASCE 10-97, *Design of Latticed Steel Transmission Structures*: compression by the effective slenderness from the members' length ratios and end conditions, local buckling of the legs, the column curve, and the bolts' shear and bearing; tension the least of the net section, bolt shear and bearing — from each member's [design data](structure-library.md#detail-levels) (`[member.design]`) and the material's `yield` and `ultimate`. Where design data are missing it assumes the least favourable case and says so per member in what governs: `compression 7.5 kN of 23.5 kN (KL/r 297) [assumed: length ratios 1, both ends eccentric, no end restraint, no bolts given: connection not checked]` — without bolts the connection is not checked at all, so give them for a design check ([theory](../theory/structures-fe.md#member-capacity-methods)). A tower's member ends with a `[[connection]]` (structure file version 9) are checked end by end (2026-11-02; built, in active development, not approved yet): each end's eccentricity and restraint given, the member's, worked out from the leg bolted and the bolts, or assumed; the bolt shear, bearing and net section at each end with its own bolts (a library bolt's strengths), the weaker end governing and named; what governs says per end where each condition comes from (`[joints: …]`). A member without connections is checked as before ([OHL-Structure › Joint details](structure-joints.md#joint-details)). A member whose material has no yield strength is checked by the simple check (said). Since 2026-11-18 it is the plugin **`asce10` bundled with OpenOHL** (moved out of the core with the same formulas: the same results to the last digit; nothing to install, files unchanged — no `capacity` given still means ASCE 10-97): the applications and `ohl` find it beside themselves and say at start when it does not load — a structure is then refused, never checked by another code. It takes no parameters (a file `Plugins/asce10.toml` with a value in it is refused, named). Its plates are its joint check (bearing, block shear, net section, end and edge distances; no weld rule in ASCE 10-97, said), its bolt distances 4.5's. **`sia263-2013`** (2026-11-03; built, in active development, not approved yet): SIA 263:2013, the Swiss steel standard — buckling curves and section classes, single angles bolted by one leg buckling about their minor axis with 0.9 L *and* checked with the bending of their eccentric connection, frames by the standard's interaction formulas, tension by the gross and net section and the angle connection rule, bolts by Table 16 (a bolt's `grade` sets its shear factor); its capacities are design values with γM1 1.05 and γM2 1.25, so give its load cases a strength factor of 1 ([theory](../theory/sia263.md)). Since 2026-11-18 it is the plugin **`sia263` bundled with OpenOHL** (moved out of the core with the same formulas: the same results to the last digit; nothing to install, files unchanged): the applications and `ohl` find it beside themselves and say at start when it does not load — a structure naming it is then refused, never checked by another code. Its factors are its **parameters**: a file `Plugins/sia263.toml` beside the structure file may give others (`[resistance] gamma_m1`, `gamma_m2`, `[welds] filler_ultimate` in MPa; every key optional, the standard's values otherwise); the results' note says which were used; the joints' plates and welds and Member details take the same file (2026-11-18). Its plates and welds are its joint check (the joint panel shows each part's governing check), its bolt distances Table 17's. **`simple`**: the *simple check (Euler buckling, gross yield): not a design code; unsafe compared with design codes* — tension against the allowable tension (else area × yield); compression against the allowable compression (else area × yield), but not above the Euler load π²EI/(kL)² — kL the member's `lk` when it gives one, else its `k` × its length. The notes say which method was used (`ohl structures fe`, OHL-Structure's FE results; the line's structure usage says it for the simple check). Frames add N, My and Mz ratios — except frames of a **single angle** (`equal_angle`, `unequal_angle` in the cross-section library), checked for their axial force only, as lattice towers are designed (their end moments in such a model are secondary) — and so are frames with a design `class` (lattice members, built-up angles too); `single_angle_moments = true` in `[analysis]` adds them (a model file with it is version 4). Either method yields to a member's own capacities: a member's `capacity_tension` and `capacity_compression` (forces, e.g. from a tower program's design check of that member and its connection) replace the computed ones in its usage — the compression one the buckling check too — and what governs says so (`tension 112.0 kN of 180.0 kN (given)`). Without them the usage is computed as before.

**Orientation of a cross-section** (`reference`, `roll`, or `orientation`): the member's local y and z are the cross-section's y and z (an angle's legs run along +y and +z from its heel; a cross-section's `iy` is its bending in the local x–z plane). `reference` gives a direction in the local x–y plane (default global z, global x for a vertical member) and `roll` turns y and z about the member. `orientation = "x+y-"` gives them instead from the structure's axes: the first leg (the cross-section's y, its width b) towards +x, the second (z, the height h) towards −y, each taken normal to the member (the local y is the first direction's part normal to the member, z = x × y). The axes are right-handed: when the two directions are the mirror image of that for the member's direction (from its first joint to its second), an angle with equal legs (iy = iz and wy = wz, within a millionth of the larger since 2026-12-10 — a library's equal angle whose values differ in their last digits counts as equal) has its legs swapped, and one with unequal legs is refused with the order to give (or turn the member's nodes). A direction along the member, two directions on one line, or `orientation` with `reference` are refused. A `roll` with an `orientation` (2026-11-04) turns the cross-section further about the member, after the orientation: a correction where a leg must lie flat on a plate or a leg (OHL-Structure's **Roll**, **Lay flat**); before, the two together were refused. It turns the bending stiffness (frames) and the profile's width in the member wind; the cross-sections' product of inertia is not used (bending about the cross-section's y and z).

**A plugin's member check** (2026-11-11; built, in active development, not approved yet). Instead of the three methods above, `capacity = "plugin:<plugin>/<method>"` hands the members' check to an installed plugin (in `Plugins/` beside the structure file, or the user's plugin folder; OHL-Structure lists the installed methods under Design › Member cross-sections › *capacities*). The plugin receives every checked member with its forces in each load case and gives the usage and what governs; OpenOHL does not check its results. A member it returns nothing for is shown as **NOT CHECKED, NOT ON THE SAFE SIDE**, without a usage (an overload of it would not be found). If the plugin or its method is not installed the run is refused with a message naming it — no other method is used in its place. `ohl structures fe` and the line's structure check (OHL-Design, `ohl loads`) run the plugin too, called once per structure with all its load cases; in the line a structure whose plugin is not installed fails its check with that message, and members without a result count as not on the safe side. The joints go with the method: the plates', covers', welds' and bolt groups' checks are the plugin's joint check, and the bolt tools' minimum distances the plugin's, where it gives them. Where it does not, every such row reads **NOT CHECKED by <plugin>, NOT ON THE SAFE SIDE (a failure there would not be found)** (the *plates* check lists the cases as not run), the bolt layout says **no minimum distances from <plugin>** and does not check the layout against any, and Member details shows the plugin's capacities worked out live (2026-11-18; or **resistance: from <plugin> …** with why there are none) — never another code's values. A case solved on the structure's moved feet (its measured foot movements) is checked by the plugin with and without them, each member taking the larger usage (2026-11-18), as the core's own method does. The example plugin `member-check-example` (`plugins/examples`) is an illustration, not a design code.

**Joint details in the calculation** (decided 2026-11-11; built, in active development, not approved yet). By default the members are checked in their **simple form**: the connections of the joint details (`[[connection]]`) are not taken — each end's eccentricity and restraint come from the member's own design data (or are assumed eccentric and not restrained, on the safe side), no bolt shear, bearing or net section from a connection, no end offset from a `shift`. This is the calculation of the same tower without its connections; it leaves out connection checks that can govern, so the results say *members checked in the simple form; joint details not taken*. The option **Joint details in the calculation** (OHL-Structure: Results; in the file `joint_details = true`, structure file version 11) makes the check and the model take them — *joint details taken* — and is honoured only at **level 4**: every checked member end with its joint detail (a connection, or the end running on through the joint as one part). Set on a level 3 file it is not applied, and the results say so with the number of ends still without. The plates', covers' and welds' own checks, Joint details, Member details, the drawings and the exports do not depend on the option. `ohl structures fe` follows the file the same way and prints which form was used; its `--bolts` library is only used when the joint details are taken.

**Eccentric member ends** (only when the joint details are taken, see above; a connection's `shift`, structure file version 9; 2026-11-02, built, in active development, not approved yet). A member end moved sideways so it fits on the gusset plate or beside the leg (OHL-Structure: Joint details, *shift*) has its axis beside the joint's work point: its force passes at the eccentricity e = the shift. The analysis takes it as a **rigid end offset**: the member's end at the work point + the shift (across the member, towards what it bolts onto), tied rigidly to the joint. Where a **frame member** meets the joint, the joint carries the moment of the offset (about N·e): a frame member shifted gets it in its own end moments, a truss shifted puts it into the joint's frame members (the leg). Where **only bars** (trusses, cables, tension-only members) meet the joint, nothing there can carry a moment in the solve: the force passes through the work point (as without the shift), and since 2026-11-18 the **shifted member's own check takes the moment** N·e, as a bending moment uniform along it, by its code's interaction with its axial force (on the safe side for it; a cable cannot bend — its moment is left out, said not on the safe side: the members there carry more than computed; make it a frame joint). The results say it per member: OHL-Structure's FE results mark the member *(eccentric)* (the words on hover) and what governs ends with `[shifted: N2 e 15 mm, 1.20 kN m to the joint's frame members]` (or `… in its end moments and the joint's frames`, or `… in its own check, uniform along it (only bars meet N2 …)`); the notes of each case count the eccentric ends and name those left out with their moment (also `ohl structures fe` and the line's structure check). A member checked for its axial force only (a truss, a single angle or lattice member) is not checked for that moment itself: what governs says where it went. A tower without shifts gives the same results as before ([theory](../theory/structures-fe.md#eccentric-member-ends-rigid-end-offsets)).

**Estimated eccentricities** (level 3; decided 2026-11-19, roadmap O45 A1–A2; built, in active development, not approved yet; off by default). Most joints of a real tower are not detailed, so at level 3 the members run to the work points and a member end the joint layout would move sideways is not in the analysis. The option **Estimated eccentricities** (OHL-Structure: Results, beside *Joint details in the calculation*; in the file `estimated_eccentricities = true` in the joint layout's record) makes each run first ask the layout's planner — the planning of **Design › Lay out joints…** without writing anything — for every member end bolting by one leg onto a member at a joint: the shift a laid-out joint has (*laid out*), a shift typed at the end (*given*), the shift the planner would give (*estimated*), and, where no layout fits, the **shift limit** (30 mm to start with, the layout's setting) and, where a plate in the member's own plane would be needed, that plate's offset at its limit (the leg's thickness) — an **upper bound**. A shift whose sign is known becomes a rigid end offset as a `shift` does at level 4 (above). An upper bound's sign is not known, nor is the side of a plate's offset: such an offset is **never in the solve** — the member's own check takes its moment N·e whole and sign-free, uniform along it, at a joint a frame meets as where only bars meet (the decision of 2026-11-19). The cases are solved twice, without the estimates and with them, and every member, plate and weld shows its **larger usage** of the two: with the option a usage only goes up. The run's notes say how many ends of each kind, **upper bound at N end(s)**, how many ends have an offset of unknown sign, the solves and the time the estimates took; a member's eccentric words end with its ends' sources (`[estimated at N2; upper bound at N7]`), an offset of unknown sign read *its sign not known, … in its own check, whole and sign-free*, and what governs says when the solve without the estimates governs. Said **NOT ON THE SAFE SIDE**: any end left out for want of a direction (its moment is missing, so that member's usage can be too low; a hand-written eccentricity takes its place). Nothing is written into the joints; the estimates are made again at every run, so they follow every edit. Ignored where the joint details are taken (level 4) and on a model file, said. Time: the estimates take about as long as *Lay out joints* without its clash checks, and the cases are solved twice — measured on real towers in the [theory](../theory/estimated-eccentricities.md), shown after each run beside the option.

**End releases and bolt slip** (stage 4.4 of the joint details, 2026-11-23; built, in active development, not approved yet; both **off by default**, kept for the session only — not stored in the file). OHL-Structure's Results show two ticks for a lattice structure: **End releases from the bolts** — a frame member end bolted with one bolt is pinned, one bolted by a single row of bolts in one leg of an angle turns freely out of that leg's plane (two rows or more, or bolts in both legs: held) — and **Bolt slip** — each bolted end slips by its hole clearance (hole minus bolt diameter, from the bolts' data) before its bolts bear, friction not counted. The bolts are read from each end's connection, else from the member's design data where the end is not in line with a member of the same section (which is taken as running on through the joint). With either tick each case is **also solved without it** and its notes say the effect: *effect of the joint options: largest displacement 41.2 mm against 14.6 mm without (+182 %); 812 of 1 104 member forces over 1 kN changed by more than 10 %; largest usage 86.0 % (2C) against 74.4 % (2C) without; 120 member usage(s) up and 690 down by more than 1 point; solved in 2.31 s against 0.14 s*. Where a joint would be held by nothing, or the solve finds a mechanism or a buckling mode, the releases and slip are taken back there (or at the members the mode strains most) and the notes name the joints and their share of the tower's — where the share is large, the result is in large parts the tower without the ticks. Alone, neither would be on the safe side for every member (the releases share the forces differently; the slip relieves the bracing it lets slip), so **each member's usage is the larger of with and without the ticks** (2026-11-24; built, in active development, not approved yet): a member whose usage is larger without them shows that solve's force and usage and says *(without the joint options)* in what governs, and the joints' checks the same — the ticks never lower a usage. The tables, the report and the 3D colours follow; the notes say how many members each solve governs (*… each member's usage the larger of the two: 412 member(s) governed by the solve with the options, 690 by the solve without them*). Each joint shows its larger displacement of the two, each support its reaction component by component the larger in magnitude (where a component has opposite signs in the two, the notes say it is not on the safe side for that foundation: the smaller component of opposite sign, an uplift or a pull the other way, is not shown — compare the two runs there). On real towers the releases changed little (the top's displacement by 0.1 %, the largest usage by 0.1 % in the median) and the slip much (the top's displacement about 2.9 times, the largest usage +15 %, the solve about 16 times slower): [theory](../theory/structures-fe.md#end-releases-and-bolt-slip-from-the-joints-bolts-options). From the command line: `ohl structures fe … --end-releases --bolt-slip` (each case printed with the effect line).

## Member wind (body wind at level 3)

When members have profiles from the cross-section library, the wind of the load
case blows on them: per member, the weather case's wind pressure × the
load case's transverse factor × `drag` × the profile's **width** seen by
the wind × the member's length × the **inclination factor** k(β), normal
to the member in the plane of the member and the wind; half goes to each
of its joints. β is the angle between the wind and the member's normal
(90° − θ, θ between the wind and the member): k is 1 for a member normal
to the wind and, for a member at an angle, SIA 261:2014 Tableau 74's
(p. 112) — for every profile that is not round 1.0, 0.98, 0.93, 0.88, 0.8
at β = 0°, 15°, 30°, 45°, 60°, for round bars and tubes sin θ — linear
between, and for members nearer the wind's direction than 30° the 60°
value tapered with the projected area (1.6 sin θ; round sin θ)
(decided 2026-11-15; before, sin²θ: 0.5 at 45° where the standard gives
0.88 for an angle — **not on the safe side**; member wind now rises,
inclined bracing most, by about +10–25 % in all on lattice towers). A
`[wind]` table can give its own curve per shape, and `member_law =
"sin2"` (or `ohl structures fe --member-wind-law sin2`) keeps the old law
for comparison, said not on the safe side (it gives inclined members less wind
than the default; use the default for design) ([Inclination
factor](../theory/structure-wind.md#inclination-factor)). The width is the profile's outline across the wind's
direction in the member's local y–z plane (the cross-section's y and z, the
same axes as `iy`, `iz`: set by `reference` and `roll`). In the line run
the wind blows across the line from the weather case's wind side, as on
the wires and the poles.

**Drag and shielding factors** are data: when the cross-section library has a
`[wind]` table ([Wind factors for structures](section-library.md#wind-factors-for-structures-wind),
from a design-code plugin or typed), a member takes the drag factor of its
profile's shape, or of its lattice face by the face's solidity ratio, and
a member behind another face of the lattice (the far face of a body) the
shielding factor of the face in front — OpenOHL finds the faces, their
solidity ratios and which face is in front of which member ([Wind on
lattice structures](../theory/structure-wind.md)). Without a drag factor
anywhere — no `[wind]` drag for the shape and no `drag` in `[analysis]`
(one factor for the whole structure) — a member takes the **force
coefficient of its shape** from SIA 261:2014 Tableau 71 (p. 109; angles
2.1 on the longer leg, channels and I sections 2.05, boxes 2.1, …) or
Tableau 72 (p. 110; bars and tubes 1.2), the largest the table gives for
any wind angle to the profile, on the table's reference width (decided 2026-11-15; before, 1: [Force
coefficient](../theory/structure-wind.md#force-coefficient-when-no-drag-is-given));
a `general` cross-section keeps 1, said not on the safe side (a real profile's
drag is often larger, so its wind can be too low; give `drag` in `[analysis]`
or a `[wind]` drag for its shape). SIA 261's values come from the plugin
`sia263`, bundled with OpenOHL (2026-12-22): if it is missing, an error when
the program starts, every member without a drag takes 1, said NOT ON THE SAFE
SIDE with why. No member
shields another without shielding factors; the notes say all of it.

Approximations: an angle's legs do not shield each other ([Wind on the
profile](section-library.md#wind-on-the-profile)); the load is lumped at
the joints, so a member's own bending under its wind is left out (the
joints carry the same forces).

The type's wind bands (`[[wind.band]]`) are loads at no point of the
structure: they are in the structure loads (and the CSV), never in the FE
model, so the body wind is not counted twice. The usage notes say when
the member wind was used: `model: member wind from the cross-section profiles,
12.3 kN across the line (the type's wind bands not in the model)`, then
which drag factors, shielding and inclination factors it took (`model:
member wind: no code drag factors given: 178 member(s) by their shape's
built-in force coefficient (below), 0 the generic drag 1; no shielding (no
shielding factors given)`, the coefficients with their table and page,
and `member wind on inclined members: the force normal to the member ×
k(β) …`).
Without profiles (cross-sections from the tables only) there is no member wind
and nothing changes.

## Poles (.ohlp)

```toml
format = "ohl-pole"
version = 1
id = "wood-14m"
name = "Wood pole 14 m"
material = "wood"              # wood | steel | concrete | other
length = "14 m"
embedment = "2 m"
top_diameter = "190 mm"        # or top_circumference
ground_diameter = "290 mm"     # or ground_circumference (at the ground line)
fibre_stress = "55 MPa"        # wood: capacity f·πD³/32 at each height
# moment_capacity = "180 kN m" # or: at the ground line (steel, concrete)
# [[capacity]] height = "0 m"; moment = "180 kN m"   # or: by height
# wall = "6 mm"                # hollow section, or "solid" (none: solid)
elasticity = "11 GPa"          # optional: P-Delta
density = "650 kg/m3"          # optional: the pole's weight in P-Delta
drag = 1.0                     # shape factor on the wind pressure
```

The check takes the factored loads at the **type's points** (horizontal loads × height, vertical loads × their offset from the axis, both directions combined) and the **wind on the pole** (the weather case's wind pressure × the transverse factor × drag × diameter, across the line; the drag the pole's, none given a round pole 1.2 and a polygon the member wind's 2.1 on its width across the corners, said: [The pole's drag](structure-results.md#the-poles-drag)), at 41 heights from the ground line to the top. With `elasticity`, a frame model of the tapered pole gives what its bending under the vertical loads adds to the moment at each height (P-Delta; never less than without it: [theory](../theory/structures-fe.md#pole-check)); the result says how many times the first-order moment that makes where the usage is largest. Usage: the largest moment over (strength factor × capacity) — for a tapered wood pole it may be above the ground line.

![A tapered pole with its ground-line and top diameters, its embedment, the attachment loads at their points, the wind on the shaft and the moment at a height h](../images/theory/pole-check.svg)

*What the pole's check takes: the moment at each height from the loads and
the wind above it (schematic).*

### Poles in the structure file (`[pole]`)

A structure may describe its pole itself ([Poles](structure-library.md#poles)): its outline by height (round or polygonal) and the same level 3 fields as a `.ohlp`. The pole check reads it through the **same conversion** as a `.ohlp` file and checks it alike:

- the heights of the outline above the feet are the heights above the ground line; the diameter between them is linear (a `.ohlp`: linear from the ground line to the top). An outline of two heights starting at the feet is exactly a `.ohlp` taper: the example pole written in the structure file gives the `.ohlp`'s numbers to the last digit (a test);
- a polygonal pole: its cross-section at each height is the regular polygon of that width across flats (hollow by the wall), its elastic modulus taken at a corner; its width across flats takes the wind;
- `wall` is a thickness or the word `"solid"` (no hollow; any other word is refused, naming `wall`); solid checks exactly as a `.ohlp` without a wall (a test);
- a `section` of the cross-section library gives the wall (unless `wall` is typed: a thickness, or solid), and its material the elasticity and density not given in the table;
- the pole check runs at level 3 only: a `[pole]` with an outline but no material, strength or wall (level 2) is not checked (the type then needs a capacity, as before).

`ohl structures pole --type structure.ohls` without a `.ohlp` checks the type's own pole (its `[pole]` table, or the `.ohlp` it names), with `--sections` for a cross-section it names.

## Extensions in the model

A placed structure standing on an extension that has a **piece** (its own joints and members below the feet) or **leg extensions** is checked on the model **with that extension** ([Extensions](structure-library.md#extensions-and-leg-extensions)): the piece's joints and members added (all their fields: cross-section, kind, support…), the supports of the body's joints the piece reaches dropped, a leg's support joint lowered along its leg member. The loads come in at the same points (the body above is not moved in the model: the extension's `dz` raises the whole, which changes nothing in the statics). Each extension's model is built once per usage run; structures of the same type on another extension, or on none, use theirs. The **joints** (plates, bolts, welds) are planned and checked on that model too: the piece's joints and members with the body's, the lowered legs at their own angles, when their joint details are given (since 2026-12-24; before, the joints of the structure as written were checked, those of the piece were not, and nothing said so). An extension without a piece or legs uses the model as written (as before). A separate `.ohlfe` model has no extensions.

`ohl structures fe structure.ohls --extension "+3"` solves the model standing on extension `+3`.

OHL-Structure's FE results solve the same model on the extension chosen in the panel, and the structure report (`ohl-structure-report --extension "+3"`) too ([Structure application](structure-results.md#fe-results)). On an extension the type's wind bands rise by its `dz` (the same force, acting higher; [Structure loads](loads.md)); the pole check at the pole's ground line is the same on every extension (the pole and its points rise together); the shaft of the extension below it is not in the file and not checked: the result is marked **NOT ON THE SAFE SIDE** with the bending at the real ground ([A pole on an extension](structure-results.md#a-pole-on-an-extension)).

## In the application and the line run

The **Structure loads › Usage** page and `ohl line … --usage-csv` show the two checks as **fe** and **pole** next to the spans and loads methods; the structure's usage is the largest. What governs names the member (`member m174 compression 7.9 kN of 23.5 kN (buckling)`) or the pole cross-section (`moment 267.3 kN m of 900.0 kN m × 1 at 0.0 m (P-Delta × 1.022)`). A model that does not solve (mechanism, buckling, exit clause) counts as not allowed, with the reason.

## From the command line

One model with the loads of one structure, from the CSV of `ohl line --loads-csv`:

```bash
ohl line line.ohl.json --weather cases.ohlwc --load-cases loads.ohllc --loads-csv loads.csv
ohl structures fe Structures/type-02.ohls --loads loads.csv --structure T2 [--case wind] [--csv members.csv]
ohl structures fe Structures/type-02.ohls           # the model's own [[load]]s (an .ohlfe works too)
ohl structures fe Structures/type-02.ohls --sections Sections --wind 840 --wind-dir 180
ohl structures pole Structures/steel-pole-30m.ohlp --type Structures/type-05.ohls \
    --loads loads.csv --structure T6 --wind-pressure 840
```

Both end with the [status of a check](getting-started.md#what-a-checks-exit-status-says) (since 2026-12-29): 1 when a member or a load case is over 100 %, 3 when nothing is but something was not checked, 2 for an error. The last line says it in words.

`ohl structure …` works too. Options: `--strength` (factor on the capacities), `--weight-factor` (self-weight), `--linear` (first order), `--tension-compression buckling|none` (what the tension-only members carry in compression, whatever the model says; [above](#tension-only-members)), `--top N` (members printed per case), `--sections` (a `.ohlsec` file or folder: the cross-section library, looked up first), `--bolts` (a `.ohlb` file or folder: the bolt library the structure's connections name their bolts from; default the `Bolts` folder next to the structure file), `--wind` (member wind: factored pressure, Pa, added to every case; needs members with profiles; the drag and shielding factors of the cross-section library's `[wind]` table when it has one, the notes printed) `--wind-dir` (where it blows to, degrees from x — right of the line — towards y, ahead; default 0) and `--end-releases` and `--bolt-slip` (the joint options, off by default: [above](#structure-models-ohlfe); each case also solved without them, the effect printed), `--member-wind-law inclination|sin2` (the law on inclined members; `sin2`, the cross-flow law before 2026-11-15, for comparison only, said not on the safe side: it gives inclined members less wind than the default); `ohl line` takes `--sections` too (default: the `Sections` folder next to the line or project file); for poles `--wind-pressure` (factored, Pa), `--wind-from left|right`, `--no-p-delta`. Each case prints the iterations and time, the largest displacement, the sum of the reactions and the members using most of their capacity. Bolts of a structure file whose strength is not their grade's are named once, above the cases ([Bolt grade](bolt-grade.md#bolt-grade), 2026-12-25).
