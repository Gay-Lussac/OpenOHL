# Tables

*Built, in active development (not approved yet).* OHL-Design shows the
line one object per row in sixteen tables: structures, strings and their
library, sections, jumpers, the objects on the spans, the electrical
systems and circuits, the routes and alignments, the weather cases. This
page explains every table for a line designer: what it holds, every
column with its unit, what an empty cell means, what you may type and
what changes in the results when you do. Each table's **Title table:
user guide ↗** above it opens its own section here (the Weather cases
table: [its own page](weather-cases-window.md)), its **theory ↗** the
calculation behind its values.

| Table | Menu | Section |
|---|---|---|
| Structures, Strings, Insulator assemblies, String shapes | Project › Structures | [Structures](#the-structures-table), [Strings](#the-strings-table), [Insulator assemblies](#the-insulator-assemblies-table), [String shapes](#the-string-shapes-table) |
| Sections, Jumpers, Span points and loads, Point and spread load types, Spacers, Electrical systems, Conductor paths, Circuits | Project › Sections | [Sections](#the-sections-table), [Jumpers](#the-jumpers-table), [Span points and loads](#the-span-points-and-loads-table), [Point and spread load types](#the-point-and-spread-load-types-table), [Spacers](#the-spacers-table), [Electrical systems](#the-electrical-systems-table), [Conductor paths](#the-conductor-paths-table), [Circuits](#the-circuits-table) |
| Routes, Alignments, Alignment points | Project › Terrain | [Routes](#the-routes-table), [Alignments](#the-alignments-table), [Alignment points](#the-alignment-points-table) |
| Weather cases | Project › Criteria › Weather cases | [The Weather cases table](#the-weather-cases-table) |

The menus' entries are named *Structures table*, *Sections table* and so
on; each can be put on the quick bar.

## Working in a table

![The Structures table of the example line: above it the filter, + Add row, Apply 0 changes, Revert, the number of rows and Structures table: user guide ↗ and theory ↗; below, the headers with their units and one row per structure, each with ⤴ and 🗑 at its left](../images/tables/structures.png)

*A table as it opens: a page of a floating window (several tables are
tabs of one window), the bar above it, the headers, one row per object.*

Every table works the same way. Its controls, top to bottom:

| Control | What it does |
|---|---|
| a note in orange above the bar | **Working on route *r*: its rows only — *n* rows of other routes left out** when Versions › Working on… limits the project to some routes ([Working on chosen routes](working-on.md); the libraries, routes, weather cases and load types are always whole); the Routes table also lists a route whose results are out of date. |
| **filter** | Keeps the rows with the text typed in any cell (case ignored). |
| **+ Add row** | A new object, typed in a green row at the bottom (pending until Apply). Greyed where rows come from elsewhere: spacers (Add string between two span points), span points and loads (the Add on span tool), conductor paths (the connections), and in a read-only project. |
| **Apply *n* changes** | Every change pending in the table as **one command** (one undo, ⌘Z), through the same checks as the editor windows. A cell that does not read is named, in red under the bar, and nothing is applied. Weather cases are written to their file instead ([its page](weather-cases-window.md)). |
| **Revert** | Drops every change pending. |
| ***n* rows** | The number of rows (before the filter). |
| **Columns** | A tick per column: untick one to hide it, tick it to show it again; **Show all** shows every column. The menu stays open while you tick (a click outside closes it). The first column (the row's name: id, label…) is always shown. Beside the menu, ***n* hidden** says how many are hidden. Kept for that table while OHL-Design runs, and with its settings for the next time (as the widths). Only the drawing and **Copy** change: a hidden column's values stay in the project, **Paste…** still fills it by its name, **Apply** applies it. |
| **Copy** | Copies the rows shown — filtered and sorted as on the page, the changes not applied yet included — with the names of the columns shown on the first line (the hidden ones left out), a tab between cells: paste them into a spreadsheet. A tab or a line break inside a cell becomes a space. |
| **Paste…** | Opens a box under the bar: paste rows copied from a spreadsheet there (⌘V / Ctrl+V), then **Put in the table** (**Cancel** closes it). See *Pasting rows* below. Greyed in a read-only project. |
| **read-only** | The project cannot be edited (a read-only project, a working set without the right). |
| ***Title* table: user guide ↗** | This page, at the table's section; why it did not open is shown under it. |
| **theory ↗** | The theory of the values the table holds (tables whose values no calculation takes beyond their links here have none). |
| a column's **header** | Click: sort by it (again: descending, again: unsorted). Numbers sort by value, text in natural order (sec2 before sec10). Hover: what the column holds, as on this page. |
| the **border at the right of a header** | Drag it (the cursor turns to a double arrow) to make the column wider or narrower, as in a spreadsheet; every row follows, 24 px at the least. Kept for that table while OHL-Design runs, and with its settings for the next time; double-click the border: the column's own width again. Only the drawing changes: nothing in the project or the results. A cell narrower than its text shows its start (… where it is cut); hover it for the whole text. |
| **⤴** (first button of a row) | Selects the row's object and brings the views to it (a weather case: shows it). In Conductor paths: the whole path — every span of its sections and its jumpers; in Circuits: those of all its paths; in Sections: every span of the section; in Strings: every wire point the string holds (a string hung from another's wire point holds both); in Alignments: every point of the alignment; the views widened to show them all (picture below). Shift+⤴ adds to the selection, Cmd/Ctrl+⤴ adds or takes out. Right-click on a structure's: **Replace structure…**, **Open … in OHL-Structure…**, **Cross-section here**; on an alignment's: **Reverse this alignment**. |
| **🗑** (second button) | Marks the row for deletion (struck through; click again to keep it); a new row's 🗑 removes it. In Conductor paths: **⬌** reverses the path instead. |
| a cell | Typed in; a cell with a known set of values is a **dropdown** (wire types, systems, assemblies, status, condition, kind…); some are **tick lists** (display cases, routes, starts: several at once). A structure's **type** cell is a button opening the [Structure picker](structure-picker.md). A **colour** cell is drawn in its colour; its striped button opens the [Colour tool](colour-tool.md), whose **OK** writes the colour in the cell. |
| **This also changes …**, **Apply all that**, **Cancel** | Shown when the changes reach further than the rows changed: a deletion taking other objects with it (a structure's sections and jumpers…), a section's circuit, phase or system going on the other sections of its conductor path. **Apply all that** confirms, **Cancel** goes back. |

![The Structures table with its Columns menu open: Show all, then a tick per column, Id greyed (always shown), Type unticked and its column gone from the table, 1 hidden beside the menu](../images/tables/structures-columns.png)

*The Columns menu: Type hidden.*

![The window after ⤴ on the first row of the Sections table, the table closed: every span of section S1 highlighted from T1 to T5 in the 3D view and the profile, Properties saying 4 selected](../images/tables/sections-go-to.png)

*⤴ on a Sections row: every span of the section selected.*

**Pasting rows**

![The Structures table with the Paste… box open: two rows pasted from a spreadsheet, a first line of column names id, E (m) and N, the second row a new id; above it the message of the last paste](../images/tables/structures-paste.png)

1. Copy the rows in the spreadsheet — or **Copy** them here first, change
   them there, and copy them back.
2. **Paste…**, paste into the box, **Put in the table**.
3. Look at the yellow cells and green rows, then **Apply** (one change,
   one undo) or **Revert**.

- **Columns.** A first line naming columns (most of its cells a column's
  name; capitals and the unit in brackets ignored: `E`, `e`, `E (m)`, `E [m]`)
  places each pasted column under the table's of that name, in any order,
  some left out; a name the table does not have is said. Without such a
  line the pasted columns fill the table's from the first, in its order.
- **Rows.** A pasted row is the table's row whose leading cells it repeats
  — the id (a structure, a section…), or a string's structure and label —
  else a **new row** (green, its next free id where the id is left empty)
  where the table adds rows. A row that matches no row of a table adding
  none, or several rows (paste more of the leading columns), is left out
  and said. Rows marked for deletion are not matched.
- **Cells.** Only cells that can be typed are taken (in a new row also
  what it belongs to); a derived or fixed cell that differs is left out
  and its column said. A pasted cell equal to the table's changes
  nothing; an **empty** pasted cell changes nothing either (a value is
  cleared by typing), and in a new row keeps the row's default.
- **Nothing is applied by pasting**: the cells are changes waiting for
  Apply, read and checked then as if typed (a value that does not read is
  named and nothing is applied). Renaming by pasting is not possible: an
  id the table does not have is a new row.

**How the cells read**

- **Pending**: a changed cell turns yellow, a new row green, a row marked
  for deletion is struck through; the page's tab shows * and does not
  close while changes are pending.
- **Defaults**: where an object leaves a value to its default, the value
  used is shown **dimmed** (hover: default) — a jumper's bundle (its
  section's), a section's system (from its conductor path), a string's
  limits (its assembly's), a strain string's estimated weight. Applying
  other changes leaves them unset; typing over one sets it on the object.
- **Derived** columns (counts, lists, results) are dimmed and not typed.
- **Renaming** a structure, section, jumper, system or route, or
  relabelling a string, keeps its place, and what refers to it follows
  (section points, jumper ends, tied alignment points, the sections'
  system). On a network the rights go along
  ([OHL-Server](ohl-server.md#when-what-they-name-gets-another-id)).
- **Renumbering structures**: one **Apply** renames each structure onto an
  id that is free **before** it, and no two structures of one section;
  otherwise it is refused as a whole and nothing changes (*structure T5
  exists already*, *unknown structure T5*). To close a gap after deleting T4: Apply the deletion, then T5 ➡
  T4, then T6 ➡ T5, one Apply each, from the free number on. To exchange two ids, take one to
  a free id first.
- **Each row has an id of its own**: two structures, sections, jumpers, routes, alignments, electrical systems or circuits
  left with one id, new rows included, are refused before anything is changed, and both are named (*structures T5 and T9 are both given the
  id T4: each needs an id of its own*). A new alignment point may stand on several rows, one for each alignment it is on, at one place.
- **Typed over several rows**: select cells and type; each row takes the
  value (local conditions, local winds…).
- **Descriptions**: structures, strings and wire points, sections,
  jumpers, systems, alignments and points each have a free text, in the
  tables' *Description* column and their windows; shown in italics in
  Properties and next to the labels when Display options say so.
- **Plugin columns** come after a table's own (Structures, Sections,
  Conductor paths, Electrical systems, Jumpers, Alignments, Routes): a
  check plugin's values kept with the objects, read by that plugin (not
  set: its default, dimmed). Opened without the plugin, the column shows
  *(unused)* and its values are kept as text ([Writing
  plugins](../development/plugins.md#table-columns)).

## The Structures table

Project › Structures › **Structures table**: one row per structure — where
it stands, what it is, the soil and earthing measured at it, its local
conditions and the load cases it takes. The same values are in its
[Add structure / Placement…](tools-structures.md#add-structure) window
and its Properties.

![The Structures table of the example line: id, type, extension, orientation, E, N, z, strings, sections, routes and description of seven structures](../images/tables/structures.png)

![In plan, a structure's base at E and N and its cross-arm direction at the orientation counter-clockwise from east; from the side, its base height z above the datum](../images/tables/structure-place.svg)

*What E, N, z and Orientation place: the base, and the direction of the
structure's x axis (its cross-arms, to the right of the line).*

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Id** | — | refused | unique | Its name; renamed, its sections, jumpers, routes and tied points follow. |
| **Type** | — | no type: its own points and strings | the library's structure types (the button opens the [Structure picker](structure-picker.md)) | Brings its attachment points, strings, wire points, body and loads; another type changes everything hung on it (on a strung structure use Replace structure, right-click on ⤴). |
| **Extension** | — | none (the base type) | the type's extensions | A taller or shorter body: its points move up or down, so the wires' heights, sags and clearances. |
| **Orientation [°]** | ° | 0 (east) | any | Its x axis (cross-arms, to the right of the line), counter-clockwise from east ([conventions](../theory/conventions.md#coordinate-conventions)): turns every point, string and wire point with it. |
| **E [m]**, **N [m]** | m | refused | any | Its base in project coordinates: moves it, its wires and the spans next to it. |
| **z [m]** | m | on the ground there (refused without ground) | any | Its base height: every point of it moves up or down by the change. |
| **Strings** | — | — | derived | Its attachment points with strings (Strings table). |
| **Sections** | — | — | derived | The sections through it. |
| **Routes** | — | from the alignments it stands on (dimmed) | the line's routes (tick list) | The routes it is on — needed for a structure on no alignment (a crossing line); the route filters and profiles follow. |
| **Description** | — | none | free text | |
| **Soil ρ [Ω·m]** | Ω·m | not measured: the line's | more than 0 | The soil resistivity measured at it: the Line parameters take on each span the geometric mean of its two structures' ([theory](../theory/line-parameters.md#series-impedance)). |
| **Earthing [Ω]** | Ω | the line's (Line parameters), else 10 Ω | more than 0 | Its footing resistance to remote earth: the Magnetic field leads the earth wires' current into the ground through it ([theory](../theory/magnetic-field.md#earth-wire-currents)). |
| **Foundation** | — | not said | the `id` a foundation's file says | The [foundation it stands on](tools-structures.md#foundation-and-ground). No result of the line is calculated from it. |
| **Ground** | — | not said | the `id` a ground's file says | The ground there. Another one typed is not confirmed: confirm it in the structure's window. |
| **Stands on** | — | — | derived | What is to be known of the two: an id no file or more than one says (nothing is taken then), how far away the ground was taken, whether it is confirmed for this structure where it stands. |
| **Wind static** | — (factor) | 1 | 0 or more | Its **local condition** for strength: the factor on the weather cases' wind on its spans' wires (structure loads, string checks, wire tensions, ice shedding, galloping) and on its own body, with *Use local conditions* ticked or a load case's own; a span takes the worst (or the mean) of its two structures' ([Local conditions](weather.md#local-conditions), [theory](../theory/structure-loads.md#local-conditions)). |
| **Wind clearance** | — (factor) | 1 | 0 or more | The factor on the wind for clearances: the swing of the wires, strings and jumpers on its spans in the clearance checks, with *Use local conditions* ticked ([theory](../theory/wirefe.md#local-ice-and-local-conditions)). |
| **Wire ice** | — (factor) | 1 | 0 or more | The factor on the weather cases' ice (and wet snow) on its spans' wires, in every check with *Use local conditions* ticked. |
| **Structure ice [mm]** | mm | none | 0 or more | Ice on its members, taken by the load cases giving the structures their local ice ([theory](../theory/structure-loads.md#ice-and-snow-on-the-structures)). |
| **Snow s_k [kN/m²]** | kN/m² | from *Snow h0* if given, else none | 0 or more | The snow on the ground there, for the load cases with snow on the structures. |
| **Snow h0 [m]** | m | none | a number | Its reference altitude h₀ (SIA 261, 5.2.6, Annex D): with no s_k given, s_k = [1 + (h₀/350)²] · 0.4 kN/m², at least 0.9 kN/m² (SIA 261 (10); [theory](../theory/structure-loads.md#ice-and-snow-on-the-structures)). |
| **Wind study [Pa]** | Pa | none | above 0 | A wind study's pressure at this structure: Internal clearances with *Use local conditions* ticked checks the wind study's cases at it, raised to the check's least ([theory](../theory/internal-clearances.md#wind-study-at-a-structure)). |
| **Load cases** | — | — | derived | Its structure groups and the load cases they give it (*no group: every case*; *none: takes no load case* — no loads and no structure check for it, said in the results; ⚠ a case not in the library): set in [Load cases per group](load-cases-per-group.md). |

The local conditions do nothing until a check ticks *Use local
conditions* (or a load case asks for them); then they change that
check's wind and ice on the spans next to the structure only.

## The Strings table

Project › Structures › **Strings table**: one row per string (the
attachments of the structures and what hangs on them). The same values
as [Edit on a string](tools-general.md#edit-on-a-string).

![The Strings table of the example line: structure, string, from, to, sets, length, weight, library label, compression, clamp, wind area and limits of each string](../images/tables/strings.png)

![A suspension string from its top to its wire point, its length between them; a strain string at a dead end lined up with its conductor; a string swung by the wind, its swing from straight down](../images/tables/string-parts.svg)

*From, To, the clamp and the swing limits.*

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Structure** | — | refused | the line's structures; typed in new rows only | The structure it hangs on. |
| **String** | — | refused | unique on the structure | Its label; renumbered, the sections on it follow. |
| **From** | — | refused | a point of the structure, or another string's wire point | Its top. Another top keeps its length: its wire point, and what hangs below it, moves. |
| **To** | — | refused | a wire point name | Its wire point; one another string ends at already makes two strings to one wire point (a V). |
| **Sets** | — | — | derived | The sets (wire ends) on it and the strings joined to it. |
| **Length [m]** | m | — | derived | From its top to its wire point (change it with a library label, or in the string's window). |
| **Weight [N]** | N | 0 (a strain string without one: estimated from its position, dimmed) | any | Its own weight, half at each end ([theory](../theory/wirefe.md#truss-elements)): heavier, its wire point hangs lower and swings less. |
| **Library label** | — | its own values: **all its entry gave stays** as the string's own (weight, wind area, stiffness, that it is a post, ratings and what they are, limits, ice diameter, shapes), but for what is typed in the same row; a label is given when applied: its entry's again while length, weight, wind area, stiffness and clamp are still the entry's. Refused while the entry's shapes are blocked from swinging or twisting | the [Insulator assemblies](#the-insulator-assemblies-table)'s labels | Its entry in the library: weight, wind area and stiffness come from there. **Another entry chosen** gives its own weight, wind area, stiffness, length (the wire point moves along the string; two strings to one wire point: to where their lengths meet) and clamp, but for what is typed in the same row; ratings and limits that were only the old entry's go, and with an old post entry what makes it a post; the string's own other values and its shapes stay. |
| **Compression [N]** | N | tension only (a post: its assembly's, dimmed) | 0 or more | The compression it may take: it then acts both ways and a larger one is **flagged**, not limited ([theory](../theory/wirefe.md#truss-elements)). |
| **Clamp** | — | suspension (shown dimmed as strain where a section ends at its set: so it is solved) | suspension, strain | **Suspension**: the wire runs through, the string hangs and swings; **strain**: a dead end, lined up with its conductor ([theory](../theory/wirefe.md#sections-sagging-and-clamping)). |
| **Wind area [m²]** | m² | its assembly's, if any | 0 or more | The area the wind blows on, half at each end ([wind](../theory/wind.md#strings-objects-spacers-jumpers-posts)): larger, more swing. |
| **Max load [N]** | N | not given (its assembly's, dimmed) | above 0 | The tension it is rated for: compared with its axial force by **Checks › [String checks](string-checks.md)** ([theory](../theory/string-checks.md#load)). |
| **Max swing [°]** | ° | not given (its assembly's, dimmed) | 0 – 180 | The swing from straight down it may take, any direction: checked by **Checks › [String checks](string-checks.md)** ([theory](../theory/string-checks.md#swing)). |
| **Max across [°]** | ° | not given (its assembly's, dimmed) | 0 – 180 | The swing across the line, either side: checked by String checks. |
| **Max along [°]** | ° | not given (its assembly's, dimmed) | 0 – 180 | The swing along the line, either way: checked by String checks. |
| **Ratings** | — | not stated, read as failing loads (the kind it takes with its assembly's ratings, dimmed) | failing load, design value | What its Max load and Compression (a post's cantilever too) are (2026-12-09; before, only in the Insulator assemblies table and the editors): a **failing load** is divided by the rule's strength factor in [String checks](string-checks.md#what-is-assumed), a **design value** compared as given. Where it takes ratings of its own and of its assembly, String checks takes the two kinds together: a design value only where every rating taken says so ([theory](../theory/string-checks.md#load)). Only the kind changes: a failing load without a strength factor is said in the check's results. |
| **Exit angle [°]** | ° | level | −90 – 90; a post only | The angle from the horizontal its clamp holds a jumper at, negative down, fixed to the structure ([theory](../theory/post-insulators.md#a-jumper-at-its-top-a-fixed-exit-angle)). |
| **Exit direction [°]** | ° | towards the jumper's other end | any (kept as 0 – 360); a post only | That clamp's direction in plan, in the structure's axes (0 ahead along the line, 90 to the right), as in the string's window. With it the clamp also holds a jumper **passing through** in that line, and the jumper's moment on it goes to the post ([theory](../theory/jumpers.md#a-clamp-held-in-one-direction)); empty, that clamp turns freely, said **NOT ON THE SAFE SIDE**. |
| **Deflection [mm]**, **Deflection load [N]** | mm, N | its assembly's (dimmed), else rigid | above 0, up to 1000 mm; above 0; a fixed post only; both or none | How far its top moves across it under which load there, from its data sheet (2026-12-30, *built, in active development — not approved yet*): its top [gives way](../theory/post-insulators.md#a-post-that-gives-way-its-deflection) with the wire or jumper on it; its ratings and the loads at its base take the larger of that and of the rigid post. Rigid: **NOT ON THE SAFE SIDE** for the distances at its top. |
| **Sections** | — | — | derived | The sections through its wire points. |
| **Description** | — | none | free text | |

A string's direction and counterweight, its wire point's set and a post
insulator's other fields are in its window ([Edit on a
string](tools-general.md#edit-on-a-string)).

## The Insulator assemblies table

Project › Structures › **Insulator assemblies table**: the insulator assemblies
strings are labelled with, and how many strings use each. An entry
changed changes **every string with its label** (a new length moves their
wire points); a used entry deleted is confirmed first, and its strings
keep **everything it gave them** as their own, under a matching or new
label: weight and wind area (a V's legs half each), stiffness, that they
are posts, all ratings and what those are, a post's ice diameter and
deflection, swing limits, shapes (of an assembly of several strings: one of each per string).
Only shapes blocked from swinging or twisting cannot be a string's own:
such an entry is not deleted while strings use it; give them another
assembly first. See [Insulator
assemblies](structure-library.md#insulator-assemblies-ohli) and [Library
labels](structure-library.md#library-labels-every-string-in-the-library).
**String builder on** under the bar above the table — a drop-down with
a search at its top, as the String builder's own assembly picker: the
assemblies the line worked on uses, the others found by the search only,
greyed, after them — opens the [String builder](string-builder.md) on the
assembly picked (its shapes with a preview).

![The Insulator assemblies table of the synthetic example line: under its bar the row String builder on with the drop-down an assembly…, open above it, its search field holding -i-volumes, the count 1 of the line's 1, 0 of 1 of other lines, and the one assembly it matches, invented-i-volumes, with its kind and length](../images/tables/string-builder-picker.png)

*String builder on: the drop-down's search keeps the assemblies it matches.*

The same assemblies file by file, with their volumes, are edited in the
[Insulator assemblies library](library-editors.md#the-insulator-assemblies-library)
(one name for both since 2026-12-09; before, *String library table* and
*Insulators library*).

![The Insulator assemblies table: label, name, kind, length, weight, wind area, stiffness, half width and the limits of each assembly](../images/tables/insulators.png)

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Label** | — | refused | unique; typed in new rows only | The label strings carry. |
| **Name** | — | none | free text | What it is. |
| **Kind** | — | refused | suspension, strain, two strings, post | One string; a dead end; two strings to one wire point (`legs = 2`); a post insulator standing on its point ([post insulators](../theory/post-insulators.md)). |
| **Length [m]** | m | refused | above 0, below 50 | Top to wire point (a post: its height): its strings take it, their wire points move — heights, sags and clearances follow. |
| **Weight [N]** | N | refused | 0 or more | The whole assembly (two strings: shared). |
| **Wind area [m²]** | m² | refused | 0 or more | The area the wind blows on: more swing. |
| **Stiffness [N]** | N | refused | above 0 | Axial stiffness EA ([truss element](../theory/wirefe.md#truss-elements); new strings' default: [Default values](default-values.md#insulator)). |
| **Half width [m]** | m | none (needed for two strings) | above 0, shorter than the length; two strings only | From the centre to each one's top. |
| **Max load [N]** | N | not given | above 0 | The tension it is rated for (two strings: each one's); its strings take it unless they give their own; checked by [String checks](string-checks.md) ([theory](../theory/string-checks.md#load)). |
| **Max swing [°]**, **Max across [°]**, **Max along [°]** | ° | not given | 0 – 180; none on a post | The swing limits its strings take unless they give their own ([theory](../theory/string-checks.md#swing)). |
| **Source** | — | none | free text | Where its values come from (a data sheet). |
| **Used** | — | — | derived | Strings with this label (the structures' own and their types'). |
| **Swing across**, **Swing along** | — | free | free, blocked | Whether its shapes (String shapes) turn with the string's swing across / along the line; blocked: they keep their still-air angle in the internal clearances ([theory](../theory/internal-clearances.md#placing-the-volumes-on-a-solved-string)). |
| **Twist** | — | free | free, blocked | About the string's axis: free, its shapes' across axis is across the conductor at the wire point; blocked: the structure's. |
| **Strings** | — | 1 | 1 – 4 | Several strings in one assembly: the line's string stands for all of them, on their middle; each carries a copy of its shapes (a shared one: once). |
| **Arrangement** | — | across | across, along, triangle | How several strings stand: side by side across the line, one behind the other, three in a triangle. |
| **Spacing [m]** | m | one string | above 0 | Between the strings' axes. |
| **Shapes** | — | — | derived | Its shapes (String shapes table). |
| **Cantilever [N]** | N | not given | above 0; a post only | A post's rated load across it at its top ([its ratings](../theory/post-insulators.md#its-ratings-checked)). |
| **Compression [N]** | N | not given | above 0; a post only | A post's rated load in compression along it. |
| **Ratings** | — | not stated (read as failing loads) | failing load, design value | What its Max load, Cantilever and Compression are (2026-12-08): a **failing load** (the data sheet's specified mechanical failing load) is divided by the rule's strength factor in [String checks](string-checks.md#what-is-assumed); a **design value** (already divided by the material factor γM) is compared as given. Its strings take it with its ratings (design values only where theirs say so too). |
| **Ice diameter [mm]** | mm | not given | above 0, up to 2000; a post only | A post's diameter over its sheds, for [the ice on the post itself](../theory/post-insulators.md#the-ice-on-the-post-itself) (2026-12-26). Not given: no ice on it, said **NOT ON THE SAFE SIDE** in the cases with ice. |
| **Deflection [mm]**, **Deflection load [N]** | mm, N | rigid | above 0, up to 1000 mm; above 0; a fixed post only; both or none | How far a post's top moves across it under which load there, from its data sheet (2026-12-30, *built, in active development — not approved yet*): its top [gives way](../theory/post-insulators.md#a-post-that-gives-way-its-deflection), its strings take it unless they give their own. Not given: rigid, **NOT ON THE SAFE SIDE** for the distances at its top. |

## The String shapes table

Project › Structures › **String shapes table**: one row per shape on an
insulator assembly — the clamp, yoke, horns and grading rings the
internal clearances measure to. Every string with the assembly's label
carries them; each Apply writes the assemblies changed (one undo).
**String builder on** (a drop-down with a search, as in the Insulator
assemblies table) opens the [String builder](string-builder.md) on the
assembly picked, with presets and a preview. See [Volumes on the
strings](structure-library.md#volumes-on-the-strings).

![The String shapes table: the clamp, a grading ring and a horn of the suspension assembly, each with its kind, state, place along the string and sizes](../images/tables/string_shapes.png)

![A string from its top (0) to its wire point (1): a shape at 0.4 of its length, a horn offset across, a grading ring with its outer diameter, the clamp at the wire point, and a cone with its two diameters](../images/tables/string-shapes.svg)

*At, the sizes and the offsets of the shapes.*

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Library label** | — | refused | the Insulator assemblies table's labels; typed in new rows only | The assembly carrying it. |
| **Shape** | — | refused | unique on the assembly | Its name; a line's string may override a shape by name. |
| **Kind** | — | refused | sphere, cylinder, box, cone, torus | Its form. |
| **State** | — | refused | grounded, electrified, insulated | **Grounded**: at the structure's potential (top fittings, a tower-side horn); **electrified**: at the line's (the clamp, a line-side horn, a ring, the yoke); **insulated**: the insulator itself, drawn, no clearance target. The internal clearances measure from the electrified shapes to the grounded parts ([theory](../theory/internal-clearances.md#placing-the-volumes-on-a-solved-string)). |
| **At** | — or m | refused | 0 – 1, or metres with m (`0.3 m`) | Its centre along the string from its top: a fraction of the length (0 the top, 1 the wire point) or metres. |
| **Diameter [m]** | m | 0 | 0 or more | Sphere, cylinder; a cone's at its end nearer the top; a torus's outer diameter. |
| **End diameter [m]** | m | 0 (a point) | 0 or more | A cone's at its end nearer the wire point. |
| **Length [m]** | m | 0 | 0 or more | Along the string's axis: cylinder, cone, box. |
| **Width [m]**, **Depth [m]** | m | 0 | 0 or more | A box's across and along. |
| **Tube [m]** | m | 0 | less than half the diameter | A torus's tube diameter. |
| **Offset across [m]**, **Offset along [m]** | m | 0 | any | Its centre off the string's axis (an arcing horn beside it). |
| **Shared** | — | no | yes, no | Yes: one for an assembly of several strings, on its axis (a yoke plate); else one on each string. |

A larger electrified shape, or one nearer the structure, makes the
internal clearances smaller; a shape changed changes every structure
whose strings carry the assembly.

## The Sections table

Project › Sections › **Sections table**: one row per section — its wire,
circuit and system, its bundle, how it is strung, where it is drawn and
the results in its display cases. The same values as [Edit on a
section](tools-general.md#edit-on-a-section-a-span).

![The Sections table of the example line: id, cable, circuit, phase, system, bundle, spacing, bundle angle, status, condition, value and temperature of three sections](../images/tables/sections.png)

![A phase's cross-section looking ahead: a twin bundle level, a triple bundle with two above one, a quad bundle square, and a quad bundle turned 20 degrees counter-clockwise](../images/tables/bundle-angle.svg)

*Bundle, Spacing and Bundle angle.*

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Id** | — | refused | unique | Its name. |
| **Cable** | — | refused | the wire library's types | Its wire: weight, diameter, modulus, expansion, creep, strength — every sag, tension and load. |
| **Circuit** | — | none | free text | The circuit name, the same on every section of its conductor path (the others follow, confirmed). |
| **Phase** | — | none | free text | Its phase label (L1, L2…), for the fields, the line parameters and the rules between circuits. |
| **System** | — | from the jumpers, or earthed (dimmed) | the line's electrical systems | Its voltage and currents for the fields and electrical clearances; the whole conductor path takes it. |
| **Bundle** | — | refused | 1 – 8 | Subconductors: more weight, ice and wind (sags and loads), another surface gradient and fields ([On a bundle](../theory/line-objects.md#on-a-bundle)). |
| **Spacing [m]** | m | kept | above 0 | Between neighbouring subconductors. |
| **Bundle angle [°]** | ° | 0: the two highest subconductors level | any | The bundle turned counter-clockwise looking ahead (drawing above): moves the subconductors about the wire, as drawn and as the magnetic field and the surface gradient take them ([theory](../theory/conventions.md#a-bundles-subconductors)). |
| **Status** | — | refused | in the blocks, clipped in | **In the blocks**: the wire rolls over the suspension clamps; **clipped in**: each span keeps its unstressed length, worked out from the condition on Apply ([theory](../theory/wirefe.md#sections-sagging-and-clamping)). |
| **Condition** | — | refused (in the blocks) | tension · catenary constant · sag, ruling span · sag, span *N*; clipped in: *N* lengths; add `, after creep` or `, after load` | What the stringing gives ([Tension criteria](../theory/sagtension.md#tension-criteria)); after creep or load the initial stringing is worked back from it and is higher ([theory](../theory/sagtension.md#stringing-given-at-a-final-condition)). Changing it needs its value. |
| **Value** | kN for a tension, m for a sag or catenary constant — in the cell (`32.50 kN`, `1450.0 m`) | refused (clipped in: empty) | above 0 | The tension, the sag or the constant: higher tension, smaller sags, more ground clearance, higher loads. Typed without a unit: the condition's; with the other unit (`8 kN` for a sag): refused, the message says which. |
| **Temp [°C]** | °C | refused | any | The temperature of the condition (or of the clipped lengths). |
| **Initial [kN]** | kN | strung to an initial tension or sag, or clipped in | derived | The initial horizontal tension worked back from a value given *after creep* or *after load*, or from a catenary constant — the one the loads on the structures follow from; hover: the line `ohl line` prints for it (*section S1: sagged to 22.00 kN after creep at 15 °C: … kN initial*). Worked out for the rows drawn only, in the background (*…* meanwhile; nothing while the column is hidden), and kept until the line or a library changes: after a solve of the section it is read from the solve (milliseconds), else it takes 6–12 solves of the section ([theory](../theory/sagtension.md#stringing-given-at-a-final-condition)). Copy takes the values worked out so far; the sort does not read it. |
| **Points** | — | refused | `structure set`, at least two, separated by commas | Its strings in line order: typed, it is strung again through them. |
| **Display cases** | — | the case shown | the weather cases (tick list; typed: names separated by `;`) | The cases it is drawn in, in every view; the first gives its own conditions in *Each section's own case*, the others are drawn beside it. Saved with the line. |
| **Display [°C]** | °C | its first display case's temperature | any | Its conductor temperature for display (e.g. at the time of a scan), in its own conditions; still air without ice when the case has none ([theory](../theory/structure-flexibility.md#each-section-in-its-own-case)). |
| **H [kN]** | kN | — | above 0 (a target) | Horizontal tension of its first span in each display case (`12.31 / 9.87`; *above RTS* where a span exceeds the wire's rated strength at its most tensioned support). One number typed is a **target** in the first display case: the condition giving it is found for the section alone; where the line's solve (shared strings or spacers, flexible structures) gives another value beyond the rounding, the message after Apply says the value reached ([theory](../theory/sagtension.md#a-target-typed-in-the-sections-table)). |
| **Max sag [m]** | m | — | above 0 (a target) | The largest sag of its spans in each display case; one number typed: a target, as H. |
| **Calculation** | — | Initial, FE | Initial, Creep, Load, Max Sag; RS or FE (`Creep RS`) | The wire condition it is solved in and the method ([Calculations](line-file.md#calculations-condition-and-method)); Creep and Load use Project › Criteria › Creep-Stretch. |
| **Bimetallic** | — | empty: its wire has no core | derived | The bimetallic model its wire is computed with above the knee point — the wire type's own, else the line's (Project › Criteria › Calculation options): *compression (default)* (the outer strands in compression without limit: the largest hot sag, on the safe side for clearances), *limited n MPa*, *bird cage* or *gap type*, those three followed by **— NOT ON THE SAFE SIDE** in red (their hot sag is smaller: the clearances can be smaller than shown); the default past the knee point in a case it is drawn in: *compression, past the knee — tension NOT ON THE SAFE SIDE* (its tension is the lowest of the models, about 1 % low). Hover: the whole note, as `ohl line` prints it, and the spans past the knee by case ([theory](../theory/sagtension.md#bimetallic-wires-above-the-knee-point)). |
| **Colour** | — | its phase's (dimmed) | `#rrggbb` | Display colour; every section of its conductor path takes it. |
| **Description** | — | none | free text | |
| **Local winds** | — | the case's wind everywhere | spans and factors: `2–4: 1.2; 6: 0.7` | Spans whose wind is the case's times a factor, in every case with wind ([Local winds per span](weather.md#local-winds-per-span), [theory](../theory/wirefe.md#local-winds-per-span)). |
| **Local ice** | — | the case's ice | as Local winds (`3: 1.5`) | Spans whose ice (and wet snow) is the case's times a factor ([theory](../theory/wirefe.md#local-ice-and-local-conditions)). |
| **Scanned** | local date and time | not read | derived | When its wires were scanned (2026-12-08): the first and last time stamp of the LiDAR points of the wire classes over its spans, in this computer's local time (its UTC offset said), or *no time stamps* — *out of date (files imported since)* before a time read before an import — as last read by **Checks › As-built wires… › 4 Time of scan** ([As-built wires](as-built-wires.md#4-time-of-scan)). To set its **Display [°C]** for the scan's condition; no weather case is made. |

Points and local winds (or ice) are changed one after the other: the
spans the factors name are those of the points as they are.

![The Sections table with only the stringing and model columns shown (16 hidden in Columns): S1 strung to 22.00 kN after creep, its initial tension 22.00 kN worked back; S2 clipped in with 4 lengths, nothing worked back; S3 by a catenary constant of 1500.0 m, its tension 23.95 kN; the bimetallic model of each, compression (default); Sag to the limits… greyed, no section selected](../images/tables/sections-models.png)

**Sag to the limits…** (in the table's bar) opens [Sag to the
limits](wire-tensions.md#sag-to-the-limits) for the sections selected
(⤴ on a row, Shift+⤴ adds one): the highest stringing tension of each at
which no span exceeds a wire tension rule, shown before Apply; greyed
while none is selected.

## The Jumpers table

Project › Sections › **Jumpers table**: one row per jumper. The same values
as [Edit on a jumper](tools-general.md#edit-on-a-jumper), whose window
also holds its suspension strings.

![The Jumpers table of the example line: id, from, to, cable, length, sag, temperature, bundle, spacing, EI, EI factor and the exit angle at its from end (the rest to the right)](../images/tables/jumpers.png)

![A jumper between two strain strings at an angle structure, leaving each clamp at its angle from the strain string's line turned towards the load, its sag below its ends](../images/tables/jumper-angles.svg)

*Angle from, Angle to and Sag.*

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Id** | — | refused | unique | Its name. |
| **From**, **To** | — | refused | `structure set` (`T3 2`), or a tap: `tap S1 P4` (a span point), `tap J2 K` (a point of a jumper) | Its two ends. |
| **Cable** | — | new rows: the section's at *From* | the wire library's types | Its wire: the loop's weight and stiffness. |
| **Length [m]** | m | give a sag | any (shorter than its ends' distance it cannot hang) | Its cut length ([clamped jumper](../theory/jumpers.md#clamped-jumper-an-elastic-rod)): longer, it hangs lower — less clearance below, more to the structure above. |
| **Sag [m]** | m | give a length | above 0 | Its sag in still air, cut to that once ([theory](../theory/jumpers.md#cutting-a-jumper-given-by-its-sag)). |
| **Temp [°C]** | °C | 20 | any | The temperature of the length or sag: in every weather case it lengthens and shortens with the temperature like the line's wires. |
| **Bundle** | — | its section's (dimmed) | 1 – 8 | Its own subconductors. |
| **Spacing [m]** | m | its section's (dimmed) | above 0 | Its subconductor spacing. |
| **EI [N·m²]** | N·m² | estimated from the wire with the factor (dimmed) | 0 or more (0: hinged ends) | Its bending stiffness: stiffer, a rounder loop that sags less between its clamps ([theory](../theory/jumpers.md#clamped-jumper-an-elastic-rod); 0: [one catenary element](../theory/jumpers.md#hinged-jumper-one-catenary-element)). |
| **EI factor** | — | its [route's](route-parameters.md), else the project's (0.2); the cell's hover says whose | 0.01 – 1 | The estimated EI as this share of the wire's solid-bar stiffness ([default](default-values.md#jumper)). |
| **Angle from [°]**, **Angle to [°]** | ° | its [route's](route-parameters.md), else the project's (30); the cell's hover says whose | any (0 – 45 usual; 0: along the string) | The angle it leaves each clamp at, from the strain string's line, turned towards the load (drawing above): larger, steeper out of the clamps, a deeper loop, other clearances to the structure. |
| **Rigid** | — | no | yes, no | Yes: a tube or bar, straight between its clamps, no length or sag ([theory](../theory/jumpers.md#rigid-jumpers)). |
| **Helping strings** | — | — | derived | The suspension strings and posts holding it: structure, wire point, where along, clamp length (edited in its window; [theory](../theory/jumpers.md#support-clamps-a-rod-with-rigid-pieces)). |
| **Description** | — | none | free text | |

## The Span points and loads table

Project › Sections › **Span points and loads table**: one row per point on
the sections' spans and on the jumpers, and one per spread load. Points
and spreads are added with the [Add on span](tools-wires.md#add-on-span)
tool (+ Add row is greyed); their values are typed here. Deleting a
point deletes the spacers clamped and the jumpers hanging on it, and the
spreads ending on it (confirmed).

![The Span points and loads table of the example: the spacer's two points, a body, a marker ball and a spread with its two points, each with its section, span, kind, label, place and load](../images/tables/span_objects.png)

![A span from its back structure to the next: a point at 0.25 of the span, a marker ball at 120 m with its load in N, and a spread from its start point to its end point with its load in N/m](../images/tables/span-point-at.svg)

*At, End and Load.*

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **On** | — | — | derived | Its section, or its jumper. |
| **Span** | — | — | derived | The span of the section (1 = first; — on a jumper). |
| **Kind** | — | — | derived | A bare point; a point with its object (body, tap clamp, spacer clamp or clamp, with its library type); or a spread. |
| **Label** | — | refused | unique on the section (jumper) | A point's: relabelled, its spreads, spacers and taps follow. |
| **At** | —, m or `st.` m | refused | on a span: `0.25` (fraction 0 – 1), `120 m` (from the back structure), `st. 1520 m` (a station on its alignment; one in a gap of the equations is refused); on a jumper: `0.25`, `3 m along`, `2.5 m` (from its *From* clamp); a spread: its first point | Where the object's weight, ice and wind act: the sag under it and the clearance there ([point loads](../theory/sagtension.md#point-and-distributed-loads), [FE](../theory/wirefe.md#point-loads-marker-balls-and-other-bodies)). |
| **End** | — | — | a point of the same span | A spread's last point. |
| **Load [N]** | N; a spread N/m | kept | 0 or more (a spread: any, downward positive) | An object's weight (one object's when on each subconductor); a spread's load per metre: more sag, more tension. |
| **Shape** | — | point | point, sphere, cylinder, box, areas | An object's shape: the area the wind blows on and ice grows on ([wind](../theory/wind.md#strings-objects-spacers-jumpers-posts)). |
| **Size 1 [m]** | m (areas: m²) | the shape's default: sphere 0.6, cylinder 0.25, box 0.3, areas 0.1 | 0 – 100 | Sphere and cylinder: diameter; box: along; areas: wind area. |
| **Size 2 [m]** | m (areas: m²) | cylinder 0.6, box 0.2, areas 0.2 | 0 – 100 | Cylinder: length; box: across; areas: ice surface. |
| **Size 3 [m]** | m | box 0.4 | 0 – 100 | A box's height. |
| **Axis** | — | along | along, across, vertical | A cylinder's axis: along the wire, across the line, vertical. |
| **Drag** | — | 1 | 0.01 – 5 | The drag coefficient on its wind area. |
| **Load on** | — | bundle | bundle, each | On the whole bundle, or one on each subconductor (a spread's load, an object's weight, ice and wind; drawn on each; [On a bundle](../theory/line-objects.md#on-a-bundle)). |

An object changed from its type has its own values (the type's name
stays in *Kind*). The ranges are the [Add on span](tools-wires.md#add-on-span)
window's.

## The Point and spread load types table

Project › Sections › **Point and spread load types table**: the templates
shipped with OpenOHL and the project's own types, which the Add on span
tool offers. A template changed (or a type added) is kept as the
project's own, in the project's library file; the project's copy deleted
brings the template back; a template itself stays.

![The Point and spread load types table: the shipped templates — marker balls, a light, a bird diverter, a weight, a tap clamp, a spacer clamp, two spreads — with their kind, weight, shape and sizes](../images/tables/load_types.png)

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Id** | — | refused | unique; typed in new rows only | Its id. |
| **Source** | — | — | derived | *template* (shipped) or *project* (its own; a template changed becomes one). |
| **Name** | — | none | free text | The name shown in the Add on span tool. |
| **Kind** | — | refused | body, tap clamp, spacer clamp, clamp, spread | A body hangs on the wire; a **tap clamp** is where a jumper starts; a **spacer clamp** an interphase spacer's end; a **clamp** either; a **spread** a load along the wire ([Tap clamp or spacer clamp](../theory/line-objects.md#tap-clamp-or-spacer-clamp)). |
| **Weight [N]** | N | kept | 0 or more | A body's or clamp's weight (one object's when on each subconductor). |
| **Shape** | — | point | point, sphere, cylinder, box, areas | As in Span points and loads. |
| **Size 1 [m]**, **Size 2 [m]**, **Size 3 [m]** | m (areas: m²) | the shape's default, as in Span points and loads | 0 – 100 | As in Span points and loads. |
| **Axis** | — | along | along, across, vertical | A cylinder's axis. |
| **Drag** | — | 1 | 0.01 – 5 | Drag coefficient. |
| **Clamp length [m]** | m | none (0) | 0 or more | A clamp's length along the wire: the wire is straight through it. |
| **Load [N/m]** | N/m | refused (a spread) | any (downward positive) | A spread type's load. |
| **Description** | — | none | free text | |
| **Load on** | — | bundle | bundle, each | On the whole bundle or one on each subconductor (the tap and spacer clamp templates: each). |

A type changed here changes new objects only: the objects already on the
spans keep their values (their row in Span points and loads).

## The Spacers table

Project › Sections › **Spacers table**: one row per interphase spacer (added
with Add string between two span points; + Add row is greyed), with its
force and state in the weather case shown. The same values as [Edit on a
spacer](tools-general.md#edit-on-a-spacer).

![The Spacers table of the example: spacer SP1 between the span points M of two sections, its weight, compression limit, force and state](../images/tables/spacers.png)

![Two conductors of one span with an interphase spacer between a span point on each: its ends a and b, its length, its force](../images/tables/spacer.svg)

*a, b, Length and Force.*

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Id** | — | — | derived | Its id. |
| **a**, **b** | — | — | derived | Its ends: section and span point. |
| **Insulator** | — | its own values | the insulator assemblies | An assembly fills in its weight, wind area, stiffness and length. |
| **Length [m]** | m | the distance between its ends where the wires hang at stringing | 0.01 – 100 | Shorter than that: it pulls the wires together; longer: pushes them apart. |
| **Weight [N]** | N | 0 | 0 or more | Half at each end: the wires sag a little more there. |
| **Wind area [m²]** | m² | 0 | 0 or more | The wind on it, half at each end. |
| **EA [N]** | N | the project's (5·10⁷) | 1 or more | Axial stiffness ([truss element](../theory/wirefe.md#truss-elements); [default](default-values.md#spacer)). |
| **Compression [N]** | N | tension only (slack when pushed) | 0 or more | The compression it may take; beyond it the state says so (flagged, not limited). |
| **Force [N]** | N | — | derived | Its axial force in the weather case shown, tension positive ([theory](../theory/line-objects.md#tap-clamp-or-spacer-clamp)). |
| **State** | — | — | derived | In the case shown: *ok*, *slack*, or *over its compression limit*. |
| **Description** | — | none | free text | |

Force and State follow the weather case shown (View › Display weather
cases): show another case to read them there; Checks › String checks and
the clearance checks take the spacers in their own cases.

## The Electrical systems table

Project › Sections › **Electrical systems table**: one row per electrical
system — the voltage, frequency, phases and currents the sections of a
conductor path carry.

![The Electrical systems table of the example line: id, name, kind, kV, max kV, insulation, Hz, phases, line codes, colour and sections of its system](../images/tables/systems.png)

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Id** | — | refused | unique | Its id; renamed, the sections follow. |
| **Name** | — | none | free text | |
| **Kind** | — | refused | AC, DC | |
| **kV** | kV | refused | above 0 | Nominal voltage between phases (DC: pole to earth): the electric field and the rules by voltage take it ([theory](../theory/electric-field.md#the-voltage)). |
| **Max [kV]** | kV | not given (none is filled in) | at least the nominal | The highest operating voltage: the electric field and the conductor surface gradient are computed at it; without it at the nominal, a lower field, said as not on the safe side in their results ([theory](../theory/electric-field.md#the-voltage)). No other check reads it. |
| **Insulation** | — | high (dimmed) | high, low | Read by Internal clearances only: a rule with the condition *insulation low* (or *high*) applies to the conductors of the systems of that level ([rules](internal-clearances.md#every-field-of-a-rule)); no values of a standard are attached to it. |
| **Hz** | Hz | none (DC) | a number | Frequency (AC). |
| **Phases** | — | refused | at least one label, separated by spaces (`L1 L2 L3`) | The phase labels; their angles are kept by position. |
| **Line codes** | — | by place | per phase: `-` solid, else dots and dashes (`- .- .--`) | How each phase is drawn when wires are coloured by system (Project › Sections › Display options); fewer: the rest by place. Display only. |
| **Colour** | — | by its place (dimmed) | `#rrggbb` | Display colour when wires are coloured by system. |
| **Sections** | — | — | derived | Sections given this system. |
| **Description** | — | none | free text | |
| **Owner** | — | none | free text | Who owns it (the phase plan's table of circuits). |
| **Number** | — | none | free text | Its number in the register of the system's owner (the phase plan). |
| **A** | A | none | 0 or more | Operating current, A rms per phase (shared by a bundle's subconductors): the default current of its circuits in Thermal rating and the Magnetic field, where a current typed there overrides it ([thermal](../theory/thermal.md#heat-balance), [magnetic field](../theory/magnetic-field.md#currents)). |

## The Conductor paths table

Project › Sections › **Conductor paths table**: one row per conductor path,
made from the connections — sections joined by jumpers or a shared
attachment. Rows are neither added nor deleted here: they follow the
line. A value typed in a row goes on **all the path's sections** (listed
to confirm). Nothing physical changes: these are the names and
directions the fields, the phase plan and the rules between circuits
read.

![The Conductor paths table of the example line: each path with its circuit, phase, system, starts, ends, sections, jumpers and colour; ⬌ at the left of each row](../images/tables/circuits.png)

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Path** | — | — | derived | P1, P2…: one per conductor path, counted from the connections. |
| **Circuit** | — | none | a name; *mixed: …* when its sections differ | The circuit it is in, for all its sections; a new name makes a circuit (Circuits table). A circuit's other, unconnected path of the same phase is refused. |
| **Phase** | — | none | free text | The phase label, for all its sections. |
| **System** | — | earthed | the line's systems | The electrical system, for all its sections. |
| **Starts** | — | refused | its ends (tick list): at least one start and one end | Its ends where power flows in; what the magnetic field's directions of the currents and the phase plan read. |
| **Ends** | — | — | derived | Its other ends, along it (a path with taps has several). |
| **Sections** | — | — | derived | Its sections, from its starts. |
| **Jumpers** | — | — | derived | Its jumpers, from its starts. |
| **Colour** | — | its phases' | `#rrggbb` | Display colour for all its sections, and its jumpers that have a colour of their own. |

**⬌** on a row reverses the path on Apply: its starts become its ends and
back, its jumpers turn to point along it.

## The Circuits table

Project › Sections › **Circuits table**: one row per [circuit](line-file.md#circuits)
— the conductor paths that form one circuit, e.g. the three phases of
*North*. Every Apply is one command. Files written before circuits were
objects are read into one circuit per name on their sections, results
unchanged. In a project (session schema 7, 2026-12-10) each circuit —
and each electrical system, structure group and circuit start — is an
object of its own: an Apply changing one circuit changes that object
only, so it is applied without reading the whole line again, and two
users changing different circuits keep both.

![The Circuits table of the example line: id, name, system, members, phases, sections and notes of its circuits](../images/tables/circuit_list.png)

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Id** | — | refused | unique | Its id (`--circuits` takes it or the name). |
| **Name** | — | refused | unique | What its sections give; renamed, they follow. Circuits are never merged by a name: they become one only when connected (a jumper, a wire strung through). |
| **System** | — | not said | the line's systems | The system its paths are of; a path of another system is refused. |
| **Members** | — | none (an empty circuit is allowed) | its conductor paths, each by its first section | A section typed takes its whole path. A path in another circuit: take it out there in the same Apply, or use *Assign to circuit…* in Properties, which moves it. Two paths of one phase that are not connected are refused. |
| **Phases** | — | — | derived | Its paths' phases. |
| **Sections** | — | — | derived | Its sections. |
| **Notes** | — | — | derived | No conductor path (allowed), or what contradicts the connections (files written before). |
| **Description** | — | none | free text | |

A circuit deleted leaves its paths in no circuit (confirmed).

## The Routes table

Project › Terrain › **Routes table**: one row per route, a path of the line
made of alignments. See [Routes and
alignments](desktop-app.md#routes-and-alignments). A route whose results
are out of date (a tower it shares changed by a user working without
it) is said above the table.

![The Routes table of the example line: its routes with their alignments, structures and sections](../images/tables/routes.png)

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Route** | — | refused | unique | Its id; renamed, its alignments and structures follow, and so do its [own library releases](versions.md#a-route-renamed-deleted-or-made-anew), the working sets and the mark *out of date*. |
| **Name** | — | none | free text | Display name. |
| **Alignments** | — | — | derived | Its alignments in order (Alignments table: their route). |
| **Structures** | — | — | derived | Structures on it. |
| **Sections** | — | — | derived | Sections on it. |
| **Description** | — | none | free text | |

## The Alignments table

Project › Terrain › **Alignments table**: one row per alignment, each on
one route, in their order. Above the table: **+ New route…** and
**Create the route** (an alignment needs a route; with none, the table
says so). Right-click ⤴: **Reverse this alignment** (its points in the
other order; greyed while it has station equations). The stations are
explained in [Stations](tools-alignments.md#stations-start-station-station-equations-reversing-an-alignment).

![The Alignments table of the example line: alignment, name, route, order, points, start station and station equations; above it + New route and Create the route](../images/tables/alignment_list.png)

![An alignment of four points: stations from its start station 1250, a station equation 1500 = 1600 at its second point, then on from 1600](../images/tables/stations.svg)

*Start station and Station equations.*

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Alignment** | — | refused | unique | Its id; renamed, nothing else changes. |
| **Name** | — | none | free text | Display name. |
| **Route** | — | refused | the line's routes | The route it belongs to (one). |
| **#** | — | refused | a number; `3.5` goes between 3 and 4 | Its order along the routes. |
| **Points** | — | — | derived | Its points (Alignment points table). |
| **Description** | — | none | free text | |
| **Start station [m]** | m | 0 | `1250` or `1+250` | The station of its first point: every station shown and typed along it starts there ([stations](../theory/measurements.md#stations)). |
| **Station equations** | — | none | `back = ahead`, in order along it: `1250 = 1300; 2000 = 1900` | Breaks in its stationing: where the station shown reaches *back* it goes on from *ahead*. A place typed in a gap is refused. |

Stations change how places are shown and typed (span points, the
staking table, the profile's axis); no calculation result changes.

## The Alignment points table

Project › Terrain › **Alignment points table**: one row per point and
alignment it is on (its place there), and one for a point on no
alignment. Above the table: **Alignment** chooses the rows shown (*all*,
one alignment, *(on no alignment)*). The profile view follows these
points. Deleting a row deletes the point: it comes off every alignment,
the others keep their order.

![The Alignment points table of the example line: alignment, order, point, E, N, z, structure, also on; above it the Alignment choice](../images/tables/alignments.png)

| Column | Unit | Empty | Allowed | What it holds — and what changes |
|---|---|---|---|---|
| **Alignment** | — | on no alignment | an alignment; a new name makes one | The alignment of this row: another moves the point there, none takes it off (it stays). |
| **#** | — | refused | a number; `3.5` goes between 3 and 4 | Its place on that alignment: the alignment's course, so the profile and the stations. |
| **Point** | — | refused | an id; typed in new rows only | Its id; a new row with an existing id puts that point on the alignment too (shared: a junction). |
| **E [m]**, **N [m]**, **z [m]** | m | refused | any | Its coordinates ([conventions](../theory/conventions.md#coordinate-conventions)); a point tied to a structure follows the structure. |
| **Structure** | — | free | the line's structures | Tied under this structure: it follows it. |
| **Also on** | — | — | derived | The other alignments it is on, with its place there. |
| **Description** | — | none | free text | |

The same values as [Edit on an alignment
point](tools-general.md#edit-on-an-alignment-point).

## The Weather cases table

Project › Criteria › **Weather cases**: every weather case of the project,
one row each, with **Add the default cases…** above it. It has its own
page, opened by its **Weather cases table: user guide ↗**: [The Weather
cases window](weather-cases-window.md) — every column (**#**, **Name**,
**Description**, **Tags**, **Air density factor**, **Wind velocity**,
**Wind pressure**, **Ice thickness**, **Ice density**, **Ice load**,
**Wire temp**, **Ambient temp**, **Wind direction**,
**Least local ice**) and where each
value is used.
