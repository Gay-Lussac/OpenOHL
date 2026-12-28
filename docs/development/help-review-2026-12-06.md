# Help review (2026-12-06): every window against the help-page pattern

The inventory for the full review of the manual: every window, table,
dialog, panel and tool window of **OHL-Design**, **OHL-Structure** and
**OHL-Server**, found from the code, with the page its help opens and how
far that page follows [Help pages](help-pages.md). The goal is a complete
manual of the software that people can use. The batches at the end
rework the pages; this page is updated as they land. Built, in active
development (not approved yet).

## The manual's structure (proposal)

*Built (batch M1, 2026-12-08): the book's summary follows it — Getting
started, Tutorial, Workflows, the reference of each application grouped
as its menus are, Theory manual, Validation, Glossary — and
`tools/check_summary.py` (run by `tools/check.sh`) checks that every page
is in it once and the parts keep that order.*

What a reader needs, in the order they need it:

1. **Getting started** — what OpenOHL is and its status
   ([Introduction](../introduction.md)); **installing** it (the release
   archives, or building from the sources); the **first project**
   ([tutorial part 1](../tutorial/index.md)); finding one's way around the
   window (menus, quick bar, pages, hotbar).
2. **Workflows, from start to finish** — one chapter per stage, each
   step linking to the reference section of the window it uses:
   - *OHL-Design*: project and ground (terrain, LiDAR, backgrounds,
     coordinates) → route and alignments → structures (types, placing,
     strings, spotting) → wires and sagging (weather cases, stringing,
     sag-tension, calculation settings) → checks (clearances, fields,
     analyses) → loads for the structures → drawings and exports
     (profile sheets, plans, staking table, bill of materials, files) →
     saving, versions, project lines, working on a network.
   - *OHL-Structure*: the model (points and strings, body, generators,
     pole, extensions) → loads (load cases, the line's loads) → analysis
     (FE results, flexibility) → members (choose the members, outline)
     → joints (lay out, practice, review, Detail view) → weight and
     exports.
   - *OHL-Server*: deploying a network's server → the admin app → signing
     in, working sets, offline work.
3. **Reference** — one page, or one section, per window, following the
   [pattern](help-pages.md), grouped as the menus are: OHL-Design (File,
   Edit, View, Line, Checks, Plans & sheets, Versions, Help; the tools;
   the tables; the library editors), OHL-Structure (File, Edit, View,
   Geometry, Body, Design, Loads, Results, Help; its tools), OHL-Server
   (its pages). The file formats (line file, wire, weather, load case,
   structure, section, sheet template, project, XML schema) in a part of
   their own.
4. **Theory manual** — one page per method, a section per parameter
   group (as now), each linked from the windows' sections.
5. **Glossary** — and an index of the windows by title.

### Compared with the manual as it is

*The state on 2026-12-06, when the review began; the state now:
[the audit again](#the-audit-again-2026-12-08-batch-m1).*

- **Getting started**: [Getting started](../user-guide/getting-started.md)
  starts from the sources (`cargo run`, the macOS start scripts) —
  **no page on installing a release** (the disk image, the command-line
  archive). The tutorial's chapter 0 says the same.
- **Workflows**: the tutorial covers OHL-Design from a new project to
  checks, loads and saving (chapters 1–10). **Missing**: a chapter on the
  ground beyond the starter template (LiDAR, TIN, backgrounds,
  coordinates); **drawings and exports** (profile sheets, plans,
  staking table, bill of materials — no tutorial chapter); the
  **OHL-Structure workflow** (chapter 9 only computes loads: no model,
  members or joints); the **network** workflow. The general pages
  ([OHL-Design](../user-guide/desktop-app.md), 1 084 lines;
  [OHL-Structure](../user-guide/structure-app.md), 2 138 lines) mix
  workflow, reference and design notes.
- **Reference**: 63 of the 175 windows have a help entry: 22 of
  OHL-Design's open a page of their own (the check windows reworked since
  2026-11-12, the plans and sheets, the network windows), the tool
  windows their tool's section, OHL-Structure's joint and member windows
  their pages, the admin app its page. The rest are described in a
  paragraph of a general page, in a cell of the menu table, by their file
  keys only, or not at all (list below).
- **Pages with no window** (they stay, as reference or workflow): the
  file formats ([line file](../user-guide/line-file.md),
  [wire library](../user-guide/wire-library.md),
  [weather](../user-guide/weather.md), [loads](../user-guide/loads.md),
  [structure library](../user-guide/structure-library.md),
  [section library](../user-guide/section-library.md),
  [structure load cases](../user-guide/structure-load-cases.md),
  [sheet templates](../user-guide/sheet-templates.md),
  [project file](../user-guide/project.md), [XML schema](../schema/ohl-line.md));
  the concept pages ([calculation level](../user-guide/calculation-level.md),
  [how load cases reach a structure](../user-guide/load-cases-to-structures.md),
  [shared towers](../user-guide/shared-towers.md),
  [design codes](../user-guide/design-codes.md)); the command-line and
  deployment pages ([network commands](../user-guide/network-commands.md),
  [server deployment](../user-guide/server-deployment.md)).
- **Windows with no section of their own**: Join two conductor paths
  (not described anywhere); Default values, Angles around structures,
  Wire colours from a plugin (only a cell of the menu table);
  Creep-Stretch, Bimetallic conductor model, the library editors, the
  load case form, String builder, New structure from a template
  (described by their file keys, not as windows); Merge duplicate
  weather cases, Presets of a plugin, Performed checks, Display weather
  cases, Sagging, Spot structures, Plugin manager, Python console,
  Operation log, Customize the quick bar, Join a server, Host this
  project, People and Roles (a paragraph or less); Thermal rating, Line
  parameters, Buildings (fields), Ice shedding, As-built wires, String
  checks (a section of a general page, no page of their own); the
  terrain, background, coordinate-system and LAS windows (sections of
  Terrain and Coordinates); the tables (one row each of a summary table,
  except Weather cases); OHL-Structure's panels (Points & strings to
  Weight & quantities: sections of the one OHL-Structure page, no help
  entry), Continuous members (opens the whole Joint details section),
  Libraries, Plugin manager, Export options, Load cases from a design
  code.
- **Orphan pages**: none — every page under `docs/` is in the book's
  summary.
- **Order**: the user guide's summary lists file formats, windows and
  concepts side by side (OHL-Structure between the structure library and
  the section library; Terrain after it; Coordinates and Import near the
  end). Proposed: the five parts above, the reference in menu order.

## How the table was made

- **Windows**: from the code — `egui::Window::new` titles, the docked
  panels (`dockable::Panel`), the pages (`Tab`), the tables
  (`TableKind`), the tools (`Tool`), the editor forms, the check windows,
  OHL-Structure's `Panel` and windows, OHL-Server's pages and windows.
  Small confirmations are grouped with the window they belong to.
- **Help opens**: the page and section the window's help entry opens in
  the code (`help::open_section`, `GUIDE`, `tool_ui::guide`,
  `TableKind::guide`, `help::tool_intro`). *none*: the window has no help
  entry; *Documented at* is then where the manual describes it.
- **Controls** (~): counted from the code of the window — `checkbox`,
  `DragValue`, `ComboBox`, `radio_value`, `selectable_value`, text
  fields, tick lists and scope pickers, the rule tables, the requirement
  fields, OHL-Structure's table cells; a table's editable columns. A
  widget drawn in a loop counts once; controls drawn by shared helpers
  may be missed. **Labels named on the page**: of the control labels
  found next to them in the code, how many appear in the section the help
  opens (first three words, case ignored) — a lower bound of "named and
  explained"; reading the section decides the rest.
- **Screenshot**: a PNG in that section (*stale?*: the window's code
  changed more than 30 days after the picture). **Illustration**: two or
  more drawings (SVG) — *yes*; one drawing or several pictures —
  *partly*. **Theory linked**: links into `docs/theory/` in the section;
  **controls with theory** (~) is at most that number.
- **Result columns**: the `check_ui::Col` columns (a table's derived
  columns) whose name appears in the section.
- **Size** to fix: S (an hour or so), M (half a day), L (a day or more),
  from the controls and result columns to describe and what is missing
  (no page, no help entry, no picture, no drawing, no theory link).
  *pilot*: the electric and magnetic field pages, reworked first;
  *taken*: the clearance windows' batch, already started.

## OHL-Design


### Electrical fields, lightning, thermal

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Magnetic field | Checks › Electrical › Magnetic field… | [magnetic-field](../user-guide/magnetic-field.md) | same | ~40 | 11 of 11 | yes | yes | 19 link(s) | ~19 | — | done (pilot): section to the pattern: picture, every control named, theory linked | done (pilot) |
| Electric field | Checks › Electrical › Electric field… | [electric-field](../user-guide/electric-field.md) | same | ~31 | 9 of 10 (the rest hover texts or another window's, read) | yes | yes | 22 link(s) | ~22 | — | done (pilot): section to the pattern: picture, every control named, theory linked | done (pilot) |
| Buildings (fields) | Checks › Electrical › Buildings (fields)… | [building-fields](../user-guide/building-fields.md) | same | ~14 | 6 of 6 | yes | partly | 2 link(s) | ~2 | 6 of 6 | D1: own page, help entry, Setup and Results pictures, drawing of the cuts and places, every control and column in a table, links to the field theories | done (D1) |
| Line parameters | Checks › Electrical › Line parameters… | [line-parameters](../user-guide/line-parameters.md) | same | ~9 | 5 of 5 | yes | yes | 6 link(s) | ~6 | 12 of 12 | D1: own page, help entry, two pictures, drawing of the rows, every setting with unit, default, range and effect, every column with its theory | done (D1) |
| Lightning shielding | Checks › Electrical › Lightning shielding… | [lightning-shielding](../user-guide/lightning-shielding.md) | same | ~4 | 2 of 2 | yes | yes | 1 link(s) | ~1 | 9 of 9 | D1: Setup and Results pictures added; page already to the pattern | done (D1) |
| Thermal rating | Checks › Thermal rating… | [thermal-rating](../user-guide/thermal-rating.md) | same | ~25 | 8 of 8 | yes | partly | 5 link(s) | ~5 | 23 of 23 | D1: own page (four pages of the window), help entry per page, seven pictures, drawing of the four pages, every setting and column; theory marks completed (what makes it safe), EN 50341-1 5.4.2.2.1 cited | done (D1) |

### Clearances and safety volumes

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Vertical clearances | Checks › Ground clearances › Vertical clearances… | [vertical-clearances](../user-guide/vertical-clearances.md) | same | ~22 | 10 of 11 (the rest hover texts or another window's, read) | yes | yes | 12 link(s) | ~12 | 8 of 8 | done (clearances batch): section to the pattern: picture, every control named, theory linked | done (clearances batch) |
| Radial clearances | Checks › Ground clearances › Radial clearances… | [radial-clearances](../user-guide/radial-clearances.md) | same | ~22 | 8 of 11 (the rest hover texts or another window's, read) | yes | yes | 9 link(s) | ~9 | 8 of 8 | done (clearances batch): section to the pattern: picture, every control named, theory linked | done (clearances batch) |
| Wire clearances (Clearances until 2026-12-09) | Checks › Wire clearances › Show results; quick bar ✔ | [wire-clearances](../user-guide/wire-clearances.md) | same | ~5 | 2 of 2 | yes | yes | 7 link(s) | ~5 | 9 of 9 | done (clearances batch): section to the pattern: picture, every control named, theory linked | done (clearances batch) |
| Internal clearances | Checks › Internal clearances… | [internal-clearances](../user-guide/internal-clearances.md) | same | ~16 | 5 of 8 (the rest hover texts or another window's, read) | yes | yes | 8 link(s) | ~8 | 9 of 9 | done (clearances batch): section to the pattern: picture, every control named, theory linked | done (clearances batch) |
| Safety volumes | Checks › Safety volumes… | [safety-volumes](../user-guide/safety-volumes.md) | same | ~20 | 3 of 4 (the rest hover texts or another window's, read) | yes | yes | 10 link(s) | ~10 | 7 of 7 | done (clearances batch): section to the pattern: picture, every control named, theory linked | done (clearances batch) |
| Distance between conductors | Checks › (check plugin) › Distance between conductors… | [distance-between-conductors](../user-guide/distance-between-conductors.md) | same | ~14 | 2 of 3 (the rest hover texts or another window's, read) | yes | yes | 8 link(s) | ~8 | 30 of 30 | done (clearances batch): section to the pattern: picture, every control named, theory linked | done (clearances batch) |
| Under unequal wind | Checks › (check plugin) › …under unequal wind… | [distance-between-conductors](../user-guide/distance-between-conductors.md) | same | ~14 | 2 of 3 (the rest hover texts or another window's, read) | yes | yes | 8 link(s) | ~8 | 30 of 30 | done (clearances batch): section to the pattern: picture, every control named, theory linked | done (clearances batch) |

### Analyses and other checks

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Galloping ellipses | Checks › Galloping ellipses… | [galloping](../user-guide/galloping.md) | same | ~1 | 1 of 1 | yes | yes | 2 link(s) | ~1 | 8 of 8 | D1: Setup and Results pictures added; settings are the parameter file (described) | done (D1) |
| Ice shedding | Checks › Ice shedding… | [ice-shedding](../user-guide/ice-shedding.md) | same | ~13 | 8 of 8 | yes | yes | 5 link(s) | ~5 | 11 of 11 | D1: own page, help entry, two pictures, drawing of the jump, every rule field and column; same-span pairing marked NOT ON THE SAFE SIDE | done (D1) |
| Wire tensions | Checks › Wire tensions… | [wire-tensions](../user-guide/wire-tensions.md) | same | ~6 | 3 of 3 | yes | yes | 4 link(s) | ~4 | 7 of 7 | D1: Setup and Results pictures added; page already to the pattern | done (D1) |
| String checks | Checks › String checks… | [string-checks](../user-guide/string-checks.md) | same | ~13 | 7 of 7 | yes | partly | 6 link(s) | ~6 | 10 of 10 | D1: own page and theory page, help entry, two pictures, drawing, every rule field and column; no strength factor marked NOT ON THE SAFE SIDE (EN 50341-1 10.7) | done (D1) |
| Vegetation and danger trees | Checks › Vegetation… | [vegetation](../user-guide/vegetation.md) | same | ~18 | 3 of 4 (the rest hover texts or another window's, read) | yes | yes | 2 link(s) | ~2 | 8 of 8 | D1: Setup and Results pictures added; settings in the field tables (rendered controls checked) | done (D1) |
| As-built wires | Checks › As-built wires… | [as-built-wires](../user-guide/as-built-wires.md) | same | ~6 | 5 of 5 | yes | partly | 2 link(s) | ~2 | 8 of 8 | D1: own page, help entry, two pictures, drawing of the fit, every setting and column | done (D1) |
| Performed checks | Checks › Performed checks… | [performed-checks](../user-guide/performed-checks.md) | same | ~11 | 3 of 3 | yes | no | none | ~0 | 8 of 8 | D1: own page, help entry, picture, every control and column; no theory: no calculation; no drawing of the effect; no theory link | done (D1) |
| Plugin check windows (generic) | Checks › (plugin submenu) › (check)… | none | [analyses#distance-between-conductors-in-the-span-check-plugins](../user-guide/analyses.md#distance-between-conductors-in-the-span-check-plugins) | ~0 | — | — (no window) | no | none | ~0 | — | D1: no window of its own: the known checks open the Distance between conductors windows (their page); unknown checks greyed (said in Analyses); no help link; no screenshot | done (D1) |

### Loads, weather, sagging, calculation settings

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Structure loads | Checks › Compute structure loads | [structure-loads-window](../user-guide/structure-loads-window.md) | same | ~21 | 9 of 9 | yes | partly | 4 link(s) | ~4 | 14 of 14 | D2: Setup and Results pictures, a table per section and for the footer, both result tables explained, theory page Structure loads from load cases | done (D2) |
| Load cases per group | Project › Structures › Load cases per group… | [load-cases-per-group](../user-guide/load-cases-per-group.md) | same | ~9 | — | yes | partly | 1 link(s) | ~1 | — | D2: picture of a group, drawing of the union of groups, theory link; labels drawn by helpers (counted ~, all named in its sections) | done (D2) |
| Load cases of every structure by a design code | Project › Structures › Load cases of every structure by a design code… | [line-made-cases#load-cases-of-every-structure-by-a-design-code](../user-guide/line-made-cases.md#load-cases-of-every-structure-by-a-design-code) | same | ~16 | — | yes | no | 1 link(s) | ~0 | — | done (2026-12-23): page of its own, help entry, screenshot | done (2026-12-23) |
| Foundations of every structure | Project › Structures › Foundations of every structure… | [foundations-of-a-line#open-the-table-from-ohl-design](../user-guide/foundations-of-a-line.md#open-the-table-from-ohl-design) | same | ~5 | — | yes | no | none | ~0 | — | done (2026-12-24): page of its own, screenshot | done (2026-12-24) |
| Load cases library (load case form) | Project › Structures › Load cases… | [load-case-library](../user-guide/load-case-library.md) | same | ~27 | 8 of 8 | yes | partly | 11 link(s) | ~11 | — | D2: own page (Load cases library), help entry, every section a table of its controls, three pictures, drawing, theory page with EN 50341-1 sources | done (D2) |
| Weather case groups | Project › Criteria › Weather case groups… | [weather-case-groups#weather-case-groups](../user-guide/weather-case-groups.md#weather-case-groups) | same | ~4 | 2 of 2 | yes | no | 1 link(s) | ~1 | — | D2: own section, help entry, picture, every control in a table, theory link; no drawing: a group is a list for picking and changes no result; no drawing of the effect | done (D2) |
| Merge duplicate weather cases | Project › Criteria › Merge duplicate weather cases… | [weather-case-groups#merge-duplicate-weather-cases](../user-guide/weather-case-groups.md#merge-duplicate-weather-cases) | same | ~3 | — | yes | no | 1 link(s) | ~1 | — | D2: own section, help entry, picture, every control in a table, what follows a merge; no drawing: renames only | done (D2) |
| Display weather cases | View › Display weather cases… | [weather-case-groups#display-weather-cases](../user-guide/weather-case-groups.md#display-weather-cases) | same | ~3 | 3 of 3 | yes | partly | 3 link(s) | ~3 | — | D2: own section, help entry, picture, drawing of the mirrored wind | done (D2) |
| Creep-Stretch | Project › Criteria › Creep-Stretch… | [creep-and-bimetallic#creep-stretch](../user-guide/creep-and-bimetallic.md#creep-stretch) | same | ~7 | 3 of 3 | yes | partly | 2 link(s) | ~2 | — | D2: own section, help entry, picture, drawing of the two final states, theory links | done (D2) |
| Bimetallic conductor model | Project › Criteria › Bimetallic conductor model… | [creep-and-bimetallic#bimetallic-conductor-model](../user-guide/creep-and-bimetallic.md#bimetallic-conductor-model) | same | ~3 | 1 of 1 | yes | partly | 2 link(s) | ~2 | — | D2: own section, help entry, picture, drawing of the three models (benchmark values), marks | done (D2) |
| Calculation options | Project › Criteria › Calculation options… | [calculation-options](../user-guide/calculation-options.md) | same | ~8 | 6 of 6 | yes | partly | 9 link(s) | ~8 | — | D2: own page, help entry, three pictures, drawing of four choices, a table per group with times and safe-side marks | done (D2) |
| Default values | Project › Criteria › Default values… | [default-values](../user-guide/default-values.md) | same | ~1 | — | yes | no | 9 link(s) | ~1 | — | D2: own page, help entry, pictures, every row (16) in a table with unit, default, range, effect and theory (rows drawn by a helper: counted ~1) | done (D2) |
| Parameters per route | Project › Criteria › Parameters per route… | [route-parameters#parameters-per-route](../user-guide/route-parameters.md#parameters-per-route) | same | ~4 | — | yes | yes | 3 link(s) | ~3 | — | O17 C3 (2026-12-10): own page, help entry, picture, every control in the text, theory page | built |
| Design code | Project › Criteria › Design code… | [design-codes#the-design-code-window](../user-guide/design-codes.md#the-design-code-window) | same | ~2 | — | yes | no | 1 link(s) | ~1 | — | D2: own section, help entry, picture, every control in a table, theory link on the factors; no drawing: it writes files | done (D2) |
| Presets of a plugin | Plugin manager › Presets… | [design-codes#presets-of-a-plugin](../user-guide/design-codes.md#presets-of-a-plugin) | same | ~6 | 3 of 3 | yes | no | 2 link(s) | ~2 | — | D2: own section, help entry, picture, both tabs in a table, theory links on a rule distance; no drawing: values only; no drawing of the effect | done (D2) |
| Sagging (Properties of a section) | select a section › Properties | [sagging#the-sagging-panel](../user-guide/sagging.md#the-sagging-panel) | same | ~5 | 1 of 1 | yes | partly | 1 link(s) | ~1 | — | D2: own section, help entry, picture, every control and every column in a table, transit drawing | done (D2) |
| Stringing chart | Project › Sections › Stringing chart… | [stringing-charts#1-what-it-gives](../user-guide/stringing-charts.md#1-what-it-gives) | same | 14 (rendered) | 14 of 14 | yes | partly | 1 link(s) | ~5 | 19 of 19 | built 2026-12-12: own page, pictures, every control and column in a table, theory | — |
| Clipping offsets of a pull | Project › Sections › Clipping offsets of a pull… | [stringing-charts#clipping-offsets-of-a-pull](../user-guide/stringing-charts.md#clipping-offsets-of-a-pull) | same | 4 (rendered) | 4 of 4 | yes | partly | 1 link(s) | ~2 | 7 of 7 | built 2026-12-12: own section, pictures, every control and column in a table, theory, the sign said | — |
| Reports | Plans & sheets › Reports… | [reports#1-report](../user-guide/reports.md#1-report) | same | 3 (rendered) | 3 of 3 | yes | partly | 1 link(s) | ~6 | every column of the table in a table | built 2026-12-12: own page, pictures, every control and column in a table, NOT ON THE SAFE SIDE said | — |
| Wire colours from a plugin | Project › Sections › Wire colours from a plugin… | [wire-colours](../user-guide/wire-colours.md) | same | ~7 | 1 of 1 | yes | partly | 1 link(s) | ~1 | — | D2: own page, help entry, picture, drawing of the line codes, every control in a table | done (D2) |

### Structures, spotting, libraries

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Staking table | Project › Structures › Staking table… | [staking-table#staking-table](../user-guide/staking-table.md#staking-table) | same | ~2 | 2 of 2 | yes | partly | none | ~0 | 26 of 26 | done (D3): complete (own page, pictures) | done (D3) |
| Spot structures | Project › Structures › Spot structures… | [spotting#in-the-application](../user-guide/spotting.md#in-the-application) | same | 11 (rendered) | 11 of 11 | yes | yes | 5 link(s) | 8 of 11 | 7 of 7 | done (D3): complete (D3): every setting with unit, default, range and theory; result columns, totals and notes; the new line | done (D3) |
| Angles around structures | Project › Structures › Angles around structures… | [angles-around-structures](../user-guide/angles-around-structures.md#angles-around-structures) | same | 8 (rendered) | 8 of 8 | yes | partly | 1 link(s) | 1 of 8 | — | done (D3): complete (D3): own page; nothing computed changes (said, with the formula) | done (D3) |
| New structure from a template | Edit › Tools › New structure from a template… | [new-structure-from-a-template](../user-guide/new-structure-from-a-template.md#new-structure-from-a-template) | same | 18 (rendered; + *a type built before…* when there are some) | 18 of 18 | yes | partly | 2 link(s) | 2 of 18 | — | done (D3): complete (D3): own page; what blocks Save; what it builds | done (D3) |
| Structure editor (pylon editor page) | a structure without a type › Edit; a type's Structure view | [structure-screen](../user-guide/structure-screen.md#the-structure-screen) | same | 19 tools (rendered) + table columns (~26) | all | yes | partly | 5 link(s) | ~5 | — | done (D3): complete (D3): own page (moved from the desktop page), every tool and table column with unit and range; drag rules, Edit window, OHL-Structure, a type opened alone | done (D3) |
| String builder | Edit › String builder…; String library table | [string-builder](../user-guide/string-builder.md#string-builder) | same | 33 kinds (rendered 40) | 33 of 33 | yes | partly | 2 link(s) | ~2 | — | done (D3): complete (D3): own page; presets and fittings, every field with range; what the shapes change | done (D3) |
| Put the project's strings in a library | Project › Structures › Put the project's strings in a library… | [structure-library#put-the-projects-strings-in-a-library](../user-guide/structure-library.md#put-the-projects-strings-in-a-library) | same | 4 (rendered) | 4 of 4 | yes | no | 1 link(s) | ~1 | — | done (D3): complete (D3) | done (D3) |
| Structure picker | type button of Add structure / Edit; Structures table | [structure-picker](../user-guide/structure-picker.md#structure-picker) | same | 9 kinds (rendered) | 9 of 9 | yes | no | none | — | 9 of 9 | done (D3): complete (D3): own page (moved from the desktop page) | done (D3) |
| Library editors (Wires, Insulator assemblies, Structure library, Weather cases) | Libraries › … | [library-editors](../user-guide/library-editors.md) (a section per library) | same | ~31 kinds (rendered per page) | all; fields by the file pages | yes | partly | 8 link(s) | wire model, behaviour, graph | — | done (D3): complete (D3): own page with a section per library; header controls, wire model and bimetallic choices, the graph, the structure views; the load case form stays with D2 | done (D3) |
| Bill of materials: wires | Plans & sheets › Bill of materials › Wires… | [bom-and-cost#in-the-application](../user-guide/bom-and-cost.md#in-the-application) | same | 13 (rendered 9 + Options 2, Run again, Full report) | 13 of 13 | yes | partly | 3 link(s) | ~2 | 27 of 27 | done (D3): complete (D3): controls, the totals' columns and notes; cut and order lengths drawn | done (D3) |
| Join two conductor paths | Add jumper between two paths | [join-conductor-paths](../user-guide/join-conductor-paths.md#join-two-conductor-paths) | same | 9 (rendered, both steps) | 9 of 9 | yes | partly | 1 link(s) | — | — | done (D3): complete (D3): own page (it was described nowhere) | done (D3) |
| Colour tool | any colour cell or colour button | [colour-tool](../user-guide/colour-tool.md#colour-tool) | same | ~30 kinds (rendered 49) | all | yes | partly | none | — | — | done (D3): complete (D3): own page (moved from the desktop page) | done (D3) |

### Tools and their windows

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Inventory — tools | E; quick bar | [tools#the-inventory](../user-guide/tools.md#the-inventory) | same | 2 + 26 tool tiles (rendered) | all | yes | no | none | — | — | done (D4): complete (D4): a table of its parts, every tool linked to its section | done (D4) |
| Editor: structure (Add structure / Edit on a structure) | tool Add structure, Edit | [tools-structures#add-structure](../user-guide/tools-structures.md#add-structure) (Placement… too) | same | 19 (rendered; 23 as post support) | 19 of 19 | yes | partly | 4 link(s) | 6 of 19 | — | done (D4): complete (D4): every control with unit, default, range and effect; drawing of the base, height adjustment and orientation; post support and foot movements; Edit on a structure is the structure screen (D3) | done (D4) |
| Editor: string (Add string / Add post insulator / Edit) | tools Add string, Add post insulator, Edit | [tools-structures#add-string](../user-guide/tools-structures.md#add-string); Edit: [tools-general#edit-on-a-string](../user-guide/tools-general.md#edit-on-a-string) | same | 27 (Edit, rendered); 29 (Add string); 30 (Add post insulator) | 27 of 27; 29 of 29; 30 of 30 | yes | no | 10 link(s) | ~1 | — | done (D4): complete (D4): every control with unit, default, range and effect; Edit opens its own section (wiring fixed); the limits are compared by String checks (the page said not checked) | done (D4) |
| Editor: section (String wire / Edit on a section) | tool String wire, Edit | [tools-wires#string-wire](../user-guide/tools-wires.md#string-wire); Edit: [tools-general#edit-on-a-section-a-span](../user-guide/tools-general.md#edit-on-a-section-a-span) | same | 21 (rendered; + sag span, unstressed lengths per span when shown) | 21 of 21 | yes | no | 8 link(s) | 9 of 21 | — | done (D4): complete (D4): every control with unit, default, range and effect; what a new section copies; Edit opens its own section (wiring fixed) | done (D4) |
| Editor: jumper (Add jumper / Edit) | tool Add jumper, Edit | [tools-wires#add-jumper](../user-guide/tools-wires.md#add-jumper); Edit: [tools-general#edit-on-a-jumper](../user-guide/tools-general.md#edit-on-a-jumper) | same | 17 (rendered; + clamp rows per clamp) | 17 of 17 | yes | no | 9 link(s) | 9 of 17 | — | done (D4): complete (D4): every control with unit, default, range and effect; Edit opens its own section (wiring fixed) | done (D4) |
| Editor: alignment point (Edit) | tool Edit on an alignment point | [tools-general#edit-on-an-alignment-point](../user-guide/tools-general.md#edit-on-an-alignment-point) | same | 12 (rendered) | 12 of 12 | yes | no | 1 link(s) | 1 of 12 | — | done (D4): complete (D4); Edit opens its own section (wiring fixed) | done (D4) |
| Editor: span point, spacer (Add on span / Edit) | tool Add on span, Edit | [tools-wires#add-on-span](../user-guide/tools-wires.md#add-on-span); Edit: [tools-general#edit-on-a-span-point](../user-guide/tools-general.md#edit-on-a-span-point), [#edit-on-a-spacer](../user-guide/tools-general.md#edit-on-a-spacer) | same | 13 (Add on span, rendered; 21 with an object and advanced; spread +3); spacer 11 (code) | all | yes | partly | 9 link(s) | ~4 | — | done (D4): complete (D4): every control with unit, default, range and effect; spacer table; Edit opens its own sections (wiring fixed) | done (D4) |
| Move structure | tool Move structure (M) | [tools-structures#move-structure](../user-guide/tools-structures.md#move-structure) | same | 7 (rendered) | 7 of 7 | yes | no | 2 link(s) | 2 of 7 | — | done (D4): complete (D4) | done (D4) |
| Replace structure | tool Replace structure | [tools-structures#replace-structure](../user-guide/tools-structures.md#replace-structure) | same | 9 (rendered: a choice per wire point and point) | all; both tables' columns | yes | no | 1 link(s) | ~1 | 7 of 7 | done (D4): complete (D4) | done (D4) |
| Link attachment point / Move attachment point | tools Link, Move attachment point | [tools-structures#link-attachment-point](../user-guide/tools-structures.md#link-attachment-point), [#move-attachment-point](../user-guide/tools-structures.md#move-attachment-point) | same | 5 / 7 (rendered) | 5 of 5; 7 of 7 | yes | partly | 1 link(s) | 1 of 5 | — | done (D4): complete (D4): screenshots of both windows | done (D4) |
| Delete … ? (confirmations) | tool Delete, Delete key | [tools-general#delete](../user-guide/tools-general.md#delete) | same | 3 (rendered: Delete all); alignment point 7, spread 3, span point 2 (code) | all | yes | no | none | — | — | done (D4): complete (D4): a table of the four windows' controls | done (D4) |
| Go to structure | G | [tools-general#go-to-structure](../user-guide/tools-general.md#go-to-structure) | same | 4 (rendered) | 4 of 4 | yes | no | none | — | — | done (D4): complete (D4) | done (D4) |
| New alignment / Add alignment point | tools New alignment, Add alignment point | [tools-alignments#new-alignment](../user-guide/tools-alignments.md#new-alignment) | same | 7 + 7 / 7 (rendered) | all | yes | partly | 3 link(s) | 3 of 21 | — | done (D4): complete (D4) | done (D4) |
| Measurements panel | Edit › Tools › Measurements panel | [tools-measure#the-measurements-panel](../user-guide/tools-measure.md#the-measurements-panel) | same | 12 (rendered, one measurement) | 12 of 12 | yes | no | 1 link(s) | — | every row of every tool | done (D4): complete (D4): result rows per tool with unit and theory; the copy format | done (D4) |
| Measurement / note (edit window) | tool Edit on a kept measurement or note | [tools-general#edit-on-a-kept-measurement-or-a-note](../user-guide/tools-general.md#edit-on-a-kept-measurement-or-a-note) | same | 5 (rendered) | 5 of 5 | yes | no | 1 link(s) | 1 of 5 | — | done (D4): complete (D4) | done (D4) |
| Note | tool Note | [tools-measure#note](../user-guide/tools-measure.md#note) | same | 4 (rendered) | 4 of 4 | yes | no | none | — | — | done (D4): complete (D4) | done (D4) |
| Follow and snap | tool Follow and snap | [tools-measure#follow-and-snap](../user-guide/tools-measure.md#follow-and-snap) | same | 4 (rendered, no point cloud) + a tick per class | all | yes | no | 2 link(s) | 1 of 4 | the measurement as Distance | done (D4): complete (D4): theory section; NOT ON THE SAFE SIDE for a structure taken as centre lines | done (D4) |
| Measuring tools (Distance … Angle between points) | tools of the Measure theme (no window) | [tools-measure#how-the-measuring-tools-work](../user-guide/tools-measure.md#how-the-measuring-tools-work) | same | — (no window) | — | — (no window) | partly | 16 link(s) | — | every row of the seven tools | complete (D4): new theory page Measurements, a section per tool; NOT ON THE SAFE SIDE marked for the along-the-span clearance values, wire to wire on bundles, wire to object (centre lines) | done (D4) |

### Terrain, survey data, coordinates

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Terrain surfaces (TIN) | Project › Terrain › Terrain surfaces (TIN)…; File › Import | [terrain-surfaces#terrain-surfaces-tin](../user-guide/terrain-surfaces.md#terrain-surfaces-tin) | same | ~13 | 6 of 7 (the rest hover texts or another window's, read) | yes | yes | 9 link(s) | ~9 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Import orthophotos or maps | Project › Terrain › Backgrounds | [backgrounds#import-orthophotos-or-maps](../user-guide/backgrounds.md#import-orthophotos-or-maps) | same | ~4 | 2 of 2 | yes | partly | 1 link(s) | ~1 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Import DXF drawing | Project › Terrain › Backgrounds | [backgrounds#import-dxf-drawing](../user-guide/backgrounds.md#import-dxf-drawing) | same | ~1 | 1 of 1 | yes | no | 1 link(s) | ~1 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Remove backgrounds | Project › Terrain › Backgrounds | [backgrounds#remove-backgrounds](../user-guide/backgrounds.md#remove-backgrounds) | same | ~3 | 0 of 2 (the rest hover texts or another window's, read) | yes | no | none | ~0 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Coordinate system: define | Project › Terrain › Coordinate system › Define… | [coordinates#coordinate-system-define](../user-guide/coordinates.md#coordinate-system-define) | same | ~6 | 3 of 3 | yes | no | 1 link(s) | ~1 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Coordinate system calculator | Project › Terrain › Coordinate system › calculator… | [coordinates#coordinate-system-calculator](../user-guide/coordinates.md#coordinate-system-calculator) | same | ~3 | 1 of 1 | yes | partly | 1 link(s) | ~1 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Reproject project | Project › Terrain › Coordinate system | [coordinates#reproject-project](../user-guide/coordinates.md#reproject-project) | same | ~1 | 1 of 1 | yes | no | 1 link(s) | ~1 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Import LAS/LAZ | File › Import › LiDAR points (LAS/LAZ)… | [lidar-points#import-laslaz](../user-guide/lidar-points.md#import-laslaz) | same | ~6 | 5 of 5 | yes | no | 3 link(s) | ~3 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Export LAS/LAZ | File › Export › LiDAR points (LAS/LAZ)… | [lidar-points#export-laslaz](../user-guide/lidar-points.md#export-laslaz) | same | ~6 | 1 of 1 | yes | partly | 1 link(s) | ~1 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Survey data display options | Project › Terrain › Survey data › display options… | [lidar-points#survey-data-display-options](../user-guide/lidar-points.md#survey-data-display-options) | same | ~4 | 2 of 2 | yes | partly | 1 link(s) | ~1 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Survey points | Project › Terrain › Survey points…; Alt + drag in the plan | [terrain-surfaces#survey-points](../user-guide/terrain-surfaces.md#survey-points) | same | ~1 | 1 of 1 | yes | yes | 2 link(s) | 0 | — | new (O37 part 1, 2026-12-12): section to the pattern: picture, every control named, theory linked | done |
| Contour lines | Project › Terrain › Contour lines… | [terrain-surfaces#contour-lines](../user-guide/terrain-surfaces.md#contour-lines) | same | ~1 | 1 of 1 | yes | yes | 1 link(s) | 0 | — | new (O37 part 2, 2026-12-12): section to the pattern: picture, every control named, theory linked | done |
| Profile between two points | Project › Terrain › Profile between two points… | [terrain-surfaces#profile-between-two-points](../user-guide/terrain-surfaces.md#profile-between-two-points) | same | ~1 | 1 of 1 | yes | yes | 1 link(s) | 0 | — | new (O37 part 2, 2026-12-12): section to the pattern: picture, every control named, theory linked | done |
| Class colours | Project › Terrain › Survey data › Class colours… | [lidar-points#class-colours](../user-guide/lidar-points.md#class-colours) | same | ~0 | — | yes | no | 1 link(s) | ~0 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| LiDAR point editing | tool Edit on a LiDAR point | [lidar-points#editing-lidar-points](../user-guide/lidar-points.md#editing-lidar-points) | same | ~4 | — | yes | no | 1 link(s) | ~1 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |
| Lines on the ground (gauge lines) | View › Lines on the ground | [lines-on-the-ground](../user-guide/lines-on-the-ground.md) | same | ~11 | 8 of 8 | yes | partly | 2 link(s) | ~2 | — | done (D5a): section to the pattern: picture, every control named, theory linked | done (D5a) |

### Plan, profile, drawings and sheets

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Profile sheets | Plans & sheets › Profile sheets… | [profile-sheets](../user-guide/profile-sheets.md) | same | 41 as opened (rendered); 66 with the four folded sections open; +4 with the optimised paper; +2 per side profile; the template's values, revisions and logos as it asks | all | yes | yes | 27 link(s) | 19 of the grid's 26 rows (every setting that changes the drawing's geometry) | — | done (D5b): complete (D5b): settings grid, folded sections, ticks, name and folder each a table with unit, default, range, effect, theory; theory sections added: scales and a submission, where a sheet ends, the paper, the plan straightened, the clearance line, elevations | done (D5b) |
| Sheet preview (window; View › Sheet preview menu) | Profile sheets › Preview sheet; View › Sheet preview | [profile-sheets#the-sheet-preview-window](../user-guide/profile-sheets.md#the-sheet-preview-window); the menu: [drawings#sheet-preview](../user-guide/drawings.md#sheet-preview) | same | 4 (window, rendered) + 3 (menu) | all | yes | no | none | — | the size line and warnings explained | done (D5b): complete (D5b): two help entries added (window and menu), each its own section | done (D5b) |
| Route plan | Plans & sheets › Route plan… | [route-plan](../user-guide/route-plan.md) | same | 18 (rendered) + revisions as the template asks | all | yes | yes | 3 link(s) | 2 of 18 (scale, paper; the others draw what is there) | — | done (D5b): complete (D5b): window table with unit, range, theory; theory section: the sheets along the route | done (D5b) |
| Situation plans / Phase plan | Plans & sheets › Situation plans…, Phase plan… | [situation-plans](../user-guide/situation-plans.md), [phase-plan](../user-guide/phase-plan.md) | same | 18 (situation, rendered); 17 + a tick per route and alignment of each plan of several (phase) | all | yes | partly | 3 link(s) | scale, paper; the phase plan's arrangement | — | done (D5b): complete (D5b): a page each (they shared a section of Drawings), help entries moved to them; theory section: the phase plan; Q25 (stale intro of the Phase plan window) | done (D5b) |
| Plan set | Plans & sheets › Plan set… | [drawings#plan-sets](../user-guide/drawings.md#plan-sets) | same | 10 (rendered) | all | yes | partly | none | — | — | done (D5b): complete (D5b): window table; Q26 (Under-it ticks not read) | done (D5b) |
| Cross-section (dialog and panel) | View › Cross-section… (C); a structure's menu; the profile's menu | [cross-section](../user-guide/cross-section.md) (window and panel each their own section) | same | window 9 + one per structure (at a structure), 9 (at a station); panel bar 12 (rendered) | all | yes | partly | 2 link(s) | the readouts and the slab | the four readouts explained | done (D5b): complete (D5b): own page; help entry added to the panel's bar; theory section with NOT ON THE SAFE SIDE for the readouts; Q24 SAFETY | done (D5b) |
| Plan / Profile / 3D views (the Profile page's bar; View › Pages) | View › Pages | [views](../user-guide/views.md); the Profile bar: [views#the-profile-view](../user-guide/views.md#the-profile-view) | same | View › Pages 9; the Profile bar 4 (rendered); the plan and 3D views have no bar | all | yes | partly | none | — | — | done (D5b): complete (D5b): own page, help entries added to View › Pages and the Profile bar | done (D5b) |

### Tables

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Structures table | Tables menu / quick bar | [tables#the-structures-table](../user-guide/tables.md#the-structures-table) | same | ~18 | 18 of 18 | yes | partly | 7 link(s) | ~7 | 3 of 3 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Sections table | Tables menu / quick bar | [tables#the-sections-table](../user-guide/tables.md#the-sections-table) | same | ~22 | 22 of 22 | yes | partly | 9 link(s) | ~9 | — | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Strings table | Tables menu / quick bar | [tables#the-strings-table](../user-guide/tables.md#the-strings-table) | same | ~13 | 13 of 13 | yes | partly | 5 link(s) | ~5 | 4 of 4 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Insulator assemblies table (String library table until 2026-12-09) | Tables menu / quick bar | [tables#the-insulator-assemblies-table](../user-guide/tables.md#the-insulator-assemblies-table) | same | ~20 | 20 of 20 | yes | no | 6 link(s) | ~6 | 3 of 3 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| String shapes table | Tables menu / quick bar | [tables#the-string-shapes-table](../user-guide/tables.md#the-string-shapes-table) | same | ~13 | 13 of 13 | yes | partly | 1 link(s) | ~1 | 1 of 1 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Jumpers table | Tables menu / quick bar | [tables#the-jumpers-table](../user-guide/tables.md#the-jumpers-table) | same | ~15 | 15 of 15 | yes | partly | 5 link(s) | ~5 | 1 of 1 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Electrical systems table | Tables menu / quick bar | [tables#the-electrical-systems-table](../user-guide/tables.md#the-electrical-systems-table) | same | ~14 | 14 of 14 | yes | no | 3 link(s) | ~3 | 1 of 1 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Conductor paths table | Tables menu / quick bar | [tables#the-conductor-paths-table](../user-guide/tables.md#the-conductor-paths-table) | same | ~5 | 5 of 5 | yes | no | none | ~0 | 4 of 4 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Circuits table | Tables menu / quick bar | [tables#the-circuits-table](../user-guide/tables.md#the-circuits-table) | same | ~5 | 5 of 5 | yes | no | none | ~0 | 3 of 3 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Routes table | Tables menu / quick bar | [tables#the-routes-table](../user-guide/tables.md#the-routes-table) | same | ~3 | 3 of 3 | yes | no | none | ~0 | 3 of 3 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Alignments table | Tables menu / quick bar | [tables#the-alignments-table](../user-guide/tables.md#the-alignments-table) | same | ~7 | 7 of 7 | yes | partly | 1 link(s) | ~1 | 1 of 1 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Alignment points table | Tables menu / quick bar | [tables#the-alignment-points-table](../user-guide/tables.md#the-alignment-points-table) | same | ~7 | 7 of 7 | yes | no | 1 link(s) | ~1 | 2 of 2 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Weather cases table | Tables menu / quick bar | [weather-cases-window](../user-guide/weather-cases-window.md) | same | ~13 | 13 of 13 | yes | no | 11 link(s) | ~11 | — | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Spacers table | Tables menu / quick bar | [tables#the-spacers-table](../user-guide/tables.md#the-spacers-table) | same | ~7 | 7 of 7 | yes | partly | 2 link(s) | ~2 | 5 of 5 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Span points and loads table | Tables menu / quick bar | [tables#the-span-points-and-loads-table](../user-guide/tables.md#the-span-points-and-loads-table) | same | ~11 | 11 of 11 | yes | partly | 4 link(s) | ~4 | 3 of 3 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |
| Point and spread load types table | Tables menu / quick bar | [tables#the-point-and-spread-load-types-table](../user-guide/tables.md#the-point-and-spread-load-types-table) | same | ~13 | 13 of 13 | yes | no | 1 link(s) | ~1 | 2 of 2 | done (D6): section to the pattern: picture, every control named, theory linked | done (D6) |

### Project, files, import and export, pages

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Start page | no project open | [project-windows#the-start-page](../user-guide/project-windows.md#the-start-page) | same | 9 | 9 of 9 | yes | no | none | ~0 | — | D7: own section, help entry, picture; every button in a table | done (D7) |
| New project | File › New project… | [project-windows#new-project](../user-guide/project-windows.md#new-project) | same | 8 | 8 of 8 | yes | no | none | ~0 | — | D7: own section, help entry, picture; every control with its default | done (D7) |
| New project: first steps | after New project | [project-windows#new-project-first-steps](../user-guide/project-windows.md#new-project-first-steps) | same | 5 | 5 of 5 | yes | no | none | ~0 | — | D7: own section, help entry, picture; name default *route 1* corrected | done (D7) |
| New project from another program | File › New project from another program… | [import-export#the-new-project-from-another-program-window](../user-guide/import-export.md#the-new-project-from-another-program-window) | same | 7 | 7 of 7 | yes | no | none | ~0 | — | D7: own section, help entry, picture; every control in a table | done (D7) |
| Import into the line / Export the line (plugin formats) | File › Import › Into the line…; File › Export › The line… | [import-export#the-import-into-the-line-and-export-windows](../user-guide/import-export.md#the-import-into-the-line-and-export-windows) | same | 4 | 4 of 4 | yes | no | none | ~0 | — | D7: own section, help entry, Export picture; D7-1 (SAFETY: unsolved cases exported empty) | done (D7) |
| Import another project into this one | File › Import › Another project into this one… | [import-export#into-an-existing-project](../user-guide/import-export.md#into-an-existing-project) | same | 11 | 11 of 11 | yes | partly | none | ~0 | — | D7: help entry, picture (before a file is read), drawing of Replace along a line; every control and step | done (D7) |
| Join routes from another project | File › Import › Join routes from another project… | [join-routes#the-join-routes-window](../user-guide/join-routes.md#the-join-routes-window) | same | ~4 | 2 of 2 | yes | partly | none | ~0 | — | D7: drawing of a twin added; its picture kept | done (D7) |
| Plugin manager | File › Plugins › Plugin manager… | [structure-app#plugin-manager](../user-guide/structure-app.md#plugin-manager) | same | 4 | 4 of 4 | yes | no | none | ~0 | — | D7: own section, help entry, picture (no plugin installed: the row controls from the code, in the table); Remove and Allow questions their own entries | done (D7) |
| Python console | File › Plugins › Python console | [desktop-app#python-console](../user-guide/desktop-app.md#python-console) | same | 7 | 7 of 7 | yes | no | none | ~0 | — | D7: help entry, picture, controls table | done (D7) |
| Operation log | Versions › History › Operation log… | [versions#the-operation-log-window](../user-guide/versions.md#the-operation-log-window) | same | 3 | 3 of 3 | yes | no | none | ~0 | — | D7: own section, help entry, picture; Reverse refusals as the code has them; D7-2 (no line column) | done (D7) |
| Customize the quick bar | View › Customize the quick bar… | [project-windows#customize-the-quick-bar](../user-guide/project-windows.md#customize-the-quick-bar) | same | 6 | 6 of 6 | yes | no | none | ~0 | — | D7: own section, help entry, picture (the Add buttons are every other command, not listed one by one) | done (D7) |
| Controls | Help › Controls › (page) | [desktop-app#the-controls-windows](../user-guide/desktop-app.md#the-controls-windows) | same | 3 | 3 of 3 | yes | no | none | ~0 | — | D7: own section, help entry, picture; defaults and ranges | done (D7) |
| About / Unsaved changes / Project created | Help › About; closing; after New | [project-windows#about-ohl-design](../user-guide/project-windows.md#about-ohl-design) | same | 1 / 3 / 1 | all | no | no | none | ~0 | — | section with every control; no picture of the three windows (M1-a) | S |
| Saved after the project was closed | opening a project, when there is something to take | [project-windows#saved-after-the-project-was-closed](../user-guide/project-windows.md#saved-after-the-project-was-closed) | same | 4 | all | no | no | none | ~0 | — | added 2026-12-24: own section, help entry; no picture | S |
| Go on without LiDAR files | status bar, LiDAR points not whole › Go on without them… | [lidar-points#files-lost-for-good](../user-guide/lidar-points.md#files-lost-for-good) | same | 3 | all | no | no | none | ~0 | — | section with every control and a picture (2026-12-28) | S |
| The name is taken | a file, drawing or image brought in under a name the project has | [library-editors#the-name-is-taken](../user-guide/library-editors.md#the-name-is-taken) | same | 3 | all | no | no | none | ~0 | — | section with every control and a picture (2026-12-24) | S |
| Properties page | View › Properties | [project-windows#properties](../user-guide/project-windows.md#properties) | same | 11 / 8 | all | yes | partly | 3 link(s) | ~3 | — | D7: help entry, structure and span pictures; Load cases, wire points, spans and jumpers at a structure; Local wind × with D7-3 (SAFETY) | done (D7) |
| Model page (layers) | View › Advanced › Model | [project-windows#model](../user-guide/project-windows.md#model) | same | 31 | 31 of 31 | yes | no | none | ~0 | — | D7: own section, help entry, picture; every layer | done (D7) |
| Level of detail page | View › Advanced › Level of detail | [desktop-app#the-level-of-detail-page](../user-guide/desktop-app.md#the-level-of-detail-page) | same | 44 | all columns | yes | partly | none | ~0 | — | D7: own section, help entry, picture, drawing of the distances; defaults table | done (D7) |
| Next steps page | Help › Next steps; View › Next steps | [project-windows#next-steps](../user-guide/project-windows.md#next-steps) | same | 14 | 14 of 14 | yes | no | none | ~0 | — | D7: own section, help entry, picture; done conditions as the code has them | done (D7) |

### Versions and project lines

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Revisions, tags and reviews | Versions menu | [versions#the-revisions-tags-and-reviews-window](../user-guide/versions.md#the-revisions-tags-and-reviews-window) | same | 46 | all | yes | partly | none | ~0 | — | D7: a section per page (History, Changes, Merge, Reviews, Rights), help entry per page, History and Changes pictures | done (D7) |
| Merge a review / Revert a revision | Revisions window › Merge… / Revert… | [versions#merge-a-review-and-revert-a-revision](../user-guide/versions.md#merge-a-review-and-revert-a-revision) | same | 5 | all | yes | no | none | ~0 | — | D7: own section, help entry, Revert picture; what each writes and what refuses it, as the code | done (D7) |
| Branch windows (new, submit, rename, delete, description; the list itself is Working on since 2026-12-17) | Versions › New branch…, This branch ›; … in Working on | [project-lines#the-branches-of-a-project](../user-guide/project-lines.md#the-branches-of-a-project) | same | 33 | all | yes | partly | none | ~0 | — | D7: help entry per window, Project lines and Bring in pictures; window titles and rights corrected | done (D7) |
| Working on; Route not ticked (2026-12-17) | Versions › Working on…; an edit on a route not ticked | [working-on#the-window](../user-guide/working-on.md#the-window) | same | 20 | all | yes | no | none | 0 | — | 2026-12-17: own section, help entry, picture | done |
| Working tree | Versions › History › By branch | [project-lines#the-working-tree](../user-guide/project-lines.md#the-working-tree) | same | 3 | 3 of 3 | yes | no | none | ~0 | — | D7: help entry, picture; the tree read as the code draws it | done (D7) |

### Server and network (desktop side)

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Connect to… | File › Connect to… | [connect#the-connect-to-window](../user-guide/connect.md#the-connect-to-window) | same | 6 (rendered; + the sign-in's button, Ask again, the two choices) | all | yes | no | none | — | — | 2026-12-26: one window for the two of before (Join a server, Sign in to a network) | done |
| Host this project | File › Host… | [server#the-host-this-project-window](../user-guide/server.md#the-host-this-project-window) (new) | same | 9 (rendered) | 9 of 9 | yes | no | none | — | — | done (V1): complete (V1): defaults and ranges; what stops hosting without asking, said | done (V1) |
| People / Roles pages | View › People, Roles | [server#the-people-page](../user-guide/server.md#the-people-page), [#the-roles-page](../user-guide/server.md#the-roles-page) (new) | same | People 6 (rendered, hosting, one other user; + Copy web link with the web client, Go to per user); Roles 1 + the table | all | yes | no | none | — | the roles table's rows and columns | done (V1): complete (V1): roles and rights as the code enforces them | done (V1) |
| Pick a working set | File › Connect to…, told a network | [working-set#the-pick-a-working-set-window](../user-guide/working-set.md#the-pick-a-working-set-window) (new) | same | 17 (rendered, one saved working set) | 17 of 17 | yes | no | none | — | the server's answer, line by line | done (V1): complete (V1): the replica replaced at every open, said | done (V1) |
| Working set | File › Working set… | [working-set#the-working-set-window](../user-guide/working-set.md#the-working-set-window) (new) | same | 5 (rendered; + Join again when disconnected, Add this route per route) | all | yes | no | 1 link(s) | — | — | done (V1): complete (V1) | done (V1) |
| Offline working set | File › Working set… › Offline | [offline-working-set#the-offline-working-set-window](../user-guide/offline-working-set.md#the-offline-working-set-window) | same | every field of the four steps (code; a row each) | all | yes | partly | 6 link(s) | 6 | — | done (V1): complete (V1): unit, default, range and theory per field | done (V1) |
| Import bundle | Versions › Offline copy › Import bundle… | [offline-working-set#the-import-bundle-window](../user-guide/offline-working-set.md#the-import-bundle-window) (new) | same | 5 (rendered) | 5 of 5 | yes | no | none | — | the report | done (V1): complete (V1): nothing overwrites work, said; who may | done (V1) |
| Stop hosting | File › Open, Close, New project, quitting while hosting | [server#the-stop-hosting-window](../user-guide/server.md#the-stop-hosting-window) | same | 3 (code) | all | yes | no | none | ~0 | — | the help review's fifth follow-up round (V1-1): own section, picture, every control | done (V1 follow-ups) |

## OHL-Structure


### Geometry

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| New structure | File › New structure… | [structure-app#new-structure](../user-guide/structure-app.md#new-structure) | same | ~6 | 2 of 2 | yes | no | none | ~0 | — | done (S1): own section with picture (batch S1) | done (S1) |
| Points & strings | Geometry menu | [structure-geometry#points--strings](../user-guide/structure-geometry.md#points--strings) | same | ~28 | 1 of 4 (the rest hover texts or another window's, read) | yes | partly | 3 link(s) | ~1 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Wire points & sets | Geometry menu | [structure-geometry#wire-points--sets](../user-guide/structure-geometry.md#wire-points--sets) | same | ~6 | — | yes | no | none | ~0 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Structure fields | Geometry menu | [structure-geometry#structure-fields](../user-guide/structure-geometry.md#structure-fields) | same | ~4 | 1 of 2 (the rest hover texts or another window's, read) | yes | no | none | ~0 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |

### Body

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Joints | Body menu | [structure-body#joints](../user-guide/structure-body.md#joints) | same | ~2 | — | yes | no | none | ~0 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Members / Groups | Body menu | [structure-body#members](../user-guide/structure-body.md#members) | same | ~12 | 1 of 2 (the rest hover texts or another window's, read) | yes | no | none | ~0 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Generators | Body menu | [structure-body#generators](../user-guide/structure-body.md#generators) | same | ~17 | 2 of 2 | yes | yes | 4 link(s) | ~4 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Pole / Pole design | Body / Design menu | [structure-body#pole](../user-guide/structure-body.md#pole) | same | ~14 | — | yes | partly | 1 link(s) | ~1 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Extensions | Body menu | [structure-body#extensions](../user-guide/structure-body.md#extensions) | same | ~12 | 2 of 2 | yes | yes | 1 link(s) | ~1 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |

### Design and members

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Supports / Member cross-sections | Design menu | [structure-design#member-cross-sections](../user-guide/structure-design.md#member-cross-sections) | same | ~23 | 2 of 2 | yes | no | 10 link(s) | ~10 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Cross-sections & materials | Design menu | [structure-design#cross-sections--materials](../user-guide/structure-design.md#cross-sections--materials) | same | ~10 | 0 of 2 (the rest hover texts or another window's, read) | yes | no | none | ~0 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Inspector | View › Inspector | [structure-app#inspector](../user-guide/structure-app.md#inspector) | same | ~19 | 0 of 2 (the rest hover texts or another window's, read) | yes | partly | none | ~0 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Design steps (until 2026-12-21: To do) | View › Design steps | [structure-app#design-steps](../user-guide/structure-app.md#design-steps) | same | ~0 | — | yes | no | none | ~0 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Choose the members | Design › Choose the members… | [member-sizing#choose-the-members](../user-guide/member-sizing.md#choose-the-members) | same | ~4 | 2 of 2 | yes | partly | 2 link(s) | ~2 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Create the members from the outline | Design › Create the members from the outline… | [outline-members#create-the-members-from-the-outline](../user-guide/outline-members.md#create-the-members-from-the-outline) | same | ~10 | 5 of 6 (the rest hover texts or another window's, read) | yes | partly | 2 link(s) | ~2 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |
| Continuous members | Design › Continuous members… | [structure-design#continuous-members](../user-guide/structure-design.md#continuous-members) | same | ~1 | — | yes | no | 1 link(s) | ~1 | — | done (S1): own section (batch S1), tested | done (S1) |
| Weight & quantities | Design menu | [structure-design#weight--quantities](../user-guide/structure-design.md#weight--quantities) | same | ~1 | 1 of 1 | yes | no | 1 link(s) | ~1 | — | done (S1): section to the pattern: picture, every control named, theory linked | done (S1) |

### Joints and the Detail view

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Orient angles | Design › Orient angles… | [joint-layout#orient-angles](../user-guide/joint-layout.md#orient-angles) | same | ~7 | 3 of 3 | yes | partly | 1 link(s) | ~1 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| Bolt grade | Design › Bolt grade… | [bolt-grade#bolt-grade](../user-guide/bolt-grade.md#bolt-grade) | same | ~7 | 2 of 2 | yes | partly | 2 link(s) | ~2 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| Lay out joints | Design › Lay out joints… | [joint-layout#lay-out-joints](../user-guide/joint-layout.md#lay-out-joints) | same | ~27 | 11 of 11 | yes | partly | 27 link(s) | ~27 | — | done (S2): complete (many pictures, theory) | done (S2) |
| Detailing practice | Design › Detailing practice… | [detailing-practice#detailing-practice](../user-guide/detailing-practice.md#detailing-practice) | same | ~20 | 12 of 12 | yes | partly | 3 link(s) | ~3 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| Review the joints left | Design › Review the joints left… | [joint-review#review-the-joints-left](../user-guide/joint-review.md#review-the-joints-left) | same | ~6 | 2 of 2 | yes | partly | 1 link(s) | ~1 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| Solve the clashes | Joint details › Solve the clashes | [joint-layout#solve-the-clashes](../user-guide/joint-layout.md#solve-the-clashes) | same | ~1 | — | yes | no | 1 link(s) | ~1 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| Use joint …'s detail at other joints (until 2026-12-21: Apply this joint's detail to similar joints) | Joint details › Use this detail at other joints… | [joint-layout#use-this-detail-at-other-joints](../user-guide/joint-layout.md#use-this-detail-at-other-joints) | same | ~1 | 1 of 1 | yes | no | 1 link(s) | ~1 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| Joint details | Design menu; Detail view | [structure-joints#joint-details](../user-guide/structure-joints.md#joint-details) | same | ~6 | 3 of 5 (the rest hover texts or another window's, read) | yes | yes | 6 link(s) | ~6 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| Member details | Design menu | [structure-joints#member-details](../user-guide/structure-joints.md#member-details) | same | ~2 | 1 of 1 | yes | no | 3 link(s) | ~2 | — | done (S2): own section, help entry, screenshot, theory links (batch S2) | done (S2) |
| Detail view (close-up, face, member flat) | Joint details › Detail view | [structure-joints#the-detail-view](../user-guide/structure-joints.md#the-detail-view) | same | ~6 | 2 of 2 | yes | partly | 3 link(s) | ~3 | — | done (S2): own section, help entry, three screenshots, theory links (batch S2) | done (S2) |
| Detail view tools (gauge line, edit…) | Detail view hotbar | [structure-tools#the-detail-views-tools](../user-guide/structure-tools.md#the-detail-views-tools) | same | ~21 | 8 of 8 | yes | no | 3 link(s) | ~3 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| 3D view tools (inventory, link, move point, delete) | E; hotbar | [structure-tools](../user-guide/structure-tools.md) | same | ~5 | 3 of 3 | yes | partly | 7 link(s) | ~5 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |

### Loads

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Equipment | Loads › Equipment… | [structure-loads#equipment-fixed-to-the-structure](../user-guide/structure-loads.md#equipment-fixed-to-the-structure) | same | ~17 | — | yes | yes | 2 link(s) | ~0 | — | done (2026-12-27): section with picture, every value named, theory linked, help entry | done (2026-12-27) |
| Load case editor | Loads menu | [structure-loads#load-case-editor](../user-guide/structure-loads.md#load-case-editor) | same | ~21 | 5 of 5 | yes | yes | 6 link(s) | ~6 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| Mirror wind | Loads › Load case editor › Mirror wind (a case with loads across the line) | [structure-load-cases#convert-and-mirror-wind](../user-guide/structure-load-cases.md#convert-and-mirror-wind) | same | ~1 | 1 of 1 | yes | no | none | ~1 | — | done (2026-12-21): section to the pattern: picture, every control named | done (2026-12-21) |
| Load table | Loads menu | [structure-loads#load-table](../user-guide/structure-loads.md#load-table) | same | ~1 | — | yes | no | 2 link(s) | ~1 | — | done (S2): own section, help entry, screenshot, columns (batch S2) | done (S2) |
| Line loads | Loads menu | [structure-loads#line-loads](../user-guide/structure-loads.md#line-loads) | same | ~0 | — | yes | no | 4 link(s) | ~0 | — | done (S2): own section, help entry, screenshot, columns (batch S2) | done (S2) |
| Store in the structure file | Loads › Store the line's cases… | [structure-loads#store-in-the-structure-file](../user-guide/structure-loads.md#store-in-the-structure-file) | same | ~1 | — | yes | no | 1 link(s) | ~1 | — | done (S2): own section, help entry, screenshot (batch S2) | done (S2) |
| Load cases from a design code | Plugins › … | [structure-loads#load-cases-from-a-design-code](../user-guide/structure-loads.md#load-cases-from-a-design-code) | same | ~3 | 2 of 2 | yes | no | 1 link(s) | ~1 | — | done (S2): own section, help entry, screenshot (batch S2) | done (S2) |
| Make the load cases | Loads › Make the load cases… | [structure-made-cases#make-the-load-cases](../user-guide/structure-made-cases.md#make-the-load-cases) | same | ~5 | — | yes | no | none | ~0 | — | done (2026-12-22): page of its own, help entry, screenshot | done (2026-12-22) |

### Results

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| FE results | Results menu | [structure-results#fe-results](../user-guide/structure-results.md#fe-results) | same | ~15 | 9 of 9 | yes | no | 7 link(s) | ~7 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| Foundation | Foundation menu | [structure-foundation#foundation](../user-guide/structure-foundation.md#foundation) | same | ~1 | — | yes | no | none | ~0 | — | done (2026-12-23): what is seen here, screenshot; the rest moved to OHL-Foundations | done (2026-12-23) |

### Files, libraries, plugins

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Libraries | File › Import | [structure-app#libraries](../user-guide/structure-app.md#libraries) | same | ~0 | — | yes | no | none | ~0 | — | done (S2): section to the pattern: picture, every control named, theory linked | done (S2) |
| Plugin manager | File › Plugins | [structure-app#plugin-manager](../user-guide/structure-app.md#plugin-manager) | same | ~1 | — | yes | no | none | ~0 | — | done (S2): own section, help entry, screenshot, controls (batch S2) | done (S2) |
| Export options | File › Export › Export options… | [structure-app#export-options](../user-guide/structure-app.md#export-options) | same | ~0 | — | yes | no | none | ~0 | — | done (S2): own section, help entry, screenshot (batch S2) | done (S2) |
| About / Delete / Unsaved changes | Help › About; Delete; closing | [structure-app#about-ohl-structure](../user-guide/structure-app.md#about-ohl-structure) | same | ~0 | — | no | no | none | ~0 | — | M1: About and Unsaved changes got their section and a user guide ↗ each (test `every_panel_opens_its_section`); Delete opens the Delete tool's section; no picture (M1-a) | S |
| The file changed | Save on a file another program wrote | [structure-app#the-file-changed](../user-guide/structure-app.md#the-file-changed) | same | 4 | all | no | no | none | ~0 | — | section with every control and a picture (2026-12-24) | S |
| The name is taken | File › Import of a file whose name the folder has | [structure-app#the-name-is-taken](../user-guide/structure-app.md#the-name-is-taken) | same | 3 | all | no | no | none | ~0 | — | section with every control (2026-12-24); the window is OHL-Design's | S |

## OHL-Foundations

A program of its own since 2026-12-23 (before, a panel of OHL-Structure).

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| OHL-Foundations | `ohl-foundations`; Open in OHL-Foundations… in OHL-Design and OHL-Structure | [foundations-app#ohl-foundations](../user-guide/foundations-app.md#ohl-foundations) | same | ~8 | — | yes | no | none | ~0 | — | done (2026-12-23): section | done (2026-12-23) |
| The foundations of every structure | OHL-Design: Project › Structures › Foundations of every structure… | [foundations-of-a-line#the-foundations-of-every-structure](../user-guide/foundations-of-a-line.md#the-foundations-of-every-structure) | same | ~16 | — | yes | no | none | ~0 | — | done (2026-12-24): page of its own, screenshot | done (2026-12-24) |
| Foundation | its window's left side | [foundations-app#foundation](../user-guide/foundations-app.md#foundation) | same | ~9 | — | yes | no | none | ~0 | — | done (2026-12-23): section | done (2026-12-23) |
| Foundation parts | File › Foundation parts…; Library… at an entry in Measures; OHL-Design: Project › Structures › Foundation parts… | [foundations-app#the-library-of-parts](../user-guide/foundations-app.md#the-library-of-parts) | same | ~40 | — | yes | no | none | ~0 | — | done (2026-12-24): section, (?) per field, screenshots | done (2026-12-24) |
| Make an entry of the library | Measures, Make an entry… at a table | [foundations-app#name-an-entry-in-a-foundation](../user-guide/foundations-app.md#name-an-entry-in-a-foundation) | same | ~5 | — | yes | no | none | ~0 | — | done (2026-12-24): section | done (2026-12-24) |
| Entries the foundation names | Use for (the structure) or Save as…, where the library there lacks some or has others | [foundations-app#a-foundation-goes-to-another-library](../user-guide/foundations-app.md#a-foundation-goes-to-another-library) | same | ~6 | — | yes | no | none | ~0 | — | done (2026-12-25): section, screenshot | done (2026-12-25) |
| Use for (the structure) | Foundation, under the ground | [foundations-app#use-it-for-the-structure](../user-guide/foundations-app.md#use-it-for-the-structure) | same | ~3 | — | no | no | none | ~0 | — | done (2026-12-23): section | done (2026-12-23) |
| Add a foundation | Add a foundation… over the 3D view | [foundations-app#add-a-foundation](../user-guide/foundations-app.md#add-a-foundation) | same | ~12 | — | yes | no | none | ~0 | — | done (2026-12-26): section, (?) per field, screenshot | done (2026-12-26) |
| Start from a copy | Foundation › New…, Start from a copy… in Add a foundation | [foundations-app#start-from-a-copy](../user-guide/foundations-app.md#start-from-a-copy) | same | ~5 | — | yes | no | none | ~0 | — | done (2026-12-26): section, screenshot | done (2026-12-26) |
| Add micropiles | Measures, Add micropiles… under Micropiles | [foundations-app#add-micropiles](../user-guide/foundations-app.md#add-micropiles) | same | ~18 | — | yes | no | none | ~0 | — | done (2026-12-26): section, (?) per field, screenshot | done (2026-12-26) |
| Set bars | Set bars… over the 3D view | [foundations-app#set-bars](../user-guide/foundations-app.md#set-bars) | same | ~20 | — | yes | no | none | ~0 | — | done (2026-12-26): section, (?) per field, screenshot | done (2026-12-26) |
| Set boreholes | Set boreholes… over the 3D view | [foundations-app#set-boreholes](../user-guide/foundations-app.md#set-boreholes) | same | ~16 | — | yes | no | none | ~0 | — | done (2026-12-26): section, (?) per field, screenshot | done (2026-12-26) |
| Measures | Foundation › Edit, New… | [foundations-app#make-or-edit-a-foundation](../user-guide/foundations-app.md#make-or-edit-a-foundation) | same | ~45 | — | yes | no | none | ~0 | — | done (2026-12-23): section, (?) per field, screenshot | done (2026-12-23) |
| What the steel inside comes to | Measures, below the form; Steel inside over the 3D view and in the Section | [foundations-app#the-steel-inside](../user-guide/foundations-app.md#the-steel-inside) | same | ~90 | — | yes | no | none | ~0 | — | done (2026-12-23): section, (?) per field, screenshots | done (2026-12-23) |
| Ground layers | Foundation › Edit, New… | [foundations-app#make-or-edit-a-ground](../user-guide/foundations-app.md#make-or-edit-a-ground) | same | ~35 | — | yes | no | none | ~0 | — | done (2026-12-23): section, (?) per field, screenshot | done (2026-12-23) |
| Section | Foundation › Section; View | [foundations-app#the-section](../user-guide/foundations-app.md#the-section) | same | ~4 | — | yes | no | none | ~0 | — | done (2026-12-23): section, screenshot | done (2026-12-23) |
| Questions on saving, Changes not saved | Save, another file picked, closing | [foundations-app#saving](../user-guide/foundations-app.md#saving) | same | ~6 | — | no | no | none | ~0 | — | done (2026-12-23): section | done (2026-12-23) |

## OHL-Server


### The admin app

| Window | Opened from | Help opens | Documented at (no help link) | Controls | Labels named on the page | Screenshot | Illustration | Theory linked | Controls with theory | Result columns explained | Gaps | Size |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Start (host or connect) | start of the app | [ohl-server#ohl-server-the-admin-app](../user-guide/ohl-server.md#ohl-server-the-admin-app); Stop the server: [#the-stop-the-server-window](../user-guide/ohl-server.md#the-stop-the-server-window) | same | 16 (rendered); Stop the server 4 | 16 of 16; 4 of 4 | yes | partly | none | — | — | done (V1): complete (V1): Host mode and Connect mode tables in window order with defaults and ranges; Stop the server opens its own section (wiring fixed) | done (V1) |
| Pages (overview, users and groups, roles, sessions, log, audit…) | left list of pages | [ohl-server](../user-guide/ohl-server.md) | same | ~25 (code) | 14 of 14 | yes | partly | none | — | — | done (V1): complete (V1): Groups and Assignments named as the window shows them | done (V1) |
| Change the rights / Invite a user / Let a connection go / Invitation | pages › buttons | [#what-changes](../user-guide/ohl-server.md#what-changes), [#the-invite-a-user-window](../user-guide/ohl-server.md#the-invite-a-user-window), [#the-let-a-connection-go-window](../user-guide/ohl-server.md#the-let-a-connection-go-window), [#the-invitation-window](../user-guide/ohl-server.md#the-invitation-window) | same | 11 + a button per scope / 7 / 5 / 5 (rendered) | all | yes | no | none | — | — | done (V1): complete (V1): each window opens its own section (wiring fixed); a Change the rights table | done (V1) |
| Pages: libraries, lines, settings, identities, map | left list of pages | [ohl-server](../user-guide/ohl-server.md) | same | ~15 (code) | 8 of 8 | yes | partly | none | — | — | done (V1): complete (V1): Twins within range, Issuer and Explain wording | done (V1) |
| Pages: routes, branches | left list of pages | [#routes](../user-guide/ohl-server.md#routes), [#branches](../user-guide/ohl-server.md#branches) | same | ~20 (code) | all | yes | no | none | — | — | made 2026-12-24 with their sections | done |
| Route settings | Routes page › Settings… | [#the-route-settings-window](../user-guide/ohl-server.md#the-route-settings-window) | same | 5 (rendered) | all | yes | no | none | — | — | made 2026-12-24 with its section | done |
| Library pins of a route | Routes page › Library pins…, or Libraries page › Library pins… | [#the-library-pins-of-a-route-window](../user-guide/ohl-server.md#the-library-pins-of-a-route-window) | same | 5 (rendered) | all | yes | no | none | — | — | made 2026-12-27 with its section | done |
| Make the terrain background | Start page › Terrain background › Make…, or the top bar › Terrain background… (host mode) | [#make-the-background-in-ohl-server](../user-guide/server-background.md#make-the-background-in-ohl-server) | same | 16 (rendered) | all | yes | no | none | — | — | made 2026-12-27 with its section | done |
| Library change / Update pins / Import a line / Change a setting | pages › buttons | [#the-library-change-window](../user-guide/ohl-server.md#the-library-change-window), [#the-update-library-pins-window](../user-guide/ohl-server.md#the-update-library-pins-window), [#the-import-a-line-window](../user-guide/ohl-server.md#the-import-a-line-window), [#the-change-a-setting-window](../user-guide/ohl-server.md#the-change-a-setting-window) | same | 5 / 4 + a row per pin / 7 / 5 (rendered) | all | no | no | none | — | — | each window its own section with every control; no picture of the four windows (M1-a) | S |
| Connection | Connect mode | the top bar's User guide: [ohl-server](../user-guide/ohl-server.md) | same | 4 (rendered) | 4 of 4 | yes | no | none | — | — | done (V1): complete (V1): the top bar, the bottom line, a connection that ended | done (V1) |

## Totals

On 2026-12-08 (help batch M1, [the audit again](#the-audit-again-2026-12-08-batch-m1)):

| | Windows | With a help entry | Section to the pattern (every control named, a picture) | Screenshot | Illustrated | Theory linked | Result columns explained |
|---|---|---|---|---|---|---|---|
| OHL-Design | 129 (16 of them tables; and two rows with no window: the plugin check frame, the measuring tools) | 129 | 128 | 128 | 69 | 87 | 337 of 337 |
| OHL-Structure | 39 | 39 | 38 | 38 | 16 | 27 | — |
| OHL-Server | 6 | 6 | 5 | 5 | 3 | — (no calculation) | — |
| **All** | **174** | **174** | **171** | **171** | 88 | 114 | 337 of 337 |

*Illustrated* and *Theory linked* count the windows whose effect is
drawn or computed: a window that only lists, picks or files (the
project-line windows, the server's pages, a table of names) has nothing
to draw and no theory of its own.

When the review started (2026-12-06):

| | Windows | Controls (~) | Labels found / named on the page | Help entry | Screenshot | Illustrated | Theory linked | Result columns explained |
|---|---|---|---|---|---|---|---|---|
| OHL-Design | 130 (16 of them tables) | 1 221 | 566 / 430 | 44 | 26 | 21 | 48 | 293 of 314 |
| OHL-Structure | 39 | 320 | 95 / 72 | 13 | 16 | 12 | 15 | — |
| OHL-Server | 6 | 57 | 38 / 30 | 6 | 5 | 5 | — | — |

The pages that existed named most of the labels found; what was missing
was mostly **the help entry itself** (112 windows had none), **the
window's picture** (128 had none at the section), **drawings of the
parameters' effect** outside the check windows, and **per-control units,
defaults, ranges and theory links** in the general pages and the tables.

## The audit again (2026-12-08, batch M1)

Every batch (the pilot, the clearance windows, D1–D7, S1–S2, V1) is
merged; the manual was checked again **from the code**, window by window,
and the tables above were brought to the state now.

**How.** The windows: every file of the three applications that opens a
window (`egui::Window::new`), docks a panel, shows a page, a table or a
tool, or holds a help entry — one window found since the review began:
**Stop hosting** (the fifth follow-up round, V1-1). The help entry each
opens: its `GUIDE` constant, its `guide` function (`guides.rs`,
`TableKind::guide`, `Form::guide`, `PlansWindow::guide`, `Panel::guide`,
`tool_ui::guide`, `Tool::guide`) or its `open_section` pair; that the
section exists: `tools/check_doc_links.py` and the windows' own tests.
The controls: the labels of each window's code against its section — every
label not found there was read: a hover text, a placeholder, or a label of
another window drawn by the same code (the vertical zone's width in the
radial window's file, the phase plan's groups in the route plan's); where
a batch counted from the rendered window (*rendered*), its count is kept.
The tables' columns are checked by the test
`every_column_is_named_in_its_section`.

**Numbers.** 174 windows (129 of OHL-Design, 39 of OHL-Structure, 6 of
OHL-Server; and two rows with no window of their own: the plugin check
frame, the measuring tools): **174 with a help entry** (63 on
2026-12-06), every one opening a section that exists; **171 sections to
the pattern** — the window's picture, every control named in the
window's order with what it does, the theory linked where there is one;
the 3 others — rows of small dialogs, nine windows in all (M1-a) — lack
only their picture. Open questions 38–42 below came from this batch.

**Gaps found and fixed in this batch.**

- OHL-Structure's **About** and **Unsaved changes** had no help entry and
  no section: a section each in [OHL-Structure](../user-guide/structure-app.md#unsaved-changes),
  **About: user guide ↗** and **Unsaved changes: user guide ↗**
  (`ABOUT_GUIDE`, `UNSAVED_GUIDE`, test `every_panel_opens_its_section`).
- **About OHL-Structure** said the file goes "from level 1 to level 3":
  it names level 4 (joint details) now (a stale label).
- **Vegetation**: the save button's second label, *Replace the saved run*,
  and its **save as** field were not on the page: said now.
- **The members' k** (Design › Member cross-sections, the Inspector): the
  pages said the buckling length is k × the length, also unticked; the
  member checks then work the lengths out from what braces the member —
  said now, with the theory linked (question 38 on the hover text).
- **Cross-sections & materials**: no theory link — the materials' values
  linked to their theory (elements, member usage).
- **OHL-Design's page** said Help › Start from scratch was greyed out, the
  tutorial not written: it opens the tutorial.
- The coverage tables: the rows of the terrain windows (D5a), the
  clearance windows, the field windows, the tables (D6), OHL-Structure's
  model and design (S1) and the network windows (V1) still showed the
  state before their batch: brought to the state now.

**Gaps left** (a follow-up batch, rows of their own):

| Gap | Windows | Recommendation | Size |
|---|---|---|---|
| M1-a. No picture | OHL-Design's About, Unsaved changes, Project created; OHL-Structure's About and Unsaved changes; OHL-Server's Library change, Update library pins, Import a line, Change a setting | render them with the existing shot tests (`help_shots`, OHL-Structure's `help_ui_tests`, OHL-Server's `start_page`) as `USER=tester`, each PNG looked at | S |
| M1-b. No index of the windows by title | all | a page *Windows by title* in the reference: every window's title as shown, its menu path, a link to its section — made from this table by a script kept in `tools/`, checked by the link check | M |
| M1-c. General pages still mix reference and workflow | [OHL-Design](../user-guide/desktop-app.md) (939 lines), [OHL-Structure](../user-guide/structure-app.md), [Terrain](../user-guide/terrain.md), [Analyses](../user-guide/analyses.md) | keep on each the window's menus and conventions; where a paragraph repeats a window's section, a line and the link; the workflows link the sections | M |
| M1-d. Tutorial chapters missing | the ground beyond the starter template (LiDAR, TIN, backgrounds, coordinates), drawings and exports, OHL-Structure from geometry to joints | a chapter each, as the existing ones (pictures made by `tests/tutorial.rs`); the [workflows](../user-guide/workflow-line.md) say the steps meanwhile | L |

## Proposed batches

Each batch takes its windows to the [pattern](help-pages.md): a section
per window (a page where it is large), its picture, every control and
result column, drawings where the effect is physical or geometric, the
theory sections that follow. Points: S = 1, M = 3, L = 6.

| Batch | Windows | Points |
|---|---|---|
| *Pilot* | Electric field, Magnetic field (and their theory pages) | in progress |
| *Taken* | Vertical, Radial, Internal and Wire clearances, Safety volumes, Distance between conductors (and under unequal wind) | started |
| **D1** Electrical (the rest), thermal and analyses | Buildings (fields), Line parameters, Lightning shielding, Thermal rating; Galloping ellipses, Ice shedding, Wire tensions, String checks, Vegetation, As-built wires, Performed checks, plugin check windows | 31 |
| **D2** Loads, weather, sagging, calculation settings | Structure loads, Load cases per group, the load case library, Weather case groups, Merge duplicate weather cases, Display weather cases, Creep-Stretch, Bimetallic conductor model, Calculation options, Default values, Design code, Presets of a plugin, Sagging, Wire colours from a plugin | 37 |
| **D3** Structures, spotting, libraries | Staking table, Spot structures, Angles around structures, New structure from a template, the structure editor page, String builder, Put the project's strings in a library, Structure picker, the library editors, Bill of materials: wires, Join two conductor paths, Colour tool | 38 |
| **D4** Tools and the editor | the inventory, the editor's forms (structure, string, section, jumper, alignment point, span point and spacer), Move and Replace structure, Link and Move attachment point, the delete confirmations, Go to structure, New alignment, the Measurements panel, Note, Follow and snap, the measuring tools | 40 |
| **D5** Terrain, plan and profile, drawings | Terrain surfaces, the background windows, the coordinate-system windows, LAS import and export, Survey data display options, Class colours, LiDAR editing, Lines on the ground; Profile sheets, Sheet preview, Route plan, Situation and Phase plans, Plan set, Cross-section, the views' strips | 52 |
| **D6** Tables | the 16 tables: a page with a section per table, every column with its unit and meaning, a user guide ↗ per table | 44 |
| **D7** Project, files, versions | Start page, New project (and its first steps, from another program), Import and export, Import another project, Join routes, Plugin manager, Python console, Operation log, Customize the quick bar, Controls, About, Properties, Model, Level of detail, Next steps; Revisions, Merge and Revert, the project-line windows, Working tree | 34 |
| **S1** OHL-Structure: model and design | New structure, Points & strings, Wire points & sets, Structure fields, Joints, Members and Groups, Generators, Pole and Pole design, Extensions, Supports and Member cross-sections, Cross-sections & materials, Inspector, To do, Choose the members, Create the members from the outline, Continuous members, Weight & quantities | 42 |
| **S2** OHL-Structure: joints, loads, results, files | Orient angles, Bolt grade, Lay out joints, Detailing practice, Review the joints left, Solve the clashes, Apply to similar joints, Joint details, Member details, the Detail view and its tools, the 3D view's tools; Load case editor, Load table, Line loads, Store in the structure file, Load cases from a design code; FE results; Libraries, Plugin manager, Export options | 41 |
| **V1** Network, both sides | OHL-Design: Join a server, Host this project, People and Roles, Sign in, Join a network, Working set, Offline working set, Import bundle; OHL-Server: its start, pages and windows | 28 |

D5 is the largest (Profile sheets alone is L); it may be split into
terrain (32) and drawings (20) if two can run at once.

## Help wiring bugs found

| Where | Bug | Fixed |
|---|---|---|
| Plans & sheets › Plan set… | Its *How it works: user guide ↗* opened the plans' section of Drawings instead of its own section *Plan sets* | yes: `PlansWindow::guide`, test `each_plan_window_opens_its_section_of_the_manual` |
| Every `("user-guide/…", "anchor")` pair and `open_section("user-guide/…", "anchor")` in the three applications | Not checked by the link check (only `help::heading` in files with a `GUIDE` was) — all 31 resolve today | guarded: `tools/check_doc_links.py` checks them now |
| Edit on a string, a section, a jumper, an alignment point, a span point, a spacer, a LiDAR point (D4) | Their *user guide ↗* opened the general section *Edit* (or the Add tool's section) instead of the window's own subsection | yes: `Form::guide`, test `each_object_window_opens_its_own_section` |
| Plans & sheets › Situation plans…, Phase plan…; View › Cross-section… (D5b) | The situation and phase plans opened the plans' section of Drawings, the cut's window and panel the short section *Cross-section view* of OHL-Design: none had a page of its own | yes: pages *Situation plans*, *Phase plan*, *Cross-section* of their own, `PlansWindow::guide`, `xsection::DIALOG_HELP` / `PANEL_HELP`, tests `each_plan_window_opens_its_own_page`, `each_drawing_window_opens_its_own_section` |

| OHL-Server's Invite a user, Invitation, Let a connection go, Change a setting, Import a line, Library change, Update library pins, Stop the server (V1) | Their *User guide ↗* opened their page's general section (Users and groups, Sessions, Settings, Lines, Libraries, Host mode) instead of the window's own | yes: each window its own section; the anchors in `tests/start_page.rs` and the link check (the pairs now written out in the code) |

No other help entry opens a page or section that does not exist: the
check windows', the tools', the joint windows' and the admin app's are
tested by their own tests; the rest were checked once by hand for this
review.

## Open questions

1. **A help entry for every window.** 112 windows have none. Adding a
   *user guide ↗* (the tool window's intro, the export form's intro, a
   check section's button, a table's button, a panel's (?)) is a change
   of the windows, not of the pages. *Recommendation*: yes — each batch
   adds the entry with its page, using the existing helpers, one test per
   window that the section exists. *Done for D7's windows* (every page of
   the Revisions window and every project-line window its own section;
   test `each_project_window_opens_its_own_section`).
   *Done for OHL-Structure's joints,
   loads, results and files (S2): Joint details, Member details, the
   Detail view, the Load case editor, the Load table, Line loads and FE
   results through `Panel::guide`; Libraries through `Panel::guide`; Store
   in the structure file, the Plugin manager, Load cases from a design
   code and Export options a **Title: user guide ↗** each (`STORE_GUIDE`,
   `MANAGER_GUIDE`, `CODE_GUIDE`, `OPTIONS_GUIDE`); tests
   `the_s2_windows_open_their_sections` and the three render tests.*
2. **"Drawings of every measure and rule: Help › User guide › Check
   windows."** (under *How it is computed* of every check window) points
   at the general sections on how check windows are laid out, not at
   drawings. *Recommendation*: say "this window's user guide page" (a
   text change in `check_ui::how_computed`), in batch D1. *Done (D1).*
3. **Continuous members** opens the whole *Joint details (towers)*
   section (750 lines). *Recommendation*: a section *Continuous members*
   of its own (batch S2) and the window's anchor moved to it, with a
   test. *Done (S1): [Continuous members](../user-guide/structure-design.md#continuous-members),
   `CONTINUOUS_PAGE`, checked by `every_tool_has_its_section`.*
4. **The tables**: only Weather cases has its own page and its user guide
   ↗ and theory ↗ buttons. *Recommendation*: one page *Tables* with a
   section per table (batch D6) and `TableKind::guide` for every table.
   *Done (D6)*: [Tables](../user-guide/tables.md), every table's
   *Title table: user guide ↗* opens its section, tested.
5. **Installing**: there is no page on installing a release.
   *Recommendation*: a page *Installing* at the top of the user guide
   (the release archives and what they hold, building from the sources),
   in batch D7. *Done (D7):* [Installing](../user-guide/installing.md).
6. **OHL-Structure's page** (2 138 lines) holds the window, every panel
   and the joint details. *Recommendation*: split it by menu area
   (Geometry, Body, Design, Loads, Results, Joint details) in batches S1
   and S2, the panels' help entries opening their sections. *Geometry,
   Body and Design done (S1): [Geometry](../user-guide/structure-geometry.md),
   [Body](../user-guide/structure-body.md), [Design](../user-guide/structure-design.md);
   the overview keeps the window, New structure, To do, the Inspector;
   every panel's **Title: user guide ↗** (`Panel::guide`, test
   `every_panel_opens_its_section`). Loads, Results and Joint details: S2.*
   *Done (S2): [Joint details](../user-guide/structure-joints.md) (a section
   per panel and window), [Loads](../user-guide/structure-loads.md),
   [Results](../user-guide/structure-results.md); the overview keeps
   Libraries, the Plugin manager and Export options with their sections.*
7. **Counting**: the control counts here are from the code's widgets
   (~). *Recommendation*: each batch lists its windows' controls from the
   window as rendered (the accessibility tree of the window in a test, as
   the check windows' screenshot test opens them) and checks each against
   the page. *D7:* its windows counted from their rendered nodes
   (`project_windows_rendered_for_review`).
8. **SAFETY — String checks without a strength factor (D1).** A string's
   axial force in the weather case is compared with its `max_load` as
   given; EN 50341-1:2001, 10.7 (p. 132) asks for a material factor
   γM ≥ 2.0 on the insulator's failing load, and the posts' ratings are
   compared the same way. Marked NOT ON THE SAFE SIDE in the theory and
   on the page; the results say nothing. *Recommendation*: a note above
   every string check result while no factor is applied, and a strength
   factor on the ratings per rule (a design-code plugin's preset may set
   it; empty: 1, said). *Done (2026-12-06), as recommended:* a rule's
   **Strength factor** (`strength_factor`) divides every rating; without
   one the results say *NOT ON THE SAFE SIDE — no strength factor* above
   the table ([decision log](decisions.md)).
   **Answered again:** Decision (2026-12-08): "Well the strength given
   has to say if it needs to include the already divided strength or
   not. Only keep a good description instead of 'not on the safe side'"
   ([decision log](decisions.md#2026-12-08-decided-the-eighth-round-of-answers-built-the-ratings-kind-coordinates-converted-several-surfaces-the-time-of-scan)).
   *Built (2026-12-08):* the ratings say what they are — failing load
   or design value (*ratings are*; `ratings` in the files); a design
   value is compared as given; where a failing load meets no strength
   factor the results give a description (what is compared, what EN
   50341-1:2001 10.7 asks, what to do) instead of the bare mark
   ([String checks › What is assumed](../user-guide/string-checks.md#what-is-assumed)).
9. **SAFETY — Ice shedding pairs only wires of the same span (D1).** A
   jump towards the next span's wires near a structure, or another
   line's, is not measured. Marked NOT ON THE SAFE SIDE in the theory and
   on the page. *Recommendation*: a note in the results, then the pairs
   extended to the wires of the neighbouring spans within the jump's
   reach of the structure. *Done (2026-12-06), as recommended:* the
   neighbouring spans' wires paired where the jump brings them closer;
   another line's wires, the jumpers and the structures said NOT ON THE
   SAFE SIDE in every result.
10. **Ice shedding's rebound factor (D1).** The old Analyses text said
    `factor` is required with no value built in; the code takes 2 when
    none is given (the undamped upper bound, marked conservative). The
    pages now say what the code does. *Recommendation*: keep the default
    (it is on the safe side for the method) and say it in the results'
    notes when the rule gives none. *Done (2026-12-06), as recommended:*
    a rule with the factor 2 says it is the default in the notes (a rule
    file does not keep whether 2 was typed or taken by default).
    *Corrected 2026-12-27:* 2 is no upper bound for a wire and not on the
    safe side; the notes say so.
11. **Plugin check windows (D1).** A plugin's check opens a window only
    for the two checks OpenOHL measures for (the Distance between
    conductors windows, which have their page); the others are listed
    greyed. *Recommendation*: no generic page until a third kind of
    plugin check exists; Analyses says it.

### From the terrain windows (batch D5a)

12. **SAFETY — the LiDAR ground is the lowest point of each cell.**
   *Build from LiDAR* and the ground built when a model opens keep the
   lowest ground-class point of each 1 m cell; the clearances to that
   surface are larger than to the points above it, by up to the points'
   spread in a cell, and ridges narrower than a cell are lost (NOT ON THE
   SAFE SIDE, [theory](../theory/terrain.md#the-lowest-point-of-each-cell)).
   The clearance results do not say which ground they measured to.
   *Recommendation*: the clearance results name the ground (TIN by name,
   or "LiDAR ground: lowest per 1 m cell") and, for a LiDAR-built ground,
   say NOT ON THE SAFE SIDE with a hint to add a point rule on the ground
   classes; later, a cell option *highest* or *median* for a check ground.
   **Answered:** Decision (2026-12-06): "Unless it's very critical go
   ahead with recommendations" — built 2026-12-07
   ([The ground in the results](../user-guide/terrain-surfaces.md#the-ground-in-the-results));
   the cell option is ROADMAP U16.
13. **SAFETY — heights and coordinates are not converted on import.**
   The point cloud's coordinate system is kept as a label; LAS/LAZ,
   survey and TIN files are taken as they are, and the project's height
   datum converts nothing. A cloud in ellipsoidal heights in a project in
   heights above the geoid puts the ground tens of metres off (too low:
   every clearance too large); a file in another horizontal system lands
   elsewhere (warned only when far from the line). *Recommendation*: at
   import, read the file's horizontal and vertical systems (LAS 1.4 WKT
   record) and refuse or convert when they differ from the project's,
   warning when the file names none.
   **Answered:** Decision (2026-12-06), as recommended — built
   2026-12-07: read from the WKT record or the GeoTIFF keys; another
   system refused (converted within one datum when asked), other
   heights refused, none given warned in the result and the cloud's
   notes; surface and survey imports warned
   ([The files' coordinate systems](../user-guide/lidar-points.md#the-files-coordinate-systems)).
   **Answered again:** Decision (2026-12-08): "It should be converted to
   the current system if coordinates are detected from another system"
   ([decision log](decisions.md#2026-12-08-decided-the-eighth-round-of-answers-built-the-ratings-kind-coordinates-converted-several-surfaces-the-time-of-scan)).
   *Built (2026-12-08):* another plan system converted into the
   project's at LAS/LAZ, survey and TIN import, from which to which and
   the largest shift said; refused only where no conversion is defined;
   other heights still refused, with the reason (a geoid model is not
   included)
   ([The files' coordinate systems](../user-guide/lidar-points.md#the-files-coordinate-systems)).
14. **Sources of the terrain theory.** The ASPRS LAS 1.4 specification,
    the LandXML schema, the world-file convention and the EPSG / IOGP
    guidance notes are not in the reference library, so the theory
    cites no section or page. *Recommendation*: add them to
    local-data/documents and cite sections in the theory.
    **Answered:** Decision (2026-12-08): "keep as is, I'll give the
    documents later" — kept as is until the documents are given.
15. **Two help entries in the LiDAR point window.** The tool form's intro
    opens the Edit tool's section; the new *LiDAR points: user guide ↗*
    opens [Editing LiDAR points](../user-guide/lidar-points.md#editing-lidar-points).
    *Recommendation*: the tools batch points the intro of this form at
    the new section and the second button goes. *Done (D5a): the intro
    opens [Editing LiDAR points](../user-guide/lidar-points.md#editing-lidar-points)
    (batch D4 had pointed it at the Edit tool's short
    [Edit on a LiDAR point](../user-guide/tools-general.md#edit-on-a-lidar-point),
    which links there); the second button is gone.*
16. **Imported surfaces with overlapping triangles** are kept (two
    heights at one place). *Recommendation*:
    refuse or report overlapping triangles at import.
    **Answered:** Decision (2026-12-06), as recommended — built
    2026-12-07: reported at import (how many, where), refused when the
    heights differ by more than 1 cm
    ([Overlapping triangles](../theory/terrain.md#overlapping-triangles)).
    **Answered again:** Decision (2026-12-08): "This applies to only one
    ground. Multiple could be imported as this might be needed for
    foundation calculations later"
    ([decision log](decisions.md#2026-12-08-decided-the-eighth-round-of-answers-built-the-ratings-kind-coordinates-converted-several-surfaces-the-time-of-scan)).
    *Built (2026-12-08):* the overlap check is within one surface; a
    second surface over the same ground is kept apart and named, the
    import saying which it overlaps; the checks keep measuring to the
    one surface chosen for them
    ([Terrain surfaces › Import ground data](../user-guide/terrain-surfaces.md#import-ground-data)).
17. **"Only around the line" of the LAS export** is the rectangle round
    the structures, not a band along the spans: an angled line exports
    far more than needed. *Recommendation*: keep it (simple and never
    too little), say it in the window's note.
    **Answered:** Decision (2026-12-06), as recommended — kept, said in
    the window's note and on [Export LAS/LAZ](../user-guide/lidar-points.md#export-laslaz)
    (2026-12-07).

### From the tables (batch D6)

No SAFETY item: the tables hold values the calculations take as typed;
where a value is not on the safe side, its column says it on the page
and in the theory (the glaze ice of a weather case without density, a
target typed in the Sections table).

18. **The string limits' hover texts say "not checked".** The Strings
    and String library tables' **Max load**, **Max swing**, **Max
    across** and **Max along** say "not checked by OpenOHL (for a plugin
    or a report)" or "kept, not checked"; Checks › String checks compares
    each with the string's force and swing
    ([theory](../theory/string-checks.md#what-is-checked)). The page says
    what the code does. *Recommendation*: the hover texts say "checked by
    Checks › String checks" (a text change in `tables/columns.rs`).
    **Answered:** Decision (2026-12-07): "go ahead with recommendations"
    — built 2026-12-07 (the tables, the string editors and the type workspace).
19. **The Sections table's *Value [kN]*.** The header shows kN for every
    condition; for a sag or a catenary constant the value is in metres.
    The page says so. *Recommendation*: the header **Value** with the
    unit in each cell (`32.5 kN`, `1 450 m`), as the condition cell
    already says which.
    **Answered:** Decision (2026-12-07): "go ahead with recommendations"
    — built 2026-12-07: typed without a unit, the condition's; the other unit
    refused with the reason.
20. **The Electrical systems table's *KV*.** The voltage's header shows
    "KV" (the header's first letter is made upper case). *Recommendation*:
    `style::column_header` keeps a unit symbol's case (kV, kA).
    **Answered:** Decision (2026-12-07): "go ahead with recommendations"
    — built 2026-12-07.
21. **Units not in brackets or missing in some headers.** Structures:
    *Soil ρ Ω·m*, *Earthing Ω*, *Snow s_k kN/m²*, *Wind study Pa*;
    Jumpers: *EI N·m²*; String library: *Length*, *Weight*, *Wind area*,
    *Stiffness*, *Half width*, *Spacing*, *Cantilever*, *Compression*
    (the unit only in the hover text); String shapes: the sizes (m). The
    page gives every unit. *Recommendation*: the units added to the
    names and Ω, Ω·m, kN/m², Pa and N·m² to the header's unit list, so
    every header shows *name [unit]*.
    **Answered:** Decision (2026-12-07): "go ahead with recommendations"
    — built 2026-12-07: a hover text that starts with its unit gives the header's.
22. **A target in the Sections table is reached for the section alone.**
    The section is solved with its own strings and objects; where it is
    solved with others (shared strings or spacers, flexible structures)
    the value after Apply may differ a little from the target (said in
    the [theory](../theory/sagtension.md#a-target-typed-in-the-sections-table)).
    *Recommendation*: after Apply, the message gives the value reached in
    the line's solve when it differs from the target by more than its
    rounding.
    **Answered:** Decision (2026-12-07): "go ahead with recommendations"
    — built 2026-12-07 ([theory](../theory/sagtension.md#a-target-typed-in-the-sections-table)).
23. **"String builder ▾" is drawn with a box.** Above the String library
    and String shapes tables the button reads *String builder ☐* in the
    rendered window: the application's fonts have no ▾ (the same glyph
    is in 17 places of the code). The page names it as the code does.
    *Recommendation*: a glyph the fonts have (⏷ or ▼, as the dock's tab
    menu draws) or *String builder…*, checked once in a rendered window.
    **Answered:** Decision (2026-12-07): "go ahead with recommendations"
    — built 2026-12-07: *String builder…*; a test reads every text of the
    application and checks it has none of the glyphs the fonts lack (▾;
    the other ▾ are in code comments, describing the arrow egui draws
    itself).


### From the drawing windows (batch D5b)

24. **SAFETY — the cut's readouts read as clearances.** The panel's
    *to circuit phase* is the distance in the plane to the wire's axis
    where it crosses the plane (the radius not deducted, a wire nearer
    just off the plane not counted), and without a terrain surface
    *above the ground* is measured to the lowest LiDAR ground point of
    each 0.5 m across (NOT ON THE SAFE SIDE when read as a clearance,
    [theory](../theory/drawings.md#the-cross-section)). The panel's
    header names the ground (*ground: the LiDAR ground (lowest point
    every 0.5 m)*); the readout itself says neither that the distance is
    to the axis nor that it is not a clearance. *Recommendation*: the
    readout says "to the axis of …", with a hover text that the
    clearances are the checks' and that the LiDAR ground is its lowest
    points.
    **Answered:** Decision (2026-12-07), as recommended — built
    2026-12-07 ([Cross-section › The panel](../user-guide/cross-section.md#the-panel),
    [theory](../theory/drawings.md#the-cross-section)).
25. **The Phase plan window's intro is stale.** It still describes each
    structure's figure seen along the line with "arrangement unchanged"
    between; the drawing is tracks and columns. The page says so under
    *What is not there yet*. *Recommendation*: the intro rewritten to the
    tracks and columns (a text change in `plans_window.rs`).
    **Answered:** Decision (2026-12-07), as recommended — built
    2026-12-07.
26. **A plan set ignores the plan windows' *Under it* ticks.** Its route
    and situation plans always draw the project's drawings, the
    orthophotos and the corridor. The page says so. *Recommendation*:
    keep it (a set is the full submission) and say it in the Plan set
    window's intro.
    **Answered:** Decision (2026-12-07), as recommended — built
    2026-12-07.
27. **The optimised paper's note in Profile sheets** says "the fewest
    warnings, then the least paper (fuller sheets), then the fewest
    sheets"; the ranking (`ohl_drawing::paper`) takes the least empty
    paper in the panels before the least paper, as the page and the
    theory say. *Recommendation*: the window's note names the four steps
    in the ranking's order.
    **Answered:** Decision (2026-12-07), as recommended — built
    2026-12-07 (with the fifth, the smallest largest sheet).
28. **A hover text with a gap.** The hover text of *lines below the
    lowest conductor (the project's ground rules)* has a run of spaces in
    the middle (a line break in the string without its `\`).
    *Recommendation*: fix the string.
    **Answered:** Decision (2026-12-07), as recommended — fixed
    2026-12-07.
29. **The weather cases a plan submission asks for are not chosen by
    themselves.** The longitudinal profile is to show the top conductor
    at its least sag and the lowest at its largest sag (ESTI No. 235,
    2.2.2 a), p. 8); the Profile sheets window draws the cases ticked
    per circuit. *Recommendation*: a preset *Plan submission* in the
    weather-case choice that takes the least-sag case for the top
    conductor and the largest-sag case for the lowest, said on the sheet.
    **Answered:** Decision (2026-12-07), as recommended — built
    2026-12-07 ([Profile sheets › Plan submission](../user-guide/profile-sheets.md#plan-submission),
    [theory](../theory/drawings.md#the-weather-cases-of-a-plan-submission)).
30. **Sources of the paper sizes.** ISO 216 (A sizes) and ISO 5457
    (drawing sheets, frames) are not in the reference library: the
    theory gives the sizes without a section or page. *Recommendation*:
    add them to local-data/documents and cite them.
    **Answered:** Decision (2026-12-08): "keep as is, I'll give the
    documents later" — kept as is until the documents are given.

### From OHL-Structure's model and design windows (batch S1)

31. **SAFETY — a pole's drag factor defaults to 1, not said.** The pole
    check's wind on the shaft is pressure × `drag` × D(z), `drag` 1 when
    none is given, and no result says so. SIA 261:2014, Tableau 72
    (p. 110) gives smooth round bars and tubes 1.2 where d√q ≤ 0.07
    (d m, q kN/m²: a thin pole at a low pressure) and 0.5–0.7 above;
    a polygonal shaft is not in the table. The member wind takes the
    table's coefficient since 2026-11-15 and says NOT ON THE SAFE SIDE
    where it keeps 1. Marked on the Pole design page and in the theory.
    *Recommendation*: for a round pole without a drag, the Tableau 72
    coefficient (by d√q at each height, the larger where in doubt); for
    a polygon without a drag, a NOT ON THE SAFE SIDE note on the pole
    check's result naming the factor 1 taken. *Done (S2), as
    recommended:* a round pole without a drag takes 1.2 at every height —
    always "the larger where in doubt": the check's pressure is the
    factored one (d√p overstates the table's parameter) and the
    roughness is not known, so 0.5 or 0.7 are never taken without a drag
    given; a polygon takes 1 with the note in full (`Pole::drag_factor`,
    `Pole::drag_not_safe`, test `pole_check`; validation case
    `structfe-006` gives its drag 1 now). The example steel pole gives
    0.8: unchanged ([theory](../theory/structures-fe.md#the-poles-drag),
    [decision log](decisions.md)). Question 37 below.
32. **The Strings table's *limits* hover says "not checked by OpenOHL"**,
    while OHL-Design's String checks compare them (D1; the same in
    OHL-Design's tables, question 18). *Recommendation*:
    the hover says "compared by OHL-Design's String checks (Checks ›
    String checks)". *Done (S2).*
33. **Empty tables name old buttons**: Attachment points says *+ Point (or
    Point here on a joint, Body)*, Joints *Add joint, then Member between
    two joints picked*; the buttons are **Add a point**, **Point on the
    joint**, **Add a joint**, **Add a member**. *Recommendation*: the
    texts name the buttons as they are. *Done (S2).*
34. **Continuous members' (?) says "the analysis joins them rigidly"**;
    the theory says the analysis is unchanged (the two members share the
    joint's node; a continuous end is only never released by the *end
    releases* option). *Recommendation*: the (?) says "no cut, no shift,
    no bolts there; never released by the end releases option". *Done
    (S2).*
35. **OHL-Structure's guide button.** OHL-Structure had no
    `guide_button`; S1 added `help::guide_button` / `guide_outcome` to
    its own `help.rs`, the same widget as OHL-Design's (*Title: user
    guide ↗*). *Recommendation*: S2 uses it for the Loads, Results and
    Joint details panels (`Panel::guide`) rather than another. *Done
    (S2).*

### From OHL-Structure's joints, loads and results (batch S2)

36. **SAFETY — Add ice starts with a density of 1 kg/m³.** The Load case
    editor's **Add ice** writes ice of 10 mm on every member with the
    density 1 kg/m³ (`case_editor.rs`, "a thickness and a density to
    type"): where the density is not typed, the ice weighs about a
    thousandth of real ice and the case passes with almost no ice load,
    and nothing says so. The page says "1 to start: type it".
    *Recommendation*: start with the weather cases' glaze ice density
    (913 kg/m³, `ohl_weather::GLAZE_ICE_DENSITY`), so that a case added
    and not changed carries real ice; the page says where the value
    comes from. **Done 2026-12-08** (as recommended: 913 kg/m³ to start,
    `ohl_structure_link::ICE_START_DENSITY`; a stored density below
    100 kg/m³ kept and said NOT ON THE SAFE SIDE in the editor, the load
    table and the FE results naming the case; OHL-Design's *own density*
    starts at glaze ice too where it shows none;
    [page](../user-guide/structure-loads.md#a-low-ice-density),
    [decision](decisions.md#2026-12-08-built-ohl-structures-safe-side-questions-36-and-37-of-the-help-review-as-recommended-u20)).
37. **SAFETY — a polygonal pole without a drag takes 1, the member wind
    2.1.** Built as question 31 recommends: a polygonal pole without a
    drag takes 1 and its pole check says NOT ON THE SAFE SIDE in full.
    The member wind of a polygonal tube (a tower's member) takes 2.1
    without a drag (SIA 261:2014 Tableau 71's boxes, the larger; a
    polygon is not in the table: assumed, conservative). The same shape
    gets two factors. *Recommendation*: a polygonal pole without a drag
    takes the member wind's 2.1 (assumed, conservative, said in the
    case's notes) and the NOT ON THE SAFE SIDE note goes; a pole of many
    sides whose drag is known gives it (Pole design). **Done 2026-12-08**
    (as recommended, on the member wind's own reference width: 2.1 on the
    width across the corners, 2.1 / cos(π/n) on the pole's diameter
    across flats, the same force per metre as the member wind;
    `pole::polygon_drag`; the note gone;
    [theory](../theory/structures-fe.md#the-poles-drag),
    [decision](decisions.md#2026-12-08-built-ohl-structures-safe-side-questions-36-and-37-of-the-help-review-as-recommended-u20)).

### From the network windows (batch V1)

No safe-side gap was found: the network's context wires are a drawing
never used by a check, and every check on a working set or an offline
file says NOT ALL CHECKED for what it did not pull in
([theory](../theory/scoped-checks.md)). The questions are about work
that can be lost or rights shown wrongly.

V1-1. **Hosting stops without asking.** While OHL-Design hosts a
    project, File › Open, Close, New project, the example and quitting
    stop the server at once: every user is let go, and an edit of
    theirs the server had not answered is lost. OHL-Server asks first
    (*Stop the server*, naming who is connected). *Recommendation*: ask
    the same in OHL-Design, naming who is connected; Escape keeps
    hosting. (Said on the page now.) **Done 2026-12-08** (as recommended:
    the Stop hosting window; [decision](decisions.md#2026-12-08-built-the-network-windows-questions-of-the-help-review-as-recommended-o17)).
V1-2. **The Roles page on a network.** It shows the project file's three
    roles (viewer, designer, admin) even when joined to a network's
    server, where the network's roles and assignments decide.
    *Recommendation*: on a network, the page says that the network's
    rights decide, names the user's assignments (the server's *explain*
    answers it) and hides the project file's table. (Said on the page
    now.) **Done 2026-12-08** (as recommended; *explain* is for admins, so
    a question of its own, `my_rights`, answers any user about
    themselves).
V1-3. **The joined copy is replaced at every join.** File › Join a
    server writes the project into OHL-Design's folder of joined
    projects, one file per server and user, and replaces it at the next
    join; Join a network does the same per line. Work done in that file
    offline (opened with File › Open) is lost without a word.
    *Recommendation*: before replacing it, keep a file that holds
    revisions or changes the server does not have under a dated name and
    say so; the offline way stays the bundle. (Said on the pages now.)
    **Done 2026-12-08** (as recommended; also kept when it cannot be
    told — no note of its last join).
V1-4. **The Working set window's note says "(phase 10)"**: *neighbours
    beyond it … are not pulled in yet (phase 10)* — phase 10 is built on
    the server; it is the desktop's check windows that do not pull them
    in. *Recommendation*: "the check windows here do not pull them in
    (NOT ALL CHECKED, said); the network's own checks do". **Done
    2026-12-08.**
V1-5. **Delete a saved working set** (Join a network) deletes at once,
    without asking. Only the saved name and its picks go, never anything
    of the line. *Recommendation*: keep it (said on the page).
V1-6. **Import bundle is described twice**: the new section
    [The Import bundle window](../user-guide/offline-working-set.md#the-import-bundle-window)
    and a paragraph of Versions' *Offline work* (batch D7's page).
    *Recommendation*: D7's paragraph keeps the command line and links to
    the window's section.
    *Done (D7): the paragraph keeps the command line and the menu entries
    and links to the window's section.*
V1-7. **Host this project has no address field** (it listens on every
    network of the computer; `ohl serve --bind` chooses one).
    *Recommendation*: keep it (the port and the firewall decide who
    reaches it); said on the page.

### From the project, file and version windows (batch D7)

Two safe-side gaps (D7-1, D7-3), from the code; the pages say what the code does.

D7-1. **SAFETY — Export writes the weather cases not solved yet as
    empty.** OHL-Design solves a weather case only when it is shown; File ›
    Export › The line… hands every case to the format as it is, so a case
    never shown goes out with no wires (in the wire, span, GIS and IFC
    files) while the window says *the line and its N solved weather
    case(s)*. A file used elsewhere for clearances may then lack the case
    that governs. From the code, not seen in a run. *Recommendation*:
    solve every case before an export (as the checks do), or export only
    the solved ones and name the others in the window and the file.
    **Answered:** Decision (2026-12-07), as recommended (the first form)
    — built 2026-12-08: the export solves every case first and waits,
    the window says so; the problem confirmed first in a test
    ([Import and export](../user-guide/import-export.md#the-import-into-the-line-and-export-windows)).
D7-2. **The operation log has no line column.** It lists every
    project line's entries, but **Reverse** is refused for an entry of
    another line than the one you work on. *Recommendation*: a *line*
    column, and Reverse greyed out (with why) on other lines' entries.
    **Answered:** Decision (2026-12-07), as recommended — built
    2026-12-08, the picture again
    ([Versions › The Operation log window](../user-guide/versions.md#the-operation-log-window)).
D7-3. **SAFETY — A local wind factor below 1 is not said.** A span's
    **Local wind ×** (Properties, Sections table) takes 0 to 10; below 1
    it lowers the wind on the span — blowout, tensions, structure loads
    and clearances — and nothing in the results or the theory marks it.
    *Recommendation*: a NOT ON THE SAFE SIDE line in the results of every
    check run with a factor below 1 on a span (naming the spans), and the
    mark in the theory (what it leaves out, why it can be unsafe, what
    makes it safe: a wind study or the code's terrain factor).
    **Answered:** Decision (2026-12-07), as recommended — built
    2026-12-08, the input range kept
    ([theory](../theory/wirefe.md#local-winds-per-span)).


### From the manual batch (M1)

One safe-side gap (38), from the code; the pages say what the code does.
The others are two words for one thing, found while writing the
glossary; the glossary names both for now.

38. **SAFETY (wording) — the buckling factor's hover says "unticked: 1".**
    OHL-Structure's Inspector (member row, `inspector.rs`) and the
    Members table's *k* column (`tables.rs`, "none: 1") say that a
    member without a factor takes k = 1 on its full length; the checks
    (ASCE 10-97 and SIA 263) then take the buckling lengths from what
    braces the member
    ([theory](../theory/asce10.md#buckling-lengths-from-what-braces-the-member)),
    which the pages now say. A user who reads the hover may type 1 to be
    "safe" and change nothing, or trust a length the check does not use.
    *Recommendation*: the hovers say "unticked: the buckling lengths
    from what braces the member (theory)"; no calculation change.
    **Answered:** Decision (2026-12-09), as recommended (the standing direction, "Unless it's very critical go ahead with recommendations") —
    built 2026-12-09: both hovers say so, naming the theory's section
    ([OHL-Structure › Member cross-sections](../user-guide/structure-design.md#member-cross-sections)).
39. **The insulator library has two names.** OHL-Design lists the
    assemblies in Line › Structures › **String library table** and edits
    them in Line › Structures › **Insulators library**; the glossary
    calls them insulator assemblies. *Recommendation*: one name in both
    windows ("Insulator assemblies"), the table and the editor linked.
    **Answered:** Decision (2026-12-09), as recommended (the standing direction, "Unless it's very critical go ahead with recommendations") —
    built 2026-12-09: Line › Structures › **Insulator assemblies
    library** and **Insulator assemblies table**, the buttons and hover
    texts naming them so, each page linking the other
    ([The Insulator assemblies table](../user-guide/tables.md#the-insulator-assemblies-table)).
40. **"Country server" and "a network's server".** The user guide says
    both for one thing (desktop-app, network-commands,
    server-deployment, server, shared-towers, working-set).
    *Recommendation*: "a network's server" in the user guide, "country
    server" only in the design documents; the glossary keeps the old
    word as a pointer.
    **Answered:** Decision (2026-12-09), as recommended (the standing direction, "Unless it's very critical go ahead with recommendations") —
    built 2026-12-09: the user guide's text and File › Join a network's
    hover say "a network's server"; links into the design documents keep
    their anchors.
41. **"Clearances" beside "Vertical clearances" and "Radial
    clearances".** The wire clearances' results window is titled
    *Clearances* (`dockable.rs`), so the three read as one family.
    *Recommendation*: title it **Wire clearances**, as the page and the
    glossary call it.
    **Answered:** Decision (2026-12-09), as recommended (the standing direction, "Unless it's very critical go ahead with recommendations") —
    built 2026-12-09: the window (and its dock tab) is titled **Wire
    clearances**; the pages say *the Wire clearances window*. Its
    pictures were taken again on 2026-12-26 and show the title.
42. **Branch and the three levels.** The command line keeps
    `ohl project branch` where the windows say *project line*. Three
    levels: a structure's *detail level* (1 to 4, how much its file
    describes), the *calculation level* (rigid or flexible structures in
    the wire solve) and the views' *level of detail* (how finely they
    draw by distance). *Recommendation*: keep them; the glossary says
    what each means and that they are not the same.
    **Answered:** Decision (2026-12-09), as recommended (the standing direction, "Unless it's very critical go ahead with recommendations") —
    kept, nothing changed.
