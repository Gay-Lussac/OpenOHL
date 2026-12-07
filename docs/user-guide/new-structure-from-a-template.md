# New structure from a template

*Built, in active development (not approved yet).* **Edit › Tools › New
structure from a template…** in OHL-Design builds a **structure type of
level 1** — its attachment points, strings and wire points with their
sets — from a [structure template](structure-library.md#structure-templates-ohlpt):
the face of a structure given by a few named dimensions. One window builds
a **suspension** type or a **strain** type (two types: build one, switch,
build the other); a type built before from a template is **built again**
from its recorded values. The type goes into the project's structure
types, ready for the [Add structure](tools-structures.md#add-structure)
tool. **New structure from a template: user guide ↗** opens this page.

![The New structure from a template window on the shipped Barrel template: the template chosen, For: Suspension, the template's dimensions with their descriptions, the string length and weight, the type id and name, Save the type; on the right the face drawn looking ahead along the line, each phase's string hanging from its crossarm with its label and set](../images/structures/new-structure-from-a-template.png)

*The window as it opens: the first template by name (the shipped
`barrel-2c`, synthetic dimensions), for suspension.*

## What the values change

![A template's face: the shaft, crossarms at the heights given by the template's parameters (e.g. lower_level, upper_level, peak), each phase's attachment point at its distance across (lower_half), the string hanging from it to the wire point (string length); for strain, two level strings at each attachment along the line, the first at 180° taking the set + 20, the second at 0° the set + 40](../images/structures/template-face.svg)

*The parameters place the attachment points; the string length places
the wire points below them (suspension) or along the line (strain); the
sets follow the template's, + 20 and + 40 for strain.*

## The window, setting by setting

Left, top to bottom; the face is drawn on the right.

| Control | Unit | Default | Allowed | What it does — and what it changes |
|---|---|---|---|---|
| **New structure from a template: user guide ↗** | — | — | — | Opens this page. |
| **Template** | — | the first by name | the templates shipped (`libraries/structure-templates`) and the project's own (its `Structure templates` folder; one of the same id replaces the shipped one) | The face to build; its description is shown under it (and on hover in the list). Choosing one offers its dimensions and string values and names the type after it. Templates that do not read are listed in red above, with why. |
| **or a type built before…** | — | — | the project's structure types built from a template (shown only when there are some) | Opens that type to **build it again**: its template, role and recorded values; its id is kept (greyed out). New parameters of the template take their defaults. |
| **For: Suspension / Strain** | — | Suspension | — | **Suspension**: one string hanging down at each phase, its wire point taking the template's set. **Strain**: two level strain strings at each phase along the line, at 180° (set + `first_offset`, 20 by default) and at 0° (set + `second_offset`, 40 by default). Switching offers the other role's string values; the dimensions stay. |
| each **parameter** of the template (e.g. *lower_level*, *lower_half*, *peak*) | m | the template's `default` | any; the type must build (below) | The template's named dimensions, each with its description: crossarm heights, distances across, the shaft's top. They place the attachment points (`across`, `up` expressions of them) and draw the shaft. |
| **string length** | m | the template's `suspension_length` / `strain_length` | above 0; a suspension string may not reach the ground | Each phase string, from its top to the wire point: the wire hangs this far below the attachment (suspension) or this far along the line from it (strain). Longer: lower wire points (suspension), a longer reach of the wire through the structure. |
| **string weight** | kN | the template's `suspension_weight` / `strain_weight` | 0 to 1 000 kN (10⁶ N; the range is said beside the field, a value outside it is brought back to it) | Each phase string's weight: it hangs on the wire in the line's solve (the swing of a suspension string, the sag near a strain structure) and is a load on the structure. |
| **earth wire string length**, **earth wire string weight** | m, kN | the template's `earth_…` values | as above (the weight 0 to 1 000 kN) | Only for templates with earth wires: their short strings (clamps), as above. |
| **type id** | — | `<template>-susp` or `<template>-strain` (then `-2`, `-3`, … the first free) | not empty; not an id the project already has | The structure type's id (what the structures name). Greyed out when a type is built again. |
| **name** | — | `<template name>, suspension` or `, strain` | any | The type's name, shown in the structure picker and the tables. |
| **Save the type** / **Build it again (keep what was added)** | — | — | greyed out while the type does not build, its id is taken or empty, or the project is read-only | **Save the type** writes it into the project's structure types (one file `<id>.ohls`); the window then shows that type, to build again. **Build it again** replaces only what the template makes — the header, the record of the template and the points, strings and wire points it makes — and keeps everything added since: joints, members, cross-sections, materials, supports, capacity, bodies, extensions, points and strings added by hand. The structures of that type follow at once. What refers to a point the template no longer makes is kept and listed under the button, to look at. |
| the **face** (right) | — | — | — | The face looking ahead along the line (right: +across): the ground, the shaft, a crossarm to each attachment point, the strings (suspension: hanging, in yellow; strain: a dot at the point), each wire point with its label and set(s) (*L1 (1)*; strain *L1 (21/41)*), earth wires in grey. *the dimensions do not make a face* while an expression does not evaluate. |

What blocks **Save**, said in red under the fields: an expression of the
template that does not evaluate with the values typed, an attachment not
above the ground, a string length of 0 or less, a suspension string
reaching the ground (*L1: its string (… m) reaches the ground*), the
shaft's top below the highest attachment, an empty or taken id (*there is
a structure type … already*).

## What it builds

A structure type file (`.ohls`, [Structure types](structure-library.md#structure-types-ohls))
of level 1: the attachment points `A-<label>`, the strings `S-<label>`
(strain: `-1`, `-2`), the wire points `W-<label>` (strain `-1`, `-2`) with
their sets, the type's kind and height for the stick drawing, and a
`[template]` record of the template, role and values (so it can be built
again). Its body — joints, members, sections — is then drawn and designed in
[OHL-Structure](structure-app.md); its strings can be taken into the
project's insulator library with [Put the project's strings in a
library](structure-library.md#put-the-projects-strings-in-a-library).

The calculation: none in this window — it writes geometry. The string
weight and length enter the line's solve as every string's do ([Sections:
sagging and clamping](../theory/wirefe.md#sections-sagging-and-clamping),
[Strings hanging from strings](../theory/wirefe.md#strings-hanging-from-strings)).

## Good to know

- The shipped templates' dimensions and string values are **synthetic**:
  set them to the real structure.
- A project's own templates: `.ohlpt` files in its `Structure templates`
  folder next to the line ([the file format](structure-library.md#structure-templates-ohlpt)).
- OHL-Structure keeps its own templates apart (its **New structure…**):
  [OHL-Structure › Libraries](structure-app.md#libraries).
