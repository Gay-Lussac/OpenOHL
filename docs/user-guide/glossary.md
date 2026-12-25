# Glossary

One object, one name: in both applications, on the command line, in the
files and in this manual. Each entry gives the term, what it means, the
names it replaces (older texts, other programs), the German term for the
Swiss users, and the key the files use where it differs from the term.
The file keys stay as they are, so files of every version are read.

The German terms come from common usage, not from a standard's text;
those marked *(to confirm)* are still to be checked. The terms follow the
usual international vocabulary of overhead lines where one exists (per
common IEC usage, to confirm); no clause of a standard is cited here.

Agreed on 2026-10-21 ([decision
log](../development/decisions.md#2026-10-21)). Pre-alpha: the terms are
in use, in active development (not approved yet).

## Structures

![A structure seen along the line: attachment points on the crossarms, a
string from each to a wire point with its set, and the earth wire's wire
point at the peak](../images/glossary/structure-parts.svg)

**Structure** — a support of the line at one place: a lattice tower, a
pole or a portal, with the points its strings hang from, its strings and
its wire points. A **suspension structure** carries the wire through; a
**tension structure** ends sections.
*Replaces:* pylon, tower, mast, support. *German:* Mast (Tragmast,
Abspannmast). *Kinds:* **lattice tower** (Gittermast), **pole**
(Stangenmast, to confirm); in files `kind = "lattice"` / `"pole"`.

**Structure type** — a structure described once in a `.ohls` file, used by
any number of structures of the line, each placed, turned and extended on
its own. *Replaces:* pylon type. *German:* Masttyp.

**Structure template** — a parametric face in a `.ohlpt` file from which a
structure type of detail level 1 is built (suspension or tension), its
dimensions given as parameters. *Replaces:* pylon template. *German:*
Mastvorlage (to confirm). *In files:* the format id `ohl-structure-template` and the folders
`libraries/structure-templates/`, `Structure templates` (beside a line) and
`StructureTemplates/` (beside a structure file); the names before 2026-10-21
(`ohl-pylon-template`, `pylon-templates/`, `Pylon templates`,
`PylonTemplates/`) still read.

**Attachment point** — where strings hang on a structure, linked to a
**joint** of the structure (its type's), optionally at an **offset** from
it: a rigid link whose moment the structure analysis applies at the
joint. Several attachment points may share a joint. A point the
structure no longer has a joint for is **unlinked**: it keeps its place,
and until it is linked again the structure is checked without the loads of
the strings hanging from it, **NOT ON THE SAFE SIDE**, which the results
say. When a
structure is replaced by another type, its attachment points are matched
to the new joints: exactly (a joint at the same position), else the
nearest attach joint is offered with the distance left as the offset;
the user chooses per point. Editable in both applications.
*Replaces:* structure point (retired, 2026-10-21; read as "attachment
point" in older texts). *German:* Aufhängepunkt (to confirm). *In files:*
`points` (line file: `joint`, `offset`, `unlinked`), `[[point]]` (`.ohls`:
`node`, or its own `point`; `offset`; files written before may give
`member` and `at`: read as a joint inserted on that member).
A point cannot be put on a member: it needs a joint (2026-10-21). When
a linked point is moved (dragged, typed, put by a command) it stays on
its joint and its offset follows; a joint moved takes its points along.
In both applications the **Attachment points** table gives each one's
joint, offset and the offset's length; the **Link tool** links a point
to a joint where it is (OHL-Design: Edit › Tools › Structures › [Link attachment
point](tools-structures.md#link-attachment-point); OHL-Structure: the [Link tool](structure-tools.md#link), Edit › Tools › Link); a point's menu unlinks it;
an unlinked point is drawn red in OHL-Design.
*Built (engine, command line and both applications, 2026-10-21; in
active development, not approved yet).*

**Joint** — a node of the structure's model (OHL-Structure). A joint has
a **kind**, or none: **attach** (strings hang here, through the
attachment points linked to it) or **support** (where the structure
stands on its foundation; its fixity is the joint's support). A joint
carrying attachment points is an attach joint, a supported one a support
joint, unless its kind is given. A joint can be **inserted on a member**
(OHL-Structure): the member is split there into two continuous pieces (a
rigid connection, not a hinge; each buckling over the whole member); a
file written before with a point along a member is read so. A stick
figure's point is its own joint. Set in OHL-Structure's Joints table (*auto*, *attach*,
*support*); attach joints are ringed in orange in the 3D views, support
joints marked green. Only attach joints are offered when a new string's
point is added to a structure with a type, and only attach joints are
ringed and take a link in the Link tool (2026-10-21; another joint says
"not an attach joint: set its kind to attach in OHL-Structure"). *German:* Knoten (to confirm). *In
files:* `[[node]]`, its `kind` (`.ohls` version 6). *Built (engine and
both applications, 2026-10-21; in active development, not approved
yet).*

**Rigid link** — the straight, rigid connection from a joint to an
attachment point at an offset: the string's force at the point reaches
the joint as the same force plus the moment r × F (applied where a frame
member meets the joint; where only trusses meet it the moment is left
out, with a note). Drawn as a magenta rod in both applications' 3D views
and OHL-Design's structure screen, on its own layer (OHL-Design: View ›
Layers › Rigid links; OHL-Structure: View › Display options › Rigid links), none at zero
offset; a click on it selects its attachment point, which shows the
joint, the offset vector, its length and its moment per load case where
computed. *Replaces:* eccentricity (of an attachment). *German:* starre
Verbindung (to confirm). *In files:* the attachment point's `offset`.
*Built (2026-10-21; in active development, not approved yet).*

![Left: a structure's joints, an attach joint at the crossarm's tip and
support joints at its feet; right, enlarged: an attachment point at an
offset e from its attach joint, joined to it by a rigid link, the
string's force F at the point and the moment M = F · e at the
joint](../images/glossary/rigid-link.svg)

**Body** — the structure type's lattice or shaft above its feet (its
joints and members, or its `[[body]]` polylines). *German:* Mastschaft
(to confirm).

**Extension** — a piece added under a structure type's body to raise it;
a structure names one. **Leg extension** — one leg made longer, alone.
**Height adjustment** — how far a structure's feet stand above the ground
at its position (may be negative).
*Replaces:* height extension, extension body, body extension. *German:*
Mastverlängerung, Eckstielverlängerung, Höhenanpassung (all to confirm).
*In files:* `[[extension]]` (`.ohls`), `extension`, `height_adjust` (line
file).

**Detail level** — how much of a structure its file describes: **level 1**,
a stick figure; **level 2**, sticks of the structure (joints and members
without cross-sections); **level 3**, the full design (every member with
its cross-section, the joints supported). *Replaces:* level of detail (for
structures; the views' *level of detail*, how finely they draw by distance,
is another thing). *German:*
Detaillierungsstufe (to confirm). *In files:* `detail`.

**Cross-section** — the shape and size of a member (an angle, a tube…),
from the **cross-section library** (`.ohlsec`). *Replaces:* section and
member section, Section library. *German:* Querschnitt, Profil. *In
files:* `[[section]]`, `section` (unchanged).

![Left: a structure type's body on an extension, one leg extension and the
height adjustment of its feet; right: detail levels 1, 2 and
3](../images/glossary/extensions.svg)

## Strings

![Four ways single strings combine: one string; two strings to one wire
point; a string below two strings; two tension strings hanging from a
string's wire point](../images/glossary/string-combinations.svg)

**String** — one straight insulating member from its **top** (an
attachment point, or another string's wire point) to its **wire point**, by its
length and direction. It is a **suspension string** (the wire runs
through its wire point) or a **tension string** (the wire ends there).
Its weight, wind area and stiffness are its own or those of its
**insulator assembly**.
*Replaces:* insulator (for a placed string), insulator string, insulator
chain. *German:* Isolatorkette (Tragkette, Abspannkette).

Strings combine; the combination is not a type of its own:

- **two strings to one wire point** (they share the wire point);
- **a string hanging from another string's wire point** (or from the wire
  point two strings share);
- **two tension strings from a string's wire point**, each ending a
  section;
- **two sections sharing one assembly**.

Combinations other programs name separately (I-, V-, V + I strings,
TAKs) need no type of their own here: they are strings combined as shown.

**Insulator assembly** — a library entry (`.ohli`) with a string's length,
weight, wind area, stiffness and the optional limits, from its data sheet;
a string names it by its id. An assembly of two strings to one wire point
gives the distance of their tops from the middle (`half_width`).
They are listed in Project › Structures › **Insulator assemblies table**
([The Insulator assemblies table](tables.md#the-insulator-assemblies-table)) and
edited in Project › Structures › **Insulator assemblies library**
([The Insulator assemblies library](library-editors.md#the-insulator-assemblies-library)).
*Replaces:* insulator (for a library entry), assembly; the windows' old names *String library table* and *Insulators library* (until 2026-12-09). *German:*
Isolatorkettentyp (to confirm). *In files:* the string's `insulator`;
in `.ohli`, `legs = 2` with `half_width` (version 3; `kind = "v_string"`
of older files still read).

## Wires and their points

**Wire point** — the bottom of one or more strings, where a wire is
clamped; placed by its strings, or fixed to the structure where no string
reaches it (an earth wire's peak). *Replaces:* clamp (as a point),
conductor position. *German:* Seilbefestigungspunkt (to confirm). *In
files:* `wires` (line file), `[[wire]]` (`.ohls`), a string's `wire`.

**Set** — the number of a wire point, unique on its structure: the place
a wire is connected to. Sections and jumpers end at a structure and a
set. A wire point without a set only joins strings. *Replaces:* slot (in
structure templates). *German:* Phasenplatz (to confirm). *In files:*
`set`; in a structure template (`.ohlpt`), the key `slot`.

**Wire** — any wire strung in a section: a **conductor** (it carries a
phase) or an **earth wire** (earthed, no phase; an **OPGW** is an earth
wire with optical fibres). A conductor may be a **bundle** of
**subconductors**.
*Replaces:* shield wire, ground wire. *German:* Seil; Leiterseil, Erdseil,
LWL-Erdseil; Bündelleiter, Teilleiter.

**Wire type** — a library entry of the **wire library** (`.ohlw`): its
stranding, diameter, mass, modulus, expansion and the data sheet's values.
*Replaces:* cable, cable file. *German:* Seiltyp. *In files:* `cable`
(sections, jumpers), the folder `cables/`; on the command line `--wire-type` (`--cable` still read).

**Wire condition** — the state the wire is solved in: initial, after
creep, after load (or the larger sag of the two). Not a case.
*Replaces:* condition, cable condition. *German:* Seilzustand. *In files:*
`calculation`.

## Sections, spans and jumpers

![A section seen from the side: a wire from a tension structure over
suspension structures to the next tension structure; a jumper around the
last one](../images/glossary/section.svg)

**Section** — a tension section: a wire strung between two tension
structures over one or more spans, with its own wire type, stringing and
phase. *Replaces:* wire section, strain section. *German:*
Abspannabschnitt.

**Span** — the wire between two consecutive structures of a section.
*German:* Spannfeld. **Ruling span** — the one span that stands for all
the spans of a section in the ruling-span method. *German:*
Mittelspannweite (to confirm).

**Jumper** — a wire joining two wire points with sets, usually the ends
of two sections at a tension structure, or ending on a span (**tap**).
A **jumper support** is a clamp on the jumper held up by strings.
*German:* Stromschlaufe, Abzweig, Schlaufenstütze (all to confirm).

![A span with span points: one holds a marker ball, one a spacer's end,
one the clamp of a tap](../images/glossary/span-objects.svg)

**Span point** — a labelled point on a span. **Span object** — what a
span point holds: a **body** (a **marker ball**, a light, a weight: its
weight, wind and ice) or a **clamp** (a hinge for a tap or a spacer's
end). *Replaces:* line object, point load, warning marker. *German:*
Feldpunkt, Feldobjekt (to confirm), Flugwarnkugel. *In files:*
`span_points`, `object`, `kind = "body"` / `"clamp"`.

**Post insulator** — an insulator standing on a point of the structure
(its base, earthed) and holding a wire point at its top as a cantilever,
rigidly: a station post upright, a line post level. Its load goes to its
base with the moment of its height; a jumper leaves its clamp at a fixed
exit angle; its ratings (cantilever load, compression, tension) are
checked in the string check. A **braced line post** stands on a hinged
base and is held by a brace string at its top: it only pushes or pulls.
See [Post insulators](../theory/post-insulators.md). *German:*
Stützisolator (to confirm). *In files:* `"post": true` on a string
(braced: `"hinged": true`); library `kind = "post"`.

**Tap clamp** — the clamp a jumper starts from: on a span point, or on a
point of another jumper. **Spacer clamp** — the clamp an interphase
spacer's end is held by: on a span point only. On a bundle there is one
on each subconductor (the tick **per subconductor**: its weight, ice and
wind counted on each). See [Objects on the
wires](../theory/line-objects.md#tap-clamp-or-spacer-clamp). *German:*
Abzweigklemme, Abstandhalterklemme (to confirm). *In files:*
`"clamp_for": "tap"` / `"spacer"`, `"per_subconductor": true`; library
`kind = "tap_clamp"` / `"spacer_clamp"`.

**Spacer** — an interphase spacer: an insulator from a span point of one
section to a span point of another in the same span. *German:*
Phasenabstandhalter.

## Electrical

![A structure with two systems of three phases and an earth wire; each
colour a conductor path](../images/glossary/systems.svg)

**System** — an electrical system: its kind (AC or DC), voltage,
frequency and phases. *German:* Strang / System (to confirm). *In
files:* `systems`, a section's `system`.

**Phase** — one phase of a system (for DC, a pole). *German:* Phase (DC:
Pol). *In files:* `phase_label`.

**Conductor path** — sections joined end to end by jumpers or a shared
wire point, with its starts (where power flows in) and ends. It carries
one phase of one system. *Replaces:* circuit (one row of the former
*Electrical circuits* table). *German:* Leiterzug (to confirm). *In
files:* `circuit_starts`.

**Circuit** — the conductors that form one circuit (e.g. *North*: its
L1, L2 and L3), an object of the line the user defines: id, name,
optionally its system, a description; its members are conductor paths.
Circuits follow the physical connections: a conductor path is in one
circuit, a circuit holds one conductor path per phase, and two circuits
are never merged — they become one only when connected (a jumper, a wire
strung through), the jumper's window asking which name stays. Checks and
safety volumes take them together ("per circuit", "circuit to circuit").
Decided 2026-10-21. *German:* Strang (to confirm). *In files:*
`circuits`, a section's `circuit_name` (its circuit's name),
`--circuits ID|NAME`.

![A circuit North of two phases in a system; its L1 is two sections
joined by a jumper, one conductor path; a branch of phase L1 not
connected is a circuit of its own](../images/glossary/circuits.svg)

**Shielding wire** — a wire that keeps lightning off the phases: in the
lightning shielding check, every earthed wire (a section without a
system) unless a rule names wire types. *Replaces:* shield wire, ground
wire, overhead ground wire, sky wire (the earth wire is the usual one).
*German:* Erdseil (as shielding: Blitzschutzseil, to confirm). *In
files:* a lightning rule's `shields`.

**Shielding angle** — the angle from the vertical through a shielding
wire to the line to a phase; a lightning rule's limit for it, **outer**
(away from another shielding wire) and **inner** (between two).
*Replaces:* protective angle, shield angle. *German:* Schutzwinkel. *In
files:* `outer_angle`, `inner_angle`.

**Striking distance** — the distance from which a lightning stroke's
leader jumps to an object, growing with the stroke's current; the
radius of the **rolling sphere** (the electrogeometric model's sphere
rolled over the shielding wires and the ground). *Replaces:* strike
distance, lightning strike distance. *German:* Einschlagdistanz
(Blitzkugelradius, to confirm). *In files:* `striking_distance`,
`stroke_current`.

## The line and its route

![A route in plan: two alignments through alignment points meeting at a
junction; structures on them (tied to a point, within 5 m of a free
point, or reached along an alignment by a span) and a crossing line's
structures beside one, not on it](../images/glossary/route-plan.svg)

**Line** — the overhead line being designed. *German:* Leitung.

**Project line** — one design of the line in a project: the main line, a
**stage** of the project, or an alternative ([Project lines and
stages](project-lines.md)). *Replaces:* branch (the command line keeps
`ohl project branch`). *German:* Leitungsvariante (to confirm).

**Stage** — a part of a project done in turn (*stage 1*, *stage 2*),
usually one project line each. *Replaces:* phase (of a project).
*German:* Etappe (to confirm).

**Route** — a path of the line made of alignments. *German:* Trasse (to
confirm).

**Alignment** — a polyline through alignment points along which the
structures are stationed. A structure is **on** an alignment when it is
tied to one of its points, stands within 5 m of a point no structure is
tied to, or stands on it between two points and a span of the line runs
along it to a structure already on it; a crossing line's structure beside
it is not on it (see [The line file](line-file.md)). *German:*
Trassenachse (to confirm).

**Alignment point** — a vertex of an alignment; a structure may be tied
to it, and one point may be on several alignments (a junction).
*Replaces:* angle point, PI. *German:* Winkelpunkt (to confirm).

**Cross-section view** — a cut across the line, perpendicular to the
alignment at a station (along the bisector at an angle point) or in the
plane of a structure's cross-arms: a 3D panel holding only what lies
within ± a depth of the plane and ± a width across (the **slab**),
opening in its **front view** (orthographic, looking ahead, 1:1) and
turned like the 3D view (see [Cross-section](cross-section.md)). Not a member's cross-section
(the [cross-section library](section-library.md)). *Replaces:* cut, cross
profile. *German:* Querprofil (to confirm).

## Cases and loads

![Weather case, load case and structure load case, one feeding the
next](../images/glossary/cases.svg)

**Weather case** — temperature, wind and ice (`.ohlwc`): it gives the
wires' sag and tension. *German:* Wetterfall (to confirm).

**Load case** — a weather case with load factors (`.ohllc`): the loads the
line sends to its structures. *German:* Lastfall.

**Structure load case** — OHL-Structure's own case (`.ohlslc`): load cases
from the line with the structure's own loads, for its analysis.
*German:* Mastlastfall (to confirm).

**Structure group** — structures, picked by hand or by rules (types, line
angle, station, dead end), and the load cases of the library they take
(2026-11-15, Project › Structures › Load cases per group; in the line file
`structure_groups`). A structure takes the cases of all its groups; in no
group, every case ([Load cases per group](load-cases-per-group.md)).
*Replaces:* case set, per-pylon set, load cases per structure type.
*German:* Mastgruppe (to confirm).

**Own list (of a load case)** — the structures picked for, or excluded
from, one load case where the case is defined (Project › Structures › Load
cases… › Applies to, 2026-11-15); shown in Load cases per group as
*wind (own list)*, kept in the line file as a structure group with
`load_case`. Picked: they take the case on top of their groups' cases;
excluded: they do not take it, whatever their groups give
([A load case's own list](load-cases-per-group.md#a-load-cases-own-list)).
*German:* eigene Liste des Lastfalls (to confirm).

**Broken wire** — a load case's wire gone in one span of a section
(`[case.broken]`): the section solved without it, the strings next to the
break swung to the spans left ([Load
cases](loads.md#a-broken-wire-casebroken)). *Replaces:* broken conductor,
broken span. *German:* Seilriss (to confirm).

**Local wind** — a span's factor on the weather case's wind, in every
case with wind ([Line file](line-file.md#local-winds-per-span)).
*Replaces:* span wind, wind zone. *German:* örtlicher Wind (to confirm).

**Back span, ahead span** (of a point of a structure) — the span before
the point and the span after it **in its section's order of points**. A
section starting at the point has no back span, one ending there no
ahead span. The **spans' pull** is the horizontal force of that span's
wire on the point, along the span; a structure load case may take a
share of it (`back`, `ahead`, percent — a load assumption, [Structure
load cases](structure-load-cases.md#a-share-of-the-spans-pull-back-ahead)).
*Replaces:* % longitudinal load, unbalanced tension share. *German:*
rückwärtiges / vorwärtiges Spannfeld *(to confirm)*.

## Clearances

![Sag, vertical clearance; a span cut across with the swing band and the
radial clearance to an object](../images/glossary/clearances.svg)

**Sag** — how far the wire hangs below the chord between its two wire
points. *German:* Durchhang.

**Clearance** — the distance from a wire to the ground, an object or
another wire, in a case: **vertical** (straight down) or **radial** (the
shortest, the wire swung by the wind). *German:* Abstand.

**Required clearance** — the distance a rule asks for. *Replaces:*
requirement. *German:* Mindestabstand.

**Clearance rule** — a row of a `.ohlr` file: which objects, which
voltage, which required clearance. **Rule preset** — a named group of
clearance rules from a design-code plugin. *Replaces:* rule, preset
(alone). *German:* Abstandsregel, Regelvorgabe (to confirm).

**Swing band** — the space a wire sweeps between still air and its full
swing in the wind. *German:* Ausschwingbereich (to confirm).

## Terrain and survey

**Terrain surface** — a triangulated ground model (from survey points, a
point cloud, LandXML…). *Replaces:* ground surface, surface (alone), TIN
(as a noun). *German:* Geländemodell.

**Point cloud** — LAS/LAZ points read from a file or kept in a project;
*LiDAR* names the way they were measured and goes with what comes of
it (LiDAR classes, the ground built from LiDAR). *German:* Punktwolke.
*On the command line:*
`--lidar FILE`, `--pointcloud PROJECT#name` (unchanged).

**Survey points** — measured ground points (CSV / XYZ). *German:*
Vermessungspunkte.

**Survey data** — the point clouds and the survey points together, as
the menus name them (Project › Terrain › Survey data; [Survey data display
options](lidar-points.md#survey-data-display-options)); **LiDAR points**
are the points of a point cloud ([LiDAR points in
OHL-Design](lidar-points.md)). *German:* Vermessungsdaten (to confirm).

**LiDAR class** — the class a point of a point cloud carries (ground,
vegetation, building, wire…), by the LAS classes; the checks pick the
classes they measure to ([Class colours](lidar-points.md#class-colours)).
*German:* LiDAR-Klasse.

**Background** — an orthophoto, a map or a drawing (DXF) shown under the
plan, never used by a check ([Backgrounds](backgrounds.md)). *German:*
Hintergrund.

**Coordinate system** — the project's map coordinates (an EPSG system,
or local metres), set when the project is made and changed by
reprojecting ([Coordinate systems](coordinates.md)). *German:*
Koordinatensystem.

## The windows

From here to the end of the page, the terms the windows' pages use in a
sense of their own (added 2026-12-08). The windows are in English; no
German term is given.

**Page** — a tab of OHL-Design's window: 3D, Plan, Profile, Properties,
Model, Next steps, People, Roles… (View menu); dragged out, it floats
([Menus, quick bar and pages](desktop-app.md#menus-quick-bar-and-pages)).

**Panel** — a window docked beside the views: in OHL-Design a check or
tool window pinned with 📌; in OHL-Structure every table and editor
(View and the Geometry, Body, Design, Loads and Results menus;
[The window](structure-app.md#the-window)).

**Quick bar** — the commands right of the menus (Undo, Redo, Save all,
Fit views, Check wire clearances by default; [Customize the quick
bar](project-windows.md#customize-the-quick-bar)).

**Tool, hotbar, inventory** — a **tool** is held and then clicked in the
views (Add structure, String wire, the measuring tools…); the **hotbar**
holds the tools at hand, the **inventory** (E) every tool
([Tools](tools.md)).

**Edit window** — the window of one object, opened by the Edit tool: a
structure, a string, a section, a jumper, a point
([Tools: General](tools-general.md)).

**User guide ↗** — the button at the top of every window (*Title: user
guide ↗*): it opens the window's own section of this manual, on this
computer ([Getting started](getting-started.md#help-in-every-window)).

**Start page** — what OHL-Design shows with no project open
([The start page](project-windows.md#the-start-page)); OHL-Structure has
its own ([Starting it](structure-app.md#starting-it)).

**Starter template, example project** — the **starter template** makes a
new project with small invented libraries to learn on; the **example
project** is a copy of a whole invented line ([Starting from
nothing](desktop-app.md#starting-from-nothing)). Neither is for design.

**Next steps** — the page listing what the line still needs, in the
order of the work ([Next steps](project-windows.md#next-steps)).

**Library editor** — the page of one library (wires, insulator
assemblies, structure types, weather cases, load cases)
([Library editors](library-editors.md)).

**Plugin** — a separate program OpenOHL loads for a design code, a file
format, a check or colours ([Plugins](desktop-app.md#plugins)). A
**design-code plugin** gives weather cases, load cases and rule presets
([Design codes](design-codes.md)).

## Checks and their results

**Check window** — a check's window with a **Setup** and a **Results**
tab and the **Run** footer ([Check windows: Setup and
Results](desktop-app.md#check-windows-setup-and-results)). A run never
changes the line.

**Out of date** — said of results the line has changed since
([Results out of date](desktop-app.md#results-out-of-date)).

**Performed check** — a run kept in the project, with its settings and
results, reopened from Checks › Performed checks
([Performed checks](performed-checks.md#performed-checks)).

**Conservative, Simplification, NOT ON THE SAFE SIDE** — the marks in
the results and the theory: an assumption on the safe side, one that
leaves something out, and one that may make a result unsafe (each says
what is left out, why it can be unsafe and what makes it safe; [Staying
on the safe side](../development/safe-side.md)).

**NOT ALL CHECKED** — a result that could not reach everything it should
(another line's wires, a shared tower's other sections) says so and
names what is missing: never a pass because nothing was there
([Checks on a working set](working-set.md#checks-on-a-working-set)).

**Usage** — a load over the capacity that takes it (a member, a string,
a structure): 1 is the limit ([The Structure loads
window](structure-loads-window.md#results), [FE results](structure-results.md#fe-results)).

**Calculation level** — how the structures take part in the wire solve:
rigid, or flexible ([Structures in the wire
solve](calculation-level.md)). Not the **detail level** of a structure
(above) nor the **level of detail** of the views (below).

**Level of detail** — how much of the point cloud and the model the views
draw, by distance from the eye (and so what can be clicked in them)
([Level of detail](desktop-app.md#level-of-detail)).

**Weather case group** — a named list of weather cases, to pick them
together in the check windows ([Weather case
groups](weather-case-groups.md#weather-case-groups)). **Cases shown** —
the weather cases the views draw ([Display weather
cases](weather-case-groups.md#display-weather-cases)).

## Drawings and tables for the site

**Profile sheet** — a sheet with the plan above the profile of a stretch
of the route and the band rows below ([Profile
sheets](profile-sheets.md)); its frame and title block come from a
**sheet template** ([Sheet templates](sheet-templates.md)).

**Route plan, situation plan, phase plan** — north-up plans: the whole
route on a few sheets, the structures in their surroundings, the
phases' arrangement along the line ([Route plan](route-plan.md),
[Situation plans](situation-plans.md), [Phase plan](phase-plan.md)). A
**plan set** makes them together ([Plan sets](drawings.md#plan-sets)).

**Staking table** — each structure's station, offset, line angle, spans,
coordinates and feet, for setting out on site ([Staking
table](staking-table.md#staking-table)).

**Bill of materials** — the quantities and cost of the wires and the
parts ([Bill of materials and cost estimate](bom-and-cost.md)).

**Spotting** — placing the structures along a route automatically, at
the least cost that meets the rules ([Optimum structure
spotting](spotting.md)).

## Versions

**Commit, revision** — a **commit** records the line you work on as a
**revision** of it, with a message ([Versions, branches and
reviews](versions.md#the-working-state)). *On the command line:* a
**branch** is a project line (`ohl project branch`).

**Tag** — a name given to a revision (*IFC rev B*).

**Review** — a project line submitted to be merged into another, approved
or rejected by a reviewer ([Reviews](versions.md#reviews),
[Submit for review](project-lines.md#the-submit-for-review-window)).
**Merge** takes its changes in; **Revert** undoes a revision by a new one
([Merge a review and Revert a revision](versions.md#merge-a-review-and-revert-a-revision)).

**Working tree** — the drawing of the project lines' history
([The working tree](project-lines.md#the-working-tree)).

**Operation log** — every command made on the project, newest first,
with who and when ([The Operation log window](versions.md#the-operation-log-window)).

## Working on a network

**Hosting** — one OHL-Design serving its project to others, who **join**
it with an **invitation** ([Server mode](server.md#hosting)). The
**joined copy** is the project as copied to a joining computer ([A joined
copy kept before it is replaced](server.md#a-joined-copy-kept-before-it-is-replaced)).

**Network** — the lines of an organisation on **a network's server**,
with their libraries, users and rights; run with **OHL-Server**, the
admin app ([OHL-Server](ohl-server.md)). *Replaces:* country server
(the design documents' name).

**Role, assignment** — a **role** is a set of rights; an **assignment**
gives a role to a user or a group ([Roles](ohl-server.md#roles),
[Assignments](ohl-server.md#assignments)).

**Working set** — the part of a network's line a designer works on (whole
routes, a station range, structure to structure, an area), with the
**neighbours** around it drawn as **context** ([Working sets on a
network](working-set.md)).

**Offline working set, bundle** — a working set written to a file with
its neighbours, to work without the network; the work comes back as a
**bundle** ([Offline working sets](offline-working-set.md)).

**Web client** — a browser view of a hosted project, for viewing only
([Web client](server.md#web-client)).

## OHL-Structure: design and joints

**Outline** — a structure at level 2: its body as sticks, some or all
without a cross-section ([Create the members from the
outline](outline-members.md#create-the-members-from-the-outline)).

**Generator** — a form that builds part of the body from a few values:
legs and panels, crossarms, the peak ([Generators](structure-body.md#generators)).

**Member, member group** — a **member** is a bar of the body between two
joints; a **member group** shares one cross-section
([Members](structure-body.md#members), [Groups](structure-design.md#groups)).
Not a **structure group** (above).

**Support** — a joint held at the foundation
([Supports](structure-design.md#supports)).

**Member sizer** — Design › Choose the members: the lightest section per
group that passes, proposed ([Choose the members](member-sizing.md#choose-the-members)).

**Joint detail, connection** — how the members are bolted at a **joint**
(above): each member end's **connection** (its bolts, gauge lines,
plates), shown in Joint details ([Joint details](structure-joints.md#joint-details)).
A **gusset plate** is a plate the ends bolt onto; a **lap joint** bolts
an end straight onto another member.

**Continuous member** — two members in line that run through their joint
as one part ([Continuous members](structure-design.md#continuous-members)).

**Detailing practice** — the shop's rules the layout follows
([Detailing practice](detailing-practice.md#detailing-practice)).

**Lay out joints, joints left** — the automatic layout of the joints
([Lay out joints](joint-layout.md#lay-out-joints)); the **joints left**
are those it did not lay out whole, each with its reason ([Review the
joints left](joint-review.md#review-the-joints-left)).

**Clash** — steel, a plate or a bolt running into another part of a joint
([Solve the clashes](joint-layout.md#solve-the-clashes)).

**Detail view** — the drawing of one joint (close-up, face) or of one
member laid flat ([The Detail view](structure-joints.md#the-detail-view)).

**Line loads** — the loads the line sends to a placed structure, as
OHL-Design computed them ([Line loads](structure-loads.md#line-loads)).

## Drawings on this page

The drawings are generated by `tools/glossary_figures.py` (`python3 -I
tools/glossary_figures.py` writes `docs/images/glossary/`): after a
change of a term, change its label there and run it again.
