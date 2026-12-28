# Load cases of every structure by a design code

A design code asks for its own load cases on each structure, from the wires
at it. OHL-Structure makes and runs them for one structure at a time ([Load
cases by a design code](structure-made-cases.md)); this window of OHL-Design
does the same for every structure of the line in one table.

Project › Structures › **Load cases of every structure by a design code…**;
also a button of the [Design code window](design-codes.md#the-design-code-window).

Status: built, in active development (not approved yet).

![The table of an invented line with an invented design code: the head line with what is not checked, a row per structure with its kind, your confirmation, its load cases, the usage and what is left out](../images/line-made-cases.png)

## In five steps

1. The line needs the code's weather cases and load cases: Project ›
   Criteria › **Design code…** › Generate ([Design codes](design-codes.md)).
   Without them the window says which are missing, with a button to that
   window; nothing is made before.
2. Choose the design code. The window solves the line and asks the plugin
   what each structure is (seconds). Nothing is written.
3. Look at the kinds proposed, with the reason. Change the wrong ones and
   **confirm** each. The program never confirms one.
4. **Create** writes the load cases of the confirmed structures.
5. **Run** checks them. It never starts by itself.

## The controls

| Control | What it does |
|---|---|
| **1 Design code** | The plugin; at first the one of the Design code window. The line below it names its code and version. |
| **Design code…** | Opens the Design code window. |
| **2 Structures** | The structures in the table: those of the routes worked on ([Working on…](working-on.md)), else the whole line, or those ticked here. |
| **Read again** | Shown when the line, a structure file or the choice above changed: solves the line and asks the plugin again. What you confirmed stays where it still holds. Until then no usage in the table counts, and nothing is created or run. |
| **Show**, **Search** | Which rows are shown: every structure, not confirmed, over 100 %, not all checked, load cases of an older line; those with a text in the structure, type or load case. A click on a header sorts by it. |
| **Pick those shown**, **Pick none** | The ticks at the left of the rows, for the three buttons beside them. They confirm nothing. |
| **Kind of the n picked…** | Gives the rows picked another kind (not confirmed yet). |
| **Confirm the n picked**, **Take it back** | Confirms the kind shown in every row picked, or takes the confirmations back. |
| **Create (n)** | Writes the load cases of the n confirmed structures that do not have them, or have older ones. In a project one **Undo** takes them all back. |
| **Run (n)** | Checks the n confirmed structures with their load cases. The time and memory beside it are measured on the first load cases of one structure of each kind of body. |
| **Stop** | Ends the run: what is done stays, the others are not run. |
| **Report…** | The whole table (not only the rows shown) as a printable page or CSV, in the window [Reports](reports.md#load-cases-by-a-design-code). |

## The columns

| Column | What it says |
|---|---|
| **Structure**, **Type** | As in the line. A click selects the structure in every view; a double-click opens it in OHL-Structure with its loads. |
| **Kind** | What the structure is for the code. "(yours)": not the one proposed. |
| **Why** | The plugin's reason; or why a confirmation is gone. |
| **Confirmed** | Yours alone. |
| **Load cases** | How many the code asks for; "not created"; "12 → 14, made for an older line": 12 are kept, the code asks for 14 now. |
| **Usage** | The largest over its load cases. Plain only when everything of the structure is checked and within its capacity. |
| **Not checked** | What is left out, what is **NOT ON THE SAFE SIDE** first. The row clicked is shown in full below the table. |
| **Governing load case** | Where the largest usage is: the load case, its clause, the member, joint or part of the pole. |

## When a confirmation is gone

A confirmation is for the kind the plugin proposed and for the wires that hung
there then. It is gone, and the row says what was and what is now, when

- the plugin proposes another kind than at the confirmation;
- the counts changed that the cases rest on: structures the wires go to,
  systems, conductors, subconductors, earth wires at the top or lower down.

A kind you chose yourself stays as long as the proposal does. Another span,
sag or tension does not take the confirmation away: the load cases are then
"made for an older line", and **Create** makes them again.

OHL-Structure and the foundation's report say it too where they use such load
cases (**NOT ON THE SAFE SIDE**, with the same reason): the cases can be run
there, but no result of them is a plain pass before they are created again.

Load cases made before 2026-12-23 do not say what was proposed. They count as
confirmed when the plugin proposes the same kind now, else not.

## The head line

It counts every structure of the table: "Of 72 structures: 3 not confirmed, 1
without a body to check: NOT ALL CHECKED". A structure counts as checked only
when it is confirmed, has the load cases of the line of now, was run, and
nothing was left out. The largest usage is only shown with how many structures
it covers.

- **Without a body to check**: the structure file has no members with
  cross-sections and no pole (level 1 or 2). Its load cases can be made; its
  strength is not checked.
- **Failed**: the plugin or the solve gave an error. The row says it; the
  others go on, and no older usage stays.
- A wire the line did not solve is named in the row: its forces are left out,
  **NOT ON THE SAFE SIDE**.
- A wire the structure type has no point for (an earth wire added in the line
  only): its forces are left out, NOT ALL CHECKED. Give the type the point and
  a string.

## On the command line

The same table without a window, for a line file or a project; the program
`ohl-structure-report` must be beside `ohl`:

```
ohl structure made-cases LINE --plugin PLUGIN_FOLDER --propose kinds.toml
#   look at kinds.toml, change the wrong kinds, set confirmed = true
ohl structure made-cases LINE --plugin PLUGIN_FOLDER --confirm kinds.toml --user NAME \
    --run --csv table.csv --report report.html
```

| Option | What it does |
|---|---|
| (none) | Prints the table: nothing is written, nothing run. |
| `--plugin DIR` | The design code's plugin (its folder). |
| `--propose FILE` | Writes the list of kinds to confirm: each structure with the kind proposed and why. `confirmed = true` stands only where you confirmed before and it still holds. |
| `--confirm FILE` | Reads that list back and creates the load cases of the structures with `confirmed = true`: in a project as one step (one **Undo**; needs `--user`), for a line file beside the structure files. No option confirms without a list. |
| `--run` | Checks the confirmed structures. The time and memory estimated are said first. |
| `--csv FILE`, `--report FILE` | Write the table and the printable page. |
| `--structure ID` | Only this structure (may be given several times). |
| `--weather FILE`, `--load-cases FILE` | The weather cases and load cases; without them the project's own, or the only such file beside the line. |
| `--local` | With the structures' local conditions, as ticked in Checks › Structure loads. Without it they are left out; the output says which. |
| `--sections DIR` | The cross-sections (default: the project's own, else the folder `Sections` beside the line). |
| `--json` | The answer as JSON ([format](../development/data-model.md#load-cases-by-a-design-code-kinds-request-and-reply)). |

The list keeps what the plugin had proposed and which wires hung there when it
was written. When either is different at `--confirm`, that structure is not
confirmed, [as in the window](#when-a-confirmation-is-gone).

The exit status is 0 when it went through, 1 when it did not, and with
`--run` 2 unless every structure is confirmed, checked in full and within its
capacity.

## One set of files for both applications

The load cases are the files OHL-Structure makes, beside the structure file
(`<structure file>.<place>.made-cases.toml`), the same to the last digit, and
the results of a run are those of its Results › Run. Building stages, groups
of cases switched off and reliefs the code allows are entered there for one
structure, with whether the strings of wires not strung yet
[hang already](structure-made-cases.md#are-the-strings-hung-already); the table
shows them under the row and keeps them. A structure
open in OHL-Structure takes over what is created here.

How the forces are worked out: [theory](../theory/structure-loads.md#load-cases-a-design-code-makes-for-each-structure).

The usages are not kept in the project. Checks › Structure loads does not
take these load cases; its results say so.

See also: [Load cases by a design code](structure-made-cases.md), [Design
codes](design-codes.md), [Load cases to the
structures](load-cases-to-structures.md), [Structure
loads](structure-loads-window.md).
