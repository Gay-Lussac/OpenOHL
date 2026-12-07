# String checks

*Built, in active development (not approved yet).* The string check:
Checks › String checks… in OHL-Design and `ohl strings`
(`crates/ohl-clearance`: `strings`). How to use it:
[String checks](../user-guide/string-checks.md) (the window, every
setting and column), the limits:
[String limits](../user-guide/structure-library.md#string-limits), the
rule file: [String rules](../user-guide/terrain.md#string-rules-string_rule).

## What is checked

Each rule names its weather cases, its strings and the voltages of their
sections, and which checks it makes. In each of its cases the line is
solved (the wires and every string together, as for the sags and
tensions: [Sag-tension](sagtension.md)), and every string at every point
of the sections it takes gives a row per limit: the value, the limit,
the usage (value / limit) and pass or fail. No limit is built in: they
are the strings' own (the string's, else its insulator assembly's) and
the rules'.

![Three strings: one swung across the line by the wind, its axial force along it; one swung along the line; a suspension string pulled upwards by its wires, slack](../images/analyses/string-checks.svg)

## Which strings

A rule takes **every string**, the **suspension strings** or the **strain
strings (dead ends)**. A dead end is what the solve treats as one: a
string flagged strain, or the string holding the clamp at a section's
end. A jumper's helping strings are not checked yet.

## Load

The string's **axial force** \\( N \\) as solved — the tension along it
in the solve — against its **maximum
load** \\( N_{max} \\) (`max_load`; a string of two legs: each leg's):

\\[ \text{usage} = \frac{N}{N_{max}}, \qquad \text{pass: } N \le N_{max} \\]

A string without a maximum load is not checked for its load (the notes
count them).

**NOT ON THE SAFE SIDE — no strength factor.** \\( N \\) is the weather
case's load as solved: unfactored unless the weather case itself carries
the code's load factors. \\( N_{max} \\) is compared as given. EN
50341-1:2001, 10.7 (*Mechanical requirements*, p. 132) applies a partial
factor for the material \\( \gamma_M \\) of at least 2.0 to the
insulator's specified mechanical failing load (empirical approach). What
is left out: that factor. Why it can be unsafe: given the specified
mechanical load as `max_load`, a string loaded to 100 % passes at half
the margin the code asks for. What makes it safe: give `max_load` as the
failing load divided by the factor your code asks for (for EN 50341-1,
the specified mechanical load / 2.0), or use a design-code plugin whose
weather cases carry the factors on the loads. The same holds for the
post insulators' ratings
([Post insulators › Its ratings checked](post-insulators.md#its-ratings-checked)).

**Post insulators** (with *load*): a fixed post's cantilever load (the
bending moment at its base over its height), its compression and its
tension, each against its rating where given; a hinged post's
compression and tension as solved — see
[Post insulators](post-insulators.md#its-ratings-checked).

## Swing

The string's direction from its top to its wire point
\\( \mathbf v = (v_x, v_y, v_z) \\), in its structure's axes (x to the
right of the line, y ahead, z up):

- **from vertical**: the angle between \\( \mathbf v \\) and straight
  down, any direction (0° plumb, 90° level);
- **across the line**: \\( \operatorname{atan2}(v_x, -v_z) \\), the
  angle from straight down of its projection on the structure's x–z
  plane, either side;
- **along the line**: \\( \operatorname{atan2}(v_y, -v_z) \\), on the
  y–z plane, either way.

Each limit given is checked, a row each: the string's own (`max_swing`,
`max_swing_across`, `max_swing_along`; with **own swing**) and the
rule's (`max_swing_deg`, `max_swing_across_deg`, `max_swing_along_deg`),
the latter for every string of the rule. The swing is that of the
solved string — its weight, its wind and the wires' pull at its wire
point in equilibrium — not of a separate swing-angle formula.

**At calculation level 3** the swing is measured from the moved top in
the structure's axes as drawn: the structure's tilt at the point is left
out. Under wind the structure leans with the string, so the swing from
the vertical is the larger; under other loads either way. Said in the
notes of every such run. Every case is solved rigid and at level 3, and
each row keeps the larger usage ([Structures in the wire
solve](structure-flexibility.md)).

## Uplift

A **suspension string** (not a dead end) fails when it **goes slack** —
the solve finds it pushed while it takes tension only — or, a string
that may push (a `compression` limit given), when it is pushed beyond
that limit. Not the geometry: some strings hang upside down by design.
The row shows its axial force (negative: pushed) and *hangs*, *slack* or
*pushed*; it has no usage.

## Local conditions

With **Use local conditions** (the footer) each structure's local **wind
static** and **wire ice** factors are applied to the spans next to it in
the solve (a span between two structures by the line's rule for local
spans)
([Local conditions](../user-guide/weather.md#local-conditions)); the
check's purpose is the strings' loads against their resistance.

## Validation

Unit tests in `crates/ohl-clearance` (`strings`): load, swing and
uplift on an example line, the voltages taken by each section, string
rules read from a rule file, a post checked against its ratings; the
window's tests in `crates/ohl-app` (`string_checks`).
