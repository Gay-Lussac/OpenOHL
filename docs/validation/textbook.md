# Textbook and published cases

*Built, in active development (not approved yet).* This page starts the
validation report (roadmap open point O11): the textbook cases of the
line calculations and the worked examples of CIGRE TB 324, each with its
source and tolerance. They run with every other case
(`ohl validate benchmarks`); the generated [validation report](report.md)
lists the results.

## How the references are made

Every textbook case has two independent checks:

- a **hand derivation** written out in the case's comments (`notes`):
  closed forms evaluated, or for the iterative calculations a classical
  approximation (the parabolic change-of-state cubic, the pendulum formula
  of a suspension string, the statics of two strings to one wire point) with its known error stated;
- an **independent numerical reference**,
  `benchmarks/reference/textbook_reference.py` (Python standard library
  only; run `python3 -I benchmarks/reference/textbook_reference.py`, about
  a minute). It uses none of the code's formulas: a span is the *integral* of
  its tangent \\( \mathbf F/|\mathbf F|\,(1 + |\mathbf F|/EA) \\) along
  its length, with the tension vector \\( \mathbf F(s) = \mathbf F_0 -
  \mathbf q s \\) from equilibrium, evaluated by Gauss–Legendre quadrature
  (64 nodes per piece; the script checks against 96 nodes: \\( 3\cdot
  10^{-13} \\)); the start force (and the length of an inextensible span)
  by Newton with the quadrature's own Jacobian; point loads as jumps of
  \\( \mathbf F \\); sections and line models by Newton on the free nodes'
  force balance (largest unbalanced force below \\( 10^{-6} \\) N). The
  expected values are its output to 10 significant digits.

The TB 324 cases take the brochure's printed numbers as expected values;
the same script reproduces each of them from the printed inputs.

The line-model cases use `line.section` (one section of a line file
solved by the line's solver, optionally clipped in first as the app's
*Clip in* does) and the composite-properties cases `cables.properties`;
both are adapters of the validation runner (`crates/ohl-validation/src/textbook.rs`),
the engines are unchanged.

## Tolerances

| Kind | Tolerance | Why |
|---|---|---|
| Closed forms (catenary, loads, Irvine) | \\( 10^{-8} \\) relative (\\( 10^{-9} \\) for loads) | exact; reference to \\( 10^{-12} \\) |
| Change of state, sections, line models | \\( 10^{-7} \\) relative on forces and sags, \\( 10^{-6} \\) m on positions, \\( 10^{-6} \\)° on angles | iterative solvers converging far below it (FE: \\( 10^{-9} \\) of the loads) |
| TB 324 | half a unit of the printed last digit | the brochure's rounding (tb324-016: within it since 2026-10-21, below) |
| Published cables | half a unit of the printed last digit; one place also what the rounding of the printed inputs can move it (pubcable-004, below) | the papers' rounding |

No tolerance was widened to make a case pass. One was tightened: tb324-016
from 2.5 N to the printed rounding, 0.5 N, once the wire's own weight was
conserved (2026-10-21, below).

## Cases

### Catenary (`benchmarks/sagtension/textbook-catenary.toml`)

| Case | What | Source | Tolerance |
|---|---|---|---|
| tbcat-001 | level 400 m, C = 2000 m: sag, length, tensions; the parabola is 8.34 mm (0.083 %) short on sag, 0.33 mm on length | closed form + reference | \\( 10^{-8} \\) |
| tbcat-002 | level 1000 m, C = 1000 m: the parabola 2.626 m (2.06 %) short | closed form + reference | \\( 10^{-8} \\) |
| tbcat-003 | inclined 400 m, +20 m: low point, \\( T_B - T_A = wh \\), largest sag | closed form + reference | \\( 10^{-8} \\) |
| tbcat-004 | steep 300 m, +60 m: low point 47.96 m beyond the lower support, uplift 479.7 N | closed form + reference | \\( 10^{-8} \\) |
| tbcat-005 | tension for a given sag (inverse of 001) | closed form | \\( 10^{-7} \\) |

### Change of state (`benchmarks/sagtension/textbook-change-of-state.toml`)

| Case | What | Source | Tolerance |
|---|---|---|---|
| tbcos-001 | 10 → 70 °C | parabolic cubic (−0.023 %) + reference | \\( 10^{-7} \\) |
| tbcos-002 | 12 mm glaze ice at −5 °C | parabolic cubic (−0.016 %) + reference | \\( 10^{-7} \\) |
| tbcos-003 | 600 Pa wind, resultant in the blown plane | parabolic cubic (−0.014 %) + reference | \\( 10^{-7} \\) |
| tbcos-004 | thermal sag at 150 °C | parabolic cubic (−0.044 %), slack balance + reference | \\( 10^{-7} \\) |
| tbcos-005 | inclined 300 m, +50 m, 80 °C | \\( T_B - T_A = wh \\) + reference | \\( 10^{-7} \\) |
| tbcreep-001 | creep as +25 °C (linear model), FE | equals the initial state at 35 °C to 0.003 % + reference | \\( 10^{-7} \\) |
| tbcreep-002 | the same, ruling-span method | additive strain + reference; 0.0004 % from tbcreep-001 | \\( 10^{-7} \\) |
| tbheat-001 | level 400 m, 25 kN at 10 °C → 150 °C, closed form, the weight given at 20 °C | the span's weight \\( 2\sqrt{T_{max}^2 - H^2} = w_sL_0 \\) = 6288.73 N + reference | \\( 10^{-7} \\) |
| tbheat-002 | the same, finite elements | the same weight; 0.013 N from tbheat-001 + reference | \\( 10^{-7} \\), \\( 10^{-6} \\) m |
| tbheat-003 | the same, the line's ruling-span method | the same weight; +8.28 N (the additive thermal form) + reference | \\( 10^{-7} \\), \\( 10^{-6} \\) m |
| tbwref-001 | tbcos-001 with the weight given at 20 °C (strung at 10 °C) | \\( w_s = w\,e^{10\alpha} \\) = 15.69378 N/m, parabolic cubic + reference; +1.38 N on tbcos-001 | \\( 10^{-7} \\) |
| tbwref-002 | tbheat-002 with the library wire's mass at 40 °C | \\( w_s = w\,e^{30\alpha} \\), the span's weight 6291.26 N + reference | \\( 10^{-7} \\), \\( 10^{-6} \\) m |
| tbice-001 | the span of tbcos-002 (12 mm of ice at −5 °C) by finite elements, the ice per stretched metre | the closed form (tbcos-002) to 4.2·10⁻⁷, an integration of the ice following the local stretch to 3.3·10⁻⁷ + reference | \\( 10^{-7} \\), \\( 10^{-6} \\) m |
| tbice-002 | tbice-001 with the solver option ice and wind per unstretched metre (2026-10-21, as other programs) | tbice-001's value before 2026-10-21 (42551.16 N); the supports carry the ice on the unstressed length, 8762.04 N + reference | \\( 10^{-7} \\), \\( 10^{-6} \\) m |

### Ruling span (`benchmarks/sagtension/textbook-ruling-span.toml`)

Three level spans 200/350/250 m, 3 m suspension strings, strung at 25 kN
at 10 °C. The approximation, stated: at 80 °C the exact equal-tension
section carries 18287.29 N; the classical ruling span (288.314 m) gives
18286.48 N (−0.0044 %), its parabolic cubic 18291.3 N (+0.022 %); with
the real strings (FE, clipped in) the spans carry −0.73 %, +0.26 % and
−0.37 % of it — the short spans sag more than the ruling span says. At
−20 °C: +0.16 %, −0.07 %, +0.08 %.

| Case | What | Source | Tolerance |
|---|---|---|---|
| tbrs-001 | exact equal-H section and the ruling span length | closed form \\( \sqrt{\sum S^3/\sum S} \\) + reference | \\( 10^{-7} \\), \\( 10^{-9} \\) |
| tbrs-002 | FE, 80 °C: span tensions, clamp moves, string swing (clipped in from the simplified equal-H state, which the reference assumes: the line's `solver.blocks = "equal_h"`, 2026-10-25) | \\( \Delta H = N \sin\varphi \\) at each clamp + reference | \\( 10^{-7} \\), \\( 10^{-6} \\) m/° |
| tbrs-003 | FE, −20 °C | the same | the same |
| tbrs-004 | the line's ruling-span method (one H, additive strain) | reference | \\( 10^{-7} \\) |

### Point load (`benchmarks/sagtension/textbook-point-load.toml`)

| Case | What | Source | Tolerance |
|---|---|---|---|
| tbpl-001 | level 300 m, 2 kN at mid-span: slope jump P/H | closed form \\( C[\cosh(a+b) - \cosh b] \\) + reference | \\( 10^{-8} \\) |
| tbpl-002 | inclined, 1.5 kN at 100 m | vertical balance, \\( T_B - T_A = wh \\) + jump + reference | \\( 10^{-8} \\) |

### Gap-type conductor (`benchmarks/sagtension/textbook-gap.toml`)

The bimetallic benchmark's components as a gap-type conductor (the outer strands unloaded in the stringing state), against an independent calculation by quadrature (`textbook_reference.py`, `gap`) ([theory](../theory/sagtension.md#gap-type-conductors)).

| Case | What | Reference |
|---|---|---|
| `tbgap-001` | 300 m at 28 kN at 20 °C: the stringing state, sag 6.4205 m | independent; a plain catenary by hand |
| `tbgap-002` | 60 °C: the core alone, 25 450.60 N, 7.0627 m (the same wire as a bird cage: 22 867.49 N, 7.853 m) | independent; the same from a single-material cable of the core |
| `tbgap-003` | 0 °C: both components, 31 725.72 N, 5.6673 m | independent |

### Stringing given after creep (`benchmarks/sagtension/final-stringing.toml`)

The references of the forward cases run backwards: asked for the tension an independent calculation gives after creep for a span strung initially at 25 kN, the line must find 25 kN initial ([theory](../theory/sagtension.md#stringing-given-at-a-final-condition)).

| Case | What | Reference |
|---|---|---|
| `finstr-001` | linear wire (creep as +25 °C), finite elements: 22 136.08 N after creep at 10 °C → 25 kN initial | `tbcreep-001` |
| `finstr-002` | the same by the ruling span: 22 136.17 N → 25 kN | `tbcreep-002` |
| `finstr-003` | the same given as a catenary constant after creep, C = H / w = 1410.50 m (w at 10 °C) → 25 kN | `tbcreep-001`, C by hand |
| `finstr-004` | an invented wire with stress-strain and creep curves, ruling span: 23 579.69 N after creep at 15 °C → 25 kN | `nlstate-001` |

### Creep at elevated temperature, the mechanism (`benchmarks/sagtension/hot-creep.toml`)

**Invented coefficients** — no conductor's law (none is shipped: the sources are missing, [theory](../theory/sagtension.md#creep-at-elevated-temperature)). The law, the equivalent time of strain hardening and the lengthening of a span after two stages, against an independent chain of stages and change of state (`textbook_reference.py`, `hotcreep`).

| Case | What | Reference |
|---|---|---|
| `hotcreep-001` | 300 m span after creep with 500 h at 100 °C and 100 h at 150 °C, ruling span: 14 927.54 N, 11.811 m (22 136 N without the stages) | independent, by quadrature |
| `hotcreep-002` | the same by finite elements: 14 927.44 N | independent, by quadrature |
| `hotcreep-003` | the law alone at 30 MPa held: 1114.2 µε, equivalent time 0.9652 h, 2344.7 µε | by hand |

### A constant force on a span point (`benchmarks/wirefe/point-force.toml`)

A level 300 m span at 20 kN with a constant horizontal force at mid-span, against two elastic pieces by quadrature joined at a loaded node (`textbook_reference.py`, `ptforce`) ([theory](../theory/wirefe.md#a-constant-force-across-or-along-the-line)).

| Case | What | Reference |
|---|---|---|
| `ptforce-001` | 500 N across: the point 1.848 m to the right (taut string 1.875 m), 250 N across on each support | independent, by quadrature |
| `ptforce-002` | 300 N along: the wire behind 20 150.37 N, ahead 19 850.37 N — 300 N apart | independent, by quadrature |

### Sag to limits (`benchmarks/sagtension/sag-to-limits.toml`)

The largest stringing tension of a dead-end span that keeps two tension rules (invented factors), against an independent bisection on the elastic span by quadrature (`textbook_reference.py`, `saglim`) ([theory](../theory/sagtension.md#sag-to-limits-on-the-line)).

| Case | What | Reference |
|---|---|---|
| `saglim-001` | everyday 0.25 RTS horizontal, 15 mm ice 0.40 RTS at the support: the ice rule governs, 25 347 N (to the newton) | independent bisection |
| `saglim-002` | everyday catenary constant 1400 m, the same ice rule: H = C w = 21 971 N governs | by hand; the ice usage by quadrature |

### Bimetallic conductor (`benchmarks/sagtension/textbook-bimetallic.toml`)

Linear aluminium on a linear steel core (TB 324's typical component
values), the outer strands taking no compression; knee point at 140.64 °C
by hand and by the reference.

| Case | What | Source | Tolerance |
|---|---|---|---|
| tbbim-001 | 60 °C, both components in tension | composite modulus and expansion + reference | \\( 10^{-7} \\) |
| tbbim-002 | 150 °C, the core alone | core-only strain + reference | \\( 10^{-7} \\) |
| tbbim-003 | 150 °C, the outer strands in compression without limit (the default): the composite throughout, 0.121 m more sag and 1.1 % less tension than tbbim-002 | composite strain by hand (86 µstrain longer than the core alone at 17 kN) + reference | \\( 10^{-7} \\) |

### Non-linear model: both final states and the signed set (`benchmarks/sagtension/nonlinear-states.toml`)

*2026-10-22.* The non-linear (shell/core) model on an **invented** test
cable (not a real conductor, not taken from any library or standard): the
synthetic cable of `nonlinear.toml` with its core's initial curve steeper
at zero strain (1950 MPa/%) than its final modulus (1900 MPa/%), so that
the core's set after load is **negative**, and a creep curve for the core;
neither component takes compression. Level 300 m strung at 25 kN at
15 °C; creep at 15 °C bare; the heaviest load 30 N/m at −10 °C. Expected
values from an independent re-implementation,
`benchmarks/sagtension/reference_invented_states.py` (Illinois strain
inversion, Newton on each polynomial for the zero-tension strain, Simpson
integrals, a secant root on log H); tolerance \\( 10^{-7} \\).

| Case | What | Hand check | Tolerance |
|---|---|---|---|
| nlstate-001 | 15 °C bare, the stringing case: after load governs | H initial = the known 25 kN | \\( 10^{-7} \\) |
| nlstate-002 | 50 °C bare: after load governs | — | \\( 10^{-7} \\) |
| nlstate-003 | 80 °C bare: **after creep governs** (the governing state changes with temperature) | — | \\( 10^{-7} \\) |
| nlstate-004 | the load-stretch case: **after load equals initial** (`load_final_over_initial` = 1 to \\( 10^{-6} \\), the core's negative set); after creep governs there | the final line passes through the point reached | \\( 10^{-7} \\), \\( 10^{-6} \\) |
| nlstate-005 | 25 N/m at −5 °C: after load governs | — | \\( 10^{-7} \\) |

Each case has H initially, after creep, after load, the governing final
state and its cause, and checks that no state is beyond the curves'
range. They replace the Drake-like cross-check of 2026-10-22
(`xdrake-001…009`), removed the same day by the decision: its
curves came from a library's test data whose source is not stated.

### Curves' range (`benchmarks/sagtension/nonlinear-range.toml`)

| Case | What | Source | Tolerance |
|---|---|---|---|
| nonlinear-003 | the synthetic cable, its outer curves valid to 0.2 %: at the max load case the outer strands reach 0.224 % at the supports — a warning in each of the three states | hand: the support tension's strain minus the thermal strain | exact count |
| nonlinear-004 | the same at 75 °C: 0.061 %, no warning | the same | exact count |
| nonlinear-005 | an invented soft cable (the synthetic curves' stresses a tenth) **without** `max_strain`, strained beyond 1 % at the max load case: no warning (no range given; the decision of 2026-10-22, no 1 % default) | the decision | exact count |
| nonlinear-006 | the same with `max_strain` = 1 % given on both components: a warning per component and state (6) | the strain beyond 1 % (hand estimate in the notes) | exact count |

### Tension criteria on the non-linear model (`benchmarks/sagtension/nonlinear-criteria.toml`)

The invented cable and cases above (RTS 140 kN; the limits invented, not
from any code); criteria each in a condition (initial, after creep, after
load); the stringing tension found with the permanent sets recomputed at
every trial and the governing criterion by iteration. Expected values from
`reference_invented_states.py`'s own bisection.

| Case | What | Hand check | Tolerance |
|---|---|---|---|
| nlcrit-001 | H initial at the reference case ≤ 25000 N | the limit itself | \\( 10^{-7} \\) |
| nlcrit-002 | H after creep at 15 °C ≤ 16 % RTS | proportion from nlstate-001 (23749 N, an overestimate) | \\( 10^{-7} \\) |
| nlcrit-003 | support after load at the max load case ≤ 30 % RTS | equals nlcrit-004 (after load = initial there) | \\( 10^{-7} \\) |
| nlcrit-004 | support initial at the max load case ≤ 30 % RTS | proportion from nlstate-004 (24715 N, an overestimate) | \\( 10^{-7} \\) |
| nlcrit-005 | four criteria, three conditions: after creep governs (21956.8 N), the others below their limits | proportion from nlstate-001 (an overestimate, the set grows with the tension) | \\( 10^{-7} \\), \\( 10^{-6} \\) on utilisations |

They replace the criteria cases on the Drake-like cable (removed
2026-10-22).

### Sagging outputs (`benchmarks/sagtension/sagging.toml`)

A linear wire (EA 34.64 MN, 18.9·10⁻⁶/K, 15.97 N/m) strung at 28 kN at
15 °C. Expected values from `benchmarks/sagtension/reference_sagging.py`
(other numerics: Gauss–Legendre in the arc parameter for the stopwatch,
Newton for the tangent, its own central difference); the hand derivations
are in the case notes and the [theory](../theory/sagtension.md#sagging-outputs).

| Case | What | Hand check | Tolerance |
|---|---|---|---|
| sag-001 | level 300 m: stopwatch (3 waves), dynamometer, transit 3 m below, sag per kelvin | \\( t = 2n\sqrt{8D/g} \\) (+0.03 %); \\( T = H + qy \\); \\( \sqrt a + \sqrt b = 2\sqrt D \\); the parabola's \\( dD/dt \\) (−0.2 %) | \\( 10^{-7} \\) |
| sag-002 | 300 m +50 m: dynamometer at both ends, inclined correction, transit | \\( T_B - T_A = qh \\) exactly; \\( D_{level}(1/\cos\theta - 1) \\) | \\( 10^{-7} \\) |
| sag-003 | 200/350/250 m inclined, sagged at 15 °C, clipped in at 35 °C: clipping offsets (the simplified in-the-blocks model, one H) | zero at the far dead-end; zero when clipped at the sagging temperature | \\( 10^{-7} \\) m |
| sag-004 | 300 m +40 m / 250 m −30 m over a frictionless sheave (2026-10-25): each span's H, the equal tension at the sheave, clipping offsets (`reference_sheaves.py`: Newton on both H) | \\( H_2 - H_1 = w\,(\Delta z_{low}) \\) = 158 N by the parabola (exact 157.4 N) | \\( 10^{-8} \\), \\( 10^{-7} \\) m |

### A riser (`benchmarks/wirefe/riser.toml`)

| Case | What | Hand check | Tolerance |
|---|---|---|---|
| riser-001 | a vertical riser 30 m tensioned to 5 kN at its top (2026-10-25): cut length, the bottom's tension; with that length a 10 N/m wind (`reference_riser.py`: the continuous elastic string, shot by Newton) | \\( T_{bottom} = T - wL_0 \\); \\( \delta = qL^2/8T_{mean} \\) with the bow's stretch | \\( 10^{-9} \\) (\\( 10^{-8} \\) the bottom), \\( 2\cdot10^{-3} \\) in the wind |

### Ice and wind (`benchmarks/weather/textbook-ice-wind.toml`)

| Case | What | Source | Tolerance |
|---|---|---|---|
| tbwx-001 | 12 mm glaze ice per metre | \\( \rho g \pi t (d + t) \\) | \\( 10^{-9} \\) |
| tbwx-002 | 25 mm rime (500 kg/m³) + 300 Pa on the iced diameter, blowout | closed form | \\( 10^{-9} \\) |
| tbwx-003 | bare wire in 600 Pa: blowout angle | closed form | \\( 10^{-9} \\) |

### Elastic catenary (`benchmarks/wirefe/textbook-elastic-catenary.toml`)

| Case | What | Source | Tolerance |
|---|---|---|---|
| tbirv-001 | level 400 m, \\( L_0 \\) = 400.5 m | Irvine's equations (residual < \\( 10^{-12} \\) m) + reference | \\( 10^{-8} \\) |
| tbirv-002 | inclined, vertex outside the span | Irvine + \\( T_j - T_i \approx wh(1 - \bar T/EA) \\) + reference | \\( 10^{-8} \\) |
| tbirv-003 | taut 50 m with \\( L_0 \\) < chord | Irvine + parabolic estimate + reference | \\( 10^{-8} \\) |

### Published cables (`benchmarks/wirefe/published.toml`)

Cables that several authors have computed to check their methods. The
expected values are the numbers printed in the papers. An own calculation
without OpenOHL code (`benchmarks/wirefe/reference_published.py`: the cable as
an integral along its length, Newton) checks the reading of the inputs first.

| Case | What | Printed | OpenOHL | Tolerance |
|---|---|---|---|---|
| pubcable-001 | 35.586 kN on a cable over 304.8 m: how far the loaded point moves | 5.626 m down, 0.859 m back | 5.6256; 0.8594 m | 0.0005 m |
| pubcable-002 | 308.8 m of cable of 5 kN/m between level supports 304.8 m apart: the point of half its length; the pull H, V at the far support | (152.40, −36.132) m; 1599.97, 772.000 kN | (152.400, −36.1320) m; 1599.967, 772.000 kN | half a digit |
| pubcable-003 | the far support 50 m higher | (157.16, −5.6887) m; 1844.57, 1090.30 kN | (157.162, −5.6887) m; 1844.572, 1090.300 kN | half a digit |
| pubcable-004 | the far support 100 m higher | (157.57, 33.277) m; 3179.78, 1832.56 kN | (157.565, 33.2772) m; 3179.784, 1832.564 kN | half a digit; x 6.8 mm |

**pubcable-004**, the place x: 157.56496 m, 0.04 mm outside what 157.57 can
have been rounded from. Its tolerance is 5 mm for the printed digit and 1.8 mm
for what the rounding of the printed modulus and area can move it. The printed
force H, the same as ours to six digits, says that the inputs were as printed;
the 0.04 mm are then more likely the paper's own last digits.

**pubcable-002 to 004** also tell how the weight is spread. The paper prints two
sets of places, 0.2 to 0.6 m apart in height. OpenOHL is the paper's own
element and its 512 and more straight bars: 5 kN/m per metre of *unstressed*
cable. The column of the older catenary element (−36.337 m in case A) is what
the same weight per metre of the *stretched* cable gives (−36.3369 m).

**pubcable-001**: the unstressed lengths are printed rounded, it seems to whole
feet; the case takes those that hang the point where the paper says
(121.92, −29.276) m. The middle of the cable, not used for it, then hangs at
−30.480 m, as printed.

Where the numbers were read:

- pubcable-001: A. E. Dincer, A. Demir, "Application of Smoothed Particle
  Hydrodynamics to Structural Cable Analysis", *Applied Sciences* 10(24), 2020,
  8983, [doi 10.3390/app10248983](https://doi.org/10.3390/app10248983), Tables
  1 and 2; also in A. Demir, U. Polat, "Methods for multi-segment continuous
  cable analysis", *Challenge Journal of Structural Mechanics* 9(2), 2023,
  48–54, [doi 10.20528/cjsmec.2023.02.001](https://doi.org/10.20528/cjsmec.2023.02.001),
  p. 51. The case comes from W. T. O'Brien, A. J. Francis, "Cable movements
  under two-dimensional loads", *Journal of the Structural Division ASCE* 90,
  1964, 89–123; the printed value is also that of H. B. Jayaraman, W. C.
  Knudson, "A curved element for the analysis of cable structures", *Computers
  & Structures* 14, 1981, 325–333,
  [doi 10.1016/0045-7949(81)90016-X](https://doi.org/10.1016/0045-7949(81)90016-X).
- pubcable-002 to 004: W. Li, Q. Huang, S. Chen, "A cable finite element
  formulation based on exact tension field for static nonlinear analysis of
  cable structures", 2024, [arXiv 2401.05609](https://arxiv.org/abs/2401.05609),
  p. 19–23 (Tables 1 to 4).
- O'Brien & Francis and Jayaraman & Knudson were not read themselves, only
  their results as the papers above print them.

**Published cases looked at and not used**, because an input would have been
guessed:

- *A cable whose end is moved* (A. H. Peyrot, A. M. Goulois, "Analysis of cable
  structures", *Computers and Structures* 10(5), 1979, 805–813; in Demir &
  Polat, case 2): the places of the end are only in a figure, and the printed
  modulus does not fit the results. With the end moved in steps of 20 m and
  3·10⁷ N for EA our calculation gives four of the five printed rows; both are
  guesses.
- *A cable over two rollers* (Demir & Polat, case 3): with the inputs printed the
  middle span hangs 25.728 m down by our calculation, printed 25.867 m by the
  authors' two methods and 25.925 m by a third program. With 40 K of warming,
  which the paper does not mention, it would be 25.869 m: an input seems to be
  missing.
- *Cable nets* (the plane net and the saddle net of the literature): no open page
  read gives the coordinates of their nodes.
- *Sag tables of short spans between tension strings, a section of five spans*
  (M. Kampik, P. Kubek, B. Krupanek, R. Bogacz, "Sag and Tension Calculations
  for High-Voltage Overhead Line Conductors", *Energies* 17(12), 2024, 2967,
  [doi 10.3390/en17122967](https://doi.org/10.3390/en17122967)): the article
  gives neither the conductor's modulus nor its expansion.

### Insulators and blowout (`benchmarks/wirefe/textbook-insulators.toml`)

| Case | What | Source | Tolerance |
|---|---|---|---|
| tbins-001 | dead-end span blown out by \\( \arctan(qd/w) \\) = 41.741° | exact plane of the load + reference | \\( 10^{-7} \\), \\( 10^{-6} \\) m |
| tbins-002 | suspension string 3 m, 800 N, 0.4 m² in 500 Pa: 36.86° | pendulum formula (40.10°) corrected for the chords' skew + reference | \\( 10^{-7} \\), \\( 10^{-6} \\) m/° |
| tbins-003 | Two strings to one wire point in still air | \\( V / (2\cos\beta) \\) + reference | \\( 10^{-7} \\) |
| tbins-004 | The same two strings in 300 Pa, both taut | two-bar statics + reference | \\( 10^{-7} \\) |
| tbins-005 | The same in 1000 Pa: the lee string slack, the wire point on the other | pendulum on one string + reference | \\( 10^{-7} \\), \\( 10^{-6} \\) m |

### CIGRE TB 324 (`benchmarks/sagtension/cigre-tb324.toml`)

| Case | Brochure | Printed | Tolerance |
|---|---|---|---|
| tb324-001 | sec. 2.1–2.4 p. 11–15 | sag 6.420 m, length 300.366 m, \\( T = H + wD \\) | 0.0005 m, 0.5 N |
| tb324-002 | sec. 2.3 p. 13 | 7.241 m ↔ 24.8 kN | 50 N |
| tb324-003…010 | sec. 2.7, Table 2 p. 20 (and the example p. 19) | low point, both support tensions for h = 5…40 m, uplift from 30 m | 0.005 m, 0.5 N |
| tb324-011 | sec. 2.5 p. 16–17 | 2 m, 100 kg dead-end strings: sag 6.45 m | 0.005 m |
| tb324-012 | sec. 5.2.3–5.2.4 p. 37–39 | Drake: \\( E_{AS} \\) = 74 GPa, \\( \alpha_{AS} \\) | \\( 10^{-4} \\) (eq. (19)–(20) evaluated) |
| tb324-013 | sec. 5.2.1 p. 35 | A1-37 at 12 kN: 506 µstrain | 0.5 µstrain |
| tb324-014 | sec. 6.1 p. 57 | 430 Pa on 26.1 mm: 11.2 N/m, resultant 15.6 N/m | 0.05 N/m |
| tb324-015 | sec. 6.1 p. 57 | initial sag 8.0 m | 0.05 m |
| tb324-016 | sec. 6.1 p. 57–58 | linear elastic under wind: H = 20745 N, sag 8.5 m | 0.5 N (see below), 0.05 m |

Two cases need a word:

- **tb324-012**: the brochure prints \\( E_{AS} \\) = 74 GPa and
  \\( \alpha_{AS} \\) = 18.84·10⁻⁶/K, the latter evaluated with the
  rounded 74 GPa. Its equations with its printed inputs give 73.956 GPa
  and 18.851·10⁻⁶/K; the case checks these.
- **tb324-016**: the brochure's linear model stretches the wire by its
  horizontal tension, additively; OpenOHL by its mean tension,
  multiplicatively ([Sag-tension](../theory/sagtension.md#thermal-strain-two-forms-in-use)),
  and keeps the wire's own weight (10.89 N/m per metre of unstressed
  wire; of the printed 15.6 N/m resultant the rest is wind,
  \\( \sqrt{15.6^2 - 10.89^2} \\) = 11.170 N/m, given as the input `wind`).
  The reference reproduces the brochure's 20745 N with its model
  (20744.73 N) and gives 20745.36 N with OpenOHL's: 0.62 N from the
  brochure's model, 0.36 N from the printed value. The tolerance is the
  printed rounding, 0.5 N. Before 2026-10-21 OpenOHL gave 20742.77 N
  (its weight then grew with the stretch) and the tolerance was 2.5 N
  (the rounding plus that 2.0 N difference).

**Not used** (the brochure's text is not copied; the reasons):

- *Table 3 and Fig. 13* (sec. 3.1, p. 23–25: 250 m and 350 m dead-end
  spans of Drake strung at 35 kN at 15 °C, at 100 °C 21177 N and
  24670 N): the brochure's own linear Drake data (sec. 5.2.3–5.2.4) give
  19703 N and 23560 N (7 % and 4.5 % lower); the elongation model behind the
  table is not stated, so its inputs are incomplete. The tilt of the
  string that follows depends on these tensions. The table may rest on a
  non-linear (initial-curve) model; it becomes a case only once
  curves are provided from an admissible source (2026-10-22).
- *Table 4* (sec. 3.2, p. 27): the stringing tension of the two spans is
  not given (the dead-end tensions at 100 °C, 17.1 and 19.9 kN, are not
  those of Table 3).
- *Fig. 15* (p. 24–25: 20 cm of tilt balance 580 N): read from a graph;
  OpenOHL solves the equilibrium rather than taking a tilt; the moment
  balance is the one tbins-002 and tbrs-002 check.
- *sec. 5.3* (component tensions with 300 µstrain of aluminium set): no
  calculation of OpenOHL takes a plastic strain of the outer strands
  alone; the linear models take creep as a stretch of the whole wire.
- *sec. 6.2* (SPE model, Fig. 28): a graphical solution, and its
  installation stress (48 MPa, which gives the printed 8.0 m sag) and its
  "28.0 kN" disagree. Read as 48 MPa, the reference and OpenOHL agree
  with each other (19.88 kN, 9.04 m at 15 °C; 15.63 kN, 11.49 m at 100 °C)
  but not with the figure's readings (20.1 kN, 8.95 m; 15.9 kN, 11.3 m:
  1–2 % and 0.19 m), whose reading accuracy is unknown.
- *sec. 6.3, Tables 5, 6, 12, 14, 15* (EPE model, knee points, sensitivity
  studies): they need the conductors' stress-strain and creep curves,
  which the brochure does not give (graphs and a program's output).
- *sec. 2.5* clamps with bending stiffness, armour rods and a deflecting
  structure: not modelled (the structure's flexibility is roadmap point O7).
- *sec. 5.4.3* (creep formula, 649 µstrain): OpenOHL takes creep from
  curves or as a temperature shift, not from that formula.

### Thermal rating, CIGRE TB 601 (`benchmarks/thermal/ratings.toml`)

The worked examples of CIGRE Technical Brochure 601 (2014), *Guide for
thermal rating calculations of overhead lines*, Annex E. Their inputs and
printed results were read in the acceptance tests of Statnett's open program
[linerate](https://github.com/statnett/linerate) (MIT licence, commit
b38ddfc), not in the brochure; the program itself is not used. Method:
[Thermal rating](../theory/thermal.md#cigre-tb-601-and-tb-207).

| Case | What | Printed | OpenOHL | Tolerance |
|---|---|---|---|---|
| thermal-009 | example A: Drake at 100 °C, 40 °C air, 0.61 m/s at 60°, June sun | convection 77.6, radiation 39.1, sun 27.2 W/m; 976 A | 77.67, 39.08, 27.21 W/m; 976.4 A | 0.1; 0.05; 0.05 W/m; 0.5 A |
| thermal-010 | example B: Drake at 100 °C, 20 °C air, 1.66 m/s at 80°, 500 m up, October sun, clearness 0.5 | 172.1, 54, 13.7 W/m; 1504 A | 172.18, 54.00, 13.68 W/m; 1504.3 A | the same |
| thermal-011 | the example with changing weather, its steady start: 802 A at night | 42.01 °C | 42.007 °C | 0.005 °C |

Half a unit of the printed digit, for the convection a whole one (the
brochure works with rounded steps). Example B's span slopes by 10°, which
OpenOHL's rating does not take: its sun and current are computed level, with
3 October as day 276 (an ordinary year). That reading gives the printed
digits; as day 277 (2016, linerate's date) the sun is 13.54 W/m, and with the
slope 12.7 or 14.7 W/m. Example A is the firm check of the sun, B a weaker one.
Example A showed that OpenOHL weighted the sky's diffuse light as TB 207
does, not as TB 601: corrected 2026-12-26 ([Thermal
rating](../theory/thermal.md#cigre-tb-601-and-tb-207)).

### Line parameters (`benchmarks/electrical/published.toml`, `earth-return.toml`)

Calculations `electrical.parameters` (the phase matrices of parallel wires,
earth wires reduced out, sequence values) and `electrical.earth_return`
(the earth return term between two wires); adapters in
`crates/ohl-validation/src/electrical.rs`. Methods: [Line
parameters](../theory/line-parameters.md).

| Case | Source | Printed | Tolerance |
|---|---|---|---|
| electrical-001 | W. H. Kersting, *Distribution System Modeling and Analysis*, Ex. 4.1, as printed in T. Overbye, ECEN 667 Lecture 4 (Texas A&M, 2019), slide 16 | the 3×3 phase impedance matrix, Ω/mile (Carson's first terms, neutral reduced out) | 0.0002 Ω/mile |
| electrical-002 | the same, slides 20–21 | the reduced potential coefficients (mile/µF) and four capacitances (µF/mile) | 0.15 %; 0.00008 µF/mile |
| electrical-003 | the same matrix's symmetrical components (reference script) | z1, z0, z2 (no published sequence values found) | 0.0006 Ω/mile |
| electrical-004 | T. Overbye, ECEN 667 Lecture 4 (2019), slides 7–8 | triple bundles, transposed: R = 0.02 Ω/km, L = 9.63e-7 H/m, C = 1.17e-11 F/m | the printed figures (0.5 %) |
| electrical-010…016 | Carson's integral by quadrature (`reference_electrical.py`) | the earth term, a = 0.02…28 | \( 10^{-6} \) (\( 10^{-5} \) above a = 15) |
| electrical-020, 021 | the complex depth's closed form (`reference_electrical.py`) | its earth term | \( 10^{-6} \) |

The geometry of Kersting's example is taken from the distances the slides
print and the IEEE test feeders' spacing ID-500 (phase c 7.0 ft from a);
reproducing all twelve matrix values within their rounding confirms it.
Two of the slides' printed capacitances (cc, bc) are not the inverse of
their own printed potential coefficients and are left out. The slide of
electrical-004, like textbooks, averages the potential coefficients over
the transposition (equal charges along the line); the program averages the
capacitances (the stretches in parallel at one voltage), 1.4 % higher on
that line — the case checks the textbook's value, computed from the
program's own matrices.

### Magnetic field (`benchmarks/electrical/magnetic.toml`)

Calculations `electrical.magnetic_segments` (straight finite segments,
the program's closed form of Biot–Savart, phasors) and
`electrical.magnetic_2d` (infinite straight parallel conductors); adapters
in `crates/ohl-validation/src/electrical.rs`. Methods: [Magnetic
field](../theory/magnetic-field.md).

| Case | Source | Printed | Tolerance |
|---|---|---|---|
| electrical-030 | closed form μ0 I/(2π d) | one infinite conductor, 1000 A at 10 m: 20 µT (2D) | \( 10^{-12} \) |
| electrical-031 | the same | a 200 km segment at 10 m | \( 10^{-8} \) |
| electrical-032, 033 | Biot–Savart integrated by quadrature (`reference_magnetic.py`) | a segment seen beyond its end; an oblique one: components and B | \( 10^{-9} \) |
| electrical-034 | the same, the ellipse by sampling the cycle | a sagging wire in three pieces beside a second phase at −120°: components, B, the cycle's largest value | \( 10^{-8} \) |
| electrical-035 | the three conductors' closed forms summed (`reference_magnetic.py`) | a balanced flat line near it: B, the largest value | \( 10^{-9} \)–\( 10^{-8} \) |
| electrical-036, 037 | the far field √3 μ0 I s/(2π d²) | a balanced flat line at 4 km and 8 km (a quarter: 1/d²) | \( 10^{-4} \) |
| electrical-074, 075 | each conductor's μ0 I/(2π d) added as phasors, by hand | a net current (2026-11-11): three conductors of 100 A in phase at 500 m (0.12 µT, as 1/d); a flat line with 5 % more current in one phase at 4 km — 13.5 times the balanced line's value there | \( 10^{-9} \) |

No openly published field profile with all its inputs was found yet (to
look for: IEC 62110's examples, CIGRE brochures, papers with
measurements).

### The 2D fields against hvlbuzz (`benchmarks/electrical/hvlbuzz.toml`)

Calculation `electrical.fields_2d`: the electric field strength (the
program's charges, \( q = P^{-1} V \) with a bundle as its equivalent
wire, and line charges with their images) and the magnetic flux density
(its 2D model, subconductor by subconductor) on a profile 1 m above the
ground, ±50 m every 5 m, from inputs as hvlbuzz takes them. Reference:
**hvlbuzz — *HVLBuzz 2.0* by Michael Kefeder, Gerhard Bräunlich and Joel Winiger (the authors its `Cargo.toml` names), © FKH, Switzerland ([fkh.ch](https://fkh.ch)); source [gitlab.com/fkh-ch/emc](https://gitlab.com/fkh-ch/emc); documentation [fkh-ch.gitlab.io/emc/hvlbuzz/index.html](https://fkh-ch.gitlab.io/emc/hvlbuzz/index.html); GNU General Public License version 3** (its `LICENSE` file and README badge; built from its repository on
2026-10-29), an independent, open-source program — used here with thanks
to its authors and FKH, whose program helped the maintainer understand these
calculations — a charge simulation with 12
line charges round every subconductor, Biot–Savart — run on the project
files in `benchmarks/electrical/hvlbuzz/` (2026-10-29; its profiles kept
beside them, `reference_hvlbuzz.py` writes the cases; induced currents in
the earth wires neglected in both).

| Case | Cross-section | Agreement | Tolerance |
|---|---|---|---|
| electrical-050 | one 380 kV circuit, flat (−9, 0, 9 m at 20 m), two-conductor bundles 0.4 m, 1000 A | E within 0.12 % (one charge per bundle against twelve per subconductor), B to hvlbuzz's last digits | E 0.2 %, B \( 10^{-7} \) |
| electrical-051 | a 110 kV double circuit, phases one above another (±5 m, 22/27/32 m), 1000 A | E within 0.003 %, B to the last digits | the same |
| electrical-052 | the same with an earth wire (0, 38 m) at earth potential | E within 0.003 % | the same |

Only 2D: hvlbuzz computes a cross-section; the 3D model's agreement with
the 2D one on long straight spans is tested in the crate. The line's own
2D profile is tested against hvlbuzz too (2026-10-31, a crate test): the
example double circuit at the middle of T1–T2, hvlbuzz's project and
profile in `benchmarks/electrical/hvlbuzz/D-example-double-circuit-T1-T2*`
— within 0.2 % at every point; the 3D profile's largest value within 2 %
(0.6–0.8 %: the 2D/3D methods differ).

### The conductor surface gradient (`benchmarks/electrical/gradient.toml`, `hvlbuzz-gradient.toml`)

Calculations `electrical.cylinder_gradient` (a cylinder over a
conducting plane, or two at opposite voltages in free space) and
`electrical.surface_gradient_2d` (a cross-section, inputs as hvlbuzz
takes them): the [conductor surface gradient](../theory/surface-gradient.md)
by the program's charge simulation (8 line charges at 0.3 r in every
subconductor by default), 2026-11-04.

**Exact closed forms** (`reference_gradient.py`, no OpenOHL code): the
cylinder over the plane as one line charge at \( d = \sqrt{h^2 - r^2} \)
and its image (bipolar coordinates), the largest and smallest surface
gradient and where.

| Case | Geometry | Agreement | Tolerance |
|---|---|---|---|
| electrical-069 | 31.8 mm wire at 20 m, 231 kV | largest +6.5e-5, smallest −1.6e-5, at −90° | 0.1 % |
| electrical-070 | 0.5 m cylinder at 2 m, 100 kV | +2.2e-4, +4.2e-6 | 0.1 % |
| electrical-071 | two 0.1 m cylinders 0.6 m apart, ±10 kV, free space | +3.0e-4, −3.6e-5 | 0.1 % |

**Against hvlbuzz** (the reference above; its bundle tables of
2026-11-04 in `benchmarks/electrical/hvlbuzz/*_bundle_n*.csv`,
`reference_hvlbuzz.py gradient` writes the cases): its charge simulation
with 360 charges (`n_contour` 360, the average maximum) and its
Markt–Mengele path (`n_contour` 2) on the three cross-sections above.

| Case | Cross-section | Agreement | Tolerance |
|---|---|---|---|
| electrical-066 | A, 380 kV, two-conductor bundles | average maximum +8.3e-5; Markt–Mengele −2.4e-4 to −4.8e-4 (each program's bundle charge) | 2e-4; 1e-3 |
| electrical-067 | B, 110 kV double circuit | +3.4e-5 to +5.6e-5; Markt–Mengele within 1e-6 | the same |
| electrical-068 | C, B with an earth wire | +3.4e-5 to +6.9e-5 (the earth wire too); within 2e-6 | the same |
| electrical-072, -073 | A and C with 64 charges | +3.9e-6 on every wire | 2e-5 |

Every case also checks the simulation's potential error between the
collocation points (below 1e-4 of the largest voltage).

### Lightning shielding (`benchmarks/electrical/lightning.toml`)

Calculation `electrical.lightning_cut`: one phase in one cross-section
of the [lightning shielding check](../theory/lightning-shielding.md) —
the shielding angle it needs, or by the rolling sphere whether it is
exposed and r_max, the largest striking distance still reaching it —
against the classical constructions computed on their own by
`benchmarks/electrical/reference_lightning.py` (no OpenOHL code): over
level ground the sphere resting on the ground (its centre at β·r) and
touching the shielding wire reaches the phase while that centre lies
within r of it; r_max where it is exactly r away (electrogeometric
model: Young, Clayton and Hileman 1963; Armstrong and Whitehead 1968).

| Case | Cross-section | Checked | Tolerance |
|---|---|---|---|
| electrical-060 | one shielding wire at 32 m, a phase 5 m out and 8 m below, β = 1 | r_max, exposed at r = 30 m | 2 cm (the program halves to 1 cm) |
| electrical-061 | the same, β = 0.8 | the same | the same |
| electrical-062 | a shielding wire at 40 m, a bundle of radius 0.25 m 6 m out and 10 m below | r_max to its surface, covered at r = 45 m | the same |
| electrical-063 | two shielding wires 12 m apart at 35 m, the outer phase 3 m outside the right one | r_max as with that wire alone, exposed at 40 m | the same |
| electrical-064 | the same wires, a phase of radius 0.2 m 3 m out and 8 m below | the angle needed to its far side, within 25° | exact |
| electrical-065 | the middle phase between them, 6 m below | 45°, covered by the inner 45° | exact |

The exact test itself is compared in the crate with a brute force over
a 5 cm grid of sphere centres (two shielding wires, sloping ground). No
other program's shielding results or published shielding failure study
with all its inputs were compared yet.

### Member capacities by ASCE 10-97 (`benchmarks/structures-fe/asce10.toml`)

Calculation `structures.fe` (output `usage_m`), on invented single bars
(10 cm², \\( r = 2.236 \\) cm, \\( r_v = 1.414 \\) cm, their steel given with 210 GPa,
strength factor 1; the capacities with the standard's own 200 GPa, since
2026-12-24). The expected usages are the force over the capacity
computed by hand from the published member formulas of ASCE 10-97,
*Design of Latticed Steel Transmission Structures* (ASCE), metric form
([theory](../theory/asce10.md)); each case's
notes give L/r, KL/r, \\( F_{cr} \\) and the capacity. Tolerance
\\( 10^{-9} \\) (closed forms).

| Case | What |
|---|---|
| asce10-001 | concentric, L/r 212 (curve 4): the Euler stress |
| asce10-002 | both ends eccentric, L/r 106, f_y 235 MPa (curve 3) on the parabola |
| asce10-003 | one end eccentric (curve 2), length ratio 0.5 about the minor axis, w/t 14 above the limit |
| asce10-004 | L/r 177 restrained at both ends (curve 6), w/t 25 (elastic local buckling) |
| asce10-005 | tension: net section (one leg, 0.9), bolt shear, bearing — bolt shear governs |
| asce10-006 | compression of a short bolted bar: bolt shear below the column |
| asce10-007 | compression without design data: the assumptions on the safe side (curve 3) |
| asce10-008 | tension without design data: the gross section |
| asce10-009 | tension of an angle without bolts or holes in its data: a bolt hole in each leg (the default 20 mm bolt's standard hole, punched) until the bolts are known (2026-11-24) |
| asce10-010 | bearing of a built-up member (two plies) at member level: one ply's thickness until the plate between is defined (2026-11-24) |
| asce10-011 | tension of an angle without bolts in its data: OpenOHL's default bolt, the largest of the structure's library its leg's usual gauge takes (an L 40×4: M12, the M16's rolled edge not kept), its hole in each leg (2026-11-26; input `bolts`, the library) |
| asce10-012 | the same without a bolt library: the structure's most used bolt (2026-11-26) |

The cases are not published worked examples; the
method was also compared, privately, with a tower design program's
capacities on a real line's towers (theory page).

Torsional and torsional-flexural buckling (2026-11-03): the unit test
the plugin `asce10`'s `tests::standard_examples_15_and_16` (the core's `asce10::tests` until 2026-11-18) reproduces the standard's
own worked Examples 15 and 16 (Appendix B, 60° angles: r_t 1.33 in,
r_tf 1.21 in, KL/r_tf 88.8, F_a 26.7 ksi; K'/r_tf 0.878 with mixed ends,
using the printed inputs). `torsional_buckling_by_profile` checks which
profiles take which clause, and `ohl_sections`'
`shear_centre_and_warping` the thin-walled properties against hand
values.

### Connection capacities (`benchmarks/structures-fe/joint-capacities.toml`)

Calculations `structures.joint_groups` and `structures.joint_parts` (output
`usage_<i>`, one case, strength factor 1; `structures.bolt_distances` since
2026-11-24: outputs `end_m`, `spacing_m`, `edge_m`, `bolt_force_n`;
`structures.welds` since 2026-11-25: a weld with its sides through the
plugin's `joint-check-welds`, output `usage_<i>`; `structures.member_bolt_distances`
since 2026-11-26: a member end of a structure through OpenOHL's own basis,
outputs `end_m`, `spacing_m`, `edge_m`, `sheared`): invented bolt groups and plate
parts sent to the bundled plugins (`asce10`, `sia263`) as a structure's run
sends them; the expected usages worked out line by line in
`benchmarks/structures-fe/reference_joint_capacities.py` from the methods of
the theory pages ([joint groups](../theory/joint-groups.md),
[joint plates](../theory/joint-plates.md)) with the values the plugins take
(2026-11-23, stage 5 of the joint details). Tolerance \( 10^{-9} \).

| Case | What |
|---|---|
| joints-001 | bolt shear, one plane: 0.62 f_ub on the root area (ASCE 10-97 4.3.2) |
| joints-002 | the same, two planes |
| joints-003 | bearing on a thin ply, 1.5 F_u d t (4.4) |
| joints-004 | the end distance along the bolt's force not kept (4.5.1) |
| joints-005 | a bolt in tension with prying (the T-stub of Struik and de Back): the flange's bending governs |
| joints-006 | the same with a stiff flange: the bolt's tension with its prying force governs (4.3.3) |
| joints-007 | block shear of a plate round a bolt line (Eq. 3.10-1 applied to the plate) |
| joints-008 | a gusset plate in compression as a strut of Whitmore's width (an assumption on the safe side) |
| joints-009 | a fillet weld with the moment of its force about its middle (SIA 263 (87), (88)) |
| joints-010 | a fillet weld bent about its seam: over 100 % |
| joints-011 | bolt shear by SIA 263 Table 16 (73), grade 8.8 |
| joints-012 | the same, the grade not given: (74) |
| joints-013 | the edge distance square to the bolt's force not kept (4.5.3, a rolled edge) |
| joints-014 | a plate torn out towards its side edge (Eq. 3.10-1) |
| joints-015 | minimum distances without an analysis: the force per bolt capped by its bearing (4.4), a rolled edge (4.5.1, 4.5.2, Eq. 4.5-6; 2026-11-24, calculation `structures.bolt_distances`) |
| joints-016 | the same, a sheared edge (Eq. 4.5-7) |
| joints-017 | the same in a thick leg: the bolt's shear capacity (4.3.2) below its bearing governs |
| joints-018 | one fillet bent about its seam: its throat bent across, elastic (SIA 263 (87); 2026-11-25, calculation `structures.welds`): over 100 % |
| joints-019 | two fillets, the moment about the seam a couple across the thinner plate |
| joints-020 | the sides not known: the worse of one fillet and two |
| joints-021 | two fillets without a length given: each the seam's length |
| joints-022 | a member end's minimum distances through OpenOHL's basis (2026-11-26, calculation `structures.member_bolt_distances`): a rolled angle's own leg, its toe rolled (Eq. 4.5-6) |
| joints-023 | the same, its connection saying `rolled_edge = false`: sheared (Eq. 4.5-7) |
| joints-024 | the same bolt in a plate: a plate's edge sheared, as before |

The members' connection capacities were also compared, privately, with a
tower design program's on a real line's towers (163 690 members): bolt shear
and bearing agree within 1 % on all but a few hundred members, the net section
is 1.3 % lower (the punched hole); 100 members were higher than the program's
(members without holes given, built-up members' bearing) — questions
in the roadmap (O19), decided 2026-11-23: since 2026-11-24 (a hole in each
leg of an angle without bolts in its data, one ply's thickness in a built-up
member's bearing until the plate between is defined) none is (built, in
active development); the same rules make about 15 600 members lower than the
program's, which counts both plies where it knows the plate between or takes
no hole where its data give none (roadmap O19).

## What the cases showed

- The code agreed with every independent reference to the tolerances
  above. One first disagreement (tbpl-002, 0.09 mm of sag) was a sign
  error in the reference script's search for the largest sag of a loaded
  span, found by the derivation now in the case's notes; the code was
  right.
- **The weight of a heated span** (found by these cases, corrected
  2026-10-21 by decision; see
  [Finite-element wire systems](../theory/wirefe.md#elastic-catenary-element)
  and [Sag-tension](../theory/sagtension.md#the-wires-own-weight-is-conserved)):
  in the finite elements a span's unstressed length grew by
  \\( e^{\alpha\Delta t} \\) and its load stayed per unit of that
  length, so a hot span weighed more (and a cold one less) by
  \\( e^{\alpha\Delta t} - 1 \\): for the textbook wire strung at
  10 °C, +0.04 % on H at 70 °C, +0.17 % at 150 °C (sag +7 mm and +13 mm),
  −0.04 % at −20 °C. The closed form and the ruling-span method took the
  weight per metre of stretched wire, so their spans grew heavier with
  every lengthening, thermal or elastic (+0.25 % of weight at 150 °C).
  Every calculation now keeps the wire's weight (per metre of unstressed
  wire at the stringing temperature); the cases check that value, to the
  same tolerances as before, and tbheat-001…003 check it by hand (the
  supports carry \\( wL_0 \\)).
- **The weight's temperature and the ice per stretched metre**
  (decided 2026-10-21; [Sag-tension](../theory/sagtension.md#the-weight-from-the-data-sheet),
  [Finite-element wire systems](../theory/wirefe.md#elastic-catenary-element)):
  a wire's mass per metre is its data sheet's at its reference
  temperature (20 °C unless given), so strung at 10 °C the textbook wire
  weighs 15.69378 N/m per metre (+0.020 %); the line-model cases take it
  so (the engine-level cases keep their weight as given at their known
  state, tbwref-001 and tbheat-001 give it at 20 °C). The finite elements
  carried the ice and wind per unstressed metre, \\( T/EA \\) (10⁻³)
  too little: an iced 300 m span 0.047 % low in tension (tbice-001), two strings
  to one wire point in 1000 Pa 0.075 % (tbins-005). Every changed case's previous value is
  in its notes; the line-model cases moved by up to +0.075 % (wind and
  ice) and +0.02 % (still air), the references from the reference
  scripts, the tolerances unchanged. The finite elements now spread the
  ice and wind evenly at each element's mean stretch: 3.3·10⁻⁷ from an
  integration of the ice following the local stretch on tbice-001, and
  4.2·10⁻⁷ from the closed form, which spreads the own weight evenly
  instead (stated as a Simplification). With it, the closed form and the finite
  elements agree to \\( 10^{-6} \\) on a single span, and the FE and RS
  creep cases to 0.0004 % (0.008 % before).
- The textbook model differences are as documented: the ruling-span
  method's additive thermal strain (+0.028 % on H at 80 °C in tbrs-004),
  the elastic wire's weight per unstressed metre (tb324-011: 5 mm less
  sag than the inextensible catenary at 28 kN).

- **The non-linear model** (2026-10-22, found with a cross-check since
  removed; now `nlstate-004` above): a core whose initial curve is steeper than its final modulus
  had its permanent set clamped at zero, so after load the final tension
  was not the initial at the load-stretch case (−0.14 %); the set is now
  signed. A slack cable's zero-tension strain (every component without
  compression) was the search bracket's end; it is now where the cable
  starts to carry tension (−0.03 % to +0.04 % on the cases' initial tensions).
  Neither changed any earlier case (the synthetic cable's sets are
  positive and its core takes compression).

## Not covered yet

Time-based creep (not modelled). For the wires, no openly readable published
case with all of its inputs was found for:

- **a conductor's measured stress-strain curves** taken through a change of
  state (the non-linear cases use synthetic and invented curves);
- **unequal ice on a real line of several spans** (`spancases`, `spanrules`:
  invented sections against our own independent calculation);
- **bundles** (subconductors with unequal loads, the bundle's twist) and
  **jumpers**;
- **a cable net**, and **a measured line** compared with its calculation, all of its data given.

A wire running freely over a sheave (a section in the blocks) against a
published case is **open**: 500 m of cable over a pulley on a level slot has
three balances (Li, Huang & Chen, as above, p. 27–31). From a start near each,
the solver gives the printed places, lengths and tensions of all three, but the
middle one is unstable and the solver takes it for a stable one, also from starts
farther away. It needs a span that sags more than about a third of its width.

Also not covered: the temperatures in changing weather of TB 601's Annex E
(only their start is a case). Line parameters: no openly
published worked example of Carson's full series (only the first terms
in the distribution examples) nor of sequence impedances with their
inputs was found; those are checked against Carson's integral by
quadrature and against the transform of a published matrix.
