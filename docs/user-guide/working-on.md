# Working on chosen routes

*Versions › Working on… and View › Working on. One route since 2026-11-01 (View › Work on route);
several routes, the counts of what is left out, the other routes hidden,
and the calculations reading what is near built 2026-12-10 (O17,
Versions per route, phase W); only the routes ticked calculated for the
views, and the route a large project opens on, built 2026-12-16; one window for the branch
and its routes, one tick for calculated and edited, built 2026-12-17
([O51](../roadmap.md)); in active development, not approved yet.*

A line of many routes — on a network, one model of a whole country —
holds far more than you work on at once. **Versions › Working on…** picks
the branch and the routes you work on: the lists show their objects only, the calculations
run on their objects only, the views calculate their wires only, and the
rest is drawn faded (or hidden), not calculated. On a large network this is
what makes opening, a change of weather case and every edit quick. It is
yours: the ticks are remembered on this computer for each project and each
branch; the routes you edit are kept in the project under your name.

## The window

**Versions › Working on…** Left the branches, right the routes of the branch
chosen. **Nothing happens before Apply**: no calculation, no change of
branch, nothing written. **Cancel**, Escape and the window's cross leave
everything as it was.

![Versions › Working on… on an invented network of 154 routes: left the branch main (now, every route, 1 not committed) and four others, each with "show too" and a … button; right "Routes of main" with the search, All, None, Invert and Ticked only, and the routes with their voltages and pylons, twelve ticked, one with Mark up to date; below "Hide the other routes"; at the foot "12 of 154 routes calculated" and the pylons, Apply and Cancel](../images/user-guide/working-on-window.png)

1. **Choose the branch** (left, the round mark). Your edits go to it.
2. **Tick its routes** (right). A tick means: the route is **calculated**, and
   **you can edit it**.
3. Look at the foot: how many routes and pylons are calculated.
4. **Apply.**

| Control | What it does |
|---|---|
| Round mark, left | The branch you work on. Under its name: *now* (you work on it), the routes it covers, its state when it is not open, who made it, *not committed* when it holds changes not committed. |
| **show too** | Draws the branch beside the one you work on (which is always drawn), in its colour, calculated for the same routes. |
| **…** | **Description…**, **Details…** (what a branch over routes changed, on the Routes page), **Rename…**, **Delete…** — each opens its own window with its own button; greyed out with the reason where you may not. |
| **Also branches to look at only** | Lists the branches you may not edit too (shown when there are some). |
| **Shown too: whole branches** | The branches shown too drawn whole; else only what differs. |
| **search** | A name, an id or a voltage (*380*). **All**, **None** and **Invert** act on the routes shown. |
| **Ticked only** | Lists the ticked routes only: your choice at one look. One you untick there stays in the list until you switch it off. Off whenever the window opens. |
| A tick, right | Calculated and edited. Press on a row and drag across others to give them the same tick; shift-click for a range. |
| A **lock** | You cannot edit this route here; point at the row for the reason. Ticked, it is calculated only. |
| **kV**, **pylons** | The voltages of the wires only this route carries (on a shared tower the other route's are left out); its pylons, a shared one counted on each of its routes. |
| **out of date**, **Mark up to date** | Somebody changed a tower this route shares ([shared towers](shared-towers.md)). Check the route again, then mark it: the mark goes with Apply. Only a ticked route can be marked. In a small window the button stands alone, in orange. |
| **Hide the other routes** | The routes not ticked are not drawn (else faded). |
| The foot | What is calculated, and how many of those routes you can edit where it is not all of them ("5 of 154 routes calculated, 2 of them editable"); what a change of branch leaves where. |

The window opens at about 70 % of the program's window and never larger than
it; drag its corner for another size. The two lists scroll on their own; the
foot stays in sight.

**Another branch, changes not committed.** They stay on the branch you leave,
not committed, and are there again when you come back. Nothing is committed
or lost by itself; the foot says it before Apply ("The 3 changes not
committed on main stay there").

**Each branch remembers its ticks** on this computer. A branch you never
ticked starts with every route if you worked on every route; a branch over
routes with the routes it covers; any other with the routes you worked on.

**Locks.** A route is locked when the branch does not cover it (it is read
from main), when the branch is somebody else's and gives you no right on it,
when the branch is protected and you are no admin, or when the project is open
read-only. On a server joined, the server decides each edit; the window
shows no locks there yet but for a viewer.

**An edit on a route you have not ticked** is not made. A short message says so
and offers **Work on this route too**: it ticks the route; then make the edit
again. It appears only where a tick helps; elsewhere the status bar says why
("not done: … not ticked in Versions › Working on…", "… not covered by branch
*name*").

**One branch and one route:** there is nothing to choose, and you need not
open the window.

### From the two older choices

Until 2026-12-17 the routes *calculated* (View › Working on, kept on this
computer) and the routes *edited* (View › Editable routes, kept in the
project) were chosen apart. Both are read as you left them. Where they differ
the foot says it ("Until now you edit only A: Apply makes the ticked routes
the ones you edit"); your first **Apply** makes them one. The routes edited
are still the project's [working set](shared-towers.md#your-working-set): one
set elsewhere since — on another computer, with `ohl project working-set` —
goes before the ticks of this computer at the next opening.

On a branch over routes the routes it covers are what can be edited, as
before. Of those, one you have not ticked is asked about before an edit
changes it.

![View › Working on: the note "The lists and calculations keep to the routes ticked; the rest is drawn faded, not calculated (yours only)" with its (?), the search field, All / None / Invert, "1 of 2 ticked", the routes Main route (main) ticked and Branch from the Y pylon T3 (branch) not, Hide the other routes, and the line "Route main: 5 of 7 structures, 2 of 3 sections and 0 of 0 jumpers worked on — the rest left out of the lists and calculations; the views calculate these routes only"](../images/user-guide/working-on-menu.png)

*The example line with its branch section starting at T6 (pictures of
this page), the main route ticked.*

## The menu

**View › Working on** (a menu that stays open while you tick):

| Control | Default | What it does — what changes |
|---|---|---|
| The note and its **(?)** | | What the choice does, in short; the (?) says it in full. |
| **search**, **All**, **None**, **Invert**, *n of m ticked* | | The searchable tick list of the line's routes (*NAME (ID)*), as in the check windows' scope menus: the buttons act on the routes the search shows. |
| A tick per route | every route (all ticked) | The routes worked on. **None** then a tick: one route. Every route ticked: the whole line; kept as your choice, also at the next opening. None ticked: the whole line too on a smaller line; on a [large](#which-routes-a-large-project-opens-on) one the routes before stay until you tick one (said), so that the whole network is not calculated in between. A route not ticked that has a tower in common with one ticked (a junction) still has that tower in the lists: a tower is on every route it serves. |
| **Hide the other routes** | off | The routes not ticked are not drawn in the 3D view and the plan (otherwise faded grey). Their wires are still read by the checks that need what is near (below). |
| *Route A: n of N structures, … worked on* | | What the choice keeps and what it leaves out of the lists and calculations, counted. *Every route worked on: nothing left out* without a choice. |

With one route chosen the profile shows it; with several, the first.

## The lists

The **tables** (Project › Terrain, Project › Structures, Project › Sections) list
the routes' rows only: structures, strings, wire points, sections,
jumpers, spacers, span objects, alignments and their points, and the
systems, circuits and conductor paths with a section on them. The
libraries, the routes and the weather cases stay whole. A note in orange
above the table says it and **how many rows it leaves out** ("Working on
route main: its rows only — 2 rows of other routes left out").

| Every route (before) | Route *main* worked on (after) |
|---|---|
| ![The Structures table with every structure T1–T7](../images/user-guide/working-on-table-before.png) | ![The Structures table with T1–T5 only (T3, the junction, on both routes) and the orange note: Working on route main: its rows only — 2 rows of other routes left out](../images/user-guide/working-on-table-after.png) |

The **check windows'** scope menus (circuits, routes and alignments,
sections; the safety volumes' systems, circuits and spans; the fields'
spans and systems) offer what is on the routes worked on; the line under
them says so ("kept to route main (View › Working on: 2 of 3 sections;
what is ticked outside it is kept, not run)"). What you ticked outside
them is kept and comes back with **All**.

## The views

| Every route (before) | Route *main* worked on: the others faded | … and hidden |
|---|---|---|
| ![The plan with both routes drawn: the branch's wire from T6 to T7 in red, its structures white](../images/user-guide/working-on-plan-before.png) | ![The plan with the branch's wire and structures T6 and T7 faded grey over its alignment](../images/user-guide/working-on-plan-after.png) | ![The plan with the branch's wire, structures and names not drawn: only its alignment is left](../images/user-guide/working-on-plan-hidden.png) |

The 3D view and the plan draw the other routes' structures, wires and
jumpers faded grey, or not at all with **Hide the other routes** (nor
their names in the plan, nor can they be clicked; a selected object is
still drawn in the plan). The alignments stay drawn. Hidden draws fewer
primitives; on a very large line the views and some tables still take
seconds (measured in [performance](../development/performance.md#working-on-chosen-routes-phase-w-2026-12-10)).

## What the views calculate

With routes ticked, the weather cases drawn are solved for **those routes
only** — at the opening, at a change of weather case, after an edit and in
the background — with everything their results depend on: every section at
the ends of their jumpers, held by a spacer or a shared assembly with one
of theirs, or pulled by a jumper, of whatever route. **The results are the
whole line's, to the bit** ([theory](../theory/scoped-checks.md#what-the-views-calculate-with-routes-ticked)).
Ticking a route more solves what it adds; going back solves nothing.

The other routes' wires have **no result**. They are drawn faded and thin
from their stringing data — the sag of their stringing tension, catenary
constant or sag at the stringing temperature; a straight line where that
needs a calculation —, their jumpers not at all. Wherever a value of theirs
is asked for it reads **not calculated: not worked on**, and how to change
it: in the plan on hover, in the properties, in a measurement, above the
profile and a cross-section (how many wires crossing it are not in it), in
a tower's strings whose weight comes from such a section.

![Route main worked on, a span of the branch selected: it is highlighted in the plan as drawn from its stringing data; its properties say in orange "S3 not calculated: not worked on: tick its route in View › Working on", every weather case below reads "not calc."; the Model page says "Calculated: the routes worked on (2 of 3 sections)"; the status bar "Working on route main of 2: View › Working on"](../images/user-guide/working-on-not-calculated.png)

**Nothing takes them for calculated.** A check, a sheet or plan, a report,
an export and a plugin solve what they cover themselves, whatever is
ticked; one that needs the whole line calculates it first — a sheet's
preview says *the weather case … is being solved* until then. Once a check
has calculated a whole case, the other routes are drawn from it, until the
next edit.

What still calculates every route, said where you choose it:

- the case **Each section's own case** (View › Display weather cases) and
  the structures' [reference state](structure-loads-window.md): the towers
  couple all sections;
- the [lines on the ground](lines-on-the-ground.md) measured from the
  **outermost conductor**: they follow every route's wires;
- the structure loads at calculation levels 3 and 4 (below).

A [branch shown beside](versions.md) the one worked on is calculated for
the same routes.

## Which routes a large project opens on

A project of **2 000 sections or more** does not open on every route
unless you chose so:

| You opened it on this computer before and … | It opens on |
|---|---|
| ticked routes | those |
| ticked every route (**All**) | every route |
| made no choice, or never opened it | the routes the branch covers, on a branch over routes; else your **working set** kept in the project ([shared towers](shared-towers.md#your-working-set)), if you have one; else the project's **first route** with wires |

In the last case the status bar says it, until you choose: **Working on
route X of 154: View › Working on**. A smaller project opens on every
route, as before — or on your working set, if it has one.

To hand over a project that opens on a route of your choosing, give the
user a working set ([`ohl project working-set`](project.md#a-working-set-from-the-command-line)).

## The calculations

Each calculation runs on the routes' objects only, and **each result
names the routes it covers** (its first note or line).

| Calculation | On the routes worked on | Read from the other routes, read-only |
|---|---|---|
| **Wire clearances** (Checks › Wire clearances) | the routes' sections and jumpers are checked | the other routes' sections whose wires can come within the rules' reach between this line's wires (the largest *reach in plan* of the rules, for every voltage of the line, up to the highest point): solved in every position checked and taken as **targets** — a finding between two of them is not reported. The report's neighbours lines say how many sections of which routes were read, or that none was within reach. A checked jumper's sections are solved with it. |
| **Vertical** and **Radial clearances**, **Vegetation** | the routes' sections | nothing: the ground and the points need no other wire (said) |
| **Structure loads** | the routes' structures | at calculation level 2: **every section hanging on them, of every route** — a tower shared with a route not worked on carries that route's wires too — solved with what solving them reads (their other structures, the jumpers and spacers between them, the alignments near); at levels 3 and 4 the whole line (flexible structures couple every section through the towers they share), said in the results |
| **Magnetic** and **Electric field** | the field at the routes' spans | every wire of the line within the distance modelled (*4 Model*): a circuit's field is over its whole length, whatever routes it runs on |
| The other checks | the routes' objects (their scope menus) | as they read today: a check that needs no other wire reads none |

**Kept on the safe side.** A check that needs what is near never looks
only at the routes chosen: a clearance to a line beside the route worked
on — another route of the same line — would otherwise be missed. The
results on the routes worked on are the **same, to the bit,** as the same
check on the whole line for those objects (tested on the example line and
measured on the synthetic country of 12 000 pylons). See the
[theory](../theory/scoped-checks.md#working-on-chosen-routes-on-the-desktop).

## Not there yet

- On a network, the working set you joined with (File › Join a network)
  is what your file holds; **Working on** picks among its routes. The
  network's server already checks a working set of routes with the other
  routes within reach ([Checks on a working set](working-set.md#checks-on-a-working-set)).
- At calculation levels 3 and 4 the structure loads still solve the whole
  line (above).
- Choosing at the opening of a large project, picking on the map and from
  a faded wire's menu, and the window on a joined network with the server's
  rights are [planned](../roadmap.md).
