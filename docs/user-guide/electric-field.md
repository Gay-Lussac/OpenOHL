# Electric field

*Built, in active development (not approved yet).* **Checks › Electrical ›
Electric field…** in OHL-Design. This page explains the window for a line
designer: what it answers, how it works, and its three pages — **3D
volumes**, **2D profiles**, **2D cuts** — each with its methods and every
setting it shows (default, effect, time), then what is and is not on the
safe side. The calculation in detail, with its sources and its validation:
[theory › Electric field](../theory/electric-field.md) and [Conductor
surface gradient](../theory/surface-gradient.md). The command line:
[Analyses › Electrical: electric field](analyses.md#electrical-electric-field).
The window is built as the [Magnetic field](magnetic-field.md) window.

## What it answers

**How strong is the electric field of the line's voltages near the
ground — across a span, in a vertical cut at a house, in the space around
the wires — and where does it pass a level or a limit you give?** The
field is the electric field strength *E* in kV/m, the rms of the vector,
from the wires where they hang in a weather case. On the 2D pages it also
gives the **conductor surface gradient** (kV/cm), the input of the corona
noise methods.

![The Electric field window on the example line: the profiles across each span with their largest field, and the plot of one against a limit](../images/user-guide/electric-field-window.png)

*The window's results: a profile per span and the plot of one.*

**No limit and no voltage table are built in.** Which voltage, which sag,
which places and which limit an ordinance asks for are yours to give; the
window computes the field and, when you give a limit, the margin to it.

## How it works, step by step

### 1. The wires in a weather case

As in the magnetic field: the line solved in the case you choose (**Wires
by** another calculation if you choose, e.g. *Max sag*: the lowest wires,
the highest field at the ground), each electrical system and the earth
wires optionally in a case of their own.

### 2. The voltages and the charges

Each circuit is at a voltage between phases (kV, rms): by default its
system's **highest operating voltage** (Line › Electrical systems, column
**max kV**, your value), else its nominal voltage — lower, so **not on the
safe side**, and said. From the voltages, the charge per metre of every
wire follows at each cross-section along the span, where the wire really
hangs (each span in 24 stretches).

![Two wires above a perfectly conducting ground and their images below it; the potential coefficients between the wires and to the images give the charges from the voltages](../images/theory/e-images.svg)

*The charges from the voltages, with their images in the ground.*

![A span between two structures in stretches; each stretch at the charge per metre of the cross-section at its middle, larger in the middle of the span where the wire hangs lower](../images/theory/e-stretches.svg)

*Each span in stretches, each at its own charge.*

### 3. The ground (3D model)

The ground is a conductor at earth potential. By default it is a **tiled
floor** laid on the terrain around each profile, cut and volume, its
tiles' charges solved so that it stays at zero potential: it follows
hollows and ridges. Quicker, a **plane under each point**, fitted over a
short distance, exact on level or evenly sloping ground. Optionally the
structures' steel stands on the floor at earth potential.

![Left: in a hollow, the plane fitted under the point and the charge's image in it; the hollow's sides are not seen. Right: the tiled floor follows the terrain and carries induced charges](../images/theory/e-ground-models.svg)

*The plane under each point against the tiled floor.*

![In plan: fine tiles near the profile, coarse tiles beyond. In elevation: the tiles on the terrain with induced charges, a structure's steel cut into pieces, all at zero potential](../images/theory/e-floor.svg)

*The tiled floor: fine tiles near the profile, coarse beyond.*

### 4. The field at every point: two methods

**From the 3D model** (volumes, cuts, profiles): every wire in straight
pieces of uniform charge (as solved: 64 per span), the jumpers too; at
every point every piece, every tile (or image) and every piece of steel
adds its field, exactly. The whole line is always modelled.

**2D only** (profiles): every wire an infinitely long, straight line
charge where it crosses the profile, over level ground at the
cross-section (the charges' images in it) — the classic cross-section
method. No sag along the span, no line angle, no jumpers, no structures,
no terrain.

### 5. The results and the drawings

Every value at a point is computed in full; only the lines and surfaces
between the points are interpolated, and each run says how far they lie
off their levels.

![Three ways to see the field: a profile, a cut with isolines, a volume with surfaces around the wires](../images/theory/field-views.svg)

## The window

As in the [magnetic field](magnetic-field.md#the-window): three tabs —
**3D volumes**, **2D profiles**, **2D cuts** (decided 2026-11-12) — each a
page with only the settings its output needs, in numbered sections (1
What it computes, 2 Scope, 3 What and where, 4 Model folded, 5 Views and
levels on the volumes and cuts). **Run computes the page shown.** The
inputs shared by the pages are one set of values. The inputs are kept in
the project for the line worked on, with the page shown, written when a
run starts or the window closes; a project kept before the pages opens on
the page that made what it asked. Each heading's **user guide ↗** opens
its page's part below. A setting keeps its label (units in brackets), its
value and at most one short line; what it does is said on hover and
behind its **(?)**; warnings, what is not on the safe side and why Run is
greyed stay in view.

### Scope (every page)

| Setting | Default | What changes in the result | Time |
|---|---|---|---|
| **Weather case**, **Wires by**, **Per electrical system**, **Ground from** | as in the [magnetic field](magnetic-field.md#scope-every-page) | where the wires hang and the ground they stand over | a solve per case |
| **Voltage between phases [kV]**, per circuit | the system's highest operating voltage (*highest*), else its nominal (*the system's nominal — not on the safe side*, in the warning colour) | the field grows in proportion; **highest** / **nominal** beside a typed value sets it back; **0 kV**: voltage-free (at earth potential, like the earth wires); DC systems are left out (said) | none |
| **Limit [kV/m]** | none | the margin at every point | none |

Run is greyed out, with the reason, while every circuit is voltage-free,
while the page has nothing to compute (no span ticked, no cut asked, no
volume ticked), and **when the page's floor would need more memory than
one calculation may take**: the memory is a setting of the application,
Line › Calculation options… › *Memory one calculation may take* (2 GB by
default, offered up to three quarters of this computer's memory).

### The footer and the results

Beside **Run**, one line says what Run will compute on the page shown and
about how long (the floors counted): *Run: 2D profiles, 4 profile(s), from
the 3D model — about 20 s*; when Run is greyed out, why. While it runs:
the step, which floor is being solved, a bar, the time left; **Stop**.

**Results**: the list of everything computed with **Show plot**, **Open
cut**, **Show in 3D** and a **3D** tick each; the case and method (a
2D-only run says its assumptions); the **charges per wire** (per section
and span: the voltage to earth, nC/m, the frequency); the notes; the
chosen profile plotted (E against the distance from the axis, the limit
dashed); a table per profile and of the points with their margin; per
view how far its drawings lie off their levels; the **Conductor surface
gradient, 2D** per cross-section and bundle (the average maximum, the
maximum and Markt–Mengele's value, kV/cm rms; per subconductor in its
CSV). **Export CSV…**, **Save in Performed checks**. The results are
marked out of date when the line or the ground changes. Drawn on the layer
**Electric field (isolines, surfaces)** while the window is open.

**A cut or a step that fails** (2026-11-14) does not lose the rest. Each
cut is computed on its own: one that cannot be computed (its span not
found or off the alignment, a wire not connected) is listed at the top of
the notes in red — *NOT COMPUTED: 1 of 12 cut(s) failed … — cut House 7:
why* — and every other cut keeps its results. The same for a whole step
(the profiles, the cuts, the volumes run one after another): a step that
fails is said in red and the steps that worked are shown. Only **Stop**
ends the run. A run where nothing could be computed gives its errors.
On the command line (`ohl electrical`), the cuts that worked are written
and the command then ends with the failed cuts as its error (a non-zero
exit), so that a script notices.

## 3D volumes

**What it gives:** the surfaces of the levels (1 and 5 kV/m by default)
around the wires over each run of spans with **Volume** ticked, drawn in
the 3D view (**Show in 3D**); the largest value in each volume.

**How it works:** from the 3D model only, over a floor of its own tiles
along the volume's whole run and beyond it. A volume too large for one
floor (over the memory one calculation may take) is floored in parts,
each over the ground within its reach.

![A long volume along its run in four parts, two parts sharing the plane where they meet; each part's floor over the ground within the margin of it](../images/theory/field-parts.svg)

*A long volume floored in parts.*

| Setting | Default | What changes in the result | Time |
|---|---|---|---|
| Scope | see [Scope](#scope-every-page) | | |
| **Volume** column of the span table | none ticked | the spans a volume covers | in proportion to the spans |
| **Volume size ± [m]**, **every [m]** | ±50 m every 2 m | wider: a low level's surface inside the box; a finer step places the surfaces closer to their levels; beside it the floor: its tiles, its memory, its time, how many parts, in red when it would not fit | said beside it |
| **Jumpers** (4 Model) | on | off: left out (not on the safe side near the structures: their field is missing there; keep them on) | none |
| **Stretches per span** (4 Model) | 24 | fewer: the charge follows the sag less closely (measured beside it and in the [theory](../theory/electric-field.md#the-charges)) | hardly changes |
| **Ground** (4 Model) | tiled floor | *plane under each point*, fitted over **± [m]** (10 m): quick, up to 8 % low on bumps (not on the safe side) and 24 % high in a hollow on a real line | the tiled floor: some seconds per floor, said beside it |
| **tiles: volumes [m]**, **reaching [m]** (4 Model) | 8 m, 100 m | finer tiles: a closer floor (8 m some 3 % off on even ground, 4 m 0.5 %); the reach of the floor beyond the volume | 4 m some 20 times as long as 8 m; the tile cannot be set below what fits the memory |
| **Structures' steel** (4 Model) | off | *earthed (on the tiled floor)*: the members at earth potential, the field lower near the structures, higher at the steel; structures of detail level 1 left out (counted) | longer floors, said beside it |
| **Wire pieces** (4 Model) | as solved | *at most [m]*: shorter pieces placed on the curve; the field changes by about the wire's offset over the distance to it | in proportion to the pieces |
| **Levels drawn [kV/m]** (5) | 1 and 5 kV/m drawn, 10 kV/m not | the surfaces drawn; display only, none is a limit. **+ level**, **+ the limit** | more levels, more surfaces |

## 2D profiles

**What it gives:** E across each span ticked, at a height above the
ground, plotted against the distance from the axis and listed; E at the
points of a CSV file; and, ticked, the conductor surface gradient.

**How it works:** a row of points square to the span's axis, at the
span's lowest point by default, computed by the method chosen.

### The methods compared

| | From the 3D model (default) | 2D only |
|---|---|---|
| Assumes | the wires and jumpers as solved (sag, line angles, the line's length), each span in stretches at its own charge, over the ground (a tiled floor on the terrain, or a plane under each point), the steel optional | infinitely long, straight, parallel line charges where each wire crosses the profile, over level ground at the cross-section; no sag along the span, no angle, no jumpers, no structures, no terrain |
| Enough when | always (the reference); the terrain counts | long straight spans over level ground away from structures and angles; under the lowest point close to 3D on a long level span |
| Not valid | — | near a line angle, a structure or on sloping ground (warned) |
| Time | the floors and the points: said beside them | a moment |
| Its settings | jumpers, stretches, ground and its tiles, steel, wire pieces | none (4 Model says so) |

The 2D-only method's assumptions are said under its choice and above its
results.

| Setting | Default | What changes in the result | Time |
|---|---|---|---|
| Scope | see [Scope](#scope-every-page) | | |
| **Points from CSV…** | none | the field at your places (as in the magnetic field) | a point each |
| **Method** | from the 3D model | see the comparison above | see above |
| **Profile** column of the span table, **Profiles** | each ticked span's lowest point | *beside its structures* or *one span* at a place along it | one profile each |
| **Across ± [m]**, **every [m]**, **at [m] above the ground** | ±50 m every 1 m at 1 m | wider: the low levels' reach; a finer step: more points; higher: nearer the wires | in proportion to the points |
| **Surface gradient** | on | the gradient at the conductors' surfaces in each profiled span, at its lowest point and both ends (2D, whatever the method); changes no field value | some milliseconds per cross-section |
| **Jumpers**, **Stretches**, **Ground**, **Structures' steel**, **Wire pieces** (4 Model, from the 3D model) | as on the volumes | as on the volumes | as on the volumes |
| **tiles: profiles and points [m]** (4 Model) | 2 m | finer: a floor closer to the terrain (4 m to 2 m moved the profiles 1–3 %) | 1 m about 8 times as long |

## 2D cuts

**What it gives:** the isolines of the levels in vertical planes across
the line at the stations asked in the span table, with **Open cut**
showing each on the wires; the cuts and places handed over by the
**Buildings** window; and, ticked, the conductor surface gradient.

**How it works:** a lattice of points in the vertical plane at the
alignment station, perpendicular to the alignment (at an angle point
along the bisector), as in the magnetic field, over a floor of the cuts'
own tiles.

### The methods

| | From the 3D model | 2D only |
|---|---|---|
| Assumes | the wires and jumpers as solved over the ground, at every point of the cut | — |
| Enough when | always | **not available yet**: the engine computes cuts from the 3D model only (shown greyed in the window) |
| Time | said beside the cuts' sizes | — |

| Setting | Default | What changes in the result | Time |
|---|---|---|---|
| Scope | see [Scope](#scope-every-page) | | |
| **Buildings** | none | the cuts and places a buildings preset handed over (its places computed with the cuts, from the 3D model) | as their cuts |
| **2D cuts at** column of the span table | none | the cuts asked | one cut each |
| **Cut size ± [m]**, **every [m]**, **up to [m] over the highest wire** | ±60 m every 1 m, 10 m | the cut's size; a finer step draws the isolines closer to their levels | said beside it |
| **Surface gradient** | on | as on the profiles (the spans ticked) | some milliseconds per cross-section |
| **Jumpers**, **Stretches**, **Ground**, **Structures' steel**, **Wire pieces** (4 Model) | as on the volumes | as on the volumes | as on the volumes |
| **tiles: cuts [m]** (4 Model) | 8 m | finer: a closer floor | far longer |
| **Levels drawn [kV/m]** (5) | 1 and 5 kV/m drawn, 10 kV/m not | the isolines drawn; display only | none |
| **colour the cuts by band** (5) | off | a cut's cells in the colour of the highest level at or below their value | none |
| **Cross-sections: also in any cross-section panel I open, every [m]** (5) | off (1 m when ticked) | the field in every cross-section panel you open, from the run's charges | said beside it |

## What is conservative and what is not

From the theory's [choices](../theory/electric-field.md#the-choices-and-why)
and [what is left out](../theory/electric-field.md#what-is-left-out):

- **The nominal voltage** (when neither a voltage for the run nor the
  system's highest operating voltage is given): **NOT ON THE SAFE SIDE**,
  said in the window and in the result with the circuits concerned — the
  field falls with the voltage, so it is too low wherever the line runs
  above its nominal; give the highest operating voltage with the system
  or for the run. The
  surface gradient the same.
- **2D only**: infinite straight conductors over level ground; near a
  line angle, a structure or on sloping ground not valid (warned).
- **The plane under each point**: up to 8 % low on bumps (not on the safe
  side); the tiled floor follows the terrain.
- **The structures' steel off** (the default): on the safe side beside a
  structure, not at the steel.
- **Jumpers off**: not on the safe side near the structures — their field
  is missing there; keep them on.
- **Trees, buildings and people** are not modelled: on the safe side away
  from them, not at their tops.
- **DC systems** are left out (said).

On an **offline working set's file**, the lines of its export within
500 m are **solved together** with this line (since 2026-11-24,
[below](#other-lines-on-an-offline-working-sets-file)); elsewhere (a
project of one line) other lines are not in the model.

## Other lines on an offline working set's file

*Built 2026-11-24, in active development, not approved yet.* On an
**offline working set's file**, Run computes, after this line's own
field, the export's **other lines whose wires come within 500 m** of the
spans computed (the network's field distance) **together with this
line**: one system of charges over every line's wires, jumpers and earth
wires (the jumpers since 2026-11-25), each line solved in the run's
weather case with its own settings and wires — a neighbour's conductors
change this line's charges and its earth wires screen, so the lines are
not computed apart and added. The
phase angles between the lines are not known: the **worst over them** is
taken — exact for one other line, an upper bound for more (the notes say
which). At every profile point, given point and point of a cut the
result is **the larger** of this line's own value and the lines
together; each volume gets a second set of surfaces with the lines
together (since 2026-11-25, below). This is the
network's own selection and system
(`ohl_server::offline_checks::electric_neighbours`): on the working set's
spans the same highest value per span as the network's electric field
check on the same file (`ohl network check-offline --check electric`;
tested). How it is computed:
[theory](../theory/electric-field.md#other-lines-solved-together).

1. Tick the spans as usual. The other lines are taken within 500 m of
   the **sections** of the spans computed: spans of the read-only parts
   around your working set reach beyond what the export holds — said
   **NOT ALL CHECKED**; tick your working set's spans for a complete
   result.
2. The voltages: this line's circuits at the window's voltages (or their
   systems'), the other lines' at their systems' highest operating
   voltage, else the nominal (said NOT ON THE SAFE SIDE with the
   circuits: the nominal is the lower, and the field falls with it; give
   the systems' highest operating voltage in their lines).
3. **Run**. The results' notes start with the export, the lines solved
   together (their sections), the method (exact or a bound) and the
   seconds it took, that they **may be stale** (orange; red when the
   export was stale already) and anything NOT ALL CHECKED (red). It
   takes seconds more: measured on a synthetic country with two other
   lines near (the plane ground, every 5 m), 8.8 s alone, 15.6 s with
   them — a system of some 50 pieces per wire and kilometre per profile.

**Cuts and volumes with the other lines** (*built 2026-11-25, in active
development, not approved yet*):

- **A cut**: its own system, centred where it crosses the line's axis (as
  a profile's), the worst over the phase angles at every point of its
  grid; each point the larger of this line alone and the lines together.
- **A volume**: beside this line's own surfaces, the same box and levels
  with **every line near solved together** — listed in the Results as
  *Volume A–B (every line near solved together)*, drawn with the own
  surfaces: what lies inside either is at or above the level (the larger
  of the two, as at a profile). Its run is cut into **stretches of 53 m**
  (twice the 26.7 m where the pieces start to grow, 4 m ÷ 0.15), each its
  own system centred on the run there: every lattice point lies within
  26.7 m (along the run) of its system's middle, among the shortest
  pieces, as a profile's points do. The notes say the systems solved,
  their largest number of pieces and the seconds it took — measured on a
  synthetic country, one span's volume (2 m steps, plane ground) 145 s
  alone, 155 s with two other lines near (six systems, 1.7 s of it the
  lines together); a cut 24 s alone, 22 s with them ([theory](../theory/electric-field.md#cuts-and-volumes-with-the-other-lines)).
- A stretch whose system cannot be solved (a wire at or below the ground
  in it) or a volume not computed: **NOT ALL CHECKED** there (this line's
  own surfaces only).
Before (the same window without the export's lines, as on a working
set's replica): NOT ALL CHECKED, the lines near not pulled in.

![Before: the same Electric field window without the export's lines — the red NOT ALL CHECKED line saying the lines within 500 m are not pulled in](../images/user-guide/offline-neighbours-electric-before.png)

After:

![The Electric field window's Results on an offline working set's file: the profiles table, then the notes — the line naming the export and the two other lines solved together within 500 m of the spans computed, an upper bound over their unknown phase angles (three parts), the orange line saying they may be stale, the voltages used, and NOT ON THE SAFE SIDE (orange) for the nominal voltages and the wires beyond 500 m](../images/user-guide/offline-neighbours-electric.png)

**Conservative**: the worst over the lines' unknown phase angles (a
bound for three or more parts); the larger of this line alone and the
lines together at every point. **Not on the safe side** (said, each
because the field computed can be lower than the real one): the wires
farther than 500 m from the spans computed, and in each profile's system
those farther than 500 m from its middle, are left out — their field is
missing (the network's field check takes a larger field distance); a
given point far from those spans may lie nearer another line, missing
too (compute a span near it, else check it by hand); a line at its
nominal voltage — the field falls with the voltage (give its system's
highest operating voltage); a jumper ending at no section's end (its
voltage not known: left out of the system — join it to a section's end).
**NOT ALL CHECKED** (red): a reach beyond the export; neighbours left out
of the export; a neighbour or a jumper that does not solve; a profile,
cut or volume stretch whose system cannot be solved (a wire at or below
the ground in it).

## Without the window

`ohl electrical electric` runs the same calculation from the command line,
`ohl electrical gradient` the surface gradient, `ohl electrical fields`
both fields at once: [Analyses › Electrical: electric
field](analyses.md#electrical-electric-field).
