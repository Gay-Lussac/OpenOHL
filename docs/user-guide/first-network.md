# A network from nothing to the first merge

*Written 2026-12-25; built, in active development (not approved yet).*

How several people come to work on the same lines: one of them sets up a
**network** (a database and its server), brings a project in, invites the
others, and the first change goes the whole way — made by a designer,
approved by a checker, merged into main. Two programs are used:
[OHL-Server](ohl-server.md) by the admin, OHL-Design by the others. For one
person, or a few on one project file, none of this is needed
([server mode](server.md)).

To try it without a project of your own, make an invented country:
`ohl synth country --out country.ohl --pylons 60 --lidar-density 0`.

## The database

A network is kept in a PostgreSQL database with PostGIS (PostgreSQL 17 and
PostGIS 3). Once they are installed, PostgreSQL's administrator makes an empty
database in `psql`, with a password of your own:

```sql
CREATE ROLE ohl LOGIN PASSWORD 'your-password';
CREATE DATABASE network OWNER ohl;
\connect network
CREATE EXTENSION postgis;
```

The role `ohl` is no administrator of PostgreSQL and needs nothing more.
Write the password into a file only you can read (`chmod 600`): it is named in
the next step. OHL-Server has the same lines to copy under **How to make the
database**.

## The server and its first admin

1. Start OHL-Server. On the left, **Host a network**:
   - **Database**: `host=127.0.0.1 dbname=network user=ohl`;
   - **Password file**: the file with the password;
   - **Admin**: your user name on the network;
   - **Address in the invitations**: the name or address the others reach
     this computer at. It is part of every invitation: take one that stays
     the same.
2. **Look at the database** says that it is empty and ticks **First network
   admin**: you become it.
3. **Host**. A new network is made in the database and the app signs in to it.

![Host a network with an empty database looked at: a new network is made in it at the start, no network admin yet, First network admin ticked](../images/ohl-server/ohl-server-first-host.png)

The server runs as long as the app does. For a server that is always there,
see [Deploying a network's server](server-deployment.md); OHL-Server then
connects to it, and everything below is the same.

## Getting started

The **Overview** of a new network lists what is still missing, the next step
with a button to its page. It goes away once all of it is done.

![The Overview of an empty network: Getting started with its four steps, Open Lines beside the first](../images/ohl-server/ohl-server-getting-started.png)

1. **Bring in a project** (Lines › **Import a line…**): a project file of
   OHL-Design. Its users come along with their roles on it: the report names
   them.
2. **Invite the people who work on it** (Users and groups › **Invite a
   user…**). Each invitation is personal and shown once: copy it and pass it
   on by a safe way.
3. **Say what each may do** (Assignments): who, a role — its permissions are
   shown under it —, and where. Without an assignment a user sees nothing. For
   the walk below: a **designer** and a **checker** on the line.
4. **Make the first backup** (Operations › Backups › **Back up now**), then
   its **Restore drill**. Copy the backups to another computer as well.

To have changes approved before they reach main, protect the route: **Routes**
› the route's settings › **Protected**. A route that is built needs an approval
too.

## The designer's first change

In OHL-Design:

1. **File › Connect to…** ([its window](connect.md#the-connect-to-window)):
   paste the invitation, give the user name; it says that it is a network.
   Press **Connect**, then pick the routes to work on
   ([working sets](working-set.md)).
2. **Versions › Offline copy › Export working set for offline work…**: choose
   a file and press **Export**.
3. Leave the network, open the file, work on it as on any project, and
   **commit** (Versions › Commit…).
4. Join the network again, then **Versions › Offline copy › Bring offline work
   back…**: choose the file and press **Bring back**. The change is now on a
   branch of its own; main is as it was.

   ![Step 4 after bringing the file back: one new branch over the route, with Show on the Routes page](../images/user-guide/offline-working-set-branches.png)

5. **Show on the Routes page**, then **Members and rights…** › **Submit for
   review**.

An edit made directly while joined goes to main at once, for who may edit
there; a built or protected route changes on main only through its route admin
or an approved merge.

## The approval and the merge

1. The **checker** joins the network in OHL-Design the same way and opens
   **Versions › Revisions, tags and reviews**, page **Routes**: the branch,
   **What this branch changes…**, then **Members and rights…** › **Approve** (or
   **Reject**, with a comment). Nobody approves a branch they made.
2. The **designer** presses **Merge all at once…** on the same page, reads what
   changes on main, and **Merge**.

The admin sees all of it in OHL-Server: the branch on **Branches**, the merge in
the route's history on **Routes**, each step in the **Audit**.

## When something does not work

| What it says | What to do |
|---|---|
| The database, its role, the password or PostGIS is named as missing or wrong | [The database](#the-database): the message says which of its lines is missing. |
| *the network has no admin yet* | Tick **First network admin** and press **Host** again. |
| The invitation's window says that it works on this computer only | The server listens on `127.0.0.1`: host with **Listen on** `0.0.0.0:4433`. |
| The others do not reach the server | UDP port 4433 must be open on the server's computer and on the way to it. |
| An invitation no longer works | It expired, or it was made again since: Users and groups › **Reissue invitation…**. |
| A user joins and sees nothing | They have no assignment: [step 3](#getting-started). |
| *uncommitted changes on main* when bringing a file back | Open the file, commit, bring it back. |
