# Design a lattice pylon from nothing

In this tutorial you design a small lattice pylon in OHL-Structure: from
the points where the wires hang to a steel body in which every member has
a cross-section and passes its check. It takes about 30 minutes.

![This is what you will build: a pylon of 34 m for one circuit and one
earth wire, its members coloured by how much of their strength they
use](../images/tutorial-structure/pylon-results.png)

Every value in it is **invented**: it teaches the program, not design.
Built, in active development (not approved yet); every result must be
checked by a qualified engineer.

**What the program does not do for you.** It does not say which loads
your pylon must carry: that is your code's and your line's. It does not
design the foundation: it gives you the forces on it. And it draws and
checks the joints only in part: step 8 says how far that goes.

You do not need a line. If you have one, step 9 brings the two together.

## 1. A new file

**Goal:** a pylon with its points, strings and set numbers.

1. Start OHL-Structure and click **New structure…**.
2. Choose **Template delta-1c: Delta, one circuit, one earth wire**.
3. Type the **id** *tutorial-pylon* and the **name** *Tutorial pylon*.
4. Leave **built for** at **suspension** and the tick to copy the
   examples.
5. Click **Create…** and choose an empty folder.
   <!-- a-findings 7 (structure-start): once a new structure brings the
   example bolts and the series of angles by itself, step 6 goes. -->
6. **File › Import**: bring the bolts *example-bolts.ohlb* and the
   cross-sections *example-angles.ohlsec* (both in OpenOHL's
   `libraries` folder), if your folder does not have them in `Bolts` and
   `Sections`.

![The New structure window: the template delta-1c, the id and the
name](../images/tutorial-structure/pylon-new.png)

<details>
<summary>Why it works this way</summary>

A **template** is a family of structures given by a few heights and
distances. It brings what is easy to forget: the strings, the points
where the wires are clamped, the set numbers a line strings to. An
**empty** structure has one point and you make the rest.

A structure is judged by what it holds. The program calls that its
**level**: 1 the points, 2 a body of sticks, 3 every member with its
cross-section, 4 every joint with its bolts and plates. The head line
always says where you are and what is missing.

The example cross-sections are invented, odd sizes on purpose. For your
own pylon put the angles you can buy in a file of your own
([Section library](../user-guide/section-library.md)).

</details>

## 2. Where the wires hang

**Goal:** the heights are right before you build steel to them.

1. Open **Geometry › Points & strings**.
2. Read the four points: *A-L1* and *A-L3* at 22 m, 5 m to the left and
   the right; *A-L2* at 28 m, 4 m to the right; the earth wire's *A-E1*
   at 34 m on the axis.
3. For another pylon you type your own numbers here. Leave them now.

![The points and strings of the template beside the drawing: orange where
a string hangs, blue where the wire is
clamped](../images/tutorial-structure/pylon-points.png)

> **Your own heights.** They come from the electrical clearances: the
> sag of the lowest wire at its hottest, the clearance to the ground
> under it, the length of the string, and the distance between phases and
> to the steel when a string swings. OHL-Design works all of that out on
> a line. Settle them first: every later step builds on them.

## 3. The body

**Goal:** legs, bracing, arms and peak as sticks, standing on four feet.

<!-- After the merge of the one Body window (structure-start): replace the
steps 1 to 6 by
  1. Choose **Body › Body from the attachment points…**. A body is
     proposed and drawn in the view.
  2. Look at the numbers, change one and watch the drawing …
  3. **It stands** must be green. Click **Apply**.
and the test's three generators by the window. The table and the reasons
below stay. -->

1. Open **Body › Generators** and click **legs and panels**.
2. Type **5 m** at the feet and **1.6 m** at the waist. Give the body ten
   panels with these tops, all with crossed bracing (**x**) and a
   horizontal:

   | Panel | Top | Also |
   |---|---|---|
   | 1, 2 | 5, 9.5 m | redundants: one |
   | 3, 4, 5 | 13.5, 17, 20 m | |
   | 6, 7 | 22, 23.5 m | width 1.6 m: the lower arms sit here |
   | 8, 9, 10 | 26, 28, 30 m | the upper arm sits at 28 to 30 m |

   Choose the plan bracing **x** and click **Apply**. (A red line about
   the waist while you type goes away with the last panel.)
   <!-- a-findings 1 / D1: the form opens on this error for arms at
   several heights; fixed on structure-start. -->
3. Click **crossarms**, tick *A-L1*, *A-L2*, *A-L3*, **Apply**.
4. Click **peak**, tick *A-E1*, **Apply**.
5. Choose **Design › Support the feet (pinned)**.
6. The head line now says **Level 2**.

![The body built: legs, crossed bracing, three arms and the peak, 64
joints and 224 members; the generators in the table on the
left](../images/tutorial-structure/pylon-body.png)

<details>
<summary>Why it works this way</summary>

**The width at the feet.** The wires and the wind bend the pylon like a
post held at the ground. The legs carry that bending as a pair: push on
one side, pull on the other. Twice the width halves the force in the
legs and on the foundation, but makes every brace at the bottom longer.
A seventh of the height is a usual start.

**The panels get lower towards the top.** A diagonal should lie at some
35 to 45 degrees. A steep one does little against sideways forces; a flat
one is long. The body is narrower at the top, so the panels must be lower
there.

**A panel's top at each arm.** An arm has a lower chord that is pushed and
an upper one that is pulled. Both must reach the legs at a joint: hence
the levels at 22 and 23.5 m, and at 28 and 30 m. A chord that ends between two
joints bends the leg.

**Horizontals and plan bracing.** A broken wire on one arm twists the
body. Without bracing lying flat inside it at the arms, the square bends
into a lozenge.

**Redundants** carry almost no force. They hold a long member in its
middle, so that it cannot buckle over its whole length.

**The common mistakes.** An arm with no joint at its height (it hangs in
the air). Forgetting the feet (nothing holds the pylon). One long bottom
panel (its legs and braces buckle, and bigger angles do not help much:
more panels do).

</details>

## 4. The load cases

**Goal:** three cases that try the pylon in three ways. **Do this before
the steel**: the program sizes the members for the cases there are, and
for nothing else.

1. Open **Loads › Load case editor** and click **+ Case**. Name it
   *wind across*.
2. Under **2. Loads on the structure itself** add a **wind** from the
   **left**: 950 Pa.
3. Add the **point loads** of the first column below: a value, a
   direction, and the points: those of the sets 1, 2, 3, or the point
   *A-E1*. The sentence under the description says in words what the case
   does: read it.
4. Make the cases *ice* and *broken wire* the same way. (Or **Import
   recipes…** and choose *pylon-load-cases.ohlslc* in OpenOHL's
   `examples/tutorial-structures`: it holds all three.)

| | wind across | ice | broken wire |
|---|---|---|---|
| wind on the body, from the left | 950 Pa | — | — |
| each phase (sets 1, 2, 3), down | 12 kN | 28 kN | 12 kN |
| each phase, to the right | 15 kN | — | — |
| earth wire (*A-E1*), down | 5 kN | 11 kN | 5 kN |
| earth wire, to the right | 6 kN | — | — |
| the point *A-L1*, ahead | — | — | 20 kN |

![The Load case editor: the case wind across, its sentence in words, the
wind and the point loads](../images/tutorial-structure/pylon-load-case.png)

<details>
<summary>Why it works this way</summary>

Each case is a different way to break a pylon. **Wind across** bends it:
the legs on the sheltered side are pushed. **Ice** pulls the arms down:
it is hard on the arms and easy on the body. A **broken wire** twists it:
the bracing of the body takes that, and no other case tries it.

A real design has more: wind from the other side (**Mirror wind** makes
it, and asks which loads turn with the wind), wind along the line, ice on
one side only, erection. Which, with which factors, is your code's
([Design codes](../user-guide/design-codes.md)). With the pylon in a line
the wires' forces come from the line, and you type none.

**The common mistake** is a case that is not there. Nothing turns red for
it.

</details>

## 5. The steel

**Goal:** a cross-section for every member, and the joints laid out where
the program can.

1. Choose **Design › Create the members from the outline…**.
2. Open **5. Level 2 to 4: lay out the joints too** and tick **Lay out
   the joints too** and **Orient angles before each layout**. Set
   **Rounds at most** to 1.
   <!-- structure-start turns the angles by itself: the second tick goes
   then. -->
3. Click **Create and lay out the joints** and wait: about half a minute.
   (Without the first tick you get the members alone, in some seconds.)
4. Read the table: how much steel, how many joints are whole. Nothing has
   changed yet.
5. Click **Apply (the best round)**. The head line says **Level 3**. One
   **Undo** takes it all back.

![The Create the members window after its run: the steel, the joints
whole and left](../images/tutorial-structure/pylon-create.png)

<details>
<summary>Why it works this way</summary>

You could give each of the 224 members its cross-section by hand. The
program does what you would do, faster: it puts members that do the same
work into a **group**, starts with a size that is not too slender, works
out the forces, and takes the lightest size that passes; then again,
because other sizes mean other forces.

It sizes for the **strength** you gave it loads for, with the sizes you
gave it. A group with no size that passes stays a stick and is named:
the answer then is a wider body or shorter members rather than a bigger
angle.

Orange text says what the run left out and how to make it safe. Read it
each time; it is never decoration.

</details>

## 6. Is it strong enough?

**Goal:** the forces of every case, and the weakest member.

1. Choose **Results › Run the cases**.
2. Read the first line under **Check**: the largest usage of the members,
   the case, and what governs. **Under 100 % passes.**
3. Click a case in the list: the view shows the pylon bent by it (drawn
   ten times larger) and the forces at the feet.
4. Click a coloured member: the Inspector says its force and its strength.

![The results: the largest usage, the cases, the forces at the feet, the
pylon coloured by usage](../images/tutorial-structure/pylon-results.png)

Not every line will be green. **Violet** means: within its strength, but
something was not on the safe side, and the orange line says what. Here it
is the self-weight without a factor (a real load case gives one).

**Red** on the line *joints (plates, bolts)*, with a usage of many hundred
per cent, is meant: some joints step 5 could not finish have too few bolts
for their force. The members pass; **the pylon does not, until its joints
do** (step 8).

> **Over 100 %?** Choose **Design › Choose the members…**. It keeps the
> body and takes other sizes. If a member stays over: it is too long
> (another panel, or redundants), or the body is too narrow there.
> <!-- a-findings U1/U2: until structure-fixes is merged, Create the
> members and Choose the members leave out (or misjudge) the wind on the
> members, so a run after them can show more than they promised. -->

<details>
<summary>Why it works this way</summary>

Steel angles rarely fail by being too thin in themselves. A long member
that is pushed **buckles**: it bends out sideways at a fraction of the
force it could carry in pull. That is why the length between two joints
counts as much as the size, and why the message of a member that fails
speaks of *KL/r*, its slenderness.

</details>

## 7. On paper

1. **File › Export › Structure report…** writes the cases, the forces and
   every member's check.
2. **Design › Weight & quantities** gives the steel by size.
3. **File › Export** also writes the pylon for other programs (IFC and
   more: [Import and export](../user-guide/import-export.md)).

The report's reactions are what a foundation designer needs. The
foundation itself is not designed here.

## 8. The joints

**Goal:** you know which joints are finished and which are yours to do.

<!-- structure-reuse (copying a joint's detail) and
structure-layout-window change this step: rewrite it after the merge,
with their windows' pictures. Finding a-steps-1, "Joints": 36 of 64 whole
here. -->

A joint is **whole** when every member that arrives is bolted, the bolts
have their distances, and nothing runs into anything else. The program
laid out all 64 joints in step 5 and about half of them are whole. The
others need you.

1. **View › Joints by their details** colours the joints: green is whole.
2. Click a joint that is not. **Design › Joint details** lists the
   members arriving and says what is wrong with each.
3. Most often the wish is a **gusset plate**, a bigger leg to bolt to, or
   one member stopped a little earlier
   ([Joint details](../user-guide/structure-joints.md)).
4. Have one joint of a kind right, then **Apply to…** gives its detail to
   the joints like it.

![A joint in Joint details, coloured by its
state](../images/tutorial-structure/pylon-joints.png)

**Be patient with this step, or leave it out.** The members' checks do
not need it: level 3 is enough for a study, a tender or a line in
OHL-Design, as long as you say that the joints are not designed. A pylon
that is to be built needs every joint, and today a good part of them still
by hand.

## 9. Into the line

**File › Save**. In OHL-Design the file is a structure type like any
other: put it in the project's `Structures` folder, or import it in the
[structure library](../user-guide/structure-library.md). Place it, then
**Open in OHL-Structure…** on the placed structure: the wires' forces now
come from the line ([9. Loads for the structures](09-ohl-structure.md)).

The pylon as it stands after step 6, about half of its joints still open,
ships with OpenOHL: `examples/tutorial-structures/tutorial-pylon.ohls`. Its
sizes and loads are invented: it is for learning, never for building.

Read more: [A structure from geometry to
joints](../user-guide/workflow-structure.md) (every step in order, with
its reference), [Generators](../user-guide/structure-body.md#generators),
[Structure load cases](../user-guide/structure-load-cases.md),
[Create the members](../user-guide/outline-members.md),
[Results](../user-guide/structure-results.md).

Next: [Design a pole from nothing](structure-pole.md).
