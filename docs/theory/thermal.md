# Thermal rating

Implemented in `crates/ohl-thermal`, from the published equations of
IEEE Std 738-2012 and CIGRE Technical Brochures 601 (2014) and 207 (2002).
Clause and equation numbers below refer to those documents; the text of the
standards is not reproduced.

In OHL-Design: Checks › Thermal rating… — its four pages, setting by
setting: [Thermal rating](../user-guide/thermal-rating.md); the ambient
case file and the command line: [Thermal rating (.ohlta)](../user-guide/thermal.md).

## Heat balance

Per unit length of conductor, with a uniform conductor temperature
\\( T \\) (no radial difference between core and surface):

\\[ m c_p \frac{dT}{dt} = P_J + P_S - P_C - P_R \\]

- **Joule heating** \\( P_J = I^2 R_{ac}(T) \\). \\( R_{ac} \\) comes from
  the wire library's `[cable.electrical] ac_resistance`: linear between the
  two nearest temperatures given, extrapolated on the same line beyond them
  (IEEE 738 clause 4.4.4; skin and magnetic effects are in the AC values).
  A single value \\( R(T_1) \\) is scaled with the temperature coefficient
  \\( \alpha_{20} \\) of the wire's current-carrying material,
  \\( R(T) = R(T_1)\,(1 + \alpha_{20}(T - 20))/(1 + \alpha_{20}(T_1 - 20)) \\):
  0.00403 /K for aluminium and its alloys (AAC, AAAC, ACSR, ACSS, ACAR,
  ACCC, and OPGW, whose outer wires are aluminium alloy or aluminium-clad),
  0.0045 /K for steel wire. A wire type of kind `other` or `adss` has no known
  coefficient and needs two temperatures. Holding a single value constant
  instead would understate the hot resistance by about a quarter for an
  aluminium conductor rated at 100 °C — the 20 °C value held: \( R_{100}/R_{20} =
  1 + 0.00403 \times 80 = 1.322 \), so it is 24 % low (1 − 1/1.322) — and
  overstate the ampacity.
  **Simplification:** the resistance is linear in temperature, also
  extrapolated beyond the values given; either way, small within the
  usual range. Exact: AC resistances given at the temperatures used.
- **Solar heating** \\( P_S \\) (below).
- **Convective cooling** \\( P_C \\): forced by the wind, or natural in still
  air — the larger governs.
- **Radiative cooling** \\( P_R = \pi D \sigma \varepsilon
  [(T+273)^4 - (T_a+273)^4] \\); IEEE writes the same with
  \\( 17.8 = \pi\sigma\cdot10^8 \\) (eq. 7a).

![A conductor cut across with Joule heating inside, solar heating, convective cooling by the wind and radiative cooling; the balance equation and, in plan, the wind's angle to the conductor axis](../images/theory/heat-balance.svg)

*The heat balance per unit length: Joule and solar heating against convective and radiative cooling.*

In steady state the left side is zero. The **ampacity** for a maximum
temperature \\( T_{max} \\) is then closed-form,
\\( I = \sqrt{(P_C + P_R - P_S)/R_{ac}(T_{max})} \\) (none when the sun alone
heats the conductor beyond \\( T_{max} \\)). The **temperature for a current**
is found by bisection between the air temperature (net heat gain ≥ 0) and a
temperature where the conductor loses more than it gains (found by doubling
the rise, at most 2000 °C above the air), to \\( 10^{-6} \\) °C. Exit clauses:
200 iterations and 1 s; it takes about 60 iterations (microseconds).

The **transient** after a step of current integrates the full equation by
fourth-order Runge–Kutta, by default in 10 s steps (the thermal time
constant of overhead conductors is several minutes, so the step error is far
below 0.01 °C; halving it changes the result by less than 10⁻³ °C in the
tests). One iteration per step; exit clauses: the number of steps + 1 and
10 s. The last step is shortened to end at the duration.
The heat capacity \\( m c_p \\) is estimated from the wire's components
(aluminium outer wires 955 J/(kg·K), steel core 476 J/(kg·K), with IEEE 738's
temperature coefficients; steel outer wires for a steel wire, and rough
typical values, 1000 J/(kg·K), for the composite core of ACCC; the wire's
mass shared between them by area × density) unless given; for Drake this gives 1306 J/(m·K), against about
1310 J/(m·K) in the IEEE example.
**Simplification:** that estimate of the heat capacity (transient only).
A lower heat capacity heats the conductor faster after a step of current;
the estimate can be off either way for cores of other materials. Exact:
the wire's heat capacity given.

## IEEE Std 738-2012

Air properties at the film temperature \\( T_{film} = (T + T_a)/2 \\):
dynamic viscosity (eq. 13a), density at the conductor elevation \\( H_e \\)
(eq. 14a), thermal conductivity (eq. 15a).

**Forced convection** — the larger of the low and high Reynolds number
forms (eqs. 3a, 3b),

\\[ q_{c1} = K_{angle}\,[1.01 + 1.35\,N_{Re}^{0.52}]\,k_f\,(T - T_a), \qquad
    q_{c2} = K_{angle}\,0.754\,N_{Re}^{0.6}\,k_f\,(T - T_a), \\]

with \\( N_{Re} = D\rho_f V_w/\mu_f \\) and the wind direction factor
\\( K_{angle} = 1.194 - \cos\varphi + 0.194\cos 2\varphi + 0.368\sin 2\varphi \\)
for the angle φ between wind and conductor axis (eq. 4a; 1 across, 0.388
along). The formula is meant for 0–90°, so any angle given (negative, or
beyond 90° or 360°) is first folded to the acute angle between the wind and
the axis, \\( \varphi' = \arccos|\cos\varphi| \\): 180° is wind along the line,
270° across it. The CIGRE angle factor below uses the same folded angle. **Natural convection** \\( q_{cn} = 3.645\,\rho_f^{0.5} D^{0.75}
(T - T_a)^{1.25} \\) (eq. 5a). The largest of the three is used.

**Solar heating** \\( q_s = \alpha\,Q_{se}\,\sin\theta\,D \\) (eq. 8): the
total heat flux \\( Q_s \\) is a sixth-degree polynomial of the solar altitude
for a clear or an industrial atmosphere (eq. 18, Table 4), times the
elevation factor \\( 1 + 1.148\cdot10^{-4}H_e - 1.108\cdot10^{-8}H_e^2 \\)
(eq. 20). The angle θ between the beam and the conductor:
\\( \cos\theta = \cos H_c \cos(Z_c - Z_l) \\) (eq. 9).

## Solar position

From the latitude φ, day of the year N and local solar time
(IEEE 738 eqs. 16–17; CIGRE TB 601 section 3.3): declination
\\( \delta = A\sin(360°(284 + N)/365) \\) with \\( A = 23.46° \\) (IEEE) or
23.3° (CIGRE), hour angle \\( \omega = 15°(t - 12) \\), altitude
\\( \sin H_c = \cos\varphi\cos\delta\cos\omega + \sin\varphi\sin\delta \\),
azimuth \\( Z_c = C + \arctan\chi \\),
\\( \chi = \sin\omega/(\sin\varphi\cos\omega - \cos\varphi\tan\delta) \\), the
constant C of IEEE's table being the quadrant `atan2` picks. Without a line
azimuth the beam is taken across the conductor (θ = 90°, the most heating).
**Conservative:** with no line azimuth, the sun shines square to the
conductor, the most solar heating for its altitude: the ampacity is lower
and the temperature higher than for any real line direction. Exact: the
line's azimuth given.
Instead of the sun's position, a case may give the irradiance on the
conductor directly (`solar_flux`): \\( P_S = \alpha\,S\,D \\) by every method.

## CIGRE TB 601 and TB 207

Convection with Nusselt numbers, \\( P_C = \pi\lambda_f (T - T_a)\,Nu \\):

- **forced, across the conductor** \\( Nu_{90} = B\,Re^n \\), Morgan's
  coefficients: \\( Re \le 2650 \\): B = 0.641, n = 0.471; above, for a surface
  roughness \\( R_s = d/(2(D-d)) \le 0.05 \\): 0.178, 0.633; otherwise 0.048,
  0.800 (d: outer wire diameter; default \\( R_s = 0.1 \\), round outer wires);
- **wind angle** δ: \\( Nu_\delta = Nu_{90}(A_1 + B_1\sin^{m_1}\delta) \\), with
  0.42, 0.68, 1.08 up to 24° and 0.42, 0.58, 0.90 above;
- **natural** \\( Nu_{nat} = A_2(Gr\,Pr)^{m_2} \\): 1.02, 0.148 below
  \\( Gr\,Pr = 10^2 \\); 0.850, 0.188 up to \\( 10^4 \\); 0.480, 0.250 above
  (extrapolated past \\( 10^6 \\));
- **low wind** (below 0.5 m/s): TB 601 takes at least \\( 0.55\,Nu_{90} \\),
  TB 207 at least the Nusselt number at δ = 45°.

The largest of forced, low-wind and natural is used. Reynolds numbers below
100 use the first range of the table.

Air properties: TB 601 — quadratic thermal conductivity and dynamic
viscosity in \\( T_{film} \\), density at elevation (the IEEE formula),
\\( Pr = c_f\mu_f/\lambda_f \\) with \\( c_f = 1005 \\) J/(kg·K); TB 207 — linear
conductivity \\( 2.42\cdot10^{-2} + 7.2\cdot10^{-5}T_f \\), kinematic viscosity
\\( 1.32\cdot10^{-5} + 9.5\cdot10^{-8}T_f \\) divided by the relative density
\\( e^{-1.16\cdot10^{-4}y} \\), \\( Pr = 0.715 - 2.5\cdot10^{-4}T_f \\).

**Solar heating**, \\( P_S = \alpha_s I_T D \\) with

\\[ I_T = I_B\left(\sin\eta + \tfrac{\pi}{2}F\sin H_s\right) + I_d\left(1 + \tfrac{\pi}{2}F\right)
\quad\text{(TB 601)}, \\]
\\[ I_T = I_B\left(\sin\eta + \tfrac{\pi}{2}F\sin H_s\right) + I_d\,\tfrac{\pi}{2}(1 + F)
\quad\text{(TB 207)}, \\]

the direct beam \\( I_B \\) on a surface normal to it, the diffuse sky
radiation \\( I_d \\) on a horizontal surface and the ground albedo F
(default 0.1): the beam on the conductor, the sky over its upper half and
the light reflected by the ground over its lower half.

*Source.* The first is equation 9, p. 18, of CIGRE Technical Brochure 601
(2014), *Guide for thermal rating calculations of overhead lines*; the
second equation 47, p. 38, of CIGRE Technical Brochure 207 (2002),
*Thermal behaviour of overhead conductors*. Both were read in the source of
Statnett's open program
[linerate](https://github.com/statnett/linerate) (MIT licence, commit
b38ddfc), which names equation and page, not in the brochures themselves.
The results printed in TB 601's Annex E for its example A, read in
linerate's tests, confirm the first: 27.2 W/m of sun and 976 A
(27.21 W/m and 976.4 A by the formula; the second would give 28.61 W/m and
968.8 A).

**What the two differ in:** only the weight of the sky's diffuse light. TB
207 takes it as coming evenly from the whole sky, which over the conductor's
round upper half gives π/2 times \\( I_d D \\); TB 601 counts it once,
\\( I_d D \\). At a clear summer noon that is 4 to 5 % less sun; for a
conductor at 80 °C in air of 35 °C about 1 % more current in a wind of
0.6 m/s across it, 2 to 3 % in still air, up to 5 % in still, hazy air
(clearness ratio 0.5), and more in % where the maximum temperature is near
what the sun alone gives. OpenOHL used TB 207's weight for both methods until
2026-12-26: its ratings by TB 601 were then a little lower than the
brochure's, on the safe side. To keep the larger weight, choose the method
TB 207 (its convection differs too).

Clear sky:
\\( I_B(0) = N_s\,1280\sin H_s/(\sin H_s + 0.314) \\), at elevation y
\\( I_B = I_B(0)[1 + 1.4\cdot10^{-4}y(1367/I_B(0) - 1)] \\),
\\( I_d = (430.5 - 0.3288\,I_B)\sin H_s \\). The clearness ratio \\( N_s \\)
is taken 1.0 for a clear and 0.8 for an industrial atmosphere unless a case
gives one (that mapping is an assumption of OpenOHL). **Simplification:**
that mapping; an industrial atmosphere with clearer air than 0.8 heats more
than computed. Exact: the clearness ratio measured or given by the case. For
TB 207, \\( I_B \\) and \\( I_d \\) are TB 601's here.

**What OpenOHL leaves out:** the radial temperature difference inside the
conductor (TB 601 section 4, IEEE 738 clause 4.5), magnetic heating of
steel cores beyond what the AC resistance carries, corona and evaporative
cooling, wind turbulence, and IEEE 738's dynamic/probabilistic variants. The
temperature of the conductor is the same along each section.

**Conservative:** corona and evaporative (rain) cooling left out: they only
cool, so leaving them out gives a lower ampacity and a higher temperature.
Exact: the cooling of the actual rain and corona, which design practice
does not count on.

**Simplification, not on the safe side:** one uniform temperature in the conductor. The core of a
heavily loaded conductor is hotter than its surface; the sag follows the
mean (or the core) temperature, the cooling the surface's. Rated at a
surface temperature, the core runs hotter and the sag is larger than at
that temperature (unsafe for clearances, more so at high currents). **Said where it
applies** (2026-11-08): above every thermal result of a line with
sections carrying current, and with every rating of a wire type in `ohl
thermal` (*NOT ON THE SAFE SIDE: one uniform temperature in the
conductor …*).
Exact: the radial temperature difference (TB 601 section 4, IEEE 738
clause 4.5). What makes it safe: a maximum temperature on the Ampacity
page lowered by the core–surface difference the methods give for the
current (a few degrees for most conductors, more for large ones at high
current).

**Simplification, not on the safe side:** magnetic heating of steel cores beyond what the AC
resistance holds is left out: for a steel-cored conductor at high current
the real heating can be higher (unsafe). **Said where it applies**
(2026-11-08): the sections of ACSR and ACSS conductors named above the
results (and the rating of such a wire type in `ohl thermal`). Exact:
the magnetic heating added to the Joule heating, or AC resistances that
hold it. What makes it safe: give the wire type an AC resistance at the
rating temperature that includes the core's magnetic losses (the
manufacturer's or TB 601's value for the current), or keep a margin on
the rating of such conductors.

**Simplification, not on the safe side:** the temperature is the same along each section. Where
the wind is sheltered (a valley, trees) the conductor is hotter locally
(unsafe there). Said above the results with the uniform temperature
(2026-11-08). Exact: a weather case per span. What makes it safe: an
ambient case with the lowest wind and the highest air temperature met
along the section (the sheltered spans'), which then governs the whole
section.

## Maximum operating temperature from clearance

`ohl_thermal::limit` finds, per section, the highest conductor temperature
at which its wires still meet every ground and point (LiDAR) rule of a
clearance rule file. The section is solved alone (`ohl_line::solve::solve_one`) in a
base weather case (still air by default, or a case of the user's) with only
its temperature changed, and checked by the rules that apply to that case
(`ohl_clearance::check_case`):

1. at the lowest temperature of the range (fails: *below the range*);
2. upwards in steps (10 °C) until a check fails (none fails: *above the
   range*);
3. bisection between the last temperature that passed and the first that
   failed until they are 0.5 °C apart; the limit is the one that passed.

Why a temperature limit: EN 50341-1:2001, 5.4.2.2.1 (p. 83) bases all
vertical clearances on the conductors' maximum continuous service
temperature; the limit found here is the highest such temperature the
line as built allows. The window's settings (range, scan step,
tolerance): [Thermal rating › Clearance](../user-guide/thermal-rating.md#clearance).

![The governing clearance falling with the conductor temperature; steps of 10 degrees until a check fails, then a bisection to 0.5 degrees, the limit the last temperature that passed](../images/theory/temperature-limit.svg)

*The search for the maximum operating temperature: steps of 10 °C, then bisection to 0.5 °C; the limit is the last temperature that passed (schematic).*

**Conservative:** the limit is the last temperature that passed, up to
0.5 °C below the exact one. Exact: the temperature where the governing
clearance equals its required clearance.

A ground rule naming a terrain surface of the project (`surface =
"name"`, since 2026-10-23) is checked against that surface. A name the
project does not hold stops the search with an error (`ohl_thermal::limit`
checks the names before solving): left out, the rule could not fail,
and the limit found could be too high.

For the same reason, since 2026-12-24, everything else a rule could not be
checked on is said with the limit, as **not checked, not on the safe
side**: spans with no ground under them, a rule to points without points,
a rule of other weather cases than the base case's. A section on which
nothing was checked has the result *not checked* and no temperature
(before: *above the range*).

The span and rule failing just above the limit are reported (the
*governing* span). Clearance falls with temperature as the sag grows; the
scan stops at the first failure on its grid, so a failure that appears and
disappears again between two grid points is missed. Wire-to-wire rules are
not checked (every section heated alike hardly changes their distances).

**Simplification, not on the safe side:** the 10 °C scan grid. A failure
narrower than a step (a structure swinging, an object passed by) is
missed, and the limit is then too high (unsafe). A vertical clearance
only falls as the sag grows; a radial one can dip and rise again as a
span lowers past an object beside it. **Said where it applies**
(2026-11-08): with a radial requirement among the rules, every limit
found says *NOT ON THE SAFE SIDE: a radial clearance failing only between
two steps of the scan (10 °C …) is not found*. Exact: a finer step, at
more cost (the scan step is a setting).

**NOT ON THE SAFE SIDE — the jumpers' loads estimated.** *What is left
out:* the tension and stiffness of the jumpers on clamps that hang on
strings; each section is solved alone and takes the estimate, also where the
line takes *The jumper's own pull*. *Why it can be unsafe:* a wire can hang
lower, or nearer to what it crosses, than in the trials, and the real limit be
lower ([how much](clearances.md#the-jumpers-loads-estimated)). *What makes it
safe:* the clearance check with the limit's temperature as a weather case and
*The jumper's own pull*. **Said where it applies**, the clamps named (since
2026-12-28).

**Simplification, not on the safe side:** wire-to-wire rules left out of
the limit. Heating every section alike hardly changes those distances,
but a section next to a cold one (another line, an earth wire) comes
nearer to it (unsafe). **Said where it applies** (2026-11-08): when
wire-to-wire rules apply to the base case, every section's limit names
them (*NOT ON THE SAFE SIDE: wire-to-wire rules not in the limit …*), in
the app above the table and in `ohl thermal`'s output. Exact: the
wire-to-wire rules in the limit, with the other wires at their own
temperatures.

**Conservative:** a section that passes over the whole range is given the
range's top as its limit (*above the range*), and the ampacity there is
printed as *at least*: the real limit and rating are higher.

Cost and exit clauses: with the defaults (0–150 °C) at most 21 solutions and
checks per section — milliseconds for a short section, about a second for a
long one with LiDAR points; the budget counts every solution
(`limit::default_budget`) and stops after 30 minutes; the desktop app can
cancel. The ampacity at the limit then follows per ambient case. A section
on routes that hold different versions of its wire is searched as each, the
lowest limit kept, and the ampacity at it is the least with each route's default
values ([Library sets per
route](route-parameters.md#library-sets-per-route)).

**The clearance at a current** (`limit::clearance_at`) is the
same solve and check at one temperature per section: the steady
temperature of [the heat balance](#heat-balance) at the section's current
(per phase, shared equally by a bundle's subconductors — **assumed**, as
in a symmetric bundle of equal subconductors), in the hottest
ambient case or the one chosen; no new method. **Conservative:** the
hottest ambient case of each section by default, and the steady
temperature (a current carried long enough for the conductor to settle).

## Validation

`benchmarks/thermal/ratings.toml`:

- `thermal-001` — the IEEE 738 worked example (Drake 26/7 ACSR at 100 °C,
  40 °C air, 0.61 m/s across an east-west line at 30° N, 11:00 on 10 June,
  clear air): the published results are about \\( q_c = 81.93 \\),
  \\( q_r = 39.1 \\), \\( q_s = 22.44 \\) W/m and 1025 A; OpenOHL gives 82.08,
  39.11, 22.46 W/m and 1025.4 A (within 0.2 %), solar altitude 74.89° and
  azimuth 113.95°.
- `thermal-002…008` — IEEE 738, TB 601 and TB 207 at elevation, low wind at
  an angle, industrial air, high Reynolds numbers, current to temperature —
  against an independent evaluation of the same formulas
  (`benchmarks/thermal/reference_thermal.py`: sun as a vector, secant
  instead of bisection), to 10⁻⁶ relative (temperatures to 10⁻⁴ °C). These
  guard the implementation of the
  formulas, not the methods themselves.

- `thermal-009…011` — the worked examples of CIGRE TB 601 (2014), Annex E,
  their printed results read in the tests of linerate (above): example A
  (Drake at 100 °C, 40 °C air, summer sun) 77.6, 39.1 and 27.2 W/m and 976 A,
  example B (500 m up, hazy autumn sun) 172.1, 54 and 13.7 W/m and 1504 A, and
  the steady start of the example with changing weather, 42.01 °C at 802 A at
  night. OpenOHL gives 77.67, 39.08, 27.21 W/m and 976.4 A; 172.18, 54.00,
  13.68 W/m and 1504.3 A; 42.007 °C.

In the IEEE example's weather TB 601 gives 1008 A and TB 207 1010 A (more
solar heating from the diffuse and reflected light, slightly more
convection).

## References

- IEEE Std 738-2012, *IEEE Standard for Calculating the Current-Temperature
  Relationship of Bare Overhead Conductors*.
- CIGRE Technical Brochure 601 (2014), *Guide for thermal rating
  calculations of overhead lines* (WG B2.43).
- CIGRE Technical Brochure 207 (2002), *Thermal behaviour of overhead
  conductors* (WG 22.12).
- V. T. Morgan, *Thermal Behaviour of Electrical Conductors*, Research
  Studies Press, 1991 (the Nusselt correlations).
