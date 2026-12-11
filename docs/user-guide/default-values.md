# Default values

*Built, in active development (not approved yet).* **Project › Criteria ›
Default values…** in OHL-Design: the values **new objects start with**
in this project, and the values **the calculations take where an
object, a wire type, a weather or ambient case or a rule file gives none
of its own**. They are kept in the line's settings — saved with the
project (each project line its own) and in the line file — so everyone
working on the line computes with the same ones.
Display settings are not here: they stay yours (View › Display options).

![The Default values window on the example line: its Default values: user guide button, the sentence saying what the values are, then a striped table in sections spacer, jumper, insulator, weather, thermal and clearance, each row a value with its unit and, in grey, "the program's" when it is the program's value; Program's values, Export… and Import… below, OK and Cancel at the bottom](../images/settings/default-values-1.png)

*The window as it opens on the example line: every value the program's
(said in grey on the right of each row).*

## What changes when a value changes

A default value **only acts where nothing more specific gives one**. The
order is always: the object itself (a spacer's own limit, a jumper's own
exit angle) → its wire type or insulator in the libraries → the case
(weather or ambient case) or the rule file → **this window** → the
program's value (the one shown in grey on the right of each row). So:

- a value changed here changes the results of **every object, case or
  rule that gives none** — and only of those;
- the values marked *new …* (a jumper support clamp's length, a
  clearance window's zone) are taken **once**, when the object or the
  window is made; changing them later does not change what exists;
- OK makes **one command** (Edit › Undo takes it back); every result that
  reads a value changed is out of date and computed again when needed.

## The window, row by row

The rows are in the window's order, grouped as the window groups them.
*Range*: the values the window accepts (the lowest value in brackets is
not allowed itself).

### spacer

| Row | Unit | Default | Range | What it does — what changes | Theory |
|---|---|---|---|---|---|
| spacer compression limit | N | 10 000 | 0 and up | The compression a **new** spacer may take; a spacer computed beyond it is flagged in the checks. Higher: fewer spacers flagged; nothing else changes (the limit is a check value, not a model value). | — (a limit, not a method) |

### jumper

| Row | Unit | Default | Range | What it does — what changes | Theory |
|---|---|---|---|---|---|
| jumper exit angle | ° | 30 | 0 – 90 | The angle a jumper leaves its clamps at, measured from its tension string and turned towards the load, for a jumper that gives none. Larger: the jumper leaves its clamps more steeply — a deeper loop and other clearances from the jumper to the structure. | [Jumpers: clamped jumper](../theory/jumpers.md#clamped-jumper-an-elastic-rod) |
| jumper stiffness factor | — | 0.2 | (0) – 1 | A jumper's estimated bending stiffness EI as this share of its wire's solid-bar stiffness, for a jumper giving neither an EI nor a factor. Larger: a stiffer jumper that sags less between its clamps and its supports. | [Jumpers: clamped jumper](../theory/jumpers.md#clamped-jumper-an-elastic-rod) |
| jumper support clamp length | m | 0.1 | (0) – 1 | The length a **new** support clamp of a jumper starts with (the rigid piece the jumper is held by at a support string). Taken once, when the clamp is added. | [Jumpers: support clamps](../theory/jumpers.md#support-clamps-a-rod-with-rigid-pieces) |

### insulator

| Row | Unit | Default | Range | What it does — what changes | Theory |
|---|---|---|---|---|---|
| insulator stiffness EA | N | 5·10⁷ | (0) and up | The axial stiffness of a string or a spacer that gives none (nor its insulator in the insulator library). Smaller: the strings stretch more under load — wires a little lower, loads shared a little differently in a section with several strings. | [Finite-element wire systems: truss elements](../theory/wirefe.md#truss-elements) |

### weather

| Row | Unit | Default | Range | What it does — what changes | Theory |
|---|---|---|---|---|---|
| air density factor Q | Pa/(m/s)² | 0.613 | (0) – 10 | P = Q·V², for a weather case giving no Q of its own: the Weather cases table shows its wind velocity from its pressure with it, and sets its pressure from a velocity typed. The wires carry the pressure, so a case already given by its pressure keeps its wind load; only the velocity shown changes. | [Sag-tension: weather loads](../theory/sagtension.md#weather-loads) |

### thermal

| Row | Unit | Default | Range | What it does — what changes | Theory |
|---|---|---|---|---|---|
| emissivity | — | 0.8 | 0 – 1 | A conductor's emissivity, when neither its wire type nor the ambient case gives one. Higher: more heat radiated — a cooler conductor at the same current, a higher rating. | [Thermal rating: heat balance](../theory/thermal.md#heat-balance) |
| solar absorptivity | — | 0.8 | 0 – 1 | A conductor's solar absorptivity, when neither its wire type nor the ambient case gives one. Higher: more solar heating — a hotter conductor, a lower rating. | [Thermal rating: heat balance](../theory/thermal.md#heat-balance) |
| surface roughness | — | 0.1 | 0 – 10 | The conductor's surface roughness R_s (CIGRE), when the ambient case gives none. Rougher: more convective cooling in wind (CIGRE method only). | [Thermal rating: CIGRE TB 601 and TB 207](../theory/thermal.md#cigre-tb-601-and-tb-207) |
| ground albedo | — | 0.1 | 0 – 1 | The share of sunlight the ground reflects onto the conductor (CIGRE solar heating), when the ambient case gives none. Higher: more solar heating. | [Thermal rating: CIGRE TB 601 and TB 207](../theory/thermal.md#cigre-tb-601-and-tb-207) |
| transient time step | s | 10 | (0) – 3600 | The time step of the thermal transients (Thermal rating › Step). Smaller: a finer, slower curve; the end temperature hardly changes. | [Thermal rating: heat balance](../theory/thermal.md#heat-balance) |

### clearance

| Row | Unit | Default | Range | What it does — what changes | Theory |
|---|---|---|---|---|---|
| wind pressure step | Pa | 50 | (0) – 10 000 | Clearance windows with **wind steps**: the step of the wind pressure, when the rule file's `[wind]` gives none. Smaller: more positions solved exactly (slower), less blind between steps. | [Clearances: wind positions](../theory/clearances.md#wind-positions) |
| vertical band | m | 0.5 | 0 – 1000 | Vertical clearances to points: the horizontal band around the wire a point is measured in, when a rule gives none. Wider: points farther beside the wire count as below it. | [Clearances: the vertical](../theory/clearances.md#the-vertical-straight-below-drawn-vertical) |
| search margin | m | 5 | 0 – 1000 | Clearances: the margin around the wires the targets are searched in, when a rule gives none. Wider: more points read (slower); a target beyond the margin plus the rule's distance is never found. | [Clearances: targets and how far points are read](../theory/clearances.md#targets-and-how-far-points-are-read) |
| zone half width | m | 1 | (0) – 1000 | The half width across the line a **new** vertical clearance window's zone starts with. | [Clearances: the vertical](../theory/clearances.md#the-vertical-straight-below-drawn-vertical) |
| zone slice depth | m | 0.2 | (0) – 1000 | The depth of a slice along the line a **new** vertical clearance window's zone starts with. | [Clearances: the vertical](../theory/clearances.md#the-vertical-straight-below-drawn-vertical) |

Each row's hover repeats what it does; the grey text on the right says
*the program's* while the value is the program's, else *program: …*
with the program's value.

## The buttons

| Button | What it does |
|---|---|
| **Default values: user guide ↗** | Opens this page. |
| **Program's values** | Every row back to OpenOHL's value (greyed while they all are). Nothing is kept until OK. |
| **Export…** | Writes the rows as they are in the window to a `.ohldef` file (TOML, one section per group above, every value with its unit and what it is): to use the same values in another project. |
| **Import…** | Reads a `.ohldef` file into the window (a value out of range is refused, with the file and why); OK keeps them for the project. |
| **OK** | Keeps the values for the project: one command, undone as one. Greyed when nothing changed, a value is out of range or the project is open read-only (said in red above). |
| **Cancel** | Closes the window; nothing changes. |

## Good to know

- **No value here is a design code's.** They are OpenOHL's starting
  values; give the values of the regulation you work to where they
  matter (the thermal surface values, the insulators' stiffness).
- **The clearance values are only used when a rule gives none.** A check
  window's rules and a rule file's `[wind]` come first: the values here
  are the fallback, said in the windows' (?) help.
- **The `.ohldef` file** is TOML: `format = "ohl-defaults"`,
  `version = 1`, then one table per group above, each value under its
  key with its unit — `[spacer] compression`, `[jumper] exit_angle`,
  `stiffness_factor`, `clamp_length`, `[insulator] stiffness`,
  `[weather] air_density_factor`, `[thermal] emissivity`, `absorptivity`,
  `roughness`, `albedo`, `time_step`, `[clearance] wind_step`,
  `vertical_band`, `search_margin`, `zone_width`, `zone_depth`.
