# ohl-lattice-common

The code the two lattice structure-code plugins, `asce10` (ASCE 10-97) and
`sia263` (SIA 263:2013), have in common, moved here from both unchanged
on 2026-12-01 so that it lives once: buckling lengths from what braces a
member (`bracing`), the records OpenOHL sends that both codes read the
same (`model`), the usage record and the marks in what governs (`check`),
the records of plate, bolt group and bend checks (`joints`, `groups`,
`bends`), torsional and torsional-flexural buckling by elastic theory
(`capacity`), a slenderness limit's record (`limits`) and, from the core
on 2026-12-22, a pole's records, its hollow shaft's section and the
governing section of each load case (`pole`).

**Used by these two plugins only** (a path dependency, built with each of
them, natively for their tests and for `wasm32-wasip2` in them). Each
re-exports what it uses under its own module paths, so its code and
results are unchanged. What differs between the two codes stays in each
plugin.

Licence: **AGPL-3.0-or-later**, as the two plugins (the code was
OpenOHL's before it moved into them). The plugin interface and the other
plugins, `ohl-code-common` among them, are MPL-2.0.
