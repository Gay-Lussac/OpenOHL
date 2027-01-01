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
| Equipment | The pieces fixed to the structures ([`[[equipment]]`](structure-library.md#equipment) of their types), by name and weight; a piece without a name as *equipment 1 of type …*. Its weight is in no structure's steel mass, and a cost file has no price for it ([Equipment](#equipment)). |
| Spans | Spans between two structures (pairs of structures next to each other in a section), for the stringing labour. |

The wire lengths are cut lengths: no sag or waste allowance is added to them. A stringing allowance given in the cost file ([`[order]`](#order-lengths-and-drums)) is shown as its own **order length** beside them; the cut lengths never change.

### Structures on routes with their own library release

Built 2027-01-01, in active development (not approved yet).

Where a route takes a [release of its own](library-editors.md) of the structure
types or the insulator assemblies, a structure is counted as the **version it is
drawn with**, and each version has a line of its own: *type-02* 1, *type-02__3f9a61c2*
1. This holds for the bill of materials, its cost, the [bill of parts](#parts), the
material report and the lists on the plan sheets. With one version everywhere
nothing changes.

- **On routes of several versions** a structure is still one structure: counted
  once, as it is drawn. A red note names it, the version counted and the others,
  **NOT ON THE SAFE SIDE**: the wrong steel could be ordered. Pin the routes that
  meet there to one release before ordering.
- **Prices and parts:** a version without its own entry in the cost file or the
  parts library takes that of the type it is a version of, and a note says so. In
  the bill of parts the note is red, as the version can need other parts.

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

*Built, in active development (not approved yet).* Plans & sheets ›
**Bill of materials › Wires…** opens the window **Bill of materials:
wires**; **Bill of materials: user guide ↗** in it opens this section.

![The window Bill of materials: wires on the example line priced with its example cost file: the cost file, Choose…, No prices, Export CSV…, Options; the table's search, Group by and Export CSV…; rows wire and stringing for the conductor and the jumper, with quantity, unit, Order (nothing added), unit price and amount, and the spans; under the table the spans between structures, the total and the notes — cut lengths, no stringing allowance set, jumpers as one piece](../images/structures/bom-wires.png)

*The example's own cost file (invented prices): no stringing allowance,
so the order lengths say nothing added.*

![A strain section of three spans between two strain structures: the cut length per wire is the sum of the spans' unstressed lengths at the stringing condition; the order length per wire adds the allowance percentage of it and a tail at each end; at the strain structure a jumper, one piece, or two halves overlapping by the jumper overlap, each half half of the jumper's order length; with a drum length, consecutive sections run on through a strain structure from one drum while the chain fits, a tail at its two ends only](../images/structures/order-length.svg)

*What the window adds up: cut lengths of the spans; beside them the order
lengths with the cost file's allowance; the jumpers' halves; the drums.*

### The window, control by control

| Control | Default | What it does — and what it changes |
|---|---|---|
| **Bill of materials: user guide ↗** | — | Opens this section. |
| **Cost file:** *name* | the project's first `.ohlcost` (copied in from next to the project when it opens), else the first next to the line file; *— none: quantities only —* without one | The unit costs the items are priced with ([Cost files](#cost-files-ohlcost)); its `[order]` gives the stringing allowance, the jumper overlap and the drum lengths. |
| **Choose…** | — | Picks another `.ohlcost` file; the bill is computed again. |
| **No prices** (with a cost file) | — | Drops the cost file: quantities only (no prices, no order lengths, no drums). |
| **Export CSV…** | — | Writes the bill (`bill-of-materials-wires.csv`): every row and the total, the notes as last lines (`# …`). Greyed out until the bill is computed. |
| **Options** › **Lengths per section** | off | The [wire lengths per section](#wire-lengths-per-section) instead of the totals. The menu stays open on a tick. Unticks *Drums*. |
| **Options** › **Drums** | off | The [drum proposal](#the-drum-proposal) instead of the totals. Unticks *Lengths per section*. Without a maximum length for any wire type it says where to give one. |
| the banner *Out of date: … changed since this run* and **Run again** | — | After an edit the bill shown is of the line as it was: **Run again** computes it from the line as it is now (as **Run**). |
| **Search** | empty | Keeps the rows with the text in any cell (*5 of 5 rows shown*). |
| **Group by** | none | Groups the rows by a column (*Wire type*, *Role*, *Category* …): which sections go onto the same drums. |
| the table's **Export CSV…** | — | Writes the rows shown. |
| a **column title** | the line's order | Sorts by it (again: the other way). |
| a **row** (per section, drums) | — | Selects the section's spans (or the jumper; a drum: the spans of the sections on it and the jumpers a chain runs through) and brings the views to it. |
| **Full report (CSV)…** (per section, drums) | — | Every section and jumper and the totals (`ohl bom --wires-csv`), or one row per piece on its drum (`ohl bom --drums-csv`). |
| **Run** (bottom left) | — | Computes the bill again from the line as it is, in the background; the model is not changed. |

### The totals

| Column | Unit | What |
|---|---|---|
| **Category** | — | `wire` (the supply) or `stringing` (the labour per metre, and per span). |
| **Item** | — | The wire type and its role: *(conductor)*, *(earth wire)*, *(wire)*, *(jumper)*; *spans* for the stringing per span. |
| **Quantity** | m, spans | The **cut (unstressed) length** of every span at its section's stringing condition, times the subconductors ([What is counted](#what-is-counted)); the spans between structures. |
| **Unit** | — | Of the quantity. |
| **Order [m]** | m | The order length with the cost file's [stringing allowance](#the-stringing-allowance); *nothing added* without one. |
| **Unit price [cur]**, **Amount [cur]** | the cost file's currency | The cost file's price per unit, and quantity × price (by the order length with `price_by_order_length = true`). Empty with *No prices*. |

Under the table: the **spans between structures**, the **total**, the items
**without a price** (named), and the notes — *cut (unstressed) lengths*,
whether an allowance is set, *jumpers as one piece* without a jumper
overlap, sections that could not be solved (their chords used, shorter
than the wire).

### What it says, and how

Plans & sheets › **Bill of materials › Wires…** opens a window with the wires' part of the bill — the categories `wire` and `stringing` — its total and its items without a price. Structures, insulators and hardware are counted by `ohl bom` only, equipment there and in **Bill of materials › Parts…** ([Equipment](#equipment)): this window does not offer them (what the structures and insulator assemblies are built from, part by part: **Bill of materials › Parts…**, [Parts](#parts)). The project's first `.ohlcost` file (copied in from next to the project when it opens), or the first next to a line file, is used; **Choose…** picks another, **No prices** shows quantities only. It is computed in the background from the line as it is (the model is not changed); **Run** (the window's footer, bottom left) after edits. **Export CSV…** writes the table.

The table shows the **total length** per wire type and role. **Options › Lengths per section** (a tick; the menu stays open) shows the [wire lengths per section](#wire-lengths-per-section) instead: one row per section and jumper with its first and last structure, wire type, role, spans, wires, the cut length per wire and the section's total, the temperature and the method. Sort by any column and **Group by** *Wire type* (or *Role*) to see which sections go onto the same drums; the totals per wire type and role stay under the table. A row clicked selects the section's spans (or the jumper) and brings the views to it. The table's **Export CSV…** writes the rows shown; **Full report (CSV)…** writes every section and jumper and the totals, as `ohl bom --wires-csv` does. Untick to go back to the totals.

Both tables have the **order lengths** (*Order [m]* in the totals; *Order per wire [m]* and *Order total [m]* per section): with a [stringing allowance](#order-lengths-and-drums) in the cost file, the lengths to order; without one they say *nothing added*. **Options › Drums** (a tick; the menu stays open; it unticks *Lengths per section* and the other way round) shows the [drum proposal](#the-drum-proposal): one row per drum — its number, wire type, drum length, what is on it (a section's wire, a chain of sections *S1–S3 wire 1 (through T4, T7)* with the strain structures it runs through without a cut, a jumper's *half 1/2*), the length used and the spare, *joint* where a wire is cut into pieces in a span — grouped by wire type, with the drum lengths and where they come from, the cuts at strain structures and why, the joints and the wire types without a maximum length under the table. A drum's row selects the spans of the sections on it (and the jumpers a chain runs through). *Lengths per section* also has a jumper's *Overlap [m]* and *Pieces per wire* ([two overlapping halves](#jumpers-in-two-overlapping-halves)). **Full report (CSV)…** writes one row per piece, as `ohl bom --drums-csv` does. Without a maximum length for any wire type the option says where to give one.

How the cut lengths come about — a section's unstressed length at its stringing condition, conserved by every later case — is in the theory manual: [Sag-tension › the unstressed length](../theory/sagtension.md) and [Finite-element wire systems › Sections: sagging and clamping](../theory/wirefe.md#sections-sagging-and-clamping); the jumpers' slack: [Jumpers](../theory/jumpers.md).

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
| Method | `given` (clipped in), `stringing` (sagged to the section's condition), `simplified` (the section is [too slack for its suspension clamps](terrain.md#a-section-too-slack-for-its-suspension-clamps): sagged with one horizontal tension in every span, so that all its wire is counted — the total is right, the share of each span not exact; also in the notes), `chord (estimate)` (the section could not be solved: its chords, shorter than the wire; also in the notes); a jumper `given` or `chord and sag`. |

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

## Parts

*Built, in active development (not approved yet).* The **bill of parts**
counts what the structures are built from, part by part, from a **parts
library** of the project's own (`.ohlparts`, [The parts
library](library-editors.md#the-parts-library)): its parts (an id, a
description, a unit, a mass per unit, free keys such as the ERP's item
number), the assemblies of parts, and what each structure type, extension
and insulator assembly holds. **Decision (2026-12-08):** "Probably a
library can be necessary or at least implementable with also the
possibility to simply connect an erp let's keep it flexible" — a library
of OpenOHL's own, and exports an ERP connection can read; no connection
is built.

For each structure of the line, in the line's order:

| Source | What is counted |
|---|---|
| its **type** | the library's list for the type (`[[structure_type]]` without `extension`), once. |
| its **extension** | the list for that type and extension, added to the type's. A structure with an extension the library does not list gets the type's own; that is said once per type and extension. |
| its **insulator assemblies** | the list of each assembly strung, times how many it holds — the same assemblies, by the same names, as the [bill of materials](#what-is-counted) counts on it (an inline string by its kind and length, `string strain 5.025 m`). |

An assembly in a list is opened down to its parts (through other
assemblies): each row keeps **where it came from** — the structure, the
type, extension or insulator assembly, and the assemblies it came through
(*structure type type-01, through EX-STRUCTURE-KIT → EX-EARTHING*). Its
quantity is the item's quantity times each assembly's on the way; its mass
the quantity times the part's mass per unit.

Nothing is left out silently. Said in the bill's notes (the window, the
text, the CSV's last lines, the exchange file):

- a structure without a type (given by its attachments): its body not
  counted;
- a type, an extension or an insulator assembly the library does not
  list: not counted;
- a part or an assembly an item refers to and the library does not hold:
  a row and a total **NOT IN THE PARTS LIBRARY** (in the error colour),
  with its quantity, and a note saying where it is referred to;
- a part without a mass: the bill's mass is without it, and it is named.

Wire lengths, spans and hardware by rule are not parts: they stay in the
[bill of materials](#what-is-counted).

### The window

Plans & sheets › **Bill of materials › Parts…** opens the window **Bill
of materials: parts**: the bill of the line as it is (no solve: it is
made in milliseconds), the line not changed.

![The window Bill of materials: parts on the example line: the parts library (the project's file), Parts library…, Bill of: the whole line, Totals CSV…, Exchange file (JSON)…, Options; the table of parts with quantity, unit, mass, structures and keys; under it the mass and the closed heading Warnings (3): the types type-04 to type-06 are not in the parts library](../images/structures/bom-parts.png)

*The example line with the example's parts file: types 04 to 06 are left
out of the library on purpose, and said.*

| Control | Default | What it does — and what it changes |
|---|---|---|
| **Bill of materials: user guide ↗** | — | Opens this section. |
| **Show: Parts, Foundations, Equipment** | Parts | The bill of the parts, [of the foundations](#foundations) or [of the equipment](#equipment). |
| **Parts library:** *files* | the project's own, else the `.ohlparts` files next to the line | Where the parts come from (*(the project's)* or *(next to the line)*). Without one the window says how to make one. |
| **Parts library…** | — | Opens Project › Structures › [Parts library](library-editors.md#the-parts-library) to edit it; saved, the window says the bill is out of date. |
| **Bill of:** | the whole line | A route instead: the structures on it (a structure on several routes is in each route's bill, once in the line's). The notes kept are those of its structures and the library's. |
| **Totals CSV…** | — | One row per part: `part,description,unit,quantity,mass_kg,structures,structure_ids,missing`, then a `key:<name>` column per key the library's parts give; the notes as last lines (`# …`). |
| **Exchange file (JSON)…** | — | The [exchange file](#the-exchange-file) of the bill shown. |
| **Options › Per structure** | off | One row per structure and part, added up per structure, grouped by structure: what each structure is built from. The menu stays open on a tick. |
| the banner *Out of date: … changed since this run* and **Run again** | — | After an edit of the line or of a library file (the parts library too) the bill shown is of them as they were: **Run again** makes it again (as **Run**). |
| **Search**, **Group by**, a **column title** | empty, none, the parts' ids | Filter, group and sort the rows, as in every results table. |
| the table's **Export CSV…** | — | Writes the rows shown. |
| **Full report (CSV)…** | — | Every row with its source, as `ohl parts --csv` writes them: `structure,routes,structure_type,extension,source,via,part,description,unit,quantity,mass_kg,missing` and the key columns (`routes` and `via` joined by `;`). |
| a **row** | — | Selects the structures holding the part (per structure: the structure) and brings the views to them. |
| **Run** (bottom left) | — | Makes the bill again from the line and the parts library as they are. |

| Column | Unit | What |
|---|---|---|
| **Part**, **Description** | — | The part's id and description (*NOT IN THE PARTS LIBRARY* in the error colour for a reference not found). |
| **Quantity** | the part's unit | Over the structures of the bill (per structure: on that structure). Written to the millionth, without trailing zeros. |
| **Unit** | — | The part's unit. |
| **Mass [kg]** | kg | Quantity × mass per unit; empty without a mass. |
| **Structures** | — | How many structures hold it; hover for their names. |
| **Keys** | — | The part's free keys (`erp=900102; drawing=EX-D-0102`). |

Under the table: the **mass** of the bill (in t; the parts without a mass
named), the **notes**, and the parts library's references not found.

### Foundations

*Built, in active development (not approved yet).* **Show: Foundations** at
the top of the window lists the concrete, the formwork and the steel of the
foundations the structures stand on. A structure says its foundation in the
line ([the structure's window](tools-structures.md#foundation-and-ground), or
[many at once](foundations-of-a-line.md#choose-for-the-ticked)). No parts
library is needed.

![The window Bill of materials: parts showing the foundations of an invented line: concrete by part, formwork, bars by diameter, the line In all, and what is not in the bill with its structures](../images/structures/bom-foundations.png)

*An invented line on invented foundations.*

A foundation that takes values nobody has confirmed from the
[library of parts](foundations-app.md#the-library-of-parts) is counted, and named under the table with
the entry.

| Control | Default | What it does |
|---|---|---|
| **Show: Parts, Foundations, Equipment** | Parts | Which bill the window shows. |
| **Bill of:** | the whole line | A route instead, as for the parts. Nothing is counted again for it. |
| **Per structure** | off | One row per structure; else one per item over all of them. |
| **Run** | — | Counts the foundations of the whole line from their files. The line is not solved and not changed. 5000 foundations take well under a second. |
| **Stop** | — | Ends a count under way; the bill before stays. |
| **Export CSV…** | — | The rows shown. Per structure the file also names what is not counted (`not_counted_words`). |
| a **row** | — | Selects its structures and brings the views to them. |
| the banner *Out of date* | — | The line, its terrain, a foundation or a ground changed since: **Run again**. |

| Item | How it is counted |
|---|---|
| **Foundations** | One per structure, by the foundation's id. |
| **Concrete** | m³ by part (pad, chimney, beam…): the outer volume; the steel in it is not taken off. Where wide beams tie the feet, what stands under a leg is their **corner**, not a pad, as in OHL-Foundations. |
| **Formwork** | m² by part: every upright face, those against the ground too. |
| **Bars** | m and kg by diameter and grade, along the middle of each bar with its bends and laps. |
| **Other steel** | Stubs, cleats, plates and anchor bolts: pieces and kg. A stub or cleat like the leg takes the leg's profile from the structure type and the section library. |
| **Grout** | m³ under base plates. |

These are the quantities of [the steel inside](foundations-app.md#the-steel-inside)
in OHL-Foundations: both programs count with the same code. Of separate
footings down a slope the [longer chimneys](foundations-app.md#make-or-edit-a-foundation)
are counted, by the slope in the ground's file, else by the line's terrain.

Under the table **In all** adds everything up. Below it stands, with the
structures it is about:

- **Not in the bill**: a structure whose foundation cannot be counted, and why:
  no file or two files say its id, the file does not read, its structure type
  has no supports;
- **Not counted**: what is left out of a foundation that is in the bill, such as
  a profile the section library does not have, or longer chimneys where nothing
  says how the surface falls. A weight that is not known is shown as `-`, never as 0;
- **Without a foundation in the line**: the structures that name none.

Never counted: excavation, blinding concrete, fill, waste, and micropiles with
their steel and grout. The comparison with another line, the exchange file and
`ohl parts` hold no foundations. Whether a foundation holds its structure,
only [OHL-Foundations](foundations-app.md) says.

### Equipment

*Built, in active development (not approved yet).* **Show: Equipment** at the
top of the window lists what is fixed to the structures beside their strings: a
switch, an antenna, a platform. It is typed in the structure's type, in
OHL-Structure ([Loads › Equipment…](structure-loads.md#equipment-fixed-to-the-structure)).
No parts library is needed, and there is nothing to run: the table is always of
the line as it is.

![The window Bill of materials: parts showing the equipment of an invented line: two antennas of 1.5 kN and two switches without a weight, with the pieces, the weight together and the structures; under the table all of it together and what has no weight](../images/structures/bom-equipment.png)

*The example line with two invented pieces on one of its structure types.*

| Control | Default | What it does |
|---|---|---|
| **Show: Parts, Foundations, Equipment** | Parts | Which bill the window shows. |
| **Bill of:** | the whole line | A route instead, as for the parts. |
| **Per structure** | off | One row per structure and piece; else one per name and weight over all of them. |
| **Export CSV…** | — | The rows shown. |
| a **row** | — | Selects its structures and brings the views to them. |

| Column | Unit | What |
|---|---|---|
| **Structure** (per structure) | — | The structure it is on. |
| **Equipment** | — | Its name. A piece without one is called after its place in the list of its type: *equipment 2 of type …*. |
| **Weight of one [kN]** | kN | With its brackets, as typed; `-`: not given, never taken as 0. |
| **Pieces** | — | How many. Pieces of one name but of different weights stand in rows of their own. |
| **Weight together [kN]** | kN | Pieces × weight of one. |
| **Structures** | — | How many structures have it; hover for their names. |

Under the table: all pieces and their weight together, and the names of those
without a weight. This weight is not in the mass of any structure's steel.

`ohl bom` lists the same rows under `equipment`, without a price: they stand
under *No price in the cost file*. A cost file cannot price them one by one; an
amount for them goes into a `[[fixed]]` item. The tables of the [plan and
profile sheets](profile-sheets.md) list equipment too. The comparison with
another line, the exchange file and `ohl parts` do not hold it.

### Compared with another line: what to order, dismantle and re-use

*Built 2026-12-13, in active development (not approved yet).* The status of
each structure and part — new, existing, moved, removed — comes from **two
branches and their difference**: the line worked on is the line *as
planned*; **Compared with** names the line *as built* — another branch (e.g. the main line, while the new design is a branch of it) or a tag
(a revision kept by name, e.g. *as built 2019*). Nothing is stored: the
status is derived each time from the two lines as they are, so it cannot go
stale; neither line is solved (milliseconds). Each line takes its own
structure types, insulators and parts library where it keeps them, else
the line worked on's (said under the table).

![The window compared with the main line: Compared with: branch main, Show: every status, Statuses CSV…; the table by action — order, dismantle, re-use, keep — with each part's quantity, mass and structures; under it 1 new, 5 existing, 1 moved, 1 type changed, 1 removed, the mass per action and the closed heading of the notes](../images/structures/bom-parts-compared.png)

*The example as a project: the main line as built (with an old structure
T9), the line `planned` worked on — T2 moved 12 m, T4 of type 01 instead of
02, T9 removed, a new T8.*

**Structures are matched by their id.** A structure whose id the other
line does not have is matched **by place**: with the one structure of the
other line, also without a partner, standing within the place tolerance
(horizontally) — and only when each is the other's only one there; a match
by place is read as the same structure renumbered and said (*T4: matched by
place with T4-old of branch main (0.20 m apart)*). Two or more within
the tolerance is **ambiguous**: not matched, read as new and removed — every
part ordered and dismantled, the most material, never less — and said.

| Status | When | What is done with its parts |
|---|---|---|
| **new** | only in the line worked on | ordered |
| **removed** | only in the line compared with | dismantled |
| **type changed** | in both, another type or extension, or [another release of the type](#routes-on-a-library-release-of-their-own) (also when moved; said) | the old ones dismantled, the new ones ordered — none re-used: a changed type is a new structure |
| **moved** | in both, the same type and extension, further apart than the place tolerance or turned by more than the angle tolerance | those both lines give **re-used** (taken down and put up again at the new place); more ordered, fewer dismantled |
| **existing** | in both, the same type and extension at the same place | those both lines give **kept**; more ordered (e.g. insulator sets added), fewer dismantled |

Parts are compared structure by structure and row by row: the same part
from the same source (the type, the extension, an insulator assembly — not
counting how many are strung) through the same assemblies. The line worked
on's bill is what is kept, re-used and ordered; the line compared with's
what is kept, re-used and dismantled — each row from its own line's bill
(its source, description and mass), every note of both bills kept (the
compared line's marked with its name).

| Control | Default | What it does — and what it changes |
|---|---|---|
| **Compared with:** | nothing (this line's bill) | A branch other than the one worked on, or a tag. The table becomes the difference; **Run** reads the line compared with again. Only in a project. |
| **Show:** | every status | One status: the bill of the structures of that status (e.g. *removed*: what to dismantle; *new*: what to order for new structures). |
| **Totals CSV…** | — | Compared: one row per action and part, `action,part,description,unit,quantity,mass_kg,structures,structure_ids,missing` and the key columns, of the statuses shown. |
| **Statuses CSV…** | — | One row per structure: `structure,compared_structure,status,matched_by,moved_m,turned_deg,before,after,routes`. |
| **Exchange file (JSON)…** | — | The bill with the comparison beside it (every status of the scope): [the exchange file](#the-exchange-file). |
| **Options › Per structure** | off | Compared: one row per structure — its status, matched by (*id*, *place*), its id in the line compared with when another (*Was*), its type before and after, how far it moved (m) and turned (°), its routes. |
| **Options › Same place within** | 0.5 m | Two structures this close (horizontally) stand at the same place: the same id further apart is moved; a structure whose id the other line lacks is matched with the one there. Larger: more read as existing or renumbered; smaller: more as moved, new and removed. No effect on the time. |
| **Options › Turned by more than … is moved** | 1° | A structure turned by more is moved (its parts re-used); less: existing. No effect on the time. |
| **Full report (CSV)…** | — | Every row with its status, action and source, as `ohl parts --against --csv` writes them: `structure,compared_structure,status,action,routes,source,via,part,description,unit,quantity,mass_kg,missing` and the key columns. |
| a **row** | — | Selects the structures (a removed one is not in the line worked on: not selected). |

![The statuses table on the same example: per structure its status (T2 moved 12 m, T4 type changed from type-02 to type-01, T8 new; T9 removed further down), matched by, was, type before and after, moved and turned, routes](../images/structures/bom-parts-statuses.png)

Under the table: how many structures have each status, the **mass per
action** (in t), how long the comparison took and what the line compared
with took from the line worked on, and the notes. A line or tag that cannot
be read (deleted, its structure types not read) is said in the error colour
(*Not compared: …*) and no difference is shown.

#### Routes on a library release of their own

A structure is compared as the version it is counted as. A release taken by its
route in one of the two lines is a **type changed**, from one version to the
other (*type-02 ➡ type-02__3f9a61c2*): the old parts dismantled, the new ones
ordered (since 2027-01-01; built, in active development, not approved yet).

- **Nothing is said** where the parts library lists both versions with the same
  parts.
- **A version the parts library does not list** is counted with the parts of the
  type, in a red note. It is not known to have the same parts, so the type reads
  as changed. To see only what differs, list the version in the parts library
  (`[[structure_type]]`, `type = "type-02__3f9a61c2"`).

A branch is read with the releases
its own routes hold, a tag with those its routes held then (*built 2026-12-31,
in active development, not approved yet*). A tag made by a version before that
does not keep them: its routes are read with the releases they hold now, and
the window and `ohl parts` say so. A route that changed its
release since such a tag was made shows no difference for it; compare with a branch then.

**Time**, measured (optimised build, synthetic data): the example (7 and 8
structures) in 1 ms in the window and 3 ms by `ohl parts --against` (each
with reading and resolving the line compared with); 800 and 810
structures, every one renumbered so that all are matched by place (the most
work the matching does), 6 ms for the two bills and 6 ms for the
difference.

### The exchange file

The exchange file (`ohl parts --json`, the window's **Exchange file
(JSON)…**) is what another program — an ERP, a purchasing or a stores
system — can read; OpenOHL connects to none. Format `ohl-parts-bill`,
version 2 (since 2026-12-13: the comparison added; a file without one
holds what version 1 held):

| Field | What |
|---|---|
| `format`, `version` | `"ohl-parts-bill"`, `2`. |
| `line`, `scope` | The line's name; `line`, `route <id>` or `structures`. |
| `library` | The parts library's files it is made from. |
| `mass_kg`, `parts_without_mass` | The mass of the parts that give one; the parts without. |
| `totals` | Per part: `part`, `description`, `unit`, `quantity`, `mass_kg` (null without), `structures` (ids), `keys` (when given), `missing: true` for a part not in the library. |
| `rows` | Per part on a structure and source: `structure`, `routes`, `structure_type`, `extension`, `source`, `via`, `part`, `description`, `unit`, `quantity`, `mass_kg`, `missing`. |
| `notes` | `structure` (when about one) and `text`. |
| `compared` | Only when compared with another line: `with` (the line or tag), `scope`, `tolerance_m`, `angle_tolerance_deg`, `library` (the compared line's parts library), `structures` (per structure: `structure`, `compared` when another id, `status` — `new`, `existing`, `moved`, `type_changed`, `removed` —, `matched_by` — `id` or `place` —, `moved_m`, `turned_deg`, `before`, `after`, `routes`), `totals` (per `action` — `order`, `dismantle`, `reuse`, `keep` — and part, as the totals above), `rows` (as the rows above with `compared`, `status` and `action`), `notes` (both bills' and the matching's). Every status of the scope, whatever the window shows. |

The bill's own `totals` and `rows` stay those of the line worked on, so a
reader of version 1 still reads them right. A connection reads the `totals` with their `keys` (the ERP's item number
in a key of the user's naming) to order, or the `rows` to book the parts
to each structure as a location; the two CSV files carry the same in
columns. Quantities are in each part's own unit; nothing is converted.

### From the command line

```bash
ohl parts examples/synthetic-line/synthetic-line-typed.ohl.json \
    --totals-csv parts-totals.csv --csv parts-rows.csv --json parts.json
ohl parts project.ohl --route main --per-structure
```

`--parts` gives a `.ohlparts` file or a folder of them (default: the
project's own, else the files next to the line); `--structures` and
`--insulators` the libraries as for `ohl line`. `--route` keeps a route's
structures, `--structure` (repeatable) chosen ones. The text printed is
the totals (or, with `--per-structure`, structure by structure), the mass
and the notes; the library's references not found are printed first.
`--csv` writes every row, `--totals-csv` the totals, `--json` the
exchange file.

```bash
ohl parts project.ohl --against main --per-structure \
    --totals-csv to-order.csv --statuses-csv statuses.csv --json parts.json
ohl parts planned.ohl.json --against built.ohl.json --status removed
```

`--against` compares the line with another, as built: a branch, tag
or revision of the project (`ohl project checkout` chooses the line worked
on), or a line or project file. The text is then the counts per status and
the totals per action (with `--per-structure`, each structure's status and
what is done with each of its parts); `--status` (repeatable: `new`,
`existing`, `moved`, `type-changed`, `removed`) keeps those structures;
`--tolerance` (m, default 0.5) and `--angle-tolerance` (°, default 1) are
the window's Options; `--csv`, `--totals-csv` write the difference,
`--statuses-csv` each structure's status, `--json` the exchange file with
the comparison of every status of the scope. What the line compared with
takes from the line worked on's libraries, and the time, are printed
first.

## From the command line

```bash
ohl bom examples/synthetic-line/synthetic-line-typed.ohl.json \
    --cost examples/synthetic-line/unit-costs.ohlcost --csv bom.csv --json bom.json \
    --wires-csv bom-wires.csv --drums-csv bom-drums.csv
```

`--library`, `--structures` and `--insulators` choose the libraries as for `ohl line`. Without `--cost` the quantities are listed without prices. The text printed ends with the [wire lengths per section](#wire-lengths-per-section) and the totals per wire type and role.

The text printed also has the order lengths (with an allowance) and the [drum proposal](#the-drum-proposal) (with a maximum length).

The CSV columns: `category,item,quantity,unit,unit_price,amount,currency`, one row per line of the table and a `total` row when priced (the order lengths are not in it: they are in `--wires-csv` and the JSON). Categories: `structures`, `foundations`, `erection`, `insulators`, `wire`, `stringing`, `hardware`, `equipment`, `fixed`. The JSON holds the whole bill (also the cut length of every span of every section) and the estimate; each of its `sections` has `section`, `cable`, `role`, `from`, `to`, `bundle`, `spans_m`, `temperature`, `method`, `length_per_wire_m` and `length_m`, each of its `jumpers` `jumper`, `cable`, `from`, `to`, `bundle`, `method`, `length_per_wire_m` and `length_m` (`role`, `from`, `to`, the two lengths and `jumpers` added 2026-12-02). With an allowance, the sections and jumpers also have `order_length_per_wire_m` and `order_length_m`, `cables` `order_length_m`, the estimate's `wire` and `stringing` lines `order_quantity`, and the bill `allowances` (per wire type `tail_m`, `percent`); with a maximum length, the bill has `drums`: `limits` (`cable`, `max_length_m`, `source`, `replaced_m`, `lengths`), `drums` (`number`, `cable`, `max_length_m`, `pieces` — `kind`, `id`, `wire`, `piece`, `pieces`, `length_m` —, `used_m`, `spare_m`), `joints` and `without_limit`. Without them these fields are left out (the JSON as before). With `jumper_overlap` (2026-12-02), a jumper has `overlap_m`, `pieces` (2) and `piece_length_m`, and the bill `jumper_overlaps` (per wire type, m); a drum's piece of a chain has `sections`, `through` and `jumpers`, a jumper's half `halves: true`, and the drum proposal `cuts`.

**The notes are the last lines** of each of the three CSV files (since 2027-01-01; built, in active development, not approved yet), each in one cell that begins with `# `, as in the [bill of parts](#parts): the items without a price (not in the total), what the lengths are, a section whose lengths are estimated, a structure counted as one of several versions. `--wires-csv` leaves out those on structures; `--drums-csv` has the proposal's own, with its cuts, its joints and the wire types not on drums. A program that reads the rows stops at the first line whose first cell begins with `#`.

`--wires-csv` writes the wire lengths per section: `kind,id,from_structure,to_structure,cable,role,spans,wires,length_per_wire_m,length_m,temperature_c,method,estimate,order_length_per_wire_m,order_length_m,jumper_overlap_m,pieces,piece_length_m` — a `section` row per section (`estimate` `yes` for chords), a `jumper` row per jumper (no spans, no temperature), then a `total` row per wire type and role (its sections' spans; `estimate` `yes` if one of its sections is). The two order lengths (added 2026-12-02) are empty without an allowance; the last three (added 2026-12-02: a jumper's overlap, `2` pieces per wire and each piece's length) are empty without `jumper_overlap` (and on section and total rows). Lengths in metres, unrounded.

`--drums-csv` writes the drum proposal: `drum,cable,max_length_m,kind,id,wire,piece,pieces,length_m,used_m,spare_m,joint,last_section,through` — one row per piece of wire on a drum (`kind` `section` or `jumper`; `id` a chain's first section; `wire` of its bundle and `piece` of `pieces` from 1; the drum's `used_m` and `spare_m` on each of its rows; `joint` `yes` for a piece of a wire cut into several in a span, `overlap` for a jumper's half; a chain's `last_section` and the strain structures it runs through, `;` between). Without a maximum length for any wire type it refuses, saying where to give one.
