# Getting started

OpenOHL is pre-alpha: the engines and the applications are built, in
active development (not approved yet), and every result must be checked
by a qualified engineer. Get it from the release files or build it from
the sources: [Installing](installing.md). Its programs:

| Program | What it does | See |
|---|---|---|
| **OHL-Design** (`ohl-design`) | the line application: projects, the ground, routes, structures, wires, checks, drawings, versions, working on a network | [OHL-Design](desktop-app.md) |
| **OHL-Structure** (`ohl-structure`) | the structure application: one structure file, from detail level 1 to 4, its loads, results and joints | [OHL-Structure](structure-app.md) |
| **OHL-Foundations** (`ohl-foundations`) | what a structure stands on: foundations and ground, calculated under its loads and checked by a design code (in active development) | [OHL-Foundations](foundations-app.md) |
| **OHL-Server** | the admin app of a network's server: users, rights, lines, libraries | [OHL-Server](ohl-server.md) |
| `ohl` | the command line: every calculation without a window | [below](#command-line-tool) |
| `ohl-structure-export`, `ohl-structure-layout` | a level 3 structure as IFC, SAF or CSV; the joint layout of a structure file (`run`) and the joints it leaves, by reason (`left`) — without a window | [Export](structure-app.md#export), [Lay out joints](joint-layout.md#the-joints-left-by-reason) |

Where to go next: the [tutorial](../tutorial/index.md) (your first line,
step by step), the [workflows](workflow-line.md) (the order of the work,
each step linking its window), or the reference of a window from its
**user guide ↗** ([below](#help-in-every-window)).

## OHL-Design, the line application

**Starting it.** Installed: open **OHL-Design** (macOS: from
Applications; Windows: the Start menu; Linux: the `ohl-design` program of
the unpacked folder — [Installing](installing.md)). From the sources: on
macOS double-click **Start OHL-Design.command** at the top of the source
tree (it builds both applications), or

```bash
cargo run --release -p ohl-app                       # the start page
cargo run --release -p ohl-app -- examples/synthetic-line/synthetic-line.ohl.json \
    --terrain examples/synthetic-line/synthetic-survey.csv \
    --weather examples/synthetic-line/weather-cases.ohlwc
```

**The start page** ([The start page](project-windows.md#the-start-page)):
**New project from the starter template…** and **Open the example
(copy)…** for learning; **New project…**, **Open…**, **New project from
another program…**, **Plugins…**, **Connect to…** (a project
someone shares, or a network: [Connecting](connect.md)); the files opened recently.

**The window** ([Menus, quick bar and pages](desktop-app.md#menus-quick-bar-and-pages)):

- the **menus**, by task: **File, Edit, View, Project, Checks, Plans &
  sheets, Versions, Help** — the project's data under **Project** (Terrain,
  Structures, Sections, Criteria), the tools under **Edit › Tools**;
- right of them the **quick bar** (Undo, Redo, Save all, Fit views,
  Check wire clearances);
- the **pages** — 3D, Plan, Profile, Properties, Model, Next steps… —
  as tabs, dragged where you want them;
- the **tools**: hold one from the hotbar or the inventory (**E**), then
  click in the views ([Tools](tools.md)).

![OHL-Design with the example line: the layers on the left, the 3D view and the profile in the middle, the selected span's properties and its tensions in each weather case on the right](../images/ohl-design-window.png)

## OHL-Structure, the structure application

**Starting it.** Installed: open **OHL-Structure**; OHL-Design also
starts it on a structure (**Open in OHL-Structure…** in its
properties). From the sources: **Start OHL-Structure.command** (macOS),
or

```bash
cargo run --release -p ohl-structure-app --bin ohl-structure
cargo run --release -p ohl-structure-app --bin ohl-structure -- examples/synthetic-line/Structures/type-02.ohls
```

**Its start page**: **Open a structure…**, **New structure…**, **Open
the example**, **Plugins…** and the recent files
([Starting it](structure-app.md#starting-it)). **Its menus**: **File,
Edit, View, Geometry, Body, Design, Loads, Results, Help** — Geometry,
Body and Design follow the detail levels, each opening its panels
([The window](structure-app.md#the-window)); the order of the work:
[A structure from geometry to joints](workflow-structure.md).

## Help in every window

- **Title: user guide ↗** at the top of every window, panel, table and
  tool (*Vertical clearances: user guide ↗*, *Structures table: user
  guide ↗*…) opens **that window's section** of this manual: every
  control in the window's order, what it does and what changes in the
  results, a picture, and the theory it follows. A **(?)** beside a
  setting says more on hover.
- **Help** (both applications): **User guide…**, **Start from scratch
  (tutorial)…**, **Glossary…** — the manual on this computer (the built
  book, else its sources; nothing is fetched from the internet) —,
  **Controls ›** (the views' mouse and keys) and **About**; in
  OHL-Design also **Next steps**, in OHL-Structure **Design steps**.
- The words are those of the [Glossary](glossary.md): one name per
  object, in both applications, the files and this manual.

### A new line, step by step

The tutorial [Start from scratch — your first line](../tutorial/index.md)
goes through these steps one by one, with the starter template; here
they are in a few lines.

A line is made in the steps below, most needing the one before. Its layout is three kinds of record: a **route**, its **alignments** (each on one route), and the **alignment points** of each alignment, in order.

1. **The route** — File › New project (it starts with OpenOHL's [default weather and load cases](desktop-app.md#starting-from-nothing) — arbitrary values for checking, not from a design code — unless you untick them), then name its route (the first window of a new project asks for it; Project › Terrain › Routes later). A route is the path of the line; everything else is put on it.
2. **Its alignment and its points** — the New alignment tool is held: click its points in order (an existing alignment point is used as it is — shared, a junction; a survey or LiDAR point or a structure snaps; elsewhere you type E, N and height), Enter, choose its route (with no route yet, it offers to create one). Or place the points first with the **Add alignment point** tool (not connected), then pick them one after another with New alignment; **Edit alignment** later reroutes a stretch, extends an end, or branches off; or type them in Project › Terrain › Alignments and Project › Terrain › Alignment points.
3. **The ground and survey** — Project › Terrain › Terrain surfaces (TIN)…, LiDAR point clouds, then View › Fit views (the 3D view does not turn to new ground by itself). They can come before step 2 — the tutorial does so — to snap the points to them and give them the ground's heights.
4. **The structures** — Edit › Tools › **New structure from a template…** (the face of the structure: its crossarm levels and lengths; build the suspension type, switch to Strain, build the strain type), then the **Add structure** tool (Edit › Tools › Structures) and a click on the alignment's first point: in the structure window choose its type (the type button opens the structure picker), open **Also on other points of this alignment**, tick **All** and give the other points their types in the **Type** column (*(the type above)* takes the first point's) — one command; each turned along the line, then it stays as placed (Properties › Placement… › Put it on the line again). One at a time: the same tool, with nothing ticked there. They go on the route of the alignment they stand on.
5. **Their strings** — the Add string tool, or the structure's type.
6. **The wires** — the String wire tool: click the strings of a section in line order (each string's wire point has a set number: [the tutorial's drawing](../tutorial/04-strings.md)), Enter, the section's window; section by section, then the jumpers (the Add jumper tool, a click on the structure).
7. **The electrical systems**, then **the checks** (clearances, loads, …).

See [Routes and alignments](desktop-app.md#routes-and-alignments).

## Command-line tool

`ohl` runs every calculation without a window. `ohl --help` lists the commands, `ohl <command> --help` their options.

```bash
cargo run -p ohl-cli -- info               # version information
cargo run -p ohl-cli -- validate           # run all validation cases in benchmarks/
cargo run -p ohl-cli -- validate --list    # calculations available to cases
(cd plugins/examples/hello-wasm && cargo build --release --target wasm32-wasip2)
cargo run -p ohl-cli -- plugin info plugins/examples/hello-wasm   # the example plugin, built first
```

`ohl validate` exits with a non-zero code if any case fails or exceeds its time limit, and `--report report.md` writes a Markdown report.

What a command prints can be read by another program. One that stops reading early (`ohl project log FILE | head -2`) ends the command there, with nothing said and the exit code 141, as the shell gives for other programs: what the command would still have done is not done. Output that cannot be written for another reason (a full disk) is an error: said, exit code 2.

### What a check's exit status says

The commands that check the line — `ohl zones`, `ohl line` with rules (`--rules`, `--clearance`), `ohl tensions`, `ohl strings`, `ohl internal`, `ohl lightning`, `ohl ice-shedding`, `ohl thermal clearance-limit` and `clearance-check`, `ohl lidar vegetation` (a tree too near, or one that could fall onto a wire: 1; since 2026-12-28), `ohl clearance galloping` and `row` (a pair below the required clearance, a wire beyond the right of way: 1; since 2026-12-28), `ohl electrical magnetic`, `electric` and `fields` with a limit (over it on a profile, at a given point, on a grid or on a cut at the profiles' height above the ground: 1; a wire without a solution left out: 3; cuts and grids since 2026-12-31), `ohl structures fe` and `pole` (a member or a load case over 100 %: 1; a member without a capacity, or with part of its check not done: 3; since 2026-12-29), `ohl stringing` (a section or a state that could not be made: 3; since 2026-12-29), and `ohl network check-offline` (a result below what is required, or a field over its limit: 1; a part of the check, or the usage of a shared tower, not checked: 3; since 2026-12-30) — end with the same four codes (since 2026-12-24, in active development, not approved yet):

| Status | Meaning |
|---|---|
| **0** | everything was checked and everything is kept |
| **1** | something is not kept (whether or not something else was left unchecked) |
| **2** | an error: nothing to go by |
| **3** | nothing found that is not kept, **but not everything was checked** |

With 3 the output says what was left out, in lines that begin with *NOT CHECKED, NOT ON THE SAFE SIDE*: spans without ground under them or with too little beside them, a rule none of whose weather cases was run, a surface that is not there, a rule to LiDAR points without points, a section that could not be solved, the calculation method a rule file's `[check]` asks for in a check that does not take it. Before, such a run ended with 0, and `ohl line` with rules and the two thermal commands with 0 also where a rule was broken. A script that lets 0 and 1 through now stops at 3: give what is missing, or read the lines and decide.

**Scripts that run `ohl lidar vegetation`, `ohl clearance galloping` or `ohl clearance row` have to change** (2026-12-28): these ended with 0 also with trees too near, pairs below the required clearance or wires beyond the right of way, and with 1 only for an error. Now a finding gives 1 and an error 2. A script that takes 1 for a failed run must take 2 for it.

**The same for scripts that run `ohl structures fe`, `ohl structures pole` or `ohl stringing`** (2026-12-29): these ended with 0 also with members at 500 % or sections not made, and with 1 only for an error. Now 1 is a member or a load case over 100 %, 3 something not checked or not made, and 2 an error. Many structures end with 3, because part of a member's check is not done (*NOT ON THE SAFE SIDE: part of their check not done …*): the lines above the last one say what.

**And for scripts that run `ohl network check-offline`** (2026-12-30): it ended with 0 whatever it found, and with 1 for an error. Now 0 is every part checked and kept, and an error is 2. In its report `status` is now NOT ALL CHECKED also where only a note says NOT CHECKED, with `not_all_checked` empty; it was *every part checked* there. The report of the server's checks on a working set says the same.

| Command | What it does | See |
|---|---|---|
| `ohl info` | the program's version and build | — |
| `ohl validate` | runs the validation cases (`benchmarks/`) against their reference results; `--report FILE` writes the report | [Validation](../validation/report.md) |
| `ohl sagtension` | sag-tension of one tension section from a job file | below |
| `ohl line` | solves a line file in 3D: clearances, structure loads, usage, exports; given a project, with the libraries it keeps | [Line files](line-file.md), [Terrain and ground clearance](terrain.md), [Load cases](loads.md), [Project files](project.md) |
| `ohl zones` | vertical and radial clearances to the ground and LiDAR classes in the wind, by a rule file (the desktop clearance windows' check); given a project, with the libraries it keeps | [Terrain and ground clearance](terrain.md#vertical-and-radial-clearances-without-the-window-ohl-zones) |
| `ohl tensions` | the wire tension check: every span's tension against a factor of the wire's strength, by the `[[tension_rule]]` tables of a rule file; `--sag-to-limits`: the largest stringing tension of each section that keeps them | [Wire tension rules](terrain.md#wire-tension-rules-tension_rule), [Wire tensions](../theory/wire-tensions.md) |
| `ohl strings` | the string check: each string's load, swing and uplift, and the post insulators' ratings, by the `[[string_rule]]` tables | [String rules](terrain.md#string-rules-string_rule) |
| `ohl internal` | internal clearances: the conductors, jumpers and strings against the members of each structure's body, by the `[[internal_rule]]` tables | [Internal clearance rules](terrain.md#internal-clearance-rules-internal_rule), [Internal clearances](../theory/internal-clearances.md) |
| `ohl lightning` | lightning shielding: shielding angle or rolling sphere, per phase and span, by the `[[lightning_rule]]` tables | [Lightning shielding rules](terrain.md#lightning-shielding-rules-lightning_rule), [Lightning shielding](../theory/lightning-shielding.md) |
| `ohl ice-shedding` | the conductor jump when the ice drops, against the other wires of the span, by the `[[ice_shedding_rule]]` tables | [Ice shedding](analyses.md#ice-shedding-the-conductor-jump-when-the-ice-drops), [Ice shedding](../theory/ice-shedding.md) |
| `ohl safety-volume` | safety volumes for work near the line, written as DXF, IFC4 and KML/KMZ | [Safety volumes](safety-volumes.md), [Safety volumes](../theory/safety-volumes.md) |
| `ohl electrical` | `parameters` (series impedance with earth return, capacitance, sequence values), `magnetic`, `electric` and `fields` (the fields of the line's currents and voltages) | [Line parameters](analyses.md#electrical-line-parameters), [Magnetic field](analyses.md#electrical-magnetic-field), [Electric field](analyses.md#electrical-electric-field) |
| `ohl sheet-templates` | the sheet templates the drawings may use; with `--out`, written as `.ohlsheet` files | [Sheet templates](sheet-templates.md) |
| `ohl plugin` | `info`: loads a plugin of any kind and prints what it describes; `check`: checks a plugin folder as the applications will use it; `new`: a new plugin from a template; `wit`: the plugin interface's files; `points`: the extension points | [Plugins](../development/plugins.md) |
| `ohl drawing` | plan and profile sheets and profile exports | [Drawings](drawings.md) |
| `ohl structures` (or `ohl structure`) | `derive` structure types; `fe` frame/truss and `pole` analysis; `points` and `link`: a structure's attachment points and their joints; `analyse` / `report`: a structure's results and report from OHL-Structure's headless tool `ohl-structure-report` (asked in JSON, found next to `ohl`, on the `PATH` or through `OHL_STRUCTURE_REPORT`) | [Structure libraries](structure-library.md), [Structure analysis](structure-analysis.md), [OHL-Structure](structure-results.md#from-ohl) |
| `ohl code` | weather and load cases from a design-code plugin | [Design codes](design-codes.md) |
| `ohl thermal` | ampacity and clearance-limited temperature | [Thermal rating](thermal.md) |
| `ohl bom` | bill of materials and cost estimate | [Bill of materials](bom-and-cost.md) |
| `ohl parts` | bill of parts from a parts library, per part, route or structure; with `--against` another line (as built): each structure's status and what to order, dismantle or re-use; CSV and an exchange file | [Bill of materials › Parts](bom-and-cost.md#parts) |
| `ohl spot` | optimum structure spotting along a route | [Spotting](spotting.md) |
| `ohl staking` | the staking table: each structure's station, offset, line angle, spans, coordinates, ground and bearing, and the feet of the typed structures | [Staking table](staking-table.md#without-the-window-ohl-staking) |
| `ohl stringing` | the stringing chart of chosen sections over a range of temperatures (sag, horizontal tension, catenary constant, return-wave times; initial or final), or with `--pull` the clipping offsets of one pull | [Stringing charts](stringing-charts.md#on-the-command-line) |
| `ohl report` | reports as documents: the line summary, the criteria report or the structure heights flagged above a limit; a printable page, CSV, KML and shapefiles | [Reports](reports.md#on-the-command-line) |
| `ohl clearance` | galloping ellipses, blowout against the right of way | [Analyses](analyses.md) |
| `ohl lidar` | LAS/LAZ information, classification, vegetation, as-built wires | [Analyses](analyses.md), [Terrain](terrain.md) |
| `ohl project`, `ohl pointcloud`, `ohl surface` | the project file: commands, undo, versions, point clouds, terrain surfaces | [Project files](project.md), [Versions](versions.md) |
| `ohl formats`, `ohl import` | file formats for import and export | [Import and export](import-export.md) |
| `ohl crs` | coordinate systems | [Coordinate systems](coordinates.md) |
| `ohl serve` | hosts a project for several users | [Server mode](server.md) |

## Sag-tension of a tension section

```bash
cargo run -p ohl-cli -- sagtension examples/sagtension/drake-section.toml
cargo run -p ohl-cli -- sagtension examples/sagtension/drake-section.toml --units us --csv chart.csv
```

The job file names the wire type (from the `.ohlw` wire libraries in `libraries/cables/` — see [Wire library files](wire-library.md)), the spans (horizontal length and rise), the weather cases (temperature, radial ice, wind pressure), and either a fixed stringing tension or tension criteria. The report gives the ruling span, the governing stringing tension with the utilisation of every criterion, the tension and sag in each weather case, and a stringing chart; `--csv` exports the chart in SI units. A wire type with stress-strain curves adds, per weather case, the tension initially, after creep and after load with the governing final state, and takes the criteria on its curves, each with a `condition` (`initial`, `creep` or `load`); a `[sagging]` table adds the crew's [sagging outputs](sagging.md).

## Python

```bash
pip install ./crates/ohl-py
python -c "import ohl; print(ohl.convert('length', '1000 ft', 'm'))"   # 304.8
```

Quantities given as text must always carry a unit (`"1000 ft"`, `"16 N/m"`, `"-20 °C"`); a bare number is rejected rather than guessed.
