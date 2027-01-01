# Internal clearances

*Built, in active development (not approved yet).* **Checks ›
Internal clearances…** in OHL-Design. This page
explains the window for a line designer: what it answers, how it works,
every setting and every field of a rule. The calculation in detail, with
its sources: [theory › Internal clearances](../theory/internal-clearances.md).
The clearances to the ground and to what stands near the line are in
[Vertical clearances](vertical-clearances.md) and [Radial
clearances](radial-clearances.md).

## What it answers

**At each structure, do the live parts keep their distance from the
structure itself — in every weather case your rules name — and is that
enough for your rules?** The live parts are the conductors near the
structure, its jumpers, the live ends of its strings and the live
fittings on them (grading rings, clamps, horns given as shapes). The
structure is every member of its body and the grounded fittings on its
strings (top fittings, a tower-side horn). A part nearer than a rule
allows is listed and marked in the views.

![A structure seen along the line: a suspension string swung by the wind towards the body, the conductor at its clamp with an electrified grading ring, grounded fittings at the string's top, and the smallest distance from the electrified parts to the nearest member against the required distance](../images/theory/internal-clearance.svg)

*The internal clearance: a string swung by the wind towards the body; the
smallest distance from the live parts to the nearest member or grounded
fitting, against the rule's distance.*

Only structures **with a body** are checked: detail level 2 or 3 (members,
or a pole). A structure at detail level 1 is a point with its attachments:
there is nothing to measure against, and it is listed as *not checked*
([below](#a-structure-below-detail-2)).

![The Internal clearances window, Setup tab, on the example line with structure types: 1 What it checks with the warning that 3 of 7 structures have a body, 2 Rules with one rule at an invented 3 m and its fields below (insulation, parts, reach 20 m, distance, with wind), 3 Scope, and the footer with Run and Use local conditions](../images/clearances/internal-clearances-setup.png)

*The window (Setup tab) with one rule at an invented 3 m.*

## How it works, step by step

![The check in six steps: the weather cases solved, the structures with a body, the live parts, measured to the members' surface and the grounded fittings, the rule's distance compared with the distance found, the results and the marks](../images/check-windows/9-internal-check-step-by-step.svg)

### 1. The weather cases and the solve

Run solves the line in **each weather case a rule names** (a rule that
names none: every weather case of the project), with its jumpers, each
section as it is solved in the line (its own calculation). The strings
swing as the solve gives them: a suspension string blown towards the
body brings its conductor nearer. A case that cannot be solved is named
in the notes. With **Use local conditions** ticked (in the footer), the
cases are solved on the line with the structures' local wind for
clearances and wire ice on their spans, and a structure's own **wind
study** is taken there (see [4 Model](#4-model-more-options-folded)).
Theory: [Rules](../theory/internal-clearances.md#rules).

### 2. The structures with a body

Each structure at detail level 2 or 3 of the scope is checked. Before Run,
*1 What it checks* says how many have a body when some have none ("2 of
7 structures have a body …"). The others are listed in the results under
**Not checked**, in red, each with the reason. A structure whose legs
are chosen one by one ([a leg extension per leg](structure-library.md#a-leg-extension-per-leg))
is measured against its body with those legs, as the 3D view draws it.

### 3. The live parts

What a rule takes, ticked in the rule:

- **conductors**: each span's conductor from its clamp at the structure
  out to the rule's **reach** (default 20 m, in plan along the solved
  wire), a bundle subconductor by subconductor;
- **jumpers**: each jumper with an end at the structure; without wind,
  one that can rest in two shapes is measured in both and the smaller
  distance given ([theory](../theory/internal-clearances.md#a-jumper-that-can-rest-in-two-shapes));
- **string ends**: each string's live end (its wire point, as solved) —
  only on a string with live shapes: without them the wire point is the
  conductor's clamp, already measured with the conductor;
- **shapes**: the live fittings on the strings (Project › Structures ›
  **String shapes**, or the **String builder**: [Volumes on the
  strings](structure-library.md#volumes-on-the-strings)), placed on the
  solved string.

Earth wires have no voltage: they are never checked.

![Seen from above: a structure, a suspension string's clamp and the conductor leaving into the span; the conductor is measured to the structure's members only within the rule's reach, a horizontal distance along the span from the clamp](../images/clearances/internal-reach.svg)

*The rule's reach: the conductor is measured only this far from its clamp,
in plan along the wire. Keep it at least as long as the body reaches from
any clamp in plan, plus the required distance; shorter, the results say
so per structure ([theory › The reach along a span](../theory/internal-clearances.md#the-reach-along-a-span)).*

### 4. Measured to the members and the grounded fittings

Every part is measured against **every member** of the body: to the
member's **surface** where its section's profile is known (the member as
drawn, a pole's outline), else to its **centre line** — then the
member's size is left out, which is **not on the safe side** (the real
distance to its surface is smaller; give its section a profile): the
results say so per structure and on every row (*To: centre line*). Every
part is also measured against the **grounded** shapes of every string at
the structure. The insulator itself is never a target: its length is
insulation, not a clearance. Every distance is to the wire's surface
(its radius in the case, iced with ice, taken off). Theory:
[Distances](../theory/internal-clearances.md#distances).

### 5. The rule's distance

Each part is compared with the distance of **every rule that takes it**:
its weather case, its voltage and — when the rule says so — the
**insulation level** of its system (since 2026-11-11: a code's table with
a low and a high row per voltage is two rules, one for each level). In a
weather case **with wind** (a wind pressure above 0) a rule's own
*with wind* distance is used, if it gives one. A distance given by
voltage is read at the part's nominal voltage, and grows with the
altitude when the rule says so. There is no precedence among rules:
each rule that takes a part gives its own row. Theory and sources:
[Rules](../theory/internal-clearances.md#rules).

![How a rule is set and read: a rule table, the three forms of a distance evaluated at the line's voltages](../images/check-windows/6-how-a-rule-is-set.svg)

### 6. The results and the marks

The **Results** tab shows the verdict first — red with the worst part
("✖ 3 parts × case too near — worst T3 jumper …: 1.29 m of 1.50 m"),
green with the smallest margin when every part keeps its distance, red
too when nothing was checked — then the notes, the structures not
checked, and the table: one row per part, rule and case, the nearest
first. A row clicked (or the verdict) goes to its structure. The parts
too near (else the nearest) are marked in the views while the window is
open. The columns: [The results](#the-results).

## The window, setting by setting

The Setup tab, top to bottom. Every setting is kept in the project's
rule file of the window (`<model>.internal-rules.ohlr`, in the project's
rules folder) as soon as it is changed, and a change of the line marks
the results *out of date*. Each section and field explains itself in its
**(?)** or on hover; only warnings, *NOT ON THE SAFE SIDE* notes, what
blocks **Run** and the time stay written under the fields. Each
section's **user guide ↗** opens its part of this page.

### 1 What it checks

The question in one line, with **How it is computed** folded below it
(the method in a paragraph and the drawing). When some structures have
no body, a warning says how many have one; the others will be listed as
not checked.

### 2 Rules

The rules, one row each, in the shared [rule
table](desktop-app.md#the-rule-table). **Click a rule to edit it
below**: its fields appear under the list. A new window starts with one
rule, *rule 1*, its distance *to set* (0 m): **Run** is greyed, and the
footer says why, until it is set.

- **Preset ▾**: the internal rules of a design-code plugin or of the
  project, **Merge** (by name) or **Replace** ([Presets per
  check](design-codes.md#presets-per-check)).
- **Import…** / **Export…**: rule files (`.ohlr`); an import replaces the
  rules.
- **Add rule**, **Duplicate**, **Remove**, **Move up**, **Move down**.

| Field | Unit | Default | Range | What changes in the result | Time | Theory |
|---|---|---|---|---|---|---|
| **Weather cases** | names | none ticked: every case | the project's cases | the cases this rule checks in; the run solves every case any rule names | one solve of the line per case | [Rules](../theory/internal-clearances.md#rules) |
| **Voltages** | kV | none ticked: every voltage | the line's voltages | only the parts of these nominal voltages | none | [Rules](../theory/internal-clearances.md#rules) |
| **Insulation** | — | any insulation | any, low only, high only | *low* / *high only*: only the parts of systems of that level; a circuit that only rules of the other level take is **NOT CHECKED**, said in the results | none | [Rules](../theory/internal-clearances.md#rules) |
| **Parts** | ticks | all four ticked | conductors, jumpers, string ends, shapes | the parts measured | fewer parts: a little faster | [What is measured](../theory/internal-clearances.md#what-is-measured) |
| **Reach [m]** (with *conductors*) | m | 20 | 1–200 | how far along each span from its clamp, in plan, the conductor is measured; shorter: the conductor farther out is not checked — where a member lies farther from a clamp in plan than the reach less the required distance, **NOT ON THE SAFE SIDE**, said per structure in the results with the reach that covers it | none worth noting | [The reach along a span](../theory/internal-clearances.md#the-reach-along-a-span) |
| **Distance** | m | 0 (to set) | one value, a table by voltage, or a base plus an amount per kV | the distance to keep | none | [Rules](../theory/internal-clearances.md#rules) |
| **With wind** | tick, m | off | as *Distance* | ticked: a distance of its own in the cases with wind (pressure above 0); off: the distance in every case | none | [Rules › With wind](../theory/internal-clearances.md#rules) |

The fields of the rule file are in the [table below](#every-field-of-a-rule).

### 3 Scope

- **Circuits**: those checked (all ticked: every circuit, also those
  added later; none: Run greyed).
- **Routes**, their **alignments** and **sections**: only the sections
  ticked, or with a structure on a route or alignment ticked (none
  ticked: the whole line).

With routes ticked in Versions › Working on…, a scope left untouched covers
the structures of those routes, with every wire and jumper at them, of
whatever route; **Whole line** covers every route
([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)).

Fewer circuits or sections: fewer wires solved, a faster run. The rules
give their own voltages and weather cases besides (*2 Rules*).

### 4 Model: more options (folded)

The **wind study** of a structure: a wind study may give a structure
another wind than the weather case for the conductors' distances to it
(Project › Structures, column *wind study Pa*, or the structure's Local
conditions: [A wind study per
structure](weather.md#a-wind-study-per-structure)). It is taken only
with **Use local conditions** ticked.

| Setting | Unit | Default | Range | What changes in the result | Time | Theory |
|---|---|---|---|---|---|---|
| **Least pressure [Pa]** | Pa | unticked (none); 300 offered when ticked | 1–10 000 | a structure's wind study below it is taken at it (a design code's bound), said in the notes; unticked, a study lower than the case's wind is taken as given (**not on the safe side** unless justified) | none | [Wind study at a structure](../theory/internal-clearances.md#wind-study-at-a-structure) |
| **Cases taking it** | names | empty: every case of the rules with wind | names, `*` `?`, comma separated | the weather cases that take the wind study | one more solve of the line per study pressure and case | [Wind study at a structure](../theory/internal-clearances.md#wind-study-at-a-structure) |

Always visible under the fold, when it applies: how many structures give
a wind study, and that it is **not taken** while Use local conditions is
unticked; the note of a project whose weather case groups still hold the
old wind study columns, with **Copy into the structures (n)** — each
structure's value becomes its local wind study (one change, undone with
Undo).

### The footer

- **Use local conditions**: the line with its structures' local wind for
  clearances and wire ice on their spans; their wind study too.
- Before **Run**, one line says what a run will compute and about how
  long it takes, from the window's last run on this computer; or
  **Before Run: …** with what blocks it (no rule, a distance not set, a
  rule that checks nothing, no circuit in scope).
- **Run** and **Stop**: the check runs in the background; Stop keeps the
  previous results. A run stops after ten minutes at the latest, with
  what it has ([theory › Cost and exit clause](../theory/internal-clearances.md#cost-and-exit-clause)).

### The results

![The Results tab after a run: the red verdict "30 parts × case too near … NOT ALL CHECKED: see the 4 notes", the red headings of its notes with their numbers, first the structures not checked, the other notes folded, Only violations unticked, Search, Group by, Export CSV and Full report, then the table with the columns Structure, Part, Member or shape, Rule, Case, Distance, Required, To and Verdict](../images/clearances/internal-clearances-results.png)

*The Results tab after a run with the invented 3 m rule, Only violations unticked.*

The verdict, the notes ([red headings](desktop-app.md#the-notes-of-a-result)
that open: **Not checked** holds the structures left out, each with its reason;
the other notes folded), then the table, one row per part, rule and case, the nearest
first:

| Column | Unit | What it says | How it is found |
|---|---|---|---|
| **Structure** | — | the structure checked | — |
| **Part** | — | the live part: a span's conductor (subconductor), a jumper (`jumper J1, other shape`: nearer in the shape the views do not draw), a string's live end, a live shape | [What is measured](../theory/internal-clearances.md#what-is-measured) |
| **Member or shape** | — | the member nearest, the grounded shape (`shape string S1 top fitting`), or the piece of [equipment](#the-equipment-on-a-structure) (`equipment Antenna`) | [Distances](../theory/internal-clearances.md#distances) |
| **Rule** | — | the rule, with its insulation condition (`Phase to steel (insulation low)`) | [Rules](../theory/internal-clearances.md#rules) |
| **Case** | — | the weather case (`… (wind study 450 Pa)` for a structure's own wind) | [Wind study at a structure](../theory/internal-clearances.md#wind-study-at-a-structure) |
| **Distance [m]** | m | the smallest distance found, to the wire's surface (less its polyline's bound) | [Distances](../theory/internal-clearances.md#distances) |
| **Required [m]** | m | the rule's distance at the part's voltage (with wind, altitude) | [Rules](../theory/internal-clearances.md#rules) |
| **To** | — | *surface*, or *centre line* where the member's section has no profile, or at the rod or the middle of a piece of equipment (not on the safe side) | [Distances](../theory/internal-clearances.md#distances) |
| **Verdict** | — | met, or too near (red) | — |

**Only violations**, **Search**, **Group by** (structure, rule, case),
**Export CSV…** (the table as shown) and **Full report (CSV)…** (every
field, as `ohl internal` writes it).

## Every field of a rule

The window's rule editor and the rule file
([Internal clearance rules](terrain.md#internal-clearance-rules-internal_rule))
hold the same rule: an `[[internal_rule]]` table.

| In the window | In the rule file | Unit | Default | Meaning |
|---|---|---|---|---|
| Name | `name` | — | "rule n" | the rule's name in the results |
| Weather cases | `cases` | names (`*` `?`) | every case | the cases the rule applies in |
| Voltages | `voltages` | kV | every voltage | only the parts of these nominal voltages (earth wires never) |
| Insulation | `insulation` | `"low"`, `"high"` | any | only the parts of systems of that insulation level (Project › Sections › Electrical systems, column *insulation*; a system that gives none is high) |
| Parts: conductors | `conductors` | — | true | the conductors near the structure, out to the reach |
| Parts: jumpers | `jumpers` | — | true | the jumpers with an end at the structure |
| Parts: string ends | `string_ends` | — | true | the strings' live ends (on strings with live shapes) |
| Parts: shapes | `shapes` | — | true | the live shapes on the strings, and every part against the grounded shapes |
| Reach [m] | `reach` | m | 20 m | how far along each span from its clamp, in plan; above 0 |
| Distance | `distance` | m | none (required; the window's new rule: 0 m, to set) | `"1.5 m"`, `{ by_voltage = [[110, "1.1 m"], …] }` or `{ base = …, per_kv = …, above_kv = … }`; a part whose voltage the table does not reach is not checked, said |
| With wind | `distance_wind` | m | none: `distance` in every case | the distance in the cases with wind, in the forms of `distance` |
| — (kept, shown in the rule's summary) | `altitude = { from, per_1000_m }` | m, share | none | the distances grow by this share per 1000 m above `from`, taken at the structure's or the part's highest point |

Read by the window from the file's `[check]` table:

| Key | Default | Meaning |
|---|---|---|
| `circuits`, `routes`, `alignments`, `sections` | every circuit, the whole line; a circuit, route, alignment or section the line does not have: Run refused, with the names or ids given and the line's (2026-12-15) | **Scope** |
| `local` | false | **Use local conditions** |
| `wind_study_min` | none | **Least pressure** |
| `wind_study_cases` | none: every case of the rules with wind | **Cases taking it** (wind study) |

The `[check]` keys `cases`, `method` and `search_distance`, the
`[[rule]]` tables and the `[wind]` table belong to other check windows;
this window does not use them, and says it for a `cases` or `method`.

## What is conservative and what is not

On the safe side ([theory](../theory/internal-clearances.md#distances)):

- every distance is to the wire's surface, with the bound of how far the
  wire lies off its computed line taken off: never more than the exact
  distance;
- the shapes on the strings are measured exactly as solids (a grading
  ring by chords, at most 0.5 mm less than exact);
- a distance growing with the altitude is taken at the highest point of
  the structure or the part;
- a wind study below the least pressure is raised to it;
- a section on routes of [different
  parameters](route-parameters.md#which-parameters-a-section-takes) is measured
  under each of them, a jumper in every combination of those at its two ends, and
  the worst is kept, named in the column **Case**: "wind, under route B's
  parameters" (since 2027-01-01; in active development, not approved yet;
  [theory](../theory/route-parameters.md#the-internal-clearances-under-every-set)).

Not on the safe side, and said in the results each time it applies:

- **The jumpers' loads estimated** (since 2026-12-28; the default): at a
  clamp hanging on strings with a jumper on it, the wires and the jumper can
  hang elsewhere than computed: in a trial up to 9 cm at suspension strings,
  a few centimetres at tension strings of tight spans, up to 79 cm at those of
  a slack span ([how much](../theory/clearances.md#the-jumpers-loads-estimated)).
  NOT ON THE SAFE SIDE: said in the results, the clamps named. Safe: *The
  jumper's own pull* ([Calculation options](calculation-options.md#jumpers-on-the-clamps)).
- **Several versions of a structure's type**: a structure on routes whose
  library sets hold different versions of its type is measured with the body it is
  drawn with. A member of another version can lie nearer. Give these routes one
  version, or run the check once with each.
- **Sections joined** by an assembly, a spacer or a jumper and on routes of
  different parameters are solved together, both under one set at a time. Each
  under its own, they can hang nearer. Give the routes that meet the same
  parameters.
- **More than 64 combinations** at the ends of jumpers that are solved together:
  64 are taken, and the results say **NOT ALL CHECKED** with the jumpers and their
  number.
- **The structures rigid**: the arms and structures do not give under the
  wires' pull in the solve, whatever calculation level the line asks for; a
  wire, a jumper or a string can come nearer to the body. Said once, with the
  level the line asks for. Keep a margin on the distance.
- **Members without a known section** are measured to their centre
  line: their size is left out (*NOT ON THE SAFE SIDE: T3: 12 of 340
  members measured to their centre lines, their size not counted, so the
  real distances can be smaller; give their sections a profile*, per
  structure; *To: centre line* on the row). Give their sections a profile
  in the section library.
- **Strings without shapes**: their fittings' size (clamps, horns, yokes)
  is not counted, the conductor measured from its clamp (*NOT ON THE
  SAFE SIDE: T3: 4 string(s) without volumes …*). Give their insulator
  assemblies shapes.
- **Strings that lost their type's shapes** (since 2026-12-27): a string
  of a typed structure changed before that date became the structure's own
  without the shapes its structure type gives it. Its horns or rings are
  not measured, so the real distances can be smaller (*NOT ON THE SAFE
  SIDE: T2: 1 string(s) of its own without the shapes structure type
  type-02 gives them: S1 (horn) …*). Give them again with the button
  under the notes of the Results tab, **Take the type's shapes back
  (*n* string(s))**: exactly the strings the notes name get the shapes
  their type gives them, and nothing else of them changes. It is one
  change (one undo), refused like any edit on a route you do not work on;
  then **Run** again. Else **Back to the type's strings** in the
  [string's window](tools-general.md#edit-on-a-string) (the other changes
  of its strings go too), or a library entry with these shapes.

  ![The Results tab with a red note NOT ON THE SAFE SIDE: T2: 1 string(s) of its own without the shapes structure type type-02 gives them: S1 (horn), under the notes the button Take the type's shapes back (1 string(s)), then the table of the parts too near](../images/clearances/internal-clearances-shapes-back.png)

  *The note and its button, on the example line with an invented horn.*

  Not said, since it may be meant: a string with another library
  entry that gives shapes of its own, one with some shapes of its own, and
  one renamed.
- **The equipment fixed to a structure** (since 2026-12-28) is measured to
  ([below](#the-equipment-on-a-structure)); what is not known of it is said
  once, by structure type, with the pieces and the structures (ten of each
  named, the others counted):
  - whether a piece is **live**: each is taken as earthed, as a member. The
    distances of a live piece itself are not looked at: check them by hand;
  - the size of **what holds it**, a thin rod in the check: keep half the
    bracket's width more where a row is to the *centre line* of a piece;
  - a piece **without a size**: measured to its middle and its rod, so its
    surface is nearer than shown. Give its size;
  - a piece at a joint **whose place is not known** (a joint of a separate
    model, or of an extension): *NOT CHECKED*, and the result is not green.
    Type its middle.
- **A circuit no rule takes** because of its insulation level: *NOT
  CHECKED, NOT ON THE SAFE SIDE: no internal rule for … (insulation
  high)*. A system's level given wrongly as low is measured against the
  smaller distance: the level is your statement about the line.
- **A circuit whose voltage no rule takes**: *NOT CHECKED, NOT ON THE SAFE
  SIDE: no internal rule takes the 110 kV of …* (since 2026-12-24).
- **A part whose voltage a rule's table does not reach**: not checked,
  said per rule.
- **A stiff jumper that can rest in two shapes without wind, in the
  wind**: without wind both shapes are measured (since 2026-12-17), in the
  wind only the one blown from the shape of lowest energy. What is left
  out: its positions in the wind when it hangs in the other shape. Why it
  can be unsafe: blown from there it can come nearer to the body than
  shown. What makes it safe: a hinged clamp, another clamp angle or a
  smaller sag, so that one shape is left; or its shape checked on site, or
  those positions by hand
  ([theory](../theory/internal-clearances.md#a-jumper-that-can-rest-in-two-shapes)).
- **A wind study lower than the case's wind** is taken as given: that is
  the engineer's to justify (a code's least, e.g. 300 Pa, as **Least
  pressure** holds it; [theory](../theory/internal-clearances.md#wind-study-at-a-structure)).
- **A reach shorter than the body**: the conductor beyond the reach is
  not checked; where a member lies farther from a clamp in plan than the
  reach less the required distance, said per structure and rule (*NOT ON
  THE SAFE SIDE: T3: members up to 14.20 m from a conductor's clamp in
  plan, which with the required 3.50 m is more than the reach of "rule"
  (15 m): … a reach of at least 17.7 m covers them*). Keep the reach at
  least that long
  ([theory](../theory/internal-clearances.md#the-reach-along-a-span)).
- The way the shapes sit on a solved string is approximate (no twist or
  bending of the string; the strings of a double assembly parallel):
  [theory](../theory/internal-clearances.md#placing-the-volumes-on-a-solved-string).

## The equipment on a structure

*Built 2026-12-28, in active development (not approved yet).* The
[equipment](structure-loads.md#equipment-fixed-to-the-structure) of a
structure type (an antenna, a switch, a platform) is measured to like the
members: every live part of the rule against each piece's box, to its
surface. The box stands where [the 3D view](desktop-app.md#equipment-on-the-structures)
draws it: turned with the structure, raised with its extension, of the
version of the type the structure's route reads. The rod from its middle to
its joint, or to the pole's axis, is measured to too, to its centre line.

- **In the table** the column *Member or shape* gives the piece's name:
  *equipment Antenna*; one without a name of its own *equipment 2*, its place
  in the type's list.
- **The box as given** counts whole: where the piece is smaller than its box,
  the distance shown is smaller than the real one (conservative).
- **The report's views** draw its edges, orange where it is the nearest; a
  piece without a size and a rod is a small cross.
- **A structure below detail 2** stays not checked, its equipment too.

## A structure below detail 2

A structure at detail level 1 (no members, no pole) is **not checked**:
it is listed under **Not checked** with the reason, and
counted before Run in *1 What it checks*. When nothing at all could be
checked the verdict is red: *✖ Nothing checked …*. Give the structure a
type with a body ([Structure detail levels](structure-library.md)) to
check it.

## Without the window

`ohl internal` runs the same check from the command line on a rule file
with `[[internal_rule]]` tables, for the whole line
([Internal clearance rules](terrain.md#internal-clearance-rules-internal_rule)):

```sh
ohl internal examples/synthetic-line/synthetic-line-typed.ohl.json \
  --structures examples/synthetic-line/Structures \
  --weather examples/synthetic-line/weather-cases.ohlwc \
  --rules my-internal-rules.ohlr --csv internal.csv
```

The CSV has a row per part, case and structure, with *pass* or *fail* in `status`. Then, since 2027-01-01, a row with `status` *not checked* for each structure without a body and each
note of something not checked (a section that does not solve, a rule whose weather case is not run), *not checked: …* with the reason in its first column. The table of the window is written the same way.

With `--local`, or `local = true` under `[check]` in the rule file, it
takes the structures' [local conditions](weather.md#local-conditions) as
**Use local conditions** does. It does not apply the window's scope (said:
[Who takes what of `[check]`](terrain.md#who-takes-what-of-check)) or the
wind study yet; a wind study left out is said, **NOT ON THE SAFE SIDE**
where it gives more than a weather case's wind.
