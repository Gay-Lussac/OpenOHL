# OHL-Server, the admin app

*Stages A to F built 2026-11-28 (ROADMAP O17, the decisions of
the same day), in active development, not approved yet.* OHL-Server
(`ohl-server-app`) is the third application of OpenOHL, beside OHL-Design
and OHL-Structure: an app **for the admins of a network's server**
([server mode](server.md), [deployment](server-deployment.md)). It shows
the server's state and runs its operations, draws a simplified map of
the network, and manages the rights of its users. It does no engineering
work: no editing of lines, no 3D, no checks.

It talks to the server's protocol only, **never to the database**: what
it shows and changes goes through the server, which checks every message
with the same rights function as every other client's and writes every
change to the network's append-only audit
([ADR-0013](../adr/0013-country-server.md),
[security review](../development/server-security-review.md#the-admin-messages-2026-11-28)).

Who may open it (decision 3): **network admins**, **route
admins** (for their routes, or a whole line) and **library maintainers** (for their
libraries). Each sees only the pages and objects their rights allow; a
user who neither manages rights nor maintains a library is refused (and
the refusal is audited). A library maintainer (a role that may review and
lock, on a library) sees the Overview's counts, the map and the rights
pages read-only, their libraries in the Assignments' list, and changes
**their libraries** on the [Libraries](#libraries) page (grant, refuse,
release, withdraw, lock); giving rights on a library needs *manage
rights* there.

The pages of stages C to F (Shared towers, Lines, Libraries, Audit) need
a server of the same program (admin messages 2); on an older server they
are not shown and the app says nothing more. The [Routes](#routes) and
[Branches](#branches) pages, a branch's changes on the map and the audit
of one branch (built 2026-12-24, in active development, not approved yet)
need admin messages 5, in the same way. A
[route's library pins](#the-library-pins-of-a-route-window) (built
2026-12-27, in active development, not approved yet) need admin messages
8; on an older server their button is greyed and says so.

**A designer who manages nothing cannot open this app**, even when they
made a branch: they see their branches in
OHL-Design; giving rights on them needs the command line (`ohl network
rights assign … --branch NAME`).

| Page | Network admin | Route admin, library maintainer |
|---|---|---|
| Overview | everything | the program, the counts of what they manage |
| Operations | yes | not shown |
| Map | every route | the routes they may see |
| Routes | every route, its settings, export | the routes they may see; settings of the routes they answer for |
| Branches | every branch, its rights | the branches over routes they may see; rights on the routes they answer for |
| Users and groups | changes | read-only list |
| Roles | edits the network's own roles | read-only matrix |
| Assignments | every scope, denies | their routes', lines' or libraries' scopes only, no deny |
| See as user | yes, and explain | what both they and the user may see, explain |
| Shared towers | every tower, who may edit | the towers they may see; who may edit on their lines |
| Lines | export, import | export the lines they may export whole |
| Libraries | every kind, every change | their libraries' changes; the rest read-only |
| Plugins | every line's plugin set | the plugin sets of the lines whose rights they manage |
| Audit | yes | not shown |

![The start page: host a network, or connect to a server](../images/ohl-server/ohl-server-start.png)

## Starting it

1. Start `ohl-server-app` (built with the other programs:
   `cargo run --release -p ohl-server-app`).
2. Choose a mode on the start page: **Host a network** (the server runs
   inside the app) or **Connect to a server** (a server running
   elsewhere, the production way).
3. Once signed in, the pages are on the left; what the server said last
   is at the bottom (in red when refused).

## Host mode

The network's server runs inside the app — for a small office or a
test. **Closing the app stops the server**; it asks first and names who
is connected. For a server that keeps running without the app, use `ohl
network serve` ([deployment](server-deployment.md)) and connect to it.

[A network from nothing to the first merge](first-network.md) goes through
it from the empty database on.

1. **Database**: the connection string (`host=… dbname=… user=…` or
   `postgresql://…`), as `ohl network serve` takes it, and its **password
   file**. **How to make the database** below the form has PostgreSQL's
   statements to copy.
2. **Admin**: you, a network admin of that database; on a new network you
   become its first.
3. **Listen on**, **Address in the invitations**: where the server listens,
   and the name or address the others reach it at. The invitations' key, the
   server's certificate and the backups go into a folder of the app's own per
   database (shown in grey), unless you name others.
4. **Look at the database** (optional) says its schema and its network
   admins, and ticks **First network admin** when there is none (as `ohl
   network rights bootstrap`, audited). In an empty database a new network is
   made at the start (as `ohl network init`); an older one is migrated at the
   start — refused without a backup younger than the
   network's `backup_max_age_hours` (24 h by default), as `ohl network
   serve` refuses.
5. **Host**: every line is read (seconds on a country), then the app
   signs in to its own server with your personal invitation.

![Host mode: the database looked at before the start](../images/ohl-server/ohl-server-host-form.png)

**The form** (left half of the start page), top to bottom — every field
text, each with its **(?)**. The form is kept on this computer for the next
start, except a connection string that holds a password:

| Field | Default | What it is — what changes |
|---|---|---|
| **Database** | empty | The connection string (`host=… dbname=… user=…` or `postgresql://…`), as `ohl network serve --database` takes it. Required. |
| **Password file** | empty | A file holding the database's password (empty: none, or in the string). The password is never shown or kept. |
| **Admin** | empty | You: a network admin of this database (the app signs in as you). On a new network you become its first. |
| **TLS** | empty | `disable`, `require`, `verify-ca` or `verify-full` (empty: the string's, else the default). A database on another host is reached with TLS only ([security](server.md#security-sign-in-and-backups-phase-13-in-active-development)). |
| **CA file** | empty | The database's CA (PEM), for `verify-ca` / `verify-full`. |
| **Listen on** | `0.0.0.0:4433` | The address and UDP port (QUIC) the server listens on. `0.0.0.0` takes connections from other computers, `127.0.0.1` from this one only. |
| **Address in the invitations** | empty | The name or address the others reach this computer at, without the port (empty: its address on the local network). It is part of every invitation: take one that stays the same. |
| **Keys file** | empty | Keeps the personal invitations' key and, beside it (`FILE.tls`), the server's certificate, so that invitations still work after a restart. Keep both private. Empty: the file in the app's own folder, shown in grey. |
| **Backup folder** | empty | Where Operations › Backups writes. Copy it to another computer too. Empty: the folder in the app's own, shown in grey. |
| **Terrain background** | empty | A background file (`.ohlbg`): the web viewer draws its aerial photos and heights under the lines. Only read, only to look at. Missing or damaged: the server runs on without it, and Operations › Settings says why. **Make…** makes one from photos and heights on this computer ([the window](server-background.md#make-the-background-in-ohl-server)). [The terrain background](server-background.md) |
| **First network admin (only while the network has none)** | off | Makes **Admin** the network's first admin (as `ohl network rights bootstrap`, audited); refused once the network has one. Ticked by itself when a look or a start finds none. |
| **Look at the database** | | Reads the database without starting: its schema and its network admins (below the buttons; red when it cannot, with what to do). |
| **Host** | | Starts the server (*reading every line…*) and signs in to it. Red under the buttons when it cannot (the database unreachable, a migration refused without a recent backup, an **Admin** the network does not know). |
| **How to make the database** | closed | PostgreSQL's statements for an empty database of a network, with **Copy**. |

### The Stop the server window

Closing the app (its close button) or **Stop the server…** (top bar, host
mode) asks first:

![Closing in host mode names who is connected](../images/ohl-server/ohl-server-closing.png)

| Control or line | What it does |
|---|---|
| The sentence, **(?) more**, **User guide ↗** | Says that closing stops the server and lets every user go; **User guide ↗** opens this section. |
| *Nobody else is connected.* / *N other connection(s):* and their list | Who is let go: each user and what they follow. |
| *Making the terrain background: N %* | Only while [tiles are made](server-background.md#make-the-background-in-ohl-server): closing stops that too; photo tiles already made are kept. Without a hosted server the window is called **Stop making the terrain background** and its button **Stop and close**. |
| **Stop the server and close** | Lets every user go (they keep their offline work and join again once a server runs), stops the server and closes the app. |
| **Cancel** (or Escape, or the window's ✕) | Keeps it running. The question never takes Enter. |

What is kept: every change the server accepted is in the database
already; nothing of the app's own is lost. An edit a user sent that the
server had not answered when it stopped is not in the database: they
make it again.

## Connect mode

1. **Invitation**: your personal invitation (`ohl://address/code/…`, from
   a network admin — `ohl network serve --invite NAME`, or Users and
   groups › Invite).
2. **User**: your user name on the network.
3. **Connect**. Or **Sign in…** when the server offers the
   organisation's identity provider (OIDC): the browser opens its page;
   the token comes back to the app and stays in memory only, as in
   OHL-Design's [sign-in](sign-in.md). The invitation then only names the
   server (its address and certificate).

| Field or button | Default | What it does |
|---|---|---|
| **Invitation** | empty | `ohl://address/code/fingerprint`: the server's address, your access code, the server's certificate (only that server is talked to). With **Sign in…** its code is not used. |
| **User** | empty | Your user name on the network. |
| **Connect** | | Joins with the invitation (*joining…*). Greyed while a start, a join or a sign-in runs. |
| **Sign in…** | | Your organisation's sign-in in your browser (*waiting for the browser…*, with **Cancel**); the token stays in memory only. |

A server older than the admin messages is said ("update the server");
the app connects to nothing else. A user who neither manages rights nor
maintains a library is refused (and the refusal is audited).

### The connection

![The connection ended: the red line "The connection ended: the server stopped" at the bottom, with Connect again and Back to the start page](../images/ohl-server/ohl-server-connection-ended.png)

The **top bar** says how you are connected — *Connected to ADDRESS as
USER*, *Hosting on ADDRESS — signed in as USER* — with **Disconnect**
(connect mode), **Stop the server…** (host mode) and the app's **User
guide ↗**. The **bottom line** says what the server answered last (red
when refused), and a spinner per request waiting.

When the connection ends (the server stopped, the network dropped, you
were let go), the bottom says *The connection ended: WHY*; the pages
show what was read last and nothing can be changed until you connect
again. Two buttons come:

- **Connect again**: joins again as you joined last (the same invitation
  or sign-in), on the page you were on.
- **Back to the start page**: leaves it.

**When your own rights change** (someone changed an assignment of yours,
or an import added you to a line) the server lets your connection go;
the app joins again by itself within 10 s, on the same page. Nothing you
typed in a window that was open is sent: what the server had not
answered is not done — look, and do it again.

## Overview

The server at a glance, refreshed every 5 seconds: its version, the
network's schema and the server's, the protocol, the uptime, the lines,
routes and structures, the users connected, the working sets open, the
job queue (checks, exports and bundles waiting, a check or an export
running), the last backup and its age. **Warnings** (also counted under
the page list): no backup recorded, a backup older than 24 h,
migrations pending, routes with results out of date.

**Getting started** (network admins, until all of it is done): what a new
network still needs — a project, the people, their rights, the first backup —
with a button to the page of the next step
([the steps](first-network.md#getting-started)).

![The Overview of a synthetic network: no backup yet](../images/ohl-server/ohl-server-overview.png)

## Operations

Network admins only. Every action is in the audit.

### Backups

**Back up now** writes a backup into a new folder of the server's backup
folder (`--backup-dir` of `ohl network serve`, or the host form's):
PostgreSQL's dump of the whole network in one snapshot and its manifest
(each line's hash), made while the server runs; it is recorded, so a
migration may run within the next 24 h. The list shows each backup's
time, lines, size and maker. **Restore drill** checks a backup: its
dump against the manifest's hash; with a **drill database**
(`--drill-database`, an empty database never the network's own) it is
restored there and every line and the network's own tables are compared
with the manifest — the full drill. Empty the drill database before the
next one. One backup or drill runs at a time; the server keeps serving
meanwhile.

![Backups: one made from the app](../images/ohl-server/ohl-server-backups.png)

### Migrations

The network's schema and the running server's. A running server is on
its own schema: a migration happens when a server program of a newer
version starts, refused without a backup younger than
`backup_max_age_hours` (or `ohl network migrate`, see
[deployment](server-deployment.md#backups-and-restores)). The tab says
whether the last backup allows one. Update the server and the applications
together: after a commit that records only a route's library release, an
application from before 2026-12-31 that is joined to a hosted project has to
join again.

![Migrations: none pending](../images/ohl-server/ohl-server-migrations.png)

### Log

The server's log (the newest 4000 lines it keeps), in a fixed-height box
that follows the newest line; **Filter** keeps the lines holding a text.
No secret is ever logged.

![The server's log, filtered](../images/ohl-server/ohl-server-log.png)

### Sessions

Who is connected, since when, and what they follow. **Let go…** asks for
a reason (shown to the user, kept in the audit) and closes their
connection; they may join again at once — disable the user (Users and
groups) to keep them out. Your own connection is not let go here.

![Sessions](../images/ohl-server/ohl-server-sessions.png)

#### The Let a connection go window

![The Let a connection go window: "bob's connection 7 is let go; they are shown why.", its (?) more and User guide buttons, the Reason field holding "the server restarts at 18:00", and the buttons Let go and Cancel](../images/ohl-server/ohl-server-let-go.png)

| Control | Default | What it does |
|---|---|---|
| The sentence, **(?) more**, **User guide ↗** | | Whose connection goes; they may join again at once (disable the user to keep them out); **User guide ↗** opens this section. |
| **Reason** | empty | Required: shown to the user and kept in the audit. |
| **Let go** | | Closes that connection (greyed until a reason is typed: *Say why first*). The user's edits the server had not answered are not done. |
| **Cancel** (Escape, or the window's ✕) | | Nothing happens. |

### Settings

**start** settings are the server's start options (its command line or
configuration: changed by starting it again), read-only; the database is
shown by host and name only, never its password. **network** settings
are the network's own (`ohl network setting`, today
`backup_max_age_hours`): **Change…** beside one sets it (network admins;
the server checks the value and keeps the change in the audit).

![Settings](../images/ohl-server/ohl-server-settings.png)

#### The Change a setting window

![The Change a setting window: "The network's backup_max_age_hours changed.", its (?) more and User guide buttons, the Value field holding 48, and the buttons Change and Cancel](../images/ohl-server/ohl-server-change-setting.png)

| Control | Default | What it does |
|---|---|---|
| The sentence, **(?) more**, **User guide ↗** | | Which network setting changes (kept in the database, in the audit; network admins only); **User guide ↗** opens this section. |
| **Value** | the setting's value now (empty while it is the default) | Its new value. `backup_max_age_hours`: hours (24 by default) a backup may be old for a migration to start — a larger value lets a migration run on an older backup, so more work since that backup is at risk if the migration fails. The server checks the value and refuses one it cannot take. |
| **Change** | | Sets it (greyed while empty: *A value first*). |
| **Cancel** (Escape, or the window's ✕) | | Nothing changes. |

## Map

2D, read-only, simplified: never measured on (each alignment drawn with
at most 64 of its points).

- **Colour by** voltage (the highest nominal voltage of the route's
  line's systems), owner (the line's systems' owner) or state (results
  out of date, in use, locks held).
- **Shared towers** (on two routes or more) are always marked (small
  squares); **structures** are drawn as dots once the view is narrower
  than 40 km (asked for the area in view, 20 000 at most).
- **Overlays**: the assignment selected on the Assignments page (its
  routes, line or region in green), the working sets in use (yellow),
  locks (a purple dot), stale results (red dashes).
- **No background by default.** **Region outlines…** imports outlines
  from a GeoJSON file (polygons, multi-polygons, lines; in the network's
  own coordinates, as the file gives them); they are kept with the app's
  settings on this computer, never on the server.
- Drag to pan, scroll to zoom, **Fit** to see everything. A click picks
  a route or a structure: **Use as the assignment's scope** takes it to
  the Assignments page; **Use the view as a region scope** takes the
  rectangle in view.

![The map of the synthetic country, coloured by voltage](../images/ohl-server/ohl-server-map.png)

![Zoomed in: structures as dots, shared towers as squares](../images/ohl-server/ohl-server-map-structures.png)

### Drawing a region

A polygon of your own as an assignment's region (stage C):

1. **Draw a region**, then click its corners on the map (pan and zoom as
   usual; **Undo corner** takes the last one back).
2. **Finish the region** (three corners or more): it becomes the scope
   of the new assignment on the Assignments page. A polygon whose edges
   cross is refused (the server refuses it too) — undo corners or draw
   it again. **Cancel** or **Escape**: nothing drawn.

A region grants what lies wholly inside it and denies what it touches
(the rights' rule). A concave polygon is drawn outlined, a convex one
filled too.

![A region being drawn (before Finish)](../images/ohl-server/ohl-server-draw-region.png)

### Background from your own map server

None by default, and **no request goes anywhere** until you type a URL
and tick **background** (decision 5: no third-party default).
The map then asks your organisation's own map server for **one image of
the view** in the network's own coordinate system, once the view rests
(0.4 s), on a thread of its own; panning and zooming keep the last image
until the next one comes.

1. Type the URL template beside **background**: `{x0}`, `{y0}`, `{x1}`,
   `{y1}` are the view (m, the network's coordinates), `{width}`,
   `{height}` the picture's size in pixels, `{crs}` the network's
   coordinate system. For example a WMS GetMap request:
   `https://maps.example/wms?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=base&CRS={crs}&BBOX={x0},{y0},{x1},{y1}&WIDTH={width}&HEIGHT={height}&FORMAT=image/png`.
2. Tick **background**.

Only `https://` (or `http://`) URLs; 15 s and 32 MB at most per image;
no redirect followed; a PNG or JPEG. The URL is kept with the app's
settings on this computer, never on the server. Your map server learns
the area you look at.

| Before (no background) | After (an image of an own map server) |
|---|---|
| ![](../images/ohl-server/ohl-server-map.png) | ![](../images/ohl-server/ohl-server-background.png) |

### A branch's changes on the map

*Built 2026-12-24, in active development, not approved yet.* What an open
[branch](#branches) changes, drawn over the routes:

1. Pick the branch beside **Branch** (above the map), or press **On the
   map** on the Branches page: the view goes to its changes.
2. The routes it covers are underlaid in light blue; each object it
   changes is a box where it stands: **added** green, **changed** orange,
   **deleted** red (where main has it), **replaced** purple, each counted
   beside the choice. *N without a place* (a library file, a setting) and
   *N you may not see* are counted, never drawn.
3. **none** takes it away.

It is looked at again every 30 seconds and drawn anew when the branch
changed; a branch merged or dropped meanwhile disappears from the map.

![A branch's changes on the map: its route in light blue, the moved towers as orange boxes](../images/ohl-server/ohl-server-branch-map.png)

## Routes

*Built 2026-12-24, in active development, not approved yet.* The routes
you may see, in one table. **Search** takes words of any column (also
*built*, *protected*, *out of date*); a click on a header sorts by it,
another click the other way; the borders between headers are dragged.

![The Routes page: the table, one route picked with its history below](../images/ohl-server/ohl-server-routes.png)

| Column | What it says |
|---|---|
| the tick | Chosen for an export (needs *export* and *edit* on the whole route) |
| **Route**, **Name** | Its id (with its model when the network has several) and name |
| **Route admin** | Who manages rights on the whole route, the network admins aside; *none*: the network admins answer for it; *–*: told only to who manages rights there |
| **Owner group** | The group that answers for it |
| **Guard** | *built*, *protected* or both: main changes only through the route's admin or an approved branch |
| **Last change**, **By** | Its last recorded change on main (UTC); its message on hover, told to who wrote it and to who sees the whole model (it may name what you may not see; so are a tag's note, why results are out of date and the details of what was done on a branch) |
| **Tags** | Its named states |
| **Out of date** | Its results are out of date; why, on hover |
| **Branches** | The open branches covering it (those you may see) |
| **Structures** | Structures on it |

Changes on main that no history records yet are said under the table;
they are recorded at the next commit, merge or export.

**Click a route** for the rest:

- **Settings…**: [its settings](#the-route-settings-window).
- **Library pins…**: the [library releases](#the-library-pins-of-a-route-window)
  it takes its wires, structure types and insulator assemblies from.
- **Give rights…**: the [Assignments](#assignments) page with this route
  as the scope.
- **On the map**, and a link to each of its branches.
- **History**: its recorded changes, newest first, 100 at a time
  (**Newer**, **Older**), those made on a branch too; *main now* marks the
  one that is the route on main. And its tags. What each change did to the
  objects is shown in OHL-Design, not here.

**Export chosen routes** (as `ohl network export-routes`): tick them, then
**Export N route(s)…** and choose the file. It holds the ticked routes to
edit and what is around them read-only; what it left out, because you may
not see it, is said when it is written. **reach by hand** sets how far
around the routes it goes, m (off: what the field checks need). Routes of
one model at a time. Such a file comes back as branches, in OHL-Design
([offline working sets](offline-working-set.md)) or with `ohl network
import-branches`: this app does not bring it back.

A network that still has one model per line shows the same table, one
model after the other; whole lines are exported and imported on the
[Lines](#lines) page as before.

### The Route settings window

![The Route settings window: Owner group east, Built off, Protected on, What changes… and Cancel](../images/ohl-server/ohl-server-route-settings.png)

| Control | Default | What it does |
|---|---|---|
| The sentence, **(?) more**, **User guide ↗** | | Which route; **User guide ↗** opens this section. |
| **Owner group** | as it is | The group that answers for the route and is told when its results go out of date. It gives nobody a right by itself. Set by who manages rights on the whole route. |
| **Built** | as it is | The route stands. Set by who may *lock* the whole route. |
| **Protected** | as it is | The same guard for a route that is not built. |
| **What changes…** | | Opens [what changes](#what-changes): from what to what, who can no longer change main directly (named to who manages rights there, else counted), which open branches need an approval from now on. Nothing is saved before **Save** there. Greyed while nothing is changed. |
| **Cancel** (Escape, or the window's ✕) | | Nothing changes. |

![What changes when a route is protected: who works through a branch from now on](../images/ohl-server/ohl-server-route-changes.png)

## Branches

*Built 2026-12-24, in active development, not approved yet.* The
[branches over routes](versions.md#branches-over-routes) you may see:
where they stand and who works on them. On a network they come from work
brought back to it, in OHL-Design ([offline working
sets](offline-working-set.md)) or with `ohl network import-branches`.

This page shows branches and gives rights on them. **Submitting,
approving, rejecting and merging** a branch is done in OHL-Design, joined
to the network: [the Routes page on a
network](versions.md#the-routes-page-on-a-network).

**Branches over a working set are not listed here.** Offline work brought
back as a bundle makes such a branch. It has no members and rights of its
own; OHL-Design's Routes page lists it, merges it and deletes it once it is
merged.

![The Branches page: the table, and what the branch picked changes](../images/ohl-server/ohl-server-branches.png)

| Column | What it says |
|---|---|
| **Branch** | Its name; what the work is, on hover |
| **Maker**, **State** | Who made it; open, a stage, merged or dropped (the last two with **merged and dropped too**) |
| **Routes** | The routes it covers; *+N you may not see* counts the others |
| **Waiting** | Its built or protected routes that wait for an approval, and those rejected (*n rejected*) |
| **Objects** | Objects it changes that you may see (counted while it is worked on; *…*: not yet; after a start the server reads the branches one after the other) |
| **Overlaps** | Other open branches changing the same objects |
| **Last change**, **By** | Its last commit, or what was done on it (UTC) |

The last changed come first, until a header is clicked. **Search** also
takes *waiting* and *rejected*. At most 1000 branches are listed, the ones worked on
first; the count is always whole.

**Click a branch**, then:

- **What it changes**: the page OHL-Design has (*What this branch
  changes*), in the same words: routes, objects, wires and loads,
  library, shared towers, overlaps. **compare the checks** adds the
  performed checks, main against the branch. **Save as HTML…** keeps it
  as a file. What the changes mean for the results is worked out in
  OHL-Design only.
- **Members and rights**: next section.
- **On the map**: [its changes](#a-branchs-changes-on-the-map).
- **Its audit** (network admins): the [Audit](#audit) page, this branch
  only.

### Members and rights

![Members and rights of a branch: its routes and approvals, a member, the fields to give a right](../images/ohl-server/ohl-server-branch-members.png)

- **Routes and approvals**: each route, its guard, where its approval
  stands (*waiting*, *approved*, *rejected*, and by whom; *changed since*
  an older decision; *submitted again*) and who may approve it. A part
  rejected is merged by nobody until it changes, or somebody who may
  approve it does; the other routes go on.
- **Members**: each right given on the branch, and what it **gives**
  there now. A right on a branch counts on that branch only and never
  gives more than its giver holds there: a giver who lost their rights
  leaves *nothing*. **Take back…**: its giver, the branch's maker or the
  route's admin. Rights you may not see are counted.
- **Give**: a user or a group, a role, one route of the branch, then
  **Give…**. When a branch was widened, a right does not follow to the
  new route by itself: **Give it there too…**.
- **What was done on it**: the newest 200 acts.

Giving and taking back open [what changes](#what-changes) first.

## Users and groups

Everyone the network knows: active or disabled, network admin,
connected, their groups. Network admins change them; others see the list
(to pick whom to assign).

1. **Invite a user…**: a name, a display name, the days the invitation
   is valid (90 by default). The user is added (no rights until
   assigned) and their personal invitation is shown **once** — pass it
   on by a safe way; anyone holding it signs in as that user.
2. **Reissue invitation…**: a new one; every older invitation of that
   user is refused from now on, and they are let go if connected. The
   window says first whether they are connected now.
3. **Disable…** / **Enable…**: a disabled user has no rights at all and
   is let go.
4. **Groups** (a role given to a group reaches every member): a name and
   **Add group…**; pick a *user…* and **Add** to make them a member, **×**
   takes one out; **Delete group…** removes the group with its
   assignments.

Each change goes through [what changes](#what-changes) first.

![Users and groups](../images/ohl-server/ohl-server-users.png)

### The Invite a user window

![The Invite a user window: the sentence and its (?) more and User guide buttons, Name dora, Display name empty, Valid 30 d, and the buttons Invite and Cancel](../images/ohl-server/ohl-server-invite.png)

**Invite a user…** (network admins) opens it.

| Control | Unit | Default | Range | What it does |
|---|---|---|---|---|
| The sentence, **(?) more**, **User guide ↗** | | | | A user is added to the network — **no rights until assigned** — and their personal invitation made; **User guide ↗** opens this section. |
| **Name** | text | empty | not empty | Their user name, as they sign in. |
| **Display name** | text | empty | optional | The name shown beside it. |
| **Valid** | days | 90 | 1–3 650 | How long the invitation works; after it the user needs a new one (**Reissue invitation**) or the organisation's sign-in. |
| **Invite** (Enter) | | | | Adds the user and makes the invitation; the [Invitation window](#the-invitation-window) shows it. Greyed until a name is typed (*A name first*). In the audit. |
| **Cancel** (Escape, or the window's ✕) | | | | Nothing changes. |

### The Invitation window

![An invitation, shown once](../images/ohl-server/ohl-server-invitation.png)

| Control or line | What it does |
|---|---|
| The sentence, **(?) more**, **User guide ↗** | Whose personal invitation it is; it is **shown once and kept nowhere by this app** — anyone holding it signs in as that user: treat it like a password. **User guide ↗** opens this section. |
| The invitation | `ohl://…`, to select or copy. |
| *Valid until DATE (UTC).* / *Valid until reissued.* | When it stops working. |
| *NAME pastes it in OHL-Design…* | What its user does with it. |
| *Its address is this computer's own…* | Only when it is so: the server is reached under `127.0.0.1`, which is nobody else's way to it. |
| **Copy** | Puts it on the clipboard. |
| **Close** (Escape, or the window's ✕) | Closes the window; the invitation cannot be shown again — reissue one if it was lost (the old one then stops working). |

### Identities

For a server with the organisation's identity provider (OIDC, `--oidc-*`):
each provider's subject signs in as the network user it is mapped to; a
subject mapped to nobody is refused. Network admins only.

1. Type the **Issuer** (exactly as the server's `--oidc-issuer`) and the
   **Subject** (the ID token's `sub`), pick the **user**.
2. **Map…**, then [what changes](#what-changes) and **Save**.
3. **Unmap…** beside a row: that subject no longer signs in.

Both are in the audit (as `ohl network rights map-identity` /
`unmap-identity`).

## Roles

The permission matrix: rows the roles, columns the permissions (see,
edit, create, delete, review, export, lock, request, manage rights). The
**shipped** roles (viewer, designer, checker, library_maintainer,
route_admin — called line_admin before network schema 9 —, network_admin)
are read-only; the network's own roles are
edited by network admins: tick, then **Save…** (what changes first).
**Add role…** makes a role that may see; **Delete…** removes an own
role (refused while an assignment names it).

![Roles: the permission matrix](../images/ohl-server/ohl-server-roles.png)

## Assignments

Who holds which role where: a user or a group × a role × a scope, down
to a single object or library entry. Default deny: nothing is allowed
that no assignment gives. A **deny** is set by network admins only.

1. **Who**: a user or a group. **Role**: its permissions are given (or,
   with deny, denied) on the scope. **Deny** (network admins). **Note**
   (kept with the assignment).
2. **Scope**: **Whole network** (network admins), or in the tree —
   network › line › route › structure (a route's structures are asked
   for when it is opened) — or in the **Libraries** list (kind › file ›
   entry), or from the map (a route, a structure, the view as a region).
   A route admin sees only their routes, a library maintainer only their
   libraries.
3. **Show what changes…**, then **Save**.

The list on the left shows the assignments whose scope you manage,
grouped by who holds them; a click shows one on the map, **Remove…**
takes it away (what changes first). Under a role that reviews a route
whole: *may approve route …'s part of every branch*. It holds since
2026-12-25 for the assignments made before, too
([who may do what](server.md#branches-over-routes-on-a-network-o17-r5-in-active-development)).

![Assignments: the new assignment saved](../images/ohl-server/ohl-server-assignments.png)

### When what they name gets another id

An assignment names a structure, a route or a part of a route by its id,
and so do a route's owner group, *built* and *protected*. On the main
branch (built, in active development, not approved yet):

| What is done | A role given | A deny; *built*, *protected* |
|---|---|---|
| **Renamed** by hand or in a table, or that undone or redone | goes along | goes along |
| Given another id by a **merge** or a **roll-back**, or **deleted and made again** under another id (neither says what became what) | does not go along: give it again | stays on the old id **and** comes on every new object it may be: one with the same data or at the same place, a route its alignments are on now |
| **Deleted** | stays on the id, giving nothing | stays on the id, hiding nothing; a denied part of a route hides the whole route |
| **Another object** gets the id: renamed onto it, made new, by a merge | ends | stays: it is on that object too |

An object that was there before never takes over another one's rights. A
deny may so be on one object too many after a merge: take it away here.
An undo neither gives an ended role back nor takes such a deny away.

Numbering pylons on after T4 is deleted, T5 ➡ T4, T6 ➡ T5 and so on
([one after the other](tables.md)): what is on each pylon goes along with
it, and a role that was left on T4 ends when the former T5 takes that id.
Each of these is in the audit as `rights.followed`. Rights on a branch
over routes keep the ids of the branch.

### Rights that name something gone

Above the list a line counts the rights you manage that name something main
does not have; a click opens what to do (built, in active development, not
approved yet). Under each such assignment is written what is missing and what
the right covers now:

![The Assignments page: in red "2 right(s) name something main does not have; 1 of them no longer hide or guard what they were set for", opened; under a role on tower T-102 and, in red, under a deny on tower T-101 that line L001 has no such object](../images/ohl-server/ohl-server-rights-gone.png)

| What is missing | What the right does now |
|---|---|
| The structure, the route or the other object of a deny | It hides **nothing** (red): what it was set for may be there under another id |
| An end of a denied part of a route, or both ends no longer on the route | The **whole route** is hidden |
| The object, the route or the part of a role | It gives nothing |
| A route with an owner group, *built* or *protected* | It guards nothing (red where *built* or *protected*) |
| The line, a branch or a library file | It covers nothing |

They come from rights whose object was deleted, or was renamed before the
rights followed a rename. **Look the list through once** on a network in use:
find each object under its new id, set the right on it, then **Remove…** the old
one. An object that only a branch has is listed too. Who may not see all of a
line reads *…or you may not see it*: the list does not tell which.

## What changes

Every rights change — an assignment given or removed, a membership, a
role's permissions, a user disabled — opens this window first. The
server works out, on a copy of the rights and without saving, **who
gains and who loses which permission on which scope**, counted ("1
user(s) gain 6 permission(s), 0 user(s) lose 0" for a designer given a
line), with notes (a change
that will be refused for your rights, a shipped role, nobody's rights
changing, who may from now on — or no longer — **approve a route's part of
every branch**). **Save** is enabled once it is shown; the server's rights
function decides again when it is saved. **Escape** or **Cancel**:
nothing changes.

![What changes, before saving](../images/ohl-server/ohl-server-what-changes.png)

The window is titled **Change the rights**:

| Control or line | What it does |
|---|---|
| *To DO WHAT.*, **(?) more**, **User guide ↗** | The change in words; what changes is worked out on a copy, nothing saved; **User guide ↗** opens this section. |
| The count in bold, the notes | Who gains and who loses, counted; the notes. A spinner until the server answered. |
| Per user: **+** each permission gained (green), **−** each lost (red), with its scope | Each user's gains and losses, in a box that scrolls. |
| **Save** | Saves the change; the server decides again by your rights. Greyed until the answer came (*What changes comes first*). In the audit. A user whose rights changed is let go and joins again. |
| **Cancel** (Escape, or the window's ✕) | Nothing changes. |

## See as user

What a user sees: the server's own filter, as both you and they may (an
admin learns nothing they may not see themselves): per line, whole or
not, and each kind's objects seen out of all, then the tree of each line
and the routes they see. **on the map** shows only the routes they see. Each look is in the audit.

![See as user: a route admin of one line sees that line](../images/ohl-server/ohl-server-see-as.png)

### Explain

Why the user picked above may or may not do something (as `ohl network
rights explain`): pick the permission and the target — the network, a
line, or an object of it: **Kind** (an object kind — structure,
section…; empty: the line whole) and **Id** — then **Explain**. The
answer names the assignments granting and denying it there (their
numbers, as on the Assignments page) and notes a user who is not active
or a permission that needs *see*. Only about what you may see yourself;
each question is in the audit.

![Explain: a viewer may not edit](../images/ohl-server/ohl-server-explain.png)

## Shared towers

Towers carrying two routes or more (phase 8), as the map marks them:
their line, their routes — a route whose results are out of date in red,
with why (a shared tower moved, a library updated…) — and, one at a
time, **who may edit** the tower (active users whose rights allow
editing it; shown to who manages rights on its line). **On the map**
centres the map on it. The first 5000 are listed; the count is always
whole.

**Twin towers**: pick a line and the distance **within** (the plan
distance, m: 0.5 m by default, the import's; 0.01–50 m), then
**Find twins**: its towers within that distance of another line's tower
of the same type — likely one tower in two models. They are **shown,
never merged** (twins stay as they are, decided 2026-11-25). Only
towers you may see on both lines are listed.

![Shared towers, who may edit one, and a line's twins](../images/ohl-server/ohl-server-shared.png)

## Lines

The lines you may see: their routes, structures, sections and routes out
of date; *(part)* when you see only part of one.

**Export one** (needs *export* on the whole line, as `ohl network
export`):

1. **Export…** beside the line, and choose where to keep the file.
2. The server writes it on its exports' thread (one snapshot of the
   database: a change landing meanwhile is not in it), then the app
   fetches it in pieces of 512 KB (progress shown; written as `….part`
   until whole). The file opens in OHL-Design alone: the library files
   it uses stand in it.

**Import one** (network admins, as `ohl network import`):

1. **Import a line…**, and pick a project file (`.ohl`).
2. Give its **code** (the new line's; ids another line has are renamed
   `CODE-id`), a **name** (default: the file's line's name) and the
   twin distance; **Import**.
3. The file goes to the server in pieces (progress shown) into a folder
   of the server's own, then is imported as one new line: its current
   state (its history stays in the file), its users joined with their
   roles on it, twin towers listed — never merged. The report is shown
   (ids renamed, twin towers, what stayed in the file).

The file's users join the network with an assignment on the new line;
the server lets go every connection whose rights changed — yours too
when you are one of them: the app joins again at once and stays on the
Lines page with the report. The import runs on the server's authority
(it needs the network's writer): other users wait for it (a few seconds
for a synthetic line of a hundred structures).

A file held for a connection on the server (an export to fetch, an
upload to import) is removed when it is fetched, imported or cancelled,
and when the connection ends. Both are in the audit.

| Before | After: the import's report |
|---|---|
| ![](../images/ohl-server/ohl-server-lines.png) | ![](../images/ohl-server/ohl-server-import.png) |

### The Import a line window

![The Import a line window: "exported.ohl sent to the server and imported as a new line.", its (?) more and User guide buttons, Code COPY1, Name "a copy", Twins within 0.5 m, and the buttons Import and Cancel](../images/ohl-server/ohl-server-import-form.png)

**Import a line…** (network admins), after a project file was picked,
opens it.

| Control | Unit | Default | Range | What it does — what changes |
|---|---|---|---|---|
| The sentence, **(?) more**, **User guide ↗** | | | | Which file goes to the server; its current state comes in (its history stays in the file), ids another line has are renamed `CODE-id`, twin towers are listed, never merged; **User guide ↗** opens this section. |
| **Code** | text | the file's name, upper case (letters, digits, `-`, `_`; 32 at most) | not empty, a code no line has | The new line's code. |
| **Name** | text | empty: the file's line's name | | The new line's name. |
| **Twins within** | m | 0.5 | 0–50 | How near (in plan) a tower of the new line must be to another line's tower of the same type to be listed as its twin — likely one tower in two models. A larger distance lists more pairs; none is merged. |
| **Import** | | | | Sends the file and imports it (progress at the bottom; the report on the Lines page). Greyed until a code is typed (*A code first*). In the audit. |
| **Cancel** (Escape, or the window's ✕) | | | | Nothing is sent. |

What is kept, and what can be lost: the import adds a **new** line —
no line already on the network is changed. The file's users join with
an assignment on the new line; **the connections whose rights changed
are let go** and join again (above).

## Libraries

The network's libraries (phase 9), as you may see them:

- **Kinds**: each kind locked or not, its maintainers, its releases; its
  files and their entries (version, the release it first came in, or
  *not released*; withdrawn entries greyed). **Uses** beside an entry:
  where it is used (the use index: line, branch, object, its routes),
  only what you may see.
- **Requests**: yours and those of the libraries you maintain; their
  state, who asked, why, who decided and their note.
- **Which lines pin which release**: each line's pin per kind against
  the latest release (*n behind*), withdrawn entries it still uses;
  built lines stay pinned. Under a line, its **routes pinned to releases
  of their own**, those pinned alike on one row (*4 routes*, their names
  on hover); **Library pins…** opens
  [that route's](#the-library-pins-of-a-route-window) (built 2026-12-27,
  in active development, not approved yet; a server of admin messages 8).
  **Entries missing** in red: the routes are pinned to that release, but
  the line lacks its entries
  ([what to do](#a-route-whose-entries-are-missing)).

A maintainer of a kind (and a network admin) changes it — every change
in a window first, decided by the server (maintainers of the kind; a
grant by a maintainer who did not ask) and kept in the audit:

1. **Grant…** / **Refuse…** a request; a refusal **says why** (its
   requester is shown it).
2. **Release…**: the kind's head frozen under a tag; no line changes
   until its pins are updated.
3. **Withdraw…** / **Restore…** an entry: kept for who uses it, no new
   use.
4. **Lock…** / **Unlock…** a kind (unlocking: network admins).

**Update library pins…** beside a line shows **a proposal first**: per
kind from which release to which, the files and entries that change,
those the line uses, the routes that go out of date, the line's own
files kept, and whether you may carry it out. **Update the pins**
then moves them as one logged command of the line.

![Libraries: kinds, requests, which lines pin which release](../images/ohl-server/ohl-server-libraries.png)

| A refusal says why | Update library pins: the proposal |
|---|---|
| ![](../images/ohl-server/ohl-server-refuse.png) | ![](../images/ohl-server/ohl-server-pins.png) |

### The Library change window

Every library change of the list above opens it (the left picture:
**Refuse…**), titled by what it does — *To grant …*, *To refuse …*,
*To release …*, *To withdraw …*, *To restore …*, *To lock / unlock …*.

| Control | Shown for | Default | What it does |
|---|---|---|---|
| The sentence, **(?) more**, **User guide ↗** | every change | | What changes; the server decides (maintainers of the kind; a grant by a maintainer who did not ask) and keeps it in the audit. **User guide ↗** opens this section. |
| **Why** | Refuse | empty | Required: its requester is shown it. |
| **Tag** and **Notes** | Release | empty | The release's name (`R2`, `2026-12…`; required) and what changed. |
| **Note** | Grant, Withdraw, Lock / Unlock | empty | Kept in the audit (optional). |
| **Grant**, **Refuse**, **Release**, **Withdraw**, **Restore**, **Lock** or **Unlock** | | | Carries it out. Greyed while what is required is empty (*Fill in what is asked*). |
| **Cancel** (Escape, or the window's ✕) | | | Nothing changes. |

What changes for the lines: a **release** changes no line until its pins
are updated; a **withdrawn** entry stays for the lines that use it, with
no new use; a **locked** kind takes no change until unlocked.

### The Update library pins window

**Update library pins…** beside a line opens it (the right picture).

| Control or line | What it does |
|---|---|
| *Line L's library files moved to the latest releases.*, **(?) more**, **User guide ↗** | A proposal first, nothing saved; **User guide ↗** opens this section. |
| The proposal (a box that scrolls) | Per kind from which release to which, the files and entries that change, those the line uses, the routes that go out of date, the line's own files kept. *Nothing to update.* when the pins are the latest. *You may not: WHY* in red when your rights do not allow it. Files and entries hidden from you are not named. *Not worked out: WHY* in red when the server refuses to tell it (the line is not there, or you may not see it): close the window and open it again to ask again. |
| **Update the pins** | Moves them as **one logged command of the line**; the routes using what changed are **marked out of date** (their results must be computed again). One that changes no entry the line uses (only wires and span-point objects nothing of the line takes) goes in place: what the line draws and its results are kept (built 2026-12-11, in active development). Greyed when there is nothing to update or it is not yours (*Nothing to update, or not yours to update*). |
| **Cancel** (Escape, or the window's ✕) | Nothing changes. |

### The Library pins of a route window

*Built 2026-12-27, in active development, not approved yet
([decisions](../development/decisions.md#2026-12-27-a-routes-library-pins-in-ohl-server));
needs a server of admin messages 8.* A route takes its wires, structure
types and insulator assemblies from its line's library, unless it is
pinned to a release of its own
([library sets per route](library-editors.md#library-sets-per-route)).
**Library pins…** opens the window: on the [Routes](#routes) page for the
route picked, on this page beside a route already pinned apart.

1. Choose a release for a kind. What it changes is worked out at once,
   nothing saved.
2. Read what changes, above all the routes whose results go out of date.
3. **Update the pins**.

![Library pins of a route: another release of the wires, and what it changes](../images/ohl-server/ohl-server-route-pins.png)

| Control or line | Default | What it does |
|---|---|---|
| *The library releases route R of line L takes its …*, **(?) more**, **User guide ↗** | | **User guide ↗** opens this section. |
| *The route is built.* | shown on a built route | Its pins move only by who may review the route whole. |
| **Wires**, **Structure types**, **Insulator assemblies** | what the route has now | *The line's (R1)*: whatever the line has, now and each time its pins are updated. A release: that one, for this route alone, until chosen otherwise; *(the latest)* marks the newest. The release the line has now is *the line's*. The kinds you may not see are not shown; the other kinds (weather, load cases, rules, …) are the line's for every route. |
| What changes (a box that scrolls) | *As it is now…* | Per kind from which release to which; the entries that change; of them, those **used on the route**; the routes whose results go **out of date**. *Not possible: WHY* when the route uses an entry the release lacks. |
| *N element(s) stand on other routes too* | shown when there are any | A section or jumper on a tower of several routes loads that tower, so the other routes' results change with it. Each is computed with every route's version, the worse result kept ([theory](../theory/route-parameters.md#library-sets-per-route)). At most 500 are named; routes you may not see are left out. |
| *You may not: WHY* | | In red: it needs the right to change the line's library files, and on a built route to review it. A route's admin without that right sees the window and what a change would do, and asks who has it. |
| **Update the pins** | | Carries it out as one logged command of the line; in the audit with who, which route and which releases. Not undone by Undo: choose the release before again. Greyed while nothing chosen changes anything, a kind is *not possible*, or it is not yours to change. |
| **Cancel** (Escape, or the window's ✕) | | Nothing changes. |

#### A route whose entries are missing

*Built 2026-12-31, in active development, not approved yet; needs a server
of admin messages 9.* The window can say in red: *NOT CHECKED: route R is
pinned to P1, but its entries are missing (wires)*. The route is then read
with the line's own wires (or structure types, or insulator assemblies) of
the same name, not with those of its release: another wire can hang lower,
another type can carry less than what is shown. This happens to a route
whose entries were deleted with a revert, a roll-back or a merge by a
version before 2026-12-31, and when a line's library file was changed by
itself so that it differs from the release now.

**Put the entries back** (shown only then) takes them from the release
again, for **every** route of the line that lacks some, in one step. The
pins stay as they are. The routes whose results change are marked out of
date: check them again. It needs the right to change the line's library
files, like any other change of the pins; without it nothing changes and
the server says why.

A route pinned to a release whose entries are the same as the line's is
never listed: nothing is missing there. In OHL-Design such a route is
NOT CHECKED too, in *Working on…*, on the Routes table and in the results
of every check that covers it; since 2027-01-01 also in those of the
Electric field, the Magnetic field and the Line parameters window, which
take the wires of every route. In a result with other red notes it stands
under the red heading *Not checked*, with its number: a click opens it.

On an older server **Library pins…** is greyed and says that the server
must be updated, and no route is listed under its line. On the command
line `ohl network library update-pins --route ROUTE` moves a route's
pins.

## Plugins

*Built 2026-12-08, in active development, not approved yet
([decisions](../development/decisions.md#2026-12-08-decided-and-built-the-plugin-set-o17));
needs a server of admin messages 4.* A line's **plugin set**: the
plugins a user needs, at the version and build given, to join the line
([The plugin set](server.md#the-plugin-set)). A join with a plugin
missing, of another version or of another build is refused, the message
listing each plugin and what to do. Whoever manages the line's rights
(a network admin, the line's admin) sees and changes it here; the
command line's `ohl network plugins` does the same.

1. Pick the **Line**. Its set is shown and refreshed every 10 seconds.
2. **The set**: each plugin required, its **Version** (*not set yet*, in
   red: nobody matches it until it is set), its **Content hash** (the
   first 12 digits; all of them on hover) and what in the line **names**
   it (a library file `kind/name`, a setting). **Remove** no longer
   requires it (an edit naming it is then refused until it is added
   again). In red under the table: plugins the line names that the set
   lacks.
3. **Propose from the line** adds each plugin the line names that the
   set lacks, its version not set yet.
4. **Require a plugin**: its **Name**, **Version** and **Hash** (64
   hexadecimal digits: `ohl plugin hash FOLDER` prints them for an
   installed plugin), then **Require** (in place of what was required of
   it).
5. **Connected**: who is connected to the line now, and who is
   **read-only** because their plugins no longer match.
6. **Refused**: the joins refused for plugins since the server started
   (the newest 100), with what did not match. **Require theirs** takes
   that user's version and hash of the plugin into the set — the others
   then have to match it.

After every change the server checks everyone connected to the line
again: a user who no longer matches is made **read-only, never
disconnected** (their edits not yet confirmed stay in their copy) until
they install or allow the plugins and report them again; they write
again once they match. Every change is in the [audit](#audit) (action
`plugin_set`, target `line:CODE`, what changed in words), and so is
every join refused for plugins (`refused`). This app's own sign-in is
never refused for plugins, and a route admin whose plugins do not match
joins the line in OHL-Design read-only, so the set can always be
changed.

![The Plugins page of line L001: the set with code-example 2.0.0 (named by nothing: added by an admin), its Remove button, Propose from the line, the Require a plugin fields, Connected with bob read-only, and Refused with vic's join (code-example 1.2.0 required; yours: 1.1.0) and its Require theirs button](../images/ohl-server/ohl-server-plugins.png)

## Audit

The network's append-only audit (network admins): every rights change,
refusal, invitation, disconnection, backup, export, import, library
change, setting and "see as", **newest first**, 200 rows a page.

1. Filter by **Who** (the user, exactly), **What** (the action's start:
   `admin.`, `library.`, `refused`, `see_as`…), **Scope** (text in the
   target: `line L001`, `user:bob`, `cables`), **Text** (in the detail)
   and **From** / **Until** (UTC, `YYYY-MM-DD` or `YYYY-MM-DD HH:MM`; a
   day alone until its end); **Apply** (or Enter). **Branch**
   (`MODEL/BRANCH`, a server of admin messages 5) keeps one branch over
   routes: what was done on it and refused on it, and the rights given
   and taken back on it — the Branches page's **Its audit** fills it in.
2. **Older** / **Newer** page through it.
3. **Export to CSV…** writes every row of the filter to a file of this
   computer (in pages of 1000; a field starting `=`, `+`, `-` or `@` is
   kept as text for spreadsheets).

Reading the audit changes nothing and is not itself audited.

![The audit, newest first](../images/ohl-server/ohl-server-audit.png)

## Not built yet

On the Routes and Branches pages: what each change of a route's history
did (OHL-Design shows it), approving and merging a branch, a right on
several routes of a branch in one step, and bringing an export back.

Nothing of stages A–F is left out; the open questions on what was
built are in ROADMAP O17. Later: the map's background from tiles (one
image of the view today), the import off the authority (it needs the
writer).
