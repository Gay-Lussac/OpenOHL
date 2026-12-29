# Create the members from the outline

![The Create the members from the outline window after a run on an invented outline of a small square tower: the setup with each setting's measured effect under it, the totals (members created, mass, largest usage, joint-fit problems, the time measured), the notes as headings with their numbers, what is not on the safe side in red, and the table of the groups — a tick to take each, its proposed group, its role, how many members, its longest member, its first and final choice, its usage, mass and joint-fit problems](../images/structure-tools/tool-outline-members.png)

(2026-11-28, roadmap O49 stage 2; **built, in active development, not
approved yet**.) **What it answers:** for an outline — a level 2
structure whose members are sticks, some or all without a section —
which section each member gets, so that the structure becomes a level 3
design that passes its design check. **Design › Create the members from
the outline…** proposes; you accept. Nothing in the structure changes
before **Apply**, and Apply is one undo step. How it is worked out, and
what it assumes: [Members created from an outline](../theory/outline-members.md).

## How it is solved

1. **The role** of each member: its `class` where the file gives one;
   else what the body generator that made it says (its legs and
   redundants); else **the shape** — a leg runs within 30° of the
   vertical in line from a foot (a joint held up), a member within 5° of
   the horizontal is a horizontal, the rest are diagonals. The shape
   never says that a member is a redundant (said, below).
2. **The groups**: a member's group in the file is kept. Members without
   one are **proposed** groups — the same role, pieces running on in line
   through a joint (within 1°) one part, mirror images about the
   structure's x and y planes one group — named `leg-1`, `diagonal-3`,
   `horizontal-2`… bottom up. One group gets one section (the
   fabrication's repetition).
3. **The first choice** per group — the program's own starting rule, not
   a design code's: the lightest section of the role's family (the
   library's equal angles by default) whose slenderness L_k/r is at most
   the role's starting value and whose largest forces — from a first
   solve of the outline — stay within the starting share of A·f_y and, in
   compression, of the member's Euler load.
4. **The member sizer** from that start, exactly as
   [Choose the members](member-sizing.md): per group the lightest section
   passing the design code's check, the code's limits and the joint-fit
   limits; the forces solved again until the choice settles; a full run
   with the chosen sections.

A section **given by hand is kept** unless you tick its group to be
sized too. Where that section does not pass for the group's members
without one (they are longer, on an extension for example, and beyond a
slenderness limit), they stay outline members and the row says which
limit: tick **Replace** to size the group with them. A group for which
**no section of the library passes** is not
created: its members stay outline members and the structure stays
level 2 there, said in its row. On a structure with height extensions
that is a group for which none passes on one of the forms (as written, or
standing on an extension): its row names the form and the reason, and the
other groups are proposed as usual (2026-12-21; before, the whole
creation stopped with "missing field `section`").

## Setting it up

1. Draw the outline (the Body tab's generators, or joints and members by
   hand), **set the supports** (Design › Support the feet) and have a
   **load case** in the load table. Put the project's sections beside the
   structure (`Sections/`) and its bolts (`Bolts/`): the joint fit takes
   the largest bolt a created member's leg takes.
2. Open **Design › Create the members from the outline…** (greyed while
   every member has a section: use Choose the members then).
3. **1. Starting rule**: the starting slenderness per role and the
   starting share of A·f_y (the defaults are usually fine: they decide
   where the sizer starts, seldom where it ends).
4. **2. Groups**: propose groups for the members without one (on by
   default); under *Sections given by hand*, tick a group to have it
   sized too.
5. **3. Section families** (folded): the shape and steel each role is
   chosen from.
6. **4. Check and limits** (folded): the member sizer's target, joint-fit
   limits and rounds.
7. Press **Create the members**: the window shows each step while it
   works (a thread of its own; Escape stops it).
8. Read the proposal — the **Role** column first where it says
   *(shape)* —; untick a group you do not want; **Apply**.

Under each setting, after a run, a small line says its effect and time
measured in that run (*Last run: …*).

![The window before a run: the starting rule, the groups, the section families and the check folded](../images/structure-tools/tool-outline-members-setup.png)

## The window

| Field | Default | What it does | Effect on the result | Time |
|---|---|---|---|---|
| 1. L_k/r at most: legs, diagonals, horizontals, redundants | 100, 150, 150, 200 (the program's own) | the first choice's largest slenderness: the buckling length — along the member's line between the joints held in two directions — over the section's least radius of gyration | lower: a heavier start; the final choice changes only where the forces depend on the stiffness or a group is taken back to its start — on the invented outline of the pictures 194 to 391 kg at the start, 129 kg at the end every time; the line under it gives the masses and how many groups end at their first choice, lighter or heavier | none |
| 1. Force at most (% of A·f_y) | 50 % (the program's own) | the first choice's largest tension over A·f_y, and largest compression over the smaller of A·f_y and the Euler load | as above (10 %: 351 kg at the start, 129 kg at the end) | one first-order solve of every case |
| 2. Propose groups for the members without one | on | groups by role, pieces in line and mirror images; written with Apply | off: each member its own section — 117 kg instead of 129 kg on the invented outline, 32 different members instead of 9 groups | off: more (1.3 s instead of 0.8 s there: more groups, a round more) |
| 2. Splice proposed legs: longest piece (m) | off (the detailing practice's longest piece where it gives one, else none) | (2026-12-09) the shop's longest bar, 1 to 30 m: a proposed leg group running on in line longer than it is split into groups at its joints from the foot up ([below](#the-command-line)); greyed while groups are not proposed. Ticked, this value wins over the practice's | lighter legs higher up, more groups (on eight real towers at 12 m 2.3 % lighter, 29 more groups); the groups' line under the field says how many leg runs were split | none extra |
| 2. Sections given by hand: Replace *group* | none | the group is sized by the member sizer from its own section's family | its section may change | a little more |
| 3. Section families: per role | the library's equal angles of the steel most of them have | the shape and steel a role's members are chosen from | another shape or steel | grows with the family's size (one check per section tried) |
| 4. Target usage (%) | 100 % (the most) | the largest usage of a chosen section, as in Choose the members | lower: heavier (80 %: 136 kg instead of 129 kg on the invented outline) | about the same |
| 4. Keep to the joint-fit limits | on | as in Choose the members; a member without bolts is checked with the largest bolt of the bolt library its leg takes | off: the check alone | none extra |
| 4. Rounds at most | 10 (at least 2) | as in Choose the members | not settled: the heavier of the last two choices, said | one solve of every case and one trial per section tried, per round |
| 5. Level 2 to 4 (folded): Lay out the joints too (level 2 to 4) | off | (2026-12-09) one run goes on to level 4: the members created as above (a structure whose members all have a section is sized instead), every joint laid out with the settings the [Lay out joints](joint-layout.md) window starts with, then the loop — each joint left not whole (for a reason wider legs can help, below) gives the member its ends bolt onto a floor (legs 1 mm wider than now), the members sized again, the joints laid out again ([theory](../theory/member-sizing.md#from-level-2-to-level-4-o49-stage-4)) | the best round's file (the most joints whole, then the least member steel); the button becomes **Create and lay out the joints** | one sizing and one layout of every joint per round; the estimate is shown under the fields |
| 5. Rounds at most | 3 | after the first layout, at most this many times sized again with the floors and laid out again (0: create and lay out once) | more rounds: more chances for a joint to become whole, never a worse answer (the best round is kept) | one sizing and one layout per round |
| 5. Orient angles before each layout | off | (2026-12-10) before each round's layout, Design › Orient angles turns the angles of its level 3 file from the tower's shape and its joints' planes (its own defaults, the rolls in the file replaced; joint details given by hand kept); each round says how many it turned ([theory](../theory/member-sizing.md#orient-angles-before-each-layout-question-21)) | measured on eight real towers: from their outlines 1 338 instead of 624 joints whole, 161.6 instead of 149.8 t of member steel; from their real sections 1 425 instead of 694, 152.0 instead of 149.4 t (every tower gained) | about 2.3 to 2.6 times as long (+133 % and +158 % measured: the layout plans many more ends in depth) |
| 5. Floors only where wider legs help | on | (2026-12-10) a joint left asks its host a floor only where an end is left for a bolt or an edge distance that does not fit, a clash, or no room (not for an end's own roll, plane or length, a form, a value given by hand); a floor is kept into the next round only where its joints laid out better (fewer ends left), else dropped and its member not asked again in the run, each round saying how many it kept and dropped ([theory](../theory/member-sizing.md#floors-only-where-wider-legs-help-question-22)) | measured on eight real towers: from their outlines 624 instead of 753 joints whole, 149.8 instead of 210.5 t of member steel; from their real sections 694 instead of 881, 149.4 instead of 221.3 t (off: every joint left asks, every floor kept) | less (−5 % and −20 % measured) |
| 5. Time limit (min) | 60 | looked at between the steps: a layout once started runs to its end, a sizing past the limit is stopped; the best round so far is kept, said | a short limit may end before the loop gains | the limit itself |
| 5. Estimated | | before the run: the most processor time with every round, from the member and joint counts at the rates measured on eight real towers from level 2 to 4 (the most a run took per joint), the layout three times as long with Orient angles before each layout, under a minute in seconds, else in minutes with the seconds; the loop often ends sooner (it stops after two rounds in a row that gain no joint whole); after: *Last run: n round(s) laid out, s in all* (measured; the first layout counts as a round) | | |
| *No bolt library beside the structure…*, **Bring the metric bolts**, **Bring the example bolts (invented)** | shown when it is so | without a bolt no joint can be checked: every member end would count as a joint-fit problem. The first button copies the [metric bolts](structure-library.md#metric-bolts-to-start-with) M12 to M30 into `Bolts/` beside the structure (compare them with your supplier's), the second the invented ones (to try with); your own: File › Import › Bolt libraries | the joint fit is checked with them | none |
| *Only 1 equal angle…*, **Bring the European equal angles**, **Bring the example angles (invented)** | shown with one equal angle or none | nothing to choose from: the first button copies [55 common sizes](section-library.md#the-libraries-to-start-with) of S355 with their steels into `Sections/` (compare them with your supplier's), the second the [series of fifteen](section-library.md#the-shipped-examples) (invented: to try with) | a choice of 55 or of fifteen | grows with the family's size |
| **Create the members** | | runs the creation | | shown when done (measured) |
| The totals | | members that can be created, in how many groups; their mass, the largest usage, the joint-fit problems with the final choice; the time and rounds; in the warning colour how many members stay outline members | | |
| The notes | | In a box that scrolls: NOT ON THE SAFE SIDE in red and first (a red line above the box counts them when they do not all fit), then the rest (the starting rule, the roles from the shape, the groups proposed, the sizer's notes); members above the target in a box of their own | | |
| **Tick all**, **Untick all** | | above the table: ticks **Take** on every group that can be created, or on none | | |
| The table | | per group: **Take** (ticked where it can be created; greyed with why on hover where not), the group (*proposed* where it is not in the file; its members on hover), its role and where it comes from (*shape*, *generator*), how many members, its longest member's buckling length (m), the first choice (why on hover), the final choice (why on hover; *none passes* in the warning colour), the usage with the final choice (with the first on hover), the mass (kg), the joint-fit problems (in words on hover) | | |
| **Apply (n group(s))** | | writes the ticked groups, one undo step. The created members' angles that nothing says the turn of are turned into the faces in the same step, as [Orient angles](joint-layout.md#orient-angles) turns them (since 2026-12-21): marked as turned by the program, so Lay out joints may still turn them | | |
| The level 2 to 4 report (section 5 ticked) | | per round: joints whole, joints left, the member steel (kg), the groups its sizing changed, the floors in force, the sizing's and the layout's time; the best round marked; why the loop ended; members above the target in the best round's sizing in the warning colour; *The report* (folded, scrolls): every line — the floors (member, least leg width), the joints left with their first reason | | |
| **Apply (the best round)** | | writes the best round's file — the created (or sized) members and the laid-out joints — as one undo step; then run Results for the members' and the joints' checks | | |
| Create again | | runs again with the settings above | | |
| Cancel, Escape | | closes the window, a run going on stopped; nothing changes | | |

![The window after a level 2 to 4 run on the invented outline: section 5 open with its tick, the rounds and the time limit, the ticks for Orient angles before each layout (off) and for the floors only where wider legs help (on) and the estimate under them, then the report — per round the joints whole and left, the member steel, the groups changed, the floors and the times, the best round marked and why the loop ended — and Apply (the best round)](../images/structure-tools/tool-outline-members-level4.png)

**What Apply writes**, for each ticked group: every member's `section`;
the proposed `group` of a member that had none; the `class` (`leg`,
`bracing`, a generator's `redundant`) of a member that had none — the
design code's limits depend on it. Nothing else: no work point, no roll,
no kind, no bolt of a member that had bolts. The proposal is for the
structure and the settings it was worked out with: a change to either
asks to create again before Apply.

How long it takes, measured: under a second on the invented outline of
the pictures (32 members, 9 groups; most of it the program's start and
the plugin's loading); on real towers of 580 to 2 700 members stripped to
outlines, 8 s to 4.7 min of CPU time per tower (three to seven rounds),
about 1.7 times what Choose the members takes on the same towers with
their real sections.

**What to expect on a real tower** (measured, the
[theory page](../theory/outline-members.md#settings-effect-and-time) has
the table): every member created and passing, but not the lightest
design — on the eight towers the result was about 45 % heavier than
Choose the members reaches from the towers' real sections, because a
choice the structure does not solve with goes back to the heavy first
choice, and because every role is chosen from one steel by default. Set
the families (3.) to the steels you build with, and run Choose the
members on the result.

## What is and is not on the safe side

- The wind on the body, the ice and the snow are those of the sections
  created (before 2026-12-21 the outline's, which has none: run Results
  again on a structure created before, and Choose the members where it is
  above the target).
- The proposal's usage is a full run of the structure with the chosen
  sections, by the structure's design code: on the safe side as
  OHL-Structure's run is.
- The first choice is **not a design**: it is where the member sizer
  starts. The starting values are the program's own, not a code's; no
  section is proposed because of them alone.
- **NOT ON THE SAFE SIDE**, said in the window when it applies, each with
  what is left out, why it can be unsafe and what makes it safe:
  - **redundants not known from the shape**: no member without a class
    is taken as a redundant — the check of redundant members' nominal
    force (`[analysis] redundant_force`, where the structure asks for it)
    leaves them out, so a member that only braces another is sized by its
    computed force (about nothing) and its slenderness alone and can be
    too weak to hold the member it braces — give those members the class
    `redundant` (their design data) and create again;
  - everything [Choose the members](member-sizing.md#what-is-and-is-not-on-the-safe-side)
    says: the core's simple check, no code limits known (height
    extensions changing the model are created and sized on here, so
    that note is not given);
  - **legs chosen one by one** (`[[leg_extension]]`): not sized on — a
    longer leg changes the forces at its foot, so a member there can be
    overloaded on a placed structure; run Results on the structure as the
    line places it after Apply.
- A role worked out from the shape is written as the member's class:
  read the **Role** column before Apply. A member taken as a leg is held
  to the code's stricter slenderness (conservative); a leg the shape does
  not find (not running up from a foot) is taken as bracing — give it the
  class `leg` first.

## The command line

```bash
ohl-structure-size outline.ohls --create --sections Sections --loads loads.csv
ohl-structure-size outline.ohls --create -o tower.ohls
ohl-structure-size outline.ohls --create --start-slenderness leg=80 --start-stress 0.4
ohl-structure-size outline.ohls --create --family leg=equal_angle:s355 --no-groups
ohl-structure-size outline.ohls --create --longest-piece 12 -o tower.ohls
ohl-structure-size outline.ohls --create --replace body-leg -o tower.ohls --accept leg-1
```

`--create` turns `ohl-structure-size` to an outline. One line per group
(`+` can be created, `!` no section passes: stays an outline member):
its role and where it comes from, whether its group is proposed, its
members and longest member, the first and final choice, mass, usage and
governing case, joint-fit problems, and why for each choice; then the
member sizer's own lines. `-o` writes the structure with every group
that can be created (or those of `--accept`). Exit status 2 where a
member stays without a section or is above the target. Options beside
those of [Choose the members](member-sizing.md#the-command-line):
`--start-slenderness role=value` (repeatable; roles `leg`, `diagonal`,
`horizontal`, `redundant`), `--start-stress`, `--no-groups`,
`--family role=shape:material` (repeatable), `--replace group`
(repeatable), `--longest-piece metres` (below), `--heavier-named-only`
(where the first choice does not solve, only the named members' groups
start heavier: the rule before 2026-12-09), `--heavier-every-try` (where
the first choice's buckling mode returns to a joint held in one line or one
plane, go on with the tries up to 12: the rule before 2026-12-10; by
default refused at once, naming the joint, the members holding it and their
plane). For many outlines, call
it once per file from a script.

**From level 2 to level 4** (`--to-level-4`, 2026-12-09): the members
created (an outline; give `--create` too to change its settings) or sized
(every member with a section), every joint laid out with Lay out joints'
defaults (`--bolts` files or folders, `--bolt-diameter` for the ends
without bolts, as `ohl-structure-layout`), then the loop of section 5
above; at most `--loop-rounds` (3) rounds after the first layout and
`--time-limit` minutes (60), and it stops after `--stop-without-gain`
(2) rounds in a row that gain no joint whole (0: never; 2026-12-09,
[theory](../theory/member-sizing.md#the-loop-stops-without-gain-question-20));
`--floors-where-helps true|false` (true: floors only where wider legs
help, kept where they paid; false: every joint left asks — 2026-12-10,
[theory](../theory/member-sizing.md#floors-only-where-wider-legs-help-question-22));
`--orient-angles true|false` (false; true: Orient angles before each
layout, 2026-12-10,
[theory](../theory/member-sizing.md#orient-angles-before-each-layout-question-21));
`--threads` the threads Lay out joints
plans joints on (0, the default: one per core; the result is the same on
any number). It prints the estimate first, then per
round the joints whole and left, the member steel, the groups changed,
the floors and the times, the best round, why it ended, the floors and
the joints left; `-o` writes the best round's file. Exit status 2 where
a joint is left, a member is above the target or a member has no section
in the best round.

Where a group has no passing section, what is left of level 4 is laid
out for the others only: the report and the window say **NOT PASSING**
with the number of members without a section and each group's reason, and
the command ends with code 2 (2026-12-21).

```bash
ohl-structure-size outline.ohls --to-level-4 --loads loads.csv -o tower.ohls
ohl-structure-size tower.ohls --to-level-4 --loop-rounds 2 --time-limit 30 -o tower-laid.ohls
```

**Legs spliced by the longest piece** (`--longest-piece`, the shop's
longest bar in metres; none by default): a leg running on in line
longer than that is split into groups at its joints, from the foot up —
each piece as long as it can be in whole members —, so the upper legs
can be lighter. The notes say how many leg runs were split into how many
pieces, and name a leg member longer than the bar on its own (a piece by
itself: a splice within it needs a joint there).

**From the detailing practice** (2026-12-09, O49 question 11): the
structure's [detailing practice](detailing-practice.md) may give the
longest piece (`[layout_practice.sizing] longest_piece`) and a steel per
member class (`[layout_practice.classes.<class>] steel`, for `leg`,
`bracing` and `redundant`); the window and the command line then take
them without a setting of their own, and the notes say so ("the longest
piece the detailing practice's", "the detailing practice's steel" beside
a role's family). **Which wins:** `--longest-piece` on the command line,
or the window's *Splice proposed legs* ticked, over the practice's
longest piece; a family chosen in the window's
*Section families* or with `--family` over the practice's steel for that
role. A steel the section library has no equal angles of is refused,
said with the family.

## Good to know

- **Refused, said**: no member without a section (use Choose the
  members); no supported joint (the supports are yours to give, never
  guessed); no load case; a member without a section that is a cable or
  not design-checked (give it a section by hand); a family with no
  section in the library; a structure analysed from a model file of its
  own; an outline that does not solve — it must stand as a truss, every
  joint held.
- Where the structure does not solve with the first choice (a joint's
  buckling mode in the second-order solve), the groups of the members the
  solver names and of every member meeting at the joints its mode moves
  most (2026-12-09) start two sections up in their family at once and it
  is solved again, at most 12 times — said in the notes, in each try's
  progress and in each such group's First choice (hover). A mode
  returning to a joint held only in one line or one plane is the
  outline's bracing, not its sections: refused at once (2026-12-10),
  the joint, the members holding it and their plane named
  ([theory](../theory/outline-members.md#3-the-first-choice)).
- Where the structure does not solve with a lighter choice, a group goes
  back **half-way** to its first choice each time, not all the way (as in
  [Choose the members](member-sizing.md#how-it-is-solved)); each step is
  said in the group's row.
- A group with some members given a section by hand and others not: the
  others take **the group's own section** (said in the row).
- **Joints and members written inline** (`node = [{…}, …]`,
  `member = [{…}, …]`, as a program writing outlines may write them) are
  read as the tables `[[node]]` and `[[member]]` are — the same data —
  and written one table each with Apply, `-o` or any edit (2026-12-18;
  before, `--create` stopped with "missing field `section`": the
  sections were written into `[[member]]` tables only, so a member
  written inline got none).
- **Height extensions** (2026-12-18): an extension with a piece of its
  own below the feet, or a leg made longer, is created on too — its own
  members without a section as the body's are (roles, groups, first
  choice, sizer), with the structure standing on it, and the body's
  created groups sized on it again; per group the heaviest section of the
  forms is taken, and every form is run with it (a group with a member
  above the target one section heavier, at most 6 times). The
  extension's members are listed as their own groups
  (`diagonal · extension +3`) and written into the extension with Apply;
  the progress says which form is being worked on. It takes about as
  long again per extension. Before, an extension's own members were left
  to give by hand and the body was sized as written only (said NOT ON THE
  SAFE SIDE) ([theory](../theory/outline-members.md#5-height-extensions-2026-12-18)).
- No bolt library beside the structure: a created member has no bolt to
  check its joint fit with — every group is then shown with joint-fit
  problems. The window says so before the run, with a button that brings
  the example bolts.
- After Apply: the angles stand turned into the faces already; **Lay out joints**, and Results for the
  structure's usage. Choose the members sizes it again whenever the loads
  change.
- **Undo** takes the whole Apply back in one step.
