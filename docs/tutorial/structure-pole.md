# Design a pole from nothing

In this tutorial you design a 16 m steel pole for three wires in
OHL-Structure, then try the same pole in wood. It takes about 15 minutes.

![This is what you will build: a steel pole of twelve sides, 430 mm wide
at the ground, and its result](../images/tutorial-structure/pole-results.png)

Every value in it is **invented**: it teaches the program, not design.
Built, in active development (not approved yet); every result must be
checked by a qualified engineer.

**What the program does not do for a pole.** The **arms** are drawn only:
they are neither designed nor checked, nor how they are fixed. Nor are
joints of the shaft (slip joints, flanges), openings, the base plate and
the foundation; you get the moment at the ground. How far the top moves
is not held against a limit.

**The head line leads you**: the level, what is known of the design, and
**Next: …**, the button that opens the next step's window. **Design
steps** lists them all.

## 1. A new structure

1. Start OHL-Structure and click **New structure…**.
2. Under **Start from**, choose **Pole, one circuit, staggered**. The
   dimensions below are its arms' heights and reach: three arms at 15,
   13.5 and 12 m, 1.5 m long, the top at 16 m. Leave them.
3. Type the id *tutorial-pole* and the name *Tutorial pole*. Keep the
   tick to copy the examples. Click **Create…** and choose an empty
   folder.

![The New structure window: the pole's shape, its dimensions and its
front view](../images/tutorial-structure/pole-new.png)

The pole brings its strings and the set numbers 1, 2, 3.

## 2. The shaft

1. The program shows **Body › Pole**. Click **Describe the pole**.
2. You get two rows: the diameter at the ground and at the top. The shaft
   runs straight between them.

![Body › Pole: the diameter at the ground and at the top, the pole in the
view](../images/tutorial-structure/pole-describe.png)

<details>
<summary>Why it works this way</summary>

A pole is a post held at the ground. The wind and the wires push at the
top, so the bending grows on the way down, and the pole with it. The top
only has to carry what hangs there.

**+ Height** adds a row where the shaft changes its slope.

</details>

## 3. Steel

1. Click **Next: Pole design** and choose the material **steel**.
2. At **cross-section** choose **POLE-12-430**.

That is all. The cross-section brings its wall, and its steel brings the
yield stress, the elasticity and the density; the pole takes its twelve
sides and its 430 mm at the ground. The head line says **Level 3 — full
design**, and no line in Pole design is red.

![Pole design: steel, the cross-section POLE-12-430; the yield stress,
the elasticity and the density taken from its
material](../images/tutorial-structure/pole-design.png)

<details>
<summary>Why it works this way</summary>

**Without a cross-section** you type the **wall** (6 mm), the **yield
stress** and the **elasticity** yourself; **take…** offers the ones of the
library's steels.

**The yield stress, not the fibre stress.** With the yield stress the
shaft is checked by a steel pole's code. That looks at the bending, and
also at the thin wall crumpling on the pushed side, at the shear, and at
the twist of a broken wire. A fibre stress gives a check of the bending
alone.

**The elasticity.** A loaded pole leans, and its load leans with it: that
adds bending (P-Delta). Without the elasticity the program cannot work it
out. **The density.** Without it the pole weighs nothing: its own weight
is left out of its check. For each, Pole design has a short red
line; a click on it opens what is left out and what to give. The
calculation carries the same words into the results and the report.

</details>

## 4. The load cases

1. Click **Next: Loads without a line…**. The three wires are one row.
2. Type the **Wind on the wires**, 950 Pa, and for the row: weight 5 N/m,
   width 12 mm, wind span 150 m, weight span 180 m, tension 8 kN. Leave
   **Another case with the wind from the other side** ticked.
3. Click **Add the two cases** and close the window.
4. **Loads › Load case editor › Import recipes…**: choose
   *pole-load-cases.ohlslc* in OpenOHL's `examples/tutorial-structures`.
   It adds *broken wire*: 8 kN ahead at the top wire.

![Loads without a line for the pole: the wind on the wires from their
spans, the forces at each point](../images/tutorial-structure/pole-loads.png)

The wires do most of the bending here, not the wind on the pole: about
1.7 kN each at 12 to 15 m. The broken wire acts at the end of an arm of
1.5 m and twists the pole.

## 5. Is it strong enough?

1. Click **Next: Calculate**.
2. Read the usage per case: 53 % with the wind from the left. **Under
   100 % passes**.
3. Read what governs, at which height, and the **moment at the ground**:
   the number the foundation needs.

![The pole's result: the usage by its code, the governing height and the
moment at the ground](../images/tutorial-structure/pole-results.png)

> **Over 100 %?** Make the pole wider at the ground first: strength grows
> with the square of the width, but only in proportion to the wall. A
> very wide, thin wall crumples before the steel is used up: then take a
> thicker one.
>
> **Far under 100 %?** Try the next smaller one. A pole at 30 % is steel
> paid for nothing, unless its top may move only a little.

## 6. On paper

**File › Export › Structure report…** writes the pole, the cases and the
check. A pole's weight in Weight & quantities and an export of its shape
to other programs are not there yet: weigh it by hand.

**File › Save**: OHL-Design places the file like any other structure type.
The finished pole ships as
`examples/tutorial-structures/tutorial-pole.ohls`; its sizes and loads are
invented, for learning only.

## 7. The same pole in wood

1. In **Pole design** choose the cross-section **—** and the material
   **wood**; tick **no hollow**. In **Body › Pole** choose the
   cross-section **round**.
2. Choose the **strength class** C24. Two short red
   lines appear: **No density** (the pole's own weight is left out) and
   **No elasticity** (its lean is left out). A click on a line opens its
   whole text, with what makes the result safe. The head line says
   *without the pole's elasticity*.
3. Click **take…** beside **elasticity** and choose the one of C24.
4. Type the **density** your wood has; this tutorial invents 500 kg/m3.
   Both red lines are gone.
5. Run the cases again. The pole **fails**, by far: some 1 600 % in
   *broken wire*.

![Pole design for wood: the strength class C24, and in red the two
values whose absence would make the result too
good](../images/tutorial-structure/pole-wood.png)

<details>
<summary>Why it works this way</summary>

The same outline carries much less in wood, although it is solid: the
wood of this class takes a fraction of the steel's stress, and the twist of
the broken wire splits it. A wood pole is made for shorter arms and
smaller loads. Undo brings the steel back.

The class brings the check of shear and twist too. A **fibre stress**
typed instead checks the bending alone, and the panel says so.

The wood pole's result still carries one note **not on the safe side**:
its own weight is in its lean but not yet in its axial force. The note
says what to do until it is: give the pole's weight as a vertical load at
its top too.

</details>

**The common mistakes** with poles: a fibre stress for a steel tube (the
thin wall is then not looked at); no elasticity (the lean is left out);
no density (the pole weighs nothing);
no case with a broken wire (nothing twists the pole); taking the result
for the arms too (nobody looked at them).

Read more: [Pole](../user-guide/structure-body.md#pole), [Pole
design](../user-guide/structure-design.md#pole-design), [Pole
check](../user-guide/structure-results.md#pole-check) and
[how it is worked out](../theory/structures-fe.md#pole-check).

Back to the [tutorial's contents](index.md).
