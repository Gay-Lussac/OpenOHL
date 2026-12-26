# Tools: Wires

*Built, in active development (not approved yet).* The three tools of
the **Wires** theme put the wires on the structures: **String wire**
strings a section through strings you click, **Add jumper** joins
section ends with a jumper, **Add on span** puts a point, an object or a
spread load on a wire. This page explains each tool, its windows and
every field. A section is a wire strung in one piece between two tension
points; a span is the wire between two consecutive structures of it; a
jumper joins two wire points with sets ([Glossary](glossary.md#sections-spans-and-jumpers)).
The tutorial strings a first line in [5. Stringing the
wires](../tutorial/05-stringing.md) and [6. Jumpers](../tutorial/06-jumpers.md).

## String wire

![The String wire: new section window: wire type, circuit, phase and how it is sagged](../images/tools/tool-edit-section.png)

**What it is for.** String wire makes a new **section**: you click the
strings it runs through, in line order, and it is strung through their
wire points.

**How to use it**

1. Hold **String wire** (slot 8 of the default hotbar). While it is
   held, strings can be clicked whatever Edit › Snap says.
2. Click the strings in line order — the tension string at its start,
   the suspension strings, the tension string at its end. A draft line
   joins them; the status bar counts the points.
3. Press **Enter** (two strings at least): the **String wire: new
   section** window opens.
4. Check the wire type, circuit, phase and how it is sagged, then
   **Apply** (Enter): the section is strung and solved in every weather
   case.

**Keys.** **Enter** ends the points. **Backspace** takes the last point
back. **Escape** gives the wire up — from the window too (its Cancel);
String wire stays held. In first person the first Escape only frees the
mouse (the points kept) and the second gives the wire up.

**The window** has the fields explained under [Edit on a
section](tools-general.md#edit-on-a-section-a-span). A new section starts:

- **like** the section of the span selected, else the section it
  continues (from the same wire point, or from one hanging from the same
  attachment point: the other side of a tension structure), else the
  line's first section — its wire type, circuit, system and bundle;
- with no section to copy: the library's first wire type, 20 kN at
  20 °C, one wire;
- **in the blocks**, always (a clipped section's lengths belong to its
  own spans);
- its **circuit and phase** those of the section it continues; else the
  circuit's **next phase** at its first structure — the first of the
  circuit's phase labels not yet strung there, or, all strung, the
  number after the last (`L2` → `L3`);
- its **id**: the next after the line's last section.

**Good to know**

- A string already in the section is refused (the status bar says so);
  clicking the last one again does nothing.
- Opening a menu gives up the wire being strung.
- **Pick points again** in a section's window holds String wire to pick
  that section's strings again; Enter opens its window with the new
  points.
- **Undo**: the new section is one step.

## Add jumper

![The window of the jumper at T3, the same as a new one: its ends, wire type, how it is given, its stiffness and the strings and posts holding it](../images/tools/tool-edit-jumper.png)

**What it is for.** Add jumper joins section ends with a **jumper**: all
the jumpers missing at a structure at once, or one jumper between two
strings or posts you click, through suspension strings and posts if you
wish, or from a **tap** (a clamp on a span or on another jumper).

**How to use it — the jumpers missing at a structure**

1. Hold **Add jumper** (from the inventory or Edit › Tools › Wires; or
   right-click a structure: **Add jumper**).
2. Click the structure. The jumpers missing there are added: between two
   section ends (first or last points) of the same circuit and phase that
   no jumper joins yet, each given by a sag of 15 % of the distance
   between its ends (0.3 to 3 m) at 20 °C. Ends that cannot be paired are
   named in the status bar.

**How to use it — one jumper between two strings or posts**

1. Click the string at its first end: one holding a section's wire (its
   wire point's set is used by a section), or a **post insulator** whose
   wire point has a set.
2. If the jumper passes through **suspension strings** or **post
   insulators** of the structure, click them in order (those to a wire
   point **without** a set).
3. Click the string or post at its other end.
   - With nothing in between: the **New jumper** window opens.
     Nothing is added before **Apply**; it offers a **length**, the least
     it can have (the straight distance between its ends, rounded up to
     the cm) — choose **length**, **sag**, **tension** or **rigid** there.
   - Through strings or posts: the jumper is added with a clamp on each
     of them, given by the **lengths between its clamps** (each first 3 %
     over the straight distance), and its window opens to type them.

**A post insulator: an end, or passed through?** Its wire point's **set**
decides ([Edit on a string](tools-general.md#edit-on-a-string)):

- **with a set** (as Add post insulator makes it) the jumper **ends** at the
  post's top, held at the post's exit angle. A second jumper can go on from
  there.
- **without a set** (untick it) the jumper **passes through** a clamp on the
  post's top, which turns freely.

Either way the post carries the jumper: its load and moment are in the
structure loads, its ratings in the string check
([theory](../theory/post-insulators.md#a-jumper-passing-through-its-clamp)).

**How to use it — from a tap**

1. Click a span point or a jumper point that holds a **clamp** (put one
   there with [Add on span](#add-on-span): object, a tap clamp
   template).
2. Click its other end: a string, or another tap's clamp. The jumper is
   added, given by its length (3 % over the distance between its ends),
   and its window opens.

The window's fields are explained under [Edit on a
jumper](tools-general.md#edit-on-a-jumper).

**What you see while laying it out.** As with [String wire](#string-wire),
what you clicked is drawn in yellow in the 3D view (and the cross-section
panels): its first end (the string's wire point, or the tap's clamp where
the wire is solved), then each suspension string or post it passes
through (its wire point), with a straight yellow line from each to the next in click
order. While the **New jumper** window is open, its two ends and the line
between them stay drawn; once it is added, or given up, the yellow goes.
The line is only the order of the clicks: the jumper's shape is solved
when it is added.

![A jumper's two ends at a structure picked: each end yellow, a yellow line between them, the New jumper window beside](../images/tools/add-jumper-drawn.png)

**Keys.** **Backspace** takes the last click back: the last string or
post, then the first end. **Escape**, or the first end clicked again,
cancels a jumper being laid out.

**Good to know**

- A wire point whose set **no section uses** is refused as an end, with
  the reason: to pass the jumper through such a string, untick its wire
  point's set in the string window, then click it between the jumper's
  ends.
- **Joining two conductor paths.** A jumper between conductors of two
  different conductor paths (another circuit name, phase or system) is
  not added at once: a window asks first, then which path's name, phase
  and system stay. See [Editing](desktop-app.md#editing) (*Add a
  jumper*).
- An edit the line cannot solve (a sag no shape fits) is refused with
  the reason in the window, which stays open to choose another way.
- **Undo**: the jumpers added at a structure are one step; each jumper
  added otherwise is one step.

## Add on span

![The On span window: a bare point, an object or a spread, where on the span, its label and its object](../images/tools/tool-on-span.png)

**What it is for.** Add on span puts something on a wire: a bare **span
point** (a spacer's or a spread's end), a point with its **object** (a
marker ball, a light, a weight, a clamp for a tap or a spacer), or, on a
span, a **spread** load along a stretch of the wire.

**How to use it**

1. Hold **Add on span** (from the inventory or Edit › Tools › Wires; or
   right-click a span: **Point or load on the span…**, a jumper: **Point
   on the jumper…**).
2. Click a **span** or a **jumper** where the point should go. The **On
   span *n* of *section*** (or **On jumper *id***) window opens, placed
   where you clicked.
3. Choose what to add and where, then **Apply** (Enter).

**The window**

At the top, the span (its horizontal length, and its structures'
stations when they stand on one alignment) or the jumper (its length,
its ends' distance apart).

![Where Add on span puts a point: on a span from the back structure to the ahead structure, a point placed by a fraction of the span's horizontal length, by a distance from the back structure, or by a station of the alignment; regular spacing repeats points from the first to the last every spacing; a spread is a load in N per metre between its start and its end](../images/tools/span-place.svg)

*How a place on a span is given; regular points; a spread.*

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **User guide ↗** | — | — | — | This section. |
| **point** / **object** / **spread** | — | point | spread only on a span, and not when editing | A bare point (a spacer's or a spread's end; a clamp can be put on it later); a point with its object; or a spread load between two new points. |
| **place by** | — | distance on a span, fraction on a jumper | **fraction**, **distance**, **station** (a span whose structures stand on one alignment; else greyed) or **length along it** (a jumper) | How the place is written (drawing above); the place itself is kept when switching. |
| **regular spacing** | — | unticked | not for a spread, not when editing | Points or objects repeated from **first** to **last**, every **spacing**; the number of places is shown under the fields. |
| **at** / **first** / **start** | —, m, m, `st.` m | where you clicked, to 0.1 m | fraction 0 – 1; distance 0 – the span's horizontal length; length along 0 – the jumper's length; a station inside the span (refused, saying why, in a gap of the station equations) | The place: where the object's weight, ice and wind act on the wire, so the sag under it and the clearance there ([point loads](../theory/sagtension.md#point-and-distributed-loads), [FE](../theory/wirefe.md#point-loads-marker-balls-and-other-bodies)). |
| **last** / **end** | as above | 10 m on from the first | as above | The last regular point, or the spread's end. |
| **spacing** | m | 50 | 0.1 or more | The distance between regular points. |
| **label** | — | the next free (`P1`…; a spread: its first point's) | unique on the section (jumper) | The point's name: spreads, spacers and taps name it. |
| **description** | — | empty | free text | |

For a **spread**:

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **template** | — | *own values* | the object library's spread templates | Fills in the load and what it is on. |
| **load** | N/m | 10 | any (downward positive) | Downward, per metre of conductor between its start and end: the sag of the span and the tension of the section grow ([theory](../theory/sagtension.md#point-and-distributed-loads)). A value changed makes it *own values*. |
| **load on** | — | the whole bundle | **the whole bundle**, **each subconductor** | Shared by the subconductors, or on each (the bundle carries the load × the bundle); on a bundle the **whole bundle**'s load per metre is shown. |

For an **object** ([The objects](../theory/line-objects.md#the-objects)):

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **template** | — | the first body template | the object library's point templates (marker balls, a light, a bird diverter, a weight, a tap clamp, a spacer clamp: typical values, to check), or *own values*; on a jumper no spacer clamp | Fills in its weight, shape, sizes, drag and kind. |
| **weight** | N | the template's | 0 or more | The whole bundle's — or one object's when *per subconductor* is ticked: the wire sags more under it. |
| **per subconductor** | — | the template's (the clamps ticked) | — | Ticked: one on each subconductor — drawn on each, its weight, ice and wind counted once per subconductor (the wind on each without shielding: on the safe side, [On a bundle](../theory/line-objects.md#on-a-bundle)). Unticked: one for the whole bundle; on a bundle the **whole bundle**'s weight is shown (e.g. *120.0 N (4 × 30.0 N)*). |
| **advanced: kind, shape and sizes, drag, forces** (on a jumper: without *forces*) | — | unticked (a point edited: ticked when it has its own values or a force) | — | Shows the fields below. A value changed from the template makes it *own values*. |
| **kind** | — | the template's | **body** (hangs on the wire); **tap clamp** (a jumper starts there); **spacer clamp** (an interphase spacer's end, span points only); **clamp (either)** | A clamp is a hinge, forces only ([Tap clamp or spacer clamp](../theory/line-objects.md#tap-clamp-or-spacer-clamp)). |
| **shape** and its sizes | m, m² | the template's (switching: sphere 0.6; cylinder 0.25 × 0.6, along; box 0.3 × 0.2 × 0.4; areas 0.1 m² wind, 0.2 m² ice) | point, sphere (**diameter**), cylinder (**diameter**, **length**, **axis**: along the wire, across the line, vertical), box (**along**, **across**, **height**), areas (**wind area**, **ice surface**); sizes 0 – 100 | The area the wind blows on and the surface ice grows on ([wind](../theory/wind.md#strings-objects-spacers-jumpers-posts)): larger, more swing and sag in wind and ice. |
| **drag** | — | 1 (none given) | 0.01 – 5 | The drag coefficient on its wind area. |
| **clamp length** (clamp (either)) | m | 0 | 0 – 5 | The length of the clamp: the wire is straight through it. |
| **force across** (?) (a span's point only) | N | 0 (none) | −1 000 000 – 1 000 000 | A constant horizontal force on the wire there, the whole bundle's (`force_across`), the same in every weather case whatever side the wind comes from — a tap's pull, a hold-down, a stay. **Positive to the right looking ahead** (in the section's order, from its first point to its last), square to the span's chord in plan; negative to the left. It pulls the wire aside there: other swings, clearances and structure loads. Only the finite elements take it: a section solved by the ruling span leaves it out and says so, NOT ON THE SAFE SIDE (solve it by FE) ([A constant force across or along the line](../theory/wirefe.md#a-constant-force-across-or-along-the-line)). A jumper's point has none (its solve takes no such force). |
| **force along** (?) (a span's point only) | N | 0 (none) | −1 000 000 – 1 000 000 | The same along the line (`force_along`): **positive ahead** (towards the section's last point) along the span's chord in plan, negative back. It moves the point along the span: other sags in the spans next to it, other tensions. |
| **Apply** (Enter) / **Cancel** (Escape) | — | — | refused, with the reason, while a value is wrong | One step, however many points it adds. |

**Where it goes — before it is added**

While the window is open, what it would add is drawn where it goes, and
moves as you type or drag its place, switch point / object / spread or
tick regular spacing:

- in the **3D view** (and the cross-section panels): a light blue dot on
  the wire at each place, with a thin light blue line straight down to
  the ground under it; a spread's stretch of the wire in light blue;
- in the **plan** and the **profile**: a light blue ring at each place
  (the profile: one alignment shown), a spread's stretch.

At most the first 200 regular places are drawn. Under the fields,
**Where it goes** says, for the place (*at*; *first* and *last*, or a
spread's *start* and *end*):

| Line | What it says |
|---|---|
| **along the wire** | The length of wire from the span's back end (the back structure's clamp; a jumper's first end) to the place, and from the place to the ahead end, m. |
| **horizontally** | The horizontal distance from each end, m (as the place is given by *distance*). |
| **st.** | The place's station, as the alignment shows it (a span whose structures stand on one alignment). |
| **above the ground** | The wire's height above the ground straight under the place, m (where the ground is known). |

**This is display only.** It is read off the wire as it is solved now, in
the weather case shown, *without* what you are adding: nothing is solved
again while you choose, and the window says so. The wire's shape with the
object's weight, ice and wind there — the sag it adds under it, so the
clearance there — is solved when it is added (**Apply**). To see that
effect, add it, then [measure](tools-measure.md) there or look at the
clearances (Undo takes it back). Where the wire is not solved in the case
shown, nothing is drawn and the window says so.

![The On span window's place drawn on the wire before it is added: a light blue dot on the span, a thin line down to the ground, and the window's Where it goes lines](../images/tools/on-span-drawn.png)

**Good to know**

- The objects are drawn on the wires by their shape; a bare point as a
  small blue cross, a spread as an orange stretch. On a bundle a clamp is
  drawn on every subconductor (a body too, when ticked *per
  subconductor*). They are listed in Project › Sections › Span points and
  loads.
- A jumper does not start from a spacer clamp, and a spacer does not end
  on a tap clamp: each is refused, saying why.
- The [Edit](tools-general.md#edit-on-a-span-point) tool on a point
  opens its own window; [Delete](tools-general.md#delete) on a spread
  asks whether its points go too.
- **Undo**: Apply is one step, however many points it adds.
