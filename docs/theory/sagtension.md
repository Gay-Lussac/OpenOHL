# Sag-tension

Implemented in `crates/ohl-sagtension`. Every formula below is checked by validation cases in `benchmarks/sagtension/` against independent Python references (different formulas or numerical methods, see each `reference_*.py`).

## Catenary of one span

Left support at \\( (0,0) \\), right support at \\( (S,h) \\); uniform load \\( w \\) per unit wire length; horizontal tension \\( H \\); catenary parameter \\( C = H/w \\). With \\( a = S/2C \\):

\\[ x_m = \frac{S}{2} - C \operatorname{asinh}\frac{h}{2C\sinh a}, \qquad
   y(x) = 2C \sinh\frac{x - 2x_m}{2C} \sinh\frac{x}{2C} \\]

\\[ L = \sqrt{h^2 + (2C\sinh a)^2}, \qquad T(x) = H\cosh\frac{x - x_m}{C}, \qquad T_B - T_A = w\,h \\]

The product forms avoid cancellation for taut spans. Maximum sag is where the wire is parallel to the chord: \\( x^* = x_m + C\operatorname{asinh}(h/S) \\). For taut spans the sag tends to \\( wS^2 / (8H\cos\theta) \\) (\\( \theta \\): chord angle — the weight acts per unit of wire length).

![An inclined span from (0, 0) to (S, h): the chord, the low point at x_m, the point x* where the wire is parallel to the chord with the sag there, H at the low point and the support tensions T_A and T_B](../images/theory/catenary-span.svg)

*One span: the low point at \\( x_m \\), the largest sag where the wire is parallel to the chord, and the tensions at the supports (schematic, not to scale).*

*Validation:* `catenary-001…004`; textbook cases `tbcat-001…005` (the parabola's error: 0.08 % of sag at C = 2000 m on 400 m, 2 % at C = 1000 m on 1000 m; a low point beyond the support) and CIGRE TB 324's examples `tb324-001…010`, `tb324-015` ([Textbook and published cases](../validation/textbook.md)).

## Change of state

A wire has a fixed unstressed length \\( L_0 \\) at a reference temperature \\( t_0 \\). Under temperature \\( t \\) and load \\( w \\):

\\[ L = L_0\, e^{\alpha (t - t_0)} \left(1 + \frac{\bar T}{EA}\right), \qquad
   \int_0^L T\,ds = H\left[\frac{S}{2} + \frac{C}{2}\sinh\frac{S}{C}\cosh\frac{S - 2x_m}{C}\right] \\]

The exponential thermal factor is the exact integral of \\( dL/(L\,dT) = \alpha \\). The common additive form \\( 1 + \alpha\Delta t + \bar T/EA \\) agrees to first order but is **not path independent**: defining a span at 15 °C, solving at 75 °C, re-defining from that result and solving back gave 28.009 kN instead of 28 kN (span slack magnifies tiny length errors). The multiplicative form makes every state give the same unstressed length.

The length mismatch decreases strictly with \\( H \\): unique solution, found by bracketed bisection (limit: 200 iterations; typical: ~60 iterations, a few tens of µs; the time limit, 10 s, only guards against a loop).

### The wire's own weight is conserved

A wire keeps its mass when it lengthens: when heated, stretched by its tension, after creep or a permanent set. Its weight per metre \\( w \\) (the data's mass per length times g) is per metre of **unstressed** wire at the reference temperature — the known (stringing) state's — so a span weighs \\( wL_0 \\) in every state. The catenary above carries its load per metre of stretched wire; the own weight is therefore spread over the span's length:

\\[ w_L = \frac{w L_0}{L} = \frac{w}{k}, \qquad k = e^{\alpha (t - t_0)} \left(1 + \frac{\bar T}{EA}\right) \\]

(the additive form below: \\( k = (1 + \varepsilon)/(1 + \varepsilon_w) \\), with \\( \varepsilon_w \\) the strain at zero tension at the known state's temperature, the length that carries \\( w \\) per metre). As \\( \bar T \\) depends on the load, \\( k \\) is a fixed point solved for each trial tension: it changes the load by about \\( 10^{-3} \\) and the mean tension by about \\( 10^{-5} \\) of that, so it settles in two or three passes (exit clause: 50). **Two stops** (`change_of_state::span_at`): a pass that changes \\( k \\) by at most \\( 4 \times 2^{-52} \\) of it; or, where that never comes, a pass that gives back *exactly* the \\( k \\) of two passes before, the two values at most \\( 16 \times 2^{-52} \\) apart (16 ulp at \\( k = 1 \\), 3.6·10⁻¹⁵): then the larger of the two and its catenary, the same whichever the passes reach first. The second stop is for a wire with stress-strain curves, whose strain at a tension is found to 10⁻¹⁵ (about 4.5 ulp of \\( k \\)): its stretch is a staircase of such steps, and the passes can jump between two neighbouring values without end (5 to 9 ulp apart on the synthetic country, at ordinary tensions; before 2026-12-12 such a span failed with "did not settle in 50 passes", 1338 of its 50 936 sections in the blocks somewhere between −20 and 80 °C). It changes nothing the first stop settles (a pass that gives back the value of two passes before repeats for ever, so the first stop never comes): on the synthetic country every result that was made before is the same bit for bit, and the values taken are within 7·10⁻¹⁶ of a double-double reference of the fixed point (the largest difference of a sag 9·10⁻¹¹ mm; decision 2026-12-12: up to 10⁻¹² allowed). A wider or longer oscillation stays an error, and so does any cycle of a trial far too slack (\\( H/q \\) below half the span, a sag over a quarter of it), which the section's solve takes as too slack and moves on, as before. Ice and wind are loads per metre of the **real** conductor and stay as given; point loads are forces. A load state therefore says which part of its load is the wire's own weight and which part is wind (`LoadState::weight`, `wind`; the rest of the vertical load is ice).

Before this, the same load per metre of stretched wire was taken in every state, so a span's weight grew with its length: from the stringing state by \\( L/L_{strung} - 1 \\) (+0.25 % at 150 °C for 300 m strung at 25 kN at 10 °C), and the stringing state itself carried \\( w \\) per stretched metre, \\( \bar T/EA \\) (about 0.08 %) more than the wire weighs. The effect on that span: H −0.12 % at 70 °C, −0.28 % at 150 °C, +0.007 % with 12 mm of ice at −5 °C; the sag 5–6 mm less in every case (most of it the stringing state's weight). The finite elements carried their weight per unstressed metre already, but not its thermal lengthening ([Finite-element wire systems](wirefe.md#elastic-catenary-element)); with both corrected, the closed form and the finite elements agree to \\( 10^{-6} \\) on a single span (`tbheat-001…002`), and creep as a temperature shift gives the same tension by both methods to 0.0004 % (`tbcreep-001…002`, 0.008 % before).

**Simplification:** the own weight spread evenly over the stretched span. The wire stretches more where its tension is higher (towards the supports), so its mass per stretched metre varies along the span by \\( \Delta T/EA \\) (about \\( 10^{-5} \\)); the catenary takes the mean. Either way, below \\( 10^{-6} \\) of the tension (−0.9·10⁻⁷ on a level 300 m span under 12 mm of ice, against an integration of the loads following the local stretch, `tbice-001`). Exact: the elastic catenary (the finite elements).

**Ice and wind per metre of the stretched wire** (checked with the finite elements' correction, [Finite-element wire systems](wirefe.md#elastic-catenary-element)): every closed form carries the ice and wind as given per metre of its catenary, which is the stretched wire — the single span and the section (`LoadState::load_at`), the loaded span (`LoadedSpan`, its base load per wire length) and the non-linear section — so they were already exact there; only the own weight is spread (above). The finite elements now carry them per stretched metre too: on a level 300 m span under 12 mm of ice the two agree to 4.2·10⁻⁷ (0.018 N of 42571 N; 2.8·10⁻⁸ on 100 m), each method's even spread of one load being the rest. The finite elements' option per *unstretched* metre (Project › Criteria › Calculation options: as other programs; a Simplification, about 0.1 % less ice and wind) does not apply to the closed forms, which keep the stretched metre ([Finite-element wire systems](wirefe.md#elastic-catenary-element)).

### The weight from the data sheet

A wire's mass per metre is its data sheet's, at the data sheet's reference temperature \\( t_{ref} \\): the wire library's optional `reference_temperature` of the wire type, else 20 °C ([Wire library](../user-guide/wire-library.md)). A metre of unstressed wire at another temperature holds another share of the same mass, so at the stringing temperature \\( t_s \\) — the known state, from which the weight is conserved (above) — the own weight per metre is

\\[ w_s = w_{ref}\, e^{-\alpha (t_s - t_{ref})} \\]

in the multiplicative thermal form (the linear change of state, the finite elements of a wire without curves; composite \\( \alpha \\)), and its equivalent in the additive form of the stress-strain curves (the ruling-span method, the non-linear model, the finite elements of a wire with curves):

\\[ w_s = w_{ref}\, \frac{1 + \varepsilon(0, t_{ref})}{1 + \varepsilon(0, t_s)} \\]

with \\( \varepsilon(0, t) \\) the curves' strain at zero tension (initial state; \\( \alpha (t - 20\,°C) \\) for a linear wire). The two differ by \\( (\alpha \Delta t)^2 \\), about 10⁻⁸. The line (`ohl_line::solve::strung_cable`, per section at its stringing temperature; jumpers at their own temperature, `jumper::cut_cable`), the CLI's sag-tension job (at its reference weather case) and the spotting (at its condition's temperature) take the weight this way; the engines take the weight as given at their known state (`LoadState::weight`). The textbook wire strung at 10 °C weighs 0.020 % more than its data sheet's 20 °C value; on the example line (strung at 15 °C) the tensions grow by up to 0.009 % in still air and the sags by up to 0.9 mm. Hand-checked by `tbwref-001` (the closed form, the weight given at 20 °C) and `tbwref-002` (the finite elements, the library's mass at 40 °C) ([Textbook and published cases](../validation/textbook.md)).

*Validation:* `cos-001…003`; `tbcos-001…005` (temperature, ice, wind, 150 °C, an inclined span; the parabolic change-of-state cubic agrees within 0.05 % on level spans), `tbheat-001` (the weight kept at 150 °C), `tb324-016` (CIGRE TB 324 sec. 6.1, within the printed rounding) ([Textbook and published cases](../validation/textbook.md)).

### Thermal strain: two forms in use

OpenOHL combines thermal and elastic strain in two ways, depending on the calculation. Both are standard, they agree to first order, and the difference is small — but it is there, and it is stated here so results can be traced.

| Form | Formula | Used by |
|---|---|---|
| Multiplicative | \\( L = L_0\, e^{\alpha\Delta t}\,(1 + \bar T/EA) \\) | the linear-elastic change of state and tension sections above; the finite-element wire model for wires without stress-strain curves (every *FE* calculation of such a section: the unstressed lengths are scaled by \\( e^{\alpha\Delta t} \\), then stretched elastically); jumpers |
| Additive | \\( \varepsilon = \varepsilon_{mech}(\bar T) + \alpha\Delta t \\), \\( L = L_0 (1 + \varepsilon) \\) | the non-linear stress-strain model (below) and so every *RS* (ruling-span) calculation of a section, and the *FE* calculation of a wire with curves (each span's length follows the curves, see [Finite-element wire systems](wirefe.md#non-linear-stress-strain-in-the-elements)); each component's mechanical strain is \\( \varepsilon - \alpha_k \Delta t \\) |

**Why two.** The multiplicative form is exact and path independent (see above). The additive form is how published stress-strain curves are defined and used — total strain is mechanical strain plus \\( \alpha\Delta t \\) — and it is what the Aluminum Association method and common line design software use, so the non-linear model keeps it to stay comparable with them.

**How large the difference is.** Expanding both: \\( e^{\alpha\Delta t}(1+\varepsilon_e) - (1 + \alpha\Delta t + \varepsilon_e) \approx (\alpha\Delta t)^2/2 + \alpha\Delta t\,\varepsilon_e \\). For an ACSR at 80 °C strung at 20 °C (\\( \alpha\Delta t \approx 1.2\times10^{-3} \\)) and an elastic strain of \\( 10^{-3} \\), that is about \\( 2\times10^{-6} \\): 0.6 mm on a 300 m span, a few millimetres of sag. In hot cases the FE and RS results of a section whose wire has no curves therefore differ by up to about 0.1–0.2 % in tension for this reason alone (the validation compares them within 0.2 %). In cold cases \\( \Delta t < 0 \\) and the difference changes sign.

**Simplification:** two thermal strain forms, as above. The additive form gives a slightly shorter wire when hot (less sag, more tension) and a slightly longer one when cold; about 10⁻⁶ of strain, a few millimetres of sag. Exact: the multiplicative form everywhere (planned once comparisons say which to keep).

**Choosing.** The FE and RS methods of a section are both available in the Sections table (*Initial/Creep/Load/Max Sag × FE/RS*); the difference above is part of the difference between them, alongside what really differs (strings swinging and unequal span tensions in FE). Unifying the two forms is planned once comparisons with other programs on real lines say which to keep.

## Tension sections

The ruling-span model takes one horizontal tension for the whole section — the idealisation of suspension strings that swing freely until it is equal. Real strings and sheaves do not equalise \\( H \\): a section in the blocks runs over frictionless sheaves by default (equal **tension** on both sides of each, [below](#sagging-outputs); equal \\( H \\) is the option *simplified (equal H)*), and in the finite-element calculations a section clipped in hangs on its strings, which swing to whatever the spans' tensions give ([Finite-element wire systems](wirefe.md)). The ruling-span method keeps the idealisation; with it, OpenOHL solves the section exactly: one \\( H \\) for all spans, total unstressed length conserved:

\\[ \sum_i \frac{L_i(H)}{1 + \bar T_i(H)/EA} = L_0\, e^{\alpha (t - t_0)} \\]

each span carrying its own weight spread over its length ([above](#the-wires-own-weight-is-conserved): one \\( H \\), a load per metre of its own per span). The classic ruling span \\( S_r = \sqrt{\sum S_i^3 / \sum S_i} \\) is also reported. For the inclined 4-span validation section it is 0.116 % off in tension; the exact solution costs about 60 µs for 20 spans.

*Validation:* `section-001`; `tbrs-001` (the ruling span 0.0045 % off on three level spans), `tbrs-004` (the line's ruling-span method) ([Textbook and published cases](../validation/textbook.md)). *Not yet modelled:* string length changing the effective span lengths.

**Simplification:** one horizontal tension for the whole section, the strings plumb and of no length (the ruling-span model). Unequal spans, inclined spans and swinging strings make the span tensions and sags differ; the error goes either way per span. Exact: the finite-element section ([Finite-element wire systems](wirefe.md)), available as the *FE* calculations, whose sections in the blocks roll over frictionless sheaves ([below](#sagging-outputs)). The ruling-span method keeps one \\( H \\) whatever the line's in-the-blocks option: it is itself this simplification.

One case for all spans: a section whose spans carry different weather
cases (one span iced, unequal ice) is solved by the finite elements only
([A weather case per span](wirefe.md#a-weather-case-per-span));
the ruling span refuses it.

## Tension criteria

Limits (% RTS support or horizontal tension, maximum \\( H \\), maximum \\( H/w \\) with \\( w \\) the case's load per metre) apply in given load states. Raising the stringing tension raises the tension in every state, so each limit gives one maximum stringing tension; the governing one is the smallest. Nested bisection, exit clauses at both levels.

**On the non-linear model**. A wire with stress-strain curves takes its criteria on the non-linear model, each in a **condition**: *initial* (as strung), *after creep* or *after load*. The unknown is the stringing tension (horizontal, at the reference case, on the initial curve). Each trial stringing tension is a full calculation: the section strung, both permanent sets taken from it (the creep case on the creep curve, the heaviest load case on the initial curve), the criterion's case solved in its condition. The sets therefore follow the stringing tension, and the governing criterion is found **by iteration, not in one pass**: a bisection per criterion gives its largest stringing tension; the smallest is checked against every criterion; when one is above its limit there (a set that grows faster than the tension), its bisection runs again below it; at most 10 passes (an error names the criterion beyond that). Hand checks: a limit on the initial state at the reference case gives the limit itself (`nlcrit-001`); after load at the load-stretch case equals the initial state there (`nlcrit-003` = `nlcrit-004`).

**Simplification:** a wire without curves (the linear models) takes its criteria on the linear-elastic wire, without creep or permanent set; a condition after creep or after load is refused for it. For a wire whose final state is longer than its elastic one, the final tensions are lower and the sags larger than computed here. Exact: the wire's curves, with the conditions above.

*Validation:* `criteria-001`; `nlcrit-001…005` (an invented cable, against an independent re-implementation).

### Stringing given at a final condition

*Built, in active development (not approved yet).* A section's stringing value — a horizontal tension, a sag, or a catenary constant \\( C = H / w \\) (\\( w \\): the bare weight per metre of the wire as strung, at the stringing temperature) — may be given in a **condition**: *initial* (as strung, the default), *after creep* or *after load*. Every calculation starts from the initial stringing, so a value in a final condition is **worked back** to it.

The unknown is the initial horizontal tension \\( H_0 \\) at the stringing temperature \\( t_s \\). Let \\( F(H_0) \\) be the mean horizontal tension of the section strung initially at \\( H_0 \\) and solved in still air at \\( t_s \\) in the condition asked, by the section's own method (finite elements or ruling span), the wire alone as at stringing (no jumpers, no spacers, nothing hanging in the spans). The permanent stretch only lengthens the wire, so \\( F(H_0) \le H_0 \\), and \\( F \\) rises with \\( H_0 \\). With \\( H^* \\) the tension asked (given, \\( C\,w \\), or the tension of the sag asked between the plumb clamps):

\\[ F(H_0) = H^* \\]

is bracketed from \\( H^* \\) upwards (steps of × 1.25, never beyond the wire's rated tensile strength: an error says that the value cannot be reached) and solved by the Illinois secant to \\( 10^{-9} H^* \\). Exit clauses: 60 section solves (it settles in 6–12), the solver's time limit; the error names the bracket and the mismatch. The result is kept with the section's other weather-independent parts, so it is worked out once.

Hand check (parabola, a linear wire whose creep is a temperature shift \\( \Delta t_c \\)): from \\( H_0 \\) to the final \\( H_f \\) at the same temperature,

\\[ H_0^2\,(H_0 + K) = \frac{EA\, w^2 S^2}{24}, \qquad K = -H_f + \frac{EA\, w^2 S^2}{24 H_f^2} - EA\,\alpha\,\Delta t_c \\]

A level 300 m span, \\( w \\) = 15.970 N/m, \\( EA \\) = 34.656 MN, \\( \alpha \\) = 18.8514·10⁻⁶ /K, \\( \Delta t_c \\) = 20 K, 25 kN after creep: \\( K \\) = 14 966 N, the right side 3.3146·10¹³ N³, \\( H_0 \\) = **27 830 N** (the line's solvers: within 0.1 %, the catenary and the weight at the stringing temperature).

- A linear wire has no permanent stretch after load: a value *after load* is then the initial one, and the result says so.
- A wire with stress-strain curves: the sets follow the tension, as in the criteria above; each trial \\( H_0 \\) is a full calculation of the final state.
- Clipping in such a section cuts the **initial** lengths (those of \\( H_0 \\)).
- The condition is read in the section's own method: the two methods differ by about 0.1 % of \\( H \\) for the same \\( H_0 \\).

**Conservative:** the initial tension found is higher than the value given, and the initial state — the one that loads the structures — is computed from it; the final sags are those asked. Every report says the initial tension beside the value given ("sagged to 22.00 kN after creep at 15 °C: 23.31 kN initial"), so that loads are never read off the final value.

*Validation:* `finstr-001…004` (`benchmarks/sagtension/final-stringing.toml`): the independent references of `tbcreep-001`, `tbcreep-002` and `nlstate-001` run backwards — asked for the tension those give after creep, the line finds their 25 kN initial (linear wire by finite elements and by ruling span, by catenary constant, and the invented wire with curves).

### Sag to limits on the line

*Built, in active development (not approved yet).* `ohl tensions --sag-to-limits` finds, for each section in the blocks, the largest stringing tension that keeps every [tension rule](wire-tensions.md) taking the section: a **command** whose result is written back as the section's stringing (`--write`) — never a stringing that is silently solved again when a rule file changes.

The unknown \\( X \\) is the section's horizontal tension at its stringing temperature, in its stringing's condition (initial, after creep or after load, [above](#stringing-given-at-a-final-condition)). For a trial \\( X \\) the section is solved in each weather case of the rules, by each rule's calculation (none: the section's own), and

\\[ u(X) = \max_{\text{rules, cases, spans}} \frac{T}{T_{\text{allowed}}} \\]

with the rows of the tension check itself (one implementation). \\( u \\) rises with \\( X \\): the root of \\( u(X) = 1 \\) is bracketed from 0.1 × RTS (halved or doubled, never beyond the RTS) and bisected to \\( 10^{-6} \\) relative. The result is the bracket's low end rounded **down** to a newton and solved once more: every rule is at or below its limit there, whatever the permanent sets of a wire with curves do (a rule above its limit steps the tension down, at most 10 times).

Exit clauses: a time limit per section (60 s by default, `--seconds`; about 40 trials, each one section solve per weather case and calculation of the rules) — when it is reached the low end of the bracket is given, **within the rules but not the tightest**, and said; 60 trials at most. A section the rules do not bind below the RTS, a clipped section, a section no rule takes: not sagged, with the reason.

**A rule that cannot be kept is said** (since 2026-12-24; before, it fell away without a word and the tension was still called the tightest the rules allow). **NOT ON THE SAFE SIDE** — *what is left out:* a rule giving a share of a rated tensile strength the wire type does not have, a rule without a usable limit, a weather case a rule names that is not among those given; *why it can be unsafe:* the tension found is the largest the **other** rules and cases allow and can be above what the one left out is meant to allow; *what makes it safe:* the strength in the wire library, the limit in the rule, the case in the weather case library under that name.

**A trial that does not solve is not a rule reached** (since 2026-12-26; before, the search ended there without a word). The bisection takes a tension at which the wire has no solution in one of the cases as not reachable, as one with \\( u > 1 \\). Where it ends there with \\( u \\) under 99.99 %, the result says **HANGS LOWER THAN THE RULES ALLOW**, with the share reached, the tension, the reason and how many trials did not solve. *Conservative* for the tension. **NOT ON THE SAFE SIDE** for the height — *what is left out:* the tensions above the one that did not solve; *why it can be unsafe:* the wire hangs lower than the rules would allow, so a clearance taken for the best the rules give is not; *what makes it safe:* the clearances checked with the tension found.

**A trial too slack to be solved** (since 2026-12-30). Strung very slack, a wire over its suspension clamps is solved with less wire than it has ([which](../user-guide/terrain.md#a-section-too-slack-for-its-suspension-clamps)). Such a trial gives no \\( u \\). It bounds the tension from below: the search goes on above it, and no tension is taken before a whole wire keeps the rules. Where none does, the section is not sagged and the result says **NOT CHECKED**, with the tension the rules allow, the one up to which the wire is too slack, and why.

**What the trial solves leave out is said too** (since 2026-12-26). **NOT ON THE SAFE SIDE**, each where it applies: *a rule's case past the knee point of a bimetallic wire* — the default model gives the largest sag but the lowest tension there, so the tension found can break the rule in that case; safe: once more with the model *Bird cage*, the lower of the two tensions kept. *The structures rigid where the line asks for calculation level 3 or 4* — a structure that gives moves tension from one span to another; safe: the wire tension check with the stringings found, which takes the line's level. *The jumpers' loads estimated* at clamps on strings (named, since 2026-12-28) — strung as found, a wire can pull harder than the rules allow, in a trial by up to 0.8 % on a slack span of 1 kN and 0.01 % at 20 kN ([table](clearances.md#what-it-changes-of-the-fields-the-tensions-and-a-measurement)); the trials solve the section alone and take the estimate even where *The jumper's own pull* is chosen, so it is said then too; safe: the wire tension check with the stringings found and *The jumper's own pull*. The suspension strings the wire lifts at the tension found are named with the section.

**A section on routes of different [parameters](route-parameters.md)** is held to the rules under each set its routes give, at the one stringing it has (since 2026-12-30; before, under its first route's alone): \\( u \\) is the largest over the sets too, and what governs names its set. With one route on a wire of a quarter less strength, 0.2 of the strength was found of the stronger wire: 27.7 kN where 20.8 kN is allowed.

Each section is sagged alone: sections sharing an assembly or joined by spacers keep the others as they are, and the whole line is checked afterwards (the command prints that check).

**Not a conservative result by itself:** sagging to limits gives the **tightest** line the rules allow — the least sag, and the highest tensions and structure loads. The result says so: clearances and structures are to be checked after it.

*Validation:* `saglim-001…002` (`benchmarks/sagtension/sag-to-limits.toml`): against an independent bisection on the elastic span by quadrature (25 347 N where an ice rule governs, to the newton; the usages to 10⁻⁶), and \\( H = C\,w \\) by hand where a catenary-constant rule governs.

### A target typed in the Sections table

*Built, in active development (not approved yet).* In the Sections
table ([Tables](../user-guide/tables.md#the-sections-table)) one number
typed in **H [kN]** (the horizontal tension of the section's first span)
or **Max sag [m]** (the largest sag of its spans) is a **target**: on
Apply the section's stringing value — its tension, catenary constant or
sag, in the condition it is given in — is changed until that result
equals the target in the weather of the section's first display case
(the case shown when it has none; in *Each section's own case*, its own
conditions). Let \\( m(v) \\) be the result for a stringing value
\\( v \\): the section solved on its own with its strings and its
objects (marker balls…), by its own calculation. A tension or constant
raises \\( H \\) and lowers the sag; a sag the other way round, so
\\( m \\) is monotonic in \\( v \\). Starting from the value it had,
\\( v_0 \\):

\\[ m(v) = m^*, \qquad v \in [v_0/1.5,\ 1.5\,v_0] \text{ widened by halving / doubling} \\]

bracketed (at most 30 widenings; beyond them "no condition gives" the
target and nothing changes) and bisected to \\( 10^{-6} \\) relative
(exit clause 60 steps, each one solve of the section). The value found
is rounded to 1 N (a tension; a constant to 1 m) or 1 mm (a sag). A
section clipped in, or a target of 0 or less, is refused with the
reason.

**Simplification:** the section is solved alone (one section with its
own strings, objects and calculation), not with the sections it shares
strings or spacers with nor with flexible structures (calculation
levels 3–4): where the line is solved together, the value shown after
Apply may differ a little from the target. Type it again to come
closer. After Apply the message says so (decided 2026-12-07): where the
line's solve gives a value other than the target beyond the table's
rounding (0.01 kN, 1 mm), it names the section, the value reached, the
target and why.

**Not a conservative result by itself:** a target is a design choice,
like [sagging to limits](#sag-to-limits-on-the-line): check the
clearances, the tensions and the structure loads after it.

*Validation:* the application's test
`sections_get_a_target_sag_in_their_display_case` (a sag of 12 m typed in the
first display case is reached to 1 cm).

## Weather loads

Radial ice of thickness \\( t \\) and density \\( \rho_i \\) on diameter \\( d \\): \\( w_i = \rho_i g \frac{\pi}{4}[(d+2t)^2 - d^2] \\). Wind pressure \\( q \\) on the iced diameter: \\( w_h = q(d + 2t) \\). Resultant \\( \sqrt{(w_c + w_i)^2 + w_h^2} \\), in a plane swung by \\( \arctan(w_h / w_v) \\). Sag-tension uses the resultant in the span plane (exact for level spans).

![The conductor of diameter d with radial ice t and the wind q on the iced diameter; the vertical load, the wind load w_h and their resultant at the angle arctan(w_h/w_v)](../images/theory/weather-loads.svg)

*Ice and wind on a wire: the resultant lies in a plane swung from the vertical by \\( \arctan(w_h/w_v) \\).*

The wind's **direction** (since 2026-11-15): \\( w_h = qD \\) square to
each span is the **across rule**, for a case without a direction or
straight across the line (90°, 270°). A case with another direction is
one wind: each span takes the part normal to it, \\( qD\sin\theta \\)
(projected area, the default) or \\( qD\sin^2\theta \\) (cross-flow), with
a vertical part on inclined spans and an optional friction along the wire
— [Wind on the line](wind.md).

**Simplification:** in an inclined span the swung plane of the resultant is not the plane through the chord, so the plane-curve solution is approximate there; the error grows with the incline and the wind, either way. Exact: the 3D finite-element span (`ohl-wirefe`), which solves any load direction.

**Simplification:** ice as a concentric cylinder of uniform thickness along the whole span. Real ice is often eccentric (on the windward or top side) and uneven along the span; the weight is what the case gives, but the wind area and the twist of the wire differ. Exact: an ice shape per case (not modelled); uneven ice along a span can be given as distributed loads (below). No design-code factors are applied here: load factors belong to the load cases ([Load cases](../user-guide/loads.md)), and design-code plugins generate weather and load cases ([Design codes](../user-guide/design-codes.md)).

*Validation:* `weather-001`; `tbwx-001…003` (ice per metre, wind on the iced diameter, blowout), `tb324-014` ([Textbook and published cases](../validation/textbook.md)).

## Weather cases in the calculations

A weather case gives three things to every solve of the wires, unfactored
(the user guide's [Weather cases window](../user-guide/weather-cases-window.md#where-each-value-is-used)
lists each calculation that takes them):

1. the **wire temperature**, into the change of state ([above](#change-of-state));
2. the **ice**, a radial thickness \\( t \\) or a weight per metre with
   its density, giving the ice weight \\( w_i \\) and the iced diameter
   \\( D \\) ([Weather loads](#weather-loads));
3. the **wind pressure** \\( q \\) on \\( D \\), perpendicular to each span
   (the across rule), or with a **direction** its part normal to each span
   ([Wind on the line](wind.md)).

What a weather case does not do, and where it is done instead:

- **load factors**: on the force components at the structures, in the
  load cases ([Load cases](../user-guide/loads.md); worked example in
  [Structure analysis](structures-fe.md#load-factors-on-components-not-on-actions));
- **the wind and ice on the structure bodies**: in the load cases, from
  this case's pressure and — with `ice = "weather"` — its ice thickness
  times a factor ([Wind on the structure](structure-wind.md));
- **local conditions**: factors on the wind and the wires' ice per span,
  from the structures, taken when a check's *Use local conditions* is
  ticked ([Local conditions](../user-guide/weather.md#local-conditions));
- **the wind's side**: chosen where the wires are shown (View › Display
  weather cases).

The air density factor \\( Q \\) only relates a velocity to a pressure,
\\( q = Q V^2 \\); no calculation takes the velocity.

## Point and distributed loads

Between loads the wire is a catenary with the common \\( H \\); with \\( y' = \sinh\psi \\), \\( \psi \\) grows linearly in each segment, and a point load \\( P \\) makes the slope jump: \\( \sinh\psi^+ = \sinh\psi^- + P/H \\). The start angle is found by bisection so the wire reaches the far support; the change of state iterates on \\( H \\) around it. Vertical loads only: transverse and longitudinal components are rejected rather than ignored. The 3D finite-element model (`ohl-wirefe`) takes loads in any direction at its nodes; point loads in a line file are weights, bodies with a size (marker balls) also take wind and ice, and a point may carry a constant horizontal force across or along the line (see [Point loads: marker balls and other bodies](wirefe.md#point-loads-marker-balls-and-other-bodies)). **NOT ON THE SAFE SIDE:** the line's ruling-span method leaves every point load out (smaller sags, no pull across or along); a section solved by it with such loads says so in each weather case and names them — use the finite elements.

*Validation:* `loaded-001…002` against an RK4 integration of the wire ODE; `tbpl-001…002` (the slope jump P/H; closed form for a load at mid-span) ([Textbook and published cases](../validation/textbook.md)).

## Non-linear stress-strain and creep

Implemented in `ohl_cables::mechanics` and `ohl_sagtension::nonlinear`, following the published polynomial method (Aluminum Association practice; the approach of IEEE and CIGRE sag-tension methods). Each component (outer / core) may carry:

- an **initial** curve: stress as a polynomial of strain (typically 4th order, % strain, psi or MPa, on the component or total area — converted to SI load on loading);
- a **creep** curve (typically 10-year);
- a **final modulus** (unloading and reloading).

Components share the total strain; component *k* has mechanical strain \\( \varepsilon - \alpha_k (t - t_0) \\) and the wire tension is the sum of the component loads. The outer layers can be limited in compression (aluminium unloads onto the core at high temperature: the "knee point").

A section keeps one unstressed length (zero strain, curves' reference temperature) and each span stretches with the strain at its mean tension:

\\[ \sum_i \frac{L_i(H)}{1 + \varepsilon(\bar T_i(H), t, s)} = L_0 \\]

and span \\( i \\) carries \\( w (1 + \varepsilon_w)/(1 + \varepsilon_i) \\) per metre of its length ([the wire's own weight is conserved](#the-wires-own-weight-is-conserved)): thermal strain, creep and the permanent set add length, not weight. A linear model's creep stretch lengthens \\( L_0 \\) and lowers \\( 1 + \varepsilon_w \\) by the same factor.

**Final condition.** The wire is strung on its initial curve. The permanent set *after load* is computed from the heaviest load case on the initial curve, the permanent set *after creep* from the creep case on the creep curve; each final state is elastic along the final modulus from its set (and back onto the initial curve if loaded beyond). The permanent stretch passed to the FE model is measured at the stringing tension — not at zero tension, where outer strands that take no compression are slack and only the core's set would count (about half the stretch of the synthetic test wire).

**The permanent set is signed**. Component \\( k \\), brought to mechanical strain \\( e_k \\) and load \\( P_k \\) on its curve, keeps the set

\\[ \varepsilon_{p,k} = e_k - \frac{P_k}{EA_{f,k}} \\]

and in the final state carries \\( \min\big(EA_{f,k}(\varepsilon_k - \varepsilon_{p,k}),\; P_{init,k}(\varepsilon_k)\big) \\), with \\( P_{init,k} \\) the initial state (the initial curve, and the final modulus from zero below zero strain). The line passes through the point reached, so reloaded to the tension of the set's own case the wire is back on the initial curve: **after load, final and initial tensions are equal at the load-stretch case** (a check used in the validation, `nlstate-004`, to \\( 10^{-6} \\)). A component whose initial curve rises more steeply than its final modulus near zero strain (some steel cores: \\( P_k(e) > EA_{f,k}\, e \\)) gets a slightly **negative** set. Before 2026-10-22 the set was clamped at zero: the final line then lay under the initial curve at the very point it starts from, and the final tension came out below the initial at the load-stretch case (by 0.14 % on a test cable since removed; `nlstate-004` checks it on an invented core of 1950 MPa/% initially against 1900 MPa/% final, a set of −0.002 %). Storing the stretch as a load (the line through the curve's point at that load) is the same line; the signed strain was kept because the final state, the FE model and the reports already carry a strain per component.

**Both final states; the governing one per case**. Both final states are solved in every weather case, and **the one leaving the wire longer in that case governs**: the lower horizontal tension, so the larger sags. Which one that is can change with the case: on the invented test cable, after load governs at 15 °C and 50 °C and at 25 N/m, after creep at 80 °C — and at the load-stretch case itself, where after load equals the initial state and the creep set is the larger (`nlstate-001…005`). A tie (within \\( 10^{-9} \\) of the tension, both states on the initial curve) goes to the load. One state for the whole section, where one is needed (the FE model's permanent stretch, the old single output), is the longer at the creep case's tension. The line's *Max Sag* calculation takes, per weather case, whichever of the two sags more — the same rule.

**Simplification:** the final state takes, per weather case, the larger of the two permanent sets (after creep, after the heaviest load), not their combination over time. Of the two states the longer wire gives the larger sag, on the safe side of the other one; **not on the safe side** against a wire that crept and then took the heaviest load, whose set can be larger than either: keep a margin on the sag where both are large (a section's *Max Sag* calculation takes, per weather case, whichever of the two states sags more); for tensions the shorter wire of the initial state gives the higher values, and that state is solved on its own. Exact: a time-based history of loads and creep (not modelled).

**The curves' range.** A stress-strain polynomial is valid up to its data's `max_strain` (optional; old files read unchanged). **Only a range the cable gives is warned about**: without `max_strain` there is no warning (until then a 1 % default was taken); the curves must still rise up to 1 % for the strain to be found from the tension — **except** that a curve turning before 1 % without a range given is **held flat from where it stops rising**: beyond that strain the layer keeps its peak load and the other layer takes the rest. *Conservative assumption:* the wire stretches more than the polynomial (or any continuation that kept rising) would give, so sags and swings come out larger — on the safe side for clearances, slightly low for the tension (a state beyond it is warned about as "held flat"). Beyond it OpenOHL still evaluates the polynomial — it does not invent an extrapolation — but the results **warn**: the sag-tension validation output `beyond_range`, `ohl sagtension` ("Warning: … beyond its curves' range"), the app's warnings per weather case (the ruling-span and finite-element solutions) and its Sagging panel. The check takes each span's most tensioned support, whose strain is a little higher than the mean tension's the length is computed from: it warns slightly early, on the safe side (`nonlinear-003…004`).

**Above the wire's strength**. Whatever the range warnings do, a solved state in which a span's tension at its **most tensioned support** (the larger end tension of the span, per wire) exceeds the wire type's rated tensile strength (RTS) is **always warned about**: "span 2: tension 141.20 kN at the most tensioned support exceeds the wire's rated tensile strength (RTS 138.78 kN, 101.7 %)" — in every solver of the line (ruling span and finite elements: `solve::rts_flags`, the app's warnings by weather case and the Sections table's "above RTS", `ohl line`) and in `ohl sagtension` (the closed forms: each weather case, and on the non-linear model each of the initial and both final states). A warning, not a check against a design limit: the limits a code sets are the tension rules' ([Wire tensions](wire-tensions.md)) or the criteria's. *Tests:* `a_tension_above_the_rts_is_warned_in_every_solver`, `a_tension_above_the_rts_is_warned`.

**A slack cable's strain at zero tension**. When every component is limited to no compression, a slack cable carries no tension over a range of strains; its strain at zero tension — the length that carries the own weight per metre — is the upper end of that range, where it starts to carry tension. It was the lower end of the search bracket before (−0.1 %, by accident), which made such a cable's own weight per metre 0.1 % too low (on a test cable with both components without compression, since removed, −0.03 % to +0.04 % in tension).

**Simplification:** creep is the creep curve's (typically 10-year) set at one creep weather case. Creep goes on beyond the curve's period and depends on the tension history; the curve's period must match the line's life. Exact: a time-based creep law (not modelled).

**Simplification:** the linear wire models of the [wire library](../user-guide/wire-library.md#wire-models) (`linear_creep_tension`, `linear_creep_temperature`) take creep as an equivalent temperature rise and have no permanent set after load. After a heavy ice or wind load the real wire is longer: sags are underestimated and tensions overestimated. Exact: the non-linear model with the wire's curves.

Curves are wire type **data**: OpenOHL ships no manufacturer curves. The repository's non-linear validation cases use a **synthetic** wire and an **invented** one (invented curves, not real conductors), each against an independent re-implementation. A cross-check on curves of unstated source was removed on 2026-10-22 (the decision: no data in the examples and checks that is not ours to use). Comparison with published examples (CIGRE TB 324 etc.) waits for curves from an admissible source.

*Validation:* `nonlinear-001…006`; `nlstate-001…005` (the invented cable: both final states, the governing one per case, after load equal to initial at the load-stretch case with a negative set); `tbbim-001…003` (a linear bimetallic wire below and above its knee point, 140.64 °C: its outer strands slack above it, and in compression without limit — [below](#bimetallic-wires-above-the-knee-point)) ([Textbook and published cases](../validation/textbook.md)).

The finite-element model follows the same curves: each span's unstressed length is corrected until its length at the span's mean tension is the curves' length in the case's material state, see [Finite-element wire systems](wirefe.md#non-linear-stress-strain-in-the-elements).

## Creep at elevated temperature

*Built, in active development (not approved yet) — the mechanism only.* Strands held hot creep faster than the wire's creep curve (or its temperature shift), taken at an everyday case, tells: an extra permanent strain that grows with the temperature, the stress and the time, and decelerates in time. OpenOHL takes it from a **law given with the wire type** and a **time at high temperature** given with the line.

**No law and no coefficient is built in.** The published predictor equations and their coefficients per conductor family are **not among the project's sources**; the documents needed, to be supplied, are:

- Harvey, J. R., and Larson, R. E., "Use of Elevated Temperature Creep Data in Sag-Tension Calculations", *IEEE Transactions on Power Apparatus and Systems*, vol. PAS-89, no. 3, 1970, pp. 380–386;
- CIGRE Working Group 22.05, "Permanent Elongation of Conductors. Predictor Equations and Evaluation Methods", *Electra* no. 75, 1981, pp. 63–98.

Until they are in hand, nothing here is cited from them, no coefficient is shipped, and the family of forms below — the one of the design note of 2026-11-10 — is **not confirmed against them** (the file format may still change). In hand is CIGRE Technical Brochure 324 only, which names the effect among the uncertainties of hot sags without giving a law for it. Every coefficient is therefore **the user's**, from the `source` the wire file must name; every result computed with a law says so and repeats that source. The tests and benchmarks use invented coefficients, named as such.

**The law** (`[cable.hot_creep]`), in microstrain:

\\[ \varepsilon = k\, s^{a}\, t^{b}\, g(T) \\]

\\( s \\): the tension over the whole area in MPa, or the tension in percent of the RTS; \\( t \\): hours; \\( 0 < b < 1 \\); \\( g = e^{c\,(T - T_{ref})} \\), \\( (T / T_{ref})^{c} \\) (°C) or 1; it applies at or above a temperature the wire file gives.

**The stages** (the line's *time at high temperature*: hours at a conductor temperature), taken in the order of rising temperature, whatever the order typed. For stage \\( i \\):

1. the section's mean tension \\( \bar T_i \\) in still air, bare, at the stage's temperature, in the state reached so far (the state after creep, longer by the hot creep so far): one solve of the section by the ruling-span model; \\( s_i \\) from it;
2. **strain hardening** — the creep rate depends on the strain reached: the stage starts at the *equivalent time* at which its own stress and temperature would have given the strain so far, \\( t_{eq} = \left(\varepsilon_{i-1} / (k\, s_i^{a}\, g(T_i))\right)^{1/b} \\), and \\( \varepsilon_i = k\, s_i^{a}\,(t_{eq} + t_i)^{b}\, g(T_i) \\).

The sum \\( \varepsilon_{hot} \\) lengthens the whole conductor in the state **after creep** (no weight added): the unstressed length times \\( 1 + \varepsilon_{hot} \\), on top of the creep curve's set or the linear models' stretch, by the ruling span and by the finite elements alike. Initial and after-load states are unchanged; Max Sag takes it through its after-creep state.

Hand check (invented coefficients \\( k = 1 \\), \\( a = 1.3 \\), \\( b = 0.16 \\), \\( g = e^{0.02 (T - 20)} \\), 30 MPa held): 500 h at 100 °C give \\( 30^{1.3} \times 500^{0.16} \times e^{1.6} \\) = 1114.2 µε; then 100 h at 150 °C start at \\( t_{eq} \\) = 0.9652 h and reach 2344.7 µε — under the 3455.3 µε of the two stages taken from fresh.

- **Conservative:** the tension is **held** at its value at the start of each stage (it falls as the wire creeps, and the creep with it).
- **Conservative:** the hot creep is **added** to the state after creep, not merged with the creep curve's own time (the two overlap in reality; the design's open question, the recommended option).
- **Conservative:** it lengthens the whole conductor also above a bimetallic wire's knee point, where slack aluminium would not pull the core longer.
- **NOT ON THE SAFE SIDE — a value is needed:** a wire type without a law on a line with a time at high temperature: its hot creep is **not counted**; every result of such a section after creep says so ("wire type X gives no law of creep at elevated temperature — its creep during … is not counted, so its sag after creep can be larger; give the wire type its law"). A stage below the law's own range is left out and said.
- **Not covered:** the loss of strength by annealing at these temperatures (a separate check, not made); whether the law fits the conductor (its family, its range): the user's responsibility — the `source` is shown with every result.

Cost: one solve of the section per stage (about a millisecond for ten spans), once per section, kept with its final state.

*Validation* (mechanism only, invented coefficients): `hotcreep-001…003` (`benchmarks/sagtension/hot-creep.toml`) — the law and the equivalent time by hand; a 300 m span after two stages against an independent chain of stages and change of state (2477.1 µε; 14 927.5 N and 11.81 m after creep at 10 °C against 22 136.2 N and 7.97 m without the stages), by ruling span and by finite elements.

## Bimetallic wires above the knee point

*Built 2026-11-11 (roadmap O22 item 1), in active development.* The outer strands of a bimetallic wire (aluminium on steel) expand more than its core. Heated at a given tension, they unload onto the core; at the **knee point** they carry nothing. What they do beyond it is not settled by the wire's elastic data, and three models are in use (`ohl_cables::BimetallicUse`; the wire type's `bimetallic_behavior` and `max_virtual_compression`, else the line's bimetallic conductor model):

| Model | Above the knee point | Hot sag | Tension |
|---|---|---|---|
| **compression without limit** (the default) | the outer strands are pushed into compression by the core; the wire keeps the composite's modulus and expansion | the **largest** of the three | the lowest |
| compression up to a limit (a virtual stress on the total area) | as above until the limit, then the core alone, the outer strands holding their limit load | between | between |
| bird cage (no compression) | the outer strands are slack; the core alone, with its expansion | the **smallest** | the highest |

Why the default sags most: above the knee the composite goes on expanding with \\( \bar\alpha = \sum E_iA_i\alpha_i / \sum E_iA_i \\), the core alone only with \\( \alpha_c < \bar\alpha \\) — the wire in compression is the longer one. On the textbook wire of the benchmark (\\( E_oA_o \\) = 22.154 MN, \\( E_cA_c \\) = 12.502 MN, \\( \bar\alpha \\) = 18.85·10⁻⁶ /K, \\( \alpha_c \\) = 11.5·10⁻⁶ /K) at 17 kN and 130 K above the reference: composite \\( 17\,000 / 34.656\text{ MN} + 18.85 \cdot 10^{-6} \cdot 130 = 2941 \\) µstrain, core alone \\( 17\,000 / 12.502\text{ MN} + 11.5 \cdot 10^{-6} \cdot 130 = 2855 \\) µstrain: 86 µstrain longer. On its 300 m span strung at 28 kN and 20 °C, at 150 °C: compression without limit **10.644 m, 16 858 N** (`tbbim-003`), bird cage **10.523 m, 17 052 N** (`tbbim-002`) — 0.121 m of sag and 1.1 % of tension apart. Below the knee point (140.64 °C there) the models are one and the same.

**Conservative:** the default — compression without limit — is the upper bound of the hot sag: on the safe side for clearances. It stays the default.

**NOT ON THE SAFE SIDE**, and said on the results:

- **A bird cage or a compression limit** gives a hot sag at or near the lower bound. Every result of a line with such a wire type says so, naming the wire type and its sections (`ohl_line::bimetallic_notes`: `ohl line`, `ohl tensions` and the wire tension check, the clearance-zone check, `ohl internal`, the thermal results, `ohl sagtension` for its wire type): "NOT ON THE SAFE SIDE: wire type X (sections …) modelled as a bird cage: above the knee point its hot sag is smaller than with the outer strands in compression (0.12 m in 10.6 m on the 300 m benchmark span at 150 °C)". The default says itself too, without the mark: "outer strands take compression without limit above the knee point (the default) — the largest hot sag of the models, on the safe side for clearances".
- **The tension above the knee point under the default** is the lower bound (about 1 % on the benchmark). It cannot be made conservative without giving up the sag's bound, so each solved weather case flags the spans whose state is past the knee point (`SectionShape::flags`, shown with the case's warnings): "span 2: outer strands in compression (3.2 MPa virtual): NOT ON THE SAFE SIDE for the tension — a bird cage gives the higher one, so the real tension can be higher; check the tension with the bird cage model too". A bird cage's span past the knee: "outer strands slack (bird cage): NOT ON THE SAFE SIDE for the sag — compression without limit (the default model) gives the larger one; check the sag with it"; a span at its compression limit is flagged for both. Below the knee point nothing is flagged: the models agree. For a tension limit to hold whatever the model, check the hot cases with the wire type as a bird cage as well (tensions govern in cold or loaded cases, where the knee is far).

**Where the state is tested.** At each span's mean tension and its own case's temperature, in the case's material state: by the stress-strain model's component loads (`Mechanics::outer_state`: the outer strands' load before their limit — in tension, in compression with its virtual stress = load / total area, at the limit, or slack) for the ruling span and for the finite elements with curves; for a linear bimetallic wire in the finite elements by the closed form of the composite from the stringing temperature (\\( E_oA_o(\varepsilon - \alpha_o \Delta t) < 0 \\) with \\( \varepsilon = \bar T / EA + \bar\alpha \Delta t \\)), every span of a section on its [core branch](wirefe.md) at once. A model counts as "without limit" when its limit is at least ten times the wire's rated tensile strength (the default's 10⁷ psi and anything like it).

**Exact:** the compression the strands really take before they bulge, which depends on the stranding and its history — a value only tests or the maker give; then `max_virtual_compression`, flagged as above. *Source:* CIGRE TB 324, *Sag-tension calculation methods for overhead lines* (2007), section on aluminium compression (p. 42–43): it reports measured compressive stresses of 7 to 21 MPa in the aluminium, scattered, and the two views of the matter by its references 19 (Rawlins) and 20 (Barrett and Nigol) — cited here as the brochure cites them; the two papers themselves were not at hand. Its comparison of methods at 120 °C (p. 67, final sag of its example) gives 7.00 m without aluminium compression, 7.32 m with 20 MPa at most and 7.76 m with a constant modulus: the same order as above. No number of the brochure is used by the calculation; the limit is the wire type's data.

*Validation:* `tbbim-001…003` ([Textbook and published cases](../validation/textbook.md)); unit tests of the three models, the notes and the flags (`ohl-cables`, `ohl-line`: no flag at 60 °C, every span flagged at 180 °C, in both methods).

### Gap-type conductors

*Built, in active development (not approved yet) — the mechanism; **its source is missing**.* In a gap-type conductor the outer layers can slide on the core, and the conductor is strung by tensioning the **core alone**: in the stringing state the outer strands carry nothing. The knee point is then not a consequence of the data, as above, but **the stringing temperature of each section**: above it the core alone (its modulus and its expansion), below it the outer strands pick up load from zero.

**Source.** No primary description of the installation and behaviour of gap-type conductors is among the project's sources. One is to be identified and supplied (the design note of 2026-11-10 names as candidates a CIGRE brochure on conductors for uprating or high-temperature conductors, and an IEC document on gap-type conductors — neither verified; manufacturers' notes do not qualify). Until then this section states the **model**, derived from the two sentences above, and cites nothing; the model is to be checked against the source when it is in hand.

**The model** (`bimetallic_behavior = "gap"`). The outer strands' mechanical strain gets an offset \\( \varepsilon_g \\):

\\[ \varepsilon_o^{mech} = \varepsilon - \alpha_o (t - t_0) - \varepsilon_g, \qquad \varepsilon_c^{mech} = \varepsilon - \alpha_c (t - t_0) \\]

and they take no compression. \\( \varepsilon_g \\) is set by the section's stringing state (initial; \\( \bar T_s \\) the section's mean tension there, \\( t_s \\) its temperature): with \\( \varepsilon_s \\) the strain at which the **core alone** carries \\( \bar T_s \\) at \\( t_s \\),

\\[ \varepsilon_g = \varepsilon_s - \alpha_o (t_s - t_0) \\]

so that the outer strands' strain is zero there. Everything else is the stress-strain model unchanged: the states, the permanent sets (of the components' curves, when given), the ruling span and the finite elements (a gap type always follows its components there, also without curves). The offset belongs to the section: two sections of the same wire strung at different temperatures have different knee points. A stringing given after creep or after load sets it in the initial state worked back.

**The weight.** The data sheet's weight is taken per metre of the conductor **as it lies in the stringing state**: the outer strands, most of the mass, are unstressed at that length; the core is longer than unstressed by \\( \varepsilon_s \\) (0.22 % on the benchmark). **Conservative** in the ruling-span method: the core's own mass per metre is taken too high by \\( \varepsilon_s \\) on its share of the mass (under 0.1 % of the weight). The finite elements keep their usual convention (the weight per metre of the elastic reference length): 0.08 % less weight on the benchmark, within 0.01 % of the split by components — the two methods' sags differ by that (5 mm in 6.4 m).

Hand check (`tbgap`, the bimetallic benchmark's components as a gap type, 300 m at 28 kN at 20 °C): strung, the core alone carries the mean tension 28 034.2 N: \\( \varepsilon_s \\) = 28 034.2 / 12.502 MN = 2242.4 µε = \\( \varepsilon_g \\) (20 °C is the reference temperature). At 60 °C the conductor is exactly a single-material cable of the core (EA 12.502 MN, 11.5·10⁻⁶ /K): 25 450.6 N, 7.063 m. The same components as an ordinary conductor (both unstressed together, a bird cage above its knee) have 22 867.5 N and 7.853 m there: **0.79 m more sag at 60 °C**. At 0 °C the outer strands carry 4217 N of the mean tension.

- **NOT ON THE SAFE SIDE unless the conductor is installed that way:** a gap type's hot sags are far smaller than the same wire's as an ordinary bimetallic conductor. Every result of a line with such a wire type says so, with its sections: "NOT ON THE SAFE SIDE: gap-type wire X (sections …): the outer strands taken as unloaded at each section's stringing state (the core tensioned alone), the core alone above its stringing temperature — a conductor installed otherwise sags more when hot".
- The per-span notes of the knee point (above) are not given for a gap type: above its stringing temperature it is past its knee by its nature.
- **Simplification:** its jumpers are taken as a bird cage (both components unstressed together), and said.
- Not computed: `ohl sagtension` refuses a gap type (its tables are not of a section's stringing state); a line cannot choose "gap" for its wires — it is a wire type's property.
- Creep: the components' own curves; above the stringing temperature only the core's acts (the outer strands carry nothing).

*Validation:* `tbgap-001…003` (`benchmarks/sagtension/textbook-gap.toml`) against an independent calculation by quadrature with the components' strains in closed form; at 60 °C the same value from a plain single-material cable of the core.

## Sagging outputs

What the stringing crew measures, from the states already solved — post-processing only, in `ohl_sagtension::sagging`; `ohl sagtension`'s `[sagging]` and the section window's **Sagging** panel ([Sagging outputs](../user-guide/sagging.md)). The section is in the blocks, initial state, bare, still air, at the conductor temperature of sagging. Each formula is derived here; the textbook formulas and a public-domain library are used only as cross-checks.

**Stopwatch (return wave).** A transverse wave runs along a cable at \\( c = \sqrt{T/\mu} \\) (tension \\( T \\), mass per metre \\( \mu \\); from the wave equation of a string, \\( \mu\,\partial^2 y/\partial t^2 = T\,\partial^2 y/\partial s^2 \\)). Along the catenary \\( T = H\cosh u \\), \\( ds = \cosh u\,dx \\), \\( u = (x - x_m)/C \\), and \\( \mu = q/g \\) with \\( q \\) the span's load per metre (the own weight spread over the stretched wire). A pulse struck at one support and seen back after \\( n \\) round trips takes

\\[ t_n = 2n \int_0^L \frac{ds}{c} = 2n \sqrt{\frac{q}{gH}} \int_0^S \sqrt{\cosh\frac{x - x_m}{C}}\,dx \\]

(composite Simpson, 1024 intervals). For a taut level span (\\( T \approx H \\), \\( L \approx S \\), \\( D = qS^2/8H \\)) this is the field formula \\( t_n = 2n\sqrt{8D/g} \\), i.e. \\( D = g t_n^2/(32 n^2) \\): +0.03 % on the time at 300 m, 28 kN (`sag-001`). **Simplification:** the wave speed of a taut string, \\( \sqrt{T/\mu} \\): the cable's bending stiffness and the sag's coupling of transverse and longitudinal waves are left out, as in the field method. A public-domain library takes \\( H \\) for \\( T \\) along the whole arc (+0.06 % here, a slower wave).

**Dynamometer.** It reads the tension along the wire at the clamp where it is inserted: \\( T_A = H\cosh(x_m/C) \\), \\( T_B = H\cosh((S - x_m)/C) \\); \\( T_B - T_A = qh \\) exactly (`sag-002`).

**Transit (angle of sight).** An instrument at \\( (x_i, z_i) \\) in the span's plane (below the wire), the line of sight tangent to the wire at \\( x_t \\): the tangent \\( z = y(x_t) + y'(x_t)(x - x_t) \\) passes through the instrument when

\\[ f(x_t) = y(x_t) + y'(x_t)(x_i - x_t) - z_i = 0, \qquad f'(x_t) = y''(x_t)(x_i - x_t) < 0 \quad (x_t > x_i) \\]

so beyond the instrument there is one tangent point (bisection). The angle is \\( \arctan y'(x_t) \\); the target goes where the line meets the far support's vertical, \\( z_i + y'(x_t)(S - x_i) \\). Hand check, the parabola of a level span with the instrument \\( a \\) below one support and the target \\( b \\) below the other: \\( \sqrt a + \sqrt b = 2\sqrt D \\), tangent at \\( x_t = S\sqrt{a/4D} \\) (`sag-001`: the parabola 0.01 % off the exact catenary). An instrument above the wire, or a tangent beyond the far support, is refused with the reason.

![A level span with the instrument a below one support, the line of sight tangent to the wire at x_t and the target b below the far support](../images/theory/transit.svg)

*Transit on a level span: the line of sight from the instrument touches the wire at \\( x_t \\) and meets the far support's vertical at the target (schematic).*

**Inclined-span correction.** A level-span sag chart gives \\( D_{level} = C(\cosh(S/2C) - 1) \\); the inclined span's sag (vertical, where the wire is parallel to the chord) is larger, about \\( D_{level}/\cos\theta \\) since the load is per metre of wire. The correction is the exact difference, \\( D - D_{level} \\) (`sag-002`: 0.0883 m on 300 m +50 m; \\( D_{level}(1/\cos\theta - 1) \\) gives 0.0885 m).

**Stringing temperature.** The conductor is rarely at the chart's temperature; the sag per kelvin is the central difference of the section solved at \\( t \pm 0.5 \\) K (each solve exact). Hand check, the parabola of a linear wire: from \\( L = S + 8D^2/3S \\), \\( dL = S(\alpha\,dt + dT/EA) \\) and \\( T \approx qS^2/8D \\),

\\[ \frac{dD}{dt} = \frac{S\alpha}{16D/3S + qS^3/(8D^2 EA)} \\]

(`sag-001`: 0.037345 m/K by the parabola, 0.037429 m/K exact).

**Clipping offsets.** A section sagged in the blocks at one condition keeps, per span, the unstressed lengths \\( L_{0,j}^{sag} \\) of that state; clipped in at another (the conductor at another temperature), the wire has rolled through the blocks to \\( L_{0,j}^{clip} \\) — over the sheaves (below), or in the simplified model one horizontal tension through the section, a long span taking more slack as \\( H \\) falls (about \\( q^2 S^3\,dH/12H^3 \\) per span). At structure \\( i \\) (after span \\( i \\)) the clamp point lies

\\[ \delta_i = \sum_{j \le i} \left(L_{0,j}^{sag} - L_{0,j}^{clip}\right) \\]

along the unstressed wire from the point at the block, positive into the span ahead; both sets add up to the section's unstressed length, so \\( \delta \\) is zero at the far dead-end (`sag-003`, simplified model: +30.7 mm and −18.0 mm at the two suspension structures of 200/350/250 m, sagged at 15 °C, clipped at 35 °C; `sag-004` over a sheave). Clipped at the sagging temperature the offsets are zero: the wire is clipped in as it lies in the blocks (over sheaves too: clamping it where it runs over the sheave changes nothing in the equilibrium).

**In the blocks: over frictionless sheaves** (the default; it replaces the equal-\\( H \\) model of before, kept as the option *simplified (equal H)*, Project › Criteria › Calculation options, the line's `solver.blocks`). The wire runs over a sheave at every suspension clamp of a section in the blocks; a frictionless sheave passes the tension **along the wire**, so in every weather case — the stringing state included — the wire's tension is the same on both sides of each sheave, not its horizontal tension. On a catenary of load \\( w \\) per metre of wire \\( T = H + w\,(z - z_{low}) \\) along it, so at the sheave at \\( B \\) between spans 1 and 2

\\[ H_1 + w\,(z_B - z_{low,1}) = H_2 + w\,(z_B - z_{low,2}), \qquad \sum_i L_{0,i}(H_i) = L_0 \\]

(with ice and wind, the tension at each end is the magnitude of the span's end force under its load). The section's unstressed length \\( L_0 \\) is what it was: every span sagged at the given tension — the horizontal tension in the ruling span — with the strings plumb, at the stringing temperature; the sheaves then share it out. Existing data keep their meaning, but **at the stringing temperature the spans' \\( H \\) now differ slightly from the given one** on unequal or inclined spans. The solve (`ohl_sagtension::sheaves`): one unknown, the first span's \\( H_1 \\); each next span's \\( H \\) from the equal tension at the sheave before it (a bracketed secant per span, the root at or below the tension there since \\( T \ge H \\)); the section's length is the residual (a bracketed secant on \\( H_1 \\): every \\( H \\) rises with it, so the length needed falls). **Too slack, and the search climbs back.** Its first bracket lies 1 % either side of the equal-\\( H \\) tension and widens by halving or doubling; on a section climbing steadily the sheaves raise \\( H \\) uphill by 10–15 % (an earth wire at 9 kN over four spans rising 25–40 m each), so the first lower end leaves too much wire and is halved, far below the root. There a span may have no tension matching the sheave before it: its tension at that sheave, \\( T = H + w\,(z - z_{low}) \\), has a least value (below it the slack branch, where the tension rises again as \\( H \\) falls) above the tension the span before brings. Such a span answers **too slack** — the first span's tension too low — and the search moves back up; so does a span of the finite-element section whose element fails while **far too slack** (\\( 2H < q\,S \\), \\( S \\) its extent across its load: the non-linear section's rule). Before, such a probe went on halving \\( H \\) towards zero, where the finite-element span failed ("cable element did not converge", near 0.3 N) and the section was not made, although it could be solved; a sag-tension section's search took a step from the closest span it had tried instead, which is no root (since then a few of their results differ in the last digits, by up to 2.7·10⁻¹² of \\( H \\), as precise as before against a reference: decision 2026-12-13). Exit clauses: the solver's budget on \\( H_1 \\), 200 steps per span. In the line's finite-element sections (`solve::over_sheaves`) each span is the elastic catenary element with its own load (its ice and wind per stretched metre a fixed point around the sharing, as before), and the strings swing to the sheaves' resultant **along the line too**: equal tension on both sides of a sheave leaves a pull along the line on unequal or inclined spans, which the string balances by swinging towards the span with the larger horizontal tension (each clamp's assembly solved alone under the wires' pull with its part along the line the sheaves'; the fixed point of the rolling, ≤ 1 µm, 20 passes; where they do not settle, [the clamps and the sharing together](#a-suspension-string-the-wire-lifts)). Hand check (`sag-004`, two spans 300 m +40 m and 250 m −30 m at 28 kN): the parabola gives \\( z_B - z_{low} \\) of 42.0 m and 32.1 m, so \\( H_2 - H_1 = 15.96 \times 9.9 = 158 \\) N (exact 157.4 N; an independent reference with Newton on both \\( H \\), `benchmarks/sagtension/reference_sheaves.py`). Unequal level spans differ too, by \\( w\,(D_2 - D_1) \\): the longer span carries less \\( H \\).

On the synthetic example's first section (four spans, strung at 25 kN at 15 °C) the sheaves change the spans' horizontal tensions by up to 159 N (0.6 %; at 15 °C −52 N to +59 N, under ice and at 80 °C similar), their sags by up to 37 mm, and the clipping offsets (sagged at 15 °C, clipped at 35 °C) by up to 0.8 mm. **Every result of a section in the blocks changes this slightly** (decision log). A clipped-in section is not affected; the ruling-span method keeps one \\( H \\) (it is itself the equal-\\( H \\) simplification).

**Simplification:** the wire runs over the sheave at the clamp point: the sheave's radius (the wire touching it a little before and after the clamp point, a few centimetres) is left out. Exact: the sheave's geometry, the wire wrapped over it.

**Simplification:** frictionless sheaves. Real sheaves hold back a little of the tension (their bearing friction), so the tension falls from the pulling end through the section; with it the spans' tensions and the clipping offsets differ by the friction's share, either way per span. Exact: a tension ratio per sheave and the pulling end (later, roadmap).

**A section too slack for the sheaves** (built, in active development, not approved yet). Where a span hangs by more than about a fifth of its length, the search over the sheaves can end with a state that holds less than \\( L_0 \\). Such a state is no solution: with \\( L_0 \\) from the simplified model, which always holds it all, the section counts as *not solved* where the unstressed lengths at stringing add up to less than \\( (1 - 10^{-9})\,L_0 \\), or where the solved wire of a weather case is shorter than \\( (1 - 2\cdot10^{-4})\,L_0 \\) stretched by its temperature and its least horizontal tension. That stretch is the least it can have, so a sound section is never named for it. **NOT ON THE SAFE SIDE:** where a load case breaks the whole phase in a span, only the first is looked at. *Left out:* how much wire the other spans then hold. *Why it can be unsafe:* wire lost in that case alone makes the loads too small. *What makes it safe:* the simplified model, or a tighter wire. The loads name each such section of which another span hangs by more than a tenth of its length (2026-12-30; half of the least at which any was seen to lose wire) ([guide](../user-guide/terrain.md#a-section-too-slack-for-its-suspension-clamps)).

**Simplification (option *simplified (equal H)*):** one horizontal tension through the section, the strings plumb along the line, as before 2026-10-25. On inclined or unequal spans the spans' tensions differ from the sheaves' by about the load per metre times the difference of their ends' heights above their low points (0.6 %, sags a few centimetres on the example); for comparison with the former results and with programs that use it.

**Simplification:** the clipping offsets are given along the unstressed wire; along the stretched wire they are \\( 1 + \varepsilon \\) (about \\( 10^{-3} \\)) longer — micrometres.

*Validation:* `sag-001…004` (hand derivations above and independent references with other numerics: Gauss–Legendre in the arc parameter, Newton for the tangent; `sag-004` Newton on both spans' \\( H \\)).

### A suspension string the wire lifts

*Built, in active development (not approved yet).* At a structure standing low between its neighbours the wire's slopes can pull a suspension string **up** (a negative weight span), most in the cold, when the wire is tight. The string is a bar hinged at its top that takes tension only, so it hangs as long as the pull down at its clamp is larger than nothing, slants where the wire takes part of its own weight, and stands up where the wire pulls it up.

**Why the passes do not settle there.** The passes above share the wire out between the clamps where they are, then let each string hang to the pull found there. With the clamp \\( 2L \\) higher (\\( L \\) the string's length) the wire pulls up with less force, by \\( k\,\Delta z \\), \\( k \\) the wire's stiffness at the clamp (\\( \Sigma H/S \\) and more). Where the wire lifts the low clamp and rests on the high one, a pass from the low place throws the string up and the next one down, for ever; more passes do not help. The balance lies between the two, the string slanting with little force in it.

**The balance.** Where 20 passes do not settle, the clamps and the sharing are solved together (`ohl_wirefe::Model::solve_rolling`, called by `solve::lifted`). The unknowns are the positions \\( x \\) of the free nodes and the spans' unstressed lengths \\( \ell_s \\):

\\[ F_i(x, \ell) = 0, \qquad T_{end,s}(x, \ell) = T_{start,s+1}(x, \ell), \qquad \sum_s \ell_s = L_0 \\]

— the forces at every clamp (both wires, half the string's weight, a counterweight and jumpers, the string's pull along itself) and at every joint of an assembly, the tension equal on both sides of every sheave, the section's length kept. These are what the passes ask for; where the passes settle they settle at a solution of them. (*Simplified (equal H)*: the horizontal tensions equal, and the clamps held along the line where the strings are plumb, as in its passes.) The derivative of a span's end forces by its length follows from its tangent stiffness \\( K \\), its end force \\( F_j \\) and its load \\( q \\) per unstressed metre,

\\[ \frac{\partial F_i}{\partial \ell} = \left(\frac{1}{EA} + \frac{1}{T_j}\right) K F_j, \qquad \frac{\partial F_j}{\partial \ell} = q - \frac{\partial F_i}{\partial \ell}, \\]

and the lengths are eliminated, which leaves the stiffness \\( S \\) of the clamps **with the wire free to run over the sheaves**. The steps are implicit steps of the motion down the forces, \\( (S + \mu I)\,dx = F \\), \\( \mu \\) falling with the forces until the step is Newton's (pseudo-transient continuation: C. T. Kelley, D. E. Keyes, "Convergence analysis of pseudo-transient continuation", *SIAM Journal on Numerical Analysis* 35(2), 1998, pp. 508–523). A place counts only when the largest unbalanced force and the largest difference at a sheave are within the solver's usual [tolerance](wirefe.md#newtonraphson) and the last step was under 0.1 µm: the forces are tested, not only that it stopped. The loads are then made again for the clamps found, until these move less than 1 µm.

**Which balance.** Only a **stable** one is taken: the least eigenvalue of \\( S \\) above zero, so that a small push brings the clamp back. It is looked for from two starts, the strings as strung and the strings turned up. In every section of the tests both lead to the same place, and it is expected so: raising a clamp always eases the wire's pull up on it, so for a single lifted string there is one place where the pull and the string balance (for several in one section this is not proved, hence the two starts and the rule). Where they would not, the one of **lower potential energy** is taken (the strain energy of wire and strings less the work of the loads), the rule used for [a jumper without wind](jumpers.md#a-second-shape-in-still-air). The starts are the section's own, so a result does not depend on the cases solved before it, nor on the number of threads. If neither start leads to a stable balance the section is **not solved**, and the error names the strings, the load on each, the weather case and what helps.

**What is said.** The wire **lifts** a string when what hangs on its lower end — the wires, a counterweight, jumpers — pulls up together, the string's own weight not counted. Every solve that ends so names the structure, the string, that pull, and **the force that would keep the string hanging**: the section is solved once more with its lengths as they are, the string taken away and its clamp tied down at the height where it hangs plumb. This force is the larger one — the wire has eased its pull by rising — and a counterweight of that weight keeps the string hanging at its full height. A smaller one can be enough to stop the lifting, the string then slanting below its top; the wire's pull eases as the clamp rises, so the least weight is found by trying. (By the ruling-span method, which has no strings, only the pull up is given.) A string that may take compression and is braced is not named: a post insulator, or a V pushing with its legs, holds the clamp down. Such a V is named once the wire has swung it up about its points, its clamp above them all. A single string hinged at its top is named whatever compression it may take: it turns over.

**Simplification (NOT ON THE SAFE SIDE):** a lifted string is free to slant and to stand up. *Left out:* the arm and the structure in its way, and that a string of insulators and its fittings is not made to be pushed or turned over. *Why it can be unsafe:* a real string is caught by the arm or its own fittings, so the wire can lie up to about twice the string's length lower than solved (less clearance to the ground, higher fields there) or nearer to the structure, and the wire pushes the string and the arm up by as much as the force that would keep the string hanging, more than the load solved. *What makes it safe:* every suspension string hanging in every weather case: a counterweight of more than that force, a tension structure there, or less tension. Until then no clearance, load or field at that structure and its two spans should be relied on.

*Tests* (`ohl-line`, `solve::lifted_tests`; invented sections of 3 and 8 spans): every balance is checked outside the solver — each span's wire laid from its clamp by integrating \\( dT/ds = -q \\), \\( dr/ds = (1 + T/EA)\,T/|T| \\) reaches the next clamp, the forces at each clamp add up to less than 0.01 N, the tensions at each sheave are equal to 0.01 N, the lengths add up to \\( L_0 \\); a string exactly at its turning point and with 0.01 N and 1 N more or less; the force given does keep the string hanging. `ohl-wirefe`, `model::rolling`: the stiffness \\( S \\) against the change of the energy.

### Stringing charts and the clipping offsets of a pull

Post-processing only, in `ohl_construction` (the app's Project › Sections › **Stringing chart** and **Clipping offsets of a pull**, `ohl stringing`; [Stringing charts](../user-guide/stringing-charts.md)): no formula of the solve is new; each number is one the line already gives.

**States.** *Initial, in the blocks*: at each temperature of the chart the section window's Sagging panel ([above](#sagging-outputs)), the section's unstressed length as strung, bare, still air, over frictionless sheaves (or one \\( H \\), the option *simplified (equal H)*); the numbers are the panel's, bit for bit (tested). *Initial, as solved*, *Final after creep* and *Final after load*: the section solved by the line's own solve in still air at each temperature, its method and stringing as they are, its condition set to the state (the final states need the weather cases of Criteria › Creep-Stretch, [Tension criteria](#tension-criteria)); the numbers are the line's, bit for bit (tested). A section clipped in hangs on its strings in these; one in the blocks runs over its sheaves.

**Columns.** Sag: the largest vertical distance below the chord between the clamps (where the wire is parallel to the chord). \\( H \\): the span's horizontal tension per wire of a bundle. Catenary constant \\( C = H / w \\), \\( w \\) the bare wire's weight per metre as strung (bimetallic wires as the line takes them). Return waves: the stopwatch time of [above](#sagging-outputs) for each of two numbers of waves \\( n_1, n_2 \\); the integral does not depend on \\( n \\), so \\( t_{n_2} = t_{n_1}\, n_2 / n_1 \\) exactly. In the solved states the time is that of the catenary of the span's solved \\( H \\) and \\( w \\) through its two clamp points (the solved wire's own shape between them differs by its point loads and elastic stretch: none in still air on a bare wire, the stretch some \\( 10^{-3} \\), a few hundredths of a percent on the time). Ruling span: \\( S_r = \sqrt{\sum S_i^3 / \sum S_i} \\) ([Tension sections](#tension-sections)) of the spans between the clamps at stringing, reported for reference only; every number of the chart is span by span.

**The clipping offsets of a pull.** A pull runs one wire out through the blocks of consecutive sections of one conductor path; each section is sagged and dead-ended, then clipped in. Here each section of the pull is taken as sagged and dead-ended on its own at the sagging temperature and clipped in at the clipping temperature: its offsets are the Sagging panel's \\( \delta_i \\) ([above](#sagging-outputs)), zero at its dead-ends; a structure where two sections of the pull meet is written once, offset zero. The sizes are added up, \\( \sum_i |\delta_i| \\) (the wire moved at all the clamps), and the largest is given with its sign. **Sign:** positive into the span ahead (towards the pull's end), along the unstressed wire from the mark made in the blocks; some practice counts the other way round (positive back), which the report says.

**Simplification:** each section of a pull is sagged and dead-ended on its own. A wire run on through a dead-end's blocks into the next section and sagged over both at once, or a pull ending inside a section (a temporary snub), shares the slack differently; this needs a solve of the wire over the sheaves of several sections at once, not built (roadmap O30).

**Simplification (NOT ON THE SAFE SIDE):** frictionless sheaves ([above](#sagging-outputs)). *Left out:* the sheaves' bearing friction, which holds back some tension, so it falls from the pulling end through the section. *Why it can be unsafe:* a span far from the pulling end can be sagged with less tension than the chart's and hang lower after clipping in: less clearance. *What makes it safe:* sag the section on control spans near both of its ends, check the sags after clipping in (e.g. Checks › As-built wires), and keep the clearance margins of the design.

**Simplification (NOT ON THE SAFE SIDE):** the return-wave time of a taut string ([above](#sagging-outputs)). *Left out:* the wire's bending stiffness and the coupling of the sag with the wave. *Why it can be unsafe:* stiffness makes the wave run a little faster, so at the chart's sag the stopwatch reads a little less than the chart, and a crew waiting for the chart's time lets the wire sag a little more. *What makes it safe:* check the sag of a control span by sight (transit or target) as well, and keep the clearance margins of the design.

**Simplification (NOT ON THE SAFE SIDE):** one wire temperature along a pull. *Left out:* the temperature varying along the wire (sun and shade, wind). *Why it can be unsafe:* where the wire is warmer than taken at sagging it is sagged too tight there and too slack elsewhere, and the offsets are off by as much. *What makes it safe:* sag and clip in when the wire's temperature is even (overcast, little wind), measure it in more than one place, and give the temperatures measured.

*Tests:* `in_the_blocks_it_is_the_sagging_panel`, `as_solved_it_is_the_line_solve`, `simplified_it_is_the_equal_h_section` (against the sag-tension library's own equal-\\( H \\) section), `one_section_gives_its_sagging_table_offsets`, `two_sections_join_at_their_dead_end`.

## Not yet included

- Time-based creep at ordinary temperatures (the creep curve, or the linear models' shift, is one state "after creep"); creep at elevated temperature has its mechanism ([above](#creep-at-elevated-temperature)) but **no law**: the sources are missing.
- Sheave friction in the blocks (a tension ratio per sheave and the pulling end): later (the sheaves are frictionless, above).
- Validation of the non-linear method against published cases: waits for published reference data (no tables typed from memory); see the roadmap (open point O11).

Results must be verified by a qualified engineer.
