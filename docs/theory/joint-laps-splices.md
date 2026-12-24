# Lap joints, splices and continuous members

Implemented in `crates/ohl-structures-fe/src/member_ends.rs`
(`worked_planes`, `link_continuous`, `continuous_problem`) and
`end_bolts`, `onto_leg` (the joints' data, sent to the design code), and
each member end's connection check in the design codes' bundled plugins
since 2026-11-18 (`plugins/codes/asce10/src/asce10.rs` — the core's
`asce10.rs` until then — and `plugins/codes/sia263`, the same rules), with
the data of
`crates/ohl-structures/src/connections.rs` (`Face`, `TypeSplice`,
`ConnectionKind::Continuous`). Built, in active development (not approved
yet; [proposal](../development/joint-details.md#lap-joints-double-covers-continuous-members-proposal-2026-11-05));
pre-alpha: results must be verified by a qualified engineer.

**Sources.** ASCE 10-97, *Design of Latticed Steel Transmission
Structures* (American Society of Civil Engineers), and SIA 263:2013,
*Construction en acier* (Swiss Society of Engineers and Architects).
Clause, table and equation numbers below are the standards'. Every
assumption is marked **on the safe side** (conservative) or **not on
the safe side**.

## Three ways two members meet

![Top, in section: a member end lapped onto another angle on its outside face, on its inside face, or nested heel into heel. Bottom: the plies a bolt passes through: a lap with one shear plane, a splice between two covers with two, a continuous member with no bolt](../images/theory/laps-splices.svg)

- **Lapped** (`face`): a member end bolted directly onto another member's
  leg — on its outside face (the default), its inside face, or **nested**,
  an angle heel into heel inside the other. The bolts pass through two
  legs: **one shear plane**.
- **Spliced with covers** (`[[splice]]`): the members' legs sandwiched
  between covers. A bolt through a leg and the covers on it has **one
  shear plane per cover**: two covers (outer and inner), two planes.
- **Continuous** (`kind = "continuous"`): one part running on through the
  joint, no bolts.

## Shear planes

The shear planes per bolt are worked out from the plies the bolts pass
through (`EndDesign::planes`): a splice's covers on the leg the end is
bolted by (both legs bolted: the leg with fewer covers, **on the safe
side**), one for an end lapped onto a member or a plate. Which value the
check takes:

1. the bolts' own `shear_planes`, when given (a value differing from the
   worked-out one is said);
2. a splice's worked-out planes;
3. the member's design data (`[member.design] bolts.shear_planes`);
4. a lap's worked-out one plane;
5. one.

The bolt shear is then \\( n \cdot m \cdot R_v \\) with \\( m \\) the
planes (ASCE 10-97 4.3; SIA 263 Table 16, (73)/(74), per plane).

## Bearing on both legs of a lap

Where a member end with a connection is bolted onto another member (given
or worked out: the joint's leg), the bolts bear on **both** legs. The
check takes the lower of the member's own bearing and the bearing on the
leg it bolts onto (its thickness: that member's design data, else its
angle's leg):

| Standard | Bearing on the leg bolted onto | Clause |
|---|---|---|
| ASCE 10-97 | \\( n \cdot 1.5\,F_u\,d\,t_o \\), \\( F_u \\) the lower of that member's and the bolt's | 4.4 |
| SIA 263 | per bolt \\( \min(0.85\,e_1/d_0,\ 2.4)\,f_u\,d\,t_o/\gamma_{M2} \\) | Table 16, (76) |

Under SIA 263 the end distance \\( e_1 \\) in the leg bolted onto is not
known (the bolts sit where the member's own end puts them): the smaller of
the member's own \\( e_1 \\) and Table 17's minimum for the bolt is taken
(**conservative**, 2026-11-08: that leg may end as near the bolts as the
code allows; said in the results). A bolt Table 17 gives no minimum for:
the member's own, said "not checked whether that leg ends nearer" — **not
on the safe side**, the member's result marked so. Exact: that leg's end
distance from the joint's geometry. A member without connection data
is checked as before (its own leg only).

The leg's bearing under **every** bolt through it at the joint — the lapped members' forces summed bolt by bolt, a shared bolt with the sum, the distances along each bolt's force — is the joint's own check since 2026-11-19 ([Joint bolt groups and the leg's bearing](joint-groups.md)).

## Continuous members

Two members are one part through a joint when `kind = "continuous"` is
given on one end (the other end not saying otherwise), they leave the
joint in line within **1°** (the decided tolerance) and they have the
same section, roll and reference (`continuous_problem`). Otherwise the
kind is dropped and the end computes as bolted, as before (said).

At a continuous end:

- **no connection is checked**: no bolt shear, bearing, net section or
  block shear (no holes); the tension there is the gross section;
- the end is **concentric** (worked out, "continuous into L2"): the
  force passes straight on, so the slenderness takes the concentric case
  at that end (ASCE 10-97 3.7.4.2);
- the end is **not taken as restrained** against rotation from the
  continuity: the panel beyond is of the same section and can buckle with
  this one, and ASCE 10-97 C3.7.4 says a joint whose members can all
  buckle at once restrains none of them. The restraint stays as given,
  the member's design data or assumed (none) — **on the safe side**;
- the **buckling length is unchanged**: still from joint to joint, each
  joint taken as a bracing point as before (a joint where no bracing
  arrives is not one; that is stage 4.3 of the joint details, not built —
  **on the safe side** only where the joint does brace);
- the **analysis is unchanged**: members already share their joint's
  node, and a connection's kind (pinned, fixed, continuous) does not
  change the finite-element model's stiffness.

## Covers

Each cover of a splice (`[[splice.cover]]`) lies on its face of the
members' leg, its outline given or worked out round the bolts on that leg
(`ohl_structure_link::joint_details`; a leg without bolts: as far as its
member's bolts on the other leg. Before 2026-12-24 150 mm there, and with
both legs bolted the first leg's stretch for both: the drawing and the
weight in the bill, no strength). Per member end bolting onto the
splice, each cover on the leg it is bolted by is checked **as a gusset
plate is** ([Gusset plates and their welds](joint-plates.md)): the bolts'
bearing on the cover, its block shear round the bolt group, its section
across the group, its end and edge distances
(`plate_checks::cover_plans`, run with every case).

**The force each cover takes.** The member's force is shared between the
covers on that leg **by area**, each cover's thickness times its width
across the member over the covers' together:

\\[ N_c = N\,\frac{t_c\,b_c}{\sum_k t_k\,b_k} \\]

That is the share of covers straining alike (the same steel, the bolts
in their holes): **an assumption**, said in the results. It is **not on
the safe side** where the bolts' slip or the holes' clearance lets one
cover take more before the other bears; the bolt shear itself is checked
in the member's own check with every shear plane. An inner cover starts
clear of the root (the leg's thickness plus its root radius), so it is
narrower than the outer one and takes less: for an L 61 × 7 with 8 mm
covers, 61 and 46 mm wide, 57 % and 43 %.

A cover's steel is its material's; none given, the weakest of the
members bolting onto the splice (assumed, said).

**An end bolted through the outer cover** (O44 J7, 2026-11-19: bracing
lapped on a spliced member's leg where the splice's outer cover lies;
[joint layout](joint-layout.md#bracing-bolted-through-the-outer-cover)):
the cover is checked as a plate for the end's **whole** force — *on the
safe side*, the leg under it taking none of it there; the end's own
checks are those of a lap (one shear plane, the bearing on its leg and on
the member's leg, the cover's thickness not added: *on the safe side*).
The end lies the cover's thickness farther out of the leg: since
2026-11-25, where the joint details are taken (level 4), that offset is
in the member's own check — an offset of unknown sign, its moment N·t
whole (*on the safe side*; [joint layout](joint-layout.md#bracing-bolted-through-the-outer-cover)).
**NOT ON THE SAFE SIDE:** the cover is a packing between the end and the
leg, and the bolt's bending across it is not checked (neither ASCE 10-97
nor SIA 263 gives a rule for packings: searched, none found) — a thick
packing bends the bolt more, so its shear resistance can be lower than
checked; said on the cover's row since 2026-11-25. Keep such covers thin
or check those bolts by hand until a rule is decided (roadmap
O44, the question of 2026-11-25).

## Validation

Unit tests in `crates/ohl-structures-fe/src/member_ends_tests.rs`, on
invented data:

- `a_splice_gives_its_shear_planes`: a splice with covers on both faces
  of the long leg gives two shear planes per bolt, one cover one; given
  on the bolts, as given and the difference said.
- `the_bolts_bear_on_the_thinner_leg_they_bolt_onto`: a 6 mm diagonal
  bolted onto a 4 mm leg: the bearing on the leg governs,
  2 × 1.5 × 510 MPa × 16 mm × 4 mm = 97.92 kN (ASCE 10-97 4.4), below the
  bolts' 120 kN and the diagonal's own 146.88 kN.
- `a_continuous_leg_has_no_connection_at_the_joint`: a continuous member
  is concentric there and has no connection to check.
- `both_legs_bolted_hole_each_leg`: an angle bolted by both legs has a
  hole in each leg per gauge line.
