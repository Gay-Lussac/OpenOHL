# Distance between conductors

*Built, in active development (not approved yet).* The two windows
**Distance between conductors…** (in the span) and **Distance between
conductors under unequal wind…** of OHL-Design, run with a check plugin
that gives the required distance z (`crates/ohl-clearance`:
`phase_distance`, `unequal_wind`). How to use them:
[Distance between conductors](../user-guide/distance-between-conductors.md).
The core's code: [Distance between conductors: the core's
part](../development/phase-distance-check.md). Labels as in the
[conventions](conventions.md#conservative-assumptions-and-simplifications).

OpenOHL measures; the plugin gives z from its rule and its values. This
page covers the measuring only. No distance is built in.

## Sources

- EN 50341-1:2001, 5.4.3 and Table 5.4.3 (p. 84): the minimum clearances
  *within the span*, phase to phase \\( D_{pp} \\) and phase to earth wire
  \\( D_{el} \\), in still air at the maximum conductor temperature and
  with ice, reduced by \\( k_1 \\) under wind other than the extreme
  wind, \\( D_{50Hz} \\) under the extreme wind. Its NOTE: for lines with
  similar conductors (same cross-section, material, construction and
  sag) there are approximation methods to find the clearance required
  within the span **in still air** so that it is not infringed in windy
  conditions; the methods are left to the national annexes or the
  project specification. Such a method makes the required distance
  depend on where one looks along the span (the local sag, the string
  length, the angle of the line joining the conductors) — hence the
  quantities measured below.
- EN 50341-1:2001, 5.4.2.2.3 (p. 83): the wind cases for the
  clearances.
- ESTI 240 (explanations of the Swiss LeV), Art. 33 (p. 10), on the
  LeV's Annex 6, para. 2.2, *distances between the conductors in the
  span*: the deflection under wind differing by up to 40 % means one
  conductor at the full wind and the other at 100 … 60 % of it; the
  critical approach may come at a reduced wind, again with up to 40 %
  difference (its example: 300 N/m² and 300 … 180 N/m²). Conductors of
  different diameter-to-weight ratios are named as critical. Hence the
  check under unequal wind and its two settings, the wind step and the
  share.

## Stations and the distance d

On the first conductor of a pair, \\( n = \lceil L / \Delta s \rceil \\)
equal pieces of its 3D length \\( L \\) (the window's **Stations every**,
\\( \Delta s \\) = 0.1 m by default, 0.1–50 m): stations \\( P_i \\) at
most \\( \Delta s \\) apart, both ends included. At each, the closest
point \\( Q_i \\) of the other conductor, searched continuously along its
polyline (not at its stations):

\\[ d_i = |P_i Q_i| - e_1 - e_2 , \\]

\\( e_1, e_2 \\) the bounds of how far each catenary lies off its
polyline (its largest sagitta). The same is done from the second
conductor against the first. A bundle is measured subconductor by
subconductor, to the nearest subconductor of the other conductor.

**Conservative:** \\( d_i \\) is between the **axes** less both bounds,
so never above the true distance between the axes at \\( P_i \\). The
codes cited define the distance between the conductors as between the
axes; a code meaning the surfaces needs its plugin to add the two radii
to z.

**NOT ON THE SAFE SIDE (a simplification) — the stations.** What is left
out: the places between two stations. Why it can be unsafe: the distance
from a point moving along the first conductor to the other conductor,
\\( d(s) \\), changes by at most the length moved
(\\( |d(s) - d(s')| \le |s - s'| \\)), so the true minimum lies at most
\\( \Delta s / 2 \\) below the smallest \\( d_i \\) — 0.05 m with the
default — and the margin d − z can be that much smaller than reported;
z itself (from the sag and string length, below) is the plugin's and is
taken at the stations only. What makes it safe: a finer \\( \Delta s \\)
(the bound halves with it), or a plugin adding \\( \Delta s / 2 \\) to
z. Said in the window under *4 Model*.

## The angle β

\\( \beta \\) is the angle of \\( \overrightarrow{PQ} \\) from the
vertical, measured in the vertical plane through \\( P \\) and \\( Q \\):
\\( \beta = 0 \\) for one conductor straight above the other,
90° side by side. **Simplification:** the plane through \\( P \\) and
\\( Q \\), not a cut square to the span: at a large line angle a square
cut would compare points far apart along the other conductor.

## The local sag f

At \\( P \\) and at \\( Q \\), each conductor's **local sag** \\( f \\): the
vertical distance from its chord (the straight line between its two
clamps) down to the conductor there. It is 0 at the clamps and largest
near mid-span. A station within 2 m of a clamp is marked *at a clamp
(f ≈ 0)*. With **phase spacers** joining the two conductors, each
spacer is also taken as an attachment point: each conductor's largest
sag below the chord of each stretch between spacer clamps (the span's
clamps included) is given to the plugin besides \\( f \\), which stays
below the span's chord. **A model, not a measure:** whether a code's
rule means the sag below the chord at that place is the plugin's to
say.

## The string length l_k

Each conductor's \\( l_k \\) at its point: the height that lets it swing
across the line, taken at each end of its span and linear along the span
between them:

\\[ l_k(s) = l_{k,a} + \frac{s}{L}\,(l_{k,b} - l_{k,a}) . \\]

At an end (decided 2026-12-18) the wind swings the conductor across the
line, so what counts is the height below which it is free to move across.
It is found from the conductor's clamp up through the strings holding
it, each piece adding its length:

- a suspension string alone: its length (it may swing across about its
  top);
- two strings or more to one point: seen along the line, their legs'
  angles from the vertical. Opening by **10° or more** (a V across the
  line, the usual V): the point is held across, and nothing above it
  counts (0 from there). Opening by less (a V along the line, legs ahead
  and behind): the V swings across as one piece about the line through
  its tops, and its height seen along the line counts (its longest leg's
  length seen so);
- a tension string runs along the line: it adds nothing of its own, and
  what holds its other end is followed. Two tension strings hanging from
  a suspension piece (a TAK) so take that piece: an I-string's length, a
  V along the line's height, 0 on a V across; pieces in a row are added;
- a post insulator or a wire clamped straight to the structure: 0.

At a section's first or last point the strings holding the conductor
count as tension strings, whatever they are marked: a section ends where
tension strings hold it (an import may mark none). A TAK there still
counts its suspension piece. This is the value at a dead end, not a
conservative one: in the approximation methods a longer \\( l_k \\) lets
the conductor swing more and asks for a larger distance, so 0 is right
only where the conductor is held across. The 10° bound between a V along
and across is a choice of the model: below it the legs give the point
little hold across, and taking its height is on the safe side (a larger
\\( l_k \\)). **A model, not a measure:** linear between the ends; whether
a code's rule takes it so is the plugin's to say.

## Under unequal wind: the levels and the share

One weather case gives the wind \\( P \\) (its temperature and ice
kept). The line is solved at the **levels**

\\[ p \in \{0, \Delta p, 2\Delta p, \dots, P\} \cup
\{\, \alpha\,k\,\Delta p,\ \alpha P \,\} , \\]

\\( \Delta p \\) the window's **Wind step** (50 Pa by default, 1–1000 Pa),
\\( \alpha \\) its **Other conductor's wind from** (60 % by default,
0–100 %); still air once, every other level from each side. For each
pair, every combination of one conductor at a level \\( p \\) and the
other at a level in \\( [\alpha p, p] \\), both ways round, the wind on
both from the same side (still air with either), is measured: the
shortest distance between the two polylines' axes, segment against
segment, less both bounds.

**Exact** at the levels measured. **Conservative:** the bounds, as in
the span.

**NOT ON THE SAFE SIDE (a simplification) — the levels.** What is left
out: winds between two levels. Why it can be unsafe: the closest
approach may come at a pressure between two steps. Since the share of
every step is a level, the largest difference of wind at each step
(where the approach usually is closest) is always measured. What makes
it safe: a smaller step. Said in the window under *4 Model*.

**NOT CHECKED** — pairs not hanging between the same two structures
unless **Nearby spans** is ticked, and then only where they come within
its distance (20 m by default, 1–200 m): keep that distance above the
largest z. Said in the window while *Nearby spans* is off.
