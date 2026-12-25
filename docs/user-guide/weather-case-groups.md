# Weather case groups, merging duplicates and the cases shown

*Built, in active development (not approved yet).* Three windows of
OHL-Design that work on the project's weather cases without changing
their weather: **Project › Criteria › Weather case groups…** (named lists
of cases, picked as one), **Project › Criteria › Merge duplicate weather
cases…** (cases of the same weather made one) and **View › Display
weather cases…** (the cases drawn in the views). The cases themselves are
edited in the [Weather cases table](weather-cases-window.md); the file
is described in [Weather cases (.ohlwc)](weather.md).

## Weather case groups

**What it does:** names groups of weather cases — a name, a description
and the cases ticked — kept in the weather case file beside the cases
([Groups of cases](weather.md#groups-of-cases)). A group is **only a
list for picking**: in a check window's list of weather cases, its
button adds its cases at once (vertical and radial clearances, internal
clearances, wire tensions, string checks, lightning shielding, ice
shedding, vegetation, distance between conductors, the rule editor). It
changes no calculation: each case it adds is solved as any case
([Weather cases in the calculations](../theory/sagtension.md#weather-cases-in-the-calculations)).

![The Weather case groups window: its Weather case groups: user guide button, the sentence on what a group is (picked as one in the checks' case lists), a group "Group 1" with its Name field and Remove button, its Description, and Cases (2) unfolded with every weather case of the example line as a tick, glaze ice and rime ice + wind ticked; New group and Save below](../images/settings/weather-case-groups-1.png)

*A new group with two of the example line's cases ticked.*

| Control | Unit | Default | Allowed | What it does | Theory |
|---|---|---|---|---|---|
| **Weather case groups: user guide ↗** | | | | Opens this section. | |
| **Name** (per group) | text | *Group n* | unique in the file, not empty | The name on the group's button in the checks' case lists. | — |
| **Remove** (per group) | | | | Takes the group away (when saved). Its cases stay. | — |
| **Description** (per group) | text | empty | any | Shown on the button's hover, with the cases it adds. | — |
| **Cases (n)** (per group, folded) | ticks | none | the project's weather cases; a case listed but no longer in the project is shown *(not in the weather cases)* — untick it to drop it | The cases the group's button adds. Order: the project's. | — |
| **New group** | | | | A group *Group n* with no case. | — |
| **Save** | | | | Writes the groups into the project's weather case file: one change (Edit › Undo takes it back). Refused, with why, when the file would not read (two groups of one name, an empty name). Greyed when the project is read-only. | — |

Nothing is kept until **Save**; closing the window drops the changes.
Renaming a case in the Weather cases table renames it in the groups too.
The groups' old keys `structure_wind` and `structure_wind_min` (a wind
study by group, before 2026-11-04) are kept in the file as read, not
shown here and no longer used ([A wind study per
structure](weather.md#a-wind-study-per-structure)).

## Merge duplicate weather cases

**What it does:** finds the project's weather cases with **the same
weather** — temperature, ice, wind and everything else a calculation
reads, never the name, description or tags — and, for each group you
tick, keeps one case and merges the others into it: the others leave the
weather case file, and **everything that named them names the kept case
instead**. One change, undone as one. Use it after joining projects or
generating cases from a design code, when the same weather came in under
two names.

![The Merge duplicate weather cases window: its Merge duplicate weather cases: user guide button, the grey sentence on what a merge does, one group ticked "keep everyday" with "merges "everyday (copy)"", and Merge at the bottom](../images/settings/merge-cases-1.png)

*One group found: the everyday case and a copy of it under another name
(the picture's own copy, made for it).*

| Control | Unit | Default | Allowed | What it does | Theory |
|---|---|---|---|---|---|
| **Merge duplicate weather cases: user guide ↗** | | | | Opens this section. | |
| tick (per group) | | ticked | | The group is merged on **Merge**; unticked, it is left as it is. | — |
| **keep** (per group) | a case of the group | its first case in the project's order | the group's cases | The case that stays; the others (*merges "…"*) are merged into it. | — |
| **Merge** | | | | Merges the ticked groups: one command. The window then says what was merged and which other files were changed, and finds the groups again. Greyed when no group is ticked or the project is read-only. | — |

**The same weather** ([`same_physics`](../theory/sagtension.md#weather-cases-in-the-calculations)):
the same wire temperature; ice the same — none on both, or the same
thickness (or load per metre) and density; the same wind pressure; when
there is wind, the same side, the same direction and the same air
density factor; the same ambient temperature. Numbers within a tiny
tolerance count as equal.

**Never offered:** two cases of the same weather whose **wind comes from
different directions**. Two winds are two load cases, not one (decided
2026-11-15): the window lists them in grey under *Not offered — …*, each
with its direction, so it is clear why they stay apart. A case without
a direction of its own counts as across the line, from the side a check
asks for.

**What follows the merge** — the name of each case merged away becomes
the kept case's name, each name once in a list:

- the project's **rule files** (every key that names cases: `cases` and
  `case_pairs`, an ice shedding rule's `bare`, a lightning rule's
  `shield_cases`, the `[vegetation]` and `[check]` tables' lists),
  **load cases** (`weather`), **galloping files** (`cases`) and **sheet
  templates** (`[cases]`); nothing else of a file changes (comments and
  order kept); a pattern with `*` or `?` is left as written;
- the **weather case groups** (Display weather cases);
- the line's **creep-stretch cases** ([Creep-Stretch](creep-and-bimetallic.md#creep-stretch));
- the **cases shown** and each section's **display cases**.

Not changed: the **saved performed checks** (records of a run as it was
made; reopened, one naming a merged case says it is not in the model)
and the plugins' own files. The weather case file must be the project's
own (one of its libraries): a file elsewhere is refused, saying to copy
it into the project first.

### What follows a new name

A weather case given another **name** in the Weather cases table (Project ›
Criteria, or the Library view) or on the Weather cases library page of a
project takes the same with it as a merge does (since 2026-12-24): the rule
files, load cases, galloping files, sheet templates, groups, creep-stretch
cases and shown cases above name it by its new name, one change with the
renaming. Before, a rule went on naming the old one, and was then no longer
checked in that case without a word.

A **pattern** is not changed. Where a rule is for `Wind*` and "Wind 300" becomes
"Storm 300", the rule no longer takes the case. The message after the change
says so (since 2026-12-25): **NOT CHECKED**, with each rule, galloping file and
sheet template whose pattern took the case and no longer does, and the pattern.
To have it checked, add the new name to the weather cases there, or give the
case a name the pattern takes. A pattern that takes the new name and did not
take the old one is said too: the case is then checked there as well. A list
that names the case besides its pattern follows the new name, and nothing is
said. A merge says the same of the cases it takes away. Load cases, groups of
cases and the creep-stretch cases name their cases one by one, without patterns.

A name no case has any more — a case deleted, or a file changed outside the
program — is said by every check whose rules name it, **NOT CHECKED** ([What
was not checked](terrain.md#what-was-not-checked)).

## Display weather cases

**What it does:** chooses the weather cases **drawn** in the 3D view,
the plan and the profile — the wires, strings and jumpers in each case
shown, side by side. **Display only, and yours**: no result, rule or
file changes; the first case shown is the one the views report, check
and click.

![The Display weather cases window: its Display weather cases: user guide button, "The same weather cases for every section" chosen with the example line's cases as ticks in a box (everyday ticked), All and None, then "Each section's own case (Sections table)" with its (?), the grey notes on the wind and on what is shown, Apply and Cancel](../images/settings/display-weather-cases-1.png)

*The window as it opens: the same cases for every section, the everyday
case ticked.*

| Control | Unit | Default | Allowed | What it does | Theory |
|---|---|---|---|---|---|
| **📌 Dock as a panel** (title bar) | | floating | | Makes the window a tab of the main window; **⬈ Float** a window again ([Tool windows as panels](desktop-app.md#menus-quick-bar-and-pages)). | — |
| **Display weather cases: user guide ↗** | | | | Opens this section. | |
| **The same weather cases for every section** | choice | chosen | | Every section drawn in the cases ticked below. The Sections table is not changed. | — |
| case ticks (in a box) | ticks | the cases shown now | the project's weather cases; none ticked: the first case | The cases drawn. Each named with its wind as shown (e.g. a case at an angle), its summary on hover. More cases: more drawn, and each needs its solve (done when first shown). With more than 2 000 sections worked on, a case is solved [where you look](working-on.md#on-a-large-line-where-you-look); a line in the window says how many sections are. | [Weather cases in the calculations](../theory/sagtension.md#weather-cases-in-the-calculations) |
| **All** / **None** | | | | Ticks every case, or none. | — |
| **Each section's own case (Sections table)** with its **(?)** | choice | | | Every section in **its own conditions** from the Sections table (its first display case, its display temperature — a display temperature alone is enough), **all in one solve** with the structures at the line's calculation level, solved once **Apply** shows it; a section without conditions of its own is drawn in the cases ticked above (the first one when none is). **On a long line the solve takes a while** (about a minute on a line of 589 sections): meanwhile its sections stay drawn in the cases shown before Apply, and its progress and its result show in the **status bar** and the 3D view, as the window closes on Apply ([When it is solved](calculation-level.md#the-case-each-sections-own-case-sections-table)). Below the choice, in grey, the state of that solve as it is: *not shown yet: Apply shows it…*, *being solved… 12 s (its sections drawn in "everyday" until each section's own case is solved)*, *not solved: …* with why, *solved in 1.2 s; 3 different case(s) over 9 sections* (and the sections not solved), or *solved before, out of date: solved again*. | [The case "Each section's own case"](calculation-level.md#the-case-each-sections-own-case-sections-table), [theory](../theory/structure-flexibility.md#each-section-in-its-own-case) |
| **Apply** (Enter) | | | | Draws the cases chosen and closes. | — |
| **Cancel** (Escape) | | | | Closes; nothing changes. | — |

**Each case is drawn as it is given.** A case with wind is drawn from
its own direction only — a case without a direction of its own from the
right (90°), one with its own direction (90°, 270° or any angle) as
given (**Decision (2026-12-15):** "the wind has an angle value and only
this case should be displayed. if i want both at once i would select
both wind cases with opposit angles at the same time."). **To see both
sides, tick both cases**: a wind and its mirror about the line (an angle
θ and 360° − θ; across, 90° and 270°) written as two cases and ticked
together are both drawn, each once. Where the wind comes from is counted
looking ahead along the line, clockwise: 0° from ahead, 90° from the
right, 180° from behind, 270° from the left ([Wind on the
line](../theory/wind.md#where-the-wind-comes-from)). The checks keep both
sides whatever is drawn (the danger trees, safety volumes and the
unequal wind check take a wind at an angle with its mirror; the
clearance windows their own *from* setting).

![Plan of a line with a wind from the right at 90° blowing the wire to the left, and its mirror from the left at 270° blowing it to the right; a wind at θ from ahead-right and its mirror at 360° − θ](../images/settings/display-mirror.svg)

*A wind and its mirror about the line: two cases; each is drawn when it is ticked, both when both are.*

The window is a panel: it can be docked like the other panels
(Properties, Measurements) and stays where you put it.
