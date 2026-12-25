# Wire library files (`.ohlw`)

A **wire library** describes conductors, earth wires and other wires. Each file can hold any number of wire types. OpenOHL loads every `*.ohlw` file of a library directory (default `libraries/cables/`), or a single file given in a job.

- **Fill-in template:** [`libraries/cables/TEMPLATE.ohlw.example`](https://github.com/Gay-Lussac/OpenOHL/blob/main/libraries/cables/TEMPLATE.ohlw.example) — every field, commented.
- **Machine-readable schema:** [`docs/schema/ohl-wire-1.schema.json`](https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/schema/ohl-wire-1.schema.json) (JSON Schema 2020-12) — for tools that create or check files.
- **Working example:** `libraries/cables/acsr-examples.ohlw`.
- **Wires to start from:** 61 ACSR and 22 earth wires of American sizes, 29 conductor sizes common in Switzerland, [below](#the-shipped-wires).

## File format at a glance

A `.ohlw` file is plain **TOML** text (any text editor works; editors highlight it if you associate `.ohlw` with TOML). Rules:

1. One `[[cable]]` block per wire type; sub-tables `[cable.outer]`, `[cable.core]` and their `stress_strain` follow it.
2. **Quantities are text with a unit:** `"28.14 mm"`, `"1.094 lbm/ft"`, `"31200 lbf"`. The space is optional (`"28.14mm"`). A bare number means SI (m, m², N, kg/m, Pa, K) — convenient for tools, risky by hand.
3. A bare number is never guessed: `"12.5"` (text without unit) is an error.
4. Unknown field names are errors (typos are caught, not ignored).
5. `#` starts a comment.

## Header (optional)

| Field | Value | Meaning |
|---|---|---|
| `format` | `"ohl-wire"` | Identifies the file. Any other value is rejected. |
| `version` | `4` | Format version (4: a wire type's `max_length`; 3: a wire type's law of creep at elevated temperature, `[cable.hot_creep]`, and the gap type, `bimetallic_behavior = "gap"`; 2: a wire type's `reference_temperature`; older files read unchanged, and a file needs the higher version only when a wire type of it uses the field). Newer versions than the program supports are rejected. |

## `[[cable]]`

| Field | Required | Type / units | Notes |
|---|---|---|---|
| `id` | yes | text: letters, digits, `-`, `_` | Unique across all loaded libraries; used by jobs (`cable = "…"`). |
| `name` | yes | text | Display name. |
| `kind` | yes | one of `acsr`, `acss`, `aac`, `aaac`, `acar`, `accc`, `opgw`, `adss`, `steel`, `other` | Family. |
| `source` | recommended (required in the shipped libraries) | text | Data sheet, standard, revision. |
| `diameter` | yes | length: `m`, `mm`, `km`, `ft`, `in`, `mi` | Overall diameter. |
| `mass_per_length` | yes | mass per length: `kg/m`, `kg/km`, `lbm/ft` | **Mass**, not weight. `kg/km` (as most metric data sheets give it: 1628 kg/km = 1.628 kg/m) is read since 2026-12-16; an older OpenOHL leaves a wire type given in it out (unknown unit). `lb/ft` is a force unit and is rejected here. Data sheets often give lb per 1000 ft: 1094 lb/kft = `"1.094 lbm/ft"`. |
| `reference_temperature` | no (`"20 °C"`) | temperature | The data sheet's temperature of `mass_per_length` (file version 2). Strung at another temperature, a metre of the wire holds \\( e^{-\alpha (t_s - t_{ref})} \\) of that mass: the calculations take the weight there and keep it (see [Sag-tension](../theory/sagtension.md#the-weight-from-the-data-sheet)). |
| `rated_tensile_strength` | yes | force: `N`, `kN`, `lbf`, `lb`, `kip`, `kips` | RTS / RBS / UTS. |
| `outer` | yes | component table | The whole wire for homogeneous conductors (AAC, AAAC, steel…). |
| `core` | no | component table | Core of bimetallic / composite conductors (ACSR steel core…). |
| `model` | no (`"nonlinear"`) | `"nonlinear"`, `"linear_creep_tension"`, `"linear_creep_temperature"` | The wire model (below). |
| `creep_temperature_shift` | linear models | number, °C | The permanent stretch due to creep as a temperature increase. |
| `creep_shift_tension` | `linear_creep_tension` | force | The creep weather case tension at which the stretch equals `creep_temperature_shift`. |
| `bimetallic_behavior` | no (the line's choice) | `"compression"`, `"bird_cage"`, `"gap"` | Wire types with a core: what the outer strands do above the transition temperature (below). Not given: the line's bimetallic conductor model (Project › Criteria › Bimetallic conductor model; compression unless chosen otherwise). `"gap"` (wire library version 3): a gap-type conductor, below. |
| `max_virtual_compression` | `bimetallic_behavior = "compression"` (default `"68947.4 MPa"`, 10⁷ psi: in practice no limit) | stress | The outer strands' largest virtual compressive stress. |
| `max_length` | no (no limit) | length: `m`, `km`, `ft`, … (above 0) | The longest piece of the wire type delivered in one length — one drum (file version 4, 2026-12-02). The [bill of materials](bom-and-cost.md#the-drum-proposal) proposes how the sections' wires fill drums of this length (a longer wire is cut into pieces and the joint flagged); a cost file may replace it for one estimate. Read by no calculation; not given: no drum proposal, nothing checked. |

### Wire models

The three models of line design programs, used for the conditions after creep and after load (a section's calculation, [line file](line-file.md#sections); the weather cases from Project › Criteria › Creep-Stretch):

| `model` | Behaviour | After creep | After load |
|---|---|---|---|
| `nonlinear` | separate polynomials for the initial and creep behaviour of the outer and core materials (`stress_strain`; a component without them is linear) | the permanent set of the creep curve at the creep weather case | the largest permanent set of the initial curve among the load weather cases |
| `linear_creep_tension` | linear elastic | stretch of `creep_temperature_shift` (α·ΔT), scaled by the creep weather case tension over `creep_shift_tension` | none (elastic) |
| `linear_creep_temperature` | linear elastic | stretch of `creep_temperature_shift` (α·ΔT) | none |

**Bimetallic wires** (aluminium on steel…): give the outer layers and the core each their own `stress_strain` (initial and creep polynomials, final modulus, thermal expansion), on the total area (`basis = "total"`: the actual material values × component area / total area, as tables give them).

The outer strands expand more with temperature than the core. Above a transition temperature they are no longer in tension. What they do then is a property of the conductor, `bimetallic_behavior`. A wire type that does not give it (as older wire files) follows the line's **bimetallic conductor model** (Project › Criteria › Bimetallic conductor model…, kept with the line's settings: one undoable edit, every section solved again); a wire type that gives it keeps its own:

| `bimetallic_behavior` | Above the transition temperature |
|---|---|
| `compression` (default) | the outer strands go into compression, up to `max_virtual_compression` |
| `bird_cage` | the outer strands take no compression: the core carries the whole tension |
| `gap` | (*built, in active development — not approved yet*) a **gap-type conductor**, strung by tensioning its core alone: the outer strands carry nothing in each section's stringing state, so **the knee point is that section's stringing temperature**; above it the core alone, below it the outer strands pick up load |

**Gap type: what it does to the results.** Much smaller hot sags than the same wire as an ordinary conductor (0.79 m less at 60 °C on the 300 m benchmark span) — **valid only for a conductor installed on its core**: every result of a line with such a wire type says "NOT ON THE SAFE SIDE: gap-type wire …" with its sections. It costs no solve time. It is a wire type's property, never the line's choice; `ohl sagtension` does not compute it (solve it on a line); its jumpers are taken as a bird cage. The description this model rests on has no source in the project yet: see [Gap-type conductors](../theory/sagtension.md#gap-type-conductors).

**Which is on the safe side.** Compression without limit (the default) gives the **largest** hot sags — safe for clearances; its tension above the transition is the lowest (about 1 % on a 300 m span at 150 °C). A bird cage or a compression limit gives smaller hot sags (0.12 m in 10.6 m there): the results of a line with such a wire type say "NOT ON THE SAFE SIDE" with the wire type and its sections, and each weather case flags the spans past the transition. Below the transition the choice changes nothing; it costs no solve time. See [Bimetallic wires above the knee point](../theory/sagtension.md#bimetallic-wires-above-the-knee-point).

Virtual stress = actual stress × Ao / At (Ao the outer strands' area, At the total area). Past the limit the core alone carries the tension, so a hot wire expands as the core does. Both methods use this: the ruling span through the wire type's stress-strain model; the finite elements through the same curves when the wire type has them (each span's length follows the curves, see [Finite-element wire systems](../theory/wirefe.md#non-linear-stress-strain-in-the-elements)), otherwise with one branch per section (the core alone when, at the section's mean tension, the outer strands are past their limit). A curve's own `max_compression` (below) still applies, whichever is smaller.

## Creep at elevated temperature: `[cable.hot_creep]`

*Built, in active development (not approved yet) — the mechanism only.* A wire type may give a law of the extra creep of its strands when held hot (wire library version 3). **OpenOHL ships no law and no coefficient**: the published equations are not among its sources yet ([theory](../theory/sagtension.md#creep-at-elevated-temperature)). The numbers are yours, from the source you name — and every result computed with them says so.

```toml
[cable.hot_creep]
source = "…"                  # required: where the coefficients come from
form = "power"                # ε[µε] = k · s^stress_exponent · t[h]^time_exponent · g(T)   (the only form)
stress = "mpa"                # s = tension / total area in MPa (default) | "percent_rts"
k = 0.0                       # your value
stress_exponent = 0.0         # your value (≥ 0)
time_exponent = 0.0           # your value, between 0 and 1
temperature = "exp"           # g = exp(c·(T − T_ref)) | "power": (T/T_ref)^c, °C | "none" (default)
temperature_coefficient = 0.0 # c, your value
reference_temperature = "20 °C"   # T_ref (default 20 °C)
above = "…"                   # required: the law applies at or above this temperature
```

**What it does to the results:** with a *time at high temperature* in the line's creep-stretch criteria ([Line files](line-file.md#calculations-condition-and-method)), the wire is longer in the state **after creep** — larger sags, lower tensions, in every weather case solved after creep (and Max Sag). Without that time nothing changes. A line with the time and a wire type **without** a law says "NOT ON THE SAFE SIDE" on that wire type's sections: their hot creep is not counted. Time: one solve of the section per row of time, once. The family of forms is not final (it waits for the sources).

## Components: `[cable.outer]`, `[cable.core]`

| Field | Required | Type / units | Notes |
|---|---|---|---|
| `area` | yes | area: `mm²`/`mm2`, `cm²`/`cm2`, `m²`/`m2`, `in²`/`in2`, `kcmil`/`MCM` | Area of **this component only**. |
| `modulus` | yes | stress: `Pa`, `kPa`, `MPa`, `N/mm²`, `GPa`, `psi`, `ksi`, `psf` | Final (elastic) modulus; used by the linear model and when there are no curves. |
| `thermal_expansion` | yes | plain number, 1/K | e.g. `23.0e-6` (aluminium), `11.5e-6` (steel). |
| `stress_strain` | no | table, see below | Non-linear curves. Without it the component is linear. |
| `strands` | no | whole number ≥ 1 | Number of wires of this component, e.g. 26 and 7 for a 26/7 ACSR; their diameter follows from the area. Gives the wire type's bending stiffness with its strands slipping, the least a jumper's estimated stiffness can be (see [Jumpers](../theory/jumpers.md)). Give it for every component or none. |

The wire type's composite stiffness and expansion are computed from the components (\\( EA = \sum E_k A_k \\), \\( \alpha = \sum E_k A_k \alpha_k / EA \\)); do not enter composite values.

## Non-linear curves: `[cable.outer.stress_strain]`, `[cable.core.stress_strain]`

The curves follow the published polynomial method:

\\[ \sigma(\varepsilon) = a_0 + a_1\varepsilon + a_2\varepsilon^2 + a_3\varepsilon^3 + a_4\varepsilon^4 + \dots \\]

Any number of coefficients (at least two) is accepted; published curves are usually degree 4.

| Field | Required | Type | Default | Notes |
|---|---|---|---|---|
| `strain` | no | `"percent"` or `"unit"` | `"percent"` | Unit of \\( \varepsilon \\) in the polynomials (0.1 % strain is `0.1` in percent, `0.001` in unit). |
| `stress_unit` | yes | unit symbol (text): `Pa`, `kPa`, `MPa`, `N/mm²`, `GPa`, `psi`, `ksi`, `psf` | — | Unit of \\( \sigma \\) and of every coefficient's stress part. |
| `basis` | no | `"component"` or `"total"` | `"component"` | Area the stress refers to. Use `"total"` when the source gives the stress on the **whole wire** area for each component curve (common in tables for ACSR). |
| `initial` | yes | list of numbers `[a0, a1, a2, …]` | — | Initial (virgin loading) curve. Coefficient \\( a_k \\) has units stress / strainᵏ. |
| `creep` | no | list of numbers | none | Creep curve (typically 10-year). Omit for no creep (e.g. steel cores). |
| `final_modulus` | yes | number | — | Unloading / reloading slope, in `stress_unit` per strain unit (per % if `strain = "percent"`), on the same `basis`. |
| `max_compression` | no | number ≥ 0 | unlimited | Largest compressive stress carried, in `stress_unit`. Usually set with the wire type's `bimetallic_behavior` instead. |
| `max_strain` | no | number > 0 | none | Strain up to which the curves are valid, in strain units. The curves must rise up to it (up to 1 % when not given). A state beyond it (a component's strain at a span's most tensioned support) is warned about in the results — `ohl sagtension`, the app's warnings by weather case, the Sagging panel; the polynomial is still used there. Not given: no range, **no warning** (2026-10-22, the decision; there was a 1 % default before). |
| `reference_temperature` | no | temperature: `°C`, `degC`, `K`, `°F`, `degF` | `"20 °C"` | Temperature of the curve tests. Both components must use the same. |

### The graph

The wire library page (Project › Wires) draws the wire type selected
(2026-11-01): its tension per subconductor against its total strain,
from zero to the rated tensile strength, at a temperature you type (the
curves' reference temperature by default; **reference** goes back to
it) — the initial curve, and the creep curve where the wire has one —,
from the fields as edited. A span's Properties draw the same with the
final lines after creep and after load and the span's state marked.

### How the curves are used

- Both components stretch by the same amount; each one's thermal strain \\( \alpha_k (t - t_0) \\) is removed before its curve is applied; the wire tension is the sum of the component loads.
- **Initial** state: loading along `initial`. **After creep**: from `creep`. **Final**: elastic along `final_modulus` from the permanent set left by creep or by the heaviest load (each component's set signed: a core whose initial curve is steeper than its final modulus gets a slightly negative one), whichever leaves the wire longer in each weather case — see the [sag-tension theory](../theory/sagtension.md#non-linear-stress-strain-and-creep).

### Converting a data sheet

| The source gives… | Write |
|---|---|
| strain in %, stress in psi on the total area, coefficients A0…A4 for the whole wire and B0…B4 for the core | Outer = whole − core is **not** automatic: if the source gives "complete cable" and "core" curves, derive the outer curve as (A − B) coefficient by coefficient, then `basis = "total"`, `stress_unit = "psi"`, `strain = "percent"` for both. |
| strain in %, stress in MPa on each component's own area | `basis = "component"`, `stress_unit = "MPa"`, `strain = "percent"`. |
| final modulus in psi (on the same basis as the curves) | `final_modulus` as a number in psi per unit strain: divide by 100 when `strain = "percent"` (e.g. 10.0×10⁶ psi → `final_modulus = 1.0e5`). |
| "10-year creep" coefficients | `creep = [...]`. |

## Validation when loading

A wire type with any of these problems is **left out**, with its reason, and the rest of the file still loads (2026-10-27: what is imported is kept as it came, the rules checked afterwards; a file is no longer refused for one wire type). Each wire type left out is said as `wire type X left out: <reason>`, the file before it when the library was read from several (`faulty.ohlw: wire type X left out: …`), *a wire type without an id left out: …* when no id could be read:

- **OHL-Design**: on the [Model page](project-windows.md#model) (*Wire library: N wire types left out*, beside the failures and warnings of the weather cases), in what was loaded, and on the library page of the file;
- **`ohl line`**: a warning per wire type (`warning: wire library: wire type X left out: …`, with *the sections on it find no wire*) before the line is solved;
- **every other command that reads a wire library** — `ohl bom`, `ohl spot`, `ohl zones`, `ohl internal`, `ohl tensions`, `ohl strings`, `ohl report`, `ohl clearance`, `ohl electrical`, `ohl thermal`, `ohl project apply --solve`, `ohl project diff --impact`…: the same warning, without the note on the sections, each wire type once; on the standard error, so that what the command prints or writes for another program to read does not change;
- **a [server](server.md#web-client)**: among the web client's *Notes*, and in the server's log when they change; on a network's tiles with the line's code (`L002: wire library: wire type X left out: …`), for who sees something of that line there;
- **`ohl sagtension`**: a warning per wire type in the report; a job on a wire type that was left out is refused with the reason it was left out (not as *not found*; the id must be exactly the one left out: `587` is not `587-al3`).

The sections on a wire type left out find no wire until it is mended (one left out because its id was given twice: they find the first, kept). The library page (and the format checks) stay strict: a file you edit and save with such a problem is refused there, naming it:

- unknown fields, missing required fields, unknown units, an `id` given twice (the first kept), `id` with characters other than letters, digits, `-`, `_`;
- non-positive `diameter`, `mass_per_length`, `rated_tensile_strength`, `area`;
- `modulus` outside 1–500 GPa or `thermal_expansion` outside 0–50×10⁻⁶ /K (catches mm² vs m², MPa vs GPa, a missing `e-6`);
- total area more than 1 % larger than the area of a circle of the given diameter (a solid wire fills its circle; rounded data may put it a hair over);
- a curve that stops rising before `max_strain` (when given) or at zero strain; a non-positive `final_modulus`; components with different `reference_temperature`s.

**A curve that stops rising before 1 % strain, without `max_strain`** (as some line-design programs export it: e.g. the aluminium layer of an OPGW with a strong steel core turning near its breaking load) is accepted and **held flat from where it stops rising**: that layer takes no more load beyond it, the other layer takes the rest — the wire stretches more than the polynomial would say, so sags are larger (conservative for clearances; see [Sag-tension › The curves' range](../theory/sagtension.md)). It is said when the library loads, and every state beyond it is warned about as beyond the curves' range ("held flat").

A file that is not a wire library — not TOML, a `format` other than `"ohl-wire"`, or a `version` newer than supported — is refused.

## Minimal example (homogeneous, linear)

```toml
format = "ohl-wire"
version = 1

[[cable]]
id = "aaac-example"
name = "Example AAAC"
kind = "aaac"
source = "Data sheet …"
diameter = "21.0 mm"
mass_per_length = "0.75 kg/m"
rated_tensile_strength = "75 kN"
outer = { area = "270 mm²", modulus = "60 GPa", thermal_expansion = 23.0e-6 }
```

## The shipped wires

*Built, in active development (not approved yet).* Beside the example wire,
`libraries/cables` holds wires to start from. **Compare every value with the
data sheet of the wire you buy**: the American ones are published values of
1980, the Swiss ones are worked out.

| File | What is in it | Ids |
|---|---|---|
| `us-acsr.ohlw` | 61 ACSR of American sizes, by their code words (Drake, Lapwing …) | `us-acsr-drake` … |
| `us-earth-wires.ohlw` | 6 steel strands and 16 aluminium-clad steel strands | `us-steel-3-8-in-high-strength`, `us-clad-steel-7-8-awg` … |
| `swiss-sizes.ohlw` | 29 conductor sizes common in Switzerland: 11 of aluminium alloy (AL3), 9 AL1/ST1A, 9 AL3/ST1A | `swiss-600-al3`, `swiss-357-46-al1` … |

The source of the two American files: US Bureau of Reclamation, *Transmission Line Design
Manual* (1980), a work of a US federal body, in the public domain in the
United States. The tables and pages stand at the head of each file.

To use one: **Structures › Wires library › Browse shipped…** (in a project
the file is copied into it), then choose the wire in the section's window:
its **wire type** list has a search over ids and names (`drake`, `795`,
`26/7`). Hover the chosen one for its source.

What is worked out or assumed in the American ones; it stands in each wire's
name and source too:

- **The initial curve** is fitted to the manual's stretch on first loading,
  within 0.3 %. It is known up to `max_strain` (58 to 81 % of the strength
  for the ACSR, 70 % for the clad steel, about 50 % for the steel strands).
  Beyond it the curve is a guess: a wire that gets there is warned about, by
  weather case on the [Model page](project-windows.md#model), in `ohl line`
  and in `ohl sagtension`, and every check made of it says **NOT ON THE SAFE
  SIDE**. Well beyond it, from about 75 % of its breaking load, a wire may
  also fail to solve, which is said as a failure.
- **The creep curve (ACSR) is partly an assumption.** The manual gives the
  ten-year creep at one tension: 18 % of the strength. From 6 to 18 % the
  same creep is taken in full: a slacker wire creeps less, so its sag comes
  out too large, safe for the clearance to the ground. Above 18 % the creep
  grows in proportion to the initial stretch. The curve never gives less
  creep than this, and up to 29 % more. **NOT ON THE SAFE SIDE above 18 %**
  until creep tests of the wire confirm it: where the real creep is larger,
  the wire hangs lower than computed. Safe: the maker's creep curve.
- **No creep for the earth wires**: the source gives none. The program says
  so with every check of the lowest wire after creep.
- **One material for the whole ACSR**: the source gives no curves for the
  aluminium and the steel apart. When hot, the real wire expands less once
  its aluminium is slack, so the hot sags here are too large (safe for the
  clearance to the ground).
- **No resistance**: thermal ratings need `[cable.electrical]` added.

*Checked* on a level span of 300 m, against the same wires with the
ten-year creep in full at every tension and no stretch from load: strung at
6 to 25 % of its strength no wire hangs higher with its curves (to within
0.01 m), neither after ten years nor after ice of 12.7 mm with 190 Pa of
wind. After ice of 25 mm with 400 Pa, Drake strung at 18 % hangs 0.88 m
lower at 75 °C (10.03 m against 9.15 m). The curves gave less sag only for
the smallest wire (Turkey) loaded to several times its breaking strength.
**Below 6 % of the strength**, in slack spans, the curve gives less creep
than that and the wire hangs higher, by 0.03 m at 3 %: NOT ON THE SAFE SIDE
for the clearance to the ground until creep tests confirm it.

**The sizes common in Switzerland** (`600-AL3, no creep data (61 x 3.54 mm)`) take only the
number and diameter of the wires as given; every value is worked out from
them, and the head of the file names the source of each figure:

| Value | Worked out as | Figures |
|---|---|---|
| Area | number of wires × π/4 × diameter² | |
| Diameter | the layers of wires on each other | |
| Mass | aluminium area × density × 1.03 for the twist + steel area × mass per area | 2.703 kg/dm³; steel strand 8.00 kg/dm³, twist included |
| Resistance (DC, 20 °C) | resistivity / aluminium area × 1.03 for the twist; steel left out | AL1 0.028264, AL3 0.03253 Ω mm²/m |
| Strength | the sum of the wires, the steel at 1 % stretch | AL1 155, AL3 295, steel 1100 N/mm² |
| Modulus, expansion | taken from the Swiss Ordinance on Electrical Lines (SR 734.31), annex 11 | 54, 57, steel 185 kN/mm²; 23·10⁻⁶, steel 11.5·10⁻⁶ per °C |

Mass and resistance are rounded up, strength down. Compared with a
published table of the same sizes, mass is 0.3 to 1.5 % higher and
resistance 0.1 to 1 % higher; the strength is the same to 1.7 % lower with
AL3, and 1.6 to 6.4 % lower with AL1, whose thin wires are stronger than the
least value taken here.

**NOT ON THE SAFE SIDE for the sag after years: they have no creep data.**
The wire is computed as it was strung, and the real one hangs lower, so the
clearance to the ground comes out too large. It stands in each wire's name
and source, and the program says so with every check of the lowest wire
after creep. Safe: the maker's creep data, entered in a copy of the wire.

**NOT ON THE SAFE SIDE for the swing in the wind, by little: the mass is
rounded up.** Too much mass is safe for the sag and for the loads on the
structures, but a heavier wire swings less, so the clearances beside the
line, between the wires and to the structure come out slightly too large.
The size of it, for `swiss-357-46-al1` (1.1 % heavier than in the published
table) in a wind of 600 Pa:

| | As in the library | With the table's mass |
|---|---|---|
| Swing from the vertical | 49.5° | 49.8° |
| Suspension string of 3 m: its foot aside | 2.28 m | 1 cm further |
| Span of 300 m strung to the same sag (7.9 m): mid-span aside | 6.45 m | 3 cm further |
| The same span strung to the same tension | 6.45 m | not further: the lighter wire sags less |

The most over all 29 sizes, in 300 to 900 Pa: 0.4°, 2 cm on the string and
4 cm in the span. The diameter hardly adds to it: it lies between 0.14 %
below and 0.18 % above the table's, and where it is below, the wind on the
wire is that much too small; mass and diameter together come to 1.5 % at
most. Safe: the mass and the diameter of the data sheet, entered in a copy
of the wire.

Not in the libraries yet: European wires with creep data.

## For tool developers

1. Parse with any TOML 1.0 library; validate the parsed object against `docs/schema/ohl-wire-1.schema.json`.
2. Write quantities as `"<number> <unit>"` with the units listed above, or as SI numbers.
3. Run the semantic checks listed above, or let OpenOHL do it: `ohl sagtension` and the library loader report the first problem with its file, wire type id and field.
4. Keep comments and field order stable when rewriting files, so manual edits survive (TOML libraries that preserve formatting, such as `toml_edit` in Rust or `tomlkit` in Python, help).

## Electrical data: `[cable.electrical]`

Optional electrical and thermal data of the wire type, for losses, impedances and thermal rating. The voltage and the phases are not wire type data: they belong to the line's [electrical systems](line-file.md#electrical-systems), and sections link the two through their `cable`.

```toml
[cable.electrical]
ac_resistance = [
    { temperature = "20 °C", resistance = "0.0618 Ω/km" },
    { temperature = "40 °C", resistance = "0.0661 Ω/km" },
]
dc_resistance = { temperature = "20 °C", resistance = "0.0605 Ω/km" }
geometric_mean_radius = "11.779 mm"
emissivity = 0.6
solar_absorptivity = 0.5
```

| Field | Type / units | Notes |
|---|---|---|
| `ac_resistance` | list of `{ temperature, resistance }` | Resistance per length: `Ω/m`, `Ω/km`, `Ω/mi`, `Ω/kft` (or `ohm/…`). Linear between the temperatures given, and beyond them along the same line. Give two temperatures (e.g. 25 °C and 75 °C) for exact data; a single value is scaled to other temperatures with the temperature coefficient of the wire type's material (aluminium 0.00403 /K for the aluminium kinds and OPGW, steel 0.0045 /K); kinds `other` and `adss` need two. |
| `dc_resistance` | `{ temperature, resistance }` | |
| `geometric_mean_radius` | length | For inductance; at most the wire's radius. |
| `emissivity`, `solar_absorptivity` | number 0–1 | Surface coefficients for [thermal rating](thermal.md) (0.8 when not given). |

Wire files of other line design programs often hold the same data (AC resistances at two temperatures, DC resistance, geometric mean radius, emissivity); no importer for them is built.

