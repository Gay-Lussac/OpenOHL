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

The wire lengths are cut lengths: no sag or waste allowance is added to them. A stringing allowance given in the cost file ([`[order]`](#order-lengths-and-drums)) is shown as its own **order length** beside them; the cut lengths never change.

## Cost files (`.ohlcost`)

```toml
format = "ohl-cost"
version = 3                # 3: jumper_overlap or cut_at_every_strain_structure; 2: [order]; 1 otherwise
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

[order]                    # optional: what is ordered (below)
tail = "15 m"              # per section end and wire
allowance_percent = 1.0    # of the cut length
price_by_order_length = false
jumper_overlap = "1 m"     # optional (version 3): jumpers in two overlapping halves
cut_at_every_strain_structure = false   # (version 3) the default

[[order.cable]]            # optional: one wire type's own
id = "acsr-drake-26-7"
tail = "20 m"              # replaces order.tail for it
max_length = "2500 m"      # one drum, for this estimate (replaces the wire library's)
jumper_overlap = "1.5 m"   # replaces order.jumper_overlap for it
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
| `[order]` | `tail` (length), `allowance_percent` (%), `price_by_order_length` (default `false`), `jumper_overlap` (length), `cut_at_every_strain_structure` (default `false`) | Optional (version 2; the last two version 3): the [stringing allowance](#order-lengths-and-drums) of every wire type without its own; the [jumper halves' overlap](#jumpers-in-two-overlapping-halves); whether the [drum proposal](#the-drum-proposal) cuts every wire at every strain structure. |
| `[[order.cable]]` | `id`, `tail`, `allowance_percent`, `max_length` (length), `jumper_overlap` (length) | Optional: one wire type's own allowance and jumper overlap (each field replaces the default above on its own) and drum length for this estimate. |

Prices are numbers ≥ 0; the same type, insulator or wire type may be priced once. Tails, percentages and overlaps are ≥ 0, a `max_length` above 0. Files of version 1 (without `[order]`) and 2 (without `jumper_overlap` and `cut_at_every_strain_structure`) read unchanged. The cost data is yours: OpenOHL ships only `examples/synthetic-line/unit-costs.ohlcost`, whose prices are invented.

## In the application

Plans & sheets › **Bill of materials › Wires…** opens a window with the wires' part of the bill — the categories `wire` and `stringing` — its total and its items without a price. Structures, insulators and hardware are counted by `ohl bom` only: the application does not offer them yet. The project's first `.ohlcost` file (copied in from next to the project when it opens), or the first next to a line file, is used; **Choose…** picks another, **No prices** shows quantities only. It is computed in the background from the line as it is (the model is not changed); **Run** (the window's footer, bottom left) after edits. **Export CSV…** writes the table.

The table shows the **total length** per wire type and role. **Options › Lengths per section** (a tick; the menu stays open) shows the [wire lengths per section](#wire-lengths-per-section) instead: one row per section and jumper with its first and last structure, wire type, role, spans, wires, the cut length per wire and the section's total, the temperature and the method. Sort by any column and **Group by** *Wire type* (or *Role*) to see which sections go onto the same drums; the totals per wire type and role stay under the table. A row clicked selects the section's spans (or the jumper) and brings the views to it. The table's **Export CSV…** writes the rows shown; **Full report (CSV)…** writes every section and jumper and the totals, as `ohl bom --wires-csv` does. Untick to go back to the totals.

Both tables have the **order lengths** (*Order [m]* in the totals; *Order per wire [m]* and *Order total [m]* per section): with a [stringing allowance](#order-lengths-and-drums) in the cost file, the lengths to order; without one they say *nothing added*. **Options › Drums** (a tick; the menu stays open; it unticks *Lengths per section* and the other way round) shows the [drum proposal](#the-drum-proposal): one row per drum — its number, wire type, drum length, what is on it (a section's wire, a chain of sections *S1–S3 wire 1 (through T4, T7)* with the strain structures it runs through without a cut, a jumper's *half 1/2*), the length used and the spare, *joint* where a wire is cut into pieces in a span — grouped by wire type, with the drum lengths and where they come from, the cuts at strain structures and why, the joints and the wire types without a maximum length under the table. A drum's row selects the spans of the sections on it (and the jumpers a chain runs through). *Lengths per section* also has a jumper's *Overlap [m]* and *Pieces per wire* ([two overlapping halves](#jumpers-in-two-overlapping-halves)). **Full report (CSV)…** writes one row per piece, as `ohl bom --drums-csv` does. Without a maximum length for any wire type the option says where to give one.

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

These are **cut (unstressed) lengths**: nothing is added to them for stringing — the tails at each end, the wire in the blocks while it is sagged, a drum's spare. The cost file's stringing allowance gives the order lengths beside them ([below](#order-lengths-and-drums)); the columns *Order per wire [m]* and *Order total [m]* say *nothing added* for a wire type without one.

## Order lengths and drums

Decided 2026-12-02; built, in active development (not approved yet).

### The stringing allowance

The cost file's `[order]` (version 2) gives a **tail** — metres per section end and wire, for the clamps, the pulling grips and the wire left at the tensioner — and a **percentage** of the cut length, for the sag in the blocks and the waste. `[[order.cable]]` gives one wire type its own; each of its fields replaces the default on its own. A wire type with neither, its own or the default, has **no allowance**: nothing is added, no order length is given, and the tables say *nothing added*.

| What | Order length |
|---|---|
| A section, per wire | cut length per wire × (1 + `allowance_percent` / 100) + 2 × `tail` |
| A section, its total | per wire × wires (the subconductors) |
| A jumper, per wire | cut length × (1 + `allowance_percent` / 100) — no tails: a jumper is not pulled through blocks; + `jumper_overlap` with one ([below](#jumpers-in-two-overlapping-halves)) |
| A wire type and role | the order totals of its sections (or jumpers), summed |

For example, a section of 1 250.0 m cut length per wire, a twin bundle, `tail = "15 m"`, `allowance_percent = 2.0`: 1 250.0 × 1.02 + 2 × 15 = 1 305.0 m per wire, 2 610.0 m for the section.

The order lengths are shown **beside** the cut lengths — in the window, the text of `ohl bom`, `--wires-csv` (the last two columns) and the JSON — and never added into them: the cut lengths, the totals and the `wire` and `stringing` quantities are the same as without an allowance. The wire supply is priced by the cut length unless `price_by_order_length = true`: then the `wire` line of a wire type with an allowance is priced by its order length and named `… , order length`; the stringing labour stays priced by the cut length.

### Jumpers in two overlapping halves

**Decision (2026-12-02):** "2 ok but usually the jumpers must overlay each other (for clamps that will bind both cable) so the length should take both jumpers into account" — how they overlay: "Two halves overlap".

A jumper is usually made of **two pieces**, one from each section's side, overlapping in the middle: the clamps there bind both halves. The cost file's `jumper_overlap` (version 3, in `[order]` for every wire type, or in `[[order.cable]]` for one) is the length over which the two halves overlap — the length the clamps bind both. There is **no default**: without it a jumper stays **one piece**, as before, and the output says so (*jumpers as one piece; set jumper_overlap for two overlapping halves*).

With it, each jumper wire (each subconductor of the jumper) is two pieces:

| What | Length |
|---|---|
| A jumper wire's order length | cut length × (1 + `allowance_percent` / 100) + `jumper_overlap` (the percentage only with an allowance) |
| Each half | that order length / 2 |
| The jumper's order total | per wire × wires (a twin-bundle jumper: four pieces) |

For example, a jumper of 8.0 m with `jumper_overlap = "1 m"` and no percentage: two pieces of 4.5 m, 9.0 m to order; with 2 %: two pieces of (8.0 × 1.02 + 1.0) / 2 = 4.58 m. The **cut length stays the jumper's geometric length**, never changed. The window's *Lengths per section* (columns *Overlap [m]* and *Pieces per wire*: *2 × 4.50 m*), the text of `ohl bom`, `--wires-csv` (the last three columns) and the JSON show the overlap and the two pieces; the order lengths include the overlap. A wire type with an overlap but no stringing allowance has order lengths for its jumpers only.

### The drum proposal

A wire type's **maximum length** is the longest piece delivered in one length — one drum. It is a property of the wire type, given in the [wire library](wire-library.md) (`max_length`, wire library version 4); the cost file's `[[order.cable]] max_length` replaces it for one estimate, and the output says so (*cost file; the wire library's … m replaced*). A wire type with neither is not put on drums (listed as such).

With a maximum length, the bill proposes how the wires fill drums of that length:

- each section's wires (every subconductor) and each jumper's, by the **order length** per wire where the wire type has an allowance, else the cut length;
- **a wire runs on through the strain structures** from one drum where the drum allows (**Decision (2026-12-02):** "Also if the max length can do multiple sections it's not necessary to have a cut in all jumpers. Some lines might have multiple tension pylons in a row but with just one conductor from one drum"). Consecutive sections of one wire — the next section continuing it at the same wire point, or joined to it by a jumper of the same wire type and bundle (its conductor path, as the single-span load rules follow it) — go onto one drum along the route while the chain fits: its length per wire is the cut lengths of its sections and of the jumpers between them × (1 + `allowance_percent` / 100), + a tail at each of the chain's **two ends only** (none at the structures it runs through: the wire there forms the jumper itself, its cut length, no halves, no overlap). Where the next section no longer fits, the wire is **cut at that strain structure** — the jumper there then a piece of its own (two overlapping halves with `jumper_overlap`, else one) — and the cut is listed with why (*cut at strain structure T5 (jumper J2): S1–S2 with jumper J2 and S3 would be … m per wire, longer than the … m drum*). A wire is never cut in a span unless one section alone is longer than a drum. A jumper between two sections that is rigid, ends on a tap or at a wire point another section passes through, or joins different wire types or bundles, is no continuation; nor is a section end with two of them (a branch). The cost file's `cut_at_every_strain_structure = true` keeps one piece per section (and each jumper its own pieces), as before 2026-12-02. The lengths per section are the same either way: they give each section and jumper as if cut;
- a wire longer than a drum is cut into pieces — full drums, then the rest — and **each joint is listed**: a joint in a section is a design decision (where it may be, whether it is allowed, or longer drums instead), never hidden;
- the pieces of one wire type are packed **longest first, each onto the first drum it fits on** (first-fit decreasing). This is a proposal, not an optimum;
- sections (and jumpers) may share a drum: the wire is cut on site between them (**Decision (2026-12-02):** "1 yes for a bundle of 2, 2 drums would be needed for one phase"). A drum never carries two pieces of the same section (or chain): the wires of a bundle are pulled together, **each subconductor from its own drum** — a twin bundle needs 2 drums for one phase, each subconductor its own chain;
- a jumper's two halves are cut on site, not pulled: they (and the halves of its other wires) **may share a drum**, and are no joint (*overlap* in the CSV).

No length is changed by the proposal. It is shown in the window (*Options › Drums*), in the text of `ohl bom`, in `ohl bom --drums-csv` and in the JSON (`drums`).

## From the command line

```bash
ohl bom examples/synthetic-line/synthetic-line-typed.ohl.json \
    --cost examples/synthetic-line/unit-costs.ohlcost --csv bom.csv --json bom.json \
    --wires-csv bom-wires.csv --drums-csv bom-drums.csv
```

`--library`, `--structures` and `--insulators` choose the libraries as for `ohl line`. Without `--cost` the quantities are listed without prices. The text printed ends with the [wire lengths per section](#wire-lengths-per-section) and the totals per wire type and role.

The text printed also has the order lengths (with an allowance) and the [drum proposal](#the-drum-proposal) (with a maximum length).

The CSV columns: `category,item,quantity,unit,unit_price,amount,currency`, one row per line of the table and a `total` row when priced (the order lengths are not in it: they are in `--wires-csv` and the JSON). Categories: `structures`, `foundations`, `erection`, `insulators`, `wire`, `stringing`, `hardware`, `fixed`. The JSON holds the whole bill (also the cut length of every span of every section) and the estimate; each of its `sections` has `section`, `cable`, `role`, `from`, `to`, `bundle`, `spans_m`, `temperature`, `method`, `length_per_wire_m` and `length_m`, each of its `jumpers` `jumper`, `cable`, `from`, `to`, `bundle`, `method`, `length_per_wire_m` and `length_m` (`role`, `from`, `to`, the two lengths and `jumpers` added 2026-12-02). With an allowance, the sections and jumpers also have `order_length_per_wire_m` and `order_length_m`, `cables` `order_length_m`, the estimate's `wire` and `stringing` lines `order_quantity`, and the bill `allowances` (per wire type `tail_m`, `percent`); with a maximum length, the bill has `drums`: `limits` (`cable`, `max_length_m`, `source`, `replaced_m`, `lengths`), `drums` (`number`, `cable`, `max_length_m`, `pieces` — `kind`, `id`, `wire`, `piece`, `pieces`, `length_m` —, `used_m`, `spare_m`), `joints` and `without_limit`. Without them these fields are left out (the JSON as before). With `jumper_overlap` (2026-12-02), a jumper has `overlap_m`, `pieces` (2) and `piece_length_m`, and the bill `jumper_overlaps` (per wire type, m); a drum's piece of a chain has `sections`, `through` and `jumpers`, a jumper's half `halves: true`, and the drum proposal `cuts`.

`--wires-csv` writes the wire lengths per section: `kind,id,from_structure,to_structure,cable,role,spans,wires,length_per_wire_m,length_m,temperature_c,method,estimate,order_length_per_wire_m,order_length_m,jumper_overlap_m,pieces,piece_length_m` — a `section` row per section (`estimate` `yes` for chords), a `jumper` row per jumper (no spans, no temperature), then a `total` row per wire type and role (its sections' spans; `estimate` `yes` if one of its sections is). The two order lengths (added 2026-12-02) are empty without an allowance; the last three (added 2026-12-02: a jumper's overlap, `2` pieces per wire and each piece's length) are empty without `jumper_overlap` (and on section and total rows). Lengths in metres, unrounded.

`--drums-csv` writes the drum proposal: `drum,cable,max_length_m,kind,id,wire,piece,pieces,length_m,used_m,spare_m,joint,last_section,through` — one row per piece of wire on a drum (`kind` `section` or `jumper`; `id` a chain's first section; `wire` of its bundle and `piece` of `pieces` from 1; the drum's `used_m` and `spare_m` on each of its rows; `joint` `yes` for a piece of a wire cut into several in a span, `overlap` for a jumper's half; a chain's `last_section` and the strain structures it runs through, `;` between). Without a maximum length for any wire type it refuses, saying where to give one.
