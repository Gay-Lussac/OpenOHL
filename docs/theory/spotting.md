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

**One condition only.** The spotting keeps the clearance in the design
condition and in no other weather case. **Said** in every spotted route's
notes (*the ground clearance is kept in this one design condition only:
check the saved line in all its weather cases (Vertical clearances)*); the
[vertical clearances](../user-guide/vertical-clearances.md) of the saved
line in all its weather cases are the clearance of the line.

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

**NOT ON THE SAFE SIDE** when the design condition is not the condition of
the **largest sag**. *Left out:* every other weather case — the spotting
keeps the clearance in this one condition only. *Why it can be unsafe:* a
hotter or an iced case sags more than the design condition given, and the
ground clearance found is then larger than the line has. *What makes it
safe:* the design condition of the largest sag — the hot case at the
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
