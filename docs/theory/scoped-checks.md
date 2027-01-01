# Checks on a working set: what is pulled in

*Built 2026-11-20 (the country server's phase 10), in active development,
not approved yet.* Implemented in `crates/ohl-scope`; computed by a
network's server (`crates/ohl-server`, `network_scoped.rs`) when a client
asks for a check on a working set
([server mode](../user-guide/server.md#checks-with-their-neighbours-phase-10-in-active-development)).

On a network a user works on a **working set** (a part of one line,
[Working sets](../user-guide/working-set.md)). A check's result can depend
on objects outside it: another line's wires crossing or running beside,
this line's own wires beyond the working set, other lines' sections on a
shared tower, other lines' currents near. Each check declares its
**reach** — the distance within which other objects can change its result
— and the objects within it are **pulled in**: read (as solving each
section alone reads it, never a whole line), solved in the check's case
with their own line's settings and wires, and used. Every result lists
what was pulled in.

Labels as in [Conventions](conventions.md#conservative-assumptions-and-simplifications).

## The rule: never less than on the whole network

A scoped result must be **equal to the same check on the whole network**
(every line solved whole, every wire a target) **or more conservative**.
Where it cannot be, the result says **NOT ON THE SAFE SIDE** and this page
says why. A neighbour that could not be read or solved makes the check
**not all checked** — never a pass on the assumption that nothing is
there.

**Timing never changes a result** (2026-11-25): every section solve of a
scoped check (clearances, fields, loads) has the wire solver's iteration
limit (100) and **no clock** (`ohl_scope::solve_budget`). Before, it had
the solver's 120 s time limit too: under heavy load (load average ~115)
the network's electric field check on an offline file once gave three
spans 0.74–1.45 kV/m where the same check gave 1.16–2.03 kV/m alone — a
neighbour's section most likely stopped on the clock and its wires were
left out (said NOT ALL CHECKED, but a lower value that depended on the
machine's load). A solve that does not converge now fails the same way
every time and is said NOT ALL CHECKED (tested: a neighbour line that
cannot be solved is named NOT ALL CHECKED, never a quietly lower field).
The small sub-models inside a section's solve (a string's or a clamp's
position, of a few elements) keep the solver's own 120 s limit: one
stopping fails its section, said the same way.

Proven on the synthetic country (each route a line of its own, towers
shared by two routes twins, as a network holds them; `crates/ohl-scope`,
`tests.rs`):

| Check | Scoped against the whole network |
|---|---|
| Clearances between wires (other lines, this line), two weather cases (still air, wind), three working sets of the lines with shared towers | the same results to the bit: 22 239 pairs and wires, 2 499 of them below the rules' distances, 1 022 other lines' objects used |
| Loads on shared towers, nine towers, every load case | the same loads to the bit; against the country as one project (a different model: a tower of two routes is solved there with one route's alignment), within 1.7 % of each point's load |
| Magnetic field, lines within 500 m | what the field distance leaves out: at most 0.00019 µT where the largest field is 4.2 µT (NOT ON THE SAFE SIDE, below) |
| Electric field, lines within 500 m solved together (2026-11-24) | every point at least this line alone; the method said (exact for one other line); the wires beyond the field distance NOT ON THE SAFE SIDE (below) |

## The reach of each check

| Check | Reach |
|---|---|
| Clearances between wires (rules to other lines and between this line's wires; crossings among them) | every wire within the largest reach of the wire rules applying to the case |
| Clearances to the ground and to points | the working set's own wires; the ground and the points are not served by a network yet: not checked there, said |
| Distance between conductors (in the span, under unequal wind) | what the working set holds: its sections and every section on its structures |
| Magnetic field | every line with wires within the field distance (500 m, decided 2026-11-16; a setting of the check) |
| Electric field | the same lines as the magnetic field; each profile's system: their wires within the field distance of its middle |
| Structure loads | other lines' sections on the working set's structures: their twins |
| A plugin's check | as its manifest declares (`[reach]`, [Writing plugins](../development/plugins.md#a-checks-reach)); none declared: the working set's whole line and every line within 2 km |

## Clearances between wires

**The reach.** The largest plan reach of the wire rules applying to the
case (`Rule::reach_in_plan`: the rule's largest distance and its search
margin), worked out for every potential a section near the working set
can have and up to the highest wire there can be.

- **Conservative:** the potentials are each phase of each system of every
  line found near (a superset of its sections' own), and the highest wire
  the top of the highest structure near plus 2 m for a bundle — the reach
  is never smaller than the one the sections themselves would give. With
  the lines found in the larger area it is worked out again until it no
  longer grows.

**The candidates.** A span's wire, before it is solved, lies within a
bound of its structures' chord:

\\[ |P - M| \le \tfrac{\ell}{2} + \tfrac{R_A + R_B}{2} \\]

for every point *P* of the wire in plan, *M* the middle of the
structures' chord, ℓ the wire's length and *R* each structure's radius
(its points and wire points from its position, plus its longest string —
how far a wire point can swing). Proof: |P − E_A| + |P − E_B| ≤ ℓ along
the wire between its ends E, so |P − M_E| ≤ ℓ/2 for the ends' middle, and
a projection shortens every distance.

- **Conservative assumption:** no wire is longer than 1.5 times the
  straight line between its ends (a sag of about half the span: no
  overhead line comes near it), ℓ ≤ 1.5 · √((d + R_A + R_B)² + (Δz + H_A +
  H_B)²) with *d* the structures' plan distance, Δz their height
  difference and *H* their heights. Every candidate solved is checked
  against it; a wire outside it makes the result say NOT ON THE SAFE SIDE
  (a wire farther away could have been left out).
- **Conservative assumption:** a structure with a type, before its type is
  read, has its points within 50 m of its position and at most 150 m
  above it (larger than any overhead line structure).

A section is a candidate when one of its spans' bounds comes within the
reach of a checked wire. Each candidate is solved; its wires within the
reach are listed as used, the others as read.

**Routes of different parameters** (since 2026-12-24). A section of the
working set on routes of several [parameter sets](route-parameters.md) is
checked under each: the results under another set follow the others, named
with it. The rules between the line's own wires are also checked with each
wire under a set of its own ([every pair of
sets](route-parameters.md#sections-on-routes-of-different-parameters-the-worst-kept),
since 2026-12-25), the line's sections near the working set among them. On a
shared tower each section also takes a set of its own, in every combination
([structure loads](route-parameters.md#sections-on-routes-of-different-parameters-the-worst-kept),
at most 64 per tower and load case with the other lines', those of one set at a
time first; above, NOT ALL CHECKED with the number).
Another line's section of several sets is taken under its first
route's, **NOT ON THE SAFE SIDE** (*left out:* its other routes' sets; *why it
can be unsafe:* its wire can hang nearer under them; *what makes it safe:*
the same parameters on its routes), said with the sections.

**The same results.** The rules run by one function on the working set's
wires, this line's others and the other lines' (`ohl_scope::clearance::run_rules`),
the wires taken in one order (by line, section, span): a pair's distances,
requirements and counts depend on its two wires only, so every pair within
reach comes out as on the whole network.

- **A jumper that can rest in two shapes without wind** (since 2026-12-17)
  is taken in both, the working set's and the neighbours', as the
  applications' wire clearances take it: the second shape is a wire of its
  own ("jumper:J1, other shape"), two such jumpers are checked in all four
  pairs, and a note names them (a neighbour's only to who may see it). In a
  wind such a jumper is checked blown from its shape of lowest energy
  alone: **NOT ON THE SAFE SIDE**, said with what is left out and what makes
  it safe ([Jumpers](jumpers.md#a-second-shape-in-still-air)). A result of
  an older server, which looked at one shape alone, is still read; it does
  not carry the mark of one that looked at both, so the application says
  what it left out.
- **Conservative:** pairs are looked for from three points of each piece
  of a checked wire; the scoped run looks as far as its reach plus the
  longest piece, so no pair within a rule's distance is missed whatever
  the pieces' length (the whole network's run may look less far).

## Magnetic field

The working set's line is computed as one: its sections and this line's
sections within the field distance, their currents' phases and
directions together, at profiles across the working set's spans. Every
other line with wires within the field distance is computed on its own
(its sections there, its own settings and currents) and its field added at
each point.

- **Conservative:** the other lines' fields are **added by size**. Two
  lines' phase angles to each other are not known to the program, and
  the size of a sum of fields is at most the sum of their sizes (the rms
  of the vector is a norm). The exact treatment: the lines' currents with
  their phase angles to each other, summed as phasors.
- **Not on the safe side (said in every result):** the wires farther than
  the field distance from the working set's wires — of this line and of
  others — are left out (decided 2026-11-16: "fields pulling in lines
  within 500 m"). Their field at the points is not in the result, so the
  real field can be higher (the result says so, with the distance). On the
  synthetic country (lines of 50 to 380 kV, 500 A in every circuit) it
  leaves out at most 0.00019 µT where the largest field is 4.2 µT; a line with
  far larger currents just beyond the distance leaves more out. The
  distance is a setting of the check: larger, less is left out.
- What another line's own run says is missing from its field or too low in it
  (a circuit without a current, a jumper without one, a wire type not in its
  library, strings the wire lifts) is passed on with the line's name (since
  2027-01-01; before, the currents and the strings only).
- A circuit without a current (its system gives none and the check gives
  none) takes 0 A, **NOT ON THE SAFE SIDE**: its field is then missing, so the real field can
  be higher — give the check's current or the systems' operating currents.
- **On an offline working set's file** (2026-11-24): OHL-Design's
  Magnetic field window takes the other lines by this same selection and
  computes them by the same code (`ohl_scope::fields::other_lines` on the
  file, through `ohl_server::offline_checks::field_neighbours`), measured
  from the wires of the sections whose spans it computes, and adds their
  field by size at its own outputs — profiles, given points and cuts (the
  same sums as here, to the bit, tested). Its own line is the file's line
  as the window computes it (the working set and the read-only parts
  around it): more of this line than the network's sections within the
  field distance, never less. The volumes' surfaces stay this line's
  field alone (NOT ALL CHECKED, said); a given point far from the spans computed may lie nearer another line than the distance (NOT ON THE SAFE SIDE, said: that line's field is missing there, so the real field at the point can be higher; compute a span near the point too, else check the point by hand).

## Electric field

*Built 2026-11-24, in active development, not approved yet* (ROADMAP
O17; `ohl_scope::electric`, the check `electric` of `ohl network
check-offline` and the server's `electric_field` check).

The lines are taken as for the magnetic field (every section, of this
line or another, whose spans can come within the field distance of the
working set's wires; `ohl_scope::fields::near_sections`, the same
selection). Unlike the magnetic field they are **solved together**: one
system of charges over every line's wires and earth wires — a
neighbour's conductors change this line's charges and its earth wires
screen, so fields computed apart and added by size are not a proven
bound for the electric field. The method, its derivation and its sources:
[Electric field › Other lines: solved together](electric-field.md#other-lines-solved-together).

- This line's own field at profiles across the working set's spans (1 m
  above the ground, ±50 m every 5 m by default), in its own model with
  the ground plane under each point; then, when another line is near, the
  lines together at the same points. At every point **the larger** of the
  two (conservative against either model alone).
- **The unknown phase angles** between the lines: the worst over them —
  **exact for one other line** (two parts: in closed form), **an upper
  bound for more** (each pair's cross term at its largest: conservative).
  Every result says which (`method`) and what the system took in
  (`taken_in`: this line's sections, each other line's).
- **Not on the safe side (said in every result):** the wires farther than
  the field distance from the working set's wires, and in each profile's
  system those farther than it from the profile's middle, are left out:
  their field is not in the result, so the real field can be higher; a
  larger field distance (a setting of the check) takes them in. The
  electric field of a line falls off far faster than its magnetic
  field (its charges and their images form dipoles with the earth).
- Every line's phases at their systems' voltages — the highest operating
  voltage where the line gives one, else the nominal (NOT ON THE SAFE
  SIDE, said with the circuits: the field falls with the voltage; give
  the highest operating voltage with the system). DC poles left out
  (said).
- A profile whose system cannot be solved (a wire at or below the ground
  in it) is this line alone there and the result **not all checked**.
- Measured on the synthetic country (300 pylons, lines of 50 to 380 kV,
  a working set of four sections with one other line near, a heavily
  shared machine): 0.4–7.2 s for one to three profiles, 586–1 068 pieces
  per system.
- **On an offline working set's file** (2026-11-24): OHL-Design's
  Electric field window takes the other lines by this same selection and
  solves them by the same code (`ohl_scope::electric::joint_lines` and
  `joint_at` on the file, through
  `ohl_server::offline_checks::electric_neighbours`), measured from the
  wires of the sections whose spans it computes, at its own profile
  points and given points; its own value at each point stays where it is
  larger. The cuts and the volumes' surfaces stay this line's field alone
  (NOT ALL CHECKED, said); a given point far from the spans computed may lie nearer another line than the distance (NOT ON THE SAFE SIDE, said: that line's field is missing there, so the real field at the point can be higher; compute a span near the point too, else check the point by hand).

## A field against its limit

Since 2026-12-31 (built, in active development, not approved yet) a limit given to
the magnetic or the electric field check is judged as in the field windows
(`ohl_electrical::limit`), on the network and on an offline file alike:

- **Larger than the limit is over it, exactly at it holds**; the value as
  computed decides. Before, a value exactly at the limit counted as over.
- The notes say how many of the spans are over it, which, and by how much.
  The number of results over the limit counts points of the profiles.
- OHL-Design's field windows solve the wires themselves: on the same file their
  largest value differs from the check's by a few millionths (synthetic
  country). A limit that close to the value is judged by each on its own value:
  it can hold in the one and be over in the other.
- **NOT ON THE SAFE SIDE, said with every limit:** a span is compared only at
  the points of its one profile. Elsewhere in the span the field can be larger.
  Safe: profiles, cuts and points at other places too (the field windows, `ohl
  electrical`), a smaller step, and a margin on the limit.
- **NOT ALL CHECKED** where a wire has no solution: its field is missing, so
  what is within the limit may be over it.

## Loads on shared towers

A tower carrying wires of several lines is, on a network, one structure in
each line's model: **twins** — of the same type, within 0.5 m in plan (the
network's import lists them so). Each line's sections hang on its own
twin's points.

- Under **each line's load cases** (its own library's, else the shipped
  defaults) every line's sections on the tower are solved in that case,
  each with its own line's settings and wires, and the loads at its twin's
  points taken. **The worst kept**: per point and component the largest
  factored load by size, with the line and case giving it.
- **Routes of different parameters** (since 2026-12-24): a line whose sections
  on the tower are on routes of several [parameter
  sets](route-parameters.md) gives its loads under each, a case of its own
  named with the set; every combination of the lines' sets is taken, at most
  64 (more: **NOT ALL CHECKED**, said).
- At a point holding one line's sections: that line's load there. At a
  point holding none: the case's line's own twin's (its strings only). The
  wind on the body: the case's line's, once.
- **Conservative:** at a point holding several lines' sections their loads
  are added, each line's strings there counted again (more load, said).
  The exact treatment: one model of the tower holding every line's
  strings.
- **Conservative:** the other lines' sections are solved in every case
  the case's line's twin takes, their own lines' structure groups set
  aside (the tower is the case's line's).
- **Not on the safe side (said with the tower):** the loads are solved
  rigid (calculation level 2). A line set to level 3 or 4 takes the larger
  of the rigid and the flexible solve's loads in its own checks; here the
  flexible solve is not made.
- **Not on the safe side (said with the tower, its line and the jumper,
  since 2026-12-30):** a jumper's own pull where a line's loads take the
  estimate, its size the largest over the cases computed; and a pull in the
  loads that no wire holds, mostly a length typed wrong. In the words of the
  line's own loads ([jumpers](jumpers.md)). What makes it safe: *The jumper's
  own pull* in that line's calculation options, or the jumper's right length.
  A string several jumpers of a line hang on is in the loads once, as there.
- **On an offline working set's file** (2026-11-24): OHL-Design's
  Structure loads window runs this same computation on the file
  (`ohl_server::offline_checks::shared_tower_loads`, the network's check
  without its report) for the shared towers of the working set among the
  structures it computes — the same loads, to the bit (tested). A shared
  tower outside the working set (read-only in the file) is **not
  checked** there with its other lines (NOT ALL CHECKED, said).

### The usage of a shared tower on every line's loads

*Built 2026-11-25, in active development, not approved yet.* Each case of
a shared tower above — line \( x \)'s case, every line's loads on it as
added there — is made **one load case of the working set's structure**
(`ohl_scope::loads::combine`): at each point the loads the tower's loads
add (every line's with sections there, else line \( x \)'s own), moved
onto the structure (the same type: the same points), the case's factors,
strength factor and weather line \( x \)'s, every line's missing wires
there kept (the check then incomplete, never a pass). That case is
checked by **the same structure check as the line's own loads**
(`ohl_loads::capacity`, `ohl_scope::loads::tower_usage`): allowable
spans, allowable loads, the finite-element model, the pole, the type's
and member sections' libraries of the working set's line (and of another line
that holds another version of the type, below), its structure
groups set aside (the cases are those the loads took).

- **The result per member is the larger of the line's own loads and
  every line's**: OHL-Design's Usage view lists the cases of every line's
  loads beside the line's own, and a structure's governing usage is the
  largest over all of them — the largest member usage of either, so per
  member the larger of the two (the largest of maxima is the maximum of
  the larger ones).
- **A broken wire in every span**: each line's sections are solved with
  it (the case taken whole), each break its own load. The
  finite-element and pole checks take **every combination of one break
  per line** as a variant of its own, the worst kept (a member force
  \( a\,T + b\,L + c\,V \) combines the components, so an envelope is
  not a bound for it). The allowable loads take those
  variants and the lines' envelopes added: per component
  \( \max_{\text{combinations}}|\sum_m v_m| \le \sum_m \max|v_m| \)
  — **conservative**, but an uplift smaller than another break's load down
  is in the variants only. More than 256 combinations: the first 256,
  **NOT ALL CHECKED** (said with why: a combination left out can load a
  member more, or pull a point up more).
- **Allowable spans (Method 1)**: computed with the working set's line's
  conductor positions — at a point shared with another line its vertical
  load is the sum over the lines there over this line's weight per metre:
  a larger weight span, **conservative**. The other lines' own positions
  are not in this line's spans (their wires' spans are their own lines'),
  checked by allowable spans in their lines.
- **Each line's own version of the type** (built 2026-12-26, in active
  development, not approved yet): twins are found by the type's name, and a
  line, or a route pinned to a release of its own, may hold another version
  under it. Where another line's twin is not known to stand as this line's
  tower does (the type's values, the files beside it that a check may read, the
  extension and the legs all the same), the tower is checked **again as that
  line has it**, under the same loads. **The larger usage is kept**, the other
  named, as on [routes of several
  versions](route-parameters.md#library-sets-per-route). One version in every
  line: nothing is computed again and the results are the same bit for bit.
- **NOT ON THE SAFE SIDE** where one of the versions gives no usage (no
  capacity, no model, or one that does not compute): it may be weaker than the
  one the usage is of. What makes it safe: the lines pinned to one release of
  the structure types, or that release with a capacity, a model or a pole.
- **NOT ALL CHECKED** where another line's version is not read: an offline
  working set's file holds no other line's structure types. The export writes
  what tells their versions apart, so a tower standing as one version in both
  lines is not said; a different version, one its user may not read, or an
  export of before 2026-12-26 is. What makes it safe: the check on the
  network's server, or one release in both lines.
- **Not one tower** (NOT ON THE SAFE SIDE, said): twins of which one has an attachment
  point the other has not, or one standing more than 0.10 m elsewhere in the
  twin's own axes, cannot be the same tower. The loads are added at the points
  of one name, so the loads and the usage can be wrong either way. What makes
  it safe: one type, extension and legs in both lines, or two towers apart.
- **NOT ALL CHECKED** for twins turned more than 0.5° apart (said, with
  the angle): each line's loads are in its own twin's axes and at its
  points by label, added as if the axes were one; with the twins turned
  apart a label can name another place and a component another
  direction, so the loads (the Shared towers view's too) and their usage
  can be wrong either way. What makes it safe: one orientation for the
  tower in every line (one tower).
- **The network's server** reads the working set's line's libraries of
  structures, poles, models, loads, bolts and sections (the shipped ones
  where it has none), laid out as OHL-Design keeps them, and **runs no
  member-check plugin**: a library naming one is refused there (NOT ALL
  CHECKED, said: its usage is checked in OHL-Design, whose window takes
  the plugin). The check on an offline file (`check_offline`, the
  command line) takes the file's libraries and its user's plugins.
- **NOT ON THE SAFE SIDE** in the window with **Use local conditions**
  ticked (said): every line's loads are without the local conditions
  while the line's own take them; what makes it safe: the larger of the
  two usages is kept (a tower governed by its own loads), else untick it.
- The rigid solve (above) is said NOT ON THE SAFE SIDE with the tower as
  before; the usage on every line's loads takes those loads.

## Neighbours a user may not see

The server computes every check with every neighbour, those its user may
not see too (decided 2026-11-16), so the numbers are those of the whole
network. Its report says only what the rights allow: a neighbour the user
may not see is never named nor placed — "a hidden object of another line
is within 3.41 m", "check result limited by an object you may not see" on
the user's own span, without the point on it — and is counted in what was
pulled in. Its texts naming one, or a circuit, system or wire type that
only wires they may not see carry, are replaced; what could not be read or
solved of such neighbours is counted ("3 parts of neighbours you may not
see could not be read or solved"), and the result stays NOT ALL CHECKED.
A change of a neighbour
makes the result stale; the notice names it only when the user may see
it.

## Results out of date

Each result is watched: the working set's objects, the neighbours it read,
the tiles its reach covers, the lines it read. The first change touching
any of them tells its user once that the result is stale; OHL-Design
marks the working set's routes out of date in its replica, as a shared
tower's move marks them ([Shared towers](../user-guide/shared-towers.md)).

## A check run on the replica alone

A check run in OHL-Design on a working set's replica (without asking the
network) reads what the replica holds. Where its reach needs more — the
wire rules, the structure loads, a plugin's check without a reach of 0 —
its result starts with **NOT ALL CHECKED** and says what was not pulled
in.

## One model of many routes

*Built 2026-12-31, in active development (not approved yet).*

A network can hold its routes as lines of their own or as one model. In one
model the same rule holds: a check of a route reads every wire within its reach,
whichever route it is on, and says so.

- **Shared towers.** A tower on several routes is one structure there, not
  twins. A section that ends on it is on both routes, so a route's working set
  holds every section of its towers, and their loads are complete. A check of
  loads that names no tower takes every tower on several routes and every one
  with a twin.
- **What the server checks on.** The part of the line in the area the check may read
  (its reach and the spans' largest margins around the working set, at most
  10 km), with everything that solving a section there reads: the same as the
  parts taken from the whole line.
- **Proof.** On the synthetic country as one model, clearances, loads and the
  magnetic field of a route are the same, to the bit, from that part and from
  the whole line; a user who may see that route alone gets the results, the
  violations and the lowest distance of who sees everything
  (`a_route_of_one_model_is_checked_with_the_routes_near`).

## Working on chosen routes on the desktop

*O17, Versions per route, phase W; decided 2026-12-10 (questions 17 and
18 as recommended); built, in active development, not approved yet.*
OHL-Design's **Versions › Working on…** ([user guide](../user-guide/working-on.md))
keeps the lists and the calculations to the routes picked. A route is
not a boundary of what a wire comes near: two routes of one line run side
by side, cross, or meet at a junction tower. So the same rule as on the
network holds: **never less than the same check on the whole line**.

### What the views calculate with routes ticked

*Decided and built 2026-12-16, in active development, not approved yet
(`crates/ohl-app/src/worked_part.rs`).* The weather cases drawn are solved
on a **part of the line**, and what is shown of it equals the whole line's
solution **to the bit**. The part is made in two steps:

1. **The sections answered for**: those of the routes ticked and every
   section at an end of their jumpers, closed under what makes the solution
   of one section depend on that of another:
   - a string assembly two sections share;
   - a spacer between them;
   - a jumper whose own pull is put on its clamps: with the jumper pull
     option (the line's or any route's), on a tap, or cut to a length (it
     may be taut) — its sections together; and once such a jumper is
     reached and any jumper may be taut, every section a pulling jumper
     ends on, because the passes that settle the pulls stop together.
   - a jumper between two towers (since 2026-12-22): its load on a clamp
     depends on where its other end is.
2. **What solving them reads**: the structures, the other sections and
   jumpers at them, the alignments near
   (`ohl_line::part::solve_reads`, the rule of the
   network's checks and of the [parameters per
   route](../user-guide/route-parameters.md)). These sections are solved
   along, but not all *they* read is there: their results may differ from
   the whole line's, so they are **neither shown nor handed out**.

Where that cannot be told (a section of the part that lies on no alignment
of it, a jumper at a section answered for that the part does not hold), the
whole line is solved. A jumper that pulls settles from the last pulls: when
the part changes, such a part is solved from the start, as a line just
opened is; an edit that leaves the part as it is brings it up to date from
the last pulls, as on the whole line.

**A partial solution cannot be taken for the line's.** A case solved on a
part is not marked solved: whatever needs a weather case of the line finds
it missing and solves the whole line first, as it did for a case not looked
at yet. The sections not answered for are absent from it — not zero, not a
last value. Their drawing is made from the stringing data: a parabola of
catenary constant *H*/*w*, the constant given, or ℓ²/(8 · sag), between the
wire points, at the stringing temperature and without the jumpers' loads;
else a straight line. **It is a picture only** (it can be metres off the
wire in a hot or icy case): no check, table, report, sheet, export or
plugin is given it, and no distance is measured to it.

Tested bit for bit against the whole line: the example line with its
routes apart and at their junction, a jumper between two routes, a spacer
between two routes, jumpers that pull and one cut short, parameters per
route, structures moved by a reference state, each route of a synthetic
country, edits of a route's own, another's and a shared tower, their undo,
and changes of the routes ticked.

### What the views calculate on a large line

*Decided and built 2026-12-22, in active development, not approved yet
(`crates/ohl-app/src/view_solves.rs`;
[user guide](../user-guide/working-on.md#on-a-large-line-where-you-look)).*
With more than 2 000 sections worked on, the sections answered for are not
every section of the routes ticked but those the views show, with every
section at an end of their jumpers, closed by the same rule (1 above). What
solving them reads is the same (2 above), so **a section solved for a view is
the whole line's, to the bit**; where the closure reaches the whole network
(the option *the jumpers' own pull*, on a network joined by jumpers), the
whole network is solved. The sections solved before are taken over as they
are, only the new ones are solved (with jumpers that pull, from the start:
[above](#what-the-views-calculate-with-routes-ticked)).

The weather cases displayed take the structures as rigid at every
calculation level (the levels 3 and 4 act in *Each section's own case*, the
reference state and the structure loads, which solve the whole line), so the
level does not enlarge the closure; a reference state in use moves the
attachments, which the part holds.

Such a case is never the line's: it is not marked solved, and the rules above
for a partial solution hold for it word for word.

### What the checks read

- **Wire clearances.** The routes' sections and jumpers are checked. The
  other routes' sections are **read as targets** when a bound of one of
  their spans comes within the reach of a checked span's bound: every
  point of a wire lies within its margin of its chord's midpoint
  ([the bound](#clearances-between-wires): ℓ/2 for a wire of length
  ℓ ≤ 1.5 × its ends' distance, plus the structures' radii), so two
  wires can come within the reach *r* only if their chords come within
  *r* + both margins; *r* is the largest reach in plan of the rules
  between this line's wires, for every voltage of the line and the
  highest wire there can be, and twice 2 m are added for the subconductors
  of bundles. A jumper has a bound of its own, made as a span's from the
  structures it hangs at (tapped on a span: from where that span's wire can
  be). The sections at both ends of a jumper checked or read are
  solved with it (a jumper is solved from its sections). The targets are
  solved with the checked sections in one solve, as on the whole line;
  every rule is then run on all of them and a result is kept when one of
  its wires is checked. A pair is measured on its two wires only, so the
  results kept are those of the whole line for the checked wires, **to
  the bit** (tested on the example line and on the synthetic country).
  **Assumed (conservative):** a wire is at most 1.5 times as long as the
  straight line between its ends, as for the network's checks; a section
  read too many makes the run longer, never a result smaller.
- **Structure loads.** At calculation level 2 the structures are rigid:
  a section's tension and shape depend only on its own spans, wires and
  structures' points, so the loads at a structure are the sums of the
  sections and jumpers at it. The part solved holds **every section with
  a point on a structure worked on, of every route** — a tower shared
  with a route not worked on carries that route's wires (decision 18) —
  and what solving each of them reads (its other structures, the
  sections and jumpers at those, its spacers' sections, the alignments
  within 500 m): each solves as on the whole line, and the loads of the
  structures worked on equal the whole line's, to the bit (tested). The
  other routes' sections are solved again here (the desktop keeps no
  loads of them to read). **At levels 3 and 4** the structures are
  flexible: a section's ends move with its towers, which move under every
  section on them, so every section of the line is coupled to the next
  through the towers they share; no part short of the whole line gives
  the same loads, and the whole line is solved (said with the results).
- **Fields.** The magnetic and electric fields at the routes' spans are
  computed from every wire of the line within the distance modelled
  (*4 Model*), the other routes' too: a circuit's field over its whole
  length, as without a choice. Beyond the distance modelled: as without a
  choice (said there).
- **Ground, points and vegetation.** A clearance to the ground or to
  LiDAR points needs no other wire: the routes' sections only.
- **The other checks**: [below](#checks-run-on-the-routes-worked-on).

The choice is said first with every result ("Working on route A: …"),
with what was read from the other routes.

### Checks run on the routes worked on

*Decided and built 2026-12-17, in active development, not approved yet
(`crates/ohl-app/src/run_on.rs`).* With routes ticked, a check's untouched
scope takes the sections *C* of those routes, and whatever else is ticked.
Three sets follow:

- **checked**, *C*: their rows are in the result;
- **targets**, *T*: the sections the check compares or combines those of *C*
  with. They are solved, and a distance between one of *C* and one of *T* is in
  the result; one between two of *T* is not;
- **read**: what solving *C* ∪ *T* needs besides, on the
  [part of the line](#what-the-views-calculate-with-routes-ticked) that gives
  the whole line's solution to the bit. Neither shown nor reported.

| Check | Targets *T* | Why no other section can change a row of *C* |
|---|---|---|
| Wire tensions, vegetation, as-built wires, thermal rating, stringing charts, line summary, heights | none | a row is computed from one section's solution (and the ground or the points) |
| Safety volumes | none | a volume is the space around the spans it is asked for: with routes worked on those of *C*, also where the circuit runs on to another route (the same volume, to the bit, as with those spans ticked on the whole line) |
| Galloping, ice shedding | the sections with a point on a structure of *C* | the pairs are formed between the wires of a structure's spans: a wire not held at a structure of *C* is in no pair with one of *C* |
| Strings and posts | the same | a string's or post's load is the sum over the wires held by it |
| Internal clearances | the same, with the jumpers there | the wires, strings and jumpers measured to a structure's body are those at it |
| Distance between conductors (also under unequal wind) | the same; with nearby conductors, also every section that can come within the reach *r* | a pair farther apart than *r* in every position is not listed on the whole line either |

**The reach *r*** is the largest distance the check looks at (the window's *Max
distance*). A section is a target when a chord of one of its spans comes
within *r* + *m*ₐ + *m*ᵦ of a checked one, *m* the margin within which every
point of a wire lies of its chord however it swings and sags ([the
bound](#clearances-between-wires)), plus twice 2 m for the subconductors of
bundles. **Assumed (conservative):** a wire at most 1.5 times as long as the
straight line between its ends. After the solve each wire is compared with its
bound; one outside it makes the result **NOT ON THE SAFE SIDE**, with the
section and what to do: a wire of another route farther off may then have been
left out, and a distance could be smaller than shown; checking the whole line
leaves nothing out.

**The wires' voltages.** A section may take its system and phase from another
section of its conductor path. Solved without that one it would be read as
earthed, and a smaller distance asked of it. The part's systems and phases are
therefore compared with the whole line's; where one differs the whole conductor
path is added to the part, and where that does not do it the whole line is
solved.

**Flexible structures** (calculation levels 3 and 4) couple all sections: the
whole line is solved and the rows of *C* are kept.

**`ohl line --clearance-route`** (and `--clearance-alignment`; 2026-12-30, in
active development, not approved yet) solves its *C* and *T* on the same part
of the line, by the same code (`crates/ohl-scope/src/part.rs`, `near.rs`); the
wires, their systems, phases and voltages are read from the whole line. A rule
between the wires of one line compares the wires of *C* with each other and
with those of *T*; every other rule takes the wires of *C* alone. Under each
other [parameter set](route-parameters.md) of the sections of *C* and *T* the
part is solved again. A section of *T* that does not solve is **NOT CHECKED**,
by name, and a wire outside its bound is said as above. Tested: the rows are
those of the run on the whole line in which a wire of *C* takes part, to the
byte.

Tested bit for bit: every check's rows with each route of three lines worked on
— three routes, two of them 14 m beside each other, a synthetic country of
routes sharing towers with jumpers at every strain tower, the example line with
points — are those of the whole line's run, none missing, the smallest distance
to a parallel route not worked on among them; with every route ticked, or Whole
line, the result is the run's without a choice.
