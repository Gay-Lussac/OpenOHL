# Foundations: poles in the ground and blocks

Implemented in `apps/foundations/ohl-foundation-calc` (`broms.rs`,
`hays.rs`, `ivey.rs`, `sulzberger.rs`, `springs.rs`, `bearing.rs`; what each takes from
the ground: `site.rs`, `methods.rs`). In active development, not approved
yet; pre-alpha: results must be verified by a qualified engineer.

The calculator gives resistances and rotations by published methods. It
gives **no verdict** and holds **no value of any standard**: which ratio or
rotation is allowed, the factors on loads, ground and resistance, and the
depths asked for belong to a norm plugin. The numbers in the equations below
are their sources' own.

## What is calculated

One foundation under one foot: a pole set in the ground, or a block.

| Method | Finds | For | Governs |
|---|---|---|---|
| [Broms, sand](#broms-sand) | failure | friction angle φ′ | yes |
| [Broms, clay](#broms-clay) | failure | undrained strength c_u | yes |
| [Hays, clay](#hays-clay) | failure | undrained strength c_u | yes |
| [Ivey](#ivey-for-comparison) | load at 5° rotation | round, c and φ | no, comparison |
| [Sulzberger](#sulzberger-as-published) | rotation | block, subgrade modulus | no, rotation |
| [Springs in full equilibrium](#springs-in-full-equilibrium) | rotation | both, subgrade modulus | no, rotation |

Every method runs when its values are given. One without a value it needs is
listed with the value missing; nothing is filled in. Of the failure methods
the **lowest resistance counts**, per load case. In clay that is the lower of
Broms and Hays, with both shown.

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

**Level ground.** NOT ON THE SAFE SIDE on a slope: ground falling away
resists less, and a slope can slide as a whole. Said in the result when the
slope is not zero or not given. The slope and the way it falls to
(`slope_direction`) are kept as data and enter no equation.

**Cast or filled.** The sides of a block are calculated with the values of the
ground. NOT ON THE SAFE SIDE where the pit is filled again beside it
(`contact = "backfilled"`), or where nobody said: a fill is looser. In
measured poles, gravel around the pole gave a third to under a half of the
stiffness of concrete cast in the hole (Nebraska Department of Transportation,
[report 80136](https://rosap.ntl.bts.gov/view/dot/80136), table 6.1). Safe when
cast against the ground, or with the fill's own values.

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

- *Conservative:* the factor 3 against the one full-scale test in sand
  (below): the method gives 60 % of the measured load. Cohesion is not
  counted.
- **NOT ON THE SAFE SIDE:** the force behind the toe has no depth of its own.
  In truth it needs some, which shortens the arm. With the same pressure
  turned round at a depth of rotation, a moment alone would find 59 % of the
  resistance. The factor 3 covers it in the test; that is no proof for every
  shape. Safe with a resistance factor or a load test.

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
(`subgrade_at_2m`), in proportion to the depth. \\(C_k\\) is the lower of the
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
- **NOT ON THE SAFE SIDE** for a pole: it is taken as rigid.

**With a largest rotation given** (by the user or, later, a norm plugin; there
is no default), force and moment are multiplied until the rotation reaches it,
the push down unchanged, and the ratio is one over that factor. Without one,
the rotation is given and no ratio.

## Pressures against the ground

Both spring methods give, at the rotation they find:

- **The sides:** the largest share of the passive pressure, and the part of the
  depth where it is above 1. Near the surface it is above 1 early. Sulzberger's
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

Above 1 the ground gives way and the result says so. A share that could not be
calculated is said too.

## Not calculated

Each is said in every result where it applies, NOT ON THE SAFE SIDE: what
the ground carries under a pole pushed down, pulling out, twist about the
vertical axis, sloping ground, the strength of the pole or the concrete. For
the last, the largest moment and its depth are given: it lies below the
surface and is larger than the moment there.

## Validation

`apps/foundations/ohl-foundation-calc/benchmarks/`, run by the crate's tests.

| Case | Published or measured | Calculated |
|---|---|---|
| Hays, worked example, 10 ft and 15 ft | 50 and 94 kips (read from a chart) | 48.7 and 92.2 |
| Pier in clay, test of 1978 | measured 137 kips | Hays 127.8, Broms 161.7 |
| Pier in clay, test of 1979 | measured 92 kips | Hays 92.8, Broms 128.8 |
| Pier in clay, test of 1977 (the pier broke) | measured 172 kips | Hays 186.1, Broms 266.9 |
| Hays, the same two equations solved apart from the program | 48.658 and 92.211 | the same |
| Pier in sand, force high up | measured 9200 lb | Broms 5523 |
| Driven piles in dense sand, Dunkirk DM7 and DM4 | measured 49.6 and 226 kN | Broms 19.5 and 95.6 |
| Bearing capacity, worked example (FHWA-SA-02-054, appendix B) | 2553 + 254 B kPa | the same |
| A stiff body on springs growing with depth, force at the surface | exact | the same |
| Ivey, worked example | 9500 lb, by trial | 9414 |
| Ivey's predictions, three sites | 9898, 2876, 15140 lb | 10257, 2898, 15097 |
| Sulzberger, sides of a round block, two depths | 182 933 and 357 292 N·m | the same, by formula and by springs |

The Dunkirk piles (R. McAdam et al., Géotechnique 70 (11), 2020, tables 1 and
3) are taken with the paper's critical-state friction angle, 32°. Suction in the
sand above the water helped them.

**No open measured test of a block foundation was found**, and no published
example with Sulzberger's base term. The base term is tested by hand, and the springs by adding the pressures up strip by strip.
