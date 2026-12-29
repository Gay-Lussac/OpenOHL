# Tools: General

*Built, in active development (not approved yet).* The four tools of the
**General** theme work on any object: **Select** it, **Edit** it,
**Delete** it, or **Go to** a structure. This page explains each tool,
the windows it opens and every field in them. How tools are held and
what every tool window shares: [Tools](tools.md).

## Select

**What it is for.** Select is the tool you hold by default: a click
selects an object, and its values are shown in **Properties**. Select
changes nothing.

**How to use it**

1. Hold Select: slot 1 of the hotbar, or **Escape** from any other tool.
2. Click an object in the 3D view, the plan, the profile or a
   cross-section: it is selected in every view and in the tables.
3. **Double-click** an object to fly to it.
4. **Shift + click** adds an object to the selection; **⌘ + click**
   (Ctrl + click on Windows and Linux) adds it or takes it out.

**Keys.** **Escape** clears the selection (when nothing else takes the
key). **Delete** or **Backspace** deletes everything selected, as the
Delete tool would (one undo step). **Edit › Clear selection** clears it
too.

**Good to know**

- What can be clicked is chosen in **Edit › Snap: what can be clicked**
  (structures, spans and jumpers by default; strings, wire points,
  alignment points, LiDAR points… when ticked).
- A right-click also selects, and opens the object's menu.
- With several objects selected, Properties shows the one clicked last.

## Edit

**What it is for.** Edit opens the window where the object clicked is
changed: a structure's structure screen, a string's window, a section's
window, and so on — one window per kind of object, described below.

**How to use it**

1. Hold **Edit** (slot 5 of the default hotbar).
2. Click the object in the 3D view or a cross-section (or right-click it
   anywhere and choose **Edit…**).
3. Change the fields, then **Apply** (Enter). **Cancel** (Escape) closes
   the window without a change.

**Keys.** Enter applies, Escape cancels (in every Edit window but the
structure screen, which is a page).

**Good to know**

- While Edit is held, strings, jumpers, span points, spacers and
  alignment points can be clicked whatever Edit › Snap says.
- A spread load (an orange stretch on a wire) opens its section's
  window; a span point opens its own.
- **Undo**: every Apply is one change; Edit › Undo (⌘Z) takes it back.
- In a read-only project the windows do not open (the status bar says
  why), except a LiDAR point's, which then shows its values read-only,
  and a kept measurement's or note's.

### Edit on a structure

![The Structure editor page of a structure without a type: its attachment points, strings and wire points in tables on the left, the structure in 3D on the right](../images/tools/tool-edit-structure.png)

Edit on a structure opens its **structure screen** (as **Strings and
points…** in its Properties), and frees the mouse:

- **A structure with a type**: its type on the **Structure library**
  page, the tables of attachment points, strings and wire points with
  their sets beside the type in 3D. A change there changes the
  **type**: every structure of that type follows when it is saved.
- **A structure without a type**: the docked **Structure editor** page,
  the same tables for this structure alone (its own points, strings and
  wire points in its axes), with **Apply**, **Revert** and **Make it a
  type…** (saves it as a structure type of the library).

The screen is explained in [The structure
screen](structure-screen.md). Its body and design are
edited in OHL-Structure (**Open … in OHL-Structure…** at the top of the
screen). Where the structure stands — its type, extension, height
adjustment, position, orientation — is changed in **Properties ›
Placement…**: the same window as [Add structure](tools-structures.md#add-structure),
with **Put it on the line again** (on its alignment point, or the
nearest free one within 5 m, turned along the line).

### Edit on a string

![The window of the strings of one set: each string with what it hangs from, its length, weight and limits, and its wire point](../images/tools/tool-edit-string.png)

Edit on a string opens **Strings of set *n* of *structure***: every
string that holds that wire point, and the strings joined to them (a V,
a string below a V). The same window opens for a new string with [Add
string](tools-structures.md#add-string). Each string is a box of its own:

![A string seen from the side and from above: the angle from straight down measured from the vertical below its attachment point (0° hanging, 90° level, 180° up), and the direction in plan measured clockwise from ahead (with ahead at 0°: right 90°, back 180°, left 270°); its length and the two angles place the wire point](../images/structures/string-angles.svg)

*Where a string puts its wire point: the angle from straight down, the
direction in plan (clockwise from ahead, at the project's angle) and its
length — before stringing; once strung it hangs where the solve puts it.*

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗**, **Strings** (?) | — | — | — | This section; the (?) says what a string is. |
| **string** and **×** | — | its label (`S…`); its length shown beside it | unique on the structure | Its label; **×** takes the string away with the wire point it makes (and what hangs from that). |
| **library label** (a project with insulator assemblies) | — | its entry, else *(given here)* | the insulator assemblies (Project › Structures › Insulator assemblies table) | Its length, weight, wind area and stiffness are taken from the assembly; a tension assembly makes a strain clamp, a post insulator assembly makes it a **post** at once. What the assembly gives is shown **dimmed** and stays the assembly's: it follows the library, and Apply does not make it the string's own. A value given here is the string's own and stands over the assembly's. Another entry chosen: ratings and limits of the string equal to the old entry's go with it, and what made it a post with a post entry; its own stay (as in the [Strings table](tables.md#the-strings-table)). *(given here)*: **all its entry gave stays**, as the string's own values, seen here and changed here: weight and wind area (one of a V's legs: half), stiffness, limits, that it is a post, all ratings and what they are, a post's ice diameter; its shapes too. When applied it is given a library label: its entry's again while its length, weight, wind area, stiffness and clamp are still the entry's (then a value unticked here is the entry's again), else a new one. Refused, with the reason shown, while the entry's shapes are blocked from swinging or twisting: a string cannot keep that as its own. |
| **description** | — | empty | free text | Shown in Properties and the Strings table. |
| **hangs from** (?) (a post: **stands on**) | — | the point clicked | the structure's attachment points and new points; the bottom of another string | Choosing another keeps its length and angles: its wire point, and what hangs below it, moves along. |
| **ends at** (?) | — | its own wire point | its own; another wire point of the structure | Ending where one string ends already makes two strings to one wire point (a V: both keep their lengths, the point where they meet moves); refused, with the reason, where the legs cannot meet. |
| **weight** | N | 0: its assembly's, dimmed (none for one given here) | any (0: its assembly's, else none) | Its own weight, half at each end ([theory](../theory/wirefe.md#truss-elements)): more weight hangs its wire point lower and swings it less. |
| **wind area** | m² | 0: its assembly's, dimmed | 0 or more | The area the wind blows on, half at each end ([wind](../theory/wind.md#strings-objects-spacers-jumpers-posts)): more area swings it further. |
| **may push, up to** | N | unticked: tension only (1 000 when first ticked) | 0 or more | Ticked: it acts both ways (one of two strings to a wire point designed to push); its compression beyond the value is **flagged**, not limited. Unticked: slack when pushed ([theory](../theory/wirefe.md#truss-elements)); a post takes its library entry's compression rating, if it gives one. |
| **limits**: **max load**, **max swing**, **across**, **along** | N, °, °, ° | unticked (100 000 N, 60°, 60°, 30° when first ticked) | 1 – 10⁹ N; 0 – 180° | Compared with the string as solved by **Checks › String checks** (and `ohl strings`) in the weather cases of its rules; a plugin may read them too. Unticked: its library entry's, dimmed beside it, if that gives one; else not given. |
| **ratings are** | — | not stated (read as failing loads) | not stated, failing loads, design values | What its ratings (max load, compression, a post's cantilever) are: **failing loads** (the data sheet's specified mechanical failing load) are divided by the rule's strength factor in **Checks › String checks**; **design values** (already divided by the material factor γM) are compared as given ([String checks › What is assumed](string-checks.md#what-is-assumed)). Taken from its insulator too: design values only where both say so. |
| **post insulator** | — | unticked (ticked by Add post insulator, and by a post entry of the library: it cannot be unticked then) | — | Ticked: it stands on its point and holds its wire point (fixed or braced): its own fields, [Add post insulator](tools-structures.md#add-post-insulator). |
| **length** (one of two strings to one wire point) | m | its length | 0.01 – 50 | Its length: the other leg keeps its own, the point where they meet moves (and what hangs below it). Its angles are shown beside it. |
| **down/up**, **direction**, **length** (a string making its wire point alone) | °, °, m | where its wire point is (a new string: 0°, 3 m) | 0 – 180; 0 – 360; 0.01 – 50 | Where its wire point is from its top (drawing above): the angle from straight down (0° down, 90° level, 180° up), the direction in plan clockwise seen from above with ahead at the project's angle ([Angles around structures](angles-around-structures.md)), and the length. This is where it is **before stringing**; once strung it is drawn where the solve puts it — so it sets the wire point's height in still air, hence the sags and clearances. |
| **wire point** | — | `W…` (a free name) | unique on the structure (shown red while empty or taken) | The wire point's name; its strings follow a rename. |
| **set** and its number | — | ticked, the window's set | 1 – 9999 | Ticked: a wire is clamped here, and sections and jumpers end on this set number. Unticked: other strings may hang from it (a suspension string or post a jumper passes through has no set). |
| **clamp** | — | suspension (a tension assembly: strain) | suspension, strain | **Suspension**: the wire runs through, its strings hang and swing. **Strain**: a dead end, its strings are tension strings lined up with their conductor ([theory](../theory/wirefe.md#sections-sagging-and-clamping)). |
| **counterweight** | N | 0 | 0 or more | A weight hanging at the clamp: it holds a suspension string more upright in the wind (less swing) and loads the structure, also without a wire there. |
| **wire point description** | — | empty | free text | |
| a wire point no string reaches: **across**, **along**, **up** | m | its place | any | A wire point clamped straight to the structure, in the structure's axes. |
| **+ string** | — | — | — | Another string with its own wire point, 3 m straight down. |
| **New points on the structure** (?): **label**, the **joint** (a typed structure), **across**, **along**, **up**, description, **×**; **+ point** | —, m | none | labels unique; on a typed structure only its **attach joints** (the nearest first), the distance shown as the offset | An attachment point to hang a string from where none fits. On a structure with a type the point is put on one of its type's attach joints ([Link attachment point](tools-structures.md#link-attachment-point)). |
| **Back to the type's strings** (a typed structure whose strings are its own) | — | — | — | Removes the structure's own strings: its type's again. |
| **Apply** (Enter) / **Cancel** (Escape) | — | — | refused, with the reason, while a field is wrong | One step; Cancel changes nothing. Apply without a change writes nothing either (*nothing changed*, no step to undo). |

![The strings window of a string on a library entry: its weight, wind area and most limits dimmed, the entry's; a largest swing of its own ticked](../images/tools/strings-window-entry.png)

*A string on a library entry (invented values): dimmed is what the entry
gives, ticked with a value the one limit of its own.*

The post insulator's own fields (shown when **post insulator** is
ticked): [Add post insulator](tools-structures.md#add-post-insulator).

On a structure with a type, the change makes these strings the
structure's own, over its type's (the window says so); **Back to the
type's strings** removes them again.

### Edit on a section (a span)

![The section window: wire type, circuit, phase, how it is sagged, the sagging table and its points](../images/tools/tool-edit-section.png)

A section is one wire strung between two tension points. Edit on any of
its spans opens **Section *id***. The same window opens for a new
section with [String wire](tools-wires.md#string-wire).

![How a section is sagged and what its status does: a section of three spans between two tension structures sagged to a horizontal tension H, to a sag D in the ruling span or a span chosen, or to a catenary constant C = H / w; in the blocks the wire rolls over the suspension clamps, its tension equal on both sides; clipped in each span keeps its unstressed length and the strings swing to balance a moved structure](../images/tools/section-stringing.svg)

*What the stringing fields set: the value the section is sagged to,
and whether the wire rolls in the blocks or is clipped in.*

A new section starts from the values of the section selected, else the
one it continues (from the same wire point, or the other side of a
tension structure), else the line's first; the defaults below are those
of the first section of a line.

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | This section. |
| **id** | — | the next after the line's last (`S3` → `S4`) | unique in the line; typed only when new | Its name in every view, table and file. |
| **description** | — | empty | free text | |
| **wire type** | — | the section's (new: the first wire type of the library) | the wire library's types (hover for the name) | Its weight, diameter, modulus, expansion, creep and strength: everything the solve takes from the wire — sags, tensions, loads on the structures. With an empty library the window says so and offers **Open the wires library**. |
| **bimetallic model** (?) (a wire with a core) | — | — | shown, not set here | The model its wire is computed with above the knee point (the wire type's own, else the line's): *compression (default)*, *limited n MPa*, *bird cage* or *gap type*; the three last and the default past the knee in a case drawn say NOT ON THE SAFE SIDE, in red; hover: the whole note, as the command line says it ([The Sections table](tables.md#the-sections-table)). |
| **circuit**, **phase** | — | the section's (new: the circuit's next phase not yet strung at its first structure) | free text | The circuit's name and the phase label (`L1`, `L2`…): the electric and magnetic fields, the line parameters and the clearance rules between circuits read them. For the whole conductor path (below). |
| **calculation** | — | Initial, FE (new) | Initial / After creep / After load / larger sag of both; RS (ruling span) or FE (finite elements) | The wire condition it is solved in and the method ([Calculations](line-file.md#calculations-condition-and-method); [ruling span](../theory/sagtension.md#tension-sections), [finite elements](../theory/wirefe.md#sections-sagging-and-clamping)). A later condition sags it more (creep); FE takes each span and string as they are. |
| **system** | — | *(from the jumpers, or earthed)* | the line's electrical systems | Its voltage and currents for the fields and the electrical clearances. For the whole conductor path. |
| **bundle**, and with 2 or more **m apart**, **°** | wires, m, ° | 1; 0.4 m; 0° | 1 – 8 | The subconductors and their spacing and rotation: more subconductors carry more weight, ice and wind (sags and loads), and change the surface gradient and the fields ([On a bundle](../theory/line-objects.md#on-a-bundle)). |
| **status** | — | in the blocks | **in the blocks**, **clipped in** | **In the blocks**: the wire rolls over the suspension clamps in every weather case (frictionless sheaves, or one horizontal tension in all spans, as Project › Criteria › Calculation options say); a structure moved sags it again. **Clipped in**: each span keeps its unstressed length (switching works them out from the stringing); a structure moved changes the spans next to it and the strings swing to balance them ([theory](../theory/wirefe.md#sections-sagging-and-clamping)). |
| **sagged to** (in the blocks) | — | a tension | **a tension**, **a sag**, **a catenary constant** | What the stringing gives ([Tension criteria](../theory/sagtension.md#tension-criteria)); switching starts from 20 kN, 10 m or 1 500 m. A catenary constant is H / w, the same in every span. |
| **at condition** | — | Initial | Initial, After creep, After load | The condition the value holds in. After creep or load the initial stringing is worked back from it (about 10 solves of the section, once: 0.1–1 s), so the initial tension and the loads on the structures are higher than the value given ([Stringing given at a final condition](../theory/sagtension.md#stringing-given-at-a-final-condition)). |
| **horizontal tension** / **sag** / **catenary constant**, **at** | kN / m / m, °C | 20 kN; 20 °C (new) | any (a positive value solves) | The value and the temperature it holds at, in still air with the strings plumb. A higher tension (a smaller sag, a larger constant): smaller sags everywhere, more clearance to the ground, higher loads on the structures. |
| **in** (a sag) | — | the ruling span | the ruling span, span 1…n | The span the sag is measured in. |
| **unstressed lengths at**, each **span n** (clipped in) | °C, m | worked out when clipped in | any | The temperature of the lengths and each span's unstressed length: a longer span length, a larger sag in that span and less tension in the section. |
| **Sag to these limits…** (an existing section in the blocks, no change typed) | — | — | greyed, with the reason, while the window holds a change or the section is clipped in | Opens [Sag to the limits](wire-tensions.md#sag-to-the-limits) for this section (this window closes): the highest stringing tension at which no span exceeds a rule of Checks › Wire tensions, shown before Apply. |
| **Sagging** (folded; an existing section) | — | — | — | The crew's table: [Sagging outputs](sagging.md) ([theory](../theory/sagtension.md#sagging-outputs)). |
| *n* **points**, **Pick points again** | — | — | — | Its strings in line order; the button holds [String wire](tools-wires.md#string-wire) to pick them again (Enter ends). |
| **Apply** (Enter) / **Cancel** (Escape) | — | — | refused, with the reason, while a field is wrong | One step; Cancel changes nothing. |

**Circuit, phase and system belong to the whole conductor path.**
Changing one of them, the first **Apply** lists the path's other
sections that would change with it; a second **Apply** changes them all
as one step. See [Stringing and status](line-file.md#stringing-and-status)
for what the stringing values mean.

### Edit on a jumper

![The jumper window: its ends, wire type, how it is given, its stiffness and the strings and posts holding it](../images/tools/tool-edit-jumper.png)

Edit on a jumper opens **Jumper *id***. A new jumper's window ([Add
jumper](tools-wires.md#add-jumper)) has the same fields.

![The four ways a jumper is given: by its cut length, by its sag in still air (cut to that), by its tension at its higher end (a riser, taut), or rigid (a tube, straight between its clamps); and the angle it leaves its clamp at, measured from its tension string](../images/tools/jumper-given-by.svg)

*How a jumper is given, and the exit angle at its clamps.*

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | This section. |
| **ends** | — | the two ends picked | — | Its two ends (structure and set, or a span point it taps), from ➡ to. |
| **description** | — | empty | free text | |
| **wire type** | — | its section's | the wire library's types | Its weight, diameter and stiffness: the loop's shape and its clearances to the structure. |
| **given by** | — | **length** (new: the straight distance between its ends, rounded up to the cm) | **length**, **sag**, **tension**, **rigid** | **Length**: its unstressed, cut length ([clamped jumper](../theory/jumpers.md#clamped-jumper-an-elastic-rod)). **Sag**: its sag in still air, cut to that once ([theory](../theory/jumpers.md#cutting-a-jumper-given-by-its-sag)). **Tension**: a riser, taut between its ends, any direction, vertical too ([theory](../theory/jumpers.md#a-riser-a-jumper-given-by-its-tension)). **Rigid**: a tube or bar, straight between its clamps ([theory](../theory/jumpers.md#rigid-jumpers)). Switching starts from 5 m, 1 m or 2 000 N. |
| **length** / **sag** / **tension** | m / m / N | as above | any (a length shorter than its ends' distance cannot hang) | The value. A longer jumper (a larger sag) hangs lower: less clearance below, more to the structure above; a riser's tension is per subconductor at its higher end. |
| **temperature** (not rigid) | °C | 20 (new) | any | The temperature the value holds at; in every weather case it lengthens and shortens with the temperature like the line's wires. |
| **stiffness EI** (length or sag): **given** and its value, else **factor** | N·m², — | unticked: factor, its [route's](route-parameters.md), else the project's (0.2), said beside it | EI 0 or more (0: hinged ends, [one catenary element](../theory/jumpers.md#hinged-jumper-one-catenary-element)); factor 0.01 – 1 | Its bending stiffness, given, or as a share of the wire's solid-bar stiffness (the result beside it; 0.2–0.35 usual). Stiffer: a rounder loop that sags less between its clamps ([theory](../theory/jumpers.md#clamped-jumper-an-elastic-rod); [default](default-values.md#jumper)). |
| **leaves from at**, **leaves to at** (length or sag) | ° from its tension string | its [route's](route-parameters.md), else the project's (30), said beside it | any | The angle it leaves each clamp at, turned towards the load (drawing above). Larger: steeper out of the clamps — a deeper loop, other clearances to the structure. |
| **bundle**: **its own**, subconductors, **spacing** | —, m | unticked: as the section at its first end (0.4 m when first given) | 1 – 8 | Its own bundle, else its section's: more subconductors weigh more and take more wind. |
| **Strings and posts holding it** (?), each **clamp n**: the **structure**, the **wire point**, **at**, **long**, **Remove…** (Remove / Keep) | —, —, share, m | its first end's structure and its first free wire point; the first clamp at 0.5, a later one halfway from the last to the end; the project's clamp length (0.1 m) | a structure at one of its ends; a wire point without a set on one string, two or a post; at 0.01 – 0.99; long 0.01 – 1 | A clamp on a string of the structure swings and turns freely, holding the jumper there; on a fixed post insulator it stays at the post's top and turns freely ([theory](../theory/jumpers.md#a-clamp-on-a-post-insulator)). The jumper is straight through the clamp ([theory](../theory/jumpers.md#support-clamps-a-rod-with-rigid-pieces)). **Remove…** asks first; its strings or post stay on the structure. |
| **Lengths between the clamps**, **total** | m | the pieces of its length | each 0.05 or more | The cut lengths of the pieces: their sum is the jumper's length, and they place the clamps. |
| **Add a clamp on a string or post** | — | — | a jumper given by its length, without a support string (the hover says why not) | Adds a clamp. |
| **Apply** (Enter) / **Cancel** (Escape) | — | — | — | One step; Cancel changes nothing. |

A riser has no strings or posts holding it, no stiffness and no exit
angles; a rigid jumper has no strings or posts holding it either. A jumper with a support
string keeps it (Jumpers table); the window says so.

### Edit on an alignment point

![The alignment point window: where it is, the structure it is tied to and the alignments it is on](../images/tools/tool-edit-alignment-point.png)

Edit on an alignment point opens **Alignment point *id***. Every value
is in the alignment point's row of the line file.

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | This section. |
| **id** | — | — | not changed here | |
| **description** | — | empty | free text | |
| **tied to** | — | *(free)*, or the structure standing on it | *(free)*, the line's structures | Tied: it sits under that structure and follows it when it moves (the window says so). |
| **E**, **N**, **z** | m | its place | any; typed only when free (z only with **on the ground** unticked) | Its coordinates ([coordinates](../theory/conventions.md#coordinate-conventions)): the alignment's course, so the profile, the stations and every structure placed along it. |
| **on the ground** (free) | — | ticked when made on the ground | — | Ticked: **z** follows the ground under it. |
| **On the alignments**: each alignment (its route), its place **#**, **×** | — | where it is | # 1 – the alignment's points | Its place along each alignment it is on (1: the first point): the order of the alignment's points, so its course. **×** takes it off that alignment; the point stays (with none, the window says it waits to be used). |
| **+ on another alignment…** | — | — | the alignments it is not on | Puts it on another, at the place along it where it fits best. |
| **Apply** (Enter) / **Cancel** (Escape) | — | — | — | One step; Cancel changes nothing. |

A point shared by several alignments (a junction) is one point: moved,
it moves on all of them. The profile follows at once.

### Edit on a span point

![The window of one span point: its place, label, description and, for an object, its kind and fields](../images/tools/tool-edit-span-point.png)

Edit on a span point (or a point on a jumper) opens **Point *label* of
*section*, span *n*** (or **Point *label* of jumper *id***): the [Add on
span](tools-wires.md#add-on-span) window for this one point, with the
same controls in the same order — **point** or **object**, **place
by**, **at**, **label**, **description** and the object's fields — and
their units, defaults and ranges as given there. What differs:

- the **spread** and **regular spacing** choices are not offered: one
  point is edited;
- a new **label** is followed by everything that names the point
  (spreads, spacers, taps);
- the new place is drawn and described as the Add on span window's
  ([Where it goes](tools-wires.md#add-on-span)), on the wire as solved
  now (with the point where it was: display only);
- **Apply** changes the point as one step; **Cancel** (Escape) changes
  nothing.

### Edit on a spacer

Edit on a spacer opens **Spacer *id***, the window [Add
string](tools-structures.md#add-string) opens for a new spacer:

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | This section. |
| **ends** | — | the two span points picked | — | Its two span points ([Tap clamp or spacer clamp](../theory/line-objects.md#tap-clamp-or-spacer-clamp)). |
| **id** | — | the next free `SP…` | unique; typed only when new | |
| **description** | — | empty | free text | |
| **insulator** | — | *own values* | own values; the insulator assemblies of the library | An assembly fills in its weight, wind area, stiffness and length (and ticks **given**). |
| **length**: **given** and its value | m | unticked: the distance between its ends where the wires hang at stringing (3 m when first ticked) | 0.01 – 100 | Shorter than that distance: it pulls the wires together; longer: it pushes them apart. |
| **weight** | N | 0 | 0 or more | Half at each end: the wires sag a little more there. |
| **wind area** | m² | 0 | 0 or more | The wind on it, half at each end ([wind](../theory/wind.md#strings-objects-spacers-jumpers-posts)). |
| **stiffness EA** | N | the project's (5·10⁷) | 1 or more | Its axial stiffness ([truss element](../theory/wirefe.md#truss-elements); [default](default-values.md#insulator)): softer, the wires' pull stretches it more. |
| **compression**: **takes compression** and its limit | N | ticked, the project's limit (10 000) | 0 or more | Ticked: it acts both ways, and a compression beyond the limit is **flagged**, not limited ([default](default-values.md#spacer)). Unticked: it goes slack when pushed. |
| **Apply** (Enter) / **Cancel** (Escape) | — | — | — | One step; Cancel changes nothing. |

### Edit on a LiDAR point

With LiDAR points clickable (Edit › Snap › LiDAR points), Edit on one
opens the **LiDAR point** window: its **easting**, **northing** and
**height** (m), its **class** (from the project's class scheme; its
roles beside), and its intensity and returns as stored (kept). **Apply**
changes the point as one step; the views and the checks that read the
cloud follow. A viewer, or a cloud that is not the project's own, sees
the window read-only. More: [Editing LiDAR points](lidar-points.md#editing-lidar-points).

### Edit on a kept measurement or a note

![The window of a kept measurement: its value, who made it and when, its label, Save, Delete and Cancel](../images/tools/tool-edit-measurement.png)

Edit on a measurement kept in the project, or on a note (their orange
lines and labels), opens a window titled by its kind and id.

| Control | Unit | Default | Allowed | What it does |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | This section. |
| its value (a measurement) | the measurement's | — | — | Computed again in the weather case shown ([theory](../theory/measurements.md)). |
| *by* who, and when | — | — | — | Who kept it. |
| **Label** (a measurement) / **Text** (a note) | — | its text | free text; a note's not empty | Written before the value in the views and the panel. |
| **Save** (or Enter in the field) | — | — | — | Keeps the new text (one change). |
| **Delete** | — | — | — | Deletes it from the project (one change; Edit › Undo brings it back). |
| **Cancel** (Escape) | — | — | — | Changes nothing. |

See [The Measurements panel](tools-measure.md#the-measurements-panel).

## Delete

![The confirmation of a deletion: what also goes, listed, then Delete all or Cancel](../images/tools/tool-delete.png)

**What it is for.** Delete removes the object clicked from the line,
with whatever cannot stay without it.

**How to use it**

1. Hold **Delete** (slot 3 of the default hotbar).
2. Click what to delete in the 3D view or a cross-section:

   | Clicked | What goes |
   |---|---|
   | a structure | the structure; its sections, jumpers… are listed first |
   | a string (or its wire point) | the strings of its set, with what goes with them (the sections through it and their jumpers) |
   | a span | its whole **section** |
   | a jumper | the jumper |
   | a span point | the point, with everything hanging on it: the spacers clamped on it and the jumpers tapped on it (with those hanging on them) |
   | a jumper point | the point, with the jumpers hanging on it |
   | a spacer | the spacer |
   | a spread load | asked: see below |
   | an alignment point | the point, off every alignment it is on (asked first when on several) |

3. When nothing else goes with it, it is deleted at once. Otherwise the
   window **Delete *what*?** lists everything that is also deleted or
   changed, by kind. Check the list, then **Delete all** — or
   **Cancel** (Escape).

**The windows, control by control.** Each opens with **User guide ↗**
(this section) and a short text saying what goes; every one of them is
one change of the project (Edit › Undo, ⌘Z, brings it all back).

| Window | Control | What it does |
|---|---|---|
| **Delete *what*?** (something else goes with it) | the list *This also deletes or changes* | Everything that goes or changes with it, by kind, with the count of each (in a scroll box). |
| | **Delete all** | Deletes it all as one step. The window does not take Enter. |
| | **Cancel** (Escape) | Nothing is deleted. |
| **Delete alignment point *id*** (a point on several alignments) | a tick per alignment (its route) | The alignments to take it off. |
| | **tick all**, **tick none** | All or none of the ticks. |
| | **Delete from all** | Deletes the point: off every alignment. |
| | **Take it off the ticked ones** (greyed with none ticked) | Off those only; it stays on the others, the points around keep their order (all ticked: the point is deleted). |
| | **Cancel** (Escape) | Nothing changes. |
| **Delete spread *name*?** (a spread load) | its two points, and what keeps each | Which of its points are bare and used by nothing else. |
| | **Spread only** | The spread goes; its points stay as bare points. |
| | **Spread and its points** (greyed when none is free) | The spread and those of its points that are bare and used by nothing else. |
| | **Cancel** (Escape) | Nothing changes. |
| **Delete span point *label*?** (a point a spread ends on) | the list *This also deletes* | Its spreads (a spread needs both its points) and the spacers on it. |
| | **Delete the point and its spreads** | Their other points stay. |
| | **Cancel** (Escape) | Nothing changes. |

**Keys.** The confirmation does not take Enter: click **Delete all**.
Escape cancels every one of these windows.

**Good to know**

- A string of a structure **type** is left out of that one structure
  (the type itself is not changed).
- **Delete** or **Backspace** deletes what is selected, the same way;
  **Delete…** in an object's right-click menu too.
- **Undo**: every deletion is one change; Edit › Undo (⌘Z) brings
  everything back.

## Go to structure

![The Go to structure window: the search field (search: number, type or route), the list (here T3 chosen; each entry its number, type and, with several routes, routes), Go and Cancel](../images/tools/tool-goto.png)

**What it is for.** Go to structure brings the views to a structure you
find by its number, type or route, or choose from a list, and selects it.
It changes nothing.

**How to use it**

1. Press **G** (or hold the tool, slot 4 of the default hotbar, and
   click in the 3D view; or Edit › Go to structure…). The window opens
   on the structure clicked or selected, else on the first one listed,
   the keyboard in its search field.
2. Type the structure's number (*T112*, or part of it: *112*), its type
   (*DA 40*) or, in a project of several routes, its route: the list keeps
   what matches, the structure whose number is what you typed first, and
   the first match is chosen. Or choose the structure in the list.
   With routes chosen in [Versions › Working on…](working-on.md#lists-you-choose-from)
   their pylons come first, the rest under **Other routes**, closed until
   you open it; the search finds both.
3. **Go** (Enter): it is selected, the 3D camera comes within 150 m of
   it and the plan is centred on it. **Cancel** (Escape) closes the
   window.

**Decision (2026-12-11):** "also the go to tool should have a search
option where we can enter a pylon number in addition to the current list
in case projects get too big" — a search field above the list, filtering
it as you type.

**Decision (2026-12-17):** "the go to tool and all tools that have a pylon
list should show the working on line and have a "hidden" list under that can
be opened where the rest of the routes are the search can still find them but
i want the worked on routes to appear first" — built, in active development
(not approved yet).

![Go to structure with two of five routes worked on (invented): the list scrolled down past the pylons of Route north to Other routes (12), opened: Route south open with its five pylons, Route branch and Route valley closed](../images/tools/tool-goto-other-routes.png)

| Control | Default | Allowed | What it does |
|---|---|---|---|
| **User guide ↗** | — | — | This section. |
| **search** (*search: number, type or route*) | empty: every structure listed | any text | Keeps in the list the structures whose number, type or route (with several routes) contains it, upper or lower case alike; the first match is chosen. *n structure(s) match* below it, with routes chosen also how many of them are *on the routes worked on*; *No structure matches "…"* in red when none does — **Go** and Enter are then greyed out. |
| the structure list (each with its type; with several routes, its routes) | the structure clicked or selected, else the first listed (with a search: the one whose number you typed, else its first match) | the structures matching the search | The structure to go to; a double-click goes there at once. |
| **Other routes (n)** (with routes chosen) | closed; open while you search | open, closed; each route inside too | The pylons of the routes not worked on. Go to goes there all the same; their wires are not calculated. |
| **Go** (Enter) | — | — | Selects it; the 3D camera comes within 150 m of it, the plan is centred on it. Nothing in the line changes. |
| **Cancel** (Escape) | — | — | Closes the window. |

**Good to know.** G works whatever tool you hold (not while typing in a
field). Go to structure needs no editing rights.
