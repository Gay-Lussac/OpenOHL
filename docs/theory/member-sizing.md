# The member sizer

(2026-11-27, roadmap O49 stage 1; **built, in active development, not
approved yet**.) **Request (2026-11-26):** *"Would it maybe help the
joints to also automate the level 3? (choice of members) where there
would be a basic choice and then plugins can adapt the values based on
norms"*, then *"Okay go ahead with the builder"*. This page says how
OHL-Structure's member sizer chooses the sections of a
[level 3](../development/structure-detail.md) structure, how its loop
settles, and what it assumes. The window is
[Choose the members](../user-guide/member-sizing.md).

## What it answers

For each **member group** of the structure: the lightest section of the
project's section library, in the group's own family, that passes

1. **the design code's check**: every member of the group at most the
   target usage (100 % by default, never above) in every load case, by the
   code the structure names (`[analysis] capacity`: the bundled ASCE 10-97
   plugin by default, SIA 263:2013, or another plugin's method; the core's
   `simple` check only where it is chosen — then NOT ON THE SAFE SIDE,
   below);
2. **the code's limits on the members' sizes** that a usage does not hold
   — a compression member's slenderness, a leg's flat width to thickness,
   a member's least thickness — given by the code's plugin (the
   `member-limits` export, below);
3. **the joint-fit limits**: the member can still be bolted, by the rules
   Lay out joints uses (below).

The core makes this basic choice; the plugins adapt the values to their
code (the check, the limits, the bolt distances and the bolt's capacity).
The choice never lands on a member that cannot be connected where a
connectable one passes; where none does, the lightest passing is taken
and its joint-fit problems are said (a joint to detail by hand).

## Groups and families

- **A group** is the members of one `group` with one section (the
  structure file's `group` of each member; a group with several sections
  gives one sizing group per section, named "group · section"). Members
  without a group stay with their **mirror images** (`[[symmetry]]`) of
  the same section; alone otherwise. The designer may **split** a group:
  each of its members (with its mirror images) is then sized alone; or
  **keep** it as it is. No file field is added: a group stays the members
  naming it (decision of 2026-11-27).
- **A family** is the sections of the project's section library with the
  same shape (equal angle, unequal angle, double angle, tube, …) and the
  same material (steel grade) as the group's section: an angle stays an
  angle, an S355 section stays S355. **One grade's thickness variants**
  (2026-12-09): where the library's materials name a `grade` (e.g. a
  steel up to 16 mm and its material over 16 mm with a lower yield
  strength), the sections of the materials of one grade are one family —
  one list, each section checked with its own material's strength, so a
  group can step from a thin angle of one to a thick angle of the other;
  without `grade` each material is a family of its own. Sections are
  tried from the lightest (mass per metre = area × density), then by
  area, then by id. A section
  missing from the library is never proposed; a group whose section is
  not in the library (the structure's own `[[section]]` table) is left as
  it is, said.
- Only members with a section, design-checked and not cables are sized.
- **Left as they are, said**: a group whose members carry capacities
  written by hand (`capacity_tension`, `capacity_compression`: they
  describe the section they were written for). **Refused**: a structure
  analysed from a finite-element model file of its own (`model = …`: its
  sections are in that file).

## The loop

1. **Forces**: every load case solved on the structure as it is (its
   model, the counted self-weight as OHL-Structure's run takes it).
2. **Choice with these forces**: per group a pointer on its family,
   starting at the lightest section that can pass at all — a section whose
   gross area times its yield strength, times the target, is below the
   group's largest axial force over the cases (each divided by its case's
   strength factor) is skipped (no code's capacity exceeds A·f_y). Each
   **trial** writes every open group's section at its pointer into a copy
   of the file, builds the model and asks, in one call each, the code's
   check for every member (with the forces of step 1), the code's limits
   and the joint-fit limits. A group whose every member passes all three
   is resolved at that section; the others move one section up. Trials go
   on until every group is resolved or its family is exhausted: as many as
   the longest family tried. **A group whose family is exhausted is not
   given up yet**: what a section passes with depends on the other groups'
   ([below](#a-leg-and-its-bracing)).
3. **Forces again** with the new sections — forces change with the
   sections' stiffness, the members' weight and **the loads on the members
   themselves**: the wind on the body, the ice and the snow are worked out
   again for the sections of each round
   ([below](#the-wind-ice-and-snow-of-the-chosen-sections)) — and the
   choice again.
   **A choice the structure does not solve with** (a buckling mode the
   lighter members let happen, a near-mechanism): groups made lighter are
   taken back, said on each — first those of the members the solver names
   (in compression at the joint moving most, straining most in the mode),
   else those meeting at the joints it moves most, else the nearer half of
   the groups made lighter (by their members' distance to those joints);
   solved again after each, until it solves; after 20 tries every group
   made lighter goes back at once, all the way (the choice that solved).
   **How far a group goes back** (the take-back, roadmap O49 question 9,
   [below](#the-take-back-o49-question-9)): by default **half-way** back
   to the section that solved each time (a bisection on the family's
   ordered list), and in a later round lighter again only down to the
   section just above the one that failed — **never as light as a choice
   that failed**; after 40 such tries (twice a round's 20) the groups named
   go all the way back for up to 20 more, and only then every group made
   lighter at once. **Not solving with no group lighter** than the
   sections that solved (a group made heavier — a floor's wider legs,
   [below](#from-level-2-to-level-4-o49-stage-4) —, or of the same mass):
   the groups not at the sections that solved go back to them, those of
   the members the mode names, else those around, else all, said (O49
   question 23, 2026-12-10; before, refused there: "no lighter group left
   to take back"); all back is the choice that solved.
4. **Settled** when a choice equals the one before. A choice that
   **comes back** after a different one (a cycle): per group the heaviest
   section of the cycle's choices, said. **Not settled** within the most
   rounds (10 by default, at least 2): per group the heavier of the last
   two choices, said. **Such a choice was never solved as a whole**
   (each group's section solved in some round, not all of them
   together): where the full run of step 5 does not solve with it, the
   groups not at the sections last solved go back to them — those of
   the members its buckling mode names, else those meeting at the
   joints it moves most, else all of them — and it is run again, each
   step said in the group's row and in the notes, until it solves (all
   back: the choice the loop's forces last solved; where the full run
   does not solve even with that, refused, said). O49 question 23, Decision
   (2026-12-09); `--no-final-solved` gives the rule before (refused
   there).
5. **The proposal** is then a **full run** of the structure with the
   chosen sections — OHL-Structure's run, the file's own options in it —
   never the estimated forces of the loop: each group's largest usage
   before and after, its governing case, its mass, its joint-fit problems
   before and after. **Every member above the target in that run is
   listed** (the loop's forces and the full run can differ, e.g. by the
   estimated eccentricities the file asks for).

**How a group's choice is made**, in this order:

1. the lightest of its family passing the check, the code's limits and
   the joint-fit limits;
2. none does: the lightest passing the check and the code's limits — its
   joint-fit problems said, its joints to detail by hand;
3. none passes the check at the target: the section with the lowest
   usage among those meeting the code's limits (said; the full run lists
   its members above the target);
4. none meets the code's limits with a usage: left as it is, said with
   the section nearest to them: the member, the limit, its value, and the
   members holding it at its two joints.

### A leg and its bracing

The groups go up their families together, each from its lightest section,
and a leg's slenderness hangs on its bracing: a code counts a member as
holding a leg only while that member keeps its own slenderness limit
(ASCE 10-97 C3.7.4 in the bundled plugin). In the first trials the bracing
is still too slender, the leg's length runs on past its joints and every
leg section is above its limit; a leg started high in its family by its
force could then come to the end of it before the bracing had its section.

So a group nothing passed for is tried again, from its lightest section,
with the other groups **as chosen by then** — whenever a section of its
own had been refused beside another group's section that was not kept —,
at most three times a round, and given up only when nothing passes with
them. The limits and the check are the same as before; only sections that
pass both are taken. Cost: the trials of the exhausted groups' families
again (an invented tower of 224 members created from its outline in 4.1 s
instead of 3.6 s).

**Before 2026-12-21** such a leg was left as it was. In *Create the
members* it stayed without a section although one passed; the wind on the
sections of each round, taken into account since the same day, brought it
out in more cases (the bracing needs one section more), but it did not
cause it.

**Conservative:** a leg that did find a section while its bracing was
still too slender keeps it, though a lighter one may pass with the bracing
as chosen in the end. Another run of the sizer does not find it either:
every round starts from the lightest sections.

### The wind, ice and snow of the chosen sections

A wider section takes more wind and more ice, so the choice changes its
own loads. Every solve of the loop and the proposal's full run take the
load table's rows on the members — the wind on the body with its faces,
solidity and shielding, the ice, the snow — worked out for the sections
solved with (`crate::loads_on`, the evaluation Results makes of the
file), so **the usage the proposal says is the one Results gives for the
same sections**, tested to the last digit on an invented frame the wind
governs. Values typed by hand on members stay as typed, whatever the
section (said, with their number); the other rows of the table do not
depend on the sections.

**Before 2026-12-21** the loop kept the rows of the sections the table was
made with: on an invented tower of 224 members sized from narrower first
sections the proposal said 85 % and Results 94 % for the same sections.
Not on the safe side: a tower sized before with a wind on its body is to
be run again in Results, and sized again where it is above the target.

The loop settles as before: choices that go round (a heavier section takes
the wind that asks for it) end in the heavier ones, said, and the full run
gives their usage — over the target, listed.

## The take-back (O49 question 9)

(2026-12-06, Decision (2026-12-06): "go ahead with recommendations";
built, in active development, not approved yet.) Before, a group whose
lighter choice made the structure not solve went **all the way** back to
the section that solved (the round's start). From an outline that start
is the program's heavy first choice, and on real towers hundreds of
groups ended there. Three rules, a setting (`ohl-structure-size
--take-back`; in the windows the default):

| Rule | A group taken back goes | It may later go lighter again down to |
|---|---|---|
| `whole` (the rule before) | all the way to the section that solved | that section |
| `halving` | half-way to the section that solved, rounded towards it (index *a* failing, *b* solved: *a* + ⌈(*b* − *a*)/2⌉), again each time the structure does not solve | the section it was taken back to |
| **`bisection`** (the default) | as `halving` | the section just above the one that failed |

With `bisection` the next round chooses the group's lightest passing
section from just above the failed one; it is solved like any choice,
and where it does not solve it is taken back half-way again — a
bisection over the rounds, each failure raising the group's lowest
section, so it ends. Every take-back is said on the group with its steps
("taken back 2 time(s): L40x4 → L70x7, L70x7 → L90x9") and in the notes.
**Conservative**: a group never takes a section as light as one with
which the structure did not solve; the proposal is the full run with the
chosen sections, which must solve. The steps go back less each time, so
a mode can take more tries to leave: up to 40 half-way tries (twice the
20 of a round), then the groups named all the way for up to 20 more, then
every group made lighter at once (measured: with the half-way tries
bounded at 20 alone, three towers ran out of tries and every group went
back at once — heavier than `whole`).

**Measured on eight real towers** (kept privately; one vertical load
case, the bundled ASCE 10-97 plugin, the default settings; masses of the
sized members as on [Members created from an outline](outline-members.md#settings-effect-and-time)):
every member passes in all 32 runs (none above the target, none left
without a section, the joint-fit problems after as with `whole`).

| Start | `whole` | `halving` | `bisection` | CPU time `whole` → `bisection` |
|---|---|---|---|---|
| the towers' real sections (this sizer) | 137.8 t | 131.3 t | 128.6 t (−6.7 %) | 542 → 579 s (+7 %) |
| an outline, the towers' groups kept | 197.5 t | 193.9 t | 192.9 t (−2.3 %) | 938 → 1 136 s (+21 %) |
| an outline, groups proposed | 205.0 t | 196.8 t | 194.9 t (−4.9 %) | 957 → 1 124 s (+18 %) |
| an outline, groups proposed, roles from the shape | 215.9 t | 206.1 t | 203.5 t (−5.7 %) | 989 → 1 174 s (+19 %) |

`bisection` is the lightest every time; the extra time is the solves
that did not succeed. It replaces `whole` as the default; `whole` and
`halving` stay as settings for comparison. Validation `structsize-007`
(below).

### The release, and the same profile twice (O49 question 17)

(Decision (2026-12-09): "Unless it's very critical go ahead with
recommendations" — question 17, trace why one family per grade made
three towers' created members heavier; built the same day, in active
development, not approved yet.) **Traced** on one private tower (the
created members, groups proposed): two causes, neither the grade itself.

1. **The take-back blamed groups for a mode they did not take part
   in.** A buckling mode the solver cannot pin on a member is pinned on
   the groups meeting at the joints it moves most — 36 groups at once on
   that tower, each taken back half-way every try until the structure
   solved again. The groups whose lighter choice had nothing to do with
   it went back with the others, and four of them (with their mirror
   images: 13.0 t) ended at their first choice, the family's heaviest
   angle. Sized alone from that result (every other group kept), each
   went down to an L65 to L90 and the structure solved: 13.0 → 1.1 t.
   The grade only made it show: the family's heaviest angle, where these
   groups started, was heavier with the thicker material in it.
2. **The same profile twice in one family.** The library lists six of
   its thicker angles under both materials of the grade (and two others
   twice under one id each); in one family each appeared twice, the same
   mass and stiffness, the copy with the lower yield strength. A step
   "two sections up" or "half-way" landing on the copy changed nothing.

**The release** (`Settings::release`, on by default; `--no-release`
leaves it out): after a round's take-backs, the groups taken back in
that round are tried at their lighter choice again — all of them, then
by halves of the set down to one group (the solves stop at 32 a round;
the rest stay taken back, said) — and each set with which the structure
solves keeps its lighter choice (its floor and take-back steps of that
round undone, said on the group: "taken back with other groups and
released"). **Conservative as before**: a choice is kept only where the
structure solves with it, the next round checks every group at the new
forces, and the proposal is the full run with the chosen sections.
**The same profile twice**: of two sections of one family with the same
mass, area and radii of gyration, only the one with the higher yield
strength (as high: the first by id) is in the family's list — the other
is never the better choice —, unless it is a group's own section (its
start), said in the notes with the pair.

**Measured** on the eight private towers (one family per grade, against
part B's runs of the same inputs): the real towers sized (variant r)
143.96 → 135.62 t (−5.8 %); the members created with the groups kept
(a, seven towers) 161.2 → 114.0 t (−29.3 %), with groups proposed (b)
206.1 → 132.2 t (−35.8 %), with the roles from the shape (c) 215.6 →
137.8 t (−36.1 %) — every member passing as before, the joint-fit limits
kept. The gain is on the towers the take-back had left heavy (three of
eight, 58 to 65 % lighter; 146 to 187 groups released each), elsewhere
0 to 3 %; the created members are now lighter than the real towers
sized (b 132.2 t against r 135.6 t). The same sitting without the
release (`--no-release`, variant r): 144.90 t — the release alone
−6.4 %; five of eight files byte for byte part B's, three different by
the same profile twice alone (one 5.8 % heavier, one 0.4 % lighter, one
the same mass). Processor time with the release about the same as
without it in the same sitting (552 s against 576 s for r); the sitting
itself ran about 30 % slower than part B's (other runs on the machine).
**Not fixed**: one tower's created members with the groups kept (a)
still do not solve — each of the 12 heavier starts makes 6 to 9 other
groups heavier as the buckling mode moves from joint to joint (joints
held only in one plane, a few kN of compression); without `grade` one
heavier start was enough. Refused, said, as before (question 19).

## The joint-fit limits

Worked out with the rules the joint layout and the bolt tools already use
(`ohl_structure_link::joint_fit`), so that the sizer and
[Lay out joints](joint-layout.md) agree:

- **The code's distances** — end distance e, spacing s, edge distance to
  the toe, and the force P one bolt passes in this part (its design shear
  capacity or, by ASCE 10-97 4.4, the smaller of it and its bearing in the
  part) — of an end **with bolts of its own** (the connection's, else the
  member's design data): the function Lay out joints' edge rule and the
  bolt tools take (the code plugin's `bolt-distances-full`, else
  `bolt-distances`; where no code gives any, the structure's default
  minimums `[default_bolt_minimums]`: e and the edge 1.5 d, s 3 d, said).
  An end **without bolts**: OpenOHL's **default bolt** for the member (the
  largest bolt of the structure's bolt library its leg takes,
  `ohl_member_check::default_bolts`) with the code's distances for it,
  never below the default minimums the layout draws a picked bolt with
  (the larger of the two). A member end with neither is not checked
  (counted, said).
- **Room to tighten the nuts** (2026-12-25, built, in active development, not
  approved yet): the spacing s is never below the width of the nut across its
  points + 9.5 mm (3/8 in.), by the commentary of ASCE 10-97, C4.5.2. The standard's
  own spacing, s = 1.2 P/(f_u t) + 0.6 d (4.5.2, Eq. 4.5-5), is one of strength: a
  bolt passing little force gets less than its nut is wide, which the
  commentary says too. An example: M16, P = 10 kN, t = 8 mm, f_u = 490 MPa:
  1.2 · 10 000/(490 · 8) + 0.6 · 16 = 12.7 mm for strength; the nut 24 mm across
  its flats, 24 · 2/√3 = 27.7 mm across its points, + 9.5 = **37.2 mm**, which is
  taken. The larger of the two counts, whatever the code (a wrench needs its
  room by every one), and a member too short for its bolts is said with what
  governs. The nuts' widths across the flats: M12 to M30 from BOLTS (nut.blt,
  LGPL-2.1-or-later), 1/2 to 1 in. 1.5 d from FreeCAD Fasteners (LGPL-2.1; 3/4 in. gives the
  1.3 in. across the points of the standard's Table C4.1); a bolt of the
  library with a wider `head_across_flats` counts instead. A size of neither:
  at least the structure's default minimum (3 d). The bolt tools take the same
  (`ohl_structure_link::nut_room`).
- **The detailing practice in force** (O44 L29, Structures › Detailing
  practice): the structure file's own `[layout_practice]` over its code
  plugin's, value by value, over the default — exactly as Lay out joints
  takes it (a practice refused, or a plugin failing, leaves the default,
  said). From it: the bolts per end the layout gives an end without bolts
  (per member class, else its count) and the plate thicknesses the shop
  makes.

Per member:

1. **The leg takes its bolt** (an angle's connected leg w wide, t thick,
   root radius r; bolt d): at the gauge the layout draws one line at,
   g = w/2, the hole is clear of the root fillet, g ≥ t + r + d/2, and
   the toe is the code's edge distance away, w − g ≥ edge.
2. **The member holds its bolts**: per end n = the larger of the bolts it
   has (its own; without: the practice's count for its class) and ⌈N/P⌉
   (N the member's largest axial force over the cases divided by the
   case's strength factor), in one line, 2e + (n − 1)s per end (s with the
   room for the nuts, above); both
   ends' sum at most the member's length between its joints.
3. **A plate the shop makes takes its leg**: where the practice lists
   plate thicknesses, one at least as thick as the member's leg (a plate
   is never thinner than the thickest leg on it); none: an end onto a
   plate cannot be laid out, said.
4. **A bolt**: a member without bolts of its own whose leg takes no bolt
   of the library cannot be connected.

**An end where the member goes on in line through its joint as a piece of
the same section** (within the core's 1° for one part) holds no bolts
there: one part, by the rule decided 2026-11-19 (*"a change of section
is a splice; the same section is one part unless marked"*); rules 1 and 2
skip it. Pieces of one group get one section, so they stay one part.

These limits are about building the joint, not its strength: the joint
checks (bolt groups, plates, welds) stay the code plugin's, in every run.

## The code's limits (`member-limits`)

An optional export of the plugin interface 0.3 (additive, as ADR-0012
allows): per member, what the code bounds, the member's value as the code
works it out, the bound and its clause; an empty list: no limit (nothing
checked). A compression limit holds only for a member compressed in a
load case. The bundled plugins give, each value read in the standard:

| Code | Limit | Bound | Clause |
|---|---|---|---|
| ASCE 10-97 | L/r of a leg (members carrying calculated compressive stress) | < 150 | 3.4 |
| ASCE 10-97 | KL/r of other members | < 200 | 3.4 |
| ASCE 10-97 | KL/r of a redundant member | ≤ 250 | 3.4 |
| ASCE 10-97 | w/t of an angle's legs (compression members) | ≤ 25 | 3.7.1 |
| ASCE 10-97 | thickness of members ("suggested") | ≥ 3 mm (1/8 in.) | 3.3 |
| SIA 263:2013 | λ_K = L_K / i of a compression member, main load-carrying | ≤ 200 | 4.5.1.7 (5.4.1.7 for lattice members) |
| SIA 263:2013 | λ_K of bracing and secondary members (a redundant member) | ≤ 250 | 4.5.1.7 |

The values are the check's own: ASCE 10-97's L/r and KL/r with its
end-condition curves (3.7.4) and the buckling lengths worked out from the
bracing; SIA 263's λ_K as its check takes it.

**Left out** (the data do not say what they need): ASCE 10-97 3.4's
tension-only members "detailed with draw" (L/r between 300 and 500); 3.8.1
(lipped angles: none in OpenOHL's sections); SIA 263 4.5.1.7's 160 for
members of structures loaded in fatigue; SIA 263 5.7.3.2's least
thicknesses (cold-formed sheets and profiles only). SIA 263 bounds no flat
width to thickness of hot-rolled angles: a slender leg lowers the
resistance (class 4) in the check instead. ASCE 10-97 3.3's 3/16 in. for
connection plates is a plate's, not a member's: the detailing practice's
plate thicknesses hold it.

## The bolts (stage 1b)

(2026-11-27; built, in active development, not approved yet.) **Request:**
*"Are the bolt capacities checked too? And if it's a one sided bolt or 2
…"*, then *"Yes please"*. The bolts are checked by the code's plugin in
its member check (ASCE 10-97: bolt shear 4.3.2, bearing 4.4, block shear,
net section at each end; SIA 263: Table 16, 6.2.4.4, 6.2.4.5), on the
shear planes the plies prove (the plugins' theory pages). The bolt shear —
count × planes × the capacity per plane — **does not depend on the
section**: a heavier section never raises it. So, per trial:

1. A group whose members above the target **all fail by the capacity
   their plugin says the bolt shear governs** (the plugin's capacity named
   "bolt shear", tension or compression, the larger force over capacity;
   a member whose usage comes from a nominal force — ASCE 10-97's on a
   redundant member — where the bolt shear governs every capacity it has)
   is not moved to a heavier section for it: **the bolts govern**. Its
   members' own bolts (`[member.design] bolts`) are proposed, at least
   ⌈n · ratio⌉ of them (n their count, ratio the force over the bolt shear
   capacity over the target), at least one more each try; the same section
   is tried again (the plugin's check is the judge).
2. Where the member is **too short for more of them** (the joint-fit
   limits: the code's end distances and spacing along it), the next larger
   bolt of the project's bolt library (one per diameter,
   of the members' own grade while the library has a larger one of it,
   2026-12-25, another grade said; a bolt whose grade is not two numbers
   as "8.8", or to which the library gives neither a shear capacity nor an
   ultimate strength, left out and said: its shear could not be checked and
   it would pass whatever its force; of several
   the one with a shear capacity with the threads in the shear plane where
   given — on the safe side), as many as pass as the group's count did, by
   the bolts' per-plane capacities (else their areas times their ultimate
   strengths where both give one).
   A leg **too narrow for its bolt** asks for a heavier section, wide enough
   for it, not for a larger bolt, which it would take still less
   (2026-12-25, built, in active development, not approved yet; before, both
   asked for a larger bolt). A member both too short and too narrow gets the
   wider leg first.
3. A group failing by **bearing, block shear or the net section** goes on
   as before: those depend on the section's thickness and area, a heavier
   section can help.

At most 12 bolt proposals per bolt size of a group per round (the
program's bound); the bolts proposed carry over to the next round.
Members whose bolts are given at their ends (`[[connection]]`, level 4)
or not given have no bolt proposal (since stage 1c a group's members are
taken by their bolts' size, below). The window's
**Bolts** column and the command line's line under the group show them;
Apply writes them in the same undo step as the sections: the count, or a
new bolt with **its own values alone** — hole, shear capacity, ultimate
strength and grade, each of the old bolt's removed where the library gives
none (said for the strength), and so is a grade set on the old bolts
(`bolt_grade`) that is not the new bolt's. The shear planes and the holes in
one cross-section belong to the connection and stay. Until 2026-12-25 the
old bolt's `ultimate` stayed, in the trials and in the file: going from 8.8
to a larger bolt of 5.6, the shear was checked with 800 instead of 500 MPa,
not on the safe side. The runs now say a strength that is not its grade's
([Bolt grade](../user-guide/bolt-grade.md#bolt-grade)).

**Measured** on eight private towers (one vertical case, kept privately):
there no group's bolts govern — the same choice as without this step, the
CPU time within the noise. With every bolt's shear capacity divided by
four (a variant made so that they govern): 76 bolt proposals on seven of
the eight towers; 7 groups (17 members) left above the target, each mixing
bolts of 16 and 20 mm within the group, so without a proposal (said in the
result); 698 s of CPU time for the eight against 548 s (+27 %).

## The bolts per size, one bolt size per joint (stage 1c)

(2026-11-27; built, in active development, not approved yet.) The decisions of that day to stage 1b's questions — *"Okay with
recommendations go ahead"* — and, the same day, *"for the bolts please
try to use the same ones for a joint. this would ease the construction
once outside"*.

- **A proposal per bolt size within a group.** A group's members are
  taken by their own bolts' size — the diameter and the grade (a grade
  not given is the same size as any grade of its diameter; a shear
  capacity is no size: it also depends on the threads) — and each
  size is proposed on its own, as a group was in stage 1b: its count, else
  the next larger bolt of the library. Members of one group failing by
  another check (bearing, block shear, the net section) still make the
  group heavier; members of another size failing by their bolts get their
  bolts at the same trial.
- **One bolt size per joint wherever it can.** (1) More bolts of the
  joint's size first (the count above never changes a size). (2) Where a
  size's members go to a larger bolt (more do not fit their length), every
  member of the old size at their joints goes with them, and
  on through the joints those reach that had that size alone
  (`sizing_bolts::same_size`): each with **the same count of the larger
  bolt** — never less bolt shear or bearing (both rise with the diameter)
  — proposed and said ("one bolt size per joint: …" in the window and on
  the command line). (3) Mixed sizes only where one size cannot be had,
  each joint said with why: its bolts were of several sizes already; bolts
  laid out there (`[[connection]]`, a plate's own) keep theirs (lay the
  joint out again); a member the sizer does not change (its group kept or
  not sized); a member whose leg or length does not take the larger bolt
  (the joint-fit limits; checked, and such a member keeps its bolts); a
  member whose check fails with it (the larger hole lowers the net
  section: found in the final run, it keeps its bolts and the run is made
  again once). The joints with one size and with several are counted
  before and after (the window's notes, the command line's
  `one bolt size per joint: …` and `BOLT SIZES MIXED: joint …` lines).
- **The bolts govern and no proposal fits: the section kept.** Where no
  section passes, the bolts govern (their shear) and no bolt proposal is
  possible (bolts given at the members' ends, or the most proposals tried),
  the group keeps its **current section** (said: "its current section
  kept"), not stage 1's "least usage" choice — the lightest of sections
  failing alike (the decision of 2026-11-27).

**Measured** on the eight private towers (kept privately), every bolt's
shear capacity divided by four as in stage 1b, one vertical case: 83 bolt
proposals (stage 1b: 76) and **no group left above the target** (stage
1b: 7 groups, 17 members, each mixing 16 and 20 mm bolts); mass 155 944 kg
(stage 1b: 155 925); 510 s of CPU time for the eight (stage 1b's final
binary: 698 s, −27 %: groups settle with fewer trials). No size went up
there (no larger bolt needed), so every joint kept its sizes: joints with
one size 3 791 → 3 791, with several 2 970 → 2 970 (the towers as built
mix 16, 20 and 24 mm at many joints). With the towers' bolt library
beside them (larger bolts possible) the same: every proposal more bolts of
the same size, no bolts taken along by a joint (about 510 s of CPU time).
The joint rule is checked by the unit test `one_bolt_size_per_joint`
(a 16 mm member going to 20 mm takes the truss's other 16 mm bolts along;
a member whose leg does not take it stops it at its joint, said).

## Conservative assumptions

- **Conservative**: a member without a class is taken as one of ASCE
  10-97's "other members" (KL/r 200, the smaller of the two bounds that
  could apply); by SIA 263 every member but a redundant one as main
  load-carrying (200, not 250).
- **Conservative**: a crossing diagonal's slenderness for its limit is
  worked out with its partner not bracing it (the longer length): no load
  case is sent with the limits.
- **Conservative**: the section skipped before a trial (A·f_y times the
  target below the force) cannot pass any code; a member whose data give
  a capacity above A·f_y is not sized at all (its capacities written by
  hand).
- **Conservative**: a cycle takes per group the heaviest of the cycle's
  sections; a loop not settled the heavier of its last two choices; a
  choice the structure does not solve with is taken back (half-way by
  default) and never made as light as a choice that failed again.
- **Conservative**: the joint fit's bolts in one line (the longest
  arrangement) and an end distance on both sides of each end's group; the
  code's distances of a default bolt never below the default minimums.
- **Conservative**: a bolt proposal is tried until the plugin's check
  passes; bolts proposed in a round are never fewer in the next.
- **Conservative** (stage 1c): a member a joint takes along to a larger
  bolt keeps its count — the larger bolt's shear and bearing are never
  less; its net section (a larger hole) is checked in the final run, and a
  member failing with it keeps its bolts (said).
- **Assumed, not a safety question** (they decide whether a joint can be
  built, not its strength; Lay out joints checks the real joint): the
  nuts' widths (ordinary hexagon nuts: a wider one, of structural or
  heavy bolts, only where the bolt library gives its width); the
  gauge at mid-leg; the length between the joints' work points (the steel
  is shorter by its ends' cuts, so a member passing may still be short
  where the layout pulls its ends back — Lay out joints then says so); the
  bolt count from the bolt's capacity alone; pieces in line of one section
  taken as one part (as the decided rule).

## NOT ON THE SAFE SIDE, and what makes it safe

Each is said in the window and on the command line where it applies, with
what is left out, why that can be unsafe and what makes it safe:

- **The core's simple check**: (1) a design code's column curve,
  imperfections, net sections and connections are left out; (2) a chosen
  section can so be too small for a design code's check; (3) load the
  design code's plugin (`[analysis] capacity`, e.g. `asce10-97`,
  `sia263-2013`) and choose again.
- **No code limits known** (the simple check, or a plugin without
  `member-limits`): (1) the slenderness, flat width to thickness and least
  thickness limits are not checked; (2) a section can pass its usage and
  still break such a limit (a slender member the code does not allow);
  (3) a code plugin with the export (the bundled `asce10` and `sia263`).
- **Height extensions**: (1) the structure is sized as written, not on
  its extensions; (2) an extension changes the forces in the body (a
  taller one larger at the legs), so a member can be overloaded on one;
  (3) run Results on each extension after Apply, and size again where a
  member is above the target. (Create the members from the outline sizes
  on every extension changing the model since 2026-12-18 —
  [there](outline-members.md#5-height-extensions-2026-12-18) — and does
  not give this note.)
- **Legs chosen one by one** (`[[leg_extension]]`; said here since
  2026-12-24, before only by the creation from an outline): (1) the
  structure is sized with its legs as drawn; (2) a leg longer than the
  others changes the forces at its foot and in the braces above it; (3) run
  Results on the placed structure with its legs.

Said, not a safety question: the joint-fit limits off (a chosen member may
not be connectable); groups whose joints fit no section (to detail by
hand); legs thicker than every plate the practice lists; level 4 — the
joints' details were laid out for the old sections (lay them out again
after Apply).

The session's end releases and bolt slip (Results options, off by
default) and a placed structure's foot movements are not in the loop nor
in the proposal's run; each can only raise a usage, and the Results run
with them says it per member.

## Settings: effect and time

Measured on the validation truss below (the bundled ASCE 10-97 plugin; the
whole run about 0.6 s of CPU time, most of it the program's start and the
plugin's loading) and, for the time, on eight real towers of 600 to
2 700 members (kept privately): about 5 s to 2.5 min of CPU time for 40 to
360 groups, two to four rounds. The window shows each setting's effect
and the rounds' times measured in the last run.

| Setting | Default | Effect (validation truss) | Time |
|---|---|---|---|
| Target usage | 100 % (the most) | 90 %: no change (each group held by a limit, not its usage); 50 %: two groups heavier, 79 → 103 kg (the window says how many groups the target made heavier and by how much) | about the same: each section tried is one trial for every group at once |
| Keep to the joint-fit limits | on | off: the top chord an L40×4 instead of an L50×5 (79 → 76 kg) with 2 joint-fit problems (its 16 mm bolts do not fit its 40 mm legs); the window says how many groups the limits kept heavier and the mass, worked out in the same run | none extra |
| Split a group | none | the web split: each diagonal and the post its own section, 79 → 70 kg, more different sections | a little more per split group |
| Keep a group | none | left as it is | less |
| Take-back (command line `--take-back`) | `bisection` | on eight real towers 2.3 to 6.7 % lighter than `whole` (above) | 7 to 21 % more CPU time (the solves that did not succeed) |
| Release (command line `--no-release` leaves it out) | on | (question 17, above) the groups taken back with others for one buckling mode tried lighter again; on eight real towers 6.4 % lighter (r), 29 to 36 % (members created) | about the same (at most 32 solves a round; on the towers 12 to 36 in a run) |
| Rounds at most | 10 (at least 2) | the truss settles in 2, the towers in 2 to 4; one round could not show a choice holds with its own forces | one solve of every case and one trial per section tried, per round |

## Validation and tests

- The validation case `structsize-001`
  (`apps/structure/ohl-structure-tests/benchmarks/member-sizing.toml`, in
  the benchmark format, run by the integration test `member_sizing.rs`):
  a plane truss of three groups whose choice is proved the lightest
  passing one by **brute force** over every combination of the library's
  six angles (6³ = 216 full runs, the bundled ASCE 10-97 plugin, its
  limits and the joint fit). Each group is held by another rule, none by
  its usage: the bottom chord by 3.4's L/r < 150 of a leg, the top chord
  by the joint fit, the web by 3.4's KL/r < 200.
- The validation case `structsize-002`
  (`apps/structure/ohl-structure-tests/benchmarks/two-plates.toml`, run by
  `two_plates.rs`): a bar whose end lies between two plates — its bolt
  shear capacity twice the one plate's (40 → 80 kN), its usage half (0.75 →
  0.375), by hand; its geometry structsize-003's since 2026-12-09 (the
  second plate's own bolts clear of the end's, both plates on the end's
  leg), so that its joint checks fit too.
- Unit tests (`sizing_tests::the_bolts_govern`,
  `a_larger_bolt_by_its_capacity`): a truss whose bolts govern — more
  bolts proposed, the run passes, Apply writes them for the ticked group
  only; the count of a larger bolt by its capacity.
- Unit tests (`nut_room`, `joint_fit_by_hand`): the nuts' widths against
  the shipped metric library and the standard's Table C4.1; the least spacing
  by hand (M16: 37.2 mm); a member too short said with what governs.
- Unit tests (`ohl-structure-link` `sizing_tests`): the groups (by group
  and section, split, mirror images), the lightest passing section per
  group and the next lighter failing, the joint-fit limits by hand (pieces
  in line of one section and a splice), the detailing practice's plate
  thicknesses and bolt counts, the settings' effect, the loop with the
  members' weight, a cycle's heavier choice, Apply of the ticked groups
  only, a section outside the library, hand capacities left, a model file
  and a target above 100 % refused.
- The plugins' native tests: the limits by hand (ASCE 10-97 on an L50×5,
  SIA 263 on an L60×6).
- OHL-Structure's window (`sizing_ui_tests`): the run, the proposal,
  Apply as one undo step, Escape.
- The validation case `structsize-007`
  (`apps/structure/ohl-structure-tests/benchmarks/take-back-and-splices.toml`,
  run by `take_back.rs`): a column of two pinned pieces whose middle
  joint is held only by a cantilever brace (second order, a small
  sideways load starting the mode). By hand the brace's 3 E I / L³ against
  the pieces' geometric stiffness 2 P / L = 40 kN/m: the L70×7 34 kN/m
  (does not solve), the L80×8 58 kN/m (solves); proved by one full run
  per section. The sizer from the L100×10: `whole` keeps the L100×10,
  `halving` steps L40×4 → L70×7 → L90×9 (two steps), `bisection` ends at
  the L80×8, the lightest that solves.
- Unit test `sizing_tests::the_take_back_goes_half_way`: the half-way
  section on the family's list by hand, the steps in words.

## From level 2 to level 4 (O49 stage 4)

(Decision (2026-12-09): "Unless it's very critical go ahead with
recommendations" — questions 13 to 16; built the same day, in active
development, not approved yet.) One run of the member sizer with Lay
out joints in the loop, from an outline (level 2) or a sized structure
(level 3) to every joint laid out (level 4): `ohl-structure-size
--to-level-4` and section 5 of Create the members from the outline
([user guide](../user-guide/outline-members.md)); Lay out joints itself
is unchanged.

1. **Level 3**: the outline's members created (stage 2: first choice,
   groups proposed, the sizer from that start), or — every member with a
   section — the members sized (stage 1).
2. **Level 4**: every joint laid out with the layout's settings (the
   Lay out joints window's defaults; the command line takes the bolt
   files and the bolt diameter as `ohl-structure-layout` does).
3. **The loop**: each joint left not whole for a reason wider legs can
   help asks room (question 22, [below](#floors-only-where-wider-legs-help-question-22);
   `--floors-where-helps false`: every joint left asks, the rule before).
   Its **host** — the
   member at the joint the other ends bolt onto (the widest leg, not one
   of the ends left; the bigger member step's rule) — gets a **floor**,
   its least leg width, 1 mm wider than its legs now, so that its next
   sizing takes the next wider legs of its family. The members are sized
   again on the level 3 file (every group as usual; a group with a floor
   only from sections with legs at least that wide, the lightest of them
   passing the checks at the re-solved forces; a group with no such
   section left as it is, said) and the joints laid out again. Floors
   only rise and are kept **for the run only** (question 14: nothing
   stored, no file format change; the report lists them). It ends when
   every joint is whole, after two rounds in a row that gain no joint
   whole (question 20, below), when no new floor is asked (said why: none
   left for a reason wider legs help, each host at its floor, or its
   floor dropped before) or no group
   changes, after the most rounds (3 by default) or at the time limit (question 16:
   1 h by default; looked at between the steps, a sizing past the limit
   stopped and its round not counted, said).
4. **The best round** (question 15): the most joints whole, then the
   least member steel — said when it is not the last round. Its file is
   the answer (one undo step in the window), with every joint left listed
   by its reason as Lay out joints lists them.

**On the safe side**: every round's members are the sizer's at that
round's forces (a floor only makes a group heavier than the sizer would
choose; every group still passes its checks, a member above the target
said); the joints are the layout's own, with all its checks and honest
counts; the best round is chosen only among rounds run to their end.
**Conservative**: a floor that did not pay is dropped only after the
layout that judged it (the round it was in counted as run); a joint a
wider host would have helped two family steps on may stay left, said in
its reasons — the floors only cost steel, never a check. With
`--floors-where-helps false` the floor asks the next wider legs for
every joint left, whatever its reason — wider legs may not help every
reason; such a joint stays left, said, and costs steel only where its
host became heavier in the best round, which is counted in the
comparison (least steel at equal joints whole).

**Time**: the estimate shown before a run is the most a run with every
round takes: creating about 0.07 s and sizing about 0.04 s per member,
laying out about 0.55 s per joint, times the rounds — the rates
measured in the runs below (creating and sizing their totals per member;
laying out the most per joint and layout, the later rounds' wider
members laid out slower than the first round's 0.36 to 0.43 s). It is
above every run's measured time there (27 to 100 % of it; the loop often
ends sooner). The time taken is measured and shown after. On the
invented outline of the user guide (32 members, 12 joints) one round
took about 1 s, no joint whole there: none of its joints left is left
for a reason wider legs can help (question 22), so no floor is asked and
the loop ends, said (with every joint asking, `--floors-where-helps
false`, three rounds, the loop stopping after two rounds in a row
without gain, question 20; the first round the best).

**Measured** (2026-12-09, the eight private towers, the graded section
library, their load tables and bolts, the layout's defaults of that day;
four layout threads, two for the solves; against the same tools run by
hand — the sizer, then Lay out joints on its file):

| Start | Run | Joints whole (of those the layout can lay out) | Member steel | Processor time |
|---|---|---|---|---|
| real sections (level 3) | by hand | 556 of 6 551 (8.5 %) | 135.8 t | 3 140 s |
| real sections (level 3) | level 2 to 4, 3 rounds | 881 (13.4 %) | 221.3 t | 13 185 s |
| outlines, groups proposed | by hand | 510 of 6 691 (7.6 %) | 132.4 t | 4 158 s |
| outlines, groups proposed | level 2 to 4, 3 rounds | 694 (10.4 %) | 198.4 t | 12 862 s |

The loop's first round is the run by hand on every tower (the same
joints whole, the same steel). Every round's members are the sizer's at
that round's forces (the members above the target are counted per round
since these runs: none in any round of the runs that counted them). From the real sections every
tower gained joints, its best round the last one (4 of 4); from the
outlines five towers gained (their best round the last), one (the
smallest) lost joints after its first round (86 → 50 whole, the best
round its first, said), and two ended after their first round: the
sizing with the floors did not solve at its final run (a buckling mode
at joints held in one plane, as in [question
19](outline-members.md#3-the-first-choice); the first round kept,
said). **Question 23** traced this to the sizer: on both towers the
sizing with the floors ended in a cycle, and the cycle's heaviest
sections per group were never solved together — one group's among them
let the mode through. Fixed 2026-12-10 ([the loop](#the-loop), step 4:
the groups not at the sections last solved go back to them until the
final run solves): measured again (the two towers side by side, the
binary of the fix), one group went back on each, and both ran all four
rounds — 89 → 132 and 79 → 95 joints whole in their best rounds (their
last), 16.6 → 22.6 t and 15.8 → 22.0 t of member steel, processor time
795 → 2 114 s and 649 → 1 800 s (three more rounds); with them the
outlines' total is 753 joints whole (11.3 %), 210.6 t. The joints gained cost steel: +63 % from the
real sections (+325 joints whole), +50 % from the outlines (+184); most
joints left are left for reasons wider legs do not change (a member
lying off the face it bolts onto, by its roll: 461 of the 822 left in
the best round of the tower looked at; open question 21). The floors
stay **for the run only**; nothing in Lay out joints changed.

### The loop stops without gain (question 20)

(Decision (2026-12-09): "Unless it's very critical go ahead with
recommendations"; built the same day, in active development, not
approved yet.) A round that gains no joint whole — no more joints whole
than the best round before it — is a round whose floors did not pay.
The loop stops after **two such rounds in a row** (`--stop-without-gain
2`, the default; 0 never stops there), said in why it ended; the best
round is chosen as before among the rounds run. The question asked
about one such round; measured, one is too few: on the sixteen runs
above, after a round without gain the next rounds still gained on three
(2, 7 and 49 joints whole — the floors widen the hosts one family step
per round, and a joint may need two), so stopping after one would have
lost 58 joints whole in all; after two in a row no run gained again.
With two, at the default three rounds, one run stops early (the
smallest tower from its outline: its round 2 and round 3 gained
nothing; the same best round, its file byte for byte; processor time
234 → 174 s, −26 %, measured in one sitting); the other fifteen runs are
unchanged (their rounds and files byte for byte, the stop only ends the
loop sooner). The saving grows with more rounds (open question 24).

The window says the estimate under a minute in seconds ("at most about
22 s"), else in minutes with the seconds ("at most about 3 min
(180 s)"), and counts the rounds alike in *Last run* and in why the loop
ended: the rounds laid out, the first layout one of them ("4 round(s)
laid out … the most rounds reached (4 laid out: the first and 3
more)").

### Floors only where wider legs help (question 22)

(Decision (2026-12-09): "Unless it's very critical go ahead with
recommendations"; built 2026-12-10, in active development, not approved
yet.) A joint left asks its host a floor only where one of its ends is
left for a reason wider legs can change: a bolt or an edge distance that
does not fit (the bolts after the fit, bolts off the flange), a clash (a
clash, one left after the turns, a plate running into a part), or no
room (pulled back). An end left by its own roll, plane or length, by a
form, by a value given by hand, or by a plate nothing holds asks nothing:
a wider host does not change it. A floor raised is **judged after the
next layout**: kept where the ends left at its joints are fewer than
before, else dropped (the floor before it back) and its member **not
asked again** in the run; each round says how many floors it kept and
dropped. `--floors-where-helps false` (the window's tick off) gives the
rule before: every joint left asks, every floor kept.

**Measured** (2026-12-10, the eight towers from their outlines, groups
proposed, the graded library, their load tables and bolts, the layout's
defaults of that day, three rounds after the first layout; against
every joint asking, the loop of question 23's fix):

| Start | Floors | Joints whole (best rounds) | Member steel | Processor time |
|---|---|---|---|---|
| outlines | every joint left asks, every floor kept | 753 | 210.5 t | 15 332 s |
| outlines | only where wider legs help, kept where they paid | 624 (−129) | 149.8 t (−29 %) | 14 571 s (−5 %) |
| real sections | every joint left asks, every floor kept | 881 | 221.3 t | 13 185 s |
| real sections | only where wider legs help, kept where they paid | 694 (−187) | 149.4 t (−32 %) | 10 499 s (−20 %) |

(From the real sections every tower lost: 1 to 40 joints whole each.)
Most floors raised do not pay: in round 2, 13 to 45 per tower were kept
and 16 to 210 dropped (most ends left at a joint asking are left by an
end's own roll or plane too, which no floor changes). One tower gained (30 → 39
joints whole, 53.4 → 33.3 t), one is the same, six lost 5 to 32 joints
whole each — a floor kept only where it paid at once misses the joints
that need two family steps, or whose host's wider legs pay only with a
neighbour's. Against the run by hand (510 joints whole, 132.4 t from the outlines;
556, 135.8 t from the real sections) the loop gains 114 joints whole for
17.4 t more steel with it (6.6 joints per tonne), 243 for 78.1 t without
(3.1 per tonne); from the real sections 138 for 13.6 t (10.1 per tonne)
against 325 for 85.5 t (3.8 per tonne). On by default as
decided; the counts both ways are said here (open question 26).

### Orient angles before each layout (question 21)

(Decision (2026-12-09): "Unless it's very critical go ahead with
recommendations"; built 2026-12-10, in active development, not approved
yet.) With `--orient-angles true` (the window's tick *Orient angles
before each layout*), each round's level 3 file goes through Design ›
Orient angles before its layout — the layout's own tool with its
defaults, the rolls in the file replaced (in this run the program
chooses the members' rolls as it chooses their sections; joint details
given by hand are kept) — and each round says how many angles it
turned. Most joints a fresh level 3 file leaves are ends lying off the
face they bolt onto, by the generator's rolls; Orient angles lays them
on it. Lay out joints and Orient angles themselves are unchanged.

**Measured** (2026-12-10, the eight towers from their outlines (groups
proposed) and from their real sections, as above, floors only where
wider legs help in both):

| Start | Orient angles | Joints whole (best rounds) | Member steel | Processor time |
|---|---|---|---|---|
| outlines | off | 624 | 149.8 t | 14 571 s |
| outlines | on | 1 338 (+714, ×2.1) | 161.6 t (+8 %) | 33 944 s (+133 %) |
| real sections | off | 694 | 149.4 t | 10 499 s |
| real sections | on | 1 425 (+731, ×2.1) | 152.0 t (+2 %) | 27 114 s (+158 %) |

Every tower gained (+29 to +136 joints whole from the outlines, +50 to
+134 from the real sections), none lost. Already its first round — the
real sections laid out once after Orient angles, no floor yet — has 1 249
joints whole against 556 by hand. The
turning itself takes 1 to 2 s a round (2 064 to 2 260 angles in round
1, up to 37 in the later rounds); the time is the layout's: with the
ends on their faces it plans and checks about four times as many ends
in depth (layout 4 533 → 18 497 s of the runs' clock in all), about the
same time per joint whole (23 → 25 s). The decision kept it on only at
no more than a tenth more time: **off by default**, said (open question
27). The estimate shown before a run counts the layout
`ORIENT_LAYOUT_FACTOR` (3) times as long with the tick on (the runs
from the outlines took up to 2.3 times the estimate without it; those
from the real sections, estimated with it, 12 to 67 % of theirs).

### Every default, the four starts (part E)

**Measured** (2026-12-10, the eight towers, the graded library, their
load tables and bolts, the layout's defaults of that day; floors only
where wider legs help, Orient angles off, three rounds after the first
layout, the stop after two rounds without gain; against the same tools
run by hand — the sizer, then Lay out joints on its file; from the
outlines a = their groups kept, b = groups proposed, c = no groups):

| Start | By hand: joints whole, steel, time | Level 2 to 4: joints whole, steel, time | Rounds laid out |
|---|---|---|---|
| real sections | 556 of 6 551 (8.5 %), 135.8 t, 3 140 s | 694 (10.6 %), 149.4 t, 10 499 s | 32 |
| outlines a (7 towers) | 332 of 5 717 (5.8 %), 114.1 t, 3 360 s | 432 (7.6 %), 129.1 t, 12 108 s | 28 |
| outlines b | 510 of 6 691 (7.6 %), 132.4 t, 4 158 s | 624 (9.3 %), 149.8 t, 14 571 s | 31 |
| outlines c | 514 of 6 691 (7.7 %), 138.0 t, 4 176 s | 586 (8.8 %), 157.4 t, 14 472 s | 30 |

The loop's first round is the run by hand on every tower (the same
joints whole, the same steel). It gains joints whole from every start
(+14 % to +30 %) for 10 % to 14 % more member steel at about 3.3 to 3.6
times the processor time; no member is above the target in any round.
The eighth tower from its outline with its groups kept (a) is refused
by both — its first choice's buckling mode returns to a joint held in
one plane (question 25, the joint and its members named). Every run
stayed under the estimate shown before it (at most 97 % of it), so the
estimate's rates are kept.

## Later stages (ROADMAP O49)

Level 3 members created from a level 2 outline: built as stage 2
(2026-11-28, [Members created from an outline](outline-members.md)).
The joint layout's "bigger member" calling the sizer: built 2026-12-09,
off by default ([Joint layout — a bigger member](joint-layout.md#a-bigger-member-where-a-joint-needs-room);
the sizer's `Settings::room`: only the groups of the members named,
each from its family's sections with legs at least that wide). Sizing
with the joint layout in the loop: built 2026-12-09 as stage 4
([above](#from-level-2-to-level-4-o49-stage-4)).
