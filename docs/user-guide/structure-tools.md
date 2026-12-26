# OHL-Structure tools

*Built, in active development (not approved yet).* OHL-Structure, the
structure application, has a hotbar of tools at the bottom of its 3D
view, as OHL-Design does. This page explains how its tools are held and
used, and each tool: what it is for, how to use it, its options and what
to look out for — the 3D view's tools, then [the Detail view's
tools](#the-detail-views-tools) of a tower's joint. The window as a whole: [OHL-Structure, the structure
application](structure-app.md). OHL-Design's tools: [Tools](tools.md).

## Holding and using a tool

- **The hotbar**: nine slots at the bottom of the 3D view. A click on a
  slot or the keys **1–9** hold its tool; hover a slot for the tool's
  name, key and what a click does. An empty slot holds Select.
- **The strip above the view** names the tool held, its options (the
  snap grid, a string's length, the symmetry, where a joint is inserted),
  in grey what a click does, and a **User guide ↗** button opening this
  page at the tool. The Detail view's strip has the same.
- **Escape** lets go of the tool: Select is held again (with the Link
  tool, the point chosen is dropped first). Over the Detail view, Escape
  first goes back from a member to its joint. With a tool's window open
  (below) or the inventory, Escape closes that first; an open menu or list
  before all.
- **The inventory** — **E**, the **E** button beside the slots, or
  **Edit › Tools › Tool inventory**: every tool. Drag one onto a slot,
  drag a slot onto another to swap them, drag a slot into the inventory
  (or right-click it) to empty it. The slots and the slot held are kept
  for the next start. **E** or **Escape** closes it.

![The inventory: a sentence on what it is for, its User guide button, every tool](../images/structure-tools/tool-inventory.png)

**The tool windows.** A tool that asks something first opens a small
window (Delete, Edit's *Open in the Detail view?*, Add bolt's *New gauge
line?*). Each has the same shape as in OHL-Design ([The tool
windows](tools.md#the-tool-windows)): one plain sentence at the top with
a **(?)** for more and a **User guide ↗** button opening this page at
the tool; the window's action first in the button row, **Cancel** (or
**Stay**) last; **Escape** cancels; a deletion takes no Enter.
- **Edit › Tools** lists every tool by group — *Select and edit*,
  *Geometry*, *Body* — with its hotbar key; choosing one holds it.

With **Select**, **Move**, **Symmetry**, **Link** and **Move attachment
point** held, a click in
the view selects (Link: picks the point, then the joint); with the other
tools a click **acts** on what is under the pointer, or, on nothing,
where it meets the plane facing you through the structure's middle. A
drag turns the view (with Move held, a drag from a joint or point moves
it). A right-click opens the menu of what is under the pointer.

**Every change a tool makes is one undo step**: **Edit › Undo** (⌘Z;
Ctrl+Z on Windows and Linux) takes it back. The Geometry and Body menus
and panels have the same actions under the same names, on what is
selected.

**The default hotbar**, slots 1 to 9: Select, Edit, Move, Add a point,
One string below the point, Link, Add a joint, Add a member, Delete.
Two strings to one wire point, Insert a joint, Symmetry and Paint a member
wait in the inventory.

| Tool | Group | What a click does |
|---|---|---|
| [Select](#select) | Select and edit | selects (Shift + click: another; Shift + drag: a box) |
| [Edit](#edit) | Select and edit | opens where the object is edited (the Inspector; a tower's joint or member: the Detail view) |
| [Move](#move) | Select and edit | a drag moves a joint or point |
| [Delete](#delete) | Select and edit | deletes it with what goes with it, asked first |
| [Paint a member](#paint-a-member) | Select and edit | gives the first member's section and data to the members clicked after it |
| [Add a point](#add-a-point) | Geometry | an attachment point on the joint clicked, or at the top |
| [One string below the point](#one-string-below-the-point) | Geometry | a string below the point clicked |
| [Two strings to one wire point](#two-strings-to-one-wire-point) | Geometry | two strings from two points to one wire point |
| [Link](#link) | Geometry | links an attachment point to a joint |
| [Add a joint](#add-a-joint) | Body | a joint above the joint clicked, or where clicked |
| [Add a member](#add-a-member) | Body | a member between two joints clicked |
| [Insert a joint](#insert-a-joint) | Body | a joint inserted on the member clicked |
| [Symmetry](#symmetry) | Body | (the strip: the body's symmetry, Make symmetric) |

## Select

**What it is for.** Selecting joints, members, attachment points and
wire points, to see and edit them in the Inspector and the tables.

**How to use it**

1. Hold **Select** (slot 1, or Escape).
2. Click an object in the 3D view: it is selected (and its row in its
   table). **Shift + click** adds another, or takes it out again. A
   click on nothing clears the selection.
3. **Shift + drag** draws a box: every joint in it, and every member with
   both ends in it, is selected too. Escape while drawing gives it up.
4. Drag to turn the view.

**The whole of something.** With a member or a joint selected, **Edit ›
Select** (or a right-click, **Select**) selects at once:

| Choice | What it selects |
|---|---|
| **This panel** | the members between the two levels of the legs it is in, all round the body, with the horizontals of both levels; not an arm |
| **This face** | the members in the same face of the body, from the feet to the top. A leg lies in two faces: select a brace or a horizontal |
| **This arm** | what stands out beyond the legs and hangs together with it |
| **This group** | every member of the same group |
| **Everything above here** | every member at its height and above: the head |

![The 3D view after Edit › Select › This panel: the panel's legs, braces and horizontals and their eight joints in yellow, the rest of the body as before](../images/structure-tools/select-panel.png)

The joints at their ends are selected too. A choice that does not fit what is
selected is greyed out; point at it to read why. The legs are found by
following the steepest members up from the supports, so this works for
members drawn by hand as well as for generated ones, whatever they are
called; a structure with fewer than three legs has no faces and arms.

**Good to know.** Nothing moves with Select: joints and points move
only with the Move tool held.

## Edit

**What it is for.** Edit opens the place where the object clicked is
edited.

**How to use it**

1. Hold **Edit** (slot 2).
2. Click a joint, a member, an attachment point or a wire point:
   - it is selected, its fields are shown in the **Inspector** (brought
     to the front) and its row in its table;
   - on a **tower**, a joint or member first asks **Open … in the Detail
     view?** — **Open the Detail view** shows it there with its details
     on the left, **Stay** (or **Escape**) keeps to the Inspector. With
     the Detail view open already, it is shown there at once, not asked.

     ![The Open in the Detail view? window: the joint, Open the Detail view, Stay](../images/structure-tools/tool-detail-question.png)

**Good to know.** Edit itself changes nothing: the change is made in the
Inspector, a table or the Detail view (each one undo step). See [Joint
details](structure-joints.md#joint-details).

## Move

**What it is for.** Moving a joint, an attachment point or a wire point
by dragging it in the 3D view.

**How to use it**

1. Hold **Move** (slot 3).
2. Drag a joint or point: it moves in the plane facing you, snapped to
   the grid or onto a joint near the pointer.
3. Release: the move is made.

**Options (the strip).** **snap**: the grid a dragged (or added) joint
or point snaps to, m (5 cm at first; 0: none).

**Good to know**

- Members are not dragged; a drag elsewhere turns the view; a click
  selects.
- An attachment point on a joint stays on its joint: dragging it
  changes its offset (see [Attachment points, joints and the Link
  tool](structure-geometry.md#attachment-points-joints-and-the-link-tool)). A
  joint moved takes its points along.
- With a symmetry set, a joint moved takes its mirror images along.
- **Undo**: one step per drag.

## Delete

**What it is for.** Deleting a joint, member or point with whatever
cannot stay without it.

**How to use it**

1. Hold **Delete** (slot 9).
2. Click the object. The **Delete** window lists it with everything that
   goes with it (a point: its strings).

   ![The Delete window: what goes, Delete and Cancel](../images/structure-tools/tool-delete.png)

3. **Delete** deletes them all; **Cancel**, **Escape** or the window's ×
   changes nothing. The window takes no Enter.

**Good to know**

- **Delete** or **Backspace** deletes everything selected the same way,
  asked first; **Delete…** in an object's right-click menu too.
- With a symmetry set, the mirror images go along.
- **Undo**: one step.

## Paint a member

**What it is for.** Giving several members what one of them has: its
cross-section, class, buckling lengths, bolt grade and kind.

**How to use it**

1. Hold **Paint a member** (from the inventory or Edit › Tools).
2. Click the member to paint from. The strip names it.
3. Click the members that should be like it, one after another.
4. **Escape** stops.

**Good to know**

- Where a member lies, how it is turned about its axis and its group stay
  as they are.
- One use is **one undo step**, however many members were clicked.
- The results are out of date after it: run **Results**. The joints that no
  longer fit are named at the bottom of the window, as after
  [a paste](#copy-cut-and-paste).
- For many members at once, select them and use [Copy and
  paste](#copy-cut-and-paste).

## Copy, cut and paste

**What it is for.** Making something once and using it again, here or in
another structure: a joint's detail, a member end, a member's section and
data, a plate's thickness.

**How to use it**

1. Select what to copy (table below).
2. **⌘C** (Ctrl+C on Windows and Linux), or **Edit › Copy …**, or the
   right-click menu. The entry says what it takes: *Copy joint J10's
   detail*.
3. Select where it goes, in this structure or in another window's.
4. **⌘V** (Ctrl+V), or **Edit › Paste**.

![The Edit menu with joint J10 selected: Copy joint J10's detail, Cut joint J10's detail and Paste, each with its shortcut, then Keep as a detail…, Use a kept detail…, Delete selected… and Clear selection](../images/structure-tools/edit-copy.png)

| Selected when you copy | What is copied | Where you paste it |
|---|---|---|
| a joint | its detail: the connection of every member end there, its plates, the bolts where two members cross | opens the list of the joints it fits ([Use this detail at other joints](joint-layout.md#use-this-detail-at-other-joints)); with joints selected, only those are ticked |
| a member and its joint, or a bolt picked in the Detail view | that end: how it is held, the leg bolted, its bolts, gauges and distances | the ends of the members selected at the joint selected; what each bolts onto stays |
| a member | its cross-section, kind, class, buckling lengths and bolt grade | the members selected; their place, turn and group stay |
| a plate picked in the Detail view | its thickness and steel | the plate picked; its outline stays |
| several members | a part of the structure: the members, their joints, and the details of the joints all of whose members were taken | a click on a joint says where it goes: [Paste members](#paste-members) |

**Cut** (⌘X; Ctrl+X) is for a joint's detail, a member end and several
members: copied, and taken out as one undo step (members: asked first, as
**Delete selected**). The members and the joint stay, and a splice
stays too, as a copy does not carry it.

**Good to know**

- Nothing is written before **Use at n joints** when you paste a joint's
  detail; the other pastes are one undo step each.
- **A paste is not a check.** Bolts that hold at one joint may be too few at
  another: the results are out of date, run **Results** after.
- **What no longer fits is named.** Ends, members and plates are given what was
  copied at once; the joints they reach are looked at after, and a line at the
  bottom of the window names those where something is wrong that was not before:
  parts running into each other, a bolt too near an end or an edge, a leg that
  no longer lies on what it bolts onto. Click a joint to go to it, point at it
  to read what is wrong. The line goes with the next edit. Joints that the
  program laid out itself are laid out again and usually stay right.

![The bottom of the window after a paste: 1 joint no longer fits: J10, Close, and below it the message with The results are out of date: run Results](../images/structure-tools/no-longer-fits.png)

- The copy is a text; it can be sent or kept. A program older than the one
  that made it says so and pastes nothing.
- While you type in a field, or with text selected on the screen, ⌘C and ⌘V
  are the text's own.

## Paste members

**What it is for.** Building a panel, an arm or a bracing pattern once and
putting it down again: higher up, at the other side, or in another structure.

**How to use it**

1. Select the members: click them with Shift held, drag a box with Shift
   held, or **Edit › Select › This panel** (or face, arm, group).
2. **⌘C** (Ctrl+C), then **⌘V** (Ctrl+V), here or in another window.
3. Click the joint in the 3D view where the part goes. It is drawn there
   already; nothing is written yet.
4. Read what it makes and the lines under **To look at**.
5. **Paste n members**: one undo step. The new members are selected.

![The Paste members window over the 3D view: a copied panel drawn in green on top of the body at joint J30 before anything is written, stretched to the legs there, its four feet on the four joints](../images/structure-tools/tool-paste-members.png)

| In the window | What it does |
|---|---|
| **Put its joint … on joint …** | which joint of the copy lands on the joint you click. To start with, the copy's lowest joint. (Stretched: **Put it at the height of joint …**, as all its corners land) |
| **Turned by** 0°, 90°, 180°, 270° | the part turned about the vertical |
| **mirrored** | left and right swapped, before it is turned |
| **stretched to the legs here** / **as it is** | shown when the copy is a whole panel, or an arm, and the joint you click is on a leg of a four-legged body. An arm: see *The tip stays as far* below. A panel: Stretched: its four bottom corners go onto the legs at that height, its four top corners onto the legs at their next level, and everything between keeps its share of the way. The line below says the width and height before and after. At the top of a body the legs run on straight: this is how you build a tower upwards panel by panel |
| **The tip stays as far** from the body's axis / from its face | shown when the copy is an arm stretched to the legs here. Its root (the joints where it was joined to more than was copied: two side by side, or two over two) goes onto the two legs of the face it points out of, at the height you clicked and at the legs' next level. *From the body's axis* (to start with): the wire hangs as far from the middle of the line as where it was copied, and the arm becomes longer or shorter. *From its face*: the arm stands as far out of the body as before, and the wire hangs nearer or farther: look at the clearances. Each choice says both distances here. Every chord that ran straight to the tip runs straight to it again |
| **Make these panels ordinary members** | shown when a [generator](structure-body.md) made the bracing there: it would build it again across the pasted one, so nothing is pasted before this is ticked. See [below](#onto-a-generators-panel) |
| **In place of the n bracing members there** | shown when the panel there has bracing. On (to start with): those members go, with their connections, and the pasted ones take their place. They are **drawn red** in the 3D view until you press Paste, and those that have a joint detail or values set by hand are named with their number, as that work goes with them; the legs, the horizontals and arms stay. Off: they stay, and the pasted ones lie across them; one that is the same is not pasted again, so the details you gave it stay |
| **also at its mirrored places** | shown when the structure has a mirror symmetry: the part is put down at the other side too |
| **with the joints' details** | the plates, bolts and connections of the joints that were copied whole. Each is looked at in its new place, as [Use this detail at other joints](joint-layout.md#use-this-detail-at-other-joints) does; one that does not fit is left out and said |
| **keep the copy's sections** | shown when a group of the copy has another cross-section here. On: the pasted members keep theirs, in a new group. Off: they take the section that group has here |
| **To look at** | what was left out, and what you should look at |
| **Paste n members** | writes it, one undo step. **Enter** does the same |
| **Cancel**, Escape | nothing changes |

**What it does by itself**

- A joint that lands within 1 mm of one here **is** that joint. One that lands
  within 50 mm, but not on it, is said: it is not joined. So are the joints
  beside it that were joined to the rest where you copied them and land on
  nothing here.
- A member between two joints that have a member already is **not pasted
  again**, so nothing is doubled. One that would lie along another member is
  left out and said.
- Each cross-section is turned about its axis so that its legs lie where
  the turn or mirror puts them.
- The new joints and members get names of their own.
- A bolt grade (`[[bolt_grade]]`) that a pasted member names comes along when
  this structure has none of that name; one that is here stays as it is, and it
  is said when its strengths differ.
- **Not copied**: supports, points, strings, loads and splices.

**Good to know**

- **Nothing pasted counts as passing.** Run **Results** after.
- The pasted members count as made by hand: a generator that made the copied
  ones does not change them any more.
- A stretched panel has steeper or flatter braces, so its members and joints
  carry other forces than the copied ones.
- Pasted into another structure, the cross-sections and steels it lacks
  [come along](#into-another-structure).

![An arm copied from the level at 8 m pasted at 12 m, where the body is narrower: drawn in green before anything is written, with its root on the two legs there; the window says the width at the root and both distances of the tip for each choice](../images/structure-tools/paste-arm.png)

Clicked on a leg on the other side of the body, the arm is turned by 180° to
start with (the turn is shown chosen). Its attachment points do not come along:
a point of the structure within 1.5 m of the new tip, or left at the copied tip,
is named under **To look at**, so that no wire is left hanging without a word.

An arm that cannot be stretched says why: at the top of the body there is no
level for its upper chords (click the joint one level down); a tip that would
lie within the body; an arm whose tip is both wide and high, whose chords would
not stay straight (paste it **as it is**).

### Onto a generator's panel

A generator (**Body › Generators**) writes its panels again each time you change
its form, so a member pasted among them would lie across what it builds. With
**Make these panels ordinary members** it gives up the panels from the height
you clicked up to its top:

- Their members and joints **stay as they are**, with their names,
  cross-sections, groups and joint details.
- They **no longer follow the generator's form**: a new height, width or bracing
  there does not reach them. You change them one by one, or paste.
- The generator's panels **below stay its own**. Its panels stand on each other
  from the feet and are numbered in that order, so one in the middle cannot be
  given up alone without renaming those above.
- An arm or a peak generator goes on working: it looks for the joints of the
  body, whoever made them. One that would build something else after this is
  given up too, and named.
- The generator **takes no new panel on top** afterwards, as the names are
  taken: go on by pasting or drawing. The window says so beside the tick.

The window says how many panels, members and joints it is before you press
**Paste**. It is part of the same one undo step.

![The Paste members window over a generator's body: Make these panels ordinary members is ticked, the panels from 6 m up, 2 of 4, become ordinary; in the 3D view the pasted panel is drawn in green and the 8 bracing members that go in red](../images/structure-tools/paste-ordinary.png)

If a joint of the bracing taken out was in the middle of a leg, that leg stays
in two pieces; where nothing pasted holds the joint, it is named under **To look
at**.

### Into another structure

A structure names its cross-sections, steels and bolts; what they are is in the
libraries beside it. A copy takes them with it, and a paste compares each with
the libraries there. What happens is said before you press the button:

| In the other structure | What happens |
|---|---|
| the same name with the same values | used as it is |
| the same name with **other values** | the one there stays; the copy's comes along under a name of its own (`…-copy`), and the pasted members take it |
| no such name | it comes along |
| a bolt of the bolt library that is missing or not the same | written at the connection by its diameter, hole and grade; its strengths and head sizes do not come along, which is said |
| a bolt grade of the same name with other strengths | the one there counts, said |

What comes along is written into one file, `Sections/copied-sections.ohlsec`
beside the structure, with a note of the structure it was copied from: only on
the paste, only what the pasted parts use, never into a library you made. Every
structure in that folder can use it from then on. **Undo** takes back the paste
first; the next undo takes the file's change back. A paste made again finds the
section there and does not write it twice.

- A structure not saved yet has no folder: save it first.
- A structure whose cross-sections are read from another place (started with
  `--sections`) gets nothing written: add them there first. The window says so.
- A cross-section given only by its values in the structure file itself
  (`[[section]]`) does not come along; it is named.

![The Paste members window in another structure: cross-section EA-61x7 has other values here, which stay, the copy's comes along as EA-61x7-copy, written into Sections/copied-sections.ohlsec](../images/structure-tools/paste-along.png)

**Load cases** are copied in the load case editor
([the case buttons](structure-loads.md#load-case-editor)), a **pole** in its
panel ([Pole](structure-body.md#pole)); both are pasted there, or with ⌘V.

## Kept details

Built, in active development (not approved yet).

A joint's detail or a part you have made well once, kept as a file with a name,
to be used again in this structure or another: a panel with its joints, an arm,
the tip of an arm, a peak.

**How to use it**

1. Select one joint (its detail) or several members (a part).
2. **Edit › Keep as a detail…** (also in the right-click menu). Give it a name,
   a few words of description and tags; **Keep it**.
3. Later, here or in another structure: **Edit › Use a kept detail…**, pick it
   in the list, **Use it** (or double-click it). It is put down as a paste of it
   would be: a joint's detail opens the list of the joints it fits
   ([Use this detail at other joints](joint-layout.md#use-this-detail-at-other-joints)),
   a part opens [Paste members](#paste-members), where you click the joint it
   goes on.

![Keep as a detail: the twelve members selected kept as Second panel, with a description and the tags panel and body; the file it is written to is shown under the fields](../images/structure-tools/keep-detail.png)

| In **Keep as a detail** | What it does |
|---|---|
| **Name** | its name in the list, and the file's: `Details/<name>.ohlkd` beside the structure. **Keep it** is greyed while it is empty, or when a kept detail of that name is there |
| **Description** | a few words, shown under its name in the list |
| **Tags** | words to find it by, with commas between |
| **Keep it** | writes the file (nothing changes in the structure). Greyed for a structure not saved yet: details are kept beside it |
| **Cancel**, Escape | nothing is written |

![Use a kept detail: Second panel kept beside the structure first, then the three invented examples shipped — Arm level of the body, Leg joint, Peak — each with its kind and description](../images/structure-tools/use-kept.png)

| In **Use a kept detail** | What it does |
|---|---|
| **Search** | shows those with all its words in their name, description, tags or kind |
| the list | the details kept beside this structure, then the examples shipped with the program. Each: its name, what it holds (*a joint's detail*, *a part: 12 members…*) and its description. A file that does not read is shown in red with why |
| **Use it** | puts the one picked down as a paste of it would; greyed until one is picked |
| **Cancel**, Escape | nothing changes |

**Good to know**

- **Nothing kept counts as passing** where it is used: its joints are looked at
  in their new place, and the structure is calculated after (**Results**).
- A kept detail takes its cross-sections and steels with it; in another
  structure what is missing comes along as in
  [Into another structure](#into-another-structure).
- **The examples are invented**, to show what this is for, and follow no
  standard: an arm level of a square body with its two arms (a part), a leg
  joint at a panel level (a joint's detail), a peak (a part). They were made by
  the program on an invented body: Orient angles, then
  [Lay out joints](joint-layout.md). Only what it laid out without a clash is
  kept: the leg joint's detail, every brace bolted (it reads *partly assumed*
  until the leg's two pieces are confirmed as one, as after any layout). The
  joints of the arm level and the peak are not detailed (the program does not
  lay them out whole on that body); their descriptions say so: detail them
  where you use them. An arm tip with the string's hole is not among them: the
  layout leaves that joint to be done by hand, and the structure file has no
  field for the hole.
- The **Libraries** panel lists the kept details beside the structure (**Kept
  details**), with **Use it** on each; **File › Import** and **Export** take
  them like the other libraries.
- The connection presets (`.ohlcp`, *Save as a preset*) stay as they are: they
  keep one member end; a kept detail keeps whole joints and parts.

## Add a point

**What it is for.** Adding an **attachment point**, where strings hang.

**How to use it**

1. Hold **Add a point** (slot 4).
2. Click:
   - a **joint**: a point on it (it moves with the joint) — not on a
     support joint, since strings hang from attach joints (the message
     says so);
   - elsewhere: a point at the top of the stick figure, **standing
     alone** — linked to no joint, and no joint is made for it (decided 2026-11-15) — to be moved in the view or the Attachment points
     table, then linked: its joint in the [list](structure-geometry.md#attachment-points-joints-and-the-link-tool),
     or [Link](#link) / [Move attachment point](#move-attachment-point).

**Good to know.** The new point is selected; the message line names it.
A point standing alone belongs to the stick figure (level 1): on a
structure with members, the strings hanging from it are **not attached
to the 3D structure** — the header's Advice and the results say so, not
on the safe side, until it is linked. The file is written at version
17 (`unlinked = true`). **Undo**: one step.

## One string below the point

**What it is for.** Hanging one string below a point, down to a new wire
point.

**How to use it**

1. Hold **One string below the point** (slot 5).
2. Set **string length** in the strip.
3. Click an attachment point (or a wire point): a string of that length
   hangs straight down from it to a new wire point.

**Options (the strip).** **string length**: the length of a new string,
m (4 m at first).

**Good to know.** The new wire point has **no set**: put its set in the
**Sets** table (the message says so). **Undo**: one step. Where the
string places its wire point: [A string places its wire
point](../theory/structure-geometry.md#a-string-places-its-wire-point).

## Two strings to one wire point

**What it is for.** Two strings from two attachment points to one wire
point below their middle (a V).

**How to use it**

1. Hold **Two strings to one wire point** (from the inventory or Edit ›
   Tools).
2. Set **string length** in the strip.
3. Click the first attachment point, then the second: two strings go to
   one new wire point, the string length below the middle of the two
   points.

**Good to know.** As for one string, the new wire point has no set: put
it in the **Sets** table. A click on nothing between the two clicks
starts again. **Undo**: one step. How the wire point is found: [Two
strings to one wire point](../theory/structure-geometry.md#two-strings-to-one-wire-point).

## Link

**What it is for.** Linking an attachment point to a joint: onto it, or
where the point is, its distance from the joint kept as its offset (a
rigid link, whose moment the analysis applies at the joint).

**How to use it**

1. Hold **Link** (slot 6; or **Link to a joint…** in a point's
   right-click menu).
2. Click an attachment point: the **attach joints** are ringed. The one
   under the pointer shows the offset's length and its moment arm.
3. Click a ringed joint: the point is linked to it — on the joint at
   once; not on it, the question below.

**The question: onto the joint, or its position kept?** When the point
is not on the joint it is linked to (farther than **1 mm**), a small
window asks (decided 2026-11-15):

| Choice | What it does |
|---|---|
| **Move the point onto the joint** (the default) | The point moves onto the joint, the strings hanging from it with it; no offset. |
| **Keep its position (offset x, y, z from the joint)** | The point stays where it is; its distance from the joint becomes its **offset**, a rigid link whose moment the analysis applies at the joint (where a frame member meets it; else left out and said). |

**Link** (Enter) applies the choice, **Cancel** (Escape) changes
nothing. Within 1 mm the point goes onto the joint without the question.
The answer is part of the one edit: **Undo** takes back the link and the
move together.

**Keys.** A **right-click** or **Escape** closes the question, then
drops the point chosen; a further one lets go of the tool.

**Good to know**

- Only attach joints take a link; another joint under the pointer says
  *not an attach joint: set its kind to attach in OHL-Structure* (its
  kind is set in the Joints table).
- A point cannot be put on a member: [Insert a joint](#insert-a-joint)
  on the member first, then link the point.
- **Unlink** is in the point's menu (in the view or the Attachment
  points table) and in the Inspector: the point keeps its place,
  standing alone, linked to no joint.
- A joint is an attach joint only while attachment points are on it
  (2026-11-16): relinked elsewhere, unlinked or deleted, the last point
  leaves the joint at its plain kind (none, or support).
- An attachment point and a joint are separate objects, even when they
  have the same name: a joint is only ever found by its id, a point by
  its label. Another point's own place (a stick figure's) is no joint to
  link to.
- **Undo**: one step.

## Move attachment point

**What it is for.** Moving an attachment point from the joint it is on
to another joint, starting from the joint (decided 2026-11-15). The
strings hanging from the point follow it.

**How to use it**

1. Hold **Move attachment point** (from the inventory, E; or **Edit ›
   Tools**).
2. Click a **joint carrying an attachment point** (or the point itself).
   With several points on the joint, a small window lists them — each
   with the strings hanging from it and the sets of their wire points —
   and you click the one to move.
3. Click the **joint to move it to** (the attach joints are ringed). On
   the joint, the point is not moved; elsewhere the question below asks
   how it goes there.

**The question: onto the joint, or its position kept?** When the point
is not on the joint it is linked to (farther than **1 mm**), a small
window asks (decided 2026-11-15):

| Choice | What it does |
|---|---|
| **Move the point onto the joint** (the default) | The point moves onto the joint, the strings hanging from it with it; no offset. |
| **Keep its position (offset x, y, z from the joint)** | The point stays where it is; its distance from the joint becomes its **offset**, a rigid link whose moment the analysis applies at the joint (where a frame member meets it; else left out and said). |

**Link** (Enter) applies the choice, **Cancel** (Escape) changes
nothing. Within 1 mm the point goes onto the joint without the question.
The answer is part of the one edit: **Undo** takes back the link and the
move together.

**Keys.** **Escape** cancels at any step: the question, then the
chooser, then the point chosen; a further one lets go of the tool.

**Good to know**

- A joint carrying no point says so in the message line; click a point
  standing alone directly.
- Only attach joints take a point; a support joint takes no strings.
- The joint the point leaves stays an attach joint only while other
  points are on it (2026-11-16). Its last point gone, it goes back to
  its plain kind — *auto* in the Joints table: none, or support where
  the structure stands on it — and is no longer ringed; set its kind to
  attach again to put a point back there. **Undo** brings back the
  point and the joint's kind together.
- The same move is made in the Attachment points list: the point's
  **joint** cell (a list of the attach joints with a search, or a
  joint's id typed).
- A placed structure (opened from OHL-Design) whose point the line links
  elsewhere shows **line differs** in the list; see [The line's links](structure-app.md#the-lines-links-from-ohl-design).
- **Undo**: one step (the move and the answer together).

## Add a joint

**What it is for.** Adding a joint of the body.

**How to use it**

1. Hold **Add a joint** (slot 7).
2. Click:
   - a **joint**: a new joint 1 m above it;
   - elsewhere: a joint where you click, in the plane facing you through
     the structure's middle, snapped to the grid.

**Options (the strip).** **snap**: the grid, m (5 cm at first; 0:
none).

**Good to know.** With a symmetry set, its mirror images are added too.
The message gives the new joint's id and place. **Undo**: one step.

## Add a member

**What it is for.** Adding a member between two joints.

**How to use it**

1. Hold **Add a member** (slot 8).
2. Click the first joint, then the second: a member joins them.
3. The next member starts at the second joint: click the next joint to
   go on.

**Good to know.** With a symmetry set, its mirror images are added too.
A click on nothing starts again. **Undo**: one step per member.

## Insert a joint

**What it is for.** Inserting a joint on a member, so a point can be
linked there.

**How to use it**

1. Hold **Insert a joint** (from the inventory or Edit › Tools; or
   right-click a member: **Insert a joint**).
2. Set **at** in the strip.
3. Click a member: an **attach** joint is inserted at that fraction of
   its length from its first joint.

**Options (the strip).** **at**: the fraction of the member's length
from its first joint (0.5 at first).

**Good to know**

- The member is split there into two pieces that stay **continuous**
  (the same cross-section, kind and other fields; a rigid connection,
  not a hinge). The second piece is named `<id>-2`.
- The joint braces nothing by itself: the pieces buckle as the member did,
  each axis between the points that hold it. Another member at the joint
  holds its own direction there. An `lk` you type wins.
- Then link a point to it with the [Link](#link) tool.
- **Undo**: one step.
- Theory: [Insert a joint on a member](../theory/structure-geometry.md#insert-a-joint-on-a-member).

## Symmetry

**What it is for.** Setting the body's symmetry, so joints and members
take their mirror images along when added, moved or deleted.

**How to use it**

1. Hold **Symmetry** (from the inventory or Edit › Tools; also Body ›
   Symmetry).
2. In the strip choose **none**, **x (left ↔ right)** (about the plane
   x = 0, left and right of the line), **y (ahead ↔ back)** (about
   y = 0) or **both**.
3. **Make symmetric** gives every joint and member the mirror images it
   lacks (greyed until a symmetry is chosen). The message says how many
   were added and how many of them were turned.

**Good to know.** A click in the view selects while Symmetry is held. A
joint on a mirror plane stays on it. Each new member's cross-section is
the mirror image too (since 2026-12-21; before, its roll was copied, and an
angle pointed its legs to the wrong side): its roll is worked out again; an
angle with unequal legs runs the other way round, as only that mirrors it.
A member with no turn given gets none, as on the other side: **Orient
angles** turns both. A member whose cross-section is in no library keeps
the turn as it is and is named: look at it. Each change is one undo step. See
[Body](structure-body.md) and the theory's
[Symmetry](../theory/structure-geometry.md#symmetry).

## The Detail view's tools

The Detail view of a tower's joint ([Joint
details](structure-joints.md#joint-details)) has its own tools: a
toolbar over the bottom of the drawing — click a slot to hold its tool —
and, above the drawing, the tool held with what a click does. **Rotate
member** acts in the close-up, the others in the face view and the member
view; a tool taken in the other view switches the joint to the view it
acts in. **Escape** goes back to Edit.

**Member end**, **Move bolt** and **Rotate member** pick before they
drag: a click picks the member end or the bolt under the pointer — the
end drawn blue, the bolt ringed blue, with a thin outline on what a click
would pick — and a drag moves only what is picked. A drag started on
something else picks that and moves nothing, so it is always clear what
a drag will change. Every change is one undo step.

**The toolbar, the strip and the forms the tools open:**

| Control | Unit, default, range | What it does |
|---|---|---|
| Toolbar slots **Edit**, **Add bolt**, **Move bolt**, **Remove bolt**, **Member end**, **Rotate member** | — | hold that tool (the sections below); hover a slot: what a click does |
| The strip: the tool's icon and name | — | the tool held; hover: what a click does; a note when it acts in the other view |
| **step … mm** (Member end) | mm; 5 to start; 0.5–100 | the step the drag snaps to (kept between runs) |
| **step …°** (Rotate member) | degrees; 5 to start; 0.5–90 | the same for the roll |
| **Roll** row (Rotate member, a member picked) | degrees; **−90°**, **+90°** (a quarter turn back, on), **180°** (the outstanding leg the other way), **Lay flat** (the smallest turn that lays its leg bolted flat on what it bolts onto; greyed with nothing drawn it bolts onto) | the member's `roll`, one undo step; the hover lists each end's angle off what it bolts onto |
| **to the other leg** (Move bolt, a bolt picked), key **L** | — | the bolt onto the angle's other leg ([below](#move-bolt)) |
| **New gauge line?** › **Add the line and the bolt**, **Cancel** | — | when a bolt has no room on its line ([Add bolt](#add-bolt)) |
| The **bolt layout form** (Edit: a click beside the bolts in the member view) | **Bolt of the library ▾** or typed: **Bolts** (1–40) **× diameter** (mm, the bolt's diameter), **hole** (mm; empty: not written), **grade** (as the standard names it); **Gauge lines** 1, 2 (the second staggered by half a pitch) or 3 (the middle one staggered by half a pitch), each **gauge** from the heel; pitch, end and edge distance | that end's bolts, checked against the code's distances; **Apply** writes them ([Joint details](structure-joints.md#defining-the-joints)) |
| **Welds** table (Edit: a plate's details) | **Weld** (the two parts), **Kind ▾**, **Sides**, **Size a mm**, **Length mm** | a welded plate's welds ([A weld's sides](../theory/joint-plates.md#a-welds-sides-j7b)) |
| **Save … as a preset** › **Name**, **Save**, **Close** | — | what is given at this end saved as a preset ([Presets](structure-joints.md#presets)) |

### Edit in the Detail view

**What it is for.** Seeing and changing a bolt, a plate or a member of
the joint.

**How to use it**

1. Hold **Edit** (the toolbar's first slot; Escape holds it again).
2. Click:
   - a **bolt**: its properties at the top of the details below (its
     place, its kind, the library bolt's values, whether it keeps the
     code's distances), with the **bolt libraries** to change it (a
     member end's bolts are of one kind: the bolt chosen is that end's),
     **Bolt layout…** and **Remove this bolt**; it is ringed in the face
     view;
   - a **plate**: what it is welded to (its *Welded to* menu) and the
     welded plate it belongs to, its thickness, the leg it lies on, the
     members onto it, and its **Plate details / outline** ([A plate
     corrected by hand](structure-joints.md#joint-details));
   - a **member** (face view): the member in detail (**‹ Joint** or
     Escape: back). In the member view, a click beside the bolts opens
     that end's bolt layout form.

**Good to know.** Escape lets go of what was picked. Each change in the
details is one undo step.

### Add bolt

**What it is for.** Putting a bolt on a member's leg where the design
code's distances hold.

**How to use it**

1. Hold **Add bolt**.
2. Click on a member's bolted leg. The bolt is placed by the **design
   code of the capacity method** (ASCE 10-97: its minimum end distance,
   spacing and edge distance, 4.5): onto the nearest gauge line, at the place clicked or
   the nearest place along it that keeps the distances.
3. Where that line has no room near the click, the **New gauge line?**
   window opens (below). Where there is no room at all, the status bar
   says why.

**The window: New gauge line?**

![The New gauge line? window: the member and joint, the gauge offered, Add the line and the bolt, Cancel](../images/structure-tools/tool-gauge-line.png)

It says which member at which joint has no room, the gauge of the new
line offered (mm from the heel; the nearest gauge that keeps the code's
distances, up to three lines) and why. **Add the line and the bolt**
writes both (one undo step); **Cancel** or **Escape** writes nothing.

**Good to know.** Where the design code gives no minimum distances (the
simple check, a plugin without them) the bolt is placed by the
structure's **default minimums** ([Where no code gives minimum bolt
distances](../theory/joint-plates.md#where-no-code-gives-minimum-bolt-distances)) — end and edge 1.5, spacing 3 bolt
diameters to start with, set in Design › Member cross-sections — said as *default
minimum, assumed, not a code's* (2026-11-18). Bolts that break the
minimums are drawn red, the clause on hover. Without an analysis the
force per bolt the code's minimums take is the code plugin's own bolt
capacity (ASCE 10-97 4.3.2, SIA 263 Table 16).

### Move bolt

**What it is for.** Moving a bolt along the member (and across it in the
member view), or onto the angle's other leg.

**How to use it**

1. Hold **Move bolt**.
2. Click a bolt: it is picked (ringed blue).
3. Drag it: it moves and is placed as Add bolt places it — in the face
   view along the member only, in the member view along and across. With
   no room, the **New gauge line?** window is offered as for [Add
   bolt](#add-bolt).

**To the other leg.** While a bolt is picked, the button above the
drawing (or the key **L**) puts it on the angle's other leg, where it was
along the member and across from the heel: the end is then bolted by
**both** legs; the last bolt taken off a leg leaves it bolted by the
other alone. The bolt stays picked, so L takes it back. In the member
view the other leg is drawn **folded out below the heel**: a bolt dragged
across the heel line goes onto it, and Add bolt and Remove bolt work
there too (the code's distances are marked on the leg bolted only).

### Remove bolt

**What it is for.** Taking a bolt away.

**How to use it.** Hold **Remove bolt** and click a bolt: it goes (one
undo step).

### Member end

**What it is for.** Setting where a member's steel stops at the joint,
and shifting its end sideways so it fits.

**How to use it**

1. Hold **Member end**.
2. Click a member to pick its end (in the member view, a click on its
   half picks that end): drawn blue.
3. Drag it: along it, where its steel stops; across it (in the face
   view), its end's shift — its force then passes beside the work point,
   an eccentricity the analysis takes into account ([Eccentric member
   ends](../theory/structures-fe.md#eccentric-member-ends-rigid-end-offsets)).

**Options (the strip above the drawing).** **step**: what a drag snaps
to (5 mm unless set; kept between runs).

### Rotate member

**What it is for.** Rolling a member about its own axis (the close-up).

**How to use it**

1. Hold **Rotate member**; the joint is shown in its close-up.
2. Click a member to pick it: its axis drawn blue, its **Roll** row above
   the drawing (degrees, quarter turns, Lay flat).
3. Drag it sideways: it rolls about its axis, half a degree a point,
   snapped to the tool's **step**; the member and its bolts are drawn
   turned as you drag (the plates and the other members follow once it is
   set). Let go: the roll is set (one undo step, the member's `roll`).

**Options (the strip).** **step**: 5° unless set (kept between runs).

**Good to know.** A drag on nothing turns the view.
