# The foundations of every structure

One table for a whole line in OHL-Foundations: what each structure stands on, whether its
ground is confirmed, how its foundation came out last, and whether that still counts. Tick
structures and run them together.

Status: built, in active development (not approved yet).

![The table of an invented line with an invented design code: the head line that counts every structure, a row per structure with its foundation, its ground and how far away it was taken, the outcome or what changed since, how much is used and what governs, and the picked row in full](../images/foundations-app-line-table.png)

## Open the table from OHL-Design

Project › Structures › **Foundations of every structure…**

1. **Structures**: those of the routes worked on ([Working on…](working-on.md)), or every
   structure of the line. The window counts those without a foundation or a ground, and those
   whose ground is not confirmed.
2. **Load cases**: the line's own; nothing to choose. Each structure takes those of its groups,
   as when one structure is opened in OHL-Foundations. With routes worked on, only the wires on
   their structures are solved, those of other routes on a shared tower too, so the loads are the
   whole line's; at calculation level 3 or 4 the whole line is solved.
3. **Open the table** solves these load cases, writes the file of these structures and
   opens OHL-Foundations on it. The time beside the button is measured on the first load case
   while the window opens.

![The window of an invented line: which structures, how many have a foundation and a ground, the load cases, the time](../images/line-foundations.png)

| Control | What it does |
|---|---|
| **Those worked on**, **Every structure of the line** | Which structures the table has. Shown when only some routes are worked on; without that it is the whole line. |
| **Open the table** | Solves, writes, opens. One open already reads the new file by itself. Greyed: the reason is on hover. |
| **Show it again** | OHL-Foundations on the table written last, without solving. Only while the line is the same. |
| **Stop** | Nothing is written; the table before stays as it is. |

Which foundation and which ground a structure has, and whether the ground is confirmed, is
the line's: chosen in OHL-Design ([the structure's window](tools-structures.md#foundation-and-ground)),
for one structure opened in OHL-Foundations from there, or [here for the ticked
ones](#choose-for-the-ticked). While both programs are open the table follows, without solving
again: the loads do not depend on it.

Later the table opens without OHL-Design too: **File › Open recent**, or
`ohl-foundations NAME.line-structures.jsonl` (the file is in the folder of the structure types).

## In four steps

1. Choose the **Design code** every structure is checked by, or *None: calculate only*.
2. Tick structures: one by one, **Tick those shown**, or **Tick those to run**.
3. Look at the time and the memory beside **Run**, then press it. It never starts by itself.
4. Look at what is not kept, then at [what is open](#what-is-open); double-click a row to open that structure.

## The controls of the table

| Control | What it does |
|---|---|
| **1 Design code** | The same for every structure run. A result by another one counts no more. |
| **The feet give** | Every load case is solved on the foundation [giving in its ground](foundations-app.md#feet-that-give) too. Many times the time: see the estimate; on a slab, which gives as one body, about twice. Not for micropiles yet: those structures say so and have no result. |
| **The slope as a whole** | [The body of ground that slides first](foundations-app.md#the-slope-as-a-whole) is looked for at each structure too. The ground round each is the line's terrain, as it was when the table was opened, unless the ground's file gives a `surface`: another terrain makes these results out of date. Each may take four times its estimate, and longer where several are worked on side by side. While they are searched, the line beside **Stop** says how far each one is. What is wrong with a slope stands beside the outcome, *see the slope*: F below 1, worse with the foundation, not finished, or open. F itself is in the words and in the report. A result without it counts no more once this is ticked. |
| **2 Structures** | The filter: every structure; not kept, or failed; not run, or changed since; a limit exceeded, or something not checked; NOT ON THE SAFE SIDE, nothing else open; ground not confirmed; cannot be run; kept, nothing open. |
| **Search** | A text in the structure, its type, foundation, ground or the part that governs. |
| **Tick those shown**, **Tick those to run**, **Untick all** | The ticks for **Run** and [**For the ticked**](#choose-for-the-ticked). A structure ticked stays ticked when the filter hides it; the number on the button counts all. |
| **3 Run (n)** | Works out the ticked structures, a few at a time, each as [the Foundation panel](foundations-app.md#foundation) does. Beside it the time and the memory; the time is learnt from the longer runs on this computer. |
| **Stop** | What is done stays; the others keep what they had. |
| **4 Report…** | [The whole line in one page to print](#the-report). Beside it how long it gets. |
| **With the full report of the ticked ones (n)** | [The report of each ticked structure](#the-full-reports-behind-it) behind the table. |
| **Open this structure** | The structure in the panels, with its loads. The two names over the window lead back and forth; a run goes on meanwhile. |
| **For the ticked** | What they stand on: [below](#choose-for-the-ticked). |

A click on a column's head sorts by it, again the other way, a third time as in the line.

## Choose for the ticked

A foundation, a ground, and whether it is confirmed, for all ticked structures at once.

![The row For the ticked over the table of an invented line: a foundation and a ground picked, the ground confirmed, and the button with the number of structures it changes](../images/foundations-app-line-choose.png)

1. Tick the structures.
2. Pick the **Foundation**, the **Ground**, or both. *As it is* leaves each structure its own.
3. **Confirmed**: only after looking at each of them.
4. **Use for them (n)**. The number counts those that stand on something else now.

| Control | What it does |
|---|---|
| **Foundation**, **Ground** | Those in the folders `Foundations` and `Grounds` beside the structure types, by the `id` each file says; an id two files say is not offered. Make others in the panels of a structure opened from OHL-Design. |
| **Confirmed** | *As it is*: a tick stays where the ground stays, and goes where the ground is another one. *confirmed*: it holds for the place where each structure stands now. *not confirmed* takes it away. |
| **Use for them (n)** | OHL-Design takes it as **one edit**, to be undone there in one step. Greyed: the reason is on hover. |

- **Never over something newer.** Each structure is looked at by itself: where the line says
  something else than the table showed, or the structure is on a route that is not worked on,
  it stays as it is. The table and a window in OHL-Design say which and why.
- **The project has to be open in OHL-Design.** Without an answer within some seconds nothing is
  changed, and the table says so.
- **Their results count no more**: the row says that the foundation or the ground is another one.
  Run them again; undone in OHL-Design, the old results count again.

## The columns

| Column | What it says |
|---|---|
| **Structure**, **Type** | As in the line. |
| **Foundation**, **Ground** | What the line names. *No file*: nothing or more than one file says that name (hover). Behind the ground, how far from the structure it was taken. |
| **Confirmed** | Whether somebody confirmed that this is the ground under this structure. |
| **Outcome** | How it came out; or *changed since:* and what; or *cannot be run:* and why; or *not run*. |
| **Open** | [What is open](#what-is-open): the limits exceeded and what is not checked, the first of it by name; without any, what is NOT ON THE SAFE SIDE. |
| **Used** | How much of what is allowed the part that governs uses. Without a design code the load over the resistance, no factor on either. |
| **Governs** | The part, its clause or method, the load case. |
| **Run on** | The day of the last result. |

The row clicked is told in full below the table. The line over the table counts every structure
of it, not only those shown, and names the most used one of the results that count.

## What is open

Each different thing is counted once, however many feet and load cases it is said of, and the
kinds stand apart, under the same words as the headings in the Foundation panel and in the report:

| The column says | It means | What to do |
|---|---|---|
| **3 not checked:** *the first of them* | Something keeps it from passing: a clause not judged, a load without an answer, a value or a load case that is missing, a ground nobody confirmed. | On hover, and in the row clicked, with each of them. Do it, run again. |
| **1 over a limit** | It keeps it from passing too: a load above what a method gives, which the design code does not count. Together: *1 over a limit, 3 not checked*. | Make the foundation hold it, or show by hand that this way to fail does not count. |
| **2 NOT ON THE SAFE SIDE** | Nothing keeps it from passing. Something of this foundation, its ground, its loads or the design code's check makes the result too favourable. | Read them: each says what makes it safe. |
| **5 of its methods alone** | Only what the methods leave out whatever they calculate, the same for every foundation by them, and that the feet are taken not to move while **The feet give** is off. NOT ON THE SAFE SIDE all the same. | Know them once; [the theory](../theory/foundations.md) says why. |

With **The feet give** on, what is left out of the feet's movements is NOT ON THE SAFE SIDE here, as it
depends on this foundation's ground. For footings tied by beams it names the margin that covers what
the [search for the worst combination](../theory/foundations.md#the-worst-under-tied-feet) can leave. That margin gets small with a highest stiffness of the ground
(`stiffness_upper`) close to the lowest.

A reason said of many members or by several methods is one thing, with all of them named in the
Foundation panel. Missing loads come before what else is not checked: with them the rest can differ.

This only orders what is said. The outcome is not made from it: **kept** still needs every clause
judged and kept, and a result with something its design code could not check is *not judged, no
pass*. Without a design code nothing is judged at all: the row and the counts say *calculated, no design code*. A ground nobody confirmed leaves the outcome as it is and stands in the column until it is
confirmed.

The row clicked has the first three of each kind. The whole lists are in the Foundation panel:
double-click the row, then **Run** there.

## The report

**4 Report…** asks where to write it and opens it: one page (`.html`) that a browser prints or saves
as PDF. It is of every structure of the table, whatever the filter shows.

![The beginning of the report of an invented line, checked by an invented design code: how many structures are run, out of date and not run, what was asked, what worked it out, the files](../images/foundations-app-line-report.png)

1. **The first page**: the line and the day; how many structures are run, out of date and not run,
   and how they came out; the design code; the programs with version and build, the plugin that
   judged with its version; what is said of all loads; the files (your home folder is written as `~`, so
   that the report does not say your login name).
2. **A row for each structure**: its foundation, its ground, how far away that was taken and whether
   it is confirmed, what governs, the load case, how much is used, the result. The verdict is the
   design code's, in its plugin's words. Where none was given, the row says *no verdict* and why.
   **Open** counts under the names of the headings behind the table: *Limits exceeded: 1; Not checked:
   3; NOT ON THE SAFE SIDE: 2*.
3. **What is open**: [each different thing once](#what-is-open), by its kind, what weighs most first,
   with the structures it is said of. *T4 to T9*: these two and all between them in the table. Before
   it the structures without a result, and why.

![The rows of the same report: the verdict of each structure, one that cannot be run, what is open, and under red headings with their numbers what is not checked and what is not on the safe side](../images/foundations-app-line-report-rows.png)

**A result that counts no more is never shown as one.** The files are looked at once more before the
report is written. The row of such a structure is marked OUT OF DATE, says what is another one
since, and has no number.

### The full reports behind it

Tick structures, then **With the full report of the ticked ones**. Each gets the report the
Foundation panel saves: every input with its source, every method, every load case.

- The table keeps its results in brief, so **these structures are run again** for it. Their rows
  take that result.
- **Look at the length and the time beside the button first**. A full report grows with the load cases:
  separate footings under a lattice tower take some 30 pages with 4 of them and 70 with 20, tied ones
  twice that, a block under a pole 20 with 15. A hundred full reports are thousands of pages.
- While they are run, the bar shows how far it is, with **Stop**: then no report is written, and
  what was run stays.
- **Governing load cases only** makes them short: of each method the load case that governs, each one
  above the limit or without an answer, and the loads of these; of forces that nothing is compared
  with, those with the largest and the smallest of each. Every load case is calculated all the same, and
  the report says how many it shows. The design code's verdicts stay whole.
- A ticked structure that cannot be run has none; the first page says which, and why.

## When a result counts no more

A result is kept with what it was worked out from. As soon as one of these is another one, the
row says which, and shows **neither outcome nor ratio**:

- the loads: the line's values there, load cases made by a design code, the plugin that made them
  (another build of it, or none there now), values typed over the load table;
- the structure file; the cross-sections, insulators, poles or bolts beside it;
- where it stands, or how the terrain falls there;
- the foundation's file, the ground's file;
- an entry of the [library of parts](foundations-app.md#the-library-of-parts) the foundation names: the
  row says which. Another entry of the same library changes nothing;
- the design code asked, its plugin or its parameters; whether the feet give;
- the program itself. Another build can calculate otherwise, so the results of an older one are
  to be run again.

Put back as it was, and the result counts again: nothing is lost. A file written while a structure
is being run leaves it without a result, and the row says so: run it again.

**The line changed in OHL-Design** in more than what its structures stand on: as long as the project is open there, the table is told at
once: no result counts until the table is opened again from OHL-Design. The structures the
change did not touch then have their results back without a run. If the line's file was written
and OHL-Design did not say that the line is the same (it was opened again since, or closed
without the table's knowing), the table says that too, and no result counts.

## Where it is kept

The results are in a file of their own beside the line (`….foundation-results.json`), never in
the line or the project. It is written during a run every ten seconds and at its end, whole or
not at all. One that is damaged, or that a newer version wrote, is said and nothing is taken from
it; the next run puts it aside under another name and begins a new one.

The file of the structures holds the values of all of them; the table reads those of a structure
only when it is run or opened, so a line of thousands opens as fast as a short one.

## In the 3D view and the bill of OHL-Design

Project › Structures › Display options › **Foundations (3D)** (on by default) draws the
foundations under their structures: concrete, beams, slab, piles, each where the structure
stands and turned with it. Of separate footings down a slope the chimneys are as much longer as
the ground's file or the line's terrain says.

![An invented lattice tower in the 3D view with the ground hidden: its four pads and chimneys under the feet](../images/foundations-in-3d.png)

- They stand in the ground: untick **Ground** on the Model page to see all of them.
- Drawn for the routes worked on, and within the **solids distance** (View › Advanced › Level of
  detail; 400 m unless you change it).
- A click on a foundation selects its structure, as a click on one of its members does. A wire or a
  member near the pointer is taken first, and so is a point in front of the foundation. Where the ground
  or another surface drawn covers the foundation, the click is not for it: hide the layer *Ground*.
- The bars and the steel in the concrete are drawn in OHL-Foundations only.
- A structure whose foundation's file is missing or does not read has nothing drawn. Why, the
  structure's window and the bill say.

It is a drawing. OHL-Design calculates no foundation, and no result of the line changes with it.
It costs no time that could be measured: on 5000 invented lattice towers, 400 m or 50 m apart, a
frame took as long with it as without, standing still and flown along the line.

Plans & sheets › Bill of materials › Parts… › **Show: Foundations** adds up
[concrete, formwork and steel](bom-and-cost.md#foundations) for each structure and in all.

## Not yet

- A structure opened from the table cannot be opened from there in OHL-Structure: open it from
  OHL-Design, which hands it its loads.
