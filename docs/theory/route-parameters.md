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

## Each set solved on its part of the line

Each set is solved only on **its part of the line** (C3's question 11,
decided 2026-12-10; `ohl_line::parameters::SetPart`), not the whole line:

1. **The exact sections**: those the set governs; the sections at the ends
   of the jumpers whose result is taken from the set (a jumper takes the
   set of the section at its first end); and, closed over, every section
   solved together with one of them under the set's calculation options
   — sharing an assembly, joined by a spacer, joined by a jumper whose
   own pull is put on its clamps (the jumper pull option, a tapped jumper
   with the full loop, a jumper with a cut length, which may be taut).
   Where a jumper with a cut length is anywhere in the line, the jumpers'
   passes and their relaxation are the line's, not a jumper's: once the
   exact sections reach a pulling jumper, every section such jumpers join
   is exact too.
2. **The part**: the exact sections and what solving them reads — their
   structures, every section and jumper at those structures, their
   spacers and the sections those join, the alignments within 500 m with
   their points and routes (`ohl_line::part::part_of`, the country
   server's sub-line for a section solved alone).
3. **The whole line instead** where the part would not be exact: the exact
   sections are every section, or a section of the part has no alignment
   of the part holding a span of it (its direction would then be the
   nearest segment of every alignment, which the part need not hold).

Each exact section's result in its part is the whole line's under the set,
**bit for bit** — tested on the synthetic country over random
assignments of sets (the strings' stiffness, the jumpers' own pull, a
jumper with a cut length), in the one-shot solve, cases of their own, a
broken wire and the live solve after a move, and at 12 000 pylons. The
live solve keeps each set's part solved and brings it up to date; a
section newly exact in a set's part is solved there again.

**Cost:** about one solve of the whole line, plus the sections at the
sets' borders once per set that reads them, and per solve the line's
index and its sets (a pass over the line). A line of one set costs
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
- **Structure loads** (C3's question 10, decided 2026-12-10): for each set
  a section may be under but is not drawn with, the line **preferring**
  that set (`Line::preferring`: every section whose own routes carry it
  under it, every other section under its own routes' set) is computed
  again at the structures where a section so taken otherwise hangs; per
  load case and structure the **larger usage is kept** with its loads,
  and named in the structure's notes (the other's usage said too). A
  load case one set computes and another does not is listed as not
  computed under that set. **Conservative assumption:** in the
  preferring line, a section on no route is taken under the preferred set
  as well (only where the usage is larger is it kept).

  > **NOT ON THE SAFE SIDE** (said only where it happens) — *what is left
  > out:* where several sections on routes of different parameters hang
  > at one structure, one of them under one route's parameters and
  > another under another's at the same time (each set is taken for all
  > of them at once); *why it can be unsafe:* their wires may each pull
  > hardest under a different route's parameters, and their loads on the
  > structure add up; *what makes it safe:* the same parameters on the
  > routes sharing those structures.

- **Electric and magnetic fields:** taken under each section's governing
  set only, said in the results with the sections named — **NOT ON THE
  SAFE SIDE** (*left out:* the results under the other sets; *why it can
  be unsafe:* another route's set may give larger sags there; *what makes
  it safe:* the same parameters on those routes, or the wire clearances,
  which check them under each set). The fields take the **line's
  electrical settings** for every span, said NOT ON THE SAFE SIDE when a
  route's differ (the envelope per span is C3's question 18, decided, not built yet).
- **The check windows' own settings** (C3's question 14, decided
  2026-12-10): the Clearances and Clearance zones windows take the
  default values' wind step, vertical band and search margin, and the
  zones' width and depth, as the **finest of the sets of the sections
  they check** — the smallest wind step and zone depth, the largest band,
  margin and zone width (**conservative**: more wind positions, more
  points and a wider zone checked) — said in their notes with the set
  giving each.
- **Every other result** (the drawn wires, the tables, the profile, the
  other checks) takes each section's governing set's solve.
