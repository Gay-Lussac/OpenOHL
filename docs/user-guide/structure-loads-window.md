# The Structure loads window

Checks › **Compute structure loads** opens the **Structure loads**
window: the loads the wires and strings put on each structure in each
load case it takes, and how much of its capacity each structure uses
([Structure loads](loads.md), [Structure usage](loads.md#structure-usage-capacity-checks)).
The window follows the [check pages' layout](../development/check-pages.md):
a **Setup** tab in numbered sections, a **Results** tab, and **Run** in
the footer. Built, in active development, not approved yet.

**Nothing is computed when the window opens** (2026-11-15): a run starts
only when you press **Run**. The results of an earlier run in the session
stay shown, with an *Out of date* banner when the line, a weather case or
a library (the load case library among them) changed since that run.

The window's setup is kept with the project, per branch (the
project setting `app.structure_loads`): Use local conditions, the groups
not run, the load cases run for the structures in no group and the
structures ticked or unticked.

![The Structure loads window's Setup on the example line: 1 What it checks with How it is computed folded; 2 Load cases with the file load-cases.ohllc, the Load cases library… button and the three cases everyday, wind and ice, each taken by 7 structures and computed on Run; 3 Structure groups, none on the line; 4 Structures in no group with the load cases run for them and the structures as tick lists; Run, the counts and the time, Use local conditions and Structures flexible (level 3) in the footer](../images/loads/structure-loads-setup-1.png)

*The Setup as it opens on the example line (no structure group yet).*

| Footer control | Default | What it does — what changes | Theory |
|---|---|---|---|
| **Run** (**Stop** while running) | | Computes what section 5 says, in two stages (below). Stop ends the run between cases or structures; the previous results stay. Beside it: the structures and load cases counted and the time estimated from the last run. | [Structure loads](../theory/structure-loads.md#the-loads-at-the-points) |
| **Use local conditions** | off (kept with the setup) | Every case computed as if it said `use_local = true`: the spans' local wind and ice for strength, each structure's wind factor on its body once, its local ice. Its hover shows the time measured. Larger loads where the local factors are above 1. | [Local conditions](../theory/structure-loads.md#local-conditions) |
| **Structures flexible (level 3)** | the line's calculation level | This window's runs at calculation level 3 (below); the loads and usages never below rigid. | [Structure loads at level 3](../theory/structure-flexibility.md#structure-loads-at-level-3) |

## 1 What it checks

The loads at every point a wire or string hangs from, transverse,
longitudinal and vertical in the structure's axes, factored by the load
case; then the structure's usage: its type's allowable spans and loads,
its structure model (finite elements) and its pole. *How it is computed*
folds out the method and a drawing of the loads at a structure point.

![How it is computed unfolded: per load case the weather case's wires solved; at each structure point the sum of its strings' forces split into T across the line (the bisector at an angle), L along it and V down, factored by the case's V, T and L factors; a drawing of a tower with a string and the three arrows](../images/loads/structure-loads-how.png)

| Control | What it does |
|---|---|
| **user guide ↗** (each section) | Opens this page at the section. |
| **(?)** | The section's longer help, in the window. |
| **How it is computed** (folded) | The method in short and the drawing of T, L and V at a point; the theory: [Structure loads from load cases](../theory/structure-loads.md). |

## 2 Load cases

The load case file of the project (Project › Structures › **Load cases…**,
with the **Load cases library…** button) and every case in it, with:

- its weather case;
- **taken by**: how many structures take it (their groups, its own list)
  and how many this setup computes;
- **taken by** and **state** are read from the line and the setup, not
  edited here: the cases are edited with **Load cases library…** (the
  [Load cases library](load-case-library.md)), the structures a case goes
  to in its *Applies to* or in the groups;
- its **state**: *computed on Run*; *not computable: no weather case "…"
  in the project* (in the error colour — add the weather case in Project ›
  Criteria › Weather cases, or with the library's **Add the default
  cases…**, which adds the default weather cases the default load cases
  name, see below); *taken by no structure* (e.g. the 60 N/m ice of the
  default cases on a line below 1000 m); *not computed* by the setup
  (3, 4).

The list is read again whenever the library is saved in its page (or the
file changes): a case added, edited, renamed or deleted there is listed
at once, without opening the project again (reported 2026-11-15).

## 3 Structure groups

The groups of Project › Structures › [Load cases per group](load-cases-per-group.md),
each with:

- a **run** tick (ticked by default): unticked, the structures it holds
  are not computed in this run;
- how many structures it holds (and how many are computed) and the load
  cases it gives;
- its structures (folded), as tick lists: those on an alignment first,
  then, under **Not on an alignment (not computed unless ticked)**, those
  on none.

A structure takes the cases of every group it is in. A structure in a
group run and in a group not run is computed for the cases of the groups
run only (said in 5). Below the groups, the **load cases' own lists**
(Load cases… › Applies to): the structures each picks, its rule (e.g.
ground elevation ≥ 1000 m) and the structures it excludes — they add
their case to, or take it from, those structures whatever their groups
give. The line's groups are never changed in this window.

| Control (per group) | Default | What it does |
|---|---|---|
| **run** | ticked | Unticked: the group's structures are not computed in this run (a structure in another group run still is, for that group's cases only). |
| structures (folded tick list, with search, **All**, **None**, **Invert**) | ticked, except those on no alignment | Untick a structure to leave it out of this run; one on no alignment is computed only when ticked. |

## 4 Structures in no group

A structure in no group takes every case of the library (less the cases
whose own list excludes it). Here:

- **Load cases run for them**: a tick list of the library's cases (all
  ticked by default, also cases added later). It is a choice of this
  window, kept with its setup in the project — the line's groups are not
  changed;
- **Structures**: the structures in no group, on an alignment first, then
  those on none (left out unless ticked);
- **search**, **All**, **None**, **Invert** on each list: as every tick
  list (the rows shown);
- **Make these a group…** (optional): selects the structures in no group
  that are ticked and opens Load cases per group, where **New group** and
  **Add the selected** make them a group with cases of its own.

**Structures on no alignment** (decided 2026-11-15: "put the structures
outside of the alignment by default out of the calculations and all at
the bottom of the list"): a structure with no station on any alignment is
not computed unless ticked, wherever it is listed; the results list it as
*not computed (not on an alignment, unticked)*, never as passing.

## 5 Before Run

What Run computes: the structures computed, the load cases solved and the
structure checks (structure × case); then what is left out, with why —
the cases not computable, the structures in a group run and one not run,
the structures not computed (their groups not run, unticked, not on an
alignment, on another route than the one worked on, no case ticked for
them) and those taking no load case. What leaves a structure not checked in
a case stands first and in red. The footer repeats the counts and
the time estimated from the last run.

**A run** has two stages, shown by the bar in the footer with the time
gone and the time left in the stage:

1. **Solving the line**: every section solved in each load case needed
   ("Solving the line: case 3 of 9"), the load cases in parallel;
2. **Structures**: each structure checked in every case it is computed
   for ("Structures: 41 of 73"), the structures in parallel; the member
   checks of a structure model once per case, on the solved forces —
   never inside the solver's iterations.

The answer is the same, to the last digit, as one case and one structure
after the other. **Stop** ends the run between cases or structures; the
previous results stay.

### Structures flexible (level 3)

The footer's **Structures flexible (level 3)** (built, in active
development) follows the line's [structures in the wire
solve](calculation-level.md) (Project › Criteria › Calculation options:
ticked when the line says *linear stiffness*); ticked or unticked here
it sets this window's runs only — kept with the project's setup, its
hover saying the line's choice — until ticked back to the line's. It
computes the loads at calculation level 3: each structure that has a model (or a pole
with an elasticity) answers the wires as a linear stiffness at its
attachment points, its own wind and ice of the case in its deflection,
and each load case's line is solved again until wires and structures
agree ([theory](../theory/structure-flexibility.md#structure-loads-at-level-3)).
A run then has a first stage, **Structures' stiffness (level 3)**
("Structures' stiffness (level 3): 12 of 78", the structures in
parallel), before the two above.

The loads and the usage are **never below rigid**: each load at a point
is, per component, the larger of the rigid and the flexible solve's, and
each structure's model and pole are checked with both solves and the
worse kept (its governing check ends with *(rigid)* or *(level 3)*).
Each load case's notes say what level 3 assumed, the structures taken
rigid and why, the passes, the time and the largest move; a case whose
loop does not converge keeps the rigid loads and says so. The switch's
(?) help shows the last run's largest move, its largest change of a load
against rigid and its time. It costs one condensation per structure
(well under a second for a lattice tower) and two to five line solves
per load case. The loads sent to OHL-Structure follow the switch: at
level 3 each case twice, from the rigid and from the level-3 solve, each
saying its level there (*Line forces from a level 3 solve*). Each run's
time and effect are kept for the Calculation options window.

## Results

In every box of notes here — the run's, a load case's, what was not computed
or not solved — the red ones stand first, under headings with their numbers that
[open to a short line each](desktop-app.md#the-notes-of-a-result), and that to its
whole text.

**Loads** (one load case at a time, factored or unfactored, a filter by
structure, CSV export of the case or of every case) and **Usage** (per
structure, the governing case or one case; colour the structures by
usage in the views). The loads table's **Given by** column says which
groups gave each structure the case (*no group (every case)*, a group's
name, or the case's own list).

![The Results, Loads: the headings of the run's notes, the red one first; load case everyday, the Structure filter, unfactored off, Export every case (CSV)…; the case's description and its one note, a short red line: the jumpers' loads on their clamps are estimated; Search, Group by and Export CSV…; a row per structure point with its sets, transverse, longitudinal and vertical load in kN, its sections and given by no group (every case)](../images/loads/structure-loads-results.png)

*The example line's loads in the everyday case.*

![The Results, Usage, governing over every case: the run's notes under their short lines, the red one first; below Usage, in red, the short line of the clamps whose jumper loads are only estimated (a click opens what the load cases say of them); every structure of the example line not checked (grey), its reason in governs (no structure type), with its governing angle, wind span and weight span; the line saying the structure types give no capacity to check against](../images/loads/structure-loads-usage.png)

*The usage on the example line: its structures have no type with a
capacity, so none is checked — said, never shown as passing. A case
that does not solve is named in red above the table (the example names
its creep case since 2026-12-07, so its ice case after creep solves).*

**Loads** — controls and columns:

| Control / column | Unit | What it is |
|---|---|---|
| **Load case** | | The case shown. Below it, the case's state in words (weather, wires' condition, factors, strength, tags). |
| **Structure** | text | Shows only the structures whose id contains it. |
| **unfactored** | tick, off | The loads before the case's V, T and L factors. |
| **Export every case (CSV)…** / **Export CSV…** | | Every case, or the rows shown. |
| **Search**, **Group by** | | As every results table ([The results table everywhere](desktop-app.md#the-results-table-everywhere)). |
| Structure, Point, Sets | | The structure, its attachment point and its sets. |
| Transverse, Longitudinal, Vertical | kN | The load's components in the structure's axes (T across: positive to the right looking ahead; L along: positive ahead; V down), factored unless *unfactored*. [Theory](../theory/structure-loads.md#the-loads-at-the-points) |
| Sections | | The sections hanging there. |
| Given by | | Which groups (or the case's own list) gave the structure the case. |

**Usage** — controls and columns:

| Control / column | Unit | What it is |
|---|---|---|
| **Load case** | | *governing (every case)* or one case. |
| **Structure**, **Export CSV…** | | A filter by id; the rows shown to a file. |
| **Colour structures by usage** | tick, off | Colours the structures in the views by their usage. |
| structure, type | | The structure and its type. |
| usage | % | The largest of its checks; *not checked* (grey) with why. |
| spans, loads, fe, pole | % | Method 1 (allowable spans), Method 2 (allowable loads), the finite-element model, the pole: each check's usage ([Structure usage](loads.md#structure-usage-capacity-checks)). |
| governs | | What governs, or why not checked. |
| load case | | The case governing. |
| angle ° | ° | The line angle at the structure. |
| wind span m, weight span m | m | Its wind and weight spans. |

Above them, in a box of its own height, what the run did not compute:
each load case not computed with why and the structures not checked in
it, in red, and the structures left out with why. A structure that was to be
computed in a case that could not be computed is **not checked** in the
governing usage (grey), never a pass.

In a second box, what the load cases say of their loads in red (since
2026-12-28; before, in the **Loads** view alone): a usage is made of them.
Over every case, each note once with its cases; for one case, that case's.

### With routes worked on (Versions › Working on…)

*Built 2026-12-10 (O17 phase W), in active development, not approved
yet.* With routes ticked in **Versions › Working on…**
([Working on chosen routes](working-on.md)), only their structures are
computed (the others are listed as *not on the routes worked on*), and
the first note of the results says what the run was computed on:

- at calculation level 2 — "Working on route B: the loads of their *n*
  structure(s), solved on a part of the line — the *k* section(s) hanging
  on them, of every route …": every section hanging on the routes'
  structures is solved, **another route's too** (a tower shared with a
  route not worked on carries its wires), with what solving them reads;
  the loads are those of the whole line for these structures, to the bit,
  in a fraction of the time on a large line
  ([performance](../development/performance.md#working-on-chosen-routes-phase-w-2026-12-10));
- at levels 3 and 4 — "… solved on the whole line": flexible structures
  couple every section of the line through the towers they share, so the
  whole line is solved (the time of the whole line).

### Shared towers (offline working set)

*Built 2026-11-24, in active development, not approved yet.* On an
**offline working set's file**, a tower of your working set shared with
another line of its export (one of the same type within 0.5 m) also
carries that line's sections. Each Run then computes, beside the
window's own loads, every such tower **with every line's sections on
it, under each line's load cases** (its own library's, else the shipped
defaults), each line solved with its own settings and wires, **the
worst kept** — the network's own check on the file, so the same loads as
the network's check on the same file (tested). The Results get a third
view, **Shared towers**:

1. Read the lines first: which export's neighbours were read, that they
   **may be stale** (orange; red when the export was stale already), and
   the verdict — *✔ N shared tower(s) computed with every line's sections
   on them*, without the tick where the usage of one of them is not
   checked, or **NOT ALL CHECKED** in red. In the box below it, which
   scrolls, in red first: each reason, what is **NOT ON THE SAFE SIDE**,
   the towers whose usage is **NOT CHECKED** (without a type or a
   capacity, named together), each tower over 100 % on every line's
   loads. Then the other towers' usage and the lines sharing each
   tower. They stand under headings with their numbers that
   [open to a short line each](desktop-app.md#the-notes-of-a-result).
2. Choose the **Load case**: *the worst of every line's cases* (per point
   and direction the largest factored load by size, the **Governing**
   column naming the line and case for transverse / longitudinal /
   vertical) or one line's case (the points' loads, the lines and the
   sections hanging there).
3. Click a row to go to its structure; **Export CSV…** writes the case
   shown.

![The Structure loads window's Results on an offline working set's file, the Shared towers view: the headings of the run's notes, the red one first, then the orange one of the warnings; the export and its two lines named, the verdict naming the shared towers computed, the red heading of those whose usage is not checked, the lines sharing them, the load case "the worst of every line's cases" and the table of points with their factored loads and governing cases](../images/user-guide/offline-neighbours-loads.png)

At a point holding several lines' sections their loads are added, each
line's strings there counted again (more load: conservative, said);
solved rigid (calculation level 2) — a line set to level 3 or 4 is said
**NOT ON THE SAFE SIDE** with the tower (its flexibility can add load;
check that tower with that line's own loads). **NOT ALL CHECKED** (red, also
named above the views): a shared tower outside your working set
(read-only in the file — the network computes it for a working set
holding it), a line's sections or cases not read or not solved, a check
reaching beyond the export, neighbours left out of the export. The
**Loads** view keeps this line's own loads
([Checks with the export's neighbours](offline-working-set.md#checks-with-the-exports-neighbours)).

#### The usage of a shared tower on every line's loads

*Built 2026-11-25, in active development, not approved yet.* Each shared
tower is also **checked on every line's loads**: each case of the Shared
towers view (each line's case, every line's sections on the tower) is
checked by **the same structure check as this line's own loads** — the
window's structure types and section library, Methods 1 and 2, the
finite-element model, the pole. In the **Usage** view these are cases of
their own, named *line L's case C, every line (shared towers)*, beside
this line's cases: the **governing** usage of a shared tower is the
larger of its usage on this line's loads and on every line's loads (per
member the larger of the two, since the governing member is the largest
of all members), and the colours, the counts and **Export CSV…** take
them. The Shared towers view lists each tower's governing usage on every
line's loads with its line, case and what governs (red above 100 %).

1. Run as usual: the shared towers' loads and then their usage are
   computed beside the run (their time is said in the Usage view's line,
   e.g. *… the larger usage governs (0.4 s)*).
2. Open **Usage**, choose *governing (every case)* or one of the cases
   *…, every line (shared towers)*.
3. Read the lines above the table: grey — what was checked; red —
   **NOT ALL CHECKED** or **NOT ON THE SAFE SIDE**.

What is said:

- A tower whose type has nothing to check against (no type, no
  capacity, no model) is **NOT CHECKED**, in red.
- **A broken wire in every span**: each line's sections are solved with
  it, each break its own load; the finite-element and pole checks take
  every combination of one break per line (the worst kept), the
  allowable loads the lines' envelopes added (every combination within
  them). More than 256 combinations: the first 256, **NOT ALL CHECKED**
  (a combination left out can load a member more; a type checked by
  allowable loads alone is checked whole).
- **Allowable spans (Method 1)** take this line's conductor positions
  (at a point shared with another line, its vertical load too: a larger
  weight span); the other lines' own positions are checked by their
  spans in their own lines.
- **NOT ON THE SAFE SIDE** with **Use local conditions** ticked: the
  loads of every line are without the local conditions (the network's
  check takes each line's cases as written) — the larger of the two
  usages is kept, so a tower governed by this line's own loads is safe;
  untick it to compare both without them.
- **Another version of the type in another line** (since 2026-12-26): the
  network's check looks at the tower as each line has it and keeps the larger
  usage; the note names the line. This window has only your line's structure
  types: a tower that stands otherwise in another line, or may do so, is
  **NOT ALL CHECKED** here. Check it on the server, or pin both lines to one
  release of the structure types.
- **Cannot be the same tower** (NOT ON THE SAFE SIDE): the other line's tower has
  other attachment points, or one more than 0.10 m elsewhere. The loads and
  the usage can be wrong either way: give both lines the same type, extension
  and legs, or move them apart if they are two towers.
- **NOT ALL CHECKED**: twins turned more than 0.5° apart (each line's loads
  are in its own twin's axes and at its points by label: give the twins
  one orientation), a usage not computed (why said), and everything the
  Shared towers view says.

The network's check (**Versions › Offline copy › Check offline › Loads
and usage of shared towers**, `ohl network check-offline --check loads`,
and the server's check on a working set) gives the same usage, with the
line's structure libraries from the file or the network (the server runs
no member-check plugin: a type naming one is said NOT ALL CHECKED there
and checked in this window).

## Add the default cases… and the weather cases

The Load cases library's **Add the default cases…** adds OpenOHL's
default load cases the file lacks. They name the default weather cases;
when the project lacks some, the tick **Also add the default weather
cases they name that the project lacks** (on by default) adds those
weather cases to the project's weather case file at once — its own
change, one undo step (a weather case of the same name is never
replaced). Unticked, only the load cases are added, and the window lists
each of them as *not computable* until its weather case exists.
