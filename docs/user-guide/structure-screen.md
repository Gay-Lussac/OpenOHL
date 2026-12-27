# The structure screen

*Built, in active development (not approved yet).* A structure's
**attachment points**, **strings** and **wire points with their sets**, in
tables on the left, beside the structure **in 3D** on the right. The **Edit**
tool on a structure (or a click with it) and **Strings and points…** in a
structure's properties open it: for a typed structure, its **type** on the
Structure library page (**Structure**, next to **Fields**); for a structure
without a type, the **Structure editor**. Drag the divider between the two
halves (it starts at about 45/55 and keeps its place while the program
runs). **Structure screen: user guide ↗** opens this page.

Only the basics are edited here: the attachment points, the strings
(insulator, length, weight, compression, strain) and the wire points with
their sets; the structure's name, type, extension and height adjustment
are in its properties and its **Placement…** window. The body — joints,
members, sections, materials, supports, generators, the pole, extensions —
and the design (load cases, analysis) are drawn in the view for context
and edited in [OHL-Structure](structure-app.md).

![A structure type on the Structure library page, Structure chosen: the type ext-02, level 3 full design, 2 attachment points, 2 strings, 2 wire points, 2 sets, used by no structure of the line, Open this type in OHL-Structure…; the body's 46 joints and 178 members; snap, + Attachment point, the string length with One string and Two strings to one wire point, Link, rigid links, Delete…, Fit; the Attachment points table with x, y, z and joint; the lattice tower in 3D with the attachment points A1 and A11 in orange, the wire points W1 and W11 in blue and the compass under it](../images/structures/structure-screen-type.png)

*A structure type on the Structure library page (the example's level-3
type).*

![The Structure editor of structure T2, a structure without a type: Apply, Revert, Make it a type…, Make it a structure file and edit it…; level 1 stick figure, the counts, structure T2 of the line; snap, + Attachment point, Link, rigid links, Delete…, Fit; the tabs Attachment points, Strings and Sets; the stick figure in 3D with A1, A11, W1 (set 1) and W11 (set 11)](../images/structures/structure-editor.png)

*The Structure editor of a structure without a type (no Wire points tab:
the wire points follow their strings).*

## The screen, control by control

Top to bottom, left to right.

| Control | Unit | Default | Allowed | What it does |
|---|---|---|---|---|
| **Apply**, **Revert** (Structure editor) | — | — | with changes | **Apply** puts the changes on the line's structure as one command (one undo); **Revert** goes back to the structure as it is. Nothing changes on the line until Apply. |
| **Make it a type…**, **Make it a structure file and edit it…** (Structure editor) | — | — | — | Saves the structure as a structure type of the project and gives the structure that type ([below](#a-structure-without-a-type)). |
| **Structure screen: user guide ↗** | — | — | — | Opens this page. |
| the **top line** | — | — | read only | The [detail level](structure-library.md#detail-levels) worked out from the file, the counts of attachment points, strings, wire points and sets, how many structures of the line use the type (they follow when it is saved); below it, how many joints and members the body has. |
| **Open this type in OHL-Structure…** (a type) | — | — | — | The type in [OHL-Structure](structure-app.md), without the line's loads ([below](#open-in-ohl-structure)). |
| **snap** | m | 0.05 | 0 – 5 (0: none) | A dragged point snaps to this grid, or onto a joint near the pointer. |
| **+ Attachment point** | — | — | — | A free attachment point: mirrored across from the point picked, else at the top of the centre. |
| **string** (a type) | m | 4.00 | 0.05 – 50 | The length of the strings the two presets hang. |
| **One string**, **Two strings to one wire point** (a type) | — | — | an attachment point picked (two for the second) | Hang a string of that length from the point picked (or two strings from the two picked) to a new wire point; its set is put by hand in **Sets**. |
| **Link** | — | — | — | The Link tool: click an attachment point, then a ringed attach joint ([below](#how-it-works)). |
| **rigid links** | — | on | — | Shows the rigid links — magenta rods from a joint to an attachment point at an offset. |
| **Delete…** | — | — | something picked | Lists everything that goes with what is picked (a point: its strings) and asks. |
| **Fit** | — | — | — | Shows the whole structure. |
| **Attachment points**, **Strings**, **Wire points** (a type), **Sets** | — | Attachment points | — | The table shown on the left ([The tables](#the-tables)). |
| the **3D view** | — | — | — | x to the right of the line (red), y ahead (green), z up (blue), the compass under the structure in the project's [angles](angles-around-structures.md). Drag to turn, right-drag to pan, the wheel to zoom; a click picks, a drag moves a point ([below](#how-it-works)). |

## The tables

| Table | Column | Unit | Allowed | What it is |
|---|---|---|---|---|
| **Attachment points** | *name* (a click: **Link to a joint…**, **Unlink**) | — | — | Where strings hang on the structure. |
| | **x**, **y**, **z** | m | — | Where it is in the structure's axes; a point on a joint stays on it, its offset follows. Moving one takes its strings' wire points along. |
| | **joint** | — | the attach joints | The joint it is on (the point moves there — not on it: asked, onto the joint or its position kept). |
| | **offset x, y, z**, its **length** | m | typed for a point on a joint | The point's offset from its joint: a rigid link whose moment arm the structure takes ([theory](../theory/structures-fe.md#attachment-points-rigid-links-and-joints-on-members)). |
| | **linked** / **own joint**, strings | — | read only | On a joint of the body, or on no member (its load reaches no member — orange when the type has members); how many strings hang from it. |
| **Strings** | **hangs from** | — | an attachment point, or another string's wire point | What it hangs from ([Strings hanging from strings](../theory/wirefe.md#strings-hanging-from-strings)). |
| | **wire point** | — | — | Where it ends; another string's: two strings to one wire point. |
| | **kind** | — | suspension, strain | Suspension: the wire runs through its set; strain: the wire ends there. |
| | **assembly** | — | the insulator library's, or none | Its length, weight, wind area and limits come from the entry, read-only here (edited in the library only); a value the file keeps that differs is shown as a warning. |
| | **length** (no assembly) | m | 0.01 – 50 | From its top to its wire point. |
| | **angle** from straight down | ° | 0 – 180 | 0° hanging, 90° level, 180° straight up (a post). |
| | **direction** in plan | ° | 0 – 360 | Clockwise seen from above, in the project's [angles](angles-around-structures.md). With the length and the angle it **places the wire point**. |
| | **weight**, **wind area**, **compression** (no assembly) | N, m², N | 0 – 10⁶, 0 – 100, 0 – 10⁷ | Hang on the wire in the solve; the wind area takes the wind; the compression a post may take. |
| | **ratings** | — | not stated, failing loads, design values | What its ratings (load, a post's cantilever and compression) are (`ratings`, version 37, 2026-12-08): failing loads are divided by the rule's strength factor in OHL-Design's [String checks](string-checks.md#what-is-assumed), design values compared as given; not stated: read as failing loads (its assembly's shown where it states none). |
| | **Save to library**, **🗑** | — | — | Writes the string as an assembly of the insulator library; deletes it (its wire point with it when nothing else is on it). |
| **Wire points** (a type) | position, strings, set, counterweight | m, —, —, N | counterweight 0 – 10⁶ | Placed by their string(s) (typed only for one no string reaches: fixed); the strings holding it and hanging from it; its set; a counterweight hung there. |
| **Sets** | **set** | — | 1 – 99 999, unique on the structure | Where a wire is strung: its number (typed by you). On a structure (Apply), a set renumbered takes the sections and jumpers strung there along. |
| | **wire point**, **kind**, **🗑** | — | — | The wire point it is on (moved with this list), its kind from its string, take it off. **+ Set on wire point…** puts one (the next free number) on a wire point without a set. |

Under the Strings table: **+ New string** (hangs one from the point picked,
the length given, to a new wire point), **From the library…** (an assembly
of the library there), **Insulator assemblies library…** (the library, to import,
export, edit or delete assemblies). The file's other fields are in
**Fields**. Hover a column title for what it means.

![A string seen from the side and from above: the angle from straight down measured from the vertical below its attachment point (0° hanging, 90° level, 180° up), and the direction in plan measured clockwise from ahead (with ahead at 0°: right 90°, back 180°, left 270°); its length and the two angles place the wire point](../images/structures/string-angles.svg)

*A string's length and its two angles place its wire point; there is no
"ahead" or "back" string — the angles alone say where it points.*

## How it works

- The top line gives the **level** worked out from the file ([detail levels](structure-library.md#detail-levels)), the counts of attachment points, strings, wire points and sets, how many structures of the line use the type (they follow when it is saved) and **Open this type in OHL-Structure…**; below it, how many joints and members the body has.
- **In the view** (x to the right of the line red, y ahead green, z up blue, 0;0 at the centre, the ground grid at the level of its feet): drag to turn, right-drag to pan, the wheel to zoom, **Fit** to see it whole. A click picks an attachment point (orange) or a wire point (blue, with its set), or a **rigid link** (a magenta rod from a joint to an attachment point at an offset: it picks its point, and the view writes its joint, offset and length; **rigid links** ticked shows them); **Shift + click** picks another. Joints and members are not picked here: members with a section are steel grey, without one (sticks) sand-coloured; supported joints green, attach joints orange (ringed). A member clicked on a structure of this type in the line's 3D view is shown picked here.
- **Drag** an attachment point or a wire point to move it, in the plane facing you; it snaps to the **snap** grid (default 5 cm; 0: none) or onto a joint near the pointer. A point on a joint keeps its joint: the drag changes its **offset** from it (the joint does not move); released on another **attach joint**, it is **relinked** there, at no offset. A point that is its own joint moves (released on a joint: linked to it). **Dragging keeps the strings' lengths** ([what the strings do](#what-a-drag-does-to-the-strings), the same here, in a structure's **Edit** window and in the line's 3D view): a dragged attachment point takes everything hanging from it along; a dragged wire point turns its string about its attachment point (not snapped), and the screen writes the string's length and angles. No drag and no key changes a length: a string's length is its library entry's.
- **Link** (the screen's Link tool; held too while the hotbar holds **Link attachment point**): click an attachment point, then a ringed joint — on the joint (within 1 mm) the point is linked at once; farther, a window asks, as OHL-Structure and the Link and Move attachment point tools do (2026-11-16): **Move the point onto the joint** (the default: the point and its strings move there, no offset) or **Keep its position** (its distance kept as its offset); **Link** (Enter) applies it as one change, **Cancel** (Escape, or closing the window) changes nothing. The joint under the pointer shows the offset and its moment arm. Only **attach joints** are ringed and take a link (2026-10-21); another joint under the pointer says *not an attach joint: set its kind to attach in OHL-Structure*. A joint is an attach joint only while attachment points are on it: the joint a point leaves (moved, unlinked, deleted) goes back to its plain kind when its last point is gone (2026-11-16). A click or Escape cancels.
- **Drag handles in the line's 3D view.** While a structure's screen is open (the Structure editor of a structure without a type, or its type on the Structure library page) and that structure is selected (or one of its strings, wire points or points), the line's 3D view shows **handles** on it: its attachment points (orange), its wire points (blue, where the tables put them — before stringing) and, for a type with a body (levels 2 and 3), its joints (grey squares). The pointer over a handle enlarges it and writes its name and its coordinates in the structure's axes (x across, to the right looking ahead; y ahead; z up from its base). In the Minecraft scheme too, with the mouse free: a press on a handle drags it instead of capturing the mouse.
  - **Drag** an attachment point or a wire point to move it. Free, it moves in the plane facing you. While dragging, **X**, **Y** or **Z** hold it on that axis of the structure (a line in red, green or blue shows the axis), **Shift + X / Y / Z** in the plane across that axis; the same key again frees it. It snaps onto another point, wire point or joint of the structure near the pointer, else to the screen's **snap** grid (default 5 cm; 0: none), in the directions it may move; hold **Alt** to move it without snapping. Beside it the view writes where it is (x, y, z in the structure's axes), how far it moved, what it is held to and what it snapped onto. **Esc** cancels the drag: nothing changes. The camera keys do not fly the view during a drag.
  - <a id="what-a-drag-does-to-the-strings"></a>**What a drag does to the strings** (decided 2026-11-18; the same in the structure screen and a structure's **Edit** window): the strings **keep their lengths**.
    - A **wire point** dragged **turns its string about its attachment point**: the string keeps its length and its attachment point, the wire point goes where the string reaches nearest the pointer. It is not snapped then, and beside it the view writes the string's length and its angle from the vertical, across and along the line (*lengths kept: S1 3.500 m, 12.0° from the vertical (across +11.6°, along −3.1°)*). Held by two strings from two points (a **V**), it goes round the circle both legs reach; held by **three strings or more** (their points not in one line) it cannot move without changing a length: the view says so (*wire point W2 is held by 3 strings (S2, S3, S4): it cannot move without changing a length*) and nothing moves.
    - An **attachment point** dragged takes **everything hanging from it** along by the same displacement: its strings keep their length and direction, and so does what hangs below (a string hanging from a wire point). A **V** whose other leg hangs from a point not dragged turns about that point instead: both legs keep their lengths, the wire point goes where they meet nearest to where the dragged leg takes it, and the status bar says so (*wire point W2 also held by a string from a point not moved: turned about it, every string keeping its length*); where the legs cannot meet any more the drag is refused, said.
    - What **hangs below** a wire point that moves (a string from it, as typed in the string window) moves with it by the same displacement, keeping its length and direction.
    - **No drag changes a length**, whatever key is held (decided 2026-11-18): a string's length is its library entry's — another length is another entry, chosen for the string.
  - Released, the change is **one command** (one undo), as typing it would be: an attachment point takes its new place (as in the Attachment points table), the wire points moving with it theirs (whether given by their string's length and direction or by their own position). A point or wire point that comes from the structure's **type** becomes the structure's **own**, over its type's — the status bar says so (*point A1, wire point W1, string S1 now the structure's own, over its type's*: a point of the type takes the wire points that follow it, with their string windows, as the structure's own too); a wire point takes the strings and wire points of its string window with it, as that window does. The type's file is not changed. The line is solved again as after any edit, and the Structure editor shows the structure as it is now.
  - **Attachment points and their joints**: a point of a structure with a type keeps its joint while dragged — its **offset** from it changes (the status bar writes the joint and the offset, its length and moment arm); **released on an attach joint** (snapped onto it), it is **relinked** to that joint at no offset (another joint takes no link: the point keeps its own). The joints shown are those of its type.
  - **Not dragged**: joints — they are shown, and edited in [OHL-Structure](structure-app.md) only; the status bar says so (*joint J1 is not dragged here: joints are edited in OHL-Structure only*). A drag also waits while the Structure editor has changes not applied, or while a window editing that structure (its strings, its placement) is open — apply or cancel them first (the drag would not keep them).
- **A click in the view shows the row** (2026-11-21): an attachment point its row in **Attachment points**; a **wire point** the row of **the string ending there** in **Strings** — a wire point follows from its string, so the string is what is edited (where two strings meet, the first); only a wire point no string ends at shows its row in **Wire points**.
- **+ Attachment point** adds a free one (mirrored across from the point picked, else at the top of the centre); the **One string** and **Two strings to one wire point** presets hang a string of the length given from the point picked (or two strings from the two picked) to a new wire point — its set is put by hand in **Sets** (only structure templates number sets themselves); **Delete…** lists everything that goes with what is picked (a point: its strings) and asks.
- **Tables**, what hangs on the structure:
  - **Attachment points** — where strings hang on the structure: where it is (typed: a point on a joint stays on it, its offset follows — the link follows edits, 2026-10-21), its **joint** (chosen among the attach joints: the point moves there — not on it, asked as with Link: onto the joint or its position kept, 2026-11-16), its **offset** x, y, z from the joint (typed for a point on a joint), the offset's **length**, **linked** (on a joint of the body) or **own joint** (on no member: its load reaches no member — orange when the type has members), how many strings hang from each. A click on a name: **Link to a joint…** (the Link tool on it), **Unlink** (it keeps its place, standing alone, linked to no joint). Moving one takes its strings' wire points along.
  - **Strings** — a string **from the insulator library** (an **assembly** chosen) has every parameter read-only here, its entry's — length, kind, weight, wind area, compression, limits and description; they are edited in the library only (decided 2026-11-21), and a value the file keeps that differs from its entry is shown as a warning (nothing changed). What it hangs from, its wire point and its direction stay typed. Each string: what it **hangs from** (an attachment point, or another string's wire point), its **wire point** (where it ends; another string's: two strings to one wire point), its **kind** (suspension: the wire runs through its set; strain: the wire ends there), an **assembly** of the insulator library (its length, weight, wind area; a strain assembly makes it strain) or none and a **length**, its **angle** from straight down (0° hanging, 90° level) and **direction** in plan (in the project's angles), weight, wind area, the compression it may take, a description. The length and the angles **place its wire point**; two strings to one wire point show their directions (they follow where their lengths meet). There is no "ahead" or "back": the angles alone say where it points. **+ New string** hangs one from the point picked (the length given) to a new wire point; **From the library…** hangs an assembly of the library there; **Save to library** (on a row) writes that string as an assembly of the insulator library (one of two strings to a wire point as a two-string assembly); **🗑** deletes it (its wire point with it when nothing else is on it); **Insulator assemblies library…** opens the library to import, export, edit or delete assemblies.
  - **Wire points** — where a string ends: their position, placed by their string(s) (typed only for one no string reaches: fixed), the strings holding each and those hanging from it, its set, a counterweight.
  - **Sets** — where a wire is strung: the **set** number (typed by you; unique on the structure), the **wire point** it is on (moved to another with this list), its **kind** from its string (suspension or strain; fixed without one), 🗑 to take it off; **+ Set on wire point…** puts one (the next free number) on a wire point without a set. On a structure (Apply), a set renumbered takes the sections and jumpers strung there along — two sets swapped too.

  The file's other fields are in **Fields**. Hover a column title for what it means.

## A structure without a type

**A structure without a type** opens on the same screen, the **Structure editor**, in a window of its own (drag its tab into the main window to dock it), with its points, wire points, strings and stick drawing in its own axes. Nothing changes on the line until **Apply** (one command, one undo); **Revert** goes back to the structure as it is. **Make it a type…** saves it as a structure type of the project (in its structure types folder, else a `Structures` folder next to the line), gives the structure that type — its points and strings then come from the type — and opens the type. A structure type has no place for a string's **own axial stiffness**: beside the id, before you save, the window names the strings that would lose one, with the value taken instead (the library entry's, else the default); to keep it, make an insulator assembly with this stiffness and choose it for the string first. It has no file of its own, so the structure application has nothing to open: its **Edit…** (in Properties, or **Open this type in OHL-Structure…** in the Structures table) opens this screen with **Make it a structure file and edit it…** asked — type the new type's id and press **Save, use and edit**: the type is made as with Make it a type…, and the structure application opens on its file.

### Its Edit window

<a id="the-edit-window-of-a-structure-without-a-type"></a>**Its Edit window** (the **Edit** tool on a structure without a type, or **Strings and points…**; decided 2026-11-18) differs from a type's screen in these ways:

![The Edit window of structure T3: the Strings table on the left — each string's library entry, its length read-only, its two angles typed, its true bearing — and the structure in 3D on the right: wire point W1 clicked, string S1's row shown, its angle from vertical ready to type](../images/ohl-design-edit-window.png)

- **A click in the view shows the row.** A click on an attachment point, a wire point or a string switches the table on the left to the one it is in (an attachment point: **Attachment points**; a wire point or a string: **Strings**, the string's row), picks the row, scrolls to it and puts the cursor in its first value — to type it by hand. A row chosen picks its object in the view. Typing an attachment point's position follows the drag's rule: everything hanging from it moves along.
- **No Wire points table.** A wire point is where its string puts it: its attachment point, the string's length (its library entry's) and **two angles typed in the string's row** — **from vertical** (the up/down angle: 0° hanging straight down, 90° level, 180° straight up — a post) and **compass** (the horizontal direction in the structure's own axes: 0° ahead along the line, clockwise seen from above), with the **bearing** beside it (the true bearing from north, clockwise; read-only). Typing an angle turns the string about its attachment point, as a drag does: the length and the attachment point kept, what hangs below moves along. A wire point held by two strings or more (a **V**) is where its legs meet: their angles are shown with *(V)*, not typed (the pointer over them says why; drag the wire point to turn the V). The positions are kept exactly (typed angles read back the same; before, the window wrote them to the millimetre). A counterweight is typed in the row of the first string to its wire point.
- **A string's parameters come from its library entry.** The **library entry** column chooses which string hangs there — an entry of the project's insulator library; its wire point moves along the string to the entry's length (a V: where the legs meet); nothing of the entry before stays, its ratings, stiffness and what makes it a post included. The string's own shapes stay, here and on Apply. The **length**, **kind**, **weight**, **wind area**, compression and **limits** are shown read-only, dimmed where they are that entry's ("From library entry X"; of a V's weight and wind area, one leg's share): they are edited in the [insulator library](structure-library.md) only. A value the structure keeps that differs from its entry is shown as a warning (*S1: length 3.200 m differs from library entry X's 3.100 m*), above the table and on the value; nothing is changed. The window shows the structure as the project stores it, and Apply writes only what you changed: a value from the library stays the library's, and follows it when the entry is edited (since 2026-12-27; before, Apply made all of them the structure's own). A string **without an entry** (imported projects have them) shows its own values read-only, *not from a library entry: choose one, or make one from it*, and **Make a library entry from this string** — an entry of the project's insulator library with its values exactly, the string pointing at it, in one command (one undo; the results do not change). **+ String from the library…** hangs a string of the library from the point picked. The tools row has no string length or string presets here.

## Open in OHL-Structure

**Open in OHL-Structure…** in a structure's
properties, **Open this type in OHL-Structure…** on the structure
screen, on the Structure library page (with **Fields**) and in the
Structures table (right-click a row's ⤴) open the structure in the
[structure application](structure-app.md), a window of its own, on the
structure's file — in a project, the project's working copy of it. With
unsaved changes on the page it asks to save or discard them first (the
structure application edits the file as saved). When it is saved there,
the line application takes the file back into the project and reads the
structure libraries again, as when the Structure library page is saved:
every structure of the type follows, and the page shows the saved text
(if it has unsaved changes of its own, it says so and keeps them).

`ohl-structure` is looked for in the program the `OHL_STRUCTURE_APP`
environment variable names, then next to `ohl-design` (and the folder
above it), then on the `PATH`. What goes wrong is shown in a window of its own
(the text in a box that scrolls, closed with **Close**), and written to
the log:

- **not found** — the folders it looked in and how to build it:
  `cargo build --release -p ohl-structure-app` (in the OpenOHL folder; it
  lands next to `ohl-design` in `target/release`). **Start OHL-Design.command**
  builds both;
- **another build** — before it starts it, the line application asks
  `ohl-structure --version` and compares the build with its own; when
  they differ it starts it anyway and warns: rebuild both, `cargo build
  --release -p ohl-app -p ohl-structure-app`;
- **it stops with an error** — its error output (what it wrote before it
  stopped), e.g. a file an older build cannot read.

**Open in OHL-Structure… on a placed structure** (its properties) also hands over that
place's loads ([Started for a placed
structure](structure-app.md#started-for-a-placed-structure)): the line
application computes the loads of the line's load cases (Project › Criteria › Load
cases) at that structure in the background and writes them beside the
structure file (`<name>.<structure>.line-values.json`); while the
structure application is open, a change of the line (once it has stayed
unchanged for a second) computes and writes them again, and the window
follows. Values typed over its load table there are saved as
`<name>.<structure>.loads.csv`; in a project the line application keeps
them in the project with that structure (library kind `loads`, per
branch) as soon as they are saved, and the status line says so.
The project's cross-section library goes along for the members' areas. One
structure application runs per structure file: Open in OHL-Structure… on another
structure of the same type while one is open says so.

**Open in OHL-Foundations…**, beside it for a structure of the line, opens the same structure
with the same values in [OHL-Foundations](foundations-app.md): what it stands on is chosen,
calculated and checked there. It is looked for in the same places (`OHL_FOUNDATIONS_APP`,
package `ohl-foundation-app`).

## A structure type on its own

`ohl-design pylon.ohls`, **File › Open** (choose a `.ohls`) or the start page's recent files open a structure type file without a line: its editor is the whole window — the structure screen and the file's fields (**Fields**), **Save** (⌘S), the other types of its folder in the list, **Open this type in OHL-Structure…** for its body. The insulator assemblies of its folder (and of an `Insulators` folder there) are those its strings may take. Which angle means ahead is yours for files opened alone (at the top, remembered on this computer); a project has its own (Project › Structures › Angles around structures). Unsaved changes are asked about before another file opens. In a project, the same editor is the Structure library page, and **Strings and points…** opens a structure's type in it; what the type gives — its points, strings and wire points, with their descriptions — comes into the line with every structure of that type.

Everything changes the file as edited: **Save** writes it (the line follows), **Discard** drops the changes.

The file is checked as you type with the library's own reader; the error is shown and **Save** waits until it reads. After saving, the model reads its libraries again, resolves the structure types and solves every weather case; a page with unsaved changes shows * and does not close.

## What it changes

The positions typed or dragged are the structure's geometry: the wire
points are where the wires hang in every weather case, the attachment
points where the strings' loads reach the structure. A string's weight
and wind area hang on the wire in the solve ([Sections: sagging and
clamping](../theory/wirefe.md#sections-sagging-and-clamping)); an
attachment point off its joint is a rigid link whose moment arm the
structure takes ([Attachment points, rigid links and joints on
members](../theory/structures-fe.md#attachment-points-rigid-links-and-joints-on-members));
a post insulator is checked as such ([Post insulators](../theory/post-insulators.md)).
The angles shown and typed follow [Angles around
structures](angles-around-structures.md); the structure's own axes:
[Coordinate conventions](../theory/conventions.md#coordinate-conventions).
