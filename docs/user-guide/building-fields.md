# Buildings (fields)

*Built, in active development (not approved yet).* **Checks › Electrical
› Buildings (fields)…** in OHL-Design: finds the buildings near the line
by a plugin and **sets up the field windows** with their cuts and places
of sensitive use; the fields are computed there, not in this window. This
page explains the window setting by setting; its **Buildings (fields):
user guide ↗** opens it.

## What it answers

**Where are the buildings near the line, and where must the fields be
computed at them?** A plugin with field presets — the example
[building-cuts plugin](analyses.md#building-cuts), or your own — reads
the point cloud's building and ground classes and the survey file's codes
near the line, and the line solved in the weather case; it gives each
building's outline, the cuts across the line at it and the places of
sensitive use (points by floor). **Set up the field tools** hands them to
the [Magnetic field](magnetic-field.md) and
[Electric field](electric-field.md) windows, which run them with their
own currents, voltages and settings.

![A plan of the line's centre line with three buildings A, B and C beside it: a cut across the line at each building and the places of sensitive use on their sides facing the line](../images/analyses/building-cuts.svg)

*What the plugin gives: an outline per building, the cuts across the line
at it, the places of sensitive use.*

![The Buildings (fields) window, Setup tab on the synthetic line with a small point cloud and a test plugin: 1 What it does, 2 Scope with the weather case, 3 Survey data with the point cloud's classes and their buildings and ground ticks, 4 Presets with the plugin, preset, parameters and field plan, the Run footer](../images/analyses/building-fields-setup.png)

*The window as it opens (Setup tab), on the synthetic example line with
a small point cloud of ground and vegetation, and a test plugin with
field presets (`plugins/tests/field-presets`, one invented building).*

**What it needs:** at least one weather case, a plugin with field presets
in use (File › Plugins › Plugin manager…; without one Run is greyed and
says so), and a point cloud with building and ground classes or a survey
file with codes (without a point cloud the survey codes alone give the
buildings, said).

## The window, setting by setting

The window's setup is kept in the project for the branch worked
on.

### 1 What it does

The question in short, the longer text in its **(?)**. **Buildings
(fields): user guide ↗** opens this page.

### 2 Scope

| Setting | Default | Range | What it does — what changes in the result |
|---|---|---|---|
| **The whole line; weather case** | the first case | the project's cases | the case the wires hang in for the plugin, when the field plan names none: lower wires, other governing cuts (the cut at a phase conductor's closest point to a building). Handed to the field windows with the cuts |

### 3 Survey data

| Setting | Default | What it does — what changes in the result |
|---|---|---|
| the **point cloud's classes** — each with a **buildings** and a **ground** tick | the classes of the plugin's roles (its manifest: e.g. the scheme's building and ground classes; the class scheme the project uses, also where it is not the point cloud's own) until you tick | the points the plugin builds the outlines from (buildings) and takes their ground heights from (ground). The classes are those in the cloud (hover: the count), else the class scheme's. A class ticked wrongly (vegetation as buildings) gives false buildings |
| **The plugin's classes** | shown once a tick changed | back to the classes of the plugin's roles |
| the **survey file's codes** — each with a **buildings** and a **ground** tick | none | the survey points (its `code` column) handed to the plugin as buildings or ground (its `building_codes`, `ground_codes`): a surveyed outline per breakline id. *No survey file: no survey codes* when the project has none |

Without a point cloud a warning says the buildings come from the survey
codes only.

### 4 Presets

| Setting | Default | What it does — what changes in the result |
|---|---|---|
| **Plugin** | the first plugin with field presets in use | the plugin that finds the buildings |
| **preset** | empty: its first | the plugin's preset by name (the building-cuts plugin: `buildings` — the cuts and the places — or `places`, the places alone, quicker) |
| **Parameters** (folded open) | the plugin's template | the plugin's own parameters as a form made from its template: each key with its value, the comment above it as its help, a key left out by default with a box to set it (the building-cuts plugin's: [its parameters](analyses.md#building-cuts) — cell, gap, minimum area, heights, cut sizes) |
| **Reset to the plugin's** | shown once a parameter changed | back to the plugin's template |
| **Field plan** | none (the plugin's own drawing) | a [field plan template](analyses.md#field-plan-templates) of the project (library kind `field-plans`): its limits and weather case go to the field windows |
| **New** | — | opens a field plan template (every key with its default) in the window: **file** (its name, ending `.ohlfp`), the text checked as you type, **Save into the project** (greyed while it has an error; [asked first](library-editors.md#the-name-is-taken) where another plan has that name), **Close** |
| **Edit** | shown with a plan chosen | opens the chosen plan's text the same way |

Under the field plan, a line saying what it holds (its limits and case).

### The footer

The line saying what a run will do (*find the buildings by the plugin…;
no field is computed here*), **Run** and **Stop**
([The Run footer](desktop-app.md#check-windows-the-run-footer)).

## The results

![The Buildings (fields) window, Results tab after a run: the count of buildings, cuts and places in plain colour, as nothing is compared with a limit, Set up the field tools, the notes folded, the table of buildings with area, ground, height, cuts and places](../images/analyses/building-fields-results.png)

*The Results tab after a run with the field-presets test plugin.*

Above the table: how many buildings were found near the line in the
case, with their cuts and places and the preset, and how many notes NOT
ON THE SAFE SIDE there are; **Set up the field
tools** — hands the preset's cuts and places to the Magnetic field and
Electric field windows (with the field plan's limits and weather case)
and opens them, where they show on the *Buildings* row (**Clear** removes
them); with several presets a **preset** menu to choose the one shown and
handed over; the **notes** folded (what the plugin read, assumed and
found). Then the table (the shared one:
[The results table everywhere](desktop-app.md#the-results-table-everywhere)):

| Column | Unit | What it is |
|---|---|---|
| **Building** | — | its id (`B007`) |
| **Area [m²]** | m² | its footprint's area |
| **Ground [m]** | m | the elevation of its ground |
| **Height [m]** | m | top minus ground |
| **Cuts** | — | the cuts across the line at it |
| **Places** | — | its places of sensitive use |

**Export CSV…** writes the rows (`building-fields-buildings.csv`). The
results are marked *out of date* when the line or the points change
([Results out of date](desktop-app.md#results-out-of-date)).

## What is assumed

What the plugin assumes is its own (the building-cuts plugin's:
[its rules](analyses.md#building-cuts), e.g. **conservative**: the top
floor's place may lie above the eaves). The fields at the cuts and places
and their safe-side marks are the field windows':
[Magnetic field › What is conservative and what is not](magnetic-field.md#what-is-conservative-and-what-is-not),
[theory › Magnetic field](../theory/magnetic-field.md#cuts-volumes-and-what-they-are-drawn-with),
[theory › Electric field](../theory/electric-field.md#where-profiles-cuts-and-volumes).

A wire without a solution in the weather case is said **NOT ON THE SAFE
SIDE** above the buildings found, as in the field windows: the places were
then looked for without it.

## Without the window

The plugin's own report (tables, drawings, plan files) is written by
`ohl electrical fields --preset-plugin DIR` ([Both fields in one
run](analyses.md#both-fields)); this window does not write it.
