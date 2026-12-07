# Colour tool

*Built, in active development (not approved yet).* A small window to choose
a colour, opened from the **colour cells** of the tables (a phase's colour,
an electrical system's colour — the cell's *colour tool* button) and from
the colour buttons of the [vegetation window](vegetation.md); its title
says what it colours (*Colour — Electrical systems: …*). A colour is chosen
on a **wheel** or with **sliders**, or taken from **your palette**: named
colours with what each is used for. **OK** puts the colour in the cell
(still to apply in the table); **Cancel** changes nothing. **Colour tool:
user guide ↗** opens this page.

![The colour tool, Wheel chosen: the hue and saturation wheel with the colour picked ringed, the brightness slider, the old and the new colour side by side with the new one as #rrggbb, the palette with the default colours Phase 1 to 3, Neutral and the systems' colours, each with what it is used for, the fields to add a colour, Export, Import, Defaults, OK and Cancel](../images/structures/colour-tool.png)

![The wheel: the hue round the circle — red to the right, green up on the left, blue down on the left — and the saturation outwards, grey at the centre and the full colour at the rim; the brightness is the slider under it](../images/structures/colour-wheel.svg)

*The wheel: round it the hue, outwards the saturation; the brightness is
its slider.*

## The window, control by control

Top to bottom.

| Control | Unit | Default | Allowed | What it does |
|---|---|---|---|---|
| **Colour tool: user guide ↗** | — | — | — | Opens this page. |
| **Wheel** / **Sliders** | — | Wheel (then your last choice, remembered on this computer) | — | How the colour is chosen below. |
| the **wheel** (Wheel) | — | the old colour | — | Click or drag: round it the **hue**, outwards the **saturation**; the colour chosen is ringed. |
| **brightness %** (Wheel) | % | the old colour's | 0 – 100 | The **value** (brightness) of the colour; 0: black. The wheel is drawn at it. |
| **R**, **G**, **B** (Sliders) | — | the old colour's | 0 – 255 each | Red, green and blue. |
| **H °**, **S %**, **V %** (Sliders) | °, %, % | the old colour's | 0 – 360, 0 – 100, 0 – 100 | Hue, saturation and value (brightness): the wheel's three in numbers. Each set of sliders follows the other. |
| **old** / **new** | — | — | read only | The colour the cell had (*old: none* when it had none) and the colour chosen. |
| the **#rrggbb** field | — | the new colour | `#` and six hexadecimal digits | The new colour in hex; type one to take it (kept as typed). |
| **Palette** | — | the program's colours (below) | — | Your colours, in a box that scrolls; each with its swatch, name, hex value and what it is used for. A **click** on a swatch or a name takes the colour; a **double click** takes it and closes the tool (as OK). |
| **⏶**, **⏷** | — | — | — | Move a colour up or down the palette. |
| **✏** | — | — | — | Edit a colour: **name**, **used for**, **colour** (`#rrggbb`; **the new colour** puts the one chosen above), then **Save** or **Cancel**. A colour without a name, or a colour that is not `#rrggbb`, is refused with why. |
| **🗑** | — | — | — | Delete a colour: asked first (*Delete "…"?* **Delete** / **Keep**). |
| **name**, **what it is used for**, **+ Add** | — | empty | a name is needed | Add the new colour (the one chosen above) to the palette with that name and use. |
| **Export…** | `.ohlcolors` | — | — | Write the palette to a file, to share it. |
| **Import…** | `.ohlcolors` | — | — | Read a palette file: **Replace the palette** (yours goes: export it first to keep it), **Add to it** (the colours not there yet — same name and colour), or **Cancel**. A file that does not read is refused, with what is wrong. |
| **Defaults** | — | — | — | Add the program's own colours that are missing (below); says how many. |
| **OK** | — | — | — | Use the new colour: it goes into the cell, which shows it pending until the table's **Apply**. |
| **Cancel**, or closing the window | — | — | — | Nothing changes. |

**The program's colours** (the palette at first, and **Defaults**):
*Phase 1*, *Phase 2*, *Phase 3* — the default colours of phases 1 to 3 —,
*Neutral* — wires without a phase number —, and *System 1* to *System 8* —
the default colour of the electrical system in that place of the line.

## The palette file

The palette is **yours**: remembered on this computer, not in the project.
Shared as a small TOML file (`.ohlcolors`):

```toml
format = "ohl-colors"
version = 1

[[color]]
name = "Phase 1"
color = "#e4572e"
description = "380 kV circuits"
```

Nothing is computed from a colour: it changes how wires, systems and
volumes are drawn, never a result.
