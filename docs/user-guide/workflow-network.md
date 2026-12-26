# Working on a network

Several people on one line, or on the lines of a whole network, step by
step. There are two ways: **one OHL-Design hosts its project** for a few
others (no server to install), or **a network's server** holds every
line, its libraries and its rights, with OHL-Server to run it. Each step
names the window and links its section of the reference, where every
control is explained. The words are those of the [Glossary](glossary.md).
Server mode is pre-alpha: built, in active development (not approved
yet).

## A. One project, hosted by OHL-Design

1. **Host it**: File › Host this project… ([The Host this project window](server.md#the-host-this-project-window))
   — the port, what users the project does not know may do, the web
   client. The window gives the **invitation** to send
   ([Invitations](server.md#invitations)).
2. **Join it**, on the other computers: File › Connect to…
   ([The Connect to… window](connect.md#the-connect-to-window)), the
   invitation pasted. The project is copied to the folder of joined
   projects ([A joined copy kept before it is replaced](server.md#a-joined-copy-kept-before-it-is-replaced)).
3. **Work together** ([Working together](server.md#working-together)):
   every edit goes through the host and reaches the others at once; who
   is connected: View › [People](server.md#the-people-page); who may do
   what: View › [Roles](server.md#the-roles-page).
4. **Stop**: closing, opening another file or quitting on the host asks
   first and names who is connected ([The Stop hosting window](server.md#the-stop-hosting-window)).
   Every edit the host confirmed is in its project file.

![The Host this project window: the port (UDP) 4433, users the project does not know joining as viewers, the web client unticked, the connection limits and Start hosting](../images/user-guide/host-this-project.png)

## B. A network's server

### For the administrator

1. **Deploy the server**: [Deploying a network's server](server-deployment.md)
   (Docker Compose, the organisation's sign-in, backups).
2. **Run it with OHL-Server**: [Starting it](ohl-server.md#starting-it)
   — [Host mode](ohl-server.md#host-mode) on this computer, or
   [Connect mode](ohl-server.md#connect-mode) to a server elsewhere.
3. **People and rights**: [Users and groups](ohl-server.md#users-and-groups),
   [The Invite a user window](ohl-server.md#the-invite-a-user-window),
   [Roles](ohl-server.md#roles), [Assignments](ohl-server.md#assignments);
   what a change of rights does, before it is made: [What changes](ohl-server.md#what-changes).
4. **Lines and libraries**: [The Import a line window](ohl-server.md#the-import-a-line-window),
   [Libraries](ohl-server.md#libraries) and their pins.
5. **Keeping watch**: [Sessions](ohl-server.md#sessions), [Log](ohl-server.md#log),
   [Audit](ohl-server.md#audit), [Backups](ohl-server.md#backups).
   Without the window: [A network on the command line](network-commands.md).

### For a designer in OHL-Design

1. **Connect**: File › Connect to… ([The Connect to… window](connect.md#the-connect-to-window)),
   with the invitation or [your organisation's sign-in](sign-in.md).
2. **Pick a working set** on one line of the network — whole routes, a
   station range, structure to structure or an area — see what it holds
   (**Show**) and open it: [The Pick a working set window](working-set.md#the-pick-a-working-set-window).
3. **Work in it**: File › Working set… ([The Working set window](working-set.md#the-working-set-window))
   to add a route or save the working set under a name. A check run here
   reads what the file holds and says **NOT ALL CHECKED** for what it
   could not reach (other lines' wires, a shared tower's other sections);
   the network's server runs those checks with the neighbours pulled in
   ([Checks on a working set](working-set.md#checks-on-a-working-set),
   [theory](../theory/scoped-checks.md)).
4. **Propose the change**: a branch over the working set, reviewed and
   merged ([A branch over your working set](working-set.md#a-branch-over-your-working-set),
   [project lines on a server](project-lines.md#on-a-server)).
5. **Without the network** for a while: [The Offline working set window](offline-working-set.md#the-offline-working-set-window)
   writes a file with its neighbours to take along; back on the network,
   [The Import bundle window](offline-working-set.md#the-import-bundle-window)
   brings the work in.

![The Pick a working set window: the saved working sets, a new working set by station range of a route, the answer with the structures and sections it holds and their context, its name, and the map with the stretch picked](../images/user-guide/pick-a-working-set.png)
