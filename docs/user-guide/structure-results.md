# Results (OHL-Structure)

The **Results** menu of OHL-Structure: the cases of the [load
table](structure-loads.md#load-table) solved by the finite-element model
and the pole check, the usage of every member, joint and pole, and the
structure report. Built, in active development (not approved yet);
*pre-alpha software: results must be verified by a qualified engineer.*

How it is computed: [The finite-element model](../theory/structures-fe.md)
(its elements, P-Delta, the member usage, the pole check), [the member
wind](../theory/structure-wind.md), [joint plates](../theory/joint-plates.md)
and [joint bolt groups](../theory/joint-groups.md); the model's file and
options: [Structure analysis](structure-analysis.md).

## FE results

![FE results of the example tower started for a placed structure: the case and extension chosen, Run, Report, the calculation options, how many notes are not checked and not on the safe side and their closed headings, what the run does not cover folded to one line, the usage per check with its state and governing case, and the case shown with its summary, reactions and members](../images/structure-app/structure-fe-results.png)

At level 3 (every member with a cross-section and a joint with a `support`,
or a `model = "….ohlfe"`, or a pole the pole check can read) **▶ Run**
solves the cases of the load table with the finite-element model (and
the [pole check](#pole-check)): the case chosen, or every case. Rows
without a value are left out (and said); the case's strength factor and
self-weight factor come from its recipe (1 for `model` and typed cases).
The run goes on in the background: the window stays usable, **Cancel**
stops it, and each case has at most 30 s and 200 iterations — a case
that does not solve says why (a mechanism, unstable under compression,
or the limit reached with the forces still out of balance). Below
level 3 the panel says what is missing.

### The panel, control by control

| Control | Unit, default, range | What it does, what changes in the results |
|---|---|---|
| **Case:** | every case (default) or one case of the load table | the cases a run solves |
| **Extension:** | as written (default) or an extension of Body › Extensions | the structure solved standing on it ([below](#on-an-extension)); choosing another solves again |
| **▶ Run** | — | solves (greyed: no case, or a run going on); its hover gives the time and iteration limits |
| **Cancel**, *solving… s* | — | stops the run; the time so far |
| *solved in … ms* | — | the run's time (measured) |
| **Report…** | — | the [structure report](#structure-report) of these results (greyed until the cases of the file and table as they are have run) |
| **Joint details in the calculation** | off (default); at level 4 | ticked: every member's check takes its ends' joint details (bolts, holes, leg bolted, eccentric and restrained from the connections table), a shift a rigid end offset in the model; unticked or below level 4 the members are checked in the simple form, said ([Eccentric member ends](../theory/structures-fe.md#eccentric-member-ends-rigid-end-offsets), [Joint details](structure-joints.md#complete-partly-assumed-and-what-the-check-takes)) |
| **Estimated eccentricities** | off (default); at level 3 | ticked: each bolted end's offset estimated from its cross-section and taken as a rigid end offset, each case solved with and without them, each member's larger usage kept; after a run, how many ends, the upper bound and the time ([Estimated eccentricities](../theory/estimated-eccentricities.md)) |
| **End releases from the bolts** | off (default); this session only | the joints' rotational stiffness from their bolts; each case also solved without, each member's larger usage kept ([End releases and bolt slip](../theory/structures-fe.md#end-releases-and-bolt-slip-from-the-joints-bolts-options)) |
| **Bolt slip** | off (default); this session only | the bolts' slip in their holes; as above. Either tick changed after a run: its results are out of date until you run again (since 2026-12-24) |
| **Shown:** | the case of the results shown | the case whose summary, reactions, members and drawing are shown |
| **Deformed ×** | on; a factor set from the largest displacement when a run ends | the displacements drawn this many times larger in the 3D view; nothing in the results changes |
| **Reactions** | on | the reactions drawn as the loads on the foundations (arrows into the ground, the largest 4 m) |
| a case's line in the usage list (click) | — | that case shown (the same as **Shown:**) |
| **Choose the members…** | shown when a member is over 100 % | opens [Choose the members](member-sizing.md): the lightest cross-section per group that passes; nothing is written before Apply |
| **▾ Reactions (n)**, **▾ Members (n), most used first** | open | the case's tables (below); fold them to see the summary only |
| **Make it a frame joint** | (beside a moment left out) | the members meeting that joint made frames (one undo step; [below](#offset-moments)) |

### What it shows

**Not covered by this run (n)** (2026-12-21), under *Solved …*: folded to
one line, a click opens it. What a full design needs and these results do
not say, whatever their colour — only what applies to the structure:

- the foundation, base plate, anchor bolts and embedment; for a pole its
  arms (sticks, neither designed nor checked) and their fixing, a steel
  tube's slip and flange joints, holes and door openings, its vibration, a
  wood pole's notches and decay, a concrete pole's cracking;
- the joints' bolts, plates and welds where no joint has details; a guy's
  anchors; a person climbing where no climbing load is given; crooked
  members, a structure or a pole out of plumb; the deflection, of which no limit is checked;
- the extensions not solved, by name;
- [equipment](structure-loads.md#equipment-fixed-to-the-structure) and its
  fixing: it is a load on the structure only;
- the usual kinds of load case the run has none of (a broken conductor or
  a one-sided pull, erection, maintenance) — found by the case's name, its
  description or a one-sided load, **named as missing, never added**.

It is the same list at the top of the report (`ohl_structure_link::not_covered`).
What makes a usage too low is not here but marked on the result itself.

**A structure with equipment** (2026-12-27) is solved twice in every case, with
it and without it; a row shows the larger usage, and *(without its equipment)*
in what governs where the piece relieves the member. A pole is checked in every
way its equipment's weight, ice and wind can act.

**n not checked, m not on the safe side, whatever the usages say** (2026-12-28), in red under *Solved …*: how
many different notes of the run and of all its cases say so. No line: there are none. The usages per check below
can be green all the same, since a note of the whole run is of no single check.

**The run's notes** stand under it as headings with their numbers, the worst first (since 2026-12-29; built, in
active development, not approved yet): **Errors**, **Limits exceeded**, **Not checked**, **Not on the safe side**
in red, **Warnings** in orange, **Notes**. A click on a heading opens it to a short line per note, a click on the
line to the whole text under it ([how](desktop-app.md#the-notes-of-a-result)). There stands what holds for every
case (the form the member ends were taken in, the bolt grades, the self-weight counted, the foot movements, …; by
ASCE 10-97 also how many members have bolts without an ultimate strength, NOT ON THE SAFE SIDE, with the first
names and what to give, since 2026-12-26), what concerns one case by name — e.g. an ice density below 100 kg/m³
(*case "…", ice 1: NOT ON THE SAFE SIDE: ice density 1 kg/m³, …*; [A low ice
density](structure-loads.md#a-low-ice-density)) — and every red note of the cases. The case picked below has a box
of its own, with all its notes.

![The same results with the notes opened: Not checked (3) with one short line for the same note of three load cases, the first one named, Not on the safe side (1) with one, above the table of the checks](../images/structure-app/structure-fe-results-notes.png)

**Usage per check.** Over the cases the panel lists each check —
*members (FE)*, *joints (plates, bolts)* and *pole* — with its **usage**
(the largest), the **governing case** and **what governs** (the cause in
words since 2026-12-21; since 2026-12-29 one short line, and a click on it opens the check's own
words with every number); cases that
did not solve are listed under it. Under the joints, a row **at ends left
for a hand detail** counts apart the joint checks' rows at member ends
the joint layout left as they were (their largest usage, its case, the
rows and joints, those failing; question 72, 2026-12-09); their results
stay in the joints' usage above it. Each case's line shows its usage over
its checks.

**Green only where every part passes** (2026-12-21). The usage of a check,
a case or a joint is its most used part's; its **colour counts every
part** of it, in the list of cases, the table of checks, the joints' marks
in the view and Joint details:

| Colour | State | Why |
|---|---|---|
| red | fails | a part over 100 %, a member that breaks a **limit of the code** whatever its force (usage ∞, *limit exceeded: KL/r 210 above 200 (bracing, ASCE 10-97 3.4)*: a shorter buckling length or a bigger section), a case that did not solve, a joint that does not fit |
| violet | NOT ON THE SAFE SIDE | nothing over, but a member, a plate or the pole is marked so (part of its check is not done), or a note of the case is (a load left out, …): the usage can be too low |
| grey | not all checked | nothing over or marked, but a part has no usage (no capacity known), a load has no value or reaches nothing (a note *NOT ALL CHECKED*: a row without a value, a wind whose pressure the line does not give, a load at a point the pole does not have), the plates' check did not run, or the result is **older than the file or the load table** |
| orange, green | passes | every part checked, none over 100 % (orange from 90 %) |

A member the file says is there for the model only (`check = false`) is no
part of the count.

Under a check that is not green, a line in red says how many parts are marked
and the first reason in short; a click opens every reason whole, equal ones
once with their count and the first parts named (since 2026-12-29; before, one
long line that ran out of the window). Before 2026-12-21 the
colour was the most used part's alone: a case with a pole or hundreds of
members marked *not on the safe side* could be green.

For the case shown:

| Row or column | Unit | What it is |
|---|---|---|
| **governing** | % | the most used member, its usage and, in short, what governs; a click opens the check's own words (`member m2 — 51 % (compression 9.4 kN of 18.3 kN (KL/r 130) …)`) |
| **joints that do not fit** | count | *as given* (red) and *as assumed — not detailed* (orange): failing, without a usage ([A joint that does not fit](../theory/joint-groups.md#a-joint-that-does-not-fit)) |
| **rows at ends left for a hand detail** | count | the joint checks' rows at member ends the joint layout left as they were (read in their default drawing), in blue: the rows, their joints, those failing, the largest usage; counted apart, their results kept ([A row at an end left for a hand detail](../theory/joint-groups.md#a-row-at-an-end-left-for-a-hand-detail-question-72)) |
| **largest displacement** | mm | and its joint |
| **Σ loads (x; y; z up)** | kN | the table's loads and the self-weight, structure axes |
| **Σ reactions** | kN | their sum |
| **equilibrium** | N | the out-of-balance |
| **solver** | — | P-Delta or first order, its iterations and residual ([Second order](../theory/structures-fe.md#second-order-p-delta)) |
| **Reactions** › **joint**, **Fx**, **Fy**, **Fz [kN]**, **M [kN·m]** | kN, kN·m | per support |
| **Members** › **member** | — | its id (*(eccentric)*: an end offset, its value on hover) |
| **Members** › **axial [kN]** | kN | tension positive; *slack* a tension-only member without force, *bowed* one carrying its own buckling load ([Tension-only members](structure-analysis.md#tension-only-members)) |
| **Members** › **usage [%]** | % | the largest ratio of force to capacity × the case's strength factor ([Member usage](../theory/structures-fe.md#member-usage)); — without a capacity |
| **Members** › **governs** | — | what governs, with where each end condition comes from (`[joints: N2 eccentric (worked out: one leg bolted) …]`) |
| **Offset moments** | kN·m | [below](#offset-moments) |
| **Pole check** | % | [below](#pole-check) |
| **Climbing** | % | the climbing load alone, when the model gives one ([Optional checks](../theory/structures-fe.md#optional-checks-redundant-members-force-climbing-load)) |

In the 3D view the members are coloured by usage — red above 100 %,
orange from 90 %, green below, grey without a capacity —, the deformed
shape drawn **Deformed ×** larger and the reactions as the loads on the
foundations; each joint with plates is marked by the state of all its
checks (its worst usage; violet where one is not on the safe side, grey
where one has no usage), a joint that does not fit red. Results of an earlier file or table are
marked; run again.

### Offset moments

For each attachment point at an offset from its
joint (a rigid link), the case lists the moment r × F of its force in
**Offset moments**: the point, its joint, Mx, My, Mz and |M| in kN·m
(structure axes), and whether it is **applied** at the joint (a frame
member meets it) or **left out** — only trusses meet the joint, which
cannot carry a moment (the note says so). **Make it a frame joint**
beside a left-out moment makes the members meeting that joint frames
(one undo step; their cross-sections then need iy, iz and torsion): run
again to carry the moment. The same moment is written beside the rigid
link picked in the view.

### On an extension

A structure with extensions has an
**Extension** choice in the panel's header (the same as the 3D view's,
Body › Extensions): the cases are solved on the structure standing on
it — the model the line uses for a placed structure on that extension:
the extension's piece added, the body joints it reaches without their
supports, legs lowered. Choosing another extension solves again; the
header says what was solved (*Solved as written*, *Solved on extension
+3 (the structure 3 m higher)*). An extension without a piece or legs
leaves the model as written (said in a note: standing higher changes no
force); a `model = "….ohlfe"` has no extensions and is solved as written
(said too). A case's **pressure on all members** acts on the
extension's own members as well (the load table lists the body as
written): pressure × the member's area × the load's factor, half to each
joint, the total said in the case's notes. The band wind of the line
(`[[wind.band]]`) rises with the extension in the same way ([Structure
loads](loads.md)); it is never in the model.

## Pole check

A structure with a pole (`pole = "…"` or a `[pole]`
table the check can read) gets the line's pole check
([Structure analysis](structure-analysis.md)) in every case: the case's
point rows at the structure's points as written (on an extension, see
[below](#a-pole-on-an-extension)) and at its **wires clamped on the pole**
(a wire point with its own position and no string, an earth wire on the
top say; since 2026-12-22, before left out and said *not a point of the
structure*), the
horizontal pressures of the case's surface loads on **all members** as
the wind pressure on the pole (times the pole's drag — none given: a
round pole 1.2, a polygon the member wind's 2.1 on its width across
the corners, [below](#the-poles-drag)), the case's **ice** on the
shaft where it is on *every member* — its weight on the pole's axis and
the shaft wider for the wind, as the line's own check takes it, so a
case gives the same usage in both applications; an ice on members named
is on those only (the case's notes say which) —, the case's
strength factor, P-Delta when the pole gives its modulus. Rows on
joints or members are not on the pole (said). The case shows **Pole
check** with the usage, what governs (moment against capacity at a
height), the ground-line moment with its wind part (first order), what
P-Delta multiplies the moment by **at the height that governs** (since
2026-12-24; before, the ground line's factor, put on every height) and the
wind used. *Torsion about the bent pole* in what governs: the pole twists more by
its own bending, and the usage has that in it
([how](../theory/structures-fe.md#pole-check)). A pole structure without members has the pole check
only.

### A pole on an extension

The pole and its points rise together, so the check at the pole's own
ground line is the same on every extension — but the real ground is
lower, and the shaft down to it is not in the file. **NOT ON THE SAFE
SIDE** (2026-12-21: said on the result, with the bending at the real
ground and how many times that of the ground line checked; before,
nothing said so): the moment at the real ground is larger, e.g. 1.25
times for a load at the top of a 24 m pole on +6 m. To check it, give the
pole its whole height as a structure type of its own.

### The pole's own weight

A pole without a **density** has no weight of its own in the check
(2026-12-21: said on its result, in both applications and on the command
line; before, nothing said so). **NOT ON THE SAFE SIDE**: the axial force
of the shaft above each section and its share of P-Delta
are left out, so the usage can be higher than shown. Give
the density in [Pole design](structure-design.md#pole-design) — typed, or
taken from a material of the cross-section library — or in the `.ohlp`
file.

A solid **wood pole checked by SIA 265** has its weight in its axial force
as in its P-Delta since 2026-12-21; its usage is higher than before.

### The pole's drag

The wind on the shaft is the pressure × the **drag** × the diameter at
each height ([Pole check](../theory/structures-fe.md#pole-check)). The
drag is the one typed in Pole design (or the `.ohlp` file); none given
(decided 2026-12-06, help review question 31):

- a **round** pole takes **1.2**, the largest force coefficient of SIA
  261:2014, Tableau 72 (p. 110) for smooth and slightly rough bars and
  tubes — **conservative**: the table gives 0.5–0.7 where d·√q > 0.07
  (most poles at a design pressure), but the check's pressure is the
  factored one and the surface's roughness is not known, so the lower
  values are not taken; give the drag (e.g. 0.7 for a galvanised tube
  where d·√q > 0.07) to take them. The case's notes say the drag taken;
- a **polygonal** pole takes the **member wind's 2.1** for a polygonal
  tube (SIA 261:2014, Tableau 71's boxes, the larger — a polygon is not
  in the table: *assumed, conservative*) on its width across the
  corners, as the member wind takes it: on the diameter across flats
  that is 2.1 / cos(180°/n) — 2.27 for 8 sides, 2.17 for 12, 2.14 for
  16 — the same force per metre as a member of the same shape
  (**Decision (2026-12-08):** "go ahead with recommendations", help
  review question 37). The case's notes say the value and where it comes
  from (*× drag 2.174 (none given: a polygon of 12 sides takes the
  member wind's 2.1 — …)*). A pole of many sides is nearer round and
  takes less in the wind: give its drag (Pole design) to take it.

Before 2026-12-07 every pole without a drag took 1, not said; from
2026-12-07 to 2026-12-08 a polygon took 1, said NOT ON THE SAFE SIDE.
The example steel pole (`steel-pole-30m.ohlp`) gives its drag (0.8): its
results do not change. A saved reference state of a polygonal pole
without a drag is computed again (its factor changed); every other
pole's is kept.

![The pole's drag: SIA 261 Tableau 72's force coefficient of smooth and slightly rough bars and tubes against d·√q — 1.2 up to 0.07, 0.5 or 0.7 above — and the 1.2 taken for a round pole without a drag; a polygonal pole without one takes the member wind's 2.1 on its width across the corners](../images/structure-app/pole-drag.svg)

## Structure report

**Structure report…** (Results menu and File › Export; **Report…** in the FE results' header; once the
cases of the file and table as they are have run) writes the results
as a printable HTML page — one file, no external resources, it prints
from any browser — and the members' results beside it as
`<name>.members.csv` (`case,member,axial_n,usage,governs,slack`; a usage
just over the capacity [with the digits that show it](analyses.md#usage-digits)). The
page holds the structure's id, name, kind, file, level, the extension
solved on and the cross-section library; **what the run does not cover**
(the list above, before any result) and the **design basis** (how the
capacities were worked out, the analysis, the supports); the cross-sections and materials used
(area, E, f<sub>y</sub>, weight, members, length) and the pole; the load
cases (description, strength and self-weight factors, rows and rows
without a value, Σ loads, status, and what each comes to); what the
structure comes to over them; the forces of each case at each point and
joint; the usage per check with its
governing case; every member's section, length, largest compression and
tension over the cases and its largest usage with the case governing it
and its axial force there (its slenderness is in what governs); the
reactions per case by axis, forces and moments, with their least and
largest; the joints' coordinates and supports; the pole check per
case; the notes and flags (incomplete line values, what was left out,
out of balance), those NOT ON THE SAFE SIDE or not checked in red with a bar
at their left, which shows in black and white too; the software and its version, the date, and the
warning *Pre-alpha software: results must be verified by a qualified
engineer.*

The same report from the command line, with the tool
`ohl-structure-report` (a tool of its own, as `ohl-structure-export`:
the `ohl` command line never depends on the structure application):

```bash
ohl-structure-report tower.ohls -o tower-report.html
ohl-structure-report tower.ohls --sections libraries/sections \
    --loads tower-loads.csv --extension +3 --case wind -o tower-report.html --date
```

`--sections` (default: the `Sections` folder beside the file), `--loads`
a load table CSV (default: the file's own recipes without line values),
`--extension`, `--case` (default: every case), `--date` (default: no
date, so that reports of the same file are identical). It prints the
usage per check and writes `<name>.members.csv` beside the page. Where
joint checks' rows lie at member ends the joint layout left for a hand
detail, a line of their own counts them apart (`plates at ends left for
a hand detail (counted apart): 9 row(s) at 6 joint(s), 9 failing at 6
joint(s); largest usage 103 % in case … (joint …, …)`); the page says
the same under the usage per check and below its joints table, and a
joint's part governing there ends with *— left for a hand detail (P1)*
(question 72, 2026-12-09).

### From `ohl`

The command line asks this tool for a structure's
results — the applications talk, the crates stay apart:

```bash
ohl structures analyse examples/synthetic-line/Structures/type-02.ohls
ohl structures analyse examples/synthetic-line/Structures/type-02.ohls --case wind --json
ohl structures report examples/synthetic-line/Structures/type-02.ohls -o type-02-report.html
```

The first prints the largest usage per check and case, what governs and
what was assumed (`ohl structure` is the same command):

```text
type-02 — as written (by ohl-structure-report 0.0.4)
members: 22.0 % in case model (member m2 (compression 38.4 kN of 174.3 kN (KL/r 130) [assumed: …] [not on the safe side: …]))
  wind: NOT ON THE SAFE SIDE
  wind: members 6.5 % — member m2 (compression 11.3 kN of 174.3 kN (KL/r 130) [assumed: …] [not on the safe side: …])
      NOT ALL CHECKED: 6 row(s) of load case "wind" without a value left out (no line value, no area, …): …
  …
  model: NOT ON THE SAFE SIDE
  model: members 22.0 % — member m2 (compression 38.4 kN of 174.3 kN (KL/r 130) [assumed: …] [not on the safe side: …])
The run: NOT ON THE SAFE SIDE
  NOT ON THE SAFE SIDE: 145 parts: bending not checked (axial check: a truss member …): what it would add about z is not known (no section modulus or no yield strength: give the section's) …
  NOT ON THE SAFE SIDE: 127 parts: more than one hole in a section not checked: the number of holes in one section is not given … give the bolts' `holes` or the end's `gauge_lines`, bending not checked …
  not all checked: 4 parts: … (case wind, case ice, unbalanced, case body wind and 1 more)
```

The example's sections give an area and a second moment only: what the
members' own weight adds by bending them is not known, so its cases do not
pass (since 2026-12-25). A section from the library gives its modulus. Its bolts
do not say how many holes are in one section, which its members in tension say
too (since 2026-12-26).

**Library profiles alone do not make it pass**, and the example stays as it is
(measured 2026-12-26 with the [profiles to start with](section-library.md)).
Its members are bars 1.6 m to 6.6 m long checked for their axial force alone, and
their own weight uses more than 1 % of their bending resistance: with profiles
near its areas (L 80×10, L 60×5, L 70×7) 168 of 178 members say so, up to 25 %,
and 77 are more slender than ASCE 10-97 allows, because a real angle's least
second moment is less than half of the round values typed here. With about two
to three times the steel (L 120×12, L 100×10) none is too slender or over
100 %, and still 144 members say 1 % or more. Some of its cases also take
forces from the line, which the file alone does not have. In a real design such
members are frames, or are held in shorter lengths.

**A small example that passes** is
`examples/passing-structure/earth-wire-peak.ohls` (invented; since 2026-12-26):
the peak of a tower on its own four feet, 1.5 m high, complete in itself. It
passes by ASCE 10-97 and by SIA 263 because its members are 0.4 m to 1.0 m long,
so that bending adds less than 1 %; its sections come from a library beside it,
with their moduli; its bolts are given with their holes and distances; and its
loads are typed in the file, none left to a line. Take one of these away, a
member's `holes` for example, and it says what is missing instead of passing.

The command's **end code** (2026-12-21) is 0 only when the run **passes** — every
part checked, none over 100 %, none marked; 2 when it went through but a
part fails, is not on the safe side or is not checked; 1 when it did not
go through. A pole that buckles reads `no limit (over)` and fails; before,
it read `—` and the command ended with 0. `--json` gives the same state
with its reasons.

The report writes `type-02-report.html` and `type-02-report.members.csv`.

`ohl` starts `ohl-structure-report --request -` — the program
`OHL_STRUCTURE_REPORT` names, else the one next to `ohl` (or in the
folder above), else on the `PATH`, as OHL-Design finds OHL-Structure —,
writes the request (JSON) on its input and reads the reply (JSON) on its
output: per check its largest usage and governing case, per case the
usage of the members and the pole with what governs and the notes, and
for a report the files written
([data model](../development/data-model.md#structure-request-and-reply-json)).
Not found, `ohl` says where it looked and how to build it (`cargo build
--release -p ohl-cli -p ohl-structure-export`). The tool gets
`--timeout` seconds (default 300). The tool answers such a request on
its own too: `ohl-structure-report --request request.json` (or `-` for
the input).
