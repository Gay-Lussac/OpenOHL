# Optimum structure spotting

*In the application: [Spot structures](../user-guide/spotting.md#in-the-application), every setting and what it changes.*

Spotting chooses positions, types and heights of the structures along a route so that the line costs least while every constraint holds. Treated as a shortest-path problem over candidate structure sites, it is solved exactly (on the candidate grid) by **dynamic programming**. This approach goes back to Mitra and Wolfenden (*A computer technique for optimizing the sites and heights of transmission line towers — a dynamic programming approach*, The Computer Journal 10(4), 1968) and has been used, with variations, in most optimum-spotting programs since (e.g. Bellman's principle of optimality, R. Bellman, *Dynamic Programming*, Princeton University Press, 1957).

## The problem

- **Ground profile** \\( g(s) \\): station \\( s \\) along the route's centreline, elevation \\( g \\), linear between the points where the centreline crosses the edges of the terrain triangles.
- **Candidate stations** \\( s_0 < s_1 < \dots < s_{N-1} \\): every `step` metres from the start, plus the **required** stations (start, end, alignment points). Stations inside forbidden zones are dropped. No span may pass over a required station.
- **Candidates** \\( k \\) (a structure type with an extension): cost \\( C_k \\), height of the lowest wire point \\( h_k \\), dead-end or not, allowable spans by line angle. At each station only the candidates that may stand there are kept: dead-ends at the ends; at an alignment point those whose allowable spans reach its angle.
- **A span** from \\( (i, k) \\) to \\( (j, l) \\), of length \\( L = s_j - s_i \\), is feasible when \\( L_{min} \le L \le L_{max} \\) and the wire keeps the clearance \\( c \\).
- **Each structure** \\( (j, l) \\) between spans \\( L_b \\) (back) and \\( L_a \\) (ahead) must keep its **wind span** \\( (L_b + L_a)/2 \\) and **weight span** \\( (L_b - x_b) + x_a \\) — \\( x \\) the horizontal distance of a span's low point from its back structure — within its allowable spans at its line angle (the start has only \\( L_a \\), the end only \\( L_b \\)).
- **Cost**: \\( \sum C_k \\) over the structures \\( + \sum (C_{span} + p\\,\ell) \\) over the spans, with \\( \ell \\) the wire length of a span and \\( p \\) the price per metre of all its wires.

![Structure j between its back span L_b and its span ahead L_a: the wind span from mid-span to mid-span, the weight span from low point to low point](../images/theory/wind-weight-span.svg)

*The wind span and the weight span of a structure, with the low points \\( x_b \\) and \\( x_a \\) measured from each span's back structure (schematic).*

## The wire and the clearance

In the design (maximum sag) condition the wire is a catenary of horizontal tension \\( H \\) and load \\( w \\) per metre ([The design condition](#the-design-condition)), parameter \\( C = H/w \\), between the wire points \\( z_i = g(s_i) + h_k \\) and \\( z_j = g(s_j) + h_l \\) ([Sag-tension](sagtension.md)). Between two consecutive profile points the ground is a straight line of slope \\( m \\), and the wire minus the ground is convex, so its least value on that piece is where the wire's slope equals \\( m \\):

\\[ x^* = x_{low} + C \operatorname{asinh} m, \\]

clamped to the piece. The smallest clearance of the span is the least of these values — exact, with one evaluation per profile piece. A span is rejected as soon as one piece falls below \\( c \\).

![A ground profile with candidate stations every step, a forbidden zone and a required station; structures at chosen stations, the wire between their lowest wire points and the clearance c above the ground](../images/theory/spotting-profile.svg)

*Spotting on a profile: candidate stations, spans between candidate structures, and the least clearance of a span found on each ground piece (schematic).*

**Conservative:** the wire hangs from the lowest wire point of each candidate (\\( h_k \\)): higher wires of the same structure clear the ground by more. Exact: each wire from its own point.

**NOT ON THE SAFE SIDE — one catenary for every span.** *Left out:* the spans' own tensions, the outer phases and the wind — one catenary of the given \\( H \\) and \\( w \\) is taken for every span (the ruling-span idea), in the vertical plane over the route's centreline, not swung aside. *Why it can be unsafe:* real spans differ in tension with their lengths, the outer phases hang beside the centreline over side slopes, and wind swings the wires; each can lower the clearance below the one found. *What makes it safe:* the placement solved and checked as a line ([Sag-tension](sagtension.md), [Terrain and ground clearance](../user-guide/terrain.md)), which is what a spotted route is for next. **Said** in every spotted route's notes (*NOT ON THE SAFE SIDE: one catenary of the given tension for every span …*, 2026-11-08).

**NOT ON THE SAFE SIDE — holes in the terrain.** *Left out:* the ground in a hole of the terrain along the route — it is bridged in a straight line. *Why it can be unsafe:* a hollow is then filled (safe), but a hump in the hole is missed, and the clearance over it is smaller than the one found. *What makes it safe:* terrain without holes along the route (more survey data, or a surface that covers it). **Said** in the notes (*NOT ON THE SAFE SIDE: n hole(s) … bridged*).

## The design condition

The clearance is kept in **one design condition** (the window's *Design
condition* and *Design temperature*, `--weather`/`--case` and
`--temperature`): still air at a temperature \\( t \\) from −50 to 250 °C,
or a weather case with its temperature, ice and wind. The wire's load per
metre in it:

\\[ w = \sqrt{(w_c + w_{ice})^2 + w_{wind}^2}, \\]

with \\( w_c \\) the wire's own weight per metre at \\( t \\) (conserved as
it lengthens, [The wire's own weight is conserved](sagtension.md#the-wires-own-weight-is-conserved)),
\\( w_{ice} \\) the case's ice per metre and \\( w_{wind} \\) its wind pressure
times the iced diameter, as every solve takes them
([Weather loads](sagtension.md#weather-loads)). In still air
\\( w = w_c \\), as before. **Decision (2026-12-06):** "Unless it's very
critical go ahead with recommendations" — the design condition may be one
of the weather cases, ice and wind included; the default is unchanged.

The design condition must be the one of the **largest sag**. EN 50341-1:2001
bases the vertical clearances on the maximum conductor temperature
(5.4.2.2.1, p. 82) and asks for the ice load of the clearances too
(5.4.2.2.2, "Ice load for determination of electrical clearance",
pp. 82–83), its value from each country's rules; the external clearances
hold from still air to the three-year wind without ice (5.4.2.2.3, p. 83).
Where ice sags more than the hottest case, give the iced case.

![One span over the ground: the wire in still air at the design temperature, and below it the same span with the design tension in an iced weather case, sagging more and keeping less clearance; on the right, looking along the line, a wire swung by the wind by its swing angle, its whole sag taken as vertical instead of the sag times the cosine of the angle](../images/structures/spotting-design-condition.svg)

*The design condition (schematic).*

**Conservative — the wind.** With wind, the catenary carries the resultant
\\( w \\) and its whole sag is taken as **vertical**. A wire swung by the
wind hangs in a plane turned by its swing angle
\\( \theta = \arctan\big(w_{wind} / (w_c + w_{ice})\big) \\): its vertical
sag is about the sag times \\( \cos\theta \\), smaller. *Exact:* the swung
plane's vertical part (and the wire moved aside over the ground across the
line, which the vertical-plane profile cannot hold: see *one catenary for
every span* above). **Said** in the notes with the angle (*Conservative:
with the wind of the design condition …*).

**The conditions checked.** The spotting keeps the clearance in the design
condition and in the weather cases checked too ([Several weather
cases](#several-weather-cases)), and in no other weather case. **Said** in
every spotted route's notes (*the ground clearance is kept in this one
design condition only …*, or *… in the design condition and in …*, with
*check the saved line in all its weather cases (Vertical clearances)*); the
[vertical clearances](../user-guide/vertical-clearances.md) of the saved
line in all its weather cases are the clearance of the line.

## Several weather cases

**Decision (2026-12-06):** "Unless it's very critical go ahead with
recommendations" — the clearance kept in several weather cases in one run
and uplift checked on each proposal (roadmap O33, its first part). The
design tension \\( H \\) is given in the design condition. Every case
checked too is taken at the tension \\( H_k \\) the spotted spans give it:
the spans between the lowest wire points of the structures form one
tension section in the blocks, strung to \\( H \\) in the design condition,
linear elastic, as the saved line is strung
([The proposal as a line](#the-proposal-as-a-line);
[Tension sections](sagtension.md#tension-sections)). The wire's own weight
per metre is that at the design temperature, conserved as the wire
lengthens; the case brings its temperature, ice and wind.

**The largest sag governs.** Between two given wire points a catenary's
shape depends only on its parameter \\( C = H/w \\), and of two catenaries
through the same points the one with the smaller \\( C \\) hangs lower
everywhere between them. (The difference of two such catenaries vanishes
at both ends and has one sign between them; the test
`catenaries_are_ordered_by_their_parameter` checks it on level and
inclined spans.) So of the design condition and the cases, the one with
the smallest

\\[ C_k = \min_i \frac{H_k}{w_{k,i}} \\]

over the spans \\( i \\) — \\( w_{k,i} \\) the resultant load per metre of
span \\( i \\) in case \\( k \\), its own weight spread over its stretched
length — keeps the least clearance in **every** span. The dynamic programme
checks that one only: one span check per candidate pair whatever the
number of cases, the same cost as one condition. The results name it
(*clearance governed by …*).

**The tensions refined by the spans found.** \\( H_k \\) depends on the
spans, which the spotting chooses. A run therefore goes in **rounds**:

1. The first round takes each case's \\( C_k \\) of one level span of half
   the longest span.
2. A round spots with its \\( C_k \\). The placement found is checked again
   with the \\( C_k \\) of **its own spans**: every span's clearance and
   every structure's limits (`Problem::evaluate`).
3. If it keeps them all, it is a valid proposal; the cheapest valid one
   of the rounds is given. If the \\( C_k \\) did not change, the rounds
   stop; otherwise the next round spots with the new ones.
4. If it breaks one, the next round is stricter: each case's smaller
   \\( C_k \\) of the two (more sag) and larger uplift parameter.
5. At most 4 rounds, or until a stricter round finds nothing.

When no round's placement keeps every limit with its own tensions, the
last is given and marked **NOT KEPT**, with the limit it breaks in the
notes. Its clearance is never claimed. On the example two rounds suffice:
the second finds the first's placement again.

**NOT ON THE SAFE SIDE — the tensions of one tension section.** *Left
out:* the line's own solve. The spotted spans are one tension section,
linear elastic, every span at one tension. *Why it can be unsafe:* the
saved line is solved with its wire's stress-strain curves and creep, the
strings' swing and each span's own tension. In a case it can then sag more
than the spotting took. *What makes it safe:* the saved line checked with
the [vertical clearances](../user-guide/vertical-clearances.md) in all its
weather cases. **Said** with the stringing in the notes.

**Conservative — the wind** in a case checked too, as in the design
condition: the whole sag of the swung wire taken as vertical (the
resultant load). *Exact:* the swung plane's vertical part.

## Uplift

A structure is **pulled up** when its weight span (from the low point of
its back span to the low point of the span ahead, [The
problem](#the-problem)) is below 0: its wires pull it upwards. With
**Uplift** ticked (the default; `--no-uplift` turns it off), no structure
with a suspension string may have a weight span below 0 in the design
condition or any case checked. The dynamic programme keeps each state's
low point in the uplift condition too, beside the design condition's.

**The coldest case governs.** Between the same two points, a catenary with
a larger parameter has its low point farther from the middle. The low
point is pulled toward the lower structure, so the weight span of a
structure in a hollow shrinks. The condition with the largest

\\[ C^{up}_k = \max_i \frac{H_k}{v_{k,i}} \\]

governs, with \\( v_{k,i} \\) the **vertical** load per metre only (the
weight and the ice). This is normally the coldest case: the highest
tension without ice.

**Conservative — the wind left out of uplift.** A case with wind is taken
with its vertical load only: a larger parameter than with the resultant,
the low points shifted more, a smaller weight span. *Exact:* the swung
wire's vertical part.

**NOT ON THE SAFE SIDE unless the line's coldest case is checked.**
*Left out:* every weather case not chosen — uplift is checked in the design
condition and the cases checked too only. *Why it can be unsafe:* a colder
case left out has a higher tension and a larger parameter, which pulls the
low points farther and a structure in a hollow up harder than any
condition checked. *What makes it safe:* the line's coldest weather case
chosen (as the design condition or in *Also checked in*, `--check-case`),
and the saved line's structure loads checked in all its weather cases.
**Said** in the notes whenever uplift is checked (*NOT ON THE SAFE SIDE
unless the line's coldest weather case …*).

**Not checked: dead-ends.** Their strings pull along the line, and the
uplift of a strain structure is a structure load, not a string that lifts
off. **Said** in the notes (*uplift checked: … dead-ends are not checked
…*). Check the saved line's structure loads.

The allowable weight spans of the types (Method 1, [The
problem](#the-problem)) are checked in the design condition, as before. A
type's own least weight span (`min_weight_span`) is checked there too.

## Obstacles in plan

*Built, in active development (not approved yet).* With a clearance rule
file chosen (*Obstacles*, `--rules`), every span keeps the **point
rules** of that file to their targets as well as the ground clearance:
the coded survey points of the rules' classes (a road raised by its
vehicle height, a building, a crossed wire surveyed by hand: [Survey
codes](../user-guide/lidar-points.md#survey-codes)) and the point cloud's
points of those classes. The rules are read as the clearance checks read
them — classes and roles by the class scheme, the weather cases a rule
applies to, its distances by voltage and its increase with the altitude —
never a second copy.

**The targets in the wire's vertical plane.** Each target is projected on
the route's centreline (on every segment of it within the width read: near
an alignment point on both) and taken in the vertical plane over it at the
height of the lowest wire point of the structures, all wires there. Let
\\( e \\) be the target's horizontal distance from the farthest wire in
plan: its offset from the centreline less the line's half width \\( b \\)
(the farthest wire point of any candidate from its axis) and less the
wire's swing \\( s \\) in the wind (below), never below 0.

- A **vertical** clearance \\( V \\) (a target within the rule's vertical
  band \\( B \\): \\( e \le B \\)): the wire at least \\( V \\) above the
  target over the rule's **vertical depth** along the line, centred on it
  — a plateau the wire must pass above, as the vertical clearance check
  takes the wire at its lowest within that depth.
- A **radial** clearance \\( R \\) (\\( e < R \\)): the wire outside the
  circle of radius \\( r = \sqrt{R^2 - e^2} \\) around the target in that
  plane — the distance in space is at least
  \\( \sqrt{e^2 + d^2} \\) for a distance \\( d \\) in the plane, so
  \\( d \ge r \\) keeps \\( R \\). The wire is kept above the upper half of
  the regular 16-gon **circumscribed** about the circle (its sides touch
  the circle; the wire above it is outside the circle).

**Conservative — the vertical plane and the lowest wire.** A distance in
the plane is never more than in space, and every wire is taken at the
lowest wire point's height. *Exact:* each wire at its own place and height
— the [vertical](../user-guide/vertical-clearances.md) and
[radial](../user-guide/radial-clearances.md) clearance checks of the saved
line.

**Conservative — a target above the wire passed over.** The wire must pass
**above** every target by the rule's distance; a wire well below a target
(under a bridge, a higher crossed line) is not accepted, though the
clearance checks would accept it. *Exact:* the checks of the saved line.

**Conservative — the polygon.** Its corners stand out of the circle by at
most \\( r (1/\cos(\pi/16) - 1) \approx 0.019\,r \\). *Exact:* the circle.

**Conservative — the swing in the wind.** In a condition with wind the
wires swing aside by at most \\( s = f \sin\varphi \\), with \\( f \\)
the sag (from the chord) of the longest span at the steepest rise the
route allows (its ground's range plus the candidates' range of wire
heights) and \\( \varphi \\) the swing angle (from the condition's loads:
\\( \cos\varphi = w_v / w \\), for a case not above its value over the
spans). So targets that far farther aside are taken.

**Conservative — no exclusion near the clamps.** A rule's
`exclude_near_ends` is not used: the whole span is checked.

**The conditions a rule is kept in.** A rule applies to the conditions of
the run (the design condition and the cases checked) its weather cases
match (none given: all). The rules with the same conditions form a group,
whose wire is the catenary of the smallest parameter of those conditions —
its largest sag, as for the ground ([Several weather
cases](#several-weather-cases)).

**NOT ON THE SAFE SIDE — a rule of no condition of the run.** *Left out:*
its targets. *Why it can be unsafe:* in its own weather cases they can be
nearer the wire than it allows. *What makes it safe:* one of its cases
checked too (*Also checked in*, `--check-case`), or the saved line checked.
**Said** in the notes with the rule's name and cases.

**NOT ON THE SAFE SIDE — a rule's own calculation.** A rule that names its
calculation (e.g. maximum sag after creep) is kept in the run's conditions
at the design tension. *Why it can be unsafe:* the wire solved by the
rule's calculation can hang lower. *What makes it safe:* the saved line
checked. **Said.**

**NOT ON THE SAFE SIDE — the structures' sites.** *Left out:* whether a
structure stands on an obstacle — a structure can be proposed on a coded
object or in a tree stand. *Why it can be unsafe:* it cannot be built
there, or its own clearances differ from a span's. *What makes it safe:*
the sites checked, or kept out (`--forbid`). **Said** whenever obstacles
are kept.

**Not used, said:** screens (a band in plan the placement cannot change;
the vertical clearance window reports their points on a line), rules to
other lines' wires (NOT ON THE SAFE SIDE: a crossing line is to be
surveyed as a coded object of a point rule's class, or checked on the
saved line), and the rule file's ground rules — the *Ground clearance*
given is kept; a ground rule requiring more is said NOT ON THE SAFE SIDE
with its distance. Without a rule file the notes say NOT ON THE SAFE SIDE:
obstacles not checked.

**The voltage.** Rules whose distance depends on the voltage take the
line's nominal voltage — `--voltage`, else the largest of the line's
systems. With none, a table's **largest** distance (*Conservative*, said);
a formula with no largest is refused, asking for the voltage.

**The altitude.** A rule's increase with the altitude is taken at the
target's height or the highest wire point a structure can have (the
route's highest ground plus the candidates' highest wire point), the
higher — never below what is measured.

**The width read.** The targets are read within the line's half width,
the largest distance or band of a rule kept (at its altitude 200 m above
the highest wire point), twice the swing estimated before spotting and
10 m. After the run, the reach the requirements needed (with the run's
own tensions) is compared with it: **NOT ON THE SAFE SIDE** if it is
farther (*a target between is left out; read a wider corridor*).

### Checking a span against many targets

A span keeps a target's requirement where the wire is above every piece of
it: a plateau, or the polygon's 7 sides between \\( \pm r \\). Wire minus a
straight piece is convex (the catenary is), so its least value over the
piece is where the wire's slope equals the piece's — the same exact test
as for the ground ([The wire and the clearance](#the-wire-and-the-clearance)).

Dense point clouds make many targets; two **true bounds** keep it fast,
neither coarsening a result:

1. **Kept by the ground clearance already.** A requirement whose top is no
   higher than the lowest ground under it plus the ground clearance is
   left out: every span keeps the ground clearance in a condition of no
   less sag than the requirement's, so the wire is above it. Low
   vegetation drops out this way. The results count them.
2. **A tree by station.** The requirements left are held in a tree, each
   node with the stations it covers and its highest requirement. A span
   skips a node when the wire's lowest point over those stations is above
   it — exact for a convex wire: its lowest point over an interval is at
   its low point or at the interval's nearer end. The rest are checked
   exactly; for the result, the least margin is searched with the best
   found so far as the bar.

Tests check this against every requirement (the same least margin to
10⁻⁹ m, on random spans) and by sampling the wire densely: a span the tree
keeps passes above every plateau and outside every circle. The dynamic
programme with obstacles gives the least cost over every placement
(exhaustive search on random profiles).

## The proposal as a line

The placement found is written as a line: the route's centreline, the structures (typed, with their extension, turned to the route — the bisector at alignment points) and one section per attachment that every chosen type has, each **strung in still air at the design condition's temperature** \\( t \\) (its stringing condition). Solved as a line, every other weather case follows from that condition by the change of state ([Change of state](sagtension.md#change-of-state)), span by span with the real span lengths and the strings' swing ([Finite-element wire systems](wirefe.md#sections-sagging-and-clamping)).

- **Still air**: strung to the design tension \\( H \\) at \\( t \\).
- **With ice or wind**: strung to the tension \\( H_t \\) at \\( t \\), bare
  wire, that gives \\( H \\) in the design condition — the spotted spans
  (between the lowest wire points of their structures) taken as **one
  tension section** in the blocks, the same horizontal tension in every
  span, linear elastic: the unstressed length of the section at \\( H \\)
  under \\( w \\), then the tension of that length under \\( w_c \\) at the
  same temperature ([Tension sections](sagtension.md#tension-sections)).
  \\( H_t < H \\): the ice and wind add tension.

**NOT ON THE SAFE SIDE — the stringing worked back from the design
condition.** *Left out:* the line's own solve in that step — the
spotted spans are one tension section, linear elastic, every span at one
tension. *Why it can be unsafe:* the saved line is solved with its wire's
stress-strain curves and creep, the strings' swing and each span's own
tension; in the design condition it can then have a smaller tension than
\\( H \\) and a larger sag than the spotting took. *What makes it safe:* the
saved line checked with the [vertical clearances](../user-guide/vertical-clearances.md)
in all its weather cases. **Said** in the notes with the tension
(*NOT ON THE SAFE SIDE: strung to … kN at … °C in still air, the tension
giving the design tension …*).

**NOT ON THE SAFE SIDE** when neither the design condition nor a case
checked too is the condition of the **largest sag**. *Left out:* every
weather case not checked — the spotting keeps the clearance in the design
condition and the cases checked only. *Why it can be unsafe:* a hotter or
an iced case not checked sags more, and the ground clearance found is then
larger than the line has. *What makes it safe:* the case of the largest
sag checked (as the design condition or too) — the hot case at the
maximum conductor temperature (EN 50341-1:2001, 5.4.2.2.1, p. 82) or the
iced case (5.4.2.2.2, pp. 82–83), whichever sags more; and in every case
the saved line checked with the [vertical clearances](../user-guide/vertical-clearances.md)
in all its weather cases before going on: that check, not the spotting, is
the clearance of the line.

## Dynamic programming

The state is \\( (j, l, i) \\): a structure of candidate \\( l \\) at station \\( j \\) whose back span starts at station \\( i \\). Its value \\( V(j, l, i) \\) is the least cost of a chain of structures from the start to it:

\\[ V(j, l, i) = C_l + \min_{k,\\,h} \left[ V(i, k, h) + C_{span} + p\\,\ell(i,k \to j,l) \right] \\]

over the candidates \\( k \\) at \\( i \\) and the back stations \\( h \\) of \\( i \\), for feasible spans only, and where the structure \\( (i, k) \\) keeps its wind span \\( (s_i - s_h + s_j - s_i)/2 \\) and weight span. The answer is the least \\( V(N-1, l, i) \\) whose end structure keeps its own limits; the placement follows back from it.

Keeping the back station in the state makes every wind span exact. The weight span at \\( i \\) also needs the low point of the back span \\( h \to i \\), which depends on the candidate at \\( h \\): the state keeps the low point of its cheapest way in. A placement that is only feasible through a dearer structure at \\( h \\) (whose different height shifts the low point just enough) can therefore be missed. This is rare — extensions of one type move the low point little — and the tests compare the result with an exhaustive search on small hilly profiles.

**Simplification:** that low point. It costs only optimality: the placement found keeps every limit with the low points of its own structures; a cheaper one may exist. Exact: the candidate at the back station in the state too (\\( K \\) times the states).

## Cost

With \\( N \\) stations, \\( K \\) candidates and \\( R \\) stations within the longest span of each other:

- states: \\( N K R \\), memory \\( O(N K R) \\);
- span checks: \\( N K^2 R \\), each walking the profile points of the span;
- transitions: \\( O(N K^2 R^2) \\).

A 5 km route at 20 m steps with four candidates takes about 0.15 s in a debug build; a 10 km route at 10 m steps with 6 candidates and spans up to 500 m is of the order of \\( 10^8 \\) transitions — seconds in a release build. Every state counts as one iteration of the run's budget (`ohl_core::budget`, by default 500 million states or 5 minutes, or cancelled by the user); a stopped run reports why and gives no placement.

## Validation

- Exhaustive search: on six rough profiles (seven inner stations, three candidates with wind, weight and uplift limits), every placement is evaluated and the least cost compared with the dynamic programme's (`ohl-spotting` tests).
- Level ground (`benchmarks/spotting/flat.toml`, reference by hand in `reference_spotting.py`): the longest span keeping the clearance is \\( L_{max} = 2C \operatorname{acosh}(1 + (h - c)/C) \\), the optimum is the fewest spans of the longest grid length.
- A hill under a span: the optimum takes a taller extension (or, without one, an extra structure).
- Several conditions: a case that sags more gives the placement of the design condition with its parameter, and is named as governing; one that sags less changes nothing (`the_case_of_the_largest_sag_governs_the_clearance`). Exhaustive search as above with a case of more sag and an uplift case (`matches_exhaustive_search_with_cases_and_uplift`).
- Uplift: a suspension structure in a hollow between two hills, pulled up in a cold case, is refused by `evaluate` and not placed by the dynamic programme (`uplift_keeps_suspension_structures_out_of_hollows`).
- The example's main route with an iced, a cold and a 120 °C case and uplift: the proposal kept with its own spans' tensions (checked again), the hot case governing the clearance and the cold one the uplift, and the saved line solved in the ice and at 120 °C within 1.5 m of the clearance over the surface (its wires run 6 m aside of the centreline) (`several_weather_cases_on_the_synthetic_route`).
