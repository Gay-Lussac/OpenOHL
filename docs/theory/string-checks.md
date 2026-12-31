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

**A string on routes of different parameters** is checked under each set its
section's routes give, and each limit keeps the worst, its set named (since
2026-12-31): [Parameters per route](route-parameters.md).

## Which strings

A rule takes **every string**, the **suspension strings** or the **strain
strings (dead ends)**. A dead end is what the solve treats as one: a
string flagged strain, or the string holding the clamp at a section's
end. A jumper's helping strings are not checked yet; a fixed post holding a
jumper is ([its ratings](post-insulators.md#its-ratings-checked)).

## Load

The string's **axial force** \\( N \\) as solved — the tension along it
in the solve — against its **maximum
load** \\( N_{max} \\) (`max_load`; a string of two legs: each leg's)
divided by the rule's **strength factor** \\( \gamma_M \\)
(`strength_factor`; none: 1):

\\[ N_{lim} = \frac{N_{max}}{\gamma_M}, \qquad \text{usage} = \frac{N}{N_{lim}} = \frac{\gamma_M N}{N_{max}}, \qquad \text{pass: } N \le N_{lim} \\]

The **Limit** shown is \\( N_{lim} \\); *From* says *string / 2* for
\\( \gamma_M = 2 \\).

**What the ratings are** (**Decision (2026-12-08):** the ratings say
what they are, a clear description where a failing load meets no
factor). A string's or post's ratings are either the **failing load**
(the specified mechanical failing load of the data sheet, EN 60383-1 or
IEC 61109) — divided by \\( \gamma_M \\) as above — or a **design
value** \\( N_{Rd} \\), already divided by the material factor, compared
as given: \\( N_{lim} = N_{Rd} \\) (*From*: *string (design value)*).
Stated in the insulator library, on a structure type's string, in the
structure editor (*ratings are*) or in OHL-Design's Strings table (*ratings*); not stated: read as a failing load,
said once in the notes. A string taking ratings from both its own entry
and its library entry is a design value only where every rating taken
says so; one failing load among them makes all failing loads — the
smaller limit, on the safe side. The same factor divides every force rating the rule
checks: a post's cantilever, compression and tension ratings, and the
compression a suspension string may take before it fails for uplift
(**Decision (2026-12-06):** "Unless it's very critical go ahead
with recommendations"; optional data, a design-code
plugin's preset may set it; at least 1). A string without a maximum
load is not checked for its load (the notes count them).

**NOT ON THE SAFE SIDE — failing loads without a strength factor.** \\( N \\) is
the weather case's load as solved: unfactored unless the weather case
itself carries the code's load factors. Without a strength factor a
failing load \\( N_{max} \\) is compared as given. EN 50341-1:2001, 10.7 (*Mechanical
requirements*, p. 132) applies a partial factor for the material
\\( \gamma_M \\) of at least 2.0 to the insulator's specified mechanical
(or electro-mechanical) failing load (empirical approach; a higher
value may be specified in the project specification; with the general
approach the national annexes may give other values, lower ones too).
*What is left out:* that factor. *Why it can be unsafe:* given the
specified mechanical failing load as `max_load`, a string loaded to
100 % passes with no margin against its failing load, where the code
asks for twice that load before it fails. Every result says so above
the table as a description (*Failing loads compared without a strength
factor — …*: the rules and the rows, what is compared, what the code
asks, what to do; `ohl strings` prints it as a warning). *What makes it safe:* give
the rule its strength factor (for EN 50341-1, 2.0 or the project's), or
state the ratings as design values (already divided by it), or use a design-code plugin whose
preset sets the factor or whose weather cases carry the factors on the
loads. The same holds for the post insulators' ratings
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
that limit, or when the **wire lifts it** (since 2026-12-17): what hangs on
its lower end pulls up, and the string slants or stands up, still in
tension ([A suspension string the wire
lifts](sagtension.md#a-suspension-string-the-wire-lifts)). Not the
geometry alone: a braced string may be turned up by design. The row shows
its axial force (negative: pushed; lifted: the pull up, negative) and
*hangs*, *slack*, *pushed* or *lifted*; it has no usage.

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
rules read from a rule file, a post checked against its ratings, the
strength factor dividing every rating (`the_strength_factor_divides_every_rating`:
a string rated 1.5 times its load passes without a factor and fails
with 2.0, the post's cantilever likewise, the swing rows unchanged, the
warning only without a factor); the window's tests in `crates/ohl-app`
(`string_checks`, and `string_checks_say_when_no_strength_factor_is_applied`:
the warning above the results, gone with a factor of 2, the limits
halved; ratings stated as design values: the limits as given, *string
(design value)*, no warning). The ratings' kind read and written: the
`.ohli` (`insulators` tests, version 7), the structure type (`ratings =
"design_value"` read, an unknown word refused), the line file (version
27 only with one, read back), the Strings table's edit
(`ohl_structure_edit`, version 37, the key removed with none).
