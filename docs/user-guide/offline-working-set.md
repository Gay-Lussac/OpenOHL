# Offline working sets in OHL-Design

*Built 2026-11-21, in active development, not approved yet*
([decisions](../development/decisions.md#2026-11-21-country-server-the-web-viewers-sign-in-the-offline-working-set-window-schema-8),
[offline working sets on a network](server.md#offline-working-sets-phase-12-in-active-development),
[the same on the command line](network-commands.md#offline-working-sets-phase-12)).

Take your network working set where there is no connection and bring the
work back — in OHL-Design, without the command line. **Versions ›
Offline copy** has four entries for a network's working set, each
opening the **Offline working set** window at its step:

| Entry | When | What it does |
|---|---|---|
| **Export working set for offline work…** | joined to a network with a working set ([File › Connect to…](connect.md)) | step 1 |
| **Check the offline working set…** | the exported file open (File › Open) | step 2 |
| **Make the bundle of offline work…** | the exported file open | step 3 (only for a file too large to bring back itself) |
| **Bring offline work back…** | joined to the network again | step 4 |

An entry that cannot be used now is greyed, and its hover says why.

## The Offline working set window

![The Offline working set window at step 1 after an export: the sentence and User guide button, the four steps, "Your working set: line L001: route L001.", the reach of 500 m, the file L001-offline.ohl, and the report of the export written, then the buttons Export and Cancel](../images/user-guide/offline-working-set.png)

**What it is for**: to take your working set offline with the
neighbours the network's checks need, and to bring the work back onto a
branch of the network.

**How to use it**:

1. **Join the network** with your working set (File › Connect to…),
   then **Versions › Offline copy › Export working set for offline
   work…**. Check the **Reach**, choose the **File** (Choose…) and press
   **Export**. The network's server writes the file; the window waits for
   it (long work waits behind the others' edits) and then says what the
   file holds.
2. **Leave the network** and **open the file** (File › Open). Work as
   usual — your working set is editable, its context and the neighbours
   are read-only — and **commit** (Versions › Commit…).
3. **Versions › Offline copy › Check the offline working set…**: choose
   the check and its settings and press **Check**: the network's own
   check, with the neighbours the file holds.
4. **Join the network again**, then **Versions › Offline copy › Bring
   offline work back…**: choose the file you worked on and press **Bring
   back** (since 2026-12-25; before, only a bundle). What each of its branches changed lands on a **new branch over the exported routes** — never on
   main — and the window lists what changed on the server meanwhile.
5. **Show on the Routes page**: what the branch changes, then submit, approve
   and merge it ([the Routes page](versions.md#the-routes-page-on-a-network)).

The file itself comes back through the connection up to about 50 MB. For a
larger one, step 3 (**Make the bundle of offline work…**) writes only your
revisions into a bundle, brought back in step 4 as one branch over your working
set. **Merge it on the Routes page** then opens
[its merge](versions.md#the-routes-page-on-a-network) (built 2026-12-27, in
active development, not approved yet).

**The window** (the steps across the top: **1 Export for offline
work**, **2 Check offline**, **3 Make the bundle**, **4 Bring the work
back**; a click changes the step):

| Step | Field | Unit | Default | Range | What it does — what changes | Theory |
|---|---|---|---|---|---|---|
| | The sentence, **(?) more** and **User guide ↗** | | | | What the window is for; **(?)** and *more* say the four steps in one paragraph; **User guide ↗** opens this section. | |
| | **1 Export for offline work** … **4 Bring the work back** | — | the step of the menu entry | | Changes the step shown; nothing runs until the step's button is pressed. | |
| 1 | Your working set | | | | The line and what you picked, as the network follows it. | |
| 1 | Reach (m) | m | 500 | 1–10 000 | How far around your working set the neighbours are taken. A check made offline that reaches further says NOT ALL CHECKED. A larger reach makes a larger file and a longer export. | [The reach of each check](../theory/scoped-checks.md#the-reach-of-each-check) |
| 1 | File and **Choose…** | path | *LINE-offline.ohl* | a new file | Where the offline working set is written (a project file, `.ohl`). **An existing file is never replaced** (it may hold work): choose another name. | |
| 2 | Which check | — | Clearances between wires | four | **Clearances between wires** (by rule), **Magnetic field** (with the lines near), **Electric field** (with the lines near solved together; since 2026-11-25) or **Loads and usage of shared towers** (each tower under each line's cases, the worst kept, and its usage on every line's loads by your line's structure types; the usage since 2026-11-25). | [Clearances](../theory/scoped-checks.md#clearances-between-wires), [magnetic](../theory/scoped-checks.md#magnetic-field), [electric](../theory/scoped-checks.md#electric-field), [loads](../theory/scoped-checks.md#loads-on-shared-towers) |
| 2 | Weather case | — | none: choose | your line's cases | The case of your line the wires are solved in (clearances, fields). | |
| 2 | Rules and **Choose…** | path | none | a `.ohlr` file | Clearances: the clearance rules' file the network checks with. | [Clearance rules](../theory/clearances.md#the-rules-distance) |
| 2 | Distance (m), Current (A), Limit (µT) | m, A, µT | 500, empty, empty | 1–2 000; ≥ 0; ≥ 0 | Magnetic field: how far from your line the lines near are taken in; the current of every circuit (empty: each line's own); a limit to compare with (empty: none). A larger distance takes in more lines. | [Magnetic field with the lines near](../theory/scoped-checks.md#magnetic-field) |
| 2 | Distance (m), Limit (kV/m) | m, kV/m | 500, empty | 1–2 000; ≥ 0 | Electric field: how far from your line's wires the other lines are taken in, solved together with it (a larger distance puts more wires in each profile's system and takes longer — 0.4–7.2 s per working set of four sections at 500 m on the synthetic country); a limit to compare with (empty: none). Every line at its systems' highest operating voltage, else the nominal (NOT ON THE SAFE SIDE, said). | [Electric field with the lines near](../theory/scoped-checks.md#electric-field) |
| 2 | Towers | — | empty | ids, commas between | Loads: the shared towers to check (empty: every shared tower of your working set). | [Loads on shared towers](../theory/scoped-checks.md#loads-on-shared-towers) |
| 3 | Bundle and **Choose…** | path | beside the open file, `.bundle` | a new file | Where the bundle is written. An existing file is never replaced. | |
| 4 | File and **Choose…** | path | none | the project file worked on, or a bundle of step 3 | What comes back. A project file: everything in it committed, the file closed; one new branch per branch changed, named after the file and the branch. | |
| 4 | Branch | text | empty: `offline-USER-N-K` | a free branch name | A bundle only: the new branch's name (from your name and the export when empty). | |
| 4 | **Show on the Routes page** | | | | Opens Versions › Revisions, tags and reviews at the new branch. | |
| | **Export** / **Check** / **Make the bundle** / **Bring back** | | | | The step's action. Greyed while something is missing or another step is under way; its hover says why. | |
| | **Cancel** (or the window's ✕) | | | | Closes the window (Escape). While the window waits for the server, the answer still comes: the status line says what the server did (an export recorded then writes no file: export again). | |

Enter does not run a step (each talks to the server or writes a file):
press the button.

**What each step reports**:

- **1**: the file written, its size, how many objects of your working
  set (editable) and around it (read-only), the other lines near, the
  base revision, and what you may not see (**left out and only counted**:
  checks offline say NOT ALL CHECKED for it). **A stale export** is said
  first, in red: *STALE: N object(s) of your working set or within its
  reach changed on the server while the file was written — those changes
  are NOT in your file*. The file is your working set as of its base
  revision: export again for the newest state, or work on — the changes
  are then listed when you bring the work back (as conflicts with main,
  or as neighbours changed since). **Routes far apart** take the neighbours
  around each of them, not everything between them (since 2026-12-31, built, in
  active development, not approved yet); an older OHL-Design says NOT ALL
  CHECKED for all but the largest area of such a file.

  ![Step 1 with a stale export: the red STALE line above the export's report](../images/user-guide/offline-working-set-stale.png)

- **2**: the check's status first — *every part checked* in green only
  when nothing is below what is required and no field over its limit; in red
  with how many results are not kept (a field exactly at its limit holds;
  [by how much and where](../theory/scoped-checks.md#a-field-against-its-limit)
  stands in the notes); **NOT ALL CHECKED** in red with each reason (neighbours
  left out, a check reaching beyond what was exported) and with every note
  that says NOT CHECKED (the usage of a shared tower without a structure
  type) — then the notes
  under their headings, which
  [open to a short line each](desktop-app.md#the-notes-of-a-result), and
  below them the results in one line and each finding (the first 200,
  then how many more). A whole
  route's clearances take seconds (17 s for a route of the synthetic
  country of 300 pylons on the test computer); the window stays usable
  meanwhile.

  ![Step 2 after a check of the clearances between wires: the file's export, the check, its case and rules, the red line saying how many results are below what is required, the red headings of its notes with their numbers, and the findings](../images/user-guide/offline-working-set-check.png)

- **3**: the bundle written: its revisions since the export. Uncommitted
  changes refuse it — commit first.
- **4**, a project file: for each of its branches the new branch made, its
  revisions and objects, and under it what needs a look — objects changed on
  main too (the merge asks), objects given a new id, library files and
  read-only objects left out —, or why the line was not brought back (nothing
  committed since the export; brought back already, its branch named).

  ![Step 4 after bringing the file back: one new branch over the route, with Show on the Routes page](../images/user-guide/offline-working-set-branches.png)

- **4**, a bundle: the branch, the revisions and objects it carries, then **what
  changed on the server meanwhile** — in red when there is any: the
  objects you changed that also changed on main (**conflicts**: the merge
  asks you to settle them; nothing is settled for you) and the read-only
  neighbours changed since your export (the checks you made offline are
  then out of date: check again on the network).

  ![Step 4 after bringing the work back: the bundle work.bundle, the branch left empty, the report naming the branch offline-tester-1-1, and Merge it on the Routes page](../images/user-guide/offline-working-set-back.png)

**Good to know**:

- **Rights**: you need to see everything the export holds, *export* on
  each object of your working set and edit on something of each of its
  routes; bringing back is decided by your rights **as they are then**.
- **Refused before anything is sent**: a file with uncommitted changes, open in
  a program, or not exported from a network.
- **Refused, nothing kept**: a bundle changing a read-only neighbour or a
  library file, a bundle changed by hand, of another user's export, of an
  export the network does not know, or brought back already.
- **Deleting offline** (2027-01-01, built, in active development, not
  approved yet): a structure, a wire point, a section, a jumper or a
  spacer of your working set can be deleted in the file when everything
  that goes with it (a tower's sections, their jumpers) is in your working
  set, too. Else the deletion is refused and says how many objects it
  would take along: another route's section on the tower, for example.
  Export again with their routes, or delete it on the network, where
  OHL-Design lists them first. Deleting a route, an alignment or a point
  of it, and renaming what was exported, are for the network.
- **What you made in the file** — a structure, a section, a jumper — you
  change, rename and delete there as in any project (2027-01-01, built, in
  active development, not approved yet). Made and deleted again, nothing of
  it comes back. The checks on the file take it in. If the network has its id
  already, on an object your file does not hold, a bundle is refused and
  names it: rename it in the file, commit, and bring it back again.
- **What you deleted** is deleted on the new branch, with what went with
  it in your file. If that would now take along anything your file did
  not hold — somebody's annotation on the tower —, nothing is brought
  back, and the refusal says how many objects that are.
- **Nothing is reserved** for you while you work offline: others may
  change your working set on the network; bringing back lists it.
- **Main's unrecorded changes** (edits on the network not yet in a
  revision, anyone's) are recorded first by the network's server itself —
  a revision by `network:server`, in the audit under your name — so you
  can export whoever made them (since 2026-11-23; before, only someone
  who could record them all could export then).
- The export and the bundle go through your connection to the network
  (one per user); the check and the bundle work on the open file alone,
  without the network.
- Versions › Offline copy's first two entries (Export line as bundle,
  Import bundle) carry a branch between copies of a **project
  file**; they are not for a network.

## Checks with the export's neighbours

*Built 2026-11-23 (Structure loads with the shared towers and the magnetic field with the lines near 2026-11-24), in active development, not approved yet*
([decisions](../development/decisions.md#2026-11-23-country-server-the-check-windows-with-an-offline-files-neighbours)).

**What it is for**: the ordinary check windows (Checks menu) on an
offline working set's file read the **other lines near your working
set** that the network exported with it — not only step 2's network
checks. Each window says so, never silently.

![The Wire clearances window's Setup on an offline working set's file: under 1 What it checks, the block "Offline working set: neighbours from its export" with its (?) and user guide button, the line naming the export's date, its number and the two lines read, and the orange line saying they may be stale](../images/user-guide/offline-neighbours-setup.png)

**How to use it**:

1. Export your working set (step 1 above), leave the network and **open
   the file** (File › Open).
2. Open a check window as usual — **Checks › Wire clearances** (the
   Wire clearances window), **Structure loads**, **Magnetic field**,
   **Electric field** or a plugin's check.
3. Read the block **Offline working set: neighbours from its export**
   (Clearances: under *1 What it checks*; the others: first in their
   results' notes): which export (its date, its number when OHL-Design
   wrote it), which lines it read, and that they may be stale.
4. **Run** the check. The results say again what was read — for the
   Wire clearances window, how many sections of each line lie within the
   rules' reach, and what their wires' solve leaves out (*line B: a
   string without a weight…*) — and whether anything is NOT ALL CHECKED.

   ![The Wire clearances window's Results after Run: the red verdict with the violations, the lines naming the export and the sections of each line within the rules' reach, the orange line saying they may be stale, the red headings of its notes with their numbers, and the table whose Other wire column names the other lines' wires as LINE:SECTION span N](../images/user-guide/offline-neighbours-clearances.png)

**What each window does with them**:

| Window | With the export's neighbours |
|---|---|
| Clearances (wire clearances by rule) | The **rules to other lines** (`target = "other_lines"`, crossings among them) take the other lines' wires: each line near is solved in every weather case and wind position checked, with its own line's settings and wires (as the network's checks solve it). Their wires are named `LINE:SECTION span N` in the *Other wire* column. On the same file the rule finds the same pairs and distances as step 2's network check (tested). Before, these rules were skipped ("other lines are checked by `ohl line --other-line`"). |
| Structure loads | The towers of your working set **shared with another line** (one of the same type within 0.5 m) are named and, since 2026-11-24, **computed with every line's sections on them**, under each line's load cases, the worst kept — the network's own check on the file (step 2's *Loads and usage of shared towers*), so the same loads (tested) — in the Results' **Shared towers** view ([the window's guide](structure-loads-window.md#shared-towers-offline-working-set)). Since 2026-11-25 each is also **checked on every line's loads** by the window's own structure check: the Usage view's cases *…, every line (shared towers)*, the governing usage the larger of this line's own and every line's ([the window's guide](structure-loads-window.md#the-usage-of-a-shared-tower-on-every-lines-loads)). A shared tower outside your working set: NOT ALL CHECKED. No shared tower: said, nothing of other lines is missing. |
| Magnetic field | Since 2026-11-24 the lines whose wires come within **500 m** (the network's field distance) of the spans computed are **added**: each solved in the run's weather case with its own settings and wires, its field added by size at every profile point, given point and cut — the network's own selection and sources, so on your working set's spans the same field as step 2's *Magnetic field* (tested). *Other lines' current* gives their circuits without a current of their own. Spans of the read-only parts around your working set reach beyond the export: NOT ALL CHECKED ([the window's guide](magnetic-field.md#other-lines-on-an-offline-working-sets-file)). |
| Electric field | Since 2026-11-24 the lines whose wires come within **500 m** of the spans computed are **solved together** with this line (one system of charges over every line's wires and earth wires), the worst over their unknown phase angles taken (exact for one other line, a bound for more) at every profile point and given point — the network's own selection and system, so on your working set's spans the same highest value per span as `ohl network check-offline --check electric` (step 2's *Electric field*) on the same file (tested). Since 2026-11-25 also at every point of the **cuts** (each its own system) and in the **volumes** (a second set of surfaces with every line solved together, its run cut into stretches of 53 m, each its own system) ([the window's guide](electric-field.md#other-lines-on-an-offline-working-sets-file)). |
| A plugin's check (e.g. Distance between conductors) | A check whose declared reach needs neighbours gets this line only: the lines it would reach are named, NOT ALL CHECKED. |

**They may be stale** (said in orange in each window): the file holds
the neighbours **as of its export** and knows nothing of the network
after it. When OHL-Design wrote the file, the window also says whether
something changed **while** it was written — *STALE already when
exported: N object(s) … changed on the network while the file was
written* (in red), or *Nothing changed on the network while the file was
written*. A file written by `ohl network export-working-set` does not
know it (said). Bringing the work back (step 4) lists what changed
since.

**NOT ALL CHECKED** (in red, and the verdict never says *every rule
met* then): neighbours you may not see were left out of the export
(only counted; those of your own line are said for the rules between its
wires too, since 2027-01-01, and with them the objects also on a route
that is not in the file and has parameters or library releases of its
own); a rule reaching farther than the export's reach (export
again with a larger reach, or check on the network); a neighbour line
that does not solve; a neighbour's wire library that could not be read;
a rule to other lines across weather cases (case pairs: not in this
window); **a neighbour on routes of several
[library versions](library-editors.md)** (since 2026-12-31, in step 2's checks
too): a section on two routes that hold different versions of its wire, a
structure on two that hold different versions of its type or strings. The file
holds one version for each, another may be worse: run the same check on the
network. (A neighbour whose routes hold one version is checked with it, as on
the network.) A file exported before that date holds the line's versions alone
and does not tell of others: this is said for every other line in it until you
export again.

**Good to know**:

- The neighbours are read once when the file opens; nothing about them
  changes while you work offline (they are read-only).
- What the server said of the export is kept in the file as an
  application setting (`app.offline_export`): not part of the line, not
  in its revisions, not in a bundle.
- On a network's working set while joined, the check windows still say
  that its neighbours are not pulled in (run the check on the network).

## The Import bundle window

![The Import bundle window: its user guide button, the bundle file named with its branch main, its revisions and its last revision, the field "as branch" holding "main (imported 1)", and the buttons Import and Cancel](../images/user-guide/import-bundle.png)

**What it does**: reads a **bundle** — a branch's committed
revisions and their contents, written by **Versions › Offline copy ›
Export line as bundle…** in another copy of the project (or by `ohl
project bundle --export`) — into this project file, as a branch of
the name you choose. It is for **project files** carried between copies,
not for a network (the network's steps are the Offline working set
window's, above). Built, in active development (not approved yet).

**How to use it**:

1. In the other copy: commit, then **Versions › Offline copy › Export
   line as bundle…** (uncommitted changes are not in the bundle; the
   status line says so).
2. Here: **Versions › Offline copy › Import bundle…** and pick the file
   (`.json`; any name is read). The window opens on it; a file that is
   not a bundle is said in the status line (*not a bundle*), and no
   window opens.
3. Check the name under **as branch**, then **Import**. The report
   says what was added.
4. Take its changes into the line you work on: **Versions › This branch › Bring in
   changes…**, from the imported line ([Branches](project-lines.md)).

**The window**, top to bottom:

| Control or line | Unit | Default | What it does — what changes |
|---|---|---|---|
| **Import bundle: user guide ↗** | | | Opens this section. |
| **✕** (top right) | | | Closes the window; nothing is imported. |
| *FILE: branch NAME with N revision(s), up to REVISION.* | | | What the bundle holds: its branch, how many revisions, its last one. |
| **as branch** | text | the name of the bundle's branch; when that is the branch you work on, the first free *NAME (imported K)* | The branch the bundle's revisions end on here. **A new name** makes a new branch at the bundle's last revision. **The name of a branch of this project** moves that branch forward to it — only when its last revision is in the bundle's history. |
| **Import** | | | Imports (greyed while the name is empty). The bundle's contents are checked against their hashes first; then everything is written, or nothing. |
| **Cancel** | | | Closes the window; nothing changes. |
| The report (a box that scrolls) | | | *Branch NAME made at revision REVISION* (or *moved forward to*), *(the bundle of line B)*, how many revisions were new and how many the project had already, how long it took, and that **the line you work on is not changed**. Refused: the reason in red, with **Back** (to try another name) and **Close**. |

**What is kept, and what can be lost — nothing here overwrites work**:

- **The line you work on is never moved** by an import (*"NAME" is the
  current branch: import under another name and merge it*); its default
  name avoids it.
- **A line is only moved forward**: refused when it has revisions the
  bundle lacks (*import under another name and merge*), when it has
  uncommitted changes (*import under another name and bring it in*), or
  when the name is a tag. Your work there stays as it was.
- A bundle whose contents do not match their hashes is refused whole
  (*does not match its hash*).
- **Who may**: designers and admins ([Roles](server.md#the-roles-page));
  for a viewer the entry is greyed (*Read-only: designers and admins
  import*). On a project **joined on a server** it is greyed too: the
  bundle is imported into the server's project file with `ohl project
  bundle`, then everyone has it.
- Nothing is computed here: no theory page. The same on the command
  line: [Offline work](versions.md#offline-work).
