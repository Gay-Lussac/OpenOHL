# Vertical and radial clearances

*Built, in active development (not approved yet).* The Vertical and
Radial clearances windows of OHL-Design and `ohl zones`
(`crates/ohl-clearance`: `zone`, `zone_arc`, `zone_run`, `checks`). How to
use them: [Vertical clearances](../user-guide/vertical-clearances.md) and
[Radial clearances](../user-guide/radial-clearances.md) (each window step
by step, every setting and rule field), [OHL-Design › Vertical and radial
clearances](../user-guide/desktop-app.md#vertical-and-radial-clearances)
and [`ohl zones`](../user-guide/terrain.md#vertical-and-radial-clearances-without-the-window-ohl-zones).
Every clearance is to the conductor's surface ([Clearance](../user-guide/terrain.md#clearance)).

## The weather cases and the solve

*The windows' rules' **Weather cases** and **Calculation**, **Solved
by** (5 Model) and **Use local conditions** (the footer).*

A rule names the weather cases it applies in (names, `*` and `?`
wildcards; none: every case of the project). A run solves each case some
rule names, and only those, as the rest of OHL-Design solves the line
([Sag-tension](sagtension.md)): each section by its own calculation (a
wire condition — initial, after creep, after load, maximum sag — and a
method, ruling span or finite elements), unless the rule gives its own
**Calculation** or the window **Solved by** one method for every
section; the rule's calculation wins over the window's method, which
wins over the section's own. Each case is solved once per calculation
the rules ask, each distinct case once ([Shared solves](#shared-solves)).
**Use local conditions** puts the structures' local wind, snow and ice
factors on their spans before the solve
([Local conditions](../user-guide/weather.md#local-conditions)).

**Which cases to name is the design code's.** The program names none and
holds no value of its own; the cases a code asks for are, e.g.:

- EN 50341-1:2001, 5.4.2.2.1 (p. 82): "All vertical clearances shall be
  based on the maximum continuous service temperature"; 5.4.2.2.2 and
  5.4.2.2.4 (pp. 82–83): the ice load and combined wind and ice as the
  national annex defines them; 5.4.2.2.3 (p. 83): three wind cases —
  still air, the three-year wind and the fifty-year wind — and the
  external clearances to be met from still air up to the design wind
  load (hence every position between: the swing arc or the steps);
- the Swiss LeV (SR 734.31), Art. 34 para. 1: the ground clearances of
  Annex 3 both at the largest sag and with the wind's swing; Art. 47
  para. 1: the largest sag at a conductor temperature of 40 °C, or at
  0 °C with an evenly spread additional load of at least 20 N/m without
  wind.

**NOT ON THE SAFE SIDE — the structures rigid.** The wire solve holds
every structure rigid: what is left out is the structure giving under
the wires' pull (its flexibility, levels 3 and 4 of the calculation
level). A structure that bends towards a span lets that span's wires hang
lower, so a clearance below them can be smaller than shown. The wire
tensions, string checks and structure loads take the calculation level;
the clearance checks do not yet, and every result says so (on a line at
level 3 or 4 naming that level). Safe: keep a margin on the distances of
the spans next to flexible structures, or check those spans with the
structures' deflection in hand ([Structure flexibility in the line
solve](structure-flexibility.md)).

### What the wires' solve leaves out

Every check is as good as the wires it takes. What their solve leaves out
is said with every result made of them, by one function
(`ohl_clearance::solve_notes`), in OHL-Design, the commands, the reports
and the server's checks alike:

| Said | When | Where |
|---|---|---|
| the structures rigid | always | every check that does not take the calculation level, each in its own words ([below](#the-structures-rigid-by-check)) |
| the bimetallic model | a wire type with a core | every check ([Sag-tension](sagtension.md)) |
| the lowest tension | a section is past the knee point of its wire, computed with outer strands that take compression | the checks of forces: wire tensions, string checks, structure loads. **NOT ON THE SAFE SIDE** (since 2026-12-25; before, not said): that model gives the largest sag but the lowest tension; safe is the check once more with a bird cage, the worse of the two kept |
| the jumpers' loads estimated | a clamp hanging on strings carries a jumper, with *An estimate* for the jumpers on the clamps (the default) | every check that measures from or to the wires, the clamps of the structures and sections it looks at named, **NOT ON THE SAFE SIDE** (since 2026-12-28; before, not said): [how much](#the-jumpers-loads-estimated). The fields, the wire tensions, sag to limits, the measuring tools and the reports of the wires say it in [words of their own](#what-it-changes-of-the-fields-the-tensions-and-a-measurement) |
| a local wind or ice factor below 1 | a span has one | every check, the spans named |
| an insulator assembly not in the library | a string names one and has no weight or wind area of its own | every check: **NOT CHECKED, NOT ON THE SAFE SIDE**; the sections and jumpers it holds are refused (since 2026-12-24; before, solved without its weight and wind) |
| a string without a weight, or without a wind area | neither the string nor its assembly gives one: computed with zero | every check, the strings named, **NOT ON THE SAFE SIDE** (since 2026-12-25; before, not said): what is left out, which side it is unsafe for and what makes it safe ([a string without a weight or a wind area](../user-guide/structure-library.md#a-string-without-a-weight-or-a-wind-area)). Not for a weight the solve estimates (a lone string at a dead end) |
| wires before creep | a section's (or the rule's) calculation is *Initial* | the checks of the lowest wire: clearances below, vegetation, safety volumes, the temperature limit. **NOT ON THE SAFE SIDE**: with the years a wire stretches and hangs lower |
| no creep data | the calculation is *Creep* or *Max Sag* and the wire type gives none | the same: the result is that before creep |
| one parameter set only | a section is on routes of different parameters | every check that does not keep the worst over them (OHL-Design's wire clearances and structure loads do) |
| what the solve says itself | creep at high temperature without a law, point loads left out, a wire strained beyond its curves | every check, the sections named |

The electric and the magnetic field say the same in their own words, since a
wire that hangs lower makes them larger ([what is left
out](magnetic-field.md#what-is-left-out)).

*Size, on invented lines:* two spans of 300 m strung at 25 kN and 10 °C,
a wire whose creep is given as 25 °C: 22.92 m before creep, 22.01 m after;
the temperature that keeps 21 m falls from 64.4 to 39.4 °C. A string of
800 N and 4 m² whose assembly is missing, at 500 Pa: the load on its
crossarm 20 % smaller across and 15 % smaller downwards.

### The jumpers' loads estimated

With *An estimate* for the jumpers on the clamps (Project › Criteria ›
Calculation options, the default) a clamp carries its jumper's weight, ice
and wind only ([jumpers](jumpers.md)). **NOT ON THE SAFE SIDE** for a
distance to the wires there or to the jumper. *What is left out:* the
jumper's tension and stiffness. *Why it can be unsafe:* they move a clamp
that hangs on strings, and with it the wire of its spans and the jumper,
which can hang lower or higher, swing further out or come nearer to the
structure. *What makes it safe:* *The jumper's own pull*.

How much the distances themselves change is not what the clamp moves. On the
invented line of [the jumpers' page](jumpers.md) (Drake 26/7, 500 Pa or
20 N/m of ice, the worst of six weather cases, the estimate against the
pull), in cm, rounded up:

| The jumper hangs from | Wire lower | higher | sideways | Jumper lower | higher | sideways | Nearer to the structure |
|---|---|---|---|---|---|---|---|
| a suspension clamp, to a fixed point | 3 | 1 | 4 | 6 | 1 | 4 | 4 |
| the same, through a string | 5 | 1 | 7 | 9 | 1 | 7 | 7 |
| a string below the conductor's suspension clamp | 3 | 0 | 4 | 3 | 0 | 2 | 4 |
| two tension strings, spans of 300 m at 20 kN | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| the same, through a string | 1 | 3 | 2 | 1 | 3 | 2 | 1 |
| spans of 100 m at 5 kN, through a string | 4 | 8 | 7 | 2 | 8 | 7 | 3 |
| a slack span, 50 m at 2 kN | 2 | 3 | 1 | 2 | 3 | 1 | 1 |
| the same, through a string | 12 | 17 | 15 | 6 | 17 | 15 | 7 |
| a slack span, 50 m at 1 kN | 8 | 9 | 4 | 4 | 9 | 4 | 3 |
| the same, through a string | 26 | 39 | 30 | 79 | 51 | 58 | 38 |
| a tap on a span, or on another jumper | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

*Lower*, *higher* and *sideways*: at the place along the wire that moves
most. *Nearer to the structure*: to an arm above or an
upright 3 m beside, wire or jumper, the larger. A distance between two
wires can change by both. The jumpers are 9.2 m long at the tension
strings, with their estimated bending stiffness and without; the larger is
given.

#### What it changes of the fields, the tensions and a measurement

The same clamps are named, **NOT ON THE SAFE SIDE**, each time with what is
left out (the jumper's tension and stiffness), but the unsafe side is another
one (the line parameters have none: a **Simplification** there, either way):

| Result | What can be unsafe | Which clamps |
|---|---|---|
| the electric and the magnetic field ([windows](magnetic-field.md#what-is-left-out), `ohl electrical`) | below a wire or jumper that hangs lower the field is larger than shown, and beside one that swings further out | those of the sections solved |
| the gradient at the wires | a little larger on a wire that hangs lower or comes nearer to another | the same |
| the [wire tensions](wire-tensions.md) | a wire can pull harder than computed | those at the spans a rule checks |
| [sag to limits](sagtension.md#sag-to-limits-on-the-line) | strung as found, a wire can pull harder than the rules allow | those of the sections sagged |
| the [temperature limit](thermal.md#maximum-operating-temperature-from-clearance) | a wire can hang lower, or nearer to what it crosses, than in the trials: the real limit is lower | those of the sections searched |
| the wires as solved, listed (`ohl line`, the [line summary](../user-guide/reports.md)) | the wire or jumper can hang lower, higher or further to a side, or pull harder, than shown | every one; those of the sections of the summary |
| the [wind and weight spans](../user-guide/reports.md#wind-and-weight-spans) | the largest weight span can be larger, with more load on the structure, and the least smaller, with its strings lifted sooner; also what the ends of a jumper through a string or post lack | those of the sections taken |
| the [departure angles and the blowout](../user-guide/reports.md#departure-angles-and-blowout) | a wire can leave its point steeper, less steep or further to a side, and be blown out further, than shown | those of the sections taken |
| the [line parameters](line-parameters.md) | a little larger or smaller than shown | those of the sections solved |
| a [measurement](measurements.md) | the wire or jumper can hang lower, higher or further to a side than where it was measured, and a distance to it be smaller | those at the ends of the spans picked, and those a jumper picked hangs on |

*What makes it safe:* *The jumper's own pull*. Not enough for two of them:
**sag to limits** and the **temperature limit** solve each section alone, some
twenty to forty times, and take the estimate whatever is chosen, so the
note is there with either choice. Safe is the check of what they found, with
*The jumper's own pull*: Checks › Wire tensions with the stringings found, the
clearance check with the limit's temperature as a weather case.

*How much*, on the same invented line, the pull against the estimate, in %
larger (0: less than 0.05 %). The fields: three phases 8 m apart at
110 kV and 500 A, their clamps 10 m above flat ground, 1 m above it around the
clamp, at the point that changes most among those with at least 30 % of the
largest value; the worst of four weather cases (60 °C, 500 Pa from either side,
300 Pa on 20 N/m of ice). The tensions: the worst of six.

| The jumper hangs from | Electric field | Magnetic field | Gradient | Tension of the wire |
|---|---|---|---|---|
| a suspension clamp, to a fixed point | 1.1 | 0.2 | 0.1 | 0 |
| the same, through a string | 1.9 | 0.3 | 0.1 | 0 |
| a string below the conductor's suspension clamp | 0.9 | 0.2 | 0 | 0 |
| two tension strings, spans of 300 m at 20 kN | 0 | 0 | 0 | 0 |
| the same, through a string | 0.2 | 0.1 | 0 | 0 |
| spans of 100 m at 5 kN, through a string | 0.5 | 0.4 | 0.1 | 0.2 |
| a slack span, 50 m at 2 kN | 0.5 | 0.3 | 0 | 0.8 |
| the same, through a string | 2.8 | 1.5 | 0.2 | 0.8 |
| a slack span, 50 m at 1 kN | 2.5 | 2.2 | 0.1 | 1.0 |
| the same, through a string | 8.0 | 7.5 | 0.4 | 0.6 |
| a tap on a span, or on another jumper | 0 | 0 | 0 | 0 |

The largest value near the clamp rises less: by 6.3 % at most. With the clamps
30 m above the ground the fields change by 5.7 % and 1.1 % at most. The tension also falls:
by up to 8.5 % on the slack span through a string. On a line modelled from open
data (78 structures, 533 jumpers, the same six weather cases) the
tension rises by at most 0.35 % on a span between tension strings and by 0.03 % in a section
with suspension strings. Strung as **sag to limits** finds it, a
wire pulls up to 0.8 % above the limit on the slack span and 0.01 % at 300 m.

The reports of the wires as solved (same line, the worst of the six cases; the
sag in %, the weight spans in metres at the structure of the jumper, the line
parameters per kilometre and in total, in % either way):

| The jumper hangs from | Sag, larger by | Largest weight span, larger by | Least weight span, smaller by | Line parameters |
|---|---|---|---|---|
| a suspension clamp, to a fixed point | 0 | 0.4 m | 0 | 0 |
| the same, through a string | 0 | 1.9 m | 0.1 m | 0 |
| a string below the conductor's suspension clamp | 0 | 13.6 m | 0 | 0 |
| two tension strings, spans of 300 m at 20 kN | 0 | 0 | 0 | 0 |
| the same, through a string | 0.2 | 1.6 m | 12.2 m | 0 |
| spans of 100 m at 5 kN, through a string | 2.1 | 1.4 m | 11.0 m | 0 |
| a slack span, 50 m at 2 kN, through a string | 9.2 | 1.2 m | 9.4 m | 0.1 |
| a slack span, 50 m at 1 kN, through a string | 9.7 | 0.7 m | 5.8 m | 0.2 |
| a tap on a span, or on another jumper | 0 | 0 | 0 | 0 |

A weight span is the load on the clamp over the wire's load per metre: 13.6 m
are 217 N of this wire. The unbalance of the phases changes by 0.3 % of itself.
The wind spans do not change. On the line modelled from open data the sag grows
by at most 1.4 % (5 cm) on a span between tension strings and 0.1 % in a section
with suspension strings, a weight span by 4.2 m or falls by 2.6 m, and the line
parameters change by less than 0.1 %.

The departure angles and the blowout (`ohl report departure`, the same line and
six cases, every wind from both sides): how much the largest and the least
angle of a wire at its point and the largest blowout of a span change:

| The jumper hangs from | Vertical, largest, larger by | Vertical, least, smaller by | Horizontal, larger by | Blowout, larger by |
|---|---|---|---|---|
| a suspension clamp, to a fixed point | 0 | 0.01° | 0.01° | 1 cm |
| the same, through a string | 0 | 0.01° | 0.02° | 1 cm |
| a string below the conductor's suspension clamp | 0 | 0 | 0.01° | 0 |
| two tension strings, spans of 300 m at 20 kN | 0 | 0 | 0 | 1 cm |
| the same, through a string | 0.02° | 0 | 0.01° | 0 |
| spans of 100 m at 5 kN, through a string | 0.25° | 0.02° | 0.12° | 1 cm |
| a slack span, 50 m at 2 kN | 0.13° | 0.07° | 0.07° | 0 |
| the same, through a string | 0.86° | 0.07° | 0.65° | 2 cm |
| a slack span, 50 m at 1 kN | 0.16° | 0.19° | 0.28° | 3 cm |
| the same, through a string | 1.36° | 0.11° | 1.42° | 6 cm |
| a tap on a span, or on another jumper | 0 | 0 | 0 | 0 |

The angle turned at a suspension clamp does not change (less than 0.01°). On the
line modelled from open data the largest vertical angle grows by at most 0.09°,
a horizontal one by 0.06°, the angle turned by 0.01° and the blowout by 1 cm.

### The structures rigid, by check

What a structure giving under the wires' pull changes is not the same for
every check. Each says its own (since 2026-12-26; before, five of them said
that a clearance below the wires can be smaller, which they do not measure).
Where the direction is not known, that is what is said:

| Check | What can be unsafe | The other way | Safe |
|---|---|---|---|
| clearances below the wires, vegetation, safety volumes | the wires hang lower: the clearance is smaller | — | a margin on the distance |
| internal clearances | the wires, jumpers and strings move against the structure's body: the distance can be smaller | — | a margin on the distance |
| [ice shedding](ice-shedding.md) | a wire that hangs lower under its ice can jump higher when it drops, nearer to the other wires | where structures give by different amounts the two can stay further apart: **not known** which | a margin on the rule's distance |
| [distance between conductors](distance-between-conductors.md) | two wires whose points give by different amounts can come nearer together; a larger sag can ask for a larger distance | further apart: **not known** which | a margin on the distance required |
| [galloping](galloping.md) | a larger sag makes a larger ellipse where the parameters size it by the sag; two wires can come nearer together | further apart: **not known** which | a margin on the distance required |
| [lightning shielding](lightning-shielding.md) | a shielding wire that hangs lower, or moves aside, shields less | a phase that hangs lower is shielded better: **not known** which weighs more | a margin on the rule's angle or striking distance |
| [right of way](galloping.md#blowout) | a slacker wire swings out further, a structure leaning across the line carries its wires with it | — | a margin to the edge |

How far a structure gives is known once the wires are solved at calculation
level 3 or 4 ([Structure flexibility in the line
solve](structure-flexibility.md)); these checks do not take it yet.

## The two measures

- **Vertical**: a target (a LiDAR point, the ground) within the zone's
  half width \\( w \\) of the wire in plan is compared with the wire's
  lowest point over the slice of depth \\( d \\) along the line around it
  (its highest for a target above): the height difference. A wire piece
  rising by \\( m \\) per metre is taken \\( m\,d/2 \\) lower over the
  slice (exact for the straight piece).
- **Radial**: the shortest 3D distance from the wire (each subconductor
  of a bundle).

![Across the line: a target within the zone's half width w measured straight up to the wire, one farther out left out of the vertical; along the line: the wire taken m d/2 lower over the slice](../images/theory/vertical-radial.svg)

*The two measures: the vertical within the zone's width, measured straight up; the radial, the shortest distance (schematic).*

### The vertical: straight below, drawn vertical

The decision of 2026-10-22: a vertical rule checks only the
targets straight under (over) the wire, within the zone's width, and
measures and draws only vertically. As built (checked against the code,
`checks::PointCheck`, `checks::ground_check`, `zone_arc::ArcPointCheck`;
test `the_vertical_checks_only_the_band_and_is_drawn_vertical`):

- **Which targets.** A LiDAR point counts when its plan position lies
  within \\( w \\) of the wire's polyline in plan (the nearest point of a
  piece in plan, `geometry::over_in_plan`); the ground: the highest ground
  within \\( w \\) across each piece (its crossings under the piece and
  under its two edges, and the TIN's vertices between). A target farther
  than \\( w \\) in plan is **left out entirely**: no sloped or 3D
  distance is taken for it. Rule 10 m, \\( w = 1 \\) m: a point 0.9 m
  beside the wire is checked, one 1.1 m beside it is not, however near it
  is in 3D.
- **The distance.** The wire's height over the target at the target's
  plan position (the wire interpolated along the piece at the point
  nearest in plan): \\( z_{\text{wire}} - z_{\text{target}} \\) for a
  target below (to the lowest subconductor of a bundle, less the
  conductor's radius), above: the reverse. On a piece sloping at
  \\( \beta \\) both are measured **vertically**: a vertical meets the round surface \\( r/\cos\beta \\) from the
  axis, and a subconductor \\( d \\) below the axis (square to it) lies
  \\( d/\cos\beta \\) below it at the same plan position — at most the
  offset plus the piece's own rise (a vertical through a steep piece
  leaves it through its end; `checks::vertical_of`). Before, \\( r \\) and
  \\( d \\) were taken off as on a level wire, \\( r(1/\cos\beta - 1) \\)
  too little: 4.6 mm for an iced radius of 30 mm on 30°, 39 mm for a
  bundle's 0.25 m. The ground, the points and the crossings of two wires
  all measure so; a level piece is unchanged, bit for bit. Test:
  `the_vertical_takes_the_radius_off_along_the_vertical`. With a depth \\( d \\) the
  wire is taken \\( m\,d/2 \\) lower (the wire's lowest point over the
  slice, above); a depth of 0 gives exactly the height over the point.
- **With the swing arc** the width is taken across the **swung** wire's
  plan position: the band's points within \\( w \\) across the line of
  the target (and within \\( d/2 \\) along it) count, each position of the
  band where it is in plan, not the still-air wire's; the distance is
  vertical as well — the height of the band's lowest such point over the
  target ([The vertical distance to the arc](#the-vertical-distance-to-the-arc)).
- **The drawing.** Every vertical violation, and the lowest reported, is
  drawn as a **vertical** segment from the target straight up (down) to
  the wire's height at that plan position — the same \\( x, y \\) at both
  ends, also for a target at the band's edge (`checks::Hit::drawn`,
  `zone::ZoneFinding::drawn`): in the 3D view, the cross-section panel,
  the plan (the mark at the target's plan position) and the profile. The
  value listed is the vertical distance. Radial rules keep their radial
  segment, from the wire point found to the target.

What differed before: the measure was already vertical and the band
already in plan (the numbers do not change); only the drawing ran from
the target to the wire point found — beside the target by up to \\( w \\)
— so a point at the band's edge was drawn slanting (1 m sideways on a
default zone), and the profile drew no clearance marks. The reports'
CSV keep the wire point found (its coordinates, the swing arc's angle).

### Down to the ground: a wire beside a tall object

The vertical measure looks **above and below** each point within the
band in plan. A LiDAR point on the top of a building or a mast says
nothing of the wall below it, and a point cloud seen from above rarely
holds the wall. So a wire passing *beside* a tall object, lower than its
top, is measured **upwards from the wire to the top** — the distance of
the two heights — although the object itself stands at the wire's height,
within the band, at a distance in plan the vertical measure never takes.

**NOT ON THE SAFE SIDE** for such objects, unless the same classes are
also checked radially or with a screen. Every result of a vertical point
rule without one of the three says so, once per rule, naming the classes
left open (`rules::beside_notes`).

The option **down to the ground** of a vertical rule (`to_ground = true`,
`Rule::to_ground`; decided 2026-11-11; its default
[below](#the-default-by-the-terrains-classes)) closes it: each point
of the rule's classes stands for the whole height from the ground up to
it. The zone to keep free is then the band in plan, from the ground up to
the point's height plus the vertical distance \\( c \\):

\\[ g = \max\left(0,\; z_{\text{wire}} - z_{\text{point}}\right), \qquad g < c \ \text{is a finding} \\]

with \\( z_{\text{wire}} \\) the lowest subconductor's surface over the
point (the slice's lowest, and on a swing arc the band's lowest, as
without the option). A wire at or below the point's height is inside the
object: 0. Above the point nothing changes. The ground's own height is
not needed — a wire is above the ground — so the option asks for no
terrain and costs no time.

A worked case (test `down_to_the_ground_finds_a_wire_beside_a_tall_object`):
a level wire at 20 m, a mast top 2 m beside it in plan at 26 m, the band
3 m, 5 m to keep. Without the option: 26 − 20 = 6 m ≥ 5 m, no finding.
With it: the wire is 6 m below the top, inside the column: 0 m, a
finding. A point at 17 m gives 3 m either way.

**Conservative assumptions** of the option: the object is taken as wide
as the band at every height (a point at the band's edge counts in full),
and as standing from the ground to the point without a gap — a point on
a crossing wire, a tree top overhanging a low wire or a bridge's deck
makes everything below it a finding. It is meant for the classes of
buildings and masts, not for vegetation.

#### The default: by the terrain's classes

A rule may say `to_ground = true` or `false`; an explicit value always
wins. A rule that says **nothing** takes it by default "the same as for
the TIN" (decided 2026-11-11): on when **every** class of the rule is a
class the terrain surface is built from — the classes with the **ground
role** in the class scheme in use (the set the program builds the LiDAR
ground and the surfaces made from point clouds from; `--ground-role` for
`ohl line`). The program holds no list of its own.

- **All its classes are terrain classes**: on, and the results say so
  once per rule ("down to the ground taken by default: its classes are
  those the terrain surface is built from"). For these points nothing
  stands between them and the ground, so a wire at or below one of them
  is at or under the ground: clearance 0. Over points below the wire
  the result is the same as without it (test
  `down_to_the_ground_changes_nothing_over_ground_points`).
- **Only some are**: the rule is **not** split silently; it stays off
  and the results name the classes on either side, so that the user can
  split it. The "NOT ON THE SAFE SIDE" note above stays for it.
- **No terrain class is known** in the run (the class scheme has no
  class with the ground role): no rule takes it, the results say exactly
  that, and the "NOT ON THE SAFE SIDE" note stays.

**Conservative direction**: against the results before 2026-11-11 a rule
on the terrain's classes can only gain findings (a wire lower than a
ground point within its band), never lose one; the note "NOT ON THE SAFE
SIDE" no longer appears for the rules that take it. The classes of
buildings and masts are not terrain classes: for them the option is
still the user's to set, and the note says so.

Each rule gives the wires' voltage, its weather cases, the distance to
keep (one, by voltage, or base + per kV) and its targets; each span's
lowest clearance over every wind position of the rule's cases is
reported, with the position.

**Which ground** (since 2026-10-23). A ground rule checks the surface of
the checks (one for every user of the project), or the terrain surface
(TIN layer) of the project it names (`surface = "name"` in the rule
file, `Rule::surface`); the checks get the named surfaces by name
(`ZoneTargets::surfaces`, `CaseTargets::surfaces`) and measure to each
exactly as to the surface of the checks. A name the project does not
hold is noted and its rule is not checked: never passed silently. The
thermal limit refuses to run instead ([Thermal
rating](thermal.md#maximum-operating-temperature-from-clearance)).

## Targets and how far points are read

*A rule's **Targets**, the windows' **Ignore LiDAR points farther than …
m from the wires** (5 Model) and the time limit before Run.*

A rule's targets are the ground — the terrain surface of the checks, or
a TIN layer of the project by name — and/or the LiDAR points of its
classes (`roles`: the classes of the class scheme with that role). The
points are read again from the point cloud for every run, only those of
the rules' classes within each rule's **reach** of the wires:

\\[ \text{reach} = \min\big(\max(c_{\max} + s_m,\ w_{\max}),\ D\big) \\]

with \\( c_{\max} \\) the rule's largest distance at its wires' voltages
(and altitude), \\( s_m \\) the search margin (5 m, the line's
`clearance_search_margin`), \\( w_{\max} \\) the widest zone or screen
band of the rule, and \\( D \\) the window's **Ignore LiDAR points
farther than** (none: no cap). Every wire position and the swing band
count (`zone::run_zone_check`, the parts' index).

- **Within the reach** every point of the classes is compared: a smaller
  \\( D \\) never changes a clearance it reaches.
- **NOT ON THE SAFE SIDE — a distance \\( D \\) below a rule's distance.**
  What is left out: the points between \\( D \\) and \\( c_{\max} \\)
  from the wires (measured vertically, also those beside the wire beyond
  \\( D \\) in a zone wider than it: the need is
  \\( \max(c_{\max}, w_{\max}) \\); a screen reports every height, so
  any \\( D \\) leaves some out). Why it can be unsafe: a point there is
  nearer than the rule asks and is not found, so a nearer obstacle is not
  reported. What makes it safe: \\( D \ge c_{\max} \\) (and
  \\( \ge w_{\max} \\) vertically), or no \\( D \\); the search
  margin only adds points that cannot break a rule, so it is not needed
  for this. **Said** (decided 2026-12-06): in red under the setting
  before Run (\\( c_{\max} \\) at the line's voltages, its altitude term
  at the line's highest structure point) and as a note in the results
  (\\( c_{\max} \\) of each wire checked at its own highest point), the
  largest need and its rule named (`zone::search_short`,
  `zone::search_note`); \\( D \\) is kept as given.
- **NOT ON THE SAFE SIDE — only what was scanned** (radial and vertical
  point rules): the distance is to the points the cloud holds; a part of
  an object the scan missed (a wall, a roof edge, a thin object) is not
  measured and can be nearer. Safe: draw such objects, or check them on
  site; for tall objects below a vertical rule, *down to the ground*
  ([above](#down-to-the-ground-a-wire-beside-a-tall-object)).
- **Exit clause**: a run stops at its time limit, 900 s and 20 s more per
  million LiDAR points of the rules' classes (`zone_run::time_limit`),
  said before Run and when it is reached; Stop frees the window at once,
  the previous results kept. The [wire clearances](../user-guide/wire-clearances.md)
  check the points while they are read: there that time is allowed for each
  position of the wires.

## The rule's distance

*A rule's **Distance** and **Voltages**: one distance, **Table by
voltage** or **Base + per kV**.*

The distance \\( c \\) a rule asks for at a wire of nominal voltage
\\( U \\) (kV; 0 for an earthed wire):

- **One distance**: \\( c \\);
- **Table by voltage**: rows \\( (U_i, c_i) \\) "up to \\( U_i \\)": the
  first row whose \\( U_i \ge U \\); a wire whose voltage is above the
  last row stops the run before any check, naming the rule (never a
  silent pass);
- **Base + per kV**: \\( c = c_0 + k\,(U - U_0) \\) above \\( U_0 \\)
  (`above_kv`), else \\( c_0 \\);

then grown with the altitude where the rule says so
([below](#distances-growing-with-the-altitude)). The clearance found is
to the conductor's surface; a finding is a clearance below \\( c \\).
**Voltages** narrows the wires a rule takes (none ticked: every wire, each
at its own voltage).

The program holds **no distance of its own**: the user gives each from
the regulation. The forms follow how codes give them, e.g. EN
50341-1:2001 composes an external clearance of the electrical distance
\\( D_{el} \\) (5.3.5, p. 76; Table 5.5, p. 80) and a further distance
for persons and vehicles — Table 5.4.4 (p. 85): 5 m + \\( D_{el} \\) to
the ground in open country —, and the Swiss LeV, Annex 3, a base plus
0.01 m per kV of nominal voltage (e.g. 7 m + s vertically over the
ground for a regular high-voltage line, s = 0.01 m per kV): **Base + per
kV** with \\( U_0 = 0 \\). The vertical windows' and the radial windows'
distances are two rules, as the codes distinguish the vertical and the
direct (shortest) distance (EN 50341-1, 5.4.1, p. 81; LeV, Annex 3:
*Vertikalabstand*, *Direktabstand*).

## Distances growing with the altitude

*Built, in active development (not approved yet; decided 2026-11-09).*
A rule may say that its distances grow with the height above sea level,
`altitude = { from = "1000 m", per_1000_m = 0.14 }`:

\\[ d(h) = d \cdot \Big(1 + p \, \frac{\max(h - h_0,\, 0)}{1000\ \text{m}}\Big) \\]

with \\( d \\) the rule's distance (fixed or by voltage), \\( h_0 \\) `from`
and \\( p \\) `per_1000_m` — e.g. the Swiss LeV, Annex 6, Table 2.4.1:
+14 % per 1000 m above 1000 m.

- **Which height** — *conservative*: a code gives the increase for the
  place of the air gap; the check takes the **highest point of the
  wire** being checked (a bundle's upper subconductor), for a pair of
  wires the higher of the two. Every point measured on the wire is at
  or below it, so the distance required is never less than at that
  point. The exact treatment would take the height of each measured
  pair of points; the difference is at most \\( p \\) times the span's
  rise in thousands of metres (about 4 % for a span rising 300 m, at
  14 %/1000 m).
- **How far is searched** — the reach of each rule is taken at the
  highest wire point of the weather case, so no target is left out of
  the search.
- **Heights** are the project's, in its vertical datum (LN02, LHN95…):
  a project in local heights must not use the term (the program does
  not check the datum).
- The internal clearances take it at the structure's highest point (its
  members and grounded shapes) or the part's, whichever is higher
  ([Internal clearances](internal-clearances.md)).

## Wind positions

A weather case with wind is solved from each side chosen (left, right or
both, looking ahead along the line) at its full pressure. A case that
gives its own wind direction takes, with both sides, the direction and
its mirror about the line (at an angle θ: θ and 360° − θ; along the line,
0° or 180°, once: its mirror is itself), with one side the direction
alone ([Wind on the line › Clearances and the views](wind.md#clearances-and-the-views)).
Two options, alone or together:

- **Wind steps**: still air and every pressure \\( p_k = k\,\Delta p \\)
  up to the case's (at most 200 steps a side, the step made larger
  beyond), each solved by the line's solver: the wires' own positions,
  strings and clamps where they really swing, the sag of each pressure.
  Exact at the pressures solved, blind between two of them.
- **Swing arc** (the danger-tree check's arc,
  [LiDAR analyses › Wire positions checked](lidar-analysis.md#wire-positions-checked),
  the same code `positions::SwingArc`): each span swung as one about
  its attachment axis (the line through the string tops, at a dead end
  the clamps) between still air and the full blowouts of the sides
  chosen — a **band**: every radius from the smallest to the largest of
  its solved positions at each place along the span, from the smallest
  to the largest of their angles. Since 2026-11-16 the solved positions
  are still air, the full blowouts **and the band's levels**: the wire
  solved at intermediate pressures from each side at most \\( s \\)
  apart (**Decision (2026-11-16):** "go with spacing"; until then a count
  \\( n \\) a side with at least one every 200 Pa): \\( n = \lceil P / s
  \rceil - 1 \\) levels at \\( k\,P/(n + 1) \\) for \\( k = 1 \ldots n
  \\), each rounded to a whole 10 Pa (`positions::BandLevels::at`;
  **band level every … Pa**, `[wind] band_spacing`, `--band-spacing`;
  \\( s = 200 \\) Pa by default, `BAND_SPACING`), held by the band but
  not checked as positions themselves; with the wind steps on, every
  step is a level too (no more solves). A rule file, option or saved run
  of 2026-11-16 with a count (`band_levels = n`) is read as it asked:
  \\( \max(n, \lceil P/200 \rceil - 1) \\) levels, the same as then
  (never fewer). From 1000 Pa up the default spacing gives the levels
  the count's default of 2026-11-16 gave (4 a side, at least one every
  200 Pa), bit for bit; below 1000 Pa fewer (a 500 Pa case: 2 a side
  instead of 4, 170 and 330 Pa; 300 Pa: 1, 650 Pa: 3) — still at most
  200 Pa apart, the spacing measured within the margin (below). Before
  2026-11-16 three positions only: \\( r = \min(R_L, R_0, R_R) \\),
  \\( R = \max(R_L, R_0, R_R) \\). Solves per windy case: 3 + 2n (one
  side, or a wind along the line: 2 + n). For a wind at an angle the
  two blowouts are the direction and its mirror; along the line the band
  runs from still air to its one blowout. The arc's own labels hold here
  too:

  **NOT ON THE SAFE SIDE without the levels (until 2026-11-16):** the
  band of three positions does **not** hold the wire between them in
  general. Measured on a real line of 930 spans and 526 jumpers with
  10 Pa steps from both sides: the steps' centre lines lay outside that
  band by up to 0.23 m at 500 Pa across the line, 0.49 m at 1000 Pa and
  0.69 m at 1300 Pa (about 0.05 m per 100 Pa; the default margin of
  0.15 m held only up to about 390 Pa), up to 0.82 m with the wind
  turned to 30° and 0.70 m at 60° (1450 Pa); 718 of the 930 spans lay
  more than 0.15 m outside somewhere. Where: long, deep-sag spans
  (679 m, 172 m down, 35 m sag: the curve between the blowouts bulges
  out) and spans from a dead end to an angle string (the string at the
  far end swings back through the vertical while the span's own sag
  plane follows the wind, and the radius dips below all three positions
  around 0.45 of the full pressure); steep spans at an angle. On the
  example lines only 0.091 m, which the margin held — the label
  "Conservative" given here until 2026-11-16 was measured on them alone.
  A result computed without levels (spacing 0), or with levels more than
  200 Pa apart, says so (`positions::band_levels_note`: the largest step
  between the solved pressures of any case banded).

  **Conservative (measured):** with the default levels the band holds
  every 10 Pa step within its margin. Measured 2026-11-16 (the steps
  solved apart, the band of a run without steps; centre lines to the
  band without its margin): on the example lines 0.009 m across, 0.0045 m
  at 30°, 60° and along the line (0.091 m and 0.082 m without levels;
  `tests/arc_band.rs`); on the real line (10 Pa steps from both sides, one side along the line: across the line
  as given at 300, 500, 650, 1000 and 1300 Pa, turned to 30° and 60° at
  1000 Pa, along the line at 1000 and 1450 Pa, ice and wind at 700 Pa;
  measured 2026-11-16) at most **0.063 m** with
  the default levels (across at 1000 Pa; at 1300 Pa 0.059 m with the six
  levels the 200 Pa spacing gives; 0.043 m at 30°, 0.051 m at 60°,
  along the line 0.023 m at 1000 Pa and 0.033 m at 1450 Pa besides the
  spans the wind pulls to their chord — 4 and 18, taken at their steps
  (below) —, ice and wind 0.027 m at 700 Pa), against 0.69 m without. The excess grows with the spacing
  of the solved pressures — about 0.3 mm per pascal, whatever the
  case's pressure (0.063 m at 200 Pa apart, 0.091 m at 260, 0.167 m at
  433) — hence the setting is that spacing, 200 Pa by default
  (`BAND_SPACING`; a coarser one is said NOT ON THE SAFE SIDE in the
  results: beyond what was measured within the margin). The
  margin of 0.15 m is that worst excess plus an allowance for other
  lines. Exact: a solve at every pressure (the steps), and between two
  levels the band is a linear envelope of the levels at the stations of
  the three positions' points — the measured excess includes that.

  **Conservative:** every radius between the smallest and the largest of
  the solved positions along the whole arc, for targets on every side —
  below and beside the wire as well as between the axis and the arc
  (above the swinging wire). Until 2026-10-21 the largest radius only: a
  target between the axis and the arc could be nearer a wire at an
  intermediate pressure, which sags less, than to the arc — by 0.47 m on
  the example line (below).

  **Conservative:** the band widened by its margin \\( m \\) on every
  side, 0.15 m by default. Since 2026-10-21 the margin is a parameter
  (`[wind] band_margin`, the windows' **band margin**, `ohl zones
  --band-margin`): a smaller value is less safe and on the user's
  responsibility.

  **Where the band does not apply (2026-11-16):** a wind with a
  component along an inclined span lifts the wire towards, and at high
  pressure through, the line between its clamps (a steep span with the
  wind along the line: on the real line at 1450 Pa from ahead the wire
  passed within 0.2–0.5 m of its chord and its full blowout ended above
  it — the band, a swing about the axis, then missed the steps by up to
  8.7 m, and by 16 m at 2400 Pa; at 1000 Pa from ahead a steep span's
  wire pulled towards its chord lay 0.30 m outside its band whatever the
  number of levels: near the axis its angle turns fast with the
  pressure). A span whose solved positions or levels lie more than
  0.1 m above their own chord (`positions::LIFT_TOLERANCE`) or are
  pulled towards it to less than half of still air's sag
  (`STRAIGHT_RATIO`; a wind across the line sags a wire more, never
  less; `SwingArc::above_axis`), and a span without a band, is said in
  the results; the danger trees, safety
  volumes and `ohl analysis` then also check it at its wind steps of
  10 Pa from both sides (solved for that case when the steps are off).
  Since 2026-12-14 the vertical and radial clearance windows and `ohl
  zones` do too (**Decision (2026-12-13):** "Approve" — a second solve
  pass only for the spans the wind lifts): their states are fixed before
  the solve, so once the bands are made a **second pass** solves the
  sections of those spans alone at every 10 Pa between still air and the
  case's full pressure, from each side its blowouts were solved from
  (`zone_run::lifted_steps`, positions `lifted_only`), and checks those
  spans there, the band kept too (until then they said **NOT ON THE SAFE
  SIDE** for such spans unless the wind steps were ticked). A case
  without such a span solves nothing more, its results bit for bit as
  before. The Wire clearances window (between wires) does the same since
  2026-12-14 (**Decision (2026-12-06):** "Unless it's very critical go
  ahead with recommendations", within the approved change): at those
  steps it solves the spans' sections and every section whose spans come
  within the rules' reach of theirs (by the spans' chords and margins, as
  the other routes' sections are read), with their jumpers when a rule
  between the wires takes jumpers, and checks those spans there against
  every wire solved, the ground, the points and the export's neighbour
  lines (solved at the same steps) — the other wires there targets only,
  their own findings the states' (until then it said **NOT ON THE SAFE
  SIDE** for such spans unless the wind steps were ticked). The band and
  the swing arc of those spans are kept too.

  **Jumpers**: the jumpers a rule checks (`wires` jumpers or
  both) have a band of their own, about the line through their two end
  clamps (blown to the left, the first solve), from the smallest to the
  largest radius of their three positions (`positions::jumper_band`),
  widened by a margin of **their own** \\( m_j \\) (the decision
  of 2026-10-21: `[wind] jumper_band_margin`, the windows' **jumper band
  margin**, `ohl zones --jumper-band-margin`), **0 m by default**. Before,
  they were checked at their solved positions only.

  **NOT ON THE SAFE SIDE** (the jumpers' margin of 0; said in the
  results; on the user's responsibility; exact: the wind steps): with
  \\( m_j = 0 \\) the jumper's band is not conservative between its
  solved positions — on the example line its 10 Pa steps lie up to
  0.307 m outside the band of three positions and 0.18 m outside the
  band with the default levels; on a real line up to 2.1 m without
  levels, and with the default levels up to 0.13 m since 2026-11-17 (0.62 m on 2026-11-16, solving the jumpers as the wind rises; 1.9 m before: two jumpers solved in other shapes between 140 and 170 Pa, [Jumpers](jumpers.md#stable-shapes-and-the-shape-it-keeps-as-the-wind-rises))
  ([the swing arc](lidar-analysis.md#wire-positions-checked)).
  The value that holds a jumper is the user's to enter for their jumpers
  (the wind steps show it). Since 2026-11-16 a stiff jumper is solved as
  the wind rises from still air, never at an unstable equilibrium
  ([Jumpers](jumpers.md#stable-shapes-and-the-shape-it-keeps-as-the-wind-rises));
  since 2026-11-17 it is also solved as the wind falls from the case's
  pressure back to each pressure solved and to still air, and the band
  holds both shapes; a jumper that snaps over to another stable shape on
  the way is said per case — checked in both shapes where the falling wind
  holds it, else **NOT ON THE SAFE SIDE** —, one with a second stable
  shape in still air is checked in both shapes in still air since
  2026-12-14 (a position of its own; in the wind **NOT ON THE SAFE SIDE**
  unless a falling wind reaches it: [Jumpers](jumpers.md#a-second-shape-in-still-air)),
  and one whose shape jumps between the band's pressures
  is solved every 10 Pa there
  ([Jumpers](jumpers.md#as-the-wind-falls-again)). A point of a solved position on
  the band's axis (nearer than 1 µm, `positions::ON_AXIS`: a jumper's end
  at the axis's own end clamp) gives the band no angle there — its
  direction was the solver's rounding and could turn a jumper's band
  through the top (found 2026-11-16 on the tutorial line).

  **Conservative:** the arc runs from the smallest to the largest angle
  of its solved positions (\\( \varphi_L, \varphi_0, \varphi_R \\) and
  the levels').

  **Simplification:** a rigid swing about the axis through the
  attachments. Suspension strings swing with the wind and their clamps
  move along and across the line; the sag in the plane of the load
  changes with the pressure. The true positions lie near the arc, not on
  it. Exact: a solve at each pressure (the steps, at the pressures they
  solve).

### The wind settings in short

The windows' wind controls (Vertical, Radial and Wire clearances, Safety
volumes) and what each one is above:

| Control | Symbol, default | What it is | Label |
|---|---|---|---|
| **swing arc** | on (Wire clearances: off) | the band about the attachment axis between still air and the blowouts, with its levels | Conservative (measured) with the default levels; Simplification: the rigid swing |
| **wind stepped**, **step** | \\( \Delta p \\) = 50 Pa | still air and \\( p_k = k\,\Delta p \\) up to the case's \\( P \\), each solved; at most 200 steps a side (the step made larger beyond) | exact at the pressures solved, blind between |
| **from** | both sides | the wind from the left (the wires blown to the right), from the right, or both, looking ahead along the line; a case with its own direction: that direction and its mirror about the line | — |
| **band level every** | \\( s \\) = 200 Pa | \\( n = \lceil P/s \rceil - 1 \\) levels a side at \\( k\,P/(n+1) \\), each a whole 10 Pa; 0: none | 0 or \\( s > \\) 200 Pa: NOT ON THE SAFE SIDE (said) |
| **band margin** | \\( m \\) = 0.15 m | every distance to a span's band less \\( m \\) | Conservative; below 0.15 m less safe (said) |
| **jumper band margin** | \\( m_j \\) = 0 m | every distance to a jumper's band less \\( m_j \\) | at 0 m NOT ON THE SAFE SIDE (said) |

![Left, in plan: a wind from the left blows the wire to the right, looking ahead along the line; middle, the wind steps at 0, Δp, 2Δp … up to the case's pressure; right, the swing arc covering every angle between still air and the blowouts](../images/clearances/wind-choice.svg)

![Two cuts square to a span's axis: left, the band of still air and the blowouts only, the wire between lying outside it; right, with band levels the band holds it, widened by the band margin m](../images/clearances/band-levels.svg)

*The sides, the steps and the arc; and why the band has levels (schematic).*

### The radial distance to the arc

As for the danger trees: the point \\( q \\) projected on the axis at
\\( s_q \\), at radius \\( \rho_q \\) and angle \\( \varphi_q \\) in the
plane square to the axis there: within the band's angles the radial gap
— 0 for \\( r \le \rho_q \le R \\), \\( r - \rho_q \\) inside it,
\\( \rho_q - R \\) outside it — (with the distance along the axis beyond
the span's ends), else the distance to the nearer end edge (the radial
segment from \\( r \\) to \\( R \\) at \\( \varphi_L \\) or
\\( \varphi_R \\)). The clearance takes off the bundle radius, the largest
allowance of the three wires (**Conservative:** the bundle's outer
envelope) and the band's margin.

### The vertical distance to the arc

Definition: the vertical clearance of \\( q \\) to the band is the
smallest vertical clearance of \\( q \\) to any wire in it — **the
height of the band's lowest point over \\( q \\)'s plan position**, among
the band's points within the zone's half width \\( w \\) across the line
(and, with a depth, within \\( d/2 \\) along it); for a point above the
band, its height above the band's highest such point; 0 where \\( q \\)
lies between the two (a wire passes through it at some angle and
radius).

At a place \\( s \\) along the axis (unit vector \\( \mathbf u \\), its
horizontal part \\( u_h = |\mathbf u_{xy}| \\), its rise \\( u_z \\)), the
arc's point at angle \\( \varphi \\) is
\\( C(s) + R(s)(\cos\varphi\,\mathbf d + \sin\varphi\,\mathbf r) \\), with
\\( \mathbf d \\) the downward vertical made square to the axis
(\\( u_z\,\hat{\mathbf h} - u_h\,\hat{\mathbf z} \\)) and \\( \mathbf r \\)
horizontal, to the right. So it lies
\\( R\cos\varphi\,u_z \\) further along the line in plan than the
centre, \\( R\sin\varphi \\) to the right, and
\\( R\cos\varphi\,u_h \\) below the centre. Over the plan position
\\( (h, y) \\) of \\( q \\) (along the line from \\( A_1 \\), to the right
of the axis):

1. the band's points within the zone's width: the point at radius
   \\( \rho \\) and angle \\( \varphi \\) is \\( \rho\sin\varphi \\) to the
   right and \\( x = \rho\cos\varphi \\) "down" (in the plane square to
   the axis), so the admissible set is the annular sector
   \\( r \le \rho \le R \\), \\( \varphi_L \le \varphi \le \varphi_R \\) cut
   to the strip \\( |\rho\sin\varphi - y| \le w \\);
2. its lowest point is where \\( x \\) is largest (the highest: where it
   is smallest). \\( x \\) is linear in that plane, so its extremes lie on
   the set's boundary: on the circles of radius \\( R \\) and \\( r \\)
   (the ends of their admissible angles,
   \\( \sin\varphi \in [(y-w)/\rho,\ (y+w)/\rho] \\) within
   \\( [\varphi_L, \varphi_R] \\), and \\( \varphi = 0 \\)) or on the two end
   edges where the strip cuts them (\\( \rho = (y \pm w)/\sin\varphi_{L,R} \\)
   within \\( [r, R] \\)) — a handful of candidates, the extreme taken;
3. the place over \\( h \\): \\( s = (h - x(s)\,u_z)/u_h \\),
   solved by fixed-point steps from \\( s = h/u_h \\) (each a contraction
   by about \\( |dR/ds|\,u_z/u_h \\), far below 1 on a span), to
   \\( 10^{-6} \\) m. A point beyond the span's ends, or with no angle
   within the band, is not in the zone.

With a depth, the heights \\( f_-, f_0, f_+ \\) of the lowest point at
\\( h - d/2, h, h + d/2 \\) give the bound
\\( f_0 - \max(|f_0 - f_-|, |f_+ - f_0|) \\) (and the ends themselves) for
the lowest point over the slice. **Simplification:** this bound is exact
where the lowest point's height is convex along the line, as a hanging
wire's (and for a straight piece); a wire kinked by a point load between
two places 0.1 m apart could dip below it by millimetres.

In the swing band the bundle radius and the allowance are taken off
**vertically**, \\( r/\cos\beta \\) with \\( \beta \\) the slope of the
span's axis, as the still-air vertical does (above; 2026-11-08 — before
radially, \\( r(1/\cos\beta - 1) \\) too large on a sloping span, not on
the safe side: 4.6 mm for 30 mm on 30°, more for a bundle). The band's
pruning takes the same larger radius, so nothing within reach is passed
over; a level span is unchanged. Test: `the_swing_arc_by_hand`.

**Check by hand** (`benchmarks/clearance/danger-trees.toml`,
`arcclear-001…006`): a level 100 m span 20 m up, sag 4 m in still air and
5 m blown ±40°; at mid-span the band runs from \\( r = 4 \\) to
\\( R = 5 \\) m. A point 4 m to the right at
\\( z = 10 \\) m, \\( w = 1 \\) m: \\( \sin\varphi \in [0.6, 1] \\), so
\\( \varphi \in [36.87°, 40°] \\); the lowest point at 36.87°
(\\( \cos = 0.8 \\)) is at \\( 20 - 4 = 16 \\) m: vertical 6 m (radially
\\( \sqrt{4^2 + 10^2} - 5 = 5.770 \\) m). The span inclined by 30 m: at
mid-axis the arc's lowest point is \\( 5 \times 0.2873 = 1.437 \\) m
further along in plan than the centre and \\( 5 \times 0.9578 = 4.789 \\)
m below it, at \\( z = 30.211 \\) m over \\( x = 51.437 \\) m: a point
there at 25 m is 5.211 m below — not the 4.794 m the point's own place
along the axis would give. A point 2 m below the axis at mid-span
(\\( z = 18 \\) m) lies above the band: its highest point within 1 m
across is on the inner circle at \\( \sin\varphi = 1/4 \\) (the 40° end
edges cross the strip only at \\( \rho = 1/\sin 40° = 1.556 \\) m, inside
\\( r \\)), at \\( 20 - 4\cos 14.48° = 16.127 \\) m: vertically 1.873 m,
radially \\( r - 2 = 2.0 \\) m (the arc alone at \\( R \\): 2.899 m and
3.0 m). A point inside the band (\\( z = 15.5 \\) m): 0 both ways.

![The check by hand at mid-span: the band from 4 m to 5 m, a point 4 m right at 10 m with the band's lowest point in its strip 6 m above it, and a point 2 m below the axis 1.873 m above the band](../images/theory/vertical-arc.svg)

*The vertical distance to the band in the check by hand, to scale.*

### The ground under the arc

The ground is a TIN: the vertical and radial clearances of the band to
it are those of the lines over its boundary — the wire swung to angles
every \\( \Delta\varphi = 2e/R_{\max} \\) (\\( e = \\) 2 cm,
`zone::ARC_TOLERANCE`) at the band's outer radius and again at its
inner radius, and the two end edges at fractions of the thickness every
\\( \Delta\rho \le 2e \\) — each a polyline through the band's points at
every station, checked as a solved wire (exact for its polyline). Every
point of the band's boundary lies within \\( e \\) of one of them at its
station, and a ground that reaches into the band crosses its boundary,
so the boundary's clearances are the band's.

**Conservative:** each such wire is taken \\( e \\) thicker (its
clearances 2 cm smaller), the zone \\( e \\) wider on each side (and
\\( 2e \\) deeper), and vertically each piece \\( e\,s \\) lower
(\\( s \\) the steeper of its rise per plan length and its
neighbours': a point of the arc \\( e \\) away from the wire's point
lies over ground the piece passes over up to \\( e\,s \\) higher or
lower), so that no point of the band between two of them can be nearer
the ground than reported. Exact: the distance between the swept surface
and the TIN (no closed form).

The outer surface's angles nearest the hanging position are checked
first, then the inner surface and the edges; a piece of
the next angles that cannot come below the lowest clearance found so
far, nor below the required clearance, is passed over (its bound from the
highest ground near it, as below): the counts and the lowest clearance
are those of every angle checked in full.

## Wire to wire on the swing arc

The Wire clearances window ([wire clearances](../user-guide/wire-clearances.md))
checks the line's own wires against each other on the swing arc too (decided 2026-10-28;
`ohl_clearance::wire_arc`). Two wires do not swing independently: one
wind blows on both. So the spans are swung **together**: for a windy case
of pressure \\( P \\) and a side, the pressure \\( p = f P \\),
\\( 0 \le f \le 1 \\), and at every station of a span, about its
attachment axis,

\\[ \tan\varphi(f) = \tan\varphi_0 + f\,(\tan\varphi_1 - \tan\varphi_0),
\qquad r(f) = r_0 + f\,(r_1 - r_0), \\]

from the still-air \\( (\varphi_0, r_0) \\) and the full blowout's
\\( (\varphi_1, r_1) \\) (both solved). The tangent of a rigid swing is
the wind load over the weight per metre, and the wind load grows with the
pressure: a heavy span swings less than a light one at the same
pressure, as it does.

**Sampling.** \\( d\varphi/df = \Delta / (1 + \tan^2\varphi) \le \Delta \\)
(\\( \Delta = \tan\varphi_1 - \tan\varphi_0 \\)), so no point moves more
than \\( r_{\max} \Delta + |r_1 - r_0| \\) per unit of \\( f \\). The swing is
sampled in \\( n \\) steps of \\( f \\) such that this over \\( n \\) is at most
0.1 m (at most 2000 steps: a longer swing coarser), and at each sample
every rule between the line's wires is checked as in any case. To keep a
long line fast, the whole line is first swung in steps of 1 m, each wire
taken 0.5 m thicker: a pair meeting every rule there meets it everywhere
on the swing (the bound below); only the pairs that may not, and per rule
those within a coarse step of its lowest, are then swung alone in the
0.1 m steps. The result is the fine pass's.

**Conservative.** Between two samples a point is never farther than half
a step from one of them: each wire is taken that much thicker. The rigid
swing is not the wire's solved position at the pressures between; each
wire is also taken thicker by its **band margin**, as for the ground
(spans: the measured worst excess of the intermediate pressures plus an
allowance; jumpers: the user's, 0 by default). Both are taken off every
clearance.

**NOT ON THE SAFE SIDE — jumpers at a jumper band margin of 0 m** (the
default; said in the results and under the wind before Run). What is left
out: the jumper's positions between its solved ones. Why it can be unsafe:
a jumper does not follow the rigid swing between its blowouts — on the
example line its 10 Pa steps lie up to 0.18 m outside its band with the
default levels (more on a real line, see
[Wind positions](#wind-positions)), so a pair with a jumper can come
closer than found. What makes it safe: a jumper band margin that holds
your jumpers, or the wind steps (each position solved exactly).

**NOT ON THE SAFE SIDE — case pairs at their full wind only.** What is
left out: a rule's case pairs are not swung nor stepped (each case at its
full wind). Why it can be unsafe: two wires in two cases may come closest
at a pressure between. What makes it safe: a weather case of its own at
the pressure where the pair comes closest, or a rule without the pair
that the swing checks. Said with the arc or the steps on.

**Not covered.** Wires of other lines are not on this arc
(`ohl line --other-line` checks them at the cases' positions).

**Sources.** EN 50341-1:2001, 5.4.3 and Table 5.4.3 (p. 84): the
clearances *within the span*, phase to phase \( D_{pp} \) and phase to
earth wire \( D_{el} \), in still air at the maximum conductor
temperature and with ice; under wind other than the extreme wind reduced
by a factor \( k_1 \), and under the extreme wind \( D_{50Hz} \); \( k_1 \)
and the wind are left to the national annexes; its NOTE allows
approximation methods for similar conductors in still air. 5.4.2.2.3
(p. 83) names the wind cases. The window checks the distances and cases
your rules give; no value is built in.

## Arc or steps: speed and quality

Measured on the example line (`zone_arc` test) and on an invented line
of 600 spans (180 sections, 1 million invented points; `zone_speed`,
release build, 10 cores), one windy case of 650 Pa (600 Pa on the
example):

*The example line* (9 spans, the synthetic survey, 4000 invented points
within 14 m of the wires; rules of 7 m to the ground and to the points;
the solves of this small line take a millisecond each):

| | wind steps, 50 Pa | swing arc (band) | swing arc (before) |
|---|---|---|---|
| solves | 25 | 3 | 3 |
| vertical: solved, checked | 17 ms, 13 ms | 5 ms, 159 ms | 5 ms, 103 ms |
| radial: solved, checked | 17 ms, 24 ms | 5 ms, 270 ms | 5 ms, 193 ms |

*The invented long line* (600 spans of 350 m, three phases, 180 sections,
10⁶ points; rules of 7 m to the ground and 5 m to the points; a shared
computer, ± 20 %):

| | steps, 10 Pa | steps, 50 Pa | swing arc (band) | swing arc (before) |
|---|---|---|---|---|
| solves | 131: 56 s | 27: 12 s | 3: 1.5 s | 3: 1.3 s |
| vertical, ground | 7.1 s | 2.1 s | 9.4 s | 5.9 s |
| vertical, points | 10.0 s (10 µs a point) | 2.1 s | 1.3 s (1.3 µs) | 0.9 s (0.9 µs) |
| radial, ground | 38 s | 4.4 s | 38 s | 27 s |
| radial, points | 18 s | 2.0 s | 0.6 s | 0.9 s |
| lowest vertical clearance to the ground | 13.953 m | 13.960 m | 13.085 m | 13.235 m |

The band's ground check is the slower (about 1.4 to 1.6 times the arc's
before, measured 2026-10-21 on the same shared computer, ± 20 %): it
checks the band's inner surface and its end edges besides the outer
surface. Its lowest clearance to the ground is the arc's less the
band's margin (0.150 m): the ground lies outside, where the outer
surface was already the nearest.

The arc's solves and its point checks are a few per cent of the steps';
its ground check is not: the wire swung every 2 cm of the arc is many
wires (hundreds per span), each checked against the TIN — on the small
example line the steps are the faster, on a long line with fine steps
the arc (vertically 8 s against 73 s at 10 Pa and 16 s at 50 Pa;
radially, with the ground, 29 s against 113 s and 19 s).

- **Why the arc is faster.** Three solves per windy case (still air,
  left, right) and, since 2026-11-16, its levels (2n: 8 by default; the
  tables above were measured with three) instead of one per pressure and
  side — \\( 1 + 2\,P/\Delta p \\): 25 at 50 Pa, 131 at 10 Pa for
  650 Pa — and one closed-form distance per point and span instead of one
  per position. The solves and the per-position search both grow with
  the number of positions; the arc keeps the positions checked at one
  band per span, whatever its levels.
- **What the arc gains.** It covers every angle between the blowouts
  continuously; the steps see the wire only at the pressures they solve
  and are blind between two of them. it takes every
  radius between the smallest and the largest of the three positions,
  widened by its margin (**Conservative** for targets on every side, see
  above).
- **What it simplifies.** The rigid swing about the attachment axis
  (**Simplification**, above): suspension clamps move along the line and
  the sag changes with the pressure, so the true positions are near the
  arc, not on it. The steps are exact at the pressures they solve: where
  a point lies close to the wire at an intermediate pressure, the steps
  give its distance to the solved wire, the arc its distance to the rigid
  swing. Measured on the example line (`zone_arc`, every span's lowest
clearance to the ground and to 4000 invented points): with the band
(2026-10-21) the arc is never above the steps (50 Pa), vertically nor
radially (radially at least 0.189 m below them at every span; with the
default margin), and below
them by up to 1.22 m elsewhere. Before, at the largest radius only, it
was radially above them by up to 2.1 cm (S2's first span, a point 2.2 cm
from the solved wire at some pressure, 4.2 cm from the arc), and a point
placed on the wire solved at 300 Pa (S1's first span, mid-span) was
0.47 m from the arc: at 300 Pa the wire sags less than at the full
pressure, so it passes 0.47 m nearer the axis than the arc. That point
now lies inside the band (clearance 0 less the conductor and the margin).
With steps of 10 Pa from both sides on the example lines no stepped
position lies outside the band widened by its margin (at most 0.091 m
outside the band of three positions, 0.009 m with the default levels;
the arc alone missed them by up to 1.53 m: `tests/arc_band.rs`); on a
real line of 930 spans the band of three positions missed them by up to
0.69 m (not on the safe side), the band with the default levels by
0.063 m ([Wind positions](#wind-positions)). Never read "no loss" into the arc: it is a
  conservative envelope with a simplification, not the steps' exact
  positions.
- **Both together** (the steps and the arc) check the steps' positions
  and the arc: the smaller of the two at every span.

## Shared solves

Each run solves each distinct case once (2026-11-16,
`positions::solve_key`, `zone::solve_states`): the weather case as the
solve reads it — every field but its name, description and tags, and
across the line not its direction (the solve reads the side there).
Cases that differ by their wind pressure alone (a **family**,
`positions::family_key`: the same temperature, ice, side and direction,
air density) share their solves at the same pressures: stepped by
10 Pa, the 800 Pa case's steps are the 500 and 600 Pa cases' steps and
full blowouts, so a family costs the solves of its largest member; the
band's levels (whole 10 Pa) are steps too. Each case's positions are
bit for bit those of solving it alone (`positions` test
`cases_of_one_family_share_their_solves`, `zone` test
`band_levels_and_shared_solves_of_the_states`). A wind from another
direction (along the line, at an angle) is a family of its own: the
wires sway differently, nothing is derived from another direction. On a
real line's 76 windy cases stepped by 10 Pa from both sides with the
band: 11,266 solves asked, 3,541 made (−69 %); the project's 150 windy
cases (each wind twice, from 90° and from 270°): 22,340 asked, 3,557 made
(−84 %). The band alone (4 levels): 888 asked, 621 made. Measured on one
family (10 °C, 200 to 650 Pa, steps and band): 131 solves in 118 s
together against 413 solves in 200 s one case at a time (a computer
shared with other work), the positions bit for bit the same. A case's
band is made about the span's axis as **the case's own** first solve
gives it (2026-12-14, **Decision (2026-12-13):** "Approve" — the bands
independent of the order of the cases): bit for bit the band of that case
solved alone, whatever the other cases and their order (positions test
`the_bands_do_not_depend_on_the_order_of_the_cases`). Until then it was
made about the axis of the run's first solve: at a dead end the clamp
moves with the case, so a band depended on which case came first (by that
clamp's movement; the wire positions did not). The span keeps one axis for
the bounds of its distances (the first solve's); a band about another
axis is bounded about it from its centres' distance plus its radius, in
every direction — a lower bound, coarser than its own, so a check never
misses a distance. Before 2026-12-14 the jumpers' bands of every case but
the first were bounded as if about the span's axis, which they were not.

## How it is made fast

How the computation is made fast, with its measured times: [Performance](../development/performance.md#clearances-how-they-are-made-fast).
