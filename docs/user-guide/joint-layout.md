# Lay out joints

![The Lay out joints window as it opens: the list of joints, the legs said to stand turned off the faces with Orient the whole tower's angles first ticked, how the ends are joined, how long it takes, Run](../images/structure-tools/tool-lay-out-joints.png)

> **Status (2026-11-30): the automatic layout does not lay out every
> joint yet.** On the eight private towers it is measured on, it lays out
> about half of the joints it can lay out whole — 3 420 of 6 365 (53.7 %,
> 2026-11-29; 3 392 with one load case a tower and the plates' thickness
> chosen by the checks, 2026-11-30). The rest is listed with its reason in
> [Review the joints left](joint-review.md) for a person to detail or
> check. Its results are proposals to check: built, in active
> development, not approved yet.

(2026-11-18; built, in active development.) **What it is for:** places
the member ends of a tower's joints so that they physically fit — no
steel through steel — once the members are chosen: each end pulled back
(where its steel stops), moved sideways only where that is not enough,
and bolted onto the leg directly or onto a gusset plate. The bolts
themselves are not chosen here (that comes with the design codes).

**In short**: choose the members' cross-sections first, open **Design ›
Lay out joints…**, press **Run**, read the result, press **Apply**. The
window opens with values that suit most towers.

1. **Before**: the layout works from the members' cross-sections and classes
   (`leg`, `bracing`, `redundant`…). Choose them first.
2. Open **Design › Lay out joints…**, its one entry. Nothing is worked out
   yet.
3. **1 Joints**: [the list](#the-list-of-joints) has every joint ticked, or
   the ones picked in the 3D view. A run plans one joint of each kind and
   takes that plan to the joints like it, checked in each one's own place.
4. **The legs stand turned off the faces?** Then the window says so here,
   and offers to [orient the angles first](#the-angles-oriented-first).
5. **2 How the ends are joined**: the detailing practice, two ticks that
   make a run longer, and *More settings* ([the window](#the-window)).
6. **Run**. The line above it says [how long it
   takes](#the-run-its-time-and-cancel).
7. **3 Result**: how many joints are whole, how many feet wait for their
   base detail (a stub or a base plate, by hand: never whole), in part and
   left as they are, and the most frequent reasons why. A joint **in part** has the ends that
   fit placed, the others left for a person. Below: a joint's close-up
   **before and after** (drag to turn both), *What changes* and *Needs a hand
   detail* joint by joint, the run's notes, and **Usage before and after**
   (the members' largest usage over the last run's cases; the analysis runs
   twice).

   ![A joint before (D1 and H1 running into each other, red) and after (pulled back onto plate G1, no clash)](../images/structure-tools/tool-lay-out-joints-before-after.png)
8. **Apply**: one undo step. Escape or Cancel: nothing changes. The members'
   results are then out of date: run them again.
9. **The joints left**: [Design › Review the joints
   left…](joint-review.md) goes through them.

![The result of a run on an invented body: 8 of 20 joints whole, 12 in part because their leg pieces in line wait under Proposals waiting for you to be confirmed one part, said as why the others are not whole; the numbers and a joint before and after](../images/structure-tools/tool-lay-out-joints-result.png)

### The angles oriented first

(2026-12-21; built, in active development.) A tower from the generators,
drawn by hand or imported has no turns of its angles, or wrong ones. Its
legs then stand about 45° off the tower's faces: nothing lies flat on them,
and a run lays out **no joint whole**. The window looks at this when it
opens (from the tower's outline, as [Orient angles](#orient-angles) does)
and says how many legs and chords stand more than 10° off.

- **Orient the whole tower's angles first**: the run starts with
  [Orient angles](#orient-angles) on the whole tower. Apply writes both in
  one undo step. Ticked by itself where no turn is given in the file.
- **Turns given in the file**, by hand or by an import, are kept until you
  tick it; it then replaces every one of them. (Orient angles by itself
  keeps them too, unless told to replace them.)
- **Other joints laid out already** that this run does not lay out again:
  the tick is not offered, but Orient angles, which has them follow.
- How an angle stands changes its results as well (which way it bends):
  run them again.

Measured on invented towers: 0 of 20 joints whole without it and all 20 with
it on a plain braced body; 0 of 63 and 24 of 63 on a tower with arms and
plan bracing; 0 of 44 and 5 of 44 on one whose given turns were replaced.
The rest is for a person, or for [Solve the clashes](#solve-the-clashes). A
run is shorter with it, too (44 s against 113 s on the tower of 63 joints):
fewer turns are left to weigh.

### Proposals waiting for you

What the layout does not decide by itself stands in a closed section of the
result, with how many there are. You can apply without them: each is then
left as it is in the file. They are the
[legs and chords turned against their joints](#leg-or-chord-turned-against-its-joints)
and these:

- **Pieces in line** (2026-11-19, J9): two pieces of one section in
  line through a joint with nothing given there of how they are joined
  (a horizontal in two members at a mid-panel joint) are **proposed one
  part** — *Confirm* per joint (under *Each joint*) or **Confirm all**,
  one undo step each; then **Run again** to lay the joints out with it.
  Until you confirm, each piece **ends at the joint** in the joint checks and in
  the layout (on the safe side): what bolts onto it keeps its bolts on
  that piece's steel. Pieces of a leg with bolts are leg splice places
  (next point); a splice, a kind, what it bolts onto or bolts given at
  the joint: not proposed, said why.

  ![Lay out joints on an invented tower: a horizontal in two pieces H1 and H2 through joint M with a redundant on it, proposed one part (Confirm, Confirm all)](../images/structure-tools/tool-lay-out-joints-in-line.png)
- **Leg splices** (2026-11-19, J7): where a leg's pieces meet in line,
  the preview proposes the splice places by the decided rule — **a
  change of section is a splice** (covers outer and inner on each leg
  bolted, as thick as the thicker piece's leg, the bolts the import
  gives, else provisional ones: *Assumed: …* under each joint says what);
  **the same section is one part** unless you mark a splice there (give
  it in Joint details › + Splice: it is then not proposed one part).
  *Confirm* per joint (under *Each leg joint*) or **Confirm all**, one
  undo step each; never written silently — until you confirm, each piece
  ends at the joint (on the safe side). Once a splice is confirmed, the
  bracing at that joint bolting on a leg's outer face is laid out
  **through the splice's outer cover** (seated on it, its bolts through
  the cover, the leg and the inner cover; the cover checked for the
  bracing's whole force) where its bolts land on the leg's flange clear
  of the splice's own bolts; else it needs a hand detail (a plate over the
  cover is not laid out). A piece of one section confirmed one part has
  its bolts **not checked there — NOT ON THE SAFE SIDE where a splice of
  one section is really there** (a failure of those bolts would not be
  found): mark such splices first.

  ![Lay out joints on an invented tower: a leg in two pieces of other sections C1 and C2 through joint J with a brace D, the splice proposed (Confirm, Confirm all) with what is assumed](../images/structure-tools/tool-lay-out-joints-leg-splices.png)

### The list of joints

(2026-12-21; built, in active development.)

![The list of joints: the search, the buttons for what is shown, All, None, Reverse, and a row per joint with its members and where it stands](../images/structure-tools/tool-lay-out-joints-list.png)

Every joint where two members or more meet, each with where it stands:

| It says | Meaning |
|---|---|
| not laid out yet | no run was applied there and nothing is given by hand |
| needs a hand detail: *why* | a run left it, or a part of it; a run tries it again. [Review the joints left](joint-review.md) goes through them. *member ends without a joint detail: M1, M17*: a run laid it out, but those ends have no detail — most often the pieces of a leg in line through the joint, which end there until you confirm them one part or their splice under [Proposals waiting for you](#proposals-waiting-for-you) |
| foot: base detail by hand | every member end there detailed but the leg's end on the foundation: its base (a stub or a base plate) is given by hand, the layout does not make it. Never whole; a connection given for that end makes it whole |
| given by hand in part | connections or plates given there by hand at some ends; a run keeps them and works round them, unless *Replace values given by hand* is ticked |
| nothing to lay out | a run was applied and found nothing to lay out there (every member runs on, or none bolts there); counted apart |
| whole | every member end has its joint detail and no hand detail is asked for, whoever gave it; a run lays it out again |

**One rule for whole** (2026-12-21): the list, the run's result, [Review
the joints left](joint-review.md) and [Joints to
detail](structure-body.md#joints-to-detail) call a joint whole by the same
rule, so a joint is never whole in one place and unfinished in another. A
foot is never whole: its line says so, and the result counts the feet
apart ("20 of 63 joints whole, 4 feet wait for their base detail, …").
Whole says nothing of whether the joint holds: the calculation does.

- **Tick many at once**: press on a row and drag over others, all of them
  get the state of the first. Shift-click ticks from the row clicked before.
- **Search** by the joint, a member or a group: *legs* shows the joints of
  the group *legs*. The buttons beside it (*all 63*, *not laid out yet 40*…)
  show one kind.
- **All**, **None** and **Reverse** act on the rows shown. A tick hidden by
  the search stays, and the count says so.
- **Only the *n* picked** ticks the joints picked in the 3D view and no
  others. **+ those like them** adds the joints like the ones ticked:
  mirroring them, or with the same member sections, classes and angles.

### Joints detailed by hand, used first

(2026-12-21; built, in active development.)

![Lay out joints with a joint detailed by hand: above the list, Detailed by hand: use these first, the joint L1-1 with its members, the joints of its kind not whole yet, Use L1-1's at them… and Leave them out of the run](../images/structure-tools/tool-lay-out-joints-patterns.png)

A joint you detailed yourself is the best pattern for the joints of its
kind. Where the structure has one (whole, not laid out by a run) and the
joints of its kind are not all whole yet, the window shows it above the
list, under **Detailed by hand: use these first**, one line per kind:

| It shows | What it does |
|---|---|
| **L1-1** *2 leg, 6 bracing* | the joint detailed by hand and the members arriving there, by class |
| *3 joints of its kind not whole* | the joints of its kind without a whole detail (the feet apart); hover for their names |
| **Use L1-1's at them…** | opens [Use this detail at other joints](#use-this-detail-at-other-joints) for that joint: each joint of its kind says whether the detail fits and what is worked out again there, the ones that fit ticked; nothing is written before its **Apply** |
| **Leave them out of the run** | unticks those joints in the list below, so the run lays out only the rest (greyed when none of them is ticked) |

Joints are of one kind as in [Joints to
detail](structure-body.md#joints-to-detail): the same classes and
directions within 10°, mirrored or turned, at any width of the body. At
most six kinds are listed; Joints to detail lists them all. **The layout
never takes a hand detail by itself**: the offer is shown first, and you
decide (decided 2026-12-21). Nothing of this is worked out when no joint
is detailed by hand.

### The run, its time and Cancel

(2026-12-21; built, in active development.) The last button of the window
is always the next step: **Run**, while it works **Cancel the run**, then
**Apply (n joints)**. When the joints, a setting or the structure change
after a run, its result stays to be read, the window says it is out of
date and the button is **Run again**.

![Lay out joints while a run works: a bar, the time so far and left, the step it is at, Cancel the run](../images/structure-tools/tool-lay-out-joints-running.png)

- **How long**: from the runs made on this computer (the last 24, kept in
  the program's settings, not in the structure file): the median time per
  joint of the runs with the same two ticks that change the time (*Solve the
  clashes…*, *Plate thickness by the checks*), times the joints asked. With
  only runs of other ticks, those scaled by what each tick was measured to
  cost. **Before the first run no time is known, and the window says so**: a
  few joints take seconds, a large lattice tower minutes. It is an estimate:
  a busy computer takes longer, and so do joints with many members.
- **Where the time goes**: on an invented tower of 63 joints more than half
  of a run weighed the turns of its legs and chords, the rest was five
  layouts one after the other. Rest the pointer on the time in the result to
  see each step with its seconds.
- **The bar** is the time so far against the estimate (before a time is
  known: no bar, a turning circle). Below it, the step the run is at and how
  many joint plans it has tried, which keeps growing. A run goes over the
  joints several times: as they are, with each kind of turn
  proposed, then again where parts still run into each other.
- **Cancel the run**, or Escape: the run stops at the next joint it plans.
  **Nothing is kept**: a later pass may plan a joint another way, so none is
  final before the last one. The structure is unchanged, the window stays
  open. Closing the window stops its run too.

**How the layout places a member end** ([theory](../theory/joint-layout.md)):

| Step | What happens |
|---|---|
| Members in line first | the biggest pair of angles in line through the joint (its base): **one part** when they are the same section, turned alike and have no bolts there (a splice with bolts stays a bolted splice: its bolts stay checked); the smaller **nested** in the bigger when it fits inside; other sections: not joined by the run — since 2026-11-19 (J7) a splice is **proposed** (*Leg splices*) and written only when you confirm it. One section in line with bolts: where the splice is is not known (their bolts may be the members' design data, at both ends) — left as given, each ending at the joint, said; confirm the leg splice places (*Leg splices*) or give the splice |
| Who arrives | each member end bolting by one leg of an angle onto the flange of a member at the joint (the leg, a chord, a diagonal a redundant meets); members in line with it (a splice, one part) are left alone — in line means within 10° of its line (since 2026-12-03; an end 10° to 20° off a member running through bolts onto it like any other, where before it was left as a piece in line, its bolts joining nothing); an end bolting onto nothing gets the member running through the joint (of two pieces in line, the one on its side); **two ends that would bolt onto each other** (the pieces of a horizontal onto the redundant standing on them, the redundant onto them): the one running through, else the larger, stays what the other bolts onto, its own end left as it is, said — never both cut back onto each other; an end whose axis lies in neither flange's plane of the joint's leg (a plan diagonal at a vertical post) gets the member running through in whose flange's plane it lies (the horizontal), if there is one — named first, so that its leg lying on it is the one bolted. **Searched** (2026-11-20, L1): an end left for a hand detail is tried on the other members it could bolt onto at the joint (single angles, its axis in a flange's plane; those running through first, in the same order), at most two each; a joint takes another member only where that lays out more of its ends, also after the clash check (else it is laid out as before) |
| Laid flat | a member lying more than 2° off what it bolts onto (the value decided 2026-11-19; 5° before) is turned (its roll) **only where that helps**, **one roll for the whole member** (J3, 2026-11-19): where all its ends agree within 2° (the middle of their turns: an end that was flat stays flat, at joints not laid out too) — any turn, the smallest that does it; an **equal-leg** angle may bolt its other leg at one end (a quarter turn more), as a member running from a horizontal flange to an upright one does —; **class by class**: the legs and chords are not turned to suit what bolts onto them, then the diagonals, the secondary bracing (horizontals, plan and hip members, and members without a class — said), the redundants last, each class turned with the ones before already in place; no end of it at a joint not laid out is laid out with its roll now, and at least one of its joints is laid out with the turn; otherwise its roll stays and the preview's notes say why. A roll the layout set is taken back when none of its joints is laid out with it any more. **Half a turn** where an end on a flange's inner face cannot be laid out there (it runs towards the angle's other leg): its outstanding leg to the other side, kept only when more of its ends are laid out and no joint of it loses one (an X-brace: one diagonal on the outer faces of the legs, the other on the inner faces, back to back where they cross). A roll given by hand is kept unless replaced; a leg's or chord's roll set by **Orient angles** is always kept. **Bottom up, then out** (2026-11-20, L1): a member that no one roll lays flat at all its ends, none of them flat now, is turned to lie flat at its end on the tower's **body** first (the lower first), its ends on the arms and the top taking what comes; the body, the arms and the top are found from the legs' lines (no names). Joints alike (J4) are planned at the first of them in that order |
| Concentric first | its gauge line through the work point (drawn so; the analysis keeps the member's axis there, the code's slenderness curve takes the eccentricity gauge to centroid); its end pulled back until its steel clears the flange's heel (on the inner face: the angle's other leg and root), the ends placed before it and the joint's fixed steel (what is not laid out: members in line, built up, given by hand, left for a hand detail; their bolts) by the gap |
| Searched (2026-11-19) | each joint is **searched**, not filled one member after the other: the planes on the biggest members first (what bolts onto a member laid out keeps clear of it as laid out); in each plane every order that can matter, the decided order first (the diagonals, then the secondary bracing, then the redundants — decided 2026-11-19 —; then the wider leg, the larger angle), backtracking where an end does not fit — the most ends laid out wins, then the least moved sideways, then the decided order. Typically a short redundant placed first and the bracing pulled back past it. At most 400 tries per joint (said where reached). **Clash-aware** (2026-11-20, L2): while planning, the layout sees what the clash check after writing sees — each member's outstanding leg to its full height, the nuts behind the flange or the plate, each plate's outline as it will be drawn (round the work point, the members' legs over their bolts, the flange under it) — and a member bolting onto a member laid out at the same joint is planned where that member will be drawn. A plate that would run into steel already there **stops short of the work point** (since 2026-11-20): round its members' legs from the flange's toe over their bolts (each bolt's end and edge distances kept) and the flange under them, cut straight short of what it would still run into (at most four cuts; it must still lie on the flange over half a square of its width) — else it is not laid out (its members bolted directly where their bolts land, else left, said: "… the plate would run into …"). The plate checks take the outline as cut |
| A shift | only where that needs more than the longest pull-back (or more than the member's half less its bolts): the smallest sideways move that fits, searched every 5 mm (since 2026-11-27, O44 L32; before, a millimetre at a time — at most 4 mm more than the least, each place checked), up to the shift limit. The analysis takes it as an eccentricity (a rigid end offset) |
| Onto the leg or a plate | directly when every bolt of the plane lands on the flange (clear of its other leg and root by the nut, the edge distance from its toe — the code's when its plugin gives one, else the structure's default minimum, assumed, not a code's) and, where the member it bolts onto ends at the joint (pieces in line not confirmed one part, a member whose own end is laid out there), on that member's steel past its cut by the end distance; else every member of the plane onto one plate on that flange, its bolts past the flange by the nut and the gap — on the outer or the inner face. Plates: as thick as the thickest leg bolted on it, outline round the bolts (the code's end and edge distances) cut at the flange's heel by half the gap (on an inner face: at the angle's thickness, root and half the gap from it, clear of its other leg); at a corner one per face, bolted to its flange, or welded together. Each plate the layout makes names the member whose flange it lies on (`on`, since 2026-11-20: it is drawn, seated and tested for clashes on that member — before, a plate on a bracing member's flange was taken to lie on the joint's leg; the file is then written at version 23). **Slightly more plates** (2026-11-20, L1): where the joint would leave members for a hand detail, a face bolted directly is also tried on a plate (taken only where that lays out more — bolting directly wins a tie), and an end bolted directly that would be left for a clash is tried on a plate first. An end on a plate lies the plate's thickness farther out of the flange: not in the analysis, as for every plate (**NOT ON THE SAFE SIDE** by that offset: its moment is missing, so a usage can be too low; the estimated eccentricities take it) |
| Off the flange | a member that no roll lays flat at both its ends (2026-11-19): up to 20° off (its ends needing rolls a few degrees apart; since 2026-11-20, L3) first onto a **plate bent by as much** from the flat plate of its face on the flange — one plate, no weld, its bend clear of the member's bolts by their edge distance, turned away from the flange or (past the flange's toe) towards it, whichever moves the member less; the end that lies flat is the one flat now, else the one first bottom up, then out (so an arm's or the top's end takes the bend). Else, or more than 20° off, onto a **plate in its own plane**, welded along the line where it meets the **flat plate** of its face on the flange (the other ends of that face bolted onto the flat plate) — both plates as thick as the thickest leg on them, the weld from both sides (each side a throat of 0.4 × that thickness in whole millimetres, at least 3 mm: the layout's choice, written so the weld is checked), the member's bolts past the flange's toe. On the flange's outer face, or its inner face for a member coming from inside the leg's corner. Only where the member then lies at most one plate thickness farther out of the flange than on a flat plate (its line of action off the work point is not in the analysis); else, and where the flat plate would not reach the flange or would pass too near another end's bolts, a hand detail, said |
| No fit | the member is left exactly as it is and listed with why ("R1 and D1 within 3°: no room on one plate …"); the rest of the joint is laid out. A member left for its own sake (no roll lays it flat, too short, built up…) **keeps its place**: the ends laid out keep clear of it as it is, so the joint needs only that member by hand. Laid out, a member whose steel, bolts or plate would run into anything is first pulled back past it (up to three times), then left as it was with the clash; an end laid directly onto a member whose bolts would not fit that member as written (its flange, its steel where it ends at the joint — the joint checks' rule; e.g. that member left as it was) is left as it was too, said ("laid out, … would run 6 mm into each other"); likewise (2026-11-20) an end whose holes in the member it bolts onto would overlap another end's (one on the flange's outer face, one on its inner face), and the members on a plate whose own bolts onto the member it lies on would lie outside its outline or beyond that member's steel — and the rest of the joint laid out again without it (up to six rounds; then the joint is left whole, as it was). Never forced |

### The window

| Field | What it does |
|---|---|
| Detailed by hand: use these first | only where a joint is detailed by hand: [its kind's joints not whole](#joints-detailed-by-hand-used-first), **Use …'s at them…**, **Leave them out of the run** |
| Joints | [the list](#the-list-of-joints) of the joints to lay out, each with where it stands |
| Orient the whole tower's angles first | there where the legs or chords stand turned off the faces: [above](#the-angles-oriented-first) |
| Detailing practice, **Edit…** | whose shop practice the layout follows: this file's own `[layout_practice]` over the code plugin's of its member check, value by value, over the program's default. It says which kinds of parts the layout may make (bolted directly, a flat plate, a bent one, a welded one), the faces tried first, the plates' thicknesses and shapes. [Its editor](detailing-practice.md); its values, each with where it comes from and its effect, are under *More settings*. A practice with a value out of range is not used (red, with why) |
| Choose the plates' thickness by the checks | on; greyed without load cases. [Plate thickness by the checks](#plate-thickness-by-the-checks). About 1.4 times as long |
| Then solve the clashes at the joints left | off: after the run, [Solve the clashes](#solve-the-clashes-at-the-joints-left-after-the-run) at every joint it leaves not whole, kept only where better; every turn and move said (marked). Slow: about 20 s per joint left, hours on a large tower |
| **More settings** | the rest of this table down to *Replace values given by hand*, closed at first. Where they go beyond the practice, the window says so and the run's notes do |
| Gap between steel (mm) | between the steel of members that do not bolt to each other, and from their bolts' nuts. **Not from a standard** (none was given): 10 mm to start with |
| Longest pull-back (mm) | how far a member's steel may stop from the work point before a shift is tried. Not from a standard: 300 mm to start with (measured on the 78 tower files of a real line: 95 % of the ends laid out need at most 136 mm on every tower, the largest 344 mm) |
| Shift limit (mm) | the largest sideways move of a gauge line off the work point (0: never moved). Not from a standard: 30 mm to start with (measured on the same towers: 37 of 18 289 ends needed a move, the largest 20 mm) |
| Bolt where an end has none | two bolts of it in one gauge line, **provisional** |
| Preset for bracing, redundant, crossing, leg | a connection preset's bolts for an end of that class without bolts (before the bolt picked); provisional too |
| Plates at a corner | each bolted to its flange (usual lattice practice) · welded together |
| Replace values given by hand | off: a cut, shift, roll or what a member bolts onto given by hand is kept (the layout works round it); on: replaced |
| Take the earlier layout out at the joints this run leaves | in the result, where there is such a layout; off: a joint this run does not lay out keeps what an earlier run made there, listed as left with why. On: with Apply the plates that earlier run made there and the values it set at the member ends are taken out (values given by hand stay), in the same undo step. The preview lists what would go, either way: [the earlier layout at the joints a run leaves](#the-earlier-layout-at-the-joints-a-run-leaves) |
| Pieces in line: **Confirm all (n)**, *Each joint* › **Confirm** | writes the pieces proposed one part (`kind = "continuous"` at both ends; a little apart in roll: one roll half-way, the pieces already one part with them included), one undo step; run again then. Those not proposed are listed with why |
| **Run**, **Run again** | works the layout out on a copy: nothing is written. While it works: **Cancel the run** ([the run](#the-run-its-time-and-cancel)) |
| **Apply (n joints)** | writes the preview, one undo step; there only when the result is of what the window asks now |
| Cancel, Escape | closes the window, nothing changes |

**Good to know:**

- **Laid out once per kind** (2026-11-19, J4): joints alike by the tower's symmetry or a repeated panel (members, sections, rolls, classes and what the layout reads of them alike) are planned once; the others take that plan, mirrored or turned, and are checked for clashes in their own place — where it does not fit there, the joint is planned on its own. The result's line of numbers says on hover how many joints took the plan of a joint like them.
- What the layout set is **automatic** (the file's [record](structure-library.md#the-joint-layouts-record)): Joint details says *laid out automatically* (on hover: which values), *provisional bolts* and *Needs a hand detail: …*. A value you change becomes yours and is kept.
- **It follows later changes** (in about a tenth of a second on a tower of 3 000 members: only the joints touched, worked out from what they read): an edit near a laid-out joint — a plate made thicker, a member's section, roll or bolts, a value at an end, a joint moved, a setting — lays that joint out again in the same undo step, your values kept, the bolts' grips following the plates. If it no longer fits, the edit is kept, the joint's layout stays as it was and the edit's message says *no longer fits, its layout kept, needs a hand detail* with why.
- **Provisional bolts keep the tower at level 3** for the joint details — everywhere: OHL-Structure, OHL-Design (the structure picker and the structure's properties say why), `ohl structures fe` and the line's calculation level 4. With `joint_details = true` the calculation says so and checks the members in the simple form until no bolt is provisional.
- Where the design code gives **no minimum bolt distances** (the simple check, a plugin without them), the layout keeps the structure's **default minimums** (Design › Member cross-sections, first row, *default bolt minimums*: end and edge 1.5, spacing 3 bolt diameters to start with) — a default minimum, assumed, not a code's. The provisional bolts' pitch and end distance are the default minimums too.
- A member on the **inner face** of a leg (as its roll turns it) is laid out there, directly or onto a plate on that face, clear of the leg's other flange; where it runs towards that flange it is turned half a turn where that helps. A plate on a **built-up** member (two angles back to back or in a star, four in a cross; since 2026-11-20, J6, in active development) lies on the angle of it facing the members, as on a single angle, kept clear of the member's other angles, and only where the joint lays out more ends with it; **between the angles** (since 2026-11-22, L15, in active development) for members whose leg lies across the gap between two of its angles (a plan member flat on a built-up horizontal's backs, say): a plate in the gap as thick as the gap (`between`, structure file version 25), the members on its far face pulled back clear of the other angle, its own provisional bolts through both angles (where the gap is at least half the thickest leg on it; else by hand, said); a plate you add at a built-up leg without naming the member it lies on stays drawn through the work point as before. A member is laid out on the face of the member it goes onto that Joint details then draw it on — also one that names nothing it bolts onto (since 2026-11-22, L16, in active development; before, such a member could be planned on the outer face and drawn on the inner). Members on both sides of one plate: by hand only — except a plate between a built-up member's angles: members across its gap from either side (or on the two pieces of a member one part through the joint) share the one plate, each on its own face (since 2026-11-23, L17, in active development; before, each had a plate of its own in the one gap and the two ran into each other).

  ![Lay out joints on an invented K-brace whose leg is four angles in a cross: the two diagonals laid out onto a plate on the angle facing them, nothing running into the leg's other angles](../images/structure-tools/tool-lay-out-joints-built-up.png)

  ![Lay out joints on an invented built-up diagonal (two angles back to back, a 9 mm gap): before, a redundant across the gap running into the diagonal; after, pulled back onto plate G1 between the angles, 9 mm thick, no clash](../images/structure-tools/tool-lay-out-joints-between.png)
- A **plate on a built-up member's angle** (two angles back to back, a star, a cross — on the outer face of the angle facing the ends, not between the angles) is **held by its own bolts through that angle's flange**, as a plate on a single angle is: as many as its members' bolts on the larger side, provisional, checked by the joint checks (since 2026-12-03, L34's decision 31, first part, in active development; `ohl-structure-layout run --no-built-up-holds` turns it off). The run weighs it: a joint laid out worse with such a plate after the checks after writing than its plan without it is planned again without it, and the members' turns are chosen on plans without it (`--built-up-unweighed` turns that off). Before, such a plate got no bolts of its own and was therefore not made: its ends were left for a hand detail ("… is built up"). The run's notes say for each such plate that its force enters **one angle** of the member — NOT ON THE SAFE SIDE: the stitch bolts and packing passing it on to the other angles are not checked; safe where they are designed for it at the joint, or where the member passes its check as that one angle alone ([theory](../theory/joint-layout.md#a-plate-on-a-built-up-members-angle-held-by-its-own-bolts-decision-31-first-part)).

  ![Joint details on an invented K joint whose leg is two angles back to back, before Lay out joint: the two three-bolt diagonals drawn through the leg's angle, in red](../images/structure-tools/built-up-holds-before.png)

  ![The same joint after Lay out joint: both diagonals on plate G1 on the outer face of the leg's angle, the plate held by six bolts of its own through that angle's flange](../images/structure-tools/built-up-holds-after.png)
- The **gusset between a built-up member's angles takes the practice's thickness** (since 2026-12-04, L34's question 44, in active development; `ohl-structure-layout run --no-gusset-practice` gives the run of before). A plate between two angles back to back was as thick as the section's gap and refused where that is thinner than the practice's least plate — on imported sections nearly always, the gap being fitted to the section's properties. Now the gusset is as thick as the practice's plate for the member's own legs (at least the section's gap), and the member's two angles are **drawn as far apart as the gusset is thick at that joint**, each moved by half the difference; the Joint details say so at each such member — *"its two angles are taken 6 mm apart at this joint, astride the gusset G1 (6 mm thick: the detailing practice's plate, or the gap it lies in where that is wider), though its section gives a gap of 4 mm — proposed: give the section its real gap"*. The section, the member's check and the analysis are not touched: give the section its real gap in the section library to make them agree. Since 2026-12-05 (question 55) the member's own check also counts a built-up end's bolts astride a gusset thicker than its section's gap in **two shear planes** — angle, gusset, angle — as the joint checks always did: at level 4 with the joint details taken, and in the member's capacity shown in Joint details (before: one plane worked out, so the member's design data counted). A gusset thinner than the gap by more than 2 mm stays one plane (packings, not counted) ([theory](../theory/joint-layout.md#a-built-up-end-astride-a-gusset-the-members-own-shear-planes-question-55)). And a **built-up member ending** across such a gap — or across the gap of a member of two angles in a cross running on (since 2026-12-04; measured on eight private towers: joints whole 4 022 → 4 046 (24 gained, none lost); 52 joints better, none worse; joints written 5 806 → 5 852; ends laid out 14 254 → 14 342; plates 5 929 → 6 007 (bent 754 as before, with bolts of their own 5 235 → 5 311); clashes left after writing 324 at 145 joints → 316 at 137; the run's processor time 3 465 → 3 494 s (within the scatter)) —, its own backs in the planes of that member's backs, is laid out **astride the gusset** — one angle on each face, its bolts through angle, gusset and angle (two shear planes, the grip through all three), never bolted directly onto a member. Built-up ends elsewhere (their gap beside a flange, at another built-up member's end) are still left for a hand detail, said "no single angle" ([theory](../theory/joint-layout.md#the-gusset-between-a-built-up-members-angles-at-the-practices-thickness-a-built-up-end-astride-it-question-44-first-form)).

  ![Joint details on an invented joint, before Lay out joint: a bracing of two angles back to back ending on a diagonal of two angles back to back that runs on, both sections' gaps 4 mm, the members drawn through each other in red](../images/structure-tools/astride-before.png)

  ![The same joint after Lay out joint: gusset G1, 6 mm thick, between the diagonal's angles, held by two bolts through both of them; the bracing astride it with two bolts through both its angles; the notes say the angles of each member are taken 6 mm apart at this joint](../images/structure-tools/astride-after.png)
- An end on the **inner face of a built-up member's leg** that leaves the joint over that angle's heel — towards the angle's other leg — goes onto a **plate bent round that other leg**, as on a single angle (since 2026-12-05, L34's question 50 (a), in active development; `ohl-structure-layout run --no-bent-built-up` gives the run of before, when such an end was left "turn it, or lay it out by hand"). The flat on the other leg's outer face carries no member: its own provisional bolts name the angle they pass through (`[plate.leg_bolts]` `angle`, counted from 1 among the section's angles; a file is written at structure file version 36 only where a plate's bolts name one). It is a case of the joints where no plate between the angles is laid out (the run plans a joint without one where it lays out less there). **NOT ON THE SAFE SIDE**, said in the run's notes for each such plate: the plate's force enters one angle of the built-up member, and the stitch bolts and packing that pass it on to the other angle are not checked — where they are few or far from the joint, that angle carries the force alone that far; stitch bolts or a packing plate at the joint designed for the force, or the member passing its check as that one angle, make it safe ([theory](../theory/joint-layout.md#a-plate-bent-round-an-angle-of-a-built-up-member-question-50-a)).

  ![Joint details on an invented joint, before Lay out joints: a redundant single angle on the inner face of the long leg of one angle of a diagonal of two angles back to back (10 mm apart), leaving the joint over that angle's short leg, drawn through the diagonal in red](../images/structure-tools/bent-built-up-before.png)

  ![The same joint laid out without a plate between the angles, seen from the short legs' side: the redundant on plate G2, bent round the short leg; the flat G1 on that leg's outer face held by two provisional bolts through that one angle; nothing running into anything](../images/structure-tools/bent-built-up-after.png)
- A **built-up member ending with its backs parallel to a flange** of what it bolts onto — a single angle, or an angle of a built-up member — goes **astride a plate on that flange's outer face** (since 2026-12-05, L34's question 44, second form, in active development; `ohl-structure-layout run --no-astride-face` gives the run of before, when such an end was left "no single angle"). One of its angles lies on the plate's far face, the other in the flange's own plane, so the end is pulled back until that angle lies past the flange's toe; the plate is held by bolts of its own through the flange, and the end's bolts pass through angle, plate and angle (two shear planes). Where it is not tried the end's row says why after "no single angle": it does not leave the joint over the toe, the angle the layout reads lies on the flange's inner face (no plate is laid out there), its backs lie off the flange, a splice's cover lies on that face ([theory](../theory/joint-layout.md#a-built-up-end-astride-a-gusset-on-a-flanges-face-question-44-second-form)).

  ![Joint details on an invented joint, before Lay out joint: a bracing of two angles back to back ending on a single-angle diagonal that runs on, its backs parallel to one leg of the diagonal, drawn through the diagonal in red](../images/structure-tools/astride-face-before.png)

  ![The same joint after Lay out joint: plate G1, 6 mm thick, on the outer face of the diagonal's leg, held by two bolts of its own through it; the bracing pulled back past the leg's toe, its two angles astride the plate with two bolts through both](../images/structure-tools/astride-face-after.png)
- A **bent plate and every plate's holding bolts keep clear of the joint's other steel** already in the plan (since 2026-12-03, L34's open question 47, in active development; `ohl-structure-layout run --no-solids-clear` turns it off). A bent plate round a member's leg is placed clear of the members that run on through the joint, of a leg's other piece and of what was laid out before it; where it would run into one, its ends are pulled back 10 mm at a time (up to the longest pull-back) until it is clear — the run's notes say by how much — and where no place is clear it is not made, its ends left for a hand detail with what it would run into (*"… a bent plate round that leg does not fit: its flat on L1's other leg would run into V2"*). A plate's holding bolts are placed past a leg's other piece nested behind the flange they go through. Before, such parts were written, found by the check after writing, and the ends taken back or pulled back one round at a time ([theory](../theory/joint-layout.md#bent-plates-and-holding-bolts-placed-clear-of-the-joints-steel-in-the-plan-open-question-47)).

  ![Joint details on an invented leg in two pieces, the upper one nested 150 mm into the lower one, with a diagonal, after Lay out joint: the diagonal on plate G1 on the lower piece's outer face — the nested piece lies on the inner one —, the plate's holding bolts below the nested piece's end, nothing running into it](../images/structure-tools/solids-clear-after.png)

  (Until 2026-12-04 a second picture stood here: the same joint as a run without the rule left it, the diagonal not laid out because a holding bolt's head was found in the nested piece. That head was drawn on the wrong side of the flange — the plate lies on the inner face, see the own bolts of a plate on an inner face in the [theory](../theory/joint-layout.md#a-plate-on-a-flanges-inner-face-its-own-bolts-drawn-where-it-lies); drawn where it is, a run without the rule lays this joint out too.)
- A **plan or hip member lying level** between two horizontals that end at the joint — their level legs in one plane with it (within 2°, their faces within 1 mm as drawn) — goes onto a **level plate** lying on both level legs, held by its own provisional bolts onto both horizontals (since 2026-11-24, L20, in active development; `[plate.also_bolts]`, structure file version 26): before, such a member lying on none of the flanges of the leg or of the member running through was left for a hand detail. Where the second horizontal's bolts find no room, or its level leg ends up out of the plate's plane once the horizontals are laid out, the plate is held by the first alone and the notes say why. The joint checks take both horizontals' bolts as the plate's holding bolts, each carrying the plan member's force whole (on the safe side) and, since L21, also the force the plate may pass from the other horizontal — each share from none to the whole, the larger bolt by bolt; each horizontal's own end bolts likewise ([theory](../theory/joint-groups.md#the-force-a-level-plate-passes-between-its-two-holders-l21)).

  ![Lay out joints on an invented corner: a plan diagonal between two horizontals ending at a post, laid onto a level plate held by its own bolts onto both horizontals](../images/structure-tools/tool-lay-out-joints-level.png)
- A **level member of a horizontal plan arriving at a leg** (a plan diagonal or strut, more than 20° off the leg's flanges) where a horizontal **ends** at the joint with its outstanding leg **a few degrees out of the plan's plane** — the slope of a tapered face, up to 10° — can be laid out onto that leg of the horizontal — **an option, off by default** (`ohl-structure-layout run --level-near 10`; since 2026-12-03, L34's decision 29, first part, in active development): bolted flat where only a twist, else on a plate bent by as much, bolted to the horizontal's flange by its own holding bolts (no weld). Before, only a flange within 2° of the plan's plane was looked at and the member was left for a hand detail at the leg. The run weighs it joint by joint (the joint is kept as without it where that lays out as many ends on no more plates) and, since 2026-12-03, member-wide before the run: a member so named is kept only where the joints it reaches lay out more member ends in all with the rule and no joint that was whole is lost (two or more whole layouts more; `--level-near-unweighed` turns that off). Where only the leg is there, the member stays for a hand detail. Off by default because, measured on eight towers, it made no joint whole and left nearly as many joints worse as better (a member's roll decided anew moves its ends at its other joints). ([theory](../theory/joint-layout.md#a-plans-level-end-onto-a-horizontal-a-few-degrees-out-of-its-plane-decision-29-first-part))
- A member that no roll lays flat goes onto a **plate in its own plane** welded to a flat plate on the flange; where that plate puts the member's axis more than a plate's thickness farther out of the flange, it is laid out up to **40 mm** (since 2026-11-24, L20, in active development; the program's value, not a standard's; before: a hand detail): the offset is recorded with the plate and taken by the **estimated eccentricities** (the Results tab's tick, an option at level 3, off by default). Without them — or at level 4 — the analysis says NOT ON THE SAFE SIDE for those plates: turn the estimated eccentricities on to have the offset checked.
- A **flat plate's own bolts** (since 2026-11-20, L5o, in active development): where a plate lies on a member that runs on through the joint and none of the joint's legs bolts onto it, the layout gives it at least two **provisional** bolts of its own onto that member (`[plate.leg_bolts]`; more where one member on the plate has more bolts — the program's starting value, not a code's), within the member's flange, inside the plate and clear of the other bolts there, as the bent plate's. The joint checks then check how the plate is held (its holding bolts and the member's bearing under them) — before, *not checked*. Where they do not fit, on a plate stopping short of the work point whose outline round them would run into something (since 2026-11-21, L9; before: on every such plate), or on a built-up member, the plate is laid out without them and the window's notes say why (its holding stays *not checked*). The run plans a joint without them where it lays out fewer ends with them. At a joint laid out like another (mirrored or turned), the bolts name the leg the map carries the other joint's onto (since 2026-11-20, L7; before, a mirrored joint's bolts could land on the other leg, off the plate, and the run took them back). Since 2026-11-24 (L22, in active development) they are also placed clear of what the layout puts at the joint after that plate — another plate on the same face, the other members and their bolts' heads and nuts (on the member's other flange in the angle's corner too), the other plates' own bolts —; where no place inside the plate is clear they are placed as before and the notes say so (the clash check after writing then tests them, as since L21).
- **Why the member a host was chosen for is not laid out there** is said since 2026-12-03 (L34, in active development): the note of a joint "planned with G where the file draws it" ends with "with the name — G onto H: …" and the reason the plan with that host gave (its plate would run into a part, its outstanding leg points towards the flange, the joint was no better for it…), member by member. For a plan member left at a leg this is what to read first: it says what kept it off the horizontal.
- **A member the layout chose a host for but does not lay out** (since 2026-11-21, L8, in active development): to plan a joint, the layout picks what a member bolts onto where nothing says (the member running through the joint) — but writes it only for the members it lays out. A member it leaves is drawn without it, often elsewhere. The joint is then planned once more with that member where the file draws it, so that the plates and ends around it keep clear of it where it really is; that plan is kept where it lays out more ends, or as many on no more plates, and leaves no member unsaid that needed a hand detail. The window's notes name each such joint. A member with its face given by hand keeps the host chosen. It makes the run slower (measured on six real towers: about a third more, the median 30 → 41 s per tower).
- **The bolts of a member left as it is** (since 2026-11-21, L8, in active development): of two members bolting onto each other, the layout keeps one as it is and lays the other out onto it. That other member now keeps the first one's bolts on its flange: its cut and move only where each of those holes stays within its flange, past its cut by the end distance, and its own bolts the minimum spacing from them (the code's distances, else the structure's default minimums — assumed). Where no cut and move within the longest pull-back and the shift limit does, it is left for a hand detail and the joint says why (before, it was laid out and then taken back).
- **A plate's outline read in its own plane** (since 2026-11-21, L9, in active development): a plate whose outline is in the file (one the layout wrote round its bolts, or one you drew) lies in the plane of all its corners. Before, its plane was taken from its first three corners — in a line where the outline runs straight there, as one written to a tenth of a millimetre often does — and the members on it could be drawn on their other leg, their bolts along the plate. Files laid out before are read so too.
- **An end on a plate on a member drawn off its line** (since 2026-11-21, L9): the plate and the ends on it lie on that member where it is drawn (seated on its own leg, shifted), as an end lapped on it directly has since L7 — also where nothing else bolts onto that member.
- **A welded plate's flat plate** (since 2026-11-21, L9, in active development): the flat plate a plate in a member's own plane is welded (or bent) to is planned with its outline as the layout writes it — round the work point, the seams and the flange under them — and kept clear of what is there (a member lapped on the same face, say). Where it would run into something it stops short of the work point and is cut straight short of it; where that does not fit either, the member in its own plane needs a hand detail and the joint says why. Such a flat plate's clashes after writing now take back the members on its welded plates (before, with nothing bolted on it, they were written unsaid).
- **A plate stopping short of the work point gets its own bolts** (since 2026-11-21, L9, in active development): as a flat plate round the work point (L5o), where its outline grown round them still runs into nothing and keeps each holding bolt its distances from the edge; else none, and the window's notes say why (its holding stays *not checked*).
- **Faster** (since 2026-11-21, L9): the same layouts in about three quarters of the time (measured on six real towers: the median 45 → 33 s per tower with L9's other changes in).
- **Members on either side of a leg's flange** (since 2026-11-21, L10, in active development): where two or more members lie on one face of a leg's flange and go onto a plate there (or one is left for want of room beside another), the layout tries some of them on the flange's other face — half a turn of the member, its outstanding leg to the other side —, the diagonals onto the inner face first, as on many towers (the horizontals on the outer face, the diagonals on the inner one, meeting at one point without a plate). It keeps the turn only where the member's joints then lay out more ends, or as many on fewer plates, and none fewer; and only where the member's leg then lies no farther from the work point across the flange than before (onto the inner face it lies nearer). A turn the other way (from the inner face onto the outer one, farther out) is only proposed in the window's notes, with the bending it would add; turn the member by hand to take it. The move across the flange is not a `shift`: it is where the member sits on the flange, which the calculation leaves out for every member, as before (see the theory page).

  ![Lay out joints on an invented joint: a horizontal and two diagonals meeting a wide leg from one side; before, all three on a plate on the flange's outer face; after, the two diagonals on the flange's inner face and the horizontal on its outer face, all three bolted directly, no plate](../images/structure-tools/tool-lay-out-joints-both-faces.png)
- **Bolts that join nothing** (since 2026-11-21, L10): a member left as it is that bolts onto nothing at a joint (two pieces in line not confirmed one part, their splice not given) is drawn with its bolts — its own, or its design data's —, which then join nothing. Such a joint is no longer counted as laid out whole: the window says *its bolts join nothing* with the member, and why. Confirm the pieces one part (*Pieces in line*), give the splice, or say what it bolts onto. **Since 2026-11-22 (L14)**, where the layout puts a plate on that member's own flange (where nothing runs through the joint: an arm tip, a K-brace's apex), the member's end is bolted onto that plate and its bolts hold it: the notes say *its end bolts hold the plate*, the file names the plate's holder (`held_by`, structure file version 24) and the joint checks check those bolts as the plate's holding bolts. Where its bolts would run into other steel, it is put back as it was (by hand, said with what it runs into).
- **A plate drawn on its flange** (since 2026-11-21, L10; every file): a plate without an outline given, on an angle's flange, all of whose members lie within 2° of that flange, is drawn in the flange's plane (before, in its first member's plane, up to 2° off). An end's own bolt head and nut on its own plate, its leg within 2° of the plate, touch the plate (as on a flange) — the decided 2° rule; before, they showed as running a few millimetres into it, and the layout took such ends back.
- **An end moved sideways to pass the flange on a plate** (since 2026-11-21, L11, in active development; **Request**, at a leg splice: "the diagonals need a horizontal shift and a pull back as well as a plate"): an end going onto a plate whose bolts would need more than the longest pull-back to pass the flange's edge is moved sideways — the least whole millimetre within the shift limit, its `shift` (an eccentricity the analysis takes) — so that they pass it within the pull-back; kept at a joint only where it lays out more ends, or as many on fewer plates. The joint then often takes one plate per plane of the leg with every end of that plane bolted onto it. **Tried by [Solve the clashes](#solve-the-clashes) per joint, not in a run of Lay out joints** (measured on real towers: in a whole run it laid out fewer ends at more joints than it gained).
- **One plate per plane** (since 2026-11-21, L11): two plates the layout would put on flanges lying in one plane of members running on as one part through the joint (a chord whose pieces have their own names) are one plate, its ends shared.
- **Both faces of one plate** (since 2026-11-21, L11; from a picture sent: "both diagonals could be on the same plate just bolted on different sides"): an end the layout would put on a plate bent or welded in its own plane, whose leg lies flat (within 2°) in the plane of a flange on that flange's inner side and leaves over the heel, goes onto the **back** of the flat plate on that flange's outer face instead, past the heel — pulled back until its steel clears the heel's line by the gap (its leg's whole width, on the safe side) and its bolts by their nuts and the gap. One plate instead of two or three. The joint details draw such a member against the plate's back (a plate with members on both sides of its leg's flange; before L11 such a member, given by hand, was drawn the flange's thickness and the plate's off the plate).
- A **welded plate** (a plate in a member's own plane welded to a flat plate) is two plates of the file, the one in the member's plane marked in the record so the member is drawn lying on it; its weld's throat and length are written (`[[plate.weld]]`) so the weld is checked — change them like any weld (Joint details › the plate). Since 2026-11-25 (J7b) the layout also writes its **sides**, `sides = 2` (welded from both sides, as laid out; the length both together): where two such plates are welded to one flat plate and a weld is bent about its seam by the other member's force, the two fillets take that moment as a couple across the plate and the check covers it (before: said NOT ON THE SAFE SIDE). A weld you gave by hand on such a plate keeps your sides (not given: the worse of one fillet and two is checked).
- A **bent plate** (since 2026-11-19): a member lying on a flange's inner face that leaves the joint over the heel — through the angle's other leg — is laid out on a plate folded round that leg: one flat where the member lies, the other on the other leg's outer face, bolted to it by **provisional** bolts (`[plate.leg_bolts]`) — as many as the members on the plate have bolts, at least two, in one row along that leg (since 2026-12-03, L34, in active development; before: always two, and a plate whose members had more bolts was not made; `ohl-structure-layout run --no-bent-holds` gives that again). The member stays where it lay, only pulled back; the plate is as thick as the thickest leg on it, bent at an inside radius of **two thicknesses — the program's starting value, not a standard's: check it against your steel's bending rules** (change the bend's radius in the file; it is kept). Turning the member half a turn onto the outer face is tried first. The bolts holding the plate lie on the steel of the member they bolt onto (since 2026-11-20): where it ends at the joint, past its cut by the end distance (moved out along it where needed, the flat with them), and slid along it clear of the holes there — the default minimum spacing from each (since 2026-11-20); no place within the longest pull-back: a hand detail, said. Where the other leg is too narrow for the bolts holding the plate, or a member already bolts directly on that leg's face there, the joint says why and the member needs a hand detail. Each flat is checked as a plate; the bend's own bending is checked by the code's plugin (since 2026-11-19; a plugin without that check: not checked, **NOT ON THE SAFE SIDE where it governs** — a failure there would not be found; a plugin with the bend check takes it — said on the plate). In the bill of materials the bent flat is weighed from the developed area.

  ![Lay out joints on an invented joint: a plan member on the inner face of a horizontal's flange, leaving over the heel, laid out onto a bent plate round the horizontal's other leg (two plates, no clash after)](../images/structure-tools/tool-lay-out-joints-bent-plate.png)
- A **plate bent by a few degrees** (since 2026-11-20, L3): written as a bent plate (`[plate.bend]`, its angle the member's few degrees, the inside radius two thicknesses — the program's starting value, check it against your steel's bending rules), the flap carrying the member, the flat on the flange the face's other members. Its bend is a row of the joint checks (the code's strict check: no relief for the flats bearing on each other); the member lies at most one plate thickness farther out of (or nearer) the flange than on a flat plate — like every gusset's offset, not in the analysis. Since 2026-11-26 (L28, in active development): where no plate welded in the member's own plane fits, a plate bent once may put the member up to 40 mm farther out of (or nearer) the flange — the offset recorded with the plate and carried into the analysis as the welded plate's (*Estimated eccentricities*, level 3; otherwise the run says NOT ON THE SAFE SIDE with how many such plates and the largest offset). Since 2026-11-20 (L3b, in active development) also: an equal-leg angle whose bent end has its outstanding leg towards the flange is tried with its other leg bolted (a quarter turn; the end lying flat stays flat), kept only where more of its ends are laid out; and an end that runs back towards the bend going away from the joint is bent away from the flange too, its steel kept clear of the bend wherever it lies over the flange (past the flange's toe it may pass the bend's plane; the clash check checks it).

  ![Lay out joints on an invented K-brace: the legs turned 8°, the diagonal D1 about 5° off the leg's flange, laid out onto a plate bent by as much (G2) from the flat plate on the leg (G1); the close-up turned to look along the leg](../images/structure-tools/tool-lay-out-joints-small-bend.png)
- **An end moved to bolt directly** (since 2026-11-20, L5, in active development): where a face of a member would go onto a plate because some end's bolts do not land on the flange, each such end is tried pulled back further, else moved sideways by at most the plate's thickness (the most is said with it), until its bolts land; where every end of the face then lands, they bolt directly and no plate is made. The move is the end's `shift`: the analysis takes it at level 4, and at level 3 with *Estimated eccentricities* on — without that option it is not in the analysis (**NOT ON THE SAFE SIDE**, as every shift: its moment is missing, so a usage can be too low). It is kept only where the joint lays out more ends, or as many on fewer plates. The window's notes name each end moved and by how much.

  ![Lay out joints on an invented K-brace whose leg, a wide angle, runs through the joint: before, the two diagonals running into each other; after, both bolted directly onto the leg — D1 at the work point, D2 pulled back further clear of it — where without the moves both went onto a plate](../images/structure-tools/tool-lay-out-joints-moved.png)
- A plate **stopping short of the work point** (since 2026-11-20) is marked `short` in the record and its outline written; change it like any outline (it is then yours).
- An `onto` you gave keeps being yours when the layout puts the member onto a plate on that member (since 2026-11-20): Joint details' *laid out automatically* says "onto (yours: D4, kept)", and a run again keeps it.
- **Leg splices**: where two legs of one section meet with their splice bolts, the joint says *where the splice is is not known* — confirm the leg splice places (*Leg splices*: one part by the decided rule), or give the splice there (+ Splice in Joint details), and lay it out again. A splice you confirmed is yours: a run (also one replacing values given by hand) keeps it and its provisional bolts.
- **Pieces in line confirmed one part** whose rolls were a little apart (Orient angles turns each piece to its face on its own: up to about a degree on real towers) get one roll, half-way between theirs (at most 2° apart — the value decided 2026-11-19, not a standard's); the proposal says so. A piece confirmed onto pieces already one part: the part's pieces get the one roll too (the mean of them all), so that no part confirmed before is left turned apart. Orient angles run again may turn them apart (the joint checks then say they are not one part, and each ends at the joint: on the safe side) — confirm them again.
- **The joints left after a run**: **Design › Review the joints left…** lists every joint not laid out whole with why, grouped by reason, to go through them one by one in the Detail view and tick each one reviewed ([Review the joints left](joint-review.md), 2026-11-26).
- **Undo** takes the whole run back in one step.

**What it changes in the results** (see *Usage before and after* in the
window for your tower):

- The **cuts** and **plates** change no member force: the analysis runs on
  the members' axes as before. The plates get their own checks (bearing,
  block shear, section, welds — [plates](../theory/joint-plates.md)); a
  welded plate's weld with the throat and length the layout wrote; a
  splice's covers as plates for their share by area, the bolts with the
  shear planes the covers give.
- A **welded plate** puts its member at most one plate thickness farther
  out of the flange than a flat plate would; that joint eccentricity, like
  a gusset's own, is not in the analysis (an assumption, said in the
  [theory](../theory/joint-layout.md#a-welded-plate-in-the-members-own-plane-step-4)).
- A **bent plate** leaves its member where it lay on the flange's inner face: nothing new for the analysis (its offset in the estimated eccentricities is 0; such an end is estimated, no longer an upper bound).
- A **concentric** end changes nothing in the analysis (drawn with its
  gauge line through the work point; the code's curve already takes that
  eccentricity).
- A **shift** is a rigid end offset: the moments where a frame member
  meets the joint change, and so the usages; where only bars meet it, the
  shifted member's own check takes the moment (since 2026-11-18; a
  cable's is left out, said **NOT ON THE SAFE SIDE**: the members there
  carry more than computed; make it a frame joint).
- **Provisional bolts** do not enter the calculation of the joint details:
  the tower stays at level 3 until no bolt is provisional.
- At level 3 the option **Estimated eccentricities** (Results) takes the
  shifts the layout writes — and, for the joints not laid out, those it
  would give, or the shift limit as an upper bound — without writing
  anything ([user guide](structure-analysis.md),
  [theory](../theory/estimated-eccentricities.md)); a welded plate's
  offset is taken there too.

## Two plates on one end

![Lay out joints on an invented tower whose diagonal D1 fails by its bolts' shear (133 %): the note says D1 at N2 is given a second plate G1b between it and its own three bolts, 133 % to 67 %; the close-up before (D1 not yet on a plate) and after (D1 between plates G1 and G1b), no clash](../images/structure-tools/tool-lay-out-joints-two-plates.png)

Where an end laid onto a plate fails the code's check by its bolts' shear,
the layout can put a **second plate** on the other face of the end's leg
(the end's bolts then shear in two planes), held by two or more bolts of its
own through a packing into the first plate, nearer the joint. It is kept
only where the end's usage falls and the joint has no more clashes; the
run's notes name each such end and say why others could not take one (a
second plate that would run into something: what, in words). The
forces come from the structure's own load cases (on the command line, a
table with `--loads`; `--no-two-plates` leaves every end on one plate).
Both plates, the packing and the bolts show in the 3D view, the Detail tab,
the close-ups and the bill of materials; Joint details' sketch says the two
shear planes. The second plate's own bolts are checked in Results' joint
checks as a bolt group of their own (half the end's force, the packing's
reduction of the code where it has one: SIA 263 6.2.2.5). Built, in active
development (not approved yet).

**Where its own bolts go** (2026-11-27): first nearer the joint than the
end's steel; where the first plate's bolts onto the leg fall there, those
bolts become the second plate's own (one bolt group through the leg, both
plates and the packing, drawn once); where that cannot be, beside the
end's bolts past its leg's toe. The note says which, and for an end left
on one plate what was tried and why not. The second plate's own bolts are
the joint's bolt size.

![Lay out joints on the invented tower with D1's steel stopping 120 mm from the work point: the note says D1 at N2 is given a second plate G1b on the first plate's leg bolts (three bolts, one group through the leg, G1, the packing and G1b), 133 % to 67 %, no clash](../images/structure-tools/tool-lay-out-joints-two-plates-shared.png)

**One bolt size per joint**: provisional bolts of an end without bolts take
the joint's size where the joint's other ends have one; the joints whose
bolts stay of several sizes are listed in the run's notes.

On the invented tower of the first pictures, D1's steel stops 260 mm from
the work point.

![The 3D view on D1's end after Lay out joints: D1 between the first plate G1 and the second plate G1b, the end's bolts through both, the second plate's own bolts nearer the joint](../images/structure-tools/two-plates-3d.png)

![The Detail tab on joint N2: D1 between G1 (6 mm) and G1b (6 mm), the second plate drawn on the other face of D1's leg with its own bolts; Joint details lists both plates, G1b with D1 onto it](../images/structure-tools/two-plates-detail.png)

![Joint details with a bolt of D1 picked: the bolt clamps its leg and the second plate, then G1, in two shear planes; the sketch What the values mean with D1's values says "2 shear planes: between plates G1 and G1b" under the leg, the second plate's outline dashed over the bolts](../images/structure-tools/two-plates-sketch.png)

## A bigger member where a joint needs room

*Built 2026-12-09, in active development (not approved yet); off by
default.* Where a joint is left not whole because the flange its ends bolt
onto is too narrow for them, a wider member can give them room. With
`--bigger-members` on the command line, the layout asks the **member
sizer** ([Choose the members](member-sizing.md)) for the member each such
joint's ends bolt onto (the member at the joint with the widest leg, not
one of the ends left): its group's lightest section of its family with
**wider legs** that **passes the member checks at the load cases' forces**
(the structure's own cases, or a table with `--loads`; the forces worked
out again with the new section; the joint-fit limits kept; every other
group left as it is). The joints of that group's members are then laid out
again, and the change is **kept only where at least one of them lays out
better** (more ends, fewer clashes, or whole) **and none worse** — weighed
against what the layout's own plates, bends and offsets did there. A
member's bolts are never changed by this step (one bolt size per joint):
a section that would need other bolts is not taken, said.

Nothing is silent: the run's notes say each group made bigger (its section
before and after, its mass, its usage, the joints it helps) and each group
tried and not kept with why; the notes of each joint helped name the
group. A bigger member changes the level 3 design — its stiffness, its
forces, every joint of its members — so it is a proposal with the layout,
to be checked like the rest: Undo takes the whole run back. Without load
cases nothing is tried (said). The tries are bounded (at most 24 groups and
3 rounds per run).

Measured on eight private towers (2026-12-09): about 0.6 % more ends
laid out and some 2 t more steel, but no joint more laid out whole, for
43 % more processor time — so it stays off by default; on one tower the
weighing missed new clashes that only the count after writing shows.
Since then the weighing takes the counts after writing (question 18);
measured again on the same towers with the layout's newer defaults: some
2 t more steel, 87 joints laid out better and 7 worse, still no joint
more laid out whole (one lost, at a joint none of the changed members
reaches) for 39 % more processor time — it stays off.

The theory: [Joint layout — a bigger member](../theory/joint-layout.md#a-bigger-member-where-a-joint-needs-room).

## Solve the clashes

![The Solve the clashes window on an invented joint: the clashes before and after, what the solution changes (steel stopping short, a plate added), the joint's close-up before and after, Apply and Cancel](../images/structure-tools/tool-solve-the-clashes.png)

(2026-11-21, O44 L11; built, in active development.) **What it is for:**
one click that clears a joint's clashes and problems as a whole, instead
of fixing them one by one. Joint details lists a joint's problems in
**Problems (n)**, closed until you open it, grouped by kind with their
counts (clashes of steel into steel, of a plate, of a bolt's head, nut or
shank; a bolted face off what it bolts onto; an outstanding leg through
the leg it bolts onto; nested angles that do not fit; a cut given that
leaves too little; other), each problem said once. Beside it, **Solve the
clashes…** opens this window.

**How to use it:**

1. In Joint details, pick the joint; beside *Problems (n)* the counts by
   kind.
2. Click **Solve the clashes…**. The window works out the solution on
   copies of the structure (a few seconds on a large tower; "Working out
   the solution…" meanwhile). Nothing is written yet.
3. Read the result: the clashes and other problems **before → after**,
   which way was chosen, **What it changes** (each change at the joint,
   the marked ones in the warning colour), the joint's close-up **before
   and after** (drag to turn both), and on request the members' **usage
   before and after** for the last run's cases.
4. **Apply** writes it as one undo step; **Cancel** or **Escape** closes
   the window, nothing changed.

**The window**, top to bottom:

| Control | What it shows or does |
|---|---|
| (?) | the window's help (nothing written before Apply) |
| **Joint n** | the joint solved; "Working out the solution on copies of the structure…" meanwhile |
| *Clashes a to b, other problems c to d; e member(s) left for a hand detail* | the counts before → after of the way chosen |
| *Chosen: … Worked out in s (measured).* | the way chosen (the table below) and the time; where nothing is better: *No better solution found …* with why |
| **Proposed, not applied** (?) (only when some) | a leg or chord turn its joints ask for: *Turn m by +x° (…): here clashes a to b, …* and at the joints the turned members reach; never applied here ([below](#leg-or-chord-turned-against-its-joints)) |
| **What it changes** (?) | each change at the joint as Joint details reads the file; turns, ends moved sideways and proposals confirmed in the warning colour, members left with why |
| **Before and after:** two close-ups | the joint before and with the solution; drag either to turn both |
| **Usage before and after** (?) › **Work it out** | each member's largest usage over the last run's cases, before and after (the analysis runs twice; the cuts and plates do not enter the members' check); then *n case(s), s (measured); m member(s) change* and a **Member · Before · After** table |
| **▸ Everything tried (n)** | closed; each way with its clashes, other problems and members left, *chosen:* before the one taken, *refused:* with why |
| **Apply** | greyed while working out or when nothing is better (hover says which); writes the solution, one undo step |
| **Cancel**, Escape | nothing changes |

How the ways are weighed and why a way is refused:
[Solve the clashes: one solution of a joint, weighed](../theory/joint-layout.md#solve-the-clashes-one-solution-of-a-joint-weighed).

**What it tries**, each on a copy, in this order:

| Way | What it does |
|---|---|
| The layout of the joint | [Lay out joints](#lay-out-joints) on this joint alone, values given by hand kept |
| … values given by hand replaced | the same, your cuts, shifts, rolls and *onto* replaced by the layout's |
| The layout's proposals here confirmed, then the layout | where the layout proposes pieces in line one part or a leg splice place at this joint, those confirmed first (**marked**: never silent), then the layout (both ways) |
| … ends moved sideways to pass the flange on a plate | where the layout leaves something, the same with an end on a plate moved sideways within the shift limit so that its bolts pass the flange within the longest pull-back (its shift: an eccentricity the analysis takes) |
| Then the fixes of what is left | on the best so far, the fixes of the problems left (the other face, a turn, the gauge or end distance that keeps the code's distances, nesting the other way, lapping instead of nesting), one at a time, each kept only where the joint has fewer problems after it |

The best is the one leaving the **fewest clashes**, then the fewest other
problems, then the fewest members left for a hand detail. A way is
**refused** (said under *Everything tried*) where it:

- pulls back a **leg** or a member **running on through the joint** (one
  part, or a piece in line with another there);
- **turns a leg** (only proposed, below), changes a member's **section** or
  moves its ends;
- leaves more clashes and problems at the **other joints** of the members
  meeting here (a member the layout turns turns at its other end too).

Where nothing tried is better, the window says so and why: each way's
clashes and problems, and what blocks the layout (the reasons it leaves
members for a hand detail).

**What it changes, marked** (in the warning colour): a member **turned**
about its axis (its other end and its axes for the analysis follow), an
end **moved sideways** (an eccentricity the analysis takes — see *What it
changes in the results* above), a proposal of the layout **confirmed**.
Unmarked: where a member's steel stops, what it bolts onto, plates added
or taken away. A member **left** for a hand detail is said with why.

**Good to know:**

- It solves **this joint** (the layout of it alone, not its similar
  joints: [Lay out joints](#lay-out-joints) does those).
- It never changes a member's size, a work point or a leg's turn on its
  own. A leg piece its joints say is turned is only **proposed** (see
  *Leg turned against its joints* below).
- **Undo** takes the whole solution back in one step.

## Solve the clashes at the joints left after the run

(2026-11-26, O44 L30; built, in active development, not approved yet.)
**What it is for:** after a run, the joints it could not lay out whole
get [Solve the clashes](#solve-the-clashes) without you opening each one
— so that what is left for you to check is fewer joints, each with why
([below](#the-joints-left-by-reason)).

**How to use it:**

1. In [Lay out joints](#lay-out-joints), tick **Solve the clashes at the
   joints left after the run** (off by default).
2. Run as usual (the preview). The notes say, for each joint solved, the
   way taken, the clashes, other problems and members left before →
   after, and — marked **MARKED (it turns or moves steel: check it)** —
   every member it turned and every end it moved sideways (an
   eccentricity the analysis takes). The last note counts the joints
   tried, solved, now whole, and the time.
3. **Apply** as usual: one undo step for the run and the pass.

**What it does, and does not do:**

- At each joint the run left not whole it tries what the Solve the
  clashes window tries — but it **never confirms** a proposal (pieces in
  line one part, a leg splice: yours to decide) and never proposes a leg's
  or chord's turn.
- A solution is kept only where the joint is **better on every count**
  (no more clashes, other problems or members left, and fewer of one)
  and **every joint around** (the other joints of its members) has no
  more clashes and problems, joint by joint.
- It changes **no value given by hand** (unless you tick *Replace values
  given by hand*, as for the run), no member's size, no work point, no
  leg's roll, and no roll a weighing of the run set.
- A joint it only fixes (its clashes fewer, the members left still left)
  stays **not whole**: those members are still for a hand detail, with
  the run's reason.
- A run again on the result gives the same file.
- **Time:** slow — measured on real towers, about 20 s per joint left on a
  lightly loaded machine and 80 to 110 s on a busy one; a large tower
  leaves 270 to 340 joints, so the pass takes hours there. Tick it for a
  whole tower when you can wait, or run it in a batch from the command line
  (below).
- **What to expect** (measured on real towers): it clears about half of
  the clashes at the joints it solves (about seven joints in ten), but
  rarely makes a joint whole — most joints are left for reasons a clash
  solution does not touch (a leg off its flange, bolts joining nothing).
  Check those [by reason](#the-joints-left-by-reason).

## The joints left, by reason

(2026-11-26, O44 L30; built, in active development, not approved yet.)
Every member end the layout leaves for a hand detail has its reason; the
reasons are sorted into classes, each with what to look at (the
[theory's table](../theory/joint-layout.md#the-joints-left-by-reason)):
a clash after laying out, what it bolts onto not fitting after, its leg
off the flange, its axis out of the flange's face, its outstanding leg
into the flange, the flange's inner face, its bolts off the flange, its
plate running into another part, more pull-back than the longest, too
short for its bolts, a member left losing a bolt, its bolts joining
nothing, a value given by hand, a form the layout does not make, other.
Since 2026-11-28 (O44 L34) two more classes say why a joint the layout
*wrote* is still not whole: **a plate that nothing holds** (no bolts of
its own onto the member it lies on: the ends on it pass no force into the
joint) and **a clash left** between parts the layout does not lay out
there. See [Joints counted honestly, ends lapped](#joints-counted-honestly-ends-lapped).

From the command line, on a laid-out file (`ohl-structure-layout`, a tool
of its own beside `ohl-structure-export`):

```bash
# Lay every joint out, with Solve the clashes after the run, and write the file.
ohl-structure-layout run tower.ohls --sections libraries/sections --bolts libraries/bolts --solve-left -o tower-laid.ohls
# Every joint left, its classes, and the counts per class.
ohl-structure-layout left tower-laid.ohls
# Only one class, with the layout's words.
ohl-structure-layout left tower-laid.ohls --class leg-off-flange --words
# One row per member end left, for a spreadsheet.
ohl-structure-layout left tower-laid.ohls --csv tower-left.csv
```

`run` plans the joints side by side on every core of the machine;
`--threads N` gives another number (1: one after another). The result is
the same on any number.

`run --take-out-left` takes the earlier layout out at the joints the run
leaves ([below](#the-earlier-layout-at-the-joints-a-run-leaves)); without
it the result says how much of an earlier layout is kept there.
`--pull-back MM` gives the longest pull-back (the window's setting; 300 mm
by default). Both
commands give **the share of joints whole of the joints the layout can lay
out**, the joints with nothing to lay out counted apart
([below](#the-share-of-joints-whole)).

`left` reads only the file's layout record (no run, no libraries), so it
is quick on any laid-out file. A whole tower with `--solve-left` takes as
long as a run and the pass together (see *Time* above): run it in a batch,
then check the joints class by class.

## Joints counted honestly, ends lapped

(2026-11-28, O44 L34; built, in active development, not approved yet.
After an engineering review of the layout's results on real towers and
the decision "Go ahead with recommendations"; the three steps, the third —
[plates that are real](#plates-that-are-real) — on since 2026-11-29. [Theory](../theory/joint-layout.md#the-joint-layout-made-physically-sound-l34).)

**A joint is whole only when its plates are held and nothing clashes.**
After every run each joint the layout wrote is looked at as written. One
with a **plate that nothing holds** — no bolts of its own onto the member
it lies on, no member's end bolts holding it, not between a built-up
member's angles, none of its bolts through a flange — or with a **clash
left** is no longer counted as laid out whole. It is listed with the
joints left, with its reason (*"nothing holds plate G3: … — D1 on it
passes no force into the rest of the joint"*, *"a clash left: … and … run
… mm into each other"*) and what to look at; the run's notes say how many
("honest counts (L34): …"). Nothing of the steel, bolts or plates is
changed by this — only what is counted, so expect **fewer joints whole
than before** on a file with many plates (measured: the theory page).

| Setting | Where | Default | Effect on the results | Time |
|---|---|---|---|---|
| A joint with a plate that nothing holds or a clash left is not whole | `ohl-structure-layout run --whole-as-before` turns it off | on | on eight private towers 2 410 joints whole instead of 4 234 (1 778 of those had a plate that nothing holds, 142 a clash left); the same steel, bolts and plates | about 2 s per tower of about 1 000 joints (the joint details read once more), measured |

**Lap first.** A light bracing or redundant member whose bolts do not land
on the flange it bolts onto is now **lapped** onto it before a plate is
tried: slid along its own line — its steel run past the work point, at
most to the flange's heel (on the inner face to the root fillet), never
past its toe — until its bolts lie on the flange between the root fillet
(the nut clear of it) and the toe's edge distance, about on the usual back
mark. Where every end of that face then lands, the face is bolted
directly: **no plate**. The end is not moved sideways (its line still runs
through the work point: no eccentricity added, nothing new for the
analysis). Each lapped end is said in the run's notes (*"D1: lapped onto
L2's flange (L34, lap first) — its steel run 66 mm past the work point …
bolted directly, no plate"*) and marked in the layout's record; a file
with a lapped end is written at structure file version 32 (a `cut` below
0). Legs are never lapped; an end with a cut given by hand keeps it.

| Setting | Where | Default | Effect on the results | Time |
|---|---|---|---|---|
| Lap a light end onto the flange before a plate | the layout's settings (`lap_first`) | on | on eight private towers 803 ends lapped, 391 plates fewer (8 499 to 8 108), 171 joints more whole (2 410 to 2 581: 183 gained, 12 lost), 423 joints better and 75 worse (those traced and fixed: the theory page) | none (14 219 and 14 193 s of CPU on the eight towers), measured |
| The most bolts of an end that may be lapped | the layout's settings (`lap_bolts_max`) | 2 | 0: no end lapped; a larger value laps heavier ends too (not measured) | — |
| A joint written with its laps weighed against its plan without them | the layout's settings (`lap_weighed`; `ohl-structure-layout run --laps-unweighed` turns it off) | on | on eight private towers 58 joints better and none worse, 54 plates fewer (5 095 to 5 041, 56 of them bent plates), about 60 laps taken back; the joints laid out worse with lap first than in a run without it 94 to 36 | the run 4 % longer (2 774 to 2 887 s of CPU on the eight towers), measured |
| A member's half turn weighed once more where its lapped end is refused after writing | `ohl-structure-layout run --lap-turn-again`; the layout's settings (`lap_turn_again`) | off | on eight private towers none: the turn is weighed and chosen, then taken back by the run (the files the same on and off; not traced yet) | none measurable (2 979 and 2 983 s of CPU on the eight towers) |
| The most a light end's own line may run out of the flange's face and the end still be bolted flat | `ohl-structure-layout run --pull-flat-line DEG`; the layout's settings (`pull_flat_line`) | 5° (off) | at 2°, on eight private towers, run again on files laid out with the pull-in: ends pulled in 512 to 414 (171 already marked stay), joints whole 3 473 to 3 420 (6 gained, 59 lost), 33 joints better and 248 worse, plates 4 999 to 5 072 (bent 479 to 585); as wide as the pull-in (5°): as before | the run 3 % shorter (2 978 to 2 888 s of CPU on the eight towers), measured |
| One bolt through two light one-bolt ends on the two faces of one flange | the layout's settings (`shared_bolt`; `ohl-structure-layout run --no-shared-bolt` turns it off) | on | on eight private towers 51 pairs of ends share a bolt, 42 plates fewer (5 041 to 4 999), 8 more joints whole (3 465 to 3 473), 50 joints better and none worse; each shift said in the notes (NOT ON THE SAFE SIDE at level 3 without the estimated eccentricities) | about 3 % more (2 886 to 2 983 s of CPU on the eight towers, measured) |

**A lap is kept only where the joint is no worse with it** (since
2026-11-29). A lap takes one end off a plate — but the other ends of
the joint may have shared that plate, and the checks after writing may
refuse the lap. So after writing, the run weighs each joint that has a
lapped end against its plan without the lap first: laid out with fewer
ends, or with as many on more plates, the joint is laid out again
without it, and — should that lay out less still — with its laps again,
the better of the two kept. Nothing to set; the run's result simply has
fewer laps that cost a plate elsewhere.

Not built yet of the review's ten recommendations (roadmap O44 L34):
clipped corners and one basis for the minimum distances. (One bolt
through two light ends and the flange between them is built since
2026-11-29, [below](#one-bolt-through-two-light-ends); the bent plates'
rule since 2026-11-30, with [the plate thickness by the
checks](#plate-thickness-by-the-checks).)

![Joint details on an invented joint as the layout left it before L34: a light one-bolt diagonal D1 arriving over the heel of a leg's flange, on a plate G1 that nothing holds — the panel says the joint needs a hand detail because nothing holds the plate](../images/structure-tools/lap-first-before.png)

![The same joint after Lay out joint with lap first: D1's steel run past the work point across the flange, its bolt through the flange between the root fillet and the toe's edge distance, no plate; one undo step, no clash](../images/structure-tools/lap-first-after.png)


### The share of joints whole

(2026-11-29, O44 L34, decision 28; built, in active development, not
approved yet.) The preview of Lay out joints, **Review the joints left**
and `ohl-structure-layout` give the joints laid out whole as a share **of
the joints the layout can lay out**: those whole and those left for a
person to check. A joint with **nothing to lay out** — every member runs
on through it, none bolts there, or only members the layout does not lay
out (built-up members ending there: such an end is said with the gap
between its two angles, *"no single angle (two angles back to back, 2.9 mm
apart: a gusset in that gap would be thinner than the practice's least
plate thickness, 6 mm — its end is not laid out, by hand)"*, since
2026-12-03; look at the section's gap first — on imported sections it is
fitted to the section's properties and is often not a gusset's thickness
— [theory](../theory/joint-layout.md#built-up-members-arriving-counted-before-the-form-decision-31-second-part-open-question-44))
— is counted apart and said, neither
whole nor left: *"312 of the 400 joint(s) the layout can lay out laid out
whole (78.0 %), 88 left for a person to check; 25 more with nothing to lay
out, counted apart"*. A count only: nothing of the layout changes, and a
joint counted apart is still in the review's list (its group *no reason
recorded*) — it may well need a detail by hand.

Since 2026-12-21 the window, Review the joints left and Joints to detail
count by [one rule](#the-list-of-joints), stricter than the run's own
count: a joint is whole only when every member end there has its joint
detail, so a **foot** (the leg's end on the foundation, its base by hand)
is never whole and is counted apart. `ohl-structure-layout` and the
measured counts on this page still give the run's own count, in which a
foot the run laid out is whole.

Since 2026-12-10 (question 74 (b)) a run says what is at the joints it
counts apart, in brackets after the count: *"(119 node(s) inside one part
(nothing to join), 85 crossing(s) of members running through with no
bolt in the file, 24 with an end bolting onto nothing there, 110 with
only members the layout does not lay out)"*. A node inside one part needs
nothing; a crossing has no bolt in the file between its members (the
analysis joins them there: give one by hand, or see the crossing bolt in
the roadmap's question 74 (a)); an end onto nothing is the model's
question. `ohl-structure-layout left` reads the file alone and gives the
count without the kinds
([theory](../theory/joint-layout.md#the-share-of-joints-whole-decision-28)).

### The earlier layout at the joints a run leaves

(2026-11-29, O44 L34, decision 16; built, in active development, not
approved yet. [Theory](../theory/joint-layout.md#the-earlier-layout-at-the-joints-a-run-leaves-decision-16).)

![Lay out joints on an invented joint laid out before and now left by the run (with a longest pull-back of 10 mm the diagonal's six bolts no longer fit): under the counts the preview says that one joint this run leaves was laid out by an earlier run — one plate and its values at one member end, kept — and lists it: N2: plate G1; the end of D1](../images/structure-tools/tool-lay-out-joints-earlier-kept.png)

**What it is for:** a run writes the joints it lays out and leaves every
other joint exactly as it was. On a file laid out before — by an older
version, or with other settings — a joint the run now leaves so keeps
what the **earlier** run made there: plates today's rules would not lay
out (not held, too thin, too long), still drawn, counted and checked.
The window shows them, and takes them out when you ask.

**How to use it:**

1. Open **Design › Lay out joints…** and let the preview run. Where the
   run leaves joints an earlier run laid out, a line under the counts
   says how many, with how many plates and member ends, and a list (it
   scrolls) names each joint with its plates and members: *"N7: plates G3,
   G4; the ends of D1, D2"*.
2. By default they are **kept**: Apply changes nothing at those joints.
3. To take them out, tick **Take the earlier layout out at the joints
   this run leaves**. The line turns to the warning colour and says
   *taken out when you apply*; nothing is worked out again.
4. **Apply**: the run's layout and the take-out are one undo step. The
   message says how many plates and ends went.

![The same window with the tick set: the line in the warning colour, "taken out when you apply (values given by hand stay; the same undo step)", Apply enabled though the run lays out no joint](../images/structure-tools/tool-lay-out-joints-earlier-out.png)

| Setting | Where | Default | Effect on the results | Time |
|---|---|---|---|---|
| The earlier layout taken out at the joints the run leaves | Lay out joints' tick; `ohl-structure-layout run --take-out-left`; the layout's settings (`take_out_left`) | off | on eight private towers laid out before and run again: 579 joints the run leaves had an earlier layout — 999 plates and the layout's values at 1 052 member ends; off, the files of before byte for byte; on, those plates and values gone, the joints whole and the ends laid out at the joints written the same | the run's time the same within the measurement (three towers: 1 461 s against 1 517 s of CPU, the clashes counted once more) |

**Good to know:**

- **What goes**: the plates (and splices) the earlier run made at those
  joints and the values it set at their member ends — cut, shift, what
  the end bolts onto, its provisional bolts. **What stays**: every value
  given by hand (a cut you typed, a plate you made, a splice you changed),
  the members' rolls (a roll is the whole member's), and the joint's place
  in the list of joints left, with why. The joint is then as never laid
  out: its members drawn to the work point.
- **Never unasked**: the tick is off each time the window opens; from the
  command line `--take-out-left` must be given. Without it the run's notes
  and the result line say how much of an earlier layout is kept.
- **The clashes** at the joints asked are counted again on the file as it
  is after the take-out (members drawn to the work point run into each
  other: the count can rise at those joints — they need a hand detail
  either way).
- **Undo**: one step takes back the run and the take-out together.

### One bolt through two light ends

Built 2026-11-29, in active development, not approved yet
([theory](../theory/joint-layout.md#one-bolt-through-two-light-ends-and-the-flange-decision-2)).

Where two light ends — not legs, **one bolt each, the same bolt** — lie on
the **two faces of one flange** and the second cannot be lapped because
its nut would sit in the first, *Lay out joints* gives them **one bolt
through both and the flange** instead of putting the second onto a plate:

1. Both ends are placed anew with one common bolt on the flange's band;
   each end's line is moved sideways to it (its *shift*, at most the shift
   limit) and the end slid along itself. The common point is the one that
   makes the larger of the two shifts least.
2. The run's notes say it for both ends, with each shift and what it
   means: the shift is an eccentricity the analysis takes at level 4 and
   at level 3 with *Estimated eccentricities* on; at level 3 without, the
   note says **NOT ON THE SAFE SIDE** with what is left out, why that can
   be unsafe and what makes it safe.
3. In *Joint details* the bolt is drawn once, through the three plies; the
   end's bolt panel says *Shares this bolt with …*; the bill of material
   counts one bolt with the longer grip. Each end keeps its own check (its
   own force, one shear plane); the flange's bearing at the hole is
   checked under both forces together (the joint checks' bolts onto that
   member).
4. Ends whose bolts differ are **not** given one bolt — a member's own
   bolt is never changed; the note says so with both sizes. Give both
   ends the same bolt and run again to share it.
5. Two ends on the **same** face are not stacked on one bolt unless the
   detailing practice allows it (below); where every end of such a face
   is a light one-bolt end, the run tries one of them on the flange's
   other face (half a turn of its member, kept only where its joints are
   laid out no worse) and the two may then share.

**Two light ends stacked on one face** (a detailing practice's option,
off by default; in active development, not approved yet).

1. Open **Design ▸ Detailing practice…** and tick *Two light ends stacked
   on one face* (`faces.stack_light_ends` in a practice file or a code
   plugin's answer). The structure file is then written at version 35.
2. Run **Lay out joints**. Where a light one-bolt end cannot be bolted
   directly because another light one-bolt end of the same face is in
   its way, one of the two is laid flat on the flange and the other **on
   that end's leg**, both on **one bolt through the two legs and the
   flange** — no plate, no joggle. Only ends with the same bolt are
   stacked (a member's own bolt is never changed; the note says so).
3. Read the notes of both ends: each line's sideways shift, and for the
   upper end its offset out of the flange's face — the lower leg's
   thickness — marked NOT ON THE SAFE SIDE with what is left out, why
   that can be unsafe and what makes it safe.
4. The joint details draw the upper end on the lower leg and one bolt;
   the joint's table names the lower end in the upper end's *Onto* cell
   (*L2, on H1*: bolted onto L2, on the leg of H1; hover it for the
   words), and the bolts' panel says *Stacked on the leg of …* / *Under
   the leg of …*. The joint checks check the bolt's plane next to the flange and
   the flange's hole under the sum of both forces' sizes.

The upper end's leg must lie on the flat of the lower leg, clear of its
outstanding leg and root fillet. Two small angles of the same size never
fit that way about one bolt; a small end on a much wider one does.
Measured on eight private towers: with the option on no pair is stacked on any of the eight towers (6 852 joints, 9 794 one-bolt ends) — the written files are those without it byte for byte: joints whole 3 392, plates 4 966, ends laid out 12 710, no joint better or worse, the run's time the same (3 227 and 3 158 s of CPU, within the noise); on invented joints a 45 × 5 end stacks on a 100 × 10 end, two 45 × 5 ends do not.

![Joint details on an invented joint laid out without the option, seen from the side the bolts' heads are on: the light diagonal D1 and the wide light horizontal H1 on one plate G1 on a leg's flange, each with its own bolt](../images/structure-tools/stack-before.png)

![The same joint laid out with the practice's option, from the same side: H1 flat on the flange, D1 on H1's leg, the head of the one bolt on D1's leg — through D1's leg, H1's leg and the flange — and no plate; the table's Onto cell of D1 says "L2, on H1"](../images/structure-tools/stack-after.png)

The file is written at structure file version 33 where an end shares its
bolt (each end's `shares_bolt` names the other; you may give it by hand
in the file). Move one of the two ends by hand afterwards and the mark no
longer holds: the end's notes say *not taken as one bolt* with why, and
both bolts are drawn again — run the layout again, or take the mark out.

![Joint details on an invented joint laid out without the shared bolt, seen from below the horizontal: the light horizontal H1 on a plate G1 held by two bolts on the outer face of a leg's flange, the diagonal D1 behind the flange with its own bolt — H1 could not be bolted directly because its nut would sit in D1](../images/structure-tools/shared-bolt-before.png)

![The same joint after Lay out joint, from the same side: H1 bolted directly onto the flange, one bolt through H1's leg, the flange and D1's leg behind it — no plate](../images/structure-tools/shared-bolt-after.png)

### A lapped end edited by hand

A lapped end's steel stops *past* the work point: its **Where the steel
stops** in the joint's connections table is below 0 (for example
−66 mm). Type another value there, or drag the end with **Member end** in
the joint's face view: the end moves from where it lies and stops at the
heel of the flange it is lapped onto (on the inner face: at the root
fillet; for an end leaving over the heel: at the toe) — it does not jump
back to the work point. In the member's own view the drag stops at the
work point (that view shows the member from work point to work point).
A value below 0 writes the file at structure file version 32.

### Plates that are real

(On by default since 2026-11-29, measured on eight private towers;
[theory](../theory/joint-layout.md#plates-that-are-real-step-3).) The
layout no longer makes a plate that nothing holds, and gives the plates
it makes what a detailer gives a gusset:

- **Holding bolts**: a plate gets as many bolts of its own onto the
  member it lies on as its members have **on the larger side** of that
  member's line (two diagonals on one side, a K: both; at least two). The
  plate is grown along the member where they do not fit inside it. A
  plate that cannot get them is **not made**: its ends are left for a
  hand detail, each with why (*"… the plate it would go onto would be
  held by nothing (4 holding bolts asked …)"*).
- **At least 6 mm thick** (the detailing practice's least plate
  thickness; a plate between a built-up member's angles is as thick as
  the gap — a gap under 6 mm gets no plate).
- **Not too long for its thickness**: the first bolt of an end on a plate
  lies at most about 29 plate thicknesses from the work point (173 mm on
  a 6 mm plate). Since 2026-11-29 a plate that would be too long takes
  the **thinnest thickness of the stock list that reaches** — the
  detailing practice's list of plate thicknesses, or, where it lists
  none, the program's series 6, 8, 10, 12, 15, 20 mm —, said per plate
  in the joint's notes (*"… is 10 mm thick … — raised to keep D1's first
  bolt, 212 mm from the work point, within 29 plate thicknesses …"*) and
  counted with the plates thicker than their legs (NOT ON THE SAFE SIDE:
  their members sit farther out of the flange). Beyond the thickest
  listed, the end is left for a hand detail, said.
- **No welded plates** unless the [detailing practice](detailing-practice.md)
  allows welding.

Expect **fewer ends laid out and fewer plates** than before on a tower
with many plates, and **more joints whole**: what is no longer laid out
stood on plates that were held by nothing, thinner than a gusset should
be, or far out on a thin plate. Run again on a file laid out before, a
joint the layout now leaves keeps the old values in the file and is
listed with the joints left, with its reasons.

The joint's close-up draws a plate's own holding bolts (since
2026-11-29): head, shank and nut along the member the plate lies on,
red where one runs into a part it does not bolt to.

![An invented K joint laid out as before the plates' rules: the plate G1 on the leg carries a three-bolt and a two-bolt diagonal and is held by three bolts of its own along the leg](../images/structure-tools/plates-real-before.png)

![The same joint after Lay out joint: the plate held by five bolts of its own — as many as its members' bolts on the larger side](../images/structure-tools/plates-real-after.png)

| Setting | Where | Default | Effect on the results | Time |
|---|---|---|---|---|
| A plate on a built-up member's angle held by its own bolts (decision 31, first part) | `ohl-structure-layout run --no-built-up-holds` turns it off; the layout's settings (`built_up_holds`) | on | on eight private towers: joints whole 3 392 → 3 432 (64 gained, 24 lost); 224 joints better, 68 worse; ends 12 710 → 12 932 on 4 966 → 5 124 plates; clashes left 182 → 202; the ends left at built-up members 485 → 263 | none measured (3 296 → 3 237 s of processor time on the eight towers, within the scatter between two runs) |
| A plate on a built-up member's angle weighed by the run (decision 31): a joint written worse with it than its plan without it is planned again without it, and the members' turns are chosen on plans without it | `ohl-structure-layout run --built-up-unweighed` turns it off; the layout's settings (`built_up_weighed`) | on | on eight private towers, against the rule weighed in the plan only: joints whole 3 432 → 3 455 (23 gained, none lost); 69 joints better (more ends at 41, as many ends on fewer plates at 28) and 33 worse (fewer ends at 22, as many on more plates at 11); ends laid out 12 932 → 12 963, plates 5 124 → 5 112, clashes left after writing 202 → 210 (at 81 → 89 joints); the run's processor time 3 375 → 3 322 s (within the scatter between two runs). Against the step before the rule: joints whole 3 392 → 3 455 (64 gained, 1 lost, where it was 64 gained and 24 lost), 205 joints better and 5 worse (it was 224 and 68), ends laid out 12 710 → 12 963. | none measured (within the scatter between two runs) |
| A steep bracing is no leg of the joint for the plates' holding bolts (open question 43): at a joint none of the tower's legs reaches, the plate a hanger or post lies on gets bolts of its own like any other plate — before it was planned without, found held by nothing as written, and its ends were taken back | `ohl-structure-layout run --hold-steep-as-legs` turns it off; the layout's settings (`hold_class_legs`) | on | on eight private towers: joints whole 3 455 → 3 790 (335 gained, none lost); 530 joints better, 28 worse; ends 12 963 → 13 633 on 5 112 → 5 522 plates; the ends taken back for a plate held by nothing as written 311 → 0; clashes left 210 → 257 | none measured (3 353 → 3 302 s of processor time on the eight towers, within the scatter) |
| An end left a few degrees off its flange says which rule kept it from being bolted flat, pulled in: *"… (not bolted flat, pulled in, though at most 5° off: its own line runs 2.6° out of the flange's face, more than the 2.0° an end's line may (the detailing practice's `limits.pull_in_line_deg`))"*, or its bolts being more than two, or another end bolting onto it — so a person sees at once whether the practice's value stands in the way | the layout's settings (`pull_refused_said`) | on | words only, the files written are the same; on eight private towers 344 of the 636 ends at most 5° off left name the line's limit, 117 another end bolting onto them, 22 their bolts | none |
| An end is in line with the member it would bolt onto (a splice, one part — left alone) within this angle; farther off it bolts onto that member | `ohl-structure-layout run --end-in-line DEG`; the layout's settings (`end_in_line`) | 10° (20° gives the run of before) | on eight private towers: joints whole 3 790 → 3 829 (48 gained, 9 lost — at 6 of them an end that nothing joined is now said); 128 joints better, 23 worse; ends 13 633 → 13 748 on 5 522 → 5 557 plates; the joints whose only cause is bolts joining nothing 116 → 68; clashes left 257 → 245 | none measured (3 248 → 2 937 s of processor time on the eight towers, within the scatter) |
| Bent plates and plates' holding bolts placed clear of the joint's steel in the plan (open question 47): a bent plate, its holding bolts and a flat plate's holding bolts keep clear of the members the plan does not move; a bent plate's ends are pulled back until it is clear | `ohl-structure-layout run --no-solids-clear` turns it off; the layout's settings (`solids_clear`) | on | on eight private towers: joints whole 3 829 → 3 883 (54 gained, none lost); 125 joints better, 41 worse (none of them whole before); ends 13 748 → 13 830 on 5 557 → 5 647 plates; the joints whose only cause is a clash after writing 171 → 111 | faster: 3 057 → 2 676 s of processor time on the eight towers (12 % less) |
| A plate that cannot get its holding bolts says which test refuses them (the plate's outline, the holes, the members' legs, a seam, the steel over or behind the flange…), for the plate as planned or, where it was grown along the member, for the grown plate | always (words only) | — | the files the same byte for byte but for the words; the run's processor time on eight private towers 2 773 → 2 800 s |
| A plate is kept clear of a member lapping the one it lies on (a leg's other piece nested in it or lapped onto it; question 54): it goes on the other face or stops short, or its end is left for a hand detail naming that member. The clash check after writing tests a plate against such a member either way (it did not before 2026-12-04) | `ohl-structure-layout run --no-lapped-clear` plans as before; the layout's settings (`lapped_clear`) | on | measured on eight private towers: 16 plates lay in a lapped piece at 10 joints, none of them counted whole; joints whole 4 053 → 4 053 (none gained, none lost); 9 joints better and 14 worse, none of them whole (13 with fewer ends, 1 with as many ends on more plates); joints written 5 778 → 5 785; ends laid out 14 244 → 14 235; plates 5 908 → 5 912 (bent 751 → 749, with bolts of their own 5 223 → 5 228); clashes left after writing 290 at 124 joints, as before; the run's processor time 3 177 → 3 293 s (3 216 s with the check's correction alone): within the scatter of runs beside other work |
| A member given as pieces that are one part through a joint is turned as a whole — all its pieces by one angle — as a last round after the run without these turns, kept only where no joint of its pieces is then written with fewer ends, more clashes left or no longer whole; the notes say "one part, turned together by …", how many parts were turned and joints planned again, or why not (questions 51 and 56, in active development) | `ohl-structure-layout run --one-part-together` turns it on; the layout's settings (`one_part_together`) | off | measured on eight private towers, on against off: joints whole 4 093 → 4 114 (21 gained, none lost); 82 joints better and 20 worse (as many ends on more plates); joints written 5 876 → 5 895; ends laid out 14 361 → 14 451; plates 6 080 → 6 139; clashes left after writing 335 at 145 joints, the same; the run's processor time 3 336 → 4 988 s (50 % more). Off by default: half as much run time again |
| With the setting above, each candidate part's turn is found first (nothing written) and only the joints of the parts that would be turned are laid out again; the notes say how many of the candidate parts were found (question 62, in active development) | `ohl-structure-layout run --one-part-together --parts-turn-first`; the layout's settings (`parts_turn_first`) | off | measured on eight private towers with the setting above, against the defaults: joints whole 4 093 → 4 114 (21 gained, none lost; the same joints as without it) | 20 % more processor time than the defaults (50 % without it) |
| A member given as pieces that are one part through a joint (one piece of steel) is not turned at one piece alone: where a turn would have laid a piece flat, a note says "one part with … through …: not turned alone" and the end is laid out by a plate or left for a hand detail | `ohl-structure-layout run --no-one-part-kept` gives the run before; the layout's settings (`one_part_kept`) | on | measured on eight private towers: joints whole 3 930 → 3 897 (6 gained, 39 lost); 122 joints better and 150 worse; joints written 5 608 → 5 595; ends laid out 13 980 → 13 853; plates 5 795 → 5 631 (bent 779 → 739, with bolts of their own 5 198 → 5 084); clashes left after writing 320 at 126 joints → 268 at 111; the run's processor time 2 800 → 2 471 s. Fewer joints counted whole, honestly: before, 120 members were written as one piece with two rolls and 96 of their joints counted whole |
| A plate grown along the member for its holding bolts may be wider than the plate as planned (past the heel on an outer face, past the toe); a plate stopping short of the work point is grown too | `ohl-structure-layout run --hold-grown-wide --short-grown` turns them on; the layout's settings (`hold_grown_wide`, `short_grown`) | off | measured together on eight private towers: joints whole 3 930 → 3 889 (60 gained, 101 lost); 358 joints better and 323 worse; joints written 5 608 → 5 649; ends laid out 13 980 → 14 197; plates 5 795 → 6 144 (with bolts of their own 5 198 → 5 580); the ends left because their plate cannot get its holding bolts 577 → 373; clashes left after writing 320 at 126 joints → 308 at 122; the run's processor time 2 773 → 3 150 s. More ends, fewer joints whole: off until two plates on one stretch of a member and the pieces of one part turned differently are settled |
| A plate grown by the two settings above grows along the member only as far as the outline its holding bolts could be drawn with stays clear of the joint's members and the plates laid out before it, towards the side that is clear; neither side: not grown by them (question 41 (b), first step) | `ohl-structure-layout run --hold-grown-wide --short-grown --grown-clear`; the layout's settings (`grown_clear`) | off | on eight private towers with the two settings, against the defaults: joints whole 4 093 → 4 041 (41 gained, 93 lost; the two settings alone 4 080: 49 gained, 62 lost); 410 joints better and 274 worse; joints written 5 876 → 5 940; ends laid out 14 361 → 14 613; plates 6 080 → 6 313; clashes left after writing 335 at 145 joints → 395 at 169. Fewer joints whole than with the two settings alone: off. The two settings lose their joints in the turns the run then takes (60 of 62), not where a plate grows ([theory](../theory/joint-layout.md#a-grown-plate-kept-to-the-side-that-is-clear-question-41-b-first-step)) | 4 050 → 4 203 s (4 %, the two runs side by side) |
| With the two settings above, the members' turns (half turns, quarter turns, other faces) are chosen on plans without the grown plates, and the plans written are made with them afterwards (question 41 (b), second step) | `ohl-structure-layout run --hold-grown-wide --short-grown --turns-with-growth` weighs them with the growth, as before; the layout's settings (`turns_without_growth`) | on (acts only with the two settings, off by default) | on eight private towers with the two settings, against the defaults: joints whole 4 093 → 4 120 (29 gained, 2 lost; as before 49 gained, 62 lost); 277 joints better and 43 worse; ends laid out 14 361 → 14 654; plates 6 080 → 6 268; clashes left after writing 335 at 145 joints → 397 at 167 | 7.5 % more processor time than the defaults with the two settings (8.3 % as before) |
| With the two settings above, a joint written with a grown plate that lays out fewer ends than its plan without the growth, or as many on more plates, is planned again without the growth, and with it again where that lays out less (question 64) | `ohl-structure-layout run --hold-grown-wide --short-grown --grown-unweighed` weighs the growth in the plan only, as before; the layout's settings (`grown_weighed`) | on (acts only with the two settings, off by default) | on eight private towers with the two settings, against the defaults: joints whole 4 122 → 4 149 (29 gained, 2 lost, as without the guard); 286 joints better and 35 worse (without the guard 285 and 51); ends laid out 14 524 → 14 832; plates 6 377 → 6 561; clashes left after writing 351 at 153 joints → 413 at 175 ([theory](../theory/joint-layout.md#the-guard-for-the-growth-question-64)) | 19.6 % more processor time than the defaults with the two settings (9.0 % without the guard) |
| Two plates on the two faces of one flange share one row of holding bolts: a plate that needs bolts of its own takes the bolts of the plate on the flange's other face where they fit (one row through plate, flange and plate, drawn and counted once; each plate's plane checked with its own force, the flange's bearing with both), said in the notes | `ohl-structure-layout run --no-hold-shared` turns it off; the layout's settings (`hold_shared`) | on | Measured on the eight private towers (6 852 joints, one-case load tables) against the step before: joints whole 3 897 → 3 927 (30 gained, none lost; 61.7 % of the 6 365 joints the layout can lay out, 61.2 % before); 35 joints better and 3 worse (none of the 3 whole before); joints written 5 595 as before; ends laid out 13 857 → 13 889; plates 5 634 → 5 711 (bent 739 → 766, with bolts of their own 5 087 → 5 137); 36 pairs of plates are written on one row (34 rows of two bolts, 2 of four); a clash after writing the only cause at 109 → 85 joints (a cause at 188 → 189), a plate that cannot get its holding bolts the only cause at 82 joints as before (a cause at 288 → 285); clashes left after writing 272 at 115 joints as before; the run's processor time 2 474 → 2 530 s (2.3 % more). The structure checks of the eight towers (ASCE 10-97, one case each): on the layout of the step before every row is the same (eight of eight towers, compared row by row: no check changed where no row is shared); on the new layout 34 bearing rows say that two plates share their holding bolts; the checks' processor time 11.9 s before and after |
| Where the second plate of such a pair asks more bolts than the first plate's row has and finds no row of its own, the joint is planned once more with the first plate's row made as long as the second needs ("as many as the larger of the two asks"); kept only where more member ends are laid out and no more members are left for a hand detail | `ohl-structure-layout run --no-hold-shared-more` gives the run before; the layout's settings (`hold_shared_more`) | on | On the eight private towers, against the step before: joints whole 3 927 as before (none gained, none lost); three joints better (as many member ends or more on fewer plates), none worse; member ends laid out 13 890 → 13 891; plates 5 710 → 5 705; clashes left 272 at 115 joints as before; the layout run's processor time 3 130 → 3 100 s (both with other work on the machine): no cost beyond the scatter. **No pair of plates more shares a row.** Traced on one tower: in about two thirds of the plans made again the first plate's row comes as long as asked (2 → 4 bolts), but the second plate is one stopping short of the work point, shorter along the member than that row, and such a plate is not grown for holding bolts (`short_grown`, off by default: question 41 (b)); in most of the others the first plate finds no place for the longer row (8 or 9 bolts asked) and the first plan stands. Tried and not kept: a short plate grown along the member for the other face's row only — six joints with as many ends on fewer plates, none whole, no pair more written, the effect not traced to the row itself. |
| The gusset between a built-up member's angles at the practice's thickness (question 44, first form): a plate between two angles back to back as thick as the practice's plate for the member's legs, the angles drawn that far apart at the joint and said; a built-up member ending across such a gap laid out astride the gusset | `ohl-structure-layout run --no-gusset-practice` gives the run before; the layout's settings (`gusset_practice`) | on | on eight private towers: joints whole 3 927 → 4 053 (126 gained, none lost; 63.7 % of the 6 365 joints the layout can lay out, 61.7 % before); 223 joints better and 17 worse (as many ends on more plates at 14, fewer ends at 3; none of the 17 was whole; at 12 of them a member of the joint is turned otherwise by the run's weighing — a neighbour's effect); joints written 5 595 → 5 778; ends laid out 13 891 → 14 244; plates 5 705 → 5 908 (bent 763 → 751, with bolts of their own 5 134 → 5 223); 26 built-up ends astride a gusset at 22 joints | none measured (3 236 → 3 126 s, within the scatter between two runs) |
| A plate's outline is notched round a member of the joint that stands in its thickness (a face diagonal passing a horizontal's level leg), where no straight cut clears it: never under an end's own leg, the notch said in the notes | `ohl-structure-layout run --notch-plates` turns it on; the layout's settings (`notch_plates`) | off | Measured on the eight private towers (6 852 joints, one-case load tables) against the step before: with the notch on, joints whole 3 897 → 3 893 (none gained, 4 lost); 35 joints better and 8 worse; ends laid out 13 853 → 13 877; plates 5 630 → 5 629; the ends left because their plate would run into a part 415 → 314 (the only cause at 51 → 32 joints, a cause at 256 → 219), those left because their plate cannot get its holding bolts 586 → 683 (the only cause at 82 → 105 joints, a cause at 288 → 324); clashes left after writing 268 → 272; the run's processor time 2 508 → 2 473 s. A notched plate clears its member but mostly cannot then get its holding bolts: the member standing in it takes their place on the flange. Measured again on 2026-12-04 on top of the shared row of holding bolts: alone, no joint gained and 4 lost of 3 927 (31 better, 8 worse), no cost in time; with question 41 (b)'s two rules 71 gained and 85 lost at +27 % processor time — it stays off. |
| A plate bent round an angle of a built-up member: an end on the inner face of the leg of one angle of two angles back to back, running towards that angle's other leg, goes onto a plate bent round that leg, its flat held by bolts through that one angle (`[plate.leg_bolts]` `angle`, file version 36) | `ohl-structure-layout run --no-bent-built-up` gives the run before; the layout's settings (`bent_built_up`) | on | on eight private towers: joints whole 4 077 → 4 087 (10 gained, none lost); 14 joints better and 8 worse; joints written 5 831 → 5 843; ends laid out 14 323 → 14 347; plates 5 990 → 6 043 (bent 749 → 780, with bolts of their own 5 304 → 5 326; 31 plates' bolts naming an angle); clashes left after writing 282 at 116 joints → 292 at 118 | none: 3 972 → 3 960 s of processor time on the eight towers on a quiet machine (2026-12-05, the two runs side by side; 4 730 → 5 171 s measured first beside other work) |
| A built-up end astride a gusset on a flange's face (question 44, second form): two angles back to back ending with their backs parallel to a flange of what they bolt onto go astride a plate on that flange's outer face held by its own bolts, pulled back past the flange's toe | `ohl-structure-layout run --no-astride-face` gives the run before; the layout's settings (`astride_face`) | on | on eight private towers: joints whole 4 087 → 4 095 (8 gained, none lost); 83 joints better and 2 worse; joints written 5 843 → 5 898; ends laid out 14 347 → 14 438; plates 6 043 → 6 111 (with bolts of their own 5 313 → 5 387); clashes left after writing 292 at 118 joints → 338 at 150 — the 32 joints more are joints now written with every end laid out where two other parts of the joint, which the run does not lay out, run 4 to 7 mm into each other (not counted whole, as before when they were not written); the run's processor time 3 596 → 3 635 s (1 % more, the two runs side by side tower by tower: within the scatter) | none measured: 3 596 → 3 635 s (1 %, the two runs side by side) |
| A plate bent by an end's few degrees on an angle of a built-up member held by bolts of its own through that angle (question 60): its flat carries no end lying flat on it, only the bent plate; the bolts name the angle the end faces | `ohl-structure-layout run --no-tilted-built-up-holds` gives the run before (such an end left: the plate "would lie on X, which is built up"); the layout's settings (`tilted_built_up_holds`) | on | on eight private towers: joints whole 4 093 → 4 122 (29 gained, none lost); 134 joints better and 8 worse; ends laid out 14 361 → 14 524; plates 6 080 → 6 377 (with bolts of their own 5 374 → 5 500); clashes left after writing 335 at 145 joints → 351 at 153 | 2.6 % more processor time (2 582 → 2 650 s, the two runs side by side) |
| An end whose bolted leg's back faces away from its flange's outer face (at most 20° off, leaving over the toe) tried, where both flanges refuse it, on the same flange's inner face, its back facing the flange; kept in a plan only where it lays out more ends, or as many on fewer plates; each such end said NOT ON THE SAFE SIDE for its framing eccentricity (questions 58 and 65) | `ohl-structure-layout run --no-back-to-inner-face` gives the run before; the layout's settings (`back_to_inner_face`) | on | on eight private towers, with the guard below: joints whole 4 122 → 4 135 (13 gained, none lost); 53 joints better and 6 worse; ends laid out 14 524 → 14 604; 99 ends seated at 79 joints; clashes left after writing the same ([theory](../theory/joint-layout.md#the-seat-on-the-inner-face-traced-and-its-guard-question-65)) | 0.7 % less processor time (2 632 → 2 614 s, the runs side by side) |
| With the setting above, a joint written with a seated end that lays out fewer ends than its plan without the seat, or as many on more plates, is planned again without the seat, and with it again where that lays out less (question 65) | `ohl-structure-layout run --back-in-unweighed` weighs the seat in the plan only; the layout's settings (`back_in_weighed`) | on | on eight private towers, against the setting above without the guard: no joint whole more, 4 joints better, none worse | 1.3 % more processor time than without the guard |
| An end at most 10° off on a flange's inner face, running towards the angle's other leg, its bolted leg holding the direction of what it bolts onto within 1°, onto the plate bent round that leg with its far flat turned by the end's few degrees about the plate's own bend line, the end moved square onto it; tried only where neither flange nor the inner-face seat takes the end; said NOT ON THE SAFE SIDE for the twist left and the move (questions 59 and 66) | `ohl-structure-layout run --no-tilted-over-heel` gives the run before; the layout's settings (`tilted_over_heel`) | on (since 2026-12-09) | on eight private towers, with the three settings below: joints whole 4 135 → 4 188 (53 gained, none lost); 166 joints better and 10 worse; 208 ends on a turned flat ([theory](../theory/joint-layout.md#the-turned-flat-on-by-default-question-68)) | 7.1 to 8.1 % more processor time (two sittings) |
| With the setting above, a joint written with an end on a turned flat that lays out fewer ends than its plan without the turned flat, or as many on more plates, is planned again without it, and with it again where that lays out less; each end on a turned flat read where it is moved to and pulled back until its steel there is clear (question 67) | `ohl-structure-layout run --turned-unweighed` leaves the guard out, `--turned-read-drawn` reads the ends where they are drawn; the layout's settings (`turned_weighed`, `turned_solids`) | on | on eight private towers with the setting above, against the defaults: joints whole 4 135 → 4 183 (53 gained, 5 lost); 184 joints better and 15 worse ([theory](../theory/joint-layout.md#the-runs-guard-for-the-turned-flat-and-the-ends-read-where-they-are-moved-question-67)) | 6.3 % more processor time than the defaults (1.4 % more than without the guard) |
| With the setting above, the most an end may be moved square onto a turned flat; an end needing more is left, with words saying the move and the bound (question 67) | `ohl-structure-layout run --turned-move-max MM`, `--turned-move-by-plate` (also at most the plate's thickness); the layout's settings (`turned_move_max`, `turned_move_by_plate`) | 10 mm; not by the plate | on eight private towers with the setting above, against the defaults: joints whole 4 135 → 4 186 (53 gained, 2 lost), 166 joints better and 12 worse; the smaller of 10 mm and the plate's thickness 4 176 ([theory](../theory/joint-layout.md#the-move-square-onto-the-turned-flat-bounded-question-67)) | 3.3 % more processor time than the defaults (2.9 % less than unbounded) |
| With the setting above, a turn the run keeps for a member with an end on a turned flat at one of its joints, where a joint of it is not whole, weighed by whole joints first: the run made again without such turns, and a turn whose member's joints are then whole more often taken back (its roll as before, said in the run's notes); the others kept as written (question 68) | `ohl-structure-layout run --turned-turns-by-ends` weighs such turns by the ends they lay out only; the layout's settings (`turned_whole_first`) | on | on eight private towers with the setting above, against the defaults: joints whole 4 135 → 4 188 (53 gained, none lost), 166 joints better and 10 worse; 60 turns weighed, 4 taken back ([theory](../theory/joint-layout.md#a-turn-by-a-turned-flat-weighed-by-whole-joints-first-question-68)) | 8.1 % more processor time than the defaults (3.6 % more than without it: the run made once more where such a turn is found) |
| With the turned flat, an end a few degrees off whose leg's back faces away from the flange's outer face, leaving the joint over the heel, read on the inner face's side onto the bent plate whose far flat is turned into its own plane, with that form's bounds; said NOT ON THE SAFE SIDE as every end on a turned flat (question 69) | `ohl-structure-layout run --back-over-heel`; the layout's settings (`back_over_heel`) | off | on eight private towers, against the defaults: joints whole 4 188 → 4 228 (40 gained, none lost), 64 joints better and 15 worse, 67 more ends on a turned flat; kept off until the turned flat's plates meet the checks' edge and end distances (question 70) ([theory](../theory/joint-layout.md#an-end-with-its-back-away-leaving-over-the-heel-onto-the-turned-flat-question-69)) | 5.6 % more processor time than the defaults |
| With the turned flat, its plate's outline round each bolt with the larger of the end's own and the plate's edge and end distances (the code's rules at the plate's thickness), round the bolt where the joint details draw it, and grown by 0.2 mm for what writing takes off — on the safe side (question 70) | `ohl-structure-layout run --no-turned-plate-distances` turns it off; the layout's settings (`turned_plate_distances`) | on | on eight private towers, against it off: joints whole 4 188 → 4 188 (none lost), the structure checks' edge and end distances failing anew in turned flats' plates 78 → 0, no member row changed ([theory](../theory/joint-layout.md#the-turned-flats-plate-keeps-the-checks-distances-question-70)) | 1.9 % more processor time |
| A plate's outline round its own holding bolts with the larger of the member's and the plate's edge and end distances every way (the checks read the plate's end distance along the bolt's force), grown by 0.2 mm for what writing takes off; a plate another plate is welded or bent onto keeps its outline — on the safe side (question 73) | `ohl-structure-layout run --hold-plate-distances`; the layout's settings (`hold_plate_distances`) | off | on eight private towers, against the defaults, the program as built (question 78): joints whole 4 188 → 4 180 (8 lost), the checks' end-distance rows at holding bolts 277 → 275 (the failing plates' outlines grow by the rounding only: question 79), so off ([theory](../theory/joint-layout.md#a-plate-keeps-the-checks-end-distance-round-its-holding-bolts-question-73)) | 0.6 % more processor time |
| A crossing bolt where two members' runs cross at a joint with nothing else to lay out: one bolt of the members' design data through the two legs back to back, a packing where they do not touch (at most 16 mm); written as `[[crossing]]` (structure file version 39); not drawn, clash-tested or checked yet, so such a joint is counted apart, not whole; where the legs overlap as modelled (both lines through the node) said NOT ON THE SAFE SIDE (question 77) | `ohl-structure-layout run --crossing-bolt`, `--crossing-packing-max MM`; the layout's settings (`crossing_bolt`, `crossing_packing_max`) | off | on eight private towers: none of the 74 crossings of two runs bolted (no legs back to back there: question 80); all else the same ([theory](../theory/joint-layout.md#a-crossing-bolt-where-two-runs-cross-question-77)) | the same time |
| A bent plate's flat held by as many bolts as its members have: one row along the angle's other leg, where before it had two and the plate was refused when its members had more | `ohl-structure-layout run --no-bent-holds` turns it off; the layout's settings (`bent_holds`) | on | on eight private towers: joints whole 3 883 → 3 930 (48 gained, 1 lost; 61.7 % of the 6 365 joints the layout can lay out, 61.0 % before); 81 joints better and 4 worse (none of the 4 whole before); joints written 5 588 → 5 608; ends laid out 13 830 → 13 980; plates 5 647 → 5 795 (bent 709 → 779: 3 of the 70 more with three holding bolts, 20 with four, 47 with six); an end on the inner face the only cause at 207 → 151 joints, a cause at 369 → 303 | 3 % more: 2 733 → 2 815 s of processor time on the eight towers |
| A refused turn weighed once more as a sum over the member's joints (decision 30): a member left with its outstanding leg towards the flange is turned where its joints then lay out more member ends in all and no joint that was whole is lost | `ohl-structure-layout run --flange-sum` turns it on; the layout's settings (`flange_sum`) | off | on eight private towers: a turn was kept as a sum at 7 members on 2 of the 8 towers (of the roughly 600 members the weighing left without a turn: with most of them a turn lays out no more ends at all, so the sum has nothing to weigh); joints whole 3 455 → 3 457 (2 gained, none lost); 31 joints better (more ends at 19, as many ends on fewer plates at 12) and 9 worse (fewer ends at 9); ends laid out 12 963 → 12 981 (27 gained, 9 lost), plates 5 112 → 5 120, clashes left after writing 210 at 89 joints as before; the run's processor time 3 322 → 4 156 s (a quarter more: every member left is laid out once more). | whole layouts more where members are weighed so (in the measured sentence) |
| A level end named only onto a horizontal on its own side of the work point (decision 29's plate) | `ohl-structure-layout run --level-side`; the layout's settings (`level_side`) | off | no joint whole more; 3 joints better, 2 worse (eight private towers, 6 852 joints) | none measured |
| The ends on a plate pulled back until the plate under them is clear of a face diagonal or the leg (decision 29's plate) | `ohl-structure-layout run --plate-back level` (a horizontal plan's plates) or `all` (every flat plate); the layout's settings (`plate_back`) | off | level plates: no joint whole more, 9 joints better, 3 worse; every flat plate: 2 joints whole more of 6 852, 28 better, 9 worse, 8 clashes more left after writing | none measured |
| A plan's level end onto a horizontal a few degrees out of its plane (decision 29, first part) | `ohl-structure-layout run --level-near DEG` (2 or less: off); the layout's settings (`level_near`) | off | with 10°: joints whole 3 392 → 3 392; 44 joints better, 38 worse; ends 12 710 → 12 715 on 4 966 → 4 996 plates; clashes left 182 → 190 (eight private towers) | none measured (within the noise of the runs) |
| Plate thickness by the checks (with load cases) | Lay out joints' tick; `ohl-structure-layout run --no-thickness-by-checks` turns it off | on | without load cases: none (a note); with load cases, on eight private towers with one case each: 458 ends on a plate made thicker (to 8, 10, 12, 15 or 20 mm), 19 ends refused a bent plate, 160 of 2 285 plates still failing as written, said; joints whole 3 420 to 3 392, plates 5 072 to 4 966; the plate buckling rows failing at a tenth of bolt capacity 117 to 66, the bends 272 to 196 | with load cases the run's CPU 44 % more (3 161 to 4 546 s on the eight towers, about 36 s a tower by the clock); without load cases none, measured |
| A plate too long for its thickness raised to the stock thickness that reaches | the detailing practice's plate thicknesses (**Design › Detailing practice…**); without a list the program's series (the layout's settings, `plate_stock`; empty: no plate raised) | on, 6 / 8 / 10 / 12 / 15 / 20 mm | on eight private towers about 1 000 plates raised to 8, 10 or 12 mm, ends laid out 11 926 to 12 927, joints whole 3 146 to 3 465 (325 gained, 6 lost), plates 4 605 to 5 095, ends bolted directly 5 877 to 5 570 (a plate with every end of a face now wins over a plan that left one); the plate buckling rows failing at a tenth of bolt capacity 422 to 633 (longer plates) | the run 10 % shorter (3 074 to 2 774 s of CPU on the eight towers), measured |
| The plates' four rules | `ohl-structure-layout run --plates-as-before` turns them off; the least thickness and the welding also in **Design › Detailing practice…** | on (holding bolts as many as the members' bolts on the larger side, a plate without them not made; the first bolt at most 28.9 thicknesses out; 6 mm; no welds) | on eight private towers: no plate that nothing holds (4 055 before), every plate 6 mm or more (6 082 of 8 081 were thinner), joints whole 2 577 to 3 056 (802 gained, 323 lost), ends laid out 15 427 to 11 629, plates 8 081 to 4 845; plates failing the buckling check at a tenth of their members' bolt capacity 1 588 to 410 | the run 15 % shorter (3 347 to 2 852 s of CPU on the eight towers), measured |

### Plate thickness by the checks

(Built 2026-11-30, in active development, not approved yet;
[theory](../theory/joint-layout.md#a-plates-thickness-by-the-checks-where-load-cases-exist-decision-23).)
Lay out joints' tick **Plate thickness by the checks (with load cases)**
is on by default.

- **A structure without load cases**: nothing changes. The layout cannot
  know a plate's forces, so the least thickness and the bound of the
  plate's free length choose its thickness, and the run's notes say that
  the checks did not (*"the plates' thickness not chosen by the checks
  (decision 23): no load case …"*). Check the plates in the results once
  the structure has its loads.
- **A structure with load cases** (its own, or a table given to
  `ohl-structure-layout run --loads`): after the run the joints are
  checked with those forces. A plate whose **plate buckling** or **bend**
  row fails takes the **thinnest thickness of the practice's list whose
  rows pass**, and its joint is laid out again; the plate's note says so
  (*"… is 10 mm … — raised by the checks with the load cases' forces
  (plate buckling 134 % at 6 mm; its rows pass at 10 mm; decision
  23)"*), marked NOT ON THE SAFE SIDE as every plate thicker than its
  legs (its members sit farther out of the flange). A **bent plate no
  listed thickness makes pass is not made**: its end is listed under
  *Needs a hand detail* with the reason; since 2026-12-05 (question 39)
  so is **a flat plate whose plate buckling row fails at the thickest
  listed thickness** — its ends under *Needs a hand detail*, *"no listed
  plate thickness makes its plate buckling row pass: … (lay it out by
  hand)"*. Where a thicker plate's rows are governed by another check,
  the notes name it (*"at 20 mm plate buckling no longer governs its
  rows — end distance in the plate … does, 112 %, failing"*). A bend that passes only at
  yield is kept only where no listed thickness keeps it below yield;
  the notes count them.
- One line of the run's notes sums it up: how many plates had such a
  row, how many ends are on a plate made thicker, how many were refused
  a bent plate, how many rounds, what still fails as written and why,
  and the time it took (measured).
- **Open questions** (roadmap O44 L34, each with its recommendation):
  37, a bend passing only at yield (taken as recommended 2026-11-29: a
  thickness keeping the bend below yield preferred, as above); 38, the
  joints whole the step costs (28 of 3 420 on the eight towers) —
  recommended: keep it on by default, the tick and the flag turn it off;
  39, the plates still failing as written — the decided part built
  2026-12-05 (above); still open: a thicker plate weighed by every
  entry of its rows, not only its plate buckling entry.

### Ends a few degrees off bolted flat

(Since 2026-11-29, measured on eight private towers;
[theory](../theory/joint-layout.md#ends-a-few-degrees-off-their-flange-bolted-flat-decision-5).)
A light end — not a leg, at most two bolts — whose bolted leg lies a few
degrees off the flange it bolts onto (more than 2°, **at most 5°**: the
program's default, a practice value) is no longer put onto a plate folded
by as much: it is **bolted flat, pulled in by its bolts**. The run's
notes say each such end with its angle (*"D1: bolted flat, pulled in by
its bolt(s) onto L2's flange — its leg lies 3.4° off it (its own line
1.2° out of the flange's face, the rest a twist about that line; …"*),
the layout's record keeps the angle, and Joint details, the 3D view and
the clash check show the end **lying flat** where it is bolted (the
end's notes say that it is drawn pulled in; its member's line and its
other end are not changed). Each note says NOT ON THE SAFE SIDE with why:
the stress the pull-in locks into the end is in no check — small for the
twist of a light angle, but an end whose own line runs degrees out of the
face must be bent in over the lap (in practice cranked in the shop). Look
at the ends whose own line is more than a degree or two out; turn the
member, give a bent plate by hand, or set the angle to 0 to get the bent
plate of before. A joint is planned both ways, and the plan without the
pull-in is kept where it lays out more.

**Only a twist is pulled in** (the decision of 2026-11-29; built
in part and **off by default**, in active development). Turned on with
`ohl-structure-layout run --pull-flat-line 2`, an end whose **own line**
runs more than 2° out of the flange's face is not pulled in. It goes onto a plate bent by as much, or is left for a hand
detail, and the joint's notes say why (*"D1: not bolted flat: its own
line runs 2.6° out of the face of L2's flange …"*). Not yet for an end
that a file laid out before already marks as pulled in: it stays so
until the mark is taken out (lay the joint out anew after turning the
member or giving its end by hand).

| Setting | Where | Default | Effect on the results | Time |
|---|---|---|---|---|
| The most a light end's leg may lie off its flange and be bolted flat, pulled in | `ohl-structure-layout run --pull-flat DEG` (0: never); the layout's settings (`pull_flat`, `pull_flat_bolts`) | 5°, ends of at most 2 bolts, not legs | on eight private towers 514 ends bolted flat (251 directly, 263 on a flat plate), bent plates 805 to 598, plates 4 845 to 4 605, joints whole 3 056 to 3 146 (102 gained, 12 lost), 417 joints better and 66 worse (mostly knock-ons of members turned otherwise); at 304 of the 514 the end's own line runs more than 2° out of the face (said per end) | the run 8 % longer (2 852 to 3 074 s of CPU on the eight towers: a joint with such an end is planned both ways), measured |

**Since 2026-11-29 this is on by default**, and the limit is a value of
the detailing practice: **Bolted flat: the end's own line out of the
face, at most** (Design › Detailing practice…; 2° by default, the
program's value, not a code's; 0° to 5°, where 5° is no limit of the
line's own, for a shop that cranks such ends). A run decides every end
anew: an end that a file laid out before marks as pulled in under a
wider limit goes onto its plate when the joint is laid out again. Where
no plate comes instead, the reason is said with the end — most often
that it bolts onto a built-up member (a plate on a built-up member's
angle is not laid out yet).

**One end flat, plates at the other.** A member that no one roll lays
flat at all its ends lies flat at one end; at its other end a twist of a
few degrees is bolted flat and anything else gets a plate bent by as
much (or is left, said). It is turned to its end first bottom up, then
out, where it lies flat at none; where it lies flat at one end it stays
so (turning it to the first end all the same is a setting, off: it
lays out fewer joints whole).

| Setting | Where | Default | Effect on the results | Time |
|---|---|---|---|---|
| The most a light end's own line may run out of the flange's face and the end still be bolted flat (this row replaces the one in the table of the laps above) | the detailing practice (`limits.pull_in_line_deg`); `ohl-structure-layout run --pull-flat-line DEG`; the layout's settings (`pull_flat_line`) | 2° (the flatness) | on eight private towers, against no limit of the line's own (5°): ends pulled in 512 to 215 (none with its line more than 2° out, 270 before), 99 of the ends no longer pulled in on a plate bent by as much and 176 left for a hand detail (about 110 of them bolt onto a built-up member), joints whole 3 473 to 3 420 (6 gained, 59 lost), 33 joints better and 248 worse, plates 4 999 to 5 072 (bent 479 to 585); at 5° the files of before | none measurable (2 978 and 2 888 s of CPU on the eight towers) |
| Two light one-bolt ends on the same face stacked on one bolt | the detailing practice (`faces.stack_light_ends`; the layout's settings `stack_light`) | off | with the option on no pair is stacked on any of the eight towers (6 852 joints, 9 794 one-bolt ends) — the written files are those without it byte for byte: joints whole 3 392, plates 4 966, ends laid out 12 710, no joint better or worse, the run's time the same (3 227 and 3 158 s of CPU, within the noise); on invented joints a 45 × 5 end stacks on a 100 × 10 end, two 45 × 5 ends do not; the upper end's offset out of the face is NOT ON THE SAFE SIDE (said in the notes with its three parts) | none measurable |
| A member's half turn weighed once more where its lapped end is refused after writing (this row replaces the one above) | the layout's settings (`lap_turn_again`; `ohl-structure-layout run --no-lap-turn-again` turns it off) | on | on eight private towers, with the line's limit at 2°: six joints more laid out whole, none worse (without that limit: none — the case does not arise in the layout kept) | none measurable |
| A member lying flat at an end that is not its first bottom up, then out, turned to lie flat at the first | `ohl-structure-layout run --first-end-flat`; the layout's settings (`first_end_flat`) | off | on eight private towers 535 members so turned, joints whole 3 414 → 3 399 (13 gained, 28 lost), joints better / worse 113 / 134 | the run about a quarter longer |

## Leg or chord turned against its joints

(2026-11-21, O44 L11; chords and the ticks 2026-11-22, L13; built, in
active development; **Request:** "sometimes the main legs are rotated along
their axis 5° out of what would be needed for the joints".) **What it is
for:** finding a leg piece — or a chord running on through a joint (an
arm's chord, a body's horizontal or diagonal running on) — that is turned
about its axis against the members bolting onto it, from **the joints
themselves**. A bracing end can lie flat on a flange only when its axis
lies in that flange's plane; the plane through the piece's axis and the
end's says how far the flange is turned from it. Where at least two
members' ends at a piece's joints say the same turn (all the same way,
within 4° of each other) and it is more than the 2° a member bolts flat
within, the piece is flagged with that turn; the pieces in line with it
turned alike are named with it (one leg or chord). For a leg, the tower's
faces through the neighbouring legs (what Orient angles turns a leg to)
are said beside it as a hint only — never flagged on their own.

**Beside it, from the joints' planes** (2026-11-23, O44 L18; built, in
active development): the whole leg or chord in line (its pieces in line,
turned alike — one roll along its length) turned so that the most member
ends bolting onto it lie within 2° of its flanges' planes **at all its
joints**, centred in the turns that keep them so, at most 22.5°
([Orient angles](#orient-angles) does the same, automatically, on a tower
it orients). The two proposals are offered **side by side**, each with its
own tick; one turn per member (ticking one clears the other kind's tick of
the same pieces). **A turn is never judged on one joint**: every joint the
turned members reach (both ends of each piece, every joint along the run)
is laid out with it and its effect counted there. **The turns Orient
angles set from the planes are weighed by the layout run** (2026-11-23,
O44 L19; built, in active development): the run lays the tower out with
every such turn taken back, then with the legs' and chords' turns, then
the face members', keeps each only where every joint it reaches is laid
out no worse and one better, and puts the others' rolls back — said in
the preview's notes ("leg run … turned by …: kept — its *n* joint(s) lay
out … (before …), none worse" or "… taken back (joint(s) … laid out worse
with it …); offered in Lay out joints"), and offered here beside the
other proposals (its tick as for any plane turn). A turn is weighed only
by a run that lays out every joint it reaches (the whole tower: Lay out
joints weighs once when it works out its preview, and lays out every joint
a turn kept reaches); a run on a few joints leaves it as written for
later. **Time:** the weighing lays the tower out about five and a half
times (measured on six real towers: median 45 and 71 s unweighed, 266 and
335 s weighed) — once after Orient angles: the file written lists nothing
more to weigh.

**An outstanding leg pointing into the flange** (2026-11-25, O44 L25;
built, in active development): a member end left because its outstanding
leg points into the flange (a plate in its own plane would stand on the
flat plate) is laid out with its member turned by half a turn and by a
quarter turn either way (the quarter turn bolts its other leg; on an
unequal angle only where no leg is given), each weighed over **every
joint the member reaches** as above; the one laying out more member ends
is kept, on a tie the half turn. Where the member's roll is the
program's (an import's) the turn is applied and written in the layout
record, said in the notes ("… turned half a turn … — kept, its joints …
lay out … (before …), none worse"); where its roll is given by hand it is
**offered** here, under *Members with an outstanding leg pointing into the
flange*, with its effect — tick it to apply it with the run. Weighed once
per tower (Lay out joints weighs when it works out its preview); a member
weighed is not weighed again until its roll changes.

**The turns the far-out welded plates change** (2026-11-26, O44 L28;
built, in active development, not approved yet): a member end may go onto
a plate in its own plane welded to the flat plate that puts its axis up
to 40 mm farther out (the offset recorded for the analysis), and the
run's own half and quarter turns and its turns onto a flange's other face
are chosen with such plates counted. Before L25's turns the run lays the
tower out once more with those turns chosen without them; each member
whose roll that changes is decided over **every joint it reaches** as
above — the roll chosen with the plates kept only where every such joint
is laid out no worse and one better, else (a tie too) the roll chosen
without them, written and kept by later runs. The preview's notes say
each member, both rolls, its joints' ends and plates either way and which
was kept and why ("… the roll without them kept (joint(s) … laid out
worse with them); held by later runs"); the layout record lists them
(`own_turns`), so a run again decides nothing more. Members written one
part with another (`continuous`) are decided as a
whole part at once (since 2026-11-27, O44 L32, in active development):
over every joint any of them reaches, every member at its roll with the
plates or every member at its roll without them, never apart — the notes
say the part ("…, …: one part, decided at once …"), and where the run
writes the pieces' rolls more than 2° apart, that they are not alike.
Where the roll is
given by hand the run turns nothing, so nothing is decided. **Time:** one
layout of the tower more, and one or two more where a member is decided
(said in the notes, measured).

**Where it shows:**

- **Lay out joints**: under the numbers, "Legs and chords turned against
  their joints, two ways side by side", then one line per proposal: "Leg
  (from the ends at its joints): …" or "Chord …" with a **tick, off by
  default**; "Leg (from its joints' planes; …): leg run … turned by …"
  with a tick **on by default where its roll is the program's** (set by
  Orient angles or the layout — an import's: automatic, untick to keep it)
  **and every joint it reaches is laid out better with it** (at none fewer
  ends nor as many on more plates; in all more ends, or as many on fewer
  plates), **off where its roll was given by hand** (a designed tower: a
  proposal) or where its joints are not laid out better (said). Each line ends with its effect **at the joints it reaches**
  (whole, member ends, plates without and with it — all the proposals of
  its kind applied together, measured by the layout run both ways). With
  turns ticked the preview lays out every joint they reach with them and
  says the run **with and without** them. **Apply** then writes the turns
  with the layout, one undo step.

  ![Lay out joints on an invented K-brace whose chord is turned 5° against its joint: the chord's turn proposed with its tick, ticked, and the run with and without it](../images/structure-tools/tool-lay-out-joints-turns.png)
- **Solve the clashes**: under *Proposed, not applied*, "Turn L2, L1 by
  −5.00° (from the ends at its joints (L11)): here clashes … to …, other
  problems … to …; at the *n* joint(s) the turned members reach: clashes
  and problems … to …, … laid out whole, … member end(s)" and the same
  "(from its joints' planes (L18))" — each the joint's solution worked
  out again with every joint the turned members reach laid out with the
  turn; a turn leaving those joints with more clashes and problems is
  refused. **Tick one** to apply that solution instead (one undo step);
  unticked, nothing of it changes.

**Good to know:** a leg's or chord's turn is never changed silently, by
the layout or by Solve the clashes (the run's own chord turns, a setting,
stay off); a roll given by hand is only ever proposed. Where Orient angles has not been run on an imported tower,
most legs show as turned (an import carries no member orientation): run
Orient angles first ([below](#orient-angles)); the check then shows the
pieces Orient angles cannot place (where no faces are found) or the joints
disagree with. Where a chord's two faces meet off square (an arm's faces a
few degrees from 90°), Orient angles leaves each flange half the
difference off its face; the joints may then ask for one flange in the face
their ends bolt onto — turning it lays that face flat and the other twice
as far off, which the tick lets you weigh.

## A joint's group

(2026-11-21, O44 L12; built, in active development.) **What it is for:**
understanding why a joint is or is not laid out. **Joint details** shows,
under the joint's member count, a small line "Group: …" in three parts:

- **what the other ends bolt onto** — a leg running on, a leg splice, a leg
  ending here, a built-up leg, a chord running on (an arm or the top), a
  member running on (the body), a crossing, nothing running through, a
  built-up member;
- **what comes in** — redundants, bracing, or with a plan (level) member;
- **how the ends lie against that member's flanges** — all in a flange's
  plane (within 2°: they can lie flat on it), some a few degrees out (a
  sloping face), some out of plane (a plan member at a leg, a member
  between two faces).

The hover names the member they bolt onto. Nothing depends on it: the
layout's results are the same with or without it. On the private towers
measured, a joint whose ends all lie in a flange's plane is laid out
whole four times in five; one with an end out of plane seldom — the
reason is then usually that end (its leg cannot lie flat there), whatever
the joint's place in the tower.

## Use this detail at other joints

![The Use this detail at other joints window for joint J10 of an invented tapering body: the joints of its level and of the next one, how each differs, what changes there, those that fit ticked](../images/structure-tools/tool-apply-detail.png)

(2026-12-21; built, in active development, not approved yet. It took the
place of *Apply this joint's detail to similar joints*, which knew only a
joint's mirror images.) **What it is for:** a tower repeats its joints: at
its four corners, in every panel, up a body that gets narrower. Detail one of
them, by hand or with **Lay out joints**, and use that detail at the others.

**How to use it:**

1. In **Joint details**, show the joint whose detail you want to use.
2. Click **Use this detail at other joints…** in the joint's bar. (Or, in
   the Joints panel under
   [**Joints to detail**](structure-body.md#joints-to-detail), **Use …'s at the others…**.)
3. Read the list. The joints where the detail fits are ticked already.
4. Click **Use at n joints**: one undo step. Then run **Results**: the
   joints are not calculated by this.

**The window:**

| Field | What it does |
|---|---|
| **Directions may differ by** | how far a member may point another way than at this joint and still be its counterpart (10° to start with). It only decides which joints are listed |
| **also joints with other sizes of section** | lists joints whose members are of another size, a lighter angle higher up for example. The bolts keep their size and number; their distances are checked on that leg |
| **Search** | shows the rows with that joint |
| **all**, **fits**, **fits with changes**, **look first**, **does not fit** | shows the rows of one kind, with their number |
| **All**, **None**, **Reverse** | tick or untick the rows shown. A row whose joint is detailed by hand, or whose copy turns a member given by hand, is never ticked by them (nor by a drag or Shift-click): it says *its own tick: All leaves it*; click it alone |
| **one row per joint** | off: joints that differ in the same way share one row |
| the count under the rows | how many joints of the kind are ticked, and how many of them have their own detail replaced (laid out, by hand) |
| a row | click: ticks or unticks it, and shows its joints in the 3D view; press and drag over rows: all of them; Shift-click: all from the row clicked before. The row says how the joint differs and what is worked out again there; point at it to read all of it |
| **Cannot take it** | the joints of the kind it cannot be copied to, with why: a splice here or there |
| **Use at n joints** | writes the ticked joints as one undo step. **Enter** does the same |
| **Cancel**, Escape | nothing changes |

**What the rows say:**

- **fits**: the detail as it is.
- **fits with changes**: something is worked out again there, because the
  angles differ: bolts moved along a member to stay on the same line of the
  leg, a plate's outline, the angle of a bent plate, where the steel stops,
  a gauge on a smaller angle. A member that lies another way about its own
  axis is **left as it lies** where the bolts fit through its other leg;
  only else it is turned ("turns D21 by 90°").
- **look first**: it fits, but you should agree first, so it is not ticked
  when the window opens: the joint **has its own detail**, laid out by the
  program or given by hand (*has its own detail (laid out): replaced if
  ticked*); the copy **turns a member** somebody turned by hand, or one
  that runs to a joint detailed by hand; or the members can be matched in
  two ways. A joint the program laid out is ticked by **All**; one detailed
  by hand, or a turn given by hand, only by its own tick.
  Decision (2026-12-21): "ticked to start with only the joints of the kind
  that have no detail yet".
- **does not fit**: with the reason, for example a bolt too near an edge,
  parts running into each other, or a joint at the other end of a turned
  brace whose detail no longer fits. Not ticked. Ticked all the same, the
  joint gets the detail and is marked as needing a hand detail; you find it
  in [Review the joints left](joint-review.md#review-the-joints-left).

**Good to know:**

- **Fitting is not holding.** The list looks at shapes and distances only.
  Forces differ from joint to joint, so the bolts that are enough here may
  not be enough there. Run **Results** after.
- **Only the joints with no detail yet are ticked to start with.** After
  **Lay out joints** most joints of a kind have their own detail, often with
  other sections than the joint copied from; ticking them replaces it.
- **The number, size and grade of the bolts are never changed**, nor a
  plate's thickness.
- At each joint changed, its own connections and plates are **replaced**
  by this joint's, every name in them said with that joint's members and
  its new plates; the bolts where two members cross come with it.
- **A copy counts as given by hand**, also of a joint the program laid out:
  no later edit or run lays that joint out again. A bolt nobody has chosen
  yet stays provisional.
- **Lay out joints** repeats a plan at a joint's mirror images by itself
  ([theory](../theory/joint-layout.md#laid-out-once-applied-to-the-joints-like-it-j4)).
- How the kinds are found and what is worked out again: [One kind of joint
  across widths](../theory/joint-layout.md#one-kind-of-joint-across-widths).

## Orient angles

![The Orient angles window: which members, rolls given by hand kept or replaced, the preview with what turns and the legs left](../images/structure-tools/tool-orient-angles.png)

(2026-11-18; built, in active development.) **What it is for:** a tower
whose members carry no orientation — an import (the export a tower is
imported from carries no member orientation, so every angle takes the
default and its legs stand turned anyhow), a tower drawn by hand — gets
its legs and chords turned as a tower is built, before **Lay out
joints**. What OHL-Structure makes itself — a generator's members with a
section, Create the members, a single angle Choose the members puts in —
is turned the same way at once (since 2026-12-21).

**Setting it up**, in order:

1. Give the legs the class `leg` (Member › design data; an import has it)
   and the members their angle sections.
2. Open **Design › Orient angles…** (the members picked, else the whole
   tower).
3. Choose **which members**, how the legs and chords are turned (**from
   their joints' planes**, the default, or from the tower's outline, as
   before) and whether **rolls given by hand** are replaced (an import's
   rolls: replace them).
4. Read the **preview**: what turns, the rolls kept, the legs left and why.
5. **Apply**: one undo step. Then **Lay out joints**.

**What it turns:**

| Members | How |
|---|---|
| **Legs and chords**: the members of class `leg`, and the angles running on in line (within 10°) through a joint | heel out of the tower, each flange in one of the two faces meeting at it. The faces are those of its neighbouring legs' lines: the tower's section through the member's middle (a leg's from the other legs, a chord's from the other chords: those within 70° of it whose lines a member joins to its line, lying in one plane with both — a face's bracing, a plan member; not a portal's other column, not an arm joined to a leg) is a polygon, the member one of its corners, the corners next to it its neighbours. An angle's legs are at 90°, the faces seldom exactly: the middle of the angle's legs is put on the middle of the faces, each flange off its face by half the difference (said; more than 2° and the bracing there cannot lie flat on it: a bent plate or a hand detail); faces meeting at less than 45° or more than 135° are no corner for an angle (left, said). Two angles in a star or four in a cross are turned the same way; two back to back are left |
| **From the joints' planes** (the default since 2026-11-23, O44 L18) | after the outline's turn, each leg's run in line (pieces in line within 10°, turned alike within 2°: one roll), then each chord's, then each face member's is turned about its axis so that **the most member ends at all its joints lie within 2° of its flanges' planes** — where a piece is what others bolt onto, the angle each end's axis runs out of its nearer flange's plane; where it bolts onto another member, its own leg against that flange —, centred in the turns that keep them so (a later small change, pieces confirmed one part with one roll, keeps them in), then the least left over, at most 22.5° from the outline's turn (the heel stays out). The legs the outline leaves (no faces found) are turned from the roll they have, unless it was given by hand and not replaced. Each run is listed with the ends within 2° before and after and, on hover, every end's angle before and after at each joint. **Weighed by the next Lay out joints run** (2026-11-23, O44 L19): each run's turn is recorded as not weighed yet; the run keeps it only where **every joint its members reach** is laid out no worse and one better (and no joint elsewhere is laid out worse where a member the layout turned otherwise beside it meets — a bracing's one roll turned for its end at the turned member), else puts the roll before back and offers the turn ([below](#leg-or-chord-turned-against-its-joints)) |
| **Plan and hip members**: horizontal angles (within 5°) lying in no steep face | one leg flat, the other pointing down (**assumed**: no water lying in it — a choice of this tool, not a standard's), the flat leg towards the tower's middle |
| **Face members**: the other single angles lying in a steep face (within 20 mm and 5 mm per metre of their length of its plane, between its legs or chords) — its diagonals (also those running on through their crossing), horizontals and redundants | one leg in the face, the other pointing out of the tower (on the outer face of the legs' flanges, usual practice); the leg in the face down from the heel where it can (**assumed**: no water lying in it); an unequal angle's leg bolted in the face. **Lay out joints** may turn it half a turn where an end of it does not fit on an inner face |
| **The rest** (members in no face: a sloping crossarm's bottom bracing, diaphragms) | left: **Lay out joints** lays it flat on what it bolts onto, where that helps |

A leg (class `leg`) is **left**, with why, when it is no corner of the
tower's section (inside it, on a face) or has fewer than two neighbouring
legs or chords (a peak of two legs). An angle running on in line that lies
in a face of the legs (a diagonal through its crossing, a horizontal
through a redundant's joint) is a face member, not a chord.

![Orient angles in plan, a section through a square tower: each leg heel out with its two flanges in the two faces meeting at it; a face member with one flange in the face, on the outer face of the legs' flanges, the other pointing out of the tower](../images/structure-app/orient-angles.svg)

Why these turns, and what is left open:
[The angles' orientation first](../theory/joint-layout.md#the-angles-orientation-first)
in the joint layout's theory.

**The window:**

| Control | Choices, default | What it does, what changes in the results |
|---|---|---|
| (?) **more**, **User guide ↗** | — | the window's longer help; this section |
| **Members** › **The members picked (n)** | default when members are picked | only those turn (the faces are always found from all the tower's legs and chords) |
| **Members** › **A member group's** + group **▾** | the first group | the group's members |
| **Members** › **The whole tower (n members)** | default when nothing is picked | every member |
| **Legs and chords turned** | **from their joints' planes** (default) · from the tower's outline | planes: the outline's turn, then each run turned (at most 22.5°) so that the most member ends lie within 2° of its flanges, weighed by the next Lay out joints run; outline: the middle of the angle's legs on the middle of the two faces (as before, for comparison; hover each for the rule) |
| **Replace rolls given by hand** | off | off: a member's `roll`, `reference` or `orientation` given by hand is kept (listed with the turn it would get); on: replaced — for an import whose rolls are not as built |
| Preview (text) | — | how many members turn (legs and chords, face members, plan members), those already so, the rolls kept, the legs left, the time it took (measured); from the joints' planes: the runs turned beyond the outline's and the member ends within 2° of their flange's plane before → after |
| **▸ Runs turned from their joints' planes (n)** | closed | each run turned, its turn, its ends within 2° before and after; on hover every end's angle at each joint |
| **▸ What turns (n)** | closed | each member's turn and its roll before and after; each flange's angle off its face where the faces are not square (more than 2°: said) |
| **▸ Rolls given by hand kept (n)** | closed (only when some) | each with the turn it would get |
| **▸ Rolls the joint layout chose for both ends kept (n)** | closed (only when some) | each with the turn the shape alone would give (hover: why they are kept) |
| **▸ Legs left (n)** | open when 1–5, else closed | each with why (no corner of the section, fewer than two neighbours, faces under 45° or over 135°) |
| **Apply (n members)** | greyed while working out | one undo step; laid-out joints at the members turned are laid out again in the same step |
| **Cancel**, Escape | — | nothing changes |

What it set is **automatic** (the record's `oriented`, with each roll
before): a run again replaces it, a roll you change becomes yours. A plan
or face member's roll that **Lay out joints** chose for both its ends is
kept (2026-11-19, J3; listed in the preview, *Rolls the joint layout chose
for both ends kept*): the two agree, a run of either after the other
changes nothing. **Lay
out joints** keeps a leg's or chord's roll set here (the tower's shape)
and may turn a plan or face member's where that helps.

**What it changes in the results:** a member's roll turns its section's
axes: the members' stiffness about their axes and so the forces of a
frame model change a little, and the code check takes the angle's axes
as turned (the slenderness of a single angle about its weak axis does not
change with the roll).

