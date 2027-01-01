# Structures in the wire solve (calculation level)

*Built, in active development (not approved yet).* **Project › Criteria ›
Calculation options… › Structures in the wire solve** in OHL-Design. How
the structures hold the wires in the checks that take the line's
**calculation level**. The method, its sources and what it leaves out:
[theory › Structure flexibility in the line solve](../theory/structure-flexibility.md).

*Calculation level* is how the line and its structures are computed
together. It is not the *detail level* of a structure (how much its file
describes: stick figure, outline, full design, joint details).

## The three choices

| Choice | Level | What it does |
|---|---|---|
| **Rigid** (default) | 2 | Every structure point holds its wires where it is drawn: the structures do not move, whatever the wires pull. |
| **Linear stiffness** | 3 | Each structure that has a computable model (a full design, a separate `.ohlfe` model, or a pole with an elasticity) answers the wires' forces with a deflection: a linear stiffness at its attachment points, condensed once from its model at the stringing state, with its own wind and ice of the case in its deflection. Each case is solved again until the wires and the structures agree (two to five line solves per case). |
| **Full structures** | 4 | Level 3 first; then, from its solution, each such structure is solved in full in every pass — its own P-Delta, its tension-only members and guys going slack or taut with the load, its own wind and ice — the structures side by side, until the wires and the structures agree (on the example line at most one line solve more than level 3). A structure whose full solve fails in a case (unstable under the loads with the line) is taken linear there and reported **failing** in that case. The member and code checks are made once, on the converged forces. |

The choice is one change of the line's settings (one command, undone as
one); every result made before it is *out of date* (its banner names the
line). It is written in the line file only when not rigid (line file
version 21, `solver.structures`).

![The same two spans three times. Rigid: the towers stand straight. Linear stiffness: the middle tower's top has moved to the left, the span on that side hangs lower and the other is pulled up; the shape at Rigid dashed. Full structures: the same with the tower's own members, one of them slack](../images/settings/structures-in-the-solve.svg)

*The three choices on the same two spans, the moves drawn much larger than
they are.*

## Its time and its effect, beside each choice

Beside each choice the window says what it costs and changes **on this
computer** (kept with the application, for every project):

- **Rigid**: the last rigid run here — what ran, how long, on how many
  structures and sections.
- **Linear stiffness**: the last level-3 run here — what ran, its time,
  the structures' setup time, how many times its rigid solves it took,
  and the effect it measured: the largest change against rigid (a span's
  tension, a string's swing or load, a structure's load) and the largest
  move of a point. Not run here yet: an estimate from the last rigid run
  (about four line solves per case instead of one, plus one condensation
  per structure first).
- **Full structures**: the last level-4 run here — the same, with the
  largest difference from level 3 (a point's move, a point's force) and
  the structures that failed at level 4 in a case. Not run here yet: an
  estimate from the last level-3 run (about 1.5 times its time on the
  example line, some two to three times with towers of thousands of
  members: level 3's line solves, then one to four more, each with a full
  solve of every flexible structure, side by side — some tenths of a
  second each for such a tower), else from the last rigid run.

The **(?)** beside the title lists the structures that stay rigid at
levels 3 and 4 and why (no structure type, a type not in the library, a type
with neither a structure model nor a pole), read from the files; after a
level-3 run, also the ones that run took rigid (a model that did not
solve at the stringing state, an attachment point in a direction no
member holds…).

## Which checks take it

| Check | At levels 3 and 4 |
|---|---|
| [Wire tensions](wire-tensions.md) | both solves of every case; each span's tension the larger of the two |
| String checks | both solves; each string's swing and load the row of the larger usage; the swing measured from the moved top |
| [Structure loads](structure-loads-window.md) | each load the larger of the two per component; the usage the worse of the two checks; at level 4 a structure that failed there in a case is failing in it |
| The loads sent to [OHL-Structure](structure-app.md) | each case twice, from the rigid and from the level-3 (or level-4) solve, each saying its level |
| Clearances (vertical, radial, wire clearances, vegetation, safety volumes, LiDAR) | not yet: rigid, said once in their notes with the level the line asks for; with a [reference state](#the-reference-state-of-the-structures) in use: the structures as deflected in its case |
| Internal clearances | rigid until the structure body is drawn deflected (a moved conductor against an undeflected body would not be consistent), said |
| Galloping, ice shedding, lightning, distance between conductors, right of way | rigid, said, each with what it can make unsafe ([by check](../theory/clearances.md#the-structures-rigid-by-check)) |
| The electric and the magnetic field, the surface gradient | rigid, said (since 2026-12-25) |
| Views, tables, sagging tables, stringing charts, drawings | rigid (the sagging tables by definition: the structures as drawn are the structures as strung) |

**Never less safe than rigid** (decided 2026-11-15): every check that
takes the level checks the rigid solve and the level-3 (or level-4) solve
of each case and keeps the worse. Choosing level 3 or 4 can only find
more, never less, than rigid; the change against rigid is said.

## What the results say

The notes of every result solved at level 3 or 4 begin with:

- the level and how the structures are taken (linear stiffness at their
  attachment points, linearised at the stringing state, their own wind
  and ice in their deflection);
- the reference: the structures as drawn are the structures as strung
  (displacements from the stringing state);
- the rule of the worse of rigid and level 3;
- how many structures are flexible and which are taken rigid, with why;
  the sections solved by the ruling span (rigid, their forces still
  loading the structures);
- the setup's time, the cases solved, their passes and time, the largest
  move of a point;
- the largest change against rigid of the check's value;
- a case whose loop did not converge, checked on the rigid solve only;
- a section that solved rigid but not with its points moved, and the step
  taken by half again there (at most three times; the same result,
  reached in shorter steps) — a case fails on that section only when the
  halvings are spent (*section … did not solve with its points moved in
  pass …*), then it is checked on the rigid solve only;
- what is **NOT ON THE SAFE SIDE** where the level-3 solve governs: the
  deflection already present at stringing is left out, the models'
  foundations are rigid, the linearisation is stiffer than the case's
  state where members would go slack — the points move less than the
  real structures, so a clearance can be smaller than shown (level 4
  follows slack members; keep a margin for the rest, not modelled yet).

At level 4 they also say: the structures solved in full from level 3's
solution; the line solves at each level and the full solves; the largest
difference from level 3 (*level 4 against level 3: the points' moves
differ by up to … mm (T…), their forces by up to … %*); each structure
that failed at level 4 in a case, with why (*taken linear (level 3)
there; its usage in this case reported failing*); the structures without
a full model (taken linear in every case); a case whose Newton step had
to give way to staggered passes; and **NOT ON THE SAFE SIDE**: P-Delta on
the drawn geometry (no large displacements: a very flexible structure's
large rotations are not followed), rigid foundations, the stringing
state's deflection left out — the points may move less than the real
structures, so a clearance can be smaller than shown (not modelled yet:
keep a margin).

A rule that solves the wires by another method than the line (a rule's
ruling span on sections of finite elements, or the other way round) is
solved rigid, said: the structures' stiffness is set up for the line's
own methods.

## The Structure loads window's switch

The Structure loads window's **Structures flexible (level 3)** — **(level
4)** when the line's choice is full structures — follows the line's
choice; ticked or unticked there it sets that window's runs only (and the
loads sent to OHL-Structure while it is so), kept with the project's
setup, and its hover says the line's choice. Ticked back to the line's
choice, it follows the line again.

At level 4 the window's load cases run **one after the other**, each
case's structures side by side over the cores; the bar says the case,
the pass and the level of its answers, the structure being solved and
the last mismatch (*Solving the line: case 3 of 12 (pass 4 at level 4,
structure 17 of 71, mismatch 0.8 mm)*). **Stop** stops it between
structures.

## The reference state of the structures

*Built, in active development.* **Request (2026-11-16):** *"Would it be
possible to define a weather case at which the structure is drawn in OHL
design where it would solve at level 4 and then keep it for later for
example level 2 solves. This could be useful to make the model match the
lidar scans."* The reference state is solved at **level 3**, or at
**level 4 when the line's choice is Full structures** (above): choose
*Full structures* there first, then **Solve and keep**. A state solved
at the other level is out of date (said) until solved again.

**Where:** Project › Criteria › Calculation options, under *Structures in the
wire solve*: **Reference case** (a weather case of the project, or none),
**Solve and keep**, **Remove**. Typical: the survey day's temperature and
wind.

1. Choose the case, then **Solve and keep**. The structures are solved
   in that case at level 3 (each structure with a model a linear
   stiffness at its attachment points, condensed at the stringing state,
   its own wind and ice of the case in its deflection; at level 4 from
   there each structure solved in full), on its own
   thread — a spinner and **Stop** while it runs. Then the state is kept
   with the line: one step, undone as one (Edit › Undo).
2. While the state is **current**, every rigid (level 2) solve — the
   views, the tables, the clearances, the LiDAR
   comparison — takes each attachment point of a flexible structure
   moved by its displacement in the reference case. As fast as before:
   the same solve, the points moved.
3. The 3D view draws those structures **deflected** as in the reference
   case (at true scale: millimetres to centimetres for lattice towers,
   decimetres for poles), and says so at its bottom left: *Structures
   drawn as deflected in case "…" (calculation level 3)*. The sheets
   draw the same bodies.
4. **Remove** sets none again (one step): the structures as drawn, as
   before, bit for bit.

The window shows the state in use (its case, how many points moved, the
largest move and where, the structures kept as drawn) and its time: once
per solve — on the example line about 0.6 s (setup 0.1 s, the case's
coupled solve 0.5 s in three passes, the deflected bodies 15 ms, an
unoptimised build); on a real line of 78 structures about 12 s (the
structure models read and their member-check plugins prepared 8 s, the
condensations 1.3 s, the case 0.6 s, the bodies 1 s; 19–21 s before
2026-11-29, when the bodies read the models a second time); every later
rigid solve as fast as before.

**No weather case is solved at the click.** Keeping a state, removing
it, or undoing or redoing either changes every wire solution, so none
is solved then: every weather case is solved again **when it is
needed** — the cases the views draw in the background (the status bar
says *solving …*, the 3D view *Being solved: weather case "…" — the
wires drawn once solved*; the window never waits on them), any other case when it
is shown, picked, or asked for by a check, a table or a report. The
cases not needed stay unsolved (a table says *Not solved in N weather
cases*, with **Solve all**); none is shown or used from before the
change. With many weather cases this is what makes Solve and keep
cost only its own case: on a real line of 554 sections and 187 weather
cases, every case solved again took about 1.5 s each (286 s in all),
which the program did before in the background right after the click.
(After an ordinary edit the cases shown are solved again at once and the
four shown last before them in the background, 2 s after the last edit;
every other case when it is needed:
[Weather cases are solved when needed](desktop-app.md#menus-quick-bar-and-pages).)

**Out of date.** The state keeps a fingerprint of what it was solved
from: the line (its structures, sections, jumpers, settings), the wires'
library entries, the structure types with their models and poles and the
cross-sections, and the case's weather; where a wire is solved or strung
after creep or load, also the weather of the creep and load cases. Any edit
of one of them — a
structure moved or turned, a wire changed, a model edited, the case's
wind changed, another reference case chosen — makes it **out of date**:
it is then **not used** (the structures as drawn, bit for bit), the 3D
view and every result say *Reference case "…" out of date (… changed
since it was solved): structures as drawn*, and **Solve and keep** solves
it again. While a structure is dragged it is out of date too. A project
opened, or a line read on the command line, checks it before anything is
solved; one that cannot be checked (the weather cases not given) is not
used, said. Every edit checks it again; the structure types' part of the
fingerprint (their model files and poles, the cross-sections) is read
once per reading of the libraries and kept until a library is read again
or saved, or one of those files has another modified time or length on
the disk (decided 2026-11-29: on a real line of 78 structures the check
of every edit took 0.65 s on the window's thread, nearly all of it
reading the models again). A model file changed outside the program — a
structure saved in OHL-Structure, say — is noticed at the next edit, as
before.

A line with a wire after creep or load asks once to be solved again after the
change of 2026-12-23: a state kept before does not say which weather those
cases had.

**What the results say:** *structures as deflected in case "…"
(calculation level 3): each flexible structure's attachment points moved
as solved there; every other case keeps that lean, not its own — NOT ON
THE SAFE SIDE where a case leans the structures further*, with the
structures kept as drawn (no computable model) listed. A case other than
the reference one keeps **the reference case's lean**, not its own: a
case with more ice or more wind than the reference would lean the
structures further than drawn (theory: [the reference
state](../theory/structure-flexibility.md#the-reference-state-of-the-structures)).
Check those at level 3, where each case finds its own deflection.

**Not taken by:**

| Where | Why |
|---|---|
| Level 3 (and 4) | each case finds its own deflection from the structures as strung; the reference state is the level-3 solve of its own case (said: "the line's reference case not used at calculation level 3") |
| [Structure loads](structure-loads-window.md) and the loads sent to OHL-Structure | kept as drawn, rigid: on the safe side (loads never below rigid, decided 2026-11-15), said |
| Internal clearances | the structure body is not deflected in the check: the structures and their strings as drawn, said |
| The As-built wires window unticked | its **Structures** switch (below) |
| Sections solved by the ruling span | their points are not moved |

### Each section's own case

*Built, in active development (not approved yet).* **Decision
(2026-11-29):** "also for the saved case displayed with the towers, i
would like to be able to choose the line's own as the first choice so
that if we implemented a thermal caluclation with weather data
corresponding to the survey data, we can show it". A survey is flown
over hours or days: each section had its own weather and conductor
temperature when its points were taken. The first choice of the
*Reference case* list is therefore **Each section's own case (Sections
table)**, then *— none —*, then the weather cases as before.

**Decision (2026-12-06):** "Ok with recommendations, go ahead but i
would rather not have the 117 cases just for 1 scan" — the sections'
conditions are set in the Sections table itself, saved with the line, and
drawn by one case solved once. **Decision (2026-12-06):** "i would like to
have the solve and keep based on this" — Solve and keep keeps that case's
solve.

1. Give every section its **own conditions** in the Sections table
   (saved with the line, one undoable step each change):
   - *display cases*: weather cases by name, separated by `;` — the first
     one gives the section's conditions (e.g. the weather at the time its
     part of the survey was flown); the others are drawn beside it;
   - *display °C*: the conductor's temperature for display (e.g. from a
     thermal calculation of the conductor at its scan time) — it replaces
     the temperature of the first display case; a section with a display
     temperature but no display case takes **still air without ice**
     (standard air) at that temperature. No weather case is made for it.

   A section with neither is drawn in the line's case (the first case
   shown for the whole line) and listed — in the window, the results and
   View › Display weather cases; a display case that is not a weather
   case is listed and nothing is put in its place. The window says how
   many sections have their own conditions and how many different cases
   they are.

   Still air without ice is the state a scan is flown in: this is a
   display and scan comparison state, not a design check — no load case
   or clearance check takes it, so whether it is on the safe side does
   not arise.
2. **Solve and keep** solves the whole line once, coupled as for one
   case, with every section's wires in its own case. A structure between
   sections in different cases takes **its own wind and ice of the one of
   their cases that deflects it most** (the largest move of a point under
   the structure's own wind and ice, at the stringing state's stiffness;
   equal: the first section's case in the line's order) — one whole case,
   so that level 4 takes it too; the results list each such structure
   with the case taken and its deflection. Sections solved together (a
   shared assembly or a spacer) take their first section's case, a jumper
   solved with its own pull (the jumper pull option, the taps' full loop,
   a taut jumper) its first end's section's case, said in the results;
   the jumpers' estimated loads on each clamp are in that clamp's
   section's case.
3. The views, the results and the 3D view name it *each section's own
   case (N different cases)*, e.g. *Structures drawn as deflected in each
   section's own case (3 different cases) (calculation level 3)*.
4. **Out of date** as for one case, and besides when a section's display
   case changes (*the display case of section(s) S2 now "glaze ice",
   solved in "everyday"*), a section has none any more, or one of the
   cases' weather changes (*the weather of case "everyday" changed since
   it was solved*). Changing the display cases checks it at once (at most
   as an edit's check: about 50 ms on a line of 554 sections); when it goes out of date, or is current again, every
   weather case is solved again when it is needed, as after Solve and
   keep.
5. The display cases and display temperatures are saved with the line
   (line file version 26). A project of before 2026-12-06 kept them only
   in this state: when it opens they are written into the sections once
   (one undoable step, said), so nothing set is lost.
6. The **As-built wires** window, ticked, then compares each span with
   the model in **its own section's case** (the case it was solved in),
   not in still air at the model temperature (said in its results; the
   model temperature is not used then).
7. **The same solve as the case "Each section's own case (Sections
   table)"** (View › Display weather cases, below): the state kept and the
   case drawn come from one set of conditions and one solve. When that
   case is solved and current, Solve and keep keeps it at once, without
   solving again; a Solve and keep draws the case from its solve.

**Time:** as for one case, with one more substitution per different case
for the structures' own wind and ice: on the example line with its three
sections in three cases the coupled solve 18 ms against 5 ms in one case
(the structures set up as for one case); on a real line of 78
structures and 554 sections in 10 cases 11.5 s against 11.8 s in one
case (measured 2026-11-29). The check of every edit is as for one case
(about 47 ms on that line against 46 ms). The line file is
written as version 24 only by a line with this choice (data model:
`reference.each_section`).

**How towers are built** (decided 2026-11-16: *"the tower should not be
initially built from a scan but from plans then adjusted based on the
movement of the feet and the lean of the weather case"*):

1. **From the design plans**: place each structure where the plans place
   it, with its type (its model) as designed — not at positions taken
   from a scan.
2. **Moved by the measured movements of its feet**: a settled foundation,
   a leg pushed out, a pole's tilted base ([Foot movements](#foot-movements)
   below).
3. **Leaning as in the reference case**: its deflection in the survey
   day's weather (above).

The window says so under *Reference state of the structures*. Points
placed from a scan already contain the lean: with a reference case it
would be counted twice.

### The case "Each section's own case (Sections table)"

*Built, in active development (not approved yet; decided 2026-12-06).*
View › Display weather cases › **Each section's own case (Sections
table)** draws every section with conditions of its own from **one
solve**: the whole line solved once with each section in its own
conditions (as above), the structures at the line's calculation level —
3, or 4 when *Full structures* is chosen (a rigid line is solved at level
3, as the reference state, which is never rigid) — by the coupled solve of
the reference state of the same name. So a structure between a section at
26 °C and one at 33 °C deflects under both, and the drawing of each
section is the one solve's. No display case is asked as a whole-line solve
for it; a section's further display cases are drawn beside it as cases of
their own. Sections without conditions of their own are drawn in the cases
ticked for the whole line. A display temperature alone is enough: a
section with a display temperature and no display case (as an import of a
scanned line writes them) is in still air without ice at that
temperature. On routes with [parameters of their own](route-parameters.md)
each section and each jumper is drawn under those of its route (the jumpers
since 2026-12-28).

- **When it is solved**: in the background once shown (chosen and
  **Apply**). On a long line this takes a while (about a minute on a
  line of 589 sections, below). **Meanwhile** its sections stay drawn in
  the cases shown for the whole line before Apply (those ticked, else the
  first case), and the progress shows in two places: the **status bar**
  (*solving "Each section's own case (Sections table)" 12 s (its sections
  drawn in "everyday" until each section's own case is solved)…*, with
  the weather cases being solved) and the **3D view**, bottom left
  (*Being solved: … "Each section's own case (Sections table)" (12 s; its
  sections drawn in "everyday" until …)*). When it arrives the status bar
  says *Solved "Each section's own case (Sections table)" in 58.1 s, 580
  of 589 sections; 9 not solved, drawn dashed red* (why: the span's
  Properties), and its sections are drawn from it. It is kept until a
  section's display setting, the line, its wires, its structures or a
  case's weather changes (the reference fingerprint), then solved again
  when shown — meanwhile the sections are drawn dashed red as solved
  before. Not solved: the status bar, the 3D view and the window say why
  (*not solved: …*), its sections still drawn in the cases shown for the
  whole line when it was never solved.
- **What the window says** under the choice, in grey: *not shown yet:
  Apply shows it…* (chosen, not applied), *being solved… 12 s*, *not
  solved: …* with why, *solved in 1.2 s; 3 different case(s) over 9
  sections* (with the sections not solved, drawn dashed red), or *solved
  before, out of date: solved again*.
- **Its time**: one structures' setup and one coupled solve, whatever the
  number of different conditions — on the example line about 0.6 s, as
  long as one weather case; on a real line of 85 structures and 589
  sections in 117 conditions about 72 s at level 4 (setup 13 s, the
  coupled solve 58 s; measured: [performance](../development/performance.md#each-sections-own-case-one-solve)).
  The window's (?) says what it does, its time and when it is solved.
- **Where it is drawn**: the 3D view, the plan and the profile draw its
  sections from it; the lines on the ground beside the line are measured
  from it as drawn. The jumpers are drawn in the cases shown for the whole
  line, as in every per-section view. The case is not solved for the
  branches shown beside the line: their sections with conditions of their
  own are drawn in the cases shown for the whole line, in 3D and in plan
  (since 2027-01-01; before, their wires were missing). Those wires are not
  comparable with the line worked on, and the 3D view says so at the bottom
  left.

## Foot movements

*Built, in active development.* The measured movements of a placed
structure's feet from the design, with their source and date.

**Where:** the structure's window (double-click it, or Edit on it) ›
**Foot movements (measured)**: the source (who measured, how) and the
date, then a row per foot — the foot (a support joint of its type's
model, chosen from the list; **all** for every foot alike: the structure
moved as one body; **base** for a pole), its movement across (to the
right of the line), ahead and up (mm), and its tilt to the right and
ahead (degrees). **Apply** keeps them with the structure: one step,
undone as one (Edit › Undo). On the command line: `ohl structures feet
LINE.ohl.json --structure T12 --foot "L0B:0,0,-12" --foot
"L0C:0,0,-4:0.05,0" --source "survey" --date 2026-05-12 --out
OUT.ohl.json` (mm, degrees; without `--foot` it lists them, `--clear`
takes them away). Kept in the line file (version 23).

**What they do:**

| Where | What |
|---|---|
| Every rigid (level 2) solve — the views, the tables, the clearances, the LiDAR comparison | without a reference state in use (none set, not solved yet, out of date or not checked): each structure's attachment points moved by its foot movements alone — the structure solved on its moved feet **without loads**, automatically, said in every result (*structures moved by their measured foot movements alone*); with a current reference state: by that state, which includes them |
| The reference state | solved on the moved feet: its points moved by the feet and by the case's deflection; the feet are part of what it was solved from — changed, it is out of date (*the foot movements changed since it was solved*) |
| Calculation level 3 | each structure's points moved by its feet in every case, on top of its own deflection |
| The 3D view | the structures drawn on their moved feet (at true scale: millimetres), said at its bottom left |
| The structure checks (Structure loads window's usage, OHL-Structure) | each case solved with and without the foot movements, **each member's larger usage** kept, and each joint check's (below) |
| OHL-Structure | the line-values file carries them (version 11): the Loads tab lists them, the results solve the placed structure on its moved feet |

**Strain.** A structure standing on more feet than it needs — a lattice
tower on four, a portal — is strained when one foot moves apart from the
others (a differential settlement): its members take forces without any
load. A pole, on one base, only leans (and its weight and loads lean
with it: P-Delta). The structure checks keep per member the larger usage
of with and without the movements, and so do the checks of the plates,
bolts and welds in OHL-Structure (since 2026-12-24; before, these took the
solve with the movements alone, and a joint the settlement relieves was
shown better than it is): the settlement's forces are counted
where they load a member and never taken to relieve one (on the safe
side, [theory](../theory/structure-flexibility.md#foot-movements)).

**Said, NOT ON THE SAFE SIDE where it applies:** a foot that is not a
support joint of the model (its movements are not taken, said with the
structure), single feet on a structure without a model (only **all**
can be taken there), a movement in a direction the support does not hold
(left out: the structure follows freely there), a tilt at a pinned foot
(it turns freely) — each leaves out a lean or a settlement's forces, so a
clearance or a usage can be worse than shown; give the movement at a
support joint to take it. The structure loads (the wires' forces) stay as drawn,
rigid (on the safe side, decided 2026-11-16).

## On the command line

`--structure-reference use|ignore` (every command reading a line, and
`ohl line`): `use` (default) checks the line's reference state against
the libraries and the run's weather cases and, current, takes it;
`ignore` the structures as drawn. Either way the run says which.
The reference case's wind is taken as OHL-Design shows it — a case
without its own direction **from the right** — so a state saved by one
program is current in the other; the command line's other checks keep
the weather file's side. A line with foot movements and no reference
state in use takes them alone (said), as in OHL-Design; `ignore` sets
them aside too. `ohl structures feet` lists, sets or clears a structure's
foot movements ([above](#foot-movements)).
`ohl line … --weather W --solve-reference "CASE"` solves one for the run
(each structure's largest move, the times printed) and `--save-reference
FILE` writes the line with it to a new line file (the input is not
changed). `--solve-reference "each section's own case"` solves the
reference of each section's own case from the conditions in the line's
Sections table (a section with neither a display case nor a display
temperature refused, listed: the command line has no case shown), and
on a project `--keep-reference USER` keeps the state in it — one logged,
undoable step as USER, as Solve and keep in OHL-Design (e.g. `ohl line
P.ohl --weather W.ohlwc --calculation-level 4 --solve-reference "each
section's own case" --keep-reference me`).

`--structures-as rigid|linear|full` overrides the line's choice for one
run on `ohl line` (the weather cases solved again at level 3 or 4 and
printed after the rigid tables — at level 4 also each case's line solves
at each level, the full solves, the difference from level 3 and any
structure that failed there; with `--load-cases` the structure loads and
usage), `ohl tensions`, `ohl strings` and the other commands reading a
line (those that do not take the level say so and stay rigid). `ohl line
--calculation-level 2|3|4` is the same by the level's number; with
`--solve-reference` the reference state is solved at the level chosen
(3, or 4 for full). `ohl structures …` solves no line (its loads come
from `ohl line --loads-csv`, which takes the level).
