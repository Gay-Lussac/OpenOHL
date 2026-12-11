# Situation plans

*Built, in active development (not approved yet).* **Plans & sheets ›
Situation plans…** in OHL-Design. This page explains the window: what the
drawing is for, how it is made, and every setting. The window's **How it
works: user guide ↗** button opens this page. What the plans share
(their own templates, the Name and Folder rows):
[Drawings › Plans](drawings.md#plans-route-plan-situation-plans-phase-plan).

## What it is for

**Which parcels does the line cross, and where exactly does each
structure stand?** The situation plans show a route in parts **north up**
at a large scale (1:500 to 1:2000, 1:1000 by default) over the cadastral
survey loaded as a drawing (its lines and texts: the parcels and their
numbers) and the orthophotos: the line's axis, its wires, every
structure numbered, the corridor, a north arrow, a scale bar and a
legend, in the frame and title block of their own sheet template. A plan
submission asks for them with the parcel boundaries up to 50 m either
side of the line ([theory › Scales](../theory/drawings.md#scales-and-what-a-submission-asks)).

## How it works, step by step

![The route walked from its start, each sheet north up taking as much of the route as fits in 90 % of its drawing area, the next sheet starting a tenth of that stretch back](../images/plans/route-plan-frames.svg)

1. **The route and its weather cases.** Each route chosen in **Route** is
   drawn as plans of its own, in its own files. The wires are drawn in the
   weather cases of the Profile sheets window (**Weather cases per
   circuit**, else the template's `[cases]`, else the case shown); a case
   not solved yet is solved while the window is open, and an **Export**
   asked meanwhile starts once it is.
2. **The paper.** Every sheet is the paper chosen, landscape (A3 by
   default); the template gives the frame, the title block and the room
   left for the map.
3. **The sheets along the route.** As for the [route
   plan](route-plan.md#4-the-sheets-along-the-route): the route walked
   from its start, each sheet taking as much of the axis as fits in 90 %
   of its drawing area, centred on it, the next starting a tenth of that
   stretch back (the sheets overlap), every sheet north up. At 1:1000 an
   A3 sheet holds less than 420 m by 297 m of ground (the paper's size,
   less the frame, the title block and the margin): a route of a few
   kilometres takes several sheets
   ([theory](../theory/drawings.md#route-plan-and-situation-plans-the-sheets-along-the-route)).
4. **What is drawn.** Bottom to top: the orthophotos (under a white
   veil), the project's drawings (their lines and texts, the parcel
   numbers), the corridor's edges, the axis, the wires, every structure
   numbered; the template's north arrow, scale bar, legend, revisions,
   notes and title block (sheet n/N, its first and last structure, the
   scale). The drawings are read within 1 km of the line in full detail
   (5 cm); the orthophotos at the template's background resolution.
5. **The files**, in the formats ticked, into the folder chosen.

## The window, setting by setting

![The Situation plans window on the example line: How it works: user guide, the template, every route, Paper A3, Scale 1:1000, Under it the project's drawings, orthophotos and the corridor ticked, the formats, Values of the template, the name and folder, Export](../images/plans/situation-plans-window.png)

*The window as it opens (the defaults).*

In the window's order. The template, its values and the **Name** are kept
in the project (per project line, `app.plan_sheets.situation.<line>`);
the other settings stay for the session.

| Setting | Unit, default, range | What it does, what changes in the drawing | Theory |
|---|---|---|---|
| **How it works: user guide ↗** | — | Opens this page. | — |
| **Template** | the Profile sheets window's template, the first time; then its own | The frame, title block, legend, north arrow, scale bar, pens and words of the situation plans; the list, **Load file…** and **Save as file…** as in [Profile sheets](profile-sheets.md#the-settings-grid). | — |
| **Route** | every route | *every route*, or one route: each route its own plans and files. | — |
| **Paper** | A3 (A0 to A4, landscape) | The paper of every sheet. A larger paper: more ground per sheet, fewer sheets. | — |
| **Scale** 1: | 1000 (500 to 2000, steps of 50) | The map's scale. A larger number: more ground per sheet, fewer sheets, smaller texts. The range is the situation plans' of the plan submission rules. | [Scales](../theory/drawings.md#scales-and-what-a-submission-asks), [Sheets](../theory/drawings.md#route-plan-and-situation-plans-the-sheets-along-the-route) |
| **Under it**: **the project's drawings** | on | The project's DXF drawings (the cadastral survey: Project › Terrain › Backgrounds) under the map, in the legend by name. Off: none. | — |
| **Under it**: **orthophotos** | on | The orthophotos under a white veil (SVG, PDF, PNG; DXF holds no images). Off: none. | — |
| **Under it**: **the corridor** | on | The corridor's edges, at the Profile sheets window's **corridor ±** when ticked, else the template's width, else its **Line width**. Off: none, unless a corridor width is given (then drawn anyway). | — |
| **Formats** | PDF | **SVG**, **DXF**, **PDF**, **PNG**. At least one, else *tick a format*. The PNG resolution is the Profile sheets window's **PNG** dpi. | [The files](#the-files) |
| **Values of the template (title block)** (folded) | the template's defaults | The title block's values (required ones marked `*`). | — |
| **Revisions (n)** (folded; with a revision table) | none | **Add a row**, **Add the last version commit**, × to delete. | — |
| **Name** | empty: *situation-plan, after the route* | The files' name in place of the application's; several routes: each route's id follows it. | — |
| **Folder** | the Profile sheets window's folder | **Choose…** the folder; none anywhere: *choose a folder*. | — |
| **Export** | — | Solves the cases it draws first, then writes the plans in the background with a progress window; greyed while an export runs; 30 minutes per route at most. | — |

## The files

For route `R`, in the folder chosen: `R-situation-plan.pdf` (a page per
sheet); SVG, DXF and PNG one file per sheet (`R-situation-plan-01.svg`
…). With a **Name** `N`: `N.pdf` for one route, `N-R.pdf` for each of
several. DXF (R12) holds no images.

## From the command line

`ohl drawing … --plans situation --situation-scale 1:1000` writes
`<route>-situation-plan` beside the profile sheets, on `--page`, else the
template's paper, else A3, with the sheets' template (`--sheet-template`);
the project's drawings and orthophotos are read when the line is a
project file that has them. There is no option to leave them or the
corridor out.

## What is not there yet

- Fixed papers only, landscape only (no automatic paper as the route
  plan's).
- The overlap (a tenth) and the margin (90 %) are fixed.
- The parcels are what the drawing loaded holds: no link to a cadastral
  service, no list of the parcels crossed.
- The station range of the Profile sheets window does not apply.

Nothing on the situation plans is computed: they draw the line as solved.
Nothing in them is a check, so there is nothing on or off the safe side.
