# Parameters per route

*Built, in active development (not approved yet).* How a line whose
routes carry criteria of their own is solved and checked (roadmap O17,
the one country-wide model's C3; decided 2026-12-09: "in terms of
parameters i would say they should be given per route"; the engine change
decided 2026-12-10). The user's side: [Parameters per
route](../user-guide/route-parameters.md).

## The parameters

A route may carry its own **creep-stretch** weather cases, **bimetallic
conductor model**, **calculation options** (the jumpers' loads, the
in-the-blocks model, the oblique wind, the structures in the solve),
**default values** and **electrical settings** — the five criteria a
line carries at its top level (`ohl_line::parameters::Parameters`). A
route without them takes the line's. The structures' reference case, the
weather cases, the libraries and the plugin set stay the line's (the
network's).

## Which set a section takes

A section is on the routes **all its structures share** (structures on no
route left out); where they share none, on every route its structures
are on; on no route, it takes the line's set. The distinct sets of the
line are numbered: the line's own first, then each set as its first route
comes in the line's order (`ParameterSets`). A section's **governing**
set — the one it is drawn with — is the first of its own routes' sets
(the sets of the sections solved together with it, added below, never
govern it).

## How a section is solved under its set

The line is solved **once per set that governs a section**, as a whole,
with that set as its criteria and no route carrying its own
(`Line::with_parameters`); each section takes its result from its
governing set's solve (`ohl_line::parameters::per_set`, in every line
solve: one weather case, cases of their own, a broken wire; and in the
live solve the windows draw, `SolvedLine`, which keeps one solve per set
and brings each up to date after an edit). So a section is solved by the
same calls, in the same order, as the line with its set would solve it:
**a line whose routes carry no set of their own, or only the line's, is
solved exactly as before, bit for bit**, and a line whose routes all
carry one set solves as the line with that set (tested on random
assignments of routes and sets).

**Cost:** one solve of the whole line per set governing a section (the
sections of the other sets are solved too and their results set aside),
and a copy of the line per set at each edit. A line of one set costs
nothing more than a test of its routes.

## Sections on routes of different parameters: the worst kept

A section whose routes carry different sets is solved **under each**
(decided 2026-12-09: "it should take the safe side option by default"),
and so is a section **solved together** with a section of another set —
sharing an assembly, joined by a spacer or a jumper, and where a set
solves at calculation level 3 or 4 (flexible structures) holding the same
structure: both are taken under both sets (one step, not chained along
the line). Each solve is a solve of the whole line under one admissible
set; the **envelope** of admissible solves is never below any of them.

**Conservative assumption:** in a set's solve, a neighbour solved
together with the section is solved under the **same** set, not under its
own route's (the exact mixed solve — each section under its own set
within one coupled solve — is not made). The neighbour's set's own solve,
where the neighbour is exact and the section is under the neighbour's
set, is the other member of the envelope. The two together bound the
mixed solve as long as each set is admissible for both wires; where one
set is not admissible for the other route's wire (a creep-stretch case
another route's wires never see, a calculation level its towers are not
modelled for), the envelope may miss the mixed state.

> **NOT ON THE SAFE SIDE** — *what is left out:* the exact mixed solve of
> a section with a neighbour of another route's set (a shared assembly, a
> spacer, a jumper, a tower shared at level 3 or 4); *why it can be
> unsafe:* where one route's set is not admissible for the other route's
> wire, neither solve of the envelope reproduces the coupled state, and a
> tension, sag or load may be larger in it; *what makes it safe:* the
> same parameters on the routes that meet (Line › Criteria › Parameters
> per route), or sets admissible for every wire at the junction.

**Where the worst is kept:**

- **Wire clearances** check each such section again under each of its
  other sets, the line's other wires within the rules' reach read as
  targets, solved under the same set; every finding under each set is
  listed (named "under route B's parameters"), the worst governs.
- **Structure loads, electric and magnetic fields:** taken under each
  section's governing set only, said in the results with the sections
  named — **NOT ON THE SAFE SIDE** (*left out:* the results under the
  other sets; *why it can be unsafe:* another route's set may give larger
  sags, tensions or loads there; *what makes it safe:* the same parameters
  on those routes, or the wire clearances, which check them under each
  set). The fields take the **line's electrical settings** for every span,
  said NOT ON THE SAFE SIDE when a route's differ.
- **Every other result** (the drawn wires, the tables, the profile, the
  other checks) takes each section's governing set's solve; the check
  windows' own settings from the default values (the clearances' wind
  step, vertical band and search margin, the zones' widths) are the
  line's.

The envelope in the structure loads and the fields, the electrical
settings per span, and the windows' own settings per route are open
(roadmap O17, C3).
