# OpenOHL

An open-source, modular set of desktop applications and engines for designing and analysing overhead power lines (OHL = overhead lines).

[![License: AGPL-3.0-or-later](https://img.shields.io/badge/license-AGPL--3.0--or--later-brightgreen.svg)](LICENSE)
[![Rust edition 2024](https://img.shields.io/badge/rust-edition%202024-orange.svg)](Cargo.toml)
[![Status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-lightgrey.svg)](ROADMAP.md)

![OHL-Design, the line application, with the synthetic example line](docs/images/ohl-design-window.png)

**Names:** OpenOHL is the project; **OHL-Design** is the line application (sag-tension, clearances, line layout), **OHL-Structure** the structure application (structures and their loading) and `ohl` the command line. The launchers are `Start OHL-Design.command` and `Start OHL-Structure.command`.

OpenOHL covers terrain and LiDAR, conductor sag-tension, finite-element wire systems, loads and structure checks, clearances, thermal rating, spotting and drawings. Use it from the desktop applications OHL-Design and OHL-Structure, the `ohl` command-line tool or Python, alone or with several people on one project. Every calculation is open and documented in a theory manual; validation cases with reference results check them (322 cases on 2026-11-29).

> **Pre-alpha.** Phases 0 to 3 of the [roadmap](ROADMAP.md) are built and Phases 4 and 5 are built as a base, all in active development (nothing is approved yet). A qualified engineer must check every engineering result.

## What it does

- **Sag-tension**: exact catenary, change of state, tension sections (ruling span and exact equal-H), non-linear stress-strain and creep, tension criteria, point and distributed loads.
- **Finite-element wire systems**: exact catenary elements, suspension, V- and strain strings, bundles, jumpers, 3D blowout, broken spans.
- **Line model**: routes, structure and insulator libraries, sections, jumpers, electrical systems, incremental re-solving.
- **Terrain and LiDAR**: survey points and TINs, LAS/LAZ and COPC, point clouds stored in the project with levels of detail, ground classification, vegetation encroachment, as-built wire fitting.
- **Clearances**: vertical and radial, to the ground, LiDAR classes, other lines and the line's own wires, by voltage; envelopes over weather cases; galloping ellipses and blowout against the right of way.
- **Loads and structures**: load cases (ice and wind on single spans relative to each structure among them), design-code plugins (EN 50341, IEC 60826, NESC, CSA C22.3, ASCE MOP 74, GO 95; the code parameters are your own data), structure loads, capacity checks, frame/truss finite elements and pole checks.
- **More engineering**: thermal rating (IEEE 738, CIGRE TB 601 / 207, clearance-limited temperature), optimum structure spotting, bill of materials and cost estimate.
- **Drawings and exchange**: plan and profile sheets (SVG, DXF, PDF, PNG); OHL XML, LandXML, GeoJSON, Shapefile, GeoPackage, IFC, KML/KMZ, CSV, XLSX; file-format and project plugins.
- **Projects and collaboration**: a SQLite project file with an operation log and per-user undo, git-like versions (branches, merges, reviews, edit grants), a server mode for several users and a browser client.
- **OHL-Design** (`ohl-design`), the line application: 3D, plan and profile views, editing tools, tables, library and structure editors, a Python console and a plugin manager.
- **OHL-Structure** (`ohl-structure`), the structure application: one structure file from stick figure to full design, its load cases and analysis.
- **OHL-Foundations** (`ohl-foundations`, in active development): what a structure stands on, calculated under its loads by published methods; design codes are plugins.
- **Automatic joint layout** (OHL-Structure, [user guide](docs/user-guide/joint-layout.md)): a lattice tower's member ends placed so that they fit, bolted onto the flange or onto plates. **It does not lay out every joint yet**: on the eight private towers it is measured on, it lays out about half of the joints it can lay out whole — 3 420 of 6 365 (53.7 %, 2026-11-29; 3 392 with one load case a tower and the plates' thickness chosen by the checks, 2026-11-30). The rest is listed with its reason in [Review the joints left](docs/user-guide/joint-review.md) for a person to detail or check. Its results are proposals to check: built, in active development, not approved yet.

## Quick start

You need a Rust toolchain from [rustup](https://rustup.rs) (stable, at least 1.96). Run these commands from the top of the repository.

Start OHL-Design with the synthetic example line, its survey and its weather cases:

```bash
cargo run --release -p ohl-app -- examples/synthetic-line/synthetic-line.ohl.json \
    --terrain examples/synthetic-line/synthetic-survey.csv \
    --weather examples/synthetic-line/weather-cases.ohlwc
```

With no file, `cargo run --release -p ohl-app` opens the start page (File › New project, Open). On macOS you can also double-click `Start OHL-Design.command`. The binary is called `ohl-design`. `ohl-design --help` lists its options.

The `ohl` command-line tool runs every calculation without a window:

```bash
cargo run -p ohl-cli -- info                                           # version information
cargo run -p ohl-cli -- sagtension examples/sagtension/drake-section.toml
cargo run -p ohl-cli -- validate                                       # all validation cases in benchmarks/
```

Python bindings: `pip install ./crates/ohl-py`, then `import ohl`. See [Getting started](docs/user-guide/getting-started.md) for every CLI command and the Python module.

## Documentation

The documentation is an [mdBook](https://rust-lang.github.io/mdBook/) in [`docs/`](docs/SUMMARY.md). It holds the user guide, the theory manual, the design documents, the development guide and the validation report.

```bash
cargo install mdbook
mdbook serve --open      # live preview in the browser
mdbook build             # static site in target/book/ (needs python3)
```

On macOS, double-clicking `Open the manual.command` does the same and installs mdBook the first time. `cargo doc --workspace --no-deps --open` builds the API reference of the crates.

Key pages:

| Page | For |
|---|---|
| [Getting started](docs/user-guide/getting-started.md) | building, the desktop applications, the `ohl` CLI, Python |
| [OHL-Design, the line application](docs/user-guide/desktop-app.md) | views, menus, editing tools, tables |
| [Line files](docs/user-guide/line-file.md) and [project files](docs/user-guide/project.md) | the file formats |
| [Theory: sag-tension](docs/theory/sagtension.md) and [conventions and units](docs/theory/conventions.md) | the engineering behind the results |
| [Data model map](docs/development/data-model.md) | plugin builders: the model, its files and what a plugin sees |
| [Writing plugins](docs/development/plugins.md) | WebAssembly and Python plugins |
| [Architecture](docs/ARCHITECTURE.md) and [design goals](docs/DESIGN_GOALS.md) | modules, performance targets, decisions ([ADRs](docs/adr/README.md)) |
| [Validation report](docs/validation/report.md) | results against published references |

## Workspace layout

One Rust crate per module, in [`crates/`](crates/) (the structure application's crates are apart, in [`apps/structure/`](apps/structure/): see [Structure application crates](docs/development/structure-app.md); the foundations application's in [`apps/foundations/`](apps/foundations/): [Foundations application crates](docs/development/foundations-app.md)):

| Crate | What it holds |
|---|---|
| `ohl-core` | Units, geometry, project grid, time budgets (exit clauses) |
| `ohl-files` | Files of the user, written whole or not at all and never unasked over another program's changes |
| `ohl-cables` | Wire library (`.ohlw`), stress-strain and creep models |
| `ohl-weather` | Weather cases (`.ohlwc`) and the loads they put on wires |
| `ohl-wireloads` | Point and distributed loads on wires |
| `ohl-sagtension` | Catenary, change of state, tension sections, criteria |
| `ohl-wirefe` | Finite-element wire systems: catenary elements, strings, 3D Newton solver |
| `ohl-line` | Line model (`.ohl.json`): structures, attachments, sections; 3D solving |
| `ohl-structures` | Structure types (`.ohls`) and insulator assemblies (`.ohli`) |
| `ohl-structures-fe` | Structure analysis: frame/truss/cable finite elements, poles (`.ohlp`) |
| `ohl-sections` | Cross-section library: standard profiles, cross-section properties (`.ohlsec`) |
| `ohl-loads` | Load cases (`.ohllc`), structure loads, capacity checks |
| `ohl-terrain` | Survey points, TIN, ground heights and profiles |
| `ohl-lidar` | LAS/LAZ reading, class schemes (`.ohlc`), ground classification |
| `ohl-project-file` | Opening a project file: settings, what it may hold, limits on what is unpacked |
| `ohl-pointcloud` | Point clouds in the project file: chunked, compressed, levels of detail |
| `ohl-clearance` | Clearance rules (`.ohlr`), envelopes, galloping, blowout, vegetation, wire fits |
| `ohl-implausible` | Solutions of a wire that are no real wire: not solved |
| `ohl-ice-drop` | The jump of a conductor over time when its ice drops |
| `ohl-thermal` | Thermal rating: IEEE 738, CIGRE, clearance-limited temperature (`.ohlta`) |
| `ohl-spotting` | Optimum structure spotting along a route profile |
| `ohl-construction` | Stringing charts over a range of temperatures and the clipping offsets of a pull |
| `ohl-document` | The printable page every report is printed from (HTML, no external resources) |
| `ohl-reports` | Reports as documents: the line summary, the criteria report and the structure heights; KML and shapefiles of their points |
| `ohl-bom` | Bill of materials and cost estimate (`.ohlcost`) |
| `ohl-drawing` | Plan and profile drawings (SVG, DXF, PDF, PNG) and profile exports |
| `ohl-background` | Orthophotos and DXF drawings kept in the project file |
| `ohl-crs` | Coordinate reference systems: EPSG codes, projections |
| `ohl-io` | Import/export formats and their registry |
| `ohl-session` | Project file (`.ohl`), commands, operation log, undo, versions, permissions |
| `ohl-server` | Server mode (QUIC) and the web client |
| `ohl-render` | wgpu renderer with levels of detail |
| `ohl-plugins` | Plugin manifests, discovery and the WebAssembly host (WIT interfaces) |
| `ohl-member-check` | A structure's member and joint checks by a plugin: the finite-element results mapped to the plugin interface's records and back |
| `ohl-validation` | Validation framework: reference cases, runner, reports |
| `ohl-app` | OHL-Design, the line application `ohl-design` (egui) |
| `ohl-cli` | Command-line tool `ohl` |
| `ohl-py` | Python bindings (`import ohl`) |

Other folders: [`plugins/`](plugins/) (design codes, examples, tests), [`libraries/`](libraries/) (shipped example libraries: wire types, insulators, objects, structure templates, sections; LiDAR class schemes), [`benchmarks/`](benchmarks/) (validation cases with reference results), [`examples/`](examples/) (synthetic lines and job files), [`docs/`](docs/) (the book).

## Plugins

Anyone can add a design code, a file format, a report or a check without forking the core. There are three tiers ([ADR-0003](docs/adr/0003-plugin-mechanism.md)):

- **WebAssembly** components: a stable WIT interface ([`crates/ohl-plugins/wit/`](crates/ohl-plugins/wit/)), sandboxed, written in any language. Permissions are denied by default, and every call has time and memory limits.
- **Python** scripts for reports, imports and exports, and automation.
- **Native Rust** modules inside this repository.

Start with [Writing plugins](docs/development/plugins.md), the [data model map](docs/development/data-model.md) and the examples in [`plugins/examples/`](plugins/examples/) (`hello-wasm`, `hello-python`, `geojson`, `esri-grid`, `project-bundle`). The design codes in [`plugins/codes/`](plugins/codes/README.md) are WebAssembly plugins too. They ship no code tables: every value comes from your parameter file.

## Contributing

Contributions are welcome, especially validation cases with known reference results and reviews of the theory manual. Read [CONTRIBUTING.md](CONTRIBUTING.md) first. It has the development setup, the checks to run before a pull request (`cargo fmt`, `cargo clippy`, `cargo test`) and the **clean-room policy**: implementations are based only on public sources, never on commercial software.

See also [GOVERNANCE.md](GOVERNANCE.md) and the [Code of Conduct](CODE_OF_CONDUCT.md).

## Roadmap

[ROADMAP.md](ROADMAP.md) lists the phases, what is built and what is next: structures at three detail levels, structure–line interaction, foundations, more server and version-control features, and a stable plugin SDK for 1.0.

## Licence

[GNU Affero General Public License v3.0 or later](LICENSE) ([ADR-0011](docs/adr/0011-license-agpl.md)): anyone may use, study, change and share OpenOHL, and every modified version — also one offered as a network service — must stay open under the same licence. The **plugin interface** (`crates/ohl-plugins/wit/`) and the plugins and their SDK under `plugins/` are under the [Mozilla Public License 2.0](LICENSE-MPL-2.0), so plugins for your own codes and data may keep any licence, closed ones included.

The packages hold libraries, fonts and scripts of others: `THIRD-PARTY-NOTICES.txt` beside the programs names each with its licence (**Help › About**; from the sources, `tools/third_party.py` writes it). `deny.toml` lists the licences a library may have.

The manual comes with [KaTeX](https://katex.org) 0.16.9 (`docs/formulas/katex`, in the shipped manual `book/formulas/katex`), which sets its formulas, under the [MIT License](docs/formulas/katex/LICENSE.txt).

OpenOHL is an independent project. It is not affiliated with, endorsed by, or derived from any commercial software. All product names are trademarks of their respective owners. A qualified engineer must always verify engineering results.
