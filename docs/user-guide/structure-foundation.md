# Foundation

Calculates the foundation the open structure stands on under its load cases,
shows it in 3D and has a design code check it. OHL-Structure › **Foundation** ›
Foundation.

Status: built, in active development (not approved yet).

![An invented pylon on four footings with an invented design code: the files picked, the outcome with what is not judged and what is not on the safe side, the table of verdicts, and the footings in 3D with the picked one marked](../images/structure-foundation.png)

## In five steps

1. Open the structure. For the loads of its place in a line open it from
   OHL-Design (**Edit…**) and make its load cases with **Load cases…**
   ([Load cases by a design code](structure-made-cases.md)).
2. Pick the **Foundation** (`.ohlfo`). It appears in the 3D view under the feet.
3. Pick the **Ground** (`.ohlgr`). Both are text files, written by hand for now
   ([their fields](foundations.md)); examples are in `examples/foundations`.
4. Choose the design code under **Check by**.
5. Press **Run**. It never starts by itself.

## The controls

| Control | What it does |
|---|---|
| **Structure** | The structure open and, from the line, its place. |
| **Foundation**, **Ground** | The files to pick from: beside the structure, in `Foundations` or `Grounds` there or one folder up, and in the last folders picked from. **Other file…** takes one from anywhere. A file saved again is read again by itself. |
| **Loads** | How many load cases load the foundation, and whose. **Load cases…** opens the place where they are made. |
| **Check by** | The design code: every plugin with a foundation check. It is looked for in `Plugins` beside the foundation, then beside the structure, then among the plugins installed. *None: calculate only* gives the calculation without a verdict. |
| **Run** | Solves the structure, calculates the foundation and has the plugin judge it. Greyed: the reason stands beside it. |
| The time beside Run | An estimate from the members and load cases, set right by the last longer runs on this computer. The first run after the program starts takes about half a second more: the plugins' code is made ready. Measured: 0.3 s for a pylon of 312 members under 100 load cases, 0.4 s with its footings tied by beams and checked. |
| **Stop** | Ends the run. Nothing of it is kept. |
| **Report…** | The calculation and the check with every value, as a page to print: the one `ohl-foundation calculate -r` writes. |

What was picked is kept on this computer for this structure at this place. It
is not in the project and not in the structure file yet.

## The answer

| Line | What it says |
|---|---|
| **The outcome** | The design code's: **KEPT, every clause judged**, **NOT KEPT**, or **NOT JUDGED: something is open, no pass**. Without a design code: **Calculated, not checked**. |
| **Not judged: n** | What the design code asks for and nobody has answered, one line each; the whole text on hover and below the table. Each one makes the outcome *NOT JUDGED*. |
| **NOT ON THE SAFE SIDE: n** | What makes the answer too favourable, and what makes it safe. |
| **Its parameters** | The parameter file the plugin read (`Plugins/<plugin>.toml`). |

These stand above the table and never scroll away.

**The table** has a row per verdict, the worst first: not kept, then not judged,
then by usage. A click marks the place in the 3D view, draws the loads of the
row's load case there (the largest 3 m long; a pull points up) and shows how it was worked out
below the table. Without a design code a row is a foot with the method that
governs it: *demand / resistance* without any factor, which is no verdict.

**The calculation in short** lists every method, as the command line prints it.

**Out of date.** When the structure, its loads, a file picked, the design code
or its parameters change, the answer turns grey: its outcome and verdicts are
gone and no report is written until you press **Run** again.

## In the 3D view

The foundation is drawn while the Foundation menu is the one worked in: blocks, pads,
chimneys, beams, slab, piles, a pole's end with its fill, all from the measures in the
file. The brown line is the surface of the ground, the blue one the groundwater
where its depth was given. The ground is drawn level even where the file gives
it a slope. Beams and a slab need four feet on the corners of a rectangle; else
they are left out here and the run says why it refuses them.

![An invented pole in the ground: the hole's fill round it, the brown line of the surface, the blue one of the groundwater](../images/structure-foundation-pole.png)

## Good to know

- **Which load cases.** With load cases made by a design code only those load
  the foundation, without the code's own factor ([why](foundations.md#load-cases-made-by-a-design-code)).
  Others in the load table and values typed by hand do not, and a line says so.
- **The extension** is the one the 3D view shows, as for FE results.
- **One type of foundation** stands under all feet. Another one per leg is not
  built.
- **The structure is solved on feet that do not move**: NOT ON THE SAFE SIDE for
  a structure that leans on soft ground, said in every answer.
- Nothing here changes the structure or the files picked, so there is nothing to
  undo.
