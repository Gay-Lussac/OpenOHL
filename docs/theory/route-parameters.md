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

A route's creep and load cases are named in its set and their weather is
taken from the network's weather cases by that name
(`Line::set_weather_cases`, `Line::set_parameters`). A name not found there
is said, and nothing is taken in its place. **Until 2026-12-23** the names
were the route's and the weather the line's: the wires after creep or after
load of a route with cases of its own were solved with the permanent stretch
of the line's cases, without a word (measured on an example: 22 590 N instead
of 20 378 N, the route's own case being the heavier ice). Where the route's
cases stretch the wires more than the line's, the sags were too small, not on
the safe side. Results of such lines from before have to be made again; a
reference state kept with one is out of date.

**A section calculated by itself** — a stringing chart or the Sagging panel,
a pull, sagging to limits, the thermal limit of a section, clipping in, the
initial tension worked back, the temperature of a surveyed span, unbalanced
ice — takes its own routes' set in the same way
(`Line::for_section_alone`): the one it is drawn with, on the part of the
line its solve reads, to the bit what the whole line under that set gives
(tested). **Until 2026-12-23** these took the line's parameters, all five,
while the drawn line and its checks took the route's.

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
   structures, every section and jumper at those structures, each jumper
   with what its load on a clamp is worked out from (the towers and the
   sections of both its ends, the towers of its helping strings, the span it
   is tapped on with its towers, the jumpers hanging on it; since 2026-12-22, below), their
   spacers and the sections those join, the alignments within 500 m with
   their points and routes (`ohl_line::part::part_of`, the country
   server's sub-line for a section solved alone).
3. **The whole line instead** where the part would not be exact: the exact
   sections are every section, or a section of the part has no alignment
   of the part holding a span of it (its direction would then be the
   nearest segment of every alignment, which the part need not hold).

**Corrected 2026-12-22.** Until then the part left out the tower at the far
end of a jumper between two towers. Such a jumper then weighed **nothing**
on its clamp, without a word. That was **not on the safe side**: the clamp
came out too high, up to 30 mm on an invented line with jumpers of 14 m and
1.5 m sag, more with longer or heavier ones. Only lines with a route that has
its own parameters were concerned. A jumper on a tap is given by its length
and joins its sections (1): these were solved together, and right.

Each exact section's result in its part is the whole line's under the set,
**bit for bit** — tested on the synthetic country over random
assignments of sets (the strings' stiffness, the jumpers' own pull, a
jumper with a cut length), in the one-shot solve, cases of their own, a
broken wire and the live solve after a move, and at 12 000 pylons. The
live solve keeps each set's part solved and brings it up to date; a
section newly exact in a set's part is solved there again.

**The sets and parts kept between edits** (C3's question 19, decided
2026-12-10): the live solve keeps the line's parameter sets and each
set's exact sections with the line, found again only when something
they are made of changed — a route and its own set, a structure's
routes and the wire sets of its assemblies (where a structure names no
route, where it and the alignments are), the line's own parameters (the
calculation options among them), a section's points, a jumper or a
spacer (`ohl_line::parameters::Kept`: a fingerprint of exactly those,
compared at each edit). The part itself
(what solving the exact sections reads: the alignments within 500 m
depend on where the structures are) is taken again from the line at
each edit, its alignments found through an index by place of their
bounds rather than by every alignment for every section (the same
alignments). Every result stays bit for bit (tested: the live solve
keeping the sets and parts against the same live solve finding them
again, over random edits; nothing of the solve changes). Measured: a
move with two sets costs taking each part's objects again, 1.7 s at
12 000 pylons and 7.8 s at 50 000
([performance](../development/performance.md#c3-part-2c-a-command-not-kept-the-sets-and-parts-kept-2026-12-11)).

**Cost:** about one solve of the whole line, plus the sections at the
sets' borders once per set that reads them, and per solve the line's
index and its sets (a pass over the line). A line of one set costs
nothing more than a test of its routes.

## Library sets per route

A country server's model holds one set of library files; a route may be
pinned to releases of its own of the **wires, structure types and
insulator assemblies** (O17, C3's question 16, decided 2026-12-11: "Yes
but it should be reachable from the same menu and shared entries should
be only one line"; built, in active development, not approved yet). Its
**library set** is the model's files with the entries of its releases
that differ laid over them; routes pinned alike take one set, and an
entry several routes hold at one version is kept once. The other kinds
(weather and load cases, rules, …) stay the model's for every route: a
route's pins refuse them.

A route's library set is **part of its parameter set**: two routes of
the same parameters but different library sets are two sets, so
everything above holds for them unchanged — each set solved on its part
of the line, a section on routes of several sets (or solved together
with one) solved under each, the checks keeping the worst. Under a set,
its sections and jumpers read their wires as the set's releases hold them
(the engine reads an entry of a route's set under a qualified id,
`ENTRY__VERSION12`, beside the model's of the same id). A line whose
routes all take the model's library solves exactly as before (bit for
bit); one set on every route solves as the line read alone with that
release, and a section on a route of another set as the whole line read
alone with that route's release (tested on random routes of a branching
synthetic country, `route_library_sets_solve_as_each_route_read_alone`).

**What reads a wire by its id beside the solve** (C3's question 24,
decided 2026-12-11: "go ahead for 24 and 26"; built, in active
development, not approved yet) reads it as the section's route's set
does: one function gives each section's wire under its **governing set**
(the first of its own routes' sets) and each jumper's under the set of
the structure at its first wire end (`Line::route_wires`); the readers
take the line with those ids (`Line::reading_wires`, the line itself
where no route takes wires of its own, so every result is as before bit
for bit). The readers: the wind, ice and weight on the wires in the
structure loads and the structures' usage, the jumpers' end loads there,
the reference states' fingerprint, the thermal ratings (sections, the
clearance limits and checks at a temperature, the circuits' currents of
the magnetic field), the bill of materials and its drums and prices (a
route's release its own line; a cost file's wire entry read for the
release where the file names none of its own), the wire clearances (the
rules' wire-type patterns matching the entry's id too), the fields'
cross-sections and the wires of the electric field, the tables, the IFC
export, the drawings' circuit list, the server's packages, the clip-in,
the properties, measurements, curves, sagging tables, wire fits and
bimetallic notes; since 2026-12-30 also the wire tensions, the
[sag to limits](sagtension.md#sag-to-limits-on-the-line), galloping, the
distance between conductors, ice shedding, the engineering impact of a
change, and what is worked out for one section being edited (a tension or
a sag typed in its table, the clip-in, the initial tension). Before, these
took the model's version for the strength, the weight or the diameter,
**not on the safe side** where the route's is weaker, heavier or thicker.
A section on routes of several sets is read under each
where the reader keeps the worst: the structure loads (each other set's
variant, the larger usage kept, as for the parameters), the wire
clearances (each set checked), the fields (each set's variant), the
circuits' thermal currents (the least rating, as for the sections below), the
bimetallic notes (every version) and the thermal ratings of the sections
([below](#the-thermal-rating-under-every-set)).

**Structures** take their type and their strings' insulator assemblies
from the set of the first of their routes (in the line's order) whose
set is not the model's: a structure is one tower, drawn once. A
structure on routes whose sets hold **different versions** of its type or
of an insulator assembly it names is **resolved under each** of those
sets as well (C3's question 26, decided 2026-12-11; built, in active
development, not approved yet; `RouteLibraries::resolved`, made when the
line is resolved): each set's solve takes the structure as its own set
resolves it (strings, attachment points, the wire points hanging from
them), so each set's sections hang from their own version and a section
of several sets is solved under each, the worst kept as above; the
structure loads compute such a structure again under each set's version
(the larger usage kept). A line not resolved reads it under one set and
says so NOT ON THE SAFE SIDE.

**What reads a structure type by its id beside the solve** (C3's question
32; built 2026-12-26, in active development, not approved yet) reads the
version the structure stands as: the one of the set of the first of its
routes that differs from the model (`ohl_loads::route_types`). These
are the usage in every form (allowable loads, members, a detailed
model, a pole, a plugin's check: the plugin is handed the version and its
interface is unchanged), the wind and weight on the structure's own body,
the stiffness at calculation levels 3 and 4, the structures' reference
state, the usage of load scopes, the feet and leg extensions of the
staking, the foundations' bill, the internal clearances, the steel in the
electric field, and what is drawn, clicked and dragged. A line whose
routes hold no structure type of their own is looked at as before, itself,
and every result is the same bit for bit; one release on every route gives
bit for bit what the line gives alone with that release (both tested,
levels 2, 3 and 4).

A structure on routes of **several versions** is checked as each: the
structure loads compute it under each set with that set's version, the
usage of a load scope is worked out again for each, and the larger usage is
kept, named with the routes it is of. A version that gives no usage (no
capacity, no model, or one that does not compute) does not pass by the
other's: it is said, NOT ON THE SAFE SIDE, and the structure is not listed
as fulfilled.

> **NOT ON THE SAFE SIDE** (each said where it happens) — *what is left
> out:*
> (a) a check of the **wires** at calculation level 3 or 4 takes a
> structure on routes of several versions as giving way as **one** of them;
> (b) **OHL-Structure and OHL-Foundations** opened from the line get the
> model's file of the type, with the loads of the structure as it stands;
> (c) a detailed model or a pole kept in a **file of its own** that a
> route's version names is the line's file of that name: routes are pinned to
> wires, structure types and insulator assemblies, not to those files.
> *Why it can be unsafe:* the version left out may give way more (its wires
> hang lower or closer), or be weaker. *What makes it safe:* the routes
> pinned to the model's release of the structure types, or for (a) the
> routes meeting there pinned alike, for (b) the usage in OHL-Design, for
> (c) the model within the type's file, or under a new name.

A **tower shared with another line** is checked as each line has it: [the usage
of a shared tower](scoped-checks.md#the-usage-of-a-shared-tower-on-every-lines-loads).

The bill of materials counts a structure as the version it is drawn with,
each version on a line of its own; a structure on routes of several versions is
counted once and named in red ([Bill of
materials](../user-guide/bom-and-cost.md#structures-on-routes-with-their-own-library-release)).

**Conservative assumption:** the entries a route's release lacks but the
model's files hold stay readable for the route; Update library pins of a
route refuses a kind whose release lacks an entry the route uses, so no
element of the route reads such an entry.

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
> same parameters on the routes that meet (Project › Criteria › Parameters
> per route), or sets admissible for every wire at the junction.

**Where the worst is kept:**

- **Wire clearances** check each such section again under each of its
  other sets, the line's other wires within the rules' reach read as
  targets, solved under the same set; every finding under each set is
  listed (named "under route B's parameters"), the worst governs. The same
  in OHL-Design, on the command line (`ohl line --rules`, `ohl report`) and
  in a network's checks (since 2026-12-24;
  `ohl_clearance::parameter_sets`).

  **Two wires, each under a set of its own** (since 2026-12-25;
  `ohl_clearance::parameter_sets::EachUnder`). A distance between two wires
  depends on where these two hang and on nothing else, and each section hangs
  as it does under one of the sets it takes. So every pair of two sections (or
  jumpers) is checked with the one under set *i* and the other under set *j*,
  for every *i* the one takes and every *j* the other takes: in every weather
  case, at every wind position (the solved ones, the swing between them, the
  steps of a span the swing band does not hold, one wind for both) and in every
  pair of cases. That is all there is: a third wire does not change the
  distance of two, so no combination of the whole line can bring them nearer
  than one of their own pairs does. Two under the same set are in that set's
  run, two as drawn in the first; only the others are added. The rules to the
  ground and to points look at one wire at a time and need no more than each
  set.

  *By hand:* a wire hangs at 20 m under route A's parameters and at 17 m under
  route B's, the one below it at 15 m and at 12 m. Under either set for both
  they are 5 m apart. The upper one under B's and the lower one under A's:
  17 − 15 = 2 m.

  Through a **tower**, one wire moves no other here: the clearance checks
  solve the wires on rigid structures at every calculation level, 3 and 4
  too, and say in each result what that leaves out ([Structure
  flexibility](structure-flexibility.md)). A wire is never paired with itself:
  not one section under two sets, not two spans of one section.

  What a section takes counts the sets of the sections it is solved together
  with, so some of the pairs cannot occur: **conservative**. The findings name
  the set of each of the two wires. Cost: nothing on a line of one set. Else one
  more check between the wires per case; the wires are those of the runs under
  each set (OHL-Design solves the sections concerned and those near them once
  more under each).

  > **NOT ON THE SAFE SIDE** (said in the results where the line has it) —
  > *what is left out:* two sections **solved together** (a common assembly, a
  > spacer, a jumper) with each under a set of its own; *why it can be unsafe:* they, or the jumper between
  > them, then hang otherwise than in either solve, perhaps nearer to each other
  > or to a third wire; *what makes it safe:* the same parameters on the routes that meet. The same
  > holds for another line's wires near, which are taken under their first
  > route's set.
- **Structure loads** (C3's question 10, decided 2026-12-10): for each set
  a section may be under but is not drawn with, the line **preferring**
  that set (`Line::preferring`: every section whose own routes carry it
  under it, every other section under its own routes' set) is computed
  again at the structures where a section so taken otherwise hangs; per
  load case and structure the **larger usage is kept** with its loads,
  and named in the structure's notes (the other's usage said too). A
  load case one set computes and another does not is listed as not
  computed under that set. The same in OHL-Design, on the command line
  (`ohl line --load-cases`, `ohl report`) and on a network's shared towers,
  where each set of each line is a case of its own, every combination of the
  lines' sets taken (at most 64, more is said, **NOT ALL CHECKED**; since
  2026-12-24, `ohl_loads::parameter_sets`). **Conservative assumption:** in the
  preferring line, a section on no route is taken under the preferred set
  as well (only where the usage is larger is it kept).

  **At calculation levels 3 and 4** everything kept of a structure is of the
  set kept: the loads of both solves (rigid and flexible), of every single
  broken wire of each, the points' moves, the solves that failed (since
  2026-12-28; before, the single breaks and the moves shown beside the kept
  loads were those of the other set; no usage was wrong, each being worked out
  before the loads are put together).

  **A jumper's own load** (since 2026-12-28, `ohl_loads::jumper_sets`): what its
  support strings, a post or a point no section ends at take of it, with the
  criteria of the routes of **the sections at its two ends** (the jumper's
  stiffness and exit angle, the estimate or its own pull, the law of an oblique
  wind, the strings' stiffness). Before, the line's own criteria were
  taken whatever the route, too small or too large. With sections on routes of
  different parameters at its two ends, or jumpers hanging on each other across
  such routes, the loads are computed under **each** of the sets and the worse
  is kept and named, as for a section. A jumper that ends on no section takes
  the routes of the structures it ends at. (Conservative assumption: the
  jumper is under one route's criteria as a whole, the worse of them; nobody
  says which one it is built by.) What a jumper puts on a section's clamp is
  solved with the section, under the section's set.

  **A jumper given by its sag** gets its length once, between the spans at its
  ends as they hang at its design temperature: spans of the wire their own
  route holds (since 2027-01-01; before, outside the line's own solve, of the
  model's version of the wire: the jumper a few millimetres to centimetres off,
  either way).

  **The case "Each section's own case"** draws each jumper under the set of the
  section at its first end, as every weather case does (since 2026-12-28;
  before, under the line's own).

  **Where a jumper hangs in the checks** (since 2026-12-29,
  `ohl_loads::jumper_sets::Drawn`; one function for every check and drawing
  outside the line's own solve). Under the set of the section at its first end;
  where no section is there, of the one at its other end, else of the routes of
  the structures it ends at. Of the set come the angle it leaves its clamps at,
  its stiffness, the law of an oblique wind and the strings' stiffness, in still
  air and wind, as the wind falls again and in its second shape. A
  jumper between two routes joins their two sections, and each of these takes
  both sets: the jumper is checked under both, whichever end is its first.
  Before, the clearance checks solved **every** jumper under the line's own
  criteria, whatever its route. The sections were right.

  *Measured* on the invented example line (the jumper at T3, sag 1.5 m; the line's jumpers
  leave their clamps at 30°, the route's at another angle):

  | The route's angle | Case | To the ground: before → now | To a wire below: before → now |
  |---|---|---|---|
  | 90° | still air | 24.62 → 24.24 m | 6.23 → 6.01 m |
  | 90° | 900 Pa from 45° | 25.08 → 24.76 m | 6.59 → 6.37 m |
  | 0° | still air | 24.62 → 24.87 m | 6.23 → 6.36 m |
  | 0° | 900 Pa from 45° | 25.08 → 25.32 m | 6.59 → 6.77 m |

  To a member of the tower (another jumper, 7 m long, 90°, still air): 0.57 → 0.38 m. The
  distances were too large, **not on the safe side**, where the route's jumpers hang lower or
  further out than the line's, and too small where they hang higher.

  **The jumper of a fixed post in the string check** (since 2026-12-29,
  `ohl_loads::post_sets`): its force, and the moment it puts into the clamp, are
  computed under each set of the routes of its two ends. A post whose
  jumpers may be under several sets is checked for every combination of them
  and the largest usage is kept (Conservative assumption: as for a jumper's own load);
  the notes name these posts. At most 64 combinations per post and weather case are taken, those
  with every jumper under one set at a time first; above (seven jumpers between two
  routes at one post) the result says **NOT ALL CHECKED**, **NOT ON THE SAFE SIDE**, and names the
  post: one left out can load it more; safe: the same parameters on the routes
  these jumpers are on. Before, the check took every jumper at a post
  under the line's own parameters, too small (**not on the safe side**: 141 N
  across a post's axis where it is 832 N on an invented line, the jumper leaving
  its ends at 90° on its route, 30° on the line) or too large (553 N where it is
  293 N on another).

  **A hinged post holding nothing** (its wire not strung yet) with more braces
  than hold it: a post or brace without a stiffness of its own takes that of
  its structure's routes (since 2026-12-28; before, the line's). It only shares
  the load between the members, and only where others have a stiffness of
  their own; the sum is the same. **Simplification:** a structure on routes of several sets
  takes the line's own if it is one of them, else the first.

  **Each section under a set of its own** (since 2026-12-25,
  `ohl_loads::each_set`). Where several such sections hang at one structure,
  their loads add up, and each can pull hardest under a different route's
  set. Two sections ending at one tower from either side balance as long as both
  are under one set; with one under each set they do not. So the loads are also
  taken for **every combination** of the sets its sections can be under, and the
  worst is kept and named ("under the line's parameters (S1) and route B's
  parameters (S2)").

  - *Nothing more is solved.* While a case's loads are summed, each contribution
    is also kept by what it comes from: a section (its wires, strings and the
    jumpers' estimated weight on its clamps), a post, a jumper. With \( F_s^{(p)} \)
    the part of section \( s \) under set \( p \), the load at a point under the
    combination \( p_1, p_2, \dots \) is

    \[ F = \sum_s F_s^{(p_s)} \]

    This is exact, not an estimate: the structure stands still at calculation
    level 2, so a section's part depends on its own set only. The parts of a
    solve add up to its load (tested over the example lines to \( 10^{-9} \);
    where they ever did not, nothing is taken apart there and it is said).
  - *Broken wires and local factors* are taken apart too: each broken span is a
    solve of its own under each set, and a structure's local factors do not
    depend on the parameters. A wire broken in every span: the combination is
    formed break by break.
  - *Fewer than there seem.* Sections whose parts are the same under two sets
    count once; the combinations already solved are not checked again.
  - *At most 64* per structure and load case, those with every section under one
    set at a time first. Above it the result says **NOT ALL CHECKED**, with the
    number of combinations: seven sections of two sets make 128. None is left out by
    a shortcut: which one is the worst for a member of the structure cannot be
    told from the loads alone.
  - On a network's shared towers the combinations of each line go into those of
    the lines, 64 in all. **OHL-Structure** gets every set and every combination
    of its structure as a library case of its own, named with it (before, each
    section under its first route's set only, and this was not said).

  > **NOT ON THE SAFE SIDE** (said only where it happens) — *what is left
  > out:* one section under one route's parameters and another under another's
  > at the same time, where the two cannot be taken apart: sections joined by a
  > common assembly or one hanging wire point (not two ending on a point fixed to
  > the structure), a spacer or a jumper that pulls on them; at one structure
  > also those joined by a jumper whose own load it carries, and several such
  > jumpers of one section; every section at
  > **calculation levels 3 and 4**, where each wire moves the structure and with
  > it the others; a structure whose type or insulators are in different versions
  > in the routes' libraries. These take one set at a time, all of them the same.
  > *Why it can be unsafe:* their wires may each pull
  > hardest under a different route's parameters, and their loads on the
  > structure add up; *what makes it safe:* the same parameters on the
  > routes sharing those structures.

- **Electric and magnetic fields: the envelope per span** (C3's question
  18, decided 2026-12-10; `ohl_app::field_envelope`), without a change of
  the field engine (which takes one line's electrical settings for every
  span): the field is computed as before (the line's electrical
  settings, each section's governing set's wires) and **once more per
  set the line's sections take** besides the line's — on the line
  preferring that set (`Line::preferring`: its wires for every section
  whose own routes carry it, its electrical settings for every span), the
  case solved again under it. Then **per span, cut and volume** (and per
  given point) the **largest** of the field as before and under each set
  of the span's own routes is kept (a profile's and a grid's largest
  value, a cut's largest value, a volume's share of its box at or above
  its levels), and the outputs taken under another set are named in the
  results' notes (**conservative**: the field as before is among those
  compared, also where the line's own set is none of the span's routes').
  A line of one set computes exactly as before (nothing more runs). Cost:
  one solve of the case and one field computation more per set.
  Still left out, each said in the results only where it can happen:
  > **NOT ON THE SAFE SIDE** (where the sets' electrical settings differ)
  > — *what is left out:* the field where wires of routes of different
  > electrical settings both reach a span (routes running near each
  > other, shared towers) with each route's wires under its own settings
  > at once — each computation takes one set's for every span; *why it
  > can be unsafe:* the field there adds up from both, each of which may
  > be larger under its own route's settings; *what makes it safe:* the
  > same electrical settings on the routes running near each other.

  > **NOT ON THE SAFE SIDE** (where a section is solved together with a
  > section of another route's set: a shared assembly, a spacer, a
  > jumper) — *what is left out:* its wires under the other set (it is
  > taken under its own routes' sets only); *why it can be unsafe:* they
  > may sag lower or lie otherwise under it; *what makes it safe:* the
  > same parameters on those routes, or the wire clearances, which check
  > such sections under each set.

  Each computation under another set runs exactly the steps (profiles,
  cuts, volumes, points) that gave outputs as before, so each output is
  compared with its own; a step failing under a set leaves that set out,
  said **NOT ON THE SAFE SIDE** in the results (*left out:* every output
  under that set; *why it can be unsafe:* the field may be larger under
  its wires and electrical settings; *what makes it safe:* removing the
  cause the note gives and computing again).
- **The check windows' own settings** (C3's question 14, decided
  2026-12-10): the Clearances and Clearance zones windows take the
  default values' wind step, vertical band and search margin, and the
  zones' width and depth, as the **finest of the sets of the sections
  they check** — the smallest wind step and zone depth, the largest band,
  margin and zone width (**conservative**: more wind positions, more
  points and a wider zone checked) — said in their notes with the set
  giving each.
- **The wire tensions and the sag to limits** (since 2026-12-30; before,
  each section under its first route's set alone, said as not on the safe
  side; `ohl_clearance::tension::worst_of_sets`): a section whose own routes give
  several sets \( P_s \) is solved again under each one it is not drawn with, and checked
  against that set's limits (its version of the wire type has a strength and a
  weight of its own). Per span, weather case and rule the largest share of
  what is allowed is kept, and its set is named in the row:

  \[ u = \max_{p \in P_s} \frac{T^{(p)}}{T_{\text{allowed}}^{(p)}} \]

  *Conservative:* the solve the wires are drawn with is among them. Each set is
  solved only on the part of the line those sections read, the same numbers as on
  the whole line, bit for bit; at calculation levels 3 and 4 on the whole line,
  as each wire of a structure moves the others there. **Sagging to the limits**
  holds a section to the rules under every set at each trial tension, at the one
  stringing it has. A section that only meets one of another route's set (a
  jumper between them) is not taken under that set, as the wire clearances do: it
  would be held to the strength of a wire it does not have.

  > **NOT ON THE SAFE SIDE** (where a section is joined to another one by an
  > assembly, a spacer or a jumper, at calculation
  > levels 3 and 4 also through a structure, and the two can be under different
  > sets) — *what is left out:* the two each under its own route's set at the
  > same time: each solve has both under one; *why it can be unsafe:* what joins
  > them then weighs or moves otherwise and can pull a wire tighter than in any of the
  > solves; *what makes it safe:* the same parameters on the routes that meet.
- **The string check** (since 2026-12-31; before, each section under its first
  route's set alone, said as not on the safe side;
  `ohl_clearance::strings::worst_of_sets`): the strings and posts of a section
  whose own routes give several sets are checked again under each one it is not
  drawn with, against the limits of that set's version of the string where a
  route has one. Of each limit of a string, weather case and rule the worst is
  kept, once, and its set is named. *Conservative:* the solve the wires are drawn
  with is among them.
  - An **assembly that holds two sections** of different sets is taken under
    the sets of both: only one of the two has its strings in its solution.
  - A **fixed post** is loaded again where its wire, or a wire a jumper of it
    hangs from, is under the other set: the jumpers there again in every
    combination of their sets (at most 64, as above), as each of them moves with
    the wire it hangs from. A post reached by none of these wires has its
    combinations already and is not computed twice.

  > **NOT ON THE SAFE SIDE** (where two sections are joined, as for the wire
  > tensions) — *what is left out:* the two each under its own route's set at the
  > same time; *why it can be unsafe:* what joins them then weighs or moves
  > otherwise and can pull a string harder or swing it further than in any of the
  > solves; *what makes it safe:* the same parameters on the routes that meet.
- **The thermal rating** (since 2027-01-01; before, the default values and the
  library sets alone): under each set, the worst kept
  ([below](#the-thermal-rating-under-every-set)).
- **The internal clearances** (since 2027-01-01; before, each section under its
  first route's set alone, said as not on the safe side): under each set, the
  worst kept ([below](#the-internal-clearances-under-every-set)).
- **The vertical and radial clearances, the danger trees, the safety volumes,
  the isoclearance lines and the right of way** (since 2027-01-01; before, each
  section under its first route's set alone, said as not on the safe side, but
  for the isoclearance lines, which did not say it):
  under each set, the worst kept ([below](#the-zones-the-trees-and-the-safety-volumes-under-every-set)).
- **Every other result** (the drawn wires, the tables, the profile; ice shedding,
  galloping, the distance between conductors, the lightning protection, the
  heights of the wires, the departure angles, the wind and weight spans) takes each
  section's governing set's solve. A check says so, **NOT ON THE SAFE SIDE**, with the sections
  it concerns: *what is left out:* the other sets of their routes; *why it
  can be unsafe:* the check can fail under one of them; *what makes it
  safe:* the same parameters on the routes sharing the section.

### The thermal rating under every set

*C3's question 33; the library sets built 2026-12-26, the parameters 2027-01-01;
in active development, not approved yet.*

A section whose own routes give several sets \( P_s \) is rated under **each**
of them (`ohl_thermal::sections::rated_as`): with that set's version of its
wire, with its default emissivity, absorptivity, albedo and roughness (used
where the wire type and the ambient case give none), and, for the clearances,
with the wires solved as that set solves them (the wind law, the stiffness of
the strings, the creep and the calculation options). The worst is kept, and the
row names whose it is:

- per ambient case the **hottest** temperature at the current,
  \( \vartheta = \max_{p \in P_s} \vartheta^{(p)} \), and the **least**
  ampacity at a temperature;
- the **lowest** temperature limited by the clearances,
  \( \vartheta_{\text{limit}} = \min_{p \in P_s} \vartheta_{\text{limit}}^{(p)} \);
- the **least margin** of the clearance at the current.

A way that cannot be rated (a wire type not in the library, a value missing, a
solve that fails) leaves the section **without a result**, with the set and why:
the others' would not hold for it. A section of one set is rated once.

- **Conservative:** the solve the wires are drawn with is among them.
- **Conservative:** the ampacity at the limit is the least of the sets' at the
  section's **lowest** limit. Each has a limit of its own that is higher or the
  same, so none is allowed more than its own rating.
- **Conservative:** the clearance at the current is checked under every set at
  the **hottest** set's temperature. The others are colder at the same current
  and sag less than computed.

> **NOT ON THE SAFE SIDE** (where a section is joined to another one by an
> assembly, a spacer or a jumper, and the two can be under different sets) —
> *what is left out:* the two each under its own route's set at the same time:
> each solve has both under one; *why it can be unsafe:* what joins them then
> weighs or moves otherwise and can let a wire hang lower than in any of the
> solves; *what makes it safe:* the same parameters on the routes that meet.

**Corrected 2027-01-01: every set solved.** Until then the wires were solved
under the first route's set alone for the thermal rating, said as not on the
safe side.

**Corrected 2026-12-31: a route's own values for the thermal rating.** Until
then every section was rated with the **line's** emissivity, absorptivity,
albedo and roughness, also one on a route with values of its own, without a
word; and the thermal rating as the currents of a magnetic field (`ohl
electrical magnetic --thermal`) took the program's values, whatever the line
gives. Only wire types that give no emissivity or absorptivity of their own are
concerned (the roughness: the CIGRE methods, every wire type). **Not on the safe
side** where the route's emissivity is lower or its absorptivity higher than the
line's: rated too high, computed too cold. The other way round the rating was
too low, on the safe side; the magnetic field at that current is then too low,
which is not. How much, for the example's steel-cored wire of 28 mm on a line with the
program's 0.8 and 0.8, by IEEE 738 in the example case *summer noon* (35 °C, 0.6
m/s across the wire, full sun):

| The route's emissivity / absorptivity | Ampacity at 80 °C: with the line's 0.8 / 0.8 | with its own | Rated by the line's | Temperature at 1000 A: with the line's | with its own | Computed by the line's |
|---|---|---|---|---|---|---|
| 0.5 / 0.8 | 840 A | 771 A | 9 % too high | 95 °C | 104 °C | 9 K too cold |
| 0.3 / 0.8 | 840 A | 721 A | 16 % too high | 95 °C | 112 °C | 17 K too cold |
| 0.3 / 0.9 (the worst here) | 840 A | 698 A | 20 % too high | 95 °C | 114 °C | 19 K too cold |
| 0.3 / 0.3 (a bright new wire) | 840 A | 827 A | 2 % too high | 95 °C | 101 °C | 7 K too cold |
| 0.9 / 0.9 (a dark old wire) | 840 A | 842 A | 0.2 % too low | 95 °C | 94 °C | 1 K too hot |
| 0.9 / 0.5 | 840 A | 917 A | 8 % too low | 95 °C | 88 °C | 7 K too hot |

In little wind the surface counts for more: in the case *summer still air* (0.2
m/s at 20° to the wire) 0.3 / 0.9 gives 395 A instead of 611 A at 80 °C, rated 55
% too high by the line's.

A line and a route the other way round (the route with 0.8 and 0.8) have the
same differences in A and K with the other sign. The **temperature** the
clearances allow does not depend on these values; the current at it does, as the
ampacity here. The one type of the shipped wire library that can be rated
(with an AC resistance) gives both values; one of your own without them is
concerned. Ratings of lines whose routes have default values of their own have to
be made again; every other line keeps its results.

**Corrected 2026-12-24.** Until then only OHL-Design checked under each
set. The command line and a network's checks took the first route's set for
the wire clearances and the structure loads, without a word: **not on the
safe side**. On the example line with both routes on every tower, one route
with the cross-flow law for the wind at an angle to a wire and the other with
the projected area, a wind of 1200 Pa from 45° loads a point of tower T2
with 5.3 kN under the first and 7.5 kN under the second; the command line
gave 5.3 kN. Until 2026-12-25 no front end checked two wires each under a set
of its own (said in the results of 2026-12-24 only). Results of lines whose sections are on routes of different
parameters have to be made again there; every other line keeps its results.

### The zones, the trees and the safety volumes under every set

*Built 2027-01-01, in active development, not approved yet
(`ohl_clearance::pass`, `ohl_clearance::zone_run`, `ohl_clearance::positions`).*

These look at one wire at a time, against what does not move: the ground, the
points of a scan, a tree, the edge of the right of way. So how near a wire comes depends on the set
it is under and on nothing else. Write \( P_s \) for the sets the own routes of
section \( s \) give and \( W_p \) for the places of its wire under set \( p \) in every
weather case and wind position, its swing bands among them. The check takes the
**union**

\[ W = \bigcup_{p \in P_s} W_p, \qquad d(x) = \min_{p \in P_s} d(x, W_p) \]

and a point \( x \) is too near if it is for one of them.

- **The union itself, not a hull around it.** Every set's wire is a position of
  its own beside those as drawn, with a swing band of its own (between its
  own blowouts, at its own pressure levels). Nothing is made wider, so no
  point is found that no set's wire comes near; none is missed, as every set's
  positions are there. This is on the safe side: the wires as drawn are among
  them.
- **A point is counted once**, and read once from the scan, however many sets'
  wires it is too near to.
- **Of each span and rule the worst is kept** and named with its set: "high wind,
  300 of 600 Pa from the left, under route B's parameters". Of a tree the
  same: the grow-in and the fall-in each name theirs.
- **Jumpers** hang in every combination of the sets of the sections at their ends,
  as for the [internal clearances](#the-internal-clearances-under-every-set): at most
  64 per weather case of those solved together, said beyond (**NOT ALL CHECKED**).
- **Unbalanced ice** (the danger trees): the span alone under each of its sets.
- **A safety volume** is one mesh around every position of every set.
- **The right of way** (`ohl clearance row`): of each side the largest swing of
  the sets is kept; the set named is that of the side that reaches farther over its
  edge.
- A section or a jumper that cannot be solved under a set is **NOT CHECKED**, with
  the set and why.

*How much it was:* the example line with both routes on every tower, the one
route with the cross-flow law for a wind at an angle and the other with the
projected area and strings a thousand times softer, 900 Pa from 45°. The nearest point of a span
was up to 4.4 m farther away than under the other set (vertical and radial), and a wire swung up
to 3.4 m further out than shown.

> **NOT ON THE SAFE SIDE** (where a section is joined to another one by an
> assembly, a spacer or a jumper, and the two can be under different sets) —
> *what is left out:* the two each under its own route's set at the same time:
> each solve has both under one; *why it can be unsafe:* what joins them then
> weighs or moves otherwise and a wire can hang or swing nearer than in any of the solves;
> *what makes it safe:* the same parameters on the routes that meet.

**Time.** A line of one set is checked as before, with the same results to the last
bit. Each further set costs the solve of its sections, and the check looks at the more
positions.

### The internal clearances under every set

*Built 2027-01-01, in active development, not approved yet
(`ohl_clearance::internal_sets`, `ohl_loads::jumper_ways`).*

A live part is measured to the structure's body, which stands, and to the
grounded fittings on the strings there, which hang with the section each string
holds. Write \( P_s \) for the sets the own routes of section \( s \) give. Then
of each part, weather case and rule the smallest margin is kept over:

- **a conductor, a string's live end or a live shape** of section \( s \): every
  \( p \in P_s \) against the body and the fittings of \( s \) under the same
  \( p \), and against the fittings of every other section \( t \) there under
  every \( q \in P_t \). All pairs \( (s, p), (t, q) \) are taken, without a
  limit; the two are never one section under two sets, which cannot be;
- **a jumper** between sections \( a \) and \( b \): every combination
  \( (p, q) \in P_a \times P_b \), each end at its own section's clamp, with the
  jumper's own values (the stiffness of its strings, its exit angles, the wind
  law) of \( p \) and of \( q \). Two sections of two sets each: 2 with one set for
  all and 2 · 2 with two. Jumpers solved together (one hangs on another, several
  on a post that gives way or a hinged one) take the combinations of all their
  ends.

Each row names the sets of the worst: "under route B's parameters"; for a jumper
each section's and its own; "the fitting under …" where that is another
section's. Nothing is added up from two solves: every state measured is one that
can exist, except that a string shared by two sections is measured with both
whatever they are under (*conservative*).

Of the jumpers solved together at most **64** combinations are taken per weather
case, those with every section under one set first. Where there are more, the
result says **NOT ALL CHECKED, NOT ON THE SAFE SIDE** with the jumpers and the
number. A section or a jumper that cannot be solved under a set is **NOT
CHECKED**, with the set and why.

> **NOT ON THE SAFE SIDE** (each said where it happens):
> - *Left out:* two sections joined by an assembly, a spacer or a jumper that
>   pulls on them, each under its own route's set at the same time in the solve of
>   the **wires**. *Why it can be unsafe:* what joins them then hangs otherwise and
>   can bring a live part nearer to the structure than in any of the solves.
>   *Safe:* the same parameters on the routes that meet.
> - *Left out:* of a structure on routes whose library sets hold several versions
>   of its type, the bodies but the one it is drawn with. *Why it can be unsafe:* a
>   member of another version can lie nearer. *Safe:* one version for these
>   routes, or the check once with each.

**Time.** A line of one set is checked as before. Measured on a synthetic country with invented bodies and volumes (one route: 153 structures, 8 370 parts, one weather case; medians on a busy computer): with one set 1.4 s before and after, with two sets 1.8 s before and 2.3 s after.
