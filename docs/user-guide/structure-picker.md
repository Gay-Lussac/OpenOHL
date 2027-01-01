# Structure picker

*Built, in active development (not approved yet).* A window to choose a
**structure type** of the project's structure library, with a drawing of
each. It opens from the **type** button of a structure's window ([Add
structure](tools-structures.md#add-structure), Edit), from the type cells
of the Structures table, and from [Replace
structure](tools-structures.md#replace-structure); its title says for what
(*Structure type — T9*, *Replace structure T3 — the new structure type*).
On the left a table of the types, on the right the type selected drawn and
described. **Choose** takes it (with an extension where the caller has
one); **Cancel** changes nothing. **Structure picker: user guide ↗** opens
this page.

![The structure picker on the example line: the filter at the top with 7 of 7 types, the table of types with id, name, kind, level, sets / wires, height, extensions, description and used; type-02 selected and drawn on the right in front and side views, its name, level 1, its sets, wire points and height, level 3 full design, No extensions, and Choose and Cancel at the bottom](../images/structures/structure-picker.png)

## The window, control by control

| Control | Default | What it does |
|---|---|---|
| **Structure picker: user guide ↗** | — | Opens this page. |
| **Filter** | the words typed last (kept until OpenOHL closes) | Keeps the types having **every word** typed in their id, name, kind or description (any case). It has the keyboard when the window opens. **×** clears it; beside it, how many types are shown (*4 of 12 types*). |
| the **column titles** | sorted by **id**, rising | A click sorts by that column; again: the other way (⏶ ⏷ show which). Their meaning is on hover and [below](#the-table). |
| a **row** | the structure's type in use, selected and in bold | A click selects the type (drawn on the right); a **double click** chooses it at once. The first row, **(no type: points given in the structure window)**, is offered where a structure may have none (not for Replace structure) and while the filter is empty. |
| **Front · side** / **3D** | Front · side | The drawing: the type seen across the line (front) and along it (side), at one scale, the feet on the ground; or, with a GPU, in **3D** (drag turns it, the wheel zooms, a double click fits it). Without a GPU only the two views are offered. |
| **Extension** — **(base)**, *each extension* | the caller's extension, else (base) | Where the caller places the structure (Add structure, Edit, the Structures table, Replace): the base or one of the type's height extensions (hover: the height it adds to every point). A type without extensions says *No extensions*; choosing another type without the extension chosen goes back to the base. |
| **Choose** | — | Takes the type selected and its extension (also **Enter**, or a double click on a row). Greyed out with nothing selected. |
| **Cancel** | — | Nothing changes (also **Escape**, or closing the window). |

A table of many types scrolls; the buttons stay in view.

Where the structure's route, or the branch worked on, takes a [release of its
own](library-editors.md) of the structure types, each type is offered as that
release has it: its extensions, its height, its drawing. The structure window says
below the type which version is taken, and offers the extensions and the feet of
that version (since 2027-01-01; built, in active development, not approved yet).

On routes that hold **different versions** of the type, the structure window offers
the extensions of the version the structure is drawn as. Where another of its
versions does not have the one chosen, a red line under the field names it (*no +9
in type-02 (the model's library)*; a click opens the whole text). **Apply** is
refused while the routes differ: pin those meeting there to one release, or choose
an extension each version has.

## The table

| Column | Unit | What |
|---|---|---|
| **id** | — | The type's id (what the structures name). |
| **name** | — | The type's name. |
| **kind** | — | Lattice, pole, portal or other. |
| **level** | — | Its [detail level](structure-library.md#detail-levels), worked out from what its file holds: 1 stick figure, 2 outline (members or body lines), 3 full design, 4 joint details (every member end detailed, no provisional bolt). |
| **sets / wires** | — | Its sets of wire points / its wire points. |
| **height** | m | Of its highest point above its feet. |
| **extensions** | — | The height extensions it can be placed with. |
| **description** | — | The notes at the top of its file, else where it comes from (hover: all of it). |
| **used** | — | How many structures of the line have this type. |

## The type selected

Under the drawing: its full name, id and kind; its description and source;
its sets, wire points and height and how many structures use it; its
**level** (*Level 1 — stick figure*) and, in small letters, what it lacks
for the next level (*For level 3: 12 member(s) without a section*); its
extension choice. In the drawing (front and side): members and body lines,
the strings in blue, the attachment points (where strings hang) in orange,
the wire points in blue.

Nothing is computed here: the picker only chooses. What a type is and what
its levels mean: [Structure and insulator
libraries](structure-library.md#structure-types-ohls).
