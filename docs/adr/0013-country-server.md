# ADR-0013: Country server — a store interface, PostgreSQL, working sets, rights and country libraries

- **Status:** Proposed (in active development since 2026-11-18; the plan's
  questions decided on 2026-11-16, the work started on
  2026-11-18; phases 0–13 built — this record is not approved yet)
- **Date:** 2026-11-18
- **Amends:** [ADR-0004](0004-project-file-format.md) (the project file
  stays the desktop's format; the server stores models in PostgreSQL),
  [ADR-0005](0005-collaboration-session-model.md) (authority over a store,
  interest management by working set and tile, roles in detail),
  [ADR-0008](0008-spatial-chunk-index.md) (one grid for the whole network,
  geometry beside the tile key), [ADR-0010](0010-version-control.md)
  (branches over working sets, trees split, library releases)

## Context

A utility wants every line of a country in one place:
a network of **12 000 pylons carrying on average 2.5 electrical systems**,
with users who work on a few routes at a time, see only what they may see,
and compute without choosing among the whole network.

Today one project is one `ohl_line::Line` in one SQLite file
([ADR-0004](0004-project-file-format.md)). The session reads every object of
every project line into memory when it opens, and every command copies the
object map, rebuilds the whole line from every object's JSON and validates
it whole. The server ([ADR-0005](0005-collaboration-session-model.md)) owns
that session and hands every joining desktop a full copy of the file. About
160 SQL statements are spread over the session's modules; the point-cloud,
background, import and app crates open the file themselves.

Scaled from a real line of about 80 structures (*estimates*, to be measured
on the synthetic country): the line model of the country is ≈150 MB of
JSON (≈0.3–0.6 GB as objects in memory); what hangs around it is far
larger — LiDAR ≈110–120 GB, terrain ≈8 GB, structure types' finite-element
models 0.5–13 GB, solved results. The line model fits in a server's memory;
the rest must stream.

## Options considered

1. **One huge project file on a file share**: no change of code, but every
   user loads everything, and SQLite is not a multi-user server.
2. **A database behind an ORM**, the session's SQL generated: the queries
   are few and specific (range scans, upserts, savepoints); an ORM hides
   them and adds a layer both stores must follow.
3. **A store interface in the session's own words, with two
   implementations — SQLite (today's code moved behind it) and PostgreSQL**
   (chosen; decided 2026-11-16: "PostgreSQL is good").
4. **Several databases, one per region**: splits the shared towers and
   corridors that cross regions; the engineering order of one writer is
   lost.

## Decision

### Two modes, one session

- **The single-user desktop keeps today's format** (decided 2026-11-18): the
  SQLite `.ohl` project file, session schema 6, unchanged. The same session
  code runs over the SQLite store with the whole project in scope. Moving
  the SQL behind the interface changes no byte of what a project file holds
  (tested: `sqlite3 .dump` of files written before and after compared).
- **The server keeps every model and every model element in PostgreSQL**
  (with PostGIS for regions, rights polygons and reach queries): every line
  (design unit), its routes, structures, sections, jumpers, spacers,
  libraries, terrain, point clouds, versions, users, roles and the audit.
- **Each model can be exported on its own as an `.ohl` file** (§ Export
  below), openable by the desktop alone.

### Words

- **Network**: everything a server holds.
- **Line**: a design unit, as a project is today — its settings (criteria,
  calculation options, electrical systems, defaults, structure groups), its
  routes and their wires. A tower may carry wires of several lines.
- **Route**: as today (`ohl_line::Route`), a path made of alignments; what a
  user picks to work on.
- **Branch**: what the desktop calls a *project line* (ADR-0010 amendment of
  2026-10-06). On the server it is called a branch so that *line* means the
  design unit; the desktop keeps "project lines" until both meet.
- **Working set**: what a user picked — full, editable, solved, in the
  computation tabs.
- **Context**: everything else the user may see, streamed by tile around
  the camera, read-only and light.

### The store interface

`ohl_session::store` defines a `Store` interface in the session's words; the
session no longer writes SQL itself. Its groups:

| Group | What it offers |
|---|---|
| Meta and settings | key–value rows (`ols_meta` / `net_meta`), the schema number |
| Users | users and their project role (desktop: `session_user`) |
| Objects | rows of a branch by key, by kind, by tile range; put and delete rows (`ord`, `version`, `gone`) |
| Log | append an entry (returns its `seq`), read entries by seq range, user, branch, objects; mark undone |
| Spatial | write the index's differences, query an area (tile ranges, then bounds) |
| Versions | blobs by hash, revisions, refs, trees |
| Collaboration | grants, reviews and their notes (later: roles, assignments, groups — § Rights) |
| Libraries | (later) files, entries, releases, locks, uses, requests — § Country libraries |
| Terrain, point clouds, backgrounds | blocks and tiles by key range; the point-cloud and background stores take their connection from the store |
| Units of work | begin, commit, roll back a step; steps nest (savepoints) |

Two implementations: **SQLite** (`store/sqlite.rs`, phase 2: the file format
unchanged, every existing test unchanged) and **PostgreSQL** (a crate of its
own, `ohl-store-pg`, phase 4: the synchronous `postgres` client — the
authority is one thread — and a connection pool for the readers). The same
store tests run on both. Nothing PostgreSQL-specific enters the session
before phase 4.

Built 2026-11-19 (phase 4, in active development): **one model is one
store** — the session opens a model of the network as it opens a project
file (`Session::open_on`), every table it uses keyed by the model's code
(`line_id`); the store tests (`ohl_session::store::suite`) and one session
run on both stores give the same results. The session holds its store as
`Box<dyn Store>`; the interface gained what a second store needs (making
its tables, `prepare`; reading and writing rows as they are, for whole
copies — `store::copy`); the project file's statements and files are
unchanged (`sqlite3 .dump` compared). Decided beside the draft: objects
keep their **JSON as text** (as the session wrote it: an export is the
rows imported; `jsonb` would reorder keys and rewrite numbers); the log's
`seq` is numbered across the network but unique per model (a copied model
keeps its numbers); blobs are kept once with each model's use noted; the
draft's `object.routes` and `oplog.lines`/`tiles` come with phase 5, when
the session can keep them current. The tables and their columns: the
[data model](../development/data-model.md#server-database-postgresql).

### One writer, transactions, order

- **One authority applies every command, in one order**, as today: each
  command is one PostgreSQL transaction (savepoints for the steps of a unit
  of work), committed before it is broadcast; `seq` comes from it and has
  no gaps. Validation, per-user undo and the replicas' replay rely on this
  order ([ADR-0005](0005-collaboration-session-model.md)).
- Readers (the tile packager, the compute workers) read at a snapshot
  (`REPEATABLE READ`) and label what they make with the `seq` they read at.
- Only one authority per database: it takes a PostgreSQL advisory lock at
  start; a second server process refuses to start as writer.

Built 2026-11-19 (phase 5, in active development): `ohl network serve`
(`ohl_server::network`, feature `network`) opens a session on every model
of the database as its one writer; each command is one transaction — the
session's rows, then each changed element's routes and references, the
models and tiles its log entries touched, and the change itself in the
`stream` table at its **position** (`seq`, `step`: changes making no log
entry count steps after the last entry) — committed before it is
broadcast; a command that cannot be kept after the session applied it is
rolled back and its model read again. A joining desktop's copy of its
model is written by a reader connection at a snapshot taken between two
commands (the authority goes on meanwhile).

### Server memory

The line model of the network (with its spatial and reference indexes) is
kept **whole in the server's memory** and changed in place by each command
(phase 3); what is heavy streams from the database and is kept in bounded
caches: structure types' models (per type, LRU), resolved structures,
solved section shapes (per section revision and case), check results, tile
packages (per tile, tile revision and rights class). LiDAR blocks, terrain
tiles and backgrounds are never held whole. Targets (to measure, phase 1
onwards): server start < 60 s, idle memory < 2 GB for the 12 000-pylon
country, a command applied and broadcast < 50 ms at p95.

A model's main line is indexed for its versions (the split tree's
index, every object hashed once) **when the server opens it**, on the
start's own threads (C1's question 6, 2026-12-10): no command holds the
authority for it.

**Measured for one country-wide model (C1, 2026-12-09)**: the synthetic
country as one model holds about **10–12 kB an object, 90–110 kB a
pylon**, growing linearly — idle 1 318 MB at 12 000 pylons, 4 521 MB at 50 000;
start 2.2–2.5 s and 11.3–12.6 s. So the model's objects in memory meet
the targets up to well beyond the operator's size (100 000 pylons
extrapolated: about 9 GB); what misses is time, not memory: a move held
268 ms at p95 at 12 000 pylons (the route views made again whole on each
move, since 2026-12-06) and commands the whole way holding the authority
more than 2 s as the model grows. A model bigger than memory (the plan's
C11) is not needed for these sizes; the questions are in the roadmap (O17,
C1) and the numbers in
[performance](../development/performance.md#synthetic-country-one-model-at-12-000-and-50-000-pylons-c1-2026-12-09).

**The route views within reach of an edit (C1's question 1,
2026-12-10).** After an edit the engine makes again only the views of
the alignments the edit can change (`ohl_line::solve::Sides::update`;
each alignment's view made on its own), on the desktop and the server
alike, with the same views as the whole remake, bit for bit (tested on
random edits); a move costs about what it did before 2026-12-06 again,
at every size
([performance](../development/performance.md#c1s-question-1-the-route-views-made-again-only-within-reach-of-an-edit-2026-12-10)).

### Local validation

A command is validated on what it touches and on what refers to it (a
**reference index**: who refers to structure S, by kind and set, kept with
every write), not on the whole line (phase 3). Property tests check that
local validation answers as the whole validation does, and that the line
changed in place equals the line rebuilt from every object. Built
2026-11-18 (in active development): `ohl_line::index`,
`Line::validate_local` (every check and its reach in the
[decision log](../development/decisions.md#2026-11-18-country-server-phase-3)),
`ohl_session::in_place`; what goes the whole way is listed there too.

### Working set and context

- **Picking** (decided 2026-11-16): whole routes (a list, or clicked on the
  map); a part of a route by station range or from structure A to
  structure B; or an area drawn on the map (a polygon, or a corridor along
  the alignment). A part **always snaps out to whole tension sections**
  (strain structure to strain structure), because a section is solved
  whole; the snapped extent is shown before it is confirmed, and what lies
  beyond is context. Working sets can be saved under a name. The same
  picking gives the scope of a rights assignment (§ Rights).
- The working set is an `ohl_line::Line` per design line, as today: every
  table, check and drawing keeps working on a whole `Line`. Structures
  shared with routes outside it come in whole; the other routes' wires on
  them come as context.
- **Context** tiles (ADR-0006 render distances, an LRU with a memory bound):
  per structure its id, position, orientation, type, height, a stick
  drawing; per section its wires solved in one *context case* (a network
  setting); routes as polylines. Never in the tables or checks except as
  pulled-in neighbours.
- The desktop on a server keeps a **partial replica**: the session over a
  local SQLite store holding the working set and the context it has seen,
  fed by the operations of its interest. The desktop alone: the whole
  project is the working set, no context — no change.
- The operation stream is filtered by interest (each operation names its
  lines and tiles; a heartbeat carries the current `seq`), protocol
  version 3; alpha clients are refused with a message.

Built 2026-11-19 (phase 5, in active development): a client follows
whole models (a desktop's replica of one), routes and tiles; every change
is encoded once and broadcast, and each connection passes on only what
touches its client's interest; what is for one client alone (a tile
package, a catch-up, a change of its interest) goes on that client's own
queue marked with its place among the broadcasts, so a tile taken at its
revision is followed by exactly the changes after it. A heartbeat carries
the stream's position and the last change sent to that client (a gap
shows); a client catches up from its position (`stream`, in the
database, so also after a restart); a change touching more tiles than a
setting reaches the clients that only view them as "read again". Tile
packages (level 2, 1 024 m, by default) are made by packager threads from
a copy of each model's line taken at the model's revision: per structure
its id, position, orientation, type, height and a stick; per section its
wires in the context case (each section solved alone, on the part of its
line it reads — the same shape as on the whole line, bit for bit, tested:
a drawing); the alignments' segments in the tile; the routes' names. Kept, each bounded
(settings): packages per (tile, revision, rights class — 0 until phase
7), solved section shapes (keyed like the solve memo's, by everything
the solve reads), resolved structures (per model and library revision).
The web client reads tile packages on a network's server and stays a
viewer. The desktop application joins file servers as before (protocol
3, its messages unchanged); joining a network with a working set is
phase 6. Measured on the 12 000-pylon synthetic country:
[performance](../development/performance.md#synthetic-country-phase-5-the-server-on-the-database-2026-11-19).

Built 2026-11-19 (phase 6, in active development; the
[decision log](../development/decisions.md#2026-11-19-country-server-phase-6)):
OHL-Design joins a network with a working set (File › Connect to…):
picked as whole routes (a list or the map), a station range, two
structures or an area drawn on the map, shown as the server snaps it
(every section with a span in a pick whole, with its structures), saved
by name (only the picks, schema 3). Its replica is a project file of
today's format holding the working set and, read-only, what solving each
of its sections alone reads (the other sections and jumpers on its
structures, its spacers' sections, the alignments within 500 m), what it
refers to and its routes' alignments — its sections solve as on the whole
line (tested, bit for bit); it is written from the server's rows (their
JSON and places) and fed by **rows**, not operations (an operation may
touch objects a part does not hold): after each change that may touch it
the authority works the extent out again and sends what changed, came
and went; a replica joining again sends a hash of each object it holds
and gets what differs. A working set is on one model. Context tiles
around the camera (5 × 5 at level 2, a cache of 64 MB) are drawn grey,
a drawing. The packager reads each tile's part of the model instead of a
copy of the whole line, and the context case is solved ahead while the
server is idle. Measured:
[performance](../development/performance.md#synthetic-country-phase-6-working-sets-and-context-2026-11-19).

### Computations on the working set and what touches it

A check runs on the working set's routes the user ticks in its Setup, and
**pulls in, for each part, what can change its answer, by that check's own
distance** (decided 2026-11-16): the wires on a checked structure (other
lines' too, each solved with its own line's settings), wires within a
clearance rule's reach, terrain and LiDAR in the corridor, other lines
within the field distance (500 m by default, a setting, said in the
result). Every result lists what was pulled in and why. **Safe side**: a
neighbour that could not be pulled in makes the check *not all checked*,
never a pass; a check with no known reach (a plugin that declares none)
runs on the working set only and says so. A neighbour the user may not see
is computed on the server and reported on the user's own span without its
details. A structure carrying wires of several lines is checked under each
line's load cases, the worst kept. (Engine changes in phase 10; the plugin
interface step is asked first.)

Built 2026-11-20 (phase 10, in active development; **Decision:** "You can go
ahead with recommendations and the changes to pull nearby lines"; the
[decision log](../development/decisions.md#2026-11-20-country-server-phase-10),
the [theory](../theory/scoped-checks.md)): `ohl_scope` — each check's
reach, the candidates by a bound of each span's wire before it is solved,
clearances between wires with this line's and other lines' wires as
targets, the field with the lines within 500 m (NOT ON THE SAFE SIDE for
what lies beyond, said), the loads on shared towers (twins) under each
line's cases, the worst kept; computed by the network's server on what it
holds (each part as `Session::drawing_part` takes it), the report filtered
by the rights (a hidden neighbour counted, never named nor placed), each
result watched and marked stale once (protocol 3, messages `check`,
`check_result`, `check_stale`; no schema change). Scoped results equal the
whole network's (tested on the synthetic country, to the bit for the
clearances and the loads). The plugin step: an optional manifest key
`[reach]` (interface 0.3 unchanged).

Built 2026-12-10 (O17, *Versions per route* item 14, phase W, in active
development; questions 17–19 decided as recommended): **working on
chosen routes**, desktop and network alike. OHL-Design's View › Working
on picks routes (one, several; every route: the whole line) and keeps
the lists (tables, the check windows' scope menus) to their objects,
each saying how many it leaves out; the 3D view and the plan draw the
other routes faded, or not at all. The calculations run on the routes'
objects only and each result names the routes it covers: the wire
clearances read the other routes' sections within the rules' reach as
targets, read-only, picked by the same span bounds as the network's
checks (`ohl_scope::bound`); the structure loads at level 2 solve the
part of the line the routes' structures read — every route's sections on
them (a shared tower carries every wire on it) — and the whole line at
levels 3 and 4 (flexible structures couple every section); the fields
take every wire within their distance. Each result equals the whole
line's for the routes' objects, to the bit (tested). On a network the
same is a working set of whole routes, checked by the server with the
other routes within reach (phase 10): tested on one model of the whole
synthetic country. A branch's covered routes as the default choice come
with R2. Measured: [performance](../development/performance.md#working-on-chosen-routes-phase-w-2026-12-10);
the guide: [Working on chosen routes](../user-guide/working-on.md). No
format change (the choice is a view setting, kept on each computer).

### Towers shared by several routes

A user may edit a tower shared with routes outside the working set (decided 2026-11-16); a change that breaks another line's connection is **refused**,
naming the other route and objects: the tower deleted or renamed; a wire
point another line's section or jumper ends on removed or omitted; the
string it hangs on removed; a suspension point changed to strain or back
where another section passes or ends; a clamp or assembly removed; the
other route taken off the tower; anything that makes the other line fail
its local validation. Changes that only move the other line's wires are
allowed; its results go stale and its owners are told (a review instead on
a protected or built line). Parts used only by the other line need rights
on it. The same rule makes a merge that would break a connection a
conflict. Built 2026-11-18 for the session (phase 8, in active
development): `ohl_session::shared` — the desktop's working set (the
routes a user edits, Versions › Working on…) and a part's recorded users
stand for rights until phase 7; stale marks with notices in the project
file; a protected project line stands for a built line, its review the
existing one; a project without working sets unchanged (the
[decision log](../development/decisions.md#2026-11-18-country-server-phase-8)).
On a network's server (since phases 7, 11 and 12): the rights decide every
object a command changes; the rules of this section apply to the
commands on a branch over a working set (its routes the working set), to
its merge where it lands (stale marks, the other routes' connected
owners told, a protected line waiting for a review) and, since 2026-11-20
(phase 12's first item), to commands made directly on a network's main
line — checked against the routes that are their user's (those the rights
let them edit something on, narrowed to the working set their connection
follows; a user who may edit every route and follows no working set:
no rule, as a project without working sets), through the same code path
([decision log](../development/decisions.md#2026-11-20-country-server-phase-12)).

### Rights and roles on (almost) every element and library

Decided 2026-11-18: "the rights and roles should be applied to almost every
element and library".

- **Permissions**: `see`, `edit`, `create`, `delete`, `review` (approve or
  reject), `export`, `lock`, `request` (library additions), `manage_rights`.
- **Roles** are named sets of permissions that an admin defines. Shipped
  defaults: *viewer* (see), *designer* (see, edit, create, delete, export,
  request), *checker* (see, review, export), *library maintainer* (see,
  edit, create, delete, review on library scopes; lock), *line admin*
  (everything on its lines, including manage_rights for them; the
  *route admin* since C2, on its routes), *network
  admin* (everything everywhere).
- **Assignments** are (user or group, role, scope). A **scope** is one of:
  the network; a region (a polygon); a line; a route or part of a route
  (whole tension sections, picked as a working set); an object kind; a
  single object; a library kind, a library file or a single library entry.
  Every model element kind (meta/settings, routes, alignments, alignment
  points, structures, sections, jumpers, spacers, annotations, reports,
  point clouds, surfaces, backgrounds) and every library kind is a scope;
  a scope can combine a kind with a line, route or region ("the costs of
  line B").
- **The exceptions** — not scopes of their own: derived data (tiles and
  tile packages, solved shapes, caches, spatial index rows, reference and
  use index rows, stale marks) follows the rights of the objects it comes
  from; a log entry or a revision is visible as far as its objects are
  (an entry touching a hidden object shows "an object you have no access
  to"); the schema and meta rows of the database itself, and the audit,
  belong to network admins only.
- **Evaluation**: nothing without a grant (default deny). A user's
  permissions on an object are the union of the permissions of their
  assignments (their own and their groups') whose scope covers it.
  *edit*, *create*, *delete*, *review* and *export* need *see*. An explicit
  **deny** assignment, set by a network admin (rare: a contractor's group
  barred from one line's costs), overrides every grant on its scope. One
  function in the session resolves it; every command (edit side) and the
  server's outgoing filter (see side: tiles, operations, search, properties,
  check results, diffs, impacts, merge plans, reviews, error messages,
  exports) use it. Rights classes are cached per tile and per working set.
- **Tests**: property tests over random roles and assignments — no command
  succeeds without the right; no outgoing message holds a hidden id or
  coordinate; every command kind and every library kind is listed in a
  test, so that a new one cannot be added without a rights rule.
- **The desktop project file is unchanged**: its users keep today's three
  roles (viewer, designer, admin) and edit grants; they map onto the
  shipped roles when a project is imported into a network. Built in phase 7
  (rights) and phase 9 (libraries); the store's collaboration group keeps
  room for them.

Built 2026-11-20 (phase 7, in active development; the
[decision log](../development/decisions.md#2026-11-20-country-server-phase-7)):
the one function is `ohl_session::rights::UserRights::allows` (a scope a
conjunction of constraints; regions grant what lies inside them and deny
what they touch; the line as a whole needs a scope of the whole line);
the server decides each operation by its rule before it runs and every
object it changed after, as it was and as it is, in the same unit of work
(refused: nothing kept); everything it sends is filtered by the same
function, objects seen as drawn (a section with its structures, an
alignment point with its tied structure), tile packages kept per rights
class (the exact set hidden in the tile). Only the network's users join,
each with their personal invitation. Rights are changed by
`ohl network rights …` (network schema 4) without the writer's lock,
audited, taken by the running server before its next job; a client
whose rights changed is let go. "See as user" is the intersection of
both users' rights. A project's edit grants imported with it are still
checked by the session beside the assignments.

**Routes in place of lines** (C2 of the one country-wide model, built
2026-12-10, in active development; network schema 9; the
[decision log](../development/decisions.md#2026-12-10-c2-routes-in-place-of-lines-o17)):
the scope that names where a user works is the **route** (a route, a
part of one, or several routes — one assignment each, as the migration
will give a line's); the shipped *line admin* is the **route admin**
(`route_admin`, the same permissions). The one function gains **a route
as a whole** (`Target::Route`: granted by a scope of that route whole,
its line or the network; denied by any deny that may touch it) — what a
route's own settings and its admin are decided on; `Target::Line` stays
the model as a whole (tags, branches of the whole model, rollbacks,
reviews' merges, the model's export) until C4 and the versions per route
give routes their tags and exports. **A section, jumper or spacer on
several routes** is edited, made or removed only with the permission on
**each** of its routes (seen with any one); a structure keeps phase 8's
rules. **A route's own settings** — its owner group, built, protected —
are kept with the rights (`route_setting`, changed by `ohl network
rights route`, audited, the rights' revision moved on): its owner group
by its route admin, built and protected by whoever may lock it whole. On
the server, a command on the main line changing an object of a **built
or protected route** (on it before or after the command, or the route
itself), or the model's settings or library files (every route's results
may change), is refused unless its user is the route admin of each such
route; otherwise the change comes through an approved review's merge, as
a protected main line's. A built route's library pins move only by
whoever may review it whole; the owner group's members who see the route
are told when its results go out of date. Every refusal names only what
its user may see (phase 7's property, its test extended to routes).

### Country libraries

- Every library kind a project keeps today (wires, structure types,
  insulator assemblies, weather and load cases, clearance rules, galloping,
  ambient, costs, poles, finite-element models, cross-sections and steel
  materials, bolts, field plans, typed structure loads), and the kinds read
  only from folders today when wanted, can be kept **once for the whole
  network**.
- An admin **locks** a library kind or file. A locked library changes only
  through a **library review** (a maintainer proposes, another maintainer
  approves, then it is released); an admin may change it directly in an
  emergency, logged in the audit. Library maintainers are assignments of
  the *library maintainer* role scoped to a library kind (no list of their
  own).
- Users **request** additions to a locked library (**Decision:** "it might not be
  granted"): draft, requested, granted, refused, withdrawn. While
  requested the entry may be used in the requester's own branch as a
  marked pending draft; such a branch cannot be submitted, merged into
  `main` or marked built.
- References stay by name; each **release** of a library is a tag, each
  entry has a version (content hash, first release). **Built lines are
  pinned** to the entry versions they used; **designs in progress follow
  the latest** (decided 2026-11-16: the recommendation). A pinned line moves
  its pins as one logged, undoable command after an impact run (through a
  review when protected). A withdrawn entry flags every result using it
  *not on the safe side* until the pin moves or an admin acknowledges it.
- A **use index** answers "where is this entry used"; only changes are
  stored (entries as content-addressed blobs, releases as revisions).

Built 2026-11-20 (phase 9, in active development; the
[decision log](../development/decisions.md#2026-11-20-country-server-phase-9)):
`ohl_store_pg::library` (network schema 5) and `ohl_session::country`.
**A line holds the files of the release it is pinned to as its own
library files**, so the engine and the project file are unchanged and an
exported model stands alone (`network.library_pins`,
`network.library_withdrawn`). An entry is a file with a top-level `id`,
or a table of a list named by `id`, `name` or `label`; its version the
SHA-256 of its values written canonically. Locks by kind or file
(unlocking by network admins; an emergency change by a network admin,
audited); maintainers hold *review* and *lock* on the kind; the
network's library a target of the rights' one function of its own
(`Target::CountryLibrary`, of no line). A request's draft is a file
`request-N.ext` used only in its requester's own branch, blocking its
review and merge into main until granted (by a maintainer other than the
requester) or taken out. A release changes no line; *Update library
pins* moves a line's pins as one logged command (kind `library_pins`,
not undone by Undo), the routes using a changed entry marked out of date
as phase 8 marks them; built lines only by whoever reviews the whole
line. Withdrawn entries stay in later releases, never newly used. The use
index (`lib_use`) is kept by every command of the server and read
through the rights. The import maps each entry (the same, added to a kind
not locked, or asked for — never replaced); the model keeps its own files
until Update library pins.

### Export of one model as a project file

Decided 2026-11-18: "each model could be exported individually in the OHL
format from the server".

- Any one model — a line with its routes, its structures and their types,
  the library entries it uses (pinned versions copied in), optionally its
  terrain and LiDAR in a corridor — is written as a **standalone `.ohl`
  project file in today's format** (schema 6), openable by the desktop
  alone. Its `ols_meta` gains a few keys naming the network, the revision
  it was exported at and the library pins; nothing else differs from a
  project made on the desktop.
- Rights-filtered (only what the exporter may see) and only with the
  *export* permission; every export is in the audit.
- Distinct from an **offline working set** (exported with read-only
  neighbours, brought back as a bundle and merged like a branch; below).
  An exported model can be imported again as a new model.
- Built in phase 4 (PostgreSQL → SQLite writer through the store
  interface), with a round-trip test: a project imported into the network
  and exported back has the same objects (dump compared, ids mapped).
  Built 2026-11-19 (`ohl network export`, in active development; rights
  and the export permission with phase 7): every row of the model read at
  one snapshot; the same object, index, meta, user and grant rows as the
  file imported, on the example line and on the 12 000-pylon synthetic
  country.

### Offline working sets

A user takes their working set away with no connection and brings the
work back (plan of 2026-11-16: no reservations at first). Built
2026-11-20 (phase 12, in active development, not approved yet;
[decision log](../development/decisions.md#2026-11-20-country-server-phase-12)):

- **Out**: the working set (picked as a join picks it) written by the
  server as a project file of today's format — a part of the line, the
  working set editable, its context and the line's own neighbours within
  the checks' reach read-only, other lines' neighbours (what solving their
  sections there reads, types resolved, with their wire and case files)
  in a meta key; everything filtered by the rights' one function (the
  working set seen whole; a neighbour its user may not see left out and
  counted, never written). Its base is the model's main revision (the
  main line's changes recorded first, by phase 11's rule for a branch);
  the file's first revision — the export's — is recorded on the server
  (`offline_export`, network schema 6: its tree's list of hashes, no
  object again) and the export audited. **Phase 14 (decided 2026-11-20:
  phase 12's question 6)**: decided on the authority (rights, extent,
  main's changes recorded, the base, the neighbours, the replica — one
  moment between two commands), written on a thread of its own, recorded
  and answered on the authority; a change landing while it is written is
  not replayed into the file (it stays the base revision's, as recorded)
  but marks the export stale in its report.
- **Offline**: the scoped checks of phase 10 run on the file with the
  server's own code and the neighbours it holds — the same report, or NOT
  ALL CHECKED where the file cannot give it (a hidden neighbour left out,
  a check reaching beyond what was exported).
- **Back**: a bundle of only the changes (the existing bundle format and
  verification), checked against the export the network recorded; its
  changes applied on a **branch over the working set made from the
  export's base** — never on main — as one command decided by the user's
  current rights and the rules of shared towers, then committed. Changes
  to read-only neighbours and library files are refused; conflicts with
  what changed on main meanwhile are listed (its merge asks to settle
  them), never settled; a bundle of an unknown base, of another user's
  export, changed by hand or brought back twice is refused.

### Import of existing projects

`ohl network import PROJECT.ohl --line CODE`: one CRS and one grid for the
network (a project in another is refused, to be reprojected first); ids
stay the names users see, a clash renamed with the line's short code
(`A-T12`) with everything that refers to it; a tower modelled in two
projects (found by position and type) is listed for an admin to merge or
keep — never merged silently; the current state (and tags if asked) comes
in as **one** log entry per line, the file kept as an archive; libraries
mapped to the country libraries (same content mapped, conflicts to a
maintainer, never silently replaced); a report lists every decision.
Built 2026-11-19 (`ohl network import`, in active development): as one
transaction with one log entry and a revision "imported from FILE"
(the revision in the same transaction since 2026-12-10, C1's question 4:
no model of a network is without one, so that no export or commit hashes
a whole model on the authority);
the twin towers within 0.5 m in plan and of the same type (an estimate
still to be decided); the file's history, other project lines, tags,
point clouds and backgrounds left in the file and listed; library mapping
waits for the country libraries (phase 9: a model keeps its own library
files meanwhile).

### Versions at the scale of a country

One protected `main` for the network; designers work on branches over
their working set, kept as differences (schema 6 already). A revision's tree
becomes a tree of trees (by line, kind, tile bucket), so a commit costs what
changed; old flat trees still read. No whole-network snapshots or
whole-branch copies (decided rule: only changes logged).

Built 2026-11-20 (phase 11, in active development; the
[decision log](../development/decisions.md#2026-11-20-country-server-phase-11)),
**amending the split**: a revision's tree on a network's model is a
**trie of its objects keyed by the SHA-256 of each object's kind and
id** (`ohl_session::trees`, tree version 2: at most 64 objects a leaf,
up to 16 children by the next hexadecimal digit, the library files in
the root), not a tree by line, kind and tile bucket — a model is one
line already, and a bucket by tile or route is worked out from the line
(objects move between buckets with edits, a tower stands on several
routes), while a trie by key depends on the objects alone, so every copy
makes the same revision id. A commit hashes and writes what changed
since the line's last tree (the session keeps each object's hash with
its shared JSON), a diff or a merge reads the nodes and objects that
differ; ahead/behind and merge bases stay exact. **The desktop's project
file keeps flat trees** (a store says which it writes; both are read).
Merges are worked out from what differs and validated as a command is
(locally); a merge changing library files goes the whole way.
**Branches over a working set** (`CreateWorkingSetBranch`; the session's
`BranchScope`, a model's meta row): a project line over a set of routes,
its maker's and its team's, only its changes stored, the rules of
towers shared by several routes applied to its commands with its routes
as the working set and to its merge where it lands — a broken
connection a conflict, a move marking the other routes stale (their
connected owners told), a protected line waiting for a review. Rights:
a commit needs edit only on what it records; a branch over a working
set needs its routes; tags, whole-line branches, rollbacks and reviews'
merges still the whole line. The network schema stays 5.

### Security and operations

Sign-in by OIDC/SSO with the operator's identity provider (personal
invitations stay for the desktop server); only the server talks to
PostgreSQL, with its own least-privilege role; the rights filter is the
security boundary and gets a dedicated review before real data goes in.
Shipped deployment: a Docker Compose file (server, PostgreSQL with PostGIS,
backup job), plain binaries as the other option — the operator's IT decides.
Backups by base backup and WAL archiving, with a restore drill; a schema
migration is refused when the last backup is older than a setting.
**Amendment (2026-11-20, phase 13; built, in active development, not
approved yet)**: sign-in by OIDC is **an option** beside the personal
invitations (which stay the default and gain a generation per user —
reissued, the older ones refused — and an optional end); an ID token's
subject signs in only as the user a network admin mapped it to. Backups
are **logical** (`pg_dump` in a snapshot, with a manifest of each
model's hash) rather than base backups with WAL archiving — an `ohl`
command makes, records and checks them beside a running server, and the
restore drill compares every model; base backups and WAL archiving stay
PostgreSQL's, for the operator's IT, beside them. A migration is refused
without a backup newer than `backup_max_age_hours` (24) unless an admin
says they have one (audited). A database on another host needs TLS
(`sslmode`, an own CA). The Compose files use a role without
superuser for the server. Long work (checks, exports, bundles) waits
behind the commands; since the approval of the same day a check
runs on a worker thread from a snapshot. The security review:
[its page](../development/server-security-review.md).

**Amendment (2026-11-28, OHL-Server stages A and B; built, in active
development, not approved yet)**: the admin app OHL-Server (the
seven decisions of 2026-11-28, ROADMAP O17) talks to the server's protocol
only, never to the database. What an admin did only with `ohl network …`
on the database is now also an **admin message** of the server
(`ClientMsg::Admin` / `ServerMsg::Admin`, additive: protocol 3 kept, the
server's `network` message says the admin messages' version): the
server's state (overview, sessions, its log, its settings read-only),
letting a connection go, backups made and drilled from a backup folder
the server is started with (off the authority, one at a time), the
rights (read, changed through `Network::rights_command` — the same one
function and audit as the command line —, and "what changes" worked out
on a copy without saving), invitations made and reissued, see as user,
and a simplified map from the authority's places (route polylines,
shared towers, structures by area; never whole lines). Every message is
checked by the rights' one function (network admins for the server's own
pages; line admins and library maintainers for what they manage; the map
by what the asker may see); every change, every refusal and every "see
as" is in the audit. Host mode starts the server program in the app's
process (the database touched only as `ohl network serve` touches it).
Migrations stay the start of a newer server. Reviewed:
[the security review](../development/server-security-review.md#the-admin-messages-2026-11-28).

**Amendment (2026-11-28, OHL-Server stages C to F; built, in active
development, not approved yet)**: the admin messages' version 2 (still
additive, protocol 3 kept; an app of this version hides the new pages on
a server of version 1). **C** (with phase 8): the shared towers from the
authority's places (their routes, stale marks, who may edit one) and a
line's twin towers from the store's twin query — shown, never merged;
a region scope whose edges cross is refused by the scope's own check
(the app draws polygons as regions). **D** (with phase 9): the
Libraries page from the store's listings (`library_kinds`,
`library_files`, `library_requests`, `library_status`, `uses`, all with
the asker's rights), the maintainers' commands through
`Network::library_command` (no file text from the admin app), Update
library pins planned on the server's session as a proposal and carried
out as the server's own command. **E**: one model exported as a
standalone project file on the **exports' thread** (a reader connection
of its own: one snapshot) and fetched in pieces of 512 KB; a project file
uploaded in pieces into a token folder of the server's own and imported
with the store's import on the authority (it needs the writer), the new
model then read and served like the others without a restart — big files
never whole in memory on either side. **F** (with phase 13): the audit
read in pages with a filter (`Network::audit_page`: who, what, scope,
text, when; bound parameters; append-only kept), the OIDC identities
listed (mapped and unmapped through the rights' one function), "explain",
a network setting changed through the store's checks. Every message is
checked by the rights' one function; every change and refusal audited.
No schema change; the desktop `.ohl` format unchanged. Reviewed:
[the security review](../development/server-security-review.md#the-admin-messages-of-stages-c-to-f-2026-11-28).

### One country-wide model (plan of 2026-12-09, approved, being built)

**Decision (2026-12-09):** "yes write the plan for one country-wide
model". The models of this record are one per line (decided 2026-11-25:
a line and its branches one model, separate lines separate models,
twins between them). The plan proposes **one model for the whole
network** instead, revised the same day with the answer "we would have
Model -> Route -> alignement": no line object — the word *line* merged
into *route* (the rights' `route` scope in place of `line`, a line's
settings onto its routes), circuits across routes by the connections, a
tower on several routes one object, twins merged with confirmation,
exports of chosen routes with the routes they meet (a perimeter of at
least 100 m and one full section), the memory held today and a model
bigger than memory as an option, and the migration of a network of one
model per line; revised again with the answers on its questions
(parameters per route; a section on two routes on the safe side by
default; exported files coming back as new branches, one per project
line; every route of a desktop file on its own parameters, a format step,
with network-enforced libraries and weather cases; one plugin set;
memory measured first) and **approved the same day** — **Decision
(2026-12-09):** "yes for the other questions and go ahead". It is in the
roadmap, O17, *One country-wide model*, with its phases (built in order,
C1's measurements first) and its new questions; the
[decision log](../development/decisions.md#2026-12-09-decided-the-plan-for-one-country-wide-model-approved-o17)
records it. **It replaces one model per line** (the desktop keeps *Join
routes from another project…*); this record is amended as its phases
are built: C1 measured (*Server memory*), C2 — routes in place of lines
in the rights — built 2026-12-10 (*Rights and roles*). C3's first part
built 2026-12-10: a route's own parameters are part of the route's object
(its history keeps them; the desktop's line file version 28), each
section solved under its routes' set and a section on routes of
different sets under each, the worst kept by the wire clearances; a
route parameter lockable for the network by a network admin
(`net_meta` `locked_parameters`, no schema step; the server refuses a
route's own set differing on it unless by a network admin)
([theory](../theory/route-parameters.md)). C3's part 2a built the same
day: the systems, circuits, structure groups and circuit starts are
objects of the model, one per item (session schema 7, no network schema
step; the line file unchanged), so a change of one is applied in place
and kept by itself instead of a whole row sent the whole way; a new
network locks the library kinds a computation reads (`ohl network
init`); a network admin's change of a locked parameter carries the
routes' own sets with it in the same command.

**C4 built 2026-12-12** (*Working sets, exports of chosen routes and the
work coming back*; in active development, not approved yet;
[decision log](../development/decisions.md#2026-12-12-built-c4-exports-of-chosen-routes-and-the-work-coming-back-o17)).
**Decision (2026-12-12):** "Unless it's very critical go ahead with
recommendations" — the plan's questions 1–5 for C4 as recommended. A
working set over any routes takes in, read-only and whole, every section
of another route within the network's **perimeter** (`perimeter_m`,
100 m by default, at least 100 and at most 10 000, a network admin's
setting) of its own structures and spans, with what solving it reads —
the section beyond the meeting point in full, each section solved under
its own route's parameters; the routes met are named. A user who may not
see all of it gets no perimeter (left out, counted), also when a change
hides part of it while the set is open. An **export of
chosen routes** (`ohl network export-routes`) is an offline working set
of whole routes, recorded with its routes' revisions at the base and
its perimeter (network schema 12). Its **work comes back as new
branches over its routes**, one per project line of the file changed
since the export (`ohl network import-branches`, the protocol's
`import_branches`), each from the export's base and compared with main
by its page, never merged by the import: a file not from a recorded
export of this network, or another user's, refused whole; an id the
file added that the model has renamed `BRANCH-id`; library files and
read-only objects changed left out and listed; a line brought back
twice refused, naming its branch; the importing user's rights now cap
what comes back (a line touching an object they may not edit refused
whole, nothing kept). The project file's format is unchanged.

### Versions per route (plan of 2026-12-09, proposed)

**Proposed, not approved; nothing built.** Asked on 2026-12-09: "it
should be per Route and then each route might have multipple branches
for the work being done to it and if it touches multiple routes then one
branch should have the possibility to be applied to multiple routes …
the goal would be to easily see what the work implies and also easily
give permissions to users on the work." The plan is in the roadmap, O17,
*Versions per route (plan 2026-12-09)*, with its 16 open questions. What
it proposes for this record:

- **Route histories over one content store.** Each route has its own
  main, revisions (the trie of its objects and its parameters, libraries
  named by reference: the route's pins) and tags; ids are content hashes
  as today, so an exported route keeps the network's revision ids. A
  **change** links the route revisions one commit, merge, revert or
  rollback makes together. An object on several routes is recorded on
  each, with the same value at every main, and changed in one change
  over all of them. Objects on no route have a model history of their
  own. A model-wide state exists only as a **network snapshot** (every
  route's main named, made when asked). The operation log stays one.
  This replaces the one history filtered by route of *One country-wide
  model* (its question 13), if approved.
- **Branches over routes**: the routes a branch covers (its users edit
  there) and those it reaches through the shared towers' rules; a base
  per route; other routes read as their mains are now; widened by
  someone who may edit on the new route; merged back as one change over
  its routes by default, route by route only for routes whose changes do
  not depend on each other; stages (branches on branches, or kept and
  never merged) and alternatives; overlaps with other open branches —
  the same objects, a deletion against a use, or objects within 1 m —
  told and listed, never blocking. Rows over bases as today (schema 6):
  no copy.
- **What a branch implies** — a page per branch, worked out from its
  rows (what it changed is exactly them), the reference and place
  indexes and the performed checks, kept current with each command;
  impact and checks on demand.
- **Rights on a branch**: a `branch` constraint in a scope and the
  branch in a target of the one function; a grant on a branch allows
  work on that branch only, capped by its giver's rights at each use;
  approvals per protected or built route (four eyes); a widening never
  extends a grant; the audit names the branch.
- **Formats**: the desktop's session schema 8 (additive; route
  histories derived from the old history, every old state rebuilt to the
  bit; older builds refuse it; the plan said 7, which C3's settings
  objects took meanwhile) and a network schema step (10); the phases of
  *One country-wide model* reshaped: C4 on route revisions, C6 replaced,
  C8, C9 and C10 extended.

**R1 built 2026-12-11** (route histories; in active development, not
approved yet; [decision log](../development/decisions.md#2026-12-11-built-r1-of-the-versions-per-route-route-histories-o17)):
`ohl_session::route_histories`. Every revision of the whole line is also
**one change** of the route histories, written in its unit of work: a
**route revision** for each route whose objects differ from the route's
revision at the first parent — the route's objects as a split tree
(always split, so a project file and a network's model make the same
route revision ids), its parents (a merge: the route's revision on each
side), author and message — and, since 2026-12-12, what its change makes
on every route (each route revision's tree and parents), so that two
changes never share a route revision: two branches from one base making
the same change of a route under one message by one user, differing
elsewhere, made one before, and the second branch's revision missed the
route ([decision log](../development/decisions.md#2026-12-12-fixed-route-revision-ids-shared-by-two-changes-o17-r1)).
Route revisions made before keep their ids. What is on a route is counted from the
revision's state alone — the shared towers' rules, a system or circuit on
its sections' routes, a structure group on its structures', a circuit
start on its structure's, an annotation on those of what it is attached
to — so an object on several routes has an entry in each route's tree
(its value stored once) and one change changes it on all of them. The
rest — the line's settings, performed checks' reports, objects on no
route — and the library files are **the model's own history** (route
`""`). Each route's `main`, **tags per route** (made by who edits the
route) and **network snapshots** (every route's main, taken by an admin;
a tag of the whole line gives each route a tag and a snapshot of its
name) are refs of their own. Revisions of before (a project of session
schema 7 or older, a model of network schema 9, a bundle brought in)
have their changes **derived** when opened, by the same rule — the same
rows, id for id, as tested on random edits. Every revision **rebuilt**
from its route revisions equals its tree, to the bit (`ohl project
check-routes`). The log's routes are worked out from the route trees.
The whole line's history, branches, merges and reviews are unchanged:
branches over routes are R2. Session schema 8, network schema 10.

**R2 built 2026-12-11** (branches over routes, on the desktop; in active
development, not approved yet; [decision log](../development/decisions.md#2026-12-11-built-r2-of-the-versions-per-route-branches-over-routes-o17)):
`ohl_session::route_branches`. A branch over routes is a project line
(its rows over the revision it starts from) with a record — routes
covered, a base per route (each route's head at the revision it starts
from), a parent (a stage), a state — kept in the project's settings (no
format step); its line is a branch over the covered routes' working set,
so the shared towers' rules decide its edits. What it changed, the routes
it reaches and its merge groups are read from the route histories alone
(its head's route trees against its bases). It is **merged into the
mains** three-way per route, the objects that differ on either side of
the group's routes read alone and merged by the merge engine of whole
states, validated whole, written as one change whose route revisions
each have the branch's route revision as second parent — **all at once**
(the whole line's revision with two parents) or **by merge group** (one
parent; the group's routes leave the branch). Tested against today's
merge of the whole line (the oracle) on random edits: the same state or
the same conflicts; group by group ends where all at once does. Bring
in, stages (into the mains only after their parent), stages kept (closed
with a tag), alternatives compared and overlaps (the same object, a
deleted object named, structures added within 1 m) are built; a branch
reads the routes it does not cover as at its start until brought in (the
merge reads the mains now); the overlaps are worked out when asked, not
kept in an index; the desktop app's windows come later.

**R3 built 2026-12-11** (*What this branch changes*, on the desktop; in
active development, not approved yet; [decision log](../development/decisions.md#2026-12-11-built-r3-of-the-versions-per-route-what-this-branch-changes-o17)):
`ohl_session::branch_page`. One page per branch over routes — routes
covered, reached and read live, alignments, merge groups; objects added,
changed, deleted and replaced by kind; sections whose wire changes and
structures whose loads change; library files (added, changed, removed,
renamed) and the entries the changed objects name; shared towers with the
routes they reach; circuits; overlaps; the performed checks of main
against the branch's and the engineering impact on demand — as HTML and
JSON (`ohl project branch-summary`) and as the third part of the desktop
app's Routes page. Worked out from the branch's own changes: its head's
route trees against its bases and, while work is not committed, its
working state against its head; the values before read from the base
route trees by hash. **Kept current per command**: each command applied
marks the objects it changed and only those are read again; the page is
made whole again only when the branch's record, head or log moved
otherwise. **The overlap index** (R2's question 24) is kept the same way
and equals the overlaps worked out when asked (tested on random edits).
**The routes not covered read live** (R2's question 21): when the branch
is worked on and before it brings in, each route it neither covers,
changed nor merged whose main moved on is taken from its main into the
branch's working state (one log entry of kind `live`, no revision) and its
base moves on; a route whose changed objects lie on a route held at its
base is held too. **The model's own history in every merge group** (R2's
question 27) is kept, on the safe side: a library file or a line setting
reaches every route that uses it, and the page now names the entries the
changed objects use. Measured: [performance](../development/performance.md#versions-per-route-r3-what-this-branch-changes-2026-12-11).

**R4 built 2026-12-11** (*Rights on branches*; in active development, not
approved yet; [decision log](../development/decisions.md#2026-12-11-built-r4-of-the-versions-per-route-rights-on-branches-o17)).
**The network's one function** (`ohl_session::rights`, phase 7's model
kept): a scope may name a **branch** (and then a route: grants on a
branch are given route by route, so widening it extends none); a target
is asked on main, **on a branch** (`Target::OnBranch`) or is a branch's
own acts (`Target::Branch`: see, work, give rights). On a branch a user
holds (a) their grants on that branch, each **capped by the rights of
who gave it**, compiled with it (a giver's rights changed: the cap with
them at the next compilation, which every change of the rights makes; a
cycle of givers or more than four gives nothing), (b) the maker's own
grants, (c) the grants of route and network admins (`manage_rights`) on
what they cover; a grant on a branch never covers a target on main or on
another branch; denies of no branch apply on every branch. Who gives
(`may_give_on_branch`): the maker or who manages rights on the route
named; who approves a route (`may_approve`): `review` on it on the
branch, never the maker; the routes needing approval: the built or
protected ones changed. Property-tested over random roles, givers and
assignments. The network's store refuses a scope on a branch until R5
(no column yet), and the operations on branches over routes stay
refused on a network's server (R2's question 28). **A project file**
(`ohl_session::branch_rights`): its three roles and edit grants kept; a
grant may name a branch and its routes; the maker, admins and members
work on a branch, nobody else; a member's command decided by their
grants on the branch (kinds, objects, area as it runs; its objects'
routes before and after it from a trial taken back), capped by the
giver's rights read at each use; widening extends no grant (asked, then
extended one by one); **approvals per route** into a protected main
(per branch, route and the branch head's route tree: a later commit
lapses only the routes whose part changed; never the maker nor the one
merging; an admin merges alone); every act audited. Property-tested over
random grants, roles, widenings, commands, commits and merges. The
security review's section:
[server security review](../development/server-security-review.md#rights-on-branches-over-routes-o17-r4-2026-12-11).

**R5 built 2026-12-11** (*On the server*; in active development, not
approved yet; [decision log](../development/decisions.md#2026-12-11-built-r5-of-the-versions-per-route-on-the-server-o17)).
**Network schema 11**: an assignment may name a branch (R4's scope,
kept), and **the authority's refs per route** — `route_branch` and
`route_branch_route`, each branch over routes' maker, state, parent and
its base per route covered — written by the store in the unit that writes
the session's record of the branches (kept in the model's settings as in
a project file), filled by the migration. A network's server **serves**
route tags, snapshots and every act on a branch over routes, decided by
the one function before the act (made: each route seen with something
editable; worked on, committed, brought in, submitted: edit on the
branch; its record changed: manage rights on the branch; approved:
review on the route on the branch, never the maker) and on every object
after it in the same unit (on the branch with `Target::OnBranch`; a
merge's on main, each built or protected route's part approved by
somebody else who may still approve it, or its route admin merging);
every act audited. The session takes these rules from the server
(`RoleSource::branch_rules`) instead of a project file's grants. Grants
on a branch are network assignments (`ohl network rights assign …
--branch --route`). **Protocol 4 kept**: *RouteBranches* (the branches a
user sees, with their refs per route and the routes waiting for an
approval) and *BranchOverlay* (a branch's changed objects with their
bounds, for a map; hidden ones counted) added; a replica of a route is
told a branch's merge with its rows. Property-tested through the server.
Security review:
[branches over routes on the server](../development/server-security-review.md#branches-over-routes-on-the-server-o17-r5-2026-12-11).

### Measured first

A **synthetic country** of the operator's size (12 000 pylons, 2.5 systems
each, routes, alignments, structures, sections and wires; synthetic LiDAR
on a handful of sample tiles only, its scaling measured per tile and
extrapolated) is generated deterministically (`ohl synth country`, a hash
per seed tested) and every phase is measured on it. No stress setting
beyond the operator's size (**Decision:** "Just reduce the synthetic test"). Real
utility data is never in the repository; it is measured locally only.

### Phases

0 decisions · 1 synthetic country and baseline · 2 store interface (SQLite)
· 3 incremental, locally validated session · 4 PostgreSQL store, import and
per-model export · 5 server on the database · 6 client working set and
context · 7 rights and roles · 8 shared towers rule · 9 country libraries ·
10 scoped computations · 11 versions at scale · 12 offline working set ·
13 security, deployment, backups · 14 scale validation. Phases 2 and 3 come
first: they also make big desktop projects faster.

## Consequences

- The session talks to a store, not to SQLite; new SQL goes into a store
  implementation. Every store test runs on both stores (phase 4 on).
- The project file stays the exchange and desktop format; nothing in it
  changes for the server, except the meta keys of a model exported from
  a network.
- Checks gain a reach and a pulled-in list (phase 10, an engine change);
  plugin checks gain an optional reach (an additive plugin interface step,
  [ADR-0012](0012-plugin-interface-versions.md), asked before it is made).
- Two modes could drift apart: one session code, one test suite on both
  stores.
- The operator's side runs a database server, backups and upgrades.
- Not decided yet (later phases): splitting the network into writers per
  region (not planned); object storage for point clouds (only if backups or
  size demand it).
