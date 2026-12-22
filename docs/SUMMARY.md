# Summary

[Introduction](introduction.md)

# Getting started

- [Installing](user-guide/installing.md)
- [Getting started](user-guide/getting-started.md)

# Tutorial, part 1: your first line

- [Start from scratch — your first line](tutorial/index.md)
  - [0. Before you start](tutorial/00-before-you-start.md)
  - [1. A new project and its ground](tutorial/01-new-project.md)
  - [2. The route and the alignment](tutorial/02-route-and-alignment.md)
  - [3. The structures](tutorial/03-structures.md)
  - [4. The set numbers](tutorial/04-strings.md)
  - [5. Stringing the wires](tutorial/05-stringing.md)

# Tutorial, part 2: going further

- [6. Jumpers](tutorial/06-jumpers.md)
- [7. Results in detail](tutorial/07-results.md)
- [8. Checks](tutorial/08-checks.md)
- [9. Loads for the structures](tutorial/09-ohl-structure.md)
- [10. Saving and versions](tutorial/10-saving.md)

# Tutorial, part 3: your own structure

- [Design a lattice pylon from nothing](tutorial/structure-lattice.md)
- [Design a pole from nothing](tutorial/structure-pole.md)

# Workflows

- [A line from survey to plan submission](user-guide/workflow-line.md)
- [A structure from geometry to joints](user-guide/workflow-structure.md)
- [Working on a network](user-guide/workflow-network.md)

# Reference: OHL-Design — the window and its tools

- [OHL-Design, the line application (ohl-design)](user-guide/desktop-app.md)
  - [Start page, new projects and the window's pages](user-guide/project-windows.md)
  - [The 3D, plan and profile views](user-guide/views.md)
  - [Working on chosen routes](user-guide/working-on.md)
  - [Cross-section](user-guide/cross-section.md)
  - [Lines on the ground beside the line](user-guide/lines-on-the-ground.md)
  - [Tables](user-guide/tables.md)
  - [Library editors](user-guide/library-editors.md)
  - [Colour tool](user-guide/colour-tool.md)
- [Tools](user-guide/tools.md)
  - [General](user-guide/tools-general.md)
  - [Alignments](user-guide/tools-alignments.md)
  - [Structures](user-guide/tools-structures.md)
    - [Structure picker](user-guide/structure-picker.md)
    - [Angles around structures](user-guide/angles-around-structures.md)
    - [New structure from a template](user-guide/new-structure-from-a-template.md)
  - [Wires](user-guide/tools-wires.md)
    - [Join two conductor paths](user-guide/join-conductor-paths.md)
  - [Measure](user-guide/tools-measure.md)
  - [Terrain](user-guide/tools-terrain.md)

# Reference: OHL-Design — the project (File, Versions)

- [Project files and point clouds (.ohl)](user-guide/project.md)
  - [Line files (.ohl.json)](user-guide/line-file.md)
- [Import and export](user-guide/import-export.md)
  - [OHL XML schema](schema/ohl-line.md)
  - [Join routes from another project](user-guide/join-routes.md)
- [Versions, branches and reviews](user-guide/versions.md)
  - [Project lines and stages](user-guide/project-lines.md)

# Reference: OHL-Design — the ground (Project › Terrain)

- [Terrain and ground clearance](user-guide/terrain.md)
  - [Terrain surfaces (TIN)](user-guide/terrain-surfaces.md)
  - [Backgrounds](user-guide/backgrounds.md)
  - [Height model](user-guide/terrain-height-model.md)
  - [LiDAR points in OHL-Design](user-guide/lidar-points.md)
  - [Coordinate systems](user-guide/coordinates.md)

# Reference: OHL-Design — wires and weather (Project › Sections, Project › Criteria)

- [Wire library files (.ohlw)](user-guide/wire-library.md)
  - [Sagging outputs](user-guide/sagging.md)
  - [Stringing charts and clipping offsets](user-guide/stringing-charts.md)
  - [Reports](user-guide/reports.md)
  - [Wire colours from a plugin](user-guide/wire-colours.md)
- [Weather cases (.ohlwc)](user-guide/weather.md)
  - [The Weather cases window](user-guide/weather-cases-window.md)
  - [Weather case groups, merging duplicates and the cases shown](user-guide/weather-case-groups.md)
- [Calculation options](user-guide/calculation-options.md)
  - [Structures in the wire solve (calculation level)](user-guide/calculation-level.md)
  - [Default values](user-guide/default-values.md)
  - [Creep-Stretch and the bimetallic conductor model](user-guide/creep-and-bimetallic.md)
  - [Parameters per route](user-guide/route-parameters.md)
- [Design codes](user-guide/design-codes.md)

# Reference: OHL-Design — structures and loads (Project › Structures)

- [Structure and insulator libraries (.ohls, .ohli)](user-guide/structure-library.md)
  - [The structure screen](user-guide/structure-screen.md)
  - [String builder](user-guide/string-builder.md)
  - [Towers shared by several routes](user-guide/shared-towers.md)
- [Staking table](user-guide/staking-table.md)
- [Optimum structure spotting](user-guide/spotting.md)
- [Load cases and structure loads (.ohllc)](user-guide/loads.md)
  - [The Load cases library](user-guide/load-case-library.md)
  - [How load cases reach a structure](user-guide/load-cases-to-structures.md)
  - [Load cases per group](user-guide/load-cases-per-group.md)
  - [The Structure loads window](user-guide/structure-loads-window.md)
- [Structure analysis (.ohlfe, .ohlp)](user-guide/structure-analysis.md)

# Reference: OHL-Design — checks (Checks)

- [Vertical clearances](user-guide/vertical-clearances.md)
- [Radial clearances](user-guide/radial-clearances.md)
- [Internal clearances](user-guide/internal-clearances.md)
- [Wire clearances](user-guide/wire-clearances.md)
- [Safety volumes](user-guide/safety-volumes.md)
- [Distance between conductors](user-guide/distance-between-conductors.md)
- [Wire tensions](user-guide/wire-tensions.md)
- [String checks](user-guide/string-checks.md)
- [Thermal rating (.ohlta)](user-guide/thermal.md)
  - [Thermal rating window](user-guide/thermal-rating.md)
- [Analyses: galloping, ice shedding, vegetation, as-built wires, fields](user-guide/analyses.md)
  - [Galloping ellipses](user-guide/galloping.md)
  - [Ice shedding](user-guide/ice-shedding.md)
  - [Vegetation and danger trees](user-guide/vegetation.md)
  - [As-built wires](user-guide/as-built-wires.md)
  - [Line parameters](user-guide/line-parameters.md)
  - [Magnetic field](user-guide/magnetic-field.md)
  - [Electric field](user-guide/electric-field.md)
  - [Buildings (fields)](user-guide/building-fields.md)
  - [Lightning shielding](user-guide/lightning-shielding.md)
- [Performed checks](user-guide/performed-checks.md)

# Reference: OHL-Design — plans and sheets (Plans & sheets)

- [Drawings and profile exports](user-guide/drawings.md)
  - [Profile sheets](user-guide/profile-sheets.md)
  - [Route plan](user-guide/route-plan.md)
  - [Situation plans](user-guide/situation-plans.md)
  - [Phase plan](user-guide/phase-plan.md)
  - [Sheet templates (.ohlsheet)](user-guide/sheet-templates.md)
- [Bill of materials and cost estimate (.ohlcost)](user-guide/bom-and-cost.md)

# Reference: OHL-Design — on a network (File)

- [Server mode (pre-alpha)](user-guide/server.md)
  - [Signing in to a network](user-guide/sign-in.md)
  - [Working sets on a network](user-guide/working-set.md)
  - [Offline working sets in OHL-Design](user-guide/offline-working-set.md)

# Reference: OHL-Structure

- [OHL-Structure, the structure application (ohl-structure)](user-guide/structure-app.md)
  - [Geometry](user-guide/structure-geometry.md)
  - [Body](user-guide/structure-body.md)
  - [Design](user-guide/structure-design.md)
  - [Choose the members](user-guide/member-sizing.md)
  - [Create the members from the outline](user-guide/outline-members.md)
  - [Joint details](user-guide/structure-joints.md)
  - [Lay out joints](user-guide/joint-layout.md)
  - [Detailing practice](user-guide/detailing-practice.md)
  - [Review the joints left](user-guide/joint-review.md)
  - [Bolt grade](user-guide/bolt-grade.md)
  - [Loads](user-guide/structure-loads.md)
  - [Results](user-guide/structure-results.md)
  - [OHL-Structure tools](user-guide/structure-tools.md)
- [Cross-section library (.ohlsec)](user-guide/section-library.md)
- [Structure load cases (.ohlslc)](user-guide/structure-load-cases.md)
- [Load cases by a design code](user-guide/structure-made-cases.md)

# Reference: OHL-Foundations

- [Foundations (ohl-foundation, .ohlgr, .ohlfo)](user-guide/foundations.md)

# Reference: OHL-Server

- [OHL-Server, the admin app](user-guide/ohl-server.md)
- [Deploying a network's server](user-guide/server-deployment.md)
- [A network on the command line](user-guide/network-commands.md)

# Theory manual

- [Conventions and units](theory/conventions.md)
- [Sag-tension](theory/sagtension.md)
- [Wind on the line: direction and load](theory/wind.md)
- [Finite-element wire systems](theory/wirefe.md)
- [Structure flexibility in the line solve](theory/structure-flexibility.md)
- [Jumpers](theory/jumpers.md)
- [Objects on the wires](theory/line-objects.md)
- [Post insulators](theory/post-insulators.md)
- [String checks](theory/string-checks.md)
- [Thermal rating](theory/thermal.md)
- [Line parameters](theory/line-parameters.md)
- [Magnetic field](theory/magnetic-field.md)
- [Electric field](theory/electric-field.md)
- [Conductor surface gradient](theory/surface-gradient.md)
- [Lightning shielding](theory/lightning-shielding.md)
- [Optimum structure spotting](theory/spotting.md)
- [Structure geometry: strings, generators, extensions, poles](theory/structure-geometry.md)
- [Structure analysis: frames, trusses, guys and poles](theory/structures-fe.md)
- [Member capacities by ASCE 10-97](theory/asce10.md)
- [Member capacities by SIA 263:2013](theory/sia263.md)
- [Gusset plates and their welds](theory/joint-plates.md)
- [Lap joints, splices and continuous members](theory/joint-laps-splices.md)
- [Joint bolt groups and the leg's bearing](theory/joint-groups.md)
- [The automatic joint layout](theory/joint-layout.md)
- [Estimated eccentricities](theory/estimated-eccentricities.md)
- [The member sizer](theory/member-sizing.md)
- [Members created from an outline](theory/outline-members.md)
- [Weight and quantities of a lattice tower](theory/structure-weight.md)
- [Wood poles by SIA 265:2012](theory/sia265.md)
- [Steel pole shafts by ASCE/SEI 48-19](theory/asce48.md)
- [Wind on lattice structures: faces, solidity, shielding](theory/structure-wind.md)
- [Structure loads from load cases](theory/structure-loads.md)
- [Galloping ellipses and blowout](theory/galloping.md)
- [Ice shedding: the conductor jump](theory/ice-shedding.md)
- [LiDAR analyses](theory/lidar-analysis.md)
- [Measurements](theory/measurements.md)
- [Terrain, point clouds, coordinates and backgrounds](theory/terrain.md)
- [Safety volumes](theory/safety-volumes.md)
- [Plan and profile drawings](theory/drawings.md)
- [Vertical and radial clearances](theory/clearances.md)
- [Internal clearances](theory/internal-clearances.md)
- [Distance between conductors](theory/distance-between-conductors.md)
- [Wire tensions](theory/wire-tensions.md)
- [Checks on a working set: what is pulled in](theory/scoped-checks.md)
- [Parameters per route](theory/route-parameters.md)
- [Foundations: poles in the ground, blocks, separate footings](theory/foundations.md)

# Validation

- [Validation report](validation/report.md)
- [Textbook and published cases](validation/textbook.md)

# Glossary

- [Glossary](user-guide/glossary.md)
- [Windows by title](user-guide/windows-by-title.md)

# Design

- [Design goals and core requirements](DESIGN_GOALS.md)
- [Architecture](ARCHITECTURE.md)
- [Roadmap](roadmap.md)
- [Architecture decision records](adr/README.md)
  - [ADR-0001: License](adr/0001-license.md)
  - [ADR-0002: Tech stack](adr/0002-tech-stack.md)
  - [ADR-0003: Plugin mechanism](adr/0003-plugin-mechanism.md)
  - [ADR-0004: Project file format](adr/0004-project-file-format.md)
  - [ADR-0005: Collaboration / session model](adr/0005-collaboration-session-model.md)
  - [ADR-0006: Rendering, LOD & streaming](adr/0006-rendering-lod-streaming.md)
  - [ADR-0007: Point clouds stored in the project file](adr/0007-point-clouds-in-the-project.md)
  - [ADR-0008: Spatial chunk index](adr/0008-spatial-chunk-index.md)
  - [ADR-0009: GUI toolkit — egui with wgpu](adr/0009-gui-toolkit.md)
  - [ADR-0010: Version control, edit rights and reviews](adr/0010-version-control.md)
  - [ADR-0011: Licence — AGPL-3.0-or-later, plugin interface MPL-2.0](adr/0011-license-agpl.md)
  - [ADR-0012: Plugin interface versions and compatibility](adr/0012-plugin-interface-versions.md)
  - [ADR-0013: Country server](adr/0013-country-server.md)
  - [ADR template](adr/0000-template.md)

# Development

- [Decision log](development/decisions.md)
- [Staying on the safe side](development/safe-side.md)
- [Validation cases](development/validation.md)
- [Writing plugins](development/plugins.md)
- [Data model map](development/data-model.md)
  - [Data model review (2026-10)](development/data-model-review.md)
- [Distance between conductors: the core's part](development/phase-distance-check.md)
- [Interphase spacers (proposal)](development/interphase-spacers.md)
- [Points on the wires and their objects (proposal)](development/line-points-and-objects.md)
- [Performance and time budgets](development/performance.md)
- [The country server's database: running it and its tests](development/postgresql.md)
- [Security review of the network server (phase 13)](development/server-security-review.md)
- [Making a release](development/releases.md)
- [Desktop app conventions](development/ui.md)
  - [OHL-Design UI review (2026-10-27)](development/ui-review-2026-10-27.md)
- [Measuring tools and annotations (proposal)](development/measuring-tools-spec.md)
- [Check pages: design guidelines](development/check-pages.md)
- [Tool pages: design guidelines](development/tool-pages.md)
- [Help pages: what every window's page must say](development/help-pages.md)
  - [Help review (2026-12-06)](development/help-review-2026-12-06.md)
- [Structure detail levels in checks](development/structure-detail.md)
- [Building structures, levels 1 to 3](development/structure-building.md)
- [Structure application crates](development/structure-app.md)
- [Foundations application crates](development/foundations-app.md)
- [Structure load cases: line forces and the structure's own loads (spec)](development/structure-load-cases-spec.md)
- [A shared UI crate (plan)](development/ui-shared.md)
- [Structure exports: IFC, SAF, CSV](development/structure-exports.md)
- [Joint details of towers (roadmap, proposal)](development/joint-details.md)
- [Built-up members (plan)](development/built-up-members.md)
