# String builder

*Built, in active development (not approved yet).* **Project › Structures ›
String builder…** in OHL-Design builds an **insulator assembly's volumes**
— the top fitting, the insulator, the arcing horns, the clamp, a grading
ring, a yoke — from basic shapes: spheres, cylinders, boxes, cones and
tori, each **grounded**, **electrified** or **insulated**. The volumes ride
on every string with the assembly's library label and are what the
[Internal clearances](internal-clearances.md) check measures. The window
docks with 📌 like the check windows. It opens on the selected string's
assembly (else the one shown last); the String shapes and Insulator assemblies
tables open it on any assembly with their **String builder on**
drop-down (the same search as the window's assembly picker).
**String builder: user guide ↗** opens this page.

![The String builder on the example's invented double suspension string: the assembly and its string length 3.500 m, Start from I string, V string, Double string, the Add buttons for the common fittings, Strings 2, Arrangement across, Spacing 0.450 m, Swing across, Swing along and Twist free; the shapes top fitting (sphere, grounded), insulator (cylinder, insulated) and yoke (box, electrified, shared) with Copy and delete; the top fitting's fields; on the right the preview from the front, the two strings side by side with the yoke under them, and from the side](../images/structures/string-builder.png)

![The String builder on the example's invented single suspension string after Start from › I string: the shapes top fitting, insulator, tower-side horn, line-side horn and clamp listed with their sizes and positions and drawn on the string from its top to the wire point; changes not saved](../images/structures/string-builder-preset.png)

*Above: an assembly of two strings with a shared yoke (the example's
invented values). Below: a single string after **I string** — the
invented starting sizes of the preset, to be set to the real fittings.*

## Where a shape sits

![A string from its top to the wire point, in its own axes: the axis down the string, across to the right, along square to both. A shape's centre is on the axis at its position from the top — a fraction of the length (0 the top, 1 the wire point) or metres — moved by its offset across and along. Cylinders, cones and boxes have their length on the axis; a torus lies square to the axis, around it, its outer diameter D and its tube t. Grounded shapes at the top in grey, the insulator pale, electrified shapes at the wire end in orange](../images/structures/string-shapes.svg)

*A shape's position runs along the string from its top; its offsets move
it off the axis; its state says what it is measured against.*

## The window, control by control

Top to bottom on the left; the preview on the right; the buttons at the
bottom.

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **String builder: user guide ↗** | — | — | — | Opens this page. |
| **Assembly** | — | the selected string's assembly, else the one shown last | the insulator assemblies (`id — name`, kind, length) | The assembly whose shapes are built: a drop-down with a **search** at its top, as in the [library pages](library-editors.md#the-page-control-by-control) — it lists the assemblies the line worked on uses; typing finds the others too, greyed, after them. *(changed)* beside it while there are changes not saved; another assembly picked then asks first: **Discard them, open …** or **Stay** (Save to the library keeps them). Under it: the assembly's **string length** (and *each leg of a V* for two strings to one clamp) — positions run from its top (0) to the wire point. |
| **Start from**: **I string**, **V string**, **Double string** | — | — | — | Replaces the shapes with a usual assembly's (**Revert** brings them back until saved). **I string**: a grounded top fitting, the insulator (insulated), a grounded tower-side and an electrified line-side arcing horn, an electrified clamp. **V string**: each leg's shapes (the line places both legs, each carries the assembly's shapes): a grounded top fitting, the insulator, an electrified clamp and grading ring at the wire point. **Double string**: two strings across, 0.45 m apart, each its grounded top fitting and insulator; one electrified yoke, clamp and grading ring shared. The freedoms are kept. The sizes are **invented starting values** (no manufacturer's): set them to the real fittings. |
| **Add**: **+ Top fitting**, **+ Insulator**, **+ Arcing horns**, **+ Clamp**, **+ Grading ring**, **+ Yoke** | — | — | — | Adds one common fitting (invented sizes): a grounded box at the top (shackle, socket); an insulated cylinder over the string's length less 0.3 m; two cones 0.25 m across, grounded at the top and electrified at the wire end, tips towards each other (the arcing gap); an electrified box at the wire point; an electrified torus 0.15 m above the wire point, 0.5 m across, tube 60 mm; an electrified plate at the wire end shared by all the strings, as wide as their spacing and 0.15 m. |
| **Strings** | — | the assembly's (1) | 1 – 4 | Several strings in one assembly (double, triple). The line models them as **one string on their middle**; each string's copy of a shape is moved by its offset, parallel to it; a shared shape is placed once, on the axis. Going to 2 or more sets the spacing to 0.45 m if it had none. |
| **Arrangement** (2 strings or more) | — | the assembly's (across) | across, along, triangle (three) | Side by side across the line, one behind the other along it, or at the corners of an equilateral triangle of side *spacing*, one corner ahead. |
| **Spacing** (2 strings or more) | m | the assembly's (0.45 when strings go above 1) | 0.01 – 50 | Between the strings' axes. |
| **Swing across**, **Swing along**, **Twist** | — | the assembly's (free in a new one) | free, blocked | Whether the shapes turn with the string: **free** — with its solved swing across, along, and (twist) across the conductor's direction; **blocked** — they keep the still-air orientation (twist: the structure's axes). The shapes stay on the solved axis either way; a blocked freedom turns the shapes only, not the string ([theory](../theory/internal-clearances.md#placing-the-volumes-on-a-solved-string)). |
| **Shapes (n)**: the list | — | the assembly's | — | Each shape: its state's colour, its **name** (a click selects it: its fields below), kind · state, sizes and position in words (*0.120 m at 0.950 (3.33 m)*, *off …* with offsets, *shared*). *No shapes yet* when empty. |
| **Copy** | — | — | — | Duplicates the shape under it (a free name). |
| **🗑** | — | — | — | Removes the shape. |
| the **kind** list and **+ Shape** | — | sphere | sphere, cylinder, box, cone, torus | Adds one shape of that kind, electrified, at the string's middle, with usual sizes to be set. |
| **Name** (selected shape) | — | its own | unique on the assembly | A line's string overrides a shape of its assembly by name (String shapes of the line); to leave one out at that string, override it as insulated. |
| **Kind** | — | its own | sphere, cylinder, box, cone, torus | Its axis (cylinder, cone, box length) lies on the string's axis; a torus lies square to it, around it. Changing the kind keeps the sizes it takes. |
| **State** | — | its own | electrified, grounded, insulated | **Electrified** (the line's potential: clamp, line-side horn, grading ring, yoke) — measured against the structure and the grounded shapes. **Grounded** (the structure's potential: top fitting, tower-side horn) — a target. **Insulated** (the insulator itself, whose length is insulation) — drawn, never measured. |
| **Position**: **fraction** / **metres** and its value | —, m | its own | fraction 0 – 1; metres 0 – the string length | Its **centre** along the string from the top (0) to the wire point. A fraction follows the length when it changes; metres stay from the top. Switching converts. |
| **Diameter** (sphere, cylinder) | m | its own | 0 – 49 (a size above 0 is at least 1 mm) | Its diameter. |
| **Length** (cylinder, box, cone) | m | its own | 0 – 49 | Along the string's axis, centred on its position. |
| **Width**, **Depth** (box) | m | its own | 0 – 49 | Across, along. |
| **Diameter**, **End diameter** (cone) | m | its own | 0 – 49; one of the two above 0 | At its end nearer the top, at its end nearer the wire point (0: a point). |
| **Diameter**, **Tube** (torus) | m | its own | 0 – 49; tube less than half the diameter | The ring's **outer** diameter (over the whole ring), its tube's diameter; the tube's centre line has diameter (diameter − tube). |
| **Offset across** | m | 0 | −49 – 49 | Its centre off the axis, across (a horn beside it): the structure's right with the twist blocked, across the conductor with it free. |
| **Offset along** | m | 0 | −49 – 49 | Its centre off the axis, along (across × the axis): ahead for a string hanging straight down, upwards for a strain string. |
| **Shared** — *one for the assembly* (2 strings or more) | — | off | — | Placed once on the assembly's axis (a yoke), else copied onto each string. |
| the **preview** | — | — | — | The assembly in its own axes in still air: **front** (across) and **side** (along), its top at the top, the wire point at the bottom; grounded grey, electrified orange, insulated pale (as the 3D view draws them), the selected shape outlined; a torus seen edge-on. A click on a shape selects it. |
| **Save to the library** | — | — | greyed out without changes, or while a shape or the assembly is wrong (hover: why) | Writes the assembly's file among the insulator assemblies, as the String shapes table does: **one change** (Undo takes it back). Every string with this label carries the shapes. *changes not saved* beside it until then. |
| **Revert** | — | — | with changes | The library's shapes again (the changes here dropped). |
| **Internal clearances…** | — | — | — | Opens [Internal clearances](internal-clearances.md): the electrified shapes and the conductors against the structures and the grounded shapes (save first). |

What is wrong is said under the fields (a tube too thick for its ring, a
position beyond the string, a cone with both diameters 0), and the
outcome of a save under the buttons. A builder without changes follows
the library (an Undo, a table edit).

## What the shapes change

Nothing in the line's solve: the shapes have no weight and no wind area
(those are the assembly's own values in the Insulator assemblies table). They change
the **internal clearances**: an electrified shape standing out towards the
body shortens the distance found; a string without shapes is measured from
its wire point alone and marked *NOT ON THE SAFE SIDE* there ([theory ›
Distances](../theory/internal-clearances.md#distances)). How the shapes are
placed on each weather case's solved string, how a torus is measured (by
chords, at most 0.5 mm nearer than it is: conservative) and what is
simplified: [theory › Placing the volumes on a solved
string](../theory/internal-clearances.md#placing-the-volumes-on-a-solved-string).

The file keys (`[[shape]]` of the `.ohli`, the freedoms, `strings`,
`arrangement`, `spacing`): [Volumes on the
strings](structure-library.md#volumes-on-the-strings).
