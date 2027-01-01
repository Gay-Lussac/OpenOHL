# Electric field

*Built, in active development (not approved yet).* **Checks › Electrical ›
Electric field…** in OHL-Design. This page explains the window for a line
designer: what it answers, how it works, its three pages — **3D
volumes**, **2D profiles**, **2D cuts** — and then **every control in the
window's order**, with its unit, default, range, what it does and what
changes in the result, drawn where it is geometric; then the results
column by column and what is and is not on the safe side. The
calculation in detail, with its sources and its validation: [theory ›
Electric field](../theory/electric-field.md) and [Conductor surface
gradient](../theory/surface-gradient.md) (each setting below links to
its section there). The command line: [Analyses › Electrical: electric
field](analyses.md#electrical-electric-field). The window is built as
the [Magnetic field](magnetic-field.md) window.

## What it answers

**How strong is the electric field of the line's voltages near the
ground — across a span, in a vertical cut at a house, in the space around
the wires — and where does it pass a level or a limit you give?** The
field is the electric field strength *E* in kV/m, the rms of the vector,
from the wires where they hang in a weather case. On the 2D pages it also
gives the **conductor surface gradient** (kV/cm), the input of the corona
noise methods.

![The Electric field window's Results on the synthetic line: the list of the profiles computed with their largest field, the one over the limit in red with by how much, the header naming the weather case and the method, and the plot of one profile with the limit dashed](../images/fields/electric-field-results-plot.png)

*The window's results: a profile per span and the plot of one.*

**No limit and no voltage table are built in.** Which voltage, which sag,
which places and which limit an ordinance asks for are yours to give; the
window computes the field and, when you give a limit, the margin to it.

## How it works, step by step

### 1. The wires in a weather case

The line is solved in the weather case you choose (**Wires by** another
calculation if you choose, e.g. *Max sag*: the lowest wires, the highest
field at the ground), each electrical system and the earth wires
optionally in a case of their own. Only the wires' places enter the
field.

### 2. The voltages and the charges

Each circuit is at a voltage between phases (kV, rms): by default its
system's **highest operating voltage** (Project › Sections › Electrical
systems, column **max kV**, your value), else its nominal voltage —
lower, so **not on the safe side**, and said. From the voltages, the
charge per metre of every wire follows at each cross-section along the
span, where the wire really hangs (each span in 24 stretches); a bundle
is one equivalent wire for this.

![Two wires above a perfectly conducting ground and their images below it; the potential coefficients between the wires and to the images give the charges from the voltages](../images/theory/e-images.svg)

*The charges from the voltages, with their images in the ground.*

### 3. The ground (3D model)

The ground is a conductor at earth potential. By default it is a **tiled
floor** laid on the terrain around each profile, cut and volume, its
tiles' charges solved so that it stays at zero potential: it follows
hollows and ridges. Quicker, a **plane under each point**, fitted over a
short distance, exact on level or evenly sloping ground. Optionally the
structures' steel stands on the floor at earth potential.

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

![Left, a cross-section: the profile's row of points at a height above the ground, the cut's grid up to some metres over the highest wire; right, in plan: the profile at the span's lowest point, a cut at a station, the volume's box](../images/fields/fields-where.svg)

*Where the field is computed: a profile's row of points, a cut's grid,
a volume's box.*

## The window

Three tabs at the top, after **Make** — **3D volumes**, **2D profiles**,
**2D cuts** (decided 2026-11-12) — each a page with only the settings its
output needs, in numbered sections: **1 What it computes** (a line and a
drawing), **2 Scope**, **3 What and where**, **4 Model** (folded), **5
Views and levels** (volumes and cuts). **Run computes the page shown.**
The inputs shared by the pages are one set of values: change them on one
page and the others show the same. The inputs are kept in the project for
the line worked on, with the page shown, written when a run starts or the
window closes; a project kept before the pages opens on the page that
made what it asked. Each section heading's **user guide ↗** opens its
page's part below ([3D volumes](#3d-volumes), [2D profiles](#2d-profiles),
[2D cuts](#2d-cuts)). A setting keeps its label (units in brackets), its
value and at most one short line; what it does is said on hover and
behind its **(?)**; warnings, what is not on the safe side and why Run is
greyed stay in view.

![The Electric field window's Setup on the 2D profiles page: the Make tabs, 1 What it computes with its drawing, 2 Scope with the weather case, Wires by, Ground from, the voltage per circuit (Example 1 at 400 kV as typed, the branch at the 220 kV of its system) and the limit, 3 What and where with the method and the span table](../images/fields/electric-field-2d-profiles-setup.png)

*The 2D profiles page, top: 1 What it computes, 2 Scope, the start of
3 What and where.*

![The lower part of the 2D profiles page: the profiles' place and size, the surface gradient, and 4 Model opened with the jumpers, stretches, the ground and its tiles, the steel and the wire pieces](../images/fields/electric-field-2d-profiles-bottom.png)

*The 2D profiles page, bottom: the profiles' rows and 4 Model opened.*

![The 2D cuts page: the span table's + station button, the cut size, the surface gradient, 4 Model opened with the jumpers, stretches, the ground with tiles: cuts, the steel and the wire pieces, and 5 Views and levels with the levels drawn, colour the cuts by band and the cross-sections](../images/fields/electric-field-2d-cuts-bottom.png)

*The 2D cuts page, bottom: the cut size, 4 Model opened, 5 Views and
levels.*

![The 3D volumes page: the span table with its Volume column, the volume size with the floor's tiles, memory and time beside it, and 5 Views and levels](../images/fields/electric-field-3d-volumes-bottom.png)

*The 3D volumes page, bottom: the volume size and the levels.*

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

**Its controls, in the window's order:** [Make](#make-the-three-pages) ·
[2 Scope](#2-scope): weather case, Wires by, Per electrical system,
Ground from, voltage between phases, limit · [3 What and
where](#3-what-and-where): the span table's **Volume** column, [Volume
size](#volume-size) · [4 Model](#4-model): jumpers, stretches, ground,
tiles: volumes, reaching, fitted over, structures' steel, wire pieces ·
[5 Views and levels](#5-views-and-levels): levels drawn · [Run](#the-footer-run-and-stop).

## 2D profiles

**What it gives:** E across each span ticked, at a height above the
ground, plotted against the distance from the axis and listed; E at the
points of a CSV file; and, ticked, the conductor surface gradient.

**How it works:** a row of points square to the span's axis, at the
span's lowest point by default, computed by the method chosen.

### The methods compared

| | From the 3D model (default) | 2D only |
|---|---|---|
| Assumes | the wires and jumpers as solved (sag, line angles, the line's length), each span in stretches at its own charge, over the ground (a tiled floor on the terrain, or a plane under each point), the steel optional | infinitely long, straight, parallel line charges where each wire crosses the profile, over level ground at the cross-section; no sag along the span, no angle, no jumpers, no structures; of the terrain only the height under the line and the points' own |
| Enough when | always (the reference); the terrain counts | long straight spans over level ground away from structures and angles; under the lowest point close to 3D on a long level span |
| Not valid | — | near a line angle over 5°, between differently arranged structures, near wires that cross or run beside (of the line's other spans) or on ground that rises across the line by 5° or more (each said in the results with its worst place) |
| Time | the floors and the points: said beside them | a moment |
| Its settings | jumpers, stretches, ground and its tiles, steel, wire pieces | none (4 Model says so) |

The 2D-only method's assumptions are said under its choice and above its
results.

**Its controls, in the window's order:** [Make](#make-the-three-pages) ·
[2 Scope](#2-scope): weather case, Wires by, Per electrical system,
Ground from, voltage between phases, limit, **Points from CSV…** ·
[3 What and where](#3-what-and-where): method, the span table's
**Profile** column, [Profiles, Across](#profiles-and-across), surface
gradient · [4 Model](#4-model) (from the 3D model): jumpers, stretches,
ground, tiles: profiles and points, fitted over, structures' steel, wire
pieces · [Run](#the-footer-run-and-stop).

## 2D cuts

**What it gives:** the isolines of the levels in vertical planes across
the line at the stations asked in the span table, with **Open cut**
showing each on the wires; the cuts and places handed over by the
**Buildings** window; and, ticked, the conductor surface gradient.

**How it works:** a lattice of points in the vertical plane at the
alignment station, perpendicular to the alignment (at an angle point
along the bisector), as in the magnetic field, over a floor of the cuts'
own tiles.

![In plan: an alignment with an angle point and the wires along it; a cut at a station perpendicular to the alignment, a cut at the angle point along the bisector, a profile square to its span's axis](../images/theory/field-cut-plane.svg)

*Where a cut lies: perpendicular to the alignment, along the bisector at
an angle point.*

| | From the 3D model | 2D only |
|---|---|---|
| Assumes | the wires and jumpers as solved over the ground, at every point of the cut | — |
| Enough when | always | **not available yet**: the engine computes cuts from the 3D model only (shown greyed in the window) |
| Time | said beside the cuts' sizes | — |

**Its controls, in the window's order:** [Make](#make-the-three-pages) ·
[2 Scope](#2-scope): weather case, Wires by, Per electrical system,
Ground from, voltage between phases, limit, **Buildings** · [3 What and
where](#3-what-and-where): method, the span table's **2D cuts at**
column, [Cut size](#cut-size), surface gradient · [4 Model](#4-model):
jumpers, stretches, ground, tiles: cuts, fitted over, structures' steel,
wire pieces · [5 Views and levels](#5-views-and-levels): levels drawn,
colour the cuts by band, cross-sections · [Run](#the-footer-run-and-stop).

## Every setting in the window's order

Every control of the three pages, top to bottom. *Page* says where it
shows: V 3D volumes, P 2D profiles, C 2D cuts. The theory section of
each is linked in its row.

### Make: the three pages

| Control | Page | Default | What it does — what changes in the result |
|---|---|---|---|
| **Make** › **3D volumes** / **2D profiles** / **2D cuts** | all | 2D profiles (a new window; then the page kept) | the page shown and what **Run** computes: the volumes, the profiles and points, or the cuts. The other pages' results stay until the next run of that page |
| **1 What it computes** | all | — | one line and a drawing of the page's output (the profile with its width, step and height as set; the cut's grid at its step); nothing to set |

### 2 Scope

| Control | Unit | Default | Range | What it does — what changes in the result |
|---|---|---|---|---|
| **Weather case** | — | the case shown in the views when the window opens; then the one kept | the project's cases | the line solved in it; only the wires' places enter: more sag, lower wires, a higher field under the line ([theory](../theory/electric-field.md#the-weather-case-and-the-wires-height)). A case not solved yet is solved for the run |
| **Wires by** (?) | — | each section's own calculation | the calculations (e.g. *Max sag*) | the case solved with that calculation for the run: where each wire hangs |
| **Per electrical system** (folded: *as above*) | — | as above | per system and for the earth wires: a case and a calculation | a system's wires where they hang in a case of their own (e.g. the conductors at their load's temperature, the earth wires at the air's); each case and calculation solved once |
| **Ground from** | — | the surface of the checks | the surface of the checks; a terrain surface (TIN layer); the survey's ground points (*no terrain surface in the project*, *no survey point cloud* when there is none) | the ground under the profiles (their height), the cuts' and volumes' bottom and the floor's tiles ([theory](../theory/electric-field.md#where-the-ground-comes-from)); without any, straight between the structures' feet and level across |
| … **within [m] of the spans** (the survey's points) | m | 250 | 20–2000 | the survey's ground points taken, made into a surface for the run |
| **Voltage between phases**, per circuit (columns *circuit*, *system*, *voltage between phases*) | kV, rms between phases | the system's highest operating voltage (*the system's highest operating*), else its nominal (*the system's nominal — not on the safe side*, in red) | 0–2000 | each phase at it over √3 to earth, at its system's phase angle: the field grows in proportion ([theory](../theory/electric-field.md#the-voltage)). A typed value shows **highest** / **nominal** to set it back. **0 kV**: *voltage-free*, the circuit's wires at earth potential like the earth wires ([theory](../theory/electric-field.md#the-phase-arrangement-and-a-circuit-voltage-free)). A DC system: *DC: left out* |
| **Limit [kV/m]**: **given** | kV/m | off (5 kV/m when ticked) | 0.001–1000 | the margin (limit − E) at every point, red below zero, and a verdict over the results; **+ the limit** in 5 Views and levels draws it ([theory](../theory/electric-field.md#the-limit-and-the-margin)) |
| **Points**: **Points from CSV…**, **Clear** (P) | — | none | a CSV with a header naming `x`, `y` and `z` (elevation) or `height` (above the ground), optionally `name` | the field at each point (e.g. places of sensitive use), listed with its margin; *n points from file* beside it |
| **Buildings** (C) | — | *none (Checks › Electrical › Buildings sets them up)* | a buildings preset; **Clear** | the cuts and places the Buildings window handed over, computed with the cuts (each cut across the line at its station, each place as a point) |

**The weather case and the wires' height.** The field under the line
grows fast as the wires come down: computed in 2D for an invented double
circuit 1 m above level ground, 2.2 kV/m with the lowest phase 15 m up,
3.5 kV/m at 12 m. The NISV guide asks for the largest sag; choose the
case (or *Wires by* calculation) of the largest sag for it.

![Two plots against the lowest phase's height above the ground, 10 to 25 m: the largest electric field and the largest magnetic flux density 1 m above the ground, both falling steeply as the wires rise](../images/fields/fields-clearance.svg)

**The voltages, the phase arrangement and a circuit voltage-free.** The
field is in proportion to the voltage. Which phase hangs where is the
line's (the sections' phases); on a double circuit the fields add or
partly cancel by it. A circuit at 0 kV no longer compensates: in the
drawing the largest E rises from 2.22 kV/m (both circuits at voltage,
phases reversed) to 2.97 kV/m with the right circuit voltage-free; with
the phases alike it would be 4.62 kV/m. Where the arrangement compensates,
compute each circuit voltage-free in turn (the NISV guide asks for the
one that gives the highest field).

![Two plots across the line 1 m above the ground for an invented double circuit: left the magnetic flux density with the phases alike and reversed; right the electric field alike, reversed, and reversed with the right circuit voltage-free](../images/fields/fields-phasing.svg)

**The limit and the margin.** At every point the margin is the limit
minus E; on a profile its largest value and the margin there are listed.
The results begin with how many places are over it
([below](#the-results-column-by-column)).

![A profile of a field across the line with a limit dashed: the margin at a point as the limit minus the value, and the stretch of the profile at or above the limit](../images/fields/fields-limit.svg)

Run is greyed out, with the reason, while there is no weather case, no
circuit (*assign the systems*), every circuit is voltage-free, the page
has nothing to compute (*no span ticked*, *no cut asked: + station…*,
*no span with Volume ticked*), and **when the page's floor would need
more memory than one calculation may take**: the memory is a setting of
the application, Project › Calculation options… › *Memory one calculation
may take* (2 GB by default, offered up to three quarters of this
computer's memory).

### 3 What and where

| Control | Unit | Default | Range | What it does — what changes in the result |
|---|---|---|---|---|
| **Method**: **from the 3D model** / **2D only** (P) | — | from the 3D model | — | see [the methods compared](#the-methods-compared); 2D only shows its assumptions in the warning colour under it ([theory](../theory/electric-field.md#the-2d-model)) |
| **Method** (C) | — | from the 3D model | *2D only* greyed: *not available yet: the field engines compute cuts from the 3D model only* | — |
| the span table: **filter**, **All**, **None**, **Invert** | — | the spans of each alignment ticked, the others not | — | the spans computed. Every span a row (*Span*, *Length*), the spans of each alignment first in station order; **press on a tick and drag across the rows** to flip them, shift-click ticks a range; the filter (e.g. `T2`), All, None and Invert act on the rows shown |
| … **Profile** column (P) | — | as above | — | the spans profiled |
| … **2D cuts at** column (C): **+ station** | — | none | *at mid-span*, *at its lowest point*, *[m] from* its first structure (0 to the span's length) | a cut at each place asked, shown as a chip (*mid ×*); × removes it. A span on no alignment can have no cut (said) |
| … **Volume** column (V) | — | none | — | the spans a volume covers; ticked spans that follow each other make one volume (no seam at the structures) |
| **Profiles** (P) | — | at each ticked span's lowest point | *at each ticked span's lowest point*; *beside its structures* [m] *into the span*; *one span* (a span, *at its lowest point* or a place 0–1 along it) | where along the span each profile lies ([below](#profiles-and-across)) |
| … **beside its structures** | m | 10 | 1–500 | a profile this far into the span from each of its structures (a span not twice as long: its middle) |
| … **one span**: place along it | 0–1 | 0.5 (when *at its lowest point* is unticked) | 0–1 | the place from its first structure along the line |
| **Across ±** / **every** / **at … above the ground** (P) | m | ±50, every 1, at 1 | ±1–2000; 0.1–50; 0–200 | the profile's half width, its points' step and their height above the ground ([below](#profiles-and-across)) |
| **Cut size ±** / **every** / **up to … over the highest wire** (C) | m | ±60, every 1, up to 10 | ±5–500; 0.05–10; 0–100 | the cut's half width, its grid's step and how far it reaches over the highest wire; beside it the floor's tiles, memory and time ([below](#cut-size)) |
| **Volume size ±** / **every** (V; *N span(s) with Volume ticked (n volume(s))*) | m | ±50, every 2 | ±1–2000; 0.25–20 | the box's half width and the lattice's step; beside it the floor: its tiles, its memory, its time, how many parts, in red when it would not fit ([below](#volume-size)) |
| **Surface gradient**: **2D, per span: lowest point and both ends** (P, C) | — | on | — | the conductor surface gradient of every bundle at each computed span's lowest point and both ends, in 2D whatever the method; no field value changes ([theory](../theory/surface-gradient.md)); some milliseconds per cross-section |

#### Profiles and across

*Profiles* says where along the span, *Across* the row of points: at the
span's **lowest point** (the lowest point of its lowest phase conductor;
on sloping ground off the middle, towards the lower structure), **beside
its structures** a distance into the span, or at a place in **one span**.
On uneven ground the wire's lowest point is not always where it is
nearest the ground: there the lowest point alone is **not on the safe
side** — add a profile where the ground rises (*one span* at that place),
a cut, or a volume ([theory](../theory/electric-field.md#the-profiles-place-along-the-span)).

![A span between two structures on sloping ground: its lowest point off the middle towards the lower structure, the profiles there by default, beside the structures a distance d into the span, a cut at mid-span, and the span's mean height above the lowest point](../images/fields/fields-stations.svg)

*at [m] above the ground*: higher points lie nearer the wires — in the
drawing the largest E is 2.22 kV/m at 1 m, 2.26 kV/m at 1.5 m and
2.31 kV/m at 2 m. The NISV guide asks 1 m above the accessible ground
(the default). *±* and *every*: wider reaches the low levels; a finer step
only adds points (the largest value can lie up to half a step from the
one listed) ([theory](../theory/electric-field.md#the-profiles-height-above-the-ground)).

![Two plots across the line for an invented double circuit at 1 m, 1.5 m and 2 m above level ground: the electric field and the magnetic flux density, both higher under the line the higher the points](../images/fields/fields-height.svg)

#### Cut size

A grid in the vertical plane, ± the half width, from the lowest ground
under it up to the reach over the highest wire, every step; every point
computed (also under the ground: the drawing stops at it). A finer step
draws the isolines closer to their levels and takes four times the
points when halved; how far they lie off is measured after each run.

![A double-circuit line in a vertical cut across it with a house beside it: the grid's points, the isolines cut at the ground](../images/theory/field-cut.svg)

#### Volume size

A lattice in a box over the run of spans ticked, ± the half width, from
the lowest ground up to some metres over the highest wire. A coarse
lattice first (4 steps apart), then the fine one where a level passes;
halving the step takes 4 to 8 times as long. A box too large for one
floor is floored in parts ([drawing above](#3d-volumes)).

![A slice of a volume's lattice: the coarse points, the coarse cells computed fine where a level or a wire passes, the levels' surfaces around three wires](../images/theory/field-volume.svg)

### 4 Model

Folded: *Jumpers, stretches, the ground and its tiles, steel, wire
pieces*. With **2D only** chosen it holds one note: *2D only: no model
setting; a profile takes a moment.* Each setting says its effect and its
time beside it.

| Control | Unit | Default | Range | What it does — what changes in the result |
|---|---|---|---|---|
| **Jumpers**: **carry their phase's charge** | — | on | — | each jumper at a section's end carries its section's end-span charge; off: left out, **not on the safe side** near the structures (their field is missing there: keep them on) ([theory](../theory/electric-field.md#the-jumpers)) |
| **Stretches per span** | — | 24 | 1–128 | each span in this many stretches, each at the charge of its middle cross-section: fewer, the charge follows the sag less closely (measured against 64, a profile's largest value near a structure: 4 stretches 1.2 % off, 8 0.16 %, 16 0.03 %, 24 0.005 %; said beside it); hardly any time ([theory](../theory/electric-field.md#where-along-the-span-the-stretches)) |
| **Ground**: **tiled floor** / **plane under each point** | — | tiled floor | — | the floor follows hollows and ridges; the plane is quick, exact on level or evenly sloping ground, up to 8 % low on bumps (**not on the safe side**) and 24 % high in a hollow on a real line ([theory](../theory/electric-field.md#the-plane-against-the-tiled-floor)) |
| **tiles: profiles and points** (P) | m | 2 | 1–8 | the floor's fine tiles around a profile: finer, closer to the terrain (4 m to 2 m moved the profiles 1–3 %); 1 m about 8 times as long ([theory](../theory/electric-field.md#the-tiled-floor-default)) |
| **tiles: cuts** (C) | m | 8 | 1–32 | the same for cuts: 8 m within 2.8 % of the largest value on even ground (16 m: 8.3 %, 4 m: 0.16 %) |
| **tiles: volumes** (V) | m | 8 | 2 (or what fits the memory)–32 | the same for volumes; 4 m some 20 times as long as 8 m; the tile cannot be set below what fits the memory |
| **reaching** (V) | m | 100 | 20–1000 | how far the volume's floor reaches beyond the box |
| **fitted over ±** (plane only) | m | 10 | 0.5–500 | the plane's slope: short follows the ground right under the point (a bank, a ditch), long the slope at large |
| **Structures' steel**: **earthed (on the tiled floor)** | — | off | greyed on the plane | the members at earth potential: the field lower near the structures, higher at the steel; structures of detail level 1 left out (counted); longer floors, said beside it ([theory](../theory/electric-field.md#the-structures-steel-optional)) |
| **Wire pieces**: **as solved** / **at most** | m | as solved (1 m when chosen) | 0.1–50 | shorter pieces placed on the curve: the field changes by about the wire's offset over the distance to it (millimetres); the time in proportion to the pieces ([theory](../theory/electric-field.md#the-pieces)) |

**The ground.** The plane under each point sees only the slope under it;
the tiled floor follows the terrain around:

![Left: in a hollow, the plane fitted under the point and the charge's image in it; the hollow's sides are not seen. Right: the tiled floor follows the terrain and carries induced charges](../images/theory/e-ground-models.svg)

![In plan: fine tiles near the profile, coarse tiles beyond. In elevation: the tiles on the terrain with induced charges, a structure's steel cut into pieces, all at zero potential](../images/theory/e-floor.svg)

**The stretches.** Each stretch at the charge per metre of the
cross-section at its middle, larger at mid-span where the wire hangs
lower:

![A span between two structures in stretches; each stretch at the charge per metre of the cross-section at its middle, larger in the middle of the span where the wire hangs lower](../images/theory/e-stretches.svg)

**The wire pieces.** The only error of a straight piece is how far the
wire curves away from it:

![A sagging wire and the chords between the solver's points, the sagitta between a chord and the wire; one piece cut into three, the new points on the curve](../images/theory/field-pieces.svg)

**A bundle** (no setting): for the field away from the wires a bundle is
one equivalent wire at its centre — the charges come out the same; 1 m
from the bundle the field differs by about 1 %, at the ground by far
less. The field at the subconductors' surface is the surface gradient's
own calculation ([theory](../theory/electric-field.md#a-bundle-as-one-equivalent-wire)).

![Left: four subconductors on a circle of radius R, s apart; right: the one equivalent wire of radius r_eq at the centre carrying the bundle's whole charge; away from the bundle the two give the same field, at the subconductors' surface they do not](../images/fields/fields-bundle.svg)

### 5 Views and levels

On the volumes and cuts pages.

| Control | Unit | Default | Range | What it does — what changes in the result |
|---|---|---|---|---|
| **Levels drawn [kV/m]**: tick, value, colour, **×** | kV/m | 1 and 5 kV/m drawn, 10 kV/m listed not drawn | 0.001–1000 | the isolines (cuts) and surfaces (volumes) drawn; display only, none is a limit; more levels, a little more time ([theory](../theory/electric-field.md#the-views-and-their-levels)) |
| **+ level**, **+ the limit (x kV/m)** | — | — | — | adds a level; adds the limit as a level |
| **colour the cuts by band** (C) | — | on | — | a cut's cells in the colour of the highest level at or below their value |
| **Cross-sections**: **also in any cross-section panel I open, every** (C) | m | off (1 m when ticked) | 0.05–10 | after a run, the field in the plane of every cross-section panel opened, from the run's charges (a cut of ±50 m by 70 m); some seconds per panel, said beside it |

![Three ways to see the field: a profile, a row of points at a height above the ground with the field plotted along it; a cut, a grid of points in a vertical plane with isolines; a volume, a lattice in a box with surfaces around the wires](../images/theory/field-views.svg)

### The footer: Run and Stop

Beside **Run**, one line says what Run will compute on the page shown and
about how long (the floors counted): *Run: 2D profiles, 4 profile(s),
from the 3D model — about 20 s*; when Run is greyed out, why. While it
runs: the step, which floor is being solved, a bar, the time left;
**Stop** ends the run.

## The results, column by column

![The Results tab after a run of the 2D profiles page: the red verdict with how many places are over the limit and the worst, the notes under their closed headings, the list of the profiles with their largest field and Show plot, the one over the limit in red, the header with the weather case and the method, the charges per wire folded, a profile plotted](../images/fields/electric-field-results.png)

- **The verdict** (with a limit given), first: red *n of m places over the
  limit*, with the worst and by how much, or green *All m places within
  the limit*. Compared are the largest value of each profile, each given
  point, and each cut at the height above the ground of 2 Scope; larger
  than the limit is over it, exactly at it holds. A volume is drawn, not
  compared. Where wires are missing from the field, an output was not
  computed or only volumes were, the line says **NOT ALL CHECKED** and is
  never green. Without a limit there is no verdict.
- **The notes** under it: *Limits exceeded* names the places over the
  limit, the worst first; then what was not checked or is not on the safe
  side, among it that **a span is compared only at the places computed**
  (one station per profile or cut, at its points): profiles, cuts and
  points where the ground rises, on a balcony or beside another line, a
  smaller step and a margin on the limit make up for it. Then what was
  assumed, the voltages used, the structures' steel taken or left out, DC
  systems left out.
- **The list** of everything computed: **3D** (a tick, for what can be
  drawn in the 3D view: drawn or not), **Kind** (*Profile*, *Cut*,
  *Volume*), **Where** (the span and the station, m from its first
  structure), **Largest** (kV/m), **Note** (a profile: where the largest
  value lies, *at x m from the axis*), and **Show plot** (a profile),
  **Open cut** (a cross-section panel on the very plane computed) or
  **Show in 3D** (a volume). With a limit a cut's *Largest* is the
  value compared, at the height of 2 Scope above the ground (beside the
  wires a field is over any limit); its note gives the largest at the
  wires and from which height above the ground it is over the limit. **A
  row over the limit is red** and says *over the limit by …*.
- **Save in the library of performed checks as** [a name] and **Save in
  Performed checks**: keeps the run with its inputs.
- **The header**, with **Export CSV…** beside it (every point, last
  [whether it holds](analyses.md#field-status)): *In
  "case"*, the weather case; the method with the ground the run took —
  *3D (the wires as solved, over a tiled conducting floor on the
  terrain)*, *3D (the wires as solved, their images in a plane under
  each point)* or *2D (infinite line charges over level ground)*; the
  height above the ground; the limit. A 2D-only run says its assumptions
  above the results.
- **Charges per wire** (folded): *section*, *span*, *kV to earth* (the
  phase's voltage to earth), *nC/m* (its charge per metre, the span's
  mean cross-section), *Hz*.
- **Profile** (a list: which profile is plotted) and its plot: E
  (kV/m) against the distance from the axis (m, right of the axis
  positive), the limit dashed.
- **Profiles** (a click on a span shows that profile in the plot):
  *span*, *station m* (from the span's first structure),
  *max kV/m* (the largest E on the profile), *at m* (where: to the right
  of the axis, looking along the line), *margin kV/m* (limit − max; the
  value and its margin red over the limit).
- **Points**: *name*, *x m*, *y m*, *z m* (elevation), *height m* (above
  the ground), *E kV/m*, *margin kV/m*.
- **The views**: per cut and volume how far its drawings lie off their
  levels (measured after the run).
- **Conductor surface gradient, 2D** (the gradient ticked): *span*,
  *station m*, *where* (*lowest*: the lowest phase's lowest point;
  *start*, *end*: at the structures; *given*: the station asked),
  *section*, *circuit* (*earth wire*: at earth potential), *phase*, *n*
  (subconductors), *avg max kV/cm* (the mean over the subconductors of
  each one's largest surface gradient — what corona noise formulas take),
  *max kV/cm* (the largest of any subconductor), *Markt–Mengele* (the
  average maximum from the bundle's charge over the same level ground, a
  cross-check); its own
  **Export CSV…** (per subconductor). A cross-section whose wires lie in the
  ground has no value: its row says **NOT CHECKED** and why. What is assumed
  for the gradient stands with the field's notes above the outputs.
- The results are marked out of date when the line or the ground
  changes. Drawn on the layer **Electric field (isolines, surfaces)**
  while the window is open.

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

## What is conservative and what is not

From the theory's [choices](../theory/electric-field.md#the-choices-and-why)
and [what is left out](../theory/electric-field.md#what-is-left-out);
each **not on the safe side** says what is left out, why it can be
unsafe and what makes it safe:

- **A wire without a solution** (a section or a jumper that cannot be
  solved in the weather case): **NOT ON THE SAFE SIDE**, said first in the
  results, above the outputs, and in a saved run's summary (since
  2026-12-17; before, a small grey note). It names the sections, the nearest
  to the places computed first, each with its route, how far it is in plan
  and why it has no solution. What is left out: these wires; why it can be
  unsafe: near them the field is larger than the values shown, which can be
  far too low; what makes it safe: a solution for them (correct what is said
  of each, or take a weather case they are solved in), then run again.
  Every wire that has a solution is in the field, whatever routes are
  [worked on](working-on.md#the-calculations).
- **A wire at or below the ground** (marked since 2027-01-01; before, a plain
  note, and only by the wire's mean height in its span): **NOT ALL CHECKED**,
  each wire once. What is left out: its charge, in the span's stretches or the
  2D profile where it lies in the ground; why it can be unsafe: the field near
  it is too low; what makes it safe: the wire clear of the ground, or a terrain
  surface that is right there.
- **A wire type that is not in the wire library, a jumper at no section's
  end** (marked since 2027-01-01; before, the first was not said at all in the
  fields and the second was a grey note): their charge is missing
  and the field near them too low. Safe: the type in the library, the jumper
  joined to a section's end.
- **Routes with parameters of their own**: the field is computed again
  under each set of the routes and the largest kept per span, cut and
  volume; where routes of different electrical settings both reach a span,
  or a section is solved together with one of another route's set, the
  result says **NOT ON THE SAFE SIDE** with what is left out ([Parameters
  per route](route-parameters.md#which-parameters-a-section-takes)).

- **What the solve of the wires leaves out** (since 2026-12-25; before, not
  said): below the wires the field is the larger the lower they hang, and
  beside the line the further the wind blows them out. Each that applies to
  the weather case is said once, **NOT ON THE SAFE SIDE**, with what is left
  out, why the field can be larger than shown and what makes it safe: the
  structures rigid (always), a bimetallic model whose hot sag is not the
  largest, a local wind or ice factor below 1, a string without a weight or a
  wind area where it lets the wires hang lower or swing further, wires computed
  before their creep, and the clamps on strings whose jumpers' loads are
  estimated (since 2026-12-28; near them the field was up to 2 % larger in a
  trial, 8 % on a slack span). The gradient at the
  wires says the same but for the wind, which does not matter to it ([theory](../theory/electric-field.md#what-is-left-out)).
- **The nominal voltage** (when neither a voltage for the run nor the
  system's highest operating voltage is given): **NOT ON THE SAFE SIDE**,
  said in the window and in the result with the circuits concerned — the
  field falls with the voltage, so it is too low wherever the line runs
  above its nominal; give the highest operating voltage with the system
  or for the run. The surface gradient the same.
- **No terrain at all** (since 2026-12-31; before, a plain note): the ground is
  taken straight between the structures' feet and level across, and the result says
  **NOT ON THE SAFE SIDE**. Why it can be unsafe: ground that rises between the
  feet, or beside the line, is nearer to the wires, and the field on it higher
  ([example](../theory/electric-field.md#where-the-ground-comes-from)); what makes
  it safe: a terrain surface that covers the spans and the profiles' width.
  The surface gradient the same, in the same note (since 2027-01-01). Where the
  straight ground passes over the wires, across a valley, there is no gradient:
  **NOT CHECKED**, each such cross-section named.
- **Ground that rises across the line** (the surface gradient, with a terrain;
  since 2027-01-01): each cross-section takes the ground level, at its height
  under the line. Where the real ground rises by 5° or more from there to under
  an outer phase, the result says **NOT ON THE SAFE SIDE** with how many
  cross-sections, the steepest place and its slope. What is left out: that this
  phase is nearer to the ground; why it can be unsafe: its gradient comes out
  too low ([how much](../theory/surface-gradient.md#what-the-ground-changes));
  what makes it safe: a margin for it. No value is changed. Where the ground
  falls away on both sides the wires are farther from it than taken, and
  nothing is said.
- **A terrain that ends beside the line** (since 2026-12-24): where the
  terrain has no ground at a place the field is computed at — beyond its
  edge, in a hole — the ground is taken straight between the structures'
  feet and level across, and the result says **NOT ON THE SAFE SIDE** with
  the number of such places. Why it can be unsafe: real ground higher than
  that is nearer to the wires and the field on it higher; what makes it
  safe: a terrain that covers the spans and the profiles' width.
  The floor's tiles round about reach further than most terrains; where
  they do, a plain note says how many.
- **A weather case with less than the largest sag**: not on the safe side
  under the line — the wires hang lower at the largest sag; choose its
  case (or *Wires by* calculation).
- **Profiles at the lowest point only**: not on the safe side on uneven
  ground — where the ground rises under the span it comes nearer the
  wires; add a profile there, a cut or a volume.
- **2D only, near a line angle or between differently arranged
  structures** (since 2027-01-01; before, not said in the results): a line
  angle of more than 5° within the profile's half width of the station, or a
  span whose two structures carry the wires differently (a wire's place
  relative to the others changes by more than 0.5 m), as the magnetic field
  looks for them. The result says **NOT ON THE SAFE SIDE**, one note for each
  of the two, with how many profiles and points and the worst place. What is
  left out: the wires' bend and how they come together or apart along the
  span; why it can be unsafe: the field comes out too low
  ([how much](../theory/electric-field.md#the-2d-model)); what makes it safe:
  the 3D model.
- **2D only, near wires that cross or run beside** (since 2027-01-01; before,
  not looked for): where wires of the line's other spans pass within 100 m of
  the profile's place or a given point, or within 30 m of the profile's ends,
  the result says **NOT ON THE SAFE SIDE** with how many places and the nearest.
  What is left out: those wires; why it can be unsafe: the field comes out too
  low, on examples by up to 73 % under a crossing and 5 % at 50 m from it ([how
  much](../theory/electric-field.md#the-2d-model)); what makes it safe: the 3D
  model. Lines that are not in this file are not looked for.
- **2D only, on ground that rises across the line** (since 2027-01-01; before,
  not said in the results): where it rises by 5° or more from under the line to
  under an outer phase, the result says **NOT ON THE SAFE SIDE** with how many
  profiles and points, the steepest place and its slope. What is left out: the
  slope, the 2D method taking the ground level; why it can be unsafe: the field
  on the higher side comes out too low
  ([how much](../theory/electric-field.md#the-2d-model)); what makes it safe:
  the 3D model.
- **The plane under each point**: up to 8 % low on bumps (not on the safe
  side); the tiled floor follows the terrain.
- **The structures' steel off** (the default): on the safe side beside a
  structure, not at the steel — tick it where the field at the steel
  matters.
- **The structures' steel on, equipment on a structure** (since 2026-12-28;
  built, in active development, not approved yet): the boxes of the
  [equipment](structure-loads.md#equipment-fixed-to-the-structure) are not in
  the steel. The result says **NOT ON THE SAFE SIDE** and names the structures
  where one with equipment stands on a floor of the run: the field at the
  surface of a piece, and just beside it, is higher than computed. Do not take
  a value near a piece from the result; assess the field there apart.
- **Jumpers off**: not on the safe side near the structures — their field
  is missing there; keep them on.
- **Trees, buildings and people** are not modelled: on the safe side away
  from them, not at their tops (a roof terrace, a balcony) — assess those
  places apart or with a margin.
- **DC systems** are left out (said): compute their field apart.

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
3. **Run**. The results' notes, under [their
   headings](desktop-app.md#the-notes-of-a-result) since 2026-12-29, say the export, the lines solved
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

![Before: the same Electric field window without the export's lines — the red heading Not checked (1): in it, that the lines within 500 m are not pulled in](../images/user-guide/offline-neighbours-electric-before.png)

After:

![The Electric field window's Results on an offline working set's file: the profiles table, then the notes under their closed headings — red Not on the safe side (8), orange Warnings (1), which says that the other lines may be stale, and Notes (9), which name the export and the two other lines — and no Not checked any more](../images/user-guide/offline-neighbours-electric.png)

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
both fields at once, judged against the limit the same way (exit status
1: something over it): [Analyses › Electrical: electric
field](analyses.md#electrical-electric-field).
