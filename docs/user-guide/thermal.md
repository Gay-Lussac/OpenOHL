# Thermal rating (`.ohlta`)

OpenOHL computes the current a conductor can carry (its **ampacity**) for a
maximum conductor temperature, the conductor temperature for a current, the
temperature after a step of current, and — for a whole line — the highest
conductor temperature its clearances allow, by **IEEE Std 738-2012**,
**CIGRE TB 601** or the older **CIGRE TB 207**. The formulas are described
in the [theory manual](../theory/thermal.md).

![A conductor cut across with Joule heating inside, solar heating, convective cooling by the wind and radiative cooling; the balance equation and, in plan, the wind's angle to the conductor axis](../images/theory/heat-balance.svg)

*What the current and the sun put in, the wind and the radiation take out.*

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
| `elevation` | default 0 m; thinner air cools less, so give the line's highest: a check of a line more than 100 m above it says **NOT ON THE SAFE SIDE** |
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
  (3600), in `--time-step` s steps (10, or the default values'); `--defaults FILE.ohldef` (Project › Criteria › Default values exported): the emissivity, absorptivity, roughness, albedo and time step where the wire type or the case gives none; `--heat-capacity` J/(m·K) instead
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
      summer noon              at least 1428 A (CIGRE TB 601)
  …
  S2           acsr-drake-26-7      68.4 °C            ground span 2 vertical 4.99 m < 5.00 m at 68.8 °C
      summer noon                  655 A (CIGRE TB 601)
```

Each section is solved at other temperatures in the base weather case
(`--weather` and `--case`; still air without them) and checked by the
**ground and point rules** of `--rules` (and `--clearance` as a vertical
ground rule) that apply to that case, against `--terrain`, `--lidar` or
`--pointcloud` — the same options as `ohl line`. A ground rule naming a
terrain surface of the project (`surface = "name"`, see
[Terrain](terrain.md)) is checked against that surface, read from the
project file the line comes from; a name the project does not hold
stops the search with an error. Of a project the wires, structure types and
insulator assemblies are [its own](project.md) (since 2026-12-31; before, the
shipped ones and the `Structures` folder next to it), a route's own versions on its
sections. The result per section:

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
clearance, requirement, then one ampacity column per ambient case (A per phase, a bundle's subconductors together),
and last the `reason` (2027-01-01): why a section has no limit, for example why it does not solve, or that it
can be lower because not all of it was checked.

**What was not checked** (2026-12-24): a section with no ground under a
span has no limit found there. A section of which nothing was checked
says **NOT CHECKED** instead of a temperature (before: *above 150 °C*); one
checked in part keeps the temperature found and says **NOT ALL CHECKED: it
can be lower**. A rule to points with neither a point cloud nor coded
survey points of its classes is named, not left out in silence. Exit
status: [as every check's](getting-started.md#what-a-checks-exit-status-says);
1 where a section is below the range or, for `clearance-check`, fails.

Wire-to-wire rules are not part of this check. A long line with LiDAR takes
up to about a second per section and limit.

**Some routes only** (2026-12-31): `--route ID` and `--alignment ID`
(repeatable; both given: on either) search the sections on these routes or
alignments alone, in `clearance-check` too, and read the points and the
ground along them only: on a large line much less memory and time. The rows are
those of the whole line's run. An id the line does not have is refused, and so
is a choice without a section. It is said first: `only the routes and alignments
chosen are solved: 2 sections. The line's other section is neither listed nor
checked. …`. The other routes' wires are not needed: each section is
solved on its own, and no rule taken here looks at another wire. (`ohl line`
names the same options `--clearance-route` and `--clearance-alignment`:
[Terrain](terrain.md#only-the-routes-chosen-solved).)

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
clearance, the requirement and the margin (clearance − requirement), and last
the `reason` of a section without a clearance (2027-01-01), for example why it
does not solve.
The window's two clearance tables' *Export CSV…* give the governing
span's **From structure** and **To structure** after Governing (only in
the file). The limits' file ends with the **Reason** (2027-01-01), in the words
of the command's `reason`: why a section has no limit, or that it can be lower.

## Desktop application

**Checks › Thermal rating…** opens a window of **four pages** —
**Ampacity**, **Temperature at a current**, **Step change** and
**Clearance** —, each a check window of its own with its **Setup** and
**Results** tabs and its footer. Every page setting by setting, the
results column by column and what is on the safe side:
[Thermal rating](thermal-rating.md). Nothing in the model changes.
