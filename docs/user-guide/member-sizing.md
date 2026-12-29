# Choose the members

![The Choose the members window after a run on an invented truss: the setup with each setting's measured effect under it, the totals (groups changed, mass, largest usage, joint-fit problems before and after, the time measured), the notes, a short line each, and the table of the groups — a tick to take each, its section before and after, its mass, its usage, its governing case and its joint-fit problems](../images/structure-tools/tool-member-sizing.png)

(2026-11-27, roadmap O49 stage 1; **built, in active development, not
approved yet**.) **What it answers:** for each member group of a level 3
structure, the lightest section of the project's section library that
passes the structure's design check and its limits and can still be
bolted. **Design › Choose the members…** proposes; you accept. Nothing in
the structure changes before **Apply**, and Apply is one undo step. How
it is worked out, and what it assumes: [The member sizer](../theory/member-sizing.md).

## How it is solved

1. The structure as it is: every load case solved.
2. For each **member group** (the members of one group with one section;
   members without a group with their mirror images), the sections of its
   **family** in the library — the same shape and steel: an angle stays an
   angle — tried from the lightest up. A section is taken when every
   member of the group passes:
   - **the design check**: its usage by the structure's code (the code
     plugin loaded: ASCE 10-97 by default) at most the target in every
     load case;
   - **the code's limits** on the members' sizes, from the code's plugin
     (ASCE 10-97: slenderness 3.4, leg w/t 3.7.1, thickness 3.3; SIA 263:
     slenderness 4.5.1.7);
   - **the joint-fit limits**, with the rules Lay out joints uses: its leg
     takes its bolt at mid-leg (the hole clear of the root fillet, the
     code's edge distance to the toe); it is long enough for the bolts its
     ends have or their force needs (the code's end distance and spacing,
     one line; since 2026-12-25 never closer than
     [their nuts can be tightened](../theory/member-sizing.md#the-joint-fit-limits):
     M16 37 mm); a plate of the [detailing practice](detailing-practice.md)
     takes its leg.

   Where no section both passes and fits its joints, the lightest passing
   is taken and its joint-fit problems are said (its joints to detail by
   hand).
3. The forces change with the new sections (stiffness, weight): solved
   again and chosen again, until the choice stops changing. A choice that
   comes back takes the heavier, said. A choice the structure does not
   solve with (a buckling mode the lighter members let happen) is taken
   back group by group, **half-way** to the section that solved each
   time; a later round may try lighter again, but never as light as a
   section that failed — every step said on the group ("taken back 2
   time(s): L40x4 → L70x7, L70x7 → L90x9") and counted in the notes
   ([why and what it gains](../theory/member-sizing.md#the-take-back-o49-question-9)).
4. **The proposal is a full run** of the structure with the chosen
   sections — never estimated forces. Every member above the target is
   listed.

Only a member's **section** changes — and, where its design data give the
`thickness` and `width_thickness` of the old section, those two are
removed (said in the row's hover): the code then works them out from the
new section. Never a work point, a roll, a group or a bolt.

## Setting it up

1. Open **Design › Choose the members…** (a level 3 structure: every
   member with a section; a load case in the load table).
2. **1. Target**: the largest usage a chosen section may have.
3. **2. Limits**: keep to the joint-fit limits (on by default).
4. **3. Groups** (folded): split a group (each member gets its own
   section) or keep it as it is.
5. **4. Model** (folded): the most rounds.
6. Press **Choose the members**: the window shows each step while it
   works (a thread of its own; Escape stops it).
7. Read the proposal; untick a group you do not want; **Apply**.

Under each setting, after a run, a small line says its effect and time
measured in that run (*Last run: …*).

![The window before a run: the target, the joint-fit limits, the groups and the model folded](../images/structure-tools/tool-member-sizing-setup.png)

## The window

| Field | Default | What it does | Effect on the result | Time |
|---|---|---|---|---|
| 1. Target usage (%) | 100 % (the most) | the largest usage of every member of a group in every case | lower: heavier sections with a reserve; the line under it says how many groups the target made heavier than 100 % and by how much mass (with the last round's forces) | about the same |
| 2. Keep to the joint-fit limits | on | a section whose leg cannot take its bolt, a member too short for its bolts or one no listed plate takes is not taken where a connectable one passes | off: the check and the code's limits alone; the line under it says how many groups the limits kept heavier, and by how much mass | none extra (worked out in the same run) |
| 3. Groups: Split | none | each member of the group, with its mirror images, gets its own section | lighter, more different sections | a little more per split group |
| 3. Groups: Keep | none | the group is left as it is | — | less |
| 4. Model: Rounds at most | 10 (at least 2) | each round solves every case with the sections chosen and chooses again | not settled within them: the heavier of the last two choices, said; the line under it gives each round's time | one solve of every case and one trial per section tried, per round |
| *No bolt library beside the structure…*, **Bring the metric bolts**, **Bring the example bolts (invented)** | shown when it is so | without a bolt no joint can be checked: every member end would count as a joint-fit problem. The first button copies the [metric bolts](structure-library.md#metric-bolts-to-start-with) M12 to M30 into `Bolts/` beside the structure (compare them with your supplier's), the second the invented ones (to try with); your own: File › Import › Bolt libraries | the joint fit is checked with them | none |
| *Only 1 equal angle…*, **Bring the European equal angles**, **Bring the example angles (invented)** | shown with one equal angle or none | nothing to choose from: the first button copies [55 common sizes](section-library.md#the-libraries-to-start-with) of S355 with their steels into `Sections/` (compare them with your supplier's), the second the [series of fifteen](section-library.md#the-shipped-examples) (invented: to try with) | a choice of 55 or of fifteen | grows with the family's size |
| **Choose the members** | | runs the sizer | | shown when done (measured) |
| The totals | | groups changed, the sized members' mass before → after, the largest usage before → after, joint-fit problems before → after, the time, the rounds and trials | | |
| The notes | | In a box that scrolls: NOT ON THE SAFE SIDE in red and first (a red line above the box counts them when they do not all fit), then what was not done (groups to detail by hand, a step switched off) in the warning colour, then the rest (the joint-fit rules' source, members without a known bolt, …); members above the target in a box of their own | | |
| **Tick all changes**, **Untick all** | | above the table: ticks **Take** on every group whose section changes, or on none | | |
| The table | | per group: **Take** (ticked for every change), the group (its members on hover), how many members, the section before → after (why on hover, the section without the joint-fit limits where it differs, the design data removed), the mass (kg) before → after, the usage before → after (what governs on hover; above the target in the warning colour), the governing case, the joint-fit problems before → after (in the warning colour where some are left) | | |
| **Apply (n group(s))** | | writes the ticked groups' sections, one undo step. Angles of these groups that nothing says the turn of are turned into the faces in the same step, as [Orient angles](joint-layout.md#orient-angles) turns them (since 2026-12-21): marked as turned by the program, so Lay out joints may still turn them | | |
| Choose again | | runs again with the settings above | | |
| Cancel, Escape | | closes the window, a run going on stopped; nothing changes | | |

The proposal is for the structure, its loads and the settings it was
worked out with: a change to one of them asks to choose again before
Apply. The loads are the values of the line, those typed, the load cases
made by a design code and the section library (since 2026-12-24).

How long it takes, measured: under a second on the invented truss of the
pictures; on real towers of 2 300 to 2 700 members with 300 to 360
groups, 40 s to 2.5 min of CPU time (three or four rounds).

### The bolts

![Choose the members on the invented truss with its bolts given 10 kN per shear plane: every group's two 16 mm bolts fail by their shear (usage up to 306 %); the Bolts column proposes 5, 4 and 7 bolts of 16 mm beside each group's lighter section, the note says three groups where the bolts govern](../images/structure-tools/tool-member-sizing-bolts.png)

Where a group fails only by its bolts' shear (the code's plugin says what
governs), a heavier section would not help: the window's **Bolts** column
proposes more of its own bolts, or a larger bolt of the project's bolt
library where the member is too short for more (a leg too narrow for its bolt
gets a wider section instead, 2026-12-25) ("2 × 16 mm to 4 × 16 mm"; hover
for why). **The larger bolt is of the same class** while the library has
one (2026-12-25, built, in active development, not approved yet): from
M16 8.8 to M20 8.8, then M22 8.8 … Only above the largest of its class a bolt
of another is tried, and said: "ANOTHER BOLT GRADE: 10.9 instead of 8.8", on
the group and in the notes. Before, the first of the next diameter by its
name was taken, whatever its class. With the invented examples' library, and for
members whose bolts have no class given, nothing changes; a bolt of the library
without a class counts as of the same, one whose class is not two numbers
(`8.8`), or to which the library gives no strength, is left out and said. Ticking the group takes its bolts with its section; Apply writes
both in one undo step. On the command line the proposal is the line
`bolts … → …` under the group. Built, in active development (not
approved yet).

A larger bolt is written **with its own values** (hole, shear capacity,
ultimate strength, class); what the library does not give is taken away from the
member, not left from the old bolt, and said where it is the strength. Before
2026-12-25 the old bolt's `ultimate` stayed beside the new class. **A structure
sized before** with a larger bolt of another class: the results say it ("bolts of
grade 5.6 written with an ultimate strength of 800 MPa, the grade's is
500 MPa"), NOT ON THE SAFE SIDE where the strength is too high. Choosing the
members again does not repair it, as the bolts keep their size: set their grade by
**Design › Bolt grade…** first, then choose again.

**Per bolt size** (2026-11-27): a group whose members have bolts of
several sizes gets one proposal per size — one line each in the Bolts
column ("2 × 16 mm to 3 × 16 mm", "2 × 20 mm to 4 × 20 mm"; hover for the
members and why).

![Choose the members on the invented truss whose bottom chord has 16 mm bolts at AC and 20 mm at CE, both of 10 kN per plane: the Bolts column shows two lines for the group, one per bolt size](../images/structure-tools/tool-member-sizing-bolts-per-size.png)

**One bolt size per joint** (**Decision (2026-11-27):** *"for the bolts please
try to use the same ones for a joint. this would ease the construction
once outside"*): more bolts of the joint's size come first; where a
member's bolts must go to a larger bolt, the other bolts of the old size at
its joints go with it (the same count of the larger bolt, never weaker),
shown in the Bolts column as "one bolt size per joint: …". Where one size
cannot be had (sizes mixed already, bolts laid out at the joint, a member
not sized, a leg that does not take the larger bolt, a member whose check
then fails) the joint stays mixed, said with why; the notes count the
joints with one size and with several, before and after.

**The bolts govern and no proposal fits**: a group whose members' bolts
are given at their ends (level 4, with the joint details) or not given
keeps its **current section**, said ("its current section kept"): a
heavier one does not raise the bolt shear, a lighter one is not taken for
it.

![The same window run again after Apply: no group changed, the Bolts column empty, the largest usage 87 %](../images/structure-tools/tool-member-sizing-bolts-after.png)

## What is and is not on the safe side

- The wind on the body, the ice and the snow are those of the sections
  chosen, worked out again each round: the usage said is the one Results
  gives after Apply (before 2026-12-21, those of the old sections: size
  again a tower sized before). A value typed on a member in the load table
  stays as typed.
- The proposal's usage is a full run of the structure with the chosen
  sections: on the safe side as OHL-Structure's run is.
- **NOT ON THE SAFE SIDE**, said in the window when it applies, each with
  what is left out, why it can be unsafe and what makes it safe:
  - **the core's simple check** chosen as the structure's code: it leaves
    out a design code's column curve, imperfections, net sections and
    connections, so a chosen section can be too small for a design code —
    load the design code's plugin and choose again;
  - **no code limits known** (the simple check, a plugin without the
    `member-limits` export): a section can pass its usage and still break
    its code's slenderness or thickness limit — the bundled `asce10` and
    `sia263` give them;
  - **height extensions**: the structure is sized as written; an
    extension changes the forces in the body, so a member can be
    overloaded on one — run Results on each extension after Apply
    ([Create the members from the outline](outline-members.md) creates
    and sizes on each extension changing the model, 2026-12-18);
  - **legs chosen one by one** (`[[leg_extension]]`): the structure is not
    sized on them — a longer leg changes the forces at its foot and in the
    braces above; run Results on the placed structure with its legs, whose
    sections stay those of the type (said since 2026-12-24).
- The conservative assumptions (a member without a class held to the
  stricter slenderness, a crossing diagonal's longer length, the heavier
  choice of a cycle, a choice that does not solve taken back) are listed
  in the [theory](../theory/member-sizing.md#conservative-assumptions).

## The command line

```bash
ohl-structure-size tower.ohls --sections Sections --loads tower-loads.csv
ohl-structure-size tower.ohls --target 0.9 --split web -o tower-sized.ohls
ohl-structure-size tower.ohls -o tower-sized.ohls --accept a --accept b
ohl-structure-size tower.ohls --problems
```

One line per group (`*` where it changes): section, mass, usage and
governing case, joint-fit problems, before → after, and why; under it one
`bolts … → … (n member(s)) — why` line per bolt proposal; then every joint
whose bolts stay of several sizes ("BOLT SIZES MIXED: joint …: sizes — why")
and every member above the target ("ABOVE THE TARGET: …"; exit status 2). Options:
`--sections`, `--loads`, `--case`, `--target` (at most 1), `--no-joint-fit`,
`--rounds` (at least 2), `--split`, `--keep`, `--take-back` (`bisection`,
the default; `halving`, never lighter again than the section taken back
to; `whole`, all the way back at once, the rule before 2026-12-06),
`--no-release` (2026-12-09: leaves out the release — the groups taken
back together for one buckling mode tried lighter again, all, then by
halves; on by default, [theory](../theory/member-sizing.md#the-release-and-the-same-profile-twice-o49-question-17)),
`--no-final-solved` (2026-12-10: where the full run does not solve with
the chosen sections — a cycle's heaviest, never solved together —
refuse, the rule before; by default the groups not at the sections last
solved go back to them until it solves, said; [theory](../theory/member-sizing.md#the-loop)),
`--to-level-4` (with `--loop-rounds`, `--time-limit`, `--bolts`,
`--bolt-diameter`, `--threads`, `--stop-without-gain`: on to level 4 with the joints laid out, [Create the
members from the outline](outline-members.md#the-command-line)),
`--problems` (each group's
joint-fit problems before and after, in words), `-o` (write the structure
with the changes), `--accept` (with `-o`: only these groups). A tool of
its own beside `ohl-structure-report` and `ohl-structure-layout`.

### How long a longer family takes

The sections of a group's family are tried from the lightest on, so a longer
family means more trials. Measured on 2026-12-25 on the tutorial's lattice pylon (44 groups,
all started from one heavy angle), release build, processor time:

| Family | Time |
|---|---|
| the 15 invented equal angles | 4.4 s |
| the 55 [European equal angles](section-library.md#the-libraries-to-start-with) | 13.5 s |

With both libraries beside the structure and its members in the invented
family, the result is the same file, in the same time (2.9 s), as with
the invented one alone: a group never leaves its family.

## Good to know

- A group whose section is not in the project's library (the structure's
  own `[[section]]` table) is left as it is, said; so is a group whose
  members carry capacities written by hand (`capacity_tension`,
  `capacity_compression`).
- A structure analysed from a finite-element model file of its own
  (`model = …`) is refused: its sections are in that file.
- A group no section of its family passes at the target gets the one
  using least among those meeting the limits, said in its row (choose
  another family or arrangement).
- A group no section of its family meets the code's limits for is left as
  it is. Its row says which member is over, which limit, by how much, and
  which members hold it at its two joints. A holding member *over a limit
  itself* does not count for the code: give that one a heavier section or
  a shorter length first. The group is given up only with the bracing as
  finally chosen
  ([theory](../theory/member-sizing.md#a-leg-and-its-bracing)).
- Pieces of one member line of one section (a leg split at its joints)
  are one part for the joint fit: their ends there hold no bolts.
- At level 4 the joints' details were laid out for the old sections: lay
  the joints out again after Apply (said in the notes).
- **Undo** takes the whole Apply back in one step.
- The joint layout is not run in the loop (a later stage): lay the joints
  out again after Apply.
- A structure whose members have no section yet (an outline, level 2):
  [Create the members from the outline](outline-members.md) gives them a
  first section and then runs this sizer.
