# Working on chosen routes

*View › Working on. One route since 2026-11-01 (View › Work on route);
several routes, the counts of what is left out, the other routes hidden,
and the calculations reading what is near built 2026-12-10 (O17,
Versions per route, phase W); only the routes ticked calculated for the
views, and the route a large project opens on, built 2026-12-16; in active
development, not approved yet.*

A line of many routes — on a network, one model of a whole country —
holds far more than you work on at once. **View › Working on** picks the
routes you work on: the lists show their objects only, the calculations
run on their objects only, the views calculate their wires only, and the
rest is drawn faded (or hidden), not calculated. On a large network this is
what makes opening, a change of weather case and every edit quick. It is
yours: remembered on this computer for each project, never written to the
project nor sent to a server.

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
| made no choice, or never opened it | your **working set** kept in the project ([View › Editable routes](shared-towers.md#your-working-set)), if you have one; else the project's **first route** with wires |

In the last case the status bar says it, until you choose: **Working on
route X of 154: View › Working on**. A smaller project opens on every
route, as before.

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

- A branch's covered routes as the default choice: branches over routes
  are R2 of [Versions per route](../roadmap.md); until then you pick.
- On a network, the working set you joined with (File › Join a network)
  is what your file holds; **Working on** picks among its routes. The
  network's server already checks a working set of routes with the other
  routes within reach ([Checks on a working set](working-set.md#checks-on-a-working-set)).
- At calculation levels 3 and 4 the structure loads still solve the whole
  line (above).
- One window for the branches and the routes you work on, in place of this
  menu, Editable routes and Versions › Branches…, is
  [planned](../roadmap.md).
