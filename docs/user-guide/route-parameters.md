# Parameters per route

*Built, in active development (not approved yet).* A line's routes may
each carry **parameters of their own** — the criteria their sections are
solved and checked under: **Creep-Stretch**, the **bimetallic conductor
model**, the **calculation options** (with the calculation level), the
**default values** and the **electrical settings**. A route without its
own takes the line's, so a line of before solves as it did. This is the
first part of C3 of the one country-wide model (roadmap O17): a model of a
whole network holds routes designed under different criteria.

## Parameters per route

**Project › Criteria › Parameters per route…** lists the line's routes, each
with what it takes:

![The Parameters per route window on the example line: its user guide button and what it does; route main taking the line's, with the list a copy of the line's and the button Give it its own; route branch carrying its own, Calculation options differing from the line's, with the button Take the line's](../images/settings/route-parameters-1.png)

- **the line's** — the route takes the line's criteria (every route of a
  line of before);
- **its own** — it carries a set of its own, and the window says which of
  the five differ from the line's ("its own: Calculation options differ";
  "its own (as the line's)" while none does).

A route taking the line's shows a list **a copy of the line's** / **a copy
of route X's** and **Give it its own**: the route then carries a copy of
the set chosen — nothing is copied without that choice (decided
2026-12-10). A route carrying its own shows **Take the line's**, which
drops its set. Each is one command (Edit › Undo takes it back); the
sections of the route are solved again.

**To change a route's own parameters:** tick that one route in Versions ›
Working on… (see [Working on chosen routes](working-on.md)), then the windows of
**Project › Criteria** (Creep-Stretch…, Bimetallic conductor model…,
Calculation options…, Default values…) and Checks › Electrical › Line
parameters' settings edit **that route's** set; their first line says so
("For route B (its own parameters…)"). Working on every route, or on a
route taking the line's, they edit the line's ("For the line: every route
without parameters of its own").

**Creep-Stretch of a route** names cases of the project's weather cases. Its
wires after creep or load are solved in the weather of **those** cases (since
2026-12-23; before, in that of the line's, which could make their sags too
small: compute the results of such routes again). A case the project does not
have is said when the project is opened, and by the command line. Merging
weather cases that are the same renames them in the routes' sets too.

**Stringing charts, the Sagging panel, sagging to limits, the thermal rating,
clipping in and the wire fit** take the route's parameters too (since
2026-12-23; before, the line's). For a line with parameters per route, make
charts from before again; a section clipped in before keeps the lengths it was
given then: put it back in the blocks and clip it in again.

## Which parameters a section takes

A section takes the parameters of the **routes all its structures share**
(a structure on no route left out): a section along route A, ending at a
tower A shares with B, is A's alone. Where its structures share no route
(a section from one route's towers into another's), it takes **every**
route its structures are on; a section on no route takes the line's.

A section whose routes carry **different** parameters — or a section
solved together with a section of another route's set (a shared
assembly, a spacer, a jumper; at calculation levels 3 and 4 the towers
they share) — is solved **under each** set (decided 2026-12-09: "it
should take the safe side option by default"). It is drawn under its
**own routes'** set (where its own routes carry several: the line's
first, then the routes' in their order), and:

- The **thermal rating** rates it under each set and keeps the worst: the
  hottest temperature, the lowest limit of the clearances, the least ampacity,
  named with its set (since 2027-01-01;
  [Thermal rating](thermal-rating.md#a-section-on-routes-of-different-parameters)).
- The **internal clearances** measure every conductor, string and fitting under
  each set, and the jumpers in every combination of the sets at their two ends.
  Of each part the worst is kept, and the weather case says its set (since
  2027-01-01; before, the first route's alone: **run this check again**;
  [Internal clearances](internal-clearances.md#what-is-conservative-and-what-is-not)).
- The **vertical and radial clearances**, the **danger trees**, the **safety
  volumes**, the isoclearance lines and the right of way (`ohl clearance row`)
  take its wire under each set, and the jumpers in every combination. The nearest is
  kept, and its weather case says its set (since 2027-01-01; before, the first
  route's alone: **run these checks again**;
  [theory](../theory/route-parameters.md#the-zones-the-trees-and-the-safety-volumes-under-every-set)).
- **Wire clearances** check it again under each other set, against the
  line's other wires as targets: its findings under each are listed
  ("… (under route B's parameters)"), the worst governs, said in the
  notes. Two wires are also checked **each under a set of its own**, in every
  combination their routes give ("… (each wire under a set of its own)", since
  2026-12-25; the weather case then says which wire is under which): the two
  can come nearest to each other there. On the command line such a result is
  named as a pair of cases is, "ice × ice, under route B's parameters": the
  first wire as drawn, the second under B's. The **jumpers** hang under their own
  route's parameters too (since 2026-12-29; before, under the line's in the
  wire clearances, the clearance zones, the safety volumes and in the checks of
  the command line: **run these checks again** on a line whose routes carry another angle or
  stiffness for the jumpers, or another law for the oblique wind). Properties, the
  Jumpers table (the cell's hover) and the jumper's window show the stiffness and angles a
  jumper is solved with and whose they are ("route B's parameters");
- the **structure loads** (Compute structure loads) compute each
  structure where such a section hangs again under each other set of its
  routes (every such section under it), and keep the **larger usage**,
  with its loads; the structure's notes name the set that governs it
  ("Parameters per route: under route B's parameters — the larger
  usage, kept") and say the other's usage. A **jumper's own load** (on a
  string that holds it, a post or a point without a section) is taken with the
  parameters of its route, and with **each** of the two where it joins wires of
  two routes, the worse kept and named (since 2026-12-28; before, the
  line's: compute the loads of such lines again). Where several such sections
  hang at one structure, each is also taken **under a set of its own**, in every
  combination ("under the line's parameters (S1) and route B's parameters
  (S2)", since 2026-12-25), and the worst is kept in the same way. At most 64
  combinations per structure and load case; above, the result says **NOT ALL
  CHECKED** with their number. Sections that are solved together (a common
  assembly, a spacer, a jumper that pulls on them), and all of them at
  calculation levels 3 and 4, take one set at a time: the results say so, **NOT
  ON THE SAFE SIDE**, with what makes it safe. **OHL-Structure** gets each set and
  each combination as a library case of its own, named with it. **What it costs:**
  the loads are computed once more for each other set, so two sets take two to
  three times as long. Seconds on the routes you work on; on a whole country of 12 000
  structures minutes per load case (about a minute with one set, 1½ to 4 with two,
  [measured](../development/performance.md#several-versions-of-wires-and-towers-on-a-country-2026-12-27)):
  tick the routes you need in **Versions › Working on…** first;
- the **wire tensions** and **sagging to the limits** take a section under every
  set of its own routes (since 2026-12-30; before, under its own routes' first one only: **run the
  check again** on a line with such sections). Each row keeps the largest
  share of what is allowed and names its parameters: the column **Parameters** of
  the window, `parameters` in the CSV file, "under route B's parameters" in what
  `ohl tensions` writes and in the reports. Where a section is joined to one of another
  route's parameters by an assembly, a spacer or a jumper (at calculation levels 3
  and 4 also through a structure), the two are taken under one set at a time: the
  results say so, **NOT ON THE SAFE SIDE**;
- the **string check** takes the strings and posts of a section under every set of
  its own routes in the same way (since 2026-12-31; before, under the first one
  only: **run the check again** on a line with such sections): of each limit the
  worst is kept and its parameters named, in the column **Parameters**, in the CSV
  file, in what `ohl strings` writes and in the usage report. Two joined sections
  of different sets are taken under one at a time there too, **NOT ON THE SAFE
  SIDE**;
- it takes a jumper on a **fixed post insulator** under the
  parameters of its route, and where its two ends are on routes of different
  parameters under each, the largest usage kept (at most 64 combinations per post; above, the result
  says **NOT ALL CHECKED** and names the post); the notes name these posts
  (since 2026-12-29; before, under the line's: **run the string check again** on a line
  whose routes carry another angle, stiffness or way of loading for the jumpers and
  that has jumpers on fixed posts);
- the **electric and magnetic fields** are computed as before and again
  under each other set of the routes (the line preferring that set: its
  wires where its routes carry it, its **electrical settings** for every
  span; the weather case solved again for it), and keep, per span, cut
  and volume (and per given point), the **largest** of the field as
  before and under each set of the span's own routes; the results' notes
  name the outputs taken under another set. A run costs one more solve
  and field computation per set. They still say, **NOT ON THE SAFE
  SIDE**, where routes of different electrical settings may both reach a
  span (each computation takes one set's settings for every span) and
  where a section is solved together with one of another route's set
  (its wires taken under its own routes' sets only), with what is left
  out, why it can be unsafe and what makes it safe;
- the **Clearances** and **Clearance zones** windows take their own
  settings among the default values — the wind step, the vertical band
  and the search margin, the zones' width and depth — as the **finest**
  of the sets of the sections they check (the smallest wind step and
  depth, the largest band, margin and width: conservative), and say
  which in their notes.

The wire tensions and the string check are the same in OHL-Design and on the command line; the wire
clearances and the structure loads there and in a network's checks (since 2026-12-24; before, the last
two took the first route's parameters only: make those results of such lines
again).

Every other result takes each section's drawn shape — its own routes'
set's; a check says so, **NOT ON THE SAFE SIDE**, where a section is on
routes of different parameters. Each set is solved only on its part of the line (the sections it
governs and what solving them reads), so a line of many sets costs about
what one set costs.
The theory: [Parameters per route](../theory/route-parameters.md).

## The file

A line whose routes carry their own parameters is written as line file
**version 28** (an older OpenOHL refuses it rather than solve those
sections under the line's criteria); every other line is written as
before ([data model](../development/data-model.md#route-alignment-and-alignmentpoint-routers)).
On a network the parameters are part of the route (its history keeps
them), and a network admin may **lock** a parameter for the whole network
(`ohl network rights lock-parameter NAME`, `--unlock` to take it back):
a route's own may then not differ from the model's on it, except when a
network admin changes it ([network commands](network-commands.md)).
When a network admin changes a locked parameter on the model (Project ›
Criteria with no route worked on), every route carrying its own
parameters takes the new value of that parameter in the same command —
one entry in the history, one undo — and keeps its other parameters.
