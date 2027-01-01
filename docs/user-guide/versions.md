# Versions, branches and reviews

A project file (`.ohl`) keeps its own version history, like source code in
git (DESIGN_GOALS §7, [ADR-0010](../adr/0010-version-control.md)):

- a **revision** records the line and its library files as they
  are, with author, time and a message ("Raised T12 by 3 m for the road
  crossing");
- **branches** hold design alternatives and what-if scenarios; `main` is the
  first;
- **tags** name revisions for good ("IFC rev B — issued for construction");
- **diff** shows what changed between two revisions, object by object and
  field by field, and its **engineering impact** (sags, tensions,
  clearances of the sections touched);
- **merge** brings a branch back, object by object and field by field;
  conflicting changes are listed and settled one by one;
- **revert** makes a revision undoing another's changes.

The operation log (`ohl project log`, Versions › History › Operation log…) still records every
command; revisions are the named states between them.

## The working state

Every branch has a **working state** of its own
(see [Branches and stages](project-lines.md)): what you edit is the
working state of the line you work on. Commands change it as before (each
logged, undoable per user and per line). A **commit** records it as a
revision of that branch. **Check out** chooses the line you work on: nothing
changes, uncommitted work stays on its line. A tag or revision is not worked
on directly: make a line from it (`branch NAME --at TAG`). In the desktop
app, the line you work on is chosen per user (Versions › Working on…); on
the command line, `checkout` also sets the line the file opens on.

In server mode every user works on their own line; a merge changes the line
it merges into, for everyone who works on or shows that line.

Not under version control: point clouds, terrain surfaces, project settings,
users and the operation log.

## On the command line

```bash
# on the example project (Project files › The example project), with two more users:
ohl project user example.ohl --by tester ben designer
ohl project user example.ohl --by tester rita admin
ohl project status example.ohl                          # branch, uncommitted changes
ohl project commit example.ohl --user tester -m "as imported"
ohl project branch example.ohl "route B" --user ben     # a new line: a copy of the current one
ohl project checkout example.ohl "route B" --user ben
ohl project apply example.ohl --user ben '{"op": "move_structure", "id": "T6", "position": [660, 280, 504]}'
ohl project diff example.ohl                            # HEAD → working state, field by field
ohl project diff example.ohl --impact                   # … and the sections solved on both sides
ohl project commit example.ohl --user ben -m "T6 east of the road"
ohl project history example.ohl                         # revisions with branches and tags (--limit, default 50)
ohl project checkout example.ohl main --user tester
ohl project merge example.ohl "route B" --user tester --preview
ohl project merge example.ohl "route B" --user tester
ohl project tag example.ohl "IFC rev A" --user tester --note "issued for construction"
ohl project revert example.ohl 3f2a9c1e --user tester      # a new revision undoing 3f2a9c1e
ohl project branch example.ohl                          # list branches and tags
```

Revisions are named by a branch, a tag, `HEAD`, or the start of their id
(at least 4 characters).

`diff FROM TO` compares two revisions; without `TO` the working state;
without either, the head and the working state. `--brief` lists the objects
only.

### Engineering impact

A route pinned to library releases of its own is solved with them, on each
side with those it held then (*built 2026-12-31, in active development, not
approved yet*). What a route reads otherwise is a line of its own in the list of differences, here and
in the window — *Route R: structure type X of file F, from version 01234567
(release P1) to version fedcba98 (release P2)* —, and the sections it touches are solved.
Revisions made by a version before 2026-12-31 do not keep the releases: those
held now are taken, and that is said.

`ohl project diff … --impact` solves every section the change touches —
changed sections, sections through changed structures, every section when a
library file changed — on both sides, each with its own libraries, and
lists per section the largest sag, the largest tension and the smallest
vertical clearance to the ground, for example:

```text
engineering impact in "15 °C" (1 sections in 25.7ms, ground: surface DTM):
  section                  max sag, m         max tension, kN       min clearance, m
  S3              6.86 → 7.02 (+0.16)    22.15 → 21.90 (-0.25)    11.40 → 11.12 (-0.28)
```

The weather case: `--weather FILE [--case NAME]`, or still air at
`--temperature` (15 °C). The ground: `--surface NAME`, default the surface of
the checks, else the only one the project keeps. Wires missing in a state come from `--library` (default: the
shipped libraries). Limits: `--max-sections` (500) and `--time-limit`
(60 s); what is left is reported as not solved.

In OHL-Design **Engineering impact** stands on the Changes page, with a merge, a
revert and a branch's changes. Above its table it names the ground the clearances
were measured to when it was worked out (since 2026-12-31): *Ground: terrain surface
"survey 2026"*; below it, in red, what of that ground is not on the safe side: made
from the LiDAR points, [chosen by nobody](terrain-surfaces.md#no-ground-is-chosen),
or not read. Without a ground the clearances stay empty (*—*).

## Merging and conflicts

`merge` merges another branch into the current one, against their latest
common ancestor (where the two histories cross and there are several, the
plan says which one it takes):

- an object changed on one side only is taken from that side;
- an object changed on both sides is merged **field by field** (one side
  moved T6, the other turned it: both are kept);
- a **library file** changed on both sides is merged **entry by entry**
  (each side added a weather case, a rule or a cable to the same file, or
  changed different entries or different values of one entry: all of it
  is kept, your comments and layout too); only the same value changed
  differently, or an entry removed on one side and changed on the other,
  leaves the file a conflict to settle as a whole;
- a structure's attachment points, wire points and strings (the parts
  with a label) are merged part by part; a section's points along the
  line stay one value;
- a field changed differently on both sides, or an object deleted on one
  side and changed on the other, is a **conflict**.

**Structures numbered on.** A merge follows the structure, not its number:
with a structure added in the middle and the ones behind it renumbered on
one side, what the other side changed on T7 goes to that structure, whatever
its number is now. It is recognised by its data (all the same but for the
id) or by its place (not moved in plan); routes, alignments and their
points, sections, jumpers and spacers in the same way. An object renumbered
*and* moved *and* changed on the same side cannot be recognised: it counts
as deleted, and the new one as added. The same structure given another
number on each side is a conflict of its own (`structure:T6/id`). A number
both sides gave, each to another structure, stays yours; theirs comes in
under a free one (`T9 (2)`), which the listing says.

Conflicts are listed with their key, the common value and both sides; the
merge is refused until each one is settled:

```text
$ ohl project merge example.ohl "route B" --user tester
route B (fbf339818a): three-way merge, common ancestor d249e078b6
  conflict structure:T6/position: base [640.0,280.0,504.0], ours [1490.0,400.0,505.0], theirs [1500.0,400.0,505.0]
error: refused: 1 conflict(s) to settle (choose ours or theirs for each): structure:T6/position
$ ohl project merge example.ohl "route B" --user tester --choose structure:T6=theirs
```

`--choose KEY=ours|theirs` settles one conflict; an object's key
(`structure:T6`) settles all its fields; library files have keys
`library:cables/acsr.ohlw`. Where **each side made an object under the same
id** (both added a structure T13), the listing says so and
`--choose structure:T13=both` keeps both: ours as it is, theirs as
`T13 (2)`, and what refers to it on their side (sections through it,
jumpers, alignment points) follows. A merge is written as a whole or not
at all. The merged line must be valid like after any
command (a section cannot run through a structure the other side deleted);
otherwise the merge is refused with the reason. A branch with nothing new
of its own is simply moved forward (fast-forward). The merge is one logged
command in the working state and a revision with two parents.

`revert` works the same way: the changes of one revision are taken out of
the working state; changes made to the same fields since are conflicts.

### Routes on library releases of their own

A route of a network's line may be [pinned to library releases of its
own](ohl-server.md#the-library-pins-of-a-route-window). Each revision keeps
which ones its routes held, to compare with. A release changed and nothing else
is something to commit too (*library releases of routes changed*): commit it
before you tag. Changed and changed back, it is not. Which one a route reads is for
the pins to say. A state brought back — a revert, a branch rolled back, a merge, a
bundle imported — therefore leaves the routes on the
releases they hold **now**. Where it held others, that is said before (in the merge's or revert's
window), with the result and in the log (*The library releases of their own that route R holds stay as
they are now, not as what is brought in had them*), with each entry that
differs. On a network the routes and library entries you may not see are counted, not named
(*2 more, not shown to you*). Of a revision made by a version before 2026-12-31, which does not keep
them, only that they stay is said. A branch made from a tag or an older revision starts with those
the branch worked on holds. To go back to an earlier release, choose it for the
route again.

A version before 2026-12-31 deleted them instead. OHL-Server lists the routes
that still lack theirs and [puts them
back](ohl-server.md#a-route-whose-entries-are-missing); until then such a route
is NOT CHECKED.

#### A route renamed, deleted or made anew

*Built 2026-12-31, in active development, not approved yet.*

- **Renamed** (or renamed by a merge): the route keeps its own library
  releases, in a project file and on a network, there with its pins. Undo and
  redo take them along. The working sets, saved and open, the mark *out of
  date* and the routes a branch works on name it by the new id too; a working
  set on a network only where its user may see the new id.
- **Deleted**: its releases wait for it. No list, count, bill of parts or check
  has them meanwhile. The route given back by an undo, a revert, a roll-back or
  a merge finds them again.
- **A new route under the id of a deleted one**, typed or renamed onto it, does
  not take them; that is said at once and in the log (*Route R is a new route:
  the library releases of its own that a deleted route R had are not taken
  over*). Undoing it finds the deleted route's again.
- **A merge** that brings a route under such an id takes it for the deleted one
  when the branch holds releases for it, or, for a revision, when the revision
  both come from has the route. Else it is a new route, and NOT CHECKED: *route
  R comes as a new route, without the library releases of a deleted one
  (wires)*; its results are marked out of date. If it is the same route after
  all, choose its releases again: with a lighter wire or a weaker type than its
  own, its sags, tensions and loads can come out too low.
- **Offline work or a merge** holds a rename as one route deleted and one made.
  It counts as a rename where all the alignments went onto the new route and
  nothing but the id changed. Where its data changed too, or it has the
  alignments of several deleted routes or only some of one's, that is not
  certain: the route is a new one and NOT CHECKED, *route S may be route R under
  another id: its library releases (wires) are not taken over*. Choose them
  again if it is the same route. (A branch that holds the releases on the new id
  tells it: then they go along.)

A route can also come back when its releases were given to no one any more (a
new route had its id in between). It is then read with the line's own
libraries, and that is said in red: *NOT CHECKED: route R is back without the
library releases it once held (wires)* — of a revision that keeps them, when it
held some then —, its results marked out of date on the
main branch. Choose its releases again, then check the route.

## Branches and tags

`ohl project branch example.ohl NAME --user U [--at REV]` makes a branch;
`--protect` (admins) protects it and `--unprotect` lifts that: a **protected** branch is changed only by
admins or by merging an approved review. `--delete` lists what goes with the
branch (open reviews closed; revisions only on it stay in the file, reachable
by id) and deletes it with `--confirm`. Tags are made with `ohl project tag`
and deleted by admins (`--delete --confirm`).

## Route histories

*Built 2026-12-11, in active development (not approved yet); the first
part of the versions per route (roadmap O17). Branches over routes are
[below](#branches-over-routes); in the desktop app both are on the
[Routes page](#the-routes-page); the history of the whole line above
works as before.*

Each **route** of the project keeps a history of its own beside the
history of the whole line. Every commit, merge or revert makes a **route
revision** on each route whose objects it changed — a structure moved on
route `main` gives a revision of route `main` only; a tower shared by two
routes (a Y connection, a portal ending two routes) is on both, so moving
it gives a revision of each, made together as one change. A section, a
jumper or a spacer is on the routes of its structures and sections, a
circuit or a system on those of its sections, a structure group on those
of its structures. What is on no route — the line's settings, the
performed checks' reports — and the library files are kept in **the
model's own history** (named `model` on the command line).

```bash
ohl project route-history example.ohl                    # each route's main and tags
ohl project route-history example.ohl main               # route main's revisions, newest first
ohl project route-history example.ohl main --objects     # … with the objects each changed
ohl project route-history example.ohl main --log         # … with the edits (operation log) in each
ohl project route-tag example.ohl main "issued for construction" --user tester
ohl project snapshot example.ohl "before the works" --user tester   # admins: every route's main now
ohl project snapshot example.ohl                         # list the snapshots
ohl project check-routes example.ohl                     # every revision rebuilt from its routes
```

- In a route's history an object is **added** (new), **joined** (it was
  on another route before — a tower that now also carries the other
  route's wires), **changed**, **left** (it is on other routes only now)
  or **deleted**.
- A **route's tag** names one route's revision ("route B — issued for
  construction"); it is made by who may edit the route (a designer, and
  only on the routes of their working set if they have one) and read
  back as `ROUTE:TAG`. A tag of the whole line (`ohl project tag`) also
  tags every route with its name.
- A **snapshot** names every route's main at one moment; only admins take
  one. A tag of the whole line also makes a snapshot of its name.
- `check-routes` rebuilds every revision of the whole line from its route
  revisions and says whether each one equals it, to the bit, and whether
  every route revision's id is that of its content.
- It also reads what each revision keeps of the [library releases its
  routes held](#routes-on-library-releases-of-their-own), and says how many
  revisions keep it.

A project written by an earlier version has its route histories worked
out from its history when it is opened (once; opened read-only, in memory
only); from then on an earlier version refuses the project.

## Branches over routes

*Built 2026-12-11, in active development (not approved yet); the second
part of the versions per route (roadmap O17). On the command line and, in
the desktop app, on the [Routes page](#the-routes-page) of the version
window.*

A **branch over routes** is the work on some routes of the line: it names
the **routes it covers** — where it is edited — and goes back into the
**mains of those routes**, all at once or a group of routes at a time.
It is a [branch](project-lines.md) like any other (only what it changes
is kept) and a branch over that working set: an edit that would change
another route's own objects is refused, a tower shared with another route
may be changed (the other route is then **reached**: its main gets the
change too when the branch is merged). Another route's object only moved
in the line's order (a whole line replaced in another order) is not
changed: not refused, and the route not reached (2026-12-14).

```bash
ohl project route-branch example.ohl new works-a --route main --user tester  # from the mains now
ohl project route-branch example.ohl new works-a2 --route main --from works-a --user tester  # a stage of works-a
ohl project route-branch example.ohl list
ohl project route-branch example.ohl status works-a     # what it changed, route by route
ohl project route-branch example.ohl widen works-a --route branch --user tester
ohl project route-branch example.ohl narrow works-a --route branch --user tester
ohl project route-branch example.ohl merge works-a --user tester                # all at once
ohl project route-branch example.ohl merge works-a --route branch --user tester # one merge group
ohl project route-branch example.ohl bring-in works-a --user tester
ohl project route-branch example.ohl compare works-a --other works-b
ohl project route-branch example.ohl stage by-pass --user tester    # kept as a stage, never merged
ohl project route-branch example.ohl close by-pass --tag by-pass-built --user tester
```

Work on the branch as on any other (`ohl project lines`, the
desktop app's **Versions › Working on…**), commit, then:

- **status** lists, per route, the objects the branch **added, changed
  and deleted** since it started (its committed revisions only), the
  routes it **reaches**, whether a route's main moved on since (*bring
  in*), its **merge groups** and its **overlaps** with the other open
  branches: the same object changed by both, an object one deletes that
  the other's changed objects name, structures each added within 1 m of
  each other. An object **both added** under one id (two imports give
  their new objects the same fresh ids) is the same object only at one
  place — structures and points within 1 m, sections and jumpers on the
  same structures; elsewhere they are two objects and no overlap
  (2026-12-12; an object without a place, a spacer for one, is told).
  Overlaps are told, never blocking: whoever merges second brings in and
  settles. An object only **moved in its list** — the same object at
  another place in the line's order, as when a whole line is replaced
  in another order — is no change (2026-12-14): it is not listed, does
  not make its route changed or reached and is no overlap. (An import
  keeps the project's order anyway, new objects at the end:
  [Import and export](import-export.md#the-order-of-the-objects).)
- **merge** (from the main line, its changes committed) merges the branch
  into the mains three-way, route by route — base: the branch's start on
  the route, ours: the route's main now, theirs: the branch — and writes
  **one change**: a revision of the main line with a route revision on
  every route it changes, each with the branch's route revision as its
  second parent. Conflicts are settled as in [Merging and
  conflicts](#merging-and-conflicts); a merged line that is not valid is
  refused, nothing kept.
- **merge --route** merges one **merge group**: routes are in one group
  when an object the branch changed lies on both (a shared tower changed
  goes with both its routes; the model's own history — library files,
  the line's settings — with every route). The routes merged leave the
  branch; the others stay open. Asking for one route of a group is
  refused: the group goes together.
- **bring-in** (working on the branch) brings the mains' changes in — a
  merge of the main line into the branch — and starts the branch's routes
  again from the mains now.
- **A stage** (`new … --from BRANCH`) starts from another branch's
  head, brings in from it and merges into it as any branch does
  (`ohl project merge` while working on the parent); it goes into the
  mains only once its parent is merged. **Kept as a stage** (`stage`), a
  branch is compared and drawn but never merged (a temporary by-pass for
  the building time); `close … --tag` tags it when built and drops it.
- **compare** diffs two branches (alternatives for the same stretch) and
  counts, per route, the objects that differ. An object only moved in its
  list is no difference here either (2026-12-15): two alternatives that
  hold the same objects in another order compare equal, and an object
  that differs is shown without its place.

Only the branch's maker or an admin widens, narrows, keeps, drops or
closes it. The branches are kept in the project file as any other, the routes they cover in
notes beside them: no format step, and an earlier version opens the
file with them as branches of every route.

**The routes a branch does not cover are read live.** When you work on a
branch (**Work on it**, `ohl project checkout`) and before it brings in,
every route it neither covers nor changed whose main moved on since is
taken from its main as it is now: the branch reads the network as it is,
not as it was when the branch started. No revision is written: one entry
of the operation log (kind *live*, which undo never takes back) changes
the branch's working state, and that route starts again from its main
now; the branch's next commit carries it. A route the branch changed
(through a shared tower) stays as it was until you bring in; so does a
route whose changed objects also lie on such a route.
`ohl project route-branch example.ohl refresh works-a --user tester`
does the same on demand.

### What this branch changes

*Built 2026-12-11, in active development (not approved yet); the third
part of the versions per route (roadmap O17). On the command line and on
the [Routes page](#the-routes-page) of the version window.*

One page per branch over routes says what the work implies:

```bash
ohl project branch-summary example.ohl works-a              # as text
ohl project branch-summary example.ohl works-a --json       # as JSON
ohl project branch-summary example.ohl works-a --html works-a.html --checks
ohl project branch-summary example.ohl works-a --impact --temperature 40
```

- **Routes**: covered, **reached** (changed without covering them,
  through shared towers), merged already, the alignments touched, the
  **merge groups**, and for each route it does not cover how it is read:
  *live* (as its main is now), *its main moved on* (read live when the
  branch is next worked on), *changed by the branch* (as it was until
  brought in), *merged already*.
- **Objects** added, changed, deleted and **replaced**, by kind; a
  replacement is a new structure within 1 m of one the branch deleted, by
  place alone (2026-12-12: a tower replaced in place by an import, its
  sections made again under new ids, is a replacement, not a deletion and
  an addition), each deleted one paired once with the nearest; its line
  names the sections that named the old one and name the new one, if any
  (a rule of the page, not of the file). An object only joining or leaving a route (an alignment
  moved near it) is not counted as changed; the route is (merge groups,
  routes reached). An object only moved in the line's order (its value
  the same) is not counted at all, nor its route (2026-12-14).
- **Wires and loads**: the sections whose wire changes (changed, or
  through a structure changed) and the structures whose loads change (on
  those sections, changed themselves, or in a changed structure group).
- **Library**: the library files added (new to the network: a library
  request each), changed, removed, or renamed (the same text under
  another name), and the wire and structure types the changed objects
  name.
- **Shared towers and circuits**: each structure changed that lies on
  several routes, the routes it reaches and whether their review is
  needed (a route the branch does not cover); each circuit changed or
  with sections changed, with its routes.
- **Overlaps** with the other open branches: the same object changed (an
  object both added under one id only where both lie at one place), an
  object one deletes that the other's changed objects name, structures
  each added within 1 m. Told, never blocking.
- **Checks** (`--checks`, worked out when asked): each performed check
  (its report) of the main line against the branch's — *stale* (an object
  the branch changed differs from what it ran on), *passing*, *failing*,
  *newly failing*, *result not read* (the report keeps no count of
  failures the page knows), *not on the branch*. Never *passing* by
  default.
- **Engineering impact** (`--impact`, worked out when asked): the
  sections it touches solved before (its changed objects as at its
  bases) and after, as for a diff ([engineering impact](#engineering-impact)).

The page is worked out from the branch's own changes over its bases
(nothing compared whole) and kept current with each command: the objects
a command changed are read again, nothing else. A user who may not see
some objects gets them counted (*3 objects you have no access to*), never
named. The HTML file has no script and asks nothing from outside.

### Rights on branches over routes

*Built 2026-12-11, in active development (not approved yet); the fourth
part of the versions per route (roadmap O17). On the command line and on
the [Routes page](#the-routes-page) of the version window, in a project
file; on a network's server they come with its branches over routes
(R5).*

The project's three roles and its [grants](#who-may-edit-what) stay.
What a branch over routes adds:

- **Who works on it** — its commands, Undo and Redo, commits, bringing
  in, submitting and merging it: its **maker**, the project's **admins**
  and its **members**, the users given a grant on it. A designer who is
  none of them does not edit someone else's branch (*branch "works-a" is
  ben's: cat may not work on it*); they still see it and its page.
- **A grant on a branch** names the branch and the **routes** it is
  given on (none named: the routes the branch covers then), besides the
  kinds, objects and area of every grant. Its member may change, **on
  that branch only**, the objects it covers that lie on one of its routes
  — before and after the change; a section, jumper or spacer on several
  routes only with a grant on each of them; the line's settings and
  library files only by a grant naming `meta` or `library`. It never
  counts on main or on another branch, and the member's own grants of
  the project do not count on the branch.
- **Capped by its giver**, read at each use: a grant given by an admin
  is limited by nothing more; one given by the branch's maker by what
  the maker may edit (their own grants) while they are a designer — the
  maker's rights narrowed, or the maker made a viewer, and the member
  loses as much at their next command.
- **Who gives and takes back**: the branch's maker or an admin; a grant
  is taken back by them or by its giver.
- **Widened**, a branch extends no grant: a member given route A gets
  nothing on route B by the widening. The grants not given on the new
  route are listed (`members`), and each one ticked is extended
  (`extend`) by the maker or an admin.

```bash
ohl project grant example.ohl --by ben --subject cat --branch works-a --route branch --kind structure
ohl project grant example.ohl --branch works-a                      # the grants on it
ohl project grant example.ohl --by ben --branch works-a --revoke 1
ohl project route-branch example.ohl members works-a                # maker, members, grants not given on a route
ohl project route-branch example.ohl extend works-a --grant 2 --route main --user ben
```

**Approvals per route.** Into a **protected** main, a branch over routes
is merged only once **each route it changed** has been approved as it is
now, by somebody else than its maker and than the one merging (four
eyes). Its maker, a member or an admin
submits it, naming its reviewers (designers or admins, never its maker);
a named reviewer or an admin approves a route, or every route
still waiting for them, or rejects one. An approval is kept with the branch's last
revision of that route: a later commit **lapses only the approvals of
the routes whose part changed** (a shared tower changed lapses both its
routes). An admin merges alone, without an approval by somebody else
(decided 2026-10-26, as for every review).

**A reject is one route's** (2026-12-25, built, in active development,
not approved yet). The review stays open and the other routes are
approved and merged. The rejected part is merged by nobody, an admin
included, and also where the main is not protected; so is a merge group
that holds it. The reject ends in two ways:

- **the part changes**: change it, commit, then submit it again, alone
  (`submit --route`); the reviewers see that it waits for them again;
- **a reviewer approves the route**, by its name, after the reject.
  Its maker cannot, and submitting it again as it was does not.

`reject` without a route rejects the **whole review**: every route, and
the review is closed. The branch is then submitted again whole.

```bash
ohl project route-branch example.ohl submit works-a --reviewer rita --message "T6 for the road" --user ben
ohl project route-branch example.ohl approvals works-a     # per route: waiting, approved, rejected, lapsed
ohl project route-branch example.ohl approve works-a --route branch --message "clearances fine" --user rita
ohl project route-branch example.ohl reject works-a --route main --message "too close" --user rita   # this route only
ohl project route-branch example.ohl submit works-a --route main --message "2 m further" --user ben   # it again, alone
ohl project route-branch example.ohl reject works-a --message "another corridor" --user rita   # the whole review, closed
ohl project route-branch example.ohl merge works-a --user ben
```

**What was done on it** is kept: made, widened, narrowed, grants given,
extended and taken back, submitted, approved and rejected per route,
merged (whole or a group), kept as a stage, opened, dropped and closed —
with who and when (`ohl project route-branch example.ohl audit
[works-a]`); the approvals are in the review's notes too. Kept in the
project file as notes (no format step): an earlier version opens the
file and ignores them.

## Reviews

```bash
ohl project branch example.ohl main --user tester --protect       # admins only
ohl project review example.ohl --user ben --submit "route B" --into main --reviewer rita --note "T6 moved for the road"
ohl project review example.ohl                                  # list
ohl project review example.ohl --user rita --reject 1 --note "too close to the road"
ohl project review example.ohl --user ben --submit "route B" --reviewer rita   # changed, submitted again
ohl project review example.ohl --user rita --approve 2 --note "fine"
ohl project review example.ohl --user rita --merge 2      # into main, whatever line rita works on
```

A branch over routes is reviewed **route by route** ([Rights on branches
over routes](#rights-on-branches-over-routes)). Reviewers named in the
review and admins approve or reject; a reviewer is
a designer or an admin, never the review's author (a viewer — e.g. someone
who joined a server with the general invitation — is refused as a reviewer
and decides nothing; since 2026-10-26). An approved review is merged by its
author, a reviewer or an admin, also into a protected branch; into a
**protected** branch only after an approval by somebody else than the one
merging it (a reviewer approves, the author merges: four eyes), except
for an **admin**, who merges a review alone, approved or still open
(decided 2026-10-26). A branch changed after its approval must be
submitted again.

## Who may edit what

Admins limit what a user — or every user of a role — may edit:

```bash
ohl project grant example.ohl --by tester --subject ben --kind structure --kind section --area "500,-100;900,-100;900,300;500,300"
ohl project grant example.ohl --by tester --subject role:designer --object T4 --object T5
ohl project grant example.ohl                                   # list
ohl project grant example.ohl --by tester --revoke 2
```

A grant names kinds (`structure`, `section`, `jumper`, `route`, `meta` for
the line settings, `library` for library files), objects (`T12` or
`structure:T12`) and/or a plan area (a polygon, project coordinates). A user
with grants may change only what one of them covers — every object a command
changes, also what a deletion takes along, before and after the change (an
object's plan bounds must lie inside the area). Users without grants edit
what their role allows; admins are never limited. The session checks every
command, so a server refuses the same. Users with grants cannot merge,
bring in changes or revert, which replace the working state at large. A
grant may name a branch over routes (`--branch`): it then counts on that
branch only ([Rights on branches over routes](#rights-on-branches-over-routes)).

## Offline work

A copy of the project file (copied while it is closed, or the copy a client
joining a server receives) shares the revision ids of the original. Work offline on a
branch in the copy, commit, and carry the branch back:

```bash
ohl project bundle copy.ohl --export field --out field.json            # in the copy
ohl project bundle example.ohl --import field.json --user ben          # in the project
ohl project merge example.ohl field --user tester
```

The bundle holds the branch's revisions and their contents (`--as NAME` imports it under another branch name); ids and hashes
are checked when it is read. Not yet: synchronising automatically when the
copy reconnects.

In the desktop app the same is **Versions › Offline copy**: **Export line
as bundle…** writes the committed revisions of the line you work on to a
file (uncommitted changes are not in it: commit first), and **Import
bundle…** reads one (every control of its window:
[The Import bundle window](offline-working-set.md#the-import-bundle-window)).
The files are the same as the command line's, so either side reads the
other's.

## In the desktop app

The top of the **Versions** menu says which branch you work on, the
routes it covers and how many changes are not committed on it — *Working
on: branch works (routes A, B) · 3 uncommitted changes*; the status bar
says the same (**branch: *name* (*routes*)**, with a dot • while there
are uncommitted changes; click it to commit). **Versions › Commit…** and
**Changes since the last commit…** open the window below on its History
and Changes pages; the whole menu is listed in [Branches and
stages](project-lines.md#the-versions-menu).

**Branches over routes in the menu** (O17, R6a; built 2026-12-11, in
active development, not approved yet). Since 2026-12-11 the app's texts
call every design of the line a **branch**: *main* (the mains of every route),
a **branch over routes** (the routes it covers named), or a branch
made before branches over routes (*every route*). The Versions menu
reads as the work on branches over routes, one entry per action, each
opening the one place that does it: **Working on…** (the branch and its
routes), **New branch…** (the Routes page's New branch, its routes your
working set's), **This branch ›** **What it changes…**, **Bring in
changes…**, **Widen to route…**, **Submit for review…**, **Merge…**,
**Members and rights…** (the Routes page with the branch you work on
chosen), **History ›** **By route…**, **By change…**, **By branch…**,
**Operation log…** and **Tags…** (each route's tags). The menu's table is in [Branches and
stages](project-lines.md#the-versions-menu).

**Versions › History › By change…** opens the version window:

- **History**: the revisions newest first (○ a revision, ◎ a merge), with
  their branches and tags — the newest 500 when there are more, said
  above the list; **Commit** with a message; the branches with *Work on
  it* (the branch you edit), *protect* (admins) and *Delete…* (asks
  again, saying what goes with it: whether the branch has uncommitted
  changes, its open reviews); per revision *Diff*, *Tag…*, *New branch
  from it…* (the Routes page's New branch made from that revision; in a
  project without route histories the New branch window asks for the
  name) and *Revert…* (a window shows what undoing the revision
  changes, with the conflicts to settle where its objects were changed
  again since; **Revert** there makes it — refused with uncommitted work).
- **Changes**: two revisions (or a revision and the working state) compared
  field by field; **Engineering impact** solves the touched sections in the
  weather case shown, on the surface of the checks.
- **Merge**: brings the changes of a branch, a tag or a revision
  into the line you work on. Name it and press *Preview*: the page shows
  **Bring changes of *name* into *your line*** — what the merge does, the
  objects both changed (the list of conflicts described in
  [Branches and stages](project-lines.md#a-stage-step-by-step): *keep
  this line's* / *take name's* / *keep both*, the fields in words, *Show*),
  what it changes in your line object by object, and on demand its
  **Engineering impact** (the touched sections solved as they are and as
  merged, in the weather case shown). *Merge* when every conflict is
  settled. It differs from **Versions › This branch › Bring in changes…** in two ways:
  it takes anything that has a revision, and it does not record
  uncommitted work for you — with uncommitted changes the page says so
  before the preview and offers **Commit first**. What you settled is kept
  through that, and through any refusal; previewing something else drops
  it.
- **Reviews**: submit a line, approve or reject with a comment, **Merge…**
  an approved one (into its target, whichever line you work on): its
  window shows what the merge changes and the conflicts to settle, as the
  Merge page does.
- **Rights** (admins): grants listed, revoked, made.
- **Routes**: each route's history, its tags and the snapshots; the
  branches over routes — made, widened and narrowed, merged into the
  routes' mains all at once or by merge group, brought in, kept as a
  stage, compared ([below](#the-routes-page)).

Each branch has its own library files (a new line starts with
those of the line it is made from): a library changed on one line leaves
the others as they are, and a library change is undone like any other.
When a merge or a change of line brings other library files, they are read
again.

### The Revisions, tags and reviews window

![The Revisions, tags and reviews window on its History page: the user guide button; On branch main at a revision — nothing to commit, Refresh; the pages History, Changes, Merge, Reviews, Rights, Routes; the commit message and Commit; Branches and tags with Work on it, protect and Delete…; Revisions with Diff, Tag…, New branch from it… and Revert…](../images/project/versions-history.png)

**Versions › History › By change…** (also **Commit…**, **Changes since
the last commit…**, and on the Routes page the entries of the branch you
work on). At its top, every page:
**Revisions, tags and reviews: user guide ↗** (the section of the page
shown), then where you are — *On branch* ***name*** *at* ***revision***
(or *no revision yet*), *— nothing to commit* or *— uncommitted:* what —
and **Refresh** (read the history again). Then the six pages. Nothing in
this window is computed but the **Engineering impact**; what each button
writes into the project file is said in its row. It needs a project file
(`.ohl`).

#### The History page

| Control | What it does, and what is kept |
|---|---|
| the message field, **Commit** | *Why: raised T12 by 3 m for the road crossing*: **Commit** records the branch you work on and its library files as a revision of its branch, with you, the time and the message (greyed out without a message, or read-only). The working state is unchanged. |
| **Branches and tags** (a row each: kind, name, revision, *protected*, note) | The branch you work on is *(current)*. **Work on it**: that branch becomes the one you edit (nothing changes; your uncommitted work stays on its branch). **protect** (admins): changed only by admins or approved reviews. **Delete…** (not on the branch you work on; who may is [Who may do what](project-lines.md#who-may-do-what)): says what goes with it — uncommitted changes, open reviews — then **Delete** or **Cancel**; its revisions stay in the project (other branches and tags may hold them). |
| **Revisions** (*n*; the newest 500 shown) | Newest first: ○ a revision, ◎ a merge (its parents on hover), its branches and tags, time, author, message. **Diff**: the Changes page against its first parent. **Tag…**: a name (*IFC rev B*) and a note, then **Tag**. **New branch from it…**: the Routes page's **New branch**, made from that revision, its routes your working set's (in a project without route histories: the New branch window, at that revision). **Revert…**: the [Revert a revision](#merge-a-review-and-revert-a-revision) window (not on the first revision). |

#### The Changes page

![The Changes page: its note; From (HEAD) and To (working state), each typed or picked; Compare; here no differences between the last commit and the working state; Engineering impact in the weather case shown](../images/project/versions-the-changes-page.png)

| Control | Default | What it does |
|---|---|---|
| **From** (typed, or ▾: the lines and tags with a revision) | empty: the last commit of the line you work on | The older state: a branch, a tag or a revision id. |
| **To** | empty: the working state | The newer state. |
| **Compare** | | What changed, object by object and field by field (*was → is*), and the library files changed. Nothing is changed. |
| **Engineering impact** | | Solves the sections touched on both sides in the weather case shown (*in "case"*): their sags, tensions and the clearances on the surface of the checks, before and after ([Engineering impact](#engineering-impact)). |

#### The Merge page

| Control | What it does, and what is kept |
|---|---|
| the note | What a merge does; *… has uncommitted changes: commit them first* in red with **Commit first** while the line you work on has uncommitted work (a merge is refused with it). |
| **Changes of** (typed, or ▾), **Preview** | A branch, a tag or a revision. **Preview** works out the merge — nothing is changed: its heading **Bring changes of *name* into *your line***, the conflicts to settle (*keep this line's* / *take name's* / *keep both*, **Show** brings the views to the object), what it changes object by object, and **Engineering impact**. Previewing something else drops what you settled. |
| the message field | *message (default: Merge … into …)*: the merge revision's message. |
| **Merge** | Greyed out until every conflict is settled. Writes as **one unit** — all of it or nothing: the merged line as the working state of the line you work on (one entry in the operation log) and a **merge revision with two parents** (yours and the other's). When your line has no changes of its own since they parted, it is simply **moved forward** to the other's revision (no merge revision). Refused, nothing written, with uncommitted changes, an unsettled conflict, or a merged line that would not be valid (said, your choices kept). The other line is never changed. |

#### The Reviews page

| Control | What it does |
|---|---|
| **Submit** *line* **into** *target* (default *main*), reviewers (comma-separated, the project's users listed), *what to look at*, **Submit** | Asks the reviewers to look at the line's last revision before it goes into the target ([Reviews](#reviews)). |
| *comment for approve / reject* | The comment written with the next **Approve** or **Reject**. |
| a card per review | *#id line ➡ target (state) — author*, its note and the reviewers' notes. **Approve** / **Reject** (its reviewers, while open). **Merge…** (once approved): the [Merge a review](#merge-a-review-and-revert-a-revision) window. |

#### The Rights page

| Control | What it does |
|---|---|
| the grants (id, who, what, note), **Revoke** (admins) | Users without grants edit what their role allows; a user or role with grants edits only what one of them covers; admins are never limited ([Who may edit what](#who-may-edit-what)). The grants on branches over routes are on the Routes page, part **Members and rights**. |
| **Who** (a user, *role:viewer*, *role:designer*), **kinds** (meta, route, alignment, alignment_point, structure, section, jumper, library), objects (*T12, structure:T13*; empty: any), area (*X,Y; X,Y; X,Y*; empty: anywhere), note, **Grant** (admins) | Makes a grant. An area that does not read is said in red and **Grant** is greyed out. |

#### The Routes page

*Built 2026-12-11, in active development (not approved yet).* What the
command line's `route-history`, `route-tag`, `snapshot`, `check-routes`
and `route-branch` do ([Route histories](#route-histories), [Branches
over routes](#branches-over-routes)), in two parts chosen at the top of
the page: **Route histories** and **Branches over routes**. Every button
that changes the project is one operation of the project file (the
operation log lists it). Joined to a **network**, its server tells what is
shown and does what you ask: [the Routes page on a
network](#the-routes-page-on-a-network). Joined to a served project file
(`ohl serve`) the page only reads. A project written by an earlier
version and opened read-only keeps no route histories: the page says so
in red.

![The Routes page, its part Route histories: the routes main and branch and the model's own history, each with its main's revision, its tags and History; route main's revisions with Objects and edits and Tag…; the snapshots with the name and note fields and Take a snapshot; Check the route histories](../images/project/versions-the-routes-page.png)

**Route histories**

| Control | What it does, and what is kept |
|---|---|
| **Routes** (a row each: route, its name, its main's revision, its tags, **History**) | Every route of the line (a route only in the histories says *not in the line now*) and **model**, the model's own history (library files, the line's settings). **History** lists that route's revisions below. Nothing is changed. |
| **Revisions of route *name*** (*n*; the newest 300 shown) | Newest first: ○ a route revision (on hover: the revision of the whole line it is in), ◎ a merge (on hover: its second parent, the branch's revision of the route), its tags, time, author, message. **Objects and edits**: what the revision changed on the route — *added*, *joined* (on the route now, on another before), *changed*, *left* (on other routes only now), *deleted* — and the edits it holds (the operation log's entries), in a box with **Close**. **Tag…**: the route's tag at that revision (below). |
| the tag's name (*issued for construction*), note, **Tag**, **Cancel** | Names that revision of the route for good; read back as `ROUTE:TAG`. Made by who may edit the route (a designer, and only on the routes of their working set if they have one); refused for a name the route has already, `main`, or with a `:`. |
| **Snapshots** (*n*: name, time, by, routes — each route's revision on hover — note) | A snapshot names every route's main at one moment; a tag of the whole line makes one of its name. |
| name (*before the works*), note, **Take a snapshot** | Admins: every route's main now, under that name. Greyed out for others. |
| **Check the route histories** | Rebuilds every revision of the whole line from its route revisions and says whether each one equals it, to the bit (*n revision(s) rebuilt from m route revision(s): each equal, to the bit*, or the problems in red). Nothing is changed; on a big project it takes a while. |

![The Routes page, its part Branches over routes: the branches works on branch and alternative with their state, routes covered and maker; New branch with its name, the routes to tick, from and what the work is; branch works on branch chosen — what it changed on route branch, its overlap with alternative, Work on it, Widen, Narrow, Merge all at once…, Bring in…, Keep as a stage, Drop, Compare with; its merge previewed: no conflict, what it changes, Merge and Cancel](../images/project/versions-routes-branches.png)

**Branches over routes**

| Control | What it does, and what is kept |
|---|---|
| **Branches over routes** (*n*: a row each — branch, state, the routes it covers and reaches, by, what the work is) | Click a branch's name to choose it (below). Its state: *open*, *kept as a stage*, *merged* or *dropped*, and *a stage of …* when it was made from another branch. |
| **New branch** name, the routes to tick, **from** (typed, or ▾: the branches and tags), *what the work is*, **Make the branch** | Makes a branch over the routes ticked, from *main* (the routes' mains now), a tag or a revision, or another branch over routes (a stage of it: its last commit, which must have no uncommitted change). It is a branch of its own; you keep working on yours. Greyed out until it has a name and a route. |
| the branch chosen: its heading, *Covers …; started at revision …*, *Merged already*, *Reaches …* | Who made it, what the work is, where it started (or was last brought in), the routes it changed without covering them (through towers it shares with them). *Changes not committed* in red: only committed work is counted and merged. |
| the table route, added, changed, deleted, library files | What it changed on each route since it started, and *its main moved on: bring in* where the route's main has changed since. |
| *Merge group: …*, *Overlaps with …* | Routes sharing an object it changed go together into the mains (the model's own history goes with every route). An overlap with another open branch — the same object changed, an object one deletes that the other's changed objects name, structures added within 1 m — is told, never blocking. |
| **Work on it** | Your edits go to the branch from now on (edit it as any other, then commit). |
| route ▾ **Widen**, route ▾ **Narrow** | Its maker or an admin: the branch covers one more route, or one less (refused when it changed that route, and for its last one). |
| **Merge all at once…**, **Merge *route + route*…** (one per merge group, when there are several) | From the main line (else greyed out, and **Work on main** is offered): shows the merge below — **Into the mains of …**, the conflicts to settle (*keep this line's* / *take branch's*, **Show**), what it changes in main, **Engineering impact**. |
| the message field, **Merge**, **Cancel** | **Merge** (greyed out until every conflict is settled, main has no uncommitted change and the merged line is valid) writes **one change**: a revision of the main line and a revision of each route it changes, the branch's revision of the route as its second parent. All at once, the branch is *merged*; one group, its routes leave the branch and the others stay open. A refusal is said (*Not applied: …*) and your choices are kept. **Cancel** changes nothing. |
| **Bring in…**, then **Bring in** | While you work on the branch: the mains' changes since it started (a stage: its parent's) come in, its conflicts settled as above; its routes then start again from there. |
| **Keep as a stage**, **Open again**, **Drop** | Its maker or an admin. A stage is compared and drawn but never merged (a temporary by-pass for the building time); a dropped branch stays in the project until it is deleted. A merged branch stays merged. |
| tag name (*by-pass built*), **Close the stage** | A stage built: its last revision tagged with that name, the branch dropped. |
| **Compare with** ▾, **Compare** | Two branches' last revisions compared (alternatives for the same stretch): what differs, and how many objects per route. An object only moved in the line's order is no difference. |
| **What this branch changes…** | Opens the third part of the page, for this branch (below). |

The page's fourth part, **Members and rights**, is greyed out until a
branch is chosen too.

![The Routes page, its part What this branch changes: branch works on branch — the routes it covers and reaches and how route main is read; the objects by kind; the sections whose wire changes and the structures whose loads change; library; shared towers and circuits; its overlap with alternative; Compare the checks, Engineering impact and Save as HTML… (no check performed yet)](../images/project/versions-routes-changes.png)

**What this branch changes** (the branch chosen; greyed out until one is)

| Control | What it does, and what is kept |
|---|---|
| the heading, *Covers*, *Reaches*, *Merged already*, *Alignments touched*, *Merge group* | The routes, as [What this branch changes](#what-this-branch-changes) lists them; kept current with each command (nothing to press). |
| *route …: live …* / *its main moved on …* / *changed by the branch …* / *merged already* | How each route the branch does not cover is read. A route behind its main is read live when you next **Work on it**. |
| the table kind, added, changed, deleted, replaced; *n object(s) you have no access to*; *Structure … replaced by …* | Its objects by kind; the replacements found. |
| **Show:** a button per structure changed (the first 24) | Selects the structure and brings the views to it on the line you work on. |
| *n section(s) whose wire changes; m structure(s) whose loads change* | On hover: the first 40 of each. |
| **Library**, **Shared towers and circuits**, **Overlaps with other open branches** | As the command line lists them. |
| **Compare the checks** | The main line's performed checks against the branch's, in a table (report, check, main, branch, state). Worked out now; said to be stale after the next change. |
| **Engineering impact** | The sections it touches solved before and after in the weather case shown (at most 200 sections, 10 s); stale after the next change. |
| **Save as HTML…** | The page into one HTML file (with the checks if compared), where you choose. |
| **Every object (n)** | Opens the list of every object with how it changed and its routes (the first 300; the HTML file lists all). |

![The Routes page, its part Members and rights: branch works on branch made by tester, covering route branch; tester an admin; Members (1) — contractor may edit structure on branch works on branch (route branch), given by tester, Take back; Give a user edit of every kind on route branch; Review and approvals per route — route branch rejected, Approve and Reject greyed for its maker, Submit again, rejected by checker; Submitted: review #1, reviewers checker, Comment, Reject the whole review; What was done on it (5): rejected with checker's comment, approved, submitted…](../images/project/versions-routes-rights.png)

**Members and rights** (the branch chosen; greyed out until one is)

| Control | What it does, and what is kept |
|---|---|
| the heading, *You … made it* / *are an admin* / *are a member: …* / *are no member* | How you stand to the branch: its maker and admins work on it and give rights on it; a member works on it by their grants; anybody else sees it but does not edit it ([Rights on branches over routes](#rights-on-branches-over-routes)). |
| **Members** (*n*: #, member, may edit, given by and when), **Take back** | The grants on the branch. **Take back** (its giver, the maker or an admin) removes one; its member then edits nothing more by it. |
| *#n … is not given on route …*, **Extend** | After a widening: a grant not given on a route the branch covers now. **Extend** (the maker or an admin) gives it there too; until then its member edits nothing of that route. |
| **Give** user ▾ **edit of** every kind / structures / sections / jumpers / alignment points **on** the routes to tick, **Give** | The maker or an admin: a grant on this branch only, on the routes ticked (none ticked: every route it covers now), capped by what the giver may edit. Greyed out for others and for a merged or dropped branch. |
| **Review and approvals per route**: route, state (*no approval needed*, *waiting*, *approved*, *rejected*), **Approve**, **Reject**, what was decided | Each route the branch changed. Into a protected main every route needs an approval as it is now. **Approve**/**Reject** (a named reviewer or an admin, never its maker; with the comment below) once it is submitted. A **Reject** counts for its route only: the others go on, this one is merged by nobody until it changes or a reviewer approves it. *What was decided* names who, also who decided before the part changed. |
| **Submit again** (a route rejected, or changed since it was decided on) | Its maker, a member or an admin: asks the reviewers to look at this route's part again, alone, with the comment. |
| **Reject the whole review** (beside the comment) | A named reviewer or an admin, never its maker: rejects every route and closes the review. The branch is submitted again whole. |
| **Merge …** greyed out with *Rejected on …* | The merge group holds a rejected route. |
| **Reviewers** (names, comma separated), **Submit for review** | Its maker, a member or an admin, its changes committed: a review into main naming its reviewers. Then *Submitted: review #n, reviewers …* and the **Comment** field for the decisions. |
| **What was done on it** (*n*) | Every act on the branch, newest first, with who and when. |

#### The Routes page on a network

*Built 2026-12-24, in active development (not approved yet).* While you
follow a [working set](working-set.md) of a network, your file holds a part
of the line and none of its branches. The page then asks the network's
server, and the server does what you ask: submit, approve, reject, merge.
Open it from the **Versions** menu: **This branch › What it changes…**,
**Submit for review…** or **Merge…**, then click a branch.

**From a branch to main, step by step**

1. **Submit** (who works on the branch): **Members and rights…**, the
   reviewers, **Submit for review**.
2. **Read** (who approves): **What this branch changes…**.
3. **Approve** or **Reject**, route by route: **Members and rights…**. Both
   stay greyed out until you have read what the branch changes, as it is
   now.
4. **Merge** (who works on the branch): **Merge all at once…** shows what
   changes on main, first. Settle the conflicts if there are any, then
   **Merge**.

![Members and rights of a branch on a network: made by planner; submitted for review to tester; the route waiting for an approval, Approve and Reject beside it; the comment and Reject the whole review; what was done on it](../images/project/versions-network-rights.png)

**What is different from a project file**

| Control | On a network |
|---|---|
| the lines at the top | What the server is asked just now, with a spinner; how the last act ended: *Done: …* or, in red, *Not done:* and why. You can go on working meanwhile. |
| **Search**, **Ask again** | Finds branches by name, route, maker or state (each word); at most 200 are shown at a time. **Ask again** (or the window's **Refresh**) asks the server again. Where the chosen branch stands is asked again every 30 seconds. |
| *waits for* | The built or protected routes still without an approval, and every route rejected. |
| **Submit for review**, **Approve**, **Reject**, **Merge…** | Greyed out with the reason when the server would refuse. It decides again at the click, by your rights at that moment ([who may do what](server.md#branches-over-routes-on-a-network-o17-r5-in-active-development)). |
| **Approve**, **Reject** | Count for the branch **as you read it**. If somebody commits on it meanwhile, nothing is approved: *it changed since you looked at it*. Read it again, then decide. A **Reject** counts for its route only: the review stays open and the other routes go on. Who may review that route may end it with **Approve**; if somebody rejected it since you looked, your approval is refused and says who. Nobody approves a branch they made. Who may review a route approves its part of every branch, and no other part. |
| **Submit again** | Who works on the branch: this route's part again, alone, after a reject or a change. |
| **Reject the whole review** | Who may review **every** route the branch changed: rejects them all and closes the review; the branch is submitted again whole. On a server older than 2026-12-25 each **Reject** does this. |
| **Merge** | Counts for what was shown. If the branch or main changed meanwhile, nothing is merged; your choices stay and the page is worked out again. Main must have no changes without a commit. |
| *n object(s) you may not see* | Counted, never named. So is a conflict on an object that got another number, unless you see the whole model. If the merge changes something you may not change on main, somebody who may merges it. |
| **Show** | Greyed out for objects outside your working set. |
| **Route histories** | Greyed out: a route's history is on the [Routes page of OHL-Server](ohl-server.md#routes). |
| *This server is of an older program…* | The branches are listed; the rest is greyed out until the server is updated. |

![A branch merged on a network: what it changes on main, the message and Merge](../images/project/versions-network-merge.png)

**A branch over a working set** (*over a working set* beside its state;
built 2026-12-27, in active development, not approved yet) is offline work
brought back as a [bundle](offline-working-set.md), or a branch made through
the server's protocol. It has no routes' parts, so nobody submits or approves
it: its maker, or a user it is *shared with*, merges it, whole.

1. Click the branch, then **Merge into main…**.
2. Read what changes on main, and settle the conflicts: where main changed
   the same object since, *keep main's* or *take* the branch's.
3. **Merge**.
4. Once it says *main has all of it*, its maker takes it off the list with
   **Delete the branch…**: what goes and what stays is said, then
   **Delete** or **Cancel**. Main keeps what was merged and the branch's
   revisions stay in the history; its open reviews are closed. ⌘Z does not
   bring it back.

**Only this window asks for the merge first.** The server lets the maker
delete such a branch in any state: a request sent another way than by this
button (another program that speaks the server's protocol) deletes it also
while main lacks some of it. Its committed revisions stay in the history then
too; what was not committed is gone.

![A branch over a working set on a network: Merge into main shows the structure both changed, with the choice, and what changes on main](../images/project/versions-network-set-merge.png)

![Delete the branch on a branch over a working set main has all of: what goes and what stays, Delete and Cancel](../images/project/versions-network-set-delete.png)

| Shown | Why |
|---|---|
| *main has all of it* | Merged, or nothing was committed on it. |
| *route R is protected* (or *built*) | Such a branch is not reviewed: the route's admin merges it. Otherwise bring the project file itself back: it comes as a branch over its routes, which somebody approves. |
| *branch "main" is protected* | An admin merges it, or a review of the whole line. |
| *you may not change on main: …* | Somebody who may, of its team, merges it. |
| **What this branch changes…**, **Members and rights…** greyed out | Such a branch has neither. |
| **Delete the branch…** greyed out | Its reason on hover: main does not have all of it yet, you are not its maker, or it is the branch you work on. |
| *branches over a working set … are not listed* | The server is older than 2026-12-27: update it. |

It is listed to its maker, to the users it is shared with and to who sees the
whole line — here only: the Branches page of OHL-Server lists the branches over
routes.

**Not on this page yet**, on a network: making, widening and dropping a
branch, bringing main's changes in, members' rights (in
[OHL-Server](ohl-server.md#members-and-rights)), the engineering impact and
the comparison of the checks (OHL-Server compares them). A branch comes from
work brought back ([Offline copy](offline-working-set.md)) or from the command
line ([network commands](network-commands.md)).

### Merge a review and Revert a revision

![The Revert a revision window: its user guide button; Undo revision … on main, with what it does; here No conflict: everything combines by itself; What it changes in main, object by object; Engineering impact; Revert and Cancel](../images/project/revert-a-revision.png)

Two windows of their own, opened by **Merge…** on an approved review and
**Revert…** on a revision. **… : user guide ↗** at the top (this section),
then as on the Merge page: the heading, the conflicts to settle, what it
changes object by object, **Engineering impact**. **Merge** or **Revert**
is greyed out until every conflict is settled (its reason on hover);
**Cancel** changes nothing. Closing the window with choices made asks
first: **Drop them and close** or **Keep settling**. A refusal is said in
the window (*Not applied: …*) and your choices are kept.

What each writes into the project file — every one as a unit, all of it
or nothing:

| | Merge a review | Revert a revision |
|---|---|---|
| Into | the review's **target** line, whichever line you work on | the line you work on |
| What it is | the reviewed line's revision as approved, merged three-way into the target (as the Merge page; moved forward when the target has no changes of its own) | the revision's changes undone: its own state against its first parent's, merged three-way with the working state — what was changed since is kept |
| Written | the target's working state (one log entry) and a **merge revision with two parents**, default message *Merge line into target (review #id)*; then the review is marked *merged* | the working state (one log entry) and a **new revision with one parent** (your line's last), message *Revert id: its message* |
| Refused when | the target has uncommitted changes; the review is not approved (an admin may merge an open one); its line changed since the approval (*submit it again*); its target is gone; a protected target without an approval by somebody else than the one merging (admins excepted); a conflict unsettled; the merged line not valid | the line has uncommitted changes; the revision is the first (nothing before it); nothing to revert (its changes are not in the working state); a conflict unsettled; the line without it not valid |
| Kept | every revision; the reviewed line as it is | every revision, the reverted one too: a revert is undone by reverting the revert |

### The Operation log window

![The Operation log window: its user guide button; the number of entries and what Reverse and Back to here do; the table #, time (UTC), user, branch, kind, what, with Reverse and Back to here per row; worked on stage 1, Reverse greyed out on the entries of main](../images/project/operation-log.png)

**Versions › History › Operation log…**: every command made on the project, newest
first (the newest 1000), each with its number, time (UTC), user, the
**branch** it changed, kind and what it did (a note, or the
objects it touched), *(reversed by #n)* when it was. The log is the
project's: it lists every branch's entries. **Operation log: user guide ↗** at its top opens this section.

| Control | Who | What it does |
|---|---|---|
| **Reverse** | admins | Undoes that one entry, anyone's, as a new entry. Greyed out on an entry of another branch than the one you work on, its hover saying so (work on that branch — [Branches](project-lines.md#the-branches-window) — to reverse it); not shown on an entry reversed already. Refused for an import and a move into another coordinate system, and when an object it changed was changed again since (undo those first). |
| **Back to here** | admins | Brings the branch back to its state just after that entry, as **one** new entry (undoable); the later entries still in effect are marked reversed by it. Library files and [routes' own library entries](#routes-on-library-releases-of-their-own) changed since then go back too; on a network the **library pins do not**: they still name the newer releases, and the next *Update library pins* puts those releases' files and entries in again. That is said with the result (built 2026-12-31, in active development, not approved yet). Until then a route whose entries went is NOT CHECKED. To stay on the earlier release, choose it for the route or the line. |

Nothing is ever taken out of the log: a reverse is an entry of its own.
Revisions are the named states between the entries (above).
