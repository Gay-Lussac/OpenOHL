# Optimum structure spotting

*In the application: [Spot structures](../user-guide/spotting.md#in-the-application), every setting and what it changes.*

Spotting chooses positions, types and heights of the structures along a route so that the line costs least while every constraint holds. Treated as a shortest-path problem over candidate structure sites, it is solved exactly (on the candidate grid) by **dynamic programming**. This approach goes back to Mitra and Wolfenden (*A computer technique for optimizing the sites and heights of transmission line towers — a dynamic programming approach*, The Computer Journal 10(4), 1968) and has been used, with variations, in most optimum-spotting programs since (e.g. Bellman's principle of optimality, R. Bellman, *Dynamic Programming*, Princeton University Press, 1957).

## The problem

- **Ground profile** \\( g(s) \\): station \\( s \\) along the route's centreline, elevation \\( g \\), linear between the points where the centreline crosses the edges of the terrain triangles.
- **Candidate stations** \\( s_0 < s_1 < \dots < s_{N-1} \\): every `step` metres from the start, plus the **required** stations (start, end, alignment points). Stations inside forbidden zones are dropped. No span may pass over a required station.
- **Candidates** \\( k \\) (a structure type with an extension): cost \\( C_k \\), height of the lowest wire point \\( h_k \\), dead-end or not, allowable spans by line angle. At each station only the candidates that may stand there are kept: dead-ends at the ends; at an alignment point those whose allowable spans reach its angle.
- **A span** from \\( (i, k) \\) to \\( (j, l) \\), of length \\( L = s_j - s_i \\), is feasible when \\( L_{min} \le L \le L_{max} \\) and the wire keeps the clearance \\( c \\).
- **Each structure** \\( (j, l) \\) between spans \\( L_b \\) (back) and \\( L_a \\) (ahead) must keep its **wind span** \\( (L_b + L_a)/2 \\) and its **weight span** — the wire's vertical load at it over its vertical load per metre, in still air the wire's length from the low point of its back span to the low point of the span ahead — within its allowable spans at its line angle, in every condition of the run ([Allowable spans and string swing](#allowable-spans-and-string-swing); the start has only \\( L_a \\), the end only \\( L_b \\)).
- **Cost**: \\( \sum C_k \\) over the structures \\( + \sum (C_{span} + p\,\ell) \\) over the spans, with \\( \ell \\) the wire length of a span and \\( p \\) the price per metre of all its wires.

![Structure j between its back span L_b and its span ahead L_a: the wind span from mid-span to mid-span, the weight span from low point to low point](../images/theory/wind-weight-span.svg)

*The wind span and the weight span of a structure, with the low points \\( x_b \\) and \\( x_a \\) measured from each span's back structure (schematic; the weight span is measured along the wire between them).*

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
4. If it breaks one, the next round is stricter: the cases of both
   tensions checked (the smaller \\( C_k \\) of the two governs the
   clearance; the weight spans and swings are checked at both).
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

A structure is **pulled up** when its weight span ([Allowable spans and
string swing](#allowable-spans-and-string-swing)) is below 0: its wires
pull it upwards. With **Uplift** ticked (the default; `--no-uplift` turns
it off), no structure with a suspension string may have a weight span below
0 in the design condition or any case checked. Each condition's weight
span is computed as it is (decided 2026-12-13, below), so the condition
that pulls hardest is found, not assumed: normally the coldest case, the
highest tension without ice, whose larger parameter \\( H_k/w_k \\) pulls
the low points of the spans beside a structure in a hollow farther away.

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

## Allowable spans and string swing

**Decision (2026-12-13):** "Unless it's very critical go ahead with
recommendations" (the standing go-ahead of 2026-12-06) — part 1's question
(c) taken as recommended: the types' allowable wind and weight spans
checked in **every condition** of the run (the most unfavourable), not in
the design condition only; with them the **swing limits** of the types'
suspension strings, where given (roadmap O33 part 2).

**The weight span** is the structure checks' (Method 1, [Structure
usage](../user-guide/loads.md#structure-usage-capacity-checks)): the wire's vertical load at the
structure over its vertical load per metre \\( w_v \\). Take a wire of
horizontal tension \\( H \\) along the line under a load \\( w \\) per
metre of its length — \\( w_v \\) down, \\( w_h \\) across the line (the
wind). Its equilibrium, with \\( x \\) along the line,

\\[ H y'' = w_h \, s', \qquad H z'' = w_v \, s', \\]

gives \\( y' = (w_h/w_v)(z' - h/l) \\) between two points at the same
\\( y \\): the wire lies in the plane through its chord that holds its load,
swung by \\( \varphi \\) with \\( \cos\varphi = w_v/w \\). In that plane it is
a catenary of parameter \\( C' = H L'/(l\,w) \\) over a span
\\( L' = \sqrt{l^2 + h^2 \sin^2\varphi} \\) with a rise
\\( h \cos\varphi \\) (\\( l \\) the horizontal span, \\( h \\) the rise of
its far end), its low point at

\\[ u_0 = \frac{L'}{2} - C' \operatorname{asinh} \frac{h\cos\varphi}{2C' \sinh(L'/2C')} \\]

from the back structure. The vertical load at each end, over
\\( w_v \\), is then exact:

\\[ g_{back} = C' \sinh\frac{u_0}{C'} - \frac{H}{w_v}\frac{h \sin^2\varphi}{l}, \qquad g_{ahead} = C' \sinh\frac{L' - u_0}{C'} + \frac{H}{w_v}\frac{h \sin^2\varphi}{l}. \\]

They add up to the wire's length; in still air they are its lengths from
the ends to the low point. A structure's weight span is its back span's
\\( g_{ahead} \\) plus its span ahead's \\( g_{back} \\), in each condition
at its own \\( H_k \\), \\( w_{v,k} \\) and \\( w_{h,k} \\). Before this part
the design condition's weight span was taken as the horizontal distance
between the low points: a little shorter than the wire between them,
which is what loads the structure. *Exact* now, for one catenary between
the two lowest wire points (the strings' swing and the spans' own
tensions are the saved line's, [Several weather
cases](#several-weather-cases)).

**Checked in every condition**: the wind span (the same in each) against
the allowable one; the largest weight span against the allowable one and
the smallest against the type's own least weight span
(`min_weight_span`), and against 0 for uplift. The dynamic programme keeps,
for every state, its back span's part of the weight span in each condition
(\\( M \\) values, one per condition), so every structure's weight span in
every condition is exact for the chain it is reached by ([Dynamic
programming](#dynamic-programming)). The results give each structure's
largest and smallest weight span and their conditions.

**String swing.** A suspension string hangs where the loads at its wire
point balance. Across the line: the wire's wind on the wind span
\\( a \\), the pull of a line angle \\( \theta \\) of the two spans
\\( 2H\sin(\theta/2) \\) and half the string's own wind \\( pA/2 \\)
(pressure \\( p \\), its wind area \\( A \\)); down: the wire's vertical
load on the weight span \\( g \\) and half the string's weight
\\( G/2 \\) — as the line's solve loads a string (half its wind and weight
at its wire point):

\\[ \tan\psi = \frac{w_h a + 2H\sin(\theta/2) + pA/2}{w_v g + G/2}. \\]

A weight span below \\( -G/(2w_v) \\) gives a swing beyond 90° (the string
pushed up). Each string hanging alone at its wire point — not a strain
string, a post, or one of two strings to one clamp (a V-string does not
swing) — is checked against **its own swing limit**, else its
insulator's: the smaller of `max_swing` and `max_swing_across` (the swing
across the line is the whole swing here). A type whose suspension strings
give no limit is not checked, **said** in the notes (*type: n suspension
string(s) without a swing limit … not checked*).

**Conservative — the wind and the angle added.** The wind is taken from
the outside of a line angle, its push added to the angle's pull, and on
the whole wind span (at an angle the wind across the bisector is smaller
by \\( \cos(\theta/2) \\)). *Exact:* the wind's direction in the case.

**NOT ON THE SAFE SIDE — the swing along the line and the other wires'
strings.** *Left out:* the swing along the line, and the strings of wires
other than the spotted one. *Why it can be unsafe:* in the saved line the
spans' tensions differ, which swings a string along the line too (its
whole swing larger than across alone), and an earth wire's strings swing
by its own loads. *What makes it safe:* the saved line checked with the
[string checks](../user-guide/string-checks.md) and the strings' swing
limits. **Said** in the notes whenever a swing is checked (*NOT ON THE SAFE
SIDE: the strings' swing is checked across the line only …*).

**Said** in every run: the allowable spans and swings are checked in the
design condition and the cases chosen only (*the structures' allowable
wind and weight spans and their strings' swing limits are checked in the
design condition and in every case chosen …*): check the saved line's
structures in all its load cases.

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
   vegetation drops out this way, most of it as the points are read: where the
   requirement is kept with the wire straight over the target, it is kept
   aside of it too, so such a target is not held at all. The results count
   them.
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

## Pinned structures

**Decision (2026-12-13):** "Unless it's very critical go ahead with
recommendations" — roadmap O33's "required structures and positions": the
user pins stations (Spot structures' *Pinned structures*, `ohl spot --pin
STATION[:TYPE]`), each kept like an alignment point: a **required
station** ([The problem](#the-problem)) no span passes over, where only the
candidates of the pinned type (any of its priced extensions) may stand, or
any candidate that may turn the angle there. A pin at an alignment point
takes its angle. The dynamic programme is unchanged: the pinned station's
states hold only the candidates allowed there, and `evaluate` refuses a
placement without a structure at a pin or with another type there. The
proposal is then the least-cost placement **with** the pins — never cheaper
than the free one; the notes list the pins kept.

## What governed

**Decision (2026-12-13):** "Unless it's very critical go ahead with
recommendations" (the standing go-ahead of 2026-12-06) — roadmap O33's "a
report of what governed". After a run,
every structure and every span of the proposal is listed with **every limit
it was checked against** — the value, the limit and the condition the value
is the most unfavourable in — and the **share used** of each (1 at the
limit; the proposal kept never exceeds 1):

| Limit | Value | Share used |
|---|---|---|
| allowable wind span | the wind span (the same in every condition) | value / allowable |
| allowable weight span | the largest weight span over the conditions | value / allowable |
| least weight span | the smallest weight span | least / value |
| uplift (suspension structures, when checked) | the smallest weight span, against 0 | \\( 1 - w_{min} / a \\) |
| string swing | the largest swing across the line, for its limit | angle / limit |
| ground clearance | the span's smallest vertical clearance, in the condition of the largest sag | required / clearance |
| an obstacle | the rule's distance plus the margin the wire keeps above what the target requires, in the condition its rule's wire was taken in | distance / (distance + margin) |

For uplift the limit is 0, so the share is taken against the wind span
\\( a \\): on level ground a structure's weight span is its wind span
(share 0), at the point of being pulled up it is 0 (share 1). An obstacle's
condition is, of the conditions its rule applies to, the one of the largest
sag (the smallest catenary parameter), whose wire the span was checked
with ([Obstacles in plan](#obstacles-in-plan)).

The limit of the **largest share governs** the structure or the span — the
nearest to stopping a cheaper placement there. The shares compare limits of
different kinds by how much of each is used; they do not say which limit
the optimum would move first if it were relaxed (that would need a run per
limit). The values are those the run checked (the proposal's own spans'
tensions in every case): the report adds no check and leaves out none.

## Dynamic programming

The state is \\( (j, l, i) \\): a structure of candidate \\( l \\) at station \\( j \\) whose back span starts at station \\( i \\). Its value \\( V(j, l, i) \\) is the least cost of a chain of structures from the start to it:

\\[ V(j, l, i) = C_l + \min_{k,\,h} \left[ V(i, k, h) + C_{span} + p\,\ell(i,k \to j,l) \right] \\]

over the candidates \\( k \\) at \\( i \\) and the back stations \\( h \\) of \\( i \\), for feasible spans only, and where the structure \\( (i, k) \\) keeps its wind span \\( (s_i - s_h + s_j - s_i)/2 \\) and weight span. The answer is the least \\( V(N-1, l, i) \\) whose end structure keeps its own limits; the placement follows back from it.

Keeping the back station in the state makes every wind span exact. The weight span at \\( i \\) also needs the back span \\( h \to i \\)'s part of it in every condition, which depends on the candidate at \\( h \\): the state keeps those parts for its cheapest way in. A placement that is only feasible through a dearer structure at \\( h \\) (whose different height shifts the low point just enough) can therefore be missed. This is rare — extensions of one type move the low point little — and the tests compare the result with an exhaustive search on small hilly profiles.

**Simplification:** that low point. It costs only optimality: the placement found keeps every limit with the low points of its own structures; a cheaper one may exist. Exact: the candidate at the back station in the state too (\\( K \\) times the states).

## Cost

With \\( N \\) stations, \\( K \\) candidates and \\( R \\) stations within the longest span of each other:

- states: \\( N K R \\), memory \\( O(N K R M) \\) with \\( M \\) conditions (each state keeps its back span's part of the weight span in each);
- span checks: \\( N K^2 R \\), each walking the profile points of the span;
- transitions: \\( O(N K^2 R^2) \\).

A 5 km route at 20 m steps with four candidates takes about 0.15 s in a debug build; a 10 km route at 10 m steps with 6 candidates and spans up to 500 m is of the order of \\( 10^8 \\) transitions — seconds in a release build. Every state counts as one iteration of the run's budget (`ohl_core::budget`, by default 500 million states or 5 minutes, or cancelled by the user); a stopped run reports why and gives no placement.

### The time before Run

**Decision (2026-12-13):** "Unless it's very critical go ahead with
recommendations" (the standing go-ahead of 2026-12-06) — part 1's question
(d): "say the rounds' time before Run". Before a run, the problem is built
without its obstacles (the ground profile, the candidates, the stations)
and **counted** without solving: the stations within reach behind each
station are one range (the stations rise), so the states \( \sum_j K_j
R_j \) and the span checks \( \sum_j K_j \sum_{i} K_i \) follow from
running sums — exactly the run's (a test compares them). The time of a
round is then **sampled**: 1 000 states spread evenly along the route (or
as many as 30 ms allow), each with its whole work — every span from the
candidates at its previous station checked and, where a span passes, its
structure checked with **every** way into it. The run skips the ways that
cannot be cheaper, so the sample counts more work than the run does: the
time is rather over than under (1.2–1.45 times the run's round on a 5 km
test route and on the example, with and without weather cases and
obstacles). The sample is taken **without the obstacles** (reading a point
cloud takes longer than the estimate may): their own work per span is
left out of a first estimate, so with a dense point cloud it can be low —
a million targets along 5 km about double a round
([Checking a span against many targets](#checking-a-span-against-many-targets)) —
until a run with the same rule file corrects it. The
round's setup (stations, the obstacles' index) is added once.

A run without weather cases takes one round; with them, up to
\( 4 \) ([Several weather cases](#several-weather-cases)): the time is
said per round and at most. After a run, its rounds' time over the sample
corrects the next estimate (with the same obstacle rule file: the obstacles
add their own work per span). The point cloud's reading is said from the
last run with the same rule file and cloud, else measured on the first.
During a run each round counts its states done per station (atomic
counters, read by the window: the run computes the same with or without
them).

## Validation

- Time before Run: the states counted before the run are the run's and its span checks those counted by hand, the stations within reach the run's on a route with an angle point, a forbidden zone and a least span, one and two conditions (`the_size_is_what_the_run_computes`); on the example's route with a cold case the progress ends at the rounds taken and every round at the size's states (`the_rounds_are_said_as_they_go`); the window says the size and the sampled time before Run, and after a run both corrected by it and its time (`spot_structures_say_the_time_before_run`).
- What governed: on level ground with the tangents' allowable wind span 400 m and the clearance allowing 400 m spans, every inner structure uses its wind span whole (share 1, governing), its weight span (the wire between the low points, \\( 2C \sinh(L/2C) \\) = 401.36 m) of 500 m, every span the ground (required over the clearance kept); with uplift, level ground uses about none of it (`the_report_says_what_governed`). On the example's route with the coded road, a span is governed by the road's rule, every share at most 1, and the CSV report has one whole row per structure and span, the summary and every note (`coded_survey_objects_are_kept_by_the_spans`); with three weather cases, every span's ground in the hot case (`several_weather_cases_on_the_synthetic_route`).
- Pinned structures: a pinned station with a type gets that type, a placement without it or with another type is refused, two pins at one station are refused (`pinned_structures_are_kept`); on the example's route a pin with a type between the alignment points and one at the alignment point (keeping its angle), a pin outside the route and one of a type that is no candidate refused with their stations (`pins_on_the_synthetic_route`).
- Exhaustive search: on six rough profiles (seven inner stations, three candidates with wind, weight and uplift limits), every placement is evaluated and the least cost compared with the dynamic programme's (`ohl-spotting` tests).
- Level ground (`benchmarks/spotting/flat.toml`, reference by hand in `reference_spotting.py`): the longest span keeping the clearance is \\( L_{max} = 2C \operatorname{acosh}(1 + (h - c)/C) \\), the optimum is the fewest spans of the longest grid length.
- A hill under a span: the optimum takes a taller extension (or, without one, an extra structure).
- Several conditions: a case that sags more gives the placement of the design condition with its parameter, and is named as governing; one that sags less changes nothing (`the_case_of_the_largest_sag_governs_the_clearance`). Exhaustive search as above with a case of more sag and an uplift case (`matches_exhaustive_search_with_cases_and_uplift`).
- Uplift: a suspension structure in a hollow between two hills, pulled up in a cold case, is refused by `evaluate` and not placed by the dynamic programme (`uplift_keeps_suspension_structures_out_of_hollows`).
- Weight spans: in still air the parts are the arc lengths to the low point of the catenary the sag-tension crate solves, and they add up to the wire's length; with wind they match the wire integrated as a space curve (shooting on its end slopes) within 0.05 m (`spans::tests`). A hilltop structure within its type's 2 000 m in the design condition (1 605 m) but not in a tight cold case (2 404 m) is refused and not placed (`allowable_weight_spans_are_kept_in_every_condition`).
- String swing: the plain pendulum by hand, with a line angle's pull, and beyond 90° when pushed up (`spans::tests::swing_of_a_string`); a suspension structure in a hollow swinging beyond 45° in a wind case is refused and not placed, on level ground the same wind gives the pendulum's angle (`string_swing_limits_are_kept_in_the_wind`); exhaustive search with a wind case and swing limits (`matches_exhaustive_search_with_cases_and_uplift`); the example's main route with swing limits on its suspension type in a wind case (`string_swings_from_the_types_on_the_synthetic_route`).
- The example's main route with an iced, a cold and a 120 °C case and uplift: the proposal kept with its own spans' tensions (checked again), the hot case governing the clearance and the cold one the uplift, and the saved line solved in the ice and at 120 °C within 1.5 m of the clearance over the surface (its wires run 6 m aside of the centreline) (`several_weather_cases_on_the_synthetic_route`).
