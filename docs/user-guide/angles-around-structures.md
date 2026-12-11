# Angles around structures

*Built, in active development (not approved yet).* **Project › Structures ›
Angles around structures…** in OHL-Design sets which angle means **ahead
along the line** for the angles shown and typed around a structure: a
string's direction in plan (the Strings table of the [structure
screen](structure-screen.md), a structure's Edit window, the string
window) and the compass drawn on the structure screen. Those angles turn
**clockwise seen from above**. The setting changes how they are **shown
and typed**, never where anything is: the positions stored, and every
result, do not depend on it ([theory › Coordinate
conventions](../theory/conventions.md#coordinate-conventions)).

![Two structures seen from above, the line running up the page: left, ahead at 0° — right of the line is 90°, back 180°, left 270°, a string pointing to the right of the line shown at 90°; right, ahead at 270° — right is 0°, back 90°, left 180°, the same string shown at 0°. The structure's own axes stay: x to the right of the line, y ahead](../images/structures/angles-around-structures.svg)

*The same structure and the same string with two settings: only the
numbers change. The structure's axes stay x to the right of the line, y
ahead, z up.*

![The Angles around structures window: its user guide button, the text saying angles turn clockwise seen from above, ahead is at 0° with the buttons 0°, 90°, 180°, 270°, the table ahead 0° structure axis +y, right 90° +x, back 180° −y, left 270° −x, the note that the setting is the whole project's, Apply and Cancel](../images/structures/angles-around-structures.png)

## The window, setting by setting

| Control | Unit | Default | Allowed | What it does |
|---|---|---|---|---|
| **Angles around structures: user guide ↗** | — | — | — | Opens this page. |
| **ahead is at** | ° | the project's setting (a new project: 0) | 0 – 359 (typed values are clamped to it) | The angle that means **ahead** along the line. Right is ahead + 90°, back ahead + 180°, left ahead + 270° (each modulo 360). |
| **0°**, **90°**, **180°**, **270°** | ° | — | — | Put that value in *ahead is at*. |
| the table: **ahead**, **right**, **back**, **left** | ° | — | read only | The angle each direction then has, and the structure axis it lies along: ahead +y, right +x, back −y, left −x. |
| **Apply** | — | — | — | Writes the setting into the line (`display.ahead_deg` of the [line file](line-file.md), kept modulo 360) as one change: **Undo** takes it back. It is the **whole project's**: every user of the project sees the same. In a read-only project it is refused (*read-only: open a project to edit*). |
| **Cancel**, or closing the window | — | — | — | Nothing changes. |

## What changes when it changes

Only the **numbers** of the angles around structures, where they are shown
and where they are typed:

- a string's **direction** in plan — the Strings table of the structure
  screen, the string window ([Add string](tools-structures.md#add-string)),
  a structure's Edit window (its **compass** column; the **bearing** beside
  it, the true bearing from north, does not depend on this setting);
- the **compass** drawn under a structure on the structure screen.

With *ahead is at* \\( a_0 \\), a direction \\( \varphi \\) clockwise from
ahead in the structure's own axes is shown as
\\( a = (\varphi + a_0) \bmod 360 \\); an angle typed is read back the
same way, \\( \varphi = a - a_0 \\). For example a string pointing to the
right of the line (\\( \varphi = 90° \\)) is shown at 90° with ahead at 0°,
and at 0° with ahead at 270° — a convention used where the right of the
line is taken as the zero.

Nothing computed changes: sags, tensions, loads, clearances and drawings
are the same with any setting, and so are the stored positions (a
direction typed is turned into the string's position in the structure's
axes at once).

## Good to know

- **A structure type opened alone** (`ohl-design pylon.ohls`, or File ›
  Open on a `.ohls`) has no project: the angle meaning ahead is set at the
  top of its editor and remembered on this computer
  ([The structure screen](structure-screen.md#a-structure-type-on-its-own)).
- **On the command line and in files**: the line file's
  `display.ahead_deg` (0 when not written; the [XML
  schema](../schema/ohl-line.md)'s `ahead_deg` attribute). The structure
  files are not changed by it: their positions are in the structure's
  axes, x to the right of the line, y ahead, z up.
- Wind directions use their own convention (where the wind comes from,
  clockwise from ahead): [Coordinate
  conventions](../theory/conventions.md#coordinate-conventions).
