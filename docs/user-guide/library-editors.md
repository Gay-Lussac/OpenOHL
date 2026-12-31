# Library editors

*Built, in active development (not approved yet).* The **Structures**,
**Sections** and **Criteria** menus of OHL-Design open a page for each
library the line reads: the **wire library** (`.ohlw`), the **insulator
assemblies** (`.ohli`), the **structure library** (`.ohls` structure
types), the **weather cases** (`.ohlwc`) and the **load cases** (`.ohllc`).
Each page edits the library's files field by field, checked as you type;
**Save** writes them into the project and the line follows. The button at
the top of each page (*Wires library: user guide ↗*, *Insulator assemblies library:
user guide ↗*, …) opens that library's section below.

![The Wires library page on the example line: its user guide button, the file chosen, Save, Browse…, New file…, Export…, the line saying what the model reads; on the left Add, Duplicate, Delete and the wire types; on the right the wire type's model, the Bimetallic conductor tick, the behaviour above the transition, what the model needs with Add them, and its fields with their units — id, name, kind, source, diameter, mass per length, rated tensile strength, the outer strands' and the core's area, modulus, thermal expansion and strands](../images/structures/library-wires.png)

*The Wires library on the example's wire file (typical published values,
not for design).*

## The page, control by control

The same on every library page, left to right along the top.

| Control | Default | What it does |
|---|---|---|
| ***Library*: user guide ↗** | — | Opens this library's section of this page. |
| the **file** picker | the file the model reads | The library's files (in a project: the project's own; else the files given, next to the line, or the default folders), one line each: an insulator assembly or a structure type by its `id — name` with its kind and length or its count of attachment points, a file of several by its name with its count of wire types or cases (*read by the model* on the one it reads). A **search** at the top of the list, ready to type when it opens, filters as you type (see *Finding an entry* below). Choosing one opens it. With changes not saved, choosing another asks first: **Save, then open …**, **Discard them** or **Stay**. *choose a file…* when none is open. |
| **Save** | — | Writes the file (greyed out without changes, or while the file does not read: the error is shown under the line). A crash or a power cut while saving leaves the file of before or the new one, never half of one. Written by another program since it was read here, it is [asked first](#the-file-changed); a structure type open in OHL-Structure is not written: close it there first. In a project the file goes into the project. After saving the model reads its libraries again, resolves the structure types and solves every weather case: what uses the library follows. |
| **Discard** (with changes) | — | Drops the changes: the file as saved. ***** unsaved** beside it; a page with changes shows * on its tab and does not close. |
| **Browse…** | — | A `.ohlw` / `.ohli` / `.ohls` / `.ohlwc` / `.ohllc` file from anywhere on the computer; in a project it is copied into the project ([asked first](#the-name-is-taken) where the project has another file of that name). While the library is empty it starts at the examples shipped with OpenOHL (`libraries/cables`, `libraries/insulators`, the starter template's structure types, weather and load cases: **invented or typical values, not for design**). |
| **Browse shipped…** (a library with a file) | — | The same as **Browse…**, starting at the files shipped with OpenOHL: [wires](wire-library.md#the-shipped-wires), [strings](structure-library.md#the-shipped-strings), [parts](#the-shipped-parts), the starter template's structure types, weather and load cases. |
| **New file…** | — | A new file from a template, under the name chosen (in a project: in the project, [asked first](#the-name-is-taken) where that name is taken). |
| **Insulator assemblies table…**, **Weather cases table…** (those two pages) | — | Opens the table of the same entries ([Tables](tables.md)): every assembly or weather case of the model, one row each, edited as a table. The wires, the structure types and the load cases have no table of their own. |
| **Export…** (without changes) | — | Writes a copy of the file open where you choose: to share it, or to compare it with other data. **File › Export › Libraries…** writes them all. |
| **Use for the model** (a file the model does not read yet) | — | The model reads this file: the wire library or the weather or load case file itself; the folder of an insulator or structure type file. The model is solved again. A wire library without every wire type the line uses is refused (the wire types missing are named) and the model keeps its own. |
| the line under the buttons | — | What the model reads (*the project's own files (kept in the project; Export… to share one)*, else the folder), and that values are written with their units. |
| **Add**, **Duplicate**, **Delete** (wires, weather cases) | — | The items of the file, listed on the left: a new one from the template, a copy of the one selected, or the one selected removed. A click on an item opens its fields. Under the list, the file's own fields (its `format`, `version`, `name`). |
| each **field** | as written in the file | Shown as written, with its units (`"28.1 mm"`, `"55 GPa"`, `"-5 °C"`); numbers and lists as TOML (`23e-6`, `["clearance", "loads"]`). A table of fields (a wire's `outer`, `core`) is edited inline. Hover the name for what it means. |
| **🗑** beside a field | — | Removes the field. Greyed out for the fields the item or its model needs. |
| **add a field…** | — | Offers the fields of that kind not yet given, each with an example and its meaning. |

### Finding an entry

The file picker of every page, the list of a file's wire types or cases
on the left, and the String builder's **Assembly** take a **search**
(decided 2026-12-11): every word typed (capitals or not) is looked for
anywhere in an entry's id, name and the facts beside it, the list
narrowing as you type; under it *k of n shown*, and a search matching
nothing says *No … matches "…"*. **×** clears it.

**The line worked on first.** The insulator assemblies, the structure
types and the wire types list only those the line worked on uses (its
structures' types, their strings' assemblies, its sections' and jumpers'
wires; with some routes ticked in **Versions › Working on…**, those on the routes
worked on). The others — used only by other routes, by a branch
shown beside, or by none — are found by the search only: listed
**greyed, after** the line's under *— other lines —*, each saying who
uses it (*used by route B*, *used by line as built*, *used by no line
open*), and opened like the others. The count then says *n of the line's
…; other lines only by search*. What the line uses is worked out again
after each change of the line, not each time the list is drawn. A file
opened alone (no line) lists everything.

![The Insulator assemblies library's file picker opened, a search typed: the line's assemblies that match, then under — other lines — an assembly no line open uses, greyed](../images/structures/library-insulators-search.png)

The file is checked as you type with the library's own reader; the error
is shown under the line and **Save** waits until the file reads. Comments
and the file's layout are kept. An empty library says so on its page
(*The wires library is empty.*), with **Browse…** and **New file…**; where
a wire type is chosen (a section's or a jumper's window) and the wire
library is empty, the window says so with **Open the wires library**; the
Structure loads page without a load case file says so with **Open the
Load cases library**.

**A project keeps its libraries.** The wire library, the structure types,
the insulator assemblies, the weather and load case files, the structure
models (`.ohlfe`) and poles (`.ohlp`), the cross-section library
(`.ohlsec`: [Cross-section library](section-library.md)), the bolt
libraries (`.ohlb`: [Structure library](structure-library.md)), the
clearance rules (`.ohlr`), galloping parameters (`.ohlg`), thermal ambient
cases (`.ohlta`) and unit costs (`.ohlcost`) are stored in the project file
(`.ohl`), so the project alone is everything needed to open it elsewhere.
Opened the first time, each kind the project does not hold yet is copied
into it from where it was read (the files given, next to the project, or
the default folders; structure models and poles from the structure
folder, the bolt libraries from the `Bolts/` folder in the structure
folder, the cross-section library from the `Sections/` folder next to the
project, else the `.ohlsec` files next to it — never the shipped example;
the others from next to the project); the line's structure checks (**fe**)
use the project's cross-section library, and the project's bolt libraries
are written to `Bolts/` beside the structure types, where OHL-Structure
(**Edit…** on a structure) and the structure checks read a structure's
bolts — a bolt library imported there in OHL-Structure goes into the
project; a library given on the command line (`--library`, `--structures`,
`--insulators`; `--weather` adds its file) replaces the project's. Every
save of a library page or of the weather case table goes into the project.
**File › Export › Libraries…** writes them all as files into a folder (a
folder per kind; structure models, poles and the bolt libraries — in
`structures/Bolts/` — with the structure types, so the exported
`structures` folder opens in OHL-Structure with its bolts). A user who may
not change the project (a viewer) reads the libraries from their files as
before. (The model reads working copies in OpenOHL's cache folder
(`~/Library/Caches/OpenOHL` on macOS); the project is what is kept. A copy
that goes missing is written again: a library file leaves the project only
when you delete it in OpenOHL, never because its copy was deleted. The copies
take as much of the disk as the libraries, 131 MB for a whole country. They
are removed when OHL-Design closes; if it crashed, or OHL-Structure was opened
from it and may still save into them, at a later start, a day after their last
change.)

### The file changed

**Save** found the file written by another program since the page read it
(OHL-Structure, a text editor, a synchronised folder), or not there any
more. Nothing was written; the page says so above its buttons:

![The Structure library page after Save on a file another program wrote meanwhile: the sentence that says so, then Overwrite, Take the file's, Save a copy and Cancel above the page's own buttons](../images/library-file-changed.png)

| Control | What it does |
|---|---|
| **Overwrite** (a file gone: **Write it anew**) | Writes what the page shows; what the other program wrote is lost. |
| **Take the file's** (not for a file gone) | The page shows what the file says now; the changes made here are dropped. |
| **Save a copy…** | Writes what the page shows into another file, to compare the two; the question stays. |
| **Cancel** | Nothing is written; the changes stay on the page, not saved. |

A structure type that is **open in OHL-Structure** is not written here at
all, on this page or by a pylon template built again, since the next save
there would meet it: close it there first.

### The name is taken

What is brought into the project never replaces another file of the same
name without a word. Where the name is taken by another content, this
window asks first, and nothing is written until it is answered:

![The window The name is taken: there is another type-02.ohls in the project already; both kept, the new one is type-02-2.ohls; Overwrite, Keep both and Cancel](../images/name-taken.png)

| Control | What it does |
|---|---|
| **Overwrite** | The one there is replaced. A library file, a rule file, a sheet template and a field plan come back with **Undo**; a drawing or an image does not. |
| **Keep both** | The one there stays; the new one gets the free name shown (`-2`, `-3`, … added). Greyed out where the model would read both files and an entry of one id is in both (the window names it): give the new one another id first, or overwrite. |
| **Cancel** (Escape) | Nothing is written. |

Several files at once are one question, with their list. A file with the
very same content is no question: nothing changes.

Asked for: **Browse…** and **New file…** of the library pages, **Add a rule
file** (Checks › Wire clearances), **Load file…** of a sheet template,
**Save into the project** of a field plan, and the import of orthophotos,
maps and DXF drawings (File › Import).

### Library sets per route

On a country server's model a route may be pinned to releases of its own
of the wires, structure types and insulator assemblies (O17, C3's
question 16; built, in active development, not approved yet): **Update
library pins of a route** — `ohl network library update-pins --line CODE
--route ROUTE` ([network commands](network-commands.md)), or
[OHL-Server's window](ohl-server.md#the-library-pins-of-a-route-window). Its sections, jumpers and
structures are then solved and checked with the entries of its releases
([theory](../theory/route-parameters.md#library-sets-per-route)).

The wire, insulator assembly and structure type pages show them under the
file list, in the same window (nothing to open elsewhere):

| Control | Default | What it does |
|---|---|---|
| **Library sets per route — N routes pinned to releases of their own, M entries …** | open | Shown only when a route takes a set of its own. Lists the entries of this kind the routes' sets hold **apart from the model's files above**. |
| **Route:** | every route | *every route*: every entry any route holds of its own; a route (with the set it takes, or *the model's library*): only the entries that route reads instead of the model's. |
| **(?)** | — | What the list means (hover). |
| the list: **Entry**, **Version**, **Routes reading it** | — | One line per entry at one version — an entry several routes hold alike is **one line naming them all**, never repeated per route. The version is the first 12 characters of the entry's version (the hash of its values). |

Every other entry a route reads from the model's files listed above. The
model's files are edited on the page as before; a route's own entries
move only with its pins (the files the engine reads them from are not
listed as files of the page).

Every result reads a section's wire as its route's set holds it — the
solves, the structure loads, the thermal ratings, the bill of materials
(a route's release on a line of its own, its id `ENTRY__VERSION`), the
wire clearances, the fields, the tables, the exports and the properties
of a picked span or jumper. A section on routes whose sets hold different
versions of its wire is taken under each and the worst kept, in the
[thermal rating](thermal-rating.md#a-section-on-routes-of-different-parameters) too (since
2026-12-26). A structure on routes whose sets
hold different versions of its type or of one of its insulator assemblies
is resolved under each: each route's sections hang from their own
version, and the structure loads take each (its notes say so). The ratings
take about a second longer for it on a whole country; the
[structure loads](route-parameters.md#which-parameters-a-section-takes) are
computed once more for each version, minutes on a whole country, seconds on
the routes you work on.

A structure is checked, drawn and staked as the version of its type its
route holds, named `TYPE__VERSION` where a window shows which type was
read. On routes of several versions, the usage is worked out for each and
the larger is kept, with the routes it is of in the notes; a version that
gives no usage is said there **NOT ON THE SAFE SIDE**. Two places still
read the model's file and say so: **OHL-Structure** and
**OHL-Foundations** opened from the line. A type's file of a route's
release is not edited from the line either: *Move attachment point* and
*Link to a joint…* change that structure alone, not its type
([theory](../theory/route-parameters.md#library-sets-per-route)).

![The wire library page with two routes pinned to a newer release](../images/library-route-sets.png)

## The wire library

**Structures › Wires library** (`.ohlw`): the wire types — their
diameter, mass, strength, the outer strands' and the core's area, modulus
and expansion, the stress-strain and creep curves, the electrical data.
Every field and its meaning: [Wire library files](wire-library.md).

A wire type, on the right of its list, starts with three controls of its
own:

| Control | Default | Allowed | What it does — and what it changes |
|---|---|---|---|
| **model** | the file's `model` (a new wire type: Nonlinear) | **Nonlinear** (polynomials for the initial and creep behaviour of the outer and core materials), **Linear elastic, permanent stretch due to creep proportional to the creep weather case tension**, **Linear elastic, permanent stretch due to creep given as a temperature increase** | How the wire stretches under tension, temperature and time ([Wire models](wire-library.md#wire-models); theory: [Non-linear stress-strain and creep](../theory/sagtension.md#non-linear-stress-strain-and-creep), [Change of state](../theory/sagtension.md#change-of-state)). Choosing one adds the fields it needs (the outer and core curves with their creep curves, or the creep temperature shift and its tension) with **example values** to replace by the data sheet's; fields it does not use are hidden (kept in the file). Every sag and tension of the wire changes with it. |
| **Bimetallic conductor (outer strands and a core)** | ticked when the file has a core | — | A core with its own data (steel, a composite). Unticked, the core goes. |
| **above the transition** (bimetallic) | the line's choice | **The line's choice** (Project › Criteria › Bimetallic conductor model), **Outer strands do not take compression at high temperature (bird cage)**, **Outer strands can go into compression at high temperature**, **Gap type** (the knee point is each section's stringing temperature; above it the core alone; valid only for conductors installed on the core) | What the outer strands do above the temperature where they stop carrying tension: the hot sags change ([Bimetallic wires above the knee point](../theory/sagtension.md#bimetallic-wires-above-the-knee-point), [Gap-type conductors](../theory/sagtension.md#gap-type-conductors)). A virtual stress is the actual stress × A_o / A_t (outer strands' area over the total area). |
| *this model needs: …* **Add them** | — | — | Adds the fields the model needs and the file lacks, with example values. |

Under the fields: **Tension against strain** — the wire's curves drawn
from the file as edited (what each curve is: [The
graph](wire-library.md#the-graph)).

| Control | Unit | Default | Allowed | What it does |
|---|---|---|---|---|
| **at** | °C | the curves' reference temperature | −60 – 250 | The temperature the curves are drawn at (the thermal strain shifts them). Only the drawing changes. |
| **reference** | — | — | — | Back to the curves' reference temperature. |

A wire type that does not read is *not drawn*, with why.

## The Insulator assemblies library

**Structures › Insulator assemblies library** (`.ohli`): the insulator assemblies the
strings name — kind (suspension, strain, V, post), length, weight, wind
area, stiffness, limits and what its ratings are (`ratings`: failing
loads or design values, [String checks › What is assumed](string-checks.md#what-is-assumed)),
the volumes on the string. One file per assembly;
the file list chooses it; its fields as above. Every field: [Insulator
assemblies](structure-library.md#insulator-assemblies-ohli); the volumes
are built in the [String builder](string-builder.md); the project's strings
written inline are taken into the library with [Put the project's strings
in a library](structure-library.md#put-the-projects-strings-in-a-library).
A string naming an assembly takes its weight, wind area and stiffness from
it ([Strings hanging from strings](../theory/wirefe.md#strings-hanging-from-strings),
[Sections: sagging and clamping](../theory/wirefe.md#sections-sagging-and-clamping)).
The same assemblies, one row each and every string with a label
following an edit, are the [Insulator assemblies
table](tables.md#the-insulator-assemblies-table) (one name for both
since 2026-12-09; before, *Insulators library* and *String library
table*).

![The Insulator assemblies library page on the example's two invented assemblies with volumes: the file chosen, the assembly's fields — format, version, id, name, kind, source, length, weight, axial stiffness, wind area, twist —, add a field… and its shape list (6)](../images/structures/library-insulators.png)

## The structure library

**Structures › Structure library** (`.ohls`): the structure types. One file
per type; two views of it, chosen at the top:

| Control | Default | What it does |
|---|---|---|
| **Fields** | on | The file's fields (format, version, id, name, kind, source, …) and below them its **point**, **wire**, **string** and **attachment** lists (opened with ▸: add, duplicate, remove). What is edited in OHL-Structure is named (*Also in the file, edited in OHL-Structure: capacity, wind, analysis, material, section, node, member, load, load_case, extension*). |
| **Structure** | — | The [structure screen](structure-screen.md): the tables of attachment points, strings, wire points and sets on the left, the structure in 3D on the right. |
| **Open this type in OHL-Structure…** (Fields; greyed out with changes) | — | Opens the type in [OHL-Structure](structure-app.md), its own window, for its body and design (joints, members, sections, materials, generators, the pole, extensions, load cases). Saved there, the line follows. The type alone, without loads: for a placed structure's loads use **Open in OHL-Structure…** on that structure. |

![The Structure library page on the example's ext-02 type, Fields chosen: the file's fields with their 🗑, add a field…, the note naming what is edited in OHL-Structure, and the point, wire, string and attachment lists](../images/structures/library-structures.png)

Every field and how a type is placed in the line: [Structure
types](structure-library.md#structure-types-ohls); its detail level:
[Detail levels](structure-library.md#detail-levels).

## The weather case library

**Criteria › Weather cases library** (`.ohlwc`): the weather cases the line
is solved in — temperature, wind, ice, their tags. The list on the left
holds the cases (**Add**, **Duplicate**, **Delete**); under it the file's
own fields. Every field: [Weather cases](weather.md); how a case loads a
wire: [Weather loads](../theory/sagtension.md#weather-loads), [Weather
cases in the calculations](../theory/sagtension.md#weather-cases-in-the-calculations).

![The Weather cases library page on the example's file: the cases everyday, max temperature, glaze ice, rime ice + wind and high wind; the file's own fields format, version and name; the case selected with its name, tags and temperature, and add a field…](../images/structures/library-weather-cases.png)

Weather cases are the model's case file, not a library of the project: the
Weather cases table (Project › Criteria) edits the same file. Without a case
file (the default 15 °C case), make one here (**New file…**) and choose
**Use for the model**.

## The load case library

**Criteria › Load cases library** (`.ohllc`): the load cases the structure
loads are computed in. Two views: **Form** (each case in plain sections —
its weather, the wires removed or broken, the wind, ice and snow on the
structures, its factors) and **Fields (expert)** (the file's fields as
written, comments kept; the form rewrites the file with OpenOHL's writer,
comments not kept). Its **Load cases library: user guide ↗** opens its own
page, setting by setting: [The Load cases library](load-case-library.md); every field: [Load case
files](loads.md#load-case-files-ohllc).

## The parts library

*Built, in active development (not approved yet).* **Project › Structures
› Parts library** (`.ohlparts`): the parts the structures are built from,
the assemblies they are used in, and what each structure type (and
extension) and each insulator assembly holds — what the [bill of
parts](bom-and-cost.md#parts) counts. A library is one file or several
(a project keeps them as its own, kind `parts`; for a line file, the
`.ohlparts` files next to it). The structure types and insulator
assemblies are named **from the parts library**: their own files are not
changed.

A file has four lists. The buttons at the top of the left column —
**Parts**, **Assemblies**, **Structure types**, **Insulators** — choose
the one shown; each has its own search, and **Add**, **Duplicate** and
**Delete** act on it (a new part is `new`, `new-2` …, a new structure
type's entry `type = "new"`). Under the list, the file's own fields
(`format`, `version`, `name`).

![The Parts library page on the example's parts file, Assemblies chosen: the four list buttons, Add, Duplicate, Delete and the search over the assemblies of the file; on the right the assembly EX-STRUCTURE-KIT with its id, description and items, each field with its 🗑, and add a field…](../images/structures/library-parts.png)

*The example's parts file (`examples/synthetic-line/parts.ohlparts`):
every part, mass and key invented.*

| List | Field | Meaning |
|---|---|---|
| **Parts** (`[[part]]`) | `id` | Unique, also among the assemblies (letters, numbers, `-`, `_`, `.`). |
| | `description` | What it is. |
| | `unit` | What one counts it in: `pcs`, `m`, `kg`, `set` … — a label, nothing is converted. |
| | `mass` (optional) | Per unit, `"0.16 kg"`, `"160 g"`, `"1.2 t"` or a number in kg. Without it the bill's mass leaves the part out and names it. |
| | `keys` (optional) | Free keys, e.g. `{ erp = "100234", supplier = "S-0001" }`: the ERP's item number, a supplier's code, a drawing number … Each key is a column of the exports (`key:erp`). |
| **Assemblies** (`[[assembly]]`) | `id`, `description`, `keys` | As a part's. |
| | `items` | What it holds: `[{ part = "…", quantity = 4 }, { assembly = "…" }]` — a part (its quantity in the part's unit) or another assembly (how many); `quantity` 1 when not given, always above 0. An assembly never holds itself, also not through others: the library is refused, naming the cycle. |
| **Structure types** (`[[structure_type]]`) | `type` | The structure type's id, as in the [structure library](#the-structure-library). |
| | `extension` (optional) | An extension of the type: its items are **added** to the type's own for a structure with that extension. Without it: the type's own, for every extension. |
| | `items` | As an assembly's. |
| **Insulators** (`[[insulator]]`) | `id` | An insulator assembly's id, or a string's name as the bill of materials names it (`string suspension 3.500 m`). Its items are counted once per assembly strung. |
| | `items` | As an assembly's. |

### The shipped parts

`libraries/parts/us-insulators-and-fittings.ohlparts` (built, in active
development, not approved yet): insulator units, a shackle, a ball-eye, a
compression dead-end and marker balls from US federal documents, and which
of them 19 of the [shipped strings](structure-library.md#the-shipped-strings)
are made of, so that the bill of parts counts them. The sources give no
strength for any of them, and no list of the hook and clamp of the
suspension strings (about 3 kg together, not counted). Compare with the
parts you buy.

### How a file is checked

A file is checked on its own as you type (its ids, units, masses,
quantities): what its items refer to may be in another file of the
library, so a part or assembly not found is not an error here. The bill of
parts lists it as **NOT IN THE PARTS LIBRARY** (a row, its total and a
note) and its window names every such reference under the table — never
dropped. An id in two files of a library is refused, naming both files.
