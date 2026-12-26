# Structure flexibility in the line solve (calculation levels 3 and 4)

*Partly built, in active development (not approved yet; plan approved
2026-11-15).* Built: the condensation of a structure to its
attachment points (`ohl_structures_fe::condense`), of a pole
(`condense_pole`), of a placed structure in the line's axes (`ohl-loads`,
`flexibility`); on the wire side a section solved with its structure
points moved and its stiffness at those points
(`ohl_wirefe::Model::support_stiffness`,
`ohl_line::solve::Coupling::moved`, `SupportStiffness`); **the interface
loop with calculation level 3** (`ohl_line::solve::flexible`); the
structure loads and usage at level 3 (phase 4); and **the line's setting**
(phase 5, 2026-11-16): Project › Criteria › Calculation options' *Structures
in the wire solve* — rigid (default), linear stiffness (level 3), full
structures (level 4) — line file `solver.structures`, the command line's
`--structures-as`, taken by the wire tensions, the string checks, the
structure loads and the loads sent to OHL-Structure
([Checks at level 3](#checks-at-level-3)); and **calculation level 4**
(phase 6, 2026-11-16, [below](#level-4-the-structures-in-full)): each
flexible structure solved in full in every pass of the same loop, from
level 3's solution. **Not built yet:** the clearances, internal
clearances and the other checks taking the level (they stay rigid and say
so). The views, the tables and every file written are the rigid solve's
(calculation level 2), as [Finite-element wire systems](wirefe.md) says.

## Two kinds of level

Two different things are called a *level*; this page always says which.

- **Calculation level** — how a line and its structures are computed
  together: **1** ruling span on rigid structures; **2** wire finite
  elements on rigid structures (today); **3** wire finite elements with a
  linear stiffness of each structure at its attachment points; **4** wire
  finite elements with the structures' full, non-linear models solved
  together with them.
- **Detail level** of a structure — how much its file describes: 1 stick
  figure, 2 outline, 3 full design, 4 full design with joint details.

Only a structure whose file gives a computable model can be flexible:
detail level 3 or 4 (its members), a separate model file (`.ohlfe`), or a
pole with an elasticity. **Every other structure stays rigid** at
calculation levels 3 and 4, and the results say which and why (below).

## Rigid, level 3, level 4

**Rigid (levels 1 and 2).** Every structure point is a fixed node of the
wire model: strings swing, clamps move, spans take unequal tensions — the
points the strings hang from never move, whatever the wires pull. The
structures are analysed afterwards under the forces of that solve; their
deflection never goes back to the wires. Sections hanging on one tower do
not feel each other through it.

**Level 3 — linear structure stiffness.** Each flexible structure is
represented at its attachment points by a matrix: how far each point moves
in each of three directions under a unit force at any point in any
direction — including how a pull at one phase moves another phase's point
(a tower is one body). The matrix is condensed once from the structure's
model at a reference state (below) and does not change with the load:
members going slack and P-Delta growing with the load are fixed at that
state.

**Level 4 — full structures.** The structures' own non-linear solves
(P-Delta at the actual loads, tension-only members and slack guys as each
case has them, the structure's own wind and ice) take part in every pass
of the iteration below; the matrix of level 3 is replaced by each
structure's tangent at its current state. *(Built 2026-11-16:
[Level 4](#level-4-the-structures-in-full).)*

## The interface loop

Wires and structures are **not** merged into one finite-element model:
each section and each structure keeps its own solver, its exit clauses and
its error reports; sections stay parallel and memoised; one failing
structure does not fail the line. They meet only at the attachment points.
*(Built: `ohl_line::solve::flexible::solve_line_coupled`, level 3 by
`solve_line_flexible`; the whole line coupled at once, decided 2026-11-15.)*

The unknowns are the displacements **u** of the attachment points of the
flexible structures (three each, line axes, measured from the structures
as strung); rigid is u = 0.

1. **Pass 0 is the rigid solve**: every section solved with u = 0 — the
   whole line as always, shared assemblies, spacers and the jumpers' pull
   included, bit for bit the rigid solve (tested) — gives the forces
   **F** the wires put on each attachment point (the whole bundle's,
   unfactored) and each section's stiffness there (below), summed per
   point into \\( \mathbf K_w \\). Every result therefore shows its change
   against rigid at no extra cost.
2. **The structures answer**: level 3,
   \\( \mathbf u_s = \mathbf C\,(\mathbf F - \mathbf F_{ref}) \\) with C a
   structure's flexibility at its points (one matrix per structure, its
   points fully coupled) and \\( \mathbf F_{ref} \\) the wires' forces at
   the stringing state (below); level 4, the structure's non-linear solve
   under F less its solve under \\( \mathbf F_{ref} \\), C its tangent at
   that solution ([Level 4](#level-4-the-structures-in-full)).
3. **Mismatch** \\( \mathbf r = \mathbf u - \mathbf u_s \\).
4. **Converged** when, at every point, the mismatch is at most
   **0.1 mm** and the force changed by at most **1 N** (or 10⁻⁶ of the
   force, the larger) since the last accepted pass. In pass 0, which has
   no last pass, the force test takes \\( \mathbf K_w \mathbf r \\), the
   change a move by the mismatch would make: a case whose structures would
   move less than 0.1 mm is answered by the rigid solve itself.
5. **Newton step** on all attachment displacements of the line at once,
   from \\( \mathbf r(\mathbf u) = \mathbf u - \mathbf C\,(\mathbf F(\mathbf u) - \mathbf F_{ref}) \\)
   and \\( \partial\mathbf F/\partial\mathbf u = -\mathbf K_w \\):
   \\[ (\mathbf I + \mathbf C\,\mathbf K_w)\,\Delta\mathbf u = -\mathbf r \\]
   — the flexibility form, which needs no inverse of C (equivalently
   \\( (\mathbf K_s + \mathbf K_w)\,\Delta\mathbf u = -\mathbf K_s\,\mathbf r \\)
   with \\( \mathbf K_s = \mathbf C^{-1} \\) where C has an inverse; it does
   not when two points cannot move apart, below). 3 × (flexible points)
   unknowns, C K_w formed structure by structure (C is block diagonal),
   solved by Gaussian elimination with partial pivoting within the
   system's band (the points ordered by structure along the line; a
   section couples only the structures it passes), a dense LU when the
   band is wide.
6. **Line search**: a pass whose largest mismatch grew is solved again with
   half the step, at most three times; then the step is taken anyway. A
   pass in which a section that solved rigid did not solve with its
   points moved is taken by half again in the same way (2026-12-05: the
   same converged state, reached in shorter steps; said in the notes).
7. **Move the attachment points** to u + Δu, solve the line again (the
   sections in parallel), back to 2.

Only the forces must be exact; \\( \mathbf K_w \\) may be approximate — it
then costs passes, never accuracy (the hand cases below converge
quadratically: the mismatch 30 mm, 0.1 mm, 10⁻⁹ m).

**Exit clauses** (each said when it stops a case): 20 passes at most (line
solves, halved steps included; level 3 converges in 1–6 in the cases
below); a time limit of 10 minutes per case, checked before each pass with
the last pass's time (a guard far above any real case); the budget's
cancel token; each section's own budget. **A case that does not converge
fails** (decided 2026-11-15) — never the last pass returned as if converged
— naming the worst point, its direction in the structure's axes and the
trend: "not converged in 8 passes; mismatch still … mm at T2 W1
(vertical), decreasing …× a pass". A section that solved rigid but not
with its points moved, after its three halvings, fails the case too,
naming it. The rigid solve is
kept with the failure and said rigid. After pass 0 the time is
estimated as pass 0's time × 4 (level 3 expects 2–5 passes); the result
gives the estimate, the measured time and each pass's time.

**About a local origin.** A line in projected coordinates of millions of
metres is solved about a local origin in every pass, pass 0 included —
the wire solver itself takes whole kilometres off a model far from the
origin and adds them back to its results
([Finite-element wire systems](wirefe.md), 2026-11-16) — so the rigid
solve and every pass round alike and pass 0 stays the rigid solve bit
for bit. Before, in such coordinates some sections' Newton iterations
stalled at a force noise of about 10⁻³ N with their points moved (found on
a real line) and the rigid solve itself stopped up to 100 N out of
balance with stiff strings. Tested: the same line near and far from the
origin gives the same results, rigid and flexible, to 10⁻⁸ m and 10⁻⁶ N.

**The reference forces** \\( \mathbf F_{ref} \\): each section in still air
at its stringing temperature, the whole line solved as in any case (one
solve per distinct stringing temperature, each section's forces from the
solve at its own) — the state the structures are drawn in (geometry as
strung). A case equal to it gives u = 0 exactly (tested: one pass, the
sections the rigid solve's bit for bit). A section in a final condition
(after creep or after load) is solved in that condition here too, as in
every case.

**Results** per case: per point of a flexible structure its displacement
(line axes and the structure's: right, ahead, up) and the wires' force on
it rigid and flexible; per span the horizontal tension, the sag and the
lowest point's height, rigid and flexible; each pass's mismatch, force
change, worst point and time; the structures taken rigid with why; the
notes below.

## A structure condensed to its attachment points

*(Built: `ohl_structures_fe::condense`.)*

**What.** For a placed structure: the flexibility **C** between its
attachment points that carry wires, three translations per point
(transverse, longitudinal, vertical), every coupling between points — a
3m × 3m symmetric matrix for m points.

**How: static condensation.** The model's tangent stiffness **K** (below)
is factorised once with the structure solver's own skyline \\( \mathbf L\mathbf D\mathbf L^T \\);
for each attachment point and direction a unit force is solved by forward
and back substitution; the attachment points' displacements under it give
one column:
\\[ \mathbf C = \mathbf P^T \mathbf K^{-1} \mathbf P , \\]
**P** the unit loads (one column per point and direction, at the point's
joint). This is the reduction of the stiffness to the attachment degrees
of freedom described by Guyan (1965), exact for a static linear
structure: \\( \mathbf K_c = \mathbf C^{-1} = \mathbf K_{aa} - \mathbf K_{ao}\mathbf K_{oo}^{-1}\mathbf K_{oa} \\),
the joints that carry no attachment eliminated. C is symmetric
(Maxwell–Betti); round-off is removed by taking its mean with its
transpose.

**Points, exactly as the structure check maps their loads.** A point's
unit loads come from the same function that maps its loads for the
structure check (`Model::attachment_load`): a point on a joint; a placed
structure's own link (a relink, an offset) over the type's; an unlinked
point refuses the structure. An **offset** r from the joint is a rigid
link: where a member that is always a frame meets the joint, the unit
force carries its moment r × F and the point moves by
\\( \mathbf u + \boldsymbol\theta \times \mathbf r \\); where only bars meet it, the
moment is left out (as the check leaves it out) and the point moves with
the joint's translation only — said in the notes when the offset is
longer than 1 cm (`OFFSET_NOTE_TOLERANCE`, since 2026-11-16: imported
structures place their points at positions rounded to whole
centimetres, so millimetre offsets on such joints are rounding; their
rotation would move the point by about 0.1 mm at the largest tower
rotation measured on a real line under 500 Pa, 0.012 rad — only the note
changed, nothing computed). Points whose unit loads
are the same (several points on one joint without a turned offset) share
one block of the matrices.

**When there is no stiffness matrix.** \\( \mathbf K_c = \mathbf C^{-1} \\) exists only
when C is positive definite. Two points on one rigid link (one frame
joint, two offsets) cannot move apart along their line, and a point on a
fixed joint does not move at all: C is then singular, the condensation
says so and gives the flexibility only — hence the flexibility form of the
Newton step above.

**Placement.** Condensed in the structure's axes (x right of the line,
y ahead, z up), turned to the line's by the placed structure's
orientation, each 3 × 3 block B becoming \\( \mathbf R\,\mathbf B\,\mathbf R^T \\). The
height adjustment is a translation and changes nothing. A structure on an
extension that changes its model (a body or leg extension) is condensed on
that model, as the structure check analyses it.

**Foundations** as the model gives them: fixed or pinned supports, or
springs. Rigid supports are stiffer than real foundations: deflections
too small — not on the safe side for clearances; springs give the exact
treatment.

## The reference state and the linearisation

**Geometry as strung** (decided 2026-11-15). The attachment points as drawn
are where they are at the stringing state; displacements are measured from
there: u = 0 at stringing, \\( \mathbf F_{ref} \\) the stringing forces. The
stringing, its memo and the sagging tables stay exactly as they are. Left
out: the deflection already present at stringing (a crossarm's droop under
the wires' weight, a dead end's lean) — **not on the safe side** where it
lowers conductors. Solving the stringing itself on flexible structures is
a later option.

**Level 3's matrix is the tangent at the stringing state** (decided 2026-11-15). The structure is solved under its self-weight and the wires'
stringing forces with its own settings; the matrix is condensed from the
tangent stiffness the solver assembles at that solution:
\\( \mathbf K = \mathbf K_e + \mathbf K_g(N) \\) —

- the elastic stiffness of the members active at that state: tension-only
  members bowed or slack there and slack guys are out of the stiffness, as
  the solver leaves them out (a bowed member's constant force still turns
  with its chord: its geometric part stays);
- with P-Delta (when the model asks for it) the geometric stiffness of the
  axial forces of that state;
- the joints the reference solve stabilised, held the same way.

The alternative, the unloaded elastic structure (first order, every
tension-only member active), is the stiffest and is kept for checks.

What a linear matrix cannot follow — members switching between slack and
taut with the load, guys slackening, P-Delta growing — is level 4's. Level
3 says it: "linear stiffness at the stringing state: tension-only members
and guys as at that state".

**Refused as flexible** (the structure stays rigid, with the reason): a
point unlinked or on no joint; a point on a joint only bars meet, all in a
line or a plane (no stiffness across them — the structure check refuses a
load across such a joint too); a unit force at a point that a joint held
to the ground would carry by more than 1 % (a direction no member holds:
its flexibility would mean nothing; the solver's own limit for a load); a
reference solve that fails; a tangent that is a mechanism or not positive
definite (compression above a buckling load at the reference). A reference
solution accepted as approximate (tension-only members kept active as a
last resort, or iterations stopped just above their tolerance) gives a
matrix flagged approximate.

## Poles

*(Built: `condense_pole`.)* The pole check's own frame model of the pole
above the ground line — tapered frame elements, fixed at the ground line —
with a node at each attachment point's height and the point's offset from
the axis as a rigid link (the crossarm rigid): bending both ways and
torsion (J = 2I, G = E/2.6 of the round section; to be checked for
polygonal hollow shafts). At the reference, its own weight and the wires'
stringing forces with P-Delta. **Not on the safe side for clearances,
said with every pole:** fixed at the ground line (the embedment's rotation
left out), crossarms rigid, wood's creep under sustained load left out —
all stiffer than the real pole. A pole without an elasticity stays rigid.
A pole drawn as members in a model takes the model's condensation.

## Structures that stay rigid

Listed with the structure and the reason, e.g.: "no structure model
(detail level 1 or 2)", "its model could not be read: …", "pole without
elasticity", "attachment point A2-L not linked to a joint", "attachment
point A1-R: only bars meet its joint J7, in a line or a plane — no
stiffness across them", "its model did not solve at the reference: …",
"no structure type". A structure that carries no wire solved by finite
elements has nothing to move and is left out of the loop. Ruling-span
sections are solved on rigid structures (decided 2026-11-15); their forces
load the structures in the structure checks, but at level 3 the change of
their forces is not in the structures' deflection (they report no forces
at points) — said with the result.

## The wire side

*(Built: `ohl_wirefe::Model::support_stiffness`, `Coupling::moved`,
`Coupling::stiffness`.)*

**A section with its points moved.** Each structure point holding a
section (a string's top, a wire point fixed to the structure, a post's
top) can be placed at its position plus a displacement, by structure and
label — the labels the section reports its loads with. The unstressed
lengths stay those of the stringing (reference as strung). A post moves
with its base's translation; its tilt is left out (said, until the
rotations of fixed posts are condensed). **No displacement, or zero
displacements, solve exactly as before, bit for bit** (tested on every
section of the example line, still air and wind).

**The section's stiffness at its points.** At the solved state, the wire
model's tangent is assembled with the structure points as unknowns too and
condensed onto them:
\\[ \mathbf K_w = \mathbf K_{ss} - \mathbf K_{sf}\,\mathbf K_{ff}^{-1}\,\mathbf K_{fs} , \\]
s the structure points, f the free nodes (clamps, string joints, load
points). Moving the points by δ changes the force the section puts on its
structures by \\( -\mathbf K_w \delta \\). The model is one subconductor's;
forces and \\( \mathbf K_w \\) are the whole bundle's (times the bundle).
\\( \mathbf K_w \\) is exact for the elements as solved; it leaves out what a
case re-solves around them — the sharing of a section in the blocks over
its sheaves, the secant on stress-strain curves, the dependence of the ice
and wind per stretched metre on the stretch (about 10⁻⁴ of the stiffness
in the test below), the jumpers' pull. That is allowed: the Newton step
needs only an approximate stiffness.

Checks: a level span between two supports — \\( \mathbf K_w \\) against central
finite differences of the solved reactions to 10⁻⁶, and along the span
within 2 % of the parabola's \\( 1/(L/EA + w^2L^3/12H^3) \\); a two-span
section with a suspension string to 10⁻⁵ (the finite-difference error
falls with the step squared: 1.4·10⁻³ at 10 cm, 1.3·10⁻⁴ at 3 cm, below
10⁻⁵ at 3 mm); a quad bundle in wind through the line solve to 10⁻⁵ with
the ice and wind per unstretched metre and 10⁻³ per stretched metre, four
times one wire's; a support moved 5 cm along a 300 m span at 20 kN: the
tension falls by about 0.6 kN, as the elastic catenary
\\( L = \tfrac{2H}{w}\operatorname{asinh}\tfrac{wL_0}{2H} + \tfrac{HL_0}{EA} \\)
with the same \\( L_0 \\) and w says, to 10⁻⁷.

## What level 3 leaves out or approximates

- **The matrix is fixed** at the stringing state: members going slack or
  taut with the case's load, guys slackening and P-Delta growing are not
  followed (level 4's) — stiffer than the case's state where members
  would go slack.
- **The structures' own wind and ice** are in their deflection in the
  structure loads (below); not yet in the weather-case runs (the command
  line's `ohl line … --calculation-level 3`, the clearance checks of
  phase 5): there, under wind, the points move less than they would —
  **not on the safe side** for leeward clearances, said with the result.
- **The deflection already present at stringing** is left out (geometry
  as strung) — not on the safe side where it lowers conductors. (A
  [reference state](#the-reference-state-of-the-structures) puts a
  reference case's deflection into the level-2 results.)
- **Translations only**: a hinge's friction moment on a pivoting post and
  a fixed post's tilt are left out (the post moves with its base).
- **Ruling-span sections** are rigid: their points do not move and the
  change of their forces is not in the structures' deflection (they
  report no forces at points); said with the result.
- **A section that did not solve rigid** stays missing as in the rigid
  solve; its points' forces are taken as at the stringing state in the
  structures' deflection, said.
- **The wires' stiffness** \\( \mathbf K_w \\) is approximate (above): it
  costs passes, never accuracy — the converged answer is exact for the
  forces as the sections solve them.
- **Unfactored**: the interaction at service loads; the load case's
  factors go on the resulting forces (below).

## Hand cases (level 3)

Each checked by a test against a reference independent of the loop
(`ohl-line`, `solve::flexible_tests`; `ohl-loads`, `flexibility`):

1. **A span on a spring** — a level 300 m span strung at 20 kN at 15 °C,
   one end rigid, the other on a spring of 100 kN/m along the span. The
   tension solves the elastic catenary with the unstressed length and the
   weight of the case (from the rigid solve) on the chord shortened by
   the spring, \\( L(H) = 300 - (nH + F_{ref,x})/k \\), found by bisection.
   At −20 °C: rigid 22 965.2 N, level 3 22 524.0 N, the closed form the
   same to 2·10⁻¹⁴; the end moves 25.2 mm towards the span; sag 7.831 →
   7.984 m; 4 passes (mismatch 30 mm, 0.11 mm, 1.4·10⁻⁹ m, 2·10⁻¹⁶ m). At
   50 °C the structure springs back and tightens the span: 17 871.7 →
   18 054.0 N, sag 10.057 → 9.957 m (rigid sags more: the "hot" row
   below, measured). A bundle of two: the same per wire, the spring
   taking twice the force. Agreement 10⁻⁶ with a 10⁻⁷ m tolerance, 10⁻⁴
   with the default 0.1 mm.
2. **A span on a pole** — the same span, its end on a pole top of
   7 kN/m both ways (3EI/h³ of a 12 m pole, softer than the span along
   it), 20 mm of ice at −5 °C: rigid 49 231.7 N, level 3 30 537.2 N
   (−38 %), the closed form the same to 5·10⁻¹³; the top moves 1.505 m
   towards the span; sag 9.83 → 15.74 m; 6 passes.
3. **Two spans on a flexible suspension string, one span iced** — two
   300 m spans clipped in, a 3 m suspension string between them whose top
   sits on springs (50 kN/m along and across, 5 MN/m vertically), 15 mm of
   ice on the first span only. Reference: the same wire model solved at
   once with the string's top free and held by three bars of 100 km along
   the axes (EA = k L₀, unstressed so that they carry the stringing force
   at the drawn point; their sideways stiffness, force/length, below 10⁻⁵
   of k) — one Newton solve, no interface. The loop agrees to 2·10⁻⁸ m at
   the clamp, 0.001 N in the force on the string's top, 0.002 N in the
   tensions; 3 passes. **The unbalance relieved:** the longitudinal load on
   the structure 653.7 N rigid, 621.4 N flexible (−4.9 %, the string's
   swing already relieves most of it); the top moves 12.4 mm towards the
   iced span; the iced span sags 1.8 mm more, the bare one 2.1 mm less.
4. **The limits** — in the stringing state nothing moves (one pass, the
   sections the rigid solve's bit for bit); springs a million times stiffer
   give the rigid tensions to 10⁻⁶; no flexible structure: the rigid
   solve.
5. **Exit clauses** — the pole of case 2 stopped after 2 passes or by a
   zero time limit fails with the worst point, its direction and the
   trend; a deliberately soft top (1 N/m vertically) fails cleanly after
   8 passes, and given its 20 finds the real equilibrium — the top sunk
   tens of metres, until its vertical load is back at the stringing
   state's — after many halved steps.
6. **The example line** — its lattice towers (a model) and its steel pole
   (an elasticity) flexible, the other structures rigid ("no structure
   model"); every case converged with u = C (F − F_ref) at every point
   to 0.1 mm, the rigid solve kept bit for bit. In still air, cold, the
   suspension structures move less than 0.1 mm (pass 0 is the answer); in
   the high-wind case the lattice towers' points move about 19 mm leeward,
   the pole's top about 0.2 m, the tensions change by at most 0.1 %
   (3 passes).

## Structure loads at level 3

*(Built, in active development: `ohl_loads::prepare_structure_loads`,
`structure_loads_at`; the Structure loads window's **Structures
flexible (level 3)** and `ohl line … --load-cases … --calculation-level
3`. Plan of 2026-11-15, phase 4.)*

**Set up once per run.** The wires' forces at the stringing state are
solved with every section by finite elements in its **initial**
condition (the structures as strung: as the wires were clipped in), in
still air at its stringing temperature; each placed structure is then
condensed at that state (above), over the cores, a progress bar counting
the structures. A load case in another condition (after creep) measures
its displacements from the same state: the structure as strung.

**The structure's own wind and ice** (plan §4.6) are in its deflection:
for each load case, the loads the structure check puts on the model's
joints — the member wind from the section profiles (the ice widening the
members) and the ice and snow on the members — or, for a pole, the wind
on its shaft (q = p · drag · D(z), lumped on the pole model's nodes) and
its ice, **unfactored** (the case's pressure without its body-wind
factor, the ice without the vertical factor), each solved once on the
structure's tangent at the stringing state (one more substitution per
distinct case): \\( \mathbf u = \mathbf C\,(\mathbf F - \mathbf F_{ref}) + \mathbf u_{body} \\).
A wind relative to the line is turned to each structure's axes, as the
check turns it. The self-weight cancels against the reference (it is in
the drawn geometry, §3.3a).

**Each load case** is solved by the interface loop at unfactored loads,
the sections in the case's condition, every section by finite elements
(as the rigid structure loads); the case's factors go on the resulting
forces, as for the rigid loads. A **broken wire is a whole-line solve**:
the break in every pass, so the structures next to it deflect and the
other wires on them hold them back (rigid, those wires take none of the
unbalance); with `span = "every"`, one coupled solve per span. The
jumpers are solved on the structures as drawn (their ends not moved by
the deflection) — a simplification, its effect on the loads below the
millimetres the points move.

**Never below rigid** (decided 2026-11-15). Every case keeps both solves:

- each load at a point is, **per component, the larger by size** of the
  rigid and the flexible solve's (the loads table, the allowable-loads
  check, which takes each component on its own) — **conservative**:
  never below rigid at any point;
- the finite-element and pole checks take the **rigid and the flexible
  solve each on its own** (each break of each with a broken wire in
  every span) and keep the worse, saying which governs (`… (level 3)`):
  the envelope of the components is not an upper bound of a member force
  (a member force is a·T + b·L + c·V), so it is not used there —
  **conservative**: never below the rigid usage, and a member loaded by
  the redistribution (the other phases' arms in a break) is checked with
  the flexible forces.

The member checks are made **once per structure and case on the solved
forces**, after the loop — never inside its passes (decided 2026-11-15).
OHL-Structure gets both solves as cases of their own (`<case> (rigid)`,
`<case> (level 3)`), each carrying its level (the line-values file).

**Said with every level-3 case**: the level and what it assumes
(linearised at the stringing state, the structures' own wind and ice in
their deflection, unfactored loads, factors on the resulting forces), the
rule above, the jumpers on the structures as drawn, the structures taken
rigid with why, the passes, the time and the largest move. A case whose
loop does not converge **keeps the rigid loads**, said ("calculation
level 3 failed in this case: …; its loads there are the rigid solve's").

## Checks at level 3

*(Built, in active development: `ohl_loads::prepare_check_level`,
`CheckLevel::solve`; `ohl_clearance::tension::envelope`,
`ohl_clearance::strings::envelope`. Plan of 2026-11-15, phase 5.)*

The line's setting chooses the level of every check that takes it (a run
of the command line may override it: `--structures-as`). The checks of
**weather cases** — the wire tensions and the string checks — set the
structures up once per run as the structure loads do (above), with two
differences:

- the stringing state is solved with **each section by its own method**
  (finite elements or ruling span) in its initial condition, since these
  checks solve each section by its own; a rule asking another method than
  a section's (a rule's ruling span on a section of finite elements, or
  the other way round) is solved **rigid**, said — the forces at the
  stringing state would not be those the case is measured from;
- each structure's own wind and ice are those of the **weather case on
  its own** (`LoadCase::from_weather`: every factor 1), unfactored, as
  plan §4.6 says for runs without load cases.

**Never less safe than rigid** (decided 2026-11-15): each case is solved by
the interface loop, whose pass 0 is the rigid solve, and the check is
made on **both** solves; per row (a span, case and rule; a string, limit,
case and rule) the **worse** is kept with both values
(`TensionRow::levels`, `StringRow::levels`) — conservative: never below
rigid. A case whose loop does not converge is checked on the rigid solve
only, said.

- **Wire tensions**: the larger tension. Rigid governs where a structure
  leans towards its spans (cold, ice); level 3 where a tower top moving
  leeward lengthens a short, steep, nearly taut span's chord (the
  "+55 %" observation of phase 4: physical, kept).
- **String checks**: the row of the larger usage. The swing is measured
  from the **moved** top, in the structure's axes as drawn: the
  structure's **tilt** at the point is left out (rotations are not
  condensed; a later phase). Under wind the structure leans leeward with
  the string, so the swing from the vertical is larger than the swing
  relative to the leaning structure — on the safe side for swing limits
  there; under other loads either way, said in the notes. Rigid governs
  the longitudinal swing in unbalanced cases (the string does all the
  equalising), as the table below says.

**Said** with every result at level 3 (plan §6.3): the level and what it
assumes, the reference state (the structures as drawn are the structures
as strung), the rule of the worse of rigid and level 3, the structures
flexible and those taken rigid with why, the sections by the ruling span
(rigid), the setup's time and condensations, the cases solved, their
passes and time, the largest move of a point, the largest change of the
check's value against rigid, the cases without a level-3 solve, and
what is NOT ON THE SAFE SIDE where the level-3 solve governs (the
deflection present at stringing left out, rigid foundations, the
linearisation stiffer than the case's state). The checks that do not take
the level yet say so once, with what is left out and why it can be unsafe
(since 2026-12-25; before, some said it twice); internal clearances stay
rigid until the structure body is drawn deflected.

**Its time and effect** (decided: every modelling setting shows its effect
on results and its time): each run of a check that takes the level is
kept on this computer (its time, the setup's, its rigid solves', the
largest change against rigid and the largest move), shown beside each
choice of the setting; without a level-3 run, an estimate from the last
rigid run times the expected passes (`EXPECTED_PASSES`, 4).

## Level 4: the structures in full

*Built 2026-11-16, in active development (plan of 2026-11-15, phase 6).*

**The same loop, in two stages** (`ohl_line::solve::flexible::solve_line_staged`).
Level 3 runs to its convergence first. Then, at that same line solve —
no line solve more — each flexible structure answers in full; the loop
goes on with the full answers until the convergence test of the loop
holds again (0.1 mm, 1 N). A structure that stays linear (first order,
no tension-only member switching) answers what its level-3 matrix
answers, so level 4 converges at the switch (tested: equal to 10⁻⁹ m).

**A structure's full answer** (`ohl_structures_fe::tangent::FullModel`,
`ohl-loads` `full`): its model as the structure check takes it (or its
pole's frame model), its points linked as the check links their loads,
solved with its own settings — P-Delta, stabilisation, tension-only
members by their active set, cables slack or taut — under the wires'
forces at its points (unfactored, turned to its axes), its self-weight
and its own wind and ice of the case (unfactored, as level 3 takes
them). Its answer is

\\[ \mathbf u_s = \mathbf U(\mathbf F + \text{own loads}) - \mathbf U(\mathbf F_{ref}) \\]

with \\( \mathbf U \\) the points' displacement of the full solve (a
point on a frame joint at an offset: the joint's translation plus its
rotation times the offset, as the condensation reads it), and
\\( \mathbf U(\mathbf F_{ref}) \\) its solve under the stringing state's
forces — the structures as drawn are the structures as strung, at level
4 too. A structure with [foot movements](#foot-movements) is solved in
every case with its supports moved by them (prescribed displacements; a
pole's base), its stringing state's solve on its feet as drawn: the
feet's rigid-body motion and elastic distortion — what level 3 adds as
its feet's move — and their P-Delta are in each answer, and the tangent
is taken with the feet moved (tested: a linear column on a moved foot,
level 4 equal to level 3 to 10⁻⁹ m). The flexibility of the Newton step is the **tangent at that
solution condensed to the points**: the stiffness the solver assembles
there — its slack and bowed members out, the geometric stiffness of its
axial forces, its stabilised joints — condensed exactly as level 3
condenses the tangent at the stringing state (the same code: at a given
solution instead of a reference solved first; tested equal bit for bit,
and against finite differences of full solves).

**Warm start.** Each structure's tension-only active set starts from its
last pass's set (the first pass: the stringing state's), not from "all
active" (`ohl_structures_fe::solve::solve_from`). The iterations go on
from there as from the cold start, so where both settle on the same set
the solution is the cold start's bit for bit (tested), in fewer solves; a
warm start that fails is solved again cold, so it never fails where the
cold start solves. Where two sets would both be settled (the active-set
iterations' fixed point is not unique on every model) the warm start may
keep the other: both balance the loads with every member within its law.

**Side by side, checks once** (decided 2026-11-15). In each pass the
structures are solved side by side over the cores; the case's progress
says the pass and the structure. The member and code checks are made
**once**, on the converged forces, by the structure check — never in the
passes. In the Structure loads window the load cases then run one after
the other (each case's structures side by side).

**Fallback.** Where the Newton step of the full stage cannot be taken —
the interface system singular, the step not finite, or its line search
spent with the mismatch still growing (a structure's tension-only set or
a guy switching makes the answer non-smooth) — the passes go on
**staggered**: \\( \mathbf u \leftarrow \mathbf u - \omega\,\mathbf r \\),
the relaxation by Aitken's rule as Irons and Tuck give it,
\\( \omega_k = -\omega_{k-1}\,\mathbf r_{k-1}\cdot(\mathbf r_k - \mathbf r_{k-1}) / |\mathbf r_k - \mathbf r_{k-1}|^2 \\),
starting at 0.5 and kept within 0.05–1 — said in the notes.

**Exit clauses.** The full stage has its own 20 passes; the case's time
limit (10 minutes) and the cancel token hold over both stages; each
structure solve its own (200 iterations, 30 s). **A case that does not
converge fails** (decided 2026-11-15), named as at level 3; its rigid
solve stays, said rigid. A section that solved rigid but not with its
points moved takes half the step again in either stage, as at level 3
(at most three times, 2026-12-05), before the case fails on it — never
the staggered passes in its place.

**A structure whose full solve fails** (unstable — compression above a
buckling load —, a mechanism, implausible displacements, or its tangent
refused) **in a case is taken linear** (its level-3 matrix) for the rest
of that case, and the line goes on (decided 2026-11-15). It is listed with
why ("T6 failed at calculation level 4 in case "ice": did not solve
under the loads with the line: unstable …"), and its usage in that case
is reported **failing** — infinite, "unstable under the loads with the
line", never a pass. A structure whose solve fails already at the
stringing state has no full model: linear in every case, said.

**What level 4 leaves out** (said with its results; stiffer than the
real structures, so loads on the safe side, deflections not): rigid
foundations in the models; a pole fixed at the ground line with rigid
crossarms; the deflection already present at stringing; P-Delta on the
drawn geometry — the structure solver has no large-displacement
formulation, so a very flexible structure's large rotations are not
followed; offsets at joints only bars meet taken as the joint's
translation; a fixed post's tilt. The jumpers are solved on the
structures as drawn, as at level 3.

**Never below rigid**, as at level 3: the structure loads keep per point
and component the larger of rigid and level 4, the checks both solves,
the worse.

**Validation** (`ohl-loads` `full_tests`, `ohl_structures_fe`
`tangent_tests`; the plan's tests 1–5):

- *A linear structure* (a frame column, first order) at a pole's place on
  the example line, iced and in wind: level 4 equals level 3 to 10⁻⁹ m,
  with no line solve more.
- *A guyed pole*: a 12 m column guyed towards where the wind pushes it,
  the guy pretensioned 2 kN (taut at the stringing state). Level 3 (guy
  in its stiffness) moves the top 7.1 mm across the line at 450 Pa;
  level 4 finds the guy slack and moves it 285 mm — the pole alone:
  F L³/3EI across and F L/EA along it under the converged forces, less
  the stringing state's, to 0.2 mm (the hand model).
- *P-Delta*: a column at a quarter of its buckling load: the condensed
  tangent equals the finite difference of two full solves to 10⁻⁵
  (and is about 1/(1 − 0.25) times the elastic L³/3EI).
- *An X panel* of tension-only diagonals (no compression): the tangent
  with its slack diagonal out is the panel with one diagonal by the
  method of joints, to 10⁻⁹; on the example line the wind switches the
  slack diagonal from the stringing state's to the other — the loop
  converges, each point where the panel's full solve puts it.
- *A structure failing*: a column whose buckling load lies between its
  stringing state's and the iced case's vertical load — iced, its full
  solve is unstable, it is taken linear, the case converges at level 3's
  answer; cold, it solves at level 4.
- *The example line*, in still air, cold, iced and two winds: every case
  converges in 1–4 line solves, each point where its structure's full
  solve puts it under the converged forces (to 0.1 mm), the rigid solve
  bit for bit. Its lattice towers and its steel pole are nearly linear in
  these cases: level 4 moves the points as level 3 does to 0.1 mm (the
  pole's top 155 mm across at 450 Pa); the effect of level 4 is where
  members switch or P-Delta grows (above).

**Cost** (the example line's five weather cases, `ohl line
--calculation-level 2|3|4`, optimised build without link-time
optimisation, a machine busy with other builds — the times are noisy):
the rigid solve 6–17 ms a case; level 3 122 ms for the five (1–3 line
solves each, the setup 7 ms); level 4 174 ms (1–4 line solves, one or two
full solves per structure and case, 1.4–3.4 ms of structure solves a
case). Only in *rime ice + wind* did level 4 take a line solve more: the
steel pole's P-Delta moved its top 2.8 mm further than level 3, its
forces changed by 0.01 %. With lattice towers of thousands of members
the structures' full solves are most of the time — some tenths of a
second each since the speed-up of 2026-11-17, which changed no computed
digit ([performance](../development/performance.md#calculation-level-4-how-it-is-made-fast-2026-11-17)):
level 4 then takes about twice level 3's time.

## The reference state of the structures

*Built, in active development (plan of 2026-11-15, phase 5b; decided 2026-11-16).* A line may name a **reference case** R — typically the
survey day's weather. Its state is solved once and kept with the line;
while it is current, every level-2 solve takes the structures as
deflected in R.

**Solved** at level 3, or at **level 4 when the line's calculation level
is full structures** (Project › Criteria › Calculation options, or the
command line's `--structures-as full`; `reference_level` is the one place
the choice is made, 2026-11-16): the structures set up as for any check
at that level (condensed at the stringing state, their own wind and ice
of R in their deflection; at level 4 their full models besides), then
R's interface loop from the structures as strung. A state solved at the
other level is out of date (said) until solved again. The deflected body
drawn is the level-3 tangent's linear answer under the stored forces at
either level (display only). Kept per attachment point of each flexible structure: its
displacement \\( \mathbf u_R \\) (line axes, from the structure as strung)
and the wires' forces \\( \mathbf F_R \\) and \\( \mathbf F_{ref} \\) (in R and at
the stringing state). The deflected body drawn is the same linear answer
at every joint (a pole: along its axis) under
\\( \mathbf F_R - \mathbf F_{ref} \\) and R's wind and ice on the body —
display only, made again from the stored forces.

**Used** by a level-2 solve of any case X: the wires stay strung on the
structures as drawn (the stringing, its memo and the sagging tables are
unchanged), and each attachment point holds its wires at its drawn
position plus \\( \mathbf u_R \\) — rigid structures in the geometry of R.
In R itself this is the level-3 solve's converged pass: the same moves,
the same section solves (on the example line the two agree to 10⁻⁶,
`ohl-loads` `reference_tests`). Its cost is a rigid solve's.

**What it changes against a case's own deflection.** Case X keeps R's
lean \\( \mathbf u_R \\) in place of its own \\( \mathbf u_X \\): the error is
\\( \mathbf u_X - \mathbf u_R \\) — zero in R, small between cases of
similar loads, larger the more X's wires and wind differ from R's.
**NOT ON THE SAFE SIDE** wherever X would lean the structures further
than R in the direction that closes a clearance:

| Case X against R | Its own deflection | With R's lean | So |
|---|---|---|---|
| More ice, colder (tension above R's) | dead ends and angles lean further into the spans, points lower | less sag, conductors higher | **not on the safe side** for clearances below the wires |
| Stronger wind | points further leeward | conductors less far leeward | **not on the safe side** leeward, conservative windward |
| Unbalanced ice, a broken wire | the next structures lean towards the loaded span | R's lean | **not on the safe side** (as rigid, by the difference) |
| Hotter, calmer (tension below R's) | the structures spring back towards drawn | R's lean kept: spans slacker | conservative for sag below the wires (slightly); a windy R kept in a calm case: conductors leeward of their own place — **not on the safe side** windward |
| The same weather as R | as R | exact | — |

Choose as R a case near the cases checked (the survey state for the
LiDAR comparison, an everyday case for clearances in everyday
conditions), and check the extreme cases at **level 3**, where each case
finds its own deflection (never less safe than rigid). With a reference
case set, the item *the deflection already present at stringing left
out* of the level-2 results is replaced by *the reference case's lean
kept in every case* (above): the level-2 results include the structures'
deflection from the strung geometry to R. Still left out, as at every
level: the deflection from the unloaded structure to the strung one (the
geometry as drawn is the geometry as strung). **Simplification:** the
attachment points move, the structures' tilt at them does not (the
swing of a string is measured from its moved top); sections solved by
the ruling span stay as drawn.

**Kept as drawn** (said in their results): the structure loads and the
loads sent to OHL-Structure (**Conservative:** rigid, loads never below
rigid, decided 2026-11-15), internal clearances (the body in the check is
not deflected: a moved string against an undeflected body would not be
consistent), and every level-3 run (its own deflection per case).

**Not yet** (decided 2026-11-16: left to phase 6, with level 4): levels 3
and 4 starting from the reference state — the structures' stiffness
taken (linearised) at R's state rather than at the stringing state, and
level 4's non-linear solve started from R. Until then every level-3 run
linearises at the stringing state and finds each case's deflection from
the structures as strung (on their moved feet, below).

**Out of date.** The state keeps a stable 128-bit fingerprint (FNV-1a) of
what it was solved from — the line (geometry, structures as resolved,
sections, jumpers, settings), the wires' library entries, the structure
types with their models' files, poles and the cross-sections, and R's
weather; for a line with a wire solved or strung after creep or after load
also the weather of the cases the permanent stretch is taken from (Criteria
› Creep-Stretch, 2026-12-23: before, only their names, and a state stayed in
use after their weather had changed; a state of such a line solved before
is out of date once). A program checks it against its inputs before solving; any
difference, another case named, another level: **out of date, not used**
(the structures as drawn, bit for bit) and said, until solved again.
The check is not stored: a line read again is unchecked, and not used,
until checked.

### Each section in its own case

*Built, in active development (not approved yet).* **Decision
(2026-11-29):** "also for the saved case displayed with the towers, i
would like to be able to choose the line's own as the first choice so
that if we implemented a thermal caluclation with weather data
corresponding to the survey data, we can show it". In place of one
case R, each section *s* takes its own case \\( R_s \\) (its display case):
a survey flown over hours or days saw each section in its own weather
and conductor temperature.

**Solved** as for one case — the structures set up once (condensed at
the stringing state), then one interface loop of the whole line — with
every line solve of the loop taking each section's wires in \\( R_s \\):
its load per metre, temperature and wind, its strings' wind, and the
jumpers' estimated loads on its clamps and span points (each computed
in the case of the section it loads). With one case for every section
this is the solve in R, bit for bit. What one solve shares takes one
case: sections solved together (a shared assembly or spacer: one
finite-element model) take their first section's case; a jumper solved
with its own pull, its `from` end's section's case. These are said in
the results; they matter only where neighbouring sections were surveyed
in different weather, and their error is that of the case difference on
the shared part alone.
Kept as line file version 24 (`reference.each_section`, written only by
a line with this choice); the times measured are in the
[user guide](../user-guide/calculation-level.md#each-sections-own-case).

**A structure between sections in different cases** carries the wires
of each section in that section's case (exact, through the loop), but
its own wind and ice — the deflection \\( \mathbf u_{body} \\) of its points
under the wind and ice on its members — is that of **one** case: of the
cases of the sections it holds, the one with the largest
\\( \max_k |\mathbf u_{body,k}| \\) at the stringing state's stiffness
(equal: the first section's in the line's order). **Conservative** for
the lean drawn: the larger of the candidate deflections, from one real
weather (a whole case, so that level 4's full solve can take it too,
which an envelope of components could not). The true weather at the
structure lies between its sections' cases (they were surveyed at
different times); the one taken deflects it at least as much as the
other. Each such structure is listed with the case taken and its
deflection. *Open question:* take, per direction, the largest of the
cases' deflections (an envelope: more lean in each direction than any
one case, but no physical state and not possible at level 4) —
**Recommended:** keep the one whole case.

**Out of date** as for one case, with, in place of R's weather, which
case each section takes and each of those cases' weather (one hash per
case, so that a stale state names the case whose weather changed); a
section's display case changed, or missing, makes it out of date too.
Every other case still keeps the reference state's lean, not its own:
**NOT ON THE SAFE SIDE** as in the table above — what is left out is
each other case's own deflection; it can be unsafe where that case
leans a structure further than the survey's cases (more ice, more wind,
colder); safe by checking those cases at level 3, where each finds its
own deflection.

**A section's own conditions (decided 2026-12-06).** Each section's
conditions are set in the Sections table and saved with the line: its
first display case \\( W_s \\), else still air without ice (zero wind
pressure, zero ice, standard air: no air density factor, no ambient
temperature); when the section has a display temperature \\( T_s \\), the
conductor temperature of that case is replaced by \\( T_s \\) — nothing else
of \\( W_s \\) changes (its wind and ice stay):

| display case | display temperature | the section's conditions \\( C_s \\) |
|---|---|---|
| \\( W_s \\) | \\( T_s \\) | \\( W_s \\) with its conductor temperature \\( T_s \\) |
| \\( W_s \\) | — | \\( W_s \\) |
| — | \\( T_s \\) | still air without ice at \\( T_s \\) |
| — | — | the line's case \\( C_\text{line} \\) (listed) |

\\( C_\text{line} \\) is the line's case (the first case shown for the whole
line; on the command line none: the section is refused, listed). A
display case that is not a weather case is listed and nothing is put in
its place (the section then takes \\( C_\text{line} \\), said). Each \\( C_s \\)
made from a temperature is named after it, so two temperatures never
share a case; no weather case is written for it. The reference state of
each section's own case and the case "Each section's own case (Sections
table)" take the same \\( C_s \\) (one function,
`ohl_loads::reference::section_conditions`) and the same coupled solve
above: the state kept and the case drawn are one solve.

**Whether still air is on the safe side.** It is not a design state: the
case and the state are for display and for comparing the model with a
scan (the line as it hung at the scan's conditions); no load case,
clearance or strength check takes them. Still air without ice is the
state a scan is flown in, and the display temperature is the
conductor's then; a conductor temperature of the scan time estimated too
low gives a model hanging higher than the scan, too high lower — the
comparison shows it, nothing is checked against it. The design checks
keep their own cases (and the note above on the other cases' lean).

**The thermal calculation (not built).** Weather data at each section's
survey time (air temperature, wind, sun) and a thermal model of the
conductor give each section its conductor temperature then — its display
temperature; the case and the reference state of each section's own case
then show the line as surveyed (ROADMAP, under the structures'
flexibility). Conditions on the structures themselves at that time
(wind on the structure, sun, the steel's temperature) are a later item
(decided 2026-12-06).

## Foot movements

*Built, in active development (decided 2026-11-16: "the tower should not
be initially built from a scan but from plans then adjusted based on the
movement of the feet and the lean of the weather case").* A structure is
modelled from its design plans; what its feet did since it was built — a
foundation settled, a leg pushed out, a pole's base tilted — is
**measured** and given per placed structure: per foot (a support joint
of its model; `all`: every foot alike) a translation \\( \mathbf t \\) and a
tilt \\( \boldsymbol\theta \\) (small rotations; the axis leaning to the
right by \\( \theta_y \\) and ahead by \\( -\theta_x \\)).

**Prescribed support displacements.** Each foot's movement is imposed on
its support joint in the directions the support holds. With the
equations split into the free directions *f* and the held ones *p*
(whose displacements \\( \mathbf u_p \\) are now given, zero before),

\\[ \mathbf K_{ff}\,\mathbf u_f = \mathbf f_f - \mathbf K_{fp}\,\mathbf u_p , \\]

the reactions \\( \mathbf r_p = \mathbf K_{pf}\mathbf u_f + \mathbf K_{pp}\mathbf u_p - \mathbf f_p \\)
— the standard partitioning of the stiffness method (Przemieniecki 1968).
A sprung direction moves its spring's ground end by the value
(\\( k\,u_g \\) added to its equation; the spring's force
\\( -k(u - u_g) \\)). The solver keeps its form: every element's end
displacements include the held ones, so the axial forces, the geometric
stiffness of P-Delta (\\( \mathbf K = \mathbf K_e + \mathbf K_g(N) \\), the
term \\( \mathbf K_{fp}\mathbf u_p \\) taken with the tangent of each
iteration), the tension-only members' active set and the reactions all
see them. Without any, nothing changes, bit for bit.

**Rigid-body motion or strain.** A movement that is a rigid-body motion
of the structure (every foot alike, or a statically determinate support
such as a pole's single base) only moves it: \\( \mathbf u = \mathbf t +
\boldsymbol\theta \times \mathbf r \\), no member force (first order). With
P-Delta the vertical loads lean with it and bend it: a pole tilted by
\\( \theta \\) under a top load \\( P \\) has a base moment about
\\( P\,(\theta H + \delta) \\), \\( \delta \\) its own bending. A structure on
more supports than it needs is strained by a movement that is not a
rigid-body motion (a **differential settlement**): its members take
forces without any load. **Hand case:** a beam on three supports, spans
\\( a \\), the middle support settled by \\( \delta \\): the middle reaction is
the load that deflects a simply supported beam of \\( 2a \\) by \\( \delta \\),
\\( R = 48EI\delta/(2a)^3 = 6EI\delta/a^3 \\), the moment over it
\\( R\,a/2 = 3EI\delta/a^2 \\) — reproduced to 10⁻⁹ (`ohl-structures-fe`
`prescribed_tests`); a four-legged tower with one foot settled agrees
with an independent solve (the foot released and pushed by the force
that moves it as far) to 10⁻⁶.

**Where they are taken.**

- **The reference state** is solved on the moved feet: at level 3 each
  flexible structure answers \\( \mathbf u = \mathbf C(\mathbf F - \mathbf
  F_{ref}) + \mathbf u_{body} + \mathbf u_{feet} \\), \\( \mathbf u_{feet} \\)
  each point's move under the feet on the same tangent (the stringing
  state's, with the feet moved; for a pole the rigid tilt of its base).
  So the state is: plans, moved by the feet, leaning as in R. The feet
  are part of its fingerprint.
- **Every level-3 setup** likewise (each case's points moved by the feet
  on top of its own deflection).
- **Without a reference state in use** the structures moved by their
  feet alone are used by the level-2 solves: each structure solved on its
  elastic model without loads (first order; a pole, or a structure
  without a model moved as one body by `all`, by the rigid motion),
  automatically, said. **Simplification:** without load the elastic
  first-order answer; the strain of a differential settlement is linear
  in it.
- **The structure checks** solve each case with and without the feet and
  keep each member's **larger usage** (a pole: leaning and upright), and
  OHL-Structure each joint check's.
  **Conservative:** the settlement's forces are counted where they load
  a member and never taken to relieve one — a measured movement has its
  own error, may grow or go back. **Conservative:** the forces of a
  differential settlement are those of an elastic structure on the other
  feet as rigid supports: real foundations give under the redistributed
  reactions, and real joints slip and yield, so the members take less.

**Left out or approximated (said where it applies):** a foot that is not
a support joint of the model, or single feet on a structure without a
model (not taken: **NOT ON THE SAFE SIDE** — the lean or the settlement's
forces are missing, so a clearance or a usage can be worse than shown;
give the movement at a support joint — said with the structure); a
movement in a direction the support does not hold (left out: the
structure follows freely there); a tilt at a pinned foot (it turns
freely); a twist about the vertical (not given). The wires' forces on
the structure (the structure loads) stay those of the structures as
drawn (rigid, on the safe side, decided 2026-11-16).

## Load factors

The interaction is solved at **unfactored** loads (the service state);
the load case's factors go on the redistributed forces for the structure
checks, as today (decided 2026-11-15). At level 4 the structure check still
solves the factored loads with its own P-Delta. Every level-3 and level-4
load case says: "structure flexibility at unfactored loads; factors on the
resulting forces".

## Safe side

**Decision (2026-11-15): structure loads and usage are never below
rigid.** The structure check keeps, per structure, point and load case,
the **larger of the rigid and the flexible result**, and shows the change
against rigid. Every other result (sags, clearances, swings) takes the
flexible solve where it is the less favourable, or checks both — per
check, with the same rule: never less safe than rigid. *(Applied in the
structure loads and usage since phase 4 (above: per point and component
the larger load, per structure the worse check), and in the wire tensions
and string checks since phase 5 (both solves checked, the worse kept per
row). The clearances take the level later; until then they are rigid —
**not on the safe side** for the rows of the table below that say so
(sags above the stringing tension, the loaded span in unbalanced ice,
the remaining spans after a break, ground clearance under arms that
deflect down, leeward horizontal clearances), said in their notes. The
weather-case run of `ohl line` says with every result: "NOT ON THE SAFE
SIDE for the structures if taken from here: the flexible loads may be
lower than rigid".)*

What rigid gives compared with the real, flexible structure, reasoned from
the mechanics ("measured": a hand case above, or the example line's
structure loads at level 3 — `ohl-loads`, `level_tests` — and a real line
of 71 flexible towers, 2026-11-16):

| Quantity | Rigid gives | So rigid is | Sure? |
|---|---|---|---|
| Tension of dead-end and angle spans in cold or iced cases | higher | conservative for tension limits and structure loads | yes (measured: hand cases 1, 2) |
| Longitudinal load at the suspension tower next to an unbalanced load or a break | higher | conservative | yes (measured: hand case 3, −4.9 %) |
| Longitudinal load at towers farther from a break or unbalance | possibly lower (the load spreads further) | **possibly not conservative** | measured on the example beyond a rigid tower: −0.1 % (rigid the larger); on a real line the dead-end pairs next to an unbalance change by ±5 % (cold, hot) to ±11 % (ice), either way — at level 3 the larger is kept |
| Loads on the other phases' points of a tower with a broken wire | none (no coupling) | **not conservative** for those points and the torsion they cause | yes (measured: the example's other circuit on the tower next to a break takes up to 40 % more longitudinal load than rigid; at level 3 the larger is kept) |
| Vertical (weight span) loads | change with the neighbours' relative vertical movement | either way, small | measured: at most 0.05 % on the example; on a real line up to 13 % at an angle tower in ice, and +107 % at the end of a short, steep span in wind (a 15 m span falling 35 m: its chord, nearly taut, lengthened by some 2 cm as the tower top moved — a stiff span, physical); at level 3 the larger is kept |
| Transverse (wind) loads | nearly unchanged | neutral | yes |
| Sag at a tension above the stringing tension (cold, ice, wind) | smaller | **not conservative** for clearances below the wires | yes |
| Sag at a tension below the stringing tension (hot) | larger (the structure springs back and tightens the span) | conservative (slightly) | yes (measured: hand case 1, 0.10 m at 50 °C; the example line's lattice towers 0.1 mm at 80 °C) |
| Sag of the loaded span in unbalanced ice | smaller | **not conservative** | yes (measured: hand case 3) |
| Clearances of the remaining spans after a break | smaller sags | **not conservative** | yes |
| Ground clearance under arms that deflect down | conductors higher | **not conservative** | yes |
| Horizontal clearances under wind | conductors closer to the tower line | **not conservative** leeward, conservative windward | yes |
| Longitudinal string swing in unbalanced cases | larger | conservative for swing limits | yes |
| Internal clearances (to the body) | body and point both undeflected | about neutral; the tower's twist under a one-sided load to verify | to verify |
| Member usage | rigid forces | conservative for most members, not for those loaded by the redistribution | measured: the flexible solve governs a few checks of the example by less than 0.01 %, none in five cases on a real line; at level 3 both are checked, the worse kept |

The page [Finite-element wire systems](wirefe.md) says flexibility "raises
the sags (on the unsafe side for clearances)": true above the stringing
tension and in unbalanced cases; in hot cases slightly the other way
(measured, hand case 1).

What the flexible levels themselves leave out, all stiffer than reality
(so loads on the safe side, deflections not): rigid foundations in the
model; a pole fixed at the ground line with rigid crossarms; the
deflection already present at stringing; an offset at a joint only bars
meet taken as the joint's translation; a fixed post's tilt; level 3's
linearisation at the stringing state, stiffer than the case's state where
members would go slack under its load. Each is said where it applies.

## Cost (measured, 2026-11-15)

Condensation, tangent at a reference with P-Delta, unoptimised test build
unless said:

- the example pylon (178 members, 2 points): 7 ms;
- a generated lattice tower of 1008 truss members, 24 points (72 unit
  solves): 0.12 s;
- imported real towers of 2190–2410 members (frames, about 900 joints,
  17–35 points), optimised build: 0.47–1.2 s each, of which the reference
  solve itself takes 0.27–0.66 s; the rest is one more factorisation of the
  tangent (about 5000 equations) and the unit solves.

Done once per structure type, extension and reference state and kept by
the key `CondenseKey` (the type, the extension, a fingerprint of the
model, the points and their links, and the linearisation — an edited
model is another key); per placed structure only the turn of the matrices
(microseconds). At the stringing state the linearisation holds the
structure's own wires' forces, so in practice each placed structure is
condensed once (identical ones shared), over the cores. A line with ten towers of such size: some 5–10 s for all
its matrices — more than the plan's first estimate (under a second),
because a real tower with frames factorises in about 0.1 s, not
milliseconds. The wire side's stiffness costs one evaluation of the
elements and one solve of the free nodes' block per section (well under a
millisecond).

**The loop** (level 3, optimised build without link-time optimisation,
the example line with its five weather cases, 2026-11-15): the setup —
the stringing state's solve and the three condensations — 7 ms; per case
1 to 3 passes, 8–36 ms against 7–12 ms for the rigid solve: about two to
three rigid solves per case, as the plan estimated (3–5×). Each pass
solves the whole line again; a real line's pass costs more than its rigid
solve where that comes from the memo (the moved sections are solved
afresh, with their stiffness), so the estimate printed after pass 0
(pass 0 × 4) can be low there — measured times are printed with it. The
interface system is held dense (3 × flexible points square: about
90 MB for a thousand points), formed and eliminated within its band.

**Structure loads at level 3** (optimised build without link-time
optimisation, 2026-11-16): a real line (78 structures, 71 flexible,
554 sections; five load cases, one with a broken conductor): setup 3.1 s
(73 condensations, over the cores), the five cases 17 s against 1.4 s
rigid (4–5 passes each), the whole run with the usage checks (each
structure checked with both solves) 56 s against 24 s.

## Sources

- R. J. Guyan, "Reduction of stiffness and mass matrices", *AIAA
  Journal*, vol. 3, no. 2, p. 380, 1965 — the reduction of a structure's
  stiffness to chosen degrees of freedom (static condensation).
- A. H. Peyrot, A. M. Goulois, "Analysis of flexible transmission lines",
  *Journal of the Structural Division*, ASCE, vol. 104, no. ST5, 1978 —
  an early analysis of a line's cables together with flexible supports
  (cited as the literature names it; not read here).
- B. M. Irons, R. C. Tuck, "A version of the Aitken accelerator for
  computer iteration", *International Journal for Numerical Methods in
  Engineering*, vol. 1, no. 3, pp. 275–277, 1969 — the relaxation factor
  of level 4's staggered passes.
- J. S. Przemieniecki, *Theory of Matrix Structural Analysis*,
  McGraw-Hill, 1968 — the stiffness method with prescribed displacements
  (the equations partitioned into free and given ones; cited as the
  literature names it, not read here).
- The skyline \\( \mathbf L\mathbf D\mathbf L^T \\) solver and the element stiffnesses: see
  [Structure analysis](structures-fe.md#solver).
