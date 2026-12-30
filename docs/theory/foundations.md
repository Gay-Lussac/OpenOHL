# Foundations: poles in the ground, blocks, separate footings, micropiles

Implemented in `apps/foundations/ohl-foundation-calc` (`broms.rs`,
`hays.rs`, `ivey.rs`, `sulzberger.rs`, `springs.rs`, `beam.rs`, `bearing.rs`, `uplift.rs`, `footings.rs`,
`group.rs`, `piled.rs`, `movement.rs`; what each takes from
the ground: `site.rs`, `methods.rs`). In active development, not approved
yet; pre-alpha: results must be verified by a qualified engineer.

The calculator gives resistances and rotations by published methods. It
gives **no verdict** and holds **no value of any standard**: which ratio or
rotation is allowed, the factors on loads, ground and resistance, and the
depths asked for belong to a norm plugin. The numbers in the equations below
are their sources' own.

## What is calculated

One foundation under one foot: a pole set in the ground, or a block. Under a
structure with several legs, a [footing under each](#separate-footings).

| Method | Finds | For | Governs |
|---|---|---|---|
| [Broms, sand](#broms-sand) | failure | friction angle φ′ | yes |
| [Broms, clay](#broms-clay) | failure | undrained strength c_u | yes |
| [Hays, clay](#hays-clay) | failure | undrained strength c_u | yes |
| [The ground in equilibrium](#the-ground-in-equilibrium) | failure | pole, φ′ or c_u of every layer | yes |
| [Ivey](#ivey-for-comparison) | load at 5° rotation | round, c and φ | no, comparison |
| [Sulzberger](#sulzberger-as-published) | rotation | block, subgrade modulus | no, rotation |
| [Springs in full equilibrium](#springs-in-full-equilibrium) | rotation | both, subgrade modulus | no, rotation |
| [Pulled up](#pulled-up) | failure | footing, friction angle φ′ | yes |
| [Ground under the pad](#ground-under-the-pad) | failure | footing, φ′ or c_u | yes |
| [Sliding](#sliding) | failure | footing, φ′ or c_u | yes |
| [Tipping of one footing](#tipping-of-one-footing) | failure | footing, φ′ or c_u | yes |
| [Piles: what the ground holds on them](#what-the-ground-holds-on-a-pile) | failure | footing on micropiles, bond strength or a load test | yes |
| [Piles: steel and grout](#steel-and-grout) | failure | footing on micropiles, yield strength | yes |
| [Piles: axial force and bending together](#axial-force-and-bending-together) | failure | footing on micropiles, yield strength, subgrade modulus | yes |
| [Piles: buckling in the ground](#buckling-in-the-ground) | failure | footing on micropiles, yield strength, subgrade modulus | yes |
| [Pulled up, with piles](#pulled-up-with-piles) | failure | footing on micropiles | yes |
| [The structure as a whole](#the-structure-as-a-whole) | failure | all footings together | beside the feet |
| [How footings settle, rise and tilt](#how-footings-settle-rise-and-tilt) | settlement, rise, tilt; how the structure leans | footing, stiffness and Poisson's ratio; on micropiles their springs | no, movement |
| [The structure on feet that give](#the-structure-on-feet-that-give) | the structure and the ground settled together: other loads on feet and members | a structure, the values of the movements above; on a footing the ground's stiffness | no, loads |
| [Footings tied by beams](#footings-tied-by-beams) | each footing's share of the loads; moments and forces in the beams; the ground under them | four footings with `[frame]`; stiffness and Poisson's ratio of the ground, elasticity of the concrete | the footings' methods with their shares; the ground under the beams |
| [A pole that bends](#a-pole-that-bends) | shift, rotation, moment and force by depth, stiffness at the surface | pole, subgrade modulus, bending stiffness | no, rotation; yes where it finds no equilibrium |

Every method runs when its values are given. One without a value it needs is
listed with the value missing; nothing is filled in. Of the failure methods
the **lowest resistance counts**, per load case. In clay that is the lower of
Broms and Hays, with both shown. For a pole or a block a method that finds **no
equilibrium** counts above every ratio of another, a method of the rotation too.
Where the methods do not agree on whether the ground holds a load case, the
result says so with what each finds. Of a footing each method is another way to
fail; one without an answer for the load case that governs is named beside it.

## The loads and the ground

**Loads.** For each load case, horizontal force \\(H\\) and overturning
moment \\(M\\) at the surface counted on, the moment moved down from the foot
with the horizontal force. The failure methods work in one plane.
*Conservative:* a force and a moment acting in different directions are taken
as acting the same way.

**Resistance along the loads.** Force and moment grow together by one factor
\\(\lambda\\) until the ground fails: resistance \\(\lambda H\\),
\\(\lambda M\\), ratio \\(1/\lambda\\).

**Width** \\(B\\): the pole's diameter in the ground (the hole's when it is
filled with concrete), a block's smaller side. *Conservative* for a block:
the smaller side whichever way it is pushed. *NOT ON THE SAFE SIDE* with
another fill: the fill is taken as strong as the ground around it. A loose
fill gives way first. Safe with a fill tamped to the ground's strength, or
with the fill's own values given for the ground.

**Depth** \\(L\\): from the surface counted on (`not_counted_to` in the
ground's file: frost, ploughing, a trench to come) to the underside.
*Conservative:* what lies above also weighs nothing.

**Layers.** The failure methods know one layer. *Conservative:* the lowest
strength and the lowest weight over the depth are taken; both only ever
lower the resistance. The weight is the effective one, γ′, below the
groundwater; groundwater not known is taken at the surface.

**Level ground** is what the methods are made for. Ground that falls away carries
and holds less: [what is taken off](#ground-that-falls-away). A slope not given is
taken as level, NOT ON THE SAFE SIDE, and said; safe once it is given, 0 deg where the
ground is level.

**Layers, water and a surface that slope.** Depths are given in the middle of the
structure. The surface, a layer's underside and the water are each a plane that
falls by β towards α, clockwise from the line ahead. At a foot \\(x\\) m right of the
middle and \\(y\\) m ahead

\\[ z = -\tan\beta\,(x\sin\alpha + y\cos\alpha), \qquad d_k(x, y) = d_k + z_s(x, y) - z_k(x, y) \\]

with \\(z_s\\) of the surface and \\(z_k\\) of the plane. An underside or a water
without a slope of its own goes along with the surface: as deep everywhere. Where two
undersides cross, the upper one goes on and the layer between ends. **Each foot is
then calculated by every method in the column straight below it**, as in level ground
with those depths; feet that give settle in it too. The result and the report have a
table of what lies under each foot.

- *Neutral* below the foot's middle. **NOT ON THE SAFE SIDE** at the foundation's edge,
  where a layer lies higher or lower by half its width times the slope between the planes;
  the result says how much. Safe with that much added to the undersides of the weaker layers.
- *Conservative:* the foundation goes as deep below the surface at every foot, and its height
  above it is that given at the foot where the surface comes nearest. The other feet stand
  higher above theirs, never lower: the longer arm for the horizontal force. What a longer
  chimney weighs is not in it: NOT ON THE SAFE SIDE for the pressure under a pad, by the
  weight of that length; safe with the height given for the foot that stands highest.
- **Footings tied by beams** stand at one level, however the surface falls. The frame has the depth given
  where the surface is highest under a foot; at the others footings and beams lie less deep by what the
  surface is lower, and stand as much more out of the ground. *Conservative:* so no foot is deeper than
  given. A pad that would stand out of the ground is refused. Each corner answers by its own column, and
  each half of a beam lies on the ground of the footing beside it. *Neutral:* it changes at the beam's middle.
  **NOT ON THE SAFE SIDE** without `slope_direction`, and said: every footing is then as deep as given.
- **The surface from the line's terrain:** at a structure placed in a line whose ground's
  file gives no slope, the plane nearest to 17 heights of the terrain within 5 m is taken (least
  squares), as a value to be confirmed at the site. A slope in the file counts before it; where the
  two differ by more than 2° that is said.

**Several boreholes.** At a foot every underside and the water is the mean of the boreholes round
it, \\(d_k = \sum_i w_i d_{k,i}\\), with the shares \\(w_i\\) of the triangle it lies in: a plane through
the three. The triangles are those in whose circle no other borehole stands (Delaunay's). With two
boreholes, or all on one line, it is straight between two and level across. The foot is then calculated
in that column, as above.

Straight between two boreholes is an **assumption**; nothing between them was seen. What is taken where
they leave more than one reading open:

- *Conservative:* a layer found in one borehole and not in the next ends somewhere between. Three
  readings: straight to nothing at the next borehole, as thick as in those that have it, not there at all.
  At every depth the weakest layer of the three counts.
- *Conservative:* a borehole that ends in a layer does not say where that layer ends. Beside one that went
  deeper, it goes on below or gives way at once: the weaker counts.
- *Conservative:* where the surface lies higher or lower than straight between the boreholes, by
  \\(\Delta\\), the layers can follow it (the same depths) or lie as high as in the boreholes (deeper by
  \\(\Delta\\)). The weaker counts at every depth, and the higher water.
- A layer is **weaker** when no value of it is above the other's and it lacks none the other has: weight,
  friction angle, cohesion, undrained strength, stiffness, subgrade modulus, rock and bond strength. Of
  two where neither is, the lower of each value is taken, and one that only one of them has is missing.
- **The weaker layer for strength and settlement, the stiffest for differences.** The layers not taken are
  not there for what holds or how far a foot settles. How stiff they can be is kept: the [stiff
  end](#soft-under-one-foot-stiff-under-another) of a foot, and of a footing [tied to others by beams](#footings-tied-by-beams), has
  the highest \\(G\\) and \\(K\\) of *every* layer that can be there below the base, each from its own
  `stiffness_upper` and \\(\nu\\). *Conservative:* what a structure and beams get from feet that move
  unequally grows with the difference between a soft foot and a stiff one, and one foot can stand on the clay
  while the next stands on the gravel. The weaker layer at both ends would make that difference too small. One
  of them without `stiffness_upper`: as if the layer taken had none. Where neither layer is weaker, their mean has the larger \\(\nu\\), which makes the same
  `stiffness_upper` softer in shear; each layer's own pair of values counts beside it.
- **NOT ON THE SAFE SIDE** outside the boreholes and beside the line between two: the nearest place
  between them carried on level, with the distance said. Safe with a borehole at the foot, or all round.

**How deep the ground was looked at.** The lowest layer goes on for ever in the calculation. **NOT ON THE
SAFE SIDE** where the ground counts deeper than anybody looked: a weaker layer can lie below, and nothing else would show
it. It is said for every kind of foundation. The ground counts down to

\\[ D + B \quad\text{or, on micropiles if that is deeper,}\quad D + \max_i L_i \cos\rho_i , \\]

the depth \\(D\\) and once the longer side \\(B\\) (the diameter of a pole's hole or of a round block), or the toe of
the deepest pile, \\(L\\) long and raked by \\(\rho\\). It was looked at down to

- the end of the shallowest borehole beside the foot;
- without boreholes: the underside given for the last layer (`to`). Not given, nobody said how deep, and only what lies
  above that layer is known.

How far below a foundation or a toe a borehole should go is a design code's to say; the program sets no length for it.

**Cast or filled.** The sides of a block are calculated with the values of the
ground. NOT ON THE SAFE SIDE where the pit is filled again beside it
(`contact = "backfilled"`), or where nobody said: a fill is looser. In
measured poles, gravel around the pole gave a third to under a half of the
stiffness of concrete cast in the hole (Nebraska Department of Transportation,
[report 80136](https://rosap.ntl.bts.gov/view/dot/80136), table 6.1). Safe when
cast against the ground, or with the fill's own values.

**The structure's own weight apart** (for a norm that puts another factor on it): the
structure is solved once more under that weight alone, and with R_w for what it then puts
on a foot and R for the load case,

\\[ F = \gamma\,(R - R_w) + \gamma_w R_w \\]

- *Neutral*: exact for a structure that answers its loads in proportion.
- *NOT ON THE SAFE SIDE* where it does not (second-order effects, members that only take
  tension): under factored loads it leans more and gives more than γ times R. The more it
  leans, the more is missing. Safe with load cases that hold the factors on the structure's
  own loads, or with the structure solved again: under γ times all its loads (the larger of
  γ and γ_w), R(γ) for what a foot gets then, R(γ) / γ takes the place of R in a second
  solve of the case, and the larger counts. Done for [load cases made by a design
  code](../user-guide/foundations.md#load-cases-made-by-a-design-code) where the structure
  is at hand.
- Without R_w only γ = γ_w is calculated; two different factors are refused.

## Ground that falls away

**Whichever way the loads act, they are taken as pushing downhill**, in every load
case. That is the worst way, on the safe side for the others. θ is the steepest slope of the
surface at the foot; between boreholes with their heights, and no slope given, the steepest straight between them, whatever way it falls to.

| What | On a slope | As far as |
|---|---|---|
| Ground beside a pole, a block, a pile | a share s of its strength and of its stiffness, at every depth | sand: 33.7° (3 across for 2 down) and below φ′; clay: 26.6° (2 for 1) |
| Ground under a base | the bearing capacity with the slope's factors | below 45° and below φ′ |
| A footing pulled up | the weights, and the least friction the sides can have | any slope; from φ′ on the weights alone |
| A group of micropiles pulled up | the block of ground with upright sides; of an undrained strength on them the measured share | 45°, beyond it the weight alone |
| Ground beside a footing | not counted | |
| Settlement and tilt of a footing | as on level ground, NOT ON THE SAFE SIDE and said | |

Steeper than the last column, a method gives **no result** and says why.

**Beside, in sand.** The lower of two shares. The first is L. C. Reese's: a wedge of ground pushed out in front of the
pile, on a slope over the same on level ground (FHWA-HIF-18-031, GEC 9, 2018, appendix A.7, equations A-47 to
A-50). The share grows with the depth; the one at the surface is the lowest and is taken for all of it:

\\[ s_R = \frac{K_p / (1 + \tan\beta\tan\theta) - K_a(\theta)}{K_p - K_a(0)}, \quad \beta = 45° + \varphi'/2, \quad
K_a(\theta) = \cos\theta\,\frac{\cos\theta - \sqrt{\cos^2\theta - \cos^2\varphi'}}{\cos\theta + \sqrt{\cos^2\theta - \cos^2\varphi'}} \\]

The second is measured. Oregon State University pushed full-size steel piles on, at and behind a slope of 1 in 2
for Caltrans (*Full Scale Lateral Load Tests of Piles near a Slope*, 2012). Section 14 of its report takes 0.3 of the level ground's resistance on
the slope and 0.5 at its edge. Those tests are of one slope. For others the form of
Reese's own reduction for clay, \\(1/(1 + \tan\theta)\\), is put through the measured value (our own step):

\\[ s_M = \frac{1}{1 + a\tan\theta}, \qquad a = 14/3 \text{ on the slope}, \quad a = 2 \text{ at its edge} \\]

**Beside, in clay:** \\(1/(1 + 2\tan\theta)\\), the same tests' 0.5 on 1 in 2. It lies below Reese's
\\(1/(1 + \tan\theta)\\) (equation A-45).

- *Conservative:* the sources have the slope matter down to 9 widths in clay and 10 in sand only.
- *Conservative* for movements too: the springs are softer by the same share, though the piles
  2 widths and more behind the edge moved as on level ground at first.
- *NOT ON THE SAFE SIDE* until shown: the piles were slender and 0.3 m wide. For wide poles and
  blocks the share is carried over. Safe with a load test on the slope, or a factor that covers it.

**Level ground in front** (`level_beside`), from the foundation's edge to where it falls away. Beside
a pole or block the share at the slope's edge counts then, and from 20 widths on the ground is level: no source read
found a difference farther out (2.5, 4, 8 to 12, 10 to 20 widths). Under a base the ground is level once the
slope starts beyond the ground the base pushes aside, \\(B\tan(45° + \varphi'/2)\,e^{(\pi/2)\tan\varphi'}\\) in
Prandtl's figure, from which N_c and N_q come, and 6 widths at the least, as far as Meyerhof's charts show
any difference (FHWA-SA-02-054, GEC 6, 2002, figure 5-7). Nearer than that it counts as on the slope: *conservative*.

**Under a base.** Two sets of factors; the lower counts for each term:

\\[ \zeta_q = \min\left[(1 - \tan\theta)^2,\ (1 - 0.5\tan\theta)^5\right], \qquad
\zeta_c = \zeta_q - \frac{1 - \zeta_q}{N_c\tan\varphi'} \\]

\\[ N_{\gamma\theta} = \min\left[(1 - \tan\theta)^2 \cdot 2(N_q + 1)\tan\varphi',\ (1 - 0.5\tan\theta)^5 \cdot 1.5(N_q - 1)\tan\varphi'\right] \\]

The first is A. S. Vesić's (EPRI EL-2870, 1983, equations 7-44 to 7-46), the second J. B. Hansen's (USACE EM
1110-1-1905, 1992, table 4-5), each N_γ with the factor it belongs to. Up to about 30° Hansen's is the lower one, above it Vesić's. Without
friction \\(\zeta_c = 1 - 2\theta/(\pi + 2)\\) and \\(N_\gamma = -2\sin\theta\\) (7-47 to 7-49). The stress
beside the base is that at its edge downhill, times cos θ (figure 7-9); half the pad's diagonal is taken for the way out to the edge.

- *Conservative:* Hansen's N_γ is the smaller one, so that term is a quarter to a third lower as soon as the ground
  slopes at all: with φ′ 30° 22.4 on level ground, 15.1 then, 11.7 on 1 in 10. The result gives the three beside
  each other. With Vesić's alone a base on the surface of a slope came out a third above Meyerhof's chart.
- *Neutral:* made for long bases; EPRI's manual finds them good for others too.

**Pulled up.** No source was found that measured a footing pulled out of a slope in sand. What
counts is **our own derivation**: the footing and the ground straight above its pad have to come up in any case, and they
weigh, cut by a slope,

\\[ W = \gamma \int_A (D + x\tan\theta)\,dA = \gamma A D \\]

as much as on level ground: what is missing downhill is there uphill, about the middle of the pad.

The sides rub on the ground beside them. How hard that presses on a slope is not known, but how little it can: ground without
cohesion never presses less than the wedge that slides down towards the side, C. A. Coulomb's active pressure.
The side lifted holds that wedge up with all the friction there is, which makes the pressure least. With the surface
falling away from the side by θ, below φ′:

\\[ \frac{\tau}{\sigma'_v} = \frac{\cos\varphi'\sin\varphi'}{\left(1 + \sqrt{\dfrac{\sin 2\varphi'\,
\sin(\varphi' + \theta)}{\cos\varphi'\cos\theta}}\right)^2} \\]

With θ at φ′ and steeper nothing is counted. With φ′ 30° it is 0.149 where the slope is hardly there and 0.139 on 1 in 10;
on level ground the pressure at rest gives 0.289. Both frictions stand beside the result, and the weights alone.

- *Conservative:* all four sides count as the one downhill, as deep as at the pad's lowest corner. Uphill and
  across the slope the ground stands higher and presses more.
- *Conservative:* the layers and the water fall with the surface or lie level, whichever gives less; of the ground and the
  pit's fill the weaker one; a cohesion \\(c'\\) takes off \\(2c'\tan(45° - \varphi'/2)\tan\varphi'\\), as such ground partly holds
  itself up, and adds nothing.
- *Conservative:* never more than on level ground. That a slope counts at all takes about half of the friction,
  as no source read measured the pressure at rest on the downhill side.

In clay it was measured: plates pulled out of soft clay held \\(1 - \theta/240°\\) of the level value up to 30° and
\\(0.875 - (\theta - 30°)/95°\\) up to 45° (S. Narasimha Rao, Y. V. S. N. Prasad, *Soils and Foundations* 32(4), 1992,
164–170). That share is put on the undrained strength round a group of micropiles. Single footings do not count an undrained
strength against a pull, so it has no place there.

**Ground beside a footing.** Nothing is counted on a slope. Rankine's formula gives the same for
ground rising and falling, and Coulomb's is advised against for passive pressure (Caltrans, *Trenching and
Shoring Manual*, chapter 4, 2025): no source read fits a pad.

**The push from uphill.** The ground stands higher on that side of a footing or a block and pushes it downhill all
the time. It is **added to the loads in every load case**, and shown apart from the structure's. No source was found that
gives it for a footing in a slope; this is **our own derivation**. Where the surface falls by θ
without end, the stresses depend on the depth below the surface alone. An upright column of the ground, A in plan and D
deep, is pressed on two faces whose depths differ by its length times tan θ. What does not cancel is

\\[ H = K_\theta \tan\theta\, A \int_0^D \gamma\,dz, \qquad K_\theta = (1 - \sin\varphi')(1 + \sin\theta) \\]

downhill, evenly over the depth: with one layer at half of it. The foundation and the ground straight above its pad stand in
the place of that column. By hand: a pad of 2 × 2 m, 2.5 m deep, γ 20 kN/m³, φ′ 30°, 1 in 10: 0.550 · 0.1 · 200 kN = 11 kN, 1.25 m
above the underside.

- *At rest:* on level ground \\(K_\theta\\) is J. Jaky's \\(1 - \sin\varphi'\\), and at θ = φ′ it is \\(\cos^2\varphi'\\), the
  only pressure at which such a slope still stands. Caltrans' manual (chapter 4, 2025, equation 4-3-14) prints the
  factor for ground that rises behind a wall with a minus, \\(1 - \sin\beta\\). It is **not followed**: steeper ground
  would press less, and at θ = φ′ less than its own active pressure.
- *Conservative:* a layer without a friction angle presses with its whole weight. The whole depth
  pushes, also the ground that is not counted on.
- Water that falls with the surface, or by its own slope, pushes the same way with its whole weight. Of the water high and low the
  larger push counts, and the larger moment.
- Where it helps, in a load case that pushes uphill, every method is calculated with it and without, and the worse counts. A part of
  it can still take from such a case: load cases that push both ways cover that.
- With beams between the footings each foot has half of the beams that meet in it too.
- **Level ground** takes something off the push only where it is given on both sides: `level_beside` downhill and
  `level_uphill` uphill. On a terrace the ground rises right behind the foundation, and with `level_beside` alone **all of the
  push stays**. With both, the share that is left is that of an elastic half-space, on which the ground beyond the
  distance l rises on one side and is missing on the other, without end (A. Flamant's line loads, summed, our own):
  \\(s = \tfrac{2}{\pi}\arctan(D/l)\\), with the nearer side for both. *Conservative:* the exact sum for a block of some
  length is less.

  | l | 0 | D | 2 D | 4 D | 13 D |
  |---|---|---|---|---|---|
  | left of the push | 100 % | 50 % | 30 % | 16 % | 5 % |

  A sliding wedge would reach no farther than about D and find nothing beyond it, but ground at rest does not slide. Below 5 % the push is
  left out. *Not on the safe side* by that much at the most, and the result says how much is left.
- On a terrace both faces are as deep, and one is pressed with \\(K_\theta\\), the other with \\(1 - \sin\varphi'\\). That
  leaves \\((K_\theta - K_0)\int_0^D \sigma'_v\,dz\\) per metre across the slope, more than H where a
  foundation is much deeper than long. With level ground given on a side the larger of the two counts.
- In a method for a block, force and moment at the surface are taken as acting the same way
  (*conservative*), though this push acts below it.
- Under a norm plugin's factors it is taken with the larger of the load case's two factors, at least 1.
- It acts on the pad and the chimney below the steel, so it is **not** in how the leg is held in the concrete.
- **NOT ON THE SAFE SIDE,** and said: ground that once carried more (ice, or ground since worn away) or was
  rammed presses more, twice as much or above that, and so does a slope that creeps. Safe with a push
  measured, or level ground far on both sides.
- Without `slope_direction` the push is taken the way each load case pushes the foot. For one round pole that is the worst there
  is: *conservative*. **NOT ON THE SAFE SIDE** for all others, and said: a base with corners can tip or give way sooner with a
  smaller load across it or towards a corner, and under a structure on several feet the ground pushes all of
  them the same way, which each load case for itself does not. Safe once the direction is given.
- *A pole set in the ground* is pushed too, by little: 0.5 kN on a pole 0.5 m wide and 2.5 m deep on 1 in 10. The methods for poles take their
  loads at the surface, so the push is put there. *Conservative:* spread over the depth it turns and bends the pole less.
- *Neutral:* the small upright part of the push, \\(H\tan\theta\\), is left out.

A structure on [feet that give](#the-structure-on-feet-that-give) feels it too: the footings move by it, and what a
base holds sideways is less by it.

**The slope as a whole** is not in these factors. It can slide with the foundation on it: [below](#the-slope-as-a-whole),
calculated when asked for. Else every result on a slope says that it is left out. Where θ is above φ′/2, EPRI's manual asks for a proof
of it.

**Against what was measured.** Steel piles 0.324 m wide in dense sand, φ′ 43°, on 1 in 2, pushed 0.91 m above the ground until the head had gone
25.4 mm, and the [pole that bends](#a-pole-that-bends) with the report's values of the ground:

| Pile | Measured | Calculated | Share of level, measured | Calculated |
|---|---|---|---|---|
| level ground | 29.5 kip | 20.7 | | |
| at the slope's edge | 21.8 kip | 13.9 | 0.74 | 0.67 |
| on the slope | 16.5 kip | 11.5 | 0.56 | 0.56 |

At the largest load the piles held 0.75 at the edge and 0.59 on the slope of what they held on level ground. The other tests in sand that the report lists, all at the edge, against the share s in ground with φ′ 40°:

| Test | Slope | Measured | Taken |
|---|---|---|---|
| Terashi 1991, centrifuge | 33.7° | 0.44 | 0.35 |
| | 26.5° | 0.63 | 0.44 |
| | 18.4° | 0.64 | 0.56 |
| Mezazigh and Levacher 1998, centrifuge | 26.6° | 0.25 | 0.44 |

The last lies **below** what is taken here. The report set it against its full-size piles, which gave more than twice as much, and it
is not followed. A load test on the slope settles it.

## The slope as a whole

*Built 2026-12-25, in active development (not approved yet).* A body of ground can slide downhill with the
foundation on it, or right beside it and take the ground the foundation stands against. For every foot and load case the calculator looks for the body that slides first and gives

\\[ F = \frac{\text{strength of the ground along the base}}{\text{strength the body needs to stay}} \\]

F divides cohesion and tan φ′ alike. 1 is equilibrium itself: below it the slope slides. **No limit is put on F
here**; a design code's plugin does that, or you.

**The method** is E. Spencer's (*Géotechnique* 17, 1967, 11–26). The body is cut into upright slices. On the base of each act its weight, what stands on
it, the water's pressure, and

\\[ S = \frac{c'\,l + (P - u\,l)\tan\varphi'}{F} \\]

with P the force across the base and l its length. The forces between the slices all have one slope. F and that slope are found so that forces and moments
are in equilibrium together. So bodies of any shape can be calculated: round ones, and ones that follow the underside of a layer. FHWA's manual (NHI-06-088, 2006, section 6.4.4) asks for such a
method where a program has it. Bishop's formula, which leaves out the shear between the slices, is given beside it for round bodies.

| Taken | How | Side |
|---|---|---|
| Strips | upright, as wide as one foot's foundation; the ground at the sides does not hold them | conservative |
| Directions | with a surface given: the fall and every 15° up to 75° beside it, and on to the way each load case pushes. On the line's terrain: every 15° all round, and [down the fall beside the feet](#the-slope-on-the-lines-terrain) | neutral; [what falls between two](#the-slope-on-the-lines-terrain) is not on the safe side |
| Loads | force, moment and the foundation's own weight at its underside; also without the structure's loads, the lower F counts | conservative |
| Beside the foundation | bodies with nothing on them, as if no foundation stood there; they count as far as the ground goes that the foot needs, [taken long](#ground-that-slides-beside-the-foundation) | conservative |
| Water | at its highest, its pressure by the full depth below it. Water that flows along the slope presses with cos² θ of that | conservative |
| The head | a base that would have to pull cracks, and the crack is full of water | conservative |
| Strengths | drained, and undrained where a layer has both: the lower F counts | conservative |
| Micropiles | neither hold the body nor take the loads deeper | conservative |
| Forces between slices | one slope for all | neutral, some percent |

A leg that pulls takes weight off the base, one that pushes downhill drives: all load cases are looked at, not only those that govern another method.

### Ground that slides beside the foundation

A bank can slide in front of a foundation that would hold on its own body. It then takes the ground the foundation pushes against and presses on.
So the lowest of three counts, for every foot and load case: the body with the foot and its loads, the same without the
structure's loads, and a body beside the foot with nothing on it.

A body beside the foot counts where it comes nearer to the edge of the foundation than

\\[ L = \tan\!\left(45° + \tfrac{\varphi'}{2}\right)\left(2D + B\,e^{\frac{\pi}{2}\tan\varphi'}\right) \\]

with D the depth of the underside below the surface, B the larger width of the foundation and φ′ the largest friction angle of all layers.

- *The first part* is twice Rankine's passive wedge on level ground, D tan(45° + φ′/2): what a foundation pushed level moves in front of it. On ground that falls away the wedge is
  longer. Coulomb's wedge on such ground stays within twice that length until the slope is about 2° below φ′.
- *The second* is how far the ground moves beside a base when it gives way below it (Prandtl's figure).
- *Conservative:* the two hardly come together, a load at an angle makes the second shorter, and the widest foundation and the strongest layer are taken. With φ′ 36°, a block 1.6 m wide
  and 2.2 m deep: L = 18.5 m.
- With raked micropiles L begins where their toes are.
- *Conservative:* a body may also go through the place of the foundation, as if no concrete were in its way.

Uphill counts as far as downhill: ground that slides away behind the foundation takes what holds it against a pull that way.

**Farther away** the slope by itself is looked at everywhere on the surface given. Where that F is lower than all that count it is said, with
where the body lies: **NOT ON THE SAFE SIDE**, a slope that slides there can work its way back to the foundation. Safe where the
bank there is kept from sliding. Below 1 it keeps the outcome from being a pass, as every F below 1.

A surface that is given is the same everywhere across its fall, so a body to the left or right of the foot has the same F as one in front of it. On the line's terrain each foot has its own.
**NOT ON THE SAFE SIDE** where the ground beside the strips is weaker than in them; safe with boreholes there.

**The surface.** How the ground goes on decides F as much as its strength. The ground says it with [`surface`](../user-guide/foundations.md#the-surface-along-the-fall): lengths, at the slope of
the surface, or points. Beyond them it is taken as level. Without `surface` it is taken from the [line's terrain](#the-slope-on-the-lines-terrain), for a
structure placed in a line that has one; with neither there is no result on ground that slopes.

- **NOT ON THE SAFE SIDE** with lengths only: a bank, a cut or an edge below the foundation is steeper, and F is then lower. Safe with points.
- Where the worst body reaches the end of what was looked at, that is said too.

### The slope on the line's terrain

Where the ground's file gives no `surface`, a structure placed in a line has the line's terrain round it: its heights every metre, 80 m to each side, in the
structure's own directions. A surface that is typed always counts before it, and the result says which one was used.

**A surface for each strip.** With points typed, the ground is the same everywhere across its fall. The terrain is not: along each strip the surface is what the
terrain has there. It is taken straight between a few of its points, at most 0.2 m beside it.

**Which way.** The way a body slides is not known beforehand, and the slope at the foot does not say it: a bank can lie behind a structure on level ground. So every
direction is looked at, every 15° all round, through each foot and through the structure's middle, for every load case. A long bank between two of these ways lies at worst 7.5° off its fall and is met
less than 1 % flatter than it is. But a *short* bank, or a cut that runs towards the foot, lies across them. So the ground beside the feet is searched too:

1. At a place every 3 m in the ground the feet need, a strip goes down the fall there, taken over 8 m. Places flatter than 6° are left out.
2. All of these are looked along coarsely, for what slides without a foundation.
3. For each foot the 4 lowest that lie 5 m apart are searched as finely as the ways through it. A body found there counts for the foot, as all ground does that [it needs](#ground-that-slides-beside-the-foundation).
   The result says how far to the side it lies.

**How good that is** was measured on flown terrain from open data, with invented foundations and layers, beside short banks at five structures. There every place, 3 m apart, was searched finely, up to 570 million bodies:

- The ways through the feet alone gave an F 1.1 to 1.7 times as high as the lowest found so.
- With the ground beside the feet, as it is now, F was at most 7 % higher for one foot, and at most 6 % for the lowest of a structure. Five places are no bound: it can be more elsewhere. **NOT ON THE SAFE SIDE**, and said. Safe with the `points` of a `surface` where a bank is.

**What a terrain does not show.** All of it is said with the result as **NOT ON THE SAFE SIDE**, because each can hide a bank that is steeper or higher, and F is then too high:

| Left out | Why it can be unsafe | What makes it safe |
|---|---|---|
| Banks and walls shorter than the terrain's points lie apart. The result says how far that is for half of the ground | between two points it is drawn straight: a bank 1 m long in points 2 m apart is half as steep | `points` measured there |
| Places where nothing was measured and the terrain is drawn straight across: a building, water, thick growth, a hole in the survey. Said with the place nearest to a foot, where that is in the ground a foot needs and the points lie more than 5 m and three times as far apart as elsewhere | an edge or a bed below the water is not in it | `points` measured there |
| Holes, and where the terrain ends | nothing is put in its place. No body that would reach there is looked at | a `surface` that goes on |
| Ground farther than the 80 m | a bank there can work its way back | a `surface` that goes as far |

What applies **at this place** comes first: ground near a foot where nothing was measured, a steeper fall right below a foot, a hole that leaves a foot open. What holds for **every
terrain** follows with [what the methods leave out themselves](../user-guide/foundations-app.md#the-answer), and nothing of it is dropped: how far apart the points lie, how the ways are looked for, and how far the terrain goes. A flown
survey is often cut off some 60 m beside the line, and at its cut edge the terrain is drawn over long gaps: farther than the ground a foot needs, so neither is said as if it applied here.

- **The edges of every bank are rounded** by the heights a metre apart and the 0.2 m. An invented bank 5 m high at 30° had F = 1.388 from the terrain and 1.375 with its exact points: 0.9 % too high.
  **NOT ON THE SAFE SIDE** by about that, and said; safe with the `points` of the bank.
- **A hole or an end nearer to a foot than [the ground it needs](#ground-that-slides-beside-the-foundation)** leaves what slides beside it **open**: no F is given for that, and no design code's check passes. If F is
  below 1 without it, that is said instead.
- Under the foundation itself the terrain has to be known, else there is no result.

**The layers below it.** A ground says how deep its layers lie below the surface, where it was looked at. On the terrain that is an assumption:

- *One column, or boreholes without heights:* a layer lies as deep below the terrain as the file has it below its surface, everywhere, down a bank too.
  **NOT ON THE SAFE SIDE**: layers often go on level into a bank, and a weak one or the water then comes out in it. Safe with boreholes that give the height of their
  `surface`, or with undersides and water that have a `slope` of their own (`0 deg` is level). Not said where the terrain is level.
- *Boreholes with heights:* each layer lies as deep as at the boreholes or as high as there; the weaker counts. *Conservative.*
- *The ground was taken at another height* than the structure's: its layers are still taken by their depth. By more than 0.5 m that is said, **NOT ON THE SAFE SIDE**; safe with a borehole at the structure.
- *The file's heights are not the terrain's* at the same place, by more than 0.5 m: two systems of heights, or ground filled or dug since. Said, **NOT ON THE SAFE SIDE**; safe once the two agree.

The other methods go on with the slope of the plane [within 5 m](#the-loads-and-the-ground), or the file's. Where the terrain falls steeper right below a foot, that is said: by more than 0.1 m over that length, what two heights of a flown survey are off against each other.

### How the lowest is searched

**The search** leaves nothing to chance. A round body has three numbers: where it begins, where it ends and how deep it goes. All combinations of a
fixed grid are calculated, 24 × 24 × 12, then the same cut off at the underside of each layer. From each of the six lowest that lie apart the grid is halved until F changes by less than 0.5 %,
each on its own way down, so that they do not all end in one valley. Then the corners of these bodies are moved, up to six rounds while F still falls, and the lowest counts.
Where the ground cracks behind the foundation only the part in front of the crack is moved. The same input gives the same F.

- A bank much shorter than the rest of the slope falls between the steps of the grid. Bodies with nothing on them are looked for once more round each such bank.
  On a bank 6 m high and 3 m long, 60 m from the foot, the grid alone found F = 0.67, with the search round the bank 0.62; a grid of 96 × 96 × 48 finds 0.61.
- A body that cracks begins at its crack: what lies behind it does not slide.
- Ground whose strength is not counted on, at the surface, weighs on a body beside the foundation and does not hold it. The body begins and ends at its underside.

How near this comes to the lowest F was measured with far finer grids, up to 96 × 96 × 48.

| Ground | With the foot on the body | Beside it |
|---|---|---|
| Even slopes of 10° and 18° | less than 0.5 % lower | less than 0.5 % |
| The bank of a stream, a pad and a block under 14 loads | at most 1 % | at most 1.5 % |
| Banks 3 m and 6 m high at 27° to 45°, 10 m to 60 m from the foot | at most 1 % | at most 2 % |
| Banks 6 m high at 63° and 80°, 40 m and 60 m from the foot | at most 2 % | up to 10 % |

**NOT ON THE SAFE SIDE** by that much, and said with every result; safe with that much more on F. At the last two banks the slope by itself has F = 0.33 to 0.62, so the
outcome was no pass whatever the rest gave.

**A low F at a steep bank can be a false alarm.** Above a bank steeper than about 60° the search can find a long body, cracked far back on
nearly level ground, that ends in the bank and is held together by forces between its slices as steep as 45° or 60°. Spencer's method allows them, because it has one
slope for all of these forces and no limit on it. No ground can carry them on an upright cut, so F is too low as a rule: *conservative*. In one case, a bank of
63° and 6 m high, 40 m from the foot, such a body had F = 0.58; finer grids find the same.

- **How to recognise it:** the result says *can be a false alarm* with F, how steep the forces stand and how steep the ground there is. It does where they are more than 10° steeper than the ground from the
  body's crack to its end, and where some upright cut would have to carry more than its cohesion and friction, by the strongest layer, without F. In the Section the body is
  long and flat, and its crack lies far uphill of the bank.
- **It counts all the same**, and F below 1 is still no pass: the bank can be too steep by itself. A method that lets these forces change along the body (Morgenstern and Price's) shows which it is.
- Not every such body is found out: the strongest layer is taken for the whole cut. One that is not said is still on the safe side.

**Bodies without an answer** are counted by reason: no equilibrium found, a base too steep, too much of the base that would have to pull, forces far outside the body.

- For a round one Bishop's formula is taken instead. Where that is lower than every F of Spencer's, it counts: *conservative*.
- If no body has an answer, or the worst one has no neighbour with one, the result is **open**: no F is given, and the design code's check does not pass.
- If some of its neighbours have none, that is said as NOT ON THE SAFE SIDE.

**A search cut short** by its time limit or by **Stop** gives no result, only *the lowest found so far, not finished*, NOT ON THE SAFE SIDE. Safe with a longer limit.
The limit follows the estimate, so it is reached only where something slows the computer down.

**Load cases with the same loads are searched once.** The search knows of a load case only what it puts on the feet. Where all of these numbers are the same, at every foot and in the
part from the structure's own weight, the second search would give the same result to the last digit. Every load case is still listed with its result, and the result names the ones that are the same.
A load case that only looks weaker is searched: a larger push down can hold a body as well as drive it, so smaller numbers prove nothing.

**Always NOT ON THE SAFE SIDE**, and what makes it safe:

- *Layers and seams no borehole met.* A thin weak one decides where a slope slides. Safe once the ground is known down to below the body drawn.
- *Ground that slides already, or slid once.* It has less strength than an undisturbed sample. Safe with `strength_left`.
- *Digging or washing out at the foot, and earthquakes.* Both lower F. Safe with the surface as it will be at its worst, and an earthquake checked by itself.
- *A pole:* only bodies that pass below its end are looked at. Safe where the pole bears the shear force higher up.

F says nothing of how far the ground creeps while it stands.

**A design code's factors.** They are put on the loads and the ground before the search. A factor on the *weight* of the ground can help or harm, because the same
weight drives the body and presses it onto its base: without water and cohesion it cancels. The search is made with the factor and without it, and the
lower F counts. **NOT ON THE SAFE SIDE:** a code that wants more on weight that drives and less on weight that holds cannot be followed; safe where it puts the
difference on the strengths.

**Which shapes are tried:** round ones; round ones cut off along the underside of a layer, so with a straight
piece; and from the lowest of both, bodies of 13 corners that move by themselves. These come near any other shape, a
straight line or a wedge under a load too. So the search also covers ground that gives way under a load alone,
on level ground as well: circles alone would put that load 7 % too high. On level ground the pad has its own check for it, the
[bearing capacity](#ground-under-the-pad), which knows the pad's length and is the one to go by.

**Checked against:**

| Case | Published, or by hand | Here |
|---|---|---|
| One soil, 1 in 2, 10 m high (Giam and Donald, ACADS, 1989) | bounds of limit analysis 0.978 to 0.984 | 0.981 |
| Three soils, the same slope | bounds 1.352 to 1.365 | 1.359 |
| A slope without end, dry and wet, with cohesion and without (FHWA NHI-06-088, section 6.2) | by hand | within 0.5 % |
| A block between two wedges (the bank of the same manual's example 6-3) | by hand 1.46 with level forces between them; with the slope of these forces that moments ask for, 1.78 | 1.78 |
| Steep cuts of 45° to 85° in three soils, on a plane through the foot (K. Culmann, 1866) | F of the lowest plane, by hand | 0.40 to 0.96 of it, never above |
| A long strip load on level clay (L. Prandtl, 1920) | breaks at 5.14 c, so F = 1 there; by circles alone 5.52 c | F = 0.84 there; circles before their corners move, 5.5 c |
| The same at the edge of a slope of 15° to 45°, clay without weight | breaks at (5.14 − 2β) c, F = 1 | 0.87 to 0.92 |
| Dry sand at its own slope | tan φ / tan β | the same |

In the cuts and under the strips cracks are left out, as in the sources; with them, as the program has it, F is lower still
in all but one of them. F comes out below the exact one because Spencer's forces between the slices need not be ones the ground can
carry: *conservative*. Nearly upright cuts without cracks are the exception: at 89° F was up to 8 % above the plane's. The program
always has cracks there, and then it was at most 0.985 of it.

The upper bound is the one that matters: above it F would be too good. Two more of the published examples, a weak seam and the same with water and loads, are **not** in the
tests: their strengths could be read in one source only. Not held against a published example so far: loads of a structure on the slope.

## Broms, sand

Source: B. Broms 1964, read in FHWA-HIF-18-031, *Geotechnical Engineering
Circular 9* (2018), section 6.5.2, equations 6-13 to 6-17. The ground resists
with three times Rankine's passive pressure over the width:

\\[ p(z) = 3 B \gamma' z K_p, \qquad K_p = \tan^2(45° + \varphi'/2) \\]

Moments about the toe, where the ground's force behind the pile is put:

\\[ \lambda\,(H L + M) = \tfrac12\, \gamma' B L^3 K_p \\]

The largest moment in the pole lies where the shear is zero:

\\[ f = \sqrt{\frac{H}{1.5\,B\gamma'K_p}}, \qquad
M_{max} = M + H f - \tfrac12 B \gamma' f^3 K_p \\]

These are the source's equations. What is given is taken from them [in the proportion of the
load](#the-largest-moment-in-the-pole).

- *Conservative:* the factor 3 against the one full-scale test in sand
  (below): the method gives 60 % of the measured load. Cohesion is not
  counted.
- **NOT ON THE SAFE SIDE:** the force behind the toe has no depth of its own.
  In truth it needs some, which shortens the arm. With the same pressure
  turned round at a depth of rotation, a moment alone would find 59 % of the
  resistance. The factor 3 covers it in the four tests; that is no proof for every
  shape. Safe with [the ground in equilibrium](#the-ground-in-equilibrium), which
  is calculated beside it for a pole, a resistance factor or a load test.

## Broms, clay

Source: as above, section 6.5.1, equations 6-8 to 6-12. No resistance over
the top \\(1.5B\\), then \\(9 c_u B\\) per metre:

\\[ f = \frac{H}{9 c_u B}, \qquad M_{max} = M + H(1.5B + 0.5f), \qquad
g = \sqrt{\frac{M_{max}}{2.25\,c_u B}}, \qquad L_{min} = 1.5B + f + g \\]

\\(\lambda\\) is found where \\(L_{min}\\) of the multiplied loads is
\\(L\\). A foundation not deeper than \\(1.5B\\) is outside the
method's range: it is then not calculated, and the result says why.

**NOT ON THE SAFE SIDE** alone: of eight measured piers in clay it gives 25 to
71 % too much in three (report 211-3F, table 3), because it does not count that
the ground resists less near the surface. Read it beside Hays. Safe with a
resistance factor or a load test.

## The largest moment in the pole

The formulas for \\(M_{max}\\) of [Broms](#broms-sand) and [Hays](#hays-clay) let the ground push with all it can
carry from the top down, until it has taken up the horizontal force. That is so when it gives way. Under a load it
holds easily, the ground near the top does less, more is left for the ground below, and the moment lies
**deeper and is larger**. Until 24 December 2026 the formula's value was given as it is: **not on the safe side**.

Now the ground presses everywhere in the proportion of the load to the one at which it gives way,
\\(p = p_u(z)/\lambda\\). That is the source's own formula for \\(\lambda\\) times the load, over
\\(\lambda\\):

\\[ M_{max}(H, M) = \tfrac{1}{\lambda}\,M_{max}^{source}(\lambda H, \lambda M), \qquad
z_M = z_M^{source}(\lambda H, \lambda M) \\]

At the resistance, \\(\lambda = 1\\), both are the same. In sand \\(z_M\\) grows with \\(\sqrt\lambda\\), and for a force
alone the moment is \\(\tfrac{2}{3}\,H z_M\\) with \\(z_M = L/\sqrt3\\) under any load: \\(0.38\,H L\\). The source's
goes to nothing with \\(H\\). By how much it was too small, 3 m deep and 0.8 m wide, 10 kN:

| | Sand, 35° | Clay, 50 kPa, Broms |
|---|---|---|
| force 15 m above the ground (a pole) | 1.6 % | 0.1 % |
| 5 m | 9 % | 0.7 % |
| 2 m | 30 % | 2.6 % |
| at the ground | 5.2 times as much | 14 % |

The moment is then compared with two others, and the largest is given:

- **each layer as it is**, at its limits in the proportion of the load, with the depth the force behind the toe needs
  ([the ground in equilibrium](#the-ground-in-equilibrium)). The methods take one layer, the weakest: with firm
  ground below soft ground the moment lies deeper;
- **on springs that never yield**, the [rigid body](#springs-in-full-equilibrium), where the modulus of subgrade reaction is
  given. A pole that bends has [no more](#when-a-pole-is-rigid) in it on the same springs.

A line in the load case says when one of these is the largest.

- *Conservative:* the force behind the toe at the toe itself, as Broms puts it, gives the longest arm and the
  largest moment of the three in one layer.
- **NOT ON THE SAFE SIDE:** that no real ground gives more is not proved. Ground that does nothing over the
  top, or is far stiffer at the toe than given, gives more. Safe with `not_counted_to` down to there, a
  modulus of the toe's layer at its highest, or a factor that covers it.

## The ground in equilibrium

For a pole in the ground, own derivation: the pressures of Broms with nothing
left out of the equilibrium. The ground pushes with the most it carries at each
depth, \\(p_u(z)\\) as [below](#ground-that-yields), one way above a point
\\(x\\) and the other way below it; force and moment give \\(x\\) and
\\(\lambda\\). Each layer counts with its own strength and weight.

In clay Broms' own formula has the depth \\(g\\) for that: one layer gives the
same number. In sand his formula puts the force behind the toe at the toe. One
layer of sand, \\(L\\) deep:

| Loads | \\(x\\) | Holds, over Broms' formula |
|---|---|---|
| a moment alone | \\(L/\sqrt2\\) | \\(2 - \sqrt2\\) = 0.59 |
| a force at the surface alone | \\(L/\sqrt[3]{2}\\) | \\(3(\sqrt[3]{2} - 1)\\) = 0.78 |

**That is the whole difference** between the two in one layer of sand: pressure,
width, ground not counted near the surface and loads are the same. The push down
and the pole's own bending are in neither, the springs and their stiffness do not
matter once the ground gives way everywhere. Example: a pole 2.1 m deep in gravel
of 33°, 0.8 m wide, held 1.30 times its load by Broms and 0.80 times in
equilibrium.

**Which is nearer to a test?** Broms. **Which is on the safe side?** Both, in all
four tests in sand found:

| Pile in sand | Measured | Broms | In equilibrium |
|---|---|---|---|
| Pier, 1.8 m deep, force 3.7 m up | 40.9 kN | 24.6, 60 % | 15.9, 39 % |
| Dunkirk DM7, 2.2 m deep, force 10 m up | 49.6 kN | 19.5, 39 % | 12.0, 24 % |
| Dunkirk DM4, 4.0 m deep, force 10 m up | 226 kN | 95.6, 42 % | 60.9, 27 % |
| Drilled pier, 5.5 m deep, force at the surface | more than 890 kN | less than 65 % | less than 51 % |

- Neither is wrong. Sand held far more than \\(3K_p\sigma'_v\\) in these tests,
  and that covers what Broms leaves out at the toe. His formula holds where the
  sand does that; where it carries no more than \\(3K_p\sigma'_v\\), there is no
  equilibrium at his limit, and only this method holds.
- *Conservative:* the lower counts. A pole in one layer of sand has to be 9 to 20 %
  deeper for it than by Broms' formula alone.
- **NOT ON THE SAFE SIDE:** the pole is rigid here and not pushed down. Where the
  [pole that bends](#a-pole-that-bends) finds no equilibrium, this method gives no
  resistance either, and says why.
- **NOT ON THE SAFE SIDE** alone in clay, as Broms: read it beside Hays.
- **A block** does not get it: its base, pressed by its weight, takes a part of the
  force at the toe, and no open test shows how much. Broms' formula governs there
  with what it says of the toe above.

## Hays, clay

Source: C. O. Hays et al. 1974, read in Texas Transportation Institute report
211-3F (1981), pages 82 to 101, equations 8, 9, 16 and 17. The resistance per
metre grows in a straight line from the surface and turns round at the depth
of rotation \\(Z\\):

\\[ p(x) = p_0 + a x, \quad p_0 = N_p c_u B, \quad
X_r = \frac{(9 - N_p)\,c_u B}{\gamma' B + 0.5\,c_u}, \quad
a = \frac{(9 - N_p)\,c_u B}{\max(X_r, L)} \\]

\\[ \lambda H = p_0(2Z - L) + \tfrac{a}{2}(2Z^2 - L^2), \qquad
\lambda M = p_0\left(\tfrac{L^2}{2} - Z^2\right) + \tfrac{a}{3}(L^3 - 2Z^3) \\]

Equation 17 is printed with the other sign on its first term. The form here is
the equilibrium, and gives the report's worked example.

- *Conservative:* \\(N_p = 2\\) at the surface always; the report raises it
  in stiff clay by a figure.
- **NOT ON THE SAFE SIDE:** 8 to 17 % too much in three of the eight measured
  piers. Safe with a resistance factor or a load test. Beyond a depth of about
  six widths the source no longer calls a pier rigid; the result says so.
- **NOT ON THE SAFE SIDE** for shallow foundations, such as wide blocks: the
  piers measured were 2.8 to 7.8 widths deep. Below that nothing shows that the
  method holds. Not deeper than \\(1.5B\\) it also stands alone, without Broms.
  The result says both. Safe with a load test or a factor that covers it.

**Rotation.** Equation 7 of the report, a mean curve of nine measured piers,
\\(\omega\\) in degrees up to 2°:

\\[ \frac{1}{\lambda} = \frac{\omega}{0.538 + 0.731\,\omega} \\]

Single piers lie up to about 40 % either side. It is a guide, not a safe
value.

**Both clay methods** use the undrained strength. NOT ON THE SAFE SIDE for
lasting loads: clay creeps and drains under them. Safe once the drained
strength is calculated too: give the friction angle as well, and Broms' method
for sand runs beside them.

## Ivey, for comparison

Source: Texas Transportation Institute report 105-3 (1970), appendix A, pages
54 to 58, on the theory of report 105-1. The only method here for ground with
cohesion and friction, and the only one counting friction on the shaft and
base and the push down. Its earth pressure is multiplied by a fit to model
tests, and it gives the load at 5° of rotation. **NOT ON THE SAFE SIDE:** two
of three measured piers held 7 and 18 % less. It is shown and governs nothing.

## Sulzberger, as published

Sources: V. Alonso, master's thesis, University of Seville, section 6.1,
equations 6.1 to 6.42; a grid operator's guide, LRZ001 (2nd edition, 2024),
section 8.3.1. The 1945 original has not been read. The block rotates about a
point at two thirds of its depth. The side's subgrade modulus grows from zero
to \\(C_h\\) at the depth \\(h\\), the base's is \\(C_k\\):

\\[ M_s = \frac{b h^3 C_h \tan\alpha}{36}, \qquad
M_b = P\left(\frac a2 - \frac13\sqrt{\frac{2P}{b C_k \tan\alpha}}\right) \\]

\\(a\\) is the side along the force, \\(b\\) the one across it, \\(P\\) the
push down with the block's weight. \\(M_b\\) holds while the base lifts off on
one side, \\(\sqrt{2P/(bC_k\tan\alpha)} \le a\\). Pressed all over, the same
straight-line pressure gives \\(M_b = C_k b a^3 \tan\alpha / 12\\). This form
is **our own derivation**, not in the sources. The two meet at \\(Pa/6\\). The rotation solves
\\(M_s + M_b = M + \tfrac23 h H\\).

- **NOT ON THE SAFE SIDE:** it is a rotation, not a failure. It does not show
  the safety against overturning by itself. The ground never yields in it, so
  the [pressures](#pressures-against-the-ground) at the rotation are given
  beside it.
- **NOT ON THE SAFE SIDE:** the horizontal force is left out of the block's
  balance. The next method has it.
- *Conservative:* the lowest modulus of the layers; for a round block π/4 of
  the diameter and no base; the whole load along each side in turn.

The moduli come from the value at 2 m depth of the ground's file
(`subgrade_at_2m`), in proportion to the depth. This method knows no other: a
layer with a modulus that is the same at every depth (`subgrade_constant`) is
named as missing, and the springs of the next method take it. \\(C_k\\) is the lower of the
layer the block stands in and the one it stands on, at the base's depth.

## Springs in full equilibrium

The same springs, but the block shifts, settles and rotates as the horizontal
force, the push down and the moments in both directions ask: five unknowns,
solved by Newton's method. Under a moment alone, without a base, its rotation
point comes out at two thirds of the depth, and Sulzberger's formula with it.

- The sides: \\(p = C(z)\,u(z)\\) over the block's width, \\(C\\) in each
  layer its own. A round side's springs stand square to it, which counts
  \\(\pi/4\\) of the diameter (*conservative*, no friction).
- The base presses with \\(C_k\\) times its settlement where it goes down and
  not at all where it lifts. Under an uplift it is left out.
- *Conservative:* friction on the sides and under the base is left out; a
  pole's end does not count as a base.
- **NOT ON THE SAFE SIDE:** the ground does not yield in the springs. The
  result gives the largest share of Rankine's passive pressure used on the
  sides (sand \\(K_p\sigma'_v\\); clay \\(\sigma'_v + 2c_u\\), report 211-3F,
  equation 2). Above 1 the ground gives way there and the rotation is larger.
  Near the surface that comes early, since the modulus and the passive
  pressure both start from zero there.
- **NOT ON THE SAFE SIDE** for a pole: it is taken as rigid. The next method
  bends it, and says [when that matters](#when-a-pole-is-rigid).

**With a largest rotation given** (by the user or, later, a norm plugin; there
is no default), force and moment are multiplied until the rotation reaches it,
the push down unchanged, and the ratio is one over that factor. Without one,
the rotation is given and no ratio.

## A pole that bends

The same springs, but the pole is a beam with its own bending stiffness
\\(EI\\). Source: the beam on springs of E. Winkler and M. Hetényi (*Beams on
Elastic Foundation*, 1946), its exact solutions read in F. D. Fischer and E.
Gamsjäger, [Technische Mechanik 28 (2008)](https://journals.ub.ovgu.de/index.php/techmech/article/download/835/811/2224),
equation 1. With the shift \\(u\\), the depth \\(z\\) and the push down
\\(N\\):

\\[ (EI\,u'')'' + N u'' + k(z)\,u = 0, \qquad k(z) = \tfrac{\pi}{4} D\, C(z) \\]

At the surface the force and the moment act; the toe is free.

- **The stiffness of the pole** is given by depth (`bending_stiffness`), in a
  straight line between two depths or with a step. Without it the structure's at
  its ground line is taken, all the way down. **NOT ON THE SAFE SIDE** where the
  pole narrows below, a concrete one cracks or a wood one rots: it is then
  softer. Safe with its own values.
- **The ground:** each layer has its own modulus \\(C\\), growing with the depth
  or the same all through. Where the ground is not counted on, the pole is free.
- **The push down** bends the pole further as it moves aside. It goes whole to
  the toe (*conservative*: friction on the way takes some off). A pull up, which
  would straighten the pole, is left out (*conservative*). The result gives the
  shift over the one without the push down. The pole's own weight in the ground
  is not in \\(N\\): **NOT ON THE SAFE SIDE**, but small where that factor is
  near 1. Under a push that no ground could hold it buckles, and the result says
  so.
- *Conservative:* no friction on the sides, nothing taken by the toe; concrete
  in the hole counts for the width, not for the stiffness.

### Ground that yields

The springs push back with \\(k u\\) up to the most the ground carries at that
depth, and with that from there on. Source: Broms 1964, read in FHWA-HIF-18-031,
sections 6.5.1 and 6.5.2. Per metre of depth, over the pole's whole width
\\(B\\):

\\[ p_u = 3 K_p \sigma'_v(z) B \ \text{(sand)}, \qquad
p_u = 0 \ (z < 1.5B), \quad 9 c_u B \ (z \ge 1.5B) \ \text{(clay)} \\]

- \\(\sigma'_v\\) is the effective stress of the layers above, the depth
  counted from the surface counted on. A layer with both strengths has the lower
  of the two at each depth (*conservative*).
- Both directions together: the ground yields against the way the pole goes
  there, not in each direction alone.
- **NOT ON THE SAFE SIDE** in a layer without a strength or a weight: there the
  ground never gives way, and the result says so. Safe once they are given.
- **A load the ground cannot carry gets no number**, only the reason. The result
  gives \\(\lambda\\), how many times the loads the ground holds when it
  gives way over the whole depth, one way above a point \\(x\\) and the other
  way below it. With \\(F(z) = \int_0^z p_u\\) and
  \\(S(z) = \int_0^z p_u\,\zeta\,d\zeta\\), \\(L\\) deep:

\\[ \lambda H = 2F(x) - F(L), \qquad \lambda M = S(L) - 2S(x) \\]

  This is less than Broms' own formula for sand, which puts the ground's force
  behind the toe at the toe itself: for a moment alone 59 % of it. So a pole can
  hold by Broms and have no equilibrium here: then [this counts](#the-ground-in-equilibrium).
  In clay not deeper than 1.5 widths nothing is counted at all: outside the range, no
  answer.
- **NOT ON THE SAFE SIDE:** real ground softens long before it gives way, these
  springs only then. Against measured piles the largest moment came out up to
  9 % too small in dense sand and up to 20 % in clay, the shift up to 26 % and
  47 %. In two other tests in sand the shift was 1.3 to 6 times the measured one
  ([table](#the-springs-that-yield-against-measured-piles)). Every load case says so for
  the ground it stands in, with what makes it safe: in clay the moment taken 1.3 times and
  the shift 1.9 times as large, in sand 1.1 and 1.4 times. That covers the piles measured, no
  more; or a load test. Curves that soften from the start are not built yet.

**Results per load case:** rotation and shift at the surface, the largest moment
and the largest horizontal force in the pole with their depths, the part of the
depth where the ground gives way, shift and moment over those in ground that
never yields, \\(\lambda\\), and the pole at 41 depths with the pressure
beside the most the ground carries (both over \\(B\\)). The case that governs
is drawn in the report.

**Stiffness at the surface**, for a structure standing on it:

\\[ \begin{pmatrix} H \\ M \end{pmatrix} =
\begin{pmatrix} K_{uu} & K_{u\theta} \\ K_{u\theta} & K_{\theta\theta} \end{pmatrix}
\begin{pmatrix} u \\ \theta \end{pmatrix} \\]

\\(M\\) and \\(\theta\\) count positive where they tip the pole the way
\\(H\\) pushes, so \\(K_{u\theta}\\) is below 0. It holds for its load
case alone: where the ground has yielded, it is the load over the movement, and a
further small load meets less. Nothing uses it yet: the structure is still solved on feet that do
not move.

**How it is solved.** Finite elements of cubic shape, at least 60 over the
depth and 8 over the length \\((EI/k)^{1/4}\\). A yielded
spring is replaced by one as soft as its last shift asks, \\(p_u/u\\), and the
pole solved again, until the springs' forces change by less than a millionth of
the loads; what both leave is [measured](#how-fine-it-is-divided). The forces come from the elements' equilibrium, so they balance the
loads; what is left at the toe is checked. No element is shorter than
three thousandths of \\((EI/k)^{1/4}\\) beside it (0.3 to 12 mm), or the digits run
out: a strip of ground thinner than that is taken together with as much of the
ground next to it as makes it that long, and all that both push back with and
carry is spread over it. And what the ground pushes back with, added up over the
whole pole from its shifts, must balance the loads to a ten-thousandth of them,
else there is no answer, in words. The beams of a frame on the ground are held to
both, too. After 3000 rounds without an end, or
when the pole no longer holds the push down, there is no equilibrium. **With a
largest rotation given**, force and moment grow until the rotation reaches it, each
time solved anew.

### When a pole is rigid

A rigid pole on the same springs shifts and leans **less** than one that bends:
**NOT ON THE SAFE SIDE** for shift and rotation. Its largest moment is **not
smaller**: on the safe side, as long as the ground does not yield. (This part
compares both in ground that never does.) The
length that decides is \\(T = (EI/n)^{1/5}\\) for springs \\(k = n z\\), and
\\(1/\lambda = (4EI/k)^{1/4}\\) for even ones. One layer, \\(L\\) deep, the
pole that bends over the rigid one:

| \\(L/T\\) | shift, force | rotation, force | moment, force | shift, moment | rotation, moment |
|---|---|---|---|---|---|
| 1 | 1.00 | 1.00 | 1.00 | 1.00 | 1.01 |
| 1.5 | 1.01 | 1.03 | 1.00 | 1.03 | 1.10 |
| 2 | 1.05 | 1.14 | 0.99 | 1.14 | 1.43 |
| 3 | 1.36 | 1.98 | 0.90 | 1.98 | 4.09 |
| 4 | 2.17 | 4.32 | 0.74 | 4.32 | 12.4 |

| \\(\lambda L\\) | shift, force | rotation, force | moment, force | shift, moment | rotation, moment |
|---|---|---|---|---|---|
| 0.75 | 1.00 | 1.01 | 1.00 | 1.01 | 1.04 |
| 1 | 1.01 | 1.04 | 0.99 | 1.04 | 1.12 |
| 1.5 | 1.05 | 1.17 | 0.97 | 1.17 | 1.62 |
| 2 | 1.14 | 1.51 | 0.91 | 1.51 | 2.87 |
| 3 | 1.51 | 3.00 | 0.72 | 3.00 | 9.03 |

(Exact solutions, by power series.) A pole is loaded by a moment more than by a
force. So the rigid pole is good to about 5 % up to \\(L/T = 1.25\\) or
\\(\lambda L = 0.75\\). The often used limit \\(L/T = 2\\) (for example Bhushan,
below, who names up to 15 % on the shift) already misses 43 % of the rotation
under a moment. The program needs no limit: it calculates both and gives their
ratio per load case. Where the pole that bends leans more than 5 % more than the
rigid one, it says to take this method.

A wood pole is easily beyond it: 0.30 m thick with 9 GPa, 2.4 m deep in the
example's gravel with concrete round it (\\(L/T = 3\\)), it leans 4.8 times as
much as the rigid one.

The failure methods take the pole as rigid too. They hold for a pole strong
enough for the largest moment.

## Separate footings

A pad with a chimney under each leg. Every load case is taken whole, with all its
feet from one solve, and every foot goes through every method; no largest value
is put together from several cases. Every foot stands on the same footing, in the
ground straight below it.

**Weights.** The concrete, and the ground on the pad beside the chimney. Below the
groundwater the water they displace is taken off; groundwater not known is taken at
the surface, and said. The ground above the surface counted on weighs nothing.

**The groundwater, high and low.** What holds a footing down is least with the water at its
highest: *pulled up* and *the structure as a whole* take that. What presses is most with the
water low, and piles do not hold more for it. So everything that presses (the ground under the
pad, sliding, tipping, the forces on piles) is calculated twice, with the water at its highest and
with it down at the underside, and **the worse counts**; the result says so where it is the
second. *Conservative.*

- *Lower than the underside* is never worse: the footing weighs the same, and the ground under it
  carries more.
- *Clay under the pad* is where low water governs: its undrained strength does not change with the
  water, the weight on it does. In sand the ground beside and below gets heavier too, and high
  water mostly governs.
- *Sliding of a footing without piles:* the highest water is always the worse one. \\(N\\), and with it
  \\(N\tan\varphi'\\) and the effective area, and the ground beside are all least there, while the
  horizontal force does not change.
- *In between:* a push in the middle over what the ground carries is a ratio of two straight
  lines in the water's depth, so it is largest at one of the two ends. With a moment and a
  horizontal force that is not shown in general; two pads, two depths, four kinds of ground, with
  and without piles, under 32 loads and with seven levels in between gave no larger ratio.
- The weight above the water is `weight` as given in the ground file. Give the one of wet ground.
- **NOT ON THE SAFE SIDE,** and said where it is so: **water that is not level under a foundation** lifts it more on one side.
  It is taken level, as in the middle. Left out is the moment of that pressure on the underside \\(b \times l\\). Where the whole
  underside is in the water, with \\(\gamma_w\\) the water's weight and \\(\tan\beta_w\\) the fall of its level along \\(b\\):

\\[ M_w = \gamma_w \tan\beta_w \, \frac{b^3 l}{12} \\]

  It is small under a pad and not under a slab. Safe with that moment, which the result gives, added to the loads.
- **Where a part of the underside is dry,** or boreholes bend the level, the pressure is no plane, and it also lifts more in all than the
  water in the middle does: with a dry middle and a wet edge, nothing was taken at all. The result then gives a moment and a lift.
  The underside is cut in 20 × 20 parts, and the water looked at in the corners of each. A part counts with the most water at its
  corners where that adds, and with the least where it takes off. *Conservative:* moment and lift come out too large, never too small
  (six levels checked against sums over 640 000 parts).
  *Dry* is water at the underside. Not known, and so taken at the surface, is something else: then it is as high as the surface there.
- *Conservative:* the pressure of the water that stands on top of the pad is not taken off that moment.
- **The way a slope falls to not given:** the water goes along with the surface all the same. It is looked at falling 16 ways and
  towards a corner, and the largest moment is given.
- **NOT ON THE SAFE SIDE,** and said where the ground given has a reason for it: **water under pressure below a tight layer.** Clay
  holds water back, and in gravel below it the water can stand higher than the groundwater given. It then lifts the
  foundation with the clay that is left under it. Not calculated. Said where a layer with an undrained strength ends above one
  without, no deeper than the underside and once the longer side below it, and the groundwater given stands in or over the tight
  layer (below it, it is the lower layer's own). The result says how high the water must stand for that with no load on the
  foundation: with its weight \\(W\\) and that of the ground on it, both dry, over the area \\(A\\), and the weight per volume \\(\gamma\\)
  of the ground from the underside \\(D\\) down to the end of the tight layer \\(D_t\\), as high over the surface as

\\[ h = \frac{1}{\gamma_w} \left( \frac{W}{A} + \gamma \, (D_t - D) \right) - D_t \\]

  A leg that pulls needs less. So does the open pit: there only the clay left below it holds the water down. Safe once the level is
  measured in the lower layer and the groundwater given is no lower. Where a tight layer has no undrained strength
  given the program cannot know it, and says nothing: ask the ground report.

**Cast against the ground or filled again.** The pit above a pad is always filled
again. `[footing.fill]` gives the fill's own weight and friction angle: its weight
lies on the pad, and beside the footing the lower friction of ground and fill counts.
**NOT ON THE SAFE SIDE** without it: the ground's values are then taken, and a fill
is lighter and looser. The result says so. Safe once they are given.

### Pulled up

Source: F. H. Kulhawy et al. 1983 in EPRI
[EL-2870](https://restservice.epri.com/publicdownload/EL-2870/0/Product), section 9,
equations 9-1, 9-7 and 9-8b, table 9-1. The ground straight above the pad is lifted
with it, friction acts on the upright sides:

\\[ Q_u = W_c + W_g + 2(B + L)\int_0^D (1 - \sin\varphi')\tan\varphi'\,\sigma'_v(z)\,dz,
\qquad \text{ratio} = T/Q_u \\]

- *Conservative:* earth pressure at rest, no cohesion, no tension under the base, no
  friction in a layer without a friction angle. Measured footings
  ([below](#validation)) held 1.3 to 1.7 times this.
- **NOT ON THE SAFE SIDE** for a wide pit filled loosely: there the source counts the
  active pressure only. The result gives that lower resistance beside the other. Safe
  with a fill tamped in layers, or by the lower value.
- **NOT ON THE SAFE SIDE:** the horizontal force and the moment that come with the pull
  are not in it. Safe once sliding and tipping hold too, and with a factor
  ([more](#a-leg-that-pulls-and-hardly-presses)).
- **NOT ON THE SAFE SIDE:** the pull is what is left after the structure's own weight in
  that load case. With a pull of 100 from the wind and 60 of weight, a resistance of 60
  is 1.5 times the 40 left, but weight and resistance together are only 1.2 times the
  100. Safe with load cases in which the weight has the factor a norm asks for where it
  helps.
- **NOT ON THE SAFE SIDE:** rain and repeated loads. One measured pad held a quarter less
  after rain. Safe with the water at its highest level and a factor.
- A cone of ground leaning outwards is not calculated: its angle is no published
  constant, and the angle for concrete cast against the ground gives too much for a pit
  filled again.

### Ground under the pad

Vesić's bearing capacity with the effective area, as [below](#pressures-against-the-ground),
with the source's factors for a horizontal force \\(H\\) (EL-2870, section 7):

\\[ \zeta_q = \left[1 - \frac{H}{N + B'L'c\cot\varphi}\right]^n, \quad
\zeta_\gamma = [\ldots]^{n+1}, \quad
\zeta_c = \zeta_q - \frac{1 - \zeta_q}{N_c\tan\varphi}; \qquad
\varphi = 0:\ \zeta_c = 1 - \frac{nH}{c N_c B'L'} \\]

\\[ n = n_L\cos^2\theta + n_B\sin^2\theta, \quad
n_B = \frac{2 + B'/L'}{1 + B'/L'}, \quad n_L = \frac{2 + L'/B'}{1 + L'/B'} \\]

\\(\theta\\) is the angle between \\(H\\) and the longer side. \\(N\\) is the push down
with both weights; the eccentricities come from the moments at the underside in both
directions. The ratio is \\(N/N_{ult}\\) at this eccentricity and inclination.

- *Conservative:* what the ground beside the footing takes is left out here; no depth factors;
  the lowest values down to the pad's smaller side below it; the lower of the drained and
  the undrained answer.
- **NOT ON THE SAFE SIDE** in soft or loose ground, as [below](#pressures-against-the-ground).
- *Conservative, with piles:* the whole horizontal force that the piles do not take along their axes is put on the pad here, and
  the pad presses with its share of the load only. Where upright piles in soft ground leave it little to press with, that load slants so much
  that the ground carries nothing of it: *no resistance*, however small it is. The result says so with both forces. Raked piles help,
  or a pad set deeper or a larger one.

### Sliding

\\(T_{max} = N\tan\varphi'\\), and where an undrained strength is given not more than
\\(c_u B'L'\\) (equation 7-39). *Conservative:* no cohesion beside friction.
**NOT ON THE SAFE SIDE** for a precast pad or one on a sheet: it is
smoother than concrete cast on the ground, which is taken here. For a leg that presses,
[the ground beside](#the-ground-beside-a-footing) counts too:

\\[ \text{ratio} = \frac{H}{T_{max} + \tfrac12 E_p}, \qquad
\text{and beside it } \frac{H}{T_{max}} \\]

### Tipping of one footing

**Our own definition, no published source.** The horizontal force and the moment grow
together, \\(N\\) stays, until the ground under the effective area no longer carries
\\(N\\). A stiff footing would tip about its edge at \\(M = N B/2\\), but the ground
yields before. The moment over that one is given beside it. **NOT ON THE SAFE SIDE** where a
larger horizontal load comes with a smaller push down: safe with a load case that has both.

For a leg that presses, [the ground beside](#the-ground-beside-a-footing) holds
\\(E = \min(\tfrac12 E_p, H)\\) at its height \\(z_E\\) above the underside. The base
then gets \\(H - E\\) and \\(M - E z_E\\). It takes nothing of a moment that comes without
a horizontal force. The ratio without it stands beside.

### The ground beside a footing

A pad pushed sideways presses on the ground in front of it. Two open manuals were read
for it:

- FHWA-SA-02-054, [*Geotechnical Engineering Circular
  6*](https://rosap.ntl.bts.gov/view/dot/40555) (2002). Section 5.4: the base resists at very
  small movements, the ground beside only at much larger ones, so most designs leave it out.
  Section 8.5, for narrow footings: count **one half** of the passive resistance where both are
  added.
- USACE [EM 1110-2-2100](https://damtoolbox.org/images/8/85/EM_1110-2-2100.pdf) (2005).
  5-2 a: the ground's force on the resisting side is in the equilibrium of the
  structure, for sliding, for the place of the resultant and for bearing. 5-3 b: half the
  passive pressure needs a rotation of as little as 0.005, all of it 0.02 to 0.2; and one must
  be certain that the ground stays and is neither dug away nor washed out.

\\[ E_p = B_{min} \int_{z_1}^{D} K_p\,[\sigma'_v(z) - \sigma'_v(z_0)]\,dz, \qquad
K_p = \tan^2(45° + \varphi'/2) \\]

from the pad's top \\(z_1\\) to its underside \\(D\\). \\(z_0\\) is the depth the ground may be
dug away to: `dug_away_to` of the ground, else `not_counted_to`. What is above it weighs
nothing. Where a layer has an undrained strength too, the pressure is at most
\\(\sigma'_v + 2c_u\\).

- *Conservative:* the pad's smaller side whichever way the force acts, the lower of ground and
  fill, no friction between pad and ground, nothing from the chimney's side or from a layer
  without a friction angle. EM 1110-2-2100 lowers the passive force another way, with
  \\(\tan\varphi\\) over the safety factor asked for. The half taken here is the smaller one for
  every \\(\varphi'\\) up to 45° and every factor up to 1.75.
- **The movement it needs** is given with each result: \\(0.005\,(D - z_0)\\) at the least. In
  dense sand it is about twice that, read off the manual's figure 5-2. **NOT ON THE SAFE
  SIDE** for a structure that does not bear it. Safe by the ratio without the ground beside.
- **NOT ON THE SAFE SIDE** where the ground is dug away deeper than \\(z_0\\) one day. Safe once
  `dug_away_to` is as deep as that can happen, or by the ratio without it.
- **It is not counted**, and the result says why, where neither depth is given; where the pad
  is not said to be cast against the ground and the fill has no values; where the surface is
  not given as level; and where the wedge of ground it would push up,
  \\((D - z_0)\sqrt{K_p}\\) long, reaches the next footing. That wedge would stand on ground
  that moves too.
- **A leg that pulls gets nothing of it.** Both manuals speak of footings that press. The ground
  beside a pulled pad is lifted at the same time, and no source read has a method for it.

### A leg that pulls and hardly presses

Its base is then the wrong thing to ask. The result says so instead of *no resistance*:

- **It presses a little:** the ratio stands, and says what the base alone takes of the horizontal
  force and the moment. Above 1 it does not mean that the structure fails. The result says why it
  is so large and what helps.
- **Nothing presses, or what presses lies outside the pad:** *no answer*. This is said in the
  summary too.

Whether the footing is held is then said by [Pulled up](#pulled-up) and [The structure as a
whole](#the-structure-as-a-whole): these two govern. **NOT ON THE SAFE SIDE:** the ground beside
has to take the horizontal force and the moment the base does not, and that is not calculated.
Safe once it is shown another way, or with a footing heavy enough to press.

**A little heavier can look much worse.** An invented footing 2.4 × 2.4 m, 2.5 m deep, under a leg
that pulls 289 kN and pushes 55 kN sideways:

| Pad, m | It presses with | *Pulled up* | Tipping, sliding |
|---|---|---|---|
| 0.7 | nothing | 0.66 | no answer |
| 0.8 | 2 kN | 0.66 | 61.7, 44.0 |
| 1.0 | 8 kN | 0.65 | 14.2, 10.1 |

The heavier one is not worse. Lighter than the pull, the base has nothing to say and the same force
and moment stay without an answer; no pass. Just heavier, the 2 kN are asked to hold them alone.
*Conservative* there: the ground at the sides counts nothing, though *Pulled up* counts its
friction.

### The structure as a whole

**Our own definition, no published source.** The structure and its footings as one stiff
body tip about the line through two outer feet, at the undersides. Per line:

\\[ M_o = \text{moment of all loads on the feet}, \qquad M_r = \sum_i Q_{u,i}\,a_i,
\qquad \text{ratio} = M_o/M_r \\]

with \\(a_i\\) the distance of foot \\(i\\) from the line. The line with the largest ratio
counts. **NOT ON THE SAFE SIDE** alone: it lets the footings share the pull, as if all of
them held with their whole resistance at once. The leg pulled most gives way first. So the
pull on each leg and this number are both given, and neither replaces the other. What is said
above about the structure's own weight holds here too.

### How footings settle, rise and tilt

Per load case and foot how far the pad's middle settles or rises and how much it tilts, and how
the structure standing on them leans. **No limit is in the program**: which tilt is allowed is a
norm's. With one given (`rotation-limit`) the ratio is the tilt over it; a settlement has none.

**The ground** is an elastic body that goes on for ever, with \\(M\\) its stiffness in
one-dimensional compression and \\(\nu\\) Poisson's ratio, both of the drained ground and both given:

\\[ G = \frac{M(1-2\nu)}{2(1-\nu)}, \qquad K = \frac{M(1+\nu)}{3(1-\nu)}, \qquad
E^* = \frac{E}{1-\nu^2} = \frac{4G(3K+G)}{3K+4G} \\]

- *Conservative:* the lowest \\(G\\) and the lowest \\(K\\) of all layers under the base count for all of
  it: a body that is softer anywhere gives more under the same load. One soft layer far down makes
  the result far too large.
- A layer without one of the two values: not calculated, and the layer is named. Nothing is taken in
  its place.
- The settlement is the last one, with the water pressed out. How long that takes is not said. The
  height of the groundwater does not change the stiffness given.
- **NOT ON THE SAFE SIDE:** water that is lowered once the structure stands settles the ground too, by the weight it no longer
  takes off, and more under one foot than under another. Safe where it cannot be lowered, or with that settlement added.

**Pressed.** \\(P\\) is the push of the structure, \\(A\\) the pad's area, \\(r_j\\) the distance of the other
pressed feet:

\\[ s = \frac{P}{\beta_z E^* \sqrt{A}} + \sum_j \frac{P_j}{\pi E^* r_j} \\]

EPRI EL-2870 (1983), equation 10-2, with \\(\beta_z\\) of a stiff rectangle from its table 10-1 (1.08 for a
square, 1.10, 1.15, 1.24 and 1.41 for sides of 1 : 2, 3, 5 and 10), straight between; the second
part is Boussinesq's, in J. Pistrol (TU Wien, 2012), equation 2.56. The source calls it an upper
bound. *Conservative:* that the pad lies deep, and the ground beside it, are left out.

It is counted **from where the footing stands under its own weight** and the ground on it. What these
settle it by is given too, not added. **NOT ON THE SAFE SIDE** in clay, where a part of that comes
when the structure stands already; safe where it is added.

**Tilt.** The moment at the underside over the stiffness of a stiff rectangle with half sides
\\(B \le L\\), across the short and along the long side (Pais and Kausel 1988, in NIST GCR 12-917-21,
2012, table 2-2a; the factors above 1 for a pad that lies deep left out, *conservative*):

\\[ K_{short} = \frac{E^* B^3}{2}\left(3.2\frac{L}{B} + 0.8\right), \qquad
K_{long} = \frac{E^* B^3}{2}\left(3.73\left(\frac{L}{B}\right)^{2.4} + 0.27\right) \\]

Where the push is outside the kern the base gapes, and the tilt is multiplied by what a bed of
springs that cannot pull gives over the same without a gap; pushed off one way
\\(1/(54\,e(\tfrac12 - e)^2)\\) with \\(e\\) over the side. *Conservative*, by our own calculation of the
elastic body itself (24 × 24 pieces that cannot pull, no published source):

| Push off the middle, over the side | Springs (used) | Elastic body |
|---|---|---|
| 0.2 | 1.03 | 1.00 |
| 0.25 | 1.19 | 1.01 |
| 0.3 | 1.54 | 1.11 |
| 0.4 | 4.63 | 1.85 |
| 0.25 both ways | 2.00 | 1.42 |

Near the pad's edge this grows without limit, though the ground beside, not counted here, would hold
the footing before: far too large there.

**Pulled.** The rise by the share \\(q = T/Q_u\\) the pull takes of what the footing holds
([Pulled up](#pulled-up)), over the depth \\(D\\) of its underside (EPRI EL-6965, 1990, equation 6-4, with
the constants of table 6-11, "revised design recommendation"):

\\[ z = D\,\frac{0.012\,q}{1 - 0.8\,q} \\]

1 % of the depth at half the resistance, 6 % at all of it: a footing needs centimetres for its whole
resistance. It is a limit from 27 load tests on grillages in granular ground, 95 % confidence.
**NOT ON THE SAFE SIDE** in clay, under a lasting pull or one that comes back, and for a footing
deeper than three times its width (said where it applies): safe with a test at the site. Above the
resistance there is no rise to give, and the case has no answer.

Where nothing presses on the base, or the push is outside the pad, the base holds no moment. The
tilt is then the one of chimney and pad between [springs](#springs-in-full-equilibrium) beside them,
below the depth the ground may be dug away to (`dug_away_to`), each by its own width. This needs
the subgrade modulus; without it the case has no answer. **NOT ON THE SAFE SIDE:** that the pull
loosens that ground is not in it; safe with the modulus of loosened ground, or with a footing heavy
enough to press.

**On micropiles** the movement of the pad on its [springs](#who-takes-what), under the loads less
the one under the footing's own weight. **NOT ON THE SAFE SIDE:** the ground the group stands in
settles too, and creeps; safe with that added, or on rock.

**The groundwater** at its highest and down at the underside: the larger movement counts, each for
itself.

**The structure.** The plane nearest to its feet (least squares) leans by \\(\tan\omega\\), and the
structure with it. What is left bends it: of four feet the distance of one from the plane through
the other three, \\(\Delta t\\). Given too: the largest difference between two feet \\(\Delta s\\), and over
their distance. The split into a rotation of the whole and the movement of one leg against the
others is the one of EPRI EL-2870, section 15.

- *Conservative:* what the feet settle each other by evens them out. It is calculated with it and
  without, and the larger value counts.
- *Conservative:* that the structure holds its feet together is not counted.
- **NOT ON THE SAFE SIDE:** one foot out of the plane of the others puts load on the structure's members
  and on its other feet. Safe with [the structure solved on feet that
  give](#the-structure-on-feet-that-give).
- **NOT ON THE SAFE SIDE:** the same ground under every foot, or with boreholes and layers that slope the softest straight below
  each, and the water high or low as it moves that foot more. Safe with the softest ground found
  under one and the stiffest under the others calculated too.

**NOT ON THE SAFE SIDE** in all of it: the stiffness is one number, and ground gets softer the more
of its strength is used; ground creeps under a lasting load, and loads that come back settle it a
little more each time. Safe with a stiffness for the pressure these loads bring, lowered for the
rest. How far a footing shifts is calculated where [the structure stands on feet that
give](#the-structure-on-feet-that-give) only.

## The structure on feet that give

*Built, in active development (not approved yet).* A structure is calculated on feet that do not move. In
truth the ground gives under them: the structure sinks, leans and is strained, and its members and
its other feet are loaded otherwise. With *The feet give*
([guide](../user-guide/foundations-app.md#feet-that-give)) every load case is solved on the foundation
in its ground too. For a pole or a block, and for a footing under each leg, by itself,
[on micropiles](#feet-on-micropiles) or [tied by beams](#tied-feet), or a slab under all.

**What is judged.** The loads on feet that do not move always stay, and those on giving feet come
beside them. A norm's plugin gets both. So a foundation that fails on feet that do not move can never
pass because it gives. That is also why the movements may be calculated without factors.

**Until both agree.** The structure is solved on springs that stand for the ground at the loads of the
round before, the ground is asked how it moves under the loads this gives, and so on, until the feet of
the structure and the ground move the same: forces within 0.1 % of the largest, movements within 0.1 %
or 0.01 mm. What it settles at does not depend on the springs, which only lead there. Not there after
200 rounds: no result, and it is said.

**How a pole or a block leans:** by the largest tilt its [methods](#springs-in-full-equilibrium) give
for the loads (*conservative*), the way the overturning moment acts. The lean carries the pole's own
weight and the wires' to the side, which adds to the moment. Where that never comes to rest there is no
equilibrium on this ground, and it is said. For a stiff pole of the weight \\(P\\) at the height \\(H\\)
on ground with the stiffness \\(K\\) against turning: \\(M = M_0/(1 - PH/K)\\).

**How a footing moves:** it [settles, rises and tilts](#how-footings-settle-rise-and-tilt) as above, and
shifts on the ground under it. A stiff rectangle with half sides \\(B \le L\\), along its long and its
short side (Pais and Kausel 1988, in NIST GCR 12-917-21, 2012, table 2-2a):

\\[ K_{long} = \frac{GB}{2-\nu}\left(6.8\left(\frac{L}{B}\right)^{0.65} + 2.4\right), \qquad
K_{short} = \frac{GB}{2-\nu}\left(6.8\left(\frac{L}{B}\right)^{0.65} + 0.8\,\frac{L}{B} + 1.6\right) \\]

- *Conservative:* the factors for a pad that lies deep are left out, and only the part of the base still
  pressed counts.
- Where the base slides, nothing presses on it, or the little that presses under a leg that pulls is too
  much for its edge, the footing moves between the [springs](#springs-in-full-equilibrium) of the ground
  beside it instead.
- The foot of the steel moves by the shift of the underside and by the tilt times its height above it.
- What the feet settle each other by is left out. On a square base that is *conservative*: the structure
  leans less by it. **NOT ON THE SAFE SIDE** where the feet stand much closer in one direction than in
  the other: it can lean up to about a tenth more in the other. Safe with that much on the lean.

### Soft under one foot, stiff under another

The ground is not the same under every foot, and the difference strains the structure. A stiff body on
four feet is strained by one thing alone, by how far one foot lies off the plane of the other three. With
\\(w\\) the settlements, numbered round the base, each foot giving in proportion to its load,
\\(w_k = c_k P_k\\):

\\[ \Delta = w_1 - w_2 + w_3 - w_4 = c_1P_1 - c_2P_2 + c_3P_3 - c_4P_4 \\]

With stiff feet at 0 and soft ones at \\(c\\), \\(\Delta/c\\) is:

| Loads on the feet, round the base | all soft | one soft | a diagonal soft | two beside each other |
|---|---|---|---|---|
| Own weight, ice: P, P, P, P | 0 | P | **2P** | 0 |
| Overturning over a side: P, P, −P, −P | 0 | P | 0 | **2P** (one pressed, one pulled) |
| Overturning over a corner: √2 P, 0, −√2 P, 0 | 0 | **√2 P** | 0 | **√2 P** |

So neither each foot alone nor each diagonal is enough: overturning is worst with two soft feet beside
each other, one pressed and one pulled. **All combinations are calculated**, 16 for four feet, 8 for
three, 4 for two.

*Nothing between them is worse*, for a structure that answers its loads in proportion: with all but one
foot held as they are, every force in it is \\((a + bc)/(1 + dc)\\) in the compliance \\(c\\) of that
one, \\(d \ge 0\\). That only ever grows or only ever falls, so its largest value is at one end; and so for
each foot in turn. The proof is for one compliance per foot, the vertical one. Shift and tilt are taken
to the same end with it, no proof covers them apart. Beams between the footings change nothing in it: they
answer in proportion as the structure does, and count as a part of it.

- **One foot:** the soft end. The stiff one stands upright, which is calculated anyway.
- **More than four feet:** all soft, all stiff, each foot soft among stiff ones and each stiff among soft
  ones. **NOT ON THE SAFE SIDE**, and said: two or more soft feet between can strain more. Safe with the
  same ground under every foot.

**The soft end** has the lowest stiffness of the layers under the base, gapes, and rises by the measured
curve. **The stiff end** has the highest (`stiffness_upper` in the ground's file), between
boreholes that of [every layer that can be there](#what-is-calculated), and rises, pulled, as little as it
would settle. Where no highest is given a stiff foot does not move at all: *conservative*, as the
differences come out too large.

### Feet on micropiles

*Built 2026-12-24, in active development, not approved.* A footing on micropiles moves as the stiff pad on its piles
of [axial force and bending together](#axial-force-and-bending-together): each pile a spring along its axis and a
beam across it in ground that yields, all in one equilibrium. For four upright piles \\(a\\) off both axes, each
with \\(k\\) along its axis and a head that turns freely, a pull \\(N\\) and a moment \\(M\\) move it by

\\[ w = \frac{N}{4k}, \qquad \tan\alpha = \frac{M}{4 k a^2} \\]

Counted from where the weights alone have it. The steel foot moves by the shift of the underside and by the tilt times
its height above it.

**A soft foot** gives as much as it can, all of it *conservative* for how far it goes:

- only the piles' steel bends, the grout is cracked;
- the heads turn freely in the pad, unless `head = "fixed"` says that they do not;
- the ground beside every pile has what is left in the [shadow of the others](#axial-force-and-bending-together),
  whichever way they move;
- neither the ground under the pad nor that beside it holds anything, whatever `pad_carries` says. Where the piles alone
  do not hold a footing upright (one pile, or one row with heads that turn) the ground under the pad is counted on
  with its subgrade modulus: **NOT ON THE SAFE SIDE**, and said. Safe with two rows each way;
- of the groundwater high and low each movement is the larger one.

**A stiff foot does not move at all**: nothing says how stiff piles can be at most. *Conservative:* the differences
between the feet come out too large. So 15 combinations are solved for four feet; the sixteenth is that on feet that do not
move.

- **NOT ON THE SAFE SIDE:** the ground the piles stand in settles when the group presses on it, a pile slips along its
  grout before it gives way, steel that yields in bending bends on, and ground creeps. None of it is calculated, and
  each moves a foot farther. Safe on rock with the piles under their resistance to
  [axial force and bending together](#axial-force-and-bending-together), which is calculated for the loads on giving feet
  too, or with a stiffness from a load test at that load and the group's settlement given as a movement of the feet.
- **No result, and said:** a pile loaded beyond the least of what [the ground](#what-the-ground-holds-on-a-pile), its
  [steel and grout](#steel-and-grout) and its [buckling](#buckling-in-the-ground) leave it, a foot pulled with more
  than [all of it holds](#pulled-up-with-piles), ground beside the piles that gives way. How the other piles and the
  other feet take over then is not calculated. Whether the feet could carry the load case at all
  [statics](#a-foundation-at-its-resistance) says for them too, with all piles and the ground under the pad at their
  most together: more than they do, so a fail is a fail.
- Beams between footings on micropiles are not calculated yet.

### Tied feet

*Built 2026-12-23, in active development, not approved.* Where [beams tie the
footings](#footings-tied-by-beams) a load on one foot moves all four. The structure hands its four legs' loads
to the frame, the frame says how the four feet move, and so on until both agree, as for separate footings.

- **The frame** is that of the calculation, but what gives under each corner is soft or stiff by itself:
  settlement, tilt, shift, and the ground under the halves of the beams at it.
- **The states.** Every load case is solved with all of it soft and all of it stiff, the beams uncracked and
  cracked (`cracked_share`): four ends. From there [the worst of all combinations is
  searched](#the-worst-under-tied-feet), and solved too. Without `cracked_share` with uncracked beams only,
  **NOT ON THE SAFE SIDE**, and said.
- **The frame's own forces** come from the ground the structure stood on in that solve, one state for both: a
  beam between a footing on soft and one on stiff ground is bent by what they settle apart. (Loads from feet
  that do not move go through [all states of the frame](#footings-tied-by-beams), as always.)
- **Sideways** a base gives by \\(K_{long}\\), \\(K_{short}\\) above, over the part still pressed, up to the friction of
  what presses there; what it no longer holds the beams hand on. *Conservative:* the ground beside is left out.
  With friction the frame can stand at several places close together (2 to 4 µm apart in an example that moves by
  1.8 mm). The one taken is found from more friction down to what the pressure allows, so that the same loads
  always give the same.
  Against a turn about the upright it holds as if it rubbed at a third of its shorter side.
- **Water** *(conservative)*: each footing has the least weight and the least resistance of the highest and the lowest.
- **The beams' own weight** bends them before the structure stands. How the feet moved under it is taken off.
- **A stiff corner without `stiffness_upper`** counts 1 000 times as stiff as the soft one. *Conservative:* it draws
  more load and moment than ground does, up to all the ground under it carries.
- **A stiff corner gapes** where too little presses on it; a stiff separate footing is taken not to.
- **Pulled with all it holds** a footing takes no more, and the beams hand the rest to the others inside the
  frame. It is no failure and is not listed among the feet at their resistance; the check of the footings
  shows it with a ratio of 1. The beams are taken to hold what that asks of them.
- **Pressed with all its ground carries** a footing takes no more either: it goes on down, and the beams hand the
  rest to the others. Its weights with its load, and its moment, get less by the same share until the ground carries
  them beside its sideways force (without any factor, [Ground under the pad](#ground-under-the-pad)), so that it is
  pressed as far off its middle as before, and what resists its tilt gets as much softer. As it goes on down the beams
  tip it farther, and from then on it takes less of the moment alone. In turns, each time less, never more again
  (*conservative* for the others, which get what it leaves). It takes 0.99 of that at once, and past
  it a thousandth of what it would have, so that the frame still has a movement, never more than all of it. Nothing
  is then beyond what it carries, and all is in balance; which of several such balances ground that gives way comes
  to is not known. The load case is listed with the foot, its load and how far it moves on, and is no pass.
  **NOT ON THE SAFE SIDE** there: the others can get more than in this balance, and ground giving way can lose
  strength and creeps. Safe with every footing under its resistance.
- **No result, and said:** a footing that would sink on by about ten times what it had settled when its ground gave
  way, one whose sideways force is too much whatever presses on it, all bases sliding at once, a frame
  that lifts off or tips over. Whether the structure stands then is not known; for separate footings
  [statics](#a-foundation-at-its-resistance) says it, here it cannot, as beams hand moments on too.
- **A slab under all legs** is one footing, on the soft end of its ground: it sinks and leans, and all
  feet go with it as one stiff body, so nothing in the structure is strained. **NOT ON THE SAFE SIDE**, and said:
  that the slab bends, and that the ground can be softer under one side than under the other. Safe with the slab
  calculated as a plate on ground that is soft under one side, and its movements given as measured ones.

#### The worst under tied feet

Each corner has four things that give, each soft or stiff, and the beams are cracked or not: 2 · 2¹⁶ = 131 072
combinations. No proof says which is the worst: [the one for separate feet](#soft-under-one-foot-stiff-under-another)
holds for one stiffness per foot, and the corners' come together in what the beams hand on. So the worst is searched
for every load case, in three steps (own method, no published source):

1. **All of them in proportion**, with the structure's own stiffness at its feet.
2. **From there with the frame as it is**, gaping, sliding and pulled along its measured curve, the structure still in
   proportion: from every combination a force is worst in, one or two of the seventeen things are changed at a time, as
   far as that brings more.
3. **The fewest that bring every force near its worst** are solved in full, second-order effects and all; and one in
   which the ground does not hold a footing, where there is one: that load case then has no result, and no pass. Of
   those without a balance in step 2 at most four are solved; that there are more is said, NOT ON THE SAFE SIDE.

The search starts from the solves with all the ground at one end. A load case where a base goes to and fro between
holding and sliding in every one of them has none to start from: it is not searched, and that is said, NOT ON THE SAFE
SIDE. One without a result on feet that do not move has failed, and is searched all the same.

**In proportion.** The structure answers its feet with its stiffness \\(S\\) (each foot moved by itself, nothing
else loaded, second-order effects left out). With \\(F_0\\) the loads on feet that do not move, \\(T\\) from the
movements of the frame's corners to those of the feet, \\(K_b\\) the beams with the ground under them and
\\(k\\) the ground under the corners:

\\[ (K_b + \operatorname{diag} k + T^{\mathsf T} S\,T)\,q = T^{\mathsf T} F_0, \qquad F = F_0 - S\,T q \\]

- \\(k\\) is what the ground gave where the structure was solved in full: force over movement, corner by corner, at
  the soft end from the solve with all of it soft, at the stiff end from that with all of it stiff. What gaped, slid
  or was pulled there is softer here too.
- \\(F_0\\) is taken from those solves too, \\(F + S u\\), so that they come out exactly.

**What is looked for,** each at its worst over all combinations:

| Where | What |
|---|---|
| Each foot | pull; push; level force; pull with level force and push with level force |
| Each footing, at its underside | push; the least that presses; level force; moment; and those together as they count for sliding, for tipping, for the pressure at an edge and for a load that leans |
| The beams, of all four the largest (they are alike) | axial force pulled and pressed; shear; twist; upright moment both ways; level moment; moment with axial force |
| Each member of the structure | its pull and its push, over what it resists |

**Near its worst** is within **2 %** of the largest force of that kind in the load case; of a member, of its
resistance. In a pylon of 312 members on four feet that was 26 to 35 solves for a load case at the most.

**What is left** is **NOT ON THE SAFE SIDE**, and said: those 2 %, and a worse one the second step does not reach.
Measured (2026-12-24) in 50 invented frames under 5 load cases, on weak to strong ground, with short, long and slender
beams, under stiff and flexible structures: a seventh of all combinations solved with the frame as it is, by how far the
largest force found so was beyond the calculated ones, at the most:

| | On a foot | Under a footing | In the beams | In a member |
|---|---|---|---|---|
| In shares of | the largest on a foot | the largest under one | the largest of its kind | what it resists |
| Stiff end of the ground up to 3 times the soft one | 5 % | 11 % | 19 % | 14 % |
| up to 10 times | 5 % | 8 % | 19 % | 9 % |
| no highest stiffness given | 11 % | 29 % | 41 % | 11 % |
| nine in ten load cases below, in the same order | 2, 3, 5 % | 4, 4, 12 % | 3, 7, 19 % | 5, 4, 7 % |

In three of the frames all 131 072 were solved under one load case: 2 to 3 % were left, in the beams of one 6 %. These
are measured, not proven: another frame can have more. As far as measured it is safe with those shares more on
every foot, under the footings, in the beams and in the members; a highest stiffness (`stiffness_upper`) close to the
lowest makes them small.

### A foundation at its resistance

A foot takes no more than it [holds](#pulled-up) pulled and its [ground carries](#ground-under-the-pad)
pressed: the resistances of the calculator, without any factor. Where a structure on several feet asks
more of one, three questions are answered apart.

**1. Can the feet carry the load case at all?** By statics alone, however the structure shares it out.
With each foot between \\(-P_k\\) pressed and \\(+T_k\\) pulled, the sums of force and moments they can
give fill a body, and its faces belong to the lines through two feet: on the one side of such a line
every foot is at the one limit, on the other side at the other. The load case is carried up to the share
\\(\lambda\\) of its loads beside the own weight at which it meets the first face. Below 1 it **fails
under this load case**: a result, no missing one, and it is not solved further.

- Asked where the feet stand at one height and take no moments. Else how the horizontal forces and the
  moments are shared counts too, and only the second question decides.
- *On the favourable side, and used only so:* the most a foot carries is taken as pressed in its middle
  and not pushed sideways. So a fail is a fail; \\(\lambda \ge 1\\) is no pass.

**2. How do the others take over?** Elastic, then flat: the foot keeps the load it reached and goes on
moving, the other feet take the rest. One held back again by the structure is elastic again. How the
bases then hold it sideways has no single answer, so three ways are solved: **as before** (the base until
it slides or lifts, then the ground beside), and the two ends, **held sideways** and **sliding**, which
gives no more than friction (nothing under a foot that is lifted). The worst counts.

- A base can go to and fro between holding and sliding, so that the rounds never end. Then the two ends
  stand for what lies between, and it is said. A state in which no foot is at its resistance then is one
  like the others: it goes into the check.
- A foot pushed aside too much for the little that presses on it has no answer, and that is said.
- It ends where the feet left hold nothing more: *no equilibrium*, and where the rounds do not end: *did
  not settle*. These are two different sentences. The first says that no foot is left to take over in
  this state; the second says that nothing is known.
- **NOT ON THE SAFE SIDE:** strength lost after the peak, creep, loads that come and go, water pressed
  out of clay under a quick load. Each lets the foot hold less or move farther. Safe with every foot
  under its resistance, or with the [strength left after a slip](#feet-that-have-moved-already).

**3. Which foot first, and when?** All loads but the own weight grow together from nothing; the share at
which a foot first gets there is found to 0.01 and given on the low side, with the foot and the state.
**It depends on the ground values assumed.** It is no prediction of which one gives way.

**A bar pulled on fixed feet and pressed on giving ones** can be one its code does not allow to be pressed
at all: a limit of its slenderness, KL/r, in compression. That is a result, said with the bar, both
forces, the state and the limit.

**What counts.** The members count these solves. The foundation is judged by the loads on feet that do
not move, as always, not by these: a foot at its resistance uses all of it, whatever else is asked for.
The load case is listed as open, so it is no pass. A pole or one block has no other foot: what its ground
does not hold, fails.

### Feet that have moved already

An existing foundation may have slipped or settled. How far each foot was measured to have moved is in
the line ([OHL-Design](../user-guide/calculation-level.md#foot-movements)), or for a structure in no
line in a file of its own ([guide](../user-guide/foundations-app.md#feet-that-have-moved)), by the same
axes and signs. Every load case is solved with the movement and without, and the worse counts.

- A foot measured on its concrete: the steel moves with it as one stiff body, \\(t + \theta \times r\\).
  **NOT ON THE SAFE SIDE:** a leg that slips in its concrete. Safe when measured on the steel.
- **NOT ON THE SAFE SIDE:** the foundation is calculated with the full strength of its ground though it
  has moved. A slip may have taken a part of it. Safe with the strength left after it, below.
- **The strength left after a slip** (`strength_left` in the ground's file, a share up to 1, with its
  origin): from a test on ground that has slipped, or a load test on the moved foundation. The tangent of
  the friction angles, the cohesion, the undrained, bond and rock strengths and the friction beside the
  foundation are taken that many times; the weight and the stiffness stay. *Conservative:* under every
  foot, moved or not. On giving feet a soft foot stands on what is left and a stiff one on all of it, so
  that one slipped foot among sound ones is among the combinations. What a pile held in a load test stays
  as given. There is no value to fall back on: empty is the full strength, as above.
- **Creeping ground:** only the measured movement is in. It can go on after the survey.
- Counted from a first survey: **NOT ON THE SAFE SIDE**, what moved before it is not known. Counted from
  the feet's places before the structure was bolted together: it was fitted to them, nothing is strained.

**Moved, and giving besides.** On the day of the survey the feet stood under the loads of that day, and a
part of what was measured is what the ground gave under those. The movement that stays is between the whole
of what was measured and that less all the ground gives under the loads of that day. Three ways are
calculated, and the worst counts: the whole added to the giving, the whole less that part added, and none.
Adding the whole is mostly the larger strain, not always: a foot that rose and is pressed now, for
example. *Conservative* between them for ground that gives in proportion. The loads of the survey are the
load case named with the movement, else the structure's own weight alone.

### What it does to the wires

**NOT ON THE SAFE SIDE:** the wires' loads are those on a structure that has not moved.

- A dead end that leans the way its wires pull slackens them: its own load gets smaller, but the wires
  sag more.
- A structure between two spans slackens the wires on one side and tightens them on the other.
- One that leans or settles against the pull tightens them.
- In every case clearances to the ground and to the sides can get worse, and the structures beside it
  take over what this one gives up.

Safe with the line solved again with the structure on its moved feet (*Foot movements…* in OHL-Design).

## Footings tied by beams

*Built 2026-12-23, in active development, not approved.* Beams between the four footings of a
pylon hand a part of the pull on one leg to the footings that are pressed, and turn the feet's
movements against each other into moments. The same calculation serves two kinds: pads with tie
beams, and a closed frame on the ground whose corners are as wide as its beams.

All four legs' loads of **one load case** go into one calculation. The largest load of each leg
from different load cases is never put together.

**A corner** is a stiff body that moves six ways and answers as a
[separate footing](#how-footings-settle-rise-and-tilt) does: pressed by its load per settlement,
pulled by the measured curve and never above its resistance, against tilt by its moment per tilt,
softer where its base gapes. Beams without any stiffness so give separate footings, and a test
compares every result with those.

**A beam** follows Euler and Bernoulli, bends upright and level, is stretched and twisted. It
begins at the face of the pad, or above the pads at the face of the chimney; inside it is stiff. On
the ground (`on_ground = true`) it lies on springs that only press,

\\[ k' = \frac{\beta_z E^* \sqrt{b\,c}}{c} \\]

per metre, with its width \\(b\\) and its clear length \\(c\\): the same formula as for a pad. Its own
weight lies on the ground from the start and presses there until the beam has risen by what it had
settled. Off the ground (`on_ground = false`) its weight and the ground on it hang on the
corners. The equations are solved by Newton's steps; which springs press comes out of it. This is our
own calculation, no published source. A beam has at least 24 elements, and 8 over the length
\\((EI/k')^{1/4}\\). Moment and shear are given at their ends and, between them, where the shear passes zero
and where it is itself largest ([how fine](#how-fine-it-is-divided)).

**For a tower that tips** (legs \\(l\\) apart, a pull \\(A\\) on two and a push \\(A\\) on the others, beams off
the ground, clear length \\(c\\), a footing with \\(K\\) against settling and \\(K_t\\) against tilt) it has a
closed solution, our own derivation:

\\[ b = \frac{12EI}{c^3}, \quad r = \frac{2b}{1 + b\,l^2/(2K_t)}, \quad d = \frac{A}{K + r},
\quad V = r\,d, \quad M = \frac{V c}{2} \\]

\\(d\\) is how far a footing goes up or down, \\(V\\) what the beam takes off it, \\(M\\) the beam's moment at the
footing's face. Good for a check by hand. **Horizontal forces add to it:** on separate footings
their moment over the depth goes into the ground under each pad; stiff beams turn it into a pull on one
side and a push on the other, so a footing's share can be a little larger than its leg's load.

Beams without stiffness: \\(d = A/K\\); of endless stiffness: \\(d = A/(K + 4K_t/l^2)\\), one stiff body.

**Two ends of everything that is not known well.** Stiff ground bends the beams less or more, and a
beam that cracks hands less over. Every load case is therefore calculated in all these states, and
for each result the worst counts, named with it:

| | One end | The other |
|---|---|---|
| Ground | `stiffness`, the lowest; a pulled footing rises by the softest measured curve | `stiffness_upper`, the highest \\(G\\) and \\(K\\) of any layer (between boreholes: that can be there); a pulled footing rises as stiffly as it settles. Soft under some footings and stiff under the others too |
| Beams | uncracked: \\(EI\\) whole, against twist half of \\(E\\) times the torsion constant | cracked: `cracked_share` of \\(EI\\) and \\(EA\\), nothing against twist |
| Base sideways | the frame slides, and its beams share the horizontal force out by what presses on each base | no base moves, each holds its own as far as its friction does |
| Water | at its highest | down at the underside; seven levels between too |

No number for either end is in the program. **One missing: calculated with the other, NOT ON THE SAFE
SIDE**, and the value to give is named. Stiffer ground moves less, so the movements come from the
states with the soft ground alone. A footing whose friction does not hold its share while no base
moves would slide; there the sliding state counts for it.

**Which forces are used where**

| Calculated | With |
|---|---|
| Pulled up, ground under the pad, sliding, tipping of one footing | the footing's **share**, what the frame leaves it |
| Settlement, rise and tilt; the structure on its feet | the corners' movements in **the one calculation**, four of one state together |
| Forces in the beams | all four **legs' loads** of the load case |
| [The structure as a whole](#the-structure-as-a-whole) | the **legs' loads**: what beams carry from foot to foot cancels. The beams' weight helps |
| Chimney, leg in the concrete | the load of **its own leg**; not calculated here |

**A footing that is pulled holds its resistance and no more;** what its leg pulls beyond that the beams
hand to the others. **One pressed with more than its ground carries fails** by its own ratio. The beams and the
other footings are then calculated a second time in that state, with the footing at [all its ground
carries](#tied-feet): what it does not take they get, and the worse of the two counts for each. Where they do not
bring it to the others the structure goes over or down there: that footing has failed, the movements have no answer,
and with the beams and the others it is said, **NOT ON THE SAFE SIDE**, that theirs is not calculated; safe once
every footing is under its resistance. *Pulled up* then stands at a ratio of 1 however large the pull, and the result says so,
**NOT ON THE SAFE SIDE**. Look at the structure as a whole for the margin that is left. A check by a
norm plugin lists such a footing as not judged, so a rule content with 1 gives no pass. A load case for
which one state finds no equilibrium has no answer, unless another state is over its limit already; nor has
one whose rounds end before it settles, and the result says which of the two it is. Where
the first ground and beams find none, neither sliding nor holding, the other states are not calculated.

**Beams with hardly a length between wide feet** are so stiff that the last digit of the frame's movement is worth more than the unbalance
allowed (a billionth of the loads). Where three steps in a row take nothing off, what is left is taken for that rounding, up to a hundred thousandth
of the loads, and the forces are checked against each other after it. With less than about 0.1 m between the feet there can be no answer, and that is said.

**How the rest is found:** by Newton's steps from the state before; then with the pressing of each base held
while the others move, by turns; then with the loads growing from nothing to all of them, each step from
the last. A base about to leave the ground needs the last way: its friction and the moment it holds go
together with its pressing. Where a base lets go at once just before all the loads are there, the rest is looked for
at up to 5 % more and followed back down. The limits a rest has to meet are the same for all of them. Friction can leave more
than one rest under the same loads, the one a way ends in counts. A case that still has none names the share of the loads
up to which there was one: *with the loads growing, equilibrium was found up to 83 % of them*. The next share tried
was about 0.01 % of the loads higher, so this is close to what the frame carries. By hand, two legs of one side
pulled with 1.25 times what the ground holds back: 80 %.

**Ground under the beams.** The largest pressure anywhere under a beam over what the ground carries
under the whole beam pressed evenly, a strip after [Vesić](#ground-under-the-pad). *Conservative:*
ground that gives way in one place hands its load on.

- **NOT ON THE SAFE SIDE: the strength of the beams is not calculated**, nor their reinforcement and
  joints. The calculation hands them all they are stiff enough for. The report gives the moments,
  shear, axial force and twist they have to be designed for; the footings' shares hold only with
  beams that hold.
- **NOT ON THE SAFE SIDE: the ground under a beam** can shrink, settle away or be dug out. Safe once
  `on_ground = false` is calculated too.
- **NOT ON THE SAFE SIDE:** pads and beams stand on springs that do not know of each other: a pad settles the ground beside
  it too. The pads' springs are those of a pad on the surface; their depth makes them stiffer. Safe with a soft and a stiff value far enough apart to cover both.
- **Soft under some footings and stiff under the others:** one that settles more than the next bends the beams with no load
  on the structure. Where both values are given and the water stands as high over all four, or the ground is dry, all 16 ways round are
  taken, and a load case names the feet: *soft under … and stiff under …*. Tried on an invented frame on gravel and on clay, the water 0.1 and 1 m down
  and dry, under 100 invented load cases: against soft or stiff under all, the largest of all cases grew by up to 95 % for the bending moment, 110 % for the twist, 58 % for
  the shear and 75 % for a push along the beams, 139 % for the pressure on the ground (from 0.54 to 1.29 of what it carries), 158 % for sliding, 18 % for a pull
  up and 15 % for tipping. *Conservative:* the two values are the ends of what is not known, and need not both be there a few metres apart.
- **NOT ON THE SAFE SIDE,** and said with the forces in the beams: at the levels of the water between its two ends the ground is soft under all four or stiff
  under all. With both at once, the largest of 100 cases was up to 8 % higher for a pull along the beams, 4 % for tipping and 1 %
  for the bending moment; in a single case up to 9 %, 8 % and 4 %, the pressure on the ground 24 %. Safe with a margin of a tenth on the forces.
- **Where the water does not stand as high over each underside** all 16 ways of the ground are taken with the water at its highest under all and down under all.
  Where it is high under some feet alone, two more: soft just there and stiff elsewhere, and the other way round. Against soft or stiff under all, on
  32 invented frames on gravel and on clay under 100 invented load cases each, the largest of 100 grew by up to 111 % for the bending moment (sideways 173 %), 157 % for the
  twist, 165 % for the pressure on the ground, 37 % for tipping and 24 % for a pull up.
- **NOT ON THE SAFE SIDE,** and said with the forces in the beams: that is not every way of the ground with every way of the water (1024 states). With all of them the
  largest of 100 cases was up to 2 % higher for the forces in the beams, 7 % for tipping and 8 % for the pressure on the ground. In a single
  case it was up to 11 % for a bending moment, 34 % for a pull along the beams and 56 % for the pressure. Safe with a margin of a tenth on the largest.
- **Water that stands higher over one footing's underside than over another's** (5 cm and more) is taken at its highest under some of them
  and down at the underside under the others, each way round: 16 ways with all four in the water, so up to 352 states with those of the ground. High
  under some only takes the weight of the water off one footing and not off the next, and bends and twists the beams more. The
  worst counts, and a load case names the feet it came from. Tried on an invented
  frame with the water 1.7 m higher under one side, on gravel and on clay, under 100 invented load cases: against high or low under all the
  largest of all cases grew by up to 18 % for the pressure on the ground, 11 % for tipping and 2 % for the bending moment, and in a single case
  by up to 50 %, 25 % and 33 %. *Conservative:* not all 16
  ways need be possible. *The feet give* has it too: its loads go through the same ways.
- **Where the water stands as high over all four** (within 5 cm), it rises and falls under all of them together: at its highest, down
  at the underside, and at seven levels evenly between, with the ground soft or stiff under all: 184 states with those of the soft corners, 64 where all is dry. The forces change evenly with the water until a base starts to
  gape, to come up or to slip, so the worst can lie between. Against the two ends alone, on an invented frame under 100 invented load
  cases with the ground as it is and feet that give, on gravel and on clay: the largest of all cases grew by up to 9 % for tipping and 24 % for the
  pressure on the ground; in a single case the beams' moments by up to 10 %, their shear by 7 %, a push along them by 18 %. *Why nine:* with one, two, three, four
  and five levels between, tipping was still up to 4, 8, 4, 2 and 3 % short of nine, the pressure on the ground 12, 14, 7, 12 and 11 %.
- **NOT ON THE SAFE SIDE,** and said with the two methods it is about: **between two of the nine levels** a footing's tipping and its
  pressure on the ground can be higher. Just before a base comes up or slips little presses on it, and for that little it tips
  sooner and carries less; a moment later it is up, or slides, and another method counts. The ratio jumps there, so no number of levels ends the matter: with 33 levels the
  largest of 100 cases was still up to 8 % higher for both, in a single case up to 12 % and 36 %. The forces in the beams were
  within 3 %. Safe with a margin of a tenth on the two ratios.
- **NOT ON THE SAFE SIDE,** and said for a frame where the water **does not stand as high** over each underside: levels in between are not calculated there. Safe
  once they are.
- **NOT ON THE SAFE SIDE:** shrinkage and creep of the beams.
- The ground beside the footings, which beams partly take the place of, is not counted. *Conservative:*
  against a pull no friction on the pad's sides over the width of the beams, at any depth.
- Four feet at the corners of a rectangle, at one height, the same footing under each, all at one level
  [where the ground is not](#the-loads-and-the-ground). Frames on
  micropiles are not calculated yet.

**A slab under all legs** (`[slab]`) is one stiff footing: the loads of the legs summed at its
middle, with their moment, and the methods of a separate footing. [How it bends](#how-a-slab-bends) is calculated beside
that where the modulus of its concrete is given. With a design code its strength stands in the outcome's own line as a part *not judged by this code*, whatever the code
says of the ground: no slab is shown as kept without it.

**The plate it bends as** is tested by itself (*2026-12-29, in active development, not approved*). It bends and shears after Reissner and Mindlin on
springs, in rectangles with four corners whose shear is taken at the middles of their sides, so that thin plates do not lock: the element of K.-J. Bathe and E. N. Dvorkin, *A four-node plate bending element based on
Mindlin/Reissner plate theory and a mixed interpolation*, International Journal for Numerical Methods in Engineering 21 (1985), 367–383. Held against:

| Case | Against | Off by |
|---|---|---|
| Bent, twisted and sheared evenly in uneven rectangles, thick and thin | by hand; their Figure 3 | nothing |
| A cantilever in six rectangles | their Figure 6 | 0.69 % less than by hand, as theirs |
| Thin squares, held or resting all round, in 2, 4 and 6 rectangles over half a side | their Figure 8, read from the drawing | 9 of 12 values within 0.4 points of theirs |
| The same, resting with a load on its middle | their Figure 8 | 0.8, 0.5 and 0.3 % where theirs are 1.5, 1.1 and 0.6 %: nearer to the exact series, **the difference is not explained** |
| A square on four posts, without and with springs below | R. Li and others, *A unified analytic solution approach to static bending and free vibration problems of rectangular thin plates*, [Scientific Reports 5, 17054](https://pmc.ncbi.nlm.nih.gov/articles/PMC4660308/) (2015) | less than 0.1 % |
| A narrow slab | [the beam on springs](#springs-in-full-equilibrium) | 2 % |
| A slab as stiff as stone, loaded beside its middle | by hand, one stiff body | 0.01 % |

#### How a slab bends

*Built 2026-12-30, in active development, not approved.* The slab is that plate, uncracked, with a fifth of a stretch across (Poisson's ratio 0.2).

- **The ground** is a bed of springs that press and never pull: \\(c = K / A\\), K the push per settlement of the whole slab as
  [one stiff footing](#how-footings-settle-rise-and-tilt), A its area. Where the slab rises its springs go, in rounds, until nothing changes.
- **Its states:** soft all over; with a highest stiffness given also stiff all over, and soft under one half with the other stiff, each way round. The water high and
  low. Of each value the largest counts, whichever state it is from; the result names the state and the place.
- **Each leg** pushes over the area of its chimney (a round one as a square of that area). Its moment, with that of the level force down to the middle of the slab, is two opposite pushes on the
  halves of that area. The weight of slab and ground lies evenly on it.
- **For the bars** across and along the line, with the bending moments \\(m_x, m_y\\) and the twisting one \\(m_{xy}\\) per metre:

\\[ m_{x,\text{lower}} = m_x + |m_{xy}|, \quad m_{x,\text{upper}} = -m_x + |m_{xy}|, \quad \text{the same for } y \\]

  Enough for a crack in any direction, by our own derivation: at the angle \\(\theta\\) there are \\(m_x \cos^2\theta + m_y \sin^2\theta + 2 m_{xy} \sin\theta \cos\theta\\), and \\(2 \sin\theta \cos\theta\\) is never above
  \\(\cos^2\theta + \sin^2\theta\\). Under a chimney no moment is given; at its face the one just inside it counts.
- **The shear round a leg** at its chimney's face is found by equilibrium, as [through a corner of beams](#the-chimney-through-a-corner): all round it, and in sections that end at the one or two
  edges of the slab on the leg's side. Nothing is taken off for the ground there: over invented legs at 1.1 to 9 half chimneys from the edges the two codes' ways named there need up to 1.2 and 0.92 times this stress.
- **Its bars**, where they are given, with the moduli of steel and concrete: the concrete takes no pull. Per metre, with their area a, their depth d and n the steel's modulus over the concrete's, the
  pressed zone is \\(x = n a \left(\sqrt{1 + 2 d / (n a)} - 1\right)\\) high, and

\\[ \sigma_s = \frac{m}{a\,(d - x/3)}, \qquad \sigma_c = \frac{2 m}{x\,(d - x/3)}, \qquad \tau = q / d_\text{least} \\]

  The area is that of all bars over the slab's side. By hand: 100 kN·m per metre on ø20 at 150 mm, 0.8 m deep, n = 6.25: 63.2 MPa in the steel, 2.0 MPa in the concrete.
  Where the slab bends and has no bars, that is said.
- **How its bars are held** beyond where they are needed: at every place where their face is stretched, with the moment m and the shear v per metre there and a the bars' area per metre, one of them,
  \\(A_b\\) in area and \\(\varnothing\\) thick, pulls with F and needs the bond \\(\tau_b\\) along l, the shorter of its two straight lengths from there, up to its first bend:

\\[ F = \frac{m + |v|\,d}{a\,(d - x/3)}\,A_b, \qquad \tau_b = \frac{F}{\pi\,\varnothing\,l} \\]

  The shear adds all of itself, as in [a pad without links](#how-the-bars-are-held-at-their-ends). No place nearer to a bar's end than the slab is high is looked at, as for pads. By hand: the bars above, 8.8 m long,
  3 m from their middle under 100 kN·m and 50 kN per metre: F = 27.8 kN over l = 1.4 m, so \\(\tau_b\\) = 316 kPa.
- **Along a lap** the largest F of the layer, wherever it is, goes over the lap's length ([as for pads](#how-the-bars-are-held-at-their-ends)).
- **The drawing in the report** shows the four moments for the bars at every place of the slab, each the largest of all states of the ground, in the load case that governs.

By hand, for a slab of 9 × 9 m with legs 5 m apart on chimneys of 1 m: the section that ends at the two near edges has two sides of 2.5 m, its middle 0.125 m from the chimney's
each way, so \\(q = P\,(1/5 + 6 \cdot 0.125/2.5^2) = 0.32\,P\\) per metre. All round the chimney it is 0.25 P. The program gives the same. Its moments over a line through the slab's middle are within 3 % of
what the legs and the ground on one side turn it with.

*Conservative:* the bars get all of the twisting moment in both directions; the shear round a leg has nothing taken off for the ground under it; moments, shear and pressure are given 4 % larger
than found, as a mesh three times as fine found up to 3.2 % more.

**NOT ON THE SAFE SIDE,** and said:

- The slab's moments, its shear and the stresses of its bars are held against no strength, and the bond its bars need against no code's lengths. Safe once a design code's check is done with them.
- The springs do not know of each other. Stiff clay presses more under the slab's edges than they do. Safe with a margin on the moments of the lower bars.
- Cracks make the slab softer where it bends most. Safe with the calculation repeated with a lower modulus of the concrete.
- Without a highest stiffness only the soft end is calculated.
- The structure does not feel that the slab bends, and what the ground uphill pushes is not in it.

### Feet tied two by two

*Built 2026-12-29, in active development, not approved.* With `ties = "along"` or `"across"` a beam ties two feet
and two, and there are two bodies. Nothing goes from one to the other: a load on one pair does not move the other
(tested), and the frame slides as soon as one pair does.

**In their springs** the pairs are calculated as the closed frame above, with two beams instead of four: the
two feet share the loads through their beam, in every state.

**As one stiff body** as well, where the beam lies on the ground as deep as the feet. The loads of both legs are summed at the
middle of the pair, on a base as long as the pair and as wide as the beam:

\\[ L = l + a, \quad B = b, \quad N = \sum_i N_i, \quad M_\perp = \sum_i N_i\,x_i + H_\parallel h, \quad M_\parallel = H_\perp h \\]

with the legs \\(l\\) apart, a foot \\(a\\) long, a beam \\(b\\) wide, and the horizontal forces \\(H\\) at the height \\(h\\) above the base. Four methods of a
separate footing run on it: [pulled up](#pulled-up), [ground under the pad](#ground-under-the-pad), [sliding](#sliding), [tipping](#tipping-of-one-footing). Our
own definition, no published source.

| A pair tips | Held by |
|---|---|
| about the axis across its beam | the distance of its feet, and the weight |
| **about its beam's own axis**, sideways | the width of the beam alone, and the weight: no other beam is there |

**Which way they are tied matters.** The horizontal forces of two legs often act against each other along the line, and tilt the feet of a pair across it to opposite
sides. Only the beam's twist holds that, and a cracked beam is given none: a foot whose leg pulls then has little left to stand on and can tip,
though the pair as one body stands. Tied along the line, the same two forces push and pull the beam. With the tutorial pylon, legs 3.5 m apart, and two wind cases:

| Beams | Tied along the line | Tied across the line |
|---|---|---|
| 2.4 m wide | 0.96 | the calculation finds no rest: up to 84 % of the loads |
| 2.6 m wide | 0.83 | no rest: up to 90 % |
| 3.0 m wide | 0.78 | 0.73 |

*Conservative:* a foot that tips draws no load from the other through their beam here. In truth it can, so *no rest* does not prove that the pair falls. **Ways out**, named with the result:
tie the feet the other way round, or wider feet and beams.

By hand, beams 2.4 × 1.0 m, 3.5 m deep in gravel, legs 6 m apart, 20 kN across on each: a pair weighs 1 341 kN with the ground on it.

| | One leg pulls 360 kN, one presses 480 kN | Both legs pull 360 kN |
|---|---|---|
| Push on the base | 1 461 kN | 621 kN |
| Moment about the edge | 2 672 of 6 135 kN·m: **0.44** | sideways, 152 of 745 kN·m: **0.20** |

The program gives the same to a thousandth beside its own ratio of the tipping, which also looks at the ground under the pressed part.

- *Conservative:* the ground under either foot is taken under the whole pair, and the worse counts. A foot wider than the beam counts only as wide as
  the beam.
- **Turned about the upright:** two legs pushed against each other across their beam give the pair no force, but a moment \\(M_z\\). Friction holds it over a quarter
  of the pressed length \\(L'\\), as under a strip pressed evenly: \\(M_{z,R} = T_{max}\,L'/4\\), and \\(M_z / M_{z,R}\\) is added to the use by the force. *Conservative:* a wide
  base holds more, and both at once lie outside the straight line between each alone. Our own definition.
- *Neutral:* the two chimneys count as one with their area.
- **NOT ON THE SAFE SIDE:** a beam that bends presses more under its legs than a stiff one. Safe together with the calculation in springs, which is always
  there too.
- **NOT ON THE SAFE SIDE,** and said: beams over a gap, or higher than the feet, give a pair no base of its own. Then only
  each foot by itself is held against its share. Safe with a beam on the ground as deep as its feet.

### Beams that are the footing

*Built 2026-12-29, in active development, not approved.* Tied two by two or all round, with beams on the ground as deep and as high as the feet and wider than the
chimneys, no pad spreads the load: the beam does, across its width \\(b\\). The frame has each beam as a line. Its width is added from what the
frame finds, in every state. Our own derivation, no published source.

**The beam tilts** with its corners, by \\(\theta\\) between theirs, and the ground under it presses more on one side. With \\(n\\) the push per metre and \\(k'\\) its springs,

\\[ m = \frac{k'\theta b^2}{12} \quad\text{while both edges press}, \qquad e = \frac{m}{n}, \qquad
\frac{p}{p_u} = \frac{n}{b\,p_u}\left(\frac{b}{b - 2e}\right)^2 \\]

and where one side is off the ground \\(e = b/2 - x/3\\) with \\(x = \sqrt{2 n b/(k'\theta)}\\) pressed. The push counts on the width that has it in its middle. There the
ground carries at least \\((b - 2e)/b\\) of the pressure it does under \\(b\\): only the share of its own weight goes with the width. *Conservative.*

- *Conservative:* the corners tilt as if the ground under them alone held all that tips them. That stays so in their own methods; the beam's ground helps in truth.

**The beam's twist is a bound**, larger than in any state:

\\[ T = |T_{frame}| + |M_{base}| + \tfrac12\, m\, c \\]

\\(M_{base}\\) is what tips the corner's base about the beam's axis, the larger of its two corners, as if the ground there took none of it; \\(c\\) the beam's clear length.
*Conservative:* so a cracked beam, which hands no twist over in the calculation, still gets links and bars for all of it.

**The corner bends about its chimney**, in the four sections at the chimney's face. In each stands what is beyond it, \\(a = (b - c_c)/2\\) wide with \\(c_c\\) the chimney's width:

- The ground below and the weights on it, as [for a pad](#the-pad).
- **Where a beam leaves**, its end: \\(M = M_{end} + V a\\), its pull, its level moment and its twist, all at once.
- **Beside a beam**, what of its end is beyond the section. Its push \\(V\\) goes evenly over the width and its twist in proportion to the distance from the middle:

\\[ M = \frac{V a^2}{2b} + \frac{12\,T}{b^3}\left(\frac{(b/2)^3 - (c_c/2)^3}{3} - \frac{c_c}{4}\left((b/2)^2 - (c_c/2)^2\right)\right) \\]

*Conservative:* in truth more of it goes straight to the chimney. Here \\(T\\) is the frame's own twist with the ground's, not the bound: the base has the rest already.

The bars of the beams that run through the corner are its bars. One that ends in the corner is held by what it has behind the chimney's near face, not behind
the corner's edge. The results stand under *Inside the concrete, pad*, where bars are given.

By hand, beams 2.4 × 1.0 m, chimneys 0.7 m, legs 6 m apart, two pulling 360 kN and two pressing 480 kN, 20 kN across on each; a pressed corner in one state, ground soft:

| | By hand |
|---|---|
| Edge: tilt 1.21 mm/m, 36.3 MN/m² below, 329 kN/m | \\(m\\) = 21.1 kN·m/m, \\(e\\) = 0.064 m, the use 1.12 times as large |
| Twist by that, 3.6 m of beam | 38 kN·m |
| Section where a beam leaves, 0.85 m from its end | 211 + 232 · 0.85 = 408 kN·m, and 58 by the ground: **467 kN·m** where its own end has 211 |

- **NOT ON THE SAFE SIDE,** and said: the chimney [punching](#the-chimney-through-a-corner) through the beam. The shear at its face is given and held against no strength.
  Safe once a design code's check is done with it.
- **NOT ON THE SAFE SIDE,** and said: a section no bars cross, as across a pair. The concrete's pull is given; it can crack at once. Safe with bars across the beam under the
  legs.
- **NOT ON THE SAFE SIDE,** and said: the pull and level moment of a beam beside a section go into the corner in its plane; not counted. Safe with links as close in the corner as beside it.
- Where no bars are given, nothing of the bending is there, and that is said. Beams on a pad that is deeper, higher or lower are no footing of their own: how they bend across their width
  is then **not calculated**, and said.

#### The chimney through a corner

A section round the chimney ends where the beams do. Beside their free edges it can be shorter than the chimney is round, with the force beside its middle. So the stress is looked
for in more sections than the one [all round the chimney](#the-pad):

- **which:** at the chimney's face, straight on to one free edge or to two of them. One that ends at three is a straight line across the last beam: that is the *shear beside the
  chimney*;
- **the stress** goes straight from side to side, \\(q = a + b x + c y\\) with x and y from the chimney's middle, so that along the section

\\[ \int q\,ds = P, \qquad \int q\,x\,ds = M_x, \qquad \int q\,y\,ds = M_y, \qquad \tau = \max|q| / d \\]

  What the force turns the section by, as it stands beside its middle, is in it. The largest counts; its length u and the distance e are given with it.

*Conservative:* the whole moment goes over as shear. Design codes count a part of it, the rest bends the corner; how the codes do it: Vargas, Lantsoght and Genikomsou,
[*Flat Slabs in Eccentric Punching Shear*](https://doi.org/10.3390/buildings12122092), Buildings 12 (2022). What the ground under the section takes is not counted either.

By hand, a corner 2.4 m wide, its chimney 1.0 m, two free edges: the section has two sides of 0.7 + 1.0 = 1.7 m, 3.4 m where the chimney is 4 m round. Its middle is 0.075 m
from the chimney's each way, and the largest \\(q = P\,(1/3.4 + 6 \cdot 0.075/1.7^2) = 0.45\,P\\) per metre. All round the chimney it is 0.25 P.

**Held against a worked example**, an edge column of 600 × 400 mm, 100 mm from the edge, d = 210 mm: 333.56 kN 113.1 mm beside the middle of 2.22 m, 0.434 · 129.89 kN·m as shear.
Printed 1.209 MPa, here 1.2095. (The slab example of the Canadian *Concrete Design Handbook*, read in Dlubal's
[verification example 9962](https://www.dlubal.com/en/downloads-and-information/examples-and-tutorials/verification-examples/009962).)

**Why it is no bound for every code.** Codes look at a section further out, where it is longer, but where the force is further beside its middle. In invented corners (beams 1.8 to 3 m, chimneys
0.5 to 1.2 m, d 0.7 to 1.1 m, the moment up to 0.6 m times the force), a section d/2 from the chimney by two codes' ways to count the moment (as that paper has them), over the stress here:

| | Over the stress here, at most | Over the stress all round the chimney |
|---|---|---|
| The section shortened by the force beside its middle, \\(1/(1+e/b)\\), as in the Model Code 2010 | 0.78 | 1.75 |
| A part of the moment as shear, as in ACI 318 | 1.13 | 2.9 |

The whole moment on that section further out would be a bound for both. It is 1.1 to 2.1 times what the second compares and 1.2 to 4.5 times the first: too much to be of use. So the note stays.

## Footings on micropiles

A pad with rows of micropiles under it: a drilled hole, a steel bar, grout, a casing round
the upper part where there is one. Source, where no other is named: FHWA NHI-05-039,
[*Micropile Design and Construction*](https://rosap.ntl.bts.gov/view/dot/50231) (2005),
chapter 5 and sample problem 1. Its table of typical bond strengths is **not** in the
program: a bond strength is always given, with where it is from, or a load test instead.

### Who takes what

**Our own definition, no published source for a footing with micropiles:** equilibrium of a
stiff pad on common springs. Each pile is a spring along its own axis, the ground under the
pad a bed with its subgrade modulus that presses and never pulls. With \\(a_i\\) the direction
of pile \\(i\\) downwards, \\(u\\) the movement of its head and \\(w\\) the settlement under the pad:

\\[ N_i = k_i\,(a_i \cdot u_i), \qquad p(x, y) = C_b \max(0, w(x, y)), \qquad
\sum_i N_i a_i + \int p\,dA = \text{load, in every direction} \\]

So pad and piles share a load by their stiffness, and **each is held against its own
resistance; the two are never added**. The piles' part goes through the next two sections,
the pad's part through [Ground under the pad](#ground-under-the-pad) and [Sliding](#sliding).

- *Conservative:* raked piles push the pad sideways, and how much of that the friction under it
  holds is not known. Both ends are solved, a base that slides and one that holds; the worse one
  counts for the piles, and for the pressure under the pad as far as the friction reaches.
  Sliding is calculated on the base that slides: the piles have then taken what they can.
- *Conservative:* the weights of the concrete and of the ground on the pad act with the load from
  the start, with the groundwater [high and low](#separate-footings): the worse counts.
- *Conservative:* the friction on the sides of the footing is not counted. It needs
  centimetres of movement, the piles millimetres.
- **NOT ON THE SAFE SIDE** for the piles: the ground under the pad takes a share for as long
  as it is as stiff as \\(C_b\\) says. Ground that settles away leaves the whole load to the
  piles. Safe by the ratio *with a pad that carries nothing*, given beside. Without a subgrade
  modulus only that one is calculated.
- **A pad that is not counted on** (`pad_carries = false`): the piles hold the whole load, and
  no share of the ground has to be shown. *Conservative* for the share only: see the next point.
- **NOT ON THE SAFE SIDE:** ground that settles round the piles drags them down (negative skin
  friction). That force comes on top of the load and is largest at the top of the bond length. The
  source has a method (section 5.17: the bond of the settling layers over the whole length above the
  bond), **not built**; it advises against raked piles there, because the ground bends them. To be
  watched in soft clay, silt and peat, under a new fill, and where the groundwater is lowered. Safe
  in ground that does not settle any more, or with that force added to the loads.
- **NOT ON THE SAFE SIDE** for the pad: a pile slips along its grout before it gives way, and
  that is not calculated. It is then softer, and the pad gets more; so does stiffer ground. Safe
  with a stiffness from a load test at that load and the highest subgrade modulus expected.
- **NOT ON THE SAFE SIDE:** each pile gives as if it stood alone. In a close group the outer
  piles take more. Safe with a factor, or with a stiffness measured on the group.
- **NOT ON THE SAFE SIDE:** the pad does not bend. In a thin one the piles nearest to the
  chimney take more. Safe with a pad as stiff as its strength asks for, checked on its own.
- **A horizontal force** goes into raked piles along their axes; upright piles take none that
  way. What is left bends the piles, and they alone have to hold it:
  [axial force and bending together](#axial-force-and-bending-together). *Sliding on the base* is
  given beside it for comparison only, with the pad's share of the push alone.
- **Piles whose axes all meet in one point** hold no moment about it: four piles splayed evenly
  from the corners take a horizontal force along their axes only at one height. Rows of two
  kinds, some raked and some upright, take both.
- **A pull with a moment on one pile, or on one row,** is not held along the axes: *no answer*.

### How much a pile gives

The force is whole down to the bond length and falls evenly to zero over it (equations 5-19 to
5-22):

\\[ k = \left[ \frac{L_c}{(EA)_c} + \frac{L_f - L_c}{(EA)_b} + \frac{L_b}{2\,(EA)_b} \right]^{-1} \\]

with \\(L_c\\) the cased length, \\(L_f\\) the length above the bond, \\(L_b\\) the bond length (a
casing that reaches into it counts with the force left there). Pulled, only steel is stiff;
pushed, the grout too where its elasticity is given. A stiffness measured in a load test counts
instead.

### What the ground holds on a pile

\\[ R_g = \sum_j \alpha_j\,\pi D_b\,L_{b,j} \\]

over the layers \\(j\\) along the bond length, \\(D_b\\) the drilled hole (equation 5-9, there with
one layer). The most a pile held in a load test counts instead of it, per direction.

**Along its own axis.** A raked pile ends metres beside its foot, and on a slope or between boreholes it stands in other
ground there. At the length \\(s\\) from its head, at \\(x(s)\\) in plan, it is

\\[ d(s) = D + s\cos\rho + z_s(x(s)) - z_s(x_\mathrm{foot}) \\]

below the surface, \\(D\\) the depth of the pad's underside, \\(\rho\\) the rake and \\(z_s\\) [the height of the
surface](#the-loads-and-the-ground). The layers are those a foot at \\(x(s)\\) would stand in. The bond is added up over them
in steps of at most 0.25 m, and compared with that in the layers straight below the foot's middle. This is geometry; it needs no
source of its own.

- *Conservative:* the lower of the two counts, for each pile by itself. One that leans uphill into deeper, better ground gets nothing
  for it.
- *Conservative:* between boreholes the lowest of three counts in each step: at its upper end, at its lower end, and straight between.
- *Conservative:* a slope without the way it falls to: the lowest of 16 ways all round.
- *Conservative:* what a pile has out of the ground, or in ground [not counted on](#the-loads-and-the-ground), holds nothing.
- **No answer** where the axis goes through a layer without a bond strength, as where one lies below the foot.
- **NOT ON THE SAFE SIDE** where a pile ends past the boreholes: the ground of the nearest place between them is carried on level. It is
  said by how far.
- How a pile [bends](#axial-force-and-bending-together) and [buckles](#buckling-in-the-ground) is calculated along its axis too.
- **NOT ON THE SAFE SIDE** where the ground gets weaker to one side: the block of ground the group lifts is still calculated in the layers
  below the foot's middle. Said with [how much a layer lies higher or lower](#the-loads-and-the-ground) at the pad's edge; safe with that
  much added to the undersides of the weaker layers.

Where the ground is level and the same everywhere both are one, and nothing changes.

- *Conservative:* the toe and the ground above the bond length hold nothing.
- **NOT ON THE SAFE SIDE:** a bond strength that is not from a load test at the site, with the
  same drilling and grouting. The source's ranges for one kind of ground and grouting go up to 1 to 3. Safe
  once tested there.
- **NOT ON THE SAFE SIDE:** piles close together hold less each. In sand the source asks for
  3 diameters between them; in soft clay it lowers the bond of a pushed group under 6 diameters
  where the pad has no firm contact. Not built. Safe with that distance.
- **NOT ON THE SAFE SIDE:** a pushed group can go down as one block or break through into
  weaker ground below (equations 5-11 to 5-15). Not built. Safe in ground that gets stronger
  with the depth.
- **NOT ON THE SAFE SIDE:** creep under a lasting force, mostly in soft and plastic clay. Safe
  with a load test that holds the load long enough.

### Steel and grout

Equations 5-23 and 5-24, the source's ultimate capacity:

\\[ R_{s,\text{pull}} = f_y (A_{bar} + A_{casing}), \qquad
R_{s,\text{push}} = 0.85 f'_c A_{grout} + f_y (A_{bar} + A_{casing}) \\]

for the cased and the uncased part; the weaker one counts with the whole force
(*conservative*). In the cased part \\(f_y\\) is the lower one of bar and casing, as in the
source's example (*conservative*). Without a grout strength only the steel carries.

- This is the axial force alone, the largest it can be. Bending takes a part of the steel: the
  next section.
- Without buckling: [the next section but one](#buckling-in-the-ground) has it.
- **NOT ON THE SAFE SIDE:** couplers, the casing's joints, the pile's hold in the pad, rust.
  Safe once they carry at least the forces given, with the steel left after its life.

### Axial force and bending together

Source: the same manual, 5.18.2 (steps 1 to 6), 5.19 and equations 5-4, 5-6 and 5-26. Now each
pile is a spring along its axis **and** a beam in the ground across it, the
[pole that bends](#a-pole-that-bends) in ground that yields. The stiff pad moves all heads at once;
six equations of equilibrium for the pad, the beams' springs softened until nothing changes. Raked
and upright piles so share the horizontal force by their stiffness. At the worst depth of the worst
pile:

\\[ \text{ratio} = \frac{N}{R_s} + \frac{M}{W f_y} \\]

\\(R_s\\) as above, for the cased and the uncased part on their own; pushed,
[what it carries where it can buckle](#buckling-in-the-ground). \\(W\\) is the casing's alone,
below it the bar's alone. This is the source's equation 5-6 without the factors in its allowable
stresses.

- *Conservative:* the piles alone hold the horizontal force and the twist: no friction under the
  pad, no ground beside it. The bed under the pad still takes its share of the push and the
  moment; the ratio without it stands beside.
- *Conservative:* **how the pad holds the heads.** `head = "fixed"`: they turn only with the pad.
  `"hinged"`: they turn freely. Not given: both, the worse counts, as the source does for the
  steel (5.18.2, step 5). **NOT ON THE SAFE SIDE** with `"fixed"` for a pile that does not reach far
  enough into the pad; the source's table 5-11 gives lengths.
- *Conservative:* **the pile's stiffness** once with its steel alone, the grout cracked, once with
  the whole grout; the worse counts. A stiff pile draws a larger moment, a soft one moves more.
  **NOT ON THE SAFE SIDE** without the grout's elasticity: only the steel is stiff then.
- *Conservative:* what the ground carries beside a pile is Broms', as for a pole, but counted from
  the pad's underside: the ground above it weighs nothing. Under a pad that lifts off, nothing
  presses there. With the ground above counted, the largest moment in the source's sample
  problem 2 came out 16 % **too small**; without it 3 % too large with a head that cannot turn, and
  2.7 times too large with one that can (benchmarks foundation-066 to 069; the source used
  another program with other springs, no measurement). The example's piles solved a second way,
  by finite differences apart from the program: within 0.1 %.
- **NOT ON THE SAFE SIDE:** the ground softens before it gives way, as for
  [a pole](#the-springs-that-yield-against-measured-piles). Said with each result.
- *Conservative:* piles close together. In the direction of the force the first row keeps 0.8 of
  the ground's push, the second 0.4, all others 0.3 (5.19.2, step 2 b, meant for 3 diameters). It is
  whole where no other pile is within 7 diameters that way and 3 across (5.19.1).
- **NOT ON THE SAFE SIDE:** piles closer than 3 diameters have less left than that. The program
  looks for the place where two piles come nearest to each other, from the heads down to the toes,
  and says the distance where it is less. Safe with 3 diameters all the way down, which the source
  asks for in all cases (5.5.1), or with a load test on the group. The same is said with what the
  ground holds on the piles, and with their buckling.
- **NOT ON THE SAFE SIDE:** the shadow is counted by the distance of the heads. Two piles that lean
  can come nearer to each other below. Every pair is looked at; where one comes nearer than at its
  heads and within 7 diameters, the nearest of those is said with the place. Safe with 7 diameters
  all the way down.
- *Conservative:* **the ground along each pile's own axis.** On a slope, between boreholes or where a layer falls by itself the
  piles are calculated twice: all in the ground below the foot's middle, and each in the ground [along its own
  axis](#what-the-ground-holds-on-a-pile), its springs and the most they carry in steps of at most 0.25 m, in each the lower of both ends. The
  worse counts. Both are needed: a pile in softer ground bends more, and one in firmer ground than the others draws more of the
  force. Where the ground is the same everywhere it is calculated once.
- *Conservative:* **a slope without the way it falls to:** the second of the two for 16 ways all round, the worst counts. It takes about eight
  times as long as with the way given (tried with fewer: the six ways nearest to the line of the push alone missed up to 0.4 %).
- **NOT ON THE SAFE SIDE:** across a raked pile the ground is taken as beside an upright one. No
  source for the difference was read. Safe with a factor, or with upright rows.
- **A push bends the pile further** as it moves aside. It is whole down to the bond length and falls
  evenly to nothing over it (as for [the movement](#how-much-a-pile-gives)); in the ratio it counts
  whole at every depth. *Conservative:* what a pull would straighten is left out.
- **A screwed casing** (`threaded = true`) counts in bending with half its wall (equation 5-26)
  wherever the largest moment lies: *conservative*, a joint need not be there. **NOT ON THE SAFE
  SIDE** where it is not said.
- **NOT ON THE SAFE SIDE:** the shear in the steel, and the pad's reinforcement round the heads. Safe once shown with the
  forces given. How [a pile goes through the pad](#a-pile-through-the-pad) is given as a stress and compared with nothing.
- **No equilibrium** means that the ground beside the piles gives way or that they buckle under
  the push: *no resistance*.

### Buckling in the ground

Source: the same manual, 5.20, equations 5-28, 5-31 and 5-32. A thin pile pushed can buckle where
the ground beside it is soft. With \\(E_s\\) the ground's springs beside the pile, N/m², and
\\(l\\) the thickness of the soft layer:

\\[ P_{cr} = \frac{\pi^2 E I}{l^2} + \frac{E_s l^2}{\pi^2} \;\ge\; 2\sqrt{E I\,E_s} \\]

The right-hand side is its least value for any \\(l\\), in even ground. Real ground has layers, a casing ends, and the
head moves with the pad. So the push is **solved for the whole pile** (our own calculation): a beam \\(E I(z)\\) on springs \\(k(z)\\) (Winkler;
M. Hetényi, *Beams on Elastic Foundation*, 1946) under a push \\(P\\),

\\[ (E I\,u'')'' + P\,u'' + k(z)\,u = 0 \\]

in the elements of [the pole that bends](#a-pole-that-bends). The pile stands as long as its stiffness with the push in it is
positive definite; the push at which it no longer is, is closed in on from both sides to a thousandth.

**Pad and piles.** First each pile alone, its head held sideways, buckles at some \\(P_{0,i}\\). Then all piles are pushed with the
same share \\(\mu\\) of that, the pad free to go aside and to tip, the load above it leaning on: 6 × 6 stiffness of the pad from what the
piles hold across and along their axes, the lower of pulled and pushed. The smallest \\(\mu\\) at which it is no longer positive definite
gives \\(P_{cr,i} = \mu P_{0,i}\\). *Conservative:* a pile pushed less than that holds the pad better, so any other
pushes, none above \\(P_{cr,i}\\), stand too.

The source's column curve then gives what a part of the pile carries, \\(R_s\\) being its steel and grout; its factor of safety is left out:

\\[ R_b = R_s\left(1 - \frac{R_s}{4 P_{cr}}\right) \text{ for } P_{cr} \ge \tfrac12 R_s,
\qquad R_b = P_{cr} \text{ below} \\]

- **The heads** turn only with the pad (`head = "fixed"`) or freely in it (`"hinged"`). *Conservative:* not given, the lower push of both counts.
  By hand, a long pile in even ground whose head turns freely in a pad that nothing else holds: \\(P_{cr} = \sqrt{E I\,E_s}\\), half of the value above; one
  whose head cannot turn buckles at the whole of it, though the pad goes aside.
- **One pile, or one row, whose heads turn freely** does not hold a pad upright. The ground under the pad is counted then, where it is given,
  **NOT ON THE SAFE SIDE**, and said; without it there is *no resistance*.
- *Conservative:* **borders not known to the centimetre.** Beside each place of a pile the softest springs up to \\(\delta\\) above and below it are taken, down to \\(\delta\\) below the
  toe, and the casing ends \\(\delta\\) higher. Lower down it only stiffens the pile. \\(\delta\\) is `borders_within` in the ground's file, 0.5 m where nobody said it. With 0 m the borders
  are taken as they are given: **NOT ON THE SAFE SIDE**, and said. In seven invented foundations on five grounds the ratio was with 0.5 m 1.05 to 1.55 times that with 0 m, with 1 m
  1.3 to 2.0 times. It need not grow with every step of \\(\delta\\) (in some with 0.25 m it was 8 % lower than with 0 m): the pushes \\(\mu P_{0,i}\\) are shared
  out differently then, and each such set is one the pad stands under.
- *Conservative:* the push is whole down to the toe, and the toe held sideways. In fact the ground takes the push off over the bond length and the toe is free; tried on
  2600 invented cases, that needed more push, but for 0.6 % at a bond length of 1 m. That is within the 1 % taken off what is found, which also covers the
  division into elements (against eight times as many: less than 0.2 %).
- *Conservative:* each part, casing or bar, is held against the push that buckles the whole pile, and never against more than \\(2\sqrt{E I\,E_s}\\) of that part in the firmest ground beside the
  pile.
- *Conservative:* only the steel is stiff; with a screwed casing half its wall (equation 5-26) all
  along.
- *Conservative:* the curve lowers the strength in firm ground too, where the source leaves
  buckling out altogether (\\(E_s\\) above its limit, equation 5-29): by a quarter at \\(P_{cr} = R_s\\).
- *Conservative:* in the ground below the foot's middle and along the pile's own axis, on a slope whose way is not given for each of 16 ways.
  A raked pile can reach a soft layer that none reaches below the foot.
- \\(E_s\\) comes from the ground's subgrade modulus over the pile's width, the same springs as for
  the bending. The source's tables of moduli by kind of ground are not built in.
- **Pulled piles** do not buckle: their steel alone counts.
- **NOT ON THE SAFE SIDE:** the ground is taken as elastic. Soft clay creeps under a lasting push;
  ground that liquefies or is washed out holds nothing. Safe with a modulus for lasting loads,
  and without such ground.
- **NOT ON THE SAFE SIDE:** through a hole in the rock a pile stands free over its height. The
  source has the column without ground for it (5.20.3), not built. Safe where none is found.
- *Conservative:* **piles in each other's shadow.** \\(E_s\\) is what is left of the ground beside
  the pile, 0.8, 0.4 or 0.3 of it as for the
  [bending](#axial-force-and-bending-together). There the force says which way; here the least for
  any way counts. The source gives these shares for a force from the side and says nothing of
  buckling.

### Pulled up, with piles

\\[ Q_u = W_c + W_g + \min\left(\sum_i \min(R_{g,i}, R_{s,i}) \cos\alpha_i,\; Q_{ug}\right),
\qquad \text{ratio} = T/Q_u \\]

\\(Q_{ug}\\) is the ground the piles stand in, lifted as one block of the sides \\(X\\) by
\\(Y\\) and the height \\(Z\\) from the toes to the pad:

- every layer with a friction angle (equation 5-17): the weight of a block that opens 1 to 4
  upwards, no strength counted. *Conservative* by the source. The layers are taken one by one;
- every layer with an undrained strength (equation 5-16): \\(2Z(X+Y)\,\overline{c_u}\\) on upright
  sides, and the weight between them. With both, the lower of the two;
- layers of both kinds: *conservative*, upright sides, the undrained strength where it is
  given, nothing elsewhere.
- *Conservative:* the block reaches down to the shortest pile and is as wide as the heads or
  the toes stand, whichever is less. Its sides stay upright where they would meet the next
  footing's block.
- **NOT ON THE SAFE SIDE** alone: all piles hold with their whole resistance at once. Under a
  moment one gives way first. So the force on each pile counts beside it.

One pile alone has no block. This \\(Q_u\\) is also what each footing holds in
[the structure as a whole](#the-structure-as-a-whole).

## The steel inside, laid out and counted

Stubs, cleats, plates, bolts and bars (2026-12-23, in active development, not approved yet). This is
**geometry, not mechanics**; the forces in what holds the leg are in
[the next section](#how-the-leg-is-held-in-the-concrete), those in concrete and bars in
[the one after](#what-the-concrete-and-its-bars-take). Nothing says that they are enough:
[not calculated](#not-calculated). No value here comes from a standard.

**Laid out** from the measures given:

- The cover \\(c\\) is the concrete over the outermost bar. Uprights of diameter \\(d\\) inside links of
  \\(d_l\\) stand with their middle \\(c + d_l + d/2\\) from the face; the second layer of a pad
  \\(c + d_1 + d_2/2\\).
- **A spacing is a most**: over a length \\(l\\) between the outermost bars there are
  \\(n = \lceil l/s \rceil + 1\\) bars, evenly.
- The bars of a pad reach to one cover from its sides; those across bent ends lie inside them.
- **Starter bars** lie inside the uprights and touch them, go into the pad in their place, and the
  uprights start on the pad.
- Uprights end one cover below the top and stand on the pad's lower bars unless a depth is given.
  Where a foot stands higher above its surface than given ([the ground under
  each foot](#the-loads-and-the-ground)), its chimney is longer, and its uprights with it.
- A stub's middle line starts at the structure's foot and goes on along the leg, or straight down. A
  cleat lies with its longer leg on the outer face of the flange, in the middle of its width.

**Clashes.** Bars, bolts and anchor bolts are round rods along the lines of their middles; stubs, cleats and
plates are bodies of flat faces cut into convex pieces. Two rods run into each other by
\\(r_1 + r_2 - a\\), \\(a\\) the least distance of their lines
(C. Ericson, *Real-Time Collision Detection*, Morgan Kaufmann 2005, section 5.1.9). A rod and a convex piece: the
least of the distance along the rod's line, which has one minimum. Two flat pieces: the least
overlap over the directions that can part them (Ericson, section 5.2.1). Said above 1 mm.

**Cover found** is the least distance from a bar's or piece's surface to a face of the concrete,
looked for every 50 mm along it and at each bend.

**Counted:**

- A bar is as long as the line of its middle. With the radius of its bends given that is a quarter of a
  circle at each right angle, for a hook half a circle. Without it the corners are sharp, *conservative* for
  the quantity: bent with a radius \\(r\\) to its middle the bar is \\((2 - \pi/2)\,r\\) shorter at each.
- What closes a link is counted where it is given; else it is missing and said.
- Weight is \\(\rho\,\pi d^2/4 \cdot l\\) with the density given; a profile's from its area and its
  library's density.
- Concrete is its outer volume, the steel in it not taken off. Formwork is every upright face, also
  those against the ground.

## How the leg is held in the concrete

What a stub's cleats, a base plate and its anchor bolts take of the loads, how they press on the
concrete and how the concrete over them is pulled (2026-12-23, in active development, not approved
yet). **Statics on the pieces [as they are laid out](#the-steel-inside-laid-out-and-counted), for
every foot under every load case**, those on feet that give too, and those with a foot at its resistance:
the ground is not judged by the last, but the leg then pulls with all the ground holds. Forces and
stresses only: **no strength is held against them**, by this program or in this text. ASCE/SEI
10-97, sections 7.4 to 7.6, looks at the same parts and has rules for them.

| Result | Governs by |
|---|---|
| pulled: the cleats and the plate of a stub, or the anchor bolts | the largest pressure on the concrete, or the most pulled bolt |
| pulled: the concrete over it | the mean pull over the cone |
| pushed | the largest pressure on the concrete |
| across | the shear of the stub; the pressure of a shear key, or the most sheared bolt |

### A stub with cleats

The force on the foot is split along the stub, \\(N\\), and across it, \\(V\\). \\(N\\) goes to the
cleats and the end plate by the area each bears with, \\(F_i = N A_i / \sum A\\). A cleat of length
\\(l\\), whose leg of thickness \\(t\\) stands out by \\(b\\), bears with \\(l\,b\\) pushed and
\\(l\,(b - t)\\) pulled.

- **The leg that stands out bends**, and then presses beside the stub only. The strip \\(u\\) is the
  one over which its root just reaches the yield strength \\(f\\):
  \\(p\,u^2/2 = f t^2/6\\) with \\(p = F/(l\,w)\\). Pulled, \\(w = u\\); pushed the thickness bears
  too, \\(w = t + u\\). With \\(k = f t^2 l / (3F)\\):
  \\[ u = k \quad\text{(pulled)}, \qquad u = \tfrac k2 + \sqrt{\tfrac{k^2}{4} + k t} \quad\text{(pushed)} \\]
  and never more than the leg has. *Conservative:* the round of its corner is not counted. ASCE 10-97
  clause 7.6.2 takes such a strip too. Without a yield strength given for it or in the section library the whole leg
  presses: **NOT ON THE SAFE SIDE**, a leg that bends presses more beside the stub.
- **Its bolts** share its force, and the moment of it about the stub's face. *Conservative:* the
  force acts in the middle of the whole leg, and the cleat is held against the stub by a pressure
  that falls off in a straight line from its edge to the bolts, so its arm is two thirds of that
  distance. What the concrete round the cleat holds is not counted.
- **Bond** on the stub's sides is not counted on: *conservative*. Where a bond is given, it takes its
  part first, over the shape stretched round the profile: **NOT ON THE SAFE SIDE**, it breaks before the
  cleats have moved enough to bear, and then they carry all of it. Safe without it.
- **NOT ON THE SAFE SIDE: the sharing itself.** It is that of a stub that does not stretch. A real one
  gives the cleat nearest to the load more, until that one or the concrete under it gives way a
  little. Safe where each can do that without breaking.
- **NOT ON THE SAFE SIDE: the middle of what bears** can lie off the stub's axis by \\(e\\), which is
  given: \\(N e\\) bends the stub and presses its side on the concrete. Not followed; nor how the shear
  \\(V\\) and the moment go from the stub into the concrete near its top. Safe once the stub is
  designed for all of it.

**No open test of a stub with cleats was found.** So cleats, concrete and bolts are each taken by
themselves on the safe side where there is a choice, and the rest is said.

### A base plate on anchor bolts

The plate is stiff. Under it a plane section of concrete that takes no pull and of bolts that take no
push, elastic as in reinforced concrete:

\\[ \int s\,dA + \sum n A_i s_i = N, \qquad \int s\,x\,dA + \sum n A_i s_i x_i = N e_x \\]

with \\(s = a + b x + c y\\), pressed above 0, and \\(n\\) the steel's modulus of elasticity over the
concrete's. The stress is the least of a convex function, so there is one answer or none; found by
Newton's steps, the integrals exact over the pressed part.

- Where the plate is pressed all over or lifted all over, \\(n\\) does not matter. Where it **opens on one
  side** both moduli are needed; without them there is no answer, and that is said.
- **NOT ON THE SAFE SIDE:** a plate that bends presses more under the pole's wall and pries its bolts.
  Safe where it is thick enough not to.
- A bolt free to stretch over its length takes a little less than a bar in concrete, and the concrete
  presses more. The bolts' tightening is not counted: a tightened bolt is pulled without a load.
- **In the thread** a bolt has less area than its shank, and the stress of the same pull is larger:
  both are given. The area is `thread_area`, the one of the bolt's data sheet. *Conservative* without it:
  0.6 of the shank's. That is the circle at the root of a thread with flanks at 60°: its sharp triangle is
  \\(H = \tfrac{\sqrt3}{2} P\\) high for the pitch \\(P\\); cut by an eighth at the crest and a sixth at the
  root, \\(d_3 = d - 2\,\tfrac{17}{24} H = d - 1.227 P\\), and
  \\((d_3/d)^2 \ge 0.6\\) up to a pitch of \\(P = d/5.5\\), coarser than the threads of usual anchor bolts.
  What breaks a thread is a little more than the circle at its root. **This holds for a 60° thread only:**
  a coil or a trapezoidal thread can cut deeper, and needs its area given. The result says so.
- **At a bolt's end** its pull presses on the area of the plate, nut or hook less the bolt's own.
- **Across** all bolts share alike, a twist by their distance from their own middle. Where that middle is
  off the leg's axis, the force across times how far it passes beside it is a twist too: two bolts 0.1 m
  apart, their middle 0.15 m off the axis, have 60 kN and 30 kN of 30 kN across, not 15 kN each (before
  2026-12-30 this was left out: **NOT ON THE SAFE SIDE** for bolts given one by one off the axis; bolts on a
  circle or in rows are always about it). Friction under the plate is not counted: *conservative*. **NOT ON THE SAFE SIDE** where the holes have play: the first bolt to
  touch takes more. One bolt by itself holds no twist: then there is no answer, and that is said (before
  2026-12-30 the twist was left out). A shear key takes all of the shear in the middle of the plate, and the
  bolts a twist of the leg only. Over the grout a bolt bends as a cantilever:
  *conservative*.

### The concrete's cone

What is pulled breaks the concrete out along a cone that rises at 45° from the edge of what bears; the
pull is taken alike over the cone's area in plan \\(A\\). *Conservative:* the cone ends at the faces of
the chimney or the block, the pad beside does not count, nor does the concrete right over what bears.
Of rows below each other the cone of each carries those above it too. Of bolts the most pulled one by
itself, the two most pulled together, and so on to all of them, over what their cones cover, once
where they cross: the largest mean counts, so that bolts that take little do not hide those that take
much.

**NOT ON THE SAFE SIDE:** where the concrete cracks along the cone, or the cone reaches a face, the
upright bars carry the pull down. [What they take](#what-the-concrete-and-its-bars-take) is given, and
[the bond they need above the cone](#how-the-bars-are-held-at-their-ends). Safe once a design code allows both.

### Anchor bolts against published tests

A bolt near a face breaks the concrete beside its end out before the cone. Hasselwander, Jirsa, Breen
and Lo tested it (*Strength and behavior of anchor bolts embedded near edges of concrete piers*,
[Research Report 29-2F](https://library.ctr.utexas.edu/digitized/TexasArchive/phase1/29-2f-ctr.pdf),
University of Texas at Austin, 1977, equation 7.2; pounds and inches):

\\[ T = 140\,A_b \sqrt{f_c'}\,\left[0.7 + \ln\frac{2C'}{D_w - D}\right] \\]

with \\(A_b\\) the net area of the end, at most \\(4D^2\\), \\(D_w\\) its width, \\(D\\) the bolt's diameter
and \\(C'\\) the concrete over the bolt. With the concrete's compressive strength given the most pulled
bolt is held against it, **for comparison only**: their 29 tests gave 1.03 times the equation in the
mean with a scatter of 0.16, so many a bolt holds less than it says; and several bolts beside each other,
or one with a shear too, held considerably less, for which the report has no rule. Bolts far from a
face go beyond the tests. Checked on one of them: a bolt of 1.75 in with a washer of 4 in, 2.5 in of
cover and 3950 psi: measured 139.8 kip, printed in the report 133.9, here 134.0.

## What the concrete and its bars take

The forces in chimney, pad, block and beams, and the stresses they make in the bars and the concrete
(2026-12-23, in active development, not approved yet). Given where bars are, for every load case, also
those on feet that give or stand at their resistance. Again **forces and stresses, and no strength held
against them**.

### The cracked section

A section stays plane, its concrete takes no pull, steel and concrete are elastic
(E. Mörsch, *Der Eisenbetonbau*, 3rd edition, Stuttgart 1908): the equations of
[the base plate](#a-base-plate-on-anchor-bolts), with bars that take a push too. Bending both ways at
once is in them. The bars are those of the drawing, where they cross the section.

- **The moduli of steel and concrete have to be given.** Without them the forces are there, the
  stresses are not. **NOT ON THE SAFE SIDE:** concrete under a load that stays gives way more, and the
  bars then take a little more. Safe with a modulus of the concrete that has this in it.
- **Without bars** the pull of whole concrete is given, \\(\sigma = 6M/(b h^2)\\) under bending alone.
  **NOT ON THE SAFE SIDE:** it can crack at once. Safe with bars.
- **No equilibrium found**: the bars cannot hold the moment and pull. Said as such, with no stress.

**Shear** goes by a truss with struts at 45° (W. Ritter, *Die Bauweise Hennebique*, Schweizerische
Bauzeitung 33, 1899; Mörsch 1908): links of area \\(A_w\\), \\(s\\) apart, over the arm \\(z\\) take
\\[ \sigma_w = \frac{V s}{A_w z} \\]
*Conservative:* they take all of it, the concrete nothing; flatter struts would need fewer. The arm is
the distance between the outermost uprights. Round links pull along the force with \\(\pi/4\\) of what
straight ones would.

### The chimney

It hangs on the pad and holds the leg: \\(z\\) below its top \\(N\\), \\(V = H\\) and
\\(M = M_0 + H z\\). Both ends are looked at.

- *Conservative:* the ground beside it takes nothing, and the stub in it does not count as steel.
- *Conservative:* its own weight counts for the pressure on the concrete, and not where it would help
  the bars.
- **NOT ON THE SAFE SIDE** where the foot is twisted about its upright axis: not in the shear.

### The pad

What sticks out beyond the chimney's face is held there. From below press the ground and the piles, from
above the pad's own weight and the ground on it. **The push on the base and its place come from the
ground's results**, for every state they look at: the water high and low, and with piles or beams each
way they share the load. Nothing is calculated a second time.

**The ground's pressure** is a plane with that push as its resultant and no pull. The methods for the
ground compare an even pressure over the effective area. That one bends the pad less. With the
resultant \\(N\\) at \\(d\\) from the pressed edge the plane reaches \\(3d\\), the even pressure
\\(2d\\), and in a section \\(c\\) from the edge

\\[ M_{plane} = \frac{N c^2}{3d}\left(1 - \frac{c}{9d}\right) \;\ge\; M_{even} = \frac{N c^2}{4d},
\qquad c \le 2d \\]

- **NOT ON THE SAFE SIDE:** stiff ground presses more under the edges of a stiff pad. Under a stiff strip on
  elastic ground that never yields, \\(p = 2N/(\pi\sqrt{B^2 - 4x^2})\\) (M. Sadowsky, *Zweidimensionale
  Probleme der Elastizitätstheorie*, Zeitschrift für angewandte Mathematik und Mechanik 8, 1928), the
  moment in the middle is \\(NB/(2\pi)\\), \\(4/\pi = 1.27\\) times the even pressure's \\(NB/8\\). Safe
  with that much more on a small load on stiff ground.
- **Pulled up or tipped more than the weights and the base hold**, the rest is held by the ground
  along the footing's sides. It is put along the pad's edges as a line load that goes straight from side
  to side. *Conservative:* nowhere does it bend the pad more.
- **Piles** push and pull the pad where they stand, with what they take along their axes and across them
  ([where they bend](#axial-force-and-bending-together)), in every way they are looked at: grout whole or gone, heads that
  turn with the pad or freely.
- **A head held in the pad hands its moment over.** It is the moment of the head's push off its middle: one that pushes up
  with \\(P\\) and turns the pad with \\(T\\) presses at \\(T/P\\) beyond it. Beyond a section at \\(s\\), out along \\(x\\),

\\[ M_{piles} = \sum_{x_i > s} \left( P_i\,(x_i - s) + \max(T_i, 0) \right) \\]

  for the lower bars, and with \\(\min(T_i, 0)\\) for the upper ones. *Conservative:* a head's moment counts for the face it
  stretches and never relieves the other. This costs steel: heads held in the pad tip it the same way as the load, so the piles on
  that side push more, and it is there that their moments relieve the lower bars. Statics alone would give no more than with
  heads that turn freely. What is left out is given beside the moment (\\(M_r\\)), as it is only there once the bars round
  the heads take it.
- **NOT ON THE SAFE SIDE here,** and said with what is missing: where the piles cannot be bent for want of a value (the
  steel's yield strength, the ground's stiffness across them), the pad has only what they take along their axes. Safe with those
  values, or with heads that turn freely.
- **What holds the footing sideways** pulls the part beyond the section, at the underside: the friction below, the same all
  over the base, or with piles what those beyond the section push outwards, if that is more. Raked piles pull a pad
  apart so even under a load straight up. *Conservative:* counted for the lower bars, not where it would help
  the upper ones.

**The width that takes it.** The moment of the pad's whole width is taken by a strip as wide as the
chimney and the pad's height on both sides, with the bars in it. *Conservative:* the bars under the
chimney do more than those near the edges, how much more only a plate would tell.

**Shear** is given twice, over the depth to the pulled bars and with no strength beside it: at the chimney's
face over the same strip, and round the chimney, its force and moment as a shear \\(q\\) that goes
straight from side to side,

\\[ q = \frac{P}{u} + \frac{M_x\,y}{\oint y^2 ds} + \frac{M_y\,x}{\oint x^2 ds}, \qquad \tau = q/d \\]

*Conservative:* what the ground right under the chimney takes is not counted, nor that a cone is wider further out. Sections that
[end at the pad's edges](#the-chimney-beside-the-pads-edges) are looked at too, and the largest counts. With beams between the feet both the leg's own load and what its
footing keeps of it are looked at.
**NOT ON THE SAFE SIDE:** uprights that end in the pad pull on the concrete round their ends, and how that hands
their pull on to the pad's own bars is not looked at. Safe where they go down to the lower bars and are bent there.

#### The chimney beside the pad's edges

*Built 2026-12-30, in active development, not approved.* All round the chimney is not always where the shear is largest: a section can go from the chimney's face straight to one edge of the pad or to two.
It is longer or shorter, and the chimney's force stands beside its middle, so \\(q\\) is found as [in a corner of beams](#the-chimney-through-a-corner). Two ways are looked at in each such section:

- **the whole force and moment** of the chimney, as if nothing held the pad within the section;
- **what is left beyond it**: less what holds the pad within the section from below (the ground's pressure, piles whose middle is there, the friction at its edges) and with the weight that lies there.

The smaller of the two counts in that section, and the largest of all sections. The second is the equilibrium of what lies within. It is more than the first only where what holds the pad stands far
out. Then it turns the section, and that is the bending of the pad, [given by itself](#the-pad).

By hand, a pad of 3 × 3 m with a chimney of 0.7 m, pushed straight down: the section that ends at two edges has two sides of 1.85 m, its middle is 0.1125 m beside the chimney's each way, and
\\(q = P\,(1/3.7 + 6 \cdot 0.1125/1.85^2) = 0.47\,P\\) per metre. All round the chimney it is 0.36 P. The program gives the same. A pad of 1.4 m, pushed, pushed with a moment, and pulled, is held against hand values too.

**Held against codes' ways.** Largest stress by the two ways to count the moment [named below](#the-chimney-through-a-corner), in sections half the depth out, over the stress here. Invented pads,
1.1 to 8 chimneys wide and up to about 1 : 2, the depth 0.25 to 1.5 chimney widths, straight and with moments up to the force times a chimney's width each way:

| What holds the pad | All round the chimney alone | With the sections to the edges |
|---|---|---|
| The ground, or the weights when it is pulled | 0.88 | 0.75 |
| Half the ground's push at the pad's edges, as under stiff clay, and the pressure here still a plane | 1.03 | 0.91 |
| Friction at the pad's edges alone, pulled | 1.21 | 0.97 |
| Piles, three quarters of the way to the edges | 1.82 | 0.92 |

So for a pad pressed on ground the section all round was a bound for both. For one that is pulled, or stands on piles, it was not. What the depth further out still leaves open is not covered by these cases: a design code judges it.

[A pile through the pad](#a-pile-through-the-pad) is looked at in the same way.

#### A pile through the pad

*Built 2026-12-30, in active development, not approved.* A pile that is pushed can go up through the pad, one that is pulled down and out of it. As for the chimney, the program gives the shear
\\(q\\) per metre of a section and \\(\tau = q/d\\), and no strength beside it. It needs no bars. Our own derivation from equilibrium, no published source.

**The sections**, at the head's face (its casing's width, or its hole's without one), round \\(D\\):

- **all round the head**, with its force \\(P\\) and, where the pad holds it, its moment \\(M\\): \\(q = P/(\pi D) + 4M/(\pi D^2)\\);
- **out to one or two of the pad's edges**, straight from the head's face, the force beside the section's middle, as [for the chimney](#the-chimney-beside-the-pads-edges);
- **round several heads at once**, all round and out to the edges. Heads count together where cracks at 45° from one and the next meet within the pad's height;
- **the same ones half the pad's height out**, where a crack at 45° is half way through. All round a head there is less there. In a section that ends at an edge the force stands farther beside
  the middle there, and that can give more.

The largest of all counts. The table's line says which it is, and round which piles. Its mean over the section, \\(\tau_m = |V|/(u\,d)\\) with all that goes through it, stands beside it: the rest is turning.

- \\(d\\) goes from the pad's underside to its upper bars for a push, from its top to the lower ones for a pull; without bars it is the pad's height.
- *Conservative:* what the ground presses within the section, and what lies on the pad there, count where they give more and not where they give less.
- *Conservative:* a moment counts whole as shear, and is left out where it would give less. A head that reaches far into the pad presses sideways against it too, which takes a part of the moment.
- *Neutral:* a section that goes under the chimney is none: what the piles there push goes into the chimney. So a pile wholly under it has a section only when it is pulled.
- **NOT ON THE SAFE SIDE,** and said: how far a head goes into the pad, and what holds a pulled one there, is not in the foundation's file. The whole height counts. Safe with \\(q\\), which is given
  too, over the height there is: from the head up, or from the plate down.
- **NOT ON THE SAFE SIDE,** and said: a head that is pushed sideways towards an edge near it can break out there. Safe with rings round the head that hold it.
- **NOT ON THE SAFE SIDE,** and said: the bars round the heads are not calculated.

By hand, a pile of 140 mm that pushes with \\(P\\) into a pad 0.5 m high: all round it \\(q = P/0.44 = 2.3\,P\\) per metre. 0.3 m from two edges of the pad, 0.25 m out from its face, the section
is 1.10 m long, the head 0.20 m beside its middle, and \\(q = 4.4\,P\\). Two such piles 0.2 m apart, far from the edges: 0.84 m round both, \\(2.4\,P\\). The program gives the same.

**Held against codes' ways.** Largest stress by the two ways [named above](#the-chimney-through-a-corner), in sections half the depth out, over the stress here. 1966 invented pads of 1.2 to 4 m with
one to seven piles of 90 to 300 mm anywhere beside the chimney, depth 0.25 to 0.9 m, pushed alike, pushed unlike, or some pulled; moments up to the force times 0.1 m:

| Sections looked at | Largest ratio | Above 1 | In the middle of all pads |
|---|---|---|---|
| All round each head alone | 8.4 | 22 % | 0.37 |
| With those out to the edges | 4.5 | 11 % | 0.36 |
| With several heads together | 1.6 | 0.7 % | 0.28 |
| With the same half the height out | 0.87 | none | 0.28 |

So all of them are needed near an edge, and together they were a bound for both ways. *Conservative:* mostly by a good deal. A thin pile has little round it at its face, and codes look further out. A design code's
own check, with \\(P\\) and \\(M\\) from here, finds less.

*Conservative*, and by the most where heads that push and heads that pull stand beside each other: the forces of the group nearly cancel, what is left stands far beside the section's middle, and
all of that turning counts as shear. In truth the pad's bending takes a part of it. The result says so in such a load case. In the example `pad-on-micropiles`, with 8 piles round a pad of 2 m, the largest stress is 28 times
the mean over its section, and about 5 times what the larger of the two codes' ways gives.

Which heads count together is found by every rectangle along the pad's sides, and turned by 45°, with the heads in it. All groups there are would take too long with many piles; on 99 of 100 of
these pads the worst of all was among those.

### A block

The ground holds it along its sides. Its largest moment and where it lies are those of
[the ground's methods](#the-largest-moment-in-the-pole), the largest of them: with the ground pressing in the proportion
of the load, or on springs. For a block 1 m wide and 3 m deep in sand, 20 kN and 60 kN·m at its top, 76.3 kN·m
instead of the 65.7 of the source's formula. A hole
for a pole counts as concrete, which is said there.

**Its shear.** Where the moment is largest the shear is 0. Below it the ground pushes the block back, and the
shear there can be several times the horizontal force at its top. It follows from where the ground presses,
\\(p(z)\\) over the width, by the equilibrium of what is above:

\\[ V(z) = H - \int_0^z p\,d\zeta, \qquad M(z) = M_0 + H z - \int_0^z p\,(z - \zeta)\,d\zeta \\]

Two pressures are looked at, both in equilibrium with the load, and the larger \\(|V|\\) counts:

- **On springs that never yield**, \\(p = C(z)\,u(z)\\), those of the [rigid
  body](#springs-in-full-equilibrium): both ways at once, with the base's part and the weight.
- **With the ground at its limits**, \\(p = \pm p_u(z)/\lambda\\), one way down to the depth the block turns
  about and the other way below: [the ground in equilibrium](#the-ground-in-equilibrium), with
  \\(\lambda\\) how many times the load it holds. *Conservative:* without the base and the friction on the sides.

With an even \\(p_u\\) over the depth \\(D\\) and a force at the surface alone, the block turns about
\\(z_0 = D/\sqrt 2\\), \\(\lambda H = (\sqrt 2 - 1)\,p_u D\\) and there

\\[ |V| = \frac{p_u z_0}{\lambda} - H = \frac{H}{\sqrt 2 - 1}\cdot\frac{1}{\sqrt 2} - H = 0.71\,H \\]

With a moment \\(M_0\\) and no force it is \\(2\,M_0/D\\) by these limits and \\(1.5\,M_0/D\\) by even springs. **The
links** take it as [in a chimney](#the-cracked-section), by the shorter of the two arms.

- **NOT ON THE SAFE SIDE:** that the real pressures lie between the two is not proved. Ground much stiffer at the
  top and at the toe than between them gives more shear. Safe with a load test, or a factor that covers it.
- **No answer** where the load is above what the ground holds, or where neither the modulus nor the strengths of
  all layers are given.

**Its bars** are held [as in a chimney](#how-the-bars-are-held-at-their-ends): up and down from the largest
moment, and in every section below it down to the block's width above its underside, with the shear there.

### Beams

The forces are those of [the frame](#footings-tied-by-beams), in each of its states, where a beam is
bent and sheared most: both moments, the axial force, both shears and the twist of one place at once.
A twist \\(T\\) goes round the area \\(A\\) within the links as in a thin tube (R. Bredt, *Kritische
Bemerkungen zur Drehungselastizität*, Zeitschrift des Vereines deutscher Ingenieure 40, 1896). With struts
at 45° it pulls each leg of a link by \\(T s/(2A)\\), and the bars along the beam by \\(T u/(2A)\\)
together, \\(u\\) the way round.

### How the bars are held at their ends

A bar that pulls with \\(F\\) where a crack crosses it has to be held by the length \\(l\\) it has beyond that.
Given is the bond on its surface that would do it, the same all along,

\\[ \tau_b = \frac{F}{\pi\,\varnothing\,l} \\]

and no limit for it: how much bond a concrete gives, what of a bend or a hook counts and how long a lap has
to be are a design code's. The largest bond over the bars, the load cases and the states of the ground is
the result.

**Laps along the bars.** The bars of a beam, a pad and a block come in limited lengths, and a longer one is made of pieces that
lie beside each other. Along that lap \\(l_p\\) one piece hands its pull over to the other, by the same formula:

\\[ \tau_b = \frac{F_{max}}{\pi\,\varnothing\,l_p} \\]

- *Conservative:* \\(F_{max}\\) is the most the bar pulls with in any section that is looked at, with what the shear adds.
  Laps placed where bars pull less need less.
- *Conservative:* without the longest piece given, every bar is taken as lapped.
- **NOT ON THE SAFE SIDE**, as long as no design code has judged it: a lap can slip, or split the concrete along the bars, before
  the steel yields. Many laps in one place, cover, room between the bars and bars across them are not looked at. Safe
  once a design code's length and rules for laps are kept.
- **NOT ON THE SAFE SIDE:** the bond is the mean over the lap. At its ends it is larger, the more so the longer the lap. Safe with a
  code's length, which has this in it.
- **Nothing given:** the bars are taken as one piece each, from end to end. **NOT ON THE SAFE SIDE**, and said with the longest of
  them. Safe with bars in one piece, or with laps shown to hold by a design code.

A bar of the length \\(L\\) in pieces of \\(l_1\\) has \\(\lceil (L - l_p)/(l_1 - l_p) \rceil - 1\\) laps. They are in the quantities, not
in the drawing.

| Bars | The section | The length beyond |
|---|---|---|
| uprights of a chimney, or its starter bars | the chimney's foot | into the pad |
| the lap of uprights and starter bars | the chimney's foot | the lap |
| uprights beside a stub or anchor bolts | the cone over what lifts the concrete | up to the bar's end |
| lower and upper bars of a pad | the chimney's face, and further out | to the bar's end |
| bars of a beam | where it meets its footing | into the footing |
| uprights of a block | its largest moment, and below it | up, and down, to the bar's end |
| lapped bars of a pad, a block, a beam | where they pull most | the lap |

**The straight part and the bent end.** The first value counts the straight part alone: *conservative*.
Beside it stands the bond with the bent end in the length. How the concrete is crushed inside a bend is not
looked at.

**The shear pulls the bars too.** In the truss with struts at 45° (Ritter 1899, Mörsch 1908) the struts
push along the member with as much as the shear force \\(V\\), and the bars on its two sides hold them apart,
half each. So the section is calculated with \\(V\\) as a pull beside its bending moment and axial force:

\\[ F \approx \frac{M}{z} + \frac{V}{2} \quad\text{with links}, \qquad
F \approx \frac{M}{z} + V \quad\text{without} \\]

Without links nothing hands the shear from one strut to the next: a crack at 45° turns about its upper end,
one arm \\(z\\) further in, where the moment is larger by \\(V z\\). That is \\(2V\\) as a pull with bars on both
sides, and in a pad the moment \\(V d\\) more, \\(d\\) the depth to its bars.
*Conservative* at a chimney's foot, a pad's section at the chimney and a beam's end: the struts fan out
there and add less.

**In a pad** the bars further out pull less and have less length left. Five sections are looked at, from the
chimney's face to where the pad sticks out by its own height. **NOT ON THE SAFE SIDE:** nearer to the edge none
is. A crack from there at 45° comes out above within the pad's height. Safe with bent ends or hooks, or with a
code's length.

**Beside the stub or the bolts** the leg's pull goes over into the uprights. What bears lifts the concrete, which
breaks along [a cone at 45°](#the-concretes-cone) from the edge of what bears. A bar \\(e\\) outside that
edge meets it \\(z_c = z_h - e\\) below the top, \\(z_h\\) the depth of what bears, and is held by what it has
above. It takes the leg's whole pull there, bent as at the depth \\(z_h\\).

- *Conservative:* a push of the leg is not counted where it would hold the bars.
- Of rows of cleats the bars above one take the pull of that row and those above it. **NOT ON THE SAFE
  SIDE:** the rows share it by their areas, and the uppermost can take more. Safe where the bars above it hold
  all of the pull.
- **No answer** where the cone goes out above the bars' ends: they do not hold the concrete. Safe with a
  longer stub or longer bolts.

**NOT ON THE SAFE SIDE**, said with each: the bond is a mean, and right beside the crack it is larger, the
more so the longer the bar is; the concrete can split along bars with little cover or room between them; all
uprights lap in the same place. Safe with a code's lengths and rules, which have these in them. Bars that are
pushed are not looked at.

### On a slope

[The push of the ground uphill](#ground-that-falls-away) goes into chimney, pad, block and beams, not into the
leg's hold. The ground is calculated with the push and without it, and keeps the worse. The steel looks at **every state of both**, each with its
own load: the one that is dropped for the ground can be the worse for a bar. If only one of the two has an
answer, none is given for the pad.

- **The chimney.** The push is a load at the leg's foot, turned back so that it is right at the underside. Higher
  up that would be too small. So the chimney's foot, and the shear round the chimney, are looked at with the real moment too: all
  that is pushed above that depth, the ground on the pad with it. *Conservative:* the pad takes part of that
  itself. At the chimney's top the moment is then too large, *conservative* as well.
- **A block.** Taken lower down the push makes its largest moment smaller. For that moment and its bars it is put at the
  surface, as for a pole. *Conservative.*
- **The beams.** The push on a beam goes half on each of its footings, and the frame is calculated with that. What it
  does to the beam between them is added as a **bound**, not calculated (our own derivation). A beam of the clear length l is
  pushed by w per metre across it; from the middle of a footing to its edge it is s. Whatever holds its ends, its
  level moment is nowhere more than \\(\hat M = w l^2/8 + w l s/2\\), that of a beam that turns freely about the middles of its
  footings. No more than that goes on to the beams that meet it there. So each beam gets on top of the frame's forces,
  each part the way that makes it larger:
  - level moment: its own \\(\hat M\\) and that of the beams across it, \\(\hat M_q\\);
  - level shear: \\(w l/2 + (\hat M + 2 \hat M_q)/l\\);
  - axial force, pulled and pushed: half of what pushes along it, and \\(2 \hat M / l_q\\) from the beams across it, \\(l_q\\) long;
  - twist: all of the push's moment about the beam's axis.

  *Conservative:* these do not act in one place, and under all beams the ground of the footing with the largest push is
  taken. The drawn moments and the table along the beams are the frame's, without this; that is said.
- **A slab's chimneys.** What is pushed above the slab, the ground on it with it, leans on its four chimneys. How they share
  it nothing says: of two behind each other the first can take it for both. Each gets **half** of it. *Conservative:* together
  twice what there is.

On 6° the worst values in the bars of a pad 2.8 m wide, 0.5 m high and 2.5 m deep rise by up to 9 %, the shear round its chimney by 18 %.

### What is left

**NOT ON THE SAFE SIDE**, said in every result: the calculation compares these stresses with no strength;
a design code's plugin can, with its factors on the loads. Nor is
[the bond the bars need](#how-the-bars-are-held-at-their-ends). Cracks and loads that come and go are not
looked at, nor how a footing takes over from the bars of its beams, nor a pad under several legs. Any of them can fail before the ground
does. Safe once a design code's strengths and rules are held against them.

## How fine it is divided

What a calculation leaves out by cutting a pole into elements, and by ending its
rounds, was measured: the same case with a quarter to eight times the elements,
and with the rounds going ten and a hundred times farther. The errors are those of
the program's own division against eight times as many. *Too low* is **not on the
safe side**.

| Loaded to | Largest moment: too low, too high | Largest shear | Movements |
|---|---|---|---|
| **Poles and single piles**, to 90 % of what they hold | 0.02 %, 0.01 % | 0.17 %, 0.03 % | 0.08 %, 0.02 % |
| to 98 % | 0.05 %, 0.04 % | 0.10 %, 0.30 % | 0.09 %, 0.14 % |
| to 99.8 % | 0.06 %, 0.12 % | 0.22 %, 0.13 % | 0.64 %, 0.34 % |
| **Piles under a pad**, to 80 % | 0.02 %, 0.01 % | 0.01 %, 0.01 % | 0.16 %, 0.02 % |
| to 98 % | 0.07 %, 0.02 % | 0.04 %, 0.08 % | 0.10 %, 0.08 % |
| **Beams of a frame** | 0.01 %, 0.01 % | 0.03 %, 0.02 % | 0.01 %, 0.01 % |

- **The cases:** invented, each kind on soft and stiff clay, loose and dense sand, rock, and with a thin hard layer, a thin soft one, and
  rock below soft ground. 288 poles and piles, from a wood pole 2 m deep to a bar 20 m long, pushed at the ground and 12 m above it,
  with and without a load down on them (242 of them stand under that load); 288 groups of piles under a pad; 861 frames.
- **The rounds** end early enough: ten and a hundred times farther changes no value
  by more than 0.03 %.
- **Close to what a pole holds** a finer division is no better: the digits run out before the rounds end. Eight
  times the elements give no answer for 18 of the 242 poles somewhere at 98 % or more. So what a pole holds was checked in three other ways:
  - With four times the elements every pole still stands at 99.8 % of it.
  - No pole that hardly bends holds more than a rigid one solved directly, by more than 0.02 %.
  - Without any elements, added up from the shifts alone, the ground balances the load to 0.1 % of it for 212 of the 242 and to 1.6 % for all
    but three. Those three, left with up to 5.5 %, turn about a point inside a thin hard layer: it need move by less than a millimetre to
    make that up.
- **The most elements** of a layer, 4000 for a pole and 400 for a beam of a frame, are
  reached only where a layer is 500 times as long as \\((EI/k)^{1/4}\\), a beam 50 times.
  Nothing built of steel or concrete is, on any ground.
- **Always:** a test divides the worst of these cases two and four times finer, and fails above 0.1 % for a force
  or a moment (0.2 % for the shear of a pile near its limit in a thin hard layer) and 0.5 % for a movement.
- The search for the slope that slides is measured [by itself](#how-the-lowest-is-searched). Structures on giving feet
  settle to 0.1 % ([there](#the-structure-on-feet-that-give)).

**What is looked at between two depths** is no matter of elements. The bars of a block are checked at 24 depths, and
where moment and shear are largest among 240: less than 0.01 % is missed.

**Pads, slabs and blocks are not divided at all: they are taken as stiff.** A pad that bends goes down
more under its chimney and less at its edge. How much that is, by our own calculation of a strip on
springs, \\(a\\) wide beside a chimney, \\(t\\) thick, \\(k\\) the ground's pressure per settlement:

| \\(a\,(3k / E t^3)^{1/4}\\) | Settlement under the chimney, over the stiff pad's | Moment at its face, over the stiff pad's |
|---|---|---|
| 0.4 | 1.00 | 1.00 |
| 0.6 | 1.02 | 0.98 |
| 0.8 | 1.06 | 0.95 |
| 1.0 | 1.14 | 0.90 |
| 1.5 | 1.48 | 0.66 |

- The moment in the pad is too large: *conservative*.
- **NOT ON THE SAFE SIDE** for the settlement, and the tilt with it, of a thin pad on hard ground. Safe with a pad so thick
  that the number is under 0.7. One 0.5 m thick that reaches 0.9 m beyond its chimney has 0.4 on
  40 MN/m³ and 1.0 on rock of 2000 MN/m³, where it hardly settles.
- A [slab under all legs](#footings-tied-by-beams) bends more than that, and it is said there.

## Pressures against the ground

The springs of a rigid block or pole never yield. Those methods give, at the
rotation they find:

- **The sides:** the largest share of the passive pressure, and the part of the
  depth where it is above 1. Looked at every hundredth of the depth, from the
  first one down, and right above and below each layer's border, where it can
  jump. Near the surface it is above 1 early. Sulzberger's
  pressure is
  \\(p(y) = C_h \tfrac{y}{h}\,|\tfrac23 h - y|\,\tan\alpha\\).
- **The base:** its largest pressure, and the push down over what the ground
  under the base carries at the place the push acts, by Vesić's factors
  (EPRI EL-2870, 1983, section 7, equations 7-2 to 7-4 and 7-26 to 7-31):

\\[ N_{ult} = B'L'\left[c N_c\left(1 + \tfrac{B'}{L'}\tfrac{N_q}{N_c}\right)
+ \tfrac12 B'\gamma' N_\gamma\left(1 - 0.4\tfrac{B'}{L'}\right)
+ q N_q\left(1 + \tfrac{B'}{L'}\tan\varphi\right)\right] \\]

with \\(B' = B - 2e_B\\), \\(L' = L - 2e_L\\). *Conservative:* no depth
factors; the lowest values from the base to its smaller side below it; the
lower of the drained and the undrained answer; a round base as the square
within it. No factor for an inclined load is needed: in these springs the sides
take the whole horizontal force. **NOT ON THE SAFE SIDE** in soft or loose
ground, where the source lowers the result by a rigidity factor: it needs the
ground's stiffness and is not built. Safe in stiff and dense ground.

- **The groundwater:** in the water a block weighs less. The share under the base is calculated with
  the water at its highest and with it down at the underside, and the worse one counts, as for
  [footings](#separate-footings): *conservative*. In clay it is the second, and the result says so.
  The rotation is calculated with the water at its highest, where less weight holds the block. A
  pole's push down is not held against anything ([not calculated](#not-calculated)).

Above 1 the ground gives way and the result says so. A share that could not be
calculated is said too.

## Not calculated

Each is said in every result where it applies, NOT ON THE SAFE SIDE: what
the ground carries under a pole pushed down, pulling out a pole or block, twist about the
vertical axis, the slope sliding as a whole unless [asked for](#the-slope-as-a-whole), the strength of the pole or the concrete. For
the last, [the largest moment](#the-largest-moment-in-the-pole) and its depth are given: it lies below the
surface and is larger than the moment there. OHL-Structure's check of a pole ends at the
ground line and does not know it. For separate footings: the strength of
pad, chimney and reinforcement, and of the leg's hold in the concrete. Where the steel is
[defined](#the-steel-inside-laid-out-and-counted) the forces and stresses are given
([the leg's hold](#how-the-leg-is-held-in-the-concrete),
[concrete and bars](#what-the-concrete-and-its-bars-take)), and what is left is said there. Also how it moves beyond what its ground
holds. For a structure on feet that do not move: what the movements do to it. For beams between footings: their strength; with their
bars given, the stresses are. For a slab: its strength. For micropiles: buckling through a hole in the rock, the group pushed down as one block, creep.

## Validation

`apps/foundations/ohl-foundation-calc/benchmarks/`, run by the crate's tests.

| Case | Published or measured | Calculated |
|---|---|---|
| Hays, worked example, 10 ft and 15 ft | 50 and 94 kips (read from a chart) | 48.7 and 92.2 |
| Pier in clay, test of 1978 | measured 137 kips | Hays 127.8, Broms 161.7 |
| Pier in clay, test of 1979 | measured 92 kips | Hays 92.8, Broms 128.8 |
| Pier in clay, test of 1977 (the pier broke) | measured 172 kips | Hays 186.1, Broms 266.9 |
| Hays, the same two equations solved apart from the program | 48.658 and 92.211 | the same |
| Pier in sand, force high up | measured 9200 lb | Broms 5523, in equilibrium 3569 |
| Driven piles in dense sand, Dunkirk DM7 and DM4 | measured 49.6 and 226 kN | Broms 19.5 and 95.6, in equilibrium 12.0 and 60.9 |
| The ground in equilibrium: sand under a moment and a force alone, by hand; one layer of clay | exact; Broms' formula | the same |
| Bearing capacity, worked example (FHWA-SA-02-054, appendix B) | 2553 + 254 B kPa | the same |
| A stiff body on springs growing with depth, force at the surface | exact | the same |
| A pole that bends: endless beam, long pole under a force, a moment, a push down; a rigid one | exact | the same |
| The same on springs growing with depth, L/T = 2, 3 and 5 | coefficients read from published curves | within 3 % |
| Drilled pier in sand, the source's own line by the same springs, 200 kips | 1.90 in | 1.90 |
| The same pier, shift at 100 and 200 kips | measured 0.55 and 1.75 in | 0.95 and 1.90 |
| Pile in dense sand (Mustang Island), 52 kN | measured 2.2 mm, 72 kN·m | 2.3 mm, 67 kN·m |
| The same pile, 207 kN, springs that never yield | measured 21.1 mm, 361 kN·m | 9.1 mm, 266 kN·m (Broms 370) |
| A stiff pole and a long one in ground that yields | exact | the same |
| The piles of Mustang Island (207 kN) and Sabine (80 kN) in ground that yields | another program, finite differences | within 0.3 % |
| Micropile of FHWA NHI-05-039, sample problem 2, head that cannot turn | another program: 3.4 mm, 37 kN·m | 3.4 mm, 38.5 kN·m |
| the same, head that turns freely | another program: 14.7 mm, 48 kN·m | 73 mm, 130 kN·m |
| Softest ground in which four casings reach their yield before they buckle (the same manual, figure 5-23) | 97, 105, 159, 71 lb/in² | within 1 % |
| Anchor bolt by a face, report 29-2F: bolt 1.75 in, washer 4 in, cover 2.5 in, 3950 psi | measured 139.8 kip, printed 133.9 | 134.0 |
| Cracked section, pad and chimney: bent, pulled and pushed, on ground and on piles; a beam's bars and links | by hand | the same |
| The push of the ground uphill in chimney and pad | by hand, and the push as a load of the structure | the same |
| The same in a slab's chimneys and in the beams | by hand | the same; the beams' level moment 3 % more, from the frame's own |
| The bounds for the beams | the frame's own calculation with the beams' end moments, 40 frames | never above the bounds |
| Poles, piles under a pad and frames with two to eight times the elements | [how fine](#how-fine-it-is-divided) | to 98 % of what they hold: forces within 0.3 %, movements within 0.2 % |
| A short pole in clay, B. B. Broms 1964: what it holds, its largest moment in ground that yields | by hand | the same; within 0.1 % |
| Ivey, worked example | 9500 lb, by trial | 9414 |
| Ivey's predictions, three sites | 9898, 2876, 15140 lb | 10257, 2898, 15097 |
| Sulzberger, sides of a round block, two depths | 182 933 and 357 292 N·m | the same, by formula and by springs |

The Dunkirk piles (R. McAdam et al., Géotechnique 70 (11), 2020, tables 1 and
3) are taken with the paper's critical-state friction angle, 32°. Suction in the
sand above the water helped them.

**The pole that bends** (beam on springs): the curves for springs growing with
the depth are Matlock's and Reese's, read in J. A. T. Ruigrok's thesis (*Laterally
Loaded Piles*, Delft, 2010, appendix A, figures 4-1 to 4-7), as is the test at
Mustang Island (Cox et al. 1974; appendix B, table 3-1). The drilled pier is
number 4 of K. Bhushan et al.,
[*Lateral Load Tests on Drilled Piers in Sand*](https://www.groupdelta.com/Papers/Lateral-Load-Tests-on-Drilled-Piers-in-Sand.pdf),
figure 8. Its springs are far softer than the ground was at small loads (2.8
times the measured shift at 50 kips) and right near its largest load. Those at
Mustang Island were found from the first part of that test itself, so its small
loads prove little; its large ones show what springs that never yield leave out.
A layered ground and a narrowing pole are tested against the equation itself.

### Separate footings against measured ones

Benchmarks foundation-050 to 065. Calculated with the earth pressure at rest and
without cohesion.

| Pulled up | Measured, mean | Calculated | |
|---|---|---|---|
| Pad 3.0 × 3.8 m in sand | 1050 kN | 802 | −24 % |
| Grillages of old towers in gravel, 7 × 7 ft | 609 kN | 437 | −28 % |
| the same, 4.75 × 5 ft | 463 kN | 305 | −34 % |
| the same, 3 × 3 ft | 142 kN | 84 | −41 % |
| Cross-shaped pad in sand with cohesion | 1440 kN | 905 | −37 % |
| the same in clayey soil | 1300 kN | 977 | −25 % |

Always below the test. Sources: S. Labocha et al. 2020, DOI
[10.22630/ASPA.2020.19.2.18](https://doi.org/10.22630/ASPA.2020.19.2.18), and 2022, DOI
[10.17512/bozpe.2022.11.04](https://doi.org/10.17512/bozpe.2022.11.04); J. P. Stewart and
F. H. Kulhawy, EPRI
[EL-6965](https://restservice.epri.com/publicdownload/EL-6965/0/Product) (1990). In the last
two pads the concrete's weight is assumed. For three pads of a published table (H. Schad,
Otto-Graf-Journal 10, 1999) the source's own formula gives 467, 776 and 928 kN; this one gives
427, 711 and 850, 8 % less.

| Pressed | Published or measured | Calculated |
|---|---|---|
| Worked example (FHWA-SA-02-054, appendix B): effective sides, pressure, sliding | 4.75 and 4.67 m, 364 kPa, 31 | the same |
| Model strip on sand, 0.15 widths off centre: share of the central load | measured 0.52 | 0.49 |
| the same, inclined 10° and 20° | measured 0.58 and 0.26 | 0.56 and 0.26 |
| the same, off centre and 20° | measured 0.141 | 0.126 |
| One width deep: off centre; 20° | measured 0.69; 0.52 | 0.60; 0.34 |

The model tests (C. Atalar et al., ICSMGE Paris 2013) compare the reductions only: a small
model carries about twice the calculated pressure. **No open full-scale test of a footing under
an eccentric or inclined load was found**, and none of a tower tipping on its four footings.

### Settlement and tilt against published and measured ones

Benchmarks foundation-070 to 076.

| | Published | Calculated |
|---|---|---|
| Mat 22 × 57.6 m (NIST GCR 12-917-21, table 7-4): load per settlement | 8.55 GN/m | 7.84, −8 % |
| the same: moment per tilt, short and long side | 1050 and 5550 GN·m | 1058 and 5556 |
| Mat 11.6 × 25.6 m (table 7-13): load per settlement | 23.5 GN/m | 21.5, −9 % |
| the same: moment per tilt | 849 and 2780 GN·m | 851 and 2784 |

For the settlement the program takes the softer of two published formulas: *conservative*.

| Square footings on sand, load that settled them 25 mm in 30 minutes | Load | Calculated |
|---|---|---|
| 3 m, two of them | 5200 and 4500 kN | 62 and 53 mm |
| 2.5 m | 3600 kN | 51 mm |
| 1.5 m | 1500 kN | 36 mm |
| 1 m | 850 kN | 30 mm |

Measured by J. L. Briaud and R. M. Gibbens,
[FHWA-RD-97-068](https://vulcanhammer.net/wp-content/uploads/2017/01/fhwa-rd-97-068.pdf) (1997),
table 5.5. Calculated with the lowest \\(E^*\\) of the dilatometer under the footings, about 26 MPa read
off figure 4.10: 1.2 to 2.5 times the measured settlement, as it is more the larger the footing and
the deeper the stiffer ground it reaches. With the modulus of the pressuremeter at the same site,
about a third, it would be three times as much: which test gives the stiffness matters more than
the method. At 150 mm the footings had carried only about twice these loads: a straight line stops
there.

**No open measured tilt of a tower's footing with the ground's stiffness was found.** The tilt
stands on the two worked examples, on hand calculations and on our own calculation of the elastic
body.

### Structures on giving feet

Tests of the crates; closed forms and published springs, **no measurement**: no open measured tower
with its feet's movements, its loads and the ground's stiffness was found.

| | Closed form or published | Calculated |
|---|---|---|
| Mat 22 × 57.6 m (NIST GCR 12-917-21, table 7-4), force per shift, long and short side | 8.81 and 9.56 GN/m | within 1 % |
| Mat 11.6 × 25.6 m (the same, table 7-13) | 22.4 and 24.0 GN/m | within 1 % |
| Beam on three feet, the middle one on a spring, from 1/1000 to 100 times the beam's own give | \\(R/(1 + 6EIc/a^3)\\) on the middle foot | within 0.1 % of the load |
| The same, each foot sinking the others too | by hand | within 0.2 % of the load |
| Stiff table on four equal springs, loaded over a corner | 3/4, 1/4, −1/4, 1/4 of the load | within 1 % of the load |
| Stiff pole on ground that turns | \\(M_0/(1 - PH/K)\\) | within 0.3 %; none once \\(PH \ge K\\) |
| Ground a million times stiffer than the structure | the structure on feet that do not move | within 10⁻⁵ of the load |
| Four bars on four pads: do they still meet at one top, in each of the 16 states? | they do | within 0.03 mm |
| Footing on four upright micropiles, pulled, pressed, tipped | \\(N/4k\\), \\(M/4ka^2\\) [above](#feet-on-micropiles) | within 10⁻³ |
| Four bars on four footings with eight micropiles each: do they meet at one top, in each of the 15 states? | they do | within 0.03 mm |
| Stiff table, 100 kN over a corner whose foot carries 60 kN | there at 0.80 of the load; then 60, 40, −40, 40 kN | at 0.79 to 0.80; within 0.2 kN |
| The same, pushed with 200 kN at 2 m, one foot holding 20 kN pulled | there at 0.40; then 20, −20, −80, 80 kN | at 0.39 to 0.40; within 0.4 kN |
| Statics of four feet 4 m apart, 60 kN pressed and 50 kN pulled each: a load over a corner, over a side | up to 110 kN; up to 400 kN·m | the same to 10⁻⁹ |
| Four tied corners, one on ground that carries less than it is asked for: what its neighbours get more, the one across less | the same force, by statics | within 0.1 kN of 900 |
| What strains a stiff body on four feet, in all 16 states | the table [above](#soft-under-one-foot-stiff-under-another) | the same |

### Beams between footings against another program and a measured frame

| | Published or other | Calculated |
|---|---|---|
| Beams without stiffness | separate footings, every method | ratios the same to 10⁻⁶, movements to 10⁻⁵ |
| Beams of endless stiffness, the frame's equations alone | one stiff body on four pads, \\(d = A/(K + 4K_t/l^2)\\) | the same to 10⁻⁷ m |
| A tower that tips, beams off the ground | the [closed formula](#footings-tied-by-beams) | the same |
| Four footings on springs, beams on the ground and off it, forces and moments both ways | the frame program of the structures (`ohl-structures-fe`), 40 parts a beam | moments and axial forces within 0.5 %, settlements and tilts 0.3 % |
| Tilt of the pulled and pressed pads of a full-scale frame on piles, the authors' own finite elements | 1.83 and 1.48 mm/m | 1.74 and 1.63 |
| The same, **measured** | **1.27 and 1.15 mm/m** | **1.97 and 1.85** |

The last two are **no benchmarks**: they do not agree, and only a test holds today's values so that a
change is seen. D. Kyung et al., [*Energies* 8 (2015), 4963](https://www.mdpi.com/1996-1073/8/6/4963),
four pads of 2.4 m on four piles each, 4.84 m apart, tied by beams 0.6 × 0.8 m and pushed with 1200 kN
15 m up. **The movements are read off its figure 9c** (a tilt to about 0.05 mm/m), the distance of the
piles off figure 8a. The movements of the pads' middles go in; their tilt is compared. Nothing was fitted.

**The measured frame does not confirm the calculation.** Its pads tilted little more than six tenths of
what is calculated, and its beams bent more between them. Against the authors' own calculation the
pulled pads tilt 5 % less and the pressed ones 11 % more, more than the reading explains. Beams that
bent as measured without cracking would each have carried about 2.9 MN, more than the 2.0 MN on a leg, so they
had cracked or given way at their ends: a reason to calculate with cracked beams too, and to give
`cracked_share` low enough. The beams' reinforcement and moments are not published. **No open measured
moment in a tie beam of a tower was found.**

### Micropiles against the manual's worked problem

The unit tests hold the equations against sample problem 1 of FHWA NHI-05-039, pages D-8 to
D-15 (its values are allowable ones: 0.55 of the yield strength, half of the bond).

| | Printed | Calculated |
|---|---|---|
| Piles of the abutment, front and rear | 559 and 191 kN | 559 and 191 |
| Cased part, pulled | 620 kN | 620 |
| Bar alone, pulled | 415 kN | 415 |
| Movement at 595 kN, cased and bonded part | 2.2 + 2.0 mm | 4.2 |

**These are worked examples, no measurements.** No measured footing on micropiles with all
its data (ground, bond, steel, forces, movements) was found in an open source. The sharing
between pad and piles is held against hand calculations only, and against a second program of
our own (a grid under the pad, another iteration) on the example with eight piles: every foot
and load case the same to five digits.

### The springs that yield against measured piles

Benchmarks foundation-036 to 049. Calculated over measured at the surface or at
the force, as measured. These cases show the distance of the method, not that it
agrees.

| Test | Load | Shift, measured → calculated | Largest moment, measured → calculated |
|---|---|---|---|
| Dense sand, Mustang Island | 22 kN | 0.6 → 0.96 mm | 22 → 28 kN·m |
| (modulus **from this same test**) | 52 kN | 2.2 → 2.3 | 72 → 67, −7 % |
| | 100 kN | 6.1 → 4.7 | 150 → 137, **−9 %** |
| | 144 kN | 11.1 → 8.3, **−26 %** | 233 → 222, −5 % |
| | 167 kN | 14.4 → 10.7 | 278 → 273, −2 % |
| | 207 kN | 21.1 → 16.1, −24 % | 361 → 370, +3 % |
| Dense sand, Arkansas River | 92 kN | 4.2 → 6.3 mm, 1.5 × | not measured |
| (modulus not from this test) | 248 kN | 14.1 → 49.5, 3.5 × | |
| Drilled pier in sand | 50 kips | 0.17 → 0.32 in, 1.9 × | not measured |
| (\\(n_h\\) 225 pci, not from this test) | 100 kips | 0.55 → 1.84, 3.3 × | |
| (\\(n_h\\) 65 pci) | 100 kips | 0.55 → 3.43, 6.2 × | |
| | 200 kips | 1.75 in → no equilibrium, \\(\lambda\\) 0.51 | |
| Soft clay, Sabine | 35 kN | 16.6 → 28 mm | 54 → 55 kN·m |
| | 80 kN | 69.6 → 77 | 155 → 141, **−9 %** |
| Clay, Lake Austin | 33 kN | 11.4 → 8.7 mm, −24 % | 44 → 36 kN·m, −19 % |
| | 105 kN | 56.1 → 29.7, **−47 %** | 150 → 119, **−20 %** |

- **Does the moment cover the measured one?** At Mustang Island from about
  200 kN on, where the ground near the surface has given way; between 52 and 167 kN
  it is 2 to 9 % too small. In both clays it is too small near the largest loads.
- Below the limits the springs are straight, the ground is not. That is the
  distance at Mustang Island and Lake Austin.
- In sand Broms' limit is low: the shift comes out too large where the ground gives
  way over much of the depth, as in the drilled pier.
- **The modulus in clay** is our own step: a straight line through half the limit
  at the shift \\(2.5\,\varepsilon_{50} B\\), the rule of the thesis' curves for
  soft clay with its table of strains (0.02 and 0.01). That rule was found at Lake
  Austin itself. The program takes the modulus from the ground's file and does not
  estimate one.
- The thesis is J. A. T. Ruigrok's (above), appendix B, sections 2.1, 2.2, 3.1 and
  3.3; the drilled pier is Bhushan's.

**No open measured test of a block foundation was found**, and no published
example with Sulzberger's base term. The base term is tested by hand, and the springs by adding the pressures up strip by strip.
