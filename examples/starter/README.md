# Starter template — example libraries for learning

**Every value here is invented or a typical textbook value: nothing in this
folder is a design code, manufacturer data or a real line. Do not use it for
design.**

OHL-Design offers this folder as **File › New project… › Starter template
(for learning)** (also on the start page: **New project from the starter
template…**). The new project gets the library files below and nothing
else: **no route, alignment, structure or wire** — you add those. The
tutorial [Start from scratch — your first
line](../../docs/tutorial/index.md) (Help › Start from scratch) builds
them step by step from these files.

The project's coordinate system is `local` (plane coordinates in metres,
no geographic reference); units are SI.

| Folder / file | Kept as | What it is |
|---|---|---|
| `cables/acsr-examples.ohlw` | the project's wire library | ACSR conductors with typical published values (a copy of `libraries/cables`) |
| `structures/starter-suspension.ohls` | structure type (level 1) | built from the structure template `delta-1c`, suspension, its default (invented) dimensions |
| `structures/starter-tension.ohls` | structure type (level 1) | the same template, a tension structure |
| `insulators/*.ohli` | insulator library | example assemblies (a suspension string, two suspension strings to one clamp, a tension string), typical values (a copy of `libraries/insulators`) |
| `weather/starter-weather-cases.ohlwc` | weather cases | everyday, maximum temperature, glaze ice, high wind, minimum temperature — invented |
| `loadcases/starter-load-cases.ohllc` | load cases | three load cases with invented factors |
| `rules/starter-clearance-rules.ohlr` | clearance rules | ground and phase-to-phase distances — invented |
| `structure-templates/*.ohlpt` | copied beside the project, into `Structure templates/` | `delta-1c` and `barrel-2c` (as shipped in `libraries/structure-templates`) |
| `starter-survey.csv` | copied beside the project | survey points of invented ground (x about −100 to 1100 m, local coordinates; the ground of `examples/synthetic-line`), to import with Terrain › Terrain surfaces (TIN) |
| `starter-lidar.laz` | copied beside the project | 25 902 invented LiDAR points (LAZ, 129 kB) on that ground, within 64 m of the line the tutorial builds: ground (class 2), a wood and single trees (class 5), shrubs (class 3), to import with File › Import › LiDAR points |

The two structure types are what the structure builder makes from
`structure-templates/delta-1c.ohlpt` with its defaults; a test
(`starter_structure_types_are_built_from_its_templates` in
`crates/ohl-app/src/starter.rs`) keeps them so, and
`OHL_WRITE_STARTER=1 cargo test -p ohl-app starter_` writes them again
after a template changes. The same command writes the LiDAR points again
after the survey or `crates/ohl-synth/src/starter.rs`, which makes them,
changes (`starter_lidar_points_are_made_on_its_survey` compares them).
