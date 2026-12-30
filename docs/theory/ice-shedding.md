# Ice shedding: the conductor jump

*Built 2026-11-02, in active development (not approved yet); roadmap
O13.* When the ice falls off a span at once, the wire loses weight
suddenly, jumps upwards past its bare position and may come close to
the wire above it (phase to phase, phase to earth wire). Checks › Ice
shedding… in OHL-Design and `ohl ice-shedding` (`crates/ohl-clearance`:
`ice_shedding`). How to use it, the window setting by
setting: [Ice shedding](../user-guide/ice-shedding.md).

Two methods: the **simplified** one, the default, which this page
describes first, and the wire **[followed over time](#followed-over-time)**
(2026-12-27), which a rule asks for with its **Method**.

## The jump

![A span from the side: the wire above iced; the lower wire iced, bare at rest and jumped; the static rise Δ, the jump k Δ and the clearance c](../images/theory/ice-jump.svg)

*The jumped wire: its iced position raised by k times the static rise (schematic).*

At each point \\( x \\) of the span (each point of the solved iced
polyline) the **static rise** \\( \Delta(x) \\) is the bare wire's position
at rest less the iced wire's. The jumped position is

\\[ p_{\text{jump}}(x) = p_{\text{iced}}(x) + k\,\Delta(x) \\]

with \\( k \\) the rule's **rebound factor**: \\( k = 1 \\) is the bare
wire at rest, \\( k > 1 \\) its overshoot. The jump reported is the
largest \\( k\,\Delta \\) over the span.

**The default factor: 2.25 with one span shedding alone** ([where it comes
from](#the-default-factor-with-one-span-alone)), **2 with every span**. When a load is removed at once from one mass on
an undamped linear spring, it swings about its new rest position with the
amplitude of the change: its farthest point is twice the static
displacement. **For a wire, 2 is a starting value: not a published factor,
and not an upper bound** ([why, and by how much](#the-factor-2-is-no-upper-bound)). A rule may give its
own `factor`; a published one must be read with its own definition
(what it multiplies — here the static rise between the iced and the
bare position at rest, both with the same supports) before it is typed
in. The repository's examples use the default. Every result of a rule using
it says so in its notes (*rebound factor 2.25 (the value used when a rule gives
none) …*), and one with a smaller factor of its own and one span
shedding says that it is smaller.

### The default factor with one span alone

**Decision (2026-12-30):** "Then apply the 2.25". Until then the factor was
2 here too. **2.25 is our own value, not a published one**: no source with a
factor for this rise was found. It is chosen from the [trials
below](#the-factor-2-is-no-upper-bound), 201 spans shedding alone on 136 invented lines:

| Factor | Trials that jump higher than it shows | Shown too high, median | Shown too high, nine in ten below |
|---|---|---|---|
| 2 | 19, by 0.18 m at most | 0.63 m (8 %) | 4.2 m |
| 2.1 | none (the largest needs 2.10) | 1.03 m (13 %) | 5.6 m |
| **2.25** | none, 7 % in hand | 1.66 m (21 %) | 7.7 m |

**Conservative assumption**, on purpose: the jump is mostly shown too high, most on
long slack spans, where the tension held already overstates the rise. A pair
refused there can be [followed over time](#followed-over-time) before anything is
changed on the line. It is **not proven** to be the most: other wires, longer spans and
structures that give way were not tried, and nothing was compared with a
measurement. With every span shedding the default stays 2: no factor of this size
covers it, and the results say so.

### The factor 2 is no upper bound

**Corrected 2026-12-27:** until then this page, the window and the results
called 2 "an upper bound from mechanics". It is one for a single mass on a
linear spring. A span differs in two ways, and both can take it higher:

- **It swings in several modes at once.** Undamped, each mode swings
  between its start and twice its own static share. At mid-span some of
  these shares point down; such a mode may be back at its start while the
  others are at their top, and the sum then passes twice the static rise.
- **It is no linear spring.** Its tension falls as it rises, so it is held
  back less above its rest position than it was pulled up below it, and it
  goes farther above than it hung below.

**Trials, not a validation.** To see how much it is, the jump was
[followed over time](#followed-over-time) by the program for 136 invented
lines (2026-12-29; the figures here until then came from a coarser first
calculation). 48 of them have five equal level spans: 150 to 500 m, bare tension
12 to 40 kN, ice 5 to 60 N/m. The other 88 vary the number of spans (1 to 8),
the slope (10 and 25 %), the line angle, the strings, the wind, a bundle of two,
and six have **unequal spans**, the longest three times the shortest (up to
750 m). One wire of about 1.6 kg/m, **no damping** (so on the high side for a
real wire). Each line with a span shedding alone (the middle one, on the first
48 also an end one, on the unequal ones each) and with every span at once.

*Over the rise at rest* is the jump over the rise the wire has at rest after that
drop, the same measure for both. *Over the rule's rise* is the jump over the rise
the rule multiplies: the factor it would have needed.

| What sheds, and how the rule counts it | spans looked at | jump over the rise at rest: median, largest | jump over the rule's rise: median, largest | above 2 times the rule's rise | higher than the factor 2 shows, at most |
|---|---|---|---|---|---|
| one span alone, `one` | 201 | 2.02, 2.34 | 1.86, **2.10** | 19 | 0.18 m |
| every span, `all`, equal spans | 573 | 2.71, 4.23 | 2.70, **4.09** | 567 | 9.5 m |
| every span, `all`, unequal spans | 30 | 3.50, **15.2** | 3.58, **16.7** | 28 | 6.5 m |
| every span, counted with `one`, equal spans | 573 | as above | 0.91, 2.02 | 2 | 0.03 m |
| every span, counted with `one`, unequal spans | 30 | as above | 1.24, **3.90** | 11 | 3.5 m |

(`one` takes the rise with the tension held, `all` the rise at rest with
every span bare.) A short span beside long ones hardly rises at rest when all of
them shed: the long ones let go of the tension. While they jump they throw it up
all the same. With the longest span three times the shortest, 11 of 30 spans
came higher with every span shedding than when they shed alone.

A second calculation, written apart — a shallow cable between fixed ends in ten
sine modes, every span shedding, undamped — gave 2.3 to 3.7 times the rise at
rest in six cases.

**What the trials do not show.** Six of the 338 calculations gave no result: the jump
still changed by 2.6 to 3.9 % with shorter bars, where 2.5 % is allowed. All six are
at 12 kN with 30 or 60 N/m of ice, five of them with every span shedding. They are not in
the table, and a coarser calculation puts three of them at 2.6 to 4.6 times the
rise at rest. Not tried: other wires, longer spans, sections less or more
unequal than these six, ice falling piece by piece, structures that give way.
Nothing here is compared with a measurement.

**NOT ON THE SAFE SIDE with every span shedding** (`all`), said in the results.
*What is left out:* the modes and the stiffening above, and the long spans that
throw up a short one. *Why it can be unsafe:* the jump can be well above the
factor times the rise at rest, so the clearance after it is smaller than the one
shown; with unequal spans no factor of this size covers it, one of your own
neither. *What makes it safer:* the wire [followed over time](#followed-over-time).

**NOT ON THE SAFE SIDE with one span shedding alone where the spans of a section
are unequal**, said in the results with the sections, whatever the factor.
*What is left out:* every span shedding at once. *Why it can be unsafe:* a short
span is then thrown up higher than when it sheds alone, in the trials 3.5 m higher
than the factor 2 shows, 3.05 m higher than 2.25 shows. *What makes it safer:* the wire followed over time, which
calculates every span at once too. **Conservative assumption:** spans are called
unequal from 1 % of difference on. From which difference on it matters was not tried.

**NOT ON THE SAFE SIDE (small) with one span shedding**, said in the
results: the rise with the tension held, larger than the one at rest, makes
up for nearly all of it, but not provably for all: 2.10 in the trials, which
the default 2.25 covers (since 2026-12-30). A smaller factor in a rule is named. A
factor of your own, with its source, or a margin on the distance makes it
safe.

**Corrected 2026-12-29:** until then this page and the results named one span
alone as the safer way when every span sheds. Its trials had equal spans only.

### Sources

No ice-shedding method with its coefficients was found in the reference
documents at hand for this work (CIGRE TB 324, *Sag-tension calculation
methods for overhead lines*, 2007, which covers the static sag-tension
states used here but not the jump; the Swiss ESTI directives 235 and
240, whose ice-throw clause concerns wind turbines). The factor is
therefore the user's. Published studies of the jump, which give factors
or methods to derive them, are among others:

- V. T. Morgan and D. A. Swift, "Jump height of overhead-line conductors
  after the sudden release of ice loads", *Proceedings of the IEE*, 1964
  — measurements and a method for the jump height after the ice is
  released;
- L. E. Kollár and M. Farzaneh, studies of the dynamic response of
  conductors to ice shedding (IEEE Transactions on Power Delivery and
  related journals, from 2007) — numerical (finite-element, time-domain)
  analyses, the basis of a dynamic method.

They are named here so the user can look them up; their numbers are not
reproduced and were not checked against the documents (not in the local
reference set).

## The static rise

The rule says which spans shed (`shedding`):

**One span alone** (`one`, the default). The span sheds, its neighbours
keep their ice. Its horizontal tension is taken as **held** at its iced
value \\( H \\): the neighbouring iced spans hold it through the
suspension strings, which swing towards them. The iced span is fitted
with a catenary through its end points (horizontal length \\( l \\),
height difference \\( h \\)) of parameter \\( c_i \\) having its solved
sag; the bare wire hangs on the catenary of parameter

\\[ c_b = c_i \, \frac{w_i}{w_b} \\]

\\( w_i \\) and \\( w_b \\) the wire's vertical load per metre iced (in
the iced case) and bare (in the bare case), each with the span's
[local ice](wirefe.md#local-ice-and-local-conditions) (corrected
2026-12-22: before, \\( w_i \\) had the case's ice as written and the rise
came out too small with a factor above 1, **not on the safe side**). With the catenary's
deflection below its chord

\\[ \delta(x) = \frac{h\,x}{l} - c\left[\cosh\frac{x-m}{c} - \cosh\frac{m}{c}\right],
\qquad m = \frac{l}{2} - c\,\operatorname{asinh}\frac{h}{2c\,\sinh(l/2c)} \\]

the rise is vertical, \\( \Delta(x) = \delta_{c_i}(x) - \delta_{c_b}(x) \\)
(for a level parabolic span at mid-span
\\( \Delta \approx D_i (1 - w_b/w_i) \\), \\( D_i \\) the iced sag).

**Conservative assumption for the rise at rest:** the tension held at its
iced value is the limit of a long section of freely swinging strings. Anything that lets
the tension drop — strings that do not swing freely, a short section, a
dead-ended span, the neighbours shedding too — makes the bare sag
larger and the rise smaller. Exact: the section re-balanced with the one
span bare (the strings' swing and the wire's elasticity), then the
dynamic jump.

**Simplification:** in an iced case with wind, the rise is taken in the
vertical from the vertical loads; the wire's sideways swing is kept as
iced (said in the notes). The iced cases of ice shedding are usually in
still air.

**All spans** (`all`). Every span of the wire sheds at once: the line is
solved in the bare case as well (each section's tension re-balanced, the
strings swung, the wire's elasticity — the line's own calculation, or
the rule's `calculation`), and \\( \Delta(x) \\) is the bare point less
the iced one at the same fraction of the span in plan (a 3D vector). The
tension drops, so the rise at rest is smaller than with one span alone; the
wire overshoots it by more
([the factor 2 is no upper bound](#the-factor-2-is-no-upper-bound)).

The **bare case** is the rule's `bare` (a weather case of the model or
file), else the iced case without its ice (the same temperature and
wind).

## The clearance

Each span that jumps is paired with every **other wire hanging between
the same two structures** (other phases, other circuits, earth wires),
and with every other wire of a **neighbouring span** — a span sharing
one structure with it (the next span's phases and earth wires near that
structure; another section's: the same wire's next span is its own
continuation). A neighbouring span's wire is listed when the jump
brings the two closer than before, by 1 mm or more (below that, the
polylines' precision: at the shared structure the jumped wire leaves
its end, so a wire there is brought closer by microns); where it does
not, their closest place is at the shared structure, where the rise is nil, so the distance is the wires' as
iced, not the jump's — such pairs are counted in the notes, not listed,
and those closer than required already as iced are counted apart: a
clearance between the wires at the structure, which the clearance
checks between wires measure
(**Decision (2026-12-06):** "Unless it's very critical go ahead with
recommendations"). The other wires **keep their ice**: they stay where
the iced case puts them.

**Conservative assumption:** a wire above that sheds as well would rise
too; kept iced, it stays lowest and closest.

The clearance is the shortest distance between the jumped wire's
polyline and the other wire's, segment against segment (exact for the
polylines), less both wires' outer radii: the bundle radius, the
conductor's radius — the jumped wire's **bare**, the other's iced — and
each polyline's bound ([Clearance](../user-guide/terrain.md#clearance)).
It is compared with the rule's distance, fixed or by the pair's voltage
(the higher, the sum or the difference of the two systems'). The
clearance with both wires iced is listed beside it ("before").

**Conservative:** for a bundle, its outer envelope (bundle radius plus a
subconductor's radius) all round. Exact: each subconductor's surface.

**Simplification:** the jumped polyline is the iced one moved point by
point; between its points it is straight, as the iced wire's (its
polyline bound is the iced wire's).

**Simplification, NOT ON THE SAFE SIDE:** only the wires of the span
and of its two neighbouring spans are paired (said in the notes of
every result). What is left out: a jump towards a wire of another line,
towards a jumper, or towards the structures (a crossarm above, the
strings). Why it can be unsafe: a jumping wire may come closer to one of
them than to any wire paired, and that clearance is never measured (the
internal and wire clearances take the wires in the weather cases, not
jumped; another line is not in the model). What makes it safe: where
one of them is near, check the jump listed for the span (*Jump [m]* in
the results, the largest along the span) by hand against its distance.
Near a structure the rise is small (nil at the clamp), so the jump there
is a fraction of *Jump [m]*: taking the whole is conservative.

Cost: per span and other wire, the segment pairs of the two polylines
(boxes leave out those farther than the closest found); one step of the
exit clause (`Budget`) per pair. The neighbouring spans about triple the
pairs (each measured before and after the jump).

## Followed over time

*Built 2026-12-27, the window 2026-12-28, in active development (not approved
yet).* A rule asks for it with the **Method** *dynamic* (`method = "dynamic"`).
The wire is followed from the moment the ice falls; there is no rebound factor.
How to use it: [Ice shedding › Followed over
time](../user-guide/ice-shedding.md#followed-over-time).

![A section of three spans from the side, as point masses joined by bars: the middle span has shed its ice and jumped, the strings lean towards the spans that keep theirs; the wire when it is nearest to the wire above, the distance d, and dashed the greatest height of each place](../images/theory/ice-jump-over-time.svg)

*The section at one moment (schematic).*

### The section as point masses

A whole section, from one dead end to the other, is made of **point masses
joined by straight elastic bars**: 128 or 256 bars in its longest span, the others
in proportion. Each string is one bar between its attachment and its clamp,
half its weight at each end. What else hangs on a clamp (a jumper, a
counterweight) is the steady force the line's own solve needs there, with the
mass of its weight. A marker ball, a weight or a damper on a span puts its
weight, its wind and its mass on the two masses beside it.

Each bar pulls by the wire's own law: up its initial curve where the pull
passes what the wire has carried before, else along its final modulus, with
the stretch that stays. **A bar never pushes**: a wire or a string gone slack
has no pull.

**The start** is the line's own solve with the ice: every mass where that
solve puts the wire, every bar with the pull it has there.

### The motion

At the time zero the ice's weight and mass vanish in the spans that shed, all at
once. From then on each mass \\( m_i \\) at \\( \mathbf{r}_i \\) moves by the
pulls \\( N_j \\) of its bars, along their directions \\( \mathbf{e}_{ij} \\),
and by its steady load \\( \mathbf{q}_i \\) (weight and wind after the drop):

\\[ m_i\,\ddot{\mathbf{r}}_i = \sum_j N_j\,\mathbf{e}_{ij} + \mathbf{q}_i - c\,m_i\,\dot{\mathbf{r}}_i \\]

in all three directions, so the wire can swing aside as well as up. The time
goes on in small steps by central differences (the velocity form of L.
Verlet's scheme), which are stable below a step known beforehand,
\\( 2/\omega_{\max} \\), and keep the energy.

**Damping.** \\( c = 2\,\zeta\,\omega_1 \\), with \\( \omega_1 \\) the section's
slowest swing and \\( \zeta \\) the rule's share of the critical damping there;
faster swings are damped less. **Conservative assumption:** without a value of
the user's own, \\( \zeta = 0 \\). Air and strands that rub would take some of the
swing away; no value is built in, because none with a source was found.

**How long.** Ten times the slowest swing where the result proves itself that
long, else 5, 2.5 or 1.25 times.

### It proves itself, or gives no result

| What is compared | Kept within |
|---|---|
| the chain at rest with the ice, against the line's own solve | 0.1 % of the sag |
| the energy, over the whole time | 0.1 % of the largest energy of motion; else a step 4, then 16 times shorter |
| the greatest height of each span with twice as many bars | 1 %; with 256 bars, the finest, 2.5 % |
| the largest pulls with twice as many bars | the same; if only they fail, the heights are shown and the pulls are not |

What the last division still changed is **added** to every height and pull and
**taken off** every distance (conservative): each change was about half of the
one before, so what is still missing is about as large.

A section it does not take (ruling span, spacers, posts, lifted or shared
strings, gap-type conductors, a load spread along a part of a span, a jumper
on a span), or one that does not prove itself, is **NOT CHECKED**: the result
names the spans and the reason, and the check is NOT ALL CHECKED.

### Which spans shed

For each section: **every span alone, then every span at once**. For each
distance, each height and each pull the worst of them is taken, and the result
names the spans that shed and the moment. A span without ice (a local factor of
0) sheds none. The time a check takes grows with the square of the number of
spans of a section.

**Objects on the spans** (marker balls, weights, dampers) keep their weight,
their wind and their mass. Whether the ice on them falls with the wire's or
stays is not known, and neither is always the worse: on one invented section
with balls of 0.6 m, ice that stays brought a span up to 29 % higher, and ice
that falls up to 59 % (each time a span beside the one that shed). So both are
calculated, and the worse is taken.

### The distance at every moment

The distance to another wire is the least at any moment:

\\[ d = \frac{d_1 + d_2 - p}{2} - \Delta - r_1 - r_2 \\]

with \\( d_1, d_2 \\) the distances of the wires' axes at two looks a few time
steps apart, \\( p \\) the way the wire goes between them, \\( \Delta \\) what a
division of the wire twice as fine still changed, and \\( r_1, r_2 \\) the
outer radii: bare for a span that shed, iced else.
**Conservative**: between two looks the wire cannot have been closer than the
first term, and \\( \Delta \\) is taken off whichever way it changed. Which wires
are paired is the same as with the simplified method ([The
clearance](#the-clearance)).

### The wire also swings aside

![Two wires side by side seen along the line at mid-span: the path of the wire that shed its ice, its greatest height, the place where it is nearest to the wire beside it, lower and at another moment, and the simplified method straight up](../images/theory/ice-jump-aside.svg)

*Where the wire is highest it is not nearest (schematic).*

It does so even without wind: at an angle structure its string hangs out of the
vertical, and undamped the swing passes from up and down to sideways. On the
example line in glaze ice without wind, span 2 of S2 alone comes up to 4.0 m
aside and within 7.9 m of the wire beside it, 55 s after the drop. The simplified
method moves a wire up only and gives 11.3 m. So **the simplified method is NOT ON
THE SAFE SIDE for wires side by side**: what it leaves out is this swing, the wires
can come closer than it shows, and a margin on the distance or this method makes
it safe. Every result of the simplified method says so.

The 3D view therefore draws the wire at the moment it comes nearest to another
one, not only its greatest heights.

### The pulls

The largest pull of the wire in each span and of each string is a mean over
0.02 s: a slack wire tightens with a jerk whose peak depends on the division.
With the string's pull goes its direction on the structure at that moment. If in
one of the calculations of a section the pulls do not prove themselves, none is
shown for that section, and the result says so: the one left out could be the
largest.

### What it leaves out

**NOT ON THE SAFE SIDE** (each said in the results):

- The ice of a span falls all at the same moment. Left out: ice that falls
  in pieces, runs off along the span, or falls from some spans and not from
  others sets other swings going, and one place can come higher. To be safe:
  a margin on the distance.
- One wire moves at a time; the others hang at rest with their ice (for a
  wire above, conservative). Left out: a wire below that sheds at the same
  moment jumps towards the one that moves. To be safe: a margin.
- The structures do not move, and the wind is steady. Left out: an arm that
  springs back, a gust while the wire is up. To be safe: a margin, a case
  with more wind.
- The other wires of the span and of the two neighbouring spans only are
  measured, as with the simplified method.
- Every span shedding at once can only be followed for a short time: without
  damping the swings pass from one span to another, and no calculation
  follows that for long. Each span alone is calculated too, but stands for
  it only where the spans are equal: with unequal spans, 11 of 30 came higher
  with every span shedding in our trials. To be safe: a margin.

### What it was checked against

No measured jump with everything needed to calculate it was found, so it is
**not validated against a measurement yet**. It was checked against:

- **by hand**: a mass on a string rises to twice its rise at rest; a mass caught
  by a string, and by a level wire, pulls as its energy says;
- **the swings of a shallow wire** between two held ends, by the equation of its
  sag and stretch, \\( \tan\frac{\omega}{2} = \frac{\omega}{2} -
  \frac{4}{\lambda^2}\left(\frac{\omega}{2}\right)^3 \\), worked out by hand
  (H. M. Irvine and T. K. Caughey gave it first);
- **three deep wires of 850 m**: their sag, pull and first swings as published
  by M. Crusells Girona, from other finite elements;
- **the jump of six invented spans** calculated apart, by forty modes of the span:
  within 0.6 %;
- **the program's own solves**: the wire starts at the one with the ice and comes
  to rest at the one after the drop.

### Sources of the method

- L. Verlet, "Computer 'experiments' on classical fluids. I", *Physical Review*
  159, 1967, p. 98–103: the steps in time.
- H. M. Irvine and T. K. Caughey, "The linear theory of free vibrations of a
  suspended cable", *Proceedings of the Royal Society of London A* 341, 1974,
  p. 299–315: the swings of a shallow wire.
- M. Crusells Girona, PhD thesis, University of California, Berkeley, 2017,
  tables 4.6 and 4.7: the deep wires.

The first two are named as the origin of what is used; their text was not at hand,
and the equations were worked out here. The third was read.

## Validation

`ice_shedding::tests` (`crates/ohl-clearance`), with invented lines and
numbers:

- `catenary_by_hand`: the deflection and sag of a level 400 m span of
  \\( c = 1000 \\) m, \\( c (\cosh 0.2 - 1) = 20.067 \\) m; a sloped
  span's sag at the point of the chord's slope against a fine search;
  the parameter fitted back from the sag.
- `rise_of_one_span_by_hand`: the iced load twice the bare one, the
  tension held: the rise at mid-span
  \\( 1000(\cosh 0.2 - 1) - 2000(\cosh 0.1 - 1) = 10.059 \\) m (the
  parabola's 10.033 m), none at the ends.
- `the_neighbouring_spans_wires_are_paired`: a wire of the next span
  reaching back over the jumping span (an angle structure) paired —
  before 4 m at the shared structure, after 2 m at mid-span
  (\\( k = 3 \\), a 16 \\( t(1-t) \\) m rise); one leaving the shared
  structure not listed (3 m before and after), counted.
- `jump_against_the_wire_above_by_hand`: two wires of one span 6 m apart
  vertically, a 4 m rise and \\( k = 1.25 \\): the clearance after the
  jump \\( 6 - 5 = 1 \\) m at mid-span; before, \\( 6/\sqrt{1 + 0.0975^2} \\)
  (the parabolas closest where steepest); less the radii (the jumped
  wire's bare one).
- `on_the_example_line`: the synthetic line in glaze ice, a span shedding
  alone rises within 1 % of \\( D_i (1 - w_b/w_i) \\); every span
  shedding rises less; the notes on the rebound factor by the spans
  shedding and on the sections of unequal spans, and with the default factors every
  jump that many times the rise it had with 1.

Followed over time: the calculation by hand, by modes and against published
swings (`chain::tests` and the tests of `crates/ohl-ice-drop`); that the worst
of the calculations is taken for each distance, that the wire drawn where it is
nearest is as near as the row says, and that nothing passed over is silent
(`ice_shedding::over_time::tests` in `crates/ohl-clearance`).

`ohl ice-shedding` on the example (`crates/ohl-cli/tests/ice_shedding.rs`),
the window (`ice_shedding::tests` and `ice_shedding::over_time::tests` in
`crates/ohl-app`).
