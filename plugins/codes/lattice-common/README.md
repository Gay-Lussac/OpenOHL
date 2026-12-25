# ohl-lattice-common

What the two lattice structure-code plugins, `asce10` (ASCE 10-97) and
`sia263` (SIA 263:2013), do alike, written once: first what was the same
to the letter (2026-12-01), then what differed by a clause, a factor or a
word only (2026-12-25). Built, in active development (not approved yet).

| Module | What is shared | What each code hands in |
| --- | --- | --- |
| `model` | the records OpenOHL sends: a member with its design data and ends, its section, forces, bolts | — |
| `bracing`, `lengths` | what braces a member; the stretch between what holds an axis, the length it twists over, the words for what holds nothing | which points hold (a small force left out, a crossing diagonal), the factors on a length |
| `ends` | an end's bolts, the holes and bolted legs of an angle, the bolt assumed without any, both ends together | the standard hole, one end's resistance |
| `check` | a member's usage from its axial force and moments, a redundant member's nominal force, the marks NOT ON THE SAFE SIDE | the usage under one set of forces, the resistance factor |
| `joints` | a member's bolts in a plate with the moments on them, the plate as a strut, a part's load cases together | `PlateCode`: the bolts' checks, the column curve, the clauses |
| `groups` | a joint's bolt groups, the prying of flanges and plates, distances in words | `PryingCode`, a bolt's shear, bearing, tension and least distances |
| `bends` | a bent plate's bend | `BendCode`: the factor and the clauses |
| `capacity`, `limits`, `memo`, `pole` | torsional and torsional-flexural buckling by elastic theory, a limit's record, what a call works out once, a hollow pole shaft's section | — |

**`plugin/boundary.rs` is not part of the crate.** It reads the plugin
interface's records and gives the results back. The interface's types are
made in each plugin, so each compiles this file as its own module
(`#[path]` in its `src/wasm.rs`) and gives in its module `code` what is the
code's own: its name and words, its parameters, its capacities.

**What stays in each plugin**: the capacities, the bolt and weld
resistances, the least distances, the limits on the sizes, the clauses a
code has and the program does not cover. They read alike in places, but
each is its standard's: a change there belongs to one code.

**Used by these two plugins only** (a path dependency, built with each of
them, natively for their tests and for `wasm32-wasip2` in them). Each
re-exports what it uses under its own module paths. The crate's own tests:
`cargo test` here.

Licence: **AGPL-3.0-or-later**, as the two plugins (the code was
OpenOHL's before it moved into them). The plugin interface and the other
plugins, `ohl-code-common` among them, are MPL-2.0.
