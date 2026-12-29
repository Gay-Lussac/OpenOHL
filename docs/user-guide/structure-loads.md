# Loads (OHL-Structure)

The **Loads** menu of OHL-Structure: the structure's own load cases
(recipes) and the forces the line sends to a placed structure, evaluated
into one **load table** that FE results solve. Built, in active
development (not approved yet).

| Window or panel | Opened from | What it does | Its section |
|---|---|---|---|
| **Load case editor** | Loads › Load case editor | the structure's load cases: line forces × factors, its own weight, wind, ice, point loads | [below](#load-case-editor) |
| **Load table** | Loads › Load table | every case evaluated: the load at each point, member or joint, values typed over it | [below](#load-table) |
| **Line loads** | Loads › Line loads; the header's link | the line's forces at a placed structure, per point and case | [below](#line-loads) |
| **Store in the structure file** | Loads › Store the line's cases…; the Load table | the line's cases written into the file as cases of given values | [below](#store-in-the-structure-file) |
| **Take the line's load cases** | Loads menu (a command) | one load case per older line case, every factor 1 | [below](#take-the-lines-load-cases) |
| **Make the load cases** | Loads › Make the load cases… | the load cases a design code asks for at this place, from the wires at it | [Load cases by a design code](structure-made-cases.md) |
| **Load cases from a design code** | Loads › Load cases from a design code… | a design-code plugin's load cases taken as recipes | [below](#load-cases-from-a-design-code) |

The file format of the load cases (every field, with examples):
[Structure load cases](structure-load-cases.md). How a placed structure
gets the line's cases: [Started for a placed
structure](structure-app.md#started-for-a-placed-structure) and [How load
cases reach a structure](load-cases-to-structures.md). The theory: [Loads
on structures](../theory/structure-loads.md), [Load factors: on
components, not on actions](../theory/structures-fe.md#load-factors-on-components-not-on-actions),
[the member wind](../theory/structure-wind.md).

**The status block.** At the top of the Load case editor, the Load table
and Line loads, a block says in plain words what the line gave or why not
— the cases sent, the calculation level they were solved at, the
structure's groups, a case naming line forces the line does not send
(*NOT ON THE SAFE SIDE*: those rows have no value), a case **incomplete**
(a section or jumper at the structure did not solve in it) — each item
described in [Started for a placed
structure](structure-app.md#started-for-a-placed-structure). Opened on
its own, it reads *No line values (opened on its own)*.

**The case shown and the arrows** (above the Load case editor and the
Load table):

| Control | Unit, default, range | What it does |
|---|---|---|
| **Case:** | every case (default) or one case | the case shown in both panels and drawn in the 3D view |
| **Arrows** | on (default) | the loads of the case shown as arrows in the view (the 3D view), each ending at its point (a member's at its middle) |
| **m per kN** | m per kN; 0.5 (default); 0.01–5 (a logarithmic slider) | the arrows' length per kN; nothing in the results changes |

## Load case editor

![The Load case editor of the example tower started for a placed structure: the status block with its red line on a case the line does not send, the case shown and the arrows, the case buttons, the case's name, strength factor and description, the sentence of what it does, and its two collapsible parts](../images/structure-app/structure-load-case-editor.png)

The **Load case editor** edits the structure's `[[load_case]]` tables
([Structure load cases](structure-load-cases.md)): the cases on the left
(name, the first line of the description), the case chosen on the right.
A field is written when it is left (Enter, Tab or a click elsewhere),
each change one undo step; a value typed takes its unit or the one shown
(Pa, mm, kg/m³, N/m, kN). The file is raised to version 7 when a case has
the parts. When the cases do not read, the reason is shown in red.

**The case buttons**, in the window's order:

| Control | What it does |
|---|---|
| **+ Case** | a new load case, empty (one undo step) |
| **Duplicate** | a copy of the case chosen, to change (greyed: no case, or the cases do not read) |
| **🗑 Case** | deletes the case chosen (Undo takes it back) |
| **Mirror wind** | a copy with the wind from the other side: *left* and *right* swapped in its name, its line cases and its wind on the body (ahead and back stay); with loads across the line a window asks which turn with the wind; greyed when the case takes no line case, body wind or load with a side ([Convert and Mirror wind](structure-load-cases.md#convert-and-mirror-wind)) |
| **Copy, paste** | **Copy this case**, **Copy all cases**: to the clipboard, for another structure. **Paste cases** (or ⌘V): added to these, one undo step. None here is changed: the same case is not doubled, another of the same name stays and the pasted one is named *… (copy)*. A point or a line result a case names that is not here is marked missing in the load table |
| **Import recipes…** | takes the cases of a `.ohlslc` or CSV file: a case with the name of one in the structure replaces it, the others are added (one undo step) |
| **Export recipes…** | writes the cases as `.ohlslc`, or CSV (cases in the older form only; a case with the parts is refused there, said) |
| **Take the line's load cases as they are** | (while the structure has no case and the line sends older cases) [below](#take-the-lines-load-cases) |

**The case**, in the window's order:

| Control | Unit, default, range | What it does, what changes in the results |
|---|---|---|
| **Name** | text | unique; `model` is the name of the `[[load]]` tables' case. The case's name in the load table, the results and the report |
| **Strength factor** | a number; empty: 1 | the resistance factor φ of the case: every capacity × φ in the member, joint and pole checks of this case — a smaller φ, a larger usage ([Load factors](../theory/structures-fe.md#load-factors-on-components-not-on-actions)) |
| **Description** | text, several lines | what the case stands for; the first line names it in the case list and the report |
| *the sentence in a frame* | — | what the case does, in words, made from it (*storm — wind from the left: vertical × 1.35, transverse × 1.5, longitudinal × 1.0 at every point (without A3) · self weight × 1.35 · …*; [What the case does, in words](structure-load-cases.md#what-the-case-does-in-words)) |

**1. Line forces** (collapsible; one row per line case taken; [the
format](structure-load-cases.md#1-line-forces-load_caseline)):

| Column | Unit, default, range | What it does, what changes in the results |
|---|---|---|
| **Line result** | a line case of the list (or typed by name) | the line case whose forces at the attachment points are taken — its **unfactored** forces, as the line sends them (the structure's library cases, broken-wire cases too; each with its wind on hover). A name the line does not send gives rows without a value, said in the status block (*NOT ON THE SAFE SIDE*: those loads are missing) |
| **Vertical** | factor; default 1 | × the vertical forces (down): the rows *line* of the load table, and every member's force from them, scale with it |
| **Transverse** | factor; default 1 | × the transverse forces (to the right of the line) |
| **Longitudinal** | factor; default 1 | × the longitudinal forces (ahead) |
| **At** | empty (every point), or set numbers separated by `;`, ranges too (`1-6`) | the points of these sets only; with Back % / Ahead %, at a point holding several sets, only these sets' pulls are scaled ([Some sets of a shared point](structure-load-cases.md#some-sets-of-a-shared-point)) |
| **Back %** | % of the back spans' solved horizontal pull; empty: 100; 0 or more | 100: as solved; 0: none; 5: 5 % of it. The vertical load and the wind across the spans stay; the factors apply after. A load assumption, not an equilibrium state: the rows and the results say *NOT ON THE SAFE SIDE* (the real one-sided pull can be larger; the exact way is a line case solved with the one-sided condition). No extra solve time ([theory](../theory/structures-fe.md#a-share-of-the-spans-pull-a-load-assumption)) |
| **Ahead %** | % of the ahead spans' pull; empty: 100 | the same for the span after the point |
| **Points (n off)** | a tick per attachment point (its label, sets, phases); all ticked by default | a point unticked takes no line forces in this case (its rows go); the menu stays open on a tick |
| **🗑** | — | removes the row |
| **Add line forces** | — | a row more, of the first line case |

Without line cases the part says where they come from (the placed
structure's library cases: OHL-Design › Structures › Load cases per
group).

![The share of the spans' pull: at an attachment point, the back span's and the ahead span's horizontal pulls along each span; Back % and Ahead % scale each, the vertical load and the wind across stay](../images/structure-app/back-ahead-pull.svg)

**2. Loads on the structure itself** (collapsible; [the
format](structure-load-cases.md#2-loads-on-the-structure-itself-load_casestructure)),
each with its **Add** button and a line saying what it does and where it
lands in the load table:

| Control | Unit, default, range | What it does, what changes in the results |
|---|---|---|
| **Self weight** › **Factor** | a number; default 1 | each member's own weight × this factor, put on the members by the solve (not rows of the load table) |
| **Wind on the body** › **from ▾** | from the left, right, ahead, behind and the four between (drawing below; in the file a name or any angle) | the direction the wind comes from: the member wind of the line's own structure checks (faces, solidity, shielding: the cross-section library's wind factors) blows the other way; rows *wind* (wind 1, …), one per member ([Member force](../theory/structure-wind.md#member-force), [The wind's direction](../theory/structure-wind.md#the-winds-direction)) |
| **Wind on the body** › *pressure* **▾** | its own pressure (Pa, typed) or *the pressure of* a line case | the pressure q; with a line case, its structures' wind pressure (p_s γ_s; [theory](../theory/structures-fe.md#the-structures-wind-of-a-load-case)) — a line case the line does not send gives no wind, said |
| **Wind on the body** › **×** | factor; default 1 | × the pressure |
| **Add wind** | — | a wind from the left at the pressure of the first line case with wind (else 0 Pa, to type), factor 1 |
| **Ice and additional weight** › *kind* **▾** | thickness and density, or load per metre | a radial thickness all round each member's outline (its full perimeter, an angle's inside faces too: conservative) of a density, or a load per metre, down; rows *ice* (ice 1, …). With a wind on the body in the case, iced members are 2 t wider for it (conservative; [Ice on the structure](../theory/structure-wind.md#ice-on-the-structure)) |
| **Ice …** › *thickness*, *density* or *load* | mm (10 to start), kg/m³ (913 to start: glaze ice, the weather cases' density when none is given), N/m | the ice's size and weight; a density below 100 kg/m³ shows **low density** (its hover says why) and is said in the case's results ([below](#a-low-ice-density)) |
| **Ice …** › **on** | `all` or member ids (`;`) | the members iced |
| **Ice …** › **×** | factor; default 1 | × the weight |
| **Add ice** | — | ice of 10 mm of glaze ice (913 kg/m³) on every member, factor 1: type your thickness and density |
| **Point loads** › *value* | kN | a force of the case |
| **Point loads** › *direction* **▾** | x (right), y (ahead), z (up) and their opposites | its direction |
| **Point loads** › **at**, **sets** | `all`, point labels, or set numbers (ranges too: `1-6`) | the points it acts at: rows *point* (point 1, …), one per point |
| **Add point load** | — | a point load more |
| **🗑** | — | removes the row |

![The wind on the body: the eight directions it comes from, in the structure's axes — x to the right of the line, y ahead; 0° from the right, 90° from ahead, any angle in the file](../images/structure-app/body-wind-directions.svg)

**Loads in the older form** (only when the case has some): its
`line_case` and older `self_weight`, one row per load (`what`, `side`
and `direction` chosen from a list; a value takes its unit, `2 kN` or
`0.6 kPa`, a plain number is N or Pa; lists separated by `;`), **+
Load**, and **Convert** (the loads into the parts where that is exact;
the message says what stayed; [Loads in the older
form](structure-load-cases.md#loads-in-the-older-form)).

### A low ice density

**Decision (2026-12-08):** "go ahead with recommendations" (help review
question 36). **Add ice** and the switch to *thickness and density*
start at 913 kg/m³, the glaze ice the line's weather cases take when
they give no density (`ohl_weather::GLAZE_ICE_DENSITY`), so a case
added and not changed carries real ice. Before 2026-12-08 they started
at 1 kg/m³: a case left at it carried about a thousandth of the ice.
A file keeps the density it stores (nothing is changed when it is
read); a density below 100 kg/m³, far below any ice's, is said
**NOT ON THE SAFE SIDE** — next to the value in the editor (**low
density**), in each of the case's ice rows of the load table, and in the
notes of the FE results naming the case (*case "…", ice 1: NOT ON THE
SAFE SIDE: ice density 1 kg/m³, below 100 kg/m³ — …*). Type the ice's
density if that is not meant ([Ice on the structure](../theory/structure-wind.md#ice-on-the-structure)).

## Loads without a line

**Loads › Loads without a line…**, the button of the same name in the
[Design steps](structure-app.md#design-steps) and in an empty Load case
editor (since 2026-12-21; built, in active development, not approved yet):
the load cases of a structure that stands in no line yet, from the numbers
of the line to come or from forces you know. One table, a row per kind of
wire; the forces at each point are shown in the row as you type. **Add the
case** writes an ordinary load case, to be changed in the Load case editor,
and leaves the window open for the next one.

![Loads without a line for an invented structure with two circuits at a line angle of 4°: the case's name, wind and factors, a row for the six phases and one for the earth wire with weight, width, spans, tension and string, the forces at each point on the right, and the two cases it adds with their sums](../images/structure-app/structure-hand-loads.png)

**The program adds no wind, no ice and no factor of its own**: they are
those of the rules you design to. The results and the report say *Loads
typed by hand, not from a line* and name the cases. When the structure
stands in a line, open it from there: the line's own load cases take their
place.

**The case**, in the window's order:

| Control | Default | What it does |
|---|---|---|
| **Load case** | *Wind* | its name; a case of that name there is replaced, said |
| **Line angle** | 0° | the line's change of direction at the structure, positive to the right: the wires then pull to the right |
| **Wind on the wires** | 0 Pa | the pressure across the line on wires and strings, with the drag coefficient in it. 0: a case without wind |
| **Wind on the structure**: **as on the wires** | ticked | the pressure on the structure itself; unticked: its own. The shape's drag is worked out by the program ([theory](../theory/structure-wind.md)) |
| **Factor on the loads** | 1 | multiplies every force of the wires and the wind on the structure; 1 for loads that have their factors in them |
| **Factor on its own weight** | 1 | multiplies the structure's own weight |
| **Another case with the wind from the other side** | ticked | two cases, *…, from the left* and *…, from the right*: at an angle the wind adds to the wires' pull on one side and works against it on the other. Unticked with a wind: said **NOT ON THE SAFE SIDE** |

**A row per kind of wire** (at first one per kind of string the structure
has, with its weight and wind area):

| Column | What it is |
|---|---|
| **at** | the attachment points: set numbers (`1, 2`), a range (`1-6`) or the points' labels; every point named gets the row's forces. A point with a wire that no row names is listed in orange |
| **weight N/m** | weight per metre of the whole bundle, with its ice |
| **width mm** | what the wind blows on: the diameter with its ice, times the wires of the bundle |
| **wind span m** | half the span back and half the span ahead |
| **weight span m** | from the wire's lowest point back to its lowest point ahead; negative: it pulls up |
| **tension kN** | the horizontal tension of the whole bundle in this case |
| **pulls** | *both sides* (alike back and ahead: only the angle is left), *ahead only*, *back only* (a dead end, or a broken wire) |
| **string kN; m²** | the insulator string's weight, and its area in the wind |
| **each point: right; ahead; down kN** | what is written at each point, with the factor ([how it is worked out](../theory/structure-loads.md#loads-without-a-line)). The tick lets you type the forces themselves |
| **×**, **+ Wire** | removes the row; another one. A point named in two rows gets both |

A **broken wire** is a case of its own: the wire's point in a row alone,
pulling on one side only, the other points in the other rows.

Not in it: loads that turn a point (a fixed post insulator's moment), wind
along the line on the wires, and erection loads, unless typed as forces.

## Equipment fixed to the structure

**Loads › Equipment…** (since 2026-12-27; built, in active development, not
approved yet): what is fixed to a structure beside its insulator strings and
wires — a switch, an antenna, a platform, a cable end. Its weight, the wind on
it, and the ice and snow on it act in **every** load case: those built from the
line, those of this window's neighbours, and those of a design-code plugin.
You type the equipment once, in the structure; no load case has to be changed.

![The Equipment window over an invented lattice structure: a table with two pieces, each with its joint, weight, drag times area, box and what it lacks, and below it the form of the piece picked; in the 3D view behind it the two boxes at their joints](../images/structure-app/structure-equipment.png)

The table has a row per piece; click one to change it in the form below. Every
value typed is written at once and is one undo step. **+ Equipment** adds a
piece at the joint selected (else at the highest one; on a pole at its top),
**Duplicate** repeats the row, **Copy** and **Paste** take it to another
structure, **Delete** removes it. A joint deleted takes its equipment along;
the confirmation lists it.

| Value | What it is |
|---|---|
| **Name** | its name in the results |
| **Joint**, **Fix it to …** | the joint of a lattice it is fixed to; the button takes the joint selected in the 3D view. On a pole: leave it empty |
| **Middle [m]** | where its loads act: right of the line, ahead, up. Empty: in its joint. Away from the joint, the distance is a lever, and the moment goes into the joint too. On a pole it says where the piece is |
| **Box [m]** | the box it is, or that holds it: right × ahead × up. Drawn in 3D; ice settles on it; its sides are the wind areas where none is typed |
| **weight [kN]** | with its brackets and bolts |
| **drag factor** | multiplies the wind areas. Empty: the areas typed hold it already |
| **wind area across**, **along [m²]** | what it shows to a wind across and along the line. Empty: the side of the box, but only where a drag factor is given |
| **height factor** | the wind's pressure at the piece's height over the case's pressure on the structure; 1 where the case's already holds there. A load case has one pressure for every height. Empty: 1, and a piece higher than 37 % of the structure's height is said **NOT ON THE SAFE SIDE** in every case with wind ([why 37 %](../theory/structure-wind.md#a-piece-high-up-under-one-pressure)) |
| **plan area [m²]** | for snow: its area seen from above. Empty: that of the box |
| **bars, length [m]**, **bar outline [mm]** | for the ice on an open frame, a platform or a lattice mast: the length of all its bars together, and the perimeter of one of them |

**Nothing is assumed for a value left empty.** The column **lacks** says in red
what a piece's loads need and do not have (the height factor of a piece high up
too), the Design steps list it, and the
results of every case that would have had such a load say **NOT ON THE SAFE
SIDE**: what is left out, and that giving it makes it safe.

**How it acts.** The weight takes the case's factor on the structure's own
weight, ice and snow its factor on vertical loads, the wind its one pressure on
the structure times the piece's height factor, from its direction, with its
factors and the local factors of the place ([formulas](../theory/structure-wind.md#equipment-fixed-to-a-structure)).
Equipment can also *relieve* a part of the structure: a weight on one arm
balances the wires on the other. So each case is solved with it and without it,
and the larger usage counts; the results say which one it was. This is
conservative.

**A load typed by hand** in a load case for the same equipment, as it had to be
before, keeps acting. Both are then in the case, and the results say so: take
the typed one out. At a point a string hangs from, a typed load is taken for
the wire's, and nothing is said.

**On the line.** OHL-Design draws the same boxes on every structure of the type
in [its 3D view](desktop-app.md#equipment-on-the-structures), and lists them in its
[bill of materials](bom-and-cost.md#equipment).

Not in it:

- The equipment itself, its brackets and their bolts are not checked.
- A single structure of a line cannot have a piece of its own: make a
  structure type of its own for it.
- Its weight is not in the steel's mass: the structure's quantities and the
  line's [bill of materials](bom-and-cost.md#equipment) name it apart. No cost
  file has a price for it.
- The export to another analysis program holds its loads case by case, and
  only with it, not without it.

## Load table

![The Load table of the example tower started for a placed structure: the line's forces first, a row per case and point, then the recipes evaluated, with their columns and the Import and Export buttons](../images/structure-app/structure-load-table.png)

The **Load table** shows first the line's forces (started for a placed
structure: every case the line sends × every attachment point, the
transverse, longitudinal and vertical force as the line computed them,
factored where the line's case has factors, marked `line`), then the
recipes evaluated: per case (or every case) and per point, member or
joint. Opened on its own, the structure has no line: every load taking a
line value shows **no line value**. FE results solve this table.

| Control | What it does |
|---|---|
| **Case:**, **Arrows**, **m per kN** | [above](#loads-ohl-structure) |
| **Store in the structure file…** | [below](#store-in-the-structure-file) (greyed without line values; why on hover) |
| **Import table…** | a CSV with the table's columns (from **Export table…**, another program or a client's load tree): what it has beyond the evaluation becomes typed values |
| **Export table…** | the table as CSV |
| a value (transverse, longitudinal, vertical) | dragged or clicked and typed, kN: a **typed value** over the evaluated one |
| **⟲** | takes a typed value back |
| **🗑** | (a row of a case of typed values only) removes it |

| Column | Unit | What it is |
|---|---|---|
| **case** | — | the case |
| **from** | — | *line load case*, *line weather case* (an older file: sent on its own, factors 1), *recipe*, *typed* |
| **load** | — | the recipe's item the row comes from: *line 1*, *wind 1*, *ice 1*, *point 1*, an older *load 2*; none: a row of its own |
| **at** | — | point, member (a surface load: its total) or joint |
| **label** | — | the point, member or joint |
| **transverse [kN]**, **longitudinal [kN]**, **vertical [kN]** | kN | to the right of the line, ahead, down |
| **source** | — | the part: `line`, `wind`, `ice`, `point`, `recipe` (an older load's own value) or `typed` |
| **area [m²]** | m² | a surface load: the member's area it acts on (below) |
| **evaluated [kN]** | kN | typed over an evaluated value: the evaluated one |
| **why none / note** | — | why a row has no value; notes (*incomplete: S12 not solved*, a post insulator's moment, …) |

**Typed values** stay when the recipes change and the table is
evaluated again; ⟲ takes one back. They are not part of the structure
file: **Save** writes them beside it as `<name>.loads.csv` (for
`type-02.ohls`: `type-02.loads.csv`, the table's CSV with the typed rows
only), and opening the file reads them again; started for a placed
structure, as `<name>.<structure>.loads.csv`. Unsaved typed values count
as unsaved changes.

**Typed values on no row** (2026-11-14): a value typed over a row that
is no longer in the table — its case renamed in the line's library,
called `<name> (library)` since an extra case took its name, or gone —
is **not run** (before, it became a case of its own holding that one row
while the real case ran without it: not on the safe side). The Load
table lists such values in a box in the warning colour, per case (*wind:
1 value(s) at A1*), with **Move** to a case of the table chosen in the
list (those then typed over one of its rows replace it), **Make it a
load case** (a load case of that name in the structure file, holding
only typed values — e.g. a client's load tree imported; one undo step)
and **Take back**; the status block says how many are not run. They stay
in the typed values file until moved or taken back.

**Surface loads** (a `pressure` on `members`) take each member's area
from the cross-section library (`--sections`, else the `Sections` folder
beside the file; the line application passes the project's): the
profile's width seen along the pressure's direction (in the member's
cross-section plane) × the member's length × sin θ, θ the angle between
the direction and the member — for a member across the direction,
width × length. The row shows the area used. A member whose cross-section is
not in the library, or a structure whose model does not build, has **no
area** and says why. The line under the buttons says how many cross-sections
were read and from where. (No drag factor: *NOT ON THE SAFE SIDE* for a
lattice body, [below](#the-lines-wind-on-the-structure-body).)

How the table is made, row by row: [The load
table](structure-load-cases.md#the-load-table). The theory: [The loads at
the points](../theory/structure-loads.md#the-loads-at-the-points) (the
line's forces) and [Member wind](../theory/structures-fe.md#member-wind)
(the wind rows and surface loads).

## Line loads

![Line loads of the example tower's placed structure T2: the line's forces per point and case, unfactored and factored, the spans' pulls, and the other places of the structure](../images/structure-app/structure-line-loads.png)

**Line loads** lists the line's values at the placed structure, as the
line computed them (read from `<name>.<structure>.line-values.json`,
written by OHL-Design and read again within half a second when the line
is solved again). It has no control of its own but the status block's
**×**; nothing here changes a result — the Load case editor takes these
values.

| Column | Unit | What it is |
|---|---|---|
| **point** | — | a point or wire point of the structure |
| **sets**, **phases** | — | the sets and phases hanging there (the line's labels) |
| **case** | — | the line's case: a load case (in older files also a weather case sent on its own, all factors 1) |
| **source** | — | load case or weather case |
| **complete** | — | *yes*, or *incomplete: …* — a section or jumper at this structure did not solve in that case: its forces are missing, the values too low |
| **transverse**, **longitudinal**, **vertical** [kN] | kN | to the right of the line, ahead, down; unfactored |
| the same, factored [kN] | kN | × the line's load case factors |
| **back pull T**, **back pull L**, **ahead pull T**, **ahead pull L** [kN] | kN | the horizontal pull of the back and of the ahead spans, across and along the line, unfactored: shares of the force, not added to it ([A share of the spans' pull](structure-load-cases.md#a-share-of-the-spans-pull-back-ahead)); — from line values older than version 6 |

**Other places of this structure** lists the other placed structures of
the same type with the governing (largest) factored value per point and
direction and its case — for comparison only: each place keeps its own
loads.

How the line works these forces out: [The loads at the
points](../theory/structure-loads.md#the-loads-at-the-points), [Broken and
removed wires](../theory/structure-loads.md#broken-and-removed-wires),
[Load factors](../theory/structure-loads.md#load-factors); the spans'
pulls: [A share of the spans'
pull](../theory/structures-fe.md#a-share-of-the-spans-pull-a-load-assumption).

## Store in the structure file

![The Store in the structure file window: a tick per line case, Store, and its user guide button](../images/structure-app/structure-store-in-the-structure-file.png)

**Loads › Store the line's cases…** (or **Store in the structure file…**
by the Load table) writes the line's cases into the structure file as
`[[load_case]]` tables of given values — a `value` and `direction` per
point and component, `line_case`, and a description saying the line, the
place and the date — in one undo step. The file then has these forces
without the line (exports, design elsewhere).

| Control | What it does |
|---|---|
| a tick per line case (all ticked) | the cases written; a case whose name the file has says *(replaces the case … of the file)* |
| **Store** | writes the cases ticked (greyed: none ticked); where the file has cases of those names it asks first |
| **Replace and store** / **Cancel** | the cases of the same names replaced, or nothing written |

Greyed in the menu, with why on hover, when the structure has no line
values (opened on its own). The values typed over the line's rows are
stored as typed. What the stored forces are: [Structure loads from load
cases](../theory/structure-loads.md).

## Take the line's load cases

**Loads › Take the line's load cases** (*as they are* in the Load case
editor while the structure has no case) writes one load case per line
case not rebuilt as a library case (in older line-values files only,
since 2026-11-15): its line forces at every point, every factor 1, and (a
structure with members) the wind on the body at the pressure of its
weather case from its side. One undo step; no window.

## Load cases from a design code

![The Load cases from a design code window: the design code chosen, the parameter file, the tick to write the generated files, Generate, and its user guide button](../images/structure-app/structure-load-cases-from-a-design-code.png)

**Loads › Load cases from a design code…** (greyed without a
design-code plugin in use: add the plugin folder in the [Plugin
manager](structure-app.md#plugin-manager)) asks a design-code plugin for
the line's weather and load cases from your parameter file, and takes
its load cases as recipes.

| Control | Unit, default | What it does, what changes in the results |
|---|---|---|
| **design code** ▾ | the first design-code plugin in use | the plugin that generates the cases (its folder on hover) |
| **Parameter file…** | none chosen | your parameter file (TOML): each value from your standard — the plugins' example files hold invented placeholders |
| **Also write the weather and load case files beside the structure** | off | ticked, the generated files are written as `<plugin>.ohlwc` and `<plugin>.ohllc` beside the structure, to give to the line |
| **▶ Generate** | — | runs the plugin on a thread (its time and memory limits apply); greyed until a code and a file are chosen |
| *n load case(s): …* and the notes | — | what it generated, the plugin's notes in a box that scrolls |
| **Take them as recipes** | — | one recipe per load case of the code, taking the line's **factored** values in that case at every point (as Take the line's load cases), one undo step; the Load case editor comes in front |

What the plugin computes is its own: [Design codes](design-codes.md),
[Plugins](../development/plugins.md); how its factors act on the
structure: [Load factors](../theory/structure-loads.md#load-factors).

## The line's load cases: the library

Decided 2026-11-03: "The library's cases" (built, in active development,
not approved yet). A placed structure opened from the line gets **the
cases of its structure groups** of the line's load case library (the
union of its groups' cases; in no group, every case; [Load cases per
group](load-cases-per-group.md), 2026-11-15) as its **load cases**, with
the library's factors — and since 2026-11-15 nothing else: each case
takes

1. the case's own forces at the attachment points (unfactored) × its
   vertical, transverse and longitudinal factors;
2. the structure's self weight × its vertical factor; the wind on the body
   from the case's direction — any angle (`from = 30.0`, 0° from the
   right, 90° from ahead) — its pressure on the structures (with
   `use_local`, × this structure's `wind_static`; every case takes it
   when Checks › Structure loads › Use local conditions is ticked in
   OHL-Design, 2026-11-14, said in the status block) × its factor; ice on
   every member (the case's thickness or this structure's local ice — also
   when the case takes the local conditions, gives no ice of its own and
   its weather case has ice, said in its description —, its density) and snow on every member's plan (q = μ·C_e·C_T·s_k), × the
   vertical factor;
3. its strength factor φ.

**Post insulators** (2026-11-14): at the base point of a fixed post, the
line's forces come with the post's **moment** (the force at its top times
its length, its own wind at half of it, a jumper's moment on its clamp),
each part factored like the force causing it; the load table's row says
it in its note (*a post insulator's moment (…) kN m*). The structure check
applies it at the joint carrying the point where a frame member meets it;
where only trusses meet, it is left out and the results say **NOT ON THE
SAFE SIDE** — make that joint a frame joint, or brace the post (a hinged
post sends forces only). See [Post insulators](../theory/post-insulators.md#in-ohl-structure-the-moment-on-the-pylon).
Since 2026-11-15 the structure type itself may hold the posts ([Post
insulators on the structure](structure-geometry.md#post-insulators-on-the-structure)): every
structure of the type then sends them as a post made by hand in the line
does.

The Load cases panel lists them first, *From the line's load case
library* (read here, changed in OHL-Design), then the structure's own
cases as **extra** load cases — for loads the line's cases do not give.
The line's values of a library case are taken by that case only (no row
of its own in the load table). An own case with a library case's name
makes the library's `<name> (library)`. An extra case takes the
**unfactored** forces of any library case of the structure in its *1.
line forces* (broken-wire cases too: every wire the case lists broken,
all together, its removed conductors left out) with its own factors.
Older line-values files (version 4 and before) and lines without a load
case library give none: the own cases as before.

**Gone since 2026-11-15** (decided: Loads for structures is gone): the
weather cases once sent unfactored to every structure (`storm — wind
from the left`, `everyday (weather case)`, `high wind — S1 span 2
broken`). An older line-values file still holding some runs them as
before, and the status block says they are not a design check and **NOT
ON THE SAFE SIDE** (every factor 1; their body wind as below, without
drag or shielding); an extra case naming one gets no value there once
the file is written again, said in the warning colour. Open the
structure again from OHL-Design to get its library cases.

## The line's wind on the structure body

**Its direction** (2026-11-15): OHL-Structure keeps its own convention
for the wind on the body — the names (`right`, `ahead_left`, …) or an
angle the wind comes from, 0° from the right, 90° from ahead — and its
files are unchanged. The line counts the other way since 2026-11-15 (0°
from ahead, 90° from the right, clockwise, [Wind on the line](../theory/wind.md)):
a line case sent here is converted, θ_here = 90° − θ_line (a body angle
read from an older load case file passes as read, bit for bit); a set of
directions (`wind_directions`) arrives as one case per direction; a wind
relative to the line at a structure turned off the line's direction is
given in the structure's axes.

A library case puts its wind on the members as the line's **fe** check
does (the member wind: the cross-section library's drag and shielding;
the one rule since 2026-11-15). In an **older line-values file**, a line
case not rebuilt as a library case comes with the wind on the
structure's own body as the line's checks take it: the load case's own values for the structures
(`[case.structure]` of the `.ohllc`,
[Load cases](loads.md#wind-on-the-structures-apart-from-the-wires-casestructure))
or its weather case's pressure and transverse factor. A line case with
such a wind gets, after its forces at the points, one row per member:
pressure × factor × the member's area (as a surface load, source `line`,
note *the line case's wind on the structure body*), blowing as the
line's wind (−x for wind from the right); a pole takes the same
pressure as its wind. So a line case solved here loads the body with the
same pressure as the line's **fe** and **pole** checks. (How the
pressure becomes member forces still differs: the line's member wind
takes the cross-section library's drag and shielding factors, the surface
loads here the projected area without drag or shielding,
[theory](../theory/structures-fe.md#the-structures-wind-of-a-load-case):
**NOT ON THE SAFE SIDE** for a lattice body — without drag its wind is too
low; take the wind on the body instead — said in the status block.)
Recipes take it with `what = "structure_wind_factored"` (or
`structure_wind`, unfactored) on `members`; **Take the line's load
cases** adds that load to a case taken from a line case with wind, and
**Store in the structure file** stores it as a `pressure` on every
member. Files written before have no such values: a recipe taking one
shows **no line value**, the line cases no wind rows (as before).
