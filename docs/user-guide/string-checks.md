# String checks

*Built, in active development (not approved yet).* **Checks › String
checks…** in OHL-Design: every insulator string as solved in the weather
cases of its rules — its load against its maximum load, its swing against
its swing limits, a suspension string's uplift, and a post insulator's
ratings. This page explains the window setting by setting; its **String
checks: user guide ↗** opens it. How each value is found:
[theory › String checks](../theory/string-checks.md).

## What it answers

**Does every string stay within its limits in every weather case of the
rules?** Run solves the line in each weather case the rules name and takes
every string as solved, at every point of the sections of each rule's
kind and voltages. No limit is built in: they are the strings' own (the
string's, else its library entry's — [String limits](structure-library.md#string-limits))
and the rules' swing limits.

![Three strings: one swung across the line by the wind, its axial force along it; one swung along the line; a suspension string pulled upwards by its wires, slack](../images/analyses/string-checks.svg)

*What is checked: the axial force against the maximum load, the swing
across and along the line against the limits, and a suspension string
going slack (uplift).*

![The String checks window, Setup tab: 1 What it checks, 2 Scope with the circuits, routes and sections, 3 Rules with the default rule "the strings' own limits" and its fields, the Run footer with Use local conditions](../images/analyses/string-checks-setup.png)

*The window as it opens (Setup tab), on the synthetic example line.*

**What it needs:** the strings' limits (Strings table: max load, max
swing, max across, max along; or the insulator assemblies'), the weather
cases the rules name. A string without a maximum load is not checked for
its load, one without swing limits not for its own swing — the notes
count them.

## The window, setting by setting

### 1 What it checks

The question in short, the longer text in its **(?)**, and **How it is
computed** with the drawing. **String checks: user guide ↗** opens this
page.

### 2 Scope

**Circuits**, **Routes** and **Sections** (the shared picker:
[The scope of a check](desktop-app.md#the-scope-of-a-check)): which
sections' strings are checked. Each rule narrows it further by its own
strings, voltages and weather cases (*3 Rules*).

With routes ticked in Versions › Working on…, a scope left untouched covers
the strings those routes' wires hang on, with every wire they carry, of
whatever route; **Whole line** covers every route
([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)).

### 3 Rules

The shared rule table ([The rule table](desktop-app.md#the-rule-table)):
one row per rule with its **Checks** and **Strings** in the last columns,
**Add rule**, **Duplicate**, **Remove**, **Move up**, **Move down**, **Preset** (the design-code plugins'
presets holding string rules, then the project's) with **Merge** or
**Replace**, **Import…** and **Export…** of a rule file. The window starts
with one rule, **the strings' own limits**: every case, every string,
every voltage, load, own swing and uplift ticked, no swing limit of its
own. Every change is kept at once in the project as
`<model>.string-rules.ohlr`. The selected rule's fields:

| Field | Unit | Default | Range | What it does — what changes in the result | Theory |
|---|---|---|---|---|---|
| **Weather cases** | — | every case (none ticked) | a tick menu of the line's cases and case groups | the cases solved and checked: a row per string, check and case. More cases: more rows, the worst first | [Weather cases](../theory/sagtension.md#weather-cases-in-the-calculations) |
| **Calculation** | — | each section's own | the calculation menu (initial, creep, load, …) | which state of the wires the strings are taken in: after creep the sags are larger, the strings' loads slightly smaller | [Weather cases](../theory/sagtension.md#weather-cases-in-the-calculations) |
| **Strings** | — | every string | every string; suspension strings; strain strings (dead ends) | which strings the rule checks: a dead end is a string flagged strain, or the one holding the clamp at a section's end | [Kinds](../theory/string-checks.md#which-strings) |
| **Voltages** | kV | every voltage (none ticked) | the line's voltages; 0 kV: the earth wires | only the strings of sections of these voltages | — |
| **Checks** — **load** | — | on | on / off | each string's axial force against its maximum load; with it, each post insulator's ratings | [Load](../theory/string-checks.md#load) |
| **Checks** — **own swing** | — | on | on / off | each string's swing against its own swing limits (from vertical, across, along — those given) | [Swing](../theory/string-checks.md#swing) |
| **Checks** — **uplift** | — | on | on / off | a suspension string going slack, pushed beyond the compression it may take, or lifted by the wire | [Uplift](../theory/string-checks.md#uplift) |
| **Rule's swing limits** — **vertical**, **across**, **along** | ° | off; ticked: 45° | above 0 to 180 | a limit of the rule's own, checked for every string of the rule besides its own limits (a row each, *From* = rule). A smaller limit: more failures | [Swing](../theory/string-checks.md#swing) |
| **Strength factor** — **ratings divided by** | — | off (none: 1, the ratings as given — the window says *none (1): NOT ON THE SAFE SIDE*); ticked: 2 | 1 to 10 | the partial factor γM on the strings' and posts' mechanical ratings: every load limit (maximum load, a post's cantilever, compression and tension ratings, the compression a string may take before it fails for uplift) is the rating divided by it. 2: every load limit halves, a usage doubles — more failures; the swing rows do not change. EN 50341-1:2001, 10.7 asks at least 2.0 on the failing load. Written in the rule file as `strength_factor` | [Load](../theory/string-checks.md#load) |

A rule that checks nothing, or a swing limit outside its range, stops the
run (said in the footer).

### The footer

The line saying what a run will do (the cases, the strings), **Use local
conditions** ([Local conditions](weather.md#local-conditions): the
structures' **wind static** and **wire ice** factors on the spans next
to them), **Run** and
**Stop** ([The Run footer](desktop-app.md#check-windows-the-run-footer)).

## The results

![The String checks window, Results tab after a run: the red verdict "NOT ALL CHECKED: see the note. Of what was checked: Every string within its limits", under it the red headings of its notes with their numbers, the other notes folded, Only violations unticked, the table of strings with kind, rule, case, check, value, limit, from, usage and verdict](../images/analyses/string-checks-results.png)

*The Results tab after a run on the synthetic example line: its strings
give no maximum load, so the rule's load check could not judge them; the
35 limits checked are the uplift's.*

The **verdict** first: every string within its limits, or the number of
limits exceeded and the worst (clicked, it selects the structure). Red
too, with **NOT ALL CHECKED**, while the rule asks for something that could
not be judged (since 2026-12-24): a string or post without the rating its
**load** check needs, a rule none of whose cases is solved. Give the
rating, or untick the rule's load check. While
a rule checks a load against a **failing load** with **no strength
factor**, the line under it says so, not folded, as a description:
*Failing loads compared without a strength factor — rule(s) "rule": N
row(s) compare the load with a string's or post's failing load as given
…* — what is compared, what EN 50341-1:2001, 10.7 (p. 132) asks (a
partial factor γM of at least 2.0 on the failing load) and what to do:
state the ratings as design values, or give the rule its strength
factor ([theory › Load](../theory/string-checks.md#load)). Ratings
stated as **design values** are compared as given and raise no such
line.
What is **NOT CHECKED** or not on the safe side, in red
([always in sight](desktop-app.md#red-notes-are-always-in-sight)): a section not solved in a
case, for one, also where it is [too slack for its suspension clamps](terrain.md#a-section-too-slack-for-its-suspension-clamps);
its strings have no row, and the result is not green. The other
**notes**, folded: a rule's strength factor where it gives one, the strings without a maximum load or swing limits,
the posts without ratings, a rule none of whose cases is solved, and at
calculation level 3 the level, the structures taken rigid and the largest
change against rigid
([Structures in the wire solve](calculation-level.md)). Then the table
(the shared one: [The results table everywhere](desktop-app.md#the-results-table-everywhere)),
failures first, then the largest usage; grouped by rule, case, string or
check at will; a row clicked selects its structure. The strings beyond a
limit (none: the worst) are marked at their wire points in the 3D view,
the plan and the profile while the window is open.

| Column | Unit | What it is |
|---|---|---|
| **String** | — | the structure and the string (`T3 L1`) |
| **Kind** | — | *suspension* or *strain* |
| **Rule** | — | the rule's name |
| **Case** | — | the weather case (with its calculation where not the sections') |
| **Check** | — | *load*, *swing from vertical*, *swing across the line*, *swing along the line*, *uplift*, *post cantilever load*, *post compression* |
| **Value** | kN or ° | the axial force, the swing, or for uplift the axial force (negative: pushed; of a string the wire lifts, the pull up) |
| **Limit** | kN or ° | the limit — a load limit is the rating divided by the rule's strength factor; for uplift *hangs*, *slack*, *pushed* or *lifted* |
| **From** | — | where the limit comes from: *string* (its own or its library entry's), *string / 2* (its rating divided by the rule's strength factor 2), *string (design value)* (a rating stated as a design value: compared as given) or *rule* |
| **Usage [%]** | % | value / limit (none for uplift) |
| **Verdict** | — | *pass* or *fail* |
| **Parameters** | — | only on a line with sections on routes of different [parameters](route-parameters.md): under which ones the row was found, the worst of those its routes give (since 2026-12-31). The views draw such a section under its first route's |

**Export CSV…** writes the rows shown (`string-checks-table.csv`);
**Full report (CSV)…** (`string-checks.csv`) every row with every field —
section, point, the strength factor of a load row (`strength_factor`,
1.0 without one; 1.0 for a design value), forces in N, the point,
`rating` (*failing_load*, *design_value*, *failing_load_not_stated*) and
last `parameters` — as `ohl strings` writes it. The
results are marked *out of date* when the line changes
([Results out of date](desktop-app.md#results-out-of-date)).

## What is assumed

- **What the ratings are.** Each string's and post's ratings are either
  **failing loads** (the specified mechanical failing load of the data
  sheet: divided by the rule's strength factor) or **design values**
  (already divided by γM: compared as given). Say which with **ratings
  are** — in the insulator library (the Insulator assemblies table's
  *ratings* column), on a line's string (OHL-Design's [Strings
  table](tables.md#the-strings-table), *ratings*, 2026-12-09), on a
  structure type's string (OHL-Structure's Strings table) or in
  OHL-Design's structure editor. Ratings stated as neither are read as
  failing loads, said once in the notes. A string combining ratings of
  both kinds (its own and its library entry's) counts as failing loads.
- **NOT ON THE SAFE SIDE — failing loads without a strength factor.** The
  loads are the weather case's as solved; without a strength factor
  failing loads are compared as given, so a load up to the failing load
  passes with no margin. A design code asks for a
  partial factor on the insulator's failing load (EN 50341-1:2001,
  10.7: at least 2.0 on the specified mechanical failing load). Give the
  rule its **Strength factor**, or state the ratings as design values
  (already divided by it), or use a
  design-code plugin's preset that sets it; until then every result
  says so above the table, as a description — see
  [theory › Load](../theory/string-checks.md#load).
- **NOT ON THE SAFE SIDE — wires past their knee point** (said since
  2026-12-25). In a hot case the default bimetallic model gives the largest sag
  but the lowest tension: the wires can pull the strings and the structures
  harder than shown. Check once more with the model *Bird cage* (Criteria ›
  Bimetallic conductor model) and keep the worse of the two.
- **NOT ON THE SAFE SIDE — jumpers whose loads are estimated** (said since
  2026-12-28). With the estimate, the default, a clamp hanging on strings with
  a jumper on it can swing further, and its strings carry more, than shown: by
  about 3 % at most in a trial with tight spans, by 28 % on a slack span of 1 kN.
  The note names the clamps and the jumpers. Choose *The jumper's own
  pull* ([Calculation options](calculation-options.md#jumpers-on-the-clamps))
  to be on the safe side; see
  [theory › Jumpers](../theory/jumpers.md).
- **NOT ON THE SAFE SIDE — jumpers whose own pull is missing** (said since
  2026-12-29): with the estimate, the strings of a section's clamp carry the
  jumper's share of weight, ice and wind only, not the pull of the wire between
  its ends. For a jumper hardly longer than its ends are apart that is
  kilonewtons, given in the note. A post, and a string that holds a jumper alone,
  have that pull always. Choose *The jumper's own pull*; see
  [theory › Jumpers](../theory/jumpers.md#where-the-own-pull-is-missing).
- The swing at calculation level 3 is measured from the moved top in the
  structure's axes as drawn, the structure's tilt left out (said in the
  notes).

## Without the window

```text
ohl strings LINE.ohl.json|PROJECT.ohl --rules RULES.ohlr
    --weather CASES.ohlwc [--case NAME]… [--tag TAG]…
    [--csv OUT.csv] [--structures-as rigid|linear|full] [--local]
    [--library WIRES.ohlw] [--structures DIR] [--insulators DIR]
```

Exit status 0: every string within its limits; 1: some beyond; 2: an
error; 3: none beyond, but not everything checked ([exit
status](getting-started.md#what-a-checks-exit-status-says)). `--local`, or `local = true` under `[check]` in the rule file: the
structures' [local conditions](weather.md#local-conditions) taken, as **Use
local conditions** does. The rule file's `[[string_rule]]` tables:
[String rules](terrain.md#string-rules-string_rule). What else its `[check]`
asks is not taken, and said ([Who takes what of
`[check]`](terrain.md#who-takes-what-of-check)).
