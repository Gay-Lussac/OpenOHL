# Gusset plates and their welds

Implemented in the design codes' bundled plugins since 2026-11-18 — ASCE
10-97 in `plugins/codes/asce10/src/joints.rs` (`bolted`, `weld`,
`PlateCheck`, `Checked::governing`; the core's `plates.rs` until then),
SIA 263:2013 in `plugins/codes/sia263/src/joints.rs` (`bolted`, `weld`,
`contact_width`, `weld_with`, `line_force`), the same checks moved there,
reached through the plugin interface `joint-check-moments` (2026-11-18:
`joint-check-full`'s records with what acts on a part beside its force)
with the structure's parameter file for the plugin; what both codes do
alike is in `plugins/codes/lattice-common/src/joints.rs` (one call with every
part and case; `crates/ohl-structures-fe/src/plates.rs` keeps the parts'
records) — with the geometry and
forces of `apps/structure/ohl-structure-link/src/plate_checks.rs`
(`plate_plans`, `plate_usage`, the weld's force, the distances to the
plate's edge), run with every case of OHL-Structure's analysis (Results ›
Run) and shown in Joint details and the structure report. Built, in
active development (not approved yet); pre-alpha: results must be
verified by a qualified engineer.

**Sources.** ASCE 10-97, *Design of Latticed Steel Transmission
Structures* (American Society of Civil Engineers), and SIA 263:2013,
*Construction en acier* (Swiss Society of Engineers and Architects).
Clause, table, figure and equation numbers below are the standards'. The
plates are checked by the structure's capacity method (`[analysis]
capacity`); the **simple check** checks neither plates nor welds (said in
the results).

Every assumption below is marked **on the safe side** (conservative) or
**not on the safe side**.

**What is not checked** for want of data (2026-12-25) is said **NOT ON THE
SAFE SIDE** with the part's result, never as a remark: *… not checked (no
pitch) — it can govern, the usage then higher than shown; give the pitch*.
So for a strength, a pitch or an edge of the plate that is not known, a
bolt SIA 263's Table 17 does not have, and the contact (88) of a weld
between plates without a yield strength. A value that is **not a number**
in a part's data or forces: nothing of the part is checked, said the same
way (2026-12-26; OpenOHL refuses one in a file already).

## What is checked, per case

The bolts holding a plate onto the joint's leg and the bolts onto a member at a joint under the members' forces together (2026-11-19) are on the page [Joint bolt groups and the leg's bearing](joint-groups.md).

For each gusset plate (`[[plate]]`) and each case solved:

- **per member bolting onto the plate** (`onto` the plate): its bolts'
  bearing on the plate, the plate's block shear (tearing) round the
  member's bolt group, the plate's section across the bolt group, and the
  plate's end and edge distances from those bolts;
- **per weld between two plates** (a welded plate,
  [`[[plate.weld]]`](../development/data-model.md)): the force it carries
  against its resistance.

The force is the member's **axial force** at the joint from the analysis
(tension positive), and for a frame member since 2026-11-18 its **end
shear and moments** at its bolts ([below](#a-frame-members-end-shear-and-moments);
before, not taken — not on the safe side, said). The case's strength
factor \\( \phi \\) multiplies every resistance, as for the members.

A part's usage is its largest share over its checks. A distance is kept
or not: it counts only when it is not kept (its share above 1), never as
a share of a resistance.

## Where no code gives minimum bolt distances

A plate's outline worked out keeps the member end's minimum end distance
along the member and edge distance across it from every bolt onto it —
the design code's (its plugin's `bolt-distances`, with the plate's
thickness and steel and the bolt's force). Where no code gives any — the
simple check, a plugin without minimum distances, or one that gives none
for the bolt — the outline, the bolt tools, the bolt layout form and the
joint layout keep the structure's **default minimums** (decided 2026-11-18: `[default_bolt_minimums]`, editable in OHL-Structure's Design
› Analysis): end and edge 1.5, spacing 3 bolt diameters to start with —
the values the joints' drawing already assumed. They are a **default
minimum, assumed, not a code's**, said so wherever shown, and never take
the place of a code's own minimums. They take no force: a code's
force-dependent minimum (ASCE 10-97 4.5.1's \\( 1.2P/(f_u t) \\)) can be
larger, so they are **NOT ON THE SAFE SIDE** in that sense — said with
them where a plugin gives none (the simple check checks no joint).

## A plate's outline as cut

Every check below measures to the plate's outline **as written** (given,
or worked out round its bolts): the end and edge distances, the block
shear's paths to the edge, the width a section is checked with (at most
the plate's own width through the bolts) and the strut's free length to
the edge. Since 2026-11-20 the automatic joint layout may give a plate an
outline that **stops short of the work point** and is cut straight short of
steel it would run into ([joint layout](joint-layout.md#a-plate-stopping-short-of-what-it-would-run-into-a)):
round each member's leg from where it crosses the flange's toe over its
bolts, each bolt's end and edge distances, and the flange under them. The
checks are unchanged and take that outline as it is: a shorter plate gives
shorter paths and a narrower width where it is narrower (*as built*). The
strut's free length then reaches at least the flange's toe: the whole of
the plate's free part beyond the flange is in it (*on the safe side* for
that part). Where the plate lies on the flange it is held there on one side
only, by contact — *an assumption*, as before; a plate round the work point
had a longer free length to its edge, so the short plate's strut check is
less conservative than before, though not shorter than its free part.

## The bolt group in the plate

![Left: a member in tension bolted onto a gusset plate by two gauge lines of three bolts, with the pitch p, the span between the outer lines, the end distance e1 to the plate's edge in the force's direction, the edge distance e2, and the block shear path: two shear planes along the outer gauge lines and the tension plane between them. Right: a fillet weld between plates at θ with its throat a and contact width s](../images/theory/joint-plate.svg)

From the bolts where Joint details places them (the connection's layout
or bolt points, in the plate's plane):

- **gauge lines**: the bolts' places across the member (within 2 mm);
  bolts per line, the **pitch** \\( p \\) (the least between two bolts on a
  line) and the **span** between the outer lines;
- **end distance** \\( e_1 \\): from the bolts to the plate's outline
  along the member, in the force's direction — away from the joint for a
  member in tension, towards it in compression; the least over the bolts
  (**on the safe side**: the bolt nearest the edge);
- **edge distance** \\( e_2 \\): from the bolts to the outline across the
  member, the nearer side, the least over the bolts;
- **the width the section crosses** \\( w \\): neither standard gives a
  gusset plate's effective width. Taken as the bolt group's span plus the
  code's minimum edge distance on each side (ASCE 10-97 4.5.3, SIA 263
  Table 17 \\( e_2 \\)), or the plate's own width through the bolts when
  narrower (**on the safe side**: the plate is at least that wide where it
  keeps the code's edges, and no spreading of the force into the plate —
  a Whitmore section — is counted; neither standard gives one). The edge
  distance is the one **for no force** (2026-12-26; built, in active
  development, not approved yet): ASCE 10-97's
  \\( 0.85\,\max(1.3\,d,\ t + d/2) + 1/16 \\) in. (Eqs. 4.5-2, 4.5-3, 4.5-7),
  without the part that grows with the force on the bolt (Eq. 4.5-1).
  Before, the largest force a bolt can pass was taken where no analysis gave
  one, and the plate was assumed the wider, and so the stronger, the more
  its bolts can carry — the widest where their strength is not known (M16
  in 10 mm: 26 mm on each side instead of 19 mm). SIA 263's Table 17 takes
  no force: nothing changes;
- the hole \\( d_0 \\): the connection's, else the standard hole of each
  code; the plate's steel: its material in the section library, else the
  weakest steel of the members bolted onto it (**assumed**, said; not
  necessarily on the safe side if the plate is of a weaker steel than
  every member onto it).

The bolts are taken to share the force equally (ASCE 10-97 4.1).

**A member bolted onto two plates** (both legs bolted, the other leg onto
a plate of its own — `other_onto`, two plates at 90°, apart or welded;
2026-11-08): each plate is checked for the member's **whole force**
(**conservative**, said in each plate's check). How the force splits
between an angle's two legs depends on their stiffness and on how the
bolts slip, and neither standard gives it; a share by the bolts on each
leg would be **not on the safe side** for the plate whose leg draws more.
Exact: the split from a model of the joint, or given.

## ASCE 10-97

| Check | Resistance | Source |
|---|---|---|
| bearing | \\( n \cdot 1.5\,F_u\,d\,t \\), \\( F_u \\) the lower of the plate's and the bolt's | 4.4 |
| block shear | \\( P = 0.60\,A_v F_u + A_t F_y \\) | 3.10.2, Eq. 3.10-1 |
| net section (tension) | \\( F_y\,t\,(w - n_\text{lines}\,d_h) \\) | 3.10.1 |
| end distance | \\( e_1 \ge \max(1.2P/(F_u t),\ 1.3d,\ t + d/2) \\), \\( P \\) the force per bolt | 4.5.1, Eqs. 4.5-1 to 4.5-3 |
| edge distance | \\( e_2 \ge 0.85\,e_\text{min} + 1/16 \\) in. | 4.5.3, Eq. 4.5-7 |

- \\( d_h \\): the hole + 1/16 in. (1.6 mm), holes taken as punched
  (3.10.1, 3.10.2; **on the safe side** for drilled holes).
- **Block shear**: the standard states Eq. 3.10-1 for angles bolted by
  one leg. The plate's block is taken with the same formula: two shear
  planes along the outer gauge lines from the plate's edge to the
  innermost bolt, \\( A_v = 2t\,(e_1 + (n-1)p - (n - \tfrac12)d_h) \\), and
  the tension plane between the outer lines,
  \\( A_t = t\,(\text{span} - (n_\text{lines} - 1)d_h) \\). This
  **applies a rule the standard gives for angles to a plate** — said in
  every result. **And towards the plate's side edge** (2026-11-08;
  before, not checked — not on the safe side for a bolt group near a
  side edge): the angle's own block of Eq. 3.10-1, one shear plane along
  the gauge line farthest from that edge,
  \\( A_v = t\,(e_1 + (n-1)p - (n - \tfrac12)d_h) \\), and the tension
  plane from it to the side edge across the other lines,
  \\( A_t = t\,(e_2 + \text{span} - (n_\text{lines} - \tfrac12)d_h) \\),
  \\( e_2 \\) the outer lines' distance to the nearer side edge; the
  weaker governs. Unit test: the plate below, towards a 30 mm side edge,
  \\( A_v = A_t = 606 \\) mm², 400.6 kN. A side edge not reached: that
  path not checked, said (not on the safe side: a tear along it would not
  be found; give the plate's outline).
- **A plate without an ultimate strength** (2026-12-25): its end and edge
  distances are compared with 1.3 d and t + d/2 alone (Eqs. 4.5-2, 4.5-3);
  bearing and block shear are not checked and Eq. 4.5-1's 1.2 P/(F_u t) is
  left out, said **NOT ON THE SAFE SIDE** (the
  force can ask for more and the bolts tear out; give the plate's ultimate
  strength).
- **Net section**: 3.10.1 is the rule for tension members; the plate's
  section across the bolt group is checked by it in tension only.
- **Edge**: the plate's edges taken as sheared or flame-cut (Eq. 4.5-7,
  the larger edge distance; **on the safe side**).
- **Welds**: ASCE 10-97 gives **no weld resistance** — 5.2.5 leaves
  welding procedures to ANSI/AWS D1.1. Welds are **not checked** under
  ASCE 10-97, said in the results (no rule is invented).
- **Compression**: the standard gives no rule for a gusset plate in
  compression: the plate's buckling as a strut, an assumption on the safe side
  ([below](#a-plate-in-compression-an-assumption); 2026-11-18 — before,
  "plate buckling not checked", said), by its column curve (3.6) with
  \\( E \\) = 200 000 MPa (Appendix A).

## SIA 263:2013

Design values with \\( \gamma_{M1} = 1.05 \\), \\( \gamma_{M2} = 1.25 \\)
(4.1.3).

| Check | Resistance | Source |
|---|---|---|
| bearing | per bolt \\( F_{b,Rd} = 0.85\,\dfrac{e_1}{d_0}\,\dfrac{f_u}{\gamma_{M2}}\,d\,t \le 2.4\,\dfrac{f_u}{\gamma_{M2}}\,d\,t \\) | Table 16, (76) |
| net shear | \\( V_{eff,Rd} = \dfrac{0.9 f_u}{\gamma_{M2}\sqrt3} A_{v,net} \\) | 6.2.4.3 a), (82), Figure 28 |
| block shear | \\( V_{eff,Rd} = \dfrac{0.9 f_u A_t + \dfrac{f_y}{\sqrt3} A_{v,brut}}{\gamma_{M2}} \\) | 6.2.4.3 b), (83), Figure 29 |
| gross section | \\( f_y A / \gamma_{M1} \\), \\( A = w\,t \\) | 5.1.2.1, (38) |
| net section (tension) | \\( 0.9 f_u A_{net} / \gamma_{M2} \\), \\( A_{net} = t\,(w - n_\text{lines}\,d_0) \\) | 5.1.2.1, (39) |
| end and edge distances | \\( e_1 \\), \\( e_2 \\) of Table 17 by the bolt | Table 17 |

- **Bearing**: \\( e_1 \\) the plate's end distance in the force's
  direction; with several bolts a line and a pitch
  \\( p_1 < e_1 + d_0/2 \\), \\( e_1 \\) replaced by \\( p_1 - d_0/2 \\)
  (Table 16) for every bolt (**on the safe side**). (76) asks
  \\( e_2 \ge d_0 \\) and \\( p_2 \ge 2 d_0 \\); when the plate does not
  meet them it is said **NOT ON THE SAFE SIDE** (its bearing can be less).
- **Net and block shear** (6.2.4.3): the block round the bolt group torn
  out towards the plate's edge in the force's direction:
  \\( A_{v,net} = 2t\,(e_1 + (n-1)p - (n - \tfrac12)d_0) \\),
  \\( A_{v,brut} = 2t\,(e_1 + (n-1)p) \\),
  \\( A_t = t\,(\text{span} - (n_\text{lines} - 1)d_0) \\); both criteria,
  the lower governing. **Towards the side edge** (2026-11-08), as for
  ASCE 10-97: (83) with one shear plane, \\( A_{v,brut} = t\,(e_1 + (n-1)p) \\),
  and \\( A_t = t\,(e_2 + \text{span} - (n_\text{lines} - \tfrac12)d_0) \\).
- **Gross section** (38) in tension and compression; the net section (39)
  in tension only (6.2.4.1: in compression the holes are not deducted).
- **A plate without an ultimate strength** (2026-12-25): bearing, net and
  block shear and the net section are not checked, said **NOT ON THE SAFE
  SIDE** (any of them can govern; give the ultimate strength). The gross
  section and the distances of Table 17 need none and are checked.
- **Compression**: SIA 263 gives no rule for a gusset plate's buckling
  (its 4.5.3 effective widths are for the elements of members):
  the plate's buckling as a strut, an assumption on the safe side
  ([below](#a-plate-in-compression-an-assumption); 2026-11-18 — before,
  "plate buckling not checked", said), by its buckling (4.5.1) on curve c — Figure 7's
  curve for solid sections ("sections pleines") — with \\( E \\) = 210
  kN/mm² (3.2.2.1).

### Fillet welds (6.3.2)

The weld's **size is its throat \\( a \\)**: the height of the triangle
inscribed in the weld's section (6.3.2.6, Figure 34; "la dimension de la
gorge \\( a \\) est en général désignée comme l'épaisseur du cordon").
The resultant \\( F_{Ed} \\) per unit length is checked on two sections
(6.3.2.2), regardless of its direction (6.3.2.1):

\\[ F_{Ed} \le a\,\Delta L\,\frac{f_w}{\gamma_{M2}},\quad f_w = 0.6\,f_{uE}
\qquad (87) \\]

\\[ F_{Ed} \le s_{min}\,\Delta L\,\frac{f_s}{\gamma_{M2}},\quad f_s = 0.8\,f_y
\qquad (88) \\]

- \\( f_{uE} = 510 \\) N/mm², the value 6.3.2.2 gives "en général". For
  high-strength steels 6.3.2.3 asks a filler matching the base metal;
  510 N/mm² is kept (**on the safe side** when the filler is stronger).
- \\( f_y \\): the lower of the two plates' (**on the safe side**).
- \\( s_{min} \\): the contact width of the inscribed triangle, taken
  isosceles (equal legs): \\( s = a / \cos(\theta/2) \\) with \\( \theta \\)
  the smaller of the angle between the plates and its supplement (the
  fillet may lie on either side; at 90°: \\( s = a\sqrt2 \\)). The smaller
  value is **on the safe side**.
- **The length** \\( L \\): the length given (6.3.2.5: the whole length
  welded; both sides together when welded on both); none given: the
  seam's length where the two plates meet, worked out from their
  outlines, **one side only** (**on the safe side** for a weld on both
  sides). With the weld's **sides** ([below](#a-welds-sides-j7b),
  2026-11-25): two fillets each half the length given, or each the
  seam's length when none is given. **No length** (the two plates meet in
  one point): the force per unit length is infinite and the resistance 0,
  so the weld is **not checked**, NOT ON THE SAFE SIDE, with what to give
  (2026-12-26; before, their product was not a number and the weld showed
  0 %).
- **The force per unit length at the weld's most loaded end**
  (2026-11-18; before, the force spread evenly and its moment **not
  taken** — not on the safe side). 6.3.1.7 allows a simplified
  distribution of the stresses ("une distribution simplifiée des
  contraintes") and 6.3.2.1 checks the resultant per unit length
  \\( F_{Ed} \\) (Figure 33), whatever its direction. The weld is taken as
  a line of length \\( L \\), elastic: its force \\( F \\) spread evenly,
  the moment \\( M \\) of that force about the weld's middle bending it
  along its length (the moment's part square to the seam) by the line's
  section modulus \\( L^2/6 \\), and the moment \\( T \\) about the
  seam's own line by the section of width \\( w \\) (the throat \\( a \\)
  for (87), the contact width \\( s \\) for (88)) bent across, \\( L w^2/6 \\):

  \\[ F_{Ed} = \frac{F}{L} + \frac{6M}{L^2} + \frac{6T}{L\,w} \\]

  — the three sizes added, whatever their signs (**on the safe side**: their
  directions at the weld's end may differ, so the resultant is at most their sum; elastic,
  so no redistribution along the weld is counted). (87) and (88) are
  checked as \\( F_{Ed}\,L \\) against the whole length's resistance.
  Without moments \\( F_{Ed} = F/L \\), as before. A moment \\( T \\) about
  the seam bends the fillet across; 6.3.6.5 asks to avoid a fillet on one
  side only loaded so. Until 2026-11-25 the data did not tell whether the
  weld is on one side or both, and whenever \\( T > 0 \\) the result said
  **NOT ON THE SAFE SIDE**; since then a weld has its **sides** and the
  check for each ([below](#a-welds-sides-j7b)). This formula is the one
  fillet's; a plugin without `joint-check-welds` still checks every weld
  by it (OpenOHL then says the sides were not sent where they matter).
- Said when broken: a length below 40 mm (6.3.6.2), \\( a \\) above 0.7
  times the thinner plate (6.3.6.3), a plate thinner than 4 mm (6.3.1.3:
  the chapter does not apply), \\( a \\) below the least recommended for
  one pass by the thicker plate (6.3.6.4). 6.3.5.1's reduction for long
  lap joints is not applied (a seam between two plates is not a lap
  joint).
- A **full penetration** weld is as strong as the weaker plate (6.3.3.4)
  and the standard asks a check in general only for fillet welds
  (6.3.1.8): not checked, said. A weld **without a size** is not checked,
  said.

### The force a weld carries

**On the safe side**: the resultant of the member forces on the plates it
holds. The welded plate is split at the weld; on each side the members
bolted onto its plates give \\( \mathbf R = \sum N_i\,\mathbf u_i \\)
(\\( \mathbf u_i \\) the member's direction from the joint, \\( N_i \\)
tension positive); the weld carries the larger \\( |\mathbf R| \\) of the
two sides. A plate on that side also held otherwise (bolted onto the
joint's leg) passes part of it there, so the weld carries no more. Welds
closing a ring (no split): the sum of every member's \\( |N_i| \\) on the
welded plate (more on the safe side). The joint's legs' own forces are not
counted (they do not bolt onto the plates).

**Its moments** (2026-11-18). Each member's force acts along its own line
through its bolts' centroid \\( \mathbf p_i \\) (the joint's work point
when its bolts are not placed). About the seam's middle \\( \mathbf c \\),
on each side \\( \mathbf M = \sum (\mathbf p_i - \mathbf c) \times N_i\,\mathbf u_i \\);
with \\( \mathbf e \\) the seam's direction, \\( T = |\mathbf M\cdot\mathbf e| \\)
about the seam's line and \\( M = |\mathbf M - (\mathbf M\cdot\mathbf e)\,\mathbf e| \\)
bending the weld along its length (for one plate on that side, its
members in its plane, \\( T = 0 \\): the moment of forces in a plane lies
square to it). The weld takes the larger \\( M \\) and the larger \\( T \\) of
the two sides, each on its own (with the larger force: **on the safe
side**, the three may come from different sides); a ring, the sums of
every member's sizes (**on the safe side**). A **weld shorter than the
seam** (its length given) lies somewhere along it, where is not given: its
middle may be up to \\( (L_\text{seam} - L)/2 \\) from the seam's, so
\\( M \\) is taken at its largest there, \\( M + \tfrac{L_\text{seam} - L}{2}\,|\mathbf e \times \mathbf R| \\)
(**on the safe side**). A plugin without `joint-check-moments` gets the
force alone (`joint-check-full`): the weld's result then says the moments
were not sent, **NOT ON THE SAFE SIDE** (the weld's most loaded end then
carries more than checked; a plugin with `joint-check-moments` takes them).
**ASCE 10-97** has no weld rule,
with or without moments (5.2.5): the weld stays not checked, said.

### A weld's sides (J7b)

*2026-11-25, roadmap O44 J7b, the decision of 2026-11-19 ("a weld
gets a `sides` (fillet count) field and its check").* A weld's
`[[plate.weld]] sides` says how many fillets it is: **1**, one fillet on
one side of the plate; **2**, a fillet on each side (structure file
version 28); none, not known. The plugin interface `joint-check-welds`
sends it with the weld and, per load case, the force \\( F \\) and the
moments \\( M \\) and \\( T \\) worked out [above](#the-force-a-weld-carries).
SIA 263 gives (87) and (88) on the resultant per unit length (6.3.2.1,
6.3.2.2), allows a simplified distribution of the stresses (6.3.1.7) and
asks a fillet on one side only bent across to be avoided (6.3.6.5); it
gives no rule for how a fillet takes a moment about its own line. The
models below are **engineering models, each on the safe side**; the sizes
at the most loaded end are added (their directions may differ: on the
safe side) and the check is, as before, the force per unit length at the
most loaded end times the welded length against the resistance of the
whole welded length (the throat \\( a \\) for (87), the contact width
\\( s \\) for (88)).

- **One fillet** (sides 1), length \\( l = L \\): the formula above,

  \\[ F_{Ed} = \frac{F}{l} + \frac{6M}{l^2} + \frac{6T}{l\,w} \\]

  — the moment about the seam opens the fillet's root (puts it in
  tension), taken by the fillet's smallest section, the throat (resp. the
  contact width), bent across **elastically**, with no plastic reserve and
  against (87)'s strength \\( 0.6\,f_{uE} \\) for any direction of the
  resultant (**conservative assumption**: an engineering model, not a rule
  of the standard). The result says that 6.3.6.5 asks such a fillet to be
  avoided — weld both sides — as it says the other detailing rules not
  kept; the usage stands (it is not marked not on the safe side: the model
  is a lower bound of the fillet's strength).
- **Two fillets** (sides 2), each of length \\( l = L/2 \\) (the length
  given is both together, 6.3.2.5) or, none given, the seam's length each:
  the force spread over both, the moment along them taken by both lines
  (each line's section modulus \\( l^2/6 \\)), and the moment about the
  seam taken by the two fillets **as a couple** across the plate:

  \\[ F_{Ed} = \frac{F}{2l} + \frac{6M}{2\,l^2} + \frac{T}{t\,l} \\]

  per fillet, with \\( t \\) the **thinner plate's thickness** as the lever
  arm (**conservative assumption**: the fillets lie on the faces of the
  plate whose edge is welded, their throats outside them, so the real
  lever arm is larger than that plate's thickness, which is not less than
  the thinner plate's; the plate's edge bearing on the other plate, which
  would take the compressed side's share, is not counted). Each fillet is
  checked by (87) and (88) under it; 6.3.6.2's least length and 6.3.6.3–4's
  throat apply to each fillet.
- **Not known** (no `sides`, every file of before): both, each check
  named for which, the larger governing (**on the safe side**: a weld
  without its sides is never checked weaker than as one fillet — the check
  of before — nor than as two of half the length given, whose moment along
  them is up to twice what one line of the whole length takes). Said in
  the result ("sides not given: the worse of one fillet … and one on each
  side"). A file of before therefore reads as it did, its welds checked no
  weaker than before; welds with a length given and a moment along them
  may now show a higher usage (the two-fillet reading).

Without moments the two readings agree: two fillets of \\( L/2 \\) carry
\\( F/L \\) each per unit length, as one fillet of \\( L \\) does.

**Where the sides come from.** The user (Joint details › the welds' row,
*Sides*: not known, 1 (one side), 2 (both sides)); the automatic joint
layout's welded plate in a member's own plane (step 4), welded from both
sides by its design ([layout](joint-layout.md#a-welded-plate-in-the-members-own-plane-step-4)):
`sides = 2`, its length both together, as written since 2026-11-25 (a weld
given by hand on such a plate keeps the user's sides). Plates joined by
`welded_to` alone have no weld data (no size): not checked, said, as
before.

**A plugin without `joint-check-welds`** (an older or another plugin):
its welds go through `joint-check-moments` as before (the one-fillet
formula above, or whatever that plugin does); where the sides change the
check — a moment about the seam, or a moment along a weld whose length is
given and which is not said to be one fillet — the row says **NOT ON THE
SAFE SIDE: the weld's sides not sent** … (what is left out: whether the
weld is one fillet or two; why it can be unsafe: the plugin cannot know
that a fillet's root is opened, nor that each of two fillets takes up to
twice the moment along it; what makes it safe: a plugin with
`joint-check-welds`, such as both bundled ones). ASCE 10-97 has no weld
rule: its welds stay not checked, with or without their sides, said.

## A frame member's end shear and moments

*2026-11-18.* A frame member's end forces from the analysis (structure
axes, `MemberResult::end_forces`) are split at its bolt group in the
plate (`plate_checks::bolt_loads`), with \\( \mathbf n \\) the plate's normal
(the bolts' axis), \\( \mathbf a \\) the member's direction in the plate and
\\( \mathbf c = \mathbf n \times \mathbf a \\):

- \\( V = |\mathbf F\cdot\mathbf c| \\), the shear in the plate's plane;
  \\( V_n = |\mathbf F\cdot\mathbf n| \\), the force square to the plate;
- \\( M = |\mathbf M\cdot\mathbf n| + d\,V \\), the moment about the plate's
  normal carried to the bolts' centroid a distance \\( d \\) from the joint
  along the member (the sizes added: **on the safe side**);
- \\( M_o = |\mathbf M - (\mathbf M\cdot\mathbf n)\mathbf n| + d\,V_n \\),
  the rest, bending the plate out of its plane (with the member's
  torsion).

A splice's cover takes them times its share. The plugin
(`joint-check-moments`) checks, the sizes added (**on the safe side**: by
the triangle inequality, never less than the true resultant):

- **bearing** under the force of the most loaded bolt times the bolts'
  number, \\( |N| + V + M\,k \\), \\( k = n\,r_{max}/\sum r^2 \\) — the group
  elastic about its centroid, the bolts on the grid of its gauge lines and
  rows (a group that does not fill that grid: \\( \sum r^2 = r_{max}^2 \\),
  more on the safe side) — at the **nearer of the end and edge
  distances** (the force's direction is then not along the member);
- **one bolt** is a pin: no moment passes through it. Its bearing is
  checked under \\( |N| + V \\); where the moment would add 1 % or more to
  the section's check (\\( 6M/w \ge 0.01\,(|N| + V) \\)) the part says **NOT
  ON THE SAFE SIDE**: the analysis' frame end is not what the joint does
  (the moment goes elsewhere in the tower);
- **every other check** under \\( |N| + V + 6M/w + 6M_o/t \\) (the plate's
  section of width \\( w \\) bent in its plane, of thickness \\( t \\) bent out
  of it), **in tension and in compression both** when a moment bends the
  plate by 1 % or more of \\( |N| + V \\) (an edge in each), the strut too;
- \\( V_n \\) and \\( M_o \\) pull on the bolts: **bolts in tension are not
  checked** (a bolt pulled too hard would not be found; bolts with
  strengths, Design › Bolt grade…, are checked in the joint's bolt groups) —
  said NOT ON THE SAFE SIDE on the part where they add 1 % or
  more (\\( V_n + 6M_o/t \ge 0.01\,(|N| + V) \\); below, as for members'
  moments, not said).

A truss's end forces have no shear or moment: its checks are as before.

## A plate in compression (an assumption)

*2026-11-18.* Neither ASCE 10-97 nor SIA 263 gives a rule for a gusset
plate's buckling. A member in compression bolted onto a plate pushes it
towards the joint; the plate is checked as a **strut** — the method of
Thornton (W. A. Thornton, "Bracing connections for heavy construction",
*Engineering Journal* (AISC) 21 (3), 1984, pp. 139–148), who models the
plate as a column of the width of the bolt group's spread — with every
value chosen on the safe side. **An assumption, not a code's rule**; the
result names it so.

- **Width**: Whitmore's width (R. E. Whitmore, *Experimental investigation
  of stresses in gusset plates*, University of Tennessee Engineering
  Experiment Station Bulletin No. 16, 1952): lines spreading at 30° from
  the outer bolts of the first row to the last row,
  \\( b_W = \text{span} + 2\,(n - 1)\,p\,\tan 30^\circ \\) (span between the
  outer gauge lines, \\( n \\) bolts a line, pitch \\( p \\)), taken **at most
  the width the plate's sections are checked with** (the bolts' span plus
  the code's minimum edge distance for no force each side, or the plate's own width:
  **on the safe side**, the narrower). One row of one gauge line (one
  bolt) has no Whitmore width: **not checked**, said NOT ON THE SAFE SIDE
  (its buckling would not be found; never a pass — more bolts in line give
  it a width).
- **Free length** \\( L \\): from the bolts nearest the joint, along the member
  towards the joint, to the nearest bolt that **holds the plate** within
  the bolt group's spread, else to the plate's edge that way. What holds
  the plate: a bolt of one of the joint's legs bolted onto the same
  plate (since 2026-12-04 never a steep member of class bracing,
  redundant or crossing taken for a leg: past its bolts the length runs
  on — longer, on the safe side), and — since 2026-11-29 (O44 L34, decision 22) — **the plate's own
  holding bolts**: its bolts onto the member it lies on (`leg_bolts`,
  `also_bolts`) and the end bolts of the member that holds it
  (`held_by`). A holding bolt clamps the plate onto the flange under it:
  the plate cannot move out of its plane there. Before, the length ran
  past them to the plate's far edge. The row says where it runs to a
  holding bolt. **On the safe side** still: no other member's bolts are
  taken as holding it, nor the flange the plate lies on between its
  bolts, nor a holding bolt outside the spread; where no such bolt is in
  the way, the plate's whole length to its edge. Not known (the edge not
  reached): not checked, said NOT ON THE SAFE SIDE (its buckling would not
  be found; give the plate's outline).
- **Effective length factor** \\( K = 2 \\): the column fixed at one end and
  free to sway at the other, the largest of the classic cases (Timoshenko
  & Gere, *Theory of Elastic Stability*, 2nd ed., 1961, §2.1). Practice
  takes smaller factors for gussets held at both ends; without tests of
  these plates the largest is kept (**on the safe side**; an open
  question).
- **Radius of gyration** \\( r = t/\sqrt{12} \\) (a solid rectangle bending
  about its weak axis, out of the plate's plane).
- **Resistance** by the code's own column curve: ASCE 10-97 3.6,
  \\( F_a = [1 - \tfrac12 (KL/r\,/\,C_c)^2] F_y \\) up to
  \\( C_c = \pi\sqrt{2E/F_y} \\), \\( \pi^2 E/(KL/r)^2 \\) beyond, times
  \\( b\,t \\); SIA 263 4.5.1, \\( N_{K,Rd} = \chi_K f_y A/\gamma_{M1} \\) with
  \\( \bar\lambda_K = (KL/i)/\pi\sqrt{E/f_y} \\) on curve c.

The core works out the free length (`plate_checks::free_length`) and
sends it with the part (`joint-check-moments`, `free-length`); the
plugins check it (`plate_buckling`, `whitmore_width`, `PLATE_K`).

## Results

Each part per case: its usage, what governs with its clause, every check
and what was assumed. Joint details lists the joint's parts (the case
shown in Results and the largest over the cases), the 3D view marks each
joint with plates by its worst usage (the members' colours: orange from
90 %, red above 100 %), the structure report lists every part's largest
usage over the cases and the governing case.

## Validation

**Validation cases** (2026-11-23, stage 5 of the joint details;
`benchmarks/structures-fe/joint-capacities.toml`, `ohl validate`, calculation
`structures.joint_parts`, the hand calculations in
`benchmarks/structures-fe/reference_joint_capacities.py`): block shear of a
plate round a bolt line between two shear planes (`joints-007`) and torn out
towards its side edge (`joints-014`), a gusset plate in compression as a
strut of Whitmore's width (`joints-008`), a fillet weld with the moment of its
force about its middle (`joints-009`) and bent about its seam (`joints-010`,
over 100 %); since 2026-11-25 (J7b, calculation `structures.welds`, the
plugin's `joint-check-welds`) a weld with its sides: one fillet bent about
its seam (`joints-018`, over 100 %), two fillets with the couple across the
plate (`joints-019`), the sides not known (`joints-020`, the one fillet
governing) and two fillets each the seam's length (`joints-021`); all at
10⁻⁹.

Unit tests in the plugins `plugins/codes/asce10` (`src/joints.rs`: ASCE
10-97's, moved with the code) and `plugins/codes/sia263` (`src/tests.rs`:
SIA 263's), by hand on invented data; before the ASCE 10-97 move its plate
checks of three level-4 towers (9 452 part results in four cases) were
compared, core against plugin: identical to the last bit:

- `asce10_plate_by_hand`: four M16 bolts (hole 18 mm, punched 19.6 mm)
  in two lines 60 mm apart, two to a line 50 mm apart, 40 mm to the
  plate's edge, a 10 mm S355 plate: bearing 489.6 kN, block shear
  514.3 kN, net section 286.84 kN (ASCE 10-97).
- `sia263_plate_by_hand`: the same plate by SIA 263: bearing 493.2 kN,
  block shear 267.1 kN (82) and 449.3 kN (83), gross and net section
  405.7 kN and 308.4 kN.
- `a_fillet_weld_by_sia263`: a 6 mm fillet weld 220 mm long between
  plates at 90°: 323.1 kN (87) and 424.1 kN (88); by ASCE 10-97 not
  checked (it has no weld rule), and said.
- `a_weld_carries_the_larger_resultant`, `rays_reach_the_outline`: the
  force a weld carries and the plate's outline.
- `a_frame_members_shear_and_moment_in_the_plate` (2026-11-18, both
  plugins): the same plate, 100 kN tension, 10 kN shear, 1 kN m: k = 4 ×
  39.05 / 6 100 = 25.61 /m, bearing under 135.61 kN (SIA 263 at the edge
  distance 30 mm: 369.9 kN), the other checks under 160 kN in tension
  and compression (ASCE 10-97: the strut 160 of 215.0 kN governs); a force
  square to the plate said not on the safe side (2 kN of 110: said; 0.5
  kN: below 1 %, not said); one bolt: its bearing under |N| + V, the
  moment said.
- `a_plate_in_compression_as_a_strut` (2026-11-18, both plugins): the
  plate of the hand checks above under 200 kN compression, free length
  150 mm: Whitmore's width 60 + 2 × 50 × tan 30° = 117.7 mm, KL/r = 2 ×
  150 / 2.887 = 103.9; ASCE 10-97: \\( C_c \\) = 105.5, \\( F_a \\) = 182.6
  N/mm², 215.0 kN; SIA 263: \\( \bar\lambda_K \\) = 1.360, \\( \chi_K \\) = 0.364,
  145.0 kN. Without a free length, or one bolt: not checked, said.
- `a_weld_carries_the_moments_of_its_force` (2026-11-18): a 0.2 m seam
  along z, a member pulling 100 kN along x through bolts 0.15 m off the
  seam and 0.08 m above its middle (\\( M \\) = 8 kN m), one pushing 50 kN
  across at 0.15 m (\\( T \\) = 7.5 kN m); a 0.12 m weld on that seam
  anywhere along it: \\( M \\) = 8 + 0.04 × 111.8 = 12.47 kN m; a ring: the
  sums.
- `a_fillet_weld_with_its_moments` (SIA 263, 2026-11-18): a 6 × 200 mm
  fillet at 90° under F = 60 kN, M = 2 kN m, T = 0.1 kN m: 300 + 300 +
  500 = 1 100 kN/m on the throat, (87) 220 kN of 293.76 kN (74.9 %), (88)
  190.7 kN of 385.6 kN; T said not on the safe side (6.3.6.5); without
  moments the force alone, as before.
- `a_welds_sides` (SIA 263, 2026-11-25, J7b): a 5 × 200 mm fillet (given),
  plates of 10 and 12 mm at 90°, S355, F = 60 kN, M = 1 kN m, T = 0.3 kN m.
  (87) per unit length 0.005 × 244.8 = 1 224 kN/m. One fillet: 300 + 150 +
  1 800 = 2 250 kN/m, 183.8 % (6.3.6.5 said, not marked not on the safe
  side). Two fillets of 100 mm, t = 10 mm: 300 + 300 + 300 = 900 kN/m,
  180 kN of 244.8 kN, 73.5 %; (88) 900 of 1 606.5 kN/m. Not known: both,
  the one fillet governing. Two fillets of the seam's 200 mm each:
  150 + 75 + 150 = 375 kN/m. Without moments one and two the same.
  ASCE 10-97: not checked for one fillet or two (`a_welds_sides_are_not_checked_by_asce10`).
