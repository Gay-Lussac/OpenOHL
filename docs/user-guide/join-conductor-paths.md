# Join two conductor paths

*Built, in active development (not approved yet).* A **conductor path**
is a chain of sections joined at their ends or by jumpers, carrying one
circuit name, one phase and one electrical system ([Glossary](glossary.md)).
When a jumper you add would connect **two different conductor paths** —
another circuit name, another phase or another electrical system — OHL-Design
does not add it at once: a window says so first, then shows both paths side
by side and lets you choose the one that **stays**. The other path's
sections take its circuit name, phase and system, in the same change as the
jumper. It opens from **Add jumper** (and a jumper's **Apply** in its
window) only; **Join two conductor paths: user guide ↗** opens this page.

![Two conductor paths meeting at a strain structure: path A (circuit 1, phase L1, system 1) on the left, path B (circuit 1, phase L2, system 1) on the right; a new jumper between their ends makes them one path; kept: A — B's sections take A's circuit name, phase and system](../images/structures/join-conductor-paths.svg)

*A jumper between two paths makes them one: one circuit name, one phase,
one system — those of the path kept.*

## Step 1: Different conductor paths

![The window Different conductor paths: You are trying to connect 2 different conductor paths, the jumper and the two paths with their systems, Continue and Cancel](../images/structures/join-conductor-paths.png)

| Control | What it does |
|---|---|
| **Join two conductor paths: user guide ↗** | Opens this page. |
| the text | The jumper, the two conductor paths (circuit name · phase) and their systems (name, kind, voltage). |
| **Continue** | Goes to step 2: compare both paths and choose the one that stays. |
| **Cancel**, **Escape**, or closing the window | Nothing changes: no jumper (*Add jumper …: cancelled, nothing changed*). |

## Step 2: Join two conductor paths

![The window Join two conductor paths: Keep … for each path as a choice at the top of its column; rows circuit name, phase, system, system's phases, runs between, sections, length, the values that differ in the warning colour; the sentence saying which sections will become which circuit name, phase and system; Join into …, Back and Cancel](../images/structures/join-conductor-paths-choose.png)

| Control or row | What it is |
|---|---|
| **Keep** *path* (one per column) | The path that stays as it is (default: the first, the one at the jumper's first end). The other one's sections take its circuit name, phase and system. |
| **circuit name**, **phase**, **system**, **system's phases** | Of each path (*none* where not given); a value that differs between the two is in the warning colour. |
| **runs between** | The structures each path runs between (*a closed loop* where it does). |
| **sections** | How many sections each path has, the first four named. |
| **length** | Each path's length in km (in plan, along its sections' wire points). |
| the sentence under the table | What will change: *Sections … (path) will become circuit name …, phase …, system …*. |
| **Join into** *path* | Adds the jumper and changes the other path's sections, as **one change**: one Undo takes both back. The jumper's window opens after it where it would have without the question. |
| **Back** | Step 1 again. |
| **Cancel**, **Escape**, or closing the window | Nothing changes: no jumper. |

## When it asks

Only when the jumper's two ends are on **different** conductor paths that
differ in circuit name, phase or system. A jumper within one path, between
two paths with the same name, phase and system, or to a wire point no
section passes through, is added without the window.

What follows from the choice: the conductor paths drawn and listed (the
Conductor paths table), the phases and systems the electrical checks take
(fields, line parameters), the conductor path the single-span load rules
and the drum proposal follow ([Bill of materials](bom-and-cost.md#the-drum-proposal)).
No sag, tension or load changes by the renaming itself; the jumper does
what a jumper does ([Jumpers](../theory/jumpers.md)).
