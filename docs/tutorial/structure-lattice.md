# Design a lattice pylon from nothing

In this tutorial you design a small lattice pylon in OHL-Structure: from
the points where the wires hang to a steel body in which every member has
a cross-section and passes its check, and most joints are laid out. It
takes about 30 minutes.

![This is what you will build: a pylon of 34 m for one circuit and one
earth wire, its members coloured by their check](../images/tutorial-structure/pylon-results.png)

Every value in it is **invented**: it teaches the program, not design.
Built, in active development (not approved yet); every result must be
checked by a qualified engineer.

**What the program does not do for you.** It does not say which loads
your pylon must carry: that is your code's and your line's. It does not
design the foundation: it gives you the forces on it. It lays out most
joints, not all: step 7 says how many are left to you.

You do not need a line. If you have one, step 9 brings the two together.

**The head line leads you.** Beside the file's name it says the
structure's **level** (1 the points, 2 a body of sticks, 3 every member
with its cross-section, 4 every joint with its bolts and plates), what is
known of the design (*not complete*, *no load case*, *calculated: …*),
and a button **Next: …** that opens the window of the next step. **Design
steps** lists them all in the order of the work.

## 1. A new structure

**Goal:** a pylon with its points, strings and set numbers.

1. Start OHL-Structure and click **New structure…**.
2. Under **Start from**, choose **Delta, one circuit, one earth wire**.
3. Under **Dimensions**, read the heights and distances: the lower
   crossarm at 22 m with a phase 5 m to each side, the upper one at 28 m
   with its phase 4 m to the right, the earth wire at 34 m. Change one and
   watch the front view on the right; put it back.
4. Type the **id** *tutorial-pylon* and the **name** *Tutorial pylon*.
   Leave **built for** at **suspension** and the tick to copy the
   examples.
5. Click **Create…** and choose an empty folder.

![The New structure window: the shape, its dimensions, the id and the
name, and the front view](../images/tutorial-structure/pylon-new.png)

<details>
<summary>Why it works this way</summary>

A **shape** is a family of structures given by a few heights and
distances. It brings what is easy to forget: the insulator strings, the
points where the wires are clamped, the set numbers a line strings to.
**a structure you have…** starts from a copy of one of yours; **nothing**
from one point.

**Your own heights** come from the electrical clearances: the sag of the
lowest wire at its hottest, the clearance to the ground under it, the
length of the string, and the distance between phases and to the steel
when a string swings. OHL-Design works all of that out on a line. Settle
them first: every later step builds on them.

The tick copies the example cross-sections (a series of invented equal
angles among them), bolts and insulators beside the file. They are odd
sizes on purpose. For your own pylon put the angles you can buy in a
file of your own ([Section library](../user-guide/section-library.md)).

</details>

## 2. The body

**Goal:** legs, bracing, arms and peak as sticks, standing on four feet.

1. Click **Next: Propose the body…**. The window **Body from the
   attachment points** proposes a whole body from the height and the
   points and draws it in the 3D view.
2. Read its values: the width at the feet, at the lowest arm and at the
   top, the bracing and its slope, the height of each arm at the body.
   Change one and watch the drawing; **Back to the proposal** undoes your
   changes.
3. Wait for the green line **It stands**: every joint is held. Leave
   **Support the feet (pinned)** ticked.
4. Click **Apply**. The pylon has 80 joints and 312 members, and the head
   line says **Level 2**.

![Body from the attachment points: the proposed widths, bracing and arms,
and "It stands"](../images/tutorial-structure/pylon-body.png)

The line *On one side of the line only: A-L2* is right for this pylon: the
upper phase hangs on one arm. **The other side too** would give it a
second arm.

<details>
<summary>Why it works this way</summary>

**The width at the feet.** The wires and the wind bend the pylon like a
post held at the ground. The legs carry that bending as a pair: push on
one side, pull on the other. Twice the width halves the force in the
legs and on the foundation, but makes every brace at the bottom longer.
The proposal takes the proportions of lattice masts measured in laser
scans; the window says each as a share.

**The panels get lower towards the top.** A diagonal should lie at some
35 to 45 degrees. A steep one does little against sideways forces; a flat
one is long. The body is narrower at the top, so the panels must be lower
there: the window makes each panel as high as the slope asks.

**A joint at each arm.** An arm has a lower chord that is pushed and an
upper one that is pulled. Both must reach the legs at a joint, so the
body gets a level at each; a chord that ends between two joints bends
the leg. **Plan bracing** lying flat at the arms keeps the square body
from bending into a lozenge when a broken wire twists it.

**The common mistakes.** An arm with no joint at its height. Forgetting
the feet (nothing holds the pylon). One long bottom panel: its legs and
braces buckle, and bigger angles do not help much; more panels do.

Each part can be changed later on its own in **Body › Generators**.

</details>

## 3. The loads

**Goal:** four cases that try the pylon in three ways. **Do this before
the steel**: the program sizes the members for the cases there are, and
for nothing else.

1. Click **Next: Loads without a line…**. The window has one row per kind
   of wire: the three phases, and the earth wire.
2. Type the **Wind on the wires**, 950 Pa, and for each row the wire's
   weight, its width, the spans and its tension:

   | | Weight N/m | Width mm | Wind span m | Weight span m | Tension kN |
   |---|---|---|---|---|---|
   | phases | 16 | 30 | 350 | 420 | 30 |
   | earth wire | 6 | 16 | 350 | 420 | 15 |

   Each row shows its forces at every point as you type. Leave **Another
   case with the wind from the other side** ticked.
3. Click **Add the two cases**, then close the window.
4. **Loads › Load case editor › Import recipes…**: choose
   *pylon-load-cases.ohlslc* in OpenOHL's `examples/tutorial-structures`.
   It adds *ice* and *broken wire*.

![Loads without a line: the wind on the wires from their spans, the
forces at each point, the two cases](../images/tutorial-structure/pylon-loads.png)

<details>
<summary>Why it works this way</summary>

Each case is a different way to break a pylon. **Wind** bends it: the
legs on the sheltered side are pushed. **Ice** pulls the arms down: it is
hard on the arms and easy on the body. A **broken wire** twists it: the
bracing of the body takes that, and no other case tries it.

The window turns the line's numbers into forces: the wind on the span
the wind blows on, the weight of the span the pylon carries, the pull of
the wires where the line turns. **From both sides** because at an angle
one side adds to the pull of the wires and the other works against it.
The cases are said to be *typed by hand, not from a line* in the results
and the report.

A real design has more: wind along the line, ice on one side only,
erection. Which, with which factors, is your code's
([Design codes](../user-guide/design-codes.md)). With the pylon in a line
the wires' forces come from the line, and you type none.

**The common mistake** is a case that is not there. Nothing turns red for
it.

</details>

## 4. The steel

**Goal:** a cross-section for every member.

![Design steps: what the pylon has, and the next step with its
button](../images/tutorial-structure/pylon-steps.png)

1. Click **Next: Create the members…**.
2. Click **Create the members** and wait some seconds.
3. Read the result: about 8.4 t of steel in 44 groups, the largest usage,
   and as red and orange headings what the sizing left out. Nothing has changed yet.
4. Click **Apply (44 group(s))**. The head line says **Level 3**. One
   **Undo** takes it all back.

![Create the members from the outline after its run: the steel, the
groups, what was left out](../images/tutorial-structure/pylon-create.png)

<details>
<summary>Why it works this way</summary>

You could give each of the 312 members its cross-section by hand. The
program does what you would do, faster: it puts members that do the same
work into a **group**, starts with a size that is not too slender, works
out the forces, and takes the lightest size that passes; then again,
because other sizes mean other forces. It turns the angles into the
faces of the body as it goes: legs heel out, bracing in the faces.

It sizes for the **strength** you gave it loads for, with the sizes you
gave it. A group with no size that passes is named: the answer then is a
wider body or shorter members rather than a bigger angle.

**Design › Choose the members…** sizes the groups again later, after a
change.

Orange text says what the run left out and how to make it safe. Read it
each time; it is never decoration.

</details>

## 5. Is it strong enough?

**Goal:** the forces of every case, and the weakest member.

1. Click **Next: Calculate**.
2. Read the first line under **Check**: the largest usage of the members,
   the case, and what governs: 84 % in *ice*. **Under 100 % passes.**
3. Click a case in the list: the view shows the pylon bent by it and the
   forces at the feet.
4. Click a member: the Inspector says its force and its strength.

![The results: the largest usage, the cases, the forces at the feet, the
pylon coloured by its check](../images/tutorial-structure/pylon-results.png)

**Violet, and the head line says *not on the safe side*.** The members
are within their strength, but the check left something out, and the
step **Not on the safe side** in Design steps says what: here the
self-weight without a factor for bolts and plates, and the members
checked in their simple form, without their joints. The next step does
the joints; the factor is given with the orange line's words.

> **Over 100 %?** Choose **Design › Choose the members…**. It keeps the
> body and takes other sizes. If a member stays over: it is too long
> (another panel, or redundants), or the body is too narrow there.

<details>
<summary>Why it works this way</summary>

Steel angles rarely fail by being too thin in themselves. A long member
that is pushed **buckles**: it bends out sideways at a fraction of the
force it could carry in pull. That is why the length between two joints
counts as much as the size, and why the message of a member that fails
speaks of *KL/r*, its slenderness.

</details>

## 6. The joints laid out

**Goal:** bolts and plates at every joint the program can do.

1. In **Design steps** open **Joints** and click **Lay out joints…**.
2. Leave every setting as it is and click **Run**. It takes about half a
   minute and shows its progress.
3. Read the result: **56** of the 80 joints whole, 4 feet waiting for
   their base detail, 17 in part, 3 left as they are, and why, the most frequent reason first. **Before and
   after** shows a joint as it is and as it would be.
4. Click **Apply (77 joints)**, then **Next: Calculate** again.

![Lay out joints after its run: the joints whole, in part and left, why,
and one joint before and after](../images/tutorial-structure/pylon-layout.png)

The members still pass. **Four joints do not**: the plate's net section at
joints like *body-L1-1*, a few per cent over. The head line says
*calculated: 4 joints not passing* and Design steps names them. A
thicker plate or another bolt there is yours to choose, in **Joint
details**.

<details>
<summary>Why it works this way</summary>

A joint is laid out by pulling each member end back from the others,
bolting it onto the leg or onto a plate, and checking that nothing runs
into anything. **Orient the whole tower's angles first** is offered
where the angles stand turned off the faces; here step 4 turned them
already.

With the joints in the file the members are checked with their bolts
too, and the bolts and plates are checked themselves: the result can get
worse. That is the calculation getting honest, not the pylon getting
weaker.

</details>

## 7. The joints left to you

**Goal:** you know which joints are finished and which are yours to do.

1. Open the **Joints** panel and unfold **Joints to detail**. Joints
   whose members arrive in the same way, mirrored, turned, at any width
   of the body, are one **kind**: 9 kinds, 80 joints, 56 joints detailed.
2. One kind is finished: the layout did all its 56 joints.
3. The other **7** kinds, **20** joints, wait for you; each row has
   **Open …**, which shows one of them in the Detail view.

![Joints to detail: nine kinds, how many of each are detailed, Open for
the first joint of each kind left](../images/tutorial-structure/pylon-kinds.png)

What is left to do by hand is not 20 joints but **7** kinds: detail one
joint of each in **Joint details** (a gusset plate, a bigger leg to bolt
to, a member stopped a little earlier:
[Joint details](../user-guide/structure-joints.md)). Its row then offers
**Use …'s at the others…**: the window [Use this detail at other
joints](../user-guide/joint-layout.md#use-this-detail-at-other-joints)
lists the joints of the kind with what differs at each and copies the
detail where it fits. That is 7 joints by hand and the other 13 copies;
where a copy does not fit, the window says so and the joint stays yours.

**The four feet**, the ninth kind, come on top: laid out but for the
leg's own end, they wait for their **base detail** (the stub or base plate and its anchors), which is
always done by hand.

**Be patient with this step, or leave it out.** The members' checks do
not need it: level 3 is enough for a study, a tender or a line in
OHL-Design, as long as you say that the joints are not designed. A pylon
that is to be built needs every joint.

## 8. Copy and paste

Members copy like text: select them and press **Cmd+C** (Ctrl+C), click
where they go and press **Cmd+V** (Ctrl+V). The window **Paste members**
draws them there before anything is written.

1. Select the upper arm's four members and copy them.
2. Paste, click a joint of the body at the arm's height, and choose
   **Turned by 180°**: the arm is drawn on the other side, its root
   stretched to the legs there.
3. **Paste 4 member(s)** would write it; for this pylon press
   **Cancel**.

![Paste members: the upper arm copied, drawn turned onto the other side
of the body](../images/tutorial-structure/pylon-paste.png)

A panel of the body copies the same way, onto another level, stretched
to the legs there. With **with the joints' details** ticked the pasted
members bring their joints' bolts and plates; a joint's detail alone is
copied by selecting the joint. Another structure open in the same way
takes the copy too, with its cross-sections
([Copy, cut and paste](../user-guide/structure-tools.md#copy-cut-and-paste)).

## 9. On paper and into the line

1. **File › Export › Structure report…** writes the cases, the forces and
   every member's and joint's check, with what is not on the safe side.
2. **Design › Weight & quantities** gives the steel by size.
3. **File › Save**. In OHL-Design the file is a structure type like any
   other: put it in the project's `Structures` folder, or import it in
   the [structure library](../user-guide/structure-library.md). Place it,
   then **Open in OHL-Structure…** on the placed structure: the wires'
   forces now come from the line
   ([9. Loads for the structures](09-ohl-structure.md)).

The report's reactions are what a foundation designer needs. The
foundation itself is not designed here.

The pylon as it stands after step 5 ships with OpenOHL:
`examples/tutorial-structures/tutorial-pylon.ohls`. Its sizes and loads
are invented: it is for learning, never for building.

Read more: [A structure from geometry to
joints](../user-guide/workflow-structure.md) (every step in order, with
its reference), [Body from the attachment
points](../user-guide/structure-body.md#body-from-the-attachment-points),
[Loads without a line](../user-guide/structure-loads.md#loads-without-a-line),
[Create the members](../user-guide/outline-members.md),
[Results](../user-guide/structure-results.md),
[Lay out joints](../user-guide/joint-layout.md).

Next: [Design a pole from nothing](structure-pole.md).
