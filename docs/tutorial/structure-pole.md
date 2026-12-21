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

## 1. A new file

1. Start OHL-Structure and click **New structure…**.
2. Choose **Template pole-1c**. Type the id *tutorial-pole* and the name
   *Tutorial pole*.
3. Keep the tick to copy the examples. Click **Create…** and choose an
   empty folder.

The template brings three arms at 15, 13.5 and 12 m with their strings
and the set numbers 1, 2, 3.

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

1. Open **Design › Pole design** and choose the material **steel**.
2. At **cross-section** choose **POLE-12-430**.

That is all. The cross-section brings its wall, its yield stress and its
elasticity, and the pole takes its twelve sides and its 430 mm at the
ground. The head line says **Level 3 — full design**.

![Pole design: steel, the cross-section POLE-12-430, the yield stress and
the elasticity taken from its material](../images/tutorial-structure/pole-design.png)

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
adds bending. Without the elasticity the program cannot work it out. It
then says so in orange and does not call the pole ready: the usage would
be too low.

</details>

## 4. The load cases

1. Open **Loads › Load case editor** and click **+ Case**; name it *wind
   across*. Add a **wind** from the **left** of 950 Pa and the point
   loads of the table.
2. Make the case *broken wire*. (Or **Import recipes…** and choose
   *pole-load-cases.ohlslc* in OpenOHL's `examples/tutorial-structures`.)

| | wind across | broken wire |
|---|---|---|
| wind on the pole, from the left | 950 Pa | — |
| each wire (sets 1, 2, 3), down | 4 kN | 4 kN |
| each wire, to the right | 3 kN | — |
| the wire of set 1, ahead | — | 8 kN |

![The Load case editor with the pole's
cases](../images/tutorial-structure/pole-load-case.png)

The wires do most of the bending here, not the wind on the pole: 3 kN at
12 to 15 m. The broken wire acts at the end of an arm of 1.5 m and twists
the pole.

## 5. Is it strong enough?

1. Choose **Results › Run the cases**.
2. Read the usage per case. **Under 100 % passes**.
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
check. A pole's weight and an export of its shape to other programs are
not there yet: weigh it by hand.
<!-- a-findings P (weight, BoM, IFC of a pole): structure-fixes adds the
density; check this sentence after the merge. -->

**File › Save**: OHL-Design places the file like any other structure type.
The finished pole ships as
`examples/tutorial-structures/tutorial-pole.ohls`; its sizes and loads are
invented, for learning only.

## 7. The same pole in wood

1. In **Pole design** choose the cross-section **—** and the material
   **wood**; tick **no hollow**. In **Body › Pole** choose the
   cross-section **round**.
2. Choose the **strength class** C24. The head line says what is still
   missing: the elasticity.
3. Click **take…** beside **elasticity** and choose the one of C24.
4. Run the cases again. The pole **fails**, by far.

![Pole design for wood: the strength class C24, and in orange that
without the elasticity the result would not be on the safe
side](../images/tutorial-structure/pole-wood.png)

<details>
<summary>Why it works this way</summary>

The same outline carries much less in wood, although it is solid: the
wood of this class takes a fraction of the steel's stress, and the twist of
the broken wire splits it. A wood pole is made for shorter arms and
smaller loads. Undo brings the steel back.

The class brings the check of shear and twist too. A **fibre stress**
typed instead checks the bending alone, and the panel says so.

</details>

**The common mistakes** with poles: a fibre stress for a steel tube (the
thin wall is then not looked at); no elasticity (the lean is left out);
no case with a broken wire (nothing twists the pole); taking the result
for the arms too (nobody looked at them).

Read more: [Pole](../user-guide/structure-body.md#pole), [Pole
design](../user-guide/structure-design.md#pole-design), [Pole
check](../user-guide/structure-results.md#pole-check) and
[how it is worked out](../theory/structures-fe.md#pole-check).

Back to the [tutorial's contents](index.md).
