# Creep-Stretch and the bimetallic conductor model

*Built, in active development (not approved yet).* Two windows of
**Project › Criteria** in OHL-Design that say how the line's wires get
longer over their life and when hot: **Creep-Stretch…** (the weather
cases of the final states after creep and after load) and **Bimetallic
conductor model…** (what the outer strands of a bimetallic wire do
above its knee point). Both are settings of the line: OK makes one
command (Edit › Undo takes it back) and every section is solved again.
How a wire stretches is its wire type's data ([Wire library › wire
models](wire-library.md#wire-models)); these windows only say **in which
weather** the stretch is taken and **which model** a bimetallic wire
follows when its wire type does not say.

## Creep-Stretch

**What it does:** names the weather case of the **final state after
creep** and the weather case(s) of the **final state after load**. A
section solved *after creep*, *after load* or *Max Sag* (its
calculation in the Sections table, [condition and
method](line-file.md#calculations-condition-and-method)) takes its
permanent stretch from them; a section solved *as strung* (initial)
does not use them.

![The Creep-Stretch window on the example line: its Creep-Stretch: user guide button, "Weather case for final after creep" with its grey explanation and a list showing everyday, "Weather case(s) for final after load" with its explanation and two rows 1 glaze ice and 2 high wind each with a bin button, "+ Add a weather case", "Time at high temperature" with its explanation and one row 500 h at 100 °C with a bin button, "+ Add a time at high temperature", OK and Cancel](../images/settings/creep-stretch-1.png)

*The window with an everyday case for creep, two load cases (the
example line's weather cases) and a time at high temperature (invented).*

![Left, stress against strain: the initial curve from zero, the creep curve below it, the final modulus lines going down from the point reached on each, ending at the permanent sets after creep and after load on the strain axis; right, a span in profile: the wire as strung, after load and after creep, each longer and lower](../images/settings/creep-states.svg)

*The two final states: each leaves a permanent set (left); the longer
wire sags more (right). Schematic, not to scale.*

| Control | Unit | Default | Allowed | What it does — what changes in the results | Theory |
|---|---|---|---|---|---|
| **Creep-Stretch: user guide ↗** | | | | Opens this section. | |
| **Weather case for final after creep** | a weather case | — none — | the project's weather cases | The case the wire spends its life in (normally an everyday case: its temperature, no ice, no wind). Its tension, held over the creep curve's period, gives the **creep stretch**. A colder case or one with more tension: more creep, a longer wire after creep — larger sags after creep, lower tensions. None: a section solved *after creep* fails, saying so. | [Non-linear stress-strain and creep](../theory/sagtension.md#non-linear-stress-strain-and-creep) |
| **Weather case(s) for final after load** — one row per case, **🗑** removes it | weather cases | none | the project's weather cases, each once | The short extreme loads (ice, wind) that stretch the wire beyond its everyday state. **For each wire the case stretching it most is used**, so adding a case can only lengthen a wire after load, never shorten it. None: a section solved *after load* fails, saying so. | [Non-linear stress-strain and creep](../theory/sagtension.md#non-linear-stress-strain-and-creep) |
| **+ Add a weather case** | | | | A row with the first weather case not yet listed (nothing happens when every case is listed). | |
| **Time at high temperature** — one row per stage: **hours** **at** a **temperature**, **🗑** removes it | h, °C | none | hours above 0 (typed: 0.001 to 10 000 000 h), temperature −273 to 1 000 °C; at most 100 rows | The hours the wires spend at a high conductor temperature (the line's `creep_stretch.hot`, [line file](line-file.md#calculations-condition-and-method)). The wire types giving a **law of creep at elevated temperature** ([wire library](wire-library.md#creep-at-elevated-temperature-cablehot_creep)) are then **longer after creep**: larger sags after creep in every weather case, lower tensions; more hours or a hotter row, a longer wire. One solve of each section per row. The rows are counted by rising temperature, whatever their order. A wire type without a law: its hot creep is **not counted** and each such section says NOT ON THE SAFE SIDE after creep (its sag after creep can be larger than shown; give the law). A row read from a file outside the ranges is kept as it is; one that cannot be counted (hours not above 0, no temperature) is said in red and greys **OK**. | [Creep at elevated temperature](../theory/sagtension.md#creep-at-elevated-temperature) |
| **+ Add a time at high temperature** | | | | A row 50 °C above the hottest so far (the first: 100 h at 100 °C), to type over. Greyed at 100 rows. | |
| **OK** | | | | One command; every section solved again. Greyed when the project is read-only or a row of the time at high temperature cannot be counted (both said in red). | |
| **Cancel** | | | | Closes; nothing changes. | |

**Which state governs.** Both final states are solved in every weather
case, and the one leaving the wire **longer** in that case governs a
*Max Sag* section: after load in some cases, after creep in others (a
hot case is usually after creep). The theory page shows why and what it
leaves out ([Both final states; the governing one per
case](../theory/sagtension.md#non-linear-stress-strain-and-creep)).

**Conservative**: per weather case the larger of the two permanent sets
is taken, not their combination over time — the longer wire, the larger
sag, on the safe side for clearances. Tensions are checked in the
initial state as well, where the shorter wire gives the higher values.
**Simplification**: creep is the creep curve's set (typically 10 years)
at one weather case; the linear wire models take creep as an equivalent
temperature and have no set after load (the theory says what that
leaves out).

## Bimetallic conductor model

**What it does:** says what the **outer strands** of the line's
bimetallic wires (aluminium over steel, for example) do above the
temperature where they stop carrying tension (the knee point), for the
wire types **whose wire library entry does not say**. A wire type with
its own `bimetallic_behavior` keeps it; the window lists which follow
this choice and which have their own.

![The Bimetallic conductor model window: its Bimetallic conductor model: user guide button, the sentence on the outer strands, two choices — the outer strands take no compression (bird cage), the outer strands can go into compression (slightly larger sags when hot), ticked — the largest virtual compressive stress 68947.4 MPa, the definition of the virtual stress, the line's wire types following this choice and with their own, OK and Cancel](../images/settings/bimetallic-1.png)

*The window as it opens: compression, the default limit (no limit in
practice).*

![Sag of a 300 m span against the conductor temperature for the three models: below the knee point at 140.6 °C one curve; above it compression without limit sags most (10.64 m at 150 °C), bird cage least (10.52 m), a compression limit between](../images/settings/bimetallic-models.svg)

*Above the knee point the models part: the default sags most (the
benchmark wire of the theory page, 300 m strung at 28 kN and 20 °C).*

| Control | Unit | Default | Allowed | What it does — what changes in the results | Theory |
|---|---|---|---|---|---|
| **Bimetallic conductor model: user guide ↗** | | | | Opens this section. | |
| **The outer strands take no compression (bird cage)** | choice | — | | Above the knee point the outer strands are slack: the core alone carries the tension, with its own (smaller) expansion. **The smallest hot sag** of the models and the highest tension. **NOT ON THE SAFE SIDE for clearances** — said on every result of the line (below). | [Bimetallic wires above the knee point](../theory/sagtension.md#bimetallic-wires-above-the-knee-point) |
| **The outer strands can go into compression (slightly larger sags when hot)** | choice | ticked | | Above the knee point the core pushes the outer strands into compression, up to the limit below; the wire keeps the composite's modulus and expansion. **The largest hot sag** (with the default limit): on the safe side for clearances. | [Bimetallic wires above the knee point](../theory/sagtension.md#bimetallic-wires-above-the-knee-point) |
| **Largest virtual compressive stress** | MPa | 68 947.4 (10⁷ psi: no limit in practice) | 0 and up; only with compression | The compression the outer strands can take, as a **virtual stress** = actual stress × A_o / A_t (A_o the outer strands' area, A_t the whole conductor's). Beyond it they hold their limit and the core takes the rest. Lower: the hot sag moves from the default's towards the bird cage's. A limit below ten times the wire's rated tensile strength counts as a limit and is said NOT ON THE SAFE SIDE like the bird cage. | [Bimetallic wires above the knee point](../theory/sagtension.md#bimetallic-wires-above-the-knee-point) |
| *Following this choice: …. With their own (wire library): …* | | | | The line's bimetallic wire types: those this window sets, and those whose wire library entry gives their own behaviour (not changed here). | |
| **OK** | | | | One command; every section solved again. The default stress is not written (only a limit you gave). | |
| **Cancel** | | | | Closes; nothing changes. | |

**What the results say.** Below the knee point the models are one and
the same: nothing changes. Above it:

- with the **default** (compression, no limit) each result says so,
  without a mark: the largest hot sag, on the safe side for clearances;
  but its **tension is the lower bound** — each span past the knee point
  is flagged *NOT ON THE SAFE SIDE for the tension* (a bird cage gives
  the higher one). For a tension limit to hold whatever the model, check
  the hot cases with the bird cage too;
- with a **bird cage or a limit**, every result of the line (wire
  tensions, clearances, internal clearances, thermal rating, the line
  report) says **NOT ON THE SAFE SIDE** with the wire type and its
  sections: its hot sag is smaller than the default's, so a clearance can
  be smaller than shown.

The **gap-type** behaviour is a wire type's property only (the wire
library), never this window's choice
([theory](../theory/sagtension.md#gap-type-conductors)).

**The value of the limit** is not the program's: the compression the
strands take before they bulge depends on the stranding and its
history; CIGRE TB 324 reports measured values of 7 to 21 MPa, scattered
(cited on the theory page). Give a limit only from tests or the maker.

## On the command line and in the file

Both are the line's settings: `creep_stretch` (`creep_case`,
`load_cases`, `hot`) and `bimetallic` (`behavior`,
`max_virtual_compression`) in the line file
([Line files](line-file.md#calculations-condition-and-method)); `ohl line`
takes them with the line.
