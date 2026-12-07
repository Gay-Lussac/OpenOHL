# Thermal rating (`.ohlta`)

OpenOHL computes the current a conductor can carry (its **ampacity**) for a
maximum conductor temperature, the conductor temperature for a current, the
temperature after a step of current, and — for a whole line — the highest
conductor temperature its clearances allow, by **IEEE Std 738-2012**,
**CIGRE TB 601** or the older **CIGRE TB 207**. The formulas are described
in the [theory manual](../theory/thermal.md).

## What the conductor needs

The wire type's `[cable.electrical]` data in the wire library
([Wire library files](wire-library.md)): at least one **AC resistance**
(two or more at different temperatures — linear between and beyond them),
and preferably the **emissivity** and **solar absorptivity** (0.8 each when
neither the wire type nor the ambient case gives them). The diameter comes from
the wire type; the heat capacity for transients is estimated from its
components (aluminium outer wires, steel core) and its mass.

```toml
[cable.electrical]
ac_resistance = [
    { temperature = "25 °C", resistance = "0.07283 Ω/km" },
    { temperature = "75 °C", resistance = "0.08688 Ω/km" },
]
emissivity = 0.8
solar_absorptivity = 0.8
```

The shipped example `acsr-drake-26-7` has such data (the IEEE 738 example's
values; typical, not a manufacturer's).

## Ambient cases (.ohlta)

The weather around the conductor, one `[[case]]` each, with units in the
values (`examples/synthetic-line/thermal-ambient.ohlta`):

```toml
format = "ohl-thermal-ambient"
version = 1
name = "Summer"

[[case]]
name = "summer noon"
description = "hot, sunny, light wind across the line"
air_temperature = "35 °C"
wind_speed = "0.6 m/s"
wind_angle = "90 °"       # between wind and conductor: 90 ° across (default);
                          # any angle, folded to 0–90° (180 ° = along the line)
elevation = "500 m"       # of the conductor above sea level (default 0)
latitude = "47 °"         # north positive
date = "2023-07-15"       # or day_of_year = 196
time = "13:00"            # local solar time
line_azimuth = "90 °"     # from north; leave out for the sun across the line
atmosphere = "clear"      # or "industrial"

[[case]]
name = "winter night"
air_temperature = "5 °C"
wind_speed = "1 m/s"
solar_flux = "0 W/m²"     # instead of the sun's position: irradiance on the conductor
```

| key | meaning |
|---|---|
| `air_temperature`, `wind_speed` | required |
| `wind_angle` | angle between wind and conductor axis, default 90 ° |
| `elevation` | default 0 m |
| `latitude`, `date` or `day_of_year`, `time` | the sun's position (local **solar** time) |
| `line_azimuth` | the conductor's direction from north; without it the sun shines across it |
| `atmosphere` | `clear` (default) or `industrial` |
| `solar_flux` | instead of the position: the irradiance on the conductor's projected area, W/m² — `0 W/m²` for night |
| `emissivity`, `absorptivity` | instead of the wire type's |
| `albedo` | CIGRE: ground reflectance, default 0.1 |
| `clearness_ratio` | CIGRE: \\( N_s \\), default 1.0 clear, 0.8 industrial |
| `roughness` | CIGRE: surface roughness \\( R_s \\), default 0.1 (round outer wires) |

A case gives either `solar_flux` or the position, never both; unknown keys
are errors (a typo never goes unnoticed).

## Command line

Ampacity at a maximum temperature, per ambient case:

```bash
ohl thermal ampacity --wire-type acsr-drake-26-7 \
    --ambient examples/synthetic-line/thermal-ambient.ohlta --max-temp 80
```

```
Drake 795 kcmil 26/7 ACSR — IEEE 738-2012, 3 ambient cases
  summer noon                   840 A at 80 °C
    Joule 62.28, solar 23.18 (sun altitude 61.8°, azimuth 210.6°, 76.1° to the line), convection 59.29 (forced), radiation 26.16 W/m
  …
```

- `--current 900` instead of `--max-temp`: the steady-state temperature;
- `--current 1000 --from-current 500`: the temperature after switching from
  500 A (steady) to 1000 A, every `--print-every` s (300) for `--duration` s
  (3600), in `--time-step` s steps (10, or the default values'); `--defaults FILE.ohldef` (Line › Criteria › Default values exported): the emissivity, absorptivity, roughness, albedo and time step where the wire type or the case gives none; `--heat-capacity` J/(m·K) instead
  of the estimate;
- `--method cigre601` or `cigre207` (default `ieee738`); `--case NAME`
  (wildcards, repeatable) for some cases; `--csv FILE` for the results (the
  transient: every step); `--library` for another wire library.

### Highest temperature the clearances allow

```bash
cd examples/synthetic-line
ohl thermal clearance-limit synthetic-line.ohl.json --terrain synthetic-survey.csv \
    --clearance 5 --weather weather-cases.ohlwc --case "max temperature" \
    --ambient thermal-ambient.ohlta --method cigre601 --csv limits.csv
```

With `--weather`, `--case` is needed: it names the base case whose
temperature is varied.

```
clearance-limited temperature of 3 sections (0–150 °C, ±0.5 °C; base case "max temperature"; 1.8s):
  S1           acsr-drake-26-7      above 150 °C
      summer noon              at least 1424 A (CIGRE TB 601)
  …
  S2           acsr-drake-26-7      68.4 °C            ground span 2 vertical 4.99 m < 5.00 m at 68.8 °C
      summer noon                  644 A (CIGRE TB 601)
```

Each section is solved at other temperatures in the base weather case
(`--weather` and `--case`; still air without them) and checked by the
**ground and point rules** of `--rules` (and `--clearance` as a vertical
ground rule) that apply to that case, against `--terrain`, `--lidar` or
`--pointcloud` — the same options as `ohl line`. A ground rule naming a
terrain surface of the project (`surface = "name"`, see
[Terrain](terrain.md)) is checked against that surface, read from the
project file the line comes from; a name the project does not hold
stops the search with an error. The result per section:

- the limiting temperature (to `--tolerance`, 0.5 °C) with the governing
  span, rule and clearance just above it;
- *above* the range (`--max-temp`, 150 °C): nothing fails — the ampacity
  shown is at the top of the range, a lower bound;
- *below* the range (`--min-temp`, 0 °C): the section misses a clearance
  even then;

and the ampacity at the limit for every ambient case (`--ambient`,
`--ambient-case`). `--step` (10 °C) sets the scan before the bisection. The
CSV has one row per section: limit, status, governing rule, span (and
its `from_structure` and `to_structure`, 2026-12-02), measure,
clearance, requirement, then one ampacity column per ambient case.

Wire-to-wire rules are not part of this check. A long line with LiDAR takes
up to about a second per section and limit.

### The clearance at a current

```bash
cd examples/synthetic-line
ohl thermal clearance-check synthetic-line.ohl.json --terrain synthetic-survey.csv \
    --clearance 5 --weather weather-cases.ohlwc --case "max temperature" \
    --ambient thermal-ambient.ohlta --method cigre601 --current 1500 --csv check.csv
```

```
clearance at the current of 3 sections (CIGRE TB 601; the hottest of 3 ambient cases; base case "max temperature"; 209.1ms):
  S1           acsr-drake-26-7        1500 A  196.9 °C pass  ground span 2 vertical 6.00 m ≥ 5.00 m
  S2           acsr-drake-26-7        1500 A  196.9 °C FAIL  ground span 2 vertical 1.92 m < 5.00 m
  S3           acsr-drake-26-7        1500 A  196.9 °C pass  ground span 1 vertical 10.84 m ≥ 5.00 m
2 pass, 1 fail
```

One step from a current to the clearance (2026-11-04): per section, the
steady conductor temperature at the current — `--current A` (rms per
phase, shared by a bundle's subconductors), or without it each section's
system's **operating current** from the line file (`current_a`, see
[Electrical systems](line-file.md#electrical-systems)) — in the hottest of
the ambient cases (`--ambient`, required; `--ambient-case` to choose
some); the section solved at that temperature in the base weather case
and checked by the ground and point rules, exactly as `clearance-limit`
solves and checks each temperature it tries. The options are those of
`clearance-limit` without the search's (`--min-temp`, `--max-temp`,
`--step`, `--tolerance`). Earth wires carry no operating current and are
left out. The CSV has one row per section: current, bundle, temperature,
the ambient case, `pass` / `fail` (or `no_current`, `not_checked`,
`error`), the rule, span (and its `from_structure` and
`to_structure`, 2026-12-02) and measure of the least clearance, the
clearance, the requirement and the margin (clearance − requirement).
The window's two clearance tables' *Export CSV…* give the governing
span's **From structure** and **To structure** after Governing (only in
the file).

## Desktop application

**Checks › Thermal rating…** opens a window of **four pages**, chosen at
its top (decided 2026-11-04: each a check window of its own, with its
**Setup** and **Results** tabs and its footer):

| Page | What it computes | When |
|---|---|---|
| **Ampacity** | the current each section may carry at a maximum conductor temperature, per ambient case | at once |
| **Temperature at a current** | the steady conductor temperature of each section at its circuit's current, per ambient case | at once |
| **Step change** | the conductor temperature over time after the current steps from one value to another | at once |
| **Clearance** | the highest temperature the ground and point clearances allow, or the clearances at the temperature the current gives | on **Run** |

Each page's Setup has the check windows' sections:

- **1 What it checks** — in short, and *How it is computed* with its
  drawings (the heat balance; the step of current; the span sagging down
  to the clearance rule as it heats).
- **2 Scope** — the **circuits, routes and sections** (the same tick
  menus as the other checks, shared by the four pages); the **ambient
  cases**: the project's `.ohlta` file (next to a line file) is taken at
  once, *Choose…* for another, each case in a few words below; on the
  Clearance page the **weather case heated**.
- **3 What to compute** — the page's own inputs (below), every one with
  its effect on the results on hover.
- **4 Model**, folded, where a page has modelling settings: the Step
  change's **time step**, the clearance limit's **scan step** and
  **tolerance** — with the time of the last run on hover.

**The current.** The Temperature, Step change and Clearance pages take
the circuits' current either from the line — **each circuit's operating
current**, the system's `current_a` (Line › Sections › Electrical systems, column
**A**: nothing typed twice) — or **typed** in the window (A rms per
phase, every phase section in scope). A bundle shares it equally among
its subconductors. A section whose system gives no current, or an earth
wire, has no result (said on hover).

**Ampacity** — Method (IEEE 738-2012, CIGRE TB 601 or TB 207) and the
**maximum temperature**: the table shows per section its wire type, its
bundle and the ampacity per phase in every ambient case (hover a value for
one subconductor's current and the heat terms).

**Temperature at a current** — Method and the current: per section the
current, the steady temperature in each ambient case (the heat terms on
hover) and the hottest.

**Step change** — Method, one **ambient case**, the current **from**
(before the step, steady) and **to** (the current, from the line or
typed), the **duration** and a table row **every** so many seconds: one
curve per wire type, bundle and current (sections alike heat alike), each
said in a line — the temperature before, after the duration, steady, and
when it reaches the Ampacity page's maximum temperature —, plotted
(temperature over time, the maximum temperature dashed, the values under
the pointer on hover) and listed (values above the maximum temperature in
the error colour; Export CSV).

**Clearance** — **Find** *the clearance limit* or *the clearance at the
current*:

- *The clearance limit*: the **range** searched (and Model: scan step,
  tolerance). Run searches each section's clearance-limited temperature
  in the background: the table gives per section the limit, the
  governing clearance just above it and the ampacity at the limit per
  ambient case.
- *The clearance at the current*: Method, the current and the **ambient
  case** — *the hottest of each section* (the default) or one. Run
  solves each section once at its temperature and checks it: the table
  gives per section the current, the ambient case and temperature, the
  least clearance against its requirement, the margin, **pass** or
  **fail** and the governing rule, span and measure (*Only violations*
  on by default), with a verdict line above it.

The rules are the ground and point rules of the rule file chosen under
Checks › Wire clearances, against the ground and LiDAR points of the
checks. **Run** (the footer, bottom left; greyed with the reason without
a rule file, a section in scope or, at the current, an ambient case file)
runs in the background with a progress bar (**Stop** stops it). Before
Run the footer says what it will do and about how long, from the last
run ("clearance limit of 3 sections — about 4 s (from the last
search)"). The clearances found are **drawn in the views** (a red line
from the wire to the ground or point; at the current the failing ones,
else the least margins) while the window is open, dimmed when the result
is out of date; a changed model, current, ambient case, method, weather
case or range shows the *Out of date* banner with *Run again*.

The other pages compute as the setup changes (well under a millisecond
per section; the footer says how long the last took). A row clicked in a
section's table selects its spans and brings the views to them.

Nothing in the model changes.
