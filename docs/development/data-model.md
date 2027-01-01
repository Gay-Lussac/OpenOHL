# Data model map

A map of the data OpenOHL keeps: the line model, the libraries it refers
to, the files they live in, how objects point at each other, and what a
plugin sees. It is written for plugin builders and contributors; the user
guide pages linked below give the full field lists of each file.

> **Keeping this map up to date.** Any change to a model struct
> (`ohl-line`, `ohl-structures`, the library crates), a file format
> (line file, OHL XML, library files, the project file's tables) or the
> plugin interface (`crates/ohl-plugins/wit/*.wit`, the export model, the
> Python `ohl` module) updates this page **in the same commit**. If a
> field is added, renamed or removed, or a reference changes from an id to
> a label, the diagram and the tables below change with it.

Known weak points and proposed changes: [Data model review](data-model-review.md).

All examples on this page are invented (structures `T1`, `T2`, sections
`S1`, a system `sys-A`, …).

## Overview

```text
                                  LINE  (.ohl.json / OHL XML / project rows)
 ┌──────────────────────────────────────────────────────────────────────────────────┐
 │ meta: name, crs, display, systems[], creep_stretch, bimetallic, solver,          │
 │       defaults, circuit_starts[], structure_loads, structure_groups[], electrical│
 │                                                                                  │
 │  Route {id, name} ◄──route── Alignment ──points[] (ids)──► AlignmentPoint {id}   │
 │     ▲                     (one route)      (a point: 0..n alignments) structure?┐ │
 │     └────────── routes[] (given) ── Structure ◄─────────────────────────────────┘ │
 │                                        │  id, position, orientation_deg          │
 │                                        │  type ─────────────────────────────┐    │
 │                                        ├─ points[]  StructurePoint (label)  │    │
 │                                        ├─ wires[]   WirePoint (label, set?) │    │
 │                                        └─ strings[] InsulatorString         │    │
 │                                              top ─► point/wire label        │    │
 │                                              wire ─► wire label             │    │
 │                                              insulator ──────────────────┐  │    │
 │                                                                          │  │    │
 │  Section ──points[] : SectionPoint {structure, set}──► WirePoint.set     │  │    │
 │   │  cable ───────────────────────────────────────────────────────┐      │  │    │
 │   │  system ─► System.id,  phase_label ─► SystemPhase.label       │      │  │    │
 │   └─ stringing, span_points[] {label, span (index), at, object?}  │      │  │    │
 │        spreads[] {from, to ─► span point labels}, calculation     │      │  │    │
 │                                                                   │      │  │    │
 │  Spacer ── a / b : {section, point} ─► SpanPoint.label            │      │  │    │
 │   └─ insulator ──────────────────────────────────────────────────┼──────┤  │    │
 │                                                                   │      │  │    │
 │  Jumper ── from / to : JumperEnd — SectionPoint ─► WirePoint.set  │      │  │    │
 │   │      or {tap: {span: {section, point}}} ─► SpanPoint          │      │  │    │
 │   │      or {tap: {jumper: {jumper, point}}} ─► JumperPoint       │      │  │    │
 │   │  cable ───────────────────────────────────────────────────────┤      │  │    │
 │   ├─ points[] JumperPoint {label, at, object?}                    │      │  │    │
 │   │     object.hold (a support): strings {structure?, wire ─► WirePoint.label} │
 │   │                              or string {point, length, weight}       │  │    │
 └───────────────────────────────────────────────────────────────────┼──────┼──┼────┘
                                                                     ▼      ▼  ▼
                         LIBRARIES (TOML, units in the values)   .ohlw   .ohli .ohls
   .ohlload point and spread load types ◄── LineObject.type, SpreadObject.type   │
   .ohlwc weather cases ◄── creep_stretch names, LoadCase.weather          ▲     │
   .ohllc load cases                                                       └─────┘
                                                        TypeString.insulator ─► .ohli id
   .ohls StructureType: point[], wire[], string[], extension[], node[], member[],
                        section[], material[], load[], load_case[], capacity, wind,
                        model ─► .ohlfe, pole ─► .ohlp (or [pole] in the file),
                        extension[].node[]/member[]/leg[] (pieces below the feet),
                        leg_extension[] (lengths any leg may take; a placed
                        structure's legs{} name them, version 40)
                        template (built from ─► .ohlpt)
                        node[].reviewed (a reviewer's tick: the stamp of the
                        joint's layout when ticked; read by OHL-Structure only)
   .ohlslc structure load cases (load_case[]; structure application) ─► labels of
                        .ohls points, sets, member ids; line_case ─► LoadCase.name
   .ohlpt PylonTemplate: parameter[], attachment[] (slot, across, up),
                        earth[], strings ─► builds a level-1 .ohls
   .ohlsec SectionLibrary: material[], section[] (shape, dimensions,
                        material ─► material id) ◄── member section
                        (.ohls / .ohlfe; the library first, then [[section]]),
                        wind (drag per shape name, face drag, shielding)
```

Arrows point from the referring field to what it names. Everything inside
the box belongs to one line; the libraries are shared and referred to by
**id** (or, for weather cases, by **name**).

## Conventions

### Units

- **Line model** (`.ohl.json`, OHL XML, project rows): plain numbers in
  SI — metres, newtons, N·m², m², °C for temperatures. A field name says
  when it is not: `_deg` degrees, `_kv` kilovolts, `_hz` hertz. Colours
  are `#rrggbb`.
- **Library files** (TOML): values carry their unit as text
  (`"12.5 m"`, `"1.4 kN"`, `"400 mm²"`, `"20 °C"`), converted to SI on
  reading (`ohl_core::units`; a plain `f64` field reads so through
  `units::si::de`); a plain number is SI. A mass per length is read in
  `kg/m`, `kg/km` (2026-12-16) or `lbm/ft`; a unit added so raises no file
  version: an older program refuses the value as an unknown unit. A bare number is otherwise a
  factor or a count. Exceptions, where the key or the file says the unit:
  angles in degrees (`tilt`, `_deg`: a plain number is degrees, text may
  give `"0.17 rad"`, `units::si::de_degrees`), `_kv` keys, prices (in the
  cost file's currency).
- Inside the program every quantity is SI ([Conventions and
  units](../theory/conventions.md)).

### File headers

Every OpenOHL file may start with `format` (its id, e.g. `ohl-wire`) and
`version`; both optional. A file of another format is refused; any
version up to the program's is read (older ones converted), a newer one
refused ("written by a newer OpenOHL") — one check for all,
`ohl_core::files::check_header` (the line file and OHL XML, check
reports and colour palettes too; plugins' own files, as `.ohlpd`, the
same way). A key a format does not know is refused, naming it (a typo is
said, not left out); `crates/ohl-cli/tests/format_typos.rs` checks every
library format (the structure application's in
`apps/structure/ohl-structure-tests/tests/format_typos.rs`). Objects on points are read through `LineObjectFile` /
`ObjectTypeFile` for that (a flattened shape would let keys through), a
size of another shape or a missing size said too.

Typed and read numbers are finite (2026-10-26):
`ohl_core::units::parse_finite` refuses `nan`, `inf` and numbers that
overflow (`1e400`); a quantity with a unit (`"1e400 m"`) is refused as an
invalid number; the structure edits (`ohl-structure-edit`: item fields,
`[analysis]`, the file's own lengths) refuse them instead of writing TOML
`nan`/`inf` or 0 m; LandXML points that are not finite are refused.

Files, extensions and format ids carry the `ohl` names only
(`ohl_core::files`: `check_header`, `has_extension`,
`files_with_extension`, `is_project_file`, `line_file_stem`). The names
of before 2026-10-18 (the `ols` extensions `.ols`, `.ols.json`, `.olsw`,
`.olss`…, the format ids `ols-wire`, `ols-structure`…, OLS XML's
`ols-line`, plugin manifests `ols-plugin.toml`, `OLS_…` environment
variables) are no longer read: removed 2026-10-26 before the first
release (roadmap U12). Plugins of the `ols:plugin` interface (sdk 0.2)
are refused. The plugin interface's versions and what keeps them
(2026-11-07): the manifest's `sdk = "0.3"` is the version; the WIT
package keeps the name `ohl:plugin@0.1.0` until a breaking change; the
released interface is frozen in `crates/ohl-plugins/wit-frozen/0.3/` and
compared on every check ([ADR-0012](../adr/0012-plugin-interface-versions.md);
nothing a plugin sees changed with it). Kept on purpose, being on-disk or protocol names rather
than readers of old files: the project table `ols_meta`, the ALPN
`ols/2`, the data folders `OLS CAD` / `OLS Structure` and the window
storage keys `ols-structure-…` (and the web client's `ols.…` browser
storage keys; since 2026-11-21 also `ohl.signin.pending` in the tab's
session storage: the one-time values of an organisation sign-in under
way — verifier, state, nonce, the token endpoint, the user name, never a
token — removed when the provider sends the tab back).

New optional fields raise the format version (review rule 2.12: an older
program then says "newer version", not "unknown field"). The string
limits (`max_load`, the swing limits — optional, **not checked** by
OpenOHL, for plugins and reports) did so: line file **6** (OHL XML follows
it), `.ohls` **4**, `.ohli` **2**. The `.ohls` and `.ohli` writers write
the newer version only when a limit is given (an older program still
reads the rest); the line file is always written at the current version. The glossary
(2026-10-21) made `.ohli` **3**: two strings to one clamp are written
`kind = "suspension"` with `legs = 2` (only such an assembly is written
at 3; `kind = "v_string"` of the versions before is read the same); the
structure templates' format id became `ohl-structure-template`
(`ohl-pylon-template` read), their folders `structure-templates`,
`Structure templates`, `StructureTemplates/` (the names before read);
the sag-tension job's `[fe.two_strings]` reads `[fe.v_string]` too; the
command-line `--wire-type` reads `--cable`. File keys are otherwise
unchanged: the [glossary](../user-guide/glossary.md) gives each term's key.
A new value counts as a new field: the member kind `tension` (a truss in
tension only) made `.ohls` **5** and `.ohlfe` **2**; the structure
application raises a file to 5 when it makes a member `tension`
(`ohl_structure_edit::set_member_kind`), and only then. The body
generators' options (`[[generator]]`: a panel's `width`, `redundants`,
`plan`, a body's `plan_auto`, a crossarm's `one_arm`) made `.ohls`
**6**, though the core keeps those tables unread: an older structure
application would refuse them as unknown fields. The structure
application raises a file to 6 when it writes a generator using one
(`ohl_structure_edit::body::set_generator`, `Generator::uses_options`,
`body::OPTIONS_VERSION`), and only then; a file without a `version`
stays without, and a version is never lowered. Version 6 is one
unreleased raise: it also covers anything else added to `.ohls` before
the next release (another new field then needs no 7): a joint's `kind`
and an attachment point's `offset` (2026-10-21; `ohl_structure_edit::
links`, `LINKS_VERSION`, writes 6 only when it writes one) are such
fields, and so is a member's
`bending` (a `tension` member that also bends: a tower program's
tension-only beam) and `check = false` (a modelling member, not checked)
are such fields, and made `.ohlfe` **3**; nothing in OpenOHL writes them
but importers. The project's
**height datum** (2026-10-21; `ohl_line::HeightDatum`, `Line::height_datum`)
made the line file **7** (written at 7 since; the key only when one is
given; files of 6 and before read without one), OHL XML follows it (root
attributes `height_datum`, `height_datum_epsg`), and the project file's
`session_schema` **5** (and **7** since 2026-12-10: the systems, circuits,
structure groups and circuit starts as objects, [below](#project-file-tables-cratesohl-session);
the line file unchanged) (the `meta` row `line` may hold it: an older
program refuses the project instead of dropping the datum when it writes
that row; opening a project of schema 4 or before converts nothing, it
has none, and marks it 5). The attachment points' links (2026-10-21:
`StructurePoint` `joint`, `offset`, `unlinked`) are covered by the same
unreleased raise — line file 7 (OHL XML: `<point>` attributes `joint`,
`offset_x`, `offset_y`, `offset_z`, `unlinked`), project schema 5 (the
structure rows carry the keys); `.ohlfe` stays 3 (a separate model's
nodes still name their points by `attachment`); the line-values JSON and
the export model JSON are unchanged (the points keep their labels).
Nothing written before changes when read: links are worked out in
memory and written with the object when it is next saved. The export
model's member `kind` (CSV, IFC `TENSION_MEMBER`, SAF "Tension only")
takes the value `tension` too; `ohl_structure_link::ExportMember` carries
`bending` and `check` (`ExportMember::is_frame`): a tension-only member
that bends is exported as a frame (IFC4 `RIGID_JOINED_MEMBER`, SAF
Standard) with the tension-only behaviour as information (IFC
`OHL_Member` `Kind`, `Bending`; SAF `Layer`), a member not checked is
flagged (`OHL_Member` `Check` false, SAF `Layer`), and `members.csv` has
the columns `bending` and `check` (1/0) after `kind`
([structure exports](structure-exports.md)).
The export model JSON stays version 1 (keys only added: `strings` per
case) and the plugin WIT is unchanged (no record passes strings).
The structures' own wind in a load case (`[case.structure]`) made
`.ohllc` **2** (written at 2 only when a case gives a value there:
`ohl_loads::LoadCases::written_version`, the design-code plugins'
`ohl-code-common`, OHL-Design's library page on save); the line
quantities `structure_wind` and `structure_wind_factored` of the
structure recipes made `.ohlslc` **2** (`StructureLoadCases::new` writes
2 only when a load takes one) and `.ohls` **6** (OHL-Structure raises a
file to 6 after any edit leaving such a load,
`ohl_structure_edit::raise_for_line_pressures`); the line-values file
went to **4** (`structure_wind` in the values, always written). The two parts of a structure load case (`[[load_case.line]]`,
`[load_case.structure]`, 2026-10-25) made `.ohlslc` **3** and `.ohls`
**7** (each written only when a case has them). The shares of the
back and ahead spans' pull (decided 2026-11-10: `back`, `ahead` of
`[[load_case.line]]`, and the line quantities `pull_back_transverse`,
`pull_back_longitudinal`, `pull_ahead_transverse`,
`pull_ahead_longitudinal`) made `.ohlslc` **4** and `.ohls` **10** (each
written only when a case uses them: `ohl_structure_loads::written_version`,
`ohl_structure_edit::raise_for_line_pressures` → `SPAN_SHARES_VERSION`)
and the line-values file **6** (the four pulls among the values, always
written; **7**, 2026-11-11: each set's part of them at a point holding
several sets, written only when the values hold such parts,
`PlacedValues::needed_version`); a structure taking no load case (`Structure.no_load_cases`)
made the line file **14** (written only by a line with one,
`Line::to_json`; OHL XML `no_load_cases="true"` on `<structure>`); the
structure groups (`Line.structure_groups`, 2026-11-15) made it **18**
(written only by a line with one; `BEFORE_GROUPS_VERSION` 17). Since
2026-11-15 the line-values file holds library cases only (its format and
version unchanged: no new field; `weather_case` sources in older files
only).
A structure type's string as a **post insulator** (2026-11-15: `post`,
`hinged`, `cantilever_load`, `exit_angle`, `exit_direction` on a
`[[string]]`) made `.ohls` **13** (`structures::POST_VERSION`; written at
13 only when a string gives one: OHL-Structure's `set_string`, OHL-Design's
structure editor `placed_editor::as_type`); a hinged post's hinge friction
(`hinge_friction_nm`, N·m, decided 2026-11-15) made `.ohls` **15**
(`structures::HINGE_FRICTION_VERSION`, written only when a string gives
one; `TypeString::uses_hinge_friction`, `PlacedString::hinge_friction_nm`)
and the line file **19** (`InsulatorString::hinge_friction_nm`; written
only by a line with one, `BEFORE_HINGE_FRICTION_VERSION` 18; OHL XML: the
`<string>` attribute `hinge_friction_nm`); the line file, OHL XML (types
are not in it) and the line-values file are unchanged — a typed post
reaches the line as a hand-made one (line file 17) and OHL-Structure as
its moments (line-values 8).
`[analysis] tension_compression` (2026-11-15: `"buckling"`, the default,
or `"none"`: tension-only members carry no compression) made `.ohls`
**14** (`structures::TENSION_COMPRESSION_VERSION`; written at 14 only when
set to none: OHL-Structure's `ohl_structure_edit::set_tension_compression`)
and `.ohlfe` **6** (`TENSION_COMPRESSION_MODEL_VERSION`); nothing else
changes. The optional checks `[analysis] redundant_force` (percent of the
compression in the member a redundant member braces) and `climbing_load`
(a vertical force at mid-length of every member, alone — flat members
only until 2026-11-25; both 2026-11-15, off when
not given) made `.ohls` **16** (`structures::REDUNDANT_FORCE_VERSION`,
`structures::CLIMBING_LOAD_VERSION`; written at 16 only when one is given:
OHL-Structure's `ohl_structure_edit::set_redundant_force`,
`set_climbing_load`) and `.ohlfe` **7** (`REDUNDANT_FORCE_MODEL_VERSION`,
`CLIMBING_LOAD_MODEL_VERSION`). An attachment point standing alone,
linked to no joint (`[[point]] unlinked = true` with its `point`; decided 2026-11-15) made `.ohls` **17** (`structures::UNLINKED_POINT_VERSION`,
`ohl_structure_edit::links::UNLINKED_VERSION`; written only when a point
says so: Add a point, Unlink — linking takes the key off); `.ohlfe`, the
line file and OHL XML are unchanged (a placed structure's point of such a
type resolves with no joint, as its type links it). A member cut at an attachment point saying what it was cut from (2026-12-25,
`cut_from` on each piece) made `.ohls` **42** (`structures::CUT_FROM_VERSION`,
`ohl_structure_edit::links::CUT_FROM_VERSION`; written only when a member is
cut, or its kept length taken from the bracing) and `.ohlfe` **8**; an older
program refuses the file by its version instead of taking the pieces' own
length. The placed
structure's own links made the line-values file **9** (below). The
calculation level each case was solved at (2026-11-16) made it
**10** (`levels`, one per case in the order of `cases`, 2 rigid, 3, or 4
since phase 6 (2026-11-16, the same version: *Line forces from a level 4
solve*);
`LINE_VALUES_FILE_VERSION_WITHOUT_LEVELS` 9; written only when a case is
not at 2 — older files and files without it: every case rigid;
`PlacedValues::level_of(case)`); OHL-Structure says it in the case's
description and, since 2026-11-16, in the status block (*Line forces from
a level 3 solve …* / *from a level 2 solve (structures rigid)*). The line
writes level-3 cases when the Structure loads window takes level 3 (its
switch, else the line's `solver.structures`). The placed structure's measured foot
movements (2026-11-16) made it **11** (`feet`: `PlacedFeet { source,
date, feet: [PlacedFoot { joint, translation, tilt_deg }] }`, as the
line's `foot_movements`; `LINE_VALUES_FILE_VERSION_WITHOUT_FEET` 10;
written only when the structure has some, `ohl_structure_link::placed_feet`,
also on a file without values): OHL-Structure lists them in the Loads
tab's status block and solves the placed structure on its moved feet
(`RunInput::feet`; per case with and without, each member's larger usage,
`ohl_structures_fe::feet::larger_usage`; a pole's tilted base with
`check_pole_leaning`, the larger usage of leaning and upright).

### Coordinates and angles

| Frame | Axes | Where it is used |
|---|---|---|
| Project (global) | x east, y north, z up, metres, in the line's `crs` | Every point in the line model: structure `position`, structure points, wire points, `members`, alignment points, jumper supports. |
| Structure local | origin at the structure's ground centre; **x to the right** of the line looking ahead, **y ahead**, z up (right-handed) | Structure types (`.ohls`), structure loads in the structure's axes, the editors. |

- `Structure.orientation_deg`: the direction of the local **x** axis
  (the right of the line), degrees **counter-clockwise from east**
  (mathematical sense). Ahead (local +y) is a quarter turn
  counter-clockwise from it.
- `ohl_structures::structures::to_global(position, rotation_deg, local)`
  rotates a local point counter-clockwise by `rotation_deg` and adds
  `position`; `to_local` is its inverse. A placed type's points are also
  raised by the extension's `dz`, the type's `foot` and the structure's
  `height_adjust`.
- `Display.ahead_deg` is **only a display convention**: the user interface
  shows plan directions around a structure (string directions, the
  compass) as angles turning **clockwise seen from above**, and
  `ahead_deg` is the angle that means ahead (default 0: ahead 0°, right
  90°; with 270: right 0°, ahead 270°). A displayed angle `a` points to
  the local direction `(sin φ, cos φ)` with `φ = a − ahead_deg`. No stored
  coordinate depends on it; a plugin reading or writing points ignores it.
- Stations and offsets are horizontal; offsets are positive to the right
  looking ahead. A route's line angle is positive turning right.
- The wind side ("from the right") is taken looking ahead along the
  nearest route segment ([Conventions](../theory/conventions.md)); a
  section's, along the nearest segment of the alignment its spans are
  measured on (decided 2026-12-06, roadmap O35: `solve::measured_on`;
  nothing stored changes). Stations shown and typed are the alignment's
  stationing (`Stationing::shown`, `::typed`); every station kept is the
  distance from its first point.

## The line (`ohl_line::Line`)

Source: `crates/ohl-line/src/lib.rs`. One line per `.ohl.json` file and
per project line in a project file. Full field reference: [Line
files](../user-guide/line-file.md).

| Field | Type | Unit | Meaning | References |
|---|---|---|---|---|
| `format` | string | — | `"ohl-line"` | — |
| `version` | u32 | — | file version (now 33, 2026-12-28: a fixed post's `deflection` (`InsulatorString.deflection`, below), `BEFORE_DEFLECTION_VERSION` 32, written only by a line with one; 32, 2026-12-26: a fixed post's `ice_diameter` (`InsulatorString.ice_diameter`, below), `BEFORE_ICE_DIAMETER_VERSION` 31, written only by a line with one; 31, 2026-12-23: a structure's `foundation` (below), `BEFORE_FOUNDATIONS_VERSION` 30, written only by a line with one; 30, 2026-12-23: the reference state's fingerprint has `stretch` (`reference`, below), `BEFORE_STRETCH_VERSION` 29, written only by a line with such a state; 29, 2026-12-13: a structure's `legs` (`BEFORE_LEGS_VERSION` 28); 28, 2026-12-10 (O17, the one country-wide model's C3): a route's own `parameters` (`Route.parameters`, below), `BEFORE_ROUTE_PARAMETERS_VERSION` 27, written only by a line with a route carrying them — an older program refuses the unknown field, so it never solves such a route's sections under the line's criteria; 27, 2026-12-08: a string's `ratings` (what its ratings are: `failing_load` / `design_value`), `BEFORE_RATINGS_VERSION` 26, written only by a line with one; 26, 2026-12-06: the sections' display settings `display_cases` (by name) and `display_temperature_c`, `BEFORE_DISPLAY_VERSION` 25, written only by a line with one — an older program refuses the unknown fields; 25, 2026-12-06 (O35): an alignment's `start_station` and `station_equations`, `BEFORE_STATIONING_VERSION` 24, written only by a line with one; each feature its own version, `Line::to_json` writing the lowest its contents need (24 with neither, 25 with stations only, 26 with display settings); 24, 2026-11-29: the reference state with each section in its own case `reference.each_section`, written only by a line with it; 23, 2026-11-16: a structure's measured `foot_movements`, `BEFORE_FEET_VERSION` 22, written only by a line with some; 22, 2026-11-16: the reference state of the structures `reference`, `BEFORE_REFERENCE_VERSION` 21, written only by a line that has one; 21, 2026-11-16: the structures in the wire solve `solver.structures`, `BEFORE_STRUCTURES_VERSION` 20, written only when not rigid; 20, 2026-11-15: the oblique-wind options `solver.wind`, `BEFORE_WIND_OPTIONS_VERSION` 19, written only when not the defaults; 19: a hinged post's `hinge_friction_nm`; 18, 2026-11-15: the structure groups `structure_groups`, `BEFORE_GROUPS_VERSION` 17, written only by a line with one; 17, 2026-11-14: a post insulator — `post`, `cantilever_load`, `exit_angle_deg`, `exit_direction_deg` on a string, `BEFORE_POST_VERSION` 16; 16: an object's `clamp_for` / `per_subconductor`; 15, 14, 13: see their fields; 12, 2026-10-31: a torus among a string's own `shapes` (`ShapeKind::Torus`, `tube`), written only when one is (`BEFORE_TORUS_VERSION` 11) — 11, 2026-10-27: the electrical settings `electrical`, written only when not the defaults (`BEFORE_ELECTRICAL_VERSION` 10) — 10, 2026-10-25: the simplified in-the-blocks option `solver.blocks = "equal_h"` and a jumper's `tension` (a riser) — 9, 2026-10-25: a section's `wind_factors` and `structure_loads.broken_cases` — 8: a string's own `shapes` — each written only when used, `Line::to_json` writing the oldest version that holds the line (7, 8, 9 or 10; `BEFORE_SHEAVES_VERSION` 9); 7: the optional `height_datum`, `circuits` — 6: a string's optional limits `max_load`, `max_swing_deg`, `max_swing_across_deg`, `max_swing_along_deg`, not checked — 5: jumper ends as `JumperEnd`, places with one key, jumper supports as points, a section's `circuit_name`; versions 1–6 are read and upgraded — version 4 files' `from_tap` / `to_tap`, `support` / `supports`, places with several keys, and `loads` / `spread_loads` of before points and objects) | — |
| `name` | string | — | line name | — |
| `crs` | string | — | coordinate reference system, e.g. an EPSG code (informative) | — |
| `height_datum` | `HeightDatum?` | — | version 7: the heights' vertical datum, `{name, epsg}` — its name (`"LN02"`), the EPSG code of its vertical system (`5728`), either or both (an empty one refused; informative, nothing converted; `HeightDatum::parse` reads them as typed, `label()` → `LN02 (EPSG:5728)`); left out when none. Set in Terrain › Coordinate system › Define… with the CRS (one line-settings edit) or `put` `meta` `line`; the sheets' `{height_datum}` takes `Line::height_datum_label()` (`SheetInfo::height_datum`) first, then the CRS's vertical part (`ohl_drawing::height_datum_of`), then the template's `[if_empty]` | — |
| `routes` | `[Route]` | — | routes: paths of the line, made of alignments | — |
| `alignments` | `[Alignment]` | — | alignments, in order; each on one route, through point ids | route ids, point ids |
| `alignment_points` | `[AlignmentPoint]` | — | alignment points (PIs), each on any number of alignments | structure ids |
| `structures` | `[Structure]` | — | lattice towers and poles | — |
| `sections` | `[Section]` | — | wire sections | structures + sets |
| `jumpers` | `[Jumper]` | — | jumpers between wire points | structures + sets |
| `spacers` | `[Spacer]` | m, N | interphase spacers: an insulator between span points of two sections of one span (`a`, `b`: section id + span point label, each point holding a clamp object — required; files before give bare ends a clamp of no weight, `Line::clamp_spacer_ends`; insulator label or weight, wind area, stiffness; `length` (none: the still-air distance at stringing); `compression` limit, N, from the project defaults when made; both sections by finite elements, ruling span refused); solved by `solve::solve_spacer_group` (the sections joined, in turn, Aitken's relaxation), reported on the section at `a` (`SectionShape::spacers`: ends, axial force, slack, over its limit) | sections + span point labels |
| `defaults` | `Defaults` | N | the project's default values (Criteria › Default values; `ohl_line::DEFAULT_FIELDS`; the program's in `Defaults::PROGRAM`, the one place they are given — `ohl_thermal` and `ohl_clearance` take theirs from it): what new objects start with and what the calculations take where nothing else gives a value — `spacer_compression` (10 000 N), `jumper_exit_angle_deg` (30°), `jumper_stiffness_factor` (0.2), `jumper_clamp_length` (0.1 m, new clamps), `insulator_stiffness` (EA 5·10⁷ N), `air_density_factor` (Q 0.613), `thermal_emissivity` / `_absorptivity` (0.8), `thermal_roughness` (0.1), `thermal_albedo` (0.1), `thermal_time_step` (10 s), `clearance_wind_step` (50 Pa), `clearance_vertical_band` (0.5 m), `clearance_search_margin` (5 m), `clearance_zone_width` / `_depth` (1 m / 0.2 m, new windows); exported / imported as `.ohldef` (`ohl-defaults`, TOML, sections `[spacer]`, `[jumper]`, `[insulator]`, `[weather]`, `[thermal]`, `[clearance]`, values in their units); OHL XML `<defaults section_key=…>` (only those not the program's). Display settings stay per user | — |
| `systems` | `[System]` | — | electrical systems | — |
| `circuits` | `[Circuit]` | — | version 7 (2026-10-21): the circuits, named groups of conductor paths ([below](#electrical-systems-and-circuits-electricalrs)); left out when none; project `meta` row `circuits`; OHL XML `<circuit id name system description>` | system ids |
| `display` | `Display` | — | phase colours, `ahead_deg` | phase labels |
| `creep_stretch` | `CreepStretch` | — | weather cases for creep / load stretch; `hot` (line file 15, 2026-11-11): the time at high temperature, `[HotStage { temperature °C, hours }]` (creep at elevated temperature, below: wire library version 3) | weather case **names** |
| `bimetallic` | `BimetallicModel` | Pa | outer-strand behaviour of bimetallic wire types above the transition temperature, for wire types that do not say. Derived, not stored (2026-11-11): the model each wire type is computed with (`ohl_cables::Cable::bimetallic_model` → `BimetallicUse`: `Unlimited`, `Limited(stress)`, `BirdCage`), the line's notes of it (`ohl_line::bimetallic_notes`) and, per solved case, the flags of the spans past the knee point in `SectionShape::flags` (`ohl_line::bimetallic::past_knee_flag`, from `Mechanics::outer_state`) | — |
| `solver` | `SolverOptions` | — | how the calculations are done (Criteria › Calculation options): `jumper_loads` — `estimate` (default: weight, ice and wind of the jumper on the clamps) or `pull` (the solved jumper's end forces, sections and jumpers solved in turn); `taps` — `loop` (default: a jumper's own force at its tap put on what it hangs on, solved in turn until the tap settles) or `once` (the estimate, one calculation); `loads_per` (2026-10-21, `LoadsPer`, written only when not the default) — `stretched` (default, exact: the finite elements carry the ice and wind per metre of the stretched wire, `CableElement::stretched_load`, a fixed point) or `unstretched` (per unit of unstressed length, the former treatment, as other programs: a Simplification, about T/EA ≈ 0.1 % less; in the solver `solve::Reference::loads_per`, set from the line in `solve_fe`, and the jumpers' `solve_jumper_in`; the closed forms unaffected); in the project's line settings and OHL XML `<solver taps loads_per>`; `ohl line --loads-per` overrides it; `blocks` (2026-10-25, `InTheBlocks`, line file version 10, written only when not the default) — `sheaves` (default: a section in the blocks shares its length over frictionless sheaves, the wire's tension equal on both sides of each suspension clamp; `ohl_sagtension::sheaves::share`, in the solver `solve::over_sheaves` and `settled_over_sheaves`, the stringing state `in_the_blocks_at_stringing` for `clip_lengths` and the curves' zero-strain lengths; `solve::Reference::blocks`, set from the line in `solve_fe`) or `equal_h` (simplified: one horizontal tension, the strings plumb along the line, the model before; the ruling-span method keeps it either way); the sagging table follows it (`SaggingTable::blocks`, `SaggingSpan::horizontal_tension`, `TensionSection::solve_over_sheaves`, `NonlinearSection::solve_over_sheaves`); OHL XML `<solver blocks>`; `ohl line --blocks` overrides it; `ohl sagtension`'s `[sagging] blocks` (default `sheaves`) and the validation calculation `sagtension.sagging`'s input `blocks`; the app's results keep it in `revision::Revision::loads_per` (the line's hash taken without it, so a change is named on its own) and saved check reports in `parameters.loads_per` (vegetation, safety volumes); `local_spans` (2026-11-03, `ohl_line::local::SpanRule`): `worst` (default, not written) or `mean` — how a span takes its two structures' local factors in `local::localized`; set in Project › Criteria › Calculation options (a radio), through the same session command as the others (`Session::solver_command`: a put of the `solver` settings row, one logged undoable command; an oplog row without it reads `worst`); `wind` (2026-11-15, `ohl_line::wind::WireWindOptions`, line file version 20, written only when not the defaults): `law` (`ohl_weather::ObliqueLaw`: `projected` default, `cross_flow`) and `friction` (`Friction` f64?, ≥ 0, finite: the coefficient c_t of the force along the wire, c_t·q·D·cos² θ; none: no force along it) — used only by cases with a wind at an angle (`ohl_line::wind::PlaceWind::of(case, ahead, options)`, `on_wire(qd, d)`; per section `WireWind` (in memory): the line's direction at each span's middle and each point's structure, built in `solve_fe` only when a case is oblique; `solve::oblique_span_load`, `wire_load_in_line_wind(…, options)`; the ruling span `ruling_span_oblique`); OHL XML `<solver wind_law wire_friction>`; Project › Criteria › Calculation options › Wind at an angle on the wires; `structures` (2026-11-16, plan of 2026-11-15 phase 5, `ohl_line::StructuresInSolve`, line file version 21, written only when not the default): `rigid` (default, calculation level 2), `linear` (level 3: each structure with a computable model a linear stiffness at its attachment points) or `full` (level 4 since phase 6, 2026-11-16: from level 3's solution each such structure solved in full in every pass; no format change) — `StructuresInSolve::level()` → `CalculationLevel::{Rigid, Linear, Full}` (`of_level` back; `FULL_NOT_BUILT` gone); `number()` 2/3/4, `describe()`; level 4's structures: `ohl_loads::LoadsSetup::full` (`full::FullSetup`, set up by `prepare_structure_loads_at(…, level, …)` and `prepare_check_level` at level 4; in memory only), handed to the loop as `ohl_line::solve::flexible::Structures::full` (`FullModels`, a `FullProvider` giving per case solve `FullAnswer`s; since 2026-11-17 `FullAnswer::expected()`, its last solve's time — a pass's structures started the longest first —, and each structure's `ohl_structures_fe::tangent::FullModel`, its fields read through methods, keeps a `solve::Memo` of what its solves have in common — a failed first try before its joints are held, the first-order factors within one solve —; in memory only, no result changes), the results' `FlexibleSolve::{level, level3, full_failed, structure_solves}` and `PassReport::{level, solved, relaxed}`, `ohl_loads::FlexibleLoads::{level (3 or 4), full_failed}`; `ohl_line::rigid_check_note(line)` the note of a check not taking it ("calculation level 2 (structures rigid): this check does not take the line's level yet …", none when rigid); taken by `ohl_loads::prepare_check_level` / `CheckLevel::{solve, refuses, notes}` → `LevelSolve { case, rigid, level: Option<Result<FlexibleSolve, String>> }`, `LevelTally` (the wire tensions and string checks: `ohl_clearance::tension::envelope`, `strings::envelope` keep per row the worse of rigid and level 3, `TensionRow::levels` / `StringRow::{levels, level}` the two values, `TensionRow::level()`), by the Structure loads window (`LoadsPage::level3: Option<bool>` — the stored setup's name kept: ticked = flexible, level 3, or 4 when the line's setting is full —, none: the line's; `level_for(line)` → `CalculationLevel`; `loads::Inputs::level`; `Stages::loop_at`, the level-4 loop's pass and structure for the bar) and by the loads sent to OHL-Structure (`ohl_structure_link::StructureCases::level3` = `(CalculationLevel, types, sections)`, `at_level(level, types, sections)`, `at_level_three` its level-3 form; `structure_case_loads` then `prepare_structure_loads_at` + `structure_loads_at`; `ohl_app::structure_app::LineInputs::of_with(model, local, level)`); OHL XML `<solver structures>`; the session's `solver_command` (one logged, undoable put of the `solver` row); the app's revision hash includes it (the line's JSON); `--structures-as rigid|linear|full` (`ModelArgs::structures_as`, and on `ohl line`, where `--calculation-level 2|3|4` is the same by number) overrides it for a run; Project › Criteria › Calculation options › Structures in the wire solve (`ohl_app::calc_level::ui`: the radio, the three offered, beside each choice the last run at its level on this computer — `calc_level::LevelRun { what, line, seconds, rigid_seconds, setup_seconds, effect, rigid }` kept in the application's storage under `calculation.level-runs`, a JSON map level → run — else an estimate) | — |
| `circuit_starts` | `[SectionPoint]` | — | conductor path ends that are starts (power flows in); each a point of a section, given once (validated) | structures + sets |
| `structure_loads` | `StructureLoads` | — | the settings of Line › Criteria › Loads for structures of before 2026-11-15 (decided 2026-11-15: the menu is gone, a placed structure gets its library cases only), **kept as read, no longer used**: `weather_cases` (the weather cases once sent unfactored, by name), `condition` (the wires' condition in them), `broken_cases` (version 9: the broken-wire cases once sent), `load_cases` (not used since 2026-10-25) — said once, `Line::unused_structure_loads_note` (shown in the Load cases per group window and in Checks › Structure loads); `type_load_cases` (2026-11-03 to 2026-11-15, `BTreeMap<type id, [case name]>`: a type's default load cases) — read into a group `type X` of rule type X and emptied (`Line::adopt_structure_groups`). Line file `{"structure_loads": {...}}` (left out when default); project `meta` row `structure_loads`; OHL XML `<structure_loads load_cases="all\|listed" condition>` with `<load_case name>`, `<weather_case name>`, `<broken_case name>`, `<type_cases type><case name/></type_cases>` (read) | load case and weather case **names** |
| `structure_groups` | `[StructureGroup]` | °, m | version 18 (decided 2026-11-15; `ohl_line::groups`): which load cases of the line's load case library each structure takes. A `StructureGroup`: `name` (unique, refused when empty or given twice: `Line::groups_problem`), `description`, `structures` (ids picked by hand; an id not in the line left out), `rules` (`GroupRules`, each optional, all given must hold, bounds inclusive with 1e-6: `types` [type ids], `angle_from_deg` / `angle_to_deg` (the size of the line angle, the largest over the alignments whose run it is on; none on no run: not taken), `alignment` (an alignment id) with `station_from` / `station_to` (m; no alignment: any it stands on), `dead_end` (bool: a section's first or last point is at it — read from the line), `elevation_from` / `elevation_to` (m, 2026-11-15, the same unreleased version 18: the structure's **ground elevation**, `Facts::ground` = its `position` z — a structure's origin is the centre at the ground — none when not finite: an unknown elevation **matches** an elevation rule, the safe side; `GroupRules::has_elevation`); `GroupRules::problem` refuses a from above its to (angle, station, ground elevation), a number not finite, an angle outside 0–180°), `load_cases` (names; empty: its structures take none from it); **a load case's own list** (the same unreleased raise, decided 2026-11-15: the Load cases form's *9 Applies to*): `load_case` set (one per case; `name` absent — `#[serde(default)]`, shown as `StructureGroup::label` = `wind (own list)` —, no `load_cases`; `rules` optional since 2026-11-15: its case **only where they hold** — every structure for which they hold takes it on top of its groups' cases (`CaseWhy::rule_here`, `CaseSets::ruled_into`), every other one does not (`CaseWhy::ruled_out_here`, `CaseSets::ruled_out_of`; in no group: `EveryBut`), picked or excluded by hand winning; no other case changes), its `structures` taking that case on top of their groups' cases, its `excluded` (ids) not taking it whatever their groups give; it does not count as a group for "in no group: every case"; `groups_problem` refuses an own list without a case, two for one case, one with cases, one whose rules cannot hold, an id both picked and excluded, and `excluded` on a group; the default load cases' own list: `ohl_loads::default_case_groups` (`0 °C + 60 N/m ice`, rule `elevation_from` 1000 m: `DEFAULT_HIGH_ICE_CASE`, `DEFAULT_HIGH_ICE_ELEVATION`), added by `ohl_loads::add_default_case_groups(line) -> (added, kept)` (a line with an own list for the case keeps it) — OHL-Design's new project with the default cases, and Add the default cases… in the Load cases library (`default_cases::groups_command`, one command); written by `Line::give_case(case, ids, take) -> Given {picked, unpicked, excluded: [(id, CaseWhy)], unexcluded}` (tick: exclusion taken away, picked when no group gives it or the own list's rules rule it out; untick: pick taken out, excluded when a group, being in no group or the own list's rules still give it; an own list left empty taken away; the groups never changed). A structure is in a group when picked or when its rules hold (`StructureGroup::holds(structure, &Facts)`; `Line::structure_facts` → `Facts {angle_deg, stations, dead_end, ground}`, the stations computed only when a rule needs them). Resolved once by `Line::case_sets() -> CaseSets` (`of(id) -> &CaseSet` — `Every` (in no group), `EveryBut(names)` (in no group, excluded from these in their own lists), `These(names)` (the union of its groups' and the cases whose own list picks it, in their order of first appearance, less its exclusions), `NoCase` (its groups tick none, or it is excluded from each of their cases); `takes(id, case)`, `takes_none(id)`, `groups_of(id)` (own lists left out), `picked_for(id)`, `excluded_from(id)`, `why(id, case) -> CaseWhy {takes, no_group, by: [GroupWhy {group, picked, rules}], picked_here, excluded_here, rule_here, ruled_out_here, groups}`, `takers(case)`, `members(k)` (an own list: its picks), `excluded(k)`, `own_list(case)`, `in_no_group()`, `without_load_cases()`, `has_groups()` (own lists too)); `Line::structure_facts_with_stations()` (the stations always computed, to show them); the one-structure helpers `Line::load_cases_for(structure) -> Vec<String>`, `takes_load_case`, `takes_no_load_case`, `structures_without_load_cases`, `has_load_case_sets` go through it. A line still holding the sets of before (`Structure.load_cases`, `no_load_cases`, `structure_loads.type_load_cases`) is resolved as if read into groups. **Read into groups** (`Line::adopt_structure_groups`, on `Line::from_json`, OHL XML, the project's rows when the line is made and once rewritten when an older project opens, ols_meta `structure_groups`): a group `type X` per type set (rule type X), a group per distinct own set (picking its structures, named after them: `T7`, `T7, T8`, `T7, T8 and 3 more`), a group `no load case` (picking the structures that took none, ticking none); each description says where it came from; a group equal to one there (picked, rules, cases) not added twice; names made unique (`Line::free_group_name`). Line file `{"structure_groups": [{"name", "description", "structures", "rules": {...}, "load_cases"}, {"load_case", "structures", "excluded"}]}` (left out when none); project `meta` row `structure_groups` (`Session::structure_groups_command`: one put, one undo; it also empties the stored structures' and types' old sets in the same command; a structure renamed follows in the groups picking it and the own lists picking or excluding it, `rename_references`; a load case renamed in the library renames its own list in the same command, `load_case_sets::rename_command`); OHL XML `<structure_group name description><structure id/><rules angle_from_deg angle_to_deg alignment station_from station_to dead_end elevation_from elevation_to><type id/></rules><case name/></structure_group>`, an own list `<structure_group load_case description><structure id/><excluded id/><rules …/></structure_group>` | structure ids, type ids, alignment ids, load case **names** |
| `electrical` | `ElectricalSettings` | — | the line's electrical settings for the line parameters (version 11, 2026-10-27, roadmap O18; Checks › Electrical › Line parameters): `soil_resistivity_ohm_m` (Ω·m, homogeneous earth; none: `DEFAULT_SOIL_RESISTIVITY_OHM_M` 100 Ω·m **assumed**, the IEEE distribution test feeders' value, said in every result), `earth_return` (`carson_series` default, `complex_depth`, `carson_first_terms`), `mean_height` (`solved` default: the solved wire's average over the span; `two_thirds_sag`: attachment height minus 2/3 of the sag), `earthing_resistance_ohm` (Ω, 2026-10-29: the structures' earthing where they give none; none: `DEFAULT_EARTHING_RESISTANCE_OHM` 10 Ω **assumed**, said). Line file `{"electrical": {...}}` (left out when default); project `meta` row `electrical`; OHL XML `<electrical soil_resistivity_ohm_m earthing_resistance_ohm earth_return mean_height/>` | — |
| `reference` | `StructureReference?` | m, N | version 22 (2026-11-16, plan of 2026-11-15 phase 5b, `ohl_line::reference`; written only when set, none: as before bit for bit): the line's **reference case of the structures** and the state solved in it. `case` (a weather case's name) and `state` (`ReferenceState?`, none: not solved yet): `case` (the case it was solved in; another case set since: out of date), `level` (3, or 4 when the line's setting is full structures — `ohl_loads::reference::reference_level(line)` the one place it is chosen, 2026-11-16; a state of the other level out of date), `fingerprint` (`ReferenceFingerprint { line, wires, structures, case, feet }`, each 32 hex digits of a stable FNV-1a 128 hash, `StableHash`: `line_fingerprint(line)` — the line's geometry, structures as resolved, sections, jumpers, spacers, creep, bimetallic and solver settings (the calculation level chosen left out), not its name, display, systems, circuits, structure groups nor the reference itself; `wires` — the library entries of its cables; `structures` — each placed type, its model file's bytes, its pole, and the cross-section library; `case` — the case's weather as solved, as OHL-Design shows it (`ohl_loads::reference::as_shown`: a case without its own direction from the right, 2026-11-16 — the command line the same); `feet` — the structures' foot movements, `feet_fingerprint`, empty without (`#[serde(default, skip_serializing_if)]`: a state solved before reads the same); `stretch` (line file version 30, 2026-12-23) — the weather of `condition_cases`, each as shown, only where a wire is solved or strung after creep or load (`Line::has_final_wires`), else empty and not written: a state of such a line solved before is out of date once), `points` (`[ReferencePoint { structure, label, displacement, force, strung }]`: each attachment point of a flexible structure, its displacement from the structure as strung (line axes, m) and the wires' force on it in the case and at the stringing state (line axes, N, the whole bundles', unfactored)), `rigid` (`[ReferenceRigid { structure, reason }]`, the structures as drawn), `notes`, `passes`, `seconds` (the solve's time where it was solved). **Each section in its own case** (line file **version 24**, decided 2026-11-29; `BEFORE_OWN_CASES_VERSION` 23: a line without it writes 23 or older, bit for bit): the setting `each_section: true` (`StructureReference::each_section()`, `case` then empty — `case` is `#[serde(default, skip_serializing_if = "String::is_empty")]`, so every line of one case is written as before), the state's `sections` (`{section id: case name}`, each section's first display case when solved; `ReferenceState::each_section()`, `section_cases()`, `named()` — *case "X"* or *each section's own case (N different cases)*; its `case` empty) and `structure_cases` (`{structure id: case name}`: the case each flexible structure's own wind and ice were taken in — of the cases of the sections it holds, the one deflecting it most, `LoadsSetup::body_deflection`; the deflected body drawn in it again), the fingerprint's `cases` (`{case name: weather hash}`; with them `case` hashes the section → case map; `ReferenceFingerprint::changed_words` names the cases whose weather changed) — each `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]`. Solved by `ohl_loads::reference::solve_reference_each_section(line, library, types, sections, weather, cases, …)` (refused, listed, for a section without a case) — since 2026-12-06 its `ReferenceSolve` carries the solved `sections` and the `jumpers` (each in its own end's section's case, `LineCases::jumper`), drawn by OHL-Design as the case "Each section's own case (Sections table)" (`ohl_app::own_case`, index `OWN_CASE`, not among the weather cases — `Model::solved(k)` gives it, `scene::wires` draws it in 3D and `ground_lines::own_solution` measures the lines on the ground from it since 2026-12-08; kept by `fingerprint_each_kept` and the level), and the conditions come from `section_conditions(line, weather, line_case)` (`SectionConditions { own, weather, without, unknown, line_case }`: the cases made from display temperatures added to `weather`) on `ohl_line::solve::LineCases` (`base`, `sections` by index; `of`, `is_uniform`, `group_cases`; `solve_line_cases` — uniform: `solve_line_with` bit for bit —, `solve::flexible::solve_line_flexible_cases`; internally `solve::Cased`: each section in its case, a coupled or spacer group in its first section's, a jumper in its `from` end's section's, the jumpers' estimate per load point in its section's case), the structures by `LoadsSetup::structures_each` / `full::FullSetup::for_each`; fingerprinted by `fingerprint_each_kept`; checked by `check_reference_own(…, own)` (`own`: the cases each section takes now — OHL-Design's display cases, `structure_reference::own_cases`; none: the state's), out of date with which section or case; the display cases are not saved with the project — `structure_reference::restore_own_cases` gives them back from the state when a line is read, `display_cases_changed` re-checks after the Sections table changes them. **`status` is not stored** (`ReferenceStatus`: `Unchecked` — a line read or edited, `Current`, `Stale(why)`, `SetAside(why)`): set by `ohl_loads::reference::check_reference(line, library, types, sections, weather)` comparing the fingerprint (OHL-Design's check of every edit: `check_reference_kept`, the `structures` part kept per reading of the libraries in a `StructuresPart` — `fingerprint_kept`, 2026-11-29: the same hash, not stored); only `Current` is used (`Line::reference_in_use`, `reference_move`). Used in **one place**: `solve::support::move_points` (every finite-element section solve) adds the displacement to each point of a structure holding the section, unless the solve's `Coupling::strung` (the coupled solve of levels 3/4, the stringing state's solves) — ruling-span sections stay as drawn. Set aside (`Line::as_drawn(why)`, a copy with `SetAside`) by the coupled solve, the structure loads (`ohl_loads::reference::LOADS_AS_DRAWN`), internal clearances, the As-built wires window unticked; `Line::reference_note()` the words every result says. **Kept in the line, not a separate object**: the state is small (three displacements and six forces per attachment point: some 60 kB of JSON for a line of a hundred towers) and must travel with the line it was solved from; the deflected bodies (hundreds of joints per tower, megabytes) are **not stored** — made again from the stored forces where drawn (`ohl_loads::reference::reference_bodies`, one factorisation per structure). Not in OHL XML (derived data, solved again where the models are). In a project: its own settings row `reference` (`Session::reference_command`, one logged undoable command **The foot movements alone** (2026-11-16): `Line::feet_state: FeetState { state: Option<ReferenceState>, status }` — `#[serde(skip)]`, its `PartialEq` always equal (the program's knowledge, not the line's) — set by `check_reference` when a structure has foot movements and the reference state is not current (none set, not solved, out of date, unchecked): `solve_feet(line, types, sections)` (case empty, level `FEET_LEVEL` 0: each structure with foot movements on its elastic model without loads, `deflect_full`, its points' moves `Model::attachment_place` + `place_displacement`; a pole or a structure without a model by the rigid motion; kept per inputs in a process cache), automatically; `Line::reference_in_use` falls back to it unless the reference is `SetAside` (`as_drawn` sets both aside), `feet_in_use`, `feet_note`; drawn by `reference_bodies` (level 0: `deflected_body(.., unloaded)`) | — |
| `condition_cases` | — | — | **not stored**: the weather cases named by `creep_stretch`, set by the program solving the line (before it checks the reference state, whose fingerprint has them); `of_routes`: every case the line or a route with creep-stretch criteria of its own names, from which the line under a route's set takes its own (empty without such a route) | — |

**Plugin values** (`fields`, `ohl_line::Fields`): structures, sections,
jumpers, systems, alignments and routes carry a map `plugin.column →
text`, the values of the table columns plugins add (`[[column]]` in a
plugin's manifest, [Writing plugins](plugins.md#table-columns)). Empty
maps are not written. Kept with the object through every edit, written
to OHL XML as `<field key value>`; shown (unused) where the plugin is not
installed. A circuit's values are on all its sections. A check plugin
reads its own (`ohl_clearance::phase_distance` passes the sections'
values to it).

### Route, Alignment and AlignmentPoint (`route.rs`)

| Entity.field | Type | Unit | Meaning | References |
|---|---|---|---|---|
| `Route.id` | string | — | unique id (`"route 1"`, `"north"`) | — |
| `Route.name` | string | — | display name | — |
| `Route.description` | string | — | free text | — |
| `Route.parameters` | `Parameters`? | — | its own parameters (line file version 28; O17 C3, decided 2026-12-09 and 2026-12-10): `creep_stretch`, `bimetallic`, `solver`, `defaults`, `electrical` — the same fields and keys as the line's criteria (`ohl_line::parameters::Parameters`, each left out when the program's default); none: the line's. Its sections are solved and checked under them: a section takes the routes all its structures share (else every route of its structures), and a section on routes of different parameters — or solved together with a section of another set (a shared assembly, a spacer, a jumper; at calculation levels 3 and 4 a shared structure) — is solved under each set ([`ohl_line::parameters::ParameterSets`], theory: *Parameters per route*). On a project file: part of the route's row (`model_object` kind `route`), so its history keeps it; on a network: the same, and a parameter locked for the network (`net_meta` `locked_parameters`, a comma list; `ohl network rights lock-parameter NAME [--unlock]`, network admins, audited `rights.lock_parameter`, the rights' revision moved on) may not differ from the model's except by a network admin (no schema step). In OHL XML: `<parameters>` inside the `<route>`, holding the line's criteria elements as the line writes them (`docs/schema/ohl-line.xsd`) | — |
| `Alignment.id` | string | — | unique id (`"alignment 1"`) | — |
| `Alignment.name`, `.description` | string | — | display name, free text | — |
| `Alignment.route` | string | — | the route it belongs to (exactly one; required) | `Route.id` |
| `Alignment.points` | `[string]` | — | its points by id, in order (none while laid out; a profile needs two); a point at most once | `AlignmentPoint.id` |
| `Alignment.start_station` | f64 | m | the station of its first point (O35, line file **25**, written only when not 0; default 0): every station **shown and typed** along it is the distance from its first point plus this (`Stationing::shown`, `::typed`, `stationing.rs`); every calculation and every station kept in the file stays a distance from the first point | — |
| `Alignment.station_equations` | `[{back, ahead}]` | m | its breaks in the stationing shown, in order along it (O35, line file **25**, written only when given): where the station shown reaches `back` it goes on from `ahead` (a gap or an overlap; a station typed in an overlap: its first place). Each `back` must come after the one before (after the start for the first): checked when the line is validated | — |
| `AlignmentPoint.id` | string | — | unique id (`"P12"`) | — |
| `AlignmentPoint.position` | `[x,y,z]` | m | the PI | — |
| `AlignmentPoint.structure` | string? | — | tied: follows that structure, must lie under it within 1 mm in plan | `Structure.id` |
| `AlignmentPoint.description` | string | — | free text | — |

A point's place on each alignment it is on is its index in that
alignment's `points`; a point on several alignments (a junction) is one
object with a place in each; a point on none waits to be used. Its routes
are those of its alignments (`Line::point_routes`). Deleting a point takes
it off every alignment (`Line::delete_alignment_point`); deleting an
alignment keeps its points.

**What is on a route** is worked out, not stored (`Line::structure_routes`,
`Line::wire_routes`, `Line::alignment_views`):

- a **structure** is on an alignment and its route when it is tied to
  one of its points, or within 5 m (`NEAR_ALIGNMENT`) of one of its
  points no structure is tied to, or within 5 m of the alignment between
  its points (beside it or within 5 m of an end) with a span of the line
  running along the alignment to it from a structure on it, repeated
  along a run of such towers (decided 2026-10-31: another line's towers
  near the alignment are not on it); a structure giving its own `routes` is on those (stationed on
  the nearest alignment of each); at a junction it is on every route
  meeting there;
- a **section** is on the routes of its structures (one running from a
  route into another is on both); a **jumper** on those of its two ends;
  strings, wire points and counterweights on those of their structure.

`Alignment.stationing()` and `AlignmentView.stationing` (O35,
2026-12-06) give how its stations are shown (`Stationing`: start station
and equations; `regions()` the stretches of one offset); `Line::stationing_of`,
`Line::span_stationing` (the alignment a span is measured on) and, in the
drawings, `RouteDrawing.stationings` (one per alignment joined, from where
it begins), `station_at`, `station_text`, `station_ticks` and
`ohl_drawing::station_range` (`Options.stations`, a sheet's range, is in
stations shown) turn distances into stations shown and back.
`Line::reverse_alignment` (`reverse.rs`) reverses an alignment: its points
in the other order, the places kept by station on it (span points at a
station measured on it, structure groups' bounds on it) mirrored,
`length − s`, to the micrometre so that reversing twice gives the same
file; the start station kept; an alignment with equations refused;
structures, sections and jumpers unchanged (their orders are not the
line's direction).

`AlignmentView` (id, route, points, structures in station order, and
`away`: those of them neither tied to one of its points nor within 5 m of
it — on its route because they give it themselves, such as a connection
beside the line — and those within 5 m but not tied, with a span of the
line along the alignment passing over them and none of their own along
it, such as another line's tower under a span) is what the profile, drawings, stationing and spotting
work on; each structure on an alignment gets a station there (`Station`:
station, offset, line angle, ahead span — computed, not stored). The
**run** along the alignment (`AlignmentView::run`) leaves the structures
away out: line angles and spans ahead are taken along it (a structure
away has 0 for both), and the profile's spans are those between
consecutive structures of the run (`AlignmentView::consecutive`), those
between two structures of the run that stay within 5 m of the alignment
over their whole length (`AlignmentView::along`: another line's structure
standing under a span does not break it), plus those to a structure away
(projected), so a connection whose station falls between two structures
does not break the span between them. The drawings
mark it too (`ohl_drawing::Mark::away`, computed; `Mark::beside`: a
structure of the line within the line width not on the route, drawn with
the spans and jumpers passing within it, cut there) and keep the
alignment's points by station (`RouteDrawing::alignment`,
`AlignmentMark`: id, station, the structure tied to it or none). What
they draw along the line is limited by the **line width**
(`Options::plan_half_width`, `--plan-width` / `--line-width`, default
40 m; `RouteDrawing::shown`): every structure of the run, a structure
away only within it, wires cut at it, markers within it (the profile CSV
and XML keep everything). Their sheets (`ohl_drawing::sheet_layout`,
drawn by `sheets`) end only at a structure of the run (never at one
away, whatever its offset) or at an alignment point without a structure
(between the first and the last structure), and never within
`Options::break_clearance` (mm on paper, default `BREAK_CLEARANCE_MM` =
2, 0 to `MAX_BREAK_CLEARANCE_MM` = 20, `check_break_clearance`;
`--break-clearance`) of what is drawn of any other structure; never in a
span. The app's sheet preview calls `sheet_layout` with the export
window's settings, which the app keeps in the project per project line
(below, `app.drawings.<line>`); its Profile page uses the same line width
(no per-user profile corridor any more: an older `profile_corridor` in
the remembered view settings is ignored).

**Files of version 2** held `routes` that were their own alignment
(`alignment`, `structures`) or followed their structures, and the line's
own `alignment` without routes: `Line::upgrade_routes` (on reading) makes
each a route and an alignment of the same id — points tied under the
structures for one that followed them, the line's own named `main` — and
gives a structure its routes itself where the alignments would not find it
on them. **Files of version 3** held alignments on one or more `routes`
with their points inside (`[x,y,z]` or `{position, structure, routes}`):
the points become alignment points (`P1`…), the same place on several
alignments (1 mm, compatible ties) one shared point; an alignment on
several routes one alignment per route (`a`, `a (route)`); a point's own
routes go to its tied structure. Projects are converted once when they
open (`ols_meta` keys `routes_alignments`, `alignment_points`).

### Structure (`lib.rs`, `assembly.rs`)

| Field | Type | Unit | Meaning | References |
|---|---|---|---|---|
| `id` | string | — | unique id | referred to by everything below |
| `position` | `[x,y,z]` | m | origin, centre at ground | — |
| `orientation_deg` | f64 | ° CCW from east | direction of local x (right of the line) | — |
| `type` (`structure_type`) | string? | — | structure type | `.ohls` `id` |
| `extension` | string? | — | extension of the type | `.ohls` `[[extension]] name` |
| `legs` | `{leg: string}` | — | each leg's own leg extension (decided 2026-12-13, roadmap O30.4 (a); line file **29**, written only by a line with one — an older program refuses the file instead of modelling the legs equal; `BEFORE_LEGS_VERSION` 28): leg `A`–`D` (by quarter, as `[[extension.leg]]`) or a joint id → the name of one of the type's `[[leg_extension]]`; empty: the legs as the extension makes them. `ohl_structures::LegChoice`; `StructureType::extended_legs(ext, legs)` lowers each chosen leg's support along its leg member after the extension's body (a chosen leg replaces the extension's own leg at that joint; `dz` 0: the leg as drawn); refused on resolve (`library::merge_type`, naming the structure): a leg extension the type does not hold, a leg it cannot find, two legs on one joint; refused on validate: legs without a type. The attachment points do not move (the rigid solve unchanged; `incremental::same_but_drawing` compares it, a change solving its sections again). Taken by: the stick drawing (`place_stick_legs`), the staking table's feet (`staking::feet_of`), the Legs tab (`ohl_construction::legs`), the structure checks and flexible solves (`ohl_loads::Analyses::load_for`: a model per type, extension and legs, `Model::load_placed`; a type whose model is a separate `.ohlfe` file has none — its check says NOT ON THE SAFE SIDE, `analysis::legs_not_modelled`), the line-values file (`legs`, version 12; OHL-Structure's runs model them, its 3D view draws them: `ohl_structure_edit::geometry::geometry_placed`); chosen by the staking table's Extensions tab (each leg on its own from the set, `ohl_construction::legs`; `Candidate.legs` and `Choice.current_legs` in `ohl staking --json`, left out when empty; **Apply the extension chosen**: one `Put` of the structure) and Properties (`legs::foot_choices`, one `Put` per leg); drawn by OHL-Design's solid bodies (`drawn::Bodies::with_legs` and `get_placed`: a body per type, extension and legs the line places; kept lean since 2026-12-20, `Bodies::lean`: each body made again from the library when first drawn near or asked for, the same to the bit), measured by the internal clearances (`ohl_clearance::internal::structure_bodies` takes `get_placed`; `ohl` adds the bodies with legs, `project::bodies_with_legs`, for `ohl internal`, the electric field's steel and the drawings' members). OHL XML: `<leg name extension/>` children of `<structure>`; the project file's structure rows carry the key (an older program refuses the row, naming the field) | `.ohls` `[[leg_extension]] name` |
| `description` | string | — | free text | — |
| `height_adjust` | f64 | m | typed: feet above the ground at `position` (may be negative) | — |
| `weather_groups` | `[string]` | — | its weather case groups (2026-10-25): read and kept, **not read by the checks** since 2026-11-03 (a check run notes them once, `ohl_app::local_solve::Local::notes`); not read by the solve; no table column since 2026-11-03 | `.ohlwc` `[[group]] name` |
| `load_cases` | `[string]` | — | 2026-11-03 to 2026-11-15, per-pylon sets: its own load cases, names of cases of the load case library. Read into a structure group picking it (`Line::adopt_structure_groups`) and emptied; no longer written (refused together with `no_load_cases`, checked before the groups are made) | `.ohllc` case **names** |
| `no_load_cases` | bool | — | 2026-11-10 to 2026-11-15 (line file 14): it took **no** load case. Read into the group `no load case` (ticking none) and set back to false; no longer written. Since 2026-11-15 a structure whose groups tick no case takes none: `CaseSet::NoCase`, `CaseSets::takes_none`; `ohl_loads::structure_loads` computes no loads for it and says so in every case's `notes` (`TAKES_NO_LOAD_CASE`), the usage lists it as not checked | — |
| `local` | `LocalConditions` | factors; m; Pa; m | 2026-11-03 (`ohl_line::local`): `wind_static`, `wind_clearance`, `wire_ice` (factors), `structure_ice` (m), `snow_ground` (s_k, Pa), `snow_altitude` (h₀ for SIA 261 (10), by the `local::SnowValues` of the bundled plugin `sia263`: `GroundSnow::at`), `wind_study` (Pa, above 0; 2026-11-04: the internal clearances' wind at the structure with Use local conditions, `ohl_app::internal_clearances::wind_study`, bounded by the rule file's `[check] wind_study_min` and taken in its `wind_study_cases`, `CheckScope::takes_wind_study`; the weather case groups' `structure_wind` columns copied into it once, `GroupStudy::{of, pending, command}`, one undoable `Command::Batch` of structure puts); `LocalConditions::snow(values)`, `snow_needs_values`, `check`; `local::localized(line, Purpose::{Strength, Clearance})` sets each span's wind and ice factors from its two structures' by `SolverOptions::local_spans` (`SpanRule::{Worst, Mean}`), a span's own kept; `local::has_local`; OHL XML `<local wind_static wind_clearance wire_ice structure_ice_m snow_ground_pa snow_altitude_m wind_study_pa/>`, `<solver local_spans>`; not read by the base solve (`incremental::same_but_drawing`). Desktop (2026-11-03): the Structures table's columns `wind static`, `wind clearance`, `wire ice`, `structure ice mm` (×1000 m), `snow s_k kN/m²` (×1000 Pa), `snow h0 m`, `wind study Pa`; the checks' **Use local conditions** (`ohl_app::local_solve`: `prepare(line, ticked, purpose) -> Local` — the line localized when ticked and `has_local`, else the line as it is with no other solve; `Local::{line, applied, notes, sections(line, library, case), solved(library, case), finish(check, took)}`; the solves go through ohl-line's memo of whole solves, keyed by every field of the localized line, the library and the case, so the checks of one purpose share them; `RUNS` keeps each check's last run time with and without for the switch's hover) | `.ohlwc` none |
| `soil_resistivity_ohm_m` | f64? | Ω·m | soil resistivity measured at the structure (2026-10-27; line file version 11 when set; OHL XML attribute `soil_resistivity_ohm_m`); the line parameters take on each span the geometric mean of its two structures' (one measured: that one; none: the line's `electrical`) | — |
| `earthing_resistance_ohm` | f64? | Ω | resistance of its earthing (footing) to remote earth (2026-10-29; line file version 11 when set; OHL XML attribute `earthing_resistance_ohm`; the Structures table's **earthing Ω**); the magnetic field's earth wire network leads the structure's current into the ground through it (none: the line's `electrical`, else 10 Ω assumed; `Line::earthing_resistance`) | — |
| `foot_movements` | `FootMovements?` | m, ° | line file **version 23** (decided 2026-11-16: towers built from their plans, moved by the measured movements of their feet; `ohl_line::feet`; written only when a structure has some, `Line::has_foot_movements`; none: as designed, bit for bit): `source`, `date` (free text), `feet: [FootMovement { joint, translation: [x,y,z] m (structure axes), tilt_deg: [right, ahead] }]` — `joint` a support joint of the structure's model (its id), `base` (`POLE_BASE`) for a pole, `all` (`ALL_FEET`) every foot alike (the structure moved as one body about its origin: `FootMovement::rigid_at`, t + θ × r; the only form a structure without a model takes); `FootMovement::displacement()` → six values (the tilt a rotation about y by `right`, about −x by `ahead`); `FootMovements::problem` refuses a foot without a joint, one twice, `all` with single feet, a value not finite, a tilt of 45° or more (`Line::validate`). On the model: `ohl_structures_fe::feet::on_supports(model, [FootMove])` → `Prescribed` per support joint in the directions it holds (a rotation where a frame member meets it; else left out, said); poles `feet::pole_base` → the frame model's base node, `check_pole_leaning` (lean = `feet::pole_lean`). Taken by: the reference state (`ReferenceFingerprint::feet` = `feet_fingerprint(line)`, empty without; `line_fingerprint` hashes the structures without them), the level-3 setup (`LinearStructure::feet`, from `Condensed::feet`, `condense_full` / `condense_pole_full`), the feet-alone state (`Line::feet_state`, below), the structure checks (`Analyses::fe` / `pole`: with and without, `feet::larger_usage` per member), OHL-Structure (line-values 11 `feet`). Entered: OHL-Design's structure window (`StructureForm::foot_movements`, `feet_value`, its Apply: one `Command::Put` of the structure), `ohl structures feet FILE --structure ID --foot JOINT:x,y,z[:right,ahead] --source --date --out` (mm, degrees; `--clear`). `incremental::same_but_drawing` compares it (a change re-solves its sections). Not in OHL XML | support joint ids of its type's model |
| `foundation` | `StructureFoundation?` | m | line file **31** (decided 2026-12-23; written only when a structure has one, `BEFORE_FOUNDATIONS_VERSION` 30; boxed, none for an empty one): what it stands on. `type` (`foundation_type`) and `ground`, either or both: the **id its file says** (`.ohlfo`, `.ohlgr`), never a file name; `confirmed?`: `{ground, at: [x,y,z]}`, the ground confirmed for this structure and where it stood then (counts for the same `ground` only, `confirmed_at()`; how near it still has to stand is the application's, `ohl_app::stands_on::CONFIRMED_WITHIN`, 1 m level). `problem()`: an empty id, `at` not a number: refused; half a confirmation, which a merge by fields can leave, reads as none. **No result reads it**: left out of the reference state's fingerprint, the desktop's `Revision`, the sections to solve again (`Structure::same_but_foundation`, `without_foundation`). OHL XML `<foundation type ground><confirmed ground x y z/></foundation>`. Kept by a replacement that says none; a copy keeps `type` only | `.ohlfo` `id`, `.ohlgr` `id` (not checked on reading: missing or in several files is said where it is used, nothing taken, the link kept) |
| `points` | `[StructurePoint]` | — | points where strings hang | — |
| `wires` | `[WirePoint]` | — | wire points | — |
| `strings` | `[InsulatorString]` | — | strings | labels of points / wire points |
| `omit` | `[string]` | — | typed: the type's points, strings or wire points left out | labels in the type |
| `omit_sets` | `[u32]` | — | typed: the type's wire points with these sets left out, with what hangs only for them | sets in the type |
| `members` | `[[x,y,z]]` | m | stick drawing polylines (views and drawings only). In memory (2026-12-19) an `ohl_structures::Stick`: the polylines as places in one list of points, each point once (a joint shared by its members held once; points the same only to the last bit are one), shared when the structure is copied (the resolve cache's copy and the line's are one); read as polylines (`lines()`, `get(k)`, each a `StickLine`: `len`, `[i]`, `iter`, `segments`, `to_vec`), `points()` / `points_mut()` each point once, `to_vecs()` the lists; written and read as the lists, the same file. `StructureType::place_stick_legs` makes it, each joint placed once | — |
| `routes` | `[string]` | — | routes it is on, given by itself (else worked out from the alignments, below) | `Route.id` |

A structure without a type holds its own `points`, `wires`, `strings` and `members`; the desktop app edits them as a structure type in local axes (`to_local`/`to_global`) and writes them back with one `Put`. They are read as stored, not as resolved: what a string takes from its library entry (`weight` 0, `stiffness` none, …) is not in the document and not written back; an item not changed is put back as stored. *Make it a type* writes that document as a `.ohls`, sets `type` and empties the structure's own lists; a string's own `stiffness` has no place in a type (the app says which are lost). A type built from a structure template records it in `[template]` (`id`, `role` suspension/strain, `string_length`, `string_weight`, `values` by parameter) and has sets from the template's sets (`slot`): suspension = the set, strain: the first string (180°) the set + `first_offset` (20), the second (0°) the set + `second_offset` (40); files before give `back_offset` / `ahead_offset`. Built again, only the header, `[template]` and the points, strings and wire points the template makes (by label) are replaced; the rest of the file is kept (`ohl-app` `pylon_builder::rebuilt`).

| Entity.field | Type | Unit | Meaning | References |
|---|---|---|---|---|
| `StructurePoint.label` | string | — | unique among the structure's points **and** wire points | — |
| `StructurePoint.position` | `[x,y,z]` | m (global) | where strings hang | — |
| `StructurePoint.description` | string | — | free text | — |
| `StructurePoint.joint` | string? | — | line file 7 (2026-10-21): the joint of the structure's type the **attachment point** is linked to (`StructureType::joints`); none on a typed structure: as its type's point of the label, else a joint at its position (`library::link_point`, in `Line::resolve`); not used without a type (each point its own joint) | `[[node]] id`, or a joint the points make (`ohl_structures::point_joints`) |
| `StructurePoint.offset` | `[x,y,z]` | m (structure axes) | from the joint to the point: a rigid link, its moment r × F applied at the joint by the structure analysis; written only when not zero. Resolved: position = joint as placed + offset turned with the structure; a written position kept within `assembly::KEEP_POSITION` (1 µm), so a round trip moves nothing | — |
| `StructurePoint.unlinked` | bool | — | written only when true: kept at `position`, the structure's finite-element check run without its loads (NOT ON THE SAFE SIDE, said) until it is linked again; also set when resolved if its joint is not in the type (`StructurePoint::is_linked`) | — |
| `WirePoint.label` | string | — | unique among points and wire points | — |
| `WirePoint.position` | `[x,y,z]` | m (global) | position in still air: **placed from its strings** (`Structure::place_wires`); given only for one no string reaches (fixed) | — |
| `WirePoint.set` | u32? | — | set number, unique on the structure: sections and jumpers end here. None: strings only meet here | — |
| `WirePoint.weight` | f64 | N | counterweight hanging at it (whole bundle) | — |
| `WirePoint.description` | string | — | free text | — |
| `InsulatorString.label` | string | — | unique among the structure's strings | — |
| `InsulatorString.top` | string | — | its top: a structure point or another string's wire point | `StructurePoint.label` / `WirePoint.label` |
| `InsulatorString.wire` | string | — | its bottom | `WirePoint.label` |
| `InsulatorString.length` | f64 | m | top to wire point (0 in files written before: taken from the geometry when read) | — |
| `InsulatorString.angle_deg` | f64 | ° | from straight down (0 hanging, 90 level) | — |
| `InsulatorString.direction_deg` | f64 | ° | in plan, structure axes (0 ahead, 90 right) | — |
| `InsulatorString.insulator` | string? | — | its **library label**: the insulator assembly it takes weight, wind area and stiffness from (in a project every own string with a weight gets one: `Line::catalogue_strings`, the app labelling on opening and with each edit; a string without a weight, 0 N, is left unlabelled — an entry's weight is a real weight — and a strain string with a resolved weight of 0, its own or its assembly's, gets the solver's estimate, 2026-10-21); an assembly the library does not have, where the string has no weight or no wind area of its own: what the string holds is not solved, the line itself is valid (2026-12-24) | `.ohli` `id` |
| `InsulatorString.weight` | f64 | N | half at each end | — |
| `InsulatorString.wind_area` | f64 | m² | half at each end | — |
| `InsulatorString.stiffness` | f64? | N (EA) | default `solve::DEFAULT_INSULATOR_STIFFNESS` | — |
| `InsulatorString.compression` | f64? | N | compression it may take (then two-way, flagged beyond); none: tension only | — |
| `InsulatorString.max_load` | f64? | N | version 6: the tension it is rated for — **not checked** by OpenOHL (`StringLimits`, `InsulatorString::limits`); none: not given; a resolved line fills it from its assembly's `max_load` where none is given | — |
| `InsulatorString.post`, `.hinged`, `.cantilever_load`, `.exit_angle_deg`, `.exit_direction_deg` | bool, bool, f64?, f64?, f64? | —, —, N, °, ° | line file version 17 (2026-11-14, decided; written only by a line with one, `BEFORE_POST_VERSION` 16): a **post insulator** — standing on its `top` (its base, a structure point; refused on a wire point). **`hinged`** (a braced post): a member of its assembly both ways (the solver's `Member::compression` its rating, else unlimited), refused without another string at its wire point; its weight and wind the solve's, as a string's; `Structure::any_post_at` finds it (its clamp's exit direction). A hinged post whose assembly's strings all stand on the structure and hold its wire point with their bases on one line **pivots** (2026-11-15, decided; `post::pivots`, `solve::pivot_axis`): in a section's middle its holder is `solve::Shape::Pivot` — a free node held by the bars and the clamped wire, swinging until the spans' pulls balance; while a section in the blocks shares its length it is turned back to where it is given to point (`solve::pivot_back`); holding jumpers only, it is solved together with them (decided 2026-11-15: `post::jumper_pivots` → `JumperPivot`, `post::settle_turn`, `jumper::couple_pivots`; the jumpers re-solved with their end on the turned clamp through `jumper::TapContext::moved` → `MovedEnd` `point`, `at`, `axis`, `turn`; the result on `jumper::JumperShape::pivots` → `post::PivotTurn` `structure`, `set`, `wire`, `post`, `turn_deg`, `clamp`, `axis`, `radius`, `hinge_moment`, `stuck`; its members' forces and the hinge's force and moment at its base from `post::hinged_post_loads` → `HingedMember` `label`, `top`, `at`, `force`, `on_top`; none stored); holding nothing it is free, its loads not computed (`post::free_hinged_posts`, `free_hinged_notes`); notes with every load case: `post::pivoting_notes`, `jumper_held_hinged_notes` (its hinge: frictionless, NOT ON THE SAFE SIDE for the longitudinal load; or its friction). **`hinge_friction_nm`** (f64?, N·m, line file version 19, decided 2026-11-15; a hinged post's, ≥ 0; none: frictionless): stick and slip about its axis — in a section `solve::with_hinge_friction` (`Holder::friction`, `Built::hinges` → `HingeHold`; `SectionShape::hinges` → `solve::HingeState` `post`, `base`, `moment`, `stuck`, `turn_deg`; the hinge's force and moment on the structure in `solve::Support::moment` and the post base's force), with jumpers `settle_turn`'s friction. **Fixed** (not hinged): holding its `wire` point alone (refused: another string at it, `strain`) rigidly: the solver fixes the wire point where the post puts it (`Structure::post_at`, `Structure::moving_component`: the wire point moves with nothing; `solve::holders_of`'s fixed holder labelled with the **base** point, at the top), its load reported as the base's with the lever top − base. Set from a library post on resolve (its ratings taken where the string gives none: `cantilever_load`; its `compression_load` into `compression`), or from its structure type's string (`TypeString::post` and the rest, structure file version 13, 2026-11-15: `PlacedString` carries them, `Line::resolve` copies them, the exit direction in the structure's axes as the type's). `exit_angle_deg` (−90…90, none: level) and `exit_direction_deg` (structure axes, 0 ahead, 90 right; none: towards the jumper's other end as given, else ahead): the direction its clamp holds a jumper ending there in, fixed to the structure (`jumper::post_direction`, the rod's clamped end) — a post's only. The swing length of the distance between conductors is 0 at a post (`phase_distance::lk_of`) |
| `InsulatorString.max_swing_deg`, `.max_swing_across_deg`, `.max_swing_along_deg` | f64? | ° | version 6: the swings it may take (from straight down any direction; across; along the line), 0–180 — checked by the string check (`ohl_clearance::strings`, since 2026-10-24), not by the solve; none: not given; filled from its assembly's on resolve. Reported with the solved string (`solve::StringState::{limits, swing}`, `jumper::JumperStringShape::{limits, swing}`; `ohl_line::swing(orientation, top, bottom) -> Swing {total_deg, across_deg, along_deg}`) and `Line::string_limits(structure, label)` | — |
| `InsulatorString.strain` | bool | — | a strain (dead-end) string, else suspension: its set is a strain point | — |
| `InsulatorString.description` | string | — | free text | — |
| `InsulatorString.ice_diameter` | f64? | m | line file **32** (2026-12-26; written only by a line with one; OHL XML attribute `ice_diameter`): a fixed post's diameter over its sheds, for the ice on the post itself (`insulator_ice::on_post` → `iced`, taken by `post::own_load`); its own, else its assembly's on resolve (never on a hinged post); refused on a string, on a hinged post, ≤ 0 and above `insulators::LARGEST_ICE_DIAMETER` (2 m). None: no ice on the post (`PostLoad.ice_left_out`), said NOT ON THE SAFE SIDE in the cases with ice (`insulator_ice::{not_counted_note, not_counted_notes}`) | — |
| `InsulatorString.deflection` | `PostDeflection`? (`by`, `under`) | m, N | line file **33** (2026-12-28; written only by a line with one; OHL XML attributes `deflection_by`, `deflection_under`, both or neither): how far a fixed post's top moves across it under a load there. `post::deflection::of_post` → `Spring` (or why the post is held rigid all the same); in a section `solve::Shape::Post` (its support reported at the top as drawn, `Support.moment` = u × F), of jumpers alone `jumper/on_springs.rs` (`TapContext::tops`, `MovedTop`); ratings `PostLoad.rigid` (the larger of both), structure loads `ohl_loads::post_deflection`. Its own, else its assembly's on resolve (never on a hinged post); refused on a string, on a hinged post, ≤ 0 and above `insulators::LARGEST_DEFLECTION` (1 m). None: rigid | — |
| `InsulatorString.ratings` | `failing_load` / `design_value`? | — | line file **27** (2026-12-08, decided; written only by a line with one, `BEFORE_RATINGS_VERSION` 26; OHL XML attribute `ratings`): what the string's ratings (`max_load`, `compression`, `cantilever_load`) are — its own (structure type's `ratings`, OHL-Design's structure editor "ratings are") combined with its library assembly's on resolve (`library_strings`, `RatingKind::combined`). The string checks (`ohl_clearance::strings`, `StringRow.rating`) compare a **design value** as given (strength factor 1) and divide a **failing load** by the rule's strength factor; a failing load meeting no factor (γM 1) gives the description "Failing loads compared without a strength factor" (EN 50341-1:2001 10.7, γM ≥ 2.0) in place of a bare NOT ON THE SAFE SIDE; none stated: read as a failing load, said once. The CSV's last column `rating` (`failing_load`, `design_value`, `failing_load_not_stated`) |
| `InsulatorString.shapes` | `[StringShape]` | m | line file **8** (2026-10-25, roadmap O6): its own volumes, each replacing its assembly's shape of the same name or added (`StringVolumes::with_overrides`; one overridden as `insulated` is not checked); the keys of an `.ohli` `[[shape]]` in SI numbers. `Line::to_json` writes version 8 only when a string has some, else 7 (`BEFORE_SHAPES_VERSION`); a torus among them (`kind = "torus"`, `tube`, 2026-10-31): version 12; OHL XML: `<shape …/>` children of `<string>` (attribute `tube`). A typed structure's own string without any, where its type's string of the same label has some, is said NOT ON THE SAFE SIDE with the internal clearances (`ohl_clearance::internal_shapes::notes`, 2026-12-27; the resolved line and the type library, nothing stored) | — |

The string graph: two strings may end at one wire point; strings hang
from strings (a string below two, two tension strings from a string's
wire point: combinations, no types). A wire point no string
reaches is fixed to the structure. A string's **length and direction**
place its wire point (`Line::place_strings`, when a line is read or
resolved): top + length × direction; a wire point of two strings where its first
two legs' lengths meet, the point of that circle nearest where the first
leg's direction points (their directions follow).
Strings without a length (files written before) take it and their
angles from where their wire point is, so nothing moves. There is no
"ahead"/"back" for a string: its angles alone give its direction. Version 1 files gave one `attachments`
entry per set and phase; they are read through `AttachmentV1` and
`set_from_v1(set, phase)` (`set` for phase 1, else
`set + 1000·(phase + 1)`).

**Typed structures.** With a `type`, the file keeps only the overrides:
`Line::resolve` (`crates/ohl-line/src/library.rs`) places the type
(`to_global` with `orientation_deg`, the extension, `height_adjust`),
then the structure's own items replace the type's **by label**, a wire
point with a set replaces the type's wire point **with that set** (and
what moves with it), `omit`/`omit_sets` leave items out, weights,
stiffnesses and wind areas come from the insulator library where a
string has none (an assembly of two strings shared by them), and the
wire points are placed from the strings. In a weather case the jumpers
load the clamps of the sections at their ends, as the line's
`solver.jumper_loads` says: an estimate (`jumper::end_loads`: weight,
ice and wind of the jumper between an end and its first support) or
the solved jumper's own pull (`solve::jumper_pull`) — not at stringing. The resolved line is what solvers and exports use; the stored
line and the project rows are not resolved. A typed structure's own strings may hang from the
type's points: as stored, such a top is not checked and its wire point
is not placed (`Structure::check_strings_as_stored`, `place_wires`);
once resolved every structure is checked in full (`check_strings`).

### Section (`lib.rs`, `condition.rs`)

| Field | Type | Unit | Meaning | References |
|---|---|---|---|---|
| `id` | string | — | unique id | — |
| `description` | string | — | free text | — |
| `cable` | string | — | wire type | `.ohlw` wire type `id` |
| `circuit_name` | string | — | the name of the circuit (`Line.circuits`) its conductor path is in (its sections give the same; empty: none); files before version 5: `circuit` | `Circuit.name` |
| `phase_label` | string | — | phase label, e.g. `L1` | `SystemPhase.label`, `Display.phase_colors` key |
| `system` | string? | — | system this conductor path carries; given once per path, the other sections of the path follow; none on the whole path: earthed | `System.id` |
| `bundle` | u32 | — | subconductors (1: single wire) | — |
| `bundle_spacing` | f64? | m | distance between neighbouring subconductors | — |
| `bundle_rotation_deg` | f64? | ° CCW looking ahead | rotation of the arrangement | — |
| `points` | `[SectionPoint]` | — | attachment points in line order; first and last are strain points | structure id + set |
| `stringing` | `Stringing` | — | how it is strung (below) | — |
| `span_points` | `[SpanPoint]` | — | labelled points on spans (`span`, `at`: a place — `fraction` (horizontal, from the back point), `distance` (m) or `station` (m, of the line along the alignment both structures stand on, turned into a fraction when solved, `Line::section_with_fractions`; with no alignment through both, at the back point) — one of them, `{"distance": 30}` (`SpanPlace` enum; files before version 5 giving several are read with a station over a distance over the fraction), each with its `object` (one per point: a body or a clamp, `objects::LineObject`) or bare (a spread's end); nodes of the FE model, reported solved (`SectionShape::span_points`) | span index; spacers and spreads name them |
| `spreads` | `[SpreadObject]` | N/m | objects spread between two points of one span: `label` (optional), `from`, `to` (point labels), `type` (library id), `load` (downward, N/m of conductor: the whole bundle's, shared by its subconductors), `per_subconductor` (optional, default false, written only when true: `load` is on each subconductor, the bundle carrying `load` × `bundle`, `SpreadObject::bundle_load`); on the wire pieces they cover (FE; `Section::spread_loads` gives each as the whole bundle's, the model of one subconductor takes its share) | point labels |
| `color` | string? | — | `#rrggbb`, overrides the phase colour | — |
| `weather_groups` | `[string]` | — | its weather case groups (2026-10-25): read and kept, **not read by the checks** since 2026-11-03; not read by the solve; no table column since 2026-11-03 | `.ohlwc` `[[group]] name` |
| `wind_factors` | `[SpanWind]` | — | version 9 (2026-10-25, roadmap O15): local winds, `{span, factor}` — span index (0 = first, as span points), factor 0 to `MAX_WIND_FACTOR` (10) on the weather case's wind pressure there in every case with wind; a span not listed takes 1; each span once (validated); written only when given; kept on their spans by `Section::set_points` (2026-12-12: a span kept, turned or split keeps it on each piece; spans joined take the largest, a span without one counting 1) and renumbered by `Section::piece`. `Section::wind_factor(span)`, `has_local_wind`, `largest_wind_factor` (the ruling span, the permanent stretch), `wind_factor_at_point(k)` (the strings: the larger of the two spans), `set_wind_factor(first, last, f)` (1 removes), `wind_factors_text` / `ohl_line::parse_wind_factors` (`2–4: 1.2; 6: 0.7`, spans from 1, the Sections table's **local winds**); `Line::wind_factor_at_structure`, `jumper_wind_factor` (the jumpers). Taken by the solver (`solve::LocalWinds`: each span's case `WeatherCase::with_wind_factor`), the spacers' wind, the jumpers, the structure loads' jumper strings, the wind span (`capacity::wind_spans`). OHL XML `<wind_factor span factor/>` in `<section>`; session command `set_wind_factor` | span indices |
| `ice_factors` | `[SpanWind]` | — | 2026-11-03: local ice per span, `{span, factor}` (0 to 10, each span once, validated); `Section::ice_factor`, `has_local_ice`, `largest_ice_factor` (the ruling span; since 2026-12-23 the permanent stretch of `solve::final_state`, before the wind; the factors are in the keys of `solve::memo`, `solve::still` and `reference::line_fingerprint` with the section), `Line::jumper_local_ice_factor` (a jumper: the largest next to its ends, 2026-12-22); `WeatherCase::with_ice_factor`; applied with the local winds in `solve::LocalWinds`; OHL XML `<ice_factor span factor/>`; also set by `ohl_line::local::localized`; `Section::ice_factors_text` / `ohl_line::parse_ice_factors` (the format of local winds; the Sections table's **local ice**, 2026-11-03); moved by `Section::set_points` and `Section::piece` as the local winds (2026-12-12) | span indices |
| `display_cases` | `[string]` | — | version 26 (2026-12-06, written only when set): the weather cases the section is drawn in, **by name** (of the weather case file); the first gives its **own conditions** (`Section::own_conditions`, `ohl_line::OwnConditions`) in the case "Each section's own case (Sections table)" and the reference of each section's own case (`ohl_loads::reference::section_conditions`, one function for both); the others are drawn beside it. Display only: no check reads it, left out of the reference fingerprint's `line` part (its conditions are in `case`/`cases`). A name not among the weather cases: listed, nothing put in its place. Edited in the Sections table (*display cases*, one logged put); a weather case merge renames it in the same command; not carried by OHL XML. Before 2026-12-06 OHL-Design kept these in memory only (`Model::display_cases`, by index), restored from a kept each-section reference state: such a project writes them into the sections once when opened (one logged command) | weather case names |
| `display_temperature_c` | number? | °C | version 26 (2026-12-06, written only when set): the conductor's temperature for display (e.g. a thermal calculation at the scan time): in the section's own conditions it replaces the temperature of its first display case — of still air without ice (`WeatherCase::still`, standard air) when it has none; the case so made is named after it (`"<case> at T °C"`, `ohl_line::still_air_name`: `"still air at T °C"`) and is not written to the weather case file. Display only, as `display_cases`. Sections table *display °C*; not carried by OHL XML | °C |
| `case_spans` | `[CaseSpan]` | N/m | 2026-11-29, **never in files** (`#[serde(skip)]`, empty in every line read): a load case's own weather on some spans for one solve (`ohl_loads` `[[case.spans]]`): `CaseSpan {span, ice (factor on the ice load: `WeatherCase::with_ice_load_factor(f, d)`), wind (factor), weight (N/m of each subconductor, as cut)}`; `Section::case_span`, `solve_wind_factor` (local × the case's: strings, spacers); the own wind of a fixed post (2026-12-26) and of a string or hinged post holding only a jumper's end (2026-12-27) takes the largest `wind` beside its structure, not below 1 (`post::own_wind_factor`), as a fixed post's ice does `ice`; read by `solve::LocalWinds` as each span's own case (not the rolling) and by the FE build as a spread over the span (`Cases::weight`); the jumpers at its ends take the larger factors of the spans there (`Line::jumper_case_factors -> Option<(ice, wind)>`, 2026-11-30; `Line::jumper_wind_factor` = `jumper_local_wind_factor` × the case's wind; the jumper's case through `jumper::jumper_case`); the stringing reference and the final state take the section without it (`memo::without_case_spans`) | span indices |
| `calculation` | `Calculation` | — | `{condition, method}` (`condition::Condition` × `Method`), written by its name: condition and method joined (`initial-fe` default, `creep-rs`, `max-sag-fe`, …) | — |

`SectionPoint { structure, set }` names the wire point with set `set` on
structure `structure`. Spans are between consecutive points.

`Stringing` is tagged by `kind` (its `temperature` is always given in
files; a section made in the app starts at
`ohl_line::DEFAULT_STRINGING_TEMPERATURE`, 20 °C since 2026-10-21, 15 °C
before):

| `kind` | Fields | Meaning |
|---|---|---|
| `tension` | `horizontal_tension` (N per wire), `temperature` (°C), `condition` (optional) | in the blocks: one horizontal tension in every span |
| `sag` | `sag` (m), `temperature` (°C), `span` (index, optional), `condition` (optional) | in the blocks: sagged in the ruling span or in span `span` |
| `catenary_constant` | `constant` (m), `temperature` (°C), `condition` (optional) | in the blocks (line file **15**, 2026-11-11, roadmap O22 item 3): H = constant × the bare weight per metre of the cable as strung (`solve::strung_cable(..).weight()`), every span |
| `unstressed_lengths` | `lengths` (m, one per span), `temperature` (°C), `sagged` (optional nested `Stringing`) | clipped in: each span keeps its own unstressed length |

**A point's constant force** (line file **15**, 2026-11-11, roadmap O22
item 7): `LineObject::force_across`, `force_along` (N, the whole
bundle's, default 0, not written when 0; `has_force`, `force_text`):
across the span's chord in plan, + to the right looking ahead in the
section's order; along it, + ahead. `solve::build` adds
`(right·across + ahead·along) / bundle` to the point's node. The keys are
not `across` / `along`: those are a box shape's sizes. A jumper point's
object with one is refused (`Line::validate`). The ruling-span method
leaves point loads out: `solve::point_loads_left_out` flags the section
in every weather case ("NOT ON THE SAFE SIDE: point loads (…) left out by
the ruling-span method — use FE"), weights included. OHL XML: `<object
force_across force_along>`. Validation outputs of `line.section`:
`point_{label}_{x,y,z}_m`, `pull_i_{back,ahead}_{x,y,z}_n`.

`condition` (`StrungAt`: `initial` — the default, not written — `creep`,
`load`; line file **15**, 2026-11-11, roadmap O22 item 3): the condition
the value holds in. A final one is worked back to the initial horizontal
tension by `solve::final_stringing::work_back` (Illinois secant on the
section's own solve in still air at the stringing temperature, the wire
alone; ≤ `WORK_BACK_SOLVES` = 60 solves), called from `solve::memo::prepared`
— whose key then also holds the line's `condition_cases`, `bimetallic`
and `solver` — and kept as `Prepared::worked_back`; the reference, the
strain strings' estimated weights and `clip_lengths` are those of the
initial tension found (`Prepared::as_strung`). `solve::worked_back` gives
`WorkedBack { condition, temperature, target, initial, solves, note }` to
reports (`ohl line`: `solve::final_stringing_notes`; the validation
calculation `line.section`: `stringing_target_n`, `stringing_initial_n`).
`Stringing::since_version_15` decides the version written
(`Line::to_json`: 15 only with a final condition or a catenary constant,
also inside `sagged`; else 14 or older). OHL XML: `<stringing
kind="catenary_constant" constant>` and the attribute `condition`. The
Sections table's condition cell: "tension, after creep", "catenary
constant", …; the section form: three kinds and "at condition".

`LineObject` (`objects.rs`): `kind` (`body` | `clamp` — a clamp holds a
jumper or a spacer, a hinge passing forces only), `clamp_for` (line file
version 16, optional, written only when given: `tap` — a jumper starts
there, on a span point or a jumper point — or `spacer` — an interphase
spacer's end, on a span point only; none: either; `ClampFor`,
`LineObject::takes_tap` / `takes_spacer`; validated: a tap on a spacer
clamp, a spacer end on a tap clamp, a spacer clamp on a jumper point are
refused), `type` (the library type it was taken from; its values are its
own), `weight` (N, whole bundle — or one object's with `per_subconductor`),
`per_subconductor` (line file version 16, optional, written only when
true; decided 2026-11-14: one on each subconductor of a bundle — its
weight, ice and wind counted once per subconductor,
`LineObject::bundle_forces` / `bundle_weight` / `count`, the wind on each
without shielding; drawn on each), its shape flattened (`shape` = `point` | `sphere` (`diameter`) |
`cylinder` (`diameter`, `length`, `axis` along / across / vertical) |
`box` (`along`, `across`, `height`) | `areas` (`wind_area`, `ice_area`)),
`drag`, `clamp_length`, and on a jumper's clamp `hold` — what holds it up,
making it a **support**: `{"strings": {"structure"?, "wire"}}` (the
strings of a structure to a wire point without a set, one or two;
structure default the jumper's `from`) or `{"string": {"point", "length",
"weight"}}` (one tension-only string from a fixed point). Loads in a case (`LineObject::forces`): weight,
the wire's radial ice on its surface (a sphere's shell; a layer on the
other shapes' surfaces), the wind on its iced projected area across the
line, times its drag. A clamp's shape is drawn as given — a cylinder
across the line on a bundle joining its subconductors (drawn only) — and
takes wind and ice as a body's of that shape and size; without a shape
(`point`) it is drawn as a short cylinder along the wire, its
`clamp_length`, and takes no wind nor ice. On a bundle a clamp is drawn
on each subconductor (since 2026-11-14; one across the line joins them
instead), a body on each when `per_subconductor`.

Older files (and OHL XML `<load>`, `<spread_load>`) gave point loads
(`loads`: `legacy::SpanLoad` — `span`, place, `vertical`, `label`, `diameter`,
`drag`, `wind_area`, `ice_area`) and spread loads (`spread_loads`: `legacy::SpreadLoad`,
`span`, `start`, `end`, `load`, `label`): read into a point `L1`, `L2`…
holding a body (a sphere of the diameter, or the given areas; the label
its description), and into two bare points `S1`, `S2`… with a spread
between them; written in the new form.

### Point and spread load library (`.ohlload`)

`ohl-point-spread-loads`, version 2 (`objects::ObjectLibrary`; 2,
2026-11-14: the kinds `tap_clamp` and `spacer_clamp`, and
`per_subconductor` on a body or a clamp — written only by a library that
uses them, else 1): `name` and `[[type]]`s — `id`, `name`,
`description`, `kind` (`body`, `tap_clamp`, `spacer_clamp`, `clamp` —
either use —, `spread`; `TypeKind`), `weight`, the shape as on objects,
`drag`, `clamp_length`, a spread type's `load` (N/m) and
`per_subconductor` (optional: a spread's load on each subconductor, or a
body's or clamp's objects one on each subconductor); sizes, weights, lengths and loads with their
unit (`"600 mm"`, `"70 N"`, `"12.5 N/m"`) or plain SI numbers. Shipped templates (typical values, to check):
`libraries/objects/templates.ohlload`. A project's own types are a project library file
of kind `objects` (`project.ohlload`), over the templates of the same
ids (Sections › Point and spread load types).

### Jumper and JumperClamp (`lib.rs`, `jumper.rs`)

| Field | Type | Unit | Meaning | References |
|---|---|---|---|---|
| `id` | string | — | unique id | — |
| `description` | string | — | free text | — |
| `cable` | string | — | wire type | `.ohlw` wire type `id` |
| `from`, `to` | `JumperEnd` | — | the two ends (different): a wire point `{"structure", "set"}`, or a tap `{"tap": {"span": {"section", "point"}}}` (a span point) / `{"tap": {"jumper": {"jumper", "point"}}}` (another jumper's point); a tap's point holds a clamp object (a hinge: forces only); a span's section by FE; a jumper on a tap is given by its `length` (or rigid); jumpers hanging on each other in a ring refused; solved after what they hang on (`Line::jumper_order`); their loads keyed `solve::LoadAt::{Clamp, Span, Jumper}`. Version 4 files gave a tap as `from_tap` / `to_tap` beside a placeholder `from` / `to` (read: the tap) | structure id + set, or point labels |
| `length` | f64? | m | cut length at `temperature` | — |
| `sag` | f64? | m | or: sag below the chord in still air (no supports) | — |
| `tension` | f64? | N | or (2026-10-25, line file version 10): a riser — the pull it is tensioned to per subconductor at its higher end (`from` when level) in still air at `temperature`; dead-ended between two wire points (no tap, no helping strings, validated); cut from it in its design case (`jumper::riser::design_length`, kept with the sag cuts by `design_key`), solved as a taut wire of bars in any direction (`jumper::riser::shape`; a slack bar refused); its end forces go into the structure loads where no section ends at its wire point (`ohl_loads` `case_loads`: the string tops, or the wire point); `jumper::taut_riser` for validation (`jumper.riser`); OHL XML `<jumper tension>`; the jumper window's *tension* choice | — |
| `temperature` | f64 | °C | of `length` / `sag`; left out of a file: 15 °C, as files were written (the program writes it always; new jumpers made in the app: `DEFAULT_STRINGING_TEMPERATURE`, 20 °C, since 2026-10-21) | — |
| `rigid` | bool | — | a tube or bar: no length, sag or supports | — |
| `points` | `[JumperPoint]` | — | labelled points along it — its **supports** among them: a clamp object with a `hold`, placed by a `fraction` (`Jumper::supports` gives those on strings as `JumperClamp`s in order, `Jumper::support` the string from a fixed point as a `JumperSupport`; `set_supports` / `edit_supports` change them); version 4 files gave `support` and `supports` of their own, read into points `S1` and `C1`, `C2`… — (`at`: `JumperPlace` — `fraction` of its length from `from`, `length` along it, m, or `distance`, m horizontally from `from`'s clamp — one of them, `{"length": 3}`; older files giving several: a distance over a length over the fraction), each with its `object` or bare | label unique on the jumper |
| `bending_stiffness` | f64? | N·m² | EI; default estimated from the wire type; 0: hinged | — |
| `stiffness_factor` | f64? | 0–1 | share of the solid-bar EI for the estimate | — |
| `angle_from_deg`, `angle_to_deg` | f64? | ° | exit angle at a section's end clamp from its tension string's line (clamp → top; none: the conductor's axis), turned towards the case's load in the conductor's plane (−90…90) | — |
| `color`, `bundle`, `bundle_spacing`, `bundle_rotation_deg` | optional | — | default: those of the first section through `from` (`Line::jumper_section`) | — |

`JumperClamp` (a view of a support point, not stored): `label` (its
point's), `structure` (optional; default the structure of the jumper's
`from`), `wire` (label of a wire point **without a set**, held by one
string or two from structure points, or by a post insulator), `at` (0–1 of the
jumper's length), `clamp_length` (m, default 0.1, at most 1). A support's
clamp is not a tap; its own weight, ice and wind load the jumper when it
has some (the strings' weight and wind are theirs).

A jumper ends at wire points with sets, usually the end points of two
sections (a dead-end jumper) or a branch end and a through wire (a tap).
It refers to the wire point, not to a section; it takes its defaults from
whichever section passes through `from`.

A solved jumper (`jumper::JumperShape`, not stored) carries
`notes` (2026-12-16: what to know of how it was solved, in words — its
length taken at a change of its number of pieces, within 2 mm of the sag
asked),
`supports` (`JumperSupportShape` per support clamp, its `strings`:
`JumperStringShape`; a **fixed post** has one of them (2026-12-26):
`on_post` (N, line axes, the whole bundle's; none for a string) the force
on the post's top, `force` its part along the post (pushed negative),
`across()` the part across it, no swing),
`end_forces` (on its two clamps, N, the whole bundle's) and, since
2026-11-14, `end_moments` (N·m, line axes): the moment its bending
stiffness puts on a clamp holding it in a direction (`rod::RodShape::
end_moments`, \( (2EI/ℓ)\, e \times d \) from the clamp's energy term);
zero at a hinged end, for a rigid jumper and for one solved as a cable.
Solved as a cable its `end_forces` are the catenary element's exact
forces on its nodes (`ElementState::force_i`, `force_j`; 2026-11-15 —
before, its tension along the first and last of 64 pieces), and
`pivots` (2026-11-15) the pivoting posts its ends are at as they settled
with it (`post::PivotTurn`), and `snap` (2026-11-16, `Option<f64>`, Pa):
a stiff jumper in the wind is solved as the wind rises from still air
(`jumper::rise`: the multiples of `RISE_STEP`, 100 Pa, each from the
shape its path predicts, `rod::Rod::solve_from`; `RodShape::active` the
taut strings to start from), and `snap` is the pressure at which it went
over to another stable shape on the way (none: it kept its shape). A rod
solve never returns an unstable equilibrium (`rod::Rod::stable`,
`least_curvature`). The positions (`Solve::snaps`) and the zone run say
such jumpers per case (`positions::jumper_snap_note`).
Since 2026-11-17 `TapContext::path` (`jumper::WindPath`: `falling_from`,
the case's own pressure, Pa, before the local wind factor; `still_shapes`)
asks a stiff jumper's solve for more (`jumper::solve_jumpers_on`; the
default path: `solve_jumpers` bit for bit): `falling`
(`jumper::Falling`: `NotSolved`, `Same`, `Other(points)`, `Failed(why)`)
its shape as the wind falls from `falling_from` back to the pressure
solved (`jumper::walk`, `rise_and_fall`; `JumperShape::fallen` the jumper
in that shape), `jumps` (Pa, the case's) where its path jumped (a step of
`RISE_MIN_STEP` off its prediction, a snap, or on the clearance runs'
paths one found walking a step again without the predicted move's
allowance), `other_still` (points) a
second stable shape in still air (`jumper::Stiff::lowest`, since
2026-12-17 the lowest after the one of lowest energy, which is the
jumper's shape without wind; before, the shape mirrored;
`OTHER_STILL_APART`; `other_still_apart`; given by the default path too
since 2026-12-17), `still_apart` (m, since 2026-12-17: how far the second
shape lies from the one of lowest energy, in the wind too, whose path
starts in that one); `TapContext::start` (points: a stiff jumper solved
at the case's pressure alone from them, `jumper::solve_jumper_from`). `snap` is the case's pressure
too since then (before: the jumper's, its local wind factor applied).
The clearance runs: `positions::Job::{side, top, fallen_only}` and
`zone::WindState::{top(), fallen_only()}` (still air reached as the wind
falls from a side: the jumpers' other shapes alone, a level of the band);
since 2026-12-14 `WindState::{other_shapes, lifted_only}`, states added
after the solve (`zone::other_shape_states`: a jumper's second still-air
shape, `WindState::in_other_shapes`; the Wire clearances window has since
2026-12-17 both shapes among a still air's wires,
`checks::wires_both_shapes`, and tells a finding of a second one at such a
state, `clearance::Finding::other_shape` saying which of its two wires);
`zone_run::lifted_steps` → `LiftedSteps {states, shapes, jumpers, spans,
failed}`: the 10 Pa steps of the spans the band does not hold,
`zone_arc::Unheld`, their sections alone after `LiftedSteps::trimmed`, or
with the sections of a `context` and their jumpers — the Wire clearances
window's positions after its states, `clearance::Extra {state, focus}`,
each checked for its own wires only), and each case's band about its own
first solve's axis (`SwingArc::bands_about` bounding it about the
span's); `ohl_line::lookups::shapes_indexed` public (the jumpers' swaps
solved with the solved sections looked up by section);
a line solve shared by its key (`positions::solve_key`, the side and
direction left out without wind since 2026-11-17) and the jumpers solved
per key and path (`zone::Solved::{fell, other_still, jumps, notes}`;
`zone::Solved::jumpers` the shapes rising, then the other shapes
falling); `positions::falling_covers`, `jumper_snap_held_note`,
`other_still_notes`; `ohl_clearance::jumper_swaps` (`Swap`,
`swap_pressures`, `cross_swaps` with `Solved`, `jumpers_part`,
`solve_swaps`, `swaps_note`): a jumper whose path jumped between two
solved pressures of a side, or whose shapes there do not lead to each
other, solved every
`SWAP_STEP` (10 Pa) there, its shapes levels of its band (in the zone run
carried by the side's still air reached falling).
A jumper's estimated load on a clamp **fixed to the structure** (a wire
point without strings, a fixed post's top) goes straight into that
clamp's `Support` force (`solve_fe`: `on_fixed`; before 2026-11-14 it was
left out — only clamps on strings took it); the structure loads and the
posts' loads put the jumper's own pull in its place (2026-12-29,
`EndLoads::rests`).

`post::PostLoad` (not stored; `ohl_line::post::post_loads(line, library,
case, shapes)`, 2026-11-14): per fixed post in a weather case, its
`structure`, `label`, first `section` held there (and the point's index),
`base`, `top`, `top_force` (the sections' supports at its top, with the
jumpers on their clamps, plus the jumpers ending there where no section
does and, since 2026-12-26, those passing through its clamp: `on_post`), `own` (its weight and wind at its middle, `post::own_load`, which
the structure loads use too), `clamp_moment` (the jumpers' `end_moments`
there) and `missing` (jumpers there that did not solve). Derived:
`base_moment`, `bending`, `torsion` (not checked), `cantilever`
(bending / length), `tension`, `compression` (the worse of top and base).

### Electrical systems and circuits (`electrical.rs`)

| Entity.field | Type | Unit | Meaning | References |
|---|---|---|---|---|
| `System.id` | string | — | unique id | referred to by `Section.system` |
| `System.name` | string | — | display name | — |
| `System.description` | string | — | free text | — |
| `System.owner` | string | — | who owns it (free text; the phase plan's table of circuits, 2026-10-25) | — |
| `System.number` | string | — | its number in the owner's register (free text; the phase plan's table) | — |
| `System.kind` | `ac` / `dc` | — | default `ac` | — |
| `System.voltage_kv` | f64 | kV | AC: between phases (rms); DC: pole to earth | — |
| `System.highest_voltage_kv` | f64? | kV | highest operating voltage (as `voltage_kv`: AC between phases, DC pole to earth); ≥ the nominal (validated); none: not given — never filled in by the program. Line file **15** (2026-11-11), written only when a system has it or an insulation level (`Line::to_json`, else 14 or older, `BEFORE_SYSTEM_VOLTAGES_VERSION`); OHL XML attribute `highest_voltage_kv` of `<system>`; `Line::system_highest_voltage`. Read by the electric field and the surface gradient: `cross_section::PhaseData::highest_kv`, `electric::circuit_voltage` (given for the run, else this, else the nominal: `VoltageUsed` {`kv`, `source`: `VoltageSource::Given` / `Highest` / `Nominal`}), `electric::voltage_notes` ("voltages used, between phases: …" always; "NOT ON THE SAFE SIDE: nominal voltage used for …" for the circuits at their nominal). Systems table column **max kV**; the Electric field window's grid says the source (`ElectricFieldWindow::voltage_used`) | — |
| `System.insulation_level` | `InsulationLevel`? | — | `low` / `high`; none: high (`System::insulation`). Line file **15** (the same raise); OHL XML attribute `insulation_level`. Read by the internal clearances (2026-11-11): an `[[internal_rule]]` with `insulation` takes only the parts of the systems of that level; no other check of the core reads it. Not in the plugin interface's records (`system-info`, `wire-group`: unchanged, interface 0.3) — a plugin sees it and `highest_voltage_kv` only in the line file JSON it is handed (`export-model`). A plugin's own column of the same name is `System.fields["<plugin>.insulation_level"]`: another key (the table shows it as a plugin column after the table's own). Systems table column **insulation** | — |
| `System.frequency_hz` | f64? | Hz | AC frequency | — |
| `System.current_a` | f64? | A | operating current, rms per phase (DC: per pole), shared by a bundle's subconductors; ≥ 0 (validated); none: not given. Line file **13** (2026-11-04), written only when a system has one (`Line::to_json`, else 12 or older, `BEFORE_CURRENT_VERSION`); OHL XML attribute `current_a` of `<system>`. `Line::section_currents` (per section via its conductor path's system), `Line::system_current`. The default of `ohl_thermal::sections::Current::Line` and of the magnetic field's circuits not given a current (`magnetic::run`, a note says so) | — |
| `System.phases` | `[SystemPhase]` | — | phases (AC) or poles (DC) | — |
| `System.color` | string? | — | colour when wires are drawn by system | — |
| `SystemPhase.label` | string | — | matched with `Section.phase_label` | — |
| `SystemPhase.angle_deg` | f64? | ° | AC phase angle (default evenly spread) | — |
| `SystemPhase.polarity` | i8? | — | DC: +1, −1, 0 (metallic return) | — |
| `SystemPhase.code` | string? | — | line code (dots and dashes) when drawn by system | — |

**Circuits** (`circuits.rs`, line file version 7, 2026-10-21): the
conductor paths that form one circuit, defined by the user.

| Entity.field | Type | Unit | Meaning | References |
|---|---|---|---|---|
| `Circuit.id` | string | — | unique id (`--circuits` takes it or the name) | — |
| `Circuit.name` | string | — | unique, no spaces around it | given by its members' `Section.circuit_name` |
| `Circuit.system` | string? | — | the system its conductor paths are of (none: not said) | `System.id` (validated) |
| `Circuit.description` | string | — | free text | — |

Its **members** are the conductor paths whose sections give its name
(`Line::circuit_members`): stored on the sections, so splits, joins and
renames of sections need nothing else. Rules (decided 2026-10-21:
circuits follow the physical connections; `Line::circuit_conflicts`,
refused by `Line::check_circuit_change` when a change brings a new one,
noted when a file has one): a conductor path in one circuit; one
conductor path per (system, phase label) in a circuit — two of one phase
not connected are two circuits; a member of the circuit's system. No
merge: two circuits become one only by a connection (the jumper window's
choice of the name that stays). An empty circuit is allowed (noted,
`Line::circuit_notes`). Operations on a copy of the line:
`add_circuit`, `rename_circuit` (members follow; another circuit's name
refused), `delete_circuit` (members in none), `assign_to_circuit` (whole
conductor paths); `ohl_session::line_circuits_change` makes one command
(the `circuits` settings row and the sections changed).
`Line::circuit_names_for` resolves `--circuits` / `--circuit` (id or
name; unknown refused). Files without `circuits`: `Line::adopt_circuits`
(in `read_older`, on every read and in the session) gives every name
found on sections and on no circuit a circuit, its id the name (`-2`…
when taken), no system — the sections unchanged, so everything grouped by
circuit gives the same results.

Derived, never stored:

- **Conductor paths** (`conductor_paths`): sections joined by jumpers or
  by sharing an attachment point. A path carries one phase of one system
  (`Line::section_phases`); contradicting assignments are errors.
- **Conductor paths with a direction** (`circuits`): a conductor path — its
  starts are the ends listed in `circuit_starts`, else it runs along the
  line from the end that comes first. `Circuit { sections, jumpers,
  starts, ends, chosen, order }`; `directions` gives each section's and
  jumper's direction in its conductor path.
- **Potential**: a section's nominal voltage and voltage to earth, from
  which `Potential::between` gives the voltage between two conductors
  (used by clearance rules).

### Cross-sections and line parameters (`ohl-electrical`, derived)

Derived from the line solved in one weather case, never stored (roadmap
O18, 2026-10-27; built, in active development, not approved yet). The
**cross-section** is the record every electrical calculation shares —
the line parameters now; the load flow, the fields and noise and the
plugins later (a plugin extension point comes with the hvlbuzz step; the
plugin interface is unchanged so far). It is `serde::Serialize`, so it can
be written as JSON and passed on as it is.

| Entity.field | Type | Unit | Meaning |
|---|---|---|---|
| `LineSpan.from`, `.to` | string | — | a **span of the line**: two structures next to each other, `from` first along the line (`line_spans`; off the alignments, as most sections between them are drawn, 2026-10-29) |
| `LineSpan.wires` | `[(usize, usize)]` | — | every wire between them: (index in `Line.sections`, span index in its section) |
| `CrossSection.station` | `Station` | — | `from`, `to`, `span_length` (horizontal, m), `at`: `Mean(MeanHeight)` (the span's mean) or `Fraction(f)` (at f × span length from `from`) |
| `CrossSection.ground` | `Ground` | — | `elevation` (m, on the axis at the station; the span's middle for a mean), `slope_across` (rise per m to the right; 0 without terrain), `soil_resistivity_ohm_m`, `soil_resistivity_assumed` |
| `CrossSection.wires` | `[CrossWire]` | — | the line's conductors and earth wires there |
| `CrossSection.other_lines` | `[OtherLineWire]` | — | other lines' wires in the corridor (`line` name, `wire`): **extension point, empty today**; the calculations take them like the line's own |
| `CrossSection.notes` | `[string]` | — | what was assumed or left out |
| `CrossWire.section`, `.span` | string, usize | — | its section and span (0 = first) |
| `CrossWire.offset` | f64 | m | across the line from the span's axis (structure to structure in plan), **positive to the right looking ahead** |
| `CrossWire.height` | f64 | m | above the ground under it |
| `CrossWire.elevation` | f64 | m | absolute |
| `CrossWire.bundle` | `BundleData` | — | `count`, `spacing` (m), `rotation_deg` (as `Section.bundle*`) |
| `CrossWire.wire` | `WireData` | — | `cable` (id), `diameter` (m), `gmr` (m, `None`: not given), `resistance` (Ω/m at `temperature_c`, AC; the DC one with `resistance_is_dc` when no AC is given), `temperature_c` (the weather case's) |
| `CrossWire.phase` | `PhaseData?` | — | `system`, `index` (its place in the system), `label`, `circuit` (name, empty: none), `kind`, `voltage_kv`, `frequency_hz`, `angle_deg`; `None`: earthed (earth wire, OPGW) |

Where the wires are: `cross_section_at` (a station: each solved wire where
it crosses the plane square to the axis) or `span_cross_sections` (each
span's mean by `MeanHeight`). The ground: a terrain when given, else
straight between the structures' feet and level across.

**Line parameters** (`parameters::line_parameters`, `ohl_electrical::run`):
per span `SpanMatrices` (one per AC frequency: `phases` as `PhaseKey`
{circuit, system, index}, `sections`, `z` Ω/m complex, `c` F/m, the
earth wires reduced out); per circuit (`CircuitKey` {circuit name,
system}) `CircuitParameters` {`frequency_hz`, `phases`, `angles`,
`stretches` (consecutive spans with the same sections: `sections`,
`from`, `to`, `spans`, `totals`), `total`}; `Totals` {`length` m
(horizontal), `wire_length` m, `z` Ω, `c` F} (`per_km`: per kilometre of
wire; `sequence`) — since 2026-11-11 the sums are over the wires' own
length: `cross_section::CrossWire::length` (along the solved wire
between its clamps, plus the stretch along the axis between a clamp and
its structure; never below `Station::span_length`), per span the mean of
the circuit's phases (`parameters::wires_length`; a `Coupling`: of both
circuits', its `wire_length` beside `length`); `report::Row::wire_km`
beside `length_km` (the totals: per km × `wire_km`), the parameters CSV
ends with a new column `wire_length_km`; `report::Row::zero` R0, X0 and
`zero_b` B0 (2027-01-01: none for a coupling, an empty cell in the CSV;
before, 0); every result carries
`parameters::WIRE_LENGTH_NOTE`; `Sequence` (z1, z2, z0 and c1, c0 as built;
the ideally transposed z1, z0, c1, c0, b1, b0; `unbalance`); `Coupling`
between circuits of one frequency sharing spans (`length`, `z`, `c`,
`z0m`). Methods: [Line parameters](../theory/line-parameters.md).

**Electric field** (`electric::run`, roadmap O18 step 5, 2026-10-29;
derived, never stored). Inputs `electric::Settings`: `model`,
`voltages` [`CircuitVoltage` {`circuit`, `kv` between phases; 0:
voltage-free}], `height`, `width`, `step`, `stations`, `points`,
`limit_kv_m`, `ground_radius` (m, the plane under a point fitted over
it), `ground_model` (`Tiled(TiledFloor {fine, coarse, fine_along,
fine_margin, reach})`, the default since 2026-10-29: a conducting floor
of tiles around each profile, group of points and cut; or `Plane`;
`Floor::solve` / `Floor::field` in a `Frame` for cuts computed later,
`Floor::under` along a volume's path), `cut_tile`, `volume_tile` (m, 8
by default: the tiles under cuts and volumes),
`jumpers`, `piece_length`, `cuts`, `volumes`, `levels` (kV/m).
Results `ElectricField`: `charges` [`WireCharge` {`section`, `from`,
`to`, `frequency_hz`, `kv` to earth, `nc_per_m`}], `profiles`
[`electric::Profile` {`from`, `to`, `at`, `points`, `max_kv_m`,
`max_offset`, `ground_departure` (m: the terrain off the plane under the
largest value within three ground radii), `tiles` (with the tiled
floor)}], `points` [`electric::FieldPoint` {…, `e_kv_m`,
`margin_kv_m`}], `cuts`, `volumes` (the magnetic field's `FieldCut`,
`FieldVolume`, values in kV/m), `notes`. `Sources.ground` is
`Send`-safe since 2026-10-29 (`dyn Fn + Sync`: the field's points run on
all cores). `electric::run_keeping` also returns the 3D model's
`Charges3d` (with the structures' steel of `Settings.steel`
[`SteelMember` {`structure`, `points`, `radius`}] in pieces, 2026-10-31;
the field at a point later: `Charges3d::field` with
`GroundPlane::fitted` over `ground_radius`, on the terrain or else
`electric::feet_ground`), `electric::csv` the results as CSV (`kind`
profile / point / cut, …, `e_kv_m`, `limit_kv_m`, `margin_kv_m`, `label`
and, since 2027-01-01, `status`).
OHL-Design's Electric field window (2026-10-29) draws its cuts and
surfaces on the layer `scene::Layer::ElectricField` (*Electric field
(isolines, surfaces)*, `field_overlay::Overlay`, as the magnetic
field's); its inputs are the project setting `app.electric_field.<project
line>` (below). Methods: [Electric field](../theory/electric-field.md).

**Conductor surface gradient** (`surface_gradient::run`, roadmap O18
item 7, 2026-11-04; 2D only; derived, never stored except with a saved
Electric field run). Inputs `surface_gradient::Settings`: `voltages`
[`CircuitVoltage`] (as the electric field's), `stations` [`StationSpec`]
(empty: every span), `ends` (bool, default true: also each span's two
ends, the first cross-section every wire reaches), `charges` (line
charges per subconductor, `CHARGES` 8), `points` (evaluation points round
each, `POINTS` 360). Results `SurfaceGradients` {`charges`, `points`,
`cuts` [`GradientCut` {`from`, `to`, `at` (m), `place` (`lowest`,
`start`, `end`, `given`), `bundles` [`BundleGradient` {`section`,
`circuit` (empty: an earth wire), `phase`, `kv` to earth, `count`,
`diameter` (m), `subconductors` [`SubconductorGradient` {`offset`,
`height` (m), `max_kv_cm`, `angle_deg`, `mean_kv_cm`}],
`average_max_kv_cm`, `max_kv_cm`, `markt_mengele_kv_cm`}],
`no_value` (string; absent: there are values; since 2027-01-01: why there
are none, the wires in the ground; `bundles` is then empty),
`potential_error` (share of the largest voltage)}], `notes`}; kV/cm rms.
The solver alone: `surface_gradient::solve` (cylinders
[`Cylinder` {`y`, `z`, `radius`, `volts`}], charges per cylinder,
ground or free space, placement — `PLACEMENT` 0.3 r) → `Solution`
(`potential`, `field`, `surface_field`, `charge`, `potential_error`),
`surface_gradient::surface_gradient`, `markt_mengele`;
`surface_gradient::csv` one row per subconductor, `NOT CHECKED` in the
places of the values where there are none, then the notes (`# …`). OHL-Design keeps the
option in the Electric field window's project setting (`gradient`,
absent: on) and the results in a saved run's `results.gradient`. CLI
`ohl electrical gradient`. Validation calculations
`electrical.surface_gradient_2d`, `electrical.cylinder_gradient`.
Methods: [Conductor surface gradient](../theory/surface-gradient.md).

**Magnetic field** (`magnetic::run`, roadmap O18 step 4, 2026-10-27;
derived, never stored — the window's inputs live in the window for the
session only). Inputs `Settings`: `model` (`three_d` / `two_d`),
`heights_2d` (`station` / `mean`), `currents` [`CircuitCurrent` {`circuit`
(name, system id or `*`), `amps` A rms, `reverse` (load flow against the
line)}], `earth_wires` (induced currents on), `height`, `width`, `step`
(m), `stations` [`StationSpec` {`from`, `to`, `fraction` (none: the
lowest point)}], `grids` [(from, to)], `points` [`GivenPoint` {`name`,
`x`, `y`, `z`? or `height`?}] (read by `parse_points` from a CSV with a
header `x`, `y`, `z`|`height`, `name`), `limit_ut` (optional, µT; none
built in); since 2026-10-29 `ends` [`EndCurrent` {`circuit`, `structure`, `amps`?
(into the line; none: the rest)}] (a circuit given so: every section's
current by Kirchhoff's current law, `circuit_ends` lists the end
points); since 2026-11-11 (both optional when read, `#[serde(default)]`)
`phase_currents` [`PhaseCurrent` {`circuit`, `phase` (its label),
`amps`, `angle_deg`}] — a circuit named takes every phase from them
(all needed; not with `ends`; `Currents::take_phases`, its net current
in the notes, `CurrentUsed::source` = `PER_PHASE_SOURCE` and `amps` the
largest phase's) — and `earth_currents` [`EarthCurrent` {`section`,
`amps`, `angle_deg`, `frequency_hz`?}] — an earth wire's current typed
in every span (`Currents::take_earth`; a given current to the earth
wires computed beside it, `earth_terms`; refused with `towers`); a
result with a balanced circuit carries `magnetic::BALANCED_NOTE`, `jumpers` (the jumpers carry their phase's current,
3D; default on), `towers` (with `earth_wires`: the earth wires as a
network through the structures' earthing, their currents as paths),
`grid_step` (m; none: `step`),
`piece_length` (m; none: the solver's pieces), `modelled_within` (m; none:
the whole line — cuts and volumes only), `cuts` [`CutSpec` {`at`:
`CutAt` (2026-10-31, "cuts are made on the alignment": `Station`
{`alignment`, `station` m} — the plane perpendicular to the alignment
there, at an angle point along the bisector, `ohl_line::route::plane_at`,
the cross-section panels' own placement — or `InSpan` {`from`, `to`,
`fraction`? (none: the lowest point)}, converted by the run to the
alignment station of that place, `Line::span_station`), `width`,
`above`, `step`, `label`? (2026-10-31: carried to the result, e.g. a
plugin's building; `CutSpec` has a `Default` for struct update
syntax)}], `volumes` [`VolumeSpec` {`from`,
`to`, `width`, `above`, `step`}], `levels` (µT, ascending; display
only). `thermal_currents` gives the circuits' thermal ratings (the
least over a circuit's sections, each in every way it is rated, of bundle ×
ampacity, in an ambient case and at a temperature given). A circuit given no current takes its
system's operating current (`System.current_a`, 2026-11-04; a note says
so), else 0 A. Results `MagneticField`: `currents`
[`CurrentUsed`], `earth_wires` [`EarthWireCurrent` {`section`, `from`,
`to`, `frequency_hz`, `amps`, `angle_deg`}], `profiles` [`Profile`
{`from`, `to`, `at` m, `span_length`, `along_line` m, `points`, `max_ut`,
`max_offset`, `limit` (`LimitExtent` {`left`, `right`, `beyond`}),
`reach` m, `warnings`}], `grids` [`FieldGrid` {…, `deviation` per level}],
`towers` [`TowerCurrent` {`structure`, `frequency_hz`, `amps`,
`angle_deg`, `resistance_ohm`, `assumed`}] (2026-10-29),
`cuts` [`FieldCut` {`label`?, `alignment`, `station` (where it was
placed), `angle_point`, `from`, `to` (the span its plane crosses at the
axis), `at` (where it crosses the span's chord, m from `from`), `values`: `field_views::CutValues`
{`cut`: `VerticalCut` {`origin`, `right`, `left`, `right_offset`,
`bottom`, `top`, `step`}, `offsets`, `elevations`, `ground` per column,
`values` µT row by row}, `pieces`, `left_out`}], `volumes` [`FieldVolume`
{`from`, `to` (the run's first and last structure: grids and volumes
take a run of spans following each other, 2026-10-29), `values`:
`VolumeValues` {`bounds`: `VolumeBox` {`path`: `field_views::Path`
(points x, y, ground; mitred offsets at its angles), `width`, `bottom`,
`top`, `step`},
`surfaces` [(level, `contour::Mesh` {`vertices`, `triangles`})],
`deviation` per level, `computed`, `full`, `above` per level, `left_out`
per level (thin short pieces of surface left out, 2026-10-31),
`elsewhere` (coarse cells lying wholly in a volume computed before, left
to it: `volume_beside`, 2026-11-10; absent in older saved runs: 0)}, `pieces`,
`left_out`, `label`? (2026-11-25: what the volume is beside its span when
it is not the line's own field — `"every line near solved together"`, the
electric field's second surfaces on an offline working set's file;
absent: the line's own)}], `pieces` (`Pieces` {`count`, `longest`, `off_wire`,
`interpolation`}), a `Deviation` being {`points`, `median`, `p90`, `max`}
(relative to the level, or to the whole line's field for `left_out`);
`run_keeping` returns the 3D model's wires too (`Wires3d`: `field`,
`field_block`, `within` (by a `Path` and a width), `segments`); the
inputs' `Sources` carry the solved `jumpers` (2026-10-29); `seconds_per_piece_point` the
speed measured here, `refine` the shorter pieces, `obj` the surfaces as
Wavefront OBJ; `points`, each a
`FieldPoint` {`name`, `x`, `y`, `z`, `offset` (to the right of the span's
axis), `height` (above the ground), `b_ut` (rms of the vector), `major_ut`
(the cycle's largest), `margin_ut` (limit − B)}, `notes`; `csv` writes
them (since 2026-10-31 a last column `label`, a cut's label on its rows;
the electric field's CSV the same; since 2027-01-01 `label` is the last but
one and the last is `status`: `pass`, `fail`, `not all checked`, `not
checked` or empty, `ohl_clearance::written::status_at_most`; of a cut only
the points around the run's height are ever `fail`, none is `pass`; the
cells of a value over its limit by `ohl_document::limit::cells`). Methods: [Magnetic field](../theory/magnetic-field.md).

**Thermal rating at a current** (`ohl_thermal`, 2026-11-04):
`sections::section_temperatures(line, library, method, ambient,
Current::{Line | Given(A)}, only)` → `[SectionHeat {section, cable,
bundle, current: Result<A per phase, why>, cases: [Result<HeatBalance,
why>] per ambient case}]` (the subconductor's steady temperature at
current / bundle; earthed sections none; `hottest()`, `in_case(k)`);
`limit::clearance_at(line, library, base, rules, targets, [(section,
°C)], budget, progress)` → `[SectionCheck {section, cable, temperature,
result: Result<Option<Governing>, why>}]` (the least margin over the
requirements, met or not; `passes()`), the same solve and check as
`limit::clearance_limits_of`. `Governing` gained `target` (the point on
the ground or the point cloud), `margin()`, `met()`. Not stored: the
window's results and the CLI's CSV (`ohl thermal clearance-check`:
`section, cable, current_a, bundle, temperature_c, ambient_case, status
(pass / fail / no_current / not_checked / error), rule, span, measure,
clearance_m, required_m, margin_m`). Since 2026-12-24 `SectionLimit` and
`SectionCheck` carry `not_checked` (`NotChecked`, below), `Limit` has
`NotChecked` (nothing of the section checked) and the CSVs the status
`not_checked`. Since 2026-12-31 `SectionHeat` and `SectionLimit` carry `wires`
([`RatedAs` {`wire`, `set`, `under`}]: every way the section is rated, one per
parameter set of its own routes) and the three `under` (whose the values are, "route B's parameters";
none where there is one way); `sections::rated_as(line)` gives the ways,
`conductors_of(library, ways)` their conductors.

**What a check did not check** (`ohl_clearance::not_checked`, 2026-12-24;
in memory, in no file): `NotChecked` {`entries`: [`Entry` {`rule` (empty:
not of one rule), `why`, `spans`: [`SpanWithout` {`section` (or
`jumper:<id>`), `span` (from 0), `length` (m, in plan, without ground),
`share` (0–1 of the wire), `at` (a point there), `beside` (`Beside`
{`needed`, `there`}, m, 2026-12-26)}]}]}; `why` is `Why`:
`GroundMissing` (the `spans`), `GroundEnds` and `ScanEnds` (2026-12-26:
the ground, or the point cloud, ends `beside` the `spans`), `NoGround`, `NoSurface(name)`,
`NoCase([names])`, `NoCasePair(a, b)`, `NoPoints`, `NoClass`,
`NoOtherLine`, `Other(words)`. `notes()` one per rule and reason,
beginning with `MARK` ("NOT CHECKED, NOT ON THE SAFE SIDE"), `rows()` one
per span or rule, `summary()` the count, `merge()` over weather cases (a
span once, its longest part). Carried by `ZoneCheckResult::not_checked`,
the wire clearances' report and the thermal results; the checks that have
notes only (tensions, strings, internal clearances, ice shedding,
lightning) begin such a note with the same mark, and
`not_checked::left_out(notes)` counts them. The span's exported CSV rows
of `ohl zones` have the status `not checked`. The commands' exit status:
`ohl-cli`'s `verdict::Verdict` (0 kept, 1 broken, 3 not all checked; 2 an
error). Where a cloud has no points: `ohl_terrain::scan` (`Scanned`, cells
of 2 m with points; `Gaps`, those in squares of 8 m without any, 128 bytes
per tile of 64 m with one), from `PointSource::gaps(area, noise, budget)`
and `visit_and_gaps` (with the points, LAS tiles read once).

<a id="field-results-json"></a>**Field results JSON** (2026-10-31;
derived, written by `ohl electrical magnetic|electric|fields --json` and
handed to a field-presets plugin's `report`). A run's results are a
**set** (`ohl_electrical::field_results::set_json`; **Decision:** "Ok for 1
but keep it clean"): `{"format": "ohl-field-results-set", "version": 1,
"case": {"name", "temperature_c"}, "fields": [<one document per field
computed, magnetic first>]}` — one document from `magnetic` or
`electric`, two from `fields`. Each document is `ohl-field-results`
**version 2** (`magnetic_value`, `electric_value`; version 1 had no
alignment on a cut): `{"format": "ohl-field-results", "version": 2,
"quantity": "B" | "E", "unit": "µT" | "kV/m", "model": "three_d" |
"two_d", "case": {"name", "temperature_c"}, "settings": <the run's
Settings without stations, grids, points, cuts, volumes>, "limit",
"cuts": [{"label", "alignment", "station", "angle_point", "from", "to",
"at", "quantity", "unit", "plane": {"origin": [x, y], "right": [dx,
dy]}, "offsets", "elevations", "ground" (per column, null: none known),
"values" (row by row, every point, also under the ground), "isolines":
[{"level", "lines": [[[offset, elevation], …], …]}] (the settings'
levels, `CutValues::isolines`: cut at the ground)}], "points": [{"name",
"x", "y", "z", "offset", "height", "value", "major" (B only),
"margin"}], "notes"}`. Nothing is computed for it: the results as they
are (a value in the CSV is the same to its 5 decimals).

**A cut's document** (`ohl-field-cut` version 1, 2026-11-02;
`ohl_electrical::field_results::split_set`, for a plugin's
`report-cut`): `{"format": "ohl-field-cut", "version": 1, "case",
"line" (the line's name), "label", "alignment", "station",
"angle_point", "from", "to", "at", "plane", "fields": [{"quantity",
"unit", "limit", "offsets", "elevations", "ground", "values",
"isolines"}, …] (each field computed, magnetic first), "points":
[[offset, elevation, class], …] (the plan's classes within its band),
"sections": [{"kind": "tin", "name", "lines": [[[offset, elevation],
…], …]} | {"kind": "dxf", "name", "marks": [[offset, elevation, layer,
"#rrggbb"], …]}]}`; the set handed to `report` keeps each cut without
its grids, `"span": [first, last offset]` in their place.

<a id="field-plan-template"></a>**Field plan template** (`.ohlfp`,
format `ohl-field-plan` version 1, 2026-11-02; source, a project library
kind `field-plans`; `ohl_electrical::field_plan::FieldPlan`, unknown
keys refused): `name`; `[title]` `lines` (`{line}`, `{cut}`, `{field}`,
`{case}` replaced), `logo = [{ file, width }]` (SVG, PNG or JPEG on this
computer, a relative path from the plan's folder; width a length,
default 40 mm; embedded as a data URI when handed to a plugin);
`[cut]` `classes = [{ class, colour }]`, `band` (length, default 1 m),
`background` (`none` | `tin` | `dxf`), `surface` (tin: a project
surface; empty: the field's ground), `drawing` (dxf: a project
background drawing), `layers` (dxf: only these); `[magnetic]`
`limit_ut`, `level = [{ value, colour, width (px, 1.6), label }]`;
`[electric]` `limit_kv_m`, `level`; `[wires]` `phase`, `earth`
(`#rrggbb`); `[weather]` `case` (every wire), `earth_wires` (the wires
of no system), `systems = { ID = CASE }` (per electrical system) — case
names of the run's weather file. Its levels are added to the run's, its
limits taken where none is given; the template (`TEMPLATE`) carries the
Swiss NISV limits (1 µT, 5 kV/m; decided 2026-11-02) as an example to
replace.

**The building-cuts plugin's files** (`plugins/examples/building-cuts`,
2026-10-31; derived, written by its `report` into `--out` from one run's
set; `Q` = `B` or `E`, unit columns `uT` / `kV_m`; a field not run has
no columns and no files): `buildings.csv` (`id, points, area_m2,
centroid_x, centroid_y, ground_z, eaves_z, roof_z, floors, span,
alignment, station_from_m, station_to_m, axis_distance_m,
conductor_distance_m, cuts`, then per field `max_section_Q_…,
max_places_Q_…` [B: `max_places_B_major_uT`] [with a limit: `limit_Q_…,
margin_Q_…`]), `points.csv` (`name, building, floor, place, x, y, z,
height_m`, then per field `Q_…` [B: `B_major_uT`] [`margin_Q_…`]),
`cut-LABEL-Q.csv` (`offset_m, elevation_m, ground_m, Q_…,
below_ground`), `cut-LABEL-Q.svg` (one drawing per cut and field; with
a field plan its title lines and logos, levels' colours, points, TIN or
drawing crossings and wire colours),
`notes.txt`, `buildings.geojson` (features `kind` = `building` (Polygon,
its summary as properties), `cut` (LineString, with its `alignment` and
`station`), `place` (Point)), `buildings.dxf` (R12, optional). Its
presets carry two kinds of **notes** the report reads back: `building
ID: points N; area A m²; centroid X Y; ground Z m; eaves Z m; roof Z m;
floors N; span FROM–TO; alignment ID; stations T0 T1 m; axis D m;
conductor D m` (stations along the alignment) and `cut LABEL: wire NAME
OFFSET Z[ earth]; …` (NAME the circuit and phase, else the section;
fields split at `; `).

### Display and criteria

| Entity.field | Type | Unit | Meaning |
|---|---|---|---|
| `Display.phase_colors` | map phase label → `#rrggbb` | — | wire colours by `phase_label` |
| `Display.ahead_deg` | f64 | °, 0–360 | the angle meaning ahead for plan angles around a structure (clockwise convention, display only) |
| `CreepStretch.creep_case` | string? | — | weather case name for the final after creep |
| `CreepStretch.load_cases` | `[string]` | — | weather case names for the final after load (the heaviest wins) |
| `BimetallicModel.behavior` | enum | — | bird cage or compression (default) |
| `BimetallicModel.max_virtual_compression` | stress? | Pa | compression limit |

### Staking table (`staking.rs`, computed, not stored)

`ohl_line::staking::staking(line, types, ground)` (2026-11-14) reads the
line, optionally the structure library (for the feet) and a ground
height function (easting, northing → elevation) and gives a `Staking`:

| Entity.field | Type | Unit | Meaning |
|---|---|---|---|
| `StakingRow.alignment`, `.structure`, `.structure_type`, `.extension` | string, string, string?, string? | — | per structure and alignment (`AlignmentView::stations`), in station order; on no alignment: alignment empty, listed last |
| `StakingRow.station`, `.offset` | f64? | m | along and from the alignment (offset positive right); the station as shown (with the alignment's start station and equations, O35); none off every alignment; below 10⁻⁶ written 0 |
| `StakingRow.line_angle_deg` | f64 | ° | positive turning right; 0 at the ends and off the run |
| `StakingRow.back_span`, `.ahead_span` | f64? | m | horizontal, along the alignment's run (`Station::ahead_span`) |
| `StakingRow.position`, `.ground`, `.height_adjust` | point, f64?, f64 | m | the structure's centre as placed, the ground there, its height adjustment; `above_ground()` = z − ground |
| `StakingRow.bearing_deg` | f64 | ° | its ahead axis clockwise from grid north (`bearing_ahead`: −orientation, 0–360) |
| `StakingFoot.structure`, `.joint`, `.leg` | string | — | a supported joint of the type with the extension (`StructureType::extended`); leg A–D by quarter (`extensions::LEGS`), empty on an axis |
| `StakingFoot.local`, `.position`, `.ground` | [f64; 2], point, f64? | m | its offset (right, ahead), where it is (`links::feet`, `to_global`, the extension's lift), the ground there |
| `Staking.notes` | `[string]` | — | the CRS and height datum, structures on no alignment, without ground, without feet |

`Staking::csv`, `feet_csv`, `text`; serialised as JSON by `ohl staking
--json`. Read by Project › Structures › Staking table… (`crate::staking` in the
app, the model's line, types and ground) and `ohl staking`.

### Reports (`ohl-reports`, `ohl-document`, computed, not stored)

`ohl_reports::summary::summary(inputs, options, run)`,
`ohl_reports::criteria::document(inputs, title, date)` and
`ohl_reports::heights::heights(line, ids, ground, limit, source)`
(2026-12-12, roadmap O34 part 1) and `ohl_reports::clearances::document(inputs,
title, date)` (part 2: a zone check's result, `clearances::Inputs { line,
result, measure, classes, source }`) read the line as it is, one solved
weather case (`summary::CaseShapes`: the case and its `SectionShape`s,
the model's own or solved for the report) and the ground (`Ground`: a
`Terrain` and where it comes from), and change nothing; no file format,
no session change. Every report is an `ohl_document::Document` (title,
kind, date, blocks: headings, paragraphs, notes, lists, `Table`s with
flagged rows, preformatted text, and since part 2 `Block::Figure { svg,
caption }` — an `<svg>` the program makes, written into the page as it is)
written as one HTML page by `Document::html` — the printable page the stringing charts share
(`ohl_document::{head, list, esc, STYLE, WARNING}`). Their points and
lines are `ohl_reports::gis::ReportLayer`s (an `ohl_io::gis::Layer` and
its flagged features), written by `gis::kml` (WGS84, from the line's
`crs`) and `gis::shapefiles` (zipped, the line's coordinates, `.prj` for
an EPSG system).

| Entity.field | Type | Unit | Meaning |
|---|---|---|---|
| `SummaryOptions.sagging`, `.wire_lengths` | bool | — | the sections' sagging data (`chart::section_chart` at the stringing temperature, in the blocks: the Sagging panel) and cut lengths (`solve::clip_lengths`, or the lengths given: the bill of materials') |
| `LineSummary.case` | (string, string)? | — | the weather case of the spans' points and its summary |
| `LineSummary.ground` | string? | — | where the ground comes from |
| `LineSummary.statistics` | `[(string, string)]` | — | what, value |
| `LineSummary.structures` | `[StructureRow]` | m | `id`, `structure_type`, `extension`, `position` (the base), `ground` (under the centre), `routes` |
| `LineSummary.spans` | `[SpanRow]` | m, N | per span `section`, `span` (1 = first), `from`, `to`, `circuit`, `phase`, `state` (`Calculation::label`), `attachments` (the clamps as solved), `mid`, `low` (`SpanShape::mid_point`, `low_point`), `ground` (under back, ahead, mid, low), `sag`, `horizontal_tension`, `max_tension`, `wire` (the solved points) |
| `LineSummary.sections` | `[SectionRow]` | — | `id`, `circuit`, `phase`, `wire`, `role`, `bundle`, `from`, `to`, `spans`, `state`, `stringing` (words), `temperature` (°C), `ruling_span` (m), `sagging` (per span `SagRow { from, to, span, sag, horizontal_tension, catenary_constant, waves }`, or why not), `warnings`, `length` (`WireLength { spans, temperature, method, per_wire, total }`, or why not) |
| `LineSummary.not_solved` | `[(string, string)]` | — | sections not solved in the case, why |
| `LineSummary.solve_notes` | `[string]` | — | what the wires' solve leaves out or says of itself in the case, of the sections taken |
| `LineSummary.circuits` | `[CircuitRow]` | kV | `name`, `system`, `voltage_kv`, `sections`, `description` |
| `LineSummary.cables` | `[(string, string, f64, usize)]` | m | wire type, role, cut length of all wires, sections |
| `LineSummary.stopped` | bool | — | stopped before every section was made |
| `criteria::Inputs` | — | — | `line`, `weather` (cases), `weather_source`, `rule_files` (`CriteriaFile { label, path }`), `load_cases` (path) |
| `Heights.limit` | f64? | m | the height limit given (none: not checked) |
| `Heights.limit_source` | string | — | where the limit comes from |
| `HeightRow.top` | f64 | m | the highest point modelled (`heights::top_of`: points, members, wire points; none: the base) |
| `HeightRow.height` | f64 | m | `top` above the lower of the base and the ground under the centre |
| `HeightRow.above` | bool? | — | above the limit (none: no limit) |
| `Heights.wires` | `[WireRow]` | m | part 2 (`heights::add_wires(h, line, shapes, case, sections, ground)`): per span `section`, `span`, `from`, `to`, `circuit`, `phase`, `point` (the wire at its highest above the ground: at a crossing of the ground's triangles along the solved polyline), `ground`, `height`, `above`; `Heights.wire_case` the weather case (none: not made; `heights::highest_wire_case` the default: the coldest without wind and ice), `Heights.wires_without_ground` spans left out |
| limit from rule files | — | m | `heights::aviation_limit([(file, Aviation)])`: the lowest `[aviation] height_limit` with its file and source in words (the window's typed limit and `--height-limit` override it) |
| `Report` | — | — | one of the four below made: `document`, `table` (the main one), `others` (name, `ohl_document::Sheet::{Held, Long}`: the rows held as text, or since 2026-12-28 each written when it is read, `LongTable` over `Rows { count, flag, cell }`), `layers` (`gis::Layers::{Held, Made}`: held, or made when a file of them is written; none: no points), `verdict`, `flagged`, `not_safe`, `notes` |
| `span_report::WindWeight` | — | m | `rows` per wire point, weather case and `WireCondition`, `structures` (the largest wind span, the least and the largest weight span of each); from `ohl_loads::capacity::each_position`: `PositionSpans { sets, wind, wind_span, weight }`, `WeightSpan { solve, parts, rest, total }`, `SpanPart { section, span, metres }` — the values the structures' usage is made from, not a second calculation; parts + rest = total |
| `departure::AngleRow` | — | degrees | per wire point and solve (case, `Calc`, wind side): `sides` (back, ahead: `Leaving { vertical (below the horizontal +), horizontal (to the right of the line +) }`), `turned` |
| `departure::BlowoutRow` | — | m | per span and solve: `right`, `left` of the alignment with their point (`blowout::row_check` with no width) |
| `structure_loads::Inputs` | — | N | `line`, `loads` (`Last<Loads { cases: [CaseLoads], usage: [CaseUsage], failed, notes }>`: a run of `ohl_loads` as it is), `structures` (none: every one), `source`, `run_here`, `page_each`; per structure `OfStructure { structure, cases: [InCase { case, under, loads, missing, sets }] }`, `under` the parameter set or combination kept (none: each section under its own route's), `ohl_loads`' own (`StructureUsage::under`) |
| `danger_trees::Inputs` | — | m | `line`, `findings`, `sites`, `names` (`ohl_clearance::work_sites`), `drawn` (per site `TreeCut { point, base, wire, outer, position, margin, zone: Zone::{Radial, Rectangle, Fall}, ground }`: its worst point against the wires' positions solved again, by the check itself, `danger_trees::drawn`), `questionable` (`Questionable { point, class, near, distance, why }`, listed) and `questionable_points` (all of them), `params`, `has_ground`, `points`, `cases`, `classes`, `notes`, `source`, `stale`, `unchecked` (the sections a run ended early left out, `gis::Unchecked`) and `sections` (how many it was run on); `danger_trees::Kept { findings, sites, names, classes, unchecked }`: what `Report::with_points` keeps to write the table "points" and the layers from |
| `galloping::Checked` | — | m | a run of the galloping check in one weather case: `case`, `params`, `rows` (`Pair { method, a, b, distance, required, at, axes, rest, ellipses, radii, cut }`, the worst first), `notes`, `safety`, `unchecked`, `not_solved`; the window's own result (`crate::galloping::Report`); `galloping::Inputs { line, cases, source, stale }` |
| `thermal_limit::Inputs` | — | °C, m, A | `line`, `library`, `limits` (`ohl_thermal::limit::SectionLimit`), `drawn` (per limit `Drawn { finding, to_point }`: the clearance that fails just above it with its cross-section, made by `thermal_limit::drawn`), `options`, `base`, `method`, `ambient`, `notes`, `source`, `stale` |
| `usage::Usage` | — | — | `rows` (the governing row of each wire, string and structure), `not_checked`; from `usage::Inputs` (`Last::{None, Failed, Run { result, stale }}` of each check) |
| `alignment_points::AlignmentPoints` | — | m, degrees | per alignment its points: station, distance, position, line angle, bearing, length to the next, structure |
| `material::Material` | — | kg | per structure its `PartTotal`s of `ohl_bom::parts::parts_bill` with where each comes from (`from`), what is `not_counted` there; `totals`, `not_counted` for all; `material::Inputs { line, bill, structures, library, missing, page_each }` |
| `wire_data::WireData` | — | metric | per wire type of the sections taken and their jumpers a `WireSheet`: `fields` (every field of `ohl_cables::Cable`), `derived`, `polynomials`, `curves`, `points`, `source`, `file`, `head` (the file's leading comments); `missing` (not in the library) |
| `clearances::Row` | — | m | per finding (`clearances::findings(result)`: below their rule as the check lists them, then each rule's lowest that keeps it): `drawing` (the number of its cross-section), `below`, `rule`, `span`, `section`, `span_index`, `from`, `to`, `circuit`, `phase`, `case`, `position`, `target`, `found`, `required` (a screen: in plan and its band), `screen`, `count`, `wire`, `target_point`, `drawn` (`ZoneFinding::drawn`) |

**The project's notes** (`.ohlnotes`, version 1, 2026-12-25;
`ohl_reports::project_notes`): TOML, `format = "ohl-project-notes"`,
`version`, `text`; unknown fields refused, a newer version said. In a
project a library file of kind `project-notes`, `notes.ohlnotes`, one per
project line; beside a line file `example.ohlnotes`. Read by the reports
only.

A table of a report (`ohl_document::Table`): `columns`, `rows` (cells and a
`Flag`: `None`, `NotChecked`, `Note(word)`, `Beyond`), `says` (a column of its
own says the flag in words; else the page and the window put a column `Flag`
first). CSV: a last column `flagged` with the flag's word when a row has one
(2026-12-25; before: `yes`).

The curves of a wire (`ohl_reports::wire_curves`: `Curves { lines, rts,
temperature, marked, notes }`, strain in %, tension in kN of one
subconductor) are drawn by the wire library, a span's properties and the
wire data.

GIS layer of the material: `material` (`id`, `type`, `extension`, `routes`,
`parts`, `mass_kg`), a point per structure.

GIS layers: line summary `structures` (`id`, `type`, `extension`,
`ground_m`, `routes`), `attachments` (`end`, `ground_m`, `above_m`),
`mid_points` and `low_points` (`ground_m`, `above_m`; `sag_m`), `spans`
(lines: `sag_m`, `h_tens_n`, `max_tens_n`), each also `section`, `span`,
`from`, `to`, `circuit`, `phase`, `state`, `case`; heights `heights`
(`id`, `type`, `extension`, `ground_m`, `top_m`, `height_m`, `limit_m`,
`above`: `above`, `no` or `unchecked`) and, with the wires, `wire_heights`
(`section`, `span`, `from`, `to`, `circuit`, `phase`, `case`, `ground_m`,
`height_m`, `limit_m`, `above`); clearance report `clearance_points`
(the wire point) and `clearance_marks` (the segment measured), each
`drawing`, `status`, `rule`, `section`, `span`, `from`, `to`, `case`,
`wind`, `target`, `found_m`, `req_m`, `margin_m`. Read by Plans & sheets ›
Reports… (`crate::reports` in the app: the clearance report takes the
Vertical or Radial clearances window's last `ZoneCheckResult`,
`reports::Checks`) and `ohl report` (`clearances` runs `ohl zones`'
check, `zones_run::run_full`).

**Cross-sections of a zone check** (`ohl_clearance::zone_cut`, 2026-12-12,
in memory, not stored): `ZoneCheckResult::cuts: [ZoneCut]` and `cutting`
(the time), made by `run_zone_check` after each calculation's check while
its wires are solved (`zone_cut::cuts`, `zone_cut::wanted`: the first
`MAX_CUTS` = 1000 findings below their rule, then every rule's lowest that
keeps it; after merging the calculations kept in that order). `ZoneCut`:
`finding` (the `ZoneFinding`, unchanged), `below`, `along` (the span's
direction in plan, the plane's normal; `across()` right looking along it;
`uz(p)` a point's across offset and height, `off(p)` its distance along),
`half_width` (15–100 m), `wires` (`CutWire { section, span, at }`: every
span and jumper of the finding's wind position crossing the plane),
`ground` (the rule's surface along the plane, `Terrain::profile` pieces),
`band` (`CutBand { centre, outline, margin }`: the swing band there, a
finding on an arc), `zone_width` (a vertical rule's zone, a screen's band;
none radial). Nothing in a finding changes.

**Cross-sections of the wire clearance check** (`ohl_clearance::wire_cut`,
O34 part 3, 2026-12-12, in memory, not stored): `wire_cut::cut(a, b,
wire_point, target, required, zone_width) -> WireCut` made when a finding
is recorded (the Clearances window: `clearance::Finding::cut:
Option<Box<WireCut>>`, only when it becomes the lowest of its key; the
surroundings added for the worst `MAX_CUTS` per calculation group while
its wires are at hand, the others dropped; `Report::cutting` the time;
`ohl report wires`: `clearance_run::for_report` from `ohl line`'s
envelope and the cases' wires). `WireCut`: `origin` (the wire point found,
on its axis), `along` (the wire's direction in plan there, the plane's
normal; `across()`, `uz(p)`, `off(p)`, `ends()`), `half_width` (15–100 m),
`target`, `other` (`OtherWire { section, span, near: [P3] (its piece
within NEAR = 10 m of the plane), at: Option<P3> (where it crosses it) }`:
a pair's other wire in its own case and wind), `wires` (`CutWire`: the
line's wires crossing the plane in the finding's wind position, added by
`WireIndex::add_wires`), `surroundings`, `swing` (found on the swing arc:
the pair only), `ground` (`add_ground`: the surface along the plane),
`zone_width` (vertical: the rule's band, a screen's band; none radial).

**Views of the internal clearance check** (`ohl_clearance::internal_view`,
O34 part 3, 2026-12-12, in memory, not stored): `internal_view::views(report,
solved, bodies) -> [InternalView]` for `wanted(report)` (the first
`MAX_CUTS` rows below their rule, then each rule's first row when it keeps
it), made while the cases are solved (the Internal clearances window:
`internal_clearances::Report::views`, the wind study's rows' views renamed
with their case and kept only for the rows the final report keeps; `ohl
report internal`: `internal_run::check`). `InternalView`: `row` (the
`InternalRow`, unchanged), `below`, `along` (the line's wire nearest the
part, in plan), `half` (the box's half size, 6–25 m), `members` (the
structure's member pieces clipped to the box, the nearest flagged),
`wires` (the case's spans and jumpers clipped to it, the part's own
flagged; for a `JumperOther` row its other shape too, flagged),
`strings` (top and wire point, clipped); `uz(p)`, `depth(p)`.
The report crate draws them (`ohl_reports::wire_clearances`,
`ohl_reports::internal`, the frame `ohl_reports::figure`), with their GIS
layers `wire_clearance_points|marks` and `internal_points|marks`.

### Stringing charts and pulls (`ohl-construction`, computed, not stored)

`ohl_construction::chart::chart(line, library, ids, options, run)`
(2026-12-12, roadmap O30.1) and `ohl_construction::pull::pull(line,
library, sections, options, cancel)` (O30.2) read the line as it is
(with its weather cases set for the final states) and change nothing; no
file format, no session change. The numbers are the line's own:
`ohl_line::sagging::sagging_table` (in the blocks) and
`ohl_line::solve::solve_section` (as solved, the section's
`calculation.condition` set to the state on a copy).

| Entity.field | Type | Unit | Meaning |
|---|---|---|---|
| `ChartOptions.temperatures` | `[f64]` | °C | the chart's temperatures (`chart::temperatures(from, to, step)`, both ends, at most 401) |
| `ChartOptions.states` | `[ChartState]` | — | `blocks` (initial, in the blocks), `initial`, `creep`, `load` (as solved); `ChartState::{name, key, parse, words, condition}` |
| `ChartOptions.waves` | `[u32; 2]` | — | the two numbers of return waves timed |
| `Chart.blocks` | `InTheBlocks` | — | the line's `solver.blocks` the chart was made with |
| `Chart.stopped` | bool | — | stopped before every section was made |
| `SectionChart.section`, `.circuit`, `.phase`, `.wire` | string | — | the section and what it carries (`pick::wire_of`) |
| `SectionChart.weight` | f64 | N/m | the bare wire's weight per metre as strung (C = H / w) |
| `SectionChart.ruling_span` | f64? | m | √(Σ S³ / Σ S) of `spans` |
| `SectionChart.spans` | `[ChartSpan]` | m | per span `from`, `to` (structures), `span` (horizontal), `rise`, as in the blocks at stringing |
| `SectionChart.states` | `[StateChart]` | — | per state `values`: per temperature, per span `ChartValue { horizontal_tension (N), sag (m), catenary_constant (m), waves: [f64; 2] (s) }`, or why not made; `warnings` |
| `SectionChart.error` | string? | — | why the section was not made at all |
| `PullOptions.sag_temperature`, `.clip_temperature` | f64 | °C | sagged at, clipped in at |
| `Pull.sections`, `.wire`, `.blocks` | `[string]`, string, `InTheBlocks` | — | the pull (`pick::pull_chain`: same conductor path and wire, each section starting where the one before ends) |
| `PullRow.structure`, `.section`, `.point` | string, string, `PullPoint` | — | per structure of the pull in order; `start`, `suspension`, `joint` (written once, "A \| B"), `end` |
| `PullRow.offset` | f64 | m | the Sagging panel's `clip_offset`, positive ahead, along the unstressed wire; 0 at dead-ends |
| `PullRow.span_ahead`, `.tension_ahead`, `.sag_ahead` | f64? | m, N, m | the span ahead at sagging |
| `Pull.total`, `.largest`, `.warnings` | f64, (string, f64)?, `[string]` | m | Σ \|offset\|; the largest in size with its structure; differing tensions, a section clipped in |

`report::{chart_csv, chart_text, chart_html, pull_csv, pull_text,
pull_html}` and `chart_definitions`, `chart_not_safe`,
`pull_definitions`, `pull_not_safe`. Read by Project › Sections ›
Stringing chart… and Clipping offsets of a pull… (`crate::stringing_chart`,
`crate::clipping_offsets` in the app) and `ohl stringing`.

## References and ownership

### How objects point at each other

| From | Field | To | Key |
|---|---|---|---|
| Alignment | `route` | Route | `id` |
| Alignment | `points[]` | AlignmentPoint | `id` |
| AlignmentPoint | `structure` | Structure | `id` |
| Structure | `routes[]` | Route | `id` |
| Structure | `type` | StructureType (`.ohls`) | `id` |
| Structure | `extension` | the type's extension | `name` |
| Structure | `legs{}` | the type's leg extensions (`[[leg_extension]]`) | `name` |
| Structure | `omit[]` / `omit_sets[]` | the type's items | label / set |
| InsulatorString | `top` | StructurePoint or WirePoint of the **same** structure | label |
| InsulatorString | `wire` | WirePoint of the same structure | label |
| InsulatorString, TypeString | `insulator` | InsulatorAssembly (`.ohli`) | `id` |
| Section | `points[]` | WirePoint | structure `id` + `set` |
| Section, Jumper | `cable` | Wire type (`.ohlw`) | `id` |
| Section | `system` | System | `id` |
| Section | `phase_label` | SystemPhase of that system; `Display.phase_colors` | label |
| Jumper | `from`, `to` | WirePoint | structure `id` + `set` |
| Jumper | `from`, `to` (a tap) | SpanPoint (`{section, point}`) or JumperPoint (`{jumper, point}`) holding a clamp | section / jumper `id` + point label |
| Jumper point's `hold` (a support) | `structure`, `wire` | WirePoint without a set | `id`, label |
| SpanPoint | `span` | the span between `points[span]` and `points[span + 1]` of its section | **index** |
| SpreadObject | `from`, `to` | SpanPoints of the same section and span | label |
| Spacer | `a`, `b` | SpanPoints (`{section, point}`) | section `id` + point label |
| Spacer | `insulator` | InsulatorAssembly (`.ohli`) | `id` |
| LineObject, SpreadObject | `type` | ObjectType (`.ohlload`) — informative: the values are the object's own | `id` |
| Line | `circuit_starts[]` | WirePoint at a conductor path end | structure `id` + `set` |
| Line | `creep_stretch` | WeatherCase (`.ohlwc`) | `name` |
| LoadCase (`.ohllc`) | `weather` | WeatherCase | `name` |
| StructureType | `capacity.attachment[].point` | TypePoint | label |
| TypePoint | `node` / `member` | TypeNode / TypeMember | `id` |
| TypeMember (and `.ohlfe` `[[member]]`) | `nodes`, `section`, `cut_from` (the member it was a piece of: no entry of that id is needed; the pieces that share it belong together) | TypeNode; the cross-section library's Section (`.ohlsec`) first, else `[[section]]` (resolved by `ohl_structures_fe::Model::parse_with`; the structure type alone does not check a section id) | `id` |
| StructureType | `model`, `pole` | `.ohlfe` file (relative path), `.ohlp` id or file name (a `[pole]` table refers to nothing) | — |
| InlinePole (`[pole]`) | `section` | the cross-section library's Section (`.ohlsec`, a polygonal or circular hollow section; resolved by `ohl_structures_fe::pole::Pole::from_inline`) | `id` |
| Extension | `member[].nodes` | TypeNode of the body or of the same extension | `id` |
| LegExtension | `leg` | `A`–`D` (a quarter: its lowest supported joint) or a TypeNode of the body or extension | `id` |

Labels are scoped to their structure (or type), span point labels to
their section, jumper point labels to their jumper; ids are unique per
kind in the line; library ids are unique per library. Span points are the
one place a **position in a list** is a reference: `SpanPoint.span` (and
`Stringing::Sag.span`, `UnstressedLengths.lengths`) count the section's
spans, so they must change when a structure is added to or taken out of
the section's `points`. A typed structure's sets and
labels may come from its type: references to them are checked after
`Line::resolve`.

### Ownership and deletion

A structure **owns** its points, wire points, strings and stick drawing;
a section owns its stringing, span points (with their objects) and
spreads; a jumper owns its points (with their objects) and support
clamps. Alignment points are their own objects (an alignment lists
them); spacers are their own objects between two sections' span points.
Everything else is a reference. Deletion goes through the session
(`crates/ohl-session/src/lib.rs`, `Command::Delete`): when an object takes
others with it, the command is refused with the list
(`SessionError::NeedsConfirmation`) unless `confirm` is set, and then all
of it is one log entry, undone together.

| Deleting | Also deletes or changes |
|---|---|
| Structure | its own items; every **section** through it (and their spacers); every **jumper** at it, held by its strings (a support), or at a point of those sections, and the jumpers on **taps** of those sections (and those hanging on them); alignment points tied to it are **detached** (they stay in place) |
| Wire point with a set (`delete_attachment`) | its strings and the set-less wire points only it uses (own items removed; a type's items added to `omit_sets`); the sections through it (and their spacers); the jumpers at it or at those sections, and those on taps of those sections (as for a structure) |
| Section | its spacers; the jumpers at any of its points; the jumpers on taps on its span points, and those hanging on them (`jumpers_hanging`, those hanging first) |
| Span point, jumper point | edited inside its section / jumper (a `put`): a point a spacer, spread or tap uses cannot be removed alone (validation refuses; the table takes them with it; the app's Delete asks for a spread's end whether to delete its whole spread, and for a spread whether to delete its bare points too); relabelled with `rename_point` (`Line::relabel_point`: its spreads, spacers and taps follow; the Span points table uses it too) |
| Spacer | nothing else |
| Route | its alignments on no other route; it is taken out of the alignments, points and structures that stay |
| Alignment (also: its last point) | its points (asked first) |
| Jumper | the jumpers on taps on its points, and those hanging on them |
| Structure replaced (`replace_structure`) | what ends at an old set mapped to no new set: those sections (and their spacers), the jumpers at those sets or at those sections, and those on taps of those sections (as for a wire point); the old structure's own points, strings, wire points and `omit` / `omit_sets` (overrides of its type) and the jumper support clamps on wire points the new structure lacks are dropped — all listed in the confirmation |
| Meta (line settings) | cannot be deleted |

Every deletion (and a section's points changed) also takes the
`circuit_starts` no longer a point of a section out of the line settings
(`starts_follow`, a put of `meta` in the same entry); files written
before drop such starts on reading (`Line::drop_stale_circuit_starts`).
A section editor changing a section's points keeps its span points on
their spans (`Section::set_points`, a span found by its two ends), and
refuses when a span holding points is gone.

Renames follow references: `rename` of a structure updates section
points, jumper ends and clamps, tied alignment points and
`circuit_starts`; of a section, its spacers and the taps on it; of a
jumper, the taps on it; of a route, the alignments, points and structures
on it; a rename is a put under the new id and a delete of the old one;
`rename_attachment` (set renumbering) updates the sections, jumpers and
conductor path starts there; `rename_point` (a span or jumper point's label)
updates its spreads, the spacers on it and the jumpers tapped on it;
`rename_system` updates the sections given it. `replace_structure`
(`crates/ohl-session/src/replace.rs`) keeps the structure's id, position,
orientation, height adjustment, description, routes and fields (and what it
stands on, `foundation`, when the new one says none), and moves
the section points, jumper ends and conductor path starts at each old set to the
new set mapped (given in `sets`, else the same set when the new structure
has it). Library items are
not renamed through the session: a changed library id leaves dangling
references that `Line::resolve` / validation report.

## Library files

One directory per kind; TOML with units in the values. Each item has an
`id` of letters, digits, `-`, `_` and `.`. The app's library editors
(`crates/ohl-app/src/library.rs`, `LibraryKind`) cover the first five and the parts library (`LibraryKind::Parts`, 2026-12-13).

| Kind (`LibraryKind`) | Extension | Format id | Items per file | Rust type | Guide |
|---|---|---|---|---|---|
| `Cables` | `.ohlw` | `ohl-wire` (version 4: a wire type's optional `max_length`; 3: its optional `[cable.hot_creep]` and `bimetallic_behavior = "gap"`; 2: its optional `reference_temperature`) | several (`[[cable]]`; loading leaves out a wire type that does not read or check, or whose id is taken, the rest read — `Library::skipped`, each a `Skipped` { `id?` (none when it could not be read), `file`, `reason` }, shown `wire type X left out: <reason>`, with the file when several were read (2026-12-16), said by every `ohl` command that reads a wire library (`wires::load` in `ohl-cli`, on the standard error; `ohl sagtension` in its report), a server (the `notes` of a `Scene` and of a `TilePackage`, no field added, and its log) and OHL-Design's Model page; `Library::check_toml` strict) | `ohl_cables::Cable` | [Wire library](../user-guide/wire-library.md) |
| `Insulators` (shipped `libraries/insulators`: ids `example-…` used by the examples and tests, `us-…` to start from, 2026-12-25; the wires' ids likewise, and `swiss-…`, sorted after `acsr-drake-26-7`, which a new jumper takes as the library's first) | `.ohli` | `ohl-insulator` | one | `ohl_structures::InsulatorAssembly` | [Structure library](../user-guide/structure-library.md#insulator-assemblies-ohli) |
| `StructureTypes` | `.ohls` | `ohl-structure` | one | `ohl_structures::StructureType` | [Structure library](../user-guide/structure-library.md) |
| (structure templates: shipped `libraries/structure-templates`, the project's `Structure templates` folder — the folders' names before 2026-10-21, `pylon-templates`, `Pylon templates`, `PylonTemplates/`, still read; not kept in the project file) | `.ohlpt` | `ohl-structure-template` (`ohl-pylon-template` before 2026-10-21, read) | one | `ohl_structures::templates::PylonTemplate` | [Structure templates](../user-guide/structure-library.md#structure-templates-ohlpt) |
| `WeatherCases` | `.ohlwc` | `ohl-weather-cases` | several (`[[case]]`; named groups of them `[[group]]`: `name`, `description`, `cases` by name, `structure_wind?` (a Structures column key whose value was the structure's wind in the group's cases for the internal clearances), `structure_wind_min?` (Pa; a lower value raised to it), 2026-10-25 — both read and kept, **no longer used** since 2026-11-04: the structures' `local.wind_study` and the internal rule file's `[check] wind_study_min`, `wind_study_cases`; `CaseGroup::structure_value` reads a column's value for the copy); shipped default set `libraries/weather/default-weather-cases.ohlwc` (2026-11-15, arbitrary values for checking: `ohl_weather::{DEFAULT_CASES_TEXT, DEFAULT_CASES_FILE, default_cases}`; a new project's with the New project tick, `ohl_app::default_cases::{with_defaults, merge_weather}`; the Weather cases table's Add the default cases…, `TablePage::add_default_weather_rows`) | `ohl_weather::WeatherCase` | [Weather cases](../user-guide/weather.md) |
| `LoadCases` | `.ohllc` | `ohl-load-cases` | several (`[[case]]`); shipped default set `libraries/loadcases/default-load-cases.ohllc` (2026-11-15, version 7, arbitrary values for checking, naming the default weather cases: `ohl_loads::{DEFAULT_LOAD_CASES_TEXT, DEFAULT_LOAD_CASES_FILE, default_load_cases}`; a new project's, `ohl_app::default_cases::{with_defaults, merge_load_cases}` — a file raised to 7 by the merge has its own body angles converted first, `library::convert_old_directions`; the Load cases library's Add the default cases…, `default_cases::missing_load_cases`; the wind along the line: the weather case `10 °C + 300 Pa wind` with `wind_direction` 0 / 180 on the wires and the bodies, transverse, longitudinal and `wind_factor` 1.5) | `ohl_loads::LoadCase` | [Load cases](../user-guide/loads.md) |
| (cross-section library: project kind `sections`; shipped example `libraries/sections`, never copied into a project; to start with `libraries/start/sections`, 2026-12-25, brought beside a structure by name) | `.ohlsec` | `ohl-sections` | several (`[[section]]`, `[[material]]`) | `ohl_sections::Section`, `ohl_sections::Material` (crate `ohl-sections`) | [Cross-section library](../user-guide/section-library.md) |
| (structure application; not a library kind yet) | `.ohlslc` | `ohl-structure-load-cases` | several (`[[load_case]]`) | `ohl_structure_loads::LoadCaseRecipe` | [Structure load cases](../user-guide/structure-load-cases.md) |
| (foundations, grounds and the library of foundation parts; project kinds `foundations`, `grounds`, beside the structure types, 2026-12-23, `foundation-parts`, 2026-12-24) | `.ohlfo`, `.ohlgr`, `.ohlfparts` | `ohl-foundation`, `ohl-ground`, `ohl-foundation-parts` | one (`ohl-foundation` 2 with the steel inside, 3 where it names entries, 4 with laps along the bars) | `ohl_foundation_model::{foundation::FoundationType, ground::GroundProfile}` | [Foundations](../user-guide/foundations.md), [below](#foundations-appsfoundations-ohl-foundation-model-in-active-development) |
| (structure application: typed loads; project kind `loads`, beside the structure types) | `*.loads.csv` | CSV, the load table's columns | typed rows (`Override`) of one structure type or one placed structure (column `structure`, 2026-12-24) | `ohl_structure_loads::LoadTable` | [Structure load cases](../user-guide/structure-load-cases.md#the-load-table) |
| (structure application: the load cases a design-code plugin made; project kind `loads`, beside the structure types, 2026-12-22) | `*.made-cases.toml` | `ohl-made-load-cases` (version 3 since 2026-12-28; 2 read: no `strings` in a stage, taken as `not_known`, its cases to be made again, `Stand::Before`; 1 read: no `[confirmed]`) | the cases of one placed structure: `structure`, `sent` (fingerprint of what the plugin was sent), `notes`, `replaces` (names of the line's load cases), `[made_by]` (`plugin`, `version`, `hash`, `code`), `[entries]` (`kind`, `top_earth_sets`, `groups_off`, `options`, `[[entries.stage]]` `name`, `sets`, `strings` (version 3, `StringsHung`: `not_known`, `hung`, `not_hung`: whether the strings of the wires not strung yet hang there; not sent to the plugin, its cases of the stage are made once or both ways here)), `[confirmed]?` (version 2: the kind confirmed by the user — `proposed`, the kind the plugin proposed then; `[confirmed.wires]`, the counts the cases rest on: `sides`, `systems`, `conductors`, `subconductors`, `top_earth_wires`, `other_earth_wires`; either different now, and the confirmation is gone: `Confirmation::lapsed`), `lapsed?` (version 2: why it was gone when the cases were made again with the user's kind; every use of the cases then says NOT ON THE SAFE SIDE: `MadeCases::kind_words`), `[[case]]` (`clause`, `groups`, `stage?`, `twin_of?`, `factor`, `factor_from`, `notes`, `[case.unstrung]?` (version 3, `Unstrung`: `sets`, the wires not strung yet, `hung`; copied to `LoadCaseRecipe::unstrung`, which no file of load cases holds), `[case.load_case]` a `LoadCaseRecipe`) | `ohl_structure_link::made_cases::MadeCases`; written by OHL-Structure for one place and by OHL-Design for every structure of a line (`ohl_structure_link::line_cases`) | [Load cases by a design code](../user-guide/structure-made-cases.md) |
| (the plugins' parameter files; project kind `plugin-parameters`, in `Plugins/` beside the structure types, 2026-12-22; `ohl_app::model::PLUGIN_PARAMETERS`) | `<plugin>.toml` | each plugin's own | the values the user gives a plugin; written by Project › Criteria › Design code › Generate (`codes::apply`), read by the member checks and OHL-Structure (`ohl_member_check::parameters`) | [Design codes](../user-guide/design-codes.md#the-parameter-file-in-both-applications) |
| (line application → structure application, derived, not kept) | `*.line-values.json` | `ohl-structure-line-values` (JSON) | one placed structure | `ohl_structure_loads::PlacedValues` | [Structure application](../user-guide/structure-app.md#started-for-a-placed-structure) |
| (OHL-Design → OHL-Foundations, derived, not kept, 2026-12-24) | `*.line-structures.jsonl` | `ohl-line-structures` (version 1, a JSON text per line) | every structure of a line, or those worked on: the head (`line`, `of`, `written`, `by`, `source` the line's file, `results` where the results go, `insulators?`, `sections?`, `ahead_deg`, `notes[]`, `common[]` texts many structures share, in their place a mark, `structures` how many), then per structure a line for the table (`structure`, `structure_type`, `file?` or `no_file?` why, `foundation?` as in `PlacedValues`, `cases`, `loads` the values' fingerprint, `bytes`) and a line with its `PlacedValues` without `others` and `foundation`. Beside it `<file>.older`, a text: why the line is another one by now; `<file>.stand-on` (JSON, `ohl-line-stand-on`, version 1): `structures` by id, what they stand on by now, and `answer?` to the last choices (`made`, `taken[]`, `refused` by id with why); and the way back, `<file>.choices` (TOML, `ohl-foundation-choices`, version 1): `made`, `choice[]` with `structure`, `at?`, `stands_on`, `instead_of` as in a choice file, deleted once read | `ohl_structure_link::line_file::{LineHead, PlaceHead, LineFile, StandOn, Answer}`, `ohl_foundation_model::choice::Choices` | [The foundations of every structure](../user-guide/foundations-of-a-line.md) |
| `Parts` (2026-12-13, roadmap O31; project kind `parts`; example `examples/synthetic-line/parts.ohlparts`, shipped `libraries/parts/us-insulators-and-fittings.ohlparts` (2026-12-25), neither ever copied into a project by itself) | `.ohlparts` | `ohl-parts` (version 1) | several lists (`[[part]]`, `[[assembly]]`, `[[structure_type]]`, `[[insulator]]`) | `ohl_bom::parts::{PartsFile, Part, Assembly, TypeParts, InsulatorParts, PartsLibrary}` | [The parts library](../user-guide/library-editors.md#the-parts-library) |

**Wire library version 2** (decided 2026-10-21): a wire type's
optional `reference_temperature` (`Cable::reference_temperature`,
`Option<Temperature>`), the data sheet's temperature of its
`mass_per_length`; none: 20 °C (`ohl_cables::DEFAULT_REFERENCE_TEMPERATURE_C`,
`Cable::mass_reference_temperature`). The calculations take the weight per
metre at the stringing temperature from it (`Cable::weight_at`,
`Cable::weight_factor_at` in the multiplicative thermal form,
`Mechanics::weight_factor` in the curves' additive one,
`Cable::with_mass_at`; `ohl_line::solve::strung_cable`,
`ohl_line::jumper::cut_cable`). Files of version 1 read unchanged (their
wire types' mass at 20 °C). The app's wire library editor raises a file to 2
when one of its wire types gives the field (`LibraryPage::save`); without it a
file keeps its version.

**Wire library version 4** (2026-12-02): a wire type's optional
`max_length` (`Cable::max_length`, `Option<Length>`, above 0), the
longest piece delivered in one length — one drum. Read by no
calculation: only the bill of materials' drum proposal
(`ohl_bom::drums::propose`) takes it; the cost file's `[[order.cable]]
max_length` (cost file version 2) replaces it for one estimate
(`DrumLimit::{source, replaced_m}`). None: no limit, nothing proposed or
checked. Older files read unchanged; an older program refuses a file of
version 4 (newer). The app's wire library editor lists the field (with
its unit and help) and raises a file to 4 when a wire type has it
(`raise_wire_version`). The JSON schema `ohl-wire-1` does not hold it.

**Cost file version 2** (`.ohlcost`, 2026-12-02): an optional `[order]`
(`ohl_bom::cost::Order`: `tail` (length), `allowance_percent`,
`price_by_order_length` (default false), `[[order.cable]]`
`OrderCable { id, tail, allowance_percent, max_length }`); version 1
files read unchanged (`CostData::order` default: nothing added). The
bill (`ohl_bom::bill_of_materials_ordered(line, library, hardware,
order)`; `bill_of_materials` is it with no `[order]`) gains, beside the
cut lengths that never change, `SectionLength`/`JumperLength::
{order_length_per_wire_m, order_length_m}`, `CableLength::
order_length_m`, `Bom::allowances` (by wire type, `Allowance { tail_m,
percent }`: per wire cut × (1 + percent / 100) + 2 × tail, a jumper the
percentage only), `CostLine::order_quantity`, and `Bom::drums:
Option<DrumProposal { limits, drums, joints, without_limit }>` (first-fit
decreasing per wire type; a wire longer than a drum cut into pieces, its
joints listed; sections may share a drum, never two pieces of one
section). Serialized only when present (the JSON otherwise as before).
`Bom::wires_csv` has two more columns (`order_length_per_wire_m,
order_length_m`), `DrumProposal::csv` its own (`ohl bom --drums-csv`).
Since 2027-01-01 these two and `CostEstimate::csv` end with the notes, a line
each, its one cell beginning with `# ` (`ohl_bom::notes_csv`, as the bill of
parts).

**Equipment in the bill** (2026-12-27, no version of a file raised):
`Bom::with_equipment(line, on)` adds `Bom::equipment: [EquipmentCount { item,
weight_n?, count, structures }]` (serialized only when there is some) and what
`ohl_bom::equipment::notes` says of it. `on` is `ohl_bom::equipment::OfLine`,
the pieces (`Piece { name, named, weight? }`) of each structure's type: read
from the library by `OfLine::read`, in OHL-Design from `TypeIndex::on_line`.
`CostEstimate` gets lines of category `equipment` (unit `pcs`, never a price:
in `missing`). `ohl_reports::sheet_tables::{tables, bill, bom}` take the same
`OfLine`. Not in the parts' bill, its exchange file or its comparison.
`TypeIndex` also holds what is drawn of the types with equipment (`placed`:
box, faces and rod where a structure stands), so no type is read for it.

**Cost file version 3** (`.ohlcost`, 2026-12-02): `[order]` gains
`jumper_overlap` (length ≥ 0, also per `[[order.cable]]`, which replaces
it; `Order::jumper_overlap(cable)`; none by default) and
`cut_at_every_strain_structure` (bool, default false); versions 1 and 2
read unchanged (no overlap, not cut at every strain structure). With an
overlap a jumper is two halves: `JumperLength::{overlap_m, pieces (2;
1 without, not serialized), piece_length_m}`, its order length per wire
= cut × (1 + percent / 100, with an allowance) + overlap, each piece
half of it; `Bom::jumper_overlaps` (by wire type, m); a jumper role's
`CableLength::order_length_m` given with an overlap alone;
`Bom::jumper_notes()`. `Bom::wires_csv` has three more columns
(`jumper_overlap_m,pieces,piece_length_m`, empty without an overlap).
The drum proposal (`drums::propose(sections, jumpers, links, library,
order)`) chains consecutive sections of one wire along
`drums::continuations(line, sections, jumpers) -> [Link { a, b: (section
index, end), jumper: Option<index>, structure }]` (same wire point, or a
non-rigid jumper between two section ends, same wire type and bundle; a
branch none), greedily in route order while the chain's order length
(cut lengths × (1 + percent / 100) + 2 tails) fits a drum; none with
`cut_at_every_strain_structure`. `DrumPiece` gains `sections`,
`through`, `jumpers` (a chain) and `halves` (a jumper's half: no key,
may share a drum; `DrumPiece::joint()`), `DrumProposal::cuts` (words)
and `notes()`; `DrumProposal::csv` two more columns (`last_section,
through`), `joint` `overlap` for a half. Each new field serialized only
when present.

**Wire library version 3** (2026-11-11, roadmap O22 item 6; the
mechanism only): a wire type's optional law of creep at elevated
temperature, `[cable.hot_creep]` — `Cable::hot_creep:
Option<ohl_cables::hot_creep::HotCreep>` `{ source (required), form
("power"), stress ("mpa" | "percent_rts"), k, stress_exponent,
time_exponent (0–1), temperature ("none" | "exp" | "power"),
temperature_coefficient, reference_temperature (20 °C), above }`;
`HotCreep::{strain, equivalent_hours, after_stage, stress_of, problem}`.
**No coefficient is built in or shipped**; the family of forms is not
confirmed against the sources (missing) and may change before a release.
Older files read unchanged; an older program leaves a wire type with the
table out, saying so (unknown field). The app's wire library editor raises
a file to 3 when a wire type has the table (`raise_wire_version`). The
JSON schema `docs/schema/ohl-wire-1.schema.json` is version 1's: it holds
neither this nor version 2's field. The line's side:
`condition::CreepStretch::hot: Vec<HotStage { temperature (°C), hours }>`
(line file **15**, written only when given; at most `HOT_STAGES` = 100;
`hot_in_order`, `hot_text`, `hot_problem`; OHL XML `<creep_stretch><hot
temperature hours/>`), applied by `solve::hot_creep_of` in
`solve::final_state(Condition::Creep)`: `FinalState::hot_creep` (unit
strain), `FinalState::notes` (the law's source — the user's coefficients
— or "NOT ON THE SAFE SIDE: … no law …"; they become flags of every
section solved in that state), `FinalState::lengthening()` (what the
models add to the unstressed length: the linear models' stretch and the
hot creep). The memo keys of the final state and of a stringing worked
back hold `creep_stretch.hot`. Validation calculation `cables.hot_creep`.

**Gap-type conductors** (wire library version 3, 2026-11-11, roadmap O22
item 7): `bimetallic_behavior = "gap"` (`BimetallicBehavior::Gap`,
`Cable::is_gap`, `BimetallicUse::Gap`; needs a core; refused as a line's
`BimetallicModel`). `ohl_cables::mechanics`: a component's `offset`
(taken off its mechanical strain; 0 but for a gap type's outer strands),
`Mechanics::with_outer_offset`, `outer_offset`, `gap_offset(tension,
temperature)` (the core alone carries the tension: its strain less the
outer strands' thermal strain). `ohl_sagtension::nonlinear::
NonlinearSection::from_known_state_gap` strings a section so (a fixed
point on the offset and on the weight strain: the weight per metre as the
conductor lies when strung; ≤ `GAP_PASSES` = 20). In the line:
`solve::strung_section` (the one place a section's sag-tension section is
built: `final_state`, `solve_rs`, the sagging table), the finite elements'
curves path with `solve::memo::gap_mechanics` (kept per prepared section;
`curves_of` gives a gap type's components also without curves). The
per-line note `BimetallicUse::Gap.note` ("NOT ON THE SAFE SIDE: gap-type
wire …") through `ohl_line::bimetallic_notes`; no per-span knee flags.
`ohl sagtension` refuses a gap type. The app's wire library editor lists
the option and raises the file to 3.

**Stress-strain curves and the sag-tension job** (2026-10-22). A
component's `stress_strain.max_strain` (optional, strain units; absent:
the curves must rise up to 1 %, and since 2026-10-22 no range warning)
now also says where the results warn: a state beyond
it is flagged (`Mechanics::beyond_range`, `NonlinearSection::range_warnings`,
`SectionShape::flags`), the polynomial still evaluated. The wire format is
unchanged. `MaterialState::Final { permanent }` holds a **signed** set per
component (it was never below zero before). The `ohl sagtension` job file
(no format id; read by `crates/ohl-cli/src/sagtension_job.rs`) takes two
optional additions, old jobs read unchanged: `[[criterion]] condition`
(`initial` default, `creep`, `load`; a wire with curves then takes its
criteria on the non-linear model, a linear wire refuses the last two) and
a `[sagging]` table (`temperature`, `waves`, `clip_temperature`,
`[[sagging.transit]]` with `span`, `below_back`, `from_back`) —
[Sagging outputs](../user-guide/sagging.md). Validation calculations:
`sagtension.nonlinear` gives both final states (`h_final_creep_n`,
`h_final_load_n`), `final_cause` per case (and the old global one as
`final_cause_global`), `load_final_over_initial` and `beyond_range`;
new `sagtension.nonlinear_criteria` and `sagtension.sagging`.

Other data files: structure models `.ohlfe` (`ohl-structure-model`,
version 2: the member kind `tension`; version 3: a member's `bending` and
`check`; version 4, 2026-10-27: `[analysis] single_angle_moments`,
`Analysis::single_angle_moments`, default false — a single angle's frame
end moments left out of its usage, `check::is_single_angle`; a member's
design data `[member.design]`, `Member::design`, module `design`;
`[analysis] capacity` — `Analysis::capacity`, `CapacityMethod::Code` (a
design code, the default: since 2026-11-18 every design code is a
plugin's method, `Model::capacity_plugin`; until then the core's
`CapacityMethod::Asce10`, module `asce10`) or `Simple` (`"simple"`,
`check::SIMPLE`, the core's own); `"asce10-97"` (the default, also when no
`capacity` is given: `model::DEFAULT_METHOD`) and `"sia263-2013"`
(2026-11-03, the core's `CapacityMethod::Sia263` until 2026-11-18) are
aliases of the bundled plugins `asce10`'s and `sia263`'s methods
(`model::BUNDLED_ALIASES`, read into `Model::capacity_plugin`, written
back by their old names — none given stays none: no file changed, no
version raised; the code in `plugins/codes/asce10` and
`plugins/codes/sia263`, each member's assumptions in
`MemberUsage::governs` after `check::ASSUMED` as before; the core keeps
`capacity::Capacity` for a
`member-capacity` plugin's capacities, and in `member_ends` the joints'
data merged — `end_bolts`, `onto_leg`/`OntoLeg` — and
`bolt_shear_per_bolt` — since the third round (2026-11-18) only the force
basis sent to a plugin built without `bolt-distances-full`
(`bolt_rules::shear_without_plugin`: 0.62 f_ub on the root area, ASCE
10-97 4.3.2, as before); a design code's plugin works out its own); a
model of a design code solved and checked without its plugin run: every
member `check::PLUGIN_NOT_RUN`, the tension-only members capped by their
Euler load only (`Model::method_compression` empty);
`check::capacity_note`; `check::axial_member` — single angles and members
with a design class axial unless `single_angle_moments`; bolts with
`count = 0`: holes only; a material's `ultimate`, `Section::ultimate`; in a
structure file the same `[analysis]` key, raised to version 8 by
OHL-Structure when set; version 6, 2026-11-15: `[analysis]
tension_compression` — `Analysis::tension_compression`,
`TensionCompression::Buckling` (`"buckling"`, the default, no key: a
tension-only member carries compression up to its buckling load,
`solve::buckling_loads`) or `None` (`"none"`: no compression, every
tension-only member slack once shortened); `solve::compression_caps`
gives the solver's caps by it, `tension_only_note` says
`(no compression)`, a slack member's usage `check::SLACK_NO_COMPRESSION`,
`refusal_text` adds `NO_COMPRESSION_REFUSAL` to a mechanism, held,
implausible or unstable refusal of such a model;
`TENSION_COMPRESSION_MODEL_VERSION` 6, written only when given; in a
structure file the same key, structure file version 14
(`ohl_structures::structures::TENSION_COMPRESSION_VERSION`), raised by
OHL-Structure's switch (`ohl_structure_edit::set_tension_compression`)
only when set to none; `ohl structures fe --tension-compression`
overrides it; version 7, 2026-11-15: the optional checks, off when not
given — `[analysis] redundant_force` (percent in files) →
`Analysis::redundant_force` (a share, 0.025 for 2.5; at most 100 %),
`check::redundant_supports` (per redundant member the braced member's
piece, joint and compression, `check::Supported`, else why not; lines
through a joint within `check::STRAIGHT_THROUGH_DEG`), its mark in what
governs `check::REDUNDANT_FORCE`; `[analysis] climbing_load` (a force) →
`Analysis::climbing_load` (N), `check::climbing_check` →
`Vec<check::Climbing>` (member, usage, words; every design-checked
member but cables, whatever its slope, since 2026-11-25 — before, those
within 30° of the horizontal; no format change), `check::climbing_note`;
the validation calculation `structures.fe` outputs `climbing_<member>`;
OHL-Structure's link carries it as `CaseResult::climbing`
(`ClimbingResult`: member id, usage, words); `REDUNDANT_FORCE_MODEL_VERSION`
and `CLIMBING_LOAD_MODEL_VERSION` 7, written only when given; in a structure
file the same keys, version 16; `ohl structures fe --redundant-force`,
`--climbing-load` override them, its CSV gets a `climbing` column when the
check is on) and
poles `.ohlp` (`ohl-pole`) next to the `.ohls`
([Structure analysis](../user-guide/structure-analysis.md)); clearance
rules `.ohlr`; thermal ambient `.ohlta`; unit costs `.ohlcost`; galloping
`.ohlg`; LiDAR class schemes `.ohlc`; phase distance codes `.ohlpd`.
A project keeps its structure models, poles, clearance rules, ambient
cases, unit costs and galloping parameters as library files (below).

**LiDAR class scheme version 2** (`.ohlc`, `ohl-lidar-classes`,
2026-12-12, O28): optional `[[survey_code]]` entries map a survey file's
feature codes to a class of the scheme (`ohl_lidar::classes::SurveyCode`:
`code`, a pattern with `*` `?`, case-insensitive, the first entry that
matches; `class`, which must be a class of the scheme; `height`, m, the
object standing on the surveyed point, 0 to 500, written only when not 0;
`description`, written only when given). Written as version 2 only when
the scheme has survey codes, else version 1 as before (older builds read
it); version 1 files read as before (no survey code: every survey point
ground). `ClassScheme` is no longer `Eq` (the height). The points are
sorted by `ohl_lidar::survey::split` (`SurveySplit`: `ground` — no code,
a code not mapped, or a class with the ground role —, `targets`
(`SurveyTarget`: `xyz` raised by the height, `class`, `code`, `height`,
`left_ground`), `unmapped` codes with their counts, `no_height` (since
2026-12-24: ground points and objects whose height is none,
`ohl_terrain::is_height`: outside `HEIGHTS`, −500 to 9000 m)); never stored: the
survey file stays as it was. The app keeps them as `Model::survey`
(`ohl_app::model::Survey`: the points read, the split, the file's codes
with their counts); the ground of a survey file (`Sources::terrain`, the
app's `--terrain`, `ohl line --terrain`, `ohl zones --terrain`) is
triangulated from `SurveySplit::ground`.

**Survey points kept with a surface** (session schema **10**,
2026-12-12, O28 question 1 and O37): a surface imported from survey
points (`ohl_io::surfaces::import_into` with an importer whose
`SurfaceImporter::survey_at` gives points (a `SurveyRead` {`points`
with `z` not a number where the file gives none, the format's own `crs`,
`notes`}): the built-in CSV/XYZ and, since O37 part 2, DXF `POINT`/`INSERT`,
shapefile point records and KML/KMZ Placemark points,
`ohl_io::survey_formats`; a point without a height takes a project
surface's (`heights_from`), is left out (`no_height=leave_out`) or is
refused — never stored without one; no format change; contour lines,
`ohl_terrain::contours`, are written by `ohl_io::contours` as DXF and a
zipped shapefile and never stored) keeps every
point read after its mesh in the `surface.data` blob
(`ohl_session::survey::StoredSurvey` {`points`: `SurveyRow` {`xyz` m,
`code`, `line` (breakline), `state` `On` | `Off` | `Filtered`},
`max_edge`}). `Session::surface_survey(name)` reads it (none: a surface
imported as a mesh, every surface of an older project); `put_surface_with`
stores it; `rename_surface`, `delete_surface` and `reproject` carry it.
The mesh stored beside it is the points **on** triangulated with
`max_edge`, codes unsorted (`StoredSurvey::mesh`: a coded object is a
bump, on the safe side for the ground clearances; every reader of
`Session::surface` takes it). The desktop sorts the points on by the class
scheme's survey codes when the surface is the ground
(`ohl_app::model::Survey::from_kept`, `Survey::kept` = the surface's name
and its points; `ohl_app::surfaces::load_ground`). The import's filter
(`ohl_io::surfaces::SurveyFilter` from the options `codes_only`,
`codes_out`, `area` (`xmin ymin xmax ymax`), `z_min`, `z_max`; counts
`Filtered`) marks the points it leaves out `Filtered`: kept, in neither
the terrain nor the targets, said (`Filtered::words`,
`Survey::left_out_note`). `ohl_io::surfaces::Stored::survey` = the counts
on, off, filtered.

The joint options of a structure model (stage 4.4, 2026-11-23; **no file format change**: options of a run, stored in no file): `Analysis::end_releases`, `Analysis::bolt_slip` (both false by default, never read from a file); `joint_stiffness::apply` sets each member's `Member::releases` (`[EndRelease; 2]`, per end the local bending rotations released: `about_y`, `about_z`) and `Member::slip` (m, the ends' hole clearances together) and keeps `Model::joint_stiffness` (`joint_stiffness::Summary`: pinned, one-row, held, not-known ends, joints kept rigid, slipping members, ends running on); a member pinned both ways at both ends is a bar (`Member::is_frame` false; `Member::bends_by_kind` its kind's); the solve condenses the released rotations out of the element (`Prepared::released`, `Prepared::frame_local`) and runs the slip's secant passes on the members' `axial_share` (crate-private) — `Solution::slip_passes`, `slip_settled`, `taken_back` (joints where releases and slip were taken back; `FeError::Unstable::straining`, the members a buckling mode strains most, taken back where the rings reach nothing, 2026-11-24); notes `joint_stiffness_note`, `joint_stiffness::case_note` (in `convergence_note`), `joint_stiffness::Effect` (with against without, with `governed`: members whose usage governs in each), `joint_stiffness::governs_without` (each member's usage the larger of with and without the options, 2026-11-24; OHL-Structure's link `joint_envelope::envelope` and `Governed` — members and joint checks' rows from the solve where their usage is larger, joints' larger displacement, reactions' larger components; OHL-Structure's link `JointOptions`, `analyse_structure_with`, `joint_option_effect`; `ohl structures fe --end-releases --bolt-slip`; the validation's `structures.fe` inputs `end_releases`, `bolt_slip`, output `slip_passes`).

### Parts library (`.ohlparts`) and the bill of parts

Roadmap O31, part 1 (2026-12-13; `crates/ohl-bom/src/parts.rs`).
**Decision (2026-12-08):** "Probably a library can be necessary or at
least implementable with also the possibility to simply connect an erp
let's keep it flexible". TOML, format `ohl-parts`, version 1
(`PARTS_FILE_VERSION`; a newer version refused, "update OpenOHL"):
`format?`, `version?`, `name?` and four arrays of tables, each
`deny_unknown_fields`:

| Table | Fields | Rust type |
|---|---|---|
| `[[part]]` | `id` (letters, numbers, `-` `_` `.`; unique among parts and assemblies), `description`, `unit` (a label, not empty), `mass?` (per unit: a number in kg or `"… g/kg/t"`, ≥ 0; `Part::mass_kg`), `keys?` (inline table of text, integer, float or boolean values, kept as text) | `Part` |
| `[[assembly]]` | `id`, `description`, `items`, `keys?` | `Assembly` |
| `[[structure_type]]` | `type` (a structure type id), `extension?` (none: the type's own; given: added for that extension), `items`; (type, extension) unique | `TypeParts` |
| `[[insulator]]` | `id` (an insulator assembly id, or an inline string's name as `ohl_bom::structure_parts` names it, `string strain 5.025 m`; any text), `items`; unique | `InsulatorParts` |

An item (`Item`) is `{ part = "…" | assembly = "…", quantity = 1.0 }`:
exactly one of the two, `quantity` finite and above 0 (default 1). A
file is checked alone (`PartsFile::parse`: header, ids, units, masses,
quantities, duplicates); a library (`PartsLibrary::from_texts`,
`PartsLibrary::load` of a file or a folder's `*.ohlparts` sorted by name)
refuses an id in two files and an assembly holding itself (also through
others, the cycle named). **References are not checked on reading** (a
file may refer to another's parts): `PartsLibrary::missing_references`
lists them, and the bill keeps them as rows and totals with `missing`
(description `NOT_IN_LIBRARY`) and a note.

**Why the references live in the parts library.** The structure types
(`.ohls`, `deny_unknown_fields`) and insulator assemblies (`.ohli`) are
**not changed**: a `parts` field there would be a format change of
`ohl-structures` read and written by both applications (an older
program would refuse every type with it). The parts library names the
type and extension ids instead. A type renamed leaves its entry without
structures: the bill says so for every structure whose type the library
does not list, never silently.

**The bill** (`parts_bill(line, library) -> PartsBill`; computed, never
stored): per structure of `ohl_bom::structure_parts(line)` (its type,
extension, insulator assemblies strung — the bill of materials' own
count), the lists of its type, of its type and extension and of each
insulator assembly × its count, opened down to parts
(`PartsLibrary::expand`, the assemblies' quantities multiplied).
`PartRow { structure, routes (Line::structure_routes), structure_type,
extension, source ("structure type T", "structure type T extension E",
"insulator I × n"), via (assemblies, outermost first), part,
description, unit, quantity, mass_kg?, missing }`; `PartTotal { part,
description, unit, quantity, mass_kg? (none when a row has none),
structures, keys, missing }` per part (sorted by id); `Note { structure?,
text }`; `PartsBill { line, scope ("line", "route <id>", "structures"),
library (file names), rows, totals, notes }`. `for_route(line, id)` and
`for_structures(ids)` keep the rows and notes of those structures (the
bill's own notes too) and add up again; `per_structure()` the totals per
structure; `mass()` the mass and the parts without one.

Writers: `rows_csv()` (`PartsBill::ROWS_HEADER` + `key:<name>` per key
of the library's parts, sorted; `routes` and `via` joined by `;`;
`missing` `yes`), `totals_csv()` (`TOTALS_HEADER` + the key columns),
the notes as last lines `# …` in both; `text()`; `exchange()` → the
**exchange file** (JSON, format `ohl-parts-bill`, `EXCHANGE_FORMAT`,
`EXCHANGE_VERSION`): `format`, `version`, `line`, `scope`, `library`,
`mass_kg`, `parts_without_mass`, `totals`, `rows`, `notes` (the serde
shapes above; `missing` and empty `keys` left out). **Version 2**
(2026-12-13, O31 part 2): `exchange_with(Some(&DifferenceBill))` adds
`compared` (`ComparedExchange { with, scope, tolerance_m,
angle_tolerance_deg, library, structures, totals, rows, notes }`, the
shapes below); without a comparison the fields are version 1's (the bill's
own `totals` and `rows` stay the planned line's in both, so a version-1
reader reads them right). `PartRow::source_key` (the source without its
count, `insulator I`; not serialised) is what the comparison matches rows
by.
Quantities in the CSV to the millionth without trailing zeros
(`quantity_text`), masses to the gram.

Where it is read: the project kind `parts` (`ohl_app::model::
PROJECT_LIBRARIES`, `ohl_io::projects::LIBRARY_EXTENSIONS`, the CLI's
`PROJECT_LIBRARY_KINDS`; folder `parts/`), `Sources::parts` (the
working copies' folder; none for a line file: the files next to it),
`LibraryKind::Parts` (the page's four lists, `LibraryKind::lists`,
`LibraryPage::list`), `ohl_app::parts_bill` (the window), `ohl parts`.

**Status from two lines** (O31 part 2, 2026-12-13;
`crates/ohl-bom/src/parts_status.rs`; **no format change, nothing
stored**): `difference(planned, planned_bill, compared, compared_bill,
compared_with, Tolerance { place_m (0.5), angle_deg (1.0) }) ->
DifferenceBill`. Structures matched by id, else by place (the one
unmatched structure of the other line within `place_m` horizontally, one
each way; two or more: ambiguous, not matched, a note). `Status` (`new`,
`existing`, `moved`, `type_changed`, `removed`; `key()`, `words()`,
`parse`), `Action` (`order`, `dismantle`, `reuse`, `keep`), `MatchedBy`
(`id`, `place`); `StructureStatus { structure, compared?, status,
matched_by?, moved_m?, turned_deg?, before?, after?, routes }` (the
planned line's in its order, then the removed ones), `StatusRow {
structure, compared?, status, action, routes, source, via, part,
description, unit, quantity, mass_kg?, missing }` (per structure: the
rows keyed by (`source_key`, `via`, `part`) of both bills; the type is the
version the structure is counted as, `PartsBill::types`: another version is
another type unless both are listed with the same parts; new → order,
removed → dismantle, type changed → old dismantled + new ordered, moved
→ common re-used, existing → common kept, the rest ordered or
dismantled), `ActionTotal { action, part, description, unit, quantity,
mass_kg?, structures, keys, missing }` per (action, part); `DifferenceBill
{ line, compared_with, scope, tolerance, library, compared_library,
structures, rows, totals, notes }` (both bills' notes, the compared one's
prefixed with its name, and the matching's); `only_statuses`,
`for_route` (a removed structure on the compared line's routes),
`for_structures` (either id), `counts`, `masses`, `structures_csv`
(`STRUCTURES_HEADER`), `rows_csv` (`ROWS_HEADER` + keys), `totals_csv`
(`TOTALS_HEADER` + keys), `text`, `exchange`. Read where: `ohl parts
--against` (a project line — `Session::line_named`,
`line_engine_library_files` —, a tag or revision — `revision_state` and
the routes' releases held now, `route_library_entries` —, or a
line or project file), the window's *Compared with*
(`ohl_app::parts_bill::compared_line`: project lines and tags).

**On the sheets** (O31 part 2): `[structure_materials] form = "parts"`
(`materials::Form::Parts`; still sheet template version 1): the type and
extension, then `StructureMaterials::parts` (`Option<Vec<String>>`, a line
per part `4 pcs EX-EARTH-ROD`; none: not made) and `parts_problems`
(what the parts library does not give for the structure, or why there is
no library) — `materials::unknown(m, form)` takes the form;
`ohl_reports::sheet_tables::materials_with_parts(line, Result<&PartsLibrary,
&str>)`. The table source `parts` (`annotation::Source::Parts`, per
sheet): `sheet_tables::parts_table` (a row per structure and part:
`Part, Description, Quantity, Unit, Structures`, merged `(2, 4)`, the
bill's notes the caption); `sheet_tables::tables` takes the parts library
(or why there is none) as its last argument.

### Phase distance codes (`.ohlpd`)

`ohl-phase-distance`, version 1: a check plugin's values for the
distance between conductors in the span, read and written by the
plugin (its layout is the plugin's; a national-code plugin kept outside
the repository defines one). OpenOHL only measures
(`ohl_clearance::phase_distance`) and keeps a project's edited copy as
a library file of kind `phase-distance`. The check pairs conductors
between the same two structures (and, when asked, nearby conductors
elsewhere within a distance) and takes l_k from the strings at their
ends (the height that lets the conductor swing across the line, 2026-12-18: up from its wire point, an I-string its length, a V along the line its height seen along the line, a V across (legs opening 10° or more seen along the line) 0 from there up, a tension string nothing of its own with what holds its other end followed — a TAK its suspension piece, also at a section's end, where the strings holding the conductor count as tension strings —, post or clamped 0), and the plugin columns of
their sections; the settings (the plugin's choices, station spacing,
circuits ticked, nearby pairs and their distance) are not in the file.
Results per pair: the worst station (points on the axes, where along
each conductor, d — between the conductors' surfaces since 2026-10, see
below — the required distance and the plugin's values) and the
length of conductor below it; conductors joined by spacers in the
span: each one's largest sag between its clamps. A run's parameters
keep the plugin's name and version and its choices. See [Distance
between conductors: the core's part](phase-distance-check.md).

### Clearance rules (`.ohlr`)

Source: `crates/ohl-clearance/src/rules.rs` (`RuleSet`, `RuleSet::to_toml`
writes one back). Full reference: [Terrain and clearances](../user-guide/terrain.md).

- `[[departure_limit]]` (2026-12-25, optional, **file version 4**,
  written only when a set has one — `RuleSet::written_version`;
  `RULE_FILE_VERSION` 4, `BEFORE_DEPARTURE_LIMIT_VERSION` 3; older files
  read, and are written, as before): `RuleSet::departure_limits:
  Vec<DepartureLimit>` (`ohl_clearance::departure_limits`): `name`,
  `cases`, `strings` (`all`/`suspension`/`strain`), `insulators`, `wires`
  (patterns; none: every one), `max_down_deg`, `max_up_deg`,
  `max_horizontal_deg`, `max_turned_deg` (degrees, 0 to 180; none: not
  checked), `source`. Compared by the departure angles report
  (`ohl_reports::departure::against`). The check windows of OHL-Design
  keep the tables of the file or preset they read and write them back
  (`ohl_clearance::kept::Kept`, below). A preset gives them in its rule file's
  text: no plugin interface change.

- `[aviation]` (2026-12-12, optional, **file version 3**, written only
  when a set has it — `RuleSet::written_version`;
  `BEFORE_AVIATION_VERSION` 2; older files read as before):
  `RuleSet::aviation: Option<Aviation { height_limit: Option<f64> (m,
  > 0), source: String }>` — the aviation height limit the structure
  heights report flags structures and wires against
  (`ohl_reports::heights::aviation_limit`: the lowest of the project's
  rule files, said with its file; a typed limit or `--height-limit`
  overrides it). Empty table: no limit. Written by the user or a design
  code's preset (no plugin interface change); every check window keeps
  the table it read (`Kept`, from its file, Import… or a preset) and
  writes it back with its rules (`rule_set` of each; O34 question f,
  2026-12-12, every window since 2026-12-25).

- **What a window writes back** (2026-12-25, `ohl_clearance::kept`): the
  windows that write a rule file (vertical and radial clearances, wire
  tensions, strings, lightning, ice shedding, internal clearances) hold
  the whole set of their file (`Kept::of_file`, `Kept::of_clearances`) and
  write their own part into it (`Kept::with`): their rules, name, scope
  and *Use local conditions*, a clearance window its `[wind]`. Everything
  else comes back as it was read: the other checks' rules, `[vegetation]`,
  `[aviation]`, `[[departure_limit]]`, a key of `[check]` the window does
  not show, and the `[[rule]]`s a clearance window does not take
  (`zone::Imported::left`). A file imported into a window gives it
  `[aviation]` and `[[departure_limit]]` only (`Kept::take`). A table added
  to `RuleSet` is kept without more; `Kept` and the test over every window
  (`the_check_windows_write_the_whole_rule_file_back`) name every field,
  so the compiler asks for it.

- `[[rule]]`: a target (LiDAR `classes`, the ground, other wires), a
  distance (`vertical` / `radial`, fixed or by voltage), the weather
  `cases` it applies to, `vertical_band` (zone width each side of the
  wire), `vertical_depth` (the area's depth along the line; since
  2026-11-12 `Rule::stated` says whether the file gave the two — the
  vertical clearance window and `ohl zones` take their zone only from
  values stated, else the project's `clearance_zone_width` / `_depth`,
  and a window writes both into every rule, also at their defaults), `voltages`
  (kV of the wires checked; 0: earthed wires) and `wires` (`sections`,
  `jumpers` or `both`); since 2026-10-23 a ground rule's `surface` (a
  terrain surface of the project by name; none: the checks' surface;
  `Rule::surface`, `ZoneRule::surface`; the checks take the named
  surfaces as `ZoneTargets::surfaces` / `CaseTargets::surfaces`); since
  2026-10-27 `screen = true` (`Rule::screen`, `ZoneRule::screen`): the
  vertical requirement is the half width b of a band in plan by the
  wire's voltage, every point within it reported (`Required::band`,
  required `SCREEN_DISTANCE`; `ZoneFinding::band`, `zone::screen_text`).
  Since 2026-11-09 an optional `altitude = { from = "1000 m",
  per_1000_m = 0.14 }` (`rules::Altitude`; `Rule::altitude`,
  `ZoneRule::altitude`, `InternalRule::altitude`): the distances × (1 +
  per_1000_m · (h − from)/1000 m) above `from`. `Rule::required(kv, h)`
  and `InternalRule::required(kv, wind, h)` now take the height;
  `Wire::other_shape` (2026-12-17) marks a jumper in its second stable
  shape in still air, a wire of its own which `checks::wires_both_shapes`
  adds to `wires_of`'s (`Wire::named_section`: `jumper:J1, other shape`,
  `checks::OTHER_SHAPE`; never a pair with its own first shape),
  `positions::StillShapes` the jumpers so checked and those met in a wind,
  for the notes; `ohl line` and `ohl report wires` check these wires.
  `Wire::top()` / `checks::top_of` give a wire's highest point (a
  bundle's upper subconductor), `Wire::required(rule)` the requirement
  there; `Rule::reach` / `reach_in_plan` take the highest wire point of
  the case (`top`). Written only when given: still version 1, older
  files read the same.
  Since 2026-11-11 an optional `to_ground = true` / `false`
  (`Rule::to_ground`, `ZoneRule::to_ground`: `rules::ToGround` —
  `ByTerrain` not given, `Given(bool)`, and `Taken`, the state of a run
  that took it by default, never written; `ToGround::on`, `given`;
  point rules with a vertical requirement, not a screen). **Not given
  (every older file too): by the terrain's classes** — on in a run when
  all the rule's classes are classes the terrain surface is built from,
  the class scheme's ground role (`ClassScheme::codes_with_role("ground")`
  in the desktop and `ohl zones`, `--ground-role` in `ohl line`):
  `rules::to_ground_by_terrain`, `rules::default_to_ground` (rule files:
  the Clearances tab, `ohl line`), `zone::default_to_ground` and
  `ZoneRule::down_to_ground` (the vertical window, `ohl zones`), their
  notes ("… taken by default: …", "… not taken by default: only some of
  its classes …", `rules::NO_TERRAIN_CLASSES_NOTE`) in the results'
  notes. A copy of the rules is resolved for the run: the window's rows
  and the file keep "not given". On: each point stands for the height from the ground up to it —
  a wire within the band at or below the point's height has the
  clearance 0 (`Wire::vertical_gap`, the bounds `Block::vertical_low`;
  on a swing arc `ArcVertical::above`, `ArcPointCheck`). File **version
  2**, written only when a rule gives it, `true` or `false` (`RuleSet::written_version`,
  `BEFORE_TO_GROUND_VERSION` 1; `RULE_FILE_VERSION` 2 read); files
  without it are written as version 1. `rules::beside_notes`: the note
  "NOT ON THE SAFE SIDE: …" of a vertical point rule without it, a
  radial distance or a screen for its classes — in `ZoneReport::notes`
  (`check_zones`), the Clearances tab's `Report::notes` and `ohl line`'s
  output. A vertical window's row shows the three states
  (`clearance_zones::to_ground_ui`, `TO_GROUND_LABEL`, `TO_GROUND_AUTO`,
  `TO_GROUND_ON`, `TO_GROUND_OFF`, `to_ground_auto_label`,
  `TO_GROUND_HELP`; `clearance_zones::terrain_classes`).
- `[wind]` (optional): `steps`, `step` (Pa), `sides`, and since
  2026-10-20 `arc` (bool, default false; written only when true, so a
  file without it is written as before and older programs read it; a
  `[wind]` table without it stays off — since 2026-11-12 only a new
  vertical or radial window, or a rule file without `[wind]`, starts with
  the arc on, `clearance_zones::default_wind`; the radial window takes
  no zone from `vertical_band` / `vertical_depth`) —
  how the desktop clearance windows and `ohl zones` apply the wind: the
  steps up to each case's pressure, and/or each span's swing arc
  (`WindSteps::arc`; the danger-tree check's `positions::SwingArc`,
  shared). `ohl line` ignores it. A vegetation preset's `[wind] arc =
  true` turns its swing arc on too (its own `swing_arc` decides when
  given). Since 2026-10-21 `band_margin` (a length ≥ 0,
  `WindSteps::band_margin`, default `positions::BAND_MARGIN` 0.15 m;
  written only when not the default, so a file without it is written as
  before; older programs refuse a file with it, an unknown key): the
  swing band's margin, for the clearance windows, `ohl zones`, the
  vegetation panel (a preset's `[wind]`) and the safety volumes; a
  negative one refused. Since 2026-10-21 (the decision)
  `jumper_band_margin` (a length ≥ 0, `WindSteps::jumper_band_margin`,
  default `positions::JUMPER_BAND_MARGIN` 0 m; written only when not 0):
  the jumpers' bands' own margin. `WindSteps::margins()` gives both as
  `positions::BandMargins { span, jumper }` (its `problem()` refuses a
  negative one). `zone::run_zone_check` takes the arc as
  `Option<BandMargins>` (none: no arc), its `ZoneCheckResult` has
  `band_margin: Option<BandMargins>`; `zone_arcs` takes the jumpers
  solved and the margins. Since 2026-11-16 `band_spacing` (a pressure:
  0, or 10…10 000 Pa; `WindSteps::band_levels` a `positions::BandLevels`
  { `spacing`, `count` }, default `BandLevels::DEFAULT`, a level every
  `positions::BAND_SPACING` 200 Pa; written only when not the default;
  older programs refuse a file with it): the swing bands' intermediate
  solved pressures from each side, at most this far apart
  (`BandLevels::at`; 0: none). A file with the first form of that day,
  `band_levels` (a whole number 0…50, a count a side with at least one
  every 200 Pa), reads as `BandLevels::from_count` (`count`: the same
  levels as then) and is written back so until the spacing is set;
  `band_spacing` wins when both are given. `zone::wind_states` adds them as states
  marked `WindState::band_only` (solved for the band, not checked;
  after the case's other states), `zone_arc::ArcCase::levels` (every
  intermediate state of the case, the steps too) and `ArcCase::stepped`;
  `zone::solve_states` solves each distinct state once
  (`positions::solve_key`).
- `[check]` (optional, `CheckScope`): `circuits` (circuit names; empty:
  every circuit; a name the line does not have refused where the list
  is read, `ohl_clearance::rules::circuits_known`, 2026-12-15), `method` (`fe` / `rs`: every section solved by it;
  absent: each section's own), `search_distance` (m: LiDAR points
  farther from the wires are ignored), and since 2026-10-27 `routes` and
  `alignments` (ids; both empty: the whole line; else only the sections
  and jumpers with a structure on one of them,
  `CheckScope::wires_on` / `ohl_line::Line::wires_on`; an id the line
  does not have refused where the lists are read, the first 20 of the
  ids given and of the line's said, then how many more, a route's or
  alignment's name given for its id said as such,
  `ohl_clearance::rules::routes_known` / `CheckScope::routes_known`,
  2026-12-15) — what the
  desktop clearance windows and `ohl zones` solve and read (both through
  `ohl_clearance::zone::run_zone_check`), and since 2026-10-27 the
  circuits, routes and alignments the Clearances window checks with that
  rule file; `ohl line` takes only `method` and `local` of it
  (`--clearance-route`, `--clearance-alignment` instead). Who takes which
  key: `ohl_clearance::check_scope` (`Key`, `taken_by_window`,
  `CheckScope::not_taken`: what a check does not take is said, 2026-12-28). Since 2026-10-28 `cases` (names,
  `*` `?`; empty: every case of the rules, `CheckScope::takes_case`):
  the weather cases the Clearances window runs, and `sections` (ids;
  empty: every section; an id the line does not have refused by the
  windows' scope, `ohl_clearance::rules::sections_known` through
  `ohl_app::check_ui::Scope::why_not`, 2026-12-15; `ohl zones` and the
  zone check do not read it) the sections the Wire tensions, String checks
  and Internal clearances windows take with their circuits and routes,
  kept in their rule files' `[check]` with `local` (2026-11-03, Use local conditions; since 2026-12-22 also read by `ohl tensions` and taken from a preset or an imported file by the Wire tensions window; the old `structure_override`, `section_override` read and ignored), and the Internal clearances window's wind study `wind_study_min` (a pressure, > 0) and `wind_study_cases` (names, `*` `?`; empty: every case of the rules with wind) (2026-11-04, written only when given) (additive, optional:
  a file without it reads as before; `ohl line` and `ohl zones` do not
  take it); that window keeps its wind in `[wind]` (`stepped`, `step`,
  `sides`; since 2026-10-28 `arc`: the wires against each other swung
  together by one wind, `ohl_clearance::wire_arc` — `swings(arcs,
  cases) -> Vec<Swing>` from `zone_arc::zone_arcs`, `Swing::wires(arcs,
  k)` the wires at sample k; `SwingArc::swung` / `swing_reach`; the
  app's `clearance::Input::arc` the bands' margins; the file unchanged).
- The shared results table (2026-10-28): `check_ui::Cell::tip` (optional
  hover text of a cell, app only).
- Wire clearances across cases (2026-10-28, `ohl-clearance`):
  `check_case_pairs(rules, cases, voltages) -> Vec<CasePairCheck>` checks
  the rules between this line's wires with `case_pairs` across the cases
  given (name, wires), as `ohl line --weather` does; `check_case` is
  unchanged (a single case gives the same results). The app's
  `clearance::Report` holds the cases and wind positions checked and per
  rule, measure and wire pair the lowest finding (`Finding::case`,
  `state`, `positions`).
- Speed (2026-10-27, results unchanged): `checks::WireSet::within` lists
  each wire's segments only in the cells as far in plan as a point can
  count (`checks::plan_reach`: the radial reach and the outer radius, the
  vertical band — a screen's by voltage); `Required::radial_reach` (a
  screen: its band, not `SCREEN_DISTANCE`), `Rule::reach_in_plan` (the
  wire-to-wire sets of a rule file holding a screen); a `ZoneRule`'s
  screen only in the vertical measure. `ZoneReport::timing`
  (`ZoneTiming`, `PartTiming`) holds the measured breakdown,
  `zone::breakdown` says it in lines; `zone::time_limit(points)` = 900 s
  + 20 s per million LiDAR points of the rules' classes.
  `ohl_pointcloud::ReadProgress` (`visit_around_with`,
  `PointSource::visit_with`, `Store::visit_with`): the points of the
  blocks listed and decoded so far, for the progress bars.
- `[vegetation]` (optional, 2026-10-20, `VegetationPreset`): settings of
  the vegetation and danger-tree check, each optional — `classes` (LiDAR
  class numbers), `clearance` and `fall_allowance` (a distance, a table
  by voltage or a formula, as `vertical`), `growth_per_year`, `years`,
  `buffer`, `fall_in`, `root_ball`, `fall_through_ground` (since
  2026-11-05), `min_tree_height`, `max_tree_height`,
  `max_base_ground_distance`, `search_distance`, `swing_arc`, and since
  2026-10-21 `cases` (the weather cases the check runs in, names of the
  preset's cases with `*` `?`; written only when given); the wind
  steps are the file's `[wind]`. A file may hold it without any
  `[[rule]]`: a design code's preset of the vegetation check
  ([plugins](plugins.md#vegetation-presets)). Unknown keys are refused.
  Older programs refuse a file with it (an unknown table).
- `checks` (optional, top level, 2026-10-21, `RuleSet::checks`,
  `PresetCheck`): the checks a preset is for, of `vertical`, `radial`,
  `vegetation` (an unknown one refused; written only when given); absent,
  `RuleSet::is_for` tells them from the content (a vertical distance, a
  radial one, `[vegetation]`). Each place takes only its part of a preset
  ([plugins](plugins.md#presets-per-check)). Older programs refuse a file
  with it (an unknown key).
- The desktop Vertical and Radial clearance windows keep their rules next
  to the model, in `<model>.vertical-clearances.ohlr` and
  `<model>.radial-clearances.ohlr` (one `[[rule]]` per row and target
  kind). A window row (`ohl_clearance::zone::ZoneRule`) has its
  `voltages` (kV, 0 for earthed wires; empty: every wire — optional with
  any distance; since 2026-10-21 a list, written as the rule's
  `voltages`, so a rule of several voltages is one row: it was one
  `voltage` per row, a rule listing several read as one row each; the
  file format is unchanged) and an optional `width` of its own (the vertical zone's half width, written as the
  rule's `vertical_band`; none: the window's `Zone.width`); the window's
  `Zone.search` is `[check] search_distance`. Rules refer to LiDAR
  classes by number (`.ohlc` schemes) and to weather cases by name.
- **Results are to the conductor's surface** (derived, never stored):
  `ohl_clearance::Hit::distance` (the CSVs' clearance columns, the
  windows, the sheets), the vegetation distances and fall-in margins,
  galloping gaps, right-of-way offsets and the phase-distance stations'
  d are the distance from the axis less `Wire::allowance` — the
  subconductor's `surface_radius` (half the iced diameter in the case,
  `WeatherCase::iced_diameter`) and the `polyline_error` bound — of each
  wire (`Hit::wire` stays the axis point; what is drawn is
  `Hit::drawn(vertical)` / `ZoneFinding::drawn(measure)`: since
  2026-10-22 a vertical clearance from the target straight up to the
  wire's height, `checks::vertical_mark`, the same x and y at both ends;
  `clearance::Finding::at` in the app holds that point). Both come from the solve:
  (`SpanShape::end_pulls`, 2026-11-10: the wire's pull on each of the
  span's two end clamps, `[Point; 2]`, N, line axes, the whole bundle's —
  the end force of the span's first and last catenary element as solved,
  an output only, derived, never stored or part of a cache key: the
  shapes are not serialised and the memo keys are the inputs; the two
  spans' pulls at a clamp add up to `SectionShape::pulls` there; ruling
  span: the end tension along its curve's end tangent; a broken span:
  zeros.)
  `SectionShape::lifted` (2026-12-17, an output only, never stored): the
  suspension strings the wire lifts, `[LiftedString { structure, set,
  strings (labels; a V's: all), up (N, the pull up at the lower end, the
  whole bundle's, the string's own weight not counted), to_hang (N, the
  force holding the clamp down where the string hangs plumb; none by the
  ruling span, or where that solve failed) }]`; each in `flags` too.
  `solve::LiftedStrings` gathers them over a run's weather cases (each
  string once, its worst and its cases; `add`, `add_called`, `merge`,
  `called`, `retain`, `notes`: one note), `solve::lifted_notes` for cases
  at hand. Kept in `ohl_loads::CaseLoads::lifted` per load case; an uplift
  row of the string check carries `strings::StringRow::lifted`. Nothing is
  added to the line file, the project file or the server's results: the
  notes are text in the lists those have. The balance behind it:
  `ohl_wirefe::{Rolling, Rolled, Equal}`, `Model::solve_rolling`.
  `SpanShape` and `JumperShape` (`ohl-line`) carry `surface_radius` and
  `polyline_error` (`ohl_line::solve::polyline_error`: the largest
  sagitta of a piece on a circle of radius H/w; 0 for a rigid or stiff
  jumper). The radial ground clearance is the samples' shortest
  distance lowered by `checks::sampled_floor`. Until 2026-10 every
  clearance was to the axis, without these.
- **The spans' structures in the exported reports** (2026-12-02,
  additive; no stored format changes): `ohl_line::Line::span_structures(section,
  span) -> [String; 2]` (the section's points `span` and `span + 1`'s
  structures, in the line's direction; empty: no such span, a jumper)
  is the one way they are found. The command-line CSVs gain
  `from_structure,to_structure` after `section,span` (and
  `other_from_structure,other_to_structure` after
  `other_section,other_span`): `ohl line --clearance-csv`
  (`clearance_run::CSV_HEADER`; envelope rows by the wire's name, another
  line's wire empty), `ohl zones --csv` (`zones_run::CSV_HEADER`),
  `ohl tensions --csv` (`TensionReport::csv(rules, line)`),
  `ohl ice-shedding --csv` (`IceSheddingReport::csv(rules,
  line)`), `ohl clearance galloping --csv`, `ohl clearance row --csv`,
  `ohl lidar vegetation --csv` (`vegetation::DANGER_CSV_HEADER`,
  `danger_csv(…, line)`, `questionable_csv(…, line)`), `ohl lidar
  fit-wires --csv`, `ohl thermal clearance-limit|clearance-check --csv`
  (the governing span's, after `span`). Since 2026-12-26 those of
  `galloping`, `row` and `fit-wires` have a row for each section not
  solved: `not checked: WHY` in the first column, the others empty.
  Since 2027-01-01 the last column of `galloping`, of the window's full
  report and of that of the distance between conductors is `status`
  (`ohl_clearance::written::status`): `pass`, `fail`, `not all checked`,
  `not checked` (the row of a section not solved too) or empty. That of
  `row` is `status` too (`written::status_at_most` of the encroachment
  against 0), never empty.
  The app's full reports (Wire
  tensions, Ice shedding, Galloping ellipses, Vegetation's *Export points
  CSV…*) write the same; the tables' *Export CSV…* add `From structure`,
  `To structure` (`Other from structure`, `Other to structure`) as
  export-only columns (`check_ui::ResultTable::export_cols`, `Row::export`).
  Lightning shielding's CSV already had them (`from`, `to`), as had the
  distance-between-conductors reports (2026-12-01). The older per-case
  vegetation CSV (`vegetation::CSV_HEADER`, `to_csv`), written by no
  report, is unchanged.
- **A rule's calculation** (2026-11-01, additive): `[[rule]]`,
  `[[tension_rule]]`, `[[string_rule]]` and the galloping file may hold
  `calculation` — `ohl_line::condition::Calculation` by its file name
  (`max-sag-fe`; the list's label reads too); none: each section's own
  (`ohl_clearance::calculation`: one solve per weather case and
  calculation, the other rules set aside meanwhile). `ZoneRule` carries
  it from the `[[rule]]`; the tension and string rows carry it
  (`calculation`) and their CSV's case column names it ("everyday,
  Initial RS").
- **Galloping results** (`ohl_clearance::galloping`, 2026-11-15; the
  `.ohlg` format unchanged): a pair × method beyond a requirement table
  by voltage, or with a wire without a conductor diameter under a method
  whose axes use it, gets no `GallopingPair` (no row in the window, the
  CLI or its CSV) — `galloping::unchecked` lists them
  (`UncheckedPair { a, b, method, why: Unchecked }`) and
  `galloping::notes(params, wires)` says them ("NOT CHECKED: …"; before,
  the table's last row or d = 0 was taken); the window's `Report` keeps
  their count (`unchecked`, never a pass). `GallopingWire::sag` is the
  larger of the solve's vertical sag and `galloping::swung_sag` (the sag
  in the swung plane); a `GallopingPair`'s `at` may be a loop's middle
  (`galloping::stations_of`), not only a multiple of 1/`stations`.
  `GallopingWire::target` (2026-12-17): a wire of a route not worked on,
  read as a target only — paired with the others, never with another
  target (`galloping_wires` gives `false`; the desktop's galloping window
  sets it for the sections its `run_on::RunOn` does not check).
- **Lightning shielding rules** (2026-10-31, additive): a rule file
  may hold optional `[[lightning_rule]]` tables — `name`, `cases`,
  `shield_cases` (2026-11-01: the shielding wires' weather cases; none:
  the phases' case), `calculation` and `shield_calculation` (2026-11-01:
  `ohl_line::condition::Calculation` by its file name, `max-sag-fe`;
  none: each section's own), `method` (`angle`: `outer_angle`, `inner_angle` °; `sphere`:
  `striking_distance` m or `stroke_current` kA with `distance_a`,
  `distance_b` of r = A·I^b, and `ground_factor` β), `step` (m, default
  5), `shields` (wire types; none: the earthed wires), `targets` (as the
  tension rules') — read as `RuleSet::lightning_rules`
  (`ohl_clearance::lightning::LightningRule`), written back by
  `RuleSet::to_toml`; `checks` may name `"lightning"`
  (`PresetCheck::Lightning`). The check is
  `ohl_electrical::lightning::check` (per span, cross-sections square to
  it, `cross_section::cross_section_reached` leaving out a wire that does
  not reach a cut): `Report { rows: Vec<Row>, cuts: Vec<Cut>, notes }`;
  a `Row` per phase, span, rule and case (length exposed, worst place,
  depth, margin: the angle needed or r_max with its current, the exposed
  parts as world polylines), a `Cut` per cross-section (its plane, the
  ground, the shielding wires and phases, the covered zone's boundary,
  sphere centres; 2026-11-15, additive: `at_structure`, the structure's
  id for the cut taken at each of the span's two structures —
  `cross_section::cross_section_at_structure`, a wire taken at its clamp
  within half a step of the plane — `null` for a cut at the middle of a
  step; a `Row`'s `worst_along` may now be 0 or the span's length); its CSV `rule, method, case, section, span, from, to,
  phase, span_length_m, exposed_m, worst_along_m, worst_depth, margin,
  current_ka, status` (2027-01-01: `exposed`, `covered` or `not all checked`);
  `ohl lightning --json` writes the `Report`
  (2026-11-15: but not its `cuts_of`, the rule × case pair the `cuts`
  belong to — the last checked — kept for the window to say when a row's
  drawing is another pair's). The app keeps the window's rules in
  `<model>.lightning-rules.ohlr`, its user guide page is
  `user-guide/lightning-shielding` (`lightning::GUIDE`); the 3D layer
  `Layer::Lightning` (`lightning::scene`).
- **Ice shedding rules** (2026-11-02, additive; roadmap O13): a rule
  file may hold optional `[[ice_shedding_rule]]` tables — `name`,
  `cases` (the iced cases, patterns; none: every case with ice), `bare`
  (a weather case's name; none: each iced case without its ice,
  `WeatherCase::without_ice`), `calculation` (as the tension rules'),
  `method` (`simplified`, the default, or since 2026-12-27 `dynamic`, the
  wire followed over time: `ice_shedding::Method`; below), `shedding` (`one`, the default: each span
  alone, its iced tension held; `all`: every span of the wire, the bare
  case solved — `ice_shedding::Shedding`), `factor` (the rebound factor,
  > 0; when not given `Shedding::default_factor`: 2.25 with one span
  since 2026-12-30, before that 2; 2 with every span), `distance` (required, as a rule file
  writes a distance: fixed, `by_voltage` or a formula; above 0),
  `pair_voltage` (`higher` default, `sum`, `difference`), `targets` (the
  wires that shed, as the tension rules') — read as
  `RuleSet::ice_shedding_rules`
  (`ohl_clearance::ice_shedding::IceSheddingRule`), written back by
  `RuleSet::to_toml`; `checks` may name `"ice-shedding"`
  (`PresetCheck::IceShedding`). The check is
  `ohl_clearance::ice_shedding::check` (what to solve:
  `ice_shedding::solves`; `keep` the sections that may shed, `targets`
  since 2026-12-17 those that shed too but are compared with the kept
  sections only, the wires of routes not worked on): `IceSheddingReport { rows:
  Vec<IceSheddingRow>, jumped: Vec<JumpedSpan>, notes }` (serde), a row
  per jumping span, other wire of its span — or, since 2026-12-06, of a
  neighbouring span (one structure shared, another section) where the
  jump brings the two closer by `NEXT_CLOSER` (1 mm) or more
  (`check_spans` returns `Checked` = rows, jumped spans and `[left out,
  of them closer than required already as iced]` for the neighbouring
  pairs, said in a note) —, rule and iced case (`rule`,
  `case`, `bare`, `calculation`, `section`, `span`, `other`,
  `other_span` — spans from 0 —, `rise`, `jump`, `before`, `after`,
  `required` m, `kv`, `at` fraction, `points` the closest points), the
  smallest margin first; a `JumpedSpan` per jumped span (`rule`, `case`,
  `section`, `span`, `points`, `short`). Its CSV `rule, case, bare_case,
  section, span, other_section, other_span, factor, rise_m, jump_m,
  before_m, after_m, required_m, margin_m, status, at_fraction, x, y, z,
  other_x, other_y, other_z` (spans from 1); `ohl ice-shedding`. Every
  report's notes start with `ice_shedding::NOT_MEASURED_NOTE` (another
  line, the jumpers and the structures not measured) and say a rule
  using the default factor (`factor_note`), since 2026-12-06, and since
  2026-12-29 the sections of unequal spans that a rule with one span alone
  makes jump. The app
  keeps the window's rules in `<model>.ice-shedding-rules.ohlr`; the 3D
  layer `Layer::IceShedding` (`ice_shedding::scene`); the panel
  `Panel::IceShedding`.
- **Ice shedding followed over time** (2026-12-27, additive; roadmap O13):
  `method = "dynamic"` in an `[[ice_shedding_rule]]`
  (`Method::Dynamic`, `ohl_clearance::ice_shedding::over_time`, by the
  crate `ohl-ice-drop`), and optional with it only `damping = { percent,
  source }` (`IceSheddingRule::damping: Option<Damping { share, source }>`,
  a share of the critical damping at the slowest swing, 0 to below 100 %,
  the source required). The keys are new: the files without them read, and
  are written, as before; an earlier version refuses a file that holds them
  (`method "dynamic": use simplified`). `factor` is not used with it (nor
  written when it is the default), `shedding` neither: each span of a
  section alone and every span at once are always calculated, twice where
  the objects on a span carry ice (it falls, it stays). What a check is
  asked is `ice_shedding::Ask` (its `failed: &[Failed { label, section, why }]`,
  2026-12-28, the sections a solve gave no shape of); `check` as before,
  `check_told(&Ask, &over_time::Progress, &Budget)` tells how far it has
  got, `over_time::planned(&Ask) -> Option<Planned { sections,
  calculations, seconds: [from, to] }>` how much there is to do. In the
  report, all left out when empty, so that a saved run of the simplified
  method is written as before and an older one is read:
  `IceSheddingRow::over_time: Option<When { shed: Shed { spans, every,
  objects_keep_ice }, time }>` (which calculation came closest, and when; `rise`
  the span's at rest and `jump` its greatest height in that one, `after`
  the least at any moment), and `IceSheddingReport::over_time:
  Vec<SectionJump { rule, case, section, spans: [SpanMost { span, rise,
  sideways, pull_iced, pull? }], strings: [StringMost { structure, label,
  dead_end, iced, pull?, force? }], calculated: [Calculated { shed,
  no_result?, seconds, bars, change, distance_change }] }>`, each largest a
  `Most { value, when }`. A `JumpedSpan` holds the greatest height of each
  place and, since 2026-12-28, `nearest?: [ComesNearest { points, places:
  [on it, on the other], other, other_span, after, required, when }]`: the wire
  at the moment it comes nearest, for each distance too short and for the wire
  of its own span with the smallest margin (from `ohl_ice_drop::Nearest::shape`, at most 64 pieces); left out
  with the simplified method and where no wire comes nearer, and a report
  without it is read. `over_time::expected(&Ask)` counts like `planned`
  before anything is solved (it does not look at `Ask::solved`). The CSV then ends with two columns more, `shed, time_s`, and
  `factor` is empty in these rows. What has no result is a note `NOT
  CHECKED` (`not_checked::MARK`): the check is NOT ALL CHECKED.
- **Tension rules: other limits, sag to limits** (2026-11-11, roadmap
  O22 item 3): a `[[tension_rule]]` may give, in place of `factor`,
  `tension` (a force) or `catenary_constant` (a length: H over the bare
  weight per metre of the wire as strung, the measure then horizontal) —
  `TensionRule::{tension, catenary_constant}` (`Option<f64>`, N and m),
  `TensionRule::limit() -> RuleLimit`, `measured()`, `allowed(rts,
  weight)`; exactly one limit (`RawTensionRule::resolve`). Rule file
  version **2** (`RULE_FILE_VERSION`), written only by a set with such a
  rule (`RuleSet::to_toml`, else 1). The CSV gains a last column `limit`.
  `tension::sag_to_limits(line, library, rules, weather, sections,
  filter, budget) -> SaggedToLimits { sections: [SagToLimits { section,
  stringing?, governing?, usages, trials, stopped, notes }], line, notes
  }`: per section in the blocks the largest `Stringing::Tension` (its
  temperature and `condition` kept) within the rules, by bisection on
  the rows of `check` (`span_rows`, one implementation), each section
  alone (`solve::solve_one`); no state is kept — `ohl tensions
  --sag-to-limits [--sections] [--write] [--user] [--seconds]` writes the
  stringings back (a line file rewritten from the stored line; a project
  through `Command::SetStringing`). Validation calculation
  `line.sag_to_limits`.
- **Tension rules** (2026-10-22, additive): a rule file (`.ohlr`) may
  hold optional `[[tension_rule]]` tables — `name`, `cases` (patterns;
  none: every case), `factor` (> 0: the allowed tension is factor × the
  wire type's RTS), `measure` (`max`, the default: the tension at the
  span's most tensioned support, `SpanShape::max_tension`; or
  `horizontal`), `targets` (`{ wire_types, systems, circuits }`, each
  optional; none: every wire) — read as `RuleSet::tension_rules`
  (`ohl_clearance::tension::TensionRule`), written back by
  `RuleSet::to_toml`; files without them read unchanged. `checks` may
  name `"tension"` (`PresetCheck::Tension`). The check
  (`tension::check`) gives `TensionReport` rows (rule, case, section,
  span, wire type, tension, RTS, allowed, usage, the marked point), its
  CSV `rule, case, section, span, from_structure, to_structure,
  wire_type, measure, tension_n, rts_n, factor, allowed_n, usage_pct,
  status, x, y, z, limit, parameters` (`parameters`: the set of parameters
  the row is the worst under, empty for a section of one set; added
  2026-12-30). The app keeps the
  window's rules in `<model>.tension-rules.ohlr` among the project's
  clearance rules. Since 2026-10-22 too, a span above its wire's RTS
  adds a warning to `SectionShape::flags` (`solve::rts_flags`,
  `solve::above_rts`).
- **String rules** (2026-10-24, additive): a rule file may hold optional
  `[[string_rule]]` tables — `name`, `cases` (patterns; none: every
  case), `strings` (`all`, the default, `suspension` or `strain`),
  `voltages` (kV of the strings' sections; none: every voltage), `load`,
  `swing`, `uplift` (booleans, default true: the strings' own maximum
  load and swing limits, the suspension strings going slack), and the
  rule's own `max_swing_deg`, `max_swing_across_deg`,
  `max_swing_along_deg` (optional, above 0° and at most 180°) — read as
  `RuleSet::string_rules` (`ohl_clearance::strings`); a preset declares
  the check with `checks = ["strings"]`. The solved strings
  (`SectionShape::strings`, `StringState`) carry `strain` (a dead end as
  the solve treats it), new. Since 2026-11-14 `load` also checks **post
  ratings**: `strings::check(line, solved, posts, rules, filter)` takes
  the fixed posts' loads per case (`PostCase` = case, calculation,
  `&[ohl_line::post::PostLoad]`, from `ohl_line::post::post_loads`), and
  `Measure` gains `Cantilever` and `Compression` (`Measure::is_force`): a
  fixed post's cantilever load (`PostLoad::cantilever`, its bending at
  its base over its length), compression and tension (`max_load`), each
  against its rating where given; a hinged post's compression from its
  solved force, and no uplift row for any post. Since 2026-12-06
  (additive) a string rule's optional `strength_factor`
  (`StringRule::strength_factor: Option<f64>`, at least 1;
  `StringRule::factor()` 1 when none): every force limit — `max_load`,
  a post's cantilever, compression and tension ratings, a string's
  `compression` for uplift — is the rating divided by it
  (`StringRow::limit` holds the divided limit, `usage` = value × γM /
  rating); `StringReport::strength_warning(rules)` gives the
  description *Failing loads compared without a strength factor* (since
  2026-12-08: what is compared, what EN 50341-1:2001 10.7 asks, what to
  do — in place of the bare *NOT ON THE SAFE SIDE*) while a rule without
  one has a force row whose rating is a failing load (`StringRow.rating`;
  a design value is compared as given, `StringRow::divided_by` 1); the
  window shows it above the results, `ohl strings` prints it as a
  warning; the CSV gains `strength_factor` after
  `limit_from` (the factor of a force row, empty for the others) and,
  since 2026-12-08, `rating`, and since 2026-12-31, last, `parameters` (the
  set of parameters the row is the worst under, `StringRow::under`; empty for a
  string of one set). `strings::check` takes one set per section;
  `strings::check_one_set` per set and `strings::worst_of_sets` take all. A rule
  file with a strength factor is written as **version 2**
  (`RuleSet::written_version`), one without as before.
- **Internal clearance rules** (2026-10-25, additive): a rule file may
  hold optional `[[internal_rule]]` tables — `name`, `cases` (patterns;
  none: every case), `voltages` (kV of the parts' sections; none: every
  electrified part), `distance` (a requirement, required), `conductors`,
  `jumpers`, `string_ends` (booleans, default true) and `reach` (a
  length above 0, default `"20 m"`) — read as `RuleSet::internal_rules`
  (`ohl_clearance::internal::InternalRule`), written back by
  `RuleSet::to_toml` (defaults left out); a preset declares the check
  with `checks = ["internal"]` (`PresetCheck::Internal`). The check
  (`internal::check`) takes the solved sections and jumpers per case,
  the bodies (`StructureBody`: per structure its `BodyMember`s — id,
  centre line, solid triangles, project coordinates; the CLI builds them
  from `ohl_structures_fe::drawn::Bodies`, a pole as one member `pole`),
  the rules, the case overrides (`ohl_weather::CaseFilter`; the desktop passes an empty one since 2026-11-03) and a
  budget; it gives `InternalReport` — `rows` (`InternalRow`: rule, case,
  structure, `Part` = `Conductor { section, span }` / `Jumper(id)` /
  `JumperOther(id)` (since 2026-12-17: nearer in its other stable shape in
  still air, `JumperShape::other_still`; "jumper J1, other shape") /
  `StringEnd { label }`, nearest member, distance to the wire's surface,
  required, `to_surface`, the two nearest points; the smallest margin
  first), `not_checked` (structure, why: level 1) and `notes`. CSV
  `rule, case, structure, part, member, distance_m, required_m,
  margin_m, to, status, x, y, z, member_x, member_y, member_z, parameters`.
  Since 2027-01-01 a section on routes of several parameter sets is checked under
  each: `internal_sets::Sets::of(line, insulators, with_body)` (none: a line of
  one set), `Sets::solve(..)` per weather case a `CaseSets`, given to the check as
  `SolvedCase::sets`; the jumpers' states from `ohl_loads::jumper_ways::JumperWays`
  (at most `MAX_STATES`, 64, of jumpers solved together). `InternalRow::under`:
  the sets of the worst (`Under`: `words`), `case_words()` the case with them, the
  CSV's last column `parameters`. In memory only: no file changes.
- **The zones and the positions under every parameter set** (2027-01-01, in
  memory only, no file changes): `ohl_clearance::pass::Pass` is the line in one of
  the states its routes' parameters give (as drawn, the sections of another set,
  a combination of jumpers: `jumper_ways::Way`, `JumperWays::each`).
  `zone_run` and `positions::solve_positions` run their solves once per state; the wires of
  another set are positions after those as drawn. `ZoneFinding::under` and
  `positions::Position::under` (`internal_sets::Under`; none: as drawn) name the
  parameters. The CSV of `ohl zones` and of `ohl clearance row` has a column
  `parameters` (the last, of `row` before its `status`) on a line whose routes have parameters of their own, and is as
  before on every other; the danger trees' has the words in `grow_position` and
  `fall_position`. `blowout::worst_of_sets`: the right of way.
- **Internal clearances, the insulation condition** (2026-11-11):
  `[[internal_rule]]` takes an optional `insulation = "low"` / `"high"`
  (`InternalRule::insulation`: `ohl_line::electrical::InsulationLevel`?;
  `takes_insulation`, `label` — the rule's name with the condition, in
  the rows, the CSV and the command line —, `describe_parts`). A rule
  with it takes only the parts of sections whose system has that level
  (`System::insulation`, high when not given; in `internal::check` the
  per-rule filter beside `takes_voltage`); without it every part, as
  before. `internal::no_rule_for_insulation`: the note "NOT CHECKED, NOT
  ON THE SAFE SIDE: no internal rule for <circuit> (insulation …)" for a
  circuit whose voltage only rules of the other level take. Rule file
  **version 2**, written only when a rule has the key
  (`RuleSet::written_version`); older files read unchanged. The window's
  rule editor: `internal_clearances::insulation_ui`, `INSULATION_HELP`.
- **Internal clearances, the volumes on the strings** (2026-10-25,
  additive): `[[internal_rule]]` takes `shapes` (default true) and an
  optional `distance_wind` (a requirement for the cases with wind;
  `InternalRule::required(kv, wind)`; since 2026-11-09 with the height,
  `required(kv, wind, h)`, for the optional `altitude`). `internal::check` now takes the
  cases as `SolvedCase { name, wind, sections, jumpers }` and the
  strings with volumes (`StringFit`: structure, label, the assembly's
  `StringVolumes` with the string's own shapes merged, its still-air top
  and wire point, the structure's orientation; `internal::string_fits(line,
  insulators)`); `Part::Shape { label, shape, copy }`;
  `InternalRow::grounded` names a grounded shape nearer than every member
  (`InternalRow::against()`: the member column's text, `shape string S1
  …`). The geometry is `ohl_clearance::volumes` (`Convex`, `separation`
  — GJK, a lower bound —, `place`, `StringAt`, `Placed`, `Convex::mesh`
  for the views).
- **Requirements** (`ohl_clearance::rules::Requirement`): `vertical` /
  `radial` are a distance (`"7 m"`, `Fixed`), a table
  (`{ by_voltage = [[up to kV, "m"], …] }`, `ByVoltage`: voltages ≥ 0
  and increasing, the first row the voltage does not exceed; above the
  last row an error) or a formula
  (`{ base = "m", per_kv = "m", above_kv = kV }`, `Formula`: base +
  per_kv · max(0, U − above_kv); `per_kv` written as a length, m per kV).
  `Requirement::to_toml` writes each form back exactly;
  `Requirement::problem` is what an editor reports (distances above 0,
  rows increasing). Since 2026-10-20 a window row's `distance`
  (`ZoneRule::distance`) is such a `Requirement` too (was a distance in
  m): a rule by voltage stays one row (imported and written as it is),
  each wire checked with its voltage's distance (`WireResult::required`;
  `ZoneFinding::required` is the wire's); a table not reaching a wire's
  voltage is an error of `check_zones`.
- **Swing arcs in the clearance windows** (2026-10-20; derived, never
  stored): `zone::wind_states` adds each windy case's still air when the
  arc is on; `zone::arc_cases` names the positions of each case's arc
  (`ArcCase`: still, full left, full right), `zone::zone_arcs` makes one
  `ZoneArc` per span (its still wire, its `SwingArc` — a band since
  2026-10-21 — its largest radius); `check_zones` takes them (`&[]`: none) and
  `run_zone_check(…, arc, …)` makes them. A finding on the arc has
  `ZoneFinding::arc` = the angle (degrees from the downward vertical
  about the span's axis, positive to the right looking along the span)
  and `state` = its case's still air (`ZoneFinding::position` /
  `wind` say it in words). `ZoneCheckResult` has `arcs` (the cases) and
  `arc_spans`. The `ohl zones` CSV has a last column `arc_deg` (empty
  off the arc; on it `wind_pa` is the case's pressure, `wind_from`
  `arc`).
- **Point and ground checks, speed** (2026-10-20, numbers unchanged bit
  for bit): `checks::PointCheck` keeps `best` (the smallest clearance
  per wire and measure), `PointCheck::only(vertical, radial)` (the zone
  windows work out their one measure), `eval` / `apply` (a point's
  `PointEvent`s worked out on any core from a snapshot, applied in the
  points' order); `checks::GroundMax` (the highest ground per 5 m cell,
  in 64 × 64 tiles) bounds `ground_check` / `ground_check_with`, which
  checks the wires on every core. `checks_reference.rs` keeps the
  earlier code for the tests that compare them.
- The Clearances window's rule editor (`ohl-app` `rule_editor`) edits a rule
  file in place with `toml_edit` (names, `vertical`, `radial`, rules
  added and removed, a value's trailing comment kept; an unchanged
  requirement keeps its text); a project's rule file is written as one
  `put_library_file` (one command, undone by Undo).
- **Danger trees** (2026-10-20; derived, never stored in the project):
  `ohl_clearance::vegetation::VegetationParams` — `clearance`,
  `growth_per_year`, `years`, `buffer` (b), `fall_in`, `root_ball` (k,
  0 = as before), `fall_through_ground` (2026-11-05, default false: the
  trunk rests on the ground; true: it turns on to −90°), `fall_allowance`
  (A), `min_tree_height`,
  `max_tree_height`, `max_base_ground_distance` (`Option`, m: a tree
  base only with a TIN vertex within it in plan; none = no limit), `keep`
  — all inputs of a run (command-line flags, the window's fields), not
  saved. Defaults since 2026-10-20 (`Default`, the command line and the
  application alike): `DEFAULT_ROOT_BALL` 0.05, `DEFAULT_FALL_ALLOWANCE`
  2 m, `DEFAULT_MAX_BASE_GROUND_DISTANCE` 5 m, and
  `DEFAULT_SEARCH_DISTANCE` 50 m for the corridor read (`--corridor`,
  the window's search distance); before, 0, 0, none and 60 m
  (`PROPOSED_ROOT_BALL` 0.1 in the application, removed). Unbalanced ice:
  `positions::UnbalancedIce` — `CaseIce`, `ExtraThickness(m)`,
  `ExtraLoad(N/m per wire)` (until 2026-10-20 `Extra`, the whole
  bundle's), `Concentrated(N, the bundle's)`; `UnbalancedIce::cases`
  gives the section's and the span's weather case, solved by
  `ohl_line::solve::solve_section_span_cases`. The wire
  positions are `ohl_clearance::positions::Positions`: `cases` (names),
  `spans` (`Span`: the span's `Wire`, its `Axis` A₁A₂ through the
  attachments, its positions, its capsule and `Bands`), `positions`
  (`Position`: span, case, `PositionKind` — `case`, `left`, `right`,
  `arc`, `ice`, `ice left`, `ice right`, and since 2026-10-20 `still`,
  `left (step)`, `right (step)` of a stepped wind
  (`PositionOptions::wind_steps`, a `rules::WindSteps`) with its
  `pressure` (Pa), and since 2026-12-14 `still, the jumper's other shape`
  (`PositionKind::OtherStill`, `JumperShape::other_still_shape`) — and its `Shape`: a solved
  `WireShape` or a `SwingArc` with its stations and the three wires'
  points at each), `notes`. Since 2026-10-21 a `SwingArc` is a band:
  `SwingArc::place(s)` gives an `ArcPlace` with `centre`, `radius` (the
  largest of the three, R), `inner` (the smallest, r), `from`, `to`;
  `SwingArc::nearest` is 0 inside the band; `outer` and `allowance()`
  include the band's margin (every distance taken that much smaller):
  `positions::BAND_MARGIN` (0.15 m) by `SwingArc::new`, any ≥ 0 by
  `SwingArc::with_margin` (2026-10-21; `margin()` gives it);
  `thickness()` and `line_at_radius(φ, t)` (t from the
  inner, 0, to the outer radius, 1) are new. `PositionOptions::jumpers`
  (2026-10-21, default false; the safety volumes set it): the jumpers too,
  each a span of its own (section `jumper:<id>`, span 0, its axis from
  its first to its last point as first solved, blown left) at its solved
  positions in every solve (left, right, every step; still air when the
  arc is off) and, with `swing_arc`, a `PositionKind::Arc` position of
  its own (`positions::jumper_band`: the band about the line through its
  end clamps blown left; a jumper without one keeps its still air, kind
  `still`, noted). `PositionOptions::band_margin` (2026-10-21, default
  0.15 m; `PositionOptions` no longer derives `Default`, its `Default`
  sets it): every span's band's margin; `PositionOptions::jumper_band_margin`
  (2026-10-21, default 0 m): every jumper's band's;
  `PositionOptions::band_levels` (2026-11-16, a `BandLevels`, default
  a level every 200 Pa): the bands' levels a side. `SwingArc` holds,
  besides its three positions' points per station, its levels' envelope
  per station (smallest and largest radius and angle;
  `SwingArc::with_levels`, `level_count()`, `lift()`, `above_axis()`);
  `jumper_band_levels` the jumpers'. `Positions::solves` (2026-11-16):
  the line solves asked for and made (each distinct solve once:
  `positions::solve_key`, the case without its name, description and
  tags; `family_key` the same without its pressure; `solve_count` counts
  without solving). A span whose band does not hold its wire (lifted
  above its axis, or no band) gets its 10 Pa steps as `StepLeft` /
  `StepRight` / `Still` positions when the steps are off (noted). `VegetationParams::clearance_by_voltage` and
  `allowance_by_voltage` (a `rules::Requirement`, else `clearance` and
  `fall_allowance`) give each span its distance by its wire's voltage
  (`VegetationCheck::required`). `VegetationParams::rectangle` (2026-12-25,
  `Option<vegetation::Rectangle { across, up }>`, each a `Requirement`;
  none, the default: radially) asks for a horizontal and a vertical
  distance instead of the clearance: `required` is then the horizontal
  one, `VegetationCheck::required_up` the vertical one, a `VegPoint` has
  `rectangle: Option<positions::rectangle::RectangleGap>` (`margin`,
  `across`, `up`, `at`; from `positions::Shape::in_rectangle`), the CSVs
  two more columns (`vegetation::RECTANGLE_COLUMNS`). Results per span:
  `vegetation::WireVegetation` (counts, `nearest`, `worst_fall`,
  `worst`; with `keep_all` every grow-in and fall-in point beside them as a
  `Found` — point, its class, grows, falls and (2026-12-25) the margin of
  each, position, fall position, a tree's base — in a `FoundBySpan`, below),
  `nearest` and `worst_fall` of equal ones the first by x, y, z and class
  (2026-12-28), each `VegPoint` with its `position`, `fall_position`,
  `fall_point` (indices into `positions`) and the `required` clearance
  applied. Since 2026-11-11 the **questionable points**
  (`vegetation::Questionable`: `point`, `class`, `span` — the nearest in
  plan —, `distance` in plan from its swept volume, `why`:
  `NoBase::NoGroundBelow` / `GroundPointTooFar`): the points without a
  tree base within `VegetationParams::fall_reach` of a span in plan,
  where a ground surface was given — `VegetationCheck::questionable_points`
  (all) and `VegetationCheck::questionable()` (the nearest
  `QUESTIONABLE_KEPT` = 10 000, nearest first, the same however the
  points were shared between threads); `vegetation::questionable_note`
  (the report's "NOT CHECKED, NOT ON THE SAFE SIDE: …") and
  `questionable_csv` (rows appended to the danger CSV, the kind
  `questionable: <why>`). `without_ground` and `ground_too_far` count as
  before. The danger CSV
  (`vegetation::DANGER_CSV_HEADER`) has a row per kept point with its
  case and position; the older per-case CSV (`vegetation::CSV_HEADER`,
  `to_csv`) remains for a single case. Isoclearance lines:
  `isoclearance::IsoParams` (`interval`, `max_level`, `spacing`,
  `coarse`), `Contour` (`level`, `points` on the ground, `closed`);
  written as GeoJSON (LineStrings, `level_m`, project coordinates, `crs`
  when known), CSV (`level_m,line,vertex,x,y,z`) or DXF; on drawings
  `ohl_drawing::RouteDrawing::isoclearance` (traces along the route) on
  the layer `OHL_ISOCLEARANCE` (`ohl_drawing::model::Layer::Isoclearance`).
  The application's layers `GrowIn`, `FallIn`, `Isoclearance`
  (`ohl-app` `scene::Layer`; since 2026-12-25 `Questionable` beside them,
  the points of `Report::questionable`) draw `vegetation::Overlay`; its drawings
  export carries the last run's lines (`drawings::IsoLines`).
- **Work sites** (2026-12-25; derived, never stored):
  `ohl_clearance::work_sites` — `Finding` (`point`, `class`, `span`: a
  number of the caller's, `grow` and `fall`: its margins), read one at a
  time from a list of them (the trait `Findings`: `count`, `at`, `get`;
  since 2026-12-27, see below); `work_sites(findings, distance)` →
  `WorkSites` (`distance`, `sites`, the worst first, `site_of` per
  finding), a `WorkSite` with `findings` (places in the list, the worst
  first), `points`, `grow_in`, `fall_in`, `worst_grow`, `worst_fall`
  (places in the list), `spans` (number, findings), `centre`, `heights`,
  `outline`, `length`, `width`, `area`; `SpanName` (`section`, `span`,
  `structures`) from `span_names(positions, line)`; `spans_words`,
  `sites_csv`, `site_points_csv`. In the window: `vegetation::Report::
  findings`, `span_names`, `vegetation_sites::SitesView`. For maps:
  `ohl_reports::gis::vegetation_layers(&gis::Vegetation { findings, sites,
  names, questionable, unchecked })` → the layers `vegetation_points`,
  `work_sites`, `work_site_outlines`, `questionable_trees`, before them
  `sections_not_checked` (`what`, `section`, `found`) where there are
  (`gis::Unchecked { section, found, along }`, 2026-12-29), written by
  `gis::shapefiles` and `gis::kml` as the reports'.
- **The points found too near, held small** (2026-12-27; derived, never
  stored): `ohl_clearance::found` — `FoundList` (in blocks of 4 096: a
  coordinate as whole steps of the points' grid, `Steps { per, origin }`,
  where that gives it back bit for bit, else as it is; class, span, kinds
  and positions in the fewest bytes that hold the block's; margins and the
  tree's foot as they are), `FoundBySpan` (a run's with `keep_all`, by
  `VegetationCheck::finish_found`: `of_span(k)`, `get(i)`, in the order
  x, y, z, then as they were checked), a `Findings` as well. In the window
  `found_points::FoundPoints` holds `Report::grow` and `Report::fall`, shared
  with the drawing; `found_points::Paired` reads both as the work sites'
  findings. A saved run and every report are as before.
- **The points of the tree check a batch at a time** (2026-12-29;
  derived, never stored): `ohl_io::vegetation_batches::check(check,
  &Batches { source, pieces, classes, origin, ground, size, limit, cancel,
  progress })` reads the points and gives them to
  `VegetationCheck::visit_parallel`, `size` at most held, each a `Point`
  (whole millimetres from `origin`, its class; `millimetres`, `metres`). The
  window (`ohl-app/src/vegetation.rs`, 2²⁰ points) and `ohl lidar vegetation`
  (2²² points, beyond its 16 million held) both use it. `Pieces::along(line,
  width, side)`: the strip along the spans in the pieces it is read in, each
  the strip of the spans whose middle lies in one square of `PIECE` = 2 000 m;
  a point in several belongs to the first; `finished(section, done)`: every
  point within `width` of its spans is checked once the first `done` pieces
  are (`Pieces::whole`: one piece, `ohl lidar vegetation`). It gives `Ended {
  pieces, early }` (`Early::{Stopped, Limit}` and the check's words).
  `Progress` (`share`, `points`, `estimate`), `PointSource::count_in(area,
  classes)` (the points of the stored squares; none for a COPC file or
  tiles). In the window `vegetation_run`: `Count` (the points before Run),
  `Going` (the footer), `How::limit`, `Early` (kept in `Report::early`).
- **Point rules a stretch at a time** (2026-12-27; derived, never stored):
  `ohl_clearance::stretches` — `PointRules::of(rules, case, wires, targets)`
  and `check(rules, wires, stretch)` for each `Stretch` (`feed`: its points
  in the order of their source, `squares`: where they are), then
  `ohl_clearance::case::check_case_with(…, Some(point rules))`: what
  `check_case` gives with every point at once. The reading itself is
  `ohl_io::rule_points` (`RunPoints::by_stretches`, `Unfinished`: why it
  ended early) with `ohl_io::packed_points`, the same for OHL-Design and
  `ohl line` (2026-12-30; there `rule_stretches`: every position solved
  first, `Ahead`).
  `ohl_thermal::limit::Targets::at_section` tells which section is searched
  next.
- **Clearance presets** of design-code plugins are such rule files,
  `<plugin>-<name>.ohlr` among the project's rule files, each with a
  weather case file of the same name among its weather case files (the
  cases its rules name); the rule tables' Preset dropdown lists them (*This project*).
- **Rule presets** of design-code plugins (optional `rule-presets`
  export, 2026-10-20) are rule files of any targets with a description and
  optional weather cases (`ohl_io::codes::RulePresetChecked`); the app
  reads them from the plugins when a check window with rules
  opens (the rule tables' Preset dropdown; in the Clearances window merged into
  the chosen rule file or replacing its rules, the preset's tables copied
  as written); the project's own presets are read into the same form
  (`ohl-app` `rule_table`, 2026-10-28); `ohl code generate` and `ohl code
  rule-presets --out` write them as `<plugin>-rules-<name>.ohlr` (and
  `.ohlwc`). Applied in the app, a preset's weather cases are matched to
  the project's by physics first, then by name (2026-10-21, `ohl-app`
  `preset_cases::Plan`): the rules rewritten to name an equivalent
  project case, only the others created (`"<name> (preset)"` on a name
  clash).

### Structure type (`.ohls`)

Source: `crates/ohl-structures/src/structures.rs`. All positions in
**local axes**. Full reference: [Structure library](../user-guide/structure-library.md).

| Field (TOML key) | Type | Unit | Meaning |
|---|---|---|---|
| `format`, `version` | optional | — | `"ohl-structure"`, 1 to 7 (`STRUCTURE_FILE_VERSION`; 7 adds a load case's two parts `[[load_case.line]]` and `[load_case.structure]`, written only when a case has them, the file raised after any edit leaving one (`ohl_structure_edit::PARTS_VERSION`); 6 adds the body generators' options in `[[generator]]`, a member's `bending` and `check` (written only when a member uses them) — and anything else added before the next release —, written only when a generator uses one (`ohl_structure_edit::body::OPTIONS_VERSION`), and the recipe quantities `structure_wind` and `structure_wind_factored` in `[[load_case.load]]`, the file raised to the same 6 after any edit leaving such a load (`raise_for_line_pressures`); 5 adds the member kind `tension`, written only when a member is made `tension`; 4 adds a string's optional limits `max_load`, `max_swing`, `max_swing_across`, `max_swing_along`, not checked — written only where given (the structure application raises the file to 4 when one is set, `ohl_structure_edit::raise_version`); 3 adds `group`, `made_by`, `[[generator]]`, `[[symmetry]]`, the `[pole]` table and an extension's `node`, `member` and `leg` tables, written by the structure application — it raises a file's `version` when it writes them; older versions read as before; the later versions with what they add, in their rows — 18 (2026-11-18, third round) adds `[default_bolt_minimums]`, `DEFAULT_BOLT_MINIMUMS_VERSION`; 19 `self_weight_from`; 20 (2026-11-19) adds a plate's own bolts onto the leg, `[plate.leg_bolts]`, `PLATE_LEG_BOLTS_VERSION`; 21 (2026-11-19), the bolt grades, `[[bolt_grade]]` and a member's `bolt_grade`, `BOLT_GRADE_VERSION`; 22 (2026-11-19, the joint layout's J2b), a bent plate, `[plate.bend]`, `PLATE_BEND_VERSION`, written only when a plate is bent; 23 (2026-11-20, the joint layout's L2), the member a plate lies on, a plate's `on`, `PLATE_ON_VERSION`, written only when a plate names one; 24 (2026-11-22, the joint layout's L14), the member whose own end bolts hold a plate, a plate's `held_by`, `PLATE_HELD_BY_VERSION`, written only when a plate names one; 25 (2026-11-22, the joint layout's L15), a plate between the angles of the built-up member it is on, a plate's `between`, `PLATE_BETWEEN_VERSION`, written only when a plate says so; 26 (2026-11-24, the joint layout's L20), a plate's own bolts onto a second member (a level plate across two horizontals), `[plate.also_bolts]`, `PLATE_ALSO_BOLTS_VERSION`, written only when a plate gives them; 27 (2026-11-25, the joint layout's L24), the structure's own detailing practice, `[layout_practice]`, `LAYOUT_PRACTICE_VERSION`, written only when the file has one; 28 (2026-11-25, the joint layout's J7b), a weld's sides, `[[plate.weld]] sides`, `WELD_SIDES_VERSION`, written only when a weld gives them; 29 (2026-11-26, the joint layout's L31), a joint's review tick, a `[[node]]`'s `reviewed`, `REVIEWED_VERSION`, written only when a joint is ticked; the newest, 30 (2026-11-26, the joint layout's L29), the detailing practice's plate thickness rules, `[layout_practice.plates]` `least_thickness` and `thicknesses`, `LAYOUT_PRACTICE_THICKNESS_VERSION`, written only when the file's practice gives one; 31 (2026-11-27, the joint layout's L33), the second plate of a member end lying between two plates, `[plate.paired]`, `PLATE_PAIRED_VERSION`, written only when a plate gives one; the newest, 32 (2026-11-28, the joint layout's L34, lap first), a member end's `cut` below 0 — its steel past the work point, lapped onto the flange of the member it bolts onto —, `connections::CUT_BELOW_ZERO_VERSION`, written only when an end has such a cut; before, a cut below 0 was refused; 33 (2026-11-29, L34), a member end's `shares_bolt`, `connections::SHARED_BOLT_VERSION`, written only when an end gives one; 35 (2026-12-02, L34, decision 25), a member end's `stacked_on`, `connections::STACKED_ON_VERSION`, and the detailing practice's `[layout_practice.faces]` `stack_light_ends`, `LAYOUT_PRACTICE_STACK_VERSION`, each written only when given; 36 (2026-12-05, L34, question 50 (a)), the angle of a built-up member a plate's own bolts pass through (`[plate.leg_bolts]` `angle`), `connections::PLATE_LEG_BOLTS_ANGLE_VERSION`, written only when given; 37 (2026-12-08), what a string's ratings are (`[[string]]` `ratings`), `structures::RATINGS_VERSION`, written only when given; 38 (2026-12-09, O49 question 11), the detailing practice's values for the member sizer, `[layout_practice.sizing]` `longest_piece` and `[layout_practice.classes.<class>]` `steel`, `structures::LAYOUT_PRACTICE_SIZING_VERSION`, written only when the file's practice gives one; 39 (2026-12-10, L34 question 77), a crossing bolt `[[crossing]]`, `connections::CROSSING_VERSION`, written only when the file has one — the newest; 34 (2026-11-29, L34, decision 19), the detailing practice's limit of an end's own line for the ends bolted flat, `[layout_practice.limits]` `pull_in_line_deg`, `LAYOUT_PRACTICE_PULL_LINE_VERSION`, written only when the file's practice gives one) |
| `id`, `name`, `description` | string | — | unique id (referred to by `Structure.type`), display name, free text |
| `kind` | `lattice` / `pole` / `portal` / `other` | — | family; a lattice tower or portal has joint details (`ohl_structure_edit::is_tower`), a pole the Pole panels; OHL-Structure changes it (Geometry › Structure kind, `set_structure_kind`, 2026-11-02), nothing else changes (`kind_change_note` says what stays unshown) |
| `height` | length? | m | shaft top for the default stick drawing |
| `foot` | length? | m | local z of the feet (default 0: ground) |
| `source` | string? | — | where the data comes from |
| `[[point]]` | `TypePoint` | m | an **attachment point**: `label`, `description`, and `point` **or** `node` (joint id); version 6: `offset` (with `node`: from the joint, local axes — a rigid link; refused with `point`). Version 17 (2026-11-15): `unlinked = true` with its `point` — a point **standing alone**, linked to no joint (`TypePoint::unlinked`; `joint` empty, `point_link` none, left out of `joints()` and `point_joints`, never on the joint at its position or of its name; refused with `node` or `offset`); Add a point and Unlink write it, `ohl_structure_edit::links::link_point` takes it off; on a structure with members its strings' loads are left out of the 3D check, said NOT ON THE SAFE SIDE (`StructureType::unlinked_warning`, `unlinked_words`, `Model::unlinked_points`). A point and a joint are separate objects, even of the same name: another point's own place (`JointSource::Point`) is no link target (`link_point` refuses it), and a string's `top` naming a joint is refused with the fix. Linking a point not on the joint (farther than `ON_JOINT`, 1 mm) asks onto it or its position kept (`links::needs_asking`, `links::relink_point`, `LinkHow`). A point cannot be put on a member (decided 2026-10-21): **no more `member` + `at` to define a point**. Files written before that give `member` + `at` (0–1 from its first joint) are read (`StructureType::prepare` → `ohl_structures::on_members`: `plan`, `apply_to_table` for the finite-element tables, `ohl_structure_edit::links::insert_joints_on_members` for the file as edited) as a `[[node]]` of `kind = "attach"` inserted there (id = the first point's label there, `-a`, `-a2`… when taken; points at one place share it; `at` 0 or 1: the end's joint, nothing inserted), written exactly (`"{:?} m"`), after the other nodes; the member split into continuous pieces — the first keeps its id and place, its second joint the inserted one; the further pieces (`<id>-2`, `<id>-3`…, the next free) after the other members, every field of the member copied; each piece's `lk` the whole member's (its own `lk`, else `k` × its length, `k` default 1) — and the point's `node` the joint (its `member`, `at` gone). OHL-Structure and the structure screen write the file so when it is next saved (version 6; shown as changes not saved). Every point is linked to a joint when read (`TypePoint::joint`, `StructureType::joints`, `point_joints`): its `node`; a point at its own position: the node naming it as `attachment`, else a node at that position (within `SAME_JOINT`, 1 µm), else its own joint (`JointSource::Point`; id = its label, `-a`, `-a2`… when a node has it). Several points may share a joint. Only **attach joints** take a link (`ohl_structures::NOT_ATTACH`; `ohl_structure_edit::links::link_point`, `ohl_line::links::linked`, `match_points`' exact match). A linked point **moved** stays on its joint, its `offset` recomputed (`ohl_structure_edit::links::move_point`; the joint moved keeps the offset). In the finite-element model (`Model::joint_points`, `Model::point_load`, `Model::linked_load`, `ohl_structures_fe::links`): the force at the joint, plus r × F where a frame member meets it (only trusses: left out, `PointLoad::note`); a joint carrying a point where only bars meet, in a line or a plane, loaded across them: the solve refused (`Model::bar_joint_error`, `FeError::Invalid`). `Model::member_points`, `Model::split`, `Solution::pieces` and the share to a member's ends are gone. A point on its own joint on a structure with members is a missing item for level 3. `ohl_structure_edit::links::insert_joint` inserts a joint on a member (the same split) |
| `[[wire]]` | `TypeWire` | m, N | `label`, `description`, `set?`, `point?` (else it hangs below its strings), `weight?` |
| `[[string]]` | `TypeString` | m, N, m² | `label`, `description`, `top`, `wire`, `insulator?` **or** `length` + `weight`, `compression?`, `wind_area?`, `strain`, `angle?` (from straight down), `direction?` (in plan, 0 ahead); version 4: `max_load?` (force), `max_swing?`, `max_swing_across?`, `max_swing_along?` (angles) — limits not checked (`TypeString::limits`, `InsulatorLimits`; placed: `PlacedString::limits`, its own only); version 7: `[[string.shape]]` (`TypeString::shapes`, the `.ohli` `[[shape]]` keys with units: its own volumes over its assembly's, `PlacedString::shapes` → `InsulatorString.shapes` on resolve, 2026-10-25); version 13 (2026-11-15): a **post insulator** — `post` (bool), `hinged` (bool), `cantilever_load` (force?), `exit_angle` (angle?, from the horizontal, −90° … 90°), `exit_direction` (angle?, in plan, type axes) — the line's `InsulatorString.post`, `.hinged`, `.cantilever_load`, `.exit_angle_deg`, `.exit_direction_deg` with units in the values (`TypeString::uses_post_fields`, `exit_deg`; placed: `PlacedString::{post, hinged, cantilever_load, exit_angle_deg, exit_direction_deg}` → `InsulatorString` on resolve and in OHL-Design's structure editor (`placed_editor::as_type` writes them, version 13 when a string is a post); refused as the line refuses them: `StructureType::post_problem` / `structures::post_problem_among` — a post's field on a string, a strain post, a post on a wire point, a fixed post sharing its wire point, a hinged one without a brace, a rating ≤ 0, an exit angle beyond ±90°; written at 13 only when a string gives one: `ohl_structure_edit::set_string` with `StringChange::{Post, CantileverLoad, ExitAngle, ExitDirection}` raises to `structures::POST_VERSION`, `StringChange::Post(None)` removes every `POST_KEYS`; drawn in OHL-Structure's 3D view from `ohl_structure_edit::Geometry::posts` — `PostDrawn` `label`, `base`, `top`, `hinged`, `exit` (unit vector, `exit_vector`) — a string naming a library post included); `side` (`ahead`/`back`) in files written before: level, 0° or 180°; version 37 (2026-12-08): `ratings` (`failing_load` / `design_value`, none: not stated) — what its own `max_load`, `compression` and `cantilever_load` are (`TypeString::ratings` → `PlacedString::ratings` → `InsulatorString.ratings` on resolve; set in OHL-Structure's Strings table by `StringChange::Ratings`, which raises to `structures::RATINGS_VERSION` and removes the key on none; `placed_editor::as_type` writes it); version **43** (2026-12-26): `ice_diameter` (length?, a fixed post's: `TypeString::ice_diameter` → `PlacedString::ice_diameter` → `InsulatorString.ice_diameter`; `StringChange::IceDiameter` raises to `structures::ICE_DIAMETER_VERSION`; `placed_editor::as_type` writes it); version **45** (2026-12-28): `deflection` (`{ by, under }`?, length and force, a fixed post's: `TypeString::deflection` → `PlacedString::deflection` → `InsulatorString.deflection`; `structures::DEFLECTION_VERSION`; `placed_editor::as_type` writes it; OHL-Structure keeps it, no control yet) |
| `[[attachment]]` | `TypeAttachment` | — | version 1: `set`, `phase`, `point`, `insulator` or inline `string`, `side` — still read; `ohl structures derive` (`ohl_structures::derive`) writes version 6 instead (2026-10-21): per attachment a `[[node]]` `A<set>-<phase>` of `kind = "attach"`, a `[[point]]` of that label on it, a `[[wire]]` (label: the attachment's, `W<set>-<phase>` with inline strings; `set` = `set_from_v1`) and a `[[string]]` `S<set>-<phase>` (`insulator`, or inline `length` + `weight`; a strain one `strain = true`, `angle = 90 deg`, `direction` 0 or 180 deg); without a string a `[[wire]]` fixed at its `point` |
| `[[extension]]` | `Extension`: `name`, `dz`; version 3: `[[extension.node]]` (`TypeNode`), `[[extension.member]]` (`TypeMember`), `[[extension.leg]]` (`LegExtension`: `leg`, `dz`) | m | extensions; at level 3 a piece below the feet (joints with z from `foot − dz` to `foot`, ids unique with the body's; members between its joints and the body's) and leg extensions. `StructureType::extended(ext) -> ExtendedBody` applies the rule (`crates/ohl-structures/src/extensions.rs`, [user guide](../user-guide/structure-library.md#extensions-and-leg-extensions)): the piece added, body joints it reaches lose their support, a leg's support joint slides `dz` lower along its steepest rising member; a placed structure on such an extension is analysed on `Model::from_structure_type_extended` (`ohl_loads` keys its models by type and extension) |
| `[[leg_extension]]` | `LegLength`: `name`, `dz` (version **40**, decided 2026-12-13, roadmap O30.4 (a); `extensions::LEG_EXTENSIONS_VERSION`) | m | the type's set of leg extensions: lengths any leg may take, `dz` 0 or above (0: the leg as drawn), names unique and not empty; a placed structure chooses one per leg (line file `legs`). `StructureType::leg_extension(name)`, `extended_legs(ext, legs)` (the same leg rule after the extension's body), `stick_parts_legs`, `place_stick_legs`; `ohl_structures_fe::Model::from_structure_type_placed`, `Model::load_placed` (a model file refuses legs). An older program refuses the key, naming it (unknown field). Nothing in OpenOHL writes it yet (written by hand; the structure application reads it with the type) |
| `[[body]]` | `points` | m | outline polylines (stick drawing) |
| `[[node]]` | `id`, `point`, `support?`, `spring?`, `attachment?`, `kind?`, `made_by?`, `reviewed?` | m | structure joints (detail 2–3); `made_by`: the `[[generator]]` that wrote it; `reviewed` (2026-11-26, **structure file version 29**, `ohl_structures::REVIEWED_VERSION`, roadmap O44 L31; `TypeNode::reviewed: Option<String>`, passed through by the core, used by no check; the finite-element model leaves it out with `made_by` and `kind`, `Model::from_structure_table`): a reviewer's tick from OHL-Structure's *Review the joints left* — the **stamp of the joint's layout** when ticked, 16 hexadecimal digits (FNV-1a, 64 bits) of the joint as written: its `[[node]]` without the tick, the members meeting there (`id`, `nodes`, `section`, `roll`, `reference`, `orientation`, `design`, `kind`) and their joints' `point`s, its `[[connection]]`s, `[[plate]]`s and `[[splice]]`s, and the joint layout record's facts of it (laid out, its `hand` reasons, its `ends`, `made` and `provisional` rows), each value in one canonical text (keys sorted; spacing, comments and key order not counted) (`ohl_structure_link::joint_review::layout_stamps`); the joint reads as **reviewed** only while its layout gives that stamp, so any change of its layout (a run, an edit followed, a value changed by hand, Solve the clashes applied) clears it without the layout knowing of the tick (`ReviewRow::reviewed`, `ReviewRow::cleared`: ticked once, changed since); written or taken off by `joint_review::set_reviewed(doc, &[(joint, Option<stamp>)])` (a joint not in the file refused, nothing written), raising the file to 29 when a tick is written (one undo step per tick in OHL-Structure, `StructureFile::edit_alone`: no layout follows it); older files read with no joint reviewed, an older reader refuses version 29; the list it belongs to: `joint_review::review_list(text) -> ReviewList { total, whole, rows: Vec<ReviewRow { joint, reasons, group: ReasonGroup { rank, name }, written, reviewed, cleared, stamp, members }>, run }` (the joints where two or more members meet and any other the record names; whole: in the record's `joints` and not in its `hand`; a joint's reasons the record's `hand` text split per member, `reasons_of`; its group the first in rank of its reasons' `reason_group` — the one function deciding the grouping, from the reasons' words until the layout gives reason classes —, none: `NO_REASON` last), `ReviewList::csv` / `text` (`ohl-structure-export --format joints-left` / `joints-left-text`); version 6 `kind` (`JointKind`): `attach` (strings hang here) or `support` (the feet; its fixity is `support`) — only these two, none written: worked out (`Joint::kind`: attach when a point is linked to it or it names an `attachment`, support when supported); a point on a `support` joint refused; `kind = "support"` without a `support` a missing item for level 3. A joint is `attach` only while points are on it (decided 2026-11-16): when an edit takes its last point away (relinked elsewhere, unlinked, deleted, a point written before moved off its place, a generator putting the point on a tip), the same edit takes its `kind = "attach"` off and an `attachment` naming a point no longer there (`ohl_structure_edit::links::release_joints`; `Removal::left` for a deletion) — worked out again: none, or support with a `support`. Until 2026-11-16 a joint left by its point was written `kind = "attach"`; such files read the same (the kind stays until a point leaves again). No version change. `ohl_structures_fe` leaves `kind` out of the model |
| `[[member]]` | `id`, `nodes` (2 ids), `cut_from?` (version **42**, `.ohlfe` version **8**, 2026-12-25: the id of the member this piece was cut from at an attachment point, the same on every piece also after a second cut; written by the cut alone, never copied into a length: `ohl_structures::on_members::whole_lengths` adds up the pieces that meet as the file is read, and without an `lk` the model's `Member::lk` is `k` times that (`k` ≥ 1 with `length_ratios`), `Member::lk_from_cut` true where the member gives no length of its own and the pieces lie in line, 10°), `section?`, `kind?` (`truss`/`frame`/`cable`; version 5, `.ohlfe` version 2: `tension`, a truss in tension and in compression up to its own buckling load — `MemberKind::Tension`, `solve::buckling_loads` (π²EI_min/L_k², L_k = `lk` or `k`·L; 0 without a second moment), beyond it bowed (`MemberForces::bowed`, axial −N_cr) or, with 0, slack (`MemberForces::slack`) by the solver's active-set iterations, `Solution::passes`; kept active as a truss only as the last resort when the set does not settle even with its ties split, `Solution::kept_active`, approximate), `bending?` (version 6, `.ohlfe` version 3: a `tension` member that also bends and twists as a frame while it is in the model — `Member::bending`, `Member::is_frame`; a tower program's tension-only beam; bowed or slack: as a truss, without bending; kept active as a frame; refused on another kind), `check?` (version 6, `.ohlfe` version 3: `false` — a modelling member, a tower program's fictitious member: solved, no usage, `Member::check`, `check::NOT_CHECKED`), `reference?`, `roll?` (an `Angle`; since 2026-11-04 also with `orientation`: a turn after it, the member's correction angle — `Member::roll` after `orientation_reference`; OHL-Structure writes it in degrees, `ohl_structure_edit::set_member_roll`, `member_roll`; it turns the member's axes for the analysis, its member wind and the exports), `orientation?` (an angle's legs towards two structure directions, `"x+y-"`, instead of `reference`), `k?`, `lk?` (effective length instead of k × length), `pretension?`, `capacity_tension?`, `capacity_compression?` (forces replacing the computed capacities in the usage), `dead_load_factor?` (on its self-weight, instead of `[analysis]`'s), `design?` (version 8, `.ohlfe` version 4, 2026-10-27: `[member.design]`, `TypeMember::design` raw, read into `ohl_structures_fe::design::MemberDesign` on `Member::design` — `class` (`MemberClass`: leg, bracing, redundant, crossing), `crossing` (partner id → index), `length_ratios` [y, z, v], `end_eccentricity` and `end_restraint` (`Ends`: none, one_end, both_ends), `width_thickness`, `thickness`, `plies`, `connected_leg` (`ConnectedLeg`: both, long, short, none), `bolts` (`Bolts`: `diameter`, `hole?`, `count`, `shear_planes` default 1, `shear_capacity?` per bolt and plane, `ultimate?`, `holes?`, `grade?` — `design::Grade`, "8.8", 2026-11-03), `edge_distance`, `end_distance`, `spacing`; all optional, read by the capacity method), `group?`, `made_by?` | m, N | structure members; `group`: its member group (no table of groups: a section — or `lk`, the capacities, the dead-load factor — per group is written on each member); OHL-Structure's member sizer (O49, 2026-11-27, `ohl_structure_link::sizing::sizing_groups`) sizes the members of one group with one section together, members without a group with their mirror images — no field added, a split asked in the window only; Create the members from the outline (O49 stage 2, 2026-11-28, `ohl_structure_link::outline_members`) writes, with Apply, a member's `section`, its proposed `group` where it had none (`leg-1`, `diagonal-3`…) and `design.class` where it had none (`leg`, `bracing`; `redundant` only for a body generator's) — existing fields, no format change, the file raised to version 8 only where it was older and a class is written; `made_by` as for joints. Written inline (`member = [{…}]`, `node = [{…}]`; also an extension's `node`, `member`, `leg`, and `point`, `extension`) the same data (TOML reads both alike): OHL-Structure turns them into one table each when it reads a file to edit or size (`ohl_structure_edit::edits::tables_form`, `in_tables_form`: `StructureFile::parse`, `ohl-structure-size`, `ohl-structure-layout`, the sizer's and Create the members' edits — 2026-12-18; before, Create the members found no inline member to write its section into). Create the members also writes an extension's own members (`[[extension.member]]`: `section`, proposed `group`, `design.class`, the same fields), created with the structure standing on that extension (`outline_members::create`, `Created::extension`, `Creation::on_extensions`; 2026-12-18; before, left without a section); the member sizer on an extension: `sizing::SizingInput::extension`, `sizing::on_extension`. `ohl_structures_fe` leaves `group` and `made_by` out of the model. In memory (2026-12-19; the file unchanged): the fields holding a TOML value (`reference`, `roll`, `pretension`, `orientation`, `lk`, `capacity_tension`, `capacity_compression`, `dead_load_factor`, `design`; a joint's `support`, `spring`, `attachment`) are `Option<ohl_structures::structures::Shared>` (`Arc<toml::Value>`, read as the value with `as_deref()`), a value the same to the last bit held once in a type (`SharedValues`, at most 64 kept per type, in `StructureType::prepare`), and the type's lists of joints and members without room to spare |
| `[analysis] capacity = "plugin:<plugin>/<method>"` | A plugin's member check instead of the core's methods (2026-11-11; structure file version 12, `.ohlfe` version 5, written at the newer version only when used — OHL-Structure raises the file when it is chosen): `ohl_structures_fe::PluginMethod` in `Model::capacity_plugin` (`plugin`, `method`, `dir` once a runner found it); 2026-11-18: `parameters` (the structure's `Plugins/<plugin>.toml`, path and text, once a runner found it), `Model::method_compression` (per member the plugin's compression capacity, asked without a load case when found — the solve's cap on tension-only members, `check::design_compression`), `PluginMethod::alias` and `model::BUNDLED_ALIASES` (`"sia263-2013"` → plugin `sia263`, method `sia263-2013`; second round, 2026-11-18: `"asce10-97"` → plugin `asce10`, method `asce10-97`, also for no `capacity` given (`model::DEFAULT_METHOD`); read in every version and written back so); `ohl_member_check::with_parameters(model, dir)` (2026-11-18: the parameter file found for the paths that ask the plugin later from a file's text — Member details `ohl_structure_link::member_capacity_in`, the joints `plate_plans_in`, the bolt tools `bolt_rules_in`, each taking the structure's folder; their old forms without it the method's own values; third round, 2026-11-18: OHL-Structure's Member details and bolt tools work out again when only that file changes — their caches keyed on its content, `ohl_structure_link::parameter_file`, `parameter_stamp`); the plugin interface `joint-check-full` (2026-11-18, additive: `joint-check`'s records with `joint-input.parameters`; `ohl_plugins::joint_check_full`, `WasmHost::check_joints_full`, `JOINT_CHECK_FULL_EXPORT`), called before `joint-check` by `ohl_member_check::joints::check_joints` with `PluginMethod::parameters`; the plugin interface `joint-check-moments` (2026-11-18, additive: `joint-check-full`'s records, each `part` with `moments: list<part-moments>` — per case `shear`, `in-plane`, `out-of-plane`, `normal`, sizes in N and N·m: for a bolt group the member's end shear and moments at it, for a weld the moments of its force about it — and `free-length` (a bolt group's plate in compression, m); `ohl_plugins::joint_check_moments`, `WasmHost::check_joints_moments`, `JOINT_CHECK_MOMENTS_EXPORT`), called first by `ohl_member_check::joints::check_joints_with` (`joints::Extra`, one per part) — a plugin without it gets `joint-check-full` and every part something acts on beside its force says so, NOT ON THE SAFE SIDE (`plate_checks::not_sent_words`); `plate_checks::weld_loads` (`WeldPlace`, `SideMember`: each member's force through its bolts' centroid); `plate_checks::free_length` (a bolt group's plate in compression: to the nearest leg's bolt on it within Whitmore's spread, else its edge; `Plan::Bolted::free`); `ohl_structure_link::MemberResult::end_forces` (2026-11-18: per end `[F, M]` on the member, structure axes; `ohl_structures_fe::offsets::global_end_forces`, `member_axes`), `plate_usage_cases_with(plans, cases, ends: &[&EndForces])` (`EndForces`: by member id) sending a frame member's end shear and moments at its bolts (`plate_checks::bolt_loads`, `BoltPlace`; `Plan::Bolted::at`); `ohl_structures_fe::offsets::{uncarried_moments, with_eccentric_moments, eccentric_bending}` (a shift where only bars meet: its moment in the member's check, sent in the plugin's end forces); `WasmHost::with_bundled_root` / `is_bundled` (2026-11-18): a plugin in OpenOHL's own `plugins/codes` given `Limits::BUNDLED_CALL_TIMEOUT` (120 s) and `Limits::BUNDLED_MAX_MEMORY` (4 GiB) a call, user plugins unchanged (5 s, 256 MiB); the plugin interface `member-check-full` (`ohl_plugins::member_check_full`: `FullInput` with the section's values and profile properties, the ends, the loads along each member, bowed, kept active, the braced member, the run's `[analysis]` switches and the parameters; `FullOutput`: a usage per case that may be empty, infinite or not a number) used when the plugin has it (`ohl_member_check::full`); the plugin interface `joint-check-groups` (2026-11-19, additive, its own records, world `joint-check-groups-export`: `check-joint-groups(method, group-input)` → `list<group-result>`; `group-input { structure, parameters, cases, groups: list<group { id, joint, kind (`holding`, `bearing`), part, plies: list<ply { part, kind (`member`, `plate`), thickness, fy, fu, redundant, known }>, bolts: list<group-bolt { diameter, hole, bolt-ultimate, shear-capacity, shear-capacity-shank, threads-in-shear, grade, planes, carries, at }>, loads: list<list<bolt-load { force, ends, sides, ahead }>> (per case, per bolt), notes }> }`, `group-result` as `joint-check`'s `part-result`; `ohl_plugins::joint_check_groups`, `WasmHost::check_joint_groups`, `JOINT_CHECK_GROUPS_EXPORT`; `ohl_member_check::joints::{check_joint_groups, GroupsChecked}`; the forces from `ohl_structures_fe::bolt_groups::{elastic, Plane, PlaneLoad, Elastic}`), the plugin interface `joint-check-groups-tension` (2026-11-19, additive: `check-joint-groups-tension(method, group-input, list<group-tension>)` → `list<group-result>`, its records `group-tension { id, bolts: list<bolt-tension { tension-capacity (the library bolt's, its ultimate tensile load), tees: list<tee { part, thickness, fy, edge (a), web (b), width (w) }>, unknown: list<string> }>, loads: list<list<f64>> (per case, per bolt, the pull, N) }`, `group-input` and `group-result` taken from `joint-check-groups`; `ohl_plugins::joint_check_groups_tension`, `WasmHost::check_joint_groups_tension`, `JOINT_CHECK_GROUPS_TENSION_EXPORT`; the host binds both in one world `joint-check-groups-tension-export`, each export looked up alone so a plugin without it loads as before; `ohl_member_check::joints::check_joint_groups_tension` → `(GroupsChecked, tension checked)` — without the export the bolts in tension said NOT ON THE SAFE SIDE as before; the pulls from `ohl_structures_fe::bolt_groups::{tension, Tension}`; [theory](../theory/joint-groups.md#bolts-in-tension-with-prying)), the plugin interface `joint-check-groups-prying` (decided 2026-11-19, additive: `check-joint-groups-prying(method, group-input, list<group-prying>)` → `list<group-result>`, its records `group-prying { id, bolts: list<bolt-prying { tension-capacity, tees: list<tee> (flanges with a web), plates: list<tee> (gusset plates, flanges without a web: `edge` a to where the plate stops bearing on the leg, `web` b to the farthest bolt of a member pulling it, `width` w), unknown }>, loads }`, `tee` taken from `joint-check-groups-tension`; `ohl_plugins::joint_check_groups_prying`, `WasmHost::check_joint_groups_prying`, `JOINT_CHECK_GROUPS_PRYING_EXPORT`; the host binds the three in one world `joint-check-groups-prying-export`, each export looked up alone; `ohl_member_check::joints::check_joint_groups_prying` → `(GroupsChecked, TensionChecked::{No, Flanges, Plates})`, called by `joint_groups::group_rows`; a plugin without it gets `check-joint-groups-tension` with each plate among the plies whose bending is not known (`joints::without_plates`: "plate G1", said not worked out as before); the plates' geometry from `joint_groups::plate_tee`; [theory](../theory/joint-groups.md#a-gusset-plates-own-prying-and-bending)), the plugin interface `joint-check-bends` (decided 2026-11-19, additive: `check-bends(method, bend-input)` → `list<group-result>`, its records `bend-input { structure, parameters, cases: list<load-case>, bends: list<bend { id, joint, part, thickness, fy?, fu?, width, inner-radius, angle (rad), welded, loads: list<bend-load { axial, shear, moment, moment-in-plane }> (per case, N and N m), notes }> }`, `load-case` and `group-result` taken from `joint-check-groups`; `ohl_plugins::joint_check_bends`, `WasmHost::check_bends`, `JOINT_CHECK_BENDS_EXPORT`, bound in the world `joint-check-groups-prying-export`, looked up alone; `ohl_member_check::joints::check_bends` → `GroupsChecked`; called by `ohl_structure_link` `bends::bend_rows` with `bends::bend_plans` (`PlatePlans::bends`), the rows `PlatePart::Bend` ("plate P1/P2, its bend"); a plugin without it: "NOT CHECKED by <plugin>, NOT ON THE SAFE SIDE (a failure there would not be found): the bend's own bending …"; [theory](../theory/joint-layout.md#the-bend-in-bending-2026-11-19)), the plugin interface `joint-check-welds` (2026-11-25, roadmap O44 J7b, additive: `check-welds(method, weld-input)` → `list<group-result>`, its records `weld-input { structure, parameters, cases: list<load-case>, welds: list<weld { id, joint, part, kind, throat?, length, length-given, sides?, angle, fy?, thicknesses, loads: list<weld-load { force, in-plane, out-of-plane }> (per case, N and N m), notes }> }`, `load-case` and `group-result` taken from `joint-check-groups`; `ohl_plugins::joint_check_welds`, `WasmHost::check_welds`, `JOINT_CHECK_WELDS_EXPORT`, bound in the world `joint-check-groups-prying-export`, looked up alone, exported by `structure-code-plugin`; `ohl_member_check::joints::check_welds` → `Option<GroupsChecked>` (none: no such export); called first by `ohl_structure_link::plate_checks` (`weld_results`, each weld's id its part's place), its welds then not sent to `joint-check-moments`; a plugin without it: its welds as before, with "NOT ON THE SAFE SIDE: the weld's sides not sent …" where the sides change the check (`sides_not_sent_words`); `ohl_member_check::joints::CaseUsage` re-exported; the validation calculation `structures.welds`; [theory](../theory/joint-plates.md#a-welds-sides-j7b)), the plugin interface `member-check-bracing` (2026-11-19, additive: `check-members-bracing(method, full-input, list<member-bracing>)` → `full-output`, its records `member-bracing` — `member`, `run: list<run-piece { member, start, end, forward }>`, `length`, `points: list<bracing-point { at, joint, support, restraints: list<restraint { member ("" a support fixed along that axis), direction: (y, z) in the braced member's local axes, through }> }>` — taken from `member-check-full`; `ohl_plugins::member_check_bracing`, `WasmHost::check_members_bracing`, `has_member_check_bracing`, `MEMBER_CHECK_BRACING_EXPORT`; the host binds `member-check-full` and it in one world `member-check-bracing-export`, each export looked up alone so a plugin without it loads as before), called first by `ohl_member_check::full::check_full` with `full::bracing(model)` from `ohl_structures_fe::bracing::{bracing, Bracing, Run, Point, Restraint, lengths_given, local}` (the runs of members in line through their joints within `IN_LINE_DEG` = 10° and their bracing points; a crossing partner away from a joint within `CROSSING_GAP` = 5 % of the shorter length) — no file format changed: a member's `k`, `lk` and `length_ratios` still win, the plugin works out the others' lengths by its code (where they come out as the member's own length about every axis, the check and its words as before); the core's "unbraced crossing" remark not added to a member whose lengths the plugin worked out; `member-check-default-bolts` (2026-11-26, additive, O19 stage 5, the decision of 2026-11-25: `check-members-default-bolts(method, full-input, list<member-bracing>, list<default-bolt>)` → `full-output`, its record `default-bolt { member, bolt ("" not a library bolt), diameter: option (none: no default), hole: option (none: the code's standard hole), source (`leg`, `structure`, `none`), why }`; `ohl_plugins::member_check_default_bolts`, `WasmHost::check_members_default_bolts`, `MEMBER_CHECK_DEFAULT_BOLTS_EXPORT`; the host binds the three member-check exports in the world `member-check-default-bolts-export`, each looked up alone; called first by `ohl_member_check::full::check_full` with `ohl_member_check::default_bolts::{default_bolts, DefaultBolt, Source, leg}`: for each checked angle member without bolts at either end, the largest bolt of `Model::bolt_library` its leg's usual gauge (mid-leg of its longer leg) takes — hole clear of the root fillet, the plugin's own edge distance (`bolt-distances-full` without an analysis, else `bolt-distances`) kept to the toe —, else the structure's most used bolt where that cannot be worked out, else none (the plugin's own default); the bundled plugins' `MemberDesign::default_bolt` (`model::DefaultBolt { diameter, hole, why }`) takes it after the member's other end's bolts) — no file format changed; the cases solved with foot movements sent twice and each member's larger usage kept (`ohl_member_check::Solved::moved`); `ohl_member_check::Checked::{notes, results: Vec<Given>}`, `capacities(model)`; a bundled plugin looked for in `plugins/codes/<name>` beside the program only (`bundled_root`, `is_bundled`, `check_bundled` at the applications' start); `Analysis::capacity` is then `Code`: the joints (plates, covers, welds, bolt groups) go to the plugin's optional `joint-check-full` (with its parameters) or `joint-check` export and the bolt tools' minimum distances to its `bolt-distances-full` export (third round, 2026-11-18, additive: `bolt-distances`' records with the end's bolts `bolts` — count, shear planes, given capacities, f_ub, threads, grade —, the analysis' force per bolt `analysis-force` and the parameter file's text; it answers with `bolt-force` and `force-basis`, the plugin's own bolt capacity when no analysis gives a force; `ohl_plugins::bolt_distances_full`, `WasmHost::minimum_distances_full`, `BOLT_DISTANCES_FULL_EXPORT`; `ohl_member_check::joints::minimum_distances_full`; `bolt_rules::Basis::{analysis, bolts}`, `EndBolts`; `BoltRules::force_basis`), else to its `bolt-distances` export with the analysis' force or ASCE 10-97 4.3.2's bolt shear (`bolt_rules::shear_without_plugin`, as before) (`ohl_member_check::joints`; `PlatePlans::plugin`, `plate_usage_cases`), shown as "NOT CHECKED by <plugin>, NOT ON THE SAFE SIDE" / "no minimum distances from <plugin>" where it gives none (the bolt tools then keep the structure's default minimums, `[default_bolt_minimums]`); `bolt_rules::rules_in` gives none for such a model. Resolved and run by the core crate `ohl-member-check` (`Plugins/` beside the structure, then the user's plugins; re-exported as `ohl_structure_link::plugin_check`) through the `member-check` plugin interface (`ohl_plugins::member_check`), one call per structure with all its load cases, by OHL-Structure, `ohl structures fe` and the line's structure check (`ohl_loads::capacity::usage_with_sections`); not installed: the run is refused by name (the line: the structure's check fails with the message); no runner: every member `check::PLUGIN_NOT_RUN`. No file format changed for the joints (the same `capacity` key). `BoltRules::code` and `clauses` are owned strings (a plugin's names). |
| `joint_details` (top level) | `StructureType::joint_details: Option<bool>` (version 11, 2026-11-11; written by `ohl_structure_edit::connection_edits::set_joint_details`, the file raised to 11 only when it is set): the calculation takes the joint details — member ends, bolts and `shift` end offsets from the `[[connection]]`s. None/false (default): the simple form, the connections not read by `Model::from_structure_type*` (`ohl_structures_fe::JointUse`, `Model::joint_use`). Honoured only at level 4 (`Detail::Joints`: `ends_without_joint_details()` empty); otherwise not applied and said (`joint_details_not_applied`). The level itself is derived, not stored. `Model::from_structure_type_with_joint_details` always reads them (joint panel, plate checks, exports). |
| `self_weight_from` (top level) | `StructureType::self_weight_from: Option<SelfWeightFrom>` (`ohl_structures::structures::SelfWeightFrom`: `envelope` — the default, the key left out —, `factor`, `counted`; version 19, `SELF_WEIGHT_FROM_VERSION`, 2026-11-19, joint details stage 4.6; written by `ohl_structure_edit::connection_edits::set_self_weight_from`, the envelope removes the key), `StructureType::self_weight_from()`. Where every joint is defined (`ohl_structure_link::undefined_joints` empty: no end without a connection — `ends_without_joint_details` —, none in the joint layout record's `hand`; every bolted end with bolts, every plate and cover with an outline) and the run stands on the structure as written, OHL-Structure's runs (`analyse_structure`, `analyse_cases`) weigh the counted mass in: `counted_self_weight(t, text, sections, bolts, extension, model) -> SelfWeight { counted, factor, light_ratio, quantities, note }`. **Envelope** (until the counting is validated): where the weight loads the tower max(heavy count, members × the dead-load factor — `Model::weight` / `Model::steel_weight`), where it holds it (a case's self-weight factor below 1) min(light count, members × the factor); `factor` is `Some(heavy / members' steel)` only where the count governs (`apply_counted`: `Analysis::dead_load_factor`, `dead_load_given`, the members' own factors dropped), `light_ratio` the held mass over the carried one (`run::favourable_light` on the cases below 1). `factor`: the model as it is. `counted`: the counts alone, said NOT ON THE SAFE SIDE. The core (`ohl_structures_fe`, OHL-Design's line checks) does not read it: they keep the factor | — | built, in active development, not approved yet ([theory](../theory/structure-weight.md)) |
| `[[connection]]` | `TypeConnection` (`ohl_structures::connections`; version 9, 2026-11-02): `member`, `joint` (the member's end there), `kind?` (`ConnectionKind`: bolted default, welded, pinned, fixed, continuous — 2026-11-05: one part with `onto` through the joint, `StructureType::continuous_with(member, joint)` (given on either end, the other not saying otherwise) and `continuous_problem(member, onto, joint)` (in line within `CONTINUOUS_ANGLE_DEG` = 1°, the same `section`, `roll`, `reference`, `orientation`); otherwise said in `connection_notes`; `connection_edits::set_continuous` writes both ends; since 2026-11-19, O44 J9, no format change: OHL-Structure's Lay out joints **proposes** pieces of one section in line one part — `ohl_structure_link::in_line` — and writes them only when the user confirms, both ends `continuous` onto each other, a chain's rolls a little apart (within 2°, `FLAT_OFF` — 5° until the decision of 2026-11-19) set to their mean, the layout record's `rolled` and automatic fields of those ends dropped; a layout run replacing values given by hand keeps a `continuous` end's `onto`), `onto?` (a member meeting at the joint, a plate's or a splice's id), `face?` (`Face`: outside default, inside, nested; 2026-11-05), `leg?` (`BoltedLeg`: both, long, short, none), `bolts?` (`ConnectionBolts`: `count`, `bolt?` (a bolt library's id), `diameter?` (one of the two needed), `hole?`, `grade?` (read by the checks since 2026-12-26, no format change: the library bolt's first, a typed one that differs said and not used; not used, said, where the end has no strength of its own and the member's bolts give one without a grade — `member_ends::end_grade`), `shear_planes?`, `threads_in_shear?`), `gauge_lines?` (1–3, `MAX_GAUGE_LINES`; 3 since 2026-11-03), `gauges` (one per line), `pitch?`, `end_distance?`, `edge_distance?`, `rolled_edge?` (true: the leg's edge rolled; false: flame-cut or sheared; none — since 2026-11-26, the decision of 2026-11-25, O44 L16 question 4 — a member's own leg of a rolled angle profile (single, double, star or cross angle) **rolled**, any other part (a plate, another profile) sheared, `ohl_structures_fe::bolt_rules::sheared_edge`; sheared for every part from 2026-11-03 until then; the joint checks' bolt groups send a member's ply whose end gives `rolled_edge = false` as `member-sheared`), `bolt_points` ([along, across] from the joint and the heel), `other_leg_points` (2026-11-05: with `leg = "both"`, the other leg's bolts the same way, `bolt_points` then the leg on what it bolts onto's; without both: kept, said, not used; `holes` counts both legs' lines; `ohl_structure_link::Arrival::{other_points, other_flat, other_axis}`, `bolts_with_axes`; `connection_edits::set_bolt_points(.., other, ..)` keeps them), `other_onto?` (2026-11-08: with `leg = "both"`, the plate the other leg bolts onto when not `onto` — two plates at 90°, apart or welded; without both, or no plate there: said, not used; `Arrival::{other_onto, other_grip}`, `Arrival::other_leg` (that leg as an end of its own), `joints::bolted_onto` (a plate's member ends: its legs on it), the plate checks: each plate the member's whole force (on the safe side); cleared when its plate is removed), `eccentric?`, `restrained?`, `eccentricity?`, `cut?` (none: worked out to fit, `joints::fit_cut`) (where the steel stops from the work point: drawings only; since 2026-11-28, **structure file version 32**, `connections::CUT_BELOW_ZERO_VERSION`, it may lie below 0: the steel past the work point, a light end lapped onto the flange it bolts onto by the joint layout's L34 — before, refused), `shift?` (signed: the end moved sideways to fit, across the member towards what it bolts onto — `connections::shift_direction`; since 2026-11-02, stage 4.4, **used by the analysis**: `EndDesign::shift` → `Member::offsets`, a rigid end offset, see below) | m | a member end saying more than its `[member.design]`; refused: an end given twice, a gauge count not the lines', more than 3 lines, a hole smaller than its bolt, a distance below 0; a member or joint gone: kept, said (`StructureType::connection_notes`), not used. Read by OHL-Structure (`ohl_structure_link::joint_details`), the IFC exports (bolts, `export_joints`), the CSV export (`connections.csv`) and, since 2026-11-02 (stages 4.1 and 4.2 of [joint details](joint-details.md)), the ASCE 10-97 check: `Model::from_structure_type_with_bolts` / `load_with_bolts` read each into `MemberDesign::ends` (`[Option<EndDesign>; 2]`, at the member's first and second joint: `kind`, `onto` (`Onto::{Member, Plate, Other}`), `leg`, `bolts` (`EndBolts`: the connection's values over its library bolt's `diameter`, `hole`, `shear_capacity`, `shear_capacity_shank`, `ultimate`, `grade` (`design::Grade`, 2026-11-03); `threads_in_shear`), `bolt`, `holes` (from the gauge lines or bolt points), distances, `eccentric`, `restrained`, `notes`; `ohl_structures_fe::member_ends::read_connections`); `member_ends::end_conditions` gives each end's eccentric and restrained with their `Source` (given, design data, worked out — only at an end with a connection —, assumed) and the combined `Ends`; the ASCE 10-97 check (the bundled plugin `asce10` since 2026-11-18, the ends sent by `ohl_member_check::full`) takes the connection per end, the weaker governing, `Capacity::joints` (`check::JOINTS`, `[joints: …]` in what governs) saying where each came from; OHL-Structure's table shows `end_conditions` (`ohl_structure_link::joints`). A member without connections is checked as before. The bolt library of a structure read by path is `Bolts/` beside it (`BoltLibrary::beside`, `bolts::BOLTS_FOLDER`); `ohl structures fe --bolts`, `RunInput::bolts` (none: beside `dir`). OHL-Structure's deletions take the connections of the members and joints deleted along (`ohl_structure_edit::remove`), a member split moves its far end's (`links::insert_joint`). **Version 35** (2026-12-02, O44 L34 decision 25, `STACKED_ON_VERSION`): `stacked_on?` (a member id) — this end's leg lies on the leg of that member's end at this joint, on the same face of the flange both bolt onto, their one bolts at the same place: one bolt through the three plies (this leg, that leg, the flange), drawn and counted with this end; never together with `shares_bolt`; written only where an end is stacked (the automatic joint layout under the detailing practice's `faces.stack_light_ends`: `EndPlan::stacked`, its record's end field `stacked_on`; `Arrival::shares` with `SharedBolt::stacked`). **Version 33** (2026-11-29, O44 L34, `SHARED_BOLT_VERSION`): `shares_bolt?` (a member id) — the end's one bolt is also the one bolt of that member's end at this joint, on the other face of the flange both bolt onto: one bolt through three plies; the other end names this member the same way; written only where an end shares (the automatic joint layout: `EndPlan::shared`, its record's end field `shares_bolt`, taken out by a run again; or by hand). Read by the joint details (`ohl_structure_link::shared_bolt`: `Arrival::shares`, one bolt drawn and counted, the grip through the three plies; void and said in the end's notes where the two bolts no longer lie within 1 mm across their axis, are of different sizes, or the ends do not name each other); the core checks only that it names another member |
| `[[splice]]` | `TypeSplice` (`ohl_structures::connections`; 2026-11-05, still version 9): `id` (unique among splices, plates and members), `joint`, `members`, `cover` (`[[splice.cover]]`, `TypeCover`: `face` (`CoverFace`: outer, inner), `leg?` (`CoverLeg`: long, short; none: a flat part, counted on either leg), `thickness`, `material?`, `outline`); `covers_on(leg)`, `shear_planes(leg)` (one per cover, at least 1); `StructureType::splices`, `splice(id, joint)`; refused: an id twice or a plate's or member's, a thickness ≤ 0, two covers on the same face of a leg; a joint or member gone, an end onto a splice not joining it: said. `ohl_structures_fe`: `Onto::Splice { id, planes, covers }` (by the end's leg; both legs: the leg with fewer planes), `EndDesign::face`, `EndDesign::planes` (`member_ends::worked_planes`: a splice's covers; one lapped onto a member or plate); `member_ends::end_bolts` (the core's `asce10::end_bolts` until 2026-11-18; the plugins keep their copies) takes the bolts' given `shear_planes`, else a splice's, else the member's design data, else the worked-out lap's, else 1 (a given value differing from the worked-out one said). `EndDesign::continuous` (the member it runs on into; `member_ends::link_continuous` after reading the connections — `member_ends::continuous_problem` on the model, the partner's end made when missing; not one part: the kind dropped, said): no connection checked at that end (`end_bolts` none, gross section), concentric worked out, the restraint not. `member_ends::onto_leg` (`OntoLeg`, the core's `asce10::onto_leg` until 2026-11-18, sent to the plugins as `onto-leg`: the leg of the member an end with a connection bolts onto): its bearing too, the lower governing (ASCE 10-97 4.4, SIA 263 (76) with the member's own e_1) — [theory](../theory/joint-laps-splices.md). `connection_edits::add_splice` (covers outer and inner on each leg, the ends' `onto` set), `set_cover`, `remove_splice`; `edits::remove` takes a joint's splices and a member out of the splices, and a continuous end with a member gone bolted again; `links::insert_joint` renames the far end in the splices; `ExportStructure::splices`, `splices.csv` (one row per cover: `id`, `joint`, `members` `;`-separated, `cover_face`, `cover_leg`, `thickness_m`, `material`, `outline_m`) and a `face` column last in `connections.csv`; `ExportStructure::parts` (`part_chains`, filled by `export_joints`) as `parts.csv` (`part` — its first member —, `members`, `joints`, `length_m`, `steel_length_m`) and IFC `OHL_Member.Part` / `PartMembers`; `ExportPlate::cover` (`(splice id, "outer, long leg")`): a splice's covers in `joint_plates` (id `S1-outer-long`), in IFC an `IfcPlate` "splice cover" with `OHL_Splice` (`Splice`, `Cover` and the plate's values); the plate checks plan each cover (`plate_checks::cover_plans`: `Plan::Bolted::share` the cover's share by area, `Plan::Unplaced` a member's bolts not placed in a cover; `PlateUsage::plate` = "S1 (outer, long leg)"). Since 2026-11-19 (O44 J7, no format change): OHL-Structure's Lay out joints **proposes** leg splices (`ohl_structure_link::leg_splices`: two pieces of a leg of other sections in line; covers outer and inner on each leg bolted, the thicker piece's leg thick) and writes them only when the user confirms (`leg_splices::confirm`, `layout_run::write_splice`; pieces without bolts get provisional ones, listed in the layout record's `provisional`); a run keeps a splice it did not make and its ends' `onto` (also when replacing values given by hand); an end lapped on the outer face of a spliced member's leg where an outer cover lies **bolts through that cover** — worked out, nothing in the file (`joints::through_cover`, `Arrival::through`: seated on the cover, its grip the cover, the leg and the inner covers, the cover drawn round its bolts and checked for its whole force) | m | built, in active development, not approved yet ([proposal](joint-details.md#lap-joints-double-covers-continuous-members-proposal-2026-11-05)): the geometry, the plate-and-leg checks and the app follow (stages 2–5) |
| `[[crossing]]` | `TypeCrossing` (`ohl_structures::connections`; **version 39**, 2026-12-10, L34 question 77, `CROSSING_VERSION`): `joint`, `members` (two: one piece of each run, both meeting at the joint and each running on through it as one part, `kind = "continuous"`), `bolts` (`ConnectionBolts`; the layout writes one, of the members' design data), `packing?` (the packing's thickness between the two legs; none: they touch); the legs are those whose faces face each other (worked out: normals within 5° of opposite; a gap above 0.5 mm a packing; an overlap as modelled — both lines through the node — up to as far as the lines lie behind their faces taken as the legs back to back, said NOT ON THE SAFE SIDE), the bolt where the legs' gauge lines cross (the member's gauge, else midway between the nut clear of the root and the edge distance to the toe), the runs at least 20° apart; `StructureType::crossings`; refused: not two members or the same twice, a count of 0, a packing ≤ 0, the same pair at a joint twice; said and kept: a joint gone, a member not meeting there, not running on through it, the two of one run. `connection_edits::set_crossing` (`CrossingBolt`; written, the same pair replaced, removed; the file raised to 39). Written by the layout's crossing bolt (`ohl_structure_link::crossing_bolt::after_run`, `LayoutSettings::crossing_bolt`, off by default; `crossing_packing_max`, 16 mm; CLI `--crossing-bolt`, `--crossing-packing-max`); such a joint counted apart (`left_reasons::NothingKinds::crossing_bolted`), not whole. Not read by the analysis (`ohl_structures_fe` joins the runs at the node as before), not drawn in the joint details, not in the clash check, not checked, not in the exports yet | m | the structure types gaining the field renews the structures' part of OHL-Design's reference fingerprint (a reference state stored before is solved again once); built, in active development, not approved yet ([theory](../theory/joint-layout.md#a-crossing-bolt-where-two-runs-cross-question-77)) |
| `[[plate]]` | `TypePlate` (version 9): `id` (unique, not a member's), `joint`, `thickness`, `material?`, `outline` (local axes; empty: drawn around the bolts onto it; a simple polygon, its corners in order, that need not be convex — 2026-12-04, no format change: the automatic joint layout writes an outline **notched** round a member of the joint standing in the plate's thickness, `joint_layout::PlatePlan::notches`, `LayoutSettings::notch_plates`, `notch::bite`; the plate's solid (`member_solids::slab`, by its ears), its clash pieces (`clash::convex_parts`), its area and the plate checks read it as it is: each bolt's end and edge distance to the nearest edge, a notch's where nearer; the net section no wider than the section symmetric about the member's line at a notch between its bolts and the joint, `plate_checks::notch_width`; the free length past a notch to the plate's own edge, `plate_checks::far_edge`; `joints::bolts_near_edge` measures to a notched outline's edges themselves, not to their lines), `on?` (2026-11-20, **structure file version 23**, `connections::PLATE_ON_VERSION`, the automatic joint layout's L2: the member whose flange the plate lies on — the member `joints::plate_seats` seats it on (its plane with one member on it, the flange under its worked-out outline), the clash check's leg it lies on (not tested against it nor a member in line with it) and the plate's `leg` (`PlateDetail::leg`, its frame for corrections by hand); before, always the joint's leg, which for a plate on a bracing member's flange at a joint whose leg is another member put it in another plane; a member not at the joint said in `connection_notes`, the joint's leg then taken; none: the joint's leg as before; since 2026-11-20 (the layout's J6, no format change) a built-up member named: the plate seated on its angle facing the plate's members (`PlateSeat::on_given`; a plate without `on` at a built-up leg stays through the work point as before); written by the layout's `write_plan` for every plate it makes on a flange (not a plate in its member's own plane), `raise_version(23)`, with `LayoutSettings::plate_on`; not copied by `copy_ends`'s `copy_plate` (the copy on the joint's leg, as before); older files read unchanged, an older reader refuses version 23), `welded_to` (2026-11-04, still version 9 — "anything added before the next release": the plates of the same joint it is welded to; read both ways and through others, `StructureType::welded_assemblies(joint) -> Vec<Vec<id>>`, a **welded plate** = one assembly, several plates welded together so that every member bolting onto the joint reaches one; welded to itself refused, to a plate not of its joint said in `connection_notes`; `connection_edits::weld_pair`, `set_welded_to`, `make_welded_plates` (the joint's plates replaced by one per group of members, each welded to the ones before), `remove_plate` drops it from the others' lists, `copy_ends` maps it among the plates copied), `weld` (`[[plate.weld]]`, `TypePlate::welds: Vec<TypeWeld>`; 2026-11-04, still version 9 — "anything added before the next release": `to` (welds the two as `welded_to` does; `TypePlate::welded_ids` = `welded_to` ∪ the welds' `to`, used by `welded_assemblies` and `connection_notes`), `size?` (the fillet's throat a, SIA 263 6.3.2.6), `length?` (none: the seam's, `welds::Weld::seam_length`, one side), `kind?` (`WeldKind`: `fillet` default, `full_penetration`), `sides?` (2026-11-25, **structure file version 28**, `connections::WELD_SIDES_VERSION`, roadmap O44 J7b, the decision of 2026-11-19: the fillets, `1` one on one side of the plate, `2` one on each side — a `length` given is then both together, none each fillet the seam's —; none: not known, the check takes the worse of the two (files of before read so, never weaker than before); any other number refused; `connection_edits::WeldEdit::sides` (`Some(None)` clears), written by `set_weld` raising the file to 28, kept by `copy_ends`; written `2` by the layout's `write_plan` for its welded plate in a member's own plane (step 4; a weld given by hand keeps the user's), `raise_version(28)`; `ohl_structure_link::welds::Weld::fillets`, `plates::WeldInput::sides`, the label "a6 × 220, 2 sides"; older files read unchanged, an older reader refuses version 28); `StructureType::weld_between(a, b)`; given on both plates, twice, or a size/length ≤ 0 refused; `connection_edits::set_weld(doc, t, a, b, WeldEdit { size, length, kind })` writes it on the plate already holding it (else the one whose `welded_to` named the other, the name moved into the weld), `weld_pair(.., false)`, `remove_plate` and `copy_ends` keep the welds in step), `kind?` (`PlateKind`: `bolted` default, `welded`; 2026-11-03: welded onto the joint's leg; **read only since 2026-11-04**: the joint's plates of kind `welded` are one welded assembly — one alone a plain plate —, said in `connection_notes`; dropped by the first welding edit at that joint, `add_plate` no longer takes a kind), `leg_bolts?` (`[plate.leg_bolts]`, `TypePlate::leg_bolts: Option<PlateLegBolts>`, **structure file version 20**, `connections::PLATE_LEG_BOLTS_VERSION`, 2026-11-19, the decision of that day: the plate's own bolts onto the joint's leg — `member` (a member meeting at the joint; a leg running on: either piece), `leg?` (`BoltedLeg` `long`/`short`: the flange the plate lies on; none: the one whose normal is the bolts' of a member end onto the plate, else the plate's), `bolts` (`ConnectionBolts`; the count is the places'), `bolt_points` [[along the member from the work point — negative past the joint —, across its flange from the heel]]; since 2026-11-20 (the layout's L5o, no format change) also written by the layout's `write_plan` for a flat plate on a member that nothing of the joint's legs bolts onto, its `leg` always named (an equal-leg angle: `long` the leg along the section's y, as the joint details read it); since 2026-12-03 (O44 L34, decision 31, its first part; **no format change**, the structure file version stays 35) also read and written for a plate on the **outer face of an angle of a built-up member** it names (`on`) whose angles are known (two back to back, two in a star, four in a cross): the bolts pass through the flange of the angle the plate lies on — the one facing the first member on the plate, as the plate itself is drawn —, `bolt_points` along the member from the work point and across that flange from that angle's heel, no `leg` (the angle's flange is told by the plate), grip that flange and the plate, one shear plane unless given (`joints::plate_leg_arrival`; before, such bolts were read as "not an angle", said in the plate's notes, and the layout wrote none: `LayoutSettings::built_up_holds`); a member not at the joint, no places, a count differing or `both`/`none` said in `connection_notes`; written by `ohl_structure_edit::connection_edits::set_plate_leg_bolts(doc, t, id, Option<&LegBolts>)`, raising the file to 20; older files read unchanged; since 2026-12-05 (**structure file version 36**, `connections::PLATE_LEG_BOLTS_ANGLE_VERSION`, the automatic joint layout's L34, question 50 (a), decided 2026-12-04) `angle?` (`PlateLegBolts::angle: Option<u32>`): on a built-up member of angles, the angle the bolts pass through by its place among the section's angles (`[[section.part]]`), from 1 — with `leg`, that angle's long or short leg (none: the one whose normal is the plate's) —, whatever members the plate carries (`joints::plate_leg_arrival`: a bent plate's flat on that angle's other leg carries none; none: the angle the plate's first member faces, as before); 0 said in `connection_notes`; written by the layout (`HoldPlan::angle`) and by `set_plate_leg_bolts` (`LegBolts::angle`, refused at 0), raising the file to 36; older files read unchanged), `bend?` (`[plate.bend]`, `TypePlate::bend: Option<TypeBend>`, **structure file version 22**, `connections::PLATE_BEND_VERSION`, 2026-11-19, the automatic joint layout's J2b: this plate and `to` — another plate of the joint — are the **two flats of one bent plate**: `to`, `angle` (`Angle`, the angle the plate turns through, between 0 and 180°), `inner_radius` (the inside bend radius), `line?` (two points where the two flats' middle planes meet, local axes as the outline); `StructureType::bent_pairs(joint) -> Vec<(flat naming the bend, flat it is bent from)>`; not a welded assembly (`welded_assemblies` unchanged); a `to` not of the joint or itself, an angle out of range, a negative radius, flats of other thicknesses and a line not of two points said in `connection_notes`; written by the layout's `write_plan` with `raise_version(22)`; older files read unchanged, an older reader refuses version 22), `held_by?` (`TypePlate::held_by: Option<String>`, **structure file version 24**, `connections::PLATE_HELD_BY_VERSION`, 2026-11-22, the automatic joint layout's L14, the decision on L12's question 3 / L10's question 5: the member whose **own end bolts onto the plate hold it** — its `[[connection]]` at the plate's joint `onto` the plate; where nothing runs through the joint, the base member the plate lies `on`; its bolts on the plate are the plate's holding bolts in the joint checks (`joint_groups::holding_groups`, as the joint's leg's; its flange's bearing under them) and the forces of ends laid onto it are not followed through its bolts (`joint_groups::riders`: it holds a plate); `ohl_structure_link::PlateDetail::held_by`; a plate whose holder lies on its own flange: that member not moved by the plate (`joints::seat`); a member not at the joint, or one whose end there does not bolt onto the plate, said in `connection_notes`, kept, not used; written by the layout's `write_plan` (an end planned onto a plate on its own flange, `LayoutSettings::base_holds`), `raise_version(24)`, the record's `held_by` mark; older files read unchanged, an older reader refuses version 24), `between?` (`TypePlate::between: bool`, default false, **structure file version 25**, `connections::PLATE_BETWEEN_VERSION`, 2026-11-22, the automatic joint layout's L15: the plate lies **between the angles** of the built-up member it is `on` — in the gap between two of its angles, on the back of the one its members look across (`joints::between_corner`: the angle whose back faces another across the gap, the members' outstanding legs pointing across it), as thick as the gap, its members on its far face (`joints::seat`, `joints::between_seat`), drawn in that back's plane (`plate`'s flange plane), its own bolts onto that member (`[plate.leg_bolts]`, `joints::plate_leg_arrival`) through the plate and the angle on each of its faces where one lies there — two back to back: grip both angles and the plate, **two shear planes** unless `shear_planes` is given, worked out; one in a star; `PlateDetail::between`, `PlateSeat::between`; the clash check tests it against the member it lies between (`clash::clashes_of`; a plate and the member it lies on otherwise never tested); without `on`, said in `connection_notes`; `on` a member that is no built-up member of angles: drawn as any plate on it, said in the plate's `notes`; written by the layout's `write_plan` (`PlatePlan::between`, `LayoutSettings::between_plates`), `raise_version(25)`, the record's `between` mark; older files read unchanged, an older reader refuses version 25), `also_bolts?` (`[plate.also_bolts]`, `TypePlate::also_bolts: Option<PlateLegBolts>`, **structure file version 26**, `connections::PLATE_ALSO_BOLTS_VERSION`, 2026-11-24, the automatic joint layout's L20, L19's question 6: the plate's **own bolts onto a second member** it lies on — a **level plate across two horizontals**: lying on the level legs of two horizontals meeting at the joint, `on` the first and held by its `leg_bolts` onto it, these onto the second; the fields as `leg_bolts` (`member`, `leg?`, `bolts`, `bolt_points` [[along that member from the work point, across its flange from the heel]]); `joints::plate_leg_arrival` makes that member's end bolted onto the plate (`PlateDetail::also_bolts`), the plate drawn round them, its bolts counted by the bill of materials (`quantities`) and the holes through that member; in the joint checks both holders' bolts are the plate's holding bolts (`joint_groups::holding_groups`: each holder's group carrying the other ends' forces whole or none, each with and without the force the plate may pass from the other holder — since 2026-11-24, L21, `joint_groups::passed`, `GroupPlan::passed`, `Source::passed`, `EndSteel::passed`, the plate checks' `Plan::{Bolted, Weld}::passed`: a statically safe bound, the larger bolt by bolt; before, NOT ON THE SAFE SIDE said), each holder's bearing under them (`bearing_groups`), and the ends on the plate ride on each holder ending at the joint (`joint_groups::riders`: its own end bolts carry their forces too, L14's path); the after-writing checks of `layout_run` (inside the outline, on that member's steel past its cut, no hole overlapped) as for `leg_bolts`; `apply_detail` maps its member like `leg_bolts`'s; a member not at the joint, the member `leg_bolts` names, no places, a count differing or `both`/`none` said in `connection_notes`; written by the layout's `write_plan` (`PlatePlan::also`, `LayoutSettings::level_plates`), `raise_version(26)`, the record's `also_bolts` mark; older files read unchanged, an older reader refuses version 26); **read differently, no format change (2026-12-04, O44 L34, question 44):** a plate `between` thicker than the gap of the two angles back to back it lies between, and a plate a member of two angles back to back is bolted `onto`, make the joint details draw that member (every piece that is one part with it) with its angles as far apart as the plate is thick at the joint (the link crate's `astride::as_written`, `spread`; said in the member's notes, the section untouched), and an end bolted onto such a plate is read as one of its angles astride it (`astride::single_view`: `Profile::angle` given with the parts kept — two shear planes worked out, the grip through both legs and the plate; since 2026-12-05, O44 L34 question 55, the core's member ends take such an end so too — `member_ends::fills_gap`: a plate no more than 2 mm thinner than the section's gap or thicker than it, two planes worked out and proved, over the member's design data; a plate thinner by more than 2 mm still one plane, packings not counted); the automatic layout plans both so with `LayoutSettings::gusset_practice`) | m | gusset plates, any number per joint; `plates.csv` in the CSV export (`kind` and `welded_to` (`;`-separated) columns last, as the file gives them), `IfcPlate` in IFC (a plate of a welded plate: `OHL_Plate.WeldedTo`, the others of its assembly; `ExportPlate::assembly`; its welds: `OHL_Plate.Welds`, `ExportPlate::welds`); `plates.csv` also `weld_to`, `weld_kind`, `weld_size_m`, `weld_length_m` and (2026-11-25) `weld_sides` (`;`-separated, one per `[[plate.weld]]`; IFC's `OHL_Plate.Welds` names the sides when given). The member checks treat all plates alike (members bolt onto any; `member_ends` reads plates for `Onto::Plate` only). **Plate checks** (2026-11-04): `ohl_structures_fe::plates` (`BoltGroup`, `PlateSteel`, `bolted`, `WeldInput`, `weld`, `Checked`, `PlateCheck`, `NOT_RUN`; simple: none; since 2026-11-18 ASCE 10-97 and SIA 263 their bundled plugins' `joint-check-full`, `plate_usage_cases`), planned by `ohl_structure_link::plate_plans(text, sections, bolts) -> PlatePlans` and checked per case by `plate_usage(plans, axial, strength) -> Vec<PlateUsage>` (`joint`, `plate`, `part: PlatePart::{Member, Weld}` — since 2026-11-19 also `Holding(holders)` (a plate's bolts onto the leg holding it), `Bearing` (every bolt onto the member `plate` names at the joint), since 2026-11-22 (L14) `EndBolts(ends)` (the member `plate` names, ending at the joint: its own end bolts under its force and those of the ends laid onto it near its end, `joint_groups::riders`; the groups of what it bolts onto, a plate's holding bolts and a welded plate's welds follow those forces through too, each bolt and weld the larger of with and without them; since 2026-11-22, L14's question 2, a plate's own checks under such a member's bolts too: the larger of its own force and the resultant's size along its line, `plate_checks::bolted_force`, a resultant turned more than `RESULTANT_TURN` = 15° said not on the safe side), `EndSteel(ends)` (2026-11-22, L14's question 2: the member `plate` names, its own steel at its end bolts — its tension capacity by the code's plugin, the least over its ends of net section, block shear and bolts, read once per structure by `ohl_member_check::capacities`, against the larger of its own force and the resultant with the ends laid onto it, `joint_groups::EndSteel`; no plugin interface changed) and `NotChecked(words)` (something at the joint not checked, without a usage; since 2026-11-22 also "NOT CHECKED, NOT ON THE SAFE SIDE: …'s own steel at its end bolts …" where the code's plugin gives no tension capacity), the joints' bolt groups planned by `joint_groups::group_plans` into `PlatePlans::groups` for a tower at level 3 or more of its own members (`plate_checks::joint_checks_apply`; `plate_plans_in` and `analyse_structure` plan then even without plates) and checked per case by the plugin's `joint-check-groups` (`joint_groups::group_rows`), appended after the plates' parts in `CaseResult::plates` (the same order in every case); `joint_states` is the joint's usage and state over all of them ([theory](../theory/joint-groups.md)), `force`, `usage?`, `governs`, `checks`, `notes`, and since 2026-11-19 `does_not_fit?` — a group that does not fit as given (a bolt's hole not within its flange, a holding bolt outside the plate, holes in one ply overlapping, a bolt beyond a member's known end): its words, no usage, `governs` starting with `joint_groups::DOES_NOT_FIT`, not sent to the plugin; `joints_not_fitting(plates)` the joints so, coloured failing in OHL-Structure's 3D view (`results_tab::DOES_NOT_FIT_COLOUR`), said in Joint details and on their own rows of the report's *Joints — usage per joint*, counted apart; in-line pieces not said continuous each end at the joint, decided 2026-11-19) into `CaseResult::plates` (`governing_plate`, `joint_states`; `analyse_structure`, a structure of its own members only), `StructureRun::checks` a `plates` summary ([theory](../theory/joint-plates.md)). `ohl_structure_link::PlateDetail` (OHL-Structure's joint details) carries `leg_bolts` (2026-11-19: `Option<Box<Arrival>>`, the leg's end as bolted onto the plate by its `[plate.leg_bolts]`, `joints::plate_leg_arrival`; its bolts drawn round by the worked-out outline, counted by the bill of materials, the plate's holding bolts in the joint checks; not usable: said in `notes`), `also_bolts` (2026-11-24, L20: the same for `[plate.also_bolts]`, the second holder's end as bolted onto the plate; `PlateDetail::holding_ends()` gives both; since 2026-11-24 (L21) both's bolts are pieces of the clash check (`clash::ClashPart::PlateBolt { plate, member, index, piece }`, `ClashPart::plate_of_bolt`; not tested against their plate, their shank against the member they hold it onto and one in line with it, the bolts of ends onto that member; a clash a note of the plate and, in the layout run's checks after writing, the plate's), as the plate and its members are), `through` (2026-11-04: the outline's normal turned away from the members bolted onto it, the close-up draws the plate as a solid of its thickness that way; none: no outline — a plate with no member onto it and no `outline` given has none, `NO_OUTLINE` said in `notes`, and no grip takes it), `welded_to` (direct partners, both ways and the old kind), `assembly` (its welded plate, itself among them — since 2026-11-19 also the other flat of its bent plate: one part in the clash check, the joints' own checks and the labels, no seam or weld between them; `joints::bend_plates`), `bend` (2026-11-19, J2b: `Option<BendDetail { to, angle (degrees), inner_radius, line? }>` on the flat naming the bend; its notes say the bend's own bending is not checked, NOT ON THE SAFE SIDE where it governs; the bill of materials weighs that flat from the developed area, `quantities::bend_shortening`; IFC `OHL_Plate.BentWith` and `OHL_Plate.Bend`, `ExportPlate::{bend, bent_with}`, `WeldedTo` without the bent partner), `welds` (`welds::Weld { with, ends, sides, kind, size, length, fillets }` — `sides` the directions from the seam into each plate, `fillets` the file's `sides` (2026-11-25) — the file's weld data when given, `label()` "a6 × 220" drawn in the close-up and face view: the seam where it meets a plate of its assembly listed after it, `welds::seam` — the stretch of the planes' common line both outlines reach within the thicker plate's thickness + 5 mm; two plates welded directly that do not meet are said in `notes`), `leg` (the member it lies on: its `on`, else the joint's leg), `edges` (the distances its edge keeps from each member end's bolts, in words) and `notes` (bolts nearer its edge than that, an outline given in the file); `ohl_structure_link::PlateFrame::of(joint, plate)` (2026-11-04) its own axes for corrections by hand (`n` the outline's Newell normal, largest component positive; `u` along its `leg`, else its first member, laid into the plane; `v = n × u`; `origin` the work point laid onto the plane; `work_point` its distance off the plane; `to_uv`/`to_3d`/`corners`/`outline`, `meet` a view's ray with the plane), `offset_outline`, `insert_corner`; `connection_edits::set_plate_outline` / `clear_plate_outline` write or take out `outline` (format unchanged); an outline worked out encloses every bolt onto it with an ellipse of the member end's minimum end distance along the member and edge distance across it (the code's plugin's `bolt-distances` from `ohl_structures_fe::bolt_rules::basis`, force none: the plugin's own bolt capacity since the third round; the plate's thickness and steel), where no code gives minimums the structure's default minimums (`[default_bolt_minimums]`, "default minimum, assumed, not a code's"); no bolts of known diameter: the end's own end and edge distances, else 1.5 d assumed **`[plate.paired]`** (`PlatePaired`, version 31, O44 L33, 2026-11-27): the plate is the second plate of a member end lying between two plates — `plate` (the first, the end's `onto`), `member` (the end), `packing?` (between the plates where they hold each other; none: the end's leg thickness), `bolts?` (its own bolts through it, the packing and the first plate; none: not held, the end in one shear plane, said), `bolt_points` (along the member from the work point, across its leg from the heel); read by the core as `EndDesign::paired` (`Paired`: id, thickness, held) and two shear planes (`member_ends::worked_planes`), drawn by the joint details as `PlateDetail::paired` (`two_plates::PairedDetail`: packing outline, its bolts, their grip). Two plates of a joint whose `leg_bolts` name the same member and the same places (within a millimetre, the same size and number), one on the outer and one on the inner face of the same flange, are **one row of bolts through plate, flange and plate** (O44 L34, 2026-12-04; no mark in the file, no new version): the joint details mark both (`Arrival::shares` on each plate's `leg_bolts`, `shared_hold`), the outer plate draws and counts the row, the checks take each plate's plane with its own force and the flange's bearing with both. A plate's own bolts (`PlateDetail::leg_bolts`, `also_bolts`) are drawn where the plate lies (O44 L34, 2026-12-04; before, always from the flange's outer face): on a flange's inner face their `bolt_points` lie on the face between flange and plate and their `bolt_axis` points out through the flange — head on the outer face, nut over the plate (`joints::held_inner`); the holes of one flange are compared on its outer face (`joints::held_hole`). |
| `.ohlb` (`Bolts/` beside a structure; project library kind `bolts`; `libraries/bolts/example-bolts.ohlb`, to start with `libraries/start/bolts/metric-bolts.ohlb`) | `ohl_structures::bolts::{BoltLibrary, BoltType}`: `format = "ohl-bolts"`, `version = 1`, `[[bolt]]` `id`, `name?`, `description?`, `diameter`, `hole?`, `grade?`, `ultimate?`, `yield?`, `shear_capacity?` (per plane, threads in), `shear_capacity_shank?`, `tension_capacity?` (**the bolt's ultimate tensile load, F_u × A_s** — its ultimate tensile strength × its stress area, decided 2026-11-19; not a design value: ASCE 10-97 4.3.3 takes 0.6 of it, SIA 263 (77) 0.9 of it over γ_M2; carried into `ohl_structures_fe::design::EndBolts::tension_capacity` by `member_ends::read_connections`, dropped where a grade set on the member's bolts differs from the library bolt's), `head_across_flats?`, `head_height?`, `nut_height?`, `grip?`, `mass_kg?`; `load_all` (several files, the first of a twice-given id kept, said) | m, Pa, N, kg | bolt libraries (2026-11-02); a connection names a bolt (`bolts.bolt`); `ohl_structure_link::joint_details` takes them (`BoltSet::bolt`, `drawn`), the ASCE 10-97 check their `shear_capacity`, `shear_capacity_shank` and `ultimate` (`EndBolts`, 2026-11-02); OHL-Structure's `LibKind::Bolts` (import, export, what no library has); the IFC exports through it (`--bolts`, File › Export) |
| `.ohlcp` (`Connections/connection-presets.ohlcp` next to a structure) | `format = "ohl-connection-presets"`, `version = 1`, `[[preset]]` with `name` and the fields of a `[[connection]]` but `member`, `joint`, `onto`, `bolt_points` (`ohl_structure_edit::connection_edits::{parse_presets, presets_text, CARRIED}`; each preset read as a connection to check it) | m | OHL-Structure's connection presets (stage 3, 2026-11-02): an end saved as one, one applied to an end (`put_carried`) |
| `[[generator]]` | tables (`generators`, kept unread by the core): `id`, `kind` (`panels` / `crossarm` / `peak` / `copy_face`) and its inputs | m | a body generator's record, read by `ohl-structure-edit` (`body::Generator`): panels `bottom?`, `feet`, `waist` (a length or [across, along]), `panel` [{`top`, `bracing` (`single`/`x`/`k`/`diamond`/`warren`), `horizontal`, `width?` (not the last panel; `Panel::width`), `redundants?` (`none`/`one`/`two`, `body::Redundants`), `plan?` (`none`/`x`/`diamond`, `body::Plan`)}], `plan_auto?` (`body::Plan`; slope changes and crossarm levels); crossarm `points`, `shape` (`triangular`/`rectangular`), `one_arm?` (bool); the optional fields are written only when on and read as off when absent (older files read as before, built the same: `generators_tests.rs` keeps a reference); version 6: the structure application raises the file to 6 when it writes a generator using one (`Generator::uses_options`), so an older one says "newer" instead of refusing them as unknown fields; peak `points` or `height`; copy_face `body` (a panels generator), `face` (`x+`/`x-`/`y+`/`y-`) |
| `[[bolt_grade]]`, `[[member]] bolt_grade` | `ohl_structures::bolts::BoltGrade` (`StructureType::bolt_grades`, `TypeMember::bolt_grade`; **structure file version 21**, `structures::BOLT_GRADE_VERSION`, 2026-11-19, the decision of that day: "add a command to set it"): `grade` (unique, trimmed), `ultimate` (f_ub, above 0), `yield?` (f_yb, above 0, no higher than `ultimate`), `source?` (where the values come from), `set_by?` (`bolts::SET_BY_COMMAND` = `"command"`: OHL-Structure's Design › Bolt grade…); a member's `bolt_grade` names one (a name the file does not give, a grade given twice or not valid: refused); `StructureType::bolt_grade(name)`, `member_bolt_grade(id)`, `BoltGrade::{validate, words}` ("bolt grade 8.8 set by command: f_ub 800 MPa, f_yb 640 MPa (SIA 263:2013, 3.4.2, Table 2)"); the grades the command offers: `bolts::SIA263_GRADES` (`StandardGrade { grade, yield_mpa, ultimate_mpa, elongation_pct, used_in_switzerland }`, SIA 263:2013, 3.4.2, Table 2, `SIA263_GRADES_SOURCE`; `StandardGrade::sia263(name)`, `record()`) | Pa | the members' bolts take the grade: `ohl_structures_fe::member_ends::apply_bolt_grades(model, file) -> notes` (called by `Model::from_structure_table` for every structure file, after the connections; `bolt_grade` stripped from the model's members) puts it on `MemberDesign::bolt_grade` and its ultimate strength and name on the member's `design.bolts` and every end's `EndBolts` — a capacity given for another grade (an `ultimate` or grade differing) dropped (shear, shank, tension), said in the end's notes and `Model::bolt_grade_notes` (one line per grade with its member count; in the run's notes of OHL-Structure, `ohl structures fe` and the line's structure checks, prefixed `model:`); `ohl_structure_link::joint_groups` takes the grade's f_ub and name over a bolt's own and adds its words to each group's notes (the library's tension capacity only where `grade_agrees`); `joints::BoltSet::grade` shows it. Written by `ohl_structure_edit::set_bolt_grade(doc, members, Option<&BoltGrade>) -> GradeSet { changed, unchanged, missing }` (one edit: one undo step; the grade's record replaced by name; records no member names removed; the file raised to 21 only when a grade is set), OHL-Structure's Design › Bolt grade… (`bolt_grade_window`, [user guide](../user-guide/bolt-grade.md)). No silent default: a member without a grade keeps its bolts' own strengths. Older files read unchanged |
| (no file key) `Model::bolt_library` | `ohl_structures::bolts::BoltLibrary` (2026-11-26): the bolt library a structure file was read with (`from_structure_table`; empty for a model file — the validation's `structures.fe` takes an optional `bolts` input) | — | what the default bolt of a member without bolts in its data is picked from (`ohl_member_check::default_bolts`, `member-check-default-bolts`); no format change |
| `[default_bolt_minimums]` | `ohl_structures::bolts::DefaultBoltMinimums` (`StructureType::default_bolt_minimums`, `Model::bolt_defaults`): `end`, `edge`, `spacing`, each optional, numbers above 0 (0 or less refused, named) | bolt diameters | version 18 (2026-11-18, third round, **Decision:** "put a default minimum"; the file raised only when one is given, `ohl_structure_edit::set_default_bolt_minimum`, OHL-Structure Design › Analysis *default bolt minimums [d]*): the **default minimum bolt distances** — end and edge 1.5, spacing 3 when not given (`DefaultBoltMinimums::{END, EDGE, SPACING}`) — that the bolt tools, the bolt layout form, the plate outlines and the joint layout (`LayoutSettings::defaults`, from the file by `lay_out`) keep where no design code gives minimums: the simple check, a plugin without `bolt-distances`, or one that gives none for the bolt (`ohl_structures_fe::bolt_rules::assumed`; `BoltRules::assumed` holds why; `code` = `DEFAULT_MINIMUM_WORDS` "default minimum, assumed, not a code's", said wherever shown). Never in place of a code's own minimums; no check reads them. The joints' drawing takes the default spacing and end distance for a pitch and end distance not given (`Source::Assumed`). Not in `.ohlfe` model files (the model's defaults then) |
| `[[generator]] kind = "joint_layout"` | one table (`id = "joint-layout"`, among the `generators`, the core reading only its `provisional` list; left out of the body generators by `ohl_structure_edit::body::generators`) | m | the **automatic joint layout's record** (2026-11-18, `ohl_structure_link::layout_run::LayoutRecord`): its settings (`gap`, `pull_back`, `shift_limit`, `plates` = `bolted`/`welded`, `bolt?` and `bolt_diameter?` the bolt picked, `presets?` [[class, preset name]]), `joints` (laid out), `ends` [[member, joint, field…]] (the values it set: `cut`, `shift`, `onto`, `bolts`, `gauge_lines`, `preset` — a preset's fields —, `kind` and `face` — two members in line joined as one part or nested, since 2026-11-18 —, and the mark `gauge`: drawn with its gauge line through the work point, for the drawings and the clash check only; since 2026-11-28 (O44 L34, lap first) the mark `lap` (`layout_run::LAP`, `EndPlan::lapped`): the end slid along its own axis so that its bolts land on the flange it bolts onto, its `cut` then possibly below 0 (structure file version 32) — a mark only, no field of the file, the user's once the cut is edited; (2026-11-29, O44 L34, ends a few degrees off bolted flat) the mark `pulled_flat=3.4` (`layout_run::PULLED`, `EndPlan::pulled`): the end planned bolted flat though its leg lies that many degrees off the flange it bolts onto, pulled in by its bolts — the joint details draw it lying flat (`Arrival::pulled`: its direction and its profile's axes turned about the work point; not drawn flat where the end now lies more than 0.5° farther off than recorded), a mark only, no field of the file, the user's once `onto` is edited; since 2026-11-20 `onto=<member>` (`layout_run::ONTO_HAND`) in place of `onto`: an `onto` given by hand that the layout kept — the end laid out onto that member or onto a plate it made on it; taking the run's values out puts the hand value back, so a run again keeps it, an edit of the end's `onto` makes the new value the user's), `rolled` [[member, the roll before as `"x deg"`]], `made` [[plate id, joint, `thickness`?, `outline`?, `welded_to`?, `weld`?, `own_plane`?, `bend`?, `leg_bolts`?, `short`?, `also_bolts`?]] (the plates it made and their automatic fields; since 2026-11-24 (L20) `also_bolts` (`layout_run::ALSO`): a level plate's `[plate.also_bolts]` the layout gave (provisional, the plate listed in `provisional`); since 2026-11-24 (L20 item 2) `axis_out=<mm>` (`layout_run::OWN_OUT`, `LayoutRecord::own_out`) with `own_plane`: the plate in its member's own plane puts that member's axis this far (more than the plate's thickness) farther out of the flange than a flat plate would — the estimated eccentricities take it as that end's plate offset, a run without them says NOT ON THE SAFE SIDE; since 2026-11-26 (L28, `LayoutSettings::bent_offset_analysed`) also with `bend`: a plate bent once from the flat plate (only where no welded plate fits) putting its member's axis more than its thickness out of or nearer the flange, up to 40 mm — the mark its size, taken of either sign; since 2026-11-19 `weld`: its `[[plate.weld]]` to the flat plate, `size` and `length` written, and the mark `own_plane`: a plate in its member's own plane — the joint details seat that member on its outline, moved along the welded flat plate's normal (`PlateSeat::lift`), and the clash check tests it against the leg; since 2026-11-19 (J2b) `bend` with `own_plane`: a bent plate's flat in its members' plane, its `[plate.bend]` the layout's (`layout_run::BENT`; an inside radius changed by hand since is kept, the mark dropped by the follow) — its members seated on its outline square to it where its plate stands nearly square to the flat one (the joint details' `PlateSeat::lift` falls back to the plate's own normal below 0.2), and `leg_bolts` (`layout_run::HOLD`): the `[plate.leg_bolts]` the layout gave the flat on the flange (two provisional bolts onto the member it lies on) — since 2026-11-20 (L5o) also a flat plate's own provisional bolts onto the member it lies on where nothing of the joint's legs bolts onto it; since 2026-11-20 `short` (`layout_run::SHORT`, L2's follow-up): a plate whose outline stops short of the work point — the joint details draw it round its members' legs from the flange's toe over their bolts and the flange under them (`joints::plate`, `leg_strip` with the flange's toe), the run writing that outline cut straight short of what it would run into (`PlatePlan::cuts`); and (L3, 2026-11-20) `bend` with `own_plane` also on a plate bent by a few degrees from step 4's flat plate (its member's leg twisted a few degrees off the flange; `[plate.bend]` unchanged, no weld); also [[splice id, joint, `splice`, `cover <thickness>`]]: a `[[splice]]` it made, two angles of other sections in line, covers outer and inner on each leg bolted — taken out by a run again only while its covers are as written, else kept as the user's; since O44 J7 (2026-11-19) the layout makes none, it proposes them and the user confirms — a confirmed splice is not listed here), `provisional` [[member, joint]] — since 2026-11-19 (J2b) also [[plate, joint]] for a plate's own bolts the layout gave — (bolts not chosen yet: the tower stays level 3 for the joint details — read by the core since the third round, 2026-11-18: `StructureType::provisional_bolts`, `structures::JOINT_LAYOUT_RECORD`, `detail()` level 3 while any is listed, `level_note()` the words shown by OHL-Design's structure picker, properties and type workspace and OHL-Structure's level chip, `joint_details_not_applied` the run's and the command line's note; OHL-Structure's own `provisional_note` and the run reading the file without `joint_details` are gone), `hand` [[joint, why]] (left for a hand detail; since 2026-11-28, O44 L34 step 1, also what the look at a joint as written finds — `ohl_structure_link::not_whole`: a plate that nothing holds, words starting "nothing holds plate ", and a clash left, words starting "a clash left: " — joined to the ends' words by "; " as before: such a joint is not counted whole; `left_reasons::split_row` splits them out, classes `plate-not-held` and `clash-left`; no version change, the core passes the row through), `oriented` [[member, the roll before, `chord`/`plan`/`face`]] (2026-11-18: the members **Orient angles** turned, `ohl_structure_link::orient_angles`, `LayoutRecord::oriented`, `OrientKind`; `face` since the tuning on real towers the same day: a member of a steep face, one leg in it, the other out of the tower — an older OHL-Structure drops a `face` row (its kind unknown) and so takes such a roll for one given by hand; the layout keeps a `chord`'s roll and may turn a `plan` or `face` member's; `rolled` kept only while a joint of the member is laid out with the turn). Since 2026-11-23 (O44 L19) `plane_turns` [[member, the roll before, the roll with the turn, the run's kind `leg`/`chord`/`bracing`, the run (its first member)]] (`LayoutRecord::plane_turns`, `PlaneTurnRow`): the turns **Orient angles** set from the joints' planes and not weighed yet — the next layout run (`LayoutSettings::weigh_turns`, on) weighs each run's turn over every joint its members reach (`ohl_structure_link::weighed_turns`), keeps it only where none of them is laid out worse and one better, else writes the roll before back, and lists none afterwards; a row counts only while the member's roll is still the one written with the turn (a roll changed since is the user's), Orient angles from the outline alone takes the rows of what it sets, pieces confirmed one part (J9) move both rolls of their rows alike; written only when there are rows; an OHL-Structure older than 2026-11-23 drops them when it writes the record again (the turns then stay as written, unweighed). No version change. Since 2026-11-25 (O44 L25) `flange_turns` [[member, the roll before, the roll with the turn, the kind `half`/`quarter`/`offered`/`none`, the words]] (`LayoutRecord::flange_turns`, `ohl_structure_link::flange_turns::FlangeTurnRow`): the members the layout weighed for an end whose outstanding leg points into the flange — half a turn or a quarter turn either way laid out and weighed over every joint the member reaches (`LayoutSettings::flange_half`, `flange_quarter`, on); `half`/`quarter`: the turn applied (the member's roll is the roll with it; a run keeps that roll and never turns it again — not restored like `rolled`), `offered`: the roll is the designer's, the turn only offered (Lay out joints applies it when ticked, `flange_turns::apply_offered`, the row then `half`/`quarter`), `none`: neither turn helps, left; a row counts only while the member's roll is still its own (applied: the roll with the turn; else the roll before), and a member with such a row is not weighed again; the follow drops a row whose roll an edit changed (the user's now); written only when there are rows; an OHL-Structure older than 2026-11-25 drops them when it writes the record again (an applied turn's roll then reads as one given by hand). No version change. Since 2026-11-26 (O44 L28) `own_turns` [[member, the roll before the run, the roll the turns chose with L20 item 2's far-out welded plates, the roll chosen without them, the kind `with`/`without`, the words]] (`LayoutRecord::own_turns`, `ohl_structure_link::own_turns::OwnTurnRow`): the members whose turn (the run's half and quarter turns, L10's other faces) those plates change, decided with and without them over every joint the member reaches (`LayoutSettings::own_turns_weighed`, on; the second layout `LayoutSettings::turns_without_own`); `without`: the roll chosen without them kept — written as the member's roll, held by later runs (never turned again; not in `rolled`, not restored), the program's roll for L25's weighing; `with`: the roll chosen with them kept (the run's own choice, not held); a row counts only while the member's roll is still the one it kept, and a member with such a row is not decided again; the follow drops a row whose roll an edit changed (the user's now); written only when there are rows; an OHL-Structure older than 2026-11-26 drops them when it writes the record again (a roll kept without the plates then reads as one given by hand). No version change. Since 2026-11-27 (O44 L32) members one part with another (`continuous`, in the file or either layout) are decided as one: a row for every member of the part, all of the same kind (every member held at its roll without the plates, or every member at its roll with them), the words naming the part; for a member of a part whose own roll neither layout changes, `with` and `without` may be alike. No version change. Since 2026-11-19 (O45 A2) `estimated_eccentricities = true` (`LayoutRecord::estimated`, written only when on; `eccentricities::set_option` makes a record of the key alone where there is none and removes such a record when turned off): the option **Estimated eccentricities** — at level 3 the analysis takes the shifts the layout's planner estimates ([theory](../theory/estimated-eccentricities.md)); an OHL-Structure older than 2026-11-19 ignores it and drops it when it writes the record again; the core passes it through. Since 2026-11-19 (J3 and J4, no format change): `rolled` may hold a turn chosen for the whole member (its ends' turns within 2° of each other, an equal-leg angle's leg bolted changing between its ends; the classes turned in the decided order), and Orient angles keeps such a `plan` or `face` member's roll (`OrientRun::by_layout`); **Apply this joint's detail to similar joints** (`ohl_structure_link::apply_detail`) copies a joint's `ends`, `made` plates, `provisional` bolts, `joints` and `hand` marks onto the joints of its kind with its connections and plates (`onto`, `other_onto`, a plate's `outline`, `welded_to`, welds' `to`, `[plate.bend]` `to` and `line`, `[plate.leg_bolts]` `member` mapped there). The values themselves are the ordinary fields (`[[connection]]`, `[[plate]]`, a member's `roll`): every other reader sees a hand-detailed file. No version change: a file without it reads as before; an OHL-Structure older than 2026-11-18 refuses the unknown generator kind. Since 2026-11-21 (O44 L12, no format change): with `LayoutSettings::chord_turns` (off by default, off in OHL-Structure) a chord turned to what its joints say is written as its `roll` only, not in `rolled` — a later run keeps it as the file's roll (said in the run's notes). Since 2026-11-25 (O44 L24) `[generator.practice]` (`LayoutRecord::practice`, `plugin_practice()`, `set_practice()`, `practice_of(t)`, `with_practice(t, s)`): the code plugin's detailing practice the last run took, as the plugin answered it (the table of `[layout_practice]` below) with `source = "plugin:<plugin>/<method>"` — an edit's follow and the estimated eccentricities lay the structure's own `[layout_practice]` over it, value by value, as the run did, without asking the plugin; a run that takes no plugin's practice drops it. No version change for the record (the core passes it through) Since 2026-12-09 (O44 L34, question 67; no format change): the run's settings `LayoutSettings::turned_weighed` and `turned_solids` (on), `turned_move_max` (m, by default `TURNED_MOVE_MAX`, 10 mm: the most an end may be moved square onto a turned flat, an end needing more left with words saying the move and the bound) and `turned_move_by_plate` (off: also at most the plate's thickness) act only with `tilted_over_heel` (off by default when built; on by default since 2026-12-09, question 68); none is written in the record. Since 2026-12-09 (O44 L34, question 68; no format change): `LayoutSettings::turned_whole_first` (on: a turn kept for a member with an end on a turned flat at one of its joints weighed by whole joints first over its joints) acts only with `tilted_over_heel`; not written in the record. Since 2026-12-09 (O44 L34, question 69; no format change): `LayoutSettings::back_over_heel` (off by default: an end a few degrees off whose leg's back faces away from the flange's outer face, leaving over the heel, read on the inner face's side onto the turned flat; `ohl-structure-layout run --back-over-heel`) acts only with `tilted_over_heel`; not written in the record. Since 2026-12-09 (O44 L34, question 70; no format change): `LayoutSettings::turned_plate_distances` (on: a turned flat's outline round each bolt with the larger of the end's own edge and end distances and the plate's — the code's rules at the plate's thickness, of no member's class, the weakest steel at the joint —, round the bolt where the joint details draw it, grown by `WRITTEN_ROUND`, 0.2 mm; `ohl-structure-layout run --no-turned-plate-distances` as before) acts only with `tilted_over_heel`; not written in the record; the run's edge rule (`EdgeRule`) asked with a negative thickness (`PLATE_RULE`) answers the plate's own minimums. Since 2026-12-10 (O44 L34, question 73; no format change): `LayoutSettings::hold_plate_distances` (a plate's own holding bolts — `[plate.leg_bolts]`, `[plate.also_bolts]` — kept from its outline the larger of the member's and the plate's edge and end distances every way, grown by `WRITTEN_ROUND`; `layout_run::round_holds`): where the drawn outline comes nearer such a bolt, the run writes the plate's `outline` (an automatic field, `made` … `outline`) round a circle of that radius at each of them, the whole outline grown by `WRITTEN_ROUND`; a plate drawn round them far enough, or one another plate is welded or bent onto, keeps its outline as before; off by default (`ohl-structure-layout run --hold-plate-distances`); not written in the record. Since 2026-12-10 (question 74 (b); no format change): a run's share of joints whole (`left_reasons::WholeShare`) says what is at the joints it counts apart (`NothingKinds`: nodes inside one part, crossings with no bolt in the file, ends onto nothing, the rest); nothing written. |
| `[layout_practice]` | one optional table (structure file version 27, `ohl_structures::LAYOUT_PRACTICE_VERSION`, written at 27 only when present; `StructureType::layout_practice`, passed through by the core) | m, degrees in `_deg` keys | the structure's own **detailing practice** for the automatic joint layout (2026-11-25, O44 L24; the design questions of 2026-11-24 built as recommended; `ohl_structure_link::practice::{DetailingPractice, ClassPractice, Fabrication, FacePattern, PluginAnswer, RecordedPractice, PracticeSource, in_force, merged, with_practice, with_given, plugin_practice}`): laid over the code plugin's answer (its `layout-practice` export) value by value (a sub-table key by key, a list as one value), over the default — the layout as before L24, every value the constant the code had (an empty table lays out as today). Keys, each optional: `format = "ohl-layout-practice"`, `version = 1`, `name`, `fabrication` (the five forms `direct`, `plate`, `bend`, `bends`, `welded`, each once, in the shop's order, each a word — allowed — or `{ form = "…", allowed = false }`; `direct` and `plate` always allowed; the order decides only ties, today a plate bent by a few degrees against one welded in the member's own plane, `LayoutSettings::weld_before_bend`; `bends` not built), `[layout_practice.faces]` (`pattern` = `diagonal-inner` / `later-class-first`, `both_sides_of_flange`, `both_faces_of_plate`), `[layout_practice.limits]` (`gap`, `pull_back`, `shift` — the Lay out joints window's starting values —, `flatness_deg`, `small_bend_deg`, `own_plane_offset`; since 2026-12-02 (O44 L34, decision 25; **structure file version 35**, `ohl_structures::LAYOUT_PRACTICE_STACK_VERSION`, the practice's own `version = 4`, `practice::VERSION_4` — written only where it is on) `faces.stack_light_ends` (two light one-bolt ends on the same face may be stacked on one bolt, `DetailingPractice::stack_light_ends`, default off, the one option a practice turns on: `LayoutSettings::stack_light`); since 2026-11-29 (O44 L34, decision 19; **structure file version 34**, `ohl_structures::LAYOUT_PRACTICE_PULL_LINE_VERSION`, the practice's own `version = 3`, `practice::VERSION_3` — written only where the value is not the program's default, a practice without it at 1 or 2 as before, all three read) `pull_in_line_deg`: the most a light end's **own line** may run out of the face of the flange it bolts onto and the end still be bolted flat, pulled in by its bolts — default the flatness, 2° (`PULL_FLAT_LINE`), 0° to 5° (`practice::PULL_IN_LINE_RANGE`; 5°: no limit of the line's own); above it the end goes onto a plate bent by as much or is left, said (`DetailingPractice::pull_in_line_deg`, `LayoutSettings::pull_flat_line`)), `[layout_practice.plates]` (`bend_radius` and `between_least` in thicknesses, `short`; since 2026-11-26 (O44 L29, structure file version 30, the practice's own `version = 2` — a practice without them is written at 1 and both are read) the plate thickness rules `least_thickness` (a length, 0 none) and `thicknesses` (a list of lengths, the shop's stock, read ascending): a plate the layout makes takes the thinnest listed at least as thick as the thickest leg on it and the least, never thinner than that leg (`practice::plate_thickness`, `LayoutSettings::plate_least`, `plate_thicknesses`, `plate_thickness()`); none listed that thick: its ends by hand, said; a plate between a built-up member's angles keeps the gap's thickness, the least holding for it; a plate made thicker said in its joint's notes and the run's, NOT ON THE SAFE SIDE with why; **defaults since 2026-11-29 (O44 L34 step 3, no format change)**: `fabrication` with `welded` not allowed — a table that allows it turns the plates welded in a member's own plane on (`LayoutSettings::own_plane_welded`, off by default) — and `least_thickness` 6 mm (`PLATE_LEAST_START`; `"0 mm"`: none), so a table listing `thicknesses` all below 6 mm without its own `least_thickness` is refused), `[layout_practice.bolts]` (`count`, `lines`), `[layout_practice.classes.<class>.bolts]` (`count`; per member class first: `leg`, `bracing`, `redundant`, `crossing`, the picked bolt's pattern, `LayoutSettings::class_bolts`); since 2026-12-09 (O49 question 11; **structure file version 38**, `ohl_structures::LAYOUT_PRACTICE_SIZING_VERSION`, the practice's own `version = 5`, `practice::VERSION_5` — each written only where given, a practice without them at 1 to 4 as before, all five read) two values for the member sizer, no effect on the layout: `[layout_practice.sizing]` `longest_piece` (a length, 1 to 30 m, `practice::LONGEST_PIECE_RANGE`; `""` none — how a file's own table takes a plugin's away; `DetailingPractice::longest_piece`) and `[layout_practice.classes.<class>]` `steel` (a material's id of the section library, for `leg`, `bracing`, `redundant` — `practice::STEEL_CLASSES`; for `crossing` refused, the sizer sizing those members as bracing; `ClassPractice::steel`, `DetailingPractice::steel_of`), both read by `outline_members::create` through `joint_fit::practice_for` where its settings give none (the command line's `--longest-piece` and `--family`, the window's family per role, win), said in the groups' and families' effect. Every value range-checked (gap 2–100 mm, pull-back 10–2000 mm, shift 0–30 mm, flatness 1°–2°, small bend from the flatness to 20°, axis offset 0–40 mm, bend radius 1–10, between 0.5–4, bolts 2–8 in 1 line; least plate thickness 0–50 mm, each listed thickness 2–100 mm, at most 30, none twice, the least within the list); an unknown key, a form missing or twice, `direct`/`plate` not allowed, another value per class refused — with what, why and what to give instead, whose table (the plugin's or the file's); a refused practice is not used (the default is), said in Lay out joints and in the run's notes (`LayoutSettings::practice_refused`). The engine reads it through `LayoutSettings` (`own_plane_welded`, `flat_off`, `bend_small_max`, `own_out_max`, `bend_radius_ratio`, `between_least`, `weld_before_bend`, `class_bolts`, and the switches it turns off; `practice`: the practice in force). An older program refuses a version 27 file. Since 2026-11-26 (O44 L29) written by OHL-Structure's **Design › Detailing practice…** (`practice::DetailingPractice::own_over`, `practice::write_own`): only the values that differ from the code plugin's practice or the default (a sub-table key by key, a list whole; a rule the plugin gives taken away by its empty value), the file raised to 27, or 30 with a thickness rule, or 34 with the line's limit of the ends bolted flat (`limits.pull_in_line_deg`), never lowered; no table when nothing differs. Lay out joints' own gap, pull-back and shift stay the run's (the record's `gap`, `pull_back`, `shift_limit`); where they go beyond the practice given, the window and the run's notes say so (`practice::DetailingPractice::beyond`, `beyond_note`) |
| `[[symmetry]]` | tables (`symmetry`, kept unread by the core): `mirror` (`x`/`y`/`xy`), `groups?` | — | mirror planes the structure application keeps joints and members in step with (`body::Symmetry`); the first one is the Body menu's Symmetry option |
| `[[section]]`, `[[material]]`, `[analysis]`, `[[load]]` | tables | — | read by `ohl_structures_fe` for the finite-element check; `[[load]]` is also the structure application's case `model` (a member's section: the cross-section library's first; `[analysis]`: `nonlinear`, `self_weight`, `drag` — the member wind's drag factor; none: `Analysis::drag_given` false, each shape's SIA 261 coefficient (2026-11-15; from the bundled plugin `sia263` since 2026-12-22; a `general` section 1, said not on the safe side) —, `stabilise` — joint stabilisation, default true —, `dead_load_factor` — on the members' self-weight, default 1 —, `tension_compression` — version 14: `"buckling"` (default) or `"none"`, what the tension-only members carry in compression, `Analysis::tension_compression`) |
| `[[equipment]]` | `Equipment` (`ohl_structures::equipment`; **version 44**, 2026-12-27, `EQUIPMENT_VERSION`; `StructureType::equipment`): `label?`, `joint?`, `at?` (`[x, y, z]`, local axes), `weight?`, `drag?`, `wind_area_across?`, `wind_area_along?`, `size?` (`[right, ahead, up]`), `length?`, `outline?`, `plan_area?`, `height_factor?` (> 0: the wind's pressure at its height over the case's; none: 1, said by `lacking` where `StructureType::too_high_for_a_mean`, higher than `MEAN_REACHED` = 1/e of the structure) | m, N, m² | equipment fixed to the structure, acting in every load case. `joint` or `at` needed; a joint not in the type is read and said by every result (`ohl_loads::equipment::on_joints`), and a missing value by `ohl_loads::equipment::lacking`. The loads in one place, `ohl_loads::equipment` (`OnEquipment` of a case, `OnPiece` on one piece, `on_joints`, `on_pole`, `ways`). Written by `ohl_structure_edit::equipment` (raises the file to 44), copied by `clip::copy_equipment` (`what = "equipment"`), drawn from `Geometry::equipment`, removed with its joint (`Removal::equipment`). A type's text has the field, so a stored reference state of the structures is out of date once and is solved again |
| `[[load_case]]` | tables (`load_cases`, kept unread by the core) | N, Pa | the structure's load-case recipes, read by the structure application (`ohl-structure-loads`; below) |
| `capacity` | `spans[]` (by line angle: `wind_span`, `weight_span`, `min_weight_span`; between two angles interpolated linearly in sin(θ/2), `Capacity::spans_at` — linearly in θ until 2026-10), `attachment[]` (`point`, `vertical`, `uplift`, `transverse`, `longitudinal`, `interaction`) | m, N | what it can carry (structure axes) |
| `wind` | `band[]`: `from`, `to`, `area`, `drag` | m, m² | wind on the structure itself; heights above the ground of the structure as written, raised by a placed structure's extension `dz` |
| `model` | path? | — | separate `.ohlfe` model, relative to this file |
| `pole` | `PoleRef`: a string (`File`: a `.ohlp` id, or a file name ending in `.ohlp`, in the same folder) **or** a `[pole]` table (`Inline(InlinePole)`, version 3) | m, Pa, kg/m³ | the pole: `shape` (`round`/`polygon`), `sides?`, `embedment?`, `[[pole.outline]]` (`z`, `diameter` **or** `circumference`; rising z; a polygon across flats), level 3 `material` (`wood`/`steel`/`concrete`/`other`), `section?` (cross-section library), `wall?` (`PoleWall`: a length, or `"solid"` — no hollow; another word refused naming `wall`; absent: not given, level 3 lacks it; a `.ohlp`'s `wall` reads the same, absent there still solid in the check; typed wins over a section's `t`), `fibre_stress?`, `yield?` and `bend_radius?` (2026-11-03: a hollow steel shaft with its yield and no capacity given checked by its `code`; a section's material gives the yield), `code?` (2026-11-03, also in a `.ohlp`: `asce48-19` default or `sia263-2013`, `ohl_structures_fe::pole::PoleCode`), `strength_class?` and `moisture_class?` (2026-11-03, also in a `.ohlp`: a solid wood pole with its class and no capacity given checked by SIA 265, `pole::WOOD_METHOD`; the classes there are, the plugin says: C16/C24/C30/D30, moisture 1–3, absent 3; since 2026-12-22 one it does not know is refused by the check, not when the file is read) — `Pole::code_method` names the method, a bundled plugin's (`pole-check`; aliases `ohl_member_check::pole::METHODS`: `asce48-19` → `asce10`, `sia263-2013` and `sia265-2012` → `sia263`; no file changed), `moment_capacity?`, `[[pole.capacity]]` (`height`, `moment`), `elasticity?`, `density?`, `drag?` (none given: a round pole SIA 261:2014 Tab. 72's 1.2, `wind_law::TAB72_ROUND`, a polygon of n sides the member wind's `wind_law::TAB71_BOX` (2.1) on its width across the corners, 2.1 / cos(π/n) on the diameter across flats, `pole::polygon_drag` (2026-12-08; 2026-12-07 1, said not on the safe side) — `Pole::drag` a `PoleDrag` of the value given and taken, written out as the factor taken so that a reference state's fingerprint changes only where the factor does; `Pole::drag_factor`, 2026-12-07; before, 1) — the `.ohlp` fields; read into one `ohl_structures_fe::Pole` by `pole::structure_pole` (`Pole::from_inline` for a table; `Pole::profile`, `Pole::sides`) |

The member sizer and Create the members from the outline, 2026-12-06
(O49 questions 9 and 4, `ohl_structure_link`, nothing stored, no file
format change): `sizing::Settings::take_back` (`sizing::TakeBack`:
`Bisection`, the default — a group whose lighter choice makes the
structure not solve goes half-way back to the section that solved each
time, `sizing::half_way`, and a later round may go down to the section
just above the one that failed, `sizing::next_up`; `Halving` — half-way,
never lighter than the section taken back to; `Whole` — all the way at
once, the rule before; the steps said, `steps_words`; the half-way tries
bounded by `sizing::HALF_WAY_TRIES`; `ohl-structure-size --take-back`);
`outline_members::Settings::longest_piece` (`Option<f64>`, m; none, the
default: as before) — a proposed leg run longer than it is spliced at a
joint from its lowest end up (`proposed_groups_with`, its answer
`Splices { longest, runs, pieces, too_long }`; `ohl-structure-size
--create --longest-piece`). Since 2026-12-09 (O49 question 11) both the
longest piece and a steel per member class may also come from the
detailing practice (`[layout_practice.sizing]`, `[layout_practice.classes]`,
practice version 5, structure file version 38: the `[layout_practice]`
row above); the settings win.

Joint details, 2026-11-04 (OHL-Structure, `ohl_structure_link`, nothing
stored): `Arrival::flat` (`welds::Flat { off, turn }`) — how far the leg
bolted lies off the face it bolts onto (a plate's seat normal, or the
flange of the member it bolts onto whose face runs most nearly along it)
and the turn of the member's roll that lays it flat (`welds::flat_roll`:
the smallest, within ±90°); more than `FLAT_OFF` (2° since the decision of 2026-11-19, 5° before; `HORIZONTAL_OFF` 5° kept for which members lie horizontal) is said in the
arrival's notes ("bolted face 90° off … — turn it"). `Arrival::gauge_lines`
without a connection's `gauge_lines` or bolt points: from the member's
design `bolts.holes` (one leg bolted: a line per hole; `connected_leg`
both: ceil(holes / 2) per leg; clamped 1–3; `Source::WorkedOut`, said in
the notes; none: 1, assumed) — the ASCE 10-97 block shear takes the holes
as the lines (one leg bolted only) as before. `welds::welded_plan(joint) ->
(Vec<PlannedPlate { members, normal }>, notes)`: the plates a welded
plate needs, one per plane of the members arriving with the joint's leg
(`welds::joint_legs`: class leg, else within 30° of vertical; within 10°;
modelling members, members held otherwise than bolted and splices left
out). `welds::check_legs(joint)` (2026-12-04, no format change): the
joint's legs as the checks take them — `joint_legs` without the members
of class bracing, redundant or crossing; the bolt groups' riders and
holders and the plate buckling row's free length ask it, so the groups
the code plugins read are gathered by it. OHL-Structure's close-up (`close_up::CloseUpCache` in
`JointPanel::close_up`): the pieces cut once per (file revision,
libraries stamp, joint, theme), finely within `NEAR` (20 mm) of a bolt and
growing by `GROWTH` (0.5) of the distance beyond, at most `MAX_PIECES`
(40 000); sorted again and the mesh rebuilt only when the turn, tilt, zoom
or pane changes.

Member solids, 2026-11-05 (OHL-Structure, `ohl_structure_link::member_solids`,
nothing stored; built, in active development, not approved yet): one
builder for the Detail view's close-up and the 3D view —
`section_at(arrival, profile, along)` (the profile's outline turned by
its axes, moved by `Arrival::offset`, `along` m from the joint),
`steel_start` (the cut), `prism_faces(near, far, outline, ey, ez) ->
Vec<SolidFace { triangles, normal }>` (sides and the two ends, normals
out), `ear_clip`; `member_solids(&JointDetails) -> Vec<MemberSolid {
member, section, shaped, joints, work, cut, ends, faces }>` runs each
member's section from the cut at its first joint to the cut at its
second, each end's corners exactly the close-up's (two ends seated
differently: the section moves linearly between them). `Profile::shaped`
(false: a section of values only, a square of its area). The 3D view
(`solids::Solids` in `StructureApp::solids`) keeps them per (file
revision, libraries stamp): up to `AT_ONCE` (400) members at once, more
on a thread of their own; a solid whose work points no longer match its
member's (within 1 mm) is drawn as a stick.

Lap joints, covers, continuous members, 2026-11-05 (OHL-Structure,
`ohl_structure_link`, nothing stored; stages 2 and 4 of the proposal in
joint-details.md; built, in active development, not approved yet):
`Arrival::sits: Valued<Face>` (given, else worked out from the seat;
none onto a plate or splice; since 2026-11-22, the layout's L16, the face
a member it bolts onto would seat it on `joints::seat_face`, what the
layout plans on), `Arrival::joint_leg: Option<member>` (2026-11-22, L16:
the joint's leg as worked out for it whatever its `onto` — what a file
without its `onto` gives it), `Arrival::continuous: Option<member>`
(`StructureType::continuous_with`; no cut, shift, bolts or layout there),
`Arrival::misfit` (drawn red, said in `notes`), `Arrival::planes:
(Valued<u32>, Option<why>)` (the bolts' `shear_planes` given, else
`EndDesign::planes` worked out, else the member's), `Angle::r` (root
radius). `NESTED_ANGLE_DEG` (5°). `JointDetail::splices: Vec<SpliceDetail
{ id, members, bolted, covers: Vec<CoverDetail { face, leg, thickness,
material, outline, outline_given, through, edges, notes }>, notes }>`
(`CoverDetail::words`); `bolted_cover_leg(arrival)`. `part_chains(&JointDetails)
-> Vec<PartChain { members, joints, length, steel }>` (two members or
more joined by continuous ends; `steel` less the free ends' cuts).
`MemberSolid::{runs_on, misfit}` (no end face where it runs on),
`prism_faces_capped`, `plate_solids(&JointDetails) -> Vec<PlateSolid {
id, joint, cover, thickness, ends, faces, misfit }>` (gusset plates and
covers, drawn in the 3D view); `bolt_solids(&JointDetails) ->
Vec<BoltSolid { joint, member, at, assumed, diameter, faces }>`
(2026-11-05: every bolt of both legs, the 3D view's own GPU scene built
once per solids generation, drawn near once a bolt is 3 pixels wide). `steel_start` may be below 0 (at most half
the length): a member nested in runs on past the work point. The grip
onto a splice: [leg + inner covers on that leg, outer covers]. App:
`joint_tools::Act::{Continuous, AddSplice, Cover, RemoveSplice}`,
`continuous_pairs(t)`, `JointTools::continuous` (the Continuous members
window).

**Detail level** (`StructureType::detail`, never stored — an older
`detail` key is read and ignored): 3 *full design* when `model` is given
or `StructureType::missing_for_design` finds nothing: there are members,
every member has a section and a joint has a `support` (every extension
piece too: its members with sections and a joint with a `support`;
`StructureType::members_designed`). A joint with only a `spring` does not
count, so a structure standing only on springs stays at level 2. 2 *outline* when
there are members or body polylines that are not all in one plane
(within 1 mm, `StructureType::body_is_3d`); else 1 *stick figure*. The
pole gives its own level (`StructureType::pole_detail`): a named `.ohlp`
or a `[pole]` with material, strength and its wall (a thickness, `wall =
"solid"`, or a section) 3, a `[pole]`
outline with diameters at two heights 2 (`InlinePole::is_3d`,
`InlinePole::missing_for_design`); the structure's level is the higher.
Checks that depend on the structure's shape must say what they do at
each level ([Structure detail levels](structure-detail.md)). The
finite-element model of the structure's own members is built when its
members are designed (`members_designed`), not when a pole makes the
level 3; the pole check runs on a level 3 pole. The meaning of the
levels decided for the structure application (capacities derived only at
level 3) is in [Building structures](structure-building.md).

**Drawn bodies** (display only, never stored; `ohl_structures_fe::drawn`):
`Bodies::load(types, sections)` makes, per type at level 2 or 3 and per
extension, a `DrawnBody` — its members as lines in the structure's axes
as placed (`StructureType::stick_parts`: `StructureType::stick` with each
line's member id, the lines `Line::resolve` writes into a structure's
`members`; a type naming a separate `model` takes that model's members,
raised by `StructureType::lift`) and, for a member whose section has a
library profile (`ohl_structures_fe::Section::profile`), a solid: the
profile's outline (`drawn::outline`, fillets left out, round shapes 16
sides, tubes closed) about its centroid, swept along the member in the
finite-element element axes (`reference`, `roll`). `DrawnBody::placed_lines`
/ `placed_triangles` move it to a structure (`to_global` at the position
raised by `height_adjust`, turned by `orientation_deg`). A level 1 type
has none. The desktop app keeps one `Bodies` per model (`Model::bodies`,
made with the libraries) for the 3D view, picking and the drawings; `ohl
drawing` makes its own. In the drawings a structure's members are
`ohl_drawing::Mark::members` (station, offset, z) and `members_xy`,
filled by `RouteDrawing::set_members` and drawn on the layer
`OHL_MEMBERS` (`ohl_drawing::model::Layer::Members`) instead of the
symbol.

A pole at level 2 or 3 adds `DrawnBody::pole` (a `DrawnPole`; a body
with a pole and no members has `members` empty, `has_members()` false):
`drawn::PoleOutline::of` reads the outline — a `[pole]`'s `rings()`
(local z, diameter; `polygon_sides`; the wall typed, or a hollow
`section`'s, else solid) or a `.ohlp` file's taper or `profile` from the
feet up (`ohl_structures_fe::pole::structure_pole`) — and
`DrawnPole::new` raises it by `StructureType::lift` per extension (cut at
the ground line, the lowest diameter held down to it): `rings` (z,
outer diameter) from z = 0, `sides`, `wall`, and the `solid` triangles
(`placed_triangles` includes them). `DrawnBody::placed_pole_rings`
gives the outer outline at each height, closed, as placed. In the
drawings they are `Mark::pole` (station, offset, z) and `pole_xy`,
filled by `RouteDrawing::set_poles`, on `OHL_MEMBERS`; `Mark::has_body`
replaces the symbol for either.

In the desktop app a `scene::Prim` with `near` set (the solids of
members and poles) is built per chunk apart from the levels
(`ChunkIndex::near_keys` / `build_near`) and drawn within
`LodSettings::solids` (its own rule, `LodSettings::solids_rule`; default
`lod::DEFAULT_SOLIDS_DISTANCE`, 400 m), saved per user under the storage
key `lod-solids` (a number of metres; settings saved before it read the
default). The table's rows are saved under `lod` (JSON, a `LodRow` per
layer key: `render_distance`, `from`, `detail`); a row equal to a former
default of its layer (`LodRow::former_default`; the Drawings row before
2026-10-22) reads as the current default. `selection::pole_at` picks a structure by its pole's outline
on the screen.

**Drawing options** (`ohl_drawing::Options`; the app stores them in `DrawingSettings`, below):
`elevations: Elevations { place: ElevationPlace (Off | Above | Below),
offset_mm, rotation_deg }`, default off, 10 mm, 90°: each structure's
elevation on the plan on the layer `OHL_ELEVATIONS`
(`model::Layer::Elevations`); `ohl_drawing::warnings` (and the export's
warnings, per sheet) report elevations that overlap each other or reach
into the profile. `ohl drawing --elevations --elevation-offset
--elevation-rotation`; the app's Profile sheets window
(`DrawingsWindow::elevations`, stored with the drawing settings); `ohl_drawing::elevations` gives them in the route's (station, offset) for the sheet preview, of the structures `RouteDrawing::shown` keeps.
Since 2026-10-20 `Elevations` also has `scale: Option<f64>` (their own
scale denominator), `labels: ElevationLabels { number, type_name,
height, string_length }` and `text_size` (mm); `ElevationDrawing` has
`labels: Vec<([station, offset], text, centred)>` and `role` (another
version's). The plan panel grows to hold them (no more warning about
reaching into the profile; one leaving the plan panel is warned).

**Sheet templates** (2026-10-20; `ohl_drawing::template::SheetTemplate`,
file `.ohlsheet`, format `ohl-sheet-template` version 1, TOML read with
`ohl_core::files::check_header`, unknown keys refused): `page`
(`PageSpec { format, orientation, width, height, margin }`), `frame`,
`text`, `layout` (`order`, `gap`, `plan_height: Size`, `beyond_match:
Beyond`, since 2026-12-13 `plan_view: PlanView` (`"straightened"`, the
default, or `"true"`; O26 part 6), `axis_room`, `station_labels`), `layers: BTreeMap<layer name,
PenSpec { width, colour, dash }>`, `bands: Vec<BandSpec { kind: BandKind,
height, label, every, field, decimals }>`, `north_arrow`, `scale_bar`,
`legend`, `key_map`, `corridor`, `elevations: ElevationSpec`,
`line_styles: LineStyles { by_kind, low_voltage_up_to_kv, kind_field,
construction_field, cable_dash, kinds }`, `roles: BTreeMap<role,
RoleSpec>`, `conductor_clearance`, `title_block: TitleBlockSpec {
corner, width, columns: Vec<Column (Fixed | Rest | Logos)>, rows, line,
grid, cells: Vec<CellSpec { at, span, text, size, bold, align, image }>
}`, `revisions`, `notes`, `fields: Vec<FieldSpec { key, label, default,
required, per_sheet }>`, `images: Vec<ImageSpec { name, file | data,
media_type }>`; read: `resolved` (images as data URIs) and `source` (the
text; `embedded()` the text with every image as `data`). Lengths are
`Mm` ("10 mm", "1 cm") and `Metres` ("100 m", "1 km"). Placeholders:
`template::COMPUTED_FIELDS`, `MORE_FIELDS`, `REVISION_FIELDS`; a name
neither computed nor declared refuses the template. The built-in one is
`template::BUILTIN` (= `libraries/sheet-templates/default.ohlsheet`,
checked by a test). Every key: the user guide's [Sheet
templates](../user-guide/sheet-templates.md) and
`examples/sheet-templates/example-a1.ohlsheet`. Since 2026-10-22 `[page] format` takes any standard paper size or `"optimised"` with `sizes` (names) and `mixed` (bool) (`SheetTemplate::optimise`); still version 1 (older files read the same). Since 2026-10-22 `[elevations]` takes `stick` (bool) and the labels `dimensions`, `arm_heights`, and `[legend.labels]` the words `elevation_dimension`, `elevation_arm`, `elevation_string`. Since 2026-10-23 `[cases]` (`conductors`, `earth_wires`, `stringing`: a case's name or a temperature, `CasesSpec::pick`), the band kind `stringing` (`RouteDrawing::stringing`, `Stringing { from, to, from_structure, to_structure, tensions: [(system or none, lowest N, highest N)], phases: [(system or none, phase label, lowest N, highest N)] (since 2026-10-24), case }`, set by `RouteDrawing::set_stringing`; the end structures since 2026-10-23) and the words `stringing`, `earth_wires`. Since 2026-10-23 also `[stringing_table]` (`StringingTableSpec`: `place` `"bottom"` / `"above_title_block"` / `"off"`, `rows`, `row_height`, `size`, `columns` with the fields `st.from`, `st.to`, `st.circuit`, `st.phase` (since 2026-10-24), `st.tension`, `st.case`), drawn on the layer `OHL_STRINGING`. Since 2026-10-24 the band kind `sag` and `[sag_labels]` (`SagLabelsSpec`: `show`, `circuits`, `label` with `{sag}`, `{circuit}`, `size`, `gap`); `RouteDrawing::sags: Vec<SpanSag { from, to, sags: [(system or none, sag m, lowest mid-span point (station, z))] }>`, set by `RouteDrawing::set_sags` from the shapes drawn. Since 2026-10-25 `[[note]] from` (`NoteSpec::from`, `NoteFrom`: `"frame"` (default) or `"drawing"`: `at`'s y down from the drawing's lowest row, `layout::Paper::drawing_bottom`)). Since 2026-10-28 `[roles.<role>] removed` (`RoleSpec::removed`, a role's name: what the project does not keep of a version in this role is moved to a version of the same name in that role by `RouteDrawing::split_removed(options, own cases)`, the app's and the CLI's sheets call it after adding the versions; kept within `ohl_drawing::SAME_WITHIN` = 1 m) and the word `ground_cut` (`{height}`); still version 1. Since 2026-11-10 `[layout] order = ["profile", "plan", "bands"]` puts the plan between the profile and the band rows (`LayoutSpec::plan_between`; the bands then start at `Frame::bands_top`, under the plan) and the elevations asked `"above"` in a strip of their own above the profile (`Frame::elev_axis`, `layout::elevation_room`); the other two orders as before; still version 1. Since 2026-12-13
`[structure_materials]` (`StructureMaterialsSpec`: `show`, `form`
`"short"`/`"full"` (`materials::Form`), `size`; roadmap O26 item 4): a
material list per structure over its name in the profile, from
`Options::materials` (`materials::Materials` = structure id →
`StructureMaterials { structure_type, extension, assemblies: [Assembly
{ name, count, wires }], problems }`, made by
`ohl_reports::sheet_tables::materials` from `ohl_bom::structure_parts`,
whose `StructureParts` gains `holding` (assembly name → wire point
labels) and `missing` (sets without their wire point)), drawn on the
layer `OHL_MATERIALS`; the profile's label room grows by the longest
list (`layout::label_room`); still version 1 (older files read the
same: off).

Since 2026-11-10 (decided: where the profile's two side lines run; still
version 1, every key optional, a template without them reads and draws
as before) `[corridor]` takes `profile_lines` (`"corridor"` default,
`"distance"`, `"lowest_arm"`; `CorridorSpec::profile_line_choice`
checks it, an unknown word or `distance` without a positive
`profile_distance` refuses the template), `profile_distance: Metres` and
`profile_circuits: Vec<String>` (circuit names); `[legend.labels]` the
words `profile_distance` (`{side}`, `{distance}`) and
`profile_lowest_arm` (`{side}`). `ohl_drawing::side_lines`:
`ProfileLines { Corridor, Distance(m), LowestArm }` (`parse`, `key`),
`SideLine { right, plan: runs of (station, offset), ground: Profile }`,
`circuits(line) -> [(name, counted by default)]`, `still_case(wind
flags, drawn)`, `LEVEL_TOLERANCE` 0.5 m. `Options` gained
`profile_lines: Option<ProfileLines>` and `profile_circuits:
Option<Vec<String>>` (the export's over the template's:
`Options::profile_line_mode`, `Options::profile_circuits`).
`RouteDrawing` gained `profile_lines: Vec<SideLine>` (near side first;
empty in the `Corridor` mode, where `corridor_ground` is filled as
before; `Distance`: made by `build`, `corridor_ground` then empty;
`LowestArm`: `RouteDrawing::set_lowest_arm_lines(line, route, still
shapes or none, terrain, options)`, called by the app's and the CLI's
sheets after `build`) and `profile_line_notes: Vec<String>` (added to
the first sheet's warnings). Drawn on `OHL_GROUND_SIDE` in the profile
and in the plan in the corridor's `near` / `far` pens. `ohl drawing`
gained `--profile-lines`, `--profile-distance`, `--profile-circuits`;
the app's `SheetChoice` `profile_lines`, `profile_distance`,
`profile_circuits`, and `drawings::Input` `still:
Option<Vec<SectionShape>>` (the still-air case's sections, copied only
in the `LowestArm` mode).

`ohl_drawing::Options` gained `template: Arc<SheetTemplate>`, `fields:
SheetFields { values, per_sheet: key → sheet → value, revisions:
Vec<Revision { index, date, text, by, checked }>, pages }` (since
2026-12-13 `pages: SetPagesChoice { title_page: Option<bool>, notes:
String, appendix: Vec<String> }`: the project's title page, notes and
appendix table keys (`bill`, `bom`, `parts` (2026-12-13), `heights`, `report:NAME`), `[pages]`
in a fields file and in the app's `sheet.fields`, written only when set;
the template's house style is `SheetTemplate::set_pages: SetPagesSpec {
title_page, title, title_size, notes, size }` (`[set_pages]`, serde
default); `ohl_drawing::pages` draws them; old files read as before: no
extra pages; roadmap O26 part 4), `info: SheetInfo {
project, line, crs, date, cases, height_datum }`, `role: Option<String>`
(the line's), `corridor: Option<f64>` (half width, m),
`conductor_clearance: Vec<ConductorClearance { circuit, voltage_kv,
distance, rule, cases }>` (`curves::conductor_clearances(line, rules)`:
per circuit the largest of the ground rules' vertical distances at its
voltage, the rule's weather cases), `bands: bool`; `Options::with_template`
takes the template's elevations and corridor where the options leave
theirs at the defaults. `export::write_route` refuses sheets while a
required field is empty (`SheetTemplate::missing_fields`).

`RouteDrawing` gained `versions: Vec<VersionDrawing { name, role, label,
structures: Vec<Mark>, wires: Vec<Trace> }>` (`RouteDrawing::add_version`:
another line's structures and wires within the line width, projected on
this route's centreline, per weather case) and `clearances: Vec<(station,
m)>` (the band row `ground_clearance`; none: empty). `Trace` gained
`case`, `circuit`, `phase`, `voltage_kv` (its system's; none: earthed)
and `fields` (its section's plugin columns; the template may read the
kind and the construction there); `Mark` gained `type_name` and
`strings: Vec<StringMark { label, top, bottom, length, suspension }>`.
`style::wire_pen` gives a wire's pen and legend words from kind, role and
case; `curves::curves` the lines below the lowest conductor
([theory](../theory/drawings.md)).

Sheet layers added (DXF names): `OHL_TITLE_FIELDS`, `OHL_TITLE_IMAGE`
(SVG logos as outlines), `OHL_REVISIONS`, `OHL_BANDS`, `OHL_LEGEND`,
`OHL_KEY_MAP`, `OHL_CORRIDOR`, `OHL_VERSIONS`,
`OHL_CONDUCTOR_CLEARANCE`. DXF texts use R12's own codes (`%%nnn`,
`%%d`, `%%p`, `%%c`, `%%%`) instead of `\U+XXXX`; `dxf::write_counted`
also says how many raster images were left out.

The drawing model (`ohl_drawing::model::Item`) gained `Fill(Fill {
layer, points, color })` on 2026-12-13 (O26 part 5): an area filled
without an outline, the tables' white ground (`inset::GROUND`, under
every table on a sheet and in the appendix pages). SVG writes it as a
`<path … fill stroke="none">`, PDF as a filled path (cut to its clip
region), PNG from the SVG; DXF R12 leaves it out (`dxf::Dxf
{ fills_left_out }`, a `999` comment, the export's warning). No file
format changes.

The true plan (2026-12-13, O26 part 6): `ohl_drawing::template::PlanView
{ Straightened (default), True }` (`[layout] plan_view`),
`Options::plan_view: Option<PlanView>` (none: the template's;
`Options::plan_view()`), the CLI's `ohl drawing --plan-view`. A sheet's
turn: `ohl_drawing::true_plan::{Turn { origin, along, centre, k },
PlanTurn { turn, centre: Arc<Vec<Point>> }}`, kept on the sheet's
`annotation::SheetPlace::turn` (none: straightened), so a plan
annotation's station and offset map to paper through it and back
(`SheetPlace::point` projects the ground point on the axis). For the
turn the drawing data keeps project coordinates beside stations and
offsets: `Mark::sticks_xy` (the stick drawing in (x, y)), and the plan
backgrounds `background::PlanDrawing::{lines_xy, points_xy}`,
`PlanText::xy` (each the same piece as its straightened copy). Nothing
of it is written to a file: the project keeps only the choice.

DXF versions (2026-12-13, O26 part 5): `ohl_drawing::dxf::DxfVersion
{ R12 (default), R2010 }` (written `"R12"`, `"R2010"`); `dxf::write_dxf(d,
version, stem) -> Dxf { text, images: [(file name, bytes)],
logos_left_out, photos_left_out, fills_left_out }` (`write`/
`write_counted` stay R12). The sheet template's `[dxf]` table
(`SheetTemplate::dxf: DxfSpec { version }`, `deny_unknown_fields`; absent:
R12, so older templates read the same); `export::Export::dxf:
Option<DxfVersion>` (none: the template's, `Export::dxf_version(&t)`),
the CLI's `ohl drawing --dxf-version`. R2010 (`AC1024`) is written by the
crate itself: HEADER (`$HANDSEED` last), CLASSES (IMAGE, IMAGEDEF,
IMAGEDEF_REACTOR, RASTERVARIABLES, ACDBDICTIONARYWDFLT,
ACDBPLACEHOLDER, LAYOUT), the nine tables with handles and owners,
`*Model_Space`/`*Paper_Space`, entities LINE, LWPOLYLINE, TEXT, CIRCLE,
HATCH (SOLID), IMAGE (with clip boundary) — each with true colour (420)
beside the indexed one (62; black and dark greys stay 7) and a standard
line weight (370) — and OBJECTS (named-object dictionary, ACAD_GROUP,
ACAD_LAYOUT, ACAD_PLOTSTYLENAME, ACAD_IMAGE_DICT, IMAGEDEF and their
reactors, RASTERVARIABLES, the two layouts). Each PNG/JPEG logo or
orthophoto is a file `STEM-image-N.png|jpg` beside the DXF, referred to
by its name (relative); `Written::files` lists them.

Project templates: `library` objects of kind `sheet-templates` (name
`NAME.ohlsheet`, text with the images embedded), per project line; the
app's choice key: `default`, `project:NAME`, `library:NAME`,
`plugin:PLUGIN/NAME`, `file:PATH`.

Template keys added the same day (still version 1; every one optional,
the defaults keep the look): `[layout] plan_title`, `profile_title`;
`[[band]] format` (structures rows: `template::STRUCTURE_BAND_FIELDS`
`name`, `type`, `type_id`, `extension`, `station`, `height`);
`[legend] labels: BTreeMap<entry kind, text>` (`template::LEGEND_LABELS`:
kind, English default, its placeholders; `LegendSpec::label`);
`[corridor] near_side` (`right` default, `left`), `near`, `far`
(`PenSpec`, over `pen`; `CorridorSpec::edge_pen`), `profile: bool`;
`[centreline] { pen, ground }` (`CentrelineSpec`); `[lidar] { profile,
plan, classes: Vec<u8>, size, cell, styles: BTreeMap<"2" | "3-5" |
"3,4", LidarStyle { colour, size, label }> }` (`LidarSpec`,
`template::class_codes`); `[conductor_clearance] label_at` (`auto`,
`middle`, `start`, `end`), since 2026-10-24 `envelope: bool` and
`envelope_label` (one line for the whole line, `curves::envelope`); `[if_empty]: BTreeMap<field | "*", text>`
(`SheetTemplate::if_empty`; `template::MAY_BE_EMPTY` the fields left
empty unless named). The title block, revisions and legend now lie
inside the frame's padding (`Paper::new`), texts made smaller to fit
their cells (`furniture::fit_text`, `fit_line`). `Options` gained
`lidar_classes: Option<Vec<u8>>` (the export's choice over the
template's) and `class_names: BTreeMap<u8, (name, Option<rgb>)>` (the
class scheme's); `RouteDrawing` gained `corridor_ground: Vec<(offset,
Profile)>` (near edge first, built when a corridor and the ground are
given) and `lidar: Vec<([station, offset, z], class)>`
(`RouteDrawing::set_lidar`, by station); `Mark` gained `type_id` and
`extension`; `curves::Curve` gained `parts: CurveParts` (the legend in
the template's words: `Curve::legend_with`); `style::Sample::Dots`;
`height_datum_of(crs)`. New layer `OHL_LIDAR`. The app's
`SheetChoice` gained `lidar_classes: Option<String>`; `ohl drawing`
`--sheet-lidar-classes`.

**The key map's backgrounds** (2026-10-23, display only): `[key_map]`
(`template::KeyMapSpec`) gained `box: PenSpec` (field `sheet_box`),
`drawings: bool`, `orthophoto: bool`, `veil: f64` (0–1, default 0.4);
`Options` gained `key_map_drawings`, `key_map_photo: Option<bool>`
(`Options::key_map_drawings_on`, `key_map_photo_on`);
`RouteDrawing::key_background: Arc<Vec<background::KeyMapDrawing { name,
lines: [(xy points, colour)] }>>`, filled by
`RouteDrawing::add_key_map_drawing` (the square 1.6 times the route's box,
points thinned to 1/3000 of it); `SheetChoice` (the drawing settings)
gained `key_map_drawings`, `key_map_photo: Option<bool>`. The plan's
backgrounds are cut at the corridor's edges when a corridor is drawn.

**The plan's backgrounds** (2026-10-23; display only, still template
version 1, every key optional and off by default):
`[plan_background]` (`template::PlanBackgroundSpec`): `drawings:
Choice`, `texts: bool`, `points: bool`, `own_colours: bool`, `pen:
PenSpec` (default 0.13 mm `#8c8c8c`), `orthophoto: Choice`, `veil: f64`
(0–1, default 0.6), `dpi: f64` (50–600, default 200), `quality: u8`
(10–100, default 75); `template::Choice` = `Off` (`false`) | `All`
(`true`) | `Named(Vec<String>)` (a list; drawing names, image layers).
`LEGEND_LABELS` gained `background_drawing` (`{name}`) and `orthophoto`
(`{name}`). `Options` gained `background_drawings: Option<bool>`,
`background_photo: Option<bool>` (the export's switch over the
template's choice: `Options::plan_drawings`, `plan_photos`;
`Choice::switched`), `background_dpi: Option<f64>` (the sheet preview's
60 dpi), and `Options::background_half_width` (`BACKGROUND_REACH` = 3 ×
the line width or the corridor). `RouteDrawing` gained `background:
Arc<Vec<background::PlanDrawing { name, lines: Vec<(Vec<[station,
offset]>, Color)>, points, texts: Vec<PlanText> }>>`
(`RouteDrawing::add_background_drawing(name, &ohl_background::Drawing,
half_width)`: pieces of at most `background::DENSIFY_M` = 2 m
straightened, cut at the width, layers off left out) and `photo:
Option<background::PlanPhoto { name, source: Arc<dyn PhotoSource> }>`
(`RouteDrawing::set_photo`; `PhotoSource::sample(points, metres per
pixel, out)`, implemented by `ohl_background::Mosaic`: the project's
images of chosen layers, tiles read on demand at the pyramid level of
the pixel, bilinear, 512 tiles cached). `model::Image` gained `pixels:
Option<[u32; 2]>` (a photo stretched to its box: SVG
`preserveAspectRatio="none"`, PDF the JPEG as a `/DCTDecode` image, DXF
left out with a `999` comment); new layers `OHL_BACKGROUND_DRAWINGS`,
`OHL_BACKGROUND_PHOTO` (`Layer::ALL` 29). The app's `SheetChoice` gained
`background_drawings`, `background_photo: Option<bool>` (kept in
`DrawingSettings`); `drawings::Input` the drawings and the project file
and layers of the photos (`Input::drawing_with_backgrounds`). `ohl
drawing` / `ohl line`: `--plan-drawings [NAMES]`, `--plan-orthophoto
[LAYERS]`, `--no-plan-backgrounds`, `--plan-background-dpi`,
`--backgrounds FILE.ohl`. `ohl-drawing` now depends on `ohl-background`
and `image` (JPEG).

**Editing a structure file** (`apps/structure/ohl-structure-edit`,
[crates](structure-app.md)): every edit of the structure application and
of `ohl-app`'s structure screen is a function on the file's text
(`toml_edit::DocumentMut`, comments and order kept) given the structure
as last read; `StructureFile` keeps the undo and redo of whole edits.
Body tools (same crate): `generators::generate(t, g) -> Body` (joints,
members, points put on tips; pure, ids from the inputs; numbered members
`<id>-M<n>` count only themselves, members the options add have ids of
their own, and a member cut by an option's joint becomes `<its id>-1`,
`-2`…), `generators::Frustum` (the panels' levels and widths, piecewise
straight between the widths given; `slope_changes`),
`rebuild::{apply, rebuild, rebuild_all, remove_generator, write}`
(replace only what has the generator's `made_by`; what something else
uses is kept, made by hand, and reported in `Report::kept`; a member's
pieces take what was set on it, and back),
`symmetry::{add_joint, add_member, move_to, removal, make_symmetric}`
(images matched by position within 1 mm), `groups::{groups, set_group,
set_group_section, set_group_kind}`. `StructureFile` refuses a file whose
`[[generator]]` or `[[symmetry]]` tables do not read (`body::check`).
`missing(t, level) -> Vec<Missing>` lists what the next level lacks
(`Need::Level`: no member, a member without a section — one item per
member —, no `[[section]]`, no supported joint (a `support`; a `spring`
alone does not count); a pole's outline, its
material, strength, wall (`Place::Pole`); an extension member without a
section or a piece without a supported joint (`Place::Extensions`)) and
advice (an extension without members at level 3: the FE model leaves it
out)
(`Need::Advice`: a point on no joint or member, a joint on one member or
none, members crossing within 1 mm away from their ends without a
joint); each item names its row (`Handle`) or its table (`Place`). It
reads the structure only; `detail()` stays the source of the level.
The recipes are edited by place (`load_cases`, `add_load_case`,
`add_load`, `set_load_case_field`, `set_load_field`, `remove_load`,
`remove_load_case`; `merge_load_cases` takes the cases of a `.ohlslc`
text: same name replaces, others are added; `store_given_cases` writes
the line's forces as cases of given values — a `value` and `direction`
(`x`, `y`, `-z`) per point and non-zero component, `line_case`, a
`description` starting "Stored from the line" — through it;
`take_line_load_cases` one recipe per line case taking its factored
values at every point; `set_case_tables` sets keys of a case — its
parts `line` and `structure` (`PART_KEYS`), Convert's `load`,
`self_weight`, `line_case` — from the case's TOML text,
`LoadCaseRecipe::to_toml`, its other keys and comments kept; the Load
case editor writes every change of the parts so, one undo step). The
pole (`pole`:
`add_outline_row`, `set_outline_row` — refused when the heights would
not rise —, `remove_outline_row`, `set_shape`, `set_field` — `wall` checked as a
length or `solid` —, `set_solid` / `is_solid` (`wall = "solid"`, unset
only when solid), `remove_pole`,
`bring_in` a `.ohlp`'s text as a two-height outline from the feet) and
the extensions (`extension_edits`: `add_joint` — refused outside the
piece's heights —, `add_member`, `remove_joint` with its members,
`remove_member`, `set_field`, `set_leg`, `build_piece`). `geometry_with(t,
insulators, extension)` gives the joints and members as
`StructureType::extended` makes them (`Geometry::extension`: the piece's
ids) and `Geometry::pole` the outline's wireframe.

Placed into a line, a type becomes `PlacedStrings { points, strings,
wires }` (global coordinates) that `Line::resolve` merges with the
structure's own items.

### A structure copy (clipboard text)

What Copy puts on the clipboard in OHL-Structure
(`ohl_structure_edit::clip::Clip`; not a file of a project): a small TOML
text, read by `Clip::read`, which refuses other text, a newer `version` and
a newer `structure_version` by name.

| Key | Type | Meaning |
|---|---|---|
| `format`, `version` | `"ohl-structure-clip"`, 1 | what it is |
| `what` | `"joint"`, `"end"`, `"member"`, `"plate"`, `"part"`, `"load_cases"`, `"pole"` | what was copied |
| `structure_version` | integer | the `.ohls` version its tables are written in |
| `source` | string | the id of the structure it comes from (never a path) |
| `of`, `at` | string, string? | the joint; the member (and its joint, an end); the plate; a part: how many members and joints |
| `open` | [string]? | a part: its joints that had members which were not copied, so that a paste can say which of them hang free |
| `[[used_section]]`, `[[used_material]]` | as in the `.ohlsec` | what the tables name of the section library where it was copied (`ohl_structure_link::bring_along`): written into the other structure's `Sections/copied-sections.ohlsec` where missing or not the same |
| `[[used_bolt]]` | `id`, `diameter`, `hole`?, `grade`?, `values` | the bolts it names of the bolt library; `values`: a number made of all its values, to tell two of one name apart |
| `[fields]` | table | an end's, a member's or a plate's fields, as in the `.ohls` |
| `[[node]]`, `[[member]]`, `[[connection]]`, `[[plate]]`, `[[crossing]]`, `[[section]]`, `[[generator]]`… | as in the `.ohls` | a joint: what its detail reads of the structure around it (`ohl_structure_link::clip_joint`); a part: its members, their joints and the details of the joints whole in it (`ohl_structure_link::paste_part`); read by the structure file's own reader |

### A kept detail (`.ohlkd`)

A copy kept as a file (`ohl_structure_edit::kept::Kept`, 2026-12-21): one file
per detail, `Details/<name>.ohlkd` beside the structures; the invented examples
shipped in `libraries/details` (made by the ignored test
`kept_examples_tests::write_the_examples` in `ohl-structure-link`, checked by
the test beside it). The text is the [structure copy](#a-structure-copy-clipboard-text)'s,
with four keys of its own after the copy's header, which `Kept::read` takes
off before the copy is read as any copy is (a key it does not know is refused
by name):

| Key | Type | Meaning |
|---|---|---|
| `name` | string | its name in the lists; the file's name too |
| `description` | string? | what it is, a few words |
| `tags` | [string]? | words to find it by |
| `kept` | string? | when it was kept (YYYY-MM-DD) |

### Cross-section library (`.ohlsec`)

Source: `crates/ohl-sections` (a core crate: the level 3 checks inside
the line read it through `ohl-structures-fe`), `SectionLibrary`.
Format `ohl-sections`, version 2 read (constants `SECTION_FILE_FORMAT`,
`SECTION_FILE_VERSION` = 2, `SECTION_FILE_VERSION_PLAIN` = 1 — what a
library without the keys of version 2 is written at, e.g.
`ohl_structure_edit::section_library::new_library_text` —,
`SECTION_FILE_EXTENSION`). Version 2 (2026-11-15) adds `[wind]
inclination` and `member_law` (`ohl_sections::wind::INCLINATION_VERSION`,
`StructureWind::needs_version_2`); a file is written at 2 only when it
gives one of them. Version 3 (2026-12-09, O49 question 12) adds a
material's `grade` (`ohl_sections::GRADE_VERSION`, `Material::grade`):
the steel grade it is one thickness variant of; a file giving one says 3
(an older program refuses the key). The library editor's material form
writes it (`ohl_structure_edit::section_library::MaterialDraft::grade`,
2026-12-09; a file below 3 raised to 3 when a grade is written). Full reference:
[Cross-section library](../user-guide/section-library.md).

| Field (TOML key) | Type | Unit | Meaning |
|---|---|---|---|
| `format`, `version`, `name`, `description` | optional | — | header |
| `default_material` | id? | — | material of the sections naming none |
| `[[material]]` | `id`, `name`, `description`, `elasticity`, `shear_modulus?` (default E / 2.6), `density?` (0), `yield?`, `ultimate?`, `partial_factors?` (name → number); version 3: `grade?` (text, not empty: the steel grade of which the material is one thickness variant — e.g. a grade and its material for sections over 16 mm with a lower yield strength name the same `grade`; `SectionLibrary::grade_key(material)`: the grade, else the material's id) | Pa, kg/m³ | `ohl_sections::Material`; the member sizer's **family** is a shape and a grade key — the sections of the materials of one grade in one ordered list, each checked with its own material's strength (`sizing::family`, `family_candidates`; Create the members from the outline's families and `--family shape:material`, a material's id or a grade) |
| `[[section]]` | `id`, `name`, `description`, `shape`, `material?`, dimensions of the shape (`h`, `b`, `t`, `tw`, `tf`, `r`, `d`, `sides`; built up: `gap`, required, ≥ 0, and `back` = `"long"`/`"short"`, a `double_angle`'s legs back to back) | m | `ohl_sections::Section` (`Shape`) |
| section, given | `area`, `iy`, `iz`, `iu`, `iv`, `it`, `wel_y`, `wel_z`, `wpl_y`, `wpl_z`, `gyration_y/z/u/v`, `shear_area_y/z` | m², m⁴ (`SecondMoment`), m³ (`SectionModulus`), m | replace the computed values (`Given`) |
| `[wind]` (optional, one per library) | `source?`, `drag?` (shape name → factor > 0), `face_drag?` { `solidity` (rising, 0–1, ≥ 2 values), `factor` (> 0, one per solidity) }, `shielding?` { `solidity`, `spacing?` (rising, ≥ 0), `factor` (0–1: a flat row, or a row per spacing) }, version 2: `inclination?` (shape name → { `angle` (β in degrees between the wind and the member's normal: from 0, rising, ≤ 90, ≥ 2 values), `factor` (≥ 0, one per angle) }), `member_law?` (`"inclination"` default, or `"sin2"`: the cross-flow law, comparison only) | — (factors, ratios, degrees) | `ohl_sections::StructureWind` (`Curve`, `Shielding`, `Inclination` — `at(β)`, beyond the last angle its factor × cos β / cos β_last, `beyond(β)` —, `MemberLaw`; `SectionLibrary::wind`): wind factors for structures as **data** (from a design-code plugin's `structure-wind` or typed; none shipped), linear / bilinear, nothing outside the solidity tables' range; a second `[wind]` in a folder is an error (`merge` reports `WIND_TABLE`). Without them the member wind takes the built-in values of `ohl_structures_fe::wind_law` (below) |

Shapes: `equal_angle`, `unequal_angle`, `channel`, `i_section`,
`rectangular_hollow`, `circular_hollow`, `round_bar`, `polygonal_hollow`,
`general` (properties given only), and since 2026-11-02 the built-up
`double_angle` (two angles back to back), `star_angle` (two in a star) and
`cross_angle` (four in a cross): `Shape::DoubleAngle { h, b, t, r, gap }`
holds `h` = the legs back to back (along z, picked by `back`), `b` the
outstanding ones; `Shape::part()` the angle and how many,
`Section::part_properties()` one angle's own properties (its minor radius
of gyration, for buckling between the stitch bolts),
`Shape::built_up_outline()` the outer edge for drawings (the gap filled).
Since 2026-11-04 also `double_channel` (`Shape::DoubleChannel { h, b, tw,
tf, r, gap }`: two channels back to back, webs `gap` apart; `part()` a
channel and 2; symmetry `Double`; its outline an I with the gap filled).
The format stays version 1 (a program built before refuses the new
shapes, naming them). `Section::properties()` computes area,
centroid, second moments about the geometric and principal axes, torsion
constant, shear centre and warping constant (thin-walled, from the
midlines; not given in the file), elastic and plastic moduli, radii of
gyration and shear areas; `Section::elastic_properties()` (2026-11-21,
speed only) the same without the plastic moduli worked out (only as given
in the file) — `ohl_structures_fe::Section::from_library`, which never
reads them, takes it (a model built many times over, as the joint
layout's rounds build it); `Shape::symmetry()` the shape's symmetry for
buckling (angle, double, about y, about z, point, closed, unknown: which
torsional modes a code checks — ASCE 10-97 3.9.4–3.9.6 in the bundled
plugin `asce10`, `plugins/codes/asce10`);
`Section::wind_width(direction)` the outline's width normal to a wind in
the section's plane (body wind from the profiles, decision 10 of
[Building structures](structure-building.md)). Several files merge in
order (`merge`: project first, then user; the earlier id wins);
`missing_materials()` lists sections whose material is in none.

`[wind]` came in version 1 (a table only added; a program built before it refuses a file holding one, naming the key); its `inclination` and `member_law` are version 2. **The force law on one member** (2026-11-15) is `ohl_structures_fe::wind_law`: `inclination(shape, sin θ, factors) → Inclined { k, from: InclinationFrom (Data, Sharp, Round, Sin2), beyond }` — the shape's curve, else SIA 261:2014 Tab. 74 (sharp-edged for every shape not round, at least cos β; round: cos β raised to the rows' ratios), beyond 60° tapered (`taper`: k(60°) · cos β / cos 60°, at least cos β) — and `WindValues::code_drag(&Section) → Option<CodeDrag { coefficient, reference (m), source }>`, the shape's SIA 261:2014 Tab. 71/72 coefficient (none for `general`) taken when no drag is given anywhere (`DragFrom::Code`, the row's `drag` = coefficient × reference / projected width; a gusset plate among such members at least `WindValues::plate`); `MemberWindRow::inclination` the factor applied. **The standard's values** (2026-12-22, O4 stage 2) are `wind_law::WindValues { standard, coefficients: [ForceCoefficient { shape, back_legs_up_to?, coefficient, reference: ReferenceWidth, source }], plate, sharp_edged, round: Curve { angles, rows, table, page, profiles, name }, round_shaft, polygonal_shaft: ShaftCoefficient }`, none in the core: every wind takes them as an argument, `WindSource = Result<&WindValues, &str>` (the Err why there are none: `InclinationFrom::Full` k = 1, the generic drag 1, `PoleDrag::missing`), from `ohl_member_check::load_values::wind()` — the bundled plugin `sia263`, asked once per process. The `[wind]` factors are used by `ohl_structures_fe::wind` (the member
wind with lattice faces, their solidity ratios and shielding:
`faces(model)` — each `Face` with `solidity`, `overlap` (m², the bound
on area counted twice), `plates` (m²), `solidity_low()`/`solidity_high()`
— `MemberWindSetup` (`with_plates(Vec<WindPlate>)`: `id`, `node`,
`area`, `normal`, `members`; `MemberWind::plates`: `PlateWindRow`s, their
loads after the members'), `Model::member_wind_with`; `Curve::largest_in`,
`Shielding::largest_in`: the largest factor over solidity bounds; nothing
stored, computed from the model's geometry (the plates from the joint
details, `ohl_structure_link::wind_plates`); theory: [Wind on lattice
structures](../theory/structure-wind.md)) in `ohl_loads`' structure check
and `ohl structures fe`. Sections are typed in OHL-Structure
(`ohl_structure_edit::section_library`: `SectionDraft`, `put_section`,
`remove_section`, `toml_edit` on the library file's text).

**Referred to by structures** (structure-building §1.3, §4.2): a
member's `section = "<id>"` (of a `.ohls` full design or an `.ohlfe`)
resolves in the cross-section library first, then in the structure's own
`[[section]]` tables (`Model::parse_with`, `from_structure_type_with`,
`load_with` take the `SectionLibrary`; the plain forms an empty one). A
library section becomes `ohl_structures_fe::Section::from_library`: the
profile's area, iy, iz, torsion constant (iy + iz without one), minor
principal second moment (`i_min`, buckling), elastic moduli, and its
material's E, G, density and yield; it keeps the profile
(`Section::profile`), which gives the member wind
(`Model::member_wind`, `Model::has_profiles`; `[analysis] drag`, none:
the shape's coefficient of the standard, `ohl_structures_fe::wind_law::WindValues::code_drag`). A library id replaces a table of the same id; an id in neither, or a
library section's material missing, is refused, naming it. In a project
the library is the library kind `sections` of the project file, per
project line ([Project file tables](#project-file-tables-cratesohl-session));
the app reads it with `Model::section_library` and gives it to the line's
structure checks (`ohl_loads::capacity::usage_with_sections`). Member
groups (one section for many members) come later and resolve the same way.

**Parallel structure checks, the member checks once** (2026-11-15):
`ohl_loads::capacity::usage_with_progress(line, types, sections, cables,
weather, loads, &Progress { threads, done, cancel }) -> Option<Vec<CaseUsage>>`
checks each structure on its own (`threads` at once, 0: the cores; the
structures taken from a shared counter, each in its cases' order — the
plugin pass's per-structure order kept), so the answer is identical with
one thread or many (tested bit for bit); `done(n, of)` reports the
structures done, `cancel` stops between structures (`None`).
`usage_with_sections` is it with the defaults. `ohl_structures_fe::analyse`
solves (`solve`: the tension-only active-set rounds, P-Delta passes and
stabilisation retries) and then makes the member check (`member_usage`)
**once, on the converged forces** — never inside a pass (a thread-local
count in a test). A later loop over the structures' solves (the
structure flexibility at level 4) keeps this: the checks run once on the
converged state. A profile's cross-section properties
(`ohl_sections::Section::properties`) are worked out once per thread and
profile for the member checks and the tension-only members' compression
caps (`ohl_structures_fe::check::properties`: kept by profile id, found by
the whole profile; at most 4096 kept per thread, then started again) —
before, again for every member, solve and case. The app's Structure loads window solves the line per
load case in parallel too (`ohl_app::loads::run`: stage 1 one
`structure_loads_each` per case, stage 2 `usage_with_progress`;
`Stages` its progress) for the plan of its setup
(`ohl_app::loads_plan::plan`: per structure, the cases of the groups run,
of the structures in no group the cases ticked; structures on no
alignment left out unless ticked).

Solving (`ohl_structures_fe::solve`, `analyse`): with `[analysis]
stabilise` (default true; `Options::stabilise`), a solve that fails as a
mechanism or unstable is repeated with the joint directions no member
stiffens held (`ohl_structures_fe::stabilise::Stabilisation`: node,
translation or rotation, unit direction, a structure axis removed exactly
or a spring's stiffness, `relative`: the joints and weights it is held
relative to — the ends of the straight lines of members through it —,
empty when held to the ground); `Solution::stabilised` lists them with the
force each took (`Stabilised`; a relative hold passes it to those joints,
the share `w` each), `stabilisation_note` puts them in words for the
usage notes, the structure application's results and `ohl structures fe`.
A stabilisation held to the ground carrying load (above `HELD_SHARE` of
the loads and `HELD_JOINT_SHARE` of its joint's) fails as
`FeError::Held`; a relative one above the same limits does not (decided 2026-10-19): `Solution::relative_over` lists it (indices into
`stabilised`) and `stabilisation_note` flags it (`LARGE: …`); a remaining
mechanism is `FeError::Mechanism` with the joints that move (`joints`,
`moving`). Nothing is stored: it is worked out per solve.
`Solution::reactions` (`Reaction`, force and moment on the structure) has
one entry per joint with a support or a spring (`Node::is_support`): a
fixed direction gives the support's force, a sprung one the spring's
force −k·u (a direction both fixed and sprung: the support's, the spring
carrying nothing), less the share a hold to the ground takes at that
joint, with the share a relative hold passes to it; Σ reactions balance the loads
with the self-weight, less what the holds to the ground took.

Tension-only members (`MemberKind::Tension`): `MemberForces::bowed` marks
one shortened beyond its own buckling load (`solve::buckling_loads`), its
`axial` that load (−N_cr) and no more, its end forces those of the
constant force; `slack` one without a buckling load (0). The usage
(`check::member_usage`) checks their compression against
`capacity_compression`, else the allowable compression, else A·f_y
(no Euler term: the solve caps it), what governs starting with
`check::BOWED` for a bowed one; `tension_only_note` names the slack and
the bowed ones (with their loads). The structure application's
`MemberResult` has `bowed` beside `slack`; the validation outputs
`bowed_<member>`. Nothing is stored: worked out per solve.

A model member (`ohl_structures_fe::Member`) carries the file's `lk`,
`capacity_tension`, `capacity_compression` (SI, `None` when not given:
the usage computes them as before, `check::member_usage`) and
`dead_load_factor` (`None`: `Analysis::dead_load_factor`, default 1;
`Model::dead_load_factor(member)` gives the one in force, the solver
multiplies the member's self-weight by it, `Model::weight` sums the
factored weights — the structure application's load sum —,
`Model::steel_weight` the plain ones); a member's
`orientation` is resolved when the file is read into its `reference`
(`model::orientation_reference`), so the solver, the member wind and the
exports see only `reference` and `roll`; a mirrored orientation swaps the
legs of a section whose legs are alike (`Section::legs_alike`: iy, iz and
wy, wz within `model::LEGS_ALIKE` = 1e-6 of the larger, 2026-12-10;
exact equality before), else it is refused. No format change.

Eccentric member ends (2026-11-02, stage 4.4 of the [joint
details](joint-details.md)): `Member::offsets` (`[[f64; 3]; 2]`, m,
structure axes, from the member's first and second joint to where its
axis ends; zero by default, never written to a file) is set from the
connections' `shift` when a structure file is read
(`ohl_structures_fe::offsets::from_shifts`, after `read_connections`:
r = shift · `shift_direction(along, towards)`, towards the member it
bolts onto, else the joint's leg `member_ends::joint_leg`; a shift
without a direction left out and said in `EndDesign::notes`).
`Model::end_point`, `Model::eccentric_ends` (`EccentricEnd`: `end`,
`node`, `offset`, `e`, `carried` = a frame member meets the joint),
`Model::has_offsets`. The solver ties each offset end rigidly to its
joint where the joint has rotations (`offsets::rigid`, the element
between its offset ends), else leaves it out. Since 2026-11-19 (the decision on O45 A1) `Member::free_offsets` (`[Vec<[f64; 3]>; 2]`,
m, structure axes, per end; empty by default, never written to a file,
set by the estimated eccentricities and, since 2026-11-25, at level 4 by
`ohl_structure_link::eccentricities::cover_offsets` for an end bolted
through a splice's outer cover — the cover's thickness along its bolts):
offsets whose **sign is not
known**, each part its own — never in the solve, only in the member's own
check (`offsets::uncarried_moments`: about each local axis the sizes of
the parts' moments added, with a part of known sign left out of the solve
where only bars meet; `offsets::free_moment`), at frame joints too;
`EccentricEnd::free` and `free_e()`; `Model::validate` refuses one not
finite. Said by
`offsets::eccentricity_words` (in what governs after `check::SHIFTED`,
`[shifted: …]`; `capacity_note` counts them), `eccentricity_note`
(per case: the ends, those left out with their moment; the CLI, the
line's structure check, the structure application's notes) and
`ohl_structure_link::MemberResult::eccentric` (OHL-Structure's FE
results: the member marked *(eccentric)*). Nothing stored.

A structure condensed to its attachment points (2026-11-15, calculation
levels 3 and 4 of the line solve, phase 1; in memory only, read by no
result yet; [theory](../theory/structure-flexibility.md)):
`ohl_structures_fe::condense::condense(model, points, linearisation,
budget) -> Result<Condensed, Rigid>` — `points`: `[Attachment { label,
link }]`, `Link::{Type, Joint { joint, offset }, Unlinked}` (a placed
structure's link, mapped by `Model::attachment_load`, the one rule the
structure check's loads use too); `Linearisation::{Unloaded,
Tangent(Loads)}` (the elastic structure, or the tangent at the solution
under those loads: its active set, P-Delta, stabilisations).
`Condensed`: `labels`, `place_of` (per label its place), `places`
(`Place { node, offset, labels }`: points with the same unit loads share
one), `flexibility` (3 × places square, m/N, structure axes unless
turned), `stiffness` (its inverse, N/m; none when singular — two points
of one rigid link, a fixed joint), `approximate`, `notes`,
`linearisation` (words); `flexibility_between`, `deflection`,
`turned(R)` (blocks R B Rᵀ). `Rigid` (why a structure stays rigid:
`NoModel`, `ModelNotRead`, `PoleWithoutElasticity`, `NoPoints`,
`Unlinked`, `NotInModel`, `FreeAcross`, `HeldToGround`, `Reference`,
`Mechanism`, `Unstable`, `Stopped`; `Display` in words).
`condense_pole(pole, points, reference, budget)`: the pole check's frame
model (`pole::frame_model`, shared with the check's P-Delta), a
node at each point's height. **Memo key** `CondenseKey { structure_type,
extension, inputs }`, `inputs` a 128-bit `Fingerprint` of the `Debug`
text of the model (or pole), the points with their links and the
linearisation (`CondenseKey::of_model`, `of_pole`; the orientation is not
in it). In `ohl-loads` (`flexibility`, crate-internal):
`Analyses::flexibility(t, placed, labels, reference, budget) ->
Result<Flexible { key, condensed }, Rigid>` — the model the structure
check takes (`model_of`: the extension's own), else its pole, turned to
line axes by the placed structure's orientation (`to_line_axes`, from
`ohl_line::links::from_structure_axes`); `placed_link` is the point-link
rule `Analyses::fe` uses. Nothing stored.

### Insulator assembly (`.ohli`)

Source: `crates/ohl-structures/src/insulators.rs`.

| Field | Type | Unit | Meaning |
|---|---|---|---|
| `id`, `name`, `source` | string | — | referred to by `insulator` of strings |
| `kind` | `suspension` / `strain` / `post` (`v_string` of files before version 3 read as `suspension` with `legs = 2`) | — | basic kind; `post` (version 6, 2026-11-14, `AssemblyKind::Post`): a **post insulator** standing on its attachment point, holding the clamp at its top as a cantilever — `length` its height, its clamp above (`vertical_drop` negative); no legs, half width or swing limits; strings naming it become posts (`InsulatorString::post`) when the line is read |
| `deflection` | `{ by, under }`? | length, force | version **9** (2026-12-28, `insulators::DEFLECTION_VERSION`; written only when given), posts only: how far its top moves across it (`by`, above 0, up to `LARGEST_DEFLECTION` 1 m) under a load there (`under`, above 0); its strings take it where they give none (`InsulatorString.deflection`) |
| `ice_diameter` | length? | m | version **8** (2026-12-26, `insulators::ICE_DIAMETER_VERSION`; written only when given), posts only: the diameter over the sheds, for the ice on the post itself; its strings take it where they give none (`InsulatorString.ice_diameter`) |
| `cantilever_load`, `compression_load` | force? | N | version 6, posts only: the ratings across it at its top and in compression along it (with `max_load` in tension) — optional, as the limits; written only when given |
| `ratings` | `failing_load` / `design_value`? | — | version 7 (2026-12-08, `insulators::RATINGS_VERSION`, `RatingKind`; written only when given): what its `max_load`, `cantilever_load` and `compression_load` are — **failing load** (the specified mechanical failing load: the string checks divide it by the rule's strength factor γM) or **design value** (already divided: compared as given); none: not stated, read as a failing load and said once in the string checks' notes. Its strings take it on resolve with the ratings they take (`RatingKind::combined`: a design value only where every rating taken says so) |
| `legs` | u32? | — | version 3 (`INSULATOR_FILE_VERSION`): 2 = two strings to one clamp (suspension only; with `half_width`), read into `AssemblyKind::VString` through `AssemblyFile`; 1 or absent: one string |
| `length` | length | m | attachment point to clamp (two strings: each one's) |
| `weight` | force | N | whole assembly |
| `axial_stiffness` | force | N | EA of a string (default 5·10⁷ N) |
| `wind_area` | area | m² | projected area |
| `half_width` | length? | m | `legs = 2` only: centre to each string's top |
| `max_load` | force? | N | version 2: the tension it is rated for (two strings: each one's) — **not checked** by OpenOHL; strings naming it take it where they give none (`InsulatorAssembly::limits`, `InsulatorLimits`) |
| `max_swing`, `max_swing_across`, `max_swing_along` | angle? | ° | version 2: the swings it may take (from straight down any direction; across; along the line), 0–180°, not checked; taken by its strings where they give none. `to_toml` writes version 5 with a torus among the shapes (2026-10-31, `StringVolumes::has_torus`; `INSULATOR_FILE_VERSION` 5), else 4 with volumes, else 3 for `legs = 2`, else 2 when a limit is given, else 1 |
| `swing_across`, `swing_along`, `twist` | `free` / `blocked` | — | version 4 (2026-10-25, roadmap O6; `InsulatorAssembly::volumes`, `ohl_structures::StringVolumes`, `Freedom`): whether its shapes turn with the solved string's swing across, along and about its axis; default free |
| `strings`, `arrangement`, `spacing` | u32 (1–4), `across` / `along` / `triangle`, length | —, —, m | version 4: several strings in one assembly (`Arrangement`; a triangle of three; several need a spacing above 0, one none); the line's string stands for all, on their middle (`StringVolumes::string_offsets`) |
| `[[shape]]` | `StringShape` | m | version 4: `name` (unique), `kind` (`ShapeKind`: sphere, cylinder, box, cone; **torus**, version 5, 2026-10-31), `state` (`ElectricalState`: grounded, electrified, insulated), `at` (length) or `at_fraction` (0–1), `diameter` (a torus: its **outer** diameter), `end_diameter` (cone), `length` (cylinder, box, cone: `ShapeKind::takes_length`), `width`, `depth` (box), `tube` (torus: its tube's diameter, below half `diameter`; `StringShape::torus_radii` → centre-circle and tube radii) — only the sizes its kind takes —, `offset_across`, `offset_along`, `shared` (one for several strings). Read through `ShapeFile` (also the line file's form, SI numbers). Placed (`ohl_clearance::volumes::place`) as `Convex::Torus {centre, axis, major, minor}` around the string's axis — the one non-convex primitive: `separation` measures it exactly against a point or sphere, else by the chords of its circle (`torus_chords`, sagitta ≤ `TORUS_SAGITTA` 0.25 mm; never more than the exact distance, at most 0.5 mm less). Built in the desktop application's String builder (`crate::string_builder`, 2026-10-31) or the String shapes table (column `tube`) |

### Weather and load cases

`WeatherCase` (`ohl-weather`): `name` (the key other files use),
`description`, `tags`, `temperature` (wire), `ice_thickness` or
`ice_load`, `ice_load_min` (N/m, weather file **version 3**, 2026-12-22:
with an `ice_load`, not above it; the least `with_ice_factor`, the local
ice, leaves; `with_ice_load_factor`, a load case's, ignores it; compared
by `same_physics`), `ice_density` (none: glaze ice, `GLAZE_ICE_DENSITY` 913
kg/m³ — for a thickness its weight, for a load its iced diameter
`WeatherCase::iced_diameter`; until 2026-10 a load without a density
left the wind on the bare diameter), `wind_pressure`, `wind_from`
(`right`/`left`, looking ahead), `wind_direction`
(`Option<WindDirection>`, weather file **version 2**, 2026-11-15: where
the wind comes from relative to the line, from; 0° ahead, 90° right,
clockwise — `ohl_weather::WindDirection::{Ahead, Right, Back, Left,
Angle(deg), OldAngle(deg)}`, `OldAngle` an angle of the old convention
kept as read (0° right, towards ahead; `degrees()` = 90° − θ_old,
`old_degrees()`, `towards()` in (x right, y ahead) = (−sin θ, −cos θ),
for `OldAngle` (−cos θ_old, −sin θ_old) bit for bit; `towards_in(ahead)`
in project axes; `across_side()`; `mirrored()` θ → 360° − θ; `along()`
(2026-11-16: from ahead or behind, its own mirror); `parse`
names incl. the diagonals `ahead_right` 45°, `back_right` 135°,
`back_left` 225°, `ahead_left` 315°; `text()`, `old_text()`, `words()`);
read through `WeatherCaseFile` (`#[serde(from)]`): `"across"` = none, a
direction across the line (right/left, 90°, 270°) puts its side in
`wind_from` (the across rule's, bit for bit) and is **kept** as given
(2026-11-15, reported on the duplicate merge: until then dropped,
so a 270° case read in the desktop application took the display's side
and equalled the 90° one); `own_side()` that side; `oblique()` the
direction at an angle with wind, `towards_at(ahead)`,
`with_direction(d)` — a load case's override, across the line its side
and none, as before). **Desktop application** (`ohl_app::model`, since
2026-11-16 without a wind side to choose — the display's `WindDisplay`
and `ViewPrefs::wind` are gone, an old `wind` in this user's view prefs
read and ignored): every case is held, solved and drawn **as it is
given** and only so (`as_shown`: without a direction from the right,
with its own direction as given; `Solved::as_shown`, one solve;
`Solved::drawn` that one solution; decided 2026-12-15). From 2026-11-16
to 2026-12-15 a case with wind was drawn with its mirror too
(`Solved::mirror`, `Solved::with_mirror`, `Model::mirror_wanted`,
`same_wind`, `Solved::mirror_hidden`, `Model::mirrors_changed`: removed).
`has_mirror` (a wind not along the line, 0°/180°) and `mirror_case` stay
for the checks' envelopes: the lines on the ground solve each case's
other side themselves (`ground_lines::other_sides_wanted`). The project
lines shown next to the line (`OtherLine::cases`) hold each case the same
way: `Model::want_others` solves it from the line's own solution with
the differing sections solved again (`OtherSolve::main`). The checks of
the case shown take the case as it is (`Solved::as_shown`,
`solved_as_shown()`). `side_shown(case,
side)` right as it is, left mirrored — across with its own direction only
`wind_from` flips (the direction stays as in the file), at an angle the
direction mirrors and `wind_from` marks it; `shown_side` reads which. The
clearance positions (`ohl_clearance::zone::wind_states`): a case with
its own direction takes the direction and its mirror with both sides,
the direction alone with one side (never turned to it), along the line
once (2026-11-16); `WindState::from` says a wind at an angle by its
angle. The danger-tree, safety-volume and unequal-wind positions
(`ohl_clearance::positions::from_side`, 2026-11-16): from the right a
wind at an angle as given when it comes from the right half (0°–180°),
else mirrored; from the left the other; along the line one side only
(`one_side_only`; `PositionKind::Left` alone, the arc from still air to
it); `own_from` the side of a case's own direction (the steps of one
side take it); `Positions::directions` (per case its direction at an
angle) lets `Positions::describe` say a blown position's direction
("left (from 30°)").
`air_density_factor`, `ambient_temperature`. `WEATHER_FILE_VERSION` 3
(a new file: `NEW_WEATHER_FILE_VERSION` 2);
the desktop Weather cases table's column **Wind direction** writes
`wind_direction` (degrees) and raises the file to 2, **Least local ice**
`ice_load_min` and to 3. The physics:
`ohl_weather::ObliqueLaw::{Projected, CrossFlow}` and
`oblique_wire_force(qd, towards, tangent, law, friction)`. Derived cases (2026-10-20, in memory only):
`without_ice`, `with_more_ice_thickness` (a thickness grows; a load
becomes the load out to the iced diameter plus twice the extra) and
`with_more_ice_load` (the ice weight plus the extra, as a load at the
case's density, else glaze ice); `has_ice`. `same_physics` (2026-10-21): whether two cases put the same weather on the wires (temperature; ice none on both, or the same thickness and density, or the same load and density, glaze ice when none given — a thickness never equals a load; wind pressure, and with wind its side, its own direction — none only as none, 90° and 270° never the same, 2026-11-15 — and `air_density_factor`; `ambient_temperature`; within `SAME_PHYSICS_TOLERANCE` 1e-6 relative), never the name, description or tags — how a preset's cases are matched to the project's ([plugins](plugins.md#matching-a-presets-weather-cases)).

**A weather case per span** (2026-10-20, in memory only):
`ohl_line::solve::SpanCases` — `base` (the section's case) and `spans`
(`BTreeMap` span index → its own case); `uniform`, `with_span`, `of`,
`is_uniform`. `solve_section_span_cases(_coupled)` solve a section with
it (finite elements only; the ruling span refuses spans in different
cases); one case for all is `solve_section` bit for bit. In the plain
section model, `ohl_wirefe::State::span_states` (`(span, SpanState {
temperature, cable_load })`, empty: all in the state's).

**Local winds** (2026-10-25, roadmap O15): a section's `wind_factors`
(above) become, in a case with wind, each span's own case with the
pressure times its factor (`ohl_line::solve::LocalWinds`, in memory only,
over a span's own case where it has one); `WeatherCase::with_wind_factor`
(a factor of 1 or no wind: the case unchanged).

**Several broken spans together** (2026-11-03, in memory):
`solve_section_broken_spans(line, section, cable, case, spans, budget,
coupling)` and `solve_line_broken_spans(line, library, case, &[(section,
spans)], budget)`: every span listed gone in one solve; a point between
two broken spans holds no wire; `SectionShape::broken_spans` (all, in
order) beside `broken` (the first). The single-span functions call them.

**A broken wire** (2026-10-25, roadmap O9, in memory):
`ohl_line::solve::solve_section_broken(line, section, cable, case, span,
budget, coupling)` (span 0 = first; FE only) and `solve_line_broken(line,
library, case, section, span, budget)` (the other sections as
`solve_line_with`); the shape's `SectionShape::broken` = `Some(span)`, its
`spans[span]` with no points and no tension, the flag `span n: the wire
broken`; the ends next to the break that hold no wire report their
strings' hanging weight as their `attachment_loads`.

**Moved structure points and a section's support stiffness** (2026-11-15,
calculation levels 3 and 4, phase 2 of the plan; in memory only, no
setting, no file field; [theory](../theory/structure-flexibility.md)):
`ohl_line::solve::Coupling::moved` (`PointMoves` =
`BTreeMap<(structure id, point label), Point>`: displacements in line
axes, m, measured from the structures as strung — the labels of
`SectionShape::attachment_loads`; a string's top, a wire point fixed to
the structure, a post's top; another section's clamp held where given is
not moved; empty or zero: the solve unchanged bit for bit) and
`Coupling::stiffness` (bool): the section's stiffness at its structure
points in `SectionShape::support_stiffness`
(`Option<SupportStiffness>`: `points` — `SupportPoint { point, structure,
label }`, the holders that report their loads —, `matrix` — 3 × points
square, N/m, line axes, the whole bundle's: moving the points by δ
changes the force on the structures by −K δ; none from the ruling span or
when not asked; a failure only a flag `support stiffness not found: …`).
Computed by `ohl_wirefe::Model::support_stiffness(solution, nodes)` (the
converged tangent condensed to fixed nodes, K_ss − K_sf K_ff⁻¹ K_fs, each
cable at its solved load; Err for a node not fixed or given twice, or a
singular free block). Nothing stored.

**The line solved with flexible structures: the interface loop,
calculation level 3** (2026-11-15, phase 3 of the plan; in memory only, no
setting, no file field — an internal entry point and the command line's
`ohl line … --calculation-level 3`, printed only;
[theory](../theory/structure-flexibility.md#the-interface-loop)). In
`ohl_line::solve::flexible`: `CalculationLevel` (`Rigid` = 2, `Linear` = 3;
`from_number`, `number`); `StructureResponse` (trait: `structure()`,
`labels()`, `reference()` — the wires' forces at the stringing state per
label, line axes, N —, `answer(forces) -> Result<Answer { displacement:
Vec<Point>, flexibility: DMatrix }, String>`); `LinearStructure {
structure, labels, flexibility (3 × labels square, m/N, line axes; points
on one joint share rows), reference, body (zero: the body loads come with
phase 4), approximate, notes }` (u = C (F − F_ref) + body);
`RigidStructure { structure, reason }`; `Structures { flexible, rigid,
notes }`; `FlexibleOptions { passes (20), time_limit (600 s),
displacement_tolerance (1e-4 m), force_tolerance (1 N),
relative_force_tolerance (1e-6), halvings (3) }`; `reference_forces(line,
library, budget) -> ReferenceForces { forces: BTreeMap<(structure,
label), Point>, failed, ruling_span, elapsed }` (each section in still air
at its stringing temperature). `solve_line_flexible(line, library, case,
budget, structures, options)` / `solve_line_coupled(…, responses, rigid,
notes, options)` → `Result<FlexibleSolve, FlexibleFailure>`:
`FlexibleSolve { case, sections (flexible, in the line's order), rigid
(pass 0 = solve_line_with, bit for bit), points: [PointResult {
structure, label, displacement (line axes, m), local (right, ahead, up),
rigid, flexible (forces, line axes, N, Option) }], spans: [SpanChange {
section, span, tension, sag, low: [rigid, flexible] }], passes:
[PassReport { displacement_residual (m), force_residual (N), worst,
halved, elapsed }], rigid_structures, notes, elapsed, estimate }`;
`FlexibleFailure { case, reason, passes, rigid, elapsed }` (Display:
"… failed: … (the rigid results stay, said rigid)"). The line solve's
section solves, shared assemblies, spacers and jumpers' pull carry the
moved points and the stiffness through one base `Coupling` (the
default: the calls as before). In `ohl-loads`: `flexible_structures(line,
library, types, sections, budget) -> FlexibleSetup { structures,
reference, condensed, elapsed }` (per placed structure its points with a
reference force, `Analyses::flexibility_cached` at the stringing state —
condensations kept by `CondenseKey` in a `CondenseCache`, made over the
cores — the matrix expanded to its points; no type, no model, refused:
rigid with the reason; a structure with no wire solved by finite elements
is left out) and `solve_line_flexible(line, library, types, sections,
cases, level, budget) -> FlexibleRun { level, setup, cases }`. Nothing
stored.

**The structure loads at calculation level 3** (2026-11-16, phase 4 of
the plan; in memory, no line-file field;
[theory](../theory/structure-flexibility.md#structure-loads-at-level-3)).
`ohl_line::solve::flexible::solve_line_flexible_broken(…, broken)`: the
loop with broken wires in every pass (`solve_line_breaks_based`; pass 0 =
`solve_line_breaks` bit for bit); a point no section of the line puts a
force on takes the stringing state's only where a section at its
structure failed, else none (its wire removed). In `ohl-structures-fe`:
`condense_with(model, points, linearisation, extra: &[Vec<NodalLoad>],
budget)` and `condense_pole_with(…, extra: &[PoleBody { wind: [x, y] Pa,
loads: Vec<PoleLoad> }], …)` — `Condensed::extra` (per extra set, per
place, the displacement on the same tangent, turned with the matrices;
`extra_at_points(k)`), `CondenseKey::with_extra`. In `ohl-loads`:
`Analyses::body_loads(key, model, type, placed, case, weather, factored,
notes) -> BodyLoads { nodal, spread }` (the check's ice, snow and member
wind at the joints; the finite-element check takes it factored, the
deflection unfactored); `prepare_structure_loads(line, cables, types,
sections, weather, cases, budget, done, cancel) -> LoadsSetup { setup:
FlexibleSetup, body: BTreeMap<case name, per flexible structure, per
point: Point (line axes, m)> }` (`structures_for(case)`: the structures
with that case's body deflection) and `structure_loads_at(line, cables,
weather, cases, known, budget, level: Option<&LoadsSetup>)`
(`structure_loads_each` = level none). `CaseLoads::level:
Option<FlexibleLoads { level (3), rigid, flexible (AttachmentLoad lists),
rigid_each, flexible_each (BrokenLoads, a broken wire in every span),
moves: [PointMove { structure, point, local (right, ahead, up, m) }]
(the largest over the breaks), rigid_structures [(id, why)], passes,
elapsed, failed: Option<String> }>`
(`largest_move(s)`, `largest_change(s) -> (point, component, rigid,
flexible)`); `CaseLoads::loads` then per point and component the larger
by size of the two. `CaseLoads::check_variants() -> Vec<CheckVariant {
words, span, level, loads }>`: the load sets the finite-element and pole
checks take each on its own (the case; each break; at level 3 the rigid
and the flexible solve, each break of each); `each_break()` makes a case
of each (`<case> (rigid)`, `<case> (level 3)`, `<case> (span k broken,
level 3)`), `each_level()` their levels. The Structure loads window's
setup (`app.structure_loads`, `loads_plan::Choice`) gains `level3`
(2026-11-16: `Option<bool>`, written only when set — absent: the line's
`solver.structures`; `true` / `false`: the window's own for its runs; a
setup of before, `true` only, reads as ticked). The line-values file carries the level
per case (`levels`, version **10**, below).

`LoadCase` (`ohl-loads`): `name`, `description`, `weather` (a weather
case name), `condition` (initial, creep, load, max sag), factors
`vertical`, `transverse`, `longitudinal`, `strength`, `tags`;
`broken` (version 3, `[case.broken]`, `BrokenWire`: `section` id, `span`
`BrokenSpan::One(n)` from 1 or `Every` (`"every"`), `set` u32? — a check:
the set of a section point at one of the span's ends; `BrokenWire::spans(line)`
the spans broken from 0, or why not; `describe()` → `S3 span 2 broken`);
written at version 3 only when a case has one (`written_version`);
**version 5** (2026-11-11, roadmap O22 item 7; `LoadCase::uses_version_5`,
written at 5 only then): `BrokenWire.subconductors` u32? — of a bundle,
how many subconductors break in the span (1 to the section's `bundle`;
none or all: the whole phase; `validate` refuses 0, `spans(line)` more
than the bundle; `breaks(spans, hanging)` → `ohl_line::solve::Break {
span, subconductors, hanging }` for `solve_section_breaks` /
`solve_line_breaks` — `hanging` (2026-11-25, not in files) the broken
subconductors hanging in the spacers of the wires left (the span's
weight and loads the whole bundle's, its stiffness the share left)
instead of gone; `is_partial(line)` fewer than the bundle;
`partial_note(line, hanging)` the case's note; `LoadCase::hanging`
bool? (not in files, as `of_set`): the reading of a case made by
`ohl_loads::expand_cases(cases, line)` — `expand_directions`, then a case
with a partial break as two, `<case> (broken subconductors gone)` /
`(… hanging)`, `of_set` its set name; every loads path calls it
(`structure_loads_at`, `prepare_structure_loads_at`, OHL-Design's
structure loads run, OHL-Structure's `structure_case_loads`); no stored
result changes: the span's tensions in `SpanShape` are per wire left, its
flag `partial_break_flag(span, broken, bundle, hanging)`; the validation
calculation `line.broken_wire` takes `hanging = true`);
**version 6** (decided 2026-11-15: "a factor as for the wind to change the
value compared to the conductor weather cases"; `LoadCase::uses_version_6`,
written at 6 only then): `StructureOptions.ice` may be
`StructureIce::Weather` (`ice = "weather"`: the weather case's
`ice_thickness` on the wires on every structure; its density the case's
`ice_density`, else the weather case's, else glaze ice as on the wires;
a weather case giving its ice as `ice_load` refused — no thickness is made
up) and `StructureOptions.ice_factor` f64? (0 to 100; none: 1; refused
with `ice = false`) multiplies the structures' ice thickness, whichever
source (`LoadCase::structure_ice_at`);
**version 4** (2026-11-03; `LoadCase::uses_version_4`, written at 4 only
then): `broken_also` (`[[case.broken]]` after the first, in `broken`;
`broken_wires()`, `has_broken()`, `set_broken(vec)`; the v3 table reads
as one; `validate` refuses `"every"` twice or beside another break of
its section, a break given twice), `removed` (`[[case.removed]]`,
`RemovedWire { section, set? }`, `check(line)`, `describe()`; refused
twice or also broken), `wind_from` (`WindSide`?; `wire_weather(w)`),
`use_local` (bool), `on_structure` (`StructureOptions`: `direction`
`WindDirection` (since 2026-11-15 `ohl_weather::WindDirection`,
re-exported): in the structure's axes; a number in a file up to
**version 6** read as `OldAngle` (the old convention, 0° right, 90°
ahead, bit for bit; `LoadCases::read_old_angles` in `parse` and
`read_unchecked`, a file without a version counting as old), from
version 7 `Angle` in the program's convention; written at the file's
version — `old_text()` below 7, `text()` (converted) from 7; the desktop
library page converts the numbers when it raises a file to 7
(`ohl_app::library::convert_old_directions`); `ice`
`StructureIce::{Local, Thickness(m), NoIce}` (`ice = false` or `"none"`, 2026-11-04; not given: the local ice in a case with `use_local` whose weather case has ice, `takes_local_ice(w)`, `ices_or_snows(w)`); `ice_density` kg/m³?; `snow`;
`snow_shape`, `snow_exposure`, `snow_thermal` (μ, C_e, C_T; not given: the
standard's, `ohl_loads::snow_values()` — SIA 261's 0.8, 1.0, 1.0 from the
bundled plugin `sia263`, 2026-12-22); `snow_factor(values)`). Per structure:
`structure_wind_at(w, s)` (× local `wind_static` with `use_local`),
`structure_ice_at(w, s) -> Result<Option<IceOn {thickness, density}>>`
(Err without a density; the local ice also when `takes_local_ice`), `structure_snow_at(s) -> Result<Option<SnowOn {ground,
factor}>, String>` (`load()` = μ C_e C_T s_k, `snow_load`; Err: a value of
the standard needed and missing, said NOT ON THE SAFE SIDE). `LoadCases::to_toml()`
/ `LoadCase::to_toml(version)` write a file at `written_version`.
`structure` (version 2, `[case.structure]`, `StructureWind`:
`wind_pressure` Pa?, `wind_factor`?) — the wind on the structures' own
bodies when it differs from the wires': each given replaces, for the
structures only, the weather case's pressure or the transverse factor.
**Version 7** (2026-11-15, `LoadCase::uses_version_7`, written at 7
only then): `wind_direction` (`WindDirection`?: for the wires and the
bodies, replacing the weather case's — `wire_weather(w)` applies
`wind_from` then it, `WeatherCase::with_direction`), `wind_directions`
(`[WindDirection]`: a set; `expand_directions(cases)` makes one case per
direction, `<case> (wind from θ°)`, `of_set` (not in files) the set's
name, `set_name()` what the structures' groups match;
`structure_loads_each` expands, so its results are per direction; the
link to OHL-Structure expands before zipping); refused together, or with
`wind_from`, or a direction twice in a set; a body `direction` given as
a new-convention angle also needs 7.
**Version 8** (decided 2026-11-29: "go ahead with the ice and wind on a
single span"; `LoadCase::uses_version_8`, written at 8 only then,
`LOAD_CASE_FILE_VERSION` 8): `spans` (`[[case.spans]]`, `[SpanRule]`,
`ohl_loads::spans`: `side` `SpanSide::{Back, Ahead, Both}` (default
both), `spans` u32? (the n spans next to the structure on each side; 0
refused), `wires` `WireSelect::{All, Phases, Earth}` (earth: a conductor
path without a system, `ohl_line::electrical::conductor_paths`),
`wire_side` `WireSide::{Left, Right}`? (the wire point's x in the
structure's axes beyond `CENTRE_TOLERANCE` 0.01 m), `sets` [u32],
`circuit` string? (a section's `circuit_name`), `ice` (factor on the ice
**load**, default 1), `wind` (default 1), `weight` (× each wire's own
weight per metre, default 0) — each 0 to `MAX_SPAN_FACTOR` 10,
`SpanRule::check`, `describe()`, `swapped(along, across)`; the first rule
taking a span of a wire gives it) and `mirror` (bool, default true;
written only as `mirror = false` with rules); `mirrored` ((bool, bool)?,
not in files) the way of a case made by `spans::expand_mirrors` (called
by `expand_cases` after `expand_directions`: `<case> (as written)`,
`(back and ahead swapped)`, `(left and right swapped)`, `(back and ahead,
left and right swapped)`, `of_set` the set name). Solved by
`case_loads_spans` (in `structure_loads_at`, around every `case_loads`):
`spans::Facts::of(line, library)` (sections against the line, earthed,
own weights, the wires at each structure, `reach`: the sections whose
loads reach a structure — through it, at a jumper's end at it, then
closed over `coupled_groups` and `spacer_groups`), `spans::groups(line,
facts, one_each)` (level 2: structures whose reach is disjoint in one
group; level 3/4: one per structure), `spans::plan` → a line copy per
group with `ohl_line::Section::case_spans` set by `spans::spans_at(line,
facts, case, structure, along_route)` relative to each of its structures
(`along_route` at level 3/4, 2026-11-30: each wire's spans counted on
through the strain structures into the sections continuing it — `Facts`
`at`: the sections at each wire point, `joined`: the wire points a jumper
joins), each structure keeping its own loads
and missing wires; `spans::line_solves(line) -> (level 2, level 3/4)`
(the Load cases form's time); `spans::notes`. `capacity` skips the
allowable spans (Method 1) in such a case, said.
`LoadCase::structure_wind(weather) -> BodyWind` (`pressure`, `factor`,
`towards` −1/+1 across the line — with a direction the transverse part
of where it blows —, `direction` (`WindDirection`, version 4; without
`[case.structure] direction` the wires' direction at an angle, version
7), `own_pressure`, `own_factor`, `relative_to_line` (2026-11-15: the
direction is the wires', relative to the line — `on_structure(line, s)`
turns it into a turned structure's axes; `LoadCase::in_structure_axes(w,
line, s)` the case with that direction given, for the fe/pole checks;
`structure_turn(line, s)`); `factored()`, `origin()`, `towards_xy()`,
`has_longitudinal()`) is the one rule every structure check takes:
the wind bands (`add_structure_wind`), the member wind and the pole wind
of the capacity checks (`analysis.rs`), and the line values sent to
OHL-Structure (their angle in OHL-Structure's unchanged convention,
`WindDirection::old_degrees()`: `WindFrom::from_degrees`, `CaseWind::from_deg`).
The wires and strings never take it.

Results of `ohl_loads::structure_loads` (derived, never stored):
`CaseLoads` per load case — `case`, `loads` (`AttachmentLoad` per
structure and point), `failed` (sections and jumpers not solved, in
words) and `missing` (`MissingWire`: `structure`, `kind`
`WireKind::Section`/`Jumper`, `id`, `reason` — one per structure a
section not solved ends at or hangs on, or whose strings hold a jumper
not solved: that structure's loads in that case are **incomplete**;
`CaseLoads::missing_at`, `is_incomplete`) and `structure_wind`
(`BodyWind` of the case), `notes` (version 4: what the case assumed, in
words), `unknown_sets` (2026-11-14: `UnknownCases` — `structure`,
`names`, `none_known` — the structures whose cases (the union of their
groups', `Line::case_sets`) name cases not in the line's load case
library, `unknown_case_sets(line, known)`; the same in every case;
`load_case_set_notes` names, per group, its cases not in the library).
Each structure takes only the cases of its groups: resolved once per
run (`Line::case_sets`) in `structure_loads_each`, `add_structure_wind`,
`add_structure_loads` and `capacity::usage_pass`. `structure_loads_each(line, cables, weather, cases,
known, budget) -> Vec<Result<CaseLoads, String>>` (2026-11-14): each case
on its own — a faulty one fails only itself — the groups' cases checked
against `known`, the names of the whole library (a run of some cases
does not call the others missing); `structure_loads` is it with
`known` = the cases given, collected (the first error fails the
list). `add_structure_loads(results, line, types, sections, weather)`
(2026-11-03): `add_structure_wind` (the bands, by the case's direction,
× local `wind_static` with `use_local`, only for structures taking the
case) and the ice and snow per structure as loads without a point ("ice
on the structure", "snow on the structure"; `analysis::body_weights` on
the model's members with a profile, `pole::pole_ice` on a pole's
shaft). `AttachmentLoad::lever` (`[f64; 3]`, structure axes right,
ahead, up, m; 2026-11-14): from the point to where the load acts — a
**post insulator**'s top (the wire's load) or middle (its own weight and
the wind on it, the line's across the line, the structure's local wind
factor; with its own ice where it gives its `ice_diameter`, 2026-12-26) — a load of its own, keyed apart and
labelled "A1 (post, 1.60 m)"; zero for every other load. The capacity
check sums `lever × factored force` per point, with `couple_factored`
(`capacity::lever_moment`,
`AtPoint::moment`) and hands it on with the force
(`analysis::Factored` = label, force, moment): the structure analysis
puts it at the point's joint where a frame member meets it, else leaves
it out and says **NOT ON THE SAFE SIDE** (as an offset's moment); the
pole check takes it at its point (`ohl_structures_fe::PoleLoad::moment`,
`[f64; 3]`, structure axes, N·m; 2026-11-25 — before, left out and said
NOT ON THE SAFE SIDE): bending and twisting the pole below it, in the
P-Delta model too. No file format changed.
`AttachmentLoad::couple` and `couple_factored` (`[f64; 3]`, structure
axes, N·m; 2026-11-14): a moment of the load's own — the jumpers' moment
on a fixed post's clamp (`JumperShape::end_moments`) at the post's base
with its lever; factored by the largest of the case's three factors;
zero for every other load. Jumper ends where no section ends (every
jumper since 2026-11-14, risers before) put their force on the wire
point's strings' tops, the wire point, or a fixed post's base
with the jumper's own pull whatever `JumperLoads` says (2026-12-29).
What neither the sections nor a jumper's supports have
(`EndLoads::rests`, `EndRest`: jumper, section point, force; 2026-12-27) is
added there and at sections' points, named as the jumper's
(`LoadSource::Jumpers`): of a jumper with an end at what cannot give way
(`ohl_line::post::fixed_clamp`) or where no section ends its own force less its
estimate, solved between the clamps as the structures are drawn
(`EndLoads::sections`, `post::as_drawn`). No file format changed.
`CaseLoads::own_pull` (`ohl_loads::own_pull::OwnPull`, 2026-12-29, an
output only, never stored): per structure and jumper the force the
estimate leaves out at a clamp on strings, from 1 kN on, with the wire's length
and the case (and whether only the strings lack it), why a jumper has no size
(not solved, no real wire by `ohl_loads::implausible`, since 2026-12-30 the
crate `ohl-implausible`, which `ohl-session` and `ohl-server` take too, over its
wire's rated strength), and why the pull in the loads is no real one; `merge`,
`retain`, `own_pull::notes` (the words for the loads or for the strings,
`own_pull::Of`; the first begins with
`own_pull::MISSING`), `own_pull::say` (the same words in every case of a
run). OHL-Structure and OHL-Foundations read them back from the case's
description (`ohl_structure_link::loads_not_safe`).
`CaseLoads::broken_slack` (`ohl_loads::broken_slack::BrokenSlack`,
2026-12-30, an output only, never stored): the sections with a broken wire
of which another span hangs by more than a tenth of its length
(`ohl_implausible::not_looked_at`), each with that span and its structures;
`merge`, `retain`, `at(structure)`, `note` (the words, which begin with
`broken_slack::MARK`; in the case's `notes`). Read back from the
description as `own_pull`.
`AttachmentLoad::pulls_by_set` (`Vec<SetPulls>`: `set`, `back`,
`ahead`; 2026-11-11): the two pulls below per wire set held at the
point, in order of the sets, adding up to them (the same shares; the
envelope of a broken wire in every span keeps each set's with the
component's break). `AttachmentLoad::pull_back` and `pull_ahead` (`[f64; 2]`,
2026-11-10; transverse, longitudinal in the structure's axes, N,
unfactored): the horizontal pull of the point's back and ahead spans,
along each span in plan (`span_pulls`: of `SpanShape::end_pulls` the
part along clamp to clamp; "back" the span before the point in its
section's order, "ahead" the span after; a clamp held from several
structure points shares it equally, `add_span_pulls`; a share of
`local`, not added to it; the envelope of a broken wire in every span
keeps the pulls of the break giving each component); `span_verticals`
(`Vec<SpanVertical>`: `section`, `span` from 0, `vertical` in N down,
`per_metre` the load per metre it was solved with in N/m, the whole
bundle's, `wind` the load case's own wind factor on the span; 2026-12-23): the vertical part of the same end pulls, shared alike, for
the weight span of `capacity` (the envelope: the break's giving the
vertical; the weight span reads every solve of the case,
`CaseLoads::check_variants`); not in the loads
CSV; sent to OHL-Structure as four line quantities.
`AttachmentLoad::broken_span`

(`Option<[usize; 3]>`, 2026-10-25): in a broken-wire case the broken
span (from 1) giving each component (transverse, longitudinal,
vertical) — with `"every"` the envelope's (the largest factored of each
component by size over the spans, sign kept, the line-axes force made
again of them); the loads CSV's column `broken_span` (its last until
2026-11-14, when the three `factored_moment_*` columns — `capacity::
lever_moment`, the lever's and the couple's — were added after it).
`CaseLoads::broken_each` (`Vec<BrokenLoads>`, 2026-10-26): with
`"every"` (more than one span) each break's own loads (`span` from 1,
`loads`), empty otherwise; the finite-element and pole checks take each
and keep the worst (the envelope is no bound of a member force), the
allowable-loads check the envelope. `CaseLoads::each_break()` makes a
case of each break (`<case> (span k broken)`, its `broken.span` that
span), which `ohl_structure_link::placed_values` writes into the
line-values file instead of the envelope. `CaseLoads::parts`
(`Vec<PartLoads {span, source, loads}>`, 2026-12-25; not stored): the same loads by
what they come from (`LoadSource::{Section, Post, Jumpers, Unheld}`; `Unheld`, 2026-12-27: the strings and counterweights in no
solve, in the loads with no `sets` and no `sections`), only while a line of
several parameter sets is computed at calculation level 2 and only at the structures
where several sections can be under different sets; `ohl_loads::each_set` makes the
combinations of them (`states`), keeps the worst (`keep_worst`) and empties them. The usage classification is
`ohl_structures_fe::check::{classify_usage, UsageClass, NEAR_FULL,
usage_order}` (a usage that is not a number: over, ranked above every
other), re-exported by `ohl-structure-link`. The usage
(`ohl_loads::capacity`, `CaseUsage` → `StructureUsage`) carries the
same per structure (`StructureUsage::missing`), names the parameter set
or the combination of sets kept for it (`StructureUsage::under`,
2026-12-26: read by the report *Structure loads*), marks each `Check` from
such loads `incomplete: true`, and `StructureUsage::status()` gives
`UsageStatus::{NotChecked, Incomplete, Approximate, Pass, Over}` —
`Incomplete` whenever a wire is missing, whatever the usage;
`NotChecked` (2026-11-14) whenever `StructureUsage::unknown_cases` is
not empty — cases of its set not in the library: never a pass, its
usage in the cases it takes still shown; a structure whose set names
only such cases is listed in every case, not checked, with the names;
`Approximate` (after that) when a check has `approximate: true` — the
FE check of a model whose tension-only members did not settle
(`ohl_structures_fe::Solution::kept_active`: those members kept active
as trusses; `StructureUsage::is_approximate`, `approximate_text`). The
usage CSV (`usage_csv`, `ohl line --usage-csv`) ends with an
`incomplete` column: `incomplete: section S12 not solved (why); …`,
then `approximate: fe (…)` for an approximate check, then `not
checked: <cases> not in the library` (2026-11-14), empty when none.

### Structure load cases (`[[load_case]]`, `.ohlslc`)

The structure application's recipes
(`apps/structure/ohl-structure-loads`, [crates](structure-app.md)): in a
`.ohls` as `[[load_case]]` (the core keeps them as raw tables,
`StructureType::load_cases`), or on their own in a `.ohlslc` file
(`format = "ohl-structure-load-cases"`, version 5 (2026-12-22): a case's
`pull[]` and `includes_shape`, `lee`, `above` of its body wind (in a `.ohls`
version **41**, `ohl_structures::structures::WIRE_PULLS_VERSION`, raised after
any edit leaving one; an older program refuses the file); 4: `back` and `ahead`
of a case's line forces and the line quantities `pull_back_*`,
`pull_ahead_*` (`LineQuantity::is_span_pull`, 17 quantities in
`LineQuantity::ALL`; in a `.ohls` version **10**,
`ohl_structure_edit::SPAN_SHARES_VERSION`); 3: a case's two parts
`line[]` and `structure`; 2: the line quantities `structure_wind*`; 1
to 3 read too; written at the lowest version the cases need,
`written_version`). In a `.ohls` the parts make the file version **7**
(`ohl_structure_edit::PARTS_VERSION`, raised after any edit leaving a
case with `line` or `structure`, `raise_for_line_pressures`). Full
reference: [Structure load cases](../user-guide/structure-load-cases.md);
spec: [structure-load-cases-spec.md](structure-load-cases-spec.md).

| Item | Fields | Refers to |
|---|---|---|
| `LoadCaseRecipe` (`[[load_case]]`) | `name`, `description` (several lines), `strength`, `line[]`, `structure`, and the older form: `line_case`, `self_weight`, `load[]`; `self_weight_factor()`: `structure.self_weight` when given (the case's `self_weight` must then be 1, checked), else `self_weight` | `line_case` ─► a line result (older loads) |
| `LineForces` (`[[load_case.line]]`, 1. line forces) | `result`, `vertical`, `transverse`, `longitudinal` (factors, default 1, always written), `sets[]` (default every point; a point without a set, when every table of the case names some: one row more, 1001, `bare_points.rs`, 2026-12-27; so has a point none of whose sets the case names, with `LineValues.strings_alone`, 2026-12-28), `off[]` (point labels whose line forces are left out), `back`, `ahead` (f64?, percent ≥ 0, absent = 100; `.ohlslc` 4 / `.ohls` 10, 2026-11-10: the share of the back / ahead spans' solved horizontal pull taken — force(T, L) = sent − (1 − back/100)·pull_back − (1 − ahead/100)·pull_ahead, vertical unchanged, then the factors; `LineForces::span_reductions`, `table::span_share_off`; a load assumption: rows noted "NOT ON THE SAFE SIDE: " + `SPAN_SHARE_ASSUMPTION`; without the pulls from the line the row is "no line value") | `result` ─► a line result name (`PlacedValues::cases`, `<weather> — wind from the left/right`) |
| `WirePull` (`[[load_case.pull]]`, `.ohlslc` 5, 2026-12-22) | `set`, `side` (`back`, `ahead`: by the order of the section's points, `SpanSide`), `share` (0 to 1 or `"50 %"`, default 1), `direction?` (degrees, 0 right, 90 ahead), `by` (design code and clause; empty: the row is said NOT ON THE SAFE SIDE); force(T, L) = sent + Σ(share·R·pull − pull); needs `line[]`, refused beside `back` / `ahead`, a wire twice | a wire end of the line values (`set`, `side`) |
| `OwnLoads` (`[load_case.structure]`, 2. loads on the structure itself) | `self_weight?`, `wind[]`, `ice[]`, `point[]`, `snow[]` (2026-11-03) | — |
| `BodyWindLoad` (`[[load_case.structure.wind]]`) | `from` (`WindFrom`: `left`, `right`, `ahead`, `back`, `ahead_left`, `ahead_right`, `back_left`, `back_right`, or since 2026-11-03 an angle in degrees, `WindFrom::Angle`, written as a number: 0 from the right, 90 from ahead; `from_degrees` gives a name for the eight angles), `pressure` (Pa) **or** `pressure_of` (a line result: its `CaseWind.pressure`, unfactored), `factor`; `.ohlslc` 5 (2026-12-22): `includes_shape` (pressure × the area shown to the wind, no shape, inclination or shielding factor; a pole without its drag), `lee` (0 to 1, default 1), `above?` (`PressureAbove` { `height` m, `pressure` Pa }); `lee` and `above` only with `includes_shape` | `pressure_of` ─► a line result |
| `SnowLoad` (`[[load_case.structure.snow]]`, 2026-11-03) | `load` (Pa, on the plan), `members` (`"all"` or ids), `factor`; rows of source `snow`, `Part::Snow` from 5001; `MemberAreas::plan_area` | member ids |
| `IceLoad` (`[[load_case.structure.ice]]`) | `thickness` (m) + `density` (kg/m³) **or** `load` (N/m); `members` (`"all"`, default, or ids); `factor`. The editor starts a density at `ohl_structure_link::ICE_START_DENSITY` (= `ohl_weather::GLAZE_ICE_DENSITY`, 913; before 2026-12-08, 1); a stored density below `ICE_DENSITY_LOW` (100) is read as it is and said NOT ON THE SAFE SIDE (`IceLoad::density_warning`: load-table row, run notes naming the case) | member ids |
| `PointLoad` (`[[load_case.structure.point]]`) | `value` (N), `direction`, `points` / `sets` / `phases`, `note` | point labels, sets, phases |
| `LoadRecipe` (`[[load_case.load]]`) | what: `what` (`LineQuantity`; `structure_wind`, `structure_wind_factored` — version 2 of `.ohlslc`, 6 of `.ohls` — are pressures on `members`, `LineQuantity::is_pressure`) **or** `value` (N) **or** `pressure` (Pa); how: `line_case`, `factor`, `one_sided`, `side`, `direction` (structure axes); where: `points` (`"all"` or labels), `sets`, `phases`, **or** `members` (`"all"` or ids); `note` | point / wire point labels, sets, phase labels (from the line), member ids of the `.ohls` |

Evaluated (`evaluate`) with `LineValues` (per point: sets, phases; values
per line load case, point or set and quantity) into a `LoadTable`
(rows: `case`, `load`, `at` point/member/joint, `label`, `force`
transverse/longitudinal/vertical down N, `source`
recipe/line/wind/ice/point/typed — the part a row comes from —,
`evaluated`, `missing`, `note`, `area` — a surface load's member area,
m²). Typed values (`Override`) land through
`LoadTable::apply_landing(overrides, typed_cases)` (2026-11-14): those
typed over a row of the table, or of a case of `typed_cases` (an own
load case with no load: made to hold typed values); the others are
returned, not applied — shown apart, moved by the user — never a case of
their own (`LoadTable::apply` still adds them, for the typed values file
itself). Row numbers (`load`) per part, so typed values keep matching
(`ohl_structure_loads::Part`, `PART_BLOCK` = 1000): older loads 1–999,
line forces 1001…, wind 2001…, ice 3001…, point loads 4001…; a point
turned off keeps its row (force 0, note "off"). The self weight has no
rows (the solve puts it on the members × `self_weight_factor()`). The
members' wind, outline and length come through the `MemberAreas` trait
(`member_ids`, `member_wind` → `BodyWind` (`members`, `joints`: the
gusset plates' wind per joint id, rows `at = joint`, `notes`),
`perimeter`, `length`;
default: not known, the rows say why), implemented by
`ohl_structure_link::SectionAreas` with the section library's `[wind]`
factors (`ohl_structures_fe::wind::MemberWindSetup::wind_iced`: iced
members 2 t wider). Started for a placed structure, the structure application puts
the line's forces first (a row per line case and point, source `line`,
no recipe; a line case named as a recipe is "NAME (line)"). The table
is a result, not stored in the structure file (the line's cases can be
stored as `[[load_case]]` of given values, above). Typed
values (`Override`: case, load, at, label, force) are kept by the
structure application beside the structure file as **`<stem>.loads.csv`**
(the table's CSV, typed rows only; the structure on its own) or
**`<stem>.<placed structure>.loads.csv`** (started for a placed
structure, `--structure`), written on Save and read on open
(`ohl_structure_loads::overrides_path`). The placed structure's part of
the name (`ohl_structures::placed_files::file_part`, since 2026-12-24
another one for every id): an id of capitals, digits and `-` as it is,
any other with what is no letter, digit, `-` or `_` as `_`, then `+` and
eight hexadecimal digits of the whole id's FNV-1a hash. The table then
has a column **`structure`** with the id in every row: a file of another
structure is refused. An older file (`_` alone, no column) is read while
there is no new one and it can be of one structure only
(`placed_files::named_alike`); else it is taken for neither, said, and
kept as `<stem>.<PART>.of-two.loads.csv`. **In a project the files of kind
`loads` follow their structure** in its command (`ohl_session::placed_files`):
renamed with it, deleted with it; a new structure takes none. In a project the line
application keeps both in the project as library kind **`loads`** (beside
the structure types in the working folder; only `*.loads.csv`), so the
values typed for a placed structure are stored with it per project line
— no field of the line file. A table read back (CSV) types what it has
beyond the evaluation (`LoadTable::overrides_over`). `[[load]]` is read
as case `model` (joints). CSV of the table (the `area` column optional
when read) and the recipes; XLSX later.

`LineValues` also carries `structure_wind` (`CaseWind` per line case:
`case`, `pressure` Pa, `factor`, `towards` `-x`/`x`, `origin` — empty
when the line's values, else which of the case's own); a load taking a
structure wind is evaluated on its members as a surface load
(pressure × factor for `_factored`, the wind's direction unless the load
gives one, source `line`; `line_pressure`), and
`resolve_line_pressures` writes those pressures into the recipes for a
run (the extension's piece, the pole's wind). OHL-Structure adds, per
line case with a wind on the body, a recipe of the case's name taking
`structure_wind_factored` on all members (`line_wind_recipes`, rows of
source `line`; on a pole, its wind); stored from the line
(`GivenCase::wind`) as a `pressure` on all members.

`ohl-structure-link` fills `LineValues` from `ohl_loads::structure_loads`
(the six force values and the case's `structure_wind`; tensions, wire
wind and ice not yet), solves
table cases on the structure's model (`analyse_cases` → `CaseResult`:
joints with displacements, members with axial force and usage,
reactions, Σ loads and Σ reactions, and `points` — `PointMoment` per
attachment point at an offset: label, the moment r × F of its rows
summed (N·m, structure axes), `applied` (a frame member meets the
joint) or left out with its `note` (2026-10-21); members' sections from
the section library first) and gives the members' areas from the cross-section library
(`SectionAreas`: `Model::projected_area` — the profile's width for the
pressure's direction in the member's y–z plane × length × sin θ; a
member whose section is not in the library has no area).
`analyse_structure` (`RunInput` → `StructureRun`) solves them on an
extension (`Model::from_structure_type_extended`; a case's pressure on
`members = "all"` put on the extension's own members too) and runs the
pole check (`check_pole`, the case's point rows at the points as
written, its horizontal pressures on all members as the wind on the
pole): `StructureRun` holds `extension` and `dz`, run `notes`, the
`sections` used (`SectionUse`: id, material, A, E, f<sub>y</sub>, weight per
metre, members, length), the `pole` (`PoleInfo`) and per case
`StructureCase` (`fe`: `CaseResult`, `pole`: `PoleResult` — usage,
height, moment, capacity, ground and wind moments, P-Delta factor at
that height with `p_delta` (whether computed), wind,
governs, notes; since 2026-12-23 `tilted`: the ground forces leaning as
measured and upright, and on both `settled`: `giving::Settled`, the
movements of the feet on giving ground, rounds and misfit, of
`analyse_structure_on` only); `checks()` gives per check (`members`, `pole`) the
largest usage and its case; since 2026-11-19 (joint details stage 4.6)
`counted_self_weight` (the counted mass entered the self-weight: where
it governs the envelope, or alone) and
`quantities: Option<ohl_bom::structure::StructureBom>` (counted by the
run where every joint is defined; filled for the report by
`ohl_structure_export::report::with_quantities` where the tower has joint
details); since 2026-11-19 (O45 A2) `estimates:
Option<ohl_structure_link::eccentricities::EstimateUse>` (the estimated
eccentricities used: `estimates` — `Estimates { ends: Vec<EstimatedEnd>,
shift_limit, seconds }`, each `EstimatedEnd` member, joint, `source`
(`Source`: `LaidOut`, `Given`, `Estimated`, `UpperBound`), `shift` (m,
signed; an upper bound's size), `towards` (the member its shift is
measured towards; none: the joint's leg), `plate` (a plate's offset out of
the face, m), `why` (an upper bound's) —, `offsets` (ends with an offset
in the model), `sign_free` (ends with an offset of unknown sign, in their
members' own checks; 2026-11-19), `solves` (2; 2 or 3 before the decision of 2026-11-19 on A1), `solve_seconds`). Plain data in memory;
nothing new in any file format.

**Estimated eccentricities** (2026-11-19, O45 A1–A2;
[theory](../theory/estimated-eccentricities.md)): `ohl_structure_link::eccentricities`
— `estimate(text, &EstimateAsk { library, bolts, presets })` runs
`layout_run::plan_relaxed` (the layout's planning, nothing written: a
`LayoutRun` whose outcomes are all `written = false`, the text unchanged)
and reads each joint's `JointPlan` (`ends`; the members left,
`hand_members`, with the new `off_flange: Vec<(member, leg thickness)>` —
a plate in its own plane would be needed — and `hand_hosts: Vec<(member,
host)>` — what it would bolt onto); `offsets(model, &estimates)` →
`Vec<EndOffset { member, end, offset, free, source }>` (`offset` of known
sign; `free` the parts of unknown sign — an upper bound's shift, a plate's
offset — since 2026-11-19, the decision on A1; `e()`) and notes,
`apply` sets them as `Member::offsets` and `Member::free_offsets`;
`envelope(with, without, &estimates)` keeps each member's and plate's
larger usage of the two solves (before: a third solve with the upper
bounds the other way, and `mixed_sign_joints`, both removed);
`option_on` / `set_option` read and write the option in the
layout's record (`estimated_eccentricities = true`, below);
`presets_beside(dir)` reads `Connections/connection-presets.ohlcp`.
Nothing of the estimates is written into any file.

**Joints that do not fit only where assumed** (2026-11-19, the decision D14; [theory](../theory/joint-groups.md#a-joint-that-does-not-fit)):
`ohl_structure_link::PlateUsage::misfit_assumed` (a row that does not fit
only where its placements were assumed — "DOES NOT FIT as assumed — not
detailed", `DOES_NOT_FIT_ASSUMED`; failing, without a usage),
`joints_not_fitting_with(plates) -> BTreeMap<joint, NotFitting { words,
assumed }>` (`assumed`: every part of the joint that does not fit is so;
`joints_not_fitting` keeps its words only), the link's
`joint_groups::placed_given(arrival)` (given: `onto`, gauges, pitch, end
distance or `cut` given at the end or in the member's design data — the
user's or the joint layout's). OHL-Structure:
`results_tab::DOES_NOT_FIT_ASSUMED_COLOUR` (orange). In memory only;
nothing in any file.

**Rows at ends left for a hand detail** (2026-12-09, O44 L34, question 72;
[theory](../theory/joint-groups.md#a-row-at-an-end-left-for-a-hand-detail-question-72)):
`ohl_structure_link::PlateUsage::hand` (the members left for a hand
detail by the layout record's `hand` rows whose default drawing decides
the row; empty: none), set after every case by `analyse_structure`
(`hand_rows::hand_members(structure)`, `hand_rows::mark`; the code
plugin's rows too); `hand_rows::hand_count(cases) -> HandCount { rows,
failing, joints, joints_failing, largest }` and `HandCount::words`;
`CheckSummary::hand` (the `plates` summary's count; its `governs` ends
"— left for a hand detail (P1)" where such a row governs). OHL-Structure:
`results_tab::HAND_COLOUR`, `HAND_HELP`. No usage, misfit or order
changes; in memory only, nothing in any file (the request reply of
`ohl-structure-report --request` unchanged).

**Weight and quantities** (2026-11-19, joint details stage 4.6;
[theory](../theory/structure-weight.md)): `ohl_bom::structure` (core,
plain data, serde `Serialize`): `PartKind` (member, plate, cover, bolt,
weld; `unit()` m, m2, pcs), `Part` (`kind`, `item` — the bill's line —,
`id`, `joint?`, `count`, `quantity`, `mass` (heavy count, kg), `light`
(light count), `automatic`, `estimated`), `BomRow` (per kind and item),
`KindTotal`, `StructureBom::new(structure, parts, undefined, notes)`
(`rows`, `totals`, `mass`, `light`, `members_mass` — the model's
members' steel, the base of `factor()` and `light_factor()` —,
`undefined: Vec<(joint, why)>`, `notes`; `every_joint_defined()`,
`text()`, `csv()`: `kind,item,count,quantity,unit,mass_kg,light_kg,automatic,estimated`
then `total <kind>`, `total`, `undefined`, `note` rows), the rules
`polygon_area`, `plate_mass`, `hole_area`, `fillet_section(a, angle) ->
(heavy, light)`, `bolt_mass_estimate`, `steel_density()` (SIA 261 Table 28,
`STEEL_UNIT_WEIGHT` 78.5 kN/m³), `FILLET_THROAT_MAX` (0.7, SIA 263
6.3.6.3), `FILLET_ANGLE_MAX_DEG` / `MIN` (135° / 45°, assumed). Counted by
`ohl_structure_link::structure_quantities(text, sections, bolts)` from
the joint details (`joint_details_and_model`): members from the model,
bolts per member end with a `[[connection]]` (the joint details' `BoltSet`,
the library's `mass_kg` and `grip`), `PlateDetail`s and `CoverDetail`s
(outline, holes of the ends `bolted_onto` them), the plates' `welds`;
automatic: an end in the layout record's `ends` or `provisional`, a plate
in its `made`. `ExportStructure::quantities` (filled by
`ohl_structure_export::add_quantities`, in `structure()` and OHL-Structure's
File › Export) gives `bill_of_materials.csv` among the CSV tables and the
format `quantities` (`Format::Quantities`, an XLSX workbook:
`quantities::sheets` — "Bill of materials", "Parts", "Not defined",
"Notes"); the report's section `quantities::report_section`.
OHL-Structure: Design › Weight & quantities (`Panel::Quantities`,
`quantities_panel.rs`).

**Line-values file** (`<stem>.<placed structure>.line-values.json`
beside the structure file, `ohl_structure_loads::PlacedValues`, JSON,
`format = "ohl-structure-line-values"`, version 6 to 20; versions 1
to 5 are read too; 20 (2026-12-28) adds `strings_alone` to `values` (and to each of `others`) — `StringsAlone`: `case`, `point`, `force`
(transverse, longitudinal, vertical, N, unfactored), `moment?` (a `PointMoments`): the part of the point's forces that is no wire's, an entry for every point
with values, 0 where nothing hangs; and to each of `points`: `jumpers` (`[[set]]`: of each jumper with a part in the point's forces the sets at this structure whose wires it joins, empty: not known),
`jumper_ends` (`[set]`: those of `sets` no section's wire is on, only a jumper's end), both written only when there are some (`ohl_loads::strings_alone`, kept per case by `ohl_structure_link::strings_alone::Strings`;
`LINE_VALUES_FILE_VERSION_WITHOUT_STRINGS_ALONE` 19) —; 19 (2026-12-26) has `bridged` in the `terrain` of `foundation` in place of `widest` and `widest_at`, which are read and not used —; 18 (2026-12-25) adds `terrain` to `foundation` — `PlacedTerrain`: the line's terrain round the structure
(`ohl_app::stands_on::round`), a square net that looks the way the structure does: `step` (m, 1), `half` (steps to each side, 80),
`apart` (the longest side of its triangles, half of the ground having less, m), `bridged` (where that side is longer than 5 m: `[row, first, last, dm]`, a row of the net, its first
and its last such point and how long; version 19, none: a file of version 18 does not say it),
`rises` (whole cm: the first height above `at`, then how much higher each is than the last one known; row by row from the back, in each from
the left; null: no terrain there), 50 KB to 100 KB a structure in a line file, about 400 KB in a file of its own; none without a terrain where it stands; the slope as a whole alone reads it
(`GroundProfile.relief`, never in a ground's file) (`LINE_VALUES_FILE_VERSION_WITHOUT_TERRAIN` 17) —; 17 (2026-12-24) adds `named_alike` (the ids of the other structures of the type in
the line whose files had this one's name before that day; written only when there are any,
`LINE_VALUES_FILE_VERSION_WITHOUT_ALIKE` 16) —; 16 (2026-12-23) adds `right_deg` to `foundation` (the way the structure's right points,
degrees from east, counter-clockwise: its `orientation_deg`) and `up` to its `surface` (how much higher than
`at` the terrain lies in the structure's middle, m; none: 0), for boreholes with coordinates
(`LINE_VALUES_FILE_VERSION_WITHOUT_DIRECTION` 15) —; 15 (2026-12-23) adds `surface` to `foundation` — `PlacedSurface`:
`slope_deg`, `falls_to_deg` (clockwise from the line ahead), `within`, `off` (m): the plane nearest
to the line's terrain round the structure (`ohl_app::stands_on::surface`), none without a terrain
all round it (`LINE_VALUES_FILE_VERSION_WITHOUT_SURFACE` 14) —; 14 (2026-12-23) adds `foundation` — `PlacedFoundation`:
`type?`, `ground?` (the ids of `Structure.foundation`), `confirmed` (the
ground, for this structure where it stands), `at` (its place, m), `crs?`
(the line's) —, `type`, `ground` empty where the line says none; none at all in a file
of before (`LINE_VALUES_FILE_VERSION_WITHOUT_FOUNDATION` 13); no load, so OHL-Structure
keeps what it calculated when only this changed (`PlacedValues::same_loads`);
13 (2026-12-22, load cases made from the wires at a
structure) adds `wire_ends` — `WireEnd`, one per wire and side, from the
line (`ohl_structure_link::wire_ends`): `section`, `set`, `points` (the
structure's points holding it), `at` (its wire point from the
structure's place: right, ahead, up, m), `side` (`back`, `ahead`: which
share of a line force scales it), `to` (the next structure), `direction`
(right, ahead, a unit vector in plan from its own wire points at rest,
never the route's), `wind_from_right` (the way the across wind from the
right blows on it; a wire whose points run against its alignment has the
other side), `span`, `section_length` (m, in plan), `attachment`
(`suspended`, `dead_ended`, `ending`: dead-ended and no wire end at its
wire point nor over a jumper of the structure goes on), `earth` (no
electrical system on its whole conductor path), `system`, `circuit`,
`phase`, `wire_type`, `subconductors`, `pulls` (per case `[right,
ahead]`, N, the whole bundle, unfactored, a part of the points' forces; a
case its section did not solve in is left out; 0 from a ruling span) or
`no_pulls` (why there are none: two wires leaving one wire point on the
same side share one pull) —, `string_areas` (`StringArea`: `point`,
`area` m², the strings' and posts' wind area per structure point) and
`local_wind` (the placed structure's `wind_static`, when it is not 1);
written at 13 when there is a wire end, else at 12 or lower
(`LINE_VALUES_FILE_VERSION_WITHOUT_WIRE_ENDS`); nothing computes from
them yet; 12 (2026-12-13) adds `legs`; 11 (2026-11-16) adds `feet`; 10 (2026-11-16, calculation level 3 in the structure
loads) adds `levels`, the level each case was solved at (2 rigid or 3,
one per case in the order of `cases`, written only when a case is not
at 2; `PlacedValues::level_of`); 9 (decided 2026-11-15: the two applications tell each
other when attachment points are linked or moved) adds `links`: the
placed structure's own links of its attachment points where they differ
from its type's (`PlacedLink`: `label`, `joint` (none: unlinked),
`offset` (structure axes, m), `unlinked`), from the stored line's own
points of a typed structure (`ohl-app` `link_tool::placed_links`),
written only when there are some (`LINE_VALUES_FILE_VERSION_WITHOUT_LINKS`
8); OHL-Structure says what changed between two readings
(`links_changed`) and solves the placed structure with them over the
type's (`ohl-structure-link` `placed_run::with_placed_links`, through
`ohl_structure_edit::links::link_point` / `unlink_point` on a copy of the
file; one that cannot be applied refuses the run); 8 (2026-11-14, the
post insulators in OHL-Structure) adds
`LineValues::moments` — per case and point with a moment, a
`PointMoments` (`case`, `point`, `from_transverse`, `from_longitudinal`,
`from_vertical`: the moments, structure axes right / ahead / up, N·m,
unfactored, of the force components acting at a fixed post's lever,
`AttachmentLoad::moments_by_component`; `couple`: moments of their own, a
jumper's on a post's clamp), written only when some point has one
(`LINE_VALUES_FILE_VERSION_WITHOUT_MOMENTS` 7); a case's line forces take
`PointMoments::factored(f)` = fT·T + fL·L + fV·V + max(f)·couple
(`LineValues::moment`) into `LoadRow::moment` (structure axes, N·m;
CSV columns `moment_right`, `moment_ahead`, `moment_up`, optional), and
`fe_loads` puts it at the attach joint with `Model::point_load_with`
(applied where a frame meets the joint, else left out with a NOT ON THE
SAFE SIDE note; the pole check says the same). Since 2026-11-14 too the
values are **summed per point** (`ohl_structure_link::line_values`): a
post's base carries a load for its top and one for its own weight and
wind at its middle, and before only the first was read (`LineValues::get`
takes the first row) — a fault, not on the safe side; 7 (2026-11-11, roadmap O22 item 7) adds, at a point
holding more than one wire set, each set's part of the four pull
quantities — `LineValue`s with both `point` and `set`
(`LineValues::get_set`; `AttachmentLoad::pulls_by_set`), which a case's
line forces with `sets` and `back` / `ahead` need to scale some sets'
pulls only; a file without such values is still written at 6
(`PlacedValues::needed_version`, `at_needed_version`), and a point's own
value is the row without a set (`LineValues::get`); 6 (2026-11-10) adds four `LineQuantity` values per point and
case among `values` — `pull_back_transverse`, `pull_back_longitudinal`,
`pull_ahead_transverse`, `pull_ahead_longitudinal` (N, structure axes,
unfactored; `AttachmentLoad::pull_back` / `pull_ahead`; a side without a
span 0; absent in older files) — and `note` may say that the structure
takes no load case in the line; 4 adds `structure_wind` in `values` and in each of `others`;
5 (2026-11-03) adds `library_cases` — the placed structure's set of the
line's load case library as `LoadCaseRecipe`s (line forces with the
case's factors, `self_weight`, body wind from the case's direction with
its pressure × `wind_static` under `use_local`, ice and snow on every
member; `ohl_structure_link::library_recipes`, `placed_values_with`),
its cases' values among `cases` as load cases — and `from_deg` on a
`CaseWind` from an angle): what the line application hands to the structure application
for **Edit…** on a placed structure — `structure` (placed structure id),
`line` (project line, or the line file's name), `structure_type`,
`cases` (the cases the line sends: since 2026-11-15 the cases of the
structure's groups of the load case library, nothing else —
`ohl_structure_link::structure_cases(weather, load_cases)` →
`StructureCases {library, library_weather, local}`,
`structure_case_loads` → `StructureCaseLoads {local, library,
library_weather, library_failed, library_names, under_sets}` (`under_sets`,
2026-12-25: per structure the cases under each other parameter set and combination
of sets, named with them), `placed_values_with`
filtering by `Line::case_sets`; `placed_values(loads, line, structure,
line_name)`; with the line check's Use local conditions ticked every case
takes the local conditions, `StructureCases::with_local`, said in the note
as `With the local conditions …`, `ohl_structure_link::WITH_LOCAL`; from
2026-10-25 to 2026-11-15 also the weather cases ticked in Loads for
structures as unfactored line results, `<name> — wind from the left`,
`<name> (weather case)`, broken-wire results — in older files only, run
as before there and said NOT ON THE SAFE SIDE in OHL-Structure's status
block; before 2026-10-25 the load cases chosen and `weather: <name>`; the library's
cases computed one by one, `ohl_structure_link::StructureCaseLoads::
library_failed` naming those that do not compute, `library_names` every
name),
`sources` (version 2, in the order of `cases`: `load_case` or
`weather_case`, `ohl_structure_loads::CaseSource`; absent in version 1:
every case a load case), `values` (`LineValues`), `others`
(`OtherPlace`: the other placed structures of the type with their
`LineValues`; each also with its `missing`), `note` (why there are no
values: being computed, no load case library —
beginning `no load case file`, `ohl_structure_loads::NO_LOAD_CASE_FILE`;
sections not solved; since 2026-11-15 always its groups,
`Groups: T7 is in A, B — it takes their load cases: …` (or in no group:
every case; `ohl_structure_link::GROUPS`, shown as information); since
2026-11-14, first, `NOT SENT: library case "x" does not compute (why)`
for a case of its set that failed alone,
`ohl_structure_link::NOT_SENT`, and `NOT CHECKED: load case(s) … of
T7's groups not in the line's load case library`; parts separated by
` · `, those beginning `NOT ` shown as warnings), `missing`
(version 3, absent when empty or in older files: per case the sections
and jumpers at this placed structure that did not solve,
`ohl_structure_loads::MissingWire` — `case`, `kind` `"section"` or
`"jumper"`, `id`, `reason`; filled by
`ohl_structure_link::missing_wires` from `CaseLoads::missing`; the
structure application marks those cases incomplete:
`PlacedValues::incomplete(case)` → `incomplete: S12 not solved`).
Derived data, rewritten when the line changes; never stored in the
project.

### Structure report (HTML, members CSV)

Written by `ohl_structure_export::report` (Results › Structure report…
of the structure application, tool `ohl-structure-report`) from a
`StructureRun`; nothing is read back. One HTML page with no external
resource (styles inline, no scripts, images or fonts) and
`<name>.members.csv`: `case,member,axial_n,usage,governs,slack` (N,
tension positive; usage as a share, empty without a capacity), every
member of every case solved by the FE model, the fields as
`MemberResult` gives them.

### Structure request and reply (JSON)

How the command line asks the structure side for results without
depending on its crates (`ohl structure analyse|report`, `crates/ohl-cli/src/structure_app_run.rs`;
answered by `ohl-structure-report --request FILE|-`,
`ohl_structure_export::request`). The tool is found as OHL-Design finds
OHL-Structure: the program `OHL_STRUCTURE_REPORT` names, else
`ohl-structure-report` next to `ohl` (or in the folder above), else on
the `PATH`. Request on the tool's input, reply on its output; the tool's
exit status 0 when `ok`; `ohl`'s is 0 for `passes`, 2 for a run that is no
pass, 1 for one that did not go through (2026-12-21). Each side has its own types; the JSON is the contract
(`apps/structure/ohl-structure-tests/tests/ohl_structure_cli.rs`).

| Request (`ohl-structure-request`, version 1) | |
|---|---|
| `format`, `version` | `"ohl-structure-request"`, 1 (a newer one refused) |
| `action` | `analyse` or `report` |
| `structure` | the `.ohls` file (relative paths: from the working folder) |
| `sections` | cross-section library files or folders (empty: `Sections/` beside the file) |
| `loads` | a load table CSV, or null (the file's own recipes without line values) |
| `extension` | the extension to stand on, or null |
| `cases` | the cases to solve (empty: all; an unknown one is an error) |
| `report` | `report`: the `.html` to write (the members' CSV beside it) |
| `date` | `report`: write today's date |

| Reply (`ohl-structure-reply`, version 1) | |
|---|---|
| `format`, `version` | `"ohl-structure-reply"`, 1 |
| `ok`, `error` | the run went through; else why (the rest empty) |
| `software` | `ohl-structure-report <version>` |
| `structure`, `extension`, `dz` | the structure's id, the extension stood on (null: as written), its `dz` (m) |
| `notes` | what applies to every case (`StructureRun::notes`, sections given twice) |
| `checks` | per check (`members`, `plates`, `pole`): `check`, `usage` (share, null: none or without limit), `case`, `governs`, `failed` ([case, why]), `state` |
| `cases` | per case: `name`, `usage` (largest over its checks; null when not finite), `members` and `pole` (null: no such check): `usage`, `no_limit` (true: it buckles, `usage` then null), `governs`, `error` (null: it ran), `notes`; `state` |
| `state` | of the run (and of each check and case, 2026-12-21; same version, a reader of before does not see it): `state` — `passes`, `not all checked`, `NOT ON THE SAFE SIDE` or `fails`, the worst of its parts (`ohl_structure_link::state`) —, `no_limit` (a usage without limit), `why` (a line for each reason, empty for a pass) |
| `files` | `report`: `report`, `members_csv` (paths); else null |

### Load cases by a design code: kinds, request and reply

The table of every structure without a window (`ohl structure made-cases`,
`crates/ohl-cli/src/made_cases_run.rs`; 2026-12-23), over the same tool and in
the same way as the [structure request](#structure-request-and-reply-json);
the tool knows it by its `format`. Tested in the same file.

| Kinds of the structures (TOML, written for the user to confirm) | |
|---|---|
| `format`, `version`, `plugin` | `"ohl-structure-kinds"`, 1; the plugin it is of (another one is an error) |
| `[[structure]]` | `id`; `structure_type`, `why` (for the reader only); `kind` (a kind of the plugin; an unknown one is an error); `confirmed` (only the user sets it; written `true` where a confirmation still holds); `[structure.proposed_for]` (what it was written for, as `[confirmed]` of the made cases: the kind proposed and the counts of the wires; either different now, and the entry confirms nothing) |

| Request (`ohl-structure-line-request`, version 1) | |
|---|---|
| `line` | the files: `line` (`.ohl.json`), `name`, `cables`, `structures`, `insulators`, `sections` (or null), `weather`, `load_cases`; `local` (with the local conditions) |
| `plugin` | the design code's plugin (its folder) |
| `structures` | those asked for (empty: all; an unknown one is an error) |
| `kinds`, `create` | the kinds file read; make the load cases of those confirmed |
| `run` | run those confirmed |
| `propose`, `csv`, `report`, `date` | files to write (or null); the day written into the report |

| Reply (`ohl-structure-line-reply`, version 1) | |
|---|---|
| `ok`, `error`, `software`, `plugin` | as above; the plugin with its version and code |
| `verdict`, `passes` | the table in one line; every structure checked, none over, nothing marked |
| `rows` | per structure: `structure`, `structure_type`, `kind`, `why`, `confirmed`, `cases` (number, null: none), `cases_state`, `result`, `usage` (share; null: none or `no_limit`), `governing` ([load case, clause, part]), `open` (not checked, not on the safe side) |
| `files` | the made cases to write: `structure`, `path`, `text`. The tool does not write them: into a project they go as one command |
| `written`, `notes` | the files written; what applies to all |
| `time` | of a run: `structures`, `cases`, `estimated`, `took` (s), `bytes` (memory estimated) |

### Foundations (`apps/foundations`, `ohl-foundation-model`, in active development)

[Crates](foundations-app.md), [fields](../user-guide/foundations.md). Three library
kinds of a project: `foundations` (`structures/Foundations/*.ohlfo` in the
working copies) and `grounds` (`structures/Grounds/*.ohlgr`, both 2026-12-23), named by
`Structure.foundation` (above), and `foundation-parts` (`structures/FoundationParts/*.ohlfparts`,
2026-12-24), whose entries the foundations name (`ohl_session::country::named_in`; on the server used
by a structure through its foundation); in `ohl_session::country::REFERENCED_KINDS`, not in
`ENFORCED_KINDS`; `ohl_session::country::FOUNDATION_KINDS` are left out of the desktop's
`Revision` and of the engineering impact: no result of the line reads them. Beside a line
file: in the same folders beside its structure types. Read by `ohl-foundation`
and by OHL-Foundations (`ohl-foundation-app`), which
keeps the paths picked per structure and place in its settings
(`ohl-foundations-panel`, `Settings`: also the last folders and the times of the
last runs), in no file of the line. What is *used* for a structure goes into the
**choice file** beside the structure (`ohl-foundation-choice`, TOML, version 1,
`ohl_foundation_model::choice::Choice`: [its keys and who takes it](foundations-app.md#the-choice-on-its-way-into-the-line)), which OHL-Design takes into `Structure.foundation`
as one edit. OHL-Structure reads both kinds of files to show them (`Seen`). So does OHL-Design
(2026-12-24; `stands_on::Library`): their bodies in 3D unless hidden with the display option `SectionDisplay.hide_foundations` (of the
user's views), the bill of foundations; it keeps nothing of either in a file. OHL-Foundations writes both files too (2026-12-23): only
what was changed, comments and unknown keys kept, a file without all it needs as well
(it does not read then). A `Given<T>` is a value with a unit, or `{ value, origin?,
source? }` (`origin`: `test`, `report`, `records`, `map`, `typical`,
`assumed`; none: its file's).

| File | Format | Rust type |
|---|---|---|
| measured movements of the feet of a structure in no line, `.ohlfm` (TOML, 2026-12-23) | `ohl-foot-movements`, version 1: `structure?`, `since` (`erection` default, `bolting`, `first_survey`), `surveyed_under?` (a load case; none: the own weight), `movements` (as `PlacedValues` has them: `source?`, `date?`, `feet[]`: `joint`, `translation` m, `tilt_deg`), `measured_at[]?` (`joint`, `point` m from the foot's joint: measured on the concrete). Of one structure at its place, no library kind; the path picked is in the program's settings | `ohl_foundation_link::FootMovements` |
| ground at a site, `.ohlgr` (TOML, one profile) | `ohl-ground`, version 1, 2 (2026-12-25) only with `surface`, and 3 (2026-12-29) only with `borders_within`: `id`, `name?`, `origin`, `source?`, `position?` (east, north, height, m), `crs?` (2026-12-23: the position's coordinate system; none: the line's; another than the line's: the distance is not known, `GroundProfile::distance_to`), `slope?` (`Given<Angle>`), `slope_direction?` (`Given<Angle>`, clockwise from the line ahead), `level_beside?` (`Given<Length>`: level ground from the foundation's edge to where it falls away, 2026-12-23; none: the slope starts under it), `level_uphill?` (`Given<Length>`: the same to where it rises uphill, 2026-12-23; none: at once), `surface?` (2026-12-25, for the slope as a whole: `downhill` and `uphill` (how far it goes on at `slope`, above 0) or `points[]` of [along the fall, height], m from the structure's middle, downhill positive, at least two, uphill first; `origin?`, `source?`; level beyond), `not_counted_to?` (`Given<Length>`), `dug_away_to?` (`Given<Length>`: the ground beside a footing counts below it only; none: `not_counted_to`, neither: it does not count), `strength_left?` (`Given<f64>`, above 0 and up to 1: the share of its strength left after a slip, 2026-12-23; none: it has not slipped, or what is left is not known), `borders_within?` (`Given<Length>`, from 0, 2026-12-29: so much higher or lower the layers' borders may lie, for the buckling of micropiles; none: 0.5 m is taken), `site_check?` (`by`, `date`), `water?` (`depth?` or `none_down_to?`, `Given<Length>`; with `depth` its own `slope?`, `slope_direction?`, `Given<Angle>`; `floods`), `[[layer]]` (`name`, `to?`; `Given`, all optional: `slope`, `slope_direction` of its underside (2026-12-23; none: along with the surface, `GroundProfile::under`), `weight`, `weight_saturated`, `friction_angle`, `cohesion`, `undrained_strength`, `stiffness`, `stiffness_upper` (the highest to be expected, not below `stiffness`; for frames, 2026-12-23), `poisson_ratio` (a plain number from 0 to below 0.5, 2026-12-23), `subgrade_at_2m` (at 2 m, growing with the depth) or `subgrade_constant` (the same at every depth), `rock_strength`, `bond_strength` (on a micropile's grout, 2026-12-22)), `[[borehole]]` (2026-12-23, any number; with them no `to`, `slope`, `slope_direction` of a layer and of the water only `floods`): `name`, `at` [right, ahead, m from the structure's middle] or `position` [east, north] in `crs` (all boreholes the same), `surface?` (height, at all or none), `date?`, `origin?`, `source?`, `water?` or `no_water_to?`, `layer[]` (`name` of a `[[layer]]`, in their order, `to`; the lowest: the borehole's end) | `ground::GroundProfile`, `SurfaceAlong`, `Layer`, `Water`, `SiteCheck` |
| foundation type, `.ohlfo` (TOML, one type) | `ohl-foundation`, version 1: `id`, `name?`, `source?`, one of `[embedded]` (`bending_stiffness?[]`: `at`, `value`, the pole's E·I by depth, none: the structure's), `[block]` (`socket?`, `contact?` `cast_against_ground` / `backfilled`), `[footing]` (`contact?`, `anchorage?`, `[footing.fill]?`: `origin`, `source?`, `weight`, `weight_saturated?`, `friction_angle`, the pit's fill, each value with its own `origin?` as in the ground; `pad_carries?` (`false`: the ground under the pad is not counted on, only with piles) and `[[footing.pile]]`, 2026-12-22, rows of micropiles: `name?`, `at[]` (heads from the pad's middle, across and along the line, under the leg ahead on the right, mirrored under the others), `rake?` with `towards?` (clockwise from the line ahead), `length`, `bond_length`, `diameter`, `bar_area` or `bar_diameter`, `bar_yield?`, `casing?` (`diameter`, `wall`, `length`, `yield`, `threaded?`: its pieces screwed together), `elasticity?`, `grout_strength?`, `grout_elasticity?`, `head?` (`fixed`, `hinged`; none: both calculated), `tested?` (`origin`, `source?`, `pull?`, `push?`, `stiffness?`)), `[slab]` (2026-12-23: the fields of `[footing]` without piles, one pad under all legs, a chimney under each); beside `[footing]` `[frame]?` (2026-12-23, beams between the four footings: `width`, `height`, `underside`, `on_ground`, `origin`, `source?`, `elasticity?`, `cracked_share?` (a plain number above 0 to 1), the last two `Given`), `[concrete]?` (`density?`, `class?`, 2026-12-23 `elasticity?` and `strength?`, Pa, `largest_aggregate?`, m, no default). **Version 2** (2026-12-23, written only when one of these is there): `[steel]?` (`density?`, `elasticity?`), in `[footing]` and `[slab]` `stub?` (`section?`, `length?`, `follows?` `leg` / `upright`, `end_plate?`, `cleat[]?`, `bond?`, Pa: none counted on), `base_plate?` (`length?` and `width?` or `diameter?`, `thickness?`, `grout?`, `bolts?`, `shear_key?`; also in `[block]`), `chimney_bars?`, `pad_bars?`, `pile_head_bars?`; `[block]` `bars?`; `[frame]` `bars?` (with `higher?` `along` / `across`: which beams' bars lie over the others' where they meet; none: all at one height); the ends of bars: `head?`, `head_as?` (`bend`, none: the same; `hook`), `bend_radius?`, `lap?` (starter bars) in `chimney_bars` and `bars` of a block (no `lap`), `bent_as?` in the four mats and `bend_radius?` in `pad_bars`, `bent?`, `bent_as?`, `bend_radius?` in the frame's `bars`; strengths as given, Pa: `yield_strength?` in `stub`, its `cleat[]`, `base_plate`, its `bolts` and every table of bars, `tensile_strength?` in `bolts`, `bolt_yield_strength?` and `bolt_tensile_strength?` in `cleat[]`: every value optional | `foundation::FoundationType`, `Frame`, `piles::PileRow`, `steel::{Stub, BasePlate, Cage, PadBars, BeamBars, HeadBars}`; laid out (in no file): `inside::Inside`, `clash::Clash`, `quantities::Quantities` |
| foundation type, **version 3** (2026-12-24, written only when one of these is there) | `ohl-foundation` | names of entries, whose values are laid under those typed before the file is read (`parts::fill`; an own value wins; what was laid in: `FoundationType::taken`, in no file): `entry?` in `[concrete]`, every table of bars, `[[…pile]]` and `base_plate.bolts` (`.ohlfparts`), `bolt?` in `stub.cleat[]` (`.ohlb`), `material?` in `base_plate`, its `shear_key` and `stub.end_plate` (`.ohlsec`). As values too: `tensile_strength?` of bars, `thread_area?` of anchor bolts, m², `bar_outside?`, `bar_inside?`, `bar_tensile?`, `stated_load[]?` of micropiles. `FoundationType::parse` refuses a file with a name, `parse_with(text, &Parts)` reads it | `foundation::FoundationType`, `parts::{Parts, Taken}` |
| foundation type, **version 4** (2026-12-28, written only when one of these is there) | `ohl-foundation` | laps along the bars, both optional, no default: `piece?` (the longest a bar is in one piece, m) and `piece_lap?` (how far two pieces lie beside each other, m) in `pad_bars` of `[footing]` and `[slab]`, `bars` of `[block]` and of `[frame]`; refused in `chimney_bars`. A lap as long as the piece is refused | `laps::Laps`, `FoundationType::laps` |
| foundation type, **version 5** (2026-12-29, written only when it is there) | `ohl-foundation` | `ties?` in `[frame]`: `all`, `along`, `across`, which feet the beams tie (two by two along the line or across it; none: all four). Refused in an older version | `foundation::{TiedFeet, Frame::tied}` |
| library of foundation parts, `.ohlfparts` (TOML, 2026-12-24) | `ohl-foundation-parts`, version 1: `[[concrete]]`, `[[reinforcement]]`, `[[micropile]]`, `[[anchor_bolt]]`, each with `id` (one over the four lists; letters, digits, `-`, `_`, `.`), `name?`, `origin` (`standard`, `maker`, `test`, `typical`, `assumed`, `example`), `source`, `note?` and its values, all optional: `class`, `strength`, `elasticity`, `density`, `largest_aggregate` / `grade`, `yield_strength`, `tensile_strength`, `elasticity`, `density`, `diameters[]` / `drill_diameter`, `bar_area`, `bar_diameter`, `bar_outside`, `bar_inside` (a hollow bar needs its `bar_area`), `bar_yield`, `bar_tensile`, `casing` (`diameter`, `wall`, `yield`, `threaded`), `elasticity`, `grout_strength`, `grout_elasticity`, `stated_load[]` (`what` `yield` / `characteristic` / `permitted`, `pull`, `push`, `condition`, `source`) / `diameter`, `thread_area`, `grade`, `yield_strength`, `tensile_strength`, `elasticity`, `density`, `end`, `end_size`, `end_thickness`. In `FoundationParts/` beside the foundation's file or one folder above; a project's kind `foundation-parts` (`structures/FoundationParts/` in the working copies). A plugin offers entries by a file with this ending in its folder (`ohl_foundation_link::library::of_plugins`), copied into the library when taken, never named directly; so are the program's own of `libraries/start/foundation-parts` and `libraries/foundation-parts` | `parts::{Entry, Library, List}` |
| loads on the foundations (JSON, derived) | `ohl-support-loads`, version 1: `software`, `structure`, `feet[]` (`id`, `position`, m, `diameter?`, m, and `bending_stiffness?`, E·I in N·m², of a pole at its ground line), `cases[]` (`case`, `solve?`: which of several solves, `clause?`: free text, the clause it stands for, given by whoever made it; from load cases a design code made (`ohl_foundation_link::Made`, 2026-12-22) `<code>, <clause>`, and `solve` ends with `under <n> times its loads, divided by <n>` where solved so; `own_factor?` (2026-12-23): the one factor that code put on every load, **taken off** `feet` and `of_weight`; left out: not known which factor is in them, `feet[]` in the same order: `force` N and `moment` N·m **on the foundation**, structure axes; `of_weight?[]`, the same per foot from the structure's own weight alone, with the case's factor on it (2026-12-22; left out: not known); `stands?` (2026-12-24, only of a structure solved on footings that beams tie and that give: what each stood on, per foot true for soft: `settles[]`, `tilts[]`, `shifts[]`, `beams[]` (the ground under the beams' halves at it), and `cracked?` for the beams; the frame has these loads on that ground alone); `incomplete?[]`, `notes?[]`), `failed?[]` (`case`, `why`), `notes?[]` | `loads::SupportLoads`, `CaseLoads`, `StandsOn`, `FootLoad`, `FailedCase` |
| results (JSON, derived, written only) | `ohl-foundation-results`, version 1, SI units: `software`, `structure`, `foundation`, `ground` (ids), `measures[]` (`name`, `symbol`, `value`, `unit`), `under?[]` (2026-12-23, where the ground is not the same under every foot: `foot`, `to[]` per layer (as the one above: not there; null: it goes on), `water?`, `between?` (between which boreholes, in words), `higher`, m), `from_uphill?[]` (2026-12-23, the push of the ground uphill on a slope, in every load case beside the structure's loads: `foot`, `force`, N, `above`, m above the underside, `way` [right, ahead] or null: not given; in a case's `values[]` as `H_g`), `feet[]` (`foot`, `methods[]`: `id`, `title`, `source`, `kind` `failure` / `comparison` / `rotation` / `forces`, `missing[]`, `inputs[]`, `assumptions[]` (`text`, `side` `safe` / `neutral` / `not_safe`), `cases[]` (`case` index, `title`, `clause?`, `demand`, `resistance` [N, N·m], `ratio`, `ratio_without_beside?` (without the ground beside a footing, where `ratio` counts it), `no_resistance`, `open?` (why the method has no answer for this load, what it leaves open; `ratio` is then none), `values[]`, `notes[]`, `head?`: `down`, `force_per_shift`, `force_per_lean`, `moment_per_lean`, the stiffness at the surface, `profile?[]`: `depth`, `shift`, `rotation`, `moment`, `shear` (x, y), `pressure`, `carried?` (the most the ground carries there), both of a pole that bends, for its load case alone, `beams?[]` (2026-12-23, of a frame, in the state with the largest moment): `feet` (two), `length`, `axial`, `twist`, `level_shear`, `stations[]`: `at`, `settles`, `moment`, `shear`, `level`, `presses`), `governing`; `lowest[]` per load case, `governing` [method, case]), `whole?` (a method, the structure with all its footings), `movement?` (2026-12-23, a method, `structure-movement`: how the structure leans on them), `frame?[]` (2026-12-23, methods `frame-forces` and `frame-bearing`; 2026-12-30 of a slab `slab-bending`, kind `forces`: `m+x`, `m+y`, `m−x`, `m−y`, N·m/m, `q`, `v`, N/m, `σ`, Pa, the share that lifts, with bars `σs+x`, `σs+y`, `σs−x`, `σs−y`, `σc`, `τ`, Pa; it governs by the largest of the first four; and with bars and both moduli `slab-bars-ends` and, with a lap given, `slab-bars-laps`: `τ_b`, `τ_b+x`, `τ_b+y`, `τ_b−x`, `τ_b−y`, Pa, `F`, `F_0`, N, `l` or `l_p`, `l_e`, `Ø`, m), `inside?[]` (2026-12-23, with a stub or a base plate: `foot`, `methods[]` of kind `forces`: `hold-pull`, `hold-cone`, `hold-push`, `hold-shear`, and `hold-face` of kind `comparison`; with bars given `section-chimney`, `section-chimney-pressed`, `section-chimney-shear`, `section-block`, `section-block-pressed`, `section-pad-below`, `section-pad-above`, `section-pad-shear`, `section-pad-around`, `section-pad-piles` (a pile through the pad; there without bars too), and in `frame[]` `section-beam`, `section-beam-shear`; the load cases with a foot at its resistance follow the others, their `case` counted on; `along?[]` of a case: `at`, `axial`, `shear`, `moment`, m, N, N·m; the first of a case's `values[]` is the one it governs by; `parts?[]` of a case: `what`, `number`, `pull`, `shear`, N, `pressure?`, Pa, `governs`), `slope?` (2026-12-25, where the slope as a whole was asked for: `stopped?` (why it is not finished: then no F is a result), `missing?[]`, `by_itself`, `feet[]`: `foot`, `beside` (nothing on the body, which takes ground the foot needs), `without` (the structure's loads), `cases[]`; the lowest of the three counts; each an outcome: `body?` (`factor` F, `by_bishop?`, `way`, rad, `feet[]` on it, `near?` (`foot` it slides beside, `edges` of its foundation, m along, `aside`: how far to the right of its middle the body lies, looking the way it slides, m, 2026-12-26), `width`, `base[]` of [along, up], m, `follows?` (a layer), `undrained`, `inclination`, `too_steep?` (that of the forces between the slices is steeper than the ground can carry: how steep the slope is, rad), `crack?`, `steps` (F on the first grid, before and after its last halving), `bishop?`, `beside` (neighbours with and without an answer), `at_edge`), `open?`, `tally` (`bodies`, `unsolved` by reason); `tally`, `same_loads?[]` (`case`, `as_in`: a load case with the loads of one before it, to the last digit, searched once with it), `assumptions[]`, `notes[]`; at each foot also as the method `slope`, whose ratio is 1 / F of the lowest), `notes[]`, `not_calculated[]`, `to_confirm[]`; `checks?[]` (2026-12-22, one per norm plugin asked): `plugin`, `version`, `method`, `title`, `outcome` `kept` / `not_kept` / `not_judged`, `inside?[]` (2026-12-23, the parts inside the concrete it judged, in words), `beside?[]` (those defined and not judged by it), `verdicts[]` (`clause`, `title`, `place`, `situation?`, `case?`, `usage` (1 = 100 %), `no_resistance`, `kept` (none: could not be judged), `demand?`, `limit?`, `unit?`, `words`, `not_safe?`), `not_judged[]`, `not_safe[]`, `situations[]` (`name`, `purpose`, `cases[]`: `case`, `factor`, `weight_factor`, `source?`; `changes[]`: `of`, `what`, `given`, `divided_by`, `taken`, `source`; `rotation_limit?`, `resistance_divide_by`, `not_calculated?`, `notes[]`, `results?` as above) | `ohl_foundation_calc::Results`, `ohl_foundation_link::check::Checked` |
| last results of a line's structures, `*.foundation-results.json` beside the line (JSON, 2026-12-24; derived, kept, in no project) | `ohl-line-foundation-results`, version 4 (2026-12-25: `with_slope`, `slope`; an older one is read, its results are of an older program and do not count): `line`, `results` by structure id: `date`, `program`, `norm?`, `feet_give`, `with_slope?` (the slope as a whole was asked for), `slope?` (it in words, and whether something is wrong with it), `came_to` (`kept`, `not_kept`, `open`, `calculated`, `failed`), `words`, `part`, `case`, `ratio?`, `no_resistance`, `to_settle` (how many different things keep it from passing) with `first?` (the first in short) and `settle?[]` (the first three, with feet, load cases and what to do), `not_safe` (how many are not on the safe side because of this foundation) with `not_safe_first?[]`, `of_methods` (how many its methods leave out whatever they calculate), and `of`: a fingerprint of each part it was worked out from (`loads`, `structure`, `libraries`, `place`, `foundation`: its file and the entries it names, `ground`, `check`, `program`; `named?`, 2026-12-24, of a foundation that names entries: `file` alone and `entries` by list and id, to say which is another one). It counts only while every one is the same; an empty one is never the same | `ohl_foundation_app::line::kept::{Kept, Prints}` |

The loads come from `CaseResult::reaction_solves` (each solve of a case:
`CaseResult::solves`, `SolveReactions`) and, for a pole,
`PoleResult::ground` (`GroundForces`: force and first-order moment at the
ground line, `second_order` with P-Delta and `twist` of the bent pole since 2026-12-24), both of `ohl-structure-link`
(2026-12-22). Solved on a foundation that gives (`Ask::stands`, 2026-12-23) the file
holds each case on firm feet and once more per state of the feet (`solve`: `on giving
feet, soft: a, c`; of footings tied by beams the ends and the worst found per load case, 2026-12-24); a case with a foot at its resistance, or that fails, is once in `failed`
(`<case> (on giving feet)`, `why`). What changed (`stands::OnGiving`) is in no file but the report.

### Safety volumes (`ohl_clearance::safety_volume`, `ohl_io::safety_volume`)

Computed, not stored in the line. `SafetyParams`: `distance`
(`Requirement`), `margin`, `tolerance`, `grouping` (`Wire`, `Circuit`,
`System` — 2026-10-21: the circuits of one electrical system together;
the wires without a system, earthed wires and sections without one, one
volume `NO_SYSTEM` "(no system)"), `circuits` (names; empty: all),
`systems` (system ids; empty: all; `NO_SYSTEM` takes the wires without a
system, left out when not named; `run` reads `none` as it too unless the
line has a system of that id or name, `no_system_key`),
`spans` (section id, span index from 0; empty: all; a jumper kept when
its first two `ends` are ends of spans taken), `parse_span`
(`SECTION:N`, N from 1),
`system_of` (section id or `jumper:<id>` → system id and name, filled by
`run` from the line, `system_map`; a volume per system is named after
the system and its `circuit` lists its circuits); `WindMode` (`None`, `Steps`, `Arc`, `Both`) with `WindSteps`
gives the positions (`positions::solve_positions`, with
`PositionOptions::jumpers` since 2026-10-21: a volume's `sections` then
names its jumpers, `jumper:<id>`, too; `WindSteps::band_margin` the
spans' bands' margin, `WindSteps::jumper_band_margin` the jumpers'
(2026-10-21), `wind_text` the wind in words with both
(`BandMargins`) — the exports' `Description::wind`). `SafetyVolumes`:
`volumes`, `cases`, `positions`, `notes`; each `SafetyVolume`: `name`,
`circuit`, `phases`, `sections`, `kv`, `distance`, `margin`, `outer`,
`positions`, `arc_error`, `arc_error_median`, `allowance`, `stats`
(`MeshStats`: cell, level, evaluations, cells, vertex range), `simplified`
(`SimplifyStats`), `mesh` (`Mesh`: `vertices` in the line's coordinates,
`triangles` counter-clockwise from outside, closed), `seconds`, `timings`.
Files (`ohl_io::safety_volume::write`, `Format` `dxf`, `ifc`, `kml`,
`kmz`; `Description`: line, crs, distance, wind, date): DXF R12 `3DFACE`s
by layer `SAFETY_<name>` + `.prj` (WKT from `ohl_crs::Crs::wkt`, EPSG
systems); IFC4 `IfcSpatialZone` (since 2026-10-21; before, an
`IfcBuildingElementProxy`): Name, Description, ObjectType `SafetyVolume`,
placement relative to the site, LongName, PredefinedType `.USERDEFINED.`,
referenced in the `IfcSite` by one `IfcRelReferencedInSpatialStructure`
(the site aggregated in the `IfcProject`), with an
`IfcTriangulatedFaceSet` relative to a whole-metre origin, `IfcMapConversion` (eastings, northings, orthogonal
height of that origin; x axis 1, 0; scale 1) to an `IfcProjectedCRS`
(name `EPSG:<code>`), property set `OHL_SafetyVolume`; KML placemarks of a
`MultiGeometry` of polygons (WGS84, absolute heights kept), `ExtendedData`
with the same properties.

### Structure exports (IFC, SAF, CSV)

Written by `apps/structure/ohl-structure-export` (File › Export of the
structure application, tool `ohl-structure-export`); nothing is read
back. `ohl_structure_link::export_structure` turns a level 3 `.ohls`
(through the FE `Model`), the cross-section library and a `LoadTable` into
plain data, `ExportStructure`: `nodes` (`id`, `point`, `fixed[6]`,
`spring[6]`), `materials` (E, G, density, yield), `sections` (`shape`
from the library or none for a `[[section]]` table, A, Iy, Iz, It, Wpl,
the centroid's offset from the outline box), `members` (joint and
section indices, kind, local axes `[x, y, z]` as the FE model takes
them, length, k, pretension) and `load_cases` (`self_weight` factor,
loads at a joint, at a point along a member (not made from attachment points any more: they are on joints), or uniform per metre along
one; structure axes, z up); `connections` and `plates` as the file gives
them. `ohl_structure_link::export_joints` (2026-11-02; the tool's
`ohl_structure_export::structure` calls it, with the bolt library) adds,
for a file with `[[connection]]` or `[[plate]]` only, what
`joint_details` works out: `bolts` (`ExportBolt`: joint, member, end,
`point` on the face between the two parts clamped, `axis` towards the
head, diameter, hole, grade, library bolt, `grip` [leg, onto], `sizes`
[across the flats, head, nut] from the library or `BOLT_DRAWN`,
`beyond`; `length()` under the head), `joint_plates` (`ExportPlate`:
id, joint, thickness, material, `outline` (a face), `normal` through
the thickness, `outline_given`, members) and `body_offsets` (per member,
its solid's shift: the joint view's seat when its bolted ends agree,
else none; empty for a file without connections). A load of a case
(`ExportLoad`): label, place, force and since 2026-12-25 `moment`
(`[f64; 3]`, N·m, about the structure's axes, right-handed: what an
attachment point's offset and a fixed post insulator put on the joint, as
the run applies it; [structure exports](structure-exports.md#moments-on-the-joints)). IFC4 and IFC2x3 write
them as `IfcElementAssembly` per joint aggregating `IfcMechanicalFastener`
and `IfcPlate` ([structure exports](structure-exports.md#bolts-and-gusset-plates)). Formats: IFC4 (members and the structural
analysis model), IFC2x3 Coordination View 2.0 (members only, for
programs that read that view; its owner history's `IfcPerson` has the
family name `Unknown`, as the schema's rule WR1 needs a name), SAF 2.2.0
xlsx, CSV tables, and the bill of materials (`Format::Quantities`, xlsx;
`bill_of_materials.csv` among the CSV tables — the weight and quantities
above). Mapping and what is lost:
[Structure exports](structure-exports.md); checks with free tools
(`tools/check_structure_exports.py`) and sample files
(`examples/exports/`, made from the invented `every-profile.ohls` and
`joint-moments.ohls`; a test
keeps them equal to what the exporter writes):
[Structure exports › Checks with free tools](structure-exports.md#checks-with-free-tools).

## Where data lives

### Files

| Store | Format | Content | Reference |
|---|---|---|---|
| Line file `*.ohl.json` | JSON, `ohl_line::Line` (serde; unknown fields refused) | one line | [Line files](../user-guide/line-file.md) |
| OHL XML | XML, namespace `urn:openohl:ohl-line:1`, schema `docs/schema/ohl-line.xsd` | the same content as the line file, lossless round trip (`crates/ohl-io/src/ohlxml.rs`): objects are elements, plain values attributes named like the JSON keys, points `x`/`y`/`z` attributes | [OHL XML schema](../schema/ohl-line.md) |
| Project file `*.ohl` | SQLite (ADR-0004), session schema 10 | project lines, operation log, users, libraries, versions and reviews, edit rights, spatial index, surfaces, point clouds, backgrounds, settings | [below](#project-file-tables-cratesohl-session), [Project files](../user-guide/project.md) |
| Libraries | TOML directories | see above | — |
| Plugin settings `settings.toml` (in the user's plugin folder, the line application's data folder `plugins/` — storage id "OLS CAD", kept from before OpenOHL) | TOML, `ohl_plugins::PluginSettings` (unknown fields refused) | `folders` (plugin folders used in place), `disabled` (plugin names turned off), since 2026-10-26 `allowed` (`[allowed."name@version"]`: `unsandboxed = true` for a Python plugin, `seconds`, `memory-mib` for a WebAssembly plugin's larger limits — what the user allowed in the plugin manager, `ohl_plugins::Consent`; written only when something is allowed, so a file without it reads as before); read and written by `ohl-design` and `ohl-structure` alike |
| Server certificate `FILE.tls` (beside the server key file `FILE`, of a project's and a network's server; 2026-12-25) | PEM text: the self-signed certificate and its private key (PKCS #8), mode 0600, made when missing, never replaced (a damaged one is refused); its names are those of the start that made it | the fingerprint in every invitation is the SHA-256 of this certificate (DER) | [Server mode](../user-guide/server.md#invitations) |
| OHL-Server's folder of a hosted network `networks/DATABASE[-HOST][-PORT]/` (in the app's settings folder, mode 0700; 2026-12-25) | `server-key`, `server-key.tls` and `backups/`, for a host form that names no others; the form itself is in the app's settings under `host-form` (JSON, a connection string that holds a password left out) | — | [Host mode](../user-guide/ohl-server.md#host-mode) |
| Server key file (`ohl serve --keys FILE`; with `--code` alone `PROJECT.ohl.server-key` beside the project; 2026-10-26) | text, 64 hexadecimal digits (the 256-bit key of the personal invitations), mode 0600, made when missing | personal access code = HMAC-SHA-256(key, `user:NAME`), first 16 bytes in hexadecimal; the general code stays the first 6 bytes of SHA-256(secret, `\n*`) | [Server mode](../user-guide/server.md#invitations) | [Writing plugins](plugins.md#where-plugins-are-found-and-the-shared-settings) |
| Jumper cut lengths `jumper-cuts.bin` (in OpenOHL's folder in the system's cache folder, one per user and computer; 2026-12-16) | binary (`ohl_io::cut_file`): `OHLCUTS2`, what made it as text and a line end (program version, the code id — the SHA-256 of the program's own file, `OHL_CODE_ID` in the environment instead — since 2026-12-20, `ohl_line::jumper::CUT_METHOD`, processor, system, a fingerprint of what the system's sine, logarithm and the like give), then per length 24 bytes, little-endian (the key's two 64-bit words — the first 128 bits of the SHA-256 of the jumper's design text, big-endian words, since 2026-12-20, `CUT_METHOD` 4; before, FNV-1a 128: files of method 3 not read, made again —, the length in m as a 64-bit float, negative where a wire cut to it turns over into another shape, since 2026-12-17), the ones used last first, and a checksum of all before it (64 hexadecimal digits, SHA-256, since 2026-12-20; before: `OHLCUTS1`, 32 digits of `ohl_line::reference::StableHash`, not read) | a cache: the cut lengths of jumpers given by their sag, at most 250 000 (6 MB); anything that does not match is not read and the lengths worked out again (a program built from other code too); written beside itself and renamed into place; may be deleted at any time | [Calculation options](../user-guide/calculation-options.md#the-jumpers-cut-lengths-kept-between-runs) |
| Pieces of grounds made from LiDAR points `grounds/KEY.ground` (beside `jumper-cuts.bin`; 2026-12-17) | binary (`ohl_io::ground_file`), one file per piece of 1 024 m, little-endian: `OHLGRND2`; four 64-bit integers (points, those of them lying in the piece, triangles, circles); 32 bytes, the SHA-256 of the fingerprints of the squares the circles reach; the points (x, y, z, 64-bit floats), those in the piece first; the triangles (three 32-bit indices); the circles that had points asked for beyond the border (x, y, radius, 64-bit floats); SHA-256 of all before it. KEY: SHA-256 of the fingerprints of the squares of LiDAR points within the border (`ohl_pointcloud::squares`: the stored blocks and the corridor near them), the piece's place, the cell, the longest side, the program's version and code id (the SHA-256 of the program's own file, since 2026-12-20) and the method's (2), the processor and system | a cache, at most 10 GB: a ground is the lowest point of each cell in the corridor and their triangles ([The ground in pieces](../theory/terrain.md#the-ground-in-pieces)); anything that does not match is made again; written beside itself and renamed into place; may be deleted at any time. Files of the layout before (`OHLGRND1`, whole grounds) are not read and go first | [Calculation options](../user-guide/calculation-options.md#the-grounds-made-from-lidar-points-kept) |
| Terrain background of a network's server `NAME.ohlbg` (`ohl network background import`, or OHL-Server's window; 2026-12-27) | an SQLite file of its own: `height_model`, `height_tile`, `photo_model`, `photo_tile`, `photo_file`, `photo_todo`, `background_credit` (as in a project file, below) | read by views only, never by a check; handed out by the network's server (read-only; [Protocol 5](#pieces-of-large-data-protocol-5)); not in the database's backups; made again from the pictures | [The terrain background](../user-guide/server-background.md) |
| Tiles of servers' backgrounds kept by OHL-Design `server-tiles/tiles-1.db` (in OpenOHL's folder in the system's cache folder, the folder 0700, the files 0600; 2026-12-27) | an SQLite file of its own (`ohl_background::cache`, application id `OHLT`): `owner` (the server's certificate fingerprint, the user), `tile_set` (its kind, name, grid as JSON, when it was last told), `tile` (set, level, x, y → SHA-256, when it was last used, the bytes as the server sent them), `export` (an offline export's own revision → owner and area) | photos and heights; read by views only, never by a check; a tile is drawn once the server said in this session that it is the right one, without a server only in a noted export; bytes checked against their digest when read; "none" deletes the tile and all below it, tried again until it goes, nothing of it handed out meanwhile; at each connection the sharp squares an export could show are asked about; tiles of a set the server replaced (`gone`) are deleted in steps; at most 5 GB, least recently used out first; damaged or foreign: put aside as `tiles-1.aside` and made anew; may be deleted at any time | [In OHL-Design](../user-guide/server-background.md#in-ohl-design) |

### Project file tables (`crates/ohl-session`)

A project file (`.ohl`) is **one SQLite database** (ADR-0004). Three
crates open the same file, and each makes the tables it needs when they
are missing (`CREATE TABLE IF NOT EXISTS`):

| Opened by | Its tables | Schema number |
|---|---|---|
| `ohl_session::Session::open` | `ols_meta`, `session_user`, `model_object`, `oplog`, `spatial_index`, `surface`, `vc_blob`, `vc_revision`, `vc_ref`, `edit_grant`, `vc_review`, `vc_review_note`, `vc_change`, `vc_route_revision`, `vc_route_ref`, `vc_snapshot` | `ols_meta` `session_schema` = `8` (`ohl_session::SCHEMA_VERSION`) |
| `ohl_pointcloud::Store::open` | `pointcloud`, `pointcloud_source`, `pointcloud_block`, `pointcloud_lod` (and `ols_meta`, if missing); the index of the blocks in a store without blocks (2026-12-18; an older file's by `Store::index_blocks` at its first opening in OHL-Design); `pointcloud_note` made by the first note kept (2026-12-07); `pointcloud_withheld` made by the first point withheld (2026-12-13); `pointcloud_digest` and its triggers made by the first digest of a block kept (2026-12-19, `ohl_pointcloud::squares`); `pointcloud_importing` made by the first import (2026-12-28) | `ols_meta` `pointcloud_schema` = `2` |
| `ohl_background::Store::open` | `background_image`, `background_tile`, `background_drawing`, `background_layer` (2026-10-25) | none (tables only added) |
| `ohl_background::height::HeightStore::open` | `height_model`, `height_tile` (2026-12-15); `height_tile_import` only while an import runs | none (tables only added) |
| `ohl_background::photo::PhotoStore::open` | `photo_model`, `photo_tile`, `photo_file`, `photo_todo`, `background_credit` (2026-12-27); so far only in a server's background file | none (tables only added) |

The file is kept in SQLite's WAL journal mode: while a program has it
open, `project.ohl-wal` and `project.ohl-shm` lie next to it and hold the
latest changes. `Session::checkpoint` writes them into the file itself;
`Session::copy_to` (`VACUUM INTO`) writes a consistent copy;
`Session::copy_for_others` (what a client joining a server gets, since
2026-10-26) is that copy with the settings holding an absolute path of
this computer cut to the file name. Every connection to a project file
(`ohl_project_file::take`: the model's, the point clouds', the images')
runs with `trusted_schema` off, SQLite's defensive mode on (2026-10-26)
and views off, and a file that defines a view, a virtual table, a
generated column or a trigger other than the three of the blocks' digests
is refused; plain tables a build does not know are left alone (2026-12-24;
nothing in the file changes). Copy a project only when no program has
it open, or with SQLite's own backup.

```text
  ols_meta  ── session_schema, pointcloud_schema, grid_size, vc_head,
               routes_alignments, alignment_points, setting.<key> …
  session_user (name → role)          edit_grant (who may edit what)

  vc_ref ── one row per project line (kind 'branch') or tag ('tag')
    │  name ─────────────┬───────────────────────┬──────────────────────┐
    │  revision ──┐      │                       │                      │
    │  base ──────┤      ▼                       ▼                      ▼
    │             │  model_object.line       oplog.line        spatial_index.line
    │             │  (kind, id) → JSON      seq, user, command, (kind, id) → bounds,
    │             │  ord, version, gone     inverse, objects,   home tile
    │             │                         sections, undoes…
    │             ▼
    │        vc_revision (id = SHA-256) ── parents [ids], tree ──► vc_blob (hash → zstd text)
    │             │  seq: the oplog entry it was made after          ▲
    │             └───────────────────────────────────────────────── tree lists objects and
    │                                                                 library files by hash
    └── vc_review (branch → target, revision) ──► vc_review_note (verdicts, comments)

  Shared by every project line (not in revisions, not logged except change_points):
  surface (TINs) · pointcloud ─► pointcloud_source, pointcloud_block ─► pointcloud_lod
  background_image ─► background_tile · background_drawing
```

**Merging** (`ohl_session::versions`, no table of its own; 2026-11-10):
a merge is worked out as a `MergePlan` (`base`: a latest common ancestor,
`Session::merge_bases`; `conflicts`; `notes`, e.g. a history that
crosses) and settled by `Choices` (`Conflict::key` → `Side`: `ours`,
`theirs`, or `both` where `Conflict::keep_both` names the id the other
side's object takes — an object each side made under one id).
`versions::keep_both` gives the few objects renamed as a `Patch` laid over
the other side's state by `merge_states_with` (no state is copied);
`rename_references` is the rename command's rule, shared. `Session::unit`
runs a merge, a revert and Bring in as one unit of work (an SQLite
savepoint; `Step` is a write step that nests in it); the file's schema is
unchanged (still 6), and `both` is a new value of a choice sent to a
server (`ohl-server`), which older servers refuse.

**The store** (2026-11-18, [ADR-0013](../adr/0013-country-server.md),
phase 2): the session reaches the file only through
`ohl_session::store::Store`, an interface in its own words (objects, log,
spatial index, versions, grants and reviews, surfaces, settings, steps);
`store/sqlite.rs` (`SqliteStore`) holds every statement and the upgrades
below, moved from the session's modules unchanged. Nothing of the file
changed: files written before and after give the same `sqlite3 .dump`
(times aside). A PostgreSQL store for a country server is to come
(phase 4). The point-cloud and background stores still open the file
themselves.

#### Opening a file: schema checks and upgrades

`Session::open` (every program that opens a project to write it:
`ohl-design`, `ohl-structure`, the `ohl project …` commands that change it,
the server) does, in this order:

1. A file whose `session_schema` is higher than 10 (or not a number) is
   **refused before anything in it changes**.
2. `PRAGMA journal_mode = WAL`; `ols_meta`, `session_user`, `model_object`
   and `oplog` made when missing.
3. Older files only (they have `ols_meta`): the upgrade steps that come
   before the other tables — `oplog.note` added (schema 1, before its
   first release); schema 2 → 3 (`lines::migrate`): `model_object` copied
   into a new table with the `line` column (every row `main`), `oplog.line`
   added (`main`), an old `spatial_index` without `line` dropped (it is
   built again); schema 6 (`lines::migrate_tombstones`):
   `model_object.gone` added (0 for every row).
4. `spatial_index`, `surface`, the `vc_*` tables (the route histories'
   too, schema 8) and the edit grant and review tables made when missing; older files: `vc_ref.description`
   (within schema 3) and `vc_ref.base` (schema 6) added
   (`lines::migrate_descriptions`).
5. `grid_size` written when missing (256 m, `Grid::DEFAULT_SIZE`; fixed
   for the project from then on).
6. `session_schema` written (a new file) or raised to 10 (an older one;
   10 since 2026-12-12: a surface may keep its survey points).
   From then on **an older program refuses the file**, whatever was done
   in it.
7. `versions::init`: the branch `main` and `vc_head` = `branch:main` when
   missing.
8. Schema 4 (`migrate_library_files`): the rows of the old
   `library_file` table copied as `library` objects into every project
   line, the table dropped.
9. The objects read; projects from before routes and alignment points
   are converted once (rows rewritten in place, not logged; the keys
   `routes_alignments` and `alignment_points` say it is done); frozen
   lines of schema 2 (`line_snapshot`) made editable lines, the table
   dropped; branches of schema 2 without a working state get their
   revision as base.
10. Schema 8 (`Session::sync_route_histories`, O17's *Versions per
   route*, R1): every revision without a change in `vc_change` (an older
   project's whole history, revisions a bundle brought in) gets its
   **route histories derived**, parents first, in one unit of work — the
   same rows a commit makes ([below](#route-histories-schema-8-2026-12-11));
   the routes' mains set to the line's `main`; every tag of the whole
   line given a tag of its name on each route and a snapshot. A
   read-only opening of an older file does it in the copy in memory.

Each step looks for what it changes (a column, a table), so a file of an
in-between build is upgraded too and a step already done does nothing.

**Read-only opening** (`Session::open_read_only`, decided 2026-11-15): the
command-line commands that only read or compute (`ohl line FILE.ohl` and
every other command taking a project as its line — `load_line`, the
project's libraries, its surfaces and field plans —, `ohl project export`,
`log`, `tiles`, `query`, `history`, `status`, `diff`, `ohl surface list`
and `export`) open the file with `SQLITE_OPEN_READ_ONLY`: no journal mode
set (step 2's `PRAGMA` left out), nothing made or written — the file's
bytes and modification time stay as they were. A file no program has open
(no `-wal` beside it) is opened as `immutable` (no locks, so no `-wal` or
`-shm` made beside it; a program opening it for writing meanwhile is not
seen); one open elsewhere is read through its write-ahead log, as a reader
beside the program writing it. A file that needs something written before
it can be read (an older build's: any step above that writes) is copied
into memory and opened there with every step, the file untouched: table by
table, all but the LiDAR points (`ohl_pointcloud::POINT_TABLES`:
`pointcloud_block`, `pointcloud_lod`, `pointcloud_digest`,
`pointcloud_withheld`; since 2026-12-30, before the whole file with SQLite's
backup) and the tiles of its background images and height model
(`ohl_project_file::TILE_TABLES`: `background_tile`, `height_tile`,
`height_tile_import`, `photo_tile`; since 2027-01-01). Whatever shows or prints
a background reads it from the file itself. The clouds are listed in the copy (`pointcloud`); to change points in
it, or to ask whether they are there, is refused with the way out. The points
themselves are read from the file. A command that writes fails on a read-only session (SQLite's
"attempt to write a readonly database"); the commands that write
(`import`, `apply`, `undo`, `redo`, `user`, the version-control commands
that change it, `ohl surface import`, `rename`, `delete`, writing tensions
back, …) keep `Session::open`.
**The points read-only** (`ohl_pointcloud::Store::open_read_only`,
2026-12-30: `ohl line`, its rules and its drawings' points, `ohl thermal`, and
the count of withheld points everywhere; since 2026-12-31 also `ohl zones`,
`electrical`, `spot`, `report`, the analyses of the points, `ohl pointcloud
info`, `export` and `dedup --report-only`, and the points of `ohl project tiles`): the same
opening. No table and no index is made: one that an older file lacks is an
empty temporary table of the connection
(`ohl_project_file::empty_where_missing`).
A file read as `immutable` is compared before and after each reading by its
size and modification time, and the cloud by its mark on a fresh connection:
where another program wrote in between, the reading is refused (`NOT CHECKED:
… run again`). The desktop application, the imports and the other `ohl
pointcloud` commands open with `Store::open`, which writes.
**The backgrounds read-only** (`ohl_background::Store::open_read_only` and
`Mosaic::open_read_only`, 2026-12-31: the sheets of the command line and the
drawings under a field plan's cut): the same. An orthophoto's tiles are read
as the sheets need them, so the file is compared once they are written.
Upgrading rewrites no object of a line: schema 5 and 6 add nothing to
convert. `ohl_pointcloud::Store::open` refuses a `pointcloud_schema`
above 2; a file of version 1 is read as it is and gets its levels of
detail with `ohl pointcloud octree` (the version is then raised to 2).

#### The tables, column by column

As made by the code (types as SQLite takes them; `time` columns are UTC
text, `strftime('%Y-%m-%dT%H:%M:%fZ')`, the point-cloud and background
ones `datetime('now')`):

```sql
-- ohl-session, all made by store/sqlite.rs (SqliteStore::prepare)
ols_meta      (key TEXT PRIMARY KEY, value TEXT NOT NULL)
session_user  (name TEXT PRIMARY KEY, role TEXT NOT NULL)            -- viewer | designer | admin
model_object  (line TEXT NOT NULL DEFAULT 'main', kind TEXT NOT NULL, id TEXT NOT NULL,
               ord INTEGER NOT NULL, version INTEGER NOT NULL, json TEXT NOT NULL,
               gone INTEGER NOT NULL DEFAULT 0,                      -- 0 object, 1 tombstone, 2 place
               PRIMARY KEY (line, kind, id))
oplog         (seq INTEGER PRIMARY KEY, time TEXT NOT NULL, user TEXT NOT NULL,
               kind TEXT NOT NULL, command TEXT NOT NULL, inverse TEXT NOT NULL,
               objects TEXT NOT NULL, sections TEXT NOT NULL,
               undoes INTEGER, undone_by INTEGER, note TEXT,
               line TEXT NOT NULL DEFAULT 'main')
-- spatial index (store/sqlite.rs, SPATIAL_SCHEMA)
spatial_index (line TEXT NOT NULL DEFAULT 'main', kind TEXT NOT NULL, id TEXT NOT NULL,
               level INTEGER NOT NULL, tx INTEGER NOT NULL, ty INTEGER NOT NULL,
               xmin REAL NOT NULL, ymin REAL NOT NULL, xmax REAL NOT NULL, ymax REAL NOT NULL,
               PRIMARY KEY (line, kind, id))
INDEX spatial_tile ON spatial_index (line, level, tx, ty)
-- surfaces (SURFACES_SCHEMA)
surface       (name TEXT PRIMARY KEY, time TEXT NOT NULL, user TEXT NOT NULL, source TEXT NOT NULL,
               points INTEGER NOT NULL, triangles INTEGER NOT NULL,
               bounds TEXT NOT NULL, data BLOB NOT NULL)
-- versions (VERSIONS_SCHEMA)
vc_blob       (hash TEXT PRIMARY KEY, data BLOB NOT NULL)
vc_revision   (id TEXT PRIMARY KEY, parents TEXT NOT NULL, author TEXT NOT NULL, time TEXT NOT NULL,
               message TEXT NOT NULL, tree TEXT NOT NULL, seq INTEGER NOT NULL)
vc_ref        (name TEXT PRIMARY KEY, kind TEXT NOT NULL, revision TEXT,
               protected INTEGER NOT NULL DEFAULT 0, user TEXT NOT NULL, time TEXT NOT NULL,
               note TEXT NOT NULL DEFAULT '', description TEXT NOT NULL DEFAULT '', base TEXT)
-- grants and reviews (COLLAB_SCHEMA)
edit_grant    (id INTEGER PRIMARY KEY, subject TEXT NOT NULL, kinds TEXT NOT NULL,
               objects TEXT NOT NULL, area TEXT, user TEXT NOT NULL, time TEXT NOT NULL,
               note TEXT NOT NULL DEFAULT '')
vc_review     (id INTEGER PRIMARY KEY, branch TEXT NOT NULL, target TEXT NOT NULL,
               revision TEXT NOT NULL, author TEXT NOT NULL, time TEXT NOT NULL,
               note TEXT NOT NULL, reviewers TEXT NOT NULL, state TEXT NOT NULL)
vc_review_note(seq INTEGER PRIMARY KEY, review INTEGER NOT NULL, user TEXT NOT NULL,
               time TEXT NOT NULL, verdict TEXT NOT NULL, comment TEXT NOT NULL)
-- route histories (ROUTES_SCHEMA, session schema 8)
vc_change     (id TEXT PRIMARY KEY, revision TEXT NOT NULL UNIQUE, kind TEXT NOT NULL,
               author TEXT NOT NULL, time TEXT NOT NULL, message TEXT NOT NULL,
               seq INTEGER NOT NULL)
vc_route_revision (id TEXT PRIMARY KEY, route TEXT NOT NULL, parents TEXT NOT NULL,
               tree TEXT NOT NULL, change TEXT NOT NULL)
INDEX vc_route_revision_change ON vc_route_revision (change)
INDEX vc_route_revision_route ON vc_route_revision (route)
vc_route_ref  (route TEXT NOT NULL, name TEXT NOT NULL, kind TEXT NOT NULL,
               revision TEXT NOT NULL, user TEXT NOT NULL, time TEXT NOT NULL,
               note TEXT NOT NULL DEFAULT '', PRIMARY KEY (route, name))
vc_snapshot   (name TEXT PRIMARY KEY, id TEXT NOT NULL, routes TEXT NOT NULL, revision TEXT,
               user TEXT NOT NULL, time TEXT NOT NULL, note TEXT NOT NULL DEFAULT '')
-- ohl-pointcloud
pointcloud        (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, crs TEXT NOT NULL DEFAULT '',
                   scale REAL NOT NULL, chunk_size REAL NOT NULL, class_scheme TEXT,
                   points INTEGER NOT NULL DEFAULT 0,
                   xmin REAL, ymin REAL, zmin REAL, xmax REAL, ymax REAL, zmax REAL, created TEXT)
pointcloud_source (cloud INTEGER NOT NULL REFERENCES pointcloud(id) ON DELETE CASCADE,
                   path TEXT NOT NULL, points INTEGER NOT NULL, imported TEXT)
pointcloud_block  (id INTEGER PRIMARY KEY,
                   cloud INTEGER NOT NULL REFERENCES pointcloud(id) ON DELETE CASCADE,
                   cx INTEGER NOT NULL, cy INTEGER NOT NULL, class INTEGER NOT NULL,
                   count INTEGER NOT NULL, z0 INTEGER NOT NULL,
                   xyz BLOB NOT NULL, intensity BLOB, returns BLOB,
                   UNIQUE (cloud, cx, cy, class))
pointcloud_lod    (block INTEGER NOT NULL REFERENCES pointcloud_block(id) ON DELETE CASCADE,
                   level INTEGER NOT NULL, count INTEGER NOT NULL, z1 INTEGER NOT NULL,
                   xyz BLOB NOT NULL, PRIMARY KEY (block, level))
-- optional (2026-12-18): the index of the blocks
INDEX pointcloud_block_place ON pointcloud_block (cloud, cx, cy, class, count, z0)
INDEX pointcloud_lod_count   ON pointcloud_lod (block, level, count, z1)
pointcloud_digest (block INTEGER PRIMARY KEY, sha BLOB NOT NULL) -- optional (2026-12-19)
                  -- triggers pointcloud_digest_inserted / _written / _deleted on pointcloud_block
pointcloud_note   (cloud INTEGER NOT NULL REFERENCES pointcloud(id) ON DELETE CASCADE,
                   note TEXT NOT NULL, added TEXT NOT NULL DEFAULT (datetime('now')))
pointcloud_importing (cloud INTEGER NOT NULL REFERENCES pointcloud(id) ON DELETE CASCADE,
                   path TEXT NOT NULL,                 -- optional (2026-12-28)
                   began TEXT NOT NULL DEFAULT (datetime('now')),
                   given_up TEXT)                      -- gone on without since; none: waited for
pointcloud_withheld (id INTEGER PRIMARY KEY,           -- optional (2026-12-13, O41)
                   cloud INTEGER NOT NULL REFERENCES pointcloud(id) ON DELETE CASCADE,
                   cx INTEGER NOT NULL, cy INTEGER NOT NULL, class INTEGER NOT NULL,
                   count INTEGER NOT NULL, z0 INTEGER NOT NULL,
                   xyz BLOB NOT NULL, intensity BLOB, returns BLOB,
                   UNIQUE (cloud, cx, cy, class))
-- ohl-background
background_image  (id INTEGER PRIMARY KEY, layer TEXT NOT NULL, name TEXT NOT NULL,
                   source TEXT NOT NULL, crs TEXT NOT NULL DEFAULT '',
                   x0 REAL NOT NULL, y0 REAL NOT NULL, px REAL NOT NULL, py REAL NOT NULL,
                   width INTEGER NOT NULL, height INTEGER NOT NULL, levels INTEGER NOT NULL,
                   created TEXT, UNIQUE (layer, name))
background_tile   (image INTEGER NOT NULL REFERENCES background_image(id) ON DELETE CASCADE,
                   level INTEGER NOT NULL, tx INTEGER NOT NULL, ty INTEGER NOT NULL,
                   data BLOB NOT NULL, PRIMARY KEY (image, level, tx, ty))
background_layer  (layer TEXT PRIMARY KEY, kind TEXT NOT NULL DEFAULT 'orthophoto')
background_drawing(name TEXT PRIMARY KEY, source TEXT NOT NULL, crs TEXT NOT NULL DEFAULT '',
                   items INTEGER NOT NULL, bounds TEXT NOT NULL, data BLOB NOT NULL, created TEXT)
height_model      (id INTEGER PRIMARY KEY CHECK (id = 1), source TEXT NOT NULL,
                   crs TEXT NOT NULL DEFAULT '', x0 REAL NOT NULL, y0 REAL NOT NULL,
                   spacing REAL NOT NULL, cols INTEGER NOT NULL, rows INTEGER NOT NULL,
                   levels INTEGER NOT NULL, near REAL NOT NULL, far_level INTEGER NOT NULL,
                   far REAL NOT NULL, lo REAL NOT NULL, hi REAL NOT NULL, created TEXT)
height_tile       (level INTEGER NOT NULL, tx INTEGER NOT NULL, ty INTEGER NOT NULL,
                   dev REAL NOT NULL, lo REAL NOT NULL, hi REAL NOT NULL, data BLOB NOT NULL,
                   PRIMARY KEY (level, tx, ty))
photo_model       (id INTEGER PRIMARY KEY CHECK (id = 1), crs TEXT NOT NULL,
                   x0 REAL NOT NULL, y0 REAL NOT NULL, px REAL NOT NULL,
                   finest INTEGER NOT NULL, coarsest INTEGER NOT NULL,
                   reach REAL NOT NULL, far_level INTEGER NOT NULL, created TEXT NOT NULL)
photo_tile        (level INTEGER NOT NULL, tx INTEGER NOT NULL, ty INTEGER NOT NULL,
                   data BLOB NOT NULL, PRIMARY KEY (level, tx, ty))
photo_file        (name TEXT NOT NULL, bytes INTEGER NOT NULL, modified INTEGER NOT NULL,
                   tiles INTEGER NOT NULL, which INTEGER NOT NULL,
                   PRIMARY KEY (name, bytes, modified))
photo_todo        (level INTEGER NOT NULL, tx INTEGER NOT NULL, ty INTEGER NOT NULL,
                   PRIMARY KEY (level, tx, ty)) WITHOUT ROWID
background_credit (kind TEXT PRIMARY KEY, credit TEXT NOT NULL)
```

| Table | What it holds | Written by | Read by |
|---|---|---|---|
| `ols_meta` | key–value pairs of the project (below); the table keeps its old name | `Session::open`, `checkout` (`vc_head`), `Session::set_setting`; `ohl_pointcloud` (`pointcloud_schema`) | every open; the applications' settings |
| `session_user` | the users and their roles; the first user added becomes the admin | `Session::set_user` (`ohl project user`; the user of the first import becomes the admin) | every command (`Session::require`) |
| `model_object` | the objects of each project line (below) | every command (`Session::apply_as` → `lines::write_row`), import, `create_line`, `rename_line`, `delete_line`, the upgrades | `Session::open` (all lines at once) |
| `oplog` | every applied command with its inverse, per project line (below) | every command, in the same transaction as its objects | undo, redo, rollback, `ohl project log`, the History window; `MAX(seq)` is the revision's `seq` |
| `spatial_index` | plan bounds and home tile of every object with a place (ADR-0008), per project line | every command (`spatial::write_diff`); a line's rows when it is first worked on | `Session::objects_in` (`ohl project query`, `tiles`), partial loading, the server |
| `surface` | terrain surfaces (TINs) by name; shared by every line, not logged, not undone (their survey points' changes are: `change_survey`) | `Session::put_surface`, `rename_surface`, `delete_surface` (Terrain menu, `ohl surface import`, `rename`, `delete`; a designer) | the views, the checks (the surface of the checks, a rule's `surface`) |
| `vc_blob` | content-addressed texts of the version control: each object's canonical JSON, each library file, each revision's tree | `commit`, merges, bundle imports (`write_blob`, only when the hash is new) | checkout, diff, merge, lines kept as differences (their base) |
| `vc_revision` | the revisions (commits) | `commit`, `merge`, `revert`, bundle imports | history, diff, merge, `create_line` from a revision |
| `vc_ref` | the branches — the project lines — and tags | `create_line`, `rename_line`, `delete_line`, `set_line_description`, `tag`, protecting, `commit` (moves the branch) | every open (which lines exist), the Project lines window, `ohl project branch` |
| `edit_grant` | limits of a user's or a role's edits (kinds, objects, a plan area) | admins (`ohl project grant`, the Versions window's Rights page) | every command (`check_edit`) |
| `vc_review` | a branch submitted for merging into another | `submit_review`, `decide_review`, `merge_review`; closed when its branch is deleted, renamed with it | the Versions window's Reviews page, `ohl project review` |
| `vc_review_note` | the verdicts and comments of a review, in order | `decide_review` (`approve`, `reject`), `merge_review` (`merge`) | the same |
| `vc_change` | one per revision: the route revisions it made together (schema 8) | `commit`, `merge`, `revert` (in the revision's unit of work); derived at opening for revisions without one | route histories, `ohl project route-history` |
| `vc_route_revision` | a route's revision: its objects' split tree (route `''`: the model's own history) | the same | the same, `check-routes`, a route's tags |
| `vc_route_ref` | each route's `main` (kind `branch`) and tags (kind `tag`) | a commit or merge on `main`, `Session::tag_route` (`ohl project route-tag`), a tag of the whole line | `ohl project route-history`, `ROUTE:TAG` names |
| `vc_snapshot` | network snapshots: every route's revision at one moment | `Session::take_snapshot` (admins, `ohl project snapshot`), a tag of the whole line | `ohl project snapshot` |
| `pointcloud` … `pointcloud_lod` | the point clouds (ADR-0007), shared by every line | `ohl pointcloud import`, `octree`, the app's import, `change_points` | the views, the LiDAR checks, `ohl pointcloud export` |
| `background_*` | orthophotos as JPEG tile pyramids, DXF drawings; shared by every line, not logged | Terrain › Backgrounds (and moving the project into another coordinate system) | the views, the sheets (`[plan_background]`, `[key_map]`) |

**Columns in words.**

- `model_object`: `line` the project line (= `vc_ref.name` of a branch);
  `kind` one of `meta`, `route`, `alignment`, `alignment_point`,
  `structure`, `section`, `jumper`, `spacer`, `report`, `library`,
  `annotation`, and since session schema 7 `system`, `circuit`,
  `structure_group`, `circuit_start` (`ohl_session::Kind`; `point_cloud` is a kind of the log only, it has
  no row); `id` the object's id (`line` for the line's own settings row,
  `kind/name` for a library file; a system's or a circuit's own id,
  `group/NAME` for a structure group, `case/CASE` for a load case's own
  list, `SET@STRUCTURE` for a circuit start); `ord` its place among the objects of
  its kind (the line file's order: the objects sorted by it; an order
  only, not a count — gaps where objects were deleted, never below 0;
  since 2026-12-14 a whole line replaced (`replace_line`, an import)
  keeps each object's `ord` where the new order allows,
  `ohl_session::places_kept`: the longest run of objects already in
  order keeps theirs, the others are placed between, new ones after the
  last — so an object only after one deleted or before one added is not
  written again); `version` counts its changes (1 when
  made) and lets undo see another user's change; `json` the object as in
  the line file; `gone` 0 an object, 1 a **tombstone** (an object of the
  line's base deleted on it: `json` `null`, `ord` and `version` 0), 2 a
  **place** (the base's object unchanged, at another `ord`: `json`
  `null`).
- `oplog`: `seq` the entry's number, in the order applied, over all
  lines; `kind` `do` (a command), `undo`, `redo`, `rollback`, `import`
  (a line imported: cannot be undone), `library` (what the program does
  on its own with the library files: logged, not undone by Undo),
  `reproject` (the project moved into another coordinate system: cannot
  be undone), `live` (a branch over routes reading the routes it does
  not cover from their mains, O17 R3, 2026-12-11: not undone by Undo);
  `command` the command as applied (JSON, a `batch` of the
  primitive puts and deletes it expanded into), `inverse` the command that
  takes it back; `objects` `[[kind, id, version after], …]` (0: deleted);
  `sections` the section ids to solve again; `undoes` the entry an undo,
  redo or rollback reverses, `undone_by` the entry that reversed this one;
  `note` a summary in words of what it did (what a confirmed deletion
  took with it, renames, links), or none.
- `spatial_index`: `level`, `tx`, `ty` the home tile of the project's
  chunk grid (tiles of `grid_size` × 2^level m; `ohl_core::grid`);
  `xmin` … `ymax` the plan bounds, m, project coordinates.
- `surface`: `bounds` JSON `[[xmin, ymin, zmin], [xmax, ymax, zmax]]` (or
  `null`); `data` zstd of the point and triangle counts (u64 each), the
  points (3 × f64) and the triangles (3 × u32), little-endian; since
  session schema 10 optionally followed by the survey points
  (`ohl_session::survey`): `OHLSRV01`, `max_edge` (f64, NaN: none), the
  count (u64), then per point x, y, z (f64), the state (u8: 0 on, 1 off,
  2 filtered), the code and the breakline id (u16 length + UTF-8 each).
  An older program refuses such data (and the project, by its schema).
- `vc_blob`: `hash` SHA-256 (hex) of the text; `data` the text compressed
  with zstd.
- `vc_revision`: `id` SHA-256 of the canonical JSON of tree, parents,
  author and message; `parents` a JSON list of ids (none: the first
  revision, two: a merge); `tree` the hash of the tree's blob —
  `{"objects": [[kind, id, ord, hash], …], "libraries": [[kind, name,
  hash], …]}` (a project file always writes this *flat* tree); `seq` the
  last `oplog` entry when it was made. A **split tree** (tree version 2,
  written on a network's models since 2026-11-20, phase 11, read by this
  build everywhere — a model exported from a network keeps them,
  `ohl_session::trees`): the root `{"libraries": [[kind, name, hash], …],
  "objects": NODE or null, "v": 2}`; a node is a leaf `{"e": [[kind, id,
  ord, hash], …]}` (at most 64 objects, by the SHA-256 of `kind\nid`) or
  inner `{"c": [[digit, NODE], …]}` (up to 16 children by the next
  hexadecimal digit of that hash, 16 digits deep at most); every text
  canonical JSON, kept as a blob like the others. **Flat trees made
  from the line's tree index** (R2's question 22, 2026-12-11; nothing
  stored changes): the session keeps per project line each object's
  value hash with the JSON it was taken from, as for split trees, and
  makes the flat tree from it — the objects whose JSON changed since
  hashed again, the text written directly, byte for byte the canonical
  JSON of before (tested, escapes included), its hash kept until an
  object changes; a commit writes the blobs of the objects the first
  parent's tree does not list (and the library files' texts). The same
  trees, revisions and ids as before; whether a line has changes not
  committed costs what changed. A line made from a revision the main
  line (or the line worked on) is at, with no change not committed,
  shares that line's JSON and starts from a copy of its index (R2's
  question 23).
- `vc_ref`: `kind` `branch` or `tag`; `revision` the branch's last
  revision or the tag's (null: nothing committed yet); `protected` 1:
  commits and merges by admins or approved reviews only; `user` who made
  it (empty: the project's first line); `base` (schema 6) the revision a
  line keeps its differences from (null: the line keeps all its objects).
- `edit_grant`: `subject` a user's name or `role:designer`; `kinds` and
  `objects` JSON lists (empty: no limit of that kind); `area` a JSON
  polygon `[[x, y], …]` or null; `user` the admin who gave it.
- `vc_review`: `branch` submitted into `target` at `revision`;
  `reviewers` a JSON list of names; `state` `open`, `approved`,
  `rejected`, `merged` or `closed`.
- `pointcloud`: `scale` the coordinates' unit, m (1 mm by default);
  `chunk_size` the blocks' square, m (a whole number of `scale` units);
  `class_scheme` the `.ohlc` text given at import. `pointcloud_block`: one
  block per chunk (`cx`, `cy`) and class; `z0` its lowest point (scale
  units); `xyz`, `intensity`, `returns` columns encoded by
  `ohl_pointcloud::codec` (integers relative to the chunk, byte planes
  shuffled, zstd). `pointcloud_lod`: the block's points of levels 1 to 3
  (about a 4th, 16th, 64th) and `z1`, its highest point. A block's
  points are sorted by (x, y), points at one place in the order they were
  imported (since 2026-12-13, O41 phase 3: the first imported first, the
  one duplicate removal keeps; no format change — blocks written before
  keep their order, read as before).
  **The index of the blocks** (2026-12-18, optional, `ohl_pointcloud::BLOCK_INDEX`):
  `pointcloud_block_place` and `pointcloud_lod_count` hold every column of
  a block and of its levels but the points, so that the list of blocks in
  an area (`blocks_in`, `visit_level`), the class counts and the streamed
  view's nodes (`lod_blocks`) are read from the index alone. Without it
  each lookup read every block's row, which lies beside the start of its
  points: a page of the file per block (a billion points: 1 GB read, some
  5 s from the disk; it grows with the points). `Store::open` makes it in a
  store without blocks; OHL-Design makes it at the first opening of an
  older file (`Store::index_blocks`, one read of the blocks' rows, some 5 MB
  per billion points), and reads a file that cannot be written without it.
  SQLite keeps it as blocks are written, by any build; no format change,
  the schema number stays 2.
  **The blocks' digests** (2026-12-19, optional, `ohl_pointcloud::squares::BLOCK_DIGESTS`):
  `pointcloud_digest` (`block`, `sha`) holds the SHA-256 of a block's
  encoded `xyz`, what the digest of a square of points
  (`SquareReader::digest`) is made of; a ground piece kept in its folder
  is taken only when the digests of the squares it was made from are the
  same, and worked out they read every point there again. Made with the
  first digest kept: by `Store::build_lod` for the blocks it builds the
  levels of (an import's, from the points it reads for them), by
  `Store::digest_blocks` for those without one (`ohl pointcloud index`), and
  by the reader that works them out, only where the
  block still holds the points it was worked out from (SQLite compares
  them as it writes; not kept when the file is being written for more
  than 0.2 s, or cannot be written). Three triggers on `pointcloud_block`
  forget a block's digest when it is inserted (also a replacement), its
  `id` or `xyz` written, or deleted; they are in the file, so any build
  keeps the table right. No format change, the schema number stays 2;
  files without it read as before.
  `pointcloud_importing` (2026-12-28, optional: made by the first import,
  `ohl_pointcloud::importing`): the files of an import that are not in yet.
  Every file gets its row before anything of the import is written, points
  withheld for it included, and loses it in the transaction that writes its
  points; an import that ends, well or with an error it says, leaves none
  but those of files that were missing before it and are not in.
  While a cloud has a row without `given_up` nothing is computed with it
  (`of_spec::open_whole`, `Model::points_not_whole`). Rows left by a program
  that was closed go when these files are imported, from the same place
  (`path` is absolute), and not otherwise. `given_up` (the column added to a
  table without it when first needed) is when the user chose to go on without
  the file, lost for good (`Store::go_on_without`: all files waited for, as
  they were shown, three hours after their import began or its last file went in at the
  earliest: `began` of an import's last file is set again with each file that
  goes in, 2026-12-29). The
  cloud is then computed with, and every result says NOT ALL CHECKED with the
  files' names (`PointSource::missing`, `check_ground::missing`). A build that
  does not know the column still refuses. The rows go with a cloud moved into
  another coordinate system. A surface built from the points meanwhile has the
  names in its source: "LiDAR classes 2, …; without the points of a.las /
  b.las" (`ohl_lidar::source_without`). No format change, the schema number stays 2: files without the table
  read as before, older builds ignore it (they compute with a part of the
  points, as before).
  `pointcloud_withheld` (2026-12-13, O41, optional: made with the first
  point withheld, so files without it read as before and the schema
  number stays 2): the **withheld** points (deleted as withheld, the LAS
  flag, decided 2026-12-08) in blocks as `pointcloud_block` holds the
  others — the same columns and encoding, no levels of detail. Every
  reader (views, checks, exports, `class_counts`, `tiles`) reads
  `pointcloud_block` only, so a withheld point is gone for all of them;
  older builds ignore the table and see the points gone too. The cloud's
  `points` counts the points not withheld; `Store::withheld_counts`,
  `withheld`, `withheld_blocks` and `withheld_block_points` read the
  others. A point is withheld or restored by `change_points` (below);
  `reproject_cloud` is refused while a cloud has withheld points (they
  would not move with it). A later "Purge withheld points" removes them
  for good (not built).
  `pointcloud_note` (2026-12-07, optional: made with the first note, so
  files without it read as before and the schema number stays 2): what
  an import warned about, kept with the cloud — a coordinate or height
  system not given in the files, taken as the project's
  (`Store::add_notes`, `Store::notes`; copied when the cloud is
  reprojected; shown by `ohl pointcloud info` and the Import LAS/LAZ
  window for an existing cloud). At a LAS/LAZ import the files' systems
  (WKT record or GeoTIFF keys) are checked against the line's `crs` and
  `height_datum` (`ohl_lidar::crs::check`): since 2026-12-08 another plan
  system is converted whenever a conversion is defined
  (`Checked::convert_from`, `convert_exact`: within one datum; the
  `convert` argument and the window's tick gone, the CLI's `--convert`
  hidden and without effect), the words from which to which with the
  largest shift (`ohl_lidar::crs::largest_shift`, `conversion_words`)
  said and kept as a note; refused where no conversion is defined and
  for another height system (`Store::import_tiles_moved`). **The time of
  scan** (2026-12-08): the store keeps no GPS times; `Store::sources`
  lists the cloud's `pointcloud_source` paths and
  `ohl_lidar::scan_time::scan_times` reads the time stamps from those
  files (per area: `ScanTime` `first`, `last`, `points`, `week`;
  `unix_seconds`, `week_day_time`); OHL-Design keeps the words per
  section in `Model::scan_times` (not stored: read again on demand,
  shown in the Sections table's *scanned*).
- `surface` imports (`ohl_io::surfaces::import_into`, 2026-12-07): every
  `Stored` carries its `notes` — *coordinate system not given in the
  file — taken as the project's* (or, 2026-12-08, the conversion from the
  file's system — the option `crs`, a LandXML `<CoordinateSystem
  epsgCode>`, a `.prj` beside it — into the line's `crs`, with the
  largest shift; the option `crs` is the host's, not passed to the
  reader), triangles overlapping in plan
  within 1 cm of each other, and (2026-12-08) the stored surfaces its
  plan extent meets (`SurfaceInfo.bounds`: kept apart, the overlap check
  being within one surface); a surface whose overlapping triangles
  differ by more than 1 cm (`OVERLAP_TOLERANCE`) is refused before
  anything is stored (`Terrain::overlaps`). The stored `source` of a
  surface built from LiDAR is `LiDAR classes …, c m cells, …`
  (`ohl_lidar::lowest_per_cell_source`; also for the ground built when a
  project opens, kept with *Keep the ground shown*): the clearance
  results read its cell from it to name the ground.
- `background_layer` (2026-10-25, roadmap O16): an image layer's kind,
  `orthophoto` or `map` (`ohl_background::LayerKind`); a layer without a
  row is an orthophoto. The route and situation plans and the sheets' key
  map take the maps first (`Store::map_layers`; every layer when there is
  none).
- `height_model` (one row, 2026-12-15): a height model kept as a
  background (never the ground). `x0`, `y0` level 0's north-west
  sample's centre, `spacing` its sample spacing (m), `cols` × `rows`
  its samples, `levels` the pyramid's levels; full detail within
  `near` m of the line, from level `far_level` within `far` m
  (1e300: everywhere); `lo`, `hi` the lowest and highest heights.
  `height_tile`: level `level`'s tile (`tx`, `ty`), 257 × 257
  samples (256 cells; the last row and column the next tile's first),
  level `k` every `2^k`-th sample of level 0; `dev` the largest
  distance of its samples from the next coarser level's surface (m),
  `lo`, `hi` its height range; `data`: format byte 1, a no-data
  flag, the length of the body (u32 LE), the body (Zstandard of the four byte
  planes of the zig-zag residuals of the heights in cm after the median
  edge predictor), then (no-data flag set) the Zstandard of a bit mask of the
  no-data samples. Written by an import to `height_tile_import`, put in
  place in one transaction (a stopped import drops it).
- `photo_model` (one row, 2026-12-27): the grid of the aerial photos.
  `x0`, `y0` its north-west corner, which never moves, `px` the pixel of
  level 0 (m), `finest` and `coarsest` the levels kept (level `k`: pixels
  of `2^k px`; `k` may be negative), `reach` the distance from the lines
  in full detail at the last import (m; 1e300: everywhere), `far_level`
  the level kept everywhere. `photo_tile`: 256 × 256 pixels, column `tx`
  east and row `ty` south of the corner (either may be negative); `data`:
  format byte 1, a flag, with the flag set 8 192 bytes (a bit a pixel, row
  by row, the lowest bit first; 1: no picture there), then the JPEG.
  `photo_file`: a picture whose tiles are all kept: its name without the
  folder, size, time of the last change (s since 1970), how many tiles it
  gives and a fingerprint of which; what a later import need not read.
  `photo_todo`: tiles still to be made of the finer ones on them; empty
  unless an import was stopped. `background_credit`: who made the photos
  (`kind` `photo`) or the heights (`heights`), as shown with them.
- `background_image`: `x0`, `y0` the image's top-left corner, `px`, `py`
  the pixel size, m; `levels` the pyramid's levels; `background_tile`:
  JPEG tiles of 256 pixels (blank tiles not kept). `background_drawing`:
  `data` zstd of the drawing's JSON (`ohl_background::Drawing`), `bounds`
  JSON as for `surface`.

#### `ols_meta` keys

| Key | Value |
|---|---|
| `session_schema` | `6` (above) |
| `pointcloud_schema` | `2` (when a point cloud store was opened) |
| `grid_size` | the chunk grid's tile size at level 0, m (default 256) |
| `vc_head` | `branch:NAME`: the project line the file opens on (`ohl project checkout`) |
| `routes_alignments`, `alignment_points` | `1`: the one-off conversion to routes, alignments and alignment points is done |
| `setting.<key>` | the applications' settings (below) |
| `part` | a file holding a part of a line only (`Session::write_part`, 2026-11-18): the working set, JSON `[[kind, id], …]` ([below](#a-part-of-a-line-ols_meta-key-part-2026-11-18)) |
| `part_users` | a part only (phase 8): the objects of the whole line using its structures that it does not hold, JSON `{structure: [User, …]}` ([below](#towers-shared-by-several-routes-2026-11-18)) |
| `working_sets` | only while a user has one (phase 8): the routes each user edits, JSON `{user: [route, …]}` ([below](#towers-shared-by-several-routes-2026-11-18)) |
| `stale_routes` | only while a route's results are out of date (phase 8): JSON `{route: Stale}` ([below](#towers-shared-by-several-routes-2026-11-18)) |
| `route_branches` | only while a branch over routes exists (O17, R2, 2026-12-11): JSON `{name: RouteBranch}` — routes covered, bases per route, parent, state ([above](#branches-over-routes-no-format-step-2026-12-11)) |
| `branch_scopes` | only while a project line is a branch over a working set (phase 11, 2026-11-20; made on a network's server, kept by an exported model): JSON `{line: {"by": user, "routes": [route, …], "team": [user or group, …]}}` — the rules of shared towers apply to its commands with these routes, its stale marks are written when its changes reach another line |
| `releases_of:REVISION` | per revision made since 2026-12-31: the hash of the [list of library releases its routes held](#the-library-releases-routes-held-at-a-revision), or `-` (no route held any). None: an older program's revision, *not kept* |
| `network.name`, `network.line`, `network.position`, `network.working_set` | a working set's replica only (phase 6, 2026-11-19): the network's name, the model, the stream's position it holds (JSON `{seq, step}`, moved by each rows taken), its picks (JSON `WorkingSetSpec`) ([below](#a-working-sets-replica-phase-6-2026-11-19)); an offline working set has them too (phase 12) |
| `network.offline` | an offline working set only (phase 12, 2026-11-20): JSON `OfflineMeta` — `network`, `model`, `user` (its exporter: the bundle comes back from them), `time`, `base` (the server's revision of the model's main line it was taken from), `export` (the file's first revision: a bundle's base), `spec` (its picks), `routes`, `reach_m` (the checks' reach its neighbours were taken within), `area` (`[x0, y0, x1, y1]`: what its neighbours cover — the working set's bounds grown by the reach and three times the network's largest span margin; a check asking for more says NOT ALL CHECKED; of several areas the largest), `areas` (2026-12-31, only where they are several: `[[x0, y0, x1, y1], …]`, one for each 5 km square the working set stands in, each grown so; a version before reads `area` alone and says NOT ALL CHECKED beyond it), `max_margin` (the network's largest span margin, m), `library_pins` (kind → release), `left_out` (`other_lines`, `this_line`: what its user may not see, counted), `neighbour_lines`, `neighbour_sections` ([below](#an-offline-working-set-phase-12-2026-11-20)) |
| `network.neighbours` | an offline working set only (phase 12): JSON list of `NeighbourLine` — `model`, `line` (another line's part: what solving its sections within the area reads, structure types resolved — a line JSON as `.ohl.json` holds it), `libraries` (`{kind: {file: text}}`: its wire, weather and load case files), `type_versions?` (since 2026-12-26: `{structure: [text]}` for its towers standing where one of the working set does — what tells the version of their type and of the files beside it from another line's, a hash, the types themselves not in the file; a structure without one: its user may not read the type, or an export of before), `own_versions?` (since 2026-12-31: `{"section" \| "jumper" \| "structure": [id]}`: its objects on routes of several library versions — a section or jumper of its wire, a structure of its type or strings —, of which the file holds one; those of entries its user may not read are counted in `left_out` instead. Missing: an export of before, which holds the line's versions and does not tell of others; a program of before leaves the field unread and says nothing). A section or jumper whose route holds one version of its wire names it in `line` by the engine's id (`ENTRY__VERSION12`), and `libraries.cables` holds that version as a file of its own (`STEM__VERSION12.EXT`): a program of before reads them as any other wire (tested) |
| `network.library_pins` | an exported model (phase 9) and an offline working set (phase 12): JSON, kind → release |

#### The library releases routes held at a revision

Since 2026-12-31 (`ohl_session::revision_releases`; no step of the file format, the database schema or the protocol; no revision's id changes).
A revision's tree does not hold the [library entries routes have of their own](#what-names-a-route-by-its-id); a list beside it does:

- **The list**, a text of the version store (`vc_blob`): `{"format":"ohl-route-releases","version":1,"entries":[{kind, file, entry, version, routes, text}],"releases":{route: {kind: release}}}`.
  `text` is the hash of the entry's own text, a text of the store too. `releases` is written on a network only. A text, and so an unchanged list, is stored once.
- **Which revision has which**: the key `releases_of:REVISION` above (on a network the same key of the line's table `line_meta`).
- **A bundle** carries the lists and texts among its `blobs` where a route held any, with one text more: `{"format":"ohl-revision-releases","version":1,"revisions":{REVISION: LIST or "-"}}`.
  A list or text missing refuses the bundle.
- **Size and time**: [measured](performance.md#which-library-releases-the-routes-held-kept-with-each-revision-2026-12-31).
- **Into a network** (`ohl network import`) neither goes: the project's revisions stay in the file.
- **Older programs** leave the key and the texts alone, copy them with the project, and take such a bundle as any other. Revisions they make have no key.

#### The applications' settings (`setting.<key>`)

Kept in `ols_meta` under `setting.<key>` (`Session::setting`,
`Session::set_setting`): not part of the line, not logged, not undone,
not in revisions; on a server `Op::SetSetting`, a designer's whose
edits no grant limits, an admin's on a protected project line, never a
value that is an absolute path (since 2026-10-26; the others follow at
once, the server logs who changed which key).

| Key | Written by | Value |
|---|---|---|
| `app.weather` | `ohl-design` (the weather case file chosen) | the file's name when it is one of the project's own files, else its path; read by path only where that lies beside the project (`crates/ohl-app/src/named_files.rs`); read by `ohl zones` too, by name only |
| `app.own-libraries` | `ohl-design`, when a new project is made (File › New project) | `1`: nothing is copied in from files next to the project |
| `app.check_surface` | `ohl-design` (Terrain menu: the surface of the checks) | a surface's name: the ground every user's checks use; read by `ohl zones` and by the engineering impact of `ohl project` diffs and merges |
| `app.drawings.<project line>` | `ohl-design` (Plans & sheets › Profile sheets…) | JSON, below |
| `app.plan_sheets.<route\|situation\|phase>.<project line>` | `ohl-design` (Plans & sheets › Route plan…, Situation plans…, Phase plan…) | JSON (2026-11-08): `{template, fields}` — the plan's own sheet template key (as `app.drawings`' `sheet.template`) and the values of its fields and revisions (`ohl_drawing::SheetFields`) (`plans_window::PlanSheet`), and since 2026-11-11 `name` (the name the plan's files take; left out when empty); none kept: the sheets' template when first read, as the plans took before |
| `app.phase_plans.<project line>` | `ohl-design` (Plans & sheets › Phase plan…) | JSON (2026-11-03): `[{name, alignments: [alignment id…]}]`, the alignments drawn together in one phase plan (`drawings::PhaseGroup`, `PlanRequest::groups`, `ohl_drawing::plans::phase_plan_of`); an alignment in none its own plan |
| `app.magnetic_field.<project line>` | `ohl-design` (Checks › Electrical › Magnetic field…) | JSON: the window's inputs (2026-10-27) — `case` (name), `currents` (circuit label → `[A, reverse]`), `earth_wires`, `height`, `width` (m; absent: 100, 50 until 2026-11-02), `step` (m), `span` (`[from, to, fraction or null]`; absent: the spans ticked), `spans_off` / `spans_on` (2026-10-30: `[[from, to]]`, the spans on an alignment unticked and those on none ticked, the changes from the default), `limit` (µT), `two_d`, `mean_heights`, `points` (`[file name, CSV text]`); since 2026-11-11 `phases` (circuit label → `[[phase label, A, degrees]]`, the circuits given per phase) and `earth_typed` (earth wire section id → `[A, degrees]`), each written only when not empty; since 2026-10-29 `ends` (circuit label → `[[structure, A or null]]`), `towers`, `jumpers`, `piece_length`, `modelled_within` (m; read when `modelled` is absent), `modelled` (2026-11-01: the cut-off, m, 0 the whole line; a new project 2 000), `levels` (`[{value µT, rgb, on}]`), `fill`, `above` (`[[from, to] or null, step]`; since 2026-10-30 written `[null, step]`, over the spans ticked), `in_cuts` (step, m), `volume` (`[[from, to], [from, to], step]`; since 2026-10-30 only its step read, the spans the ticked ones), `volume_step` (m, 2026-10-30), `volume_width` (the volumes' half width, m, 2026-11-01; absent: `width`), `calculation` (2026-11-01: the wires' calculation by its file name; absent: each section's own), `planes` (2026-11-01: 2D, the cuts and profiles; false: 3D, the volumes; absent: 2D), `profiles` (2D: the profiles too; absent: yes; since 2026-11-12 written as the page's outputs, for older versions), `page` (2026-11-12: the setup's page shown and run, `ohl_app::field_common::FieldPage` — `"volumes"`, `"profiles"`, `"cuts"`; absent: `FieldPage::of_old` — `planes` false the volumes, else `profiles` false the cuts, else the profiles; a 2D run no longer makes cuts and profiles together; the buildings' places run with the cuts), `per_system` (2026-11-01: system id, `""` the earthed wires → `[case name or null, calculation or null]`; null: the window's; `above` and `above_spans` no longer used), `ground_from` (2026-11-01: `"checks"`, `{"surface": name}` or `{"survey": m}`; absent: the checks'); `beside` (profiles beside the structures, m; 2026-10-31); since 2026-10-31 (the span table) `cuts` (`[[[from, to], [station…]]]`, a station `"mid"`, `"lowest"` or `{"from": m}` from the span's first structure), `volume_spans` and `above_spans` (`[[from, to]]`: the spans with a volume, with isolines from above; `volume` and `above` keep only their steps), `cut_width`, `cut_step`, `cut_above` (m; `cut_width` absent: 100, 60 until 2026-11-02); `buildings` (2026-11-03, the electric field's too: the preset handed over by Buildings (fields), `ohl_app::field_preset::Preset` — `plugin`, `name`, `cuts` `[{label, alignment, station, width, above, step}]`, `places` `[{name, x, y, z, height}]`, `levels_ut`, `levels_kv_m`; run with the window's own in 2D); missing fields take the defaults |
| `app.electric_field.<project line>` | `ohl-design` (Checks › Electrical › Electric field…) | JSON: the window's inputs (2026-10-29) — `case` (name), `voltages` (circuit label → kV between phases; absent: the system's nominal; 0: voltage-free), `jumpers`, `height`, `width`, `step` (m), `span` (`[from, to, fraction or null]`; absent: the spans ticked), `spans_off` / `spans_on` (2026-10-30: `[[from, to]]`, the spans on an alignment unticked and those on none ticked, the changes from the default), `limit` (kV/m), `two_d`, `ground_radius` (m), `tiled` (the tiled floor, default; else the plane), `tile` (its fine tiles, m), `cut_tile`, `volume_tile` (m), `volume_margin` (m, 2026-11-01: how far a volume's floor reaches; absent: 100), `points` (`[file name, CSV text]`), `piece_length` (m), `levels` (`[{value kV/m, rgb, on}]`), `fill`, `in_cuts` (step, m), `volume` (`[[from, to], [from, to], step]`; since 2026-10-30 only its step read, the spans the ticked ones), `volume_step` (m, 2026-10-30), `volume_width` (m, 2026-11-01; absent: `width`), `calculation`, `planes`, `profiles`, `page` (2026-11-12), `per_system`, `ground_from` (2026-11-01, as the magnetic field's), `stretches` (3D: the stretches per span, 2026-11-01; absent: 24), `steel` (the structures' steel earthed, 2026-10-31), `beside` (profiles beside the structures: the distance into the spans, m; 2026-10-31), `cuts`, `volume_spans`, `cut_width`, `cut_step`, `cut_above` (the span table, 2026-10-31: as the magnetic field's); written when a run starts or the window closes; missing fields take the defaults |
| `app.galloping.<project line>`, `app.wirefit.<project line>` | `ohl-design` (Checks › Galloping ellipses…, As-built wires…) | JSON (2026-10-28): the window's scope (`ohl_app::check_ui::Scope`: `circuits`, `routes`, `alignments`, `sections`, as in `app.vegetation`), Galloping's with `local` (bool, 2026-11-03: Use local conditions) beside them; missing or unreadable: the whole line |
| `app.vegetation.<project line>` | `ohl-design` (Checks › Vegetation…) | JSON: the panel's setup (2026-10-27) — `settings` (as a saved run's settings: the same keys as the performed check's `settings`, its `cases` the weather cases ticked, by name), `scope` (`circuits`: names, absent or `null` every circuit; `routes`, `alignments`: ids, both empty the whole line; `sections`: ids, `null` every section — `ohl_app::check_ui::Scope`), `local` (bool, 2026-11-03: Use local conditions; the old `overrides` read and ignored); missing or unreadable fields keep the panel's values |
| `app.structure_loads.<project line>` | `ohl-design` (Checks › Structure loads) | JSON (`ohl_app::loads_plan::Choice`): `local` (bool, 2026-11-14: Use local conditions; kept so that the loads sent to OHL-Structure follow it, `LineInputs::of_with`, `ohl_structure_link::StructureCases::with_local`); `level3` (bool?, 2026-11-16: absent — the line's calculation level; set — Structures flexible ticked or unticked for this window's runs and the loads sent to OHL-Structure); since 2026-11-15 `groups_off` (the structure groups not run, by name; absent: every group run), `alone_cases` (the load cases run for the structures in no group; absent: every case), `structures_off` (structures on an alignment unticked) and `structures_on` (structures on no alignment ticked: those are left out by default), each written only when not empty; the plan of a run (per structure, the cases computed) is `ohl_app::loads_plan::plan` from it and `Line::case_sets` |
| `app.safety_volumes.<project line>` | `ohl-design` (Checks › Safety volumes…) | JSON: `settings` (as a saved run's settings, its `cases` by name) (2026-10-27), `local` (bool, 2026-11-03: Use local conditions; the old `overrides` ignored) |
| `app.phase_distance.<project line>`, `app.unequal_wind.<project line>` | `ohl-design` (a check plugin's Distance between conductors…, and under unequal wind) | JSON (2026-10-27): `cases` (names), `circuits` (names, `null` every circuit), `scope` (2026-10-28, `ohl_app::check_ui::Scope`: the circuits and the routes and alignments; a file without it takes the circuits), `spacing`, `nearby`, `max_distance` (m), `choices` (the plugin's choices, indices), `wind_step` (Pa), `low_share`, `calculation` (2026-11-01), `local` (bool, 2026-11-03: Use local conditions; the old `overrides` ignored); missing fields keep the window's values |
| `app.offline_export` | `ohl-design` (Versions › Offline copy › Export working set for offline work…: written into the exported file right after it is written, 2026-11-23) | JSON (`ohl_app::offline_neighbours::ExportRecord`): `number` (the export's number on the server), `stale` (a change landed on the network while the file was written), `changed_meanwhile` (objects of the working set or within its reach changed meanwhile — not in the file) — the server's `OfflineExported` answer, read by the check windows on the file to say whether its neighbours were stale already when exported; absent (a file written by `ohl network export-working-set`): not known, said. Not part of the line, not in its revisions, not in a bundle |
| `app.surfaces`, `app.lidar_percent` | earlier builds only (since 2026-12-31 the ground is, without them, the surface of the checks, else the only one) | read when the user has no choice of their own yet (the ground and the surfaces shown; the share of the point cloud near the camera, %) |

Since 2026-11-10 `sheet` also holds `profile_lines` (`corridor`, `distance`, `lowest_arm`; none: the template's), `profile_distance` (m; none: the template's, else 10) and `profile_circuits` (circuit names; none: the template's, else every circuit with a system) — each left out when none, so older settings read and write the same. Since 2026-11-11 `sheet` also holds `name` (the name the files take in place of the route's; left out when empty); `ohl_drawing::export::Export` has `name` for it and `export::named` composes it with a route's or plan's own name when several are written.

`app.drawings.<project line>`: the drawing export settings of that project line as JSON (`ohl_app::drawings::DrawingSettings`: `formats` (names), `page` ("" or A0–A4; since 2026-10-22 any standard paper size of `ohl_drawing::paper::PAPER_SIZES`, `WIDTHxHEIGHT`, or `"optimised"`), `paper_sizes` (the sizes ticked, names; 2026-10-22), `mixed_sizes`, `same_paper`, `paper_orientation` (`both`, `landscape`, `portrait`), `hscale`, `vscale`, `range`, `from`, `to`, since 2026-12-13 `more_ranges` (further station ranges `[[from, to], …]`, m as shown, each its own series of sheets numbered on; written only when there are any; roadmap O26 part 4), `profile_only`, `clearance`, `all_cases`, `dpi`, `line_width` (m, also the Profile page's), `break_clearance` (mm), `elevations` ("off", "above" or "below"), `elevation_offset` (mm on paper), `elevation_rotation` (degrees), `preview`; since 2026-10-20 `side_offsets` (m), `plan_scale`, `logos` (`[{file, width}]`), `clearance_rule` (the clearance line from the ground rule), `markers`, `page` may be `"template"`, and `sheet` (`ohl_app::sheet_ui::SheetChoice`: `template` (choice key), `portrait`, `fields` (`values`, `per_sheet`, `revisions`), `versions` (`[{line, role, label}]`), `role`, `corridor`, `conductor_clearance`, `bands`, `elevation_scale`, `elevation_labels`, since 2026-10-22 `elevation_stick` (none: the template's) — labels `dimensions` and `arm_heights` too; since 2026-10-23 `circuit_cases`: per circuit key — a system's name; since 2026-12-07 a section without a system on a conductor path with one by its circuit's name (`drawings::circuit_keys`); "" for the earth wires (no system on their whole path) — `{drawn, stringing}`, each a case's name or none; `lidar_classes` (codes, comma separated; none: the template's), `background_drawings`, `background_photo` (the drawings and orthophotos under the plan; 2026-10-23), `key_map_drawings`, `key_map_photo` (under the key map; 2026-10-23) — each on, off or none: the template's), since 2026-12-07 `plan_submission` (the preset *Plan submission* of the drawn weather cases, `drawings::plan_submission`; written only when on), since 2026-12-13 `dxf_version` (`"R12"` or `"R2010"`; written only when chosen, none: the template's `[dxf] version`), since 2026-12-13 `plan_view` (`"straightened"` or `"true"`, the true plan; written only when chosen, none: the template's `[layout] plan_view`; O26 part 6); missing fields and values out of range take the defaults; absent: the defaults).

#### The objects of a project line (`model_object`)

One row per object of a project line — or, for a line kept as differences (schema 6, `vc_ref.base` set), per object it changed or added since its base revision, a **tombstone** (`gone` = 1, `json` `null`) per object of the base it deleted, and a **place** (`gone` = 2, `json` `null`: the base's object unchanged, at `ord`) per object of the base it holds at another place ([below](#project-lines-kept-as-differences-schema-6)); `kind` is `meta`, `route`, `alignment`, `alignment_point`, `structure`, `section`, `jumper`, `spacer`, `report` (`ohl_session::Kind`) — routes, alignments and alignment points are three kinds of row; span points, spreads and jumper points are inside their section's / jumper's row; `report`: a performed check (below), kept with the line, not part of it; `json` as in the line file; the line's settings are `meta` rows: `line` (`name`, `crs`, `height_datum` (schema 5, left out when none), `display`; projects before routes and alignments also an `alignment`, converted once when they open) and one row per setting — `systems`, `circuits` (2026-10-21), `creep_stretch`, `bimetallic`, `solver`, `defaults`, `circuit_starts`, `structure_loads`, `electrical`, `structure_groups` (2026-11-15) (`{"solver": …}` — a row put in another shape, e.g. `circuits` as a bare list, is refused since 2026-12-10: it would be stored and never read; `structure_loads` and `structure_groups` solve nothing again; an older project's load case sets are rewritten as `structure_groups` once when it opens, ols_meta `structure_groups` = 1; a project line kept as differences is upgraded on its whole state — base revision and rows — and what changes is written as its own rows, 2026-11-21) — so two users changing different settings keep both and undo their own; a change puts the rows that differ from the line it was made on (`line_settings_change`). Projects written before kept every setting in `line`: read with the rows over it, until a change writes the rows; **session schema 7** (O17's C3, part 2, 2026-12-10; `ohl_session::setting_objects`): the systems, circuits, structure groups and circuit starts are **objects, one per item** (kinds `system`, `circuit`, `structure_group`, `circuit_start`; the ids above; `json` the item as in the line file; `ord` its place in the list) — each list read as its row's items (projects written before) followed by its objects, so the line is the same; a new project, an import and an upgrade write objects (a list with an item without an id — an empty id or name, refused by the validation — stays a row); a user's command putting a row (`line_settings_change`, older clients) is turned into the puts and deletes of the objects that differ, the row deleted, and one putting an object of a list still in its row turns the row into objects first (an undo, a redo or a rollback puts a row as it is while its list has no objects, so undoing the turn puts the row back); a change of one circuit, system, group or start is a change of one object: applied in place (a system changed solves every section again, as a change of the row did; the checks reading them — `Line::groups_problem`, `Line::section_phases`, `Line::validate_circuits` — run on the line after, in the whole validation's order), merged, undone and kept in the history by itself; their edit rights are those of the line's settings (a grant of the row's name, `meta:circuits`; a network's right on the line's settings); an older program refuses a project of schema 7; spacers are in the spatial index (where their ends are), jumpers with their taps; `replace_line` keeps the replacing line's order.

#### Library files (`library` objects)

`model_object` rows of kind `library`, id `kind/name`, JSON `{"id",
"kind", "name", "text"}`: the project line's library files: `kind` `cables`, `structures`, `insulators`, `weather`, `loadcases`, `objects` (`project.ohlload`, the project's point and spread load types), `phase-distance` (an admin's copy of a `.ohlpd`), `rules` (`.ohlr`), `galloping` (`.ohlg`), `ambient` (`.ohlta`), `costs` (`.ohlcost`), `poles` (`.ohlp`), `femodels` (`.ohlfe`), `sections` (`.ohlsec`, the cross-section library), `bolts` (`.ohlb`, the bolt libraries; 2026-11-02), `plugin-parameters` (`<plugin>.toml`, the parameter files of the plugins; 2026-12-22; in `structures/Plugins/` of the working copies; a network enforces it by default, since the member checks read it), `foundations` (`.ohlfo`) and `grounds` (`.ohlgr`) (2026-12-23; in `structures/Foundations/` and `structures/Grounds/` of the working copies; not enforced by default: no result of the line reads them), `foundation-parts` (`.ohlfparts`, 2026-12-24; in `structures/FoundationParts/`; the same), `parts` (`.ohlparts`, the [parts libraries](#parts-library-ohlparts-and-the-bill-of-parts); 2026-12-13; in `parts/` of the working copies, read from there by the app's Bill of materials › Parts and by `ohl parts`; not among the kinds a network enforces by default, as the costs), `field-plans` (`.ohlfp`, the [field plan templates](#field-plan-template); 2026-11-02; in `field-plans/` of the working copies; also the Buildings (fields) window's setup: project setting `app.building_fields.<line>` — JSON `plugin`, `preset`, `parameters`, `plan`, since 2026-11-03 `building_classes` / `ground_classes` (point cloud classes ticked; absent: the plugin's roles), `building_codes` / `ground_codes` (survey codes ticked); the keys of 2026-11-02 `currents`, `earth_wires`, `towers`, `ground`, `out` are no longer read), `sheet-templates` (`.ohlsheet`, the drawings' sheet templates with their images embedded; 2026-10-20), `plugin-preset-edits` (`<plugin>.toml`, format `ohl-plugin-preset-edits` version 1: `plugin`, `[[edit]]` `item` — `rules:<preset>`, `weather:<preset>`, `sheet:<template>` —, `path` (keys; an array-of-tables element `name=<its name>`, else `#k`), `original` and `value` (TOML values: the plugin's when changed, the project's), `note?`: the project's values of a plugin's presets, applied when the presets and the plugin's sheet templates are read, `crate::preset_edits` in the app; 2026-10-25), `loads` (`*.loads.csv`: values typed over a structure's load table in the structure application, per structure type and per placed structure, [below](#structure-load-cases-load_case-ohlslc)); each project line has its own (a new line starts with those of the line it is made from); changed as logged commands (`put_library_file`, `delete_library_file`: undone as any change; `keep_library_files`: what the program does on its own — files next to the project copied in when it opens, an older form converted — logged as `library`, not undone by Undo); by the "library" edit grant; revisions keep them apart (`State::libraries`). Schema 3 kept them in a `library_file(kind, name, time, user, text)` table shared by all lines: copied into every line when the project opens, the table dropped (schema 2 kept frozen lines in `line_snapshot`: made lines, the table dropped; new files have neither table). When the project opens, the app copies in the kinds it lacks from next to the project (never the shipped libraries; `poles`, `femodels`, `loads` from its structure folder; `sections` from the `Sections/` folder next to it, else the files next to it; `bolts` from `Bolts/` in its structure folder) and writes each line's files to a working folder in OpenOHL's cache folder (`poles`, `femodels`, `loads` next to the `structures`; `bolts` in `structures/Bolts/`, where `BoltLibrary::beside` finds them for OHL-Structure and the structure checks — `ohl_app::model::library_folder`, the CLI's `PROJECT_LIBRARY_KINDS` alike; `sections` in its own folder), which it reads from then on; File › Export › Libraries writes the same folders (bolts in `structures/Bolts/`). Bolt libraries imported in OHL-Structure into `Bolts/` beside a working structure file are stored back (`structure_app::LIBRARY_EXTENSIONS` has `ohlb`; that folder is watched).

#### A route's library entries (session schema 9, 2026-12-11)

O17, C3's question 16 (built 2026-12-11, in active development, not
approved yet): a route of a country server's model may be pinned to
releases of its own of the wires, structure types and insulator
assemblies (`ohl_session::country::ROUTE_KINDS`; the other kinds stay the
model's, every route alike). Its **library set** is the model's library
files with the entries of its releases that differ laid over them. Each
entry that differs is kept **once** — whichever routes hold it at that
version — as a `model_object` row of kind `library`:

| Field | Meaning |
|---|---|
| id | `route:KIND/FILE#ENTRY@VERSION16` (`country::route_entry_id`) |
| `kind`, `file`, `entry`, `version` | the library kind, the release's file it is in, its id and its version (`country::version_of`, SHA-256 of its values written canonically) |
| `text` | a file holding that entry alone (`country::only_entry` of the release's file: its header kept) |
| `routes` | the routes whose set holds it, sorted; in a working set from a network, those its user may see |

An entry a route's release holds at the model's version is not stored
(the model's file holds it). The rows carry no `name`: they are never
read as library files (`Session::library_files`, the library windows,
the use index). Routes holding the same entries make one set (routes
pinned alike share it; `ohl_session::route_libraries_from`). The engine
reads each entry under a **qualified id** `ENTRY__VERSION12`
(`country::qualified_id`) from a file of its own named
`STEM__VERSION12.EXT` beside the model's files
(`Session::engine_library_files`: OHL-Design's working copies, the
command line's, the server's packages), and the line knows which route
takes which entries (`Line::route_libraries`, not stored in the line
file: made from these rows when the line is read). The rows change only
with the pins (`Session::library_pins_update_with`, one log entry of kind
`library_pins`; a user's command putting or deleting one is refused) and
with their route (`ohl_session::routes_moved`, since 2026-12-31): renamed,
they name it by its new id, in the rename's own log entry; deleted, they
stay, naming a route that is not there, and are read by nothing
(`Session::route_library_entries` leaves them out,
`Session::route_entries_kept` has them); a new route of that id takes them
off. Always the whole way (the line made again). No revision or tree holds
them: a state brought back (`Session::set_working`) leaves the rows as the
branch has them, and a branch made from a revision takes those of the
branch worked on (since 2026-12-31). Marked out of date are the
routes of every element using a changed entry **and of the structures it
stands on** (since 2026-12-27; before, a route's pins marked that route
alone). The rights read a row as the entry of its library file
(`rights::Target::object`: kind, file, entry), as the file itself. **An older program refuses
a project of schema 9** — it would solve those routes with the model's
entries; nothing in an older project changes when it opens (it has none).

#### What names a route by its id

What a rename of the route does to it (2026-12-31; built, in active
development, not approved yet). On a network: an edit of the main branch, in
its own unit of work.

| Where | Follows a rename | Why, or what then |
|---|---|---|
| an alignment's `route`, a structure's `routes` | yes | part of the rename |
| rights, a route's settings and protection (network) | yes | [rights and ids](server-security-review.md#rights-and-ids) |
| the route's own library entries (`route:…` rows) | yes | above; undo, redo and a merge too |
| `route_library_pins` (network) | yes | audited `library_pins.followed` |
| `working_sets`, `stale_routes` (project and `line_meta`) | yes | on the main branch |
| `branch_scopes` of the branch the route is renamed on | yes | a rename on main leaves the branches' own: they hold the route as it was when they were made, until main is merged into them |
| saved working sets (`working_set` rows) and the sets open now (network) | yes | where their owner may see the new id; else as they were |
| the structures a working set's part goes between (`structures` picks) | no | a structure renamed: the part is to be picked again |
| a branch's record (`route_branches`), its grants, approvals, submissions; the audit; the routes' histories (`vc_route_*`); log and stream | no | they say what was, under the ids of then |
| an offline working set taken before | no | its own copy; what differs is said when it is brought back |
| a check's rule file (`[check] routes`, `alignments`) and the scope ticked in a check's window | no | the check is refused, naming the route: tick the routes again |
| OHL-Design's own choices (ticks per branch, routes worked on or hidden, a sheet's or drawing's route) | no | tick or choose again (open) |

A change taken back or done again leaves a route what it was in the change
itself: a route renamed (and changed in the same step) is the same route, one
made for a deleted one under another id is not.

#### How project lines, revisions and the log fit together

- A **project line** is a branch: a `vc_ref` row of kind `branch`. Its
  working state is its `model_object` rows (with `line` = its name), laid
  over its base revision when `vc_ref.base` is set; its `spatial_index`
  rows carry the same `line`. `main` is always there.
- Every **command** writes, in one transaction, the objects it changes
  (`model_object`), one `oplog` row (with `line` = the line worked on)
  and the spatial index's changes. Nothing waits to be saved: the file
  is always up to date. Undo and redo find the user's last entry on that
  line (`undone_by` null) and apply its `inverse` as a new entry
  (`undoes` pointing back).
- A **revision** (`vc_revision`) is a frozen state of a line: its tree
  lists every object and library file by the SHA-256 of its text, the
  texts are in `vc_blob` (each once, however many revisions hold it).
  `commit` writes the blobs that are new, the tree, the revision, and
  moves the branch's `vc_ref.revision`; the revision's `seq` names the
  last log entry then. The log itself and the point clouds, surfaces,
  backgrounds, settings and users are not under version control.
- A **line kept as differences** (`vc_ref.base`) is read as its base
  revision's state with its rows over it ([below](#project-lines-kept-as-differences-schema-6)).
- A **tag** is a `vc_ref` row of kind `tag` naming a revision; a
  **review** (`vc_review`) names a branch, its target and the revision
  submitted.
- `vc_head` in `ols_meta` is the line the file opens on.
- Since schema 8 each revision is also **one change of the route
  histories** ([below](#route-histories-schema-8-2026-12-11)).

#### Route histories (schema 8, 2026-12-11)

O17's *Versions per route*, R1 (`ohl_session::route_histories`; built, in
active development, not approved yet). Each route keeps a history of its
own beside the history of the whole line:

- **What is on a route** — counted from the revision's state alone, so a
  revision made now and one derived later agree: the rules of shared
  towers (a structure on the routes it names, those of its tied alignment
  points and of every alignment within 5 m; a section on the routes all
  its structures share, else on all of theirs; a jumper and a spacer on
  their sections'); an electrical system on the routes of its sections; a
  circuit on those of the sections naming it (`circuit_name`, by id or
  name); a structure group on those of its structures; a circuit start
  (`SET@STRUCTURE`) on its structure's; an annotation on those of the
  structures and sections its anchors name. Anything else — the line's
  settings (`meta`), performed checks' reports, a system or group with no
  member — and the library files are in **the model's own history**
  (route `''`).
- A **route revision** (`vc_route_revision`) is the route's objects as a
  **split tree** (tree version 2, as [a network's revisions](#the-tables-column-by-column);
  in a project file too, so that a file and a network's model make the
  same ids): each object's kind, id, place among its kind in the whole
  line and value hash; the model's also its library files. `parents` its
  route's revisions before (JSON; a merge: the route's revision at each
  side when they differ). `id` = SHA-256 of the canonical JSON `{route,
  tree, parents, author, message, made}`, `made` the SHA-256 (hex) of
  what its change makes: the canonical JSON `{ROUTE: {"tree", "parents"},
  …}` over every route revision of the change (since 2026-12-12, no
  format step). Two changes from one base making the same route revision
  under one message by one user, but differing on another route, so make
  two; a route revision is one change's. Route revisions made before
  2026-12-12 keep their ids, of the rule of then, `{route, tree, parents,
  author, message}` (no marker: `check-routes` takes an id as valid by
  either rule; new and derived route revisions take today's). Under the
  rule of then such two changes made one route revision: the second
  change's row was dropped (`INSERT OR IGNORE`) and its revision missed
  the route — `check-routes` tells such a change ("its change misses
  route revisions") and the revision that differs. The one case left
  making the same id twice — the same change on every route from two
  revisions whose routes are the same (a merge changing nothing between
  them) — is refused when committed ("commit it with another message");
  a change derived for a revision of before keeps the stored row as
  before. An object on several routes has an entry in each route's tree
  (its value stored once, `vc_blob`).
- A **change** (`vc_change`) per revision of the whole line: `kind`
  `commit` or `merge` (two parents), its revision's author, time, message
  and `seq`, and a route revision for each route whose tree differs from
  the route's revision at the revision's first parent (a route whose
  objects all went: a revision with an empty tree). `id` = SHA-256 of
  `{revision, kind, routes}`. Written in the revision's unit of work.
- **A route's revision at a revision of the whole line**: that of the
  nearest change on its first-parent chain recording the route. Each
  route's `main` (`vc_route_ref`, kind `branch`) is its revision at the
  line's `main`, moved by a commit or merge on `main` (a fast-forward
  too).
- **Tags per route** (`vc_route_ref`, kind `tag`): `Session::tag_route`,
  by a designer whose working set, if any, holds the route; a name once
  per route, not `main`, without `:`; read back as `ROUTE:TAG`. A
  **network snapshot** (`vc_snapshot`): every route's `main` now, `routes`
  a JSON map route → route revision (routes whose objects all went left
  out), `id` = SHA-256 of `{routes}`; taken by an admin. A **tag of the
  whole line** gives each route a tag of its name and a snapshot of its
  name (made when the tag is, or at opening).
- **Rebuilt to the bit**: the objects of a revision are the union of its
  route revisions' trees, each object's entry the same on every route
  holding it, and its library files the model's
  (`Session::rebuild_revision`, `check_route_histories`, `ohl project
  check-routes`); since 2026-12-12 the check also takes every route
  revision's id from its content (either rule, above) and every change's
  id from the route revisions it holds (`{revision, kind, routes}`).
- **The log's routes** are worked out, not kept: a route revision's log
  entries are those after its first parent's `seq` up to its own that
  changed an object on the route before or after (`Session::route_log`).
- The history of the whole line, its branches (project lines), merges and
  reviews stay as they are; branches over routes are R2 (below).
- **Made when a model opens** (R1's question 20, 2026-12-11): a network's
  server makes the route tries of the line (`Session::index_route_trees`,
  beside `index_trees`) when it opens or reads a model again, so that the
  first commit after costs what changed. Nothing stored.
- **Node texts** (R1's question 19, 2026-12-11): the split trees' node
  texts (leaf `{"e":[[kind,id,ord,hash],…]}`, inner `{"c":[[digit,hash],…]}`,
  root `{"libraries":[…],"objects":hash|null,"v":2}`) are written
  directly, byte for byte the canonical JSON they were before (tested
  against it, escapes included), and each made once for its hash and its
  blob. The same trees, revisions and ids as before.

#### Branches over routes (no format step, 2026-12-11)

O17's *Versions per route*, R2 (`ohl_session::route_branches`; built, in
active development, not approved yet). A **branch over routes** is a
project line ([lines kept as differences](#project-lines-kept-as-differences-schema-6):
its rows over the revision it starts from, nothing else) with a record in
`ols_meta` key `route_branches` (JSON, by name):

```text
{NAME: {"by": user, "description": text (optional),
        "covered": [route, …],         -- the routes it covers
        "from": revision,              -- the whole line's revision its bases are taken at
        "bases": {route: route revision, …},   -- each route's head at `from`
        "parent": branch (optional),   -- a stage: the branch it was made from
        "state": "open" | "stage" | "merged" | "dropped",
        "merged": [route, …] (optional)}}      -- routes merged by group already
```

- Its line is also a branch over a working set (`branch_scopes`, its
  covered routes), so that the rules of shared towers decide its edits.
- **What it changed**, per route: the route trees of its head (the route
  heads at its head revision) against its bases' trees — read from the
  route histories alone. Routes changed but not covered: the routes it
  **reaches**; routes sharing a changed object: one **merge group** (the
  model's own history, `''`, joins every group). Changes not committed
  are not counted.
- **Merged into the mains** (from the main line): per route of the group,
  what differs between the base and each side (route trees); those
  objects' base entries from the base trees (else from `from`'s tree),
  ours from the main line, theirs from the branch's line, merged by the
  merge engine of whole states, laid over the main line and validated
  whole. One revision of the whole line: two parents (main, the branch's
  head) when every route it changed is merged, else one; each route
  revision the merge makes has the branch's route revision as its second
  parent either way (`Whole::routes_from`). A group merged leaves
  `covered` and joins `merged`.
- **Bring in**: the whole line's merge from main (a stage's: from its
  parent while open) into the branch; `from` and `bases` moved to the
  heads brought in, `merged` emptied.
- A file with this key opens in older builds as before (the key is
  ignored; the line is an ordinary project line).
- **Routes read live** (R2's question 21, built with R3, 2026-12-11; no
  format step): when the branch is worked on (`checkout`, the desktop
  app's line switch) and before it brings in, each route it neither
  covers, changed nor merged whose main moved on, and none of whose
  objects changed on main lies on a route held at its base, is taken
  from its main into the branch's working state — one `oplog` entry of
  kind `live`, no revision — and its `bases` entry moves to the route's
  main. The branch's next commit carries those objects; its work against
  the moved base is then empty on that route. **What it changed** is read
  object by object since R3: an object only joining or leaving a route
  (its value the same at the bases and the head) is no change of it; the
  route still counts as changed (its route revision changes). An object
  only **moved in its list** (another `ord`, the same value hash:
  `trees::same_value`) is no change at all since 2026-12-14: it neither
  changes nor reaches its routes (`route_branch_work`, the merge groups,
  the overlaps) and the page does not count it, nor do the rules of
  shared towers refuse it on another route (`check_shared`, rule 0); the
  route trees still hold its new place (a route revision is still made
  for it, so that a revision is rebuilt to the bit).
- **The page *What this branch changes*** (R3, `ohl_session::branch_page`)
  is kept in memory only (per session: the objects differing from the
  bases with their value hashes and routes, the overlap index); nothing
  is stored. Its JSON (`ohl project branch-summary --json`) is
  `BranchPage`: `branch`, `by`, `description`, `state`, `parent`?,
  `from`, `head`?, `uncommitted`, `covered`, `reached`, `merged`,
  `alignments`, `groups`, `reads` (`route`, `read`: `live`, `behind`,
  `changed`, `merged`), `counts` (`kind`, `added`, `changed`, `deleted`,
  `replaced`), `objects` (`kind`, `id`, `how`, `routes`), `replaced`
  (`old`, `new`, `distance`, `sections`), `sections`, `structures`,
  `libraries` (`kind`, `name`, `how`: `added`, `changed`, `removed`,
  `renamed`, `was`?), `entries_used`, `shared` (`structure`, `routes`,
  `reached`, `review`), `circuits` (`circuit`, `routes`, `sections`),
  `overlaps` (`branch`, `objects`), `hidden`; with `--checks` also
  `checks` (`report`, `title`, `main`?, `branch`?, `run_on_branch`,
  `state`), with `--impact` also `impact` (text).

#### Rights on branches over routes (no format step, 2026-12-11)

O17's *Versions per route*, R4 (`ohl_session::branch_rights`, and the
network's side in `ohl_session::rights`; built, in active development,
not approved yet). Three more `ols_meta` keys (JSON) of a project file:

```text
branch_grants:      {"next": n,                 -- the last grant's number
                     "grants": [{"id": n, "by": giver, "time": UTC,
                                 "grant": Grant}]}       -- Grant with "branch" and "routes"
route_approvals:    {BRANCH: [{"route": route ("" the model's own history),
                               "tree": the branch head's route tree when decided,
                               "user", "time", "approve": bool,
                               "comment" (optional)}, …]}
route_submissions: {"branch": {"route": {"tree", "user", "time", "note" (optional)}, …}, …}
route_branch_audit: [{"time", "user", "branch", "act", "detail" (optional)}, …]
```

- **`Grant`** (the edit grants' JSON, also in `Op::Grant`) gains two
  optional fields: `branch` (a branch over routes: the grant counts on it
  only, kept in `branch_grants`, never in `edit_grant`) and `routes` (the
  routes it is given on; filled with the branch's covered routes when
  given without). A grant without `branch` is as before and may not name
  routes.
- **Members**: a user is a member of a branch when a grant in
  `branch_grants` names the branch and them (or `role:ROLE` of their
  role). Its numbers are its own (taken back by branch and number).
- **Approvals**: the latest decision of each user per (branch, route)
  counts; it holds while `tree` equals the branch head's tree of that
  route now (route histories, [schema 8](#route-histories-schema-8-2026-12-11)),
  else it has **lapsed**. Needed on every route the branch changed when
  the main line is protected. The review itself is a `vc_review` row
  (branch into `main`) whose notes (`vc_review_note`) repeat each decision
  with its routes; its state is `approved` once every route needing it is
  and none is rejected (`open` again with the next commit on the branch),
  `rejected` when the whole review is rejected (closed), `merged` when the
  branch is merged whole.
- **Rejects** (2026-12-25, no format step): a decision with `approve`
  false counts for its route while `tree` holds and no approval of that
  route comes after it in the list. While it counts, the route needs an
  approval whether or not the main is protected, and nothing merges it.
  Before, one reject set the review `rejected`; a file of then is read by
  the new rule.
- **`route_submissions`** (additive, 2026-12-25): a route's part submitted
  again alone, while `tree` holds; taken out by the next decision on the
  route or when the branch is submitted whole. An older build ignores it.
- **Audit acts**: `made`, `widened`, `narrowed`, `granted`, `extended`,
  `revoked`, `submitted`, `approved`, `rejected`, `merged`, `kept as a
  stage`, `open`, `dropped`, `closed`.
- An older build ignores the three keys (and so the rights on branches:
  every designer works on every branch there, as before R4) and refuses a
  `Grant` with `branch` in an operation (unknown field). No session schema
  step marks such a file (decided 2026-12-11, R4's question 37): a project
  file's rights are as strong as the file (ADR-0005), and the builds before
  R4 are pre-releases.
- **On a network** (session functions the server will call from R5):
  `Scope` gains `branch` (a scope on a branch names a route; a library
  scope never names a branch), `Target` gains `Branch` (a branch's own
  acts) and `OnBranch` (a target asked on a branch; `BranchRef`: model,
  name, maker, routes). The network's `assignment` table has no column
  for it yet: its store refuses a scope with a branch until R5's network
  schema step.
- **Project operations** (R2's question 25, 2026-12-11; additive,
  protocol 4 kept; `ohl_server::Op`): `tag_route` (`route` — `''` the
  model's own history —, `name`, `at`?: a route revision or
  `ROUTE:TAG`, default the route's main, `note`?), `take_snapshot`
  (`name`, `note`?; admins), `create_route_branch` (`name`, `routes`,
  `from`: `main`, a tag or revision, or another branch over routes,
  `description`?), `widen_route_branch` and `narrow_route_branch`
  (`name`, `route`), `set_route_branch_state` (`name`, `state`: `open`,
  `stage` or `dropped`), `close_stage` (`name`, `tag`),
  `merge_route_branch` (`name`, `routes`?: a merge group — none: all at
  once —, `message`?, `choices`?; carried out on the main line, whichever
  line it is asked from) and `bring_in_route_branch` (`name`,
  `choices`?; carried out on the branch). OHL-Design's Routes page sends
  them on a project file (the page only reads when joined); a network's
  server refuses them until rights on branches (R4) and its own part
  (R5) are built.

#### What the session keeps in memory, and how a command changes it (2026-11-18, country server phase 3)

Nothing of this is stored: the file is the same as before.

- Per project line: its objects (`(kind, id)` → ord, version, JSON),
  the **line** made of them (`ohl_line::Line`), its spatial index entries
  and, for the line worked on, its **reference index**
  (`ohl_line::index::LineIndex`, made when the file opens): per kind, id
  → place in the line's list; per target — an object `(kind, id)` or a
  structure's wire point `(structure, set)` — the objects referring to
  it (`Item::targets`: an alignment its route and points, an alignment
  point its structure, a structure its routes, a section its structures
  and wire points, a jumper its ends' structures and wire points, the
  section or jumper it taps and its support clamps' structures, a spacer
  its two sections); the sections with a span point placed by station.
- Since 2026-11-20, for the line worked on, its **place index**
  (`ohl_session::places`, made when a working set's extent first needs
  it): each structure's routes (as the rules of shared towers count
  them) and the structures of each route, the structures by cell of a
  1 km grid in plan, and an upper bound of the longest span. An extent
  looks at its candidates only, each tested as by the whole scan
  (`Session::set_whole_scan` compares both ways). Kept up to date by the
  commands applied in place (structures placed again, spans measured);
  dropped on a change of routes, alignments, their points or the
  settings, a line made whole, a unit of work put back.
- A command is **applied in place** (`ohl_session::in_place`): the
  objects it puts and deletes change in the map, the line's objects
  changed are read again from their JSON and put in the line where their
  `ord` places them (a section a changed spacer ends on is read again
  too: its bare end gets its clamp), the circuit starts follow, the line
  is validated **locally** (`Line::validate_local`: the objects changed
  and those whose checks read them — every check and its reach in
  `ohl_line::validate`'s notes), the dirty sections come from the
  objects changed (`ohl_line::diff::sections_to_solve_again_local`), the
  index entries of the objects whose bounds may change are worked out
  again (`spatial::entry_of`). The same line, refusals, log rows and
  index rows as the whole way.
- **The whole way** (as before: every object read again into a new line,
  validated whole, the dirty sections from the two lines, the whole
  index worked out) is taken for the import, a change of the line's
  settings (`meta` rows; not the systems, circuits, structure groups and
  circuit starts kept as objects since session schema 7 — a list still in
  its row goes the whole way once, when its first change turns it into
  objects; a change of the groups while load case sets of before
  2026-11-15 are stored), an object in a form of older files (routes of
  version 2, alignments of version 3, a structure's own load case sets,
  a section's circuit name no circuit has, or a line whose circuits were
  given when it was read), and commands changing more than 2 000 line
  objects plus an eighth of the line (`in_place::WHOLE_ABOVE`).
- A refused command, and every command of a unit of work that fails,
  is put back from its journal (the objects, the line's objects and the
  index entries as they were); a command the whole way keeps the state it
  replaced, as before.
- `Applied::whole` (2026-11-19, O42) says which way a command went. The
  desktop keeps its own line (structure types resolved) in step the same
  way (`ohl-app`'s `in_place`): after a command applied in place it takes
  only the objects changed from the session's line (a structure resolved
  alone: `ohl_line::library::resolve_structure`), with its own reference
  index, validated locally; a command the whole way, a settings or
  library change, or a line replaced meanwhile makes the desktop's line
  again whole, as before (said in the edit's report). Nothing stored
  changes.

#### A part of a line (`ols_meta` key `part`, 2026-11-18)

`Session::write_part` writes a working set — the objects asked for and
what they refer to (`Item::targets`, all the way: the context) — with
the line's settings and its library files into a new project file (one
import, the library files one more entry); `ols_meta` `part` holds the
working set as JSON (`[[kind, id], …]`). A session opened on such a file
(`Session::part`) works like any other over fewer objects, but changes
no object of the context and refuses deletions and renames (and what is
made of them): what they take with them may be outside the part. A
program that does not know the key opens the file as a project of its
own.

Since phase 8 a part also records, for each structure of its working set,
the objects of the whole line using it that it does not hold (`ols_meta`
`part_users`, below): the rules of shared towers are checked against
them in the part (their own validation is not: the whole line's session
has the last word).

#### A working set's replica (phase 6, 2026-11-19)

A desktop joining a network with a working set
(`ohl_session::working_set`, [ADR-0013](../adr/0013-country-server.md);
built, in active development, not approved yet) gets a project file of
today's format (schema 6, no table or column added) holding a part of
the model, written by `Session::write_replica` from the server's rows:

- its objects **as the server holds them** — the JSON text and the place
  (`ord`) of each — written as one import (`Command::Put` with the server's
  `ord`), so its order is the server's and an object taken later keeps
  its place; since 2026-11-19 (the decision on phase 6) the
  import's **log entry has an empty command and inverse**
  (`ohl_session::EMPTY_COMMAND`, `{"op":"batch","commands":[]}`, as the
  network's import writes it): each object is stored once, in its object
  row, not again in the log (an import cannot be undone, so nothing reads
  its command back; the entry still lists the objects it wrote with their
  versions). A replica written before keeps its full command and reads as
  before. The objects: the working set (`ols_meta` `part`, as above), its context
  (what it refers to, all the way; the routes it is on with their
  alignments and points; what those refer to), the model's settings
  (`meta` objects) and its library files;
- `part_users` (as above), and the network's keys: `network.name`,
  `network.line` (the model's code), `network.position` (the stream's
  position it holds, JSON `{seq, step}`), `network.working_set` (JSON
  `{name?, model, picks: [Pick, …]}`; `Pick` is `{"pick": "route",
  route}`, `{"pick": "stations", route, alignment?, from, to}`,
  `{"pick": "structures", route, from, to}` or `{"pick": "area",
  polygon: [[x, y], …]}`).

It is fed by rows (`Rows {puts: [Row {kind, id, ord, value}], deletes:
[[kind, id]], wanted?, users?}`), taken by `Session::take_rows` as one
log entry of kind `network` in the replica, without cascade (the server
validated them on the whole model); `wanted` and `users` rewrite `part`
and `part_users`. A replica joining again says what it holds with a hash
of each object's JSON (`object_hash`: 64-bit FNV-1a of the text serde
writes) and gets only what differs. A program that does not know these
keys opens the file as a part of a line.

#### An offline working set (phase 12, 2026-11-20)

(`ohl_session::offline`, [ADR-0013](../adr/0013-country-server.md#offline-working-sets);
built, in active development, not approved yet.) A project file of
today's format written by a network's server: a part of the line
([above](#a-part-of-a-line-ols_meta-key-part-2026-11-18)) — `part` the
working set (editable), every other object read-only: its context (as a
replica's) and the line's own sections within the export's area with
what solving each reads; `part_users` as a replica's (filtered by the
rights). Its first revision is the **export's revision** (`network.offline`
`export`, by its exporter, message "Offline working set N of USER: … (from
revision R, TIME)"), the exported state; the server keeps its tree's text
(`offline_export.tree`). R, its base, is the model's main revision; when
main holds changes not yet recorded, the server records them first as a
revision of main by **`network:server`** (since 2026-11-23; a name no
user can have — users' names hold no `:` —; message "Recorded by the
network's server for an offline working set of USER"; audited as
*server revision* under the exporter's name). Other lines' neighbours are not objects of the
file: they are in `network.neighbours` (read by `ohl network
check-offline` and, since 2026-11-23, by OHL-Design's check windows on
the file — `ohl_app::offline_neighbours`, each line's wire library built
as the network's checks build it, `ohl_server::offline_checks::neighbour_wires`:
the Clearances window's rules to other lines take their wires; Structure
loads, the fields and plugins name the lines near and say NOT ALL
CHECKED). OHL-Design keeps the server's answer on the export in the
application setting `app.offline_export` ([above](#the-applications-settings-setting)). The work comes back as a **bundle** (the bundle format,
`ohl_session::versions::Bundle`) holding only the main line's revisions
since the export's and the blobs they need that the export does not hold
(an object as exported stays behind) — `Session::offline_bundle`;
uncommitted changes refuse it.

#### Exports of chosen routes and the work coming back (C4, 2026-12-12)

Built 2026-12-12 (in active development, not approved yet; [ADR-0013](../adr/0013-country-server.md),
the [decision log](decisions.md#2026-12-12-built-c4-exports-of-chosen-routes-and-the-work-coming-back-o17)).
The project file's format is unchanged: an export of chosen routes is an
offline working set (above) whose picks are whole routes
(`ohl network export-routes`). New:

- **The perimeter** (`ohl_session::working_set`): a working set's
  extent takes in, read-only and whole, every section of another route
  within the network's `perimeter_m` (100 m by default) of its own
  structures and spans, with what solving each reads (its structures,
  wires, route and the route's parameters) — the section beyond the
  meeting point in full. `ExtentSummary` gains `perimeter_m`,
  `perimeter_sections` and `met` (the routes met); `Extent` gains `near`
  (what the perimeter alone takes in). When its user may not see all of
  it, the perimeter is left out whole and counted (`left_out`), nothing
  named.
- **`network.offline`** gains `route_revisions` (route → its revision at
  the base, the export's record) and `perimeter_m` (both absent in files
  of before: read as none).
- **The work coming back** (`ohl network import-branches`, the server's
  `import_branches`; protocol messages `import_branches` /
  `branches_imported`): each project line of the file that changed since
  the export becomes a **branch over the export's routes**
  (`CreateRouteBranch` from the export's base, its bases the recorded
  route revisions; record `route_branches` as [above](#route-histories-schema-8-2026-12-11)),
  named `FILE-PROJECTLINE` (`-2`, `-3` … when taken), its maker the
  importing user; the line's changes since the export one logged
  command and one revision on it — never on main. An object the file
  added under an id the model has is renamed `BRANCH-id` (what refers to
  it following, on a scratch copy of the file); library files changed
  and read-only objects changed are left out, each listed; the head
  brought back is recorded in `offline_export.brought_back` (a line
  brought back twice is refused, naming its branch). A line refused
  leaves nothing (its branch, if made, deleted with its record).
- **A branch deleted** (`Session::delete_line`) takes its record in
  `route_branches` with it, in the same unit; refused while a stage is
  made from it.

#### Towers shared by several routes (2026-11-18)

Country server phase 8 (`ohl_session::shared`; [ADR-0013](../adr/0013-country-server.md),
the [decision log](decisions.md#2026-11-18-country-server-phase-8)). No
table, no object row and no log column changes; the keys are written
only while they hold something — a project without working sets has
none of them and is written exactly as before.

| Key | Written by | Value |
|---|---|---|
| `working_sets` | `Session::set_working_set(user, Some(routes))` (deleted when the last one is taken back with `None`) | `{user: [route id, …]}` (`BTreeMap<String, BTreeSet<String>>`): the routes each user edits; a user not listed edits every route |
| `stale_routes` | a command of a user with a working set that only moves another route (in the command's own step, after its log entry: `Session::write_stale`); `Session::clear_stale(user, route)`, and on a server `Session::mark_up_to_date(user, route, seen)`, takes a route off (the key deleted with the last) | `{route id: Stale}`; `Stale {count, since, notices}`: `count` the notices since the route was last marked up to date, `since` the log entry of the first, `notices` the latest 20 (`NOTICES_KEPT`), oldest first, each `Notice {seq, user, what}` (`what`: "T12 moved 0.80 m", "T12 height changed +1.00 m, its strings or wire points changed", "alignment point P4 moved 0.50 m", "the line's settings or library files changed") |
| `part_users` | `Session::write_part` (only when some structure of the working set has such users) | `{structure id: [User, …]}`; `User {kind, id, routes, sets, clamps, tied}`: a section, jumper or alignment point of the whole line using the structure, its routes, the structure's sets it ends on or passes through, the wire points (no set) holding its support clamps, `tied` for an alignment point tied to it (the empty fields left out) |

The log entry of a command that marks routes out of date says so in its
`note` ("shared towers: route Y's results are out of date (T12 moved
0.80 m)"), joined with the note it had; `Applied::notice` gives the same
words to the caller. A merge's connection conflicts
(`shared::connection_conflicts`) are ordinary `Conflict`s with the key of
the whole structure (`structure:T12`) — no new field.

What a working set means for a command (the routes of objects, the rules
1–8, what is allowed and marked stale, typed structures, protected
project lines) is in the module's notes and the decision log.

#### Joining another project's routes (2026-11-25)

`ohl_session::join` (OHL-Design's File › Join routes from another
project…, `ohl project join`; the [decision log](decisions.md#2026-11-25-one-model-per-line-the-join-routes-command-built)).
**No format change**: no table, column, `ols_meta` key or object field is
added; the project file's schema and the line file's version stay.

- The other file is read with `SqliteStore::copy_in_memory` (without its
  LiDAR points, which a join does not take) and a session
  on it (its main project line); renames are applied there with the
  session's `rename` and `rename_system` commands (circuits and structure
  groups on its exported line), then its objects are appended to the open
  project's line (`JoinPlan::line`).
- The join is **one log entry** of the open project: `batch` of the
  library files changed (`put` of `library` objects, as
  `Session::library_puts` makes them) and `replace_line` with the merged
  line — undone at once. Then `Session::commit` with the message
  `joined routes from FILE` (one revision on the project line worked on).
- A merged twin is one `structure` object (the open project's, unchanged
  unless its `routes` had to be given: listed); the other line's
  `SectionPoint`s (sections, jumper ends, `circuit_starts`) name it with
  the set of its wire point of the same label; `JumperClamp.structure`
  and tied `AlignmentPoint.structure` name it too.
- Shared with the network import (`ohl_store_pg::import`): `NETWORK_KINDS`,
  `TWIN_TOLERANCE`, `fresh_id`, `check_prefix`, `twin_distance`,
  `match_entry` (`EntryMatch`), re-exported where the import used its own.

### Project lines kept as differences (schema 6)

A project line started since schema 6 (`Session::create_line`,
`ohl_session::lines`) records the revision it starts from as its
**base** (`vc_ref.base`: the revision recorded on the line it is made
from, or the revision or tag it is made from) and keeps in
`model_object` only what differs from it: the objects it changes or adds
(with their place and version) and a tombstone for each object of the
base it deletes. Starting a line writes no object row and no spatial
index row; only the library files the line it comes from holds in
another order than a revision places them (by kind and name) get a
**place** row each (`gone` = 2, no JSON: the base's file at its own
place; on a real project 401 such rows, 1.6 kB, where whole copies took
23 MB).

- **Reading a line**: the base revision's objects (version 1) and
  library files (`library` objects placed by kind and name), the line's
  rows laid over them, its places applied, its tombstones taken out. A line without a base
  — the main line, every line of a project of schema 5 or before — keeps
  all its objects and is read as before; nothing is rewritten when an
  older project opens (only `model_object.gone` and `vc_ref.base` are
  added). The objects' upgrades of an older project (routes and
  alignments, alignment points, structure groups: done once, ols_meta
  `routes_alignments`, `alignment_points`, `structure_groups`) upgrade a
  line with a base on its whole state, its rows laid over its base, and
  write what changes as its own rows (an object changed: a row; one left
  out: a tombstone when the base holds it); its rows alone are never
  taken for a line (2026-11-21: they were, and a project of before
  2026-11-15 with such a line was refused, "the project has no line").
  The upgrades are marked done once every line is upgraded. Branches of schema 2 without a working state of their own get
  their revision as base (with tombstones for its library files: such
  branches always started without them).
- **At rest** (2026-12-25; a network's models only, nothing stored
  changes): such a line is not opened with the model. It is made when
  something is done on it: its base's objects read along the main line's,
  its rows laid over them, and its line, reference index and index
  entries copied from the main line's with what differs brought in as a
  command's changes are (`ohl_session::in_place::line_like`; made of
  every object instead where the line's own settings differ or more than
  2 000 objects do). The server lets go of it again
  (`Session::rest_lines`): at once when it was only read, else after 10
  minutes without work on it, and beyond the 16 worked on last. What a
  branch changed since a revision, and whether it holds changes not
  committed, is read from its rows alone; the server does so for every
  branch after its start, in steps behind the users' requests. A project
  file opens every line as before.
- **Writing**: every command writes the objects it changes as before;
  an object deleted from a line with a base leaves a tombstone (from a
  line without one, its row is deleted). Undo, redo, rollback, checkout,
  merge, bring-in, revert, roll-back and bundle imports are commands, so
  they write the same way. The overlay is bounded by the objects the
  line ever changed; it is not compacted onto a newer revision (that
  would reset the versions of the objects it holds).
- **The base is immutable**: revisions are never deleted, so deleting
  or renaming the line a line came from changes nothing of it; renaming
  a line moves its rows, deleting it deletes them.
- **Versions**: objects read from the base are at version 1, so a new
  line's objects start again at version 1 (they kept the source line's
  before); conflicts of undo are judged by content, not by version.
- **Lines made from a revision** (or a bundle's head) start with that
  revision's line **and library files** (decided 2026-10-23; they started
  without the library files before). A line's library files are read by
  `Session::line_library_files` (the current line's by
  `Session::library_files`), with its routes' versions of an entry by
  `Session::line_engine_library_files`; the app reads and solves a project line
  shown with its own where they differ (`Model::line_libraries`).
- **Memory**: an object's JSON is held once (`Arc`) by the lines that
  hold it alike (a line started shares its source's; lines read from the
  file are matched object by object, bit for bit).
- An older program refuses a project of schema 6 (it would read a line
  kept as differences as nearly empty).

### Inspecting a project file with `sqlite3`

The project file is an ordinary SQLite database, so the `sqlite3` shell
reads it. Open it **read-only** (`-readonly`), preferably on a copy or
with the programs closed: a row changed by hand bypasses the session's
checks, the log and undo, and can leave a line the program refuses. Every
change goes through a command (`ohl project apply`).

```bash
sqlite3 -readonly project.ohl
```

```sql
.tables
-- The schema numbers, the grid, the line the file opens on, the settings.
SELECT key, value FROM ols_meta ORDER BY key;
-- The project lines (branches) and tags, their last revision and base.
SELECT name, kind, substr(revision, 1, 10) AS revision, protected, user,
       substr(base, 1, 10) AS base
FROM vc_ref ORDER BY kind, name;
-- Rows per line and kind: objects, tombstones (gone = 1), places (gone = 2).
SELECT line, kind, COUNT(*) AS rows, SUM(gone = 1) AS tombstones, SUM(gone = 2) AS places
FROM model_object GROUP BY line, kind;
-- One object's JSON (fields with json_extract).
SELECT version, json_extract(json, '$.position') FROM model_object
WHERE line = 'main' AND kind = 'structure' AND id = 'T2';
-- What a line kept as differences changed against its base revision.
SELECT o.line, o.kind, o.id, o.version,
       CASE o.gone WHEN 0 THEN 'changed or added' WHEN 1 THEN 'deleted' ELSE 'other place' END AS what
FROM model_object o JOIN vc_ref r ON r.name = o.line AND r.kind = 'branch'
WHERE r.base IS NOT NULL ORDER BY o.line, o.kind, o.id;
-- The operation log, newest first.
SELECT seq, time, user, kind, line, objects, sections, undoes, undone_by, note
FROM oplog ORDER BY seq DESC LIMIT 20;
-- The objects of one log entry, one per row.
SELECT value FROM json_each((SELECT objects FROM oplog WHERE seq = 2));
-- The revisions, newest first.
SELECT substr(id, 1, 10) AS id, parents, author, time, message, seq
FROM vc_revision ORDER BY time DESC;
-- Library files of each line (a line kept as differences: only those it changed).
SELECT line, json_extract(json, '$.kind') AS kind, json_extract(json, '$.name') AS name,
       length(json_extract(json, '$.text')) AS chars
FROM model_object WHERE kind = 'library' AND gone = 0;
-- Objects of a line whose plan bounds touch an area (the spatial index).
SELECT kind, id, level, tx, ty FROM spatial_index
WHERE line = 'main' AND xmax >= 0 AND xmin <= 500 AND ymax >= -50 AND ymin <= 50;
-- Surfaces, point clouds, backgrounds (the point-cloud and background tables
-- exist once their store has opened the file).
SELECT name, user, source, points, triangles FROM surface;
SELECT name, crs, scale, chunk_size, points FROM pointcloud;
SELECT layer, name, width, height, levels FROM background_image;
SELECT name, source, items FROM background_drawing;
```

What `sqlite3` alone cannot show: the blobs (`vc_blob.data`, `surface.data`,
the point blocks, the drawings) are zstd-compressed, and a line kept as
differences has only its changes in `model_object` — its whole state is
the base revision's (in `vc_blob`) with them laid over it. For those use
the programs: `ohl project checkout` and `ohl project export` (a line's
whole state as a line file), `ohl project history`, `diff` and `log`,
`ohl surface export`, `ohl pointcloud info` and `export`.

### Annotations (`ohl_session::annotations`, 2026-10-25)

Measurements kept and notes: a `model_object` of kind `annotation` on the
project line, **apart from the line** like a report — not in
`ohl_line::Line`, its hash, the line file or the line state the checks
compare (`check_state` leaves them out), kept by `replace_line`, not
limited by restricted edit grants; **shared** (every user's, each with
its author); put and deleted by the ordinary `put` / `delete` commands
(logged, undoable). **Who** (2026-11-14): a designer or admin puts and
deletes any; a **viewer** only those whose `author` is them — a command
of nothing but such puts and deletes (`annotations::own_only`), and
undo or redo of a log entry that changed annotations alone
(`Session::apply`, `undo`, `redo`; on a server the same). **Deleted with what they are attached to**: a command
that leaves an anchor without its object (a structure, section, span,
jumper, wire point, span point or alignment point deleted) deletes the
annotation in the same log entry, so one undo brings both back.

`Annotation`: `id` (unique on the line; the app writes `user-n`), `kind`
(`dimension`, `leader`, `note`), `tool` (a dimension's measurement:
`distance`, `height`, `stations`, `wire_to_wire`, `clearance`, `wire_to_object`, `angle` — three anchors, the vertex second, 2026-11-04), `anchors` (a dimension: as many as its
measurement takes; a note: one), `text`, `author`, `time` (UTC), `last`
(`value`, `unit`, `case`: the value when kept, for a reader without the
solved line). An `Anchor` is tagged by `on`: `structure` (`structure`:
its base), `on_structure` (`structure`, `offset` from its base: E, N, H —
a point of its members; it follows the structure moved, not turned),
`attachment` (`structure`, `set`), `wire` (`section`, `span`
from 0, `fraction` of the wire's length 0–1, in the case measured),
`jumper` (`jumper`, `fraction`), `span_point` (`section`, `label`),
`alignment_point` (`id`), `lidar` (`at` E, N, H, `class`), `point` (`at`,
`what`). Checked when put: it reads, the id matches, the anchors are as
many as its kind takes, fractions within 0–1. Unknown fields refused.

**Sheet annotations** (2026-12-13, roadmap O26 item 1): lines, arrows,
clouds, dimensions and texts drawn by hand on a route's profile sheets
(the Sheet preview window places them), kept as annotations of `kind`
`sheet` — the same objects, rights, undo, server sharing and merges.
`tool` is the shape: `line`, `arrow` (its head at the second anchor, its
text at the first), `cloud` (two opposite corners), `dimension` (its two
ends; `text` in place of the length measured) — two anchors each — or
`text` (one anchor, a `text` required); `size` (new, optional) the text
size in mm on paper, 1 to 20 (none: 2.5). Its anchors are all of one of
three new kinds, of one route: `plan` (`route`: the drawn route's
alignment id, `along`: m along the route from its start — the drawing's
distance before the alignment's start station and equations —,
`offset`: m, right positive), `profile` (`route`, `along`, `height`: m),
`paper` (`route`, `along`: the distance whose sheet holds it, the
middle of the sheet it was placed on, `at`: mm from the paper's top left
corner, right and down) — so an annotation stays on its sheet when the
sheet set is made again with other stations, paper or scales
(`ohl_drawing::annotation`). Such an anchor's object is the route's
`alignment`: the alignment deleted, its sheet annotations go in the same
entry. `Session::annotations` leaves sheet annotations out;
`Session::sheet_annotations` gives them. A measurement or a note with a
sheet anchor is refused. No session schema change: older projects read
as before; an older program leaves a sheet annotation out (it does not
read) and its server refuses one put.

**Sheet tables** (2026-12-13, roadmap O26 item 2): `tool` `table` (in
`SHEET_SHAPES`): two `paper` anchors, the opposite corners of the room
it may take (refused in the plan or the profile), its `text` the table's
source (required): `bom` (the bill of materials of the sheet's
structures), `parts` (their bill of parts, 2026-12-13), `heights` (their heights) or `report:<name>` (the check
report of that name on the project line); `size` its text size (none:
2 mm). Only the source is kept, never rows: they are made each time the
sheets are drawn (`ohl_reports::sheet_tables::tables` → the drawing's
`Options::tables`, `ohl_drawing::inset::Tables` = source key →
`SheetTable { title, table: ohl_document::Table, structures: per-row
structure ids (a table of the sheet's structures) or none (of the whole
line), merge: (count column, list column), out_of_date: words }` or why
not), drawn by `ohl_drawing::inset` on layer `OHL_TABLES`. A report's
table is out of date when `reports::changed_since(report.state,
check_state())` is not empty. `SheetPlace::continued` lists the tables
continued from an earlier sheet (they are picked there too). No schema
change; an older program refuses a `table` put and leaves one kept out.

**Sheet leaders** (2026-12-13, roadmap O26 part 3): `tool` `leader` (in
`SHEET_SHAPES`), the one sheet annotation of two places: its first
anchor `paper` (where its `text` goes, required), its second `plan` or
`profile` of the same route (its arrow head); the paper anchor's `along`
is its head's (the program keeps them equal: the head moved, the text's
sheet follows), and the leader is drawn on the one sheet holding it
(`ohl_drawing::annotation::Shape::Leader`, `SheetAnnotation::
target_place`, `leader_tail`, `moved_point`). Refused: the text not on
the paper, the head on the paper, of another route, without text. No
schema change; an older program refuses a `leader` put and leaves one
kept out.

**Sheet detail insets** (2026-12-13, roadmap O26 item 5): `tool`
`detail` (in `SHEET_SHAPES`), three anchors of one route: two `paper`
(the opposite corners of its box), then one `plan` (the place it shows,
by `along` and `offset`); the paper anchors' `along` is its place's (the
program keeps them equal: the inset is drawn on the sheet holding its
place). Its `text` (required) says what it shows, as `key=value` pairs
separated by `;`: `at=structure:<id>` (a structure of the route: the
inset follows it, drawn on the sheet holding where it stands now) or
`at=point` (the plan anchor), `scale=<denominator>` (10 to 10 000; none:
500), `label=<text>` (none: no label), `turn=sheet` (as the sheet's true
plan, the default) or `turn=north`; keys not known are read past
(`ohl_drawing::detail::Detail`). `size` its title's text size (none:
2.5 mm). Drawn by `ohl_drawing::detail` on the new layer `OHL_DETAIL`
(frame, title, scale, north arrow, white ground, the mark on the sheet's
plan; what the window shows keeps its own layers), from the current data
each time — a structure not on the route, a point beyond its ends or a
text that does not read is drawn NOT AVAILABLE and said in the sheet's
warnings. `SheetPlace` gains `structures` (id, along, offset of the
route's structures) and `followed` (the insets showing a structure, with
where it stands now). Refused: the corners not on the paper, the place
not in the plan or of another route, no text. No schema change; an
older program refuses a `detail` put and leaves one kept out.

### Performed checks (`ohl_session::reports`)

A check's saved run: a `model_object` of kind `report` on the project
line it was made on, so it belongs to that line's branch (commits,
checkout, merges and bundles carry it like any object; saving, a status,
a note, a rename or a deletion is a logged, undoable command). Not part
of `ohl_line::Line`: the line file and the views never see it, and a line
replaced (`replace_line`) keeps it. Restricted edit grants do not limit
it. Exported alone as `.ohlcr` (JSON).

`CheckReport` (`format` `ohl-check-report`, `version` 1): `id` (its name,
unique on the line), `check` (e.g. `phase-distance`), `title`, `time`
(UTC), `user`, `app` (and version), `plugin` (name and version, when one
took part), `status` (`draft`, `checked`, `approved`), `note`, `state`
(the line state: `line`, `seq` — its last log entry — and `objects`, a
SHA-256 per object `kind:id` and project library file
`library:kind/name`, compared with now to say what changed since),
`summary`, `parameters` and `results` (check-specific JSON). The
distance between conductors keeps as parameters the plugin's name and
version, the values file's name, text and SHA-256, the plugin's
choices, spacing, nearby pairs, the circuits, the weather cases with
their values and each circuit's plugin-column values; as results the
counts and the pairs below the required distance or within 1 m of it.
The distance under unequal wind (`check` `unequal-wind`, 2026-10-24)
keeps the same, with one weather case, and in the parameters
`wind_step_pa` and `low_share` (the other conductor's least share of
the wind) — both checks since 2026-11-01 also `calculation` when the
window's *Wires by* is set (as the vegetation's); each pair adds `pressure` (the wind on each conductor, Pa)
and `side` (`left` / `right`) and `wires` (the two conductors' points
as measured, each at its wind, to draw the pair; since 2026-12-11 the
distance in the span keeps `wires` too — the subconductor of each
conductor its worst station is on, in the pair's case as the check
solved it — for the pairs kept, below z or within 1 m of it: about
3.5 kB a pair on the synthetic line, additive, left out when empty), its sag, l_k and
length below 0, its `k` none (written `[null, null]`: serde_json writes
a NaN so). A pair's numbers `null` are read as none (NaN; `sag`, `lk`,
`beta`, `k`, `c` — 2026-11-04: before, such a report was refused when
opened again, so unequal wind reports could not be reopened). Each pair
of both checks also keeps, since 2026-12-01 (additive, the report's
version unchanged): `structures` (each span's first and last structure
id in the line's direction, `[[from, to], [from, to]]`; left out when
none), `c_table` (the plugin's C as read from its values before the
height correction, m; `null` when the plugin does not give it) beside
`c` (the C used, after it), and `altitude` (the span's mean conductor
height, m above sea level). A report saved before reads them as none
and NaN: opened, the structures are taken from its spans in the line
now, C table and mean height shown "—". A run
again is compared with the saved pairs by case, the two spans and the
two conductors (circuit and phase; before 2026-11-04 by case and spans
only, which merged a span's phase pairs).

The vegetation check (`check` `ohl.vegetation`, title "Vegetation and
danger trees", 2026-10-20; `ohl-app` `vegetation::saved`) keeps as
`parameters`: `version` (1), the settings — `classes`, `cases` (weather
case names), `clearance` and `fall_allowance` (as a rule file writes a
distance: `"5 m"`, `{ by_voltage = … }`, `{ base = … }`),
`growth_per_year`, `years`, `buffer`, `fall_in`, `root_ball`,
`fall_through_ground` (since 2026-11-05; missing: false),
`min_tree_height`, `max_tree_height`, `max_base_ground_distance` (null:
no limit), `search_distance`, `swing_arc`, `band_margin` (m, since
2026-10-21; absent in older runs: 0.15 m), `band_spacing` (Pa, since
2026-11-16; 0: none) with `band_levels` (a count a side: the first form
of 2026-11-16, alone in runs saved then, `BandLevels::from_count`; null
since; both absent in older runs: none, the band of still air and the
blowouts alone), `jumper_band_margin` (m,
since 2026-10-21, kept from the shared wind choice: the check takes no
jumpers), `loads_per` (2026-10-21: the line's calculation option the run
used; absent in older runs), `wind_steps`, `wind_step`
(Pa), `wind_sides`, `unbalanced_ice` (`off`, `case`, `thickness`,
`extra`, `load`) and `unbalanced_ice_value`, `keep`, `calculation`
(2026-11-01: the wires' calculation by its file name; absent: each
section's own), since 2026-12-24 `scope` and `local` (what was in scope
and **Use local conditions**; absent in older runs: as the window is),
`isoclearance`
(`interval`, `max_level`, `spacing`; null: none) — and what the run read:
`points_state` (`Session::points_state`: the last log entry that changed
points and each cloud's name, count and creation time) and `ground` (the
ground's source and the surface of the checks). Its `results`: `version`
(1), `points` (vegetation points read), `positions`, `notes`, `labels`
(the cases and positions named, e.g. `high wind, left (step) at 300
Pa`), `spans` (`section`, `span`, `required` m, `encroaching`,
`fall_in`, `nearest` {`distance`, `label`}, `worst_fall` {`margin`,
`label`}, `worst` [{`point` [x, y, z], `class`, `distance`, `height`,
`fall_margin`, `margin`, `label`}]), and every point found, packed
(`ohl_session::packing`, `"zstd+base64:…"`): `grow_in` — the count, then
x, y, z in mm (each column as zigzag varints of the difference to the
point before), then each label (varint) — and `fall_in` the same with
the base's z (mm) after z. Since 2026-11-11, only when the run has
questionable points (`results` `version` 2 then, else 1 as before; an
older program refuses a version 2 run instead of showing it without
them; `vegetation::QUESTIONABLE_VERSION` 2, `BEFORE_QUESTIONABLE_VERSION` 1):
`questionable_points` (how many in all), `questionable_spans`
[[section, span]] and `questionable` [{`point` [x, y, z], `class`,
`place` (index into `questionable_spans`), `distance` m in plan, `why`
(`no_ground_below` / `ground_point_too_far`)}] — in `ohl-app`
`vegetation::Report::questionable`, `questionable_points`,
`questionable_spans` (`QuestionablePoint`). Since 2026-12-25 a run whose
grow-in is by a rectangle has `clearance_across` and `clearance_up` in its
settings (as `clearance`; absent: radially), per span `required_up` and
`nearest_gap` [across, up, margin], per worst point `gap` [across, up],
and `results` `version` 3 (`vegetation::RECTANGLE_VERSION`; refused by an
older program, which would show it as radial). Since 2026-12-29 a run ended
early, by Stop or its time limit, has `early` {`why` (words), `share` (0–1,
of the points, about), `sections` (how many it was run on), `not_checked`
[[section, points already found too near it]]} and `results` `version` 4
(`vegetation::SAVED_VERSION`; refused by an older program, which would show
it as one gone through; a version 4 without `early` is refused): nothing of
those sections is in `spans` and the points; the `summary` begins with NOT
ALL CHECKED. A run gone through is written as before, byte for byte. Also since 2026-12-25, for
the work sites and passed over by an older program: `places` [[section,
span]], and `grow_in_places` and `fall_in_places`, packed beside the
points: the count, the margins in mm (rounded down) as differences, then
each point's place (index into `places`) and class; absent in older runs
(`Report::placed` false: no work sites until run again). The setting
`site_distance` (m) is written when it is not 10. Opened again, it is out of date when the line
state, `points_state` or `ground` differ from now. Isoclearance lines are
not saved (run again to draw them).

The safety volumes (`check` `ohl.safety-volume`, title "Safety
volumes", 2026-10-20; `ohl-app` `safety_volume::saved`) keep as
`parameters`: `version` (1), `cases` (weather case names), `distance` (as
a rule file writes a distance), `margin`, `tolerance` (m), `wind`
(`none`, `steps`, `arc`, `both`), `band_margin` (m, since 2026-10-21;
absent in older runs: 0.15 m), `band_spacing` and `band_levels` (since
2026-11-16, as the danger trees' runs; both absent in older runs: none),
`jumper_band_margin` (m, since
2026-10-21; absent in older runs: their `band_margin`, as their jumpers
took it), `loads_per` (2026-10-21: the line's calculation option the run
used; absent in older runs), `wind_step` (Pa), `wind_sides`, `per`
(`wire`, `circuit`, `system`), `calculation` (2026-11-01, as the
vegetation's), `scope` (`systems`, `circuits` or `spans`,
2026-10-21; absent: circuits), `circuits`, `systems` (ids; since
2026-10-21 `(no system)`, `safety_volume::NO_SYSTEM`, for the wires
without a system) and `spans`
(`SECTION:N`, N from 1) — the ticks of each list
(only the scope's list is used), empty: all; since 2026-12-24
`whole_line` and `local` (absent in older runs: as the window is). Their
`results`: `positions`, `notes`,
`volumes` [{`name`, `circuit`, `phases`, `sections`, `kv` (null:
earthed), `distance`, `margin`, `outer` (the largest conductor outer
radius), `positions`, `arc_error`, `arc_error_median`, `allowance` (how
far the mesh lies outside, measured), `cell`, `level`, `triangles`,
`volume_m3`, `seconds`, `mesh`}] — `mesh` packed (`"zstd+base64:…"`):
the vertex count, x, y, z in mm (each column as zigzag varints of the
difference to the one before), the triangle count, then each triangle's
three corners as such columns; `null` for a run of more than 2 000 000
triangles (run again to see it). Opened again, it is out of date when
the line state differs from now.

The magnetic and electric fields (`check` `ohl.magnetic-field`, title
"Magnetic field", and `ohl.electric-field`, "Electric field",
2026-11-01; `ohl-app` `field_saved`) keep as `parameters`: `version` (1),
`loads_per`, and `inputs` — the window's inputs as kept in the project
(`app.magnetic_field` / `app.electric_field` above). Their `results`:
`case` (the weather case's name), `field` (`ohl_electrical`'s
`MagneticField` / `ElectricField` as serde writes it, the volumes'
surfaces empty) and `meshes` [{`level`, `mesh`}] — each volume's levels
in turn, `mesh` packed as the safety volumes'; `null` for a run of more
than 2 000 000 triangles —; the electric field also `radius` (m) and
`ground_model`. Opened again, it is out of date when the line state or
the calculation option differs from now.

The ice shedding check (`check` `ohl.ice-shedding`, title "Ice
shedding", 2026-11-02; `ohl-app` `ice_shedding`) keeps as `parameters`:
`version` (1), `loads_per`, and `rules` — the rules checked as the text
of a rule file (`RuleSet::to_toml`, `[[ice_shedding_rule]]` tables) and,
since 2026-12-24, `scope` and `local` as the vegetation's; since 2026-12-28
`file_asks` (`method`, `"fe"` / `"rs"` or null; `cases`, names): what the rule
file's `[check]` asked besides (without it: nothing). Its
`results`: `report` — the `IceSheddingReport` as serde writes it (rows,
jumped spans, notes; followed over time, `over_time` too). Opened again, it is out of date when the line state
or the calculation option differs from now.

### Commands (the only way to change a project)

`ohl_session::Command`, JSON tagged by `op` (snake_case): `put` (`kind`,
`id`, `value` as in the line file, `ord`), `delete` (`kind`, `id`,
`confirm`), `move_structure`, `set_stringing`, `set_wind_factor`
(`section`, `spans` [first, last] from 0, `factor`; 2026-10-25: a put
of the section, 1 removing the factors), `move_alignment_point`,
`insert_alignment_point` (a new point, or an existing `point`: shared),
`remove_alignment_point` (deletes the point: off every alignment),
`tie_alignment_point`, `detach_alignment_point`,
`align_under_structures`, `delete_structure`, `delete_attachment`
(`structure`, `set`), `replace_structure` (`id`; `structure`: the new
one, its `type` and `extension` or its own points, strings and wire
points; `wires`: a typed new structure's wire points as placed,
`{label, set}` — the session does not read the structure library;
`sets`: `{from, to}` old set → new set, `to` left out: removed;
`confirm`), `rename`, `rename_attachment`, `rename_point`, `rename_system`,
`replace_line`, `change_points`, `change_survey` (2026-12-12), `batch`; (2026-10-21) `link_point`
(`structure`, `label`, `joint`, `offset`, `position`: the attachment
point made the structure's own, linked — also a relink), `unlink_point`
(`structure`, `label`, `position`), `relink_points` (`structure`,
`points`: `StructurePoint`s as they are to be) — each one log entry;
`replace_structure` takes `points` (`{label, joint?, offset?}`: an old
attachment point carried by the new structure linked so, or removed and
listed). The session does not read the structure library: the caller
computes positions and matches (`ohl_line::links`: `placed_joints`,
`rigid_links`, `linked`, `unlinked`, `match_points` — exact, else the
nearest attach joint offered with its offset — `with_points`). Each is expanded into puts and deletes, the whole
line is validated, and the log keeps the command, its inverse, the objects
changed and the sections to recalculate.

`change_survey` (`ohl_session::survey`, session schema 10, O37) changes
survey points kept with the project's surface `surface`: `points`, a list
of `{index, from, to}` (`SurveyChange`: the point's place in the survey,
the `SurveyRow` exactly as kept, as it becomes; at most
`survey::MAX_POINTS` = 200 000), each place once. Applied in the
transaction of the log entry: every `from` checked (else refused: changed
since, or the surface imported again), the rows changed, the mesh
triangulated again from the points on (fewer than three on: refused) and
the surface's data written (its user and source kept). The entry's
objects are `(surface, name)` (`Kind::Surface`, no `model_object` row;
`put` and `delete` refuse it); its inverse is the changes back; an undo
applies only while the points are as the entry left them. Refused for a
user whose edit rights are limited (no area of its own yet,
`require_unrestricted`). The desktop's **Survey points** window
(`ohl_app::survey_points`) makes it; `Model::take_survey_change` reads
the survey again after it, its undo and its redo.

`change_points` (`ohl_session::points`) changes points of the project's
point cloud, not objects of the line: `cloud` (its name) and `points`, a
list of `{from, to}`, each a `CloudPoint` exactly as stored — `xyz`
(integers of the cloud's scale: metres / scale, absolute), `class`,
`intensity` (default 0), `returns` (return number × 16 + number of
returns, default 0), `index` (its place in its block, optional: the
session writes it into the command as applied) and `withheld` (2026-12-13,
O41: in `pointcloud_withheld`; default false, written only when true — a
point only withheld or restored has `from` and `to` alike but for it).
A block is named by its chunk, class and whether withheld (its table).
`ohl_pointcloud::edit`
removes `from` from the block of its chunk and class (at `index` when it is
there, else the first point equal to it; none: refused), puts `to` into the
block of its chunk and class (at `index` when that keeps the block's order
by x and y, else after the points of the same or a lower x, y; a missing
block is made, an emptied one removed with its levels), keeps the other
points in their order, encodes the blocks again (`Columns::encode_in_order`),
builds their levels of detail again when they had them (a new block: when
the cloud has them) and computes the cloud's count and bounds from the
blocks as an import does. All of it runs in the transaction of the log
entry. The entry's objects are `(point_cloud, name)` (`Kind::PointCloud`,
no `model_object` row; `put` and `delete` refuse it); its inverse is the
changes back in reverse order with the places found — every stored byte
back (a block removed and made again gets a new row id). Undo is refused
when a point the entry left is not there any more. Edit grants limited to
an area check where the points were and where they go. `Applied::points`
lists the changes as applied (an undo: the changes back) for the
applications to follow. A command takes at most 10⁶ points
(`points::MAX_POINTS`); an action on more (to 5 × 10⁶,
`points::MAX_ACTION`) is several `change_points` in one `batch`
(`points::action`, 2026-12-13): one log entry, one undo step, all or
nothing, each command applied after the one before. While a command
changing points is applied, a `points::Watch` (set by
`Session::with_points_watch`, not written anywhere) counts the work
done (2 a point) and stops it: the command is then refused (`stopped:
nothing was changed`) and the transaction rolled back — for an undo or
a redo too. From 100 points on, `points` is written as one
string `"zstd+base64:…"` (`points::packed`): version byte 1, the count
(LEB128 varint), then for `from` and then `to` the columns — x, y, z each
as the zigzag varint of the difference to the point before (the first to
0), the classes (a byte each), the intensities (varints), the returns (a
byte each), the indices (varint of index + 1; 0: none) — compressed with
zstd and base64-encoded (standard alphabet, padded): some 10 bytes a point
instead of some 200; both forms are read, shorter lists are written as
before. **Version 2** (2026-12-13; written only when a point is withheld
on either side, so every other command is written as before; older
builds refuse it): the count, then `from` as in version 1 but its
indices as 1 + the zigzag varint of the difference to the index before
(0: none), then a byte per point whether withheld; then `to` as
differences from `from` — x, y, z and the intensity as zigzag varints of
`to − from`, the class and the returns as a byte `to XOR from` — its
indices as `from`'s, a byte per point whether withheld. A point only
withheld or restored is then a run of zeros: some 7.5 bytes a point
as written (compressed, base64; measured 2026-12-13). The point store keeps a block's points in runs of a few hundred
while changing them, so 10⁶ points change in seconds; the bytes stored are
the same as before. Example (synthetic, a 1 mm cloud):

```json
{"op": "change_points", "cloud": "survey",
 "points": [{"from": {"xyz": [2600123456, 1200045678, 512345], "class": 2, "intensity": 310, "returns": 17},
             "to":   {"xyz": [2600123456, 1200045678, 513845], "class": 5, "intensity": 310, "returns": 17}}]}
```

Example (synthetic):

```json
{"op": "batch", "commands": [
  {"op": "move_structure", "id": "T2", "position": [1200.0, 340.0, 455.0]},
  {"op": "set_stringing", "section": "S1",
   "stringing": {"kind": "tension", "horizontal_tension": 18000.0, "temperature": 10.0}}
]}
```

### Where the app reads libraries from (`crates/ohl-app/src/model.rs`, `Sources`)

| Source | Default |
|---|---|
| `file` | the line file or project opened |
| `library` (wires) | `*.ohlw` next to the file, else the shipped `libraries/cables` |
| `structures` | `Structures/` next to the file, else the shipped structure library |
| `insulators` | the shipped insulator library |
| `weather` | given `.ohlwc`, else one case at 15 °C (a new project made with the New project tick holds the default weather cases, 2026-11-15) |
| `load_cases` | the project's own, else the first `.ohllc` next to the file |
| `rules`, `terrain`, `pointcloud`, `class_scheme` | clearance rules, survey points, point cloud, LiDAR classes |
| `cloud` (2026-12-31) | the name of the project's own cloud that is read, where it has several: this user's choice (`ViewPrefs::cloud`, on the computer, never in the project); none: no points are read, and every result on them says so (`crate::cloud_choice`) |
| `parts` (2026-12-13) | the project's parts libraries (their working copies' folder), else the `.ohlparts` files next to the file; none shipped |

A project line keeps its libraries as `library` objects; on opening, kinds
it lacks are copied in from these places (one `library` log entry), and the
model reads working copies written to OpenOHL's cache folder (one per
project and process: `ohl-design-libraries/STEM-HASH-PID/`; until 2026-12-24
in the temporary folder) — written again when another project line is chosen
with other library files, or a library change is undone or redone, and removed
at the close or, left by a crash, by a later start (`crate::library_copies`,
2026-12-22). A file missing there says nothing and is written again
(`Model::restore_libraries`); a deletion is an empty file of the same path
under `removed/`, written by `ohl_structure_edit::working_copy::remove_file`
where the folder has a `working-copy.txt`, and only it becomes a
`delete_library` (`Model::store_libraries`; 2026-12-24). The time of
`working-copy.txt` is when the project last took what is there: a file
written later in the copy of a process that ended is offered to the project
(`library_copies::left_behind`), and keeps the copy for 30 days.
Per-user view settings (`ViewPrefs`) stay
on the computer, never in the project (since 2026-12-31 those of a project
hosted here are given to the server's copy when hosting starts and back when
it stops; a project opened or joined without any takes its ground from the
project, `surfaces::of_the_project`: the surface of the checks, else the only
one; `surfaces.lidar`, written only when true: the ground made from the LiDAR
points was chosen, `active` none) — since 2026-10-20 with
`vegetation_colors` (the two colours of the vegetation layers, grow-in
points and danger trees, `[[r, g, b], [r, g, b]]`) and `ground_lines`
(View › Lines on the ground beside the line, `crate::ground_lines`:
`on`, `distance` m, `from` `outermost_conductor` | `axis`,
`hidden_routes`, `color` `[r, g, b]`, `width` px, `dashed`, `profile`;
since 2026-10-21 `shown_case` and `cases` (cases ticked of their own:
**no longer read since 2026-10-22**, the lines take the weather cases
displayed, `ground_lines::Displayed`, and the project lines displayed,
`ground_lines::ProjectLine`; old files read unchanged), and `lidar_corridor` (m from the spans' chords, or
null: the model's corridor; taken at most 200 m; wider than the model's:
a LiDAR ground of the lines' own, built in the app and kept per width,
never the model's ground the checks use); since 2026-10-22 `route_lines`
(`envelope`, the default: one envelope over the routes drawn and, since
2026-10-22, the project lines displayed | `each`: each route and project
line its own lines) — every field optional, settings remembered before
read with the case shown; left out while all are the defaults). The
lines themselves are display only: made in the app per set of weather
cases (the plan envelope over each case displayed, both wind sides, the
jumpers counting as conductors; the wind side the views do not show
solved for them in the background, `ground_lines::GroundLines`), since
2026-10-22 round every span of the line as a graph
(`ground_lines::Graph`: every section's spans between two structures,
those to structures away from the alignments included, the jumpers at
their structures or, on a tap, with their span), closed round its ends;
each point tagged with the span side it lies beside
(`GroundLine::tags`, `Drawn::beside`: an alignment and its side, or
none) for the profile; draped
on the model's ground (`Model::ground`: the active surface, else the
ground built from the LiDAR ground classes of the corridor, else the
alignment's heights; `ground_lines::Ground`), never stored.

Since 2026-12-10 (O17 phase W; Versions › Working on…, until 2026-12-17 View ›
Working on,
[Working on chosen routes](../user-guide/working-on.md)) the view prefs
keep `work_routes` (the route ids worked on, a list; empty or absent:
every route) and `hide_other_routes` (the other routes not drawn; absent:
false); `work_route` (one route, View › Work on route since 2026-11-01)
is read into `work_routes` and no longer written. Since 2026-12-16
`every_route` (true: every route chosen by hand; absent: not) tells that
from no choice yet (`work_routes` empty), where a large project opens on
the user's working set or its first route (`first_routes::opening`); a
choice the program made is stored as none. Since 2026-12-17 (Versions ›
Working on…, O51) `branch_ticks` keeps the routes ticked per branch
(`{branch: {routes: [id, …], every, edit}}`, `branch_ticks::Ticks`; absent
parts: empty, false; `edit`: ticked in the window, so the routes edited too
— the user's working set in the project — and not only those calculated), and
`working_set_seen` (`{routes: [id, …] or null}`) the user's working set in
the project when the prefs were kept: another one at the next opening was set
elsewhere and goes first. `work_routes` and `every_route` are still written
for the branch worked on (an older build reads them) and are read where
`branch_ticks` does not name the branch. The model holds them as
`Model::work_routes` (a set: never every route of the line — ticking them
all empties it) and `Model::hide_other_routes`; `Model::scope` is what
they hold (a structure, section or jumper with one of its routes worked
on). The lists to choose from show those first (`object_list::Rows`, kept in
`Model::object_rows` per version of the line and of the routes; display only,
2026-12-17). None of these is in the project or sent to a server; the window's Apply
writes the ticked routes into the project's `working_sets` besides
([above](#towers-shared-by-several-routes-2026-11-18)). The weather
cases drawn are solved on a **part of the line** (`ohl_scope::part::WorkedPart`,
since 2026-12-16): the sections and jumpers of the scope closed under what
couples them, in a line of its own with what solving them reads.
`Solved::ready` stays "the whole line solved"; `Solved::covers` names the
part a case is solved on otherwise, and its shapes, jumpers and failures
hold that part's sections and jumpers only. A section not worked on is
drawn from `worked_part::NotCalculated`, a type of its own.
On a large line (more than `view_solves::ABOVE` = 2 000 sections worked on,
since 2026-12-22) that part is the one of the sections the views show
(`Model::view`, a `view_solves::ViewSolves`: what they show, what is asked
for, when each section was last seen; none of it stored in the project or
sent to a server); `Solved::asked` names the sections it was solved for
(`covers` holds those solved together with them too), at most
`view_solves::KEPT` a case. `NotCalculated::why` says which of the two a
section is: `Why::NotWorkedOn` or `Why::NotYet` (no view has shown it).

The structure application reads a structure's libraries beside its file
(`Sections/`, `Insulators/`, poles `.ohlp`, models `.ohlfe`, recipes
`.ohlslc`, `StructureTemplates/`) or from the folders the line application
passes (the working copy); files it imports there (File › Import) are
stored into the project by the line application (`Change::Libraries`).
See [OHL-Structure](../user-guide/structure-app.md#libraries).

### Server database (PostgreSQL)

**Built 2026-11-19 for phases 4 to 6, 2026-11-20 for phases 7, 9, 11, 12 and 13, 2026-11-21 schema 8, 2026-12-10 schema 9, 2026-12-11 schemas 10 and 11, 2026-12-12 schema 12** ([ADR-0013](../adr/0013-country-server.md),
in active development, not approved yet): the crate `ohl-store-pg`,
network schema 12 (schema 1: phase 4's tables; schema 2: what the server
on the network keeps for its clients' interest — `object.routes`,
`oplog.lines`, `oplog.tiles`, `stream`; schema 3, phase 6: saved working
sets — `working_set.line_id`, `working_set.picks`; schema 4, phase 7:
rights evaluated — `assignment.lib_kind`, `lib_file`, `lib_entry`,
`region`, `stream.objects`, `stream.whole`, `net_meta` `rights_rev`;
schema 5, phase 9: country libraries — `lib_kind`, `lib_file.text`,
`hash`, `by_user`, `time`, `lib_release.n`, `lib_release_file`,
`lib_withdrawn`, `lib_use` made again, `lib_request.text`, `line_id`,
`branch`, `released`, `net_meta` `library_rev`; schema 6, phase 12:
offline working sets — `offline_export`; schema 7, phase 13: security
and operations — `net_user.invitation`, `net_identity`, `net_backup`,
`net_meta` `backup_max_age_hours` and `last_backup`; schema 8,
2026-11-21: no new column — the branches' rows of `spatial`, which
nothing reads since 2026-11-20, deleted; schema 9, 2026-12-10, C2 of the
one country-wide model: routes in place of lines — `route_setting`, the
shipped role `line_admin` renamed `route_admin` with its assignments,
the rights' revision moved on; schema 10, 2026-12-11, R1 of the versions
per route: the route histories — `vc_change`, `vc_route_revision`,
`vc_route_ref`, `vc_snapshot`, each with `line_id`, as the project file
keeps them, [above](#route-histories-schema-8-2026-12-11); a model's
revisions of before get theirs derived when the model is next opened;
schema 11, 2026-12-11, R5: `assignment.branch` — an assignment on a
branch over routes, naming its line and one route (a check) — and the
authority's refs per route, `route_branch` (`line_id`, `name`, `maker`,
`state` open/stage/merged/dropped, `parent`, `from_revision`,
`description`) and `route_branch_route` (`line_id`, `branch`, `route`,
`base`, `merged`; indexed by route), written by the store whenever the
session writes its record of branches over routes (`line_meta`
`route_branches`, as a project file's `ols_meta` keeps it) in the same
unit, and filled by the migration from the records already kept;
schema 12, 2026-12-12, C4 of the one country-wide model: an export's
routes' revisions and perimeter — `offline_export.route_revisions`
(JSON: route → its revision at the export's base) and
`offline_export.perimeter` (m; 0 for the exports of before, read as
none), [below](#exports-of-chosen-routes-and-the-work-coming-back-c4-2026-12-12)). A schema migration
needs a backup newer than `backup_max_age_hours` recorded (`last_backup`,
which every schema's `net_meta` holds), or an admin's
`--i-have-a-backup` (in the audit). A country server keeps every model and model element of
its network in one PostgreSQL database with PostGIS. The desktop's project file (above)
is **unchanged** (the session's statements and files the same, tested by
`sqlite3 .dump`); a model exported from a server is a normal project file
with the meta keys listed at the end. Tables of later phases are made now
and stay empty until then (marked). Running it and its tests:
[the country server's database](postgresql.md).

Words: a **line** (a *model*) is a design unit (a project today), its code
the `line_id` of every row it owns; a **branch** is what the desktop calls
a *project line*; a **route** is as in the line model.

**One model is one store.** The session works on one model as it works on
a project file (`ohl_session::Session::open_on`, a `PgStore` of the
model's code): every table the session uses has the model's `line_id` in
its key, and the store keeps SQLite's meaning (steps as savepoints in one
transaction; a new log entry the next seq of the network; a grant's or
review's id the next of its model; revisions "newest first" in the order
kept; times given as the project file writes them,
`YYYY-MM-DDTHH:MM:SS.sssZ`). The same tests pass on both stores
(`ohl_session::store::suite`).

| Project file (SQLite) | Server (PostgreSQL) | What changes |
|---|---|---|
| `ols_meta` | `line_meta` (per model) and `net_meta` (the network) | the network's own rows: schema, CRS, grid size (one grid for the network) |
| — | `net_schema` | one row per migration done |
| `session_user` | `line_user` (per model); `net_user`, `net_group`, `net_member` | the users of the network (from the sign-in later, OIDC subject), groups |
| — | `role`, `role_permission`, `assignment` | rights and roles on (almost) every element and library; evaluated since phase 7 (schema 4) |
| `model_object` | `object` | + `line_id`; the JSON as text, as the session wrote it; ids unique in the network; + `routes` (schema 2) |
| `oplog` | `oplog` | + `line_id`; `seq` numbered across the network; + `lines`, `tiles` (schema 2) |
| — | `stream` | every change the server applied and broadcast, logged or not, at its position (schema 2) |
| `spatial_index` | `spatial` | + a PostGIS geometry (GiST) beside the tile key (B-tree); since 2026-11-20 **the main line's rows only** (`Store::spatial_kept`: a branch's index is worked out in memory — nothing reads it from the database, and writing a whole model's index for each new branch was most of bringing a bundle back); rows of branches written before were not read and are deleted by network schema 8 (2026-11-21, a migration after a backup) |
| `vc_blob` | `vc_blob`, `vc_blob_use` | a blob kept once for the network, each model's use of it noted |
| `vc_change`, `vc_route_revision`, `vc_route_ref`, `vc_snapshot` | the same, + `line_id` (schema 10) | the route histories; `vc_change` and `vc_route_revision` also `n` (the order written) |
| `ols_meta` `route_branches` (JSON) | `line_meta` `route_branches`, and `route_branch` + `route_branch_route` (schema 11) | the branches over routes: the record as the session writes it, and its rows per branch and per route covered (maker, state, parent, base, merged) kept with it |
| `ols_meta` `branch_grants` (a grant naming a branch) | `assignment` with `branch` (schema 11) | grants on a branch over routes: on a network the network's assignments, per route |
| `vc_revision`, `vc_ref`, `vc_review`, `vc_review_note` | the same, + `line_id` | since phase 11 (2026-11-20) a model's revisions are written as split trees (a trie by the hash of kind and id, its nodes blobs; above); library reviews later |
| `edit_grant` | `edit_grant`, + `line_id` | a project's edit grants as imported: still checked by the session beside the assignments (phase 7; turned into assignments at import later) |
| `surface` (one blob per TIN) | `surface` (+ `line_id`); `surface_tile` | whole TINs as in the file; tiles per grid tile later |
| `pointcloud*`, `background_*` | — (later) | stay in the project files; the import report lists them |
| — | `line`, `working_set`, `object_ref` | the models; saved working sets (phase 6) and the reference index (written by the import and by every command of the server, phase 5) |
| — | `lib_kind`, `lib_file`, `lib_entry`, `lib_release`, `lib_release_file`, `lib_withdrawn`, `lib_use`, `lib_request` | country libraries (phase 9, schema 5): each kind once for the network; a line holds the files of the release it is pinned to as its `library` objects |
| — | `offline_export` | the offline working sets exported (phase 12, schema 6): each export's record, a bundle's base checked against it |
| — | `stale`, `notice`, `audit` | `stale` and `notice` made, still empty: a model's stale marks are its `line_meta` row `stale_routes` (phase 8, as a project file's), the notices sent to connected users (phase 11); the audit of imports, exports, rights and library changes and refusals |

Columns (`time` columns `timestamptz`, UTC; every text id is the name users
see):

```sql
-- Network and users
net_schema     (version integer PRIMARY KEY, time timestamptz NOT NULL, note text NOT NULL)
net_meta       (key text PRIMARY KEY, value text NOT NULL)
               -- schema, crs (set by the first import), grid_size, name,
               -- rights_rev (schema 4: each rights change adds one; the
               -- server reads the rights again when it moved)
net_user       (name text PRIMARY KEY, subject text UNIQUE,      -- OIDC subject (later)
                display text NOT NULL, active boolean NOT NULL, created timestamptz NOT NULL)
net_group      (name text PRIMARY KEY, note text NOT NULL DEFAULT '')
net_member     (grp text REFERENCES net_group, member text REFERENCES net_user,
                PRIMARY KEY (grp, member))

-- Rights and roles (ADR-0013, "Rights and roles"; evaluated since phase 7,
-- `ohl_session::rights`, changed by `ohl_store_pg::rights`)
role           (name text PRIMARY KEY, shipped boolean NOT NULL, note text NOT NULL DEFAULT '')
               -- shipped: viewer, designer, checker, library_maintainer, route_admin
               -- (line_admin before schema 9; the old name taken as an alias
               -- for one release), network_admin
role_permission(role text REFERENCES role, permission text NOT NULL,
                PRIMARY KEY (role, permission))
               -- permission: see | edit | create | delete | review | export | lock
               --             | request | manage_rights (the shipped sets as in ADR-0013)
assignment     (id bigserial PRIMARY KEY,
                subject_kind text NOT NULL,                  -- user | group
                subject text NOT NULL,
                role text REFERENCES role,                   -- NULL with deny = true: every permission
                deny boolean NOT NULL DEFAULT false,         -- explicit deny, set by a network admin
                scope_kind text NOT NULL,                    -- network | region | line | route
                                                             -- | kind | object | library_kind
                                                             -- | library_file | library_entry
                line text, route text,                       -- a line, a route
                from_structure text, to_structure text,      -- a part of a route (snapped to
                                                             -- whole tension sections)
                area geometry,                               -- a region (polygon, GiST): `region`'s
                kind text,                                   -- an object kind (`meta`: the settings,
                                                             -- `library`: every library file)
                object text,                                 -- an object id
                lib_kind text, lib_file text, lib_entry text,-- schema 4: a library kind, file, entry
                region text,                                 -- schema 4: the region's points as given
                                                             -- (JSON [[x, y], …], exact)
                by_user text NOT NULL, time timestamptz NOT NULL, note text NOT NULL DEFAULT '')
               -- every constraint given must hold (none: the network); a
               -- route or object scope has its line set when assigned;
               -- scope_kind names the narrowest constraint; subject <> ''
               -- (schema 4); INDEX net_member (member) (schema 4)
               -- an import gives each user of the file one, on the model:
               -- viewer → viewer, designer → designer, admin → route_admin
route_setting  (line_id text REFERENCES line ON DELETE CASCADE, -- schema 9 (C2): the model
                route text NOT NULL,                         -- the route (unique in the network:
                                                             -- UNIQUE INDEX route_setting_route)
                owner_group text REFERENCES net_group ON DELETE SET NULL,
                built boolean NOT NULL DEFAULT false,
                protected boolean NOT NULL DEFAULT false,
                by_user text NOT NULL, time timestamptz NOT NULL,
                PRIMARY KEY (line_id, route))
               -- a route's own settings, kept with the rights (read with them,
               -- `RightsData::routes`; changed by `ohl network rights route`,
               -- the audit's `rights.set_route`, the rights' revision moved
               -- on): a built or protected route's objects (on it before or
               -- after a command, the route itself) and the model's settings
               -- and library files change on main only by its route admin
               -- (edit and manage_rights on the route whole) or through an
               -- approved review's merge; a built route's pins move only by
               -- whoever may review it whole; the owner group's members who
               -- see the route are told when its results go out of date. No
               -- row: in design, not protected, no owner group.

-- The models
line           (id text PRIMARY KEY,                         -- the code: 1–32 letters, digits, _ . -
                name text NOT NULL, owner_group text REFERENCES net_group,
                built boolean NOT NULL DEFAULT false,
                library_pins jsonb NOT NULL DEFAULT '{}',    -- library kind → release (phase 9)
                source text NOT NULL DEFAULT '',             -- the project file it came from
                created timestamptz NOT NULL)
line_meta      (line_id text REFERENCES line, key text, value text NOT NULL,
                PRIMARY KEY (line_id, key))                  -- the model's ols_meta rows
line_user      (line_id text REFERENCES line, name text, role text NOT NULL,
                PRIMARY KEY (line_id, name))                 -- the model's session_user rows
object         (line_id text REFERENCES line, branch text, kind text, id text,
                ord bigint NOT NULL, version bigint NOT NULL,
                json text NOT NULL,                          -- as the session wrote it
                gone smallint NOT NULL DEFAULT 0,            -- as in model_object
                routes text[],                               -- schema 2: the routes it is on
                                                             -- (main branch, line elements;
                                                             -- NULL: not counted yet)
                PRIMARY KEY (line_id, branch, kind, id))     -- GIN on routes
               -- UNIQUE (kind, id) WHERE branch = 'main' AND gone = 0 AND kind IN
               --   (route, alignment, alignment_point, structure, section, jumper, spacer):
               --   ids unique in the network
object_ref     (line_id, branch, from_kind, from_id, to_kind, to_id, set_no,
                PRIMARY KEY (all))                           -- the reference index (phase 5):
               -- what each element of the main branch refers to; set_no 0: the
               -- object itself, n + 1: its wire point set n (a section's points,
               -- a jumper's ends); INDEX on (branch, to_kind, to_id)
oplog          (line_id text REFERENCES line, seq bigint, time timestamptz NOT NULL,
                user_name text NOT NULL, kind text NOT NULL,
                command text NOT NULL, inverse text NOT NULL, objects text NOT NULL,
                sections text NOT NULL, undoes bigint, undone_by bigint, note text,
                branch text NOT NULL,
                lines text[] NOT NULL DEFAULT '{}',          -- schema 2: the models it touched
                tiles bigint[] NOT NULL DEFAULT '{}',        -- schema 2: the package tiles it
                                                             -- touched (tile keys, below)
                PRIMARY KEY (line_id, seq))                  -- INDEX on seq; GIN on tiles
               -- seq: the next of the network for a new entry (the one writer: no gaps);
               -- kept as it is when a model is copied
spatial        (line_id text REFERENCES line, branch text, kind text, id text,
                level smallint NOT NULL, tx bigint NOT NULL, ty bigint NOT NULL,
                x0 float8, y0 float8, x1 float8, y1 float8,  -- the bounds, exact
                geom geometry NOT NULL,                      -- the same bounds (GiST)
                PRIMARY KEY (line_id, branch, kind, id))
               -- INDEX on (line_id, branch, level, tx, ty); GiST on geom
               -- branch: 'main' only since 2026-11-20 (schema 8 deletes
               -- the branches' rows written before)
working_set    (owner text, name text, routes jsonb NOT NULL, time timestamptz NOT NULL,
                line_id text REFERENCES line,                -- schema 3: the model
                picks text NOT NULL DEFAULT '[]',            -- schema 3: the picks (JSON as
                                                             -- text, [Pick, …]); routes: those
                                                             -- of its extent when saved
                PRIMARY KEY (owner, name))                   -- phase 6; a row of schema 2
                                                             -- (no picks) reads as its routes
                                                             -- picked whole
stream         (seq bigint, step integer NOT NULL,           -- schema 2: the position
                line_id text REFERENCES line,                -- the model acted on
                branch text NOT NULL, user_name text NOT NULL,
                op text NOT NULL,                            -- the server's operation (protocol
                                                             -- 3, JSON) as clients replay it
                first_seq bigint, log_seq bigint,            -- the log entries it made (none: none)
                tiles bigint[] NOT NULL DEFAULT '{}',        -- the package tiles it touched
                routes text[] NOT NULL DEFAULT '{}',         -- the routes it touched
                objects text[],                              -- schema 4: the objects it touched
                                                             -- (`kind/id`; NULL before schema 4)
                whole boolean NOT NULL DEFAULT false,        -- schema 4: it touched its model at
                                                             -- large (a merge, a library file)
                time timestamptz NOT NULL,
                PRIMARY KEY (seq, step))                     -- INDEX on (line_id, seq, step);
                                                             -- GIN on tiles and on routes

-- Versions
vc_blob        (hash text PRIMARY KEY, data bytea NOT NULL)  -- once for the network
vc_blob_use    (line_id text REFERENCES line, hash text REFERENCES vc_blob,
                PRIMARY KEY (line_id, hash))                 -- a model's blobs
vc_revision    (line_id text REFERENCES line, id text, n bigserial,  -- n: the order kept
                parents text NOT NULL, author text NOT NULL, time timestamptz NOT NULL,
                message text NOT NULL, tree text NOT NULL, seq bigint NOT NULL,
                PRIMARY KEY (line_id, id))
vc_ref         (line_id text REFERENCES line, name text, kind text NOT NULL, revision text,
                protected boolean NOT NULL DEFAULT false, user_name text NOT NULL,
                time timestamptz NOT NULL, note text NOT NULL DEFAULT '',
                description text NOT NULL DEFAULT '', base text,
                PRIMARY KEY (line_id, name))
edit_grant     (line_id text REFERENCES line, id bigint, subject text NOT NULL,
                kinds text NOT NULL, objects text NOT NULL, area text, user_name text NOT NULL,
                time timestamptz NOT NULL, note text NOT NULL DEFAULT '',
                PRIMARY KEY (line_id, id))
vc_review      (line_id text REFERENCES line, id bigint, branch text NOT NULL,
                target text NOT NULL, revision text NOT NULL, author text NOT NULL,
                time timestamptz NOT NULL, note text NOT NULL, reviewers text NOT NULL,
                state text NOT NULL, library_kind text,      -- set for a library review (phase 9)
                PRIMARY KEY (line_id, id))
vc_review_note (seq bigserial PRIMARY KEY, line_id text REFERENCES line, review bigint NOT NULL,
                user_name text NOT NULL, time timestamptz NOT NULL,
                verdict text NOT NULL, comment text NOT NULL)

-- Country libraries (phase 9, schema 5; `ohl_store_pg::library`,
-- entries and uses: `ohl_session::country`)
lib_kind       (kind text PRIMARY KEY, locked boolean NOT NULL,
                by_user text NOT NULL, time timestamptz NOT NULL, note text NOT NULL)
               -- a kind locked for the whole network: changed only by
               -- requests granted and releases (unlocked: network admins)
lib_file       (kind text, name text, locked boolean NOT NULL,   -- a file's own lock
                text text NOT NULL, hash text NOT NULL,      -- the file as it is now (its head)
                by_user text NOT NULL, time timestamptz NOT NULL,
                PRIMARY KEY (kind, name))
               -- an entry of a kind named by id (cables, structures,
               -- insulators, objects) once across its files
lib_release    (kind text, tag text, revision text NOT NULL,  -- revision: hash of its files
                notes text NOT NULL, by_user text NOT NULL, time timestamptz NOT NULL,
                n bigserial UNIQUE,                          -- the order made
                PRIMARY KEY (kind, tag))
lib_release_file (kind, tag, file text, hash text REFERENCES vc_blob,
                PRIMARY KEY (kind, tag, file))               -- texts as the version store
                                                             -- keeps blobs (zstd), once
lib_entry      (kind text, file text, entry text, version text,  -- version: SHA-256 of
                release text,                                -- its values, canonical; the
                PRIMARY KEY (kind, file, entry, version))    -- release it first came in
lib_withdrawn  (kind text, file text, entry text, note text NOT NULL,
                by_user text NOT NULL, time timestamptz NOT NULL,
                PRIMARY KEY (kind, file, entry))             -- kept in later releases;
                                                             -- never newly used
lib_use        (line_id text REFERENCES line, branch text,   -- the use index: main's, and
                                                             -- (phase 11) a branch's for
                                                             -- the objects it changed
                object_kind text, object text,               -- an element, or `library` and
                                                             -- `kind/name` for a file a
                                                             -- line picks as a whole
                kind text, file text NOT NULL DEFAULT '',    -- file empty: named by id
                entry text,
                PRIMARY KEY (line_id, branch, object_kind, object, kind, file, entry))
               -- INDEX on (kind, entry); routes and places joined from
               -- object.routes and spatial
lib_request    (id bigserial PRIMARY KEY, kind text, file text, -- file: the network's file
                entry text, reason text, routes text[],     -- it goes into
                state text,                                  -- draft | requested | granted
                                                             -- | refused | withdrawn
                user_name text, maintainer text, note text, created, decided,
                text text NOT NULL,                          -- the draft: the entry alone
                line_id text REFERENCES line, branch text,   -- where its requester uses it
                released text)                               -- the release it came in
line.library_pins                                            -- kind → release (jsonb)
net_meta 'route_library_pins'                                -- model → route → kind → release (JSON; C3's question 16, no schema step);
                                                             -- a deleted route's stay; `ROUTE⏎SEQ`: laid aside by log entry SEQ,
                                                             -- which gave the id to another route, for its undo (2026-12-31)
line.built                                                   -- pinned; moved only by who
                                                             -- reviews the whole line
net_meta library_rev                                         -- each library change adds one

-- Terrain
surface        (line_id text REFERENCES line, name text, time timestamptz NOT NULL,
                user_name text NOT NULL, source text NOT NULL, points bigint NOT NULL,
                triangles bigint NOT NULL, bounds text NOT NULL, data bytea NOT NULL,
                PRIMARY KEY (line_id, name))                 -- whole, as in the file
surface_tile   (name text, level integer, tx bigint, ty bigint, data bytea NOT NULL,
                PRIMARY KEY (name, level, tx, ty))           -- later: a TIN cut per tile

-- Offline working sets (phase 12, schema 6; `ohl_store_pg::offline`)
offline_export (id bigserial PRIMARY KEY, line_id text REFERENCES line ON DELETE CASCADE,
                user_name text NOT NULL,                     -- its exporter
                time timestamptz NOT NULL,
                base text NOT NULL,                          -- the main line's revision taken
                export text NOT NULL UNIQUE,                 -- the file's first revision
                tree text NOT NULL,                          -- that revision's (flat) tree: each
                                                             -- object by the hash of its JSON
                wanted text NOT NULL,                        -- JSON [[kind, id], …]: editable
                routes text NOT NULL, spec text NOT NULL,    -- JSON: its routes, its picks
                reach double precision NOT NULL,             -- m
                brought_back text NOT NULL DEFAULT '[]',     -- JSON [[head, branch], …]
                route_revisions text NOT NULL DEFAULT '{}',  -- schema 12 (C4): JSON
                                                             -- {route: its revision at base}
                perimeter double precision NOT NULL DEFAULT 0) -- schema 12: m (0: none)
               -- an export is in the audit (`export working set`), a bundle
               -- brought back too (`import bundle`); refusals as `refused`

-- Security and operations (phase 13, schema 7; `ohl_store_pg::backup`,
-- `ohl_store_pg::rights`)
net_user.invitation integer NOT NULL DEFAULT 0              -- the personal invitation's
                                                             -- generation: reissued, the
                                                             -- older codes are refused
net_identity   (issuer text, subject text,                   -- OIDC: the provider's subject
                user_name text REFERENCES net_user ON DELETE CASCADE,
                by_user text NOT NULL, time timestamptz NOT NULL,
                PRIMARY KEY (issuer, subject))               -- signs in as this user
net_backup     (id bigserial PRIMARY KEY,
                kind text NOT NULL,                          -- backup | restore
                time timestamptz NOT NULL, user_name text NOT NULL, schema integer NOT NULL,
                sha256 text NOT NULL, bytes bigint NOT NULL, -- the dump's
                models integer NOT NULL, seconds double precision NOT NULL,
                note text NOT NULL DEFAULT '')               -- "data of TIME"
net_meta 'backup_max_age_hours' = '24'                       -- a setting (ohl network setting)
net_meta 'perimeter_m' = '100'                               -- a setting (C4, 2026-12-12): the
                                                             -- working sets' perimeter, m
                                                             -- (100 when absent; 100…10 000)
net_meta 'last_backup' = '{"epoch":…,"time":…,"schema":…,"sha256":…,"user":…}'
                                                             -- read by a migration (any schema)

-- Staleness, notices, audit
stale          (result_key text PRIMARY KEY, cause text NOT NULL, since timestamptz NOT NULL)
notice         (id bigserial PRIMARY KEY, user_name text NOT NULL, time timestamptz NOT NULL,
                text text NOT NULL, about jsonb NOT NULL, read boolean NOT NULL DEFAULT false)
audit          (id bigserial PRIMARY KEY, time timestamptz NOT NULL, user_name text NOT NULL,
                action text NOT NULL,                        -- import, export; rights.<change>
                                                             -- (phase 7: bootstrap, add_user,
                                                             -- set_active, add_group, delete_group,
                                                             -- add_member, remove_member, put_role,
                                                             -- delete_role, assign, unassign, with
                                                             -- before and after); refused (joins,
                                                             -- commands, working sets, rights
                                                             -- changes, see as, exports, imports);
                                                             -- see_as, explain; library changes
                                                             -- (phase 9: lock, put, request, grant,
                                                             -- refuse, release, withdraw, pins);
                                                             -- phase 12: export working set,
                                                             -- import bundle; phase 13: backup,
                                                             -- restore, migrate, setting,
                                                             -- rights.reissue_invitation,
                                                             -- rights.map_identity,
                                                             -- rights.unmap_identity
                target text NOT NULL, before jsonb, after jsonb, detail text NOT NULL DEFAULT '')
               -- append only: a trigger refuses every UPDATE, DELETE and TRUNCATE
```

Notes:

- **The JSON stays text** (`object.json`, the log's command and inverse):
  a `jsonb` column would reorder keys and rewrite numbers, so an export
  would no longer be the rows imported. Queries read fields with
  `json::jsonb` (the twin towers' positions and types); an expression
  index can be added where a query needs one.
- **Migrations** (`ohl_store_pg::schema`): numbered, forward only, run when
  a program connects, all in one transaction under a lock; each noted in
  `net_schema` and `net_meta` `schema`; a database of a newer schema is
  refused before anything changes. (Refused without a recent backup:
  phase 13.)
- **One writer**: the authority (and an import) holds a PostgreSQL
  advisory lock for its connection; a second writer is refused. Readers
  (an export) read at one snapshot (`REPEATABLE READ`).
- **Ids unique in the network**: the unique index above; an import renames
  a clash `CODE-id` (`CODE-id-2`, …) with everything that refers to it; a
  command making another model's id is refused ("ids are unique in the
  network").
- **What the server keeps for its clients' interest** (schema 2, phase
  5; `ohl_store_pg::stream`): with every command, in the same
  transaction as the session's rows, the routes and references of each
  element of the main branch it changed (`object.routes` counted as the
  rules of shared towers count them, `ohl_session::Session::object_routes`;
  `object_ref` from the reference index), the models and package tiles
  its log entries touched (`oplog.lines`, `oplog.tiles`), and the change
  itself in `stream`. The import writes the routes and references of
  every element and the tiles of its entry; a server compares them
  with its lines when it starts and writes what differs (2026-12-30; a
  database imported before schema 2, `routes` NULL, gets all). What lies on
  other routes since without being named by the command is written with it. Branches other than `main`: their objects' routes and
  references are not kept; a branch's object is placed as on main (phase
  7), and a branch over a working set keeps its routes in the model's
  `line_meta` row `branch_scopes` (phase 11; not in `vc_ref`).
- **Positions**: a change's place in the stream is (`seq`, `step`): `seq`
  the network's last log entry when it was made (its own last entry if
  it made entries), `step` 0 for a change that made log entries, 1, 2, …
  for the changes after the same entry that made none (a library put,
  a user's role, a commit). With one writer, positions only grow, and
  they survive a restart (kept in `stream`). A **tile's revision** is the
  position of the last change touching it, never older than its models'
  last log entries (a change made without the server, an import).
- **Tile keys** (`oplog.tiles`, `stream.tiles`): one `bigint` per tile —
  the level + 128 in the top 8 bits, the column and the row in 28 bits
  each (two's complement); the tiles of the server's packages, level
  `net_meta` `tile_level` (2 by default: 1 024 m with the 256 m grid).
  `net_meta` also keeps `context_temperature` (°C, default 15): the
  weather case of the context's wires (still air).
- **Rights** (phase 7, built 2026-11-20; the one function
  `ohl_session::rights::UserRights::allows`): nothing without a grant; a
  user's permissions on a target are the union of their own and their
  groups' assignments whose scope covers it; *see* is needed for edit,
  create, delete, review and export; a `deny` row covering the target
  removes its permissions whatever grants it (any order). Targets: the
  network (users, groups, roles, assignments, the audit: network scopes
  only), a line whole (merges, branches, following it whole, an export:
  scopes of the whole line; any deny that may touch it), an object (its
  plan bounds and routes; a region grants what lies inside, denies what
  it touches), a library file or entry. Derived data (tile packages,
  solved shapes, route bounds, rows, changes) follows the objects it
  comes from, seen "as drawn" (a section with its structures, an
  alignment with its route and points, an alignment point with its tied
  structure). Rights changes: `ohl_store_pg::rights::RightsCommand`
  (each one transaction with its audit row and `rights_rev` moved on;
  no writer's lock needed). Tile packages are kept per rights class: the
  exact set of a tile's objects a client may not see. The decisions:
  [decision log](decisions.md#2026-11-20-country-server-phase-7).
- **Country libraries** (phase 9, built 2026-11-20; the decisions:
  [decision log](decisions.md#2026-11-20-country-server-phase-9)): a
  line's `library` objects are the files of the release of each kind it
  is pinned to (`line.library_pins`); *Update library pins* changes them
  as one log entry of kind `library_pins` (its note names the kinds and
  releases; the routes using a changed entry get stale marks, `ols_meta`
  `stale_routes`) and moves the pins in the same unit of work — not
  undone by Undo. A pending draft is a `library` object named
  `request-N.ext` holding the request's text, in its requester's own
  branch only; the server refuses it elsewhere, refuses the branch's
  review and merge while it is not granted, and refuses a line's own
  file of a locked kind. The server's operations `UpdateLibraryPins`
  (asked by a client) and `LibraryPins` (what it carries out and
  broadcasts; never accepted from a client). Library changes:
  `ohl_store_pg::library::LibraryCommand` (each one transaction with its
  audit row, `library_rev` moved on). The use index is written by the
  import, kept by every command of the server, made again by a server
  for a model without one; read through the rights' one function
  (`Network::uses`).
- **Versions at scale** (phase 11, 2026-11-20; no schema change): a
  model's revisions are written as **split trees** (`PgStore::split_trees`;
  the nodes are `vc_blob` rows like any blob, each noted in `vc_blob_use`
  for the model): a commit writes the nodes and objects its tree does not
  share with its first parent's; a model's flat revisions of before stay
  readable. **Branches over a working set**: the server's operation
  `CreateWorkingSetBranch {name, from, routes, team}` makes a project
  line kept as differences (`object` rows of its branch, `vc_ref.base`)
  with its scope in the model's `line_meta` row `branch_scopes`; its use
  index rows are `lib_use` rows of its branch (the objects it changed,
  renamed and deleted with it). Its commands, commits, reviews and
  merges are decided by the rights as the decision log of phase 11 says;
  the stale marks a merge writes (`line_meta` `stale_routes`) are told to
  the connected users who may edit those routes (`Notice`).
- **An import** (`ohl network import`, `ohl_store_pg::import`): the
  current state of the file's main project line — objects, spatial index,
  meta rows, users, edit grants, surfaces — as one transaction, **one**
  `oplog` entry (kind `import`, an empty batch as command, the file and
  revision in its note) and one revision "imported from FILE" (in the
  same transaction since 2026-12-10, its blobs written in batches; no
  `--no-revision` any more); the file's
  history, other project lines, tags, point clouds and backgrounds stay
  in the file (listed in the report); twin towers (another model's
  structure within 0.5 m in plan, of the same type) listed, never merged;
  the use index of every element and (phase 9) each entry of the file's
  library files mapped onto the network's library — the same, added (a
  kind not locked), or asked for as a request (a locked kind, an entry
  that differs) — the model keeping its own files.
- **A model exported as a project file** (`ohl network export`,
  `ohl_store_pg::export`): every row of the model written through the
  store interface (`ohl_session::store::copy::copy_all`) into the normal
  tables of schema 6, with these `ols_meta` keys added —
  `network.name`, `network.line` (the model's code), `network.revision`
  (its main branch's revision), `network.library_pins` (JSON, kind →
  release), `network.library_withdrawn` (phase 9: JSON, the withdrawn
  entries it uses, `kind/entry`), `network.exported` (JSON: time and
  user). The library entries it uses are in it: its own library files
  are the pinned releases' files. In the audit.
- **An offline working set** (phase 12, 2026-11-20;
  `ohl network export-working-set`, the server's `export_working_set`):
  a part of the model (`ols_meta` `part`, the working set; the rest
  read-only) with `network.offline` and `network.neighbours`
  ([above](#an-offline-working-set-phase-12-2026-11-20)), its export
  recorded in `offline_export`. Its bundle comes back
  (`ohl network import-bundle`, the server's `import_bundle`) onto a new
  branch over the working set (`CreateWorkingSetBranch` from the export's
  base revision, phase 11's `branch_scopes`), its changes one logged
  command, then a revision on that branch — never on main; the offline
  revisions themselves are not kept (they hold a part of the line).
- **Commands made directly on main** (phase 12's first item, 2026-11-20;
  nothing stored): checked by the rules of shared towers against the
  routes that are their user's (`Session::with_command_routes`): their
  stale marks are the model's `line_meta` `stale_routes`, their owners
  told (`notice`).

### The server's messages (protocol 3)

**Built 2026-11-19 for phase 5** (ADR-0013 and the
[ADR-0005 amendment](../adr/0005-collaboration-session-model.md), in
active development): `ohl_server::ClientMsg` / `ServerMsg`, JSON, one per
length-prefixed QUIC message or WebSocket text message (`"type"`:
snake case). **Protocol 3** since 2026-11-19: a client of another
protocol is refused with a message saying which side to update. The
messages of protocol 2 are unchanged; a file server speaks 3 with them
alone (a network's messages sent to it get a notice).

| Message | Fields | Meaning |
|---|---|---|
| client `sign_in_options` | `protocol` | asked first instead of joining (2026-11-20, OHL-Design's Connect to… window; the web client's socket too, whose page offers the organisation's sign-in since 2026-11-21 and then joins with `join` and `id_token`): answered with `sign_in`, then the connection closes. A server of before closes it unanswered (invitations only) — no new protocol |
| server `sign_in` | `oidc`? (`issuer`, `client_id`), `kind`? (`project`, `network`; 2026-12-26) | how the server takes sign-ins: personal invitations always; the OIDC provider's issuer and the client id its tokens are for when it checks them. `kind`: whether it is a project's or a network's server, nothing more of it; missing from a server of before, and one a program does not know counts as not said: the user chooses. Another protocol's question gets `refused` |
| client `join` | `protocol`, `user`, `code`, `model`?, `since`?, `routes`, `tiles`, `held`, `working_set`?, `see_as`? | a network's client's first message (the `hello` of 2 still joins: a browser as a viewer; a desktop's hello is refused with what to do): follow `model` whole (its copy follows the welcome as a project file does, unless `held`), the changes after position `since` first, the working set's `routes`, the `tiles` viewed; phase 6: or a `working_set` (`spec`) as a partial replica — its replica follows the welcome as a project file (unless `held`: then `hold`), then its `rows`; phase 7: only the network's users join, each with their personal invitation (the general one admits nobody); `model` needs see on the whole line, a `working_set` see on everything its replica holds; `see_as` (whoever manages rights): what both users may see, nothing changed, in the audit; phase 13: `id_token`? — an OIDC ID token in place of the code (`code` empty), its subject mapped to `user` by a network admin; a personal code may be `G.UNTIL.MAC` (its generation and last day) |
| client `interest` | `routes`, `tiles` (`{tile: [level, x, y], rev?}`) | what it follows from now on, in place of the last: a tile new to it, or held at another revision, comes as a package |
| client `catch` | `since` | every change of its interest after `since` |
| client `pick` | `id`, `model`, `picks` | phase 6: the working set of `picks` worked out and snapped, answered with `extent` of the same id (nothing kept) |
| client `set_working_set` | `spec` (`name`?, `model`, `picks`) | phase 6: a replica follows this working set from now on (on the same model): answered with `rows` (what came, what went) |
| client `hold` | `objects` (`[kind, id, hash]`) | phase 6: a replica joining again (`join` with `working_set` and `held`) says what it holds: answered with `rows` (only what differs) |
| client `save_working_set`, `delete_working_set`, `working_sets` | `spec` / `name` / — | phase 6: the user's saved working sets (answered with `working_sets`) |
| client `route_detail` | `model`, `route` | phase 6: a route's structures with their stations (answered with `route_detail`) |
| client `request_on` | `id`, `model`, `op`, `line` | an edit of a model (`request` acts on the model the client follows) |
| server `network` | `name`, `crs`, `grid_size`, `tile_level`, `context_case`, `at`, `heartbeat_ms`, `bounds`, `models` (`code`, `name`, `structures`), `routes` (`id`, `model`, `name`, `bounds`) | what the network holds, after the welcome |
| server `change` | `model`, `user`, `op`, `line`, `seq`, `first`, `at`, `tiles`, `routes` | an operation applied, to the clients whose interest it touches; a replica replays it numbering its log entries from `first` (`ohl_server::client::replay_change`) |
| server `tile` | `tile`, `rev`, `bounds`, `case`, `structures` (`model`, `id`, `position`, `orientation_deg`, `type_name`, `height`, `stick`: segments), `wires` (`model`, `section`, `color`, `spans`: points, sag, max. tension; `error`), `routes` (`model`, `route`, `alignment`, `points`: its segments in the tile), `labels`, `notes` | a tile of the context at its revision |
| server `tiles_changed` | `tiles`, `at`, `reason` | a change too large to follow (more tiles than a setting, or a merge): read these tiles again; phase 7: also a change the client may not see all of (and, after a catch-up, the changes of lines it does not see whole) — never the change itself |
| server `heartbeat` | `at`, `last` | the stream's position and the last change sent to this client: a client that has not received `last` missed something |
| server `catch_up` | `from`, `to`, `changes`, `incomplete` | the changes asked for, in order; `incomplete`: more than a catch-up carries (10 000 by default) — read again |
| server `extent` | `id`, `model`, `result` (`Ok`: `routes` (`route`, `whole`, `alignment`, `from`, `to`, `first`, `last`, `structures`, `outline`), `structures`, `sections`, `jumpers`, `spacers`, `context`, `bounds`, `notes`; `Err`: why) | phase 6: a working set as the server snapped it |
| server `rows` | `model`, `at`, `user`?, `what`?, `rows` (`puts`, `deletes`, `wanted`?, `users`?), `spec`? | phase 6: rows a working set's replica takes (after a change touching it — on its own queue before the change's broadcast, so before the answer to its own edit —, a working set changed, a replica joining again) |
| server `working_sets` | `sets` (`spec`, `routes`, `time`) | phase 6: the user's saved working sets |
| server `route_detail` | `model`, `result` (`Ok`: `route`, `name`, `alignments` (`id`, `name`, `length`), `structures` (`id`, `station`, `position`)) | phase 6: a route's structures in station order (phase 7: those its user may see) |

Phase 7 (2026-11-20): what a network's server sends is filtered by the
rights' one function — `network` lists the lines its user may see
something of and the routes they may see (bounds and counts of what they
see), `tile` holds what they may see (packages kept per rights class),
`change` goes only to who may see all of it, `rows` and `extent` hold
nothing hidden (an object a change hides from the user is among that
change's `deletes`, one it shows is put whole; no field added), the users' presence and the soft locks (`peers`,
`locks`, the welcome) are left out for users who do not see everything,
and an error naming an object its user may not see is "refused: it
touches objects you have no access to (ask a network admin)". A client
whose rights changed gets a `notice` and is let go (it joins again).

O17, C3's question 16 (2026-12-11; no protocol step, fields added and
left out when empty): `update_library_pins` takes `route`? (that route's
own pins: its library set, the kinds a route pins only) and
`library_pins` carries `route`? (its `pins` are then the route's after,
whole) and `entries` (`[id, entry or null]`: the route library entries
put or removed, [above](#a-routes-library-entries-session-schema-9-2026-12-11)).
In place (question 20's rule) where the model's files changed change no
entry in use and every route entry changed is a wire no element uses.

Phase 9 (2026-11-20): two operations (`op`, in `request_on` and
`change`), no new message — `update_library_pins` (`kinds`, `release`?:
asked by a client, planned by the server, never applied as such) and
`library_pins` (`pins`, `changes` — `[kind, name, text or null]` —,
`stale`, `note`: what the server carries out, broadcasts and replicas
replay; refused from a client); a file server refuses both. A
`library_pins` change reaches clients that may not see the whole line
as "read these tiles again", as any library change.

Phase 10 (2026-11-20; protocol 3, messages added; built, in active
development, not approved yet): checks on a working set with their
neighbours pulled in, computed by the server
([theory](../theory/scoped-checks.md)). Nothing is stored: no table,
column or meta key is added to the network's database (network schema 5
unchanged) or to the project file.

| Message | Fields | Meaning |
|---|---|---|
| client `check` | `id`, `working_set`? (`spec`; none: the one the connection follows), `check` (`kind`: `clearances` — `case`, `rules` (a rule file's text) —; `fields` — `case`, `distance`?, `amps`?, `limit_ut`? —; `electric_field` (2026-11-24) — `case`, `distance`?, `limit_kv_m`? (the lines within the distance solved together, `ohl_scope::electric::electric_field` → `ElectricResult`) —; `structure_loads` — `structures` (none: those of the working set with a twin)) | a check on the working set, its neighbours pulled in by the check's reach; refused when the working set reaches what its user may not see (as a pick); paced as the working-set requests |
| server `check_result` | `id`, `result` (`Ok`: `check`, `model`, `reach` (in words), `status` ("every part checked" / "NOT ALL CHECKED"), `findings` (`what`, `on`, `against`?, `measure`, `value`, `required`?, `violates`, `at`?, `hidden`), `results`, `violations`, `pulled` (`lines`, `routes`, `objects`, `hidden`, `read`), `not_all_checked`, `notes`, `seconds`, `both_still_shapes` (2026-12-17: the jumpers of two shapes without wind looked at in both; not there, an older program's result: false, and `ScopedReport::left_out` says what a clearance result left out); `Err`: why) | the result as its user may see it: a neighbour the user may not see is never named nor placed (`against` "a hidden object of another line", no `at`, `hidden`), counted in `pulled.hidden`; texts naming one replaced |
| server `check_stale` | `id`, `reason` | what result `id` used changed (an object it used or read, a tile its reach covers, a line it read changed at large): sent once; `reason` names the change only when its user may see it. OHL-Design marks the working set's routes out of date in its replica (`stale_routes`, phase 8's marks, `Session::mark_stale`) |

The engine's records (`ohl_scope`, not stored): `Reach` (`own`, `wires`
— metres —, `towers` — tolerance —, `lines` — metres —, `unknown` —
metres), `Neighbour` (`model`, `kind`: section / jumper / structure,
`id`), `PulledIn` (`read`, `used`), `WorkingSet` (`model`, `sections`,
`jumpers`, `structures`), `SpanChord` (a span's structures in plan, the
bound of its wire, its top). `ohl_clearance::CaseTargets` gained
`min_reach` (the wire-to-wire checks look at least this far; 0: as
before).

Phase 12 (2026-11-20): two messages each way, and `create_working_set_branch`'s
`from` may be a revision of the model (its whole id) —

| Message | Fields | Meaning |
|---|---|---|
| client `export_working_set` | `id`, `working_set` (`spec`), `reach`? (m, default 500, at most 10 000) | an offline working set of `working_set` (needs see on everything it holds, export on each object of the working set, and something editable on each of its routes); paced as the working-set requests |
| server `working_set_exported` | `id`, `result` (`Ok`: `report` — `model`, `number`, `bytes`, `wanted`, `context`, `neighbour_lines`, `neighbour_sections`, `left_out` (`other_lines`, `this_line`), `base`, `export`, `recorded_first`, `seconds`, phase 14 `changed_meanwhile` and `stale` (objects of it or within its reach changed on the server while it was written on the exports' thread — not in the file; absent from a server of before: 0 and false) — and `file`, the project file in base64 (at most what a message carries, 64 MB); `Err`: why, naming nothing its user may not see) | the file written and recorded; the main line's changes recorded first when it had some (by the exporter, by phase 11's rule) |
| client `import_bundle` | `id`, `bundle` (the bundle format), `branch`? (default `offline-USER-N-K`) | an offline working set's work brought back |
| server `bundle_imported` | `id`, `result` (`Ok`: `model`, `branch`, `revisions`, `puts`, `deletes`, `conflicts` (the objects it changes that changed on main since the export, as its user may see them), `context_changed`, `seconds`; `Err`: why) | applied on a new branch over the working set made from the export's base, committed; or refused, nothing kept |
| client `import_branches` (C4, 2026-12-12) | `id`, `name` (the file's name: the branches' stem), `file` (the exported project file, base64, one file: its log folded in) | an exported file's work brought back as branches |
| server `branches_imported` (C4) | `id`, `result` (`Ok`: `model`, `export`, `routes`, `lines` — per project line: `line`, `branch` or `refused`, `unchanged`, `revisions`, `puts`, `deletes`, `renamed` (`kind from → to`), `libraries_left_out`, `read_only_ignored`, `conflicts`, `routes_changed`, `routes_reached` —, `seconds`; `Err`: why the whole file is refused) | one branch over the export's routes per project line changed since the export; a line refused leaves nothing |

OHL-Design's Offline working set window (2026-11-21) sends
`export_working_set` and `import_bundle` on its joined connection (one
per user) and writes the exported file itself (never over a file); no
message or format changed. `ohl-server`'s feature `offline-checks` (the
scoped checks on a file, without the database; `network` includes it)
lets the desktop run `check-offline`'s code.

Phase 11 (2026-11-20): one operation, no new message —
`create_working_set_branch` (`name`, `from`: a project line, `routes`,
`team`?: users or groups) makes a branch over a working set (a project
line kept as differences, its scope in the model's `branch_scopes` meta
row); requests on it name it as their `line`. Its changes reach only
clients seeing the whole line (as every branch's); a merge of it into
main that marks other routes out of date sends a `notice` ("line L:
route R's results are out of date (…, by U)") to each connected user who
may edit such a route, in words they may see.

**The admin messages** (2026-11-28, OHL-Server stages A and B; additive,
protocol 3 kept; `ohl_server::admin`, handled in
`crates/ohl-server/src/network_admin.rs`; in active development):

| Message | Fields | Meaning |
|---|---|---|
| client `admin` | `id`, `ask` (`"ask"`: `overview`, `sessions`, `disconnect` {`client`, `reason`}, `log` {`after`, `filter`}, `backups`, `backup_now`, `restore_drill` {`backup`}, `settings`, `rights`, `change` {`command`}, `preview` {`command`}, `invite` {`name`, `display`?, `days`?}, `reissue` {`name`, `days`?}, `see_as` {`user`}, `map`, `structures` {`bounds`}, `route_structures` {`model`, `route`}, `libraries`) | an admin app's question or action; `command` is an `ohl_session::rights::RightsCommand` (tagged `"do"`, the same JSON as before; the type moved from `ohl_store_pg::rights`, which re-exports it) |
| server `admin` | `id`, `result` (`Ok`: `{"reply": KIND, "data": …}` — `overview` (`Overview`), `sessions` (`SessionRow`s: `client`, `user`, `since` Unix s, `follows`, `see_as`?), `done` (words), `log` (`LogPage`: `lines` [{`n`, `time`, `text`}], `last`), `backups` (`BackupList`), `settings` (`SettingRow`s: `key`, `value`, `source` `start`/`network`, `note`), `rights` (`RightsView`), `preview` (`WhatChanges`: `users` [{`user`, `gained`, `lost`}], `gaining`, `losing`, `gained`, `lost`, `notes`), `invitation` (`user`, `code`, `until`?), `see_as` (`SeeAsView`), `map` (`AdminMap`: `crs`, `bounds`, `lines`, `routes` [{`id`, `model`, `name`, `voltage_kv`?, `owner`, `lines` (polylines, ≤ 64 points each), `structures`, `stale`?, `in_use`, `locks`}], `shared`), `structures` (`MapDot`s: `model`, `id`, `at`, `shared`; ≤ 20 000), `libraries` (`LibraryKindRow`s); `Err`: why) | answered once per question; a backup or a drill when done |
| server `network` | + `admin` (0 when absent) | the admin messages' version the server speaks (1); an app refuses a server of 0 |

A file server answers `admin` with a refusal (its admin rights are in
OHL-Design). Nothing of the project file or the network's schema
changed. `ohl network serve` gained `--backup-dir` and
`--drill-database` (`NetOptions::backup_dir`, `drill_database`).
OHL-Server keeps on the admin's computer, in its settings (eframe
storage `OHL-Server`), only the map's region outlines (`ohl-server.regions`:
JSON list of `{name, rings: [[[x, y], …], …]}` in the network's
coordinates) and (stage C) its background map server
(`ohl-server.background`: `{url, on}`, empty and off by default); never
a connection string, an invitation or a token.

**The admin messages of stages C to F** (2026-11-28; admin messages
version 2, additive, protocol 3 kept; handled in
`crates/ohl-server/src/network_admin_cf.rs`; in active development). New
`ask`s and their `reply`s:

| `ask` (fields) | `reply` (`data`) | Meaning |
|---|---|---|
| `shared_towers` | `shared_towers` (`SharedList`: `rows` [{`model`, `id`, `at`, `routes` [{`id`, `name`, `stale`?}]}] ≤ 5000, `total`, `stale`) | towers on two routes or more the asker may see |
| `shared_tower` {`model`, `id`} | `shared_tower` (`SharedDetail`: `row`, `editors`? — users who may edit it, to who manages rights on its line) | one shared tower |
| `twins` {`model`, `tolerance`?} | `twins` (`TwinRow`s: `line`, `structure`, `other_line`, `other`, `distance_m`, `structure_type`?) | a line's twin towers (never merged) |
| `library_page` | `library_page` (`LibraryPage`: `kinds` [{`kind`, `locked`, `maintainers`, `releases`, `files` [{`file`, `locked`, `entries` [{`id`, `version`, `release`?, `withdrawn`}]}], `maintain`}], `requests` [`RequestRow`], `lines` [{`line`, `built`, `kinds` [{`kind`, `pinned`?, `latest`?, `behind`, `withdrawn_used`}]}]) | the Libraries page |
| `uses` {`kind`, `entry`} | `uses` (`UseRow`s: `line`, `branch`, `object_kind`, `object`, `routes`) | the use index |
| `library` {`action`} | `done` | a maintainer's change; `action` tagged `"do"`: `lock` {`kind`, `file`?, `locked`, `note`}, `grant` {`id`, `note`}, `refuse` {`id`, `note`}, `release` {`kind`, `tag`, `notes`}, `withdraw` {`kind`, `file`, `entry`, `note`}, `restore` {`kind`, `file`, `entry`} |
| `pins_plan` {`line`, `kinds`} | `pins` (`PinsView`: `line`, `built`, `kinds` [{`kind`, `from`?, `to`, `files`, `changed`, `used_changed`, `stale_routes`, `kept`, `withdrawn_used`, `refused`?}], `moves`, `refusal`?, `text`) | Update library pins proposed |
| `update_pins` {`line`, `kinds`} | `done` | carried out (the line's own command) |
| `lines` | `lines` (`LineRow`s: `code`, `name`, `routes`, `structures`, `sections`, `stale`, `whole`, `may_export`) | the Lines page |
| `export_line` {`model`} | `transfer` (`TransferInfo`: `token`, `name`, `bytes`, `note`) | a model written as a project file on the server (answered when written) |
| `download` {`token`, `offset`} | `chunk` (`ChunkData`: `offset`, `data` base64 ≤ 512 KiB, `last`) | a piece of it |
| `upload_start` {`name`, `bytes`} | `transfer` | a project file to import starts (≤ 8 GB) |
| `upload` {`token`, `offset`, `data`} | `received` (bytes so far) | a piece of it, in order |
| `import_line` {`token`, `code`, `name`?, `tolerance`?} | `imported` (`ImportView`: `line`, `name`, `file`, `objects`, `renamed`, `twins`, `users`, `left_in_file`, `text`, `seconds`) | the network import |
| `transfer_done` {`token`} | `done` | the file removed from the server |
| `audit` {`filter` {`user`, `action`, `target`, `text`, `from`, `until`}, `before`?, `limit`} | `audit` (`AuditPage`: `rows` [{`id`, `time`, `user`, `action`, `target`, `detail`}] newest first, `total`, `more`) | a page of the audit (≤ 1000 rows) |
| `identities` | `identities` (`IdentityRow`s: `issuer`, `subject`, `user`) | the OIDC identities mapped |
| `explain` {`user`, `permission`, `line`?, `kind`?, `id`?} | `explain` (`ExplainView`: `user`, `permission`, `target`, `may`, `granted_by`, `denied_by`, `notes`) | why a user may or may not |
| `set_setting` {`key`, `value`} | `done` | a network setting changed |

The server's `network` message says `admin`: 2. A file held for a
connection lives in `admin-TOKEN/` of the server's copies folder until
fetched, imported, cancelled or the connection ends. The audit is read
by `ohl_store_pg::Network::audit_page` (`AuditQuery`); a region scope's
edges may not cross (`ohl_session::rights::region_self_crosses`, in
`Scope::check`). No schema change; the desktop `.ohl` format unchanged.

**A user's own rights** (2026-12-08, the help review's V1-2; additive,
protocol 3 kept; admin messages **version 3**): any user of a network
asks about themselves — no admin question, no audit row.

| Message | Fields | Meaning |
|---|---|---|
| client `my_rights` | — | the user's own assignments and groups (OHL-Design's Roles page on a network; sent only to a server whose `network` says `admin` ≥ 3); paced with the working set questions |
| server `my_rights` | `user`, `groups`, `network_admin`, `active`, `assignments` (words: `#N user:NAME is ROLE on SCOPE`, the user's own and their groups', in order), `hidden_denies` | the answer (`ohl_server::MyRights`); a deny of a role holding *see* (or of everything) is counted in `hidden_denies`, never described — its scope would name what the user may not see. A file server answers with a notice |

**The note beside a joined copy** (2026-12-08, V1-3; OHL-Design's own,
no project format change): `NAME.ohl.joined` beside each copy in the
folder of joined projects (`remote::joined_file`,
`network_window::replica_file`), JSON `{"seq", "revisions", "refs", "backgrounds"}` —
the copy's last log entry and its numbers of revisions and of branches
and tags when the server last gave it (`joined_copy::Held`), and since
2026-12-26 the background images, drawings and height model it gave,
each as `[what, "name, size, date"]` (`ohl_background::held`;
missing or `null`: not known, a note of an earlier version), written
after a join and when the copy is closed while joined (the backgrounds
then as they were at the join). Before a join
replaces the copy, one that differs from its note, has none or cannot be
read is copied beside it as `NAME-kept-YYYY-MM-DD-HHMMSS.ohl` (UTC;
`-2` … when taken; `joined_copy::keep_before_join`); OpenOHL never
deletes it.

**The admin messages of a route's library pins** (2026-12-27; admin
messages **version 8**, additive, protocol 4 kept; handled in
`crates/ohl-server/src/network_admin_pins.rs`; built, in active
development, not approved yet). Two messages of their own rather than a
field in the line's `pins_plan` and `update_pins`, which an older server
would pass over and move the whole line's pins:

| `ask` (fields) | `reply` (`data`) | Meaning |
|---|---|---|
| `route_pins_plan` {`line`, `route`, `pins`? (kind → release, empty: the line's; a kind not named stays)} | `route_pins` (`RoutePinsView`: `line`, `route`, `built`, `kinds` [{`kind`, `line`?, `own`?, `releases` newest first ≤ 200}], `asked`, `plan` [the kinds of `pins`' reply], `shared` [{`object_kind`, `object`, `kind`, `entry`, `routes`}] ≤ 500, `shared_total`, `moves`, `refusal`?) | what the route takes, may take, and what `pins` would do |
| `update_route_pins` {`line`, `route`, `pins`} | `done` | carried out (the line's own `library_pins` command; whole, or refused) |

`library_page`'s `lines` gained `routes`? ([{`routes`, `kinds`}], the
routes pinned alike together, ≤ 5000 named) and `routes_more`?, both left
out when empty. The store, its schema and the `library_pins` operation
are unchanged.

**Version 9** (2026-12-31, additive, protocol 5 and schema kept; built, in
active development, not approved yet): `missing` (true; left out else) on a
route's row in `library_page` (`routes[].kinds[]`) and on `route_pins`'
`kinds[]`: the line lacks entries of the release the route is pinned to
(`Network::pins_lost`: an entry of the release at another version than the
line's files hold it, with no `route:…` entry naming the route). A release
alike the line's keeps no entry and is never missing one. Asking for the
route's own pins again (`update_route_pins`) puts the entries back.
OHL-Design is told in the message there is, `out_of_date`: a mark of
`count` 0, or one more notice in the route's mark, by nobody (`user` empty)
and beginning *NOT CHECKED: library entries missing:*
(`crates/ohl-server/src/lost_entries.rs`); an older OHL-Design shows the
words as the last change.

**Version 10** (2026-12-31, additive, protocol 5 and schema kept; built, in
active development, not approved yet): `lapsed` (left out when empty) on
`rights`' answer: [{`assignment`? (its number; none: a route's settings),
`line`, `route`? (of the settings), `words`, `open` (it was to hide or guard
something and does not)}], of the rights the asker manages
(`crates/ohl-server/src/network_admin_lapsed.rs`). Worked out when asked for;
nothing is stored.

**The admin messages of the Routes and Branches pages** (2026-12-24;
admin messages **version 5**, additive, protocol 4 kept; handled in
`crates/ohl-server/src/network_admin_routes.rs`; built, in active
development, not approved yet). No stored format and no schema changes.
`LastChange` is {`time`, `user`, `what`}.

| `ask` (fields) | `reply` (`data`) | Meaning |
|---|---|---|
| `routes` | `routes` (`RoutesView`: `rows` [{`model`, `route`, `name`, `admins`?, `owner_group`?, `built`, `protected`, `revision`?, `changed`?, `tags`, `stale`?, `structures`, `branches`, `may_export`, `may_guard`, `may_own`}], `unrecorded` — the models with changes on main no history records yet) | the routes the asker may see |
| `route_history` {`model`, `route`, `skip`, `limit`} | `route_history` (`HistoryView`: `rows` [{`id`, `change`, `merge`, `main` (the route's main now), `tags`}] newest first, those made on branches too, `total`, `tags` [{`name`, `revision`, `made`}]) | a page of a route's history (100, at most 500) |
| `export_routes` {`model`, `routes`, `reach`?} | `transfer` | chosen routes as a project file, then `download` |
| `branches` | `branches` (`BranchesView`: `rows` [{`model`, `branch` (`RouteBranchRow`), `reached`, `hidden_routes`, `objects`?, `overlaps`, `last`?, `may_give`}] ≤ 1000, `total`, `uncounted` — branches worked on while the server still reads what they change; 0: all read) | the branches over routes |
| `branch_page` {`model`, `branch`, `checks`} | `branch_page` (`page`: `ohl_session::branch_page::BranchPage`; `checks`?) | what a branch changes |
| `branch_members` {`model`, `branch`} | `branch_members` (`MembersView`: `maker`, `state`, `members` [{`assignment`, `gives`, `may_take`}], `hidden`, `routes` [{`route`, `name`, `covered`, `guard`, `approval`, `approvers`?, `may_give`}], `without`, `acts` ≤ 200) | its members, approvals, acts |
| `branch_overlay` {`model`, `branch`} | `branch_overlay` (`BranchOverlay`, as OHL-Design is told) | its changes, placed |

The audit's `filter` gains `branch` (`MODEL/BRANCH`, left out when
empty): the rows whose target is `MODEL/BRANCH` (or starts so, then
`: `), and the rights rows whose scope, before or after, names that
branch. Never sent to an older server, which would leave it out without a
word. A `BranchPage` is now read from JSON too; two counts
(`live_more`, `objects_more`: what a shortened page left out) are left
out when 0, so a saved page is unchanged.

### A branch over routes, asked for and acted on by OHL-Design (2026-12-24)

Built, in active development (not approved yet). Additive, protocol 4 kept; no stored format
changes. A server knows it from admin messages **version 6** (`network`'s `admin`) on; an older
one is never sent it. Types: `ohl_server::on_branch`; handled in
`crates/ohl-server/src/network_branches.rs`.

Client `on_branch` {`id`, `model`, `ask`}; server `on_branch` {`id`, `result`: the reply or the
refusal}. An act carried out is answered as any edit is, with `response` of its `id`.

| `ask` (fields) | `reply` (`data`) | Meaning |
|---|---|---|
| `page` {`branch`, `checks`} | `page` (`seen`, `page`: `BranchPage`, `checks`?) | what it changes |
| `standing` {`branch`} | `standing` (`members`: `MembersView`, `seen`, `uncommitted`, `groups`, `review`? {`id`, `reviewers`, `hidden`}, `submit`?, `merge`?, `decide` [[`route`, `why not`?]]) | where it stands; a reason where the asker may not |
| `plan` {`branch`, `routes`?, `choices`} | `plan` (`branch`, `routes`, `hidden_routes`, `all`, `seen`, `conflicts` ≤ 300, `changes`: `Diff` without the values, ≤ 300, `summary`, `more`, `hidden`, `problem`?, `notes`, `refusal`?) | what a merge would change; nothing is changed |
| `submit` {`branch`, `seen`, `reviewers`, `note`, `route`?} | – | submitted for review; with `route`: its part there again, alone |
| `decide` {`branch`, `seen`, `route`, `approve`, `comment`, `over`?} | – | one route's part approved or rejected; `over`: whose rejects the user knows an approval ends |
| `reject` {`branch`, `seen`, `comment`} | – | the whole review rejected and closed |
| `merge` {`branch`, `seen`, `routes`?, `message`?, `choices`} | – | merged into the mains |

`seen` is the state looked at, opaque to a client: the branch's last commit, `*` after it when work
is not committed; a plan's also `+` and a SHA-256 over the last revision of each route's main it goes
into and of the model's own history. An act whose `seen` is not the state now is refused. A decision
is kept as before (`route_approvals`, tied to the route's tree); the detail of its row in the branch's
audit (`route_branch_audit`) ends with the right it was given by since 2026-12-25: `(by right #12 on the
route)`, `on the branch`, `as its admin`; in a project file `(by a reviewer named)` or `(by an admin)`.

**Branches over a working set in the same messages** (2026-12-27, additive, no new version;
`crates/ohl-server/src/network_set_branches.rs`; built, in active development, not approved yet):
`route_branches`' answer says `working_sets` true and lists them, each with `team` (the users and
groups of its `BranchScope`; absent: a branch over routes), its `routes` without a `base`, its state
*open* or *main has all of it*. `on_branch` answers `standing`, `plan` and `merge` (whole: `routes` is
refused; `seen`: the branch's last commit and a SHA-256 of main's), and refuses the rest in words; the
merge is the model's own `merge` operation. A client of before lists them like the others and is told
the refusals; a server of before leaves both fields out and does not list them, and OHL-Design says so.

**Admin messages version 7** (2026-12-25, additive): `reject`, `route` of `submit`, `over` of
`decide`; `standing` gains `again` [[`route`, `why not`?]] and `reject`? (left out by an older
server: read as "it may not"); an approval's row (`ApprovalRow`) `approved_before`,
`rejected_before` and `again`? {`user`, `time`, `note`}, its `needed` true while the part is
rejected; a branch's row (`RouteBranchRow`) `rejected`; the operation `submit_route_branch` `route`?.
To a program of version 6 or before a rejected route reads as waiting. An older server refuses a
`submit` with `route` (the branch is submitted already).

On a
network `decide_route_approval` sent as a plain operation is refused: it names no state.

### The plugin set (protocol 4)

**Built 2026-12-08** (built, in active development, not approved yet;
[decisions](decisions.md#2026-12-08-decided-and-built-the-plugin-set-o17),
[user guide](../user-guide/server.md#the-plugin-set)). **Protocol 4**:
the messages below added, nothing of protocol 3 changed (a client of
protocol 3 is refused with the same words as before, saying which side
to update; the web client speaks 4 and sends no plugins). Admin messages
**version 4**.

**Stored** (`ohl_session::plugin_set`): meta key `plugin_set` of a
project file, and of each line of a network (`line_meta`), JSON
`{"plugins": [{"name", "version", "hash", "by"}]}` sorted by name —
`hash` the plugin's content hash (64 hex digits, SHA-256:
`ohl_plugins::content_hash`, over each file's relative path, a zero
byte, its length as 8 bytes little-endian and its bytes, sorted by path;
`target/`, hidden entries and `__pycache__` left out, the WebAssembly
entry added wherever it lies), `by` who set the entry (`proposed`: the
proposal; `version` and `hash` empty while not set yet, matching
nobody). Not logged, not in revisions (as the settings); the key is
removed when the set is empty. An offline working set's export carries
its line's `plugin_set` in its meta, and the file records meta key
`offline_plugins`: `[{"name", "version", "hash"}]`, each plugin of the
set it was opened or bundled with (kept once each). The bundle
(`ohl_session::versions::Bundle`) gains `plugins` (the same list; left
out when empty, so older bundles read as before). The desktop project
format is otherwise unchanged. What a project **names**
(`Session::named_plugins`): in each library file (`kind/name`) and
project setting (`setting KEY`), every string value `plugin:NAME` and
every value of a `"plugin"` key (JSON nested in strings read too).

| Message | Fields | Meaning |
|---|---|---|
| client `hello`, `join` | + `plugins`? (`[{name, version, hash}]`) | the plugins of the set the client has installed and allowed (never its whole list). Left out on a first try: a server with a set then answers `plugins` and `refused` (not recorded), and the client joins again with the plugins the answer names (`ohl_server::client::plugins_for`) |
| server `plugins` | `model`?, `required` (`[{name, version, hash, by}]`), `mismatches` (`[{required, yours?}]`), `read_only`? | the set and the client's match (`PluginStatus`): before `refused` when refused for plugins; after the welcome when the set is not empty; again to everyone connected after a change of the set (`read_only`: why the client may not write) |
| client `plugins` | `model`?, `have` | the client reports its plugins again (installed, turned on, allowed): answered with `plugins`; once matching it writes again. At most 64 entries; paced |
| admin ask `plugins` | `model` | a line's set (`PluginSetView`: `plugins` — `{plugin, named_by}` —, `named_outside`, `connected` — `[user, matching]` —, `refused` — `{user, time, mismatches}`, the newest 100 —, `done`); needs *manage rights* on the line |
| admin ask `change_plugins` | `model`, `change` (`{"do": "view"}`, `{"do": "require", name, version, hash}`, `{"do": "require_theirs", name, user}`, `{"do": "remove", name}`, `{"do": "propose", have}`) | changes the set, everyone on the line checked again; audit action `plugin_set`, target `line:CODE`, what changed in words |
| admin reply `plugins` | `PluginSetView` | the answer to both |

A join refused for plugins is audited as `refused` on a network. An
edit (`request`, `request_on`) naming a plugin outside the set
(`plugin_gate::outside_set`) is refused for everyone; a read-only
client's edits are refused with its `read_only` text. A bundle whose
`plugins` differ from the line's set in version or hash, or lack one of
its plugins (on the safe side: not known what it was worked on with), is
refused (`plugin_gate::bundle_refusal`).

### Pieces of large data (protocol 5)

**Built 2026-12-27** (built, in active development, not approved yet;
[decisions](decisions.md#2026-12-27-a-terrain-background-for-the-server-handed-out),
[user guide](../user-guide/server-background.md#hand-it-out)):
`ohl_server::fetch`. **Protocol 5**: the messages below added, nothing of
protocol 4 changed; a client of another protocol is refused, saying which side
to update. The database's schema and the admin messages stay as they are. Used
now for the tiles of the `.ohlbg` file; meant for the points of flights and
pieces of ground too.

| Message | Fields | Meaning |
|---|---|---|
| server `network` | + `background` (`[{kind, of, crs, x0, y0, cell, side, finest, coarsest, everywhere, credit}]`) | the sets there are: the `kind` to ask for, the set's name `of` (another grid has another), its system, north-west corner, level 0's pixel or sample distance (level *k*: 2ᵏ of it), cells across a tile, the levels, the level from which on it is there for everybody, whose data it is. Never which tiles exist |
| server `backgrounds` | `backgrounds` (as above) | the sets changed while the server runs, or another file has taken the place of theirs: the ones before go |
| client `fetch` | `queue` (`view`, `long`), `items` (`[{id, kind, of, level, x, y, classes, have?}]`) | the pieces wanted, the first first. A `view` list takes the place of the one before; `long` holds one piece, kept until it is sent. `id` is the client's, new for every wish: named again in the next list, a piece comes once. `classes` is empty for tiles. `have`: the digest of the bytes the client holds |
| server `fetch_refused` | `queue`, `reason` | the list is not taken (too long, too many lists, a long fetch while one runs); the one before goes on |

**An answer** travels beside the messages: over QUIC on a stream of the
server's for each queue, one answer after the other, of lower priority than
the messages; over a WebSocket as one binary message. It is the header's length
(u32, little endian, at most 64 KiB), the header (JSON) and the bytes as they
are stored:

| Header field | Meaning |
|---|---|
| `id`, `queue` | the item's |
| `state` | `sent`: its bytes follow; `have`: the client holds them; `none`: there is none, or the user may not see it — not told apart; `unknown`: this server knows no such kind |
| `digest` | SHA-256 of all its bytes, hexadecimal |
| `lengths` | the bytes of each stored block that follows (one for a tile) |
| `digests` | a digest for each block: kept free, none sent yet |

**Kinds:** `photo` (a `photo_tile` as stored), `height` (a `height_tile` as
stored) and `height.web`: the same bytes packed with zlib instead of Zstandard,
which browsers cannot unpack — format, gaps flag, the length of the residuals,
the residuals, the mask of the gaps. **Limits:** 256 items, 80 characters a text, 32
classes, 1 MiB waiting and 24 MB a second for a client, 10 lists a second (20
at once), two reading threads for all. Tested: `fetch::tests`,
`background_tests`.

### A route marked up to date (protocol 5)

**Built 2026-12-27** (built, in active development, not approved yet;
[decisions](decisions.md#2026-12-27-a-route-marked-up-to-date-for-everybody),
[user guide](../user-guide/shared-towers.md#what-is-allowed-results-out-of-date)).

| Message | Fields | Meaning |
|---|---|---|
| operation `mark_up_to_date` (in a client's `request`, `request_on`) | `route`, `seen` (`{since, count}`) | the route's mark in `stale_routes` taken off, if it is still the one seen: the same first log entry `since` and number of notices `count` (`Session::mark_up_to_date`). No log entry; always about the main line, whichever branch the request names. Sent on as every operation: `applied`, or a network's `change` to who sees the route and has it in view |
| server `out_of_date` (a network's, to a client with a working set) | `model`, `routes` (`{route id: Stale}`) | all routes of its working set that are out of date and that it may see; none: every one is up to date. `notices` holds the last one only, at most 500 characters, without what the user may not see. After the join, and when it changes |

A partial copy keeps `out_of_date` in its file under `network.out_of_date`,
apart from `stale_routes`, which there holds the marks of its own checks.
Tested: `mark_tests`.

## What a plugin sees

Plugin tiers and manifests: [Writing plugins](plugins.md) and ADR-0003.
**Manifest `[reach]`** (2026-11-20, the country server's phase 10;
optional, additive: `sdk = "0.3"` unchanged, a manifest without it reads
as before and declares no reach; hosts before refuse it, as every unknown
key): `default` (m) and `check` (check id → m), each 0 to 10 000 m — how
far from the checked wires other objects can change a check's result
(`ohl_plugins::CheckReach`, `Manifest::check_reach`; none declared: the
working set's whole line and every line within 2 km;
[A check's reach](plugins.md#a-checks-reach)).
**Manifest `[help]`** (2026-11-12; optional, additive: `sdk = "0.3"`
unchanged, a manifest without it reads as before; hosts before refuse
it, as every unknown key): `overview`, `design-code` (a path each) and
the tables `check`, `preset`, `column`, `sheet-template`,
`class-scheme` (name → path): the plugin's own help pages, inside its
folder, `.md`/`.markdown`, rendered to HTML in the user's data folder;
unknown keys refused, a path outside the folder or to another kind of
file left out and said (since 2026-12-25; before, `.html`/`.htm` too)
(`ohl_plugins::HelpPages`, [Help pages](plugins.md#help-pages)).
The project's own default values (`defaults`) and calculation options
(`solver`) are in the line a plugin receives.
WebAssembly interface: `crates/ohl-plugins/wit/plugin.wit` and
`code.wit` (package `ohl:plugin@0.1.0`; a manifest `ohl-plugin.toml`
targets it with `sdk = "0.3"`). A WebAssembly plugin never gets
Rust structs or the project file: it exchanges **text in the file formats
above**.

| World (extension point) | Receives | Returns |
|---|---|---|
| `plugin` | — | `plugin-info` (name, version, description) |
| `io-plugin` (`io`) export | the **export model** JSON: `{"format": "ohl-export-model", "version": 1, "crs", "line": <line file, structure types placed>, "cases": [{"name", "summary", "wires": [{"section", "span", "circuit", "phase", "color", "system", "voltage_kv", "horizontal_tension_n", "max_tension_n", "sag_m", "points": [[x,y,z]…]}], "strings": [{"structure", "label", "by", "force_n", "swing_deg", "swing_across_deg", "swing_along_deg", "max_load_n", "max_swing_deg", "max_swing_across_deg", "max_swing_along_deg"}]}]}` (strings: each once, as solved, with its limits — not checked by OpenOHL; `null`: not given), plus options | file bytes |
| `io-plugin` import | file bytes, options (`into`: a line file to update) | a **line file** JSON, validated by the host like any line file |
| `terrain-plugin` (`terrain`) | file bytes | surfaces: `name`, `points` (x, y, z flat, m), `triangles` (indices) |
| `project-plugin` (`project`) | file bytes | `project { line: <line file JSON>, libraries: [{kind, name, text}], notes }`; `kind` as in the project's `library` objects |
| `code-plugin` (`design-code`) | a parameter file (TOML text) | `generated { weather-cases: <.ohlwc text>, load-cases: <.ohllc text>, notes, clearance-presets: [{ name, measure: vertical / radial, rules: <.ohlr text>, weather-cases: <.ohlwc text> }] }` (interface 0.2; the structures' own wind of a case travels in the `.ohllc` text as `[case.structure]`, interface unchanged) |
| `code-wind-plugin` (`design-code`; optional export `structure-wind`, looked for by the host: a 0.3 plugin without it unchanged) | the same parameter file | `option<string>`: a cross-section library's text with only a `[wind]` table (drag per shape, face drag and shielding by solidity; since 2026-11-15 also `inclination` per shape and `member_law`, section library version 2 — the interface unchanged, the text carries them), checked as the cross-section library reads it and written as `<plugin>-wind.ohlsec` into the cross-section library; none: no factors (the member wind takes the built-in SIA 261 coefficients and inclination factors, no shielding) |
| `code-rules-plugin` / `code-check-rules-plugin` (`design-code`; optional export `rule-presets`, looked for by the host on its own: a 0.3 plugin without it unchanged) | the same parameter file, or an empty text when the user gave none | `result<list<rule-preset { name, description, rules: <.ohlr text>, weather-cases: <.ohlwc text or empty> }>, string>`: presets of any clearance rule set, checked as rule files (each named case among the preset's) |
| any world with the optional export `sheet-templates` (`sheet-templates`; world `sheet-template-plugin`; looked for by the host by name: a 0.3 plugin without it unchanged), or `[[sheet-template]] file = "…"` in the manifest (no code); `[[class-scheme]] file = "…"` (2026-10-27): LiDAR class schemes `.ohlc` offered in the LiDAR import and Class colours (`ohl_plugins::class_schemes`, files only); `[[plan-set]] file = "…"` (2026-10-24): plan sets, `.ohlset` (`format = "ohl-plan-set"`, version 1, `name`, `description`, `[[drawing]] kind` = `sheets` / `route` / `situation` / `phase`, optional `template` (a name), `page`, `scale`, `vertical_scale` (the sheets); `ohl_drawing::plan_set`) | nothing | `result<list<sheet-template { name, description, template: <.ohlsheet text>, images: [{ name, media-type, bytes }] }>, string>`, each read as a template file (one that does not read is shown with its error) |
| any world with the optional export `wire-colours` (`wire-colours`; world `wire-colour-plugin`; looked for by the host by name: a 0.3 plugin without it unchanged; 2026-10-27) | `list<wire-group { circuit, phase, system: option<string>, system-name, owner, number, voltage-kv: option<f64>, frequency-hz: option<f64>, dc, fields: list<(column, value)> (the plugin's own columns on the system and the sections), sections: u32 }>`: one per circuit, phase and system of the line | `result<list<option<string>>, string>`: a `#rrggbb` colour or none per group, in order (another length or another form refused); written as `Section::color` only when the user applies them (Project › Sections › Wire colours from a plugin…, one command) |
| any world with the optional export `system-styles` (`system-styles`; world `system-style-plugin`; looked for by the host by name: a 0.3 plugin without it unchanged; 2026-10-27) | `list<system-info { id, name, owner, number, voltage-kv, frequency-hz: option<f64>, dc, phases: list<string>, fields, sections: u32 }>`: the line's systems | `result<list<system-style { color: option<string>, phases: list<phase-style { code: option<string>, angle-deg: option<f64> }> }>, string>`: written as `System::color`, `SystemPhase::code` and (only when ticked) `SystemPhase::angle_deg` when the user applies them (one command with the wire colours) |
| a check plugin with the optional export `check-weather` (`code.wit`, world `check-weather-export`; looked for by the host by name: a 0.3 plugin without it unchanged; 2026-10-27) | a check's id | `option<weather-hint { temperature-c, wind-pa, ice: bool }>`: the weather case the check's window ticks when it opens with none chosen (the project's case matching it; nothing written) |
| a plugin with the optional export `member-capacity` (`code.wit`, worlds `member-capacity-plugin` / `member-capacity-export`; looked for by name, additive to 0.3; 2026-10-27) | `methods()`; `member-capacities(method, strength, list<member-input>)`: per member id, kind, shape and dimensions, area, iy, iz, iv, wy, wz, E, fy, fu, length, k, lk, its design data as TOML (`capacity::design_toml`), axial force, end moments, the crossing partner's axial force (`capacity::capacity_inputs`) | `list<member-result { compression, compression-governs, tension, tension-governs, notes }>`: used by `check::member_usage_with` in place of the model's method (`WasmHost::member_capacities`); `ohl structures fe --capacity-plugin` |
| any world with the optional export `field-presets` (`plugin.wit`, worlds `field-preset-plugin` / `field-presets-export`; looked for by name, additive to 0.3; 2026-10-31); the manifest's `[field-input]` table (`roles`, `ground-roles`, `ground-cell`, `survey-codes`, `reach`, `max-points`; unknown keys refused; `ohl_plugins::FieldInputTable`) says what the host gathers (`ohl_io::field_input::gather`) | `parameters-template()`; `field-presets(field-input { parameters: TOML, model: <export model JSON, the case run>, points: list<input-point { x, y, z, class (0: survey), code, line }>, ground: x, y, z flat (lowest per cell) })`; `report-cut(parameters, plan: <ohl-field-plan JSON or "">, preset, cut: <ohl-field-cut JSON>)` → `cut-report { files, summary }` once per cut, then `report(parameters, plan, preset, results: <ohl-field-results-set JSON without the cuts' grids>, cuts: <the summaries>)` (2026-11-02) | `result<list<field-preset { name, description, cuts: list<cut { label, alignment, station, width, above, step }> (2026-10-31: on the alignment), points: list<place { name, x, y, z?, height? }>, levels-ut, levels-kv-m, outlines: list<outline { id, ring: x, y flat, ground, top }>, notes }>, string>`, every value checked by the host (`field_presets::check_presets`: the alignment in the line, the station within it, sizes above 0, cut points capped, names unique) before the cuts (`CutSpec.label` from the cut's label) and points are added to the run; `report` → `list<out-file { name, media-type, bytes }>`, names without a folder (`check_files`); `ohl electrical magnetic|electric|fields --preset-plugin` |
| `check-plugin` / `code-check-plugin` (`check`) | `checks()`: nothing; `value-tables` / `edit-value`: a values file's text (e.g. `.ohlpd`); `evaluate`: the values, the user's choices, a `conductor-pair` (same system / span, kV, plugin column values, altitude, diameters, masses, spacer sags) and per station 6 numbers (distance, system angle, both local sags, both string lengths) | the check list (id, title, menu; the app's Checks menu is built from it); tables; the edited file; per station the required distance and the check's own values, the rule applied |
| a plugin with the optional export `layout-practice` (`code.wit`, worlds `layout-practice-export` / `structure-code-practice-plugin`; looked for by name, additive to 0.3; 2026-11-25, O44 L24) | `layout-practice(method, parameters)`: the structure's member-check method and its parameter file's text ("" none) | `result<option<string>, string>`: a **detailing practice** for the joint layout as TOML text: the table of a structure file's `[layout_practice]` (above), the structure's own laid over it value by value; none: the default practice. The host refuses an empty text and one over 64 KiB (`ohl_plugins::LAYOUT_PRACTICE_EXPORT`, `LAYOUT_PRACTICE_MAX`, `WasmHost::layout_practice`; `ohl_member_check::joints::layout_practice`, asked once per plugin, method and parameter file in a session); the structure application reads and checks every value (`ohl_structure_link::practice`) and refuses a practice out of range with why, the default then used, said |
| a plugin with the optional export `member-limits` (`code.wit`, world `member-limits-export` binding it with `member-check-full`, `member-check-bracing` and `member-check-default-bolts`, each looked up alone; exported by `structure-code-plugin`; looked for by name, additive to 0.3; 2026-11-27, O49) | `member-limits(method, full-input, list<member-bracing>)`: the members as `member-check-full` sends them, without load cases (`cases` and each member's `forces` empty), and what braces each | `result<list<member-limit>, string>`: per limit `member` (an id sent), `name`, `value`, `maximum?`, `minimum?` (at least one), `compression` (holds only for a member compressed in a case), `clause`; an empty list: no limit. The host refuses a limit for a member not sent, without a name, a value or bound that is not a number, or neither bound (`ohl_plugins::member_limits::MemberLimit`, `MEMBER_LIMITS_EXPORT`, `WasmHost::member_limits`); `ohl_member_check::limits::limits(model)` → `Limits::Given { limits: Vec<Limit>, code }` or `Limits::Unknown(why)` (the simple check, a plugin without the export). Used only by OHL-Structure's member sizer (`ohl_structure_link::sizing`); the bundled `asce10` (3.3, 3.4, 3.7.1) and `sia263` (4.5.1.7) give them; no file format changed |
| a plugin with the optional export `member-check-whole-lengths` (`code.wit`, world `member-check-whole-lengths-export`; in a whole structure code: `structure-code-pole-whole-plugin`, `structure-code-loads-whole-plugin`; looked for by name, additive to 0.3; 2026-12-25) | `check-members-whole-lengths(method, full-input, list<member-bracing>, list<default-bolt>, list<string>)` and `member-limits-whole-lengths(method, full-input, list<member-bracing>, list<string>)`: as `member-check-default-bolts` and `member-limits`, with the ids of the members whose `lk` is the length of the member they were cut from, not one given | as those two (`MEMBER_CHECK_WHOLE_LENGTHS_EXPORT`, `WasmHost::check_members_whole_lengths`, `member_limits_whole_lengths`; asked only when there is such a member; `ohl_member_check::full::whole_lengths`). A plugin without it is called as before and the result says NOT ON THE SAFE SIDE where the bracing may give a longer length (`ohl_member_check::cut`) |
| a plugin with the optional export `pole-check` (`code.wit`, world `pole-check-export`; `structure-code-pole-plugin` = `structure-code-practice-plugin` with it; looked for by name, additive to 0.3; 2026-12-22, O4 stage 3) | `pole-methods()`; `check-pole(method, pole-input)`: `pole` (`id`, `height`, `mid-diameter`, `sides?`, `bend-radius?`, `yield-strength?`, `strength-class?`, `moisture-class?`, `sections`: `height`, `diameter`, `wall?`), `cases` (`name`, `strength`, `forces` per section: `axial` compression positive, `moment` amplified, `shear`, `torsion`), `parameters` (the text of `Plugins/<plugin>.toml`); SI units | `list<pole-method>`: `name`, `title`, `steel`, `wood`, `strength-classes` (`name`, `description`, `elasticity?` in Pa), `moisture-classes`; `result<list<pole-result>, string>`, one per case in order: `section` (index), `usage`, `capacity` (N·m, before the strength factor), `check`, `basis`, `not-safe?`. Refused by the host: another number of results, a section not sent, a usage or capacity not a number or negative, no `check` (`ohl_plugins::pole_check`, `WasmHost::{pole_methods, check_pole}`). In the core: `ohl_structures_fe::pole::{PoleLoading, PoleDemand, pole_demand, pole_checks, check_pole_cases}` with the trait `ShaftCode` (`ShaftInput` → `ShaftAnswer`); `ohl_member_check::pole::{find, PoleShaftCode, wood_classes, steel_codes}`; `ohl_loads::pole::{PoleCase, CaseDemand, check_demands}`. No file format changed |
| a plugin with the optional export `foundation-check` (`foundation-check.wit`, worlds `foundation-check-export`, `foundation-code-plugin`; looked for by name, additive to 0.3; 2026-12-22, the foundations application) | `foundation-methods()`; `basis(method, subject)`; `judge(method, subject, basis, list<situation-result>)`. `subject`: `structure`, `feet`, `site` (the ground as given, each value with `origin` and `source`), `shape` (`kind` `embedded`/`block`/`footing`, `values`, `words` by the names of its file), `cases` (`name`, `solve`, `clause`, `own-factor?` (2026-12-23), `complete`, `feet`, `of-weight`), `failed`, `measures`, `parameters` (the text of `Plugins/<plugin>.toml` beside the foundation); SI units. The steel inside by the names of its file and the word `inside_methods` in `shape` (2026-12-23, [names](plugins.md#foundation-check-inside-the-concrete)); the word `slope_method` where the slope as a whole was asked for (2026-12-25, [the same](plugins.md#foundation-check-the-slope-as-a-whole)). `situation-result`: per foot and for the whole structure the calculator's methods with their cases | `list<foundation-method>`: `name`, `title`, `shapes`; `result<basis-given, string>`: `situations` (`name`, `purpose`, `cases`: `load-case`, `factor`, `weight-factor`, `source`; `ground`: `quantity`, `divide-by`, `layers`, `source`; `rotation-limit?`, `resistance-divide-by` (only shown), `methods`), `needed`, `not-safe`; `result<list<verdict>, string>`: `clause`, `title`, `place`, `situation?`, `load-case?`, `usage?`, `fulfilled?`, `demand?`, `limit?`, `unit`, `words`, `not-safe?`. Read by `ohl_plugins::foundation_check` (`WasmHost::{foundation_methods, foundation_basis, foundation_verdicts}`), used by `ohl_foundation_link::check` |
| a plugin with the optional export `structure-load-values` (`code.wit`, world `structure-load-values-export`; `structure-code-loads-plugin` = `structure-code-pole-plugin` with it; looked for by name, additive to 0.3; 2026-12-22, O4 stage 2) | nothing: `wind()`, `snow()` are data, asked once per process | `option<wind-values>`: `standard`, `coefficients` (`shape`, `back-legs-up-to?`, `coefficient`, `reference`: `larger-extent`/`diameter`/`across-corners`, `source`), `plate`, `sharp-edged` and `round` (`angles` in degrees, `rows`, `table`, `page`, `profiles`, `name`), `round-shaft`, `polygonal-shaft` (`coefficient`, `source`); `option<snow-values>`: `standard`, `ground` (`base` N/m², `altitude` m, `least` N/m², `source`), `shape`, `exposure`, `thermal` (`value`, `clause`, `condition`). Read by `ohl_plugins::load_values` (`WasmHost::structure_load_values`, `LoadValues`) and `ohl_member_check::load_values::{wind, snow}` (the bundled `sia263` only) into `ohl_structures_fe::wind_law::WindValues` and `ohl_line::local::SnowValues` (`ohl_loads::snow_values`). No file format changed |
| a plugin with the optional export `joint-check-bends-eccentric` (`code.wit`, world `joint-check-groups-prying-export` binding it with the other joint exports, each looked up on its own; exported by `structure-code-plugin`; additive to 0.3; 2026-11-29, O44 L34, decision 21) | `check-bends-eccentric(method, bend-input, list<bend-eccentric { id, moments: list<f64> }>)`: the bends as `check-bends` takes them, per bend and load case the part of `bend-load.moment` that is the eccentricity of the single angles bolted by one leg whose own check takes an eccentric connection, N m | `list<group-result>` as `check-bends`; without the export the host calls `check-bends` with the whole moment on the bend and the row says so (`ohl_plugins::JOINT_CHECK_BENDS_ECCENTRIC_EXPORT`, `WasmHost::check_bends_eccentric`, `ohl_member_check::joints::check_bends_eccentric`; `ohl_structure_link::bends::bend_eccentric`) |
| a plugin with the optional export `joint-check-groups-packing` (`code.wit`, world `joint-check-groups-prying-export` binding it with the other joint-group exports, each looked up on its own; additive to 0.3; 2026-11-27, O49 stage 1c) | `check-joint-groups-packing(method, group-input, list<group-prying>, list<group-packing { id, packings: list<option<f64>> }>)`: the groups as `check-joint-groups-prying` takes them, per group each bolt's packings in its grip, m (0 none; none or an empty list: not known) | `list<group-result>` as `check-joint-groups`; without the export the host calls `check-joint-groups-prying` and says on each group with a packing that it was not sent (`ohl_plugins::JOINT_CHECK_GROUPS_PACKING_EXPORT`, `WasmHost::check_joint_groups_packing`, `ohl_member_check::joints::check_joint_groups_packing`) |

So a plugin that writes a line follows the line file rules on this page:
global coordinates, ids unique per kind, sections and jumpers ending at
wire points with sets, `cable` / `insulator` / `type` naming library ids
that exist (or are returned with it, for a project plugin).

**Python** (`ohl` module in the application, [Python
console](../user-guide/desktop-app.md#python-console)): `ohl.line()`
gives the working line as a line-file dict; `ohl.results(case)` the
solved spans; `ohl.apply(command)` / `ohl.batch(commands)` change the
project with the session commands above (validated, logged, undoable).
The standalone `ohl` package (PyPI `openohl`) (`crates/ohl-py`) offers unit conversion
(`convert`, `quantity_kinds`); scripts outside the application read and
write the files above.
