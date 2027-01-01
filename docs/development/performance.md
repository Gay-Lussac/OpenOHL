# Performance and time budgets

## Benchmarks

Performance-sensitive code has [criterion](https://github.com/bheisler/criterion.rs) benchmarks in `crates/<crate>/benches/`:

```bash
cargo bench --workspace --bench '*'
```

The CI workflow is started by hand (GitHub Actions › CI › Run workflow); with **full** ticked it also runs the benchmarks: it benchmarks the parent commit on the same machine first and fails if a benchmark becomes more than 1.5× slower. Shared CI machines are noisy, so the threshold is deliberately loose; local runs give precise numbers.

Example: `units/total_load_typed_10k` vs `units/total_load_raw_10k` check that typed quantities cost nothing compared with plain `f64`.

`drawn/bodies_load_example` and `drawn/place_lattice_tower_100x` (`ohl-structures-fe`) time the structure bodies drawn at levels 2 and 3: made once per type and extension, then only moved to each placed structure (a lattice tower of 178 members with their solids, placed 100 times). The app test `member_tests::many_lattice_towers_stay_fast` builds the structures layer of 400 such lattice towers under a lenient 5 s, debug builds included.

### Member and pole solids

Solids of members with a library profile and of poles at levels 2 and 3 are drawn in the chunks within the **solids distance** (`lod::LodSettings::solids`, its own value in the Level of detail page, default `lod::DEFAULT_SOLIDS_DISTANCE` = **400 m**), apart from the structures' level 0 (2 km), which keeps drawing the members as lines. The benchmark `member_tests::solids_distance_benchmark` measures it on 400 type-02 lattice towers 400 m apart with every member a library angle (178 solids of 20 triangles, 3 560 triangles a lattice tower, 1.4 million in all), with the frame benchmark's harness:

```bash
OHL_REQUIRE_GPU_TESTS=1 cargo test --release -p ohl-app solids_distance_benchmark -- --ignored --nocapture
```

Apple M-series, release, 1600 × 1000 window, median frame (other builds running on the machine, so the slowest frames are noise):

| Solids distance | Down the line from 80 m behind a structure | from 600 m behind | 80 m from a structure, oblique | 600 m, oblique | whole line |
|---|---|---|---|---|---|
| 0 | 0.43 ms, 0 triangles | 0.28 ms, 0 | 0.45 ms, 0 | 0.24 ms, 0 | 0.28 ms, 0 |
| 200 m | 0.25 ms, 3 560 | 0.32 ms, 3 560 | 0.24 ms, 3 560 | 0.24 ms, 0 | 0.28 ms, 0 |
| 400 m | 0.29 ms, 3 560 | 0.44 ms, 3 560 | 0.26 ms, 3 560 | 0.24 ms, 0 | 0.40 ms, 0 |
| 800 m | 0.28 ms, 7 120 | 0.36 ms, 7 120 | 0.29 ms, 3 560 | 0.25 ms, 3 560 | 0.24 ms, 0 |
| 1 200 m | 0.27 ms, 10 680 | 0.28 ms, 10 680 | 0.24 ms, 3 560 | 0.26 ms, 7 120 | 0.24 ms, 0 |
| 2 000 m | 0.49 ms, 17 800 | 0.38 ms, 17 800 | 0.24 ms, 3 560 | 0.24 ms, 7 120 | 0.32 ms, 0 |

Every view settled in 4 frames. The frame time does not depend on the distance here: a few lattice towers' solids are well within the 16 ms of a 60 Hz frame (the lines and the rest of the view cost the same at every distance). So the default is set by **what can be seen**, not by the frame time: at 1000 px for a 45° field of view a metre at distance *d* covers about 1200 / *d* px, so a single 60–100 mm angle is under a pixel beyond some 70–120 m (a lattice tower's many members together still read as a lit mass a few hundred metres off) and a pole of 300–700 mm is 1–2 px at 400 m. Beyond that the solids only add triangles, GPU memory and chunk builds (their number grows with the distance: 5 lattice towers at 2 km down a line of 400 m spans, many more on a line with short spans or several circuits side by side) for nothing seen, the lines drawn over them giving the shape. 400 m keeps the structure in front and its neighbour at usual spans (300–400 m) solid, where the profile and the pole's taper can be seen; the user raises it in the Level of detail page for close-up work along a line, or sets 0 for none. Display only: no computed number depends on it.

### Foundations under the structures

The foundations drawn with their structures within the solids distance (`foundations_under`, on by default), and
the bill of them (`foundation_bill`); the drawing is made with the structures' chunks, off the window's thread:

```bash
OHL_REQUIRE_GPU_TESTS=1 cargo test --release -p ohl-app foundations_benchmark -- --ignored --nocapture
```

M1 Max, release, 1600 × 1000 window, 2026-12-24, 5000 invented lattice towers on tied pads, median frame (slowest) of 60,
flown along of 600, the second of two rounds:

| Towers apart | View | Without | With |
|---|---|---|---|
| 400 m | 80 m from a structure | 0.34 ms (0.48), 3 560 triangles | 0.35 ms (0.46), 3 704 |
| 400 m | flown along, 10 m a frame | 0.64 ms (1.29) | 0.64 ms (1.29) |
| 50 m | 80 m from a structure | 0.38 ms (0.44), 17 800 triangles | 0.39 ms (0.44), 18 520 |
| 50 m | flown along, 10 m a frame | 0.67 ms (1.99) | 0.68 ms (2.03) |

A click or the mouse resting (`foundation_hit`, only when nothing else is near the mouse) looks at the foundations of
the chunks close enough to draw them: 2.94 ms a pick without and 2.95 ms with them 400 m apart, 2.93 ms both ways 50 m
apart, 400 picks spread over the picture. A frame with the mouse resting measured the same as before.

The whole line and a structure from 600 m draw none. The bill of the 5000 takes 6 ms: all alike, so counted once;
each other structure type or foundation, and each other slope under separate footings, is counted of its own.

### DXF drawings

A drawing is indexed once into the 256 m chunks (lines cut where they cross tiles) and each chunk built at its level on the GPU when the view needs it, like the other chunked layers (`chunks::ChunkIndex`, `ohl_render::lod::ChunkSet`); its texts are written in the plan only. The benchmark `bench::drawing_benchmark` adds an invented drawing (`bench::large_drawing`) to the synthetic example — 28 km along the line, parcels of 40 m with a number each, 300 buildings, 600 boundary marks (circles of 73 points) and 300 points a km², contour lines 30 m apart with a vertex every 2 m — as a 1.2 km corridor (51 000 lines, 2.2 million vertices, 31 000 texts) and as a 9 km wide sheet (385 000 lines, 16.8 million vertices, 233 000 texts), and flies 10 km along it (the frame timed until the GPU has drawn it):

```bash
OHL_REQUIRE_GPU_TESTS=1 cargo test --release -p ohl-app drawing_benchmark -- --ignored --nocapture
```

Apple M-series, release, 1600 × 1000 window, 9 km sheet (median frame; segments drawn; what the chunks hold on the GPU after the flight):

| Drawings row | 600 m from a structure | 80 m from a structure | flying 50 m a frame, 400 m behind | flying 100 m a frame, 2.5 km behind |
|---|---|---|---|---|
| former default (level 1 from 1 km at 0.5 m, level 2 from 4 km at 2 m) | 0.72 ms, 214 000 | 0.68 ms, 194 000 | 4.08 ms, 337 000, 61 MB | 4.71 ms, 268 000, 48 MB |
| default (300 m at 0.2 m, 2 km at 1.5 m) | 0.66 ms, 143 000 | 0.64 ms, 138 000 | 3.73 ms, 274 000, 40 MB | 4.30 ms, 260 000, 23 MB |

Indexing the sheet takes 0.4 s (0.05 s the corridor), building every chunk at level 0 0.15 s (0.04 ms a chunk), at level 1 0.3 s; the chunk plan 0.15 ms a frame. The CPU's share of a frame stays under 2 ms; the rest is the GPU drawing the segments, about 15 ns each, so the frame time follows the segments drawn. The new defaults err by about a pixel where each level begins (1200 / *d* px a metre: 0.2 m is 0.8 px at 300 m, 1.5 m 0.9 px at 2 km) and draw a fifth to a third fewer segments; a boundary mark of 73 points becomes 5 beyond 300 m. An edit of the line no longer indexes the drawings again (it did, with every built chunk dropped: 0.4 s for the sheet, then the chunks built again), nor does showing or hiding the whole layer.

### Sections in the blocks over sheaves

Rolling over frictionless sheaves (the default since 2026-10-25; [Sag-tension](../theory/sagtension.md#sagging-outputs)) costs more than one horizontal tension: the equal-H sharing first (its tension the start), then one unknown searched with every span's tension found from the sheave before it — about 10–20 outer steps, each a few element solves per span (the span's last length the start of a secant on its length, else the bracketed search). Measured on the synthetic example (`ohl line`, one weather case, debug build): 0.42 s over sheaves against 0.26 s with equal H; the secant start cut it from 0.76 s with the same results. Exit clauses: the solver's budget on the first span's tension, 200 steps per span, 20 settling passes of the strings. A riser (a jumper given by its tension) is one wire solve per weather case of 8–64 bars (0.1 s in a debug test for a 30 m riser), its cut length 5–15 of them once.

## LiDAR clearance checks (2026-10-27)

A vertical run on a real project (two combined lines, about
170 structures and 350 sections, 71 million LiDAR points, a design
code's preset with every clearance check, 31 wind positions) did not
finish in 900 s; the radial one (53 wind positions) neither in the
desktop application. Measured on a read-only copy of that project with
`ohl zones` (10 cores):

- **Cause (vertical).** The preset's *screen* rules require 1000 m
  vertically (`SCREEN_DISTANCE`: every point within their band in plan
  is reported, at any height). That 1000 m became the reach of the wire
  index: each wire segment was listed in every 10 m cell within 1000 m
  — some 40 000 cells per segment, on one core, outside the time limit's
  checks. The run was stopped after 13 minutes in that loop at 5.4 GB,
  its 400 s limit ignored. Now each wire is listed only as far in plan
  as a point can count for its check (`checks::plan_reach`: the band of
  a vertical check, a screen's by voltage; the radial reach and the
  outer radius of a radial one; the same for the swing arcs); a screen
  in the radial window no longer carries its 1000 m.
- **Then: reading.** The test whether a decoded point lies in the
  corridor around the wires (every wire in every wind position) ran on
  the visiting thread alone: 204 s for 20.6 million points. It now runs
  on the decoding cores: 36 s.
- **Then: indexing** a preset's 49 rules × 17 000 wires one after
  another: 27 s; now on every core: 1–8 s.
- Every rule and wind position is checked against each block of 65 536
  points in one pass (one set of threads per block, not one per rule).

Real project, the same results (CSV identical): vertical, did not finish
(stopped after 13 min) → **53 s** (2.8 s solving, 1.3 s indexing, 36 s
reading, 2.9 s checking); radial, 4 min 01 s → **1 min 50 s – 2 min 30 s**
(reading 50–100 s, varying with the machine's load).

Synthetic (`zone_speed`, `SPANS=600 POINTS=3000000 STEP=50`, bench-fast,
10 cores; 180 sections, 27 wind positions), before → after:

| Check | Before | After |
|---|---|---|
| vertical, screen rule (`SCREEN=1`) | not finished after 16 min (stopped) | 2.5 s |
| vertical, all rules with a screen (`SCREEN=1`) | not finished | 3.6 s |
| vertical, vegetation (no screen) | 3.5–5.5 s | 1.5–2.1 s |
| vertical, all rules (no screen) | 4.9 s | 2.3 s |
| radial, vegetation (no screen) | 5.6 s | 5.2–6.6 s |
| radial, ground on the swing arc | 38 s | 34–43 s |

Without a screen the checks were already bounded: the change is within
the noise of a loaded machine, apart from the one pass. The ground on
the swing arc (radial, 3 solves) is the slowest synthetic part left; the
reading of the corridor (a test per point against every wire position
near it) is the slowest part of a real run. The tests
`narrow_cells_give_the_results_of_before` and
`a_case_check_with_narrow_cells_gives_the_results_of_before` compare the
results with the cells of before, bit for bit.

**Time limit.** 900 s and 20 s per million LiDAR points of the rules'
classes in the cloud (`zone::time_limit`): about ten times the ~2 s per
million measured on the real project. Shown before Run and in the error
when reached.

## Radial clearances: every step counted, Stop, the corridor test (2026-11-04)

A radial run on a real line (1.1 GB project, 511 sections, a
design code's 36 radial rules, the swing arc in 3 weather cases, 7
wind positions, search distance 30 m) said "about 0 s left" after some
800 s and went on; Stop did nothing. Measured on a copy with the
project's own rule files (`bench::clearance_zones_benchmark`, below;
bench-fast, 10 cores, other builds running on the machine):

- **The progress counted the points read only.** Once they were read
  (100 %), the ground check of the swing arcs — 1342 arcs, 3.0 million
  lines of their boundaries at the 2 cm tolerance — ran for minutes
  uncounted. Now every step is counted with its own bar and time left
  (`ohl_clearance::zone_progress`): solving the positions, making the
  arcs, indexing the wires, reading and checking the points (from the
  point reader's counts, reset for each read), checking the ground (each
  wire position and each line of each arc). No time left is said before
  2 % of a step nor once its counter is full.
- **Stop.** The points were checked in blocks of 65 536 without looking
  at the token, and the ground wires and arcs not at all: Stop waited for
  the end. Now the check looks every 2048 points on each core, before
  each wire and each arc line, each span while making the arcs and each
  rule while indexing; the window frees itself at once (the previous
  results kept) while the thread winds down. Test:
  `a_zone_check_stopped_among_the_points_returns_at_once` (40 million
  points offered, stopped after 0.1 s of checking: returns within 5 s).
- **Reading: the corridor test.** Each point read is tested against the
  corridor around every wire position and every swing arc (the arcs
  give a polyline every metre of their swing: many polylines). The
  vertical window has no swing arc, so its corridor was cheap; with the
  arcs the test took most of the radial run (262 s of 514). A chunk's
  part of the corridor now has a fine grid (cells of a quarter of the
  width): a cell wholly inside (its four corners within the width of one
  segment, less 1 µm: the distance to a segment is convex), wholly
  outside (no segment within reach, by a lower bound from its centre) or
  the segments that may reach it, nearest first; the parts are made on
  every core. The same points are read (`a_local_corridor_answers_as_the_whole`
  compares with the test against every segment, at the edge too).
- **What the vertical had that the radial lacked:** nothing in the
  checking itself — both run the same one pass over the points (every
  rule, wind position and arc against each block on every core, since
  2026-10-27). The radial differs by its swing arcs: their polylines in
  the corridor (fixed above) and their ground check (below).

| Real line (findings identical, compared in full) | Before | After |
|---|---|---|
| radial, in all | 514 s | 225 s |
| radial, solving 7 positions | 35 s | 34 s |
| radial, reading the points (10.3 M near the wires) | 262 s | 9 s |
| radial, checking the points | 5 s | 3 s |
| radial, the ground with 1342 swing arcs | 205 s | 173 s (noise) |
| vertical, in all | 69 s | 45 s |
| vertical, solving 30 positions | 42 s | 41 s |
| vertical, reading the points (9.7 M) | 24 s | 1 s |

**Left as it is:** the ground check of the swing arcs (some 3 minutes
here) checks each arc's boundary as lines 2 × `ARC_TOLERANCE` = 4 cm
apart (the swing arc's precision), each as a wire against the ground
triangles. Two exact speed-ups were tried and dropped: a nearest
triangle found ring by ring (no gain: the nearest is about as far as the
search radius, so nearly the whole box is searched anyway) and
passing over samples by the distances of the neighbouring lines (the
distance to a surface changes by at most the distance moved; no gain:
the searches are cut at the rule's reach, below the clearances to beat,
so the bounds never sufficed). A coarser tolerance would be faster but
coarsens computed precision: the decision. The solving of the
wind positions waits for its slowest position (one whole-line solve of
some 25 s here).

The benchmark (a copy of a project of your own: it is opened for
editing; `OHL_BENCH_OUT` writes the findings in full to compare runs):

```bash
OHL_BENCH_FILE=copy.ohl OHL_BENCH_OUT=out/ OHL_BENCH_MEASURE=radial \
  cargo test --profile bench-fast -p ohl-app clearance_zones_benchmark -- --ignored --nocapture
```

## Frame benchmark (desktop application)

The desktop window is drawn headless (egui_kittest with wgpu, as the GPU tests) with the 3D view at four distances (the whole line, 3 km, 600 m and 80 m from the middle structure) and the plan view at four zooms (the whole line, 3 km, 400 m and 60 m wide). For each view it settles (every chunk built, every point cloud node read), checks that an idle frame asks for no other one, then draws 20 frames while turning or panning a little (as a drag does) and reports the median and slowest frame, the time to tessellate the frame's shapes, the shapes, what the 3D view drew, the time of a click (picking) and the time of each phase (`crate::perf` spans: frame hooks, menus, each tab, 3D layers rebuilt, chunk plan and build, point stream, render, labels; plan wires and labels; …):

```bash
OHL_REQUIRE_GPU_TESTS=1 cargo test --release -p ohl-app frame_benchmark -- --ignored --nocapture
# a project of your own (work on a copy: it is opened for editing), with
# your view preferences (a ViewPrefs JSON) and frames per view:
OHL_BENCH_FILE=copy.ohl OHL_BENCH_PREFS=prefs.json OHL_BENCH_FRAMES=40 cargo test --release …
```

Phases are timed only while the benchmark turns timing on (`perf::enable`); otherwise a span costs one atomic load. The tests `idle_frames_neither_repaint_nor_rebuild` (no repaint asked, no chunk built and no 3D image drawn while nothing changes; a camera move draws one image), `frames_stay_within_a_lenient_budget` (every view of the synthetic example under 250 ms, debug builds included) and `structure_names_show_from_afar` keep it so.

Synthetic example (`examples/synthetic-line`, Apple M-series, release, 1600 × 1000 window, median frame of the app's drawing / tessellation):

| View | Before | After |
|---|---|---|
| 3D whole line | 0.30 / 0.07 ms | 0.24 / 0.07 ms |
| 3D 3 km | 0.34 / 0.09 ms | 0.22 / 0.07 ms |
| 3D 600 m | 0.33 / 0.08 ms | 0.22 / 0.06 ms |
| 3D 80 m | 0.31 / 0.08 ms | 0.23 / 0.06 ms |
| plan whole line | 0.18 / 0.08 ms | 0.14 / 0.06 ms |
| plan 60 m | 0.17 / 0.06 ms | 0.14 / 0.06 ms |

The example is small; on a real project of a few hundred spans with a corridor survey (private data, not in the repository) the same views went from 5.7–6.4 ms (3D) and 55–77 ms (plan) per frame, plus 11–16 ms tessellating some 60 000 shapes, to 0.7–0.8 ms (3D) and 1.1–1.8 ms (plan) plus about 1 ms tessellating 5 000–10 000 shapes. What it found:

- **Plan**: every section's shapes copied every frame (`Model::shapes_shown`, now `shapes_shown_ref` borrowed), the wire styles hashed once per jumper, and every span drawn, also off the screen. Now only what is in view is drawn (`plan::Cull`), the points a far view crowds into one pixel once (`plan::thin_px`), sags and section labels made only for spans in view long enough on the screen (`annotations::notes_where`), the alignment views kept while the alignments and structures do not change (`plan::AlignmentViews`).
- **Profile** (shown under the 3D view in the default layout, so drawn with every frame): up to 200 000 survey points drawn one circle each and the whole route's ground lines with every point. Now one dot per pixel (`profile::PixelSet`), lines thinned to half a pixel, the corridor's and the wires' shapes and the heights seen kept while the view, the selection and the styles do not change.
- **Every frame**: a closed window copied the whole line (`alignment_windows`); the section labels' search was quadratic in the sections.
- **3D**: the image is drawn again only when the camera, the size or the scenes on the GPU change (`View3d::image_key`): frames for another panel (a mouse move over a table) cost the GPU nothing.

Picking (a click) stays exact: it uses the full model, not what the levels draw (some 6 ms on the real project, 0.05 ms on the example).

**2026-10-22, a real project with lattice towers and two DXF drawings** (private data; 76 structures of thousands of members each, 45 000 drawing entities; the same benchmark): the 3D view's frames took 7 ms plus 14 ms tessellating 175 000 shapes, a click 3.1 s. Found and changed:

- **Click (picking)**: the rigid links' candidates listed every placed structure's joints, each joint looked up by building the type's whole joint list again (quadratic in the joints: a lattice type has thousands). Now `rigid_links` places no joints for a structure without a linked point at an offset (the usual case), `placed_joints` lists the joints once, and `StructureType::joints` finds the linked ones by a set. 3.1 s → 25 ms.
- **Profile** (under the 3D view, drawn every frame): every structure of the route drawn with every member, off the screen too. Now only those within the stretch shown; under 80 px tall on the screen, a structure of more than 40 bars is drawn as its mast and an arm out to each point (its bars blur into one shape there; display only); the corridor's dots one mesh instead of a circle each.
- Result per frame, 3D view: 7 ms + 14 ms tessellating 175 000 shapes → 0.9–1.0 ms + 1.7 ms, 8 000 shapes; plan view: 7.5–9.1 ms + 15–17 ms → 1.4–3.1 ms + 1.9–4.2 ms.

### What is drawn at which distance

Display only: calculations, checks and picking always use the full model; nothing here changes a computed number (`ohl validate benchmarks` and the CLI's wire, span, load and usage outputs are identical before and after these changes). The distances of each layer's levels are the Level of detail table's (per user; defaults in `lod::LodRow::default_for`), what each level keeps is fixed (`scene::structures`, `scene::wires`, constants `lod::DASH_SCALE` and `lod::BODY_DOT_PX`):

| Layer | Level 0 (default to) | Level 1 (to) | Level 2 (to the render distance) |
|---|---|---|---|
| Terrain, other surfaces | every TIN triangle (1.5 km) | 8 m grid (5 km) | 32 m grid (30 km) |
| LiDAR | streamed by node under the point budget (5 million) and the error on the screen (1.5 px), to 3 km | | |
| Structures | members of levels 2 and 3 (else the stick drawing), arms, strings (2 km); members with a library profile and poles at levels 2 and 3 also as solids within the solids distance (400 m, its own setting) | shaft line, arms, strings (8 km) | shaft line (from 20 km in the overview's chunks; to 2 000 km) |
| Wires, other cases, project lines | subconductors and yokes, clamps and bodies to their shape, bare points' marks, jumpers' support clamps, line codes in 1.5 m units (1.5 km) | one line per bundle, 16 points per span, dashes × 4, bodies as 4 px dots, spreads, spacers, arrows (6 km) | 5 points per span, dashes × 16; overview from 20 km: one straight line per span, solid, in its colour (to 2 000 km) |
| Sections not solved | dashed red, 1.5 m units | dashes × 4 | dashes × 16 |
| Drawings (DXF) | every vertex (300 m) | simplified to 0.2 m (2 km) | 1.5 m (10 km) |
| 3D labels | sags, section labels, points', strings', wire points' labels within the label distance (1.5 km) | | structures' names at any distance, placed first |

Plan: what is in view, half-pixel thinning, structures' names at every zoom (overlapping ones left out, the first in line order and the selected one kept). Profile: one survey dot per pixel (all dots one mesh), half-pixel thinning, shapes kept while the view stands still; only the structures within the stretch shown, those under 80 px tall with more than 40 bars as their mast and arms.

### Repaints

An idle window asks for no frame. Only these ask for frames while they run: a camera key held (every frame), chunks or point cloud nodes still to build or read (every frame, 50 ms), a structure file open in the structure application (its file looked at twice a second), solving in the background, jobs and servers (their own intervals).

### Tables page

The rows of a table are kept while what they are built from is the same (`tables::TablePage::cached_rows`, 2026-10-27; before, built every frame): the table and weather case, the line's version (every edit counts it up), the library files' revision, the ground, each weather case's solution (`Solved::serial`, counted up whenever a case is made or solved again), the cases sections are drawn in, the model's files, the plugin columns and whether the project can be edited. Display only: the rows are the same either way (a test compares them with rows built anew after an edit, a solve and another case). The page's frames, headless without a renderer:

```bash
cargo test --release -p ohl-app --bin ohl-design tables_frame_benchmark -- --ignored --nocapture
```

Synthetic example (Apple M-series, release, median of 60 frames of the page alone, before → after): Structures 0.142 → 0.133 ms, Sections 0.129 → 0.118, Strings 0.302 → 0.287, Conductor paths 0.084 → 0.054, Circuits 0.062 → 0.049, Routes 0.051 → 0.039, Alignment points 0.110 → 0.098, Weather cases 0.134 → 0.125, Point and spread load types 0.217 → 0.193 ms (that table read the project's library files from the project file every frame). The example has a handful of rows per table, so what remains is egui drawing the cells; the rows' cost grows with the line (every structure's sections counted, the routes, the circuits found), and is now paid once per change.

### Check windows: result rows and choice lists (2026-11-10)

What a check window worked out again on every frame while it was shown,
and what it is keyed by now. Display only: the rows, their order, texts
and numbers are the same (tests compare kept rows with rows made for the
frame, in several views).

- **The result rows.** Each window built a fresh row per result row,
  every cell written to a text, on every frame. A window now keeps them
  (`check_ui::CachedRows`) and builds them when their key changes:

  | Window | The rows are built again when … changes |
  |---|---|
  | Wire tensions, String checks, Internal clearances, Lightning, Ice shedding, Galloping | the count of answers taken (`Job::generation`; a saved run shown counts), the number of result rows |
  | Phase distance, Unequal wind | the same, and whether a comparison with a saved report is shown (as since 2026-11-04) |
  | Vegetation, Safety volumes | the count of answers taken, the window's count of reports (a saved run shown), the number of spans or volumes |
  | Vertical and radial clearances | the count of reports taken, the number of findings, the point classes' numbers and names (a hash; the Target column says them) |
  | Clearances | the count of reports taken, the number of findings |
  | Structure loads | the count of answers taken, the load case shown, factored or unfactored, the structure filter |
  | Thermal rating | Ampacity, Temperature: the key their values are kept by already; Step change: that key, the print interval and the maximum temperature; Clearance limit: the count of runs arrived, the line's version, the method, the range and the ambient cases; At the current: the count of runs arrived and the cases' names |
  | Buildings (fields) | the count of answers taken, the preset shown |
  | Bill of materials | the count of answers taken, the number of lines |

  *Only violations*, the search, the sort and the grouping are not in the
  keys: they choose among the rows. A result taken away shows no table;
  the next answer has another count.
- **Filtering, sorting and grouping** (`ResultTable`): over all rows on
  every frame before, the search lower-casing every cell. For kept rows
  the answer (the rows shown in order, the group headings, the count of
  violations) is kept per table in the session's memory and made again
  when the rows (every build has a stamp of its own), *Only violations*,
  the search, the sort column and direction, or the grouping change.
- **Safety volumes**: each mesh's volume, a sum over all its triangles,
  was worked out for the table on every frame; now once with the rows.
- **The rule editors' lists** (Wire tensions, String checks, Internal
  clearances, Ice shedding, Lightning): the weather cases' names, the
  wire types (sorted, each once), the systems, circuits and voltages, and
  for Lightning what is on the route worked on, were made from the line on
  every frame. `check_ui::LineChoices` makes them once per version of the
  line (`Model::line_version`), route worked on and case names (the names
  themselves are compared). The weather case groups are shared instead
  of copied, and read when the libraries change (below; until then their
  file's modification time was asked for on every frame the Setup tab was
  shown).

Measured (a timing of the table's work alone, without egui drawing the
cells; Apple M-series, release, median of 40):

```bash
cargo test --release -p ohl-app rows_kept_timing -- --ignored --nocapture
```

5000 rows of seven cells, written as Wire tensions writes them. Before,
every frame: the rows built, then filtered, sorted and grouped. Now: the
first frame after a run or a change of view the same work, the frames
after it a comparison of the keys.

| View | Before, every frame | Now, first frame | Now, the frames after |
|---|---|---|---|
| Only violations (the default) | 3.13 ms | 3.19 ms | 0.0003 ms |
| Every row, sorted by tension, grouped by rule | 3.38 ms | 3.41 ms | 0.0003 ms |

Not measured: the whole frame of a window (drawing the rows in view is
unchanged), the safety volumes' mesh volumes, the rule editors' lists.

### What else was recomputed every frame (2026-11-10)

Found by a review of the frame's work and removed the same day. Only
*when* something is worked out changed: the values, texts and drawings
are the same (each item has a test that compares with the computation as
it was, or counts how often it is made). Every kept value names all it is
made from in its key; `Model::line_version` counts every change of the
line (the line is never changed in place), `Solved::serial` every solve of
a weather case, `Model::revisions.libraries` every reading of the library
files. Most of them are kept by the model (`model::ModelKept`, each a
`kept::Kept`: the last value and its key), so a model opened anew starts
with nothing kept. Not measured: the list below is what was done on every
frame and what it is keyed by now.

| What | Every frame before | Now made when … changes |
|---|---|---|
| Weather case groups (the checks' Setup tabs, `case_groups::groups_shared`) | a `stat` of the weather case file | the file used (its path) or the libraries' revision; at once when the model reads its libraries (also when they then do not load) and when the Weather case groups window is opened. A file changed outside the program shows at the next of these (the decision) |
| Phase distance, *Values used* | the values file read from disk (a file chosen), or every library file's text copied to find the project's copy, then two more copies of the text | a file chosen: the file, its modification time or its length (`phase_distance::KeptFile`; one `stat` per frame is left). The project's copy is still asked of the project every frame, now without copying the other files (the next row); the copies of the text are gone. A run reads the values itself, as before |
| A library page's *unsaved* (`LibraryPage::dirty`: every Library tab's title, hidden ones too, its buttons; the load case form's text; a wire's graph) | the whole document written out as text and compared, up to five times a frame per page | the document: its text and the answer are kept (`library::edited::Edited`) until the page replaces or changes it — the page can reach the document only through `open`, `replace`, `edit` and `edit_if` (an editor shown every frame, which answers whether it changed anything: what the page already checked the file on) |
| `Session::library_files(kind)` | kind, name and text copied for every library object, then all but one kind thrown away (asked for each of the 15 kinds in turn) | nothing kept: only the library objects are gone through, the kind compared first |
| Profile: section labels and sags | a note for every span of the line (its points copied), all of them looked through for every trace | nothing kept: only the notes of the traces written on are made, found by section and span (`profile::span_notes`); traces more than 2000 px (or the view's width) beyond the view's sides get none |
| Plan: the objects' labels | the structures' names made (every member point of every structure looked at for its top) and thrown away | nothing kept: not made (`annotations::object_notes_unnamed`) |
| 3D: the structures' names | every member point of every structure looked at for its top | the line's version (`annotations::structure_tops`) |
| Where the strings are drawn (`selection::string_pieces`: the labels, picking, and the selection's highlight — once per selected object and case) | a map of every string of the line, each section searched for by id | per weather case: the line's version and the serials of the case's solution and of its other wind side (`selection::KeptPieces`) |
| Properties of a structure: its routes | the routes of every structure worked out, twice | the line's version (`Model::routes_of`, as the other panels) |
| The alignments with their structures (`Line::alignment_views`) | worked out by the open Profile sheets, Plans and Spotting windows; hashed from every alignment, point and structure by the plan, the profile and the cross-sections, the profile copying the result | the line's version, one shared list (`Model::alignment_views`) |
| The shapes shown (`Model::shapes_shown_ref`, the plan) | each section searched for in every case's shapes (the square of their number) | nothing kept: each case's shapes indexed by section once per call. The other project lines in the plan: the cases shown asked once, each section's once |
| Lines on the ground: whether they are still right (`ground_lines::key`) | every clamp, low point and mid-point of every solution displayed hashed; every section asked for its cases | each solution's serial instead of its points (a case solved again to the same shapes makes the lines once more: the same lines); only the sections that can have cases of their own are asked |
| Structure editor page, the windows of a deletion of an alignment point or a spread, the route choice | the whole line copied (the editor page: twice) | nothing kept: read where it is; copied only by the action that changes the model while reading it |
| Which plugins are in use (`Plugins::enabled`, asked for each plugin by five lists a frame) | each plugin's entry file looked for on disk each time | the plugins listed (each folder, duplicate or not), what the user allowed; at once when the plugins are listed again (Reload, install, remove); otherwise looked at again after a second, so a plugin built meanwhile is picked up. Turned off or on: not kept, counts at once |
| Profile: the clearance marks | both ends of every mark projected onto the centreline | the drawing (counted up when it is made again) and the marks themselves, compared (`profile::MarksAlong`) |
| Strings table | the structure as stored searched for once per string | nothing kept: once per structure (the rows themselves are kept by the Tables page) |
| OHL-Structure, Section library: the library's files | every file copied for the sheet each frame (again, and parsed again, with a form open); every file read and parsed again each second | shared, not copied; each file's document parsed once; the folder is listed and its files' times and lengths asked each second, and the files read again only when one is new, gone or differs — or was changed less than 3 s before it was read (its time may not tell a second change yet). A change made in the window is read at once |
| OHL-Structure: the section ids members choose from (four sheets) | the library's ids copied and the file's own looked up among them | the structure file's revision and the libraries' stamp (`SectionEditor::choices`) |

Left as they were, and why:

- **Phase distance, the project's copy of the values**: asked of the
  project on every frame (cheap now). It is not among the 15 library
  kinds whose change counts `revisions.libraries` up — another project
  line chosen does not count it for this kind — so that revision is no
  sure key for it.
- **The lists the plugins give** (table columns, check folders, scripts,
  class schemes, field presets) are still made on every call, from memory
  only.
- **`Model::unsolved_shown`**: with no section unsolved it only asks each
  section for its cases; left.
- **`Model::set_check_plugins`** compiles a check plugin's WebAssembly on
  the user-interface thread when the plugins in use change (a fraction of
  a second each): not part of this change.

## Edit benchmark (desktop application)

`bench::edit_benchmark` changes one section's stringing (as the span tool
and the section editor do) on a copy of a project and times the edit, one
weather case's update with and without a section to re-solve, the
jumpers' loads as an estimate and as their pull, the results' revision,
and compares the case brought up to date edit by edit with a full solve:

```bash
OHL_BENCH_FILE=/path/to/copy.ohl cargo test --release -p ohl-app edit_benchmark -- --ignored --nocapture
# OHL_BENCH_ALL=1: also with every case solved (minutes); OHL_BENCH_EDITS=N,
# OHL_BENCH_REPEAT=N: more edits or updates, to profile them
```

A real line (about 70 structures, 554 sections, 518 jumpers, 105
weather cases, jumpers' pull), Apple M-series, release, 2026-10-24:

| | before | after |
|---|---|---|
| one edit, the case shown solved | 1.9 s | 90 ms |
| one edit, every case solved | 139 s | 90 ms (the others solved again when wanted) |
| one case's update, nothing to re-solve, pull | 1.6 s | 70 ms |
| the same, estimated jumper loads | 0.4 s | 15 ms |
| the results' revision after an edit (a check page open) | 134 ms | 67 ms |

What it took, every result the same as before (the solver's tests and a
full solve compared): each jumper's solution kept per weather case with
everything it is solved from and taken back while that is unchanged
(`ohl_line::incremental::JumperMemo`, in the pull's passes too); the
routes made once per update instead of once per jumper (`Line::direction_at_in`,
the alignment points and the structures tied to them indexed:
`Line::alignment_views` was quadratic in the alignment points); the
jumpers' sagged lengths of the estimate kept by their exact inputs; the
taut-jumper test with the clamps indexed; the structures merged with their
types kept while a structure is unchanged (`Line::resolve_with`,
`ResolveCache`, two thirds of an edit); after an edit only the cases
shown, drawn per section, picked or asked for by a view in the last 2 s
brought up to date at once, the others not solved any more (solved
again from the line when wanted, as a case never shown is); an edit that
changes no solution (a report, the loads sent to the structures) not
solving anything; the line hashed as stored for the results' revision;
the 3D layers of the terrain, backgrounds and check results and the cut
panels' slabs no longer made again after an edit; the sheet preview over
the views redrawn once the edits settle (500 ms), the old one shown
meanwhile.

Then (2026-10-24, from the same review): the sheet templates the
Profile sheets window and the sheet preview ask for every frame kept for
a second and while the project's libraries are unchanged (they were read
and parsed from their files twice a frame); the profile's corridor (the
survey points, LiDAR points and 3D drawings projected onto the line)
kept while its centreline, width, ground, points and drawings are
unchanged (an edit made it again); the comparison of a project line shown
with the line worked on indexed by id; the thermal table's ratings
computed when what they come from changes, not every frame; the routes of
the structures, sections and jumpers worked out once per version of the
line (the Properties panel and the route worked on asked every frame);
the other wind side of the lines on the ground brought up to date from
its solution before (only the sections that differ), one solve at a time
per case, the solution before drawn meanwhile (a drag started a full
solve of the line per case and frame). A click picks in about 25 ms on
the real line (the 3 s once measured were before the fix of 2026-10-22).

A third round (2026-10-24): the jumpers' structures compared without
their stick drawing (views only; it was most of an update with the
jumpers' pull), the sections at each wire point indexed once per update,
the line checked (`Line::validate`) with its structures indexed by id,
the solved results walked once per case, the line hashed as JSON for the
results' revision (4.9 → 2.5 ms after an edit; 67 ms only the first
time, the library files), and the weather case tables of the Properties
panel laying out only the rows in view (two hundred with both wind
sides). A span edit on the real line stays about 79 ms (the solver's
update of the case shown, 53–57 ms with the jumpers' pull, 11 ms with
their estimate, is most of it).

The comparison with a full solve shows two sections on a real line whose
clamps differ by up to 0.17 m between the case brought up to date edit by
edit and a full solve (−20 °C, taut jumpers with their pull); the same
without the kept jumper solutions, so it comes from the pull's
iteration (different starting points), not from the speed work — kept as
it is for now (decided 2026-10-24: unless a fix is fast), said in the
[jumpers' theory](../theory/jumpers.md#after-an-edit); on the roadmap (U11).

## Measuring benchmark (desktop application)

`cargo test --release -p ohl-app measuring_benchmark -- --ignored
--nocapture` (with `OHL_BENCH_FILE` for a project of your own, else the
synthetic line) moves the pointer across the 3D view for 120 frames, first
with Select held and the snap marker off (View › Show the snap point),
then with the marker on (it runs the click's search at every move), then
with **Distance** held after a first pick — every
frame then finds what is under the cursor (the tool click's own search)
and measures to it (decided 2026-10-25: the measuring tools responsive
first).

| Project | Select: median (slowest) | Distance held: median (slowest) |
|---|---|---|
| synthetic line | 0.2 ms (0.3) | 0.2 ms (0.6) |
| a real line with its LiDAR (2 M points loaded) | 0.6 ms (18.5) | 0.6 ms (26.1) |

The search runs only when the pointer moved; the alignments' centre lines
for the stations are kept until the line changes.

**What can be clicked is kept** (decided 2026-11-14: since the snap marker,
the 3D view of a real line lagged). The search made the list of every
clickable piece again at each pointer move — on a real line of 78
structures and 99 cases, 268 103 pieces in 16 ms, then all of them
projected: 30 ms a frame. Now the list is kept per model
(`selection::pick_set`: made again when the line's version, the case,
the snaps, the cases drawn or their solutions, the structure bodies or
the ground change), in runs of up to 32 segments of one object with
their box; a run whose box, projected, lies farther than the snap
distance from the pointer is left out (its segments project inside the
box's outline, so nothing nearer is missed). The pick is the same as
before, to the piece.

| A real line (78 structures, LiDAR) | Select, no marker | Select, marker | Distance held |
|---|---|---|---|
| before | 0.8 ms (10.9) | 30.0 ms (31.6) | 30.2 ms (45.4) |
| pieces kept, boxes | 0.8 ms (6.5) | 1.8 ms (31.2: the list made once) | 1.9 ms (2.5) |

**Kept measurements and notes**: `cargo test -p ohl-app
kept_annotations_benchmark -- --ignored --nocapture` keeps 300 annotations
on the synthetic line (100 clearances, 100 distances, 100 notes; three of
four another user's) and times computing them again, the views' overlay
and drawing them in 3D from 300 m and 2 km above the line's middle. Debug
build on the development machine, 2026-10-25, before → after: computed
again with others' measurements hidden 5.4 → 3.4 ms (shown: 5.6 ms, the
same); the overlay for the three views each frame 233 → about 2 µs (made
when the kept ones change, shared); drawn from 2 km 1 000 → 600 shapes
(no label beyond the label distance), from 300 m 1 000 → 668 shapes (the
overlapping labels and those off the view left out; 190 → 270 µs in the
debug build, the placement). A cursor standing still with Follow and snap
(frames asked for by something else): 108 → 1.6 µs a frame (debug,
synthetic span; the measurement found for that point taken again).

**Follow and snap**: `OHL_BENCH_FILE=… cargo test --release -p ohl-app
follow_benchmark -- --ignored --nocapture` follows a span in the middle of
the line (the default classes and radius): on a real line the span's
surroundings read in 23 ms, a cursor move 0.3 ms (the nearest point found
and measured), N (the closest spot of the span) 12 ms.

**Wire tools**: `wire_tools_benchmark` (same variables) times Clearance at
a point with its sweep along the span — 23 ms on a real span (on the
click; under the cursor only the point's own, without the sweep) — and
Wire to wire between two spans, 0.04 ms.

## Show all not met (2026-12-11)

`OHL_BENCH_PAIRS=10000 cargo test -p ohl-app show_all_not_met_benchmark
-- --ignored --nocapture` gives the 3D view that many pairs below z of the
distance between conductors (the synthetic line's neighbouring conductors,
repeated: the cost depends on the pairs drawn, not on the line) and times
the tick of **Show all not met** (the list made, every pair's two wires
cloned) and a 3D frame with them, the line fitted in the view (every pair
in view) and close by. Measured on the development machine (test
profile, optimized), each pair 144 points (3.5 kB):

| Pairs | The tick | A frame, line fitted | A frame, close by |
|---|---|---|---|
| none | — | 0.4 ms | 0.4 ms |
| 1 000 | 0.5 ms | 8.3 ms | 3.6 ms |
| 10 000 | 4.9 ms | 77.8 ms | 31.8 ms |

Every pair here is in view. A pair out of view costs a few projections
(its ends and middles), so on a long line only the pairs in view count.
Drawing fewer points of each wire when it is small on the screen was
tried and gave nothing measurable (the time is in drawing the lines, not
projecting them): not kept.

## Synthetic country: today's session on a whole country (2026-11-18)

The country server's phase 1 ([ADR-0013](../adr/0013-country-server.md)):
a synthetic network of the operator's size, generated deterministically, and
today's code measured on it as one project — to see where it breaks before
anything changes.

```bash
ohl synth country --out DIR          # 12 000 pylons, 2.5 systems each; --seed N, --json
ohl synth measure DIR/country.ohl    # open, validate, 5 edits and their undos (JSON)
```

The generator (`crates/ohl-synth`, every coordinate and name invented):
routes as straight legs between angle points over a smooth synthetic
heightfield, spans 250–450 m, 1–4 systems per route (50 to 380 kV),
suspension structures between strain structures (sections of about two
spans, the plan's proportions), routes branching off another and sharing
its towers for 3–6 legs (towers of two lines), one section per phase and
earth wire, jumpers at strain structures. Deterministic: the same seed
gives the same line bit for bit (its SHA-256 is tested per seed; only
`+ − × ÷ √` shape it, the one angle is rounded). **LiDAR is not generated
for the country**: four sample tiles (256 m, 16 points/m², ground and
vegetation) are made and stored, and the country's LiDAR is
**extrapolated** from them.

Seed 1, default settings:

| What | Value |
|---|---|
| Pylons / shared by two or more routes | 12 000 / 1 259 (10.5 %) |
| Routes / length | 147 / 4 195 km |
| Systems per pylon | 2.47 |
| Sections / wire spans / jumpers | 50 936 / 102 110 / 43 041 |
| Line file (JSON) | 53 MB |
| Line's SHA-256 | `1c14a252…053d7a` |

Today's code on it (Apple M-series, 10 cores, 32 GB; `bench-fast`
profile; one run each, nothing else running):

| Measure | Value |
|---|---|
| Generate (most of it one whole validation) | 18.5 s, peak 3.2 GB |
| Import into a new project file (`Session::import`, one command) | 94.7 s |
| Project file (line, log, index, the four LiDAR tiles) | 188 MB |
| **Open** (`Session::open`: every object read, the line built and validated, the index read) | **25.0 s** |
| **Memory** after opening / after 3 edits / peak | **919 MB / 1 117 MB / 1.30 GB** |
| Whole validation once (`Line::validate`) | 18.6 s |
| **Edit** (a structure moved by 1 m, logged) | **31.5–34.2 s each** |
| Undo of that edit | 17.2–18.2 s each |
| LiDAR sample tile (1.05 million points) | 0.28–0.43 s to store, 6.6–6.8 bytes a point |
| LiDAR of the country, **extrapolated** (200 m corridor, 16 points/m²) | ≈ 1.3·10¹⁰ points, ≈ 90 GB, ≈ 1.2 h to import |

What it says: opening the country as one project works but takes half a
minute and a gigabyte; **every edit costs half a minute**, because each
command copies the object map, rebuilds the whole line from every
object's JSON and validates it whole (the whole validation alone is
18.6 s at this size). This is what phase 3 (an incremental, locally
validated session) has to remove: an edit should cost what it touches,
not the size of the network. The synthetic LiDAR compresses about as a
real survey does (≈ 6.7 against ≈ 8 bytes a point) but is less structured
(no buildings, no wires): the extrapolation is a guide.

## Synthetic country: phase 3, an edit costs what it touches (2026-11-18)

The country server's phase 3 ([ADR-0013](../adr/0013-country-server.md),
[decision log](decisions.md#2026-11-18-country-server-phase-3)): commands
applied in place with a reference index and validated locally; the whole
validation, the spatial index and the wind sides without searches. The
same results and files as before (compared dump against dump).

```bash
ohl synth country --out DIR [--section-spans 5]   # 5: angle suspension towers, ≈ 5 spans a section
ohl synth measure DIR/country.ohl --edits 50       # also redo; --whole: every command the whole way
```

Seed 1, 12 000 pylons, before (main at phase 2: 5 moves and their
undos) → after (50 moves, undos and redos); Apple M-series, 10 cores,
`bench-fast`, one run each. The machine was shared with other builds
during some runs (opening varied up to 15 s, the edits stayed in
milliseconds); the values below are from the quietest runs.

| Measure | Sections of ≈ 2 spans (50 936 sections, 43 041 jumpers, 147 routes) | Sections of ≈ 5 spans (20 018 sections, 16 416 jumpers, 132 routes) |
|---|---|---|
| Open | 24.6 s → 1.8 s | 9.5 s → 1.0 s |
| Whole validation | 16.2 s → 0.44 s | 2.8 s → 0.23 s |
| Move a structure by 1 m | 29.0–59.0 s → median 2 ms, 95 % ≤ 4 ms, at most 4 ms | 9.9–11.8 s → median 1 ms, 95 % ≤ 2 ms, at most 3 ms |
| Undo | 26.5–54.3 s → median < 1 ms, 95 % ≤ 2 ms, at most 9 ms | 8.5–11.5 s → median < 1 ms, 95 % ≤ 2 ms |
| Redo | (the whole way, as an undo) → median < 1 ms, 95 % ≤ 2 ms | → median < 1 ms, 95 % ≤ 2 ms |
| Memory after opening / after the edits / peak | 958 / 1 188 / 1 315 MB → 1 077 / 1 170 / 1 185 MB | 657 / 828 / 931 MB → 759 / 841 / 840 MB |
| A command the whole way (`--whole`: a change of the settings, the import) | 29–59 s → 1.0–1.5 s | 8.5–11.8 s → 0.6–0.7 s |

A move touches its structure, the alignment point tied to it (angle
towers), 4 to 26 sections to solve again and their index entries — the
same whatever the size of the network. Opening still reads and checks
every object once (the line made from the rows, validated whole, the
spatial and reference indexes and the wind sides worked out): about a
second, not half a minute. The memory grows by the reference index and
the wind sides (≈ 100 MB at this size). The whole way is faster too: the
validation and the dirty sections of two lines no longer search (the
latter was quadratic in the jumpers).

**The wind sides kept between edits (2026-12-07, roadmap O35).** Since
a section's wind side is taken from the alignment its spans are
measured on (2026-12-06), every edit worked out which alignments hold
each structure again before bringing the kept sides up to date: 0.24 s
on this country, whatever the edit. Now that is skipped when the edit
changes no section's structures and no structure's place or routes
(`solve::views_may_change`, a few microseconds): the alignments each
section is measured on are kept. Seed 1, 12 000 pylons, sections of
≈ 2 spans, `--release`, three rounds: a section's tension edited, the
sides up to date in 2–4 µs (with the alignments worked out again
237–239 ms); a structure moved 1 m, worked out again (237 ms) and the
same as from scratch.

## Synthetic country: phase 8, towers shared by several routes (2026-11-18)

The rules of shared towers ([decision log](decisions.md#2026-11-18-country-server-phase-8))
look at what the command changes and at what uses the structures it
changes (the reference index), with the routes of those objects worked
out from the alignment points tied to the structures and the alignments
near them — never a search of the whole line.

```bash
ohl synth measure DIR/country.ohl --edits 50 --shared-towers   # the shared towers, no working set
ohl synth measure DIR/country.ohl --edits 50 --working-set     # the same towers, every other route in the working set
```

Seed 1, 12 000 pylons (147 routes: 74 in the working set, 73 outside;
176 towers shared between the two halves), release build, Apple
M-series, three runs each (the median of each run; the machine shared
with other builds):

| Measure | Shared towers, no working set | The same, with the working set |
|---|---|---|
| Move a shared tower by 1 m (each marking the outside routes stale: 50 of 50) | median 4 ms, 95 % ≤ 6–7 ms | median 5 ms, 95 % ≤ 7–8 ms |
| Undo | median 3 ms, 95 % ≤ 5–8 ms | median 4 ms, 95 % ≤ 7–8 ms |
| Redo | median 3 ms, 95 % ≤ 5–6 ms | median 4 ms, 95 % ≤ 6 ms |
| Sections to solve again per move | 8–102 | 8–102 |
| Memory after the edits | 1 164–1 175 MB | 1 171–1 174 MB |

About a millisecond more per edit: the rules, the stale marks written
with the log entry. The shared towers are the network's junctions (8 to
102 sections each), which is why they cost more than a tower spread over
the country (median 2 ms, the phase 3 measure, run again: 2 ms). Without
a working set nothing is checked: the session returns at the first
lookup.

## Synthetic country: phase 4, the PostgreSQL store (2026-11-19)

The country server's database ([ADR-0013](../adr/0013-country-server.md),
[decision log](decisions.md#2026-11-19-country-server-phase-4),
[running it](postgresql.md)): the session on one model kept in
PostgreSQL 17 with PostGIS 3.7, a throwaway cluster on the same machine
(127.0.0.1, default durable settings), the import of project files and
the export of one model.

```bash
ohl synth country --out DIR --per-line --lidar-density 0   # DIR/lines/L001.ohl … one file per route
ohl network import DIR/lines/*.ohl --user synth --report REPORTS
ohl network import DIR/country.ohl --line CH --user synth  # the whole country as one model
ohl network measure --line CH --user synth --edits 50 --export OUT.ohl
```

Seed 1, 12 000 pylons, `bench-fast`, Apple M-series, 10 cores, one run
each, the machine shared with two other builds (load 5–20):

| Measure | 147 line projects (one per route, 113 194 objects) | The whole country as one model (108 785 objects) |
|---|---|---|
| Import | 74.9 s in all (per file median 0.47 s, at most 1.3 s; of it the revisions 28.7 s) | 30.8 s (the revision "imported from FILE" 24.3 s; without it 7.2 s) |
| Ids renamed (another line had them) / twin towers listed | 2 657 (2 123 structures, 534 alignment points) / 3 584 pairs (2 123 structures) | 0 / 0 |
| Database | 208 MB (objects 66, spatial index 44, revision blobs 54 + 23 MB) | 194 MB (without the revision 123 MB); the project file 159 MB |
| Open (a session on the model) | the largest line (160 structures): 0.07 s | 1.9 s (the project file: 1.9 s) |
| Move a structure by 1 m | median 5 ms, 95 % ≤ 11 ms | median 4 ms, 95 % ≤ 9 ms, at most 22 ms (the file: 2 ms) |
| Undo / redo | median 8 / 8 ms | median 2 / 2 ms, 95 % ≤ 8 / 7 ms (the file: 1 / < 1 ms) |
| Memory after opening | 31 MB | 1 180 MB (the file: 1 059 MB) |
| Export of the model as a project file | 0.29 s | 9.8 s (with its revision); 3.0 s without |

An edit through PostgreSQL costs its few statements' round trips (a
transaction, the objects and index rows it changes, the log entry): a few
milliseconds more than the file, whatever the network's size. Opening
reads every row of the model once, as from the file. The import's
revision writes every object as a blob, one statement each (≈ 0.2 ms an
object); the rows themselves go in batches of 2 000. The empty database
with PostGIS is 8 MB.

## Synthetic country: phase 5, the server on the database (2026-11-19)

The server on the network's database ([ADR-0013](../adr/0013-country-server.md),
[decision log](decisions.md#2026-11-19-country-server-phase-5),
[running it](postgresql.md#running-the-server-on-the-database-locally)):
`ohl network serve` on the 147 line models of the 12 000-pylon country
(seed 1, imported as in phase 4: 88.5 s with each element's routes and
references, 353 MB), measured by `ohl network bench` against the plan's
targets (§4):

```bash
ohl network bench --user synth --viewers 20 --moves 100 --areas 200 --work DIR
```

The server runs as a process of its own (its memory is its own); 20
viewers (QUIC) each on a view of 4 × 3 tiles of 1 024 m — 10 each on a
view of its own, 10 on one view —, a desktop joining a line (its copy)
and moving structures back and forth, another client following that
line; then the server in the bench's process for the area queries.
`bench-fast`, Apple M-series, 10 cores, PostgreSQL 17 on the same
machine (127.0.0.1), the machine shared with two other agents' builds
(load 12–19 during the run):

| Measure (target) | Measured |
|---|---|
| Server start: every line read, the tile index made (< 60 s) | 2.5 s — 147 models, 113 194 objects; 26 543 tiles, 68 242 objects placed in them; 14 123 structures (the 12 000 pylons, the shared ones in two lines) |
| Memory idle (< 2 GB) | 1 254 MB |
| Memory per client (< 50 MB) | 0.08 MB per connection on a view already made; 6.2 MB per viewer on a view of its own (its 12 packages and solved shapes kept in the shared caches) |
| Area query, one view's tiles (< 20 ms at p95) | the authority's tile index: p50 3 µs, p95 8 µs (12 tiles, ≈ 300 objects); PostgreSQL's spatial index (GiST): p50 0.23 ms, p95 0.41 ms |
| Tile package from the cache (< 5 ms) | in the server p50 0.5 µs, p95 7 µs; asked and received by a client p50 2.5 ms, p95 8.6 ms |
| Tile package made (< 100 ms) | in the server p50 10 ms, p95 96 ms, at most 158 ms; by a client p50 23 ms, p95 116 ms |
| A move applied and broadcast (< 50 ms at p95) | in the server p50 5.5 ms, p95 10.3 ms; answered p95 10.8 ms; at another client following the line p95 10.8 ms |
| Join to first drawn view (< 5 s) | a view of 12 tiles none made: p50 0.10 s, at most 0.52 s; made already: p50 19 ms; a desktop joining a line with its copy: 0.27 s |

A package is made from a copy of each model's line at its revision; its
sections are solved each alone in the context case, four side by side,
each on **the part of its line it reads** (its sub-line: the same shape
as on the whole line, bit for bit, tested). Before the sub-lines (each
section solved on its whole line) a package took p50 40 ms, p95 253 ms
in the same bench; one section after another at load 60–150, p95 1.1 s.
A section solved once is taken from the cache until something it reads
changes. The run's packages and shapes: 150 packages (7.2 MB), 2 190
shapes (3.4 MB). An edit through the server costs what it cost through
the store (phase 4: median 5 ms) plus its routes, references and stream
row in the same transaction (< 1 ms).

**The whole country as one model** (CH: 12 000 structures, 50 936
sections in one model; imported without its revision in 16.9 s,
276 MB): start 1.9 s, idle 1 218 MB; a package made p50 21 ms, p95 68 ms
(each section on its sub-line: before them a view of 12 tiles took
minutes); the first package asked after an edit copies the model's whole
line (about a second and some 0.2 GB with its index, counted in the
viewers' memory: 56 MB each for three); a desktop joining it copies the
whole model in 2.3 s; a move p95 9.8 ms; an area query p95 11 µs in the
tile index, 0.77 ms in PostgreSQL.

## Synthetic country: phase 6, working sets and context (2026-11-19)

Working sets on the network's server ([ADR-0013](../adr/0013-country-server.md),
[decision log](decisions.md#2026-11-19-country-server-phase-6),
[user guide](../user-guide/working-set.md)): the 147 line models of the
12 000-pylon country (seed 1; made in 122 s, imported in 86 s into a
throwaway cluster), measured by

```bash
ohl network bench-working-set --user admin --moves 40 --work DIR
```

on the first line (one route of 145 structures, 740 sections, 657
jumpers). `ohl network serve` as a process of its own, the idle solve off
for the first part; `bench-fast`, Apple M-series, 10 cores, PostgreSQL 17
on 127.0.0.1, the machine shared with another agent's builds (load 10–30).

| Measure | Measured |
|---|---|
| A working set shown (the server's extent, round trip; 10 each) | the whole route p50 14 ms, p95 21 ms; a third of it by stations (51 structures, 260 sections) p50 20 ms, p95 28 ms; an area of 1 km² (8 structures) p50 4 ms |
| A route's structures by station | 0.8 ms |
| A partial replica loaded (the server writes it, the client receives it) | the third: 0.08 s, 1.8 MB, opened in 0.02 s (75 structures, 280 sections in the file, 565 objects in the working set); the whole route: 0.14 s, 3.5 MB, opened in 0.03 s; the whole line followed (phase 5's copy, for comparison): 0.18 s, 2.6 MB |
| On the authority: the extent and the replica's rows taken | p50 9.5 ms, p95 16 ms |
| An editor's move inside the working set, until its rows are taken in the replica | p50 18 ms, p95 24 ms (1–2 rows each); the move applied on the server p50 14 ms, p95 21 ms (phase 5 without a working set: p50 5.5 ms) — the working set worked out again after each change touching it: p50 10.5 ms |
| A replica joining again after 20 moves (join, what it holds, the rows taken) | 0.35 s, 25 rows |
| The whole route added to the third | 89 ms, 944 rows |
| Context tiles around the working set (5 × 5) | made 0.32 s; from the cache 36 ms |
| Memory of the server | idle 1 252 MB; with the working set's client 1 310 MB |
| **The idle solve** (the server started again with it on) | all 26 543 tiles made once in 60 s (56 s of the packagers' time, one tile at a time), 50 936 section shapes kept (78 MB), 5 670 packages kept (67 MB, half the packages' bound); the server's memory 1 252 → 1 442 MB |

Notes:

- The replica of the whole route is larger than the whole line's copy
  (3.5 MB against 2.6 MB): its import entry's command holds every object
  again (the network's import keeps an empty one). Since 2026-11-19 (the decision) the replica's import entry is written with an empty
  command: measured in-process on the same line (the session writing the
  replica as the server does), the whole route's replica 3.48 → 1.98 MB,
  the third's 1.79 → 1.03 MB, written and opened in the same time (0.05 s
  and 0.03 s for the whole route).
- The extent worked out again after each change touching a working set
  reads the routes of every object of the model (about 10 ms for a line
  of 145 structures); several working sets on one model add up, and on
  the country as one model it would be the size of the country: a
  routes' index is the next step (on the roadmap). The phase 5 targets
  hold (a move p95 21 ms < 50 ms).
- A first run, before the working set's context held what its sections'
  solves read: the third's replica 1.7 MB, its rows 5.5 ms per change.
- No package is ever made from a copy of a model's whole line any more:
  each tile's part of the line (`Session::drawing_part`) gives each
  section the sub-line the whole line gives (tested, bit for bit).

## Synthetic country: phase 7, rights and roles (2026-11-20)

What the rights cost on the network's server
([ADR-0013](../adr/0013-country-server.md),
[decision log](decisions.md#2026-11-20-country-server-phase-7)): the 147
line models of the 12 000-pylon country (seed 1; made in 82 s, imported
without revisions in 72 s into a throwaway cluster), with **204 users in
10 groups and 1 297 assignments** (1 000 made by the bench — lines,
routes, parts of routes, regions of 3 × 3 km, kinds on a line, library
kinds, one in twenty a deny, a tenth to groups — beside the import's),
measured by

```bash
ohl network bench-rights --user admin --users 200 --assignments 1000 --moves 40
```

The server in the bench's process (the idle solve off); 20 viewers of
other rights on the 2 × 2 tiles around the structure moved; 40 moves by
the network admin, then 40 by a designer of the route (27 assignments of
their own and their groups'); a viewer of a region (3.6 × 2.4 km) on a
view of 4 × 3 tiles, against the network admin on the same view.
`bench-fast`, Apple M-series, 10 cores, PostgreSQL 17 on 127.0.0.1, the
machine shared with another agent's builds (load 13–22).

| Measure | Measured |
|---|---|
| An assignment made (`ohl network rights assign`: checked, written, audited, the revision moved on) | p50 1.7 ms, p95 2.2 ms (1 000 in 2.1 s) |
| Server start (every model read, the tile index, **every object's place kept**: 113 194) | 2.8 s (phase 5: 2.5 s) |
| **A command's rights decided** (its rule, then every object it changed, as it was and as it is) | the network admin p50 15 µs, p95 18 µs; the route's designer p50 16 µs, p95 23 µs |
| A move applied and broadcast, in the server (phase 5: p50 5.5 ms, p95 10.3 ms) | the network admin p50 8.7 ms, p95 9.4 ms; the route's designer p50 9.2 ms, p95 9.8 ms; answered p95 10.6 / 11.1 ms |
| Who may not see a change (20 viewers of other rights connected; once per user) | p50 83–123 µs, p95 92–139 µs per change |
| **A tile's rights class** for the region's viewer (the exact set it may not see) | p50 28–39 µs, p95 100–150 µs per tile |
| **A package filtered** for that class (read, filtered, written again; then kept) | p50 0.18 ms, p95 0.68 ms, at most 1.4 ms |
| A view of 12 tiles, none made | the region's viewer 83 ms; the network admin 90 ms (the packages p50 7–9 ms, p95 41–44 ms) |
| The same view, kept | the region's viewer 15 ms (its classes worked out again, its filtered packages kept); the network admin 24 ms |
| A user's rights compiled (once per rights change, and per change of a model a route part of theirs is on) | p50 4.9 ms, p95 28 ms (a route's part worked out on its model; a region's lines found once per rights change) |

Notes:

- The rights' own work is microseconds per command and per tile, far
  below the database's round trips and a package's solves: the phase 5
  targets hold (a move p95 < 10 ms in the server, < 50 ms the target).
- The check is the same for everyone (a network admin's objects are
  decided too); what sees everything skips the outgoing filter (one
  package per tile shared as before).
- A filtered package costs reading the whole one back and writing it
  again (0.2–0.7 ms, once per tile, revision and class; kept after).
- The places kept for the edit side (each object's bounds and routes)
  add to the start a few tenths of a second; their memory was not
  measured on its own (113 194 small entries).
- Compiling a user with a part of a route works the part out on its
  model (a working set's extent: 10–30 ms on a line of 145 structures);
  it is done again only after a change of that model, when the user next
  acts or a change is filtered for them.

## Synthetic country: phase 10, scoped computations (2026-11-20)

Checks on a working set with their neighbours pulled in, computed by the
network's server ([theory](../theory/scoped-checks.md),
[decision log](decisions.md#2026-11-20-country-server-phase-10)): the 147
line models of the 12 000-pylon country (seed 1), imported without
revisions into a fresh throwaway cluster (57.7 s with main's code, 57.1 s
with phase 10's), measured by

```bash
ohl network bench-scoped --user admin --runs 3
```

The server in the bench's process (the idle solve off); the working set
is the whole route of the first line with a tower shared with another
line (145 structures, 740 sections — a trunk line: what it pulls in
is of 15 lines, its own beyond the working set among them); `bench-fast`, Apple M-series,
10 cores, PostgreSQL 17 on 127.0.0.1, the machine shared with other
agents' builds.

| Check | Computed on the server | Pulled in |
|---|---|---|
| Clearances between wires (rules to other lines by voltage, 4–6.5 m radial, and 3 m between this line's wires; wind 300 Pa), the whole route | first 18.9 s, then p50 9.6 s (3 runs) | reach 12.0 m; 2 220 sections and jumpers read, 1 945 used, of 15 lines; 32 138 results, 3 560 below the rules' distances |
| Magnetic field, lines within 500 m (500 A in every circuit, 40 °C), profiles at every span of the route | first 9.1 s, then p50 8.4 s | 1 331 sections of 15 lines; 3 024 points |
| Structure loads on the shared tower (two lines' sections, each line's 8 default load cases) | p50 0.39 s | the other line's twin and its 10 sections there; 360 point loads |

The checks run on the authority between two commands (a whole route's
check holds the edits meanwhile: a worker of their own is open
question 1); most of the time is the solves (the working set's sections
and the candidates, each in the check's case with finite elements).

**Edits, working sets and replicas are not slower** — the same benches
with main's code (the commit before phase 10) and phase 10's, each on a
fresh database of the same 147 lines, one after the other on the same
machine:

| Measure | Main's code | Phase 10's code |
|---|---|---|
| A move applied and broadcast (`bench-rights`, 3 runs, network admin) | p50 9.7 / 9.8 / 9.7 ms, p95 10.6 / 10.3 / 10.7 ms | p50 9.2 / 9.8 / 9.6 ms, p95 10.5 / 11.4 / 10.6 ms |
| The same, a designer of one route | p50 9.8 / 9.9 / 10.0 ms | p50 9.0 / 9.0 / 9.5 ms |
| A replica joining again after 20 moves (`bench-working-set`) | 359 ms | 354 ms |
| A partial replica loaded: a third of a route / the whole route | 0.072 / 0.119 s | 0.076 / 0.108 s |
| A move's rows in the replica | p50 19.1 ms, p95 23.9 ms | p50 17.6 ms, p95 21.6 ms |
| On the server: a move with a working set / its rows per change | p50 14.3 / 10.5 ms | p50 13.4 / 9.9 ms |
| Server start | 2.81–2.93 s | 2.64–2.71 s |
| Memory of the server, idle | 1 310 MB | 1 309 MB |

A command looks at the results watched only when some are (none in these
benches: nothing added to a move).

## Synthetic country: phase 9, country libraries (2026-11-20)

What the country libraries cost on the network
([ADR-0013](../adr/0013-country-server.md#country-libraries),
[decision log](decisions.md#2026-11-20-country-server-phase-9)): the 147
line models of the 12 000-pylon country (seed 1; made in 75 s, imported
without revisions into a throwaway cluster — 57.0 s before phase 9,
55.8–69.5 s with it, the use index written with each line; the
database 283 → 298 MB), measured by

```bash
ohl network bench-library --user admin --queries 20
```

As the network's writer (no server running): the shipped wire file and
weather file put into the network's library and released; the use index
made again from every line; **Update library pins** of every line in
design (each line its two files put, one log entry); the wire every
section and jumper uses changed, released, the pins updated again (the
route using it marked out of date on every line); the use index asked;
then the server in the bench's process, 40 moves. `bench-fast`, Apple
M-series, 10 cores, PostgreSQL 17 on 127.0.0.1, the machine shared with
another agent's builds (load 6–8).

| Measure | Measured |
|---|---|
| A file put into the network's library (checked, written, audited) | 6–11 ms for two files |
| A release (the kind's files frozen, blobs, entry versions, requests marked) | 2–7 ms |
| **Update library pins of 147 lines**, the first (each line: its wire and weather files put, 294 files) | 3.3 s in all; per line p50 21 ms, p95 33 ms (planned p50 2.4 ms, p95 4.1 ms; the rest: a session opened on the line, the command, the pins, the use index of its files, the audit) |
| **Update library pins of 147 lines** after the wire every line uses changed (147 files, 147 routes marked out of date) | 3.1 s in all; per line p50 20 ms, p95 32 ms (planned p50 2.0 ms) |
| The use index made again from every line (`ohl network library reindex`) | 93 977 rows in 3.7 s |
| **The use index asked**: the wire every section and jumper of the network uses, by a network admin | 93 977 uses, p50 311 ms, p95 319 ms (every row joined with its object and place) |
| The same by a viewer of one route and of the wires | 1 397 uses seen, p50 39 ms, p95 41 ms (only the lines it may see objects of read; before that prefilter 342 ms) |
| A weather case every line holds (a file's entry), by a network admin | 147 uses, p50 34 ms |
| Every line's pins and status (`ohl network library status`) | 1.9 ms for 147 lines |
| Server start (the use index looked at, each model's uses kept in memory) | 2.81–2.93 s (phase 7's code on the same machine and data: 2.81–2.83 s) |

**Edits and working sets are not slower** — the same benches run with
phase 7's code (the commit before phase 9) and phase 9's, each on a
fresh database of the same 147 lines, one after the other on the same
machine:

| Measure | Phase 7's code | Phase 9's code |
|---|---|---|
| A move applied and broadcast, in the server (`bench-rights`, 3 runs, network admin) | p50 9.1–9.8 ms, p95 10.1–11.8 ms | p50 9.1–9.7 ms, p95 10.3 ms |
| The same, a designer of one route | p50 9.5–9.7 ms, p95 10.4–10.8 ms | p50 9.1–10.0 ms, p95 10.0–11.0 ms |
| A command's rights decided (now with the libraries' rules) | p50 13.5–16 µs | p50 17.5–21 µs |
| A working set shown (`bench-working-set`): the whole route / a third / 1 km² | p50 5.9 / 9.3 / 4.2 ms | p50 5.9 / 9.2 / 4.2 ms |
| A partial replica loaded: the third / the whole route | 0.077 s / 0.122 s | 0.078 s / 0.118 s |
| A move's rows in the replica | p50 19.6 ms, p95 24.2 ms | p50 21.0 ms, p95 25.3 ms |
| On the server: a move with a working set / its rows per change | p50 15.2 / 10.6 ms | p50 15.4 / 10.9 ms |
| A replica joining again after 20 moves / a route added | 356 / 99 ms | 359 / 92 ms |
| Memory of the server, idle | 1 282 MB | 1 309 MB |

Notes:

- A move writes nothing more: the use index of an element is written only
  when what it uses changes (each model's uses are kept in memory, also
  to tell a new use of a withdrawn entry from an old one), and the
  rights' and libraries' revisions are read in one round trip before
  each job. The libraries' rules add a few microseconds per command.
- Update library pins costs what a command on a line costs (a session
  opened on the line from the database, about 15 ms, is most of it); on
  the server, where every line is open, it is one command each.
- The use index of the most used entry of the network (every wire span)
  takes a third of a second for one who sees everything; an entry used a
  few hundred times, tens of milliseconds.
- A line's log keeps the files Update library pins changed (the command
  and its inverse): a few kilobytes per kind and update.

## Synthetic country: phase 11, version control at scale (2026-11-20)

What split trees, branches over a working set and merges at shared
towers cost ([ADR-0013](../adr/0013-country-server.md#versions-at-the-scale-of-a-country),
[decision log](decisions.md#2026-11-20-country-server-phase-11)), on the
12 000-pylon synthetic country (seed 1, made in 73 s), measured by

```bash
ohl network bench-versions --user admin --line L001 --rounds 10   # a line of one route
ohl network bench-versions --user admin --line CH --rounds 5      # the country as one model
```

as the network's writer (no server running), each measure with split
trees and with flat ones (the trees of phase 9's code) on the same
model, one after the other. `bench-fast`, Apple M-series, 10 cores,
PostgreSQL 17 on 127.0.0.1, the machine shared with another agent's
builds (load 5–10).

| Measure | The first line (one route, 145 structures, 1 590 objects) | The country as one model (CH, 108 785 objects, its first route 145 structures) |
|---|---|---|
| **A commit of one changed route** (every structure of the route moved 1 cm, one command; the route's structures and the alignment points they carry recorded) | split p50 89 ms, p95 174 ms; flat p50 348 ms, p95 361 ms | split p50 100 ms, p95 175 ms; flat p50 6.7 s, p95 7.0 s |
| Its status first (what the commit records) | split p50 58 ms; flat p50 56 ms | split p50 107 ms; flat p50 1.4 s |
| The first revision of the model (every object hashed and written) | split 0.66 s | split 24.1 s (108 785 objects written; see the note) |
| **A branch over the route**: ten structures moved on it, one on main — the diff of the two | split 6.7 ms; flat 6.0 ms (14 objects) | split 9.6 ms; flat 134 ms (14 objects) |
| Ahead and behind (one read of the history) | 0.55 / 0.60 ms | 0.64 / 0.85 ms |
| Its merge into main: the plan / the merge (plan, command, revision) | split 7.6 / 43 ms (14 objects read); flat 370 / 785 ms (every object of three revisions read, the line validated whole) | split 40 / 117 ms (14 objects read); flat 24.7 / 33.8 s |
| **A merge at a shared tower** (a branch over one route moving a tower another route uses; the other route marked out of date) | — (a line of one route: no tower shared within it) | a tower of the first route that a branching route also uses, moved 5 cm on a branch over the first route: split 79 ms, flat 10.7 s — the other route marked out of date, the merge's log entry saying so |

**Not slower** — the same benches as phase 9 run with phase 9's code
(main d155b1d5) and phase 11's, each on a fresh database of the same 147
lines (imported without revisions in 57.5 s and 57.1 s), one after the
other on the same machine:

| Measure | Phase 9's code | Phase 11's code |
|---|---|---|
| A move applied and broadcast, in the server (`bench-rights`, network admin) | p50 9.2 ms, p95 10.6 ms | p50 9.1 ms, p95 10.1 ms |
| The same, a designer of one route | p50 9.7 ms, p95 10.8 ms | p50 9.1 ms, p95 10.2 ms |
| A command's rights decided | p50 15–22 µs | p50 21–22 µs |
| A partial replica loaded (`bench-working-set`): the third / the whole route | 0.077 / 0.116 s | 0.076 / 0.117 s |
| A move's rows in the replica | p50 21.0 ms, p95 24.6 ms | p50 20.8 ms, p95 24.1 ms |
| A replica joining again after 20 moves / a route added | 357 / 95 ms | 357 / 92 ms |
| On the server: a move with a working set / its rows per change | p50 15.4 / 10.8 ms | p50 15.0 / 10.6 ms |
| **Update library pins** of 147 lines (`bench-library`), the first / after a wire changed | 3.20 s / 3.07 s (per line p50 20 / 19 ms) | 3.24 s / 3.08 s (per line p50 20 / 19 ms) |
| The use index of the wire every span uses, by a network admin (93 977 uses) | p50 269 ms | p50 361 ms with the first query (main's and the branches' rows sorted together); 273 ms with the one built (main's rows as before, the branches' after) |
| Its query alone, the same database, run in turn five times (`EXPLAIN ANALYZE`) | 140–167 ms | 140–146 ms, and 7 ms for the branches' rows |
| Server start | 2.88 s | 2.97 s |
| Memory of the server, idle | 1 310 MB | 1 310 MB |

Notes:

- The machine's load moved between 5 and 10 during the runs (another
  agent's builds): two more runs of `bench-library` each way gave the
  use index 337 / 341 ms (phase 9's code) and 273 / 548 ms (phase 11's,
  the second at load 10, Update library pins 4.8 s in the same run) —
  the query timed in turn above is the fair comparison: 7 ms more, the
  branches' rows read apart.
- A split commit writes the objects that changed (three statements each:
  is it there, the blob, the model's use of it), the nodes on their
  paths and the root; a flat commit hashes every object and asks for
  each whether it is stored, then writes the whole list again. On a
  line of 1 590 objects whose every structure moved, a quarter of the
  time; on the country as one model, a sixty-seventh (100 ms against 6.7 s).
- A merge worked out from what differs reads the objects that differ
  (base, theirs) from the store and the rest from memory; the flat merge
  reads every object of three revisions (twice: its plan, then the merge)
  and validates the merged line whole.
- The diff of two revisions reads the nodes that differ (split) or the
  two lists whole (flat): on one line both are a few milliseconds; on
  the country as one model the flat lists are 3 MB each.
- The first commit of a model after it was opened hashes every object
  once (as a flat commit does at each commit); a server keeps what it
  hashed while it runs.
- **Found while measuring** (not phase 11's, there before it): the first
  revision of a big model in a network whose version store has no rows
  yet checks each blob by reading the rows written so far in its own
  transaction one after the other (the planner's statistics say the
  table is empty): minutes instead of 24 s on the country as one model.
  Measured here after five small lines were imported with their
  revisions and `ANALYZE` was run; a store reading many blob hashes at
  once is to come ([running it](postgresql.md#what-is-not-there-yet)).
- Opening a model reads each branch's base revision whole (lines kept as
  differences, schema 6): the country as one model with the bench's
  branches opened in 20 s instead of 1.8 s — read along what differs
  since phase 12 (4.7 s: [below](#synthetic-country-phase-12-the-offline-working-set-2026-11-20)).
- The run's other measures of the first line, for the record: opening it
  50 ms (split) and 194 ms (flat, after the split run's branches).

## Synthetic country: the rest of the exports' thread (2026-11-20)

The place index in the session and bundles made ready on the exports'
thread ([decision log](decisions.md#2026-11-20-country-server-the-rest-of-the-exports-thread-and-the-sign-in-window);
built, in active development, not approved yet), measured as phase 14
was: the 12 000-pylon synthetic country (seed 1, line SHA-256
`1c14a252…3d7a`), its 147 line models imported with main's code
(91.9 s on a busy machine) and the country as one model (CH, 108 785
objects, its first revision recorded once beforehand: each round's
export then decides from a recorded main line). Each round on fresh
copies:

```bash
ohl network serve --bind 127.0.0.1:0 --no-idle-solve --seconds 1      # three starts
OHL_BENCH_SERVE_EXE=… ohl network bench-scale --user admin --editors 40 --viewers 40 --moves 40 --work DIR
ohl network bench-offline --user admin --rounds 3 --during-reach 10000 --work DIR           # 147 lines
ohl network bench-offline --user admin --line CH --rounds 2 --during-reach 10000 --work DIR # one model
```

`bench-fast`, Apple M-series, 10 cores, PostgreSQL 17 on 127.0.0.1, a
**shared machine** (another agent building; load average 5 to 24 on 10
cores): main's code (2a072df7) and this branch's run in turn, three
rounds each. The table gives the quietest round of each (main's third,
load 5–21; the branch's second, load 9–18) with the range of the three
in brackets. `bench-offline`'s bundle-while-moving part is new (main's
bench has none): main's bundle holds the authority for the whole bundle,
its time below.

**The country as one model** (a whole route, 3 328 objects editable):

| Measure | Main's code | This branch |
|---|---|---|
| An export's decision on the authority (10 km around; the working set's extent and the line's own neighbours) | 816 / 792 ms (756–817) | **318 / 303 ms** (303–357) |
| A move while that export is written on the thread: p50, at most | 10.5 ms, 804 ms (767–804) | 6.7 ms, **314 ms** (314–401) |
| A move while it is written on the authority (the whole export) | 1 581 ms | 1 001 ms (1 001–1 084) |
| The export itself | 1.56 s | 1.02 s |
| A bundle of 20 / 500 changes brought back, asked → answered | 22.8 s / 13.8 s (10.7–22.8 / 11.4–13.8) | **2.36 s / 2.78 s** (2.36–2.49 / 2.78–2.98) |
| … of which the authority is held | the whole bundle | its decision 102 ms (102–109), then its final apply |
| A move while a bundle of 20 is brought back: p50, at most | — (it waits the whole bundle) | **6.8 ms, 243 ms** (243–285; 191–318 moves meanwhile) |
| The same bundle all on the authority (the branch's `export_worker` off) | — | 2.40 s (2.40–2.58): the move during it waited 2.40 s |

**The 147 lines** (route L001, 1 576 objects editable, 7.7 MB):

| Measure | Main's code | This branch |
|---|---|---|
| A whole route exported (500 m; first, then p50) | 0.73 s, 0.25 s | 0.68 s, 0.24 s |
| An export's decision with 10 km | 144 / 113 ms | 138 / 104 ms |
| A move while written on the thread: p50, at most | 5.0 ms, 119 ms | 3.9 ms, 111 ms |
| Bundles of 20 / 500 changes brought back | 0.27 / 0.57 s | **0.12 / 0.37 s** |
| A move while a bundle of 20 is brought back: p50, at most | — | 4.2 ms, 50 ms (13 ms its decision) |

**Not slower** (`bench-scale`, the server a process of its own, 40
editors and 40 viewers; the same rounds):

| Measure | Main's code | This branch |
|---|---|---|
| Server start | 2.4–2.6 s | 2.6–2.9 s |
| Memory idle / 80 joined / everyone working | 1 308 / 1 651 / 2 308 MB | 1 310 / 1 656 / 2 295 MB |
| 80 joins at once, to the whole first view | p50 3.9 s, p95 5.6 s | p50 4.0 s, p95 5.9 s |
| A move of one of 40 editors moving at once | p50 225 ms, p95 862 ms | p50 221 ms, p95 779 ms |
| Moves applied by the authority | 113 a second | 123 a second |
| Checks and exports asked meanwhile: waited | p50 6.0 s | p50 6.0 s |
| Two whole routes' clearances, asked → answered | 11 s and 31 s | 24 s and 29 s (one after the other on the checks' worker, either order) |
| Two whole routes' exports (stale: changed while written) | 2.9 s and 7.2 s | 2.7 s and 7.9 s |

Notes:

- **Where the decision's time went** on the country as one model: the
  extent of a whole route worked out the routes of every object of the
  model (twice: the working set and the area of its neighbours) and
  tested every section and structure against the area. With the place
  index each structure's routes are kept, and only the candidates are
  looked at; what is left is proportional to the working set and its
  area (its context closed, its neighbours' replica rows).
- **Where a bundle's time went** (profiled on the one model): writing
  the new branch's whole spatial index into the database (108 773 rows,
  one statement each: 19–29 s on a loaded machine, most of the 10 s phase
  14 measured), reading and validating the model whole for the branch,
  and hashing every object for its first tree. The first is gone (a
  network keeps the main line's index only); the other two are made on
  the exports' thread. The final apply on the authority costs what the
  bundle changes plus walks of the branch's maps (0.1–0.3 s here).
- The place index is made the first time an extent needs it (one pass
  over the structures and sections; within the first export's decision,
  not measured on its own) and kept up to date by the edits after.

## Synthetic country: phase 14, scale validation and the exports' thread (2026-11-20)

Phase 14 ([ADR-0013](../adr/0013-country-server.md),
[decision log](decisions.md#2026-11-20-country-server-phase-14); built,
in active development, not approved yet) on the 12 000-pylon synthetic
country (seed 1, line SHA-256 `1c14a252…3d7a`): its 147 line models
imported without revisions (51.2 s with main's code, 53.0 s with phase
14's; 280–315 MB after `VACUUM ANALYZE`), and the country as one model
(CH, 108 785 objects, imported in 14.0 s) in a database of its own. Each
round worked on a fresh copy of the imported database:

```bash
ohl network serve --bind 127.0.0.1:0 --no-idle-solve --seconds 1      # three starts
ohl network bench-rights --user admin --users 200 --assignments 1000 --moves 40
ohl network bench-working-set --user admin --moves 20 --idle-wait-s 0 --work DIR
OHL_BENCH_SERVE_EXE=… ohl network bench-scale --user admin --editors 40 --viewers 40 --moves 40 --work DIR
ohl network bench-offline --user admin --rounds 3 --during-reach 10000 --work DIR           # 147 lines
ohl network bench-offline --user admin --line CH --rounds 1 --during-reach 10000 --work DIR # one model
ohl network backup --out DIR --user admin
ohl network restore DIR --user admin --database "…an empty database…"
```

`bench-fast`, Apple M-series, 10 cores, PostgreSQL 17 on 127.0.0.1.
**The machine was shared** with another agent's full check (a load
average of 4 to 14 on 10 cores): main's code (a2b8b705) and phase 14's
were run in turn, three rounds each; the table gives the quietest round
of each (load 4.5–8.9; the third round of each ran at 9–14).
`bench-scale` uses phase 14's clients against either program's server
(`OHL_BENCH_SERVE_EXE`).

**End to end with many clients** (`bench-scale`: the server as a
process of its own; 40 editors, each a designer of one route, and 40
viewers of the whole network join at once with views of 4 × 3 tiles of
their own; every editor then moves structures of its route without a
pause, each answer awaited, until two whole routes' clearances and two
whole routes' offline working sets asked half a second later are
answered — at most 60 s):

| Measure | Main's code | Phase 14's code |
|---|---|---|
| Server start (every line read, the tile index made; three starts) | 2.4–2.6 s | 2.4–2.6 s |
| Memory idle / 80 joined / everyone working | 1 311 / 1 651 / 2 353 MB | 1 310 / 1 650 / 2 293 MB |
| 80 joins at once, each to its whole first view (960 packages made) | p50 3.8 s, p95 5.7 s | p50 3.8 s, p95 5.6 s |
| A move by one of 40 editors moving at once (sent → answered) | p50 200 ms, p95 221 ms, at most 346 ms | p50 210 ms, p95 855 ms, at most 1.56 s |
| Moves applied by the authority | 199 a second (p50 4.2 ms each) | 126 a second while long work ran (p50 4.9 ms each) |
| **Checks and exports asked while they edit: waited before starting** | **60 s — none started while anyone edited** (they began when the editors stopped at 60 s) | **p50 6.0 s, at most 20.7 s** (started overdue after 2 s, one at a time) |
| A whole route's clearances, asked → answered | 78 s and 83 s | 21 s and 26 s |
| A whole route's offline working set, asked → answered | 60.6 s and 60.8 s | 5.6 s and 7.1 s, **stale**: 43 and 44 objects changed while written (the editors of those routes moving) |
| A check's snapshot / an export's decision on the authority | 46 ms / — (written on the authority) | 44 ms / 645 ms (main's changes of the route recorded first) |
| Clients still connected after (all 80 receive every change) | 80 of 80 | 80 of 80 |

Forty users moving without a pause is a saturation test, not a working
day: the authority applies about 200 moves a second (each 4–5 ms with
its broadcast and rows), so each of 40 editors waits for the others'
moves, about 200 ms. With phase 14's code the long work starts within
seconds instead of after the editing: each start holds the commands
waiting behind it once — a check's snapshot, an export's decision
(here with a commit of the route's changes) — which is the p95 and the
longest move above.

**A move while a large export is written** (`bench-offline
--during-reach`, phase 14's code in both ways: `export_worker` off is
the authority's way as before):

| | The export on the authority (as before) | On the exports' thread (phase 14) |
|---|---|---|
| A whole route, 10 km around, the 147 lines (1 576 objects editable, 17 other lines with 4 804 sections, 9.4 MB) | the move during it waited 274 ms (the whole export) | 42 moves meanwhile: p50 3.9 ms, p95 5.3 ms, at most 112 ms (its decision) |
| **A whole route, 10 km around, the country as one model** (3 328 objects editable, 8 551 read-only, 15.5 MB) | **the move during it waited 1.40 s** (the whole export) | **102 moves meanwhile: p50 6.7 ms, p95 7.9 ms, at most 714 ms** (its decision: 705 ms) |
| The export itself | 0.27 s / 1.40 s | 0.28 s / 1.44 s, the same file (tested) |
| A move idle | p50 4.0 / 6.6 ms | p50 3.8 / 6.7 ms |

Of the export on the country as one model, the decision left on the
authority is half: the working set's extent (0.23 s) and the line's own
neighbours within 10 km (0.39 s), both worked out over the whole model
(O17's known per-model cost of an extent); the writing (0.7 s) is on
the thread.

**The country as one model**, measured with it (phase 14's code):

| Measure | Value |
|---|---|
| The first export (main had no revision: its first revision recorded first, 108 785 objects) | 23.7 s; with main's code more than 7 minutes, stopped there (see below) |
| A bundle of 20 / 500 changes brought back (on the authority) | 9.7 s / 10.6 s |

**Not slower** — the same benches as phase 13, main's code against
phase 14's (the quietest rounds; the others within 3 %, the busiest
third rounds aside):

| Measure | Main's code | Phase 14's code |
|---|---|---|
| A move applied and broadcast, in the server, a network admin | p50 8.6 ms, p95 9.4 ms | p50 8.6 ms, p95 9.2 ms |
| The same, a designer of one route | p50 8.7 ms, p95 9.2 ms | p50 8.8 ms, p95 9.4 ms |
| A partial replica loaded: a third / the whole route | 0.070 / 0.121 s | 0.073 / 0.114 s |
| A move's rows in the replica | p50 18.0 ms | p50 18.1 ms |
| A replica joining again after 20 moves | 373 ms | 380 ms |
| A whole route exported (500 m, 7.7 MB; the first, then p50) | — | 0.65 s, then 0.24 s (phase 12: 0.93 / 0.25 s) |
| Bundles of 20 / 500 changes brought back | — | 0.25 / 0.54 s (phase 12: 0.29 / 0.66 s) |

**Backups and the database** (each round's database after its benches):

| Measure | Main's rounds | Phase 14's rounds |
|---|---|---|
| The database | 429–449 MB (12 000 moves logged in `bench-scale`) | 320–327 MB (3 400–4 200 moves) |
| `ohl network backup` | 7.1–7.2 s (dump 2.5–2.6 s, hashes 4.5 s), 22–24 MB | 6.2–6.7 s (dump 2.0–2.2 s, hashes 4.1–4.4 s), 19 MB |
| `ohl network restore` with its drill | 9.6–10.0 s | 8.4–9.3 s |

The database grows with the log of every move (the editors of main's
rounds made three times as many); the backup and the restore are the
same work per row in both.

Notes:

- **Found and fixed** — long work waited behind commands that never
  stopped coming: phase 13 starts a check, an export or a bundle only
  when no other job waits, and with forty users editing at once there
  always was one. Phase 14 starts long work that may start and has
  waited 2 s anyway, between two jobs, at most one such start every 2 s.
- **Found and fixed** — a big model's first revision in one transaction
  checked each blob's references by reading the rows written so far
  (the planner's statistics of nearly empty tables, see
  [PostgreSQL](postgresql.md)): the store reads the version store's
  statistics again after 2 000 blobs, then each time their number
  doubled. On the country as one model: more than 7 minutes (stopped,
  about two thirds of the rows written) → 23.7–25.4 s.
- **Found and fixed** — a line's library import read and parsed every
  file of a kind again for each of its entries (quadratic in the files
  of a kind): minutes for a line with hundreds of tower files, about a
  sixth of that now, the same report (measured locally on a real line;
  its numbers are not published). The synthetic lines carry no library
  files: their import is unchanged (51–53 s).
- **Not changed, measured**: a bundle brought back on the country as one
  model holds the authority 10 s (its branch made over the working set
  and its command applied on a model of 108 785 objects); the 147 lines
  0.25–0.54 s. The export's decision on the country as one model 0.7 s.
  Both are the per-model costs O17 lists (an index by place in the
  session, then the bundle on a thread too).
- The packages of 80 views made at once: p50 6.9 ms, p95 66 ms each on
  the server; none refused (the budget of 1 024 being made).

## Synthetic country: phase 13, security, backups and the checks' worker (2026-11-20)

Phase 13 ([ADR-0013](../adr/0013-country-server.md),
[decision log](decisions.md#2026-11-20-country-server-phase-13),
[the security review](server-security-review.md)) on the 12 000-pylon
synthetic country (seed 1; its 147 line models imported without
revisions into fresh databases of a throwaway cluster, 88 s with main's
code and 91 s with phase 13's), measured by

```bash
ohl network bench-rights --user admin --users 200 --assignments 1000 --moves 40
ohl network bench-working-set --user admin --moves 20 --idle-wait-s 0 --work DIR
ohl network serve --bind 127.0.0.1:0 --no-idle-solve --seconds 1      # "network read in"
ohl network backup --out DIR --user admin
ohl network restore DIR --user admin --database "…an empty database…"
ohl network bench-scoped --user admin --runs 2   # with moves during a check
```

`bench-fast`, Apple M-series, 10 cores, PostgreSQL 17 on 127.0.0.1.
**The machine was shared** with other agents' builds and tests (a load
average of 13 to 60 on 10 cores): main's code (0827ff8b) and phase 13's
were run in turn, three rounds each, on databases of their own; the
table gives the quietest round of each (the others' spread in
brackets).

| Measure | Main's code | Phase 13's code |
|---|---|---|
| A move applied and broadcast, in the server, a network admin | p50 9.2 ms, p95 10.1 ms (p50 16.9–18.7 ms in busier rounds) | p50 8.4 ms, p95 9.0 ms (9.0 / 9.7 ms; 20.4 ms in the busiest) |
| The same, a designer of one route | p50 9.5 ms, p95 10.1 ms | p50 8.9 ms, p95 9.8 ms |
| A partial replica loaded: a third / the whole route | 0.076 / 0.130 s | 0.074 / 0.120 s |
| A move's rows in the replica | p50 20.2 ms | p50 21.0 ms |
| A replica joining again after 20 moves | 358 ms (358–429) | 355 ms (355–447) |
| Server start (`ohl network serve`, every line read, the tile index made) | best 3.0 s (3.0–10.6 s) | best 2.8 s (2.8–10.7 s) |
| Memory of the server, idle | 1 311 MB | 1 310 MB |

Phase 13 adds per command a token bucket per client and a few counts;
the start reads the users' invitation generations once (one query).

**Backup and restore of the 147 lines** (phase 13's code, the database
308 MB on disk after the import):

| Measure | Value |
|---|---|
| `ohl network backup` (two runs) | 10.6 s and 7.0 s: `pg_dump` 2.4 / 2.0 s, the hashes of every model and the network's tables in the same snapshot 8.1 / 4.9 s; the dump 13.6 MB (custom format, compressed) |
| `ohl network restore` into an empty database (two runs) | 14.1 s and 13.8 s: `pg_restore` in one transaction 6.2 / 6.1 s, the restore drill (every model's and the network's hashes compared with the manifest's) 7.9 / 7.7 s — 147 lines the same as backed up |

**A move while a long check runs** (`bench-scoped`): a whole route's
clearances (the first line with a tower shared with another; 12 s on the
loaded machine) asked by one user while another moves a structure of
another line again and again:

| | The check on the authority (as before, `check_worker` off) | The check on its worker (phase 13) |
|---|---|---|
| Moves while the check ran | 3 | 836 |
| A move's latency, idle (sent → answered) | p50 8.1 ms | p50 7.7 ms |
| **A move's latency while the check ran** | **the first waited 12.08 s** (the whole check), then p50 12.6 ms | **p50 9.6 ms, p95 27.8 ms, at most 206 ms** (the check's snapshot taken on the authority) |
| The check | 12.1 s, its result | 12.6 s, the same result (tested) |

The snapshot (the tile index within 10 km of the route and the lines
with something there, copied) is the one part still on the authority: a
few hundred milliseconds at most here, once per check.

## Synthetic country: phase 12, the offline working set (2026-11-20)

The offline working set and phase 11's two open items — the rules of
shared towers on edits made directly on a network's main line, a
branch's base read along what differs
([ADR-0013](../adr/0013-country-server.md#offline-working-sets),
[decision log](decisions.md#2026-11-20-country-server-phase-12)), on the
12 000-pylon synthetic country (seed 1), measured by

```bash
ohl network bench-offline --user admin --rounds 3 --work DIR   # the 147 lines
ohl network bench-versions --user admin --line CH --rounds 2 --trees split,flat   # its second run opens with the first's branches
```

`bench-fast`, Apple M-series, 10 cores, PostgreSQL 17 on 127.0.0.1, the
machine shared with another agent's builds.

**An offline working set** — the whole route of the first line with a
tower shared with another line (145 structures, 1 576 objects of the
working set), its neighbours within 500 m:

| Measure | Value |
|---|---|
| The export, on the server (3 runs) | first 0.93 s, then p50 0.25 s |
| What it holds | 1 576 objects editable, 12 read-only (the line's settings and library files: the route is the whole line); 15 other lines with 3 222 sections near, in `network.neighbours` |
| The file | 7.7 MB |
| A bundle of 20 changes (20 structures moved, one revision; 25 objects changed with their tied alignment points) | made in 62 ms, 0.32 MB; brought back (checked, a branch made from the base, one command, a revision) in 0.29 s |
| A bundle of 500 changes (the route's structures moved again and again, five revisions; 177 objects changed) | made in 90 ms, 4.9 MB; brought back in 0.66 s |

A bundle's size is mostly its revisions' trees: an offline file keeps
flat trees (as every project file), each listing the file's objects
once (about 0.3 MB for this one); the objects themselves travel only
when they changed.

**Not slower** — the same benches with main's code (a7827878) and phase
12's, each on a fresh database of the same 147 lines (imported without
revisions in 58.0 s both), one after the other:

| Measure | Main's code | Phase 12's code |
|---|---|---|
| A move applied and broadcast, in the server (`bench-rights`, 2 runs, network admin) | p50 9.1 / 9.3 ms, p95 10.3 / 10.3 ms | p50 8.6 / 8.5 ms, p95 9.5 / 12.7 ms |
| The same, a designer of one route (her routes worked out for the rules of shared towers) | p50 9.6 / 9.5 ms, p95 10.6 / 10.9 ms | p50 8.9 / 8.6 ms, p95 9.7 / 10.4 ms |
| On the server: a move by a user following a working set (the rules of shared towers checked on main) / its rows per change | p50 15.0 / 10.8 ms, p95 22.0 ms | p50 15.0 / 10.6 ms, p95 21.5 ms |
| A partial replica loaded: a third / the whole route | 0.079 / 0.119 s | 0.078 / 0.125 s |
| A move's rows in the replica | p50 19.1 ms, p95 25.2 ms | p50 19.9 ms, p95 24.2 ms |
| A replica joining again after 20 moves | 358 ms | 360 ms |
| Server start (`ohl network serve` on one database of the 147 lines, in turn: 3 and 4 runs) | 2.7–2.8 s | 2.7–2.8 s |
| Memory of the server, idle | 1 309 MB | 1 310 MB |

**Opening a model with branches** — the country as one model (CH,
108 785 objects) with the branches `bench-versions` makes (two branches
over a route, merged), opened again:

| Measure | Main's code | Phase 12's code |
|---|---|---|
| Opened without branches (the bench's first run) | 1.85 s | 1.85 s |
| **Opened again with its two branches** (each a base revision of its own) | **20.8 s** (each base read whole) | **4.7 s** (each base read along what differs from the main line) |
| The first revision of the model (every object hashed and written) | 24.0 s | 23.8 s |
| A commit of one changed route (split trees) | p50 187 ms | p50 167 ms |
| A branch's merge (split trees) | 128 ms | 123 ms |

Of the 4.7 s, about 2.9 s is the main line's objects hashed once — kept
as a commit keeps them: the model's first commit after opening then
costs only what changed — and each further base costs what differs (a
few nodes and objects here) instead of 9–10 s.

Notes:

- The first export of a model after the server started asks whether the
  main line has changes not recorded (every object of the line hashed
  once, kept for its next commit): 0.93 s here, then 0.25 s.
- Found while measuring (there before phase 12): importing the country as
  one model into a network already holding five of its lines (their ids
  taken, so about 4 000 of its ids renamed) ran for more than four
  minutes before it was stopped; the other way round (the country first,
  then the five lines: 4 173 ids renamed) takes 17 s and 40 s.

## Synthetic country: one model at 12 000 and 50 000 pylons (C1, 2026-12-09)

Phase C1 of the plan for one country-wide model (roadmap O17, *One
country-wide model*, items 8 and 9): today's code measured on the
synthetic country **as one model**, at 12 000 pylons (the default) and at
50 000 (`--extent-scale 2.04`: the same density on sides twice as long);
100 000 not measured yet (below). Nothing of the model's design changed.

```bash
ohl synth country --pylons 50000 --extent-scale 2.04 --lidar-density 0 --out DIR
ohl synth measure DIR/country.ohl --edits 50
ohl network import DIR/country.ohl --line CH --no-revision --user synth   # (option gone 2026-12-10)
ohl network bench-model --line CH --user synth --log-edits 50   # new (C1)
ohl network bench --line CH --user synth --viewers 4 --moves 100 --areas 50 --work W
ohl network bench-library --user synth
ohl network bench-versions --line CH --user synth --trees split --rounds 5
ohl network bench-offline --line CH --user synth --rounds 3 --work W
ohl network backup --out W/backup --user synth
```

Release build, Apple M-series, 10 cores, 32 GB; PostgreSQL 17 with
PostGIS on the same machine (127.0.0.1, `shared_buffers` 512 MB, durable
settings). **The machine was shared**: other builds and test
runs (load 3 to 40, at times above 100); the values below are from the
quietest runs, each measure from one run, a few minutes apart; where a
run was loaded it says so. "Held" is the authority's own time for a
command (nothing else is applied meanwhile).

| Measure (target) | 12 000 pylons (108 785 objects) | 50 000 pylons (450 536 objects) | Grows |
|---|---|---|---|
| Generated / project written (one import, the whole way) | 1.5 s / 7.9 s, peak 3.3 GB | 13.1 s / 262 s, peak 10.2 GB | the import ≈ n² (33× for 4.2×) |
| Project file / line file (JSON) | 159 MB / 53 MB | 659 MB / 221 MB | linear |
| File session: open, memory after open, whole validation | 1.8 s, 1 100 MB, 0.42 s | 7.8 s, 4 458 MB, 1.95 s | linear |
| File session: a move (p50 / p95) | 260 / 265 ms | 1 075 / 1 100 ms | linear |
| Imported as one model (`--no-revision`), database | 14.1 s, 281 MB | 88 s, 1 096 MB | |
| **Server start (< 60 s)** | **2.2–2.5 s** | **11.3–12.6 s** | |
| **Memory idle (< 2 GB at 12 000)** | **1 318 MB** (12.1 kB an object, 110 kB a pylon) | **4 521 MB** | |
| **A move applied and broadcast (< 50 ms at p95)** | **held p50 253 ms, p95 268 ms** (answered the same; at a loaded moment p50 536, p95 811 ms) | **held p50 1 130 ms, p95 1 313 ms (loaded: p50 1 892, p95 2 180 ms)** | linear |
| A section's wind factor set (an edit moving nothing) | held p50 1 764 ms, p95 1 819 ms | held p50 9.5 s (loaded; p95 19 s) | |
| A circuit's description changed (a settings row: the whole way) | held p50 1 134 ms, p95 1 142 ms | held p50 13.5 s, p95 14.9 s | |
| The model read again (a command not kept) | 2.43–2.49 s | 15.3–19.3 s | |
| The plugins it names worked out | 0.6 ms | 1–11 ms | |
| History read (every log entry of the model) | 52 entries 0.4 ms; 202 entries 5 ms (loaded) | 12 entries 0.5 ms | per entry |
| Update library pins (one model, held) | 2.2 s (4.7–5.0 s loaded); its plan 0.26–0.73 s | 9.9–10.0 s; its plan 1.3 s | |
| One route's library pins in OHL-Server (2026-12-27, loaded): the plan as it is; with a release (233 / 3 121 shared uses) | held 0.26–0.42 s; 0.40–0.47 / 0.88–1.05 s | not measured | |
| One route's library pins carried out; the Libraries page | held 1.9–3.4 s; 5–159 ms | not measured | |
| The use index made again | 3.1 s (6.7 s loaded) | 15.5 s | |
| A desktop joining the whole model (its copy) | 2.4 s (6.2 s loaded) | 9.6 s | |
| The first revision (every object hashed) | 41.6 s (opened 3.8 s) | 160 s (opened 18.1 s) | |
| A commit of one changed route (145 structures), p50 / p95 | 129 / 201 ms | 191 / 296 ms | |
| A branch's merge; a merge at a shared tower | 0.40 s; 0.61 s | 1.5 s; 2.6 s | |
| An offline working set of a route exported (3 328 objects, 11.6 MB) | 0.78–1.05 s, held 0.21–0.40 s | 0.88–1.35 s, held 0.26–0.71 s (3 458 objects, 13.2 MB) | |
| A bundle of 20 / 500 changes brought back | 3.0 / 3.4 s, its decision held 0.17 s | 13.3 / 13.9 s, its decision held 0.69 s | |
| Backup (beside the server) | 6.7 s (dump 3.5 s, hashes 3.0 s), 42 MB | 29.0 s (dump 13.7 s, hashes 14.5 s), 179 MB | |

What it says:

- **Start and idle memory are met** and grow linearly: 12.1 kB an
  object at 12 000 pylons, 10.0 kB at 50 000 (110 and 90 kB a pylon), as
  item 8 of the plan estimated; start 2.2–2.5 s and 11.3–12.6 s.
- **A move is not**: since 2026-12-06 (roadmap O35, the alignment a
  section's spans are measured on) every edit that may change which
  structures the alignments hold — a structure moved, added or deleted, a
  section through other structures — makes the route views of the whole
  line again (`Line::views`, `holding_in`: 0.24 s at 12 000 pylons, 1.0 s
  at 50 000). Phase 5 measured a move p95 of 9.8 ms on the same country
  before it. The other edits keep the views (a tension, a wire type).
  Since 2026-12-10 only the views within reach of an edit are made
  again ([C1's question 1](#c1s-question-1-the-route-views-made-again-only-within-reach-of-an-edit-2026-12-10)).
- **An edit of a section goes the whole way** on this model (the line made
  again from every object and validated whole: 1.8 s at 12 000 pylons),
  also with the circuits stored as a row (`bench-model` stores them first:
  the synthetic country gives them only by the names on its sections,
  which sends every section's edit the whole way). Traced and fixed
  2026-12-10 ([below](#c1s-follow-up-a-sections-edit-in-place-the-first-revision-in-the-import-2026-12-10)):
  the bench's row was a bare list, never read, and the in-place path sent
  every section's edit on a line of circuits given by names the whole way.
- **The commands the whole way** (a settings row, Update library pins, a
  model read again after a failure) hold the authority 1.1–2.5 s at
  12 000 pylons and more than linearly beyond: a settings row 13.5 s at
  50 000 (12 times for 4.2 times the pylons), the model read again
  15–19 s; item 3 of the plan makes the settings a route's and its rows
  objects (C3).
- **The first revision** of a model imported without one hashes every
  object: 42 s at 12 000 pylons. An export asks for a revision first and
  so held the authority 26 s in a first run; imported with its revision
  (the default) the export's decision is 0.2–0.4 s.
- The history read grows with the log (no index by route yet: C6).

**100 000 pylons not measured** in this phase: making the project file
alone would take about 20 GB at its peak (3.3 → 10.2 GB from 12 000 to
50 000) and, the import being about quadratic, some 15–20 minutes;
the shared machine had no quiet hour for it. From the two sizes (linear
where they were): memory idle about 9 GB, start about 25 s, a move held
about 2.7 s; a settings row, if it keeps growing as from 12 000 to
50 000, about a minute.

## C1's follow-up: a section's edit in place, the first revision in the import (2026-12-10)

**Decision (2026-12-10):** "Unless it's very critical go ahead with
recommendations" — C1's questions 2–5 as recommended (roadmap O17, *One
country-wide model*, C1). Measured in pairs within one sitting each size
(C1's build against this one, the same generated country, a throwaway
PostgreSQL 17 cluster as in C1; the machine shared, load 6–45):

```bash
ohl synth country --pylons 50000 --extent-scale 2.04 --lidar-density 0 --out DIR
ohl network import DIR/country.ohl --line CH --user synth          # its revision in the import
ohl network bench-offline --line CH --user synth --rounds 3 --work W   # the first export after it
ohl network bench-model --line CH --user synth --rounds 3 --log-edits 10
```

**Question 2 — a section's edit went the whole way.** Two causes, both
plain bugs:

- The in-place path (`ohl_session::in_place`) sent **every** command
  touching a section the whole way on a line whose circuits are given by
  the names on its sections (files of before circuits were objects, and
  the synthetic country): reading such a line adopts one circuit per name,
  so a name added or dropped changes the line's circuits. Now only a
  section added, deleted, put in another place or given another circuit
  name goes the whole way; an edit keeping its name and place (a wind
  factor, a tension, its points) leaves the adopted circuits as they are
  and goes in place — the same line, tested against the whole way
  (`a_section_edit_goes_in_place_on_circuits_by_name`, and the random
  commands of `in_place_equals_the_whole_way_on_a_small_country`).
- `bench-model` stored the circuits row as a bare list; a settings row is
  read only as `{"circuits": […]}`, so the row was kept and never read, and
  the line still had its circuits by names. The bench writes the row's
  form now, and a settings row of another form is refused.

| A section's wind factor set (held by the authority) | 12 000 pylons | 50 000 pylons |
|---|---|---|
| Before (C1's build) p50 / p95 | 1 809 / 2 409 ms | 8 191 / 8 474 ms |
| After, the circuits as a row p50 / p95 | **5.4 / 5.8 ms** | **9.8 / 10.7 ms** |
| After, the circuits by names only (the model as it came) p50 | 2.9 ms | 10.3 ms |
| As the writer, through the store, p50 (the first edit: the wind sides made, 0.4 s / 1.8 s) | 2.7 ms (before 1 976 ms) | 6.7 ms (before 8 030 ms) |

Unchanged by this (the same model, either build): open 2.0 s / 8.6–8.8
s, start 2.3–3.4 s / 10.8–11.0 s, a move held p50 256–312 ms / 1.12–1.13 s
(question 1, not built), a circuit's description changed 1.1–1.8 s /
5.7–6.4 s, the model read again 2.6–4.0 s / 12.2–13.8 s (the spread is
the machine's load; question 3 leaves these to C3 and C10). A model with
the offline bench's branches opens in 4.8–6.0 s / 22.6 s (C1: "opened with
branches").

**Question 4 — the first revision in the import's transaction.** `ohl
network import` makes the revision "imported from FILE" before its
transaction is committed (the model comes in with its revision or not at
all) and always (`--no-revision` is gone): no model of a network is
without a revision, so an export or a commit never records every object
on the authority. The revision's blobs are asked for and written 2 000
at a time (`Store::missing_blobs`, `Store::put_blobs`: two statements a
batch on PostgreSQL instead of three per blob; the same rows, the same
revision id, the same database size).

| | 12 000 pylons | 50 000 pylons |
|---|---|---|
| Import without a revision (C1's `--no-revision`) | 13.9 s, 281 MB | 88 s, 1 096 MB |
| Import with its revision, before (after the transaction, a blob at a time): its revision | 47.9 s: 32.6 s, peak 1.9 GB | 234 s: 144 s, peak 7.0 GB |
| Import with its revision, **after** (in the transaction, in batches): its revision | **21.0 s: 6.8 s**, peak 1.9 GB | **125 s: 34.7 s**, peak 6.2 GB |
| Database with its revision | 357 MB | 1 438 MB |
| The authority's first command after: an offline working set's export, its decision held — before (imported without a revision: the revision made on the authority) | 26.0 s | 123.8 s |
| — after (imported with its revision) | **1.33 s** (then 0.22–0.23 s) | **5.2 s** (then 0.26 s) |

What remains of the first export's decision after the import (1.3 s, 5.2
s) is not a revision: it is the first time a server's session hashes
every object of the model in memory, to know whether main has changes to
record (`has_uncommitted` → the split tree's index, made once per start).
At 50 000 pylons it still holds the authority more than 2 s — a new
question (C1's question 6, in the roadmap).

**Question 5 — 100 000 pylons** waits: it is measured once questions 1
and 2 are built (question 1 is not approved yet).

## C1's question 6: the split tree's index made when a model is opened (2026-12-10)

**Decision (2026-12-10):** "Unless it's very critical go ahead with
recommendations" — C1's question 6 as recommended (roadmap O17, *One
country-wide model*, C1): a server makes the split tree's index of each
model's main line when it opens the model (and when it reads it again),
hashing the objects on the start's own threads (`Session::index_trees`,
up to 8 threads; in chunks once a line has 1 024 objects or more; the
same index as made one object after the other, tested), so no command
holds the authority for it. The desktop is unchanged (its project files
are not split).

Measured in pairs within one sitting each size (the build before against
this one, the same generated country imported four times, order before,
after, after, before; `bench-offline` as in C1's follow-up, the machine
shared, load 9–27):

| | 12 000 pylons | 50 000 pylons |
|---|---|---|
| The first export's decision after a start (held by the authority), before | 1.31–1.32 s | 5.30–5.64 s |
| — after (the index made at opening) | **0.30 s** (then 0.21–0.22 s, as before) | **0.70–0.72 s** |
| The server's start (open, index, ready), before | 2.37–2.40 s | 10.5–11.7 s |
| — after | 3.12–3.37 s | 13.9–15.4 s |
| Peak memory of the bench (server and client in one process), before / after | 2.28–2.31 / 2.31 GB | 7.4–8.9 / 8.0–8.6 GB (the spread is the machine's) |

The first export after a start now costs what any other does (its first
one still plans the working set's extent anew); the start stays far
below its target of 60 s.

## C2: routes in place of lines (2026-12-10)

**Decision (2026-12-10):** "Unless it's very critical go ahead with
recommendations" — C2 of the one country-wide model built (roadmap O17;
[decision log](decisions.md#2026-12-10-c2-routes-in-place-of-lines-o17)).
What it costs, measured in pairs within one sitting each size: the build
of C1's question 6 (before) against C2's (after, the databases brought to
network schema 9 first: 1.0 s at either size), the same generated country
imported four times, order before, after, after, before; the machine
shared, load 6–18:

```bash
ohl network migrate --user synth --i-have-a-backup
ohl network bench-model --line CH --user synth --rounds 3 --routes
```

| | 12 000 pylons (147 routes) | 50 000 pylons (587 routes) |
|---|---|---|
| Sections on several routes (the section rule decides them) | 12 294 of 50 936 | 48 141 of 210 654 |
| A move held p50, network admin: before / after | 264–265 / 268–282 ms | 1 111–1 125 / 1 122–1 130 ms |
| A wind factor held p50, network admin: before / after | 4.4–4.6 / 4.2–4.3 ms | 8.6–12.1 / 10.3–13.4 ms |
| A move held p50, a designer of every route (one assignment each) | 262–264 ms | 1 116–1 121 ms |
| A wind factor held p50, the same designer | 4.1–4.9 ms | 11.1–12.8 ms |
| Every route protected: a move / a wind factor held p50 by its route admin | 265–266 / 4.5 ms | 1 118–1 144 / 11.4–14.1 ms |
| The designer's move on a protected route | refused | refused |
| The route assignments made / every route protected (rights commands) | 0.18–0.19 / 0.15–0.17 s | 0.76–0.85 / 0.92–1.02 s |
| The server's start: before / after | 5.1–5.2 / 5.1–5.2 s | 24.5–28.3 / 23.9–24.2 s |

C2 costs nothing measurable: the section rule (each route of a section on
several decided) and the guard of built and protected routes (the routes
of what a command changed, before and after it) stay within the
machine's spread. A move still holds the authority 0.26 s and 1.1 s: the
route views made again whole (C1's question 1, an engine change, still
asked). The start is that of a model with the offline bench's branches
(as in C1's follow-up). Built since: [C1's question 1](#c1s-question-1-the-route-views-made-again-only-within-reach-of-an-edit-2026-12-10).

## C1's question 1: the route views made again only within reach of an edit (2026-12-10)

**Decision (2026-12-10):** "Yes go ahead but we'll put the structure part
on hold after that to focus on the line design for a bit" — C1's question
1 as recommended (roadmap O17, *One country-wide model*, C1; an engine
change). After an edit, `ohl_line::solve::Sides::update` makes again only
the views of the alignments the edit can change, each alignment's view
made on its own (`Line::alignment_views_at`), instead of the whole line's
(`Line::views`); the sections through structures whose alignments changed
are measured again. The desktop and the server share it. Which alignments
an edit can reach:

- a structure moved, added or deleted: the alignments that held it
  before, those of the points tied to it, every alignment of its routes
  if it gives them, else those with a segment within 5 m of it (a grid of
  1 km cells); then, through its spans, those a span reaches along;
- a section through other structures: the alignments that held its
  structures before and after;
- an alignment point: the alignments through it and every alignment of
  their routes; an alignment given another route: those of both routes;
- an alignment added, deleted or put in another place, or more than half
  of the alignments within reach (and more than 64): the whole line's, as
  before.

The views are the same as the whole remake, bit for bit: random edits
(moves, inserts, deletes, sections through other structures, alignment
points moved and tied, alignments given another route, on the examples,
a line with branches and shared towers, and the synthetic country of 400
pylons) compare the views and the alignment each section is measured on
with those made from scratch after every step
(`kept_route_views_equal_the_whole_remake_on_random_edits`,
`kept_route_views_equal_the_whole_remake_on_a_country`); a session's own
checks compare them after every edit in the tests. Every existing test
and validation case is unchanged. Two parts of the views got faster on
the way for the whole line too (the same views): the structures near an
alignment looked for along its segments in steps of 50 m, and the spans
over a structure read through the spans at each structure.

```bash
# the engine alone: a move's update of the wind sides, the views it made again
OHL_BENCH_PYLONS=12000 cargo test --profile bench-fast -p ohl-synth kept_views_benchmark -- --ignored --nocapture
# the desktop's file session, and the server, as in C1
ohl synth measure DIR/country.ohl --edits 50
ohl network bench-model --line CH --user synth --rounds 3
```

The engine alone (`kept_views_benchmark`, bench-fast, 400 moves of 1 m
and back over the country; the machine shared, load 16–38):

| | 12 000 pylons (147 alignments) | 50 000 pylons (587 alignments) |
|---|---|---|
| The whole line's views (before, on every move) | 0.50–0.55 s → 0.36 s | 1.9–2.4 s → 1.23 s |
| A move's wind sides brought up to date, p50 / p95 / max | **2.4 / 10.1 / 39 ms** | **2.4 / 8.3 / 47 ms** |

The slowest moves make again one to ten views of long alignments (up to
160 structures on one): a view is made whole, not in part.

Measured in pairs within one sitting each (the build of C2 against this
one, the same generated country, order before, after, after, before; a
throwaway PostgreSQL 17 cluster as in C1). The machine was shared with
other builds and runs (load 7–76): each cell gives the range of the
sittings, the loaded ones apart. The first sitting of each size ran the
change before its views got faster (the same views); the others the
build as committed.

| A move (1 m and back) | 12 000 pylons | 50 000 pylons |
|---|---|---|
| Desktop file session, p50 / p95, before | 290–296 / 360–363 ms (loaded: 324–672 / 611–885) | 1 096–1 227 / 1 108–1 543 ms (loaded: 1 145–2 557 / 1 530–3 041) |
| — after | **4–6 / 9–12 ms** | **11–13 / 21–22 ms** (loaded: p95 54–84) |
| An undo / a redo p50, before → after | 254–321 → 3–4 ms / 256–417 → 3 ms | 1.1–2.4 s → 3–4 ms / 1.2–4.9 s → 3–4 ms |
| Held by the server's authority, p50 / p95, before | 263–272 / 279–567 ms (loaded: 329–360 / 440–759) | 1 136–1 350 / 1 262–2 488 ms |
| — after | **12–25 / 30–53 ms** (loaded: p95 145) | **16 / 42–43 ms** (the first sitting, loaded: 23–34 / 57–216) |

Unchanged by it, within the machine's spread (before → after, the
quietest sittings): a wind factor held 4.2–5.1 → 4.0–4.7 ms at 12 000
pylons, 12.0–12.8 → 9.4–10.7 ms at 50 000; a circuit's description (the
whole way) 1.17–1.27 → 1.15–1.20 s, 5.8–7.7 → 5.8–5.9 s; the server's
open 1.9–2.1 s either way, 8.7–9.8 → 8.9–10.3 s; its start 3.0–3.3 →
3.1–3.2 s (a loaded run 4.5 s), 14.5–17.7 → 15.2–17.1 s (loaded runs
up to 30 and 21 s); the model read again 3.3–3.7 → 3.3–3.5 s,
19.5–25.6 → 16.6–27.2 s (loaded). The desktop's open
2.2–2.3 → 2.0–2.2 s at 12 000 pylons; at 50 000, three pairs in a row,
8.95–9.29 → 9.36–9.99 s, its whole validation (which this change does
not touch) 2.0–2.1 → 2.0–2.9 s in the same runs: what it adds at the open
is the structures' places (one entry a structure), the views being those
the open makes anyway. The first move after a command the whole way
still holds the authority 0.28–0.38 s at 12 000 pylons (1.2–1.8 s at
50 000): the wind sides are made whole again after such a command (C1's
question 7, in the roadmap). The server's p95 is that of 20 moves (the
second slowest); the server holds 6–12 ms beyond the engine's update
(the log, the store, the broadcast). At 50 000 pylons the desktop's
move is still mostly the views of long alignments made again (a
profile: about 60 % of the line's upkeep).

**Question 5 — 100 000 pylons** is not measured yet: the machine was
not quiet enough (other runs of 2.7–4.9 GB beside, load 10–76 through
the afternoon; the project file alone would peak near 20 GB); it waits
for a quiet hour.

## Working on chosen routes, phase W (2026-12-10)

**Decision (2026-12-10):** "Unless it's very critical go ahead with
recommendations" — *Versions per route* item 14 built (roadmap O17;
[decision log](decisions.md#2026-12-10-built-working-on-chosen-routes-phase-w-o17);
[Working on chosen routes](../user-guide/working-on.md)). Measured in
OHL-Design's own code (release build), the synthetic country opened as
one model, one route of median size with a section shared with another
route chosen against every route, in pairs within one sitting (order
every, one, one, every); the machine shared, load 10–20:

```bash
OHL_BENCH_FILE=DIR/country.ohl OHL_BENCH_PYLONS=12000 [OHL_BENCH_CALC=0|one] \
  [OHL_BENCH_VIEWS=0] [OHL_BENCH_REPS=n] cargo test --release -p ohl-app \
  working_on_benchmark -- --ignored --nocapture
```

(the country written there first when the file is missing, at the
density of 12 000 pylons; each figure the median of `REPS` runs).

**300 pylons** (1 378 sections, 4 routes; route of 97 structures, 470
sections, 405 jumpers; every calculation on both sides, 5 runs each):

| | every route | one route |
|---|---|---|
| tables' rows (structures, sections, strings, jumpers) | 4.0–4.1, 10.4–10.9, 27.6–28.6, 8.3–8.7 ms | the same (rows of 97, 470, 1 530, 405; 203, 908, 2 633, 780 left out) |
| 3D view made again: structures / wires | 1.6–2.0 ms / 1.94 s | 1.7 ms (faded), 1.2–1.3 ms hidden / 1.92 s |
| wire clearances (one rule, phase to phase 3 m, the first weather case) | 3.3–3.6 s, 112 findings | 1.2–1.4 s, 57 findings, 20 sections of another route read as targets |
| structure loads (one load case, level 2) | 0.45 s (300 structures) | 0.19–0.20 s on a part of 103 structures and 480 sections, made in 13–14 ms |

The route's 57 findings and 1 080 load rows equal the whole line's for its
objects, to the bit (the benchmark's own test).

**12 000 pylons** (50 936 sections, 147 routes; route of 92 structures,
604 sections, 474 jumpers; one run each; the calculations on the one
route only — on the whole line they ran more than an hour and were
stopped):

| | every route | one route |
|---|---|---|
| opening the model (it solves the line in the first case) | 417–476 s | — |
| which objects are on the routes (`Model::scope`) | — | 1.7–5.0 ms |
| tables' rows: structures | 0.28–0.43 s (12 000) | 0.22–0.55 s (92; 11 908 left out) |
| sections | 13.3–25.0 s (50 936) | 8.5–14.6 s (604) |
| strings | 125–146 s (153 046) | 7.9–16.4 s (1 677) |
| jumpers | 21.5–21.8 s (43 041) | 0.35–0.55 s (474) |
| wire clearances | not measured (more than an hour) | 20–33 s, 72 findings, 176 sections of 10 other routes read as targets |
| structure loads (level 2) | not measured | 0.42–0.50 s on a part of 105 structures and 661 sections, made in 0.25–0.32 s |

What it shows:

- **The calculations** gain most: a route's wire clearances and loads in
  seconds where the whole country takes more than an hour, the targets
  read from the other routes included.
- **The tables** of other routes' structures, strings, sections and
  jumpers are no longer made at all (the rows left out counted from their
  objects): the jumpers 40–60 times quicker. The sections and strings
  stay at 8–16 s on one route: each row looks things up over the whole
  line (a section its solved shapes, a string whether it is a dead end) —
  as before phase W, now on fewer rows; open question 27, [built
  since](#phase-ws-question-27-the-lists-and-views-looked-up-once-per-line-version-2026-12-10).
- **The 3D view's wires** are made again in about 2 s at 300 pylons
  whatever is chosen: the wires' styles (each section's direction along
  its route) are worked out over the whole line each time; hiding the
  other routes saves their primitives (7 940 → 3 010), not that. At
  12 000 pylons the views were left out of the measurement (minutes
  each); open question 27, [built since](#phase-ws-question-27-the-lists-and-views-looked-up-once-per-line-version-2026-12-10).
- Opening a country as one desktop model solves the whole line once (the
  jumpers' rod solve dominates): 7–8 minutes at 12 000 pylons, the same
  with any choice — the network's working sets are the way to work on a
  country (phase 12); noted for C10.

## Parameters per route, C3 part 1 (2026-12-10)

Each route may carry its own parameters (roadmap O17, C3;
[theory](../theory/route-parameters.md)); a line whose sections take
several sets is solved once per set governing a section. Measured on the
synthetic country (`route_parameters_on_a_country` in `ohl-synth`,
build profile `bench-fast`), every other route given a set of its own
(the strings' stiffness a quarter of the line's), against the same
country with one set; each step from scratch (the memos and the
jumpers' cut lengths forgotten before it, so no step finds what an
earlier one worked out); the machine shared, load 7–16:

```bash
OHL_BENCH_PYLONS=12000 cargo test --profile bench-fast -p ohl-synth \
  route_parameters_on_a_country -- --nocapture
```

| Pylons (routes, sections) | Sections under several sets | The sets found | Whole solve, one set | One set on every route | Two sets | A tower moved, one set | Two sets |
|---|---|---|---|---|---|---|---|
| 300 (4, 1 378) | 98 | 6.7 ms | 6.6 s | 6.6 s | 13.1 s | 0.46 s | 0.85 s |
| 12 000 (147, 50 936) | 8 909 | 312 ms | 223 s | 221 s | 442 s | 4.6 s | 6.9 s |

- **One set on every route** costs what the line costs: the routes'
  sets equal, the line is solved once (the sets found: one).
- **Two sets** cost two whole solves (each set's solve solves every
  section, the results of the sections it does not govern set aside),
  a move about one and a half to two times one set's (each set's solve
  brought up to date; the sets found again at each edit: 312 ms at
  12 000 pylons). Every result equals the line solved with each
  section's set, bit for bit (the test's oracle).
- A line whose routes carry no set of their own is solved as before
  (one test of its routes).
- Each set solved only on the part of the line it governs (C3's
  question 11): built in
  [part 2b](#parameters-per-route-each-set-on-its-part-c3-part-2b-2026-12-10).

## Parameters per route, each set on its part, C3 part 2b (2026-12-10)

Question 11 of C3 (roadmap O17;
[theory](../theory/route-parameters.md#each-set-solved-on-its-part-of-the-line),
[decision log](decisions.md#2026-12-10-built-c3-part-2b-the-envelope-each-set-on-its-part-the-check-windows-settings-o17)):
each set is solved only on its part of the line (the sections it governs,
those solved together with them, what solving them reads), no longer on
the whole line. Measured on the same synthetic country as
[part 1](#parameters-per-route-c3-part-1-2026-12-10) (every other route
the strings' stiffness a quarter of the line's; each step from scratch;
`bench-fast`); above 12 000 pylons the country's extent grows with the
square root of the pylons, so its density stays that of 12 000, and the
whole solve per set (the oracle) is left out (`OHL_BENCH_ORACLE=0`):

```bash
OHL_BENCH_PYLONS=12000 cargo test --profile bench-fast -p ohl-synth \
  route_parameters_on_a_country -- --nocapture
OHL_BENCH_PYLONS=50000 OHL_BENCH_ORACLE=0 cargo test --profile bench-fast \
  -p ohl-synth route_parameters_on_a_country -- --nocapture
```

| Pylons (routes, sections) | Under several sets | The sets found | The parts (sections) | Whole solve, one set | One set on every route | Two sets | A tower moved, one set | Two sets |
|---|---|---|---|---|---|---|---|---|
| 12 000 (147, 50 936) | 8 909 | 331 ms | 1.8 s (33 170 + 20 632) | 434 s | 302 s | 261 s | 4.6 s | 6.9 s |
| 50 000 (587, 210 654) | 33 877 | 4.3 s | 28.8 s (128 591 + 92 803) | 1 523 s | — | 1 743 s | 18.1 s | 28.1 s |

The machine was shared with other builds and tests (load 6–26 during the
12 000-pylon run, 12–31 during the 50 000-pylon run), so the times of
the whole solves vary by half from one step to the next (the same work,
one set on every route, 302 s against 434 s): the load-independent measure
is the sections solved.

- **Two sets** now solve 53 802 sections at 12 000 pylons, 1.06 times the
  line's 50 936 (part 1: two whole solves, 101 872), and 221 394 at
  50 000 pylons, 1.05 times the line's 210 654; their time is about one
  set's (at 50 000 pylons 1 743 s against 1 523 s, the parts' time
  included). Every result equals the whole line under each section's set,
  bit for bit (the oracle at 12 000 pylons, and the random assignments of
  `route_parameter_parts_solve_as_the_whole_line`: the strings' stiffness,
  the jumpers' pull, a jumper with a cut length; one case, cases of their
  own, a broken wire, the live solve after a move).
- **The parts** are found once per solve and again at each edit in the
  live solve, as are the sets: 1.8 s and 0.33 s at 12 000 pylons, 28.8 s
  and 4.3 s at 50 000, growing faster than the line (16 and 13 times for
  4 times the pylons). A move with two sets costs what it cost in part 1
  at 12 000 pylons (6.9 s against 4.6 s with one set), 28.1 s against
  18.1 s at 50 000: the parts' time takes what the smaller solves save.
  Open: keeping the sets and the parts between edits where no route, set
  or coupling changed, and finding what grows faster than the line.
  (Measured again on a quiet machine in [part
  2c](#c3-part-2c-a-command-not-kept-the-sets-and-parts-kept-2026-12-11):
  2.0 s at 12 000 pylons and 9.2 s at 50 000, the sets 1.4 s — the 28.8 s
  and 4.3 s here were the machine's load.)
- **One set on every route**, and a line whose routes carry no set, are
  solved as before (the sets found: one; no part).

## Phase W's question 27: the lists and views looked up once per line version (2026-12-10)

**Decision (2026-12-10):** "Unless it's very critical go ahead with
recommendations" — question 27 of *Versions per route* item 14 as
recommended (roadmap O17;
[decision log](decisions.md#2026-12-10-decided-and-built-phase-ws-question-27-and-c1s-question-7-o17)).
On a country-size line each table row and each wire looked things up over
the whole line. Profiled (the benchmark of
[phase W](#working-on-chosen-routes-phase-w-2026-12-10) under `sample`),
the time went to:

- **the tables**: a row finding its section, jumper or structure by
  searching the line's lists; a string asking whether it is a dead end
  (every section's ends searched); a section's row finding its solved
  shapes in each case; with routes chosen, a conductor path's row
  working out the line's circuits again, a spacer's and an alignment
  point's row searching for their objects;
- **the 3D view's wires, the plan and the profile**: the wires' styles
  (each section's direction along its route, `electrical::directions`)
  made in each view and for each change, the route views made again for
  each conductor path, the sections searched per id.

Now each of them is looked up once: the line's own lookups
(`ohl_line::lookups::indexed`, a public interface since C1: an object by
its id, the sections at a wire point, a jumper's section and bundle, the
route views) opened around the making of the rows and the wires; the
sections' ends gathered once for the strings' dead ends; each case's
solved shapes by section; the conductor paths, spacers and alignment
points on the routes chosen gathered once per table; the wires' styles
kept per version of the line (`Model::wire_styles`), one making shared by
the 3D view, the plan and the profile. The app's own code; the core
unchanged.

**The same results.** Tests make every table (rows, their order, what
each selects, the defaults shown, the rows left out) and the 3D view's
wires and styles both ways — with the lookups, and searching the line as
before — on the example line (every route, the main line, the branch;
each section's own case; after a colour edit) and on a generated country
of 300 pylons (every route, one, two), and find them equal, bit for bit.
The benchmark adds a digest of each table's rows and each view's
primitives: the old and the new build's are equal in every run below.

Measured in pairs within one sitting (the `bench-fast` build: release without
link-time optimisation; the benchmark of phase W with
`OHL_BENCH_CALC=0`; one route of median size against every route; the
machine shared, load given). **2 000 pylons** (order new, old, new, old;
3 runs each; load 7–32):

| | before | after |
|---|---|---|
| tables, every route: jumpers, sections, strings, structures | 172–210, 179–213, 729–942, 30–31 ms | 16–18, 30–34, 45–49, 7–8 ms |
| tables, one route | 27–38, 104–131, 120–147, 27–28 ms | 8–9, 17–18, 14–15, 4–5 ms |
| the wires' styles | 77–99 s | 0.33 s |
| 3D view's wires made again, every route / one route, the others hidden | 77–102 s / 79–99 s | 0.7–1.1 s / 61–62 ms |
| the plan's first frame / the next | 78–99 s / 12–15 ms | 0.36–0.39 s / 14–15 ms |
| opening the model | 55–83 s | 58–83 s |

(the second new run's figures 2–4 times these under load 30.)

**12 000 pylons** (50 936 sections, 147 routes, the route of 92
structures; order new, old, new; one run each; before: the views left
out, they took minutes each at 2 000 already):

| | before | after |
|---|---|---|
| opening the model | 494 s | 260–460 s |
| tables, every route: jumpers (43 041 rows) | 16.4–17.1 s | 123–164 ms |
| sections (50 936) | 20.1–21.0 s | 233–295 ms |
| strings (153 046) | 81–106 s | 330–487 ms |
| structures (12 000) | 0.23–0.27 s | 52–87 ms |
| tables, one route: jumpers (474), sections (604), strings (1 677), structures (92) | 0.24–0.31, 7.8–11.3, 8.3–11.2, 0.19–0.22 s | 61–71, 125–141, 90–108, 36–42 ms |
| the wires' styles | not measured | 25–31 s |
| 3D view's wires: the first making (the styles made) / again, every route | not measured | 30–36 s / 4.5–5.8 s |
| 3D view's wires, one route, the others faded / hidden | not measured | 4.5–5.7 s / 0.16–0.18 s |
| the plan's first frame / the next (styles shared with the 3D view) | not measured | 0.14–0.34 s / 89–100 ms |

(the first new run before the plan shared the 3D view's styles: its
first frame 25–31 s, the styles made again.)

What it shows:

- **The tables** stay under a second on every route of 12 000 pylons and
  around a tenth on one route: the target (one route under a second,
  every route under five) met, and the rows the same.
- **The wires' styles** are what is left in the views: 25–31 s at 12 000
  pylons (0.33 s at 2 000), all of it in the core's
  `electrical::circuits` and `directions` (the sections searched for each
  section id, every jumper gone through for each conductor path: growing
  with the square of the line). They are now made once per version of
  the line and shared by the three views; each edit still makes them
  again. Indexing them in the core is new question 29.
- **Opening** a country as one model is the core's solve of the first
  weather case (sampled at 2 000 pylons: the app's own part 0.3 s; about
  three quarters in the jumpers' cut length, `stiff_length_for_sag`,
  solving the jumper's rod for each length tried — a dense LU per Newton
  step and a dense eigenvalue check of stability). New question 28.

## C1's question 7: the wind sides kept through a command the whole way (2026-12-10)

**Decision (2026-12-10):** "Unless it's very critical go ahead with
recommendations" — C1's question 7 as recommended (roadmap O17, *One
country-wide model*, C1; the session's code only). A command the whole
way (a settings row, Update library pins, a batch with either) dropped
the wind sides, and the next edit made them whole (`Sides::of`). Now the
session keeps them when the command changed no route, alignment,
alignment point, structure or section, and otherwise makes them again
itself, inside the command's own time. The random-edit tests of the
session take settings rows, Update library pins and a settings row
batched with another command, and compare the sides kept with a whole
remake after every step (kept through 55 commands, made again in 39, in
one run).

Measured in pairs within one sitting (`whole_way_then_a_move_benchmark`
in `ohl-synth`, `bench-fast`; the synthetic country opened in a session;
each round a settings row, a move, a settings row with a move batched,
a move; 5 rounds; order new, old, new, old):

```bash
OHL_BENCH_PYLONS=12000 cargo test --release -p ohl-synth \
  whole_way_then_a_move_benchmark -- --ignored --nocapture
```

**12 000 pylons** (5 rounds in each of 4 runs; load 8–33):

| | before | after |
|---|---|---|
| a settings row | 1.12–1.31 s | 1.06–1.16 s |
| the first move after it | 390–452 ms | 135–208 ms |
| a settings row with a move, batched | 1.61–1.97 s | 1.77–2.14 s |
| the first move after the batch | 384–473 ms | 135–161 ms |

The move after a settings row no longer makes the wind sides whole: the
0.25–0.3 s it saves is the whole remake's (C1's question 1). A batch with
a move makes them again inside its own time (about 0.1 s more, within
the spread of the runs); the move after it is then quick too. What the
move still takes here (0.14 s) is the session's own apply of a move on
this country, the same after any command; the sides' update in it is
milliseconds. At the end of each run the sides and views kept are compared
with those worked out again (`check_kept`): equal.

## C3 part 2a: the settings rows as objects (2026-12-10)

The systems, circuits, structure groups and circuit starts kept one
object per item (session schema 7; roadmap O17, C3,
[decision log](decisions.md#2026-12-10-built-c3-part-2a-the-settings-rows-as-objects-questions-12-and-13-o17)),
measured as C1 measured the row ([one model at 12 000 and 50 000
pylons](#synthetic-country-one-model-at-12-000-and-50-000-pylons-c1-2026-12-09)):
`ohl network bench-model --line CH --user synth --rounds 3`, build
profile `bench-fast`, the program before (the merge of phase W's
question 27) and after, each on a model it imported itself from its own
synthetic country (`ohl synth country --pylons N --lidar-density 0`,
`--extent-scale 2.04` for 50 000), runs alternated, a throwaway
PostgreSQL 17 cluster; the machine shared, load 14–53. The bench puts the
circuits' settings row with one circuit's description changed and back
(as the settings windows and older clients put it); after, it is turned
into the one circuit object that differs.

| Held by the authority (p50, p95) | 12 000 pylons, before | after | 50 000 pylons, before | after |
|---|---|---|---|---|
| A circuit's description changed (the row put) | 1 362–2 544 ms, 1 509–2 911 ms | 33–57 ms, 38–91 ms | 6 507–7 735 ms, 7 667–7 774 ms | 295–309 ms, 314–325 ms |
| A structure moved | 77–100 ms, 310–347 ms | 29–37 ms, 72–87 ms | 47–52 ms, 92–132 ms | 51–58 ms, 97–112 ms |
| A section's wind factor | 5–61 ms, 73–85 ms | 7–9 ms, 15–18 ms | 30–33 ms, 35–68 ms | 28–36 ms, 31–40 ms |
| The model read again (a command not kept) | 4.1–7.5 s | 4.0–6.9 s | 18.8–20.4 s | 20.3–22.1 s |

- **The circuits' row**: 20–75 times faster, under the 2 s target at both
  sizes. What is left grows with the line (the row compared item by
  item with the objects, the circuits read again from their objects and
  those named only on sections added, `Line::adopt_circuits`, over every
  section); not profiled further. The first put of a model whose list is
  still a row turns it into objects, once, the whole way (as before).
- **A structure moved** at 12 000: its p95 falls from 310–347 ms to
  72–87 ms, the first move after the row no longer following a command
  the whole way.
- **The model read again** is unchanged (question 17: put back from the
  unit's journal instead), as is Update library pins (not measured here;
  2.2 s and 10 s in C1).

## C3 part 2c: a command not kept, the sets and parts kept (2026-12-11)

Questions 17 and 19 of C3 (roadmap O17;
[decision log](decisions.md#2026-12-11-built-c3-part-2c-a-command-not-kept-put-back-the-fields-envelope-the-sets-and-parts-kept-o17);
built, in active development, not approved yet).

**A command not kept** (question 17), measured as [part
2a](#c3-part-2a-the-settings-rows-as-objects-2026-12-10) measured the
model read again: `ohl network bench-model --line CH --user synth
--rounds 3`, build profile `bench-fast`, on a model imported from the
synthetic country (`ohl synth country --pylons N --lidar-density 0`,
`--extent-scale 2.04` for 50 000), two runs, a throwaway PostgreSQL 17
cluster. The bench now makes the commit of six commands fail (three
structures moved, three wind factors set; `Probe::FailNextCommit`), takes
the time the authority held for each, and compares the model kept with
the model read again from the database (`Probe::Compare`: the objects,
the line, what the session keeps made again, the uses and the places).

| Held by the authority | 12 000 pylons | 50 000 pylons |
|---|---|---|
| A command not kept, put back (p50, max) | 5.8–5.9 ms, 9.6–10.0 ms | 35.0–35.5 ms, 35.2–39.5 ms |
| The model read again (as before after every command not kept) | 3.2 s | 14.6 s |
| A structure moved (p50, p95) | 10–11 ms, 30–31 ms | 16–17 ms, 40–41 ms |

Every command not kept was put back from its journal (none read again),
and the model compared the same as read again in both runs (the
comparison itself, a reading of the whole model, 4.2 s at 12 000
pylons, 19.5–19.8 s at 50 000). The model is read again only after a command
the whole way or one that wrote a line's spatial index; Update library
pins is not taken in place yet (question 20; 2.2 s and 10 s in C1).
The machine was otherwise quiet (load 2–10).

**The sets and parts kept** (question 19), on the synthetic country of
[part 2b](#parameters-per-route-each-set-on-its-part-c3-part-2b-2026-12-10)
(every other route the strings' stiffness a quarter of the line's),
`route_parameter_parts_found_at_scale` (now timing what is kept too) and
`route_parameters_on_a_country` with `OHL_BENCH_ORACLE=0`, `bench-fast`:

```bash
OHL_BENCH_PYLONS=50000 OHL_BENCH_ROUNDS=3 cargo test --profile bench-fast \
  -p ohl-synth route_parameter_parts_found_at_scale -- --nocapture
```

| Pylons (sections) | The sets found | The parts' index | Each part | The fingerprint | Found and kept | Taken as kept (an edit) | A tower moved, one set | Two sets |
|---|---|---|---|---|---|---|---|---|
| 12 000 (50 936) | 0.31 s | 0.26 s | 1.0 + 0.42 s | 0.09 s | 2.3 s | 1.7 s | 4.3 s | 6.8 s |
| 50 000 (210 654) | 1.5–1.6 s | 1.3–1.4 s | 4.1–4.3 + 2.1–2.2 s | 0.39 s | 10.6–10.9 s | 7.8 s | 17.9 s | 28.9 s |

- **Nothing grows faster than the line.** On a quiet machine the parts
  take 2.0 s at 12 000 pylons and 9.3 s at 50 000 (4.6 times for 4.2
  times the pylons), and the program of part 2b the same (2.0 s and
  9.2 s, measured again the same way): part 2b's 28.8 s at 50 000 was the
  machine's load (12–31 then), not the method. Profiled at 50 000 pylons
  all the same, three searches over every item were replaced, the same
  answers (tested): each section's alignments within 500 m through the
  2 km cells their bounds cover, each spacer's sections by a map, and the
  alignments near a structure only where one names no routes — no
  measurable change at the synthetic country's 587 alignments; they keep
  those searches from growing with the number of alignments.
- **Kept between edits**: the sets and each set's exact sections are
  found again only when a fingerprint of what they are made of changes
  (the line's parameters, the routes, the structures' routes and wire
  sets, the sections' points, the jumpers and spacers; 0.09 s at 12 000
  pylons, 0.39 s at 50 000). A move then takes each part's objects again
  from the line (what the part reads depends on where the structures
  are): 1.7 s at 12 000 pylons, 7.8 s at 50 000, most of it copying the
  part's objects (the profile: three quarters of the time in taking the
  parts, about a seventh in finding what they read). Kept, an edit saves
  0.6 s at 12 000 pylons and 2.9 s at 50 000 against finding them again;
  a move with two sets costs 2.5 s and 11.0 s more than with one (6.8 s
  against 4.3 s, 28.9 s against 17.9 s; part 2b measured 6.9 s and
  28.1 s under load), most of it taking the parts' objects again —
  keeping those too is question 22.
- Every result is bit for bit as before: the oracle compares the live
  solve keeping the sets and parts with the same live solve finding them
  again at each of 20 random edits (`route_parameter_sets_kept_equal_those_found_again`).

## C3 part 2g: a route's wires read by id and structures under each version (2026-12-11)

Questions 24 and 26 of C3 (roadmap O17;
[decision log](decisions.md#2026-12-11-built-c3-part-2g-a-routes-wires-read-by-id-and-structures-under-each-version-questions-24-and-26-o17);
built, in active development, not approved yet). Measured with the
benchmark of [part 2f](#c3-part-2f-library-sets-per-route-2026-12-11)
(`cargo test -p ohl-synth --profile bench-fast -- --ignored --nocapture
bench_route_library_sets`), now also timing the readers' line and the
structure loads: the synthetic country of 12 000 pylons, the second set
every other route on a release of heavier wires; the structure loads
with one load case (the default cases' first, on the benchmark's
weather case).

| | one library set | two library sets |
|---|---|---|
| A solve of the whole line from scratch (one weather case) | 31.1 s | 28.0 s |
| The structure loads (one load case) | 69.7 s (103 173 loads) | 54.3 s (103 163 loads) |
| The readers' line (`Line::reading_wires`: the sets found, the line copied, 24 204 sections renamed) | none (the line itself) | 0.59 s |

- **One set costs nothing**: the readers take the line itself (no copy,
  no sets found), so every result and its time are as before.
- **With two sets the structure loads were faster** (54.3 s against
  69.7 s), as the solve: each set solves its own part, the parts in
  parallel. The ten loads fewer belong to the three sections more that
  do not solve on the heavier wires (5 against 2, as in part 2f).
- **The readers' line costs 0.59 s** with two sets, once per reader run
  (the structure loads, the thermal ratings, the bill of materials, a
  clearance check); a reader reading one section (a picked span's
  properties, a measurement) works the line's sets out too. Fast enough
  beside the solves it goes with; kept per line if a reader is found
  run often.
- A structure on routes of different type versions is resolved once per
  set it is on (a whole resolve per such set, only where such structures
  are); the synthetic country has none (its routes differ only in their
  wires), so this was not measured here.
- One run each, load 8.5 at the start and 14 at the end (other builds on
  the machine): differences of a few per cent are noise.

## C3 part 2f: library sets per route (2026-12-11)

Question 16 of C3 (roadmap O17;
[decision log](decisions.md#2026-12-11-built-c3-part-2f-library-pins-and-library-sets-per-route-question-16-o17);
built, in active development, not approved yet). Two measurements on
the synthetic country of 12 000 pylons, build profile `bench-fast`
(`cargo test -p ohl-synth --profile bench-fast -- --ignored --nocapture
bench_route_library_sets`), the second set every other route on a
release of heavier wires (each wire in use 25 % heavier,
kept once, naming those routes):

| | one library set | two library sets |
|---|---|---|
| A commit (a structure moved and committed, project file, median of 20) | 376 ms | 382 ms |
| A solve of the whole line from scratch (one weather case) | 29.3 s | 27.7 s |

- The synthetic country: 12 000 pylons, 147 routes, 50 936 sections, one wire in use (so one route entry). Two sets: the line split into the parts of each set (27 544 and 26 193 sections, 8 909 solved under both); 2 sections fail to solve with one set and 5 with two (the heavier wires; not traced here — on the test's small country each section's result, failed or not, is the line's read alone with its set's release).
- **A commit costs the same** with two library sets (382 ms against 376 ms; the route entries are objects the commit does not touch). Putting the routes' entries (Update library pins of routes on a release of their own, the session's part) took 1.08 s, the line made again once (the whole way).
- **The solve with two sets was not slower** here (27.7 s against 29.3 s): each set solves its own part in parallel, and the parts' couplings are smaller than the whole line's. One run each; the machine was shared with other builds (load 6–15), so the two differ within its noise. A section under several sets costs one solve more per set, as for parameters per route (part 2b).

## C3 part 2d: Update library pins in place (2026-12-11)

Question 20 of C3 (roadmap O17;
[decision log](decisions.md#2026-12-11-built-c3-part-2d-update-library-pins-in-place-question-21-traced-o17);
built, in active development, not approved yet). `ohl network
bench-model` now ends with Update library pins on the model, as its
network admin: the shipped wire file put into the network's library and
released, the model's pins moved to it (the first: the model, which
had the shipped library, takes the file at large), then three releases
each adding a wire nothing uses (in place) and six changing the diameter
of the wire every section takes and back (at large), each taken by Update
library pins through the server; then the model compared with the model
read again. Measured as [part 2c](#c3-part-2c-a-command-not-kept-the-sets-and-parts-kept-2026-12-11)
measured (`--rounds 3`, build profile `bench-fast`, the synthetic
country imported as one model, a throwaway PostgreSQL 17 cluster, two
runs).

| Held by the authority (the plan + carrying it out), answered | 12 000 pylons | 50 000 pylons |
|---|---|---|
| **In place**: a wire nothing uses added (p50) | 53–54 + 15–16 ms, answered 70–71 ms | 228–229 + 59–60 ms, answered 288–290 ms |
| At large: the wire every section takes changed (p50; max) | 258–275 + 53–56 ms, answered 312–340 ms; 354–381 ms | 1 209–1 230 + 1 217–1 223 ms, answered 2.43–2.44 s; 2.50–2.55 s |
| The first: the model's shipped library replaced by the file (at large) | 257 + 57 ms, answered 316 ms | 1 227 + 256 ms, answered 1.49 s |
| C1 (Update library pins, held) | 2.2 s | 9.9–10.0 s |

- **In place** the authority is held 70 ms at 12 000 pylons and 0.29 s
  at 50 000, under the 2 s target at both sizes; most of it is the plan
  (it reads every object's uses of the libraries: 53 ms and 0.23 s).
  Every release that changed no entry in use went in place, every one
  changing the line's wire at large; the model compared the same as
  read again in all four runs (the comparison itself 4.3–4.5 s and
  20.0–20.5 s). In a second run the first update went in place too (the
  file already the model's, only the spare wires of the run before
  taken away).
- **At large** an update now holds the authority 0.31–0.34 s at 12 000
  pylons and 2.4 s at 50 000 (2.2 s and 10 s in C1, before the commands
  went in place in the session): above the target at 50 000, half of it
  the plan (1.2 s against 0.23 s in place: it also finds the routes of
  every object using a changed entry, to mark them out of date), the
  rest carrying it out at large (1.2 s against 0.06 s). Not profiled
  further. What the authority's time does not show is the rest of the
  change at large: every tile of the model made stale for the clients
  viewing it, every result and export of the model out of date.
- The machine was shared with another worktree's builds during the
  12 000-pylon runs (load 16–22) and quieter at 50 000 (load 11, then 4);
  the two runs of each size agree within 10 %.

## Versions per route, R1: route histories (2026-12-11)

R1 of O17's *Versions per route* ([decision log](decisions.md#2026-12-11-built-r1-of-the-versions-per-route-route-histories-o17);
built, in active development, not approved yet): what recording the
route histories adds to a commit, and how long a project of before takes
to have its route histories derived. Build profile `bench-fast`, Apple
M-series, a throwaway PostgreSQL 17 cluster on 127.0.0.1; the machine
shared with other builds and checks (its load given with each run).

**A commit on the 12 000-pylon synthetic country** (`ohl synth country
--lidar-density 0`, imported as one model, 109 088 objects), measured by

```bash
ohl network bench-versions --line CH --user synth --trees split --rounds 10
```

as the network's writer. The bench now also says the time each commit
spent on its change of the route histories and the routes it made a
route revision for, and moves a tower shared by two routes on main.

| Measure | Counted whole at every commit (first build) | Counted again only where a change reaches (load 4–7) | The same, nodes kept between commits (load 13–18, fresh import, two runs) |
|---|---|---|---|
| **A commit of one route** (every structure of the first route moved 1 cm: 145 structures and their tied alignment points; route revisions on 16 routes, the route and the 15 sharing its towers): the commit, p50 | 515–689 ms | 153 ms | 272–322 ms |
| … of it, the route histories, p50 | 400–475 ms | 76–78 ms | 80–87 ms |
| … its status first (the commit's other work grows with the load) | 101–112 ms | 101–109 ms | 157–248 ms |
| **A commit of a shared tower** (moved 3 cm; route revisions on its two routes): the commit, p50 | 399–435 ms | 34–35 ms | 60–73 ms |
| … of it, the route histories, p50 | 338–348 ms | 14–15 ms | 21–27 ms |
| The first commit after the model is opened (every route's trie made; of it, the route histories) | — | 1.2 s (1.1 s) | 1.7–1.8 s (1.4–1.5 s) |

- **Extra tree entries of shared objects**: at main the route trees hold
  159 356 entries for 109 088 objects: **50 268 extra** (an object on
  two routes counted once more), counted in 1.5–5.0 s
  (`Session::route_entries`). Their values are stored once.
- The first count was whole at every commit: moving a structure moves
  its tied alignment point, and an alignment point changed asked for a
  whole count. The count now reaches only the structures within reach of
  the alignment's pieces on either side of a point moved, the sections
  through a structure whose routes moved and what hangs on them; a route
  or an alignment changed still counts whole. Debug builds check every
  count against a whole one (every test that commits).
- What is left of the 80 ms (profiled): most of it making the 16 route
  trees' changed nodes (each node's text made twice, for its hash and to
  write it), then writing the change's 17 rows, the nodes and the routes'
  mains, and finding what changed among the 109 088 objects. The target of the
  plan (a commit of one route ≤ 0.10 s) is met by the route histories'
  part on a quiet machine, not by the whole commit, whose own work took
  75 ms quiet and up to 240 ms under this load (open question 19); a
  shared tower's commit (≤ 0.2 s) is.

**A project of before derived** (`bench_derivation_of_many_revisions`,
`ohl synth country --pylons N --lidar-density 0`, 1 000 commits each
moving a random structure 1 cm, then the project made one of session
schema 7 and opened):

```bash
OHL_ROUTES_BENCH_FILE=country.ohl cargo test --profile bench-fast -p ohl-session \
  bench_derivation -- --ignored --nocapture
```

| Desktop project | 1 000 commits made (of it, the route histories) | Derived when opened | Every revision rebuilt and compared | Entries at main (extra) |
|---|---|---|---|---|
| 300 pylons, 4 routes, counted whole | 39.9 s (6.5 s) | 27.0 s | 6.9 s | 3 534 (575) |
| 300 pylons, 4 routes | 41.5 s (1.1 s) | **3.5 s** | 8.7 s | 3 534 (575) |
| 1 000 pylons, 12 routes, counted whole | 104.1 s (18.3 s) | 76.8 s | 19.3 s | 10 397 (2 340) |
| 1 000 pylons, 12 routes | 106.2 s (1.7 s) | **9.1 s** | 25.0 s | 10 397 (2 340) |

The derivation keeps the line from state to state (the objects changed
put in place, the line made again only when a route or an alignment
changed or objects came or went) and counts the routes as a commit does;
the rows derived are the ones the commits made, id for id (the bench
asserts it). Load 13–19 during the runs counted whole and 18–19 during
the others.

## Versions per route, R1: route revision ids of two changes (2026-12-12)

A route revision's id now holds also what its change makes on every
route ([decision log](decisions.md#2026-12-12-fixed-route-revision-ids-shared-by-two-changes-o17-r1);
built, in active development, not approved yet): one more hash per change
and one per route revision. Build profile `bench-fast`, Apple M-series,
the 12 000-pylon synthetic country (`ohl synth country --pylons 12000
--extent-scale 4 --lidar-density 0`, 109 088 objects), the program of
before and the new one run in turn, twice each, load 1.5–2.7:

| Measure (p50; two runs) | Before | After |
|---|---|---|
| **A commit of one route** (`ohl network bench-versions --line CH --user synth --trees split --rounds 10`, 145 structures moved, route revisions on 16 routes) | 77.5 / 77.6 ms | 76.9 / 78.4 ms |
| … of it, the route histories | 24.3 / 24.3 ms | 24.1 / 24.6 ms |
| A commit of a shared tower (two routes) | 26.7 / 27.1 ms | 26.2 / 27.5 ms |
| **A merge of a branch over three routes** (`ohl project bench-route-merge FILE --user synth --changes 100 --routes 3 --rounds 5`, 122 objects merged) | 219 / 223 ms | 219 / 225 ms |
| … the branch's first commit | 663 / 661 ms | 662 / 675 ms |

No difference beyond the runs' spread. The network was made by the
program of before (network schema 12) and each run added its commits to
it; exported (`ohl network export`), its 97 revisions and 904 route
revisions, made by either program, check sound (`ohl project
check-routes`: every id by its own rule).

## O17's questions 28 and 29: the jumpers' rod solve and the circuits' lookups (2026-12-11)

Questions 28 and 29 of *Versions per route* item 14 and C3's question
21, recommendation 2 (roadmap O17;
[decision log](decisions.md#2026-12-11-built-o17s-questions-28-and-29-and-c3s-question-21-recommendation-2)):
the rod's Newton steps solved by a band LU doing the dense one's
operations and a Cholesky check before the eigenvalues (question 28),
the circuits, directions and conductor paths found through indices
(question 29), a jumper's kept cut keyed by the other jumpers on its end
sections (question 21). Measured with the build before (the merge
088d1ae0) and after, both `bench-fast`, one after the other: the opening
solve with `opening_solve_benchmark` in `ohl-synth` (the example lines
in each of their cases, then the synthetic country of 2 000 or 12 000
pylons solved in its first case from scratch, again with the cuts kept,
and from scratch again; the digest of every result's text), the wires'
styles with the app's `working_on_benchmark` on the 12 000-pylon country
(`OHL_BENCH_CALC=0`).

```bash
OHL_BENCH_PYLONS=2000 OHL_BENCH_ALONE=10 cargo test --profile bench-fast \
  -p ohl-synth opening_solve_benchmark -- --ignored --nocapture
OHL_BENCH_FILE=country12000.ohl OHL_BENCH_PYLONS=12000 OHL_BENCH_CALC=0 \
  OHL_BENCH_REPS=1 cargo test --profile bench-fast -p ohl-app \
  working_on_benchmark -- --ignored --nocapture
```

| Measure | Before | After | Load (1 min) |
|---|---|---|---|
| 2 000 pylons, first case from scratch | 62.1 s, again 67.1 s | 28.1 s, again 26.1 s | 6–38 |
| 2 000 pylons, first case with the cuts kept | 10.6 s | 5.6 s | 6–38 |
| 2 000 pylons, one jumper on its own inside the lookups (10 jumpers) | 32.5 ms | 12.4 ms | 6–38 |
| 2 000 pylons, one jumper on its own outside them | 1 587 ms | 417 ms | 6–38 |
| 12 000 pylons, first case from scratch | 400 s, again 348 s | 307 s (687 s again, load ~190) | 10–34 |
| 12 000 pylons, first case with the cuts kept | 328 s | 381 s | 25–190 |
| 12 000 pylons, the app's opening | 686 s (load 9 rising to ~270) | 235 s | 10–77 |
| 12 000 pylons, the wires' styles (four rounds) | 98–173 s (load ~180) | 0.67–0.72 s | 10–77 |

(The machine was shared with other builds; each run waited for a
1-minute load below 15 before it started, the load during it is given.
The 2 000-pylon rows and the styles are one after the other in the same
sitting; the 12 000-pylon solves of the benchmark earlier the same day.)

- **The same results.** Every digest is the same before and after: the
  five example lines in each of their five cases, the country's first
  case at 2 000 pylons (`0fe4a8e06b36b2bc`) and 12 000 pylons
  (`1fbdf1a3712c8b6b`), the app's lists and views at 2 000 and 12 000
  pylons (every route and one route, four rounds); the validation report
  (`ohl validate benchmarks --report`) the same but for its timings. No
  pinned digest or fingerprint of the tests changed.
- **The rod solve** (question 28) takes the first case from scratch
  from 62–67 s to 26–28 s at 2 000 pylons, about 2.4 times faster on a
  quiet machine (1.3 times at 12 000 pylons, measured under more load).
  "The stability check once on the length found" of the question was not
  built: the Cholesky decomposition decides most checks at a fraction of
  the eigenvalues' cost and every check is kept.
- **The wires' styles** (question 29) are made in under a second at
  12 000 pylons, once per version of the line: what is left is the app's
  own share, the circuits and directions no longer searched.
- **The cuts kept** at 12 000 pylons save nothing: 20 000 cuts are kept at
  most, fewer than the country's 43 041 jumpers (new question 30). A
  jumper solved outside a solve's lookups (the reference loads and the
  posts' clamp moments) still costs about 35 times one inside (new
  question 31); the key's index of the jumpers reaching its sections,
  made each time outside the lookups, is in the 417 ms, which the faster
  rod more than makes up.

## O17's questions 30 and 31: the cuts kept and the jumpers solved on their own (2026-12-11)

Questions 30 and 31 of *Versions per route* item 14 (roadmap O17;
[decision log](decisions.md#2026-12-11-built-o17s-questions-30-and-31-the-jumpers-cuts-kept-and-the-jumpers-solved-on-their-own)):
the jumpers' cut lengths kept within a limit that follows the line,
under an upper limit that can be set, keyed by a 128-bit fingerprint
(question 30); the jumpers solved on their own outside a whole solve
inside the line's lookups (question 31). Measured with the build before
(main a3d8e253) and after, both `bench-fast`, one after the other, each
run started at a 1-minute load below 15:

```bash
# A country solved in its first case from scratch, a second case with
# the cuts kept, that case again from scratch; the memo's size and keys.
OHL_BENCH_PYLONS=12000 cargo test --profile bench-fast -p ohl-synth \
  --test cuts_kept -- --ignored --nocapture
# The reference's jumpers, searched as before and inside the lookups.
OHL_BENCH_PYLONS=2000 cargo test --profile bench-fast -p ohl-synth \
  reference_jumpers_benchmark -- --ignored --nocapture
# The structure loads of the country in one case (median of three).
OHL_BENCH_PYLONS=2000 cargo test --profile bench-fast -p ohl-synth \
  structure_loads_benchmark -- --ignored --nocapture
```

| Measure | Before | After | Load (1 min) |
|---|---|---|---|
| 2 000 pylons (6 471 jumpers), first case from scratch | 21.3–21.4 s | 21.1–21.2 s | 4–12 |
| 2 000 pylons, second case with the cuts kept | 4.4–4.5 s | 4.4 s | 4–12 |
| 2 000 pylons, second case from scratch | 20.7 s | 20.7–20.9 s | 4–12 |
| 12 000 pylons (43 041 jumpers), first case from scratch | 144.1 s | 143.0 s | 1–14 |
| 12 000 pylons, second case with the cuts kept | 138.7 s | 30.5 s | 1–14 |
| 12 000 pylons, second case from scratch | 141.4 s | 140.7 s | 1–14 |
| The memo at 12 000 pylons | up to 20 000 keys of 73 kB on average (about 1.5 GB) | 43 041 cuts, 2.2 MB (50 bytes per cut) | |
| 2 000 pylons, the reference's 6 471 jumpers side by side | 333–335 s (51.5–51.8 ms per jumper) | 46.3–46.4 s (7.2 ms per jumper) | 8–24 |
| 2 000 pylons, the structure loads in one case (median of 3) | 2.33 s | 1.93–2.08 s | 3–12 |

(Before: main a3d8e253 with the benchmark added; the reference's jumpers
"before" are the same build with every lookup searched, as the reference
solve searched them before. The machine was shared; each run waited for a
1-minute load below 15 before it started, the load during the runs is
given.)

- **The same results.** Every digest is the same before and after: the
  country's first and second cases at 2 000 pylons (`0fe4a8e06b36b2bc`,
  `639ae0df5720fa59`) and 12 000 pylons (`1fbdf1a3712c8b6b`,
  `3fbed2dac129b0ff`), the reference's jumpers (`4494cb13a9b4be52`), the
  structure loads (`876a8a67af887a75`). No pinned digest or fingerprint
  of the tests changed.
- **The cuts kept** (question 30) now serve the 12 000-pylon country's
  second weather case: 30.5 s instead of 139 s, no jumper cut again. At
  2 000 pylons the 6 471 cuts were already within the 20 000 kept before:
  nothing changes there. A cut made again costs about 2.5–3 ms of a
  case's time (the cores side by side): the setting's help says so.
- **The key's fingerprint** takes the memo from about 1.5 GB at its
  fullest (20 000 keys of their text) to 2.2 MB for twice as many cuts.
  Fed to the two hashes piece by piece as the `Debug` text is written, a
  case took about 5 % longer than keeping the text (2 000 pylons: 22.5 s
  against 21.3 s, twice); written into a buffer kept on the thread and
  hashed at once, the time is as before.
- **The jumpers solved on their own** (question 31): the reference's
  jumpers 7.2 times faster at 2 000 pylons, 7.2 ms per jumper (side by
  side) instead of 52 ms. The synthetic country's jumpers all run
  between sections, so its structure loads solve none on their own: the
  difference there is only the lookups made once.

## C3 part 2e: the cases solved afresh after a parameter change (2026-12-11)

Question 21's recommendation 1 (roadmap O17, C3;
[decision log](decisions.md#2026-12-11-measured-c3-part-2e-the-cases-solved-afresh-after-a-parameter-change-not-kept-o17)):
after a route's own set or a calculation option changes, each case kept
up to date solved afresh instead of brought up to date. Built outside the
solve (the session's live solve, OHL-Design's cases), measured, and **not
kept**: afresh is clearly slower (question 23). Measured with
`live_solve_afresh_times` in `ohl-synth` (build profile `bench-fast`):
every other route a set of its own (the strings' stiffness a quarter of
the line's); the route's set: the second route's stiffness changed again;
the option: ice and wind per unstretched metre; the sections to solve
again as the session finds them; the memos kept as the application keeps
them, the two ways timed one after the other, in turn first.

```bash
OHL_BENCH_PULL=1 OHL_BENCH_ROUNDS=4 cargo test --profile bench-fast \
  -p ohl-synth live_solve_afresh_times -- --ignored --nocapture
OHL_BENCH_PYLONS=12000 cargo test --profile bench-fast -p ohl-synth \
  live_solve_afresh_times -- --ignored --nocapture
```

| After | Small country, the pull taken (455 sections) | Small country, without | 12 000 pylons, without (50 936 sections) |
|---|---|---|---|
| A route's set: brought up to date | 0.76 s, then 0.31–0.32 s (140 solved) | 0.58 s, then 0.12 s | 6.6–6.8 s (443 solved) |
| A route's set: afresh | 0.94–0.96 s (455) | 0.32–0.33 s | 221–264 s (53 866) |
| The option: brought up to date | 1.83 s, then 0.74–0.75 s (455) | 1.31 s, then 0.25–0.26 s | 155–173 s (53 802) |
| The option: afresh | 0.93–0.94 s (455) | 0.32–0.33 s | 221–277 s (53 802) |

(The small country is that of the traces of questions 19 and 21; "then":
the same step again, the memos filled by the first. The 12 000-pylon
country solved whole in 227 s; the machine shared with other builds,
load 12–28.)

- **After a route's set** the session solves again only the sets whose
  part changed — a set newly taken from its start, as a fresh solve does
  — so afresh costs 3 times as much on the small country and 33 to 40
  times at 12 000 pylons (a whole solve of every set: 221–264 s against
  6.6–6.8 s).
- **After an option** every section is solved again either way; afresh
  also solves every jumper again and finds the sets and parts again:
  1.2–1.3 times as much on the small country once the memos hold the
  option (on its first change brought up to date took 1.83 s, afresh
  0.93 s with the memos the first filled), 1.4 to 1.6 times at 12 000
  pylons (221–277 s against 155–173 s).
- **The gain** measured by `live_solve_after_a_parameter_change_with_the_sessions_sections`
  (a trace in `ohl-synth`, the jumpers' pull taken, moves at structures
  carrying jumpers between, the sections to solve again as the session
  finds them — part 2d's trace took every section): brought up to date,
  the live solve was bit for bit a solve from scratch after every route's
  set, option and default-values change of the trace but one, after a
  jumper's sag changed, where a fresh solve differed from scratch the same
  way (a jumper's cut length kept under a key without the other jumpers on
  its end sections, question 21's recommendation 2).

## C4: exports of chosen routes and the work coming back (2026-12-12)

*In active development, not approved yet.* Measured through a network's
server hosted in the test's process (`cargo test --profile bench-fast -p
ohl-server --features network back_tests::measured_c4 -- --ignored`,
`OHL_C4_BENCH_PYLONS=12000`): the 12 000-pylon synthetic country (147
routes) imported as one model (31 s) on a throwaway PostgreSQL cluster;
a designer of the whole model exports the route with the most structures
of its own, the ten such routes, and all routes; the file of one route
and of ten comes back with 20 structures moved on the one route, 5 on
each of the ten (a fresh copy of the export each round). Load average
11 before the first run, 2.8 before the second; the two runs agree
within 2 %; the second's figures:

| Measure | Time (p50 of 3) | The file |
|---|---|---|
| Export of 1 route | 0.19 s | 2.9 MB: 1 201 objects editable, 820 read-only |
| Export of 10 routes | 10.6 s | 135 MB: 13 513 editable, 82 018 read-only (875 sections met within the perimeter) |
| Export of all 147 routes (one run) | 14.6 s | 156 MB: 108 773 editable, 315 read-only |
| The file of 1 route back as a branch (25 objects changed) | 1.5 s | |
| The file of 10 routes back as a branch (58 objects changed) | 4.7 s | |

The process's memory (resident, `ps`): 3.9 GB with the model loaded,
5.0 GB after the exports, 7.6 GB at the most (while a file came back).
The ten routes' export holds most of the country read-only: the line's
own sections within the export's area are taken as the offline working
sets' neighbours (phase 12) and the area is the bounding box of the ten
routes grown by the checks' reach — routes spread over the country cover
most of it; the perimeter adds 875 sections. The time back grows with the
file (it is read whole and compared with the export's recorded tree)
more than with the changes. No before: the export of whole routes is the
offline working set's export (phase 12) with the perimeter; bringing a
file back as branches is new.

## Versions per route, R5: on the server (2026-12-11)

*In active development, not approved yet.* Measured through a network's
server (`cargo test --profile bench-fast -p ohl-server --features network
route_branch_tests::measured_on_the_server -- --ignored`,
`OHL_R5_BENCH_PYLONS=12000`): the 12 000-pylon synthetic country imported
as one model (31 s) on a throwaway PostgreSQL cluster, a designer of its
route with the most structures of its own and a viewer's replica of that
route; load average 3–6 before timing; four runs, the last after the
branches' list was made faster.

| Measure | Time (p50 of 3) |
|---|---|
| A commit of one route on main (one structure moved) | 36 ms |
| A branch over the route made | 0.33 s |
| A branch's overlay (its changed objects placed) | 0.10 s |
| The branches over routes listed (one to three branches) | 0.3 ms |
| 20 structures moved on the branch, merged into the route's main | 0.69 s |
| A replica of the route catching up after three merges (joining again) | 0.15 s |
| The same replica's first join | 0.13 s |

The branches' list first took 65, 130 and 198 ms for one, two and three
branches: each branch's approvals were read (its route trees) although
no route was built or protected; they are now read only where one is, at
about 65 ms per open branch. No before: the operations on branches over
routes were refused on a server until R5; the commit of one route and a
replica's catch-up go through code R5 changed only in the rule looked up
first, and were not measured on the base build.

## Versions per route, R4: rights on branches (2026-12-11)

R4 of O17's *Versions per route* ([decision log](decisions.md#2026-12-11-built-r4-of-the-versions-per-route-rights-on-branches-o17);
built, in active development, not approved yet). Build profile
`bench-fast`, Apple M-series, the 12 000-pylon synthetic country (`ohl
synth country --pylons 12000 --extent-scale 4 --lidar-density 0`, 147
routes), `ohl project bench-branch-rights FILE --user synth --rounds 20`
on a fresh copy of its project file each run (three runs): a branch over
the largest route (160 structures) made by a designer, a second designer
given a grant on it by the maker; one structure of that route moved per
command, by the maker and by the member in turn. The machine was shared
(load 170 to 280).

| Measure (p50 of 20; p95) | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| The maker's command (their own rights, as before R4) | 6.2 ms (26) | 6.4 ms (15) | 6.7 ms (15) |
| **A member's command** (their grants on the branch) | 48 ms (71) | **21 ms** (38) | 22 ms (37) |
| The network's one function, an object on main (per call) | 36 ns | 36 ns | 36 ns |
| **The same asked on a branch** by a member (the giver's cap) | 110 ns | 110 ns | 109 ns |
| Compiling a member's rights (one grant on a branch, its giver's rights compiled with it) | 0.004 ms | 0.003 ms | 0.004 ms |

- A member's command in a project file runs first as a trial in a unit
  taken back (to read the routes of the objects it changes after it),
  then as the command: twice the command, plus the routes before and
  after (from the place index) and the grants. The unit taken back drops
  what is kept in memory beside the line (the place index, the wind
  sides): both are kept through the trial, as they were before it (else
  0.3 to 2 s to make them again at the next command; found by this
  measure; tested by the property test with the session's own check of
  what it keeps).
- The cap on the network: the giver's rights are compiled with the
  grant and asked again for each target (three times the time of a
  target on main, still a tenth of a microsecond).

## Versions per route, R3 corrected: replacements and objects added under one id (2026-12-12)

Two corrections of R3's branch page ([decision log](decisions.md#2026-12-12-built-a-structure-replaced-in-place-counted-by-place-alone),
[and](decisions.md#2026-12-12-built-objects-added-by-two-branches-under-one-id-compared-by-place);
built, in active development, not approved yet): a structure replaced in
place found by place alone (its sections read at the bases with the
deleted structures), and objects both branches added under one id
compared by place. The same country and command as R3 below, split
trees, with `--replace N`: on both branches the first N moved structures
whose sections and jumpers lie on the branch's routes alone (85 of 100
asked) replaced in place — a copy `ID-r` at the same place, their
sections strung on it, the old one deleted — so both branches add the
same new ids at the same places (3 287 objects on the page). Before:
the code of R3 (2026-12-11); load 1.4–3.9.

| Measure (p50 of 5; 40 for commands in a row) | Before, none replaced | After, none replaced | Before, 85 replaced | After, 85 replaced |
|---|---|---|---|---|
| Replacements on the page | 0 | 0 | 0 | **85** |
| The page made whole | 102 ms | 105 ms | 1 307 ms | **1 501 ms** |
| The page as kept, read again | 1.5 ms | 1.5 ms | 56 ms | 57 ms |
| The page brought up to date after a command, in a row | 1.5 ms | 1.5 ms | 1.5 ms | 1.5 ms |
| The overlap index after a command | 1.8 ms | 1.9 ms | 56 ms | 57 ms |

- Without replacements, no cost (within the runs' spread).
- With 85 replacements the page made whole takes 0.19 s more (+15 %):
  the sections of the deleted structures read at the bases. The rest of
  its 1.3 s, and the 56 ms of the page kept and of the index, were there
  before: the 2 000 objects added and deleted on each branch, not the
  corrections. The places of the added objects in the overlap index cost
  nothing measurable.

## Versions per route, R3: what this branch changes (2026-12-11)

R3 of O17's *Versions per route* ([decision log](decisions.md#2026-12-11-built-r3-of-the-versions-per-route-what-this-branch-changes-o17);
built, in active development, not approved yet). Build profile
`bench-fast`, Apple M-series, the 12 000-pylon synthetic country (`ohl
synth country --pylons 12000 --extent-scale 4 --lidar-density 0`, 109 088
objects, 147 routes), `ohl project bench-branch-page FILE --user synth
--changes 1000 --routes 8 --rounds 5 [--flat]` on a copy of its project
file: a branch over eight routes, 1 000 structures moved 1 cm and
committed (1 206 objects on the page with the routes reached, 4 546
sections whose wire changes, 1 072 structures whose loads change), a
second open branch overlapping it; load 3.5–5.

| Measure (p50 of 5; 40 for commands in a row) | Split trees | Flat trees | Target (O17 item 5) |
|---|---|---|---|
| **The page as kept**, read again | **1.5 ms** | 1.8 ms | < 50 ms: met |
| The page made whole (committed work, nothing kept) | 105 ms | 110 ms | < 50 ms: **not met** |
| … the same, 1 000 changes not committed | 609 ms | 702 ms | — |
| **The page brought up to date after a command**, commands in a row | **1.5 ms** (p95 5.7) | 1.6 ms (p95 6.0) | < 1 ms: **not met** |
| … the first command after the page was made whole | 6.9 ms | 7.2 ms | — |
| One command (moving one structure) | 16 ms | 16 ms | — |
| **The overlap index after a command** | **1.9 ms** | 2.0 ms | < 5 ms: met |
| The routes not covered read live (one route behind, 13 objects) | 345 ms | 361 ms | — |
| The checks compared (no report performed) | 200 ms | 572 ms | — |
| The largest memory of the run | 2.6 GB | 3.1 GB | — |

- The page is made whole only when the branch's record, head or log
  moved otherwise than by a command (opening, commit, bring in, merge,
  the routes read live): its committed part is its head's route trees
  against the bases (18 ms here); the rest is the page put together
  (sections and structures loaded, circuits, overlaps: 20 ms) and, while
  work is not committed, the working state against the head (the
  whole-state comparison of today, 0.5 s at this size).
- After a command only the objects it changed are read again: their
  values now, their values at the bases looked up in the base route
  trees (the nodes on their paths; the trees' tops and the nodes read
  are kept), their routes. The first command after the page was made
  whole reads those nodes from the store.
- The overlap index is changed object by object; the overlaps a page
  shows are read from it.
- The same rows as worked out whole (tested on random commands, undo and
  commits: `the_page_is_the_branchs_rows_kept_per_command`), the overlap
  index the same as the overlaps worked out when asked
  (`the_overlap_index_is_the_overlaps_worked_out_when_asked`), a route
  read live the same as a branch made fresh reads it
  (`routes_not_covered_are_read_live_as_a_fresh_branch_reads_them`).

## Versions per route, R2's second part: questions 22 and 23 (2026-12-11)

R2's questions 22 and 23 ([decision log](decisions.md#2026-12-11-built-r2s-second-part-the-routes-page-and-questions-2223-o17);
built, in active development, not approved yet): in a project file the
"changes not committed" check and the commit made from the line's tree
index (flat trees, the same bytes), and a line made from a revision the
main line is at started from the main line's JSON and index. Build
profile `bench-fast`, Apple M-series, the 12 000-pylon synthetic country
of R1 (109 088 objects), `ohl project bench-route-merge FILE --user synth
--rounds 5 [--flat]` on a copy of its project file (the merge of R2 as
measured [below](#versions-per-route-r2-branches-over-routes-and-r1s-questions-1920-2026-12-11):
a branch over three routes, 100 structures moved and committed, 10 of a
fourth route moved on main, merged all at once, 122 objects merged). The
program of before (R2's merge) and the new one run in turn, twice each,
load 1.5–5:

| Measure (p50 of 5; two runs) | Flat trees before | Flat trees after | Split trees before | Split trees after |
|---|---|---|---|---|
| **The merge** | 3 183 / 3 105 ms | **462 / 461 ms** | 216 / 217 ms | 220 / 219 ms |
| … its plan | 1 040 / 1 009 ms | 73 / 73 ms | 71 / 72 ms | 73 / 73 ms |
| The branch made | 2 287 / 2 213 ms | 330 / 327 ms | 958 / 946 ms | 330 / 329 ms |
| **The branch's first commit** | 2 396 / 2 307 ms | 919 / 907 ms | 1 499 / 1 477 ms | **664 / 658 ms** |
| The project's first commit (every object written) | 4 445 / 4 315 ms | 3 987 / 3 962 ms | 4 540 / 4 403 ms | 4 454 / 4 400 ms |
| The largest memory of the run | 7.9 GB | 4.4 GB | 4.2 GB | 4.2 GB |

- The plan's target for the merge (≤ 0.5 s) is met in a project file
  too. Its plan no longer hashes the whole state: whether the branch's
  line has changes not committed is the tree hash the index keeps.
- The branch is made from the main line's JSON and index (no blob read,
  nothing hashed); its first commit hashes only what it changed. What is
  left of it is writing the tree (flat: the whole list; split: the nodes
  that changed) and the route histories.
- The same trees, revisions and ids as before (tested:
  `flat_trees_through_the_index_are_the_states`,
  `flat_tree_text_is_its_jsons`), and the merge over routes still gives
  the whole line's merge on 1 000 random seeds with flat and split trees.

## Versions per route, R2: branches over routes, and R1's questions 19–20 (2026-12-11)

R2 of O17's *Versions per route* ([decision log](decisions.md#2026-12-11-built-r2-of-the-versions-per-route-branches-over-routes-o17);
built, in active development, not approved yet). Build profile
`bench-fast`, Apple M-series, a throwaway PostgreSQL 17 cluster on
127.0.0.1, the 12 000-pylon synthetic country of R1 (`ohl synth country
--pylons 12000 --extent-scale 4 --lidar-density 0`, 109 088 objects, 147
routes); a quiet machine (load 2.5–4).

**R1's questions 19 and 20** (decided 2026-12-11): the split trees' node
texts written directly instead of through JSON values (the same bytes,
tested), each node's text made once for its hash and its blob, and the
route tries made when a model is opened. `ohl network bench-versions
--line CH --user synth --trees split --rounds 10`, the program of before
(the merge of R1) and the new one run in turn, twice each:

| Measure (p50 of 10 commits; two runs) | Before | After |
|---|---|---|
| **A commit of one route** (145 structures moved 1 cm, route revisions on 16 routes) | 126.6 / 129.7 ms | **79.9 / 78.3 ms** |
| … of it, the route histories | 58.7 / 61.7 ms | 25.5 / 24.6 ms |
| … its status first | 98.3 / 97.7 ms | 85.7 / 85.6 ms |
| The slowest of the ten (the first after the model is opened) | 1 093 / 1 086 ms | 96 / 96 ms |
| A commit of a shared tower (two routes) | 27.8 / 27.6 ms | 27.0 / 27.3 ms |
| The route tries made when the model opens (`index_route_trees`) | — | 0.64 / 0.66 s |

The plan's target for the commit of one route (≤ 0.10 s) is met by the
whole commit on a quiet machine.

**A merge of a branch over three routes** (`ohl project bench-route-merge
FILE --user synth --changes 100 --routes 3 --rounds 5`, on a copy of the
country's project file): a branch over the three routes with the most
structures made from main, 100 of their structures moved 1 cm and
committed, 10 structures of a fourth route moved on main meanwhile, then
the branch merged into the mains all at once (122 objects merged: the
structures and their tied alignment points):

| Measure (p50 of 5) | Split trees (as a network's model) | Flat trees (as a project file) |
|---|---|---|
| **The merge** (plan, working state, revision, route revisions) | **218 ms** | 3 106 ms |
| … its plan | 71 ms | 1 021 ms |
| The branch made | 966 ms | 2 290 ms |
| The branch's first commit | 1 519 ms | 2 311 ms |

- The plan's target (a merge of 100 changes over three routes ≤ 0.5 s) is
  met with split trees. With flat trees most of the time is spent
  hashing the whole state to know whether the branch's line has changes
  not committed (`has_uncommitted`, profiled: 2.0 of 2.3 s sampled in the
  plans) — a project file keeps flat trees (open question 22 of R2).
- A new project line's first commit hashes every object of the line once
  (its tree index is its own), the branch's making copies the revision's
  state; both are costs of project lines of today, not of the route
  histories (open question 23 of R2).

## OHL-Design: an edit taken in place (O42, 2026-11-19)

Decided 2026-11-19: "per element modified instead of validating the whole
thing" ([decision log](decisions.md#2026-11-19-o42-and-o46-edits-in-ohl-design-in-place-the-tests-postgresql);
built, in active development, not approved yet). After a command the
session applied in place, OHL-Design takes only the objects it changed
into its own line (structure types resolved per structure, validated
locally) instead of copying the session's line, resolving every
structure and validating the whole line again.

```bash
# the examples (as projects) and a project of your own (a copy), each
# edit split: session, copy, resolve and validation, weather cases and
# reference check, solve of the case shown, the views' first frame
OHL_BENCH_FILE=copy.ohl cargo test --profile bench-fast -p ohl-app edit_split_benchmark -- --ignored --nocapture
# the line's upkeep alone, without the solve (the whole country)
OHL_BENCH_FILE=copy.ohl cargo test --profile bench-fast -p ohl-app line_upkeep_benchmark -- --ignored --nocapture
```

Structures moved by 1 m, each with its undo and redo (medians, ms;
`bench-fast`, Apple M-series, 10 cores, the machine shared with other
agents' builds; one case shown; synthetic countries of seed 1 as one
project each, `ohl synth country --pylons N`):

| Project | way | session | copy | resolve, validate | weather, reference | solve (the case shown) | edit | first frame after it, plan / 3D |
|---|---|---|---|---|---|---|---|---|
| example (7 structures) | whole | 0.3 | 0.0 | 0.0 | 0.0 | 4.4 | 4.8 | 0 / 0 |
| | in place | 0.3 | 0.0 | 0.0 | 0.0 | 4.3 | 4.6 | 0 / 0 |
| example with structure types | whole | 0.3 | 0.0 | 0.1 | 0.0 | 4.4 | 5.0 | 1 / 1 |
| | in place | 0.3 | 0.0 | 0.0 | 0.0 | 4.3 | 4.8 | 1 / 1 |
| country, 500 pylons (2 003 sections) | whole | 1.4 | 1.4 | 17.7 | 0.0 | 547 | 576 | 57 / 54 |
| | in place | 1.2 | 0.0 | 0.1 | 0.0 | 472 | 495 | 57 / 54 |
| country, 2 000 pylons (7 733 sections) | whole | 1.2 | 5.3 | 74.6 | 0.0 | 3 044 | 3 126 | — |
| | in place | 1.5 | 0.0 | 0.2 | 0.0 | 3 011 | 3 095 | — |

The line's upkeep alone on the whole country (12 000 pylons, 50 936
sections, 43 041 jumpers; `line_upkeep_benchmark`, 150 edits: 50 moves,
their undos and redos; resolved with the project's empty structure
library, as the app does):

| Measure | median | 95 % | at most |
|---|---|---|---|
| The session (apply, undo, redo) | 1.8 ms | 4.6 ms | 6.6 ms |
| The line made again whole (copied, every structure resolved, validated whole) | 587 ms | 593 ms | 604 ms |
| **The line taken in place** | **0.85 ms** | **1.05 ms** | **1.25 ms** |

The reference index the desktop keeps with its line is made once (135 ms
on the country) and kept up to date with each edit; memory peak of the
run 4.9 GB (the session, the line, the index and the copies the whole
way made).

**The solve** was what was left: the line is a millisecond, the case
shown solved again was not (a case's update read the whole line for
every jumper it solved again: about 3 s an edit on the 2 000-pylon
country, 21 minutes to open it). Built the same day: [the solve after an
edit](#the-solve-after-an-edit-o42-2026-11-19).

**The views** (item 3) were measured: the first frame after an edit
takes about a millisecond on the examples, 57 ms (the plan) and 54 ms
(the 3D view) on the 500-pylon country, the same either way — they draw
again for the new line version, and grow with the line. Left as they are
(decided 2026-11-19).

## The solve after an edit (O42, 2026-11-19)

Decided 2026-11-19: the solver's internals may change so that a case's
update reads only what each section and jumper needs; the results stay
the same bit for bit ([decision log](decisions.md#2026-11-19-o42-the-solve-after-an-edit-the-writers-lock-released);
built, in active development, not approved yet).

```bash
# a case of the synthetic country solved whole (as the desktop opens a
# project), then updated after structures moved by 1 m, their undos and
# redos (the sections to solve again as the desktop finds them)
OHL_BENCH_PYLONS=2000 cargo test --profile bench-fast -p ohl-synth solve_update_benchmark -- --ignored --nocapture
# what an update still works out over the whole line
OHL_BENCH_PYLONS=12000 cargo test --profile bench-fast -p ohl-synth update_parts_benchmark -- --ignored --nocapture
```

Where the time went, measured first (sampled; 500-pylon country, case
"everyday"): opening it, 83 % in the jumpers, and of that four fifths in
whole-line lookups made for each jumper — the line's route views made
again for every section solved in a jumper's design case (49 %), every
jumper's estimated load worked out again for each such section (36 %),
the spans under the routes (33 %), the jumper's section searched (10 %)
(shares overlap: they nest); an edit, the same lookups for the 18 to 30
jumpers solved again. On 2 000 pylons a jumper's ends were found by
searching every solved shape against every section (34 % of opening).

What changed, each giving the same answers as before:

1. **A solve's lookups** (`ohl_line::lookups`): while a case is updated
   or solved whole (`SolvedLine`, `solve_line`, `solve_jumpers`), the
   structures, sections and jumpers by id, the sections at a wire point
   or through a structure, the route views and the jumpers' estimated
   loads per weather case are worked out once, and the line's own methods
   answer from them (the first object of an id and the line's order, as
   the searches give them). The solved shapes are looked up by section
   while the jumpers are solved between them.
2. **The route views by place**: each structure tried only against the
   alignments tied to it, of its routes or with a free point near it;
   each alignment's run on the straight followed through the structures
   and spans near it (100 m cells). **The nearest route segment** (the
   line's direction at a jumper, a section's wind side) through the
   routes' segments in 200 m cells, ring by ring, while a solve's lookups
   are open.
3. **The jumpers' still-air lengths** kept up to 200 000 (20 000 made
   every update of the whole country work its 43 041 out again).
4. **A case's update** solves its sections over the cores, as a full
   solve does, with the jumpers' loads given once (before: copied for
   each section, quadratic in the line's size).
5. **The structures under a route's spans** found with each span's
   stations kept, and whether a span runs along the alignment worked out
   once per span.
6. **OHL-Design** takes a case's solutions (shapes, results, the
   bundles: each jumper's section) and updates its mirror with the line's
   lookups open, made once for the three.

The solver alone (`solve_update_benchmark`): synthetic country of seed
1, case "everyday" (still air, 10 °C); `bench-fast`, Apple M-series,
10 cores, the machine shared with other agents' builds (load 3 to 10);
an edit: the median of every update (moves, undos, redos):

| Country | sections | jumpers | opened (the case solved whole), before → after | an edit's solve, before → after (most) |
|---|---|---|---|---|
| 500 pylons | 2 003 | 1 677 | 40.8 s → 8.3 s | 482 ms → 138 ms (668 ms) |
| 2 000 pylons | 7 733 | 6 471 | 21.5 min (the desktop) → 32 s | 3.0 s (the desktop) → 263 ms (780 ms) |
| 12 000 pylons | 50 936 | 43 041 | not finished (hours) → 3.6 min | not measured → 1.38 s (2.06 s) |

The desktop (`edit_split_benchmark`, the country as one project,
structures moved by 1 m with their undos and redos, the line taken in
place, one case shown; medians, ms; before: the table above):

| Project | session | copy | resolve, validate | weather, reference | solve (the case shown), before → after | edit, before → after | opened, before → after |
|---|---|---|---|---|---|---|---|
| country, 500 pylons | 1.5 | 0.0 | 0.1 | 0.0 | 472 → 150 | 495 → 173 | 40.7 s → 8.8 s |
| country, 2 000 pylons | 1.2 | 0.0 | 0.2 | 0.0 | 3 011 → 347 | 3 095 → 432 | 21.5 min → 33 s |

The steps along the way on 2 000 pylons (the solver alone, opened and
an edit): the lookups alone (1.) 142 s and 1.24 s; with the shapes by
section 51 s and 0.35 s; with the route views by place (2., 3.) 46 s and
0.28 s; with the sections over the cores (4.) 32 s and 0.26 s. Opening is
now nearly all the solves themselves (sampled: three quarters of it in
the jumpers' rods, the cut lengths of jumpers given by their sag); so is
much of an edit (the jumpers solved again: their cut lengths again when a
section at their ends moved).

What an update still works out over the whole line, however few
sections it solves again (`update_parts_benchmark`, medians of 3):

| Part | 2 000 pylons, before → after | 12 000 pylons, before → after |
|---|---|---|
| The route views (an edit may move a structure against an alignment) | 120 ms → 34 ms | 2 555 ms → 230 ms |
| The jumpers' estimated loads (views included) | 154 ms → 54 ms | 6 154 ms → 389 ms |

and, each smaller (sampled on the whole country): the lookups
themselves, each jumper's inputs compared with those it was solved from,
the sections sharing assemblies found, the solved shapes listed for the
jumpers and copied for the jumpers' pull check. They are worked out once
per update now, no longer once per section or jumper; making them follow
the edit too (the route views kept and changed where a structure or an
alignment changed) is left (roadmap O42).

**Not taken: the server's sub-line way** (each section solved on the
part of the line it reads, `ohl-server`'s packager). Its sub-line holds
the alignments within 500 m and one ring of sections, so the route views
made on it can differ from the whole line's (which structures follow
each other along a run, a structure far from every alignment): right for
the server's context drawing, not provably the same for results. The
lookups give the same answers by construction.

**Proof** (every result's `Debug` text, so every number bit for bit):
the solves with the lookups equal the solves with every lookup searched
as before (`ohl_line::lookups::searched`) — a whole solve, updates after
two structures moved and moved back, `solve_line` and `solve_jumpers`, the
jumpers' cut lengths cut again each way — on the three example lines in
still air and in wind and on a 20-pylon synthetic country (more than 64
sections: the wind sides through the routes' grid)
in both (`ohl-synth` `the_lookups_solve_*`); a whole solve through the
update equals the full solve on that country; every answer of the line's
methods with and without the lookups, ids given twice and local winds
among them (`ohl-line` `the_lookups_answer_as_the_searches`); the route
views equal the old way's (`Line::alignment_views_reference`) on the
examples with towers moved beside and off their alignments and on two
400-pylon countries (short and long sections, structures not giving
their routes); the nearest segment through the cells equals the search
on 3 000 points near and far, on routes given twice. The server's
sub-line test takes the lookups for its whole-line reference: 5.3 s →
0.7 s.

## The tests of the server, the store, the session and the command line (O46, 2026-11-19)

Decided 2026-11-19: "the server seems to have very long tests can they be
optimised?" Every test of `ohl-server`, `ohl-store-pg`, `ohl-session` and
`ohl-cli` timed before and after (239 tests; nextest, each test in a
process of its own, 10 at a time; the `test` profile; two runs each,
the means; Apple M-series, 10 cores, the machine shared with other
agents' builds at a load of 3 to 10, so a few tenths of a second either
way are noise):

```bash
OHL_REQUIRE_PG_TESTS=1 cargo nextest run -p ohl-server -p ohl-store-pg -p ohl-session -p ohl-cli --status-level all
```

| Test | before, s | after, s | what changed |
|---|---|---|---|
| `ohl-cli` `safety_volumes_are_written_as_dxf_ifc_and_kmz` | 11.5 | 5.6 | the mesh at 0.5 m instead of 0.2 m (the same steps, files and assertions; 19.7 s in a full check run before) |
| `ohl-server` `a_network_serves_by_interest` | 8.0 | 6.0 | the program's cluster shared |
| `ohl-store-pg` `store_suite_on_postgresql` | 5.5 | 4.2 | the program's cluster shared |
| `ohl-server` `web_viewers_read_tiles_of_a_network` | 4.4 | 2.3 | the program's cluster shared |
| `ohl-server` `a_network_keeps_roles_and_locks` | 3.0 | 2.5 | the program's cluster shared |
| `ohl-store-pg` `import_and_export_round_trip` | 2.1 | 1.5 | the program's cluster shared |
| `ohl-store-pg` `schema_and_the_writers_lock` | 1.7 | 1.3 | the program's cluster shared; waits for the writer's lock to go (the flake; since the same day the lock is released explicitly and the test connects the next writer at once) |
| `ohl-server` `a_section_solves_on_its_sub_line_as_on_its_whole_line` | 8.6 | 5.9 | nothing (the machine's load); 0.7 s with O42's lookups for its whole-line reference |
| the whole run (wall) | 14.5 | 12.6 | |
| every test summed: `ohl-cli` / `ohl-server` / `ohl-session` / `ohl-store-pg` | 69.5 / 26.7 / 8.2 / 9.3 | 67.9 / 19.5 / 6.4 / 6.9 | |

No test removed or weakened. A PostgreSQL cluster made and started costs
about 0.6 s (`initdb` 0.5 s, the start 0.14 s) and its stop 0.12 s: a
test program's tests now pay it once ([the scheme](postgresql.md#the-tests)).
The slowest left were the sub-line test (each section of a 300-pylon
country solved on the whole line: the solve's whole-line lookups; 0.7 s
since [O42's lookups](#the-solve-after-an-edit-o42-2026-11-19)) and the
network test (a synthetic country imported, 24 random edits followed by
every client).

**The flake** (`schema_and_the_writers_lock` failing while other check
runs ran): reproduced with the old code — the three tests of the store,
each in a process of its own as nextest runs them, from six copies of
the test program at once (six "runs"), eight times: 1 failure in 144, a
writer refused right after the first writer was dropped. A connection's
advisory lock goes when PostgreSQL's process for it has ended, a moment
after the client closed it — the test connected the second writer
before. The tests now wait for the lock to go (at most 10 s; since the
same day a writer also releases it explicitly when dropped, the wait kept
as a safety net); the ports
are made safe as well (another port when one is taken meanwhile, every
cluster checked by its data directory). With the new scheme the same 144
runs: 0 failures, in 90 s instead of 126 s; a test killed mid-run leaves
its cluster, which the next test of any program stops and deletes
(tried).

**Phase 6's tests** (2026-11-19, each alone with `cargo test`, its
program's cluster made and stopped included, the machine shared):
`ohl-session` `working_set_tests` 0.01 s and 0.10 s (300 random commands
fed to a replica as rows); `ohl-store-pg` `schema_and_the_writers_lock`
2.5 s with its working sets and a schema-2 database brought forward
(two databases more); `ohl-server` `a_working_set_is_a_partial_replica`
4.8 s, `the_idle_solve_makes_every_tile_once` 3.6 s (a country of 120
pylons, every tile), `packager::a_tiles_part_gives_the_whole_lines_sub_lines`
0.8 s, `a_working_sets_sections_solve_as_on_the_whole_line` 1.1 s (the
whole line's solves with its lookups: 4.4 s searched); `ohl-app`
`network::a_replica_takes_the_servers_rows_in_place` 0.7 s. The other
server tests run with the idle solve off (their timings unchanged).

## OHL-Server, the admin app (2026-11-28)

The admin app (ROADMAP O17, stages A and B) on the operator's size: the
12 000-pylon synthetic country, one model per route (147 lines), imported
into a throwaway PostgreSQL cluster, served by `ohl network serve`'s code,
the app connected through the protocol as its network admin (the
`bench-fast` profile; Apple M-series, the machine shared with other
builds; one run):

```bash
cargo test -p ohl-server-app --profile bench-fast --test server measure -- --ignored --nocapture
```

| What | Measured |
|---|---|
| import of the 147 lines (the test's set-up, not the app) | 115.9 s |
| the server reading every line at its start | 2.6 s |
| **open**: Connect clicked → the map answered (overview, rights and map asked together) | 0.07 s |
| **frame**, whole country on the Map page (147 routes, each alignment ≤ 64 points): median, p95 | 6.8 ms, 8.5 ms |
| of it, the map's own shapes | 0.01 ms |
| zoomed in (a view 32 km wide): the structures of the area asked and answered | 0.05 s (28 structures there) |
| frame zoomed in: median, p95 | 6.5 ms, 7.5 ms |

A frame is the app's whole frame in the test window, painted on the GPU
and read back (an upper bound of a window's own painting). The map is fed
by route summaries (never whole lines), so its cost grows with routes,
not structures; structures come only for the area in view, at most
20 000 an answer. The synthetic country has no tower shared by two
routes of one line (each route is its own line; towers shared between
lines are twins, kept as they are), so no shared-tower squares there.

## OHL-Server, stages C to F (2026-11-28)

The pages of stages C to F (ROADMAP O17) on the same 12 000-pylon
synthetic country (147 lines), with the country's cable library put and
released, two requests, and **10 000 audit rows** added before the server
starts; the app connected as the network admin (the `bench-fast`
profile; Apple M-series, the machine shared with other builds; one run):

```bash
cargo test -p ohl-server-app --profile bench-fast --test stages_cf measure -- --ignored --nocapture
```

| What (asked → answered and drawn) | Measured |
|---|---|
| the Libraries page (kinds, files, entries, requests, the 147 lines' pins) | 48 ms |
| the Lines page (147 lines) | 67 ms |
| the Shared towers page | 41 ms |
| the Audit page: 200 rows, newest first, of 10 162 | 49 ms |
| an audit page of 1000 rows, filtered by scope (text in the target) | 57 ms |
| the whole audit to CSV (11 pages of 1000, 10 162 rows) | 0.31 s |
| one line exported (160 structures, 1.3 MB): written on the exports' thread and fetched in pieces | 0.19 s |
| (set-up) 10 000 audit rows written | 0.6 s |

Each time includes the app's frames until the answer is drawn (a few
milliseconds). The audit is read with bound parameters, `count(*)` of
the filter and a page by row number (newest first); 10 000 rows are far
from a cost. The export is the store's own (`ohl network export`'s) on a
reader connection of the exports' thread, so the authority keeps
serving meanwhile. The import is not in this run: it runs on the
authority (it needs the writer) — in the app's own test (a debug build)
a synthetic line of 97 structures, 913 ids renamed and 108 twins listed,
took 6.3 s, during which other users wait.

## The memory of the tree check and the clearances to points (2026-12-27)

Built, in active development (not approved yet). Two checks held much
more than they needed: the tree check some 500 bytes for each point found
too near, the clearances all points of the routes (13 bytes each). Now the
points found are held packed, and the clearances read the points a stretch
of 4 million at a time ([what was decided](decisions.md)). The results are
the same to the last bit in every run below (a checksum over the whole
report).

An invented network, one route worked on (45 structures, 15.8 km), 32 GB
of memory, builds `bench-fast` taken in turns; other work ran on the
machine (load 5–60), so the processor's time says more than the clock.
"16" is 16 points a m² along the whole route, "160" is 160 points a m²
along a tenth of it. The memory is the program's highest, of which about
1.4–1.6 GB is there before the check starts.

| | Points | Memory before | after | Time before | after | Processor before | after |
|---|---|---|---|---|---|---|---|
| Tree check, 16 | 11.3 million | 5 164 MB | 3 184 MB | 180.0 s | 180.9 s | 1 278 s | 1 278 s |
| Tree check, 160 | 12.4 million | 4 881 MB | 3 209 MB | 291.5 s | 248.6 s | 1 403 s | 1 345 s |
| Clearances to points, 16 | 23 million | 2 572–2 607 MB | 2 352–2 457 MB | 31.5–38.1 s | 32.6–42.1 s | 88–89 s | 89–101 s |
| Clearances to points, 160 | 17 million | 2 469–2 527 MB | 2 358–2 417 MB | 28.6–44.5 s | 23.0–40.5 s | 78–88 s | 79–87 s |
| The same, 16, five routes | | 3 919 MB | 3 649 MB | 89.2 s | 43.6 s | 232 s | 211 s |
| Temperature window, 16 | 13.1 million | 2 059 MB | 2 080 MB | 252.7 s | 237.6 s | 1 314 s | 1 312 s |
| Temperature window, 160 | 14.3 million | 1 953 MB | 1 941 MB | 239.2 s | 277.8 s | 1 391 s | 1 436 s |

- **The tree check** found 5.4 million points too near in both cases; of
  what it adds to the program, more than half is gone.
- **The clearances** no longer grow with the number of points: at most
  three stretches (55 MB each) are held, one being checked, one read, one
  waiting. One route was run three times each way: 1 174–1 206 thousand
  million instructions before and 1 084–1 201 after at 16, 1 101–1 114 and
  1 063–1 117 at 160, so no more work than before; the times differ by the
  load.
- **The first form was slower** (one route 30.0 to 45.5 s): nothing was
  read while a stretch was checked. Reading, looking for places without
  points and checking now run side by side.
- **The temperature window** runs the same number of instructions within
  0.2 % (15 688 and 15 713 thousand million at 160): its times differ by
  the load. It gains where the points are more than 16 million: each
  section's temperatures then go over the points along that section, not
  over all of them.

## The danger tree report's table of points (2026-12-28)

Built, in active development (not approved yet). The report's table
*points* has a row for every point found too near. It was held as text,
its layers beside it, and the window made two more forms of it when it was
shown. Now a row is written when it is read
([what was decided](decisions.md)). The CSV files written before and after
are the same byte for byte.

The two invented surveys [above](#the-memory-of-the-tree-check-and-the-clearances-to-points-2026-12-27),
one route worked on: 4.6 million rows at 16 points a m², as many along a
tenth of the route at 160. The memory is the whole program's; some 2.2 GB
is there before the report is made. A time is that of the first frame, in
which the window stands still; every frame after it took 3 to 20 ms.

| | 16: before | after | 160: before | after |
|---|---|---|---|---|
| The report made | 8.7 s, 5 935 MB | 2.3 s, 2 493 MB | 9.2 s, 6 049 MB | 2.5 s, 2 417 MB |
| *points* shown | 6.7 s, 13 926 MB | 0.02 s, 2 493 MB | 6.6 s, 13 863 MB | 0.02 s, 2 417 MB |
| Sorted by a number | 2.3 s | 0.4 s | 2.4 s | 0.5 s |
| Sorted by the span | 2.3 s | 0.5 s | 2.5 s | 0.5 s |
| Searched | 2.2 s | 2.2 s | 2.1 s | 2.0 s |
| The CSV written | 2.8 s, 14 745 MB | 2.4 s, 2 558 MB | 2.7 s, 14 676 MB | 2.5 s, 2 474 MB |

A search writes every row once, on every core: it is the one step that
takes as long as before.

## Files for maps, and the tree check of `ohl` (2026-12-29)

Built, in active development (not approved yet). A KML and a shapefile
were made whole in memory, their points beside them; now a point is made
when it is written ([what was decided](decisions.md)). The same report of
4.6 million points as above (16 points a m²), of which some 2.5 GB is
there before a file is written:

| | Before | After |
|---|---|---|
| KML (2.9 GB) | 11.9 s, 6 782 MB | 11.5 s, 2 581 MB |
| Shapefiles (158 MB zipped) | not written, an error after 36 s; 11 359 MB | 37.4 s, 2 610 MB |

The KML is the same byte for byte. The shapefile could not be written
before (its table is 5.2 GB, over the 4 GB of a plain zip), so the two are
compared with the first 1.5 million points: every file unpacked from the
zip has the same length and checksum. (A zip of files up to 64 MB each is
the same byte for byte; above, the packing differs in some bytes.)

`ohl lidar vegetation` held every vegetation point along the line, 16
bytes each. Beyond 16 million it now reads them again and checks them 4
million at a time. The synthetic line with invented points 50 m to each
side:

| | Vegetation points | Memory before | after | Time before | after |
|---|---|---|---|---|---|
| 16 points a m² | 2.6 million | 146 MB | 146 MB | 5.8 s | 6.1 s |
| 160 points a m² | 26 million | 641 MB | 482 MB | 42.7 s | 50.9 s |

The second reading is in the time (3.4 s for one of these). The memory
does not grow with more points; what is left follows the length of the line and the
points found too near. The tables written are the same byte for byte.

The tree check in the window held every vegetation point of the sections
chosen as well. It now goes through them 1 million at a time, with the
same code. The synthetic line with 4.2 million invented vegetation points
50 m to each side, 16 564 of them growing in and 34 954 falling in (the
whole program with its window, `bench-fast`, two runs each):

| | Time | Memory at the most |
|---|---|---|
| Before | 6.4–7.2 s | 573–579 MB |
| After | 6.6–6.7 s | 524–534 MB |

The table written is the same byte for byte. What is saved is some 16 bytes a
point, so it grows with the points; a line with many more of them was not
measured in the window.

### Placing structures with obstacles (2026-12-29)

`ohl spot` on the synthetic line's main route, two weather cases checked too, over 6 million invented points, 1.43 million of them
vegetation up to 6 m high near the route (3.0 million targets: the rule asks for two distances). Development build, twice each; the same
proposal. The run is longer in this build; the search alone is not in an optimised one.

| | Before | After |
|---|---|---|
| Most memory | 656–658 MB | 213–220 MB |
| Whole run | 1.27–1.32 s | 1.83–1.90 s |
| Search alone, optimised build, 1 million targets, three cases | 485 ms | 479 ms |

### `ohl line`: the points of the rules a stretch at a time (2026-12-30)

The synthetic line in its weather cases, a ground rule and a rule for trees, over invented points in a project file, five sixths of
them vegetation. `bench-fast` build, two or three times each; the same clearances to the byte, and the same text but for the times.

| | Most memory, before | after | Time, before | after |
|---|---|---|---|---|
| 6 million points, every ground point | 920–927 MB | 980–989 MB | 2.5–2.6 s | 2.7 s |
| the same from a LAS tile | 844–852 MB | 835–849 MB | 3.0–3.1 s | 3.6–5.2 s |
| 60 million points, the ground's lowest per 2 m | 1.94–1.96 GB | 1.56–1.61 GB | 7.3 s | 7.3–9.3 s |

**At 6 million points nothing is gained**: the ground surface takes most of the memory, three stretches of 4 million points are more
than the 5 million there are, and the points are read twice. At 60 million a fifth of the memory is saved: 0.39 GB of it are the line
and the ground, most of the rest is what the points are decoded in, which does not grow with them. The points held did: 16 bytes each.
Stretches of 1 million points would take 1.39 GB and 8.1 s.

## OHL-Server, the Routes and Branches pages (2026-12-24)

The two pages (ROADMAP R6b, C9) on the 12 000-pylon synthetic country
imported as **one model with 147 routes** (109 000 objects), with **200
open branches over routes**, five towers moved on each, 20 of them with
work not recorded. The server was just started: nothing read yet. The
same questions were asked by the network admin and by the admin of one
route (the `bench-fast` profile; Apple M-series, the machine shared with
other builds; one run):

```bash
cargo test -p ohl-server-app --profile bench-fast --test routes_branches measure -- --ignored --nocapture
```

"Others wait" is the longest answer time another connected user had
meanwhile: one thread serves everybody.

| What (asked → answered and drawn) | Network admin: first, again | Route admin: first, again | Others wait at most |
|---|---|---|---|
| the Routes page | 29 ms, 38 ms | 25 ms, 33 ms | 26 ms |
| the Branches page, 200 branches | 0.71 s, 75 ms | 0.68 s, 47 ms | 0.58 s |
| what every branch changes read and counted (the page shows "…" until then) | 68 s, 0 s | 66 s, 0 s | **0.82 s** |
| a branch's page | 127 ms, 62 ms | 100 ms, 82 ms | 79 ms |
| the same with the checks compared | 82 ms, 80 ms | 101 ms, 98 ms | 11 ms |
| a branch's changes on the map | 285 ms, 62 ms | 313 ms, 81 ms | 0.28 s |
| a branch's members and rights | 50 ms, 49 ms | 52 ms, 50 ms | 0 ms |
| the longest route exported and fetched | 0.54 s | 0.52 s | 0.25 s |
| **a branch's changes on the map as the first question of all** | **66 s** | – | 0.68 s |

Frames (median, worst): Routes 0.7 and 3.6 ms, Branches 0.6 and 2.7 ms,
Map 0.3 and 1.0 ms.

**What was slow.** The first form worked out every branch's page at each
question: 1.3 to 1.4 s every time, all users waiting; with 200 branches
the count had not ended after 200 questions, and the first map overlay
held the server for 40 s.
Now what a branch changes is read once and kept until it changes, about
50 ms at a time (always one branch at least), other users' requests in
between. To see whether a branch has work not recorded, its tree index
starts from the main line's and hashes only what differs (every object
before: 123 s for all branches instead of 68 s), and is let go
afterwards.

**Still open.**

- A question about one branch's changes needs every open branch read once
  after a server's start (the overlaps), so the first one waits: the last
  row, [11 s since 2026-12-25](#a-networks-branches-opened-when-they-are-worked-on-2026-12-25).
- (OHL-Design's own question for a branch's changes read them in one go;
  since 2026-12-24 it reads them step by step too.)
- **Memory** and a server's start grew with branches times the size of the
  network, until 2026-12-25 (the same section).

## A network's branches opened when they are worked on (2026-12-25)

The server opened the whole line of every branch at its start and kept
it. Now a branch is only its rows in the database until something is
done on it; its line is then made from the main line's, and let go of
again ([data model](data-model.md#project-lines-kept-as-differences-schema-6)).
The country and the 200 branches above, a server in a process of its own,
the `bench-fast` profile, one run, the machine shared with other work
(`OHL_BRANCHES=10` for fewer):

```bash
OHL_MEASURE=start cargo test -p ohl-server-app --profile bench-fast --test routes_branches measure_the -- --ignored --nocapture
```

| What | Before | Now |
|---|---|---|
| a server's start, no branches | 4.0 s | 4.1 s |
| a server's start, 200 branches | **241 s** | **4.1 s** |
| its memory then | more than 17 GB (1) | **1.1 GB** |
| the first question that needs every branch read | 66 s | **10.7 s** |
| other users wait meanwhile at most | 0.58 s | 0.46 s |
| since then read by the server itself after its start (3): time until all is read | – | **8.2 s** |
| other users wait meanwhile at most | – | 0.31 s |
| the first question after that | – | **0.31 s** |
| the same question sent at once after the start | – | 9.0 s |
| other users wait meanwhile at most | – | 0.66 s |
| memory after it | – | 1.5 GB |
| the first edit on a branch nobody worked on yet | 0.52 s (2) | 0.60 s |
| the next edit on it | 0.33 s (2) | 0.35 s |

(1) Opening the same network in the same program, stopped before every
branch was open, for the machine's other work. The 241 s, 66 s and 0.58 s:
measured earlier the same day. (2) With 10 branches; the first edit makes
the branch's reference index, before and now. (3) Measured in a later run
of the same day, the machine as busy; the other rows are the first run's.

- **What the 10.7 s are.** The 20 branches with work not recorded take
  6.3 s: which routes that work lies on is read in the branch's line,
  made for it and let go of at once (0.3 s each). The other 180 take 1.9 s
  (10 ms each, from their rows and trees alone). The overlaps and the
  waits between two steps are the rest.
- **The server does it after its start, nobody asking:** one model after
  the other, in the same small steps, each behind what users ask
  meanwhile. It only reads. In those first seconds a request can wait
  behind one step: 0.31 s at most in this run, 0.66 s when somebody also
  asks for every branch at once. That question then waits for what is
  still to be read, as before.
- **A branch worked on holds about 270 MB** on this network (108 000
  objects). At most 16 of each model are kept, those worked on last, and
  none longer than 10 minutes after the last work on it: 4.4 GB at most
  here. An edit on one let go of costs the 0.25 s of making it again.
- The rows of the next section were measured before this change. Measured
  again with 40 branches, before and after: where a branch stands 0.11 and
  0.08 s, what it changes 56 and 27 ms, a merge 0.61 and 0.58 s; none
  slower.

## OHL-Design's Routes page on a network (2026-12-25)

What the page asks and does, on the same country and branches, by the
branches' maker (a designer of the whole network), on a server just
started; one run, the machine shared with other builds. From the question
sent to the answer received:

```bash
OHL_MEASURE=design cargo test -p ohl-server-app --profile bench-fast --test routes_branches measure -- --ignored --nocapture
```

| What | First, again | Others wait at most |
|---|---|---|
| a branch's changes on the map, the first question of all | **66 s**, 78 ms | 0.58 s |
| the 200 branches | 21 ms, 21 ms | 17 ms |
| where a branch stands | 173 ms, 165 ms | 172 ms |
| what it changes | 92 ms, 92 ms | 83 ms |
| submitted for review | 124 ms | 118 ms |
| what merging it changes | 244 ms, 242 ms | 232 ms |
| merged | 0.83 s | **0.71 s** |

- The first question waits for every branch to be read, step by step; the
  page says so, the view goes on. In OHL-Design's test (300 pylons, not
  optimised) the longest frame while the server answered was 3 ms.
- A merge holds the other users for most of its time: it is one unit of
  work.
- Where a branch stands is asked again every 30 s by each open page.

## Automatic joint layout: the run made faster (O44 L9, 2026-11-21)

The layout run took about 45 s per real tower after L8 (median of six
private towers, back to back), a third more than before it (a joint
planned again where its members are drawn). Profiled with the system's
sampler (`sample`, one tower, one thread): about half the time planning
joints, most of it in the least cut that keeps an end clear of a footprint
(`joint_layout::poly_need`: three polygon clips per footprint, each into a
new list, for every footprint at every place tried — the clips' lists
growing were a seventh of the whole run); about a third drawing the joints
in detail after each round, of which a tenth worked out every section's
plastic moduli (`ohl_sections::Section::properties`), which the joint
details' model never reads; and some looking up connections in the file
(`strip_joint`'s test for a connection left empty, every connection of the
file for every joint).

Made faster, **every number the same**:

- `poly_need`: a footprint wholly on the kept side of a clipping line is
  kept as it is, one wholly on the other side is gone — exactly as the
  clip gives them; it is clipped only where the line crosses it. `clip`
  makes its list at its size once.
- `ohl_structures_fe::Section::from_library` takes
  `ohl_sections::Section::elastic_properties` — the same properties by the
  same arithmetic, without the plastic moduli it does not read.
- `strip_joint`: a connection with more than two fields is not empty,
  without looking up its joint.

The written tower files of all 78 private towers were compared byte for
byte, before and after: the same (and their joint lists and the probe's
lines but its time).

Measured on six private towers (every 13th of 78; the layout alone, two
at a time, back to back, twice; nothing else running, load 3 to 8; an
Apple M-series, 10 cores, release):

| | median | largest |
|---|---|---|
| before (L8) | 45.9 / 44.5 s | 49.9 s |
| L9's other changes (more planned, not faster) | 42.5 / 42.5 s | 45.2 s |
| L9 with the speed changes | 32.9 / 33.0 s | 34.6 s |

The speed changes alone: about a quarter less (42.5 → 33 s); L9 as a
whole about 27 % less than L8 (45 → 33 s). Still open: the joint details
drawn again after each round (about a third of what is left), their
model built from the file's text every time.

## Automatic joint layout: the run's repeated work kept, several cores, the old layout taken out in one pass (2026-11-28)

Reported 2026-11-28: the layout "takes a long time to run" on real towers.
Measured before any change (the `ohl-structure-layout` tool, one large private
tower, the bundled ASCE 10-97 plugin, an Apple M-series with 10 cores): about
3.5 to 5.5 minutes on a tower as imported, and 20 to 43 minutes on a tower
laid out before (run again) — all of it on one core.

Profiled with the system's sampler (`sample`) and with counters put into the
run for the purpose (taken out again):

- **The tower is laid out several times in one run** — 5 times on a tower as
  imported, 9 times on one laid out before: every turn weighed with and
  without (L19, L25, L28). Each of those layouts plans every joint again,
  most of them with exactly what an earlier layout planned them with: **65 %
  of the calls of the joint's planner on a tower as imported, 92 % on one
  laid out before, were given exactly what an earlier call was given**
  (111 771 calls, 39 247 different ones; 268 124 and 21 166).
- The code plugin's edge distances were asked 4.7 million times for 62 048
  different questions.
- **On a tower laid out before, three quarters of the time went into taking
  the old layout out of the file**: each plate removed by going through
  every plate and every connection of the file (and a tower has about a
  thousand plates the layout made), the index of the connections read again
  from the file for every joint, the connections that give nothing looked
  for among all of them for every joint; and a member's roll set by going
  through the members to find it.
- The joints in detail were worked out from the file's text 560 to 1 230
  times a run, a quarter of them (as imported) for a text read before; each
  one went through every member for every joint to find the members there.

Made faster, **every result the same**:

- `ohl_structure_link::memo` — within one run, a joint's plan made of
  exactly the same joint in detail, settings and context is given again, not
  planned again. What a plan asks the code's edge rule and what it is
  answered are kept with it: it is given again only where the same questions
  get the same answers now. "The same" is exact: a key of 128 bits over every
  digit of every number (`0.0` and `-0.0` differ), and every value compared
  again with what was kept. The joints in detail of a text read before are
  given again too (the same text, joints asked and libraries). Nothing is
  kept beyond the run.
- The plans a pass over the joints is about to ask for are worked out **side
  by side on the machine's cores** and kept; the pass itself stays in its
  order and finds them. A plan is a function of what it is given only, so it
  is the same plan on any thread. `ohl-structure-layout run --threads N` (0,
  the default: one per core; 1: one after another). The joints in detail of
  a whole tower are worked out side by side too (each joint from the file
  alone), the file read as a structure and its model built at the same time.
- The edge rule answers the same member end and thickness from what it
  answered before, within one model.
- `connection_edits::remove_plates`: the plates the layout made before taken
  out of the file in one pass — the same file as one after another (each
  removal only takes values and empty connections out, whatever the order);
  `Connections::after_tidy`, `tidy_in_place`, `gives_nothing_at`: the index of
  the connections moved along instead of read again, and only the
  connections a value was cleared in looked at. `edits::Members`: the members
  found by id once for the rolls set one after another.
- The members at each joint found once, in the file's order.

Checked: the written file of each of the eight private towers, as imported
and laid out before (16 runs), **the same byte for byte** before and after,
and the run's notes the same but their measured seconds;
`memo_tests::a_run_keeping_its_repeated_work_is_the_run_without` lays an
invented body out with nothing kept, kept on one thread and kept on four —
the same file, outcomes and notes, also run again on the file laid out; the
edit crate's test compares the one-pass removal and the index moved along
with the edits one after another; in debug builds every moved index is
compared with the index read again (the whole test suite).

Measured (seconds; the `ohl-structure-layout run` of each tower, default
settings, the eight private towers; other work running on the machine):

| Tower (joints asked) | As imported: before | after | after, CPU | Laid out before: before | after | after, CPU |
|---|---:|---:|---:|---:|---:|---:|
| A (213) | 41 | 17 | 29 | 15 | 6 | 9 |
| B (1 006) | 248 | 120 | 198 | 2 166 | 317 | 463 |
| C (970) | 258 | 128 * | 202 | 2 199 | 376 * | 494 |
| D (922) | 257 | 166 * | 213 | 2 207 | 460 * | 545 |
| E (1 058) | 317 | 181 * | 239 | 2 316 | 473 * | 543 |
| F (899) | 202 | 88 | 153 | 1 156 | 219 | 320 |
| G (884) | 198 | 98 * | 158 | 1 183 | 282 * | 354 |
| H (900) | 222 | 123 * | 187 | 2 554 | 433 * | 559 |

"Before" ran on one core, so its CPU time is its wall time on a free
machine (given here; the wall times measured with other runs alongside were
up to a third longer). "After" is the wall time measured; the rows marked \*
were measured with three other runs on the machine at the same time, the
others with two. A tower as imported: about **2 times faster** by the clock
(1.2 to 1.4 times less CPU time — the planning itself is the same work, done
once and on several cores). A tower laid out before, run again: **5 to 7
times faster** by the clock (4 to 4.7 times less CPU time).


Still open (not done here): the joints in detail are still made from the
file's text after every round of writing (the file written to text, read
twice — as a structure and as a model — about a third of what is left); the
plans' keys are made by writing every value as text (a tenth); the weighing
still lays the whole tower out for every candidate set of turns.

## Automatic joint layout: where the run's time goes, and the joints in detail kept (O44 L35, 2026-12-06)

**Decision (2026-12-05):** "Ok with recommendations, speed part after part
30" — the run profiled first, the joints in detail kept in memory between
rounds, only the joints a turn can reach planned again with the proof that
the others cannot change, every written file the same byte for byte (and,
from 2026-12-04, speed never by coarser results).

With the default settings the layout run of the eight private towers took
3 200 to 3 400 s of processor time (two runs at a time, `--threads 4`); a
large tower waits 5 to 7 minutes, and four threads give only about 1.5
times the speed of one.

### Where the time goes (profiled)

Profiled with the system's sampler (`sample`: every thread, every
millisecond, in pieces of 30 s over the whole run; the release build with
four threads, two runs at a time, a package build of the application
running on the machine during part of it). The shares below are of all
the samples in which a thread was working (waits left out).

| Part of the run | Large tower (1 006 joints): main thread | other threads | Small tower (213 joints): main thread | other threads |
|---|---:|---:|---:|---:|
| The turns weighed (L28 and L25: the tower laid out again) | 28 % | | 40 % | |
| A plate's thickness by the checks (laid out again) | 12 % | | 7 % | |
| A second plate, the honest counts | 0.4 % | | 1 % | |
| All layouts of the run | 45 % | | 41 % | |
| — the rounds of writing (the file written, the clash rounds) | 28 % | | 19 % | |
| — of them the file's text edited (copied for each round, read, written) | 15 % | | 14 % | |
| — the joints in detail | 10 % | 29 % | 7 % | 22 % |
| — of them each joint on its own | | 18 % | | 14 % |
| — of them the clash checks | 1 % | 10 % | 2 % | 11 % |
| — the joints' plans | 6 % | 18 % | 8 % | 22 % |
| — of them the plans' keys | 1 % | 3 % | 1 % | 4 % |

**Why four threads give only about 1.5 times the speed:** the main thread
works 74 % of the run's time (72 % on the small tower), and the other
threads work only while it waits for them. What runs on the main thread
alone: the rounds of writing (58 % of its work on the large tower — the
file's text copied for each round, the plans written, the connections
tidied, the joints planned again by the clash rounds one after another),
the joints in detail's reading of the file, and the plans the pass asks for
that were not worked out side by side before it (the guard's plans).
Within the joints in detail worked out side by side, much of the time is
spent looking up a member's connection or the plates at a joint by going
through the file's lists, and in the clash checks.

**The joints in detail kept between rounds** (each joint's detail kept
within the run by the key of exactly what it reads, given again where
that is unchanged) were built and measured: no gain on the eight towers;
not kept. **Decision (2026-12-06):** "Ok with recommendations" — a later
attempt counts its hits and misses first; next, the core's connection
index, then the L28 layout without the far-out plates worked beside the
first layout, then the guard's plans and the clash rounds' replans worked
side by side.

## Automatic joint layout: the connection index, and the layouts and plans worked side by side (O44 L35, 2026-12-06)

**Decision (2026-12-06):** "Ok with recommendations" — the core's
connection index, then the L28 layout without the far-out plates worked
beside the first layout, then the guard's plans and the clash rounds'
plans worked side by side; speed only, every written file the same byte
for byte.

Measured on the eight private towers with the default settings (two runs at
a time, `--threads 4`, each step against the run before these steps in one
sitting with nothing else running); the written files of every step are the
same byte for byte as before.

### The connection index (step 2)

The profile showed the joints in detail looking up a member end's
connection, and the connection notes checking every connection's
references, by going through the structure's lists — for every member end,
every list once more. The core now builds an index of the structure's
connections, members, joints, plates and splices by their names
(`StructureType::connection_index`): `connection`, `continuous_with` and
`continuous_problem` give the same answers through it (the first in the
file's order, as going through the lists gives them). The index borrows the
structure, so the structure cannot change while it is kept: it is built for
one pass that reads many ends and dropped before any edit. The connection
notes, the ends without a joint detail and the joints in detail read
through it; a test compares every answer and the notes with going through
the lists, on 400 generated structures (an end given twice, names nothing
has, continuous ends in line and not) and on the bundled examples.

Measured (processor seconds, then clock seconds, per tower; the run before
these steps against the run with the index, paired tower by tower in one
sitting):

| Tower (joints asked) | Processor before | with the index | Clock before | with the index |
|---|---:|---:|---:|---:|
| A (213) | 27 | 26 (−5 %) | 18 | 18 (−4 %) |
| B (1 006) | 329 | 290 (−12 %) | 232 | 211 (−9 %) |
| C (970) | 346 | 309 (−11 %) | 244 | 223 (−9 %) |
| D (922) | 417 | 365 (−13 %) | 298 | 266 (−11 %) |
| E (1 058) | 437 | 395 (−10 %) | 309 | 286 (−8 %) |
| F (899) | 383 | 348 (−9 %) | 270 | 250 (−7 %) |
| G (884) | 308 | 276 (−10 %) | 216 | 198 (−9 %) |
| H (900) | 375 | 336 (−10 %) | 260 | 239 (−8 %) |
| All | 2 621 | 2 345 (−10.5 %) | 1 849 | 1 691 (−8.6 %) |

The structure checks of the eight towers as laid out (ASCE 10-97) are the
same with the index.

### The L28 layout without the far-out plates beside the first layout (step 3)

L28's weighing first lays the tower out again from the same text with the
turns chosen without the far-out welded plates. That layout reads only the
text and its settings, as the first layout does, so the two are now worked
out at the same time (`memo::beside`): the first on the run's own thread,
the other on a second thread with its own kept work (it starts with none),
which is then added to the run's. A kept plan is only ever given for
exactly what it was made of, so the layouts are the same as one after the
other; on one thread (`--threads 1`) they are made one after the other as
before. The second layout no longer finds the plans the first one kept —
more processor time, less time by the clock:

| Tower (joints asked) | Processor, step 2 | with step 3 | Clock, step 2 | with step 3 |
|---|---:|---:|---:|---:|
| A (213) | 27 | 28 (+5 %) | 18 | 16 (−15 %) |
| B (1 006) | 298 | 312 (+5 %) | 221 | 195 (−12 %) |
| C (970) | 317 | 316 (−0 %) | 232 | 191 (−17 %) |
| D (922) | 371 | 380 (+3 %) | 272 | 245 (−10 %) |
| E (1 058) | 398 | 407 (+2 %) | 289 | 244 (−16 %) |
| F (899) | 346 | 357 (+3 %) | 250 | 223 (−11 %) |
| G (884) | 284 | 290 (+2 %) | 205 | 176 (−14 %) |
| H (900) | 338 | 345 (+2 %) | 242 | 216 (−11 %) |
| All | 2 377 | 2 435 (+2.5 %) | 1 729 | 1 505 (−12.9 %) |

### The guard's plans and the clash rounds' plans side by side (step 4)

Two kinds of plans were still worked out on the run's own thread one after
another, where the other threads waited:

- **The guard's plans** (L1, L11, L15, L20, the lap, the built-up member's
  holds): a pass over the joints plans some joints again without one of
  its rules, to compare. Which of those a joint asks for is a function of
  its own plan and what the run tells it (`guard_asks`); the pass now first
  makes every joint's own plan (in its order, its kind's plan mapped as
  before), then works the plans the guard will ask for out side by side and
  keeps them, then goes over the joints as before — and finds them. A
  joint's own plan reads nothing the guard keeps, so the two loops give
  what the one did.
- **The clash rounds' plans again**: in a round of the clash check each
  joint with a clash is planned again without the members in it. What a
  joint is planned again with is its own (its clashes, the members left,
  pulled back, tried on a plate or bolted directly), so the round now first
  finds, joint by joint as before, what each joint's first plan again is
  made of, works those plans out side by side and keeps them, then plans
  each joint again in turn as before (`memo::warm_each`). A further plan
  of the same joint in the round (an end not laid out on a plate either)
  is made in its turn, as before.

All three steps together against the run before them, paired tower by tower
in one sitting (every written file the same byte for byte; the structure
checks of the towers as laid out the same):

| Tower (joints asked) | Processor before | after steps 2–4 | Clock before | after steps 2–4 |
|---|---:|---:|---:|---:|
| A (213) | 27 | 29 (+10 %) | 18 | 15 (−16 %) |
| B (1 006) | 335 | 301 (−10 %) | 238 | 169 (−29 %) |
| C (970) | 351 | 319 (−9 %) | 249 | 184 (−26 %) |
| D (922) | 418 | 380 (−9 %) | 299 | 232 (−23 %) |
| E (1 058) | 450 | 414 (−8 %) | 323 | 218 (−32 %) |
| F (899) | 393 | 358 (−9 %) | 276 | 208 (−25 %) |
| G (884) | 347 | 324 (−7 %) | 249 | 191 (−24 %) |
| H (900) | 394 | 359 (−9 %) | 278 | 215 (−23 %) |
| All | 2 714 | 2 484 (−8.5 %) | 1 931 | 1 431 (−25.9 %) |

Step 4 alone, against step 3 (two sittings, so less exact): clock time
about 5 % less, processor time about 2 % more. The run before these steps
measured 2 621 s and 2 714 s of processor time in the two sittings: the
machine's own spread between sittings is a few per cent.

### The FE model's connections read by an index (2026-12-07)

**Decision (2026-12-06):** "Ok with recommendations" — the FE model
(`ohl-structures-fe`) reads a structure file's connections into its
members' ends (`member_ends::read_connections`) by an index of names; speed
only, the same results.

The joints in detail build the FE model of the tower with its joint details
(on the run's other threads). For every connection it read, the model went
through its members to find the connection's member, through its joints to
find its joint, through its members again for what the end bolts onto, and
through the file's plates and splices. It now builds an index of the
model's members and joints and the file's plates and splices by their names
once, and looks each up there; every answer is the first in the lists'
order, as going through them gives it (a member's name given twice: the
first; what an end bolts onto: the first member of that name meeting at the
joint, else the first plate, else the first splice of that name there; the
plate paired with it: the first such plate at the joint). A test
(`read_connections_tests`) reads 400 generated structures (names nothing
has, a plate's name at several joints, plates paired, splices, a member's
and a joint's name twice) and the bundled examples both ways and compares
the whole models.

Measured on the eight private towers with the default settings, the run
before against the run with the index, paired tower by tower (two runs at
a time, `--threads 4`; other agents' builds and runs shared the machine
with both sides alike): every written file the same byte for byte, the
structure checks of the towers as laid out (ASCE 10-97) the same.

| Tower (joints asked) | Processor before | with the index |
|---|---:|---:|
| A (213) | 39 | 39 (+1 %) |
| B (1 006) | 314 | 317 (+1 %) |
| C (970) | 342 | 333 (−3 %) |
| D (922) | 402 | 393 (−2 %) |
| E (1 058) | 438 | 428 (−2 %) |
| F (899) | 385 | 380 (−1 %) |
| G (884) | 322 | 316 (−2 %) |
| H (900) | 385 | 380 (−2 %) |
| All | 2 627 | 2 585 (−1.6 %) |

The machine's spread, measured the same way with the same program on both
sides of a pair: 0.2 % in all, at most 1.7 % on a large tower (2.6 % on the
small one) — the sum and four of the large towers lie outside it. The
profile had the reading at about 2 % of the busy samples on a large tower,
which is about what it saved. The clock time was the same within the
machine's spread (1 821 → 1 817 s): the model is built on the other threads.

## OHL-Design: hundreds of weather cases (2026-11-29)

What an ordinary edit costs after it, with many weather cases
([decision log](decisions.md#2026-11-29-ohl-design-the-work-after-an-edit-no-longer-grows-with-the-number-of-weather-cases)).
Measured with the ignored test `lazy_cases::edit_catch_up_timing`
(`bench-fast`; `OHL_PROJECT` a copy of a project, else the example line
with structure types): one case shown, three shown before, a structure
moved 0.1 m, then the background catch-up once the edits have settled.

| Line | the edit's solve (cases shown) | catch-up before | catch-up now | a pending case shown / asked for |
|---|---|---|---|---|
| example (7 structures, 3 sections, 5 weather cases) | 18 ms | 4 cases, 27 ms | 4 cases, 33 ms | 25 ms |
| a real line (78 structures, 554 sections, 187 weather cases) | 80 ms | 186 cases, 238 s (four at a time, every core busy) | 4 cases, 0.67 s | 0.21 s / 0.21 s |

The catch-up now solves at most the four cases shown last
(`RECENT_CATCH_UP`), whatever the number of cases; every other case is
solved when it is needed. Results are the same bit for bit (only when
they are computed changed).

The reference check of every edit while a reference state is set
(`lazy_cases::reference_check_timing`: a state kept in the first case,
three structures moved), on the window's thread:

| Line | before | now (the structures' part kept with the libraries read, while the model files have the same time and length) |
|---|---|---|
| example | 0.67 ms | 0.13–0.18 ms |
| the real line above | 0.65 s (the line's part 38 ms) | 38 ms; 0.63 s once after the libraries are read |

The reference solve of the real line above (its first case, on its own
thread): 19.3 s → 11.7 s — the deflected bodies now take the models the
setup read (8.6 s → 1.0 s), the same bodies bit for bit. What is left:
the models read and their member-check plugins prepared, 8.1 s one after
another (3.5 s the files, 4.6 s the plugins); the 71 condensations 1.3 s
over the cores; the case's coupled solve 0.58 s; the fingerprint 0.6 s.

## Each section's own case: one solve

Measured 2026-12-06 (O7). The case "Each section's own case (Sections table)" in OHL-Design and
`ohl line --solve-reference "each section's own case"` take each
section's own conditions (a display case, a display temperature: the
Sections table) and solve them together: one structures' setup and one
coupled solve, however many different conditions the sections take
([user guide](../user-guide/calculation-level.md#the-case-each-sections-own-case-sections-table)).
Measured with the release command line (`ohl line PROJECT
--solve-reference "each section's own case" --keep-reference USER`):

| Line | sections (different conditions) | level | in all | structures set up | coupled solve | deflected bodies |
|---|---|---|---|---|---|---|
| example (7 structures, 3 sections) | 3 (3) | 3 and 4 | 0.58 s | 0.55 s | 29 ms | — |
| a real line (85 structures, 73 with a computable model) | 589, each with a display temperature (117) | 4 | 72.1 s | 12.6 s | 58.3 s in 8 passes | 1.2 s |

On the example the one solve takes as long as one weather case
(0.58 s). On the real line 1 505 attachment points of 73 structures
moved, 9 structures stayed as drawn (no computable model); the kept
state read again was current. The structures between sections in
different conditions take the own wind and ice of the condition that
deflects them most (theory, Structure flexibility › Reference state).

What it replaces: drawing each section in its own display case solved
every display case on its own (one solve per case, the structures as
drawn). The own case adds the structures' deflection and still solves
once.

## Time budgets and exit clauses

Nothing may run forever (see the design goals). In code:

```rust
use std::time::Duration;
use ohl_core::budget::{Budget, CancelToken};

let budget = Budget::new()
    .max_iterations(100)                     // exit clause 1: iterations
    .time_limit(Duration::from_millis(50))   // exit clause 2: wall-clock time
    .cancel_token(CancelToken::new());       // exit clause 3: user cancel
let mut run = budget.start();
loop {
    run.step()?;           // returns Err(Stop) explaining why it stopped
    // … one iteration …
    # break;
}
# Ok::<(), ohl_core::budget::Stop>(())
```

Guidelines:

1. **Estimate** the expected duration of every potentially slow function and write it in its documentation.
2. Set the limit with a safety margin (≈10× the estimate) so that hitting it means a real problem.
3. When a limit is hit, **report why**: which limit, iterations done, elapsed time, and the solver's last state (e.g. residual). This is what lets us understand and fix the cause.
4. Never return an unconverged result as if it were valid.
5. Inner loops of microseconds (an element's Newton iteration, a 1-D search inside a solve) take an iteration limit only; the enclosing solve keeps the time limit and the cancel token. A run reads no clock without a time limit; with one it reads a shared counter kept from the clock once a millisecond (`ohl_core::budget::CLOCK_TICK`), so a time limit is noticed within about a millisecond, early or late (2026-10-26: reading the clock on every iteration cost a few per cent of a wire solve).

## Build profiles

- `dev` (debug builds and tests): the workspace's crates lightly optimised (`opt-level = 1`, since 2026-11-17: the finite-element, clearance and jumper tests ran minutes each unoptimised; the whole test run went from 899 s to 185 s with the same results — Rust does no fast-math, so the same IEEE operations — and debug assertions kept) with line tables only (`debug = "line-tables-only"`: backtraces keep their files and lines, the build folder is several GB smaller and links are faster), the dependencies optimised (`opt-level = 2`) without debug information. For a debugger session with variables, build with `CARGO_PROFILE_DEV_DEBUG=true`.

  **Running the tests:** the full check (`tools/check.sh`) runs them with [cargo-nextest](https://nexte.st) when it is installed (`cargo install --locked cargo-nextest`): the test programs side by side instead of one after another, then the doc tests (which nextest does not run) with `cargo test --doc`. Measured 2026-11-17 on a 10-core M1 Max, 2 749 tests: one after another about 1 030 s, side by side 899 s, side by side with `opt-level = 1` 185 s. Each step of the check prints its seconds.
- `release`: what is shipped (thin LTO, one codegen unit): the slowest to build.
- `bench-fast`: release optimisation without LTO, 16 codegen units — for local timing runs (`cargo test --profile bench-fast -p ohl-clearance --test zone_speed -- --ignored --nocapture`), much faster to build; its numbers are close to `release` but not the shipped binary's. Results do not depend on the profile.

## Calculation level 4: how it is made fast (2026-11-17)

Calculation level 4 ([theory](../theory/structure-flexibility.md#level-4-the-structures-in-full)) solves every flexible structure in full in every pass of every case: its P-Delta solve (the tension-only members' active set warm-started: a first-order check of the set, then P-Delta, typically 4–6 iterations of one factorisation each) and the condensation of its tangent at the solution (one more factorisation, then a unit load per attachment direction: up to some hundred right-hand sides for a tower of 34 points). The structures of a pass are solved side by side over the cores; between passes the line solve and the interface Newton step run alone. The rule (*quality before speed*): **no computed digit may change** — every step below was compared bit for bit with the solver before it (`format!("{:?}")` of the structure loads, durations left out) on the example line and on a real line's five load cases, and each is pinned by a test.

**Where the time went** (a real line with some seventy lattice towers of thousands of members, 4 000–7 000 equations each; its structure loads in five load cases at level 4; shares of the time in the structures' answers, from `sample` profiles):

| | before | after |
|---|---|---|
| the factorisations of the P-Delta solves (failed tries included) | ~50 % | ~56 % |
| a failed try's mechanism (inverse iteration) before the joints are held | ~6 % | ~2 % |
| the residual's product K·u, the substitutions, the assembly | ~13 % | ~17 % |
| the tangent's condensation | ~31 % | ~24 % |
| — of which the held-to-ground check (a whole K·u per unit load) | ~12 % | under 1 % |

The shares after are of a smaller whole: the processor time of the run fell to about two fifths.

**What was done** (all exact):

1. **The skyline kernels** (`ohl_structures_fe::skyline`). Each sum is the textbook loop's — the same terms, added in the same order, from the same start — but eight independent sums run side by side, one per lane of the vector units: the rows of eight columns in the factorisation (their factors kept interleaved row by row, a lane on a row its sum does not take left as it is), eight right-hand sides of a condensation's unit loads (interleaved likewise), and the product's own row sum in a register. Rust does no fast-math (no reordering, no fused multiply-add), so the digits are the textbook loop's; `kernels_are_the_textbook_loops_bit_for_bit` compares 400 profiles (ragged, definite, indefinite, singular, signed zeros). On a tower-sized matrix (`kernel_speed`: 4 000 equations, columns some 70 high; `cargo test --profile bench-fast -p ohl-structures-fe --lib kernel_speed -- --ignored --nocapture`): the factorisation 3.9 ms (the textbook loop 7.5 ms), 30 right-hand sides solved together 3.5 ms (one by one 7.4 ms), the product K·u 0.2 ms (1.3 ms).
2. **The held-to-ground check** of a condensation (a point's unit load must not be carried by a joint held to the ground) took a whole product K·u per unit load to read a few of its rows; it now forms only those rows, each the same sum in the same order (`Skyline::row`, `mul_row`).
3. **What a structure's solves have in common** (`ohl_structures_fe::solve::Memo`, kept in each `FullModel`): a first iteration that failed before the joints were held — a mechanism, or unstable — is not factorised again when its matrix is made of the same (the members left out, their forces, P-Delta; never the loads); and the first-order factors that the P-Delta solve's first iteration takes again (the same matrix while no member carries a force) are reused when the matrix assembled is the same bit for bit (kept only within one solve: a few MB for a large tower). `the_memo_changes_no_digit` solves a stabilised X panel under loads that switch its diagonals with and without the memo.
4. **The passes' order**: the structures are started the longest first (their last solve's time; the first pass the stringing state's), so no long one is left alone at the end of a pass.
5. **The interface Newton step** (`ohl_line::solve::flexible`): each structure's flexibility multiplied the whole width of the wires' stiffness (3 × all points); it now multiplies only the columns that reach its points — a zero column adds nothing, and the columns alone are the whole product's bit for bit on the matrix library's same path (`the_block_product_is_the_whole_one`). On a line of 4 400 unknowns: 0.24 s to 0.06 s a pass.

**Measured** (bench-fast build, 10-core M1 Max; another agent's builds and tests on the machine at the same time — runs interleaved, the load average given):

| | before | after |
|---|---|---|
| the example line's structure loads at level 4 (five load cases), `ohl line … --load-cases … --calculation-level 4` | 56 ms | 56 ms |
| its weather-case run at level 4 (five cases, the whole command) | 0.21 s | 0.21 s |
| a real line's structure loads at level 4 (five load cases, about seventy lattice towers of thousands of members): processor time | 1 | about 0.42 |
| the same, wall time, at a load average of 8–15 | 1 | about 0.5 |
| the same against level 3 on the same line (wall, interleaved) | about 3.4× level 3 | about 2.2× level 3 |
| that line's structure loads at level 3: processor time, wall time | 1, 1 | about 0.65, about 0.8 |

The example's three flexible structures are small (some hundred members): their full solves take about a millisecond per case, so its level 4 is its line solves, unchanged. Levels 2 and 3 take the same kernels (the structure checks, the condensations, the interface step): their results were compared too (both lines, bit for bit) and are faster as well.

**Not built: faster, but changing digits** (awaiting a decision; each would give results within the solver's tolerances, not the same bits):

- *The tangent only where the Newton step needs it*: in the pass that converges it is never used (about a third of the answers). But a structure whose tangent is refused at its converged solution (unstable at the last step, a point carried by a joint held to the ground) is reported failing today; computed lazily it would not be, in that last pass. Expected: about a third of the condensations, some 8 % of level 4.
- *P-Delta started from the last pass's displacements and forces* instead of from zero: about half the P-Delta iterations, some 30–40 % of level 4; the solution differs within the solver's tolerance (10⁻⁹ of the loads).
- *The first-order check of a warm-started active set skipped* (straight to P-Delta with the last pass's set): one factorisation of some six per answer, about 10–15 %; a set the first-order check would switch is then found only by P-Delta — rarely another settled set.
- *The last P-Delta factorisation taken as the tangent* (one iteration behind the converged state, within the tolerance): one factorisation per answer, about 15 %; the Newton steps, and so the converged state's last digits, change.
- *A frozen tangent across passes* (modified Newton): the condensation once per case, about 20 % — possibly a pass more.

**Exact, but costing memory**: the first-order factors kept across passes and cases (the first-order matrix of a structure with the same active set is the same in every pass): one factorisation of some six per answer (about 10 %), at about 5 MB a tower kept for the whole run (some 350 MB on a line of 70 towers).

## Magnetic field: performance

*Moved here from the theory page [magnetic-field.md](../theory/magnetic-field.md) on 2026-11-07: how the computation is made fast, with its measured times.*

What a computation costs and what was done to make it quicker without
changing a computed value (decided 2026-10-29: "make sure to check the
performance"). Measured on 2026-10-29 on the maintainer's laptop (10 cores:
8 performance, 2 efficiency; release build).

**The cost.** Every point asks every straight piece of every wire:
the time is the points × the pieces × the time of one piece at one
point. The line the measurements were made on: 28 km, 7 circuits, 77
spans — **124 000 pieces** (the solver's, every subconductor's).

**One piece at one point, one core:**

| Arrangement | ns |
|---|---|
| piece by piece (`segment_field` summed) | 9.4 |
| per polyline (each vertex's distance once for the two pieces meeting there) | 4.7 |

Both give the same field within rounding (largest relative difference
\\( 3\cdot10^{-15} \\) on the test line, \\( 10^{-12} \\) required by the
tests).

**On all cores, sustained.** A laptop's cores slow down under full load:
a test line of 640 pieces went from 1 280 000 points/s in the first
second to about 600 000 points/s after 5 s, and stayed there. So a run of more than a few seconds goes at
about half the speed of a short measurement; the window's estimates use
the last run's speed, or a short measurement halved before the first run.

**What made it quicker** (each leaves every computed value as it was):

1. The sum per polyline (above): half the time per piece.
2. Points taken in **blocks of 64**: each wire's pieces are read once
   for the block and stay in the processor's cache, instead of the whole
   line's 7 MB of pieces being read again for every point.
3. The threads **take blocks in turn** instead of an equal share each,
   so the quicker cores take more of them.
4. A volume's **fine lattice only where a surface passes** (above):
   about half of it on a real span.

![Point by point, every point reads all the line's pieces; in blocks of 64 points each wire's pieces are read once for the block; the blocks wait in a queue and each thread takes the next](../images/theory/field-blocks.svg)

**Measured on the real line** (1000 A per circuit; one span of about
400 m, ±50 m, from the ground to 10 m over the highest wire; levels 1,
10 and 100 µT; times of the whole command, the line's solution included,
about 1.4 s):

| What | Points computed | Wires modelled | Time |
|---|---|---|---|
| 77 profiles of 101 points (every span) | 7 800 | whole line | 3.5 s |
| one profile, a cut at 1 m (after 1.–3.) | 9 600 | whole line | 2.2 s |
| one profile, a cut at 0.5 m (after 1.–3.) | 38 000 | whole line | 10 s |
| volume at 4 m (and a cut at 0.5 m), before 2. and 3. | 79 000 | whole line | 20 s |
| volume at 2 m (and a cut at 0.5 m), before 2. and 3. | 326 000 | whole line | 85 s |
| volume at 2 m, after | 326 000 | whole line | 67–70 s |
| volume at 2 m and a cut at 0.5 m | 326 000 + 38 000 | within 2 km (17 000 pieces) | 6 s |
| volume at 1 m | 1 740 000 of 4 400 000 | within 2 km | 63 s |

**What the wires modelled change** (`modelled_within`; the whole line's
field computed again at 200 points of the cut or volume):

| Within | Pieces (cut / volume) | Largest change (cut / volume) |
|---|---|---|
| 500 m | 4 900 / 7 900 | 0.55 % / 0.32 % |
| 1 km | 10 200 / 11 500 | 0.085 % / 0.080 % |
| 2 km | 15 700 / 17 200 | 0.024 % / 0.028 % |

**What the volume's step changes** (how far the surfaces lie off their
levels, at 200 points each: nine in ten within / at most):

| Step | 1 µT | 10 µT | 100 µT |
|---|---|---|---|
| 4 m | 0.16 % / 0.7 % | 2.5 % / 28 % | 71 % / 595 % |
| 2 m | 0.05 % / 0.2 % | 0.94 % / 27 % | 15 % / 55 % |
| 1 m | 0.01 % / 0.0 % | 0.27 % / 21 % | 3.7 % / 11 % |

The worst points lie next to the conductors, where the field bends
sharply between lattice points; the 100 µT surface (a tube of some 2 m
around each conductor) needs a step well under its radius.

**Not done, and why:**
- **Leaving out the far wires by default** — it changes computed values
  (a little: see above); it is the user's choice, with its effect
  measured at every run. The whole line stays the default (quality
  before speed).
- **Approximating far wires** (a multipole or a coarser wire far away) —
  it would change computed values without the user choosing it.
- **The GPU** — the field sums currents that cancel far from the line
  (a balanced three-phase line falls as \\( 1/d^2 \\)); single precision,
  all most GPUs offer, would lose digits there.

**Continuity between the views' tiles**. The values are
continuous: every point sums the same pieces of the whole line (or the
same within the distance asked). The drawings are laid on **one path
along a run of spans** (spans following each other along the line):
grids from above and volumes take each run whole, the stations along its
straights, the offsets across them, and at a line angle the offset along
the bisector, mitred (the offset point lies its offset from both
straights), the direction turning evenly along each straight from one
end's to the other's — so the lattice bends with the line, without the
gap on the outside of an angle and the overlap on its inside that boxes
per span left, and the isolines and surfaces run through the structures
unbroken (tested on a bent path: a tube around a bent wire closed but at
the path's ends). Where the offsets would fold over themselves (a very
sharp angle and a wide band) the run is refused with a narrower width
asked for. A level met exactly at a lattice point gives that point's
vertex to every edge through it (no crack; tested).

The structures' magnetic permeability is not modelled (above); the
jumpers and the structures' currents are.

## LiDAR clearance checks: how they are made fast

*Moved here from the theory page [lidar-analysis.md](../theory/lidar-analysis.md) on 2026-11-07: how the computation is made fast, with its measured times.*

LiDAR surveys hold \\( 10^7 \\) to \\( 10^8 \\) points per line, and every
vegetation point meets every position of every case. The work is kept to
the points and wires that can matter; the numbers computed are never
coarsened.

- **Only what can reach.** A point is compared only with the spans within
  its *reach*: \\( c_{\text{req}} + g + b \\) for grow-in, and the tallest
  tree looked for plus its root ball plus \\( A \\) for fall-in. Spans are
  indexed once per position on a plan grid (cells of about the reach), so
  a point meets the few spans near it, not the line.
  As built: each span is indexed once with all its positions (cells of a
  quarter of the reach, at least 10 m).
- **One bound per span before the exact distance.** Each span's positions
  (hot, left, right and the swing arc) fit in a capsule about its axis of
  radius \\( \max R + \) reach; a point outside it is rejected with one
  distance to a segment. Only points inside get the exact distances
  above, each a closed form (no iteration).
  As built: then a bound from **bands** — for every 20 m along the axis,
  how far from the axis and in which directions about it each position
  (and all of the span's together) lies; a position is worked out only if
  its bound can beat the best found. The nearest piece of a solved wire is
  looked for outward from the point's place along the axis, stopping when
  the places alone are further than the best. (The fall-in distance to a
  wire over the hinge circle is found by the Newton steps above, on an arc
  by the bound along the circle — not closed forms.)
- **Cases share the work.** Positions of all cases are gathered per span;
  the point is looked up once and compared with all its span's positions.
  The smallest margin found so far bounds the rest: a case cannot make a
  point worse once its distance exceeds the current worst by the reach.
  As built for fall-in: a tree is worked out fully (circle, resting angle,
  shelter) only when its bound is below 0 (it may count) or below the
  span's worst fall so far (it may be reported); a tree that becomes the
  span's nearest point or enters its worst list is worked out fully
  then. Counts never depend on it (a bound from 0 up never counts).
- **Ground once per point.** The height above the ground (for fall-in)
  comes from the terrain surface once per point; the fall sector's resting
  angle \\( \theta_{\min} \\) is computed only for points that are near
  enough, by stepping along the fall direction at the TIN's resolution.
  Since 2026-12-27 without the ground's whole profile: only its point seen
  highest from the hinge counts, and the wires near a tree lie in nearly the
  same direction from it. The triangles around a tree are gathered once per
  sector of directions (as wide at its end as a triangle's side), each with
  the largest angle it can give in any direction of the sector, the largest
  first; along a direction they are worked out in that order until none left
  can give more than what is found. Where the highest
  ground of the cells a direction runs over (kept with the ground's index,
  4 bytes a cell) stays under the line of sight to the wire point, no triangle
  is looked at. The crossings are those of the profile, bit for bit, and of
  two neighbouring triangles the one the profile keeps; where that cannot be
  told, and at triangles too narrow for it, the profile itself is asked. The
  results are the same to the last bit (tests
  `the_highest_is_the_one_of_the_profile`,
  `the_ground_asked_only_where_it_decides_gives_the_same`).
- **Unbalanced ice only where trees are.** A span is solved with its own
  ice only if vegetation points lie within its reach (most spans over
  fields have none). Spans are independent: they are solved in parallel.
- **Isoclearance by refinement.** \\( c \\) is first computed on a coarse
  grid (e.g. 8 m). Because \\( c \\) cannot change faster than the distance
  moved, a coarse cell whose corner values all exceed the highest line
  drawn by more than its diagonal (times \\( \sqrt{1 + m^2} \\)) cannot hold
  a drawn line and is not refined. Only cells near the wires or near
  low clearance are refined to \\( \delta \\). As built: \\( m \\) is the
  steepest triangle near the cell; rows of cells in parallel.
- **Parallel by tiles.** Points are read tile by tile from the project's
  point cloud (its spatial chunks) and the tiles are processed in
  parallel; results are merged per span. As built: the points are read
  chunk by chunk into memory (13 bytes a point, whole millimetres), then
  checked in blocks of 65 536 points (about a stored chunk) on every
  core (the standard library's scoped threads, as the rest of the code);
  the results merged per span in a fixed order (the same answer whatever
  the threads).
- **Expected cost:** about 1 µs per vegetation point and position set
  today; with the swing arc and a few dozen cases, a line of \\( 10^8 \\)
  points (a third of them vegetation) is expected in minutes on a
  10-core computer, and an isoclearance drawing of a 50 km corridor in
  seconds. Exit clauses: a time limit per run, reported, never a partial
  result shown as complete.

  **Measured** (an invented 10 km line of 25 spans, three phases and an
  earth wire, a million invented vegetation points over ±60 m — a cleared
  strip of ±12 m and trees up to 28 m beyond, an unusually dense share of
  danger trees: 2–12 % of the points; a 10-core computer; the
  ignored test `danger_speed`): one case as before (k = 0) 0.4–0.7 µs a
  point on one thread, 0.08–0.18 µs on ten; one case with k = 0.1
  0.6–1.0 µs (0.1–0.2); one windy case with left, right and the swing arc,
  k = 0.1: 6–12 µs (0.9–2.1); twenty windy cases with their arcs (6000
  positions): 31–90 µs (4.6–14) — most of it the fall-in of danger trees
  against the arcs (the search along the hinge circle). Isoclearance of
  the 10 km corridor (±60 m, lines every 5 m to 40 m, 1 m grid refined
  from 8 m) for the twenty cases: 6–9 s (1.6 million clearances, most
  cells refined: lines run all along a corridor of that width) — a 50 km
  corridor about half a minute, not seconds; one case is about ten times
  faster. On a real line (930 spans of its sections, about 37 km of
corridor ±60 m, 18.7 million vegetation points of 100 million, 10
cores): one case as before, the check 1 s (0.05 µs a point); three cases
— hot, windy with left, right and the swing arcs, iced with unbalanced
ice on every span (930 solves) — with k = 0.1 and A = 2 m: the solves
13–23 s, the check 21–34 s (1.1–1.8 µs a point), the isoclearance
lines 13–14 s (9 million clearances). Exit clauses: `--time-limit` (default an hour) for a run in the
  command line, an hour in the application, checked between blocks and
  rows: an error, never a partial result.

  **Grow-in by a rectangle** (2026-12-25; the same invented line and
  points, 5 m across and up; radially on the same day in brackets), a
  point on one thread and on ten: one windy case left and right 1.3 and
  0.2 µs; with its swing arc 13 and 2.1 µs (6.9 and 1.1); twenty windy
  cases with their arcs 520 and 73 µs (97 and 16). The arcs cost: the
  smallest margin to a band has no closed form, its cells are searched,
  the lowest bound first.

## Clearances: how they are made fast

*Moved here from the theory page [clearances.md](../theory/clearances.md) on 2026-11-07: how the computation is made fast, with its measured times.*

Speed work coarsens nothing computed: every change below gives the
results of before **bit for bit** (`checks::reference`, the tests
`the_point_check_gives_the_results_of_before` and
`the_ground_check_gives_the_results_of_before`, on the example line in
five wind positions, with bundles, 30 000 invented points and ties on
whole metres; the earlier code is kept for them).

- **One measure.** A window checks one measure; the other is no longer
  worked out for every point and piece.
- **Bounds before the exact distance.** A wire piece is passed over
  without its exact distance when the distance to its bounding box (in
  plan within the zone's width, for the vertical) shows that it can give
  neither a smaller clearance than the smallest found nor one below the
  required clearance. Equal clearances keep the first found, as before.
- **The highest ground per cell** (`checks::GroundMax`, 5 m cells in
  tiles of 64 × 64): a piece (radially a sample every 0.5 m) whose lowest
  point is higher above the highest ground near it than the smallest
  clearance so far (and the required clearance) is passed over — for the
  radial, the ground within \\( r = \sqrt{(t + a)^2 + (s/2)^2} \\) of the
  sample (\\( t \\) the threshold, \\( a \\) the allowance, \\( s \\) the
  sample spacing): a triangle nearer in plan is under that ground, one
  farther is more than \\( r \\) away.
- **The reach for the ground, radially**. The radial
  clearance to the ground is kept within the reach \\( R \\) (the
  requirement plus `search_margin`) only, as for the points; a wire
  below the ground always counts. A piece or sample more than \\( R \\)
  above the highest ground within \\( R \\) of it in plan is passed
  over. Before, the smallest clearance so far was the threshold, so a
  wire tens of metres above a valley — every swing-arc line of its span,
  every 0.5 m — searched some 2000 triangles of a fine surface each, for
  a lowest outside the reach that was not exact either (the search
  stopped at \\( R \\) in plan).
- **The last sample's distance**. The distance to a
  surface changes by at most the distance moved, so a sample's lies
  within \\( d \pm m \\) of the last one searched (\\( d \\) its
  distance, \\( m \\) the distance between them): the upper bound
  narrows the search radius, the lower one passes over samples that
  cannot come below the threshold or within the reach — the same
  results.
- **Every core.** The ground check checks the wires in parallel; the
  points are read in blocks of 65 536, each block's stretches worked out
  on every core from the results so far and the results applied in the
  points' order (the same results as one point at a time). The solves
  were already spread over the cores, one wind position each.
- **The points of Checks › Clearances on every core** (2026-12-27; the
  zone's points above were already). The reader numbers the points and
  hands them out in blocks of 65 536; each core has a check of its own and
  remembers with each smallest clearance the number of its point. Put
  together: the smallest, of equal ones the first point's; the counts are
  whole numbers and add up in any order. No sum of lengths is involved. The
  bound by which a wire piece is passed over radially is lowered by a
  thousandth of a millimetre, as the vertical one was: without it, a point
  within rounding of the limit could be counted or not by what came before
  it (test `blocks_on_every_core_give_the_results_of_one_point_after_another`).
- **Its points held in 13 bytes** instead of 32, and in blocks, so that no
  list doubles as it grows (2026-12-27): whole steps of the grid the
  survey's file is written on, counted from the block's first point. Each
  coordinate is worked out again when a block is full and compared bit for
  bit; a block with one that differs is held as it came (LAS and LAZ tiles
  read directly are always held so).

Measured before and after on the invented long line (10 Pa steps, 131
solves, 10⁶ points; one run after the other on the same shared
computer):

| | before | after |
|---|---|---|
| solves | 68 s | 65 s (unchanged) |
| vertical, ground | 91 s | 12 s |
| vertical, points | 103 s (10 000 points a second) | 17 s (58 000 a second) |
| radial, ground | 264 s | 44 s |
| radial, points | 101 s | 15 s |
| the lowest clearances | 13.953, 0.000, 13.975, −0.015 m | the same |

A vertical check of the ground and of 10⁶ points with 10 Pa steps: 262 s
before, 94 s after, 8 s on the swing arc. With 10⁷ points the points'
time grows tenfold (about 20 minutes before, 4 after, 16 s on the arc,
extrapolated). With fine steps on a long line the **solves** are now
the larger part: one solve of every section per pressure and side,
spread over the cores — the swing arc is the remedy.

Ideas left out: *warm-starting each pressure's solve from the previous
one* — the solver stops at its tolerance, so a different start gives a
different (equally valid) position: not the same numbers. *Solving only
the sections near candidate points* — a ground rule has the ground under
every span, and which LiDAR points are near a wire is known only after
the solve; a bound from the still and full positions would rest on the
rigid-swing simplification. *Ignoring the depth and comparing each point
with the line's points only* (suggested for the vertical) —
the vertical clearance is the wire's height over the point's plan
position: taking the nearest polyline point instead of the piece over it
would change the numbers by up to the rise of a piece over half its
length (centimetres on a slope), and the depth is a setting of the rule;
the speed comes instead from the plan box test, which looks at exactly
the pieces within the width.

## Place by station: copies on the whole country (O27.1, 2026-12-12)

Copies of a structure placed by station with Place by station
([user guide](../user-guide/tools-structures.md#place-by-station)),
measured on the synthetic country (12 000 pylons, 50 936 sections, one
project, `ohl synth country --lidar-density 0`, opened as its importing
user `synth`; `bench-fast`, the machine shared with other builds, load
average 7 to 9):

```bash
OHL_BENCH_FILE=copy.ohl OHL_BENCH_USER=synth cargo test --profile bench-fast -p ohl-app station_copies_benchmark -- --ignored --nocapture
# OHL_BENCH_COPIES=N copies (default 200), spread over the longest alignment
```

| Copies (route of 56.2 km) | where they go (each frame) | drawn before Place | command made | placed: session | line taken in place | case shown solved again | placed in all | undone |
|---|---|---|---|---|---|---|---|---|
| 1 | 1.6 ms | 1.1 ms | 2.1 ms | 4.9 ms | 138 ms | 10.0 s | 10.8 s | 10.6 s |
| 198 (2 left out: a structure there) | 1.6 ms | 1.3 ms | 2.9 ms | 28 ms | 140 ms | 9.6 s | 10.4 s | 10.2 s |

The tool's own work (where the copies go, their drawing, the command)
is a few milliseconds; the copies are placed as one edit, taken in place
(not made again whole). **The edit costs the same for one copy as for
198**: almost all of it is the case shown solved again after a
structure is added, about 10 s on the whole country (an edit moving a
structure: 1.4 s in the solver alone, [above](#the-solve-after-an-edit-o42-2026-11-19)).

## Place by station: joining the wires on the whole country (O27.2, 2026-12-12)

A structure put into a strung span joining its wires
([user guide](../user-guide/tools-structures.md#place-by-station)),
measured on the synthetic country as above (12 000 pylons, 50 936
sections, `ohl synth country --lidar-density 0`, opened as `synth`;
`bench-fast`, load average 4 to 7):

```bash
OHL_BENCH_FILE=country.ohl OHL_BENCH_USER=synth cargo test --profile bench-fast -p ohl-app station_join_benchmark -- --ignored --nocapture
```

On the longest alignment: a copy of a suspension structure put into a
strung span (its wires clamped in), a copy of a dead-end structure into
another (its sections split), 50 copies of the suspension structure
every so many metres over strung spans.

| | sections changed / new | what it joins (each frame the window changes) | command made | placed: session | line taken | case shown solved again | placed in all | undone |
|---|---|---|---|---|---|---|---|---|
| one suspension join | 4 / 0 | 18.5 ms | 18.9 ms | 6.2 ms | in place, 142 ms | 10.3 s | 11.1 s | 10.6 s |
| one dead-end split | 4 / 4 | 19.0 ms | 20.2 ms | 1.8 s | whole, 559 ms | 10.6 s | 13.0 s | 12.6 s |
| 50 copies joined | 28 / 0 | 29.3 ms | 31.1 ms | 145 ms | in place, 141 ms | 11.0 s | 11.9 s | 10.6 s |

What the window joins and the command are some 20–30 ms, made again
only when the window changes (kept while it does not). The edit costs
as placing a structure without joining ([above](#place-by-station-copies-on-the-whole-country-o271-2026-12-12)):
almost all of it the case shown solved again. **A split goes the
session's whole way** (1.8 s more, and the line taken whole): on this
line the circuits are given only by the sections' names, and a section
added there is taken by the session's whole way (as when String wire
adds one); a line with circuits as objects takes it in place.

## Stringing charts on the whole country (O30, 2026-12-12)

The stringing chart and a pull's clipping offsets
([user guide](../user-guide/stringing-charts.md)), measured on the
synthetic country (12 000 pylons, 50 936 sections, 102 110 spans, made
in memory by `ohl_synth::country`, the weather cases of the example;
`bench-fast`, 5 threads — the window's default, half the computer's —,
the machine shared with other work, load average 4 to 6):

```bash
cargo test --profile bench-fast -p ohl-construction --test country_speed -- --ignored --nocapture
# OHL_BENCH_SECTIONS=N (every k-th section; default every one), OHL_BENCH_STATES=blocks,initial,…,
# OHL_BENCH_THREADS=N, OHL_BENCH_PYLONS=N
```

| Chart, −20 to 80 °C every 5 °C (21 temperatures) | sections | time | per section and temperature, one thread | not made |
|---|---|---|---|---|
| Initial, in the blocks (the default) | 50 936 (every one) | 317 s | 1.48 ms | 1 355 sections (2.7 %) at some temperature |
| Initial, as solved | 50 (every 1 000th) | 6.9 s | 32.9 ms | 0 |
| Initial, as solved, before the lookups were opened | 50 | stopped after 3 min | about 1 s | — |

The whole chart in the blocks: 2 060 100 rows; its CSV 285 MB in 2.3 s,
its HTML page 405 MB in 1.5 s (for a whole country take the CSV; the
page is for the sections of a pull or a circuit).

**The lookups.** A section solved outside a line solve searched the whole
line for every jumper end (`jumper::end_loads_on` → `first_section_at`
→ `sections_at_points`, found by sampling): about 1 s per section and
temperature on the country. Each thread of the chart now runs inside
`ohl_line::lookups::indexed` (the line's lookups made once per thread,
the same answers bit for bit, tested against the solve and the Sagging
panel): 33 ms, 30 times faster. No core change.

**Not made.** The sections not made fail the Sagging panel itself at
that temperature; the chart says which, and makes the rest. Until
2026-12-12, 1338 sections did, "the stretch of the wire … did not settle
in 50 passes" (a two-value cycle of rounding); with the stretch's second
stop ([theory](../theory/sagtension.md#the-wires-own-weight-is-conserved))
none, every result made before the same bit for bit, the time the same
(every section, −20…80 °C step 5, 8 threads, load 2–7: 209.5 s before,
210.0 s after; 1669 s and 1671 s of CPU).

**The window.** Before Run it estimates from these numbers (2 ms in the
blocks, 35 ms as solved per section and temperature, on half the
threads), then from the last run; a bar with the time left while it
runs. The results show one row per section and one section's chart at a
time, so the whole country stays usable. A pull of 50 sections (88
structures): 0.12 s; finding how far a pull goes from a section: about
80 ms (the line's conductor paths).

## Stakes, legs and guys on the whole country (O30.3–4, 2026-12-12)

The Staking table's stakes, legs, extensions and sheets
([user guide](../user-guide/staking-table.md#stakes)), measured on the
synthetic country (12 000 pylons made in memory by `ohl_synth::country`,
every structure given the example's lattice tower type-02 with eight leg
extensions of its own height, on foundations 0.3 m high, the country's
heightfield as the ground; `bench-fast`, 5 threads, load average 3 to 6):

```bash
cargo test --profile bench-fast -p ohl-construction --test country_speed staking_on_the_country -- --ignored --nocapture
```

| Step | Time | Size |
|---|---|---|
| Staking table (`ohl_line::staking`, before) | 2.24 s | 14 127 rows, 48 000 feet, 62 127 ground heights |
| Legs, guys and the extension to choose | 0.08 s | 48 000 legs, 99 ground heights per structure (9 extensions tried) |
| Stakes | 0.25 s | 116 052 points |
| CSV (stakes and legs) | 0.23 s | 18.3 MB |
| Sheets of every structure | 0.79 s | 88.9 MB of HTML |

The window's run on the whole country takes about 3.3 s, most of it the
staking table as before; a bar shows it and **Stop** keeps the previous
results, so no estimate is shown before Run. Choices: 7 682 kept, 4 317
deeper than asked (on a slope the uphill foot is in the ground: leg
extensions lower legs only), 1 with no extension reaching. The stakes
first looked each structure up by name in the line (`Line::structure`,
a search outside a solve): indexed once per run instead. Sheets of a
whole country are for a few structures at a time (from, to); the page
of every one is 89 MB.

## Survey codes (O28 part 1, 2026-12-12)

The synthetic country has no survey file (its ground is built from
LiDAR), so the survey codes change no run time there. Measured instead
on an invented survey file of 10⁶ points (a 1.6 × 0.8 m grid, codes
`GND` 97 %, `ROAD` 2 %, `XW` 1 %), `ohl line` on the example line with
`--terrain` and `--clearance 7` (optimised dev build, load average 3 to
4), the ground step as `ohl line` prints it and the peak memory:

| Run | Ground step | Whole run (user) | Peak memory |
|---|---|---|---|
| Before (main b5c255b7: every point ground) | 1.4 s | 1.50–1.52 s | 359 MB |
| No survey codes (the standard classes; every point ground, the codes listed) | 1.5 s | 1.55–1.57 s | 336 MB |
| The example's codes (`survey-codes.ohlc`: 29 800 object targets, 10 000 out of the TIN, 970 200 coded ground points) | 1.5 s | 1.54–1.55 s | 390 MB |

The sorting is one pass over the points, each distinct code matched
against the entries once (`split_owned`), the points that stay ground
kept in their own buffer (no copy: less memory than before, the file's
text dropped before triangulating); a target holds its code shared
(56 bytes a target). The desktop keeps the points read, to sort them
again when the codes change (milliseconds for the example's 2 960
points; about 0.1 s and the triangulation, about 1.4 s, for 10⁶).

## Survey points kept with a surface (O37 part 1, 2026-12-12)

The synthetic country has no surveyed surface (its ground is built from
LiDAR): no run time of it changes. Measured on an invented surface of
10⁶ survey points (a 2 m grid, codes `GND` and `ROAD`; release build,
`survey_of_a_million_points_measured`, load average 2 to 3):

| Step | Time |
|---|---|
| Triangulating the points on (the stored mesh) | 0.76 s |
| Storing the surface with its points (compressed) | 0.35 s |
| Reading the mesh alone (`Session::surface`: what opening a project read before; the survey part is not decoded) | 0.08 s |
| Reading the survey points (`surface_survey`: what opening reads now when the surface is the ground; then sorted and triangulated, about 1.4 s for 10⁶ as for a survey file) | 0.11 s |
| One point changed (`change_survey`: checked, the mesh triangulated again, stored, logged) | 1.2 s |
| Project file | 61 MB |

Opening a project whose ground is a surveyed surface triangulates its
ground points (about 1 s per 10⁶ points) instead of reading a mesh
(0.08 s): for the surveys of some thousand points a project usually has,
milliseconds. A change costs a triangulation of the survey; the log
entry holds only the points changed.

## Contour lines (O37 part 2, 2026-12-12)

A surface of the synthetic country's ground (seed 1, a 2 km × 2 km
square on a 2 m grid: 1 002 001 points, 2 000 000 triangles, heights
680.6–815.9 m), release build, load average 5
(`contours_of_a_million_points_measured` in `ohl-cli`'s tests; the
surface triangulated in 0.74 s first):

| Interval | Lines | Points | Made | DXF | Shapefile (zipped) |
|---|---|---|---|---|---|
| 5 m | 39 | 55 394 | 0.014 s | 4.2 MB, 0.03 s | 0.6 MB, 0.03 s |
| 1 m | 191 | 278 816 | 0.053 s | 21.3 MB, 0.16 s | 3.1 MB, 0.16 s |
| 0.5 m | 378 | 556 881 | 0.102 s | 42.1 MB, 0.32 s | 6.3 MB, 0.32 s |
| 0.25 m | 757 | 1 113 910 | 0.201 s | 85.3 MB, 0.65 s | 12.5 MB, 0.64 s |

Linear in the levels crossed. The desktop makes them in the background
once per surface and settings (the example project's survey: 40 lines
at 1 m in under 10 ms) and draws a thinned copy when zoomed out, so a
frame draws at most about one point per pixel and a half of each line.
The new survey formats (DXF, shapefile, KML) read as fast as their files
(one pass) and then cost what a CSV survey costs (part 1 above); no
other run time changes.

## Reports (O34 part 3, 2026-12-12)

The wire clearance report's cross-sections, on the same synthetic
country (12 000 pylons, 50 936 sections, 102 104 spans, the case
*everyday*; optimised build, load average 2 to 7). A wire clearance
check records at most one finding per rule, measure and wire (pair);
the timing run cuts one per wire, each against the next wire of the
list at both middle points (the most a check records), as the check
does when it records a finding, then adds the wires crossing the plane
and the ground (the corridor TIN of part 2) for the worst 1000.

```bash
OHL_BENCH_PART=3 cargo test --profile bench-fast -p ohl-reports --test country_speed -- --ignored --nocapture
```

| Step | Time |
|---|---|
| The cross-section at each finding (`wire_cut::cut`, the plane and the other wire's piece) | 98 ms for 102 104 findings (1.0 µs each) |
| The wires' index in plan (`wire_cut::WireIndex::new`, once per wind position) | 12 ms (102 104 wires) |
| The wires crossing and the ground for the worst 1000 (`add_wires`, `add_ground`) | 9.4 ms |
| The report's rows and page (102 104 rows, 1000 drawings) | 0.49 s, 53 MB |
| Its shapefiles | 2.2 s, 11 MB |

The internal clearance report's views (`internal_view::views`) are not
timed on the country: its structures have no type, so no body, and the
check says them NOT CHECKED. On the typed example (3 structures, 30
rows below an invented 3 m rule) the whole `ohl report internal` —
solve, check, views and page — takes 0.07 s in a debug build; a view
clips one structure's members and the wires found by their boxes in
plan against its box.

## Reports (O34 part 2, 2026-12-12)

The clearance report with its cross-sections and the wires' heights
above the ground, on the same synthetic country (12 000 pylons, 50 936
sections, 102 104 spans, the case *everyday*; optimised build, 5
threads, load average 2 to 4). The ground a corridor TIN: each
structure's base and four points 150 m off it, no triangle side above
500 m (60 000 points) — a TIN over the hull of the bases alone holds
triangles kilometres wide, which the ground clearance check's 5 m
raster (`checks::GroundMax`) then fills cell by cell for minutes; no
survey has such triangles.

```bash
OHL_BENCH_PART=2 cargo test --profile bench-fast -p ohl-reports --test country_speed -- --ignored --nocapture
```

| Step | Time |
|---|---|
| The wires' heights above the ground (`heights::add_wires`, one ground profile per wire piece, the sections side by side) | 0.66 s for 102 104 spans (0.03 ms per span on one thread); its page 0.15 s, 29 MB |
| The vertical check, a ground rule of 30 m (every span below: 96 177 findings) | 79 s |
| … of which the cross-sections kept (`zone_cut::cuts`, the worst 1000) | 0.17 s (0.17 ms each) |
| The clearance report's rows and page (96 177 rows, 1000 drawings) | 0.49 s, 47 MB |
| Its shapefiles | 2.5 s, 15 MB |

Two lookups were linear in the sections at first: the rows' and the
wires' section by id (`Line::section_by_id`, `span_structures`) without
the line's indexed lookups — the page took 67 s and the wires 8.8 s; both
now run inside `ohl_line::lookups::indexed`. The window's estimate before
the first run takes `reports::SECONDS_PER_DRAWING` (0.5 ms per drawing).

## Reports (O34 part 1, 2026-12-12)

The line summary, the criteria report and the structure heights
(`crates/ohl-reports`) on the synthetic country: 12 000 pylons, 50 936
sections, 102 104 spans, the example's weather cases, the case
*everyday*; optimised build, 5 threads, load average 6 to 11:

```bash
cargo test --profile bench-fast -p ohl-reports --test country_speed -- --ignored --nocapture
```

| Step | Time |
|---|---|
| The case solved (`solve_line`, when the model has not solved it) | 15.8 s, 50 934 of 50 936 sections |
| Line summary: spans, structures, statistics | 2.1 s |
| … with the sagging data (`chart::section_chart` at the stringing temperature, in the blocks) | 22.5 s (about 2.0 ms per section on one thread; 61 sections not settled by the Sagging panel, said per section) |
| … with the wire lengths (`solve::clip_lengths`, as the bill of materials) | 21.5 s (about 1.9 ms per section on one thread; 3 not made, said) |
| Its HTML page | 0.35 s for 70 MB; 0.51 s for 101 MB with the sagging data |
| Its shapefiles (zipped) | 8.0 s, 153 MB |
| Structure heights with the page | 14 ms |

The sections are made in parallel inside the line's indexed lookups, as
the stringing charts; nothing of the solve is changed or repeated beyond
what the Sagging panel and the bill of materials do. The window's
estimate before the first run takes these times per section
(`reports::SECONDS_PER_SECTION`, `SECONDS_PER_SOLVE`).

## LiDAR points withheld and changed (O41, 2026-12-13)

The synthetic country's LiDAR sample (its four sample tiles, 16
points/m²: 4 194 304 points, levels of detail built) stored in a project
of the synthetic line; actions through the session as the Edit window
sends them (`measure_points_withheld`, an ignored test of `ohl-app`;
release build, Apple M-series, 10 cores, load average 2.1):

| Points | Withhold | Restore (undo) | Class change | Its undo | Log entry |
|---|---|---|---|---|---|
| 10⁵ | 0.061 s | 0.093 s | 0.068 s | 0.090 s | 0.76 MB (7.6 bytes a point) |
| 10⁶ | 0.61 s | 0.89 s | 0.72 s | 1.11 s | 7.5 MB (7.5 bytes a point) |

- The estimate before Apply takes 1.5 s per 10⁶ points (above the
  slowest measured: over rather than under); from 10⁵ points (about
  0.1 s) on the action runs in the background with progress and Stop.
- Reading the whole cloud, as a check reads it: 27.6 ms before, 22.0 ms
  with 10⁶ points withheld (fewer points read; withheld points cost a
  reader nothing — they lie in other blocks).
- The project opened (the model, the cloud read, the ground built from
  it): 200 ms before, 142 ms with 10⁶ points withheld.
- A log entry of 5 × 10⁶ points (one action's limit) is some 37 MB, within
  a server message's 64 MB.

## Selecting LiDAR points (O41 phase 2, 2026-12-13)

The same cloud (4 194 304 points, chunks of 64 m) and a ground surface
built from its ground class as the project builds one; a diamond-shaped
area round the cloud's centre (its edges across the blocks), with and
without a height band from −2 to 60 m above the ground
(`measure_lidar_selection`, an ignored test of `ohl-app`; release build,
load average 3.1):

| Points in the area | Count (area only) | Blocks read / whole / skipped | Count with the band | Read for Apply | Changes made |
|---|---|---|---|---|---|
| 100 098 | 2.9 ms | 4 / 0 / 108 | 4.6 ms | 4.6 ms | 2.0 ms |
| 978 900 | 9.4 ms | 33 / 4 / 75 | 24.9 ms | 23.9 ms | 13.1 ms |

- The selection itself is not what takes time: a selection of 10⁶
  points is found in some 25 ms, against about 1.5 s to apply the
  action (above). No display was coarsened; every point is decided.
- The window's frame while a preview runs in the background (the whole
  cloud with a band): median 0.95 ms, slowest 2.5 ms (the harness's
  frames, without the 3D view's drawing) — the preview never holds a
  frame.

## Duplicate LiDAR points and overlapping tiles (O41 phase 3, 2026-12-13)

The synthetic country's LiDAR sample (four tiles of 256 m at 16 points
per m², 4 194 304 points, chunks of 64 m), with duplicates planted after
it: an exact copy of every 1000th point, a copy of every 3001st of
another class, a point 3 mm above every 2003rd — 4 201 992 points in all
(`make_measure_duplicates_cloud`, an ignored test of `ohl-app`). Release
`ohl`, load average 4–5, `/usr/bin/time -l`:

| Run | Time | Peak memory (process) |
|---|---|---|
| `ohl pointcloud dedup --report-only` (68 chunks, 1 578 points near an edge) | 0.20 s (1.25 s the first run, the file read from disk) | 250 MB |
| `ohl pointcloud dedup` withholding the 4 196 exact copies | 0.68 s | 387 MB |
| import of a 256 m tile of 1 050 496 points over the cloud, `--overlap add` | 0.50 s | 108 MB |
| the same, `--overlap skip-duplicates` (all 1 050 496 skipped) | 0.50 s | 91 MB |
| the same, `--overlap replace` (1 050 498 stored points withheld first) | 0.89 s | 378 MB |

Found: 4 196 exact copies (the 4 195 planted and one in the sample),
2 798 points at a place shared with another class (the 1 398 planted
pairs and one), 4 455 near points (the 2 095 planted pairs and pairs of
the sample's own points within 5 mm). The search holds about 10⁶ points
at a time (some 100 bytes each while sorted) whatever the cloud's size;
the window's estimate before *Find duplicates* takes 0.3 s per 10⁶
points (the first run). Counting the overlap before an import (the
footprints from the headers, the stored points in them) is part of the
times above; the exact duplicates among the files' points read the
overlapping files once more (about the import's own reading time).
Nothing was coarsened.

## The jumpers solved faster (2026-12-16)

The jumpers' rod solves, after
[O17's question 28](#o17s-questions-28-and-29-the-jumpers-rod-solve-and-the-circuits-lookups-2026-12-11),
step by step
([decision log](decisions.md#2026-12-16-built-the-jumpers-solved-faster-every-result-the-same)):
a large network of 9 713 sections and 9 312 jumpers, 8 035 of them given
by their sag at 10 °C, solved by `ohl line` from nothing (each cut),
`bench-fast` builds one after the other with other work on the machine
(load average 10–66 on 10 cores), so the processor time is the one to
compare. Processor time, then time waited, of the whole command:

| Build | Still air, 10 °C | Wind 600 Pa, 10 °C | Ice 20 mm, −5 °C |
|---|---|---|---|
| Before | 550 s, 86 s | 614 s, 89 s | 552 s, 82 s |
| The band of the matrix alone | 323 s, 50 s | 369 s, 55 s | 345 s, 51 s |
| and the cut's last solve taken for the case | 285 s, 45 s | 364 s, 54 s | 328 s, 48 s |
| and each end section solved once | 227 s, 35 s | 346 s, 59 s | 307 s, 56 s |

The results of every section and jumper, written with every digit, are
the same file byte for byte before and after each step in all three
cases.

The cut's last solve serves only in the still air the jumpers are cut in:
in wind and ice the case asks for other solves (the differences there are
the machine's other work).

With the sections kept, not one section is solved only for the cuts in
the still air (the line's own solves serve them all), and some 8 800 in
wind or ice, where before every jumper had those at its ends solved.
The process's largest memory stays the same (about 675 MB).

## The jumpers' cut lengths kept between runs (2026-12-16)

The same network and command as
[above](#the-jumpers-solved-faster-2026-12-16), with the cut lengths kept
on disk ([how](../user-guide/calculation-options.md#the-jumpers-cut-lengths-kept-between-runs),
[decision log](decisions.md#2026-12-16-built-the-jumpers-cut-lengths-kept-between-runs)),
one run after the other with other work on the machine (load average
53–100 on 10 cores):

| Run of `ohl line` | Processor time | Time waited | of it the jumpers |
|---|---|---|---|
| Still air, 10 °C, no file yet (8 036 lengths found and kept) | 180 s | 48 s | 35 s |
| Still air again, the lengths taken | 59 s | 11 s | 3.3 s |
| Wind 600 Pa, the lengths taken | 100 s | 22 s | 6.3 s |
| Ice 20 mm at −5 °C, the lengths taken | 70 s | 22 s | 4.3 s |
| Still air, a byte of the file changed (worked out again, the file written new) | 177 s | 53 s | 39 s |

OHL-Design opens the project (its first case, 15 °C, solved) in 41 s
(234 s of processor time) the first time and in 11 s (59 s) the next
times; reading the file is part of it, writing it takes 2 ms.

Without the file wind takes 346 s of processor time and ice 307 s (the
table above). The results, written with every digit, are the same file
byte for byte in every run. The file takes 193 kB (24 bytes a length);
full, with 250 000 lengths, 6 MB.

## The jumpers' damping (2026-12-16)

How the damping of the rod's Newton steps follows them
([theory](../theory/jumpers.md#the-damping-of-the-steps),
[decision log](decisions.md#2026-12-16-built-the-jumpers-solves-finished-and-faster)):
the same network and command as
[above](#the-jumpers-solved-faster-2026-12-16), each jumper cut from its sag
(no kept cut lengths), and a larger one with 26 056 jumpers. `bench-fast`
builds, one run after the other with much other work on the machine (load
average 20–70 on 10 cores): the processor time of the whole command is the
one to compare.

| Network | Case | Before | After |
|---|---|---|---|
| 9 312 jumpers | still air, 10 °C | 177 s | 56 s |
| | wind 600 Pa, 10 °C | 280 s | 138 s |
| | ice 20 mm, −5 °C | 243 s | 119 s |
| 26 056 jumpers | still air, 10 °C | 524 s | 169 s |
| | wind 600 Pa, 10 °C | 815 s | 398 s |

The constants, varied one at a time (9 312 jumpers, still air: some 57 000
rod solves):

| After a whole step | Share that leaves it | After a shorter step | Newton steps |
|---|---|---|---|
| **× 0.01** | **0.25** | **× 10** | **599 000** |
| × 0.1 | 0.25 | × 10 | 637 000 |
| × 0.03 | 0.25 | × 10 | 604 000 |
| × 0.003 | 0.25 | × 10 | 617 000 |
| × 0.001 | 0.25 | × 10 | 620 000 |
| × 0.0001 | 0.25 | × 10 | 630 000 |
| × 0.01 | 0.5 | × 10 | 638 000 |
| × 0.01 | 0.1 | × 10 | 910 000 |
| × 0.01 | 0 | × 10 | 3 085 000 |
| × 0.01 | 0.25 | × 3 | 736 000 |
| × 0.01 | 0.25 | × 100 | 628 000 |

The jumpers' shapes and tensions are the same in every row, within 10⁻⁶ m
and 10⁻³ N, but for six jumpers: four that can rest in two shapes (one or
two of them change theirs from row to row), one refused as not converged
that × 0.0001 and the share 0 solve, and one that the share 0 alone does
not solve.

## The jumpers' shape of lowest energy (2026-12-17)

Without wind a stiff jumper is solved from several starts and its shape of
lowest energy taken
([theory](../theory/jumpers.md#a-second-shape-in-still-air),
[decision log](decisions.md#2026-12-17-built-a-jumpers-shape-without-wind-is-the-one-of-lowest-energy)).
The networks, the command and the builds are those of the section above;
"the damping" is its last column.

| Network | Case | Before both | The damping | Lowest energy too |
|---|---|---|---|---|
| 9 312 jumpers | still air, 10 °C | 177 s | 56 s | 62 s |
| | wind 600 Pa, 10 °C | 280 s | 138 s | 149 s |
| | ice 20 mm, −5 °C | 243 s | 119 s | 127 s |
| 26 056 jumpers | still air, 10 °C | 524 s | 169 s | 187 s |
| | wind 600 Pa, 10 °C | 815 s | 398 s | 433 s |

On an existing line with 526 jumpers, 93 of them on helping strings, the
whole command takes 3.3 s instead of 2.8 s of processor time in still air
(4.8 s instead of 4.1 s in the wind).

Four starts more cost so little because they are bent into the clamps'
directions (4 to 8 Newton steps instead of 10 from the hinged catenary)
and stop as soon as they come within 10 mm of a shape already found.
Starts of the catenary itself turned about the jumper's chord took 17 to
76 steps each and found the same shapes.

## Both shapes of a jumper in the wire clearances (2026-12-17)

A jumper that can rest in two shapes without wind is a second wire in the
wire clearances
([theory](../theory/jumpers.md#who-looks-at-both-shapes)). Measured on a
network of 46 routes (3 665 structures, 9 713 sections, 9 312 jumpers, ten
of them with two shapes), one case in still air, one rule of 3 m between
the line's wires, every route; the builds before and after in turns, three
runs each, other programs at work on the computer:

| | Before | After |
|---|---|---|
| Wire clearances window, the check with its solve | 34.8 to 35.7 s | 19.2 to 20.3 s |
| `ohl line` with the rule, processor time (one run each) | 75 s | 77 s |

The window is faster because the second shapes were a position of their
own: for the sake of ten jumpers every wire of the network was checked
twice. As wires beside the others they add only their own pairs.
`ohl line` checked one shape alone before; the 2 s are within what two runs
of one build differ by on this computer.

## Only the routes worked on calculated (2026-12-16)

A large network of 10 210 structures, 27 155 sections and 26 056 jumpers on
139 routes, opened in OHL-Design with its routes ticked in View › Working on
([what the views calculate](../user-guide/working-on.md#what-the-views-calculate),
[decision log](decisions.md#2026-12-16-built-only-the-routes-worked-on-are-calculated-for-the-views)),
five weather cases, the first shown. Time waited, and processor time in
brackets; `bench-fast` builds one after the other with other work on the
machine (load average 22–43 on 10 cores), so the processor time is the one
to compare:

| | Before, whatever is ticked | 1 route | 5 routes |
|---|---|---|---|
| Sections calculated | 27 155 | 397 | 755 |
| Opening, the first case solved, no jumper cut lengths kept yet | 24 s (161 s) | 3.3 s (6.3 s) | 3.2 s (8.5 s) |
| Opened again, [the lengths kept](#the-jumpers-cut-lengths-kept-between-runs-2026-12-16) | 34 s (106 s) | 2.5 s (4.6 s) | 2.5 s (5.9 s) |
| Another weather case shown | 15–20 s (104 s) | 0.5 s (2.4 s) | 0.5 s (3.8 s) |
| A tower moved (one command) | 3.1–5.3 s (3.3 s) | 0.8 s (0.8 s) | 0.8 s (0.8 s) |
| The same undone | 3.1 s (2.5 s) | 0.8 s (0.7 s) | 0.7 s (0.6 s) |
| One step of dragging a tower | 2.7–4.1 s (2.2 s) | 0.2 s (0.2 s) | 0.2 s (0.2 s) |
| One route more ticked | nothing to solve | 0.6 s (2.6 s) | 1.7 s (13 s) |

- With every route worked on it takes what it took before: opening 161 s
  (109 s again) of processor time, another case 104 s.
- Opened the first time with no choice of routes, it opens on one route, as
  in the column *1 route*.
- Some 2 s of the opening with few routes is reading the project and its
  libraries.
- The time for one more route is that route's own: the sixth has some 610
  sections, the second 28.
- The other routes' drawing, 26 730 sections from their stringing data,
  takes under 0.1 s.
- The whole network's first case takes about 1 ms of time (6 ms of
  processor time) per section, so a project of 2 000 sections some 2 to 3 s,
  more on a slower computer, and every edit a part of it again: from there a
  project without a choice opens on one route
  ([which](../user-guide/working-on.md#which-routes-a-large-project-opens-on)).

The results of the 755 sections of the five routes and of their 685
jumpers under wind (600 Pa) are the whole line's, bit for bit, on this network too.

Measured with `worked_part_timing` (`crates/ohl-app/src/tests/worked_part.rs`).

## A country's network on the screen (2026-12-17)

A country network of 154 routes, 12 321 structures and 31 817 sections,
opened in OHL-Design with one route worked on; the 3D
view 3 000 × 1 900 pixels ([decision log](decisions.md#2026-12-17-built-a-countrys-network-on-the-screen)).
A frame of 16 ms is 60 pictures a second. The machine was busy with other
work in every run; the load average (10 cores) stands beside the numbers.

| One frame, ms (median) | One route, before (load 17–50) | One route, after (load 134–150) | Every route, before (load 40–130) | Every route, after (load 25) |
|---|---|---|---|---|
| 3D: turning, the whole country in view | 42–51 | 15–17 | 151 | 5.7 |
| 3D: turning, 30 km / 3 km in view | 42–51 | 15–17 | 87 / 152 | 4.8 / 4.3 |
| 3D: the mouse moving over the view | 59–82 | 3.6–4.3 | 180–228 | 3.9–4.5 |
| 3D: nothing moves | 38–49 | 3.5–4.7 | | 3.5 |
| 3D: turning, a structure / a span selected | 58 / 92 | 17 / 16 | | 4.5 / 4.6 |
| Plan: the whole country, panning | 161 | 13 (load 28) | 1 008 | 21 |
| Plan: 100 km / 30 km wide, panning | 123 / 108 | 7.9 / 5.8 | 706 / – | 8.4 / 5.1 |
| Plan: 3 km / 400 m wide, panning | 111 / 105 | 4.0 / 3.9 | 137 / 128 | 5.1 / 4.5 |
| Versions › Working on…: a route ticked | 76 | 5.4 | | 4.6 |
| **Once** | | | | |
| Apply, one route | 82 s | 4.7 s | | 0.9 s |
| Apply, every route | 79 s | 1.7 s | 48–166 s | 0.4 s |
| Memory, MB | 4 700 | 4 200 | 5 800 | 4 200–5 100 |

An edit with one route worked on (one case; loads 17–50 before, 18–41 after):

| | Before | After |
|---|---|---|
| A step of dragging a structure, with its picture | 0.44–0.8 s and a picture of 2.9–3.5 s | 0.24 s |
| A structure moved, a tension changed, undone, with the picture | 3.1–3.6 s and more | 1.4–1.5 s |
| The first commit / the next | | 4.9 s / 0.7 s |
| Clearance run, one route, one rule | 49 s | 5.6 s |

Not reached: a drag step under 0.2 s; a single frame of 0.4–0.6 s when the mouse
first moves over the 3D view with every route worked on (what can be clicked is
collected then); the plan of the whole country with every route at 16 ms.

**What still costs time, and what is proposed.** (Not built.)

| Where | Time | What takes it | Proposed |
|---|---|---|---|
| Plan, the whole country in view, moving, every route worked on | 21 ms (aim 16) | The wires as one mesh and one mark for the structures of one colour within 2 pixels (built: 25 200 shapes instead of 50 900) save 3 ms of cutting into triangles and cost 2 ms of finding them, anew in each frame. | What is drawn kept in plan coordinates for a zoom and moved with the view. Expected under 10 ms. |
| The same, single frames | 60–80 ms | The structures' names (`plan.rs::paint_labels`): places sought for every structure in each frame (4 ms), and where others come into view their texts laid out anew. | The places kept in plan coordinates for each zoom and moved with the view; at most 200 new texts a frame. Expected under 5 ms. |
| A step of dragging a structure, the step itself | 0.13 s, 0.24 s with its picture (aim 0.2 s) | The jumpers at the structure, given by their sag, cut anew at each step (`JumperMemo::solve`, `cut_length`: three quarters of it), since their ends moved. | While dragging, the jumpers' lengths kept from the last rest and only their shapes solved; cut again when the drag rests, the result after it the same. Changes what is drawn during the drag only; it touches the core's jumper code (`ohl-line`). |
| A structure moved, a tension changed, an undo: the step itself | 0.9 s | The change of the session 0.02 s; solving 1.4 s, again mostly jumpers cut anew; the rest the line's lookups and part of the routes worked on made anew for the new version (`WorkedPart`, `Model::scope`, `routes_of`, `indexed`). | The part of the routes kept over an edit that adds and removes nothing. |
| Its first picture | 0.5 s | The count of changes not committed (`Session::status_counts`) 4 of 10 parts; the wires' colours with the phases' directions (`Styles::made`, `electrical::directions`) 2; the alignments 2; the profile (`ProfileView::build`) 1 to 2. | Built: the count compares hashes, the directions are worked out only where drawn, the alignments kept. Left: the colours only for the sections touched, and the profile only for the routes touched. |

### A line of 175 million LiDAR points (2026-12-17)

292 structures, no terrain surface: its ground is made from the points ([Ground from LiDAR](../user-guide/terrain.md#the-ground-made-after-the-opening)).
Seconds from the start of the opening:

| | Before (load 190–230) | The ground made whole (load 25–36) | In pieces, the first time (load 8) | In pieces, again (load 11) |
|---|---|---|---|---|
| The line, its first case and the points read | 94–109 | 2.4 | 2.5 | 1.4 |
| The first picture | 115–137 | 3.3 | 3.3 | 2.1 |
| The ground there (9.3 million points, 18.5 million triangles) | 94–109 | 18 | 11.1 | 3.2 |
| The slowest frame while it is made and arrives, ms | | 1 160 | 51 | 50 |
| Memory, MB | 2 600–3 000 | 2 390 | 3 000 | 2 050 |

The loads differ between the columns: of the opening before, the processor
time was 29 s. The slowest frame was the profile drawn anew with its ground:
that is made in the background now. The pieces kept on this computer
take 425 MB in 110 files. The ground made of the 9.3 million points alone, in
memory: 6.3 s at load 40.

```bash
OHL_BENCH_FILE=/path/to/copy.ohl OHL_GROUND_FOLDER=/path/to/empty/folder \
  cargo test --profile bench-fast -p ohl-app country_opening_benchmark -- --ignored --nocapture
```

### A country network with the LiDAR of ten routes (2026-12-18)

The country network above with the LiDAR of ten of its routes (945 million
points), no terrain surface: the ground is made from the points, in pieces
of 1 km (560 of them). One route is worked on at the opening, then another
is ticked in its place. Seconds from the start of the opening, the folder of
kept pieces empty at first:

| | Every piece made by the view (load 88, then 65) | The view drawing only the pieces there (load 49–68) |
|---|---|---|
| The model, the first time / again | 25.1 / 11.2 | 32.3–35.7 / 22.6–26.3 |
| The pieces near the route worked on there, the first time / again | 120.6 / 27.3 | 83–96 / 42–51 |
| Pieces made | 560 of 560 | 112 of 560 |
| The slowest frame meanwhile, the first time / again | 63 s / 4.9 s | 0.06–1.3 s / 0.14–1.7 s |
| Another route ticked: the ground there | 1.9 s (all made already) | 26 s made, 6.9–9.3 s read from the kept pieces |
| Pieces then | 560 | 192 |
| Its slowest frame | | 4.8–8.8 s |
| Memory after the ground, MB | 6 500 / 4 400 | 1 750–3 650 / 3 290–3 430 |

The machine was busier during the second column: the opening's own steps,
which this work did not change (reading the line), took 6–7.6 s there
against 3.6–5.7 s in the first. What made every piece: the profile counted
the ground's points to choose between following it at once or on a thread,
and the alignments were draped on the ground, both on the screen's thread.
Now the profile follows only the pieces along its own line, on a thread, and
the alignments, their points and the point the 3D view turns about are
draped on the pieces there (test: drawing makes no piece). Not reached:
single frames of 1–9 s while the pieces arrive and when another route is
ticked, and the opening itself (the points of the corridor read for the
view: 15 million of 945 million in 10–20 s). Timed by phase at load 90–100:
the frame in which the pieces arrive is the profile's (2.7–3.2 s); the frame
of the tick (6.7–8.4 s) is the 3D view's chunks planned anew for the routes
worked on (2.5–3.4 s), the new route's sections solved (1.9–2.4 s) and the
profile drawn for it.

Measured with `country_view_benchmark`, `country_work_benchmark` and
`country_opening_benchmark` (`crates/ohl-app/src/country_bench.rs`).

### Opening a country's LiDAR without reading its points (2026-12-18)

The same country network with the LiDAR of ten routes (945 million points,
59 930 blocks), one route worked on, then another ticked; the folder of kept
ground pieces empty; "before" and "after" one after the other on fresh
copies of the file, load 3 to 10 on 10 cores
([decision log](decisions.md#2026-12-18-built-a-countrys-lidar-is-read-by-place-from-the-opening)).
Seconds from the start of the opening, first opening / again:

| | Before | After |
|---|---|---|
| The model | 13.3 / 5.7 | 9.7 (of which 5.5 the index of the blocks, once) / 3.1 |
| of which the points read for the view | 9.1 / 2.7 (15 million decoded, 2.1 million held) | 0 |
| of which the class counts and the corridor of every span | 5.1 / 2.1 | 0.1 / 0.1 |
| The first picture | 14.4 / 6.7 | 10.7 / 4.0 |
| The LiDAR points 600 m from the route drawn | | 10.8 / 4.2 (565 000 points, 46 nodes) |
| The ground near the route | 28.5 / 11.9 | 23.2 / 7.4 |
| Memory with the model, MB | 1 660 / 2 780 | 1 450 / 2 720 |

What grew with the points at each opening: a sample of the whole cloud read
for the view (level 3 of every block, 1/64 of the points: on 15 billion
points some 240 million decoded, minutes) though the 3D view streams its
nodes by place and the profile and the cuts read theirs by place; the class
counts and the streamed view's list of nodes read every block's row, which
lies beside the start of its points (a page of the file per block: 5 s
from the disk for these 945 million points, 0.3 s from memory); the corridor
of every span found each span point's structure among all of them (2.6 s).
Now nothing is read for the view at the opening, the blocks are looked up
in an index of them (5 MB here), and the corridor by a table of the
structures. Flying along the route 600 m / 3 km above it with the points
streamed: 15.7 / 9.7 ms a frame (median; 932 000 / 127 000 points drawn).

Not changed here: the ground near the route (12 s of making its 112 pieces
the first time); the frame in which the profile takes the points read for
it (0.5–0.6 s, the line's drawing made again: part of the next step); the
list of the streamed view's nodes is looked at whole in each frame (2 849
squares of 256 m here, some 45 000 on the country: about 1 ms, not
measured there yet).

### The first opening of a whole country's LiDAR (2026-12-19)

The country network with LiDAR on all its 154 routes (13.85 billion
points, a 95 GB file), one route worked on, no ground kept from before,
load 2 to 6 on 10 cores; seconds after the start:

| | A file of before | Prepared by `ohl pointcloud index` (or imported) |
|---|---|---|
| Made at the opening: the index of the blocks | 63 | 0 (there) |
| The model | 80 | 16.5 |
| The first picture | 85 | 21.9 |
| The ground near the route (its 112 pieces made) | 210 | 27.3 |

An import now makes the index of the blocks (when the file has none) and
keeps each block's digest with its levels of detail, from the points it
reads for them; `ohl pointcloud index FILE` makes both for a file written
before, without opening it: on this file 65 s for the index and 78 s for
the digests of its 601 755 blocks (their points read and hashed on every
core, each its own connection to the file; read on one, 175 s), 64 MB of
memory. The first opening then has nothing to make but the ground near
the routes worked on (112 of the corridor's 4 771 pieces; the benchmark's
"pieces of the ground there" are those made and those of the whole
corridor), and makes it without hashing its points again. (The file's
pages were in memory here, read by the command just before; read from
the disk the 112 pieces take longer.)

### The ground near the route from its kept pieces, on a country (2026-12-19)

The country network with LiDAR on 50 routes (4.76 billion points, a
33 GB file), one route worked on, its ground's pieces kept in their
folder from an opening before (112 of 2 095 pieces near the route), load
6 to 9 on 10 cores; seconds after the start, first opening / again:

| | Before | After |
|---|---|---|
| The model | 16.5 / 15.3 | 16.5 / 15.2 |
| The ground near the route | 62–64 / 37.7 | by 21.8 / by 18.6 (there before the points near the route were drawn) |

A kept piece is taken only when the points it was made from are the
same: the digest of each square of points it reached. That digest was
the SHA-256 of every block's points there, worked out at every opening,
so taking a piece read and hashed all its points again (a sample of the
ground's threads: 99.8 % of taking pieces in the digest, 0.1 % in reading
the piece's file). Now each block's SHA-256 is kept beside it in the
project file (`pointcloud_digest`, optional; see the data model), kept
right by triggers that forget it when the block is written, and read as
a row: the squares' digests are the same to the last bit, so the pieces
kept before stay valid. Worked out at the first opening of a file
without it (as before) and kept then; a digest is kept only where the
block still holds the points it was worked out from.

Not changed: the first opening of a file with neither pieces nor digests
(the pieces made from the points, 87 s until the ground near the route,
with the index of the blocks made once, 25 s).

### The pointer over a country's 3D view, the first time (2026-12-19)

The country network with the masts' outlines, one route worked on, the
3D view 3 km above it, load 3 to 9 on 10 cores; the frame in which the
pointer first comes over the view and what can be clicked is made, ms:

| | Before | After |
|---|---|---|
| The frame | 406 / 417 | 356 / 356 |
| of which the candidates | 286 / 287 | 263 / 263 |

The sections not calculated (30 500) are a piece each of their spans,
their segments made only when the pointer comes near them (as the
structures and the spans worked on since 2026-12-18); the same pick
(test: the pick near the pointer is the pick among all segments). What
remains: the wire points and structure points, listed one by one for the
whole network (231 ms), the runs (61 ms), the places (22 ms).

Later the same day (load 7 to 9): the frame 354 ms before, 97 / 97 ms
after; the wire points 231 ms before, 3 ms after (what took the time was
the rigid links among them, each structure with a link placing all its
type's joints: now kept by the line's version and the libraries'
revision, see the profile and the 3D layers when routes are applied); the
runs 60 ms before, 31 ms after (the members' box of each of the 8 851
bodies drawn now kept while the bodies drawn are the same; test: what can
be clicked made with them kept, forgotten and with other bodies is the
same). What remains: the structures and strings listed (26 ms), the places
and poles (22 ms).

### The structures placed by their types at the opening, on a country (2026-12-18)

The country network with the masts' outlines (12 321 structures of 1 417
types) and its ground, no LiDAR, load 6 to 9 on 10 cores; seconds, first
opening / again:

| | Before | After |
|---|---|---|
| The structures placed by their types (`the structure library from the project`) | 18.2 / 18.2 | 7.7 / 7.7 |
| The model | 28.2 / 26.9 | 16.0 / 14.8 |
| The first picture | 33.0 / 29.4 | 20.2 / 17.2 |

Where it went (a sample of the opening): each point of each structure
linked to its joint made every joint of the structure's type to find
that one (60 %), and the stick drawing of each structure looked up both
ends of each member among all the nodes (26 %). Now the joint is found
alone and the nodes by a table: the same joints and the same drawing
(test: each joint of the shipped types found alone as among all). What
remains: the type's body copied with its extension for each structure
(8 %), then the rest of placing them; not looked at yet.

### The opening of a country: the types read, the bodies drawn (2026-12-19)

The same network without LiDAR, its ground kept, one route worked on,
load 3 to 4 on 10 cores; seconds, first opening / again:

| | Before | After |
|---|---|---|
| The structures placed by their types (`the structure library from the project`) | 7.8 / 7.7 | 4.5 / 4.4 |
| After `ready` | 3.9 / 3.8 | 0.01 / 0.01 |
| The model | 15.8 / 14.7 | 8.6 / 7.6 |
| The first picture | 17.9 / 16.8 | 10.7 / 9.7 |
| Memory with the model, MB | 5 590 / 6 207 | 5 526 / 6 076 |

Where it went (a sample of the opening): the types' bodies drawn after
everything else (3.9 s), the 1 417 type files read and parsed one after
another (1.8 s), and the stick drawing of each structure, which copied
its type's members with their fields, gave each line its member's id and
copied the drawing again to place it (a third of placing the
structures). Now the bodies are drawn on a thread while the structures
are placed (with those choosing their legs one by one, as before at the
end); the type files are read and parsed on every core and taken in name
order (the same library and, of two bad files, the error of the first);
the stick drawing borrows its type's members and is placed as it is made,
without the ids. Tests: the library read on every core is the one read
on one (bad files and a duplicate id too); the placed drawing is the
drawing moved, to the last bit, with and without a body, with extensions
and legs chosen; the bodies made while opening are those made after.
What remains in placing the structures: the check of the legs each
structure chooses copies its type's members with their fields (a third
of it, in the line's library code), then the rest of placing them.

With the LiDAR of all its 154 routes (the file prepared by `ohl pointcloud
index`), no ground kept from before, load 2 to 4; seconds after the
start, the first opening read from the disk / opened again (the same
process, its ground kept by the first):

| | 2026-12-19, before | First, from the disk | Again |
|---|---|---|---|
| The model | 16.5 | 9.1 | 7.9 |
| The first picture | 21.9 | 14.0 | 10.5 |
| The points 600 m from the route drawn | | 14.2 | 12.9 |
| The ground near the route (its 112 pieces made / kept) | 27.3 | 19.7 | 12.9 |
| Memory then, MB | | 7 749 | 8 513 |

"From the disk": none of the file's pages were in memory before the
first opening (a fresh clone of the file, its pages asked with `mincore`:
0.00 % of 88.7 GB; emptying the system's file cache needs an
administrator's password, not asked). The opening read 1.67 GB of it
(1.9 %), most of it while the first picture was drawn: the first picture
comes 4.9 s after the model from the disk, 2.6 s when the pages are in
memory. The earlier "before" column had the file's pages in memory.
While the ground near the route comes in, the profile is made again with
each piece: its slowest frame 148 ms, the rest of the 511 frames below.

### A country's structures in memory (2026-12-19)

The country network with the masts' outlines (12 321 structures of 1 417
types), its line and libraries as the project holds them, read and
placed as the opening does (`ohl-line`'s `country_memory` benchmark: the
memory the program holds, counted by its allocator; seconds of one core),
load 8 to 17 on 10 cores:

| | Before | After |
|---|---|---|
| The structures placed by their types, with the resolve cache's copy: memory, MB | 1 143 | 442 |
| — in allocations | 13.9 million | 3.3 million |
| — seconds | 3.95–4.88 | 2.18–2.38 |
| Placed again from the cache, seconds | 1.13–2.13 | 0.76–0.77 |

The placed line is the same (its JSON, hashed, the same before and
after). Where the memory went: each structure's stick drawing a list per
member (about 680 per mast, two points each), held twice (the line's and
the resolve cache's copy); now one list of points, each joint once, and
the polylines as places in it, shared by both copies. The time: the
drawing placed per joint, not per member end, and the leg check (7 977
structures choose their legs) no longer copies the type's members.

The structure library parsed (the 1 417 type files on every core), the
same network, load 5 to 12, three runs each:

| | Before | After |
|---|---|---|
| Memory, MB | 1 321 | 369 |
| — in allocations | 6.9 million | 4.5 million |
| Seconds | 1.56–1.77 | 1.93–2.26 |

The types are the same (their debug text, hashed, the same before and
after). Where the memory went: each of the 857 008 members (two fifths
of them in the extensions) held nine TOML values inline, 32 bytes each,
none given but one: `design = {class = 'bracing'}`, a table of its own
for each member (about 0.6 GB); and the lists of members and joints had a
third of their room unused. Now a member holds a pointer for each value,
the values the same to the last bit are held once in a type (0 and −0,
or a table with another value, each their own), and the lists have no
room to spare. Parsing takes 0.3 to 0.5 s longer on the 10 cores: each
member's table is still made by the parser, then dropped for the one
held (freeing them most of the added time); placing the structures
saves about 2 s (above).

Sharing them while parsing (a hash of each value, no limit of 64) or
freeing the tables left on another thread measured no faster (2.2–2.6 s).

The opening of the same network with the LiDAR of all its 154 routes, one
route worked on, the ground made anew (an empty folder of kept pieces),
each run on a fresh clone of the file; "before" the branch's start,
"after" both changes above; seconds after the start, first opening /
again in the same process:

| | Before (load 8–9) | After (load 8–9) | Before (load 15–16) | After (load 14–17) |
|---|---|---|---|---|
| The structure library (parsed and placed) | 4.5 / 6.3 | 2.7 / 2.6 | 9.9–10.3 / 6.5–9.1 | 2.8–6.1 / 2.7–6.0 |
| The model | 9.0 / 11.6 | 7.1 / 5.9 | 20.2 / 11.8–14.1 | 7.7–15.5 / 6.1–12.9 |
| The first picture | 13.9 / 15.9 | 12.1 / 8.5 | 29.2–30.1 / 16.2–20.1 | 14.3–26.0 / 9.1–19.4 |
| The ground near the route | 26.4 | 19.4 | 46.9–50.2 | 26.8–45.6 |
| Memory with the ground in, MB | 7 857 / 8 669 | 6 813 / 6 456 | 7 740–7 857 / 8 912–9 216 | 6 500–6 866 / 6 605–6 940 |
| Peak memory, MB | 8 856 | 6 708 | 8 511–8 692 | 6 553–6 672 |

The slower parsing does not show: the library is parsed and placed in less
time than before. At rest about 1.0–1.1 GB less after the first opening,
2.2–2.6 GB less after the second (the first model's memory reused). Not
reached: under 6.5 GB at rest after the first opening (6.5–6.9 GB).

The line solved at 15 °C with the command line (`ohl line --temperature
15 --spans-csv --csv`, the network with the masts' outlines and its
ground, 31 029 sections): the spans and every wire point the same to the
byte as with the installed release; its peak memory 3 450 MB before, 2 179
MB after.

### A route ticked, and the points along the profile, on a country (2026-12-18)

The same network with the LiDAR of ten routes, one route worked on, then
another ticked (Versions › Working on…), load 5 to 10 on 10 cores; the
slowest frame, ms, first opening / again
([decision log](decisions.md#2026-12-18-built-a-route-ticked-on-a-country-takes-a-third-of-a-frame-before)):

| | Before | After |
|---|---|---|
| Another route ticked | 1 771 / 1 440 | 539 / 575 |
| of which the 3D view (its chunks planned anew) | 800 / 729 | 405 / 178 |
| of which the sections not calculated drawn anew | 520–700 | 0 (those of before kept) |
| of which the spans' boxes for the ground near the routes | 246 | below 10 |
| The LiDAR points along the profile come | 578 / 541 | 229 / 225 |
| of which the line drawn again | 164–178 | 0 (kept) |
| of which the points found in the corridor | 190–247 | 69 (on the thread that read them) |

What was made anew for each tick, from the whole network: every section
not worked on drawn from its stringing data (30 500 of them: each is drawn
the same whatever the routes, now taken from those drawn for the routes
before, the line's own index asked only for one not there); the line's
index for the boxes around the spans (the one the model keeps is taken).
When the points read for the profile came, the line's drawing was made
again (it is kept now, forgotten with every change of the line, the case
or what is shown), and the points within the corridor were found on the
screen's thread (now on the one that read them).

What the tick's frame still holds: the wires drawn listed anew from every
case (190 ms, `wire items: cases`), what solves the sections together and
the line's index made again after the ground came (130 ms, once), the
profile's points painted again (150 ms). The 3D view's chunks are still
planned for the whole network at a tick, each layer from references: by
route is the next step where that matters on the whole country.

### The structures' chunks at a route ticked, on a country (2026-12-19)

The country network with the masts' outlines and the LiDAR of all its
routes (12 321 structures, 1 417 types), one route worked on, then another
ticked; the opening benchmark (`OHL_BENCH_THEN`), load 6 to 17 on 10
cores; the slowest frame of the tick, ms, first opening / again, two runs
each:

| | Before | After |
|---|---|---|
| The slowest frame | 2 974 / 2 420, 1 475 / 1 368 | 1 157 / 954, 1 119 / 960 |
| of which the structures' chunks planned (`chunks: structures`) | 1 401 / 1 611, 668 / 272 | 24 / 24 |
| of which the 3D view's chunks index made again | 281–363 | 100 |

At each route ticked the 3D view's index of the structures is made again
(their strings as solved change), and with it, for every structure of the
network, how far it reaches: its points, members and strings as given
(the same whatever the routes and the cases: now kept by the line's
version) and the reach of its type's body, each of the types' bodies
walked again member by member (now kept as long as the bodies drawn are
the same ones; other bodies, after a change of the library or the
reference state, have theirs worked out again). What is kept is what was
worked out before, to the last bit: the test makes the index again with
nothing kept and compares every structure's box.

The tick's slowest frame is now the one the routes are applied in: the
profile made and painted again (500–700 ms) and the 3D layers that are
not chunked made again whole (about 320 ms).

### What is solved together and the wires' items at a route ticked, on a country (2026-12-19)

The same network and LiDAR, its ground kept, one route worked on, then
another ticked (`OHL_BENCH_THEN`), load 2 to 9; the slowest frame of the
tick, ms, first opening / again, two runs each:

| | Before | After |
|---|---|---|
| The slowest frame | 595 / 459, 643 / 521 | 320 / 403, 366 / 319 |
| of which the routes' part made (`worked part made`) | 132–140 | 21–56 |
| of which the wires' items (`chunks: wire items`) | 49–263 | below 12 |

What solves the sections together (the jumpers, coupled and spacer
groups of the whole network) is kept by the line's version for the
routes ticked, but the part solved at the opening was made without
keeping it, so the first route ticked worked it out again (about 105
ms): it is now kept from the opening (test: the one kept from the
opening is the one worked out anew, and each other route's part made
with it is the one made anew). The wires' items found each solved
shape's section by the lookups opened for them, which gathered the ids
of all the network's sections again at each route ticked (65–250 ms);
they are now found by the line's index kept by its version, the first
section of an id as before (test: the items of the example line, with
its span points, and of a country with a route worked on are those of
the same line looked up).

What remains in the tick's frames: the structures' items, how far each
structure's strings as solved reach (about 20 ms, up to 290 ms in some
runs); the sections not worked on drawn again for the routes left (up to
140 ms), each made in a frame of its own or together; the profile made
again (about 160–200 ms, in the frame the routes are applied in).

### The profile and the 3D layers when routes are applied, on a country (2026-12-19)

The same network and benchmark as above (another route worked on in place
of the first), load 4 to 12 on 10 cores; the frame the routes are applied
in, ms, first opening / again, two runs each:

| | Before | After |
|---|---|---|
| The slowest frame of the change | 1 157 / 954, 1 119 / 960 | 659 / 620, 364 / 698 |
| The profile made and painted again | 498–702 | 193–200 |
| of which the route's drawing (`profile: drawn of the line`) | 220–430 | 96–102 |
| of which the corridor's points painted | 146–152 | 31–42 |
| of which the spans not calculated along it | 44 | 13 |
| of which the corridor's points sorted by station | 54–58 | 23–25 |
| The 3D layers drawn whole made again | about 330 | about 40 |
| of which the rigid links | 230–239 | below 10 (kept) |
| of which the alignments draped on the ground | 69–70 | 18 (kept; made again when the ground drawn changes) |

What was worked out again for each change: the potentials and circuits of
every section of the network for the profile's styles (now kept by the
line's version); each structure's members placed and projected on the
route's centreline one after another (now side by side on every core, the
structures looked up first); the spans not calculated along the route
projected on every piece of its centreline (now as the profile's other
projections, which leave out the pieces far from the point: the same
stations to the last bit); the corridor's LiDAR points sorted on one core
and painted one after another (now sorted in parts on every core and
merged, of those equal the first first; and each part's first point on
each pixel found on every core, then the first of all of them on each:
the same dots); the rigid links of every structure, each placing all its
type's joints (now kept by the line's version and the libraries'
revision); the 154 alignments draped on the ground, its height asked every
5 m (now kept by the line's version and the ground drawn). Tests: each kept
or parallel result compared with the one made as before.

The slowest frame of a change of the routes is now the one that marks the
routes (the 3D view's chunks planned again, 200–550 ms, of which the wires'
items 50–170 ms and, when it falls there, the structures' index made the
first time, 240–260 ms for the 8 851 bodies drawn; the part worked on made,
130 ms) or the one that applies them (the profile, 200 ms, and the 3D
layers' index of the wires, 75 ms). The load of the machine moves these
by ±150 ms from run to run.

The view benchmark's Working on window on the same network
(`OHL_BENCH_ONLY="Working on"`, load 3 to 7), the slowest frame of each
Apply, ms, before / after: one route 1 042 / 404, every route 1 189 /
504, half the routes 1 739 / 964, every route again 1 158 / 407. Its
memory (the process's footprint, sampled every 3 s) is the same before
and after: about 8 GB once opened, at most 11 GB with every route worked
on (8.2 GB of it small allocations, 2.7 GB large ones), growing while the
ground near all the routes comes in (74 s). The 21 GB once seen with the
LiDAR of 50 routes, under a load of 60, did not come again.

### A route ticked, its work spread over the frames, on a country (2026-12-19)

The same network and LiDAR, its ground kept, one route worked on, then
another ticked (`OHL_BENCH_THEN`), `bench-fast` build, load 7 to 25 on 10
cores (another build running); the slowest frame of the tick, ms, first
opening / again, two runs each, the build before and after taken in turns:

| | Before | After |
|---|---|---|
| The slowest frame | 285 / 484, 526 / 305 | 353 / 225, 304 / 353 |

On a network of more than 2 000 sections the heavy pieces of a change
wait for a frame of their own: a 3D layer made again, the 3D view's
chunks planned again, the chunks built, the profile's drawing and its
painting each start only in a frame that has spent less than 30 ms (the
first in a frame always starts); the view keeps showing what it had
until then. The profile's drawing of the line is made in one frame and
shown with its corridor in the next. The sections not worked on are
drawn on every core (each in its own part, in their order), the wires
placed in the 3D view's tiles on every core in parts, and the
alignments draped on the ground on every core. The line's lookups (each
section, structure and route by its id) are kept by the line's version
for the display's scopes and the lists (before, gathered again for each).

Tests: with every piece waiting for a frame of its own the 3D view and
the profile settle to the pictures made at once, to the bit; the
sections drawn, the wires placed and the alignments draped on every core
are those made on one; the kept lookups answer as the searches through
the line after every change.

What remains in a tick's slowest frames, each one piece that does not
split (load 7 to 25): the structures' items (60–200 ms), the wires'
items of the selected case (100–150 ms), the wires placed in the tiles
(70–130 ms), the profile's corridor and joined drawing (170–210 ms). Under
100 ms needs these made off the window's thread, the model being shared
with it (done 2026-12-20: the next section).

### A route ticked and applied, its heavy pieces off the window's thread, on a country (2026-12-20)

The same network and LiDAR, its ground kept, `bench-fast` build. A
route ticked (`OHL_BENCH_THEN`, one route worked on, then another): the
slowest frame of the tick, ms, first opening / again; Versions › Working
on…, Apply: the slowest of its frames (the window's own part, without
the graphics card's); two runs each, the builds before and after taken
in turns, the load beside each:

| | Before | After |
|---|---|---|
| A route ticked | 193 / 223 (load 3–11), 173 / 246 (load 6–12) | 71 / 47 (load 5–16), 106 / 45 (load 7–9), 48 / 54 (load 13) |
| Apply: one route | 213 (load 17–26), 180 (load 16–23) | 83 (load 5–18), 125 and 73 (load 12) |
| Apply: every route | 123, 118 | 34, 28, 41 |
| Apply: every route again | 132, 108 | 36, 31, 32 |
| Apply: half the routes | 507, 542 | 501, 496, 501 |

On a network of more than 2 000 sections the heavy pieces of the display
are made on threads of their own: the network's chunk indexes (the
structures', the wires', the other cases'; their tiles laid out with
them), the network's chunks, and the profile's drawing (the line's
drawings, the corridors, joined, the spans not calculated). Each works on
a copy of the model that shares its line, its solutions, its LiDAR points
and what it keeps (an `Arc` each: the model's own copied only when it is
changed while a piece holds it, which a drag avoids by making its pieces
on the window's thread as before). The view shows what it had until the
piece is there and takes it only when it was made from what the model
holds now, in a frame with time for it; what it lets go (an index of
before, a drawing of before: 50–150 ms to free on a country) is freed on
a thread too. A tick now draws a new index's tiles from a layout made
with the index (150 ms on the window's thread before). The pieces are made by the same code from the same data.

Tests: the chunk indexes made on a shared copy on another thread give
the same chunks, bounds and geometry at every level and of the solids as
those made on the model (every route, one route worked on); with every
piece made off the window's thread, a structure moved and another route
ticked, the 3D view and the profile settle to the pictures made on the
window's thread, to the bit.

What remains, not reached:

- **Apply of half the routes** (500 ms): the part of the line solved for
  the routes is copied in Apply's frame (`worked part: the part copied`,
  440 ms); done the same day, below.
- **Opening Versions › Working on…** (165 ms before and after, its first
  frame).
- **The profile's corridor painted** again when the view moves (40–80 ms
  at load 5–18): made for the view's place on the screen, in the frame
  that shows it.
- **In the seconds after an Apply**, while the view fills (load 12): the
  LiDAR streamed in the 3D view (50–90 ms; the nodes read now go to the
  graphics card 12 ms of them a frame, the first always), the profile's
  header (80 ms, once), its structures painted (75 ms, once).
- **The first frame of an Apply of one route** (73–125 ms): the part
  solved for the route made (37 ms), the window's own work (11–48 ms),
  the alignments' 3D layer (17–28 ms).

### Apply's part of the line made off the window's thread, on a country (2026-12-20)

Apply in Versions › Working on… made the part of the line the routes
ticked need in its frame (`worked part made`: the sections solved
exactly, then the part copied, 440 ms for half the routes). On a network
of more than 2 000 sections it is now made first on a thread of its own,
from a copy of the model that shares its line and what it keeps, by the
same code; Apply is greyed meanwhile, its reason beside it (*Preparing
the part of the line the routes ticked need…*), and is done when the part
is there: the model takes it for the line's version and routes it was
made for (the line changed meanwhile: made again in Apply's frame, as
before). The same network, the window's part of the slowest frame (load
5–6):

| Apply | Before | After: while the part is made | After: applied |
|---|---|---|---|
| One route | 73–125 ms | 28 ms (0.04 s) | 46 ms |
| Half the routes | 496–501 ms | 29 ms (0.51 s) | 3 ms |
| Every route | 28–41 ms | – (nothing to make) | 34 ms |
| Every route again | 31–36 ms | – | 32 ms |

Test: on a synthetic country with every piece made off the window's
thread, Apply waits for the part only, then the routes ticked are worked
on and the part kept is the one made anew on the window's thread, to the
bit.

### A country's memory at rest, by part (2026-12-20)

The country network with the masts' outlines and the LiDAR of all its
routes opened as the opening benchmark opens it, one route worked on, its
ground kept, everything drawn and the ground near the route made, then
five seconds without frames: resident 6.0–6.7 GB (four runs, load 3–11),
physical footprint 4.6–5.9 GB; the allocator holds 4.9 GB in 32 million
blocks, 0.5 GB more of it resident but free (11 %); the model alone
before the window opened 3.8–3.9 GB. Each part then let go one after
another (the window benchmark `country_memory_benchmark`, macOS's `heap`
and `vmmap`; the bytes the allocator held less after it, the same in each
run to some 10 MB):

| Part | Allocator, MB | Resident less, MB |
|---|---|---|
| The structures' drawn bodies (every type's members' lines: no solids, [below](#the-structures-bodies-made-when-first-drawn-near-on-a-country-2026-12-20)) | 1 132 | – |
| The project's session (each object's stored value, its own line) | 1 003 | 30–90 |
| The ground near the route (112 of 4 771 pieces made) | 961 | 980 |
| The structure and insulator libraries | 449 | – |
| The profile (its corridor, grounds, drawings) | 301 | 100–730 |
| What the model keeps (lookups, worked part, scopes) | 229–240 | 270–280 |
| The library's resolve cache | 196 | – |
| The ground's tiles (their triangles' lists) | 95 | – |
| The 3D view (chunks, indexes, tiles; its GPU buffers not counted) | 76–87 | 0–570 |
| The solutions (every case) | 48 | – |
| Left: the line and the rest | 379–380 | – |

(Resident memory falls late, when the system takes back the pages freed:
a dash where it did not fall at once; the 3D view's and the profile's
falls hold their GPU buffers, some 0.4–0.6 GB.)

What would bring it below 6.5 GB, none built (each a change in a crate
others use, asked first):

- **The drawn bodies** (1.1 GB): every body's members held (their lines:
  the types have no solids, [built](#the-structures-bodies-made-when-first-drawn-near-on-a-country-2026-12-20)).
  Made per type when first drawn near or asked for (most types are seen
  only as lines at a country's scale), the same values: some 0.8–1.0 GB
  less (`ohl-structures-fe`, core).
- **The session's stored values** (part of its 1.0 GB, beside its own
  copy of the line, not measured apart): each object's value as a JSON
  tree, kept to see what changed at a save. A digest of it and the value
  read from the store when needed: up to some 0.6 GB less, a save
  reading what changed again (`ohl-session`).
- **The ground's pieces** (0.96 GB): every piece made stays; those far
  from the view and the route worked on could be let go and read again
  from the ground folder (about 8.6 MB a piece): 0.3–0.6 GB less,
  depending on the route (`ohl-terrain`; [built](#the-grounds-pieces-far-away-let-go-on-a-country-2026-12-20):
  beyond 1 GB, some 0.9 GB less after a second route).

### The structures' bodies made when first drawn near, on a country (2026-12-20)

The drawn bodies (the 1.1 GB above) were the members' lines, not solids:
the country's types have none (0 triangles). 4 615 bodies of types and
extensions held 2 410 852 members, the 7 502 bodies of the structures
choosing their legs one by one 4 153 776 more, every one of them made at
the opening and kept. Now the bodies are kept lean
([decision](decisions.md#2026-12-20-built-the-structures-bodies-made-when-first-drawn-near-a-change-in-the-core)):
each made at the opening, what is known of it kept (its members' count
and box, how far it reaches, its pole, the plan's outline of its members
and solids), then let go; made again whole when a structure of its type
is first drawn near (at the nearest level, within the solids distance),
in the profile or the drawings, picked, or asked for by a check, and
kept. The bodies are made on every core (one after another before).

Found on the way: the camera fitted at the opening drew the structures'
layer whole for its bounds, which made 8 851 of the 12 117 bodies again
at once (and took the window's thread meanwhile). It is fitted by the
bodies' outlines instead: the corners of the plan's outline of a body's
members at its lowest and highest points, where a turned body's extremes
are (test: the same bounds, to the bit, as the layer drawn whole).

The country network with the masts' outlines and the LiDAR of all its
routes, one route worked on, its ground kept (`bench-fast`):

| | Before | After |
|---|---|---|
| At rest after the opening, resident | 6 762 MB (load 4.7) | 4 724 MB (load 8.8) |
| The allocator holds | 4 902 MB | 3 812 MB |
| The structures' drawn bodies | 1 132 MB | 45 MB (234 of 12 117 bodies made) |
| The first picture, first opening | 8.84 s, 8.83 s | 7.98 s, 8.02 s |
| The first picture, opened again | 7.84 s, 7.92 s | 7.15 s, 7.38 s |
| Everything drawn, first opening | 11.35 s, 11.34 s | 11.10 s, 11.20 s |
| The ground near the route there, first opening | 11.49 s, 11.45 s | 11.39 s, 11.52 s |
| The ground near the route there, opened again | 10.35 s, 10.49 s | 10.53 s, 10.74 s |

(The openings: two runs each, the builds taken in turns, load 1.9–7.9;
the memory: `country_memory_benchmark`, one run each.) Measured again
over more openings (load 1–15): the ground near the route there after
10.41–10.78 s when the project is opened again (15 openings, the median
10.55 s) against 10.35–10.49 s (4, the median 10.44 s), some 0.1 s later;
at the first opening 11.33–11.77 s against 11.42–11.53 s. The bodies made
on half the cores changed nothing (10.41 s, 10.50 s): not kept; why the
ground comes later is not found.

### The ground's pieces far away let go, on a country (2026-12-20)

Every piece of the ground made stayed: working on a route far away after
the first kept both routes' pieces (249 of the country's 4 771, some
2.0 GB). Now, when the pieces there with those still to make near the
routes worked on would take more than 1 GB (by 7 MB a piece), those far
from the routes worked on and from where the profile shows the ground are
let go once those near are made; a piece let go is made again when
something asks for it, read from the folder of pieces made before (the
same points and triangles to the last bit). Where the profile shows the
ground changes, it is looked at again (the profile follows the routes
worked on after Apply).

The same country with the LiDAR of all its routes, the ground kept; after
the opening a route of a like size 152 km away worked on, the profile on
it as Apply shows it (`country_memory_benchmark` with `OHL_BENCH_THEN=far`,
`bench-fast`):

| At rest after the second route | Every piece kept | Far ones let go |
|---|---|---|
| Pieces there | 249 | 137 |
| The ground's pieces, allocator | 2 001–2 004 MB | 1 156–1 158 MB |
| The allocator holds | 5 122–5 135 MB | 4 175–4 186 MB |
| Physical footprint | 5.9–6.0 GB | 4.5–4.6 GB |
| Resident | 6 772–6 828 MB | 5 360–5 454 MB |
| At rest after | 8.8 s | 9.1–9.3 s (14.2 s at load 15) |

(Two runs every piece kept, load 2–4; three with those far let go, load 5–15; at the opening nothing changes: 112
pieces, within the budget.) The pieces near the second route are made on
the ground there, then those far let go: at first the profile still
showed the first route, whose pieces were kept until it moved (244, then
137).

Tests: a ground keeping some pieces answers as the whole one, to the bit,
wherever asked, those let go made again once when asked about
(`ohl-terrain`); the pieces let go read again from the folder to the last
bit, none made anew, those the profile shows kept, and a ground check on
a ground with its far pieces let go gives the same findings, to the last
digit, as on the whole ground.

### The last frames over 100 ms on a country (2026-12-20)

The same country, one route worked on (`bench-fast`, the builds taken in
turns, the load beside each):

| Frame | Before | After |
|---|---|---|
| Opening Versions › Working on… | 165–169 ms (load 10–24) | 72–77 ms (load 10–21) |
| The wire tensions' Run | 172–176 ms (load 6–47) | 85–88 ms (load 9–42) |
| The profile's corridor painted, flying at 30 km | 27 ms | 29 ms |
| Working on, Apply one route: applied, the worst | 22–32 ms | 21–40 ms |

- **Opening Working on…** listed the routes by working out again which
  routes each section is on and every section's voltage (157 ms): it
  takes what the model keeps of both for the line worked on (another
  branch's line is still worked out for it). Test: the voltages listed
  are those of the line's potentials.
- **The wire tensions' Run** worked out what it runs on (85 ms) in its
  frame: now in its job, from a copy of the model sharing its line and
  what it keeps; the result after 0.80–0.82 s as before. What is left of
  the frame is the revision taken (library files read, 62 ms). Test: what
  a run covers is the same on the model's copy, on every route.
- **The profile's corridor** is drawn again when the view moved: its dots
  22–56 ms on the frames after a route switch, 27–29 ms at worst flying
  (none over 100 ms measured): kept.
- **After Apply** (the opening benchmark's route switch, the profile on
  the route worked on as Apply shows it; 26 switches over the runs above):
  the slowest frame 42–92 ms in 14 of them. Over 100 ms in 12:
  - in 10, one frame in the first 0.4 s took 127–234 ms, each time in
    another part (the chunks' tiles reset 118–190 ms, 21–49 ms otherwise;
    the 3D chunks asked 120 ms; parts with nothing in them 105–121 ms),
    while the ground's pieces are made on every core and the chunks'
    index on a thread; before these changes 2 of 4 switches too (129 and
    143 ms). Tried: the pieces made on seven of the ten cores: none over
    100 ms in six switches, but none in the six with every core either,
    and the ground 0.3–0.4 s later: not kept.
  - in 2, the alignments draped again on the new ground when it comes,
    128–162 ms (40–93 ms in the others).
  Not reached: both. The alignments could be draped off the window's
  thread as the chunks' indexes are ([built](#the-alignments-draped-off-the-windows-thread-on-a-country-2026-12-20));
  for the first, see the question in the report.
- Spans added for the next measures: the 3D view's parts (camera fitted,
  handles and input, picked and used, painted over), the profile's
  corridor (dots; codes, sides, drawings, ground; shapes given), the
  windows' parts (plugins; checks; fields, strings, settings; the LiDAR
  ground) and the pieces for the routes worked on.

### The alignments draped off the window's thread, on a country (2026-12-20)

On a large line the alignments are draped on the ground drawn, and their
layer of the 3D view made, on a thread of their own from a copy of the
model, as the chunks' indexes are: the view keeps what it drew of them
until they come, and takes them when they are for the line and the ground
it holds then (else drapes them again). The same code on the same line and
ground: the same points and the same layer, to the bit (test).

The opening benchmark's route switch, 13 runs of two switches (26), the
profile on the route worked on as Apply shows it:

| | Before | Draped there | Draped and their layer made there |
|---|---|---|---|
| Load | – | 5–12 | 8–16 |
| Switches whose slowest frame is the alignments | 2 (128–162 ms) | 2 (85–89 ms: the layer made from them) | 0 |
| Slowest frame 42–100 ms | 14 | 16 | 9 |
| Over 100 ms | 12 | 10 | 17 |

Not reached: fewer frames over 100 ms. The frames over 100 ms left are
other parts, each time another and more often under the higher load of
the last runs: the chunks' plan (103–205 ms in 9, the tiles reset most
of it in 7), the profile built (112–226 ms in 2), the chunks asked
(47–86 ms of frames of 129–182 ms, in 2), a window's checks or tool
windows (73–152 ms in 3), one with no part named; the first is the
question in the report of the last frames over 100 ms
([above](#the-last-frames-over-100-ms-on-a-country-2026-12-20)).

### The project's session on a country: what it holds (2026-12-20)

The 1.0 GB of the project's session ([above](#a-countrys-memory-at-rest-by-part-2026-12-20))
measured by its parts, each let go one after another (the same country,
one route worked on, then another, `country_memory_benchmark`; the
allocator's bytes, five runs, the same to some 5 MB):

| Part | Allocator, MB |
|---|---|
| Each object's stored value (88 325 objects, as JSON trees) | 707 |
| Its own line, made of them | 177 |
| Its reference index of that line | 89 |
| The wind sides of its sections | 20 |
| Its index of the objects by place (spatial entries) | 10 |
| Its index by place of the line, the other project lines, the trees, histories and pages kept | 0–1 |

The stored values written as compact JSON take 232 MB: the trees hold
three times what they say. The session's line and reference index are
its own, beside the model's line (in the rest) and the model's index
(among what it keeps).

Proposed (none built then):

- **A. Each value held as its compact JSON text**, read into a tree
  when a command, a save or a page asks for it; what compares or digests
  them compares the text (the same text for the same tree: written by
  one writer): 707 MB down to some 240 MB, some 0.47 GB less. A command
  reads the few objects it changes; what reads every object (the route
  histories, the branch pages, a whole save) reads 232 MB of text, some
  0.5–0.8 s more on a country (estimated at 300–500 MB/s read, not
  measured). Recommended. [Built](#the-sessions-values-kept-as-their-text-on-a-country-2026-12-20).
- **B. A digest of each value**, the value read again from the store
  when needed: some 0.69 GB less, every read a query (a command's undo,
  a branch page) and the store open beside it.
- **C. The session's line and index shared with the model's** (copied
  where one of them changes, as the model's copies are): some 0.27 GB
  less, beside A or B (`ohl-session` and OHL-Design).

With A and C, at rest some 0.7 GB less (4.7–4.9 GB to some 4.0–4.2 GB
resident after the opening).

### The session's values kept as their text, on a country (2026-12-20)

A of the proposals above, built ([decision
log](decisions.md#2026-12-20-built-the-sessions-values-kept-as-their-text)):
each object's value is held as its compact JSON text (`ohl_session::Json`),
read into a tree when a command, a merge or a page asks for it. A value of
few parts holding long texts (a library file kept with the line: 1 420 of
them, 134 MB of text) is held as its tree: as a tree it takes no more, and
reading its text, which every working state does, would unescape it again.
The rows of the project file are read on every core at the opening; a
revision's blobs are kept as they are read (each is the text written for
its tree, stored under its hash), only checked to be JSON.

The same country, one route worked on, then another far away
(`country_memory_benchmark`, two runs before, one after; load 4–9):

| | Before | After |
|---|---|---|
| The session's stored values (allocator) | 707 MB | 258 MB |
| At rest after the opening, resident | 4 856–4 942 MB | 4 467 MB |
| The allocator then | 3 801–4 040 MB | 3 619 MB |
| At rest after the far route, resident | 5 469–5 508 MB | 5 071 MB |
| Physical footprint then | 4.7 GB | 4.1 GB |

The session's whole-line reads on the same file (its own benchmark,
`ohl-session`'s `country_session_benchmark`: opened, a branch made and
switched to, a structure turned, both lines' edits committed, merged,
opened again; one run each after the last change, load 2–5; before, three
runs, the same to some 0.1 s but the first commit, 6.0–7.1 s):

| Step | Before, s | After, s |
|---|---|---|
| Opened | 2.04–2.05 | 1.85 |
| The working state | 0.018–0.020 | 0.019 |
| The line written whole (export) | 0.050–0.051 | 0.051 |
| A first commit | 6.0–7.1 | 5.03 |
| A branch made | 0.38 | 0.39 |
| Switched to the branch | 0.23 | 0.24 |
| The edit committed | 1.43 | 1.43 |
| Main's edit committed | 0.87–0.88 | 0.87 |
| The merge planned | 11.0–11.2 | 10.09 |
| Merged | 12.7–12.9 | 11.70 |
| The status | 0.012 | 0.011 |
| Opened again | 4.34–4.36 | 3.93 |
| Most memory held (peak footprint) | 4.25–4.34 GB | 3.01 GB |

No read slower: none needed a tree kept beside its text. The first
build was slower in five steps (opened 2.7 s, a branch made 0.9 s, the
merge 14.2 s, opened again 5.6 s): each value read again was written again
to see it was the text written for its tree, and the library files read
as text unescaped in every working state; the blobs kept as read, the
rows read on every core and the library files kept as trees brought each
back. In OHL-Design the opening's first picture 7.76 s instead of 8.00 s
and Apply's frames the same (one run each, load 15–17).

Tests: a project edited, committed on two branches, merged and saved
holds in each row the text written for its tree; read again and saved,
the same rows and blobs to the byte, the same values and line; a text
written otherwise (spaces, keys in another order) is kept as its tree
writes it, a text that is not JSON refused; 0.0 and −0.0 equal as trees
and different to the bit, as before; the session's tests (merges,
branches, histories, conflicts) unchanged.

### The session's reference index shared with the model, on a country (2026-12-20)

C of the proposals above, its part without a change in the core: the
model's reference index of its line is the session's when the line is the
session's line resolved at its version (the same objects in the same
places: the same index), instead of one made for the version; a copy of
the model taken to another thread (the worked part for Apply, the
display's pieces) holds it shared, the session copying it before a change
while one is held. The session's line itself stays apart from the model's:
its structures are not resolved, the model's are, and sharing the lists
both hold alike (sections, jumpers, spacers…) needs the line's lists held
shared, a change in the core not made ([decision
log](decisions.md#2026-12-20-built-the-sessions-reference-index-shared-with-the-model)).

The same country, one route worked on, then another far away
(`country_memory_benchmark`, one run each; load 5–12):

| | Part A built | And the index shared |
|---|---|---|
| The model's own reference index, after the far route | 94 MB | none |
| At rest after the opening, resident | 4 467–4 590 MB | 4 458 MB |
| The allocator then | 3 619–3 625 MB | 3 518 MB |
| At rest after the far route, resident | 5 071–5 153 MB | 5 028 MB |
| The allocator then | 4 024–4 050 MB | 3 957 MB |

Not reached: the far route below 4.5 GB resident (some 0.5 GB above;
the ground's pieces near both routes take 1.4 GB of it). After the first
edit taken in place the model keeps an index of its own again (89 MB):
its edit reads the index of the line before the change, which the
session's no longer is then; sharing it there too would need the edit to
work from the session's index after the change (not built).

Tests: random commands applied while the index taken before each is
held: the one held stays the index of its line, the session's the index of
its line now; in OHL-Design, the model's index (kept, the session's or
made) is its line's after every random command, undo, redo and drag, and
a copy's stays its line's through the edits meanwhile.

### The frames after a route switch, more of their work off the window's thread, on a country (2026-12-21)

The opening benchmark's route switch on the same country, 13 runs of two
switches (26) for each build, the builds taken in turns (`bench-fast`),
the profile on the route worked on as Apply shows it:

| | Before | After |
|---|---|---|
| Load | 3.8–15.1 | 4.3–12.8 |
| Switches whose slowest frame is over 100 ms | 17 | 9 |
| Their slowest frames | 103–293 ms | 104–171 ms |
| The chunks' plan or build the slowest part | 3 (90–117 ms) | 1 (35 ms of 104 ms) |
| Tool windows, menus, the model's tab the slowest part | 6 (101–204 ms) | 0 |

What changed:

- **The chunks' tiles reset** for a new index looked at every tile of the
  line's layout and freed the layout of before on the window's thread
  (118–190 ms): it looks only at the tiles built (those kept that are
  still there at the same level), and the layout of before, the chunks
  of before and the index they were for are freed off the window's
  thread (by a thread kept for it, below). Test: a reset keeps the tiles
  still there, hands back the others, draws the new ones.
- **The ground's and the drawings' chunks** are built off the window's
  thread on a large line, as the network's are (the ground's chunk
  built on it took up to 95 ms). Test: the view settles to the same
  pictures; the structures', the wires' and the ground's chunks built
  there.
- **Threads for the display's pieces** are made by one thread kept for it
  (a piece's thread started on the window's thread took 117–236 ms in a
  frame of such a start; the launcher made each in at most 3 ms), and
  what the display lets go is freed by one thread kept for it instead of
  a thread each time. The profile's corridors, drawings and parts it
  replaces are freed there too (up to 85 ms).
- Spans added: the chunks built taken, the tiles reset and laid out, the
  tool windows' parts; the opening benchmark says how many frames of a
  switch are over 100 ms and the longest a thread took to be made.

Not reached: no frame over 100 ms. The 9 left: the LiDAR points streamed
(81–168 ms in 4; their own work there is choosing the nodes for the view,
23–63 ms in the frames of 8 switches measured after, reading, taking and
dropping them a few ms), the profile's structures or corridor painted (101–121
ms in 3), the chunks' solids reset (33 ms of a 104 ms frame), one with
the 3D view's tab and no part under it (136 ms). None of these does more
work in those frames than in others (the same parts take 10–50 ms in
the frames around them): the window's thread waits for a core while the
ground's pieces, the chunks' indexes and chunks, the profile's parts and
the LiDAR nodes are made on every core. Tried on the same build, 6 runs
in turns (load 5–15): the work over every core on 8 of the 10 cores, 1
switch of 12 over 100 ms (171 ms, the points streamed) instead of 6 of 12
on every core (125–242 ms), the ground there after 3.01–3.32 s instead of
2.84–3.30 s; not kept: a change in the core, asked.

### The ground after a far route, let go first, on a country (2026-12-21)

When other routes are worked on and the ground's pieces near them are to
be made beyond the budget of those kept, the pieces far from them and
from what the profile shows are let go first: the ground without them is
handed over (and drawn) before those near the new routes are made, instead
of after; those let go are read again the same to the last bit when they
are asked for (test). While the profile is to show other routes than it
drew (Apply shows the first of them), what it drew is not taken as shown,
and the ground along the alignments it drew is not made again on the new
ground (it made 107 of the pieces let go again on a country). The profile
keeps its corridors, the ground along its alignments and the points read
by place only for the alignments it draws (test: another route shown,
those of the first let go; shown again, the same drawing to the bit).

The same country, one route worked on, then one far away, then the first
again (`country_memory_benchmark` with `OHL_BENCH_THEN=far` and
`OHL_BENCH_BACK=1`; the builds taken in turns, 4 and 3 runs, load 1.5–8):

| | Before | After |
|---|---|---|
| The ground's pieces at most, the far route | 249 | 137 |
| Its ground there after | 4.0–10.9 s | 3.6–10.1 s |
| At rest after it, resident | 4 801–4 987 MB | 4 688–4 812 MB |
| The allocator then | 3 626–3 960 MB | 3 492–3 754 MB |
| Back to the first route: its ground there after | 3.21–3.27 s | 2.71–2.79 s |
| The ground's pieces at most then | 249 | 137 |
| At rest after it, resident | 4 738–4 795 MB | 4 566–4 626 MB |
| The allocator then | 3 517–3 551 MB | 3 294–3 341 MB |
| The profile then | 487–498 MB | 312–321 MB |

(The ground after the far route takes 4 s or 10 s in both builds, the
same in turn: the slower ones are those whose opening held some 250 MB
more in the allocator.)

Not reached: at rest after the far route under 4.5 GB resident (some 0.2
to 0.3 GB above; the allocator holds 3.5–3.75 GB of it). What is held then:
the ground's 137 pieces near the far route (about 1.45 GB), the libraries
(447 MB), the session's objects and line (some 450 MB), the profile (about
300 MB). Fewer pieces would need the routes' pieces made smaller or a
narrower band along them, which changes what is drawn of the ground, not
what is computed on it: not built.

### The electric field window's steel, on a country (2026-12-21)

Opening the electric field window counted the structures' steel it shows
(structures with members, members, pieces of steel, the time a floor
takes with them) for every structure of the line, which made every
structure's body. With routes worked on it counts those of the part worked
on, where the field is computed; without, every structure's as before.
The same country, one route worked on (`country_checks_window_benchmark`
with `OHL_BENCH_ONLY=electric`, the builds one after the other, load 5–6):

| | Before | After |
|---|---|---|
| The count, on the window's thread | 1.88 s | 0.01 s |
| Memory taken by it (the bodies made) | 1 032–1 782 MB | none |
| Structures counted | 12 321 | 299 |

Test: on a generated country the counts are those of the part worked on,
only their bodies made; with every route, every structure's.

With the steel ticked (off by default), Run gives the engine every
structure's steel, which makes every body, as the count did: it is made by
the run, from a copy of the model, off the window's thread (1.9 s on it on
the country before), the window showing the run's progress meanwhile.
Test: the same field to the bit as with the steel made on the window's
thread, the steel said in its notes.

What the field itself needs: only the steel standing on a tiled floor it solves (a piece
whose middle is within the floor's box in plan). Its floors are around the
stations, the given points, the cuts and the volumes computed, so only the
structures near them; but a floor's box is the box of its tiles along the
plan's axes, so a volume along a long run of spans at an angle holds
structures far from the run, and the floors' places are worked out by the
engine during the run. Asking only those would need the floors' boxes
before the run: either worked out in OHL-Design as the engine places them
(a copy of the engine's placing, which would have to follow it to stay
the same to the bit), or the engine asking for the steel of each box it
solves (a change of the field's settings, which saved reports hold). The
first is not built (it would drift from the engine's placing without
saying so). Open: the second, a proposal.

### Two cores left free for the window, on a country (2026-12-21)

OHL-Design leaves two of the cores free of the work it splits over every
core (`ohl_core::parallel::leave_free`, [decision
log](decisions.md#2026-12-21-built-ohl-design-leaves-two-cores-free-for-its-window-a-change-in-the-core)):
the ground's pieces, the chunks' indexes and chunks, the profile's parts,
the structures' bodies and the opening's reads take eight threads instead
of ten on a 10-core machine, and its window's thread finds a core free.
Every answer is the same, in the same order (test); the profile's LiDAR
points are sorted on as many threads as the rest (the same order for any
number of parts). The LiDAR's reader threads (half the cores, at most
four), the calculations' own threads (the loads' Run, the checks) and the
other crates' own loops are as they were.

The same country, the opening benchmark's route switch (one route worked
on, then another, the profile on it as Apply shows it), 13 runs of two
switches (26) for each build, the builds taken in turns (`bench-fast`,
the load average beside each):

| | Every core | Two left free |
|---|---|---|
| Load | 4.5–15.4 | 6.6–13.5 |
| Switches whose slowest frame is over 100 ms | 11 | 7 |
| Frames over 100 ms in all | 13 | 7 |
| Their slowest frames | 105–310 ms | 113–184 ms |
| The ground near the new route there after (median) | 2.45–2.99 s (2.69 s) | 2.62–3.05 s (2.82 s) |
| The opening's first picture (median) | 7.69–7.98 s (7.85 s) | 7.74–8.02 s (7.86 s) |
| Opened again, the first picture (median) | 6.81–7.00 s (6.86 s) | 6.85–6.93 s (6.89 s) |
| The opening's ground near the route (median) | 11.27–11.49 s (11.40 s) | 11.69–11.88 s (11.81 s) |
| Opened again, its ground (median) | 10.17–10.44 s (10.34 s) | 10.68–10.84 s (10.79 s) |

(The first run of the build with two cores free took 8.12 s for the
ground after the switch and 16.64 s at the opening, as the first run of
the other build before the measures, 8.01 s and 17.19 s: left out.)

The first picture is as before; the ground near the route comes 0.4–0.45 s
later at the opening (some 4 %) and 0.13 s later after a switch (5 %),
its pieces made on eight cores instead of ten.

Not reached: no frame over 100 ms after a switch (7 of 26 instead of the
1 of 12 tried on 2026-12-21 with the work over every core on 8 of 10,
whose runs were fewer and at a lower load). The frames over 100 ms left:
the profile built (122–140 ms, 2), the chunks built taken (144 ms), the
alignments' layer made (132 ms), the 3D view's height model (115 ms), the
model's tab (125 ms), one with no part named (112 ms); each the window's
own work, which before took up to twice as long (the profile built 272
ms).

### The structure types let go, on a country (2026-12-21)

OHL-Design held every structure type of the project as read: 1 556 types
of a country (166 MB of text, which the project's session holds anyway),
557 MB in the allocator with the insulators, the second largest part at
rest after the ground near the route. Now each type is let go once the
project is open and read again, whole, from the session's text when it is
asked for ([decision
log](decisions.md#2026-12-21-built-a-countrys-structure-types-let-go-once-the-project-is-open));
the lists (the structure window and its picker, Place by station, the
tables' cells, the calculation options) are filled from an index of what
they show, made at the opening. At rest none of the 1 556 types is held
by the model; a route worked on, solved and drawn near reads none either
(its structures are merged with their types already).

The bodies as drawn (`ohl-structures-fe`, a crate of the core) kept the
library they are made again from, and with it every type: they keep a light
copy of it now. Without that change the memory was the same, only held by
them (allocator, one route worked on, everything drawn, five seconds
without frames, `country_memory_benchmark`; the resident memory falls
late):

| | Before (3 runs) | Let go by the model alone (2 runs) | By the drawn bodies too (3 runs) |
|---|---|---|---|
| Load | 2.8–11.1 | 6.7–8.3 | 3.3–13.4 |
| The structure and insulator libraries | 557 MB | 2 MB | 2 MB |
| The structures' drawn bodies | 50 MB | 606 MB | 69 MB |
| The allocator in all | 3 401–3 442 MB | 3 327–3 413 MB | 2 834, 2 881 MB; 3 166 MB with 300 MB more of the ground there |
| Resident at rest | 4 532–4 548 MB | 4 501–4 551 MB | 4 333–4 521 MB |

The opening and a switch to a far route, in turns with the build before
(`country_opening_benchmark`, the first opening and the opening again;
load 8.9–12.8):

| | Before (3 runs) | By the model alone (3 runs) | By the drawn bodies too (2 runs) |
|---|---|---|---|
| The first picture, first opening | 8.87–9.02 s | 8.68–10.62 s (8.92 s) | 8.66, 8.79 s |
| Opened again | 5.81–5.97 s | 5.56–5.73 s | 5.59, 5.62 s |
| Everything drawn, opened again | 8.51–8.54 s | 8.57–8.72 s | 8.47, 8.57 s |
| The ground of the far route there after, opened again | 2.21–2.29 s | 2.21–2.27 s | 2.22, 2.27 s |
| Memory with the ground near the route, opened again | 4 341–4 408 MB | 4 414–4 474 MB | 4 247, 4 314 MB |
| Frames over 100 ms after a switch | 1 (151 ms) of 6 switches | 0 of 6 | 0 of 4 |

(In brackets the median. A ground piece kept in the ground folder is
taken only by the program that made it: the first run of each build makes
them anew; its times of the ground are left out.)

The 15 °C state of every section by the command line on the same file
(31 029 sections) is the same to the byte, spans and points.

## A weather case solved for the view on a country (2026-12-22)

A country network of 154 routes, 12 327 structures, 31 887 sections and
30 600 jumpers with **every route worked on**: a weather case ticked in View ›
Display weather cases
([what the views calculate on a large line](../user-guide/working-on.md#on-a-large-line-where-you-look),
[decision log](decisions.md#2026-12-22-built-on-a-large-line-the-display-solves-where-you-look)).
OHL-Design's window, 3 000 × 1 900 pixels, the profile of the longest route
beside; `bench-fast`, both runs with other work on the machine (load
average 7–25 on 10 cores), a frame each 16.6 ms at most.

| | Before: every section | Now: where the view looks |
|---|---|---|
| Opening the project | 88.8 s | 5.8 s |
| Memory, opened | 5.8 GB | 2.6 GB |
| A case ticked at 600 m: first shapes / view complete | 42.9 / 43.0 s | 0.18 / 1.0 s (101 sections in view) |
| At 3 km | 43.7 / 43.9 s | 0.26 / 1.1 s (215) |
| At 12 km | 40.3 / 40.5 s | 0.30 / 1.6 s (678) |
| The whole country (400 km) | 31.3 / 31.8 s | nothing for the 3D view; the profile's own sections 0.9 / 2.0 s |
| Frames while solving: median / slowest | 2.0–4.4 / 79 ms | 3.0–5.0 / 71 ms |
| Memory more for each case shown | some 2.9 GB | 0.1–0.35 GB |
| Moved to another place at 3 km | nothing to solve | within the 0.6 s the view takes to rest and settle (169) |
| Back | nothing to solve | the same; nothing solved again |
| Flown along at 3 km, 8 s: median / slowest frame | 2.7 / 11 ms | 1.8 / 16 ms, 4 batches solved on the way |
| Flown along at 12 km, 8 s | 2.9 / 9 ms | 2.2 / 18 ms, 6 batches |
| Stopped there, near jumpers that may be taut | nothing to solve | 6.7 s until the view is complete (315) |

Edits with every route worked on, one weather case shown, the camera 1.5 km
from the tower edited (load 6–20, one run after the other); the edit solves
again what it moves of the sections solved, so it no longer grows with the
network:

| The window's thread, one | Before | Now |
|---|---|---|
| Step of dragging a tower | 12.5–14.5 s | 0.2–0.3 s |
| Tower moved | 15.0–15.5 s | 1.1 s |
| Section's tension changed | 14.8–15.3 s | 1.1 s |
| The same undone | 13.8 s | 1.0 s |

The view complete counts the profile's sections too: its route has some
1 000, solved after those in view.

**What is solved together.** As the network is, and the same with its
structures at calculation level 3 or 4 (the displayed cases take the
structures as rigid): 31 718 sections alone, and one group of 169 — the
sections at the 86 jumpers cut to a length, which may be taut and whose
passes end together. With the option *the jumpers' own pull* one group of
31 821 of the 31 887: the first look then solves the whole network, as
before. Finding the groups takes 0.1 s, once for each version of the line,
off the window's thread.

| Sections within … of the middle of the network | Exact | In the part solved | Making the part | Solving it (processor time) |
|---|---|---|---|---|
| 1 km: 28 | 28 | 42 | 6 ms | 0.07 s (0.3 s) |
| 3 km: 85 | 85 | 99 | 8 ms | 0.10 s (0.5 s) |
| 6 km: 134 | 134 | 148 | 9 ms | 0.14 s (0.8 s) |
| 12 km: 476 | 476 | 504 | 17 ms | 0.58 s (3.1 s) |
| 25 km: 1 370 | 1 527 | 2 766 | 51 ms | 4.5 s (19 s) |
| 50 km: 6 655 | 6 790 | 7 882 | 170 ms | 11.4 s (46 s) |
| Every section: 31 887 | 31 887 | 31 887 | – | 46 s (177 s) |

A view that meets the group of 169 solves it, and what is held with it, from
the start at each batch that adds sections (the pulls settle from the last
ones, so the result would not be the whole line's otherwise): some seconds
in place of tenths. It then keeps 600 sections rather than 4 000.

Measured with `country_solve_view` (`OHL_BENCH_WHOLE=1`: before) and
`country_solve_closures` (`crates/ohl-app/src/country_solve_bench.rs`), the
edits with `country_work_benchmark` (`OHL_BENCH_ROUTES=all`).

## Going up over a country (2026-12-21)

The country network with its LiDAR and its ground made in pieces (154
routes, 12 321 structures; the LiDAR read by place): one route worked on,
four more added (Versions › Working on…, Apply), and the camera from 300 m
over the first one up to the whole country, by the wheel (about the point
under the pointer) and by the keys in first person ([decision
log](decisions.md#2026-12-21-built-going-up-over-a-country-stays-fluid)).
Measured with the ignored test `country_sky_benchmark` (OHL-Design's
window, `bench-fast`; its file says how), other work beside in most runs
(the load average beside each). Three builds: the first reported laggy
(2026-12-20), the one before these changes (2026-12-21) and after them. The
time of a frame is the window's own work, its shapes cut into triangles and
the wait for the graphics card, in a window drawn off the screen: what
macOS adds to show it is not in it.

**What did not follow the camera, before.**

| What | When | What it took |
|---|---|---|
| What can be clicked made anew on the window's thread, for the snap marker | At each solve that comes in and each change of the routes worked on: so just after Apply, on the way up | 150–540 ms in one frame, one to three times a way up |
| A measuring tool held, the pointer over the view | Every move above some 10 km: the ground's pieces under 20 km of the pointer's ray made for the point under it | 0.4–3.9 s a frame (load 18–24) |
| A click of a tool on ground not made yet | From 10 km | 1.8 s in one frame |
| The snap marker looked for | Where the view rests above some 1 000 km, a whole country within the marker's circle | 100–360 ms a search |
| The alignments | At every height: pieces of 5 m, also where no ground is there to follow | 851 000 of the segments drawn, 0–3 ms of the graphics card a frame |
| The plan's labels | In every frame with the plan in view, the plan at rest | 4 ms |

The LiDAR's points, the ground, the structures and the wires did follow it:
from 30 km up no point, no piece of the ground and only the coarsest level
of the others are drawn, and the memory does not grow with the height.

**Now.** What can be clicked is made on a thread of its own from a copy of
the model (one at a time), the marker back when it comes; a click does not
wait for it. The pointer's point is found on the ground there; no move of
the pointer makes any. A click whose ground is not there waits for it, made
on a thread of its own, the window free; Escape gives it up, a newer click
replaces it; the same point to the bit. No marker is looked for from more
than 500 km, where a span is shorter than a pixel. The alignments are drawn
in pieces of 250 m where there is no ground (straight there: the same
drawing), as before on the ground. The plan's labels are placed anew when
what they say, the selection or the view changed.

**With everything there**, the pictures of 45 s up; ms a frame, the median
and the 90th percentile (every frame of the way in the span of heights),
the load beside:

| | The wheel, before | after | The keys, before | after |
|---|---|---|---|---|
| Select, the 3D view and the profile (1 512 × 945 points at 2×) | load 7.5 | load 6.9 | load 9.6 | load 4.5 |
| to 1 km | 6.1 / 10.8 | 3.4 / 9.0 | 12.3 / 19.3 | 8.2 / 15.4 |
| 1 to 3 km | 8.1 / 10.0 | 6.8 / 9.4 | 9.4 / 13.3 | 5.6 / 7.0 |
| 3 to 10 km | 8.8 / 10.9 | 7.2 / 9.6 | 11.1 / 16.0 | 6.6 / 8.5 |
| 10 to 30 km | 8.5 / 12.0 | 6.9 / 10.1 | 13.1 / 17.5 | 6.9 / 9.7 |
| 30 to 100 km | 6.4 / 9.4 | 5.0 / 7.4 | 8.3 / 10.2 | 2.8 / 3.5 |
| over 100 km | 3.9 / 7.5 | 2.3 / 4.0 | | |
| Edit, the plan beside too (2 560 × 1 378 points at 1×) | load 11.5 | load 8.1 | load 10.6 | load 7.1 |
| to 1 km | 8.3 / 10.7 | 4.6 / 8.5 | 10.5 / 16.2 | 8.0 / 13.2 |
| 1 to 3 km | 9.7 / 11.6 | 7.2 / 9.0 | 9.3 / 10.4 | 6.5 / 7.5 |
| 3 to 10 km | 10.1 / 12.6 | 7.6 / 11.0 | 9.6 / 11.9 | 7.4 / 10.4 |
| 10 to 30 km | 9.8 / 12.4 | 7.5 / 10.2 | 10.3 / 13.1 | 8.3 / 11.4 |
| 30 to 100 km | 8.8 / 10.1 | 5.8 / 8.5 | 8.6 / 9.0 | 5.1 / 5.6 |
| over 100 km | 8.1 / 8.7 | 4.5 / 5.4 | | |

The aim (a median under 17 ms and a 90th percentile under 33 ms at every
height) was met before too at these loads; the machine busy (load 14–45)
the build before had 90th percentiles up to 34 ms and medians up to 17 ms,
after up to 30 and 10 ms. What was felt is the single frames:

**The slowest frames** (over 100 ms; both ways up, with everything there
and at once after Apply, while the ground, the solves and the drawings of
the new routes come in):

| | First reported | Before | After |
|---|---|---|---|
| Select, at once after Apply | 5 (110–260 ms, load 22–27) | 4 (143–163 ms, load 12–16) | 0 (the longest 79 ms, load 11–15) |
| Select, everything there | 0 (56 ms, load 14–24) | 0 (64 ms, load 7–10) | 0 (43 ms, load 5–7) |
| Edit and the plan, at once after Apply | 3 (190–284 ms, load 8–10) | 4 (108–205 ms, load 7–14) | 3 (107–121 ms, load 10–11) |
| Edit and the plan, everything there | 1 (162 ms, load 4–5) | 1 (160 ms, load 11) | 0 (18 ms, load 7–8) |

At loads of 30–75 (eight threads of another calculation beside) every build
has frames over 100 ms: the window's thread waits for a core.

**A click** of a measuring tool in first person (the same point to the bit
in both builds; load 14–17):

| From | Before: the point after, the slowest frame | After |
|---|---|---|
| 10 km | 1.79 s, 1 785 ms | 1.53 s, 15 ms |
| 30 km | 0.02 s, 17 ms | 0.01 s, 13 ms |
| 100 km | 0.02 s, 15 ms | 0.01 s, 13 ms |

(In both of these builds each of these points was on the level of what the
view looks at, not on the ground: the lines of sight met none. Since then
a click goes down to the ground from any height, or says there is none:
[below](#a-click-from-high-over-a-country-2026-12-21).)

**The alignments**: 851 000 segments drawn before, 146 000 after (all the
layers together); the drawing hidden altogether is not faster any more
(100 km, turning: 7.1 ms shown, 6.6 ms hidden; panning at 3 km 5.2 and 6.8
ms; load 12), so their detail does not follow the distance further.

**The pictures near the ground**, 300 m over the route, at the start and
back from above: the same in every pixel.

Not reached: with the plan beside, up at once after Apply, no frame over
100 ms (three of 106–121 ms, one part of the plan's painting that takes 1–2
ms otherwise: the thread waiting for a core while the new routes' ground is
made). A click just after Apply, before what can be clicked is there, makes
its own in its frame (0.15–0.2 s).

### A click from high over a country (2026-12-21)

A tool's click took the ground no farther than 20 km from the eye, in steps
of 1 % of the distance: from high up it found none, or stepped over the
narrow LiDAR ground along a route, and the point was at the height of what the view looks at, without a word. Now the
line of sight is followed from where it comes below 9 km down to the
ground, in steps of at most 50 m; the ground it needs is made on a thread
of its own as for every click ([decision
log](decisions.md#2026-12-21-built-a-click-of-a-tool-goes-down-to-the-ground-from-any-height)).

Clicks of the distance tool on the ground 30 m beside structures of eight
places of the country, 35° down, the view at the height of the first route
(873 m); each line of sight's own ground, not made before
(`country_sky_benchmark`, `OHL_BENCH_CLICKS`; two runs of each build in
turns, load 6.8–9.1; the first run makes the pieces of the ground, the
second finds them in the ground folder). How far the point is from the one
on the same line of sight from 2 km away:

| From above | Before | After | After, the point there: made / kept |
|---|---|---|---|
| 5 km | 0.00 m | 0.00 m | 1.75 / 0.17 s |
| 10 km | 519 m | 0.00 m | 1.55 / 0.14 s |
| 20 km | 593 m | 0.00 m | 0.00 / 0.00 s (there already) |
| 30 km | 101 m | 0.00 m | 0.82 / 0.08 s |
| 50 km | 760 m | 0.00 m | 1.66 / 0.16 s |
| 100 km | 529 m | 0.00 m | 7.24 / 0.70 s |
| 200 km | 676 m | 0.01 m | 0.66 / 0.04 s |
| 300 km | 720 m | 0.00 m | 5.22 / 0.45 s |

The window meanwhile: the click itself 0.1 ms, no frame over 3 ms. The time
depends on how many pieces with LiDAR points the line of sight crosses
(below 9 km, some 13 km on at 35°), not on the height. With objects near, a click from this high takes the object within some pixels
(a structure, an attachment point), as before.

## Turning a country's 3D view (2026-12-18)

The country network above (154 routes, 12 321 structures, 31 029 sections),
in OHL-Design with the profile beside the 3D view (3 000 × 1 900 pixels), as
a user has it; also with a terrain surface and with 10 226 masts at outline
level 2 drawn with their members ([decision
log](decisions.md#2026-12-18-built-turning-the-3d-view-of-a-country-stays-fluid)).
Each frame of a turn timed by phase: slowly (0.6° a frame), fast (2.9° a
frame) and by a mouse drag (5 points a frame), the pointer over the view, the
whole network and 30 km, 3 km and 600 m in view. The machine was busy with
other work in every run (10 cores; the load average beside each column):
"before" and "after" ran one after the other. A frame of 16 ms is 60 pictures
a second; the frames over 33 ms are counted.

**Which frames dropped, and why (before).**

| Frames | When | What took the time |
|---|---|---|
| Every frame of a turn, 16–32 ms of it | The pointer over the 3D view, the outlines drawn | The snap marker looked for anew in each frame (`pick search`), the camera having moved; among 11.9 million segments |
| One frame of 0.6–2.7 s | The first frame with the pointer over the view after the line or what is drawn changed, also in the middle of a turn | What can be clicked made for the whole country (`pick set made`): every member of every tower and every piece of wire |
| Every frame, 9 ms of it | A tower with outlines selected (Properties beside) | Its legs and their reveals worked out again (`properties: legs`) |
| Single frames of 25–80 ms | Under load, any view | The graphics card (`gpu`) or cutting the window's shapes into triangles (`tess`, 5 ms a frame: the profile's 9 000 shapes and 240 000 vertices drawn again in each frame while the 3D view turns) |
| One frame of 0.3–1.4 s | Versions › Working on…, Apply | The part solved for the routes (`worked part made`), the network's chunks planned anew (`3d layers rebuilt`), the profile of the route |

**Turning, every route worked on**, median ms (frames over 33 ms of those
timed):

| | Before | After |
|---|---|---|
| No terrain (load 39–65) | | |
| The whole network, the pointer over it: turning slowly / fast / by the mouse | 18.5 (18 of 90) / 22.7 (20) / 18.5 (12) | 9.9 (6 of 90) / 10.7 (0) / 10.8 (0) |
| 3 km in view: slowly / fast / by the mouse | 14.7 (23) / 12.3 (14) / 11.4 (7) | 9.0 (0) / 8.9 (0) / 8.6 (0) |
| Flying at 3 km; zooming in from the whole network | 11.5 (29 of 150); 10.3 (14) | 9.7 (0); 8.6 (0) |
| A structure selected, turning | 11.3 (5 of 40) | 8.9 (0) |
| The first frame with the pointer over the view | 1.1 s | 0.37 s |
| Terrain (load 35–52) | | |
| The whole network: slowly / fast / by the mouse | 27.3 (30 of 90) / 29.9 (32) / 19.4 (13) | 14.9 (8) / 14.7 (6) / 15.9 (6) |
| Flying at 3 km; zooming in | 19.2 (34 of 150); 21.4 (40) | 14.3 (2); 15.9 (4) |
| The first frame with the pointer over the view | 1.5 s | 0.38 s |
| Masts with outlines (before load 34–103, after 14–35) | | |
| The whole network: slowly / fast / by the mouse | 18.2 (2) / 22.1 (6) / 15.0 (0) | 6.5 (0) / 6.5 (0) / 6.6 (0) |
| 3 km in view, by the mouse | 11.9 (7 of 90) | 5.1 (0) |
| The first frame with the pointer over the view | 2.7 s | 0.49 s |

**One route worked on, masts with outlines** (before load 30–46, after
43–57): the whole network, turning slowly / fast, 16.1 (31 of 90) / 17.4
(29) ms before, 9.5 (8) / 9.5 (8) ms after; with a tower selected 50 (28 of
40) ms before, 9.3 (4) after; the first frame with the pointer over the view
2.7 s before, 1.2 s after.

What can be clicked: 11.9 million segments before (outlines), 1.2 million
after, the structures and spans as boxes whose segments are made when the
pointer comes within them on the screen; made in 0.4–0.5 s at load 15–40 (of
which finding the pieces 0.2–0.3 s, the runs 0.1–0.2 s). Not built: a
background thread (the model is not shared between threads), points held in
`f32` (the segments are 1.2 million now, some 60 MB in `f64`; precision
kept).

**What the outlines cost.** At the opening 106–182 s and 7.3–9.5 GB against
89–100 s and 4.3–5.1 GB without (the loads differ; the memory includes what
the system compressed). Turning, nothing more once the marker waits: the
members are drawn within 2 km only (chunk level 0) and the rest as the shaft
line. What can be clicked was 2.7 s and 0.6 GB of segments; now 0.5 s.

**The profile beside the 3D view** costs 2–7 ms of each frame while the 3D
view turns: with it closed (one route, load 35–48), turning the whole network
takes 3.4–3.8 ms a frame against 5–11 ms with it open; its 217 000 vertices
are cut into triangles again in every frame (`tess`), though they do not
change. Tried and given up: keeping its lines cut into triangles between
frames (the same vertices, tested): 8 300 shapes became 4 600, but each frame
still copies the 217 000 vertices, and no gain could be told from the
scatter of the runs. What would help: the profile drawn into an image kept on
the graphics card while it does not change. Proposed, not built.

**The scatter.** The same program on the same view gives frames of 4.6 or
8.5 ms from one run to the next on this machine under load (egui's cutting
into triangles 2.0 or 4.5 ms for the same 217 000 vertices: the cores it runs
on); only differences larger than that are counted above. The pictures of
the five 3D views (3 000 × 1 900, the profile beside) are the same as before
to the pixel.

Not reached: frames over 33 ms remain under load, from the graphics card and
from cutting the window's shapes into triangles; with terrain the median
stays at 15 ms (the terrain 5–6 ms on the graphics card); the first frame
with the pointer over the view after a change takes 0.4–0.5 s; the frame of
Apply in Versions › Working on… (0.3–1.4 s).

Measured with `country_view_benchmark` (`crates/ohl-app/src/country_bench.rs`:
the turns, the pointer coming over the view, `OHL_BENCH_PROFILE=closed`,
`OHL_BENCH_PICKSETS`).

### The graphics card's time with dense LiDAR points (2026-12-19)

The country network with LiDAR on 50 routes, one route worked on, the 3D
view 600 m above it (some 600 000 points and 870 000 segments drawn),
load 7 to 12 on 10 cores; a frame, ms (median / the slowest; frames over
16 ms of 90):

| | Before | After |
|---|---|---|
| Turning, fast | 16.2 / 32.2 (47) | 12.2–12.4 / 18.7–18.8 (2–5) |
| Turning, slowly | 13.4 / 23.7 (29) | 11.0–11.1 / 14.6–15.0 (0) |
| Turning by the mouse | 14.7 / 26.6 (33) | 10.5–11.5 / 15.5–16.8 (0–1) |
| of which the graphics card, turning fast | 12.3 / 23.0 | 8.6–9.0 / 10.4–10.5 |

The app's own work was 1.5–1.7 ms of these; the rest the graphics card's.
Each point and each segment is a square of a width in pixels made from
one instance: now as a strip of 4 corners, not a list of 6 (the same two
triangles, split along the same diagonal); points all opaque (the
LiDAR's) are drawn without blending (the same colours), and without a cut
view's box no fragment is discarded, so the graphics card draws only
what is in front. The same picture to the bit (test: a scene of 400 dots
and 200 segments of many widths, some translucent, rendered by the
renderer before and after; with the other diagonal 8 of its 76 800
pixels differed, where two segments cross at one depth). The points are
not fewer: nothing thinned.

### Applying routes in Versions › Working on… (2026-12-18)

The frame of Apply, timed by phase (one route of the country network
worked on, then another; then half the routes; load 35–144, so the totals
scatter by two):

| Phase | One route | Half the routes | Every route |
|---|---|---|---|
| The part solved for the routes (`worked part made`) | 0.36–0.70 s | 0.76–1.1 s | – |
| of which: the line's index (once, then kept) | 0.17–0.35 s | – | – |
| of which: what solves sections together | 0.14–0.26 s | 0.15 s before, 0 after | – |
| of which: the part copied | 0.03–0.08 s | 0.58–0.87 s | – |
| The network's chunks planned anew (`3d chunk index made`) | 0.37–0.68 s | 0.46–0.65 s | 0.08–0.25 s |
| The profile of the route (`profile: build`) | 0.15–0.26 s | 0.26–0.50 s | 0.16–0.45 s |
| The whole frame | 0.9–1.7 s | 1.6–2.2 s | 0.35–0.8 s |

Built: what solves sections together (assemblies, spacers, jumpers' pulls)
does not depend on the routes; it is kept by the line's version, so a second
Apply on the same line skips it (test: the part the same as found anew, for
every route of a synthetic country). Not built, proposed:

- **The chunks planned for the routes changed only.** Each Apply makes the
  index of every layer of the network again (the structures and the wires of
  all 154 routes), though only the routes ticked or unticked change (their
  wires solved or drawn from their stringing data, faded or not). Keeping the
  index by route and remaking those of the routes changed would take the
  0.4–0.7 s to some tens of ms for one route. A change to `chunks.rs`
  (ohl-app).
- **The profile made on a thread.** 0.15–0.5 s on the screen's thread; the
  model is not shared between threads, so the line's pieces the profile reads
  would have to be copied for it first.
- **The part copied** grows with the routes ticked (0.9 s for half a
  country); it is what is solved, so it stays, but it could be made on a
  thread while the view shows the routes as not calculated yet.

### A cloud's points per class counted after the opening (2026-12-25)

What the opening still read of every block of a large cloud (the points per
class, those withheld, and once the index of the blocks in a file of before
2026-12-18) is read after it
([decision log](decisions.md#2026-12-25-a-clouds-points-per-class-counted-after-the-opening)).
Measured on an invented network of 12 000 pylons with invented points in 64 m
squares around each (553 026 blocks, 22 million points: few in each block, as
the lists of the blocks are what is measured), one route worked on, the file
already read from the disk, three openings each in turns, other builds
running (load 9–35 on 10 cores):

```bash
cargo test --profile bench-fast -p ohl-app opening_with_many_lidar_blocks -- --ignored --nocapture
```

| | Before (read at the opening) | After: the model there | Its counts there, after that |
|---|---|---|---|
| The index there (load 9–12) | 3.9–4.0 s, of which 0.09–0.10 s | 3.9 s (the first 4.6 s) | with the first picture |
| No index, a file of before (load 9–11) | 4.9–5.2 s, of which 1.1–1.2 s | 3.9 s | 1.3 s |
| The index there (load 33–35) | 5.1 s, of which 0.09–0.10 s | 4.9–5.5 s | with the first picture |
| No index (load 32–34) | 5.8–6.1 s, of which 1.2–1.4 s | 4.5–4.9 s | 1.4 s |

- "Before" is the same build reading them before the window opens: the same
  work in the same place as until now.
- What is gained is 0.1 s for half a million blocks at each opening, and the
  index once; both grew with the points. Not measured: a file not yet read
  from the disk (on 945 million points in 59 930 blocks the index took 5.5 s
  at the first opening,
  [2026-12-18](#opening-a-countrys-lidar-without-reading-its-points-2026-12-18)),
  and blocks as full as a survey's.
- Closed while the index is made: 31–115 ms until the project is let go.
- One frame of 206–210 ms when the ground's making began, the routes' spans
  looked for in it: now looked for on its thread; the slowest frame while the
  index is made is then 110–130 ms, the profile's wires painted (at load 32–34).

### The memory for the ground and the LiDAR points (2026-12-25)

One limit for the ground's pieces and the points drawn
([user guide](../user-guide/calculation-options.md#the-memory-for-the-ground-and-the-lidar-points)).
Measured on an invented line of 300 pylons, a route worked on with 88 pieces of
ground (a point for 4 m²), 16 points/m² on 1.5 km by 1.5 km in view, a point
budget of 60 million, each limit a process of its own (load 9–44, other builds
running):

```bash
OHL_BENCH_GB=2 cargo test --profile bench-fast -p ohl-app \
  the_views_memory_at_several_limits -- --ignored --nocapture
```

| Limit | Pieces of the ground | Points drawn (kept) | The whole program, before the view → after |
|---|---|---|---|
| 0.5 GB | refused: 0.8 GB needed | 6.5 (8.6) million | 1.0 → 2.0 GB |
| 1 GB | 88 | 2.4 (3.2) million, said in the view | 1.1 → 1.9 GB |
| 2 GB | 88 | 6.5 (8.6) million | 1.1 → 2.4 GB |
| 8 GB | 88 | 6.5 (8.6) million | 1.0 → 2.0 GB |

- **A point kept takes 39 to 48 bytes** (the program's memory at 1 GB against
  that at 2 and 8 GB, by the points kept; one of four pairs gave 102, at load
  over 30, not explained); 45 are reckoned.
- **A piece of ground is reckoned at 9.5 MB** as measured on a country's dense
  ground (112 pieces: 961 MB, and 95 MB drawn); these sparse ones take less, so
  a sparse ground is refused earlier than it need be.
- The same check (ground and points) at five limits: every finding and note
  the same to the last digit (test
  `a_check_gives_the_same_numbers_at_any_limit`).

### What a long session holds (2026-12-26)

A piece of the ground is held in three large blocks and a small one: its points
(24 bytes each), its triangles (12 bytes each, twice as many), and the lists by
which a place finds its triangles. On the dense ground of the section below
(379 pieces) the first two take 2.3 MB each on average, a whole piece 7.3 MB.

Before, the ground along what the profile shows was made without a limit and
kept while it was shown. With every alignment of a country shown that is its
whole ground: 4 771 pieces on the country of 2026-12-19, some 45 GB at the
9.5 MB reckoned for each, made one after the other for hours.

Hours of work in short, on an invented network of 1 000 structures and 12
routes with 506 pieces of ground (test
`moving_round_a_country_stays_within_the_limit`, with `OHL_SOAK_ROUNDS=500`,
129 s): the routes worked on, what the profile shows, the weather case and the
place looked at changed 500 times, every other time before anything was there,
with room for 90 pieces.

| | Before | Now |
|---|---|---|
| Pieces held once nothing runs | 115 in the third round (the test stops there) | never more than 90, none beside the project's ground |
| Pieces held at the most, while one ground takes the place of another | not measured | 136 |
| After the project is closed | not measured | none |

While the ground of other routes is made, the one before is still being drawn
or read for a moment: both together may take up to twice the limit.

### Where a country with a survey's points spends its time and memory (2026-12-26)

An invented network of 12 000 structures, 147 routes and 50 936 sections, with
1.26 thousand million invented LiDAR points in 81 854 blocks (15 400 a block,
9.8 GB; 16 points per m², 200 m wide, along 298 km). Five routes worked on:
2 123 sections, 136 km; five weather cases. `bench-fast` build, 10 cores, load
9 to 48 from other work: the times are upper bounds.

| What | Time | Memory |
|---|---|---|
| Opened: the model there | 5.1 s, the second time 3.8 s | 1.2 GB |
| first picture; points near the routes drawn | 5.5 s; 6.1 s | |
| ground of the five routes there (185 pieces) | 19.6 s, from the pieces kept 5.8 s | 3.5 GB at rest, 1.5 of it the ground |
| Flying at 30, 3, 0.6 km | median 6, 7, 11 ms a frame, worst 38 ms | |
| Moving the plan | median 2 to 9 ms, worst 46 ms; once 116 ms when the pointer comes over it | |
| A sixth route ticked | one frame of 0.14 s; its ground there after 0.6 to 1.1 s | |
| Clearances of the wires to points (213 million of the classes, 7 positions) | 168 s | 10.6 GB at the most |
| Tree check with falling trees (82 million points) | 17 min | 7.4 GB at the most |

The three largest costs, none of which needs another file format:

1. **The tree check.** 97 % of the time is the ground's profile between a tree
   and the wire, worked out anew for each tree and direction. While its window is
   open every frame costs 83 to 120 ms (the voltages of the whole network worked
   out again), and the frame that takes the result 7 s. The invented trees stand
   closer to the wires than on a cleared corridor, and make more falls to look at.
2. **The clearances to points.** Every point is held in 32 bytes, in one list
   that doubles as it grows, and looked at on one core for each position: some
   125 of the 176 s of a second run. Solving and listing the wires took 25 s,
   reading the points 20 s, the ground (on every core) a few seconds.
3. **The ground's first making** (13.5 s here, on every core), and its memory.

### The tree check and the clearances to points, before and after (2026-12-27)

The first two of the three costs above are taken down; built, in active
development (not approved yet). The invented network above with fewer points,
before and after on the same files, one after the other: for the clearances 137 million points (23
million of the classes, 1.3 GB), for the tree check 21 million (dense, 16 a m²,
on a tenth of one route only; 0.3 a m² elsewhere), so that a run takes minutes.
Load 13 to 41 from other work, 10 cores: the times are upper bounds, and
"processor" the time on all cores.

| What | Before | After |
|---|---|---|
| Clearances to points, one route of 15.8 km | 87 s, 2.8 GB | 40 s, 2.6 GB |
| the same, five routes (136 km) | 133 s, 4.2 GB | 61 s, 4.0 GB |
| Tree check, one route | 140 s (processor 534 s) | 38 s (154 s) |
| the same, five routes | 88 s (542 s) | 29 to 34 s (186 s) |
| A frame while the Vegetation window is open, five routes | 101 to 148 ms, all of them | under 50 ms, one of 72 ms |
| The frame that takes the result, five routes | 537 ms | 134 to 209 ms |

Every result is the same to the last bit: each run's report — every finding,
distance and note, in their order — gave the same check sum before and after.
With all 137 million points and the 5.4 million findings of the dense route
(invented trees close to the wires) the tree check now ends after 277 s, 5.1
GB at the most, and the frame that takes the result is 0.23 s; before, it had
not ended after 900 s.
The line's voltages are kept by its version; the findings are grouped into work
sites, and placed along the profile, off the window's thread where there are
more than 5 000.

### A tick in Working on… measured again (2026-12-26)

The invented network above, one route of 145 structures worked on, then
another of 90 structures 387 km away (`country_opening_benchmark` with
`OHL_BENCH_THEN=far`; load 14–24): the slowest frame 42 ms at the first
opening and 29 ms at the next, none over 100 ms, the ground near the new route
there after 0.39 and 0.27 s. The 0.3–1.4 s of 2026-12-18 are gone since the
heavy pieces are made off the window's thread
([2026-12-20](#a-route-ticked-and-applied-its-heavy-pieces-off-the-windows-thread-on-a-country-2026-12-20));
on a network with a survey's points 45–106 ms were measured then. Nothing
further built.

### Aerial photos made into tiles for a server (2026-12-27)

`cargo test --release -p ohl-background --lib -- --ignored --nocapture photo_rates`:
eight invented pictures of 10 000 × 10 000 pixels of 0.1 m (GeoTIFF,
1.64 GB), ten cores, load about 20.

| | Tiles | Said | Made (the file) | Time said | Time |
|---|---|---|---|---|---|
| corridor of 1 km along 4 km | 10 106 | 129.3 MB | 125.6 MB | 3.7 s | 4.6 s |
| everywhere, 8 km² | 16 637 | 207.1 MB | 206.8 MB | 4.6 s | 6.2 s |

The estimate itself takes 4.8 s: three pictures read one after the other.
At most 249 tiles waited for a picture beside theirs (some 50 MB). Pages of 16 KB
made the file 40 % larger than its tiles; SQLite's usual 4 KB: 7 %.

### Aerial photos handed out while others edit (2026-12-27)

`cargo test --release -p ohl-server --features network --lib twenty_fly -- --ignored --nocapture`:
a network of 240 invented pylons, a background of 4 km × 4 km (photo pixels of
1 m, heights every 10 m). One user moves a structure 300 times, one after the
other; the time from sending to the answer. Twenty viewers, who see everything, each ask for a new
view of 12 tiles five times a second and hold nothing. Server, viewers,
database and other work on the same ten cores.

| | p50 | p95 | Longest |
|---|---|---|---|
| alone | 26 ms | 27 ms | 33 ms |
| 20 viewers joined, asking for nothing | 26 ms | 27 ms | 33 ms |
| 20 viewers flying | 29 ms | 37 ms | 46 ms |
| 20 viewers flying, all asking in the same instant | 26 ms | 65 ms | 70 ms |

The viewers got 1 191 tiles a second in all (12 MB/s), nobody fewer than
1 056 in 18 s. The tiles were small (10 kB). An office's own files of
60 MB a km² with pixels of 10 cm would come to some 40 kB a tile: not measured.

**Viewers who see some routes only.** For them the thread that keeps the
edits gathers which lines they see, for each user anew once a minute.
`twenty_who_see_some_routes_of_a_country` measures it: the synthetic country of
12 000 pylons on 147 routes, twenty viewers of three routes each, every second
one with a region of 50 km × 50 km as well, flying as above; one user makes
600 edits. In the test the lines are gathered every 5 s instead of every minute, so
the work is met twelve times as often. *Before*, each user's lines were gathered in one
go, object by object. *Now* a model's lines are written down once for everybody, 2 ms
at a time between the edits, and the threads that read the tiles decide who sees what.
Both on the same computer one after the other, busy with other work:

| | | Before | Now |
|---|---|---|---|
| 147 lines | one hold of the edits' thread: p50 / p95 / longest | 2.4 / 6.5 / 6.8 ms | 0.02 / 0.6 / 2.0 ms |
| | an edit, 20 flying | 14 / 27 / 54 ms | 12 / 17 / 28 ms |
| | an edit, 20 joined, asking for nothing | 11 / 19 / 38 ms | 9 / 10 / 11 ms |
| the country as one line | one hold of the edits' thread | 24 / 28 / 30 ms | 0.02 / 2.7 / 4.9 ms |
| | an edit, 20 flying | 20 / 32 / 216 ms | 20 / 27 / 38 ms |
| | an edit, 20 joined, asking for nothing | 17 / 18 / 19 ms | 17 / 18 / 40 ms |

A second run of *Now*, while other work kept the computer busier, held the
thread 0.03 / 2.0 / 12.6 ms (147 lines) and 0.04 / 2.6 / 5.9 ms (one line). The edits
beside it were slower than in the table, also with nobody asking for tiles: with 20
flying 52 / 248 / 747 ms and 20 / 31 / 342 ms. There is no run of *Before* under that load to
compare with.

**Tiles made while one edits.** `one_edits_while_the_tiles_are_made`: a user
moves a structure again and again while the tiles of 25 pictures of 10 000 × 10 000
pixels are made in the server's own process, by one to eight threads, five rounds of each in
turn. Other work kept the ten cores busy (load average 19 to 10):

| Threads | Edits | p50 | p95 | Longest | Tiles a second |
|---|---|---|---|---|---|
| none made | 750 | 10.6 ms | 59 ms | 135 ms | |
| 1 | 750 | 9.5 ms | 29 ms | 82 ms | 500 |
| 2 | 745 | 19.5 ms | 73 ms | 186 ms | 940 |
| 4 | 560 | 9.5 ms | 28 ms | 168 ms | 1 780 |
| 8 | 195 | 20.6 ms | 82 ms | 225 ms | 2 790 |

The other work moves these figures more than the threads do: one, two and four cannot
be told apart. Two earlier runs, one after the other, had edits of up to 0.6 s beside eight threads and
0.1 s without. OHL-Server uses two while it hosts, so that a computer with fewer
cores keeps some for the edits: a third of the speed of eight.

**Moving in the web viewer** (WebGPU, 1280 × 800 pixels, a screen of 120 frames
a second, an invented landscape of 12 km × 12 km with pixels of 0.25 m near
the line): 700 frames panning and zooming, tiles arriving meanwhile. Between two frames
8.3 ms (p95 8.5 ms, longest 17 ms) in 3D, 8.3 ms (8.4, 17) in the plan: the same as with
the background off. A frame's own work was 1 ms.

**A height tile for a browser** is packed again at each request: 1.8 ms (46 kB
kept, 43 kB sent). Nothing keeps it for the next one: two threads make about a
thousand a second.

## Lists of a whole country (2026-12-17)

The lists to choose from, with the routes worked on first and the rest folded
([decision log](decisions.md#2026-12-17-built-lists-show-the-routes-worked-on-first-the-others-folded)).
The rows are made once per version of the line and of the routes ticked, the
ticks counted again when they change, and only the rows in view are laid out.
Aim: under 2 ms a frame. `bench-fast` build on a computer busy with other work
(load average about 150 on 10 cores): the longest frames are those where the
program was made to wait, the median is the one to compare.

| | Time |
|---|---|
| 12 000 pylons on 154 routes, a frame of the list, still and typing | 0.12 ms (longest 1.7) |
| the same, its rows made (once) | 10 ms |
| 30 000 rows with ticks, 15 000 ticked, a frame | 0.12 ms |

On the synthetic country (12 000 structures, 50 936 sections, 43 041 jumpers,
147 routes), one route worked on:

| | Time |
|---|---|
| Go to's list, a frame: still | 0.01 ms |
| while typing, each frame another text | 0.32 ms (longest 21) |
| the fields' span table, a frame | 0.09 ms (the first, which makes the rows and counts the ticks, 82) |
| its rows made (once) | 0.6 s |
| the rows of the structures, the sections, the circuits made (once) | 7, 105, 12 ms |
| those of the routes and of the alignments | under 0.4 ms |
| which routes every object is on (once per version of the line; needed before too, whenever routes are ticked) | 1.1 s |

The frames were measured for the lists alone, without the rest of the window.
Measured with `worked_lists_benchmark` and
`a_line_of_12_000_is_listed_within_its_time`
(`crates/ohl-app/src/tests/worked_lists.rs`).

## Several versions of wires and towers on a country (2026-12-27)

What it costs that routes are pinned to releases of their own: the synthetic
country of 12 000 structures (147 routes, 50 936 sections, one weather case),
every other route on heavier wires, or on heavier wires and another version of
its structure type. 8 909 sections and 780 towers then lie on routes of both.
Measured once, on a machine busy with other builds (load 25 to 30): the same
solve took 50 to 123 s in one run, so read the times as sizes, not to the second.

| | One set | Two, wires alone | Two, wires and types |
|---|---|---|---|
| The structure loads, each section under its own set | 50 s | 123 s | 55 s |
| The line under each other set made | — | 5.9 s (1) | 3.9 s (2) |
| The loads again under each other set | — | 85 s | 108 s |
| Every combination at a tower put together | — | 87 s, since then **3.7 s** (62 more sets of loads) | 4.9 s, since then 2.9 s (none: such a tower takes one set at a time) |
| The note on it | — | 9.3 s | 11 s |
| The sections' temperatures, one ambient case | 0.2 s | not measured | 1.5 s |

- **On the routes worked on it is seconds**: 600 structures (7 routes, 57 such
  towers) take 0.7 s with one set, 1.6 s with two of wires, 2.5 s with two of both.
- **The combinations grew with the square of the line**: 0.12 s at 600
  structures, 87 s at 12 000. For each tower `ohl_loads::each_set::states` read
  all the loads of the line again to find its own. Since 2026-12-27 it sorts
  them by tower once: 0.09 s and **3.7 s**, the results the same to the bit
  (a test compares both ways on the example lines). Measured once each, the second
  time on a quieter machine (load 7 to 13): of the other times, whose code did
  not change, the loads of one set took 60 s (50 s before) and the loads again
  under the other wires 40 s (85 s before).
- **A tower's versions looked up** took 0.83 s a tower on the whole line. The
  programs ask it of the part of the line around the tower, never of the whole
  line, where it takes 39 ms at most (measured at 600 structures).
- **Not measured**: the towers' strength check under each version. The synthetic
  towers have no type with members; it runs once more for each set of loads.

```bash
cargo test --profile bench-fast -p ohl-reports --test each_version_speed \
  -- --ignored --nocapture
```

`OHL_BENCH_PYLONS` sets the size.

## The checks with one route of a country worked on (2026-12-17)

The checks keep to the routes worked on and read the wires of the other
routes within reach as targets
([decision log](decisions.md#2026-12-17-built-every-check-keeps-to-the-routes-worked-on),
[theory](../theory/scoped-checks.md#checks-run-on-the-routes-worked-on)).
On the synthetic country (12 000 structures, 50 936 sections, 147 routes, 5
weather cases), `bench-fast` build, the time from Run to the result, on a
computer busy with other work (load average 25 to 110 on 10 cores; the times
vary by about a third between runs):

| Check | Whole line (as before) | One route worked on (514 sections) |
|---|---|---|
| Galloping | stopped by its time limit (300 s) after 416 s | 9.7 s, 10 480 pairs |
| Ice shedding | 628 s, 2 794 909 pairs | 2.3 s, 26 851 pairs |
| Wire tensions | 84 s, 102 110 rows | 0.8 s, 1 194 rows |
| Strings | 102 s, 204 220 rows | 0.8 s, 2 388 rows |
| Internal clearances | 121 s | 1.0 s |
| Distance between conductors | stopped by the plugin's time limit (300 s) after 513 s | 2.2 s, 5 208 pairs |
| the same, with the wires nearby | stopped by its time limit after 500 s | 4.3 s, 15 488 pairs |
| Stringing charts | 716 s, 50 936 sections | 6.0 s |
| Line summary report | 209 s | 2.3 s |
| Heights report | 0.1 s | 0.6 s |

The heights report, with no height limit given, reads the structures alone:
on one route most of its time is the preparing of the route's part (below).

**At Run** the window prepares the part of the line it runs on: 0.35 to
0.6 s on the window's thread (0.6 to 0.9 s before the line's index was kept
with the line's version). With every route worked on, or none, nothing is
prepared.

**Safety volumes** at their default step of 5 cm take minutes even on one
route (more than 5 minutes for the 514 sections, stopped): they are
measured on the example line only.

**Found and fixed on the way:** the galloping and ice shedding checks
looked for the pairs of wires by comparing every wire with every other
(now by structure, in a table); the distance between conductors searched the whole
line for each wire's section and shape and for the structures of each
pair's spans (now tables made once per run; the whole country's run was
stopped after 25 minutes still finding the wires' sections, now it reaches
the plugin's time limit). On the whole line, minutes of each such run go
(seen in a profile, not timed) to finding each solved section's line again when the bundles are
drawn (`ohl_line::bundles::BundleLines::new` searches the sections for every
shape): a change in the line crate, not made here.

### The checks' windows on a country with its LiDAR and ground (2026-12-19)

The country network with the masts' outlines and the LiDAR of all its
routes (31 029 sections), its ground kept (4 771 pieces of 1 km, 112 made
near the route), one route worked on (515 sections), `bench-fast` build;
each check's window opened and Run, timed on the window's thread (the
frame of Run), to the result, and the slowest frame meanwhile; before:
load 8 to 15; after: load 9 to 13 (a second run at load 14 to 17 was
faster throughout):

| Check | Run's frame, ms | Result after, s | Slowest frame meanwhile, ms |
|---|---|---|---|
| Wire tensions | 853 / 1 096 (598) | 1.6 / 2.3 (1.2) | 111 / 162 (87) |
| String checks | 160 / 55 (32) | 0.7 / 1.1 (0.5) | 14 / 45 (12) |
| Internal clearances | 169 / 66 (38) | 1.2 / 1.4 (0.8) | 221 / 274 (178) |
| Wire clearances | 225 / 232 (185) | 11.8 / 10.7 (6.4) | 153 / 69 (48) |
| Vertical clearances to the ground | 608 / 152 (422) | 29.9 / 19.2 (14.5) | 4 504 / 261 (171) |
| Radial clearances to the ground | stopped after 20 min / 151 (443) | – / 19.6 (14.5) | – / 293 (164) |

(before / after, the second run after in brackets; it ran before the
ground clearances took the line's copy as their own.)

What scaled with the network and not with the route: the radial
clearance to the ground counted the ground's triangles for its marks,
which made every piece of the country's ground (4 771 pieces, more than
20 minutes; now the marks grow with the triangles met, only the pieces
near the wires made: test on a ground made when asked, the same results
as on the ground with every piece there, only the pieces near the wire made);
the ground clearances' estimate in their window went through the whole
line at each frame and looked for each section's first among all of them
(now made again only when the line, its options, the points or the routes
worked on change, by a table of the sections' ids, on the sections the
run takes); each check's Run worked out again what solves the network's
sections together (120–130 ms; now the one kept by the line's version:
test, a check's part made with it is the one made anew); the ground
clearances copied the whole line once more for the local conditions
(about 270 ms; now the copy with the check's settings is taken as it is).

What remains: the first check Run after a change of the line takes the
line's revision, the whole line written out and hashed (about 830 ms on
this network; the following checks find it kept; 21–24 ms since
2026-12-20, below); the parts of the line each check runs on (60–190 ms).

#### The line's revision by parts (2026-12-20)

The revision every result is stamped with (`Model::revision`) hashed a
copy of the whole stored line written out as JSON on one core, and the
project's library files as their debug text (every character looked at
for escapes). Now the line is hashed as it is, without a copy: its own
settings in one part, its structures and its sections by parts of 512,
the parts on every core (every field of the line named in the code, so
that a field added later is not left out unseen); the library files'
names and texts are hashed as they are. The revision is never stored
(a saved run takes the model's revision when it is read), so no file
changes; the values are hashes of the same content as before, now
computed otherwise.

The same network, one route worked on, its ground kept, the wire
tensions' Run, the first check after the opening (`bench-fast`, load
5–8, two runs each, the builds taken in turns):

| | Before | After |
|---|---|---|
| The revision taken at Run | 495–500 ms | 84–87 ms |
| of which the line (at every change of the line) | about 235 ms | 21–24 ms |
| of which the library files (once after the opening and after a library change) | about 260 ms | 62 ms |
| Run's frame in all | 582–589 ms | 170–173 ms |

Test: the line's hash is the same for the same content (a copy, again)
and another for a change in any part (a structure in the first and the
last part, a section, the line's name and coordinate system, a structure
moved to the next part, one structure fewer and one section more, the
other calculation options), the same when only the calculation option of
the ice and wind changes (said on its own) and when what is not stored
(the weather cases given) changes.

#### The wire tensions' Run before and after the checks' work (2026-12-20)

Its Run's frame was measured 853 ms before the work above and 1 096 ms
after it, at different loads (8–15 and 9–13). On the same machine at the
same load, three runs each, the builds taken in turns (load 5–10; the
window benchmark added to the build before):

| | Before the checks' work | After it | With the line's revision by parts |
|---|---|---|---|
| Run's frame | 679–686 ms | 578–585 ms | 170–173 ms |
| The result after | 1.28 s | 1.18–1.19 s | 0.80–0.81 s |
| The slowest frame meanwhile | 74–75 ms | 74–77 ms | 74–75 ms |

Not slower: about 100 ms faster (what solves the sections together kept
by the line's version, 101–103 ms each Run before); the two numbers of
before differed by the load. What remains in Run's frame: the part it
runs on (`run: what it runs on`, 85 ms).

Measured with the ignored test `country_checks_benchmark`
(`crates/ohl-app/src/country_checks_bench.rs`), on a country file of your
own (the synthetic country of the lists' benchmark):

```bash
OHL_BENCH_FILE=country.ohl OHL_BENCH_ROUTES=one OHL_BENCH_ONLY=galloping \
  cargo test --profile bench-fast -p ohl-app country_checks_benchmark -- --ignored --nocapture
```

The country is made with `ohl synth country --lidar-density 0 --out DIR`.
`OHL_BENCH_ROUTES=all` runs the whole line; `OHL_BENCH_ONLY` runs the checks
whose name holds the text (`galloping`, `ice`, `wire`, `strings`,
`internal`, `conductor distances`, `stringing`, `report`, `volumes`), or is
`run-on` for the time a run takes to prepare.

## The server's photos in the views (2026-12-27)

The terrain background of a server joined ([guide](../user-guide/server-background.md#in-ohl-design)), under the plan view and over the ground of
the 3D view, on the synthetic country of 12 000 structures (50 936 sections, 414 km across). The server is played: invented photos of 0.25 m and
heights of 2 m for every place, sent as fast as they are asked for. Each way is moved along in 180 frames, one every 16.7 ms, three times in turns:
without the photos, with nothing kept on the computer (cold), with everything kept from before (warm).

```bash
OHL_BENCH_FILE=/path/to/copy.ohl cargo test --profile bench-fast -p ohl-app --bin ohl-design country_photos_benchmark -- --ignored --nocapture
```

Apple M1 Max, window of 1500 × 950 points at 2 pixels a point, other programs running (load falling from 10 to 4). Time of a frame, ms
(the application, its shapes, the graphics card), median / 95th percentile / longest of 540 frames:

| | off | cold | warm |
|---|---|---|---|
| 3D, flying at 0.6 km | 2.5 / 2.8 / 25.5 | 3.8 / 4.4 / 64.2 | 3.8 / 4.5 / 29.7 |
| 3D, flying at 3 km | 2.6 / 2.9 / 27.2 | 3.5 / 4.2 / 26.7 | 3.4 / 4.2 / 27.0 |
| 3D, flying at 30 km | 2.4 / 2.8 / 24.7 | 3.3 / 4.1 / 26.3 | 3.4 / 4.2 / 25.5 |
| 3D, turning at 1.5 km | 2.4 / 2.7 / 24.5 | 3.2 / 3.9 / 26.5 | 3.2 / 4.0 / 28.4 |
| 3D, from 200 km to 150 m | 2.4 / 2.8 / 25.9 | 3.6 / 4.2 / 25.9 | 3.6 / 4.2 / 26.7 |
| plan, 400 m wide | 1.8 / 2.1 / 24.0 | 1.8 / 2.3 / 23.5 | 1.8 / 2.3 / 23.8 |
| plan, 3 km wide | 2.0 / 2.5 / 24.3 | 2.1 / 2.7 / 25.5 | 2.1 / 2.7 / 30.8 |
| plan, 30 km wide | 2.3 / 2.7 / 25.1 | 2.3 / 2.8 / 25.2 | 2.3 / 2.8 / 25.9 |

- **The plan view:** no clear change. **The 3D view:** about 1 ms a frame more, half of it the graphics card's (0.4 to 0.9 ms), half choosing and
  fetching squares; 41 to 95 squares drawn, at most 166 MB of the graphics card's memory (of a budget of 160 MiB, 168 MB). Cold and warm are alike: no frame waits.
- **The longest frames** (1 to 4 of 540, 23 to 30 ms) are there without the photos too: 22 ms of each are spent outside the views, before they are drawn: every 5 s the program looks for
  library files saved into the working copies that earlier runs left. That is one listing of their folder, and on the measuring computer the tests had
  left 33 500 copies in the temporary folder they use (the listing alone: 22.5 ms). The program itself has a folder of its own, where copies left go after a day.
  Since 2026-12-28 each test's copies lie in the test's own folder, so this listing is short in the tests too.
  The one of 64 ms spent 59 ms in the Model panel, not in the photos' part (1.0 ms): [looked into below](#single-long-frames-with-the-model-panel-open-and-closed-2026-12-28).
- **Until the picture is sharp** after a jump: up to 1.8 s in the 3D view, 0.1 s in the plan view; 0.2 s at the end of a flight.
- **Not measured:** a small integrated graphics chip, and a server far away. With an earlier build and the machine under a load of 24, the flight at 0.6 km had a
  median of 5.7 ms without and 9.0 ms with the photos.

### Single long frames, with the Model panel open and closed (2026-12-28)

The same benchmark (`OHL_BENCH_ONLY`, `OHL_BENCH_ROUNDS=4`, and `OHL_BENCH_CLOSED=1` for the panel closed), the panel's parts timed one by one.
Median / 99th percentile / longest of 720 frames, ms:

| | off | cold | warm |
|---|---|---|---|
| 3D, flying at 0.6 km, panel open | 1.7 / 2.0 / 3.5 | 2.9 / 4.3 / 27.9 | 2.9 / 4.2 / 24.9 |
| 3D, flying at 0.6 km, panel closed | 1.6 / 2.0 / 2.1 | 2.7 / 4.1 / 5.0 | 2.7 / 4.2 / 26.3 |
| plan, 400 m wide, panel open | 1.6 / 6.5 / 24.0 | 1.6 / 2.4 / 2.6 | 1.6 / 2.2 / 22.5 |
| plan, 400 m wide, panel closed | 1.3 / 1.8 / 21.3 | 1.4 / 2.4 / 6.1 | 1.4 / 2.1 / 21.7 |

- **Not the panel's own work.** One frame in some hundreds to some thousands takes 15 to 28 ms. With the panel open the time often falls into its list of layers, which only
  draws headers and ticks; with the panel closed the same frame is there, its time in another part. The panel's parts that read the model (the part worked on, the failures,
  the warnings, the strings) were never slow.
- **One request for memory.** In two such frames, all but about 3 ms was one ordinary request for 35 kB, at work on a core the whole time and without a page read. The stacks
  sampled over a whole run show that request, in the interface library, in a call by which macOS settles its account of the memory the program has freed
  (`mach_vm_reclaim_update_kernel_accounting`). It meets whichever request comes at that moment. That this explains the other single frames too is likely, not shown.
- **Longer ones, up to 112 ms,** were seen only in runs while other programs loaded the machine; their time was spread over all parts and the graphics card.
- **Nothing was changed for it.** It would take another memory allocator for the whole program, or fewer large lists made anew in each frame. Neither was tried.

## Fifty working sets on one country: telling them what is out of date (2026-12-28)

After each change the network's server tells the copies joined with a working set which of their routes have results out of date
([guide](../user-guide/shared-towers.md#what-is-allowed-results-out-of-date)), and gives each copy the rows that changed. Both are done by the one thread that answers everybody,
so their time is a wait for all. Measured on the synthetic country of 12 000 structures as one model, 50 designers joined, each with a working set of
its own; 20 changes noted on every route out of date. The country has 147 routes: of 1 000 routes out of date the others are invented names.
One structure is moved 15 times by the first designer: one on their route only (the edit marks no route), then one that another
route shares (the edit marks that route).

```bash
cargo test --profile bench-fast -p ohl-server --features network --lib what_telling -- --ignored --nocapture
```

Apple M1 Max, PostgreSQL on the same computer, other builds running (load 10 to 24). Median / largest, ms:

| A working set of | Routes out of date | Telling: the first to join | Telling: each other join | Telling: an edit that marks none | Telling: an edit that marks one | The whole edit, marking none | The whole edit, marking one |
|---|---|---|---|---|---|---|---|
| 1 route | 1 | 0.4 | 0.004 / 0.1 | 0.009 / 0.011 | 0.3 / 0.9 | 104 / 149 | 119 / 231 |
| 1 route | 100 | 0.7 | 0.02 / 0.03 | 0.010 / 0.013 | 0.7 / 0.9 | 89 / 101 | 111 / 132 |
| 1 route | 1 000 | 115 (3.8 in the run before) | 0.04 / 0.06 | 0.011 / 0.014 | 33 / 114 (4.2 / 7.1 in the run before) | 98 / 563 | 630 / 1 154 (128 / 141 in the run before) |
| 20 routes | 1 | 0.4 | 0.007 / 0.04 | 0.043 / 0.045 | 4.8 / 5.2 | 1 420 / 1 434 | 2 625 / 2 638 |
| 20 routes | 100 | 0.8 | 0.06 / 0.08 | 0.042 / 0.047 | 6.0 / 50 | 1 420 / 1 438 | 2 629 / 5 745 |
| 20 routes | 1 000 | 49 | 0.11 / 0.13 | 0.040 / 0.044 | 9.9 / 80 | 1 416 / 1 435 | 3 129 / 5 309 |

- **Telling costs next to nothing at an ordinary edit** (under 0.05 ms): the notes are read again only after a change that may have altered them.
  An edit that marks a route reads them all again: up to 10 ms at the median in most rows, more with 1 000 routes out of date and a busy computer.
- **The edit itself is slow, for another reason:** each working set that a change touches is worked out again whole. That is 72 to 82 ms for one set of one
  route, and 200 to 270 ms for each set of 20 routes. With 20 routes each, the moved structure touches 7 of the 50 sets (13 for the shared one), and
  everybody waits 1.4 s (2.6 s). Sets a change does not touch add nothing that can be measured: with one designer joined, a set of one route takes the same time.
  Which step takes the time is in the [section after this one](#a-working-set-fed-only-as-far-as-a-change-reaches-2026-12-28).
- **Read with care:** the two runs differ widely where other programs were busy (the row with 1 000 routes shows both). The first run's
  edits at the first row took ten times as long and are not shown.

### Pinned routes whose library entries are missing (2026-12-31)

Who works on a route is told, with the routes out of date, which pinned ones lack their release's entries. The server worked that out again after every edit
that marked a route: the files of each pinned release read and parsed. It now keeps the answer until a pin, a library file, a route's entry or which of the
pinned routes there are has changed. A synthetic country of 12 000 structures, all of its 147 routes pinned to a release of 3 000 wires, one user on a route,
15 moves of a tower on two routes (median, largest; Apple M1 Max, one other build lane open, load 6 to 9):

| | Before | Now |
|---|---|---|
| Telling who works on it | 102.6 ms (106.0) | 0.3 ms (0.8) |
| The whole edit on the server's thread | 127 ms (141) | 20 ms (58) |

```bash
cargo test --profile bench-fast -p ohl-server --lib --features ohl-server/network -- --ignored --nocapture measure_an_edit_with_a_large
```

## A working set fed only as far as a change reaches (2026-12-28)

First the steps of the working out were timed, before anything was changed: the same country and designers as above, a structure of one route moved (the
ordinary edit). Mean time of an edit, ms:

| Step | 50 sets of 1 route (1 touched) | 50 sets of 20 routes (7 touched) | The same, a shared tower moved (13 touched) |
|---|---|---|---|
| Who uses each structure from outside the set | 14 | 620 | 1 377 |
| The objects of the routes picked | 11 | 461 | 1 047 |
| The context closed (what they refer to) | 3.7 | 196 | 467 |
| The summary (numbers, stations, outline) | ≈ 3 with all below | 54 | 132 |
| The old set compared with the new | | 31 | 68 |
| The index by place made again, once per edit | 43 | 44 | 50 |
| The rights filter | | 3.3 | not noted |
| Which sets are touched | | 0.07 | not noted |
| All of the rows | ≈ 75 | 1 472 | 3 641 |

Almost all of it finds again what was known before the edit: a move changes no reference and no route of an object. The rights filter costs next to nothing.

**What was changed** (built, in active development, not approved yet):

- **A set is kept** where the change cannot alter which objects it holds: something moved, but nothing was added, deleted or connected otherwise, no
  structure came to another route, and no distance of its perimeter can have been crossed. Only the rows that changed are sent, with the users of the structures concerned.
- **Else it is put together by route.** What a route brings is worked out once for all the sets and kept until a change may reach it. What the sections
  within the perimeter read is worked out once for the sets that share them.
- **A section added or deleted no longer has the whole line read again** (about 2 s) where the circuits stay the same.
- **A library file** no longer has every set compared object by object.
- **The import has the database count its table of references** as it does the others: before, each edit searched the whole table until the database counted it by itself (about 60 ms an edit).
- **In doubt a set is worked out whole**, and the server counts how often and why (`rows_whole`, `rows_why`, `rows_routes` of its statistics; `rows_taken` and `rows_given`, since 2026-12-29: the objects a change hid from a member and took out of their set, or showed them). In the runs
  below that was only after objects were added, deleted or connected otherwise.

**The same result:** debug builds and tests work out every set whole after every change, looking at every object, and compare what it holds, the
users told and the rows sent; also after 485 random commands with perimeters of 0, 100 and 400 m. Eight of the rules for what may be kept were broken on purpose, one at a time; a test failed each time.

**The order of what each member gets is as before.** The sets are worked out side by side while the thread that answers everybody waits for them; it
then queues the rows for each member itself, before the change's own message. No edit can overtake the one it builds on.

```bash
cargo test --profile bench-fast -p ohl-server --features network --lib what_feeding -- --ignored --nocapture
```

The same country, 50 members with a working set each, 11 edits of each kind. "The whole edit" is how long everybody else waits. Median / largest, ms.

Sets of 20 routes, **half of the members see the whole line** (their sets have the network's perimeter of 100 m around them):

| Edit | Before | After | On another member's screen after |
|---|---|---|---|
| A structure moved 10 mm | 25 786 / 53 569 | 18 / 39 | 27 / 48 |
| A structure moved 5 m | 30 814 / 31 908 | 18 / 19 | 27 / 28 |
| A shared tower moved 10 mm | 30 528 / 32 505 | 30 / 31 | 43 / 46 |
| A wind factor | 19 831 / 22 746 | 6 / 6 | 7 / 8 |
| A structure added | 19 754 / 22 251 | 198 / 325 | 268 / 394 |
| A section over two routes added | 53 607 / 58 556 | 436 / 770 | 504 / 835 |
| That undone | 50 431 / 51 398 | 248 / 255 | 315 / 325 |
| A library file | 41 630 / 41 824 | 33 / 34 | 34 / 38 |

Sets of 20 routes, **each member sees only their own routes** (no perimeter: it would show others'). This is the case of the table of steps above:

| Edit | Before | After | On another member's screen after |
|---|---|---|---|
| A structure moved 10 mm | 1 395 / 1 413 | 48 / 109 | 66 / 137 |
| A structure moved 5 m | 1 390 / 1 410 | 36 / 53 | 49 / 67 |
| A shared tower moved 10 mm | 2 559 / 3 355 | 121 / 519 | 131 / 528 |
| A wind factor | 1 402 / 3 440 | 14 / 38 | 17 / 42 |
| A structure added | 2 029 / 2 725 | 212 / 296 | 302 / 418 |
| A section over two routes added | 18 076 / 20 582 | 203 / 281 | 288 / 384 |
| That undone | 18 175 / 27 637 | 221 / 353 | 309 / 551 |
| A library file | 16 133 / 16 430 | 91 / 139 | 71 / 143 |

Sets of one route, half of the members see the whole line: a structure moved 10 mm 715 / 772 before, 16 / 35 after; a structure added 327 / 407 and
86 / 91; a section over two routes 6 088 / 6 160 and 113 / 118; a library file 3 305 / 3 516 and 25 / 28.

- **Read with care:** Apple M1 Max, PostgreSQL on the same computer, other builds beside. The second table was measured under the highest load (10 to 25; the first one's runs 4 to 20), so its
  "after" is slower than it would be alone: the rows took 4 ms of the 48 ms.
- **The longest edit left**, 0.4 s (once 0.8 s), is a section added across two routes: 18 of the 50 sets are put together again, and the first one
  after a start works out 66 routes.
- **With the rows following what each member may see** (2026-12-29: what a change hides goes, what it shows comes), measured again with
  nothing beside: no slower. The whole edit, median / largest, in the order of the tables' rows: 17 / 36, 17 / 20, 33 / 36, 5 / 5, 122 / 227, 327 / 546, 158 / 161 and
  32 / 36 ms (half see the whole line); 18 / 39, 17 / 19, 34 / 35, 5 / 5, 52 / 55, 70 / 77, 52 / 53 and 27 / 31 ms (their own routes only). What the
  objects of a change refer to is read once for all members, not once for each.
- **Merging a branch** held everybody for 10 to 12 s on this country, one structure moved on it; since 2026-12-30 for 0.3 to 0.4 s. The next section has its steps.

### Where the time of a merge goes (2026-12-29, 2026-12-30)

The same country (12 000 pylons, 109 395 objects) and 50 members; a branch with one structure moved, merged into the main branch: 18 merges where the main
branch had not moved on, 15 where it had (three-way). Built, in active development (not approved yet). Median, ms; before: nothing beside; after: other builds
beside (load 5 to 13):

| Step | Before | After | Main branch moved on: before | After |
|---|---|---|---|---|
| Rights, nothing uncommitted | 9 | 10 | 9 | 10 |
| The plan: histories read, states compared and merged | 38 | 41 | 41 | 45 |
| The change applied and logged | 241 | 264 | 239 | 266 |
| The revision, the histories of the routes | 6 | 6 | 33 | 37 |
| Which way it is followed | | 2 | | 2 |
| The index of library entries in use: database | 1 412 | 0.2 with the next | 1 419 | 0.2 with the next |
| The same in memory | 315 | | 316 | |
| The objects' routes and references worked out | 292 | 0.2 | 293 | 0.2 |
| The same written to the database | 8 044 | 2 | 8 133 | 2 |
| The objects placed in their map tiles again | 132 | 0.3 | 134 | 0.3 |
| The objects' places for the rights | 320 | 0.2 | 319 | 0.2 |
| The log of changes, the commit, the rest | 39 | 1 | 39 | 1 |
| The working sets fed | 32 | 7 | 32 | 7 |
| All of it (median of the merges) | 10 957 (10 494–11 909) | 337 (323–388) | 11 099 (10 289–11 691) | 371 (352–415) |

**What was changed.** About 10.5 s of the 11 s wrote or worked out again what one moved structure did not change. Now a merge, an approved review's merge and a
revert are followed **as an edit is, by the objects changed**:

- **The objects come from the change as it was logged**: one entry that names each object put or deleted, not from what the merge was planned to change.
- **The index by place follows** also what comes, goes or is connected otherwise: sections, routes and alignments added or
  deleted, an alignment bent, put on another route or led through other points. The structures beside what differs are placed again, and the points of such an
  alignment. Before, a merge that added a section and moved a tower tied to an alignment made the whole line again.
- **In doubt all of the line is made again**, as before: where the change could not be carried out in place (the line's settings), where it was not one entry
  of the log, for a branch brought in, rolled back, renamed or deleted, and where much changed (below). The server counts how often
  and why (`at_large` of its statistics). There too only the rows that differ are written now: 2.6 to 3 s instead of 11 s.
- **Checked against the whole**: debug builds and tests make all indexes again after every change of the main branch and compare them, in memory and in the
  database.
- **One transaction** as before: a merge stopped between its parts leaves nothing.

**Added and bent.** The same country, nobody joined but who merges; the time everybody is held, median (range), ms, 7 merges each way; each kind goes the first
way by itself. Measured on 2026-12-30, other builds beside at times (load 7 to 12):

| On the branch | By the objects changed | All made again |
|---|---|---|
| One section added | 351 (329–372) | 2 705 (2 676–2 747) |
| Ten sections added | 349 (342–356) | 2 746 (2 719–2 793) |
| An alignment bent | 345 (340–360) | 2 715 (2 641–2 826) |
| An alignment added along a route | 593 (569–610) | 3 035 (2 994–3 170) |
| One structure moved, in the same run | 368 (363–378) | 2 751 (2 716–2 892) |

**The border.** Structures side by side moved on a branch, both ways, nobody joined but who merges; the time everybody is held, median (range), ms, 7 merges of
one structure, 3 of each other number:

| Structures moved | Objects changed, with their sections | By the objects changed | All made again |
|---|---|---|---|
| 1 | about 5 | 320 (312–344) | 2 612 (2 542–2 669) |
| 100 | about 600 | 512 (462–571) | 2 731 (2 693–2 819) |
| 1 000 | about 5 600 | 2 281 (2 133–2 948) | 4 286 (4 024–4 338) |
| 2 000 | about 9 700 | 4 223 (4 206–4 492) | 5 501 (5 321–6 232) |
| 3 000 | about 14 900 | 6 048 (5 903–6 960) | 6 694 (6 522–6 861) |
| 4 000 | about 20 300 | 8 085 (7 462–9 145) | 8 276 (8 199–8 687) |

At about 20 000 of the 109 395 objects both take as long. So all is made again where **more than one object in six** changed (and more than 500). Of a large merge
most of the time is the change itself applied and logged (4 000 structures: 4.7 s of the 8 s), which is the same both ways.

- **When a server starts**, it compares the routes and references kept in the database with those of each line, and writes what differs. Timed on its own,
  nothing to write: 1.05 s (1.04–1.06, 7 times) for this country, 0.31 s of it to work out the line's side, the rest to read the rows and compare them. The
  whole start takes 4.6 s with it.
- **Read with care:** Apple M1 Max, PostgreSQL on the same computer.

```bash
cargo test --profile bench-fast -p ohl-server --features network --lib -- --ignored --nocapture what_a_merge_costs
# without the many structures moved (6 minutes):
OHL_MERGES=added cargo test --profile bench-fast -p ohl-server --features network --lib -- --ignored --nocapture what_a_merge_costs
```

## Jumpers of routes with parameters of their own (2026-12-29)

The clearance checks hang each jumper under the parameters of its route ([theory](../theory/route-parameters.md)). Before, every jumper
of the line was solved once per parameter set and only the set's own kept; now only these are solved. Measured on an invented line of 20 routes, each of 24
spans with 3 phases and a jumper per phase at every tension tower (360 sections, 300 jumpers), its routes under 1, 5 and 20 sets; 23 wind positions, 10 threads:

```bash
cargo test --profile bench-fast -p ohl-clearance --test route_jumper_speed -- --ignored --nocapture
```

Apple M1 Max, other builds running (load 14 to 24 before; 20 to 60 after, two runs):

| Sets | | The jumpers of one case | The wind positions of a clearance rule (without jumpers) | `solve_positions` (without jumpers) | The check to the ground after them |
|---|---|---|---|---|---|
| 1 | before | 100 ms | 4.4 s (0.06 s) | 4.6 s (0.4 s) | 7.8 s |
| 1 | after (same code) | 270, 190 ms | 8.9, 10.2 s | 11.0, 8.2 s | 13.0, 18.8 s |
| 5 | before | 491 ms | 19.7 s (0.06 s) | 20.0 s (0.4 s) | 7.7 s |
| 5 | after | 216, 184 ms | 9.5, 7.4 s | 7.3, 6.6 s | 11.9, 14.9 s |
| 20 | before | 2 000 ms | 79.2 s (0.07 s) | 79.2 s (0.4 s) | 7.7 s |
| 20 | after | 327, 363 ms | 7.4, 4.5 s | 7.2, 4.7 s | 12.2, 7.1 s |

- **The time no longer grows with the sets**: about that of one set, whatever their number. Before, 5 sets took 72 % of positions and ground check, 20 sets 91 %.
- **Read with care:** the runs after were on a busier computer. The row with one set is the same code before and after, and took twice as long.
- **Making the sets ready** (once per run) takes 4 ms with 5 sets and 10 ms with 20.

### Structure loads with jumpers of their own (2026-12-29)

A jumper that ends where no section does, or in a fixed post's clamp, loads the structure itself. Before, one such jumper made the structure loads solve every
jumper of the line, once per parameter set; now only such jumpers are solved. The line above with one more jumper per route, to a point fixed to its tower
(320 jumpers, 20 of them such), one load case; the best of three, two runs each, other builds running (load 11 to 28):

```bash
cargo test --profile bench-fast -p ohl-clearance --test route_jumper_speed structure_loads -- --ignored --nocapture
```

| Sets | Before | Now | With the jumpers' own pull (`PULL=1`, one run): before | now |
|---|---|---|---|---|
| 1 | 0.35, 0.40 s | 0.26, 0.47 s | 1.1 s | 1.7 s |
| 5 | 0.78, 1.16 s | 0.33, 0.52 s | 1.7 s | 1.8 s |
| 20 | 3.0, 3.5 s | 1.2, 1.4 s | 5.3 s | 4.3 s |

The results are the same to the last bit in every row. With the jumpers' own pull the sections are solved with their jumpers, which takes most of the time
and is not changed; the differences at 1 and 5 sets there are within what the other builds make.

### Structure loads with jumpers on support clamps (2026-12-29)

A jumper passing through a string of the structure loads that string's top. These jumpers were solved one after the other; now side by side on the cores. The
line above (360 sections, 300 jumpers), some or all of its jumpers with their middle on a string of its own, one load case; the best of three, the same
to 0.02 s in a second run:

```bash
ENDING=0 SUPPORTED=1 cargo test --profile bench-fast -p ohl-clearance --test route_jumper_speed structure_loads -- --ignored --nocapture
```

| Sets | 20 of the jumpers so: before | now | All of them so: before | now |
|---|---|---|---|---|
| 1 | 0.39 s | 0.31 s | 2.24 s | 1.13 s |
| 5 | 0.91 s | 0.82 s | 3.47 s | 2.15 s |
| 20 | 2.79 s | 2.74 s | 7.18 s | 5.86 s |

The results are the same to the last bit in every row. Without such jumpers nothing changes (0.25, 0.29 and 1.03 s). What still grows with the sets is not
these solves.

### The rows of the Jumpers table (2026-12-29)

The table shows a jumper's stiffness factor and angles as its route has them. Measured on an invented line of 20 routes, 19 of them with parameters of their
own, a jumper at each tower (`cargo test --profile bench-fast -p ohl-app --bin ohl-design jumpers_table_rows -- --ignored --nocapture`; Apple M1 Max, other
builds running, load 10 to 40):

| Jumpers | The rows, each time they are made | Of them the routes' values | Of them the wire types | The routes' sets, once per change of the line |
|---|---|---|---|---|
| 5 000 | 38 ms | 0.8 ms | 22 ms | 27 ms |
| 15 000 | 225 ms | 3.1 ms | 166 ms | 100 ms |
| 45 000 | 2 876 ms | 10 ms | 2 616 ms | 323 ms |

The routes' values grow with the number of jumpers. The wire types grew with its square: each row looked its jumper up from the first on
(`Line::jumper_wire`), and where routes have a wire library of their own it worked out the wires of the whole line. Now they are worked out once for the
table (the same rows). Half of the 20 routes with a wire library of their own (`LIBRARIES=1500,5000,15000`):

| Jumpers | Wire libraries per route | The rows before | The rows now |
|---|---|---|---|
| 1 500 | yes | 5.6 s | 0.02 s |
| 5 000 | yes | 65 s | 0.10 s |
| 15 000 | yes | 653 s | 0.31 s |
| 15 000 | no | 0.21 s | 0.08 s |
| 45 000 | no | 2.9 s (the run above) | 0.24 s |

### The wire tensions under every parameter set (2026-12-30)

A section on routes of different parameters is solved under each of its routes' sets and the worst tension is kept. *Wire tensions* on the synthetic example
(3 sections) and on the synthetic country (`ohl synth country --lidar-density 0`: 12 000 pylons, 147 routes, 50 936 sections), 5 weather cases, one run each,
other builds running (load 8 to 28; Apple M1 Max, 2026-12-30). *Sets* gives the routes that many different sets of parameters in turn:

```bash
OHL_BENCH_FILE=country.ohl OHL_BENCH_SETS=20 OHL_BENCH_ROUTES=all OHL_BENCH_ONLY="wire tensions" \
  cargo test --profile bench-fast -p ohl-app country_checks_benchmark -- --ignored --nocapture
```

| Line | Routes worked on | Sets | Sections under more than one | Before: one set per section | Now: every set |
|---|---|---|---|---|---|
| example | all | 1 | 0 | 0.02 s | 0.02 s |
| example | all | 2 | 2 | 0.04 s | 0.04 s |
| example | all | 20 | 2 | 0.03 s | 0.04 s |
| country | one (514 sections) | 1 | 0 | 0.76 s | 0.78 s |
| country | one (514 sections) | 2 | 8 909 | 1.20 s | 1.34 s |
| country | one (514 sections) | 20 | 12 949 | 1.16 s | 1.73 s |
| country | all | 1 | 0 | 47 s | 47 s |
| country | all | 2 | 8 909 | 102 s | 125 s |
| country | all | 20 | 12 949 | 92 s | 126 s |

With one set for the whole line nothing is solved again. With several, only the sections on routes of different sets are. The window was held for 25 ms at
the most, before and now: the solves run beside it.

### The string check under every parameter set (2026-12-31)

The strings of a section on routes of different parameters are checked under each of its routes' sets and the worst is kept. *String checks* on the same
synthetic country, one route worked on (514 of 50 936 sections, 2 388 rows), 5 weather cases, one run each, other builds running (load 6 to 14; Apple M1 Max,
2026-12-31); the command is the one above with `OHL_BENCH_ONLY="strings"` and `OHL_BENCH_ROUTES=one`:

| Sets | Sections of the country under more than one | Before: one set per section | Now: every set |
|---|---|---|---|
| 1 | 0 | 0.60 s | 0.69 s |
| 2 | 8 909 | 1.02 s | 1.14 s |
| 20 | 12 949 | 1.12 s | 1.57 s |

With one set nothing is computed again: 0.09 s apart is within what two runs beside other builds differ by. The window was held for 0.3 s with one set
and 0.6 s with several, before and now.

**The start beside the window (2026-12-31).** What the run covers (the scope's sections and those that load the same posts) is now worked out with the
run, not in the frame of **Run**. The same command, one run each, other builds running (load 10 to 37):

| Sets | Window held before | Now | Whole run before | Now |
|---|---|---|---|---|
| 1 | 319 ms | 17 ms | 0.67 s | 0.62 s |
| 2 | 650 ms | 24 ms | 1.28 s | 1.16 s |
| 20 | 657 ms | 16 ms | 1.70 s | 1.59 s |

The rows are as many as before (2 388); the whole runs differ by no more than two runs beside other builds do.

**Every other check too (2026-12-31).** The same for all the checks whose start still worked that out in the window's thread. How long **Run** holds the window: the same
country, one route of 147 worked on, other builds running (load 6 to 72). *First*: with nothing kept of the line, as after an edit; *again*: a second start on the same line.

| Check | 1 set: before, first / again | now | 2 sets: before, first / again | now |
|---|---|---|---|---|
| Galloping | 308 / 36 ms | 29 / 0 ms | 621 / 34 ms | 25 / 1 ms |
| Ice shedding | 395 / 35 ms | 1 / 0 ms | 767 / 35 ms | 0 / 0 ms |
| Ice shedding over time | 311 / 69 ms | 31 / 0 ms | 630 / 70 ms | 17 / 1 ms |
| Internal clearances | 282 / 34 ms | 0 / 0 ms | 612 / 35 ms | 1 / 0 ms |
| Conductor distances ¹ | 340 / 99 ms | 18 / 0 ms | 666 / 99 ms | 17 / 0 ms |
| Conductor distances, wires nearby ¹ | 596 / 189 ms | 0 / 0 ms | 913 / 191 ms | 0 / 0 ms |
| Distances under unequal wind ¹ ² | 508 / 1195 ms | 22 / 0 ms | 931 / 1131 ms | 14 / 0 ms |
| Safety volumes ² | 7212 / 1290 ms | 0 / 0 ms | 13357 / 816 ms | 0 / 1 ms |
| Stringing charts ² | 6447 / 803 ms | 58 / 5 ms | 13391 / 353 ms | 42 / 5 ms |
| Wire fit ² | 5891 / 351 ms | 0 / 0 ms | 2134 / 36 ms | 0 / 1 ms |
| Vegetation ² | 2416 / 35 ms | 0 / 1 ms | 685 / 36 ms | 0 / 1 ms |
| Thermal rating, limits | 281 / 35 ms | 0 / 0 ms | 611 / 36 ms | 0 / 0 ms |
| Thermal rating, at the current | 375 / 123 ms | 0 / 0 ms | 715 / 123 ms | 0 / 0 ms |
| Report: danger trees | 37 / 35 ms | 0 / 0 ms | 37 / 35 ms | 0 / 0 ms |
| Report: alignments | 226 / 217 ms | 5 / 0 ms | 221 / 219 ms | 4 / 0 ms |
| Reports: line summary, criteria, heights, spans, departure angles, material, wire data | 292–325 / 38–42 ms | 8–11 / 5–8 ms | 621–643 / 38–40 ms | 8–15 / 5–13 ms |

¹ Before: with the plugin loaded, some 65 ms, which the window does as it opens and *now* leaves out.
² Before: measured while the run stopped before it, of the unequal wind or the safety volumes, still held the processor; not measured alone, where it can be less.

The wire tensions and the strings were done before (0 ms). Not measured: the reports made of a last run (clearances, wires, galloping, thermal limits, structure loads, usage),
which prepare no line. What is left of a first start is the choice of the sections, which the views have kept already where a line is shown.

```bash
OHL_BENCH_RUNS=start OHL_BENCH_CLOUD=sample-1 OHL_BENCH_FILE=country.ohl OHL_BENCH_SETS=2 OHL_BENCH_ROUTES=one \
  cargo test --profile bench-fast -p ohl-app country_checks_benchmark -- --ignored --nocapture
```

## Which library releases the routes held, kept with each revision (2026-12-31)

A commit on the synthetic country as one project (12 000 structures, 147 routes), one structure moved each time, with 0 to 2000 library entries
that routes hold in releases of their own (invented wires of 1.5 KB each); optimised, 20 commits each:

| Entries held by routes | The commit's part for them | The list, as stored | The entries' texts, before compression |
|---|---|---|---|
| 0 | 0.01 ms | none (a value of 1 character) | none |
| 20 | 0.24 ms | 1 KB | 30 KB |
| 200 | 2.2 ms | 8 KB | 303 KB |
| 2000 | 23 ms | 83 KB | 3 MB |

- **Size:** a list and each entry's text are stored once. The next revision with the same releases adds its own value alone (some 140 bytes); one with an entry changed, its text and the
  list anew.
- **Time:** the whole commit took 0.4 to 1.1 s in the same run, so the part is below 6 % even with 2000 entries. Another build ran beside it: the parts are, if anything, smaller.

```bash
ohl synth country --out country --lidar-density 0
OHL_ROUTES_BENCH_FILE=country/country.ohl \
  cargo test --profile bench-fast -p ohl-session --lib -- --ignored --nocapture bench_what_keeping_them_costs
```

## Checks of a route in one model of many (2027-01-01)

The synthetic country as one model (12 000 structures, 147 routes, 50 936 sections), on the server's worker, optimised; each check three
times, from the question to the answer. Before: the worker checked on a copy of the whole line. Other builds ran beside (load 7 to 24), so
differences below some 10 % say nothing.

| Check | Before | Now |
|---|---|---|
| Clearances, a route of 155 structures, 16 359 results | 3.6 s | 3.3–3.7 s |
| Magnetic field, the same, 3 234 results | 2.7–3.2 s | 2.2–2.3 s |
| Clearances, a route of 71 structures, 9 332 results | 2.9 s | 2.8–2.9 s |
| Magnetic field, the same, 1 554 results | 1.4–1.5 s | 1.3 s |
| Loads on one tower of four routes, 261 results | 0.8 s | 0.7 s |
| Loads on four of them, 1 044 results | 2.3 s | 1.5–1.8 s |
| **The server held up by it** (all clients wait) | 44–66 ms | 39–69 ms |

- **The part is taken from the line on the server** where it holds no more than one in fifty of the line's sections, else on the worker from a copy of
  the line: near the crossing of four routes (1 558 sections) taking it on the server held it up for 90 ms.
- **The first check after the start** takes 0.1 s more there: the line's index is made.

Measured by a test made for it and not kept.

## Offline working sets of routes far apart (2026-12-31)

The same country and the ten largest routes, spread over it, exported as one offline working set (`measured_c4` in
`crates/ohl-server/src/back_tests.rs`; measured again on 2027-01-01, twice each):

| | One area around all | An area for each part of the country |
|---|---|---|
| Read-only objects | 82 325 | 16 062 |
| Editable objects | 13 513 | 13 513 |
| The file | 135 MB | 44 MB |
| Time | 10.9–11.5 s | 3.7–4.0 s |
| One route: read-only objects, file, time | 1 127, 3 MB, 0.2 s | 622, 2 MB, 0.2 s |
