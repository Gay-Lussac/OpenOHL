# Stringing charts and clipping offsets

*Built 2026-12-12, in active development (not approved yet); roadmap
O30.1 and O30.2. **Decision (2026-12-08):** "In some of the examples
from [the established line-design program] the data can give you
insights I don't know what more can be needed".* Two windows under
**Project › Sections** (heading *Construction*) give what a stringing
crew takes to site:

- **Stringing chart…** — for the sections chosen, at each temperature of
  a range: per span the sag, the horizontal tension, the catenary
  constant and the return times of two numbers of waves; each section's
  ruling span; in the states asked (initial in the blocks, initial as
  solved, final after creep, final after load).
- **Clipping offsets of a pull…** — for one pull (a section, or
  consecutive sections of one wire), sagged at one temperature and
  clipped in at another: the offset at each suspension structure, with
  its sign, the sizes added up and the largest.

Neither changes the line. Every number is one the line already gives:
in the blocks the section window's [Sagging panel](sagging.md)'s, the
other states the line's own solve — the same numbers, tested. How they
are computed: [Stringing charts and the clipping offsets of a pull](../theory/sagtension.md#stringing-charts-and-the-clipping-offsets-of-a-pull).
The command line gives both: `ohl stringing` ([below](#on-the-command-line)).
Implemented in `crates/ohl-construction` and the windows
`crates/ohl-app/src/stringing_chart.rs` and
`crates/ohl-app/src/clipping_offsets.rs`.

## Stringing chart

**Project › Sections › Stringing chart…** opens the window on its
**Setup** tab. Set the three numbered parts, then **Run** at the bottom:
the footer says beforehand what a run computes and about how long it
takes (estimated before the first run, from the last run after); while
it runs a bar shows the sections done and the time left, and **Stop**
ends it (the results of the run before stay). The
**Results** tab opens when it is done. A banner says when the line
changed since the last run; **Run** again then.

![The Stringing chart window, Setup tab, on the synthetic example: what it gives, the sections taken, the temperatures, states and return waves](../images/stringing/stringing-chart-setup.png)

### 1 What it gives

The **(?)** says what each column is. Bare wire, still air, per wire of
a bundle.

### 2 Sections

| Control | What it does |
|---|---|
| Circuits, Routes and alignments, Sections | As in the checks: only the sections of the circuits, routes or alignments ticked, or ticked one by one (none ticked: the whole line). |
| Structures from … to … | Only the sections with a span between two structures of the run from the first structure to the second, along an alignment holding both (either order); both empty: no range. One end only is refused, said under it. |

Under them: how many sections are taken. The time goes with the
sections. With routes ticked in Versions › Working on…, an untouched list
takes their sections; **Whole line** takes every route's. The chart, its
title in the page written too, says which
([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)).

### 3 Temperatures and states

| Control | What it does | Default |
|---|---|---|
| Temperatures (°C) from … to … every … | The wire's temperatures of the chart, both ends included (the last step shorter when it does not divide the range); at most 401. | −20 to 80 every 5 °C |
| States | Each ticked state is a part of the chart (see below). At least one. | Initial, in the blocks |
| Return waves | The two numbers of waves timed by the stopwatch, a column each (1–20). | 3 and 5 |

The states:

| State | What it is |
|---|---|
| **Initial, in the blocks** | The wire as the crew sags it, before clipping in: the section window's Sagging panel at each temperature — the section's unstressed length as strung, over frictionless sheaves (or one horizontal tension, as [Calculation options](calculation-options.md) say). What a stringing chart is usually made for. |
| **Initial, as solved** | The section as the line solves it (its method; in the blocks or clipped in, as it is), initial state, in still air at each temperature. |
| **Final after creep** | The same after the permanent stretch due to creep: needs the creep case of Project › Criteria › Creep-Stretch, else this state is not made (said in the notes; the others are). |
| **Final after load** | The same after the permanent stretch due to the heaviest load: needs the load cases of Creep-Stretch. |

Each state and temperature is one solve of each section: the time goes
with sections × temperatures × states.

### The chart

The Results tab, its **The chart: user guide ↗** opening this section.

![The Results tab: the sum in plain colour, as nothing is compared with a limit, the closed heading of the notes on what is not on the safe side, one row per section with its ruling span](../images/stringing/stringing-chart-sections.png)

First the verdict, with how many notes below it are not checked or not on
the safe side (since 2026-12-27): how many sections, temperatures and states were
made, and how many sections could not be made (in red, with the reason
in the notes). Then, always written, what is **NOT ON THE SAFE SIDE**:
sheave friction (in the blocks) and the return waves, each with what is
left out, why it can be unsafe and what makes it safe. **Notes** (folded)
hold how every column is defined, each state in words, the sections not
made and the warnings of the sagging (a section clipped in, a wire in
compression…).

A section [too slack for its suspension clamps](terrain.md#a-section-too-slack-for-its-suspension-clamps) has no
chart (since 2026-12-29): the tensions and sags would be those of less wire
than it is strung with.

**Sections** lists one row per section: its circuit, phase, wire, the
number of spans, the ruling span, the first state's horizontal tension
in the first span at the lowest temperature and its largest sag at the
highest, and a note. A click on a row shows its chart. **Chart of …**
shows one section's chart, ◀ ▶ going to the section before or after:

![One section's chart: per state, temperature and span the length, sag, horizontal tension, catenary constant and both return-wave times](../images/stringing/stringing-chart-section.png)

| Column | What it is |
|---|---|
| State | Which of the states above. |
| °C | The wire's temperature. |
| Span, From–to | The span's number in the section and its structures. |
| Length (m) | The horizontal span between the clamps as strung. |
| Sag (m) | The largest vertical distance below the chord between the clamps. |
| H (kN) | The horizontal tension, per wire of a bundle. |
| C (m) | The catenary constant H / w, w the bare wire's weight per metre as strung. |
| *n* waves (s) | The time for a pulse struck at one clamp to be seen back *n* times. |

**Export CSV…** writes the rows shown; **Full report (CSV)…** writes the
whole chart — every section, state, temperature and span — as `ohl
stringing --csv` does. **Report (HTML)…** writes it as one printable page
(a page per section when printed; what each column is and what is not on
the safe side at the top; no images, no outside resources).

## Clipping offsets of a pull

**Project › Sections › Clipping offsets of a pull…** opens on the
section of the span selected (else the first section), its sagging and
clipping temperatures the section's stringing temperature.

![The Clipping offsets window, Setup tab: the first and last section of the pull and the temperatures](../images/stringing/clipping-offsets-setup.png)

| Control | What it does |
|---|---|
| First section | The section the pull begins with (at its first structure). The list shows each section with its first and last structure. |
| Last section | One of the sections that follow the first through the blocks of the dead-ends between them — the same wire on the same conductor path, each beginning at the structure the one before ends at; *the first only* by default. Where the pull could go on into two sections it stops, said under the list. |
| Sagged at, clipped in at (°C) | The wire's temperature when the pull is sagged and when the clamps are put on. The same: every offset 0 (the wire is clamped as it lies in the blocks). |

Each section of the pull is taken as sagged and dead-ended on its own,
then clipped in: its offsets are its Sagging panel's. A pull with
sections of different wires is refused, and so is one with a section
[too slack for its suspension clamps](terrain.md#a-section-too-slack-for-its-suspension-clamps); differing tensions or a section
already clipped in are said.

### The offsets

![The Results tab: the total and the largest offset, what is not on the safe side, one row per structure with its offset](../images/stringing/clipping-offsets.png)

The verdict, with how many notes below it are not on the safe side,
gives the number of structures, the offsets' sizes added up
(the wire moved at all the clamps) and the largest with its sign and
structure. Always written: what is **NOT ON THE SAFE SIDE** (sheave
friction; one wire temperature along the pull). **Notes** say how the
offsets are defined. One row per structure of the pull, in order:

| Column | What it is |
|---|---|
| Structure, Section | The structure and the section it is in (where two sections of the pull meet: both, "A \| B"). |
| Kind | Dead-end at the start, suspension, dead-end between sections, dead-end at the end. |
| Offset (m) | **Positive ahead** — towards the span ahead, the pull's end: the clamp goes that far ahead of the mark made on the wire at the block; **negative back**. 0 at every dead-end. Along the unstressed wire. Some practice counts the other way round (positive back): check which one a crew uses. |
| Span ahead (m), H ahead (kN), Sag ahead (m) | The span ahead of the structure: its length, and its horizontal tension and sag at sagging. |

The strings are **not** made plumb: the wire is clipped in as it lies,
and the strings hang as the line's solve has them (over sheaves they
swing a little along the line); every result of the line is for that
state.

**Export CSV…**, **Full report (CSV)…** (as `ohl stringing --pull --csv`)
and **Report (HTML)…** as for the chart.

## On the command line

`ohl stringing` makes the chart of a line or project file (with
`--library` for its wires and `--weather` for the cases of the final
states), or with `--pull` the clipping offsets of one pull; text on the
screen, `--csv` and `--html` to files. `ohl sagtension` keeps its own
chart of one section given by its spans.

A section or a state that could not be made is named under the chart (*NOT
MADE: …*), and the command ends with [status
3](getting-started.md#what-a-checks-exit-status-says), 2 for an error (since
2026-12-29).

```sh
ohl stringing examples/synthetic-line/synthetic-line.ohl.json \
  --library libraries/cables --weather examples/synthetic-line/weather-cases.ohlwc \
  --section S1 --temperatures -20:80:5 --state blocks,creep \
  --csv chart.csv --html chart.html
ohl stringing examples/synthetic-line/synthetic-line.ohl.json \
  --library libraries/cables --pull S1..S2 --sag-temperature 15 --clip-temperature 35
```

| Option | What it does |
|---|---|
| `--section ID`, `--circuit NAME`, `--from A --to B` | The sections (repeatable; together, every section any takes; none: every section). |
| `--temperatures FROM:TO:STEP` | Default `-20:80:5`; one value for one temperature. |
| `--state blocks,initial,creep,load` | The states; default `blocks`. |
| `--waves 3,5` | The two numbers of waves. |
| `--threads N` | Sections side by side (default: half the computer's). |
| `--quiet` | Only the summary and the notes (for many sections). |
| `--pull FIRST[..LAST]`, `--sag-temperature`, `--clip-temperature` | The pull's sections and temperatures (sagging default: the first section's stringing temperature; clipping default: the sagging one). |

## Time

The time goes with sections × temperatures × states, each one solve of
the section; the window runs on half the computer's threads. Measured
on a generated country-wide line of 12 000 structures and 50 936
sections (2026-12-12,
[Performance](../development/performance.md#stringing-charts-on-the-whole-country-o30-2026-12-12)):
every section in the blocks at 21 temperatures in about 5 minutes on 5
threads (1.5 ms a section and temperature); a state as solved about 33
ms a section and temperature there (on a smaller line less). The whole
country's chart is 285 MB as CSV and 405 MB as a page: for a whole
country take the CSV; the page is for the sections of a pull or a
circuit.
