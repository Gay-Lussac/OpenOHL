# A foundation from nothing

In this tutorial you make the foundation of a small lattice pylon in
OHL-Foundations: the ground with two boreholes, a concrete pad under each
leg with its bars, the same on micropiles, and the feet tied together by
beams instead. You calculate all of them and read what the answer says. It
takes about 35 minutes.

![This is what you will build: a pad with bars under each leg of the example
pylon, and its answer](../images/tutorial-foundation/answer.png)

**Every value in it is invented**, the ground's too: it teaches the
program, not design. Do not take one of them for a site or a drawing.
Built, in active development (not approved yet); every result must be
checked by a qualified engineer.

**What the program does not do for you.** It proposes no size, no bar and
no value of the ground: those are yours. And it calculates; whether the
result is *enough* is judged by a design code, which is a plugin you pick
(step 7).

You need no line and none of the other tutorials.

## 1. Open the pylon

1. Copy the folder `examples/tutorial-structures` of OpenOHL to a place
   of your own. What you make is saved in there.
2. Start OHL-Foundations and click **Open a structure…**. Choose
   `tutorial-pylon.ohls` in your copy.

![The pylon opened: on the left the page Calculation with nothing picked
yet, on the right the pylon on its four feet](../images/tutorial-foundation/open.png)

On the left you see the page **Calculation**, on the right the pylon. Two
boxes are still empty: **Foundation** and **Ground**. **Loads** says *4 load
cases of its load table*: they come with the structure, there is nothing to
type. **Run** is grey, and beside it stands why: *Pick a foundation first*.

> **In the 3D view:** drag to turn, the wheel to come closer.
> **Structure** and **Foundation** over it bring the view back.

## 2. The ground

Two layers: loam, and gravel under it.

1. Beside **Ground** click **New…**. The page **Ground layers** opens. What
   it needs is orange: *needed* in the field, and in one line at the top.
2. Fill in the head:

   | Field | Type |
   |---|---|
   | **Id** | tutorial-ground |
   | **Values from** | assumed |
   | **Slope of the surface** | 0 deg |

3. Go down to **Layer 1 of 1** and type the loam's values. Click **Add a
   layer** and type the gravel's:

   | Field | Loam | Gravel |
   |---|---|---|
   | **Name** | Loam | Gravel |
   | **Weight** | 18 kN/m3 | 20 kN/m3 |
   | **Weight, saturated** | 19 kN/m3 | 21 kN/m3 |
   | **Angle of friction** | 26 deg | 35 deg |
   | **Stiffness** | 8 MPa | 60 MPa |
   | **Poisson's ratio** | 0.3 | 0.3 |
   | **Subgrade modulus, constant** | 10 MN/m3 | 60 MN/m3 |
   | **Bond on a micropile** | — | 150 kPa |

![The page Ground layers with both layers typed in: each value marked as
assumed and to be confirmed](../images/tutorial-foundation/ground.png)

At the top now stands *Still needed: Down to (1)*: nobody has said how deep
the loam goes. The boreholes will.

<details>
<summary>Why it works this way</summary>

**Values from** says where a value comes from: a test, a ground report, a
map, a typical value, or *assumed*. It is asked for once for the whole
ground, and can be changed beside each value. What is assumed is *to be
confirmed*: it stays orange here, and it is listed in every answer.

A number alone is enough: type `18`, and the program adds the unit.
**(?)** beside a name says what it is.

</details>

## 3. Two boreholes

1. Click **Set boreholes…** over the 3D view. The ground becomes a net.
2. Click on the net in front of the pylon. The first borehole is set, and a
   column for it opens in the window.
3. Click behind the pylon for the second one.
4. Fill in both columns. The places were set by your clicks; type these
   over them, so that you get the same numbers as here:

   | Field | borehole 1 | borehole 2 |
   |---|---|---|
   | **Name** | B1 | B2 |
   | **Right, ahead, m** | -8, -6 | 9, 7 |
   | **Loam down to** | 1.2 m | 2 m |
   | **Gravel down to** | 16 m | 16 m |
   | **Groundwater at** | 4 m | 3.5 m |

5. Click **Apply**. The orange line is gone: the ground is whole.
6. Click **Save**. The name and the folder are proposed already.

![Two boreholes set beside the pylon: blue, each as deep as it was drilled,
their columns in the window Set boreholes](../images/tutorial-foundation/boreholes.png)

> **A click at the wrong place?** **Take the last one back**, or type its
> place. **Cancel** (Escape) leaves the ground as it was.

Between the boreholes the layers run straight from one to the other, so
under each foot the loam is a little different.

## 4. A pad under each leg

1. Click **Add a foundation…** over the 3D view. The view goes to the
   feet. **One footing for each foot** is picked already.
2. Move the pointer over the 3D view: the pads grow and shrink with it, and
   a click sets the size. Or type them. For the same numbers as here, type:

   | Field | Type |
   |---|---|
   | **Pad across the line** | 2.3 m |
   | **Pad along the line** | 2.3 m |
   | **Depth** | 2 m |
   | **Height of the pad** | 0.8 m |
   | **Its side** | 0.6 m |
   | **Above ground** | 0.3 m |

   **Its side** is that of the chimney, the upright part from the pad to the
   leg.
3. Click **Add**. The blue pads turn grey: they are there. The page
   **Measures** opens.

![The window Add a foundation with all sizes typed, and the new pads in blue
under the pylon's feet](../images/tutorial-foundation/add.png)

4. At the top stands what is *Still needed*. Type it, and what the concrete
   weighs:

   | Field | Type |
   |---|---|
   | **Id** | tutorial-pad |
   | **Values from** | assumed |
   | **Weight** | 18 kN/m3 |
   | **Weight, saturated** | 19 kN/m3 |
   | **Angle of friction** | 28 deg |
   | **Density** | 2400 kg/m3 |

   The four in the middle are of the **Fill of the pit**: the earth put back
   on the pad. Its weight holds the footing down.

## 5. Drag a size

The pads shall lie deeper. You could type it; this time drag it.

1. In the 3D view orange squares stand on the front footing. Move the
   pointer over the lowest one: it says *Depth*.
2. Drag it down until it says **2.5 m**, and let go. All four footings
   follow, and so does the field on the left.

![The underside of the front footing being dragged: the depth beside the
pointer, the same in the field on the left](../images/tutorial-foundation/drag.png)

The sizes go in steps of 5 cm; **Drag sizes in steps of** changes that. A
**click** on a square opens a small field for the exact size.

## 6. Bars

1. Click **Set bars…** over the 3D view.
2. In the window pick **Pad, below**, or click the lower half of the pad's
   side. Type:

   | Field | Type |
   |---|---|
   | **Cover** | 50 mm |
   | **Diameter** | 14 mm |
   | **Spacing** | 150 mm |

   Then click **Across as along**: the same bars the other way.
3. Pick **Chimney**, or click it, and type:

   | Field | Type |
   |---|---|
   | **Cover** | 50 mm |
   | **Upright bars** | 12 |
   | **Their diameter** | 20 mm |

4. Click **Apply**, then **Save**.

![The bars drawn in the concrete, which is seen through: a mat at the bottom
of each pad, upright bars in each chimney](../images/tutorial-foundation/bars.png)

## 7. Run, and read the answer

1. Click the page **Calculation**. Both boxes are filled now.
2. Leave **Check by** at *None: calculate only*.
3. Click **Run**. Nothing is ever calculated before you click it.

![The answer: the outcome, what is to settle and the counts of the notes,
and the table with what governs each foot](../images/tutorial-foundation/answer.png)

Read it from the top:

| What you see | What it says |
|---|---|
| *Calculated, not checked: no design code asked* | There is a result and no verdict. A design code you pick under **Check by** judges it, with its own factors. |
| *To settle first: Sliding on the base: no answer* | The first thing that is open. In the wind two legs pull their pads up. Nothing presses on the ground there, so nothing can be said about sliding on it. |
| *Not checked (3)* | All that is open. The third: nobody has confirmed that this ground is the one under the structure. |
| *Not on the safe side (31)* | Where the answer may be too good. Under it stands where that comes from: |
| *The foundation (7)* | what you gave or did not give, |
| *The structure's loads (2)* | how the pylon was calculated: put right in OHL-Structure, not here, |
| *The methods themselves (22)* | what the methods leave out for every foundation. |
| *Typical, assumed or not given, to be confirmed on site: 20* | The values a site has to confirm. Here it is all of them: they are invented. |

**What governs** is the table under it: one row for each foot, with the way
to fail that is nearest. Beside the foot's id stands where it is, seen along
the line: *foot body-L0-2 (ahead, left)*. Here it is *Pulled up: weight and friction on
upright sides*, at *0.73, 2 open*. The pull is 0.73 of what holds the
footing, and two other ways to fail have no answer. Click a row: the foot is
marked in the 3D view, with its loads, and how it was worked out stands
below the table.

> **0.73 is no pass.** It is *Demand / resistance* without any factor.
> How far below 1 it must stay, a design code says.

## 8. Settle a note

What is red stands as headings with their numbers. A click on a heading opens
it to a short line for each note, and a click on the line opens the whole
text: what is left out and what makes it safe. One of them you can settle now.

1. Click *The foundation (7)*. In the list find *No stresses: they need the
   modulus of elasticity of the steel* and click it: the program knows the
   forces in the concrete and not yet the stresses.

![The list of the notes opened under the
answer](../images/tutorial-foundation/notes.png)

2. Open the page **Measures** and go down to **Concrete** and **Steel**.
   Type:

   | Field | Concrete | Steel |
   |---|---|---|
   | **Modulus of elasticity** | 30 GPa | 200 GPa |

3. Go back to **Calculation**. The answer is grey: *Out of date*. It was
   for the foundation as it was before.
4. Click **Run** again. It says *The foundation (6)*: the note is
   gone, and the bars have their stresses.
5. On the page **Measures** click **Save**.

The others stay, and that is right. Some need a decision (where the bars lap,
how the pit is filled again), some need the site. On a real job go through
every one.

## 9. The other way: micropiles

Where the ground is poor or the pit gets too deep, a small pad on micropiles
can be the better way. Start from the pad you have.

1. On the page **Calculation**, beside **Foundation**, click **New…**, then
   **Start from a copy…**.
2. Pick **tutorial-pad**, type the **Id of the copy**, `tutorial-piles`, and
   click **Copy**. The pad itself stays as it is.
3. Make the pad smaller:

   | Field | Type |
   |---|---|
   | **Pad along the line** | 2 m |
   | **Pad across the line** | 2 m |
   | **Depth** | 1.8 m |

4. Go down to **Micropiles** and click **Add micropiles…**. The window shows
   the pad from above. Pick **In a ring** and type:

   | Field | Type |
   |---|---|
   | **Number** | 6 |
   | **Radius** | 0.75 m |
   | **Begins at** | 0 deg |
   | **Length** | 10 m |
   | **Bond length** | 6 m |
   | **Diameter of the hole** | 180 mm |
   | **Diameter of the bar** | 40 mm |
   | **Yield strength of the bar** | 500 MPa |
   | **Elasticity of the steel** | 200 GPa |
   | **Strength of the grout** | 25 MPa |
   | **Elasticity of the grout** | 20 GPa |

   All six piles get these values. The window offers a casing too; leave it out
   for now.
5. Click **Add**.

![Six micropiles in a ring on the plan of the pad, and in blue under each
leg](../images/tutorial-foundation/piles.png)

6. Click **Save**, then go to **Calculation** and click **Run**.

Now *Piles: axial force and bending together* governs, and it says *no
resistance*: a thin bar alone cannot take the sideways push of the leg. That
is a finding, not a fault of the program. A steel tube round the upper part of
each pile is one way to mend it.

7. On the page **Measures**, in the row of **Micropiles**, click **Add:
   Casing** and type:

   | Field | Type |
   |---|---|
   | **Outer diameter** | 140 mm |
   | **Wall** | 8 mm |
   | **Length** | 4 m |
   | **Yield strength** | 355 MPa |

8. **Save**, go to **Calculation** and **Run** again.

![The answer for the pads on
micropiles](../images/tutorial-foundation/piles-answer.png)

The tube takes the bending now, and *no resistance* is gone. What governs is
again a leg that is pulled: *Pulled up: weight, and the piles or the ground
they stand in*, at *0.63, 1 open*. That is a little below the pad's, with less to dig
and with a drilling rig on the site. Which of the two is better the program
does not say, and 0.63 is no pass either. The piles brought notes of their own;
read them under *Not on the safe side*, *The foundation*, as in step 8.

## 10. Feet tied together

Under a pylon with four legs three kinds are usual in practice:

| Kind | What holds the leg |
|---|---|
| **One footing for each foot** | A pad under each leg, thick enough to spread its load. It is what you have made. |
| **Feet tied two by two** | One wide beam under two legs. Usually no pad: the beam is the foundation, and is made wider for it. |
| **All four feet tied** | The same with four beams round. A leg that is pulled hangs on the three others. |

First two by two, from the pad again:

1. On the page **Calculation**, beside **Foundation**, click **New…**, then
   **Start from a copy…**. Pick **tutorial-pad**, type the **Id of the
   copy**, `tutorial-pairs`, and click **Copy**.
2. On the page **Measures** choose under **Type of foundation**: **Feet tied
   two by two, along the line**. The pads are gone; two beams lie there, as
   wide, as high and as deep as they were. The bars you set stay under each
   leg; the beams have none yet.
3. Under **Beams from foot to foot** type:

   | Field | Type |
   |---|---|
   | **Width of a beam** | 2.6 m |
   | **Values from** | assumed |
   | **Elasticity of the concrete** | 30 GPa |
   | **Stiffness left once cracked** | 0.4 |

   The beam is wider than the pad was. In a wind from the side both legs of a
   pair are pulled up together or pressed down together, and all that holds
   them is the weight and the width of their beam.

![Two wide beams under the pylon, each with two legs on it, no pad
below](../images/tutorial-foundation/pairs.png)

4. Click **Save**, then go to **Calculation** and click **Run**. It takes a
   little longer: the beams bend on the ground, and the four legs are
   calculated together.

What governs is *Tipping over of the single footing*, at *0.67*. *Single
footing* is here the piece of beam under one leg, with the share of the load
that the beam leaves it.

Now all four:

5. Go back to **Measures** and choose under **Type of foundation**: **All four
   feet tied**. Type the new width; with four beams each can be narrower:

   | Field | Type |
   |---|---|
   | **Width of a beam** | 2 m |

![Four beams round under the pylon, a leg on each
corner](../images/tutorial-foundation/tied.png)

6. Go to **Calculation** and click **Run**. Now it is *0.84*.
7. On the page **Measures** click **Undo** twice: the width and the type are
   as they were, and the file you saved has not changed.

None of this says which kind is right here. That depends on the ground, on how
far the legs may move against each other, on what can be dug and on what the
beams need for bars: **Set bars…** has them too. More about each kind: [a foundation of
beams](../user-guide/foundations-app.md#a-foundation-of-beams).

## 11. Keep the one you choose

1. Under **Foundation** pick the one you want. The answer goes out of date:
   it was the other one's. **Run** again.
2. **Report…** writes the calculation with every value and every note, as a
   page to print. Compare two foundations by their reports.
3. **Use for this structure** keeps your choice beside the structure. Its
   file and the pylon's stay as they are.
4. Leave **Confirmed for this structure** without its tick: that is for
   somebody who has looked whether the ground is the one there. This one is
   invented.

You have saved four files beside the pylon: the ground, the pad, the pad on
micropiles, and the feet tied in pairs. Each can be used for other
structures too.

## When something is not as here

| What you see | What to do |
|---|---|
| **Run** is grey | Beside it stands what is missing. |
| *Still needed: …* | The fields that are empty, with the part they are in; the number is the layer's or the row's. |
| *Cannot be: …* in red | Two values that do not go together, a pad higher than it lies deep for example. Change one, or **Undo**. |
| A step went wrong | **Undo** on the page. A tool's **Apply** or **Add**, and a whole drag, are one step. |
| Other numbers than here | A value differs. Compare the tables, the places of the boreholes too. |

Read more: [OHL-Foundations](../user-guide/foundations-app.md), every page
and tool; [the answer](../user-guide/foundations-app.md#the-answer);
[how it is calculated](../theory/foundations.md). With a line, the loads come
from there: [the structure](../user-guide/foundations-app.md#the-structure).

Back to the [tutorial's contents](index.md).
