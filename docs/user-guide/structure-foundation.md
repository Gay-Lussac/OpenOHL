# Foundation

Calculates the foundation the open structure stands on under its load cases,
shows it in 3D and has a design code check it. OHL-Structure › **Foundation** ›
Foundation.

Status: built, in active development (not approved yet).

![An invented pylon on four footings with an invented design code: the files picked, the outcome with what is not judged and what is not on the safe side, the table of verdicts, and the footings in 3D with the picked one marked](../images/structure-foundation.png)

## In five steps

1. Open the structure. For the loads of its place in a line open it from
   OHL-Design (**Open in OHL-Structure…**) and make its load cases with **Load cases…**
   ([Load cases by a design code](structure-made-cases.md)).
2. Pick the **Foundation** (`.ohlfo`). It appears in the 3D view under the feet.
   Where the line says what the structure stands on, it and the ground
   [are picked already](#what-the-line-says).
3. Pick the **Ground** (`.ohlgr`). Examples of both are in
   `examples/foundations`; **New…** makes one of your own
   ([below](#make-or-edit-a-foundation)).
4. Choose the design code under **Check by**.
5. Press **Run**. It never starts by itself.

The panel has three pages, **Calculation**, **Measures** (of the foundation)
and **Ground layers**, and a button for the [**Section**](#the-section). A star
before a page's name: changes not saved.

## The controls

| Control | What it does |
|---|---|
| **Structure** | The structure open and, from the line, its place. |
| **Foundation**, **Ground** | The files to pick from: beside the structure, in `Foundations` or `Grounds` there or one folder up, and in the last folders picked from. **Other file…** takes one from anywhere. A file saved again is read again by itself. **New…** makes one without a value, **Edit** opens its page. |
| **Loads** | How many load cases load the foundation, and whose. **Load cases…** opens the place where they are made. |
| **Check by** | The design code: every plugin with a foundation check. It is looked for in `Plugins` beside the foundation, then beside the structure, then among the plugins installed. *None: calculate only* gives the calculation without a verdict. |
| **Run** | Solves the structure, calculates the foundation and has the plugin judge it. Greyed: the reason stands beside it. With changes not saved it runs on what stands in the panel, and [says so](#saving). |
| The time beside Run | An estimate from the members and load cases, set right by the last longer runs on this computer. The first run after the program starts takes about half a second more: the plugins' code is made ready. Measured: 0.3 s for a pylon of 312 members under 100 load cases, 0.4 s with its footings tied by beams and checked. |
| **Stop** | Ends the run. Nothing of it is kept. |
| **Report…** | The calculation and the check with every value, as a page to print: the one `ohl-foundation calculate -r` writes. |

## What the line says

Opened from OHL-Design, the structure may bring along
[what it stands on](tools-structures.md#foundation-and-ground). The panel then picks both
files by itself and says so under each box.

![The panel of an invented structure opened from its line: the foundation and the ground as the line says, the ground taken 50 m away and not confirmed for this structure](../images/structure-foundation-of-line.png)

| Under the box | What it means |
|---|---|
| *As the line says* | It is the line's. Under the ground also how far from the structure it was taken, and whether it is confirmed for this structure. Confirm it in OHL-Design. |
| *Not the line's: there it is …* | You picked another one here. It stays, on this computer only. **Take the line's** goes back. |
| *The line: no file …*, *The line: 2 files …* | No file beside the structure says that id, or more than one does. None is picked. |

Nothing picked here goes into the line: change it in OHL-Design. For a structure the
line says nothing of, what was picked is kept on this computer, for this structure at
this place.

## The answer

| Line | What it says |
|---|---|
| **The outcome** | The design code's: **KEPT, every clause judged**, **NOT KEPT**, or **NOT JUDGED: something is open, no pass**. Without a design code: **Calculated, not checked**. |
| **Not judged: n** | What the design code asks for and nobody has answered, one line each; the whole text on hover and below the table. Each one makes the outcome *NOT JUDGED*. |
| **NOT ON THE SAFE SIDE: n** | What makes the answer too favourable, and what makes it safe. |
| **Typical, assumed or not given, to be confirmed on site: n** | The values of the ground and the fill the site has still to confirm, and those nobody gave. |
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

## Make or edit a foundation

**New…** beside **Foundation** asks for the shape: a pole in the ground, a block,
a pad under each leg, pads tied by beams, pads on micropiles, a slab under all
legs, a closed frame of beams on the ground. Its page **Measures** opens. **Edit**
opens it for a foundation picked.

![A new foundation of invented measures being typed in: the measures with their units on the left, the values of the fill marked as assumed and to be confirmed, the four pads in the 3D view](../images/structure-foundation-edit.png)

A new foundation is **empty**. No measure is proposed: what is needed says
*needed* in its field and is listed at the top, and a field that can stay empty
says what is taken then (*0 m*, *not given*, *the structure's*).

| Control | What it does |
|---|---|
| A field | Its (?) says what it is. A number alone takes the unit that stood there, else the usual one: `2.4`, `2.4 m` and `2400 mm` all read. |
| **square / round**, **rectangular / round** | Which measures are asked for. The other one's go; Undo brings them back. |
| **Add: …**, **Remove** | A part that can be left out: beams between the footings, the hole for a pole, the fill of the pit, a casing, a load test, the concrete. |
| **Add a row**, **Copy the row**, **Remove the row**, **Up**, **Down** | The rows of micropiles, and the depths of a pole's stiffness. |

The 3D view and the Section follow while you type. **What cannot be is said at
its field** as it is typed, in red, and at the top: a pad higher than it lies
deep, a bond longer than its pile. The 3D view then shows the foundation as it
was before. What only shows under this structure (beams between four feet under a pole) is
said too, before Run.

## Make or edit a ground

**New…** beside **Ground** starts one with a single layer and no value; **Edit**
opens the page **Ground layers** for a ground picked.

![An invented ground of soft clay over gravel: its fields, the water and the table of layers on the left, the Section with both layers, the water and a footing on micropiles on the right](../images/structure-foundation-section.png)

| Control | What it does |
|---|---|
| **Values from**, **Document** | Where the values come from: a test, a ground report, records, a map or another place, a typical value, assumed. It holds for every value without an origin of its own. |
| The two boxes beside a value | An origin and a document of its own. |
| **Groundwater** | **found**: the depth of its highest level. **none found**: how deep it was looked for. Without it the water is taken at the surface, on the safe side. |
| **Layers** | The table shows every value with its origin; a click on a layer opens it below. **Add a layer** puts an empty one below it. |

A value from a map, a typical one or an assumed one is **to be confirmed** at
the site: it is orange with these words here, in the Section and in every
result. A value not given is missing, not zero: a method that needs it is not
calculated and names it. [Every field](foundations.md#the-ground-ohlgr).

## The Section

**Section** opens a cut through the foundation as a tab beside the 3D view,
drawn to scale from the two files alone; nothing is calculated for it.

| Control | What it does |
|---|---|
| **Across the line**, **Along the line** | The direction of the cut. |
| **Foot** | The foot it goes through. |
| **All feet in the cut** | The whole width, not that one foot. |

- **The layers** have a number and a pattern each, so they are told apart
  without colour. The pattern says nothing of the kind of ground. Their values
  with the origins stand on the right; in a narrow tab only the numbers are drawn.
- **The water** is a line with a triangle. A broken line: none was found down
  to there. Not given: it says that the surface is taken.
- **Not counted** and **may be dug away** are broken lines at their depths.
- **Concrete** is grey, its width and height written in it where there is room.
  Piles that stand before or behind the cut, as raked ones do, have a broken
  outline.
- The ground is drawn level even where the file gives it a slope; a line says so.

## Saving

Nothing is written into a file before you save.

| Control | What it does |
|---|---|
| **Save** (⌘S, Ctrl+S on the page) | Writes the changes into the file. A new one asks for its file. Greyed while a field does not read. |
| **Save as…** (Shift+⌘S on the page) | Writes another file, which is picked from then on. |
| **Undo**, **Redo** (⌘Z, Shift+⌘Z on the page) | One step per field typed in, also after saving. |

- **All else in the file stays** as it was, byte for byte: comments, line ends,
  the order. A key the program does not know stays too, but the calculation does
  not take a file with one, and the page says which.
- **A crash or a power cut while saving** leaves the file of before or the new one,
  never half of one. (Where its folder takes no new file it is written directly,
  without this.)
- **An incomplete file can be saved** and finished later. The calculation does
  not take it before.
- **Others use this file**: where the same file was picked for other structures
  on this computer, the page names them and Save asks: **Save for all** or
  **Save as…**. Picks made on other computers are not known.
- **The file changed**: where another program wrote the file meanwhile, it is
  never overwritten unasked. **Take the file's** reads it (Undo brings yours
  back), **Overwrite** writes yours over it, **Save as…** keeps both.
- **Changes not saved** are asked about when another file is picked, and when
  the window closes. The structure is not closed over them.
- **Run on changes not saved** is allowed, so that a foundation can be tried
  before it is written over one that others use. It is said beside Run, under
  the outcome and at the head of the report. Saved, the answer still holds and
  says it no more.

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
- A run changes neither the structure nor the files picked.
