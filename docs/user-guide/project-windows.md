# Start page, new projects and the window's pages

The windows of OHL-Design that start and frame the work — the start page,
a new project and its first steps, the question before unsaved changes
are dropped, the **Properties**, **Model** and **Next steps** pages, the
quick bar's window and About — one section each, in the order you meet
them. Each window's **user guide ↗** opens its section here. Built, in
active development (not approved yet).

The other windows of the File, Versions and Help menus have their
section beside the subject they belong to:

| Window | Its section |
|---|---|
| New project from another program, Project created | [Import and export](import-export.md#the-new-project-from-another-program-window) |
| Import into the line, Export | [Import and export](import-export.md#the-import-into-the-line-and-export-windows) |
| Import another project into this one | [Import and export](import-export.md#into-an-existing-project) |
| Join routes from another project | [Join routes](join-routes.md#the-join-routes-window) |
| Plugin manager (and its Remove and Allow questions) | [OHL-Design › Plugins](desktop-app.md#the-plugin-manager-window) |
| Python console | [OHL-Design › Python console](desktop-app.md#python-console) |
| Controls (Help › Controls) | [OHL-Design › Controls](desktop-app.md#the-controls-windows) |
| Level of detail (a page) | [OHL-Design › Level of detail](desktop-app.md#the-level-of-detail-page) |
| Revisions, tags and reviews; Merge a review; Revert a revision; Operation log | [Versions](versions.md#in-the-desktop-app) |
| Branches (Project lines until 2026-12-11), New branch, Bring in changes, Submit for review, Rename, Delete, Description, Working tree | [Branches](project-lines.md#the-branches-window) |
| Installing the programs | [Installing](installing.md) |

Nothing in these windows is computed: they open, create and show files,
so none has a theory section. What the program computes for a line is
in the windows of the Line and Checks menus.

## The start page

![The start page: the OpenOHL mark, OHL-Design and its version; New to OpenOHL? with New project from the starter template… and Open the example (copy)…; the tutorial's note; New project…, Open…, New project from another program…, Plugins…, Connect to…; Start page: user guide ↗](../images/project/start-page.png)

**What it is**: what OHL-Design shows while no file is open — when it
starts without a file, and after File › Close. Its buttons, top to
bottom:

| Control | What it does |
|---|---|
| **New project from the starter template…** | The [New project](#new-project) window with the **Starter template (for learning)** chosen and the name *My first line*: example libraries for learning, no line yet — the [tutorial](../tutorial/index.md) starts from it. |
| **Open the example (copy)…** | Asks for a folder, copies the example line (`examples/synthetic-line`: invented coordinates and values) into a new folder `synthetic-line-example` in it (`-2`, `-3`… when the name is taken) and opens the copy with its survey points and weather cases. The example itself is never changed. |
| **New project…** (⌘N / Ctrl+N) | The [New project](#new-project) window, an empty project chosen. |
| **Open…** (⌘O / Ctrl+O) | A project (`.ohl`) or a line file (`.ohl.json`). |
| **New project from another program…** | Another program's project file read by a project plugin into a new project ([its window](import-export.md#the-new-project-from-another-program-window)). |
| **Plugins…** | The [Plugin manager](desktop-app.md#the-plugin-manager-window) — install the plugins first, e.g. a project plugin for the previous button. |
| **Connect to…** | With an invitation: a project someone shares, or a network. OHL-Design finds out which it is: [the Connect to… window](connect.md#the-connect-to-window). |
| **Recent** (a list) | The files opened recently, newest first, each with its path under it; a click opens it. Shown once a file has been opened. |
| **Start page: user guide ↗** | This section. |

## New project

![The New project window: Start from, Empty project (chosen) and Starter template (for learning), each with what it holds; the tick Start with the default weather and load cases (arbitrary values for checking), ticked; Line name New line; Coordinate system, Local coordinates (metres, no geographic reference) chosen, or A coordinate system…; Units SI (m, N, °C); Coordinates: local, in metres; the project file note; Choose where to save it and create…](../images/project/new-project.png)

**What it does**: makes a new project file (`.ohl`) — the line and its
libraries in one file, you its admin — and opens it. File › **New
project…** (⌘N), or the start page.

| Control | Default | What it does, and what changes |
|---|---|---|
| **New project: user guide ↗** | | This section. |
| **Start from**: **Empty project** | chosen | An empty line and empty libraries: you add wire types, structure types and weather cases from the library pages. |
| **Start from**: **Starter template (for learning)** | (chosen by the start page's starter button) | Example libraries with invented values, clearly marked — wire types, two structure types, structure templates, insulator assemblies, weather and load cases, clearance rules — and survey points of invented ground with LiDAR points on it beside the project; no route, alignment, structure or wire ([Starting from nothing](desktop-app.md#starting-from-nothing)). Said in red when its files (`examples/starter`) are not on this computer. |
| **Start with the default weather and load cases (arbitrary values for checking)** | ticked | The project starts with OpenOHL's nine default weather cases and nine default load cases for the structures — **arbitrary values for checking the program and the design codes, not from a design code** ([the weather cases](weather.md#the-default-weather-cases), [the load cases](loads.md#the-default-load-cases)). The starter template keeps its own cases and gets these after them. Unticked: none (add them later with **Add the default cases…**). |
| **Line name** | *New line* (the starter: *My first line*) | The line's name, and the file name offered when saving. |
| **Coordinate system**: **Local coordinates (metres, no geographic reference)** | chosen | Plane x, y, z in metres, not tied to a map: for learning and for lines without a map. Set it later in Project › Terrain › Coordinate system › Define. |
| **Coordinate system**: **A coordinate system…** | | Opens the [coordinate-system picker](coordinates.md#the-coordinate-system-picker) below it: an EPSG code or name searched (e.g. *2056*, *LV95*, *UTM 32N*), a proj4 string or a `.prj` file. Survey points, LiDAR points and imports are converted to it ([Coordinate systems](coordinates.md)). |
| **Units** | SI (m, N, °C) | Fixed: OpenOHL computes in SI; other units are converted where they are read or shown. |
| *Coordinates: …* (a line) | | The system chosen in words, or why none is (in red). |
| **Choose where to save it and create…** | | Asks where to save the `.ohl` (named after the line), creates it and opens it. Greyed out while the coordinate system is not valid. A new project with no route opens with [its first steps](#new-project-first-steps). |

Closing the window (×) creates nothing.

## New project: first steps

![The New project: first steps window: 1. The route, with what a route is, the fields name and description; 2. Its alignment, with how the New alignment tool is used; Create the route and Later](../images/project/first-steps.png)

**What it does**: names the new line's **route** — the path of the line,
made of alignments; the structures, wires and checks belong to it — and
then holds the **New alignment** tool for its first alignment. Opens by
itself when a project with no route and no alignment is opened (and you
may edit it); again from **Next steps › Name the route…**.

| Control | Default | What it does |
|---|---|---|
| **New project: first steps: user guide ↗** | | This section. |
| **name** | *route 1* | The route's id and name. **Create the route** is greyed out while it is empty. |
| **description** | empty (*what it is (free text)*) | What the route is, kept with it. |
| **Create the route** | | Makes the route (one change, undoable), closes the window and holds **New alignment**: click the alignment's points in order on the ground and type each one's E and N, Enter makes it ([Alignments](tools-alignments.md)). |
| **Later** | | Closes the window; nothing is made. Project › Terrain › Routes, or Next steps, later. |

## Unsaved changes

**What it is**: the question asked before the open project is closed or
another file is opened (File › Open, Close, Quit, the window's **✕**,
leaving a server) while a **library page** has changes not saved, or a
**table** has changes not applied, or a **structure** edited on the
structure page is not applied, or while a library was saved during an action
on LiDAR points that still runs. It lists them, one line each (*Wires
library page*, *Structures table: 3 changes not applied*, *structure T3:
changes not applied*). The window's
✕ goes the way of File › Quit: with nothing unsaved and nothing hosted
it closes at once; while hosting, [Stop hosting](server.md) is asked
after this question (fixed 2026-12-08: before, the ✕ asked only while
hosting, and unsaved changes could be lost).

| Control | What it does |
|---|---|
| **Unsaved changes: user guide ↗** | This section. |
| **Discard them** | Goes on: the listed changes are lost. Edits of the line itself are never lost: a project writes each one through as it is made. |
| **Cancel** | Back to the project, nothing lost: save the library page, or apply the table. |

## Saved after the project was closed

**What it is**: OHL-Structure and OHL-Foundations opened from a project save
into a working copy that OHL-Design takes into the project. When OHL-Design is
closed (or stopped by a crash) while they stay open, what they save is not in
the project. This window offers it when the project is open again, also while
it is open. Copies of versions before 2026-12-24 are not looked at.

| Control | What it does |
|---|---|
| **(?) more**, **User guide ↗** | The longer explanation; this section. |
| a file's tick | Off at first. The file's name, how long ago it was saved, and whether it *takes the place of the project's* file of that name or is *new in the project*. Of a file saved in several such copies, the latest. |
| **Tick all** | Ticks every file (shown with more than one). |
| **Take into the project** | Puts the ticked files into the project, as if they had been saved now: one change, undoable. Greyed until one is ticked, and without the right to edit. A file that takes the place of the project's replaces what the project has now, also what was changed there since. The others stay offered. |
| **Leave the project as it is** | None is taken, and it is not asked again. The files are deleted a day later. |
| **Cancel** (Escape, **✕**) | Nothing changes. It asks again when the project is opened the next time; the files stay 30 days after their last change. |

Nothing is taken by itself, and Enter does nothing here: the window opens
while you may be typing something else.

## Properties

![The Properties page of structure T3: its heading, type with its detail level, height adjustment, easting, northing, base, ground under it and orientation, its routes; the position fields with Move, Delete…, Placement…, Replace…, Strings and points… and Open in OHL-Structure…; Load cases with Change its groups…; the Wire points table; the spans and the jumper at this structure](../images/project/properties-structure.png)

![The Properties page of structure T4, whose type has a set of leg extensions: below its data the Legs part, a row per leg (leg C (L0A), leg D (L0B), leg A (L0C), leg B (L0D)) with its leg extension in a list (as the extension), its reveal and fit, and the note that a leg changed changes the structure's model](../images/project/properties-legs.png)

**What it is**: a page (View › Properties; on the right by default) with
the data of the **selection**: the object clicked last in a view, a table
or a list. **Properties page: user guide ↗** at its top opens this
section. Related objects are links: a click selects them. Several
selected (Shift+click adds, Cmd/Ctrl+click adds or takes out): *N
selected — the last one clicked:*, and the page shows that one.

| Selection | What the page shows | Its controls |
|---|---|---|
| nothing | *Click a structure or a wire in a view.*; the line's name, its coordinate system (**CRS**), its **height datum**, how many **structures**, **sections**, **jumpers**, electrical **systems** and **weather cases** it has | — |
| a **structure** | its **type** (with its [detail level](structure-library.md#detail-levels)), **height adjustment** (m), **easting**, **northing**, **base** (m, the height the structure stands at) and **ground under it** (m, the ground shown there; where the two differ, how far the base is above or below it), **orientation** (°), its **routes** (from the alignments, or its own); **Legs** (a type with a [set of leg extensions](structure-library.md#a-leg-extension-per-leg)): a row per leg — **leg** (its letter and foot joint), **leg extension** (*as the extension*, or a length of the set), **reveal** (m, the foot above the ground) and **fit** against the [Staking table](staking-table.md#each-leg-on-its-own)'s reveals; a leg short of the ground in red, with a warning; **Load cases**: its groups and the cases they give it (*In no group: it takes every case of the library.*), **Change its groups…** opening the [Load cases per group](load-cases-per-group.md#where-else-you-see-the-groups) window; **Wire points**: a row per point — **set**, **label**, **strings**, **z**, **weight**; **Spans at this structure** and **Jumpers at this structure**, each a link | the position typed (E, N, z, m) and **Move**; **Delete…** (as the Delete key); **Strings and points…** (the [structure screen](structure-screen.md)); **Open in OHL-Structure…**; **Placement…** and **Replace…** ([Edit a structure](tools-general.md)); each leg's **leg extension** from the type's set (each length listed with the reveal it gives, red where it does not fit; one undoable edit; run the structure checks again: the leg changes the structure's model, its 3D body drawn with it at once; a new type, or Replace, clears the legs chosen); right-click on its heading: **Cross-section here** |
| a **span** | *section span N*; **span** (its structures, links), **wire type**, **circuit / phase**, **system** (voltage, AC or DC, frequency; *earthed (no system)*), **bundle**, **spans in section**, **local wind** (*the weather case's*, or × the factor), **routes**; for a wire with a core its **bimetallic model** — as the Sections table's *Bimetallic* says it, in red when NOT ON THE SAFE SIDE, the whole note on hover ([The Sections table](tables.md#the-sections-table)); **Weather cases**: a row per weather case — **H [kN]** horizontal tension, **Max T [kN]** largest tension, **Sag [m]**, **Low z [m]** the lowest point's height; **Tension against strain** (folded): the wire's tension per subconductor against its strain at the case's temperature, the span marked | **Local wind ×** (default 1: the case's wind; 0–10) **spans** *from* **to** *to* (default: this span), **Set**: the case's wind on those spans times the factor in every case with wind — the wires' blowout and tensions, the structure loads and the clearances change (one undo; also the Sections table's *local winds*: [Local winds per span](line-file.md#local-winds-per-span), theory [Local winds per span](../theory/wirefe.md#local-winds-per-span)). A factor below 1 lowers the wind: every check whose results it lowers then says NOT ON THE SAFE SIDE (local wind), naming the spans; give one only where a wind study or the design code says so; **Assign to circuit…** (the wire's whole conductor path into the circuit chosen, one command); **Solve all** when not every case is solved |
| a **wire point**, **attachment point**, **string**, **span point**, **spread**, **spacer**, **jumper**, **jumper point**, **alignment point**, **survey point**, **LiDAR point** | the object's own data (position, set, strings, length, weight, insulator, class…) and what hangs on it | **Link…** / **Unlink** on an attachment point (its joint, the [Link tool](tools-structures.md)); the object's edit window by double-click ([Edit windows](tools-general.md)) |

![The Properties page of a span: S1 span 1 and its structures, wire type, circuit and phase, system, bundle, spans in section, local wind, routes; the circuit picked with Assign to circuit…; Local wind × 1.00, spans 1 to 1, Set; the Weather cases table with H and Max T in view (Sag and Low z scrolled off to the right); Tension against strain folded](../images/project/properties-span.png)

The values are those of the weather case shown (the views' case); how
they are computed: [Sag-tension](../theory/sagtension.md) and
[Finite-element wire systems](../theory/wirefe.md). A span whose tension
at its most tensioned support exceeds the wire type's rated tensile
strength is said in its row. Changes go through the edit windows and the
tools; the page itself only moves a structure (**Move**) and assigns a
circuit, each one undoable change.

## Model

![The Model page: Layers in their groups (Ground & survey, Line, Results, Backgrounds) with their ticks; height ×; the short red line on the strings without a wind area, which opens; the file's name; Loaded, folded](../images/project/model-page.png)

**What it is**: a page (View › Advanced › Model; on the left by default) with the
**layers** of the views, the sections that **failed to solve** and the
solved sections' **warnings**, the wire types the wire library **left
out**, and what was **loaded**. **Model page:
user guide ↗** at its top opens this section.

| Control or part | Default | What it does |
|---|---|---|
| **Layers** (a tick per layer, in groups: *Ground & survey*, *Line*, *Results*, *Backgrounds*) | as last used | Shows or hides the layer in the 3D view and the plan (and the profile where it is drawn there). A group's heading (*name (shown/all)*) folds it; the folding is kept between runs. Display only: the checks use every object. |
| **height ×** | 1 (1 to 10, logarithmic) | Height exaggeration of the 3D view: heights drawn this many times taller. Display only. |
| *Solved when shown: …* | | The weather cases not solved yet: [solved when a view shows them](desktop-app.md#weather-cases-shown). |
| ***case*: N sections or jumpers failed** (folded when more than 10) | | Each one a link: that weather case is shown, the object selected and the views brought to it; its reason beside it. |
| ***case*: N warnings** (folded when more than 10) | | The solved sections' warnings, each a link the same way: a span above the wire's rated tensile strength, a state beyond its stress-strain curves, a string beyond the compression it may take. A long list scrolls. |
| **Wire library: N wire types left out** (folded when more than 10; shown only when there are some) | | The wire types the wire library left out when it was read (they do not read, do not check, or their id is taken), each as *wire type X left out: reason*, with its file when the library has several ([Validation when loading](wire-library.md#validation-when-loading)): the sections on them find no wire until the file is mended. A long list scrolls. |
| the file's name | | The project or line file open (its path on hover). |
| **Loaded (N lines)** | folded | What was read when the project opened and how long it took. |

## Next steps

![The Next steps page of the example line: each step from A route to Clearance rules with what the project has and its link; ticked where done, an open circle at The ground, Structure types and Clearance rules, and The ground's link marked Next](../images/project/next-steps.png)

**What it is**: a page (View › Next steps, Help › Next steps; in front
when the line has no structure yet) listing what the line still needs,
**in the order of the work**, worked out from the project each time it
is drawn — nothing is stored. **Next steps page: user guide ↗** at its
top opens this section.

Each step: a mark (✔ done, ○ to do), its title, what the project has or
how it is done, and a **link** to where it is done. The first step not
done (but *Jumpers*) is in bold, its link written *Next: …*; *Jumpers* is in
italics: optional, only lines with strain structures need them.

| Step | Done when the project has | Its link |
|---|---|---|
| A route | a route | **Name the route…** (the [first steps](#new-project-first-steps); with routes: the Routes table) |
| An alignment | an alignment | **Hold New alignment** |
| The ground | a terrain surface as the ground | **Terrain surfaces…** |
| Structure types | a structure type | **New structure from a template…** |
| Structures on the line | a structure | **Hold Add structure** |
| Strings on the structures | a structure with wire points (its strings) | **Hold Add string** |
| Wire types | a wire type in the wire library | **Open the wires library** |
| Wires strung | a section | **Hold String wire** |
| *Jumpers* | a jumper | **Hold Add jumper** |
| Weather cases | a weather case file (without one: only still air at 15 °C) | **Open the weather cases library** |
| Load cases | a load case file | **Open the load cases library** |
| Clearance rules | clearance rules for the checks | **Vertical clearances…** |

A tool held says how it is used in the status bar and brings the 3D view
to the front. When every step is done: *Every step is done: check the
line (Checks menu) and save it.*

## Customize the quick bar

![The Customize the quick bar window: On the quick bar, in this order, Undo, Redo, Save all, Fit views and Check wire clearances, each with up, down and delete; Add: every other command; Default](../images/project/customize-quick-bar.png)

**What it does**: chooses the commands of the **quick bar**, the buttons
right of the menus. **⚙** at the bar's end, or View › Customize the quick
bar. Each change shows at once and is remembered (per user, between
runs).

| Control | Default | What it does |
|---|---|---|
| **Customize the quick bar: user guide ↗** | | This section. |
| **On the quick bar, in this order:** a row per command | **Undo ⟲**, **Redo ⟳**, **Save all 💾**, **Fit views ⛶**, **Check wire clearances ✔** | **⏶** / **⏷** move the command left or right on the bar; **🗑** takes it off. The five above are icon buttons (their name, shortcut and what they do on hover); the others show their name. |
| **Add:** a button per command not on the bar | | Puts it at the end of the bar: Clear selection, Delete selected, Go to structure…, Tool inventory, Display weather cases…, every library editor, every table, every tool of the hotbar (held when clicked), New structure from a template…, String builder…. |
| **Default** | | Back to the five commands above. |

## About OHL-Design

**What it is**: Help › About: the program's name and **version**, what it
is (sag-tension, clearances and line layout in 3D, plan and profile; its
structures open in OHL-Structure; the command line is `ohl`), and its
licence — free software under the GNU Affero General Public License v3.0
or later. Help › User guide, Start from scratch and Glossary open the
manual on this computer; **Libraries of others and their
licences…** opens the list of what the program holds of others, each with its
licence (`THIRD-PARTY-NOTICES.txt`; greyed out in a build from the sources,
which has none until `tools/third_party.py` writes it). **About:
user guide ↗** opens this section. Give the version when you report a
problem.
