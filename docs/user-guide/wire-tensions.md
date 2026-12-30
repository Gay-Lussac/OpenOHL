# Wire tensions

*Built, in active development (not approved yet).* **Checks › Wire
tensions…** in OHL-Design. This page explains the window for a line
designer: what it answers, how it works, every setting and every field of
a rule. The calculation in detail, with its sources:
[theory › Wire tensions](../theory/wire-tensions.md).

## What it answers

**Does any wire carry more tension than your rules allow, in any of the
weather cases you name?** Each rule gives a limit — a share of the wire
type's rated tensile strength (RTS), a tension, or a largest catenary
constant — for the wires and weather cases it names. Every span of every
wire it takes is checked in each of its cases: the tension, the allowed
tension, the **usage** (tension / allowed) and *pass* or *fail*. A span
above 100 % fails and is marked in the views.

![An inclined span: H at the low point z_0 and the tension T = H + w (z_s − z_0) at the higher support, the most tensioned one](../images/theory/max-tension.svg)

*The tension of a span is largest at its higher support (T); its
horizontal part H is the same all along the span.*

No limit is built in: the rules' limits are yours, taken from the
regulation you work to, or a design-code plugin's preset.

## How it works, step by step

![The check in five steps: the weather cases, the wires solved, the tension of each span, the rule's limit, the usage and the marks](../images/check-windows/wire-tension-check-step-by-step.svg)

### 1. The weather cases

Each rule names the weather cases it applies in (none named: every case
of the project). A case gives the temperature, the ice and the wind
pressure. Only the cases some rule names are solved; if none of them is
in the project, Run says so and does nothing.

### 2. The wires solved

Each section is solved in each case as in the rest of OHL-Design: by its
own calculation (ruling span or finite elements, in its condition:
initial, after creep, after load), unless the rule gives its own
**Calculation**. A case is solved once per calculation the rules ask. A
section that cannot be solved is named in the notes and not checked.
With **Use local conditions** ticked, the structures' local wind for
strength and wire ice are put on their spans first
([Weather](weather.md)).

### 3. The tension of each span

Per span and per wire (one subconductor of a bundle), the rule compares
either:

- **maximum (most tensioned support)**, the default: the larger of the
  span's two end tensions, at its higher support; or
- **horizontal**: the horizontal tension of the span, the same all along
  it.

A catenary-constant rule always compares the horizontal tension.

### 4. The rule's limit

One limit per rule, the **allowed tension** of each wire:

| Limit | Allowed tension | Where it is set |
|---|---|---|
| a factor of the RTS | factor × the wire type's RTS (from the wire library) | the window or the rule file |
| a tension | that tension, e.g. 25 kN | the rule file (shown in the window) |
| a catenary constant C | C × the wire's **bare** weight per metre as strung, e.g. 1800 m | the rule file (shown in the window) |

A wire type without an RTS cannot take a factor of it: it is not checked,
and the notes name it.

### 5. The results and the marks

The **Results** tab starts with the verdict: red, *✖ N spans × case above
the allowed tension — worst …* (the span, its tension of its allowed, the
usage, the rule and the case), or green, *✔ Every span within its allowed
tension (… ; highest usage … %)*; red too when nothing was checked, and with **NOT ALL
CHECKED** in front when a rule finds none of its weather cases or a
section could not be solved (since 2026-12-24). A
click on the verdict brings the views to the worst span, drawn in its
weather case. Below it the notes (what was not checked, the model of
bimetallic wires, local conditions), then the table: one row per span ×
case × rule — span, rule, case (with the calculation when the rule gives
one), **Tension [kN]**, **Allowed [kN]**, **Usage [%]**, **Verdict** —
the largest usage first, failures in red. On a line with sections on routes of
different [parameters](route-parameters.md) a last column **Parameters** says under
which ones the row was found: the worst of those its routes give (since
2026-12-30). The views draw such a section under its first route's. A click on a row selects its
span and draws it in the row's case. **Export CSV…** writes the rows
shown, with the span's **From structure** and **To structure** after
Span (its first and last structure in the line's direction; only in the
file, 2026-12-02); **Full report (CSV)…** every row with every field
(the span's structures, wire type, RTS, factor, tensions in N, the
marked point, the limit, the parameters), as `ohl tensions` writes it.

The spans above their allowed tension — none failing: the one of the
largest usage — are **marked** at their most tensioned support (the
higher end of the span, also for a horizontal rule) in the 3D view, the
cross-section, the plan and the profile while the window is open; closed,
the marks go. Results out of date after an edit say so, with **Run
again**.

## The window, setting by setting

The Setup tab, top to bottom. Every change is kept at once in the
project's rule file of the window (`<model>.tension-rules.ohlr`) and
marks the results *out of date*. Each section and field explains itself
in its **(?)** or on hover; what blocks **Run**, every warning (*set the
factor*), the time a run takes and, in the results, every note
NOT ON THE SAFE SIDE, in red, stay written in the window; the other notes
are folded above the table.

![The Wire tensions window, Setup tab: 1 What it checks, 2 Rules with a rule and its fields, 3 Scope, the Run footer](../images/analyses/wire-tensions-setup.png)

*The window as it opens (Setup tab), on the synthetic example line, a rule of 0.2 × RTS.*

### 1 What it checks

The question in short, with **How it is computed** folded below it (the
method in a paragraph and a drawing of T and H on a span). **user
guide ↗** opens this page.

### 2 Rules

The rules, one row each, in the list all rule windows share: **Name**,
**Target** (the tension compared), **Voltages** (`-`: not used here),
**Weather cases**, **Distance** (here the limit, e.g. *0.2 × RTS*;
*not set* while it is 0) and **Wires**. **Click a rule to edit it
below**: its fields appear under the list, titled *Editing rule n: name*.

- **Preset ▾**: the rules of a design-code plugin or of the project; only
  their tension rules are taken, by **Merge** (by name) or **Replace**,
  and the weather cases they name are matched to the project's
  ([Presets per check](design-codes.md#presets-per-check)). A preset that
  asks for the local conditions (`[check] local = true`) ticks **Use local
  conditions** and says so (2026-12-22); no preset unticks it.
- **Import…** / **Export…**: rule files (`.ohlr`). An imported file that
  asks for the local conditions ticks **Use local conditions** too.
- **Add rule** (a rule for every wire in every case, its factor to set),
  **Duplicate**, **Remove** (asked first), **Move up**, **Move down**.
  A new window has no rule: **Run** is greyed out, with the reason, while
  there is no rule or a rule has no limit above 0 (*set the factor*
  beside it).

The fields of a rule, with their effect on the result:

| Field | Default | What changes in the result | Time |
|---|---|---|---|
| **Weather cases** | every case | the cases the rule is checked in; a case no rule names is not solved | one solve of the line per case (and per calculation) |
| **Calculation** | each section's own | every wire solved in that condition and by that method for this rule (initial, after creep, after load, max sag; ruling span or finite elements) | another calculation: the cases solved once more; finite elements slower than ruling span |
| **Limit** | — (shown only for a rule file's tension or catenary constant) | the allowed tension is that tension, or C × the bare weight per metre | none |
| **Factor of RTS** | 0 (to set) | allowed = factor × RTS: a smaller factor, more spans fail | none |
| **Tension compared** | maximum (most tensioned support) | horizontal: a lower tension compared, never higher | none |
| **Wires** | every wire | only the wire types, electrical systems and circuits ticked; a wire counts when it is in every list ticked | fewer wires checked |

The fields in the file: [table below](#every-field-of-a-rule).

### 3 Scope

- **Circuits**: those checked (all ticked: every circuit, also those
  added later; none: Run greyed).
- **Routes** and their **alignments**: only the sections with a structure
  on one ticked (none ticked: the whole line).
- With routes ticked in Versions › Working on…, a scope left untouched
  covers those routes; **Whole line** covers every route
  ([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)).

Fewer circuits or routes: fewer sections solved, a faster run. Each rule
narrows its wires further (its **Wires**).

### The footer

- **Use local conditions**: the line with its structures' local wind for
  strength and wire ice on their spans, each case solved again; said in
  the notes. A structure whose **Wire ice** is above 1 then loads its
  spans with more ice than the weather case. Its hover says the effect and the time it took last.
- Before **Run**, one line says what a run will do: the sections and
  spans in the scope, in how many weather cases of the rules, and the
  time it should take (measured on the last run; before the first, *time
  measured on the first run*).
- **Run** and **Stop**: the check runs in the background; Stop keeps the
  previous results. Its time grows with the cases × the calculations of
  the rules × the sections: one solve of the line each. A section on routes
  of different parameters is solved once more for each other set.

![The Wire tensions window, Results tab after a run: the verdict and the table of spans with tension, limit and usage](../images/analyses/wire-tensions-results.png)

*The Results tab after a run on the synthetic example line, a rule of 0.2 × RTS.*

## Every field of a rule

The window's rule editor and the rule file
([Wire tension rules](terrain.md#wire-tension-rules-tension_rule)) hold
the same rule, a `[[tension_rule]]` table.

| In the window | In the rule file | Unit | Default | Meaning |
|---|---|---|---|---|
| Name | `name` | — | "rule n" | the rule's name in the results |
| Weather cases | `cases` | names (`*` `?`) | every case | the cases the rule applies in |
| Calculation | `calculation` | e.g. `"max-sag-fe"` | each section's own | how every wire is solved for this rule |
| Factor of RTS | `factor` | share | none (to set) | allowed = factor × the wire type's RTS; above 0 |
| Limit (shown) | `tension` | N, kN (`"25 kN"`) | none | in place of `factor`: the allowed tension (rule file version 2) |
| Limit (shown) | `catenary_constant` | m (`"1800 m"`) | none | in place of `factor`: the largest H / w, w the bare weight per metre as strung; compares the horizontal tension (version 2) |
| Tension compared | `measure` | `"max"`, `"horizontal"` | `"max"` | the tension at the most tensioned support, or the horizontal tension; leave it out with `catenary_constant` |
| Wires: wire types | `targets.wire_types` | ids (`*` `?`) | every wire | only these wire types |
| Wires: electrical systems | `targets.systems` | ids, `none` | every wire | only these systems (`none`: the sections without one) |
| Wires: circuits | `targets.circuits` | names | every wire | only these circuits |

A rule gives **exactly one** limit: `factor`, `tension` or
`catenary_constant`; a file with none or more than one is refused, with
the rule's name. A rule with a tension or a catenary constant shows it as
its **Limit** in the window, and its factor greyed out: change it in the
rule file.

Read by the window from the whole file:

| Table | Key | Default | Meaning |
|---|---|---|---|
| `[check]` | `circuits`, `routes`, `alignments`, `sections` | every circuit, the whole line; a circuit, route, alignment or section the line does not have: Run refused, with the names or ids given and the line's (2026-12-15) | **Scope** |
| `[check]` | `local` | false | **Use local conditions** |

The window writes `checks = ["tension"]`. Clearance rules (`[[rule]]`),
string rules and the other tables of a file are not used here.

## At calculation level 3

With the line's **structures in the wire solve** set to *linear
stiffness* (Project › Criteria › Calculation options; built, in active
development), each weather case of the rules is solved twice — rigid,
and with each structure that has a model as a linear stiffness at its
attachment points — and **each span keeps the larger tension of the
two** (never less safe than rigid). The results' notes begin with the
level, the reference (the structures as drawn are the structures as
strung), the structures taken rigid and why, the cases solved and their
passes and time, the largest move of a point and the largest change of a
span's tension against rigid. A dead end or angle structure leaning
towards its spans makes the tension lower than rigid in cold and iced
cases: rigid then governs. A rule solving the wires by another method
than the line (a rule's ruling span on sections of finite elements) is
solved rigid, said. See [Structures in the wire
solve](calculation-level.md).

## What is conservative and what is not

On the safe side (theory, [Wire tensions](../theory/wire-tensions.md)):

- **maximum** (the default) compares the largest tension of the span, at
  its higher support; the horizontal tension is never larger;
- a **catenary constant** is taken with the **bare** weight per metre,
  also in an iced or windy case, where the ratio to the case's own load
  would be smaller: the stricter reading.

Not checked, and said in the notes each time:

- a **wire type without an RTS** with a factor rule;
- a **section not solved** in a case, also where it is
  [too slack for its suspension clamps](terrain.md#a-section-too-slack-for-its-suspension-clamps)
  (in red, so the result is not green; before 2026-12-29 it could be);
- a **rule none of whose cases is solved**, or a rule without a valid
  limit.

Not on the safe side, or not covered by this check:

- **Bimetallic wires above the knee point**: by default the outer strands
  take compression without limit — the largest hot sag, but of the three
  models the **lowest tension** (1.1 % lower on the benchmark span at
  150 °C). The notes name the model of each such wire type; a hot case
  rarely governs a tension rule, but where it does, compare
  ([theory](../theory/sagtension.md#bimetallic-wires-above-the-knee-point)).
- **The jumpers' loads estimated** (said since 2026-12-28; the default):
  at a clamp on strings the jumper's own tension and stiffness are left
  out, so a wire can pull harder than computed. The clamps at the spans
  checked are named, **NOT ON THE SAFE SIDE**. In a trial it was 0.4 % at
  20 kN and 1 % on a slack span of 1 kN
  ([how much](../theory/clearances.md#what-it-changes-of-the-fields-the-tensions-and-a-measurement)).
  Safe: *The jumper's own pull* ([Calculation options](calculation-options.md)).
- A section on a route [pinned to a release of its own](library-editors.md)
  of the wire types is checked against that version's strength and weight,
  and sagged to its limits with it (since 2026-12-30; before, against the
  line's version).
- Only the **weather cases** the rules name are checked, as static
  cases: dynamic effects (ice shedding, galloping) are other windows
  ([Analyses](analyses.md)).
- **Sag to limits** (command line, below) gives the **tightest** line the
  rules allow: the least sag and the highest structure loads — check the
  clearances and the structures after it
  ([theory](../theory/sagtension.md#sag-to-limits-on-the-line)).

Separate from this check: every solve warns when a span's tension exceeds
the RTS itself ([Sag-tension](../theory/sagtension.md)).

## Sag to the limits

A section's window (**Sag to these limits…**, [Edit on a
section](tools-general.md#edit-on-a-section-a-span)) or the Sections
table's bar (**Sag to the limits…**, for the sections selected) opens
the window **Sag to the limits**: what `ohl tensions --sag-to-limits`
does (below), for those sections, shown before anything changes.

![Sag to the limits for section S1 of the example line after Run: the rule, the weather case, the switch Use local conditions, the stringing now and the one found, the rule, case and span that govern at 100 %, the trials, and the closed headings of the notes under them](../images/analyses/sag-to-limits.png)

| Setting | What it is — and what it changes |
|---|---|
| **sections** (?) | The sections sagged: the section whose window it was, or those selected in the table. Each is sagged alone. |
| **tension rules** (?), **Open Wire tensions…** | The rules of this window as shown (else its rule file): their limits are what the stringing is raised to. The button opens this window to change them; open Sag to the limits again after. |
| **weather cases** (?) | The project's weather cases the rules apply to: each trial tension is solved in each. More cases: a longer run, never a looser answer. |
| **Use local conditions** | The structures' local wind for strength and wire ice on their spans, as in the check. Ticked at first when it is ticked in the Wire tensions window, or when its rule file says so. Changing it takes the result away: Run again. |
| **Run** (footer) | Finds each section's stringing from the line as it is now, in the background: about 40 trial solves of the section per case, by bisection to 10⁻⁶, at most 60 s a section; the footer says how long it will take (from the last run) and Stop discards the run. Nothing changes. |
| results: **section**, **now**, **found**, **governed by**, **trials** | Per section: its stringing now and the one found — the highest horizontal tension, rounded down to a newton, at its own temperature and condition — the rule, weather case and span that govern with the share of its limit used, and the solves made. *Not sagged*: a clipped-in section, a run stopped, or no tension found within the limits; the reason is under the row. **NOT CHECKED, not sagged** (since 2026-12-30): the rules allow only tensions at which the wire is [too slack for its suspension clamps](terrain.md#a-section-too-slack-for-its-suspension-clamps) to be solved. A rule that could not be kept is said there too, **NOT ON THE SAFE SIDE** (since 2026-12-24): a share of the rated strength while the wire type gives none, or a weather case the project does not have. **HANGS LOWER THAN THE RULES ALLOW** (since 2026-12-26): the wire did not solve at a higher tension, so the limit was not reached; the tension is safe, the height is not the best the rules give — check the clearances with it. So is a hot case past the knee point of the wire, where the model gives the lowest tension and the one found can be too high (since 2026-12-26). The notes under the table hold for every result; among them what the wires' solve leaves out, such as a string without a weight or a wind area, the structures taken as rigid where the line asks for calculation level 3 or 4, and the clamps whose jumpers' loads are estimated, where a wire strung as found can pull harder than the rules allow (since 2026-12-28; also with *The jumper's own pull*, which the trials do not take: check with it after Apply) ([list](../theory/clearances.md#what-the-wires-solve-leaves-out)). |
| **Apply** (Enter) / **Cancel** (Escape) | Apply writes the stringings found as one change of the project (Edit › Undo takes it back); greyed, with the reason, before a run, when nothing differs, or when the line changed since the run (Run again). Cancel changes nothing. |

What is conservative and what is not: the result is the **tightest**
line the rules allow — the least sag and the highest loads on the
structures (check the clearances and the structures after it); each
section is sagged alone, the sections sharing an assembly or a spacer as
they are (check the wire tensions of the whole line after Apply).
With **Use local conditions** unticked the weather cases are taken as
written: where a structure's factor is above 1 the tension found can be too
high, and the result says **NOT ON THE SAFE SIDE**
([theory](../theory/sagtension.md#sag-to-limits-on-the-line)).

## Without the window

`ohl tensions` runs the same check from the command line on the window's
rule file, on the whole line (of the `[check]` table it takes only
`local`, and says what else is there: [Who takes what of
`[check]`](terrain.md#who-takes-what-of-check)), at the line's calculation level
(`--structures-as rigid|linear` for one run; at level 3 each row also
prints both solves' tensions), and writes the full report with `--csv`;
`--sag-to-limits` gives each section the largest stringing tension that
keeps every rule
([Wire tension rules](terrain.md#wire-tension-rules-tension_rule)).

With `local = true` under `[check]` (what **Use local conditions** writes)
or `--local` it takes the structures' local wind for strength and wire ice, also with
`--sag-to-limits`, and gives the window's result (2026-12-22; before, it
left them out). It says which: *local conditions taken (…): N
structure(s)*, or *not taken*; nothing when no structure gives a factor for
the wind or ice of the weather cases run. Not taken while a structure's
factor is above 1, it says **NOT ON THE SAFE SIDE**.
