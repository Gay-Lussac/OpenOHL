# Jumpers

Implemented in `crates/ohl-line` (`jumper.rs`, `jumper/riser.rs`, `rod.rs`). A jumper is a short slack wire joining two attachment points: the ends of two sections at a dead-end structure, or a tap from a branch to a through wire; or, given by its tension, a taut riser between two strain points of a lyre pylon ([below](#a-riser-a-jumper-given-by-its-tension)). The line file fields are described in [Line files](../user-guide/line-file.md#jumpers).

**Its load on the clamps** (Project › Criteria › Calculation options, the line's `solver.jumper_loads`). The sections at a jumper's ends carry it at their clamps — a clamp hanging from strings takes it into the section's solve; a clamp **fixed to the structure** (a wire clamped to it, a post insulator's top) passes it straight to the structure, added to that clamp's force on it (before 2026-11-14 it was left out there: not on the safe side). There, and where no section ends, it is the jumper's own pull whatever the option ([since 2026-12-29](#where-the-clamp-cannot-give-way)); on a clamp hanging from strings it is taken in one of two ways:

- **An estimate** (`estimate`, the default): in each weather case, each end carries the **weight, ice and wind** of the part of the jumper between it and its first support — half of it without supports — as a force at the clamp (`jumper::end_loads`). The wind is the line's, as on the jumper itself (step 3 below). The length for that is the cut length, else the length giving its sag between the wire points in still air.
- **The jumper's own pull** (`pull`): the force the solved jumper exerts on each clamp — its tension at the end along it, with its stiffness for a stiff jumper (the moments of clamped ends left out) — replaces the estimate (`JumperShape::end_forces`, `solve::jumper_pull`). The sections are solved with the estimate, then the jumpers between their clamps, then the sections whose clamps' loads changed by more than 0.5 N or 10⁻⁴ of themselves (with the sections sharing their assemblies), and so on until nothing changes (at most 8 passes; two or three in practice). A clamp whose jumpers did not all solve keeps the estimate. Cost, measured in release builds: on a test line of 31 sections (21 at its 15 jumpers), 4 weather cases, 0.29 s with the estimate and 0.91 s with the pull (about 3×); on an existing 25 km line where nearly every section ends at a jumper (554 sections, 518 jumpers), 99 weather cases, 32 s and 158 s (about 5×; the sections are solved over the cores, the jumpers too, the groups sharing assemblies one after the other). The sections away from jumpers are not solved again, so the factor falls with fewer jumpers. Measured again on 2026-12-28, 5 weather cases: on a line of 78 structures, 553 sections and 533 jumpers the sections and jumpers take 6–10× the time (0.7–1.5 s against 0.1–0.2 s in a case), the whole run 3.4× (6.0 s against 1.8 s); with **one** jumper entered so that it cannot settle, 15× (26 s), because its passes run to their limit. On the tutorial's line (6 sections, 3 jumpers) 2–4× (28–67 ms against 12–18 ms). A jumper through a string between the tension strings of a single span takes 0.1–1 s in a case against 1–4 ms, one without a string 2–5×.

**Simplification:** the estimate shares the jumper's weight, ice and wind between its ends by length only. The real pull also has a part along the jumper (its tension), which pulls the clamps together, and its share depends on the jumper's shape; the estimate can be higher or lower at an end. Exact: the jumper's own pull (`pull`), at about 3–5× the cost, more where jumpers pass through strings.

**NOT ON THE SAFE SIDE with the estimate, where the clamp hangs on strings** (said since 2026-12-28 with the string check, the structure loads every check of a distance to the wires, the fields, the wire tensions, sag to limits and the measuring tools, which name the clamps; [what these change by](clearances.md#the-jumpers-loads-estimated)). *What is left out:* the jumper's tension and, for a stiff jumper, the bending that holds it: its real force on the clamp. *Why it can be unsafe:* the clamp can swing further and its strings carry more than computed. *What makes it safe:* the jumper's own pull (`pull`). How much, on an invented line (Drake 26/7, 500 Pa or 20 N/m of ice, the worst of six weather cases, the pull against the estimate):

| The jumper hangs from | Clamp elsewhere by up to | Force in its strings up to |
|---|---|---|
| a suspension clamp, 11 m to a fixed point | 5 cm | 0.4 % larger |
| the same, 12.5 m, through a string | 8 cm | 0.8 % larger |
| a string below the conductor's suspension clamp | 4 cm | 3.4 % larger |
| two tension strings, spans of 300 m at 20 kN | 3 mm | 0.5 % larger |
| the same, through a string | 3 cm | 2.2 % larger |
| spans of 100 m at 5 kN, through a string | 10 cm | 7.1 % larger |
| tension strings of a slack span, 50 m at 2 kN | 3 cm | 4.1 % larger |
| the same, through a string | 20 cm | 13 % larger |
| tension strings of a slack span, 50 m at 1 kN | 11 cm | 9.6 % larger |
| the same, through a string | 46 cm | 28 % larger |

The jumpers of the last seven rows are 9.2 m long with their estimated bending stiffness; without stiffness none of the forces is larger by more than 0.1 %. A stiff jumper held by a string between two tension strings pushes and pulls on their clamps, and a slack span gives way to it: take the jumper's own pull there.

**NOT ON THE SAFE SIDE for a jumper held by a string from a point given by its coordinates** (said since 2026-12-28 in the structure loads, with either way). *What is left out:* the string belongs to no structure, so its weight and what it holds of the jumper are in no structure's loads. *Why it can be unsafe:* the structure it really hangs on carries more than computed. *What makes it safe:* the string given as one of that structure, to a wire point without a set, and the jumper held there.

**Where no section ends** at a jumper's wire point (a jumper from a dead end to a post insulator's top, or to a wire point fixed to the structure), its load on that end goes into the structure loads all the same — through the wire point's strings to their tops (shared equally, each with its whole weight, once however many jumpers hang on it), on the wire point itself without strings, at a fixed post's base with the post's lever: its own pull. Before 2026-11-14 only risers' ends were taken there: not on the safe side.

### Where the clamp cannot give way

*2026-12-29; built, in active development (not approved yet).* The estimate stands in for a pull that moves the clamp and changes the section's shape. Nothing moves where the clamp is **fixed to the structure** or on a **fixed post**, and no section holds a jumper's end where **none ends**. So a jumper with such an end has its own force in the structure loads, with either option, **at both its ends**: what it pulls at one end it pulls back at the other, and in all it puts its weight, ice and wind on the structures. At a section's clamp the difference is added to what the section holds of it:

\\[ \mathbf F_e = \mathbf F_s + \left( \mathbf F_e^{\,solved} - \mathbf F_e^{\,estimate} \right) \\]

with \\( \mathbf F_s \\) the force of the solved sections on the structure there. The sections are not solved again.

On an invented jumper (Drake 26/7, 15.9 N/m) from a point fixed to the structure to a post's top, 3.354 m apart, in still air:

| Wire between the ends | Before 2026-12-29, each end | Now |
|---|---|---|
| 3.34 m (taut) | 27 N | 146 kN, more than this wire's rated strength (139 kN): said |
| 3.35 m (taut) | 27 N | 42.4 kN (by hand \\( EA\,(c - L)/L \\)) |
| 3.36 m | 27 N | 22.5 kN |
| 3.6 m | 29 N | 0.38 kN |

A plain catenary of 3.36 m pulls 0.26 kN; the rest is the bending of the stiff wire between its clamps.

- **One end cannot give way, the other hangs on a section's strings:** the jumper is solved between its ends where they are, though the strings give way to its pull: larger than real for a nearly taut jumper, on the structure at both ends (**conservative**, but where that pull relieves). The section itself keeps the estimate: where the clamp swings to and the force in its strings lack the pull ([below](#where-the-own-pull-is-missing)). Exact: the jumper's own pull.
- **A post that gives way** by its [deflection](post-insulators.md#a-post-that-gives-way-its-deflection), at a section's clamp: the same. Its load has the pull between ends that stand still; **NOT ON THE SAFE SIDE for a distance there**. *What is left out:* how far this pull moves the post's top. *Why it can be unsafe:* the wire can be further aside by the deflection at that pull. *What makes it safe:* the jumper's own pull. Where no section ends at the post, top and jumpers are solved together: exact.
- **Simplification:** at calculation levels 3 and 4 the jumper is solved between its clamps as the structures are drawn. What the structure's own movement changes of the distance between two clamps on it is left out, and the structures move under the estimate.
- **A jumper that does not solve:** at a section's clamp its estimate stays, said NOT ON THE SAFE SIDE; an end where no section ends has no load of it, and the case is said to be incomplete.
- **More than the wire holds:** the loads have that pull too. **NOT ON THE SAFE SIDE**, said with the jumper. *What is left out:* that such a wire breaks, or is another one than typed. *Why it can be unsafe:* what this pull relieves on the structure carries more than computed. *What makes it safe:* the jumper's right length: one typed wrong gives thousands of kN.

Several jumpers on one such end: each has its own force there. Cost: one solve of each such jumper per weather case, some milliseconds, side by side. An end where no section ends and a post were solved before too.

### Where the own pull is missing

**NOT ON THE SAFE SIDE with the estimate, for a nearly taut jumper on a clamp that hangs on strings** (said since 2026-12-29). *What is left out:* the jumper's own pull between its ends and its bending at the clamps. It is missing

- in the **loads on the structures**, of a jumper between two sections' clamps on strings that is not taut (said with the structure loads, the wind and weight spans, in OHL-Structure and with the loads on the foundations). A taut one (below) pulls on both clamps with either option. One with an end that [cannot give way](#where-the-clamp-cannot-give-way), on a post that turns with its jumpers or on a span whose loop is solved with it has its own pull in the loads.
- in the **force of the strings**, of these and of one whose other end cannot give way or where no section ends (said with the string check).

*Why it can be unsafe:* the structure, its foundation, and the strings there carry more than computed; a jumper hardly longer than its ends are apart pulls many times harder than it weighs. *What makes it safe:* the jumper's own pull (`pull`). A riser has it always; a rigid jumper has none.

The size is said from 1 kN on, where it is also more than the jumper's half load: the jumper is solved between its ends as they are, and what it puts on them is compared with half its load. **Simplification:** strings give way to the pull, so it is less than said. **No size, but why** (in its first such case): for a jumper that does not solve, for one whose solution is no real wire (it hangs farther from the line between its ends than that line is long, and more than 100 m), and for one that would pull harder than its wire's rated strength. Its length is the first thing to look at. A jumper between two routes of different parameters is solved under each set it may be under, the larger size said. Between two clamps on strings the size is looked at only of a jumper less than 5 % longer than its ends are apart; the clamps of the others are named [below](#what-the-supports-do-not-take). Cost: one more solve of each jumper looked at per weather case, some milliseconds, side by side.

#### What the supports do not take

(Since 2026-12-27; built, in active development (not approved yet)). A string or post a jumper passes through takes what the solved jumper gives it, not what the estimate leaves to it. A string that swings holds the clamp back only as far as it leans: of the wind on the string and on the clamp a part goes through the jumper to its two ends. A slack string takes nothing. The estimate at the ends had none of this, so loads were missing in the structure loads: not on the safe side. Below a conductor's clamp it was the other way round, and loads were counted twice. Now what is missing is added at the ends, in every weather case:

\\[ \Delta\mathbf F = \sum_{e} \mathbf F_e^{\,solved} - \sum_{e} \mathbf F_e^{\,estimate} \\]

over the jumper's two ends \\( e \\), with the forces of the solved jumper. Its upright part is shared between the ends as their solved upright forces are, its level part as their solved forces along it are. At an end that has the jumper's own pull already (a tap on a span, a pivoting post, a taut jumper, [what cannot give way](#where-the-clamp-cannot-give-way)) nothing more is added: the other end gets all of it. The share of a tap on a span goes to the two structures of that span by its place between them, that of a tap on another jumper to that jumper's ends. With it, all outside forces on the jumper (weight, ice and wind on the wire, on its objects, clamps, counterweights and strings) reach the structures, once: tested for 19 ways of holding a jumper and ending it, in still air, with wind from both sides and at 45°, with ice, with the estimate and with the jumper's own pull, on a line with and without an alignment. Where the estimate gives more than there is, the difference is taken off.

**NOT ON THE SAFE SIDE with the estimate, where the clamp hangs on strings.** *What is left out:* the jumper's tension and, for a stiff jumper, the bending that holds it: its real force on the clamp while the section there is solved. \\( \Delta\mathbf F \\) above is added to the forces on the structures and on fixed posts, not to that clamp's load: where the clamp swings to, its clearances and the force in its strings stay those of the estimate. *Why it can be unsafe:* the clamp can swing further and its strings carry more than computed. *What makes it safe:* the jumper's own pull (Project › Criteria › Calculation options), where the sections are solved with what the jumper really gives them. How much, on an invented line (Drake 26/7, 500 Pa or 20 N/m of ice, the worst of six weather cases, the pull against the estimate):

| The jumper hangs from | Clamp elsewhere by up to | Force in its strings up to |
|---|---|---|
| a suspension clamp, 11 m to a fixed point | 5 cm | 0.4 % larger |
| the same, 12.5 m, through a string | 8 cm | 0.8 % larger |
| a string below the conductor's suspension clamp | 4 cm | 3.4 % larger |
| two tension strings, spans of 300 m at 20 kN | 3 mm | 0.5 % larger |
| the same, through a string | 3 cm | 2.2 % larger |
| spans of 100 m at 5 kN, through a string | 10 cm | 7.1 % larger |
| tension strings of a slack span, 50 m at 2 kN | 3 cm | 4.1 % larger |
| the same, through a string | 20 cm | 13 % larger |
| tension strings of a slack span, 50 m at 1 kN | 11 cm | 9.6 % larger |
| the same, through a string | 46 cm | 28 % larger |

The jumpers of the last seven rows are 9.2 m long with their estimated bending stiffness; without stiffness none of the forces is larger by more than 0.1 %. A stiff jumper held by a string between two tension strings pushes and pulls on their clamps, and a slack span gives way to it: take the jumper's own pull there.

**Not in the computations:** the **moments** the jumper puts on a clamp — the bending moment of a stiff jumper's clamped end and the **torsion** it twists the clamp and the conductor with — and the conductor's and the clamp's torsional response to them. Only forces reach the sections (with the estimate, or the jumper's pull). The effect is small next to the forces (a clamp's lever arm is a few centimetres) and is deliberately left out. **Except at a fixed post insulator's top** (2026-11-14): the clamp holds the jumper in a direction fixed to the structure, and the bending moment of the jumper's clamped end (`JumperShape::end_moments`) is added to the post's base moment ([Post insulators](post-insulators.md#a-jumper-at-its-top-a-fixed-exit-angle)).

**Simplification:** as just said, the moments and torsion of a jumper on its clamps are left out (either way, small). Exact: the rod's end moments passed to the clamps, and the conductor's torsional stiffness.

Either way the jumper is not there at stringing (jumpers are hung after the wires are strung), so a section with jumpers solved at its stringing temperature carries a little more tension than it was strung to. A section is solved again when the jumpers on it, or the choice, change. The ruling-span method leaves jumpers out, as every point load.

**Simplification:** in a section solved by the ruling-span method, the jumpers' loads are missing: its end tensions are a little low and its sags a little small near the jumpers. Exact: the *FE* calculation of the section, which carries them.

With the estimate, **sections are solved first** and each jumper is then solved on its own between the sections' solved clamps (a jumper's pull, tens to a few hundred newtons, is small next to a section's tension). The steps, in every weather case:

1. **Ends.** Each end is the solved clamp of the section through that attachment, so the jumper follows strain assemblies as they settle and suspension clamps as they swing. If no section uses the attachment, the end is the attachment's wire point.
2. **Length.** The jumper's unstressed length at its temperature \\( t_0 \\) is the given `length`, or is **cut** from the given `sag` (below). In a case at temperature \\( t \\) it is \\( L_0 = L_{cut}\, e^{\varepsilon(t - t_0)} \\), with the wire's thermal strain without tension \\( \varepsilon \\), the same as the line's wires have (below). The jumper therefore lengthens when hot and shortens when cold, and its sag follows the weather like a wire's.
3. **Load.** The case's weight, ice and wind per metre. The wind is the line's: horizontal, from the case's side (left or right looking ahead along the routes), whichever way the jumper was entered. Each piece of the jumper takes the **full pressure** on the iced diameter, square to itself in plan, pushed to the side the wind blows to. **Conservative:** as the spans ([Conventions](conventions.md)): a real wind blows from one direction, and a jumper at an angle to it takes only its part normal to it (by \\( \cos^2 \\) of the angle between the wind and its normal) — but a wind along the line would blow a jumper across the line out fully. Before 2026-10-26 the jumper took only the part of the across-line wind normal to it, so a jumper across the line (a tee-off, a large-angle loop) took almost none: unsafe for its clearances (physics review: at 80° to the line, 500 Pa, 30 mm, 0.45 N/m instead of 15 N/m). Exact: a wind direction per case. A piece lying exactly along the across-line direction is pushed ahead along the line. The **objects** on the jumper (a marker ball, a weight with a size) take it across the line, too. **On a line without an alignment** nothing tells where the line runs: the wire is pushed to the left of the way from the jumper's first end to its second (wind from the right), and its objects with it, a wind at an angle taken as fully across (on an upright jumper: across the ahead axis of the structure at its end). Before 2026-12-27 the objects took no wind there: not on the safe side. In a bundle, each subconductor carries its own load and a share of the support string's weight. The own weight is the data sheet's (at its reference temperature, 20 °C unless the wire type gives one) per metre of the jumper as cut at its `temperature`, \\( w_{ref}\, e^{-\alpha (t_0 - t_{ref})} \\), conserved as it lengthens or shortens (decided; [Sag-tension](sagtension.md#the-weight-from-the-data-sheet)). Where a jumper is solved as elastic catenaries (taut, or on a support string) its ice and wind act per metre of its stretched length, as the sections' ([Finite-element wire systems](wirefe.md#elastic-catenary-element)); the rod is inextensible, so there the two are the same.
4. **Shape.** Solved with one of the two models below.

## The same wire model as the spans

A jumper uses the wire as the line's spans do, as far as it matters at a jumper's tension:

- **Thermal behaviour, bimetallic wires included.** At \\( t_0 \\) the jumper's components are taken as unstressed. Without tension, both components share one strain and their forces balance, which gives the composite expansion \\( \varepsilon = \bar\alpha\,\Delta t \\) with \\( \bar\alpha = \sum E_iA_i\alpha_i / \sum E_iA_i \\). In a bimetallic wire warmer than \\( t_0 \\), the outer strands, which expand more, are pushed into compression. The line's **bimetallic conductor model** (Project › Criteria › Bimetallic conductor model, or the wire's own) limits that compression, as it does for the spans. Past the limit the outer strands carry only the limit force \\( F_{lim} \\) and the core sets the length: \\( \varepsilon = \alpha_c\,\Delta t + F_{lim}/E_cA_c \\). As a **bird cage** (no compression) the warmer jumper lengthens like its core alone. With the default compression limit it keeps the composite expansion. The limit is the one the spans use: the bimetallic model's, or the outer curves' own `max_compression` when lower (a non-linear wire). Colder than \\( t_0 \\), the outer strands are in tension and the composite expansion holds.
- **Stretch, stress-strain curves and creep are left out.** A jumper's tension, tens to a few hundred newtons, strains it by ~10⁻⁶, against ~10⁻³ in a span. The non-linear curves and creep would change its length by micrometres while making each rod solve far costlier, so the rod is inextensible.

**Compared** on the example's Drake 26/7 tap jumper (sag 1.5 m at 15 °C; release build; the sections at its ends follow the same model):

| Case | Composite (default model) | Bird cage | Difference |
|---|---|---|---|
| −20 °C | L₀ 10.7929 m, sag 1.759 m | the same | none: colder, the composite expansion holds |
| 50 °C | L₀ 10.8072 m, sag 1.221 m | L₀ 10.8044 m, sag 1.215 m | −2.8 mm, −5 mm |
| 80 °C | L₀ 10.8133 m, sag 0.961 m | L₀ 10.8081 m, sag 0.949 m | −5.2 mm, −12 mm |
| Time per solve | ~5 ms | ~5 ms | none: the strain is a closed form |

The bimetallic model is used: it costs nothing and keeps jumpers consistent with their spans. It only makes a difference for two-component wires as a bird cage or with a low compression limit, and there by up to about a centimetre of sag.

**The weather on a jumper.** A jumper takes the weather case with the local wind at the structures of its ends (the largest factor of the spans next to them, roadmap O15). In a load case with its own weather on single spans ([theory](wirefe.md#a-load-cases-own-weather-on-single-spans)) it also takes, for its ice load and for its wind, the larger factor of the spans at its two ends, a span without one counting 1 (**Decision (2026-11-30):** "You can fix the small things already"). **Conservative:** it hangs between those spans and takes at least the weather of either.

## Hinged jumper: one catenary element

If neither end is clamped (both ends are taps on through wires), or `bending_stiffness` is 0, the jumper is one **exact elastic catenary element** between its ends. This is the element of [Finite-element wire systems](wirefe.md): it is exact for any sag and needs no meshing. With a support string, the jumper is two elements and a tension-only truss, and the Newton solver of `ohl-wirefe` finds the point where the string holds it. Its pull on its ends is the element's exact force on its nodes (since 2026-11-15; before, its tension along the first and last of the 64 pieces it is drawn with — off by up to half a piece's turn, ~0.5° on a slack jumper).

## On a pivoting post: solved together with the post

A jumper ending at the top of a **pivoting post** (a hinged post free to turn about the line through its base and its brace's) that no section holds is **solved together with the post** (decided 2026-11-15): the post turns, its top on its circle, and for each turn the jumper is solved again — by the model above that fits it (rod, catenary, riser) — with its end on the turned clamp and the clamp's fixed exit direction turned with the post, until the moment about the post's axis of the jumper's pull and moment (and the post's own loads) is held by its hinge: nothing without friction. Several jumpers on one post are summed; posts at both ends of a jumper are settled in turn. Its shape, sag, clearances and pull are then those with the post settled; the procedure, its exit clauses and the hand check (50.194°, benchmark tbins-007) are in [Post insulators](post-insulators.md#a-pivoting-post-held-by-what-is-attached-to-it).

- **Its wind keeps its direction as given**: the jumper's wind is the full pressure square to it in plan (step 3 above, conservative for its swing); turned with the post, that push would turn with the jumper and drive the post round without end — found on a test line: no balance within a whole turn. With an end on a turned post the jumper takes the wind it has as given (direction and size), as a wind blowing from one side does; the full pressure kept on a wire turned from square to it is on the safe side for its swing.
- **A rigid jumper** there would hold the post as a brace (its length fixes the top's distance from its other end) with a force along it that the rigid jumper's model does not carry: it is not solved, said.
- A jumper given by its sag is cut with the post where it is given (its design case), not settled — stated, not shown to be on either side.

## Clamped jumper: an elastic rod

At a **post insulator's top** the clamp holds the jumper in a direction fixed to the structure — its exit angle and direction, not turned by the load ([Post insulators](post-insulators.md#a-jumper-at-its-top-a-fixed-exit-angle); 2026-11-14). Where an end is the first or last point of a section, the clamp holds the jumper. It leaves at `angle_from_deg` / `angle_to_deg` (default 30°) from its tension string's line (from the clamp towards the string's top; two strings: the middle of their tops; none: the conductor's axis at the clamp), turned within the conductor's plane towards the weather case's load on it (straight down in still air, tilted with the wind as the conductor swings): with the string's base direction \\( \hat s \\) and the load per metre \\( \mathbf q \\), the exit direction is \\( \hat s\cos\alpha + \hat n\sin\alpha \\), \\( \hat n \\) the unit part of \\( \mathbf q \\) square to \\( \hat s \\) (along the string: no turn). The load is the jumper's own wire's in the case (a jumper of the line's wire: the conductor's). The wire's bending stiffness \\( EI \\) carries that direction into the jumper. The jumper can therefore not swing in the wind as if hinged.

![A jumper between the clamps A and B of two tension strings, leaving each clamp at the angle alpha from its string's line towards the load, made of short straight pieces, its sag below the chord](../images/theory/jumper-rod.svg)

*A clamped jumper: the exit direction at each clamp and the rod of short straight pieces between \\( A \\) and \\( B \\) (schematic, not to scale).*

The model is an **inextensible elastic rod**:

- **Pieces.** \\( n \\) straight pieces of equal length \\( \ell \approx 0.12 \\) m, with \\( 16 \le n \le 40 \\). The unknowns are the pieces' unit directions \\( d_0 \dots d_{n-1} \\). Node \\( m \\) is at \\( A + \ell \sum_{i<m} d_i \\).
- **Energy.** The load's potential, plus a bending term \\( c\,(1 - d_i \cdot d_{i+1}) \\) at every inner node and \\( 2c\,(1 - d \cdot e) \\) at a clamped end (\\( e \\): the direction the clamp holds), with \\( c = EI/\ell \\).
- **Constraints.** The far end is at \\( B \\): \\( \ell \sum d_i = B - A \\). A taut support string keeps its node at the string's length from its top.
- **Solution.** Newton's method on the stationarity of the Lagrangian. Each direction is rotated within its normal plane, so the pieces keep their exact length and short stiff pieces never stretch artificially. Levenberg–Marquardt damping and a backtracking line search keep the steps safe ([how the damping follows the steps](#the-damping-of-the-steps)).
  - **Start:** the hinged catenary under the same load; without wind also other starts, and the shape of lowest energy is taken ([A second shape in still air](#a-second-shape-in-still-air)).
  - **If that doesn't converge:** \\( EI \\) is brought in in steps (0, 5 %, 20 %, 50 %, 100 %), each step starting from the last.
  - **With a support string:** the string is first left out, then shortened to its length in steps.
  - **If neither converges: through springs** (below, [A jumper locked on its way to its strings](#a-jumper-locked-on-its-way-to-its-strings)).
- **Tolerance.** Moments to \\( 10^{-9} \\) of the load and bending scale; closure gap to \\( 10^{-10} \\) of the length. The solve runs in coordinates relative to \\( A \\): in project coordinates (~10⁶ m) rounding would swamp these tolerances.
- **Checked before it is returned** (since 2026-12-16). Whatever way a shape was found, the moments on every piece are worked out once more, with the loads, the end forces and the string forces that are returned. A shape that is not at rest within the tolerance, or does not reach its far end or its strings' lengths, is an error, never a result.
- **Exit clauses.** 150 iterations and 60 s per solve (400 through springs). The error says in words what is wrong where it can (a jumper too short for its strings), else states the residual as a multiple of the tolerance.
- **Stretch.** The wire's stretch is left out, because it is ~10⁻⁶ at a jumper's tension. **Simplification:** an inextensible rod; the jumper is longer by its stretch in reality (micrometres to millimetres: more sag, either way for clearances). Exact: an extensible rod.

### The damping of the steps

Far from the solution the rod's Hessian may not be positive, and a plain Newton step could lead uphill. A damping, a share of the Hessian's largest diagonal entry, is added to its diagonal. It starts at \\( 10^{-6} \\) and follows the steps (since 2026-12-16):

| After a step | The damping |
|---|---|
| taken whole | × 0.01 (before: × 0.1) |
| shortened to no less than a quarter | unchanged (before: × 10) |
| shortened to less | × 10 |
| that nothing made go down | × 100 |

A piece turns by at most 0.3 rad in one step, so far from the solution nearly every step is shortened, although nothing is wrong with the Hessian. The rule before raised the damping each time, and lowered it too slowly afterwards: it stayed near 0.01, where Newton's method loses its quadratic convergence and creeps. The shapes are the same, since the damping is no part of the equations solved; only the way there is shorter (a half to a third of the processor time, [measured](../development/performance.md#the-jumpers-damping-2026-12-16)).

**The constants are not tuned to one model.** On a test model with 9 312 jumpers, the factor after a whole step was varied from 0.1 to 0.0001, the share from 0.1 to 0.5 and the factor after a shorter step from 3 to 100. Every jumper kept its shape within 10⁻⁶ m and its tension within 10⁻³ N, but for four that can rest in two shapes (which of the two a solve reached depended on its way there) and one that did not converge in most rows. Since 2026-12-17 those five too are the same with every set of constants: the shape is the one of lowest energy ([A second shape in still air](#a-second-shape-in-still-air)).

## Support clamps: a rod with rigid pieces

A jumper can pass through clamps between its ends (`supports`), each hanging on **suspension strings of the structure** — ordinary strings, nothing of their own ("helping strings" is only a name for what they do): one string or two strings to one wire point (a V) — or held at the top of a fixed **post insulator** ([below](#a-clamp-on-a-post-insulator)). On strings the clamp is free to swing and turn, so no angle is assumed for it. The wire runs straight through it: over the clamp's few centimetres it cannot bend, so the direction it leaves in is the direction it enters in.

![Left: a jumper through a support clamp, one straight piece held at its middle by a string. Right: a clamp on two strings in wind, the lee leg slack](../images/theory/jumper-support.svg)

*A support clamp is one straight piece held at its middle; in wind the lee leg of a V may go slack (schematic).*

**Which wire points a jumper passes through.** A clamp is on a **wire point without a set**, held by strings or a post. A wire point with a set is where a wire ends: a section's end, or a jumper's. So:

- the **Add jumper** tool takes a click on a string or a post to a wire point *without* a set as a clamp the jumper passes through, and a click on a wire point whose set a section uses, or on a **post** whose wire point has a set (whether a section uses it or not, 2026-12-26), as the jumper's other end. A wire point on a string with a set **no section uses** is refused, with the reason: a string meant to hold the jumper was given a set by mistake — accepted, it would split one jumper into several;
- the **Add string** and **Add post insulator** tools give a new wire point the next free set. To pass a jumper through a clamp there, untick its wire point's **set** in the string window first.

The wire points a jumper passes through, in order, are shown in its window (with the lengths between its clamps), in its properties ("passes through JH on T5, then …") and in the Jumpers table (clamps). Laid with the tool — its first end, the strings it passes through in order, its other end — a jumper with clamps is given by the **lengths between its clamps** (its sag depends on the clamps, so it cannot be given by a sag): each first 3 % over the straight distance between the clamps, to be typed in its window; its length is their sum, and each clamp's place along it (`at`, a share of the length) follows from them.

A jumper with support clamps is always solved as the rod above, also with \\( EI = 0 \\) or hinged ends:

- **Pieces.** The pieces now have their own lengths \\( \ell_i \\); node \\( m \\) is at \\( A + \sum_{i<m} \ell_i d_i \\). Each clamp is **one piece** of its length (`clamp_length`, default 0.1 m). One straight piece has one direction, so the jumper is straight through the clamp by construction, whatever its stiffness. The stretches between the clamps and the ends are cut into pieces of equal length, 16 to 40 in all (~0.12 m), at least one each, in proportion to their lengths.
- **Bending.** \\( c_i = EI / \bar\ell \\) at the node between pieces \\( i \\) and \\( i+1 \\), with \\( \bar\ell \\) the mean of their lengths; \\( 2EI/\ell \\) at a clamped end, with that end piece's length. With equal pieces this is the rod above.
- **Where the strings hold.** At the clamp's middle: \\( p = x_k + \tfrac12 \ell_k d_k \\) for the clamp's piece \\( k \\). The strings therefore turn the clamp too: it settles where the wire's pulls at its two ends and the strings balance.
- **Strings.** Each string is a rigid, tension-only distance constraint from its fixed top (an attachment point) to the clamp's middle: one string is a pendulum, two strings to one clamp two such constraints. A string is **slack** while the clamp is nearer its top than its length, or while its force would push. The solve keeps an **active set**: all strings are first left out; a string whose point then hangs beyond its length goes taut and is shortened to its length in steps (as a single support string is); a taut string whose force would push is let go; this repeats until no string changes. A V leg on the lee side of a strong wind goes slack this way. A string with a `compression` (it may push) is taut from the start and never let go: it holds the clamp at its length whichever way, its force negative when it pushes.
- **Loads on a clamp.** Half of each string's weight, half of the wind on each string (the weather case's pressure × the string's `wind_area`, horizontal across the line from the case's wind side, as on the line's suspension strings; on a line without an alignment across the structure's own ahead axis, for a wind at an angle too, as on a fixed post — before 2026-12-27 no wind on them there, **not on the safe side**), and the wire point's own `weight` (a counterweight), shared by the subconductors. The clamp itself takes no wind (it is small). **Simplification:** the clamp's own wind left out: the jumper swings a little less than it would (unsafe for its clearance to the structure, by little). Exact: the clamp's wind area as a load.
- **Forces.** A string's tension is \\( T = -2 \mu L \\) from its multiplier \\( \mu \\) (constraint \\( |p - t|^2 = L^2 \\)); 0 when slack. The Jacobian of the system, with the strings' rows and columns, is checked against finite differences in the tests.
- **A string that may push** holds its point on a sphere about its top; two such strings to one clamp, on a circle about the line through their tops. When the tops are one above the other the two swing like a gate about them, and the circle lies across: which way it swings depends on where the jumper is pulled from (see below).
- **On the structure.** A clamp's strings hang from attachment points, or from another string's wire point ([line file](../user-guide/line-file.md#jumpers)). The strings' pull on the structure goes into the structure loads, at their tops, and a post's load at its base with the moment of its height; the jumper's pull on the sections does not (sections are solved first).

### A clamp on a post insulator

*Since 2026-12-26; built, in active development (not approved yet).* A jumper can pass through a clamp on a **fixed post insulator** standing up, lying level or hanging down. The post is rigid ([Post insulators](post-insulators.md#in-the-wires-solve-a-fixed-point)), so the clamp's middle stays at the post's top \\( \mathbf t \\) in all three directions, whichever way the force on it points:

\\[ x_k + \tfrac12 \ell_k d_k = \mathbf t \\]

![Left: a jumper from A to B lying on an upright post insulator, its clamp one straight piece whose middle stays at the post's top. Right: the jumper's force on the top, down and across, and the moment at the base](../images/theory/jumper-post-clamp.svg)

*A jumper on a post: the clamp's middle stays at the top and the clamp turns there; the post carries the force to its base (schematic).*

These are three linear constraints, exact (no stiff spring), in the same system of equations as the strings' lengths. They hold from the first step to the last: a post never goes slack. Their multipliers \\( \boldsymbol\mu \\) are the force of the post on the jumper, so the jumper's force on the post's top is \\( \mathbf F = -\boldsymbol\mu \\), times the subconductors.

- **The clamp turns freely** about the post's top (unless the post gives its [direction](#a-clamp-held-in-one-direction)) and passes no moment: it points where the wire's pulls on its two sides have none about its middle. The wire does not slip in it: the length on each side is the one given by the clamp's place (`at`).
- **Weight.** The post stands on the structure and carries its own weight and the wind on it ([its load](post-insulators.md#a-jumper-passing-through-its-clamp)); none of it hangs on the jumper. A counterweight given at the wire point does load the clamp: it is part of \\( \mathbf F \\).
- **Out of reach.** A post's top farther from the jumper's end, or from the next post's top, than the wire between them is an error naming the distance, never a jumper beside its post.
- **A hinged post** with its brace holds a clamp as the strings do: two members to one point, the post one that may push.

*(Before 2026-12-26 a fixed post was solved as a string hung from its base: an upright post went slack, the jumper hung past it as if it were not there, its force was shown as nought and nothing was said. **It was not on the safe side**: the jumper lay too low, or elsewhere, and the post's loads and ratings lacked it.)*

**NOT ON THE SAFE SIDE where the clamp cannot turn.** *What is left out:* the moment of a clamp fixed to the post in one direction. *Why it can be unsafe:* the jumper's bending on its two sides then does not cancel, and the difference bends the post besides \\( \mathbf F \\) at its height; the jumper also leaves the clamp in another direction. *What makes it safe:* a clamp that turns on the post, or the clamp's direction given (next). The structure loads and the string check name the jumpers concerned.

#### A clamp held in one direction

*Since 2026-12-28; built, in active development (not approved yet).* A post that gives its **exit direction** (with its exit angle, level without one) holds the clamp in it, fixed to the structure in every weather case, and the jumper leaves it in one straight line on both sides. With an angle of 0° and no direction it lies in plan along the line between the jumper's ends. An angle alone says not on which side the clamp goes down: the clamp then turns freely, and the note above stays. The clamp's piece \\( d_k \\) gets the energy

\\[ K\,(1 - d_k \cdot e), \qquad \mathbf M = K\, e \times d_k \\]

with \\( e \\) the direction the way the jumper goes and \\( \mathbf M \\) its moment on the post, times the subconductors. \\( K = 10^6 \\) N·m per radian: 1 kN·m turns the clamp by 0.06°, and \\( \mathbf M \\) is the one that holds it, whatever \\( K \\). It goes to the post's base and into its ratings, as at a jumper's end. By hand, without bending stiffness: a catenary on each side from the clamp's ends, \\( \mathbf M = \tfrac12 \ell_k\, e \times (\mathbf F_2 - \mathbf F_1) \\).

**Default \\( EI \\).** Without a `bending_stiffness`, \\( EI \\) is estimated from the wire between two limits:

- **Strands locked together** (a solid bar): \\( EI_{max} = E\,\pi d^4/64 \\), with the composite modulus \\( E = \sum E_i A_i / \sum A_i \\) and the overall diameter \\( d \\).
- **Strands slipping**, each bending on its own: \\( EI_{min} = \sum_i n_i E_i\,\pi d_i^4/64 \\) over the components, with \\( n_i \\) strands of diameter \\( d_i = \sqrt{4A_i/(\pi n_i)} \\). This needs the strand counts (`strands` in the [wire library](../user-guide/wire-library.md)).

A clamped jumper is nearly locked close to its clamps, where the hardware squeezes it, and nearly slipped in the middle of its loop. One uniform stiffness stands for both:

\\[ EI = \max\left(k \cdot EI_{max},\; EI_{min}\right) \\]

The **reduction factor** \\( k \\) is the jumper's `stiffness_factor`, default 0.2; the usual range is 0.2–0.35. It is the only input the jumper's design needs. The lower it is, the further the jumper swings, so 0.2 is the conservative side for clearances to the structure. The floor \\( EI_{min} \\) applies only when the strand counts are given.

**Conservative:** the default reduction factor 0.2, the low end of the usual range: a softer jumper swings further in the wind, on the safe side for the jumper's clearances to the structure. It is not necessarily on the safe side for other results (the jumper's pull on the clamps): with the pull option, every load case's notes name the jumpers whose stiffness is only estimated (*NOT ON THE SAFE SIDE: the jumpers' pull on their clamps with an estimated bending stiffness … — give bending_stiffness*, 2026-11-08). Exact: a stiffness that varies along the loop (nearly locked at the clamps, slipping in the middle), or a measured one given as `bending_stiffness`.

For Drake 26/7 (composite \\( E \approx 73.9 \\) GPa, \\( d = 28.14 \\) mm, 26 × 4.44 mm aluminium and 7 × 3.46 mm steel):

| | \\( EI \\), N·m² |
|---|---|
| \\( EI_{max} \\) | 2 275 |
| \\( 0.35\, EI_{max} \\) | 796 |
| \\( 0.2\, EI_{max} \\) (default) | 455 |
| \\( EI_{min} \\) | 37 |

## Objects on a jumper

A jumper's labelled points ([points and objects](../development/line-points-and-objects.md))
are placed by a share of its length from `from`, a length along it, or a
horizontal distance from `from`'s clamp. An object on one (a body, a
clamp) loads the jumper there: its weight and ice down, the wind on it
across the line from the case's side (`LineObject::forces`), each
subconductor its share. A jumper with objects is solved with the rod
(as with support clamps): each object is a load held nowhere, on the
piece covering its place; its stiffness, ends and support clamps as
otherwise. Its points are reported where they are solved
(`JumperShape::point_positions`). The sections at its ends carry it with
either option: the pull (its end forces include the objects), or the
estimate (an object between an end and the first support shared between
them by where it is; without supports between the two ends; between
supports, none). A rigid jumper shares each object between its ends by
where it is. A jumper given by its sag is cut without its objects
(fitted afterwards, as spacers on spans).

## Jumpers on taps

A jumper's end may be a **tap** instead of a section's end: a clamp
object on a span point (a T-off from a conductor in the span) or on
another jumper's point — a **tap clamp** (or a clamp of either use; a
spacer clamp is refused: [Tap clamp or spacer clamp](line-objects.md#tap-clamp-or-spacer-clamp)). The clamp is a hinge: it passes forces only, so
the jumper leaves it in the direction its own equilibrium gives (no exit
angle; the rod's end is left free) and the wire takes no moment nor
torsion (the wires carry none anyway). The end is where the point is
solved in the case. A tap jumper is given by its length (or rigid): a
sag would need a design case in which the tap stays put.

What the wire it hangs on carries (Project › Criteria › Calculation options,
*Jumpers on taps*):

- **The full loop** (default): the jumper's own force at its end put on
  the wire at the tap point (a force on that node of the section's FE
  model, or a load at that point of the host jumper's rod), the wire and
  the jumper solved again in passes until the tap no longer moves (less
  than 0.5 N change, or 10⁻⁴ of the load; at most 8 passes — the same loop as the jumpers'
  pull on clamps, which stays the separate *Jumpers on the clamps*
  choice). Cost: the sections with taps and their jumpers solved again,
  two or three passes; the others untouched.
- **One calculation**: the wire carries the jumper's estimate (its
  weight, ice and wind up to its first support, half without) at the
  tap, then the jumper is solved once.

Jumpers on jumpers are solved after the jumper they hang on, level by
level (each level over the cores); a ring is refused.
**NOT ON THE SAFE SIDE for a jumper that hangs on another one:** the full loop takes its own
pull while the wires are solved and in the drawing kept up to date, but the jumpers of every report,
check and load are solved once more afterwards, and there the jumper it hangs on
carries the estimate (corrected 2026-12-30: this page said the loop held for both). *What is left out:* its own pull between its
ends, which moves the clamp it hangs on. *Why it can be unsafe:* both
can hang nearer to something, or pull harder, than shown; one too short in the wind shows a
far too large pull. *What makes it safe:* the jumper brought to a clamp on
the wire of a span, or to a fixed point. The results name such jumpers. A tap joins the
jumper to its wire's conductor path and connects
it to that wire for the checks (not paired with it in the distance
between conductors, as two wires sharing a clamp). A span with a tap is
solved by finite elements only (not the ruling span).

## Rigid jumpers

A jumper given `rigid` is a tube or bar: the straight member between its two solved clamps, in every weather case. It has no length or sag of its own and no thermal change. Its tension is not computed, because the members holding it carry it. It is drawn, and checked for clearances, along that straight line, and it can never be taut.

**Its loads on its ends**: held at both ends, each end carries half its weight, ice **and wind** — the wind as on every jumper (the line's, from the case's side, the full pressure on its iced diameter square to it in plan, **conservative** as said in step 3 above) — and its objects shared by where they are. These end forces are what the sections carry with *the jumper's own pull*, and what a wire carries from a rigid jumper on a tap (*the full loop*). Before 2026-11-14 the end forces held its weight and ice only: with those two choices its wind was missing — **not on the safe side** — while the default estimate already carried it (**Request:** "applying wind to jumpers"). Not yet: the rigid piece's own section (a tube's diameter and weight instead of the cable's) and its deflection between supports ([plan](../development/decisions.md#2026-11-14)).

## A riser: a jumper given by its tension

*Decided 2026-10-25; in active development.* Lyre pylons carry the circuits up and down on the same pylon by vertical conductors, **risers**: each is dead-ended between a strain point at the top and one at the bottom and pulled to a tension; the jumpers to the outgoing sections attach to it at the top and the bottom. A riser is a jumper given **by its tension** (`tension`, beside `length`, `sag` and `rigid`): the pull it is tensioned to, N per subconductor, **at its higher end** (its `from` end when both are level), in still air at its temperature. Any chord direction, vertical included (a hinged jumper, one catenary element, cannot take a chord along its load: the riser is a model of its own, `jumper/riser.rs`).

- **Model.** A taut wire of \\( n \\) straight elastic bars (pieces of about 1 m, \\( 8 \le n \le 64 \\), axial stiffness \\( EA \\)) between its two wire points, its load lumped at the nodes: half of each piece's weight, ice and wind on each of its ends (the weight per metre of the unstressed wire, the ice and wind per stretched metre (below), the own weight conserved as it lengthens or shortens with the temperature, the wind the line's across it: on a vertical riser all of it), its objects and the jumpers hanging on its points shared between the two nodes around them. Solved by the Newton solver of `ohl-wirefe`, started from the bow a taut string of that load would take, its depth \\( \delta \\) from \\( \delta\,(T_0 + EA\,8\delta^2/3c^2) = q c^2/8 \\) (\\( T_0 \\) the straight wire's tension, \\( c \\) the chord): from the straight wire Newton stalled on a 30 m riser in a 10 N/m wind.
- **Its length.** The unstressed length giving the tension at its higher end in still air at its temperature, between its ends solved there (its **design case**, as for a sag), with its objects on it (the jumpers that tap onto it are hung after it is tensioned): a bracketed secant on the length (a longer wire, less tension; one too long to stay taut counts as too little tension; exit clause 100 steps). It is cut once and kept as a jumper given by its sag is ([below](#cutting-a-jumper-given-by-its-sag)). In every weather case the riser keeps that length, lengthened or shortened with the temperature like the line's wires (the bimetallic model included): **its tension follows the weather**, it bows in the wind and sags under ice.
- **Its ends** are the wire points as for any jumper (the solved clamps where a section ends there; else the attachment's wire point). **Its pull** on its two ends (`end_forces`) goes into the structure loads where no section ends at the wire point: through the strings to their tops, shared equally, each with its whole weight, or on a wire point without strings, there. The jumpers at its top and bottom **tap onto its points** (taps on a jumper, [Jumpers on taps](#jumpers-on-taps)); a point on a vertical riser is placed by its length along it or its share, not by a distance along the line (refused, said so). It is a jumper for everything else: the clearance checks, the internal clearances and the drawings take its polygon and its iced radius.
- **Refused.** A riser that goes slack in a weather case (a bar in compression: hot, with little tension) is refused there, said so: given by its tension, it must stay taut. A riser on a tap, or with helping strings: refused (post insulators along a riser are not modelled yet).

Hand checks (`riser-001`, invented data: 15 N/m, \\( EA \\) = 30 MN, 30 m vertical, 5 kN at the top): straight under its own weight, its tension falls by \\( wL_0 \\) to the bottom (4550.07 N: the polygon with the loads at its nodes is exact here, the tension being linear along it) and its length is the root of \\( L_0 + (T L_0 - wL_0^2/2)/EA = 30 \\) m (29.99523 m). In a wind \\( q \\) across it the middle deflects by \\( qL^2/8T_{mean} \\) — but the bow lengthens the wire by \\( 8\delta^2/3L \\), which with its length kept raises the tension by \\( EA\,8\delta^2/3L^2 \\): at 10 N/m the mean tension rises from 4775 N to about 7050 N and the deflection is 0.160 m, against 0.236 m at the still-air tension. The independent reference (`benchmarks/wirefe/reference_riser.py`) integrates the continuous elastic string along its length and shoots it from the top by Newton; the polygon agrees within \\( 2\cdot10^{-3} \\) (about \\( (\ell/L)^2 \\)).

**Conservative:** the riser's ice and wind per **stretched** metre at its largest stretch: solved once, then again with them times \\( 1 + T_{max}/EA \\) (2026-11-08; before per unstressed metre, low by its stretch, about \\( 10^{-4} \\), not on the safe side). Where it stretches less than at its largest tension it takes a little more than its own. The own weight stays per unstressed metre (it weighs the same stretched), so the still-air design case is unchanged: its tension at the top is the one given. Exact: each piece's own stretch. The riser tests and `riser-001` are unchanged (still air; the benchmark solves the riser alone).

**Simplification:** a polygon of straight pieces for the curve: between its nodes the wire bows by about \\( q\,\ell^2/8T \\) across its piece (reported as the jumper's `polyline_error`, below a millimetre at 1 m pieces), and the polygon's tensions and bow differ from the continuum by about \\( (\ell/L)^2 \\). Exact: more pieces, or elastic catenary elements where the chord is not along the load.

**Simplification:** no bending stiffness (a taut wire): at a riser's tension, much larger than its weight over its stiffness, the wire's bending changes its shape only near its clamps. Exact: the extensible rod.

**Simplification:** a riser's ends are its wire points as given where no section ends there: its pull does not swing its strain strings (their tops carry its pull). Exact: the strings solved with it.

## Cutting a jumper given by its sag

A `sag` is the jumper's largest vertical distance below its end-to-end chord, in still air at its temperature (its **design case**). The cut length is found in that design case:

1. The sections at the jumper's ends are solved in the design case, which gives the clamps' positions there (each section once for all the jumpers at its ends, see below).
2. **Hinged jumper:** the length is found by bisection on the sag–length relation of the catenary element (~50 element solves).
3. **Clamped jumper:** that hinged length is the starting bracket. The Illinois method then finds the rod length that gives the sag (5–15 rod solves).

**Not every length solves from the hanging wire.** On some lengths the search passes, a long stiff loop is about to tip over, and the solve from the hinged catenary creeps along without settling. Since 2026-12-17 the other starts of [the search for the lowest energy](#a-second-shape-in-still-air) serve there (before: such a jumper was refused; one of 9 312 on a test model).

**A wire that turns over.** The length found is the one that hangs with the sag asked. Where another stable shape has the lower energy at that length, the jumper rests in that one, and its note says so ([above](#a-second-shape-in-still-air)).

**The last solve serves the case.** The search ends with the jumper's shape of lowest energy at the length it found. Where the weather case is the jumper's own still air (its temperature, no wind, no ice), that is the very solve the case asks first, so it is taken (since 2026-12-16) instead of done again. It is taken only when every number the solve reads is the same bit for bit (the clamps and their directions, the stiffnesses, the length, the load), never when they are merely close, so the result is the same as without it. It is not kept beyond the jumper's solve.

**Where the number of pieces changes.** The rod has one piece more every 0.12 m of wire (between 16 and 40 pieces), and there its sag jumps by one or two millimetres. That step belongs to the model, not to the jumper. A sag asked just inside such a step is given by no length. Since 2026-12-16 the nearer of the two lengths at the step is taken. Its sag is at most 2 mm off the one asked, and the jumper's note says so (`JumperShape::notes`; `ohl line` prints it under the jumper, OHL-Design shows it in the jumper's properties). Before, such a jumper was refused as a loop that jumps, or the length was taken without a word. **Simplification:** up to 2 mm of sag, either way. Exact: a rod without pieces.

**Each end section solved once.** The jumpers at a tower end on the same sections, so each of those sections was solved again for each of its jumpers. Since 2026-12-16 what a cut reads of them (the clamps and the wires' points next to their ends) is kept, under a key of everything the section's solve reads: the section, its structures' points (moved by the reference state in use), its wire, the jumpers' loads, the temperature and the settings. The line's own solve in that still air hands its sections on in the same way, so there the cuts solve next to none themselves. A section is taken only under an equal key, so the cut is the one its sections solved alone give (tested bit for bit). What is kept takes about 4 MB for 9 700 sections and never more than 64 MB (`solve::STILL_BYTES`); beyond that the least recently used are dropped and solved again when needed.

**Kept until something changes.** The cut is kept, in memory, for every weather case. It is cut again only when one of these changes:

- the jumper itself (its sag, temperature, wire, ends, angles, \\( EI \\), support);
- the sections at its ends;
- the structures they or the jumper hang on, also when they are moved by the [reference state](../user-guide/calculation-level.md#the-reference-state-of-the-structures) in use (since 2026-12-16);
- which other sections end on the string assemblies those sections hang in: a clamp another section holds is fixed there, else free (since 2026-12-16);
- the line's stations, where an object on those sections is placed by station (since 2026-12-16);
- the wires;
- the loads the jumpers hanging on the sections at its ends put on them in its design case — its own and **the other jumpers'** (their estimated weight, step 1's sections carry it);
- the line's creep-stretch and bimetallic settings.

All of these form the key the cut is kept under, so a change to any of them recuts the jumper. The other jumpers' loads are in the key since 2026-12-11 (C3's question 21, recommendation 2): before, a cut kept after another jumper on the same sections changed (its sag, so its weight) was taken again, up to 1.8·10⁻⁵ m off the cut a solve from scratch makes, and one test's jumper edits reached another test's results on the same line through the kept cuts. The loads in the key are worked out from the jumpers that reach those sections alone (those with an end on them, a tap on their spans or helping strings on their structures, and the jumpers hanging on those), in the order the whole line's estimate adds them: the same sums, so equal keys still mean equal cuts, and a kept cut is the one a fresh solve makes, whatever was solved before. Each case still solves the jumper's shape from its own hanging catenary. Starting instead from the design-case shape was measured on a 433-jumper line: about 6 % faster per case, at the cost of one more solve per jumper when the project opens. It was left out.

**How many cuts are kept.** The key is kept as a 128-bit fingerprint of its text, as the solves' memos keep theirs: the text itself was 71–73 kB per jumper on the synthetic country (26 kB on a large network since 2026-12-16, without what a section's solve does not read of its structures; the 20 000 cuts kept by their text before took about 1.5 GB), the memo now 42–50 bytes per cut (2.2 MB for the 43 041 jumpers of the 12 000-pylon country). Two different keys of the same fingerprint would share a cut: for a million cuts kept, a chance of about 10⁻²⁷, as for the solves' memos. The memo keeps about twice the jumpers of the largest line solved (at least 20 000), never more than an upper limit that can be set (*Project › Criteria › Calculation options…*, Memory; `--jumper-cuts-kept` on the command line; 1 000 000 by default; [Calculation options](../user-guide/calculation-options.md#memory-every-project-this-computer)). When it is full, the least recently used eighth is dropped. Before 2026-12-11 (item 14's question 30) at most 20 000 cuts were kept and then all forgotten at once — fewer than the 43 041 jumpers of the 12 000-pylon synthetic country, so its second weather case cut most jumpers again (139 s against 141–144 s from scratch; 31 s now, every cut kept). A cut dropped is made again, the same length: the limit changes only the time, never a result (tested at limits down to one).

**Jumpers solved on their own.** The loads' reference solve, the support clamps' loads and the posts' clamp moments solve jumpers one at a time outside a whole solve. They open the line's lookups around those loops (item 14's question 31, 2026-12-11), so each jumper's sections and its cut's key are found through them instead of being searched through the whole line: the same results, bit for bit (tested against the searches); at 2 000 pylons the reference's 6 471 jumpers take 46 s instead of 333 s.

**Kept between runs.** Since 2026-12-16 the cut lengths are also kept in a file on this computer, so a line opened again does not cut its jumpers again. A length is found there by the same key as in memory (a fingerprint that is the same in every run), so any change to what it depends on finds none and the jumper is cut. The length taken is the one cutting again gives, to the last bit, or it is not taken: the file names the program's version, the version of this method (raised whenever a cut length could change; a test with fixed lengths fails when that is forgotten) the kind of computer and the last digits of its sines, logarithms and the like (they may change with an update of the system), and ends with a checksum of all of it. A file that does not match in any of these, or is damaged or cut off, is not read, and the lengths are worked out again. Results with the file, without it and with a damaged one are the same to the last bit (tested). Where the file is and how to do without it: [Calculation options](../user-guide/calculation-options.md#the-jumpers-cut-lengths-kept-between-runs).

## After an edit

An edit re-solves its own sections. A jumper is solved again only if one of these changed: the jumper itself, a section at its ends (or such a section was re-solved), or a structure it hangs on. Every other jumper keeps its solution. The result is the same as solving everything again; the tests check this after each kind of edit.

**Known limitation (taut jumpers with their pull):** where a taut jumper's pull is iterated with the sections at its ends, the case brought up to date edit by edit and a full solve may settle at different points: on an existing line two sections' clamps differ by up to 0.17 m at −20 °C. Both are equilibria within the iteration's tolerance, reached from different starting points (the last solution, or the estimate); the kept jumper solutions are not the cause (the same without them). Kept as it is for now, a fast fix not being in sight; opening the project again solves every case in full. On the roadmap (U11).

## Taut jumpers

- **Taut.** The clamps end up at least as far apart as the jumper's unstressed length in that weather case: \\( |B - A| \ge L_0\,(1 - 10^{-5}) \\) (a jumper's stretch at its tension is ~10⁻⁶; a 4 m jumper with 2 cm of sag still has ~7·10⁻⁵; the same floor bounds the cut from a sag). This is decided from the length and the clamps' distance alone, before the rod is solved. The jumper is then solved as an elastic catenary between its clamps (its bending stiffness, small beside its tension, left out — **Simplification**, either way and small; exact: the extensible rod): stretched, at a tension \\( T \approx EA\,(|B-A| - L_0)/L_0 \\). Its pull holds the clamps back: the sections at its ends are solved again with the jumper's end forces on their clamps, whatever the jumper option (the estimate means nothing for a taut jumper), the step relaxed with Aitken's method (the coupling is stiff: a small move of a clamp changes the pull much), up to 40 passes, until the loads change less than 0.5 N (or 10⁻⁴ of themselves). Its largest tension is compared with the wire's rated tensile strength (`JumperShape::strength_use`). With helping strings or points along it, a taut jumper is not solved (said so). Two situations lead there:
  - **Wind.** Free strain strings swing their clamps apart.
  - **Cold, on a nearly straight jumper.** A jumper with little slack loses it from both sides when it is cold. Its length shrinks with the temperature, and the dead-end clamps move apart as the colder, tighter sections pull their strain strings straighter. For example, a 4.2 m jumper given a 10 cm sag at 15 °C is only \\( \approx 8s^2/3c = 6 \\) mm longer than its chord. At −20 °C it is 3 mm shorter, and its clamps are a few millimetres further apart, so it is taut.

  A jumper that is really a stiff bar (a rigid or tubular jumper) has no slack to lose, so it should not be modelled as a wire with a token sag. Give it `rigid` (below): it is then the straight member between its clamps and is never taut.

## A jumper locked on its way to its strings

The strings are pulled to their lengths in steps from where the jumper hangs without them, all together, each step an equilibrium. That is a path: winching the strings in from a jumper blown away from them. On it a stretch between two held points can come straight before every string reaches its length — the solve then stops with "no step lowers the residual" or does not converge, its forces growing without bound — although a shape holding every string exists, reached from elsewhere. On the first existing line, a jumper with two I strings and, near its far end, a V that may push with its tops one above the other (a gate) did so in the wind from one side: pulled up by the second I string, the V swung the wrong way and the stretch to it came straight; the shape holding everything has the V swung far the other way. Its energy minimum is the same from every start (checked apart, with a general constrained optimiser), so the solution is unique; only the path was wrong. The tests rebuild it with an invented jumper of the same kind.

Where the steps and the steps in \\( EI \\) both fail, the jumper is solved **through springs** (`Rod::solve_through_springs`):

1. its strings become springs of stiffness \\( k \\) (energy \\( k g^2 / 8L^2 \\) for \\( g = |p - t|^2 - L^2 \\), about \\( k\delta^2/2 \\) for a stretch \\( \delta \\); a tension-only string only while stretched), from soft to stiff: \\( k = 10^{-2} \dots 10^{3} \\) times the loads per metre (the rod's load times its length plus the loads at points), each solve starting from the last, each only roughly (to \\( 10^4 \\) times the tolerance: a start). A soft spring lets the jumper find where every string can hold it, swinging the V whichever way lowers the energy; the Jacobian with the springs is checked against finite differences in the tests;
2. then the strings rigid again from there: those stretched are taut at once (they are within millimetres of their lengths), and the active set as above;
3. **too short:** if that fails too, the springs stiffer still (\\( 10^4, 10^5, 10^6 \\)); a held point still more than 1 mm from where its strings hold it (the least move putting its stretched strings back on their lengths, to first order) says that the jumper cannot reach: *"too short to reach where its strings hold it: they hold the point 2.50 m along it about 10 mm beyond its reach (strings that may push)"* (a test's). On the first existing line, the wind of an extreme case swung a jumper's end clamps apart by a few millimetres more than its two Vs that may push let it reach.

Each solve on this path ends within the usual tolerance or is an error. (Before 2026-12-16 a solve that stalled within \\( 10^3 \\) times the tolerance was taken as converged: next to a string just taut the iteration crept. With today's damping that was not needed once, on two existing lines in seven weather cases each, nor on the test models, and the same results come without it.)

**A fault mended on 2026-12-16.** Until then, a jumper *without* strings that came to this last way was returned half solved: the first, rough solve was meant as a start for the strings' steps, and with no string there was no such step. Its shape was close (up to 25 mm off), but its forces were wrong: no force at one clamp, its whole weight at the other. **This was not on the safe side:** a few short, stiff jumpers were given far too low a tension and pull on their clamps, 28 N instead of 6 200 N at worst, and commonly 60 to 120 N instead of 400 to 1 200 N. On the test models 20 of 9 312 and 55 of 26 056 jumpers were concerned; on two existing lines none. **How to see it:** a jumper whose tension is just its own weight, in results made before that date. Solve the line again to get the right ones. Now the solve is finished, and where it does not converge the jumper is refused with the reason.

On the first existing line (99 weather cases, the wind from both sides): before, one jumper on two strings that may push failed in most cases with the wind from one side, another (on one string) in a few cases; now all solve but one jumper in one extreme case, a few millimetres too short for its two Vs that may push, said so. Every jumper that solved before has the same shape.

## Stable shapes, and the shape it keeps as the wind rises

A jumper held at points by strings can have **more than one stable
shape**: on a real line (2026-11-16) two jumpers, each a loop of 17.6 m
between ends 13.5 m apart held at two clamps on V strings, were stable
with the loop lying to either side at every pressure up to 1500 Pa.
Newton's method converges to *any* equilibrium, and two things followed:

- **Unstable equilibria.** Solved from the hinged catenary, the rod
  stopped on saddles of its energy (tensions of 1.4–2.8 kN between
  stable shapes of 0.2–0.5 kN): shapes no jumper keeps — 1.2–1.9 m
  outside its swing band. Since 2026-11-16 every rod solve checks the
  energy's curvature in the directions the constraints allow (the
  smallest eigenvalue of the Lagrangian's Hessian on their tangent
  space, `rod::Rod::least_curvature`); where it is negative, the shape
  is turned a little along that direction, each way, and solved down
  the energy (the Hessian shifted by more than its negative curvature,
  then Newton) to a stable shape, the one of lower energy kept
  (`Rod::stable`; at most 8 times, else an error in words). A stiff rod
  forced into a V under a single string is such a case too: the plumb
  shape is a saddle, the rod buckles sideways (two tests asked for the
  saddle until then; corrected). Since 2026-12-11 (O17's question 28)
  the check first tries the Cholesky decomposition of the Hessian
  \\( H \\) over every direction plus a penalty on leaving the
  constraints, \\( \rho A^\mathsf{T} A \\) (\\( A \\) the constraints'
  rows, \\( \rho \\) ten times
  \\( \lVert H \rVert / \lVert A^\mathsf{T} A \rVert \\)), plus half
  the allowance (\\( 10^{-9} \\) of the rod's
  stiffness scale). Along the directions the constraints allow
  (\\( A z = 0 \\)) the penalty is nought, so where the decomposition
  exists the least curvature over those directions is above minus half
  the allowance, and the shape is stable by the eigenvalue check as
  well: it is returned as it is, as the eigenvalue check would return
  it. Where it does not exist (a saddle, or a stable shape the penalty
  does not make positive, such as a stiff rod pushed along its length
  by its clamps), the eigenvalue check decides as before. Every check is
  kept, and the shapes are the same bit for bit (the results compared
  before and after on the example lines, the validation cases and a
  synthetic country); every stable shape of the rod's tests, those
  held by strings too, is found by the decomposition alone, none of the
  saddles. This takes the place of "the stability check once on the
  length found" that question 28 proposed, which would have left some
  lengths' shapes unchecked.
- **The Newton steps' linear system** is a band (each piece bends
  against its neighbours only) with the far end's three rows and
  columns and those of the taut strings beside it. Since 2026-12-11
  (O17's question 28) it is factored by an LU decomposition doing
  exactly the operations of the dense one (nalgebra's, with its partial
  pivoting) but those multiplying by a zero (`rod::lu`): every
  entry gets the same updates in the same order, so every step is the
  same bit for bit (but for the sign of a zero), at some 20 n²
  operations instead of (2n)³/3; where a number not finite comes up,
  the dense decomposition is taken. Since 2026-12-16 the entries that
  are zeros because of where they stand are not looked at either: which
  ones those are follows from the rod (a piece beside pieces that are not
  its neighbours, but for those up to the last one a string holds, which
  stand beside one another). The same numbers again, the signs of the zeros too: tested
  against the decomposition before, on random matrices (swapped rows,
  singular ones) and at every Newton step of whole lines.
- **Which stable shape.** From the hinged catenary at each pressure the
  shape found depended on that start, not on the jumper: on the real
  line it changed from one loop to the other between 116 and 148 Pa.
  Since 2026-11-16 a stiff jumper in the wind is solved **as the wind
  rises from still air** (`jumper::rise`): in still air from the hinged
  catenary, then at every 100 Pa up to the case's pressure and at that
  pressure, each from the shape its path predicts there (the last two
  shapes carried on linearly; `Rod::solve_from`, Newton on the residual
  from there, the taut strings kept); a shape off that prediction by
  more than 0.05 m and a quarter of the predicted move halves the step,
  down to 5 Pa. The path is the same to every pressure up to the last
  100 Pa step below it (the 100 Pa grid), so the shapes of a case's
  pressures — its wind steps, its band's levels — are of one path, but
  for a jumper with shapes near each other that ends one of them inside
  a 100 Pa step: there the shape reached can depend on the step (on the
  real line one jumper, its shapes 0.2 m apart between 100 and 135 Pa:
  0.62 m outside its band at 130 Pa; since 2026-11-17 solved every 10 Pa
  there, [below](#shapes-that-swap-between-the-bands-pressures)).
  **Assumption:** the jumper hangs in its still-air shape (as cut, as
  built) when the wind starts ([its other shape in still
  air](#a-second-shape-in-still-air) is said).
- **A snap.** Where a shape stops existing (a limit point: on the real
  line one loop at about 1480 Pa from one side) the step halves to 5 Pa
  and the shape moves by more than 0.5 m: the jumper **snaps over** to
  another stable shape (the one the energy leads to from where it was,
  else the one from the hinged catenary). The pressure is kept
  (`JumperShape::snap`, the case's pressure before the jumper's local
  wind factor).

Cost of the rising wind: about ⌈P / 100 Pa⌉ solves from a near shape
besides still air's, a few more where the path bends, and the stability
check in every rod solve. Measured on the real line (526 jumpers, a quiet
computer): all jumpers of a 1300 Pa case 2.05 s against 0.33 s solved
once from the hinged catenary, of a 500 Pa case 1.19 s against 0.12 s — a
windy line solve takes that much longer (its sections took seconds).
Every 10 Pa all the way (tried, to settle the jumper below): 19.7 s
against 4.1 s at 1300 Pa on a busy computer; not taken.

### As the wind falls again

Since 2026-11-17 (the decision) the clearance runs (the swing
bands and wind steps of the safety volumes, the clearance windows and
`ohl zones`; the danger trees leave the jumpers out) also solve a stiff jumper **as the wind falls**
from the case's own pressure back to each pressure solved below it — its
band's levels, its wind steps, and still air (one solve from each side:
the still air *after* the wind; `jumper::WindPath::falling_from`,
`JumperShape::falling`):

- its rising path is walked on from the pressure solved up to the case's
  own (the same steps, `jumper::walk`); where that runs **without a jump**
  — no step of the smallest size off its predicted shape, no snap, and
  none found walking again, without the allowance for its predicted move,
  a step taken thanks to it — the
  falling path is the rising one followed back (`Falling::Same`): the
  shapes of a stable equilibrium change continuously with the wind, and
  a branch followed up without leaving it is followed back down alike.
  **Assumption** (not proven for every jumper; exact: the walk down every
  time, twice the cost): a jump smaller than 0.05 m and a quarter of the
  step's predicted move, which the walk does not see, is not a change of
  shape that matters for a clearance;
- where it jumped, the falling path is walked down from the case's own
  pressure to the pressure solved (`Falling::Other` when it ends in another
  shape — more than 1 mm from the rising one —, `Falling::Failed` with why
  when it cannot be solved);
- the band and the positions take **both** shapes (the other shape as a
  level of the band, and checked with the wind steps); still air reached
  falling from each side is a level of the band too.
- **NOT ON THE SAFE SIDE** stays said for a jumper that snapped wherever
  the falling wind is not held: a solve below the snap without its falling
  path (not solved, or failed), or no still air reached falling (the plain
  checks of one case's positions without band and wind steps). Held, the
  results say the jumper is checked in both shapes.
- **Simplification:** along each path the jumper's ends stay where the
  sections put them at the pressure solved (the clamps of the pressure
  solved; as the rising path takes them since 2026-11-16): the path
  chooses the shape; its last solve is at the pressure solved, exact.

Cost: the walk from the pressure solved up to the case's own besides the
rising path (its steps taken thanks to the allowance walked again), and
where it jumped the walk back;
still air from each side one walk up (and down where it jumped).
Measured on the real line (526 jumpers, a 500 Pa case, one side, a busy
computer): at 170 Pa 2.23 s against 1.67 s, at 330 Pa 2.17 s against
1.13 s, still air reached falling 2.09 s (new), the full pressure 1.26 s
unchanged: the jumpers of a band about 1.9 times as long. The whole band
with the swaps below (a quiet computer): a 300 Pa case 18.0 s against
4.7 s (its sections take little: the jumpers' paths, the checks between
levels, 2 s, and 56 solves between levels, 4 s, are most of it), a 500 Pa
case 388 s against 364 s (its sections take most).

### A second shape in still air

A stiff jumper can have two stable shapes in still air: its loop lying to
either side, or hanging down and lying nearly flat. Which one it is in
depends on how it was hung and on the winds since. One of them has to be
taken (**Decision (2026-12-16):** "I mean lowest energy should be right"):

> **Once a jumper's length is known, its shape without wind is the stable
> one of lowest energy.**

There is no other rule. It holds for a jumper given by its length and for
one given by its sag, and for every case without wind, at every
temperature and with ice, each with its own loads. A wind still rises from
that shape ([above](#stable-shapes-and-the-shape-it-keeps-as-the-wind-rises)).
Before 2026-12-17 the shape was the one the solver came to from the hinged
catenary, so it could depend on the solver.

**Energy.** \\( E = -\sum_m \mathbf f_m \cdot \mathbf x_m + \sum_i c\,(1 - d_i \cdot d_{i+1}) + 2c\,(1 - d \cdot e) \\): the potential of the loads \\( \mathbf f_m \\) at the nodes \\( \mathbf x_m \\) (the wire's weight, its ice, its share of the strings) and the bending in the wire and at its clamps. The strings are rigid and hold no energy.

**How it is found** (`jumper::Stiff::lowest`). The jumper is solved from
several starts, always the same ones, and the lowest of the stable shapes
they lead to is taken:

1. the hinged catenary, as it hangs;
2. without helping strings: the same catenary bent into the directions its clamps hold, as it hangs and turned by 90° to either side about the line through its ends. Where none of them solves, it is turned by every 30° (a few loops about to tip over);
3. on helping strings, where the way to the strings decides and not the start: the jumper pushed to either side by its own load, then let go;
4. the mirror image of the lowest shape found so far, about the vertical plane through the jumper's ends.

**Simplification:** that is a search, not a proof; a shape none of the starts leads to is not found. Exact: a global search of the rod's energy. Measured: on a test model every jumper (9 312, in still air at two lengths and in ice) was also solved from 36 starts. None of them found a lower shape. The 19 hardest of them, each over 27 lengths in two cases with seven sets of the [solver's constants](#the-damping-of-the-steps) (7 182 solves), always came to the same, lowest shape. The whole model in still air and in ice gave the same shapes within 10⁻⁶ m with each of the seven sets. On strings, pushes from a quarter of the load to twice the load all led to the lowest shape of each of some 100 jumpers of two existing lines, in 12 cases.

**Level energies.** Two shapes whose energies differ by at most 0.01 J (`LEVEL_ENERGY`: 1 kg lifted by 1 mm) count as level. This is so for the two mirror images of a symmetric jumper, where rounding would choose. Then the shape whose middle lies farther east is taken, within 1 mm the one farther north, within 1 mm the lower one. That rule is arbitrary, but it is the same on every computer, for any order of the jumper's ends and whatever was solved before.

**Given by a sag.** The wire is cut so that it hangs with the sag asked ([below](#cutting-a-jumper-given-by-its-sag) is how), and then the rule above applies to that length. Where another shape has the lower energy, the wire **turns over**: the jumper does not keep the sag it is given by. It is not refused; its note says the sag asked, the sag it gets and what helps: a hinged clamp, another clamp angle or a smaller sag.

**NOT ON THE SAFE SIDE: a jumper that hangs in its other shape.**

- *What is left out:* the lowest energy says which shape is the more stable one, not which one the jumper is in. It can be hung in the other shape, or a storm can push it there, and it stays. Only the checks of distances look at the other shape, and only in still air ([the table below](#who-looks-at-both-shapes)). The loads on the structure, the fields, the drawings and every wind position take the lowest shape alone.
- *Why it can be unsafe:* the other shape lies up to some metres away, so it can be nearer to the structure or another wire, also when the wind blows it from there. Its pull on the clamps differs too.
- *How to notice it:* the jumper's note says that it can rest in two shapes, how far they are apart and by how much their energies differ (`ohl line`, the jumper's properties). In results and on site: a shape that jumps between neighbouring temperatures, or that is another one after a wind.
- *What makes it safe:* a hinged clamp, another clamp angle or a smaller sag, so that only one shape is left; or both positions checked by hand.

**The clearance runs check both shapes in still air**
(**Decision (2026-12-13):** "Approve" — both still-air shapes of a jumper
checked as positions). Every solve of the line gives the second shape where
it found one, as it costs nothing more: the lowest of the others found, if
it lies more than 0.05 m from the first (`OTHER_STILL_APART`,
`JumperShape::other_still`). In the wind it gives how far it lies from the
shape the wind rises from (`JumperShape::still_apart`). Until 2026-12-14
only the first was checked and the other said **NOT ON THE SAFE SIDE**. The
results say each jumper with a second shape and how far apart.

Against the ground, the points and the structure the second shape is a
position of its own (`JumperShape::other_still_shape`). Between wires it is
a wire of its own beside the first (`ohl_clearance::wires_both_shapes`).
With two such jumpers side by side either may rest in either shape, so all
four pairs are measured and the lowest governs; a jumper's two shapes are
never a pair, as it is in one of them at a time.

#### Who looks at both shapes

In still air, with or without ice:

| Check or result | Both shapes? | How the results name the second |
|---|---|---|
| [Vertical and radial clearances](clearances.md), in the windows and by `ohl zones` | yes, since 2026-12-14 | "no wind, the jumpers' other stable shape" |
| Wire clearances window: the ground, the points, this line's wires | yes, since 2026-12-14; two such jumpers in all four pairs since 2026-12-17 | "jumper J1, other shape", and the same case |
| Wire clearances window: the jumpers of other routes and other lines | yes, since 2026-12-17 | the same |
| `ohl line` with clearance rules, the wire clearance report | yes, since 2026-12-17 | `jumper:J1, other shape` |
| The network's [clearance check on a working set](scoped-checks.md#clearances-between-wires) | yes, since 2026-12-17 | `jumper:J1, other shape` |
| [Internal clearances](internal-clearances.md#a-jumper-that-can-rest-in-two-shapes) | yes, since 2026-12-17: the smaller distance | "jumper J1, other shape" |
| [Safety volumes](safety-volumes.md) | yes, since 2026-12-14 | "still, the jumper's other shape" |
| [Magnetic](magnetic-field.md) and [electric](electric-field.md) fields | no: the shape of lowest energy | — |
| [Loads on the structures](structure-loads.md) | no: the shape of lowest energy | — |
| The views, profile sheets, drawings, cuts and [measurements](measurements.md) | no: they draw the shape of lowest energy | — |
| [Danger trees](lidar-analysis.md) and the isoclearance lines made with them, the right-of-way, [galloping](galloping.md), [ice shedding](ice-shedding.md), the [distance between conductors](distance-between-conductors.md), the thermal limit by clearances | they leave jumpers out, in either shape | — |

**NOT ON THE SAFE SIDE — what takes the shape of lowest energy alone.** What
is left out: the fields and the loads with the jumper in its other shape.
Why it can be unsafe: a field is higher near a conductor that lies some
metres nearer, and the jumper's pull on its clamps differs. What makes it
safe: the same as above, so that one shape is left, or those places worked
out by hand. In the wind every line of the table takes positions blown from
the shape of lowest energy alone (next paragraph).

**NOT ON THE SAFE SIDE — a jumper hanging in its other shape in the wind**
(said in the results of a windy case whose still air after a wind from a
side does not reach that shape). What is left out: its positions in the
wind when it hangs in the other shape — every wind position is solved
rising from the shape of lowest energy. Why it can be unsafe: blown
from the other shape the loop can swing elsewhere than the band holds,
nearer a target than shown. What makes it safe: its shape seen on site
(the shape checked in the wind is the one it hangs in), or those positions
checked by hand; where the still air after a wind from a side is the
other shape, the band holds the shapes of that falling wind (said as
checked). Measured on the real line (10 °C): 7 of its 526 jumpers have
a second still-air shape, 0.9–5.5 m from the first (two loops of 17.6 m
among them); in a 300 Pa and a 500 Pa case one and two of them were reached
by the still air after a wind (measured before 2026-12-17).

**What it costs:** four solves more per jumper without strings. They
start near the shape and stop as soon as they come within 10 mm of one
already found, so a weather case takes 6 to 11 % more processor time
([measured](../development/performance.md#the-jumpers-shape-of-lowest-energy-2026-12-17)).
On strings, five solves and more.

### Shapes that swap between the band's pressures

A jumper whose shapes lie near each other can go over from one to the
other inside a step of the band (on the real line one jumper, its shapes
0.2 m apart between 100 and 135 Pa: 0.62 m outside its band at 130 Pa).
Since 2026-11-17 two things find such a swap between two neighbouring
solved pressures of a side (still air, the levels, the steps, the full
pressure):

- **A jump on a path** (`JumperShape::jumps`): a step of 5 Pa off its
  predicted shape, a snap, or a step taken only thanks to the allowance
  for its predicted move that, walked again without it, jumps (rising,
  rising further, or falling);
- **Shapes that do not lead to each other** (`jumper_swaps::cross_swaps`):
  the jumper solved at the upper pressure from its shape at the lower one,
  and at the lower from the upper (`jumper::solve_jumper_from`), lands
  more than 0.05 m from the shape solved there. This finds the real line's
  case: each path, its ends held where the sections put them at the
  pressure solved, ran smoothly — but to the one shape at 100, 110 and
  140 Pa and to the other at 120 and 130 Pa (which shape a path reaches
  depends on where the ends are: with the ends moving with the wind the
  jumper goes over from one to the other in between). Two shapes of two
  models (a stiff jumper gone taut, solved as a cable) are not compared;
  nor jumpers on taps on other jumpers.

Either makes that jumper alone
be solved **every 10 Pa over that interval only**
(`ohl_clearance::jumper_swaps`), rising and falling, with the sections at
its structures (`jumper_swaps::jumpers_part`: those with a point at a
structure it touches, those tapped, and those sharing an assembly or a
spacer with them); its band holds those shapes too, and the results say
which jumpers, from which side, over which pressures. Not with wind
steps of 10 Pa or less (they solve every 10 Pa already). **Simplification:**
at calculation levels 3 and 4 these solves leave out the wires on the
structures not solved with them (the structures move less): they add
levels to a band, never take any away. Measured on the real line (the
band of the default spacing against 10 Pa steps, both with these solves):
the jumpers' worst excess over their bands 0.62 m → 0.13 m at 300 Pa (11
jumpers solved between levels, 56 more solves of the sections at their
structures) and 0.19 m → 0.089 m at 500 Pa (20 jumpers, 94 solves); none
more than 0.15 m outside (3 before in each). The jumpers' band margin
stays 0 by default and its NOT ON THE SAFE SIDE note stays.

## When a jumper fails

- **A section at an end not solved.** The jumper's ends are the solved clamps of the sections through them. When one of those sections fails in a weather case, the jumper fails too and names it, rather than hanging between the attachments' data points.
- **Ends less than 0.1 m apart horizontally.** A jumper given by its length or sag (one catenary element, or the rod) cannot be vertical: a vertical jumper is given by its tension ([a riser](#a-riser-a-jumper-given-by-its-tension)).
- **A riser slack.** A jumper given by its tension whose tension falls to zero somewhere along it in a weather case.
- **A support string out of reach.** A string's top is farther from either end than the jumper's length to its clamp plus the string's length.
- **Too short for its strings.** No shape holds every string, although each alone could reach (through springs, above): said so, with about how far beyond the jumper's reach its strings hold which point.
- **Strings that do not settle.** Strings going taut and slack in turn 8 times. Not met in testing.
- **Not at rest.** The last check of the shape found ([Tolerance](#clamped-jumper-an-elastic-rod)) fails. Not met in testing.
- **No convergence.** Not by the steps, nor the steps in \\( EI \\), nor through springs: the message says so and names each one's residual. This is rare since the solve runs in coordinates relative to the first end.
- **Sag cannot be reached.** The sag asked for is less than the taut jumper's, or would need more than 20× the chord length.
- **A sag the stiff loop jumps over.** A short, stiff jumper has more than one resting shape. As its wire is made longer, its loop can jump from one to the other at some length, and no length gives a sag between the two. Example: a 587-AL3 wire (\\( EI \\) 551 N·m²) with 2.29 m between its clamps, the far one held steeply upwards, jumps from 2.10 m to 2.52 m of sag at 6.58 m of wire. A sag of 2.2 m is then refused, with the length and both sags said: *give a sag outside these two, or a length*. (Before 2026-12-16 the message only said that no length was found in 40 iterations, and where the search closed in on the jump early enough it took a length there without saying that its sag was not the one asked; not met on a fused test model with 5 454 jumpers given by their sag.)

## Expected ranges

Physical values for typical high-voltage jumpers (indications to check a model against, not limits):

| Quantity | Typical range | Notes |
|---|---|---|
| Length | 3–15 m | longer on wide dead-end crossarms and taps |
| Sag in still air | 0.5–3 m | clearance to the structure usually decides it |
| Tension | 50–1 000 N | tens of newtons for a short light jumper, hundreds with ice or wind |
| \\( EI \\) (estimated, \\( k = 0.2 \\)) | 15–1 500 N·m² | grows with \\( E d^4 \\): ~17 for a 13 mm wire, ~455 for Drake 26/7 (28 mm), ~1 500 for a 40 mm conductor |
| Reduction factor \\( k \\) | 0.2–0.35 | default 0.2 |
| Clamp exit angle | 0–45° from the tension string's line, towards the load | default 30°; 0: along the string |
| Change of sag between −20 °C and 80 °C | a few cm to a few dm | the length changes by \\( \varepsilon \approx 2 \cdot 10^{-3} \\); the clamps move too, so the sag below the chord can even shrink when hot |

Computation (release build; times for one core — jumpers are independent, so a weather case solves them on all the cores):

| Step | Expected cost | Exit clause |
|---|---|---|
| Catenary element solve | ~1 µs | 100 iterations (10 s only against a loop) |
| Rod Newton iteration (\\( 2n+3 \\) unknowns, \\( n \approx 24 \\)) | ~50 µs | — |
| Rod solve (5–30 iterations; ~10 on average since 2026-12-16) | 0.25–1.5 ms; ~0.75 ms on average before 2026-12-11, less since | 150 iterations, 60 s |
| Rod solve with a support string | a few times the above | string steps no smaller than 1/64 of the way |
| Rod solve with support clamps (one or two strings) | 2–5 ms for a 10.8 m jumper (sections included) | the same per solve; 8 rounds of strings going taut or slack |
| Through springs (only where the above fail) | 7–10 rough Newton solves more: 20–150 ms for a 17 m jumper | 400 iterations, 60 s per solve |
| Cut from a sag, hinged | ~50 µs | 200 iterations; 20× chord |
| Cut from a sag, clamped | 5–15 ms (end sections plus 5–15 rod solves) | 40 iterations; 20× chord |
| A weather case, 433 clamped jumpers | ~0.3 s on one core, divided by the number of cores | — |
| An edit of one section (its jumpers only) | ~10 ms | — |

The rod's times above were measured before 2026-12-11. Since then (O17's question 28) the Newton steps' system is solved as the band it is and the stability check ends at a Cholesky decomposition wherever it finds the shape stable: the first weather case of a 2 000-pylon synthetic country (6 471 clamped jumpers, cut from their sag) is solved from scratch in 26–28 s instead of 62–67 s, with the same results bit for bit ([performance](../development/performance.md#o17s-questions-28-and-29-the-jumpers-rod-solve-and-the-circuits-lookups-2026-12-11)).

A weather case is solved in full the first time it is shown, which costs the line's jumpers once; after that only edits re-solve them.
