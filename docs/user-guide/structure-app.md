# OHL-Structure

**OHL-Structure** (the program `ohl-structure`), the structure
application of OpenOHL, edits one structure file (`.ohls`) in a window of its
own, from level 1 (a stick figure: the points where strings hang) to
level 3 (a full design: every member with its cross-section, the supports).
See [Building structures](../development/structure-building.md) for
what the levels mean and what comes next.

```bash
ohl-structure examples/synthetic-line/Structures/type-02.ohls
```

Options:

| Option | What |
|---|---|
| `--insulators DIR` | the insulator assemblies strings may take; default: the file's folder and an `Insulators` folder there |
| `--ahead DEG` | which plan angle means ahead along the line, for the compass; default 0 |
| `--sections FILE\|DIR` | the [cross-section library](section-library.md) (a `.ohlsec` file or a folder of them) the members' areas come from; default: the `Sections` folder beside the file |
| `--structure ID` | the placed structure whose loads these are: values typed over the load table are kept for it (below) |
| `--line-values FILE` | the line's values at that placed structure (a line-values file, written by the line application); read again when it changes |
| `--version` | prints the version and the build id — the git commit it was built from, e.g. `ohl-structure 0.0.1 (build 1a2b3c4d5e6f)` — and stops |

## Starting it

On its own: double-click **Start OHL-Structure.command** in the OpenOHL
folder (macOS; it builds the program and starts it), or

```bash
cargo run --release -p ohl-structure-app --bin ohl-structure
```

Without a file it opens on its **start page** (the OpenOHL mark above
the name; the window has OHL-Structure's icon): **Open a structure…**,
**New structure…**, **Open the example** and **Plugins…** (the [plugin
manager](#plugins)), then the **Recent files** (the last opened first,
each with its folder; a click opens one; kept between runs). A file
that is not there any more is marked *(missing)* and cannot be opened;
the **×** beside a file takes it off the list (the file itself stays).
**Open the example** opens a copy of the example structure (the
example line's lattice tower `type-02`, invented values, level 3) from a
temporary folder: change it freely, the example stays as it is; **File ›
Save as…** keeps it where you choose (the copy is not added to the
recent files). **New
structure…** (also in the File menu): [below](#new-structure).

From the line application, **Open in OHL-Structure…** on a structure (in its properties)
and **Open this type in OHL-Structure…** (on the [structure
screen](structure-screen.md), the Structure library page
and the Structures table) start it on the structure's file; saved here,
the line follows. From a placed structure's properties it also hands
over that place's loads ([below](#started-for-a-placed-structure)). A
structure without a type has no file: the line application asks for a
type id first (**Make it a structure file and edit it…**).

The line application only edits a structure's basics (attachment
points, strings, wire points and sets); its body — joints, members,
cross-sections, materials, supports, generators, the pole, extensions — and
its design are edited here.

Build it next to the line application, from the same code (in the
OpenOHL folder; **Start OHL-Design.command** does this):

```bash
cargo build --release -p ohl-app -p ohl-structure-app
```

The line application looks for `ohl-structure` in the program the
`OHL_STRUCTURE_APP` environment variable names, then next to
`ohl-design`, then on the `PATH`. Before it starts it, it runs `ohl-structure
--version`: when the build differs from its own it starts it anyway and
shows a warning (rebuild both). Not found, or stopped with an error right
away: a window says why — where it looked and how to build it, or what
the application wrote to its error output. The line application's log
(info level) records each start, close and failure.

### New structure

**File › New structure…** (⌘N, or **New structure…** on the start page)
makes a new structure file: from a shape with your dimensions, from a
structure you have, or from nothing. On the left what it starts from and
its dimensions, on the right its front view, which follows as you change
them (dimensions and picture since 2026-12-21; built, in active
development, not approved yet).

![The New structure window with the barrel shape chosen: on the left the shapes, a structure you have and nothing, the dimensions with what each means, the id and name and Create; on the right the front view with the height of each arm, the distances between them and each point's distance from the axis](../images/structure-app/structure-new-structure.png)

| Control | Default | What it does |
|---|---|---|
| **New structure: user guide ↗** | — | this section |
| **a shape**: the shapes shipped, by name | — | a structure template shipped with OpenOHL (`.ohlpt`, its path on hover) |
| **a structure you have…**, **Another…** | — | a copy of a structure file (`.ohls`) under a new id: its points, body, cross-sections, joints and load cases as they are; the cross-section, bolt and insulator libraries beside it are copied beside the new file (a file there is kept). No result is copied: it is calculated anew |
| **nothing: one attachment point 10 m up** | chosen | a level 1 stick figure with one attachment point `A1`, to add points and strings to ([Geometry](structure-geometry.md)), then its body ([Body](structure-body.md)) |
| **kind** | lattice tower | with *nothing*: **lattice tower**, **pole**, **portal** or **other** (Geometry › Structure kind changes it later) |
| **Another template file (.ohlpt)…** | — | a template file of your own, chosen on disk |
| **built for** | suspension | a shape's strings: **suspension** (hanging down, the wires going through) or **strain** (pulled along the line, the wires ending on both sides); the dimensions stay when it is changed |
| the dimensions, by what each means | the template's, m | the heights and distances of the shape; the name each has in the template file is beside it. One that makes no structure is said in red, and Create waits |
| **insulator string: length, weight** | the template's, m and kN | each insulator string's length and weight |
| **earth wire's clamp: length, weight** | the template's, m and kN | the length and weight of the earth wire's short string |
| the front view | — | looking ahead along the line: the height of each arm above the ground, the distance between one and the next, each point's distance from the axis; the wire below its string. A copy is drawn with its members |
| **id** | from what it starts from (`barrel-2c-suspension`, *id*`-copy`), else `new-structure` | the structure's id: the file is written as `<id>.ohls`; the line refers to it. Follows the choice above until typed over |
| **name** | likewise | its name in the lists |
| **Copy the example cross-sections, bolts and insulators beside it (invented, to try with)** | ticked | the ones shipped with OpenOHL copied into `Sections/`, `Bolts/` and `Insulators/` beside the new file (a file there is kept): among them a [series of fifteen equal angles](section-library.md#the-shipped-examples) to size a pylon with. **All values are invented**: to try with, not to build with; change or replace them later (File › Import, File › Export) |
| **Copy European angles, their steels and metric bolts beside it (common sizes)** | not ticked | 92 angles of steel S355 into `Sections/` and 21 bolts M12 to M30 into `Bolts/` beside the new file ([what they are](section-library.md#the-libraries-to-start-with)). A file there is kept; what cannot be brought is said, the structure is made all the same. The other structures of that folder can choose from them too. **Compare them with your supplier's before a real design** |
| **Create…** | — | asks where to write the file (`<id>.ohls`; an existing file is not replaced) and opens it: a lattice tower on **Generators**, a pole on **Pole** — the next step. Refused while the structure open has unsaved changes (save or undo them first) |

## Started for a placed structure

**Open in OHL-Structure…** in a placed structure's properties (say T2, of type
`type-02`) starts the application with T2's loads:

```bash
ohl-structure Structures/type-02.ohls --structure T2 \
    --line-values Structures/type-02.T2.line-values.json --sections Sections
```

- The header says **loads of T2 in *line*** (a link to the
  **Line loads** panel).
- The line application computes the loads the wires and strings put on
  T2 in the cases it sends to its structures
  ([How load cases reach a structure](load-cases-to-structures.md)):
  the cases of T2's **structure groups** of the line's load case library
  (the union of its groups' cases; in no group, every case; Project ›
  Structures › [Load cases per group](load-cases-per-group.md), the
  library in Project › Structures › Load cases… or from a design-code
  plugin), as its [library cases](structure-loads.md#the-lines-load-cases-the-library) —
  since 2026-11-15 nothing else (the weather cases once sent unfactored
  from Line › Criteria › Loads for structures are gone). They are
  computed as Checks › Structure loads does, in the background, and
  written beside the structure file as
  `<name>.<structure>.line-values.json` (each case with its source and,
  per case, the sections and jumpers at the structure that did not solve;
  since version 13, 2026-12-22, also every wire at the structure: where it
  goes, its direction, how it is held and its pull per case; older
  versions still read). Until
  they are there the header says they are being computed; with no load
  case library it says so. When the line changes while the application is open
  (and stays unchanged for a second), the line application computes them
  again and rewrites the file; the application reads it again within
  half a second and evaluates the recipes with the new values.
- A **status block** at the top of the Load case editor, Load table and Line
  values panels says, in plain words, what the line gave or why not
  (2026-11-14: also, as warnings, a case of the structure's set that does
  not compute — *NOT SENT: library case "x" does not compute (why)*, the
  others still sent — and cases of its groups no longer in the line's
  library — *NOT CHECKED: load case(s) … of T7's groups not in the line's
  load case library*; 2026-11-15: its groups — *Groups: T7 is in
  suspension, angle — it takes their load cases: …*, or *in no structure
  group … every case* —, and, as a warning, a case of the structure
  taking the line forces of a case the line does not send — *Case X takes
  the line forces of "storm — wind from the left", which the line does
  not send: their rows have no value and are left out of the run — NOT ON
  THE SAFE SIDE …*, naming the cases sent; an older line-values file
  with unfactored weather cases sent on their own says they run as cases
  of every factor 1, their body wind without drag or shielding, **NOT ON
  THE SAFE SIDE**, and to open the structure again from OHL-Design):
  *The line gives the forces at 2 point(s) of T2 in 3 case(s): …*; the
  calculation level the line solved them at (2026-11-16, line-values
  version 10) — *Line forces from a level 2 solve (structures rigid)*, or
  at the line's [linear stiffness](calculation-level.md) *Line forces
  from a level 3 solve …: 3 case(s) from the level-3 solve, each beside
  the same case from the rigid solve — check both* (the cases named
  *wind (rigid)* and *wind (level 3)*); the placed structure's measured
  foot movements (2026-11-16, line-values version 11; entered in
  OHL-Design's structure window, [Foot movements](calculation-level.md#foot-movements))
  — *Foot movements measured at T2: 1 foot (survey, 2026-05-12) — L0B:
  across 0.0, ahead 0.0, up −12.0 mm. The structure is modelled from its
  plans and solved on its moved feet: each member's larger usage of with
  and without them*; the Results then solve each case with and without
  them and keep each member's larger usage, and each joint check's (a
  note on every case, a row of the other solve saying *(without the foot
  movements)*; a
  pole's tilted base leans it, the larger usage of leaning and upright;
  a foot that is not a support joint of the model: not taken, **NOT ON
  THE SAFE SIDE**, said); *The
  line's values for T2 are being computed…*; *The line gives no values
  for T7: the project has no load cases. Add them in OHL-Design
  (Project › Structures › Load cases…, or a design-code plugin)…* (no load
  case library); a case
  of the line without values (its sections not solved in it); a case
  **incomplete** — *Case ice incomplete: cross-section S12 not solved (why) —
  the line's forces at T2 lack its wires…*: a section or jumper at this
  structure did not solve in that case, so its forces are missing and the
  values too low (that case's rows in the load table start their note
  with *incomplete: S12 not solved*, Line loads marks them in its
  **complete** column, and **FE results** of the case read *not checked —
  incomplete: S12 not solved*, the usage of the loads there are shown
  only in brackets); opened
  alone, one short line *No line values (opened on its own)* — the
  whole sentence (*open this from a placed structure, select it in the
  line, Properties › Open in OHL-Structure…, to get its forces*) on
  hover; its **×** hides it until the next start —, with the cases
  stored in the file from the line, if any. **Store in the structure
  file…** stays, greyed, and says why on hover.
- The **load table** starts with the **line's forces**, without any
  recipe: every case the line transmits × every attachment point, the
  transverse, longitudinal and vertical force as the line computed them
  (factored where the line's case has factors; the unfactored ones, the
  sets and the phases in the note), marked `line` (column **from**: *line
  load case*). The structure's recipes follow as cases of their own (they
  may still take line values); a line case with the name of a recipe is
  called *NAME (line)*. **FE results** can run the line's cases directly.
- **Store in the structure file…** (by the load table, or **Loads ›
  Store the line's cases…**) writes the line's cases into the structure
  file as cases of given values: [Store in the structure
  file](structure-loads.md#store-in-the-structure-file). **Take the
  line's load cases** (older line-values files): [Take the line's load
  cases](structure-loads.md#take-the-lines-load-cases).
- **Line loads** lists the line's values per point and case, unfactored
  and factored, the spans' pulls, and the other places of the structure:
  [Line loads](structure-loads.md#line-loads).
- **Typed values** are kept for T2, not for the type: **Save** writes
  them as `<name>.T2.loads.csv` (for `type-02.ohls`:
  `type-02.T2.loads.csv`). In a project, the line application keeps that
  file in the project with T2 (project library kind `loads`, per project
  line), so it is there the next time T2 is opened. Opened alone, the
  structure keeps using `<name>.loads.csv`.
- **They stay T2's**: rename T2 in OHL-Design and its loads go with it;
  delete it and they are deleted too, and Undo brings both back. A new
  structure called T2 starts without. A file written before 2026-12-24
  does not say whose it is: where its name could mean two structures of
  the line (T1/2 and T1.2), it is taken for neither, and the program says
  so. Import it for the right one with **Load cases › Import table…**.

The structure file itself is the type's: saved here, every structure of
the type follows in the line.

### The line's links (from OHL-Design)

The two applications tell each other when attachment points are linked
or moved (decided 2026-11-15: *"2 two apps should communicate with each
other when attachment points are linked to a joint or moved"*), through
the files they already share — no network:

- **From OHL-Design**: a placed structure's own link of a point (made
  with OHL-Design's Link or Move attachment point tool, *this structure
  only*) goes into its line-values file (version 9, `links`: the point,
  its joint and offset, or unlinked — only where it differs from the
  type). When the file is read again, the message line says what
  changed, *T2: point A1 linked to joint A2 (from OHL-Design)*; the
  Attachment points list marks the point **line differs**; and **Results ›
  Run** solves the placed structure with the line's link over the type's
  (as the line's structure check does). A link the structure cannot take
  (its point or joint gone, a joint that takes no strings) refuses the
  run with the reason, rather than leaving the point's loads on its old
  joint. In that run the joint the point left goes back to its plain
  kind when no point is left on it, as when the point is moved here
  (2026-11-16); the structure file itself is not changed.
- **To OHL-Design**: a point linked or moved here reaches the line when
  the structure file is **saved** (as every change of the type): OHL-Design
  reads the type again, every structure of the type follows, and its
  status line says what changed, *T2, T4: point A11 linked to joint A1
  (from OHL-Structure)*.

## The window

At the top, the **menus** (2026-11-03: aligned with OHL-Design's; built,
in active development):

| Menu | Entries |
|---|---|
| **File** | **New structure…** (⌘N), **Open…** (⌘O), **Open recent ›** (a file no longer there greyed out) · **Save** (⌘S), **Save as…** (Shift+⌘S) · **Import ›** (per library kind — *Cross-section libraries*, *Bolt libraries*, *Insulator assemblies*, *Poles*, *Structure models*, *Load-case recipes*, *Structure templates*, *Kept details* — each *A file…* or *The files of a folder…*; **Load recipes…**, **Load table…**; [Libraries](#libraries)) · **Export ›** (the file formats…, [below](#export); **Libraries it uses…**, **Every library…**; **Load recipes…**, **Load table…**, **Structure report…**; **Export options…**: the cross-section library, bolt library and load table the formats take) · **Plugins ›** (**Plugin manager…**, [below](#plugins)) · **Close** (the structure: the start page again; greyed out with unsaved changes), **Quit** (⌘Q; asks first with unsaved changes) |
| **Edit** | **Undo** (⌘Z), **Redo** (Shift+⌘Z), each naming what it undoes · **Copy …** (⌘C), **Cut …** (⌘X), **Paste** (⌘V): a joint's detail, a member end, a member's data, a plate ([Copy, cut and paste](structure-tools.md#copy-cut-and-paste)) · **Delete selected…** (Delete or Backspace: everything selected, with what goes with each, asked first; one undo step), **Clear selection**, **Select ›** (this panel, face, arm, group, everything above: [Select](structure-tools.md#select)) · **Tools ›** (**Tool inventory** (E), then every tool of the 3D view by its group — *Select and edit*, *Geometry*, *Body* —, its hotbar key 1–9 shown, the one held marked; the menu stays open until a tool is chosen) |
| **View** | **Fit the view** · the main panels ticked (**3D view**, **Detail view**, **Inspector**, **Design steps**, **Libraries**) · **Tables ›** (every other panel, ticked, under a grey heading per menu; one of another structure kind greyed out, why on hover) · **Display options ›** (**Rigid links**, **Profiles as placed**, **Joints by their details**, **Joints with clashes**, **Volumes on the strings**, **Load arrows**, **Deformed**, **Reactions**, **Usage legend**) · **UI scale ›**, **Reset layout** |
| **Geometry** | **Structure kind ›** · its panels · **Add a point**, **One string below the point**, **Two strings to one wire point** |
| **Body** | its panels (Pole not for a tower without a pole; for a pole without joints and members only Pole and Extensions, and no actions) · **Add a joint**, **Add a member**, **Point on the joint** · **Symmetry ›** (none, or a mirror; **Make symmetric**) |
| **Design** | in the order of the work, panels and actions together: *Feet* — **Support the feet (pinned)**, Supports · *Members* — **Create the members from the outline…**, **Choose the members…**, Member cross-sections, Groups, Cross-sections & materials, **Orient angles…**, **Continuous members…** · *Joints* — **Detailing practice…**, **Bolt grade…**, **Lay out joints…**, **Review the joints left…**, Joint details, Member details · *To hand over* — Weight & quantities, **Structure report…** · *Pole* — Pole design (not for a tower without a pole). For a pole without joints and members: Pole design, Cross-sections & materials and the report |
| **Loads** | **Load case editor**, **Load table**, **Line loads** · **Add a load case**, **Take the line's load cases**, **Store the line's cases…**, **Load cases from a design code…** ([Plugins](#plugins)), **Read the line's values again** |
| **Results** | **FE results** · **Run the cases**, **Cancel the run** · **Structure report…** |
| **Help** | **User guide…** (the manual on this computer, as in OHL-Design — the book built by `mdbook build`, else its sources in `docs/`, nothing fetched from the internet), **Start from scratch (tutorial)…** ([the tutorial](../tutorial/index.md) of the line application), **Glossary…** · **Design steps** (the panel) · **Controls ›** (the 3D view's and the Detail view's mouse and keys, the shortcuts) · **About OHL-Structure** (version, licence, the licences of the libraries in it) |

The conventions, as in OHL-Design: an entry ending in **…** opens a
dialog or asks first; a panel never does (it opens, or comes to the
front). An entry greyed out says why on hover — the work menus without
a structure open say *Open a structure first*. A tick menu (View and
its submenus, Structure kind, Symmetry, Tools) stays open while you
tick; a long one scrolls within the screen. An action is named as the
tool doing the same (*Add a joint* in Body, on the Joints panel and as
the hotbar's tool) and shows that tool's icon; it brings its panel to
the front. **Undo**, **Redo** and **Save** are icon buttons at the
right of the menus (⟲ ⟳ 💾, the icons of OHL-Design's quick bar; their
names and shortcuts on hover). Shortcuts are written ⌘ on macOS, Ctrl
elsewhere.

A **right-click** in the 3D view on a joint, member or point selects it
and opens its menu: its name, **Inspector**, **Open in the Detail view**
(a tower's joint or member), **Point on the joint** (a joint),
**Copy …**, **Cut …**, **Paste** (a joint or a member),
**Insert a joint** (a member, at the Insert a joint tool's fraction),
**Link to a joint…** and **Unlink** (a point), **Delete…** (asked
first). On an object of a selection of several, or where there is
nothing, with something selected: the selection's menu (**Inspector**,
**Delete selected…**, **Clear selection**). A right-click on a panel's
**tab**: **Dock on the left (text and edit)**, **Dock on the right
(views)**, **Float in a window of its own** (as OHL-Design's pages).

Under the menus, the **header**: the file's name (its full path and the
structure's id and name on hover), *\* unsaved* when it has changes, the
level as a badge (**Level 3 — full design**, **Level 4 — joint details**),
**what is known of the design** ([below](#what-the-header-says-of-the-design))
and the next step as a button, **Next: …**: the first open or failing step
of the [Design steps](#design-steps), done or opened by a click (its hover
says why); for a placed structure, its loads (a link to Line loads).

#### What the header says of the design

A complete file is not a design that stands (since 2026-12-21; before, the
header said *ready to calculate*). The button says what is known now, worked
out from the file, the load table and the last run; its hover says more, a
click opens the panel where the next thing is done:

| The button | Colour | When | A click opens |
|---|---|---|---|
| **not complete** | orange | something is missing before a calculation | Design steps |
| **no load case** | orange | the load table is empty: nothing can be calculated | Load case editor |
| **not calculated** | orange | there are load cases, no run | FE results |
| **calculating…** | orange | a run is going on | FE results |
| **results out of date** | orange | the structure, its loads, **End releases** or **Bolt slip** changed since the run | FE results |
| **calculation failed** | red | the last run did not start (why: the hover) | FE results |
| **calculated: 3 members over 100 %** (or the pole, joints not passing, cases not solved) | red | something fails in a case | FE results |
| **calculated: 87 %, not on the safe side** | violet | nothing fails, but a check is NOT ON THE SAFE SIDE, a part has no usage, or a case lacks a wire of the line: the usage may be too low | FE results |
| **calculated: 87 %, 1 of 12 cases** | orange | nothing fails, only some of the cases were run | FE results |
| **calculated: 87 %, passes** | green | every case of the table solved, everything checked, nothing over 100 % | FE results |

The usage is rounded up. *Passes* is about what a run checks: the members
(and at level 4 the joints) or the pole's shaft, for the load cases there
are. A run does not check the foundation ([OHL-Foundations](foundations-app.md) does), the base plate and anchors, nor
whether the load cases are all that a design needs; the hover says so.

Under the header, the **panels**, docked as in the line application:
drag a panel's tab to move it (beside another, above, below, into
another group, or out as a window of its own), drag the borders to size
them, close one with its ×. **View** ticks each panel to show or hide it
(the menu stays open while ticking), **UI scale ›** sizes the whole
window's text and controls (90 % to 150 %; the menu stays open; kept
for the next start). **View › Display options ›** gathers what the 3D
view draws: **Rigid links** shows or hides the
rigid links, **Joints by their details** (off by default; a
tower's joints coloured green complete, orange partly assumed, red no
connection data — see [Joint details](structure-joints.md)), **Joints with clashes** (off by default; a
tower's joints where steel runs into steel in red — see
[Clashes](structure-joints.md#clashes)), **Volumes on the strings** (off by default)
draws the shapes of the strings' insulator assemblies — fittings, horns,
rings — on the strings as they hang in still air, grounded grey,
electrified orange, insulated pale (placed as OHL-Design places them on
the solved strings; see [Volumes on the
strings](structure-library.md#volumes-on-the-strings)), **Load arrows**
(a Loads panel in front; their scale in the load panels), **Deformed**
and **Reactions** (FE results in front; the deformed shape's scale in
FE results) and the **Usage legend**. The load and results panels keep
their own ticks beside the scales (the same settings). **Reset layout** puts every panel
back, and **Fit the view** shows the whole structure. The arrangement is
kept for the next start. By default (2026-11-04) the window has **two
panes**: on the **left the text and edit panels** as tabs — the
**Inspector**, the **Design steps**, Joints and Members, and the panel of
the file's level in front (Points & strings at level 1, Supports at
level 3), so that every title shows whole (2026-11-11; the others — Wire points & sets,
Generators, Groups, the load table, FE results, Line loads, … — open
there too, from their menus, in front); on the **right the 3D view**
with its hotbar. The **Detail view** opens as a **tab on top of the 3D
view** (not a third pane): opening a joint or member in it shows it in
place of the 3D view, its **Joint details** or **Member details** in
front on the left; **‹ 3D view** above the drawing (or **Escape**, once
nothing of the Detail view's own is left to undo) brings the 3D view
back, the Detail view staying open as the tab beside it; closed, the 3D
view shows again. A panel opened from a menu that is not open goes to
its side (a view on the right, the others on the left). Panes you move,
split or float stay yours: the arrangement is kept as you left it.
**Reset layout** brings back the two panes. An arrangement kept by an
older version gives way to this one once when it is that version's
default as it opened (the 3D view in the middle, the Inspector on its
right, the tables below, the Detail view beside the 3D view); one you
had changed is kept. The load recipes'
columns and fields are named in words (*Line case*, *Self weight*, *One
sided*); hovering one gives the key it has in the file
(`line_case`…).

The last message (what an action did, or why not) is at the bottom of
the window, and shows as a **notice** at the bottom right, above the 3D
view's tool hotbar (it never covers a tool): a success or
information fades after a few seconds, an **error stays** until its
**×** is clicked (a long one scrolls in a box of fixed height, so the ×
stays in reach).

**Tables**: the column headers are in sentence case and carry the unit
(*x [m]*, *Weight [N]*, *Transverse [kN]*); the cells show the bare
numbers, right-aligned, and a number is dragged or typed as before.
Value fields have a darker inset fill and a frame, buttons the raised
fill. A table wider than its panel shows its scroll bar (the first
column scrolls with the others).

| Menu | Panels |
|---|---|
| View (its main panels) | **3D view**, **Detail view**, **Inspector**, **Design steps**, **Libraries** (closed by default) |
| **Geometry** (level 1) | **Points & strings** (Attachment points, Strings), **Wire points & sets** (Wire points, Sets), **Structure fields** |
| **Body** (level 2) | **Joints**, **Members**, **Generators**, **Pole**, **Extensions** |
| **Design** (level 3) | **Supports**, **Member cross-sections**, **Groups**, **Cross-sections & materials**, **Pole design**, **Joint details**, **Member details** (with the **Detail view**, a tab on top of the 3D view) |
| **Loads** | **Load case editor**, **Load table**, **Line loads** |
| **Results** | **FE results** |

The level of the file decides the panel in front when it opens: Points &
strings at level 1, Joints at level 2 (the Pole for a pole), Supports
at level 3 (Pole design for a pole). Panels closed by default (Structure
fields, Pole, Extensions, Cross-sections & materials, Pole design) open from
their menu or from View.

- **Design steps**: [below](#design-steps).
- **3D view**, in the structure's own axes: x to the right of the
  line (red), y ahead (green), z up (blue), 0;0 at the centre, the ground
  grid at the level of the feet and a compass. **Attach joints** are
  ringed in orange, **support joints** marked with a green triangle, and
  each attachment point at an offset from its joint is joined to it by
  its **rigid link**, a magenta rod (none at zero offset; View › Display
  options › Rigid links). A click **selects** a joint,
  point, wire point, rigid link (it selects its attachment point, and the
  view writes its joint, offset and length in magenta — and, after a run, its
  moment in the case shown) or member, Shift + click selects another,
  Shift + drag draws a box around several; a
  right-click opens the menu of what is under the pointer, or of the
  selection ([above](#the-window)). A **double-click on a row's name** in
  the tables on the left (joints, members, points, wire points) also
  turns the 3D view onto it (2026-11-04): centred on the joint or point,
  a few metres away, or on the member with its length in view; the
  direction looked from stays. The view's notes are written in the
  colour of what they are about, without a box. A click never moves anything: a joint or point
  moves only with the **Move** tool held (below). A drag elsewhere turns
  the view, a right-drag pans, the wheel zooms — the **Orbit** navigation,
  the default. **View › Navigation** (2026-11-12; built, in active
  development, not approved yet; kept between runs) also offers **CAD**,
  as in common CAD programs:

  | Mouse or key | Orbit (default) | CAD |
  |---|---|---|
  | Shift + left drag | a box that selects what is in it | the same |
  | left drag | turn the view | nothing (the Move tool: drag a joint or point) |
  | right drag | pan | nothing (right-click: the menu) |
  | middle drag | pan | pan |
  | Shift + middle drag | pan | turn about what is under the cursor (else the plane through the point looked at) |
  | wheel | zoom | zoom towards the cursor; it never changes the tool |
  | double middle-click | — | the whole structure (as Fit) |
  | Detail view, close-up | drag turns, wheel zooms | Shift + middle drag turns, wheel zooms, double middle-click turns it back (it has no pan) |
  | 1–9, a click on a hotbar slot, E, Escape | hold a tool, the inventory, let go | the same |

  The "?" and Help › Controls describe the scheme chosen. The buttons at the top
  left turn it to a **standard view**: **Front** (looking along +y,
  ahead), **Side** (looking along −x, from the right of the line),
  **Top** (from above, ahead up) — these three in parallel projection —
  and **Iso** (from the back left and above, in perspective); **Fit**
  (and View › Fit the view) shows the whole structure as it opens. **?**
  shows the controls and the axes' colours on hover. **The snap point**
  (2026-11-12; built, in active development, not approved yet): while
  the pointer moves over the view, a semi-transparent **red dot** with a
  ring marks what a click there would pick — a joint, point or wire
  point itself, or the nearest point of a member or rigid link as drawn;
  it may sit a few pixels from the pointer (a click picks within the
  snap distance); no dot, nothing to pick. It is found with the click's
  own search, so the dot and the click never disagree. While the
  **Move** tool drags a joint or point, the dot shows where it lands
  (snapped to the grid or onto a joint). **View › Show the snap point**
  (default on) shows or hides it, **View › Snap distance (px)** (default
  14: the view picks within 2 px less, 12 as before) sets how far a
  click reaches; both are kept, and shared in look with OHL-Design. The
  Detail view has no dot yet. The loads of the
  case shown (while a load panel was the last clicked) or the results
  (while FE results was) are drawn over the structure; with the members
  coloured by usage, a **legend** at the bottom right gives the colours
  (over 100 %, 90 to 100 %, under 90 %, no capacity). Without the usage,
  steel drawn **red** does not fit at a joint yet: a line at the bottom
  right says so (it is no strength result; rest the pointer on a member
  for its words).
  **Profiles as placed** (2026-11-05; built, in active development, not
  approved yet): at level 3 every member is drawn as its steel — its
  cross-section turned by its roll, an angle seated with its leg bolted
  on what it bolts onto, the steel stopping where it is cut short of the
  work point — exactly as the Detail view places it (Design › Joint
  details). An end seated on a member is seated with or without bolts
  given (since 2026-11-05; before, an end without bolts lay on its work
  line), on that member **where it is drawn** (since 2026-11-20: a
  redundant on a diagonal that is itself seated on the leg lies on the
  diagonal's face; before, it was drawn as if the diagonal lay on its work
  line, off it by the diagonal's seat — the clash check and the joint
  checks now see it where it lies). A **built-up section** is drawn as its parts (since
  2026-11-10): two angles in a star heel to heel with the gap between
  them open, four in a cross, two angles or two channels back to back —
  in the 3D view, the Detail view's close-up and its face view alike
  (before, as one body with the space between them filled). An angle
  **bolted onto a built-up member of angles** (a star, a cross, two back
  to back) is seated on the one angle of it that faces it and cut short
  of that angle (since 2026-11-11; before, it ran uncut to the work
  point through the leg): on the leg running out on the brace's own
  side, not in the gap between two backs (the gusset's place), on the
  face its roll turns it to — where its legs are more than 25° off the
  leg's it is cut but not seated, and Joint details says by how much to
  turn it. For the drawings, the bolts' places and the bolts' lengths
  only: no capacity, usage or force follows from it. Not seated yet: a
  built-up member that is itself the brace (two angles back to back
  astride a leg or a gusset), an end onto two channels, onto an I or H,
  onto a plate that lies on a built-up leg (the plate stays through the
  work point). The plates, splices' covers and **bolts** are drawn with them
  (the bolts once they are a few pixels wide; each through its own leg,
  orange where the layout is partly assumed). Near, its edges and its
  work line (thin) show; far, the work lines are drawn over it as
  before. A member without a
  cross-section is drawn as its work line; hovering a member says how
  it is drawn. On a large tower the profiles follow an edit after a
  moment (worked out beside the window). View › Display options ›
  Profiles as placed turns them off.
- **Hotbar and tools** (as in OHL-Design; each tool step by step:
  [OHL-Structure tools](structure-tools.md)): nine slots at the bottom of
  the 3D view, each a tool; a click on a slot or the keys **1–9** hold
  one, **Escape** lets go of it (Select again), **E** (or the slots'
  **E** button, or Edit › Tools › Tool inventory) opens the **inventory** of
  every tool: drag one onto a slot, drag a slot onto another to swap
  them, or into the inventory to empty it (right-click empties a slot
  too). The slots and the slot held are kept for the next start. The
  tool held is named in a **strip above the view** with what a click
  does and its options. The tools: **Select** (a click selects; the
  default), **Edit** (2026-11-02: a joint, member or point clicked
  opens where it is edited — its fields in the Inspector, brought to the
  front, and its row in its table; a tower's joint or member, once asked, in
  the Detail view with its details on the left — 2026-11-03; with the Detail
  view shown already, there at once, not asked — 2026-11-04), **Move** (drag a joint or point to move it, snapped to the
  grid — **snap** in the strip — or onto a joint; one undo step per
  drag), **Add a point** (on a joint clicked, else at the top of the stick
  figure), **One string below the point** (below the point clicked; **string length** in
  the strip), **Two strings to one wire point** (click two points),
  **Link** (the Link tool, [Geometry](structure-geometry.md#attachment-points-joints-and-the-link-tool)),
  **Add a joint** (above a joint clicked, or where you click — in the
  plane facing you through the structure's middle, snapped), **Add a
  member** (click two joints; the next member starts at the second),
  **Delete** (what is clicked, asked first); in the inventory also
  **Two strings to one wire point** (in the default hotbar before
  2026-11-02, the Edit tool now in its place), **Insert a joint** (click a member; **at** in the strip)
  and **Symmetry** (the body's symmetry and **Make symmetric** in the
  strip). Every change a tool makes is one undo step. Edit › Tools lists
  them all by group with their keys; the Geometry and Body menus have
  the same actions under the same names, on what is selected.
- **Inspector**: [below](#inspector).
- **Panels of tables**:

| Menu | Tables | Tools |
|---|---|---|
| **Geometry** (level 1) | **Points & strings** (Attachment points, Strings), **Wire points & sets** (Wire points, Sets), **Structure fields**: [Geometry](structure-geometry.md) | the [tools row](structure-geometry.md#the-tools-row): **Add a point**, **One string below the point**, **Two strings to one wire point**, **Link**, **Delete selected…** |
| **Body** (level 2) | **Joints**, **Members**, **Generators**, **Pole**, **Extensions**: [Body](structure-body.md) | the [tools row](structure-body.md#the-tools-row): **Add a joint**, **Add a member**, **Point on the joint**, **Delete selected…**; the members' **group** |
| **Design** (level 3) | **Supports**, **Member cross-sections** (with the analysis settings), **Groups**, **Cross-sections & materials** (Cross-sections, Materials, Cross-section library), **Pole design**, **Weight & quantities**: [Design](structure-design.md) | **Support the feet (pinned)**; the windows **Choose the members…**, **Create the members from the outline…**, **Continuous members…** |
| **Loads** (any level) | **Load case editor**: the structure's load cases (name, description, strength factor, the sentence of what each does), their line forces (a line case: a library case's unfactored forces, vertical / transverse / longitudinal factors, sets, a tick per point) and loads on the structure itself (self weight, wind on the body, ice and additional weight, point loads), and loads in the older form when a case has some. **Load table**: the line's forces, then the cases evaluated, per case and point, member or joint | **+ Case**, **Duplicate**, **🗑 Case**, **Mirror wind**, **Add line forces**, **Add wind**, **Add ice**, **Add point load**, **+ Load** and **Convert** (older form), 🗑; **Import / Export recipes…** (`.ohlslc` or CSV), **Import / Export table…** (CSV), **Store in the structure file…**; the case shown drawn as arrows (**m per kN**) |
| **Results** (level 3): **FE results** | The usage per check (members, pole) with the governing case; per case: the governing member, the largest displacement, Σ loads and Σ reactions, reactions per support, members with axial force and usage, the pole check | **▶ Run** (one case or every case), **Extension** (solved again when changed), **Cancel**, **Report…**; deformed shape (**Deformed ×**), usage colours, reactions in the view |
| **Loads**: **Line loads** | Started for a placed structure: the line's values per point and case, the other places of the structure with their governing values ([Line loads](structure-loads.md#line-loads)); opened alone: what it would show | — |

### Design steps

**View › Design steps** (beside the Inspector; Help › Design steps; since
2026-12-21 in place of the *To do* list; built, in active development, not
approved yet): what the structure still needs, **in the order of the work**,
each step with its state in numbers and a button that does it or opens where
it is done. Worked out from the file, the load table and the last run each
time; nothing is stored, and nothing forces the order: edit what you like,
the list follows.

![The Design steps of an invented lattice structure over 100 %: the check is the next step, open, with the failing members and Choose the members; the steps above it ticked, below it the joints, what the program does not look at, and the report](../images/structure-app/structure-design-steps.png)

The next step — what fails, else the first that is open — stands in a frame and is
unfolded; a click on another step's title unfolds it. The sign beside a
title: ✔ the structure has it, ○ still to do, ✖ something fails, ⚠ a result
may be too good or is not known, – nothing the program checks here.

A lattice (or portal) structure:

| Step | What it says | Its buttons |
|---|---|---|
| **Attachment points** | how many points and strings; a point on no joint of the members (tick it in the peak or crossarm generator, or link it); ⚠ a point whose strings' loads do not reach the members | Attachment points |
| **Body** | joints and members; none yet | Propose the body… ([the whole of it in one window](structure-body.md#body-from-the-attachment-points)), Generators |
| **Feet** | how many joints are supported; none: the structure stands on nothing. A joint on a `spring` alone does not count | Support the feet (done at once, pinned), Supports |
| **Load cases** | how many, and whether from the line or *typed by hand, not from a line* | Loads without a line… ([one table](structure-loads.md#loads-without-a-line)), Load case editor |
| **Cross-sections** | members without one | Create the members…, then Choose the members… |
| **Angles turned** | how many angles [Orient angles](joint-layout.md#orient-angles) would turn into the faces: with them turned anyhow most joints cannot be laid out | Orient angles… |
| **Check** | not calculated, out of date, what fails (one line per cause, with the worst of it and how many more there are; a click selects that member and shows its result; far beyond the limit it reads *over 1000 %*), or the largest usage. ✔ only when every case ran and everything checked passes | Calculate (every case), Choose the members… when members fail, Results |
| **Not on the safe side** (after a run) | every such note of the run, the parts checked in part only or not at all | Results |
| **Every height** (with height extensions) | a run is of one height: which, and how many there are; what an extension still lacks | Results, Extensions |
| **Joints** (optional) | member ends without a connection: until every end has one the members are checked in the simple form and no joint is (level 4) | Lay out joints…, Joint details |
| **Not looked at by the program** | foundation (calculated in [OHL-Foundations](foundations-app.md)), stubs, base plates and anchors; how far it moves; a structure not quite straight; vibration and fatigue; whether the load cases are all a design needs | — |
| **Weight and report** (optional) | the report carries what fails and what is not on the safe side | Structure report…, Weight & quantities |
| **Into the line** (optional) | saved or not; the line application reads a saved file again | Save |

A pole described by its shaft has **Shaft** and **Material and wall**
instead of the body, the feet, the cross-sections, the angles and the
joints; under *Not looked at* are its arms and their fixing, slip and flange
joints, openings, the embedment and base plate, how far the top moves,
vibration and fatigue.

**Worth a look (n)**, folded at the end, lists what reads but may be an
oversight, never counted as missing: a joint on one member or none, two
members crossing without a joint (X-bracing bolted at the crossing is a
common case), an extension without members. Each line is a link: it brings
its panel and table to the front, picks the row and selects the object. The
panel's **Design steps: user guide ↗** opens this section.

### Inspector

**View › Inspector**: what is selected, with its fields to edit. Every
change goes through the same edits as the tables (one undo step; a
value dragged is one step). Nothing selected: a one-line hint. Its
**Inspector: user guide ↗** opens this section.

![The Inspector on a joint of the example lattice tower: its position, kind, support, the members meeting it and the points linked to it](../images/structure-app/structure-inspector-joint.png)

| Selected | Its fields |
|---|---|
| a **joint** | **x**, **y**, **z** (m); **kind** (auto / attach / support, as in [Joints](structure-body.md#joints)); **support** (— / pinned / fixed, as in [Supports](structure-design.md#supports)); **members** meeting it; **points linked** to it |
| a **member** | **joints**, **length [m]**, **group**, **made by** (read only); **cross-section**, **kind** (as in [Member cross-sections](structure-design.md#member-cross-sections)); **k** (tick + 0.1–5; unticked: the buckling lengths from what braces the member, as the hover says: [theory](../theory/asce10.md#buckling-lengths-from-what-braces-the-member)); **roll** (with a cross-section: degrees −180–180 turning it about its axis after its orientation, its analysis axes turning with it; **−90°**, **+90°**, **180°**, and **Lay flat** — the turn that lays its leg bolted flat on what it bolts onto); **design data** (`[member.design]`: effective length ratios, end eccentricity and restraint, leg slenderness, bolts, class, crossing partner — read by the capacity method; shown, edited in the file; *— (the method's assumptions)* when none) |
| an **attachment point** | **x**, **y**, **z**; its **joint** and its offset x, y, z — the rigid link, with its length and moment arm; its **strings**; **Link to a joint…** (the Link tool on this point), **Unlink** (it keeps its place, linked to no joint) ([Attachment points, joints and the Link tool](structure-geometry.md#attachment-points-joints-and-the-link-tool)) |
| a **wire point** | **x**, **y**, **z** (typed only when no string reaches it); the **length** of each string ending there (0.01–50 m, its assembly's when it has one); its **set**; its **counterweight [N]** (0–1 000 000) |
| several of one kind | the coordinates they share (one that differs says *differ*) or, for members, their **cross-section** and **kind**: a change is written to each, one undo step |

![The Inspector on a member: its joints, length, group, the generator that made it, cross-section, kind, k, roll with its quarter-turn and Lay flat buttons, and its design data](../images/structure-app/structure-inspector-member.png)

![The Inspector on an attachment point: its position, its joint and offset (the rigid link with its length and moment arm), its strings, Link to a joint and Unlink](../images/structure-app/structure-inspector-point.png)

## Geometry, Body and Design

The panels of the Geometry, Body and Design menus, each with its user guide ↗ opening its section:

- [Geometry](structure-geometry.md): Structure kind, [Points & strings](structure-geometry.md#points--strings) (attachment points, strings, [post insulators](structure-geometry.md#post-insulators-on-the-structure)), [Wire points & sets](structure-geometry.md#wire-points--sets), [Structure fields](structure-geometry.md#structure-fields), [attachment points, joints and the Link tool](structure-geometry.md#attachment-points-joints-and-the-link-tool).
- [Body](structure-body.md): [Joints](structure-body.md#joints), [Members](structure-body.md#members) and their groups, [Generators](structure-body.md#generators), [Symmetry](structure-body.md#symmetry), [Pole](structure-body.md#pole), [Extensions](structure-body.md#extensions).
- [Design](structure-design.md): [Supports](structure-design.md#supports), [Member cross-sections](structure-design.md#member-cross-sections) with the analysis settings, [Groups](structure-design.md#groups), [Cross-sections & materials](structure-design.md#cross-sections--materials), [Pole design](structure-design.md#pole-design), [Choose the members](structure-design.md#choose-the-members), [Create the members from the outline](structure-design.md#create-the-members-from-the-outline), [Continuous members](structure-design.md#continuous-members), [Weight & quantities](structure-design.md#weight--quantities).

How the generators, extensions and a pole's outline are placed: [Structure geometry](../theory/structure-geometry.md).

## Joints, loads and results

The panels and windows of the Design menu's joint details, the Loads
menu and the Results menu, each with its user guide ↗ opening its
section:

- [Joint details](structure-joints.md): [Joint details](structure-joints.md#joint-details)
  (a tower's joint: the connections table, bolts, plates, welds, its
  checks), [Member details](structure-joints.md#member-details), [the
  Detail view](structure-joints.md#the-detail-view) and [its
  tools](structure-tools.md#the-detail-views-tools),
  [Clashes](structure-joints.md#clashes); the joint windows of the Design
  menu: [Orient angles](joint-layout.md#orient-angles), [Bolt
  grade](bolt-grade.md), [Lay out joints](joint-layout.md), [Detailing
  practice](detailing-practice.md), [Review the joints
  left](joint-review.md), [Solve the
  clashes](joint-layout.md#solve-the-clashes), [Use this detail at
  other joints](joint-layout.md#use-this-detail-at-other-joints).
- [Loads](structure-loads.md): the [Load case
  editor](structure-loads.md#load-case-editor), the [Load
  table](structure-loads.md#load-table), [Line
  loads](structure-loads.md#line-loads), [Store in the structure
  file](structure-loads.md#store-in-the-structure-file), [Load cases from
  a design code](structure-loads.md#load-cases-from-a-design-code), [the
  line's load cases](structure-loads.md#the-lines-load-cases-the-library).
- [Results](structure-results.md): [FE results](structure-results.md#fe-results),
  the [pole check](structure-results.md#pole-check), the [structure
  report](structure-results.md#structure-report).

## Undo, saving, closing

Every change is one edit of the file, undone with **⌘Z** (Ctrl+Z) or
**Undo** and made again with **Shift+⌘Z** (Shift+Ctrl+Z) or **Redo**; the Edit
menu names the edit. A value dragged in a table or the Inspector, or a
point dragged in the view with the Move tool, is one step. Comments and the order of the file are kept.

**Save** (⌘S, Ctrl+S) writes the file (and the typed loads beside it); **Save as…** (Shift+⌘S, Shift+Ctrl+S) another
one, which is then the file edited. A file that does not read (the error
is shown in red) is not saved. A crash or a power cut while saving leaves the
file of before or the new one, never half of one. Closing the window with unsaved changes
asks first ([Unsaved changes](#unsaved-changes)). **File › Close** closes the structure and shows the start page again; with unsaved changes it is greyed out (save or undo them first).

### Unsaved changes

**What it does**: asks before the window closes (its close button,
File › Quit, ⌘Q) while the structure has changes not saved.
**Unsaved changes: user guide ↗** opens this section.

| Control | What it does |
|---|---|
| **Save and close** | saves them as **Save** does, then closes; a file that does not save (the error shown in red in the window) stays open |
| **Close without saving** | closes; the changes since the last save are lost |
| **Cancel** (or the window's ×) | keeps the window open, nothing changed |

### The file changed

**What it does**: asks before **Save** writes over a file another program
wrote since it was opened here (OHL-Design, a text editor, a synchronised
folder), or that is not there any more. Nothing is written until one of
these is pressed.

![The window The file changed: type-01.ohls was written by another program since it was read here; Overwrite, Take the file's, Save as and Cancel](../images/structure-app/structure-file-changed.png)

| Control | What it does |
|---|---|
| **Overwrite** (a file gone: **Write it anew**) | writes the structure as it is here; what the other program wrote is lost |
| **Take the file's** (not for a file gone) | the structure as the file says it now; **Undo** brings your changes back |
| **Save as…** | writes yours into another file, which is then the file edited |
| **Cancel** (Escape) | nothing is written, your changes stay, not saved |

Asked by **Save and close**, the window closes once the file is saved.

### The name is taken

**What it does**: asks before **File › Import** writes over other files of
the same names in the folder the libraries are read from (in a project, its
own). One question for all of an import, with their list; a file with the
very same content is no question.

| Control | What it does |
|---|---|
| **Overwrite** | the files there are replaced by the new ones |
| **Keep both** | the files there stay; each new one gets the free name shown (`-2`, `-3`, … added). Greyed out where a cross-section, a material or an assembly of one id is in both files (the window names it), since two files with one id do not read together |
| **Cancel** (Escape) | nothing is imported |

### About OHL-Structure

**What it does**: Help › About: the program's name and **version**, what
it is (one structure file, `.ohls`, from level 1, the stick figure, to
level 3, the full design, and level 4, the joint details; its loads and
its finite-element results) and its licence — free software under the
GNU Affero General Public License v3.0 or later. **Libraries of others and their
licences…** opens the list of what the program holds of others, each with its
licence (`THIRD-PARTY-NOTICES.txt`; greyed out in a build from the sources,
which has none until `tools/third_party.py` writes it). **About:
user guide ↗** opens this section; Help › User guide opens the manual on this computer.
Give the version when you report a problem. It has no setting.

## Libraries

A structure reads these libraries — each, but the structure templates, where
the line application and `ohl line` keep them for a structure's folder:

| Library | Files | Read from (and imported into) |
|---|---|---|
| Cross-section libraries | `.ohlsec` | `--sections` (a folder), else `Sections/` beside the structure file |
| Bolt libraries | `.ohlb` | `Bolts/` beside the structure file (2026-11-02; [format](structure-library.md)); started from a project, the project's bolt libraries (library kind `bolts`), written there and kept in the project when imported there |
| Insulator assemblies | `.ohli` | `--insulators`, else the structure's folder and its `Insulators/` (imported into `Insulators/`) |
| Poles | `.ohlp` | beside the structure file |
| Structure models | `.ohlfe` | beside the structure file |
| Load-case recipes | `.ohlslc` | beside the structure file |
| Structure templates | `.ohlpt` | `StructureTemplates/` beside the structure file (`PylonTemplates/`, the name before 2026-10-21, still read) |
| Kept details | `.ohlkd` | `Details/` beside the structure file (2026-12-21, [Kept details](structure-tools.md#kept-details)); the invented examples shipped in `libraries/details` are offered too |

The structure templates are kept apart in the two applications: OHL-Structure
reads and imports them in `StructureTemplates/` beside the structure file;
the line application's structure builder reads the project's own in a
`Structure templates` folder beside the line. **New structure…** offers only
the templates shipped with OpenOHL (or another template file chosen); a
template chosen gives the id and the name (`<template>-suspension`, its
name), unless typed over. *Empty* asks the kind (lattice tower, pole,
portal, other). The new structure opens on its next step: a lattice
tower's Generators, a pole's outline. **Copy the example cross-sections,
bolts and insulators beside it** (ticked by default) puts the shipped examples
into `Sections/`, `Bolts/` and `Insulators/` beside the new file (a file there
is kept), so the cross-section lists are not empty to start with.

**Shipped with OpenOHL** (2026-12-25, built, in active development, not
approved yet), at the top of the Libraries panel, lists every cross-section
and bolt library that comes with the program: first those **to start with**
([European angles, channels, tubes and steels](section-library.md#the-libraries-to-start-with),
[metric bolts](structure-library.md#metric-bolts-to-start-with)), then the
**examples, with invented values**. **Bring** copies one beside the structure;
*there* stands at those already there. The same names are in **File › Import ›
Cross-section libraries** and **Bolt libraries**. The list is open while the
structure has no cross-sections or no bolts.

![The Libraries panel with the list Shipped with OpenOHL: the European profiles and metric bolts to start with, the invented examples below them](../images/structure-libraries-start.png)

**File › Import ›** and **File › Export ›** (2026-11-03: before, File ›
Libraries):

- **Import › *library kind* ›** *A file…* or *The files of a folder…*: every
  file is read and checked first, then copied into the folder of the
  table ([asked first](#the-name-is-taken) where that folder has another
  file of the same name). A file that does not read
  — a typo, a wrong unit — or a cross-section or assembly whose id another file
  of that folder has already stops the import with nothing copied; so does
  (2026-12-25) a **material** of a cross-section library whose id another file
  there has, or a second table of wind factors, since the whole folder would
  not read any more: both files are named; give the material another id, or
  leave it out where it is the same steel. (Bolt libraries may repeat an id:
  the file first by name counts, and it is said.) The
  reasons are shown in a window (they scroll in a box of fixed height).
  The libraries are read again at once (the load panels' member areas,
  the strings' assemblies, the pole's cross-sections). Started from a project
  (**Open in OHL-Structure…** in the line application), the folders are the project's
  working copy: the line application notices the new files within half
  a second, stores them into the project and reads its libraries again.
  Load-case recipes and structure templates are not project libraries: they
  stay in the working copy and are not stored into the project.
- **Export › Libraries it uses…**: into a folder chosen, in the line
  application's layout — `structures/` (the structure file as edited,
  its pole and model), `sections/` (each cross-section library with only the
  cross-sections the structure names and the materials they use, comments
  kept), `insulators/` (its assemblies), `structure-templates/` (the template
  it was built from). **Export › Every library…** writes every file read.
- **View › Libraries**: the **Libraries** panel (its user guide ↗ opens
  this section) lists per
  kind the files read and where from, each with its ids (a cross-section
  library's cross-sections, with how many the structure uses), why a file does
  not read, and at the top what the structure **names that no library
  has**: cross-section ids (members, extension members, the pole) not defined
  in the file's own `[[section]]` tables nor in a library, insulator
  assemblies, the pole file, the structure model. A recipes file has
  **Take its cases** (into the structure file, one undo step). **⟳
  Reload** reads the folders again. Nothing here changes a result; a
  library missing a cross-section the structure names leaves that
  member without a capacity (FE results: grey) and its member wind
  without an area.

![The Libraries panel of the example tower: Reload, every library the structure names is there, then per kind the files read and where from, each with its ids and how many the structure uses](../images/structure-app/structure-libraries.png)

## Plugins

### Plugin manager

![The Plugin manager with a plugin folder of three plugins not built: the folders, each plugin with its version, tier, extension points, what it does in OHL-Structure and its status, Details, and the buttons to install, add a folder and reload](../images/structure-app/structure-plugin-manager.png)

**File › Plugins › Plugin manager…** (also on the start page) lists the plugins
as the line application's does — the plugins installed for you (in the
line application's data folder, `plugins/` — still the folder named "OLS
CAD", kept from before the rename so nothing is lost) and those of the folders added — each with its version,
tier, extension points, **what it does in OHL-Structure** (greyed with
the reason where nothing applies), its status (or why it cannot be used:
another interface version, its entry file not built…), **Details** (what
it describes, loaded in each of its worlds; in a box that scrolls),
**Help** when the plugin ships its own pages (a menu since 2026-12-06:
**Home**, its overview, first, then each of its other pages; opened in the
browser, [Help pages](../development/plugins.md#help-pages); *help pages
left out* names those that cannot be used, the plugin works without them) and,
for an installed one, **Remove**. **Install from a folder…**, **Add a
plugin folder…**, **Reload**. The tick turns a plugin on or off.

The folders added and the plugins turned off are **shared with the line
application** (`settings.toml` in the plugin folder): a plugin added or
turned off in one is so in the other (the other reads it when its plugin
manager is opened, or with Reload).

| Control | What it does |
|---|---|
| the tick before a plugin | turns it on or off (shared with OHL-Design); a plugin turned off adds nothing here (no design code in Loads › Load cases from a design code…) |
| **Details** | what the plugin describes, loaded in each of its worlds, in a box that scrolls |
| **Help** ▾ | the plugin's own pages (**Home** first), opened in the browser — only when the plugin ships them |
| **Remove** | (an installed plugin) removes it, asked first |
| **Install from a folder…** | copies a plugin's folder into your plugins folder |
| **Add a plugin folder…** | a folder whose plugins are listed (kept, shared with OHL-Design); **✖** beside a folder: stop using this folder (dropped from the list) |
| **Reload** | reads the folders and the shared settings again |

What applies here:

| Extension point | In OHL-Structure |
|---|---|
| `design-code` | **Loads › Load cases from a design code…**: its load cases taken as recipes ([Load cases from a design code](structure-loads.md#load-cases-from-a-design-code)) |
| `check` | listed: member and joint code checks will run here; nothing to run yet |
| `io` | file formats of the line: they take the line's export model, not a structure — listed greyed under File › Export |
| `terrain`, `project`, Python scripts | the line application's |

## Export

**File › Export ›** (each format's entry ends in "…": it asks where) writes the structure as it is in the window (unsaved
edits included) for another program. It needs **level 3**: joints,
members with cross-sections, a supported joint.

| Entry | File | Meant for |
|---|---|---|
| **IFC4 — analysis model with load cases, and members (analysis programs)** | `.ifc` | analysis programs reading the IFC structural analysis view (nodes and members), BIM viewers |
| **IFC4 — members with their profiles** | `.ifc` | BIM viewers, coordination |
| **IFC2x3 — members for steel-detailing programs** | `.ifc` | steel-detailing programs that take a reference model in IFC2x3 only |
| **SAF (xlsx) — analysis model with load cases (analysis programs)** | `.xlsx` | analysis programs reading the Structural Analysis Format |
| **CSV tables** | a folder | anything else: `materials`, `sections`, `nodes`, `supports`, `members`, `load_cases`, `loads`; with joint details `connections` and `plates`; the bill of materials `bill_of_materials` ([Weight & quantities](structure-design.md#weight--quantities)) |
| **Bill of materials (xlsx)** | `.xlsx` | the weight and quantities: the bill, every part, the joints not defined, the notes ([Weight & quantities](structure-design.md#weight--quantities)) |

Pre-alpha, in active development: the exports are checked with free tools (IfcOpenShell's IFC validation, a reader of the SAF workbook; [Structure exports › Checks with free tools](../development/structure-exports.md#checks-with-free-tools)), but no exported file has been imported into another program yet. Sample files to try in other programs are in `examples/exports/`.

File-format plugins turned on are listed under the entries, greyed: they
write the line's export model, not a structure.

Members carry their cross-sections as real profiles (angles, channels, I
cross-sections, tubes, round bars, polygonal tubes) when the cross-section comes from
the [cross-section library](section-library.md); a cross-section given only by its
values (`[[section]]`) has no shape (IFC: the member's axis only; SAF: a
square of the same area, its values given).

A tension-only member that bends (`bending = true`) is written as a
frame — no format here has a member that is both — with its tension-only
behaviour as information (IFC: the property set `OHL_Member` and the
analysis member's description; SAF: the member's layer; CSV: the
`bending` column); set it up as tension-only in the other program if it
must drop out there. A member not design-checked (`check = false`) is
written as any other, flagged the same way (`Check` false, "not
checked", the `check` column). See
[Structure exports](../development/structure-exports.md#tension-only-members-that-bend-and-members-not-checked).

**Moments on the joints** (since 2026-12-25): an attachment point beside
its joint and a fixed post insulator turn the joint as well as pull it; the
IFC4 analysis model, SAF and the CSV tables carry that moment with the
force, load case by load case. The message after the export names the
largest: look for it in the other program, which bends the members there
too little if it did not read the moments. Where only bars (trusses,
tension-only members) meet the joint nothing takes a moment: it is left out,
as in OHL-Structure's own check, and the message says NOT ON THE SAFE SIDE. More:
[Structure exports](../development/structure-exports.md#moments-on-the-joints).

**Bolts and gusset plates** (a tower with [joint details](structure-joints.md):
a file with `[[connection]]` or `[[plate]]`): both IFC files carry
them, the IFC2x3 one too. Per joint an assembly named after the joint
holds its bolts (each with its diameter, its length under the head, a
head, a shank and a nut; property set `OHL_Fastener`: joint, member,
end, grip, hole, grade, library bolt) and its plates (the outline
extruded by the thickness; `OHL_Plate`, with `WeldedTo` for a plate of a welded plate) and a splice's covers (2026-11-05: "splice cover", `OHL_Splice`); a member of a continuous part names its part (`OHL_Member.Part`), and the CSV export lists the parts (`parts.csv`) and the covers (`splices.csv`). They are where the **Joint
view** draws them: a member bolted onto a leg or a plate is **seated** — its solid
moved across so that its leg lies on the leg it bolts onto, as in the
drawings — when its bolted ends agree on that shift; otherwise its solid
stays on its axis and its bolts move with it. The analysis model (IFC4)
always keeps the axes. A plate without an outline in the file lies
as the Joint view draws it (on the corner leg, around its bolts;
assumed). SAF has no bolts or
plates; CSV gives the connections and plates as the file does. A file
without connections and plates is exported exactly as before.

### Export options

![The Export options window: the cross-section library, the bolt library and the loads the exports take, each with Choose… and its user guide button](../images/structure-app/structure-export-options.png)

**File › Export › Export options…** (a window; 2026-11-03: before,
under the entries of the menu) sets what the exports take besides the
structure, until the program is started again; nothing in the structure
file changes, only what the exported files hold:

- **Cross-section library**: by default the window's (`--sections`, else the
  `Sections` folder beside the file — the one the load panels use);
  **Choose…** takes another file.
- **Bolt library**: by default the window's (the `Bolts` folder beside the
  file, as the Detail view); **Choose…** takes another
  `.ohlb` file. A connection naming a bolt takes its diameter and its
  head's and nut's sizes from it (else the drawing proportions).
- **Loads**: by default the **Load table panel's table**: for a placed
  structure (opened with **Open in OHL-Structure…** from the line) the line's values at
  that place, and the values typed over the table; for a structure opened
  on its own the recipes without line values (loads needing a line value
  are left out; the message says how many). Its `[[load]]` tables are
  case `model`. **Choose…** takes a load table written as CSV
  instead ([Structure load cases](structure-load-cases.md)).

The message at the bottom of the window says what was written. What each format
holds and leaves out: [Structure exports](../development/structure-exports.md).

The same from the command line:

```bash
ohl-structure-export examples/synthetic-line/Structures/type-02.ohls --format saf -o type-02.xlsx
ohl-structure-export tower.ohls --format ifc --sections libraries/sections --bolts libraries/bolts --loads loads.csv -o tower.ifc
```

`--format` is `ifc`, `ifc-members`, `ifc2x3`, `saf` or `csv` (`-o` a
folder); `--sections` takes library files or folders (the first giving an
id wins); `--bolts` bolt library files or folders (default: the `Bolts`
folder beside the file, when there is one); `--loads` a load table (CSV; without it the file's own recipes
without line values); `--timestamp` writes the export
time into IFC headers (without it, exports of the same file are
identical byte for byte).
