# Calculation options

*Built, in active development (not approved yet).* **Project › Criteria ›
Calculation options…** in OHL-Design: how the line's wires are solved —
what jumpers put on their clamps, per what metre the ice and wind act,
how a section in the blocks shares its wire, how spans take local
conditions, how the structures hold the wires, the reference state of
the structures, the wind at an angle — and the memory a calculation may
take on this computer. Every choice but the memory is the **line's**:
kept with the project and in the line file (`solver`), so everyone
computes the same. OK makes **one command** (Edit › Undo takes it back);
every result made before it is out of date and solved again when needed.

The window scrolls; its OK and Cancel stay in view. Under each choice,
in grey, its **effect and its time**, measured on the example line or on
this computer ([Settings explain their effect](calculation-level.md#its-time-and-its-effect-beside-each-choice)).

![The Calculation options window: its Calculation options: user guide button; Jumpers on the clamps with An estimate (default) chosen and The jumper's own pull, the grey line on the jumpers of this line and the time measured; Jumpers on taps with The full loop (default); Ice and wind on the wires with Per stretched metre (default, exact) chosen; Sections in the blocks beginning; OK greyed and Cancel](../images/settings/calculation-options-1.png)

*The window as it opens: every choice at its default.*

![Further down: Sections in the blocks with Over sheaves (default); Local conditions on the spans with The worst of the two (default); Structures in the wire solve with Rigid (default, calculation level 2), Linear stiffness and Full structures, each with its time; Reference state of the structures beginning](../images/settings/calculation-options-2.png)

![The end of the window: the end of the Reference state of the structures with Solve and keep and Remove and the time; Wind at an angle on the wires unfolded with Projected area (default) and Cross-flow principle, the friction tick and the effect on a 300 m span; Memory one calculation may take 2.0 GB with this computer's memory; Memory for the ground and the LiDAR points 17.2 GB, half of it, with what they take now and the effect measured; Jumper cut lengths kept at most 1000000, with the cuts kept now, their memory and the memory at the most set; Server's photos and heights kept, at most 5.0 GB, with Empty](../images/settings/calculation-options-3.png)

*The reference state, the wind at an angle (unfolded for the picture)
and the memory.*

![Four small drawings: a jumper between two clamps with its weight shared to the ends (estimate) and its tension along it (pull); a wire element unstretched L0 and stretched L, the ice and wind per stretched metre; two spans over a sheave, equal tension on both sides and the string swung, against equal H with the string plumb; a span between two structures with factors 1.0 and 1.4, the span taking 1.4 (worst) or 1.2 (mean)](../images/settings/calculation-options-parts.svg)

*What four of the choices change.*

## Jumpers on the clamps

What the sections at a jumper's ends carry at their clamps (clamps
hanging from strings; a wire clamped to the structure leaves it to the
structure). The jumper itself is solved between its clamps either way;
the ruling-span method leaves jumpers out.

| Choice | Default | What it does — what changes | Time | Theory |
|---|---|---|---|---|
| **An estimate (default): weight, ice and wind** | ✓ | Each end carries the weight, ice and wind of the jumper up to its first helping string (half of it without). **Simplification:** shared by length only; the real pull also has a part along the jumper — an end's load can be higher or lower than the estimate (either side): little on tight spans, up to 28 % of a string's force on a slack one in a trial, where the wires can hang [up to 39 cm elsewhere, the jumper 79 cm](../theory/clearances.md#the-jumpers-loads-estimated). The checks of distances, strings, wire tensions and structure loads, the fields, the measuring tools and the reports of the wires name the clamps, NOT ON THE SAFE SIDE. A nearly taut jumper there is named [with the force missing from 1 kN on](../theory/jumpers.md#where-the-own-pull-is-missing). A jumper with an end on a post, on a point fixed to the structure or where no section ends has its own pull in the loads with this choice too, [since 2026-12-29](../theory/jumpers.md#where-the-clamp-cannot-give-way). | nothing more | [Jumpers](../theory/jumpers.md) |
| **The jumper's own pull** | | The force the solved jumper exerts on each clamp (its tension there, with its stiffness; not the moments of clamped ends); the sections and the jumpers solved in turn until the clamps no longer move. Exact for the forces. Sag to limits and the temperature limit solve each section alone and keep the estimate (said there). | about 3× (test line, 21 of 31 sections at jumpers) to 5× (a line where nearly every section ends at a jumper), the sections away from jumpers not solved again | [Jumpers](../theory/jumpers.md) |

The grey line says how many jumpers the line has and the times measured.

## Jumpers on taps

A jumper starting from a clamp on a span or on another jumper (a tap: a
hinge, forces only): what the wire it hangs on carries.

| Choice | Default | What it does — what changes | Time | Theory |
|---|---|---|---|---|
| **The full loop (default)** | ✓ | The jumper's own force at its tap put on the wire it hangs on, both solved in turn until the tap no longer moves. A jumper that hangs on another jumper: the estimate in the results, NOT ON THE SAFE SIDE and [said there](../theory/jumpers.md#jumpers-on-taps). | the wires at taps and their jumpers again, in two or three passes | [Jumpers on taps](../theory/jumpers.md#jumpers-on-taps) |
| **One calculation** | | The wire carries the jumper's estimate (weight, ice and wind up to its first support, half without), then the jumper is solved once: no loop. **Simplification** (either side), as the estimate above. | nothing more | [Jumpers on taps](../theory/jumpers.md#jumpers-on-taps) |

## Ice and wind on the wires

Per what metre of the wire the finite elements carry the ice and the
wind (the own weight is per metre of unstressed wire either way: it is
conserved).

| Choice | Default | What it does — what changes | Time | Theory |
|---|---|---|---|---|
| **Per stretched metre (default, exact)** | ✓ | Ice and wind act on the conductor as it is, longer by its elastic strain: each element carries them times its stretch L/L₀, found by a fixed point. | three solves in practice (each later one a few iterations) | [Ice and wind per metre of the stretched conductor](../theory/wirefe.md#elastic-catenary-element) |
| **Per unstretched metre (as other programs)** | | About T/EA (0.1 %) less ice and wind than the conductor carries: slightly less sag and swing. A warning in the window; results say which was used. **NOT ON THE SAFE SIDE** — *left out:* the stretch of the wire under the ice and wind; *why it can be unsafe:* sags and swings are a few millimetres smaller than they are, so a clearance can be that much smaller than shown; *what makes it safe:* the default (per stretched metre), or a margin of that size on the clearances. For comparing with other programs only. | slightly less | same |

The effect on the example line: iced and windy cases about +0.03 to
+0.07 % on the tension, sags within a few millimetres; still air the
same either way. The closed forms (ruling span) always take the
stretched metre.

## Sections in the blocks

How a section in the blocks shares its wire between its spans in each
weather case (its length is the same either way: every span sagged at
the stringing tension with the strings plumb).

| Choice | Default | What it does — what changes | Time | Theory |
|---|---|---|---|---|
| **Over sheaves (default)** | ✓ | The wire runs over a frictionless sheave at every suspension clamp: the tension along the wire is the same on both sides, the strings swing along the line to balance. **Simplification:** the sheave's radius and friction left out. | a fixed point of the rolling (≤ 1 µm) | [In the blocks: over frictionless sheaves](../theory/sagtension.md#sagging-outputs) |
| **Simplified (equal H)** | | Every span the same horizontal tension, the strings plumb along the line (the model before 2026-10-25). **Simplification** (either side per span): on unequal or inclined spans the spans' tensions differ from the sheaves' by the load per metre times the difference of their ends' heights above their low points. | the same | same |

The effect on the example line: the spans' horizontal tensions within
about 0.6 %, sags within about 4 cm, clipping offsets within about 1 mm.
Clipped-in sections are not affected.

**NOT ON THE SAFE SIDE: over sheaves, a section too slack.** Where a span hangs
by more than about a fifth of its length, the sharing over the sheaves can end
with less wire than the section is strung with: it hangs higher than strung.
Such a section counts as [not
solved](terrain.md#a-section-too-slack-for-its-suspension-clamps) in the views,
the tables, the checks, the loads and the charts; *Simplified (equal H)* solves
it as strung.

## Local conditions on the spans

How a span takes the local conditions of its two structures (Structures
table: wind static, wind clearance, wire ice) **in a check with Use
local conditions ticked**. A structure without a factor counts 1; a
span's own local winds and local ice (Sections table) are kept.

| Choice | Default | What it does — what changes | Time | Theory |
|---|---|---|---|---|
| **The worst of the two (default)** | ✓ | Each span takes the larger factor of its two structures. **Conservative.** | none here | [Local ice and local conditions](../theory/wirefe.md#local-ice-and-local-conditions) |
| **The mean of the two** | | Each span takes the mean of its two structures' factors: a span between a sheltered and an exposed structure halfway. **NOT ON THE SAFE SIDE** — *left out:* the worse structure's factor on the whole span; *why it can be unsafe:* the wind or ice near the exposed structure is taken lower than the study gave there, so loads, sags and swings can be larger than shown; *what makes it safe:* the worst (default), unless a wind or ice study shows the mean holds for the span. | none here | same |

The grey line says how many structures give local conditions. The
effect: only on the spans between two structures with different
factors, and only in the checks with Use local conditions ticked (the
views and tables show the weather cases as written); such a check
solves its weather cases again with the local conditions (its switch's
hover shows the time measured).

## Structures in the wire solve

**Rigid (default, calculation level 2)**, **Linear stiffness
(calculation level 3)**, **Full structures (calculation level 4)**, with
the **(?)** listing the structures that stay rigid and, beside each
choice, its time and effect on this computer: [Structures in the wire
solve (calculation level)](calculation-level.md#the-three-choices);
theory: [Structure flexibility in the line solve](../theory/structure-flexibility.md#rigid-level-3-level-4).

## Reference state of the structures

A weather case the structures are solved in once (at level 3, or 4 when
Full structures is chosen above) and **kept**: the structures are then
drawn deflected as in it, and every rigid solve takes their attachment
points as moved there — e.g. the survey day's temperature and wind, to
make the model match a LiDAR scan. In the warning colour: model the
towers from their design plans, not from scanned positions (a scanned
lean would be counted twice).

| Control | Default | What it does | Theory |
|---|---|---|---|
| **Reference case** | — none — (the structures as drawn) | The weather case of the reference state. | [The reference state of the structures](calculation-level.md#the-reference-state-of-the-structures) |
| **Solve and keep** | | Solves the structures in that case and keeps the state with the line: **its own command** (undone as one), at once — not on OK. A spinner and **Stop** while it runs. | [The reference state and the linearisation](../theory/structure-flexibility.md#the-reference-state-of-the-structures) |
| **Remove** | | Takes the kept state away (its own command). | same |

The grey text gives its time (measured on the example line and on a
longer line) and says that no weather case is solved at the click —
each is solved again when it is needed.

## Wind at an angle on the wires

Folded by default. For weather or load cases with a **wind direction**
other than across the line (Weather cases: Wind direction). Cases
without a direction, or from the right or the left, keep the across rule
and are not affected.

| Control | Unit | Default | Allowed | What it does — what changes | Theory |
|---|---|---|---|---|---|
| **Projected area (default)** | choice | ✓ | | The force normal to the wire on the area it shows to the wind, q·D·sin θ (SIA 261 Table 74 for round bars). **Conservative** against the cross-flow principle. | [One wind at an angle: the load per span](../theory/wind.md#one-wind-at-an-angle-the-load-per-span) |
| **Cross-flow principle** | choice | | | The force of the wind's speed normal to the wire, q·D·sin² θ: lighter. **NOT ON THE SAFE SIDE** — *left out:* the larger projected-area force; *why it can be unsafe:* at 45° to the wire it gives 2250 N where the projected area gives 3182 N on a 300 m span of a 30 mm wire at 500 Pa — loads and swings at an angle smaller than they can be; *what makes it safe:* the projected area (default), unless the source you design to prescribes the cross-flow principle. | same |
| **Friction along the wire, c_t** | — | off | 0 – 10 | A force along the wire, c_t · q · D · cos² θ, from the wind's part along it. The coefficient is yours to give from a source: the program gives no value. On: a longitudinal load on the structures from a wind along the line. | [Friction along the wire](../theory/wind.md#friction-along-the-wire-option-off-by-default) |

The effect, in grey: a 300 m span of a 30 mm wire at 500 Pa — across
4500 N either way; at 45° to the wire 3182 N (projected) or 2250 N
(cross-flow). Time: none, the same solve.

## Memory (every project, this computer)

| Control | Unit | Default | Allowed | What it does |
|---|---|---|---|---|
| **Memory one calculation may take** | GB | 2 | 0.5 to ¾ of this computer's memory | The electric field on the tiled floor: a floor needing more is refused before the run starts (coarser tiles, a smaller width or reach, or the plane under each point). Larger: finer tiles allowed, but the computer slows down or stops once the memory runs out. **Kept for every project on this computer**, taken at once (not on OK, not undone). Beside it: this computer's memory and the most offered. [Electric field](electric-field.md) |
| **Memory for the ground and the LiDAR points** | GB | half of this computer's memory | 0.5 to ¾ of this computer's memory | What the ground made from LiDAR points and the points drawn may take together. Lower: the 3D view draws a coarser share of the points, and says so. **Only what is drawn changes, never a result** ([below](#the-memory-for-the-ground-and-the-lidar-points)). Beside it, in grey: what both take now, how many points may be drawn, and what the whole program takes now (macOS and Linux, asked every 10 s while this is open); **Default** takes it back. Also on the [Level of detail page](desktop-app.md#the-level-of-detail-page). **Kept for every project on this computer**, taken at once. |
| **Jumper cut lengths kept at most** | cut lengths | 1 000 000 | 1 000 to 100 000 000 | A jumper given by its sag is cut once (its length found in still air) and the length kept until something it depends on changes. About twice the jumpers of the largest line solved are kept (at least 20 000), never more than this number; when full, the least recently used are dropped. **Only the time changes, never a result**: a cut dropped is made again, the same length. Lower: less memory; on a model with more jumpers than kept, the cuts dropped are made again in the next weather case — about 2.5–3 ms per jumper (the cores side by side) (measured: the second weather case of the 2 000-pylon synthetic country 4.4 s with its cuts kept, 20.7–20.9 s with every cut made again). Higher: only for models of more than 500 000 jumpers. The memory: 42–50 bytes per cut kept (the default at most about 70 MB; the 12 000-pylon country's 43 041 jumpers 2.2 MB). Beside it, in grey: the cuts kept now, their memory, the limit for the largest line solved and the memory at the most set. **Kept for every project on this computer**, taken at once. On the command line: `--jumper-cuts-kept N` before or after the command. [Jumpers](../theory/jumpers.md#cutting-a-jumper-given-by-its-sag) |

### Disk (every project, this computer)

**Server's photos and heights kept, at most** (5 GB; 0.1 to 1000 GB) and **Empty**: the aerial photos and
heights of a [network's server](server-background.md#in-ohl-design) that were looked at. What each does, and
what may stand below: [The tiles kept on this computer](server-background.md#the-tiles-kept-on-this-computer).
Pictures only: never a result. Kept for every project on this computer, taken at once.

### The memory for the ground and the LiDAR points

One limit for both (built 2026-12-25, in active development, not approved
yet), given out in this order:

1. **The ground near the routes worked on**, about 9.5 MB for each piece of
   1 km. It is never coarsened: the checks take it. Where it alone does not
   fit, it is not made: the status bar and every check say how much it would
   take, and no check runs. Tick fewer routes in **Versions › Working on…**
   or set more memory; it is then made without opening the project again.
2. **The ground elsewhere**, made when something asks for it: let go beyond
   1.45 GB, or beyond half of the limit where that is less, and made again
   when it is asked for, the same to the last digit. The ground along what
   the **profile** shows is kept with that of the routes worked on; where
   both do not fit, the profile draws the line without it and says how much
   it would take (every alignment of a country at once, say): show a
   route worked on, or set more. No check depends on it.
3. **The LiDAR points of the 3D view** get the rest, about 68 bytes for each
   point drawn (45 in memory and on the graphics card, half as many again
   kept), always at least 500 000 points. Where fewer fit than the
   [point budget](desktop-app.md#point-budget) asks for, the view draws the
   coarser level of the farther places and says so at its top left.

The checks read their points from the project by place, every one, whatever
the view shows: the same check gives the same numbers at any limit. An
imported surface in one part is counted but never refused. What a check
holds while it runs, the network itself, its solved weather cases and the
backgrounds are not counted.

**What the program holds now** stands in grey under the setting: the ground,
what work that is running holds of it besides, the points, and the whole
program as the system counts it, with what was moved to the disk. Nothing is
let go only because the window rests or another tab is shown: what is held
stays within the limit, and is there when it is looked at again. For a moment
after other routes are ticked the ground before and the one after are both
held, at most twice the limit. Closing the project frees all of it.

Measured (2026-12-26) on an invented line whose routes worked on have 88
pieces of ground, a point budget of 60 million, 6.5 million points in view:

| Memory set | Ground | Points drawn | The view says it |
|---|---|---|---|
| 0.5 GB | refused (it would take 0.8 GB): no check runs | 6.5 million | no; the status bar says that the ground was refused |
| 1 GB | all 88 pieces | 2.4 million | yes |
| 2 GB, 8 GB | all 88 pieces | 6.5 million | – |

### The jumpers' cut lengths kept between runs

Finding the length of a jumper given by its sag takes most of the time of
opening a large line. Since 2026-12-16 the lengths found are kept on this
computer, so the next opening takes them instead (a network of 8 036 such
jumpers opens in OHL-Design in 11 s instead of 41 s, the second time).
Nothing has to be set.

- **Where:** one file, `jumper-cuts.bin`, for every project, in the
  system's cache folder: `~/Library/Caches/OpenOHL` on macOS,
  `%LOCALAPPDATA%\OpenOHL\cache` on Windows, `~/.cache/openohl` (or
  OpenOHL's folder in `$XDG_CACHE_HOME`) on Linux. Nothing is written into
  a project or beside it: a project on a read-only or network disk opens
  as any other.
- **Shared:** a length is found by everything it depends on, not by its
  project. A copy of a project or another version of it finds them too,
  and OHL-Design and `ohl` share them.
- **Never another result:** what a length depends on changed, another
  version of OpenOHL or a program built from other code, a damaged file:
  the jumper is cut again. Deleting the file costs only that time.
- **Size:** 24 bytes per length, at most 250 000 lengths (6 MB); beyond,
  the ones not used for longest go.
- **When:** OHL-Design writes it when it saves its settings (every 30 s
  when something is new, and at its end), `ohl` at the end of a command.
- **Another file, or none:** `--jumper-cuts-file FILE` on the command
  line, before or after the command, or the environment variable
  `OHL_JUMPER_CUTS_FILE` for both; `off` in place of a file keeps none.

### The grounds made from LiDAR points kept

A project without a terrain surface takes its ground from the LiDAR points
of the ground classes: the lowest point of each 1 m cell within the corridor
of the spans, joined to triangles ([Ground from LiDAR](terrain.md#ground-from-lidar)).
For a line of 175 million points that is some 18 million triangles, and most
of the time of opening it. The ground made is kept on this computer, and the
next opening takes it instead of making it again. Nothing has to be set.

- **Where:** a folder `grounds` beside `jumper-cuts.bin` (above), one file
  for each piece of 1 024 m of the ground
  ([The ground in pieces](../theory/terrain.md#the-ground-in-pieces)). It may
  be deleted at any time: that costs only the time to make the ground again.
- **Never another ground:** a piece is found by the stored points themselves
  (a fingerprint of their data near the piece), the corridor, the cell, the
  longest side and the version of OpenOHL and the code it was built from.
  A point changed, withheld or added, or a span moved: the pieces near it
  are made again, the others are taken. A file damaged or cut off is noticed by its checksum and made again.
  The ground taken is the one made, to the last digit (tested).
- **Size:** 24 bytes per point of the ground and 12 per triangle (about
  450 MB for the line above), at most 10 GB in all; beyond, the pieces not
  used for longest go.
- **Another folder, or none:** the environment variable
  `OHL_GROUND_FOLDER`; `off` keeps none.

## The buttons

| Button | What it does |
|---|---|
| **Calculation options: user guide ↗** | Opens this page. |
| **OK** | Keeps the line's choices: one command. Greyed while nothing changed or when the project is read-only (said in red). |
| **Cancel** | Closes; the line's choices stay as they were (the reference state and the memory are taken at their own click). |

## In the line file

`solver.jumper_loads` (`estimate`, `pull`), `solver.taps` (`loop`,
`once`), `solver.loads_per` (`stretched`, `unstretched`), `solver.blocks`
(`sheaves`, `equal_h`), `solver.local_spans` (`worst`, `mean`),
`solver.structures` (the calculation level), `solver.wind.law`
(`projected`, `cross_flow`) and `solver.wind.friction`
([Line files](line-file.md)).
