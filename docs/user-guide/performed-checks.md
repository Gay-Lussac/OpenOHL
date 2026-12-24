# Performed checks

*Built, in active development (not approved yet).* **Checks › Performed
checks…** in OHL-Design: the library of the check runs saved on the
project line you work on — what was checked, when, by whom, its status,
and whether the line has changed since. This page explains the window
control by control; its **Performed checks: user guide ↗** opens it.

## What it answers

**Which checks were run on this line, are they still valid, and who has
looked at them?** A check window that saves its runs (Vegetation, Safety
volumes, Distance between conductors, Ice shedding, Electric field,
Magnetic field) has a row **Save in the library of performed checks as**
— a name — and **Save in Performed checks** (a name already used: the
button turns to **Replace it**, a second click replaces the report). The
report keeps the check's parameters, its results and the state of the
line it was made on; this window lists them. A run that is out of date is
not saved (since 2026-12-24): run it again first.

![The Performed checks window with one saved ice shedding report selected: the explanation, the filter, check and status menus, Import…, the Selected row with Open, Export…, Delete…, its name, check, time, user, status menu, line state, result and note, the table below](../images/analyses/performed-checks-setup.png)

*The window with one saved report selected, on the synthetic example
line.*

**What it needs:** a project (reports are kept in it) and a designer's
rights on the line to save, change or delete a report.

## The window, control by control

The window floats first and docks with its 📌. From the top:

| Control | What it does |
|---|---|
| **Performed checks: user guide ↗** | opens this page |
| the line of explanation | the project line the reports belong to, kept with its branch |
| **filter** (text) | keeps the reports whose name, check, user, result or note hold the text |
| check menu (**every check**) | keeps one check's reports |
| status menu (**every status**) | keeps the reports of one status: *draft*, *checked*, *approved* |
| **Import…** | reads a report exported before (`.ohlcr`) onto this line; one of the same name: **Replace** or **Cancel** |

With a report clicked in the table, the **Selected:** row:

| Control | What it does |
|---|---|
| **Open** | shows the report in its check's window: its parameters and results (marked *out of date* when the line changed since) |
| **Export…** | writes it to a file (`<name>.ohlcr`) |
| **Delete…** | asks first (**Delete** or **Cancel**); it takes nothing else with it, undo brings it back |
| its name | double-click to rename (Enter or leaving the field keeps it) |
| its check | hover: the program and plugin that made it |
| its status menu | *draft* (as saved), *checked* (looked at), *approved* — one undoable change |
| the line | *line unchanged* in the success colour, or what changed since (*1 structure changed*) in the warning colour |
| its result | the check's summary |
| its note | double-click to write one (kept when the field is left) |

Without a selection a line says what clicking a report does; without any
report: *No check saved on this line yet*.

## The table

The shared results table
([The results table everywhere](desktop-app.md#the-results-table-everywhere)),
without a violations filter: **Search** in every cell, **Group by** check
or status; a row clicked selects the report.

| Column | What it is |
|---|---|
| **Name** | the report's name |
| **Check** | the check that made it |
| **When** | when it was saved |
| **By** | the user who saved it |
| **Status** | *draft*, *checked* or *approved* |
| **Line** | what changed on the line since the check ran (in the warning colour), or *line unchanged* |
| **Result** | the check's summary (e.g. pass or the worst failure) |
| **Note** | the note, *—* when none |

**Export CSV…** writes the rows shown (`performed-checks.csv`).

## How reports are kept

Reports are kept with the project line (its branch in
[Versions](versions.md)): a line made from another takes its reports;
commits, merges and bundles carry them; each change to a report is an
edit like any other (undo brings it back). The line's state is a
fingerprint of every object and project library file when the check ran:
the *Line* column compares it with the line now.
