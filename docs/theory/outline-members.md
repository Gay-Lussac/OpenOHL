# Members created from an outline

(2026-11-28, roadmap O49 stage 2; **built, in active development, not
approved yet**.) **Request (2026-11-26):** *"Would it maybe help the
joints to also automate the level 3? (choice of members) where there
would be a basic choice and then plugins can adapt the values based on
norms"*, then *"Okay go ahead with the builder"*. Stage 1 is
[the member sizer](member-sizing.md): it chooses the sections of a
structure that already has some. This page says how OHL-Structure gives
a first section to the members of a **level 2 outline** — sticks without
a section ([the levels](../development/structure-detail.md)) — so that
the sizer can start, what that first choice is and is not, and what is
assumed. The window is
[Create the members from the outline](../user-guide/outline-members.md).

## What it answers

For every member without a section: a section of the project's section
library, such that the structure with the proposal applied is a level 3
design whose every member passes the design code's check, the code's
limits and the joint-fit limits — or, where the library has no such
section for a group, the plain statement that it has none (the members
stay outline members; the structure stays level 2 there).

Four steps, in this order: the roles, the groups, the first choice, the
member sizer. The first three are the **program's own** (no design code
enters); the fourth is stage 1 unchanged, where the code's plugin
decides. The same outline gives the same proposal (no random choice, no
order of a hash map).

## 1. The role of a member

A role decides the family a member is chosen from, its starting
slenderness and — where the file gives none — the class written with its
section (the code's limits depend on the class).

| Role | From the file's class | From the generator | From the shape (no class) |
|---|---|---|---|
| leg | `leg` | the group `<generator>-leg` of the body generator that made it | within 30° of the vertical, and in line (within 10° per joint) from a **foot** — a joint whose support holds it up (`fixed`, `pinned`, or directions with z) |
| diagonal | `bracing` or `crossing`, not horizontal | | everything else |
| horizontal | `bracing` or `crossing`, within 5° of the horizontal (plan and hip members with them) | | within 5° of the horizontal |
| redundant | `redundant` | the groups `<generator>-redundant-…` | **never** |

The angles are the program's values, those the joint layout already uses
(a body leg within 30° of the vertical; a taper change of a few degrees
still in line; horizontal within 5°), not a standard's. The class
written: `leg` for a leg, `bracing` for a diagonal or horizontal,
`redundant` only for a generator's redundant.

- **Conservative**: a member the shape takes as a leg gets the class
  `leg`, the stricter slenderness limit of the bundled codes (ASCE 10-97
  3.4: L/r < 150 instead of 200).
- **NOT ON THE SAFE SIDE** — redundants not known from the shape:
  (1) the check of redundant members' nominal force
  ([`[analysis] redundant_force`](structures-fe.md#optional-checks-redundant-members-force-climbing-load),
  where the structure asks for it) takes the members of class `redundant`
  only, so it leaves out a member that only braces another but carries no
  class; (2) such a member is then sized by its computed force (about
  nothing in a truss model) and its slenderness alone and can be too weak
  to hold the member it braces; (3) give those members the class
  `redundant` and create again. Said in the window and on the command
  line whenever a role comes from the shape. (Its slenderness limit is
  then the stricter one of a bracing member: conservative there.)
- **Said, not a safety question**: a leg the shape does not find (an
  arm's chord, a leg not running up from a foot) is a diagonal or a
  horizontal — it is then held to 200 instead of 150 by ASCE 10-97;
  the Role column shows it, the designer gives the class.

## 2. The groups

One group gets one section: the fabrication's repetition. A member's
`group` in the file is kept as it is. Members with **neither a group nor
a section** are proposed groups, by three rules:

1. **the same role** only;
2. **pieces in line one part**: two members running on through a shared
   joint within 1° (the core's angle for one part, as the joint fit and
   Continuous members take it) are one group — a bar is one piece of
   steel; a change of section would be a splice, which an outline does
   not show;
3. **mirror images one group**: members whose two ends are mirror images
   about the structure's x = 0 plane, its y = 0 plane or both (ends
   within a millimetre) — the structure's own axes are at its centre.

The groups are named by role and numbered bottom up (`leg-1`,
`diagonal-3`…; the lowest end first, a name in use skipped). They are a
**proposal**: shown in the table, written with Apply, the designer's to
change. With the proposal off, each such member is sized alone.

**What follows from rule 2**: a leg running straight from the foot to
the top is one group, one section — heavier than a real tower whose leg
is spliced and stepped down two or three times. The outline does not say
where the splices are. Rule 3
does not join the transverse and the longitudinal faces of a square
tower: they carry different forces.

**The longest piece** (2026-12-06, roadmap O49 question 4; Decision
(2026-12-06): "go ahead with recommendations"; built, in active
development, not approved yet): a setting, the shop's longest bar in
metres — none by default (a leg in line one group, as above). Given,
rule 2 ends a **leg** run (leg pieces running on in line) at a joint
before it grows longer than that: from the run's lowest end up, each
piece as long as it can be in whole members, the next part of the run a
group of its own — where the leg is spliced. Mirror images then join the
pieces as rule 3 says (the legs of a symmetric tower are spliced at the
same heights, so their pieces stay apart). A leg member longer than the
longest piece on its own is a piece by itself, said (a splice within it
needs a joint there). Only legs: the other roles' runs are short and
not spliced by this rule. *Assumed, not a safety question*: where the
splice falls (the lowest joint before the bar is full) — a splice only
decides which members share a section; every member is checked with its
own forces, and the joint fit's rule for pieces in line of different
groups (a splice) is the sizer's as for any split group. The splice
joint's own detail (its splice plates, its bolts) is Lay out joints' and
the joint checks'. The longest piece is a setting
(`ohl-structure-size --create --longest-piece`) and, since 2026-12-09
(O49 question 11), a value of the detailing practice
(`[layout_practice.sizing] longest_piece`, practice version 5, structure
file version 38), which the window and the command line take where they
give none of their own — the command line's wins. A "splice here" mark
on a joint is not built (a joint field, a file format change: only if
the longest piece is not enough).

## 3. The first choice

The sizer needs a structure that solves: a section on every member. The
first choice gives one — **the program's own starting rule, not a design
code's**. Per group, from its role's **family** (a shape and a steel of
the library; by default the library's equal angles of the steel most of
them have, the lower yield strength first where as many), the sections
taken from the lightest:

1. **Slenderness**: every member's L_k / r_min at most its role's
   starting value, r_min the section's least radius of gyration.
   **L_k for the first choice** is measured along the member's *run* —
   the members continuing it in line through its joints
   (`ohl_structures_fe::bracing`, the geometry the code plugins get their
   buckling lengths from) — between the nearest points **held in two
   directions** square to the run (by two members not in one plane with
   it, or by a support) on either side, the run's ends counting as held;
   never below the member's own (`lk`, else `k` × its length between its
   joints; the run of a member cut at an attachment point goes on through
   the joint of the cut). A joint braced in one plane only does not shorten it: the
   least radius is taken with the longest of the lengths — on the safe
   side, and what keeps a second-order solve from buckling there.
   Defaults: legs 100, diagonals and horizontals 150, redundants 200 —
   the program's own, each below the slenderness limits of the bundled
   codes (ASCE 10-97 3.4: 150, 200, 250; SIA 263 4.5.1.7: 200, 250), so
   the start itself meets them.
2. **Forces**: the outline is solved once with the slenderness choice,
   **in first order** (so that a member chosen without its force cannot
   buckle and stop the solve); then every member's largest tension must
   be at most the starting share of A·f_y, and its largest compression at
   most that share of the smaller of A·f_y and its Euler load
   π² E A r_min² / L_k² (the same L_k). Default share: 50 % — room for the buckling
   reduction and the net section that the code's check then works out;
   half the Euler load also keeps the structure's own second-order solve
   stable.

The lightest section meeting both is the first choice; where none of the
family does, the heaviest, said. The structure is then solved as its
file says (second order by default). **Where it does not solve** — a
joint's buckling mode that members stiffer in bending would hold —, the
groups of the members the solver names (in compression at the joint
moving most, straining most in the mode) **and of every member meeting
at the joints it moves most** start **two sections up** in their family
at once (O49 question 19, Decision (2026-12-09); before, the named
members' groups alone, else those around), and it is solved again, at
most 12 times (the program's bound); where no such group can still go
up, every group starts heavier (the share halved). Said in the notes and
on each group, and each try with the solver's words while it runs
(`--heavier-named-only` gives the rule before). Not solving even then,
the creation stops with the solver's words (the outline's bracing, not
its sections, is the question). **Where the mode returns** to a joint it
moved most in an earlier try — the groups there started heavier since —
and that joint is **held only in one line or one plane** (every member
meeting there within 1° of it, the program's bound), the creation stops
at once (O49 question 25, Decision (2026-12-09)): the words name each
such joint, the members holding it and their plane ("J7 (held by …, all
in the horizontal plane z = 0.00 m)"), and say that no section change
gives it a member out of that plane — the outline's bracing there is the
designer's. A joint held in space (its members not in one plane) does
not stop the tries: heavier members there can still hold it
(`--heavier-every-try` gives the rule before, every try up to 12).

*Measured (question 25, 2026-12-10, the one private tower whose first
choice does not solve, its groups kept (below), one sitting):* refused
at the third try instead of the twelfth,
naming the crossarm tip (its four arm members and the hanger, all in the
horizontal plane through it); 28.6 s of processor time instead of
55.4 s (−48 %); the other towers' first choices solve at once or after
one heavier start, where the rule cannot stop them.

*Measured (question 19, 2026-12-09, the eight private towers, the graded
library):* only one tower's first choice does not solve. With the groups
dropped (proposed) the named members' groups already were those around
(13 groups in one try): the written files are byte for byte the rule
before. With the tower's own groups kept it still does not solve: twelve
tries of 7 to 18 groups each (6 to 9 before), the mode moving between
two joints held in one plane — a crossarm tip whose four arm members
and the insulator's hanger all lie in one horizontal plane, and the
top of the peak — at compressions of 2 to 4 kN, far below the members'
own buckling loads: making the groups there heavier moved the mode from
one joint to the other without removing either (the mode is the joints'
holding, not the members' size). Refused, said, as before (57 s of
processor time either way); the outline's bracing there is the
designer's (open question 25, roadmap O49).

Members of a group in which other members have a section given by hand
take that section (the most used one of the group): a group has one
section.

**What the first choice is not.** It is not checked by a design code and
is never proposed for itself: the sizer starts at it, a group goes back
to it when the structure does not solve with a lighter choice (stage 1's
rule), and where the forces depend on the members' stiffness the first
round's forces come from it. In a statically determinate structure the
final choice does not depend on it at all (the validation case shows
it). The window shows both choices side by side.

**The wind, ice and snow** on the members are those of the first choice
in its solves, then of the sizer's sections
([there](member-sizing.md#the-wind-ice-and-snow-of-the-chosen-sections)).
An outline's sticks have no width: until 2026-12-21 the creation took the
loads of the outline, so no wind, ice or snow on the body at all (not on
the safe side: an invented tower created for 950 Pa and for 2 500 Pa came
out the same, 82 % said, 152 % in Results at 2 500 Pa). A structure
created before with such loads is to be run again in Results and sized
again.

## 4. The member sizer

Stage 1 from the first choice: per group the lightest section of its
family passing the code's check at the target, the code's limits
(`member-limits`) and the joint-fit limits; the forces solved again until
the choice settles; the proposal a full run with the chosen sections
([the member sizer](member-sizing.md)). One value differs: where the
structure does not solve with a choice and the solver names no group,
the nearer **eighth** of the groups made lighter goes back each time
(from sections given by hand: the nearer half), at most 40 times — 80
half-way, then 40 all the way for the groups named, with the default
take-back — before every group goes back; finer, because a group taken
back here starts from the program's first choice, which is heavy, not
from a designer's section. Since 2026-12-06 a group taken back goes
**half-way** to its first choice each time, not all the way (the
[take-back](member-sizing.md#the-take-back-o49-question-9), the
default `bisection`). **What this costs and gains is measured below.** Groups whose sections
were given by hand are **kept** unless the designer names them. A member
without bolts is checked for its joint fit with OpenOHL's default bolt
(the largest of the structure's bolt library its leg takes); without a
bolt library it cannot be checked, said.

## 5. Height extensions (2026-12-18)

An outline whose height extensions change its model — a piece of its own
below the feet (`[[extension.node]]`, `[[extension.member]]`), or a leg
made longer (`[[extension.leg]]`) — is created on **each form** of it:

1. **As written**: steps 1 to 4 on the body, as above.
2. **On each such extension**, the body's members with the sections of
   step 1 (in memory, nothing written) and the structure standing on the
   extension — its piece's joints and members with the body's, the body's
   joints the piece reaches no longer supported, its legs lowered, the
   piece's own loads (a pressure on every member, the case's wind, snow
   and ice on its members) as a run on that extension puts them: the
   extension's own members without a section go through steps 1 to 4
   **as the body's do** (their roles from the shape, a bracing as a
   bracing; their groups — a member in a group of the file with the
   body's members takes that group's section and is sized with it; the
   first choice; the sizer), and the **groups created as written are
   sized again** on it. An extension with no member without a section
   (a longer leg only) has the body's created groups sized on it alone.
   The other extensions are not part of that structure (an id is one
   member on the body and on each extension).
3. **Per group the heaviest** section of the forms it is sized on is
   taken (a group of the file spanning the body and an extension's piece
   one section, as the file says).
4. **The check**: every form — as written and on each such extension —
   is run with the sections taken (OHL-Structure's full run); a group
   with a member above the target goes **one section heavier** in its
   family and every form is run again, at most 6 rounds (the program's
   bound on the work). A member still above the target is listed ABOVE
   THE TARGET with its form, said.

An extension's own members are shown as groups of their own
(`diagonal · extension +3`) and written into their extension's tables
with Apply. A height extension with neither a piece nor legs is the
structure as written standing higher: no force changes, said.

**Before** (until 2026-12-18): an extension's own members were not
created (to give by hand) and the body was sized as written only — NOT ON
THE SAFE SIDE, since an extension changes the forces in the body.

**Cost**: steps 1 to 4 once per form, then a full run of every form per
round of the check — on the invented two-panel tower with one extension,
1.3 s as written alone, 1.9 s with the extension.

**No section passes**: a group that ends above the target, or for which
no section meets the code's limits, is **not created** — Apply does not
write it, whatever is ticked; its members stay without a section and the
structure stays level 2 (its level is worked out from the file: every
member with a section). Said per group, with the sizer's reason.

**On a structure with extensions** (2026-12-21) the same: a group for
which no section passes **on one of the forms** is not created on any —
its section would not do where the structure stands on that form — and is
named with each form and the sizer's reason there; the other groups keep
their sections. A structure with a member without a section cannot be
solved, so in the check of every form (step 4) the members left without
one stand with the **heaviest section tried** for them, which does not
pass: they are listed ABOVE THE TARGET, the largest usage is theirs, and
the other groups' usages are those of the structure with these members at
that section — not of the file as Apply leaves it. Give them a section
(another family, a larger library, another arrangement) and create again.
Before, the check stopped the whole creation with "missing field
`section`" and no group was proposed.

## Conservative assumptions

- **Conservative**: the first choice's share of the Euler load (half)
  and of A·f_y; its buckling length along the run between the points held
  in two directions, with the least radius of gyration; a start made
  heavier where the structure does not solve, never lighter.
- **Conservative**: a member the shape takes as a leg is held to the
  code's leg limits; a member of a group takes its own role's starting
  slenderness (a group mixing roles is held to each).
- **Conservative**: everything [the member sizer](member-sizing.md#conservative-assumptions)
  assumes — a member without a class as one of ASCE 10-97's "other
  members", the heavier choice of a cycle, a choice that does not solve
  taken back.
- **Assumed, not a safety question** (they decide the proposal's shape,
  the code's check decides its strength): the angles of the roles from
  the shape; pieces in line one part; the mirror images within a
  millimetre; the first-order solve for the first forces; the default
  family (equal angles).

## NOT ON THE SAFE SIDE, and what makes it safe

- **Redundants not known from the shape** (above, step 1): class them
  `redundant` and create again.
- **Everything the member sizer says** where it applies: the core's
  simple check, no code limits known
  ([there](member-sizing.md#not-on-the-safe-side-and-what-makes-it-safe)).
  Height extensions changing the model are sized on (section 5), so the
  sizer's note on them is not given here.
- **Legs chosen one by one** (`[[leg_extension]]`, the lengths any leg of
  a placed structure may take): (1) not sized on — the forms are the
  structure as written and its extensions; (2) a longer leg changes the
  forces at its foot and in the members meeting there, so one can be
  overloaded on a placed structure; (3) run Results on the structure as
  the line places it (its legs) after Apply and give a member above the
  target a heavier section. Said when the structure has such lengths.

Said, not a safety question: no bolt library (the joint fit of created
members not checked); a created angle's roll (Orient angles, then Lay
out joints).

## Settings: effect and time

Measured on the invented outline of the user guide's pictures (a square
tower of two panels, 32 members, the bundled ASCE 10-97 plugin; the
whole run about 0.8 s of CPU time, most of it the program's start and
the plugin's loading) and on eight real towers stripped to outlines
(kept privately; below). The window shows each setting's effect and time
measured in the last run.

| Setting | Default | Effect (invented outline) | Time |
|---|---|---|---|
| Starting slenderness per role | 100, 150, 150, 200 | 60/100/100: 391 kg at the start; 150/250/250: 194 kg; the default: 234 kg — 129 kg at the end every time | none |
| Starting share of A·f_y and the Euler load | 50 % | 10 %: 351 kg at the start, 129 kg at the end; 100 %: as the default (the slenderness governs there) | one first-order solve of every case, whatever its value |
| Propose groups | on | off: 32 members each alone, 117 kg instead of 129 kg (9 groups) | off: 1.3 s instead of 0.8 s (more groups, three rounds instead of two) |
| Sections given by hand: replace | none | a named group is sized too | a little more |
| Section families per role | the library's equal angles (a steel per class from the detailing practice where it gives one, since 2026-12-09) | another shape or steel is chosen from; the eight real towers' own steel per class gives the same members (one steel grade in every class) | grows with the family's size |
| Target, joint-fit limits, rounds | 100 %, on, 10 | as in the member sizer (80 %: 136 kg instead of 129 kg) | as there |
| Take-back (command line `--take-back`) | `bisection` | as in the [member sizer](member-sizing.md#the-take-back-o49-question-9): the eight real towers 2.3 to 5.7 % lighter than `whole` | 18 to 21 % more |
| Longest piece of a leg (command line `--longest-piece`, or the detailing practice's `longest_piece`) | none | the eight real towers at 12 m: 2.2 to 2.3 % lighter, 29 more groups (below) | about the same |

**Measured on eight real lattice towers** (580 to 2 700 members each,
17 175 in all; kept privately), their sections stripped to make outlines
(the members that are not design-checked kept theirs), one vertical load
case, the bundled ASCE 10-97 plugin, the default settings. Masses are
those of the sized members (leg widths and thickness × 7 850 kg/m³, the
root fillets left out — the same for every row):

| | Groups | Mass | Above the target | Left without a section | Groups taken back | CPU time |
|---|---|---|---|---|---|---|
| the towers as built | 2 353 | 259.5 t | | | | |
| the member sizer from the towers' real sections (stage 1) | 2 353 | 137.8 t | 0 | | 148 | 571 s |
| from the outlines, the towers' groups kept | 2 353 | 197.5 t | 0 | 0 | 510 (12 more started heavier) | 978 s |
| from the outlines, the groups dropped and proposed | 3 859 | 205.0 t | 0 | 0 | 520 (12 more started heavier) | 1 001 s |

- **Every member is created and passes**: none above the target, none
  left an outline member, on all eight towers and in both variants; the
  joint-fit problems left: 8 on one tower with the groups kept, none
  otherwise.
- **Lighter than as built, heavier than stage 1 from the real
  sections**: 24 % (groups kept) and 21 % (groups proposed) below the
  towers as built — one vertical case says nothing of a real design —
  but 43 % and 49 % above what the member sizer reaches when it starts
  from the towers' real sections. Two causes, both measured:
  1. **A choice the structure does not solve with goes back to the first
     choice**, the program's heavy start (stage 1's rule, said per
     group). On three towers 155 to 177 groups each went back and the
     result is 17 to 21 % *heavier than as built*; on a fourth 34 groups
     went back (10 % above stage 1). From the real sections the same
     towers took back 10, 0, 0 and 138 groups — to a designer's sections.
  2. **One family per role**: every created member is an equal angle of
     the library's most numerous steel, where the towers' own groups use
     several steels. The four towers on which no group was taken back end
     0 to 19 % above stage 1 for this reason alone.
- **Per member** (groups kept): against stage 1, 10 445 members get the
  same section, 1 007 a lighter one, 5 723 a heavier one; against the
  towers as built, 2 049 the same, 10 141 lighter, 4 985 heavier.
- **Proposed groups**: 3 859 instead of the towers' 2 353 — the towers'
  own groups also join members that are not mirror images of each other
  (one section over several panels); the mass differs by 4 %.
- **Time**: 8 s to 4.7 min of CPU time per tower (three to seven
  rounds), 1.7 times stage 1's in all: the first choice's two solves and,
  where groups are taken back, the solves that did not succeed.
- A start by the pieces' own lengths (instead of the run between the
  points held in two directions) did not solve on three of the five
  towers it was tried on — on one of them also with the groups the solver
  names made heavier twelve times: the reason for the first choice's
  buckling length.

**Since 2026-12-06** (the same towers and case): with the default
take-back (`bisection`) the groups kept 192.9 t (−2.3 %), the groups
proposed 194.9 t (−4.9 %), the roles from the shape too 203.5 t
(−5.7 %), every member passing; CPU time 18 to 21 % more. **The legs
spliced by a longest piece of 12 m** (groups proposed, `bisection`):
every leg run longer (eight per tower) split into 16 to 32 pieces per
tower, 3 888 groups instead of 3 859, 190.5 t instead of 194.9 t (−2.3 %;
roles from the shape too: 198.9 t instead of 203.5 t, −2.2 %), every
member passing, the CPU time about the same (1 134 s and 1 174 s).
**The steel per role**: these towers use one steel grade for every role
(S355-class, its thicker angles under a material of their own for the
reduced yield strength), so naming the towers' own steel per role
changes nothing — the written files are the same byte for byte as with
the default family (two towers compared); the gap to stage 1 from the
real sections comes from the **shapes** (star angles in the legs, double
angles in the bracing, which stage 1 keeps from each group's own
section) and from the thicker angles lying in another material, not from
the steel.

What this says: from an outline the proposal is a **passing level 3
design to start from**, not yet the lightest one. Choosing the steel per
role (the families) and running Choose the members again after the first
Apply are the designer's levers today; a start nearer to the final
choice, so that a group taken back loses little, is the open work (the
questions in the roadmap).

## Validation and tests

- The validation case `structsize-006`
  (`apps/structure/ohl-structure-tests/benchmarks/outline-members.toml`,
  run by the integration test `member_sizing.rs`): a plane frame of four
  members without sections, groups or classes. **The first choice by
  hand** — the legs' slenderness would take the L70×7, half of its A·f_y
  (167.7 kN) is below the leg's 175 kN, so the L80×8; the horizontal and
  the diagonal by their slenderness (137 and 146 at most 150). **The
  final choice by brute force** over every combination of the library's
  six angles for the three proposed groups (216 full runs, the bundled
  ASCE 10-97 plugin, its limits and the joint fit): the lightest passing
  one, the same sections. Applied, the structure is level 3.
- The validation case `structsize-008`
  (`apps/structure/ohl-structure-tests/benchmarks/take-back-and-splices.toml`,
  run by `take_back.rs`): a two-panel outline whose legs run 3 m in line
  from the feet, 110 kN in the lower and 30 kN in the upper legs (the
  core's simple check, by hand). Without a longest piece one leg group,
  the L70×7; with 2 m each run is spliced at its middle joints — two leg
  groups, the lower the L70×7 (Euler 163 kN; the L60×6's 87 kN too
  little), the upper the L50×5 (41.6 kN; the L45×4's 24.9 kN too little).
- Unit tests (`ohl-structure-link` `outline_members_tests`, the core's
  simple check, each value by hand): the roles from the class, the
  generator and the shape (a leg only from a foot, on in line); the
  groups by role, pieces in line and mirror images, only for members
  without one; the first choice by slenderness, by the forces and where
  no section reaches the starting values; Apply of the ticked groups
  only (section, group, class — the level 3 after it, level 2 with a
  part); a group no section passes for left an outline member; a section
  given by hand kept unless asked; members of a group with a section
  taking it; no groups proposed; a family per role; the refusals in
  words; the legs spliced by a longest piece (none, 3 m and 12 m: one
  group; 2 m: two; 1 m: every leg member too long on its own, said).
- Integration tests (`outline_forms.rs`, an invented two-panel square
  tower, the bundled ASCE 10-97 plugin): joints and members written inline
  give the same proposal as tables; one extension's 16 members created
  with the body's 32, every member of the applied file passing as written
  and on the extension, each group of the file one section, the body no
  lighter than created as written alone; two extensions with the same
  member ids and one with a longer leg only, every member created and
  passing on every form; an extension's members created on a body given
  by hand; a group no section passes for, on the body and on an
  extension's piece alone: the others created, that one named with the
  reason and listed above the target, the applied file level 2.
- OHL-Structure's window (`create_ui_tests`): the run on the invented
  outline tower, the proposal (one group of legs, four of diagonals, four
  of horizontals), Apply as one undo step making it level 3, Escape,
  nothing to create said.

## Later stages (ROADMAP O49)

The joint layout's "bigger member" option calling the sizer (built
2026-12-09, off by default); sizing with the joint layout in the loop;
then one run from an outline (level 2) to the members (level 3) and the
joints laid out and checked (level 4), once the load cases are complete
(planned, with open questions, in the roadmap). The longest piece and the
steel per class as values of the detailing practice are built
(2026-12-09); a "splice here" mark on a joint, a gauge per leg width and
a geometric rule proposing the redundants: later items in the roadmap.
