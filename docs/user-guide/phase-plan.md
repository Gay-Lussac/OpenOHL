# Phase plan

*Built, in active development (not approved yet).* **Plans & sheets ›
Phase plan…** in OHL-Design. This page explains the window: what the
drawing is for, how it is made, and every setting. The window's **How it
works: user guide ↗** button opens this page. What the plans share
(their own templates, the Name and Folder rows):
[Drawings › Plans](drawings.md#plans-route-plan-situation-plans-phase-plan).

## What it is for

**Which phase hangs where, structure by structure, and where do the
phases change places?** The phase plan is a schematic of the line's
wires: every wire a **track** along the page at its place across the
line, in its wire's colour as the line draws it (its circuit's colour)
and its circuit's dashes; a **column** per run of structures with the
same arrangement; the tracks crossing where the phases change places; a
circuit leaving or joining the line turning away with an arrow and its
name; at the line's ends each track ending in an arrow with its phase,
its circuit's name and its conductors (phases × subconductors × cable, as
its first section gives them). Under the tracks the **table of the
circuits** on the sheet: line type, name, conductors, and their electrical
systems' operator and number (Tables › Systems, columns `owner` and
`number`) when given. A plan submission asks for it for more complex
systems ([theory › Scales](../theory/drawings.md#scales-and-what-a-submission-asks)).
Nothing is typed twice: everything is taken from the line.

## How it works, step by step

![Three structures seen along the line; T1 and T2 with the same arrangement form one column, at T3 two phases change places: a new column and the tracks crossing](../images/plans/phase-plan-columns.svg)

1. **The structures and their wires.** At every structure on the line
   (not those beside it), in station order, the wires leaving it ahead
   in the weather case shown are taken, each placed where its strings
   hang on the structure (the top of its chain of strings, a V's arm),
   not by its clamp. Jumpers are not tracks.
2. **The arrangement.** For each wire its level (heights within 1 m one
   level, from the top), its place on the level from the left looking
   ahead, its circuit and phase. Structures of different sizes with the
   same arrangement are the same
   ([theory](../theory/drawings.md#the-phase-plan)).
3. **The columns.** A run of structures in a row with the same
   arrangement is one column, headed by its structure or "first–last",
   with the structure drawn schematically: the earth at its foot, an arm
   per level across the tracks, a dot where each wire hangs. A change
   (phases changing places, a circuit leaving or joining, another arm)
   starts the next column.
4. **The tracks** run between the columns from each wire's place in one
   to its place in the next: they cross where the phases change places.
   A sheet starts where the one before ended, its tracks entering at the
   places they left.
5. **The routes and alignments.** By default each route's alignment gets
   a phase plan of its own; **Alignments in one plan** draws several one
   after the other in the line's order, a structure ending one and
   starting the next drawn once.
6. **The files**, in the formats ticked, into the folder chosen.

The phase plan is a schematic in the case shown: it does not take the
Profile sheets window's weather cases and needs no case solved.

## The window, setting by setting

![The Phase plan window on the example line: How it works: user guide, the template, every route, Paper A3, the formats, Values of the template, Alignments in one plan with a plan of the whole line and its routes and alignments ticked, Add a plan of several, the name and folder, Export](../images/plans/phase-plan-window.png)

*The window with one plan of several alignments ("whole line").*

In the window's order. The template, its values, the **Name** and the
plans of several alignments are kept in the project (per project line,
`app.plan_sheets.phase.<line>` and `app.phase_plans.<line>`); the other
settings stay for the session. There is no **Scale** (a schematic) and
nothing **Under it**.

| Setting | Default | What it does, what changes in the drawing | Theory |
|---|---|---|---|
| **How it works: user guide ↗** | — | Opens this page. | — |
| **Template** | the Profile sheets window's template, the first time; then its own | The frame, title block, legend, pens and words of the phase plan; the list, **Load file…** and **Save as file…** as in [Profile sheets](profile-sheets.md#the-settings-grid). | — |
| **Route** | every route | *every route*, or one route (each of its alignments a plan of its own). With a plan of several alignments, every route is read. | — |
| **Paper** | A3 (A0 to A4, landscape) | The paper of every sheet. A larger paper: more columns per sheet, fewer sheets. | — |
| **Formats** | PDF | **SVG**, **DXF**, **PDF**, **PNG**. At least one, else *tick a format*. | [The files](#the-files) |
| **Values of the template (title block)** (folded) | the template's defaults | The title block's values (required ones marked `*`). | — |
| **Revisions (n)** (folded; with a revision table) | none | **Add a row**, **Add the last version commit**, × to delete. | — |
| **Alignments in one plan** | none | The plans of several routes and alignments (below). An alignment in no such plan gets its own. | [The phase plan](../theory/drawings.md#the-phase-plan) |
| **Plan** (name), **Remove** | *phase plan n* | The plan's name (its files' and title's); **Remove** deletes the plan. | — |
| a route's tick (bold) | off | Every alignment of the route in the plan, or none. | — |
| an alignment's tick | off | That alignment in the plan; drawn in the line's order. | — |
| **Add a plan of several** | — | A new plan, its alignments to tick. | — |
| **Name** | empty: *phase-plan, after the route or the plan* | The files' name in place of the application's; several plans: each one's own name follows it. | — |
| **Folder** | the Profile sheets window's folder | **Choose…** the folder; none anywhere: *choose a folder*. | — |
| **Export** | — | Writes the plans in the background with a progress window; greyed while an export runs; 30 minutes per route at most. | — |

## The files

For alignment (or route) `R`: `R-phase-plan.pdf` (a page per sheet), SVG,
DXF and PNG one file per sheet (`R-phase-plan-01.svg` …); a plan of
several alignments named `N`: `N-phase-plan…`. With a **Name**, as for
the [other plans](drawings.md#plans-route-plan-situation-plans-phase-plan).

## From the command line

`ohl drawing … --plans phase` writes `<route>-phase-plan` beside the
profile sheets, on `--page`, else the template's paper, else A3. The
plans of several alignments are not offered on the command line.

## What is not there yet

- The window's intro line still describes an earlier form of the plan
  (each structure's figure seen along the line, "arrangement unchanged"
  between); the drawing is the tracks and columns described here.
- Fixed papers only, landscape only.
- Jumpers are not drawn; a circuit's colour is the line's, not chosen
  here.

Nothing on the phase plan is computed: it draws the line as solved.
Nothing in it is a check, so there is nothing on or off the safe side.
