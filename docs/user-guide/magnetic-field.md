# Magnetic field

*Built, in active development (not approved yet).* **Checks › Electrical ›
Magnetic field…** in OHL-Design. This page explains the window for a line
designer: what it answers, how it works, its three pages — **3D
volumes**, **2D profiles**, **2D cuts** — and then **every control in the
window's order**, with its unit, default, range, what it does and what
changes in the result, drawn where it is geometric; then the results
column by column and what is and is not on the safe side. The
calculation in detail, with its sources and its validation: [theory ›
Magnetic field](../theory/magnetic-field.md) (each setting below links to
its section there). The command line, the plugins that place cuts at
buildings and the plan templates: [Analyses › Electrical: magnetic
field](analyses.md#electrical-magnetic-field).

## What it answers

**How strong is the magnetic field of the line's currents around the
line — across a span, in a vertical cut at a house, in the space around
the wires — and where does it pass a level or a limit you give?** The
field is the magnetic flux density *B* in µT, the rms of the vector, from
the wires where they hang in a weather case.

![The 3D view of the example line's first span with the magnetic field's 1 µT surface around its wires, circuit Example 1 at 800 A and the branch at 400 A, as the Magnetic field window draws it](../images/user-guide/magnetic-field-3d.png)

*The 1 µT surface around the wires of one span, drawn by the window in
the 3D view.*

**No limit is built in.** Which current, which places and which limit an
ordinance asks for are yours to give (or come from a plugin's parameter
file); the window computes the field and, when you give a limit, the
margin to it.

## How it works, step by step

### 1. The wires in a weather case

The line is solved in the weather case you choose, each section by its
own calculation unless you choose another (**Wires by**: e.g. *Max sag*,
the lowest wires and so the highest field at the ground). Each electrical
system, and the earth wires, may take a case of its own: the conductors
at their load's temperature, the earth wires at the air's.

### 2. The currents

Each circuit carries a current (A, rms, each phase), by default its
system's **operating current** from Project › Sections › Electrical
systems. The three phases are balanced at their system's phase angles
(L1 0°, L2 −120°, L3 +120°), unless you give each phase its own current
and angle.

![Left: the three phase currents as phasors at 0, −120 and +120 degrees. Middle: at a point every wire adds its field per component as a phasor; B is the rms of the vector. Right: the field vector traces an ellipse over a cycle; its semi-major axis is B_max](../images/theory/m-phasors.svg)

*The phase currents as phasors; at a point every wire adds its field; B
is the rms of the vector, B max the largest over a cycle.*

### 3. The earth wires and the jumpers

If you tick it, the earth wires carry the currents the phases induce in
them, led into the ground at every structure through its earthing
resistance. The jumpers at the structures carry their phase's current.

### 4. The field at every point: two methods

**From the 3D model** (volumes, cuts, profiles): every wire is cut into
straight pieces (as solved: 64 per span), a bundle subconductor by
subconductor. At every point asked, every piece adds its field, exactly
(Biot–Savart in closed form). For cuts and volumes, only the wires within
a distance of the cut or volume are taken (2 000 m by default); each run
says how much the wires left out change the field.

**2D only** (profiles): every wire is an infinitely long, straight
conductor parallel to the others, at the height where it crosses the
profile — the classic cross-section formula. No sag along the span, no
line angle, no jumpers, no structures.

![A straight piece from a to b carrying the current I and a point p beside it: the direction u, the perpendicular d of length rho, the vectors r_a and r_b and the angles alpha_1 and alpha_2; the field at p perpendicular to the plane of the piece and p](../images/theory/bs-segment.svg)

*The field of one straight piece, exact in closed form.*

### 5. The results and the drawings

Every value at a point is computed in full; only the lines and surfaces
drawn between the points are interpolated. Each run measures how far its
drawings lie off their levels and says so.

![Left, a cross-section: the profile's row of points at a height above the ground, the cut's grid up to some metres over the highest wire; right, in plan: the profile at the span's lowest point, a cut at a station, the volume's box](../images/fields/fields-where.svg)

*Where the field is computed: a profile's row of points, a cut's grid,
a volume's box.*

## The window

The Setup opens with three tabs after **Make** — **3D volumes**, **2D
profiles**, **2D cuts** (decided 2026-11-12) — each a page with only the
settings its output needs, in the same numbered sections: **1 What it
computes** (with its drawing), **2 Scope**, **3 What and where**, **4
Model** (folded), **5 Views and levels** (volumes and cuts; a profile's
plot draws the limit itself). **Run computes the page shown.** The
inputs shared by the pages — the weather case, the currents, the limit,
the levels — are one set of values: change them on one page and the
others show the same.

The window's inputs are kept in the project for the line worked on: it
opens as it was left, on the page it was left on, for every user of the
project (a project kept before the pages opens on the page that made what
it asked). A case or span no longer in the line falls back to the default.
Each section heading's **user guide ↗** opens its page's part below
([3D volumes](#3d-volumes), [2D profiles](#2d-profiles), [2D
cuts](#2d-cuts)). A setting keeps its label (units in brackets), its
value and at most one short line — its count and its time —; what it does
is said on hover and behind its **(?)**. Warnings, what is not on the
safe side and why Run is greyed stay in view.

![The Magnetic field window's Setup on the 2D profiles page: the Make tabs, 1 What it computes with its drawing, 2 Scope with the weather case, Wires by, Ground from, the currents per circuit (Example 1 at 800 A, the branch at 400 A) and the limit, 3 What and where with the method and the span table](../images/fields/magnetic-field-2d-profiles-setup.png)

*The 2D profiles page, top: 1 What it computes, 2 Scope, the start of
3 What and where.*

![The lower part of the 2D profiles page: the profiles' place and size, and 4 Model opened with the earth wires, the jumpers and the wire pieces](../images/fields/magnetic-field-2d-profiles-bottom.png)

*The 2D profiles page, bottom: the profiles' rows and 4 Model opened.*

![The 2D cuts page: the span table with its + station buttons, the cut size, 4 Model opened with the earth wires, jumpers, wire pieces and the wires modelled within 2000 m, and 5 Views and levels with the levels drawn, colour the cuts by band and the cross-sections](../images/fields/magnetic-field-2d-cuts-bottom.png)

*The 2D cuts page, bottom: the cut size, 4 Model opened, 5 Views and
levels.*

![The 3D volumes page: the span table with its Volume column, the volume size, 4 Model folded and 5 Views and levels](../images/fields/magnetic-field-3d-volumes-bottom.png)

*The 3D volumes page, bottom: the volume size and the levels.*

## 3D volumes

**What it gives:** the surfaces of the levels (1 and 10 µT by default)
around the wires over each run of spans with **Volume** ticked, drawn
translucent in the 3D view (**Show in 3D**); the largest value in each
volume.

**How it works:** from the 3D model only. A coarse lattice first (4 steps
apart), then the fine one only where a level passes, near the wires and
wherever a surface goes on; every lattice point is computed in full, only
the surface between the points is interpolated. Spans with Volume ticked
that follow each other make one volume (no seam at the structures).

**Its controls, in the window's order:** [Make](#make-the-three-pages) ·
[2 Scope](#2-scope): weather case, Wires by, Per electrical system,
Ground from, currents, earth wire currents typed, limit · [3 What and
where](#3-what-and-where): the span table's **Volume** column, [Volume
size](#volume-size) · [4 Model](#4-model): earth wires, jumpers, wire
pieces, modelled: wires within · [5 Views and
levels](#5-views-and-levels): levels drawn · [Run](#the-footer-run-and-stop).

## 2D profiles

**What it gives:** B across each span ticked, at a height above the
ground, plotted against the distance from the axis and listed (the
largest value, where the limit is passed); and B at the points of a CSV
file (e.g. places of sensitive use).

**How it works:** a row of points square to the span's axis, at the
span's lowest point by default, computed by the method chosen.

### The methods compared

| | From the 3D model (default) | 2D only |
|---|---|---|
| Assumes | the wires as solved: sag, line angles, the line's ends, jumpers, the earth wires' network | infinitely long, straight, parallel conductors at the height where each wire crosses the profile; no sag along the span, no angle, no jumpers, no structures |
| Enough when | always (the reference) | long straight spans away from structures, angles and crossings; at the lowest point it is **on the safe side** against 3D on sagging spans; at the span's mean height it is **not** |
| Not valid | — | near a line angle over 5°, near wires that cross or run beside (of the line's other spans: 100 m, and 30 m past the profile's ends), or on a span between differently arranged structures (warned per profile, and once for the profiles, given points and grids together) |
| Time | seconds per profile (every piece of the whole line at every point; said beside it) | a moment |
| Its settings | earth wires, jumpers, wire pieces | earth wires, *wires at the span's mean height* |

The 2D-only method's assumptions are said under its choice and above its
results.

**Its controls, in the window's order:** [Make](#make-the-three-pages) ·
[2 Scope](#2-scope): weather case, Wires by, Per electrical system,
Ground from, currents, earth wire currents typed, limit, **Points from
CSV…** · [3 What and where](#3-what-and-where): method, *wires at the
span's mean height* (2D only), the span table's **Profile** column,
[Profiles, Across](#profiles-and-across) · [4 Model](#4-model): earth
wires, jumpers, wire pieces · [Run](#the-footer-run-and-stop).

## 2D cuts

**What it gives:** the isolines of the levels in vertical planes across
the line at the stations asked in the span table (*+ station*: mid-span,
lowest point or a distance from its first structure), with **Open cut**
showing each on the wires; and the cuts and places handed over by the
**Buildings** window.

**How it works:** a lattice of points in the vertical plane at the
alignment station, perpendicular to the alignment (at an angle point
along the bisector), exactly where a cross-section panel opened at that
station lies; from the lowest ground up to a reach over the highest wire.

![In plan: an alignment with an angle point; a cut at a station perpendicular to the alignment, a cut at the angle point along the bisector, a profile square to its span's axis](../images/theory/field-cut-plane.svg)

*Where a cut lies: perpendicular to the alignment, along the bisector at
an angle point.*

| | From the 3D model | 2D only |
|---|---|---|
| Assumes | the wires as solved within the distance modelled, at every point of the cut | — |
| Enough when | always | **not available yet**: the engine computes cuts from the 3D model only (shown greyed in the window) |
| Time | said beside the cuts' sizes (points per cut × wires taken) | — |

**Its controls, in the window's order:** [Make](#make-the-three-pages) ·
[2 Scope](#2-scope): weather case, Wires by, Per electrical system,
Ground from, currents, earth wire currents typed, limit, **Buildings** ·
[3 What and where](#3-what-and-where): method, the span table's **2D
cuts at** column, [Cut size](#cut-size) · [4 Model](#4-model): earth
wires, jumpers, wire pieces, modelled: wires within · [5 Views and
levels](#5-views-and-levels): levels drawn, colour the cuts by band,
cross-sections · [Run](#the-footer-run-and-stop).

## Every setting in the window's order

Every control of the three pages, top to bottom. *Page* says where it
shows: V 3D volumes, P 2D profiles, C 2D cuts. The theory section of
each is linked in its row.

### Make: the three pages

| Control | Page | Default | What it does — what changes in the result |
|---|---|---|---|
| **Make** › **3D volumes** / **2D profiles** / **2D cuts** | all | 2D profiles (a new window; then the page kept) | the page shown and what **Run** computes: the volumes, the profiles and points, or the cuts |
| **1 What it computes** | all | — | one line and a drawing of the page's output (the profile with its width, step and height as set; the cut's grid at its step; Biot–Savart for a piece); nothing to set |

### 2 Scope

| Control | Unit | Default | Range | What it does — what changes in the result |
|---|---|---|---|---|
| **Weather case** | — | the case shown in the views when the window opens; then the one kept | the project's cases | the line solved in it; only the wires' places enter: more sag, lower wires, a higher field under the line ([theory](../theory/magnetic-field.md#the-weather-case-and-the-wires-height)). A case not solved yet is solved for the run |
| **Wires by** (?) | — | each section's own calculation | the calculations (e.g. *Max sag*) | the case solved with that calculation for the run: where each wire hangs |
| **Per electrical system** (folded: *as above*) | — | as above | per system and for the earth wires: a case and a calculation | a system's wires where they hang in a case of their own (e.g. the conductors at their load's temperature, the earth wires at the air's); each case and calculation solved once |
| **Ground from** | — | the surface of the checks | the surface of the checks; a terrain surface (TIN layer); the survey's ground points (*no terrain surface in the project*, *no survey point cloud* when there is none) | the ground the profiles' height and the cuts' and volumes' bottom stand on ([theory](../theory/magnetic-field.md#where)); without any, straight between the structures' feet and level across |
| … **within [m] of the spans** (the survey's points) | m | 250 | 20–2000 | the survey's ground points taken, made into a surface for the run |
| **Other lines' current** (only on an offline working set's file) | A, rms per phase | empty: 0 A, said NOT ON THE SAFE SIDE | — | the current of the export's other lines whose circuits have none of their own ([below](#other-lines-on-an-offline-working-sets-file)) |
| **Currents**, per circuit (columns *circuit*, *system*, *given*, *current*, *load flow*): **given** | — | *the circuit* | *the circuit*; *at its end points*; *per phase* | how the circuit's current is given ([below](#the-currents-and-the-load-flow); [theory](../theory/magnetic-field.md#currents)) |
| … **current** (*the circuit*) | A, rms, each phase | the system's operating current (*the line's*), else 0 A; **↺** brings it back | 0–100 000 | the field grows in proportion; balanced phases at the system's phase angles |
| … **at S**, **the rest** (*at its end points*) | A, into the line (out: negative) | in at the first end, *the rest* out at the last | −100 000–100 000 | each section's current follows by Kirchhoff's current law, branches included; one end may take *the rest*; a meshed circuit is refused |
| … per phase: current, angle (*per phase*) | A; ° | — | 0–100 000; −360–360 | each phase's own current and angle (along the line): an unbalanced circuit; *net current x A at y°* below it ([theory](../theory/magnetic-field.md#balanced-input-and-the-net-current)) |
| … **load flow**: **along the line** / **against the line** | — | along the line | — | against: every phase turned by 180°; changes the field where circuits add or compensate ([theory](../theory/magnetic-field.md#the-phase-arrangement-and-the-load-flow)) |
| **Earth wire currents typed (n of m)** (folded): a tick per earth wire section, current, angle | A, rms; ° | none | 0–100 000; −360–360 | that earth wire carries the typed current in every span instead of a computed one; the others (when induced currents are on) are induced by the phases and by it; not together with *through the structures' earthing* (that network computes every earth wire's current: the run is refused) ([theory](../theory/magnetic-field.md#an-earth-wires-current-typed)) |
| **Limit [µT]**: **given** | µT | off (1 µT when ticked) | 0.001–10 000 | the margin (limit − B) at every point, red below zero, and the limit line's extent on every profile; **+ the limit** in 5 Views and levels draws it ([theory](../theory/magnetic-field.md#the-limit-the-margin-and-the-limit-line)) |
| **Points**: **Points from CSV…**, **Clear** (P) | — | none | a CSV with a header naming `x`, `y` and `z` (elevation) or `height` (above the ground), optionally `name` | the field at each point (e.g. places of sensitive use), listed with its margin |
| **Buildings** (C) | — | *none (Checks › Electrical › Buildings sets them up)* | a buildings preset; **Clear** | the cuts and places the Buildings window handed over, computed with the cuts |

**The weather case and the wires' height.** The field under the line
grows fast as the wires come down: computed in 2D for an invented double
circuit (1000 A per circuit) 1 m above level ground, 6.4 µT with the
lowest phase 15 m up, 10.0 µT at 12 m. Choose the case (or *Wires by*
calculation) of the largest sag at the governing current.

![Two plots against the lowest phase's height above the ground, 10 to 25 m: the largest electric field and the largest magnetic flux density 1 m above the ground, both falling steeply as the wires rise](../images/fields/fields-clearance.svg)

#### The currents and the load flow

*the circuit*: one current, balanced phases. *at its end points*: the
current in (or out) at each of the circuit's end structures; every
section's current follows. *per phase*: each phase's current and angle —
an unbalanced circuit leaves a **net current**, whose field falls off
only as 1/d and governs far from the line; balanced input holds none and
is said **NOT ON THE SAFE SIDE far from the line** in every result. In
the drawing 5 % more current in one phase of 1000 A governs beyond some
277 m.

![The magnetic flux density against the distance from a flat circuit, on logarithmic axes: the balanced circuit falls as one over d squared, the circuit with 5 percent more current in one phase follows it near the line and falls only as one over d beyond about 277 m](../images/fields/fields-net-current.svg)

Which phase hangs where is the line's (the sections' phases); on a double
circuit the fields add or partly cancel by the arrangement and by the
load flows: in the drawing, 30 m from the axis, 3.3 µT with the phases
alike and 1.2 µT reversed. Turning one circuit's *load flow* makes a
compensating arrangement add up; compute the directions that occur.

![Two plots across the line 1 m above the ground for an invented double circuit: left the magnetic flux density with the phases alike and reversed, lower away from the line when reversed; right the electric field alike, reversed, and reversed with the right circuit voltage-free](../images/fields/fields-phasing.svg)

**The limit, the margin and the limit line.** At every point the margin
is the limit minus B, and the results begin with how many places are over
the limit ([below](#the-results-column-by-column)); on every profile the
stretch at or above the limit
(the limit line's width at that height), *(beyond)* when it reaches past
the profile's end — widen the profile.

![A profile of a field across the line with a limit dashed: the margin at a point as the limit minus the value, and the stretch of the profile at or above the limit](../images/fields/fields-limit.svg)

Run is greyed out, with the reason, while there is no weather case, no
circuit carries a current, or the page has nothing to compute (no span
ticked, no cut asked, no volume ticked).

### 3 What and where

| Control | Unit | Default | Range | What it does — what changes in the result |
|---|---|---|---|---|
| **Method**: **from the 3D model** / **2D only** (P) | — | from the 3D model | — | see [the methods compared](#the-methods-compared); 2D only shows its assumptions in the warning colour under it ([theory](../theory/magnetic-field.md#the-2d-model)) |
| **wires at the span's mean height** (P, 2D only) | — | off | — | on: the line parameters' mean height, a lower field than under the lowest point — **not on the safe side** (keep it off to check a limit) |
| **Method** (C) | — | from the 3D model | *2D only* greyed: *not available yet: the field engines compute cuts from the 3D model only* | — |
| the span table: **filter**, **All**, **None**, **Invert** | — | the spans of each alignment ticked, the others not | — | the spans computed. Every span a row (*Span*, *Length*), the spans of each alignment first in station order; **press on a tick and drag across the rows** to flip them, shift-click ticks a range; the filter (e.g. `T2`), All, None and Invert act on the rows shown |
| … **Profile** column (P) | — | as above | — | the spans profiled |
| … **2D cuts at** column (C): **+ station** | — | none | *at mid-span*, *at its lowest point*, *[m] from* its first structure (0 to the span's length) | a cut at each place asked, shown as a chip (*mid ×*); × removes it. A span on no alignment can have no cut (said) |
| … **Volume** column (V) | — | none | — | the spans a volume covers; ticked spans that follow each other make one volume |
| **Profiles** (P) | — | at each ticked span's lowest point | *at each ticked span's lowest point*; *beside its structures* [m] *into the span*; *one span* (a span, *at its lowest point* or a place 0–1 along it) | where along the span each profile lies ([below](#profiles-and-across)) |
| … **beside its structures** | m | 10 | 1–500 | a profile this far into the span from each of its structures (a span not twice as long: its middle) |
| … **one span**: place along it | 0–1 | 0.5 (when *at its lowest point* is unticked) | 0–1 | the place from its first structure along the line |
| **Across ±** / **every** / **at … above the ground** (P) | m | ±100, every 1, at 1 | ±1–2000; 0.1–50; 0–200 | the profile's half width, its points' step and their height above the ground ([below](#profiles-and-across)) |
| **Cut size ±** / **every** / **up to … over the highest wire** (C) | m | ±100, every 1, up to 10 | ±5–500; 0.05–10; 0–100 | the cut's half width, its grid's step and how far it reaches over the highest wire; *No cut placed: why* in the warning colour when none can be ([below](#cut-size)) |
| **Volume size ±** / **every** (V) | m | ±100, every 2 | ±1–2000; 0.25–20 | the box's half width and the lattice's step ([below](#volume-size)) |

#### Profiles and across

*Profiles* says where along the span, *Across* the row of points: at the
span's **lowest point** (the lowest point of its lowest phase conductor;
on sloping ground off the middle, towards the lower structure), **beside
its structures** a distance into the span, or at a place in **one span**.
On uneven ground the wire's lowest point is not always where it is
nearest the ground: there the lowest point alone is **not on the safe
side** — add a profile where the ground rises (*one span* at that place),
a cut, or a volume ([theory](../theory/magnetic-field.md#the-profiles-place-along-the-span)).

![A span between two structures on sloping ground: its lowest point off the middle towards the lower structure, the profiles there by default, beside the structures a distance d into the span, a cut at mid-span, and the span's mean height above the lowest point](../images/fields/fields-stations.svg)

*at [m] above the ground*: higher points lie nearer the wires — in the
drawing the largest B is 6.4 µT at 1 m, 6.9 µT at 1.5 m and 7.4 µT at
2 m. *±* and *every*: wider reaches the low levels (the 1 µT isoline of a
real line lay 52 to 90 m from the axis, hence ±100 m); a finer step only
adds points ([theory](../theory/magnetic-field.md#the-profiles-height-above-the-ground)).

![Two plots across the line for an invented double circuit at 1 m, 1.5 m and 2 m above level ground: the electric field and the magnetic flux density, both higher under the line the higher the points](../images/fields/fields-height.svg)

#### Cut size

A grid in the vertical plane, ± the half width, from the lowest ground
under it up to the reach over the highest wire, every step; every point
computed (also under the ground: the drawing stops at it). A 1 m step
draws the 1 and 3 µT isolines within 0.03 %; close to the wires the
higher levels want a finer step; halving it takes four times the points
([theory](../theory/magnetic-field.md#cut-offs-and-grids-measured)).

![A double-circuit line in a vertical cut across it with a house beside it: the grid's points, the isolines of 3, 10 and 30 microtesla cut at the ground](../images/theory/field-cut.svg)

![Left: a coarse grid around a wire, the isoline drawn straight between its crossings, cutting the circle's corners; right: a fine grid following the circle](../images/theory/field-grid-step.svg)

#### Volume size

A lattice in a box over the run of spans ticked, ± the half width, from
the lowest ground up to some metres over the highest wire. A coarse
lattice first (4 steps apart), then the fine one where a level passes;
at 2 m the 1 µT surface lies within 0.05 % of its level and the 100 µT
one within 15 %, at 1 m within 0.01 % and 4 %; halving the step takes 4
to 8 times as long.

![A slice of a volume's lattice: the coarse points, the coarse cells computed fine because a level passes near their corners' values, because a wire is near, or because a surface crosses into them; the levels' surfaces around three wires](../images/theory/field-volume.svg)

### 4 Model

Folded: *Earth wires* (2D only), *Earth wires, jumpers, wire pieces*
(profiles from the 3D model) or *Earth wires, jumpers, wire pieces, the
wires modelled* (cuts and volumes). Each setting says its effect and its
time beside it.

| Control | Unit | Default | Range | What it does — what changes in the result |
|---|---|---|---|---|
| **Earth wires**: **carry the currents the phases induce** | — | off | — | on: the earth wires carry the currents the phases induce in them — may raise the field as well as lower it (run both when it matters); a network solve ([theory](../theory/magnetic-field.md#earth-wire-currents)) |
| … **through the structures' earthing** (when the above is on) | — | on | — | on: the earth wires as a network over the line, each structure leading current into the ground through its earthing resistance (Structures table, earthing Ω; else the line's; else 10 Ω, said); off: infinitely long earth wires earthed everywhere (far larger currents on a short line) |
| **Jumpers**: **carry their phase's current** (3D) | — | on | — | a jumper between two section ends of one phase carries that phase's current; off: left out, **not on the safe side** near the structures (9–10 % less beside a jumpered structure in a test: keep them on) ([theory](../theory/magnetic-field.md#the-jumpers)) |
| **Wire pieces**: **as solved** / **at most** (3D) | m | as solved (64 per span; 1 m when chosen) | 0.1–50 | shorter pieces placed on the curve: the field changes by about the wire's offset over the distance to it (a few hundredths of a per cent at 10 m); the time in proportion to the pieces ([theory](../theory/magnetic-field.md#the-pieces)) |
| **Modelled**: **wires within … of a cut or volume** (C, V) | m | 2 000 | 50–100 000 | only the wires within this distance are summed: larger, closer to the whole line's field (longer than the line: every wire); each run says what the wires left out change (on a 28 km line 2 km: within 0.03 %) ([theory](../theory/magnetic-field.md#the-modelled-length)) |

![Four structures and three spans: the earth wire bonded at every structure, each structure leading current into the ground through its earthing resistance; in each span the earth wire current driven by the phases](../images/theory/m-earth-network.svg)

*Through the structures' earthing: the earth wires as a network over the
line.*

![A sagging wire and the chords between the solver's points, the sagitta between a chord and the wire; one piece cut into three, the new points on the curve](../images/theory/field-pieces.svg)

*The wire pieces: the only error of a piece is how far the wire curves
away from it.*

![In plan, five spans and a cut across the middle one; the wires within d of the cut summed, those beyond left out](../images/theory/field-cutoff.svg)

*The wires modelled: those within the distance of a cut or volume.*

**A bundle** (no setting): each subconductor is a wire of its own,
carrying an equal share of the bundle's current. Away from the bundle
this is the same as one wire at its centre; near it the subconductors
count.

### 5 Views and levels

On the volumes and cuts pages.

| Control | Unit | Default | Range | What it does — what changes in the result |
|---|---|---|---|---|
| **Levels drawn [µT]**: tick, value, colour, **×** | µT | 1 and 10 µT drawn, 100 µT listed not drawn | 0.001–100 000 | the isolines (cuts) and surfaces (volumes) drawn; display only, none is a limit; more levels, a little more time ([theory](../theory/magnetic-field.md#the-views-and-their-levels)) |
| **+ level**, **+ the limit (x µT)** | — | — | — | adds a level; adds the limit as a level |
| **colour the cuts by band** (C) | — | on | — | a cut's cells in the colour of the highest level at or below their value |
| **Cross-sections**: **also in any cross-section panel I open, every** (C) | m | off (1 m when ticked) | 0.05–10 | after a run, the field in the plane of every cross-section panel opened, from the run's wires (a cut of ±50 m by 70 m); some seconds per panel, said beside it |

![Three ways to see the field: a profile, a row of points at a height above the ground with the field plotted along it; a cut, a grid of points in a vertical plane with isolines; a volume, a lattice in a box with surfaces around the wires](../images/theory/field-views.svg)

### The footer: Run and Stop

Beside **Run**, one line says what Run will compute on the page shown
and about how long: *Run: 2D cuts, 3 cut(s), from the 3D model — about
4 s*; the times come from the last run's speed, else from a short
measurement on this computer. When Run is greyed out, the footer says
why. While it runs: the step, a bar, the time gone and left; **Stop**
ends the run.

## The results, column by column

![The Results tab after a run of the 2D profiles page, scrolled to the plot: the list of the profiles, each over the limit in red with by how much, the currents used (Example 1 at 800 A, the branch at 400 A), the profile plotted with the limit dashed, the table of the profiles with their margins](../images/fields/magnetic-field-results-plot.png)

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
  assumed (the balanced currents far from the line among what is not on the
  safe side).
- **The list** of everything computed: **3D** (a tick, for what can be
  drawn in the 3D view: drawn or not), **Kind** (*Profile*, *Cut*,
  *Volume*, *From above* — a horizontal grid, which the window no longer
  asks), **Where** (the span and the station), **Largest** (µT), **Note**
  (a profile: where the largest value lies, *at x m from the axis*), and
  **Show plot**, **Open cut** (a cross-section panel on the very plane
  computed) or **Show in 3D**. With a limit a cut's *Largest* is the
  value compared, at the height of 2 Scope above the ground (beside the
  wires a field is over any limit); its note gives the largest at the
  wires and from which height above the ground it is over the limit. **A
  row over the limit is red** and says *over the limit by …*.
- **Save in the library of performed checks as** [a name] and **Save in
  Performed checks**: keeps the run with its inputs.
- **The header**, with **Export CSV…** beside it (every point, last
  [whether it holds](analyses.md#field-status)): *In
  "case"; 3D (the wires as solved: sag, line angles, finite lengths)* or
  the 2D model; the height above the ground; the limit.
- **The currents used**: per circuit *circuit C: x A, f Hz, along the
  line* (or *against*; per phase: the largest, each phase and the net
  current in the notes); with the earth wires on, *earth wire S T1–T2: x
  A at y°* per span and *structure T: x A at y° into the ground through
  R Ω* (*(assumed)*: the 10 Ω).
- **Profile** (a list: which profile is plotted) and its plot: B (µT)
  against the distance from the axis (m, right of the axis positive),
  the largest over the cycle as a thinner line under it, the limit
  dashed.
- **Profiles** (a click on a span shows that profile in the plot):
  *span*, *station m* (from the span's first structure),
  *along the line m* (from the line's first structure, the spans' lengths
  summed), *max µT* (the largest B), *at m* (where: to the right of the
  axis, looking along the line), *margin µT* (limit − max; the value and
  its margin red over the limit), *limit line m* (from … to, m from the
  axis, where B is at or above the limit; *(beyond)*: past the profile's
  end; *below the limit*), and **⚠ n** (warnings: 2D near an angle or a
  change of arrangement, the line too short for five times the reach —
  on hover, and under the table for the profile shown).
- **Points**: *name*, *x m*, *y m*, *z m* (elevation), *height m* (above
  the ground), *B µT*, *largest µT* (the largest over the cycle),
  *margin µT*.
- **The views**: per cut and volume how far its drawings lie off their
  levels, and what the wires left out change (both measured after the
  run).
- The results are marked out of date when the line or the
  ground changes. The views are drawn on the layer **Magnetic field
  (isolines, surfaces)** while the window is open.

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

## Other lines on an offline working set's file

*Built 2026-11-24, in active development, not approved yet.* On an
**offline working set's file**, Run adds the field of the export's
**other lines whose wires come within 500 m** of the spans computed (the
network's field distance): each solved in the run's weather case with
its own line's settings and wires, its field **added by size** at every
profile point, given point and cut — the network's own selection and
sources (`ohl_server::offline_checks::field_neighbours`), so on the
working set's spans the same field as the network's check on the same
file (step 2 of the Offline working set window; tested).

1. In the inputs, **Other lines' current** gives the current of the other
   lines' circuits that have no operating current of their own (empty:
   0 A, said NOT ON THE SAFE SIDE for them: their field is then missing,
   so the real field can be higher — give a current here).
2. Tick the spans as usual. The other lines are taken within 500 m of
   the **sections** of the spans computed: spans of the read-only parts
   around your working set reach beyond what the export holds — said
   **NOT ALL CHECKED**; tick your working set's spans for a complete
   result.
3. **Run**. The results' notes, under [their
   headings](desktop-app.md#the-notes-of-a-result) since 2026-12-29, say the export, the lines added
   (their sections), that they **may be stale** (orange; red when the
   export was stale already) and anything NOT ALL CHECKED (red).

Before (the same window without the export's lines, as on a working
set's replica): NOT ALL CHECKED, the lines near not pulled in.

![Before: the same Magnetic field window without the export's lines — the red heading Not checked (1): in it, that the lines within 500 m are not pulled in](../images/user-guide/offline-neighbours-magnetic-before.png)

After:

![The Magnetic field window's Results on an offline working set's file: the profiles table, the circuits at 600 A, then the notes under their closed headings — red Not on the safe side (5), orange Warnings (1), which says that the other lines may be stale, and Notes (6), which name the export and the two other lines — and no Not checked any more](../images/user-guide/offline-neighbours-magnetic.png)

**Conservative**: the other lines' fields are added by size (their phase
angles to this line's are not known). **Not on the safe side** (said,
each because a field is missing, so the real field can be higher): the
wires farther than 500 m from the spans computed are left out (the
network's field check takes a larger field distance); a given point far
from those spans may lie nearer another line (compute a span near it too,
else check it by hand); a circuit of another line without a current
takes 0 A (give *Other lines' current*). **NOT ALL CHECKED** (red):
the volumes' surfaces are this line's field alone (the other lines are
added to the profiles, the given points and the cuts); a reach beyond
the export; neighbours left out of the export; a neighbour that does not
solve.

## What is conservative and what is not

From the theory's [choices](../theory/magnetic-field.md#the-choices-and-why)
and [what is left out](../theory/magnetic-field.md#what-is-left-out);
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

  ![The Magnetic field window's results with route main worked on: above the outputs, small and in red, the line Wires are missing from the field, which a click opens to the whole text: which sections, how far they are from the places computed and why they have no solution, what is left out, why it can be unsafe and what makes it safe](../images/user-guide/field-missing-wire.png)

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
  estimated (since 2026-12-28; near them the field was up to 0.3 % larger in a
  trial, 8 % on a slack span) ([theory](../theory/magnetic-field.md#what-is-left-out)).
- **Balanced currents** (the default) hold no net current: the result
  says **NOT ON THE SAFE SIDE far from the line** — a net current's field
  falls off only as 1/d and governs there. Give the currents per phase
  with the unbalance to assume to include one.
- **No terrain at all** (since 2026-12-31; before, a plain note): the ground is
  taken straight between the structures' feet and level across, and the result says
  **NOT ON THE SAFE SIDE**. Why it can be unsafe: ground that rises between the
  feet, or beside the line, is nearer to the wires, and the field on it higher
  ([example](../theory/electric-field.md#where-the-ground-comes-from)); what makes
  it safe: a terrain surface that covers the spans and the profiles' width.
- **A terrain that ends beside the line** (since 2026-12-24): where the
  terrain has no ground at a place the field is computed at — beyond its
  edge, in a hole — the ground is taken straight between the structures'
  feet and level across, and the result says **NOT ON THE SAFE SIDE** with
  the number of such places. Why it can be unsafe: real ground higher than
  that is nearer to the wires and the field on it higher; what makes it
  safe: a terrain that covers the spans and the profiles' width.
- **A weather case with less than the largest sag** at the governing
  current: not on the safe side under the line — the wires hang lower
  then; choose its case (or *Wires by* calculation).
- **Profiles at the lowest point only**: not on the safe side on uneven
  ground — where the ground rises under the span it comes nearer the
  wires; add a profile there, a cut or a volume.
- **2D only** at the wires' place under the lowest point is on the safe
  side against 3D on sagging spans; at the span's mean height it is not
  (the wires hang lower than modelled: keep it off); near a line angle or a
  structure it is not valid (warned: use the 3D model).
- **2D only, near wires that cross or run beside** (since 2027-01-01; before,
  not looked for): where wires of the line's other spans pass within 100 m of
  the profile's place or a given point, or within 30 m of the profile's ends,
  the result says **NOT ON THE SAFE SIDE** with how many places and the nearest.
  What is left out: those wires; why it can be unsafe: the field comes out too
  low, on examples by up to 72 % under a crossing and 4 % at 50 m from it ([how
  much](../theory/magnetic-field.md#the-2d-model)); what makes it safe: the 3D
  model. Lines that are not in this file are not looked for.
- **Jumpers off**: not on the safe side near the structures — their field
  is missing there; keep them on. A jumper on a tap, between different phases
  or not at a section's end has no current of its own: said, with its name.
- **A circuit without a current** (marked since 2027-01-01; a grey note
  before): **NOT ON THE SAFE SIDE**. What is left out: its field, 0 A being
  taken; why it can be unsafe: the real field can be higher; what makes it
  safe: its current, or its system's operating current. Where it carries
  none, type 0: then nothing is said.
- **Earth wire currents** may raise or lower the field: run with and
  without them when it matters. Asked for and not there — an earth wire
  without a resistance in the library, or at the ground — is **NOT ALL
  CHECKED**, one note with the spans (since 2027-01-01). Through the structures' earthing, the
  line's ends are not on the safe side (no substation earthing: the real
  currents there are larger — run also with the earthing off, earthed
  everywhere, and take the larger).
- **Wires within** a distance (cuts, volumes): the wires left out change
  the field; each run says by how much — widen it where that matters.
- **The line's ends**: the wires beyond (a substation, the next line) are
  not modelled; a profile nearer the end than five times the limit
  line's reach is warned.
- Left out: the earth's currents, the steel's permeability, harmonics,
  other lines (said), DC systems (said, compute their field apart) —
  small or said in the result.
  On an offline working set's file the lines of its export within 500 m
  are added by size
  ([above](#other-lines-on-an-offline-working-sets-file)).

## Without the window

`ohl electrical magnetic` runs the same calculation from the command line
(`ohl electrical fields` runs both fields at once), judged against the
limit the same way (exit status 1: something over it):
[Analyses › Electrical: magnetic field](analyses.md#electrical-magnetic-field).
