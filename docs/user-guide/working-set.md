# Working sets on a network

*Built 2026-11-19 (a network's server, phase 6); in active development, not
approved yet.*

A network's server keeps every line of a network in one database
([server mode](server.md#a-networks-server-in-active-development)). In
OHL-Design you do not open a whole network: you pick a **working set** —
what you work on — and the rest around it is drawn as **context**,
read-only. The desktop's project file stays as it is: your working set is
kept on your computer as an ordinary `.ohl` file holding a part of a line.

## Picking a working set

**File › Connect to…**: paste the invitation the network's administrator
gave you, give your user name and connect — or sign in with your
organisation's account when the network offers it
([the Connect to… window](connect.md#the-connect-to-window)). The **Pick a
working set** window then lists your saved working sets (if any) and lets
you pick a new one on one line (model) of the network:

### The Pick a working set window

![The Pick a working set window: its user guide button; Your saved working sets with "north part", Open and Delete; A new working set on line L001 by Station range of route L001, 24 structures along 7130 m, from station 2500 m to 4000 m; Show; the answer — 10 structures, 30 sections, 12 jumpers, 0 spacers, 41 objects of context, route L001 stations 1860–4650 m; the Name "middle third" with Save and Open this working set; on the right the map with the route grey and the snapped stretch yellow](../images/user-guide/pick-a-working-set.png)

**What it does**: after you connected, picks what you work on — on one
line of the network — shows it as the server snaps it, saves it by name
and opens it. Built, in active development (not approved yet).

**How to use it**:

1. Choose the **Line**, then how to pick (**Whole routes**, **Station
   range**, **Structure to structure**, **Area**) and pick.
2. **Show**: the server answers what the picks hold (below the button,
   and yellow on the map).
3. Optionally type a **Name** and **Save** it (on the server, for you).
4. **Open this working set** (or **Open** beside a saved one): *the
   server writes the working set…*, then *receiving the working set: x
   of y MB*; it opens like a project.

**The window**, top to bottom, then the map:

| Control | Unit | Default | Range | What it does — what changes |
|---|---|---|---|---|
| **Pick a working set: user guide ↗** | | | | Opens this section. |
| **✕** (top right) | | | | Closes the window; nothing is opened or saved. Also while a working set is received: that ends, and nothing opens later. |
| **Your saved working sets**: a name, **Open**, **Delete** | | | | Only when you saved some. The name's hover says its line, its picks and when it was saved. **Open** opens it (the extent worked out again on the line as it is now). **Delete** removes the saved name and picks from the server **at once, without asking** — nothing of the line goes. |
| **Line** | — | none | the network's lines you may see: *CODE — NAME (N structures)* | The line (model) the working set is on; a working set is on one line. Choosing another clears what was ticked and the route. |
| **Whole routes** / **Station range** / **Structure to structure** / **Area** | — | Whole routes | | How you pick (below). |
| *Whole routes*: a tick per route, *NAME (ID)* | tick | none | the line's routes | Each ticked route comes whole. A click on a route on the map (within 12 pixels of it) ticks or unticks it too. |
| *Station range*: **Route**, **From station**, **to** | m | none, 0 m, 0 m | 0 m – the alignment's length | A stretch along the route's first alignment; the line above says *N structures along L m (alignment A)*. |
| *Structure to structure*: **Route**, **From structure**, **To structure** | — | none | the route's structures | The stretch between two structures of the route. |
| *Area*: *N corners clicked on the map*, **Clear** | — | none | 3 corners or more | Each click on the map adds a corner of a polygon (green); **Clear** starts again. What has a span inside it comes. |
| **Show** | | | | Asks the server what the picks hold ([below](#what-the-server-answers)). Greyed, with why in its hover, while the picks are not complete: *tick a route (in the list or on the map)*, *choose a route*, *choose both structures*, *click three corners or more on the map*. A change of the picks clears the answer: show again. |
| **Name** and **Save** | text | empty | | **Save** keeps these picks on the server under the name, for you (the extent is worked out again from them each time it is opened, on the line as it is then). Greyed until **Show** answered and a name is typed. The name also names the working set opened. |
| **Open this working set** | | | | Asks the server for it (your rights decide; a working set reaching something you may not see is refused, saying nothing of it). Greyed until **Show** answered. |
| The map (360 × 360 points) | | the whole network | | **Drag** to move, **scroll** to zoom. The chosen line's routes light grey (by their structures once read, else their outline), other lines' dark grey, ticked routes cyan, the answer of **Show** yellow, the area drawn green. |

#### What the server answers

A part of a route is
**always snapped out to whole tension sections**: every section with a
span in the range (or the area) comes whole, with the structures it hangs
on, because a section is solved whole. The window says how many
structures, sections, jumpers and spacers the working set holds, how many
objects come with it as context (read-only), and, for each route, the
stations it really covers ("snapped out … stations 1860–4650 m") — drawn
yellow on the map. Other sections hanging on those structures with no
span in the range (circuits straining elsewhere) are not in it but come
with it as context, read-only (the notes say how many): so each structure
of the working set carries all its wires, and its sections solve as they
do on the whole line ([ADR-0013](../adr/0013-country-server.md)).

**The routes it meets** (2026-12-12, built, in active development, not
approved yet): every section of another route within the network's
**perimeter** — 100 m by default (a network admin's setting
`perimeter_m`, [on the command line](network-commands.md#operations-phase-13))
— of your structures and spans comes too, whole and read-only, with
what solving it reads: where your route crosses or runs beside another,
that route's section is there in full, beyond the meeting point, solved
under its own route's parameters. A note says how many sections and
which routes were met. If you may not see all of them, none comes (the
note says how many objects were left out, never which). Your wires
may then hang otherwise than on the whole line, **not on the safe side**:
where a jumper joins your wires to theirs, its load and their pull are
missing, and a clearance can come out too large. Have the checks run on
the network's server, on the whole line, for such a route.

**Routes not in your working set, with parameters or library releases of
their own** (2027-01-01, built, in active development, not approved yet):
a section, a jumper or a structure of yours can also lie on another
route, on the towers the two share. If that route has other parameters
or is pinned to other library releases than yours, the network's server
checks the object under both. A working set with its perimeter does so,
too. Where the perimeter is left out, it reads the object as your own
routes have it alone, **not on the safe side** (the other wire may be
heavier and hang lower). The note says how many objects this is, never
which route or release. Add the other route to the working set if you may
see it; else have the checks run on the network's server. While you are
connected, the number is kept true: it is told again when somebody changes
that route's parameters or releases.

Both notes stand in red under what you picked, and again in the
[Working set window](#the-working-set-window) when the set opens.

**What is kept, and what can be lost**: the working set is written to a
file of OHL-Design's own folder of joined projects (one per server
address, user name and line), **replaced each time a working set of that
line is opened**. A file worked on offline (File › Open) — or one that
cannot be told apart — is first **kept beside it under a dated name**
and said ([A joined copy kept before it is replaced](server.md#a-joined-copy-kept-before-it-is-replaced)).
To work offline, export it instead ([Offline working sets](offline-working-set.md)):
its work comes back as a bundle.

## Working in it

The working set opens like a project: every table, check and drawing works
on it as on a project file. What came with it as context (the other
sections and jumpers on its structures, another route's section ending at
a jumper, the alignments within 500 m, the structures tied to its routes'
alignments) is in the line too but **cannot be edited** in it.

- **Edits go to the server**: your rights decide each object it changes
  (as it was and as it is; [rights](server.md#rights-on-a-network-phase-7-in-active-development)),
  the line validates them where they change, then the server sends back
  the rows that changed and your working set takes them, like any edit.
  Others' edits touching your working set arrive the same way, with who
  made them in the status bar. Deleting or renaming is decided by the
  server on the whole line.
- **What you may see can change while you work** (2026-12-29, built, in
  active development, not approved yet): somebody moves a structure to
  another route, or out of the part or region you have rights on. It then
  leaves your working set with that change, and everything on it with it
  (its sections, their jumpers and spacers). The status bar says how many
  objects went, in one line; the
  [Working set window](#the-working-set-window) says the rest. This is
  **not on the safe side**: your checks no longer hold them, so a load or a
  clearance near them may be missing — have the checks run on the network's
  server, on the whole line. Moved back, they come again, as they are then.
  If something of the perimeter goes out of your sight, the whole perimeter
  goes, as when you open the set.
- **An edit on its way to something just taken out** (by such a change, or
  deleted by somebody) is refused, and OHL-Design names it: "structure T12:
  not in your working set any more". Your other edits stand.
- **The context** around the camera (about 5 km across, tiles of 1 024 m)
  is drawn grey in the 3D view and the plan (layer **Context (network, a
  drawing)**): other lines' structures as sticks, their wires, their
  routes and names. The wires are **a drawing, never a result**: each
  section solved alone in the network's context case (15 °C, no wind, a
  network setting) — no jumper loads, no coupled assemblies, no
  flexibility. They are never listed in a table and never used by a
  check. A tile is asked again when someone's edit touched it.
- **File › Working set…** shows what you work on, the routes of the same
  line you may add, and saves it by name ([below](#the-working-set-window)).

If the connection is lost, the working set stays readable; join again to
edit. Joining again with the same working set sends only what changed
meanwhile (your file says what it holds; the server compares).

### The Working set window

![The Working set window: its user guide button, the line and the route picked, the grey note on edits, context and checks, the context's tiles kept, Add a route (the example line has no other route), and Save as with its empty name and Save greyed](../images/user-guide/working-set-window.png)

**What it does**: what you work on while joined to a network, a route of
the same line added, the working set saved by name; and, when the
connection was lost, **Join again**. File › **Working set…** (only while
joined to a network); it opens by itself when you join, and when the
connection is lost. Built, in active development (not approved yet).

**The window**, top to bottom:

| Control or line | What it shows or does |
|---|---|
| **Working set: user guide ↗** | Opens this section. |
| **▼** and **✕** (title bar) | **▼** folds the window to its title; **✕** closes it — the working set stays open and joined; File › Working set… shows it again, and a lost connection opens it by itself. |
| *disconnected: WHY* and **Join again** | Only when the connection was lost: your working set is read-only. **Join again** joins the network with the same working set (with your organisation's sign-in, renewed when older than 50 minutes; [Signing in](sign-in.md)); only what changed meanwhile comes — your file is kept, the server sends the differences. *joining again…* while it runs. |
| *Line CODE* and a line per pick | What the working set holds, as the server follows it (*route L001*, *stations …*, *area …*). |
| The grey note | Edits go to the server and come back as rows; the grey context is a drawing, never a result and never used by a check. The check windows here run on what the working set holds (each structure with all its wires) and **do not pull in neighbours beyond it** — other lines' wires within a clearance's reach, other lines' sections on a shared tower, the lines within the field distance: such a result says **NOT ALL CHECKED** and what it left out. The network's own checks, asked of its server, pull them in ([Checks on a working set](#checks-on-a-working-set)). |
| *context: N tiles kept (x MB)* | How much of the context around the camera is kept in memory. |
| **Add a route**: *ROUTE (line LINE)*, *, in view*, **Add this route** | The routes of the network not in your working set: those of your line, and those of other lines drawn in the view (*in view*). **Add this route** adds a route of your line: it comes, caught up with everyone's edits, and nothing else of your working set changes. Greyed for another line's route: *A working set is on one line: open that line's own working set (File › Connect to…)*. |
| **Save as** (a name) and **Save** | Saves the working set as it is now under that name on the server, for you (it is then in **Your saved working sets** of the Pick a working set window). Greyed while the name is empty. |
| *Not on the safe side: N object(s) taken from your working set …* (2026-12-29) | A change by somebody put objects of your set where you have no access ([what happens then](#working-in-it)): a short line in red; a click on it opens the long text. Several stand under the heading *Not on the safe side*, the newest first, with **Open all** and **Copy all** (the last five are kept until you join again). The same for a perimeter that is gone, and, since 2027-01-01, for what was left out, or is read without a route that is not in the set, when the set opened or a route was added. |
| A grey or red line | The server's last answer to this window (a refusal in red). |

**What is kept, and what can be lost**:

- **Your edits are on the server once it confirmed them** — you see an
  edit only then. When the connection drops, an edit the server had not
  confirmed is not in your working set: after **Join again**, look, and
  make it again if it is missing.
- While disconnected nobody reserves your working set: others may change
  it; **Join again** brings their changes in. Nothing is merged by hand
  here — the server's rows replace what your file held for those objects.
- Closing the window keeps the connection; File › **Leave the server**
  ends it.

## Checks on a working set

*Phase 10, built 2026-11-20, in active development, not approved yet.*

A check run in OHL-Design on the working set reads what your file holds.
Where that is not enough — the clearances between wires (other lines'
wires, this line's beyond the working set), the structure loads (other
lines' sections on a shared tower), a plugin's check that declares no
reach — its result starts with **NOT ALL CHECKED** and says what was not
pulled in: it is never a pass because nothing was there. The network's
server runs these checks with their neighbours pulled in
([server mode](server.md#checks-with-their-neighbours-phase-10-in-active-development));
a result it sends is marked stale in your file when what it used changes.

## A branch over your working set

On a network you can keep your work apart from main in a branch over your
working set's routes, shared with a team if you like, and merge it back
when it is ready — see
[Branches over a working set](server.md#branches-over-a-working-set-phase-11-in-active-development)
(made through the server's protocol, or from offline work brought back as
a bundle; merged on [the Routes page](versions.md#the-routes-page-on-a-network)).

## Offline: take it with you

*Phase 12, built 2026-11-20, in active development, not approved yet.*
You can export your working set as a project file to work on with no
connection — with its read-only neighbours, so that the network's checks
can run on it offline — and bring the work back onto a branch:
[Offline working sets](server.md#offline-working-sets-phase-12-in-active-development)
(in OHL-Design: Versions › Offline copy, [Offline working
sets in OHL-Design](offline-working-set.md); or on the command line).

**Chosen routes, and the work back as branches** (2026-12-12, built, in
active development, not approved yet): `ohl network export-routes`
writes chosen routes whole, with the routes they meet within the
perimeter read-only, and records the export with the routes' revisions.
Work on the file in OHL-Design as on any project — on main or on
branches of your own — then `ohl network import-branches` brings each branch changed back as a **new branch over those routes**, named after the file and the branch (`work-main`,
`work-phase-2`), from the state you exported; its page shows *What this
branch changes* against main, and it is submitted, approved and merged
[on the Routes page](versions.md#the-routes-page-on-a-network). Objects you added under an id the model
already has are renamed (`BRANCH-id`); library files and read-only
objects you changed are left out; each is listed. A line brought back
already is refused (its branch named); commit more and bring it back
again for a further branch ([on the command
line](network-commands.md#offline-working-sets-phase-12), or since 2026-12-25
in OHL-Design's [Offline working set
window](offline-working-set.md#the-offline-working-set-window), for a working
set's file as for one of chosen routes).

## What is not there yet

OHL-Design's check windows asking the network for the checks with their
neighbours (the server answers them through its protocol; the windows
still run on your file and say what they did not pull in). What you may
pick, see and edit follows your rights (phase 7: a working set reaching
something you may not see is refused, saying nothing of it). On main, the
rights decide each edit, and the rules of [towers shared by several
routes](shared-towers.md) (other routes refused, stale marks) apply to
your edits there too (since 2026-11-20), as on a branch over your
working set and when it is merged. Point clouds, terrain and backgrounds are
not served by the network yet (so clearances to the ground and to points
are not checked on the network); a working set is on one line.
