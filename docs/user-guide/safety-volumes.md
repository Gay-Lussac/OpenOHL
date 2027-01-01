# Safety volumes

*Built, in active development (not approved yet).* **Checks › Safety
volumes…** in OHL-Design. This page explains the window for a line
designer: what it computes, how it works, every setting and every field.
The calculation in detail, with its sources and its checks by hand:
[theory › Safety volumes](../theory/safety-volumes.md).

## What it answers

**Where must work near the line stay out of?** A crane, a scaffold, a
tree being felled or a machine must keep a distance from the live wires.
The window builds, around the wires you choose, the space within that
distance of the wires **in every position they can take** in the weather
cases you tick: hanging in still air, blown to the left and to the
right, anywhere on their swing between, sagging more when hot or iced.
That space is a **safety volume**: one closed volume per wire, per
circuit or per electrical system.

Nothing is compared and nothing is "violated": the volumes are the
result. They are drawn in the 3D view and the plan, kept with the line
(Checks › Performed checks) and exported as georeferenced **DXF**,
**IFC** and **KML/KMZ** files for site plans, BIM models and maps.

![The section at mid-span of a swing band from 8 m to 10 m between −40° and +40° and of the volume within 2.15 m of it](../images/theory/safety-section.svg)

*Across the span at mid-span: the wire's swing band and the safety
volume around it (the check by hand of the theory, to scale).*

![The Safety volumes window, Setup tab, on the example line: 1 What it checks, 2 Scope with one weather case of 5 and What is included (scope by circuits, both circuits ticked, one volume per wire), 3 Rules with a distance of 3 m from the conductors' surface, and the footer with Run; 4 Wind, 5 Model and Export lie below, scrolled](../images/clearances/safety-volumes-setup.png)

*The window (Setup tab) on the example line.*

## How it works, step by step

![The safety volumes in six steps: the weather cases, the wire positions, the distance around every position, one volume, the mesh, the results and the files](../images/check-windows/9-safety-volume-step-by-step.svg)

### 1. The weather cases

You tick the weather cases (temperature, ice, wind) that matter for the
work: typically the hottest case (the largest sag), an iced case and a
windy one. Each case is solved by the line's own solver, each section by
its own calculation unless **Wires by** says otherwise.

### 2. The wire positions

A windy case is taken blown to the left and to the right at its full
pressure. As you choose, also:

- the **swing arc**: every position between the two blowouts. The span
  is swung as one about the line through its attachments, as a band from
  the smallest to the largest radius of the solved positions, widened by
  the **band margin** (0.15 m). Each jumper gets a band of its own,
  widened by the **jumper band margin** (0 m unless you enter one).
- the **wind steps**: still air and every pressure from 0 up to the
  case's, in steps (50 Pa), each solved exactly; one solve per step and
  side.

![The swing band: the wire in still air and blown to each side, the band between the smallest and the largest radius, widened by the margin](../images/theory/swing-band.svg)

*The swing band between the blowouts, widened by its margin.*

### 3. The distance around every position

Around every position the volume reaches the **distance** you entered,
plus the **margin**, measured from the conductor's surface (each
subconductor of a bundle, iced in a case with ice). The distance may
depend on the voltage: each wire takes the distance of its own
electrical system's nominal voltage, an earthed wire that at 0 kV. **No
distance is built in**: you type the one of the rules you work to, or
take a rule of a design-code plugin's preset.

### 4. One volume per wire, circuit or system

The tubes around all positions of a wire are joined into one closed
volume. Per circuit, its phases are one volume; per system, all circuits
of one electrical system are one (the wires without a system — earthed
wires — together in one named *(no system)*). Each wire keeps its own
distance in any grouping. The **jumpers** are part of the volumes, so a
volume is continuous at the structures; the structures themselves
(steel, insulators, fittings) are not.

![Two sections ending either side of a structure: without the jumper a gap between their tubes, with it one closed piece](../images/theory/safety-jumper.svg)

*At a dead end: the jumper joins the two sections' volumes into one
piece.*

### 5. The mesh

Each volume becomes a closed mesh of triangles. The mesh **holds the
exact volume whole** — it is never inside it — and lies outside it by
at most the **tolerance** (0.05 m) where the volume is smooth; where two
tubes meet, its triangles bridge the groove between them, a little
farther out. The results give for each volume how far outside it lies at
most, measured.

### 6. The results, the views and the files

The Results tab lists one row per volume; a click turns the 3D view to
it. The volumes are drawn translucent in the 3D view (each in its
circuit's colour) and their outlines in the plan while the window is
open. **Save in Performed checks** keeps the run with the line; **Export
to a folder…** writes the files.

## The window, setting by setting

The Setup tab, top to bottom. The setup is kept in the project per
branch (project setting `app.safety_volumes`) and read again when
the project opens. Each section and field explains itself in its **(?)**
(on hover: a short line, then the longer text); only warnings — *NOT ON
THE SAFE SIDE* in red —, what blocks **Run** or the export,
the solves a windy case needs and the coordinate system stay written
under the fields. Every **user guide ↗** opens this page at its section.

### 1 What it checks

The question in short, with **How it is computed** folded below it (the
method in a paragraph, the drawings of the distance around a conductor
and of the mesh outside the volume).

### 2 Scope

- **Weather cases**: tick any number; at least one (else *Before Run:
  tick a weather case*). The case shown in the views is ticked when the
  window first opens. More cases: more solves, a longer run, larger
  volumes where the cases differ.
- **Route**: with routes ticked in Versions › Working on…, the systems, circuits and
  spans of the routes worked on are listed first, the others under **Other
  routes**, closed; what is ticked there is run too, and how much stands
  beside Run ([Lists you choose from](working-on.md#lists-you-choose-from)).
  A list left untouched covers the routes worked on: the volume of a circuit
  running on to another route is then over the sections worked on only.
  **Whole line** takes every one
  ([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)).

#### What is included

- **Scope by: Systems | Circuits | Spans** (default Circuits): the list
  below shows the line's systems (name and voltage; and a row *(no
  system)*: the earthed wires and any section without a system, at
  0 kV), circuits (name, system and voltage) or spans (section, span
  number from 1, the two structures, the length in plan). A search field,
  **All**, **None** and **Invert** act on the rows shown. All with nothing
  searched: every one, also those added later; none ticked: Run says to
  tick one. A span ticked brings every wire on it, a jumper when the spans
  at both its ends are ticked. Fewer wires: a shorter run.
- **One volume per: wire | circuit | system** (default wire): how the
  wires are grouped into closed volumes (step 4). The drawing beside it
  follows the choice. It changes the number of volumes and rows, not the
  space they cover.

### 3 Rules

#### Distance

- **from the conductors' surface**: the shared distance editor
  ([Distances by voltage](desktop-app.md#distances-by-voltage)) — **One
  distance**, a **Table by voltage** or **Base + per kV**, the distance
  at the line's voltages shown under it. Empty until you enter it (*Before
  Run: the distance: set the distance*). Larger: a larger volume, a
  little longer to mesh.
- **preset** and **rule**: a design-code plugin's preset and one of its
  rules, shown greyed (*preview — Apply to edit*); **Fill the distance**
  copies its radial distance (else its vertical one) into the editor.
- **No safety distance is built in** stays written under the editor.
- **Margin [m]** (m, default 0, from 0 to 50): added to the distance for
  every wire — the survey's accuracy, tools or loads swinging near the
  line. Larger: a larger volume.

Theory: \( d(U) \) and \( m \) in [The envelope](../theory/safety-volumes.md#the-envelope);
the three forms of a distance in
[Clearances › The rule's distance](../theory/clearances.md#the-rules-distance).

The drawing beside it shows the largest distance at the line's voltages
and the margin around a conductor.

### 4 Wind

#### Wire positions

Out of the folded *Model* since 2026-11-12: the wind decides what the
volumes hold. The settings in the window's order (the same as in the
clearance windows, except that the full blowouts are always taken from
both sides; their symbols:
[Clearances › The wind settings in short](../theory/clearances.md#the-wind-settings-in-short)):

| Setting | Unit | Default | Range | What it does, what changes in the volumes | Time | Theory |
|---|---|---|---|---|---|---|
| **swing arc** | tick | **on** (since 2026-11-12, as the clearance windows start) | on / off | also every position between still air and the two blowouts (step 2): a larger volume between the blowouts, never a smaller one. Off, with the wind steps off too, a windy case gives only its two full blowouts: **NOT ON THE SAFE SIDE**, said under the wind and in the results | 3 solves per windy case and the band levels | [The envelope](../theory/safety-volumes.md#the-envelope) |
| **wind stepped** | tick | off | on / off | also still air and every pressure up to the case's, exact at the pressures solved | one solve per step and side — a fine step on a long line takes minutes (the window says how many solves a windy case needs, and suggests the arc when they are many) | [What the wind settings leave out](../theory/safety-volumes.md#what-the-wind-settings-leave-out) |
| **step** (beside *wind stepped*, greyed while it is off) | Pa | 50 | 1–10 000 (at most 200 steps a side) | a smaller step: positions closer together | more solves | [Arc or steps](../theory/clearances.md#arc-or-steps-speed-and-quality) |
| **from** (greyed unless *wind stepped*) | — | both sides | both sides, the left, the right | where the wind of the **steps** comes from, looking ahead along the line (from the left the wires are blown to the right); the full blowouts are always taken from both sides | half the step solves | [What the wind settings leave out](../theory/safety-volumes.md#what-the-wind-settings-leave-out) |
| **band level every** (with the swing arc) | Pa | 200 | 0 (none), 10–10 000; a button **200 Pa** (shown once changed) sets it back | the band also holds the wire solved at pressures between still air and the full one, at most this far apart. 0 or above 200 Pa: **NOT ON THE SAFE SIDE** (said in the results) | one solve per level and side | [What the wind settings leave out](../theory/safety-volumes.md#what-the-wind-settings-leave-out) |
| **band margin** (with the swing arc) | m | 0.15 | 0–5; a button **0.15 m** (shown once changed) sets it back | the band is widened by it. Smaller is less safe: below the default the window says so in warning colour, on your responsibility. A change marks a run with the arc *out of date* | none | [The envelope](../theory/safety-volumes.md#the-envelope) |
| **jumper band margin** (with the swing arc) | m | 0 | 0–5; a button **0 m** (shown once changed) sets it back | the jumpers' bands' own widening. At 0 a jumper's band does not hold the jumper between its blowouts (up to 0.07 m outside on the example line with the default band levels): enter a value for your jumpers, or tick the wind steps. With the arc alone and 0 m: **NOT ON THE SAFE SIDE for the jumpers**, said under the wind and in the results | none | [The envelope](../theory/safety-volumes.md#the-envelope) |

The drawing shows the positions seen along a span.

### 5 Model (folded)

The modelling settings: their defaults are sound, open it to change
them.

- **Wires by**: how every wire is solved for the volumes (e.g. max sag,
  finite elements or ruling span); none chosen: each section's own
  calculation. A larger sag: a volume reaching lower; finite elements are
  slower ([Clearances › The weather cases and the solve](../theory/clearances.md#the-weather-cases-and-the-solve)).

#### Mesh

- **Tolerance [m]** (m, default 0.05, from 0.005 to 1): how far the mesh may
  lie outside the exact volume where it is smooth. Smaller: more
  triangles, a longer run, larger files; never a smaller volume
  ([theory › The mesh](../theory/safety-volumes.md#the-mesh)).

### Export

**DXF + .prj**, **IFC4**, **KML**, **KMZ** (DXF, IFC and KMZ ticked by
default) and **Export to a folder…**: after a run, the formats ticked
are written into the folder chosen ([The files](#the-files)). Before a
run it says *Run first* in warning colour. The line under it names the
line's coordinate system, or says none is set (KML needs one: Properties
of the line, *CRS*). Also in the Results tab.

### The footer

- **Use local conditions**: the line with its structures' local wind for
  clearances and wire ice on their spans; said in the notes.
- Before **Run**, one line says what a run will build (the systems,
  circuits or spans ticked in how many cases, one volume per what) and
  about how long it takes, from the last run on this computer; or
  **Before Run: …** what keeps it from running (no weather case, nothing
  ticked, no distance).
- **Run** and **Stop**: the volumes are built in the background; Stop
  keeps the previous results.

### The results

- One line: how many volumes from how many wire positions, the weather
  cases, the distance and the wind.
- **NOT ON THE SAFE SIDE** notes, written in red above the table
  ([always in sight](desktop-app.md#red-notes-are-always-in-sight)): the structures rigid in the wire solve (always);
  the windy cases at their full blowouts only (without the arc and the
  steps); the jumpers on their bands without a margin (the arc alone,
  jumper band margin 0 m, a line with jumpers).
- **Notes** (folded): the other notes — what was assumed and left out.
- The table, one row per volume (sortable, **CSV** to save it; a row
  clicked selects the volume's first span and turns the 3D view to it):

  | Column | Unit | What it says | How it is found |
  |---|---|---|---|
  | **Volume** | — | its name: circuit and phase, circuit or system | [The envelope](../theory/safety-volumes.md#the-envelope) |
  | **Voltage** | kV | the nominal voltage the distance is read at (0 for earthed wires) | [The envelope](../theory/safety-volumes.md#the-envelope) |
  | **Distance [m]** | m | the distance with the margin, from the conductor's surface | \( d(U) + m \), [The envelope](../theory/safety-volumes.md#the-envelope) |
  | **Triangles** | count | the mesh's triangles | [Fewer triangles, only outward](../theory/safety-volumes.md#fewer-triangles-only-outward) |
  | **Volume [m³]** | m³ | the space the closed mesh holds | [The mesh](../theory/safety-volumes.md#the-mesh) |
  | **Outside by ≤ [m]** | m | the most the mesh lies outside the exact volume, measured | [The mesh](../theory/safety-volumes.md#the-mesh) |
  | **Time [s]** | s | the time the volume took | — |

![The Results tab after a run on the example line: the line "3 volumes from 11 wire positions", the red headings of its notes with their numbers, the other notes folded, Search and Export CSV, the table with the columns Volume, Voltage, Distance, Triangles, Volume, Outside by and Time, then Save in Performed checks and Export](../images/clearances/safety-volumes-results.png)

*The Results tab after a run (an invented distance of 3 m).*
- **Save in the library of performed checks as** (default *safety
  volumes*) and **Save in Performed checks**: the run with its settings
  and meshes, reopened from Checks › Performed checks (a run of more than
  2 million triangles is saved without its meshes: run it again to see
  and export them). A name in use asks to **Replace it**.
- When the line, its weather cases or the band margins change, the
  window says *out of date* with **Run again**, and the volumes are drawn
  dimmed.

## Every field

What the window keeps (in its setup `app.safety_volumes` and in a saved
run's parameters) and what `ohl safety-volume` takes:

| In the window | Saved as | Command line | Unit | Default | Meaning |
|---|---|---|---|---|---|
| Weather cases | `cases` | `--case` (repeatable) | names | the case shown | the cases solved |
| Scope by | `scope` | — | `systems`, `circuits`, `spans` | `circuits` | which list chooses the wires |
| Systems ticked | `systems` | `--system` (repeatable) | ids (`(no system)`) | all | the wires of these systems |
| Circuits ticked | `circuits` | `--circuit` (repeatable) | names | all | the wires of these circuits |
| Spans ticked | `spans` | `--span SECTION:N` (repeatable) | N from 1 | all | the wires on these spans |
| One volume per | `per` | `--per` | `wire`, `circuit`, `system` | `wire` | the grouping |
| Distance | `distance` | `--distance` (required) | m | none (to set) | `5`, `"5 m"`, `{ by_voltage = [[110, 3], [380, 5]] }` or `{ base = …, per_kv = …, above_kv = … }` |
| margin | `margin` | `--margin` | m | 0 | added to the distance |
| swing arc, wind stepped | `wind` | `--wind` | `none`, `steps`, `arc`, `both` | window `arc`; command line `none` | the positions between and below the full blowouts |
| step | `wind_step` | `--wind-step` | Pa | 50 | the pressure step |
| from | `wind_sides` | `--wind-sides` | `both`, `left`, `right` | `both` | the sides of the steps |
| band margin | `band_margin` | `--band-margin` | m | 0.15 | the swing band's widening |
| jumper band margin | `jumper_band_margin` | `--jumper-band-margin` | m | 0 | the jumpers' bands' widening |
| band level every | `band_spacing` (at first `band_levels`, a count) | `--band-spacing` | Pa | 200 (0: none) | the bands' intermediate solved pressures, at most this far apart |
| Wires by | `calculation` | — | e.g. `max-sag-fe` | each section's own | how every wire is solved |
| tolerance | `tolerance` | `--tolerance` | m | 0.05 | the most the mesh lies outside where smooth |
| Use local conditions | `local` (setup only) | — | — | off | the structures' local wind and ice |
| Formats | — | `--format` | `dxf`, `ifc`, `kml`, `kmz` | DXF, IFC, KMZ | the files written |
| Save as | the run's name | — | — | *safety volumes* | its name in Performed checks |
| — | — | `--crs` | `EPSG:<code>` | the line's | the coordinate system when the line has none |
| — | — | `--out`, `--name` | folder, stem | —, `safety-volume` | where the files go |
| — | — | `--time-limit` | s | 3600 | exit clause (an error, never a partial result) |

A saved run also records `loads_per` (ice and wind per stretched or
unstretched metre) and `version`; its results hold, per volume, the
name, circuit, phases, sections, voltage, distance, margin, positions,
triangles, volume, the measured "outside by at most" and the mesh.

## The files

Written in the line's coordinate system (Properties of the line, *CRS*);
each file carries the line, the distance, the wind and the date.

| file | contents |
|------|----------|
| `.dxf` + `.prj` | DXF R12: 3D faces (`3DFACE`), a layer `SAFETY_<volume>` per volume, in the line's coordinates; the `.prj` holds the coordinate system as WKT (EPSG systems) |
| `.ifc` | IFC4: one `IfcSpatialZone` per volume (object type `SafetyVolume`, referenced in the site), a closed triangulated face set, translucent; georeferenced by `IfcMapConversion` to an `IfcProjectedCRS` named by its EPSG code; property set `OHL_SafetyVolume` (line, circuit, phases, sections, voltage, distance, margin, rule, weather cases, wind, date, tolerance, volume) |
| `.kml`, `.kmz` | WGS84: each volume a placemark of triangles at absolute heights, with the same properties; needs the line's real coordinate system (EPSG) |

Heights in KML are the line's (above its height datum), **not corrected
to a geoid**: see the [theory](../theory/safety-volumes.md#the-files).

## What is conservative and what is not

On the safe side (theory, [The envelope](../theory/safety-volumes.md#the-envelope)
and [The mesh](../theory/safety-volumes.md#the-mesh)):

- the distance is measured from the conductor's surface; a bundle is
  taken as a circle about its centre holding all subconductors;
- the swing band holds every radius and every angle between the
  blowouts, widened by the band margin of 0.15 m;
- the mesh is never inside the exact volume (every radius carries 2 mm
  more, so that rounding in the files keeps it so); near the swing arcs
  each cell's triangles are grown by the largest error found in it,
  doubled; coarsening only ever moves the mesh outward;
- a mesh failing its final check (closed, no triangle inside the volume,
  every part held) is not used: the finer mesh is kept;
- a span on routes of different
  [parameters](route-parameters.md#which-parameters-a-section-takes): the volume holds its
  wires under each route's (since 2027-01-01; before, the first route's alone: make
  the volumes of such a line again).

Not on the safe side, or not included:

Each of these is said in the results' notes (*NOT ON THE SAFE SIDE: …*,
written above the table and printed by the command line) whenever it
applies:

- **Without the swing arc and the wind steps** a windy case gives only
  its two full blowouts: the positions at lower pressures between still
  air and the blowouts are not in the volume. The window starts with the
  arc on; the command line's `--wind` still defaults to `none`.
- **Band levels 0, or more than 200 Pa apart** (with the swing arc,
  without the wind steps): the band of still air and the blowouts alone,
  or levels beyond the spacing measured within the band margin; between
  them the wire can lie outside the band by more than its margin; the
  results say *NOT ON THE SAFE SIDE: the swing band without levels …* or
  *… swing band levels up to n Pa apart …*
  ([theory](../theory/safety-volumes.md#what-the-wind-settings-leave-out)). (A span the wind pulls to or above the line between its clamps is
  also checked at its wind steps of 10 Pa, said in the results.)
- **Jumpers with the swing arc, without the wind steps, at a jumper band
  margin of 0 m**: a jumper can lie outside its band between its
  blowouts (up to 0.36 m on the example line and 2.1 m on a real line; with the default band levels 0.07 m on the example line and, solving the jumpers as the wind rises and falls, up to 0.13 m on the real line (0.62 m before 2026-11-17, 1.9 m before 2026-11-16)). Enter a jumper band
  margin or tick the wind steps.
Not said in the results, explained in the theory:

- **The jumpers' loads estimated** (since 2026-12-28; the default): at a
  clamp hanging on strings with a jumper on it, the wires and the jumper can
  hang elsewhere than computed: in a trial up to 9 cm at suspension strings,
  a few centimetres at tension strings of tight spans, up to 79 cm at those of
  a slack span ([how much](../theory/clearances.md#the-jumpers-loads-estimated)).
  NOT ON THE SAFE SIDE: said in the results, the clamps named. Safe: *The
  jumper's own pull* ([Calculation options](calculation-options.md#jumpers-on-the-clamps)).
- The swing arc is a **rigid swing** about the attachments (a
  simplification; the band margin covers it on the example lines).
- **The structures** (steel, insulators, fittings) are not part of the
  volumes. That they are rigid in the wire solve (a structure giving
  under the wires' pull lowers the sags) is said in every result.
- The **distance** is yours: no rule is built in, and nothing checks
  that it is the one your work needs.
- **KML heights** are not corrected to a geoid.

## Without the window

`ohl safety-volume` builds the same volumes from the command line and
writes the files. On the example line, 5 m around the wires in the high
wind case (about 40 s in a debug build):

```bash
ohl safety-volume synthetic-line.ohl.json --weather weather-cases.ohlwc \
    --case "high wind" --distance 5 --out volumes
```

It writes `volumes/safety-volume.dxf` and `.ifc`, one closed mesh per
circuit and phase, and says that it writes no `.prj` and no KMZ: the
example's coordinate system ("local (invented)") is not an EPSG one.
With every option, on a line in a real coordinate system:

```bash
ohl safety-volume line.ohl.json --weather cases.ohlwc --case "high wind" --case "max temperature" \
    --wind both --wind-step 100 --distance '{ by_voltage = [[0, 2], [110, 3], [380, 5]] }' \
    --margin 0.5 --per circuit --crs EPSG:2056 --out volumes --format dxf,ifc,kmz
```

The flags are in [Every field](#every-field). It prints the notes the
window folds. On the example line (two cases, wind stepped and swing arc,
4 m): three volumes of 23 000–48 000 triangles, about a minute and a half
(2026-10-21, a shared computer).
