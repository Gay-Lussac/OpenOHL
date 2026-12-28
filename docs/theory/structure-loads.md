# Structure loads from load cases

*Built, in active development (not approved yet).* How a load case of
the [Load cases library](../user-guide/load-case-library.md) becomes the
loads on each structure — what each part of a case does, the sources
the parts follow and what is left out. The details of each step are on
the pages linked; this page puts them together in the order of the
form's sections. Implemented in `crates/ohl-loads` (`lib.rs`,
`options.rs`, `spans.rs`, `body.rs`, `analysis.rs`).

**Sources.**

- EN 50341-1:2001, 4.2.10.1 (p. 62–63): "the load case giving the
  maximum loading effect in each individual member shall be considered";
  the components of the conductor tension at the attachment points,
  including vertical and horizontal angles; partially installed circuits
  and sub-conductors to be considered.
- EN 50341-1:2001, 4.2.10.2 and Table 4.2.7 (p. 63–64): the standard load
  cases — 1a extreme wind, 1b wind at minimum temperature, 2a uniform
  ice, 2b ice on one side of the support (transversal bending), 2c
  unbalanced ice along the line (longitudinal bending), 2d unbalanced
  ice for torsion, 3 combined wind and ice, 4 construction and
  maintenance, 5a and 5b security loads; the wind normal to the line and
  at other critical angles (45°, "quartering wind", usually decisive),
  optionally on all spans in one direction; the reduction factors
  \\( a = 0.5 \\), \\( a_1 = 0.3 \\), \\( a_2 = 0.7 \\), \\( a_3 = 0.3 \\),
  \\( a_4 = 0.7 \\) where the national annex gives none, the non-uniform
  ice generally up to 3 consecutive spans (p. 64; Figures 4.2.4 to 4.2.6,
  p. 65–66).
- EN 50341-1:2001, 4.2.7 (p. 61): security loads — the residual static
  load of a released conductor at its attachment (torsional, a)), and
  the unbalanced loads of a fictitious overload equal to the
  conductors' self-weight in all spans in one direction (longitudinal,
  b)); at the normal ambient reference temperature without wind or ice.
- EN 50341-1:2001, 4.2.11 and Table 4.2.8 (p. 66): partial factors on
  the actions — wind \\( \gamma_W \\) 1.0 / 1.2 / 1.4, ice \\( \gamma_I \\)
  1.0 / 1.25 / 1.5 by reliability level, self-weight \\( \gamma_G = 1.0 \\),
  construction and maintenance \\( \gamma_P = 1.5 \\), security
  \\( \gamma_{A1} = \gamma_{A2} = 1.0 \\).
- SIA 261:2014, 5.2.4, 5.2.5, 5.3.4: the snow on the structures, data of the bundled plugin `sia263`
  ([Snow on the structure](structure-wind.md#snow-on-the-structure)).

OpenOHL ships **no code's values**: a design-code plugin writes a code's
cases and factors from the engineer's parameter file; the default cases
are arbitrary values for checking.

![A structure seen from above with the line through it: x to the right looking ahead, y ahead; at an attachment the load's components V down, T across and L along; the spans behind and ahead, a broken span behind, ice on the spans ahead only; the wind on the body from θ](../images/loads/load-case-parts.svg)

*The structure's axes and the parts of a case.*

## The loads at the points

Each section is solved with the finite elements in the case's weather
and the wires' condition ([Finite-element wire systems](wirefe.md)); at
each point of a structure its strings hang on, the load is the
reaction there reversed — a V-string one per point, a wire fixed to the
structure at its wire point. Sections sharing a point add up; sections
sharing strings are solved together and counted once. The components
are in the **structure's axes** (\\( x \\) to the right looking ahead,
\\( y \\) ahead, \\( z \\) up; a turned structure in its own): V the
vertical, T the transverse (across), L the longitudinal (along) — at a
line angle the wires' pull across the structure is part of T, as EN
50341-1 4.2.10.1 asks ("the effect of vertical and horizontal angles").
At calculation level 3 and 4 the structures' flexibility takes part in
the solve ([Structure flexibility](structure-flexibility.md#structure-loads-at-level-3)).

**Exact** within the wire model: no ruling span, each span its own
tension, the strings swung.

**The wind on the strings.** Of the wind \\( p A \\) on a string half acts
on each of its ends. The half at a wire point is part of the solve (it
swings the string); the half at a point of the structure goes to that
point's load. Together the structures take the wind on the wires and the
whole wind on the strings, whatever these hold: suspension, tension, V,
strings under strings, braced posts. A string that holds only a jumper's
end gives its whole wind to its top, a fixed post its own at its middle.
Until 2026-12-24 the half at the structure was left out, and all of it on
a string holding only a jumper's end: **not on the safe side**, by
\\( p A / 2 \\) per string. Invented example, two spans of 300 m, a wire of
28 mm, 500 Pa: the supports took 8514 N together with a string of
0.4 m², where the wires and the string catch 8614 N; at the crossarm 2.5 %.
(Where the wind blows against the pull of an angle, the load across is
smaller with it: such a structure is judged by the wind from its other
side.)

### Strings and counterweights without a wire

Every string and every counterweight of a structure is in its loads once,
with a wire on it or without (`ohl_loads::unheld`). In the solve of a
section are the strings that move with its clamp and their counterweights;
in a jumper's, those of its support clamps and the strings it ends on. What
is in none of them is added where it hangs:

- a string without a wire, one whose conductor the case removes, one of a
  circuit not strung yet: its weight and the whole wind on it (its area ×
  the wind of the case at the structure, from the case's side);
- a counterweight on a wire point fixed to the structure or on a fixed
  post's top (at the post's base with its lever), at a wire point where only
  a jumper ends, at a clamp between two broken spans, at the clamp of another
  section in an assembly several sections hang on (where the wires hang is
  still solved without that weight);
- a hinged post holding nothing, with its brace, as it hangs
  ([Post insulators](post-insulators.md#a-pivoting-post-held-by-what-is-attached-to-it)).

A single string has all of it at its top. Where several strings hold one
wire point (a V, strings below strings), half of each string's weight and
wind is at each of its ends, and what is at a wire point goes up the strings
holding it: along each of them **as drawn**, with the smallest forces that
carry it, none in a string that would have to push. **Simplification:** the
strings are not turned to where they would swing in the wind; what they
cannot carry along themselves is shared equally. The sum over the structure
is exact, the split between two crossarm points of a V in the wind is not.

They get no ice, as the strings a wire hangs on get none. A string whose
insulator assembly is missing from the library is named, nothing is made up
for it. Those of a wire that did not solve are missing with it: the
structure is then incomplete, as before.

**Before 2026-12-27** none of these was in the loads: **not on the safe
side**. In the invented example line, a string of 5 kN with 3 kN on a wire
point beside it, both without a wire, 2 m from a pole's axis, changed
nothing at the pole; they bend it by 16 kN·m. Loads computed before are out
of date where a structure has such strings or weights; a structure without
them has the same loads to the last bit.

#### In load cases that name wire sets

In OHL-Structure and OHL-Foundations a table of line forces can name wire
`sets`, as those a design code's plugin makes do. What hangs at a point of
its own with no wire set (a string without a wire, a fixed counterweight, a
jumper's support string) is in none of these tables, and is on the structure
in every one of these cases. It is taken **once in the case** (since
2026-12-27; before, it was left out, not on the safe side):

- **Its force** \\( F_r \\) is the one the line sent at the point in a result
  \\( r \\) the case takes. All of them have its weight; the wind and the ice
  on it are those of that result.
- **Its factor** on each axis is the one of the case's tables where they
  agree, as on the strings the wires hang on. Where they differ (1.3 on one
  side, 0.9 on the other), those are factors on wires, and it takes the
  case's factor on what is no wire's: on the structure's own weight for the
  vertical force, on the wind on the body for the two horizontal ones (the
  largest of several winds). A case with none of these gives it the largest
  factor of its tables.
- **Of several results** the one with the largest
  \\( \lvert \gamma F_r \rvert \\).
- **A point turned off** in one of the case's tables stays off.

A table that names no sets takes every point there; nothing is added beside
it.

**Not on the safe side** where the largest force or factor was taken and
the load relieves the structure: a weight that holds it down against uplift
or bends it back is then too large. The row of the load table and the case's
result say so. Safe: try the smaller one too, typed over it in the load
table. With one result and one factor, as in the cases a design code's plugin
makes so far, nothing was chosen and nothing is said.

**Not on the safe side** where the structure's file has a string or a
counterweight at such a point and the line sent no load there: its weight and
wind are left out of the case, and the result names the point. Line values
computed before 2026-12-27 are the usual reason. Safe: compute the line's
loads again and send them, or add the load at the point. A string of the line
at a point the structure's file does not have gets a row without a value.

**A circuit not strung yet.** In a case for a building stage no table names
the sets of the wires still missing. Their strings, counterweights and posts
hang there already (since 2026-12-28; before, they were left out, not on the
safe side). The line sends, beside its forces at each point, the part of them
that is no wire's: what the line would have there with no wire and no jumper,
by the rules above. At a point of which the case names **none** of the sets
this part is taken once, with the factor and the result chosen as for a point
without a set:

\\[ F = \gamma \bigl( G_\text{strings} + W_\text{strings} \bigr) \\]

with \\( G \\) their weight and \\( W \\) the wind on them, and nothing of the
wires' forces. A point of which the case names at least one set has all that
hangs there in that table already, so nothing is added. A broken wire is no
such stage: its case names every set strung, and only that wire's pull is
gone.

A **jumper** is strung when every wire it joins at the structure is: the line
sends, for each point, which wires those are. A point that holds only jumpers
not strung yet (a jumper's support string at a point of its own) has the
strings alone too, by the same formula.

- **Hung already, or not?** The line cannot know it, and neither answer is
  the safe one by itself: the strings' weight on the arm opposite a strung
  circuit balances a part of its load. On the example line's T2 with strings
  of 5 kN (invented), one circuit strung and high wind towards it, the largest
  usage is 30.9 % with them and 31.3 % without; with the wind from the other
  side it is 25.2 % and 20.5 %. So a load case a design code makes for a
  building stage is made **both ways** (since 2026-12-28), once with the
  strings and once without, and every check takes the larger usage \\( \eta \\):

  \\[ \eta = \max \bigl( \eta(F_\text{hung}), \eta(0) \bigr) \\]

  unless the user says which it is; then that way alone. **Not on the safe
  side:** in between (some hung, some not) is not calculated. The strings that
  hang can load the structure while the missing ones would have balanced a part
  of it, so it can be worse than both. The result says so where a stage made
  both ways lacks more than one wire. Safe: turn the points of the missing
  strings off one by one.
- **A load case written by hand** is not doubled: its strings count as hung.
  The row and the result say **NOT ON THE SAFE SIDE** with the points. Safe
  with the same load case a second time, those points turned off in it.
- **Simplification:** a point can hold a wire or a jumper of the case and one
  that is not strung: two circuits on one string or one post, two jumpers on
  one support string, half a jumper on the clamp of a wire that is strung
  while the wire at its other end is not. The line's sum is then taken with
  both. The pull, the weight and the wind of the one not strung are counted
  too much; where they relieve the structure (a pull against that of the wires
  strung, a weight that holds it down) more load gives a better result than
  the true one. **Not on the safe side:** the row and the result say so (since
  2026-12-28), one remark per case with the points. Safe with a load case of
  the line in which those conductors are removed, its forces taken for every
  set of these points. The same is said where nobody can tell whose a jumper
  is: it ends on taps, or the line's values are from before that day.
- **Line values sent before 2026-12-28** have only the sum with the wires.
  The part is then left out and the row and the result say **NOT ON THE SAFE
  SIDE** with the points. Safe: compute the line's loads again and send them.

**Validated** (`ohl-loads`, `unheld_tests.rs`): in still air, for every kind
of holder (suspension, dead end, V, strings below strings, fixed and hinged
posts, two sections on one assembly, a jumper's support clamp and its end,
no wire), the structures together carry the wires' part and each
string's and weight's own once; a string without a wire is in a structure's
load table in OHL-Structure and on its feet in OHL-Foundations, times the
case's vertical factor. By hand (`ohl-structure-loads`,
`bare_points_tests.rs`): the choice of factor and result above; on the
example line, a case naming the wires' sets has the same force there as one
taking every point, also at a jumper's support string. The strings alone are,
for every kind of holder and in wind, what the line has with every conductor
removed; on the example line, a stage with one of two circuits has over all
its points together the forces of the line's own case with the other conductor
removed, and a case with a broken wire those of both circuits, each once
(`ohl-structure-tests`, `made_cases.rs`). There too: T2 above made both ways
gives 31.3 %, the worse of its two results; and the example plugin's building
stage from the line's values to the members. A structure on routes with
different versions of its type sends for each case the strings of the version
it was solved with (`strings_without_a_wire.rs`). A jumper on a support string whose
branch is not strung leaves the string's 400 N alone
(`strings_without_a_wire.rs`).

## The weight span of a structure check

The check against [allowable
spans](../user-guide/loads.md#structure-usage-capacity-checks) takes the
length of wire hanging on a conductor position. The two spans held there
can carry different loads per metre \\( w_i \\): local ice, a load case's
[own weather on single spans](../user-guide/loads.md#version-8-ice-and-wind-on-single-spans-casespans)
(its factor on the ice load, its added weight), some subconductors gone, or
another wire on the other side. Each span's part of the vertical load,
\\( V_i \\) (down positive, its end pull as solved), is taken over its own:

\\[ L_g = \sum_i \frac{V_i}{w_i} + \frac{V - \sum_i V_i}{w} \\]

\\( V \\) is the whole vertical load at the position without the strings.
What no span carries (a jumper, a hanging weight) is no length of a
span. **Conservative:** it is taken once over the largest \\( w_i \\) there
and once over the smallest; the smaller result goes against the minimum
weight span (uplift), the larger against the allowable one. With one
\\( w \\) at the position all this is \\( V / w \\).

The sum \\( V \\) over one load per metre would not do, whichever is
taken: 1000 N down at 20 N/m on one side and 900 N up at 10 N/m on the
other are \\( 50 - 90 = -40 \\) m, though \\( V \\) points down.

A load case that takes the structures' local conditions has its wind and
weight spans on the line its wires were solved on, with each span's
local wind and ice. (Until 2026-12-23 the weight span was taken over the
weather case's own ice, too long with a factor above 1, and the wind
span without the local wind.)

The \\( w_i \\) come from the solve itself: the wire's weight, the ice with
the span's local factor and then the load case's, the case's added weight,
times the subconductors that carry them. The **wind span** counts a load
case's wind factor on a span as it does a local one: the length that takes
the same wind at the case's own pressure. (Until 2026-12-23 neither span
took a load case's own weather on single spans into account. No usage
came out too low by it: the allowable spans are not checked in such a
case, only the two lengths were shown. With some subconductors gone from
a span its part was taken over the whole bundle's load, too short: **not
on the safe side** for a span pulling up.)

With a broken wire in every span in turn, and at calculation levels 3
and 4, a case has several solves. \\( L_g \\) is worked out in **each on
its own**, the least and the largest kept. (Until 2026-12-23 it was that
of the largest vertical load only: **not on the safe side** for uplift,
as the least may belong to another break.)

Tested: local ice of factor 2 and local wind of factor 1.5 against the
weather case with those loads; and two spans with different ice (local,
or the load case's own) or an added weight on one against their
catenaries by hand, one of the two pulling up; every break, and the
rigid and the flexible solve, against the same cases one by one.

## Loads without a line

For a structure that stands in no line yet the forces at an attachment
point are worked out from the numbers a line would give
([Loads without a line](../user-guide/structure-loads.md#loads-without-a-line)),
by equilibrium of the wire at the point:

- **down**: w · L_g + G — the weight per metre w times the weight span L_g,
  and the string's weight G;
- **across**: p · (d · L_w + A) + n · H · sin(θ/2) — the pressure p on the
  wire's width d over the wind span L_w and on the string's area A; H the
  horizontal tension, θ the line's angle, n the sides that pull (2, or 1
  for a dead end or a broken wire);
- **along**: ± H · cos(θ/2) with one side pulling; 0 with both sides alike.

Every force is multiplied by the factor typed and rounded up to the next
newton. On the safe side: the wind blows square on both spans whatever the
angle, and the wind span is not made smaller when one side is gone.
Points that hold one wire together (a V string) each get the whole force
when both are named.
**What the numbers do not know**: the tension is the one you type, for the
temperature, wind and ice of the case; nothing is solved. Different
tensions back and ahead are two rows at one point, *back only* and *ahead
only*; the string's swing does not change the force at its top. With the
structure in a line these values come solved, wire by wire.

## Weather and the wires' condition

The case names a **weather case** (temperature, wind, ice on the wires)
and the **condition** of the wires: as strung, after creep, after the
heaviest load, or the one that sags more ([Sag-tension: creep and
the final states](sagtension.md#non-linear-stress-strain-and-creep)).
As strung, the wires are shortest and their tensions highest: the
largest longitudinal and angle loads in that weather. A weather case's
wind and ice act on every span unless a rule of section 4 says
otherwise.

## The wind's direction

The wires take the wind **from a side** (the weather case's, or the
case's *from the left* / *from the right*) or **from a direction**
(the case's `wind_direction`, or a set `wind_directions`, each a case of
its own): each span its part normal to itself ([Wind on the
line](wind.md#where-the-wind-comes-from)). EN 50341-1 4.2.10.2 a) asks
for the wind normal to the line **and at every other critical angle**;
a case is one direction, so the angles are given as cases (or a set of
directions). **NOT ON THE SAFE SIDE** where only the normal wind is
given: *left out* — the other directions; *why it can be unsafe* — at a
line angle or with an unsymmetrical head a wind at 45° or along the line
can load a member more; *what makes it safe* — cases (or a set) at the
critical angles, e.g. 0°, 45°, 90° and their mirrors, as the default
cases' wind ahead and back do for the longitudinal direction.

## Broken and removed wires

- **Broken** (`[case.broken]`): the section solved with the wire of one
  span gone, its strings swinging to the spans left — the **residual
  static load** of EN 50341-1 4.2.7 a), computed rather than given
  ([A broken wire](wirefe.md#a-broken-wire), [some subconductors of a
  bundle](wirefe.md#some-subconductors-of-a-bundle-broken)). **Every span
  broken, one at a time**: each break a case of its own, the worst kept.
  **Conservative:** a bundle broken as a whole phase unless the case
  says how many subconductors break.
- **Removed** (`[case.removed]`): every span of the section left out —
  a construction state, or circuits not yet strung (EN 50341-1
  4.2.10.1: "partially installed … shall be considered"). The wire puts no
  load anywhere; its strings and counterweights stay on the structures
  ([above](#strings-and-counterweights-without-a-wire)), which keep the
  other sections' pulls: a strain structure takes them unbalanced.

The case's weather applies; EN 50341-1 4.2.7 takes the security loads at
the normal ambient reference temperature without wind or ice: a case
for them names such a weather case.

## Ice and wind on single spans

The case's rules (`[[case.spans]]`) give the spans behind, ahead or on
both sides of **each structure** (all, or the \\( n \\) next to it; every
wire, the phases or the earth wires; either side, or left or right of
the centre) their own share of the weather case's ice and wind, and an
added weight; each structure is solved with the rules about itself
([A load case's own weather on single
spans](wirefe.md#a-load-cases-own-weather-on-single-spans)). They are
EN 50341-1's unbalanced cases:

| EN 50341-1, Table 4.2.7 | Rule(s) |
|---|---|
| 2b, ice \( a \) on the cross-arms of one side | `wire_side = "left"`, `ice = a` (`side` both, the default); the others keep the full ice |
| 2c, ice \( a_1 \) one way, \( a_2 \) the other | `side = "back"`, `ice = a1`; `side = "ahead"`, `ice = a2` |
| 2d, ice \( a_3 \) on one side one way, \( a_4 \) elsewhere | `side = "back"`, `wire_side = "left"`, `ice = a3`; then a rule `ice = a4` (every other span: the first rule taking a span gives it) |
| 4.2.7 b), the self-weight as an overload one way | `side = "back"`, `weight = 1` (× a factor if required) |
| 4.2.10.2 a), the wind on all spans one way | `side = "ahead"`, `wind = 0` (the wind behind only) |
| up to 3 consecutive spans | `spans = 3` |

**Both ways** (`mirror`, on by default) solves the case also with
behind and ahead, left and right swapped and keeps the worst: the rule
need not guess which side governs. The marks (jumpers, bodies) are on the
theory of the rules ([A load case's own weather on single
spans](wirefe.md#a-load-cases-own-weather-on-single-spans)).

## Wind on the structures

The wind on the structures' own bodies — wind bands, members with
profiles, poles — with the weather case's pressure, the case's own, or
none, from the case's direction or the wires'
([The wind's direction](structure-wind.md#the-winds-direction), [Member
force](structure-wind.md#member-force)). The wind bands take the area
a wind across the line meets for every direction: **NOT ON THE SAFE
SIDE** for a wind with a part along the line (said on each such load,
with what makes it safe, on that page).

## Ice and snow on the structures

Ice all round each member's outline (or on a pole's shaft) of a
thickness — the case's, the structures' local ice, the wires' — times
the case's factor; snow on each member's plan,
\\( q_k = \mu C_e C_T s_k \\) by SIA 261:2014 ([Ice on the
structure](structure-wind.md#ice-on-the-structure), [Snow on the
structure](structure-wind.md#snow-on-the-structure); the marks there:
members without a profile, wind bands, snow bridging). **Assumption:**
\\( \mu = 0.8 \\) (a roof where the snow cannot slide) for a pylon's
horizontal surfaces, to be confirmed by the engineer.

## Load cases a design code makes for each structure

A design code can ask for cases that depend on the wires at a structure:
one side pulls, one wire, two wires together. A plugin makes them, for one
structure in [OHL-Structure](../user-guide/structure-made-cases.md) or for a
[whole line](../user-guide/line-made-cases.md). For each wire end \\( i \\)
it names a share \\( s_i \\) of its pull and, where the code asks for it, a
direction. The force at a point across and along the structure is

\\[ F = \gamma \left( F_0 + \sum_i \left( s_i R_i H_i - H_i \right) \right) \\]

\\( F_0 \\): the force there in the line's load case, solved with every wire
on (above). \\( H_i \\): the horizontal pull of wire \\( i \\) in it. \\( R_i \\):
the turn into the direction given (none: 1). \\( \gamma \\): the code's
factor. With every \\( s_i = 1 \\) it is the line's load case.

- **A share is the code's assumption, not a state of balance.** The line is
  not solved again with the wire gone: strings do not swing after it and the
  other wires keep their pull. The vertical force, the ice and the wind on
  the wires stay as solved with every wire on.
- **What the line did not give is said, not taken as zero**: a wire not
  solved, a wire the structure file has no point for, a pull missing. The
  usage of such a case is not a plain pass.
- A wire fixed to the structure itself, without a string, needs a point and
  a string in the structure file when the body is to be checked. Else the
  case has no result, which counts as failed.
- **The kind of a structure decides which cases there are.** The plugin
  proposes it from the wires, the user confirms it. A wrong one can leave
  cases out, which no result shows.

Tested: shares and directions by hand; the sum over all wires one at a time
gives the line's load case; a wire that is not there is said.

## Load factors

The case's `vertical`, `transverse` and `longitudinal` factors multiply
the **components** V, T and L of each load (the sections are solved
with the unfactored weather); `strength` φ multiplies the capacities of
the checks (allowable loads, members, poles — not the allowable spans).
EN 50341-1 4.2.11 factors **actions** instead: the wind by
\\( \gamma_W \\), the ice by \\( \gamma_I \\), the self-weight by
\\( \gamma_G = 1.0 \\), the wires solved under the factored actions
([Load factors: on components, not on
actions](structures-fe.md#load-factors-on-components-not-on-actions)).

A component factor equals a factor on **every action in that component**:
the transverse factor acts on the wind **and** on the wires' pull across
at a line angle, the vertical on the ice **and** the self-weight. Where
the code's factor on each action in the component is at most the case's,
the component factoring is at least the code's: on the safe side (the
example on the linked page: 18.79 kN against 15.66 kN). But the wires'
tension under factored ice or wind grows in a way the factor on the
component does not follow exactly. **NOT ON THE SAFE SIDE** in general:
*left out* — the wires solved under the factored actions; *why it can be
unsafe* — where a code factors the tension (or an action driving it)
more than the case's component factor, or the unbalance of two spans
under factored ice grows faster than the ice, a component can be larger
than shown; *what makes it safe* — component factors at least the
largest of the code's factors acting in that component, or the factored
actions put into the **weather case itself** (its ice and wind times the
code's factors, as a design-code plugin's generated cases can) with the
component factors at 1.

## Local conditions

A case taking the local conditions (its `use_local`, or the check's
switch) gives each span its local wind and ice for strength (the worst
or the mean of its two structures', [Calculation
options](../user-guide/calculation-options.md#local-conditions-on-the-spans)),
each structure's wind factor on its body **once**, and its local ice
([Local conditions: the wind taken
once](structure-wind.md#local-conditions-the-wind-taken-once)).

## Which structures take a case

A structure takes the cases of **every group it is in** — the union —
plus those its cases' own lists pick, minus those they exclude; a
structure in no group takes every case ([Load cases per
group](../user-guide/load-cases-per-group.md#what-a-structure-takes)). A
rule of a group is read from the line as it is (the line angle, the
station, a dead end, the ground elevation). **Conservative:** a
structure whose ground elevation is not known matches an elevation rule
(its group's cases added). A structure taking no case is listed as not
checked, never as passing.
