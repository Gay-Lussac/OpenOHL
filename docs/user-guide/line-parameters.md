# Line parameters

*Built, in active development (not approved yet).* **Checks › Electrical
› Line parameters…** in OHL-Design: the series impedance with earth return
and the shunt capacitance of every circuit, from the wires where they hang
in a weather case — the same geometry as the mechanical design. This page
explains the window setting by setting; its **Line parameters: user guide
↗** opens it. Methods, assumptions and validation:
[theory › Line parameters](../theory/line-parameters.md).

## What it answers

**What are the positive and zero sequence resistance, reactance and
susceptance of each circuit, per kilometre and in total, as the line is
built?** Each span's wires give a cross-section; its phase matrices per
unit length (the earth return by Carson, the earth wires reduced out) are
summed along the line over the wires' length, per circuit; the sequence
values are those of the ideally transposed line, with how much the
sequences couple as built.

![A cross-section of a line: the phase conductors and the earth wire above the ground, their heights and distances, the image conductors below the ground for the earth return](../images/theory/line-parameters.svg)

*One span's cross-section: what the matrices per unit length are computed
from ([theory › Cross-sections](../theory/line-parameters.md#cross-sections)).*

![The Line parameters window, Setup tab, on the electrical example's double circuit: 1 What it checks with the earth return drawing, 2 Scope with the weather case and Ground from, 3 Model folded, the Run footer](../images/analyses/line-parameters-setup.png)

*The window as it opens (Setup tab), on the electrical example's double
circuit (`examples/electrical`).*

**What it needs:** the sections' systems and phases (Project › Electrical
systems; a section of no system is taken as an earthed earth wire), the
wire types' electrical data (`[cable.electrical]`: AC resistance,
geometric mean radius — [Wire library](wire-library.md#electrical-data-cableelectrical)),
and the line's electrical settings (*3 Model*, below).

## The window, setting by setting

### 1 What it checks

The question in short, the longer text in its **(?)**, and a drawing of
the earth return: a wire's current returning through the earth, pictured
as an image wire at the complex depth, deeper for a higher soil
resistivity (the line's value, or 100 Ω·m assumed). **Line parameters:
user guide ↗** opens this page.

### 2 Scope

**Circuits** and **Routes** (the shared picker:
[The scope of a check](desktop-app.md#the-scope-of-a-check)) and the
**weather case** (one): the wires are taken as solved in it, and its
temperature is the conductors' for the resistances. A case not solved yet
is solved for the run. Another case: other sags (heights) and other
resistances — a hot case gives a larger R.

**Ground from** (since 2027-01-01), as in the [Electric field](electric-field.md)
window: the surface of the checks (the default), a terrain surface of the
project, or the survey's ground points. The wires' heights are taken above
it. Ground that rises under the span gives larger capacitances (B1, B0), a
valley smaller ones; the impedances hardly change
([how much](../theory/line-parameters.md#shunt-capacitance)). Without
any ground it is taken straight between the structures' feet and the result
says **NOT ON THE SAFE SIDE** for the capacitances. The results name the
ground under the weather case.

### 3 Model (folded)

The **line's electrical settings** — each change one undoable command,
kept in the line file; read-only without the right to edit the line
(said). They change every result of this window (and the field windows'
earth return).

| Setting | Unit | Default | Range | What it does — what changes in the result | Theory |
|---|---|---|---|---|---|
| **Soil resistivity** — **given**, its value | Ω·m | not given: **100 Ω·m assumed** (said, in the warning colour) | 0.1 to 100 000 | the line's homogeneous earth, for the spans where neither structure has one measured (Structures table, soil ρ; a span takes the geometric mean of its two structures'). A higher resistivity: a deeper return, a larger zero sequence reactance X0; the positive sequence hardly changes | [Series impedance](../theory/line-parameters.md#series-impedance) |
| **Earthing resistance** — **given**, its value | Ω | not given: **10 Ω assumed** | 0.01 to 100 000 | the structures', where a structure has none of its own (Structures table, earthing Ω). Not used by the line parameters (the earth wires are taken as earthed everywhere): the Magnetic field's earth wire currents through the structures use it | [Earth wire currents](../theory/magnetic-field.md#earth-wire-currents) |
| **Earth return** | — | Carson's series (homogeneous earth) | Carson's series; complex depth (Deri et al. 1981); Carson's first terms (modified Carson) | how the earth's part of the impedance is computed: the complex depth is within 1–3 % of Carson's; the first terms are for comparison with programs that use them (poorer at high resistivities) | [Series impedance](../theory/line-parameters.md#series-impedance) |
| **Height in a span** | — | average of the solved wire over the span | average of the solved wire; attachment height minus 2/3 of the sag | the wire's mean height in a span: the two differ by a few centimetres (the catenary, a sloping ground); a lower wire, a slightly larger capacitance | [Cross-sections](../theory/line-parameters.md#cross-sections) |

### The footer

The line saying what a run will do (*n sections in the case, R, X and B
per circuit*), **Run** and **Stop**
([The Run footer](desktop-app.md#check-windows-the-run-footer)).

## The results

![The Line parameters window, Results tab after a run on the electrical example: the case, the earth return and the ground, the red line that no terrain is given, the notes folded, the table of the two circuits, their stretches and the zero sequence mutual coupling with R1, X1, B1, R0, X0, B0 and the totals](../images/analyses/line-parameters-results.png)

*The Results tab after a run on the electrical example's double circuit.*

Above the table: the weather case and the earth return method, the count
of circuits and spans, the ground, a warning for a circuit without three phases (no
sequence values: they need three), the **notes** folded (what was
assumed: the soil resistivity); above them,
in red, what is not checked or not on the safe side: a single note as its
short line, several under [headings with their
numbers](desktop-app.md#the-notes-of-a-result) (*Not checked (1)*), which
open. There stand the sections **not solved** in the case, by name with why
(*NOT ALL CHECKED*: the circuits' lengths and totals are short of them; `ohl
electrical parameters` prints the same and writes it in its CSV; built, in
active development, not approved yet), and a [route whose library entries are
missing](ohl-server.md#a-route-whose-entries-are-missing). One table
(the shared one: [The results table everywhere](desktop-app.md#the-results-table-everywhere)),
**grouped by circuit** at will; a row clicked selects the spans of its
circuit's sections (a stretch: its own; a coupling: both circuits').

![A line of six structures with two circuits: North on every span, South from structure 3 to 6; a row for the circuit, a row per stretch (consecutive spans with the same sections), and a zero sequence mutual row where both share the structures](../images/analyses/line-parameter-rows.svg)

*The rows: each circuit, its stretches, and the couplings between
circuits sharing spans.*

| Column | Unit | What it is | How it is computed |
|---|---|---|---|
| **Circuit** | — | the circuit (system and circuit name); its hover: how much the sequences couple as built (a line not transposed), or *Ideally transposed values* | — |
| **Stretch** | — | *circuit* (the whole), a stretch *from–to: its sections* (consecutive spans with the same sections), or *zero sequence mutual* | [Along the line](../theory/line-parameters.md#along-the-line) |
| **Length [km]** | km | horizontal, between the structures | — |
| **Wire [km]** | km | along the wires as solved, sag and slope in (the mean of the phases'); the totals are over it | [Along the line](../theory/line-parameters.md#along-the-line) |
| **R1 [Ω/km]**, **X1 [Ω/km]**, **B1 [µS/km]** | per km of wire | positive sequence resistance, reactance, susceptance of the ideally transposed line | [Sequence values](../theory/line-parameters.md#sequence-values) |
| **R0 [Ω/km]**, **X0 [Ω/km]**, **B0 [µS/km]** | per km of wire | zero sequence values; on a coupling row the mutual R0 and X0, B0 a dash: the mutual capacitance is not worked out | [Sequence values](../theory/line-parameters.md#sequence-values) |
| **Z1 total [Ω]**, **Z0 total [Ω]** | Ω | R + jX over the wire length; sorted by magnitude | [Along the line](../theory/line-parameters.md#along-the-line) |

A missing value is *-* (a circuit without three phases; a coupling's own
sequences and its mutual B0), never a zero: on the command line *—*, in the
CSV an empty cell (until 2027-01-01 both had 0 for the mutual B0). **Export CSV…** writes the rows shown; **Full report
(CSV)…** (`line-parameters.csv`) every row with every field, the totals
besides, as `ohl electrical parameters` does (`length_km` and
`wire_length_km`). The results are marked *out of date* when the line
changes ([Results out of date](desktop-app.md#results-out-of-date)).

## What is assumed

Line parameters feed network calculations, which take them as they are:
the theory marks each assumption as **Simplification** (it changes the
result, either way) or **Assumption** (a value taken where the model has
none), none conservative or unconservative in a design sense
([theory](../theory/line-parameters.md)). Those that matter most: the
soil resistivity homogeneous (100 Ω·m when not given, said with every
result); the earth wires continuously earthed; the subconductors of a
bundle carrying equal currents; each span's wires parallel at their mean
height; without a terrain the ground straight between the structures' feet
(**NOT ON THE SAFE SIDE** for the capacitances where the ground rises between
them); with a terrain that slopes across the line by 10° or more **NOT ON THE
SAFE SIDE** too (since 2027-01-01): left out is the slope, as every wire is
taken at its height above the ground under it over level ground; the values
come out a little too low or too high, R0, X0 and B0 by up to 1 % at 10° and
2.3 % at 20° ([how much](../theory/line-parameters.md#shunt-capacitance)); what
makes it safe is a margin of that size; the jumpers' loads on clamps that hang on
strings estimated (the default; the notes name the clamps, less than 0.1 %, on a
slack span 0.3 %; [Calculation
options](calculation-options.md#jumpers-on-the-clamps)).

## Without the window

```text
ohl electrical parameters LINE.ohl.json|PROJECT.ohl
    [--weather CASES.ohlwc --case NAME | --temperature 20]
    [--height solved|mean] [--soil OHM_M]
    [--earth carson_series|complex_depth|carson_first_terms]
    [--terrain FILE | --surface NAME | --lidar-ground]
    [--section ID]… [--matrices] [--cross-sections] [--csv OUT.csv]
    [--library WIRES.ohlw]
```

Without a weather case the wires hang in still air at `--temperature`
(20 °C by default). `--height`, `--soil` and `--earth` override the
line's settings for this run (`mean` is the two-thirds rule).
`--terrain` (a terrain file) or `--surface` (a terrain surface of the
project, `ohl surface list`) gives the ground under the spans. Without
them it is the project's own, as for the fields (since 2026-12-31): its
surface of the checks, else the only one it keeps, else the ground of its
point cloud within 60 m of the spans (`--lidar-ground`: that one whatever
surfaces there are). Where there is none of these, and for a line file, the
ground is straight between the structures' feet (a warning), which over a
valley lies above the wires: such a span's wires are left out, said in
the notes, and the circuit's totals are short of it, both **NOT ALL CHECKED** since 2027-01-01 (the note says so
too). The same is said of a section without a solution in the weather case, of a
wire without a resistance or whose type is not in the library, and of the second
of two wires of one phase. `--section` keeps only the stretches holding those sections;
`--matrices` prints each circuit's phase matrices per km (R + jX, and C
in nF/km); `--cross-sections` every span's wires (offset to the right of
the line, height above the ground). On the example:

```text
ohl electrical parameters examples/electrical/double-circuit.ohl.json \
    --library examples/electrical/wires.ohlw --cross-sections
```

The settings in the line file (`electrical`): `soil_resistivity_ohm_m`,
`earthing_resistance_ohm`, `earth_return`, `mean_height`
([line file](line-file.md)).

Not yet: other lines in the corridor, soil resistivity along the route
beyond the structures' own values, a transposition plan, audible noise
(roadmap O18).
