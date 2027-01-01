# Foundations (ohl-foundation)

`ohl-foundation` is the command line of OHL-Foundations. It is in active
development and not approved yet. It is a calculator: it gives forces and
other values, never a verdict, and it holds no value of any standard.
The program [OHL-Foundations](foundations-app.md) does the same in a window, with the
foundation in 3D.

## The loads on the foundations

```bash
ohl-foundation loads examples/tutorial-structures/tutorial-pole.ohls -o pole-loads.json
```

Solves the load cases of a structure (`.ohls`) and writes what it puts on
its foundations, per load case and foot. Without `-o` the file goes to the
output.

| Option | What |
|---|---|
| `--sections FILES…` | Cross-section libraries (`.ohlsec`) or folders. Default: the folder `Sections` beside the file |
| `--table FILE` | A load table (CSV) as OHL-Structure writes it, for loads that come from a line. Default: the file's own load cases, without values from a line |
| `--made-cases FILE`, `--line-values FILE` | The load cases a design code's plugin [made for the placed structure](structure-made-cases.md), and the line's values they were made from ([below](#load-cases-made-by-a-design-code)). The line's values alone say where the structure stands, for a ground with [boreholes by coordinates](#several-boreholes) |
| `--loads-at N…` | Each made load case solved under `N` times its loads too, for structures that bend; a norm plugin needs no such entry |
| `--extension NAME` | The height extension the structure stands on |
| `--case NAME` | This load case only |
| `--end-releases`, `--bolt-slip` | The joint options of level 4. Each load case is then given twice, with and without them: use both |

**How to read it.** The forces act *on the foundation*, along the
structure's axes: x to the right of the line, y ahead, z up. A positive
`Fz` pulls the foundation out of the ground, a negative one pushes it down.
Forces are in kN and moments in kN m on the screen, in N and N m in the
file. A moment is about the foot itself: a horizontal force turns the
foundation further below it.

**INCOMPLETE** marks a load case with loads missing (a value of the line, a
member's area, also of an extension's members since 2026-12-29): the forces
are too low by them. **NOT SOLVED** names a load
case without a result, **OPEN** one that [on feet that give](foundations-app.md#a-foot-at-its-resistance)
fails, has a foot at its resistance or has no result. None is left out of the file.

**Equipment** on the structure (since 2026-12-27; built, in active
development, not approved yet) is in the loads, its weight among the
structure's own. Each load case is then given with it and without it (*without
its equipment*), a pole's in every way its weight, its ice and the wind on it
can act: use all of them, a lighter structure can pull a foot out more.

A pole has one foot, `pole`, at its ground line. A pole standing on an
extension, and a structure with both members and a pole, are refused with
the reason.

A load case may carry a `clause`: the clause of an ordinance or standard it
stands for, in the words of whoever made it. Load cases made by a design code
have one; for others it can be written into the file. It comes back in the
results and the report.

### Load cases made by a design code

```bash
ohl-foundation calculate --foundation S12.ohlfo --ground S12.ohlgr \
  --structure S12.ohls --made-cases S12.ohls.S12.made-cases.toml \
  --line-values S12.line-values.json --norm my-norm -r report.html
```

`--structure` takes the structure itself in place of a loads file, with the options of
`loads`. `ohl-foundation loads` with the same options writes the loads only.
`--feet-give` solves it [on feet that give](foundations-app.md#feet-that-give) too (with `loads`:
`--foundation` and `--ground`), `--feet FILE.ohlfm` with [how far its feet have
moved](foundations-app.md#feet-that-have-moved), for a structure in no line.

- **The code's factor is taken off, and said.** A design code puts one factor on every
  load of a case. The loads come without it, and the number stands beside them
  (`own_factor` in the file). **They are then loads without a margin.** Whether the
  factor belongs on a foundation is for the norm to say: a plugin can put it on again.
- **Cases beyond the code** (groups a plugin adds, *Cases beyond the code* in its window)
  are checked like the others. Their clause says it: *…, beyond the code: G1*, so that
  a norm does not take one for a case the code asks for.
- **Structures that bend.** Under larger loads a slender pole gives its foundation more
  than in proportion. So the structure is solved again under every factor the norm puts
  on its loads, and the larger counts. The report shows that solve as a load case of its
  own: *wind (under 1.2 times its loads, divided by 1.2)*. The notes say how much more
  than in proportion it is.
- **Without a norm** nobody knows the factor: give one or more with `--loads-at`.
- **From a loads file** (`--loads`) the structure cannot be solved again. The factors are
  then put on what the feet got: **NOT ON THE SAFE SIDE** for a structure that bends.
- The extension, the legs and the moved feet are those of the line values. Load cases
  made from another state of the line are refused: make them again in OHL-Structure.
- **A type of structure to be looked at again.** Where the wires are others than those
  the type was confirmed for, the cases are checked and the notes say **NOT ON THE SAFE
  SIDE**, with the reason ([After Create](structure-made-cases.md#after-create)). So too
  for a file from before 2026-12-23, until OHL-Structure has opened the structure once
  with the plugin.

## Calculating a foundation

```bash
ohl-foundation calculate --foundation examples/foundations/block.ohlfo \
  --ground examples/foundations/gravel.ohlgr --loads pole-loads.json \
  -o results.json -r report.html
```

Calculates a pole set in the ground, a block under one foot or a footing under each
leg for every load case, by each published method whose values are given
([theory](../theory/foundations.md)).

| Option | What |
|---|---|
| `--foundation FILE`, `--ground FILE`, `--loads FILE` | The three inputs: `.ohlfo`, `.ohlgr`, and the file `loads` writes |
| `--rotation-limit TAN` | The largest rotation allowed, as a tangent, from your project or norm. There is no default: without it rotations are given without a ratio |
| `--rotation-limit-source TEXT` | Where that value is from, for the report |
| `--norm PLUGIN[/METHOD]` | Check it by a norm plugin ([below](#checking-by-a-norm)). More than once: each on its own |
| `-o FILE` | The results (JSON) |
| `-r FILE` | The report: one HTML page to print or save as PDF |
| `--governing-only` | In the report, of each method only the load case that governs, and each one above the limit or without an answer; of forces that nothing is compared with, those with the largest and the smallest of each. All are calculated |
| `--slope` | [The slope as a whole](foundations-app.md#the-slope-as-a-whole) too: the body of ground that slides first, with the foundation on it or right beside it, and F. Seconds to minutes; how far it is goes to the terminal |
| `--slope-minutes MIN` | The longest one search for it takes. Without it: four times the estimate, and 5 minutes at least; both are said before the search. Over it there is no F as a result, only the lowest found so far. On a slow computer, type it |
| `--parts FILE or FOLDER …` | The libraries the foundation [names entries of](#a-library-of-parts-ohlfparts), in place of those beside it |

**How to read it.** Each method names its governing load case and **demand /
limit**: the loads over the resistance along them, 0.5 being half used. It is
**no verdict**: no factor on loads, ground or resistance is in it unless it is
already in your inputs. *Failure* methods give the load at which the ground
gives way; *rotation* methods how far the foundation turns while it does not;
*for comparison* governs nothing. In clay read Broms and Hays together: the
lower resistance counts.

**No resistance** is worse than every ratio: the method finds no equilibrium for
that load. For a pole it then governs, whatever ratio another method gives. Where
the methods do not agree on whether the ground holds, a line says which holds it
and which does not, with both numbers. In sand that is mostly Broms' formula
against [the ground in equilibrium](../theory/foundations.md#the-ground-in-equilibrium):
the first leaves out the depth the force behind the toe needs, and holds up to 1.7
times as much. **What can be done:** set the pole deeper or wider, or have a load
test; a design code that asks for Broms' formula alone leaves such a pole *not judged*.

**A pole in the ground is calculated twice on springs**, rigid and bending. The
bending one needs its bending stiffness, from the foundation's file or from a
structure whose pole has an `elasticity`. It gives the shift, the rotation, the
largest moment and the largest horizontal force with their depths; the report
draws them by depth. *Rotation over the rigid pole's* says how much the rigid
calculation leaves out: near 1 either will do, above it take the bending one.
The ground beside a bending pole gives way at the pressure it can carry; the
result says over which part of the depth, and how many times the loads (λ) it
would hold in all. **A load it cannot carry gets no number, only the reason.** The
largest moment can still be up to a fifth too small in clay and a tenth in sand, the shift
more ([measured piles](../theory/foundations.md#the-springs-that-yield-against-measured-piles)).
The summary and each load case say by how much, and what makes it safe.
The **stiffness at the surface** (in the results `head`: force and moment per
shift and lean) is for a structure standing on the pole; nothing takes it yet.

**A footing under each leg** (`[footing]`) goes through four failure methods per foot and
load case: pulled up, ground under the pad, sliding, tipping. *Demand / limit* is then the pull
over the resistance, the push down over what the ground carries, and so on, with the values
between beside it. *The structure as a whole* comes last: how near all footings together are
to letting it tip over. Read it beside the pull on each leg, never instead of it.

- **The ground beside a pad** counts by half against sliding and tipping of a leg that
  presses, where the site allows it. The table then says for example *0.05 (0.06 without the
  ground beside it)*. Take the second where that ground may go, or where the structure does
  not bear the movement given with it (a centimetre or two). If it is not counted, the
  method's assumptions say why; most often `dug_away_to` is missing.
- **A leg that pulls** hardly presses on its base. A ratio above 1 in sliding or tipping
  then says what the base alone takes, not that the structure fails: a very large one means that
  hardly anything presses. The answer says so with the feet and what helps. *No answer* means that
  nothing presses there at all. Look at *Pulled up* and *The structure as a whole* instead,
  and show separately that the ground beside takes the horizontal force
  ([why](../theory/foundations.md#a-leg-that-pulls-and-hardly-presses)).

- ***Settlement, rise and tilt of the footing*** needs the ground's `stiffness` and
  `poisson_ratio` in every layer under the base. *s* is how far the pad's middle goes down under
  the structure's loads (below 0: up), *tan α* its tilt. *Tilt of the structure* says how the
  plane through the feet leans (*tan ω*), the largest difference between two feet (*Δs*), and how
  far one foot is out of the plane of the others (*Δt*): that one bends the structure. No limit
  is in OpenOHL: `--rotation-limit` sets one for the tilts. The numbers are as good as the
  stiffness: give one for the pressure the loads bring, and calculate the softest ground too. A
  pulled footing needs centimetres of rise before it holds all it can ([how](../theory/foundations.md#how-footings-settle-rise-and-tilt)).
  *No answer* for a foot that is lifted off its base: give the `subgrade_constant` (or
  `subgrade_at_2m`) and `dug_away_to`, and its tilt between the ground beside is calculated.

**A footing on micropiles** (`[[footing.pile]]`, [below](#micropiles)) goes through seven
failure methods: what the ground holds on the piles, their steel and grout, their buckling, axial force
and bending together, the pull with the piles, and the ground under the pad and sliding with the pad's
share. Pad and piles share the load by their stiffness; the resistances are never added
([theory](../theory/foundations.md#footings-on-micropiles)).

- *The worse of two: the groundwater down at the underside* on a load case: without the water's
  lift the footing weighs more, and that governs there. Every footing's pressing methods are
  calculated with the water high and low
  ([why](../theory/foundations.md#separate-footings)).
- The table names the pile nearest to its limit, its force and how far its head goes in or out.
- *Ratio with a pad that carries nothing* is what the piles would have to hold if the ground
  under the pad settled away. In soft clay take that one. Clay that still settles also drags the
  piles down, and that force is not calculated
  ([when to watch for it](../theory/foundations.md#who-takes-what)).
- *Ground under the pad* above 1 with piles below 1: the pad gets more by its stiffness than the
  ground under it carries. Make the piles hold the whole load and say so with
  `pad_carries = false`; the pad then has nothing to show.
- *Horizontal force the piles do not take*: upright piles take none along their axes. The pad
  then has to hold it with its small share of the push, and the ratio in *Sliding* is often
  above 1. That is for comparison: *Piles: axial force and bending together* shows whether the
  piles hold that force alone.
- *Piles: axial force and bending together* is often the method that governs, by the bar alone
  below a casing or without one. What helps: a casing over the length that bends (the result
  gives the depth), raked rows, `head = "fixed"` where the piles reach far enough into the pad.
  Take the casing out of the example: the bar alone does not get through the soft clay.
  *No equilibrium* means that the ground beside gives way or a pile buckles.
- *Piles: buckling in the ground* above 1: heads that cannot turn in the pad, a casing that goes a metre or more on into the firm ground, or more
  piles. Heads that turn freely, or of which nobody said whether they can, let the pad go aside and a pile buckle sooner, most of all with a short casing that ends where
  the firm ground begins. Let the piles reach far enough into the pad to be held there, show it, and give `head = "fixed"` (page Measures, *Its head in the pad*).
  How near the borders between the layers are known counts too: `borders_within` in the ground's file, 0.5 m without it
  ([how](../theory/foundations.md#buckling-in-the-ground)).
- On a slope or between boreholes each pile bends and buckles in the ground [along its own
  axis](../theory/foundations.md#axial-force-and-bending-together) too, and the worse counts. A raked pile can leave its casing in a soft layer that
  ends higher up below the foot. Give the way the slope falls to (`slope_direction`): without it 16 ways are calculated and the worst counts, which takes longer.

```bash
ohl-foundation loads examples/tutorial-structures/tutorial-pylon.ohls -o pylon-loads.json
ohl-foundation calculate --foundation examples/foundations/pad-footing.ohlfo \
  --ground examples/foundations/gravel.ohlgr --loads pylon-loads.json -r report.html
```

On micropiles through soft clay: `pad-on-micropiles.ohlfo` on `clay-over-gravel.ohlgr`. On a hillside with
layers that slope: `pad-footing.ohlfo` on `hillside.ohlgr`; between three boreholes: `boreholes.ohlgr`. On a bank that gets steeper below, with `--slope`: `block.ohlfo` on `stream-bank.ohlgr`.

**Feet tied together:** two by two, `paired-feet.ohlfo`; all four, `closed-frame.ohlfo`,
with its bars `closed-frame-with-bars.ohlfo`; pads with thin tie beams,
`pad-with-tie-beams.ohlfo`. All on the same gravel.

- Every method of a footing then has **its share** of the loads, not the load of its leg. *Which loads
  are used where* in the report lists it.
- *Forces in the frame's beams*: the moments, shear, axial force and twist the beams have to be
  designed for, with the place of each, and the moments drawn round the frame. **Whether the beams
  hold is not calculated.** The footings' shares are right only with beams that do.
- *The worst of 184 states* on a load case: ground soft and stiff, also soft under some footings and stiff under the others, beams cracked and uncracked, the
  base sliding or holding, water at nine levels from its highest down to the underside ([why](../theory/foundations.md#footings-tied-by-beams)); 64
  where all is dry. Without the stiffest value of the ground there are fewer, and the report says what is missing. Up to 352 where the water does
  not stand as high over the underside of each footing: it is then high under some and low under the others, each way round, and the load
  case names the feet: *water at its highest under …, down at the underside under …*.
- *How far apart* `stiffness` and `stiffness_upper` are counts for much: a foot on the soft end beside one on the stiff end can nearly double what
  bends the beams, or leave no equilibrium at all, and the load case names the feet. A borehole at every foot can bring the two values nearer together.
- *With no level in between*, only where the water does not stand as high over each underside: these states know it only at its highest and
  down at the underside. A footing about to come up can make a level between them the worst. Calculate again with the water at some
  levels in between.
- A norm plugin that does not know frames gives no pass: the beams are listed as not judged.

**Not calculated** names the value a method misses. Lines starting with **NOT
ON THE SAFE SIDE** say what is left out, why it can matter and what makes it
safe. Among them always: the strength of the pole or concrete, for which the
report gives [the largest moment](../theory/foundations.md#the-largest-moment-in-the-pole) below the surface. A
check of the pole that ends at the ground line does not know it: compare it with what the pole takes at that depth. For a block the rotation comes
with the ground pressures at it, beside what the ground can carry. No open load
test of a block foundation was found to hold these results against.

The report repeats every input with its origin and lists what has to be
confirmed at the site.

## Checking by a norm

The calculator knows no norm. A plugin brings one: its factors, its limits, and the
verdict (built 2026-12-22, in active development, not approved yet). None comes with
OpenOHL yet. The one below has invented rules, to see how it works. **It is no norm.**

```bash
ohl-foundation calculate --foundation pad.ohlfo --ground gravel.ohlgr \
  --loads pylon-loads.json --norm foundation-check-example/example-apart -r report.html
```

The plugin is looked for in the folder `Plugins` beside the foundation file, then in
your plugin folder. A file `Plugins/<plugin>.toml` holds its settings, if it has any.

**How to read it.** The check comes to one of three:

- **KEPT**: every clause judged is kept and nothing is open;
- **NOT KEPT**: at least one clause is not, with how far (*usage*, 100 % is the limit; just over it with the digits that show it,
  *100.02 %*, and so the demand beside its limit, a ratio above 1, *1.004*, and
  an F of the slope below 1, *0.9996*);
- **NOT JUDGED**: nothing is broken, but something could not be judged. **This is no
  pass.** The lines under *Not checked* say what, each different thing once with its feet and load cases, and what to do: a load case without a result or with loads
  missing, a load case the norm asks for and does not find, a value of the ground nobody
  gave, the ground or the micropiles where the norm judges only the concrete, or not every way they can fail.

**What is inside the concrete** (the leg's hold, chimney, pad, block, the beams between footings, how a slab bends): a norm
may judge it, with its factors on the loads as for the ground. One rule for all of these parts: each one
the norm does not judge is named in the outcome's own line, *not judged by this code: …*, and is not shown
to hold. (A slab under all legs is always named: its moments are given, its strength is not judged yet.) If it judges none, the line says *KEPT for the ground, …*. The invented `example-apart` judges
them (its clauses E 7 to E 10), `example-whole` and `example-back-on` do not, `example-concrete` judges nothing else, to show
all three.

The report shows each **situation** of the norm with its own calculation: the factors on
the loads, every value of the ground before and after its factor with the clause, and the
results with them. The results without any factor follow behind.

- **The structure's own weight apart.** Many norms put a smaller factor on a weight that
  helps. `loads` writes what of the forces is from it (`of_weight`). A file written before
  2026-12-22, or of a structure solved without its weight, does not say it: the check then
  tells you so and does not pass. Run `loads` again, with `self_weight = true`.
- **NOT ON THE SAFE SIDE**: the factors are put on what the structure gives its feet. One
  that leans under load gives more than in proportion. Not so for [load cases made by a
  design code](#load-cases-made-by-a-design-code) with `--structure`: they are solved
  again under each factor. Else load cases that hold the factors already are better, where
  the norm has them.

## Checking files

```bash
ohl-foundation check site.ohlgr block.ohlfo pole-loads.json
```

Reads files of ground, foundations and loads, names what is wrong, and lists
what has still to be confirmed at the site.

## A library of parts (.ohlfparts)

```bash
ohl-foundation parts examples/foundations/FoundationParts
```

lists the entries of libraries and says what is wrong with them (built 2026-12-24, in active
development, not approved yet). They can be made
[in OHL-Foundations](foundations-app.md#the-library-of-parts) too.

```toml
format = "ohl-foundation-parts"
version = 1

[[concrete]]
id = "example-concrete-25"        # letters, digits, - _ .
name = "Concrete 25 (invented)"
origin = "example"                # standard, maker, test, typical, assumed, example
source = "invented"               # which document, of which date
class = "example 25"
strength = "25 MPa"               # on cylinders
elasticity = "30 GPa"
density = "2400 kg/m3"
largest_aggregate = "32 mm"

[[reinforcement]]                 # id, origin, source; grade, yield_strength, tensile_strength,
                                  # elasticity, density, diameters = ["8 mm", …]

[[micropile]]                     # id, origin, source; drill_diameter, bar_area, bar_outside,
                                  # bar_inside (or bar_diameter), bar_yield, bar_tensile,
                                  # casing = { diameter, wall, yield, threaded }, elasticity,
                                  # grout_strength, grout_elasticity,
                                  # stated_load = [{ what, pull, push, condition, source }]

[[anchor_bolt]]                   # id, origin, source; diameter, thread_area, grade, yield_strength,
                                  # tensile_strength, elasticity, density, end, end_size, end_thickness
```

Needed are `id`, `origin` and `source`. A foundation names an entry in the table whose values it gives;
the file is then `version = 3`:

```toml
[concrete]
entry = "example-concrete-25"

[[footing.pile]]
entry = "example-pile-180"
at = [["0.7 m", "0.7 m"]]
length = "9 m"
bond_length = "6 m"
casing = { length = "3 m" }       # how long is this foundation's own
grout_strength = "20 MPa"         # an own value: it wins, and is said
```

- **`entry`** in `[concrete]`, the tables of bars, `[[footing.pile]]` and `base_plate.bolts`; `bolt` in a
  cleat names a bolt of the structures' bolt library (`.ohlb`); `material` in `base_plate`, its
  `shear_key` and a stub's `end_plate` one of the cross-section library (`.ohlsec`).
- **Looked for** in `FoundationParts`, `Bolts` and `Sections` beside the foundation's file and one folder
  above. A name that is not there, or in two files, is refused.
- A file that names nothing stays version 1 or 2 when it is changed. A program from before this library refuses
  one that names an entry.
- **`thread_area`** left out: 0.6 of the shank's area is taken. That is on the safe side for a thread with
  flanks at 60° and a pitch up to the diameter divided by 5.5. A coil or a trapezoidal thread
  needs its area.
- `pad-on-named-micropiles.ohlfo` is `pad-on-micropiles.ohlfo` with names: the same results.

## The ground (.ohlgr)

(Both files can be written in OHL-Structure too, field by field:
[a ground](foundations-app.md#make-or-edit-a-ground),
[a foundation](foundations-app.md#make-or-edit-a-foundation).)

One profile per file, its layers from the surface down. Every value may say
where it comes from: `test`, `report`, `records`, `map`, `typical` or
`assumed`. The last three have to be confirmed at the site.

```toml
format = "ohl-ground"
version = 1
id = "BH-3"
name = "Borehole 3 (invented)"
origin = "report"                 # of every value without its own
source = "Ground report (invented)"
position = [2600120.0, 1200040.0, 512.0]   # east, north, height of the surface, m
crs = "EPSG:2056"                 # its coordinate system; none: the line's
slope = "0 deg"                   # of the surface
slope_direction = "90 deg"        # it falls to: from the line ahead, clockwise (90: to the right)
level_beside = "3 m"              # level downhill of the foundation before it falls away; none: at once
level_uphill = "3 m"              # level uphill of it before the ground rises; none: at once
not_counted_to = "0.4 m"          # frost, ploughing: the surface taken there
dug_away_to = "0.8 m"             # beside a footing: may be dug away one day
strength_left = 0.6               # only of ground that has slipped: the share left
# borders_within = "0.5 m"        # with version = 3: the layers' borders may lie so much higher or lower

[site_check]                      # who checked the ground on site
by = "A. Example"
date = "2026-05-12"

[water]
depth = "2.1 m"                   # its highest level
# none_down_to = "6 m"            # or: none found down to this depth
# floods = true                   # frequent floods: taken at the surface

[[layer]]
name = "Topsoil"
to = "0.4 m"                      # depth of its underside
weight = "17 kN/m3"

[[layer]]                         # the last layer goes on downwards
name = "Moraine"
to = "9 m"                        # of the last one: how deep it was looked at
weight = "20 kN/m3"
weight_saturated = "21 kN/m3"
friction_angle = { value = "34 deg", origin = "test", source = "sample 4" }
cohesion = "5 kPa"
```

**How deep the ground was looked at** is the last layer's `to`. The layer goes on below it in the calculation. Where the foundation
counts on ground below that, or nothing is given, the result says so, [NOT ON THE SAFE
SIDE](../theory/foundations.md#the-loads-and-the-ground): micropiles count down to the toe of the deepest.

**Layers and water that slope.** `to` and the water's `depth` are depths in the middle of the
structure. Without more they are the same under every foot, also where the surface slopes. With a
`slope` of its own (and `slope_direction`, as the surface's) a layer's underside or the water
is a plane; `"0 deg"` is level:

```toml
slope = "6 deg"                   # the surface falls to the right
slope_direction = "90 deg"

[water]
depth = "2.5 m"
slope = "0 deg"                   # the water stands level

[[layer]]
name = "Loam"
to = "1.5 m"
slope = "10 deg"                  # its underside falls more than the surface
slope_direction = "90 deg"
weight = "18 kN/m3"
```

Each foot is then calculated in the layers and the water straight below it, and the result lists them
per foot. A layer ends where its underside meets the one above. The surface needs its own `slope` for
that (0 deg: level). [How it is calculated](../theory/foundations.md#what-is-calculated).

Two things are said of the water and **not calculated, NOT ON THE SAFE SIDE** ([why](../theory/foundations.md#separate-footings)):

- *The water does not stand level under the foundation*: one side is lifted more. Under a slab that can be a lot, also where its middle
  is dry. Add the moment (and the lift, if one is given) to the loads.
- *… holds water back*: gravel under clay can have water under pressure. The note says how high it must stand to lift the foundation.
  Have the level measured in that layer, and give a `depth` of the groundwater that is no lower.

A layer may also give `undrained_strength`, `stiffness` (in one-dimensional
compression) and `poisson_ratio` (a plain number, drained ground): both in every layer under
the base give how far a footing settles and tilts; `subgrade_at_2m` (modulus of subgrade
reaction at 2 m depth, growing with the depth in proportion) or instead `subgrade_constant`
(the same at every depth of the layer), `rock_strength`, and `bond_strength`: the most it holds
on the grout of a micropile, per area of the drilled hole's side. Only layers the bond length goes through
need one, straight below the foot and [along each pile's own axis](../theory/foundations.md#what-the-ground-holds-on-a-pile),
which on a slope or between boreholes can meet others. The subgrade modulus is needed there too. It depends on the drilling and grouting as much as on the ground: best from a load
test at the site. Every number here is invented.

`stiffness_upper` beside `stiffness` is the highest stiffness to be expected, `stiffness` then the
lowest. Beams between footings need both ([why](../theory/foundations.md#footings-tied-by-beams)).

**On a slope the ground carries and holds less.** `slope` takes it off in every method, whichever way the
loads act ([how much](../theory/foundations.md#ground-that-falls-away)). A pull on a footing has then the weights
against it and about half of the friction on the sides, also on a slope that is hardly there: ground that is
level needs `slope = "0 deg"`. Too steep for any source, about 27° in clay and 34° in sand for poles and blocks: no result, and the reason. `level_beside` is
the level ground from the foundation's edge to where it falls away: near the edge it helps a pole a little, far
enough away (20 widths) the ground counts as level. **The slope as a whole** can slide with the
foundation on it or right beside it. It is calculated only where [asked for](foundations-app.md#the-slope-as-a-whole), and needs [the surface along the fall](#the-surface-along-the-fall).

**The ground uphill pushes the foundation downhill,** in every load case. The calculator adds that push itself
([how](../theory/foundations.md#ground-that-falls-away)) and shows it on its own line beside the structure's loads:
`every one: the ground uphill`. Do not put it into a loads file too. It needs `slope_direction`; without it the push
is taken the way each load case pushes, and the result says so. Level ground lessens it only when it is given on both
sides, `level_beside` and `level_uphill`: on a terrace the ground can rise right behind the foundation.

`dug_away_to` is for footings: the ground beside a pad helps against sliding and
tipping only below that depth. `"0 m"` says that all of it stays. Without the line
`not_counted_to` is taken; with neither, the ground beside is not counted.

`strength_left` is for ground that has slipped once: the share of its strength that is left, above 0 and
up to 1, best as `{ value = 0.6, origin = "test", source = "…" }`. The foundation is calculated and
checked with it ([what it lowers](../theory/foundations.md#feet-that-have-moved-already)). Without it a
foundation that has moved is calculated with the full strength, NOT ON THE SAFE SIDE, and the result says
so. The number here is invented; there is no value to fall back on.

`borders_within` is for micropiles: the borders between the layers may lie so much higher or lower than given. Where it is looked at whether a pile
buckles, soft ground counts as reaching so much further, and the casing as ending so much higher. Without it 0.5 m is taken.
A file with it has `version = 3`; the app sets that itself. A smaller value needs a borehole at the foot; `"0 m"` is said as NOT ON THE SAFE SIDE.

A value not given is **missing**: a calculation that needs it stops and
names it. Groundwater not given is taken at the surface, on the safe side,
and the result says so.

### The surface along the fall

For [the slope as a whole](foundations-app.md#the-slope-as-a-whole) only: how the ground goes on uphill and downhill. All other methods leave it aside.

**Without it the line's terrain is taken**, 80 m to each side, for a structure opened from a line that has one. Give a `surface` where the terrain does not show the ground
as it is: a wall, a cut, a bank shorter than its points lie apart, the bed of a stream, or ground that will be dug. What is given here counts, and the result says so.
Files that have it are `version = 2`; every other file stays version 1.

```toml
version = 2
slope = "14 deg"                  # at the foot, as before
slope_direction = "90 deg"

[surface]                         # the simplest: how far it goes on at that slope, measured level
downhill = "40 m"
uphill = "25 m"
```

or points along the fall, with an origin of their own if need be:

```toml
[surface]
points = [                        # how far, how high; from the structure's middle
    ["-20 m", "5 m"],             # uphill is below 0
    ["0 m", "0 m"],
    ["9 m", "-2.25 m"],           # an edge
    ["17 m", "-7.25 m"],          # the bed of a stream
]
source = "Survey of the bank (invented)"
```

- Between the points the ground is straight, beyond the first and the last it is level.
- **Give points where the ground gets steeper below the foundation** (an edge, a cut, a bank). With lengths only it is taken as
  even, and the result says NOT ON THE SAFE SIDE.
- Go on down to where the ground is level, or to a stream's bed. In clay a longer slope is a worse one.
- They come from a survey or a map. [What the line's terrain does not show](../theory/foundations.md#the-slope-on-the-lines-terrain) stands with the result.

### Several boreholes

In place of `to` and the water's `depth` a ground can have boreholes, each with its own
place, depths, water, origin and date:

```toml
[[layer]]                         # from the surface down, with the values, no `to`
name = "Loam"
weight = "18 kN/m3"
[[layer]]
name = "Clay"
weight = "17 kN/m3"
[[layer]]
name = "Gravel"
weight = "20 kN/m3"

[[borehole]]
name = "B1"
at = [-9.0, -7.0]                 # right of the line and ahead of the structure's middle, m
# position = [2600120.0, 1200040.0]   # or east and north in the ground's `crs`
surface = "455.6 m"               # height of the surface there, at all boreholes or at none
date = "2026-04-02"
origin = "report"                 # of its depths; none: the ground's
source = "Ground report, sheet 3 (invented)"
water = "3.4 m"                   # or no_water_to = "8 m"
layer = [
    { name = "Loam", to = "1.1 m" },
    { name = "Clay", to = "3.2 m" },
    { name = "Gravel", to = "9 m" },     # the end of the borehole, in gravel
]
```

- **Layers belong together by their name**, and you give it. The program never guesses that two are the
  same. A layer that comes again deeper is one of its own: name it so (*Clay, lower*).
- **A layer not named** in a borehole that goes deeper is not there. The lowest one named goes on below
  the end; how far, nobody saw.
- **Each foot stands between the boreholes next to it**, every underside and the water taken straight
  between them. Outside them the nearest place is carried on level, NOT ON THE SAFE SIDE, with the
  distance in the result.
- **Where the boreholes leave it open** which layer is there, the weaker one is taken, and the result
  names both ([how](../theory/foundations.md#what-is-calculated)). Give each layer the same kinds of
  values: a value that only one of two has is missing where either can be. For a foot on *stiff* ground, which
  makes the feet move unequally, the stiffest of them counts: its `stiffness_upper`.
- **Water** not said in a borehole is not known round it: taken at the surface.
- **A dry hole counts as wet from its end down.** With `no_water_to = "8 m"` the water is taken to stand 8 m deep there. Nobody
  saw what is below, and water makes ground lighter and weaker: the safe side. Drilled deeper and still dry, give the
  greater depth.
- `at` is for a ground of one structure. With `position` one file serves several structures along a line:
  open the structure from its line, or give `--line-values`; the line says where it stands and which way
  it looks. The distance to the nearest borehole is said, and whether the ground was confirmed for the
  structure stays the line's word.
- `slope` is the surface's as before, or the terrain's of the line. With neither it is straight between
  the boreholes' heights.

## Foundation types (.ohlfo)

One type per file, with exactly one shape:

```toml
format = "ohl-foundation"
version = 1
id = "block-A"
name = "Block (invented)"

[block]                           # one block under a structure with one foot
length = "2 m"                    # along the line
width = "2 m"                     # across it; or diameter = "2 m"
depth = "2.5 m"                   # its underside below the surface
above_ground = "0.2 m"
contact = "cast_against_ground"   # or "backfilled": a pit filled again
socket = { depth = "1.8 m", diameter = "0.5 m" }   # a pole set in it

[concrete]
density = "2400 kg/m3"
class = "C-example"               # words for a norm plugin
```

`[embedded]` is a pole set in the ground itself (`depth`, `diameter` of the
pole in the ground, else the structure's at its ground line, `hole_diameter`,
`fill`: `excavated`, `gravel` or `concrete`, `bending_stiffness`).
`bending_stiffness` is the pole's own E·I by depth below the surface, in a
straight line between two depths; a depth given twice is a step, and one value
alone holds all the way:

```toml
[embedded]
depth = "2.4 m"
diameter = "0.4 m"
bending_stiffness = [{ at = "0 m", value = "25 MN m2" }, { at = "2.4 m", value = "30 MN m2" }]
```

Without it the stiffness of the structure's pole at its ground line is taken; the
file `loads` writes has it where the pole has an `elasticity`.  `[footing]` is a pad with a
chimney, one per leg (`length`, `width`, `pad_height`, `chimney_width` or
`chimney_diameter`, `depth`, `above_ground`, `contact`, `anchorage`: `stub` or
`base_plate`). The pit above the pad is filled again; give the fill's own values:

```toml
[footing.fill]
origin = "test"                   # as for the ground
weight = "18 kN/m3"
weight_saturated = "20 kN/m3"     # optional
friction_angle = "30 deg"
```

Without them the ground's are taken, and the result says that this is not on the safe
side.

### Beams between the footings

Three kinds of foundation are usual under a pylon with four legs. Which one to take is practice, not a rule of the program:

| Kind | When it is used | In the file |
|---|---|---|
| **One footing for each foot** | The ground carries, and each leg's pad holds its own pull | `[footing]` alone: `pad-footing.ohlfo` |
| **Feet tied two by two** | Two feet share their loads through a wide beam; no pad below it, the beam holds the concrete | `[frame]` with `ties`: `paired-feet.ohlfo` |
| **All four feet tied** | All feet share their loads, or must not move against each other; again no pad, four wide beams | `[frame]`: `closed-frame.ohlfo` |

Pads with thin tie beams, one slab, micropiles and poles are there beside them.

`[frame]` beside `[footing]` ties the footings of a pylon by a beam along each side, all alike:

```toml
[frame]
width = "0.5 m"
height = "0.8 m"
underside = "1.6 m"               # below the surface
on_ground = false                 # true: cast on ground that carries
ties = "along"                    # version 5: two by two along the line, or "across"; none: all four
origin = "records"                # of its values
elasticity = "30 GPa"             # of the concrete, uncracked
cracked_share = 0.4               # what is left of the stiffness once cracked
```

- **A closed frame on the ground** is the same with footings as wide as the beams and
  `on_ground = true`: `closed-frame.ohlfo`. The beams take the place of the pads, so they are wide.
- **Two by two** (`ties`, in a file with `version = 5`): two bodies of two feet each. Nothing goes from one to the other. A pair is held
  against tipping sideways by the width of its beam alone; *Two feet and their beam as one body* in the results says how far
  ([theory](../theory/foundations.md#feet-tied-two-by-two)). That needs `on_ground = true` and a beam as deep as its feet.
- **On ground that falls** the frame stays level: `depth` and `underside` count where the surface is highest under
  a foot, and the footings downhill lie less deep. One that would stand out of the ground is refused.
- `elasticity` is needed. Without `cracked_share`, or without `stiffness_upper` in the ground, it is
  calculated with the one end that is there and said NOT ON THE SAFE SIDE.
- `on_ground = true` counts on the ground staying there. Calculate with `false` too.
- The feet stand at the corners of a rectangle, at one height. With micropiles not calculated yet.

`[slab]` instead of `[footing]`, with the same fields, is one pad under all legs; `chimney_width` is
that of the chimney under each. On the ground it is calculated as one stiff body, and beside that [as a plate that bends](../theory/foundations.md#how-a-slab-bends).

### The steel inside

How the leg is held in the concrete, and the bars (2026-12-23, in active development). A file with
any of these tables needs `version = 2`; without them it stays `version = 1`, as older programs read
it. Laps along the bars need `version = 4`. **Every value may be left out**: what lacks one is not drawn, not counted, and named. What a stub or
a base plate takes of the loads is calculated
([how the leg is held](foundations-app.md#how-the-leg-is-held)), and what the bars take of them
([concrete and bars](foundations-app.md#what-the-concrete-and-its-bars-take)).

```toml
[footing.stub]                    # or [slab.stub]
length = "1500 mm"                # in the concrete, along the stub
follows = "leg"                   # on with its slope, or "upright"
# section = "EA-104x9"           # none: the leg's own profile
# bond = "0.1 MPa"                # counted on along its sides; none: the cleats carry all
end_plate = { length = "200 mm", width = "200 mm", thickness = "20 mm" }

[[footing.stub.cleat]]
section = "EA-131x12"             # an angle of the section library
length = "130 mm"
on = "both"                       # flange "along" the line, "across", or one on each
depth = "850 mm"                  # the underside of its leg that stands out, along the stub
number = 3                        # below each other
spacing = "265 mm"
bolts = 2
bolt_diameter = "20 mm"
bolt_grade = "8.8"
bolt_yield_strength = "640 MPa"   # strengths as given, for a design code
bolt_tensile_strength = "800 MPa"
yield_strength = "355 MPa"        # of the cleat; none: that of the section library

[footing.chimney_bars]            # [block.bars] for a block
cover = "50 mm"                   # over the links
grade = "B500B"
yield_strength = "500 MPa"        # also in [footing.pad_bars], [frame.bars], [footing.pile_head_bars]
number = 12                       # round a square 4, 8, 12, …
diameter = "20 mm"
foot = "300 mm"                   # bent outwards at the bottom; into_pad = … else
head = "150 mm"                   # bent inwards at the top, from the last corner
head_as = "hook"                  # turned back beside itself, or a "bend" (also without it)
bend_radius = "40 mm"             # inside the bends of these bars; none: sharp corners, no hooks
lap = "800 mm"                    # starter bars out of the pad, so far up beside the uprights
links = { diameter = "10 mm", spacing = "200 mm", lap = "200 mm" }

[footing.pad_bars]                # [slab.pad_bars]
cover = "50 mm"
grade = "B500B"
outside = "along"                 # which layer lies next to the face
piece = "12 m"                    # the longest a bar is in one piece; also in [slab.pad_bars], [block.bars], [frame.bars]
piece_lap = "700 mm"              # how far two pieces of a longer one lie beside each other
below_along = { diameter = "14 mm", spacing = "150 mm", bent = "250 mm" }
below_across = { diameter = "14 mm", number = 19 }
above_along = { diameter = "14 mm", number = 15 }   # bent_as = "hook": as head_as; bend_radius of all four in [footing.pad_bars]

[footing.pile_head_bars]          # rings round each micropile
number = 3
diameter = "10 mm"
ring = "250 mm"
first = "80 mm"                   # above the pad's underside
spacing = "60 mm"

[frame.bars]                      # the beams
cover = "50 mm"
higher = "along"                  # where beams meet, these beams' bars lie over the others' ("along", "across")
into = "600 mm"
bent = "200 mm"                   # their ends there; bent_as and bend_radius as above
above = { number = 4, diameter = "20 mm" }
below = { number = 4, diameter = "20 mm" }
links = { diameter = "10 mm", spacing = "200 mm" }

[steel]
density = "7850 kg/m3"            # for the weights; the usual one, a new foundation starts with it
elasticity = "200 GPa"            # for the stresses in bars, and a base plate that opens on one side

[concrete]
density = "2400 kg/m3"
elasticity = "30 GPa"             # the same
strength = "30 MPa"               # on cylinders: to compare anchor bolts by a face with tests
largest_aggregate = "32 mm"       # for a design code
```

A base plate instead of the stub, or on a block without a socket:

```toml
[block.base_plate]                # or [footing.base_plate]
diameter = "900 mm"               # or length and width
thickness = "40 mm"
grout = "40 mm"
shear_key = { length = "150 mm", width = "150 mm", depth = "120 mm" }

[block.base_plate.bolts]
number = 12
circle = "760 mm"                 # or along, across with spacing_along, spacing_across; or at = [[…]]
diameter = "36 mm"
grade = "8.8"
yield_strength = "640 MPa"        # and tensile_strength; [block.base_plate] has a yield_strength too
thread_area = "800 mm2"           # version 3; none: 0.6 of the shank's is taken in the thread
length = "1200 mm"                # in the concrete
end = "plate"                     # "nut", "hook"
end_size = "100 mm"
end_thickness = "20 mm"
```

- `links.lap` (and `pile_head_bars.lap`) is what closes a link: hooks or a lap. Not given, it is not
  counted, and said.
- `piece` and `piece_lap` (version 4) say how bars longer than one piece are lapped
  ([what each does](foundations-app.md#laps-along-the-bars)). The uprights of a chimney have none: they lap beside starter
  bars, `lap`.
- `bent` is the length of both ends bent into the pad, or in a beam towards the middle of its height, from the last corner.
- `anchorage` as a word goes on working; with `stub` or `base_plate` given it is not needed.
- **Strengths** (`yield_strength`, `tensile_strength`, `bolt_…`, `strength`, `largest_aggregate`) are the numbers you
  give, not worked out from a grade. They go to a design code's plugin by these names; the calculation
  reads only the `yield_strength` of a cleat. A stub or a cleat without one: the plugin gets the section
  library's for its profile, as `library_yield_strength`.
- `elasticity` and `strength` have no values filled in. The stresses in the bars need `elasticity` of
  both `[steel]` and `[concrete]`; without them the forces are given. A base plate pressed or lifted all
  over does not need them; where it opens on one side and they are missing, there is no answer.
- `ohl-foundation calculate` prints a line for each way the leg is held, per foot, *Hold in the
  concrete, …*, and for what concrete and bars take, *Inside the concrete, …*; the results file has them
  under `inside`, those of beams under `frame`.
- The report of `ohl-foundation calculate -r` has the clashes, the cover and the quantities; give
  `--structure`, or the profiles of the legs are not known.

### Micropiles

One table per row of the same piles under the pad:

```toml
[[footing.pile]]
name = "outer row"
at = [["0.7 m", "-0.7 m"], ["0.7 m", "0.7 m"]]   # the heads: across, along the line
rake = "10 deg"                   # off the upright; without it: upright
towards = "90 deg"                # the way the toe goes, from the line ahead, clockwise
length = "9 m"                    # along the pile, from the pad's underside
bond_length = "6 m"               # its lowest part, that holds in the ground
diameter = "180 mm"               # the drilled hole
bar_diameter = "40 mm"            # or bar_area = "1250 mm2"
bar_yield = "500 MPa"
elasticity = "200 GPa"            # of the steel
grout_strength = "25 MPa"         # optional: else only the steel carries a push
grout_elasticity = "20 GPa"       # optional: else only the steel is stiff
casing = { diameter = "140 mm", wall = "8 mm", length = "3 m", yield = "240 MPa", threaded = true }   # optional
head = "fixed"                    # or "hinged"; optional: else both are calculated
tested = { pull = "600 kN", push = "700 kN", stiffness = "120000 kN/m", origin = "test" }   # optional
```

- **Positions are those under the leg ahead on the right**, from the middle of its pad. Under
  the other legs they are mirrored: a positive number always points away from the middle of the
  structure, and a pile that leans outwards leans outwards under every leg.
- `pad_carries = false` under `[footing]`: the ground under the pad is not counted on, the piles
  hold the whole load.
- **Rows of two kinds, some raked and some upright,** hold a horizontal force and a moment along
  their axes ([why](../theory/foundations.md#who-takes-what)). Upright piles alone bend for the
  horizontal force, and four piles splayed evenly for the moment.
- `head`: how the pad holds the piles' heads. **Not given, it can cost a factor of three in the
  moment:** heads that turn freely are calculated too, and the worse counts. In the source's sample
  problem the program finds 130 kN·m with heads that turn (the source's own calculation 48) and 38
  with heads that cannot. `"fixed"` has to be shown. Table 5-11 of
  [FHWA NHI-05-039](https://rosap.ntl.bts.gov/view/dot/50231) takes a head as fixed where the
  **casing reaches 600 mm or more into the pad**, and as free to turn with 300 mm or less, with only
  a bar in the pad (with or without a plate), where the pile ends at or below the pad's bottom
  reinforcement, or with a single row of piles in the direction of the force. Between the two:
  leave `head` out. The pad's reinforcement has to carry the moment at the head.
- `threaded`: whether the casing's pieces are screwed together. A thread leaves half the wall for
  bending.
- Give steel as it is after its life: take off what rusts.
- `tested` is what a pile of this kind held at most in a load test, and its force over the
  movement of its head. It counts instead of the ground's `bond_strength` and of the stiffness
  worked out from steel and grout. Every value there is optional; `origin` is not.
