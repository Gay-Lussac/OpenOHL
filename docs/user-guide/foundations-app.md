# OHL-Foundations

What a structure stands on: picked or made, calculated under the structure's load
cases, checked by a design code, reported. A program of its own beside OHL-Design and
OHL-Structure (command `ohl-foundations`). It reads the structure and never changes it.

Status: built, in active development (not approved yet).

**New here?** [A foundation from nothing](../tutorial/foundation.md) goes through all of it once, step by step.

![OHL-Foundations with an invented pylon on four footings and an invented design code: the files picked, the outcome with what is not judged and what is not on the safe side, the table of verdicts, and the footings in 3D with the picked one marked](../images/foundations-app.png)

## The structure

1. **With its loads from a line:** select the structure in OHL-Design and press
   **Open in OHL-Foundations…** (Properties, or its row's menu in the Structures table).
   From OHL-Structure: **Foundation › Open in OHL-Foundations…**.
2. **Every structure of the line in one table:** in OHL-Design, Project › Structures ›
   **Foundations of every structure…** ([its page](foundations-of-a-line.md)).
3. **On its own:** **File › Open a structure…**, or `ohl-foundations FILE.ohls`.
   Its own load table loads the foundation.

The loads come along by themselves; nothing is exported or typed.

| Control | What it does |
|---|---|
| **Extension** (over the panels) | The height extension it stands on: the line's, taken again whenever the line changes it. Another one can be looked at. |
| **End releases**, **Bolt slip** (level 4) | The structure solved with and without them; both load the foundation. |
| **Open in OHL-Structure…**, **Load cases…** | The structure and its load cases are changed there. If it is open there already, go on in that window. |
| **View** | The three panels, the navigation, the UI scale, **Reset layout**. The panels can be moved and split; the arrangement is kept. |

**What changes on the disk is read again** within a second: the structure or its load
cases saved in OHL-Structure, the line's values written by OHL-Design, a library. The
answer is then [out of date](#the-answer), and the line at the bottom says what changed.
Changes *not saved* in OHL-Structure are not seen here.

**A structure on its moved feet** is solved with
[their measured movements](#feet-that-have-moved), and so are the loads on the foundation.

## Foundation

1. Open the structure at its place in the line, and make its load cases with **Load cases…**
   in OHL-Structure ([Load cases by a design code](structure-made-cases.md)).
2. Pick the **Foundation** (`.ohlfo`). It appears in the 3D view under the feet.
   Where the line says what the structure stands on, it and the ground
   [are picked already](#what-the-line-says).
3. Pick the **Ground** (`.ohlgr`). Examples of both are in
   `examples/foundations`; **New…** makes one of your own
   ([below](#make-or-edit-a-foundation)).
4. Choose the design code under **Check by**.
5. Press **Run**. It never starts by itself.
6. **Use for** the structure: the line takes them ([below](#use-it-for-the-structure)).

The panel has the pages **Calculation**, **Measures** (of the foundation), **Ground layers**
and, for a structure in no line, **Moved feet**, and a button for the [**Section**](#the-section). A star
before a page's name: changes not saved.

| Control | What it does |
|---|---|
| **Foundation**, **Ground** | The files to pick from: beside the structure, in `Foundations` or `Grounds` there or one folder up, and in the last folders picked from. **Other file…** takes one from anywhere. A file saved again is read again by itself. **New…** makes one without a value, **Edit** opens its page. |
| **Loads** | How many load cases load the foundation, and whose. **Load cases…** opens the structure in OHL-Structure, where they are made. |
| **Moved feet** | How far its feet [were measured to have moved](#feet-that-have-moved). |
| **The feet give** | The structure solved [on this foundation in this ground too](#feet-that-give). Off to begin with; beside it what a run takes with and without. |
| **The slope as a whole** | Looks for the [body of ground that slides first](#the-slope-as-a-whole) with the foundation on it. Off to begin with; beside it what a run takes with and without. |
| **Check by** | The design code: every plugin with a foundation check. It is looked for in `Plugins` beside the foundation, then beside the structure, then among the plugins installed. *None: calculate only* gives the calculation without a verdict. |
| **Run** | Solves the structure, calculates the foundation and has the plugin judge it. Greyed: the reason stands beside it. With changes not saved it runs on what stands in the panel, and [says so](#saving). |
| The time beside Run | An estimate from the members and load cases, set right by the last longer runs on this computer. The first run after the program starts takes about half a second more: the plugins' code is made ready. Measured: 0.3 s for a pylon of 312 members under 100 load cases, 0.4 s with its footings tied by beams and checked. |
| **Stop** | Ends the run. Nothing of it is kept. |
| **Report…** | The calculation and the check with every value, the steel inside and the quantities, as a page to print: the one `ohl-foundation calculate -r` writes. |

## What the line says

Opened from the line, the structure brings along
[what it stands on](tools-structures.md#foundation-and-ground). Both files are then picked
by themselves, and it is said under each box.

![An invented structure opened from its line: the foundation and the ground as the line says, the ground taken 50 m away, level in its file where the terrain falls, and not confirmed for this structure](../images/foundations-app-of-line.png)

| Under the box | What it means |
|---|---|
| *As the line says* | It is the line's. Under the ground also how far from the structure it was taken. |
| *Not the line's: there it is …* | You picked another one here. It stays, on this computer, until you [use it for the structure](#use-it-for-the-structure). **Take the line's** goes back. |
| *The line's terrain falls by …* | The ground's file does not say how its surface slopes: the slope and direction of the terrain round the structure are taken, to be confirmed at the site. In orange: the file says otherwise, and that counts. Below 2° the line says *Nearly level*: it still counts as a slope until the ground's file says `slope = "0 deg"`, for someone who looked at it. |
| *The line: no file …*, *The line: 2 files …* | No file beside the structure says that id, or more than one does. None is picked. |

## Use it for the structure

Picking and trying changes nothing in the line. When the foundation is the right one:

1. Look at the ground: is it the one under this structure? Then tick **Confirmed for
   this structure**.
2. Press **Use for** *T2*. It shows only while what is picked differs from what the line says.

OHL-Design takes both, and the tick, as **one edit**, to be undone there. This needs the
structure to be open from there.

| What is said | What it means |
|---|---|
| *Copied beside the structure: …* | A file picked elsewhere was copied into `Foundations` or `Grounds` beside the structure, where the line finds it. Never over another file. |
| *Into the library there: …* | Entries it names that went along, [as you said](#a-foundation-goes-to-another-library). |
| *Save the foundation first*, *… has no id* | The line names a file by its `id` and reads what is saved. |
| *The line has not taken it* | OHL-Design does not have this structure open, or refused. Look what it says, or open the structure from there and use it again. |
| *Chosen here before, and not what the line says* | The line was changed since, or never took it. **The line stays as it is**; **Forget it** deletes the old choice. |

- **The line stays the truth.** Where somebody changed it since the structure was looked at
  here, OHL-Design changes nothing and shows both.
- **An older choice never comes back by itself**: only one made while the structure is open
  from OHL-Design is taken.
- **A structure on its own** has **Use for this structure**: kept in a file beside it
  (`NAME.foundation-choice.toml`), where OHL-Structure sees it too. In a project's
  structure library that file is not kept in the project; use a structure of the line.

## The answer

| Line | What it says |
|---|---|
| **The outcome** | The design code's: **KEPT, every clause judged**, **NOT KEPT**, or **NOT JUDGED: something is open, no pass**. Where [the steel inside](#the-steel-inside) is defined and the design code has no rule for some of it, the line names those parts: *KEPT for the ground, every clause judged; not judged by this code: the leg's hold in the concrete, …* ([more](#judged-by-a-design-code)). What a code has no rule for inside the concrete never makes the outcome worse; what it judges and finds too weak does. **The ground and the micropiles are another matter:** a code that judges only the concrete, or not every way they can fail, is named with them and comes to *NOT JUDGED*. Without a design code: **Calculated, no design code asked**. |
| **Limits exceeded, first: …** or **Not checked, first: …** | The first thing that keeps it from passing, where it is said, and what to do about it. *Nothing is left open*: only the notes under the headings are there. |
| **Limits exceeded (n)** | Red. A load above what holds it, a wall above its strength: a result, no error. |
| **Not checked (n)** | Red. What keeps it from passing because nobody looked at it: a clause not judged, a load without an answer, a value or a load case that is missing, a ground not confirmed for this structure. |
| **Not on the safe side (n)** | Red. What can make the answer too favourable, and what makes it safe. With more than eight red lines, under it where they come from, the next three rows: |
| &nbsp;&nbsp;**The foundation (n)** | Because of this foundation, its ground or the check; also how the feet stand or give. |
| &nbsp;&nbsp;**The structure's loads (n)** | What the structure's own calculation leaves out of the loads it hands over (a factor on its weight, members without a strength, a jumper's own pull in the line, …). It is put right in OHL-Structure, not in the foundation. |
| &nbsp;&nbsp;**The methods themselves (n)** | What the methods leave out whatever they calculate: the same for every foundation. What several methods or parts leave out alike stands once; its long text names them all. |
| **Warnings (n)**, **Notes (n)** | Where the methods do not agree; where a ratio is above 1 because [the leg's pull leaves too little to press](../theory/foundations.md#a-leg-that-pulls-and-hardly-presses); what was assumed or done, on the safe side. |
| **Typical, assumed or not given, to be confirmed on site: n** | The values of the ground and the fill the site has still to confirm, and those nobody gave. A click opens the list below the results. |
| **on giving feet: n** | On [giving feet](#the-structure-on-giving-feet): the load cases that fail and the results missing, NOT ON THE SAFE SIDE. A click opens the list below the results. |
| **Its parameters** | The parameter file the plugin read (`Plugins/<plugin>.toml`). |

These stand above the table and never scroll away. At first the headings alone: a click on one opens it to a short
line per note, a click on the line to the whole text under it ([how](desktop-app.md#the-notes-of-a-result); since
2026-12-29, built, in active development, not approved yet). **Each different thing is counted once**; behind it
stand its feet and load cases (*[all 4 feet; load cases Wind 1, Wind 2]*), and *at most 1.31* where the
numbers differ. The report has the same lists, and under *Loads that are missing*
what is missing, once for all load cases that lack the same. The results file of the command line names every single one.

**A foot is named with where it stands**: *foot body-L0-2 (ahead, left)*, seen along the line going ahead, in the
words of the [Section](#the-section). So in the table, in the lists, and in the report with all its tables, which has
all feet with their places at its head too. A single foot has no place.

**A note that asks for a value names its field**: the page, the name it has there, and its key in the file for the
command line: *(page Ground layers, Stiffness, highest: stiffness_upper)*.

**The table** has a row per foot, what governs it: not kept first, then not judged, then by usage. How much is used and
the verdict stand right beside the foot.
**Every clause** under it has all the verdicts. A click marks the place in the 3D view, draws the loads of the
row's load case there (the largest 3 m long; a pull points up) and shows how it was worked out
below the table. On ground that slopes two more lines stand there: the foot's loads *from the structure*, and
what the *ground uphill* pushes its foundation with beside them ([why](../theory/foundations.md#ground-that-falls-away)).
Without a design code a row is a foot with the method that
governs it: *demand / resistance* without any factor, which is no verdict. *No resistance* stands above
every ratio. *0.62, 1 open*: a way to fail has no answer for that load case; a click on the row names it.
Where the methods do not agree on whether the ground holds a pole or a block, a line under the table says
so with what each finds ([why](../theory/foundations.md#the-ground-in-equilibrium)); the worst counts.

**The calculation in short** lists every method, as the command line prints it.

**Out of date.** When the structure, its loads, a file picked, the design code
or its parameters change, the answer turns grey: its outcome and verdicts are
gone and no report is written until you press **Run** again.

## Feet that give

Under its loads the ground gives: the structure sinks, leans and is strained. Tick **The feet
give**, then **Run**.

| | |
|---|---|
| **Off** | The feet do not move, whatever the loads. NOT ON THE SAFE SIDE, and said. |
| **On** | Every load case is solved on this foundation in this ground *too*, with each foot on the soft and on the stiff end of its ground, in every combination: 16 for four feet, 8 for three, 1 for a pole or a slab. Feet tied by beams: in the worst of all combinations, which are searched first. |

- **It can only make a check worse, never better.** The loads on feet that do not move stay and
  are judged beside the others.
- **What changes most:** in a pylon the members near the ground, when one foot sinks more than the
  others; in a pole the moment at its foot, as its weight acts at a lever once it leans.
- **What it needs:** for footings the ground's **Stiffness** and **Poisson's ratio**. With
  **Stiffness, highest** the stiff end is that; without it a stiff foot does not move at all, on the
  safe side. For a pole the subgrade modulus. What is missing is named.
- **Footings tied by beams** move each other, and settlement, tilt, shift and the ground under the beams can each
  be soft or stiff at every footing, the beams uncracked or, with `cracked_share`, cracked: 131 072 combinations.
  All of them are calculated in proportion for every load case; the four ends (all soft, all stiff, beams uncracked
  and cracked) and those in which a foot, a footing, a beam or a member of the structure has its worst are then
  solved in full ([how, and what it leaves](../theory/foundations.md#the-worst-under-tied-feet)). A footing pulled
  with all it holds, or pressed with all its ground carries, hands the rest to the others through the beams.
- **The beams' own forces** come from the ground the structure stood on in that solve: a footing that settles more
  than its neighbours bends them.
- **A slab** sinks and leans as one body, the structure with it. That it bends is [calculated](#a-slab-under-all-legs), and not given back to the structure: NOT ON THE SAFE SIDE.
- **Footings on micropiles** move with their piles, which bend in the ground; a stiff one does not move at all, so 15
  combinations. They need what the check of the piles needs: elasticity and yield strength of the steel, the bond
  strength or a load test, the subgrade modulus. What is missing the panel names before Run. A load case in which a
  pile has more than it holds has no result on giving feet
  ([how, and what is left out](../theory/foundations.md#feet-on-micropiles)).
- **A foot at its resistance** takes no more and goes on moving, and the others take the rest
  ([below](#a-foot-at-its-resistance)).
- **Creeping ground:** only the measured movement is in. It can go on after the survey.
- **The wires** still pull as on a structure that has not moved: NOT ON THE SAFE SIDE. Their sag and
  the clearances change too, on one side of a suspension structure for the worse.

**How long it takes:** about as much again for each combination, so some 17 times the structure's own
time for four feet, and more for feet tied by beams, where about half of it is the search for the worst combinations; a pole is a matter of hundredths of a second. The panel says it beside the tick, from this computer's own
runs. Measured (2026-12-23, tied feet 2026-12-24):

| Structure | Load cases | Feet that do not move | The feet give |
|---|---|---|---|
| Pylon, 178 members, light loads | 21 | 0.03 s | 0.5 s |
| | 101 | 0.1 s | 1.7 s |
| Pylon, 312 members | 20 | 0.1 s | 1.8 s |
| | 100 | 0.3 s | 5.7 s |
| Pylon, 178 members, feet tied by beams | 21 | 0.05 s | 2.3 s |
| | 101 | 0.2 s | 9.3 s |
| Pylon, 312 members, feet tied by beams | 4 | 0.06 s | 2.6 s |
| | 20 | 0.1 s | 6.6 s |
| | 100 | 0.4 s | 29 s |
| Pylon, 178 members, feet on micropiles | 4 | 0.06 s | 2.1 s (separate footings: 0.9 s) |
| Pole on a block | 75 | 0.01 s | 0.02 s |

A load case with a foot at its resistance is solved up to three times more in that state, and again to find
the share at which the foot gets there: the first pylon with 4 load cases takes 3 to 4.5 s in ground that
has slipped instead of 1.2 s.

![The answer on giving feet: what governs each foot, two bars that are pulled on feet that do not move and pressed on giving ones, the ten members changed most with the load case and the feet that are soft, then the largest changes](../images/foundations-app-giving.png)

<a id="the-structure-on-giving-feet"></a>**The structure on giving feet**, below the table, says what came of it, the first first: the load cases
that fail and the feet at their resistance, the bars pulled on feet that do not move and pressed on giving
ones, the ten members changed most, then the largest changes and how far each foot sinks, rises, shifts
and tilts in each load case. The same stands in the report.

**The state of the feet** is short: *soft: L0-2 (ahead, left), L0-3 (ahead, right)* are the feet on the soft end of the ground, the
others stand on the stiff one; *all soft*, *all stiff*. With tied footings it says for each thing that gives where
it is soft: *soft to settle L0-2 (ahead, left); tilt all; shift none; under the beams none*.

**Not allowed** in the table: the member's own check does not allow the force there, however small it is.
That is mostly a long thin bar that is pulled on feet that do not move and pressed on giving ones: a code
that limits the slenderness of a pressed member (KL/r) says nothing of a pulled one. The line above the
table names the member, both forces, the load case, the state of the feet, the limit and what can be done.
[How it is calculated](../theory/foundations.md#the-structure-on-feet-that-give).

### A foot at its resistance

Without any factor, by the calculator's own resistances. What is said:

| What is said | What it means | What can be done |
|---|---|---|
| *foot … is pulled with all it holds (… kN), moves on by … mm, and the other feet take the rest* | The structure still stands in this calculation. *reached at 0.83 of the loads*: so much of the loads beside the own weight brings the first foot there. In brackets the state of the feet, and in how many states. No pass: the load case is listed as open. | Larger or deeper footings; members near the ground that take the change |
| *fails under this load case: by statics alone … its feet carry 0.72 of its loads* | However the structure shares its loads out, the feet do not hold it. A result, no missing one. | Larger or deeper footings; a test of the ground where its values are assumed |
| *fails under this load case, already with the structure upright: the ground does not hold the foundation* | A pole or one block: no other foot can take over. | Set it deeper or wider, concrete round it, or a block; a test of the ground |
| *no equilibrium found*, *not settled after … rounds* | No answer, so nothing is known, and no pass. | The same, or the member it names |
| *no equilibrium found for the frame … equilibrium was found up to 83 % of them* | Footings tied by beams: a base lifts off or tips before all the loads are there. No answer for that load case, and no pass; it carries about that share of the loads of its leg. | More weight where the leg pulls: deeper or larger footings, wider beams; look at *The structure as a whole* |
| The same, *a way out is to tie the feet along the line instead, or feet and beams wider than 2.6 m* | Two feet tied alone keep each other from tipping sideways by the beam's twist only, and a cracked beam is given none. | One of the two it names |
| The same, *the feet nearly touch* | Hardly any beam is left between the feet, less than 0.1 m. | Narrower feet and beams, or one slab under all legs |

![The same pylon in ground of which a quarter of the strength is left after a slip (invented): the members changed most, and under them each load case with a foot at its resistance, how far it moves on, in which states of the feet, and at what share of the loads it gets there](../images/foundations-app-limits.png)

- **Which foot gets there first depends on the ground values assumed:** it is no prediction of which one
  gives way.
- A foot at its resistance is solved with its base as before, held sideways and sliding; the worst counts. A footing
  tied by beams keeps its base as before, and only one pressed with all its ground carries is listed here; one pulled
  with all it holds shows in the footing's own check, at a ratio of 1.
- **NOT ON THE SAFE SIDE** there: strength lost after the peak, creep, loads that come and go. Safe with
  every foot under its resistance.

## The slope as a whole

A foundation can hold in its ground and still go downhill together with it, or lose the ground it stands against when the bank
beside it slides. Tick **The slope as a whole** and the
run looks for the body of ground that slides first, with the foundation on it or right beside it, for every foot under every load case. The lowest of all counts.

![The Foundation panel with the slope as a whole ticked, its estimate, its time limit and the surface it is on, and under the outcome F at its lowest, beside the foot, and F with the foot on the body, for an invented bank of a stream](../images/foundations-app-slope.png)

**F** is how many times stronger the ground is than that body needs. At 1 it is in equilibrium, below 1 it slides. OHL-Foundations
puts no limit on F: a design code's plugin does, or you.

1. Say how the ground goes on. **From a line that has a terrain** there is nothing to do: the terrain round the structure is taken. Otherwise give the ground its
   slope, where it falls to, and [how it goes on](foundations.md#the-surface-along-the-fall) up and down the slope. What you give counts before the terrain;
   under the tick stands which of the two is used. Every layer needs its weight and its strength.
2. Tick **The slope as a whole**. Under it stands the time a run takes with it and without, and the most a search may take.
3. Press **Run**. Beside it stands how many of the searches are done. With many load cases this takes long: about 5 minutes for
   100 that differ, on ten cores. Those with the same loads take no time.
4. Read F under the outcome, then look at the body [in the Section](#the-worst-body).

| Control | What it does |
|---|---|
| **The slope as a whole** | On: the search is part of the run. The other results stay as they are; it only adds F, and can take a "kept" away. Off: every result on a slope says that it is left out. Kept with the foundation's other choices. |
| **Own time limit** | Off: a search may take four times its estimate, and 5 minutes at least; how long that is stands beside it. It grows with the load cases and with how fast this computer was before. On: the minutes you type, up to a day. A design code that judges the slope has it searched again with its own factors, each time with a limit of its own (yours, if you typed one). |
| **Stop the search** | Ends the search only; the rest of the run goes on. |
| **User guide** | This section. |

**What stands under the outcome**

| Words | What they mean |
|---|---|
| *F = 1.31 at its lowest, beside foot A, from 5.9 m in front of it on; 1.40 with foot A on it, under load case "…"* | The bank slides first, without the foundation, and takes ground the foundation needs: 1.31 counts. In front is the way the body slides. |
| *F = 1.31 with foot A on it, under load case "…", at its lowest; 1.40 beside the feet* | The worst body carries the foundation. |
| *… 1.10 farther away than counts* | The slope is worse where it does not touch the ground a foot needs. It is only said, as **NOT ON THE SAFE SIDE**: such a slide can work its way back. Where it lies stands with it. [How far counts](../theory/foundations.md#ground-that-slides-beside-the-foundation). |
| *THE SLOPE SLIDES …* | F is below 1. The outcome is then no "kept", whatever the design code says of the rest, unless it judges the slope itself. Farther away than counts no code judges it: never "kept". |
| *F = … can be a false alarm* | Beside a steep bank the method can find a long body that no ground holds together so. F is too low there as a rule, and counts all the same. [How to recognise it](../theory/foundations.md#the-slope-as-a-whole). |
| *the foundation makes the slope worse* | F with it is below F of the slope by itself. |
| *not finished … the lowest F found so far* | The time was over, or you stopped it. **NOT ON THE SAFE SIDE**: a lower one can follow. No result; run again: the limit now follows how slow this search was. With a limit of your own, raise the minutes. |
| *load cases that put the same loads on every foot were searched once* | Their results are the same to the last digit, so one search stands for them. All are listed. |
| *open at foot …* | No answer can be given for the worst body, or the line's terrain ends too near to the foot. The words after it say which. Have it shown another way, or give the ground a `surface`. |
| *the surface is the line's terrain …* | How far it goes. How far apart its points lie and [what it does not show](../theory/foundations.md#the-slope-on-the-lines-terrain) hold at every structure: they stand under *The methods themselves*. Look at the site for walls, cuts and water. |
| *… from the middle of foot …, nothing was measured over …* | A building, water, thick growth or a hole in the survey, near enough to matter. **NOT ON THE SAFE SIDE**: an edge there is not in the terrain. Give `points` measured there. |
| *the terrain has a hole or ends … from foot …* | It does so in the ground the foot needs, and nothing is put there. **NOT ON THE SAFE SIDE**: a body that would reach it is not looked at. Give a `surface` that goes on. |
| *… 18.0 m to the right of its middle* | The body slides beside the foot, not in line with it: so far to the side, looking the way it slides. It takes ground the foot needs, so it counts. |

A slope that slides, a search not finished and an open body keep the outcome from being a pass. That the foundation makes the slope
worse is only said.

**What can be done where F is low:** try in the files what it gives to lead the water away, to stand farther from the edge or to flatten
the bank. A geotechnical engineer decides that.

[How it is calculated, and what is left out](../theory/foundations.md#the-slope-as-a-whole).

### The worst body

**The worst body of the slope** in [the Section](#the-section) draws it to scale, sliding to the right.

![The worst body of an invented bank of a stream in the Section: its slices in orange from the crack at its head to the bed of the stream, uphill of it the block with the pole, whose ground it takes, the layers as thin lines and the water as a broken one](../images/foundations-app-slope-body.png)

- **Which one:** the lowest F of all that count stands first, then for each foot the worst body with it on, and the worst beside it, and that of the slope by itself wherever it is.
- **The sentence above it** names F, the feet on the body or where it lies beside one, the load case, how wide the strip is, how long and deep the body, the way it slides, and whether it is round or
  follows a layer.
- **Orange** is the body, cut into its slices, with its base as a thick line and an arrow the way it goes. **Blue and broken** is the water; an upright blue line is the crack at the head. The thin lines are the undersides of
  the layers, the grey boxes the feet.
- The choice is greyed until a run with the tick is there, and again once something changes.

The report has the same picture, with the corners of the base as numbers and a table of the lowest F of every foot, on the body and beside it.

## Feet that have moved

For an existing foundation that has slipped or settled. Every load case is solved with the movement
and without it, and the worse counts.

- **A structure in a line** has its movements there: in OHL-Design,
  [Foot movements…](tools-structures.md). Here they are shown, not changed.
- **A structure in no line** has them in a file of its own (`.ohlfm`): **New…** beside **Moved
  feet**, or pick one. It belongs to one structure at its place, not to a foundation type.

![The page Moved feet: what the movements are counted from, the load case of that day, and one foot that settled by 25 mm](../images/foundations-app-moved.png)

| Field | What it says |
|---|---|
| **Counted from** | *its erection*: the movements strain the structure. *its place, before it was bolted*: the feet stood off already then, and the structure was fitted to them; nothing is strained. *a first survey*: what moved before it is not known, NOT ON THE SAFE SIDE. |
| **Load case that day** | What the structure stood under when it was measured; empty: its own weight alone. Counts with **The feet give**, as a part of what was measured is what the ground gave under those loads. |
| **Foot** | Its support joint; `base`: a pole's; `all`: every foot alike. |
| **Across**, **Ahead**, **Up**, mm | How far the foot moved: to the right of the line, ahead along it, up. One that has settled by 25 mm: `-25` up. As in OHL-Design; the file has metres. |
| **Tilt right**, **Tilt ahead**, ° | How far its axis leans. It counts at a foot held against turning, as a pole's. |
| **Measured on the concrete** | Where, from the foot's joint, in mm, if not on the steel. With the tilt the steel moves otherwise than that point. |

- **Creeping ground:** only the measured movement is in. It can go on after the survey.
- **The ground's strength** is taken as if nothing had moved: NOT ON THE SAFE SIDE, a slip may have
  taken a part of it, and every result says so. **Strength left after a slip** on the page of the ground
  takes it: the share that is left (`0.6`), with where it comes from. The foundation is then calculated
  and checked with it under every foot. No value is proposed: it comes from a test on ground that has
  slipped, or a load test on the moved foundation.

## Make or edit a foundation

**New…** beside **Foundation** asks for the shape. Its page **Measures** opens. **Edit**
opens it for a foundation picked. The three usual ones of a pylon come first; the hover of each says when it is used, as practice and not as a rule:

| Shape | What it is |
|---|---|
| **One footing for each foot** | A pad with a chimney under each leg |
| **Feet tied two by two** | A wide beam from one foot to the next, no pad below. **The beams tie** says whether it runs along the line or across it |
| **All four feet tied** | Four wide beams, a leg on each corner, no pad below |
| **Pads tied by beams**, **Slab under all legs**, **Pads on micropiles** | The other ones under four legs |
| **Pole in the ground**, **Block** | Under a structure with one foot |

![A new foundation of invented measures being typed in: the measures with their units on the left, the values of the fill marked as assumed and to be confirmed, the four pads in the 3D view](../images/foundations-app-edit.png)

A new foundation is **empty**. No measure is proposed: what is needed says
*needed* in its field and is listed at the top, and a field that can stay empty
says what is taken then (*0 m*, *not given*, *the structure's*).

| Control | What it does |
|---|---|
| A field | Its (?) says what it is. A number alone takes the unit that stood there, else the usual one: `2.4`, `2.4 m` and `2400 mm` all read. |
| **square / round**, **rectangular / round** | Which measures are asked for. The other one's go; Undo brings them back. |
| **Add: …**, **Remove** | A part that can be left out: beams between the footings, the hole for a pole, the fill of the pit, a casing, a load test, the concrete. |
| **Add a row**, **Copy the row**, **Remove the row**, **Up**, **Down** | The rows of micropiles, and the depths of a pole's stiffness. |

The 3D view and the Section follow while you type; a new foundation is seen as soon as
all measures of its shape are there, before its id, weights and origins are. **What cannot be is said at
its field** as it is typed, in red, and at the top: a pad higher than it lies
deep, a bond longer than its pile. The 3D view then shows the foundation as it
was before. What only shows under this structure (beams between four feet under a pole) is
said too, before Run.

#### A foundation of beams

![The page Measures of an invented foundation, feet tied two by two: the beams first with the feet they tie, their width, height and underside, then the chimney and the tick Wider corner; the two wide beams under the pylon in the 3D view](../images/foundations-app-beams.png)

Where feet are tied two by two or all four, the wide beams are the foundation. So the page begins with
**Beams from foot to foot** and has no pad.

| Control | What it does |
|---|---|
| **The beams tie** | Which feet: all four, two along the line, two across it. |
| **Width of a beam**, **Its height**, **Its underside** | The beam's own, and with them the corner's under each leg. |
| **Its side** or **Its diameter**, **Above ground** | The chimney on each corner. |
| **Wider corner** | Not ticked, a corner is as wide as the beam. Ticked, it has its own **Corner across the line** and **Corner along the line**. Taking the tick away makes it as wide as the beam again. Dragging a corner's side in the 3D view sets the tick too. |

- A file whose corners are wider opens with the tick set.
- What stands under a leg is called a **corner** here, in the results, the report and the notes. The file keeps it under
  `[footing]`, and design codes know it as the pad, as for every other foundation.
- Beams narrower than the chimney, less high or not as deep as what they tie are beams between pads: the page then
  shows **Pad under each leg** first.

#### Change the type

**Type of foundation** stands over the measures and, with the same choice, among the buttons over the 3D view:

| Choice | What becomes of the sizes |
|---|---|
| **One footing for each foot** | The beams go. Each foot keeps the width, height and depth they had, now as a pad. |
| **Feet tied two by two, along the line** or **across the line** | From pads: the beam gets the pad's width, height and depth. A pad longer than wide becomes a **Wider corner**. From four beams: two of them go, the sizes stay. |
| **All four feet tied** | The same with four beams. |

- Chimney, bars in it, fill and concrete stay as they were. What only beams need (their stiffness and where it is from) is then asked for at the top as *needed*.
- Taking the beams out takes their bars out too. **Undo** brings all of it back in one step.
- Beams need four feet on the corners of a rectangle; else the choices with beams are greyed and say why.
- In [Add a foundation](#add-a-foundation) another shape takes the sizes over in the same way.

### Add a foundation

![The window Add a foundation over the 3D view: the shapes to pick from, the measures given so far, and the new pads in blue under the pylon's feet, their depth going with the pointer](../images/foundations-app-add.png)

**What it is for.** A new foundation set in place under the structure's own feet, seen before it is there.

**How to use it:**

1. Click **Add a foundation…** over the 3D view. The view goes to the feet, and the window opens.
2. Pick the shape. One footing for each foot is picked to begin with, under a pole a pole in the
   ground. One that cannot stand under this structure is greyed; its hover says why.
3. Move the pointer in the 3D view: the first measure goes with it. Click to set it; the next one follows.
   Or type any of them in the window. The heads of micropiles and the diameter of their holes are typed; or start with **One footing for each foot** and use
   [Add micropiles](#add-micropiles) after.
   **Feet tied** ask for the beam and the chimney alone: the feet are as wide, as high and as deep as the beam. Where they are
   wider, tick **Wider corner** [on the page Measures](#a-foundation-of-beams).
4. **Add**. The page **Measures** opens and lists what is still needed: its id, what its concrete
   weighs, the fill of the pit.

| Control | What it does |
|---|---|
| The shapes | As in **New…**. Another one keeps the measures both have; [pads and wide beams hand theirs over](#change-the-type). |
| The fields | The measures of the shape, in the order the pointer sets them. *needed*: not given yet. |
| **Next: …** | What the next click in the 3D view sets. |
| **Add** (Enter) | Puts it in place of the foundation picked. Greyed until every measure is there; its hover names the first that is not. Where that one has changes not saved, asks first. |
| **Cancel** (Escape) | Nothing changes. |

**Keys:** **Alt** held: without steps, as in [Drag a size](#drag-a-size). A drag turns the view all the while.

**Good to know:**

- **No measure is proposed.** One not given yet is drawn as thin as a line. How thick a pad is, is yours to give too: the 0.8 m of the examples are invented, no rule.
- The file of the foundation picked before stays as it is; pick it again from the list to go back.
- **Undo** on the page **Measures** takes back the whole of it in one step: a foundation of that shape without a measure.
- Nothing is calculated before **Run**, and nothing is written into a file before **Save**.

### Start from a copy

![The window Start from a copy: the foundations found with a search field, the one picked, the id its copy gets, and the foundation picked in blue under the pylon's feet in the 3D view](../images/foundations-app-copy.png)

**What it is for.** Another structure's foundation, or one you keep as a template, taken as the
beginning of a new one. It is always a copy: the other file stays as it is.

**How to use it:**

1. Beside **Foundation** click **New…**, then **Start from a copy…**. The same button stands in the
   window [Add a foundation](#add-a-foundation).
2. Pick the foundation. The 3D view and the Section draw it in blue under this structure's feet.
3. Type the id the copy gets.
4. **Copy**. The page **Measures** opens: change what is different here, by typing or with
   [Drag a size](#drag-a-size), and **Save**.

| Control | What it does |
|---|---|
| **Find** | Shortens the list: by file, id, name, or a structure that stands on it (`T12`). |
| The list | The foundations beside this structure, in `Foundations` there, and where the last ones were picked; those under other structures first. *under T3, T7*: as the line says, else as picked on this computer. One that cannot stand under this structure is greyed; its hover says why. |
| **Other file…** | A foundation from anywhere, a folder of templates for example. |
| **Id of the copy** | *needed*. Not the id of another one in the list. |
| **Copy** (Enter) | Puts the copy in place of the foundation picked. Where that one has changes not saved, asks first. |
| **Cancel** (Escape) | Nothing changes. |

**What is different in the copy:**

- Its **id**.
- **Drawing or record** says *copy of pad-2.8*, with the drawing named there.
- **Values that were tested, reported or recorded are marked as still to be confirmed.** They
  were looked at where the other foundation stands, not here: the fill and load tests on
  piles become *map or another place*, the concrete of beams *assumed*. The document stays named. The
  line over the fields says how many there were.

**Good to know:**

- All else is taken over: measures, bars, notes in the file, the entries it names. Where the
  library beside the new place lacks one of these, saving asks
  ([A foundation goes to another library](#a-foundation-goes-to-another-library)).
- It is not calculated for this structure by that: **Run** says whether it holds here.
- **Undo** on the page **Measures** takes the new id back: the copy never has the other one's.

### Add micropiles

![The window Add micropiles: the pad seen from above with its chimney, a row of three piles there are, in grey, and six new ones in a ring, in blue, each with an arrow the way it leans; the fields below, and the piles in blue under the pylon's feet](../images/foundations-app-piles.png)

**What it is for.** Micropiles under the pad, their heads set on its plan: one by one, in a row, or in a ring.

**How to use it:**

1. On the page **Measures**, under **Micropiles**, click **Add micropiles…**. The foundation needs its pad's measures first.
2. Pick **One by one**, **In a row** or **In a ring**.
3. Click on the plan: every head; or the first and the last head of the row; or one place on the ring, which
   gives its radius and where it begins. What you click is written into the fields; type there instead if you
   prefer.
4. Type how many, how they lean, how long they are and their hole; then, once for all of them, what the bar and the
   grout carry, and a casing.
5. **Add**.

| Control | What it does |
|---|---|
| The plan | The pad from above, up is ahead along the line. Grey: the piles there are. Blue: the new ones, with an arrow the way they lean. Red: they cannot be so; the line below says why. |
| **Heads** | *One by one.* From the pad's middle: across the line, then along it. A click on a head takes it out. |
| **Number** | *In a row, in a ring.* *needed* |
| **First head**, **Last head** | *In a row.* A third click on the plan begins anew. |
| **Spacing** | *In a row.* From middle to middle. Not given: spread evenly between the two heads. Given: from the first head towards the last. |
| **Radius**, **Begins at** | *In a ring.* Round the pad's middle; the first head clockwise from ahead. |
| **Leans by** | Off the upright. Not given: upright. |
| **each away from the pad's middle** | Each leans straight outwards. Else **Leans towards**, one way for all. |
| **Values of** | The length, hole, bar, casing and all else as in a row there is. Only where there is one. |
| **Name** to **Bar** | What all the new piles have; as on the page Measures ([micropiles](#make-or-edit-a-foundation)). An entry of the [library of parts](#the-library-of-parts) gives what it has; only what is typed beside it is the pile's own. |
| **Yield strength of the bar** to **Elasticity of the grout** | What the steel and the grout carry, and how stiff they are. They can stay empty: what then is not calculated, the hover of each says. |
| **Add: Casing** | A steel tube round the upper part of every new pile. How far down it goes is always typed, also with an entry of the library. |
| **Add** (Enter) | Writes them. Greyed until the heads, the length and the hole are there; its hover says what is not. |
| **Cancel** (Escape) | Nothing changes. |

**Keys:** **Alt** held: clicks without steps. The steps are those of [Drag a size](#drag-a-size).

**Good to know:**

- **Nothing is proposed**: no number, spacing, lean, length, bar or strength. What the piles still need (the bond
  length, the bar, the wall of a casing begun) is listed in the window, and stays *needed* on the page Measures.
- The plan is the pad of the leg ahead on the right. The other legs get the same piles, mirrored: what leans outwards
  there leans outwards under every leg.
- Piles that lean each another way are rows of their own in the file, all with the values typed here. Changed later, on
  the page Measures, they are changed row by row: so give the strengths and the casing here.
- **Undo** takes back all of them in one step.

### Set bars

![The window Set bars over the 3D view: the pad's upper bars and the chimney's bars drawn in the concrete seen through, the fields for cover, number and diameter](../images/foundations-app-bars.png)

**What it is for.** Reinforcing bars put into the concrete behind a face you click.

**How to use it:**

1. Click **Set bars…** over the 3D view.
2. Click a face: the chimney, the pad's lower or upper half, the block, a beam. The face under the pointer is orange.
   Or pick it in the window.
3. Type the cover, the number or the spacing, and the diameter. The bars are drawn as soon as all of these are there.
4. Click the next face, if you like.
5. **Apply**.

| Control | What it does |
|---|---|
| **Chimney**, **Pad, below**, … | What the fields are for. Only what the foundation has. In a foundation of beams **Corner, below**. |
| The fields | As on the page Measures ([the steel inside](#the-steel-inside)). |
| **Across as along**, **Above as below** | Copies one layer of the pad to the other. |
| **Apply** (Enter) | Writes the bars of all faces set. Greyed until all is there that they need; its hover says what is not. |
| **Cancel** (Escape) | Nothing changes. |

**Good to know:**

- **Nothing is proposed**, and no least reinforcement of a standard is checked here: that is for a design code's plugin
  after **Run**.
- Bars there already are shown in the fields, and changed.
- Bends, hooks, laps, starter bars and strengths are on the page Measures.
- Red bars run into something else; [the steel inside](#the-steel-inside) says into what.
- **Undo** takes back all of them in one step.

### Drag a size

![A pad under a leg of the tutorial's pylon, its side being dragged in the 3D view: the orange square on its face, its value beside it, the field on the left with the same value](../images/foundations-app-drag.png)

**What it is for.** A size changed where it is seen, in the 3D view or in the Section,
instead of looked for among the fields.

**How to use it:**

1. Open the page **Measures**. Orange squares stand on the faces that can be moved. (On
   the other pages there are none: a drag turns the view there and changes nothing.)
2. Move the pointer over a square: it says which size it is and what it is now.
3. Drag it. The drawing and the field follow. Let go: that is the value.
4. Or **click** it: a small field opens there. Type the exact value and press Enter.

| What has a square | Where |
|---|---|
| Pad, slab, block: along and across the line, depth, height of the pad | Its sides, its underside, its top |
| Above ground | At the surface under the foot |
| Chimney, pole, hole of a pole | Its side. A pole as thick as the structure's has no size of its own here |
| Beams: width, height, underside | Their faces. Where [the beams are the foundation](#a-foundation-of-beams) the corners go along; a corner pulled by a square of its own becomes wider |
| Micropiles: length, and the lean where **Leans towards** is given | The toe, and a point on the first pile of the row |

| Key, option | What it does |
|---|---|
| **Drag sizes in steps of** | On the page **Measures**: 5 cm to begin with; 0: to the mm. A lean goes in whole degrees. Kept between two starts. |
| **Alt** held | Without steps: to the mm, a lean to a tenth of a degree |
| **Escape** | While dragging: the size is what it was. In the small field: nothing is written |
| **Enter** | In the small field: written |

**Good to know:**

- **All feet stand on one type**: the squares are shown at the foot nearest to the
  pointer, and the other feet follow, mirrored.
- **A drag stops where the foundation could no longer be** (a pad higher than it lies
  deep) and says why. In the small field such a value is not taken, and it says why too.
- The value is written in the unit that stood there: `2400 mm` becomes `2450 mm`.
- A size seen end on has no square; turn the view, or use the Section.
- Its id and name stay as they are: where they say a size, change them too.
- **Undo** takes back a whole drag, or a value typed there, in one step.
- Nothing is calculated for it: a result shown before is out of date until **Run**.

## The steel inside

How the leg or the pole is held in the concrete, and the bars. Built, in active development (not
approved yet): **it is defined, drawn and counted; of what holds the leg the
[forces](#how-the-leg-is-held) are calculated.** Nothing here says that the steel is enough.

![The page Measures of an invented footing: the bars of its pad typed in, the four pads in the 3D view seen through with the stubs, cleats and bars in them](../images/foundations-app-steel.png)

On **Measures**, each part is added with **Add: …** and can be left out:

| Part | What is asked |
|---|---|
| **Stub of the leg** | The leg's own profile, read from the structure, or a name of the section library. Its length in the concrete, on with the leg's slope or straight down, a plate at its end. **Cleats**: profile, length, on which flange, depth, how many below each other, bolts. **Bond counted on**: empty, the cleats and the plate carry all, which is the safe side. |
| **Base plate** | Rectangular or round, thickness, grout. **Anchor bolts** in rows, on a circle or one by one; length in the concrete; held at the end by a plate, a nut or a hook. **Shear key**. |
| **Bars of the chimney**, **of the block** | Cover, grade, upright bars by number (8: one in each corner of a square and one on each side), a bent end at the bottom, a bend or a hook at the top, starter bars out of the pad, the radius of the bends, links by spacing; of a block [the laps](#laps-along-the-bars). |
| **Bars of the pad** | Four layers: below and above, along and across the line, by spacing or number, with bends or hooks at the ends and their radius; [the laps](#laps-along-the-bars). |
| **Bars of the beams** | Upper and lower bars, links, how far they go on into the footings, bends or hooks there, which beams' bars lie over the others' where they meet; [the laps](#laps-along-the-bars). |
| **Rings round the heads of the micropiles** | Number, diameter, height, spacing. |
| **Steel** | Its density, for the weights. A new foundation starts with 7850 kg/m³, the usual density of steel, written into its file: change it where yours differs. An older file without one stays as it is; **Add: Steel** starts with the same value. Its **modulus of elasticity**, with the one under **Concrete**: for the stresses in [concrete and bars](#what-the-concrete-and-its-bars-take), and for a base plate that opens on one side. |

- **Copy.** **Across as along** gives the bars across the line the values of those along it,
  **Above as below** the upper ones those of the lower ones; **Below as above** in a beam.
- **Lengths are in mm** when a number is typed alone.
- **Empty means not given.** Nothing but that density is filled in: what lacks a measure is not drawn, not counted,
  and named below the form. A foundation with half its steel can be saved and calculated.
- **Bent ends.** Their length is from the last corner. **Turned** says *a bend*, square to the bar, or *a hook*,
  back beside itself. The **radius of the bends** is that inside them: with it the bars are drawn round and counted
  as long as they are; without it they are sharp in their corners, a little too long, and a hook is not drawn.
- **Strengths** are asked beside each grade: the **yield strength** of bars, stub, cleats, plate and bolts, the
  **tensile strength** of bolts, and under **Concrete** its compressive strength and the **largest aggregate**. Give
  them as the grade's document says, or as tested: nothing is worked out from the grade's word. They go
  to [a design code's plugin](#judged-by-a-design-code) as they stand. The calculation itself reads only that of a cleat.
  Where a stub or a cleat has none, the plugin gets the one its profile has in the section library, marked as the library's.
- **Starter bars** stand out of the pad inside the upright bars, which then start on the pad: give how far up
  they go beside them.
- **What cannot be is refused at its field**: a stub longer than the concrete is deep, a cleat
  below the stub's end or wider than its flange, bars that do not fit side by side, 6 bars round a
  square, bolts outside their plate.
- **What only shows once it is laid out is said at its table, in orange**, and does not stop
  anything: a clash, less concrete over a bar than the cover given, a cover less than the bar's
  diameter, a cleat that stands out of the chimney.
- **A stub needs the structure's legs to have a section** (level 3), or its name typed in.

![Below the form: a clash of upright bars with upper bars of the pad, the concrete over each kind of steel, the quantities by bar, by diameter, the other steel and the concrete](../images/foundations-app-quantities.png)

**What the steel inside comes to**, below the form:

| | |
|---|---|
| **Clashes** | Which kind runs into which, how often, how deep at most and where. More than 1 mm; bars tied to each other touch. |
| **Concrete over the steel** | The least for each kind, by geometry. |
| **Quantities** | All feet together: bars with number, length and bends; steel by diameter and grade; stubs, cleats, plates, bolts; concrete and formwork. What is not in it is listed. |
| **Quantities (CSV)…** | The same tables for a spreadsheet. They are in the report too. |

**Steel inside** over the 3D view and in the Section shows or hides it. Shown, the concrete is seen
through; red is what clashes. In the Section all of it is drawn as if the concrete were glass, also
what lies before and behind the cut, with its sizes beside it. On ground that slopes, the chimney of
a foot down the slope is longer, and its bars and links with it, in the quantities too.

![The Section through one footing on an invented hillside, its layers and water as they lie: the stub with its cleats, the uprights and links of the chimney, the four layers of the pad, each with its size](../images/foundations-app-steel-section.png)

To try it: `examples/foundations/pad-with-stub.ohlfo` under a pylon and
`block-with-anchor-bolts.ohlfo` under a pole, both invented.
[Every field in the file](foundations.md#the-steel-inside), [how it is laid
out](../theory/foundations.md#the-steel-inside-laid-out-and-counted).

### How the leg is held

Once a stub or a base plate is given, **Run** also says what holds the leg takes, in a table of its
own under the one of the ground: **How the leg is held in the concrete**.

![The table of the leg's hold under that of the ground, its first row clicked: in the 3D view the cleats with the largest pressure on the concrete are magenta](../images/foundations-app-hold.png)

| Row | The most of |
|---|---|
| **Pulled: the stub's cleats and plate**, or **Pulled: the anchor bolts** | The pressure of a cleat on the concrete; the pull in a bolt |
| **Pulled: the concrete over it** | The pull of the concrete over the cone that would break out |
| **Pushed: …** | The pressure of the cleats, or under the base plate |
| **Across: …** | The shear of the stub where it enters the concrete, of a bolt, or the pressure of the shear key |
| **Anchor bolt by a face: against published tests** | The most pulled bolt over what bolts in tests held in the mean. Needs the concrete's **compressive strength**; for comparison only |

- **Each row is the foot and the load case with the most**, the state of the feet in the load case's
  name where they give. With **The feet give** ticked, the load cases with a foot *at its resistance*
  are among them: the ground is not judged by those, but its leg then pulls with all the ground holds. **What it is** names the value. **Every foot** under it
  has the others.
- **A click** marks the piece that takes the most, or all that take as much, in magenta in the 3D
  view and in the Section, which goes to its foot, and draws the loads of that load case. Below the
  table are the values with it: forces of cleats and bolts, the strip a cleat presses with.
- **These are forces and stresses, no verdict**, without any factor. What concrete, cleats and bolts may
  take is a design code's: see [judged by a design code](#judged-by-a-design-code).
- *No answer in n load cases*: the base plate opens on one side there. Give the modulus of elasticity
  under **Steel** and under **Concrete**.
- *Not calculated* names what is missing: a stub without anything that holds it, a cleat without
  a length.
- **The strip a cleat presses with** needs the yield strength of its steel: the one given for the cleat, else
  that of the section library.
  Without one the whole leg is taken, which is said to be too favourable.

The report has every load case and foot, with the force of every piece in the governing one and how
much concrete is beside it.
[How it is calculated and what it leaves out](../theory/foundations.md#how-the-leg-is-held-in-the-concrete).

![The Section with the governing cleats in magenta among the bars](../images/foundations-app-hold-section.png)

### What the concrete and its bars take

Once bars are given, or the pad stands on micropiles, **Run** adds a second table of the same kind: **What the concrete and its bars take**.
It needs the **modulus of elasticity** under **Steel** and under **Concrete**. Without them the
forces are given, and the stresses are said to be missing.

![The second table, the row of the pad's upper bars clicked: in the 3D view those that take the most are magenta, with the loads of its load case on the foot](../images/foundations-app-sections.png)

| Row | The most of |
|---|---|
| **Chimney: its upright bars**, **Chimney: pressed**, **Chimney: shear** | The pull of an upright bar; the pressure on the concrete; the pull of a link that takes all the shear |
| **Pad: its lower bars**, **Pad: its upper bars** | The pull of a bar under the bending beside the chimney. The upper ones are pulled where the leg pulls the footing up |
| **Pad: shear beside the chimney**, **Pad: the chimney through it** | The shear over the depth to the bars, at the chimney's face and round it; also in sections that end at [the pad's edges](../theory/foundations.md#the-chimney-beside-the-pads-edges) or at [the free edges of wide beams](../theory/foundations.md#the-chimney-through-a-corner) |
| **Pad: a pile through it** | The shear round the head of a pile that is pushed up through the pad or pulled down out of it, also in sections out to [the pad's edges](../theory/foundations.md#a-pile-through-the-pad) and round several heads together, with its mean over the section beside it. Where some of the piles push and others pull it can be many times the mean, far on the safe side, and says so. It needs no bars. How far the head goes into the pad is not known: the whole height counts, and the shear per metre is given beside it for the height there is |
| **Chimney: its bars held in the pad**, **… beside the starter bars**, **… beside what holds the leg** | The bond the bars need there: [the ends of the bars](#the-ends-of-the-bars) |
| **Pad: its lower bars held beyond the chimney**, **… its upper bars …** | The same of the pad's bars |
| **Block: its upright bars**, **Block: pressed** | The same as a chimney, at its largest moment in the ground |
| **Block: shear**, **Block: its bars held in it** | The pull of a link that takes all the shear, and how deep; the bond the bars need below and above the largest moment. [Below that moment the shear is often larger than the force at the top](../theory/foundations.md#a-block) |
| **Beams: their bars**, **Beams: shear, twist and links** | One row for all four beams; which one and where in it stands below the table |
| **Beams: their bars held in the footings** | The bond of a beam's bars over **Into the footings** |
| **… along their laps** (pad, block, beams) | The bond the bars need where two pieces lie beside each other: [laps along the bars](#laps-along-the-bars) |

- **A click** marks the bar pulled most in magenta, or all that take as much. Below the table are the
  bending moment, the force and the shear with it.
- **The pad bends under the pressure the ground's results give**, not under a pressure of its own.
- **No bars in a part**: the pull of the concrete itself is given, which can crack at once.
- *No equilibrium found*: the bars given cannot hold that load at all.
- **These are stresses, no verdict** (that is [a design code's](#judged-by-a-design-code)), and too
  favourable in what they leave out: cracks, loads that come and go.

![The Section along the line with the same upper bars in magenta](../images/foundations-app-sections-section.png)

The report has a table of the forces along chimney and pad for the governing load case.
[How it is calculated and what it leaves
out](../theory/foundations.md#what-the-concrete-and-its-bars-take). To try it with beams:
`examples/foundations/tie-beams-with-bars.ohlfo` and `closed-frame-with-bars.ohlfo`, invented. In the closed frame the beams' bars go through the corners (**Into the footings**: up to the
far side), and the uprights stand on the lower ones (**Into the corner**).

**A wide beam has no pad below it.** The rows then say **Corner: …** in place of **Pad: …**. It is the corner under the leg: how it bends at the chimney's face, with what the beams' ends bring and with their bars that run
through it. Across a pair of feet no bars of the beams go; the pull of the concrete is given there. [Theory](../theory/foundations.md#beams-that-are-the-footing).

#### The ends of the bars

A bar holds only where it has length enough behind the place that needs it. Each of these rows says **how much
bond the concrete has to give**, in MPa, over the length the bar has there. The program knows no limit for it: that
is [a design code's](#judged-by-a-design-code).

![The row of the chimney's bars held in the pad clicked: the pull of the bar, the bond it needs along its straight part and with its bent end, and the bar in magenta](../images/foundations-app-ends.png)

- **Below the table** stand the bar's pull, how much of it is without the shear, the straight length beyond the
  section and the bent one, and the bond needed over both. The first counts the straight part alone, the safe side.
- **More length, more bars or thicker ones need less bond.** A bend or a hook lowers the second value only.
- *No answer*: the bars end at the section itself, or the cone over the stub or the bolts goes out above their
  ends. What would help stands with it.
- [How it is calculated](../theory/foundations.md#how-the-bars-are-held-at-their-ends).

**Where two beams meet**, the bars of one go over those of the other. **Lie over the others** under **Bars of
the beams** says which: those along the line or those across it. The other beams' upper bars then lie one
bar lower, and these beams' lower bars one bar higher, with the links and the cover as they are. Without it
all lie at the same height and are shown as clashes. The stresses are found with each beam's own bars.

On a slope the push of the ground uphill is in all of them, with it and without it, whichever is worse; the demand
beside them stays the structure's load alone ([why](../theory/foundations.md#on-a-slope)). What it does to a beam between
its footings is in the largest forces, not in the drawn moments; a line under the result says how much.

![Four footings tied by beams with their bars, the most pulled bar of a beam in magenta](../images/foundations-app-sections-beams.png)

**How long it takes:** a fraction of a second more. Measured on the tutorial's pylon under 100 load cases: 0.05 s
with stub and bars instead of 0.01 s; with beams 0.9 s instead of 0.7 s, on a slope 2.1 s instead of 1.4 s.

#### Laps along the bars

Built, in active development (not approved yet). Bars come in limited lengths, and a longer one is made of pieces that lie
beside each other for a way. On **Measures**, under the bars of a pad, a block or the beams:

| Field | What it does |
|---|---|
| **Longest piece** | Bars longer than that are lapped, shorter ones not. |
| **Lap of two pieces** | How far the pieces lie beside each other. The bond needed along it is calculated. |

| Given | What the result says |
|---|---|
| nothing | *nothing is said of laps*: every bar is one piece. NOT ON THE SAFE SIDE where it is lapped. |
| the longest piece alone | Bars longer than it have to be lapped, and nobody said how far: NOT ON THE SAFE SIDE. If none is longer, none is lapped. |
| the lap alone | The bond, with every bar taken as lapped. |
| both | The bond along the laps of the bars that are longer. |

![The row of the pad's lower bars along their laps clicked: the bond needed along the lap, the pull of the bar and the lap below the table, the bar in magenta](../images/foundations-app-laps.png)

- **Where the laps are is not asked.** The bond is that of the place where the bar pulls most: the safe side.
- **No verdict.** The row says what the lap has to hold and how long it is. How long it must be is a design code's, and it
  stays NOT ON THE SAFE SIDE until one has judged it. None does yet.
- **The quantities** count the laps: a bar's length there has them in it. With one of the two fields missing they are not
  counted, and that is listed; with neither, nothing is said of them there. In 3D the bars are drawn in one piece.
- **Under a slab** the row is **Inside the concrete, slab: its bars along their laps**, with a value for each of its four layers.

### A slab under all legs

*Built, in active development (not approved yet).* With the modulus of its concrete given (page **Measures**, *Concrete*) **Inside the concrete, slab: how it bends on the ground** has, per load case:

| Value | What it is |
|---|---|
| **m+x**, **m+y** | The moment per metre for the lower bars, across and along the line; the twisting one is in it |
| **m−x**, **m−y** | The same for the upper bars: between the legs, and where legs pull |
| **q** | The shear per metre round a leg, at its chimney's face |
| **v** | The shear per metre in the slab, its height away from every chimney |
| **σ** | The largest pressure on the ground |
| **share of the slab that lifts** | Where the ground does not press |
| **σs+x**, **σs+y**, **σs−x**, **σs−y** | With its bars given (`[slab.pad_bars]`) and both moduli: the pull in the lower and the upper bars, across and along the line |
| **σc**, **τ** | The largest pressure in the slab's concrete, and **q** over the least depth to the bars |

Two more rows with its bars and both moduli given: **Inside the concrete, slab: its bars at their ends**, and with
the lap given **its bars along their laps**. Each has the bond the bars of the four layers need, **τ_b+x** to **τ_b−y**, in MPa. Longer or
thinner bars at closer spacing need less.

The report draws the four moments over the plan of the slab, for the load case that governs: where it bends most, and
where hardly at all.

![The report's drawing: the slab seen from above four times, for the lower bars across and along the line and the upper ones, darker where it bends more; the lower ones are dark at the two pushed legs, the upper ones between the legs](../images/foundations-app-slab-moments.png)

Below the values stands where each is largest and with which ground: soft, stiff, or soft under one half. Give a highest stiffness of the layers (`stiffness_upper`), else only the soft end is
calculated. What it needs to hold is for a design code: until one judges it, the outcome is no pass. [How it is calculated](../theory/foundations.md#how-a-slab-bends).

### Judged by a design code

Built, in active development (not approved yet). A design code picked under **Check by** can judge these
parts too, each by itself. Its factors on the loads and on the ground then reach the forces in cleats,
bolts and bars, as they do the ground's.

![A design code with invented rules has judged the parts inside: not kept for the bond of the chimney's bars in the pad, that bar magenta in the 3D view](../images/foundations-app-judged-inside.png)

- **A row per part** under **Every clause**: the part, its usage, *kept* or *NOT KEPT*. The table above it
  has the worst of each foot. **A click** marks the pieces the row is of, in magenta, with the loads of
  its load case.
- **Not judged by this code: …** in the outcome's line names every part you defined that the code has no
  rule for, the beams between footings like the others. Where a code judges only some of a part, what is
  left stands behind it: *the bars of the chimney (its upright bars)*. Such a part is **not shown to
  hold**.
- **The ground or the micropiles named there** make it *NOT JUDGED*, no pass: the code looks at the concrete alone, or leaves
  out a way they can fail (*Sliding on the base*, *Piles: steel and grout*). Look at them by another code, or by hand.
- **Beams left out** are also said **NOT ON THE SAFE SIDE**: how the footings share the loads is only
  right with beams that hold. Safe once somebody has shown that they do.
- **On a slope** the push of the ground uphill is in what chimney, pad, block and beams take, with the code's
  factor on it. The list **NOT ON THE SAFE SIDE** names it. A slab's chimneys get half of it each, and the beams
  the most it can bend, shear, stretch and twist them by: both more than there is.
- The two tables further down stay as they are, without factors, so their numbers differ from those a code
  judges.

**No design code with rules for concrete and steel comes with OpenOHL yet.** To see how it works there is
an example plugin with **invented** factors and limits,
`plugins/examples/foundation-check-example`. It is no norm: what keeps its rules can still fail.

## The library of parts

Concretes, reinforcing steels, micropiles and anchor bolts are kept once, with their values and where
those come from, and the foundations name them (2026-12-24, built, in active development, not approved
yet). Correct a value in one place, and every foundation that names the entry has it.

### Name an entry in a foundation

![The micropiles and the concrete of an invented foundation, each with its row Entry: the entry it names, and the entry's values grey in the fields below](../images/foundation-entry.png)

1. Open the foundation's **Measures** (**Edit**). The tables *Concrete*, the bars, *Micropiles* and
   *Anchor bolts* begin with the row **Entry**.
2. Pick an entry. Its values stand grey in the fields; its origin is said beside it.
3. Fill in what is this foundation's own: how long, how many, where.

| In a table with an entry | What it does |
|---|---|
| Typing over a grey value | An own value of this foundation. It wins, and is said everywhere: "grout strength 25 MPa, this foundation's own; the entry says 30 MPa". |
| **Back to …** | The entry's value again. |
| **Library…** | The library, at this entry. |
| **Make an entry…** | The values typed here are written into the library, and the foundation names them. Asked are an id, a name, where the values are from and the document. If an entry with the same values is there already, it can be named instead. |
| **Write the values in** | The entry's values into this file, its name out. The foundation can then be passed on alone. |

The bolts of cleats and the steel of plates are named the same way; they come from the
bolt library and the cross-section library of the structures.

**A value an entry does not have is missing**, and is asked for in the foundation: nothing is filled in.
Steel lost to rust is this foundation's own: type the bar's area and the casing's wall that are left.

### The library itself

**Foundation parts…** in the menu File, **Library…** at an entry, or in OHL-Design Project › Structures ›
**Foundation parts…**.

![The library of foundation parts with invented entries: the lists on the left, one micropile with the foundation that names it, its section drawn to scale and its fields](../images/foundation-parts.png)

On the left the entries by list, below them, grey, those **offered**: by plugins, by a file you open, by
the [libraries to start with](#concretes-steels-micropiles-and-anchor-bolts-to-start-with), by the
program's examples, which say *invented*. On the right the entry: who names it, its drawing, its values.

| Control | What it does |
|---|---|
| **Search** | Entries with all the words: id, name, value, document. |
| **New…** | An empty entry of one of the four lists. |
| **Take into the library** | A copy of the entry offered, with where it was taken from. It stays as it is when the plugin changes; the page says so if the plugin's is another one by now. |
| **Take all** | Those of one plugin or file that the library has not. |
| **From a file…**, **Export…** | The entries of another library offered; a copy of this one to pass on. |
| **Copy**, **Remove** | Of the entry shown. Removing one that foundations name is asked first. |
| **Save** | Writes the library (`FoundationParts/*.ohlfparts`). If entries that foundations name are another one or gone, it says which foundations are concerned and asks. |
| **Back** | To where you were. Changes stay until saved. |

- **After a change** the results of the foundations that name the entry are out of date, and no others.
  The table of a line says why: *changed since: concrete … of the library*.
- **`origin`** says what a value is worth: *class of a standard*, *data sheet*, *test*, *typical value*,
  *assumed*, or an invented *example*. **The examples are for no real foundation.** Nobody has confirmed
  the last three: every result with one is **NOT ON THE SAFE SIDE**, as the real values can be lower,
  and names the entry. It is safe once a data sheet, a test or a standard gives the values and the entry
  says so. The panel, the table of a line and the report say it, and OHL-Design where the
  [structure stands on it](tools-structures.md#foundation-and-ground) and in its
  [bill](bom-and-cost.md#foundations).
- **The area of a bar is the one of its data sheet.** Of threaded hollow bars it is less than the ring
  between their diameters; without it a hollow bar is refused.
- **Stated loads** of a data sheet are shown and handed to the design code. They never replace what is
  calculated.
- **The classes of SIA 262:2013** (concrete C12/15 to C50/60, bars B500A to B700B) are offered by the
  plugin *sia263* that comes with OpenOHL: the characteristic strengths, without any factor. The
  stiffness of the concrete is not in a class (clause 3.1.2.3.3): type it.

### Concretes, steels, micropiles and anchor bolts to start with

*2026-12-25, built, in active development, not approved yet.* Four libraries of common classes and sizes from
free data come with OpenOHL (`libraries/start/foundation-parts`). They are offered on the page by name, before
the invented examples; **Take into the library** or **Take all** copies them, with where they were taken from.
Nothing is taken by itself, and what a library holds already stays as it is.

| Offered as | Entries | From | Left empty |
|---|---|---|---|
| **European concretes** | C12/15 to C50/60, `en-c30-37` … | EN 1992-1-1 table 3.1, as in Blueprints (MIT licence) | the stiffness: it depends on the aggregate; the note gives the mean one |
| **European reinforcing steels** | B400, B500 (A, B, C) and B550 (A, B), `en-b500b` … | EN 1992-1-1 annex C, as in Blueprints; the diameters from a published list | the tensile strength: the source gives its least ratio to the yield strength only |
| **FHWA micropile parts** | 9 solid bars, 7 casings, `fhwa-bar-32-g420`, `fhwa-casing-177.8x12.65` … | FHWA-SA-97-070, June 2000, tables 4-2 and 4-5 | everything but the bar, or the casing: drill hole, grout, the other part, stiffness |
| **metric anchor bolts** | M20, M24, M30, M36 of the classes 5.6 and 8.8, `m24-8.8` … | EN 1993-1-8 table 3.1, as in Blueprints | the embedded end and the length |

> **Compare every value you use with your supplier's before a real design.** Every entry rests on *one source
> only* and says so. The micropile parts are American sizes and steels of the year 2000.

- **Strengths are characteristic or minimum values, no design code's factor is in them.** The design code's plugin
  puts its own on.
- **Checked** (2026-12-25): the anchor bolts' areas by the thread's formula, within 0.2 %; the casings' areas in the
  table by their sizes, within 0.4 % (one that did not fit was left out); the bars' strengths are the table's
  loads over its areas, rounded down. Three casings' loads in the table fit a higher strength than it states: the
  lower is taken. The concretes and reinforcing steels were read once.
- **Not there**: American concretes, reinforcing bars and anchor bolts (F1554): their strengths rest on one
  source that was not checked against another. Hollow bars: makers' values, of which no source may be passed on. Take
  them from the maker's data sheet.

### A foundation goes to another library

A foundation can be used for a structure of another folder (**Use for**), or saved to somewhere else (**Save
as…**). Where the library there lacks an entry it names, or has another one under the same id, the window
**Entries the foundation names** asks first (2026-12-25, built, in active development, not approved yet).

![The window Entries the foundation names, with invented values: a micropile the library there lacks, to be brought along, and a concrete that is there with another strength, both values side by side](../images/foundation-carry.png)

| Choice | What it does | Offered |
|---|---|---|
| **Bring it along** | Writes the entry into the library there. | where the library lacks it; chosen already |
| **Take the one there** | The foundation takes the values of that library: its results change. | where one with this id is there |
| **Bring it along under another id** | Writes it there under the id typed, which the foundation's copy names then. | where the id is taken there |
| **Write its values into the foundation** | The copy has the values itself and names no entry. | where the foundation is copied or saved |
| **Leave it** | Nothing. The foundation cannot be calculated there until the entry is added. | where the library has none to take |

- **Nothing is written before Use it so or Save it so.** **Cancel** leaves everything as it was.
- **An entry that is there is never replaced**: other foundations may name it. Where the two differ, each value
  that does is shown, and one of the choices has to be made.
- **The file the foundation came from stays as it is.** Only the copy changes. Where the same file stands beside
  the structure already, its text stays too: the entry is brought along, the one there taken, or it is left.
- **Bolts of cleats and the steel of plates** are in libraries of the structures, which are not written from
  here. Write their values in, or add them there.

## Make or edit a ground

**New…** beside **Ground** starts one with a single layer and no value; **Edit**
opens the page **Ground layers** for a ground picked.

![An invented ground of soft clay over gravel: its fields, the water and the table of layers on the left, the Section with both layers, the water and a footing on micropiles on the right](../images/foundations-app-section.png)

| Control | What it does |
|---|---|
| **Values from**, **Document** | Where the values come from: a test, a ground report, records, a map or another place, a typical value, assumed. It holds for every value without an origin of its own. |
| The two boxes beside a value | An origin and a document of its own. |
| **Groundwater** | **found**: the depth of its highest level. **none found**: how deep it was looked for. Without it the water is taken at the surface, on the safe side. |
| **It slopes by**, **Underside slopes by**, **… falls towards** | For water or a layer that does not go along with the surface. Not given: as deep everywhere. `0 deg`: level. [Layers that slope](foundations.md#the-ground-ohlgr). |
| **Slope of the surface**, **It falls towards** | The steepest at the site. Ground falling away carries and holds less, and every method takes it off, whichever way the loads act. Not given: taken as level, and the result says so. |
| **Level downhill** | How far from the foundation's edge the ground is level before it falls away. Empty: the slope starts under it. [What it changes](foundations.md#the-ground-ohlgr). |
| **Level uphill** | How far from its edge the ground is level before it rises. Empty: it rises at once, as on a terrace cut into the slope. With **Level downhill** given too, the ground uphill pushes the foundation less. |
| **The surface along its fall** | For [the slope as a whole](#the-slope-as-a-whole) only. Empty: the line's terrain is taken, where there is one. **how far it goes on**: at the slope given, **Downhill** and **Uphill**. **points**: how far from the structure's middle and how high, uphill first, as `-20 m, 5 m; 9 m, -2 m; 17 m, -7 m`. Give points where it gets steeper below the foundation. |
| **Layers** | The table shows every value with its origin; a click on a layer opens it below. **Add a layer** puts an empty one below it. |

### Boreholes, one a column

Under the layers. With boreholes the depths and the water stand there, and the layers keep their values.

![Three invented boreholes typed in as a table, a column each, beside the Section: the loam and the clay run from one borehole to the next, and the clay ends towards the third](../images/foundations-app-boreholes.png)

| Control | What it does |
|---|---|
| **Make the depths a borehole** | The first one, in the structure's middle, with the depths the layers and the water have now. Its place and where it ended are yours to say. |
| **Add a borehole**, **Copy the borehole**, **Remove the borehole** | A column more or less, beside the one picked at its top. |
| **Place** | **from the structure**: metres right of the line and ahead of its middle. **by coordinates**: east and north, for a ground several structures stand on. All boreholes the same way. |
| **Height of the surface** | At every borehole or at none. |
| **… down to** | A row for each layer: the depth of its underside. The lowest one is the end of the borehole. Empty: *not there*, or *not reached*. |
| **Groundwater at**, **No water down to** | One of them. Neither: not known there, taken at the surface. **A dry hole**: give the depth it was dry to. From there down the ground is taken as wet all the same, because nobody saw below; that is the safe side. |
| **Date**, **Values from**, **Document** | When it was made, and where its depths come from. |

- **A layer named anew** is named anew in every borehole. Two layers cannot have one name.
- **What cannot be** is said below the table with the borehole's name.
- The Section draws the layers as they lie between the boreholes, and a borehole in the cut as an upright
  line with its undersides; one up to 5 m beside the cut has a broken line and says how far. The 3D view
  has those near the foundation. With boreholes by coordinates the ground is drawn once the structure is
  opened from its line.

[What the file holds, and what is taken between the boreholes](foundations.md#several-boreholes).

A value from a map, a typical one or an assumed one is **to be confirmed** at
the site: it is orange with these words here, in the Section and in every
result. A value not given is missing, not zero: a method that needs it is not
calculated and names it. [Every field](foundations.md#the-ground-ohlgr).

### Set boreholes

![Two boreholes set by clicks on the ground round the tutorial's pylon in the 3D view: the net of the surface, both boreholes with their undersides, and the window with their names, places and depths, a column each](../images/foundations-app-holes.png)

**What it is for.** Boreholes put where they are on the ground, by a click in the 3D view, instead of by the numbers
of their places.

**How to use it:**

1. Pick a ground, or make a new one, and name its **Layers** on the page **Ground layers**.
2. Click **Set boreholes…** over the 3D view. A net shows the surface of the ground.
3. Click where a borehole is. It gets a column in the window.
4. Type its name and how deep each layer goes; the water, the date and the document too, where they are known.
5. Click the next one, if you like, then **Apply**.

| Control | What it does |
|---|---|
| **Place** | **from the structure**: metres right of the line and ahead of its middle. **by coordinates**: east and north; greyed where no line says how the structure stands. All boreholes of a ground the same way. |
| The table | As on the page: [Boreholes, one a column](#boreholes-one-a-column). A place can be typed too. |
| **Take the last one back** | The last one set goes away. |
| **Apply** (Enter) | Writes all of them into the ground picked. Greyed until each has a name and a layer; its hover says what is missing. |
| **Cancel** (Escape) | Nothing changes. |

**Good to know:**

- **The net** has 5 m from line to line. It lies on the line's terrain where the structure was opened from a line,
  else on the plane of the ground's file. It goes 30 m to each side, farther once a borehole stands farther out:
  type the place of such a one.
- **A click goes in steps**, those set on the page Measures (5 cm to begin with); with **Alt** held to the mm.
- **The height of the line's terrain** is said beside the pointer and written nowhere. The height in the borehole's
  record is yours to type, at all of them or at none.
- **Depths the layers have already**, and the water's, go into the first borehole you set: with boreholes they stand
  there.
- **Nothing is proposed**: no name, no depth, no water. **Undo** takes back all of them in one step.
- Blue: set here. Brown: there before.

### Drag a layer's underside

![A ground of three invented boreholes in the Section, the underside of the loam at the second one being dragged down: its square under the pointer, the new depth beside it and that it is to be confirmed](../images/foundations-app-undersides.png)

**What it is for.** The depth of a layer changed where it is seen, in the Section, to try what another boundary does.

**How to use it:**

1. Open the page **Ground layers** and the **Section** beside it. Orange squares stand on the undersides of the layers.
   (On the other pages there are none.)
2. Move the pointer over a square: it says which depth it is and what it is now.
3. Drag it up or down. The Section and the field follow. Let go: that is the depth.
4. Or **click** it: a small field opens there. Type the exact depth and press Enter.

| Control | What it does |
|---|---|
| **Drag depths in steps of** | The depth itself lies on these steps: 5 cm to begin with, 0 for the mm. The same steps as on the page Measures. |
| **Alt** while dragging | Without the steps. |
| **Escape** while dragging | The depth stays as it was. |

**Good to know:**

- **With boreholes** each has its own squares, one for each underside it found; between them the layers follow. Only the
  boreholes in the cut, up to 5 m beside it. They mostly stand farther out than the drawing goes: tick **As far as the
  boreholes** over it, or take another **Foot**. The end of a borehole has none: it says how far somebody looked.
- **Without boreholes** the squares are on the left. The whole underside goes up or down by as much, sloping as it did.
- **To be confirmed.** A depth from a test, a report or records that is dragged is no longer what was found. The
  borehole's **Values from** becomes *assumed*, for its other values too, and every result says so. Set it back if
  the document does say the new depth.
- **NOT IN THE RESULTS without boreholes:** the file has no origin for a layer's own depth. The mark is then a comment
  behind the depth in the file (*dragged in the Section, to be confirmed*), and a result does not repeat it. **Make the
  depths a borehole** first, where it has to.
- A depth **typed** in the field gets no mark: that is how one copies what a report says.
- A drag stops at the next layer. One drag is one step to **Undo**; nothing is calculated before **Run**.

## The Section

**Section** opens a cut through the foundation as a tab beside the 3D view,
drawn to scale from the two files alone; nothing is calculated for it.
On the page **Measures** its sizes can be dragged here too ([Drag a size](#drag-a-size)), on the page
**Ground layers** the undersides of the layers ([Drag a layer's underside](#drag-a-layers-underside)).

| Control | What it does |
|---|---|
| **Across the line**, **Along the line** | The direction of the cut. |
| **Foot** | The foot it goes through. |
| **All feet in the cut** | The whole width, not that one foot. |
| **As far as the boreholes** | As wide as the boreholes up to 5 m beside the cut stand apart, and as deep as the layers go in them. Only for a ground with boreholes. |
| **The worst body of the slope** | Not a cut but [the body that slides first](#the-worst-body). Greyed until a run with **The slope as a whole** is there. |

- **The layers** have a number and a pattern each, so they are told apart
  without colour. The pattern says nothing of the kind of ground. Their values
  with the origins stand on the right; in a narrow tab only the numbers are drawn.
- **The water** is a line with a triangle. A broken line: none was found down
  to there. Not given: it says that the surface is taken.
- **Not counted** and **may be dug away** are broken lines at their depths.
- **Concrete** is grey, its width and height written in it where there is room. With
  **Steel inside** ticked the sizes of [the steel](#the-steel-inside) stand beside it instead.
  Piles that stand before or behind the cut, as raked ones do, have a broken
  outline.
- **What slopes** is drawn as it lies in the cut: the surface, each layer's underside, the water. The
  depths on the left, and those written with the layers, are below the surface at the foot; a layer that
  ends before it says *not under this foot*. The 3D view has the undersides as thin lines round the
  foundation. Not said where the surface falls to: it is drawn level, and a line says so.
![An invented hillside in the Section: the loam goes along with the surface, the clay under it ends on the left and gets thicker to the right, the water stands level, and the footing down the slope lies lower and has the longer chimney](../images/foundations-app-hillside.png)

- **A foot that stands higher** above a sloping surface than the others is drawn with a longer chimney;
  that is how it is calculated ([why](../theory/foundations.md#what-is-calculated)).

## Saving

Nothing is written into a file before you save.

| Control | What it does |
|---|---|
| **Save** (⌘S, Ctrl+S on the page) | Writes the changes into the file. A new one asks for its file. Greyed while a field does not read. |
| **Save as…** (Shift+⌘S on the page) | Writes another file, which is picked from then on. Where the library there lacks entries it names, [asks](#a-foundation-goes-to-another-library). |
| **Undo**, **Redo** (⌘Z, Shift+⌘Z on the page) | One step per field typed in, also after saving. |

- **All else in the file stays** as it was, byte for byte: comments, line ends,
  the order. A key the program does not know stays too, but the calculation does
  not take a file with one, and the page says which.
- **A crash or a power cut while saving** leaves the file of before or the new one,
  never half of one. (Where its folder takes no new file it is written directly,
  without this.)
- **An incomplete file can be saved** and finished later. The calculation does
  not take it before.
- **Others use this file**: where the same file was picked for other structures
  on this computer, the page names them and Save asks: **Save for all** or
  **Save as…**. Picks made on other computers are not known.
- **The file changed**: where another program wrote the file meanwhile, it is
  never overwritten unasked. **Take the file's** reads it (Undo brings yours
  back), **Overwrite** writes yours over it, **Save as…** keeps both.
- **Changes not saved** are asked about when another file is picked, and when
  the window closes or another structure is opened.
- **Run on changes not saved** is allowed, so that a foundation can be tried
  before it is written over one that others use. It is said beside Run, under
  the outcome and at the head of the report. Saved, the answer still holds and
  says it no more.

## In the 3D view

**Structure** and **Foundation** over the view show the whole of it or the feet close by;
**Front**, **Side**, **Top** and **Iso** turn it. Under the structure stand its blocks, pads,
chimneys, beams, slab, piles, a pole's end with its fill, all from the measures in the
file. The brown line is the surface of the ground, the blue one the groundwater
where its depth was given; both slope as the file says, or the line's terrain. Beams and a slab need four feet on the corners of a rectangle; else
they are left out here and the run says why it refuses them.

On the page **Measures** its sizes can be dragged here ([Drag a size](#drag-a-size));
**Add a foundation…** over the view sets a new one under the feet ([Add a foundation](#add-a-foundation)),
**Set bars…** puts bars behind a face you click ([Set bars](#set-bars)),
**Set boreholes…** puts boreholes where you click on the ground ([Set boreholes](#set-boreholes)).

![An invented pole in the ground: the hole's fill round it, the brown line of the surface, the blue one of the groundwater](../images/foundations-app-pole.png)

## Good to know

- **Which load cases.** With load cases made by a design code only those load
  the foundation, without the code's own factor ([why](foundations.md#load-cases-made-by-a-design-code)).
  Others in the load table and values typed by hand do not, and a line says so.
- **One type of foundation** stands under all feet. Another one per leg is not
  built.
- **Without *The feet give*** the structure is solved on feet that move no further than measured: NOT ON
  THE SAFE SIDE for a structure on soft ground, said in every answer.
- A run changes neither the structure nor the files picked.
- The same on the command line: [ohl-foundation](foundations.md).
- **Help › Libraries of others and their licences…** opens the list of what the program holds of
  others, each with its licence (`THIRD-PARTY-NOTICES.txt`; greyed out in a build from the sources,
  which has none until `tools/third_party.py` writes it).
