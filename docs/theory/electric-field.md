# Electric field

*Built, in active development, not approved yet* (roadmap O18 step 5,
2026-10-29; the window Checks › Electrical › Electric field… in
OHL-Design and `ohl electrical electric` on the command line, both on
the same engine, `crates/ohl-electrical`, `electric`; how to use the
window: [Electric field](../user-guide/electric-field.md), step by step,
every setting). The electric field
strength (kV/m) of the line's voltages, from the wires where they hang
in a weather case.

Every choice below is marked **conservative** (the field computed is at
least the real one), **not conservative**, or neither, as far as that
can be told. The program computes the field; **which voltage, which
places and which limit** an ordinance asks for are yours to give (or a
plugin's parameter file), never built in.

## What is computed

The rms of the field's vector,

\\[ E = \sqrt{|\underline E_x|^2 + |\underline E_y|^2 + |\underline E_z|^2} \\]

in kV/m, with \\( \underline E_x, \underline E_y, \underline E_z \\) the
complex rms phasors of the three components. It is computed:

- on **profiles** across the line (1 m above the ground by default);
- at **given points** (e.g. places of sensitive use);
- in vertical **cuts** across the line, with the levels' isolines;
- in **volumes** over runs of spans, as the levels' isosurfaces.

![Three ways to see the field: a profile, a row of points at a height above the ground with the field plotted along it; a cut, a grid of points in a vertical plane with isolines; a volume, a lattice in a box with surfaces around the wires](../images/theory/field-views.svg)

These are the same places and views as for the [magnetic
field](magnetic-field.md#where), drawn and checked the same way ([cuts
and volumes](magnetic-field.md#cuts-volumes-and-what-they-are-drawn-with)).
Systems of different frequencies are computed apart and added as
\\( E = \sqrt{\sum_f E_f^2} \\). DC systems are left out (a static field
with space charge needs another calculation; said).

**What it is compared to.** A limit (kV/m) is optional and yours to give:
each point then shows its margin (limit − E). No limit is built in. The
Swiss enforcement guide (BAFU, NISV guide, 8.7) asks for the field at the
highest operating voltage, the largest sag and, on a double circuit built
to compensate, one circuit voltage-free, 1 m above the ground (see
[Standards and sources](#standards-and-sources)). The program takes each
of these as an input; it chooses none of them for you.

## Inputs and parameters

The window's names, in the order of its Setup tab (its three pages share
them; the page that shows each in brackets: V the 3D volumes, P the 2D
profiles, C the 2D cuts). Defaults are those of a new window; the command
line has the same defaults (its option in brackets). "Time" is the effect
on how long a run takes. Every setting in the window's words, with its
range and a drawing: [the user guide](../user-guide/electric-field.md#every-setting-in-the-windows-order).

| In the window | Default | Effect on the results | Effect on the time |
|---|---|---|---|
| **Page**: 3D volumes / 2D profiles / 2D cuts | 2D profiles | what Run computes: the volumes, the profiles and given points, or the cuts | each page alone |
| **2 Scope** › Weather case ([below](#the-weather-case-and-the-wires-height)) | the case shown in the views when the window opens, then the one kept | the wires' places (sag, swing) as solved in it; for the NISV guide the case of the largest sag | a case not solved yet is solved first |
| Wires by, Per electrical system | each section's own calculation; as above | the calculation (e.g. *Max sag*) and a system's own case: where each wire hangs | a solve per case and calculation |
| Ground from ([below](#where-the-ground-comes-from)) | the surface of the checks | the ground under the profiles, cuts, volumes and the tiles | the survey's points: some seconds to read |
| Voltage between phases, per circuit (`--voltage C=KV`; [below](#the-voltage)) | the system's highest operating voltage where the line gives one, else its nominal voltage, said as not on the safe side (the nominal is lower, so is the field in proportion; give the highest) | the field in proportion; each phase at it over \\( \sqrt3 \\) to earth, at its system's phase angle; **0 kV**: the circuit voltage-free (its wires at earth potential, like the earth wires) | none |
| Limit [kV/m] ([below](#the-limit-and-the-margin)) | none (5 kV/m when ticked) | the margin at every point | none |
| Points from CSV… (P) | none | the field at each point: x, y and z (elevation) or height (above the ground), optionally a name | one floor per group of points near one another |
| Buildings (C) | none | the cuts and places a buildings preset handed over | as their cuts |
| **3 What and where** › Method (P; C: from the 3D model only) | from the 3D model (`--two-d`: 2D) | 3D: the wires as solved (sag, line angles, the line's length), the jumpers, the ground under the line; 2D: infinite straight wires over level ground at the profile ([The 2D model](#the-2d-model)) | 2D: a moment; 3D: seconds to minutes |
| the span table | spans on an alignment ticked, others not | where profiles, cuts and volumes are computed | in proportion to the spans |
| Profiles (P; [below](#the-profiles-place-along-the-span)) | at each ticked span's lowest point | the place: the lowest point of the span's lowest phase conductor; *beside its structures* (10 m into the span from each); *one span* (its lowest point or a place 0–1 along it) | one floor and one row of points per profile |
| Across: ± / every / at (P; [below](#the-profiles-height-above-the-ground)) | ± 50 m, every 1 m, at 1 m above the ground | the profile's width, its points' spacing and height | in proportion to the points |
| 2D cuts at (+ station, in the table; C) | none | a cut at mid-span, at the span's lowest point or at a distance from its first structure | one floor and one grid per cut |
| Cut size: ± / every / up to (C) | ± 60 m, every 1 m, up to 10 m over the highest wire | the cut's size and grid | in proportion to the points |
| Volume size: ± / every (Volume ticked in the table; V) | ± 50 m, every 2 m | the box's width; how closely the surfaces follow their levels (measured after each run) | halving the step takes 4 to 8 times as long |
| Surface gradient (P, C) | on | the conductor surface gradient at each profiled span's lowest point and ends ([Conductor surface gradient](surface-gradient.md)); no field value changes | some milliseconds per cross-section |
| **4 Model** › Jumpers: carry their phase's charge ([below](#the-jumpers)) | on | near the structures; off: left out (**NOT ON THE SAFE SIDE** there) | a few more pieces |
| Stretches per span ([below](#where-along-the-span-the-stretches)) | 24 | how closely the charge follows the sag along the span | hardly any |
| Ground: **tiled floor** / plane under each point (`--plane`; [below](#the-ground)) | tiled floor | the floor follows hollows and ridges; the plane read the largest field up to 8 % low on bumps (**NOT ON THE SAFE SIDE**) and up to 24 % high in a hollow | the floor: about a second per profile; the plane: none |
| tiles: profiles and points (P, `--tile`) | 2 m | the floor's fine tiles; from 4 m to 2 m the profiles moved 1–3 % | grows with the tiles' number squared to cubed (1 m: about 8 times 2 m) |
| tiles: cuts (C, `--cut-tile`) | 8 m | 8 m: within 2.8 % of the largest value on even ground (16 m: 8.3 %, 4 m: 0.16 %) | as above |
| tiles: volumes (V, `--volume-tile`), reaching | 8 m, 100 m | as for cuts; how far the floor reaches beyond the volume | as above; the floor of a long run of spans is laid in parts |
| fitted over ± (plane only, `--ground-radius`) | 10 m | the plane's slope: short follows the ground right under the point (a bank, a ditch), long the slope at large | none |
| Structures' steel: earthed (`--steel`; [below](#the-structures-steel-optional)) | off | lowers the field near the structures, raises it at the steel; on the tiled floor only | a profile beside two structures adds their pieces to the floor's system |
| Wire pieces: as solved / at most ([below](#the-pieces)) | as solved (1 m when chosen) | how far a wire lies off its straight pieces (millimetres); the field moves by about that over the distance | in proportion to the pieces |
| **5 Views and levels** (V, C) › Levels drawn [kV/m] ([below](#the-views-and-their-levels)) | 1 and 5 kV/m on, 10 kV/m off | drawing only: the isolines and isosurfaces; none is a limit | each level a little |
| colour the cuts by band (C) | on | drawing only | none |
| Cross-sections: also in any cross-section panel I open (C) | off (every 1 m when ticked) | the field in the plane of each cross-section view opened, after a run | per view opened |

The window says the time of each choice before Run, at the speed of the
last run on this computer (before a first run: a short measurement).
The command line has three more floor settings: `--coarse-tile` (8 m),
`--floor-reach` (200 m) and `--lidar-ground` (the ground from the point
cloud even when a surface of the checks exists).

## How it works, step by step

1. **The wires.** The line is solved in the weather case: each wire's
   polyline per span (a bundle subconductor by subconductor), each
   jumper's shape.
2. **The charges.** At many cross-sections along each span the charges
   per metre of all wires follow from the voltages,
   \\( \underline q = P^{-1}\underline V \\) ([The
   charges](#the-charges)).
3. **The 3D model.** Every wire becomes straight pieces of uniform
   charge, each span in stretches (24 by default) at their own charges
   ([The 3D model](#the-3d-model)).
4. **The ground.** For each profile, group of points, cut and volume, a
   tiled floor on the terrain is solved so that it is at zero potential
   under the line's charges; with the structures' steel if asked ([The
   ground](#the-ground)). Or, quickly, a plane under each point with the
   charges' images.
5. **The field.** At every point, the field of every piece of charge, of
   every tile (or every image) and of every piece of steel is added per
   component, as phasors, then \\( E \\) as above.
6. **The views.** Profiles are plotted; cuts and volumes are drawn
   between their points (isolines, isosurfaces), and how far the drawing
   lies off its level is measured ([magnetic field: cuts, volumes and
   what they are drawn with](magnetic-field.md#cuts-volumes-and-what-they-are-drawn-with)).

## The weather case and the wires' height

*Weather case*, *Wires by* and *Per electrical system* (2 Scope) say
where the wires hang: the line is solved in the case, each section by
its own calculation or by the one chosen (e.g. *Max sag*), a system (or
the earth wires) in a case of its own if asked; each case and
calculation is solved once for the run. Nothing else of the case enters
the field: only the wires' places.

The field under a line grows fast as the wires come down. Computed in
2D for an invented double circuit (the drawing's numbers, by
`tools/field_figures.py`): 1 m above level ground the largest E is
2.2 kV/m with the lowest phase 15 m up and 3.5 kV/m at 12 m; B (the
magnetic field, same line) 6.4 µT and 10.0 µT.

![Two plots against the lowest phase's height above the ground, 10 to 25 m: the largest electric field and the largest magnetic flux density 1 m above the ground, both falling steeply as the wires rise](../images/fields/fields-clearance.svg)

The NISV guide asks for the electric field at the largest sag, the wires'
places from the approved profiles (BAFU 2007, 8.7.3, p. 74); in the
program that is the weather case (and calculation) of the largest sag —
yours to choose, none is chosen for you. **The case is the user's
choice**: a case with a smaller sag than the largest gives a lower field
under the line, **NOT ON THE SAFE SIDE** for a limit checked at the
largest sag — left out is the sag the line can reach; it can be unsafe
because the wires then hang lower and the field below them is higher;
what makes it safe is the case (or *Wires by* calculation) of the largest
sag, e.g. *Max sag*.

## The charges

![Two wires above a perfectly conducting ground and their images below it; d_ij between the wires and D'_ij from one wire to the other's image give the potential coefficients; q = P^-1 V; the field at a point from the charges and the images](../images/theory/e-images.svg)

The charges come from the cross-section where they are (decided 2026-10-31; the [line parameters](line-parameters.md)' cross-section,
each bundle as its equivalent wire, [below](#a-bundle-as-one-equivalent-wire)):

\\[ \underline q = P^{-1}\,\underline V \\]

- \\( P \\): the potential coefficients with images in a perfectly
  conducting earth, \\( p_{ij} = \ln(D'_{ij}/d_{ij}) / (2\pi\varepsilon_0) \\);
  a wire's own \\( p_{ii} = \ln(2h_i/r_i) / (2\pi\varepsilon_0) \\) with
  its height \\( h_i \\) and its (bundle's) equivalent radius \\( r_i \\).
- \\( \underline V \\): the voltages to earth. Each phase is its
  circuit's voltage between phases over \\( \sqrt 3 \\), at its phase
  angle (L1 0°, L2 −120°, L3 +120° unless the system gives others). Every
  earth wire is at zero: it takes the charge that keeps it there.
- Each frequency is solved apart, the phases of the others at zero.

### The voltage

*Voltage between phases* per circuit (2 Scope; since 2026-11-11), in
this order: the one given for the run; else its system's **highest
operating voltage** \\( U_m \\), where the line gives one (the system's
`highest_voltage_kv`, the user's value — the program holds no table of
such voltages and fills none in); else its system's **nominal voltage**
\\( U_n \\). The charges, and with them the field at every point, are
linear in the voltages:

\\[ E(U_m) = \frac{U_m}{U_n}\,E(U_n) \ge E(U_n) \\]

for a line whose circuits are all raised by the same ratio. So a result
at the nominal voltage is **NOT ON THE SAFE SIDE** wherever the line runs
above it — left out is the margin between the nominal and the highest
operating voltage; it can be unsafe because the field grows in
proportion to the voltage; what makes it safe is the highest operating
voltage, given with the system (Project › Sections › Electrical systems, *max kV*) or
typed for the run. The result says "NOT ON THE SAFE SIDE: nominal voltage
used for … ; the highest operating voltage gives a higher field (give it
with the system, or a voltage for this run)", naming the circuits, and
every result says which voltage each circuit was computed at and where it
comes from ("voltages used, between phases: …"). The NISV guide asks for
the highest operating voltage (BAFU 2007, 8.7.3, p. 74: for a 380 kV line
420 kV). A circuit given 0 kV is voltage-free: its wires at earth
potential, carrying the charges that keep them there. A DC system is left
out (said). Test: `the_highest_operating_voltage_is_used_where_given`
(1.1 times the voltage: 1.1 times the field, to 10⁻⁹).

### The phase arrangement and a circuit voltage-free

Which phase hangs where is the line's (its sections' phases and its
systems' phase angles, Project › Sections › Electrical systems); the window computes
the arrangement as modelled and has no setting of its own for it. On a
line of two or more circuits of one frequency the circuits' fields add or
partly cancel by their arrangement (BAFU 2007, 8.4.1, p. 64). Computed in
2D for an invented double circuit (`tools/field_figures.py`), 1 m above
level ground: with the right circuit's phases alike to the left's the
largest E is 4.62 kV/m, with them reversed 2.22 kV/m.

![Two plots across the line 1 m above the ground for an invented double circuit: left the magnetic flux density with the phases alike and reversed, lower away from the line when reversed; right the electric field alike, reversed, and reversed with the right circuit voltage-free, which is higher than reversed with both at voltage](../images/fields/fields-phasing.svg)

With a compensating arrangement, a circuit switched off (or at a lower
voltage) no longer compensates: the field rises — in the drawing 2.97
kV/m with the right circuit voltage-free against 2.22 kV/m with both at
voltage. The NISV guide therefore asks, on a line whose arrangement
compensates the electric field, one circuit (or more) modelled
voltage-free and earthed, the one that gives the highest field at the
place (BAFU 2007, 8.7.3, p. 74, and 8.7.5, p. 75). In the window: that
circuit's *Voltage between phases* 0 kV (its wires then at earth
potential); which circuit governs is found by computing each — none is
chosen for you.

### A bundle as one equivalent wire

For the charges every bundle is one wire at its centre carrying the
bundle's whole charge, of the equivalent radius (the line parameters'
[bundle](line-parameters.md#bundles), `ohl_electrical::matrices::bundle`)

\\[ r_{eq} = \sqrt[n]{n\,r\,R^{\,n-1}}, \qquad R = \frac{s}{2\sin(\pi/n)} \\]

for \\( n \\) subconductors of radius \\( r \\), \\( s \\) apart on a
circle of radius \\( R \\). In the 3D model the charge is then shared
equally by the subconductors, each drawn where it hangs.

![Left: four subconductors on a circle of radius R, s apart; right: the one equivalent wire of radius r_eq at the centre carrying the bundle's whole charge; away from the bundle the two give the same field, at the subconductors' surface they do not](../images/fields/fields-bundle.svg)

Away from the bundle the two are the same field: computed for a bundle
of four 15 m above level ground (the drawing), 1 m below it they differ
by under 1 %, 1 m above the ground by under 0.001 %. At the
subconductors' surface they do not, so the **conductor surface gradient**
takes every subconductor ([Conductor surface
gradient](surface-gradient.md)). **Assumption**: the charge shared
equally (exact for a regular bundle by symmetry, close for others);
neither conservative nor not.

### Where along the span: the stretches

**Where along the span.** In 2D the profile's or point's own
cross-section. In 3D each span is cut into **stretches** along its
length — **24 by default**, a setting (*Stretches per span*, 4 Model;
2026-11-01, 16 until then) — each at the charges of the cross-section at
its middle: a wire hanging lower in the middle of a span carries more
charge than near its ends.

![A span between two structures in 16 stretches; each stretch at the charge per metre of the cross-section at its middle; the bars below larger in the middle of the span, where the wire hangs lower](../images/theory/e-stretches.svg)

- **Simplification**: each cross-section's charges from parallel wires at
  their heights over level ground (as the line parameters take them).
  Neither conservative nor not.
- **Simplification**: in 3D the charge is constant within each of a
  span's stretches. The charge changes by a few per cent over a span,
  well under 1 % within a stretch. Neither conservative nor not. Where a
  wire's strings reach past a stretch's middle, that wire is taken at its
  clamp there and the others at their own place (before 2027-01-01 every wire
  of that stretch took the span's mean charge, too little where the ground
  rises towards the structure).

**How many stretches** (measured 2026-11-01 on the example double
circuit, `crates/ohl-electrical/tests/sensitivity.rs`: the largest value
of a 3D profile against 64 stretches; the time of a run unchanged to the
millisecond):

| Stretches | At mid-span | 5 % into the span (near a structure) | A quarter into it |
|---|---|---|---|
| 1 (the span's mean) | +0.31 % | +7.0 % | +3.0 % |
| 4 | −0.56 % | +1.2 % | −0.22 % |
| 8 | −0.10 % | +0.16 % | −0.03 % |
| 16 | −0.013 % | +0.034 % | −0.003 % |
| **24 (default)** | −0.002 % | +0.004 % | −0.002 % |
| 32 | 0.000 % | +0.009 % | +0.001 % |

Near a structure, where the wire rises steeply, the charge changes
fastest: that is where too few stretches show. From 16 on the result no
longer moves by more than a few hundredths of a per cent; 24 leaves room
for longer spans and steeper wires than the example's.
- **Corrected 2026-10-31**: until then the charges came from the span's
  mean cross-section (the wires at their mean height). Against hvlbuzz
  that read the field 3.6 % low under the line at mid-span — **not
  conservative**, replaced. The table of charges per wire and the
  jumpers still take the span's mean.
- **Assumption**: a bundle's charge shared equally by its subconductors
  (exact for a regular bundle by symmetry, close for others).

## The 3D model

Every wire as solved — a bundle subconductor by subconductor, the
[jumpers](magnetic-field.md#the-3d-model) with their phase's charge per
metre (an option, on by default) — as straight pieces of uniform charge
\\( \lambda \\) (C/m). The field of a piece from \\( a \\) to \\( b \\)
at \\( p \\) in closed form (Coulomb's law integrated along it):

\\[ \vec E = \frac{\lambda}{4\pi\varepsilon_0} \left(
    \frac{\vec d}{\rho^2}\left(\frac{L - t}{|\vec r_b|} + \frac{t}{|\vec r_a|}\right)
    + \hat u \left(\frac{1}{|\vec r_b|} - \frac{1}{|\vec r_a|}\right) \right) \\]

with \\( \hat u \\) the piece's direction, \\( L \\) its length,
\\( t = (p - a)\cdot\hat u \\), \\( \vec d \\) the perpendicular from the
piece's line to \\( p \\) (length \\( \rho \\)), \\( \vec r_a = p - a \\),
\\( \vec r_b = p - b \\). Tested against the infinite line charge
\\( \lambda/(2\pi\varepsilon_0\rho) \\) and against the integral
evaluated numerically (Simpson, \\( 10^{-8} \\)).

### The pieces

*Wire pieces* (4 Model): the solver's pieces (some 64 per span), or
shorter on request (*at most*, 0.1–50 m). Each piece's field is exact;
the only error is how far the wire curves away from its pieces (the
sagitta, millimetres; it falls with the square of the piece's length).
The field moves by about that share of the distance (0.04 % at 10 m).
Neither conservative nor not. The same pieces and the same sum as for
the [magnetic field](magnetic-field.md#the-pieces) (each vertex's
distance once, blocks of 64 points, all cores).

![A sagging wire and the chords between the solver's points, the sagitta between a chord and the wire; one piece cut into three, the new points on the curve](../images/theory/field-pieces.svg)

### The jumpers

*Jumpers* (4 Model, on by default): a jumper at a section's end carries
the charge per metre of that section's end span (its mean
cross-section). A jumper not at a section's end has no voltage known and is
left out: **NOT ON THE SAFE SIDE** (said, with the jumpers; a grey note before
2027-01-01), safe once it is joined to a section's end. Off:
all are left out — **NOT ON THE SAFE SIDE** near the structures: left
out is the jumpers' charge; it can be unsafe because their field near
the structure (below a jumper, beside the tower) is then missing; what
makes it safe is to keep them on (the default).

## The ground

The ground is a perfect conductor at zero potential: at power frequency
the earth's conductivity is high enough for the electric field. Two
models; the **tiled floor is the default**.

![Left: in a hollow, the plane fitted under the point and the charge's image in it; the hollow's sides are not seen. Right: the tiled floor follows the terrain and carries induced charges](../images/theory/e-ground-models.svg)

### The tiled floor (default)

![Left, in plan: fine tiles near the profile, coarse tiles beyond, to 200 m every way. Right, in elevation: the tiles on the terrain with induced charges, a structure's steel cut into pieces of at most 3 m, all at zero potential](../images/theory/e-floor.svg)

Around each profile, each group of given points near one another along a
span, each cut and each volume, the terrain is laid out as a floor of
tiles:

- **The tiles.** Each tile is a quadrilateral on the terrain, carrying a
  uniform charge per square metre. Around a profile: square tiles of the
  fine size (2 m) within 30 m along the line and 10 m beyond the
  profile's width across; coarse tiles (8 m) beyond; to 200 m every way.
  A group of points shares one floor around its middle, its fine tiles
  reaching the farthest point. A cut's floor lies in the cut's own frame
  (centred on its plane, its tiles along and across it) with the cut
  tiles (8 m). A volume's floor runs under its whole run of spans and
  its margin beyond every way (100 m by default, a parameter since
  2026-11-01), square tiles of the volume tile size (8 m).
- **The solution.** The tiles' charges are such that the floor is at
  zero potential at every tile's centre under the line's charges:
  \\( A\,\sigma = -\varphi_{line} \\), a dense system solved by LU on all
  cores (faer). There are no images: the floor's charges are the
  ground's answer to the line.
- **The field.** The line's charges plus every tile's. A tile far from
  the point counts as one point charge; nearer, as 6 × 6; very near, as
  points closer together than its distance to the tile (up to 96 per
  side), so the field stays right next to coarse tiles.
- **Time.** About a second per floor (2026-10-31: 0.4 s for the LU at
  4 660 tiles, against 8.5 s on one core before, the same values to
  \\( 10^{-14} \\); filling the table and the line's potential at the
  tiles some 0.8 s). The LU grows with the tiles' cube, the rest with
  their square. Two floors are solved side by side; on a real line 4
  spans' profiles took 4.5 s.
- **Memory** (decided: laptops of 16 to 32 GB). A floor takes
  16 bytes per pair of tiles while it is solved (its table and its
  factors): 0.35 GB at 4 660 tiles. As many floors are solved side by
  side as 1 GB holds (at most 2). A floor over **2 GB** (some 11 000
  tiles) is refused, said, rather than slowing the computer by swapping.
  Since 2026-11-12 the 2 GB is the default of a setting of the
  application (Project › Calculation options…, up to three quarters of the
  computer's memory), and a run needing more is refused before it starts.
  A volume's floor grows with its run: 2 850 tiles for one 300 m span,
  5 360 for three (0.45 GB); the window says the longest run's before
  Run.
- **A volume in parts**. A volume whose one floor would take more
  than 2 GB is no longer refused: its run is cut into equal parts about
  as long as the margin, and each part gets a floor of its own — square
  tiles on a plan grid along the part, every tile whose centre lies
  within the volume's width plus the margin of the part's line in plan
  (so a line angle's other leg and a line close by are under it, and no
  tiles fold over each other on the inner side of an angle). Each point
  of the volume takes the floor of the part it lies in (its nearest
  place on the run's line). Parts as long as the margin take the least
  time (the floors' time grows with the cube of their tiles): a
  real line's 3.5 km run of 17 936 tiles (5.1 GB, refused before) becomes
  some 36 floors of under 2 500 tiles (under 0.1 GB each).
  **An approximation, neither conservative nor not**: a part's floor
  leaves out the ground's charges beyond its margin, as one floor
  leaves out those beyond the run's ends; where two parts meet, the
  surface may step slightly. Measured on level ground against the exact
  field (the example's two spans, 600 m, from 1 m above the ground up,
  the largest difference over the largest value): one floor 3.1 %, six
  parts with 100 m 2.8 %, three with 200 m 3.4 % (8 m tiles) — the
  tiles' size makes the difference, not the parts. A run that fits in
  one floor keeps it, as before.
- **Why coarser tiles for cuts and volumes** (decided 2026-10-29, each a
  parameter). A volume's tiles, measured again 2026-11-01 (the example's
  first span, level ground where the plane is exact, from 1 m above the
  ground up, the largest difference over the largest value;
  `crates/ohl-electrical/tests/sensitivity.rs`):

  ![A long volume along its run in four parts, two parts sharing the plane where they meet; part 2's floor over the ground within the margin m of it](../images/theory/field-parts.svg)

  | Tiles | The span, 100 m beyond | One part of 60 m, 50 m beyond |
  |---|---|---|
  | 16 m | 9.8 % (460 tiles, 0.01 s) | 9.7 % (94 tiles) |
  | **8 m (default)** | 2.9 % (1 832 tiles, 0.06 s) | 2.7 % (374 tiles) |
  | 4 m | 0.47 % (7 328 tiles, 1.2 s) | 1.2 % (1 498 tiles, 0.04 s) |
  | 2 m | — (14 352 tiles: 3.3 GB, over the 2 GB a floor may take) | 1.1 % (5 952 tiles, 0.7 s) |

  Read: halving the tiles takes the error down by three or four while
  the margin is wide; with a narrow margin the floor's end becomes the
  larger error (the 50 m column stops near 1 % from 4 m on). Finer tiles
  are worth their time only with the margin (*reaching*, 4 Model) wide
  enough: 4 m tiles and 100 m for some 0.5 %; 2 m tiles are possible
  only in parts and gain little over 4 m. The default 8 m is about
  3 % off, quick on any line.
- **Its own errors**: the tiles' size and the floor's end at 200 m. On
  evenly sloping ground, where the plane is exact, within 0.2 % of the
  profile's largest value. Neither conservative nor not. Measured again
  2026-11-01 (the example, level ground, every point of a profile and of
  a cut against the exact field, over the largest value): a **profile**'s
  fine tiles 4 m 1.1 % (0.16 s), **2 m (default) 0.19 %** (0.40 s) — 1 m
  would take 11 572 tiles, over the 2 GB a floor may take; a **cut**'s
  tiles 8 m (default) 0.78 % (0.13 s), 4 m 0.79 %, 2 m 0.79 % (0.47 s): a
  cut's floor has converged at 8 m (its largest values are near the
  wires, where the floor counts least), finer tiles only take longer.
  The defaults kept on that ground.

### Where the ground comes from

*Ground from* (2 Scope): the **surface of the checks** (Project › Terrain;
the default), any **terrain surface** (TIN layer) of the project, or the
**survey's ground points** — the point cloud's classes with the role
*ground* within a distance of the spans (250 m by default, 20–2 000 m),
the lowest per metre, made into a surface for the run (said in the
notes). The tiles take their corners' elevations from it; the profiles
their height above the ground; the cuts and volumes their bottom.
Without any, straight between the structures' feet and level across
(**Simplification**). Over a hollow that ground is too high: the profile
is nearer the wires, the field too large. Over ground that rises between the
feet it is too low, the profile too far from the wires, the field **too small**:
on the double-circuit example, 1 m above the ground at mid-span, 0.99 kV/m
where ground 5 m higher there gives 1.60 kV/m (8.9 and 15.0 µT at 1 000 A;
`crates/ohl-electrical/tests/straight_ground.rs`). So since 2026-12-31 the result
says it as **NOT ON THE SAFE SIDE**: left out is the ground's own shape; it can be
unsafe where the ground rises between the feet or beside the line; what makes
it safe is a terrain surface that covers the spans and the width computed.
Before, it was a plain note.
The same wherever the surface given has no ground (beyond its edge, in a
hole): since 2026-12-24 the places the field is computed at that have none
are counted and said as **not on the safe side** — an invented 380 kV span
reads 2.6 kV/m over ground taken level where the real hill under it gives
21.7 kV/m.
The NISV guide lets the topography be approximated by a tilted plane
with the slope at the place (BAFU 2007, 8.7.5, p. 75): the plane under
each point does that; the tiled floor follows the terrain itself.

### The structures' steel (optional)

Off by default; only on the tiled floor in 3D.

- Each structure's members — its type's at detail levels 2 and 3, else
  its own stick drawing; a pole's centreline — are cut into **pieces of
  at most 3 m**, each with its own unknown charge per metre. A structure
  with neither (detail level 1) is left out, said.
- The pieces are solved **together with the floor's tiles**, so that the
  steel too is at zero potential: held on its surface at each piece's
  middle. Its radius is the farthest its section reaches from the axis,
  else 5 cm (a thin wire). Only the steel standing on a floor takes part.
- The field adds each piece's closed form, as for the wires.
- **Simplification**: the line's charges are taken as without the steel
  (they follow from the voltages and the wires; the steel changes them
  little, except near the clamps).
- **Tested**: a long earthed bar beside a charged wire over flat ground
  lowers the field 1 m above the ground as the exact 2D result (the
  bar's charge \\( q_2 = -\frac{p_{21}}{p_{22}} q_1 \\)) within 0.4 % of
  the field.
- **Left out** (the default), the field near the ground beside a
  structure reads high — **conservative**; at the steel itself, low —
  **NOT ON THE SAFE SIDE** there: left out is the steel at earth
  potential, which draws the field onto itself; it can be unsafe at the
  members (a climber's place, not a ground level one), where the real
  field is higher; what makes it safe is *Structures' steel: earthed*
  (structures at detail level 2 or 3, or with a stick drawing). On a
  real line with stick drawings (about 6 members per structure) it
  changed a profile 12 m from a mast by 0.1 %; with lattice members,
  more.
- **Equipment** fixed to a structure (an antenna, a switch) is not in the
  steel: **NOT ON THE SAFE SIDE** at the piece, said where a structure with
  equipment stands on a floor of the run (since 2026-12-28). Left out are its
  boxes at earth potential: they draw the field onto themselves, so at their
  surface and just beside it the real field is higher. Near the ground beside
  the structure they lower it, as the steel does. Exact: the boxes' faces as
  conducting tiles, solved with the floor.
- Not with the plane under each point (the steel would be solved again
  at every point) nor in 2D (said).

### The plane under each point (quick)

Under each point of evaluation the program fits a **plane to the
terrain**: its elevation there and its slopes from the elevations
`ground_radius` (10 m) either side in x and in y. It takes the images of
all charges in that plane, with the opposite sign. The images' field at
\\( p \\) is the charges' field at \\( p \\)'s mirror point, mirrored
back (a reflection keeps every distance): one more sum, no system to
solve.

Why it was built: it is continuous along the line (no seam at a structure, as a
plane per span would leave), exact for level or evenly sloping ground,
and as costly as one more sum. **Simplification on uneven ground**: in a
hollow or on a ridge the real ground is not the plane. The comparison
below made the tiled floor the default.

### The plane against the tiled floor

**Request:** "a comparison with a tiled floor … in a valley area
as well as flatland" on a few extracts of a real line. The reference: the
tiled floor above (2 m tiles), about 10 s per profile at the time.

- **The reference's own error**, on the synthetic example's evenly
  sloping ground where the plane is exact: within 0.2 % of the profile's
  largest value (tested). On real terrain, from 4 m to 2 m tiles the
  profiles moved by 1–3 % of their largest value (15 % on one rough
  extract), the largest values by under 3 %.
- **A real alpine line** (the ground from its LiDAR ground classes, the
  lowest point per metre; 1 m above the ground, ±40 m, the systems'
  nominal voltages), six extracts:

| Extract | Terrain off the plane within ±30 m | Largest E, plane | Tiled | Plane against tiled at the largest | Along the profile, at most |
|---|---|---|---|---|---|
| valley floor A | 4.6 m | 0.162 kV/m | 0.175 kV/m | −7.8 % | 14 % of the largest |
| valley floor B | 5.0 m | 0.213 | 0.223 | −4.5 % | 31 % |
| valley side A (200 m rise per 500 m) | 18 m | 1.020 | 1.087 | −6.2 % | 9 % |
| valley side B | 5.4 m | 0.770 | 0.800 | −3.8 % | 8 % |
| slope C | 4.5 m | 0.908 | 0.911 | −0.4 % | 9 % |
| slope D | 2.2 m | 0.736 | 0.749 | −1.7 % | 5 % |

**Exactly, in a V-valley** (**Request:** "can you test the per point plane
too?"; a unit test): a long wire 20 m above the bottom of a 90° V
(sides at 45°, z = |y|) has the exact field of its charge and three
images (a 90° wedge). 1 m above the ground across the valley:

| Across the valley | Exact | Plane under each point | Tiled floor |
|---|---|---|---|
| 0 m (the bottom) | 180 V/m | 1 802 | 82 |
| 5 m | 1 374 | 2 274 | 1 365 |
| 10 m (the largest) | 2 054 | 2 542 (+24 %) | 2 065 |
| 20 m | 962 | 1 209 | 982 |

The tiled floor is within 4.8 % of the largest value everywhere; the
plane under each point **overestimates everywhere in the hollow** — the
sides shield it, which a plane cannot see — by 24 % at the largest and
tenfold at the bottom (**conservative** there).

So the plane under each point **underestimates the largest field by up
to some 8 % on the real line's bumps and slopes — NOT ON THE SAFE SIDE**
(left out is the terrain's shape beyond the plane fitted under the
point; it can be unsafe on a bump or a ridge, which raises the field the
plane cannot see; what makes it safe is the tiled floor, the default, or
on uneven ground a margin of more than the 8 % measured here) —
and overestimates in hollows (conservative), and differs locally by
5–30 % of the largest value (more where the field is weak: a bump of
the ground raises the field on it, a hollow lowers it, which a plane
cannot follow). Each profile says how far the terrain departs from the
plane under its largest value (`ground_departure`). With the plane, where
it is metres, add a margin or use the tiled floor (the default).

## The 2D model

A cross-section's wires as infinite line charges with their images in
level ground at the cross-section:

\\[ \vec E = \frac{q}{2\pi\varepsilon_0}\left(\frac{\vec r}{r^2} - \frac{\vec r'}{r'^2}\right) \\]

with \\( \vec r \\) from the wire to the point and \\( \vec r' \\) from its
image. The charges are the cross-section's own (above). Quick, and
exactly the textbook case — but it assumes every span infinitely long,
straight and over level ground: the sag along the span, line angles,
jumpers, the terrain and the steel are not seen. Under the lowest point
of a long level span it is close to 3D (see Validation); the NISV guide
finds 2D generally enough for the electric field (BAFU 2007, 8.7.5,
p. 75). **NOT ON THE SAFE SIDE** near a line angle, between differently
arranged structures or on ground that rises across the line (each said in the
results with its worst place, and under the choice): left out
are the line's bend, how the wires come together or apart, the jumpers and
the terrain's slope; it can be unsafe because there they can raise the field above the
straight, level case; what makes it safe is the 3D model (the default).
Cuts and volumes are 3D only.

**Ground that rises across the line.** The images lie in level ground at its
height under the line, while the points stand on the real ground: those on the
higher side then lie above that level. The program's 2D profiles against its
3D model on a plane that rises across the line, where its plane under each point
is exact (the electrical example's double circuit, and its one circuit laid
flat with 10 m between the phases; the middle of a 300 m span, the lowest
phases at the height given above the ground under the line, 1 m above the
ground; what 2D and 3D differ by on level ground, up to 0.6 %, taken out): the
largest field of the profile comes out too low by

| Slope across | flat 8 m | flat 13 m | double 8 m | double 13 m |
|---|---|---|---|---|
| 5° | 8.1 % | 6.2 % | 5.2 % | 0.8 % |
| 10° | 15 % | 12 % | 11 % | 3.2 % |
| 20° | 24 % | 21 % | 23 % | 12 % |

So from 5° on, measured with the terrain from under the line to under the
outermost phase on each side, a 2D result says **NOT ON THE SAFE SIDE** (since
2027-01-01; before, only the text beside the method named sloping ground). No
value is corrected. Safe: the 3D model. The magnetic field has no such error:
the earth plays no part in it.

**Near a line angle.** The program's 2D profiles against its 3D model over
level ground (the same two arrangements, each with its lowest phases 22 m and
16 m above the ground at the structures, spans of 300 m, the line turned at the
middle structure, profiles 1 m above the ground with 50 m on each side): the
largest field of the profile comes out too low by up to, over the four
examples,

| Line angle | 10 m from the structure | 50 m from it |
|---|---|---|
| 0° | 1.4 % | 0.3 % |
| 10° | 2.8 % | 0.3 % |
| 30° | 6.6 % | 0.6 % |
| 60° | 14 % | 1.1 % |

(The 1.4 % without an angle is the wires' sharp bend at the clamps, which 2D
does not see either.) **Between differently arranged structures** (the three
phases from side by side to one above the other, and the double circuit's from
above one another to side by side) by up to 1.6 %, 30 m and more from both
structures. So a 2D profile or point within its half width (a point: its own
offset, if larger) of a line angle over 5°, or in a span where a wire's place
relative to the others changes by more than 0.5 m, says **NOT ON THE SAFE
SIDE** (since 2027-01-01): the check of the [magnetic
field](magnetic-field.md#the-2d-model).

**Near wires of the line's other spans** that cross or run beside, the
cross-section is without them, and the largest field comes out too low by up to
73 % under a crossing, 41 % at 10 m from its wires, 10 % at 30 m, 5 % at 50 m and
1 % at 100 m; the same check and the same measurement as the [magnetic
field's](magnetic-field.md#the-2d-model). Since 2027-01-01 that is said, **NOT ON
THE SAFE SIDE**; before, the text beside the method said that crossings are not
looked for. Lines that are not in the same file are not looked for.

Tested: one wire over level ground, the field at the ground below it
\\( q/(\pi\varepsilon_0 h) \\), in 2D and from a long 3D wire with its
image; a wire over a tilted plane gives the field of the level case
turned with it.

## Where: profiles, cuts and volumes

As for the [magnetic field](magnetic-field.md#where): a run
makes **2D** — the cuts asked and, asked, the profiles and points — or
**3D** — the volumes only, each kind a step of its own (the cuts and
volumes from the charges in 3D, the profiles by their model). The wires
come from the window's weather case and calculation, or a system's own
(*Per electrical system*: e.g. the conductors at their load's
temperature, the earth wires at the air's); each case and calculation
solved once.

![Left, a cross-section: the profile's row of points at a height above the ground, the cut's grid up to some metres over the highest wire; right, in plan: the profile at the span's lowest point, a cut at a station, the volume's box](../images/fields/fields-where.svg)

- **Profiles** are square to the span's axis, at the span's lowest point
  by default ([below](#the-profiles-place-along-the-span)).
- **Cuts** are vertical planes at a **station of an alignment**,
  perpendicular to it; at an angle point along the bisector, as a
  structure stands. The same plane as the cross-section view
  opened at that station (one implementation). A span on no alignment
  can have no cut (said).

![In plan: an alignment with an angle point and the wires along it; a cut at a station perpendicular to the alignment, a cut at the angle point along the bisector, a profile square to its span's axis](../images/theory/field-cut-plane.svg)

- **Volumes** are lattices in a box over a run of ticked spans that
  follow each other (one volume, no seam at the structures). Where the
  boxes of two volumes overlap (two alignments side by side, a branch
  leaving a structure), the coarse cells lying wholly in the volume
  computed first are left to it: the later volume does not refine them
  and draws no surface in them, so each place is computed and drawn
  once (2026-11-10). Every value drawn is computed as before; only
  which lattice carries the surface there changes, and at the first
  box's edge the two surfaces overlap by at most one coarse cell (four
  steps) and may show a seam, a matter of the drawing alone. With a
  tiled floor each volume has its own floor: in an overlap the surface
  shown is the first volume's, computed with that volume's floor — the
  same approximation as elsewhere in that volume, said in the later
  volume's note.

### The profile's place along the span

*Profiles* (3 What and where): at each ticked span's **lowest point** —
the lowest point of its lowest phase conductor, where the wires come
nearest the ground on level ground; on sloping ground it lies off the
middle, towards the lower structure — or **beside its structures** (a
distance into each span from both its structures, 10 m by default; a span
not twice as long: its middle), or **one span** at its lowest point or a
place 0–1 along it from its first structure. The NISV guide asks for the
accessible place of the largest field: usually under the line where it
is lowest above the ground, in level country at mid-span, on hilly ground
to be found from the profiles (BAFU 2007, 8.7.4, p. 74). Over uneven
ground the lowest point of the wire is not always where the wire is
nearest the ground: **profiles at the lowest point only are NOT ON THE
SAFE SIDE on uneven ground** — left out are the other places along the
span; it can be unsafe where the ground rises under the span (a knoll, a
bank) and comes nearer the wires than at the wire's lowest point; what
makes it safe is a profile there (*one span* at that place, or a cut) or
a volume over the span.

![A span between two structures on sloping ground: its lowest point off the middle towards the lower structure, the profiles there by default, beside the structures a distance d into the span, a cut at mid-span, and the span's mean height above the lowest point](../images/fields/fields-stations.svg)

### The profile's height above the ground

*at [m] above the ground* (*Across*, 3 What and where; 1 m by default,
0–200 m): every point of a profile stands that high above the ground
under it (*Ground from*). Higher points lie nearer the wires: the field
under the line grows. Computed in 2D for the invented double circuit of
the drawings, the largest E at 1 m 2.22 kV/m, at 1.5 m 2.26 kV/m, at 2 m
2.31 kV/m. The NISV guide asks for 1 m above the accessible ground in the
open (BAFU 2007, 8.7.4, p. 74; 8.7.5, p. 75) — the default; the height an
ordinance asks is yours to set.

![Two plots across the line for an invented double circuit at 1 m, 1.5 m and 2 m above level ground: the electric field and the magnetic flux density, both higher under the line the higher the points](../images/fields/fields-height.svg)

*Across ± [m], every [m]*: the profile's half width (50 m by default) and
its points' step (1 m). Every point is computed in full; a finer step
only adds points (the largest value between two points can lie up to half
a step away from the one listed).

### The limit and the margin

*Limit [kV/m]* (2 Scope): optional, none built in. At every point of a
profile, a given point and a cut the margin is

\\[ m = E_{limit} - E \\]

(kV/m; below zero in red: the field is above the limit). On a profile the
largest value and its margin are listed. The margin is computed at the
points only: between them the field can be higher by what the step
leaves out.

What is compared with the limit: the largest value of each profile, each
given point, each grid from above, and each cut at the profiles' height
above the ground, read on the straight line between its points under and
over that height (above a field that grows faster and faster upwards: on
the safe side there). A value larger than the limit is over it; exactly at
it holds, as in the other checks; the value as computed decides, never the
digits shown. **NOT ON THE SAFE SIDE:** the rest of the span is not
compared. A profile lies at the span's lowest point unless a station is
given; where the ground rises towards the wires, beside another line or
higher above the ground the field can be larger, and between two points by
what the step leaves out. Profiles, cuts and points at those places, a
smaller step and a margin on the limit make it safe. The results say so
with every verdict.

![A profile of a field across the line with a limit dashed: the margin at a point as the limit minus the value, and the stretch of the profile at or above the limit](../images/fields/fields-limit.svg)

### The views and their levels

*Levels drawn [kV/m]* (5 Views and levels): the values at which a cut's
isolines and a volume's surfaces are drawn (1 and 5 kV/m by default,
10 kV/m listed but not drawn); display only, none is a limit. How they
are drawn between the points, and how far a drawing lies off its level
(measured after each run), is the magnetic field's: [Cuts, volumes and
what they are drawn with](magnetic-field.md#cuts-volumes-and-what-they-are-drawn-with).
*colour the cuts by band* fills a cut's cells in the colour of the
highest level at or below their value; *Cross-sections: also in any
cross-section panel I open, every [m]* computes, after a run, the field
in the plane of every cross-section panel opened, from the run's charges
(a cut of ±50 m by 70 m).

**The conductor surface gradient** (the field at a subconductor's
surface, for the corona noise; 2026-11-04, 2D only) is a calculation of
its own, a charge simulation round every subconductor: [Conductor surface
gradient](surface-gradient.md). The charges above (one per bundle) give
the field away from the wires, not at their surface.

## Routes with parameters of their own

*Built 2026-12-11, in active development, not approved yet* (ROADMAP
O17, C3's question 18). On a line whose routes carry parameter sets of
their own, the electric field is computed as above and once more per set the line's
sections take (the line preferring that set: its wires where its routes
carry it, its electrical settings for every span; the weather case
solved again under it), and per span, cut and volume the largest of the
field as before and under each set of the span's own routes is kept and
named (**conservative**). What this still leaves out is said **NOT ON
THE SAFE SIDE** in the results, each with what is left out, why it can
be unsafe and what makes it safe: [Parameters per route — the
fields](route-parameters.md#sections-on-routes-of-different-parameters-the-worst-kept).
A line of one set computes exactly as before.

## The choices and why

| Choice | Why | Effect on the result |
|---|---|---|
| Charges from the cross-section where they are (24 stretches per span in 3D, a setting) | the charge follows the sag; the span's mean read 3.6 % low at mid-span | neither; replaced a **not conservative** choice |
| The tiled floor by default | it follows hollows and ridges; the plane read up to 8 % low on bumps (**NOT ON THE SAFE SIDE**, [above](#the-plane-against-the-tiled-floor)) | neither (its error: the tiles, under 3 % at 8 m) |
| 1 m above the ground, at each span's lowest point, by default | the NISV guide's place and height (8.7.4) | at the lowest point only: **NOT ON THE SAFE SIDE** on uneven ground ([above](#the-profiles-place-along-the-span)) |
| The phase arrangement and the voltages as given | the line's arrangement is the line's; a voltage-free circuit is the user's to set (0 kV) | neither; the governing case (a circuit voltage-free) is the user's ([above](#the-phase-arrangement-and-a-circuit-voltage-free)) |
| Fine tiles 2 m at profiles, 8 m under cuts and volumes | profiles are where limits are checked; cuts and volumes cover far more ground | cuts and volumes within some 3 % of the largest value on even ground |
| A floor over 2 GB refused | laptops of 16 to 32 GB; swapping would stall the computer | none (a run is refused, said) |
| The structures' steel off by default | it needs members (detail level 2 or 3) and time; it lowers the field beside the structures | **conservative** beside a structure; **NOT ON THE SAFE SIDE** at the steel itself ([above](#the-structures-steel-optional): tick *Structures' steel* there) |
| The nominal voltage when neither a voltage for the run nor the system's highest operating voltage is given | a value is needed; the highest operating voltage is the user's to give (no table of them is built in) | **NOT ON THE SAFE SIDE**, said in the result with the circuits concerned: the field is lower by \\( U_n / U_m \\) |
| The jumpers on by default | they carry the phase's charge near the structures | off: **NOT ON THE SAFE SIDE** near the structures ([above](#the-jumpers): keep them on) |
| Trees, buildings, people not modelled | not in the model | **conservative** away from them; **NOT ON THE SAFE SIDE** at their tops ([below](#what-is-left-out)) |
| DC systems left out | a static field with space charge needs another method | **NOT ON THE SAFE SIDE** near a DC system (said; [below](#what-is-left-out)) |

## Validation

Tests in the crate: the closed forms above; on the synthetic double
circuit the symmetry of a profile, the field proportional to the voltage,
3D against 2D at mid-span (within 10 %), a cut and a volume with their
isolines' and surfaces' distance off their levels; the earthed bar
(0.4 %); the V-valley (above).

**Against hvlbuzz** (hvlbuzz — *HVLBuzz 2.0* by Michael Kefeder, Gerhard Bräunlich and Joel Winiger (the authors its `Cargo.toml` names), © FKH, Switzerland ([fkh.ch](https://fkh.ch)); source [gitlab.com/fkh-ch/emc](https://gitlab.com/fkh-ch/emc); documentation [fkh-ch.gitlab.io/emc/hvlbuzz/index.html](https://fkh-ch.gitlab.io/emc/hvlbuzz/index.html); GNU General Public License version 3; an independent, open-source
program, built from its repository on 2026-10-29 — thanks to its authors
and FKH, see [Conductor surface gradient](surface-gradient.md#validation)): the 2D
charges and field on three cross-sections, 1 m above the ground — within
0.12 % on 380 kV bundles (one charge per bundle at its centre against
hvlbuzz's twelve round every subconductor), 0.003 % on single wires, with
and without an earth wire
([validation](../validation/textbook.md#the-2d-fields-against-hvlbuzz-benchmarkselectricalhvlbuzztoml)).

And the line's own profile: the example double circuit at
the middle of T1–T2, its 2D profile against hvlbuzz on the same
cross-section within 0.2 % at every point (tested; from the span's mean
cross-section it was 3.6 % low at the axis); the 3D profile's largest
value 0.6 % above hvlbuzz's on the plane under each point, 0.8 % on the
tiled floor. The 2D and 3D methods differ (the wires curve up away from
the middle, the next span adds its field), by up to 2–3 % within ±15 m of
the axis and more where the field is smallest.

**Not validated yet** against a published profile (to find: IEC 62110's
examples, CIGRE's brochures on fields of overhead lines, the NISV guide's
examples).

## Other lines: solved together

*Built 2026-11-24, in active development, not approved yet* (ROADMAP O17;
`ohl_electrical::joint`, used by the network's electric field check and
by the Electric field window on an offline working set's file:
[Checks on a working set](scoped-checks.md#electric-field)).

**Why not each line alone, added.** A line's charges depend on every
conductor near it: the other line's phases, held at their own voltages,
and its earth wires, held at zero, take charges of their own and change
this line's. Two lines' fields each computed alone and added by size are
therefore **not a proven bound** of their field together: an earth wire
of one line screens the other (the test `an_earthed_wire_screens`: the
field under a phase with an earthed wire 2 m beside it is below 90 % of
the phase's alone), and the change runs either way. So every line near
is put into **one system**.

**The system (charge simulation).** Every wire of every line near — a
bundle as its equivalent wire (radius
\\( r_{eq} = \sqrt[n]{n\,r\,R^{n-1}} \\), as above), each earth wire —
is cut into straight pieces of uniform charge per metre; each piece's
potential is held at its wire's voltage at one point on the wire's
surface at its middle (the matching point). The potential at a point of
a piece of unit charge per metre is the closed form

\\[ \varphi = \frac{1}{4\pi\varepsilon_0}\left(\operatorname{asinh}\frac{L-t}{\rho} + \operatorname{asinh}\frac{t}{\rho}\right), \\]

and the earth a perfect conductor: each piece's image, of opposite
charge, in the ground plane fitted under the matching point (the image
method; the quick ground model of the 3D field, exact for level or
evenly sloping ground). With \\( P_{ij} \\) the potential at matching
point \\( i \\) of piece \\( j \\) and its image,

\\[ P\,q = V, \\]

\\( P \\) real and dense, solved by LU with partial pivoting on all cores.
This is the charge simulation method of Singer, Steinbigler and Weiss
(1974) with line-segment charges; the image of a charge in a conducting
plane is Kelvin's (Maxwell 1873, ch. XI).

**Where it reaches, and the pieces.** For each profile the system takes
every wire within the field distance (500 m by default) in plan of the
profile's middle; pieces are 4 m near the middle and grow with their
distance \\( d \\) from it, \\( \min(\max(4, 0.15\,d), 60) \\) m — some 50
pieces per wire and kilometre. The wires beyond are left out (**NOT ON
THE SAFE SIDE**: their field is not in the result, so the real field can
be higher; a larger field distance takes them in — said in every result
with the distance, in the same words as the magnetic field's).

**The jumpers** (since 2026-11-25; before, the system left them out and
only this line alone in its own model had them): every line's jumpers,
as solved in the case, are wires of the system — each held at the
voltage of the section ending where it starts (else where it ends), a
bundle of that section's as its equivalent wire with the jumper's own
conductor (the section's when the library has not the jumper's; where
[routes take wires of their own](route-parameters.md), the version the
jumper is solved with: that of the section at its first end, since
2027-01-01, before that of the structure there). A
conductor at its phase's voltage is what a jumper is; the line alone
instead gives it its phase's charge per metre from the section's
cross-section (above). A jumper ending at no section's end has no known
voltage: left out, **NOT ON THE SAFE SIDE** (said: a conductor missing,
the field near it can be higher; join it to a section's end); a jumper
that does not solve: **NOT ALL CHECKED** (said). **Tested** on the
synthetic line, 2 m under each of its jumpers' lowest points: the line
alone in its own model with its jumpers against the joint system of the
line alone with and without them (`the_jumpers_in_the_joint_system_against_the_line_alone`):
alone 8.8–11.2 kV/m (3.1–4.9 kV/m with the jumpers off), the system with
the jumpers 7.8–9.3 kV/m (at most 16 % below alone: the line alone gives
the jumper its section's charge per metre, the system holds it at its
voltage near the earthed structure), without them 2.5–4.6 kV/m (72 %
below). The larger of the two models is kept (below), so near the
jumpers the result is the line alone's.

**By parts.** The system is linear in the voltages, so the charges and
the field are the sums of each **part**'s alone: a part is one line's
phases of one frequency at their voltages with every other wire at zero
(the other lines' conductors and every earth wire). One LU serves every
part (two right-hand sides each, the real and imaginary parts). At a
point each part gives a vector of three complex rms phasors
\\( \vec E_k \\) (the images' field taken in the plane under that point).

**The unknown phase angles.** The phase angle of one line's voltages to
another's is not known to the program. With part \\( k \\) turned by
\\( \theta_k \\),

\\[ |\vec E|^2 = \Big|\sum_k e^{j\theta_k}\vec E_k\Big|^2 = \sum_k|\vec E_k|^2 + 2\sum_{k<l}\operatorname{Re}\!\left(e^{j(\theta_l-\theta_k)}\langle\vec E_k,\vec E_l\rangle\right), \qquad \langle\vec a,\vec b\rangle = \sum_{c=x,y,z}\bar a_c b_c. \\]

Each cross term is at most \\( |\langle\vec E_k,\vec E_l\rangle| \\), so

\\[ |\vec E|^2 \le \sum_k|\vec E_k|^2 + 2\sum_{k<l}|\langle\vec E_k,\vec E_l\rangle| . \\]

- **Exact for two parts** (this line and one other line, one frequency
  each): one angle, and the cross term reaches its bound at
  \\( \theta_l - \theta_k = -\arg\langle\vec E_k,\vec E_l\rangle \\). The
  worst over the angle in closed form, no sampling (tested: no angle of
  3 600 above it, the best within a thousandth).
- **An upper bound for three or more parts** (said with the result: "an
  upper bound over their unknown phase angles"): the angles cannot always
  turn every pair's cross term to its largest at once. **Conservative.**
- **Never above the parts added by size**,
  \\( \big(\sum_k|\vec E_k|\big)^2 \\) (Cauchy–Schwarz,
  \\( |\langle\vec a,\vec b\rangle| \le |\vec a||\vec b| \\)) — and the
  parts are solved together, each with every other wire in place, so the
  screening is in them.
- Parts of **different frequencies** have no fixed angle: their rms adds
  as \\( \sum_k|\vec E_k|^2 \\), below the bound — conservative. A line with
  systems of two frequencies gives a part per frequency.

**The voltages.** Every line's phases at their systems' voltages: the
highest operating voltage where the line gives one, else the nominal
(**NOT ON THE SAFE SIDE**: the nominal is the lower, and the field
falls with it in proportion; give the highest operating voltage with the
system — said with the line's circuits); the Electric
field window's voltages for its own line's circuits where given. Earth
wires at zero; DC poles left out (said).

**The result at a point** is **the larger** of this line alone in its own
model (above: the charges from its cross-sections, the jumpers, the
ground plane under each point in the network's check, the window's
ground model in the window) and the lines solved together. The two
models differ (the system holds every wire, the jumpers among them, at
its voltage and takes every charge from the whole system, not from its
cross-section), and neither is let to lower the other: **conservative**
against either model alone.

### Cuts and volumes with the other lines

*Built 2026-11-25, in active development, not approved yet* (the
Electric field window on an offline working set's file).

- **A cut** is computed as a profile: its own system centred where its
  plane crosses the line's axis, the worst over the parts' phase angles
  at every point of its grid, each point the larger of this line alone
  and the lines together.
- **A volume** gets, beside this line's own surfaces, the surfaces of
  the same levels in the same box with **every line solved together**,
  drawn with them: a point is inside one or the other where the larger
  of the two fields is at or above the level, so the union is the
  larger of the two, as at a profile. Its run is cut into stretches of
  \\( 2 \cdot 4\,\text{m} / 0.15 \approx 53 \\) m, each with its own system
  centred on the run at its middle (`ohl_scope::electric::JointAlong`,
  solved once, when a point of it is first asked); every lattice point
  takes its stretch's system. Along the run a point lies at most 26.7 m
  from its system's middle, where the pieces are still the shortest
  (\\( 0.15 \cdot 26.7 = 4 \\) m): it sees the wires near it cut as finely
  as a profile's middle does. Points to the side of the run take the
  system as a profile's points to the side of the axis do (the same
  model; tested: a stretch's values equal, to the bit, a profile
  through the same points centred at the stretch's middle,
  `electric_field_along_a_run`).
- A stretch whose system cannot be solved (a wire at or below the ground
  in it) leaves this line's own surfaces there: **NOT ALL CHECKED**
  (said, with the stretch).

**Tested** (`ohl_electrical::joint`): two long parallel single wires over
level ground (220 kV at 12 m, 132 kV at 15 m, 9 m apart) against the
image method in 2D by hand — \\( p_{ii} = \frac{1}{2\pi\varepsilon_0}\ln\frac{2h_i}{r} \\),
\\( p_{ij} = \frac{1}{2\pi\varepsilon_0}\ln\frac{D'_{ij}}{D_{ij}} \\),
\\( q = P^{-1}V \\) per part — each part's field 1 m above the ground
within 0.5 % at 21 points across; the worst over the angle against 3 600
sampled angles; three parts' bound above every sampled pair of angles and
below the parts added by size.

## What is left out

- **A wire without a solution in the weather case** (its section or jumper
  cannot be solved): **NOT ON THE SAFE SIDE**, first in the result, with the
  sections, their distance in plan and the reason — left out are its charge
  and what it changes in the others'; it can be unsafe near it, where the
  real field is larger and the values can be far too low; what makes it safe
  is a solution for it. Every other wire of the line is taken, on whatever
  route: the run solves the whole line in its case first.
- **What the solve of the wires leaves out**, each said once where it applies
  (`ohl_clearance::solve_notes::of_field`; `ohl electrical` says the same as the
  windows). Below the wires the field is the larger the lower they hang; beside
  the line, on the side the wind blows to, the further it blows them out.
  **NOT ON THE SAFE SIDE** are:

  | Left out | Why the field can be larger | Safe |
  |---|---|---|
  | a structure giving under the wires' pull (rigid at every calculation level) | the wires of that span hang lower | a margin on the limit |
  | outer strands that go on taking compression, with a compression limit, a bird cage or a gap type past its knee point | the default model hangs lower | the default model, compression without limit |
  | the case's full ice (a local ice factor below 1) or, beside the line, its full wind (a local wind factor below 1); said only in a case that has it | lower, or blown further out | a study of the site that gives the factor |
  | the weight of a string that has none: a tension string, and in a case with wind a suspension string | a tension string droops, a suspension string swings less in the wind: the wires hang lower | the weight of the data sheet |
  | the wind on a suspension string that has no wind area; said only in a case with wind | the string swings further | the wind area of the string |
  | creep (the initial condition, or a wire type without creep data) | with the years the wires hang lower | *Max Sag* or *Creep*, with the maker's creep data |
  | the jumpers' tension and stiffness on clamps that hang on strings, with *An estimate* for the jumpers' loads (the default); the clamps named (since 2026-12-28) | a wire or jumper hangs lower, or swings further out: at points near a clamp up to 2 % on suspension strings and 0.2 % on tension strings at 20 kN, 8 % on a slack span of 1 kN ([the trial](clearances.md#what-it-changes-of-the-fields-the-tensions-and-a-measurement)) | *The jumper's own pull* |

  On the command line a line whose routes have different parameters is computed
  under the first route's only, and says so; the windows keep the largest.
- **Trees, buildings, fences and people.** Earthed objects shield the
  field: the field computed is **conservative** away from them and **NOT
  ON THE SAFE SIDE** at their tops — left out is the object, earthed,
  which draws the field onto itself; it can be unsafe on a roof terrace,
  a balcony or a tree top near the line, where the real field is higher
  than the open-ground value at that height; no setting models it, so
  what makes it safe is a separate assessment there (the NISV guide names
  balconies and roof terraces, 8.7.4, footnote 38, p. 74) or a margin. A
  building drawn in a cut or a cross-section view is shown, not modelled.
  Inside buildings the field is much weaker (the same footnote).
- **The structures' steel** unless asked (above).
- **The earth's resistivity**: the ground is a perfect conductor.
- **Space charge and corona**; **DC systems** — **NOT ON THE SAFE SIDE**
  near a DC system: left out is its static field (with space charge it
  needs another method); it can be unsafe because that field is then
  missing from the result; what makes it safe is a separate calculation
  of the DC system's field (the result says which systems were left
  out).
- **The charges' change by the steel** (the line's charges as without
  it).
- **Other lines** (crossings, parallel lines): in the line's own model
  never; solved together with it in the network's check and in the window
  on an offline working set's file ([above](#other-lines-solved-together)).

## Standards and sources

- BAFU, *Hochspannungsleitungen. Vollzugshilfe zur NISV* (2007, draft
  for trial), 8.7: the electric field is computed (measuring is not
  recommended) for the operating state of the largest field — the
  **highest operating voltage** (380 kV lines: 420 kV), the **largest
  sag** (the approved profiles' wire positions), and on a double circuit
  whose phasing compensates **one circuit voltage-free** — at the
  accessible place of the largest field, **1 m above the ground**
  (usually under the line where it is lowest; on a building's balcony or
  roof terrace where one stands near). In the program: the voltages per
  circuit (`--voltage CIRCUIT=KV`; a circuit voltage-free: `=0`, its
  wires then at earth potential), the weather case of the largest sag,
  the height (1 m by default); none of these is chosen for you.
- IEC 62110:2009, *Electric and magnetic field levels generated by AC
  power systems — Measurement procedures with regard to public exposure*.
- EPRI, *Transmission Line Reference Book, 345 kV and Above* (the
  charge simulation of line conductors over a conducting earth).
- H. Singer, H. Steinbigler, P. Weiss, "A charge simulation method for
  the calculation of high voltage fields", *IEEE Transactions on Power
  Apparatus and Systems* PAS-93 (1974) 1660–1668: the method of the other
  lines solved together (line-segment charges, matching points on the
  conductors' surfaces).
- J. C. Maxwell, *A Treatise on Electricity and Magnetism* (1873),
  vol. 1, ch. XI: electric images (W. Thomson's), the earth's image
  charges.
