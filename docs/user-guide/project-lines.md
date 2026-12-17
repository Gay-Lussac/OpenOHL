# Branches and stages (the Versions menu)

A project (`.ohl`) can hold several designs of its routes side by side:
**branches** (named *project lines* until 2026-12-11; the words *line* and
*main line* below mean the same: a branch, and **main**). The first is the
**main line**. Others are made from it,
typically one per **stage** of the project (*stage 1*, *stage 2*…) or per
alternative (*route B*). They are often shown next to the main line, for
example the line *as built* next to the line *as planned*.

Every project line is **edited on its own**: moving a structure on *stage 1*
changes *stage 1* only.

## The ideas in short

- **You work on one line at a time.** Your edits go to it, and Undo (⌘Z)
  takes back your last edit *on that line*. Choosing another line changes
  nothing; it only changes what you edit. On a server, every user chooses
  their own line, independently of the others.
- **Other lines can be shown next to it**, each in its colour, in the 3D
  view (layer *Other branches*) and the plan. By default only **what
  differs** from the line you work on is drawn — its sections, structures
  and jumpers that are changed or added (a section also when one of its
  structures is); tick **whole lines** in the Versions menu to draw them
  whole. They are drawn as the line you work on is: structures, strings at
  their solved clamps, bundles and jumpers, in the same weather cases —
  a case with wind from **both sides**, by the same rule as the line you
  work on (2026-11-16; see [Display weather
  cases](desktop-app.md#weather-cases-shown)): as it is and mirrored
  about the line, once when the mirror is the same wind (from ahead or
  behind) or another case shown is its mirror. A line shown is solved
  only in the weather cases displayed, in the background, from the
  solutions of the line you work on with only the sections that differ
  solved again (2026-10-23; before, every weather case of the project was
  solved at once, which held the window for a long time); the mirror of a
  windy case only while it is drawn, from the mirror of the line you work
  on — one more such solve per windy case and line shown. Each line has its own library files (wires, structure types,
  insulators, rules…), tracked with it like its objects; a line shown is
  read and solved with its own where they differ from yours — the status
  bar says which. The lines on the ground and the sheets take it whole. When
  someone else edits a line you show, it is redrawn.
- **A new line is a copy.** It starts as the line it is made from is at that
  moment, including changes not yet committed. From then on the two are
  independent: a correction made later on the main line does **not** appear
  in the stage by itself. The project file keeps a new line as the revision
  it starts from and only what the line changes, so starting a line is
  quick and takes next to no room, however long the line.
- **Bringing in changes** updates a line with what changed on another since
  they parted. Changes to different objects combine by themselves. Where
  both lines changed the same object, you choose which version to keep.
- **Back into the main line through a review.** When a stage is ready, it
  is submitted for review. A reviewer or an admin approves it, then merges
  it into the main line.

What all lines share: the terrain surfaces, the point clouds, the
backgrounds and the project settings. What each line has of its own: the
line itself (structures, sections, jumpers, routes, line settings), its
libraries (wire types, structures, insulators, weather cases…) and its history
of edits. A new line starts with the libraries of the line it is made from;
a library changed on one line leaves the others as they are.

## The Versions menu

Since 2026-12-11 the menu speaks of **branches** (decided with R6a of the
[versions per route](versions.md#branches-over-routes)): every project line
is a branch. **main** holds the mains of every route; a **branch over
routes** covers the routes ticked when it was made (and reaches others
through the towers it shares with them); a project line made before
branches over routes covers **every route**. What each action does is
unchanged; each has one entry, and the windows it opens are the same as
before.

The menu reads top to bottom, in groups: what you work on; committing; the
branch you work on and what is done with it; the history; the offline
copy; and last the branches shown next to yours. It stays open while you
tick branches to show.

| Item | What it does |
|---|---|
| **Working on: branch *name* (routes *A*, *B*) · *N* uncommitted changes** | The branch your edits go to, the routes it covers (*every route* for main and for project lines made before branches over routes), and how many objects and library files changed since its last commit (*no uncommitted changes* when none). A label: hover it for the counts by kind. |
| **Commit…** | Records the branch you work on as a revision, with a message: opens **Revisions, tags and reviews** on its History page, the message field ready. |
| **Changes since the last commit…** | What a commit would record: the branch's last revision compared with it as it is now (the Changes page of the same window). Nothing is changed. |
| **Working on…** | The branch and the routes you work on, and the branches shown beside it, in one window ([Working on chosen routes](working-on.md#the-window)). |
| **Branches…** | The window listing every branch: the one you work on, those shown, the routes each covers, its state; describe, rename, delete ([below](#the-branches-window)). |
| **New branch…** | A branch over routes: the [Routes page](versions.md#the-routes-page)'s **New branch**, its routes ticked as your **working set** (else the routes you work on, View › Working on), made from the routes' mains — or a tag, a revision or another branch, chosen there. In a project without route histories (opened read-only, as written by an earlier version): the **New branch** window, a copy of the branch you work on covering every route ([below](#the-new-branch-window)). You keep working on your branch until you choose the new one. |
| **Widen to route…** | The branch you work on covers one more route: the Routes page's **Branches over routes**, the branch chosen, its **Widen** (its maker or an admin; a branch over routes that is open). |
| **What this branch changes…** | The page of the branch you work on: routes covered, reached and read live, objects by kind, sections and structures whose results change, library files, shared towers, circuits, overlaps; checks and impact on demand ([What this branch changes](versions.md#what-this-branch-changes); a branch over routes). |
| **Bring in changes…** | A branch over routes: the mains' changes since it started (a stage: its parent's), shown on the Routes page before **Bring in**. Another branch: what changed on another branch (by default main) brought into yours ([below](#the-bring-in-changes-window)). |
| **Submit for review…** | A branch over routes: the Routes page's **Members and rights**, where it is submitted with its reviewers and the routes needing approval are shown. Another branch: the **Submit for review** window ([below](#the-submit-for-review-window)). Greyed out on main. |
| **Merge…** | A branch over routes (or main): the Routes page's **Branches over routes** with the branch chosen — **Merge all at once…** or one merge group at a time, each showing what it does before **Merge** (from main: **Work on main** there). Another branch: the [Reviews page](versions.md#the-reviews-page), where an approved review is merged. |
| **Members and rights…** | A branch over routes: its maker and members, what each may edit on it, its review and approvals per route, what was done on it ([Rights on branches over routes](versions.md#rights-on-branches-over-routes)). Otherwise the project's edit rights (the [Rights page](versions.md#the-rights-page)). |
| **Description of *name*…** | What the branch you work on is for ([below](#descriptions)). |
| **History ›** **By route…** | Each route's history, main and tags; the snapshots (the Routes page's **Route histories**). |
| **History ›** **By change…** | Every change of the whole model, newest first: the **History** page of **Revisions, tags and reviews** (its other pages: changes between two revisions, merging, reviews, rights, routes). |
| **History ›** **By branch…** | The **Working tree**: the branches through time ([below](#the-working-tree)). |
| **History ›** **Operation log…** | Every edit, one entry each: who did what; admins reverse entries. |
| **Tags…** | The tags of each route (the Routes page's **Route histories**: a route's tag at one of its revisions). |
| **Offline copy ›** **Export line as bundle…** | Writes the committed revisions of the branch you work on to one file, to carry to another copy of the project (see [Offline work](versions.md#offline-work)). |
| **Offline copy ›** **Import bundle…** | Reads such a file: its branch is made, or moved forward, under a name you choose; a small window reports what was added. |
| **Offline copy ›** **Export working set for offline work…**, **Check the offline working set…**, **Make the bundle of offline work…**, **Bring offline work back…** | A network's working set taken offline and its work brought back onto a branch (2026-11-21): see [Offline working sets in OHL-Design](offline-working-set.md). |
| ☐ **whole branches (else only what differs)** | Draw the branches shown whole; by default only what differs from the branch you work on. |
| ☐ *branch* … | Tick to show a branch next to yours, in its colour; untick to hide it. |

An entry that does not apply to the branch you work on is greyed out, and
its hover says why (*What this branch changes…* on main, for example).

![The Versions menu on a branch over routes: Working on: branch works on branch (route branch) · no uncommitted changes; Commit…, Changes since the last commit…; Branches…, New branch…, Widen to route…, What this branch changes…, Bring in changes…, Submit for review…, Merge…, Members and rights…, Description of works on branch…; History, Tags…; Offline copy; the branches shown next to it](../images/project/versions-menu-branches.png)

The **status bar** at the bottom of the window says the same at all
times: **branch: *name* (routes *A*, *B*)** (*branch: main (every route)*),
followed by a dot (•) while the branch has uncommitted changes. Hover it
for the counts; click it to commit.

<a id="the-project-lines-window"></a>

## The Branches window

**Versions › Branches…**: one row per branch (its title was *Project
lines* until 2026-12-11).

| Column | |
|---|---|
| **work on** | The branch you work on (●). Click another to work on it: it is read and solved again; tick the branch you left under **show** to keep seeing it. |
| **show** | Shown next to the branch you work on. The branch you work on is always shown. |
| **branch** | Its name, in its colour when shown. Hover for who made it, when, from what, and how many objects it holds. |
| **routes** | The routes it covers: *every route* for main and for a project line made before branches over routes; for a branch over routes its routes, and those it reaches through shared towers. |
| **state** | *main*; a branch over routes *open*, *kept as a stage*, *merged* or *dropped*; otherwise *open*. |
| **made by** | Who made it (*main* for main). |
| **objects** | Structures, sections, jumpers, routes and settings it holds. |
| **Description…** | Its description: read it (hover shows its start), edit it if you may. |
| **Details…** | A branch over routes: the Routes page's **Branches over routes** with it chosen (what it changed route by route, merge groups, overlaps, what is done with it). |
| **Rename…**, **Delete…** | Greyed out when you may not (hover says why). |

The actions on the branch you work on are in the Versions menu (one entry
each); the window has none of its own.

- **Rename** a branch: its history, reviews, and whoever works on it follow
  the new name.
- **Delete** a branch: it goes with its uncommitted changes. Its committed
  revisions stay in the file: **New branch from it…** on a revision
  (History › By change…) brings it back. Its open reviews are closed.
  Whoever was working on it is moved to another branch. The branch you
  work on and the project's only branch cannot be deleted. Deleting is not
  undone with ⌘Z.

![The Branches window: main and two branches over routes (alternative, works on branch), work on, show, branch, routes, state, made by, objects, Description…, Details…, Rename…, Delete…](../images/project/project-lines.png)

Every window of this page has **… : user guide ↗** at its top, opening
its section here: **Branches** this one, the others below.

<a id="the-new-project-line-window"></a>

### The New branch window

A branch covering every route, a copy of a branch or a revision (titled
*New project line* until 2026-12-11): **New branch from it…** on a revision
(the History page of Revisions, tags and reviews, the working tree) in a
project without route histories, and **Versions › New branch…** there. In a
project with route histories, **New branch from it…** opens the Routes
page's **New branch** made from that revision.

| Control | Default | What it does |
|---|---|---|
| **name** | the next free *phase N* (*phase 1*, *phase 2*…) | The new branch's name. |
| **copy of** | the branch you work on as it is now (from a revision: that revision, in words) | What the new branch starts from: a revision, or any branch *as it is now* — its uncommitted changes included. |
| **Create** | | Makes the branch (yours: you and the admins may rename or delete it). You keep working on your branch; choose the new one in Branches. |
| **Cancel** | | Nothing is made. |

### The Bring in changes window

![The Bring changes into main window: its user guide button; the note; changes of stage 1; Bring changes of stage 1 into main, No conflict: everything combines by itself, and what else comes in; Bring in and Cancel](../images/project/bring-in-changes.png)

**Versions › Bring in changes…** (the window *Bring changes into* ***your line***): what
changed on another line, brought into the line you work on.

| Control | Default | What it does, and what is kept |
|---|---|---|
| **changes of** | the main line | The line whose changes come in (each with who made it on hover). Choosing another drops what was settled. |
| the merge, as on the [Merge page](versions.md#the-merge-page) | | Its heading, the objects both lines changed (*keep this line's* / *take name's* / *keep both*, **Show**), what it changes object by object, **Engineering impact**. |
| **Bring in** | | Greyed out until every conflict is settled. First **records both lines' uncommitted work** as a revision of each line's own, then brings the changes in as listed: the merged working state and a merge revision on your line (or your line moved forward when it had no changes of its own) — all of it or nothing. The other line is not changed. |
| **Cancel** | | Nothing is changed. Closing with choices made asks first (**Drop them and close** / **Keep settling**). |

### The Submit for review window

**Versions › Submit for review…** (the window *Submit* ***your line*** *for review*;
not on the main line): asks for the line you work on to be merged into
the main line.

| Control | Default | What it does |
|---|---|---|
| **note** | empty | What to look at (*stage 1 ready: structures 12 to 20 replaced*). |
| **Submit** | | Uncommitted work is first committed (the note as the message, else *name submitted for review*); then the review is made, into the main line, with no reviewers named. A reviewer or an admin approves and merges it on the [Reviews page](versions.md#the-reviews-page); the main line changes only then. |
| **Cancel** | | Nothing is made. |

### The Rename and Delete windows

| Window | Controls | What is changed |
|---|---|---|
| **Rename branch *name*** | **new name**, **Rename**, **Cancel** | The branch's name; its history, reviews and whoever works on it follow. |
| **Delete branch *name*?** | **Delete**, **Cancel** | The branch and its uncommitted work go; its revisions stay in the file (**New branch from it…** brings it back); its open reviews are closed; whoever works on it is moved to another branch. Not undone with ⌘Z. |

## The working tree

**Versions › History › By branch…** draws the history of the branches
(the project lines). The oldest is on the left
and time runs to the right: one column per revision, with the date under
the first of each day. **Working tree: user guide ↗** at its top opens
this section.

![The Working tree window: the main line on top and stage 1 below, made from it, a dot per revision, the latest larger, and stage 1's open dot (work not committed); the description of the line you work on below the tree](../images/project/working-tree.png)

- **One lane per line**, the main line on top, each in its colour; *(you)*
  marks the line you work on. A line's lane starts where it was made from
  another, joined to it by a curve. Hover a line's name for who made it,
  when, and from what.
- **A dot per revision.** The larger dot is the line's latest revision; a
  ringed dot is a **merge** (changes brought in, or a review merged), joined
  to the line the changes came from. Tags are written above their revision.
- **An open dot** after a line's last revision means it has work not
  committed yet.
- **Grey, *lines deleted*:** revisions of lines that no longer exist.
- **The description** of a line is shown below the tree in a box of fixed
  height that scrolls. It is the line you work on at first; click a line's
  name, a revision, or an open dot to show that line's. **Edit…** opens it
  (editable by its creator or an admin).
- **Click a revision** for its message, author, time and line.
  - **New branch from it…** starts a branch from that revision: *copy of*
    names it in words (its line, when, its message, e.g. *main at
    06.10.2026 14:32 — T2 corrected*); the list also offers each line as it
    is now.
- **A line with nothing committed of its own yet** has a small ring where it
  started (click: the revision it started from).
- **Click an open dot** to see a line's uncommitted work. On the line you
  work on, type a message and **Commit** it there.
  - **Roll back** (admins only): choose the line (by default the
    revision's own) and confirm. The line's state becomes the revision's.
    The line's uncommitted work is recorded first, and the rollback is
    recorded as a new revision, so nothing is lost and a rollback can itself
    be rolled back. Others who work on or show that line see it change.
    Designers see *Rolling a line back: admins only*.

A line whose changes were merged into another by a *fast-forward* (the other
line had not changed meanwhile) shares its revisions with it: they are drawn
on the upper lane.

### Descriptions

Every line has a **description**: free text such as its scope, the
assumptions behind it, or its status. It may be long (up to 20 000
characters). It is edited in a box of fixed height that scrolls, from the
Branches window (**Description…** on its row) or from the Versions menu
(**Description of *name*…** for the branch you work on). The working tree
shows it below the tree (see there). Who may edit it is who may rename the
line: its creator or an admin; the main line, an admin. The others read it.
It is kept in the project and follows a rename.

The window **Description of *name*** (**Description: user guide ↗**, this
section): the text in its box, then **Save** and **Cancel**; for those
who may not edit it the box is read only (*Read only:* why) with
**Close**. **Save** is one change of the project, logged.

### Who may do what

| | Viewer | Designer | Admin |
|---|---|---|---|
| Choose the line to work on, show lines | yes | yes | yes |
| Edit the line worked on | — | yes | yes |
| Make a new line | — | yes (it is theirs) | yes |
| Rename, delete or describe a line | — | their own lines | every line |
| Rename, delete or describe the **main line** | — | — | yes |
| Bring in changes | — | yes | yes |
| Submit a line for review | — | yes | yes |
| Approve and merge a review | — | if named reviewer | yes |
| Roll a line back (working tree) | — | — | yes |

Admins can also **protect** a branch (Versions › History › By change…, the History page): it then changes only
through admins or approved reviews.

## A stage, step by step

1. On main, **Versions › New branch…**: name it *stage 1*, tick the routes
   it works on, **Make the branch** (in a project without route histories
   the New branch window: name it, **Create**).
2. **Versions › Branches…**, click *stage 1* under **work on**. Edit it:
   replace structures, restring sections… The main line does not change. Tick
   *main* under **show** to see it next to your stage.
3. Meanwhile, a colleague corrects structure T3 on the main line. Your stage does
   not change. When you want the correction, choose **Versions › Bring in
   changes…**, *changes of: main*.
   - If you did not change T3 yourself, it simply comes in: the window says
     **No conflict**. Press **Bring in**.
   - If you changed T3 too, the window lists *structure T3* under **Bring
     changes of main into stage 1**. Choose **keep this line's** or **take
     main's** (or **All: …** for every object listed), then **Bring in**.
   - If both of you *made* an object under the same id (each added a
     structure T13), the row also offers **keep both**: yours stays T13,
     main's comes in as *T13 (2)*, and what refers to it on main (sections
     through it, jumpers, alignment points) follows.

   It is refused, changing nothing, while an object is not settled.

   **Reading a conflict.** Each object both lines changed is one row of a
   list that scrolls (drag the grip under it to make it taller). The row
   opens to the fields in question, in three columns: **common** (the
   value both lines started from), **this line** and the other line — in
   words: a position as *moved 4.0 m east, 1.2 m north*, a tension, sag,
   temperature or angle with its unit and its difference (*12.50 kN
   (+0.50)*), a type or cable by its name, a list by its count (*4 points,
   2 differ*). The choice on the row settles the whole object; where the
   fields combine, each field also has its own choice (*this line's* /
   *main's*) — e.g. your position with main's type. **Show** selects the
   object and brings the views to it, as it is on your line; tick *main*
   under **Versions › Shown next to it** to see main's next to it.

   What you settled is kept while the window is open and through a refusal;
   choosing another line under *changes of* drops it (it belonged to the
   line before), and closing the window with choices made asks first.
   Everything the other line changed that you did not touch comes in as it
   is; after the bring-in, **Revisions, tags and reviews › History ›
   Diff** of the new revision lists all of it.
4. When the stage is ready, choose **Versions › Submit for review…**, with a note. Uncommitted work is committed first.
5. A reviewer or an admin opens **Versions › Revisions, tags and reviews › Reviews**, checks the
   changes (**Changes**, with the engineering impact), **approves**, and
   presses **Merge…**: a window shows what the merge changes in the main
   line and, where both lines changed the same object, the same list of
   conflicts as Bring in, to settle there. **Merge** in that window makes
   it — whichever line the reviewer works on. Only then does the main line
   change. If the stage changes after approval, it must be submitted again.

Starting a line, bringing in changes and submitting a review record the
lines' state as **revisions** (Versions › Revisions, tags and reviews shows them): they are the
common ground the next bring-in or merge compares against. Under the hood, project lines are the
branches of the project's version history; see
[Versions, branches and reviews](versions.md).

## On a server

Each user works on their own line, and their requests carry it.
Edits of a line reach everyone, but they only change what users who work on
that line, or show it, see. When someone renames the line you work on, you
follow it. When someone deletes it, you are moved to another line and told
so. Soft locks are per line: holding T3 on *stage 1* does not block T3 on
the main line. The web client shows the main line.

## On the drawings

Other branches can be drawn on the plan and profile sheets with the
line worked on, each in a **role** (existing, project, to be removed,
decommissioned …) the sheet template styles — e.g. the existing line
thin, the new one thick, what is removed in its own colour: Plans & sheets › Profile sheets… › **Versions of the line, roles**, or `ohl drawing PROJECT.ohl
--version "as built=existing"`. See [Sheet
templates](sheet-templates.md#versions-of-the-line-kinds-and-roles).

## Your choice is remembered

The line you work on and the lines you show are remembered on your computer
for each project, like the other display choices. The project opens on them
next time.

## Projects made before

Projects saved by earlier versions kept **frozen** project lines (*Create
line* saved a copy that could not be edited). They are converted when the
project is opened: each becomes an editable line of the same name and
creator. Their working state is the one saved. They have no revision in
common with the main line, so bringing changes between them compares
whole objects.

A project opened by this version is marked as project schema 6 (its
lines can be kept as differences; 7 since 2026-12-10) and can then no longer be opened by
earlier versions: they say the project is newer than they support. Lines
of older projects stay as they are when opened; only lines started from
then on are kept as differences.

## On the command line

```bash
# on the example project (Project files › The example project) with the user ben
# (ohl project user example.ohl --by tester ben designer):
ohl project branch example.ohl "stage 1" --user ben          # a new line from the one the file opens on
ohl project checkout example.ohl "stage 1" --user ben        # the commands act on it from now on
ohl project apply example.ohl --user ben '{"op": "move_structure", "id": "T6", "position": [660, 280, 504]}'
ohl project checkout example.ohl main --user tester             # back to the main line
ohl project branch example.ohl                               # list the lines (branches) and tags
ohl project branch example.ohl "stage 1" --delete --confirm --user ben
ohl project history example.ohl                              # the revisions with their lines and tags
```

`checkout` also sets the line the file opens on; nothing else changes.
