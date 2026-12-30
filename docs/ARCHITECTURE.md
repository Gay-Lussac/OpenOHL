# Architecture

> Subject to the architecture decisions ([ADR-0001](adr/0001-license.md) to [ADR-0010](adr/0010-version-control.md); the index is under Design › Architecture decision records). Requirements in [Design goals](DESIGN_GOALS.md).

## Principles

1. **Fast by construction**: the core engine is native Rust; Python is an optional scripting/plugin layer.
2. **Layered**: data model → engines → session/server → clients. Lower layers do not depend on upper ones; the few places where a crate reaches across a layer are listed under [Layers](#layers) as they are.
3. **Headless engines**: every calculation runs without a GUI (library + CLI), so it can be scripted, tested and run on servers.
4. **Everything is a command**: all edits go through serialisable commands applied by an authoritative session. This gives undo/redo, history, audit and multi-user collaboration with one code path.
5. **Interfaces, not implementations**: modules communicate through traits / documented interfaces. Implementations can be swapped by plugins.
6. **Open data**: open, versioned project format.
7. **Traceability**: every result can report the models, standards and parameters that produced it.
8. **Display ≠ model**: LOD and streaming only affect what is loaded/rendered, never the engineering data used for calculations.

## Layers

```
┌──────────────────────────────────────────────────────────────────┐
│ Clients     Desktop app (ohl-app) · CLI (ohl-cli) · Python (ohl-py)│
│             · web client (served by ohl-server)                    │
│             ohl-validation (the benchmark runner of `ohl validate`)│
├──────────────────────────────────────────────────────────────────┤
│ Session     ohl-session: project file, commands, operation log,    │
│             undo/redo, versions, grants; ohl-server: many users    │
│             ohl-io: import/export, also into and out of projects   │
├──────────────────────────────────────────────────────────────────┤
│ Engines     sagtension · wirefe · line · loads · structures-fe ·   │
│             clearance · thermal · spotting · bom · drawing         │
├──────────────────────────────────────────────────────────────────┤
│ Domain      cables · weather · wireloads · structures · sections · │
│             terrain · lidar · pointcloud · crs · background        │
├──────────────────────────────────────────────────────────────────┤
│ Core        ohl-core: units, geometry, project grid, time budgets  │
│             ohl-plugins (WASM host) · ohl-render                   │
└──────────────────────────────────────────────────────────────────┘
```

What the crates' dependencies are (`cargo metadata`, 2026-10-26), where
the picture alone would say otherwise:

- **`ohl-io` uses `ohl-session`** (project formats, neutral exchange,
  surfaces and imports into a project: `projects.rs`, `neutral.rs`,
  `surfaces.rs`, `import_into.rs`), so it is drawn in the session layer,
  above the engines it also uses (`ohl-line`, `ohl-loads`,
  `ohl-clearance`).
- **`ohl-lidar` uses `ohl-line`** (a domain crate on an engine:
  `along_spans`, `far_tile_warnings` take the line's spans). An exception,
  kept as it is.
- **`ohl-validation`** runs the benchmarks against fourteen engine and
  domain crates; it is a client of them (used by `ohl-cli`), not part of
  the core.
- **`ohl-sections`** (the cross-section library) is a domain crate: used by
  `ohl-structures-fe`, `ohl-loads`, `ohl-io` and the structure application.
- Within a layer crates use each other (`ohl-spotting` → `ohl-bom`,
  `ohl-thermal` → `ohl-clearance`, `ohl-clearance` → `ohl-structures-fe`
  and `ohl-document` (the words that warn),
  `ohl-pointcloud` → `ohl-lidar`, `ohl-drawing` → `ohl-background`).
- **`ohl-app` uses three crates of the structure application**:
  `ohl-structure-edit` (its structure screen: one implementation of the
  edits), `ohl-structure-loads` and `ohl-structure-link` (the line values
  written for OHL-Structure, the structure screen's load cases). No other
  core crate depends on `apps/structure` crates.

## Modules

Every core module is a Rust crate under `crates/` (workspace members, with `apps/structure/*`):

| Crate | Responsibility |
|---|---|
| `ohl-core` | Units (SI inside, US customary and SI at the boundary), geometry, the project grid of spatial chunks, time budgets and cancellation (exit clauses), text and file helpers |
| `ohl-files` | The files a user edits as every program writes them: whole or not at all (`write_whole`), and never unasked over what another program wrote meanwhile (`write_over`); no other crate of the workspace under it |
| `ohl-cables` | Wire library (`.ohlw`): components, composite properties, stress-strain and creep curves, wire models, electrical data |
| `ohl-weather` | Weather cases (`.ohlwc`: temperature, wind, ice) and the loads they put on wires; code-agnostic |
| `ohl-wireloads` | Additional loads on wires: point loads (N) and distributed loads (N/m), permanent or per load case |
| `ohl-sagtension` | Catenary (also segmented, with point loads), change of state, tension sections (ruling span and exact equal-H), non-linear wires, tension criteria, stringing charts |
| `ohl-wirefe` | Finite-element wire systems: exact elastic catenary elements, truss strings, 3D Newton solver |
| `ohl-line` | Line model (`.ohl.json`): routes, structures, attachments, sections, jumpers, electrical systems; 3D solving (RS and FE, elements following the curves), incremental re-solving, exports |
| `ohl-structures` | Structure type library (`.ohls`) and insulator library (`.ohli`); placement of types into a line; deriving types from a line |
| `ohl-structures-fe` | Structure analysis: 3D truss/frame/cable finite elements (members of a full-design `.ohls`, or `.ohlfe`; P-Delta, skyline solver), member usage, poles (`.ohlp`) and the pole check |
| `ohl-sections` | Cross-section library (`.ohlsec`): standard profiles and materials shared by a project, cross-section properties from the dimensions, projected widths for wind |
| `ohl-loads` | Load cases (`.ohllc`: weather × wire condition × load factors), the loads on the structures at every attachment, wind on structures, capacity checks (Method 1 allowable spans, Method 2 load trees, FE and pole) |
| `ohl-terrain` | Survey points (CSV/XYZ, feature codes, breaklines), TIN, ground heights and exact profiles |
| `ohl-lidar` | LAS/LAZ reading, class schemes (`.ohlc`), corridors, classification (ground filter, height classes) |
| `ohl-project-file` | How a project file is opened, for the three crates that keep tables in it (`ohl-session`, `ohl-pointcloud`, `ohl-background`): the connection's settings, what a file may define, how much a packed value may become |
| `ohl-pointcloud` | Point clouds in the project file (chunk × class blocks with levels of detail), COPC read and write, point-source interface |
| `ohl-clearance` | Clearances of solved wires by rule (`.ohlr`: ground, points, other lines, same line), envelopes; galloping ellipses, blowout against the right of way, vegetation, as-built wire fits |
| `ohl-implausible` | Solutions of a wire that are no real wire, or lost some of it: they count as not solved, with why (taken by the checks, the views, the loads, the session and the server) |
| `ohl-ice-drop` | The jump of a conductor over time when its ice drops (in active development; used by the ice shedding rules with `method = "dynamic"`): a section as point masses joined by elastic bars, started where the line's own solve puts it; its own checks of energy and division, or no result |
| `ohl-thermal` | Thermal rating: IEEE 738, CIGRE TB 601 / TB 207, transient, solar position, ambient cases (`.ohlta`), clearance-limited temperature |
| `ohl-spotting` | Optimum structure spotting: least-cost structure positions, types and extensions along a route profile (dynamic programming) |
| `ohl-construction` | Construction outputs from the line's own solves: stringing charts of chosen sections over a range of temperatures (initial in the blocks, initial and final as solved) and the clipping offsets of one pull; CSV, text and a printable HTML page |
| `ohl-document` | The printable document of every report: headings, paragraphs, lists (NOT ON THE SAFE SIDE marked: the words that warn in every report and every box of notes are decided here, `is_warning`), tables (rows above a limit flagged), preformatted text, written as one HTML page with no external resources (printed or saved as PDF by a web browser) |
| `ohl-reports` | Reports of a line as documents, from its own solves: the line summary (statistics, structures, the spans' attachment, mid and low points in one weather case with the ground under them, the sections with sagging data and wire lengths, the circuits), the criteria report and the structure heights flagged above an optional limit; KML (WGS84) and shapefiles (the line's coordinates) |
| `ohl-bom` | Bill of materials (structures, insulators, cut lengths, hardware) and cost estimate (`.ohlcost`) |
| `ohl-drawing` | Plan and profile drawings per route and profile exports: SVG, DXF, PDF, PNG, CSV, XML |
| `ohl-background` | Backgrounds in the project file: orthophotos (GeoTIFF / world files, JPEG tiles with a zoom pyramid) and DXF drawings |
| `ohl-crs` | Coordinate systems (EPSG, proj4), transformations of points and lines; pure Rust |
| `ohl-io` | Import/export: format traits and registry, built-in formats (CSV, KML/KMZ, OHL XML, LandXML, GeoJSON, Shapefile, GeoPackage, IFC4, XLSX), structures along a route, formats and projects from WebAssembly plugins |
| `ohl-session` | Project file (`.ohl`, SQLite), validated commands, operation log, per-user undo/redo, admin rollback, roles, live incremental solving; version control (revisions, branches, merge — ADR-0010), edit grants and reviews; spatial index |
| `ohl-store-pg` | A country server's database (in active development, ADR-0013): the session's store on PostgreSQL with PostGIS (one model of the network as a store), the network's schema and migrations, the writer's lock, import of project files (ids renamed, twin towers listed) and export of one model as a project file |
| `ohl-server` | Server mode (pre-alpha, in active development): a project hosted over QUIC, edits applied in one order and broadcast, clients' replicas, presence, soft locks, invitations; the web client (HTTPS + WebSocket) |
| `ohl-render` | wgpu renderer: lines, points, surfaces in an offscreen texture; orbit camera; chunks with levels of detail, frustum culling and streaming; headless images |
| `ohl-plugins` | Plugin manifests (`ohl-plugin.toml`), compatibility checks, the sandboxed WebAssembly component host (WIT worlds for formats, projects, terrain, design codes) |
| `ohl-member-check` | A structure's member and joint checks by a plugin (2026-11-11): the finite-element model and its solved cases mapped to the plugin interface's records (`member-check`), one call per structure with all its load cases, and the results back as the members' usage with the core's own remarks; the one crate that knows both `ohl-structures-fe` and the plugin host. Used by `ohl-loads` (the line's structure check), `ohl-cli` (`ohl structures fe`) and the structure application's link |
| `ohl-validation` | Validation framework: cases (`benchmarks/`), runner and reports (`ohl validate`); a client of the engines it checks |
| `ohl-app` | OHL-Design, the line application `ohl-design` (egui, ADR-0009): 3D, plan, profile, properties, tools, tables, library editors, checks, Python console, plugin manager |
| `ohl-cli` | The `ohl` command-line tool |
| `ohl-py` | Python bindings (PyO3, `import ohl`): so far only unit conversion (`convert`, `quantity_kinds`). The scripting surface in use is OHL-Design's embedded Python console |

The structure application (`apps/structure/`, [its crates](development/structure-app.md))
is kept apart from the core: its crates depend on core crates, and of the
core only `ohl-app` depends on some of them (`ohl-structure-edit`,
`ohl-structure-loads`, `ohl-structure-link`; above); its tests run on
their own. Within the application, **the engines** (`ohl-line`,
`ohl-loads`, `ohl-clearance`, `ohl-structures-fe`, `ohl-weather`,
`ohl-cables`) **are reached only through `ohl-structure-link`**; the
other application crates use the core's model and format crates directly
(`ohl-core`, `ohl-structures`, `ohl-sections`), and `ohl-structure-app`
also `ohl-render` and `ohl-plugins`.

The foundations application (`apps/foundations/`, [its
crates](development/foundations-app.md), in active development) stands on
the structure application: only its `ohl-foundation-link` depends on
`ohl-structure-link`; no crate of the core or of the structure application
depends on it.

**The boundary between the programs.** Where a core program needs the
structure side, the programs talk instead of the crates depending on each
other: OHL-Design starts OHL-Structure (`ohl-structure`, found through
`OHL_STRUCTURE_APP`, next to `ohl-design`, or on the `PATH`) with a
line-values file (JSON) and watches the files it saves; `ohl structure
analyse|report` starts the structure side's headless tool
`ohl-structure-report --request -` (found through `OHL_STRUCTURE_REPORT`,
next to `ohl`, or on the `PATH`), writes a JSON request on its input and
reads a JSON reply on its output (`ohl-structure-request` /
`ohl-structure-reply`, [data model](development/data-model.md#structure-request-and-reply-json)).
The JSON formats are the contract; each side has its own types for them,
and `apps/structure/ohl-structure-tests/tests/ohl_structure_cli.rs` builds
both programs and runs them together.

| Crate | Responsibility |
|---|---|
| `ohl-structure-loads` | A structure's load-case recipes (`[[load_case]]`, `.ohlslc`), their evaluation into the load table, CSV of both; plain data, no line |
| `ohl-structure-link` | Where the application meets the core: the line's structure loads as line values, a table case as finite-element loads (later the cross-section library and saving back) |
| `ohl-structure-tests` | Tests of the application with the core (test-only) |
| `ohl-structure-edit` | The edits of a structure file (`toml_edit`, comments kept), undo and redo of whole edits, what each level still lacks (`missing(level)`); no UI. `ohl-app`'s structure screen calls the same edits (on the basics: points, strings, wire points, sets) |
| `ohl-structure-export` | The exports of a level 3 structure ([Structure exports](development/structure-exports.md)): IFC4, IFC2x3, SAF, CSV tables; the tool `ohl-structure-export`; the structure report and the tool `ohl-structure-report`, which also answers `ohl`'s JSON requests (`--request`) |
| `ohl-structure-app` | OHL-Structure, the structure application `ohl-structure` (egui): a `.ohls` in 3D, the File, Edit, View, Geometry, Body, Design, Loads, Results and Help menus at the top (aligned with OHL-Design's), their panels docked and movable under them (the 3D view with its hotbar of tools, the Inspector, the tables as tabs) |

## Session & collaboration

```
 Client A ──┐  commands ►                    ◄ change sets
 Client B ──┼──────────────►  ohl-session  ─────────────► all clients
 Client C ──┘                (authoritative)
                                   │
                              engines recompute affected sections
```

- Desktop single-user = the same session running in-process; joined, the application keeps a replica of the project and applies the server's broadcasts with the same code (`ohl-server`).
- Server mode, pre-alpha (`ohl-server`, [Server mode](user-guide/server.md)): edits are requests answered after the broadcast; no optimistic prediction, whole-project copy on join, QUIC only for the application; browsers join through the web client (HTTPS + WebSocket, the line and server-solved wires as JSON).
- Commands are validated, applied atomically, appended to the log, and broadcast as change sets.
- Recalculation is incremental: a change marks dependent objects dirty (structure → its sections → their clearances) and only those are recomputed.
- See ADR-0005.

## Rendering, LOD & streaming

- World split into a fixed quadtree grid of spatial chunks (project CRS); render distance per layer.
- Terrain, LiDAR points, structures and wires drawn by chunk at three levels of detail; point clouds streamed by node (stored levels of detail, or a COPC octree) under a point budget ([Level of detail](user-guide/desktop-app.md#level-of-detail)).
- Not yet: GPU instancing, structure mesh LODs from the library, wires tessellated on the GPU, sending a joined user only the chunks they view.
- Background loading threads; the UI thread never waits on I/O or computation.
- See ADR-0006.

## Plugin system (ADR-0003)

Three tiers, same API surface:

| Tier | For | Notes |
|---|---|---|
| **Native Rust** | Performance-critical engines, first-party modules | Compiled in, fastest |
| **WebAssembly** | Third-party calculations, design codes, checks | Near-native speed, any language (Rust, C, C++, Zig…), sandboxed — safe to run on a shared server |
| **Python** | Scripts, reports, glue, prototyping, I/O formats | Easiest for engineers; not in hot loops |

WebAssembly plugins implement a WIT world of `crates/ohl-plugins/wit/`: `io-plugin` (file formats, extension point `io`), `terrain-plugin` (`terrain`), `project-plugin` (`project`, projects from other programs), `code-plugin` (`design-code`), `check-plugin` (`check`) and `code-check-plugin` (a design code that also runs checks); the package is `ohl:plugin`, SDK 0.3. Python plugins are scripts run by the application's console. Each plugin declares the interface version it targets in its manifest; see [Writing plugins](development/plugins.md). Further extension points (wire models, reports, solvers, GUI tools) are planned.

## Tech stack (ADR-0002)

- **Core & engines**: Rust (speed, memory safety, background threads), `nalgebra` for linear algebra, `faer` for large dense systems (the electric field's tiled floors), a skyline LDLᵀ solver for structure FE.
- **Renderer**: `wgpu` (Vulkan / Metal / DirectX 12; WebGPU in the browser).
- **GUI toolkit**: egui with wgpu ([ADR-0009](adr/0009-gui-toolkit.md)).
- **Networking**: QUIC (`quinn`, TLS via `rustls`) for the application; HTTPS + WebSocket (`tokio-tungstenite`) for the web client.
- **Geospatial**: pure Rust, no native GIS library: `proj4rs` with EPSG definitions, `las`/`laz` for point clouds (COPC read and written), formats written from their public specifications.
- **Scripting**: Python via PyO3 (`ohl-py`), WASM runtime (`wasmtime`) for plugins.
- **Storage**: SQLite (`rusqlite`) for the project file, `zstd` compression of point and surface blocks; for a country server, PostgreSQL with PostGIS (separate programs) through the `postgres` client (MIT OR Apache-2.0), behind the same store interface (ADR-0013).
- **Quality**: cargo test, clippy, criterion benchmarks; validation cases (`ohl validate`, 236 cases in `benchmarks/`); pytest for bindings. The checks run locally before each push; the CI workflow is started by hand only (lint, tests, validation cases, docs; macOS, Windows and the benchmarks in a full run).
- **Docs**: mdBook (this book: user guide, theory manual, design) and `cargo doc` (API).
