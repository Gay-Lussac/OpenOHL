# Bill of materials and cost estimate (`.ohlcost`)

The **bill of materials** lists what a line is built from: structures by type and extension, insulator assemblies, wire lengths by wire type, and hardware counted by rule. A **cost file** (`.ohlcost`) prices it; items without a price are listed so nothing is silently left out.

## What is counted

| Item | How |
|---|---|
| Structures | By type and extension (structures given by their strings only are listed as "(no type)"). |
| Insulator assemblies | Every string holding a wire point a section is strung through (a bundle hangs from one; strings shared by sections counted once), by insulator assembly id. Strings given in a structure file or only as geometry are listed by kind and length, e.g. `string suspension 3.500 m`, `string strain 5.025 m` (a V: two strings). A wire clamped straight to the structure has none. |
| Wire | Per wire type and role — `conductor`, `earth wire` (sections whose conductor path has no electrical system), `wire` (a line without electrical systems), `jumper`. The **unstressed (cut) length** of every span at the section's stringing condition: the given lengths of a section clipped in; for a section in the blocks, the lengths that give its tension or sag (the same calculation that clips it in). Times the subconductors of the bundle. If a section cannot be solved, its chords are used and a note says so. |
| Jumpers | Their cut length if given, else the chord between the clamps plus the parabolic slack \\( 8 d^2 / 3 c \\) for the sag \\( d \\) over the chord \\( c \\); times the jumper's bundle. |
| Spacers | Bundles only: along each span one spacer every `spacer_interval` (\\( \lceil L / s \rceil - 1 \\) per span). |
| Dampers | `dampers_per_span` per subconductor and span, every section. |
| Spans | Spans between two structures (pairs of structures next to each other in a section), for the stringing labour. |

No sag or waste allowance is added to the wire lengths: add one to the price per metre if you use it.

## Cost files (`.ohlcost`)

```toml
format = "ohl-cost"
version = 1
name = "Example unit costs (invented)"
currency = "EUR"           # a label; nothing is converted

[labour]
per_structure = 2500.0     # erecting a structure (unless its type gives its own)
per_span = 1800.0          # stringing, per span between two structures

[[structure]]
type = "type-02"
price = 38000.0            # supply, without extension
foundation = 9000.0        # per structure (optional)
erection = 4000.0          # replaces labour.per_structure (optional)
extensions = { "+3" = 41000.0 }   # supply price with each extension

[[insulator]]
id = "I-220-single"        # an insulator assembly id, or an inline string's name
price = 650.0

[[cable]]
id = "acsr-drake-26-7"
price_per_m = 7.5
stringing_per_m = 1.2      # optional

[hardware]
spacer_interval = "60 m"   # bundles: a spacer every … along each span
spacer_price = 45.0
dampers_per_span = 2       # per subconductor and span
damper_price = 60.0

[[fixed]]
item = "Site establishment"
price = 25000.0
```

| Section | Field | Notes |
|---|---|---|
| top | `currency`, `name` | Labels. |
| `[labour]` | `per_structure`, `per_span` | Optional. |
| `[[structure]]` | `type`, `price`, `extensions`, `foundation`, `erection` | A structure with an extension is priced from `extensions` only. A type or extension without a supply price is listed as missing. |
| `[[insulator]]` | `id`, `price` | Per assembly. |
| `[[cable]]` | `id`, `price_per_m`, `stringing_per_m` | Per metre of wire (every subconductor). |
| `[hardware]` | `spacer_interval`, `spacer_price`, `dampers_per_span`, `damper_price` | The rules count only when given. |
| `[[fixed]]` | `item`, `price` | Added once. |

Prices are numbers ≥ 0; the same type, insulator or wire type may be priced once. The cost data is yours: OpenOHL ships only `examples/synthetic-line/unit-costs.ohlcost`, whose prices are invented.

## In the application

Plans & sheets › **Bill of materials › Wires…** opens a window with the wires' part of the bill — the categories `wire` and `stringing` — its total and its items without a price. Structures, insulators and hardware are counted by `ohl bom` only: the application does not offer them yet. The project's first `.ohlcost` file (copied in from next to the project when it opens), or the first next to a line file, is used; **Choose…** picks another, **No prices** shows quantities only. It is computed in the background from the line as it is (the model is not changed); **Run** (the window's footer, bottom left) after edits. **Export CSV…** writes the table.

The table shows the **total length** per wire type and role. **Options › Lengths per section** (a tick; the menu stays open) shows the [wire lengths per section](#wire-lengths-per-section) instead: one row per section and jumper with its first and last structure, wire type, role, spans, wires, the cut length per wire and the section's total, the temperature and the method. Sort by any column and **Group by** *Wire type* (or *Role*) to see which sections go onto the same drums; the totals per wire type and role stay under the table. A row clicked selects the section's spans (or the jumper) and brings the views to it. The table's **Export CSV…** writes the rows shown; **Full report (CSV)…** writes every section and jumper and the totals, as `ohl bom --wires-csv` does. Untick to go back to the totals.

## Wire lengths per section

To group the wire into drums, the bill lists the cut length of each section (one phase or one earth wire; a section's bundle strung together):

| Column | What |
|---|---|
| Section | The section id; `jumper <id>` for a jumper. |
| From, To | Its first and last structure in the line's direction (a jumper: the structures of its two ends, a tap's description where it ends on one). |
| Wire type, Role | As in the totals: `conductor`, `earth wire`, `wire` or `jumper`. |
| Spans | The section's spans (none for a jumper). |
| Wires | The subconductors strung (1 for a single wire). |
| Per wire [m] | The cut length of one wire: the sum of the section's span lengths ([What is counted](#what-is-counted)). |
| Total [m] | Per wire × wires. |
| At [°C] | The temperature the cut lengths are at (the section's stringing condition). |
| Method | `given` (clipped in), `stringing` (sagged to the section's condition), `chord (estimate)` (the section could not be solved: its chords, shorter than the wire; also in the notes); a jumper `given` or `chord and sag`. |

The totals per wire type and role follow: the sum of the section totals (or jumper totals) in the line's order, the same number as the bill's `wire` line.

These are **cut (unstressed) lengths**: nothing is added for stringing — the tails at each end, the wire in the blocks while it is sagged, a drum's spare. Add the stringing allowance before ordering drums; the bill has no setting for it yet (an open question in the [roadmap](../roadmap.md), the bill of materials item).

## From the command line

```bash
ohl bom examples/synthetic-line/synthetic-line-typed.ohl.json \
    --cost examples/synthetic-line/unit-costs.ohlcost --csv bom.csv --json bom.json \
    --wires-csv bom-wires.csv
```

`--library`, `--structures` and `--insulators` choose the libraries as for `ohl line`. Without `--cost` the quantities are listed without prices. The text printed ends with the [wire lengths per section](#wire-lengths-per-section) and the totals per wire type and role.

The CSV columns: `category,item,quantity,unit,unit_price,amount,currency`, one row per line of the table and a `total` row when priced. Categories: `structures`, `foundations`, `erection`, `insulators`, `wire`, `stringing`, `hardware`, `fixed`. The JSON holds the whole bill (also the cut length of every span of every section) and the estimate; each of its `sections` has `section`, `cable`, `role`, `from`, `to`, `bundle`, `spans_m`, `temperature`, `method`, `length_per_wire_m` and `length_m`, each of its `jumpers` `jumper`, `cable`, `from`, `to`, `bundle`, `method`, `length_per_wire_m` and `length_m` (`role`, `from`, `to`, the two lengths and `jumpers` added 2026-12-02).

`--wires-csv` writes the wire lengths per section: `kind,id,from_structure,to_structure,cable,role,spans,wires,length_per_wire_m,length_m,temperature_c,method,estimate` — a `section` row per section (`estimate` `yes` for chords), a `jumper` row per jumper (no spans, no temperature), then a `total` row per wire type and role (its sections' spans; `estimate` `yes` if one of its sections is). Lengths in metres, unrounded.
