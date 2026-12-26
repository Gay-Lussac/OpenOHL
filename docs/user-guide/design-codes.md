# Design codes

A **design-code plugin** turns your **parameter file** into weather cases
([`.ohlwc`](weather.md)) and load cases ([`.ohllc`](loads.md)) for a line:
the cases the code asks for, the wind pressures and ice loads computed
the way the code computes them, the partial and combination factors put
on the vertical, transverse and longitudinal loads, and the strength
factor. The plugin also returns **notes**: what it computed, assumed or
left out, and may give **clearance presets** for the Vertical and Radial
clearances windows ([below](#clearance-presets)) and **rule presets** for
any clearance rule set ([below](#rule-presets)).

A plugin may also make the **load cases of one structure** from the wires
at it ([Load cases by a design code](structure-made-cases.md)), for one
structure in OHL-Structure or [for every one of the line](line-made-cases.md)
in OHL-Design. The same
plugin folder serves OHL-Design and OHL-Structure, and so does the parameter
file chosen here ([below](#the-parameter-file-in-both-applications)).

A plugin with values of its own needs no parameter file: with none chosen,
**Generate** asks the plugin with an empty one. A plugin that needs a value
says which.

**OpenOHL ships no code tables.** Standards are copyrighted, and their
values change with editions and national annexes. Each plugin implements
a code's *method*; every number — basic wind speeds, ice thicknesses,
temperatures, γ and ψ factors, safety factors, district or zone values —
is read from your parameter file, which you fill in from the standard you
hold. Each plugin's `example-parameters.toml` (also the template it
gives) uses **invented placeholder values**, clearly marked: replace them
all before using the cases.

## The plugins

They live in `plugins/codes/`, one per code, each with a README listing
its parameter file keys:

| Plugin | Code | Parameter units |
| --- | --- | --- |
| `en50341` | EN 50341-1 general approach, with a national annex (NNA) overlay | SI |
| `iec60826` | IEC 60826 (reliability-based) | SI |
| `nesc` | NESC (ANSI C2) Rule 250 | US customary |
| `csa-c22-3` | CSA C22.3 No. 1 | SI |
| `asce-mop74` | ASCE Manual of Practice 74 | SI |
| `go95` | CPUC General Order 95 (Rules 43, 44) | US customary |

Build them once (they are WebAssembly components):

```bash
rustup target add wasm32-wasip2
for d in plugins/codes/*/; do [ -f "$d/ohl-plugin.toml" ] && (cd "$d" && cargo build --release --target wasm32-wasip2); done
```

### EN 50341 and national annexes

The EN 50341 parameter file has the general values (wind, ice,
combined wind and ice, temperatures, partial factors) and an `[nna]`
section: any table of the general part given again under `nna`
(e.g. `[nna.wind]`) replaces the general values key by key, and
`[[nna.extra_weather]]` / `[[nna.extra_load_case]]` add the national
cases. The notes list the keys the annex replaced.

The wind pressure on conductors is
\\( q = c_e(h)\cdot\tfrac{1}{2}\rho\,(f\,v_b)^2\cdot G_c\cdot C_c \\),
with \\( f \\) = 1 for the extreme wind and the file's fraction for the
other cases. Combined wind and ice is generated twice: ice dominant
(\\( \gamma_I \\) on the ice, \\( \gamma_W\psi_W \\) on the wind) and wind
dominant (\\( \gamma_I\psi_I \\), \\( \gamma_W \\)). The strength factor
is \\( 1/\gamma_M \\).

A plugin for the Swiss Leitungsverordnung (LeV / OLEI, SR 734.31) exists
separately; it is not part of the public code.

## Clearance presets

A design-code plugin may also return **clearance presets**: for the
**Vertical clearances** or the **Radial clearances** window, a rule file
(`.ohlr`: the rules — LiDAR classes, voltages, distances, the vertical
zone's half width per rule —, the wind steps and sides (and the swing arc, `[wind] arc = true`), the circuits,
the calculation method and the distance beyond which LiDAR points are
ignored) and the weather cases its rules name (`.ohlwc`). OpenOHL checks
them like any such file (each rule's weather cases among the preset's),
and writes each as `<plugin>-<name>.ohlr` among the project's rule files
and `<plugin>-<name>.ohlwc` among its weather case files (next to a line
file; `ohl code generate`: next to the weather case file). In a window,
**Preset** (a dropdown) (*This project*) takes one: its rules merged into the window's or replacing them,
its weather cases are matched to the project's ([A preset's weather
cases](#a-presets-weather-cases)) and those with no equal created; you can change
everything afterwards (see [Vertical and radial
clearances](desktop-app.md#vertical-and-radial-clearances)). The plugins
in `plugins/codes` give none.

## Rule presets

A design-code plugin may also give **rule presets** (its optional
`rule-presets`, from the same parameter file — or none, when the plugin
takes its values from its own data): presets of **any clearance rule
set** — the ground, objects (LiDAR classes), crossings with other lines,
the line's own wires — each a rule file (`.ohlr`) with a description (what
it holds, the articles of the code it follows) and, when its rules name
weather cases, a weather case file. The distances use the forms of the
rule files: one distance, a table by voltage, or a base plus an amount
per kV ([Clearances by voltage](terrain.md#clearances-by-voltage)), so a
preset covers every voltage. OpenOHL checks each preset like any rule file
(at least one rule; each weather case a rule names among the preset's;
names unique).

In the desktop application the **Preset** (a dropdown) of every check window's rule
table (2026-10-28) lists the rule presets of the design-code plugins turned on,
read with the parameter file chosen in Project › Criteria › Design code, else
the one kept with the project (neither: an empty one), shows one with its distances at the project's
voltages, and **merges** it into the rule file chosen (a rule of the same
name replaced, the others added) or **replaces** its rules — one command,
undone by Undo ([Clearances](desktop-app.md#clearances)). From the
command line:

```bash
ohl code rule-presets --plugin DIR [--params my-line.toml] [--out rules/]
```

lists each preset with its rules and their distances, and with `--out`
writes them as `<plugin>-rules-<name>.ohlr` (and `.ohlwc` for their
weather cases); `ohl code generate` writes them next to the weather case
file too. The plugins in `plugins/codes` give none (a stub). These
commands only write files: none puts a preset's cases into a project.

### Presets per check

A preset brings **only what the check it is applied in needs**. The
vegetation panel lists the presets with vegetation settings, the
Vertical clearances window those with vertical rules, the Radial window
those with radial rules, the rule editor every preset. Applied in the
Vertical window, a preset gives its vertical rules and the weather cases
those rules name; in the Radial window its radial rules and theirs; in
the vegetation panel its vegetation settings, its wind steps and its own
weather cases — never a case only another check uses. In Wire tensions it
gives its tension rules, their weather cases and, with `[check] local =
true`, the tick at **Use local conditions** (2026-12-22). So one preset may
hold the rules of many checks (dozens of rules, each with its own cases)
and the vegetation settings together. The previews group the rules by
what they are to (the ground, LiDAR classes, the line's own wires, other
lines) and give per rule the weather cases it uses. A preset's rule file
may also say which checks it is for (`checks = ["vertical", "radial",
"vegetation", "tension", "strings", "internal"]`; `tension`: its `[[tension_rule]]` tables for
the [wire tension check](wire-tensions.md), 2026-10-22 — and for sagging a line
to those limits (`ohl tensions --sag-to-limits`, [Wire tension rules](terrain.md#wire-tension-rules-tension_rule), 2026-11-11);
`strings`: its `[[string_rule]]` tables for the [string
check](desktop-app.md#string-checks), 2026-10-24; `internal`: its
`[[internal_rule]]` tables for the [internal
clearances](terrain.md#internal-clearance-rules-internal_rule), 2026-10-25) and the vegetation settings which cases they run in
(`cases` under `[vegetation]`); see
[Plugins](../development/plugins.md#presets-per-check).

### A preset's weather cases

When a preset is applied in the desktop application — the **Preset** (a dropdown) of
the rule tables (the Wire clearances window, the Vertical and Radial clearance
windows, Wire tensions, String checks, Internal clearances), the vegetation panel — its weather cases are
matched to the project's **by weather first, then by name** (the
rule decided 2026-10-21):

- A preset case with **the same weather** as one of your cases — whatever
  the names — **uses your case**: the preset's rules are rewritten to
  name it (a rule naming "Utility 80 °C" names your "80 °C"), and it is
  ticked for the run. Nothing is created. When several of your cases are
  the same, the **first in your list** is used, and the preview says so.
- Only a case none of yours equals is **created**. If you already have a
  case of its name with other values, yours is kept and the preset's is
  created as **"name (preset)"**, its rules naming it so.

The previews list each preset case as *uses your case X* or *creates Y*;
the status after applying repeats it. The same weather means: the same
wire temperature; the same ice — none on both (a thickness or a load of
0), or both a radial thickness with the same thickness and density, or
both a load per metre with the same load and density (a density not
given is glaze ice, 913 kg/m³, as the loads take it); the same wind
pressure, and with wind the same side and air density factor; the same
ambient temperature. Numbers are compared within one part in a million.
The name, the description and the tags never matter. Ice given as a
thickness and ice given as a load are **never** the same, even when they
weigh the same on one wire: the weight of a thickness depends on the
wire's diameter. A factor not given (air density, ambient temperature)
equals only another not given.

## Wind factors for structures

A design-code plugin may also return the code's **wind factors for
structures** (its optional `structure-wind`, from the same parameter
file): the drag factor per profile shape, a lattice face's drag factor by
its solidity ratio, and the shielding factor of a face behind another by
the solidity ratio of the face in front (and the spacing ratio) — as a
cross-section library's `[wind]` table ([Section
library](section-library.md#wind-factors-for-structures-wind)). OpenOHL
checks it and writes it as `<plugin>-wind.ohlsec` into the **section
library** (the branch's, else the `Sections` folder next to the
line; `ohl code generate`: `--sections DIR`, default `Sections` beside the
weather case file); the finite-element check's member wind then uses it
([Wind on lattice structures](../theory/structure-wind.md)). OpenOHL finds
the faces, their solidity and which face shelters which member; the
numbers are the code's, from your parameter file. The plugins in
`plugins/codes` give **none** yet (their notes and the window say so):
the member wind takes the model's drag, else each shape's SIA 261
force coefficient (from the plugin `sia263`, bundled with OpenOHL), with SIA 261's inclination factors and no
shielding. A plugin can also give an inclination curve per shape
(`inclination`, section library version 2) and, for comparison only, the
former law (`member_law = "sin2"`).

## From the command line

```bash
ohl code list                               # plugins/codes, or --dir DIR
ohl code template --plugin plugins/codes/en50341 --out my-line.toml
# … fill in my-line.toml from the standard …
ohl code generate --plugin plugins/codes/en50341 --params my-line.toml \
    --weather my-line.ohlwc --load-cases my-line.ohllc
ohl line examples/synthetic-line/synthetic-line-typed.ohl.json --weather my-line.ohlwc \
    --load-cases my-line.ohllc --loads-csv loads.csv
```

`generate` checks both files as OpenOHL reads them (and that each load
case names one of the weather cases) before writing them, writes the
clearance presets and the rule presets next to the weather case file and the wind factors for
structures, if the code gives them, into the cross-section library (`--sections
DIR`, default `Sections` beside the weather case file), and prints the
notes (and that the code gives no wind factors, when it gives none).

## In the desktop application

Install a code plugin or add its folder in File › Plugins › Plugin manager
(e.g. `plugins/codes`). Then **Project › Criteria › Design code…**:

1. choose the code;
2. **Save the plugin's template…** to start a parameter file, fill it in;
3. choose the **Parameter file…**;
4. **Generate**.

The two files (named as given, default the plugin's name) go into the
project's libraries — kept in the project file like any library file —
or next to a line file; a file of that name is replaced. With a weather
case file already in use, the code's cases are matched to yours by
weather first (requested 2026-10-24: no case created twice):
one with the same weather as one of yours (temperature, ice, wind and
what else a calculation reads — not the name) **is yours**, and the
code's load cases name it; only the others are added, after your cases,
under their names (one taken by a case of other values: `"<name>
(preset)"`). The window says how many were already yours. Your own case
file is left as it is: the code's file holds your cases and the new
ones. The model then uses them: the weather cases are solved, and
Structure loads uses the load cases. The code's clearance presets go into the project's rule and
weather case files (for the rule tables' **Preset** (a dropdown), under *This project*;
its rule presets are read when a check window with rules opens), its wind
factors for structures into the branch's cross-section library. The
code's notes are shown in the window. In OHL-Structure, **Loads ›
Load cases from a design code…** writes the wind factors into the section
library the structure reads when the files are written (the tick), and
says when the code gives none.

### The parameter file in both applications

*Built 2026-12-22, in active development (not approved yet).* **Generate**
keeps the parameter file it used as `Plugins/<plugin>.toml` beside the
structure types, in the project like any library file. Nothing is copied by
hand:

- **OHL-Structure** asks the plugin with it for a structure's load cases, and
  makes those cases again when another one arrives;
- the **member checks** read it when they use the same plugin (partial
  factors, for instance), in both applications;
- the next time the project opens it is taken without being chosen again
  (*the one kept from before*), here and for the presets.

A file on disk changed after Generate counts only after the next Generate.
**The plugin's own values** takes the kept file away: the plugin then works
without one everywhere; press Generate for the cases. With a line file instead
of a project the file goes into `Plugins/` in the line's structure folder;
with the structure types shipped with the program it is not handed over, and
the message says so.

A project given to somebody else holds the file, with the numbers of your
standard in it.

## The Design code window

*Built, in active development (not approved yet).* **Project › Criteria ›
Design code…** in OHL-Design: the steps above, in one window.

![The Design code window with the test plugin code-presets chosen: its Design code: user guide button, the grey sentence that OpenOHL ships no code tables, the plugin list showing code-presets with its version and description, Parameter file… with my-parameters.toml, Save the plugin's template…, Files code-presets with where the files go, and Generate](../images/settings/design-code-1.png)

*The test plugin `plugins/tests/code-presets` chosen, a parameter file
picked (invented values).*

| Control | Unit | Default | Allowed | What it does — what changes |
|---|---|---|---|---|
| **Design code: user guide ↗** | | | | Opens this section. |
| code (list) | a plugin | *— choose a code —* | the design-code plugins in use (File › Plugins › Plugin manager); one that does not load is greyed, its problem on hover | The code whose method computes the cases. Its version and description below. |
| **user guide (plugin) ↗** | | | | The plugin's own pages on its cases and as a whole, when it ships them ([Help pages of a plugin](../development/plugins.md#help-pages)). |
| **Parameter file…** | `.toml` | the one kept from before, else none | any file | Your values from the standard you hold. Without one the plugin takes its own values; one that has none says what it needs. Generate keeps it beside the structure types ([above](#the-parameter-file-in-both-applications)). |
| **The plugin's own values** | button | — | shown with a file chosen or kept | No parameter file any more: the kept one leaves the project (Undo brings it back), and the plugin works without one here, in OHL-Structure and in the member checks. |
| **Save the plugin's template…** | `.toml` | *<files>-parameters.toml* | | A parameter file to start from: its schema in comments, **every value an invented placeholder** — replace them all. |
| **Files** | name | the plugin's name | a file name | The names of the weather case (`.ohlwc`) and load case (`.ohllc`) files written — in the project's libraries, or next to a line file. **A file of that name is replaced.** |
| **Generate** | | | greyed without a code and a parameter file | Runs the code on the parameter file: the weather cases (matched to yours by weather first: one with the same weather is yours, the others added), the load cases, the clearance presets, the wind factors for structures. The model then uses them (the weather cases solved, Structure loads taking the load cases). A spinner while it runs; the window then says what was written and how many cases were already yours. |
| **Load cases of every structure…** | button | — | greyed without a code | Opens [the table of every structure](line-made-cases.md) with this code: confirm what each is, create its load cases, run them. |
| **Notes of the code** | | | | What the plugin computed, assumed or left out — read them: a case it leaves out is not checked. What it says is NOT ON THE SAFE SIDE or NOT CHECKED stands first, in red. |

**What changes in the results:** the project's weather and load cases
(and so every check that takes them), the rule presets offered in the
check windows and the structures' wind factors. **The values are only
as good as the parameter file**: the program does not judge them, and
the generated factors act as the load cases' factors do — on whole
components ([Load factors](../theory/structure-loads.md#load-factors), with
its NOT ON THE SAFE SIDE mark).

## Presets of a plugin

*Built, in active development (not approved yet).* **File › Plugins ›
Plugin manager › Presets…** (on a design-code plugin, or one with sheet
templates, that is turned on; 2026-10-25) opens the window **Presets of
<plugin>**: the plugin's rule presets, their weather cases and its sheet
templates, **value by value**. A value changed here is **kept in this
project** (the plugin is not changed) and taken wherever the presets are
read.

![The Presets of code-presets window: its Presets of code-presets: user guide button, the grey sentence on where the values are taken, the tabs Presets and Changes, on the left the presets of the test plugin, on the right Find, only the values changed and the values of the preset chosen with their value in this project and the plugin's](../images/settings/presets-1.png)

*The test plugin's presets (invented values).*

| Control | Unit | Default | What it does — what changes |
|---|---|---|---|
| **Presets of *plugin*: user guide ↗** | | | Opens this section. |
| **Presets** / **Changes (n, w to look at)** | tab | Presets | The presets value by value, or the list of the values changed (the tab's title counts them, and those to look at). *reading the plugin…* with a spinner while the plugin is read. |
| *Presets tab:* the presets (left) | | the first | The rule presets (rules), their weather cases and the sheet templates; click one to show its values. |
| **Find** | text | empty | Shows only the values whose path or value contains the text. |
| **only the values changed** | tick | off | Shows only the values this project changed. |
| value grid: **value** · **in this project** · **the plugin's** · **Reset** | | the plugin's values | Each value by its path (the keys, a rule by its name). Type a value and leave the field: it is kept in this project — a text typed without quotes, anything else as TOML (`7.5`, `{ base = "6 m", per_kv = "0.01 m" }`). A changed value shows the plugin's beside it and **Reset** (back to the plugin's). Each change is one step of Edit › Undo. |
| *Changes tab:* **Save as CSV…** | `.csv` | | Every change, for the record of a check's basis. |
| **Reset all** | | | Every value back to the plugin's. |
| changes grid: **preset** · **value** · **the plugin's** · **this project's** · **status** · **note** · **×** | | | One row per value changed. *Status*: **applied**; **applied — the plugin's value changed since, now …** (a newer plugin gives another value than the one the change was made from: still applied, to look at); **not applied: the preset has no such value (any more)** or **not applied: …** why (the value is not one). **Note**: why the value was changed (yours). The preset's name shows it in the Presets tab; **×** resets it. |

**Where the project's values are taken:** the Rule presets and the
check windows' preset lists (a preset says how many of its values the
project changed), when a preset is **loaded into a rule file** (rule
files loaded before keep their values: load the preset again to take a
change), and the sheets drawn with the template. Kept in the project's
library (`plugin-preset-edits/<plugin>.toml`, one file per plugin). Read
only, the values are shown, not changed.

**Check every value against the regulation you work to** (the window
says so too): a value changed here changes the clearances and other
checks that take the preset, and the plugin's own notes may not know of
the change. How a rule's distance is used in the checks:
[The rule's distance](../theory/clearances.md#the-rules-distance) and
[Distances growing with the altitude](../theory/clearances.md#distances-growing-with-the-altitude).

## What is not generated yet

Every plugin says in its notes what it leaves out. In this first version:
security and failure-containment loads (broken wire, unbalanced ice) —
the core solves a broken wire for any load case that names one (below),
the example plugins write none yet; construction and
maintenance loads; wind on structures by the code's own method (the
structure loads apply each weather case's wind pressure to the structure
types' height bands, see [Load cases](loads.md); the member wind of a
level 3 structure takes the code's drag and shielding factors only when
the plugin gives them, which these plugins do not yet); the NESC constant k (the notes give
its value to add by hand); per-wire ice loads that depend on the conductor
diameter (one reference diameter per parameter file).

**The structures' own wind.** A load case may give the structures a wind
pressure and factor of their own, apart from the wires'
(`[case.structure]`, [Load cases](loads.md#wind-on-the-structures-apart-from-the-wires-casestructure)).
A plugin supplies them in the load case file it generates — the
interface is unchanged (the `.ohllc` text carries them; the shared
`ohl-code-common` crate writes them with `Load::structure_wind` and
raises the file to version 2 only then). The example plugins give none
yet: their structures take the weather case's pressure and the
transverse factor.

**A broken wire** (roadmap O9; decided 2026-10-19: the core gets the
broken-wire case, the codes' security loads stay in their plugins). A
plugin writes a code's broken-wire cases as load cases with a
`[case.broken]` table in the `.ohllc` text it generates
([Load cases](loads.md#a-broken-wire-casebroken)) — the plugin
interface is unchanged:

```toml
format = "ohl-load-cases"
version = 3                # 3 only when a case has [case.broken]

[[case]]
name = "security: S3 every span"
description = "the code's clause, broken wire"
weather = "everyday"       # a weather case the plugin writes too
condition = "initial"
longitudinal = 1.0         # the code's impact factor on the unbalanced pull
tags = ["security"]

[case.broken]
section = "S3"             # a section of the line, by id
span = "every"             # or a span from 1
set = 1                    # optional check: the set of the wire
```

The line's sections and spans come from the line the cases are run on;
a plugin that does not know them writes `span = "every"` for the
sections it is told about (one case per section), or leaves the cases to
the user. The core solves the section with that wire gone, the strings
at its ends swung to the spans left, and gives the loads (with
`"every"`, the worst of each component and the span giving it). Not
modelled (in the [theory](../theory/wirefe.md#a-broken-wire)):
the dynamic impact (the factor above), a single subconductor of a
bundle broken (the whole phase is).
