# Lightning shielding

*Built, in active development (not approved yet).* The lightning
shielding check: Checks › Electrical › Lightning
shielding… in OHL-Design and `ohl lightning` (`crates/ohl-electrical`:
`lightning`; the rules in `crates/ohl-clearance`: `lightning`). How to
use it, setting by setting: the user guide's
[Lightning shielding](../user-guide/lightning-shielding.md) and
[Lightning shielding rules](../user-guide/terrain.md#lightning-shielding-rules-lightning_rule).

It answers one question per phase and span: do the shielding wires keep
a lightning stroke off this phase? Two methods are offered, chosen per
rule: a **fixed shielding angle** and the **rolling sphere** of the
electrogeometric model. Both look at the wires as solved in a weather
case, in cross-sections along every span.

## Cross-sections

![A span in plan divided into equal steps, a cross-section square to the span at each structure and at the middle of each step](../images/theory/lightning-cuts.svg)

Each span is cut by vertical planes **square to its chord** (the
straight line between its two structures in plan), at the **middle of
each of n equal steps**, n = ⌈span length / step⌉, the step being the
rule's (5 m by default), and **at each of its two structures** (decided 2026-11-15: "yes if fast else only as today" — kept, as it measured 2.5 %
more computing time on the example). In each cut:

- the **wires** where they cross it, as solved in the rule's weather
  case and each section's calculation — the shielding
  wires may hang in weather cases of their own (`shield_cases`: e.g. the
  phases hot from their load current, the earth wires at the air
  temperature), and the phases and the shielding wires may each be
  solved by a calculation of the rule's (`calculation`,
  `shield_calculation`: e.g. the phases at their largest sag, the earth
  wires as strung) — (a bundle by its centre and its outer radius: the spacing's
  circle plus a subconductor's radius);
- the **ground** across it, sampled every 1 m from the terrain of the
  checks (no terrain: straight between the structures' feet and level
  across, said in the notes);
- which wires are **phases** the rule protects (sections with an
  electrical system; the rule's wire types, systems and circuits narrow
  them) and which are **shielding wires** (by default every earthed wire,
  a section without a system; or the wire types the rule names).

Each cut stands for half the way to its neighbours: a cut in the span
for its step, a cut at a structure for the quarter step next to it. The
length exposed of a phase in a span is the sum of the lengths the cuts
where it is exposed stand for.

![A span seen from the side, cross-sections at each structure and at the middle of each step; the phase exposed at the first structure and the three cuts next to it: the length exposed is three steps](../images/theory/lightning-exposed-length.svg)

At a structure the plane passes through the structure's place; a wire's
clamp may lie a little off it (a suspension string swung along the line
by unequal spans, a short strain string): such a wire is taken at its
clamp — its end nearest the plane — when that lies within half a step of
the plane along the span (`cross_section::cross_section_at_structure`).
The first cut inside the span is half a step in, so no wire is taken at a
place another cut stands for.

**A phase whose string reaches further into the span** — a strain string
longer than half a step — meets neither the cut at the structure nor, it
may be, the first cuts inside the span. Since 2027-01-01 it has a **cut at
its clamp**, the plane square to the span through it, the shielding wires
taken as at a structure (clamps within 0.1 m of each other along the span
share the cut farthest into it). Before, it was left out up to there with a
note in grey, a phase exposed there only was said covered, and one on a
span too short for any cut to meet it had no row. Two rules make no result
better by this cut — **conservative**:

- where it finds the phase covered it counts for the margin only. For the
  length exposed the next cut's verdict goes on to the structure, as before;
- \\( r_{\max} \\) is the larger of two: at the deepest of the clamps' cuts
  and at the deepest of the others.

Why not at its clamp's place in the cut at the structure: there the
shielding wire, whose own fittings reach into the span too, can be missing,
and phases well covered come out exposed.

On the shielded example (`examples/lightning`) with a 10 m step and a
striking distance of 24.6 m, phase S4 of span T4–T5 is covered in every other
cut and exposed at its clamp at T5, where a sphere of up to 25.2 m reaches it
(a test): said covered before.

**Limitation (not on the safe side): the phase is looked at in the cuts
only.** An exposure shorter than a step, between two cuts away from the
structures, can be missed, and a phase exposed nowhere else is then said
covered. Every result says so (*NOT ON THE SAFE SIDE: the phases are
looked at in the cross-sections only …*, since 2026-11-15). A smaller
step finds it, at a time in proportion to the number of cuts. Exact: the
exposed intervals along the wire, found between the cuts where the depth
changes sign. Next to the structures, where the phases hang highest and
an exposure is likeliest, the cut at each structure looks at the phase
there (since 2026-11-15; before, an exposure within half a step of a
structure could be missed too), or the one at its clamp. A shielding wire
that does not reach a cut is left out of it, said once in the notes:
**conservative** (the phase is checked without it there).

Why square to the span and not on the alignment (as the field cuts
are): a phase is shielded by the wires of its own span, so each span is
checked in its own plane, also at angle structures (decided
2026-10-31).

## Fixed shielding angle

![Two shielding wires, the outer angle away from the other wire, the inner one towards it; phases inside covered, one outside exposed](../images/theory/lightning-angle.svg)

From each shielding wire above a phase, the line to the phase leans from
the vertical by the angle

\\[ \theta = \arctan \frac{|s_P - s_S| + r_P}{z_S - z_P - r_P} \\]

with \\( (s, z) \\) across and up in the cut and \\( r_P \\) the
phase's outer radius: measured to the far side of the bundle, which
makes \\( \theta \\) larger — **conservative**. The phase is covered
when, for some shielding wire, \\( \theta \\) is at most the rule's
angle: the **inner** angle when the phase lies **between** that wire
and another shielding wire across the cut (the other wire on the
phase's side, at least as far across as the phase), the **outer** angle
otherwise. A phase with no shielding wire above it needs 90° and is
exposed.

Until 2026-11-15 the inner angle was taken whenever another shielding
wire lay on the phase's side of the wire, however far: a phase *outside*
the outer shielding wire, beyond its outer line, could be said covered
by the inner angle of the wire farther away — not on the safe side, and
unlike the covered zone drawn (whose inner lines end where they meet).
Corrected to the classical reading, the inner angle between the
shielding wires only (decision log, 2026-11-15).

The margin is the largest angle the phase needs along the span,
compared with the rule's.

The fixed angle is a long-standing design rule rather than a model of
the stroke. No first publication of it could be verified, so none is
cited. It ignores the ground and the height of the line: for tall
structures it is known to cover less than it appears to, which is why
the rolling sphere is offered beside it.

## Rolling sphere (electrogeometric model)

![A shielding wire and a phase over the ground; the sphere resting on the ground and touching the wire reaches the phase](../images/theory/lightning-sphere.svg)

The **electrogeometric model** takes a stroke to end on the first
object its downward leader comes within the **striking distance** \\(
r \\) of, \\( r \\) growing with the stroke's peak current \\( I \\)
(Young, Clayton and Hileman 1963; Armstrong and Whitehead 1968; Brown
and Whitehead 1969). The **rolling sphere** is its geometric form: a
sphere of radius \\( r \\) rolled over the protecting objects and the
ground must not touch what they protect (Lee 1978).

In each cut the program decides it exactly, without sampling sphere
positions:

1. The **free region** is the set of sphere centres at least \\( r \\)
   from the axis of every shielding wire and at least \\( \beta r \\)
   from the ground (\\( \beta \\): the rule's ground factor, 1 by
   default), and above it. **Conservative:** every such centre counts,
   also one in a pocket enclosed by the shielding wires' circles and
   the ground that a sphere coming down from above could not reach (a
   stroke would end on a shielding wire first); exact: the part of the
   region connected to the sky.
2. The phase is **exposed** when a free centre lies within \\( r + r_P
   \\) of the phase's centre (the sphere touches its surface).

For a ground profile \\( g(x) \\) the points within \\( \beta r \\) of
it, or below it, are exactly those below

\\[ h(s) = \max_{|x - s| \le \beta r} \left[ g(x) + \sqrt{(\beta r)^2 - (x - s)^2} \right] \\]

(the terrain being a graph); \\( h \\) is tabulated every 0.25 m from
the 1 m ground profile, its segments' offset lines and its points'
arcs, joined by chords — below the arcs, so the free region is taken
slightly larger: **conservative**. The free point nearest the phase is
then the phase itself, a foot of the perpendicular from it on a
shielding wire's circle or on \\( h \\), or a corner where two of these
meet; the program tries exactly these points and keeps the nearest that
is free. The depth \\( r + r_P - d_{\min} \\) is how far the sphere
reaches into the phase (above 0: exposed).

Choices, and whether each is conservative:

- The shielding wires are taken by their **axis** (the sphere may in
  truth come nearer by their radius): the free region larger —
  **conservative**.
- The phases by their **surface**: **conservative**.
- The **other phases do not shield** a phase (a stroke to any phase is a
  shielding failure); the structures do not either: **conservative**.
- The ground of the checks is used as it is: trees and buildings that
  would intercept strokes are not counted — **conservative** for the
  line.
- No terrain loaded: the ground straight between the structures' feet
  and level across — **not conservative** where the real ground falls
  away across the line (the sphere comes in lower), said in the
  notes and the window (*NOT ON THE SAFE SIDE: no terrain for the
  checks …*). The same at every place beyond the edge of a terrain that
  does not reach as far as the sphere touches the ground, counted and said
  since 2026-12-24. An invented example (earth wire 10 m above the phase,
  the ground falling 0.6 m per metre to both sides, \\( r = 45 \\) m): with
  the terrain 200 m to each side 520 m of the phase are exposed, with the
  same terrain cut at 30 m none.

### Striking distance

The rule gives \\( r \\) either directly (m) or from a stroke current
\\( I \\) (kA) by

\\[ r = A\, I^{\,b} \\]

with \\( A = 10 \\) m and \\( b = 0.65 \\) by default, the form proposed
by Love (1973) and used since in many shielding studies; \\( A \\) and
\\( b \\) are editable, as other forms are in use. The ground's
striking distance is \\( \beta r \\). Which current to take (the
shielding failure current a line is designed to stop, from the
insulation's strength and the surge impedance) is the design code's or
the user's: **no value is built in**.

### Margin: r_max

For each phase and span the program also finds \\( r_{\max} \\), the
largest striking distance at which the phase is still exposed at its
most exposed place (the deepest reach at the rule's \\( r \\)):
searched from 2 m to 150 m, downwards by 10 % until the phase is
exposed, then by halving to 1 cm. Above \\( r_{\max} \\) every sphere
is kept off the phase there; for a rule given by a current, the current
of \\( r_{\max} \\) by the same form is given too — the largest stroke
current that can still reach the phase. The rule's \\( r \\) above \\(
r_{\max} \\): covered there. Exposure is taken to exist below \\(
r_{\max} \\) and not above, the shape the electrogeometric model gives
over level or evenly sloping ground; \\( r_{\max} \\) is found at one
place per phase and span (not the largest over every cut), said in the
results.

## Drawings

In OHL-Design a row of the results draws its cut at its worst place:
the ground, the shielding wires, the phases (red exposed, green
covered), the covered zone's boundary (dashed: the angles' lines, or
the lowest reach of spheres resting on the free region's boundary) and
the centres of spheres resting on two objects. The 3D view's layer
*Lightning shielding* draws the exposed parts of the phases in red and
the covered zone's boundary stitched between the cuts of each span,
translucent. Both are for the eye: the verdict and the lengths come
from the exact test above. Only the cuts of the **last rule × case pair
checked** are kept (the cuts of every pair would take some tens of
megabytes on a long line); a row of another pair draws that pair's cut
of its span, and the window says so above the drawing (since
2026-11-15; before, only with several rules, not with several cases).

## Validation

- `electrical-060` to `electrical-065` (`benchmarks/electrical/lightning.toml`,
  [validation](../validation/textbook.md#lightning-shielding-benchmarkselectricallightningtoml)):
  \\( r_{\max} \\) of a phase beside one shielding wire over level
  ground (\\( \beta = 1 \\) and 0.8, a bundle, two shielding wires)
  against the classical construction — the sphere resting on the
  ground and touching both — computed on its own by
  `reference_lightning.py`, within 2 cm; the shielding angle needed,
  exact.
- Crate tests: the exact depth against a brute force over a 5 cm grid
  of sphere centres on sloping ground with two shielding wires; the
  ground envelope of level ground; \\( r_{\max} \\) as the edge of
  exposure.
- Not yet compared with another program or a published line's
  shielding failure study.

## Sources

The methods' original publications. The details of the first four
were checked against several reference lists; the 1973 thesis could not
be read here, so its form of the striking distance is cited as the
later literature attributes it.

- F. S. Young, J. M. Clayton, A. R. Hileman, "Shielding of transmission
  lines", *IEEE Transactions on Power Apparatus and Systems*, vol. S82,
  pp. 132–154, 1963.
- H. R. Armstrong, E. R. Whitehead, "Field and analytical studies of
  transmission line shielding", *IEEE Transactions on Power Apparatus
  and Systems*, vol. PAS-87, no. 1, pp. 270–281, 1968,
  doi:10.1109/TPAS.1968.291999.
- G. W. Brown, E. R. Whitehead, "Field and analytical studies of
  transmission line shielding: Part II", *IEEE Transactions on Power
  Apparatus and Systems*, vol. PAS-88, no. 5, pp. 617–626, 1969.
- R. H. Lee, "Protection zone for buildings against lightning strokes
  using transmission line protection practice", *IEEE Transactions on
  Industry Applications*, vol. IA-14, no. 6, pp. 465–470, 1978,
  doi:10.1109/TIA.1978.4503576.
- E. R. Love, *Improvements on lightning stroke modeling and
  applications to the design of EHV and UHV transmission lines*, M.S.
  thesis, University of Colorado, 1973.
