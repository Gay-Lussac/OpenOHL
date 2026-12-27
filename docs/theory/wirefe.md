# Finite-element wire systems

Implemented in `crates/ohl-wirefe` — a "semi finite element" approach: each wire span is **one exact elastic catenary element** (no meshing, exact for any sag), strings are truss elements, and the free nodes (clamps, load points, yoke plates) are found by Newton–Raphson in 3D.

## Elastic catenary element

Unstressed length \\( L_0 \\), axial stiffness \\( EA \\), uniform load \\( \mathbf q \\) per unit **unstressed** length (mass is conserved when the wire stretches; the ice and wind, per metre of the stretched wire, are brought to it below). The wire lies in the plane of the chord and \\( \mathbf q \\). In that plane (\\( z \\) opposite to the load), with \\( w = |\mathbf q| \\), \\( W = wL_0 \\), and \\( H, V_0 \\) the tension components at node *i*, \\( V_1 = V_0 + W \\):

\\[ x = \frac{HL_0}{EA} + \frac{H}{w}\left[\operatorname{asinh}\frac{V_1}{H} - \operatorname{asinh}\frac{V_0}{H}\right], \qquad
   z = \frac{V_0L_0 + wL_0^2/2}{EA} + \frac{1}{w}\left[\sqrt{H^2+V_1^2} - \sqrt{H^2+V_0^2}\right] \\]

For given end positions, \\( (H, V_0) \\) come from a damped Newton iteration (exit clauses: 100 iterations; the time limit, 10 s, only guards against a loop). The element returns the end forces and the exact 3×3 tangent stiffness (in-plane: inverse of the flexibility matrix; out-of-plane: \\( H/x \\)), verified against finite differences.

![One span as one catenary element from node i to node j: the tension components (H, V_0) at node i and (H, V_1) at node j along the wire, and the load q per unit unstressed length](../images/theory/catenary-element.svg)

*The elastic catenary element: one span between two nodes, its end tensions found from their positions.*

*Validation:* `wirefe-001…003` against RK4 integration of the elastic wire along its unstressed length (with a tension jump for a point load); `tbirv-001…003` against Irvine's equations and a quadrature of the wire's tangent; `pubcable-001…004` against the numbers printed in papers: a load on a cable, a heavy cable with supports up to 100 m apart in height ([Textbook and published cases](../validation/textbook.md#published-cables-benchmarkswirefepublishedtoml)).

**The weight of a heated span.** A wire keeps its mass when it lengthens without being loaded more: when heated, after creep or a permanent set, past a bimetallic wire's transition. In a line's sections the temperature lengthens each span's unstressed length \\( L_0 \\) (as cut at stringing) to \\( L_0 e^{\alpha\Delta t} \\) (\\( \Delta t \\) from the stringing temperature); the element's own weight per unit of that longer length is therefore \\( w\,e^{-\alpha\Delta t} \\), so the span weighs \\( wL_0 \\) hot or cold. The same for every other lengthening without mass: a span whose reference length grew by a factor \\( k \\) (the linear models' creep stretch \\( 1 + \varepsilon_c \\), the stress-strain curves' correction of step 3 below, the core branch's offset) carries \\( w/(k\,e^{\alpha\Delta t}) \\) per unit of its element length; spread loads on the wire (N per metre of wire, a weight fixed to it) are scaled alike; jumpers too (\\( w \\) over their free thermal strain's factor). Ice and wind are loads per metre of the **real** conductor: they act on the longer or shorter wire as it is, not conserved like the weight (a cold span carries its ice on its shorter length, as it should), and on its elastic stretch too (below). Point loads, bodies and strings are forces, not per metre: unchanged. Before this, the load stayed per unit of the longer length, so a hot span weighed more than its wire by \\( e^{\alpha\Delta t} - 1 \\) (for a 300 m span strung at 25 kN at 10 °C, EA 30 MN, \\( \alpha \\) = 20·10⁻⁶/K: +0.04 % on H at 70 °C, +0.17 % at 150 °C, sag 7 and 13 mm larger; −0.04 % at −20 °C). The closed-form and ruling-span calculations conserve the weight the same way ([Sag-tension](sagtension.md#the-wires-own-weight-is-conserved)), and the three agree: a level 400 m span strung at 25 kN at 10 °C weighs 6288.73 N at 150 °C in each (its data sheet's 1.6 kg/m at 20 °C, per metre at 10 °C), FE 17734.05 N, the closed form 0.013 N less, the ruling-span method 8.28 N more (its additive thermal form) — validation `tbheat-001…003` ([Textbook and published cases](../validation/textbook.md)).

**The weight from the data sheet.** A wire library gives the mass per metre at the data sheet's reference temperature (the wire type's `reference_temperature`, else 20 °C). The element's own weight is per metre of the wire as cut at the **stringing** temperature \\( t_s \\): \\( w_s = w_{ref}\, e^{-\alpha (t_s - t_{ref})} \\) (a metre of wire at a higher temperature holds less of it), and from there it is conserved as above. With stress-strain curves (whose strain form is additive) it is \\( w_{ref} (1 + \varepsilon(0, t_{ref})) / (1 + \varepsilon(0, t_s)) \\), the curves' zero-tension lengths ([Sag-tension](sagtension.md#the-weight-from-the-data-sheet)). Jumpers take theirs at their own temperature. For the textbook wire strung at 10 °C (α = 20·10⁻⁶/K) the weight is 0.020 % more than the data sheet's; validation `tbwref-001…002`.

**Ice and wind per metre of the stretched conductor.** Ice and wind act on the real conductor, which is longer than its unstressed length by its elastic strain (about 10⁻³: 1.4·10⁻³ at 42 kN on 30 MN). An element carries its own weight per unit unstressed length (above) and its ice and wind \\( \mathbf q_s \\) per metre of its stretched length: per unit unstressed length \\( \mathbf q_s\, k \\), with the element's stretch

\\[ k = \frac{L}{L_0} = 1 + \frac{1}{EA\,L_0}\int_0^{L_0} T\,ds_0, \qquad \int_0^{L_0} T\,ds_0 = \frac{G(V_1) - G(V_0)}{w}, \quad G(V) = \tfrac12\left(V\sqrt{H^2+V^2} + H^2\operatorname{asinh}\frac{V}{H}\right) \\]

(exact for the solved element, `CableProperties::stretched_length`). As \\( k \\) depends on the solution, the solve is a fixed point (`Model::solve`): solved with the elements' last stretches (1 at first), the stretches recomputed, solved again from the last positions, until no element's stretch changes by more than 10⁻¹¹ (its ice and wind then within 10⁻¹¹ of themselves, far below the solver's tolerance of 10⁻⁹ of the loads: no reported digit changes). It contracts by about \\( T/EA \\) a pass: three solves in practice, the later ones a few Newton iterations each. A pass whose stretches will still change is solved to a share of that change only (the first to 10⁻⁶ of the loads, a later one to 10⁻² of the last pass's largest change of a stretch, relative to the loads): its loads move by as much in the next pass anyway; the pass returned is solved to the full tolerance with the stretches settled. Exit clause: 20 solves, then an error naming the element whose stretch still changes and by how much. A section in the blocks shares out its length with the same loads (each span's length for a tension found with its own stretch, a fixed point started from the last tension's). Jumper pieces solved as catenaries (taut, or on a support string) do the same; the jumper rod is inextensible ([Jumpers](jumpers.md)). Before this, the ice and wind were per metre of unstressed length: about 0.1 % of them too little, on the unsafe side (−0.047 % on the tension of a 300 m span under 12 mm of ice, 1.5 mm less sag).

**Option: ice and wind per unstretched metre ("as other programs", decided 2026-10-21).** The project's **Project › Criteria › Calculation options** choose per what metre the finite elements carry the ice and wind (the line file's `solver.loads_per`, OHL XML `<solver loads_per>`, `ohl line --loads-per stretched|unstretched`):

- **per stretched metre** — the default, exact, as above;
- **per unstretched metre** — the former treatment, which other programs appear to use (a comparison of a real line with another program's results suggested it): each element carries its ice and wind \\( \mathbf q_s \\) per unit of its unstressed length, \\( k = 1 \\), no fixed point (one solve). It reproduces the results before 2026-10-21 (validation `tbice-002`: 42551.16 N, tbice-001's earlier value).

**Simplification** (the option per unstretched metre; for comparison with other programs, on the user's choice): the conductor carries about \\( T/EA \approx 0.1\,\% \\) less ice and wind than it does, so the tensions, sags and swings in iced and windy cases come out slightly smaller than with the exact treatment — on the unsafe side for clearances (on the example line −0.03 to −0.07 % on H in the iced and windy cases, sags within a few mm, still air identical; `tbice-002`: −0.047 % on H, 1.5 mm less sag). Exact: per stretched metre (the default). The results say which was used: `ohl line` prints it in its header (`calculation: ice and wind per … metre`), saved check reports keep it (`loads_per`), and a change marks every result out of date, naming the option. The own weight is per unstressed metre either way (it is conserved), and the closed forms (ruling span, the sag-tension job) always carry the ice and wind per metre of the stretched catenary ([Sag-tension](sagtension.md#the-wires-own-weight-is-conserved)): the option is the finite elements' only.

**Simplification:** the ice and wind are spread evenly over an element's unstressed length at its mean stretch. The conductor stretches more where its tension is higher (towards the supports), so the real ice per unstressed metre varies along the span by \\( \Delta T/EA \\) (about 10⁻⁵); the element's total ice and wind is exact, its distribution is not. On a level 300 m span under 12 mm of ice (`tbice-001`) the finite elements carry 3.3·10⁻⁷ more tension than an integration of the ice following the local stretch (0.014 N of 42571 N; the sag 2 µm less: on the unsafe side for clearances, the safe side for tensions), the closed form 0.9·10⁻⁷ less (it spreads the own weight evenly instead), so the two differ by 4.2·10⁻⁷ there (2.8·10⁻⁸ on a 100 m span). Exact: the load following the stretch along each element (more elements per span, or an element with a varying load). Wind per metre of conductor (its whole arc, as all of OpenOHL's calculations take it) rather than per metre of span, as codes often give it, is a separate question: on the real arc it is \\( 8f^2/3S^2 \\) more (0.15 % for a sag of 7 m on 300 m), on the safe side.

**The wind's direction on the elements (2026-11-15).** A weather case with
a direction other than across loads each span's elements with the one
wind's part normal to the span's 3D chord (and, as an option, a friction
along it), per metre of the stretched wire as above; its vertical part on
an inclined span joins the weight in the element's load vector \\( \mathbf
q \\) — the element solves any load direction. **Simplification:** the
span's chord for the direction of every element of it (the wire is
steeper than its chord near the supports, and swung); exact: each element
its own direction from the previous pass of the stretch fixed point
(planned). See [Wind on the line](wind.md#one-wind-at-an-angle-the-load-per-span).

## Truss elements

Strings and links: axial force \\( N = \frac{EA}{L_0}(L - L_0) \\), tangent stiffness \\( \frac{EA}{L_0}\mathbf n\mathbf n^T + \frac{N}{L}(\mathbf I - \mathbf n\mathbf n^T) \\). Tension-only members (strings) go slack when clearly shorter than \\( L_0 \\). Weight is lumped half at each end.

A string that **may take compression** and a spacer that **takes compression** act both ways: compressed, the axial stiffness alone (no geometric part), so the bar holds as a strut. Their compression beyond the limit given (the string's *may push, up to*; the spacer's limit, by default the project's spacer compression limit) is **flagged** with the solution (a warning) — the solve does not cap it: a member pushed beyond its limit is the designer's to change ([Strings hanging from strings](#strings-hanging-from-strings); the windows: [Edit on a string](../user-guide/tools-general.md#edit-on-a-string), [Edit on a spacer](../user-guide/tools-general.md#edit-on-a-spacer)). Without it a string or spacer goes slack when pushed. A suspension string pulled **up** by the wire does not go slack: it turns over about its top and is said to be [lifted](sagtension.md#a-suspension-string-the-wire-lifts), **NOT ON THE SAFE SIDE**.

## Newton–Raphson

Unknowns: positions of the free nodes. Each iteration assembles the stiffness of every element and solves \\( (\mathbf K + \mu\mathbf I)\Delta\mathbf x = \mathbf R \\):

- **Levenberg–Marquardt damping** \\( \mu \\) (D. W. Marquardt, "An algorithm for least-squares estimation of nonlinear parameters", *Journal of the Society for Industrial and Applied Mathematics* 11 (2), 1963, pp. 431–441): negligible next to stiff string directions (a string picks up its load in one step) but keeps steps moderate where the structure is still soft — a string at zero force has no pendulum stiffness yet. \\( \mu \\) falls after good steps, so the end is plain Newton (quadratic convergence).
- **Swing-arc projection**: a straight Newton step moves a swinging clamp along the tangent of its arc; with a nearly rigid string, the fake stretch \\( \delta^2/2L \\) creates huge forces. The step keeps Newton's intended string length but puts the clamp back on its arc. A bar between two free nodes (a string hanging from a string) is projected the same way about its end nearer the supports (counted in bars; equally far: its top), with the length change of the ends' relative move. Nodes are placed from the supports outwards, each once the nodes it hangs from are: on its one bar's sphere, or — held by two bars (a V's tip, also the joint closing two chains of strings) — where the two spheres meet nearest to Newton's point; with more bars, a few alternating passes. A node all of whose bars went slack in a step drops back until its bar nearest the supports is taut (slack bars give it no stiffness: Newton cannot bring it back).
- **Line search** on the largest unbalanced nodal force; a step lowering the unbalanced force of all nodes together (root of the sum of squares) by 10 % is also taken — a chain of strings swinging as a whole lowers it while one joint's force may still grow.
- **Step limit for chained strings**: where strings hang from strings, a joint moves at most a third of its shortest string per step (a longer step can fold a chain the wrong way). Models without them step as before.
- **Tolerance**: \\( 10^{-9} \\) of the loads, but not below the floating-point floor \\( 64\,\varepsilon\, k_{max} |x| \\) of stiff members, nor below \\( 10^{-11} \\) of the largest wire \\( EA \\) (the noise of the elements' own iterations). A model far from the origin is solved **about a local origin** (2026-11-16): its first node's x and y rounded to whole kilometres are taken off every node before the solve and added back after it (exact for the given points: the fixed nodes come back bit for bit; a free node's position comes back as the nearest number to the solved one). In projected coordinates of millions of metres a position is resolved to only about \\( 5\cdot10^{-10} \\) m, and both the floating-point floor above (it grows with \\( |x| \\)) and the force noise of stiff strings grew with the coordinates: a section with a stiff string stopped where its floor allowed — up to about 100 N out of balance — and on a real line tensions came out up to 6 % off (293 N in a short span), clamps up to 9 mm and sags up to 6 cm. About the local origin a line solves as it would near the origin (tested: a model and a line far from and near the origin agree to 10⁻⁹ m and 10⁻⁶ N). A model whose first node is within 10 km of the origin is solved as given. The price: about a third more Newton iterations on such lines (they now reach the tolerance they were meant to).
- **Exit clauses**: 100 iterations (the time limit, 120 s, only guards against a solve that never ends); the error names the node with the largest unbalanced force. `OHL_FE_TRACE=1` prints the iteration history.
- **Fallbacks** when Newton stops, in this order (a model Newton solves never reaches them, so its results do not depend on them):
  1. **Load steps**, for a model with point loads or a sideways (wind) part of the wires' load: the wires under their vertical load alone, then the point loads and the sideways part ramped up together, each step from the last solution (at most 40 steps, no step smaller than 1/256 of the loads; a step short of the whole loads is only the next one's start and is solved to 10⁻³ of the loads, the whole loads to the full tolerance).
  2. **Dynamic relaxation**, for **any model** whose Newton (and load steps) failed — each free node a mass moving under its unbalanced force (masses from the stiffness's row sums, never decreasing, so every step is stable), the motion stopped at each peak of kinetic energy — to near equilibrium (10⁻³ of the loads), then Newton from there. First built for strings hanging from strings; since 2026-11-17 also for a model with a **strut** (a bar that takes compression at a free node: on a real line a spacer longer than the gap between its wires stalled Newton at 160–190 Pa, its unbalanced force stuck at 617 N where no step lowered it, the strut's compression making the tangent indefinite); since 2026-12-05 for every model (on a real line an earth wire's span with marker balls, its ends moved by the towers' deflection under 60 N/m of ice and more at calculation level 3, stalled with 3.3 kN out of balance at a node and no step lowering it, and the case failed; with the relaxation every case from 20 to 120 N/m solves, and the cases that solved before give the same results bit for bit). Exit clauses of the relaxation: 50 000 steps, and the solve's own time limit and cancel; it has no clock of its own, so a busy machine takes longer but gets the same result. A long chain in high wind (four strings on one side, five on the other, ending in a V) takes about 2 s this way; a model that fails all the same fails later by the relaxation's time (at most about 5 s for a model of twelve free nodes in a debug build).

  If both fail, the first error (Newton's) is returned.

## Sections: sagging and clamping

A section (dead-end to dead-end, suspension strings, alone or two to a wire point) is built as in the field: every span is sagged at the stringing tension with the strings **plumb** (at their stretched length under the clamp load), which fixes each span's unstressed length. Any other state — temperature (\\( L_0 e^{\alpha\Delta t} \\), the span's own weight kept, see [above](#elastic-catenary-element); the ruling-span method uses the additive form, see [Thermal strain: two forms in use](sagtension.md#thermal-strain-two-forms-in-use)), ice, wind on wires and strings, point loads at predefined sites, broken spans — is then solved with string swing, unequal span tensions and 3D blowout.

![A section in side view: strain assemblies at its ends, suspension strings in the middle, fixed attachment points, free clamps, and one catenary element per span](../images/theory/fe-section.svg)

*A section as finite elements: fixed attachment points, strings as truss elements, free clamps and one catenary element per span (schematic).*

In a line model (`ohl-line`) this is a section **clipped in**. A section still **in the blocks** (the default while designing) rolls instead: in each weather case its total unstressed length, from the sagging condition (a tension, a catenary constant, or a sag in the ruling span or in one span: every span at that tension with the strings plumb; a value given after creep or after load is first worked back to its initial tension, [Sag-tension › Stringing given at a final condition](sagtension.md#stringing-given-at-a-final-condition)), is shared out between the spans **over frictionless sheaves** at its suspension clamps: the wire's tension equal on both sides of each sheave, each span its own \\( H \\) ([Sag-tension › In the blocks: over frictionless sheaves](sagtension.md#sagging-outputs); `solve::over_sheaves`) — or, the option *simplified (equal H)*, so that all have the same horizontal tension: the length of each span for a tension \\( H \\) under the case's load is found exactly, and \\( H \\) is the root of \\( \sum_i L_{0,i}(H) = L_0 \\) (bracketed secant; it is also the first guess of the sheaves). The clamps settle where the strings put them (swung across the line at angles; along it to the sheaves' resultant, or plumb in the simplified model, where equal tensions cancel); the sharing is repeated until they stop moving (≤ 1 µm, 20 passes at most; where they do not — a string the wire nearly or completely lifts — the clamps and the sharing are solved together, since 2026-12-17: [A suspension string the wire lifts](sagtension.md#a-suspension-string-the-wire-lifts)). Point loads are left out of the sharing.

**Simplification:** in the blocks, point loads do not take part in sharing the length between the spans. A loaded span would pull length from its neighbours through the blocks; leaving the loads out keeps its length as in still air, so its sag under the load can be a little larger or smaller than with the loads shared. Exact: point loads in the sharing.

*Validation* (clipped-in sections against an independent solver, [Textbook and published cases](../validation/textbook.md)): `tbrs-002…003` (three spans with suspension strings against the ruling span: −0.73 % to +0.26 % at 80 °C), `tbins-001…005` (a span's blowout, a suspension string's swing in wind, a V's leg forces and its slack leg), `tbcreep-001` (creep as a temperature shift), `tb324-011` (dead-end strings, CIGRE TB 324).

### The clamps where the spans are sagged

Plumb strings are not in equilibrium where the line turns (a 10° angle pulled a string sideways and cut a 25 kN stringing to 23.1 kN in testing), and a strain assembly hangs where its weight and the wire's pull put it. So in a line model the spans are sagged at the stringing tension between the clamps at their **equilibrium** positions, found by a fixed point (`solve::reference`): sag every span between the current clamps, solve the section in the stringing state (still air at the stringing temperature), move each clamp to where it settles — a suspension clamp only across the line: along it the equal tensions cancel wherever it is, and the crew clamps it plumb along the line — and repeat until no clamp moves 1 µm or more in a pass.

**Exit clause:** 20 passes; then further passes only while each moves the clamps less than the one before, at most 200 in all. Past the first 20, a **steady** settling — the largest move shrinking by the same factor \( \rho \) in two passes running (within 0.01, \( 0 < \rho \le 0.995 \)) — jumps ahead to where it tends: each clamp is moved on by its last move times \( \rho/(1-\rho) \), the sum of the moves still to come (Aitken's \( \Delta^2 \) extrapolation of a linearly converging sequence); the pass after a jump is not compared with the one before, and the clamps count as settled only when a pass moves them less than 1 µm, as always. A section that does not settle is not solved: the message names the clamp, its last move in mm and, when it no longer shrank, the move of the pass before, and asks to check the strings there (lengths, weights) and the points its spans run between. (Until 2026-12-09 it stopped at 20 passes. Single short spans between two strain assemblies settle slowly — on a scanned line, nine sections of one span of 34–43 m, some 21–32 m steep, moved their clamps 0.61–0.81 times as much in each pass as in the one before, 2–60 µm still at pass 20 — and were refused while still settling; they are now solved. An invented span of 35 m, 30 m steep, between two strain strings given as geometry only settles by 0.989 a pass, still 0.3 mm a pass after 200 plain passes: with the jumps under 1 µm in 28.) The tolerance is unchanged, 1 µm, and the first 20 passes are the same, so a section that settled in them is solved exactly as before (on a scanned line of 589 sections, the other 580 gave the same points and spans to the last digit written), and one solved now is settled to the same tolerance: no result is coarsened.

## A weather case per span

*Built, in active development (not approved yet).* A section can be
solved with a **weather case per span** (`ohl_line::solve::SpanCases`,
`solve_section_span_cases`; in the plain section model
`ohl_wirefe::State::span_states`): the section has its case, and some
spans carry a case of their own — one span iced while its neighbours are
not (danger trees' unbalanced ice), unequal ice along a section, later
galloping's unequal ice. A span's own case sets everything that acts on
that span: its load per metre (weight, ice, and the wind on its **iced**
diameter from its side), its temperature (the thermal strain of its
unstressed length; with stress-strain curves, the curves' strain at its
tension and temperature), the forces on the bodies on it (their ice and
wind) and its surface radius. The section's case sets the rest: the wind
on the strings, the jumpers on the clamps, the core branch of a
bimetallic wire (one per section) — and the rolling of a section **in
the blocks**: it rolls in the section's case, and the spans' own cases
then act on the wire clipped in, as point loads do (ice arriving on one
span of a strung line swings the strings into it; it cannot draw wire
from its neighbours through the blocks).

With every span in the section's case the section is solved exactly as
with that one case, bit for bit (tested on every section of the example
line, still, hot, iced and windy). The ruling-span method has one tension
for all spans: spans in different cases are refused there (an error that
says so), only the finite elements solve them.

**Simplification:** the strings take the wind of the section's case;
when a span's own case has another wind, the strings at its ends do not
see it. Exact: each string the wind of the spans next to it. (Unbalanced
ice keeps the wind of the section's case on its span, so it is exact
there.)

Checked against an independent evaluation (validation
`spancases-001`…`003`, `benchmarks/wirefe/span_cases.toml`): two level
300 m spans, a 3 m suspension string between them, span 0 iced by
10 N/m more — the string swings 2.89° into span 0, whose horizontal
tension is 338 N above the other's (\\( H_0 - H_1 = T \sin\varphi \\) at
the clamp) — and span 0 at 60 °C with span 1 at 15 °C (the string swings
2.34° towards span 1; each span keeps its weight): the closed-form elastic catenary of each span and
Newton on the clamp's position, its own implementation; the solver agrees
to 10⁻⁷.

![Two spans either side of a suspension string, the left one iced; the string swung by the angle phi into it, and the horizontal tensions H_0 and H_1 at the clamp](../images/theory/span-cases.svg)

*A span in a weather case of its own: the string swings into the iced span until \\( H_0 - H_1 = T\sin\varphi \\) at the clamp (schematic).*

What this shows that the equal-tension (ruling span) model cannot: in the example job, support 3 is a **valley structure** (a 25 m descent into it, a 40 m rise out of it). Its weight span is only ~55 m, so in high wind its string swings ~89° — a real design issue (V-string, hold-down weights or a taller structure).

## Local winds per span

*Built, in active development (not approved yet).* Roadmap O15 (decided 2026-10-25: "a factor, for every wind case"). A section's spans may be
given a **local wind factor** (`wind_factors` in the line file,
[`Section::wind_factor`](../user-guide/line-file.md#local-winds-per-span)):
in every weather case with wind, the wind pressure on that span is the
case's times the factor — 1.2 on an exposed ridge, 0.7 in a sheltered
valley, 0 where the span sees none. A span without a factor takes the
case's wind. The solver gives each such span its case with the pressure
scaled (a weather case per span, above), so everything the wind does on
the span follows: its load per metre (on its iced diameter), its blowout
and tension, the forces of the wind on the bodies on it, the spacers on
it. With every factor 1 (or none) the section is solved exactly as
before, bit for bit (tested on every section of the example line); the
same factor on every span is the case's wind times it (tested to
rounding, strings included).

What takes the local wind besides the spans (every place in the code that
takes the case's wind for the wires):

- **the strings** at a point: the larger of its two spans' factors;
- **the jumpers** and the strings holding them: the largest factor of the
  spans next to the structures at their ends (`Line::jumper_wind_factor`);
- **the rolling** of a section in the blocks: each span its own wind while
  the length is shared out (the spans' own cases of unequal ice still
  roll in the section's case, as before);
- **the ruling-span method** (one tension for all spans): the case's wind
  times the section's largest factor, on every span;
- **the permanent stretch** after creep or after the heaviest load (one
  per section): its weather cases' wind times the section's largest
  factor;
- every check that solves the line in a case — the clearances' blowout
  and swing arc, the distance under unequal wind (each wind level taken
  times each span's factor: each span steps up to its own wind), the
  structure loads, the string and tension checks, galloping (the ellipses
  on the sag solved in the case) — through the solver;
- **the wind span** of the allowable-spans check (Method 1): each half
  span times its factor.

**Conservative:** the strings take the larger factor of their two spans
(they swing at least as far as with either; the exact wind on a string is
between the two); a jumper and the strings holding it, the largest at
its structures.

**Conservative:** the ruling-span method and the permanent stretch take
the section's largest factor on every span: the tension, the blowout
and the stretch are those of the windiest span; on the spans with less
the swing is overestimated (on the safe side towards objects beside the
line, more than real towards the wires on the other side). Exact: the
finite elements (the default), which take each span's own.

**NOT ON THE SAFE SIDE: a factor below 1.** The factor takes 0 to 10;
below 1 it lowers the wind on the span in every weather case with wind,
and with it the span's blowout, the wire tensions, the structure loads
and the clearances computed from them. *What is left out:* the case's
full wind on that span. *Why it can be unsafe:* a shelter (a valley
side, a wood, buildings) that is not there for every wind direction and
season, or is lost later (trees felled, buildings removed), leaves the
span in the full wind the line was not checked for — larger blowout
towards objects beside the line, higher tensions and loads. *What makes
it safe:* a factor taken from local evidence — a wind study of the site
or the design code's terrain factor for that place. Every check whose
results it lowers says so in its results, naming the spans with a factor
below 1 (the clearances, the clearance zones and safety volumes, the
vegetation check, the distance between wires, the string and tension
checks, the internal clearances and the structure loads; **Decision
(2026-12-07):** "go ahead with recommendations"); the ice factors below 1
the same way ([what a solve leaves out](clearances.md#what-the-wires-solve-leaves-out)). The input range is
kept: a factor below 1 stays possible where the evidence gives one.

**Simplification:** one factor for every weather case with wind, the same
on the ice-with-wind cases as on the wind alone; the side and the
temperature stay the case's. A wind study that gives another ratio for
another case, or another direction, is not modelled (open, to decide:
a factor per case, a direction). The structures' own wind (the wind
bands, the member wind, the pole) is the case's, not scaled by the
spans' factors: a structure on a ridge gets its own through the load
case's `[case.structure]` or a wind study per structure.

Checked against an independent evaluation (validation
`localwind-001`…`004`, `benchmarks/wirefe/local_wind.toml`): one level
300 m span between fixed points in 500 Pa with factors 1, 1.5, 0.6 and 0
— the load constant along the span in a plane tilted by
\\( \arctan(f\,p\,d\,k / w) \\) from the vertical (\\( k \\) the span's
stretch, the wind per stretched metre), the closed-form elastic catenary
in that plane; the solver agrees to 10⁻⁷ (blowout 41.26° at factor 1,
52.77° at 1.5, plumb at 0).

## Local ice and local conditions

A span may carry its own **ice factor** as it carries a wind factor
(`ice_factors`): in every weather case with ice, its ice thickness (and
a given ice load) times the factor, the span's own weight unchanged; the
ruling span takes the largest of the section's (on the safe side for the
tension). With a factor of 1 everywhere the section is solved as before,
bit for bit.

The **permanent stretch** after creep and after the heaviest load takes
the largest ice factor of the section too, beside its largest wind factor:
the wire is stretched by the ice that hangs on it. **Conservative:** there
is one permanent stretch per section, that of its most heavily loaded
span; the spans with less ice sag less than shown in the final conditions.
Exact would be a stretch per span, which the wire shares out again over
its suspension strings (not modelled). Until 2026-12-23 the criteria
case's ice was taken without the factor, **not on the safe side** above 1:
in the test, two level spans of 300 m, 8 mm of ice and a factor of 3, the
sag at 80 °C after creep was 10.95 m instead of 11.08 m, after load
10.94 m instead of 11.04 m. A check that does not take the structures'
local conditions has their stretch neither: only a span's own factor
always counts.

A **jumper** takes the largest ice factor of the spans next to the towers of
its ends, as it does for the wind (**Conservative:** a jumper beside one
exposed span carries that span's ice). Until 2026-12-22 it carried the
case's ice without the factor, which was **not on the safe side** for a
factor above 1: too little load on its clamps.

A weather case may give the **least ice load** its local factors leave
(`ice_load_min`, 2026-12-22): a span with ice load \( q \) and factor
\( f \) takes \( \max(f q, q_{min}) \). Without it a factor below 1 is
**not on the safe side** where a design code asks for a minimum on every
span: the ice goes under the code's without a word. It is given per case,
as only the code knows its minimum. Uneven ice inside a load case is meant
to go below it and is not limited.

A structure's **local conditions** (`local` in the line file: factors on
the wind for strength and for clearances and on the ice on the wires;
the ice on its members; its snow on the ground, given or by SIA 261 (10)
from the reference altitude) are taken by a check with *Use local
conditions*: each span's wind and ice factors are its two structures'
worst (default) or mean (`solver.local_spans`), a span's own kept
(`ohl_line::local::localized`), and the wires are solved again with
them — for strength with `wind_static`, for clearances with
`wind_clearance`.

**Conservative:** the worst of the two structures' factors on the whole
span (the default); the mean is the option where a wind or snow study
supports it.

## A load case's own weather on single spans

*Built, in active development (not approved yet).* **Decision (2026-11-29):** "go ahead with the ice and wind on a single span." A load case's span rules (`[[case.spans]]`, [Load cases](../user-guide/loads.md#version-8-ice-and-wind-on-single-spans-casespans)) give some spans of the sections through a structure their own share of the weather case's ice and wind, and an added weight, **relative to that structure**. The solve takes them as [a weather case per span](#a-weather-case-per-span) does, on a copy of the line (`ohl_line::Section::case_spans`, never in files):

- a span's **ice load** times the rule's factor \( f \) (over its local ice): a load given scaled; a thickness \( t \) on a wire of bare diameter \( d \) replaced by \( t' = \tfrac12 \left( \sqrt{d^2 + 4 f\, t (t + d)} - d \right) \), the thickness whose ice (cross-section \( \pi t (t + d) \)) weighs \( f \) times as much at the same density — the design codes give their unbalanced ice as a share of the ice **load**, and the iced diameter the wind meets follows from it;
- its **wind pressure** times the rule's factor (over its local wind);
- an **added weight** per metre of each subconductor, as cut (as its own weight: kept as the wire stretches), with no wind area — spread over the whole span as a spread load is;
- each acts on the wire clipped in, as a span's own case: a section in the blocks rolls in the section's case.

A structure no span passes through (it holds only a jumper) has no span the rules could name: none takes effect there, and the case's notes say so, **NOT ON THE SAFE SIDE** ([the guide](../user-guide/loads.md#version-8-ice-and-wind-on-single-spans-casespans) says what makes it safe). The strings at a point take the larger of its two spans' wind factors, the rules' included (**Conservative:** they swing at least as far as with either). A fixed post insulator, and a string or a hinged post that holds only the end of a jumper, no span, take, for the wind on themselves, the largest factor of the spans beside their structure, never below 1 (`ohl_line::post::own_wind_factor`; a fixed post since 2026-12-26, the others since 2026-12-27; before, the case's own wind). **Conservative:** less wind on a span takes none off them. The final state of the after-creep and after-load conditions (the stretch, a property of the wire's history) and the stringing reference take the line's own factors only: the case's rules are no part of them. A jumper takes, for its ice load and for its wind pressure, the larger factor of the spans at its two ends (`ohl_line::Line::jumper_case_factors`: at a wire point the spans next to it of every section there, at a tap the span it hangs on; a span without its own weather counts 1), its ice thickness made the one weighing that much on the jumper's wire as for the spans (**Decision (2026-11-30):** "You can fix the small things already"). **Conservative:** the jumper hangs between the two spans and takes at least the weather of either, and more than the weather case only where a rule gives a span at its ends more. A rule's added weight acts on the spans' wires only. **NOT ON THE SAFE SIDE** where a rule gives one: *left out* — that weight on the jumpers; *why it can be unsafe* — their downward loads on the clamps can then be larger than shown; *what makes it safe* — a margin on the jumpers' vertical loads. The structure bodies take the weather case's ice and wind (or the case's `[case.structure]`). **NOT ON THE SAFE SIDE** where a rule's factor is above 1: *left out* — that factor on the bodies' ice and wind; *why it can be unsafe* — their wind and ice can then be larger than shown; *what makes it safe* — the bodies' own values in `[case.structure]`, or factors of at most 1 with the larger ice in the weather case. Where every factor is 1 or less, the weather case's values are conservative for the bodies.

**One solve per structure, grouped.** The spans behind one structure are ahead of the one behind it, so each structure takes the line solved with the rules about itself and keeps only its own loads. With rigid structures (calculation level 2) a structure's loads come only from the sections through it and those solved together with them (shared strings, spacers, a jumper with an end at it); structures whose such sections are apart are solved in one line solve, each keeping its loads — exact, as the sections are independent finite-element models (tested: rules of factor 1 give the uniform case's loads bit for bit). At level 3 and 4 the structures' deflection couples every section: one coupled line solve per structure, each load never below the rigid one. The spans a rule counts at level 2 are those of the sections through the structure: exact (a rigid strain structure keeps a section's loads apart from the next). At level 3 and 4 the strain structures ending the structure's sections deflect under their other sections' loads and so move those sections' ends: the spans are counted along the route (**Decision (2026-11-30):** "You can fix the small things already"; `spans::spans_at` with `along_route`): from the far end of each wire's section on into the sections continuing it there — at the same wire point or joined to it by a jumper, its conductor path — end to end, the side and the count running on, the rules taking the wire as it is at the structure. A wire beginning beyond a strain structure is not one of the structure's wires and keeps the weather case. Each load stays never below the rigid solve's (level 3 and 4).

Checked against hand calculations (tests `ohl-loads` `span_tests`, invented lines): ice behind a strain structure between two single 300 m spans pulls it back by the iced span's tension less the bare one's, the iced tension from the parabola's change of state \( H^2 (H - H_0 + \tfrac{EA w_0^2 L^2}{24 H_0^2}) = \tfrac{EA w^2 L^2}{24} \) (within 2 %); one wire iced behind and every other span at 0.4 of the ice twists the structure by that wire's unbalance alone (the other wire balanced to below 1 N); the wind behind a straight structure only halves its transverse load (\( p\,d\,L/2 \), within 1 %); at a 20° angle the transverse and longitudinal loads are \( (H_b + H_a)\sin 10° \) and \( -(H_b - H_a)\cos 10° \) with the two spans' tensions from the uniform cases (within 0.5 %); an added weight of once the wire's own weight equals an ice load of that weight per metre; at a suspension structure the string swings back and the longitudinal load is less than at a strain structure.

Validation `spanrules-001` (`benchmarks/wirefe/span_cases.toml`): the section of `spancases-002` in a load case whose weather case ices every span by 10 N/m and whose rule takes the ice off the spans ahead of the structure — at the middle structure span 0 behind is iced, span 1 ahead bare, `spancases-002`'s line state — gives on its string's top the difference of the two spans' tensions of the independent evaluation, \( H_1 - H_0 = -338.75 \) N (towards the iced span).

## A broken wire

*Built, in active development (not approved yet).* Roadmap O9 (decided 2026-10-19: the core gets a broken-wire case type for the design-code
plugins; 2026-10-25: "per span and set, in a load case"). A section is
solved with the wire of one span **gone**
(`ohl_line::solve::solve_section_broken`): the section as it is in the
case — each span's unstressed length that of the whole section in the
case's condition (a section in the blocks rolled in the case first, then
held in its clamps) — with no element in the broken span. Its two clamps
are each a **free end held by its strings alone**: the section falls
into two independent pieces, each with its remaining spans, joined to the
other only through the structures. A suspension string at the broken
span's back end swings back towards the spans left behind it until the
string, its weight and the remaining span's end force are in equilibrium
(the moment about its top: \\( \tan\varphi = H / (V + W/2) \\), \\( V \\)
the wire's vertical pull at the clamp, \\( W \\) the string's weight); the
remaining spans of that piece re-solve with the clamp where it went
(each span its own tension, the strings further along swinging less and
less). The other wires stay as they are. The structure next to the break
takes the remaining span's pull along the line: the **unbalanced
longitudinal load** of the design codes' security cases. A section end
next to the broken span (its first or last point) holds no wire: its
strings hang under their own weight, with the wind on them (a
counterweight there is added with the [structure
loads](structure-loads.md#strings-and-counterweights-without-a-wire)).

A **bundle**'s broken wire is its whole phase: every subconductor broken
in that span (the solve follows one subconductor for the bundle) —
unless the load case says how many of them break ([some subconductors of
a bundle](#some-subconductors-of-a-bundle-broken), below).

(The plain section model of the sag-tension jobs had a broken span
before — `ohl_wirefe::State::broken_spans`, a job's `[[fe.broken]]` —
in one weather case for a section of its own; this is the line's: its
structures, strings, condition and load cases.)

**Conservative:** a bundle broken as a whole phase — a code that breaks
one subconductor leaves the others carrying (less unbalance). It is the
default; a partial break must be asked for.

### Some subconductors of a bundle broken

*Built 2026-11-11, in active development (not approved yet); roadmap
O22 item 7.* A load case may break \\( k \\) of the \\( n \\)
subconductors of a bundle in a span (`subconductors = k` of its
`[[case.broken]]`; `ohl_line::solve::solve_section_breaks`). The solve
follows one subconductor's share of the bundle (\\( 1/n \\) of the
strings' weight and of the loads), so the span keeps **one element with
the share left**, \\( r = (n-k)/n \\): \\( r \\) times the axial stiffness,
the own weight per metre, the spread loads and the ice and wind; its
unstressed length as cut. The objects on its span points stay (the wires
left carry them). \\( k = n \\), or none given, is the whole-phase break
above, bit for bit; 0 and more than \\( n \\) are refused. A section in
the blocks rolls before the break, as for a whole one.

The statics at the clamp next to the break, along the line, with the
tensions per wire:

\\[ n\,H_{back} - (n-k)\,H_{ahead} = \text{the string's horizontal pull.} \\]

A suspension string takes little along the line, so the wires left carry
nearly the pull of all the wires behind them: their tension rises by
about \\( n/(n-k) \\). On the benchmark's two 300 m spans strung at 28 kN
(`brokenwire-004`, a twin bundle with one subconductor broken): the wire
left at **41.83 kN**, the two behind at 21.32 kN each, the string 6.1°
off plumb, and \\( 2 \times 21\,321.30 - 41\,825.14 = 817.46 \\) N along
the line on the structure — against about 19 kN with the whole phase
broken. With one wire left of four (`brokenwire-005`) it carries
74.2 kN. The tensions reported for the span are **per wire left** (the
element's tension over \\( r \\)) — what the strength warning and a
tension rule see; the end pulls are the whole bundle's. Stress-strain
curves take the span's tension per wire left too (checked against a
linear cable with straight-line curves).

**Two readings, each solved as its own case** (2026-11-25; before, the
first only, the second said NOT ON THE SAFE SIDE). After the break the
broken subconductor's two pieces stay clamped at their ends and held by
the spacers of the wires left; where they are depends on the spacers'
grip and on whether a broken end reaches the ground. Neither extreme is
safe for every force, so both are solved
(`ohl_line::solve::Break::hanging`), and a load case is solved as two
cases, `<case> (broken subconductors gone)` and `<case> (broken
subconductors hanging)` (`ohl_loads::expand_cases`, wherever loads are
computed: the structures' checks, Compute structure loads, OHL-Structure's
library cases); every check takes each as its own case and keeps the
worst, naming it:

- **gone from the span** — the span carries the share left \\( r \\) of
  the weight and loads: the least pull left in it, so the **larger
  unbalance along the line** at the structures next to the break (still smaller than the
  whole phase broken, the default);
- **hanging in the spacers of the wires left** — the span keeps \\( r \\)
  of the stiffness but carries the **whole bundle's** weight, spread
  loads, ice and wind, the broken pieces' own tension taken as none: the **larger
  tension of the wires left** (so the larger pull at the section's ends)
  and the **larger vertical loads**.
  **Conservative:** a broken end resting on the ground (which would take
  some of its weight off the wires left) is left out, and a broken piece
  taut enough to share the pull would lower the tension of the wires
  left.

On the benchmark (`brokenwire-006`, the twin bundle of `004` with the
broken subconductor hanging): the wire left at **50.26 kN** instead of
41.83 kN (+20 %; one wire left of four, `007` against `005`: 93.22 kN
instead of 74.20 kN, +26 %), the load down on the middle structure
10.39 kN instead of 7.99 kN (+30 %: by statics about the whole bundle's
weight of a span and the string, \\( 2 \times 15.97 \times 300.12 + 800 =
10\,386.9 \\) N), the unbalance along the line 0.35 kN instead of
0.82 kN. The statics at the clamp hold in both readings
(\\( 2 \times 25\,304.44 - 50\,259.16 = 349.73 \\) N, the string's
horizontal pull). The tension per wire left is what the strength warning
sees ("above the wire's strength"). On the example line with its first section made a twin bundle and one subconductor of span 2 broken (2026-11-25): at the suspension structure next to the break 0.63 kN along the line gone against 0.29 kN hanging, but 12.3 kN down hanging against 9.5 kN gone, and at the section's two dead-ends 49.1 and 49.5 kN along the line hanging against 43.8 and 44.9 kN gone (the wires left pull harder) — neither reading bounds every force; the run took 0.94 s against 0.90 s with the whole phase broken. Expected cost: such a case solved
twice (one more section solve per reading).

**Which subconductor breaks** does not change the loads on the structure:
the solve follows one wire per phase (the subconductors are alike, and the
few centimetres between their heights are left out), and a string pinned
at its attachment point takes the bundle's pull through that point
whichever side it comes from — the yoke turns until it does. So a case
names how many subconductors break, not which; "every one in turn" would
give the same loads.

**NOT ON THE SAFE SIDE**, said in the load case's notes: a set hung from
**two strings or more at separate points** of the structure (a double
tension string) and modelled as **one attachment point** — the couple of
the bundle's one-sided pull (the broken subconductors' tension times their
distance from the bundle's centre) is not put on the structure, so the
cross-arm's torsion and one string's attachment load can be larger than
computed; add that couple by hand (the strings as points of their own is
a planned step). And a load case solved outside the checks (not expanded,
e.g. a direct call of the solve) gives the gone reading only and says that
the tension of the wires left and the vertical loads can be larger.
Exact: the broken pieces with the spacers' own statics, the yoke and each
string.

**Simplification:** the string's stiffness is taken as given for one
subconductor's share of its force (the line's model of a bundle: the
strings' weight is shared, their stiffness is not, so a string stretches
\\( 1/n \\) of what it really does — 0.2 mm on the benchmark); the
benchmark's reference does the same, so that it compares the break
alone. Refused as for a whole break: the ruling-span method, a spacer or
a jumper on a span point of the span.

*Validation:* `brokenwire-004`, `005` (gone), `006`, `007` (hanging; an
independent evaluation: both spans as closed-form elastic catenaries,
Newton on the clamp; the
statics above to \\( 10^{-7} \\) N in the reference, \\( 10^{-3} \\) N —
the solver's tolerance — in the unit test); unit tests in `ohl-line`
(\\( k = n \\) equal to the whole break, 2 of 4 equal to 1 of 2 per wire,
the curves' tension per wire; hanging: the structures carrying the whole
weight as intact, more tension and more down, less along) and
`ohl-loads` (the file, the notes, the loads, the two readings as two
cases).

**Simplification:** the static state after the break: the dynamic
impact of the wire letting go (a code's impact factor goes into the load
case's longitudinal factor) is not modelled; nor the broken pieces lying
on the ground (their weight hanging from the clamps); the objects on the
broken span fall with it. A section sharing strings with others (a TAK)
is broken with the others as solved whole. A string at a section end
next to the break hangs plumb (its weight shared equally by its
structure points: exact for one string, approximate for strings of
another arrangement). The jumpers on the clamps keep their loads of the
whole line. Refused: the ruling-span method (one tension for every span),
a spacer or a jumper on a span point of the broken span.

**Every span, one at a time:** a load case may break every span of the
section in turn (`span = "every"`): a solve per span, and for each
structure point the largest of each force component (transverse,
longitudinal, vertical; by size, its sign kept) with the span that gave
it. The components may come from different spans, each at least as large
as that of any one break. That is **not** a bound of the uplift — an
uplift smaller than another break's load down is not kept, and it has an
allowable value of its own — nor of a force that combines the
components — a member force \\( a\,T + b\,L + c\,V \\) — nor does it keep
both directions along the line. Example:
break 1 gives \\( (L, V) = (+10, 1) \\) kN at a point, break 2
\\( (-9, 5) \\) kN; the envelope is \\( (+10, 5) \\) kN, which for
\\( L - V \\) gives 5 kN, while break 2 alone gives −14 kN. So the
**finite-element, pole and allowable-loads checks take every break as its
own load case** (`CaseLoads::broken_each`) and keep the worst usage, the
span named ("… (span 2 broken)"); the allowable loads take the envelope too
(never less than before 2026-12-24, when they took it alone and an uplift
could be lost). OHL-Structure gets the line's values of each break as cases
of their own, `<case> (span k broken)`. Tests:
`every_span_broken_checks_each_break_on_its_own`,
`an_uplift_of_one_break_is_checked_against_the_allowable_loads`
(ohl-loads).

Checked against an independent evaluation (validation
`brokenwire-001`…`003` (the whole phase; `004`…`007`: some
subconductors, gone and hanging), `benchmarks/wirefe/broken_wire.toml`): the
section of `spancases` (two level 300 m spans, a 3 m suspension string
of 800 N, strung at 28 kN at 15 °C), span 2 broken at 15 °C — the string
swings 73.27° back into span 1 (\\( \tan\varphi = 9538.5 / (2466.7 + 400)
\\), by hand), the remaining span slackens to 9.54 kN, and the middle
structure takes 9.54 kN along the line; at −5 °C; and span 1 broken (the
mirror image): the closed-form elastic catenary of the remaining span and
Newton on the clamp's position, its own implementation; the solver agrees
to 10⁻⁷.

## Point loads: marker balls and other bodies

A point load in a span is a weight at a fraction of the span, and may also be a body of some size: a marker ball, an obstruction light. It's given a shape — a sphere of diameter \\( D \\), a cylinder, a box, or given areas (a wind area \\( A \\) and the surface \\( S \\) that takes the ice) — and a drag coefficient \\( C_d \\) (default 1). In a weather case it carries:

- **Ice:** the wire's radial ice thickness \\( t \\) (the case's thickness, or with an ice load the thickness that load makes on the wire's bare diameter, at the case's ice density or else glaze ice, 913 kg/m³), as a shell of \\( \frac{\pi}{6}\left((D+2t)^3 - D^3\right) \\) on a sphere, or the volume of a cylinder or a box with its sizes grown by \\( 2t \\), less its own (since 2026-12-24; before, a layer \\( t \\) on its surface, which leaves out the ice along its edges: 29.5 N instead of 43.7 N on a cylinder 0.1 m × 0.3 m under 30 mm), or \\( S\,t \\) on given areas (**not on the safe side** for a body small against the ice, whose edges it leaves out; safe: the body's shape, or a larger \\( S \\)), at the case's ice density (glaze ice when the case gives none: **Simplification**, the thinnest ice that load can make, so the least wind on the iced body; see [Weather cases](../user-guide/weather.md)).
- **Wind:** \\( F = p\,C_d\,\frac{\pi}{4}(D+2t)^2 \\) on a sphere, across the span, from the case's side (a cylinder or a box: its projected sizes grown by \\( 2t \\); a given area \\( A \\) is grown by the ice as a sphere of that area).

On a bundle the forces are shared by its subconductors; an object ticked *per subconductor* is one on each, its forces × the subconductors ([Objects on the wires](line-objects.md#on-a-bundle)). These loads can matter: a 0.6 m ball takes about 180 N of wind at 650 Pa and, with 16 mm of ice, about 170 N of ice, several times its own weight. A dozen of them on a long earth-wire span add a quarter or more to the wind on the wire. Without their wind area a long marked span swings metres less than it should.

**Simplification:** a body's drag coefficient is 1 unless given, and its ice is the wire's radial thickness. Both are stand-ins: a code or the maker may give other values, either way. Exact: the body's own drag and ice from the data.

### A constant force across or along the line

*Built, in active development (not approved yet).* The object on a span point may also carry a **constant horizontal force** (`force_across`, `force_along`, N, the whole bundle's): the pull of a tap, a hold-down, a stay. With \\( \mathbf{a} \\) the unit vector of the span's chord in plan, ahead in the section's order, and \\( \mathbf{r} = (a_y, -a_x, 0) \\) the one to the right looking ahead, the node of the point carries

\\[ \mathbf{F} = \frac{1}{n}\left(F_{\text{across}}\,\mathbf{r} + F_{\text{along}}\,\mathbf{a}\right) \\]

beside its weight, ice and wind (\\( n \\): the bundle's subconductors; the model is one of them). It is the same in every weather case: not scaled by the case's wind or ice, whatever the wind's side. The finite elements take it as any nodal load; nothing else changes.

Hand checks: a force across at the middle of a level span moves the wire by about \\( P S / (4H) \\), the taut string's value (500 N on 300 m at 20 kN: 1.875 m; the wire 1.848 m, its tension rising to 20.29 kN); a force along is exactly the difference of the horizontal tensions on its two sides, \\( H_{\text{behind}} - H_{\text{ahead}} = F_{\text{along}} \\); the supports carry every load.

- The force is **as given**: the user's value, on the safe side or not as that value is. It reaches the structures through the solved pulls; a structure load case's factors act on those attachment loads as a whole, so on its part of them too.
- A section in the blocks shares its length between the spans without the point loads ([above](#sections-sagging-and-clamping)), the constant forces as the weights: the **Simplification** said there.
- **NOT ON THE SAFE SIDE with the ruling-span method:** that method leaves point loads out — weights and constant forces alike. A section solved by it says so in every weather case, naming them ("point loads (P1: across 400 N) left out by the ruling-span method — their weight and pull are missing, so the sag can be larger; use FE").
- A jumper's point takes no constant force (refused when the line is read).

*Validation:* `ptforce-001…002` (`benchmarks/wirefe/point-force.toml`): two elastic pieces by quadrature joined at a loaded node, to 10⁻⁷ on the forces.

## Line sections: strain assemblies, bundles, jumpers

In a line model the strings holding the wire at each point are built as the structure gives them ([line file](../user-guide/line-file.md#points-strings-and-wire-points)): its points are fixed nodes, its wire points free nodes, its strings bars. One string from the structure in the middle of the section, hanging below its top, is a **suspension string**; the section's ends, and middle points held by one string not below its top, are **strain assemblies**: a free clamp on a member from the fixed attachment point, lined up with the conductor by equilibrium, so it moves with every weather case. A strain string given without a weight (geometry only, e.g. imported) gets the weight that holds it where the data puts it in the stringing state. Without a weight means a resolved weight of 0 N — from its own data or from an insulator assembly that gives 0 N — whether or not it names an assembly (2026-10-21; before, a string naming one never got the estimate, and linked to "0 N" library entries a real line's strain strings lost it: median sag differences to another program's results grew from 0.7–2.4 cm to 2–9 cm). An assembly with a real weight gives that weight. A point whose wire point and attachment point coincide is fixed. A **bundle** is solved as one subconductor carrying its share of the strings' weight and wind area; the string forces and reactions reported are the whole bundle's.

**Simplification:** the weight given to a strain string without one (0 N resolved, its own or its assembly's) is fitted to the drawn geometry, not taken from the hardware; it is as good as the drawing (either way). Exact: the string's real weight in the insulator library.

**Simplification:** the subconductors of a bundle are taken as hanging alike (one subconductor solved, times their number). Unequal ice or wind on the subconductors, and the bundle twisting, are not modelled; either way. Exact: each subconductor and the spacers in the model. **Jumpers** are solved separately, between the solved clamps, as inextensible elastic rods with bending stiffness (see [Jumpers](jumpers.md)).

## Strings hanging from strings

Any assembly is strings between fixed points (on the structure) and free wire points: a string below two strings has a free wire point between them and a free clamp; two tension strings from a string's wire point, a free node with two tension strings to two sections' clamps. Each string is a bar of its given length (top to wire point as given), tension-only unless it **may take compression**: it then acts both ways — compressed, its stiffness is the axial one without a geometric part, so it holds as a strut — and its force beyond the given compression is **flagged** with the solution (the solve does not change it: a buckled member is the designer's to change). Its weight and wind area go half to each end (wind across the line at the section point).

**Settling while sagging.** In the stringing reference and while a section in the blocks rolls in the simplified model, the clamps are moved back across the line after each solve: along the line equal tensions cancel at any position (a neutral direction the iteration would creep along), and the crew clamps in plumb along it. Over sheaves each clamp's assembly is instead solved alone under the wires' pull with its part along the line the sheaves' (the equal tension leaves one on unequal or inclined spans): the string swings along the line to it, exactly, without the slow creep a free clamp on the stiff wire would show. A suspension string swings back into the plane across the line keeping its radius; a V turns about the axis through its tops. Any other assembly is solved again on its own, from its solved shape, under its weights and the wires' pull on the clamp (what balances the strings and loads there) less its part along the line — exact for a V with a string below and every other shape. A **pivoting post** (a hinged post with one brace, free to turn about the line through their bases: nothing in it holds it there, so solved alone it would turn without end) is turned back about that line to where it is given to point, in both models; it swings in the solve that follows, held by the clamped wire ([Post insulators](post-insulators.md#a-pivoting-post-held-by-what-is-attached-to-it), 2026-11-15).

**Sections sharing an assembly** (the end of one section and the start of the next hang on the same strings) are solved together, Dirichlet–Neumann:

1. each section alone first, the other sections' clamps in its assemblies held where given;
2. the **stiffest** section through a shared assembly solves it with the other sections' wires pulling on their clamps (their last pull, as a load on those free nodes); the others hold their clamp where that solution puts it, which gives their pull for the next pass. Stiffest along the line at its end there: the least compliance \\( \sum_i L_i/EA + w^2 L_i^3 / 12 H_i^3 \\) over its spans as solved alone (the ruling span's: span lengths \\( L_i \\), horizontal tensions \\( H_i \\), the case's load per metre \\( w \\)); of equals, the first in the line's order;
3. the pulls on the held clamps are relaxed with Aitken's factor from the last two passes, half way at first, between 0.02 and 1;
4. until the pulls on the held clamps change less than 0.1 N (or 10⁻⁶ of themselves); not in 30 passes: an error for the sections of the group, naming the pull still changing and by how much.

Why the stiffest: a held section's pull changes by its stiffness times the move of its clamp, and that move is the pull's change over what holds the clamp back (the solving section and the strings). The pass multiplies a pull's error by minus the ratio of the two. Held, a short single span against a long section on a swinging string (on the second existing line, freshly imported) pulls some 20 times harder for a move of its clamp than the long section and the string hold it back: the pulls overshot in turn by hundreds of kN, the string swinging metres either way, and never settled, not with half steps nor with Aitken's (28 passes in still air, failing in other cases) nor with a secant (Anderson) step. Solving the TAK, the stiff span takes the long section's pull, and the pass multiplies the error by about −1/20: 5–15 passes in every case, both wind sides. (Taken whole, two similar sections' ends pull back and forth: a TAK damped by only 0.89 a pass, half way by about 0.06.)

The stringing reference of each section holds the other sections' clamps where given (the line as strung). The loads on the attachment points of a shared assembly are reported once, by the section that solves it. Expected cost: a few solves of each section of the group (milliseconds); sections that share nothing are solved alone, as before.

## Non-linear stress-strain in the elements

A wire with stress-strain curves (the non-linear model of the [wire library](../user-guide/wire-library.md#wire-models)) keeps elastic catenary elements with its \\( EA \\), but the unstressed length of each span is corrected until the span follows the curves (`ohl-line`, `solve_fe`):

1. The section is first solved in the **stringing state** (still air at the stringing temperature). Each span's mean tension there, through the initial curve, fixes the span's length at zero strain.
2. In the weather case, the section is solved; each span's mean tension \\( \bar T_s \\) (weighted by the elements' unstressed lengths) gives the curves' strain \\( \varepsilon(\bar T_s, t, \text{state}) \\) in the case's **material state** — initial, after creep or after load — so the permanent set comes with the state.
3. Each span's unstressed length is set so that its length at \\( \bar T_s \\) is the curves' length: the zero-strain length times \\( (1+\varepsilon) \\), divided by the element's own stretch \\( e^{\alpha\Delta t}(1 + \bar T_s/EA) \\). Its own weight per unit of that length falls by the same factor (the span keeps its weight: the set and the curves' thermal strain add no mass).
4. The section is solved again with those lengths, until they change by less than \\( 10^{-9} \\) (relative). This secant iteration settles in 3–6 solves; it stops with an error after 30.

The curves' compression limit of the outer strands is part of the strain, so it replaces the bimetallic core branch used for linear wires (past the transition temperature, a linear bimetallic wire is solved as its core alone, with the outer strands' constant compressive load). Linear models are unchanged: they are elastic with \\( EA \\), longer by the final state's permanent stretch.

On a dead-end span with the wires fixed at the structures, FE and RS then agree within about 0.02 % in tension (the test allows 0.1 %) and 1 cm in sag, from −20 °C to 60 °C (the two methods measure sag on slightly different chords: 5 mm apart already at stringing). Since the curves define strain in the additive thermal form, the FE of a wire with curves follows that form; the FE of a wire without curves keeps the multiplicative one, see [Thermal strain: two forms in use](sagtension.md#thermal-strain-two-forms-in-use).

## Not yet included

- **Structure flexibility** (**Simplification:** structures taken as rigid): the structures' points are fixed in the wire solve. A real structure gives under the wires' pull, which lowers the tensions (on the safe side for loads computed here) and raises the sags (on the unsafe side for clearances; **said** with the clearance-zone, internal-clearance, safety-volume and LiDAR reports, *NOT ON THE SAFE SIDE: the structures rigid in the wire solve …*, 2026-11-08; since 2026-11-24 by the line's calculation level — the clearance checks solve the structures rigid at every level, so on a line at level 3 or 4 the note names the level and says that this check does not take it yet, the decision of that day: drop it at level 4 only where that level really takes the flexibility, which no clearance check does yet); the structures are analysed separately ([Structure analysis](structures-fe.md)). Decided as the structure–line interaction levels: calculation level 3 adds a linear stiffness of each structure at its attachment points (from structures with a computable model), calculation level 4 iterates the full structures and the line together — in active development (plan approved 2026-11-15; level 3 built and chosen in Project › Criteria › Calculation options: the structure loads, the wire tensions and the string checks take it, keeping the worse of rigid and level 3; the clearances and the other checks stay rigid, said): [Structure flexibility in the line solve](structure-flexibility.md); the raised sags hold above the stringing tension and in unbalanced cases, in hot cases slightly the other way (measured there in a hand case: rigid sags 0.1 m more at 50 °C).
- **Dynamic effects** (galloping is treated by ellipses, see [Galloping](galloping.md)).

Linked insulator assemblies are built: strings hang from attachment points or from other strings (a string below two, two tension strings from a string coupling two sections), and jumper support clamps hang on a structure's strings.
